//! `IsSet` of the two short names of the files, and the pid of a `RunWait`
//! that failed.
//!
//! Every expectation of this file was measured on the official binaries of
//! v2.0.33 and of v2.1-alpha.39, run as `--headless /ErrorStdOut`, with targets
//! that cannot exist on any machine, so that the measurement itself launched
//! nothing. No hotkey is registered by any script of this file.
//!
//! The two short names of the files -- `A_LoopFileShortName` and
//! `A_LoopFileShortPath` -- are set in both binaries: the read of them is the
//! empty text before a `Loop Files` has run and the short name of the file in a
//! turn of one. The tree refuses the read of the two names on this box, and
//! the variable is there all the same.
//!
//! The `RunWait` that failed is not the `Run` that failed: the `Run` takes the
//! value of the variable of the pid away in both binaries, the `RunWait` of
//! the v2.0.33 writes the empty text into it, and the `RunWait` of the
//! v2.1-alpha.39 leaves the variable as it was.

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

/// The one file the desktop of the tests lists.
const THE_FILE: &str = "/probe/one.txt";

/// A desktop that launches nothing and lists one file.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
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

impl Files for Fake {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok("/probe".to_string())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(vec![THE_FILE.to_string()])
    }
}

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

/// The reason a script is refused, whether the load or the run refuses it.
fn the_refusal(source: &str, dialect: &'static dyn Dialect) -> String {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    match ahk::parse_with(source, dialect) {
        Err(refusal) => refusal.message,
        Ok(statements) => {
            let mut desktop = Fake;
            let report = Runtime::new(&mut desktop, Duration::from_secs(10))
                .with_dialect(dialect)
                .run(&statements);
            report.error.expect("the script is refused")
        }
    }
}

// ---------------------------------------------------------------------------
// `IsSet` of the two short names of the files.
// ---------------------------------------------------------------------------

/// `IsSet` of the two short names of the files is one outside a loop.
///
/// Measured on both binaries: before any `Loop Files` has run, the read of the
/// `A_LoopFileShortName` and of the `A_LoopFileShortPath` is the empty text,
/// and `IsSet` of each of them is one.
#[test]
fn the_short_names_of_the_files_are_set_outside_a_loop() {
    let source = concat!(
        "out := \"\"\n",
        "out .= \"shortname=\" IsSet(A_LoopFileShortName) \"`n\"\n",
        "out .= \"shortpath=\" IsSet(A_LoopFileShortPath) \"`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "shortname=1\nshortpath=1\n", "{name}");
    }
}

/// `IsSet` of the two short names of the files is one inside a `Loop Files`.
///
/// Measured on both binaries: in a turn of a `Loop Files` the read of the two
/// names is the short name and the short path of the file, and `IsSet` of each
/// of them is one. The tree refuses the read of the two names in a turn of the
/// loop, and the variable is there all the same.
#[test]
fn the_short_names_of_the_files_are_set_inside_a_loop_files() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files, \"*.txt\" {\n",
        "    out .= \"shortname=\" IsSet(A_LoopFileShortName) \"`n\"\n",
        "    out .= \"shortpath=\" IsSet(A_LoopFileShortPath) \"`n\"\n",
        "    out .= \"name=[\" A_LoopFileName \"]`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "shortname=1\nshortpath=1\nname=[one.txt]\n",
            "{name}"
        );
    }
}

/// A script can neither write the two short names nor declare a local of them.
///
/// Measured on both binaries: the load refuses a local of the name with "This
/// local variable declaration conflicts with an existing built-in variable.",
/// and the write of the name is refused with "This built-in variable cannot be
/// used as an output variable.". The tree answers the same, so the name is
/// always the built-in variable.
#[test]
fn a_script_cannot_write_the_short_names_of_the_files() {
    let written = "A_LoopFileShortName := \"x\"\n";
    for (name, dialect) in the_dialects() {
        assert_eq!(
            the_refusal(written, dialect),
            "This built-in variable cannot be used as an output variable.\n     Specifically: A_LoopFileShortName",
            "{name}"
        );
    }
    let declared = concat!(
        "f() {\n",
        "    local A_LoopFileShortName\n",
        "    return IsSet(A_LoopFileShortName)\n",
        "}\n",
    );
    for (name, dialect) in the_dialects() {
        assert_eq!(
            the_refusal(declared, dialect),
            "This local variable declaration conflicts with an existing built-in variable.\n     Specifically: A_LoopFileShortName",
            "{name}"
        );
    }
}

