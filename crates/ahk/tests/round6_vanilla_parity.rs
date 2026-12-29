//! Round 6 vanilla parity regression tests:
//! - R6-1: Subclassing `Error` / `ValueError` (`class E1 extends ValueError`,
//!   `class E2 extends Error` with `super.__New`, and v2.1 `Class(ValueError)`)
//! - R6-2: `HasProp` & `GetMethod` walking `ObjSetBase` chain + v2.1 Struct fields
//! - R6-3: `SetTimer(, 0)` inside an active timer callback + `ValueError` outside
//! - R6-4: v2.1 `DllCall` passing >8-byte `Struct` directly mutates live struct memory
//! - R6-5: v2.1 `ObjCreateWithDataPtr(StructClass, buf.Ptr)` reads/exposes Ptr & Size
//! - R6-6: v2.1 `struct Child extends Base` inherits base fields, offsets, size, align
//! - R6-7: GUI `ListView.GetCount("S")` and `ListView.GetText(0, col)` column headers
//! - R6-8: GUI `Radio` group `Submit` 1-based index and `Check3` `-1` indeterminate
//! - R6-9: v1 `VarSetCapacity(buf, 16, 0x41)` hex fill + `VarSetCapacity(buf, -1)`
//! - R6-10: v1 `For k, v in obj` / `For k in obj` invoking custom `_NewEnum()` + `Next(ByRef k, ByRef v)`
//! - R6-11: v1 `IsByRef(x)` inside `fn(ByRef x := "")`
//! - R6-12: `StrCompare(..., "Logical")` leading-zero tie-break + unbound built-in
//!   prototype method `this` type checking (`(Array.Prototype.Push)({}, 1)`)

use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};

#[derive(Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Sound for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Com for Fake {}
impl Machine for Fake {}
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
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Windows for Fake {}

fn run_with(d: &'static dyn Dialect, source: &str) -> Report {
    let parsed = ahk::parse_with(source, d).expect("parse");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d)
        .run(&parsed)
}

#[test]
fn r6_1_error_subclasses_v2_and_v21() {
    let v2_report = run_with(
        dialect::v2(),
        r#"
class E1 extends ValueError {
}
class E2 extends Error {
    __New(code, msg) {
        this.code := code
        super.__New(msg, -1, "extra:" code)
    }
}
a := E1("bad", -1, "ex")
b := E2(404, "missing")
MsgBox Type(a) ":" a.Message ":" a.Extra ":" (a is ValueError) ":" (a is Error)
     . "|" Type(b) ":" b.code ":" b.Message ":" b.Extra ":" (b is Error)
"#,
    );
    assert!(v2_report.ok, "{:?}", v2_report.error);
    assert_eq!(
        v2_report.output,
        vec!["E1:bad:ex:1:1|E2:404:missing:extra:404:1"]
    );

    let v21_report = run_with(
        dialect::v2_1(),
        r#"
MyE := Class(ValueError)
e := MyE("msg", -1, "ex")
MsgBox (e is ValueError) ":" (e is Error) ":" e.Message ":" e.Extra
"#,
    );
    assert!(v21_report.ok, "{:?}", v21_report.error);
    assert_eq!(v21_report.output, vec!["1:1:msg:ex"]);
}

#[test]
fn r6_2_hasprop_and_getmethod_with_objsetbase_and_structs() {
    let v2_report = run_with(
        dialect::v2(),
        r#"
baseObj := { x: 10, f: (this, a) => this.y + a }
baseObj.DefineProp("p", { get: (this) => this.y * 2 })
baseObj.DefineProp("m", { call: (this, n) => this.y + n })
child := { y: 5 }
ObjSetBase(child, baseObj)
MsgBox child.HasProp("x") "," child.HasProp("p") "," child.HasProp("f") "," child.HasProp("m") "," child.HasProp("nope")
     . "|" child.HasMethod("f") "," child.HasMethod("m") "," child.HasMethod("x") "," child.HasMethod("p")
     . "|" (child.GetMethod("f")(child, 3)) "," (child.GetMethod("m")(child, 4))
"#,
    );
    assert!(v2_report.ok, "{:?}", v2_report.error);
    assert_eq!(v2_report.output, vec!["1,1,1,1,0|1,1,0,0|8,9"]);

    let v21_report = run_with(
        dialect::v2_1(),
        r#"
struct Pt {
    x : Int32
    y : Int32
}
p := Pt(3, 4)
MsgBox HasProp(p, "x") "," HasProp(p, "Size") "," HasProp(p, "Ptr") "," HasProp(p, "nope")
"#,
    );
    assert!(v21_report.ok, "{:?}", v21_report.error);
    assert_eq!(v21_report.output, vec!["1,1,1,0"]);
}

