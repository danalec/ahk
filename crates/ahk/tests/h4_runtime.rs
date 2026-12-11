//! The readings of the phase H4 that live in the runtime, against a machine
//! of the test.
//!
//! Three readings of the binary of the v1-H (1.1.37.02) are pinned here,
//! each of them measured with `--headless /ErrorStdOut`, one process per
//! probe:
//!
//! * **The dynamic call of the v1 calls the value that the name holds.**
//!   `%c%(3)` with `c := Func("MyFunc")` answers `6`, and `%c%(6, 7, 2)`
//!   with `c := DynaCall("kernel32\MulDiv", "iii")` answers `21` -- the
//!   name is not built when the value that carries it is a function, a bound
//!   function or an object of a `DynaCall`. A name that is built from texts
//!   and numbers goes on the way it was: `c := "MyFunc"` calls `MyFunc(3)`,
//!   and `%a%%b%(3)` calls the function of the name the two pieces make.
//! * **The `What` of the refusal of a name of a method that is no type is
//!   the name of the action of the line that runs.** The fork raises
//!   "Invalid return type." with `ScriptError`, and the exception has no
//!   `What` of its own: it is `g_act[mActionType].Name`
//!   (`source/script.cpp:18640-18647`). So `x := f.NewText(6, 7, 2)` and
//!   `x := g(f.NewText(6, 7, 2))` carry `:=`, `x += ...` carries `+=`,
//!   `x -= ...` carries `-=`, `x *= ...` carries `*=`, `x /= ...` carries
//!   `/=`, a `while` carries `While` and a `return` carries `Return`, and a
//!   statement of its own, a `.=`, an assignment to a property or to an item
//!   and the condition of an `if` carry the empty text. The refusal is
//!   raised out of the condition of an `if` and of a `while`, where the v1
//!   does not report the failure of a condition. A command of the v1 carries
//!   the name of the row of the command, whatever the case it was written
//!   with.
//! * **`base` and `__Class` of an object of a `DynaCall` are read like every
//!   other name under the h1**: `f.base` and `f.__Class` are the call with
//!   the name for the first argument, and they answer `-1` for a `MulDiv`.
//!   The page says that a call which wants them for an argument writes them
//!   in brackets, and the binary reads the brackets and the point the same
//!   way.
//! * **The base of an object of a `DynaCall` is the prototype of its class
//!   under the h2**: `f.base` is a `Prototype` whose `__Class` is `DynaCall`,
//!   one object for the whole run, and the chain below it is measured on the
//!   binary of the v2-H.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeArg, NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// The desktop of the tests: a machine of the test that answers `MulDiv`
/// with the arithmetic of its prototype, so that a call that is made is
/// seen.
#[derive(Debug, Default)]
struct Fake {
    /// The calls the script made, the way the machine saw them.
    calls: Vec<String>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Fake {}
impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        self.calls.push(format!(
            "{}\\{}({})",
            call.library,
            call.function,
            the_arguments(call)
        ));
        let function = call.function.to_lowercase();
        if function != "muldiv" {
            return Err(NativeFailure::no_function(&format!(
                "there is no {function} in the machine of the test"
            )));
        }
        let returns = call.returns;
        let (a, b, c) = (
            the_number(call.arguments.first()),
            the_number(call.arguments.get(1)),
            the_number(call.arguments.get(2)),
        );
        Ok(NativeResult {
            kind: returns,
            value: NativeValue::Integer(if c == 0 {
                -1
            } else {
                a.wrapping_mul(b).wrapping_div(c)
            }),
        })
    }
}
impl Network for Fake {}
impl Pictures for Fake {}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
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
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// The number of an argument of a call.
fn the_number(argument: Option<&NativeArg>) -> i64 {
    match argument.map(|argument| &argument.value) {
        Some(NativeValue::Integer(number)) => *number,
        Some(NativeValue::Float(number)) => *number as i64,
        _ => 0,
    }
}

/// The arguments of a call, the way the log of the machine writes them.
fn the_arguments(call: &NativeCall) -> String {
    let arguments: Vec<String> = call
        .arguments
        .iter()
        .map(|argument| match &argument.value {
            NativeValue::Integer(number) => number.to_string(),
            NativeValue::Float(number) => number.to_string(),
            NativeValue::Bytes(bytes) => {
                let text = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
                format!("'{}'", String::from_utf8_lossy(text))
            }
        })
        .collect();
    arguments.join(", ")
}

