//! The failure of the `Run` and of the `RunWait` of the v2, against a desktop
//! that cannot launch anything.
//!
//! Measured on the headless binaries of v2.0.33 and of v2.1-alpha.39, run as
//! `--headless /ErrorStdOut`, with targets that cannot exist on any machine --
//! `nothere`, `C:\no such dir\app.exe` and `Z:\no-such-program.exe` -- so that
//! the measurement itself launched nothing.
//!
//! Inside a `try` the failure is an error object: the `What` is the name of
//! the call, the `Message` is "Failed attempt to launch program or document:"
//! with the action and the params between angle brackets on the lines under
//! it, and the `Extra` is the reason that the machine gave. Outside a `try`
//! the failure stops the script, and the reason follows "Specifically:".
//!
//! The split of the target is the one the binaries make: a target that begins
//! with a quote is the action up to the quote that closes it and the text
//! after it is the params; a target that does not is the action up to the end
//! of the first word that holds a point, and a target that holds no such word
//! is the action with no params.
//!
//! The v2 writes no `ErrorLevel`: measured on both binaries, the read of a
//! variable of that name is the warning of a variable that was never assigned.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The reason the desktop of the tests gives for a launch that did not happen.
const THE_REASON: &str = "the machine did not start the program";

/// The pid and the code of the exit of a launch that the fake starts.
type TheAnswer = (u32, i32);

/// A desktop whose processes answer what the test asks for: a launch that
/// starts, or a launch that fails with the reason of the machine.
struct Fake {
    /// What a launch answers, and `None` when the machine cannot launch.
    answer: Option<TheAnswer>,
    /// The targets the fake was asked to launch, in the order of the calls.
    asked: RefCell<Vec<String>>,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Machine for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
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
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no pixel".into())
    }
}

impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }

    fn launch_shown(
        &mut self,
        command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        self.asked.borrow_mut().push(command.to_string());
        match self.answer {
            Some((pid, _)) => Ok(pid),
            None => Err(THE_REASON.to_string()),
        }
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.asked.borrow_mut().push(command.to_string());
        match self.answer {
            Some((pid, code)) => Ok((pid, code, String::new(), String::new())),
            None => Err(THE_REASON.to_string()),
        }
    }
}

/// Run a script of the dialect against the fake, and answer the report and
/// the targets the fake was asked to launch.
fn run(
    source: &str,
    dialect: &'static dyn Dialect,
    answer: Option<TheAnswer>,
) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(source, dialect).expect("the script of the test parses");
    let mut desktop = Fake {
        answer,
        asked: RefCell::new(Vec::new()),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect)
        .run(&statements);
    let asked = desktop.asked.borrow().clone();
    (report, asked)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The two dialects that were measured: the v2.0.33 and the v2.1-alpha.39.
fn the_dialects() -> [(&'static str, &'static dyn Dialect); 2] {
    [("v2", dialect::v2()), ("v2.1", dialect::v2_1())]
}

/// The script that asks for a launch inside a `try` and writes the four
/// properties of the error it caught.
fn the_script_of_a_try(call: &str) -> String {
    format!(
        "out := \"\"\n\
         try {{\n\
         \x20   {call}\n\
         }} catch as e {{\n\
         \x20   out .= \"What=\" e.What \"`nMessage=\" e.Message \"`nExtra=\" e.Extra \"`nLine=\" e.Line \"`n\"\n\
         }}\n\
         FileAppend(out, \"*\")\n"
    )
}

/// The failure of the `Run` and of the `RunWait` throws inside a `try`.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the `What` is the
/// name of the call, the `Message` is the failure with the action and the
/// params, the `Extra` is the reason that the machine gave and the `Line` is
/// the line of the call.
#[test]
fn the_failure_of_a_run_throws_inside_a_try() {
    for (name, dialect) in the_dialects() {
        for (call, what) in [
            ("Run(\"nothere arg1\")", "Run"),
            ("RunWait(\"nothere arg1\")", "RunWait"),
        ] {
            let (report, _asked) = run(&the_script_of_a_try(call), dialect, None);
            assert!(report.ok, "{name} {call}: {:?}", report.error);
            assert_eq!(
                the_output(&report),
                format!(
                    "What={what}\nMessage=Failed attempt to launch program or document:\nAction: <nothere arg1>\nParams: <>\nExtra={THE_REASON}\nLine=3\n"
                ),
                "{name} {call}"
            );
        }
    }
}

