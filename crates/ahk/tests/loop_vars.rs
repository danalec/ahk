//! The variables of the loops once the loop has ended, the path of a turn of
//! the v2, and the argument of `IsSet` that the load does not see.
//!
//! Every expectation of this file was measured on the official binaries of
//! v1.1.37.02 (`ahk-v1-headless/bin/AutoHotkeyU64.exe`), of v2.0.33
//! (`ahk-v2-headless/bin/AutoHotkey64.exe`) and of v2.1-alpha.39
//! (`ahk-v2.1-headless/bin/AutoHotkey64.exe`), run as
//! `--headless /ErrorStdOut` in a folder of text files. No script of this file
//! opens a window, launches a program or registers a hotkey: the desktop of
//! the tests answers every question itself.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, TheRegEntry, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of a script live in a static, and the
/// runtime writes the defaults of its dialect when it is made. Two cases that
/// run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The folder the desktop of the tests walks.
const THE_FOLDER: &str = "C:\\probe";

/// The files the desktop lists, in the order of the turns.
const THE_FILES: [&str; 2] = ["C:\\probe\\files\\one.txt", "C:\\probe\\files\\two.txt"];

/// The lines of the file that a loop reads.
const THE_LINES: [&str; 2] = ["alpha", "beta"];

/// A desktop that answers the questions of the loops with fixed answers.
#[derive(Debug, Default)]
struct TheMachine {
    /// The files the desktop lists, in the order of the turns.
    files: Vec<String>,
    /// The lines of the file a loop reads.
    lines: Vec<String>,
    /// The items of the key of the registry a loop walks.
    entries: Vec<TheRegEntry>,
}

impl Clipboard for TheMachine {}
impl Com for TheMachine {}
impl Desktop for TheMachine {}
impl Dialogs for TheMachine {}
impl Hotkeys for TheMachine {}
impl Native for TheMachine {}
impl Network for TheMachine {}
impl Pictures for TheMachine {}
impl Sound for TheMachine {}
impl Timers for TheMachine {}
impl Windows for TheMachine {}
impl WindowsChange for TheMachine {}
impl WindowsRead for TheMachine {}

impl Keyboard for TheMachine {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Pointer for TheMachine {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}

impl Screen for TheMachine {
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
        Err("this fake has no screen".into())
    }
}

impl Processes for TheMachine {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}

impl Files for TheMachine {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok(THE_FOLDER.to_string())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        // A pattern that names nothing gives no turn at all.
        if pattern.contains("nothing") {
            return Ok(Vec::new());
        }
        Ok(self.files.clone())
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        Ok(path.to_string())
    }

    fn read_file(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Ok(self.lines.clone())
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        // The two files of the tests are of a size of their own, so that the
        // size of the turn can be told apart.
        Ok(if path.ends_with("one.txt") { 7 } else { 6 })
    }

    fn file_attributes(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Ok(vec!["A".to_string()])
    }

    fn file_times(&mut self, _path: &str) -> Result<(i64, i64, i64), String> {
        // The first second of 2026, in the seconds of the machine.
        Ok((1_767_225_600, 1_767_225_600, 1_767_225_600))
    }
}

impl Machine for TheMachine {
    fn registry_enumerate(
        &mut self,
        _key: &str,
        _mode: &str,
        _quiet: bool,
    ) -> Result<Vec<TheRegEntry>, String> {
        Ok(self.entries.clone())
    }
}

