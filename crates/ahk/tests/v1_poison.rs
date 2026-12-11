//! The poison of the list of the v1 that holds nothing, and the failures of
//! the commands of the files of the v1.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-headless/bin/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
//! what runs, what is answered and what the `ErrorLevel` is. When the binary
//! and the tree disagree, the binary is the authority.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that does nothing, and that answers the questions of the files
/// the way the test asks it to.
struct Fake {
    /// The files that the pattern of a command names.
    files: Vec<String>,
    /// Whether the name of a file names nothing at all.
    names_nothing: bool,
}

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Files for Fake {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok("C:\\work".to_string())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        // The mode that asks for the folders is the one that carries the "D",
        // and the fake has no folder at all.
        if mode.contains('D') {
            return Ok(Vec::new());
        }
        Ok(self.files.clone())
    }

    fn attributes_of_the_pattern(
        &mut self,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        if self.names_nothing {
            return Ok(Vec::new());
        }
        Ok(vec!["A".to_string()])
    }
}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}
impl Processes for Fake {
    fn run(&mut self, _program: &str, _arguments: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _name: &str) -> Result<String, String> {
        Err("this fake has no screen".into())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no screen".into())
    }
}
impl Dialogs for Fake {
    fn msg_box_with_the_timeout(
        &mut self,
        _text: &str,
        _title: &str,
        _options: i64,
        _timeout: Option<f64>,
    ) -> Result<String, String> {
        Ok("OK".to_string())
    }
}

/// Run a script of the v1 on a desktop whose pattern names two files, and
/// answer with the report.
fn run(script: &str) -> Report {
    let mut desktop = Fake {
        files: vec!["C:\\work\\a.txt".to_string(), "C:\\work\\b.txt".to_string()],
        names_nothing: false,
    };
    run_on(&mut desktop, script)
}

