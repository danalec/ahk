//! `IsSet` of a name that the read of it finds, the two short names of the
//! files outside a loop, and the hole of a call of the v1 in the array of the
//! rest.
//!
//! Every expectation of this file was measured on the official binaries of
//! v1.1.37.02 (`ahk-v1-headless/bin/AutoHotkeyU64.exe`), of v2.0.33
//! (`ahk-v2-headless/bin/AutoHotkey64.exe`) and of v2.1-alpha.39
//! (`ahk-v2.1-headless/bin/AutoHotkey64.exe`), run as
//! `--headless /ErrorStdOut`. No script of this file opens a window, launches
//! a program or registers a hotkey: the desktop of the tests answers every
//! question itself.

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
        Err("this fake has no processes".into())
    }

    fn launch_shown(
        &mut self,
        _command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        Err("this fake has no processes".into())
    }

    fn run_and_wait_shown(
        &mut self,
        _command: &str,
        _working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        Err("this fake has no processes".into())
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
// `IsSet` of a name that the read of it finds.
// ---------------------------------------------------------------------------

/// `IsSet` of the name of a global variable is one inside a function, and the
/// read of the name there is the value of the global.
///
/// Measured on both binaries: the `f()` of a script that holds the global
/// `g := 1` answers `IsSet(g) "|" g` as `1|1`. The reference of the argument
/// of `IsSet` is made with the scope the write of the name goes to -- the
/// scope of the function -- and the read of a name is not the read of that
/// scope alone: a name the function does not hold is read in the scope of the
/// script.
#[test]
fn the_is_set_of_a_global_name_inside_a_function_is_one() {
    let source = concat!(
        "g := 1\n",
        "f() {\n",
        "    return IsSet(g) \"|\" g\n",
        "}\n",
        "FileAppend(f(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|1", "{name}");
    }
}

/// `IsSet` of the name of a global variable is one inside a fat arrow
/// function too, and the read of the name there is the value of the global.
///
/// Measured on both binaries: the `arrow()` of the same script answers
/// `IsSet(g) "|" g` as `1|1`.
#[test]
fn the_is_set_of_a_global_name_inside_a_fat_arrow_function_is_one() {
    let source = concat!(
        "g := 1\n",
        "arrow := () => IsSet(g) \"|\" g\n",
        "FileAppend(arrow(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|1", "{name}");
    }
}

/// `IsSet` of the name of a function is one.
///
/// Measured on both binaries: the `IsSet(Fn)` of a function that the script
/// wrote is `1`, the way the read of the name is the function itself.
#[test]
fn the_is_set_of_the_name_of_a_function_is_one() {
    let source = concat!(
        "Fn() {\n",
        "    return 1\n",
        "}\n",
        "f() {\n",
        "    return IsSet(Fn)\n",
        "}\n",
        "FileAppend(f(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1", "{name}");
    }
}

/// A static of the function is set, and so is the global of the same call.
///
/// Measured on both binaries: the `f7()` of a script that holds the global
/// `g := 1` and declares `static s := 7` answers `IsSet(s) "|" IsSet(g)` as
/// `1|1`.
#[test]
fn a_static_of_the_function_and_a_global_are_both_set() {
    let source = concat!(
        "g := 1\n",
        "f7() {\n",
        "    static s := 7\n",
        "    return IsSet(s) \"|\" IsSet(g)\n",
        "}\n",
        "FileAppend(f7(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "1|1", "{name}");
    }
}

/// A name that the read of it finds no value for is not set: a name the
/// function declares local and never writes, and a name that no scope holds.
///
/// Measured on both binaries: the `IsSet(g)` of a function that declares
/// `local g` and never writes it is `0` -- the global `g` of the script is not
/// the one that is asked -- and the `IsSet(never)` of a name that no scope
/// holds is `0` in a function and in a fat arrow function.
#[test]
fn a_name_that_the_read_finds_no_value_for_is_not_set() {
    let source = concat!(
        "g := 1\n",
        "f2() {\n",
        "    local g\n",
        "    return IsSet(g)\n",
        "}\n",
        "f5() {\n",
        "    return IsSet(never)\n",
        "}\n",
        "arrow := () => IsSet(never)\n",
        "FileAppend(f2() \"|\" f5() \"|\" arrow(), \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "0|0|0", "{name}");
    }
}

// ---------------------------------------------------------------------------
// The two short names of the files outside a loop.
// ---------------------------------------------------------------------------

/// Outside a `Loop Files` the read of the two short names of the files is the
/// empty text.
///
/// Measured on both binaries: before any loop has run, the read of the
/// `A_LoopFileShortName` and of the `A_LoopFileShortPath` is the empty text,
/// and `IsSet` of each of them is one.
#[test]
fn the_short_names_of_the_files_are_the_empty_text_before_a_loop() {
    let source = concat!(
        "out := \"\"\n",
        "out .= \"shortname=[\" A_LoopFileShortName \"]`n\"\n",
        "out .= \"shortpath=[\" A_LoopFileShortPath \"]`n\"\n",
        "out .= \"isSet=\" IsSet(A_LoopFileShortName) \"|\" IsSet(A_LoopFileShortPath) \"`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "shortname=[]\nshortpath=[]\nisSet=1|1\n",
            "{name}"
        );
    }
}

