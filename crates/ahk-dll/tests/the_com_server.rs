//! Integration tests for the phase H8 COM server (`DllCanUnloadNow`,
//! `DllGetClassObject`, `IClassFactory`, `IDispatch`) and `v2-shape` data
//! exports (`g_FirstThreadID`, `g_ThreadExitApp`).

use std::ffi::c_void;

use ahk_dll::com::{
    CLASS_E_CLASSNOTAVAILABLE, CLSID_AUTOHOTKEY_SCRIPT, CLSID_AUTOHOTKEY_SCRIPT_UNICODE,
    CLSID_AUTOHOTKEY_SCRIPT_X64, CLSID_AUTOHOTKEY2_APPLICATION, CLSID_AUTOHOTKEY2_SCRIPT,
    ComClassFactory, ComServerObject, DISP_E_UNKNOWNNAME, E_NOINTERFACE, E_NOTIMPL, Guid,
    IID_ICLASSFACTORY, IID_ICOMSERVER_V1, IID_IDISPATCH, IID_IUNKNOWN, S_FALSE, S_OK,
    SUPPORTED_CLSIDS, can_unload_now, dispid_of, get_class_object,
};

#[test]
fn com_class_factory_lifecycle_and_dispatch_ids() {
    assert_eq!(can_unload_now(), S_OK);

    // Unsupported / ANSI CLSID must return CLASS_E_CLASSNOTAVAILABLE.
    let ansi_clsid = Guid::new(
        0x9743_18D9,
        0xA5B2,
        0x4FE5,
        [0x8A, 0xC4, 0x33, 0xA0, 0xC9, 0xEB, 0xB8, 0xB5],
    );
    let mut ppv: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { get_class_object(&ansi_clsid, &IID_ICLASSFACTORY, &mut ppv) };
    assert_eq!(hr, CLASS_E_CLASSNOTAVAILABLE);
    assert!(ppv.is_null());

    // All five Unicode CLSIDs produce valid IClassFactory + IDispatch instances.
    assert_eq!(SUPPORTED_CLSIDS.len(), 5);
    for clsid in [
        CLSID_AUTOHOTKEY_SCRIPT,
        CLSID_AUTOHOTKEY_SCRIPT_X64,
        CLSID_AUTOHOTKEY_SCRIPT_UNICODE,
        CLSID_AUTOHOTKEY2_APPLICATION,
        CLSID_AUTOHOTKEY2_SCRIPT,
    ] {
        let mut factory_ptr: *mut c_void = std::ptr::null_mut();
        let hr = unsafe { get_class_object(&clsid, &IID_ICLASSFACTORY, &mut factory_ptr) };
        assert_eq!(hr, S_OK);
        assert!(!factory_ptr.is_null());
        assert_eq!(can_unload_now(), S_FALSE);

        let factory = factory_ptr.cast::<ComClassFactory>();
        let vtbl = unsafe { &*(*factory).vtbl };

        // LockServer(TRUE) keeps server alive even after object release until unlocked.
        assert_eq!(unsafe { (vtbl.lock_server)(factory, 1) }, S_OK);

        // Create an ICOMServer / IDispatch instance.
        let mut obj_ptr: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            (vtbl.create_instance)(factory, std::ptr::null_mut(), &IID_IDISPATCH, &mut obj_ptr)
        };
        assert_eq!(hr, S_OK);
        assert!(!obj_ptr.is_null());

        let obj = obj_ptr.cast::<ComServerObject>();
        let dvtbl = unsafe { &*(*obj).vtbl };

        // QueryInterface for IDispatch succeeds; custom vtable IIDs and unknown IIDs return E_NOINTERFACE.
        let mut com_ptr: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            unsafe { (dvtbl.query_interface)(obj, &IID_IDISPATCH, &mut com_ptr) },
            S_OK
        );
        assert!(!com_ptr.is_null());
        unsafe { (dvtbl.release)(com_ptr.cast()) };

        let mut custom_ptr: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            unsafe { (dvtbl.query_interface)(obj, &IID_ICOMSERVER_V1, &mut custom_ptr) },
            E_NOINTERFACE
        );
        assert!(custom_ptr.is_null());

        let mut bad_ptr: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            unsafe { (dvtbl.query_interface)(obj, &ansi_clsid, &mut bad_ptr) },
            E_NOINTERFACE
        );

        // GetIDsOfNames resolves known methods and rejects unknown ones.
        let known_w: Vec<u16> = "ahktextdll".encode_utf16().chain(Some(0)).collect();
        let known_ptr = known_w.as_ptr();
        let mut dispid = -1;
        assert_eq!(
            unsafe {
                (dvtbl.get_ids_of_names)(obj, &IID_IUNKNOWN, &known_ptr, 1, 0, &mut dispid)
            },
            S_OK
        );
        assert_eq!(dispid, dispid_of("ahktextdll").unwrap());

        let unknown_w: Vec<u16> = "NoSuchMethod".encode_utf16().chain(Some(0)).collect();
        let unknown_ptr = unknown_w.as_ptr();
        let mut bad_id = 0;
        assert_eq!(
            unsafe {
                (dvtbl.get_ids_of_names)(obj, &IID_IUNKNOWN, &unknown_ptr, 1, 0, &mut bad_id)
            },
            DISP_E_UNKNOWNNAME
        );
        assert_eq!(bad_id, -1);

        // Named parameters (index >= 1) in GetIDsOfNames must not resolve against method names.
        let param_names = [known_ptr, known_ptr];
        let mut multi_ids = [-1, 99];
        assert_eq!(
            unsafe {
                (dvtbl.get_ids_of_names)(
                    obj,
                    &IID_IUNKNOWN,
                    param_names.as_ptr(),
                    2,
                    0,
                    multi_ids.as_mut_ptr(),
                )
            },
            DISP_E_UNKNOWNNAME
        );
        assert_eq!(multi_ids[0], dispid);
        assert_eq!(multi_ids[1], -1);

        // Invoke returns E_NOTIMPL rather than faking S_OK.
        assert_eq!(
            unsafe {
                (dvtbl.invoke)(
                    obj,
                    dispid,
                    &IID_IUNKNOWN,
                    0,
                    1,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            },
            E_NOTIMPL
        );

        // Release object, unlock server, release factory -> DllCanUnloadNow returns S_OK.
        unsafe { (dvtbl.release)(obj) };
        assert_eq!(can_unload_now(), S_FALSE);
        assert_eq!(unsafe { (vtbl.lock_server)(factory, 0) }, S_OK);
        unsafe { (vtbl.release)(factory) };
        assert_eq!(can_unload_now(), S_OK);
    }
}

#[cfg(all(not(feature = "v2-shape"), not(feature = "mini")))]
#[test]
fn com_wrappers_match_v1_exports() {
    assert_eq!(ahk_dll::com::com_ahkReady(), 0);
    assert_eq!(ahk_dll::com::com_ahkTerminate(0), 0);
}

#[cfg(feature = "v2-shape")]
#[test]
fn v2_data_exports_are_available() {
    use std::sync::atomic::Ordering;
    let _tid = ahk_dll::exports::g_FirstThreadID.load(Ordering::Acquire);
    let exit_fn = ahk_dll::exports::g_ThreadExitApp;
    exit_fn(999_999);
    // Sentinel `1 as *const u16` must not be dereferenced as a UTF-16 string pointer.
    let _ = unsafe { ahk_dll::exports::ahkPause(1 as *const u16, 0) };
}
