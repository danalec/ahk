//! The tail of the v2 and of the v1 that this round carries.
//!
//! Every expectation of this file was measured on the official binaries --
//! the v2.0.33, the v2.1-alpha.39, the v1.1.37.02 and the v1-H -- run
//! headless (`--headless /ErrorStdOut`, and `/ErrorStdOut --headless` for the
//! two of the v1) on scripts whose targets cannot exist on any machine, so
//! that the measurement itself launched nothing. No hotkey is registered by
//! any script of this file, and no script of this file touches a machine: the
//! refusals are the refusals of the load, and the load is the parse.
//!
//! # The mark `?` that no expression follows
//!
//! The mark is the `?` that no expression follows, and it is not taken by
//! every expression. The operand it binds to is the last operand of the
//! expression that is written before it -- the mark of `y + z?` is the mark
//! of `z` -- and a parenthesis around that operand makes it a value: `(y)?`
//! is refused and `(y?)` is not.
//!
//! * The v2.0.33 takes the mark of the name of a variable alone, and only
//!   where a bracket, a comma or a colon follows it: everything else is
//!   refused with "Syntax error." and the text from the `?` when such a
//!   bracket follows, and with "Missing operand." and the text from the `?`
//!   when the line ends.
//! * The v2.1-alpha.39 takes the mark of every expression that may have no
//!   value, wherever the mark is written, and refuses the rest with
//!   `Unexpected "?"`.
//! * A brace that follows the mark is not a bracket that the mark takes: the
//!   reference goes on looking for the operand and refuses the brace with
//!   `Unexpected "}"` and the statement that holds the mark.
//! * The v2.1-alpha.39 refuses the mark that follows a reference with
//!   `"&" requires a variable.` and no text, wherever the mark is written.
//!   The v2.0.33 takes the mark of `&y` the way it takes the mark of `y`, and
//!   refuses the mark of `&o.p` with "Syntax error." -- the mark is refused
//!   before the reference is.
//!
//! # The `Has` of the array of the v1
//!
//! Measured on the binaries of v1.1.37.02 and of the v1-H: the array of the
//! v1 has no `Has` at all, and the call of a method that is not there answers
//! the empty text. The v2.0.33, the v2.1, the v2-H and KeySharp answer 1 or 0.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use ahk::SyntaxError;
use std::time::Duration;

/// The lines that every source of this file begins with: the two functions
/// that the cases call, so that a call in a statement is the call of
/// something.
const THE_BASE: &str = "f() {\n}\ng(z) {\n}\n";

/// The line of a statement that is measured inside a function.
const THE_LINE_OF_A_STATEMENT: u32 = 6;

/// The line of a statement that ends the file.
const THE_LINE_OF_A_TAIL: u32 = 5;

/// The source of a statement that is measured inside a function that is never
/// called.
///
/// The refusal of such a source is the refusal of the parse, and nothing of
/// the statement runs in the binary that is measured: the function is only
/// defined. The statement is on the line 6.
fn the_source_of_a_statement(statement: &str) -> String {
    format!("{THE_BASE}q() {{\n{statement}\n}}\n")
}

/// The source of a statement that ends a line.
///
/// The statement is the last line of the file, so that no line continues it:
/// measured on both binaries, a `?` at the end of a line makes the reference
/// read the line that comes after it, and the refusal of such a source is the
/// refusal of the statement and not of the brace that closes the function.
/// The statement is on the line 5.
fn the_source_of_a_tail(statement: &str) -> String {
    format!("{THE_BASE}{statement}\n")
}

/// The source of a statement whose brace closes on the line of the statement.
///
/// The statement is on the line 6, and the brace that closes the function is
/// the last token of it.
fn the_source_of_a_brace(statement: &str) -> String {
    format!("{THE_BASE}h() {{\n{statement}\n")
}

/// The refusal of the load of a script that has to be refused.
fn the_refusal(source: &str, dialect: &'static dyn Dialect) -> SyntaxError {
    match ahk::parse_with(source, dialect) {
        Ok(_) => panic!("the script loads and a refusal was expected:\n{source}"),
        Err(error) => error,
    }
}

/// The message of a refusal: the reason, and the text that is named.
fn the_message(reason: &str, text: &str) -> String {
    format!("{reason}\n     Specifically: {text}")
}

/// Whether the script loads.
fn it_loads(source: &str, dialect: &'static dyn Dialect) -> bool {
    ahk::parse_with(source, dialect).is_ok()
}