/// A script of one dialect against the desktop of the tests.
fn run(source: &str, dialect: &'static dyn Dialect) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(source, dialect).expect("the script of the test loads");
    let mut desktop = TheMachine {
        files: THE_FILES.iter().map(|file| file.to_string()).collect(),
        lines: THE_LINES.iter().map(|line| line.to_string()).collect(),
        entries: vec![
            TheRegEntry {
                name: "First".into(),
                kind: "KEY".into(),
                root: "HKEY_CURRENT_USER".into(),
                subkey: "Software".into(),
                modified: "20260101000000".into(),
            },
            TheRegEntry {
                name: "Second".into(),
                kind: "KEY".into(),
                root: "HKEY_CURRENT_USER".into(),
                subkey: "Software".into(),
                modified: "20260101000001".into(),
            },
        ],
    };
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The three dialects that were measured.
fn the_dialects() -> [(&'static str, &'static dyn Dialect); 3] {
    [
        ("v1", dialect::v1()),
        ("v2", dialect::v2()),
        ("v2.1", dialect::v2_1()),
    ]
}

/// The two dialects of the v2 that were measured.
fn the_dialects_of_the_v2() -> [(&'static str, &'static dyn Dialect); 2] {
    [("v2", dialect::v2()), ("v2.1", dialect::v2_1())]
}

/// The variables of a turn of a loop of the files that the v2 carries.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the read of every
/// one of them after the loop is the empty text, and the `A_LoopFileLongPath`
/// is not one of them -- the read of it in the v2 is the failure of a variable
/// that has no value.
const THE_FAMILY_OF_THE_FILES: [&str; 14] = [
    "A_LoopFileFullPath",
    "A_LoopFileName",
    "A_LoopFileExt",
    "A_LoopFileDir",
    "A_LoopFilePath",
    "A_LoopFileShortName",
    "A_LoopFileShortPath",
    "A_LoopFileSize",
    "A_LoopFileSizeKB",
    "A_LoopFileSizeMB",
    "A_LoopFileTimeCreated",
    "A_LoopFileTimeModified",
    "A_LoopFileTimeAccessed",
    "A_LoopFileAttrib",
];

/// The family of the v1: the one of the v2 and the long path.
///
/// Measured on the binary of v1.1.37.02: the `A_LoopFileLongPath` is a
/// variable of the v1 and its read after the loop is the empty text as well.
const THE_FAMILY_OF_THE_FILES_OF_THE_V1: [&str; 15] = [
    "A_LoopFileFullPath",
    "A_LoopFileLongPath",
    "A_LoopFileName",
    "A_LoopFileExt",
    "A_LoopFileDir",
    "A_LoopFilePath",
    "A_LoopFileShortName",
    "A_LoopFileShortPath",
    "A_LoopFileSize",
    "A_LoopFileSizeKB",
    "A_LoopFileSizeMB",
    "A_LoopFileTimeCreated",
    "A_LoopFileTimeModified",
    "A_LoopFileTimeAccessed",
    "A_LoopFileAttrib",
];

/// The lines that read every name of a family after the loop of the v2.
fn the_reads_after_the_loop_of_the_v2(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("out .= \"{name}=[\" {name} \"]`n\"\n"))
        .collect()
}

/// The lines that read every name of a family after the loop of the v1.
fn the_reads_after_the_loop_of_the_v1(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("out .= \"{name}=[\" {name} \"]`n\"\n"))
        .collect()
}

/// What every name of a family answers once the loop has ended.
fn the_empty_family(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| format!("{name}=[]\n"))
        .collect::<Vec<String>>()
        .concat()
}

// ---------------------------------------------------------------------------
// The variables of a loop of the files once the loop has ended.
// ---------------------------------------------------------------------------

/// The variables of a loop of the files are the empty text once the loop has
/// ended.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the variables of a
/// loop of the files are there in a turn of the loop and are the empty text
/// once the loop has ended -- the read of the `A_LoopFileName` after a `Loop
/// Files` is the empty text, and so is the read of every other one of them.
#[test]
fn the_variables_of_a_loop_of_the_files_are_the_empty_text_once_the_loop_has_ended() {
    let source = format!(
        concat!(
            "out := \"\"\n",
            "Loop Files \"files\\*.txt\" {{\n",
            "    out .= \"turn`n\"\n",
            "}}\n",
            "{}",
            "FileAppend(out, \"*\")\n",
        ),
        the_reads_after_the_loop_of_the_v2(&THE_FAMILY_OF_THE_FILES)
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(&source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("turn\nturn\n{}", the_empty_family(&THE_FAMILY_OF_THE_FILES)),
            "{name}"
        );
    }
}