// ---------------------------------------------------------------------------
// The pid of a `RunWait` that failed.
// ---------------------------------------------------------------------------

/// The `RunWait` that failed in the v2.0.33 writes the empty text into the
/// variable of the pid.
///
/// Measured on the binary of v2.0.33: the variable of the pid holds the empty
/// text after the call -- it goes without the value it had before the call too
/// -- so that `IsSet` of it is one and the read of it is the empty text.
#[test]
fn a_failed_runwait_of_the_v2_writes_the_empty_text_into_the_pid() {
    let source = concat!(
        "out := \"\"\n",
        "pid := 5\n",
        "try {\n",
        "    RunWait(\"nothere.exe\", , , &pid)\n",
        "} catch as e {\n",
        "    out .= \"what=\" e.What \"`n\"\n",
        "}\n",
        "out .= \"isSet=\" IsSet(pid) \"`n\"\n",
        "out .= \"pid=[\" pid \"]`n\"\n",
        "try {\n",
        "    RunWait(\"nothere.exe\", , , &other)\n",
        "} catch as e2 {\n",
        "    out .= \"what2=\" e2.What \"`n\"\n",
        "}\n",
        "out .= \"isSet2=\" IsSet(other) \"`n\"\n",
        "out .= \"other=[\" other \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    let report = run_with(source, dialect::v2());
    assert!(report.ok, "v2: {:?}", report.error);
    assert_eq!(
        the_output(&report),
        "what=RunWait\nisSet=1\npid=[]\nwhat2=RunWait\nisSet2=1\nother=[]\n",
        "v2"
    );
}

/// The `RunWait` that failed in the v2.1-alpha.39 leaves the variable of the
/// pid as it was.
///
/// Measured on the binary of v2.1-alpha.39: a variable of the pid that had a
/// value keeps it -- `IsSet` is one and the read is the value it had -- and a
/// variable that had none has none after the call -- `IsSet` is zero and the
/// read of it fails with "This global variable has not been assigned a
/// value.".
#[test]
fn a_failed_runwait_of_the_v21_leaves_the_pid_as_it_was() {
    let source = concat!(
        "out := \"\"\n",
        "pid := 5\n",
        "try {\n",
        "    RunWait(\"nothere.exe\", , , &pid)\n",
        "} catch as e {\n",
        "    out .= \"what=\" e.What \"`n\"\n",
        "}\n",
        "out .= \"isSet=\" IsSet(pid) \"`n\"\n",
        "out .= \"pid=[\" pid \"]`n\"\n",
        "try {\n",
        "    RunWait(\"nothere.exe\", , , &other)\n",
        "} catch as e2 {\n",
        "    out .= \"what2=\" e2.What \"`n\"\n",
        "}\n",
        "out .= \"isSet2=\" IsSet(other) \"`n\"\n",
        "try {\n",
        "    out .= \"other=[\" other \"]`n\"\n",
        "} catch as e3 {\n",
        "    out .= \"other=ERR \" e3.Message \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    let report = run_with(source, dialect::v2_1());
    assert!(report.ok, "v2.1: {:?}", report.error);
    assert_eq!(
        the_output(&report),
        concat!(
            "what=RunWait\nisSet=1\npid=[5]\nwhat2=RunWait\nisSet2=0\n",
            "other=ERR This global variable has not been assigned a value.\n"
        ),
        "v2.1"
    );
}

/// The `Run` that failed takes the value of the variable of the pid away in
/// both binaries.
///
/// Measured on both binaries: the variable of the pid goes without a value --
/// it goes without the value it had before the call too -- so that `IsSet` of
/// it is zero and the read of it fails. The `RunWait` of the v2.0.33 is not
/// this one.
#[test]
fn a_failed_run_takes_the_pid_away_in_both_dialects() {
    let source = concat!(
        "out := \"\"\n",
        "pid := 5\n",
        "try {\n",
        "    Run(\"nothere.exe\", , , &pid)\n",
        "} catch as e {\n",
        "    out .= \"what=\" e.What \"`n\"\n",
        "}\n",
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
            concat!(
                "what=Run\nisSet=0\n",
                "pid=ERR This global variable has not been assigned a value.\n"
            ),
            "{name}"
        );
    }
}
