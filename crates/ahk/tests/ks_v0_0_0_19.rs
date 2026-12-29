//! The names the `ks` dialect carries of KeySharp v0.0.0.19, against a
//! fake desktop.
//!
//! The release added the `Timer` of the timers in a new shape, the
//! `IsExited` of the process, the `ClearDebug` of the debug tab, the
//! `A_DebuggerName` of the attached debugger, and the module context:
//! `A_ThisModule`, `A_Modules`, the enumeration of a module object and the
//! `Module.Import` at run time. This file pins the ones the tree carries,
//! and the negative controls say the v2 does not have them.
//!
//! Measured on the source of KeySharp v0.0.0.19
//! (`Keysharp.Core/Builtins/Timers.cs`, `KeysharpScript.cs`,
//! `KeysharpEnhancements.cs`, `Accessors.cs`, and the rows of
//! `docs/capabilities.json` the release added).

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing, beside the two processes of the test.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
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
impl Com for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}
impl Files for Fake {}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for Fake {
    fn run(&mut self, _program: &str, _arguments: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        // The process of the pid 1 has exited with the code 7; the one of
        // the pid 1234 runs.
        match pid {
            1 => Ok(Some(ahk::desktop::ProcessState {
                has_exited: true,
                exit_code: Some(7),
                exit_time: Some("20261215120000".to_string()),
            })),
            1234 => Ok(Some(ahk::desktop::ProcessState {
                has_exited: false,
                exit_code: None,
                exit_time: None,
            })),
            _ => Ok(None),
        }
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _path: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// A script in the dialect of KeySharp, and the report of it.
fn run_ks(source: &str) -> Report {
    let mut desktop = Fake;
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .run(&statements)
}

/// A script in the dialect of the v2, and the report of it: the negative
/// controls ask the surface of the v2 stays pure.
fn run_v2(source: &str) -> Report {
    let mut desktop = Fake;
    let statements = ahk::parse(source).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_source(source)
        .run(&statements)
}

/// The text an output line of the report holds.
fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

/// The registry of the modules is global, and the tests of this file run
/// in parallel: the lock keeps the module test of one run from seeing the
/// names and the sources of another.
static THE_MODULES_OF_A_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn the_modules_of_a_test() -> std::sync::MutexGuard<'static, ()> {
    THE_MODULES_OF_A_TEST
        .lock()
        .unwrap_or_else(|held| held.into_inner())
}

/// A ks script with the source of a module the runner read from disk.
fn run_ks_with_module(source: &str, module: &str, module_source: &str) -> Report {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    ahk::modules::register(module);
    let mut desktop = Fake;
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .with_module(module, module_source)
        .run(&statements);
    ahk::modules::clear();
    report
}

// -- the Timer of v0.0.0.19 ---------------------------------------------------

#[test]
fn a_timer_answers_the_callable_the_period_and_the_state() {
    let report = run_ks(concat!(
        "Tick() {\n",
        "}\n",
        "SetTimer(Tick, 100, 5)\n",
        "t := A_Timers[1]\n",
        "MsgBox Type(t.Callback)\n",
        "MsgBox t.Period\n",
        "MsgBox t.Priority\n",
        "MsgBox t.InProgress\n",
        "MsgBox t.EndReason\n",
        "MsgBox Type(t.RealThread)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Func");
    assert_eq!(line(&report, 1), "100");
    assert_eq!(line(&report, 2), "5");
    assert_eq!(line(&report, 3), "1");
    assert_eq!(line(&report, 4), "");
    assert_eq!(line(&report, 5), "RealThread");
}

#[test]
fn a_timer_of_one_run_answers_a_negative_period() {
    // The configured milliseconds: positive to repeat, negative to run
    // once -- the `Period` of the Timer of v0.0.0.19.
    let report = run_ks("SetTimer(() => 0, -50)\nMsgBox A_Timers[1].Period\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "-50");
}

#[test]
fn the_elapsed_of_a_timer_is_unset_before_the_first_run() {
    let report = run_ks(concat!(
        "SetTimer(() => 0, 1000)\n",
        "t := A_Timers[1]\n",
        "MsgBox IsSet(t.Elapsed)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
}

#[test]
fn the_elapsed_of_a_timer_counts_from_the_last_start() {
    let report = run_ks(concat!(
        "SetTimer(() => 0, 10)\n",
        "t := A_Timers[1]\n",
        "Sleep(60)\n",
        "MsgBox IsSet(t.Elapsed)\n",
        "MsgBox t.Elapsed >= 0\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "1");
}

#[test]
fn a_timer_that_is_taken_away_keeps_the_reason_stopped() {
    let report = run_ks(concat!(
        "fn := () => 0\n",
        "SetTimer(fn, 100)\n",
        "t := A_Timers[1]\n",
        "SetTimer(fn, 0)\n",
        "MsgBox t.InProgress\n",
        "MsgBox t.EndReason\n",
        "MsgBox A_Timers.Length\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(line(&report, 1), "Stopped");
    assert_eq!(line(&report, 2), "0");
}

#[test]
fn a_timer_of_one_run_that_ran_keeps_the_reason_completed() {
    let report = run_ks(concat!(
        "SetTimer(() => 0, -10)\n",
        "t := A_Timers[1]\n",
        "Sleep(60)\n",
        "MsgBox t.InProgress\n",
        "MsgBox t.EndReason\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(line(&report, 1), "Completed");
}

#[test]
fn the_same_timer_answers_the_same_object() {
    let report = run_ks(concat!(
        "SetTimer(() => 0, 100)\n",
        "t1 := A_Timers[1]\n",
        "t2 := A_Timers[1]\n",
        "MsgBox t1 == t2\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
}

#[test]
fn the_old_members_of_the_timer_are_gone() {
    // The shape of v0.0.0.19 replaced `Function` and `Last` with
    // `Callback` and `Elapsed`: a read of the old names is refused.
    let report = run_ks("SetTimer(() => 0, 100)\nMsgBox A_Timers[1].Function\n");
    assert!(!report.ok);
    let report = run_ks("SetTimer(() => 0, 100)\nMsgBox A_Timers[1].Last\n");
    assert!(!report.ok);
}

// -- the IsExited of the process ----------------------------------------------

#[test]
fn the_isexited_of_a_process_answers_the_hasexited() {
    let report = run_ks(concat!(
        "p := ScriptProcess(1234)\n",
        "MsgBox p.IsExited\n",
        "MsgBox p.HasExited\n",
        "q := ScriptProcess(1)\n",
        "MsgBox q.IsExited\n",
        "MsgBox q.ExitCode\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(line(&report, 1), "0");
    assert_eq!(line(&report, 2), "1");
    assert_eq!(line(&report, 3), "7");
}

// -- the ClearDebug and the A_DebuggerName ------------------------------------

#[test]
fn the_cleardebug_answers_the_empty_text_of_a_headless_run() {
    let report = run_ks("MsgBox ClearDebug()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "");
}

#[test]
fn the_debuggername_is_empty_when_no_debugger_is_attached() {
    let report = run_ks("MsgBox StrLen(A_DebuggerName)\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
}

// -- the module context --------------------------------------------------------

#[test]
fn the_thismodule_of_the_main_script_is_a_module_object() {
    let report = run_ks("MsgBox Type(A_ThisModule)\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Module");
}

#[test]
fn the_modules_map_carries_the_main_module() {
    let report = run_ks(concat!(
        "m := A_Modules\n",
        "MsgBox m.Count\n",
        "MsgBox m[A_ThisModule]\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "__Main");
}

#[test]
fn the_modules_map_carries_the_loaded_module() {
    let report = run_ks_with_module(
        "#Import MyMod\nMsgBox A_Modules.Count\nMsgBox A_Modules[MyMod]\n",
        "MyMod",
        "F() {\n    return 7\n}\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "2");
    assert_eq!(line(&report, 1), "mymod");
}

#[test]
fn the_thismodule_inside_a_module_function_is_the_module() {
    let report = run_ks_with_module(
        "#Import MyMod\nm := MyMod.F()\nMsgBox m == MyMod\n",
        "MyMod",
        "F() {\n    return A_ThisModule\n}\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
}

#[test]
fn a_module_object_enumerates_the_names_it_declares() {
    let report = run_ks_with_module(
        concat!(
            "#Import MyMod\n",
            "out := \"\"\n",
            "for name in MyMod {\n",
            "    out .= name \",\"\n",
            "}\n",
            "MsgBox out\n",
        ),
        "MyMod",
        "F() {\n    return 7\n}\nx := 5\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "f,x,");
}

#[test]
fn a_module_enumeration_with_two_variables_gives_the_value() {
    let report = run_ks_with_module(
        concat!(
            "#Import MyMod\n",
            "for name, value in MyMod {\n",
            "    if name = \"x\" {\n",
            "        MsgBox value\n",
            "    }\n",
            "}\n",
        ),
        "MyMod",
        "F() {\n    return 7\n}\nx := 5\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "5");
}

#[test]
fn the_import_of_a_module_loads_it_at_run_time() {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    let mut desktop = Fake;
    let source = concat!(
        "m := A_ThisModule.Import(\"NewMod\")\n",
        "MsgBox m.G()\n",
        "MsgBox A_Modules.Count\n",
    );
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    let loader = Box::new(|name: &str| {
        if name.eq_ignore_ascii_case("newmod") {
            Ok(Some((
                "NewMod".to_string(),
                "G() {\n    return 9\n}\n".to_string(),
            )))
        } else {
            Ok(None)
        }
    });
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .with_module_loader(loader)
        .run(&statements);
    ahk::modules::clear();
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "9");
    assert_eq!(line(&report, 1), "2");
}

#[test]
fn the_import_passes_the_specifier_as_the_script_wrote_it() {
    // A `file:mod` specifier names a file and the name it binds: the
    // loader is the one that splits it, so the runtime hands it the name
    // as the script wrote it, and not the binding it derives.
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    let mut desktop = Fake;
    let source = concat!(
        "m := A_ThisModule.Import(\"helpers.ahk:bound\")\n",
        "MsgBox m.H()\n",
    );
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    let loader = Box::new(|name: &str| {
        if name == "helpers.ahk:bound" {
            Ok(Some((
                "bound".to_string(),
                "H() {\n    return 99\n}\n".to_string(),
            )))
        } else {
            Ok(None)
        }
    });
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .with_module_loader(loader)
        .run(&statements);
    ahk::modules::clear();
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "99");
}

#[test]
fn the_import_of_a_module_that_is_not_there_is_refused() {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    let mut desktop = Fake;
    let source = "A_ThisModule.Import(\"NoSuchMod\")\n";
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    let loader = Box::new(|_name: &str| Ok(None));
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .with_module_loader(loader)
        .run(&statements);
    ahk::modules::clear();
    assert!(!report.ok);
    let error = report.error.clone().unwrap_or_default();
    assert!(error.contains("Module not found"), "{error}");
}

#[test]
fn the_import_of_an_already_loaded_module_answers_its_object() {
    let report = run_ks_with_module(
        "#Import MyMod\nm := A_ThisModule.Import(\"MyMod\")\nMsgBox m == MyMod\nMsgBox m.F()\n",
        "MyMod",
        "F() {\n    return 7\n}\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "7");
}

// -- the negative controls: the surface of the v2 stays pure -------------------

#[test]
fn the_new_names_are_not_in_the_v2() {
    for source in [
        "MsgBox ClearDebug()",
        "MsgBox A_DebuggerName",
        "MsgBox A_ThisModule",
        "MsgBox A_Modules",
        "MsgBox A_Timers",
    ] {
        let report = run_v2(source);
        assert!(!report.ok, "the v2 carried: {source}");
    }
}

#[test]
fn the_import_and_the_enumeration_of_a_module_are_not_in_the_v2_1() {
    // The module context of v0.0.0.19 is a KeySharp extension: the v2.1
    // carries the Module class of the alpha, and not these members.
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    ahk::modules::register("MyMod");
    let mut desktop = Fake;
    let source = "#Import MyMod\nm := MyMod.Import(\"Other\")\n";
    let statements = ahk::parse_with(source, dialect::v2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v2_1())
        .with_source(source)
        .with_module("MyMod", "F() {\n    return 7\n}\n")
        .run(&statements);
    ahk::modules::clear();
    assert!(!report.ok);
}
