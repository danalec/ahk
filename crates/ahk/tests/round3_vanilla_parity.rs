//! Regression tests for Round 3 vanilla parity fixes across AutoHotkey
//! v1.1.37.02, v2.0.33, and v2.1-alpha.40:
//! - R3-1: `DllCall(..., "HRESULT")` throws `OSError` with unsigned 32-bit
//!   `Number` (`0x800401F3` -> `2147746291`) and empty `Extra`
//! - R3-2: `ComObjFlags(cv [, NewFlags, Mask])` bitmask semantics in v1 & v2
//!   (negative clears bits, positive sets bits, 0 leaves unchanged, 3-arg mask)
//! - R3-3: `ComObject(ProgID)` (`VT_DISPATCH`) delegates `.Ptr` to COM `IDispatch`
//!   (and `ComCall` rejects it via `.Ptr`), while `VT_UNKNOWN` `ComValue` succeeds
//! - R3-4: 2D+ `ComObjArray` enumeration raises `OSError: (0x80004001) Not implemented` in v2
//! - R3-5: `StrPut` with short length throws `ValueError: Invalid Length.` for UTF-16
//!   and writes truncated prefix + throws `OSError (122)` for UTF-8
//! - R3-6: `CallbackCreate(fn, "&", param_count)` validates arity against 1 and passes
//!   address of machine-word parameter list to the script callback
//! - R3-7: v2.1 non-`Struct` `class` with typed fields is rejected cleanly by `DllCall`
//!   with `ValueError: Invalid arg type.` instead of crashing
//! - R3-8: v2.1 `#Module` namespace isolation (`global` writes and reads inside module
//!   functions resolve against the module's own namespace, not `__Main`)

use ahk::desktop::{
    Clipboard, Com, ComAnswer, ComObject, ComValue, Desktop, Dialogs, Files, Hotkeys, Keyboard,
    Machine, MemberWhat, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers,
    Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeType, NativeValue};
use ahk::runtime::{Report, Runtime, Value};
use std::time::Duration;

#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        if address <= 0 || size < 0 {
            return Err("invalid address".to_string());
        }
        let ptr = address as usize as *const u8;
        Ok(unsafe { std::slice::from_raw_parts(ptr, size as usize).to_vec() })
    }
}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Windows for Fake {}
impl Processes for Fake {
    fn run(&mut self, _target: &str, _args: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _p: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Fake {
    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        match code {
            2147746291 => Ok("Invalid class string".to_string()),
            122 => Ok("The data area passed to a system call is too small.".to_string()),
            _ => Err(String::new()),
        }
    }
}
impl Com for Fake {
    fn com_value_is_made(&mut self, kind: i64, value: ComValue) -> Result<ComObject, String> {
        let pointer = match value {
            ComValue::Number(n) => n as i64 as u64,
            ComValue::Pointer(p) => p,
            ComValue::Text(_) => 0,
        };
        Ok(ComObject { pointer, kind })
    }
    fn com_object_of_the_class(
        &mut self,
        _class: &str,
        interface: Option<&str>,
    ) -> Result<ComObject, String> {
        Ok(ComObject {
            pointer: 0x100000,
            kind: if interface.is_some() { 13 } else { 9 },
        })
    }
    fn com_member(
        &mut self,
        _object: &ComObject,
        _what: MemberWhat,
        name: &str,
        _arguments: &[ComValue],
    ) -> Result<ComAnswer, String> {
        Err(format!("This value of type \"Dictionary\" has no property named \"{name}\"."))
    }
    fn com_method_is_called(
        &mut self,
        _object: &ComObject,
        _index: usize,
        _arguments: &mut [ahk::dll::NativeArg],
        returns: NativeType,
        _failure_is_an_error: bool,
    ) -> Result<NativeResult, NativeFailure> {
        Ok(NativeResult {
            kind: returns,
            value: NativeValue::Integer(2),
        })
    }
}
impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        if call.function.eq_ignore_ascii_case("CLSIDFromString") {
            return Ok(NativeResult {
                kind: call.returns,
                value: NativeValue::Integer(0x8004_01F3u32 as i32 as i64),
            });
        }
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
        })
    }
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        if let Some(trampoline) = ahk::callback::the_trampoline_of(address as usize) {
            let mut raw = [0usize; 8];
            for (i, arg) in call.arguments.iter().take(8).enumerate() {
                if let NativeValue::Integer(v) = arg.value {
                    raw[i] = v as usize;
                }
            }
            let res = trampoline(raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7]);
            return Ok(NativeResult {
                kind: call.returns,
                value: NativeValue::Integer(res as i64),
            });
        }
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
        })
    }
    fn create_callback(&mut self, func: &Value, param_count: usize) -> Result<u64, String> {
        Ok(ahk::callback::register_value(func.clone(), param_count) as u64)
    }
    fn free_callback(&mut self, address: u64) {
        ahk::callback::free(address as usize);
    }
    fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
        if address == 0 {
            return None;
        }
        let ptr = address as *const u8;
        Some(unsafe { std::slice::from_raw_parts(ptr, length).to_vec() })
    }
}

fn run_with(d: &'static dyn Dialect, source: &str) -> Report {
    let nodes = ahk::parse_with(source, d).expect("parse");
    let mut fake = Fake;
    Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(d)
        .run(&nodes)
}

