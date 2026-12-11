//! `CriticalSection` of the AHK_H under the two gates, against a machine of
//! the test.
//!
//! **What was measured** (2026-12-06, on the two releases of the fork,
//! through `scripts/h5-threads-probes/launcher.py`, which runs the binary on
//! a desktop that is not the interactive one; every run of that round
//! answered `violations=0`; the probes are in `scripts/h5-critical-probes`):
//!
//! - both releases answer `CriticalSection` as a function of a script
//!   without `#Include` -- the library is loaded when the name is called --
//!   and the name is not in the table of the functions of the script
//!   (`IsFunc("CriticalSection")` is 0 on the v1-H and the read of the v2-H
//!   answers "Variable not found.");
//! - `CriticalSection()` answers the address of a critical section of the
//!   machine, and two calls answer two addresses (`call0=8978576` and
//!   `call1=8978680` on the v1-H, `9837296` and `9836048` on the v2-H);
//! - `CriticalSection(cs)` deletes the section: the v1-H answers `0` (the
//!   answer of `DeleteCriticalSection`, the comma of the library being a
//!   separator of statements in the v1) and the v2-H answers `cs` itself;
//! - `CriticalSection({})` answers `0` on the v1-H, and the library of the
//!   v2-H fails with `This value of type "Object" has no property named
//!   "1".` -- it reads the property `1` of its own object;
//! - a number that is no critical section of the library **hangs the v1-H**
//!   (the process was killed at the timeout, and the probe wrote no line
//!   after the version) and the v2-H answers the number and then throws
//!   "An exception was thrown."; a text that is not a number answers the
//!   same two ways;
//! - the empty text makes a section, as no argument does;
//! - a call with two arguments is refused at the load by the v1-H (the probe
//!   wrote no line at all and the process stayed with its dialog) and the
//!   v2-H answers "Too many parameters passed to function.";
//! - the process of the v2-H does not end when two sections were made and
//!   were not deleted (`probe-h2-criticalsection` and `probe-h2-turns` were
//!   killed at the timeout after they wrote their last line), where the
//!   process of the v1-H ends.
//!
//! **What the tree answers:** the address of a critical section of the
//! machine, which the names of the table of `WinApi` -- `EnterCriticalSection`,
//! `LeaveCriticalSection` and `TryEnterCriticalSection` -- enter and leave
//! across the threads of the tree. The tree refuses what the releases hang
//! or die on: a number that is no section of the tree and a text that is no
//! number.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// The desktop of the tests: a machine of the test behind the traits the
/// runtime asks. It answers every call of a library with zero and writes
/// down the calls it saw.
#[derive(Debug, Default)]
struct Fake {
    /// The calls the script made, the way the machine saw them.
    calls: Vec<String>,
}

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

impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        self.calls.push(format!(
            "{}\\{}({})",
            call.library,
            call.function,
            the_arguments(call)
        ));
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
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

/// The two gates, and the way each one writes a line of its answer.
fn the_gates() -> [(&'static str, &'static dyn Dialect, &'static str, &'static str); 2] {
    [
        ("h1", ahk::dialect::h1(), "FileAppend, %out%, *\n", ""),
        ("h2", ahk::dialect::h2(), "FileAppend(out, \"*\")\n", ""),
    ]
}

