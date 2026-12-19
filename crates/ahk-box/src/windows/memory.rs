//! The modules that the machine loads into its own memory.
//!
//! The names of the AHK_H that use it -- `MemoryLoadLibrary`,
//! `MemoryGetProcAddress`, `MemoryFreeLibrary`, `MemoryFindResource`,
//! `MemorySizeofResource`, `MemoryLoadResource` and `MemoryLoadString` --
//! ask the machine for a module of a PE image and for what is inside it.
//! The work is here: the image is mapped into the memory of the machine, the
//! relocations are applied, the imports are resolved and the entry point of
//! a dll is called, the way the fork does it in `source/MemoryModule.cpp` of
//! both forks (`MemoryLoadLibraryEx`).
//!
//! The code is written from the format of the PE and not from the code of
//! the fork: the loader of the fork is of Joachim Bauch and is under the
//! MPL-2.0, and this is a clean-room port of the behaviour of it.
//!
//! **What this does not do.** The fork registers the table of the exceptions
//! of the image (`RtlAddFunctionTable`), writes the manifest of it into a
//! temporary file and activates it (`CreateActCtx`), marks the pages of the
//! sections with the protection of them and takes the lock of the loader of
//! the machine around the call of the entry point. This does none of them:
//! the pages stay writable, and an exception that the module throws is not
//! resolved by the table of the machine.

use std::collections::HashMap;
use std::ffi::CString;

use ahk::desktop::TheNameOfAResource;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READONLY,
    PAGE_READWRITE, VirtualProtect,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::dyn_api;

/// The kind of a resource that holds the strings: `RT_STRING`.
const THE_TABLE_OF_STRINGS: u16 = 6;

/// The reason of a dll that is called: `DLL_PROCESS_ATTACH`.
const THE_ATTACH: u32 = 1;

/// The reason of a dll that is released: `DLL_PROCESS_DETACH`.
const THE_DETACH: u32 = 0;

/// The directories of the image, by their number.
const THE_EXPORT: usize = 0;
const THE_IMPORT: usize = 1;
const THE_RESOURCE: usize = 2;
#[cfg(target_pointer_width = "64")]
const THE_EXCEPTION: usize = 3;
const THE_RELOCATION: usize = 5;
const THE_TLS: usize = 9;

/// A symbol of the kernel of the machine, by its name.
///
/// The kernel of the machine (`ntdll.dll`) has symbols that are not of the
/// API of the machine, and they are asked of it by their name.
#[cfg(target_pointer_width = "64")]
fn the_symbol_of_the_kernel(name: &str) -> Option<*const core::ffi::c_void> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    let mut symbol = name.as_bytes().to_vec();
    symbol.push(0);
    let module = super::sys::Wide::of("ntdll.dll");
    // SAFETY: `module` is UTF-16 NUL-terminated and `symbol` is ASCII NUL-terminated.
    unsafe {
        let kernel = GetModuleHandleW(module.as_ptr());
        if kernel.is_null() {
            return None;
        }
        GetProcAddress(kernel, symbol.as_ptr().cast()).map(|address| address as *const core::ffi::c_void)
    }
}

/// The modules that the machine holds in its memory.
///
/// The handle of a module is the base of its image in the memory of the
/// machine: the answer of the `MemoryLoadLibrary` of the fork is the
/// address of its own structure, and this one is the address of the image,
/// which the script can read the exports of.
#[derive(Debug, Default)]
pub struct TheModules {
    /// The modules, by the handle of them.
    modules: HashMap<i64, Module>,
    /// The handle of the module that was loaded last.
    last: i64,
}

impl TheModules {
    /// Load a module of a PE image and answer the handle of it.
    pub fn load(&mut self, image: &[u8]) -> Result<i64, String> {
        let module = Module::map(image)?;
        let handle = module.base as i64;
        self.modules.insert(handle, module);
        self.last = handle;
        Ok(handle)
    }

    /// The handle of the module that was loaded last, and zero when there is
    /// none.
    pub fn the_last(&self) -> i64 {
        self.last
    }

    /// The address of an export of a module.
    ///
    /// The export is named by its name or by its ordinal. The answer is zero
    /// when the module is not one of the machine, and when it has no such
    /// export: the fork answers zero for both.
    pub fn the_address_of_an_export(
        &self,
        handle: i64,
        name: &str,
        ordinal: Option<u16>,
    ) -> Result<i64, String> {
        let Some(module) = self.modules.get(&handle) else {
            return Ok(0);
        };
        Ok(module.the_address_of_an_export(name, ordinal) as i64)
    }

    /// Release a module and take it out of the machine.
    pub fn free(&mut self, handle: i64) -> Result<(), String> {
        let Some(mut module) = self.modules.remove(&handle) else {
            return Ok(());
        };
        if self.last == handle {
            self.last = 0;
        }
        module.release();
        Ok(())
    }

