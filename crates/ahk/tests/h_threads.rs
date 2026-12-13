//! The threads of the AHK_H (the phase H5): a script of the tree starts a
//! thread of the AHK_H in its own process, the object that controls it
//! answers what the fork answers, and the report of the run carries the
//! `threads` array of the decision D4.
//!
//! **What was measured** (2026-12-06, on the two releases of the fork,
//! through `scripts/h5-threads-probes/launcher.py`, which runs the binary
//! on a desktop that is not the interactive one; every run of that round
//! answered `violations=0`):
//!
//! - the release of the v1-H (`ahkdll-v1-release/x64w/AutoHotkey.exe`)
//!   answers `AhkThread` and `AhkExported` as functions of a script without
//!   `#Include` -- the library is in the resources of the executable -- and
//!   refuses `NewThread` and `ThreadObj` at the load (the probe wrote no
//!   line at all and the process was killed at the timeout);
//! - the release of the v2-H (`ahkdll-v2-release/x64w/AutoHotkey.exe`)
//!   reads `AhkThread`, `AhkExported` and `CriticalSection` as variables
//!   that were never assigned ("Variable not found.") and answers
//!   `NewThread`, `ThreadObj` and `ObjShare` as functions of the script --
//!   the library is loaded when the name is called;
//! - the object of a thread of the v1-H carries twenty members --
//!   `_ahkFunction`, `_ahkPostFunction`, `addFile`, `addScript`, `ahkassign`,
//!   `ahkdll`, `ahkExec`, `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel`,
//!   `ahkFunction`, `ahkgetvar`, `ahkIsUnicode`, `ahkLabel`, `ahkPause`,
//!   `ahkPostFunction`, `ahkReady`, `ahkReload`, `ahkTerminate` and
//!   `ahktextdll` -- and `hThread`, which is a handle and not the id of the
//!   thread of the machine;
//! - the object of a thread of the v2-H carries fourteen members --
//!   `_ahkFunction`, `_ahkPostFunction`, `addScript`, `ahkassign`, `ahkExec`,
//!   `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel`, `ahkFunction`,
//!   `ahkgetvar`, `ahkLabel`, `ahkPause`, `ahkPostFunction` and `ahkReady` --
//!   and `ahkterminate`, a bound function, and `ThreadID`;
//! - `ahkReady` answers 1 while the thread runs and 0 once it is dead;
//!   `ahkTerminate(0)` answers 0 and then `ahkReady` is 0; `ahkIsUnicode()`
//!   answers 1;
//! - `ahkgetvar` reads a built-in variable of the thread under the v1-H
//!   (`A_AhkVersion` answered `1.1.37.02`) and answers the empty text for a
//!   variable with no value, for a name that is not the name of a variable
//!   and for the pointer of a built-in variable; under the v2-H the
//!   built-in variables answer the empty text (`A_ThreadID`,
//!   `A_MainThreadID`, `A_ScriptName`, `A_ScriptFullPath`, `A_ScriptHwnd`);
//!   with the pointer asked it answers an address otherwise;
//! - `ahkassign` answers 0 (`1abc` too) and -1 for a built-in variable; on
//!   a live thread of the v2-H it **hangs the caller**, which the tree does
//!   not do;
//! - `ahkLabel` runs the label at once with `0` and answers 1, and answers
//!   1 without running it with `1`; `ahkFindFunc` and `ahkFindLabel` answer
//!   an address and 0 for a name that is not there;
//! - `addScript` with `1` answers an address and the thread reads the
//!   global it added; `ahkExec` answers 1 and the thread reads the global;
//! - `ahkPause("0")` and `ahkPause("")` answer 0, and `ahkPause("1")` and
//!   `ahkPause("On")` suspend the thread of the script, which never answers;
//! - the parameters of a thread of the v1-H arrive as `%1%` .. `%n%`, with
//!   `%0%` as their count;
//! - two threads are two modules with no shared globals, and the end of one
//!   does not touch the other;
//! - a thread whose script does not load answers the id 0 under the v2-H,
//!   and the exports of an object whose thread never started throw an access
//!   violation in the caller -- the tree refuses them with the reason;
//!   `ahkterminate` of the v2-H answers 1.
//!
//! **What the tree answers that the fork does not:** the object of a thread
//! is the control object of the tree, whose members answer as methods; the
//! fork carries them as objects of a `DynaCall` and a bound function, and
//! the tree has no native definition of an export to make one of them.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::h::threads::live::{TheScript, TheThread, read_a_global, write_a_global};
use ahk::report::the_report;
use ahk::runtime::{Report, Runtime, Value};
use std::sync::Arc;
use std::time::Duration;

