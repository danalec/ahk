//! Regression tests for Round 1 vanilla parity fixes across AutoHotkey
//! v1.1.37.02, v2.0.33, and v2.1-alpha.40:
//! - `super` property getters/setters and parameterized indexers (`super[k]`)
//! - `__Set` / `__Get` / `__Call` precedence (including `__Init` & `Prototype`)
//! - `DefineProp({call: ...})` read value & `HasMethod` on callable properties
//! - `ObjSetBase` + `is` operator
//! - Deterministic `__Delete()` on local/global/static/property overwrite & scope exit
//! - Nested closure capturing outer `static` variables
//! - `Func.Prototype.IsByRef()` / `IsOptional()` with omitted and invalid args
//! - v1 `Func.Bind` holes (append rather than backfill) & `base` meta-chain propagation
//! - v2.0 syntax rejection of `return unset` / `() => unset` vs v2.1 acceptance
//! - v2.1 `Object.Prototype.Props()` alphabetical evaluation including getters
//! - Inherited nested classes (`SubOuter.Inner`)
//! - `Primitive` prototypes (`String.Prototype`, `Integer.Prototype`) deriving from `Any`

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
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
impl Com for Fake {}
impl Native for Fake {}

fn run_with(d: &'static dyn Dialect, source: &str) -> Report {
    let nodes = ahk::parse_with(source, d).expect("parse");
    let mut fake = Fake;
    Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(d)
        .run(&nodes)
}

#[test]
fn super_property_and_indexer_accessors_v2() {
    let source = r#"
class Base {
    _x := 10
    _m := Map()
    Val {
        get => this._x
        set => this._x := value * 2
    }
    __Item[k] {
        get => this._m.Has(k) ? this._m[k] : "none"
        set => this._m[k] := "B:" . value
    }
}
class Sub extends Base {
    Val {
        get => super.Val + 1
        set => super.Val := value + 3
    }
    __Item[k] {
        get => "S(" . super[k] . ")"
        set => super[k] := value . "!"
    }
}
s := Sub()
FileAppend(s.Val . "`n", "*")
s.Val := 5
FileAppend(s.Val . "`n", "*")
FileAppend(s["a"] . "`n", "*")
s["a"] := "hi"
FileAppend(s["a"] . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "11\n17\nS(none)\nS(B:hi!)\n");
}

