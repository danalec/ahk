//! The `OnMessage` of the v2-H of the fork: the handler of a message for
//! one window.
//!
//! The page of the fork writes `OnMessage(Msg, HWND, Fn, MaxThreads)`, and
//! omitting `Fn` with `MaxThreads` of zero takes every handler of the pair
//! away. The machine of the test delivers a message the way the windows
//! backend does: the string `message:<number>:<wparam>:<lparam>:<hwnd>`,
//! which the pump of the runtime reads and hands to the handler.
//!
//! **The dispatch through a real window is not measured**: the session of
//! the host has no window of the script to post a message to. What these
//! cases pin is the route of the runtime -- the pair is kept, the pump
//! answers the handler of the pair, the removal takes it away, and the
//! plain dialects do not take the form.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that delivers the messages of the windows of the script.
#[derive(Debug, Default)]
struct Fake {
    /// The messages the machine has for the script, which arrive when the
    /// script watches their number.
    pending: RefCell<Vec<String>>,
    /// The messages that arrived at the windows of the script.
    messages: RefCell<Vec<String>>,
    /// The numbers the script watches.
    watched: RefCell<Vec<i64>>,
    /// Whether the messages of a number arrive at the first watch of it.
    ///
    /// A case that removes a handler after registering it needs the message
    /// to arrive at the second watch, which the script asks for after the
    /// removal.
    arrive_at_the_first_watch: RefCell<bool>,
}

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

impl WindowsRead for Fake {
    /// The messages that arrived at the windows of the script.
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        Ok(self.messages.borrow_mut().drain(..).collect())
    }
}

impl WindowsChange for Fake {
    /// The script watches a message: the messages the machine had for that
    /// number arrive now, or at the second watch when the case says so.
    fn watch_a_message(&mut self, number: i64) -> Result<(), String> {
        let already = self.watched.borrow().contains(&number);
        {
            let mut watched = self.watched.borrow_mut();
            if !already {
                watched.push(number);
            }
        }
        if !already && !*self.arrive_at_the_first_watch.borrow() {
            return Ok(());
        }
        let mut pending = self.pending.borrow_mut();
        let mut arrived = self.messages.borrow_mut();
        pending.retain(|message| {
            let number_of_the_message = message
                .strip_prefix("message:")
                .and_then(|rest| rest.split(':').next())
                .and_then(|number| number.parse::<i64>().ok());
            if number_of_the_message == Some(number) {
                arrived.push(message.clone());
                false
            } else {
                true
            }
        });
        Ok(())
    }
}

/// Run a script of the dialect, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake::default();
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

#[test]
fn the_handler_of_a_message_for_one_window_runs() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    // 0x8001 is 32769; the message arrives at the window 12345. The handler
    // writes the four parameters it was called with.
    let source = concat!(
        "OnMessage(0x8001, 12345, (w, l, m, h) => FileAppend(w \"|\" l \"|\" m \"|\" h, \"*\"))\n",
        "first := 1\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::h2()).expect("the script parses");
    let mut desktop = Fake::default();
    *desktop.arrive_at_the_first_watch.borrow_mut() = true;
    desktop
        .pending
        .borrow_mut()
        .push("message:32769:7:8:12345".to_string());
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::h2())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("7|8|32769|12345"));
}

#[test]
fn the_handler_of_another_window_does_not_run() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    // The message arrives at the window 999, and the handler is the one of
    // the window 12345: the handler of the message alone is not registered
    // either, so nothing runs.
    let source = concat!(
        "OnMessage(0x8001, 12345, (w, l, m, h) => FileAppend(\"ran\", \"*\"))\n",
        "first := 1\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::h2()).expect("the script parses");
    let mut desktop = Fake::default();
    *desktop.arrive_at_the_first_watch.borrow_mut() = true;
    desktop
        .pending
        .borrow_mut()
        .push("message:32769:7:8:999".to_string());
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::h2())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report.output.is_empty(),
        "the handler of another window ran: {:?}",
        report.output
    );
}

#[test]
fn the_removal_takes_the_handler_of_the_pair_away() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    // The pair is registered and taken away, and the message arrives at the
    // watch of the general handler, which the script asks for after the
    // removal: only the general handler runs.
    let source = concat!(
        "OnMessage(0x8001, 12345, (w, l, m, h) => FileAppend(\"ran\", \"*\"))\n",
        "OnMessage(0x8001, 12345, , 0)\n",
        "OnMessage(0x8001, (w, l, m, h) => FileAppend(\"general\", \"*\"))\n",
        "first := 1\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::h2()).expect("the script parses");
    let mut desktop = Fake::default();
    *desktop.arrive_at_the_first_watch.borrow_mut() = false;
    desktop
        .pending
        .borrow_mut()
        .push("message:32769:7:8:12345".to_string());
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::h2())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["general".to_string()],
        "the handler that was taken away ran, or the general one did not: {:?}",
        report.output
    );
}

#[test]
fn the_plain_dialects_do_not_take_the_form() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    for dialect in [ahk::dialect::v1(), ahk::dialect::v2()] {
        assert!(
            run(
                "OnMessage(0x8001, 12345, (w, l, m, h) => 0, 1)\n",
                dialect
            )
            .is_none(),
            "the form of the fork loaded in a plain dialect"
        );
    }
}
