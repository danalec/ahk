//! The `Func` class, against a fake desktop.
//!
//! A function never touches the machine: the desktop here is a fake that
//! answers nothing, because nothing is asked of it.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::parse;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing.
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

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Windows for Fake {}
impl WindowsRead for Fake {
}
impl WindowsChange for Fake {
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Native for Fake {}
impl Com for Fake {}

/// A script, and the report of it.
fn run(source: &str) -> Report {
    let mut desktop = Fake;
    let statements = parse(source).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements)
}

#[test]
fn the_arguments_of_obj_bind_method_are_bound() {
    // Measured on the binary of the v2-H: the arguments that follow the
    // name of `ObjBindMethod` are bound, and they come before the arguments
    // of the call -- `ObjBindMethod(o, "m", 1, 2)` followed by `c(3)` calls
    // `m(1, 2, 3)`, which answers 6.
    let report = run(concat!(
        "class K {\n",
        "    m(a, b, c) {\n",
        "        return a + b + c\n",
        "    }\n",
        "}\n",
        "o := K()\n",
        "c := ObjBindMethod(o, \"m\", 1, 2)\n",
        "x := c(3) \"|\" c.Call(3)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("x").map(|value| value.to_text()).as_deref(),
        Some("6|6")
    );
}

#[test]
fn a_function_has_no_address() {
    // Measured on the binary of v2.0.19: a function has no
    // `Ptr` and no `Size`, and the tree does not carry them either.
    let report = run("f := Abs\nx := f.Ptr");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Func\" has no property named \"Ptr\".")
    );
}

#[test]
fn a_function_has_no_address_to_call() {
    let report = run("f := Abs\nx := f.Ptr()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Func\" has no method named \"Ptr\".")
    );
}

#[test]
fn the_flags_of_the_parameters_are_the_ones_of_v2() {
    // Measured on the binary of v2.0.19: `f(a, b?)` answers
    // `IsOptional(2)` one and `IsOptional(1)` zero; a parameter that carries
    // a default is optional too; a method counts its `this` as the first
    // parameter; and a place that the function does not have is refused with
    // "Parameter #1 of Func.Prototype.IsOptional is invalid.".
    let report = run(concat!(
        "f(a, b?) {\n",
        "    return 1\n",
        "}\n",
        "g(&x, y := 2) {\n",
        "    return 1\n",
        "}\n",
        "class C {\n",
        "    m(a, b?) {\n",
        "        return 1\n",
        "    }\n",
        "}\n",
        "t := C()\n",
        "MsgBox f.IsOptional(1) \"|\" f.IsOptional(2) \"|\" g.IsByRef(1) \"|\" g.IsOptional(2) \"|\" t.m.IsOptional(3)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0|1|1|1|1"]);
    let report = run(
        "f(a) {\n    return 1\n}\ntry {\n    x := f.IsOptional(2)\n} catch Any as e {\n    MsgBox e.Message\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of Func.Prototype.IsOptional is invalid."]
    );
}

#[test]
fn a_function_is_not_made_again() {
    let report = run("f := Abs\nx := f.__New()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Func\" has no method named \"__New\".")
    );
}

#[test]
fn a_function_is_not_made() {
    // Measured on the binary of v2.0.19: v2 does not make
    // a function, and the call goes through the base object.
    let report = run(
        "try {\n    x := Func()\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Invalid base. | Object.Call | "]);
}

#[test]
fn the_name_of_a_function_may_not_be_written() {
    // Measured on the binary of v2.0.19: the name of a
    // function is a property that may not be written, and the write of it is
    // refused with "Property is read-only.", the name of the property is in
    // the Extra, and the What is empty.
    let report = run(
        "try {\n    f := (a, b) => a\n    f.Name := \"x\"\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Property is read-only. |  | Name"]);
}
/// The `Bind` of a function binds it to an object.
///
/// Measured on the binary of AutoHotkey v2.0.19: the
/// `t.Method.Bind(t)` is a value of the class `BoundFunc`, and the call of it
/// calls the method with the object.
#[test]
fn the_bind_of_a_method_calls_it_with_the_object() {
    let report = run(
        "class Thing {\n    __New() {\n        this.v := 42\n    }\n    Method(x) {\n        return this.v + x\n    }\n}\nt := Thing()\nf := t.Method.Bind(t)\nMsgBox f(8)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["50"]);
}

/// The `Bind` of a built-in is made too, and the call of it fails: the object
/// is the first argument of the call of the function that is bound, and the
/// built-in takes one parameter.
///
/// Measured on the binary of AutoHotkey v2.0.19: the
/// `Abs.Bind(5)` is a value of the class `BoundFunc`, and the call of it with
/// an argument fails.
#[test]
fn the_bind_of_a_builtin_is_made_and_its_call_fails() {
    let report = run("f := Abs.Bind(5)\nMsgBox f(3)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Too many parameters passed to function.")
    );
}

#[test]
fn capturing_closure_applies_default_parameter_when_argument_is_skipped() {
    let report = run(concat!(
        "mk(base, d := 0) {\n",
        "    acc := base\n",
        "    return (k := 1, more*) => (acc += k + d + more.Length, acc)\n",
        "}\n",
        "f := mk(3)\n",
        "v1 := f(2)\n",
        "v2 := f(, 7, 8)\n",
        "MsgBox Type(f) \"|\" v1 \"|\" v2\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Closure|5|8"]);
}

#[test]
fn boundfunc_preserves_omitted_parameter_holes() {
    let report = run(concat!(
        "f(a := 1, b := 2, c := 3) => a \",\" b \",\" c\n",
        "bf := f.Bind(, 20)\n",
        "bf_blank := f.Bind(\"\", 20)\n",
        "MsgBox bf(10, 30) \"|\" bf(, 30) \"|\" bf() \"|\" bf_blank(10)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10,20,30|1,20,30|1,20,3|,20,10"]);
}