/// The `Message` of a launch that failed names the action and the params.
///
/// Measured on both binaries, with the targets of the table of the module:
/// the quoted target is the action up to the quote that closes it, the target
/// that is not quoted is the action up to the end of the first word that holds
/// a point, and a target that holds no such word is the action with no params.
#[test]
fn the_message_of_a_run_names_the_action_and_the_params() {
    // The quote of the target is written with `Chr(34)`, so that the script
    // of the test needs no escape of its own.
    let quote = "Chr(34)";
    for (name, dialect) in the_dialects() {
        for (target, action, params) in [
            ("nothere arg1", "nothere arg1", ""),
            ("nothere", "nothere", ""),
            ("nothere.exe arg1", "nothere.exe", "arg1"),
            (
                "C:\\no such dir\\app.exe arg1",
                "C:\\no such dir\\app.exe",
                "arg1",
            ),
            (
                "Z:\\no-such-program.exe arg1 arg2",
                "Z:\\no-such-program.exe",
                "arg1 arg2",
            ),
        ] {
            let script = format!(
                "out := \"\"\n\
                 try {{\n\
                 \x20   Run(\"{target}\")\n\
                 }} catch as e {{\n\
                 \x20   out .= e.Message\n\
                 }}\n\
                 FileAppend(out, \"*\")\n"
            );
            let (report, asked) = run(&script, dialect, None);
            assert!(report.ok, "{name} {target}: {:?}", report.error);
            assert_eq!(asked, vec![target.to_string()], "{name} {target}");
            assert_eq!(
                the_output(&report),
                format!(
                    "Failed attempt to launch program or document:\nAction: <{action}>\nParams: <{params}>"
                ),
                "{name} {target}"
            );
        }
        // The target that begins with a quote: the action is the text up to
        // the quote that closes it, and the params are the text after it.
        let script = format!(
            "out := \"\"\n\
             q := {quote}\n\
             t := q . \"C:\\no such dir\\app.exe\" . q . \" arg1\"\n\
             try {{\n\
             \x20   Run(t)\n\
             }} catch as e {{\n\
             \x20   out .= e.Message\n\
             }}\n\
             FileAppend(out, \"*\")\n"
        );
        let (report, _asked) = run(&script, dialect, None);
        assert!(report.ok, "{name} quoted: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "Failed attempt to launch program or document:\nAction: <C:\\no such dir\\app.exe>\nParams: <arg1>",
            "{name} quoted"
        );
    }
}

/// Outside a `try` the failure of a launch stops the script.
///
/// Measured on both binaries: the lines before it ran, the lines after it did
/// not, and the error is the message of the failure with the reason that the
/// machine gave after "Specifically:".
#[test]
fn the_failure_of_a_run_outside_a_try_stops_the_script() {
    for (name, dialect) in the_dialects() {
        for call in ["Run(\"nothere arg1\")", "RunWait(\"nothere arg1\")"] {
            let script = format!(
                "FileAppend(\"before`n\", \"*\")\n\
                 {call}\n\
                 FileAppend(\"after`n\", \"*\")\n"
            );
            let (report, _asked) = run(&script, dialect, None);
            assert!(!report.ok, "{name} {call}: the script went on");
            assert_eq!(the_output(&report), "before\n", "{name} {call}");
            assert_eq!(
                report.error.unwrap(),
                format!(
                    "Failed attempt to launch program or document:\nAction: <nothere arg1>\nParams: <>\n     Specifically: {THE_REASON}"
                ),
                "{name} {call}"
            );
        }
    }
}

/// A launch that starts is untouched: the `Run` writes the pid of the process
/// into the variable of its fourth parameter and the `RunWait` answers the
/// code of the exit.
#[test]
fn a_launch_that_starts_answers_the_pid_and_the_code() {
    for (name, dialect) in the_dialects() {
        let script = "pid := 0\n\
                      Run(\"nothere arg1\", , , &pid)\n\
                      code := RunWait(\"nothere arg1\")\n\
                      FileAppend(\"pid=\" pid \" code=\" code, \"*\")\n";
        let (report, asked) = run(script, dialect, Some((4242, 7)));
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "pid=4242 code=7", "{name}");
        assert_eq!(
            asked,
            vec!["nothere arg1".to_string(), "nothere arg1".to_string()],
            "{name}"
        );
    }
}
