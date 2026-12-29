//! The order of the refusals of the load of the v1 when a directive is not one.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as
//! `/ErrorStdOut --headless`): the text of the refusal and the line it names.
//! The binary is the authority, and the tree is the one that has to answer the
//! same.
//!
//! The rule of the v1 that these cases carry: the v1 has no phase of the load
//! of its own, so the first refusal in the order of the lines is the one that
//! is reported -- and a directive that the dialect does not carry is a refusal
//! of the line it is on, and not a refusal of the reading of the script. The
//! tree refused it while it read the lines, before the parser saw the lines
//! that come before it.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests that run a script: the settings of the script live
/// in a static, and the runtime writes the defaults of its dialect when it is
/// made. Two cases that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A desktop that does nothing.
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Files for Fake {}
impl Hotkeys for Fake {}
impl Com for Fake {}
impl Native for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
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
        Err("this fake cannot launch a program".into())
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

/// Run a script of the v1 and answer with the report.
fn run(script: &str) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The refusal of the load of a script of the v1.
fn the_refusal_of_the_load(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.message
}

/// The line that the refusal of the load of a script of the v1 names.
fn the_line_of_the_refusal_of_the_load(script: &str) -> u32 {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.line
}

/// The first refusal of the load is the one of the line that comes first.
///
/// Measured on the binary of v1.1.37.02: the `)` of the line 1 is the refusal
/// of a `)` / `#NoSuchDirective`, the `zzz` of the line 1 is the refusal of a
/// `zzz` / `#NoSuchDirective`, and the `#NoEnvbody` of the line 1 -- the line
/// of the `#NoEnv` that a section merged with -- is the refusal of a merged
/// directive line that comes before a `#NoSuchDirective`. A line that comes
/// after the directive is not the one that is reported, and neither is a line
/// that holds no action inside a block or inside a function.
#[test]
fn the_first_refusal_by_the_order_of_the_lines_is_the_one_that_is_reported() {
    for (script, message, line) in [
        (
            ")\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: )",
            1,
        ),
        (
            "zzz\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "#NoEnv\n(\nbody\n)\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: #NoEnvbody",
            1,
        ),
        (
            "if (1)\n{\nzzz\n#NoSuchDirective\n}",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            3,
        ),
        (
            "f()\n{\nzzz\n#NoSuchDirective\n}",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            3,
        ),
        (
            "#NoSuchDirective\nzzz",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            1,
        ),
        (
            "#NoSuchDirective\n)",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            1,
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), line, "{script}");
    }
}

/// A refusal of the reading on a line that comes after an unknown directive
/// is not the one that is reported: the directive comes first in the order of
/// the lines.
///
/// Measured on the binary of v1.1.37.02 through the launcher: a script whose
/// `#NoSuchDirective` comes first is refused with the directive and with the
/// line of the directive, whatever the line that comes after it is -- a line
/// that holds no action (`zzz`), a line that is an action (`FileAppend, % "ran`,
/// *`), and a line that is a refusal of its own: the quote that is not closed
/// (`x := "abc`), the parenthesis of an `if` that is not closed (`if (1`), the
/// bracket of a list that is not closed (`x := [1`), the parenthesis of an
/// expression that is not closed (`x := (1`), the brace of a block that is not
/// closed (`if (1)` and `{`), a duplicate label, a blank parameter
/// (`F(1,,2)`), an illegal character (`x := a\b`), the percent sign that is
/// not closed (`MsgBox, %a`), the ternary whose operand is not there
/// (`x := 1 ?`), a brace that closes nothing (`}`), an `else` that has no
/// `if`, the call of a name that is no function (`NoSuchFunction()`), an
/// `until` that no loop takes, and the dot that has no operand after it
/// (`x := 1 .`).
///
/// The refusal is one of the load: the marker that a line before the directive
/// writes is not written, and no line of the script runs.
#[test]
fn a_refusal_of_the_reading_after_an_unknown_directive_is_not_the_one_that_is_reported() {
    for (script, line) in [
        ("#NoSuchDirective\nzzz", 1),
        ("#NoSuchDirective\nFileAppend, % \"ran`n\", *", 1),
        ("#NoSuchDirective\nx := \"abc", 1),
        ("#NoSuchDirective\nif (1", 1),
        ("#NoSuchDirective\nx := [1", 1),
        ("#NoSuchDirective\nx := (1", 1),
        ("#NoSuchDirective\nif (1)\n{", 1),
        ("#NoSuchDirective\nlbl:\nlbl:", 1),
        (
            "F(a, b) {\n  return \"f\"\n}\n#NoSuchDirective\nx := F(1,,2)",
            4,
        ),
        ("#NoSuchDirective\nx := a\\b", 1),
        ("#NoSuchDirective\nMsgBox, %a", 1),
        ("#NoSuchDirective\nx := 1 ?", 1),
        ("#NoSuchDirective\n}", 1),
        ("#NoSuchDirective\nelse", 1),
        ("#NoSuchDirective\nx := NoSuchFunction()", 1),
        ("#NoSuchDirective\nuntil", 1),
        ("#NoSuchDirective\nx := 1 .", 1),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            "{script}"
        );
        assert_eq!(the_line_of_the_refusal_of_the_load(script), line, "{script}");
    }
}

