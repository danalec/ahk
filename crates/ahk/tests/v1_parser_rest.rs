//! The rest of the divergences of the parser of the v1, and the one of the
//! name of a directive that is not one in the v2.
//!
//! Every case here was measured on the official binaries through the headless
//! builds (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, `ahk-v2-headless/bin/
//! AutoHotkey64.exe` and `ahk-v2.1-headless/bin/AutoHotkey64.exe`, run as
//! `/ErrorStdOut --headless`): the text of the refusal, the line it names and
//! the value the script leaves. The binaries are the authority, and the tree is
//! the one that has to answer the same.
//!
//! The five rules that these cases carry:
//!
//! 1. The v1 does not refuse the increment of a value that cannot be written:
//!    the `x := "a"++` is a script that runs, and the value of the expression is
//!    the empty text.
//! 2. The bracket that closes an index ends the value that is being read, the
//!    way the bracket of a list does: the `x := a["a"+]` is a script that runs,
//!    and the value of it is the empty text.
//! 3. The dot that joins two values and that has no operand after it is refused
//!    at the load with "Ambiguous or invalid use of "."." and the text that
//!    comes from the dot.
//! 4. The `#Warn` of the v1 numbers its first parameter from one, and the text
//!    that the refusal of the first parameter names is the line of the
//!    directive up to the end of that parameter.
//! 5. The v2 and the v2.1 name a directive that is not one with the whole
//!    logical line: the section that follows it is a part of the text, and the
//!    lines that continue it are joined with a space.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests that run a script: the settings of the script live
/// in a static, and the runtime writes the defaults of its dialect when it is
/// made. Two cases that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that does nothing.
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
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
        Err("this fake cannot launch a program".into())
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

/// Run a script of the v1 and answer with the report.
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
fn the_refusal_of_the_load(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.message
}

/// The refusal of the load of a script of the v2.
fn the_refusal_of_the_load_of_the_v2(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v2()).expect_err("the script of the v2 is refused");
    error.message
}

/// The refusal of the load of a script of the v2.1.
fn the_refusal_of_the_load_of_the_v2_1(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v2_1()).expect_err("the script of the v2.1 is refused");
    error.message
}

