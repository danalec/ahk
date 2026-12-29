//! The two names of the AHK_H that this round carries: the variable
//! `A_MainThreadID` under the h2, and the command `SplashImage` under the
//! h1.
//!
//! Both were measured on the binaries of the fork (`--headless
//! /ErrorStdOut`), and every rule below is the answer of the binary. The
//! desktop of these tests is a fake one: nothing opens a window, and the
//! command of the splash asks the desktop for nothing at all.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::cell::Cell;
use std::time::Duration;

/// A desktop that does nothing, and whose thread of the run moves with
/// every question: the first answer is 4242, the second 4243, and so on.
#[derive(Debug)]
struct Fake {
    /// The identity of the thread of the run, which the fake moves.
    thread: Cell<i64>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    fn delete_file(&mut self, _path: &str) -> Result<String, String> {
        Ok(String::new())
    }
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
impl Machine for Fake {
    /// The thread the script runs on: 4242, then 4243, and so on.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        let id = self.thread.get();
        self.thread.set(id + 1);
        Ok(id)
    }
    /// The thread that started the process: the same number in every
    /// thread of the run.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        Ok(1111)
    }
}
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
        Ok("#000000".to_string())
    }
}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// A desktop that cannot say which thread started the process: the trait
/// answers the refusal of the default body.
#[derive(Debug, Default)]
struct TheSilent;

impl Clipboard for TheSilent {}
impl Com for TheSilent {}
impl Desktop for TheSilent {}
impl Dialogs for TheSilent {}
impl Files for TheSilent {}
impl Hotkeys for TheSilent {}
impl Keyboard for TheSilent {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for TheSilent {
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(4242)
    }
}
impl Native for TheSilent {}
impl Network for TheSilent {}
impl Pictures for TheSilent {}
impl Pointer for TheSilent {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for TheSilent {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for TheSilent {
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
        Ok("#000000".to_string())
    }
}
impl Sound for TheSilent {}
impl Timers for TheSilent {}
impl Windows for TheSilent {}
impl WindowsChange for TheSilent {}
impl WindowsRead for TheSilent {}

/// Run a script of the dialect against the fake desktop, and answer the
/// report. `None` is a script the load refuses.
fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake {
        thread: Cell::new(4242),
    };
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

// -- `A_MainThreadID` ---------------------------------------------------------------

/// Measured on the binary of the v2-H: `A_MainThreadID` answers the id of
/// the thread that loaded the script, and `A_ThreadID` the id of the thread
/// the script runs on. On the main thread of a run of the binary the two
/// numbers are the same one; the fork reads its `g_FirstThreadID`, so the
/// number of the main thread does not move when another thread asks.
#[test]
fn the_main_thread_id_answers_the_thread_that_loaded_the_script() {
    let report = run(
        "FileAppend(A_ThreadID \"|\" A_MainThreadID \"|\", \"*\")\n",
        ahk::dialect::h2(),
    )
    .expect("the script of the h2 loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4242|1111|".to_string()]);
}

/// The number of the main thread is the same in every thread of the run:
/// the thread of the fake moves with every question, and the main thread
/// stays at 1111.
#[test]
fn the_main_thread_id_is_the_same_in_every_thread_of_the_run() {
    let source = concat!(
        "FileAppend(A_ThreadID \"|\" A_MainThreadID \"|\", \"*\")\n",
        "FileAppend(A_ThreadID \"|\" A_MainThreadID \"|\", \"*\")\n",
        "FileAppend(A_ThreadID \"|\" A_MainThreadID \"|\", \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the script of the h2 loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "4242|1111|".to_string(),
            "4243|1111|".to_string(),
            "4244|1111|".to_string(),
        ]
    );
}

/// Measured on the binary of the v1-H: `A_ThreadID` and `A_MainThreadID`
/// both answer the empty text. The row of the contract is the one of the
/// v2-H, so the h1 does not see the name.
#[test]
fn the_main_thread_id_is_not_a_name_under_the_h1() {
    let report = run(
        "FileAppend, [%A_ThreadID%][%A_MainThreadID%], *\n",
        ahk::dialect::h1(),
    )
    .expect("the script of the h1 loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[][]".to_string()]);
}