/// `CriticalSection()` answers the address of a section of the machine, and
/// two calls answer two addresses.
#[test]
fn a_call_makes_a_critical_section_of_the_machine() {
    for (gate, dialect, write, _) in the_gates() {
        let (report, calls) = run(
            &format!(
                "a := CriticalSection()\n\
                 b := CriticalSection()\n\
                 out := \"made \" IsObject(a) \" \" (a > 0 ? \"positive\" : \"other\") \" \" (a = b ? \"same\" : \"different\")\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            ["made 0 positive different"],
            "{gate} wrote"
        );
        assert_eq!(calls.len(), 2, "{gate} asked the machine: {calls:?}");
        for call in &calls {
            assert!(
                call.starts_with("kernel32\\InitializeCriticalSection("),
                "{gate} asked the machine for {call}"
            );
        }
        assert_ne!(calls[0], calls[1], "{gate} made two sections of one address");
    }
}

/// The empty text makes a section, the way no argument does.
#[test]
fn the_empty_text_makes_a_critical_section() {
    for (gate, dialect, write, _) in the_gates() {
        let (report, calls) = run(
            &format!(
                "a := CriticalSection(\"\")\n\
                 out := \"made \" (a > 0 ? \"positive\" : \"other\")\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(report.output, ["made positive"], "{gate} wrote");
        assert_eq!(calls.len(), 1, "{gate} asked the machine: {calls:?}");
    }
}

/// `CriticalSection(cs)` deletes the section: the h1 answers `0` and the h2
/// answers `cs` itself.
#[test]
fn a_call_with_a_section_of_the_tree_deletes_it() {
    for (gate, dialect, write, _) in the_gates() {
        let (report, calls) = run(
            &format!(
                "cs := CriticalSection()\n\
                 r := CriticalSection(cs)\n\
                 out := \"deleted \" (r = cs ? \"same\" : \"zero\")\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        let expected = if gate == "h1" { "deleted zero" } else { "deleted same" };
        assert_eq!(report.output, [expected], "{gate} wrote");
        assert_eq!(calls.len(), 2, "{gate} asked the machine: {calls:?}");
        assert!(
            calls[1].starts_with("kernel32\\DeleteCriticalSection("),
            "{gate} asked the machine for {}",
            calls[1]
        );
    }
}

/// The reason a script was refused, at the load or at the run.
fn the_refusal_of(source: &str, dialect: &'static dyn Dialect) -> String {
    match ahk::parse_with(source, dialect) {
        // The v1-H refuses a call with two arguments at the load.
        Err(error) => format!("{error:?}"),
        Ok(statements) => {
            let mut fake = Fake::default();
            let report = Runtime::new(&mut fake, Duration::from_secs(10))
                .with_dialect(dialect)
                .run(&statements);
            assert!(!report.ok, "the script was not refused: {:?}", report.output);
            report.error.unwrap_or_default()
        }
    }
}

/// An object deletes the sections of the h1 and answers `0`; the library of
/// the v2-H fails with the message of the property `1` of its own object,
/// which the h2 answers.
#[test]
fn a_call_with_an_object_answers_what_the_release_answers() {
    let (report, calls) = run(
        "cs := CriticalSection()\n\
         r := CriticalSection({})\n\
         out := \"object \" r\n\
         FileAppend, %out%, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 did not run: {:?}", report.error);
    assert_eq!(report.output, ["object 0"], "h1 wrote");
    // The section this script made is the one that was deleted: the table of
    // the sections is the one of the run.
    assert_eq!(calls.len(), 2, "h1 asked the machine for too much: {calls:?}");
    let made = &calls[0];
    assert!(
        made.starts_with("kernel32\\InitializeCriticalSection("),
        "h1 asked the machine for {made}"
    );
    let address = made
        .trim_start_matches("kernel32\\InitializeCriticalSection(")
        .trim_end_matches(')');
    assert!(
        calls[1..]
            .iter()
            .any(|call| call == &format!("kernel32\\DeleteCriticalSection({address})")),
        "h1 did not delete the section it made: {calls:?}"
    );
    let (report, _) = run(
        "cs := CriticalSection()\n\
         r := CriticalSection({})\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "h2 was not refused: {:?}", report.output);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Object\" has no property named \"1\"."),
        "h2 refused with another reason"
    );
}

/// A number that is no section of the tree, and a text that is no number,
/// are refused with the measured reason: the v1-H hangs on them and the
/// v2-H answers the value and then throws.
#[test]
fn a_number_that_is_no_section_and_a_text_are_refused() {
    for (gate, dialect, _, _) in the_gates() {
        for argument in ["12345", "\"abc\""] {
            let (report, calls) = run(&format!("r := CriticalSection({argument})\n"), dialect);
            assert!(!report.ok, "{gate} was not refused for {argument}");
            let reason = report.error.as_deref().unwrap_or_default();
            assert!(
                reason.contains("measured on the two releases"),
                "{gate} refused {argument} without the measured reason: {reason}"
            );
            assert!(
                calls.is_empty(),
                "{gate} asked the machine for {argument}: {calls:?}"
            );
        }
    }
}

/// A call with two arguments is refused: the v1-H refuses it at the load and
/// the v2-H answers "Too many parameters passed to function.".
#[test]
fn a_call_with_two_arguments_is_refused() {
    for (gate, dialect, _, _) in the_gates() {
        let reason = the_refusal_of("r := CriticalSection(1, 2)\n", dialect);
        assert!(
            reason.contains("Too many parameters passed to function."),
            "{gate} refused with another reason: {reason}"
        );
    }
}

/// The table of the sections is the one of the run: a run that deletes every
/// section of its own does not touch the sections of another run of the same
/// process, and the number of another run is a foreign one.
///
/// The table used to be one static for the whole process, so a run that
/// deleted every section took the sections of the runs beside it with it.
#[test]
fn a_run_that_deletes_every_section_does_not_touch_the_sections_of_another_run() {
    let (first, _) = run(
        "cs := CriticalSection()\nFileAppend, %cs%, *\n",
        ahk::dialect::h1(),
    );
    assert!(first.ok, "the first run did not run: {:?}", first.error);
    let address = first.output[0].trim().to_string();
    assert!(
        address.parse::<i64>().is_ok(),
        "the first run wrote {address}"
    );
    let (second, calls) = run(
        "r := CriticalSection({})\nFileAppend, %r%, *\n",
        ahk::dialect::h1(),
    );
    assert!(second.ok, "the second run did not run: {:?}", second.error);
    assert_eq!(second.output, ["0"], "the second run wrote");
    assert!(
        calls.is_empty(),
        "the second run asked the machine for {calls:?}"
    );
    // The number of the first run is a foreign one for a third run, and the
    // tree asks the machine for nothing: the v1-H hangs on it.
    let (third, calls) = run(&format!("r := CriticalSection({address})\n"), ahk::dialect::h1());
    assert!(!third.ok, "the third run was not refused: {:?}", third.output);
    assert!(calls.is_empty(), "the third run asked the machine for {calls:?}");
}
