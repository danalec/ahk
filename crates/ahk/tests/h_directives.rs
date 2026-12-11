//! The directives of the v2-H that the round of the contract carried, and
//! the forms the release of the v2-H loads.
//!
//! **Measured on the release of the v2-H** through
//! `scripts/h5-threads-probes/launcher.py` -- the probes are in
//! `scripts/contract-close-probes` (`h2-usestdlib-directive`,
//! `h2-usestdlib-directive-arg`, `h2-usestdlib-directive-off` and
//! `h2-usestdlib-directive-other`, every one of them with `violations=0`):
//! the release loads a script that carries `#UseStdLib` bare, with the
//! parameter of its page (`On`), with `Off` and with a value that is none of
//! them (`Maybe`), and the script goes on.
//!
//! The tree carries the load: the directive is read, and the script goes on.
//! The tree does not carry the library of the resources of the fork, which is
//! what the directive asks for, and it does not carry a critical object with
//! a sleep time; the load is what the release answers and what the row of
//! the contract says.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the directives ask it nothing.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Machine for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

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

/// Run a script of the dialect, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake;
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The output line of the report.
fn line(report: &Report, index: usize) -> String {
    report
        .output
        .join("")
        .lines()
        .nth(index)
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_release_loads_every_form_of_the_directive_of_the_std_lib() {
    // Bare, the parameter of the page, `Off`, and a value that is none of
    // them: the release loads the four of them, and the script goes on.
    for parameter in ["", " On", " Off", " Maybe"] {
        let source = format!("#UseStdLib{parameter}\nFileAppend(\"loaded\", \"*\")\n");
        let report = run(&source, ahk::dialect::h2())
            .unwrap_or_else(|| panic!("the directive `#UseStdLib{parameter}` was refused"));
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), "loaded", "the parameter is {parameter:?}");
    }
}

#[test]
fn the_directive_of_the_std_lib_is_not_a_name_of_the_other_dialects() {
    // The row of the contract is the one of the h2 alone.
    for dialect in [ahk::dialect::v2(), ahk::dialect::h1()] {
        assert!(
            run("#UseStdLib\n", dialect).is_none(),
            "the v2 and the h1 see the directive of the h2"
        );
    }
}

#[test]
fn the_release_loads_every_form_of_the_directive_of_the_sleep_time() {
    // **Measured on the release of the v2-H**: bare, the parameter of its
    // page (`1`) and a value that is no number (`Maybe`) all load, and the
    // script goes on.
    for parameter in ["", " 1", " Maybe"] {
        let source =
            format!("#CriticalObjectSleepTime{parameter}\nFileAppend(\"loaded\", \"*\")\n");
        let report = run(&source, ahk::dialect::h2()).unwrap_or_else(|| {
            panic!("the directive `#CriticalObjectSleepTime{parameter}` was refused")
        });
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), "loaded", "the parameter is {parameter:?}");
    }
}

#[test]
fn the_directive_of_the_sleep_time_is_not_a_name_of_the_other_dialects() {
    // The row of the contract is the one of the h2 alone.
    for dialect in [ahk::dialect::v2(), ahk::dialect::h1()] {
        assert!(
            run("#CriticalObjectSleepTime\n", dialect).is_none(),
            "the v2 and the h1 see the directive of the h2"
        );
    }
}

#[test]
fn the_release_loads_every_form_of_the_directive_of_the_time_out() {
    // **Measured on the release of the v2-H**: bare, the parameter of its
    // page (`1`) and a value that is no number (`Maybe`) all load, and the
    // script goes on.
    for parameter in ["", " 1", " Maybe"] {
        let source = format!("#CriticalObjectTimeOut{parameter}\nFileAppend(\"loaded\", \"*\")\n");
        let report = run(&source, ahk::dialect::h2()).unwrap_or_else(|| {
            panic!("the directive `#CriticalObjectTimeOut{parameter}` was refused")
        });
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), "loaded", "the parameter is {parameter:?}");
    }
}

#[test]
fn the_directive_of_the_time_out_is_not_a_name_of_the_other_dialects() {
    // The row of the contract is the one of the h2 alone.
    for dialect in [ahk::dialect::v2(), ahk::dialect::h1()] {
        assert!(
            run("#CriticalObjectTimeOut\n", dialect).is_none(),
            "the v2 and the h1 see the directive of the h2"
        );
    }
}
