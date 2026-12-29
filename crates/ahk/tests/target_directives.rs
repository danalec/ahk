//! The `#TargetWindowError` and the `#TargetControlError` of the AHK_H when
//! the script writes more than one of them.
//!
//! Every expectation of this file was measured on the binary of the v2-H, run
//! headless (`--headless /ErrorStdOut`) on scripts whose targets cannot exist
//! on any machine, so that the measurement itself launched nothing.
//!
//! The fork reads every directive of the file when it loads the script, and
//! the last directive of each kind governs the whole script: a directive in
//! the body of a function that is never called governs, a directive in a body
//! that comes after the main code governs as well, and a directive in a block
//! that never runs -- the body of an `if 0`, the body of a `loop 0`, a case
//! of a `switch` that does not match -- governs too. The directive that runs
//! writes nothing: the flag is the one of the load.
//!
//! The two flags are independent: the last directive of the window says what
//! a command that finds no window does -- a command of a control that finds
//! no window included -- and the last directive of the control says what a
//! command that finds a window and no control does.

use ahk::desktop::{
    Clipboard, Com, ControlAnswer, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native,
    Network, Pictures, Pointer, Processes, Screen, Sound, Timers, WindowInfo, Windows,
    WindowsChange, WindowsRead,
};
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
}

/// Run a script of the h2 against a desktop without any window, and answer
/// the report.
fn run(source: &str) -> Report {
    let dialect = ahk::dialect::h2();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    Runtime::new(&mut Fake::default(), Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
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

/// The source of a script whose body is `body`: the body answers what a
/// `WinActivate` of a window that is not there does, under the flag that the
/// directives of the body ask for.
fn the_source(body: &str) -> String {
    format!(
        "out := \"\"\n{body}\ntry {{\n    WinActivate(\"no such window\")\n    out .= \"no error`n\"\n}} catch as e {{\n    out .= \"throws`n\"\n}}\nFileAppend(out, \"*\")\n"
    )
}

/// The answers of the report: `throws` or `no error`, one for every
/// `WinActivate` of the script.
fn the_answers(report: &Report) -> Vec<String> {
    let text = report.output.join("");
    text.lines().map(|line| line.to_string()).collect()
}

// ---------------------------------------------------------------------------
// The last directive of each kind governs the whole script.
// ---------------------------------------------------------------------------

/// A directive of the body of a function that comes before the main code
/// governs the main code.
#[test]
fn a_directive_of_a_body_before_the_code_governs() {
    let source = the_source("f() {\n    #TargetWindowError\n}\nf()");
    let report = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "no error");
}

/// A directive of the body of a function that is never called governs.
#[test]
fn a_directive_of_a_body_that_is_never_called_governs() {
    let source = the_source("f() {\n    #TargetWindowError\n}");
    let report = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "no error");
}

/// The last directive of two bodies governs: the first body turns the flag
/// off and the second one turns it on, and the command throws.
#[test]
fn the_last_directive_of_two_bodies_governs() {
    let source =
        the_source("f() {\n    #TargetWindowError Off\n}\ng() {\n    #TargetWindowError On\n}\nf()\ng()");
    let report = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "throws");
}

/// A directive of a body that comes after the main code governs the main
/// code that was written before it.
#[test]
fn a_directive_of_a_body_after_the_main_code_governs() {
    let source = "\
out := \"\"\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"no error`n\"\n\
} catch as e {\n\
    out .= \"throws`n\"\n\
}\n\
f() {\n\
    #TargetWindowError\n\
}\n\
FileAppend(out, \"*\")\n";
    let report = run(source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "no error");
}

/// The directives of the main code are read when the script loads too: the
/// last one governs every command, the ones that come before it included.
#[test]
fn the_last_directive_of_the_main_code_governs_every_command() {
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
    let report = run(source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_answers(&report), ["before: throws", "after: throws", "again: throws"]);
}

/// A directive that turns the flag off governs a directive that turns it on,
/// wherever the two are written.
#[test]
fn the_last_directive_of_the_file_governs() {
    for body in [
        "#TargetWindowError Off\n#TargetWindowError On",
        "#TargetWindowError On\n#TargetWindowError Off",
        "f() {\n    #TargetWindowError Off\n}\n#TargetWindowError On",
        "#TargetWindowError Off\nf() {\n    #TargetWindowError On\n}",
    ] {
        let source = the_source(body);
        let report = run(&source);
        assert!(report.ok, "{:?}", report.error);
        let expected = if body.ends_with("Off") {
            "no error"
        } else {
            "throws"
        };
        assert_eq!(line(&report, 0), expected, "the body is {body}");
    }
}

// ---------------------------------------------------------------------------
// The bodies that the fork reads.
// ---------------------------------------------------------------------------