#[test]
fn meta_precedence_init_and_prototype_v2() {
    let source = r#"
class Meta {
    own := "own_val"
    __Get(name, params) {
        FileAppend("__Get:" . name . ":" . params.Length . "`n", "*")
        return "get:" . name
    }
    __Set(name, params, val) {
        FileAppend("__Set:" . name . ":" . params.Length . ":" . val . "`n", "*")
    }
    __Call(name, params) {
        FileAppend("__Call:" . name . ":" . params.Length . "`n", "*")
        return "call:" . name
    }
}
FileAppend("pg=" . Meta.Prototype.missing . "`n", "*")
Meta.Prototype.pf := 1
FileAppend("pc=" . Meta.Prototype.noM() . "`n", "*")
m := Meta()
FileAppend(m.own . "`n", "*")
m.dyn[5] := 77
FileAppend(m.noSuch("hi") . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(
        report.console,
        "__Get:missing:0\npg=get:missing\n__Set:pf:0:1\n__Call:noM:0\npc=call:noM\n__Set:own:0:own_val\n__Get:own:0\nget:own\n__Set:dyn:1:77\n__Call:noSuch:1\ncall:noSuch\n"
    );
}

#[test]
fn define_prop_call_descriptor_and_has_method_v2() {
    let source = r#"
o := {}
fn := (this, x) => x * 2
o.DefineProp("m", { call: fn })
o.v := fn
o.DefineProp("g", { get: (this) => fn })
FileAppend((o.m == fn) . ":" . o.HasMethod("m") . ":" . o.HasMethod("v") . ":" . o.HasMethod("g") . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "1:1:1:0\n");
}

#[test]
fn obj_set_base_updates_is_operator_v2() {
    let source = r#"
class A {
}
class B extends A {
}
o := {}
ObjSetBase(o, B.Prototype)
FileAppend((o is B) . ":" . (o is A) . ":" . (o is Object) . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "1:1:1\n");
}

#[test]
fn deterministic_destructor_on_overwrite_and_scope_exit_v2() {
    let source = r#"
class Track {
    __New(name) {
        this.name := name
        FileAppend("new:" . name . "`n", "*")
    }
    __Delete() {
        FileAppend("del:" . this.name . "`n", "*")
    }
}
Test() {
    a := Track("a")
    b := Track("b")
    a := Track("a2")
    FileAppend("end_fn`n", "*")
}
Test()
FileAppend("after_fn`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(
        report.console,
        "new:a\nnew:b\nnew:a2\ndel:a\nend_fn\ndel:a2\ndel:b\nafter_fn\n"
    );
}

#[test]
fn nested_closure_mutates_outer_static_v2() {
    let source = r#"
Make() {
    static s := 100
    Mid() {
        Inner() {
            s += 1
            return s
        }
        return Inner
    }
    return Mid
}
f := Make()()
FileAppend(f() . ":" . f() . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "101:102\n");
}

#[test]
fn func_isbyref_and_isoptional_omitted_and_invalid_v2() {
    let source = r#"
F1(a) => a
F2(a, b*) => a
F3(&a) => a
TryLog(label, fn) {
    try {
        r := fn()
        FileAppend(label . ":OK:" . r . "`n", "*")
    } catch Any as e {
        FileAppend(label . ":ERR:" . Type(e) . "`n", "*")
    }
}
TryLog("f1_opt", () => F1.IsOptional())
TryLog("f2_opt", () => F2.IsOptional())
TryLog("f1_ref", () => F1.IsByRef())
TryLog("f3_ref", () => F3.IsByRef())
TryLog("f1_ref0", () => F1.IsByRef(0))
TryLog("f1_opt0", () => F1.IsOptional(0))
TryLog("f1_str", () => F1.IsByRef("abc"))
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(
        report.console,
        "f1_opt:OK:0\nf2_opt:OK:1\nf1_ref:OK:0\nf3_ref:OK:1\nf1_ref0:ERR:ValueError\nf1_opt0:ERR:ValueError\nf1_str:ERR:ValueError\n"
    );
}

#[test]
fn return_unset_rejected_in_v2_0_allowed_in_v2_1() {
    assert!(ahk::parse_with("F() {\n return unset\n}\n", dialect::v2()).is_err());
    assert!(ahk::parse_with("f := () => unset\n", dialect::v2()).is_err());
    assert!(ahk::parse_with("F() {\n return unset\n}\n", dialect::v2_1()).is_ok());
    assert!(ahk::parse_with("f := () => unset\n", dialect::v2_1()).is_ok());
}

#[test]
fn v2_1_props_method_evaluates_getters_alphabetically() {
    let source = r#"
#Requires AutoHotkey v2.1-alpha.40
class Base {
    bx := 1
    BP => 2
}
class Sub extends Base {
    sx := 3
    SP => 4
}
s := Sub()
for k, v in s.Props()
    FileAppend(k . "=" . v . "`n", "*")
"#;
    let report = run_with(dialect::v2_1(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "BP=2\nbx=1\nSP=4\nsx=3\n");
}

#[test]
fn inherited_nested_class_and_primitive_prototypes_v2() {
    let source = r#"
class Outer {
    class Inner {
        static Who() => "Outer.Inner"
    }
}
class SubOuter extends Outer {
}
FileAppend(SubOuter.Inner.Who() . "`n", "*")
try {
    String.Prototype.DefineProp("Bad", { call: (this) => this })
    FileAppend("UNEXPECTED`n", "*")
} catch MethodError {
    FileAppend("MethodError`n", "*")
}
Object.Prototype.DefineProp.Call(String.Prototype, "Dbl", { call: (this) => this . this })
FileAppend("ab".Dbl() . "`n", "*")
"#;
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "Outer.Inner\nMethodError\nabab\n");
}

#[test]
fn v1_bind_holes_and_base_meta_propagation() {
    let source = r#"
Add(a, b := 10, c := 100) {
    return a + b + c
}
f := Func("Add").Bind(1, , 200)
FileAppend, % f.Call(20) . "`n", *

base1 := { __Get: Func("B1Get"), __Set: Func("B1Set"), __Call: Func("B1Call"), fallback: "b1" }
base2 := { base: base1, __Get: Func("B2Get"), __Set: Func("B2Set"), __Call: Func("B2Call") }
obj := { base: base2 }
B2Get(this, k) {
    if (k = "stop")
        return "s2"
}
B1Get(this, k) {
    if (k = "deep")
        return "d1"
}
B2Set(this, k, v) {
    if (k = "blk")
        return "no"
}
B1Set(this, k, v) {
}
B2Call(this, name, p*) {
    if (name = "h")
        return "c2"
}
B1Call(this, name, p*) {
    return "c1:" . name
}
FileAppend, % obj.stop . "|" . obj.deep . "|" . obj.fallback . "|" . obj.HasKey("blk") . "|" . obj.h() . "`n", *
"#;
    let report = run_with(dialect::v1(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "211\ns2|d1|b1|c1:HasKey|c2\n");
}