/// The variables of a loop of the files of the v1 are the empty text once the
/// loop has ended.
///
/// Measured on the binary of v1.1.37.02: the read of every variable of the
/// loop after a `Loop, Files` is the empty text, the `A_LoopFileLongPath`
/// among them.
#[test]
fn the_variables_of_a_loop_of_the_files_of_the_v1_are_the_empty_text_once_the_loop_has_ended() {
    let source = format!(
        concat!(
            "out := \"\"\n",
            "Loop, Files, files\\*.txt\n",
            "{{\n",
            "  out .= \"turn`n\"\n",
            "}}\n",
            "{}",
            "FileAppend, %out%, *\n",
        ),
        the_reads_after_the_loop_of_the_v1(&THE_FAMILY_OF_THE_FILES_OF_THE_V1)
    );
    let report = run(&source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        format!(
            "turn\nturn\n{}",
            the_empty_family(&THE_FAMILY_OF_THE_FILES_OF_THE_V1)
        )
    );
}

/// The variables of a loop of the files are the empty text before the first
/// loop has run.
///
/// Measured on the three binaries: the read of every variable of the loop
/// before any loop has run is the empty text.
#[test]
fn the_variables_of_a_loop_of_the_files_are_the_empty_text_before_the_first_loop() {
    for (name, dialect) in the_dialects() {
        let names: &[&str] = if name == "v1" {
            &THE_FAMILY_OF_THE_FILES_OF_THE_V1
        } else {
            &THE_FAMILY_OF_THE_FILES
        };
        let reads = the_reads_after_the_loop_of_the_v2(names);
        let source = if name == "v1" {
            format!("out := \"\"\n{reads}FileAppend, %out%, *\n")
        } else {
            format!("out := \"\"\n{reads}FileAppend(out, \"*\")\n")
        };
        let report = run(&source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), the_empty_family(names), "{name}");
    }
}

/// A loop of the files that took no turn leaves the variables empty.
///
/// Measured on the three binaries: a pattern that names nothing gives no turn
/// at all, and the read of every variable of the loop after it is the empty
/// text.
#[test]
fn a_loop_of_the_files_that_took_no_turn_leaves_the_variables_empty() {
    for (name, dialect) in the_dialects() {
        let names: &[&str] = if name == "v1" {
            &THE_FAMILY_OF_THE_FILES_OF_THE_V1
        } else {
            &THE_FAMILY_OF_THE_FILES
        };
        let reads = the_reads_after_the_loop_of_the_v2(names);
        let source = if name == "v1" {
            format!(
                "out := \"\"\nLoop, Files, files\\*.nothing\n{{\n  out .= \"turn`n\"\n}}\n{reads}FileAppend, %out%, *\n"
            )
        } else {
            format!(
                "out := \"\"\nLoop Files \"files\\*.nothing\" {{\n    out .= \"turn`n\"\n}}\n{reads}FileAppend(out, \"*\")\n"
            )
        };
        let report = run(&source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), the_empty_family(names), "{name}");
    }
}

/// A loop of the files that ends with a `break` leaves the variables empty.
///
/// Measured on the three binaries: the `break` of the first turn ends the
/// loop, and the read of every variable of the loop after it is the empty
/// text.
#[test]
fn a_loop_of_the_files_that_ends_with_a_break_leaves_the_variables_empty() {
    for (name, dialect) in the_dialects() {
        let names: &[&str] = if name == "v1" {
            &THE_FAMILY_OF_THE_FILES_OF_THE_V1
        } else {
            &THE_FAMILY_OF_THE_FILES
        };
        let reads = the_reads_after_the_loop_of_the_v2(names);
        let source = if name == "v1" {
            format!(
                "out := \"\"\nLoop, Files, files\\*.txt\n{{\n  out .= \"turn`n\"\n  break\n}}\n{reads}FileAppend, %out%, *\n"
            )
        } else {
            format!(
                "out := \"\"\nLoop Files \"files\\*.txt\" {{\n    out .= \"turn`n\"\n    break\n}}\n{reads}FileAppend(out, \"*\")\n"
            )
        };
        let report = run(&source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("turn\n{}", the_empty_family(names)),
            "{name}"
        );
    }
}

