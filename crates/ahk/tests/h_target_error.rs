//! The `#TargetWindowError` and the `#TargetControlError` of the AHK_H,
//! against a fake desktop whose windows are the ones the test names.
//!
//! The semantics are the ones of the binary of the v2-H, measured through
//! its headless build: both flags are on until a directive turns one off;
//! `On` and `1` turn it on -- the case of the word does not matter -- and
//! any other word, a second word and no word at all turn it off; the flag of
//! the window does not govern the failure of a control and the flag of the
//! control does not govern the failure of a window; and a command that
//! finds no target while its flag is off answers the empty text and leaves
//! the variables of its parameters alone. The fork reads every directive of
//! the file when it loads the script, and the last directive of each kind
//! governs the whole script: the directive that runs writes nothing.

use ahk::desktop::{
    Clipboard, Com, ControlAnswer, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native,
    Network, Pictures, Pointer, Processes, Screen, Sound, Timers, WindowInfo, Windows,
    WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop whose session has the windows the test names, and whose
/// windows have no control of the name a script asks for.
#[derive(Debug, Default)]
struct Fake {
    /// The titles of the windows of the session.
    windows: Vec<String>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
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

impl WindowsRead for Fake {
    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        Ok(self
            .windows
            .iter()
            .enumerate()
            .map(|(index, title)| WindowInfo {
                id: index as i64 + 1,
                title: title.clone(),
                ..WindowInfo::default()
            })
            .collect())
    }

    /// The window is there and the control is not in it.
    fn control_text(&mut self, _control: &str, _title: &str) -> Result<ControlAnswer, String> {
        Ok(ControlAnswer::NoSuchControl)
    }

    /// No window of the session has the title the call names.
    fn window_geometry(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        Ok(None)
    }
}

/// Run a script of the dialect against the desktop, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect, desktop: &mut Fake) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    Some(
        Runtime::new(desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The output line of the report: the script of a test writes one text with
/// a linefeed after every answer, and the report keeps it as one piece.
fn line(report: &Report, index: usize) -> String {
    report
        .output
        .join("")
        .lines()
        .nth(index)
        .unwrap_or_default()
        .to_string()
}

/// The four questions of the tests: a window that is not there, an act on
/// it, a control of a window that is not there and a control of a window
/// that is there.
fn the_questions() -> &'static str {
    "\
out := \"\"\n\
try {\n\
    t := WinGetTitle(\"no such window\")\n\
    out .= \"title: <\" t \">`n\"\n\
} catch as e {\n\
    out .= \"title: \" e.Message \"`n\"\n\
}\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"activate: no error`n\"\n\
} catch as e {\n\
    out .= \"activate: \" e.Message \"`n\"\n\
}\n\
try {\n\
    c := ControlGetText(\"no such control\", \"no such window\")\n\
    out .= \"control-window: <\" c \">`n\"\n\
} catch as e {\n\
    out .= \"control-window: \" e.Message \"`n\"\n\
}\n\
try {\n\
    c := ControlGetText(\"no such control\", \"the window\")\n\
    out .= \"control: <\" c \">`n\"\n\
} catch as e {\n\
    out .= \"control: \" e.Message \"`n\"\n\
}\n\
FileAppend(out, \"*\")\n"
}

/// The desktop of the questions: one window, whose title is "the window".
fn a_desktop_with_a_window() -> Fake {
    Fake {
        windows: vec!["the window".to_string()],
    }
}

#[test]
fn a_command_that_finds_no_target_throws_until_a_directive_turns_it_off() {
    let mut desktop = a_desktop_with_a_window();
    let report = run(the_questions(), ahk::dialect::h2(), &mut desktop).expect("it loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "title: Target window not found.");
    assert_eq!(line(&report, 1), "activate: Target window not found.");
    assert_eq!(line(&report, 2), "control-window: Target window not found.");
    assert_eq!(line(&report, 3), "control: Target control not found.");
}

#[test]
fn the_directive_of_the_window_turns_the_failure_of_a_window_off() {
    // The flag of the window governs every failure of a window, the one of
    // a command of a control included, and the failure of a control is the
    // flag of the control.
    let source = format!("#TargetWindowError\n{}", the_questions());
    let mut desktop = a_desktop_with_a_window();
    let report = run(&source, ahk::dialect::h2(), &mut desktop).expect("it loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "title: <>");
    assert_eq!(line(&report, 1), "activate: no error");
    assert_eq!(line(&report, 2), "control-window: <>");
    assert_eq!(line(&report, 3), "control: Target control not found.");
}

#[test]
fn the_directive_of_the_control_turns_the_failure_of_a_control_off() {
    let source = format!("#TargetControlError\n{}", the_questions());
    let mut desktop = a_desktop_with_a_window();
    let report = run(&source, ahk::dialect::h2(), &mut desktop).expect("it loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "title: Target window not found.");
    assert_eq!(line(&report, 1), "activate: Target window not found.");
    assert_eq!(line(&report, 2), "control-window: Target window not found.");
    assert_eq!(line(&report, 3), "control: <>");
}

#[test]
fn the_words_of_the_directive() {
    // `On` and `1` turn the flag on -- the case of the word does not matter
    // -- and any other word, a second word and no word at all turn it off.
    //
    // Every word is measured in a script of its own: the last directive of
    // the file is the one that governs the whole script.
    for (word, expected) in [
        ("On", "throws"),
        ("on", "throws"),
        ("1", "throws"),
        ("Off", "no error"),
        ("0", "no error"),
        ("True", "no error"),
        ("Maybe", "no error"),
        ("On Off", "no error"),
        ("", "no error"),
    ] {
        let source = format!(
            "#TargetWindowError {word}\nout := \"\"\ntry {{\n    WinActivate(\"no such window\")\n    out .= \"no error`n\"\n}} catch as e {{\n    out .= \"throws`n\"\n}}\nFileAppend(out, \"*\")\n"
        );
        let mut desktop = Fake::default();
        let report = run(&source, ahk::dialect::h2(), &mut desktop).expect("it loads");
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), expected, "the word is {word:?}");
    }
}

/// The directives of the main code are read when the script loads, and the
/// last one of them governs the whole script.
///
/// Measured on the binary of the v2-H: the directive that runs writes
/// nothing, so the command that comes before the directive that turns the
/// flag off throws as well. The three commands throw, because the last
/// directive of the file is the `On`.
///
/// The rest of the rule -- a directive of the body of a function that is
/// never called, of a body that comes after the main code and of a block
/// that never runs -- is pinned in `target_directives.rs`.
#[test]
fn the_last_directive_of_the_script_governs_every_command() {
    let source = "\
out := \"\"\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"before: no error`n\"\n\
} catch as e {\n\
    out .= \"before: throws`n\"\n\
}\n\
#TargetWindowError\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"after: no error`n\"\n\
} catch as e {\n\
    out .= \"after: throws`n\"\n\
}\n\
#TargetWindowError On\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"again: no error`n\"\n\
} catch as e {\n\
    out .= \"again: throws`n\"\n\
}\n\
FileAppend(out, \"*\")\n";
    let mut desktop = Fake::default();
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("it loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "before: throws");
    assert_eq!(line(&report, 1), "after: throws");
    assert_eq!(line(&report, 2), "again: throws");
}

#[test]
fn a_command_that_found_nothing_leaves_its_variables_alone() {
    // Measured on the binary of the v2-H: `WinGetPos` with the flag off
    // answers nothing and leaves its four variables without a value, and
    // the read of one of them is the failure of a variable that has no
    // value. The words of that failure are the ones of the v2 the tree
    // carries, which names the kind of the variable.
    let source = "\
#TargetWindowError\n\
out := \"\"\n\
WinGetPos(&x, &y, &w, &h, \"no such window\")\n\
try {\n\
    out .= \"x=\" x \"`n\"\n\
} catch as e {\n\
    out .= \"x: \" e.Message \"`n\"\n\
}\n\
FileAppend(out, \"*\")\n";
    let mut desktop = Fake::default();
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("it loads");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        line(&report, 0).ends_with("has not been assigned a value."),
        "{:?}",
        report.output
    );
}

#[test]
fn the_directives_are_not_names_of_the_other_dialects() {
    for dialect in [ahk::dialect::v2(), ahk::dialect::h1()] {
        assert!(
            run("#TargetWindowError\n", dialect, &mut Fake::default()).is_none(),
            "the v2 and the h1 see the directive of the h2"
        );
        assert!(
            run("#TargetControlError\n", dialect, &mut Fake::default()).is_none(),
            "the v2 and the h1 see the directive of the h2"
        );
    }
}
