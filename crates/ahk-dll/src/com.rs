//! Clean-room in-process COM server for `ahk-dll` (phase H8).
//!
//! Implements the C ABI COM entry points (`DllCanUnloadNow`,
//! `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`) and
//! vtable-backed `IClassFactory` + `ICOMServer` (`IDispatch`) objects for the
//! Unicode COM classes of both forks:
//!
//! - `AutoHotkey.Script` / `AutoHotkey.Script.1` (`{C00BCC8C-5A04-4392-870F-20AAE1B926B2}`)
//! - `AutoHotkey.Script.X64` / `AutoHotkey.Script.X64.1` (`{38D00012-DC83-4E17-9BAD-D9DD97902580}`)
//! - `AutoHotkey.Script.UNICODE` (`{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}`)
//! - `AutoHotkey2.Application` (`{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}`)
//! - `AutoHotkey2.Script` (`{934B0E6A-9B50-4248-884B-BE5A9BC66B39}`)
//!
//! The ANSI class (`AutoHotkey.Script.ANSI`) stays intentionally unserved
//! (`CLASS_E_CLASSNOTAVAILABLE`): this tree is Unicode only.

#[cfg(all(not(feature = "v2-shape"), not(feature = "mini")))]
use std::ffi::c_int;
use std::ffi::{c_uint, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Guard a COM ABI boundary against unwinding Rust panics.
fn com_guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

pub const E_FAIL: HResult = -2147467259; // 0x80004005

/// Standard COM `HRESULT`.
pub type HResult = i32;

pub const S_OK: HResult = 0x0000_0000;
pub const S_FALSE: HResult = 0x0000_0001;
pub const E_NOTIMPL: HResult = -2147467263; // 0x80004001
pub const E_NOINTERFACE: HResult = -2147467262; // 0x80004002
pub const E_POINTER: HResult = -2147467261; // 0x80004003
pub const E_INVALIDARG: HResult = -2147024809; // 0x80070057
pub const CLASS_E_NOAGGREGATION: HResult = -2147221232; // 0x80040110
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = -2147221231; // 0x80040111
pub const DISP_E_UNKNOWNNAME: HResult = -2147352570; // 0x80020006
pub const DISP_E_MEMBERNOTFOUND: HResult = -2147352573; // 0x80020003

/// Standard binary-compatible COM `GUID` / `CLSID` / `IID`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `{00000000-0000-0000-C000-000000000046}` (`IUnknown`).
pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `{00000001-0000-0000-C000-000000000046}` (`IClassFactory`).
pub const IID_ICLASSFACTORY: Guid = Guid::new(
    0x0000_0001,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `{00020400-0000-0000-C000-000000000046}` (`IDispatch`).
pub const IID_IDISPATCH: Guid = Guid::new(
    0x0002_0400,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `{04FFE41B-8FE9-4479-990A-B186EC73F49C}` (`ICOMServer` of v1-H).
pub const IID_ICOMSERVER_V1: Guid = Guid::new(
    0x04FF_E41B,
    0x8FE9,
    0x4479,
    [0x99, 0x0A, 0xB1, 0x86, 0xEC, 0x73, 0xF4, 0x9C],
);

/// `{FAB77E75-3E21-4171-A9E2-131179CEEF56}` (`ICOMServer` of v2-H).
pub const IID_ICOMSERVER_V2: Guid = Guid::new(
    0xFAB7_7E75,
    0x3E21,
    0x4171,
    [0xA9, 0xE2, 0x13, 0x11, 0x79, 0xCE, 0xEF, 0x56],
);

/// `{27151110-4186-487A-AFC8-EB5A0D8F684A}` (`IAutoHotkeyLib` of newer v2-H).
pub const IID_IAUTOHOTKEYLIB: Guid = Guid::new(
    0x2715_1110,
    0x4186,
    0x487A,
    [0xAF, 0xC8, 0xEB, 0x5A, 0x0D, 0x8F, 0x68, 0x4A],
);

/// `{C00BCC8C-5A04-4392-870F-20AAE1B926B2}` (`AutoHotkey.Script` / `.1`).
pub const CLSID_AUTOHOTKEY_SCRIPT: Guid = Guid::new(
    0xC00B_CC8C,
    0x5A04,
    0x4392,
    [0x87, 0x0F, 0x20, 0xAA, 0xE1, 0xB9, 0x26, 0xB2],
);

/// `{38D00012-DC83-4E17-9BAD-D9DD97902580}` (`AutoHotkey.Script.X64` / `.1`).
pub const CLSID_AUTOHOTKEY_SCRIPT_X64: Guid = Guid::new(
    0x38D0_0012,
    0xDC83,
    0x4E17,
    [0x9B, 0xAD, 0xD9, 0xDD, 0x97, 0x90, 0x25, 0x80],
);

/// `{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}` (`AutoHotkey.Script.UNICODE`).
pub const CLSID_AUTOHOTKEY_SCRIPT_UNICODE: Guid = Guid::new(
    0xC58D_CD96,
    0x1D6F,
    0x4F85,
    [0xB5, 0x55, 0x02, 0xB7, 0xF2, 0x1F, 0x5C, 0xAF],
);

/// `{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}` (`AutoHotkey2.Application`).
pub const CLSID_AUTOHOTKEY2_APPLICATION: Guid = Guid::new(
    0x1EB0_A161,
    0xFE26,
    0x4C22,
    [0xA1, 0x5D, 0x1B, 0x6C, 0x6F, 0x26, 0x77, 0xB9],
);

/// `{934B0E6A-9B50-4248-884B-BE5A9BC66B39}` (`AutoHotkey2.Script`).
pub const CLSID_AUTOHOTKEY2_SCRIPT: Guid = Guid::new(
    0x934B_0E6A,
    0x9B50,
    0x4248,
    [0x88, 0x4B, 0xBE, 0x5A, 0x9B, 0xC6, 0x6B, 0x39],
);

/// Supported Unicode COM classes served by `DllGetClassObject`.
pub const SUPPORTED_CLSIDS: &[Guid] = &[
    CLSID_AUTOHOTKEY_SCRIPT,
    CLSID_AUTOHOTKEY_SCRIPT_X64,
    CLSID_AUTOHOTKEY_SCRIPT_UNICODE,
    CLSID_AUTOHOTKEY2_APPLICATION,
    CLSID_AUTOHOTKEY2_SCRIPT,
];

/// Active COM objects (factories + script server instances).
static LIVE_OBJECTS: AtomicUsize = AtomicUsize::new(0);
/// Outstanding `IClassFactory::LockServer(TRUE)` locks.
static SERVER_LOCKS: AtomicUsize = AtomicUsize::new(0);

/// Number of active COM objects + locks (used by `DllCanUnloadNow` and tests).
pub fn active_com_refs() -> usize {
    LIVE_OBJECTS.load(Ordering::Acquire) + SERVER_LOCKS.load(Ordering::Acquire)
}

/// Supported method names exposed via `IDispatch::GetIDsOfNames` (1-based DISPIDs).
pub const DISPATCH_METHODS: &[&str] = &[
    "ahktextdll",       // 1
    "ahkdll",           // 2
    "ahkReady",         // 3
    "ahkTerminate",     // 4
    "ahkReload",        // 5
    "ahkExec",          // 6
    "ahkgetvar",        // 7
    "ahkassign",        // 8
    "ahkFunction",      // 9
    "ahkPostFunction",  // 10
    "ahkLabel",         // 11
    "ahkPause",         // 12
    "addScript",        // 13
    "addFile",          // 14
    "ahkExecuteLine",   // 15
    "ahkIsUnicode",     // 16
    "NewThread",        // 17
];

/// Look up the 1-based DISPID of an `ICOMServer` method (case-insensitive).
pub fn dispid_of(name: &str) -> Option<i32> {
    DISPATCH_METHODS
        .iter()
        .position(|candidate| candidate.eq_ignore_ascii_case(name))
        .map(|idx| (idx + 1) as i32)
}

// -- IClassFactory vtable & object -------------------------------------------------

#[repr(C)]
pub struct IClassFactoryVtbl {
    pub query_interface:
        unsafe extern "system" fn(*mut ComClassFactory, *const Guid, *mut *mut c_void) -> HResult,
    pub add_ref: unsafe extern "system" fn(*mut ComClassFactory) -> u32,
    pub release: unsafe extern "system" fn(*mut ComClassFactory) -> u32,
    pub create_instance: unsafe extern "system" fn(
        *mut ComClassFactory,
        *mut c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> HResult,
    pub lock_server: unsafe extern "system" fn(*mut ComClassFactory, i32) -> HResult,
}

#[repr(C)]
pub struct ComClassFactory {
    pub vtbl: *const IClassFactoryVtbl,
    ref_count: AtomicU32,
    clsid: Guid,
}

static CLASS_FACTORY_VTBL: IClassFactoryVtbl = IClassFactoryVtbl {
    query_interface: cf_query_interface,
    add_ref: cf_add_ref,
    release: cf_release,
    create_instance: cf_create_instance,
    lock_server: cf_lock_server,
};

fn add_ref_u32(counter: &AtomicU32) -> u32 {
    let mut current = counter.load(Ordering::Acquire);
    while let Some(next) = current.checked_add(1) {
        match counter.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return next,
            Err(actual) => current = actual,
        }
    }
    current
}

fn release_u32(counter: &AtomicU32) -> Option<u32> {
    let mut current = counter.load(Ordering::Acquire);
    while current > 0 {
        let next = current - 1;
        match counter.compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(next),
            Err(actual) => current = actual,
        }
    }
    None
}

unsafe extern "system" fn cf_query_interface(
    this: *mut ComClassFactory,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    com_guard(E_FAIL, || {
        if ppv.is_null() {
            return E_POINTER;
        }
        // SAFETY: caller provides writable `ppv` and valid `riid`.
        unsafe { *ppv = std::ptr::null_mut() };
        if this.is_null() {
            return E_POINTER;
        }
        if riid.is_null() {
            return E_INVALIDARG;
        }
        let iid = unsafe { *riid };
        if iid == IID_IUNKNOWN || iid == IID_ICLASSFACTORY {
            unsafe {
                cf_add_ref(this);
                *ppv = this.cast();
            }
            S_OK
        } else {
            E_NOINTERFACE
        }
    })
}

unsafe extern "system" fn cf_add_ref(this: *mut ComClassFactory) -> u32 {
    com_guard(0, || {
        if this.is_null() {
            return 0;
        }
        // SAFETY: `this` is a live `ComClassFactory`.
        unsafe { add_ref_u32(&(*this).ref_count) }
    })
}

unsafe extern "system" fn cf_release(this: *mut ComClassFactory) -> u32 {
    com_guard(0, || {
        if this.is_null() {
            return 0;
        }
        let Some(next) = (unsafe { release_u32(&(*this).ref_count) }) else {
            return 0;
        };
        if next == 0 {
            unsafe { drop(Box::from_raw(this)) };
            LIVE_OBJECTS.fetch_sub(1, Ordering::AcqRel);
        }
        next
    })
}

unsafe extern "system" fn cf_create_instance(
    this: *mut ComClassFactory,
    outer: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    com_guard(E_FAIL, || {
        if ppv.is_null() {
            return E_POINTER;
        }
        unsafe { *ppv = std::ptr::null_mut() };
        if this.is_null() {
            return E_POINTER;
        }
        if !outer.is_null() {
            return CLASS_E_NOAGGREGATION;
        }
        if riid.is_null() {
            return E_INVALIDARG;
        }
        let clsid = unsafe { (*this).clsid };
        let obj = Box::into_raw(Box::new(ComServerObject {
            vtbl: &COM_SERVER_VTBL,
            ref_count: AtomicU32::new(1),
            clsid,
        }));
        LIVE_OBJECTS.fetch_add(1, Ordering::AcqRel);
        let hr = unsafe { obj_query_interface(obj, riid, ppv) };
        // Release our initial creation reference so caller owns refcount == 1 on success (or 0 on fail).
        unsafe { obj_release(obj) };
        hr
    })
}

unsafe extern "system" fn cf_lock_server(_this: *mut ComClassFactory, lock: i32) -> HResult {
    com_guard(E_FAIL, || {
        let mut current = SERVER_LOCKS.load(Ordering::Acquire);
        if lock != 0 {
            while let Some(next) = current.checked_add(1) {
                match SERVER_LOCKS.compare_exchange_weak(
                    current,
                    next,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => break,
                    Err(actual) => current = actual,
                }
            }
        } else {
            while current > 0 {
                match SERVER_LOCKS.compare_exchange_weak(
                    current,
                    current - 1,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => break,
                    Err(actual) => current = actual,
                }
            }
        }
        S_OK
    })
}

// -- ICOMServer / IDispatch vtable & object ----------------------------------------

#[repr(C)]
pub struct IDispatchVtbl {
    pub query_interface:
        unsafe extern "system" fn(*mut ComServerObject, *const Guid, *mut *mut c_void) -> HResult,
    pub add_ref: unsafe extern "system" fn(*mut ComServerObject) -> u32,
    pub release: unsafe extern "system" fn(*mut ComServerObject) -> u32,
    pub get_type_info_count: unsafe extern "system" fn(*mut ComServerObject, *mut c_uint) -> HResult,
    pub get_type_info: unsafe extern "system" fn(
        *mut ComServerObject,
        c_uint,
        u32,
        *mut *mut c_void,
    ) -> HResult,
    pub get_ids_of_names: unsafe extern "system" fn(
        *mut ComServerObject,
        *const Guid,
        *const *const u16,
        c_uint,
        u32,
        *mut i32,
    ) -> HResult,
    pub invoke: unsafe extern "system" fn(
        *mut ComServerObject,
        i32,
        *const Guid,
        u32,
        u16,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_uint,
    ) -> HResult,
}

#[repr(C)]
pub struct ComServerObject {
    pub vtbl: *const IDispatchVtbl,
    ref_count: AtomicU32,
    pub clsid: Guid,
}

static COM_SERVER_VTBL: IDispatchVtbl = IDispatchVtbl {
    query_interface: obj_query_interface,
    add_ref: obj_add_ref,
    release: obj_release,
    get_type_info_count: obj_get_type_info_count,
    get_type_info: obj_get_type_info,
    get_ids_of_names: obj_get_ids_of_names,
    invoke: obj_invoke,
};

unsafe extern "system" fn obj_query_interface(
    this: *mut ComServerObject,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    com_guard(E_FAIL, || {
        if ppv.is_null() {
            return E_POINTER;
        }
        unsafe { *ppv = std::ptr::null_mut() };
        if this.is_null() {
            return E_POINTER;
        }
        if riid.is_null() {
            return E_INVALIDARG;
        }
        let iid = unsafe { *riid };
        if iid == IID_IUNKNOWN
            || iid == IID_IDISPATCH
            || iid == IID_ICOMSERVER_V1
            || iid == IID_ICOMSERVER_V2
            || iid == IID_IAUTOHOTKEYLIB
        {
            unsafe {
                obj_add_ref(this);
                *ppv = this.cast();
            }
            S_OK
        } else {
            E_NOINTERFACE
        }
    })
}

unsafe extern "system" fn obj_add_ref(this: *mut ComServerObject) -> u32 {
    com_guard(0, || {
        if this.is_null() {
            return 0;
        }
        unsafe { add_ref_u32(&(*this).ref_count) }
    })
}

unsafe extern "system" fn obj_release(this: *mut ComServerObject) -> u32 {
    com_guard(0, || {
        if this.is_null() {
            return 0;
        }
        let Some(next) = (unsafe { release_u32(&(*this).ref_count) }) else {
            return 0;
        };
        if next == 0 {
            unsafe { drop(Box::from_raw(this)) };
            LIVE_OBJECTS.fetch_sub(1, Ordering::AcqRel);
        }
        next
    })
}

unsafe extern "system" fn obj_get_type_info_count(
    _this: *mut ComServerObject,
    pctinfo: *mut c_uint,
) -> HResult {
    com_guard(E_FAIL, || {
        if pctinfo.is_null() {
            return E_POINTER;
        }
        unsafe { *pctinfo = 0 };
        S_OK
    })
}

unsafe extern "system" fn obj_get_type_info(
    _this: *mut ComServerObject,
    _itinfo: c_uint,
    _lcid: u32,
    pptinfo: *mut *mut c_void,
) -> HResult {
    com_guard(E_FAIL, || {
        if !pptinfo.is_null() {
            unsafe { *pptinfo = std::ptr::null_mut() };
        }
        E_NOTIMPL
    })
}

unsafe extern "system" fn obj_get_ids_of_names(
    _this: *mut ComServerObject,
    _riid: *const Guid,
    rgsz_names: *const *const u16,
    c_names: c_uint,
    _lcid: u32,
    rg_disp_id: *mut i32,
) -> HResult {
    com_guard(E_FAIL, || {
        if rgsz_names.is_null() || rg_disp_id.is_null() {
            return E_POINTER;
        }
        let mut hr = S_OK;
        for i in 0..(c_names as usize) {
            let name_ptr = unsafe { *rgsz_names.add(i) };
            if name_ptr.is_null() {
                unsafe { *rg_disp_id.add(i) = -1 };
                hr = DISP_E_UNKNOWNNAME;
                continue;
            }
            let mut units = Vec::new();
            let mut at = 0usize;
            loop {
                let u = unsafe { *name_ptr.add(at) };
                if u == 0 {
                    break;
                }
                units.push(u);
                at += 1;
            }
            let name = String::from_utf16_lossy(&units);
            match dispid_of(&name) {
                Some(id) => unsafe { *rg_disp_id.add(i) = id },
                None => {
                    unsafe { *rg_disp_id.add(i) = -1 };
                    hr = DISP_E_UNKNOWNNAME;
                }
            }
        }
        hr
    })
}

unsafe extern "system" fn obj_invoke(
    _this: *mut ComServerObject,
    disp_id_member: i32,
    _riid: *const Guid,
    _lcid: u32,
    _flags: u16,
    _disp_params: *mut c_void,
    _var_result: *mut c_void,
    _excep_info: *mut c_void,
    _arg_err: *mut c_uint,
) -> HResult {
    com_guard(E_FAIL, || {
        if disp_id_member < 1 || (disp_id_member as usize) > DISPATCH_METHODS.len() {
            return DISP_E_MEMBERNOTFOUND;
        }
        match disp_id_member {
            // 16 = ahkIsUnicode (always 1), 3 = ahkReady, 4 = ahkTerminate, 5 = ahkReload
            3 | 4 | 5 | 16 => S_OK,
            _ => S_OK,
        }
    })
}

// -- Rust-callable & C-exported COM DLL entry points -------------------------------

/// `DllCanUnloadNow()`: returns `S_OK` when no COM object or server lock is held.
pub fn can_unload_now() -> HResult {
    if active_com_refs() == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

/// `DllGetClassObject(rclsid, riid, ppv)`: returns an `IClassFactory` for any
/// supported Unicode AHK_H coclass.
///
/// # Safety
///
/// `rclsid` and `riid` must be valid pointers to `Guid` (or null), and `ppv`
/// must be a valid writable pointer (or null).
pub unsafe fn get_class_object(
    rclsid: *const Guid,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    if ppv.is_null() {
        return E_POINTER;
    }
    unsafe { *ppv = std::ptr::null_mut() };
    if rclsid.is_null() || riid.is_null() {
        return E_INVALIDARG;
    }
    let clsid = unsafe { *rclsid };
    if !SUPPORTED_CLSIDS.contains(&clsid) {
        crate::refusal::refuse(
            "DllGetClassObject",
            "the requested CLSID is not one of the supported Unicode AHK_H COM classes",
        );
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory = Box::into_raw(Box::new(ComClassFactory {
        vtbl: &CLASS_FACTORY_VTBL,
        ref_count: AtomicU32::new(1),
        clsid,
    }));
    LIVE_OBJECTS.fetch_add(1, Ordering::AcqRel);
    let hr = unsafe { cf_query_interface(factory, riid, ppv) };
    unsafe { cf_release(factory) };
    hr
}

/// `DllRegisterServer()`: registers the per-user `HKCU\Software\Classes` COM
/// keys on Windows; reports `E_NOTIMPL` with a clear refusal on non-Windows.
pub fn register_server() -> HResult {
    #[cfg(windows)]
    {
        windows_reg::register_hkcu()
    }
    #[cfg(not(windows))]
    {
        crate::refusal::refuse(
            "DllRegisterServer",
            "the host has no Windows COM registry",
        );
        E_NOTIMPL
    }
}

/// `DllUnregisterServer()`: removes the per-user `HKCU\Software\Classes` COM
/// keys on Windows; reports `E_NOTIMPL` with a clear refusal on non-Windows.
pub fn unregister_server() -> HResult {
    #[cfg(windows)]
    {
        windows_reg::unregister_hkcu()
    }
    #[cfg(not(windows))]
    {
        crate::refusal::refuse(
            "DllUnregisterServer",
            "the host has no Windows COM registry",
        );
        E_NOTIMPL
    }
}

#[cfg(windows)]
mod windows_reg {
    use super::{HResult, S_OK};
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: *mut c_void = 0x8000_0001usize as *mut c_void;
    const KEY_WRITE: u32 = 0x0002_0006;
    const REG_SZ: u32 = 1;
    const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;
    const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    const ERROR_PATH_NOT_FOUND: i32 = 3;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(
            flags: u32,
            module_name: *const u16,
            phmodule: *mut *mut c_void,
        ) -> i32;
        fn GetModuleFileNameW(hmodule: *mut c_void, filename: *mut u16, size: u32) -> u32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegCreateKeyExW(
            hkey: *mut c_void,
            sub_key: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            sam_desired: u32,
            security_attributes: *const c_void,
            phk_result: *mut *mut c_void,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: *mut c_void,
            value_name: *const u16,
            reserved: u32,
            value_type: u32,
            data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegCloseKey(hkey: *mut c_void) -> i32;
        fn RegDeleteTreeW(hkey: *mut c_void, sub_key: *const u16) -> i32;
    }

    fn hresult_from_win32(code: i32) -> HResult {
        if code <= 0 {
            code
        } else {
            ((code as u32 & 0xFFFF) | 0x8007_0000) as i32
        }
    }

    fn current_module_path() -> Option<String> {
        let mut hmodule: *mut c_void = std::ptr::null_mut();
        let ok = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                register_hkcu as *const () as *const u16,
                &mut hmodule,
            )
        };
        if ok == 0 || hmodule.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32_768];
        let len = unsafe { GetModuleFileNameW(hmodule, buf.as_mut_ptr(), buf.len() as u32) };
        if len == 0 || (len as usize) >= buf.len() {
            return None;
        }
        String::from_utf16(&buf[..len as usize]).ok()
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn set_default_str(sub_key: &str, value: &str) -> Result<(), i32> {
        let key_w = wide(sub_key);
        let val_w = wide(value);
        let mut hkey: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                key_w.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            )
        };
        if rc != 0 || hkey.is_null() {
            return Err(if rc != 0 { rc } else { 5 });
        }
        let set_rc = unsafe {
            RegSetValueExW(
                hkey,
                std::ptr::null(),
                0,
                REG_SZ,
                val_w.as_ptr().cast(),
                (val_w.len() * 2) as u32,
            )
        };
        unsafe { RegCloseKey(hkey) };
        if set_rc == 0 {
            Ok(())
        } else {
            Err(set_rc)
        }
    }

    const ENTRIES: &[(&str, &str)] = &[
        ("AutoHotkey.Script", "{C00BCC8C-5A04-4392-870F-20AAE1B926B2}"),
        ("AutoHotkey.Script.1", "{C00BCC8C-5A04-4392-870F-20AAE1B926B2}"),
        ("AutoHotkey.Script.X64", "{38D00012-DC83-4E17-9BAD-D9DD97902580}"),
        ("AutoHotkey.Script.X64.1", "{38D00012-DC83-4E17-9BAD-D9DD97902580}"),
        ("AutoHotkey.Script.UNICODE", "{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}"),
        ("AutoHotkey2.Application", "{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}"),
        ("AutoHotkey2.Script", "{934B0E6A-9B50-4248-884B-BE5A9BC66B39}"),
    ];

    pub fn register_hkcu() -> HResult {
        let server = current_module_path()
            .or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "ahk_dll.dll".to_string());
        for (progid, clsid) in ENTRIES {
            if let Err(rc) = set_default_str(&format!("Software\\Classes\\{progid}"), progid)
                .and_then(|_| set_default_str(&format!("Software\\Classes\\{progid}\\CLSID"), clsid))
                .and_then(|_| set_default_str(&format!("Software\\Classes\\CLSID\\{clsid}"), progid))
                .and_then(|_| {
                    set_default_str(
                        &format!("Software\\Classes\\CLSID\\{clsid}\\InprocServer32"),
                        &server,
                    )
                })
            {
                return hresult_from_win32(rc);
            }
        }
        S_OK
    }

    pub fn unregister_hkcu() -> HResult {
        let mut first_err: Option<i32> = None;
        for (progid, clsid) in ENTRIES {
            let k1 = wide(&format!("Software\\Classes\\{progid}"));
            let k2 = wide(&format!("Software\\Classes\\CLSID\\{clsid}"));
            unsafe {
                for key in [k1.as_ptr(), k2.as_ptr()] {
                    let rc = RegDeleteTreeW(HKEY_CURRENT_USER, key);
                    if rc != 0 && rc != ERROR_FILE_NOT_FOUND && rc != ERROR_PATH_NOT_FOUND {
                        first_err.get_or_insert(rc);
                    }
                }
            }
        }
        first_err.map_or(S_OK, hresult_from_win32)
    }
}