/// The script the threads of these cases run: it stays alive, it has a
/// global, a function and a label, and it writes what it was given.
const THE_SCRIPT_OF_THE_THREAD: &str = "#Persistent\n\
zz := 5\n\
ran := 0\n\
FileAppend, thread: 0=[%0%] 1=[%1%] 2=[%2%]`n, *\n\
f(a, b) {\n\
    return a \"|\" b\n\
}\n\
mylabel:\n\
ran := ran + 1\n\
FileAppend, thread: the label ran`n, *\n\
return\n";

/// A desktop that does nothing and opens nothing: the members of the object
/// of a thread ask it for no window, and the file a thread runs is the
/// script above.
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
    /// The file a thread of the tests runs.
    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        if path == "thread.ahk" {
            Ok(THE_SCRIPT_OF_THE_THREAD
                .lines()
                .map(|line| line.to_string())
                .collect())
        } else {
            Err(format!("there is no file {path}"))
        }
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
    /// The identity of the thread the desktop was made on.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(the_id_of_this_thread())
    }

    /// The identity of the thread that loaded the script.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        Ok(*THE_MAIN_THREAD_ID.get_or_init(the_id_of_this_thread))
    }

    /// A thread of the AHK_H: a thread of the machine with a desktop of its
    /// own, the way the box starts one. The record is kept in the list of
    /// the test that asked for it, so that a case can read what the thread
    /// of a run answers after the run ended.
    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: Arc<TheThread>,
        script: TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        let number = thread.number;
        THE_RECORDS_OF_THIS_TEST.with(|records| records.borrow_mut().push(thread.clone()));
        std::thread::Builder::new()
            .name(format!("ahk-h-thread-{number}"))
            .spawn(move || {
                let mut desktop = Fake;
                ahk::h::threads::live::run_the_thread(&mut desktop, thread, script, dialect);
            })
            .map_err(|error| error.to_string())?;
        Ok(())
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
        Ok("#000000".into())
    }
}

impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}

impl WindowsChange for Fake {
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// The number of the next thread of the machine the tests see.
static THE_NEXT_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1000);

