//! The control object of the AHK_H (the phase H5) against a fake desktop:
//! the members of `AhkExported()` that were measured on the binaries of the
//! fork, the ones that are absent, and the state the contract gives to the
//! names of the phase.
//!
//! The facts are the ones of `docs/dialects/ahk-h-dialect.md` (the section H5) and of
//! `crates/ahk/src/h/control.rs`; every assertion below is one of them. The
//! binaries answer none of these names as a function of a script, so the
//! tree answers them as the members of the object the library of the fork
//! hands over.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing and opens nothing: the members of the control
/// object ask it for no window.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
    /// The write of the test goes to the output of the report.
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
    /// The identity of the thread of the test.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(4242)
    }
    /// The executable of the test: the module the script runs in.
    fn executable(&mut self) -> Result<String, String> {
        Ok("/opt/ahk/AutoHotkey.exe".to_string())
    }
    /// The handle of the module of the test.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        Ok(5_368_709_120)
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

/// Run a script of the h1 gate, and answer the report.
fn run(source: &str) -> Report {
    let dialect = ahk::dialect::h1();
    let statements = ahk::parse_with(source, dialect).expect("the script of the test parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The one line the script wrote.
fn the_line(report: &Report) -> String {
    assert!(report.ok, "the script failed: {:?}", report.error);
    assert_eq!(report.output.len(), 1, "the script wrote {:?}", report.output);
    report.output[0].clone()
}

#[test]
fn the_call_of_a_function_answers_what_was_measured() {
    // Measured on the binary of the v1-H through `AhkExported()`:
    // `ahkFunction("f","1","2")` on `f(a, b)` answers `1|2`; a function that
    // is not there answers the empty text; a parameter that was not given is
    // an empty text (`"k","1"` on `k(a, b, c)` answers `1//`); an empty text
    // that was given is a parameter (`"1","","3"` answers `1//3`); and a
    // function of eleven parameters is not called -- the answer is the empty
    // text.
    let source = r#"
f(a, b) {
    return a "|" b
}
k(a, b, c) {
    return a "/" b "/" c
}
m(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11) {
    return "called"
}
out := ""
out := out "[" (AhkExported().ahkFunction("f", "1", "2")) "]"
out := out "[" (AhkExported().ahkFunction("nofunc", "1")) "]"
out := out "[" (AhkExported().ahkFunction("k", "1")) "]"
out := out "[" (AhkExported().ahkFunction("k", "1", "", "3")) "]"
out := out "[" (AhkExported().ahkFunction("m", "1")) "]"
FileAppend, %out%, *
"#;
    assert_eq!(the_line(&run(source)), "[1|2][][1//][1//3][]");
}

#[test]
fn a_variable_is_read_and_written_the_way_the_binary_answers() {
    // Measured: `ahkgetvar` answers the text of the variable, the empty text
    // for a variable that has no value, for a name that is not the name of a
    // variable and for the pointer of a built-in variable; `ahkassign`
    // answers 0 -- for `1abc` too -- and -1 for a built-in variable.
    let source = r#"
myvar := "hello"
out := ""
out := out "[" (AhkExported().ahkgetvar("myvar", 0, 0)) "]"
out := out "[" (AhkExported().ahkgetvar("novalue", 0, 0)) "]"
out := out "[" (AhkExported().ahkgetvar("1abc", 0, 0)) "]"
out := out "[" (AhkExported().ahkgetvar("A_AhkVersion", 1, 0)) "]"
out := out "[" (AhkExported().ahkassign("myvar", "world")) "]"
out := out "[" (AhkExported().ahkgetvar("myvar", 0, 0)) "]"
out := out "[" (AhkExported().ahkassign("1abc", "x")) "]"
out := out "[" (AhkExported().ahkassign("A_AhkVersion", "x")) "]"
FileAppend, %out%, *
"#;
    assert_eq!(
        the_line(&run(source)),
        "[hello][][][][0][world][0][-1]"
    );
}

#[test]
fn a_label_runs_at_once_and_does_not_run_when_it_is_asked_to_wait() {
    // Measured: `ahkLabel("mylabel",0,0)` runs the label at once and answers
    // 1, `ahkLabel("mylabel",1,0)` answers 1 and does not run it, and a
    // label that is not there answers 0.
    //
    // The count of the runs is read in the statement of the call itself, so
    // that the reading is the one of the answer and not the one of a later
    // point of interruption: the label of a call that waits is posted, and
    // the tree runs what was posted at the next point of interruption --
    // that is the reading of the tree, and it is the last count below.
    let source = r#"
f(a) {
    return a
}
ran := 0
out := ""
out := out "[" (AhkExported().ahkLabel("mylabel", 0, 0)) "][" ran "]"
out := out "[" (AhkExported().ahkLabel("mylabel", 1, 0)) "][" ran "]"
out := out "[" ran "]"
out := out "[" (AhkExported().ahkLabel("nolabel", 0, 0)) "]"
FileAppend, %out%, *
return
mylabel:
ran := ran + 1
return
"#;
    assert_eq!(the_line(&run(source)), "[1][1][1][1][2][0]");
}

#[test]
fn the_handles_of_a_function_and_of_a_label_answer_and_zero_does_not() {
    // Measured: `ahkFindFunc` and `ahkFindLabel` answer an address, and 0 for
    // a name that is not there. The tree answers a handle (the decision D2).
    let source = r#"
f(a) {
    return a
}
out := ""
handle := AhkExported().ahkFindFunc("f")
out := out "[" IsObject(handle) "]"
out := out "[" (AhkExported().ahkFindFunc("nofunc")) "]"
handle := AhkExported().ahkFindLabel("mylabel")
out := out "[" IsObject(handle) "]"
out := out "[" (AhkExported().ahkFindLabel("nolabel")) "]"
FileAppend, %out%, *
return
mylabel:
return
"#;
    assert_eq!(the_line(&run(source)), "[1][0][1][0]");
}

#[test]
fn code_is_added_and_executed_and_the_globals_are_read() {
    // Measured: `addScript("global zz := 5",1)` answers an address and the
    // script reads `zz` as 5; `ahkExec("global yy := 7")` answers 1 and the
    // script reads `yy` as 7; `ahkExecuteLine(0,0,0,0,0)` answers an
    // address; `ahkPostFunction` answers the empty text through
    // `AhkExported()`; `ahkPause("0")` and `ahkPause("")` answer 0.
    //
    // The post is pinned by what it does and not by its answer alone: `f`
    // counts the times it ran in the global `posted`, and the count is read
    // after the point of interruption that follows the post. A post that
    // answered the empty text and ran nothing would leave the count at 0.
    let source = r#"
f(a) {
    global posted
    posted := posted + 1
    return a
}
out := ""
added := AhkExported().addScript("global zz := 5", 1)
out := out "[" added "][" zz "]"
out := out "[" (AhkExported().ahkExec("global yy := 7")) "]"
out := out "[" yy "]"
out := out "[" (AhkExported().ahkExecuteLine(0, 0, 0, 0, 0)) "]"
posted := 0
out := out "[" (AhkExported().ahkPostFunction("f", "1")) "]"
Sleep, 100
out := out "[" posted "]"
out := out "[" (AhkExported().ahkPause("0")) "]"
out := out "[" (AhkExported().ahkPause("")) "]"
FileAppend, %out%, *
"#;
    let line = the_line(&run(source));
    assert!(
        line.ends_with("[5][1][7][1][][1][0][0]"),
        "the answers of the calls: {line}"
    );
    // The handle of the first line of the code the call added is not 0: the
    // code compiled, which is what the first field of the line says.
    assert!(added_is_not_zero(&line), "the answer of addScript: {line}");
}

/// Whether the line begins with the mark of the answer of `addScript`, and
/// that answer is a number that is not 0.
fn added_is_not_zero(line: &str) -> bool {
    let answer = line.trim_start_matches('[').split(']').next().unwrap_or("");
    answer.parse::<i64>().is_ok_and(|number| number != 0)
}

#[test]
fn a_member_that_was_not_measured_is_absent_and_says_why() {
    // `addFile` is a member of the object of `AhkExported()` -- measured --
    // and what it answers was not measured; `ahkdll`, `ahktextdll`,
    // `ahkReload`, `ahkTerminate`, `ahkisunicode` and the typed calls were
    // not measured at all. Each one is absent, and the reason says so.
    for member in [
        "addFile",
        "ahkdll",
        "ahktextdll",
        "ahkReload",
        "ahkTerminate",
        "ahkisunicode",
        "_ahkFunction",
        "_ahkPostFunction",
    ] {
        let source = format!("x := AhkExported().{member}(\"1\")\n");
        let report = run(&source);
        assert!(!report.ok, "{member} was answered");
        let error = report.error.unwrap_or_default();
        assert!(
            error.contains(&member.to_lowercase()) && error.contains("was not measured"),
            "{member}: {error}"
        );
    }
}

#[test]
fn the_object_of_ahk_exported_has_no_ahk_ready() {
    // Measured: the object of `AhkExported()` carries `addScript`, `addFile`
    // and `ahkExec`, and it has no `ahkReady`. The member is absent, and the
    // v1 does not refuse the method that a value does not have: measured on
    // the binary of v1.1.37.02, the answer is a blank text.
    let report = run("x := AhkExported().ahkReady()\n");
    assert!(report.ok, "the call failed: {:?}", report.error);
    assert_eq!(
        report.variables.get("x").map(|value| value.to_text()),
        Some(String::new()),
        "ahkReady answered something"
    );
}

#[test]
fn the_names_of_the_phase_are_not_functions_of_a_script() {
    // The contract: the rows of kind `function` of the names of H5 say that
    // they are exported by the binary and are not functions of a script
    // (`surface::State::Exported`), and the tree answers the three names
    // that make an object as values: `AhkExported` and `AhkThread` under the
    // h1 -- the release of the v1-H answers both as functions of a script,
    // the library being in the resources of the executable (measured) --
    // and `NewThread` under the h2, which the release of the v2-H reads as a
    // variable that has no value and which the tree answers itself.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let entries = ahk::surface::entries_of(dialect);
        let state_of = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(name))
                .map(|entry| entry.state)
                .unwrap_or_else(|| panic!("{name} is not in the surface of {gate}"))
        };
        for name in [
            "ahkFunction",
            "ahkPostFunction",
            "ahkgetvar",
            "ahkassign",
            "ahkLabel",
            "ahkPause",
            "ahkExecuteLine",
            "ahkFindFunc",
            "ahkFindLabel",
            "addScript",
            "ahkExec",
            "ahkReady",
        ] {
            match state_of(name) {
                ahk::surface::State::Exported(reason) => {
                    assert!(reason.contains("exported by the binary"), "{gate}:{name}");
                    assert!(reason.contains("not a function of a script"), "{gate}:{name}");
                }
                other => panic!("{gate}:{name} is not exported: {other:?}"),
            }
        }
        if gate == "h1" {
            assert_eq!(state_of("AhkExported"), ahk::surface::State::Value);
            // Measured on the release of the v1-H: `AhkThread` is a function
            // of a script there, and the tree answers it as the call that
            // makes a thread.
            assert_eq!(state_of("AhkThread"), ahk::surface::State::Value);
            // The row of `NewThread` is a row of the h2: the h1 does not see
            // the name, which is what the binary of the v1-H answers (it
            // refuses the name at the load).
            assert!(
                entries
                    .iter()
                    .all(|entry| !entry.name.eq_ignore_ascii_case("NewThread")),
                "the h1 sees NewThread"
            );
        } else {
            // The row of `AhkExported` is a row of the h1: the h2 does not
            // see the name.
            assert!(
                entries
                    .iter()
                    .all(|entry| !entry.name.eq_ignore_ascii_case("AhkExported")),
                "the h2 sees AhkExported"
            );
            // The tree answers the name the release of the v2-H does not
            // answer as a function of a script.
            assert_eq!(state_of("NewThread"), ahk::surface::State::Value);
        }
    }
}
