//! The dialogs of the machine when nobody is in front of it.
//!
//! The host that runs a script with nobody there -- the MCP server and the
//! instruments of the tree -- asks for the dialogs to answer themselves: the
//! box of a message answers "OK", the box of a text answers the text of the
//! default, the box of a file answers nothing, and the desktop of the
//! machine is never asked.
//!
//! The cases are the two sides of the flag, because they are the two sides
//! of the rule: with the flag on the desktop is not called, and with the
//! flag off it is. A case that only had the first side would pass with a
//! runtime that never asks the machine anything.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::runtime::{Report, Runtime, Value};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// The turn of the cases that change the flag of the dialogs.
///
/// The flag is one bit of the process, and the cases of the binary run in
/// threads: a case that reads the flag while another writes it would see
/// the flag of the other one. The cases that change it take this turn.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The desktop of the cases: it records what it was asked.
#[derive(Debug, Default)]
struct Fake {
    /// The calls of the machine, in the order they were made.
    calls: Vec<(String, String)>,
}

impl Desktop for Fake {}

impl Dialogs for Fake {
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        _options: &ahk::desktop::InputOptions,
        default: &str,
    ) -> Result<ahk::desktop::InputAnswer, String> {
        self.calls
            .push(("input-box".into(), format!("{prompt}|{title}|{default}")));
        Ok(ahk::desktop::InputAnswer {
            value: "the answer".into(),
            result: "OK".into(),
        })
    }
    fn file_select(
        &mut self,
        _options: &ahk::desktop::FileOptions,
        root: &str,
        title: &str,
        _filter: &str,
    ) -> Result<ahk::desktop::FileAnswer, String> {
        self.calls
            .push(("file-select".into(), format!("{root}|{title}")));
        Ok(ahk::desktop::FileAnswer::One("/tmp/chosen".into()))
    }
    fn dir_select(&mut self, starting: &str, _options: i64, _prompt: &str) -> Result<String, String> {
        self.calls.push(("dir-select".into(), starting.to_string()));
        Ok("/tmp/chosen".to_string())
    }
    fn msg_box(&mut self, text: &str, _title: &str, _options: i64) -> Result<String, String> {
        self.calls.push(("msg-box".into(), text.to_string()));
        Ok("OK".to_string())
    }
}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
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
        _name: &str,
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

impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Native for Fake {}
impl Com for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}

/// The flag of the dialogs, for the length of a case.
///
/// The flag is put back the way it was when the case ends, however it ends:
/// a case that panics must not leave the flag on for the cases that run
/// after it.
struct TheFlag {
    /// The state of the flag as it was before the case.
    ///
    /// It is the state and not the answer: the answer of a host that said
    /// nothing is the force of the process, and putting the answer back
    /// would turn "not said" into "wait".
    before: ahk::dialogs::TheDialogs,
    /// The turn of the cases that change the flag.
    ///
    /// The turn is held until the flag is put back, so that no case reads
    /// the flag of another one.
    _turn: MutexGuard<'static, ()>,
}

impl TheFlag {
    /// Turn the flag on (or off) and hold the turn of the cases.
    fn set(answer: bool) -> TheFlag {
        // A case that panicked while it held the turn leaves the turn
        // poisoned, and the cases that come after it still need it.
        let turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
        let before = ahk::dialogs::the_state_of_the_dialogs();
        ahk::dialogs::set_the_dialogs_answer_themselves(answer);
        TheFlag {
            before,
            _turn: turn,
        }
    }
}

impl Drop for TheFlag {
    fn drop(&mut self) {
        ahk::dialogs::set_the_state_of_the_dialogs(self.before);
    }
}

/// Run a script of the v2 and answer with its report.
fn run(source: &str, desktop: &mut Fake) -> Report {
    let statements = ahk::parse(source).expect("parses");
    Runtime::new(desktop, Duration::from_secs(10)).run(&statements)
}

/// Run a script of the v1 and answer with its report.
fn run_v1(source: &str, desktop: &mut Fake) -> Report {
    let statements = ahk::parse_with(source, ahk::dialect::v1()).expect("parses");
    Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&statements)
}

/// The value of a variable, as the script left it.
fn value_of(report: &Report, name: &str) -> Value {
    report
        .variables
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("{name} has no value"))
}