/// A hash that is not a directive is a refusal of its line, and not of the
/// reading of the script.
///
/// Measured on the binary of v1.1.37.02: a hash with no name at all (`#` and
/// `# foo`) and a hash whose name begins with a number (`#1abc, x`) are lines
/// that hold no action, so the `zzz` of the line 1 is the refusal of a `zzz` /
/// `# foo` and of a `zzz` / `#1abc, x`, and the hash itself is the refusal when
/// it comes first.
#[test]
fn a_hash_that_is_not_a_directive_is_refused_in_the_order_of_the_lines() {
    for (script, message, line) in [
        (
            "zzz\n#",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "zzz\n# foo",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "zzz\n#1abc, x",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "#\nzzz",
            "This line does not contain a recognized action.\n     Specifically: #",
            1,
        ),
        (
            "# foo\nzzz",
            "This line does not contain a recognized action.\n     Specifically: # foo",
            1,
        ),
        (
            "#1abc, x\nzzz",
            "This line does not contain a recognized action.\n     Specifically: #1abc, x",
            1,
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), line, "{script}");
    }
}

/// The text that is not closed is the refusal of the line that holds it.
///
/// Measured on the binary of v1.1.37.02: the `x := "abc` of the line 1 is
/// refused with "Missing close-quote" and the text of the quote, and the
/// `#NoSuchDirective` of the line 2 is not the one that is reported.
#[test]
fn the_text_that_is_not_closed_comes_before_an_unknown_directive() {
    let script = "x := \"abc\n#NoSuchDirective";
    assert_eq!(
        the_refusal_of_the_load(script),
        "Missing close-quote\n     Specifically: \"abc",
        "{script}"
    );
    assert_eq!(the_line_of_the_refusal_of_the_load(script), 1, "{script}");
}

/// A duplicate label of a line that comes before the unknown directive is the
/// refusal that is reported.
///
/// Measured on the binary of v1.1.37.02: the `lbl:` / `lbl:` /
/// `#NoSuchDirective` is the duplicate label of the line 2, and the
/// `#NoSuchDirective` / `lbl:` / `lbl:` is the directive of the line 1.
#[test]
fn a_duplicate_label_comes_before_an_unknown_directive() {
    for (script, message, line) in [
        (
            "lbl:\nlbl:\n#NoSuchDirective",
            "Duplicate label.\n     Specifically: lbl",
            2,
        ),
        (
            "#NoSuchDirective\nlbl:\nlbl:",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            1,
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), line, "{script}");
    }
}

/// The line that a section merged with a directive that is not one is named
/// with the merged text.
///
/// Measured on the binary of v1.1.37.02: the `#NoSuchDirective` that a section
/// of a `body` merged with is refused with the `#NoSuchDirectivebody`, and the
/// `#NoEnv` that a section merged with is refused with the `#NoEnvbody`. The
/// tree named the directive alone.
#[test]
fn the_merged_text_of_a_directive_that_is_not_one_is_named() {
    for (script, message) in [
        (
            "#NoSuchDirective\n(\nbody\n)",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirectivebody",
        ),
        (
            "#NoEnv\n(\nbody\n)",
            "This line does not contain a recognized action.\n     Specifically: #NoEnvbody",
        ),
        (
            "#NoEnv\n(\n#NoSuchDirective\n)",
            "This line does not contain a recognized action.\n     Specifically: #NoEnv#NoSuchDirective",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), 1, "{script}");
    }
}

/// The refusals of the directive itself did not move.
///
/// Measured on the binary of v1.1.37.02: a directive that the v1 does not carry
/// is refused with the line as it was written, without the comment of it and
/// without the whitespace at the end of it, and the name of the directive is
/// not the one that the case of the script wrote.
#[test]
fn the_refusal_of_the_directive_that_is_not_one_is_the_line_itself() {
    for (script, message) in [
        (
            "#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
        ),
        (
            "#NoSuchDirective, x",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "#NoSuchDirective, x ; c",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "   #NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
        ),
        (
            "#$@ ",
            "This line does not contain a recognized action.\n     Specifically: #$@",
        ),
        // Measured on the binary of v1.1.37.02: a semicolon that is not
        // preceded by a space or a tab is a part of the text, and the escape
        // that comes before the comment flag is not a part of it.
        (
            "#NoSuchDirective;c",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective;c",
        ),
        (
            "#NoSuchDirective `;c",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective ;c",
        ),
        (
            "#NoSuchDirective, x ;; c",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "# ;c",
            "This line does not contain a recognized action.\n     Specifically: #",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), 1, "{script}");
    }
}

