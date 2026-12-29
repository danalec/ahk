//! The boxes that answer themselves: what the report says about them, and
//! which button they press.
//!
//! A run whose dialogs answer themselves opens no window, so the report
//! carries what the box would have shown (`dialogs`) and the button it
//! answered. The button is the one of a click that `AHK_MSGBOX_ANSWER`
//! names, the `Timeout` of a box that has a time and nobody to click it, or
//! the button the box would have focused.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The lock of the state of the dialogs and of the variable of the answer:
/// both are of the process, and the cases of this file change them.
static THE_STATE: Mutex<()> = Mutex::new(());

/// A desktop that is never asked for a box: the cases run with the dialogs
/// answering themselves.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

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

/// Run a script of the v1 with the dialogs answering themselves, with the
/// variable of the answer the case names, and put both back the way they
/// were.
fn run_answering(source: &str, answer: Option<&str>) -> Report {
    let _guard = THE_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let before_state = ahk::dialogs::the_state_of_the_dialogs();
    let before_answer = std::env::var("AHK_MSGBOX_ANSWER").ok();
    ahk::dialogs::set_the_state_of_the_dialogs(ahk::dialogs::TheDialogs::Answer);
    // Safe here: the lock of the file is held, and no other thread of this
    // process reads the environment while it is held.
    unsafe {
        match answer {
            Some(name) => std::env::set_var("AHK_MSGBOX_ANSWER", name),
            None => std::env::remove_var("AHK_MSGBOX_ANSWER"),
        }
    }
    let statements = ahk::parse_with(source, ahk::dialect::v1()).expect("the script loads");
    let mut desktop = Fake;
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&statements);
    unsafe {
        match before_answer {
            Some(name) => std::env::set_var("AHK_MSGBOX_ANSWER", name),
            None => std::env::remove_var("AHK_MSGBOX_ANSWER"),
        }
    }
    ahk::dialogs::set_the_state_of_the_dialogs(before_state);
    report
}

/// The box that answers itself is in the `dialogs` of the report, with
/// everything it would have shown, and the text of it still goes to the
/// output of the script.
#[test]
fn a_box_that_answers_itself_is_in_the_dialogs_of_the_report() {
    let report = run_answering("MsgBox, 4, TheTitle, TheText\n", None);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.dialogs.len(), 1);
    let dialog = &report.dialogs[0];
    assert_eq!(dialog.line, 1);
    assert_eq!(dialog.options, 4);
    assert_eq!(dialog.buttons, ["Yes", "No"]);
    assert_eq!(dialog.icon, 0);
    assert_eq!(dialog.default, 0);
    assert_eq!(dialog.timeout, None);
    assert_eq!(dialog.answer, "Yes");
    assert_eq!(dialog.title, "TheTitle");
    assert_eq!(dialog.text, "TheText");
    assert_eq!(report.output.first().map(String::as_str), Some("TheText"));
}

/// The icon and the default button are read from the `uType`: 1+16+256 is
/// OK and Cancel, the question icon and the second button.
#[test]
fn the_icon_and_the_default_button_are_read_from_the_options() {
    let report = run_answering("MsgBox, 273, T, x\n", None);
    let dialog = &report.dialogs[0];
    assert_eq!(dialog.options, 273);
    assert_eq!(dialog.buttons, ["OK", "Cancel"]);
    assert_eq!(dialog.icon, 1);
    assert_eq!(dialog.default, 1);
    assert_eq!(dialog.answer, "Cancel");
}

/// A box that has a time and nobody to click it is the `Timeout`, and the
/// `IfMsgBox` of the v1 reads it.
#[test]
fn a_box_with_a_time_answers_timeout() {
    let report = run_answering(
        "MsgBox, 4, T, x, 1\nIfMsgBox, Timeout\nFileAppend, % \"saw the timeout\", *\n",
        None,
    );
    let dialog = &report.dialogs[0];
    assert_eq!(dialog.timeout, Some(1.0));
    assert_eq!(dialog.answer, "Timeout");
    assert!(
        report.output.iter().any(|text| text == "saw the timeout"),
        "the IfMsgBox did not hold: {:?}",
        report.output
    );
}

/// The variable of the environment names the button of a person who
/// clicked, and it wins over the button the box would have focused. The
/// names are the ones of the tree and the `ID` names of the builds of the
/// hub, and the case of the letters does not matter.
#[test]
fn the_variable_names_the_button_of_a_click() {
    let report = run_answering("MsgBox, 4, T, x\n", Some("No"));
    assert_eq!(report.dialogs[0].answer, "No");
    let report = run_answering("MsgBox, 4, T, x\n", Some("idno"));
    assert_eq!(report.dialogs[0].answer, "No");
    let report = run_answering("MsgBox, 1, T, x\n", Some("IDCANCEL"));
    assert_eq!(report.dialogs[0].answer, "Cancel");
}

/// A name that is not a button of the set is not a click: the box answers
/// the button it would have focused.
#[test]
fn a_name_that_is_not_a_button_of_the_set_is_not_a_click() {
    // `Cancel` is not a button of the set 4, which is Yes and No.
    let report = run_answering("MsgBox, 4, T, x\n", Some("Cancel"));
    assert_eq!(report.dialogs[0].answer, "Yes");
}

/// A click wins over the time of the box: a person who clicks does not let
/// the time run out.
#[test]
fn a_click_wins_over_the_time_of_the_box() {
    let report = run_answering("MsgBox, 4, T, x, 1\n", Some("No"));
    assert_eq!(report.dialogs[0].answer, "No");
    assert_eq!(report.dialogs[0].timeout, Some(1.0));
}

/// The variable may ask for the `Timeout` of a box that has no time.
#[test]
fn the_variable_may_ask_for_the_timeout_of_a_box_that_has_no_time() {
    let report = run_answering("MsgBox, 4, T, x\n", Some("Timeout"));
    assert_eq!(report.dialogs[0].answer, "Timeout");
}

/// The report of the runner carries the `dialogs` beside the fields it
/// always had.
#[test]
fn the_report_of_the_runner_carries_the_dialogs() {
    let report = run_answering("MsgBox, 4, TheTitle, TheText\n", None);
    let json = ahk::report::the_report(&report, &[]);
    assert!(json.contains("\"dialogs\":["), "{json}");
    assert!(json.contains("\"answer\":\"Yes\""), "{json}");
    assert!(json.contains("\"buttons\":[\"Yes\",\"No\"]"), "{json}");
    assert!(json.contains("\"options\":4"), "{json}");
    assert!(json.contains("\"timeout\":null"), "{json}");
}