/// The message box answers itself when the host asks for it: the desktop of
/// the machine is not asked, and the text of the box goes to the report.
#[test]
fn the_message_box_answers_itself_when_the_host_asks_for_it() {
    let _flag = TheFlag::set(true);
    let mut desktop = Fake::default();
    let report = run("answer := MsgBox(\"hello\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop.calls.is_empty(),
        "the desktop of the machine was asked: {:?}",
        desktop.calls
    );
    assert_eq!(report.output, vec!["hello".to_string()]);
    assert_eq!(value_of(&report, "answer"), Value::Text("OK".into()));
}

/// The control of the case above: with the flag off the desktop of the
/// machine is asked, and it is the one that answers the box.
#[test]
fn the_desktop_answers_the_message_box_when_the_host_does_not_ask_for_it() {
    let _flag = TheFlag::set(false);
    let mut desktop = Fake::default();
    let report = run("answer := MsgBox(\"hello\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("msg-box".to_string(), "hello".to_string())]
    );
    assert_eq!(report.output, vec!["hello".to_string()]);
    assert_eq!(value_of(&report, "answer"), Value::Text("OK".into()));
}

/// The v1 command is the same builtin as the v2 call, so the flag of the
/// host reaches it too.
#[test]
fn the_message_box_of_the_v1_answers_itself_too() {
    let _flag = TheFlag::set(true);
    let mut desktop = Fake::default();
    let report = run_v1("MsgBox, hello", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop.calls.is_empty(),
        "the desktop of the machine was asked: {:?}",
        desktop.calls
    );
    assert_eq!(report.output, vec!["hello".to_string()]);
}

/// The box of a text answers the text of the default and the result "OK",
/// the way it answers when the person presses OK without typing.
#[test]
fn the_input_box_answers_the_default_when_the_host_asks_for_it() {
    let _flag = TheFlag::set(true);
    let mut desktop = Fake::default();
    let report = run(
        concat!(
            "ib := InputBox(\"the prompt\", \"the title\", \"\", \"the default\")\n",
            "text := ib.Value\n",
            "result := ib.Result\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop.calls.is_empty(),
        "the desktop of the machine was asked: {:?}",
        desktop.calls
    );
    assert_eq!(value_of(&report, "text"), Value::Text("the default".into()));
    assert_eq!(value_of(&report, "result"), Value::Text("OK".into()));
}

/// The box of a file answers nothing: the person chose no file, and the
/// answer of v2 is the empty text.
#[test]
fn the_file_selection_answers_nothing_when_the_host_asks_for_it() {
    let _flag = TheFlag::set(true);
    let mut desktop = Fake::default();
    let report = run("picked := FileSelect(\"D\", \"/tmp\", \"the title\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop.calls.is_empty(),
        "the desktop of the machine was asked: {:?}",
        desktop.calls
    );
    assert_eq!(value_of(&report, "picked"), Value::Text("".into()));
}

/// The state of the flag is the whole of it: the host may say nothing, and
/// then the process decides.
#[test]
fn the_state_of_the_flag_is_the_whole_of_it() {
    let flag = TheFlag::set(false);
    assert_eq!(
        ahk::dialogs::the_state_of_the_dialogs(),
        ahk::dialogs::TheDialogs::Wait
    );
    assert!(!ahk::dialogs::the_dialogs_answer_themselves());
    // The state before the case is the state of the process -- "not said" --
    // and the guard puts that back, and not the answer of it.
    assert_eq!(flag.before, ahk::dialogs::TheDialogs::Unsaid);
}

/// The control of the two cases above: with the flag off the desktop of the
/// machine is asked for the text and for the file.
#[test]
fn the_desktop_answers_the_text_and_the_file_when_the_host_does_not_ask_for_it() {
    let _flag = TheFlag::set(false);
    let mut desktop = Fake::default();
    let report = run(
        concat!(
            "ib := InputBox(\"the prompt\", \"the title\", \"\", \"the default\")\n",
            "text := ib.Value\n",
            "picked := FileSelect(\"D\", \"/tmp\", \"the title\")\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![
            (
                "input-box".to_string(),
                "the prompt|the title|the default".to_string()
            ),
            ("file-select".to_string(), "/tmp|the title".to_string()),
        ]
    );
    assert_eq!(value_of(&report, "text"), Value::Text("the answer".into()));
    assert_eq!(value_of(&report, "picked"), Value::Text("/tmp/chosen".into()));
}