/// The lines that continue the directive that is not one are a part of the
/// text that is named.
///
/// Measured on the binary of v1.1.37.02: the `#NoSuchDirective` and the `, x`
/// are the "#NoSuchDirective, x", the `+ y` is joined with a space, the two
/// continuation lines are both a part of it, the whitespace at the start of a
/// continuation line is not, and a line that is not a continuation is not a
/// part of it. The line that a section merged with is joined with them as
/// well: the `#NoEnv` of a `body` and the `, x` are the "#NoEnvbody, x".
#[test]
fn the_lines_that_continue_the_directive_that_is_not_one_are_named() {
    for (script, message) in [
        (
            "#NoSuchDirective\n, x",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "#NoSuchDirective\n+ y",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective + y",
        ),
        (
            "#NoSuchDirective\n, x\n, y",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x, y",
        ),
        (
            "#NoSuchDirective\n  , x",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "#NoSuchDirective\n, x ; c",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
        ),
        (
            "#NoSuchDirective\nx",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
        ),
        (
            "#NoEnv\n(\nbody\n)\n, x",
            "This line does not contain a recognized action.\n     Specifically: #NoEnvbody, x",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), 1, "{script}");
    }
}

/// The line that a refusal of a directive that is not one names is the line of
/// the directive, and not the line where the script begins.
///
/// Measured on the binary of v1.1.37.02 (`scripts/v1-refusal-order-probes/`,
/// read with `read-the-dialog.py`): the text that the refusal names is the
/// merged logical line -- the directive and the lines that continue it -- and
/// the line of the refusal is the line of the directive. The `#NoSuchDirective`
/// of the line 2 and the `, x` of the line 3 are the "#NoSuchDirective, x" of
/// the line 2. A line that holds no action does not take the directive after it
/// into its own text: the `zzz` of the line 1 and the `#NoSuchDirective` of the
/// line 2 are the `zzz` of the line 1, and the `, x` that follows is not a
/// part of it. A section is the other way: the `#NoEnv` of the line 1 and the
/// `body` of the line 3 are the `#NoEnvbody` of the line 1.
#[test]
fn the_line_of_a_refusal_of_a_directive_is_the_line_of_the_directive() {
    for (script, message, line) in [
        (
            "FileAppend, % \"marker`n\", *\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            2,
        ),
        (
            "FileAppend, % \"marker`n\", *\n#NoSuchDirective\nx := \"abc",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            2,
        ),
        (
            ")\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: )",
            1,
        ),
        (
            "x := \"abc\n#NoSuchDirective",
            "Missing close-quote\n     Specifically: \"abc",
            1,
        ),
        (
            "zzz\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "zzz\n#NoSuchDirective\n, x",
            "This line does not contain a recognized action.\n     Specifically: zzz",
            1,
        ),
        (
            "#NoSuchDirective\n, x",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
            1,
        ),
        (
            "FileAppend, % \"marker`n\", *\n#NoSuchDirective\n, x",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective, x",
            2,
        ),
        (
            "#NoEnv\n(\nbody\n)\n#NoSuchDirective",
            "This line does not contain a recognized action.\n     Specifically: #NoEnvbody",
            1,
        ),
        // A code line does not take the directive after it into its own text,
        // and the directive that comes after a code line is the one that is
        // reported with the lines that continue it.
        (
            "FileAppend, % \"marker`n\", *\n#NoSuchDirective\n#Include \"a-file-that-is-not-there.ahk\"",
            "This line does not contain a recognized action.\n     Specifically: #NoSuchDirective",
            2,
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_line_of_the_refusal_of_the_load(script), line, "{script}");
    }
}

/// A directive of the v1 that the tree carries is still a directive.
///
/// Measured on the binary of v1.1.37.02: the `#NoEnv` of a script that has
/// nothing else loads, and the case of the name does not matter.
#[test]
fn a_directive_that_the_v1_carries_still_loads() {
    for script in ["#NoEnv", "#noenv", "#NoTrayIcon\nExitApp"] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script}"
        );
    }
}