/// A loop gives back the variables of the turn that was running when it ends.
///
/// Measured on the three binaries: a loop of the files inside a loop of the
/// files gives the name of the file of the outer turn back when it ends, and a
/// loop that parses inside a loop that parses gives the field of the outer
/// turn back -- the variables of a loop are not left at the value of the last
/// turn of the loop that ended, they are the ones that were there before it.
#[test]
fn a_loop_gives_back_the_variables_of_the_turn_that_was_running() {
    let files_in_files = concat!(
        "out := \"\"\n",
        "Loop Files \"files\\*.txt\" {\n",
        "    out .= \"outer=[\" A_LoopFileName \"]`n\"\n",
        "    Loop Files \"files\\inside\\*.txt\" {\n",
        "        out .= \"  inner=[\" A_LoopFileName \"]`n\"\n",
        "    }\n",
        "    out .= \"back=[\" A_LoopFileName \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopFileName \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(files_in_files, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            concat!(
                "outer=[one.txt]\n",
                "  inner=[one.txt]\n",
                "  inner=[two.txt]\n",
                "back=[one.txt]\n",
                "outer=[two.txt]\n",
                "  inner=[one.txt]\n",
                "  inner=[two.txt]\n",
                "back=[two.txt]\n",
                "after=[]\n",
            ),
            "{name}"
        );
    }
    let parse_in_parse = concat!(
        "out := \"\"\n",
        "Loop Parse \"a,b\" {\n",
        "    out .= \"outer=[\" A_LoopField \"]`n\"\n",
        "    Loop Parse \"x\" {\n",
        "        out .= \"  inner=[\" A_LoopField \"]`n\"\n",
        "    }\n",
        "    out .= \"back=[\" A_LoopField \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopField \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(parse_in_parse, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            concat!(
                "outer=[a]\n",
                "  inner=[x]\n",
                "back=[a]\n",
                "outer=[,]\n",
                "  inner=[x]\n",
                "back=[,]\n",
                "outer=[b]\n",
                "  inner=[x]\n",
                "back=[b]\n",
                "after=[]\n",
            ),
            "{name}"
        );
    }
}

/// A loop gives back the variables of its own family only.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: a loop that parses
/// inside a loop of the files leaves the name of the file of the outer turn
/// alone and gives the field back, and a loop of the files inside a loop that
/// parses leaves the field of the outer turn alone and gives the name of the
/// file back.
#[test]
fn a_loop_gives_back_the_variables_of_its_own_family_only() {
    let files_outer = concat!(
        "out := \"\"\n",
        "Loop Files \"files\\*.txt\" {\n",
        "    Loop Parse \"a,b\" {\n",
        "        out .= \"  inner=[\" A_LoopField \"]`n\"\n",
        "    }\n",
        "    out .= \"back=[\" A_LoopFileName \"][\" A_LoopField \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopFileName \"][\" A_LoopField \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(files_outer, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            concat!(
                "  inner=[a]\n",
                "  inner=[,]\n",
                "  inner=[b]\n",
                "back=[one.txt][]\n",
                "  inner=[a]\n",
                "  inner=[,]\n",
                "  inner=[b]\n",
                "back=[two.txt][]\n",
                "after=[][]\n",
            ),
            "{name}"
        );
    }
    let parse_outer = concat!(
        "out := \"\"\n",
        "Loop Parse \"a,b\" {\n",
        "    Loop Files \"files\\*.txt\" {\n",
        "        out .= \"  inner=[\" A_LoopFileName \"]`n\"\n",
        "    }\n",
        "    out .= \"back=[\" A_LoopField \"][\" A_LoopFileName \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopField \"][\" A_LoopFileName \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(parse_outer, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            concat!(
                "  inner=[one.txt]\n",
                "  inner=[two.txt]\n",
                "back=[a][]\n",
                "  inner=[one.txt]\n",
                "  inner=[two.txt]\n",
                "back=[,][]\n",
                "  inner=[one.txt]\n",
                "  inner=[two.txt]\n",
                "back=[b][]\n",
                "after=[][]\n",
            ),
            "{name}"
        );
    }
}