/// After a `Loop Files` has run the read of the two names is the empty text
/// again.
///
/// Measured on both binaries: the loop variables of the files are there in a
/// turn of the loop and are the empty text once the loop has ended, so the
/// read of the `A_LoopFileShortName` after the loop is the empty text and
/// `IsSet` of it is one. The tree kept the reason of the turn after the loop
/// had ended, and refused the read.
#[test]
fn the_short_names_of_the_files_are_the_empty_text_after_a_loop() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files, \"*.txt\" {\n",
        "    out .= \"in=\" A_LoopFileName \"`n\"\n",
        "}\n",
        "out .= \"shortname=[\" A_LoopFileShortName \"]`n\"\n",
        "out .= \"shortpath=[\" A_LoopFileShortPath \"]`n\"\n",
        "out .= \"isSet=\" IsSet(A_LoopFileShortName) \"|\" IsSet(A_LoopFileShortPath) \"`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let report = run_with(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "in=one.txt\nshortname=[]\nshortpath=[]\nisSet=1|1\n",
            "{name}"
        );
    }
}

// ---------------------------------------------------------------------------
// The hole of a call of the v1 in the array of the rest.
// ---------------------------------------------------------------------------

/// The hole of a call that goes through a value is an item of the array of the
/// rest that is not there.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(1,2,,3)` of a
/// `F(a, b="d", c*)` gives a rest of two places -- `Length()` counts the place
/// of the hole and `Count()` does not -- the `for` over it skips the place,
/// `MinIndex()` and `MaxIndex()` are the two and the two, `HasKey(1)` is zero,
/// and the read of the place is the empty text. The tree wrote the empty text
/// into the place, and the `for` gave a turn for it.
#[test]
fn the_hole_of_a_call_is_an_item_of_the_rest_that_is_not_there() {
    let source = concat!(
        "F(a, b=\"d\", c*) {\n",
        "  s := \"len=\" c.Length() \" count=\" c.Count() \" min=\" c.MinIndex() ",
        "\" max=\" c.MaxIndex() \" items=\"\n",
        "  for i, v in c\n",
        "    s .= \"|\" i \"=\" v\n",
        "  s .= \" haskey1=\" c.HasKey(1) \" haskey2=\" c.HasKey(2)\n",
        "  s .= \" c1=[\" c[1] \"] c2=[\" c[2] \"]\"\n",
        "  return s\n",
        "}\n",
        "g := Func(\"F\")\n",
        "FileAppend, % g.Call(1,2,,3) \"`n\", *\n",
    );
    let report = run_with(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "len=2 count=1 min=2 max=2 items=|2=3 haskey1=0 haskey2=1 c1=[] c2=[3]\n"
    );
}

/// The hole of a call of a method is an item of the array of the rest that is
/// not there, the way it is for a call that goes through a value.
///
/// Measured on the binary of v1.1.37.02: the `o.Method(1,2,,3)` of a
/// `Method(a, b="d", c*)` gives a rest of two places, `Length()` counts the
/// place of the hole, `Count()` does not, and the `for` over it skips the
/// place.
#[test]
fn the_hole_of_a_method_call_is_an_item_of_the_rest_that_is_not_there() {
    let source = concat!(
        "class C {\n",
        "  Method(a, b=\"d\", c*) {\n",
        "    s := \"M len=\" c.Length() \" count=\" c.Count() \" items=\"\n",
        "    for i, v in c\n",
        "      s .= \"|\" i \"=\" v\n",
        "    return s\n",
        "  }\n",
        "}\n",
        "o := new C\n",
        "FileAppend, % o.Method(1,2,,3) \"`n\", *\n",
    );
    let report = run_with(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "M len=2 count=1 items=|2=3\n");
}

/// The hole of a call that comes after the arguments the function takes is an
/// item of the array of the rest that is not there, and a call without a hole
/// gives every item of the rest a value.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(1,2,3,,4)` of a
/// `F(a, b="d", c*)` gives a rest of three places with the hole in the second
/// one -- the `for` gives the first and the third -- and the `g.Call(1,2,3,4)`
/// gives a rest of two items that are all there.
#[test]
fn the_hole_that_comes_after_the_arguments_of_the_function_is_an_item_that_is_not_there() {
    let source = concat!(
        "F(a, b=\"d\", c*) {\n",
        "  s := \"len=\" c.Length() \" count=\" c.Count() \" items=\"\n",
        "  for i, v in c\n",
        "    s .= \"|\" i \"=\" v\n",
        "  return s\n",
        "}\n",
        "g := Func(\"F\")\n",
        "FileAppend, % g.Call(1,2,3,,4) \"`n\", *\n",
        "FileAppend, % g.Call(1,2,3,4) \"`n\", *\n",
    );
    let report = run_with(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "len=3 count=2 items=|1=3|3=4\nlen=2 count=2 items=|1=3|2=4\n"
    );
}
