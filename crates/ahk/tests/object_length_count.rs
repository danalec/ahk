//! The `Length` and the `Count` of the object that `Object()` makes.
//!
//! Measured on the official binaries, each of them run on a desktop of its
//! own: the v1.1.37.02 (`ahk-v1-headless/bin/AutoHotkeyU64.exe`) answers the
//! empty text to the `o.Length` and to the `o.Count` of an `Object()`, and zero
//! to the `o.Length()` and to the `o.Count()`; the v2.0.33
//! (`ahk-v2-headless/bin/AutoHotkey64.exe`, `A_AhkVersion` = `2.0.33`) and the
//! v2.1-alpha.39 (`ahk-v2.1-headless/bin/AutoHotkey64.exe`, `A_AhkVersion` =
//! `2.1-alpha.39`) refuse the `o.Length` and the `o.Count` with `This value of
//! type "Object" has no property named "Length".` and with the same words for
//! the "Count".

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

/// The object of the v1 has no `Length` and no `Count` of its own, and the
/// methods count the items of it.
///
/// Measured on the binary of v1.1.37.02: the `o.Length` and the `o.Count` of
/// an `Object()` are the empty text, and the `o.Length()` and the `o.Count()`
/// are zero.
#[test]
fn the_object_of_the_v1_counts_its_items_with_the_methods() {
    let source = concat!(
        "o := Object()\n",
        "FileAppend, % \"Length=[\" o.Length \"]\", *\n",
        "FileAppend, % \"Count=[\" o.Count \"]\", *\n",
        "FileAppend, % \"Length()=[\" o.Length() \"]\", *\n",
        "FileAppend, % \"Count()=[\" o.Count() \"]\", *\n",
    );
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Length=[]".to_string(),
            "Count=[]".to_string(),
            "Length()=[0]".to_string(),
            "Count()=[0]".to_string(),
        ]
    );
}

/// The object of the v2 has no `Length` and no `Count`.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the `o.Length` of
/// an `Object()` is refused with `This value of type "Object" has no property
/// named "Length".`, and the `o.Count` with the same words for the "Count".
#[test]
fn the_object_of_the_v2_has_no_length_and_no_count() {
    let source = concat!(
        "o := Object()\n",
        "try {\n",
        "    FileAppend(\"Length=[\" o.Length \"]\", \"*\")\n",
        "} catch Any as e {\n",
        "    FileAppend(\"Length error=[\" e.Message \"]\", \"*\")\n",
        "}\n",
        "try {\n",
        "    FileAppend(\"Count=[\" o.Count \"]\", \"*\")\n",
        "} catch Any as e {\n",
        "    FileAppend(\"Count error=[\" e.Message \"]\", \"*\")\n",
        "}\n",
    );
    for dialect in [dialect::v2(), dialect::v2_1()] {
        let report = run(source, dialect);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output,
            vec![
                "Length error=[This value of type \"Object\" has no property named \"Length\".]"
                    .to_string(),
                "Count error=[This value of type \"Object\" has no property named \"Count\".]"
                    .to_string(),
            ]
        );
    }
}
