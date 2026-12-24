//! The two short names of the files in a turn of a loop of the files.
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
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of a script live in a static, and the
/// runtime writes the defaults of its dialect when it is made. Two cases that
/// run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The folder the desktop of the tests walks.
const THE_FOLDER: &str = "C:\\probe";

/// A desktop that knows the short names of the files it lists.
#[derive(Debug, Default)]
struct TheWindows {
    /// The files the desktop lists, in the order of the turns.
    files: Vec<String>,
    /// The paths the desktop was asked the short path of, in the order of
    /// the questions.
    asked: RefCell<Vec<String>>,
}

impl Clipboard for TheWindows {}
impl Com for TheWindows {}
impl Desktop for TheWindows {}
impl Dialogs for TheWindows {}
impl Hotkeys for TheWindows {}
impl Machine for TheWindows {}
impl Native for TheWindows {}
impl Network for TheWindows {}
impl Pictures for TheWindows {}
impl Sound for TheWindows {}
impl Timers for TheWindows {}
impl Windows for TheWindows {}
impl WindowsChange for TheWindows {}
impl WindowsRead for TheWindows {}

impl Keyboard for TheWindows {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Pointer for TheWindows {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}

impl Screen for TheWindows {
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

impl Processes for TheWindows {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}

impl Files for TheWindows {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok(THE_FOLDER.to_string())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(self.files.clone())
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        self.asked.borrow_mut().push(path.to_string());
        Ok(the_short_form_of(path))
    }
}

/// The short form of a path, the way the machine of the tests writes it.
///
/// Every component of the path is the 8.3 name of it: the first six letters
/// of the name without its spaces, a "~1" and the extension in capitals. A
/// component that already fits an 8.3 name stays as it is, the way the
/// machine leaves the "short.txt" of a folder alone. Measured on the
/// binaries: the "a long name of a file.txt" of a folder is the
/// "ALONGN~1.TXT" of it, and the "short.txt" of it is the "short.txt".
fn the_short_form_of(path: &str) -> String {
    path.split('\\')
        .map(the_short_name_of)
        .collect::<Vec<String>>()
        .join("\\")
}

/// The short name of one component of a path.
fn the_short_name_of(component: &str) -> String {
    // The drive of a path -- the "C:" -- is not the name of a file, and it
    // has no short name of its own.
    if component.is_empty() || component.ends_with(':') {
        return component.to_string();
    }
    let (stem, extension) = match component.rfind('.') {
        Some(at) if at > 0 => (&component[..at], &component[at + 1..]),
        _ => (component, ""),
    };
    let fits = stem.len() <= 8
        && extension.len() <= 3
        && !stem.contains(' ')
        && !extension.contains(' ');
    if fits {
        return component.to_string();
    }
    let letters: String = stem
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let mut answer = format!("{letters}~1");
    if !extension.is_empty() {
        answer.push('.');
        answer.push_str(&extension.to_uppercase());
    }
    answer
}

/// A script of one dialect against the desktop that knows the short names,
/// and the report of it with the paths the desktop was asked about.
fn run_with_the_short_names(
    source: &str,
    dialect: &'static dyn Dialect,
    files: &[&str],
) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(source, dialect).expect("the script of the test loads");
    let mut desktop = TheWindows {
        files: files.iter().map(|file| file.to_string()).collect(),
        asked: RefCell::new(Vec::new()),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    let asked = desktop.asked.into_inner();
    (report, asked)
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
// The two short names of a turn of a loop of the files.
// ---------------------------------------------------------------------------

/// In a turn of a `Loop Files` the two short names of the files are the short
/// name of the file and the short form of the path of the turn.
///
/// Measured on both binaries: the `A_LoopFileShortName` of a turn is the
/// "ALONGN~1.TXT" of a file that is called "a long name of a file.txt", and
/// the `A_LoopFileShortPath` of it is the short form of the path the loop
/// gives -- the path that is relative to the folder the script runs in, so
/// the short name of a file of the folder itself. A name that already fits an
/// 8.3 name is the same in both of them.
#[test]
fn a_turn_of_a_loop_of_the_files_answers_the_two_short_names() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"*.txt\" {\n",
        "    out .= A_LoopFileName \"|\" A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let (report, _asked) = run_with_the_short_names(
            source,
            dialect,
            &[
                "C:\\probe\\a long name of a file.txt",
                "C:\\probe\\short.txt",
            ],
        );
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "a long name of a file.txt|ALONGN~1.TXT|ALONGN~1.TXT\n\
             short.txt|short.txt|short.txt\n",
            "{name}"
        );
    }
}

