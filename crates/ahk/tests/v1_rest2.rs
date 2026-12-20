//! The rest of what was measured on the v1 and was not carried: the failure
//! of the `FileRecycle` and of the `FileRead`, the parameter of the
//! `FileSetAttrib` that may not be blank, the names that are too long, and
//! the line that collapses.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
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
    /// Whether the folder of a pattern cannot be read.
    the_folder_cannot_be_read: bool,
    /// Whether the name of a file names nothing at all.
    names_nothing: bool,
    /// Whether the trash of the machine takes a file.
    the_trash_takes_a_file: bool,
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
        if self.the_folder_cannot_be_read {
            return Err("the folder cannot be read".to_string());
        }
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

    fn recycle(&mut self, _pattern: &str) -> Result<(), String> {
        if self.the_trash_takes_a_file {
            return Ok(());
        }
        Err("this desktop has no trash to recycle a file into".to_string())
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

/// The desktop of a test: the pattern names two files, the folder can be
/// read and the name of a file names one.
fn the_desktop() -> Fake {
    Fake {
        files: vec!["C:\\work\\a.txt".to_string(), "C:\\work\\b.txt".to_string()],
        the_folder_cannot_be_read: false,
        names_nothing: false,
        the_trash_takes_a_file: false,
    }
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

/// Run a script of the v1 on the desktop of the tests, and answer with the
/// report.
fn run(script: &str) -> Report {
    run_on(&mut the_desktop(), script)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The refusal of the load of a script of the v1.
fn the_refusal(script: &str) -> String {
    ahk::parse_with(script, dialect::v1())
        .expect_err("the script of the v1 is refused")
        .message
}

/// A name of the given number of characters.
fn name_of(length: usize) -> String {
    "a".repeat(length)
}

/// The functions of the scripts of the collapse.
const THE_HEAD: &str = concat!(
    "F() {\n  FileAppend, % \"F;\", *\n  return \"f\"\n}\n",
    "G() {\n  FileAppend, % \"G;\", *\n  return \"g\"\n}\n",
);

/// The failure of the `FileRecycle` throws inside a `try`.
///
/// Measured on the binary of v1.1.37.02: the file that is not there -- and
/// the pattern whose folder cannot be read -- is a failure of the command:
/// inside a `try` the v1 throws an error that a `catch` takes, with
/// `FileRecycle` for the `What`, `1` for the `Message`, the empty text for
/// the `Extra` and the line of the command for the `Line` -- here the command
/// sits on the third line of the script. The `ErrorLevel` is not set at all,
/// so it keeps the value it had before the command: the `7` that the first
/// line wrote is still there inside the `catch`. Outside a `try` the
/// `ErrorLevel` is one and the script goes on. The tree answered the
/// `ErrorLevel` one in both places and threw nothing.
#[test]
fn the_failure_of_the_file_recycle_throws_inside_a_try() {
    let mut desktop = the_desktop();
    desktop.names_nothing = true;
    let script = "ErrorLevel := 7\ntry {\n  FileRecycle, C:\\work\\nope.txt\n} catch e {\n  a := ErrorLevel\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \" Line=\" e.Line \" el=\" a \"`n\", *\n}";
    let report = run_on(&mut desktop, script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "What=FileRecycle Message=1 Extra= Line=3 el=7\n"
    );

    // The pattern whose folder cannot be read.
    let mut desktop = the_desktop();
    desktop.the_folder_cannot_be_read = true;
    let script = "ErrorLevel := 7\ntry {\n  FileRecycle, C:\\work\\*.txt\n} catch e {\n  a := ErrorLevel\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \" Line=\" e.Line \" el=\" a \"`n\", *\n}";
    let report = run_on(&mut desktop, script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "What=FileRecycle Message=1 Extra= Line=3 el=7\n"
    );

    // Outside a `try` the `ErrorLevel` is one and the script goes on.
    let mut desktop = the_desktop();
    desktop.names_nothing = true;
    let script = "ErrorLevel := 7\nFileRecycle, C:\\work\\nope.txt\nFileAppend, % \"el=\" ErrorLevel \"`n\", *";
    let report = run_on(&mut desktop, script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "el=1\n");
}

/// The pattern that names no file is not a failure of the `FileRecycle`.
///
/// Measured on the binary of v1.1.37.02: the `FileRecycle` of a pattern that
/// names no file at all -- the folder can be read and nothing matches it --
/// does not throw and the `ErrorLevel` is zero, even inside a `try` and even
/// when the `ErrorLevel` had another value before the command. The command
/// does not touch the trash at all. The tree asked the machine for the trash
/// and answered the `ErrorLevel` one.
#[test]
fn the_pattern_that_names_no_file_is_not_a_failure_of_the_file_recycle() {
    let mut desktop = the_desktop();
    desktop.files = Vec::new();
    let script = "ErrorLevel := 7\ntry {\n  FileRecycle, C:\\work\\*.txt\n} catch e {\n  FileAppend, % \"caught`n\", *\n}\nFileAppend, % \"el=\" ErrorLevel \"`n\", *";
    let report = run_on(&mut desktop, script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "el=0\n");

    // The file that is there is recycled, and it is not a failure.
    let mut desktop = the_desktop();
    desktop.the_trash_takes_a_file = true;
    let script = "ErrorLevel := 7\nFileRecycle, C:\\work\\a.txt\nFileAppend, % \"el=\" ErrorLevel \"`n\", *";
    let report = run_on(&mut desktop, script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "el=0\n");
}

/// The `FileRead` that throws does not write the `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: inside a `try` the `FileRead` of a
/// file that is not there throws -- the `What` is `FileRead`, the `Message`
/// is `1`, the `Extra` is empty and the `Line` is the line of the command --
/// and the `ErrorLevel` is not set at all, so the `catch` reads the value it
/// had before the command. The variable of the caller is written empty. The
/// tree wrote the `ErrorLevel` one before it threw.
#[test]
fn the_file_read_that_throws_does_not_write_the_error_level() {
    let script = "ErrorLevel := 7\ntry {\n  FileRead, x, C:\\work\\nope.txt\n} catch e {\n  a := ErrorLevel\n  FileAppend, % \"What=\" e.What \" Message=\" e.Message \" Extra=\" e.Extra \" Line=\" e.Line \" el=\" a \" x=[\" x \"]`n\", *\n}";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        the_output(&report),
        "What=FileRead Message=1 Extra= Line=3 el=7 x=[]\n"
    );

    // Outside a `try` the `ErrorLevel` is one and the script goes on.
    let script = "ErrorLevel := 7\nFileRead, x, C:\\work\\nope.txt\nFileAppend, % \"el=\" ErrorLevel \" x=[\" x \"]`n\", *";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "el=1 x=[]\n");
}

/// The first parameter of the `FileSetAttrib` may not be blank.
///
/// Measured on the binary of v1.1.37.02: the `FileSetAttrib` whose first
/// parameter -- the attributes -- is blank is refused when the script loads,
/// with "\"FileSetAttrib\" requires that parameter #1 be non-blank." and the
/// text of the command with the comma that ends the parameter: the
/// `filesetattrib, , x` names "filesetattrib,", the `FileSetAttrib , , x`
/// names "FileSetAttrib ," and the line that is indented names the command
/// without the spaces that come before it. The command that has no parameter
/// at all is the one of the arity, and the parameter that carries a
/// substitution is not checked at the load. The tree ran the command.
#[test]
fn the_first_parameter_of_the_file_set_attrib_may_not_be_blank() {
    for (script, text) in [
        (
            "FileSetAttrib, , C:\\work\\a.txt",
            "FileSetAttrib,",
        ),
        (
            "FileSetAttrib,, C:\\work\\a.txt",
            "FileSetAttrib,",
        ),
        (
            "FileSetAttrib , , C:\\work\\a.txt",
            "FileSetAttrib ,",
        ),
        (
            "  FileSetAttrib, , C:\\work\\a.txt",
            "FileSetAttrib,",
        ),
        (
            "filesetattrib, , C:\\work\\a.txt",
            "filesetattrib,",
        ),
        ("FileSetAttrib, ,", "FileSetAttrib,"),
    ] {
        assert_eq!(
            the_refusal(script),
            format!(
                "\"FileSetAttrib\" requires that parameter #1 be non-blank.\n     Specifically: {text}"
            ),
            "{script}"
        );
    }

    // The command that has no parameter at all is the one of the arity.
    assert_eq!(
        the_refusal("FileSetAttrib"),
        "\"FileSetAttrib\" requires at least 1 parameter.\n     Specifically: FileSetAttrib"
    );
    // The parameter that carries a substitution is not checked at the load.
    assert!(ahk::parse_with("FileSetAttrib, % \"\", C:\\work\\a.txt", dialect::v1()).is_ok());
    // The attributes that are there are not refused.
    assert!(ahk::parse_with("FileSetAttrib, +R, C:\\work\\a.txt", dialect::v1()).is_ok());
}

/// The name of a function of the v1 may not be longer than 253 characters.
///
/// Measured on the binary of v1.1.37.02: the definition of a function whose
/// name is 254 characters is refused with "Function name too long." and the
/// head of the definition -- the name and the list of the parameters. The
/// name of 253 characters loads, and the call of a name of 254 characters is
/// the call of a function that is not there. The tree loaded the definition.
#[test]
fn the_name_of_a_function_may_not_be_longer_than_253_characters() {
    let long = name_of(254);
    let short = name_of(253);
    assert!(ahk::parse_with(&format!("{short}() {{\n}}"), dialect::v1()).is_ok());

    assert_eq!(
        the_refusal(&format!("{long}() {{\n}}")),
        format!("Function name too long.\n     Specifically: {long}()")
    );
    assert_eq!(
        the_refusal(&format!("{long}(a) {{\n}}")),
        format!("Function name too long.\n     Specifically: {long}(a)")
    );
    assert_eq!(
        the_refusal(&format!("{long}(a, b = 1) {{\n}}")),
        format!("Function name too long.\n     Specifically: {long}(a, b = 1)")
    );
    // The call of a name that is too long is the call of a function that is
    // not there.
    assert_eq!(
        the_refusal(&format!("x := {long}()")),
        format!("Call to nonexistent function.\n     Specifically: {long}()")
    );
}

/// The name of a parameter of the v1 may not be longer than 253 characters.
///
/// Measured on the binary of v1.1.37.02: the definition of a function whose
/// parameter is 254 characters is refused with "Variable name too long." and
/// the text that goes from the name of the parameter to the parenthesis that
/// closes the list: the `f(<254>)` is named `<254>)`, the
/// `f(a, <254>, b)` is named `<254>, b)` and the `f(<254> = 1)` is named
/// `<254> = 1)`. The name of 253 characters loads. The tree loaded the
/// definition.
#[test]
fn the_name_of_a_parameter_may_not_be_longer_than_253_characters() {
    let long = name_of(254);
    let short = name_of(253);
    assert!(ahk::parse_with(&format!("f({short}) {{\n}}"), dialect::v1()).is_ok());

    for (script, text) in [
        (format!("f({long}) {{\n}}"), format!("{long})")),
        (format!("f(a, {long}) {{\n}}"), format!("{long})")),
        (format!("f(a, {long}, b) {{\n}}"), format!("{long}, b)")),
        (format!("f({long} = 1) {{\n}}"), format!("{long} = 1)")),
        (format!("f(a, {long} = 1) {{\n}}"), format!("{long} = 1)")),
    ] {
        assert_eq!(
            the_refusal(&script),
            format!("Variable name too long.\n     Specifically: {text}"),
            "{script}"
        );
    }
}

/// The hotkey whose name is too long holds no action.
///
/// Measured on the binary of v1.1.37.02: the line of a hotkey whose name is
/// 254 characters begins with a name that is too long for a variable, so the
/// line holds no action: it is refused with "This line does not contain a
/// recognized action." and the whole line. The name of 253 characters is the
/// name of a hotkey that is not one, and it is refused with "Invalid
/// hotkey.". The tree refused both with "Invalid hotkey.".
#[test]
fn the_hotkey_whose_name_is_too_long_holds_no_action() {
    let long = name_of(254);
    let short = name_of(253);
    for line in [format!("{long}::x"), format!("{long}::")] {
        assert_eq!(
            the_refusal(&line),
            format!("This line does not contain a recognized action.\n     Specifically: {line}"),
            "{line}"
        );
    }
    assert_eq!(
        the_refusal(&format!("{short}::x")),
        format!("Invalid hotkey.\n     Specifically: {short}::x")
    );
}

/// The line that holds an operand that is not there collapses into the first
/// target of the line.
///
/// Measured on the binary of v1.1.37.02: the statements that a comma
/// separates on one line do not run one after the other when one of them
/// holds an operand that is not there -- a list that holds nothing, or an
/// item of a list that is not there. The statements that come before it run,
/// the statement that holds it does not write its own target, and nothing
/// that comes after it runs. The value of its expression goes into the
/// **first** target of the line, and every operand that is not there of that
/// expression reads the target of the statement that holds it. The tree ran
/// the statement that came after the comma and left the first target with
/// the value of the first statement.
#[test]
fn the_line_that_holds_an_operand_that_is_not_there_collapses() {
    for (expression, answer) in [
        // The operand that is not there reads the target where it is.
        ("()", "[y=9 x=9]\n"),
        ("(())", "[y=9 x=9]\n"),
        ("() + 1", "[y=10 x=9]\n"),
        ("() . \"s\"", "[y=9s x=9]\n"),
        ("() * 2", "[y=18 x=9]\n"),
        ("() = 1", "[y=0 x=9]\n"),
        ("!()", "[y=0 x=9]\n"),
        ("-()", "[y=-9 x=9]\n"),
        ("() + F()", "F;[y= x=9]\n"),
        ("() && F()", "F;[y=1 x=9]\n"),
        ("() || F()", "[y=1 x=9]\n"),
        ("() ? F() : 1", "F;[y=f x=9]\n"),
        ("() ? 1 : F()", "[y=1 x=9]\n"),
        ("() && G() && F()", "G;F;[y=1 x=9]\n"),
        ("() || G() || F()", "[y=1 x=9]\n"),
        ("() + F() + G()", "F;G;[y= x=9]\n"),
        ("F() + ()", "F;[y= x=9]\n"),
        // The list that holds an item that is not there runs every item, and
        // the value of the list is the operand that is not there.
        ("(1,,2)", "[y=9 x=9]\n"),
        ("(1,,2) . \"s\"", "[y=9s x=9]\n"),
        ("(1,,2) + F()", "F;[y= x=9]\n"),
        ("(1, F(),, G())", "F;G;[y=9 x=9]\n"),
        ("(, F(), G())", "F;G;[y=9 x=9]\n"),
        ("((), F())", "F;[y=9 x=9]\n"),
        ("(1, ())", "[y=9 x=9]\n"),
        // The argument of a call that is not there is the first argument.
        ("StrLen(())", "[y=1 x=9]\n"),
        ("a[()]", "[y= x=9]\n"),
    ] {
        let script = format!(
            "{THE_HEAD}a := [7, 8]\nx := 9\ny := 5, x := {expression}\nFileAppend, % \"[y=\" y \" x=\" x \"]`n\", *\n"
        );
        let report = run(&script);
        assert!(report.ok, "{expression}: {:?}", report.error);
        assert_eq!(the_output(&report), answer, "{expression}");
    }
}

/// The line that holds two operands that are not there writes nothing.
///
/// Measured on the binary of v1.1.37.02: the expression of two operands that
/// are not there -- the `() + ()`, the `() && ()` and the `() + (())` --
/// writes nothing into the first target of the line: the `y := 5,
/// x := () + ()` leaves `y` with the value that the first statement wrote,
/// and the operands that can run still run. Nothing that comes after the
/// comma runs. The tree wrote the first target and ran the statement that
/// came after the comma.
#[test]
fn the_line_that_holds_two_operands_that_are_not_there_writes_nothing() {
    for (expression, answer) in [
        ("() + ()", "[y=5 x=9]\n"),
        ("() && ()", "[y=5 x=9]\n"),
        ("() + (())", "[y=5 x=9]\n"),
        ("() ? () : 1", "[y=5 x=9]\n"),
        ("() + F() + ()", "F;[y=5 x=9]\n"),
        ("() + (1,,2)", "[y=5 x=9]\n"),
    ] {
        let script = format!(
            "{THE_HEAD}x := 9\ny := 5, x := {expression}\nFileAppend, % \"[y=\" y \" x=\" x \"]`n\", *\n"
        );
        let report = run(&script);
        assert!(report.ok, "{expression}: {:?}", report.error);
        assert_eq!(the_output(&report), answer, "{expression}");
    }
}

/// The statements that come before the one that holds the operand that is not
/// there run, and the ones that come after it do not.
///
/// Measured on the binary of v1.1.37.02: the `y := 5, x := 1, z := ()` runs
/// the first two statements -- the `x` is `1` -- and the value of the
/// expression of the third goes into the first target of the line: the `y`
/// is the value of `z`. The `z` is not written, and nothing that comes after
/// the comma runs. The `F(), x := () + G()` runs `F()` and `G()` and writes
/// nothing, because the first statement of the line writes no target. The
/// target that is not the name of a variable writes nothing either, on the
/// side of the statement that holds the operand and on the side of the first
/// target. The tree ran the statements that came after the comma.
#[test]
fn the_statements_that_come_before_the_operand_that_is_not_there_run() {
    // The statements that come before it run, and the first target takes the
    // value of the expression of the one that holds it.
    let script = format!(
        "{THE_HEAD}x := 9\nz := 7\ny := 5, x := 1, z := ()\nFileAppend, % \"[y=\" y \" x=\" x \" z=\" z \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[y=7 x=1 z=7]\n");

    // The first statement of the line runs, and its target takes the value of
    // the expression of the one that holds the operand.
    let script = format!(
        "{THE_HEAD}x := 9\ny := F(), x := ()\nFileAppend, % \"[y=\" y \" x=\" x \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "F;[y=9 x=9]\n");

    // The first statement of the line writes no target: the expression is
    // evaluated, and nothing is written.
    let script = format!(
        "{THE_HEAD}x := 9\nF(), x := () + G()\nFileAppend, % \"[x=\" x \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "F;G;[x=9]\n");

    // The first target is an item: the expression is evaluated, and nothing is
    // written.
    let script = format!(
        "{THE_HEAD}a := [7, 8]\nx := 9\na[1] := 5, x := () + G()\nFileAppend, % \"[a1=\" a[1] \" x=\" x \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "G;[a1=5 x=9]\n");

    // The target of the statement that holds the operand is an item: the
    // expression is evaluated, the item is not written, and the first target
    // keeps the value of the first statement.
    let script = format!(
        "{THE_HEAD}a := [7, 8]\ny := 5, a[1] := () + F()\nFileAppend, % \"[y=\" y \" a1=\" a[1] \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "F;[y=5 a1=7]\n");

    // The line that comes after the one that collapsed is a line of its own.
    let script = format!(
        "{THE_HEAD}x := 9\ny := 5, x := ()\nFileAppend, % \"after`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "after\n");
}

/// The call that goes through a value is not made when its argument is not
/// there.
///
/// Measured on the binary of v1.1.37.02: the argument of a call that goes
/// through a value -- the `g.Call(())` and the `f.Method(())` -- is not read
/// at all: the call is not made, and the answer is the empty text. The line
/// collapses the same way: the first target takes the empty text and the
/// target of the statement is not written. The tree made the call of the
/// `g.Call(())` before it collapsed the line.
#[test]
fn the_call_that_goes_through_a_value_is_not_made_when_its_argument_is_not_there() {
    let script = format!(
        "{THE_HEAD}g := Func(\"F\")\nx := 9\ny := 5, x := g.Call(())\nFileAppend, % \"[y=\" y \" x=\" x \"]`n\", *\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[y= x=9]\n");
}

#[test]
fn v1_varsetcapacity_reset_shrink_and_regwrite_four_and_five_args() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    struct RegDesktop {
        writes: Vec<(String, String, String, String)>,
    }
    impl Desktop for RegDesktop {}
    impl Dialogs for RegDesktop {}
    impl Pictures for RegDesktop {}
    impl Sound for RegDesktop {}
    impl Network for RegDesktop {}
    impl Clipboard for RegDesktop {}
    impl Hotkeys for RegDesktop {}
    impl Com for RegDesktop {}
    impl Native for RegDesktop {}
    impl Timers for RegDesktop {}
    impl Windows for RegDesktop {}
    impl WindowsRead for RegDesktop {}
    impl WindowsChange for RegDesktop {}
    impl Keyboard for RegDesktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> { Ok(String::new()) }
        fn press_key(&mut self, _k: &str, _m: &[String]) -> Result<String, String> { Ok(String::new()) }
    }
    impl Pointer for RegDesktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> { Ok(String::new()) }
    }
    impl Processes for RegDesktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> { Ok((0, String::new(), String::new())) }
    }
    impl Screen for RegDesktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> { Ok(String::new()) }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> { Ok("#000000".into()) }
    }
    impl Files for RegDesktop {}
    impl Machine for RegDesktop {
        fn registry_write(&mut self, key: &str, name: &str, kind: &str, value: &str) -> Result<(), String> {
            self.writes.push((key.to_string(), name.to_string(), kind.to_string(), value.to_string()));
            Ok(())
        }
    }

    let script = concat!(
        "buf := \"hello world\"\n",
        "cap_after_reset := VarSetCapacity(buf, -1)\n",
        "cap_zero := VarSetCapacity(buf, 0)\n",
        "RegWrite, REG_SZ, HKCU\\Software\\Test, Name4, Val4\n",
        "RegWrite, REG_DWORD, HKCU, Software\\Test, Name5, 7\n",
        "FileAppend, % cap_after_reset \",\" cap_zero, *\n",
    );
    let statements = ahk::parse_with(script, dialect::v1()).expect("parses");
    let mut desktop = RegDesktop { writes: Vec::new() };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v1.1.37.02: the buffer of a text of eleven
    // characters is of the SimpleHeap, and the `VarSetCapacity(buf, 0)`
    // keeps the capacity of it (the answer is 126 and not 0).
    assert_eq!(the_output(&report), "22,126");
    assert_eq!(
        desktop.writes,
        vec![
            ("HKCU\\Software\\Test".into(), "Name4".into(), "REG_SZ".into(), "Val4".into()),
            ("HKCU\\Software\\Test".into(), "Name5".into(), "REG_DWORD".into(), "7".into()),
        ]
    );
}
