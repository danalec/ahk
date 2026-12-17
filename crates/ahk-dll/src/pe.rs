//! The reader of a PE image: the export table, the machine and the version
//! resource of a binary, **without running it**.
//!
//! The phase H8 of the plan ([docs/dialects/ahk-h-dialect.md](../../../docs/dialects/ahk-h-dialect.md))
//! measures the C ABI of the two forks. A measurement that runs the binary
//! of the fork is not a measurement this phase may make: the exports are
//! read out of the file. This module is that reader, and it is the whole of
//! the parsing the tree needs for it.
//!
//! # What it reads
//!
//! | | |
//! |---|---|
//! | the machine | `IMAGE_FILE_HEADER.Machine`, and the magic of the optional header |
//! | the sections | the table, for the place of a relative address and for its flags |
//! | the exports | the export directory: every name, its ordinal, its address, and the forwarder when it has one |
//! | the version | the `RT_VERSION` resource: the strings of `StringFileInfo` |
//!
//! # Nothing here trusts its input
//!
//! A binary arrives from a disk that another session may be writing. Every
//! read is bounded by the bytes that are there, an offset that does not fit
//! is an error with the reason, and no read is made for a size the file does
//! not hold.

use std::collections::HashSet;
use std::string::String;
use std::vec::Vec;

/// The signature of a PE: `PE\0\0`, at the place the DOS header names.
const THE_SIGNATURE: [u8; 4] = [b'P', b'E', 0, 0];
/// The magic of an optional header of thirty-two bits.
const THE_PE32: u16 = 0x10b;
/// The magic of an optional header of sixty-four bits.
const THE_PE32_PLUS: u16 = 0x20b;
/// The number of the data directory of the exports.
const THE_DIRECTORY_OF_THE_EXPORTS: usize = 0;
/// The number of the data directory of the resources.
const THE_DIRECTORY_OF_THE_RESOURCES: usize = 2;
/// The number of the data directories a header of thirty-two bits holds.
const THE_DIRECTORIES_OF_THE_PE32: usize = 16;
/// The number of the data directories a header of sixty-four bits holds.
const THE_DIRECTORIES_OF_THE_PE32_PLUS: usize = 16;
/// The flag of a file that is a dynamic library.
const THE_DLL: u16 = 0x2000;
/// The flag of a section that holds code.
const THE_CODE_OF_A_SECTION: u32 = 0x0000_0020;
/// The flag of a section that is written at run time.
const THE_WRITE_OF_A_SECTION: u32 = 0x8000_0000;
/// The type of the resource that holds the version of a binary.
const THE_RESOURCE_OF_THE_VERSION: u32 = 16;
/// The signature of the fixed part of a version resource.
const THE_FIXED_VERSION: u32 = 0xfeef_04bd;

/// The reason a read is refused, as the reader gives it.
fn the_reason(what: &str) -> String {
    format!("the PE is not readable: {what}")
}

/// A little-endian `u16` at a place, when the bytes are there.
fn the_u16(bytes: &[u8], at: usize) -> Result<u16, String> {
    let end = at
        .checked_add(2)
        .ok_or_else(|| the_reason("a word offset overflowed"))?;
    let pair = bytes
        .get(at..end)
        .ok_or_else(|| the_reason("a word is outside the file"))?;
    Ok(u16::from_le_bytes([pair[0], pair[1]]))
}

/// A little-endian `u32` at a place, when the bytes are there.
fn the_u32(bytes: &[u8], at: usize) -> Result<u32, String> {
    let end = at
        .checked_add(4)
        .ok_or_else(|| the_reason("a double word offset overflowed"))?;
    let four = bytes
        .get(at..end)
        .ok_or_else(|| the_reason("a double word is outside the file"))?;
    Ok(u32::from_le_bytes([four[0], four[1], four[2], four[3]]))
}

/// A text that ends with a NUL, as the bytes hold it.
fn the_text(bytes: &[u8], at: usize) -> Option<String> {
    let rest = bytes.get(at..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

/// A section of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The name of the section, without the NULs that pad it.
    pub name: String,
    /// The relative address the section is mapped at.
    pub address: u32,
    /// The size the section has in memory.
    pub size_in_memory: u32,
    /// The place of the bytes of the section in the file.
    pub place_in_the_file: u32,
    /// The size of the bytes of the section in the file.
    pub size_in_the_file: u32,
    /// The flags of the section.
    pub flags: u32,
}

impl Section {
    /// Whether the relative address is one of this section.
    pub fn holds(&self, rva: u32) -> bool {
        let size = self.size_in_memory.max(self.size_in_the_file);
        rva >= self.address && rva < self.address.saturating_add(size)
    }

    /// The place of a relative address in the file, when the section has
    /// the bytes of it.
    pub fn place_of(&self, rva: u32) -> Option<usize> {
        if !self.holds(rva) {
            return None;
        }
        let inside = rva - self.address;
        if inside >= self.size_in_the_file {
            return None;
        }
        (self.place_in_the_file as usize).checked_add(inside as usize)
    }

    /// Whether the section holds code.
    pub fn is_code(&self) -> bool {
        self.flags & THE_CODE_OF_A_SECTION != 0
    }

    /// Whether the section is written at run time: the address of a data
    /// export is in one of these, and the address of a function is not.
    pub fn is_written(&self) -> bool {
        self.flags & THE_WRITE_OF_A_SECTION != 0
    }
}

/// An export of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// The name of the export, when it has one: an export of an ordinal
    /// alone has none.
    pub name: Option<String>,
    /// The ordinal of the export: the place in the table of addresses and
    /// the base of the directory.
    pub ordinal: u16,
    /// The relative address of the export.
    pub address: u32,
    /// The name of the section the address is in.
    pub section: Option<String>,
    /// The text of the forwarder, when the export is one: the address lies
    /// in the export directory itself and names a module and a symbol.
    pub forwarder: Option<String>,
    /// Whether the address is in a section that is written at run time: the
    /// mark of a data export, as far as the file can tell.
    pub is_data: bool,
}