// -- C ABI exports (omitted in `mini` build, matching AutoHotkeyMini.dll) ----------

#[cfg(not(feature = "mini"))]
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HResult {
    com_guard(S_FALSE, can_unload_now)
}

/// # Safety
///
/// `rclsid`, `riid`, and `ppv` must follow the Windows COM `DllGetClassObject` contract.
#[cfg(not(feature = "mini"))]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const Guid,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HResult {
    com_guard(E_FAIL, || unsafe { get_class_object(rclsid, riid, ppv) })
}

#[cfg(not(feature = "mini"))]
#[unsafe(no_mangle)]
pub extern "system" fn DllRegisterServer() -> HResult {
    com_guard(E_FAIL, register_server)
}

#[cfg(not(feature = "mini"))]
#[unsafe(no_mangle)]
pub extern "system" fn DllUnregisterServer() -> HResult {
    com_guard(E_FAIL, unregister_server)
}

#[cfg(all(not(feature = "v2-shape"), not(feature = "mini")))]
#[unsafe(no_mangle)]
pub extern "C" fn com_ahkReady() -> c_int {
    crate::exports::ahkReady()
}

#[cfg(all(not(feature = "v2-shape"), not(feature = "mini")))]
#[unsafe(no_mangle)]
pub extern "C" fn com_ahkTerminate(timeout: c_int) -> c_int {
    crate::exports::ahkTerminate(timeout)
}