#[test]
fn dllcall_hresult_error_uses_unsigned_u32_number_and_empty_extra() {
    let source = r#"
try {
    DllCall("ole32\CLSIDFromString", "WStr", "not-a-guid", "Ptr", Buffer(16), "HRESULT")
} catch OSError as e {
    MsgBox e.Number "|" e.Extra "|" e.What
}
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2147746291||DllCall"]);
}

#[test]
fn com_obj_flags_bitmask_semantics_in_v1_and_v2() {
    let v2_source = r#"
cv := ComValue(3, 12345)
a := ComObjFlags(cv)
b := ComObjFlags(cv, 1)
c := ComObjFlags(cv, -1)
d := ComObjFlags(cv, 3)
e := ComObjFlags(cv, 0)
f := ComObjFlags(cv, 1, 1)
g := ComObjFlags(cv, 0, 1)
h := ComObjFlags(cv, 5, 3)
MsgBox a "," b "," c "," d "," e "," f "," g "," h
"#;
    let r2 = run_with(dialect::v2(), v2_source);
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(r2.output, vec!["0,1,0,3,3,3,2,1"]);

    let v1_source = r#"
cv := ComObject(3, 12345)
out := ComObjFlags(cv) "," ComObjFlags(cv, 1) "," ComObjFlags(cv, -1) "," ComObjFlags(cv, 3) "," ComObjFlags(cv, 0) "," ComObjFlags(cv, 5, 3)
FileAppend, %out%, *
"#;
    let r1 = run_with(dialect::v1(), v1_source);
    assert!(r1.ok, "{:?}", r1.error);
    assert_eq!(r1.output, vec!["0,1,0,3,3,1"]);
}

#[test]
fn com_object_ptr_delegates_to_dispatch_and_com_call_respects_it() {
    let source = r#"
dict := ComObject("Scripting.Dictionary")
try {
    x := dict.Ptr
    p_res := "OK"
} catch PropertyError as e {
    p_res := "PROP"
}
try {
    ComCall(1, dict, "UInt")
    c_res := "OK"
} catch PropertyError as e {
    c_res := "PROP"
}
unk := ComObject("{00000000-0000-0000-0000-000000000001}", "{00000000-0000-0000-C000-000000000046}")
u_res := ComCall(1, unk, "UInt")
MsgBox p_res "|" c_res "|" u_res
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["PROP|PROP|2"]);
}

#[test]
fn com_obj_array_2d_enum_throws_not_implemented_in_v2() {
    let source = r#"
arr := ComObjArray(12, 2, 3)
try {
    for v in arr {
    }
    res := "OK"
} catch OSError as e {
    res := "OS:" e.Message
}
MsgBox res
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["OS:(0x80004001) Not implemented"]);
}

#[test]
fn str_put_short_length_utf16_vs_utf8() {
    let source = r#"
b1 := Buffer(16, 0x41)
try {
    StrPut("abcdef", b1, 2)
    r1 := "OK"
} catch ValueError as e {
    r1 := "VAL:" e.Message
}
b2 := Buffer(16, 0x41)
try {
    StrPut("abcdef", b2, 3, "UTF-8")
    r2 := "OK"
} catch OSError as e {
    r2 := "OS:" e.Number ":" StrGet(b2, 5, "UTF-8")
}
MsgBox r1 "|" r2
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["VAL:Invalid Length.|OS:122:abcAA"]);
}

#[test]
fn callback_create_ampersand_passes_param_list_address() {
    let source = r#"
fn_addr(p) => NumGet(p, 0, "Int") + NumGet(p, A_PtrSize, "Int")
cb := CallbackCreate(fn_addr, "&", 2)
res := DllCall(cb, "Int", 30, "Int", 12, "Int")
CallbackFree(cb)
MsgBox res
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42"]);
}

#[test]
fn v21_non_struct_class_is_rejected_as_invalid_arg_type_in_dllcall() {
    let source = r#"
#Requires AutoHotkey v2.1-alpha.40
class FakeClass {
    x : Int32
}
fc := FakeClass()
try {
    DllCall("kernel32\RtlMoveMemory", FakeClass, fc, FakeClass, fc, "UPtr", 4)
    res := "OK"
} catch ValueError as e {
    res := "VAL:" e.Message
}
MsgBox res
"#;
    let report = run_with(dialect::v2_1(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["VAL:Invalid arg type."]);
}

#[test]
fn v21_module_namespace_isolation_for_globals_and_functions() {
    let source = r#"
#Requires AutoHotkey v2.1-alpha.40
#Module ModA
val := 10
Add(x) => x + val
Bump() {
    global val
    val += 5
    return val
}

#Module ModB
#Import ModA {Add}
DoubleAdd(x) => Add(x) * 2

#Module __Main
#Import ModA
#Import ModA {Add, Bump}
#Import ModB {DoubleAdd}
a1 := ModA.val
a2 := Add(7) "," ModA.Add(7)
a3 := Bump() "," ModA.val
b1 := DoubleAdd(3)
val := 777
a4 := val "," ModA.val "," Add(1)
MsgBox a1 "|" a2 "|" a3 "|" b1 "|" a4
"#;
    let report = run_with(dialect::v2_1(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10|17,17|15,15|36|777,15,16"]);
}