/// A directive of a block that never runs governs: the body of an `if` whose
/// condition is false, the body of a `loop` that takes no turn, and a case of
/// a `switch` that does not match.
#[test]
fn a_directive_of_a_block_that_never_runs_governs() {
    for body in [
        "if 0 {\n    #TargetWindowError\n}",
        "if (0) {\n    #TargetWindowError\n}",
        "loop 0 {\n    #TargetWindowError\n}",
        "while 0 {\n    #TargetWindowError\n}",
        "switch 1 {\n    case 2:\n        #TargetWindowError\n}",
        "if 0 {\n} else if 0 {\n    #TargetWindowError\n}",
        "loop 1 {\n    if 0 {\n        #TargetWindowError\n    }\n}",
    ] {
        let source = the_source(body);
        let report = run(&source);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), "no error", "the body is {body}");
    }
}

/// A directive of the body of a method, of a function that a function holds
/// and of a `try` that throws governs.
#[test]
fn a_directive_of_a_method_or_of_a_nested_function_governs() {
    for body in [
        "class C {\n    m() {\n        #TargetWindowError\n    }\n}",
        "f() {\n    g() {\n        #TargetWindowError\n    }\n}",
        "f() {\n    if 0 {\n        #TargetWindowError\n    }\n}",
        "try {\n    #TargetWindowError\n} catch as e {\n}",
        "f() {\n    try {\n        #TargetWindowError\n    }\n}",
    ] {
        let source = the_source(body);
        let report = run(&source);
        assert!(report.ok, "the body is {body}: {:?}", report.error);
        assert_eq!(line(&report, 0), "no error", "the body is {body}");
    }
}

/// Two directives of the same body: the last one governs.
#[test]
fn the_last_directive_of_a_body_governs() {
    let source = the_source("f() {\n    #TargetWindowError Off\n    #TargetWindowError On\n}\nf()");
    let report = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "throws");
}

// ---------------------------------------------------------------------------
// The two flags are independent.
// ---------------------------------------------------------------------------

/// The last directive of the window says what a command that finds no window
/// does, and the last directive of the control says what a command that finds
/// a window and no control does.
///
/// The window of the desktop is `the window`, and it has no control of the
/// name the script asks for.
#[test]
fn the_two_flags_are_independent() {
    let source = "\
out := \"\"\n\
f() {\n\
    #TargetWindowError\n\
}\n\
g() {\n\
    #TargetControlError On\n\
}\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"window: no error`n\"\n\
} catch as e {\n\
    out .= \"window: throws`n\"\n\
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
FileAppend(out, \"*\")\n";
    let dialect = ahk::dialect::h2();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut desktop = Fake {
        windows: vec!["the window".to_string()],
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_answers(&report),
        [
            "window: no error",
            "control-window: <>",
            "control: Target control not found.",
        ]
    );
}

/// The directive of the window does not govern the failure of a control of a
/// window that is there, and the directive of the control does not govern the
/// failure of a window.
#[test]
fn the_directive_of_one_kind_does_not_govern_the_other() {
    let source = "\
out := \"\"\n\
#TargetWindowError On\n\
#TargetControlError\n\
try {\n\
    WinActivate(\"no such window\")\n\
    out .= \"window: no error`n\"\n\
} catch as e {\n\
    out .= \"window: throws`n\"\n\
}\n\
try {\n\
    c := ControlGetText(\"no such control\", \"the window\")\n\
    out .= \"control: <\" c \">`n\"\n\
} catch as e {\n\
    out .= \"control: \" e.Message \"`n\"\n\
}\n\
FileAppend(out, \"*\")\n";
    let dialect = ahk::dialect::h2();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut desktop = Fake {
        windows: vec!["the window".to_string()],
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_answers(&report), ["window: throws", "control: <>"]);
}

// ---------------------------------------------------------------------------
// The words of the directive, when the directive is the last of the file.
// ---------------------------------------------------------------------------

/// `On` and `1` turn the flag on -- the case of the word does not matter --
/// and any other word, a second word and no word at all turn it off.
///
/// Every word is measured in a script of its own: the last directive of the
/// file is the one that governs.
#[test]
fn the_words_of_the_directive() {
    for (word, expected) in [
        ("On", "throws"),
        ("on", "throws"),
        ("ON", "throws"),
        ("1", "throws"),
        ("Off", "no error"),
        ("0", "no error"),
        ("True", "no error"),
        ("Maybe", "no error"),
        ("On Off", "no error"),
        ("", "no error"),
    ] {
        let source = the_source(&format!("#TargetWindowError {word}"));
        let report = run(&source);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(line(&report, 0), expected, "the word is {word:?}");
    }
}