// ---------------------------------------------------------------------------
// The variables of the other loops once the loop has ended.
// ---------------------------------------------------------------------------

/// The field of a loop that parses is the empty text once the loop has ended.
///
/// Measured on the three binaries: the read of the `A_LoopField` after a
/// `Loop Parse` is the empty text.
#[test]
fn the_field_of_a_loop_that_parses_is_the_empty_text_once_the_loop_has_ended() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Parse \"a,b\" {\n",
        "    out .= \"in=[\" A_LoopField \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopField \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "in=[a]\nin=[,]\nin=[b]\nafter=[]\n",
            "{name}"
        );
    }
    let source = concat!(
        "text := \"a,b\"\n",
        "out := \"\"\n",
        "Loop, Parse, text\n",
        "{\n",
        "  out .= \"in=[\" A_LoopField \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopField \"]`n\"\n",
        "FileAppend, %out%, *\n",
    );
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "in=[a]\nin=[,]\nin=[b]\nafter=[]\n");
}

/// The line of a loop that reads is the empty text once the loop has ended.
///
/// Measured on the three binaries: the read of the `A_LoopReadLine` after a
/// `Loop Read` is the empty text.
#[test]
fn the_line_of_a_loop_that_reads_is_the_empty_text_once_the_loop_has_ended() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Read \"files\\one.txt\" {\n",
        "    out .= \"in=[\" A_LoopReadLine \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopReadLine \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "in=[alpha]\nin=[beta]\nafter=[]\n",
            "{name}"
        );
    }
    let source = concat!(
        "out := \"\"\n",
        "Loop, Read, files\\one.txt\n",
        "{\n",
        "  out .= \"in=[\" A_LoopReadLine \"]`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopReadLine \"]`n\"\n",
        "FileAppend, %out%, *\n",
    );
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "in=[alpha]\nin=[beta]\nafter=[]\n");
}

/// The variables of a loop of the registry are the empty text once the loop
/// has ended.
///
/// Measured on the three binaries: the read of the `A_LoopRegName`, of the
/// `A_LoopRegType`, of the `A_LoopRegKey` and of the
/// `A_LoopRegTimeModified` after a `Loop Reg` is the empty text, and the v1
/// carries the `A_LoopRegSubKey` as well -- the v2 has no such variable, and
/// the read of it in the v2 is the failure of a variable that has no value.
#[test]
fn the_variables_of_a_loop_of_the_registry_are_the_empty_text_once_the_loop_has_ended() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Reg \"HKCU\\Software\", \"K\" {\n",
        "    out .= \"in=[\" A_LoopRegName \"]`n\"\n",
        "}\n",
        "out .= \"Name=[\" A_LoopRegName \"]`n\"\n",
        "out .= \"Type=[\" A_LoopRegType \"]`n\"\n",
        "out .= \"Key=[\" A_LoopRegKey \"]`n\"\n",
        "out .= \"Time=[\" A_LoopRegTimeModified \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "in=[First]\nin=[Second]\nName=[]\nType=[]\nKey=[]\nTime=[]\n",
            "{name}"
        );
    }
    let source = concat!(
        "out := \"\"\n",
        "Loop, Reg, HKCU\\Software, K\n",
        "{\n",
        "  out .= \"in=[\" A_LoopRegName \"]`n\"\n",
        "}\n",
        "out .= \"Name=[\" A_LoopRegName \"]`n\"\n",
        "out .= \"Type=[\" A_LoopRegType \"]`n\"\n",
        "out .= \"Key=[\" A_LoopRegKey \"]`n\"\n",
        "out .= \"SubKey=[\" A_LoopRegSubKey \"]`n\"\n",
        "out .= \"Time=[\" A_LoopRegTimeModified \"]`n\"\n",
        "FileAppend, %out%, *\n",
    );
    let report = run(source, dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "in=[First]\nin=[Second]\nName=[]\nType=[]\nKey=[]\nSubKey=[]\nTime=[]\n"
    );
}