/// Run a script of a gate against the machine of the test, and answer the
/// report and the calls the machine saw.
fn run(source: &str, dialect: &'static dyn Dialect) -> (Report, Vec<String>) {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut fake = Fake::default();
    let report = Runtime::new(&mut fake, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    (report, fake.calls)
}

/// The script of the v1 that catches the refusal of a call of `DynaCall`
/// and writes the `What`, the `Message` and the `Extra` of the exception.
fn the_caught_refusal(statement: &str) -> String {
    format!(
        concat!(
            "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
            "try {{\n{0}\nout := \"no refusal\"\n}}\n",
            "catch e {{\nout := e.What . \"|\" . e.Message . \"|\" . e.Extra\n}}\n",
            "FileAppend, %out%, *\n"
        ),
        statement
    )
}

/// The dynamic call of the v1 calls the value that the name holds.
///
/// Measured on the binary of the v1-H: `%c%(3)` with `c := Func("MyFunc")`
/// answers `6`, `%c%(6, 7, 2)` with a `DynaCall` of `MulDiv` answers `21`,
/// and `%b%(2)` with `b := ObjBindMethod(f, "Int", 6, 7)` answers `21` as
/// well. A name that pieces make is built the way it was: `c := "MyFunc"`
/// calls `MyFunc(3)`, and `%a%%b%(3)` calls the function of the name the
/// two pieces make.
#[test]
fn the_dynamic_call_of_the_v1_calls_the_value_that_the_name_holds() {
    let (report, calls) = run(
        r#"
MyFunc(a) {
    return a * 2
}
c := Func("MyFunc")
x := %c%(3)
FileAppend, %x%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the function: {:?}", report.error);
    assert!(calls.is_empty(), "the function asked the machine: {calls:?}");
    assert_eq!(report.output.join(""), "6", "a function that the name holds");

    let (report, calls) = run(
        r#"
c := DynaCall("kernel32\MulDiv", "iii")
x := %c%(6, 7, 2)
FileAppend, %x%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the DynaCall: {:?}", report.error);
    assert_eq!(
        report.output.join(""),
        "21",
        "a DynaCall that the name holds"
    );
    assert_eq!(
        calls,
        ["kernel32\\MulDiv(6, 7, 2)"],
        "the DynaCall asked the machine"
    );

    let (report, calls) = run(
        r#"
f := DynaCall("kernel32\MulDiv", "iii")
b := ObjBindMethod(f, "Int", 6, 7)
x := %b%(2)
FileAppend, %x%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the bound method: {:?}", report.error);
    assert_eq!(
        report.output.join(""),
        "21",
        "a bound method that the name holds"
    );
    assert_eq!(
        calls,
        ["kernel32\\MulDiv(6, 7, 2)"],
        "the bound method asked the machine"
    );
}

/// A name that the pieces make is built the way it was, and the function of
/// that name is called.
#[test]
fn a_name_that_the_pieces_make_is_built_and_its_function_is_called() {
    let (report, calls) = run(
        r#"
MyFunc(a) {
    return a * 2
}
c := "MyFunc"
x := %c%(3)
a := "My"
b := "Func"
y := %a%%b%(3)
FileAppend, % x . "|" . y, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert_eq!(report.output.join(""), "6|6", "the two names were built");
}

/// The `What` of the refusal of a name of a method that is no type is the
/// name of the action of the line that runs.
///
/// Measured on the binary of the v1-H: the exception of `ScriptError` has
/// no `What` of its own, and it takes the name of the action of the line --
/// `:=` for the right side of an assignment, `+=`, `-=`, `*=` and `/=` for
/// the operators that have a line of their own, `While` and `Return` for
/// those two, and the empty text for a statement of its own, for a `.=`,
/// for an assignment to a property or to an item and for the condition of
/// an `if`.
#[test]
fn the_what_of_the_refusal_of_a_name_that_is_no_type_is_the_action_of_the_line() {
    for (statement, what) in [
        ("x := f.NewText(6, 7, 2)", ":="),
        ("x := g(f.NewText(6, 7, 2))", ":="),
        ("%v% := f.NewText(6, 7, 2)", ":="),
        ("x += f.NewText(6, 7, 2)", "+="),
        ("x -= f.NewText(6, 7, 2)", "-="),
        ("x *= f.NewText(6, 7, 2)", "*="),
        ("x /= f.NewText(6, 7, 2)", "/="),
        ("f.NewText(6, 7, 2)", ""),
        ("x .= f.NewText(6, 7, 2)", ""),
        ("o.y := f.NewText(6, 7, 2)", ""),
        ("o[1] := f.NewText(6, 7, 2)", ""),
        ("if (f.NewText(6, 7, 2))\n    out := \"no refusal\"", ""),
        ("while (f.NewText(6, 7, 2))\n    out := \"no refusal\"", "While"),
    ] {
        let (report, calls) = run(
            &the_caught_refusal(&format!(
                "g(v) {{\n    return v\n}}\nv := \"x\"\nx := 1\no := {{}}\no[1] := 0\n{statement}"
            )),
            ahk::dialect::h1(),
        );
        assert!(report.ok, "{statement}: {:?}", report.error);
        assert!(
            calls.is_empty(),
            "{statement} asked the machine: {calls:?}"
        );
        assert_eq!(
            report.output.join(""),
            format!("{what}|Invalid return type.|"),
            "the refusal of `{statement}`"
        );
    }
}

/// The `What` of the refusal inside a function is the action of the line of
/// the function: a `return` carries `Return`, and an assignment carries
/// `:=`.
#[test]
fn the_what_of_the_refusal_inside_a_function_is_the_action_of_its_line() {
    let (report, calls) = run(
        r#"
g() {
    global f
    return f.NewText(6, 7, 2)
}
h() {
    global f
    x := f.NewText(6, 7, 2)
    return x
}
f := DynaCall("kernel32\MulDiv", "iii")
out := ""
try {
    y := g()
    out .= "no refusal|"
} catch e {
    out .= e.What . "|" . e.Message . "|"
}
try {
    z := h()
    out .= "no refusal|"
} catch e {
    out .= e.What . "|" . e.Message . "|"
}
FileAppend, %out%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "Return|Invalid return type.|:=|Invalid return type.|",
        "the two lines of the functions"
    );
}

/// The refusal of a name that is no type is raised out of the condition of
/// an `if` and of a `while`, where the v1 does not report the failure of a
/// condition.
///
/// Measured on the binary of the v1-H: `if (f.NewText(6, 7, 2))` inside a
/// `try` is taken by the `catch`, and the exception carries the empty text
/// for its `What`. Outside a `try` the thread ends with the refusal.
#[test]
fn the_refusal_of_a_name_that_is_no_type_is_raised_out_of_a_condition() {
    let (report, calls) = run(
        r#"
f := DynaCall("kernel32\MulDiv", "iii")
out := ""
try {
    if (f.NewText(6, 7, 2))
        out := "no refusal"
    else
        out := "false"
} catch e {
    out := e.What . "|" . e.Message . "|" . e.Extra
}
FileAppend, %out%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "|Invalid return type.|",
        "the condition of the if was refused"
    );

    // Outside a `try` the refusal is the failure of the run, and the
    // statement that comes after the `if` does not run.
    let (report, calls) = run(
        r#"
f := DynaCall("kernel32\MulDiv", "iii")
if (f.NewText(6, 7, 2))
    out := "no refusal"
FileAppend, "ran", *
"#,
        ahk::dialect::h1(),
    );
    assert!(!report.ok, "the run did not fail: {:?}", report.output);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert!(
        report
            .error
            .as_ref()
            .is_some_and(|error| error == "Invalid return type."),
        "the failure of the run: {:?}",
        report.error
    );
    assert!(
        report.output.is_empty(),
        "the statement after the if ran: {:?}",
        report.output
    );
}

/// The `What` of the refusal of a name that is no type is the name of the
/// command of the line that runs.
///
/// Measured on the binary of the v1-H: `FileAppend, % f.NewText(6, 7, 2)`,
/// `MsgBox, % f.NewText(6, 7, 2)` and `msgbox, % f.NewText(6, 7, 2)` carry
/// `FileAppend`, `MsgBox` and `MsgBox`, and a `FileAppend` inside a function
/// carries `FileAppend`: the name of the row of the command, whatever the
/// case it was written with (`source/script.cpp:18640-18647`).
///
/// **Measured and not carried.** The fork refuses `IfInString, x, %
/// f.NewText(6, 7, 2)` with `IfInString` for its `What`, and the tree raises
/// no refusal at all: the parameters of a command of the v1 that has a body
/// are read as texts with the substitution of the v1, and a `%` expression
/// is not evaluated there -- `IfInString, x, % needle` answers "no" where the
/// fork answers "yes". `StringLen, n, % f.NewText(6, 7, 2)` raises nothing
/// in the tree either: it ignores the third parameter of the command.
#[test]
fn the_what_of_the_refusal_of_a_legacy_command_is_the_name_of_the_command() {
    for (statement, what) in [
        ("FileAppend, % f.NewText(6, 7, 2), *", "FileAppend"),
        ("MsgBox, % f.NewText(6, 7, 2)", "MsgBox"),
        ("msgbox, % f.NewText(6, 7, 2)", "MsgBox"),
    ] {
        let (report, calls) = run(
            &format!(
                concat!(
                    "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                    "x := \"\"\n",
                    "out := \"\"\n",
                    "try {{\n{0}\nout := \"no refusal\"\n}}\n",
                    "catch e {{\nout := e.What . \"|\" . e.Message . \"|\" . e.Extra\n}}\n",
                    "FileAppend, %out%, *\n"
                ),
                statement
            ),
            ahk::dialect::h1(),
        );
        assert!(report.ok, "{statement}: {:?}", report.error);
        assert!(
            calls.is_empty(),
            "{statement} asked the machine: {calls:?}"
        );
        assert_eq!(
            report.output.join(""),
            format!("{what}|Invalid return type.|"),
            "the refusal of `{statement}`"
        );
    }

    // A command inside a function carries the name of the command of the
    // line of the function.
    let (report, calls) = run(
        r#"
g() {
    global f
    FileAppend, % f.NewText(6, 7, 2), *
}
f := DynaCall("kernel32\MulDiv", "iii")
out := ""
try {
    g()
    out := "no refusal"
} catch e {
    out := e.What . "|" . e.Message . "|" . e.Extra
}
FileAppend, %out%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert_eq!(
        report.output.join(""),
        "FileAppend|Invalid return type.|",
        "the command inside a function"
    );
}

/// `base` and `__Class` of an object of a `DynaCall` are read like every
/// other name under the h1: the name is the first argument of the call.
///
/// Measured on the binary of the v1-H: `f.base`, `f.__Class`, `f.Base` and
/// `f.__CLASS` answer `-1` with `f := DynaCall("kernel32\MulDiv", "iii")`,
/// the way `f["base"]` and `f["__Class"]` do.
#[test]
fn the_base_and_the_class_of_a_dynacall_are_a_call_under_the_h1() {
    let (report, calls) = run(
        r#"
f := DynaCall("kernel32\MulDiv", "iii")
x := f.base
y := f.__Class
z := f.Base
w := f.__CLASS
FileAppend, % x . "|" . y . "|" . z . "|" . w, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.join(""), "-1|-1|-1|-1", "the four names");
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(0, 0, 0)",
            "kernel32\\MulDiv(0, 0, 0)",
            "kernel32\\MulDiv(0, 0, 0)",
            "kernel32\\MulDiv(0, 0, 0)",
        ],
        "the four names were calls"
    );
}

/// The base of an object of a `DynaCall` is the prototype of its class
/// under the h2.
///
/// Measured on the binary of the v2-H: `f.base` is an object whose `Type` is
/// `Prototype` and whose `__Class` is `DynaCall`; it is one object for the
/// whole run (`f.base = f.base` is 1) and it is not the base of an object of
/// the script (`f.base = o.base` is 0). Its own base is a prototype of the
/// `Object` that is not the base of an object of the script either
/// (`f.base.base = o.base` is 0), and the base of that one is the prototype
/// of the `Any` that the chain of an object of the script reaches
/// (`f.base.base.base = o.base.base` is 1). The text of `f.base` is refused
/// with `Expected a String but got a Prototype.`, an empty `What` and an
/// empty `Extra`.
///
/// Under the h1 the name is the first argument of a call, and nothing moves
/// there.
#[test]
fn the_base_of_a_dynacall_is_the_prototype_of_its_class_under_the_h2() {
    let (report, calls) = run(
        r#"
f := DynaCall("kernel32\MulDiv", "iii")
o := {a: 1}
class Foo {
}
out := ""
b := f.base
out .= "base: " IsObject(b) " " Type(b) " " b.__Class "|"
out .= "same: " (f.base = f.base) " " (f.base = o.base) "|"
out .= "base.base: " Type(f.base.base) " " f.base.base.__Class " " (f.base.base = o.base) "|"
out .= "base.base.base: " Type(f.base.base.base) " " (f.base.base.base = o.base.base) "|"
out .= "neighbours: " Type(o.base) " " o.base.__Class " " Type(o.base.base) " " o.base.base.__Class " " Type(Foo.base) " " f.__Class "|"
try {
    out .= "text: [" f.base "]"
} catch as e {
    out .= "text: [" e.What "]|[" e.Message "]|[" e.Extra "]"
}
FileAppend(out, "*")
"#,
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.is_empty(), "the machine was asked: {calls:?}");
    assert_eq!(
        report.output.join(""),
        concat!(
            "base: 1 Prototype DynaCall|",
            "same: 1 0|",
            "base.base: Prototype Object 0|",
            "base.base.base: Prototype 1|",
            "neighbours: Prototype Object Prototype Any Class DynaCall|",
            "text: []|[Expected a String but got a Prototype.]|[]"
        ),
        "the h2 wrote"
    );
}
