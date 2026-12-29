//! Dynamic Win32 API resolution (`GetModuleHandleW`/`LoadLibraryW` + `GetProcAddress`)
//! for symbols not listed in the measured Windows XP static import floor
//! (`scripts/xp/floor-xp-sp3.txt` / `floor-xp-x64.txt`).
//!
//! All 30 functions exist on Windows XP through Windows 11, but resolving them
//! dynamically keeps the PE static import table strictly within the measured XP
//! oracle while preserving full runtime functionality on every Windows version.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{FILETIME, HANDLE, HGLOBAL, HMODULE, HRSRC, HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::HDC;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT;
use windows_sys::Win32::UI::Shell::HDROP;
use windows_sys::Win32::UI::WindowsAndMessaging::HCURSOR;
use windows_sys::core::{PCWSTR, PWSTR};

fn load_symbol(dll_w: &[u16], proc_name: &[u8]) -> Option<*const c_void> {
    // SAFETY: `dll_w` is NUL-terminated UTF-16 and `proc_name` is NUL-terminated ASCII.
    unsafe {
        let mut module = GetModuleHandleW(dll_w.as_ptr());
        if module.is_null() {
            module = LoadLibraryW(dll_w.as_ptr());
        }
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, proc_name.as_ptr()).map(|f| f as *const c_void)
    }
}

macro_rules! cached_symbol {
    ($dll:expr, $proc:expr) => {{
        static SLOT: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        (*SLOT.get_or_init(|| load_symbol($dll, $proc).map(|p| p as usize)))
            .map(|addr| addr as *const c_void)
    }};
}

const KERNEL32_W: &[u16] = &[
    b'k' as u16, b'e' as u16, b'r' as u16, b'n' as u16, b'e' as u16, b'l' as u16, b'3' as u16,
    b'2' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

const USER32_W: &[u16] = &[
    b'u' as u16, b's' as u16, b'e' as u16, b'r' as u16, b'3' as u16, b'2' as u16, b'.' as u16,
    b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

const ADVAPI32_W: &[u16] = &[
    b'a' as u16, b'd' as u16, b'v' as u16, b'a' as u16, b'p' as u16, b'i' as u16, b'3' as u16,
    b'2' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

const GDI32_W: &[u16] = &[
    b'g' as u16, b'd' as u16, b'i' as u16, b'3' as u16, b'2' as u16, b'.' as u16, b'd' as u16,
    b'l' as u16, b'l' as u16, 0,
];

const SHELL32_W: &[u16] = &[
    b's' as u16, b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16, b'3' as u16, b'2' as u16,
    b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

// -- advapi32.dll (CryptoAPI) ------------------------------------------------------

pub(crate) unsafe fn crypt_acquire_context_w(
    ph_prov: *mut usize,
    container: PCWSTR,
    provider: PCWSTR,
    prov_type: u32,
    flags: u32,
) -> i32 {
    type Fn = unsafe extern "system" fn(*mut usize, PCWSTR, PCWSTR, u32, u32) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptAcquireContextW\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(ph_prov, container, provider, prov_type, flags) }
}

pub(crate) unsafe fn crypt_create_hash(
    prov: usize,
    algid: u32,
    key: usize,
    flags: u32,
    ph_hash: *mut usize,
) -> i32 {
    type Fn = unsafe extern "system" fn(usize, u32, usize, u32, *mut usize) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptCreateHash\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(prov, algid, key, flags, ph_hash) }
}

pub(crate) unsafe fn crypt_hash_data(hash: usize, data: *const u8, data_len: u32, flags: u32) -> i32 {
    type Fn = unsafe extern "system" fn(usize, *const u8, u32, u32) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptHashData\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hash, data, data_len, flags) }
}

pub(crate) unsafe fn crypt_derive_key(
    prov: usize,
    algid: u32,
    base_data: usize,
    flags: u32,
    ph_key: *mut usize,
) -> i32 {
    type Fn = unsafe extern "system" fn(usize, u32, usize, u32, *mut usize) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptDeriveKey\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(prov, algid, base_data, flags, ph_key) }
}

pub(crate) unsafe fn crypt_encrypt(
    key: usize,
    hash: usize,
    final_block: i32,
    flags: u32,
    data: *mut u8,
    data_len: *mut u32,
    buf_len: u32,
) -> i32 {
    type Fn = unsafe extern "system" fn(usize, usize, i32, u32, *mut u8, *mut u32, u32) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptEncrypt\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(key, hash, final_block, flags, data, data_len, buf_len) }
}

pub(crate) unsafe fn crypt_decrypt(
    key: usize,
    hash: usize,
    final_block: i32,
    flags: u32,
    data: *mut u8,
    data_len: *mut u32,
) -> i32 {
    type Fn = unsafe extern "system" fn(usize, usize, i32, u32, *mut u8, *mut u32) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptDecrypt\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(key, hash, final_block, flags, data, data_len) }
}

