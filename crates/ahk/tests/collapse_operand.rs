//! The line of the v1 whose expression ends with an operator, and the way it
//! collapses into the first target of the line.
//!
//! Every expectation of this file was measured on the official binary of
//! AutoHotkey v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as `--headless
//! /ErrorStdOut`, with the answer written to a file by the script itself).
//! When the binary and the tree disagree, the binary is the authority.
//!
//! The line `y := 5, x := <expression>` does not run its two statements one
//! after the other when the expression of the second one ends with an
//! operator: the operand that is not there takes the place of the **left**
//! side of the operation of the lowest precedence -- the last one of them
//! when there are more than one -- and everything that was read before it
//! becomes the right side of that operation. The value of the expression goes
//! into the first target of the line, and every operand that is not there
//! reads the target of the statement that holds it.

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

/// A desktop that does nothing.
struct Fake;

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
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn attributes_of_the_pattern(
        &mut self,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn recycle(&mut self, _pattern: &str) -> Result<(), String> {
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

/// The lines that every script of this file begins with: the function that
/// writes its own name, the array that the item of a case reads, and the
/// three variables whose values the answers show.
const THE_HEAD: &str = concat!(
    "F() {\n  FileAppend, % \"F;\", *\n  return 1\n}\n",
    "a := [7, 8]\nx := 100\ny := 7\nz := 7\n",
);

/// The script of a line: the head, the line that is measured, and the line
/// that writes the two values that the answers show.
fn the_script(line: &str) -> String {
    format!("{THE_HEAD}{line}\nFileAppend, % \"[y=\" y \" x=\" x \"]`n\", *\n")
}

/// Run a script of the v1 on the desktop that does nothing, and answer with
/// the report.
fn run(script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    Runtime::new(&mut Fake, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// The answer of a line: everything that the script wrote to `*`.
fn the_answer(line: &str) -> String {
    let report = run(&the_script(line));
    assert!(report.ok, "{line}: {:?}", report.error);
    report.output.concat()
}

/// The operand that is not there is the left side of the operation, and
/// everything that was read is the right side of it.
///
/// Measured on the binary of v1.1.37.02 with `x` at 100 and `y` at 7: the
/// `1 +` of the line is `x + 1` and the line writes `y` with it, and the
/// `2 * 3 *` is `x * (2 * 3)`.
#[test]
fn the_operand_that_is_not_there_is_the_left_side_of_the_operation() {
    for (expression, answer) in [
        ("1 +", "[y=101 x=100]\n"),
        ("3 *", "[y=300 x=100]\n"),
        ("3 +", "[y=103 x=100]\n"),
        ("3 -", "[y=97 x=100]\n"),
        // The last one of the operations of the same precedence.
        ("2 * 3 *", "[y=600 x=100]\n"),
        ("2 + 3 +", "[y=105 x=100]\n"),
        ("2 - 3 -", "[y=101 x=100]\n"),
        ("2 / 3 /", "[y=150.000000 x=100]\n"),
        // The operation of the lowest precedence, whatever comes before it.
        ("2 * 3 +", "[y=106 x=100]\n"),
        ("2 * 3 -", "[y=94 x=100]\n"),
        ("2 * 3 /", "[y=16.666667 x=100]\n"),
        ("2 * 3 //", "[y=16 x=100]\n"),
        ("2 / 3 *", "[y=66.666667 x=100]\n"),
        ("2 / 3 +", "[y=100.666667 x=100]\n"),
        ("2 - 3 +", "[y=99 x=100]\n"),
        ("2 + 3 -", "[y=95 x=100]\n"),
        ("2 // 3 *", "[y=0 x=100]\n"),
        ("3 * 4 +", "[y=112 x=100]\n"),
        ("1 + 2 * 3 +", "[y=107 x=100]\n"),
        ("2 - 3 * 4 +", "[y=90 x=100]\n"),
        ("2 * 3 - 4 +", "[y=102 x=100]\n"),
        ("2 * 3 * 4 *", "[y=2400 x=100]\n"),
        ("1 + 2 * 3 * 4 +", "[y=125 x=100]\n"),
    ] {
        let line = format!("y := 5, x := {expression}");
        assert_eq!(the_answer(&line), answer, "the expression is {expression}");
    }
}

/// The operation of this level takes the place of the left side of the
/// operation that holds the operand that is not there.
///
/// Measured on the binary of v1.1.37.02 with `x` at 100 and `y` at 7: the
/// `2 - 3 *` is `x - (2 * 3)` and the `3 . 4 +` is `x . (3 + 4)`. The
/// parenthesis that holds one item is not a value of its own, so the
/// `2 * (1 +)` is `x * (2 + 1)`.
#[test]
fn the_operation_of_the_level_takes_the_place_of_the_left_side_of_the_inner_one() {
    for (expression, answer) in [
        ("2 - 3 *", "[y=94 x=100]\n"),
        ("3 + 4 *", "[y=112 x=100]\n"),
        ("2 + 3 /", "[y=100.666667 x=100]\n"),
        ("3 . 4 +", "[y=1007 x=100]\n"),
        ("2 ^ 3 *", "[y=98 x=100]\n"),
        ("1 + 2 - 3 *", "[y=91 x=100]\n"),
        ("2 * 3 + 4 *", "[y=124 x=100]\n"),
        ("1 . 2 * 3 +", "[y=1007 x=100]\n"),
        ("2 * (1 +)", "[y=300 x=100]\n"),
        ("1 + (2 +)", "[y=103 x=100]\n"),
    ] {
        let line = format!("y := 5, x := {expression}");
        assert_eq!(the_answer(&line), answer, "the expression is {expression}");
    }
}

/// The operand that is not there of a parenthesis and of an item reads the
/// target of the statement that holds it.
///
/// Measured on the binary of v1.1.37.02 with `x` at 100 and `y` at 7: the
/// `(1 +)` is `x + 1` and the `a[1 +]` is `a[x + 1]`, which is the item that
/// is not there and answers the empty text.
#[test]
fn the_operand_that_is_not_there_of_a_parenthesis_and_of_an_item_reads_the_target() {
    for (expression, answer) in [
        ("(1 +)", "[y=101 x=100]\n"),
        ("((1 +))", "[y=101 x=100]\n"),
        ("a[1 +]", "[y= x=100]\n"),
    ] {
        let line = format!("y := 5, x := {expression}");
        assert_eq!(the_answer(&line), answer, "the expression is {expression}");
    }
}

/// The statements that come before the one that holds the operand that is not
/// there run, the value of its expression goes into the first target of the
/// line, and its own target is not written.
///
/// Measured on the binary of v1.1.37.02 with `x` at 100, `y` at 7 and `z` at
/// 7: the `y := 5, x := 1, z := 1 +` writes `x` with the one, writes `y` with
/// `z + 1`, and leaves `z` alone.
#[test]
fn the_statements_that_come_before_run_and_the_first_target_takes_the_value() {
    assert_eq!(the_answer("y := 5, x := 1, z := 1 +"), "[y=8 x=1]\n");
}

/// The operands that can run still run, and the target of the statement that
/// holds the operand that is not there is not written.
///
/// Measured on the binary of v1.1.37.02: the `y := 5, x := F() +` runs `F`
/// and writes `y` with `x + 1`.
#[test]
fn the_operand_that_can_run_still_runs() {
    assert_eq!(the_answer("y := 5, x := F() +"), "F;[y=101 x=100]\n");
}

/// The expression of two operands that are not there writes nothing.
///
/// Measured on the binary of v1.1.37.02: the `y := 5, x := () + 1 +` leaves
/// `y` with the value that the first statement wrote, and the two operands
/// that are not there -- the list that holds nothing and the operand of the
/// parser -- read the target of the statement. The tree wrote the first
/// target with the empty text and ran the statement that came after the
/// comma.
#[test]
fn the_line_of_two_operands_that_are_not_there_writes_nothing() {
    assert_eq!(the_answer("y := 5, x := () + 1 +"), "[y=5 x=100]\n");
}

/// A statement of its own line keeps the value that the operand that is not
/// there poisons: the line does not collapse, and the statement writes its
/// own target with the empty text.
///
/// Measured on the binary of v1.1.37.02: the `x := 1 +` of a line that holds
/// no list writes `x` with the empty text. The shape that the collapse
/// carries is of the items of the list of the line alone.
#[test]
fn the_statement_of_its_own_line_keeps_the_poison() {
    assert_eq!(the_answer("x := 1 +"), "[y=7 x=]\n");
}

/// The `&&` and the `||` whose right side is not there do not collapse the
/// line when the left side decides.
///
/// Measured on the binary of v1.1.37.02: the `y := 5, x := 0 &&` runs the two
/// statements of the line and writes `x` with the zero, and so does the
/// `y := 5, x := 1 ||` with the one.
#[test]
fn the_and_and_the_or_that_decide_on_the_left_side_do_not_collapse_the_line() {
    assert_eq!(the_answer("y := 5, x := 0 &&"), "[y=5 x=0]\n");
    assert_eq!(the_answer("y := 5, x := 1 ||"), "[y=5 x=1]\n");
}