/// A PE image, as the file holds it.
#[derive(Debug, Clone)]
pub struct Image<'a> {
    bytes: &'a [u8],
    machine: u16,
    flags: u16,
    is_64: bool,
    sections: Vec<Section>,
    directories: Vec<(u32, u32)>,
}

impl<'a> Image<'a> {
    /// Read the headers of an image.
    pub fn parse(bytes: &'a [u8]) -> Result<Image<'a>, String> {
        let lfanew = the_u32(bytes, 0x3c)? as usize;
        let sig_end = lfanew
            .checked_add(4)
            .ok_or_else(|| the_reason("the PE header offset overflowed"))?;
        if bytes.get(lfanew..sig_end) != Some(THE_SIGNATURE.as_slice()) {
            return Err(the_reason("the signature of the PE is not there"));
        }
        let coff = sig_end;
        let machine = the_u16(bytes, coff)?;
        let sections_count = the_u16(bytes, coff.checked_add(2).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let size_of_the_optional = the_u16(bytes, coff.checked_add(16).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let flags = the_u16(bytes, coff.checked_add(18).ok_or_else(|| the_reason("offset overflow"))?)?;
        let optional = coff
            .checked_add(20)
            .ok_or_else(|| the_reason("the optional header offset overflowed"))?;
        let magic = the_u16(bytes, optional)?;
        let is_64 = match magic {
            THE_PE32 => false,
            THE_PE32_PLUS => true,
            _ => return Err(the_reason("the magic of the optional header is not one")),
        };
        // The data directories begin after the fixed part of the optional
        // header: ninety-six bytes for thirty-two bits and one hundred and
        // twelve for sixty-four.
        let fixed_part = if is_64 { 112 } else { 96 };
        if size_of_the_optional < fixed_part {
            return Err(the_reason("the optional header is shorter than its fixed part"));
        }
        let first_directory = optional
            .checked_add(fixed_part)
            .ok_or_else(|| the_reason("the data directory offset overflowed"))?;
        let max_dirs = if is_64 {
            THE_DIRECTORIES_OF_THE_PE32_PLUS
        } else {
            THE_DIRECTORIES_OF_THE_PE32
        };
        let rva_sizes_at = optional
            .checked_add(if is_64 { 108 } else { 92 })
            .ok_or_else(|| the_reason("NumberOfRvaAndSizes offset overflowed"))?;
        let declared_dirs = the_u32(bytes, rva_sizes_at)? as usize;
        let fit_in_optional = size_of_the_optional.saturating_sub(fixed_part) / 8;
        let count_of_the_directories = declared_dirs.min(fit_in_optional).min(max_dirs);
        let mut directories = Vec::with_capacity(count_of_the_directories);
        for index in 0..count_of_the_directories {
            let at = first_directory
                .checked_add(index * 8)
                .ok_or_else(|| the_reason("directory entry offset overflowed"))?;
            let address = the_u32(bytes, at)?;
            let size = the_u32(bytes, at + 4)?;
            directories.push((address, size));
        }
        let table = optional
            .checked_add(size_of_the_optional)
            .ok_or_else(|| the_reason("the section table offset overflowed"))?;
        let table_bytes = sections_count
            .checked_mul(40)
            .ok_or_else(|| the_reason("the section table size overflowed"))?;
        if table_bytes > bytes.len().saturating_sub(table) {
            return Err(the_reason("the section headers are outside the file"));
        }
        let mut sections = Vec::with_capacity(sections_count);
        for index in 0..sections_count {
            let at = table + index * 40;
            let name = bytes
                .get(at..at + 8)
                .map(|name| {
                    let end = name.iter().position(|byte| *byte == 0).unwrap_or(8);
                    String::from_utf8_lossy(&name[..end]).into_owned()
                })
                .ok_or_else(|| the_reason("a section header is outside the file"))?;
            sections.push(Section {
                name,
                size_in_memory: the_u32(bytes, at + 8)?,
                address: the_u32(bytes, at + 12)?,
                size_in_the_file: the_u32(bytes, at + 16)?,
                place_in_the_file: the_u32(bytes, at + 20)?,
                flags: the_u32(bytes, at + 36)?,
            });
        }
        Ok(Image {
            bytes,
            machine,
            flags,
            is_64,
            sections,
            directories,
        })
    }

    /// The machine of the image, as the COFF header holds it.
    pub fn machine(&self) -> u16 {
        self.machine
    }

    /// The name of the machine of the image.
    pub fn machine_name(&self) -> &'static str {
        match self.machine {
            0x014c => "i386",
            0x0166 => "mips",
            0x01a2 => "sh3",
            0x01c0 => "arm",
            0x01c4 => "armnt",
            0xaa64 => "arm64",
            0x8664 => "x86-64",
            _ => "another machine",
        }
    }

    /// Whether the image is of sixty-four bits.
    pub fn is_64(&self) -> bool {
        self.is_64
    }

    /// Whether the image is a dynamic library.
    pub fn is_dll(&self) -> bool {
        self.flags & THE_DLL != 0
    }

    /// The sections of the image.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The section a relative address is in.
    pub fn section_of(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|section| section.holds(rva))
    }

    /// The place of a relative address in the file.
    pub fn place_of(&self, rva: u32) -> Option<usize> {
        self.sections
            .iter()
            .find_map(|section| section.place_of(rva))
    }

    /// The bytes at a relative address, `size` of them at most.
    fn the_bytes_at(&self, rva: u32, size: usize) -> Option<&'a [u8]> {
        let place = self.place_of(rva)?;
        let end = place.checked_add(size)?;
        self.bytes.get(place..end)
    }

