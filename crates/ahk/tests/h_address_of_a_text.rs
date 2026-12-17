//! The address of a quoted text: the `StrGet(&"Text")` of the v1-H.
//!
//! The page of the features of the v1-H says that "the address operator can
//! be applied to a quoted string", and gives `StrGet(&"Text")`. The source
//! of the fork (`script_expression.cpp`, `case SYM_ADDRESS`) takes the
//! pointer of the buffer of a string token that is not empty; an empty one
//! or an operand that is not a string answers the blank. The two v2 gates
//! refuse it at load time; the plain v1 loads it and answers the blank at
//! run time, measured on the binary of v1.1.37.02.
//!
//! A first attempt was reverted because `StrGet(&"AB" + 2)` ran past the
//! end of the block of the text: the runtime knew only the start of that
//! block. The interior address now answers the bytes from its place in the
//! block, the way one inside the memory of a variable does.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Fake {}
impl Native for Fake {}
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

fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake;
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

/// The v1 writes the answer of an expression with a command.
fn script(expressions: &[&str]) -> String {
    let mut source = String::new();
    for expression in expressions {
        source.push_str(&format!("x := {expression}\nFileAppend, %x%, *\n"));
    }
    source
}

#[test]
fn the_h1_takes_the_address_of_a_quoted_text() {
    let expressions = [
        "StrGet(&\"Text\")",
        "NumGet(&\"AB\", \"UChar\")",
        "StrGet(&\"AB\" + 2)",
        "(&\"AB\" = &\"AB\")",
    ];
    let report = run(&script(&expressions), ahk::dialect::h1()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Text");
    assert_eq!(line(&report, 1), "65");
    // An interior address of the block answers the bytes from that place:
    // the `StrGet` of the v1 reads raw memory, and the tree bounds the read
    // by the block it keeps.
    assert_eq!(line(&report, 2), "B");
    assert_eq!(line(&report, 3), "1");
}

#[test]
fn an_empty_text_or_a_number_answers_the_blank_under_the_h1() {
    let expressions = ["&\"\"", "&123"];
    let report = run(&script(&expressions), ahk::dialect::h1()).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "");
    assert_eq!(line(&report, 1), "");
}

#[test]
fn the_other_gates_refuse_the_address_of_a_text() {
    // The v2 and the h2 refuse a literal as the operand of `&` at load time.
    for dialect in [ahk::dialect::v2(), ahk::dialect::h2()] {
        assert!(run("x := StrGet(&\"Text\")\n", dialect).is_none());
    }
    // The plain v1 loads it and answers the empty text at run time:
    // measured on the binary of v1.1.37.02, `StrGet(&"Text")` is empty.
    let report = run(&script(&["StrGet(&\"Text\")"]), ahk::dialect::v1())
        .expect("the plain v1 loads the script");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "");
}
