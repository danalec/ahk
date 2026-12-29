//! The `Get` of the array of the v1.
//!
//! Measured on the binaries of v1.1.37.02 and of the v1-H, run headless: the
//! array of the v1 has no `Get` at all, and the call of a method that is not
//! there answers the empty text -- the `a.Get(1)` and the `a.Get(2)` of
//! `[1, 2]`, the `a.Get(1)` of `StrSplit("x,y")` and the `a.Get("x")` of
//! `[1, 2]` are the empty text in both. The v2.0.33, the v2.1, the v2-H and
//! KeySharp answer the item.
//!
//! The answer is read through the branch of an `if`, because the `FileAppend`
//! of the v1 writes the text of its parameter as it was written -- measured
//! on the binary of v1.1.37.02, the `FileAppend, "[" r "]", *` writes
//! `"[" r "]"`, and the mark of the branch is what tells the value.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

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

/// The source that tells whether the `Get` of an array answered the empty
/// text: the branch of an `if` writes one of two marks.
fn the_source_of_a_get(the_array: &str, the_argument: &str) -> String {
    format!(
        "a := {the_array}\nif (a.Get({the_argument}) = \"\")\n    FileAppend, [empty], *\nelse\n    FileAppend, [a-value], *\n"
    )
}

/// The array of the v1 has no `Get`: the call of a method that is not there
/// answers the empty text, whatever the argument is.
#[test]
fn the_array_of_the_v1_has_no_get() {
    for dialect in [dialect::v1(), dialect::h1()] {
        for (the_array, the_argument) in [
            ("[1, 2]", "1"),
            ("[1, 2]", "2"),
            ("[1, 2]", "3"),
            ("[1, 2]", "\"x\""),
            ("StrSplit(\"x,y\")", "1"),
            ("StrSplit(\"x,y\")", "2"),
            ("[]", "1"),
        ] {
            let source = the_source_of_a_get(the_array, the_argument);
            let report = run(&source, dialect);
            assert!(report.ok, "{:?}", report.error);
            assert_eq!(
                report.output,
                vec!["[empty]".to_string()],
                "the array is {the_array} and the argument is {the_argument}"
            );
        }
    }
}

/// The `Length` and the `Count` of the array of the v1 are the ones of the
/// array: the array has no `Get`, and its length is not touched.
#[test]
fn the_length_of_the_array_of_the_v1_is_its_length() {
    let source = "a := [1, 2, 3]\nif (a.Length() = 3)\n    FileAppend, [length], *\nelse\n    FileAppend, [other], *\n";
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[length]".to_string()]);

    let source = "a := [1, 2, 3]\nif (a.Count() = 3)\n    FileAppend, [count], *\nelse\n    FileAppend, [other], *\n";
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[count]".to_string()]);
}

/// The v2 has the `Get`, and the item is the answer.
#[test]
fn the_array_of_the_v2_has_the_get() {
    let report = run("a := Array(1, 2)\nr := a.Get(1)\nFileAppend(\"[\" r \"]\", \"*\")\n", dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    let report = run("a := Array(1, 2)\nr := a.Get(2)\nFileAppend(\"[\" r \"]\", \"*\")\n", dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}