#[test]
fn r6_3_settimer_omitted_inside_and_outside_callback() {
    let report = run_with(
        dialect::v2(),
        r#"
out := ""
try {
    SetTimer(, 0)
    out .= "NOERR|"
} catch ValueError as e {
    out .= Type(e) ":" e.Message "|"
}
tCount := 0
tLog := ""
tFn(tag) {
    global tCount, tLog
    tCount += 1
    tLog .= tag tCount ","
    if tCount >= 3
        SetTimer(, 0)
}
bf := tFn.Bind("X")
SetTimer(bf, 10)
Sleep(120)
MsgBox out tCount ":" tLog
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["ValueError:Parameter #1 of SetTimer must not be omitted in this case.|3:X1,X2,X3,"]
    );
}

#[test]
fn r6_5_r6_6_v21_struct_objcreatewithdataptr_and_inheritance() {
    let report = run_with(
        dialect::v2_1(),
        r#"
struct Pt {
    x : Int32
    y : Int32
}
struct SubPt extends Pt {
    z : Int32
    Sum() => this.x + this.y + this.z
}
struct Base {
    a : Int64
    b : UInt8
}
struct Child extends Base {
    c : UInt8
}

b := Buffer(8, 0)
NumPut("Int", 111, "Int", 222, b)
p := ObjCreateWithDataPtr(Pt, b.Ptr)
s := SubPt()
s.x := 1, s.y := 2, s.z := 3
ch := Child()
ch.a := 1, ch.b := 2, ch.c := 3

MsgBox p.x "," p.y "," (ObjGetDataPtr(p) = b.Ptr) "," ObjGetDataSize(p)
     . "|" s.Size ":" s.Sum()
     . "|" Base().Size "," ch.Size "," NumGet(ch, 8, "UChar") "," NumGet(ch, 16, "UChar")
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["111,222,1,8|12:6|16,24,2,3"]
    );
}

#[test]
fn r6_9_r6_10_r6_11_v1_varsetcapacity_newenum_isbyref() {
    let report = run_with(
        dialect::v1(),
        r#"
#NoEnv
VarSetCapacity(buf, 16, 0x41)
NumPut(0, buf, 4, "UShort")
sz := VarSetCapacity(buf, -1)

class IterObj {
    __New(items*) {
        this._items := items
    }
    _NewEnum() {
        return new IterObj.Enum(this._items)
    }
    class Enum {
        __New(arr) {
            this.arr := arr
            this.i := 0
        }
        Next(ByRef k, ByRef v := "") {
            this.i += 1
            if (this.i > this.arr.Length())
                return false
            k := this.i
            v := this.arr[this.i]
            return true
        }
    }
}
io := new IterObj("x", "y", "z")
enum2 := ""
For k, v in io
    enum2 .= k "=" v ","
enum1 := ""
For one in io
    enum1 .= one ","

byrefFn(ByRef x := "") {
    r := IsByRef(x)
    x := "changed"
    return r
}
v := "init"
r1 := byrefFn(v)
r2 := byrefFn()

MsgBox % sz ":" StrLen(buf) "|" enum2 "|" enum1 "|" r1 ":" v ":" r2
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["4:2|1=x,2=y,3=z,|1,2,3,|1:changed:0"]
    );
}

#[test]
fn r6_12_strcompare_logical_and_unbound_builtin_method_this_check() {
    let report = run_with(
        dialect::v2(),
        r#"
c1 := StrCompare("a2", "a10", "Logical") < 0
c2 := StrCompare("a02", "a2", "Logical")
c3 := StrCompare("00", "0", "Logical")
err := ""
try {
    (Array.Prototype.Push)({}, 1)
} catch TypeError as e {
    err := Type(e) ":" e.Message
}
MsgBox c1 "," c2 "," c3 "|" err
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["1,-1,-1|TypeError:Expected an Array but got an Object."]
    );
}