/// The short path of a turn is the short form of every component of the path
/// of the turn, and the tree asks the machine for each one of them.
///
/// Measured on both binaries: the file of a folder of the folder the script
/// runs in has the short name "INSIDE~1.TXT" and the short path
/// "ALONGF~1\\INSIDE~1.TXT" -- the folder of it is in the short form as well.
/// The tree does not make up a name: it asks the machine for the short path
/// of the folder of the file and then for the short path of the file.
#[test]
fn the_short_path_of_a_turn_shortens_every_folder_of_the_path() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"*.txt\", \"R\" {\n",
        "    out .= A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let (report, asked) = run_with_the_short_names(
            source,
            dialect,
            &["C:\\probe\\a long folder name\\inside the long folder.txt"],
        );
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "INSIDE~1.TXT|ALONGF~1\\INSIDE~1.TXT\n",
            "{name}"
        );
        assert_eq!(
            asked,
            vec![
                "C:\\probe\\a long folder name".to_string(),
                "C:\\probe\\a long folder name\\inside the long folder.txt".to_string(),
            ],
            "{name}"
        );
    }
}

/// The short path of a turn of a loop whose pattern is absolute is the short
/// form of the whole path of the file.
///
/// Measured on both binaries: the path of a turn of a loop whose pattern is
/// absolute is the whole path of the file, and the short path of it is the
/// whole path in the short form -- "C:\\Users\\danalec\\DOCUME~1\\...\\ALONGN~1.TXT"
/// for the file of a folder whose pattern was written with its drive.
#[test]
fn the_short_path_of_a_turn_of_an_absolute_pattern_is_the_whole_short_path() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"C:\\probe\\*.txt\" {\n",
        "    out .= A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let (report, _asked) = run_with_the_short_names(
            source,
            dialect,
            &["C:\\probe\\a long name of a file.txt"],
        );
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(the_output(&report), "C:\\probe\\ALONGN~1.TXT\n", "{name}");
    }
}

/// A folder of a turn of a loop that gives the folders has the short name and
/// the short path of the folder.
///
/// Measured on both binaries: the `Loop Files "*", "D"` of a folder that is
/// called "a long folder name" answers the short name "ALONGF~1" and the
/// short path "ALONGF~1".
#[test]
fn a_folder_of_a_turn_of_a_loop_of_the_files_has_the_two_short_names() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"*\", \"D\" {\n",
        "    out .= A_LoopFileName \"|\" A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let (report, _asked) =
            run_with_the_short_names(source, dialect, &["C:\\probe\\a long folder name"]);
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "a long folder name|ALONGF~1|ALONGF~1\n",
            "{name}"
        );
    }
}

/// The two short names of a turn of the loop of the files of the v1 are the
/// short name of the file and the short form of the path of the turn.
///
/// Measured on the binary of v1.1.37.02: the `Loop, Files, *.txt` of a folder
/// answers the short name "ALONGN~1.TXT" of the file that is called "a long
/// name of a file.txt", and the short path of it is the short form of the
/// path of the turn -- which is relative to the folder the script runs in.
#[test]
fn a_turn_of_the_loop_of_the_files_of_the_v1_answers_the_two_short_names() {
    let source = concat!(
        "out := \"\"\n",
        "Loop, Files, *.txt\n",
        "{\n",
        "  out .= A_LoopFileName \"|\" A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend, %out%, *\n",
    );
    let (report, _asked) = run_with_the_short_names(
        source,
        dialect::v1(),
        &[
            "C:\\probe\\a long name of a file.txt",
            "C:\\probe\\short.txt",
        ],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "a long name of a file.txt|ALONGN~1.TXT|ALONGN~1.TXT\n\
         short.txt|short.txt|short.txt\n"
    );
}

// ---------------------------------------------------------------------------
// The two short names once the loop has ended.
// ---------------------------------------------------------------------------

/// Once the loop has ended the two short names are the empty text again.
///
/// Measured on both binaries: the variables of a loop of the files are there
/// in a turn of the loop and are the empty text once the loop has ended, so
/// the read of the `A_LoopFileShortName` and of the `A_LoopFileShortPath`
/// after the loop is the empty text.
#[test]
fn the_two_short_names_are_the_empty_text_once_the_loop_has_ended() {
    let source = concat!(
        "out := \"\"\n",
        "Loop Files \"*.txt\" {\n",
        "    out .= \"in=\" A_LoopFileShortName \"`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopFileShortName \"][\" A_LoopFileShortPath \"]`n\"\n",
        "FileAppend(out, \"*\")\n",
    );
    for (name, dialect) in the_dialects() {
        let (report, _asked) = run_with_the_short_names(
            source,
            dialect,
            &["C:\\probe\\a long name of a file.txt"],
        );
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            "in=ALONGN~1.TXT\nafter=[][]\n",
            "{name}"
        );
    }
    let source = concat!(
        "out := \"\"\n",
        "Loop, Files, *.txt\n",
        "{\n",
        "  out .= \"in=\" A_LoopFileShortName \"`n\"\n",
        "}\n",
        "out .= \"after=[\" A_LoopFileShortName \"][\" A_LoopFileShortPath \"]`n\"\n",
        "FileAppend, %out%, *\n",
    );
    let (report, _asked) = run_with_the_short_names(
        source,
        dialect::v1(),
        &["C:\\probe\\a long name of a file.txt"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "in=ALONGN~1.TXT\nafter=[][]\n");
}