/// The expression of an assignment of the v1 that is not complete is the
/// empty text.
///
/// Measured on the binary of v1.1.37.02: the operand that is not there
/// poisons the value that holds it, and the join of a literal text with the
/// operator that wants a number is one of the values that hold it -- the
/// `x = % "a"+` leaves `x` at the empty text, and so do the `x = % "a" +`,
/// the `x = % "a" + ; c`, the `x = % "a" + +`, the `x = % "a" + -`, the
/// `x = % ("a")+` and the `x := "a"+`. The tree left `x` at the "a". The
/// expressions that are complete are not touched: the `x = % "a" + 1` is the
/// "a1" and the `x = % 1 + 2` is the 3.
#[test]
fn the_expression_that_is_not_complete_is_the_empty_text() {
    for (script, output) in [
        ("x = % \"a\"+", "[]"),
        ("x = % \"a\" +", "[]"),
        ("x = % \"a\" + ; c", "[]"),
        ("x = % \"a\" + +", "[]"),
        ("x = % \"a\" + -", "[]"),
        ("x = % (\"a\")+", "[]"),
        ("x := \"a\"+", "[]"),
        ("x := \"a\" +", "[]"),
        ("x = % \"a\" + 1", "[a1]"),
        ("x = % \"a\" + \"b\"", "[ab]"),
        ("x = % 1 + 2", "[3]"),
        ("x = % \"a\"", "[a]"),
    ] {
        let report = run(&format!("{script}\nFileAppend, [%x%], *"));
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// The value that holds the operand that is not there is the empty text
/// wherever it is written.
///
/// Measured on the binary of v1.1.37.02: the `return "a"+` of a function
/// answers the empty text, the `x .= "a"+` leaves `x` at what it was, and
/// the `x := "a"+` of a block leaves `x` at the empty text.
#[test]
fn the_operand_that_is_not_there_is_the_empty_text_in_a_return_and_in_a_join() {
    for (script, output) in [
        (
            "f()\n{\nreturn \"a\"+\n}\ny := f()\nFileAppend, [%y%], *",
            "[]",
        ),
        ("x = q\nx .= \"a\"+\nFileAppend, [%x%], *", "[q]"),
        (
            "if (1)\n{\nx := \"a\"+\n}\nFileAppend, [%x%], *",
            "[]",
        ),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), output, "{script}");
    }
}

/// Measured against official v1.1.37.02 (`scripts/v1-poison-probes/results.json`):
/// dynamic calls through `g.(1)` ignore excess arguments like `g.Call(1)`,
/// calling a non-object value `H.(1)` answers empty text, variadic `g.Call(a*)`
/// spreads `a` and runs `F()`, and `g.Call(a*, 1,,2)` poisons the call to empty text.
#[test]
fn v1_dynamic_calls_and_variadic_spread_match_official() {
    let prelude = "F() {\nreturn \"f\"\n}\nH(a) {\nreturn \"h\"\n}\ng := Func(\"F\")\na := [1, 2]\n";
    for (body, expected) in [
        ("x := g.(1)\nFileAppend, [%x%], *", "[f]"),
        ("x := H.(1)\nFileAppend, [%x%], *", "[]"),
        ("x := g.Call(a*)\nFileAppend, [%x%], *", "[f]"),
        ("x := g.Call(a*, 1,,2)\nFileAppend, [%x%], *", "[]"),
        ("x := g.Call((), a*)\nFileAppend, [%x%], *", "[]"),
    ] {
        let script = format!("{prelude}{body}");
        let report = run(&script);
        assert!(report.ok, "{body}: {:?}", report.error);
        assert_eq!(the_output(&report), expected, "{body}");
    }
}

/// Non-BMP characters occupy 2 UTF-16 code units in v1 `RegExMatch` position
/// mode (`P)`) and return position, and PCRE Unicode properties (`\p{L}`,
/// `(*UCP)`, non-ASCII `i)`) match cleanly.
#[test]
fn v1_regex_utf16_non_bmp_and_unicode_properties() {
    let script = "\
s := Chr(0x1F600) \"abc\"\n\
p := RegExMatch(s, \"P)(abc)\", m)\n\
p2 := RegExMatch(\"CAFÉ\", \"i)café\")\n\
p3 := RegExMatch(\"123café\", \"(*UCP)\\w+\", w)\n\
p4 := RegExMatch(\"99Ω\", \"\\p{L}\", u)\n\
FileAppend, % p \":\" m \":\" mPos1 \":\" mLen1 \":\" p2 \":\" p3 \":\" w \":\" p4 \":\" u, *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    // U+1F600 is 2 UTF-16 code units, so "abc" starts at unit 3 with length 3.
    assert_eq!(the_output(&report), "3:3:3:3:1:1:123café:3:Ω");
}
