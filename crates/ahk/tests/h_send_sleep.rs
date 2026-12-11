//! The pause of a `Send` in braces: the `Send 123{100}456` of the AHK_H,
//! which sends 123, waits a hundred milliseconds and sends 456.
//!
//! The page of the features of the v1-H says that "a number in braces pauses
//! for that many milliseconds", and the index of the manual of the v2-H says
//! the same: the mechanism is of both gates. The v1 command and the v2
//! function reach the same parser of the string of a `Send`.
//!
//! **What is not measured:** the release binaries of the forks do not start
//! on the host of this round, so the semantics come from the CHM pages. The
//! shape of a number with spaces around it is not measured. The rules that
//! the source of the v1-H gives -- a name longer than one character, `ATOI`
//! of its leading digits, and no cap -- are pinned by the parser tests of
//! `builtins.rs` and by the two tests at the end of this file.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, PlayStep, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// A desktop that writes down what the keys of a `Send` asked of it, and
/// when.
#[derive(Debug, Default)]
struct Fake {
    events: RefCell<Vec<(String, Instant)>>,
    play_batches: RefCell<Vec<Vec<PlayStep>>>,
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

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Keyboard for Fake {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        self.events
            .borrow_mut()
            .push((format!("text:{text}"), Instant::now()));
        Ok(String::new())
    }

    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.events
            .borrow_mut()
            .push((format!("keys:{text}"), Instant::now()));
        Ok(String::new())
    }

    fn press_key(&mut self, name: &str, _modifiers: &[String]) -> Result<String, String> {
        self.events
            .borrow_mut()
            .push((format!("press:{name}"), Instant::now()));
        Ok(String::new())
    }

    fn send_play(
        &mut self,
        steps: &[PlayStep],
        _delay_ms: i64,
        _duration_ms: i64,
    ) -> Result<String, String> {
        self.play_batches.borrow_mut().push(steps.to_vec());
        Ok(String::new())
    }
}

/// Run a script of the dialect, and answer the report and what the keys
/// were asked to do.
fn run(
    source: &str,
    dialect: &'static dyn Dialect,
) -> Option<(Report, Vec<(String, Instant)>)> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    Some((report, desktop.events.borrow().clone()))
}

/// The names of what the keys were asked to do.
fn the_names(events: &[(String, Instant)]) -> Vec<&str> {
    events.iter().map(|(name, _)| name.as_str()).collect()
}

/// The time between the first and the last thing the keys did.
fn the_span(events: &[(String, Instant)]) -> Duration {
    match (events.first(), events.last()) {
        (Some((_, first)), Some((_, last))) => last.saturating_duration_since(*first),
        _ => Duration::from_millis(0),
    }
}

#[test]
fn a_number_in_braces_pauses_the_send_of_the_h2() {
    let (report, events) = run("Send \"a{60}b\"\n", ahk::dialect::h2()).expect("the send loads");
    assert!(report.ok, "{:?}", report.error);
    // The number is not a key: the two texts are typed, and nothing else.
    assert_eq!(the_names(&events), ["keys:a", "keys:b"]);
    assert!(
        the_span(&events) >= Duration::from_millis(58),
        "the pause was {:?}",
        the_span(&events)
    );
}

#[test]
fn a_number_in_braces_pauses_the_send_of_the_h1() {
    // The command of the v1 reaches the same parser of the string.
    let (report, events) = run("Send, a{60}b\n", ahk::dialect::h1()).expect("the send loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_names(&events), ["keys:a", "keys:b"]);
    assert!(
        the_span(&events) >= Duration::from_millis(58),
        "the pause was {:?}",
        the_span(&events)
    );
}

#[test]
fn the_plain_dialects_do_not_pause() {
    // The v2 and the v1 press a key named by the number, and wait for
    // nothing: the mechanism is the fork's alone.
    for (source, dialect) in [
        ("Send \"a{60}b\"\n", ahk::dialect::v2()),
        ("Send, a{60}b\n", ahk::dialect::v1()),
    ] {
        let (report, events) = run(source, dialect).expect("the send loads");
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(the_names(&events), ["keys:a", "press:60", "keys:b"]);
        assert!(
            the_span(&events) < Duration::from_millis(58),
            "the plain dialect waited {:?}",
            the_span(&events)
        );
    }
}

#[test]
fn a_key_with_a_number_of_repetitions_is_not_a_pause() {
    // `{a 3}` is the key three times, and the pause reads a number alone in
    // the braces.
    let (report, events) = run("Send \"{a 3}\"\n", ahk::dialect::h2()).expect("the send loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_names(&events), ["press:a", "press:a", "press:a"]);
}

#[test]
fn a_single_digit_in_braces_is_a_key_under_the_h() {
    // The source of the v1-H takes the pause only when the name begins with
    // a digit and is longer than one character: `{5}` is the key named 5.
    for source in ["Send \"a{5}b\"\n", "Send, a{5}b\n"] {
        let dialect: &'static dyn Dialect = if source.starts_with("Send,") {
            ahk::dialect::h1()
        } else {
            ahk::dialect::h2()
        };
        let (report, events) = run(source, dialect).expect("the send loads");
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(the_names(&events), ["keys:a", "press:5", "keys:b"]);
        assert!(
            the_span(&events) < Duration::from_millis(58),
            "a key was taken for a pause: {:?}",
            the_span(&events)
        );
    }
}

#[test]
fn the_pause_reads_the_leading_digits_of_the_name() {
    // `ATOI` of the name: `{40x}` waits forty milliseconds and is not the
    // key named `40x`.
    let (report, events) = run("Send \"a{40x}b\"\n", ahk::dialect::h2()).expect("the send loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_names(&events), ["keys:a", "keys:b"]);
    assert!(
        the_span(&events) >= Duration::from_millis(38),
        "the pause was {:?}",
        the_span(&events)
    );
}

#[test]
fn sendplay_keeps_pause_inside_single_playback_batch() {
    for (source, dialect) in [
        ("SendPlay \"a{60}b\"\n", ahk::dialect::h2()),
        ("SendPlay, a{60}b\n", ahk::dialect::h1()),
    ] {
        let statements = ahk::parse_with(source, dialect).expect("the sendplay loads");
        let mut desktop = Fake::default();
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements);
        assert!(report.ok, "{}: {:?}", dialect.name(), report.error);
        let batches = desktop.play_batches.borrow();
        assert_eq!(
            batches.len(),
            1,
            "{}: SendPlay should emit a single batch without flushing before pause",
            dialect.name()
        );
        assert_eq!(
            batches[0],
            vec![
                PlayStep::Text("a".into()),
                PlayStep::Pause(60),
                PlayStep::Text("b".into()),
            ]
        );
    }
}