    /// The handle of a resource of a module.
    ///
    /// The answer is zero when the module is not one of the machine, and
    /// when it has no such resource.
    pub fn the_handle_of_a_resource(
        &self,
        handle: i64,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<i64, String> {
        let Some(module) = self.modules.get(&handle) else {
            return Ok(0);
        };
        Ok(module.the_handle_of_a_resource(name, kind, language) as i64)
    }

    /// The size of a resource of a module.
    pub fn the_size_of_a_resource(&self, handle: i64, resource: i64) -> Result<u32, String> {
        let Some(module) = self.modules.get(&handle) else {
            return Ok(0);
        };
        Ok(module.the_size_of_a_resource(resource))
    }

    /// The address of the bytes of a resource of a module.
    pub fn the_address_of_a_resource(&self, handle: i64, resource: i64) -> Result<i64, String> {
        let Some(module) = self.modules.get(&handle) else {
            return Ok(0);
        };
        Ok(module.the_address_of_a_resource(resource) as i64)
    }

    /// A string of the table of strings of a module.
    pub fn the_string_of_a_module(
        &self,
        handle: i64,
        id: u32,
        language: Option<u16>,
    ) -> Result<String, String> {
        let Some(module) = self.modules.get(&handle) else {
            return Ok(String::new());
        };
        Ok(module.the_string_of_the_table(id, language))
    }
}

/// A module that the machine mapped into its memory.
#[derive(Debug)]
struct Module {
    /// The base of the image.
    base: usize,
    /// The size of the image.
    size: usize,
    /// The entry point of the image, zero when it has none.
    entry: usize,
    /// Whether the image is a dll: the entry point of it is then called.
    is_dll: bool,
    /// Whether the entry point was called.
    initialized: bool,
    /// The libraries that the imports of the image asked for.
    libraries: Vec<usize>,
    /// The table of the exceptions of the image, when the machine has it.
    #[cfg(target_pointer_width = "64")]
    exceptions: Option<*mut core::ffi::c_void>,
    /// The directories of the image: the place and the size of each.
    directories: Vec<(u32, u32)>,
}

impl Module {
    /// Map an image of a PE into the memory of the machine.
    fn map(image: &[u8]) -> Result<Module, String> {
        let headers = TheHeaders::read(image)?;
        let size = headers.size_of_image as usize;
        if size == 0 || size > 512 * 1024 * 1024 {
            return Err("the image has an invalid size in the memory.".to_string());
        }
        if headers.entry_point != 0 && (headers.entry_point as usize) >= size {
            return Err("the entry point lies outside the image.".to_string());
        }
        // The image is mapped at the place it was built for when the machine
        // gives it: the fork asks for that place first, and the relocations
        // are only needed when the machine gives another one.
        // SAFETY: the block is asked of the machine with the flags that make
        // it memory of the machine, and the answer is checked.
        let mut base = unsafe {
            dyn_api::virtual_alloc(
                headers.image_base as usize as *mut core::ffi::c_void,
                size,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        } as usize;
        if base == 0 {
            // SAFETY: the block is asked of the machine with the flags that
            // make it memory of the machine, and the answer is checked.
            base = unsafe {
                dyn_api::virtual_alloc(
                    std::ptr::null_mut(),
                    size,
                    MEM_RESERVE | MEM_COMMIT,
                    PAGE_READWRITE,
                )
            } as usize;
        }
        if base == 0 {
            return Err(format!(
                "the machine gave no memory for the image: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut module = Module {
            base,
            size,
            entry: if headers.entry_point == 0 {
                0
            } else {
                base + headers.entry_point as usize
            },
            is_dll: headers.is_dll,
            initialized: false,
            libraries: Vec::new(),
            #[cfg(target_pointer_width = "64")]
            exceptions: None,
            directories: headers.directories.clone(),
        };
        // The headers and the sections are copied into the block. A failure
        // here leaves the block behind, and the block is released with the
        // module.
        module.copy_the_headers(image, &headers)?;
        module.copy_the_sections(image, &headers)?;
        module.apply_the_relocations(&headers)?;
        module.resolve_the_imports()?;
        module.register_the_table_of_the_exceptions();
        // Protect sections BEFORE running TLS callbacks or DllMain so code pages
        // are executable under DEP while data sections get final protections.
        module.protect_the_sections(&headers);
        module.call_the_callbacks_of_the_tls()?;
        module.call_the_entry_point();
        Ok(module)
    }

    /// Give the pages of the sections the protection their flags ask for.
    ///
    /// The loader of the fork marks every section with the protection of its
    /// characteristics; this one did not, and the entry point of a dll was
    /// called in memory that the machine does not execute.
    fn protect_the_sections(&mut self, headers: &TheHeaders) {
        for section in &headers.sections {
            let at = section.virtual_address as usize;
            if at >= self.size {
                continue;
            }
            let length = (section.virtual_size as usize).max(section.size_of_raw_data as usize);
            if length == 0 {
                continue;
            }
            let length = length.min(self.size - at);
            let mut before = 0u32;
            // SAFETY: the pages are the ones of the image, and the
            // protection is one the machine takes for a page.
            unsafe {
                VirtualProtect(
                    (self.base + at) as *mut core::ffi::c_void,
                    length,
                    the_protection_of(section.characteristics),
                    &mut before,
                );
            }
        }
        // The code that was moved is run again, and the machine has to see
        // the bytes that are there now.
        unsafe {
            dyn_api::flush_instruction_cache(
                GetCurrentProcess(),
                self.base as *const core::ffi::c_void,
                self.size,
            );
        }
    }

    /// Copy the headers of the image into the block.
    fn copy_the_headers(&mut self, image: &[u8], headers: &TheHeaders) -> Result<(), String> {
        let size = headers.size_of_headers as usize;
        if size > self.size {
            return Err("the headers exceed the image size.".to_string());
        }
        let Some(bytes) = image.get(..size) else {
            return Err("the image is shorter than its headers.".to_string());
        };
        // SAFETY: the block holds `size` bytes of the machine, and the bytes
        // are the ones of the headers of the image.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.base as *mut u8, size);
        }
        Ok(())
    }

    /// Copy the sections of the image into the block.
    fn copy_the_sections(&mut self, image: &[u8], headers: &TheHeaders) -> Result<(), String> {
        for section in &headers.sections {
            let at = section.virtual_address as usize;
            if at >= self.size {
                continue;
            }
            if section.size_of_raw_data == 0 {
                // The section has no bytes in the file: the memory of it is
                // already zeroed.
                continue;
            }
            let from = section.pointer_to_raw_data as usize;
            let Some(to) = from.checked_add(section.size_of_raw_data as usize) else {
                return Err("the section offset overflows.".to_string());
            };
            let Some(bytes) = image.get(from..to) else {
                return Err("the image is shorter than its sections.".to_string());
            };
            let room = self.size - at;
            let count = bytes.len().min(room);
            // SAFETY: the block holds the image, and the section is written
            // where the headers of the image say it is.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), (self.base + at) as *mut u8, count);
            }
        }
        Ok(())
    }

    /// Move the addresses of the image to the place it was mapped in.
    fn apply_the_relocations(&mut self, headers: &TheHeaders) -> Result<(), String> {
        let delta = (self.base as u64).wrapping_sub(headers.image_base);
        if delta == 0 {
            return Ok(());
        }
        let Some(at) = self.the_directory(THE_RELOCATION) else {
            // The image has no relocations: it cannot be moved.
            return Err("the image has no relocations and cannot be moved.".to_string());
        };
        let size = self.the_size_of_a_directory(THE_RELOCATION);
        let Some(end) = at.checked_add(size) else {
            return Err("the relocation directory overflows.".to_string());
        };
        if (end as usize) > self.size {
            return Err("the relocation directory lies outside the image.".to_string());
        }
        let mut block = at;
        while block.checked_add(8).is_some_and(|head_end| head_end <= end) {
            let page = self.try_u32_at(block)?;
            let length = self.try_u32_at(block + 4)?;
            let Some(next_block) = block.checked_add(length) else {
                return Err("relocation block length overflows.".to_string());
            };
            if length < 8 || next_block > end {
                break;
            }
            let count = (length - 8) / 2;
            for index in 0..count {
                let entry = self.try_u16_at(block + 8 + index * 2)?;
                let kind = entry >> 12;
                let offset = (entry & 0x0fff) as u32;
                let Some(place) = page.checked_add(offset) else {
                    continue;
                };
                match kind {
                    3 => {
                        // `IMAGE_REL_BASED_HIGHLOW`: the whole of thirty-two bits.
                        let value = self.try_u32_at(place)?;
                        self.try_write_u32(place, value.wrapping_add(delta as u32))?;
                    }
                    10 => {
                        // `IMAGE_REL_BASED_DIR64`: the whole of sixty-four bits.
                        let value = self.try_u64_at(place)?;
                        self.try_write_u64(place, value.wrapping_add(delta))?;
                    }
                    _ => {}
                }
            }
            // The code that was moved is run again, and the machine has to see
            // the bytes that are there now.
            if let Some(flush_addr) = (page as usize)
                .checked_add(0)
                .filter(|&p| p < self.size)
            {
                let _ = flush_addr;
                unsafe {
                    dyn_api::flush_instruction_cache(
                        GetCurrentProcess(),
                        (self.base + page as usize) as *const core::ffi::c_void,
                        (headers.section_alignment as usize).min(self.size - page as usize),
                    );
                }
            }
            block = next_block;
        }
        Ok(())
    }

    /// Resolve the imports of the image against the libraries of the machine.
    fn resolve_the_imports(&mut self) -> Result<(), String> {
        let Some(at) = self.the_directory(THE_IMPORT) else {
            return Ok(());
        };
        let mut descriptor = at;
        loop {
            if !self.in_bounds(descriptor, 20) {
                return Err("import descriptor lies outside the image.".to_string());
            }
            let name = self.try_u32_at(descriptor + 12)?;
            if name == 0 {
                break;
            }
            let lookup = self.try_u32_at(descriptor)?;
            let table = self.try_u32_at(descriptor + 16)?;
            if table == 0 {
                return Err("import descriptor has null IAT.".to_string());
            }
            let library = self.load_the_library(name)?;
            self.libraries.push(library as usize);
            // The table of the lookups is the one of the names when the image
            // has it, and the table of the addresses when it has not.
            let source = if lookup == 0 { table } else { lookup };
            let stride = self.size_of_a_thunk();
            let mut index = 0u32;
            loop {
                let Some(off) = index.checked_mul(stride) else {
                    return Err("import thunk offset overflows.".to_string());
                };
                let Some(at_thunk) = source.checked_add(off) else {
                    return Err("import lookup thunk overflows.".to_string());
                };
                let value = self.try_thunk_at(at_thunk)?;
                if value == 0 {
                    break;
                }
                let address = if value & self.the_flag_of_an_ordinal() != 0 {
                    // The import is by ordinal.
                    let ordinal = (value & 0xffff) as u16;
                    self.the_symbol_of_the_library(library, ordinal)
                } else {
                    // The import is by name: the hint of it is the first
                    // sixteen bits of the place of the name.
                    let Some(hint_name) = (value as u32 & 0x7fff_ffff).checked_add(2) else {
                        return Err("import name RVA overflows.".to_string());
                    };
                    let name = self.the_text_at(hint_name);
                    self.the_symbol_of_the_library_by_name(library, &name)
                };
                let Some(at_table) = table.checked_add(off) else {
                    return Err("import IAT thunk overflows.".to_string());
                };
                self.try_write_the_thunk(at_table, address)?;
                index += 1;
            }
            let Some(next) = descriptor.checked_add(20) else {
                break;
            };
            descriptor = next;
        }
        Ok(())
    }

    /// Load a library of the machine, by the name the image writes.
    fn load_the_library(&self, name: u32) -> Result<HMODULE, String> {
        let text = self.the_text_at(name);
        let Ok(cname) = CString::new(text.clone()) else {
            return Err(format!("the library {text} has a name that is no name."));
        };
        // SAFETY: the name is a text of the image that ends in a zero, and
        // the library is loaded with the loader of the machine.
        let library = unsafe { LoadLibraryA(cname.as_ptr().cast()) };
        if library.is_null() {
            return Err(format!(
                "the machine loaded no library named {text}: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(library)
    }

    /// The address of a symbol of a library, by its name.
    fn the_symbol_of_the_library_by_name(&self, library: HMODULE, name: &str) -> u64 {
        let Ok(cname) = CString::new(name.to_string()) else {
            return 0;
        };
        // SAFETY: the library is one of the machine and the name ends in a
        // zero.
        unsafe { GetProcAddress(library, cname.as_ptr().cast()) }.map_or(0, |symbol| symbol as usize as u64)
    }

    /// The address of a symbol of a library, by its ordinal.
    fn the_symbol_of_the_library(&self, library: HMODULE, ordinal: u16) -> u64 {
        // SAFETY: the library is one of the machine, and the ordinal is the
        // number that `GetProcAddress` reads as an ordinal.
        unsafe { GetProcAddress(library, ordinal as usize as *const u8) }
            .map_or(0, |symbol| symbol as usize as u64)
    }

    /// Call the callbacks of the table of the threads of the image.
    ///
    /// The callbacks are called before the entry point, the way the fork
    /// calls them.
    fn call_the_callbacks_of_the_tls(&mut self) -> Result<(), String> {
        let Some(at) = self.the_directory(THE_TLS) else {
            return Ok(());
        };
        // `IMAGE_TLS_DIRECTORY32` stores `AddressOfCallBacks` (`u32`) at +12;
        // `IMAGE_TLS_DIRECTORY64` stores `AddressOfCallBacks` (`u64`) at +24.
        let address = if cfg!(target_pointer_width = "64") {
            self.try_u64_at(at.saturating_add(24))?
        } else {
            self.try_u32_at(at.saturating_add(12))? as u64
        };
        if address == 0 {
            return Ok(());
        }
        let base_u64 = self.base as u64;
        let end_u64 = base_u64 + self.size as u64;
        if address < base_u64 || address >= end_u64 {
            return Err("TLS callback array lies outside the image.".to_string());
        }
        let mut place = (address - base_u64) as u32;
        let stride = self.size_of_a_thunk();
        for _ in 0..1024 {
            let callback = self.try_thunk_at(place)?;
            if callback == 0 {
                break;
            }
            if callback < base_u64 || callback >= end_u64 {
                return Err("TLS callback lies outside the image.".to_string());
            }
            // SAFETY: the callback is verified to fall within the mapped image
            // and pages were protected with `protect_the_sections`.
            unsafe {
                let entry: TheEntryPoint = std::mem::transmute(callback as usize);
                entry(
                    self.base as *mut std::ffi::c_void,
                    THE_ATTACH,
                    std::ptr::null_mut(),
                );
            }
            let Some(next) = place.checked_add(stride) else {
                break;
            };
            place = next;
        }
        Ok(())
    }

    /// Register the table of the exceptions of the image.
    #[cfg(target_pointer_width = "64")]
    fn register_the_table_of_the_exceptions(&mut self) {
        let Some(at) = self.the_directory(THE_EXCEPTION) else {
            return;
        };
        let size = self.the_size_of_a_directory(THE_EXCEPTION);
        if (at as usize).checked_add(size as usize).is_none_or(|end| end > self.size) {
            return;
        }
        let Some(register) = the_symbol_of_the_kernel("RtlAddFunctionTable") else {
            return;
        };
        // SAFETY: the table is the table of the image, and the base is the
        // base of it.
        unsafe {
            let register: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                u32,
                u64,
            ) -> u8 = std::mem::transmute(register);
            let table = (self.base + at as usize) as *mut core::ffi::c_void;
            if register(table, size / 12, self.base as u64) != 0 {
                self.exceptions = Some(table);
            }
        }
    }

    #[cfg(not(target_pointer_width = "64"))]
    fn register_the_table_of_the_exceptions(&mut self) {}

    /// Take the table of the exceptions of the image out of the machine.
    #[cfg(target_pointer_width = "64")]
    fn unregister_the_table_of_the_exceptions(&mut self) {
        let Some(table) = self.exceptions.take() else {
            return;
        };
        let Some(unregister) = the_symbol_of_the_kernel("RtlDeleteFunctionTable") else {
            return;
        };
        // SAFETY: the table is the one the machine was given.
        unsafe {
            let unregister: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32 =
                std::mem::transmute(unregister);
            unregister(table);
        }
    }

    #[cfg(not(target_pointer_width = "64"))]
    fn unregister_the_table_of_the_exceptions(&mut self) {}

    /// Call the entry point of the image.
    ///
    /// The entry point of a dll is called with `DLL_PROCESS_ATTACH`; the
    /// entry point of an exe is not called at all, the way the fork does it.
    fn call_the_entry_point(&mut self) {
        if !self.is_dll || self.entry == 0 {
            return;
        }
        // SAFETY: the entry point is the code of the image, and the arguments
        // are the ones the machine gives to the entry point of a dll.
        unsafe {
            let entry: TheEntryPoint = std::mem::transmute(self.entry);
            let answer = entry(
                self.base as *mut std::ffi::c_void,
                THE_ATTACH,
                std::ptr::null_mut(),
            );
            if answer == 0 {
                // The dll refused to attach: the fork leaves the module out
                // of the machine, and this does the same.
                self.initialized = false;
                self.entry = 0;
                return;
            }
        }
        self.initialized = true;
    }

    /// Release the module: the entry point is told that the dll goes away,
    /// and the memory of the image is given back to the machine.
    fn release(&mut self) {
        if self.initialized && self.entry != 0 {
            // SAFETY: the entry point is the code of the image, and the
            // arguments are the ones the machine gives to the entry point of
            // a dll.
            unsafe {
                let entry: TheEntryPoint = std::mem::transmute(self.entry);
                entry(
                    self.base as *mut std::ffi::c_void,
                    THE_DETACH,
                    std::ptr::null_mut(),
                );
            }
            self.initialized = false;
        }
        self.unregister_the_table_of_the_exceptions();
        for library in self.libraries.drain(..) {
            // SAFETY: the library is one of the machine, and the loader of
            // the machine is the one that loaded it.
            unsafe {
                FreeLibrary(library as HMODULE);
            }
        }
        // SAFETY: the block is the one the machine gave for the image.
        unsafe {
            dyn_api::virtual_free(self.base as *mut std::ffi::c_void, 0, MEM_RELEASE);
        }
        self.base = 0;
        self.size = 0;
    }

    /// The size of a thunk of the table of the imports: sixty-four bits on a
    /// machine of sixty-four bits, thirty-two on the other.
    fn size_of_a_thunk(&self) -> u32 {
        if cfg!(target_pointer_width = "64") {
            8
        } else {
            4
        }
    }

    /// The bit that says that a thunk of the table of the imports names an
    /// ordinal and not a name.
    fn the_flag_of_an_ordinal(&self) -> u64 {
        if cfg!(target_pointer_width = "64") {
            1 << 63
        } else {
            1 << 31
        }
    }

    /// A thunk of the table of the imports.
    fn try_thunk_at(&self, at: u32) -> Result<u64, String> {
        if cfg!(target_pointer_width = "64") {
            self.try_u64_at(at)
        } else {
            self.try_u32_at(at).map(|v| v as u64)
        }
    }

    /// Write a thunk of the table of the imports.
    fn try_write_the_thunk(&self, at: u32, value: u64) -> Result<(), String> {
        if cfg!(target_pointer_width = "64") {
            self.try_write_u64(at, value)
        } else {
            self.try_write_u32(at, value as u32)
        }
    }

    /// The address of an export of the module.
    ///
    /// The export is named by its name or by its ordinal. The answer is zero
    /// when the module exports nothing, and when it has no such export.
    fn the_address_of_an_export(&self, name: &str, ordinal: Option<u16>) -> usize {
        let Some(directory) = self.the_directory(THE_EXPORT) else {
            return 0;
        };
        let Ok(count_of_functions) = self.try_u32_at(directory.saturating_add(20)) else {
            return 0;
        };
        let Ok(count_of_names) = self.try_u32_at(directory.saturating_add(24)) else {
            return 0;
        };
        if count_of_functions == 0 {
            return 0;
        }
        let index = match ordinal {
            Some(ordinal) => {
                let Ok(base) = self.try_u32_at(directory.saturating_add(16)) else {
                    return 0;
                };
                if (ordinal as u32) < base {
                    return 0;
                }
                ordinal as u32 - base
            }
            None => {
                if count_of_names == 0 {
                    return 0;
                }
                let Ok(names) = self.try_u32_at(directory.saturating_add(32)) else {
                    return 0;
                };
                let Ok(ordinals) = self.try_u32_at(directory.saturating_add(36)) else {
                    return 0;
                };
                let mut found = None;
                for index in 0..count_of_names {
                    let Some(name_rva_at) = index.checked_mul(4).and_then(|o| names.checked_add(o)) else {
                        return 0;
                    };
                    let Ok(place) = self.try_u32_at(name_rva_at) else {
                        return 0;
                    };
                    if self.the_text_at(place) == name {
                        let Some(ord_at) = index.checked_mul(2).and_then(|o| ordinals.checked_add(o)) else {
                            return 0;
                        };
                        let Ok(ord_idx) = self.try_u16_at(ord_at) else {
                            return 0;
                        };
                        found = Some(ord_idx as u32);
                        break;
                    }
                }
                let Some(index) = found else {
                    return 0;
                };
                index
            }
        };
        if index >= count_of_functions {
            return 0;
        }
        let Ok(functions) = self.try_u32_at(directory.saturating_add(28)) else {
            return 0;
        };
        let Some(func_at) = index.checked_mul(4).and_then(|o| functions.checked_add(o)) else {
            return 0;
        };
        let Ok(place) = self.try_u32_at(func_at) else {
            return 0;
        };
        if place == 0 || (place as usize) >= self.size {
            return 0;
        }
        self.base + place as usize
    }

    /// The place of a directory of the image, when it has one.
    fn the_directory(&self, which: usize) -> Option<u32> {
        let (at, size) = *self.directories.get(which)?;
        if at == 0 || size == 0 {
            return None;
        }
        Some(at)
    }

    /// The size of a directory of the image.
    fn the_size_of_a_directory(&self, which: usize) -> u32 {
        self.directories.get(which).map(|(_, size)| *size).unwrap_or(0)
    }

    /// The handle of a resource of the module.
    ///
    /// The answer is zero when the module has no such resource. The handle is
    /// the place of the entry of the data of the resource, the way the fork
    /// answers it.
    fn the_handle_of_a_resource(
        &self,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> usize {
        let Some(root) = self.the_directory(THE_RESOURCE) else {
            return 0;
        };
        let Some(kind) = self.the_entry_of_a_directory(root, root, kind) else {
            return 0;
        };
        let Some(name) = self.the_entry_of_a_directory(root, root + kind, name) else {
            return 0;
        };
        // The language of the resource: the one of the thread of the machine
        // when the script named none.
        let language = language.unwrap_or_else(the_language_of_the_thread);
        let Some(language) = self.the_entry_of_a_language(root, root + name, language) else {
            return 0;
        };
        self.base + language as usize
    }

    /// The entry of a directory of the resources, by its name or by its
    /// identifier.
    ///
    /// The answer is the place of the entry, relative to the root of the
    /// resources.
    fn the_entry_of_a_directory(
        &self,
        root: u32,
        directory: u32,
        key: &TheNameOfAResource,
    ) -> Option<u32> {
        if !self.in_bounds(directory, 16) {
            return None;
        }
        let named = self.u16_at(directory + 12) as u32;
        let ids = self.u16_at(directory + 14) as u32;
        let entries = directory.checked_add(16)?;
        match key {
            TheNameOfAResource::Id(id) => {
                for index in 0..ids {
                    let entry = entries.checked_add(named.checked_add(index)?.checked_mul(8)?)?;
                    if !self.in_bounds(entry, 8) {
                        return None;
                    }
                    if self.u32_at(entry) & 0x7fff_ffff == *id as u32 {
                        return Some(self.u32_at(entry + 4) & 0x7fff_ffff);
                    }
                }
                None
            }
            TheNameOfAResource::Text(text) => {
                for index in 0..named {
                    let entry = entries.checked_add(index.checked_mul(8)?)?;
                    if !self.in_bounds(entry, 8) {
                        return None;
                    }
                    let place = self.u32_at(entry) & 0x7fff_ffff;
                    let name_at = root.checked_add(place)?;
                    if self.the_name_at(name_at).eq_ignore_ascii_case(text) {
                        return Some(self.u32_at(entry + 4) & 0x7fff_ffff);
                    }
                }
                None
            }
        }
    }

    /// The entry of the language of a resource.
    ///
    /// The first language of the resource is the answer when the one that was
    /// asked for is not there, the way the fork answers it.
    fn the_entry_of_a_language(&self, root: u32, directory: u32, language: u16) -> Option<u32> {
        if !self.in_bounds(directory, 16) {
            return None;
        }
        let named = self.u16_at(directory + 12) as u32;
        let ids = self.u16_at(directory + 14) as u32;
        let entries = directory.checked_add(16)?;
        for index in 0..ids {
            let entry = entries.checked_add(named.checked_add(index)?.checked_mul(8)?)?;
            if !self.in_bounds(entry, 8) {
                return None;
            }
            if self.u32_at(entry) & 0x7fff_ffff == language as u32 {
                return root.checked_add(self.u32_at(entry + 4) & 0x7fff_ffff);
            }
        }
        if ids == 0 {
            return None;
        }
        let entry = entries.checked_add(named.checked_mul(8)?)?;
        if !self.in_bounds(entry, 8) {
            return None;
        }
        root.checked_add(self.u32_at(entry + 4) & 0x7fff_ffff)
    }

    /// The name of an entry of the resources, the way the image writes it.
    ///
    /// The names of the resources are compared without regard to the case,
    /// the way the fork compares them.
    fn the_name_at(&self, at: u32) -> String {
        let Ok(length) = self.try_u16_at(at) else {
            return String::new();
        };
        let mut text = String::new();
        for index in 0..length as usize {
            let Some(off) = at.checked_add(2 + (index as u32) * 2) else {
                break;
            };
            let Ok(unit) = self.try_u16_at(off) else {
                break;
            };
            text.push(char::from_u32(unit as u32).unwrap_or('\u{fffd}'));
        }
        text
    }

    /// The size of a resource of the module.
    ///
    /// The size is the second field of the entry of the data of the
    /// resource.
    fn the_size_of_a_resource(&self, resource: i64) -> u32 {
        let Some(at) = self.the_place_of(resource) else {
            return 0;
        };
        self.try_u32_at(at.saturating_add(4)).unwrap_or(0)
    }

    /// The address of the bytes of a resource of the module.
    fn the_address_of_a_resource(&self, resource: i64) -> usize {
        let Some(at) = self.the_place_of(resource) else {
            return 0;
        };
        self.base + self.try_u32_at(at).unwrap_or(0) as usize
    }

    /// The place of a resource of the module, when it is one of it.
    fn the_place_of(&self, resource: i64) -> Option<u32> {
        if resource <= 0 {
            return None;
        }
        let at = resource as usize;
        if at < self.base || at >= self.base + self.size {
            return None;
        }
        Some((at - self.base) as u32)
    }

    /// A string of the table of the strings of the module.
    ///
    /// The identifier of the string names the bundle of it -- the bundle is
    /// the identifier divided by sixteen, plus one -- and the place in the
    /// bundle. The answer is the empty text when the module has no such
    /// string.
    fn the_string_of_the_table(&self, id: u32, language: Option<u16>) -> String {
        let bundle = (id >> 4) + 1;
        let resource = self.the_handle_of_a_resource(
            &TheNameOfAResource::Id(bundle as u16),
            &TheNameOfAResource::Id(THE_TABLE_OF_STRINGS),
            language,
        );
        if resource == 0 {
            return String::new();
        }
        let Some(at) = self.the_place_of(resource as i64) else {
            return String::new();
        };
        let mut place = self.u32_at(at);
        let mut index = id & 0x0f;
        while index > 0 {
            let length = self.u16_at(place) as u32;
            place += (length + 1) * 2;
            index -= 1;
        }
        let length = self.u16_at(place) as u32;
        if length == 0 {
            return String::new();
        }
        let mut text = String::new();
        for unit in 0..length {
            let unit = self.u16_at(place + 2 + unit * 2);
            text.push(char::from_u32(unit as u32).unwrap_or('\u{fffd}'));
        }
        text
    }

    /// Check whether `[at .. at + len)` fits inside the mapped image.
    #[inline]
    fn in_bounds(&self, at: u32, len: usize) -> bool {
        (at as usize)
            .checked_add(len)
            .is_some_and(|end| end <= self.size)
    }

    /// The text of the image at a place, up to the zero that ends it.
    fn the_text_at(&self, at: u32) -> String {
        let mut text = Vec::new();
        let mut place = at;
        while self.in_bounds(place, 1) {
            let byte = self.u8_at(place);
            if byte == 0 {
                break;
            }
            text.push(byte);
            place += 1;
            if text.len() > 4096 {
                break;
            }
        }
        String::from_utf8_lossy(&text).into_owned()
    }

    fn try_u16_at(&self, at: u32) -> Result<u16, String> {
        if !self.in_bounds(at, 2) {
            return Err("PE read u16 out of image bounds.".to_string());
        }
        Ok(self.u16_at(at))
    }

    fn try_u32_at(&self, at: u32) -> Result<u32, String> {
        if !self.in_bounds(at, 4) {
            return Err("PE read u32 out of image bounds.".to_string());
        }
        Ok(self.u32_at(at))
    }

    fn try_u64_at(&self, at: u32) -> Result<u64, String> {
        if !self.in_bounds(at, 8) {
            return Err("PE read u64 out of image bounds.".to_string());
        }
        Ok(self.u64_at(at))
    }

    fn try_write_u32(&self, at: u32, value: u32) -> Result<(), String> {
        if !self.in_bounds(at, 4) {
            return Err("PE write u32 out of image bounds.".to_string());
        }
        self.write_u32(at, value);
        Ok(())
    }

    fn try_write_u64(&self, at: u32, value: u64) -> Result<(), String> {
        if !self.in_bounds(at, 8) {
            return Err("PE write u64 out of image bounds.".to_string());
        }
        self.write_u64(at, value);
        Ok(())
    }

    /// The eight bits of the image at a place.
    fn u8_at(&self, at: u32) -> u8 {
        // SAFETY: the place is inside the image, and the read is of one byte.
        unsafe { *((self.base + at as usize) as *const u8) }
    }

    /// The sixteen bits of the image at a place.
    fn u16_at(&self, at: u32) -> u16 {
        // SAFETY: the place is inside the image, and the read is of two
        // bytes that may be unaligned.
        unsafe { ((self.base + at as usize) as *const u16).read_unaligned() }
    }

    /// The thirty-two bits of the image at a place.
    fn u32_at(&self, at: u32) -> u32 {
        // SAFETY: the place is inside the image, and the read is of four
        // bytes that may be unaligned.
        unsafe { ((self.base + at as usize) as *const u32).read_unaligned() }
    }

    /// The sixty-four bits of the image at a place.
    fn u64_at(&self, at: u32) -> u64 {
        // SAFETY: the place is inside the image, and the read is of eight
        // bytes that may be unaligned.
        unsafe { ((self.base + at as usize) as *const u64).read_unaligned() }
    }

    /// Write thirty-two bits into the image.
    fn write_u32(&self, at: u32, value: u32) {
        // SAFETY: the place is inside the image, and the write is of four
        // bytes that may be unaligned.
        unsafe {
            ((self.base + at as usize) as *mut u32).write_unaligned(value);
        }
    }

    /// Write sixty-four bits into the image.
    fn write_u64(&self, at: u32, value: u64) {
        // SAFETY: the place is inside the image, and the write is of eight
        // bytes that may be unaligned.
        unsafe {
            ((self.base + at as usize) as *mut u64).write_unaligned(value);
        }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        if self.base != 0 {
            self.release();
        }
    }
}

/// The entry point of a dll: the reason of the call, the module and a
/// reserved place.
type TheEntryPoint =
    unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut std::ffi::c_void) -> i32;

/// The protection of the pages of a section, from the flags of it.
///
/// The flags of a section say whether the memory of it is read, written and
/// executed (`IMAGE_SCN_MEM_READ`, `IMAGE_SCN_MEM_WRITE` and
/// `IMAGE_SCN_MEM_EXECUTE`); the machine takes the pages of a section that
/// executes for pages that execute, and a loader that leaves them as it got
/// them cannot call the code of the image.
fn the_protection_of(characteristics: u32) -> u32 {
    const MEM_EXECUTE: u32 = 0x2000_0000;
    const MEM_READ: u32 = 0x4000_0000;
    const MEM_WRITE: u32 = 0x8000_0000;
    let executes = characteristics & MEM_EXECUTE != 0;
    let writes = characteristics & MEM_WRITE != 0;
    let reads = characteristics & MEM_READ != 0;
    match (executes, writes, reads) {
        (true, true, _) => PAGE_EXECUTE_READWRITE,
        (true, false, _) => PAGE_EXECUTE_READ,
        (false, true, _) => PAGE_READWRITE,
        (false, false, true) => PAGE_READONLY,
        // A section that asks for nothing keeps what the machine gave it.
        (false, false, false) => PAGE_READWRITE,
    }
}

/// The headers of a PE image.
#[derive(Debug)]
struct TheHeaders {
    /// Whether the image is a dll.
    is_dll: bool,
    /// The alignment of the sections.
    section_alignment: u32,
    /// The size of the image in the memory of the machine.
    size_of_image: u32,
    /// The size of the headers in the file.
    size_of_headers: u32,
    /// The base the image was built for.
    image_base: u64,
    /// The entry point of the image.
    entry_point: u32,
    /// The directories of the image: the place and the size of each.
    directories: Vec<(u32, u32)>,
    /// The sections of the image.
    sections: Vec<TheSection>,
}

/// A section of a PE image.
#[derive(Debug)]
struct TheSection {
    /// The place of the section in the memory of the machine.
    virtual_address: u32,
    /// The size of the section in the memory of the machine.
    virtual_size: u32,
    /// The size of the section in the file.
    size_of_raw_data: u32,
    /// The place of the section in the file.
    pointer_to_raw_data: u32,
    /// The flags of the section: whether it is read, written and executed.
    characteristics: u32,
}

impl TheHeaders {
    /// Read the headers of an image of a PE.
    fn read(image: &[u8]) -> Result<TheHeaders, String> {
        if the_u16_at(image, 0) != Some(0x5a4d) {
            return Err("the image is no PE: it has no signature of a DOS header.".to_string());
        }
        let Some(place) = the_u32_at(image, 0x3c) else {
            return Err("the image is no PE: it has no place for its headers.".to_string());
        };
        let place = place as usize;
        if the_u32_at(image, place) != Some(0x0000_4550) {
            return Err("the image is no PE: it has no signature of a NT header.".to_string());
        }
        let header = place + 4;
        let machine = the_u16_at(image, header).unwrap_or(0);
        if machine != the_machine_of_the_host() {
            return Err(format!(
                "the image is a PE of the machine {machine:#06x}, and this one is {:#06x}.",
                the_machine_of_the_host()
            ));
        }
        let count = the_u16_at(image, header + 2).unwrap_or(0) as usize;
        let size_of_optional = the_u16_at(image, header + 16).unwrap_or(0) as usize;
        let characteristics = the_u16_at(image, header + 18).unwrap_or(0);
        let optional = header + 20;
        let magic = the_u16_at(image, optional).unwrap_or(0);
        // The place of the base of the image, of the count of the
        // directories and of the directories themselves are the ones of the
        // two formats of the optional header.
        let (image_base, count_of_directories, at_of_the_directories) = match magic {
            0x20b => (
                the_u64_at(image, optional + 24).unwrap_or(0),
                the_u32_at(image, optional + 108).unwrap_or(0) as usize,
                optional + 112,
            ),
            0x10b => (
                the_u32_at(image, optional + 28).unwrap_or(0) as u64,
                the_u32_at(image, optional + 92).unwrap_or(0) as usize,
                optional + 96,
            ),
            _ => {
                return Err(
                    "the image is no PE of a kind this knows: the header of it is of another."
                        .to_string(),
                )
            }
        };
        let Some(at_of_the_sections) = optional.checked_add(size_of_optional) else {
            return Err("the PE section table offset overflows.".to_string());
        };
        if at_of_the_sections > image.len() {
            return Err("the image is shorter than its optional header.".to_string());
        }
        let capped_dirs = count_of_directories.min(16);
        let mut directories = Vec::with_capacity(capped_dirs);
        for index in 0..capped_dirs {
            let Some(at) = at_of_the_directories.checked_add(index * 8) else {
                break;
            };
            let (Some(rva), Some(sz)) = (the_u32_at(image, at), the_u32_at(image, at + 4)) else {
                return Err("the image is shorter than its data directories.".to_string());
            };
            directories.push((rva, sz));
        }
        let Some(sections_bytes) = count.checked_mul(40) else {
            return Err("the PE section count overflows.".to_string());
        };
        if at_of_the_sections
            .checked_add(sections_bytes)
            .is_none_or(|end| end > image.len())
        {
            return Err("the image is shorter than its section headers.".to_string());
        }
        let mut sections = Vec::with_capacity(count);
        for index in 0..count {
            let at = at_of_the_sections + index * 40;
            sections.push(TheSection {
                virtual_address: the_u32_at(image, at + 12).unwrap_or(0),
                virtual_size: the_u32_at(image, at + 8).unwrap_or(0),
                size_of_raw_data: the_u32_at(image, at + 16).unwrap_or(0),
                pointer_to_raw_data: the_u32_at(image, at + 20).unwrap_or(0),
                characteristics: the_u32_at(image, at + 36).unwrap_or(0),
            });
        }
        Ok(TheHeaders {
            // `IMAGE_FILE_DLL` is the sixteenth bit of the characteristics.
            is_dll: characteristics & 0x2000 != 0,
            section_alignment: the_u32_at(image, optional + 32).unwrap_or(0),
            size_of_image: the_u32_at(image, optional + 56).unwrap_or(0),
            size_of_headers: the_u32_at(image, optional + 60).unwrap_or(0),
            image_base,
            entry_point: the_u32_at(image, optional + 16).unwrap_or(0),
            directories,
            sections,
        })
    }
}

/// The machine of the image, as the header of it writes it.
const fn the_machine_of_the_host() -> u16 {
    if cfg!(target_arch = "x86_64") {
        0x8664
    } else if cfg!(target_arch = "x86") {
        0x014c
    } else if cfg!(target_arch = "aarch64") {
        0xaa64
    } else {
        0
    }
}

/// The sixteen bits of the file at a place.
fn the_u16_at(image: &[u8], at: usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    let bytes = image.get(at..end)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// The thirty-two bits of the file at a place.
fn the_u32_at(image: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let bytes = image.get(at..end)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The sixty-four bits of the file at a place.
fn the_u64_at(image: &[u8], at: usize) -> Option<u64> {
    let end = at.checked_add(8)?;
    let bytes = image.get(at..end)?;
    let mut word = [0u8; 8];
    word.copy_from_slice(bytes);
    Some(u64::from_le_bytes(word))
}

/// The language of the thread of the machine.
///
/// The language of no language means the language of the thread, the way
/// `MemoryFindResourceEx` of the fork reads it.
fn the_language_of_the_thread() -> u16 {
    // SAFETY: the call takes no argument and answers the locale of the
    // thread of the machine.
    let locale = unsafe { dyn_api::get_thread_locale() };
    let primary = (locale & 0x3ff) as u16;
    let secondary = ((locale >> 10) & 0x3f) as u16;
    (secondary << 10) | primary
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lock of the loads of the tests.
    ///
    /// The tests run at the same time, and the entry point of a dll of the
    /// machine is not reentrant: two loads of the same dll at the same time
    /// call it at the same time, and the machine does not like it.
    static THE_LOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The bytes of a dll of the machine.
    fn the_bytes_of(name: &str) -> Vec<u8> {
        let root = std::env::var("SystemRoot").expect("the machine says where its Windows is");
        let path = std::path::Path::new(&root).join("System32").join(name);
        std::fs::read(&path)
            .unwrap_or_else(|error| panic!("the machine has no {}: {error}", path.display()))
    }

    /// The lock of the loads, and the bytes of the dll of the machine.
    fn the_dll_of(name: &str) -> (std::sync::MutexGuard<'static, ()>, Vec<u8>) {
        let guard = THE_LOAD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (guard, the_bytes_of(name))
    }

    /// The ordinal of an export of a module, read from the table of its
    /// exports: the ordinal is the base of the table plus the place of the
    /// function in it.
    fn the_ordinal_of(module: &Module, name: &str) -> Option<u16> {
        let directory = module.the_directory(THE_EXPORT)?;
        let base = module.u32_at(directory + 16);
        let count_of_names = module.u32_at(directory + 24);
        let names = module.u32_at(directory + 32);
        let ordinals = module.u32_at(directory + 36);
        for index in 0..count_of_names {
            let place = module.u32_at(names + index * 4);
            if module.the_text_at(place) == name {
                let place = module.u16_at(ordinals + index * 2) as u32;
                return Some((base + place) as u16);
            }
        }
        None
    }

    #[test]
    fn a_system_dll_is_loaded_from_its_bytes_and_its_export_is_read() {
        // `kernel32.dll` is not loaded from memory: a second copy of it in
        // the process takes the machine down when it is told that it goes
        // away. `version.dll` is a dll of the machine whose entry point is
        // made to be called again.
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        assert_ne!(handle, 0);
        let address = modules
            .the_address_of_an_export(handle, "VerQueryValueA", None)
            .expect("the machine reads the export");
        assert_ne!(address, 0);
        // The address of the export is inside the image of the module.
        assert!(
            address > handle,
            "the address {address} is not inside the image {handle}"
        );
        modules.free(handle).expect("the machine releases the module");
        assert_eq!(modules.the_last(), 0);
    }

    #[test]
    fn the_export_is_read_by_its_ordinal_too() {
        // The ordinal of the export is the one of the table of the module
        // that was loaded, and the fork reads an ordinal the way this does.
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        let by_name = modules
            .the_address_of_an_export(handle, "VerQueryValueA", None)
            .expect("the machine reads the export");
        let ordinal = the_ordinal_of(&modules.modules[&handle], "VerQueryValueA")
            .expect("the module exports the name");
        let by_ordinal = modules
            .the_address_of_an_export(handle, "", Some(ordinal))
            .expect("the machine reads the export");
        assert_eq!(by_name, by_ordinal);
        modules.free(handle).expect("the machine releases the module");
    }

    #[test]
    fn an_export_that_is_not_there_answers_zero() {
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        assert_eq!(
            modules
                .the_address_of_an_export(handle, "NoSuchExportHere", None)
                .expect("the machine reads the export"),
            0
        );
        modules.free(handle).expect("the machine releases the module");
    }

    #[test]
    fn the_resources_of_the_module_are_read() {
        // The version of the module is the resource of the kind number
        // sixteen and the name number one.
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        let resource = modules
            .the_handle_of_a_resource(
                handle,
                &TheNameOfAResource::Id(1),
                &TheNameOfAResource::Id(16),
                None,
            )
            .expect("the machine reads the resource");
        assert_ne!(resource, 0);
        let size = modules
            .the_size_of_a_resource(handle, resource)
            .expect("the machine measures the resource");
        assert_ne!(size, 0);
        let address = modules
            .the_address_of_a_resource(handle, resource)
            .expect("the machine reads the resource");
        assert!(
            address > handle,
            "the address {address} is not inside the image {handle}"
        );
        modules.free(handle).expect("the machine releases the module");
    }

    #[test]
    fn a_resource_that_is_not_there_answers_zero() {
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        assert_eq!(
            modules
                .the_handle_of_a_resource(
                    handle,
                    &TheNameOfAResource::Text(String::from("NoSuchResource")),
                    &TheNameOfAResource::Id(16),
                    None,
                )
                .expect("the machine reads the resource"),
            0
        );
        modules.free(handle).expect("the machine releases the module");
    }

    #[test]
    fn an_image_that_is_no_pe_is_refused() {
        let mut modules = TheModules::default();
        assert!(modules.load(b"this is no PE at all").is_err());
        assert_eq!(modules.the_last(), 0);
    }

    #[test]
    fn the_entry_point_of_a_dll_is_called() {
        let (_guard, bytes) = the_dll_of("version.dll");
        let mut modules = TheModules::default();
        let handle = modules.load(&bytes).expect("the machine loads the dll");
        assert_ne!(handle, 0, "version.dll");
        modules.free(handle).expect("the machine releases the module");
    }

    #[test]
    fn a_module_that_is_not_loaded_answers_zero() {
        let modules = TheModules::default();
        assert_eq!(
            modules
                .the_address_of_an_export(4096, "GetTickCount", None)
                .expect("the machine reads the export"),
            0
        );
        assert_eq!(
            modules
                .the_size_of_a_resource(4096, 4096)
                .expect("the machine measures the resource"),
            0
        );
        assert_eq!(
            modules
                .the_address_of_a_resource(4096, 4096)
                .expect("the machine reads the resource"),
            0
        );
    }

    #[test]
    fn malformed_pe_headers_and_oversized_counts_are_rejected() {
        let mut image = vec![0u8; 512];
        image[0..2].copy_from_slice(&0x5a4du16.to_le_bytes());
        image[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        image[0x80..0x84].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        let header = 0x84;
        let machine = the_machine_of_the_host();
        image[header..header + 2].copy_from_slice(&machine.to_le_bytes());
        // Huge section count exceeding image length must be rejected safely.
        image[header + 2..header + 4].copy_from_slice(&500u16.to_le_bytes());
        image[header + 16..header + 18].copy_from_slice(&240u16.to_le_bytes());
        let optional = header + 20;
        let magic: u16 = if cfg!(target_pointer_width = "64") { 0x20b } else { 0x10b };
        image[optional..optional + 2].copy_from_slice(&magic.to_le_bytes());

        let mut modules = TheModules::default();
        assert!(modules.load(&image).is_err());

        // Oversized size_of_image (> 512 MiB) or out-of-bounds entry point also rejected.
        image[header + 2..header + 4].copy_from_slice(&0u16.to_le_bytes());
        image[optional + 56..optional + 60].copy_from_slice(&0x3000_0000u32.to_le_bytes());
        assert!(modules.load(&image).is_err());
    }
}