/// A machine that cannot say which thread started it is refused with the
/// reason, the way `A_ThreadID` is: the number of a thread is not guessed.
#[test]
fn the_main_thread_id_is_refused_when_the_desktop_cannot_say() {
    let statements = ahk::parse_with("FileAppend(A_MainThreadID, \"*\")\n", ahk::dialect::h2())
        .expect("the script of the h2 loads");
    let mut desktop = TheSilent;
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::h2())
        .run(&statements);
    assert!(!report.ok, "the run answered without a desktop that can say");
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop cannot say the thread that started it")
    );
}

// -- `SplashImage` ------------------------------------------------------------------

/// Measured on the binary of the v1-H: the command takes everything that
/// was probed in the place of the file -- no parameter at all, a file that
/// is not there, `Off`, `On`, `Show`, `Hide`, `AlwaysOnTop`, `NoHide`, an
/// option that is no option of the command, and eight parameters. The
/// `ErrorLevel` stays 0 and the script goes on.
#[test]
fn the_splash_image_takes_everything_under_the_h1() {
    let sources = [
        "SplashImage\n",
        "SplashImage, Off\n",
        "SplashImage, On\n",
        "SplashImage, Show\n",
        "SplashImage, Hide\n",
        "SplashImage, AlwaysOnTop\n",
        "SplashImage, NoHide\n",
        "SplashImage, Zzz\n",
        "SplashImage, nonexistent.bmp\n",
        "SplashImage, nonexistent.bmp, A\n",
        "SplashImage, nonexistent.bmp, Z\n",
        "SplashImage, nonexistent.bmp, , sub, main, title, font, future, extra\n",
    ];
    for first in sources {
        let source = format!("{first}FileAppend, [%ErrorLevel%], *\n");
        let report = run(&source, ahk::dialect::h1())
            .unwrap_or_else(|| panic!("{first}: the command does not load under the h1"));
        assert!(report.ok, "{first}: {:?}", report.error);
        assert_eq!(report.output, vec!["[0]".to_string()], "{first}");
    }
}

/// Measured on the binary of the v1-H: a number before a colon is the
/// number of the window, and the numbers from 1 to 10 are taken -- decimal,
/// hexadecimal and with a fraction whose whole part is in the range.
#[test]
fn the_splash_image_takes_a_window_number_of_the_ten() {
    let numbers = [
        "10",
        "1",
        "2",
        "010",
        "0x2",
        "0xA",
        "0x0000000000A",
        "+5",
        "1.9",
        "10.999",
        "10.0",
        "10.000001",
        "1.",
        "1.5",
        "  2 ",
    ];
    for number in numbers {
        let source = format!("SplashImage, {number}:nonexistent.bmp\nFileAppend, [%ErrorLevel%], *\n");
        let report = run(&source, ahk::dialect::h1())
            .unwrap_or_else(|| panic!("{number}: the command does not load under the h1"));
        assert!(report.ok, "{number}: {:?}", report.error);
        assert_eq!(report.output, vec!["[0]".to_string()], "{number}");
    }
}