/// The v2 has no `A_LoopRegSubKey`.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the read of the
/// `A_LoopRegSubKey` is refused with the reason of a variable that has no
/// value, in a turn of the loop and after it.
#[test]
fn the_v2_has_no_sub_key_of_the_loop_of_the_registry() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Reg \"HKCU\\Software\", \"K\" {\n",
        "    out .= \"in=[\" A_LoopRegSubKey \"]`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(!report.ok, "{name}: the script was expected to fail");
        let error = report.error.unwrap_or_default();
        assert!(
            error.starts_with("This global variable has not been assigned a value."),
            "{name}: the reason is {error}"
        );
    }
}

// ---------------------------------------------------------------------------
// The path and the folder of a turn of the v2.
// ---------------------------------------------------------------------------

/// The `A_LoopFilePath` and the `A_LoopFileDir` of a turn of the v2 are the
/// path of the turn and the folder of it.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the
/// `A_LoopFilePath` is the path of the file of the turn -- relative to the
/// folder the script runs in when the pattern of the loop is relative, and
/// whole when the pattern is absolute -- with the extension of the file in it,
/// and the `A_LoopFileDir` is the folder of that path, which is the empty text
/// when the file is in the folder the script runs in.
#[test]
fn the_path_and_the_folder_of_a_turn_of_the_v2_are_the_path_of_the_turn() {
    let cases = [
        // A pattern that is relative: the path is relative to the folder the
        // script runs in, and it carries the extension.
        (
            "files\\*.txt",
            "C:\\probe\\files\\one.txt",
            "files\\one.txt|files",
        ),
        // A pattern that is absolute: the path is the whole one.
        (
            "C:\\probe\\files\\*.txt",
            "C:\\probe\\files\\one.txt",
            "C:\\probe\\files\\one.txt|C:\\probe\\files",
        ),
        // A file of the folder the script runs in: the folder of the path is
        // the empty text.
        ("*.txt", "C:\\probe\\one.txt", "one.txt|"),
        // A file of a folder of the folder the script runs in.
        (
            "files\\*.txt",
            "C:\\probe\\files\\inside\\three.txt",
            "files\\inside\\three.txt|files\\inside",
        ),
        // A folder of a turn of a loop that gives the folders.
        ("files\\*", "C:\\probe\\files\\inside", "files\\inside|files"),
    ];
    for (pattern, file, answer) in cases {
        let source = format!(
            concat!(
                "out := \"\"\n",
                "Loop Files \"{pattern}\" {{\n",
                "    out .= A_LoopFilePath \"|\" A_LoopFileDir \"`n\"\n",
                "}}\n",
                "FileAppend(out, \"*\")\n",
            ),
            pattern = pattern
        );
        for (name, dialect) in the_dialects_of_the_v2() {
            let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
            let statements =
                ahk::parse_with(&source, dialect).expect("the script of the test loads");
            let mut desktop = TheMachine {
                files: vec![file.to_string()],
                lines: Vec::new(),
                entries: Vec::new(),
            };
            let report = Runtime::new(&mut desktop, Duration::from_secs(10))
                .with_dialect(dialect)
                .run(&statements);
            assert!(report.ok, "{name} {pattern}: {:?}", report.error);
            assert_eq!(
                the_output(&report),
                format!("{answer}\n"),
                "{name} {pattern}"
            );
        }
    }
}

