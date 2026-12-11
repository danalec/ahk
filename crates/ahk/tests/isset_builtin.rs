//! `IsSet` of a built-in variable, and what a `Run` that failed leaves behind.
//!
//! Every expectation of this file was measured on the official binaries of
//! v2.0.33 and of v2.1-alpha.39, run as `--headless /ErrorStdOut`, with targets
//! that cannot exist on any machine, so that the measurement itself launched
//! nothing. No hotkey is registered by any script of this file.
//!
//! The rule of `IsSet` that the binaries follow is the rule of the read: a
//! built-in variable is set when the read of it gives a value, and it is not
//! set when the read of it fails with "This variable has not been assigned a
//! value." -- the `A_ScriptDir` is set, the `A_HotIfTimeout` of a script that
//! sets no timeout is not, the `A_HotIf` of the v2.0.33 is not and the one of
//! the v2.1-alpha.39 is, and a name that is not a built-in variable at all is
//! not.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of a script live in a static, and the
/// runtime writes the defaults of its dialect when it is made. Two cases that
/// run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The reason the desktop of the tests gives for a launch that did not happen:
/// the number of the failure of the machine and the text of it, the way the
/// box writes it.
const THE_REASON: &str = "(2) The system cannot find the file specified.";

/// The text of the failure of the machine alone, with the line break that the
/// table of the system ends with.
const THE_TEXT: &str = "The system cannot find the file specified.\r\n";

/// A desktop that launches nothing.
#[derive(Debug, Default)]
struct Fake;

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
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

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

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err(THE_REASON.to_string())
    }

    fn launch_shown(
        &mut self,
        _command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        Err(THE_REASON.to_string())
    }

    fn run_and_wait_shown(
        &mut self,
        _command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        Err(THE_REASON.to_string())
    }
}

/// A script of one dialect against the fake, and the report of it.
fn run_with(source: &str, dialect: &'static dyn Dialect) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(source, dialect).expect("the script of the test loads");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The two dialects that were measured: the v2.0.33 and the v2.1-alpha.39.
fn the_dialects() -> [(&'static str, &'static dyn Dialect); 2] {
    [("v2", dialect::v2()), ("v2.1", dialect::v2_1())]
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

// ---------------------------------------------------------------------------
// `IsSet` of a built-in variable.
// ---------------------------------------------------------------------------

/// `IsSet` of a built-in variable that has a value is one.
///
/// Measured on both binaries: the `A_ScriptDir`, the `A_ScriptName`, the
/// `A_TickCount`, the `A_LastError`, the `A_Index`, the `A_LoopField` and the
/// `A_ThisFunc` are all set outside a loop and outside a function, and the
/// name is matched without regard to the case.
#[test]
fn a_builtin_variable_that_has_a_value_is_set() {
    let source = concat!(
        "FileAppend(IsSet(A_ScriptDir) \"|\" IsSet(A_ScriptName) \"|\" IsSet(A_TickCount) ",
        "\"|\" IsSet(A_LastError) \"|\" IsSet(A_Index) \"|\" IsSet(A_LoopField) ",
        "\"|\" IsSet(A_ThisFunc) \"|\" IsSet(a_scriptdir), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|1|1|1|1|1|1|1", "{name}");
    }
}

/// `IsSet` of a built-in variable that has no value is zero, and so is the
/// name that is not a built-in variable at all.
///
/// Measured on both binaries: the `A_HotIfTimeout` of a script that sets no
/// timeout, the `A_ThisHotstring` of a script that runs no hotstring, and the
/// `A_Nope` and the `A_Whatever`, which are no names of the machine, are all
/// zero -- the read of each of them fails with "This variable has not been
/// assigned a value.".
#[test]
fn a_builtin_variable_that_has_no_value_is_not_set() {
    let source = concat!(
        "FileAppend(IsSet(A_ScriptDir) \"|\" IsSet(A_HotIfTimeout) \"|\" IsSet(A_ThisHotstring) ",
        "\"|\" IsSet(A_Nope) \"|\" IsSet(A_Whatever), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|0|0|0|0", "{name}");
    }
}

/// A built-in variable whose value the machine cannot hand over is set.
///
/// Measured on both binaries: the `A_TrayMenu` of a script that has no tray
/// cannot be read -- the read of it fails -- and `IsSet` of it is one all the
/// same. The tree refuses the read of the name as well, and the answer of
/// `IsSet` is the one of the binaries.
#[test]
fn a_builtin_variable_the_machine_cannot_hand_over_is_set() {
    let source = concat!(
        "out := \"\"\n",
        "try {\n",
        "    out .= \"read=[\" A_TrayMenu \"]`n\"\n",
        "} catch as e {\n",
        "    out .= \"read=ERR`n\"\n",
        "}\n",
        "out .= \"isSet=\" IsSet(A_TrayMenu) \"`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "read=ERR\nisSet=1\n", "{name}");
    }
}