/// The v1 does not refuse the increment of a value that cannot be written.
///
/// Measured on the binary of v1.1.37.02: the operand that is not a variable is
/// not written, and the value of the expression is the empty text -- the
/// `x := "a"++`, the `x := "a"--`, the `x := ("a")++`, the `x := f()++`, the
/// `x := a["a"++]` and the `x := 1 + "a"++` are scripts that run and answer the
/// empty text, and so are the increments that come before the value: the
/// `x := ++"a"` and the `x := ++f()` (`source/script_expression.cpp`, the four
/// increments: "the target isn't a var. Fall through to below to yield blank
/// result"). The tree refused the ones whose operand is not a literal with
/// "Invalid assignment." and the operator.
#[test]
fn the_increment_of_a_value_that_cannot_be_written_is_not_refused() {
    for (script, output) in [
        ("x := \"a\"++", "[]"),
        ("x := \"a\"--", "[]"),
        ("x := \"a\"+++", "[]"),
        ("x := (\"a\")++", "[]"),
        ("f() {\nreturn 1\n}\nx := f()++", "[]"),
        ("x := a[\"a\"++]", "[]"),
        ("x := 1 + \"a\"++", "[]"),
        ("x := \"a\"++ ; c", "[]"),
        ("x = % \"a\"++", "[]"),
        ("x := ++\"a\"", "[]"),
        ("x := ++(\"a\")", "[]"),
        ("f() {\nreturn 1\n}\nx := ++f()", "[]"),
    ] {
        let report = run(&format!("{script}\nFileAppend, [%x%], *"));
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// The increment of a value that can be written still writes it.
///
/// Measured on the binary of v1.1.37.02: the `y := 1` and the `x := y++` leave
/// `x` at the 1 and `y` at the 2, and the `x := ++y` leaves both at the 2.
#[test]
fn the_increment_of_a_value_that_can_be_written_still_writes_it() {
    for (script, output) in [
        ("y := 1\nx := y++\nFileAppend, [%x%][%y%], *", "[1][2]"),
        ("y := 1\nx := ++y\nFileAppend, [%x%][%y%], *", "[2][2]"),
        ("y := 1\nx := y--\nFileAppend, [%x%][%y%], *", "[1][0]"),
        ("y := 1\nx := y++ + 1\nFileAppend, [%x%][%y%], *", "[2][2]"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// The bracket that closes an index ends the value that is being read.
///
/// Measured on the binary of v1.1.37.02: the `x := a["a"+]` is a script that
/// runs, and the value of it is the empty text -- whatever the item holds, and
/// whatever the key would answer: the `a[""] := 7` and the `x := a["a"+]` leave
/// `x` at the empty text, and the `a := [1, 2]` with the `x := a[1+]` leaves `x`
/// at the empty text as well. The tree refused the script with
/// `Unexpected "]"`.
#[test]
fn the_index_whose_key_holds_the_operand_that_is_not_there_loads() {
    for (script, output) in [
        ("x := a[\"a\"+]", "[]"),
        ("x := (a[\"a\"+])", "[]"),
        ("a := [1, 2]\nx := a[1+]", "[]"),
        ("a := [1, 2]\nx := a[ 1+ ]", "[]"),
        ("a := [1, 2]\nx := a[1+ ] ; c", "[]"),
        ("a := [1, 2]\nx := a[1+, 2]", "[]"),
        ("a := [1, 2]\nx := a[b[1+]]", "[]"),
        ("a := {}\na[\"\"] := 7\nx := a[\"a\"+]", "[]"),
        ("x := a[\"a\"+] + 1", "[]"),
    ] {
        let report = run(&format!("{script}\nFileAppend, [%x%], *"));
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// The index whose key is complete is not touched.
///
/// Measured on the binary of v1.1.37.02: the `a := [1, 2]` and the
/// `x := a[1+1]` leave `x` at the 2, and the `x := a[1+2]` at the empty text.
#[test]
fn the_index_whose_key_is_complete_is_not_touched() {
    for (script, output) in [
        ("a := [1, 2]\nx := a[1+1]", "[2]"),
        ("a := [1, 2]\nx := a[1+2]", "[]"),
        ("a := [1, 2]\nx := a[1]", "[1]"),
    ] {
        let report = run(&format!("{script}\nFileAppend, [%x%], *"));
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// The dot that joins two values and that has no operand after it is refused.
///
/// Measured on the binary of v1.1.37.02: the `x := "a" .` and the
/// `x = % "a" .` are refused with "Ambiguous or invalid use of "."." and the
/// dot, and so are the `x := 1 .`, the `x := a .`, the `x .= "a" .`, the
/// `x := "a" . ` with a space at the end of the line and the
/// `x := "a" . ; c` with a comment. The tree loaded them, and left `x` at the
/// empty text.
#[test]
fn the_dot_that_joins_and_has_no_operand_is_refused() {
    for (script, message) in [
        (
            "x := \"a\" .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x = % \"a\" .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := 1 .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := a .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x .= \"a\" .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := \"a\" . ",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := \"a\" . ; c",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := a . b .",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "f() {\nx := \"a\" .\nreturn x\n}\ny := f()",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
        (
            "x := \"a\" .\ny := 1",
            "Ambiguous or invalid use of \".\"\n     Specifically: .",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
    }
}

/// The dot that joins two values and that has an operand after it still loads.
///
/// Measured on the binary of v1.1.37.02: the `x := "a" . 1` is the "a1", the
/// `x := "a" . + 1` is the "a1" and the `x := "a" .` that the `+ 1` of the next
/// line continues is the "a1" as well -- the line that ends with the dot goes
/// on at the line that begins with an operator. The complaint of a line that
/// holds no action comes before the complaint of the dot: the `x := "a" .` that
/// the `1` of the next line follows is refused with the line of the `1`.
#[test]
fn the_dot_that_joins_and_has_an_operand_still_loads() {
    for script in [
        "x := \"a\" . 1\nFileAppend, [%x%], *",
        "x := \"a\" . + 1\nFileAppend, [%x%], *",
        "x := \"a\" . b\nFileAppend, [%x%], *",
        "x := \"a\" .\n+ 1\nFileAppend, [%x%], *",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script}"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("x := \"a\" .\n1"),
        "This line does not contain a recognized action.\n     Specifically: 1"
    );
}

/// The `#Warn` of the v1 numbers its first parameter from one.
///
/// Measured on the binary of v1.1.37.02: the parameter of the `#Warn` is the
/// text that follows the name without the delimiter that comes first and
/// without the whitespace around it, and the text that the refusal of the first
/// parameter names is the line of the directive up to the end of that
/// parameter: the `#Warn, Bogus` is refused with "Parameter #1 invalid." and
/// the "#Warn, Bogus", and the `#Warn, Bogus, x` with the "#Warn, Bogus" as
/// well. The tree answered "Parameter #2 invalid." and named the parameter
/// alone.
#[test]
fn the_first_parameter_of_the_warn_is_the_one_that_is_named() {
    for (script, message) in [
        (
            "#Warn, Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn, Bogus",
        ),
        (
            "#Warn, Bogus, x",
            "Parameter #1 invalid.\n     Specifically: #Warn, Bogus",
        ),
        (
            "#Warn, Bogus, Off",
            "Parameter #1 invalid.\n     Specifically: #Warn, Bogus",
        ),
        (
            "#Warn, Bogus ; c",
            "Parameter #1 invalid.\n     Specifically: #Warn, Bogus",
        ),
        (
            "#Warn  ,  Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn  ,  Bogus",
        ),
        (
            "#Warn , Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn , Bogus",
        ),
        (
            "#warn, bogus",
            "Parameter #1 invalid.\n     Specifically: #warn, bogus",
        ),
        (
            "#Warn, 1",
            "Parameter #1 invalid.\n     Specifically: #Warn, 1",
        ),
        (
            "#Warn, 1, 2",
            "Parameter #1 invalid.\n     Specifically: #Warn, 1",
        ),
        (
            "#Warn, Off, Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn, Off",
        ),
        (
            "#Warn Off, Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn Off",
        ),
        (
            "#Warn Bogus",
            "Parameter #1 invalid.\n     Specifically: #Warn Bogus",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
    }
}

/// The second parameter of the `#Warn` of the v1 is the text that follows the
/// first delimiter.
///
/// Measured on the binary of v1.1.37.02: the text that the refusal of the mode
/// names is everything that comes after the first delimiter, without the
/// whitespace at the start of it and without a cut at the delimiter that comes
/// next: the `#Warn, All, Bogus` is refused with "Parameter #2 invalid." and
/// the "Bogus", the `#Warn, , Bogus` with the "Bogus" and the
/// `#Warn All, Bogus, x` with the "Bogus, x".
#[test]
fn the_second_parameter_of_the_warn_is_the_text_after_the_first_delimiter() {
    for (script, message) in [
        (
            "#Warn, All, Bogus",
            "Parameter #2 invalid.\n     Specifically: Bogus",
        ),
        (
            "#Warn, , Bogus",
            "Parameter #2 invalid.\n     Specifically: Bogus",
        ),
        (
            "#Warn All, Bogus",
            "Parameter #2 invalid.\n     Specifically: Bogus",
        ),
        (
            "#Warn, UseUnsetGlobal, Bogus",
            "Parameter #2 invalid.\n     Specifically: Bogus",
        ),
        (
            "#Warn All, Bogus, x",
            "Parameter #2 invalid.\n     Specifically: Bogus, x",
        ),
        (
            "#Warn All, Off, Bogus",
            "Parameter #2 invalid.\n     Specifically: Off, Bogus",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
    }
}

/// A parameter of the `#Warn` of the v1 that is empty is not a refusal.
///
/// Measured on the binary of v1.1.37.02: the `#Warn, All` loads, and so do the
/// `#Warn, All, Off`, the `#Warn,` and the `#Warn` alone -- the parameter that
/// is empty takes the default. The tree refused the `#Warn, All` and the
/// `#Warn, All, Off`.
#[test]
fn a_parameter_of_the_warn_that_is_empty_is_not_a_refusal() {
    for script in [
        "#Warn",
        "#Warn,",
        "#Warn ,",
        "#Warn, All",
        "#Warn, All, Off",
        "#Warn All, Off",
        "#Warn All",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script}"
        );
    }
}

/// The v2 and the v2.1 name a directive that is not one with the whole logical
/// line.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the section that
/// follows the directive is a part of the text that is named, and the lines
/// that continue it are joined with a space: the `#NoSuchDirective` with the
/// section of a `body` is refused with the "#NoSuchDirective body", the
/// `#NoSuchDirective, x` with the "#NoSuchDirective, x body", and the
/// `#NoSuchDirective` with the section of a `body` and the `, x` of the next
/// line with the "#NoSuchDirective body , x". The tree named the directive
/// alone.
#[test]
fn the_directive_that_is_not_one_is_named_with_the_section() {
    for (script, message) in [
        (
            "#NoSuchDirective\n(\nbody\n)",
            "#NoSuchDirective body",
        ),
        (
            "#NoEnv\n(\nbody\n)",
            "#NoEnv body",
        ),
        (
            "#NoSuchDirective, x\n(\nbody\n)",
            "#NoSuchDirective, x body",
        ),
        (
            "#NoSuchDirective\n(\n  body\n)",
            "#NoSuchDirective body",
        ),
        (
            "#NoSuchDirective\n  (\nbody\n)",
            "#NoSuchDirective body",
        ),
        (
            "#NoSuchDirective\n(\nbody ; c\n)",
            "#NoSuchDirective body ; c",
        ),
        (
            "#NoSuchDirective\n(\nbody\n)\n, x",
            "#NoSuchDirective body , x",
        ),
        (
            "#NoSuchDirective\n(\nbody\n)\n+ y",
            "#NoSuchDirective body + y",
        ),
        (
            "#NoSuchDirective\n, x",
            "#NoSuchDirective , x",
        ),
        (
            "#NoSuchDirective\n(\nbody\n)\n(\nbody2\n)",
            "#NoSuchDirective body body2",
        ),
        (
            "#NoSuchDirective\n(\nbody\n)\n(\n)",
            "#NoSuchDirective body",
        ),
        (
            "#NoSuchDirective\n(\nbody\n) ; c",
            "#NoSuchDirective body",
        ),
        ("#NoSuchDirective", "#NoSuchDirective"),
        ("#NoSuchDirective\n(\n)", "#NoSuchDirective"),
        ("#NoSuchDirective body", "#NoSuchDirective body"),
    ] {
        let whole = format!("This line does not contain a recognized action.\n     Specifically: {message}");
        assert_eq!(the_refusal_of_the_load_of_the_v2(script), whole, "{script}");
        assert_eq!(
            the_refusal_of_the_load_of_the_v2_1(script),
            whole,
            "{script}"
        );
    }
}

/// The line that the refusal of a directive that is not one names is the line
/// of the directive.
#[test]
fn the_line_of_the_refusal_of_a_directive_that_is_not_one_is_the_line_of_the_directive() {
    for script in [
        "#NoSuchDirective\n(\nbody\n)",
        "zzz\n#NoSuchDirective\n(\nbody\n)",
        "#NoSuchDirective\n(\nbody\n)\nzzz",
    ] {
        let error = ahk::parse_with(script, dialect::v2())
            .expect_err("the script of the v2 is refused");
        assert_eq!(error.line, if script.starts_with("zzz") { 2 } else { 1 }, "{script}");
    }
}