    /// The name of the library the export directory belongs to.
    pub fn library_name(&self) -> Option<String> {
        let (address, size) = *self.directories.get(THE_DIRECTORY_OF_THE_EXPORTS)?;
        if address == 0 || size == 0 {
            return None;
        }
        let at = self.place_of(address)?.checked_add(12)?;
        let name = the_u32(self.bytes, at).ok()?;
        the_text(self.bytes, self.place_of(name)?)
    }

    /// The exports of the image, in the order of the table of names: the
    /// order a tool that lists an export table walks them in.
    pub fn exports(&self) -> Result<Vec<Export>, String> {
        let (address, size) = *self
            .directories
            .get(THE_DIRECTORY_OF_THE_EXPORTS)
            .ok_or_else(|| the_reason("the header holds no directory of exports"))?;
        if address == 0 || size == 0 {
            return Ok(Vec::new());
        }
        let table = self
            .place_of(address)
            .ok_or_else(|| the_reason("the export directory is outside the sections"))?;
        let base = the_u16(self.bytes, table.checked_add(16).ok_or_else(|| the_reason("offset overflow"))?)?;
        let count_of_the_functions = the_u32(self.bytes, table.checked_add(20).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let count_of_the_names = the_u32(self.bytes, table.checked_add(24).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let address_of_the_functions = the_u32(self.bytes, table.checked_add(28).ok_or_else(|| the_reason("offset overflow"))?)?;
        let address_of_the_names = the_u32(self.bytes, table.checked_add(32).ok_or_else(|| the_reason("offset overflow"))?)?;
        let address_of_the_ordinals = the_u32(self.bytes, table.checked_add(36).ok_or_else(|| the_reason("offset overflow"))?)?;
        let functions = self
            .place_of(address_of_the_functions)
            .ok_or_else(|| the_reason("the table of addresses is outside the sections"))?;
        let names = self
            .place_of(address_of_the_names)
            .ok_or_else(|| the_reason("the table of names is outside the sections"))?;
        let ordinals = self
            .place_of(address_of_the_ordinals)
            .ok_or_else(|| the_reason("the table of ordinals is outside the sections"))?;
        let max_functions = self.bytes.len().saturating_sub(functions) / 4;
        let max_names = self.bytes.len().saturating_sub(names) / 4;
        let max_ordinals = self.bytes.len().saturating_sub(ordinals) / 2;
        if count_of_the_functions > max_functions
            || count_of_the_names > max_names
            || count_of_the_names > max_ordinals
        {
            return Err(the_reason("the export directory counts exceed the image bounds"));
        }
        let mut out = Vec::with_capacity(count_of_the_names);
        for index in 0..count_of_the_names {
            let name_rva = the_u32(self.bytes, names + index * 4)?;
            let name = match self.place_of(name_rva).and_then(|at| the_text(self.bytes, at)) {
                Some(name) => name,
                None => continue,
            };
            let place = the_u16(self.bytes, ordinals + index * 2)? as usize;
            if place >= count_of_the_functions {
                return Err(the_reason("a name names no address of the table"));
            }
            let rva = the_u32(self.bytes, functions + place * 4)?;
            let section = self.section_of(rva).map(|section| section.name.clone());
            // An address inside the export directory itself is a forwarder,
            // and the bytes there are the module and the symbol it names.
            let forwarder = (rva >= address && rva < address.saturating_add(size))
                .then(|| self.place_of(rva).and_then(|at| the_text(self.bytes, at)))
                .flatten();
            let is_data = self
                .section_of(rva)
                .map(|section| section.is_written() && !section.is_code())
                .unwrap_or(false);
            out.push(Export {
                name: Some(name),
                ordinal: base.wrapping_add(place as u16),
                address: rva,
                section,
                forwarder,
                is_data,
            });
        }
        Ok(out)
    }

    /// The exports that have no name, by the ordinal alone: the places of
    /// the table of addresses that no name of the table names.
    pub fn the_ordinals_without_a_name(&self) -> Result<Vec<u16>, String> {
        let (address, size) = *self
            .directories
            .get(THE_DIRECTORY_OF_THE_EXPORTS)
            .ok_or_else(|| the_reason("the header holds no directory of exports"))?;
        if address == 0 || size == 0 {
            return Ok(Vec::new());
        }
        let table = self
            .place_of(address)
            .ok_or_else(|| the_reason("the export directory is outside the sections"))?;
        let base = the_u16(self.bytes, table.checked_add(16).ok_or_else(|| the_reason("offset overflow"))?)?;
        let count_of_the_functions = the_u32(self.bytes, table.checked_add(20).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let count_of_the_names = the_u32(self.bytes, table.checked_add(24).ok_or_else(|| the_reason("offset overflow"))?)? as usize;
        let address_of_the_functions = the_u32(self.bytes, table.checked_add(28).ok_or_else(|| the_reason("offset overflow"))?)?;
        let address_of_the_ordinals = the_u32(self.bytes, table.checked_add(36).ok_or_else(|| the_reason("offset overflow"))?)?;
        let functions = self
            .place_of(address_of_the_functions)
            .ok_or_else(|| the_reason("the table of addresses is outside the sections"))?;
        let ordinals = self
            .place_of(address_of_the_ordinals)
            .ok_or_else(|| the_reason("the table of ordinals is outside the sections"))?;
        let max_functions = self.bytes.len().saturating_sub(functions) / 4;
        let max_ordinals = self.bytes.len().saturating_sub(ordinals) / 2;
        if count_of_the_functions > max_functions || count_of_the_names > max_ordinals {
            return Err(the_reason("the export directory counts exceed the image bounds"));
        }
        let mut named = vec![false; count_of_the_functions];
        for index in 0..count_of_the_names {
            let place = the_u16(self.bytes, ordinals + index * 2)? as usize;
            if let Some(flag) = named.get_mut(place) {
                *flag = true;
            }
        }
        let mut out = Vec::new();
        for (place, is_named) in named.iter().enumerate() {
            if !is_named && the_u32(self.bytes, functions + place * 4)? != 0 {
                out.push(base.wrapping_add(place as u16));
            }
        }
        Ok(out)
    }

    /// The bytes of every `RT_VERSION` resource of the image.
    fn the_version_resources(&self) -> Vec<&'a [u8]> {
        const MAX_VERSION_LEAVES: usize = 1024;
        let mut out = Vec::new();
        let Some((address, size)) = self.directories.get(THE_DIRECTORY_OF_THE_RESOURCES).copied()
        else {
            return out;
        };
        if address == 0 || size == 0 {
            return out;
        }
        let Some(root) = self.place_of(address) else {
            return out;
        };
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(root);
        let mut leaves = 0usize;
        for entry in the_entries_of_a_directory(self.bytes, root) {
            if entry.0 & 0x7fff_ffff != THE_RESOURCE_OF_THE_VERSION {
                continue;
            }
            // The type names the resource: the name below it, and the
            // language below the name, hold the bytes.
            let Some(named) = the_place_of_an_entry(self.bytes, root, entry.1) else {
                continue;
            };
            if !visited_dirs.insert(named) {
                continue;
            }
            for name in the_entries_of_a_directory(self.bytes, named) {
                let Some(language) = the_place_of_an_entry(self.bytes, root, name.1) else {
                    continue;
                };
                if !visited_dirs.insert(language) {
                    continue;
                }
                for data in the_entries_of_a_directory(self.bytes, language) {
                    if leaves >= MAX_VERSION_LEAVES {
                        return out;
                    }
                    leaves += 1;
                    let Some(leaf) = the_place_of_an_entry(self.bytes, root, data.1) else {
                        continue;
                    };
                    let Ok(data_rva) = the_u32(self.bytes, leaf) else {
                        continue;
                    };
                    let Some(size_at) = leaf.checked_add(4) else {
                        continue;
                    };
                    let Ok(data_size) = the_u32(self.bytes, size_at) else {
                        continue;
                    };
                    if let Some(bytes) = self.the_bytes_at(data_rva, data_size as usize) {
                        out.push(bytes);
                    }
                }
            }
        }
        out
    }

    /// The strings of the version resource: the pairs of a name and a value
    /// of every `StringTable` of it. A binary without the resource answers
    /// nothing.
    pub fn version_strings(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for bytes in self.the_version_resources() {
            out.extend(the_strings_of_a_version(bytes));
        }
        out
    }

    /// The numbers of the fixed part of the version resource: the version
    /// of the file and the version of the product, each one four numbers of
    /// sixteen bits. A binary without the resource, or one whose resource
    /// is not the one of the machine, answers nothing.
    pub fn the_fixed_version(&self) -> Option<TheVersion> {
        for bytes in self.the_version_resources() {
            let Some(block) = the_block(bytes, 0) else {
                continue;
            };
            if the_u32(bytes, block.value).ok()? != THE_FIXED_VERSION {
                continue;
            }
            let file = block.value.checked_add(8).and_then(|o| the_u32(bytes, o).ok())?;
            let file_low = block.value.checked_add(12).and_then(|o| the_u32(bytes, o).ok())?;
            let product = block.value.checked_add(16).and_then(|o| the_u32(bytes, o).ok())?;
            let product_low = block.value.checked_add(20).and_then(|o| the_u32(bytes, o).ok())?;
            return Some(TheVersion {
                file: the_four(file, file_low),
                product: the_four(product, product_low),
            });
        }
        None
    }
}

/// The four numbers of a version of the machine: the high word of the first
/// double word and its low word, then the two of the second.
fn the_four(high: u32, low: u32) -> [u16; 4] {
    [
        (high >> 16) as u16,
        (high & 0xffff) as u16,
        (low >> 16) as u16,
        (low & 0xffff) as u16,
    ]
}

/// The numbers of the fixed part of a version resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TheVersion {
    /// The version of the file: major, minor, build, revision.
    pub file: [u16; 4],
    /// The version of the product: major, minor, build, revision.
    pub product: [u16; 4],
}

/// The entries of a resource directory: the number of the type, of the name
/// or of the language, and the place it names.
fn the_entries_of_a_directory(bytes: &[u8], at: usize) -> Vec<(u32, u32)> {
    const MAX_DIR_ENTRIES: usize = 1024;
    let mut out = Vec::new();
    let Some(named_at) = at.checked_add(12) else {
        return out;
    };
    let Some(id_at) = at.checked_add(14) else {
        return out;
    };
    let Ok(named) = the_u16(bytes, named_at) else {
        return out;
    };
    let Ok(identified) = the_u16(bytes, id_at) else {
        return out;
    };
    let total = (named as usize).saturating_add(identified as usize).min(MAX_DIR_ENTRIES);
    for index in 0..total {
        let Some(entry) = at.checked_add(16).and_then(|base| base.checked_add(index * 8)) else {
            return out;
        };
        let Some(place_at) = entry.checked_add(4) else {
            return out;
        };
        let (Ok(name), Ok(place)) = (the_u32(bytes, entry), the_u32(bytes, place_at)) else {
            return out;
        };
        out.push((name, place));
    }
    out
}

/// The place an entry of a resource directory names: the directory below
/// it, or the leaf that holds the address and the size of the data. The
/// high bit of the place says which of the two it is, and the place itself
/// is counted from the beginning of the resource directory.
fn the_place_of_an_entry(bytes: &[u8], root: usize, place: u32) -> Option<usize> {
    let at = root.checked_add((place & 0x7fff_ffff) as usize)?;
    let end = at.checked_add(16)?;
    bytes.get(at..end).map(|_| at)
}

/// The strings of a version resource, by the blocks it holds.
fn the_strings_of_a_version(bytes: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(block) = the_block(bytes, 0) else {
        return out;
    };
    if block.key != "VS_VERSION_INFO" {
        return out;
    }
    let mut at = block.children;
    while at.checked_add(6).is_some_and(|end| end <= bytes.len()) {
        let Some(child) = the_block(bytes, at) else {
            break;
        };
        let Some(end_of_the_child) = at.checked_add(child.length) else {
            break;
        };
        if child.key == "StringFileInfo" {
            let mut table_at = child.children;
            while table_at.checked_add(6).is_some_and(|end| end <= end_of_the_child) {
                let Some(table) = the_block(bytes, table_at) else {
                    break;
                };
                if table.length == 0 || !is_the_key_of_a_table(&table.key) {
                    break;
                }
                let Some(end_of_the_table) = table_at.checked_add(table.length) else {
                    break;
                };
                let mut string_at = table.children;
                while string_at.checked_add(6).is_some_and(|end| end <= end_of_the_table) {
                    let Some(string) = the_block(bytes, string_at) else {
                        break;
                    };
                    if string.length == 0 {
                        break;
                    }
                    out.push((string.key.clone(), the_text_of_the_units(bytes, string.value)));
                    let Some(next) = string_at
                        .checked_add(string.length)
                        .and_then(|v| v.checked_add(3))
                        .map(|v| v & !3)
                    else {
                        break;
                    };
                    if next <= string_at {
                        break;
                    }
                    string_at = next;
                }
                let Some(next_table) = table_at
                    .checked_add(table.length)
                    .and_then(|v| v.checked_add(3))
                    .map(|v| v & !3)
                else {
                    break;
                };
                if next_table <= table_at {
                    break;
                }
                table_at = next_table;
            }
        }
        let Some(next_child) = at
            .checked_add(child.length.max(6))
            .and_then(|v| v.checked_add(3))
            .map(|v| v & !3)
        else {
            break;
        };
        if next_child <= at {
            break;
        }
        at = next_child;
    }
    out
}

/// Whether a key is the one of a table of strings: the language and the code
/// page of it, eight figures of sixteen. The `VarFileInfo` block of a
/// version resource is not one, and its `Translation` is not a string.
fn is_the_key_of_a_table(key: &str) -> bool {
    key.len() == 8 && key.chars().all(|character| character.is_ascii_hexdigit())
}

/// A block of a version resource: its key, the place of its value, the
/// place of its children and its length.
struct TheBlock {
    key: String,
    value: usize,
    children: usize,
    length: usize,
}

/// Read a block of a version resource at a place.
fn the_block(bytes: &[u8], at: usize) -> Option<TheBlock> {
    let length = the_u16(bytes, at).ok()? as usize;
    let block_end = at.checked_add(length)?;
    if length < 6 || block_end > bytes.len() {
        return None;
    }
    let value_length = the_u16(bytes, at.checked_add(2)?).ok()? as usize;
    let key_at = at.checked_add(6)?;
    let mut end = key_at;
    while end.checked_add(1).is_some_and(|next| next < block_end) {
        if bytes[end] == 0 && bytes[end + 1] == 0 {
            break;
        }
        end += 2;
    }
    let key = the_text_of_the_units(bytes, key_at);
    // The value and the children begin on a boundary of four bytes, counted
    // from the beginning of the resource.
    let after_the_key = end.checked_add(2)?;
    let value = after_the_key.checked_add((4 - after_the_key % 4) % 4)?;
    let is_text = the_u16(bytes, at.checked_add(4)?).ok()? == 1;
    let value_bytes = if is_text {
        value_length.checked_mul(2)?
    } else {
        value_length
    };
    let children = value.checked_add(value_bytes)?;
    let children = children.checked_add((4 - children % 4) % 4)?;
    Some(TheBlock {
        key,
        value,
        children,
        length,
    })
}

/// The text of the units of two bytes that begin at a place, up to the NUL
/// or to the end of the bytes.
fn the_text_of_the_units(bytes: &[u8], at: usize) -> String {
    let mut units = Vec::new();
    let mut place = at;
    while let Some(end) = place.checked_add(2)
        && let Some(pair) = bytes.get(place..end)
    {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
        place = end;
    }
    String::from_utf16_lossy(&units)
}

/// Every place a needle is found at, in the bytes of a file.
pub fn find_all(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || needle.len() > haystack.len() {
        return out;
    }
    let mut at = 0;
    while at + needle.len() <= haystack.len() {
        if &haystack[at..at + needle.len()] == needle {
            out.push(at);
            at += 1;
        } else {
            at += 1;
        }
    }
    out
}

/// The bytes of a text: the ASCII of it, and the units of two bytes of it.
pub fn the_bytes_of_a_text(text: &str) -> (Vec<u8>, Vec<u8>) {
    let ascii = text.as_bytes().to_vec();
    let wide: Vec<u8> = text
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    (ascii, wide)
}

/// The sixteen bytes of a GUID as a structure of the machine holds it:
/// `{A9863C65-8CD4-4069-893D-3B5A3DDFAE88}` is the text of one.
pub fn the_bytes_of_a_guid(text: &str) -> Option<[u8; 16]> {
    let trimmed = text.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let first = u32::from_str_radix(parts[0], 16).ok()?;
    let second = u16::from_str_radix(parts[1], 16).ok()?;
    let third = u16::from_str_radix(parts[2], 16).ok()?;
    if parts[3].len() != 4 || parts[4].len() != 12 {
        return None;
    }
    let fourth = u16::from_str_radix(parts[3], 16).ok()?;
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&first.to_le_bytes());
    out[4..6].copy_from_slice(&second.to_le_bytes());
    out[6..8].copy_from_slice(&third.to_le_bytes());
    out[8..10].copy_from_slice(&fourth.to_be_bytes());
    let tail = parts[4];
    if !tail.is_ascii() {
        return None;
    }
    for index in 0..6 {
        out[10 + index] = u8::from_str_radix(&tail[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic image: one section that holds the export directory, the
    /// tables of it and the names, so that the reader is asked the same
    /// questions a binary of the fork asks it.
    fn an_image() -> Vec<u8> {
        // The place the section is mapped at, and the place it has in the
        // file. The optional header is 240 bytes, the one of sixty-four
        // bits, and the section header follows it.
        const THE_ADDRESS: u32 = 0x1000;
        const THE_PLACE: u32 = 0x400;
        let mut out = vec![0u8; THE_PLACE as usize];
        out[0..2].copy_from_slice(b"MZ");
        out[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        out[0x80..0x84].copy_from_slice(&THE_SIGNATURE);
        let coff = 0x84;
        out[coff..coff + 2].copy_from_slice(&0x8664u16.to_le_bytes());
        out[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
        out[coff + 16..coff + 18].copy_from_slice(&240u16.to_le_bytes());
        out[coff + 18..coff + 20].copy_from_slice(&THE_DLL.to_le_bytes());
        let optional = coff + 20;
        out[optional..optional + 2].copy_from_slice(&THE_PE32_PLUS.to_le_bytes());
        out[optional + 108..optional + 112].copy_from_slice(&16u32.to_le_bytes());
        let directories = optional + 112;
        out[directories..directories + 4].copy_from_slice(&THE_ADDRESS.to_le_bytes());
        // The size of the directory covers the tables and the texts of the
        // names and of the forwarder, the way a linker writes it.
        out[directories + 4..directories + 8].copy_from_slice(&0x100u32.to_le_bytes());
        let table = optional + 240;
        out[table..table + 8].copy_from_slice(b".rdata\0\0");
        out[table + 8..table + 12].copy_from_slice(&0x200u32.to_le_bytes());
        out[table + 12..table + 16].copy_from_slice(&THE_ADDRESS.to_le_bytes());
        out[table + 16..table + 20].copy_from_slice(&0x200u32.to_le_bytes());
        out[table + 20..table + 24].copy_from_slice(&THE_PLACE.to_le_bytes());
        out[table + 36..table + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
        out.resize((THE_PLACE + 0x200) as usize, 0);

        // The export directory: two names, the first an ordinal of three
        // and the second a forwarder.
        let directory = THE_PLACE as usize;
        out[directory + 12..directory + 16].copy_from_slice(&(THE_ADDRESS + 0x40).to_le_bytes());
        out[directory + 16..directory + 18].copy_from_slice(&1u16.to_le_bytes());
        out[directory + 20..directory + 24].copy_from_slice(&3u32.to_le_bytes());
        out[directory + 24..directory + 28].copy_from_slice(&2u32.to_le_bytes());
        out[directory + 28..directory + 32].copy_from_slice(&(THE_ADDRESS + 0x60).to_le_bytes());
        out[directory + 32..directory + 36].copy_from_slice(&(THE_ADDRESS + 0x70).to_le_bytes());
        out[directory + 36..directory + 40].copy_from_slice(&(THE_ADDRESS + 0x78).to_le_bytes());
        // The addresses: the place of the first, a forwarder for the
        // second, and a third that no name names.
        out[directory + 0x60..directory + 0x64].copy_from_slice(&(THE_ADDRESS + 0x100).to_le_bytes());
        out[directory + 0x64..directory + 0x68].copy_from_slice(&(THE_ADDRESS + 0x90).to_le_bytes());
        out[directory + 0x68..directory + 0x6c].copy_from_slice(&(THE_ADDRESS + 0x110).to_le_bytes());
        // The names of the two, and the places of the table of ordinals.
        out[directory + 0x70..directory + 0x74].copy_from_slice(&(THE_ADDRESS + 0x80).to_le_bytes());
        out[directory + 0x74..directory + 0x78].copy_from_slice(&(THE_ADDRESS + 0x88).to_le_bytes());
        out[directory + 0x78..directory + 0x7a].copy_from_slice(&0u16.to_le_bytes());
        out[directory + 0x7a..directory + 0x7c].copy_from_slice(&1u16.to_le_bytes());
        out[directory + 0x80..directory + 0x88].copy_from_slice(b"ahkdll\0\0");
        out[directory + 0x88..directory + 0x90].copy_from_slice(b"ahktext\0");
        out[directory + 0x90..directory + 0x9c].copy_from_slice(b"other.other\0");
        out[directory + 0x40..directory + 0x48].copy_from_slice(b"the.dll\0");
        out
    }

    #[test]
    fn the_headers_are_read() {
        let bytes = an_image();
        let image = Image::parse(&bytes).expect("the image is read");
        assert_eq!(image.machine(), 0x8664);
        assert_eq!(image.machine_name(), "x86-64");
        assert!(image.is_64());
        assert!(image.is_dll());
        assert_eq!(image.sections().len(), 1);
        assert_eq!(image.sections()[0].name, ".rdata");
        assert_eq!(image.library_name().as_deref(), Some("the.dll"));
    }

    #[test]
    fn the_exports_carry_the_name_the_ordinal_and_the_forwarder() {
        let bytes = an_image();
        let image = Image::parse(&bytes).expect("the image is read");
        let exports = image.exports().expect("the exports are read");
        assert_eq!(exports.len(), 2);
        assert_eq!(exports[0].name.as_deref(), Some("ahkdll"));
        assert_eq!(exports[0].ordinal, 1);
        assert_eq!(exports[0].address, 0x1100);
        assert_eq!(exports[0].section.as_deref(), Some(".rdata"));
        assert_eq!(exports[0].forwarder, None);
        assert_eq!(exports[1].name.as_deref(), Some("ahktext"));
        assert_eq!(exports[1].ordinal, 2);
        assert_eq!(exports[1].forwarder.as_deref(), Some("other.other"));
    }

    #[test]
    fn an_ordinal_that_no_name_names_is_found() {
        let bytes = an_image();
        let image = Image::parse(&bytes).expect("the image is read");
        assert_eq!(
            image.the_ordinals_without_a_name().expect("the table is read"),
            vec![3]
        );
    }

    #[test]
    fn a_file_that_is_not_a_pe_is_refused_with_the_reason() {
        assert!(Image::parse(b"not a PE at all").is_err());
        assert!(Image::parse(&[]).is_err());
    }

    #[test]
    fn a_needle_is_found_at_every_place_it_is_at() {
        let haystack = b"aXbXc";
        assert_eq!(find_all(haystack, b"X"), vec![1, 3]);
        assert_eq!(find_all(haystack, b"z"), Vec::<usize>::new());
        assert_eq!(find_all(haystack, b""), Vec::<usize>::new());
    }

    #[test]
    fn a_guid_is_the_sixteen_bytes_the_machine_holds() {
        let bytes = the_bytes_of_a_guid("{A9863C65-8CD4-4069-893D-3B5A3DDFAE88}")
            .expect("the GUID is read");
        assert_eq!(
            bytes,
            [
                0x65, 0x3c, 0x86, 0xa9, 0xd4, 0x8c, 0x69, 0x40, 0x89, 0x3d, 0x3b, 0x5a, 0x3d, 0xdf,
                0xae, 0x88
            ]
        );
        assert!(the_bytes_of_a_guid("not a guid").is_none());
        // 12-byte UTF-8 string whose char boundaries do not fall at 2-byte steps.
        assert!(the_bytes_of_a_guid("{A9863C65-8CD4-4069-893D-éééééé}").is_none());
    }

    #[test]
    fn malformed_export_counts_are_rejected_without_panicking() {
        let mut bytes = an_image();
        // Patch ImageExportDirectory::NumberOfFunctions (at export dir + 20) to u32::MAX.
        let image = Image::parse(&bytes).expect("the base image parses");
        let (dir_rva, _) = image.directories[THE_DIRECTORY_OF_THE_EXPORTS];
        let dir_offset = image.place_of(dir_rva).expect("export dir offset");
        bytes[dir_offset + 20..dir_offset + 24].copy_from_slice(&u32::MAX.to_le_bytes());
        let malformed = Image::parse(&bytes).expect("header parses");
        assert!(malformed.exports().is_err());
        assert!(malformed.the_ordinals_without_a_name().is_err());

        let mut minimal = an_image();
        // Set NumberOfRvaAndSizes = 2 while keeping 240-byte optional header; must parse cleanly.
        let optional = 0x84 + 20;
        minimal[optional + 108..optional + 112].copy_from_slice(&2u32.to_le_bytes());
        assert!(Image::parse(&minimal).is_ok());

        // Extreme lfanew overflow must return Err cleanly.
        let mut overflow_img = an_image();
        overflow_img[0x3c..0x40].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        assert!(Image::parse(&overflow_img).is_err());

        // Cyclic RT_VERSION resource directory with 200 entries must terminate safely.
        let mut cyclic = an_image();
        // Expand file and section size so resource dir fits cleanly.
        cyclic.resize(0x800, 0);
        let tbl = optional + 240;
        cyclic[tbl + 8..tbl + 12].copy_from_slice(&0x400u32.to_le_bytes());
        cyclic[tbl + 16..tbl + 20].copy_from_slice(&0x400u32.to_le_bytes());
        // Resource data directory (index 2) points at RVA 0x1200 -> file offset 0x600.
        let dirs = optional + 112;
        cyclic[dirs + 16..dirs + 20].copy_from_slice(&0x1200u32.to_le_bytes());
        cyclic[dirs + 20..dirs + 24].copy_from_slice(&0x200u32.to_le_bytes());
        let res_dir = 0x600;
        // 1 ID entry of type 16 (RT_VERSION) pointing back to offset 0 (cycle + self-loop).
        cyclic[res_dir + 14..res_dir + 16].copy_from_slice(&200u16.to_le_bytes());
        for i in 0..20 {
            let ent = res_dir + 16 + i * 8;
            if ent + 8 <= cyclic.len() {
                cyclic[ent..ent + 4].copy_from_slice(&16u32.to_le_bytes());
                cyclic[ent + 4..ent + 8].copy_from_slice(&0x8000_0000u32.to_le_bytes());
            }
        }
        let parsed = Image::parse(&cyclic).expect("cyclic resource header parses");
        assert!(parsed.version_strings().is_empty());
    }
}
