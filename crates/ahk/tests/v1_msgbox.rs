//! The `MsgBox` of the v1: the options that reach the box, the button a box
//! that answers itself presses, and the style the machine does not take.
//!
//! The semantics are the ones of the binary of v1.1.37.02, measured with the
//! controlled dialog of the headless build (`target/tmp/h7/msgbox-measured.md`):
//! the options of the first parameter are the `uType` of the message box of
//! the machine, a style the machine does not take answers "Parameter #1
//! invalid." and ends the line, and the button of the box is read by
//! `IfMsgBox`.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The lock of the state of the dialogs: it is one for the whole process, and
/// the tests of this file change it.
static THE_DIALOGS: Mutex<()> = Mutex::new(());

/// A desktop whose box records what it was asked and answers a button.
#[derive(Debug, Default)]
struct Fake {
    /// The calls of the box: the text, the title, the options and the time.
    calls: Vec<(String, String, i64, Option<f64>)>,
    /// The button the machine answers.
    answer: String,
}

impl Fake {
    /// A desktop whose box answers `answer`.
    fn answering(answer: &str) -> Self {
        Self {
            answer: answer.to_string(),
            ..Self::default()
        }
    }
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}

impl Dialogs for Fake {
    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        self.calls
            .push((text.to_string(), title.to_string(), options, None));
        Ok(self.answer.clone())
    }

    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.calls
            .push((text.to_string(), title.to_string(), options, timeout));
        Ok(self.answer.clone())
    }
}