thread_local! {
    /// The records of the threads the runs of this test asked the desktop
    /// for, in the order they were asked for.
    static THE_RECORDS_OF_THIS_TEST: std::cell::RefCell<Vec<Arc<TheThread>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The record of the last thread a run of this test asked the desktop for.
fn the_last_record() -> Arc<TheThread> {
    THE_RECORDS_OF_THIS_TEST
        .with(|records| records.borrow().last().cloned())
        .expect("a run of this test asked the desktop for a thread")
}

/// The id of the main thread of the next thread a case starts itself.
static THE_NEXT_MAIN_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(9000);

/// Start a thread of the AHK_H the way a script does and answer its record:
/// the case asks it things while it runs, which a run that ended cannot do
/// (the threads of a run are asked to stop when it ends).
fn start_a_thread_of_the_test(text: &str, dialect: &'static str) -> Arc<TheThread> {
    let globals: ahk::desktop::SharedGlobals = std::sync::Arc::new(std::sync::Mutex::new(
        std::collections::BTreeMap::new(),
    ));
    let main = TheThread::the_main(
        globals,
        THE_NEXT_MAIN_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
    );
    let thread = TheThread::a_new_one(&main, "The Title".to_string());
    let script = TheScript {
        text: text.to_string(),
        is_file: false,
        args: Vec::new(),
        title: "The Title".to_string(),
    };
    let mut desktop = Fake;
    desktop
        .start_a_thread_of_the_ahk_h(thread.clone(), script, dialect)
        .expect("the desktop of the test starts a thread");
    thread
}

/// The identity of the thread that loaded the script of a test.
static THE_MAIN_THREAD_ID: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

/// The identity of the thread of the machine this call runs on: every
/// thread of the machine answers a number of its own.
fn the_id_of_this_thread() -> i64 {
    thread_local! {
        static THE_ID: i64 = THE_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    THE_ID.with(|id| *id)
}

/// Run a script of the dialect, and answer the report of the run.
fn run(source: &str, dialect: &'static dyn Dialect) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script of the test parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(30))
        .with_dialect(dialect)
        .run(&statements)
}

/// The one line the script wrote.
fn the_line(report: &Report) -> String {
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(
        report.output.len(),
        1,
        "the script wrote {:?}",
        report.output
    );
    report.output[0].clone()
}

/// The keys of a line the script wrote as `[key][key]`, without the hidden
/// properties of the object (the ones a script cannot write in a key).
fn the_keys(line: &str) -> Vec<String> {
    let mut keys: Vec<String> = line
        .split(']')
        .filter_map(|part| part.strip_prefix('['))
        .filter(|key| !key.is_empty() && !key.starts_with('\u{1}'))
        .map(|key| key.to_string())
        .collect();
    keys.sort();
    keys
}

/// The twenty members the object of a thread of the v1-H carries, and the
/// handle of its thread.
const THE_MEMBERS_OF_THE_H1: &[&str] = &[
    "_ahkFunction",
    "_ahkPostFunction",
    "addFile",
    "addScript",
    "ahkassign",
    "ahkdll",
    "ahkExec",
    "ahkExecuteLine",
    "ahkFindFunc",
    "ahkFindLabel",
    "ahkFunction",
    "ahkgetvar",
    "ahkIsUnicode",
    "ahkLabel",
    "ahkPause",
    "ahkPostFunction",
    "ahkReady",
    "ahkReload",
    "ahkTerminate",
    "ahktextdll",
    "hThread",
];

/// The fourteen members the object of a thread of the v2-H carries, the
/// bound function that ends it and the id of its thread of the machine.
const THE_MEMBERS_OF_THE_H2: &[&str] = &[
    "_ahkFunction",
    "_ahkPostFunction",
    "addScript",
    "ahkassign",
    "ahkExec",
    "ahkExecuteLine",
    "ahkFindFunc",
    "ahkFindLabel",
    "ahkFunction",
    "ahkgetvar",
    "ahkLabel",
    "ahkPause",
    "ahkPostFunction",
    "ahkReady",
    "ahkterminate",
    "ThreadID",
];

#[test]
fn ahkthread_is_a_name_of_the_h1_and_newthread_is_a_name_of_the_h2() {
    // Measured: the release of the v1-H answers `AhkThread` as a function of
    // a script (the library is in the resources of the executable) and
    // refuses `NewThread` at the load; the release of the v2-H answers
    // neither, and the tree answers the name of each gate the way the
    // library of the fork does.
    let report = run("t := AhkThread(\"thread.ahk\", \"\", 1)\n", ahk::dialect::h1());
    assert!(report.ok, "the h1 refused AhkThread: {:?}", report.error);
    let report = run("t := NewThread(\"Persistent\", \"\", \"The Title\", 0)\n", ahk::dialect::h2());
    assert!(report.ok, "the h2 refused NewThread: {:?}", report.error);
    // The rows of the contract give each name to one gate: the v1 refuses
    // `NewThread` at the load, the way the release of the v1-H does.
    let source = "t := NewThread(\"Persistent\", \"\", \"The Title\", 0)\n";
    let error = match ahk::parse_with(source, ahk::dialect::h1()) {
        Ok(_) => panic!("the h1 parsed the call of NewThread"),
        Err(error) => error.message,
    };
    assert!(
        error.contains("Call to nonexistent function."),
        "the reason of the refusal of the h1: {error}"
    );
    // The v2 reads the name of the h1 as a variable that has no value.
    let report = run("t := AhkThread(\"thread.ahk\", \"\", 1)\n", ahk::dialect::h2());
    assert!(!report.ok, "the h2 answered AhkThread");
}

#[test]
fn a_call_of_ahkthread_with_five_arguments_is_refused() {
    // Measured: the library of the v1-H declares four parameters
    // (`s, p, IsFile, dll`) and the v1 refuses at the load a call with more
    // arguments than the function declares, so the five of the page
    // (`ScriptOrFile, Params, Title, ScriptIsFile, DllToUse`) are refused.
    // The tree refuses it at the load as well: the script does not parse.
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1, \"\", \"one more\")\n";
    let error = match ahk::parse_with(source, ahk::dialect::h1()) {
        Ok(_) => panic!("the call of five arguments was parsed"),
        Err(error) => error.message,
    };
    assert!(
        error.contains("Too many parameters"),
        "the reason of the refusal: {error}"
    );
}

#[test]
fn the_object_of_a_thread_of_the_h1_carries_the_members_that_were_measured() {
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1)\n\
        out := \"\"\n\
        for key, value in t\n\
            out := out \"[\" key \"]\"\n\
        FileAppend, %out%, *\n";
    let keys = the_keys(&the_line(&run(source, ahk::dialect::h1())));
    let mut wanted: Vec<String> = THE_MEMBERS_OF_THE_H1
        .iter()
        .map(|name| name.to_string())
        .collect();
    wanted.sort();
    assert_eq!(keys, wanted, "the keys of the object of a thread of the h1");
}

#[test]
fn the_object_of_a_thread_of_the_h2_carries_the_members_that_were_measured() {
    let source = "t := NewThread(\"Persistent\", \"\", \"The Title\", 0)\n\
        out := \"\"\n\
        for key, value in t.OwnProps()\n\
            out := out \"[\" key \"]\"\n\
        FileAppend(out, \"*\")\n";
    let keys = the_keys(&the_line(&run(source, ahk::dialect::h2())));
    let mut wanted: Vec<String> = THE_MEMBERS_OF_THE_H2
        .iter()
        .map(|name| name.to_string())
        .collect();
    wanted.sort();
    assert_eq!(keys, wanted, "the keys of the object of a thread of the h2");
}

#[test]
fn ahkready_answers_one_while_the_thread_runs_and_zero_after_it_ended() {
    // Measured: `ahkReady` answers 1 while the thread is alive and 0 once it
    // is dead; `ahkTerminate(0)` answers 0 and then `ahkReady` is 0.
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1)\n\
        out := \"[\" t.ahkReady() \"]\"\n\
        out := out \"[\" t.ahkTerminate(0) \"]\"\n\
        Sleep, 400\n\
        out := out \"[\" t.ahkReady() \"]\"\n\
        FileAppend, %out%, *\n";
    assert_eq!(the_line(&run(source, ahk::dialect::h1())), "[1][0][0]");
}

