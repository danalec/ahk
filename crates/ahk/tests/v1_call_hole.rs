//! The call of the v1 whose argument is a hole, and the call whose argument
//! holds a list that holds nothing.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-headless/bin/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
//! what runs, what is answered and what the refusal at the load says. When
//! the binary and the tree disagree, the binary is the authority.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that does nothing.
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Files for Fake {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok("C:\\work".to_string())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn attributes_of_the_pattern(
        &mut self,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}
impl Processes for Fake {
    fn run(&mut self, _program: &str, _arguments: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _name: &str) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no screen".into())
    }
}
impl Dialogs for Fake {
    fn msg_box_with_the_timeout(
        &mut self,
        _text: &str,
        _title: &str,
        _options: i64,
        _timeout: Option<f64>,
    ) -> Result<String, String> {
        Ok("OK".to_string())
    }
}

/// Run a script of the v1, and answer with the report.
fn run(script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The refusal of the load of a script of the v1.
fn the_refusal(script: &str) -> String {
    ahk::parse_with(script, dialect::v1())
        .expect_err("the script of the v1 is refused")
        .message
}

/// The functions of the scripts: `F` and `G` write that they ran.
const THE_CALLS: &str = concat!(
    "F() {\n  FileAppend, % \"F;\", *\n  return \"f\"\n}\n",
    "G() {\n  FileAppend, % \"G;\", *\n  return \"g\"\n}\n",
);

/// The `G` of the scripts whose `F` the test declares.
const THE_G: &str = "G() {\n  FileAppend, % \"G;\", *\n  return \"g\"\n}\n";

/// The functions of the scripts of the hole: `K` writes its parameters.
const THE_FUNCTIONS: &str = concat!(
    "F() {\n  FileAppend, % \"F;\", *\n  return \"f\"\n}\n",
    "G() {\n  FileAppend, % \"G;\", *\n  return \"g\"\n}\n",
    "K(a, b) {\n  FileAppend, % \"K a=[\" a \"] b=[\" b \"];\", *\n  return \"k\"\n}\n",
);

/// The classes of the scripts of the poison: the methods write that they ran
/// and their parameters.
const THE_CLASSES: &str = concat!(
    "class C0 {\n  Method() {\n    FileAppend, % \"M0;\", *\n    return \"m\"\n  }\n}\n",
    "class C1 {\n  Method(a) {\n    FileAppend, % \"M1 a=[\" a \"];\", *\n    return \"m\"\n  }\n}\n",
    "class C2 {\n  Method(a, b) {\n    FileAppend, % \"M2 a=[\" a \"] b=[\" b \"];\", *\n    return \"m\"\n  }\n}\n",
    "f0 := new C0\nf1 := new C1\nf2 := new C2\n",
);

/// Run the expression on the head that the test gives, and answer what the
/// script wrote: what ran, in order, and the value of `x`.
fn the_answer_of_the_expression(head: &str, expression: &str) -> String {
    let script = format!(
        "{head}try {{\n  x := {expression}\n  FileAppend, % \"x=[\" x \"]`n\", *\n}} catch e {{\n  FileAppend, % \"caught \" e.What \": \" e.Message \"`n\", *\n}}\nFileAppend, % \"end`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{expression}: {:?}", report.error);
    the_output(&report)
}

/// The `F` of the scripts that go through a value.
fn the_function(declaration: &str) -> String {
    format!("{declaration}g := Func(\"F\")\n")
}

/// The `Call` of a function of the v1 checks no number of arguments, and the
/// function runs only when every parameter that has no default has a value.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(1, 2, 3)` of a function
/// that takes no parameter is made, and so is the `g.Call(1, 2, 3)` of a
/// function that takes one; the `g.Call(1)` of a function that takes two is
/// not made, and neither is the `g.Call()` of a function whose first
/// parameter is required. A hole in the place of a parameter that has no
/// default keeps the call from being made: the `g.Call(1,,2)` of a function
/// that takes two does not run it. The answer of a call that is not made is
/// the empty text, and no failure of the number of the arguments is thrown.
/// The parameters that come after a hole take their default: the
/// `g.Call(1,,2)` of `F(a, b="d")` runs it with `a` one and `b` the default.
/// The tree threw "Too many parameters passed to function." and "Missing a
/// required parameter.".
#[test]
fn the_call_through_a_value_that_holds_a_hole_is_not_made() {
    let f0 = "F() {\n  FileAppend, % \"F;\", *\n  return \"f\"\n}\n";
    let f1 = "F(a) {\n  FileAppend, % \"F a=[\" a \"];\", *\n  return \"f\"\n}\n";
    let f2 = "F(a, b) {\n  FileAppend, % \"F a=[\" a \"] b=[\" b \"];\", *\n  return \"f\"\n}\n";
    let f3 = "F(a, b, c) {\n  FileAppend, % \"F a=[\" a \"] b=[\" b \"] c=[\" c \"];\", *\n  return \"f\"\n}\n";
    let f1o = "F(a, b=\"d\") {\n  FileAppend, % \"F a=[\" a \"] b=[\" b \"];\", *\n  return \"f\"\n}\n";
    let fv = concat!(
        "F(a, b*) {\n",
        "  FileAppend, % \"F a=[\" a \"] len=\" b.Length() \" b1=[\" b[1] \"] b2=[\" b[2] \"] b3=[\" b[3] \"];\", *\n",
        "  return \"f\"\n}\n"
    );
    for (declaration, expression, answer) in [
        // The hole in the place of a parameter that has no default.
        (f2, "g.Call(1,,2)", "x=[]\nend\n"),
        (f3, "g.Call(1,,2)", "x=[]\nend\n"),
        (f3, "g.Call(1,2,,3)", "x=[]\nend\n"),
        (f2, "g.Call(,,2)", "x=[]\nend\n"),
        (f1, "g.Call(,,2)", "x=[]\nend\n"),
        // The argument that is not there at all.
        (f2, "g.Call(1)", "x=[]\nend\n"),
        (f1, "g.Call()", "x=[]\nend\n"),
        (fv, "g.Call()", "x=[]\nend\n"),
        // The hole that comes after every parameter that has no default.
        (f2, "g.Call(1,2,,3)", "F a=[1] b=[2];x=[f]\nend\n"),
        (
            f3,
            "g.Call(1,2,3,,4)",
            "F a=[1] b=[2] c=[3];x=[f]\nend\n",
        ),
        // The hole in the place of a parameter that has a default, and the
        // arguments that the function does not take.
        (f0, "g.Call(1,,2)", "F;x=[f]\nend\n"),
        (f1, "g.Call(1,,2)", "F a=[1];x=[f]\nend\n"),
        (f1o, "g.Call(1,,2)", "F a=[1] b=[d];x=[f]\nend\n"),
        (f1o, "g.Call(1,2,,3)", "F a=[1] b=[2];x=[f]\nend\n"),
        (f0, "g.Call(1,2,3)", "F;x=[f]\nend\n"),
        (f1, "g.Call(1,2,3)", "F a=[1];x=[f]\nend\n"),
        (f2, "g.Call(1,2,3)", "F a=[1] b=[2];x=[f]\nend\n"),
        (f2, "g.Call(1,2)", "F a=[1] b=[2];x=[f]\nend\n"),
        // The function that takes the rest of the arguments is called, and
        // the hole is an item of the rest.
        (
            fv,
            "g.Call(1,,2)",
            "F a=[1] len=2 b1=[] b2=[2] b3=[];x=[f]\nend\n",
        ),
        (
            fv,
            "g.Call(1,2,,3)",
            "F a=[1] len=3 b1=[2] b2=[] b3=[3];x=[f]\nend\n",
        ),
        (
            fv,
            "g.Call(1,,2,3)",
            "F a=[1] len=3 b1=[] b2=[2] b3=[3];x=[f]\nend\n",
        ),
    ] {
        let head = the_function(declaration);
        assert_eq!(
            the_answer_of_the_expression(&head, expression),
            answer,
            "{expression}"
        );
    }
}

/// The line goes on after the call that a hole kept from being made, and
/// the answer of that call is the empty text.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(1,,2) . G()` of a
/// function that takes two runs `G()` and answers what `G()` answers -- the
/// answer of the call that was not made is the empty text, and it is not the
/// operand that is not there: the line does not stop there, the `&&` answers
/// zero without running its right side, the ternary takes the branch that
/// comes after the `?`, the comparison answers one, and a call that takes it
/// as an argument is made with the empty text. The arithmetic that holds it
/// is the exception: the `+` and the `*` answer the empty text -- and not the
/// one and the zero of the `"" + 1` and the `"" * 2` -- and the operand that
/// comes after them still runs. The tree threw the failure of the number of
/// the arguments.
#[test]
fn the_line_goes_on_after_the_call_that_a_hole_kept_from_being_made() {
    let f2 = "F(a, b) {\n  FileAppend, % \"F a=[\" a \"] b=[\" b \"];\", *\n  return \"f\"\n}\n";
    let h1 = "H(a) {\n  FileAppend, % \"H a=[\" a \"];\", *\n  return \"h\"\n}\n";
    let head = format!("{THE_G}{h1}{f2}g := Func(\"F\")\n");
    for (expression, answer) in [
        ("g.Call(1,,2)", "x=[]\nend\n"),
        ("g.Call(1,,2) . G()", "G;x=[g]\nend\n"),
        ("(g.Call(1,,2)) . G()", "G;x=[g]\nend\n"),
        ("g.Call(1,,2) . \"x\" . G()", "G;x=[xg]\nend\n"),
        ("g.Call(1,,2) && G()", "x=[0]\nend\n"),
        ("g.Call(1,,2) ? G() : 1", "x=[1]\nend\n"),
        ("g.Call(1,,2) = \"\"", "x=[1]\nend\n"),
        ("H(g.Call(1,,2))", "H a=[];x=[h]\nend\n"),
        ("g.Call(1,,2) + G()", "G;x=[]\nend\n"),
        ("g.Call(1,,2) * 2", "x=[]\nend\n"),
        ("-g.Call(1,,2)", "x=[]\nend\n"),
    ] {
        assert_eq!(
            the_answer_of_the_expression(&head, expression),
            answer,
            "{expression}"
        );
    }
}

/// The argument that comes after the list that holds nothing runs, and the
/// call that holds it is not made.
///
/// Measured on the binary of v1.1.37.02: the `K((), F())` runs `F()` and
/// does not run `K`: the answer is the empty text, and nothing that comes
/// after the call in the line runs -- the `K((), F()) . G()` runs `F()`
/// alone. The item of a list that is not there stops the line at once: the
/// `K((1,,2), F())` runs nothing, and so does the `K((1,,2), F()) . G()`.
/// The tree did not run `F()` at all: the flag of the line kept the call
/// that is an argument from being made.
#[test]
fn the_argument_that_follows_the_list_that_holds_nothing_runs_and_the_call_is_not_made() {
    for (expression, answer) in [
        ("K((), F())", "F;x=[]\nend\n"),
        ("K(F(), ())", "F;x=[]\nend\n"),
        ("K((), F()) . G()", "F;x=[]\nend\n"),
        ("K(F(), ()) . G()", "F;x=[]\nend\n"),
        ("K((1,,2), F())", "x=[]\nend\n"),
        ("K((1,,2), F()) . G()", "x=[]\nend\n"),
    ] {
        assert_eq!(
            the_answer_of_the_expression(THE_FUNCTIONS, expression),
            answer,
            "{expression}"
        );
    }
}

/// The method whose argument holds a list that holds nothing is not made,
/// and every argument of it runs.
///
/// Measured on the binary of v1.1.37.02: the `f1.Method(())` does not run
/// the method, whatever the number of the parameters of the method is, and
/// the arguments that come after the one that poisons the line still run --
/// the `f2.Method((), F())` and the `f2.Method(F(), ())` and the
/// `f2.Method((1,,2), F())` run `F()`, and the `g.Call((), F())` and the
/// `g.Call((1,,2), F())` run it too. The answer is the empty text, and
/// nothing that comes after the call in the line runs. The tree made the
/// call of the method and did not run `F()`.
#[test]
fn the_method_whose_argument_holds_the_list_is_not_made() {
    let head = format!("{THE_CALLS}{THE_CLASSES}");
    for (expression, answer) in [
        ("f0.Method(())", "x=[]\nend\n"),
        ("f1.Method(())", "x=[]\nend\n"),
        ("f2.Method(())", "x=[]\nend\n"),
        ("f1.Method((), F())", "F;x=[]\nend\n"),
        ("f2.Method((), F())", "F;x=[]\nend\n"),
        ("f2.Method(F(), ())", "F;x=[]\nend\n"),
        ("f2.Method((1,,2), F())", "F;x=[]\nend\n"),
        ("f1.Method((1,,2))", "x=[]\nend\n"),
        ("f0.Method((), F(), G())", "F;G;x=[]\nend\n"),
        ("f2.Method((), F()) . G()", "F;x=[]\nend\n"),
        ("f1.Method(()) . G()", "x=[]\nend\n"),
    ] {
        assert_eq!(
            the_answer_of_the_expression(&head, expression),
            answer,
            "{expression}"
        );
    }

    let f2 = "F(a, b) {\n  FileAppend, % \"F a=[\" a \"] b=[\" b \"];\", *\n  return \"f\"\n}\n";
    let head = format!("{THE_G}{f2}g := Func(\"F\")\n");
    for (expression, answer) in [
        ("g.Call(())", "x=[]\nend\n"),
        ("g.Call((1,,2))", "x=[]\nend\n"),
        ("g.Call((), G())", "G;x=[]\nend\n"),
        ("g.Call((1,,2), G())", "G;x=[]\nend\n"),
        ("g.Call(G(), ())", "G;x=[]\nend\n"),
        ("g.Call((), G()) . G()", "G;x=[]\nend\n"),
        ("g.Call(()) . G()", "x=[]\nend\n"),
    ] {
        assert_eq!(
            the_answer_of_the_expression(&head, expression),
            answer,
            "{expression}"
        );
    }
}

/// The built-in that the `Call` of a value reaches checks no number of
/// arguments, and the hole of an argument of it is the empty text.
///
/// Measured on the binary of v1.1.37.02: the `Func("StrLen").Call(1, 2)` and
/// the `Func("StrLen").Call(1, 2, 3)` answer the length of the first argument,
/// the `Func("StrLen").Call(1,,2)` answers one and the
/// `Func("StrLen").Call(,,2)` answers zero -- the hole is the empty text, and
/// not a parameter that has no value. The call is made only when every
/// parameter that has no default has an argument: the `Func("StrLen").Call()`
/// and the `Func("SubStr").Call("abcdef")` are not made and answer the empty
/// text, and the `Func("SubStr").Call("abcdef", 2)` answers "bcdef" -- the
/// parameter that has a default is left out. The tree refused the calls with
/// "Too many parameters passed to function." and "Too few parameters passed
/// to function.".
#[test]
fn the_builtin_that_a_call_reaches_checks_no_number_of_arguments() {
    for (expression, answer) in [
        ("Func(\"StrLen\").Call(1, 2)", "x=[1]\nend\n"),
        ("Func(\"StrLen\").Call(1, 2, 3)", "x=[1]\nend\n"),
        ("Func(\"StrLen\").Call(1, 2, 3, 4)", "x=[1]\nend\n"),
        ("Func(\"StrLen\").Call(1,,2)", "x=[1]\nend\n"),
        ("Func(\"StrLen\").Call(,,2)", "x=[0]\nend\n"),
        ("Func(\"StrLen\").Call(\"\")", "x=[0]\nend\n"),
        ("Func(\"StrLen\").Call()", "x=[]\nend\n"),
        ("Func(\"SubStr\").Call(\"abcdef\", 2)", "x=[bcdef]\nend\n"),
        ("Func(\"SubStr\").Call(\"abcdef\", 2, 3)", "x=[bcd]\nend\n"),
        ("Func(\"SubStr\").Call(\"abcdef\")", "x=[]\nend\n"),
    ] {
        assert_eq!(
            the_answer_of_the_expression("", expression),
            answer,
            "{expression}"
        );
    }
}

/// The list of the arguments of a call that goes through a value that ends
/// with a hole is refused when the script loads.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(1,)`, the `g.Call(,,)`,
/// the `g.Call(,)` and the `g.Call(1,,)` are refused with "Blank parameter"
/// and the name of the call as it was written. The call of a function that
/// the script writes is checked the same way: the `F(1,,2)` of a function
/// that takes no parameter and of a function that takes one is refused with
/// "Too many parameters passed to function.", and the one of a function that
/// takes two or more is refused with "Blank parameter".
#[test]
fn the_list_of_the_arguments_that_ends_with_a_hole_is_refused_at_the_load() {
    for (expression, specifically) in [
        ("g.Call(1,)", ".Call(1,)"),
        ("g.Call(,,)", ".Call(,,)"),
        ("g.Call(,)", ".Call(,)"),
        ("g.Call(1,,)", ".Call(1,,)"),
    ] {
        let script =
            format!("F(a) {{\n  return \"f\"\n}}\ng := Func(\"F\")\nx := {expression}\n");
        assert_eq!(
            the_refusal(&script),
            format!("Blank parameter\n     Specifically: {specifically}"),
            "{expression}"
        );
    }

    let f0 = "F() {\n  return \"f\"\n}\n";
    let f1 = "F(a) {\n  return \"f\"\n}\n";
    let f2 = "F(a, b) {\n  return \"f\"\n}\n";
    for (declaration, message) in [
        (f0, "Too many parameters passed to function."),
        (f1, "Too many parameters passed to function."),
        (f2, "Blank parameter"),
    ] {
        let script = format!("{declaration}x := F(1,,2)\n");
        assert_eq!(
            the_refusal(&script),
            format!("{message}\n     Specifically: F(1,,2)"),
            "{declaration}"
        );
    }

    // The call that the script writes is checked at the load before it runs:
    // the `K(())` of a function that takes two parameters is refused with
    // "Too few parameters passed to function.", whatever the argument holds.
    let script = format!("{THE_FUNCTIONS}x := K(())\n");
    assert_eq!(
        the_refusal(&script),
        "Too few parameters passed to function.\n     Specifically: K(())"
    );
}