/// The size, the attributes and the times of a turn of the v2 are the ones of
/// the file of the turn.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: a turn of a `Loop
/// Files` carries the `A_LoopFileSize`, the `A_LoopFileSizeKB`, the
/// `A_LoopFileSizeMB`, the `A_LoopFileAttrib` and the three times of the file,
/// and the times are the fourteen digits of the local time of the machine.
#[test]
fn the_size_the_attributes_and_the_times_of_a_turn_of_the_v2_are_the_ones_of_the_file() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"files\\*.txt\" {\n",
        "    out .= A_LoopFileSize \"|\" A_LoopFileSizeKB \"|\" A_LoopFileSizeMB \"|\" A_LoopFileAttrib \"|\" A_LoopFileTimeCreated \"|\" A_LoopFileTimeModified \"|\" A_LoopFileTimeAccessed \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(report.ok, "{name}: {:?}", report.error);
        let text = the_output(&report);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{name}: the output is {text}");
        for (line, size) in lines.iter().zip(["7", "6"]) {
            let pieces: Vec<&str> = line.split('|').collect();
            assert_eq!(pieces.len(), 7, "{name}: the line is {line}");
            assert_eq!(pieces[0], size, "{name}");
            assert_eq!(pieces[1], "0", "{name}");
            assert_eq!(pieces[2], "0", "{name}");
            assert_eq!(pieces[3], "A", "{name}");
            for stamp in &pieces[4..7] {
                assert_eq!(stamp.len(), 14, "{name}: the stamp is {stamp}");
                assert!(
                    stamp.chars().all(|letter| letter.is_ascii_digit()),
                    "{name}: the stamp is {stamp}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The argument of `IsSet` that the load does not see: the spread.
// ---------------------------------------------------------------------------

/// The v2 refuses the argument that a spread gives, at the run.
///
/// Measured on the binary of v2.0.33: the load takes the spread of an
/// argument, and the run refuses the value that it gives with the words of a
/// parameter that wants a variable reference -- the kind of the value is named
/// and the value itself is in the `Specifically:`, and a value that has no
/// text of its own -- an object, a function -- is named without it. A spread
/// that gives two arguments is the arity, and one that gives none is it too.
#[test]
fn the_v2_refuses_the_argument_that_a_spread_gives_at_the_run() {
    let cases = [
        (
            "a := [1]",
            "Parameter #1 of IsSet requires a variable reference, but received an Integer.\n     Specifically: 1",
        ),
        (
            "a := [\"x\"]",
            "Parameter #1 of IsSet requires a variable reference, but received a String.\n     Specifically: x",
        ),
        (
            "a := [{}]",
            "Parameter #1 of IsSet requires a variable reference, but received an Object.",
        ),
    ];
    for (setup, reason) in cases {
        let source = format!("{setup}\nFileAppend(\"[\" IsSet(a*) \"]\", \"*\")\n");
        let report = run(&source, dialect::v2());
        assert!(!report.ok, "the script of {setup} was expected to fail");
        assert_eq!(report.error.as_deref(), Some(reason), "the setup is {setup}");
    }
    // A spread that gives two arguments and one that gives none are the arity
    // of the call.
    for (setup, reason) in [
        ("a := [1, 2]", "Too many parameters passed to function."),
        ("a := []", "Too few parameters passed to function."),
    ] {
        let source = format!("{setup}\nFileAppend(\"[\" IsSet(a*) \"]\", \"*\")\n");
        let report = run(&source, dialect::v2());
        assert!(!report.ok, "the script of {setup} was expected to fail");
        let error = report.error.unwrap_or_default();
        assert!(
            error.starts_with(reason),
            "the setup is {setup} and the reason is {error}"
        );
    }
}

/// The v2.1 answers one for the argument that a spread gives.
///
/// Measured on the binary of v2.1-alpha.39: `IsSet(a*)` of an array of one
/// item answers one, whatever the item is, and the spread that gives no
/// argument at all answers zero -- the v2.1 takes the call with no parameter.
/// A spread that gives two arguments is still the arity.
#[test]
fn the_v21_answers_one_for_the_argument_that_a_spread_gives() {
    for setup in ["a := [1]", "a := [0]", "a := [\"x\"]", "a := [{}]"] {
        let source = format!("{setup}\nFileAppend(\"[\" IsSet(a*) \"]\", \"*\")\n");
        let report = run(&source, dialect::v2_1());
        assert!(report.ok, "the setup is {setup}: {:?}", report.error);
        assert_eq!(the_output(&report), "[1]", "the setup is {setup}");
    }
    let source = "a := []\nFileAppend(\"[\" IsSet(a*) \"]\", \"*\")\n";
    let report = run(source, dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[0]");
    let source = "a := [1, 2]\nFileAppend(\"[\" IsSet(a*) \"]\", \"*\")\n";
    let report = run(source, dialect::v2_1());
    assert!(!report.ok, "the script was expected to fail");
    let error = report.error.unwrap_or_default();
    assert!(
        error.starts_with("Too many parameters passed to function."),
        "the reason is {error}"
    );
}

/// The v2 answers one for a function that is the argument of `IsSet`.
///
/// Measured on the binary of v2.0.33: the load takes the function that is the
/// argument, and the run answers one -- a function is a value that is there.
#[test]
fn the_v2_answers_one_for_a_function_that_is_the_argument() {
    let source = "FileAppend(\"[\" IsSet((x) => x) \"]\", \"*\")\n";
    let report = run(source, dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[1]");
}

// ---------------------------------------------------------------------------
// The argument of `IsSet` that is the name that the script builds.
// ---------------------------------------------------------------------------

/// `IsSet` of a name that the script builds asks whether the variable of that
/// name has a value.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `%y%` that is
/// the argument of `IsSet` is not read -- the question is asked of the
/// variable whose name is the value of `y`. The answer is zero when that
/// variable has no value and one when it has one, and a built-in variable is
/// a variable that has a value.
#[test]
fn the_v2_answers_whether_the_variable_of_the_name_that_the_script_builds_has_a_value() {
    let cases = [
        // The name is a number: there is no variable of that name.
        ("y := 1", "0"),
        // The name is the name of a variable that has no value.
        ("y := \"z\"", "0"),
        // The name is the name of a variable that has a value.
        ("y := \"z\"\nz := 5", "1"),
        // A built-in variable is a variable that has a value.
        ("y := \"A_ScriptDir\"", "1"),
        ("y := \"A_Index\"", "1"),
    ];
    for (setup, answer) in cases {
        let source = format!("{setup}\nFileAppend(IsSet(%y%), \"*\")\n");
        for (name, dialect) in the_dialects_of_the_v2() {
            let report = run(&source, dialect);
            assert!(report.ok, "{name} {setup}: {:?}", report.error);
            assert_eq!(the_output(&report), answer, "{name} {setup}");
        }
    }
}

/// The read of the name that the script builds fails when it has no value.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the `%x%` of an `x`
/// that was never given a value is the failure of the read of `x` -- `IsSet`
/// does not answer zero for it, the script fails.
#[test]
fn the_read_of_the_name_that_the_script_builds_fails_when_it_has_no_value() {
    let source = "FileAppend(IsSet(%x%), \"*\")\n";
    for (name, dialect) in the_dialects_of_the_v2() {
        let report = run(source, dialect);
        assert!(!report.ok, "{name}: the script was expected to fail");
        let error = report.error.unwrap_or_default();
        assert!(
            error.starts_with("This global variable has not been assigned a value."),
            "{name}: the reason is {error}"
        );
    }
}