pub(crate) unsafe fn crypt_destroy_key(key: usize) -> i32 {
    type Fn = unsafe extern "system" fn(usize) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptDestroyKey\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(key) }
}

pub(crate) unsafe fn crypt_destroy_hash(hash: usize) -> i32 {
    type Fn = unsafe extern "system" fn(usize) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptDestroyHash\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hash) }
}

pub(crate) unsafe fn crypt_release_context(prov: usize, flags: u32) -> i32 {
    type Fn = unsafe extern "system" fn(usize, u32) -> i32;
    let Some(p) = cached_symbol!(ADVAPI32_W, b"CryptReleaseContext\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(prov, flags) }
}

// -- kernel32.dll ------------------------------------------------------------------

pub(crate) unsafe fn begin_update_resource_w(file_name: PCWSTR, delete_existing: i32) -> HANDLE {
    type Fn = unsafe extern "system" fn(PCWSTR, i32) -> HANDLE;
    let Some(p) = cached_symbol!(KERNEL32_W, b"BeginUpdateResourceW\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(file_name, delete_existing) }
}

pub(crate) unsafe fn update_resource_w(
    update: HANDLE,
    res_type: PCWSTR,
    res_name: PCWSTR,
    language: u16,
    data: *const c_void,
    cb: u32,
) -> i32 {
    type Fn = unsafe extern "system" fn(HANDLE, PCWSTR, PCWSTR, u16, *const c_void, u32) -> i32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"UpdateResourceW\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(update, res_type, res_name, language, data, cb) }
}

pub(crate) unsafe fn end_update_resource_w(update: HANDLE, discard: i32) -> i32 {
    type Fn = unsafe extern "system" fn(HANDLE, i32) -> i32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"EndUpdateResourceW\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(update, discard) }
}

pub(crate) unsafe fn find_resource_w(module: HMODULE, name: PCWSTR, res_type: PCWSTR) -> HRSRC {
    type Fn = unsafe extern "system" fn(HMODULE, PCWSTR, PCWSTR) -> HRSRC;
    let Some(p) = cached_symbol!(KERNEL32_W, b"FindResourceW\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(module, name, res_type) }
}

pub(crate) unsafe fn find_resource_ex_w(
    module: HMODULE,
    res_type: PCWSTR,
    name: PCWSTR,
    language: u16,
) -> HRSRC {
    type Fn = unsafe extern "system" fn(HMODULE, PCWSTR, PCWSTR, u16) -> HRSRC;
    let Some(p) = cached_symbol!(KERNEL32_W, b"FindResourceExW\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(module, res_type, name, language) }
}

pub(crate) unsafe fn sizeof_resource(module: HMODULE, res_info: HRSRC) -> u32 {
    type Fn = unsafe extern "system" fn(HMODULE, HRSRC) -> u32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"SizeofResource\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(module, res_info) }
}

pub(crate) unsafe fn load_resource(module: HMODULE, res_info: HRSRC) -> HGLOBAL {
    type Fn = unsafe extern "system" fn(HMODULE, HRSRC) -> HGLOBAL;
    let Some(p) = cached_symbol!(KERNEL32_W, b"LoadResource\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(module, res_info) }
}

pub(crate) unsafe fn lock_resource(res_data: HGLOBAL) -> *mut c_void {
    type Fn = unsafe extern "system" fn(HGLOBAL) -> *mut c_void;
    let Some(p) = cached_symbol!(KERNEL32_W, b"LockResource\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(res_data) }
}

pub(crate) unsafe fn get_short_path_name_w(
    long_path: PCWSTR,
    short_path: *mut u16,
    cch_buffer: u32,
) -> u32 {
    type Fn = unsafe extern "system" fn(PCWSTR, *mut u16, u32) -> u32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"GetShortPathNameW\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(long_path, short_path, cch_buffer) }
}

pub(crate) unsafe fn flush_instruction_cache(
    process: HANDLE,
    base_address: *const c_void,
    size: usize,
) -> i32 {
    type Fn = unsafe extern "system" fn(HANDLE, *const c_void, usize) -> i32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"FlushInstructionCache\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(process, base_address, size) }
}

pub(crate) unsafe fn virtual_alloc(
    address: *const c_void,
    size: usize,
    allocation_type: u32,
    protect: u32,
) -> *mut c_void {
    type Fn = unsafe extern "system" fn(*const c_void, usize, u32, u32) -> *mut c_void;
    let Some(p) = cached_symbol!(KERNEL32_W, b"VirtualAlloc\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(address, size, allocation_type, protect) }
}

pub(crate) unsafe fn virtual_free(address: *mut c_void, size: usize, free_type: u32) -> i32 {
    type Fn = unsafe extern "system" fn(*mut c_void, usize, u32) -> i32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"VirtualFree\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(address, size, free_type) }
}

pub(crate) unsafe fn get_thread_locale() -> u32 {
    type Fn = unsafe extern "system" fn() -> u32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"GetThreadLocale\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f() }
}

pub(crate) unsafe fn get_process_times(
    process: HANDLE,
    creation: *mut FILETIME,
    exit: *mut FILETIME,
    kernel: *mut FILETIME,
    user: *mut FILETIME,
) -> i32 {
    type Fn = unsafe extern "system" fn(
        HANDLE,
        *mut FILETIME,
        *mut FILETIME,
        *mut FILETIME,
        *mut FILETIME,
    ) -> i32;
    let Some(p) = cached_symbol!(KERNEL32_W, b"GetProcessTimes\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(process, creation, exit, kernel, user) }
}

// -- user32.dll --------------------------------------------------------------------

pub(crate) unsafe fn end_dialog(dlg: HWND, result: isize) -> i32 {
    type Fn = unsafe extern "system" fn(HWND, isize) -> i32;
    let Some(p) = cached_symbol!(USER32_W, b"EndDialog\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(dlg, result) }
}

pub(crate) unsafe fn get_window(hwnd: HWND, cmd: u32) -> HWND {
    type Fn = unsafe extern "system" fn(HWND, u32) -> HWND;
    let Some(p) = cached_symbol!(USER32_W, b"GetWindow\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hwnd, cmd) }
}

pub(crate) unsafe fn set_cursor(cursor: HCURSOR) -> HCURSOR {
    type Fn = unsafe extern "system" fn(HCURSOR) -> HCURSOR;
    let Some(p) = cached_symbol!(USER32_W, b"SetCursor\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(cursor) }
}

pub(crate) unsafe fn track_mouse_event(tme: *mut TRACKMOUSEEVENT) -> i32 {
    type Fn = unsafe extern "system" fn(*mut TRACKMOUSEEVENT) -> i32;
    let Some(p) = cached_symbol!(USER32_W, b"TrackMouseEvent\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(tme) }
}

// -- gdi32.dll ---------------------------------------------------------------------

pub(crate) unsafe fn round_rect(
    hdc: HDC,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    width: i32,
    height: i32,
) -> i32 {
    type Fn = unsafe extern "system" fn(HDC, i32, i32, i32, i32, i32, i32) -> i32;
    let Some(p) = cached_symbol!(GDI32_W, b"RoundRect\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hdc, left, top, right, bottom, width, height) }
}

// -- kernel32.dll (extra) ----------------------------------------------------------

pub(crate) unsafe fn load_library_ex_w(name: PCWSTR, file: HANDLE, flags: u32) -> HMODULE {
    type Fn = unsafe extern "system" fn(PCWSTR, HANDLE, u32) -> HMODULE;
    let Some(p) = cached_symbol!(KERNEL32_W, b"LoadLibraryExW\0") else {
        return std::ptr::null_mut();
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(name, file, flags) }
}

// -- user32.dll (extra) ------------------------------------------------------------

pub(crate) unsafe fn msg_wait_for_multiple_objects(
    count: u32,
    handles: *const HANDLE,
    wait_all: i32,
    milliseconds: u32,
    wake_mask: u32,
) -> u32 {
    type Fn = unsafe extern "system" fn(u32, *const HANDLE, i32, u32, u32) -> u32;
    let Some(p) = cached_symbol!(USER32_W, b"MsgWaitForMultipleObjects\0") else {
        return u32::MAX;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(count, handles, wait_all, milliseconds, wake_mask) }
}

// -- shell32.dll -------------------------------------------------------------------

pub(crate) unsafe fn drag_accept_files(hwnd: HWND, accept: i32) {
    type Fn = unsafe extern "system" fn(HWND, i32);
    let Some(p) = cached_symbol!(SHELL32_W, b"DragAcceptFiles\0") else {
        return;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hwnd, accept) }
}

pub(crate) unsafe fn drag_finish(hdrop: HDROP) {
    type Fn = unsafe extern "system" fn(HDROP);
    let Some(p) = cached_symbol!(SHELL32_W, b"DragFinish\0") else {
        return;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hdrop) }
}

pub(crate) unsafe fn drag_query_file_w(
    hdrop: HDROP,
    file_index: u32,
    file_buf: PWSTR,
    buf_chars: u32,
) -> u32 {
    type Fn = unsafe extern "system" fn(HDROP, u32, PWSTR, u32) -> u32;
    let Some(p) = cached_symbol!(SHELL32_W, b"DragQueryFileW\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hdrop, file_index, file_buf, buf_chars) }
}

pub(crate) unsafe fn drag_query_point(hdrop: HDROP, point: *mut POINT) -> i32 {
    type Fn = unsafe extern "system" fn(HDROP, *mut POINT) -> i32;
    let Some(p) = cached_symbol!(SHELL32_W, b"DragQueryPoint\0") else {
        return 0;
    };
    let f: Fn = unsafe { std::mem::transmute(p) };
    unsafe { f(hdrop, point) }
}