/// Measured on the binary of the v1-H: a number of a window out of the ten
/// stops the script with `Max window number is 10.`, and nothing after the
/// command runs.
#[test]
fn the_splash_image_refuses_a_window_number_out_of_the_ten() {
    let numbers = [
        "20",
        "0",
        "11",
        "12",
        "11 ",
        "  20 ",
        "+20",
        "0x10",
        "0xB",
        "0x0",
        "+0x14",
        "20.5",
        "11.0",
        "+20.5",
        "20.",
        ".5",
        "0.5",
        "0.999",
        "99999999999999999999",
    ];
    for number in numbers {
        let source = format!("SplashImage, {number}:nonexistent.bmp\nFileAppend, [%ErrorLevel%], *\n");
        let report = run(&source, ahk::dialect::h1())
            .unwrap_or_else(|| panic!("{number}: the command does not load under the h1"));
        assert!(!report.ok, "{number}: the script went on");
        assert_eq!(
            report.error.as_deref(),
            Some("Max window number is 10."),
            "{number}"
        );
        assert!(report.output.is_empty(), "{number}: the script went on");
    }
    // The file of a refused number may be anything: `20:` with no file and
    // `11:Off` were refused the same way.
    for source in ["SplashImage, 20:\n", "SplashImage, 11:Off\n"] {
        let report = run(source, ahk::dialect::h1()).expect("the command loads under the h1");
        assert!(!report.ok, "{source}: the script went on");
        assert_eq!(report.error.as_deref(), Some("Max window number is 10."));
    }
}

/// Measured on the binary of the v1-H: a text before a colon that is no
/// number is the name of a file, and the command takes it. A `-` is no
/// sign, the letters after the digits are no fraction, and `0X` is no
/// hexadecimal prefix.
#[test]
fn the_splash_image_takes_a_text_before_a_colon_that_is_no_number() {
    let texts = [
        "-1",
        "-20",
        "-0",
        "20x",
        "11abc",
        "12e1",
        "1e1",
        "2e1",
        "1 2",
        "+ 20",
        "5+",
        "0X2",
        "0x1G",
        "0xB0G",
        "0x",
        "abc",
        "",
    ];
    for text in texts {
        let source =
            format!("SplashImage, {text}:nonexistent.bmp\nFileAppend, [%ErrorLevel%], *\n");
        let report = run(&source, ahk::dialect::h1())
            .unwrap_or_else(|| panic!("{text}: the command does not load under the h1"));
        assert!(report.ok, "{text}: {:?}", report.error);
        assert_eq!(report.output, vec!["[0]".to_string()], "{text}");
    }
}

/// `Off` and `Show` in the place of the file take the box away, and the
/// whitespace in front of them is not part of the name: the note of the run
/// says that no window is shown either way, because the tree carries the
/// command for its surface.
#[test]
fn the_splash_image_says_that_no_window_is_shown() {
    for (first, note) in [
        ("Off", "the SplashImage takes the box away, and this tree shows no window."),
        ("off", "the SplashImage takes the box away, and this tree shows no window."),
        ("  Off", "the SplashImage takes the box away, and this tree shows no window."),
        ("Show", "the SplashImage takes the box away, and this tree shows no window."),
        ("2:Off", "the SplashImage takes the box away, and this tree shows no window."),
        (
            "nonexistent.bmp",
            "this tree shows no window for the SplashImage of nonexistent.bmp.",
        ),
        (
            "3:nonexistent.bmp",
            "this tree shows no window for the SplashImage of nonexistent.bmp.",
        ),
    ] {
        let source = format!("SplashImage, {first}\n");
        let report = run(&source, ahk::dialect::h1())
            .unwrap_or_else(|| panic!("{first}: the command does not load under the h1"));
        assert!(report.ok, "{first}: {:?}", report.error);
        assert_eq!(report.notes, vec![note.to_string()], "{first}");
    }
}

/// `SplashImage` works in command form in both `v1` and `h1` (`language.rs`),
/// while `h2` carries the name as a function and refuses the command form at
/// load time.
#[test]
fn the_splash_image_is_the_command_of_the_h1_and_the_function_of_the_h2() {
    assert!(ahk::h::the_builtin("splashimage", "h1").is_some());
    assert!(ahk::h::the_builtin("splashimage", "h2").is_some());
    let report_v1 = run("SplashImage, Off\n", ahk::dialect::v1()).expect("the v1 loads the command");
    assert!(report_v1.ok, "{:?}", report_v1.error);
    let report = run("SplashImage, Off\n", ahk::dialect::h1()).expect("the h1 loads the command");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        run("SplashImage, Off\n", ahk::dialect::h2()).is_none(),
        "the h2 loaded the command form of the name"
    );
}