impl Files for Fake {
    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Ok(())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("the file {path} is not there"))
    }

    fn append_file(
        &mut self,
        _path: &str,
        _bytes: &[u8],
        _mark: &[u8],
    ) -> Result<String, String> {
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

/// Run a script of the dialect against the desktop, and answer the report
/// with the desktop.
fn run(source: &str, dialect: &'static dyn Dialect, desktop: &mut Fake) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    Some(
        Runtime::new(desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// Run a script with the dialogs answering themselves, and put the state of
/// the dialogs back the way it was.
fn run_with_the_dialogs_answering(
    source: &str,
    dialect: &'static dyn Dialect,
    desktop: &mut Fake,
) -> Option<Report> {
    run_with_the_state_of_the_dialogs(source, dialect, desktop, ahk::dialogs::TheDialogs::Answer)
}

/// Run a script with the dialogs waiting for a person, and put the state of
/// the dialogs back the way it was. The force of the process (`AHK_MSGBOX_OK`)
/// must not decide the tests of the box of the machine.
fn run_with_the_dialogs_waiting(
    source: &str,
    dialect: &'static dyn Dialect,
    desktop: &mut Fake,
) -> Option<Report> {
    run_with_the_state_of_the_dialogs(source, dialect, desktop, ahk::dialogs::TheDialogs::Wait)
}

/// Run a script with the state of the dialogs the test asks for.
fn run_with_the_state_of_the_dialogs(
    source: &str,
    dialect: &'static dyn Dialect,
    desktop: &mut Fake,
    state: ahk::dialogs::TheDialogs,
) -> Option<Report> {
    let _guard = THE_DIALOGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let before = ahk::dialogs::the_state_of_the_dialogs();
    ahk::dialogs::set_the_state_of_the_dialogs(state);
    let report = run(source, dialect, desktop);
    ahk::dialogs::set_the_state_of_the_dialogs(before);
    report
}

#[test]
fn the_options_of_the_first_parameter_reach_the_box() {
    // `MsgBox, 4, TheTitle, TheText`: the first parameter is the options, and
    // the box of the machine is asked for them.
    let source = "MsgBox, 4, TheTitle, TheText\n";
    let mut desktop = Fake::answering("No");
    let report =
        run_with_the_dialogs_waiting(source, ahk::dialect::v1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("TheText".to_string(), "TheTitle".to_string(), 4, None)]
    );
}

#[test]
fn the_button_of_the_box_is_the_one_the_machine_answered() {
    // `IfMsgBox` reads the button of the last box.
    let source = "MsgBox, 4, T, X\nIfMsgBox No\n    FileAppend, % \"no\", *\n";
    let mut desktop = Fake::answering("No");
    let report =
        run_with_the_dialogs_waiting(source, ahk::dialect::v1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report.output.iter().any(|line| line == "no"),
        "the output is {:?}",
        report.output
    );
}

#[test]
fn a_box_that_answers_itself_presses_the_button_it_would_focus() {
    // The sets of the buttons of the machine: 0 is OK alone, 1 is OK and
    // Cancel, 2 is Abort, Retry and Ignore, 3 is Yes, No and Cancel, 4 is
    // Yes and No, 5 is Retry and Cancel, 6 is Cancel, Try Again and Continue;
    // 256 makes the second button the default one and 512 the third.
    for (options, expected) in [
        (0, "OK"),
        (1, "OK"),
        (2, "Abort"),
        (3, "Yes"),
        (4, "Yes"),
        (5, "Retry"),
        (6, "Cancel"),
        (1 + 256, "Cancel"),
        (4 + 256, "No"),
        (3 + 512, "Cancel"),
    ] {
        let source = format!(
            "MsgBox, {options}, T, X\n\
             IfMsgBox {expected}\n    FileAppend, % \"sim\", *\n\
             IfMsgBox Continue\n    FileAppend, % \"nao\", *\n"
        );
        let mut desktop = Fake::answering("OK");
        let report = run_with_the_dialogs_answering(&source, ahk::dialect::v1(), &mut desktop)
            .expect("the script loads");
        assert!(report.ok, "the options {options}: {:?}", report.error);
        assert!(
            report.output.iter().any(|line| line == "sim"),
            "the options {options} answer {expected}: {:?}",
            report.output
        );
        assert!(
            !report.output.iter().any(|line| line == "nao"),
            "the options {options}: {:?}",
            report.output
        );
        // The box of the machine is never asked: the dialogs answer themselves.
        assert!(desktop.calls.is_empty(), "the options {options}");
    }
}

#[test]
fn a_style_the_machine_does_not_take_is_refused() {
    // The probes of the binary: 7, 8 and 15 are sets of buttons above 6, 112
    // is an icon of 7 and 768 a default button of 3; the answer is
    // "Parameter #1 invalid." and the line ends.
    for options in [7, 8, 15, 112, 768] {
        let source = format!("MsgBox, {options}, T, X\nFileAppend, % \"passou\", *\n");
        let mut desktop = Fake::answering("OK");
        let report = run_with_the_dialogs_waiting(&source, ahk::dialect::v1(), &mut desktop)
            .expect("the script loads");
        assert!(!report.ok, "the options {options} are refused");
        assert_eq!(
            report.error.as_deref(),
            Some("Parameter #1 invalid."),
            "the options {options}"
        );
        assert!(desktop.calls.is_empty(), "the box is never asked: {options}");
    }
}

#[test]
fn a_default_button_the_set_does_not_have_is_taken() {
    // The probes of the binary: 4+512 and 1+512 are taken by the machine, and
    // a box that answers itself presses the first button then.
    for (options, expected) in [(4 + 512, "Yes"), (1 + 512, "OK")] {
        let source = format!(
            "MsgBox, {options}, T, X\n\
             IfMsgBox {expected}\n    FileAppend, % \"sim\", *\n"
        );
        let mut desktop = Fake::answering("OK");
        let report = run_with_the_dialogs_answering(&source, ahk::dialect::v1(), &mut desktop)
            .expect("the script loads");
        assert!(report.ok, "the options {options}: {:?}", report.error);
        assert!(
            report.output.iter().any(|line| line == "sim"),
            "the options {options}: {:?}",
            report.output
        );
    }
}