/// `A_HotIf` is not set in the v2.0.33 and is set in the v2.1-alpha.39.
///
/// Measured on the two binaries: the v2.0.33 has no value for the name at all
/// -- the read of it fails -- and the v2.1-alpha.39 reads the empty text, with
/// and without a condition in force.
#[test]
fn a_hotif_is_not_set_in_the_v2_and_is_set_in_the_v21() {
    let source = "FileAppend(IsSet(A_HotIf), \"*\")\n";
    let report = run_with(source, dialect::v2());
    assert!(report.ok, "v2: {:?}", report.error);
    assert_eq!(the_output(&report), "0", "v2");
    let report = run_with(source, dialect::v2_1());
    assert!(report.ok, "v2.1: {:?}", report.error);
    assert_eq!(the_output(&report), "1", "v2.1");
}

/// A built-in variable is set inside a function too, and a variable of the
/// script keeps the answer it had.
///
/// Measured on both binaries: inside a function the `A_ScriptDir` is set, the
/// `A_HotIfTimeout` is not, a local that has a value is set and a local that
/// has none is not.
#[test]
fn a_builtin_variable_is_set_inside_a_function() {
    let source = concat!(
        "f() {\n",
        "    local held := 1\n",
        "    return IsSet(held) \"|\" IsSet(A_ScriptDir) \"|\" IsSet(A_HotIfTimeout) ",
        "\"|\" IsSet(never)\n",
        "}\n",
        "FileAppend(f(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|1|0|0", "{name}");
    }
}

// ---------------------------------------------------------------------------
// What a `Run` that failed leaves behind.
// ---------------------------------------------------------------------------

/// A `Run` that failed leaves the number of the failure of the machine in
/// `A_LastError`, and the variable of its fourth parameter without a value.
///
/// Measured on both binaries: the `A_LastError` is 2 after the failure, and the
/// variable of the pid goes without a value -- it goes without the value it
/// had before the call too -- so that `IsSet` of it is zero and the read of it
/// fails with "This global variable has not been assigned a value.".
#[test]
fn a_failed_run_leaves_the_code_of_the_machine_and_no_pid() {
    let source = concat!(
        "out := \"\"\n",
        "pid := 5\n",
        "try {\n",
        "    Run(\"nothere.exe\", , , &pid)\n",
        "} catch as e {\n",
        "    out .= \"caught`n\"\n",
        "}\n",
        "out .= \"last=\" A_LastError \"`n\"\n",
        "out .= \"isSet=\" IsSet(pid) \"`n\"\n",
        "try {\n",
        "    out .= \"pid=[\" pid \"]`n\"\n",
        "} catch as e2 {\n",
        "    out .= \"pid=ERR \" e2.Message \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "caught\nlast=2\nisSet=0\npid=ERR This global variable has not been assigned a value.\n",
            "{name}"
        );
    }
}

/// The `Extra` of the error of a `Run` that failed is the text of the failure
/// of the machine, with the line break that the table of the system ends with
/// and no number before it.
///
/// Measured on both binaries: the `Extra` is "The system cannot find the file
/// specified." followed by the carriage return and the line feed, and the
/// number 2 is in the `A_LastError` and not in the text.
#[test]
fn the_extra_of_a_failed_run_is_the_text_of_the_machine() {
    let source = concat!(
        "try {\n",
        "    Run(\"nothere.exe\")\n",
        "} catch as e {\n",
        "    FileAppend(\"[\" e.Extra \"]\", \"*\")\n",
        "}\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), format!("[{THE_TEXT}]"), "{name}");
    }
}

/// A `RunWait` that failed leaves the same number and the same text.
///
/// Measured on both binaries: the `What` is the name of the call, the `Extra`
/// is the text of the machine and the `A_LastError` is 2.
#[test]
fn a_failed_runwait_leaves_the_code_of_the_machine_and_the_text() {
    let source = concat!(
        "out := \"\"\n",
        "try {\n",
        "    RunWait(\"nothere.exe\")\n",
        "} catch as e {\n",
        "    out .= \"what=\" e.What \"`nextra=[\" e.Extra \"]`n\"\n",
        "}\n",
        "out .= \"last=\" A_LastError \"`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("what=RunWait\nextra=[{THE_TEXT}]\nlast=2\n"),
            "{name}"
        );
    }
}

/// Outside a `try` the reason that follows "Specifically:" is the text of the
/// machine alone.
///
/// Measured on both binaries: the failure stops the script, and the reason
/// after "Specifically:" is the text of the table of the system, with no
/// number before it.
#[test]
fn the_reason_of_a_failed_run_outside_a_try_is_the_text_of_the_machine() {
    let source = "Run(\"nothere.exe\")\n";
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(!report.ok, "{name}: the script went on");
        assert_eq!(
            report.error.unwrap(),
            format!(
                "Failed attempt to launch program or document:\nAction: <nothere.exe>\nParams: <>\n     Specifically: {THE_TEXT}"
            ),
            "{name}"
        );
    }
}