#[test]
fn the_exports_of_a_thread_answer_what_was_measured() {
    // Every answer below is one of the measurements of the header: the
    // global of the thread, the built-in variable of the v1-H, the empty
    // text of a variable with no value and of a name that is not the name of
    // a variable, the empty text of the pointer of a built-in variable and
    // the handle of the pointer of a global, the answers of `ahkassign`, of
    // `ahkFunction`, of `ahkFindFunc` and of `ahkFindLabel`, the label that
    // runs at once and the label that is only found, and the two pauses
    // that answer 0.
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1)\n\
        Sleep, 400\n\
        out := \"[\" t.ahkgetvar(\"zz\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"novar\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"1abc\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"A_AhkVersion\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"A_AhkVersion\", 1, 0) \"]\"\n\
        out := out \"[\" (IsObject(t.ahkgetvar(\"zz\", 1, 0)) ? 1 : 0) \"]\"\n\
        out := out \"[\" t.ahkassign(\"zz\", \"7\") \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"zz\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkassign(\"A_AhkVersion\", \"x\") \"]\"\n\
        out := out \"[\" t.ahkassign(\"1abc\", \"x\") \"]\"\n\
        out := out \"[\" t.ahkFunction(\"f\", \"1\", \"2\") \"]\"\n\
        out := out \"[\" t.ahkFunction(\"nofunc\", \"1\") \"]\"\n\
        out := out \"[\" (IsObject(t.ahkFindFunc(\"f\")) ? 1 : 0) \"]\"\n\
        out := out \"[\" t.ahkFindFunc(\"nofunc\") \"]\"\n\
        out := out \"[\" (IsObject(t.ahkFindLabel(\"mylabel\")) ? 1 : 0) \"]\"\n\
        out := out \"[\" t.ahkFindLabel(\"nolabel\") \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"ran\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkLabel(\"mylabel\", 0, 0) \"]\"\n\
        Sleep, 300\n\
        out := out \"[\" t.ahkgetvar(\"ran\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkLabel(\"mylabel\", 1, 0) \"]\"\n\
        Sleep, 300\n\
        out := out \"[\" t.ahkgetvar(\"ran\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkLabel(\"nolabel\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkPause(\"0\") \"]\"\n\
        out := out \"[\" t.ahkPause(\"\") \"]\"\n\
        out := out \"[\" t.ahkIsUnicode() \"]\"\n\
        FileAppend, %out%, *\n";
    let line = the_line(&run(source, ahk::dialect::h1()));
    // The version of the tree is the one it answers for `A_AhkVersion`; the
    // fields of the line are read one by one. The label is pinned by the
    // count of the times it ran: the tree runs the body of a label of the
    // top level once when the script of the thread loads, which the fork
    // does not do, so the case reads the count before and after the call.
    let fields: Vec<&str> = line.split(']').collect();
    let ran = |index: usize| -> i64 {
        fields[index]
            .trim_start_matches('[')
            .parse()
            .unwrap_or_else(|_| panic!("the count of the label in {line}"))
    };
    assert_eq!(fields[0], "[5", "the global of the thread: {line}");
    assert_eq!(fields[1], "[", "a variable with no value: {line}");
    assert_eq!(fields[2], "[", "a name that is not a variable: {line}");
    assert!(
        fields[3].starts_with("[1.1."),
        "the built-in variable of the thread: {line}"
    );
    assert_eq!(fields[4], "[", "the pointer of a built-in variable: {line}");
    assert_eq!(fields[5], "[1", "the handle of a global: {line}");
    assert_eq!(fields[6], "[0", "ahkassign of a global: {line}");
    assert_eq!(fields[7], "[7", "the global after the assign: {line}");
    assert_eq!(fields[8], "[-1", "ahkassign of a built-in: {line}");
    assert_eq!(fields[9], "[0", "ahkassign of a name that is not a variable: {line}");
    assert_eq!(fields[10], "[1|2", "ahkFunction: {line}");
    assert_eq!(fields[11], "[", "ahkFunction of a function that is not there: {line}");
    assert_eq!(fields[12], "[1", "the handle of a function: {line}");
    assert_eq!(fields[13], "[0", "ahkFindFunc of a name that is not there: {line}");
    assert_eq!(fields[14], "[1", "the handle of a label: {line}");
    assert_eq!(fields[15], "[0", "ahkFindLabel of a name that is not there: {line}");
    assert_eq!(fields[17], "[1", "ahkLabel that runs the label: {line}");
    assert_eq!(
        ran(18),
        ran(16) + 1,
        "the label ran once more with 0: {line}"
    );
    assert_eq!(fields[19], "[1", "ahkLabel that does not run it: {line}");
    assert_eq!(ran(20), ran(18), "the label did not run again with 1: {line}");
    assert_eq!(fields[21], "[0", "ahkLabel of a label that is not there: {line}");
    assert_eq!(fields[22], "[0", "ahkPause(\"0\"): {line}");
    assert_eq!(fields[23], "[0", "ahkPause(\"\"): {line}");
    assert_eq!(fields[24], "[1", "ahkIsUnicode: {line}");
}

#[test]
fn the_code_that_is_added_to_a_thread_runs_in_the_thread() {
    // Measured: `addScript` with `1` answers an address and the script reads
    // the global it added; `ahkExec` answers 1 and the script reads the
    // global.
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1)\n\
        Sleep, 400\n\
        added := t.addScript(\"yy := 7\", 1)\n\
        out := \"[\" (added = 0 ? 0 : 1) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"yy\", 0, 0) \"]\"\n\
        out := out \"[\" t.ahkExec(\"xx := 9\") \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"xx\", 0, 0) \"]\"\n\
        FileAppend, %out%, *\n";
    assert_eq!(the_line(&run(source, ahk::dialect::h1())), "[1][7][1][9]");
}

#[test]
fn the_parameters_of_a_thread_are_the_words_of_its_command_line() {
    // Measured: the parameters arrive as `%1%` .. `%n%` with `%0%` as their
    // count, separated by spaces.
    let source = "t := AhkThread(\"thread.ahk\", \"p1 p2\", 1)\n\
        Sleep, 500\n";
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(report.threads.len(), 1, "the threads of the run");
    let thread = &report.threads[0];
    assert!(
        thread.output.iter().any(|line| line.contains("0=[2] 1=[p1] 2=[p2]")),
        "what the thread wrote: {:?}",
        thread.output
    );
}

#[test]
fn two_threads_do_not_share_their_globals_and_one_does_not_end_the_other() {
    // Measured: two threads are two modules with no shared globals, and
    // ending one does not touch the other.
    let source = "a := AhkThread(\"thread.ahk\", \"\", 1)\n\
        b := AhkThread(\"thread.ahk\", \"\", 1)\n\
        Sleep, 400\n\
        out := \"[\" a.ahkassign(\"shared\", \"from a\") \"]\"\n\
        out := out \"[\" a.ahkgetvar(\"shared\", 0, 0) \"]\"\n\
        out := out \"[\" b.ahkgetvar(\"shared\", 0, 0) \"]\"\n\
        out := out \"[\" a.ahkTerminate(0) \"]\"\n\
        Sleep, 300\n\
        out := out \"[\" a.ahkReady() \"]\"\n\
        out := out \"[\" b.ahkReady() \"]\"\n\
        FileAppend, %out%, *\n";
    assert_eq!(
        the_line(&run(source, ahk::dialect::h1())),
        "[0][from a][][0][0][1]"
    );
}

#[test]
fn the_ahkassign_and_the_ahkpause_of_a_live_thread_do_not_hang_the_caller() {
    // Measured on the v2-H: `ahkassign` into a live thread hangs the caller
    // (the probe was killed at the timeout with the log stopped at the
    // `ahkassign`), and `ahkPause("1")` suspends the thread of the script,
    // which never answers. The tree answers both.
    let source = "t := NewThread(\"Persistent\", \"\", \"The Title\", 0)\n\
        Sleep(300)\n\
        out := \"[\" t.ahkassign(\"zz\", \"7\") \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"zz\", 0) \"]\"\n\
        out := out \"[\" t.ahkPause(\"1\") \"]\"\n\
        out := out \"[\" t.ahkReady() \"]\"\n\
        FileAppend(out, \"*\")\n";
    let line = the_line(&run(source, ahk::dialect::h2()));
    assert!(
        line.starts_with("[0][7][1][1]"),
        "the answers of the calls: {line}"
    );
}

#[test]
fn the_built_in_variables_of_a_thread_of_the_h2_answer_the_empty_text() {
    // Measured on the v2-H: the built-in variables answer the empty text
    // through `ahkgetvar` (`A_ThreadID`, `A_MainThreadID`, `A_ScriptName`,
    // `A_ScriptFullPath`, `A_ScriptHwnd`).
    let source = "t := NewThread(\"Persistent\", \"\", \"The Title\", 0)\n\
        Sleep(300)\n\
        out := \"[\" t.ahkgetvar(\"A_ThreadID\", 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"A_MainThreadID\", 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"A_ScriptName\", 0) \"]\"\n\
        out := out \"[\" t.ahkgetvar(\"A_ScriptHwnd\", 0) \"]\"\n\
        FileAppend(out, \"*\")\n";
    assert_eq!(the_line(&run(source, ahk::dialect::h2())), "[][][][]");
}

#[test]
fn a_thread_whose_script_does_not_load_refuses_the_exports_with_the_reason() {
    // Measured: a thread whose script does not load answers the id 0 under
    // the v2-H, and the exports of an object whose thread never started
    // throw an access violation in the caller. The tree refuses them with
    // the reason, and `ahkterminate` answers the 1 the v2-H answers.
    let source = "t := NewThread(\"this is no script ((\", \"\", \"The Title\", 0)\n\
        out := \"[\" t.ThreadID \"]\"\n\
        out := out \"[\" t.ahkterminate() \"]\"\n\
        FileAppend(out, \"*\")\n";
    let report = run(source, ahk::dialect::h2());
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(report.output, ["[0][1]"]);
    // The export of a thread that never started is refused, and the reason
    // says why: the tree does not crash where the fork does.
    let report = run(
        "t := NewThread(\"this is no script ((\", \"\", \"The Title\", 0)\n\
         x := t.ahkgetvar(\"zz\", 0)\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "the export of a thread that never started answered");
    let error = report.error.unwrap_or_default();
    assert!(
        error.contains("never started"),
        "the reason of the refusal: {error}"
    );
}

#[test]
fn the_report_of_a_run_carries_the_threads_the_script_made() {
    // The decision D4: one object per thread the script made, in the order
    // the threads were made, with the number that names it, the title it
    // was given, whether it still runs when the run ends, what it wrote and
    // why it stopped.
    let source = "a := AhkThread(\"thread.ahk\", \"\", 1)\n\
        b := AhkThread(\"thread.ahk\", \"\", 1)\n\
        Sleep, 500\n";
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(report.threads.len(), 2, "the threads of the run");
    for (index, thread) in report.threads.iter().enumerate() {
        assert_eq!(thread.id, index as i64 + 1, "the number of the thread");
        assert!(thread.alive, "the thread still runs when the run ends");
        assert_eq!(thread.error, None, "the thread did not fail");
        assert!(
            thread.output.iter().any(|line| line.contains("thread:")),
            "what the thread wrote: {:?}",
            thread.output
        );
    }
    let json = the_report(&report, &[]);
    assert!(
        json.contains("\"threads\":[{\"id\":1,"),
        "the array of the report: {json}"
    );
    assert!(json.contains("\"id\":2,"), "the second thread: {json}");
    assert!(json.contains("\"alive\":true"), "the thread is alive: {json}");
}

#[test]
fn a_thread_that_never_ends_is_stopped_when_the_run_ends() {
    // The trap of the phase: a thread that waits for ever is stopped by the
    // runner and not by a hand. The run ends, and the report says that the
    // thread was alive when it did.
    let source = "t := AhkThread(\"thread.ahk\", \"\", 1)\n\
        Sleep, 300\n";
    let started = std::time::Instant::now();
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "the run waited for the thread: {:?}",
        started.elapsed()
    );
    assert_eq!(report.threads.len(), 1);
    assert!(report.threads[0].alive);
}

#[test]
fn the_wait_for_the_start_answers_whether_the_thread_began() {
    // Measured on the release of the v2-H (`probe-h2-wait-bounded` and
    // `probe-h2-wait-forever`, both with `violations=0`): a thread whose
    // script loads answers the call of `NewThread` in 16 ms, with the first
    // line of its script already run; a thread whose script does not load
    // answers the id 0 when the wait ends (2000 ms for a wait of 1000 ms)
    // and never began, and with the default wait the caller waits for ever.
    // The fork never tells a caller that a thread which did not begin
    // started: the wait of the tree answers whether the thread began.
    let report = run(
        "t := AhkThread(\"thread.ahk\", \"\", 1)\nSleep, 300\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert!(
        the_last_record().wait_for_the_start(2_000),
        "a thread whose script loaded did not begin"
    );
    // A thread whose script ends by itself began as well: the answer is
    // whether the thread began, and not whether it still runs.
    let report = run(
        "t := AhkThread(\"zz := 5\", \"\", 0)\nSleep, 300\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert!(
        the_last_record().wait_for_the_start(2_000),
        "a thread whose script ended did not begin"
    );
    // A thread whose script does not load never began.
    let report = run(
        "t := AhkThread(\"this is no script ((\", \"\", 0)\nSleep, 300\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert!(
        !the_last_record().wait_for_the_start(2_000),
        "a thread whose script does not load answered that it began"
    );
}

#[test]
fn the_assign_of_a_name_that_is_not_a_variable_answers_zero() {
    // Measured on the release of the v1-H (`probe-h1-thread-vars`,
    // `violations=0`): `t.ahkassign("1abc","x")` answered 0 -- a name that
    // is not the name of a variable is not refused -- and
    // `t.ahkassign("A_AhkVersion","x")` answered 4294967295, the -1 of the
    // export read as an unsigned number by the wrapper of the library.
    let report = run(
        "t := AhkThread(\"thread.ahk\", \"\", 1)\nSleep, 300\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the script failed: {:?}", report.error);
    let thread = the_last_record();
    assert_eq!(
        write_a_global(&thread, "1abc", &Value::Text("x".into())),
        0,
        "a name that is not the name of a variable"
    );
    assert_eq!(
        write_a_global(&thread, "zz", &Value::Text("7".into())),
        0,
        "a global of the thread"
    );
    assert_eq!(
        write_a_global(&thread, "A_AhkVersion", &Value::Text("x".into())),
        -1,
        "a built-in variable, which is read-only"
    );
}

#[test]
fn the_read_of_a_built_in_variable_of_a_thread_answers_what_each_gate_answers() {
    // Measured on the two releases (`probe-h1-thread-vars` and
    // `probe-h2-thread-vars`, both with `violations=0`): the v1-H reads the
    // built-in variables of a thread -- `A_AhkVersion` answered 1.1.37.02 --
    // and the v2-H answers the empty text for every one of them
    // (`A_AhkVersion`, `A_ThreadID`, `A_MainThreadID`, `A_ScriptName`,
    // `A_ScriptHwnd`).
    let thread = start_a_thread_of_the_test("#Persistent\nzz := 5\n", "h1");
    assert!(
        thread.wait_for_the_start(5_000),
        "the thread of the h1 did not begin"
    );
    // The gate of the v1-H reads the built-in variable of the thread.
    assert!(
        read_a_global(&thread, "A_AhkVersion", true)
            .to_text()
            .starts_with("1.1."),
        "the built-in variable of the thread of the h1"
    );
    // The gate of the v2-H answers the empty text for the same thread, and a
    // global of the thread is read the same way by both.
    assert_eq!(read_a_global(&thread, "A_AhkVersion", false).to_text(), "");
    assert_eq!(write_a_global(&thread, "zz", &Value::Text("7".into())), 0);
    assert_eq!(read_a_global(&thread, "zz", true).to_text(), "7");
    assert_eq!(read_a_global(&thread, "zz", false).to_text(), "7");
    thread.ask_it_to_stop();
    thread.wait_for_the_end(2_000);
    // The thread of the v2-H answers the empty text for every built-in
    // variable of the h2 gate, the way the release of the v2-H answers it.
    let thread = start_a_thread_of_the_test("Persistent", "h2");
    assert!(
        thread.wait_for_the_start(5_000),
        "the thread of the h2 did not begin"
    );
    assert!(thread.it_runs(), "the thread of the h2 does not run");
    for name in ["A_AhkVersion", "A_ThreadID", "A_MainThreadID", "A_ScriptName"] {
        assert_eq!(
            read_a_global(&thread, name, false).to_text(),
            "",
            "the built-in variable {name} of the thread of the h2"
        );
    }
    thread.ask_it_to_stop();
    thread.wait_for_the_end(2_000);
}

#[test]
fn a_thread_of_the_report_carries_the_four_things_the_decision_d4_names() {
    // The decision D4, read from a run that really made two threads: the
    // number that names the thread (the main thread is 0 and is not in the
    // array, and the threads the script made count from 1), the title it was
    // given, whether it still ran when the run ended -- which is read before
    // the threads are asked to stop -- what it wrote and why it stopped.
    let source = "a := AhkThread(\"thread.ahk\", \"\", 1)\n\
        b := AhkThread(\"this is no script ((\", \"\", 0)\n\
        Sleep, 500\n";
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(report.threads.len(), 2, "the threads of the run");
    // The first thread runs a file: its title is the name of that file, it
    // wrote what it wrote, and it still ran when the run ended.
    let first = &report.threads[0];
    assert_eq!(first.id, 1, "the number of the first thread");
    assert_eq!(first.title, "thread.ahk", "the title of the first thread");
    assert!(first.alive, "the first thread still ran when the run ended");
    assert!(
        first
            .output
            .iter()
            .any(|line| line.contains("thread: 0=[0] 1=[] 2=[]")),
        "what the first thread wrote: {:?}",
        first.output
    );
    assert_eq!(first.error, None, "the first thread did not fail");
    // The second thread runs a text that does not load: it has the title a
    // thread of a text is given, it never ran, it wrote nothing and it
    // carries the reason its script did not load.
    let second = &report.threads[1];
    assert_eq!(second.id, 2, "the number of the second thread");
    assert_eq!(second.title, "AutoHotkey", "the title of the second thread");
    assert!(!second.alive, "the second thread never ran");
    assert!(second.output.is_empty(), "what the second thread wrote");
    let reason = second
        .error
        .as_deref()
        .expect("the reason the script of the second thread did not load");
    assert!(!reason.is_empty(), "the reason of the second thread");
    // The report of the run carries the array the way the runner reads it.
    let json = the_report(&report, &[]);
    assert!(
        json.contains("\"threads\":[{\"id\":1,\"title\":\"thread.ahk\",\"alive\":true,"),
        "the array of the report: {json}"
    );
    assert!(
        json.contains("{\"id\":2,\"title\":\"AutoHotkey\",\"alive\":false,\"output\":[],\"error\":\""),
        "the thread that failed: {json}"
    );
}