/// The refusal of the mark of a statement that is inside a function.
fn the_refusal_of_the_mark_of_a_statement(
    statement: &str,
    dialect: &'static dyn Dialect,
    reason: &str,
    text: &str,
) {
    let source = the_source_of_a_statement(statement);
    let error = the_refusal(&source, dialect);
    assert_eq!(
        error.message,
        the_message(reason, text),
        "the statement is {statement}"
    );
    assert_eq!(
        error.line, THE_LINE_OF_A_STATEMENT,
        "the statement is {statement}"
    );
}

/// The refusal of the mark of a statement that ends the file.
fn the_refusal_of_the_mark_of_a_tail(
    statement: &str,
    dialect: &'static dyn Dialect,
    reason: &str,
    text: &str,
) {
    let source = the_source_of_a_tail(statement);
    let error = the_refusal(&source, dialect);
    assert_eq!(
        error.message,
        the_message(reason, text),
        "the statement is {statement}"
    );
    assert_eq!(error.line, THE_LINE_OF_A_TAIL, "the statement is {statement}");
}

/// A desktop that does nothing: no case of this file asks it for anything.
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
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Native for Fake {}
impl Com for Fake {}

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

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

/// A script of a dialect, and the report of it.
fn run(source: &str, dialect: &'static dyn Dialect) -> Report {
    let mut desktop = Fake;
    let statements = ahk::parse_with(source, dialect).expect("the script parses");
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

// ---------------------------------------------------------------------------
// The v2.0.33: the mark of the name of a variable, where a bracket follows.
// ---------------------------------------------------------------------------

/// The v2.0.33 takes the mark of the name of a variable, and only where a
/// bracket or a comma follows it.
#[test]
fn the_v2_takes_the_mark_of_a_variable_where_a_bracket_follows() {
    for statement in [
        "IsSet(y?)",
        "IsSet(this?)",
        "IsSet(A_ScriptDir?)",
        "IsSet(%y%?)",
        "IsSet(%A_ScriptDir%?)",
        "a[y?]",
        "a[this?]",
        "a[%y%?]",
        "x := (y?)",
        "x := [y?, 1]",
        "x := [this?, 1]",
        "a[&y?]",
        "x := [&y?, 1]",
    ] {
        let source = the_source_of_a_statement(statement);
        assert!(
            it_loads(&source, dialect::v2()),
            "the statement is {statement}"
        );
    }
}

/// The v2.0.33 refuses the mark of everything that is not the name of a
/// variable, where a bracket or a comma follows it.
#[test]
fn the_v2_refuses_the_mark_of_what_is_not_a_variable_where_a_bracket_follows() {
    for (statement, text) in [
        ("IsSet(unset?)", "?)"),
        ("IsSet(UNSET?)", "?)"),
        ("IsSet(o.p?)", "?)"),
        ("IsSet(a[1]?)", "?)"),
        ("IsSet(y.z?)", "?)"),
        ("IsSet(f()?)", "?)"),
        ("IsSet(g(z)?)", "?)"),
        ("IsSet(new Map()?)", "?)"),
        ("IsSet(1?)", "?)"),
        ("IsSet(1+1?)", "?)"),
        ("IsSet(\"y\"?)", "?)"),
        ("IsSet(true?)", "?)"),
        ("IsSet(y++?)", "?)"),
        ("IsSet(y--?)", "?)"),
        ("IsSet({}?)", "?)"),
        ("IsSet([]?)", "?)"),
        ("IsSet((y)?)", "?)"),
        ("IsSet(((y))?)", "?)"),
        ("IsSet((h.Prop)?)", "?)"),
        ("IsSet((a[1])?)", "?)"),
        ("IsSet((f())?)", "?)"),
        ("IsSet((new Map())?)", "?)"),
        ("IsSet((y + z)?)", "?)"),
        ("IsSet(y + (z)?)", "?)"),
        ("IsSet(not(y)?)", "?)"),
        ("IsSet(y (z)?)", "?)"),
        ("IsSet((unset)?)", "?)"),
        ("IsSet((g(z))?)", "?)"),
        ("IsSet((y)(z)?)", "?)"),
        ("IsSet(o.p := 1?)", "?)"),
        ("a[1?]", "?]"),
        ("a[o.p?]", "?]"),
        ("x := (1?)", "?)"),
        ("x := [1?, 1]", "?, 1]"),
        ("x := [o.p?, 1]", "?, 1]"),
        ("x := [(y)?, 1]", "?, 1]"),
    ] {
        the_refusal_of_the_mark_of_a_statement(statement, dialect::v2(), "Syntax error.", text);
    }
}

/// The v2.0.33 refuses the mark of every expression when the line ends.
#[test]
fn the_v2_refuses_the_mark_of_everything_when_the_line_ends() {
    for operand in [
        "y",
        "this",
        "A_ScriptDir",
        "%y%",
        "unset",
        "o.p",
        "a[1]",
        "f()",
        "1",
        "1+1",
        "\"y\"",
        "true",
        "y++",
        "-y",
        "&y",
        "y + z",
        "new Map()",
        "{}",
        "[]",
        "(y)",
        "((y))",
        "(f())",
        "y + (z)",
        "not(y)",
        "y (z)",
        "(unset)",
    ] {
        let statement = format!("x := {operand}?");
        the_refusal_of_the_mark_of_a_tail(&statement, dialect::v2(), "Missing operand.", "?");
    }
}

// ---------------------------------------------------------------------------
// The v2.1-alpha.39: the mark of what may have no value.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 takes the mark of every expression that may have no
/// value, wherever the mark is written.
#[test]
fn the_v2_1_takes_the_mark_of_what_may_have_no_value() {
    for statement in [
        "IsSet(y?)",
        "IsSet(this?)",
        "IsSet(A_ScriptDir?)",
        "IsSet(%y%?)",
        "IsSet(unset?)",
        "IsSet(UNSET?)",
        "IsSet(o.p?)",
        "IsSet(a[1]?)",
        "IsSet(y.z?)",
        "IsSet(f()?)",
        "IsSet(g(z)?)",
        "IsSet([]?)",
        "IsSet((unset)?)",
        "IsSet((y)(z)?)",
        "a[y?]",
        "a[o.p?]",
        "a[f()?]",
        "x := (y?)",
        "x := (o.p?)",
        "x := [y?, 1]",
        "x := [o.p?, 1]",
    ] {
        let source = the_source_of_a_statement(statement);
        assert!(
            it_loads(&source, dialect::v2_1()),
            "the statement is {statement}"
        );
    }
}

/// The v2.1-alpha.39 refuses the mark of the value that is written and of the
/// value that a parenthesis makes, with `Unexpected "?"`.
#[test]
fn the_v2_1_refuses_the_mark_of_a_value() {
    for (statement, text) in [
        ("IsSet(1?)", "?)"),
        ("IsSet(1+1?)", "?)"),
        ("IsSet(\"y\"?)", "?)"),
        ("IsSet(true?)", "?)"),
        ("IsSet(y++?)", "?)"),
        ("IsSet(y--?)", "?)"),
        ("IsSet({}?)", "?)"),
        ("IsSet((y)?)", "?)"),
        ("IsSet(((y))?)", "?)"),
        ("IsSet((h.Prop)?)", "?)"),
        ("IsSet((a[1])?)", "?)"),
        ("IsSet((f())?)", "?)"),
        ("IsSet((new Map())?)", "?)"),
        ("IsSet((y + z)?)", "?)"),
        ("IsSet(y + (z)?)", "?)"),
        ("IsSet(not(y)?)", "?)"),
        ("IsSet(y (z)?)", "?)"),
        ("IsSet((g(z))?)", "?)"),
        ("IsSet(o.p := 1?)", "?)"),
        ("a[1?]", "?]"),
        ("a[(y)?]", "?]"),
        ("x := (1?)", "?)"),
        ("x := [1?, 1]", "?, 1]"),
        ("x := [(y)?, 1]", "?, 1]"),
    ] {
        the_refusal_of_the_mark_of_a_statement(statement, dialect::v2_1(), "Unexpected \"?\"", text);
    }
}

/// The v2.1-alpha.39 refuses the mark of a value when the line ends.
#[test]
fn the_v2_1_refuses_the_mark_of_a_value_when_the_line_ends() {
    for operand in [
        "1", "1+1", "\"y\"", "true", "y++", "y--", "{}", "(y)", "((y))", "(h.Prop)", "(a[1])",
        "(f())", "(new Map())", "(y + z)", "y + (z)", "not(y)", "y (z)", "(g(z))", "o.p := 1",
    ] {
        let statement = format!("x := {operand}?");
        the_refusal_of_the_mark_of_a_tail(&statement, dialect::v2_1(), "Unexpected \"?\"", "?");
    }
}

// ---------------------------------------------------------------------------
// The brace that follows the mark.
// ---------------------------------------------------------------------------

/// A brace that follows the mark is not a bracket that the mark takes: both
/// binaries go on looking for the operand of the `?` and refuse the brace.
#[test]
fn a_brace_that_follows_the_mark_is_not_a_bracket_that_the_mark_takes() {
    for dialect in [dialect::v2(), dialect::v2_1()] {
        for operand in ["y", "1", "(y)", "o.p", "f()"] {
            let statement = format!("x := {operand}? }}");
            let source = the_source_of_a_brace(&statement);
            let error = the_refusal(&source, dialect);
            assert_eq!(
                error.message,
                the_message("Unexpected \"}\"", &statement),
                "the operand is {operand}"
            );
            assert_eq!(
                error.line, THE_LINE_OF_A_STATEMENT,
                "the operand is {operand}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// The reference and the mark.
// ---------------------------------------------------------------------------

/// The v2.1-alpha.39 refuses the mark that follows a reference, wherever the
/// mark is written, with `"&" requires a variable.` and no text.
#[test]
fn the_v2_1_refuses_the_mark_that_follows_a_reference() {
    for statement in [
        "IsSet(&y?)",
        "f(&y?)",
        "a[&y?]",
        "x := [&y?, 1]",
        "IsSet(&%y%?)",
        "IsSet(&o.p?)",
    ] {
        let source = the_source_of_a_statement(statement);
        let error = the_refusal(&source, dialect::v2_1());
        assert_eq!(
            error.message, "\"&\" requires a variable.",
            "the statement is {statement}"
        );
        assert_eq!(
            error.line, THE_LINE_OF_A_STATEMENT,
            "the statement is {statement}"
        );
    }
    let source = the_source_of_a_tail("x := &y?");
    let error = the_refusal(&source, dialect::v2_1());
    assert_eq!(error.message, "\"&\" requires a variable.");
    assert_eq!(error.line, THE_LINE_OF_A_TAIL);
}

/// The v2.0.33 refuses the mark of the reference to a property before it
/// refuses the reference itself.
#[test]
fn the_v2_refuses_the_mark_of_a_reference_to_a_property_before_the_reference() {
    the_refusal_of_the_mark_of_a_statement("IsSet(&o.p?)", dialect::v2(), "Syntax error.", "?)");
    the_refusal_of_the_mark_of_a_statement(
        "x := [&o.p?, 1]",
        dialect::v2(),
        "Syntax error.",
        "?, 1]",
    );
    // The reference to a variable is taken like the variable, and the
    // reference to a property without a mark is the refusal of the reference.
    let source = the_source_of_a_statement("IsSet(&o.p)");
    let error = the_refusal(&source, dialect::v2());
    assert_eq!(error.message, "\"&\" requires a variable.");
    let source = the_source_of_a_statement("a[&o.p]");
    let error = the_refusal(&source, dialect::v2());
    assert_eq!(error.message, "\"&\" requires a variable.");
}

/// A parenthesis around the reference makes it a value, and the mark of a
/// value is refused the way the mark of any other value is.
#[test]
fn the_mark_of_a_reference_in_a_group_is_the_mark_of_a_value() {
    for statement in ["IsSet((&y)?)", "IsSet(&(y)?)"] {
        the_refusal_of_the_mark_of_a_statement(statement, dialect::v2(), "Syntax error.", "?)");
        the_refusal_of_the_mark_of_a_statement(statement, dialect::v2_1(), "Unexpected \"?\"", "?)");
    }
}

// ---------------------------------------------------------------------------
// The `Has` of the array of the v1.
// ---------------------------------------------------------------------------

/// The array of the v1 has no `Has`: the call of a method that is not there
/// answers the empty text.
///
/// The answer is read through the branch of an `if`, because the `FileAppend`
/// of the v1 writes the text of its parameter as it was written -- measured
/// on the binary of v1.1.37.02, the `FileAppend, "[" r "]", *` writes
/// `"[" r "]"`, and the mark of the branch is what tells the value.
#[test]
fn the_array_of_the_v1_has_no_has() {
    for dialect in [dialect::v1(), dialect::h1()] {
        for argument in ["1", "2", "3"] {
            let source = format!(
                "a := StrSplit(\"x,y\")\nif (a.Has({argument}) = \"\")\n    FileAppend, [empty], *\nelse\n    FileAppend, [a-value], *\n"
            );
            let report = run(&source, dialect);
            assert!(report.ok, "{:?}", report.error);
            assert_eq!(
                report.output,
                vec!["[empty]".to_string()],
                "the argument is {argument}"
            );
        }
    }
}

/// The v2 answers 1 or 0, and the array of the v2 has the `Has`.
#[test]
fn the_array_of_the_v2_has_the_has() {
    let report = run(
        "a := Array(1)\nr := a.Has(1)\nFileAppend(\"[\" r \"]\", \"*\")\n",
        dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    let report = run(
        "a := Array(1)\nr := a.Has(2)\nFileAppend(\"[\" r \"]\", \"*\")\n",
        dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[0]".to_string()]);
}