/// Run a script of the v1 on the desktop that the test gives, and answer
/// with the report.
fn run_on(desktop: &mut Fake, script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    Runtime::new(desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The functions, the class and the object of the scripts of the poison.
const THE_HEAD: &str = concat!(
    "F() {\n  FileAppend, % \"F;\", *\n  return \"f\"\n}\n",
    "G() {\n  FileAppend, % \"G;\", *\n  return \"g\"\n}\n",
    "class C {\n  Method() {\n    FileAppend, % \"M;\", *\n    return \"m\"\n  }\n}\n",
    "f := new C\n",
);

/// Run the expression and answer what the script wrote: what ran, in order,
/// and the value of `x`.
fn the_answer_of_the_expression(expression: &str) -> String {
    let script = format!(
        "{THE_HEAD}x := {expression}\nFileAppend, % \"[\" x \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{expression}: {:?}", report.error);
    the_output(&report)
}

/// The operand that comes after a list that holds nothing still runs.
///
/// Measured on the binary of v1.1.37.02: the v1 reads the list that holds
/// nothing -- the `()` and the `(())` -- as the operand that is not there of
/// the operation that holds it, and the operand that comes after it runs:
/// the `() + F()` runs `F()`, and so do the `() * F()`, the `() . F()`,
/// the `() = F()`, the `() / F()`, the `(() + F())`, the `() + F() + ()`,
/// the `() . f.Method()` and the `() + f.Method()`. The value of the
/// operation is blank. The tree stopped at the list and made no call.
#[test]
fn the_operand_that_follows_a_list_that_holds_nothing_runs() {
    for (expression, answer) in [
        ("() + F()", "F;[]\n"),
        ("() * F()", "F;[]\n"),
        ("() . F()", "F;[]\n"),
        ("() = F()", "F;[]\n"),
        ("() / F()", "F;[]\n"),
        ("() < F()", "F;[]\n"),
        ("(() + F())", "F;[]\n"),
        ("() + F() + ()", "F;[]\n"),
        ("() . f.Method()", "M;[]\n"),
        ("() + f.Method()", "M;[]\n"),
        ("(()) + F()", "F;[]\n"),
        ("((())) + F()", "F;[]\n"),
        ("(()) . f.Method()", "M;[]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// The line stops after the operand that follows the list that holds
/// nothing.
///
/// Measured on the binary of v1.1.37.02: the operand that comes after the
/// list is the whole operand of the operation that holds the list -- the
/// `() + F() * G()` runs `F()` and `G()` --, and nothing that comes after
/// that operand runs: the `() + F() + G()` runs `F()` alone, the
/// `() . F() . G()` runs `F()` alone, and the `() + 1 + 2 + F()` runs
/// nothing at all.
#[test]
fn the_line_stops_after_the_operand_that_follows_the_list() {
    for (expression, answer) in [
        ("() + F() + G()", "F;[]\n"),
        ("() . F() . G()", "F;[]\n"),
        ("() + F() * G()", "F;G;[]\n"),
        ("() + 1 + 2 + F()", "[]\n"),
        ("() + () + F()", "[]\n"),
        ("() + F() + () + G()", "F;[]\n"),
        ("() + (F() + G()) + G()", "F;G;[]\n"),
        ("F() + () + G()", "F;[]\n"),
        ("(() + F()) + G()", "F;[]\n"),
        ("() + F() + (y := 1)", "F;[]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// The `&&` and the `||` of a list that holds nothing answer the truth of
/// the side that comes after it.
///
/// Measured on the binary of v1.1.37.02: the `() && 0` is `0`, the
/// `() && 1` is `1`, the `() || 0` is `0`, the `() && F()` runs `F()` and
/// answers `1`, and the line goes on: the `() && F() && G()` runs both and
/// the `() || F() || G()` runs `F()` alone. The right side that is a list
/// that holds nothing poisons the operation: the `() && ()` is blank. The
/// tree answered the blank text and made no call.
#[test]
fn the_and_and_the_or_of_a_list_that_holds_nothing_answer_the_truth_of_the_right_side() {
    for (expression, answer) in [
        ("() && 0", "[0]\n"),
        ("() && 1", "[1]\n"),
        ("() || 0", "[0]\n"),
        ("() || 1", "[1]\n"),
        ("() && \"\"", "[0]\n"),
        ("() || \"\"", "[0]\n"),
        ("() && \"f\"", "[1]\n"),
        ("() && F()", "F;[1]\n"),
        ("() || F()", "F;[1]\n"),
        ("() && F() && G()", "F;G;[1]\n"),
        ("() || F() || G()", "F;[1]\n"),
        ("() && F() + G()", "F;G;[0]\n"),
        ("() && ()", "[]\n"),
        ("() || ()", "[]\n"),
        ("(()) && F()", "F;[1]\n"),
        ("(()) || F()", "F;[1]\n"),
        ("(() && F()) + G()", "F;G;[]\n"),
        ("(() && 0) . F()", "F;[0f]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// The ternary of a list that holds nothing takes the branch that comes
/// after it.
///
/// Measured on the binary of v1.1.37.02: the `() ? F() : 1` runs `F()` and
/// answers what `F()` answers, the `() ? 1 : F()` answers `1` and does not
/// run `F()`, the `() ? F() : G()` runs `F()` alone and the
/// `() ? F() + G() : 1` runs both. The line goes on: the
/// `(() ? F() : 1) . G()` is `fg`. The branch that is a list that holds
/// nothing poisons the ternary: the `() ? () : 1` is blank and stops the
/// line. The tree answered the blank text and made no call.
#[test]
fn the_ternary_of_a_list_that_holds_nothing_takes_the_branch_that_follows_it() {
    for (expression, answer) in [
        ("() ? F() : 1", "F;[f]\n"),
        ("() ? 1 : 2", "[1]\n"),
        ("() ? 1 : F()", "[1]\n"),
        ("() ? F() : G()", "F;[f]\n"),
        ("() ? F() + G() : 1", "F;G;[]\n"),
        ("() ? f.Method() : 1", "M;[m]\n"),
        ("() ? (F()) : 2", "F;[f]\n"),
        ("() ? () : 1", "[]\n"),
        ("() ? () : F()", "[]\n"),
        ("1 ? () : F()", "[]\n"),
        ("(()) ? F() : 1", "F;[f]\n"),
        ("(() ? F() : 1) . G()", "F;G;[fg]\n"),
        ("(() ? F() : 1) + (y := 1)", "F;[]\n"),
        ("(() ? () : 1) + F()", "[]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// A unary that holds the list does not run the operand that follows it.
///
/// Measured on the binary of v1.1.37.02: the list that holds nothing is the
/// operand that is not there only when it is the operand of the operation
/// itself -- the `-() + F()`, the `!() + F()`, the `-() && F()` and the
/// `-() ? F() : 2` do not run `F()`, and the answer is blank.
#[test]
fn a_unary_that_holds_the_list_does_not_run_the_operand_that_follows_it() {
    for (expression, answer) in [
        ("-() + F()", "[]\n"),
        ("!() + F()", "[]\n"),
        ("-() . F()", "[]\n"),
        ("-() && F()", "[]\n"),
        ("!() && F()", "[]\n"),
        ("-() ? F() : 2", "[]\n"),
        ("-(()) + F()", "[]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// The item of a list that is not there still stops the line at once.
///
/// Measured on the binary of v1.1.37.02: the list that holds an item that is
/// not there -- the `(1,,2)`, the `(,)`, the `(1,)`, the `(,1)` and the
/// `(1, ())` -- stops the line where the item is, and the operand that comes
/// after the list does not run: the `(1,,2) + F()` and the `(1,,2) && F()`
/// make no call.
#[test]
fn the_item_of_a_list_that_is_not_there_still_stops_the_line() {
    for (expression, answer) in [
        ("(1,,2) + F()", "[]\n"),
        ("(,) + F()", "[]\n"),
        ("(1,) + F()", "[]\n"),
        ("(,1) + F()", "[]\n"),
        ("(1, ()) + F()", "[]\n"),
        ("(1,,2) && F()", "[]\n"),
        ("(1,,2) ? F() : G()", "[]\n"),
        ("(, F(), G())", "F;[]\n"),
        ("(1, F(),, G())", "F;[]\n"),
        ("(,, F())", "[]\n"),
        ("((), F())", "F;[]\n"),
        ("((()), F())", "F;[]\n"),
        ("(((),), F())", "[]\n"),
    ] {
        assert_eq!(the_answer_of_the_expression(expression), answer, "{expression}");
    }
}

/// The call that holds the list that holds nothing is not made.
///
/// Measured on the binary of v1.1.37.02: the `g.Call(())` does not run the
/// function and the `StrLen(())` does not count -- the call that holds the
/// list that holds nothing is not made, and the value is blank.
#[test]
fn the_call_that_holds_the_list_is_not_made() {
    let script = format!(
        "{THE_HEAD}\
         g := Func(\"F\")\n\
         x := g.Call(())\n\
         FileAppend, % \"[a=\" x \"]`n\", *\n\
         y := StrLen(())\n\
         FileAppend, % \"[b=\" y \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[a=]\n[b=]\n");
}

/// The failure of a command of the files throws inside a `try`.
///
/// Measured on the binary of v1.1.37.02: the `FileCreateDir` of a drive that
/// is not there, the `FileMoveDir`, the `FileRemoveDir`, the `FileCopyDir`,
/// the `FileGetSize`, the `FileGetTime`, the `FileGetAttrib` and the
/// `FileInstall` of a file that is not there -- and the `FileGetSize`, the
/// `FileGetTime`, the `FileGetAttrib`, the `FileSetAttrib` and the
/// `FileSetTime` of no file of a loop at all -- throw an error that a
/// `catch` takes: the `What` is the command, the `Message` is `1`, the
/// `Extra` is empty and the `Line` is the line of the command -- here the
/// command sits on the third line of the script. The `ErrorLevel` is not set
/// at all, so it keeps the value it had before the command: the `7` that the
/// first line wrote is still there inside the `catch`. The tree only set the
/// `ErrorLevel`.
#[test]
fn the_failure_of_a_command_of_the_files_throws_inside_a_try() {
    for (command, what) in [
        ("FileCreateDir, C:\\work\\nope", "FileCreateDir"),
        ("FileMoveDir, C:\\work\\a, C:\\work\\b", "FileMoveDir"),
        ("FileRemoveDir, C:\\work\\a", "FileRemoveDir"),
        ("FileCopyDir, C:\\work\\a, C:\\work\\b", "FileCopyDir"),
        ("FileGetSize, sz, C:\\work\\a.txt", "FileGetSize"),
        ("FileGetTime, tm, C:\\work\\a.txt", "FileGetTime"),
        ("FileGetAttrib, at, C:\\work\\a.txt", "FileGetAttrib"),
        ("FileInstall, C:\\work\\a.txt, C:\\work\\b.txt", "FileInstall"),
        ("FileGetSize, sz", "FileGetSize"),
        ("FileGetTime, tm", "FileGetTime"),
        ("FileGetAttrib, at", "FileGetAttrib"),
        ("FileSetAttrib, +R", "FileSetAttrib"),
        ("FileSetTime", "FileSetTime"),
    ] {
        let script = format!(
            "ErrorLevel := 7\ntry {{\n  {command}\n}} catch e {{\n  a := ErrorLevel\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \" Line=\" e.Line \" el=\" a \"`n\", *\n}}"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("What={what} Message=1 Extra= Line=3 el=7\n"),
            "{command}"
        );
    }
}

/// The failure of the `FileCopy` and of the `FileMove` throws the number of
/// the files that could not be copied or moved.
///
/// Measured on the binary of v1.1.37.02: the `FileCopy` and the `FileMove`
/// whose files could not be copied or moved throw inside a `try`, with the
/// number of the files that failed for the `Message`, and the `ErrorLevel`
/// is not set at all. Outside a `try` the `ErrorLevel` is that number. The
/// source that names no file is not a failure: the `FileCopy` of a file that
/// is not there answers the `ErrorLevel` zero and throws nothing.
#[test]
fn the_failure_of_the_file_copy_and_of_the_file_move_throws_the_number_of_the_files() {
    for (command, what, message) in [
        ("FileCopy, C:\\work\\*.txt, C:\\out", "FileCopy", "2"),
        ("FileMove, C:\\work\\*.txt, C:\\out", "FileMove", "2"),
    ] {
        let script = format!(
            "try {{\n  {command}\n}} catch e {{\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \" Line=\" e.Line \"`n\", *\n}}\nFileAppend, % \"end el=\" ErrorLevel \"`n\", *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!("What={what} Message={message} Extra= Line=2\nend el=0\n"),
            "{command}"
        );

        let script = format!("{command}\na := ErrorLevel\nFileAppend, % \"el=\" a \"`n\", *");
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(the_output(&report), format!("el={message}\n"), "{command}");
    }

    // The pattern that names no file is not a failure of the command.
    let mut desktop = Fake {
        files: Vec::new(),
        names_nothing: false,
    };
    let report = run_on(
        &mut desktop,
        "try {\n  FileCopy, C:\\work\\*.txt, C:\\out\n} catch e {\n  FileAppend, % \"caught`n\", *\n}\nFileAppend, % \"el=\" ErrorLevel \"`n\", *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "el=0\n");
}

/// The name that names no file is not a failure of the `FileSetAttrib` and
/// of the `FileSetTime`.
///
/// Measured on the binary of v1.1.37.02: the `FileSetAttrib` and the
/// `FileSetTime` of a file that is not there -- and of a pattern that names
/// no file -- do not throw and the `ErrorLevel` is zero. The tree answered
/// the `ErrorLevel` one.
#[test]
fn the_name_that_names_no_file_is_not_a_failure_of_the_attributes_and_of_the_time() {
    for command in [
        "FileSetAttrib, +R, C:\\work\\a.txt",
        "FileSetAttrib, +R, C:\\work\\*.txt",
        "FileSetTime, , C:\\work\\a.txt",
    ] {
        let mut desktop = Fake {
            files: Vec::new(),
            names_nothing: true,
        };
        let script = format!(
            "try {{\n  {command}\n}} catch e {{\n  FileAppend, % \"caught`n\", *\n}}\nFileAppend, % \"el=\" ErrorLevel \"`n\", *"
        );
        let report = run_on(&mut desktop, &script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(the_output(&report), "el=0\n", "{command}");
    }
}

/// Outside a `try` the failure of a command of the files only sets the
/// `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the script goes on, the
/// `ErrorLevel` is one, and the variable of the caller of the `FileGetSize`,
/// of the `FileGetTime` and of the `FileGetAttrib` is empty.
#[test]
fn outside_a_try_the_failure_of_a_command_of_the_files_sets_the_error_level() {
    for command in [
        "FileCreateDir, C:\\work\\nope",
        "FileMoveDir, C:\\work\\a, C:\\work\\b",
        "FileRemoveDir, C:\\work\\a",
        "FileCopyDir, C:\\work\\a, C:\\work\\b",
        "FileGetSize, sz, C:\\work\\a.txt",
        "FileGetTime, tm, C:\\work\\a.txt",
        "FileGetAttrib, at, C:\\work\\a.txt",
        "FileInstall, C:\\work\\a.txt, C:\\work\\b.txt",
        "FileSetAttrib, +R, C:\\work\\a.txt",
        "FileSetTime, , C:\\work\\a.txt",
    ] {
        let script = format!(
            "{command}\na := ErrorLevel\nFileAppend, % \"el=\" a \" sz=\" sz \" tm=\" tm \" at=\" at \"`n\", *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(the_output(&report), "el=1 sz= tm= at=\n", "{command}");
    }
}
