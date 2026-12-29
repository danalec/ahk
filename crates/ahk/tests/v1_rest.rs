//! The defects of the v1 that the official binary answers one way and the
//! tree another: the ones of `docs/pending.md` that this round carries.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-headless/bin/v1/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
//! the text of the refusal, the line it names, what is loaded and what is not,
//! and the values that the script wrote to `*`. When the binary and the tree
//! disagree, the binary is the authority.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time.
static THE_TURN: Mutex<()> = Mutex::new(());

/// A message box the fake was asked for: the text, the title, the options and
/// the time the box waits for the person.
type TheBoxOfTheFake = (String, String, i64, Option<f64>);

/// A desktop that does nothing.
struct Fake {
    /// The boxes the fake was asked for, in the order of the questions.
    boxes: RefCell<Vec<TheBoxOfTheFake>>,
}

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
        Err("this fake has no processes".into())
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _name: &str) -> Result<String, String> {
        Err("this fake has no screen".into())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no pixel".into())
    }
}
impl Dialogs for Fake {
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.boxes
            .borrow_mut()
            .push((text.to_string(), title.to_string(), options, timeout));
        Ok("OK".to_string())
    }
}

/// Run a script of the v1 and answer with the report.
fn run(script: &str) -> Report {
    let (report, _boxes) = run_and_the_boxes(script);
    report
}

/// Run a script of the v1 and answer with the report and the boxes that the
/// fake was asked for.
fn run_and_the_boxes(script: &str) -> (Report, Vec<TheBoxOfTheFake>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        boxes: RefCell::new(Vec::new()),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let boxes = desktop.boxes.borrow().clone();
    (report, boxes)
}

/// The refusal of the load of a script of the v1.
fn the_refusal_of_the_load(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.message
}

/// The line and the column that the refusal of the load of a script of the v1
/// names.
fn the_place_of_the_refusal_of_the_load(script: &str) -> (u32, u32) {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    (error.line, error.column)
}

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The answer of the `RegExMatch` of the v1 for a text and a pattern: the
/// place of the match, the text of it, the text of the first group and the
/// length of the match in the units of UTF-16, or the message of the error
/// when the pattern does not compile.
///
/// The `hay` is the expression of the v1 that builds the text, so that a text
/// that holds a newline or a code point outside the BMP can be asked for.
fn the_answer_of_the_match(hay: &str, pattern: &str) -> String {
    let report = run(&format!(
        "hay := {hay}\n\
         p := \"{pattern}\"\n\
         answer := \"\"\n\
         try {{\n\
         \x20   pos := RegExMatch(hay, p, ov)\n\
         \x20   answer := \"TAKEN|pos=\" pos \"|ov=[\" ov \"]|ov1=[\" ov1 \"]|len=\" StrLen(ov)\n\
         }} catch e {{\n\
         \x20   answer := \"REFUSED|\" e.Message\n\
         }}\n\
         FileAppend, %answer%, *\n"
    ));
    assert!(report.ok, "{pattern}: {:?}", report.error);
    report.output.concat()
}

/// The `` `0 `` of the v1 is the digit `0`.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, a`0b, *` writes
/// `a0b`, the `(1 `0)` is the text `10`, and the fourth parameter of the
/// `MsgBox` -- the time the box waits -- reads the digit, so the `` `0 ``
/// answers the same as the `0` that is written. The tree read the character
/// NUL, which is what the v2 reads.
#[test]
fn the_escape_of_the_digit_zero_is_the_digit() {
    let report = run("FileAppend, a`0b, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "a0b");

    let report = run("x := 1\nFileAppend, % \"[\" (x `0) \"]\", *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[10]");

    let (_, with_the_digit) = run_and_the_boxes("MsgBox, 0, T, hello, 0");
    let (_, with_the_escape) = run_and_the_boxes("MsgBox, 0, T, hello, `0");
    assert_eq!(with_the_digit.len(), 1);
    assert_eq!(with_the_escape, with_the_digit);
}

/// The property `\p{Any}` of the `RegExMatch` holds every character.
///
/// Measured on the binary of v1.1.37.02: the `\p{Any}` holds any character at
/// all -- the newline that the `.` refuses and a code point outside the BMP,
/// whose length is two units of UTF-16 -- and the `\P{Any}` holds nothing, so
/// the `\P{Any}a` and the `a\P{Any}` find nothing.
#[test]
fn the_property_any_holds_every_character() {
    for (hay, pattern, answer) in [
        ("\"abc\"", "\\p{Any}", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "\\P{Any}", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        ("\"abc\"", "[\\p{Any}]", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "[\\P{Any}]", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        ("\"abc\"", "[^\\p{Any}]", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        ("\"abc\"", "[\\P{Any}a]", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "[^ \\P{Any}]", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "\\p{Any}+", "TAKEN|pos=1|ov=[abc]|ov1=[]|len=3"),
        ("\"abc\"", "\\p{Any}*", "TAKEN|pos=1|ov=[abc]|ov1=[]|len=3"),
        ("\"abc\"", "\\p{Any}?", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "\\p{Any}{2}", "TAKEN|pos=1|ov=[ab]|ov1=[]|len=2"),
        ("\"abc\"", "(?i)\\p{Any}", "TAKEN|pos=1|ov=[a]|ov1=[]|len=1"),
        ("\"abc\"", "(\\p{Any})", "TAKEN|pos=1|ov=[a]|ov1=[a]|len=1"),
        ("\"abc\"", "(?<=\\p{Any})", "TAKEN|pos=2|ov=[]|ov1=[]|len=0"),
        ("\"abc\"", "\\P{Any}a", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        ("\"abc\"", "a\\P{Any}", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        (
            "Chr(10) \"b\"",
            "\\p{Any}",
            "TAKEN|pos=1|ov=[\n]|ov1=[]|len=1",
        ),
        ("Chr(10) \"b\"", "\\P{Any}", "TAKEN|pos=0|ov=[]|ov1=[]|len=0"),
        (
            "Chr(0x1F600) \"b\"",
            "\\p{Any}",
            "TAKEN|pos=1|ov=[\u{1F600}]|ov1=[]|len=2",
        ),
        (
            "Chr(0x1F600) \"b\"",
            "[\\p{Any}]",
            "TAKEN|pos=1|ov=[\u{1F600}]|ov1=[]|len=2",
        ),
    ] {
        assert_eq!(the_answer_of_the_match(hay, pattern), answer, "{pattern}");
    }
}

/// The verb `(*SKIP)` of the `RegExMatch` is the verb `(*PRUNE)`.
///
/// Measured on the binary of v1.1.37.02: the `(*SKIP)` answers what the
/// `(*PRUNE)` answers on every template that tells them apart -- the
/// `a(*SKIP)b|ac` of the text `ac` finds nothing, where the pattern without
/// the verb finds the `ac` -- and the `(*SKIP:name)` and the `(*SKIP:)` do
/// nothing at all.
#[test]
fn the_verb_skip_is_the_verb_prune() {
    assert_eq!(
        the_answer_of_the_match("\"aab\"", "a(*SKIP)b"),
        "TAKEN|pos=2|ov=[ab]|ov1=[]|len=2"
    );
    assert_eq!(
        the_answer_of_the_match("\"ac\"", "a(*SKIP)b|ac"),
        "TAKEN|pos=0|ov=[]|ov1=[]|len=0"
    );
    for (hay, with_the_verb, with_prune) in [
        ("\"aab\"", "a(*SKIP)b", "a(*PRUNE)b"),
        ("\"ac\"", "a(*SKIP)b|ac", "a(*PRUNE)b|ac"),
        ("\"aab\"", "a+(*SKIP)ab", "a+(*PRUNE)ab"),
        ("\"abc\"", "(a(*SKIP)b)|c", "(a(*PRUNE)b)|c"),
    ] {
        assert_eq!(
            the_answer_of_the_match(hay, with_the_verb),
            the_answer_of_the_match(hay, with_prune),
            "{hay} / {with_the_verb}"
        );
    }
    for pattern in ["a(*SKIP:x)b", "a(*SKIP:)b"] {
        assert_eq!(
            the_answer_of_the_match("\"aab\"", pattern),
            the_answer_of_the_match("\"aab\"", "ab"),
            "{pattern}"
        );
    }
    assert_eq!(
        the_answer_of_the_match("\"ac\"", "a(*SKIP:x)b|ac"),
        "TAKEN|pos=1|ov=[ac]|ov1=[]|len=2"
    );
}

/// The order of the refusal of a duplicate label and of a line that holds no
/// action.
///
/// Measured on the binary of v1.1.37.02: the v1 reports the first refusal by
/// the order of the lines, so the `lbl:` / `lbl:` / `)` is the duplicate
/// label of the line 2 and not the `)` of the line 3. The order of the other
/// refusals of the load -- a line that holds no action before an unknown
/// directive, a `)` before an unknown directive, a merged directive line
/// before an unknown directive -- is not carried: the tree refuses the
/// unknown directive while it reads the lines, before the parser sees the
/// lines that come before it.
#[test]
fn the_duplicate_label_comes_before_a_line_that_holds_no_action() {
    for (script, message, line) in [
        (
            "lbl:\nlbl:\n)",
            "Duplicate label.\n     Specifically: lbl",
            2,
        ),
        (
            "lbl:\nlbl:",
            "Duplicate label.\n     Specifically: lbl",
            2,
        ),
        (
            ")\nlbl:\nlbl:",
            "This line does not contain a recognized action.\n     Specifically: )",
            1,
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), message, "{script}");
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, line, "{script}");
    }
}

/// The failure of the `FileAppend` and of the `FileDelete` throws inside a
/// `try`.
///
/// Measured on the binary of v1.1.37.02: inside a `try` the `FileAppend` that
/// could not write -- into a folder that is not there, and with no file at
/// all -- and the `FileDelete` of a file that is not there throw an error that
/// a `catch` takes: the `What` is the command, the `Message` is the number of
/// the files that failed, the `Extra` is empty and the `Line` is the line of
/// the command. The `ErrorLevel` is not set at all, so it is zero after the
/// `catch`.
#[test]
fn the_failure_of_the_file_append_and_of_the_file_delete_throws_inside_a_try() {
    for (command, what, message) in [
        (
            "FileAppend, x, C:\\no\\such\\folder\\f.txt",
            "FileAppend",
            "1",
        ),
        ("FileAppend", "FileAppend", "1"),
        ("FileDelete, C:\\no\\such\\file\\zz.txt", "FileDelete", "1"),
        ("FileDelete, C:\\no\\such\\folder\\f.txt", "FileDelete", "1"),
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
    }
}

/// The pattern of the `FileDelete` whose folder cannot be read is not a
/// failure of the command.
///
/// Measured on the binary of v1.1.37.02: the `FileDelete` of a pattern in a
/// folder that is not there does not throw inside a `try` and does not stop
/// the script outside one -- the `ErrorLevel` is zero and the script goes on
/// -- and neither does the pattern that matches nothing.
#[test]
fn the_pattern_of_the_file_delete_that_reads_nothing_does_not_throw() {
    for script in [
        "try {\n  FileDelete, C:\\no\\such\\folder\\*.txt\n} catch e {\n  FileAppend, % \"caught`n\", *\n}\nFileAppend, % \"end el=\" ErrorLevel \"`n\", *",
        "FileDelete, C:\\no\\such\\folder\\*.txt\nFileAppend, % \"end el=\" ErrorLevel \"`n\", *",
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(the_output(&report), "end el=0\n", "{script}");
    }
}

/// Outside a `try` the failure of the `FileAppend` and of the `FileDelete`
/// only sets the `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` is one for the
/// `FileAppend` into a folder that is not there, for the `FileAppend` with no
/// file at all and for the `FileDelete` of a file that is not there, and it
/// is zero for the `FileDelete` of a pattern in a folder that is not there.
#[test]
fn the_failure_of_the_file_append_and_of_the_file_delete_sets_the_error_level() {
    let report = run(concat!(
        "FileAppend, x, C:\\no\\such\\folder\\f.txt\n",
        "a1 := ErrorLevel\n",
        "FileAppend\n",
        "a2 := ErrorLevel\n",
        "FileDelete, C:\\no\\such\\file\\zz.txt\n",
        "a3 := ErrorLevel\n",
        "FileDelete, C:\\no\\such\\folder\\*.txt\n",
        "a4 := ErrorLevel\n",
        "FileAppend, % \"[\" a1 \"] [\" a2 \"] [\" a3 \"] [\" a4 \"]`n\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "[1] [1] [1] [0]\n");
}

/// The failure of the `Run` and of the `RunWait` throws inside a `try`.
///
/// Measured on the binary of v1.1.37.02: the `What` is the command, the
/// `Message` is "Failed attempt to launch program or document:" with the
/// action and the params on the lines under it, the `Extra` is the reason
/// that the machine gave and the `Line` is the line of the command. The
/// `ErrorLevel` is not set at all, so it is zero after the `catch`.
#[test]
fn the_failure_of_a_run_throws_inside_a_try() {
    for (command, what) in [
        ("Run, Z:\\no-such-program-v1rest.exe", "Run"),
        ("RunWait, Z:\\no-such-program-v1rest.exe", "RunWait"),
    ] {
        let script = format!(
            "try {{\n  {command}\n}} catch e {{\n  FileAppend, % \"What=\" e.What \"`nMessage=\" e.Message \"`nExtra=\" e.Extra \"`nLine=\" e.Line \"`n\", *\n}}\nFileAppend, % \"end el=\" ErrorLevel \"`n\", *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!(
                "What={what}\nMessage=Failed attempt to launch program or document:\nAction: <Z:\\no-such-program-v1rest.exe>\nParams: <>\nExtra=this desktop cannot launch a program\nLine=2\nend el=0\n"
            ),
            "{command}"
        );
    }
}

/// The `Message` of a `Run` that failed names the action and the params.
///
/// Measured on the binary of v1.1.37.02: the target that begins with a quote
/// is the action up to the quote that closes it, and the text after it is the
/// params; the target that does not is the action up to the end of the first
/// word that holds a point.
#[test]
fn the_message_of_a_run_names_the_action_and_the_params() {
    for (target, action, params) in [
        (
            "Z:\\no-such-program-v1rest.exe",
            "Z:\\no-such-program-v1rest.exe",
            "",
        ),
        (
            "Z:\\no-such-program-v1rest.exe arg1 arg2",
            "Z:\\no-such-program-v1rest.exe",
            "arg1 arg2",
        ),
        (
            "\"C:\\no such dir\\app.exe\" arg1",
            "C:\\no such dir\\app.exe",
            "arg1",
        ),
        (
            "C:\\no such dir\\app.exe arg1",
            "C:\\no such dir\\app.exe",
            "arg1",
        ),
    ] {
        let script = format!(
            "try {{\n  Run, {target}\n}} catch e {{\n  FileAppend, % e.Message, *\n}}"
        );
        let report = run(&script);
        assert!(report.ok, "{target}: {:?}", report.error);
        assert_eq!(
            the_output(&report),
            format!(
                "Failed attempt to launch program or document:\nAction: <{action}>\nParams: <{params}>"
            ),
            "{target}"
        );
    }
}

/// Outside a `try` the failure of a `Run` stops the script.
///
/// Measured on the binary of v1.1.37.02: the lines before it ran, the lines
/// after it did not, and the error is the message of the failure with the
/// reason that the machine gave after "Specifically:".
#[test]
fn the_failure_of_a_run_outside_a_try_stops_the_script() {
    let report = run(concat!(
        "FileAppend, % \"before`n\", *\n",
        "Run, Z:\\no-such-program-v1rest.exe\n",
        "FileAppend, % \"after`n\", *\n",
    ));
    assert!(!report.ok);
    assert_eq!(the_output(&report), "before\n");
    assert_eq!(
        report.error.unwrap(),
        "Failed attempt to launch program or document:\nAction: <Z:\\no-such-program-v1rest.exe>\nParams: <>\n     Specifically: this desktop cannot launch a program"
    );
}

/// The options that say "useerrorlevel" make the failure of a `Run` a value.
///
/// Measured on the binary of v1.1.37.02: nothing is thrown and the script
/// does not stop -- the `ErrorLevel` is the word `ERROR` and the script goes
/// on.
#[test]
fn the_options_that_say_use_error_level_make_the_failure_of_a_run_a_value() {
    for command in [
        "Run, Z:\\no-such-program-v1rest.exe, , UseErrorLevel",
        "RunWait, Z:\\no-such-program-v1rest.exe, , UseErrorLevel",
    ] {
        let script = format!(
            "{command}\nFileAppend, % \"el=[\" ErrorLevel \"]`n\", *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(the_output(&report), "el=[ERROR]\n", "{command}");
    }
}

#[test]
fn wave_a_v1_overflow_and_concat_regressions() {
    let report = run(concat!(
        "a := SubStr(\"\", -9223372036854775808)\n",
        "b := SubStr(\"abc\", 1, -9223372036854775808)\n",
        "c := Abs(-9223372036854775808)\n",
        "d := Round(1.5, 10)\n",
        "s := \"a\"\n",
        "s .= []\n",
        "SetFormat, Integer, H\n",
        "h := \"x=\"\n",
        "h .= 255\n",
        "FileAppend, % a \"|\" b \"|\" (c < 0) \"|\" d \"|\" s \"|\" h \"`n\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "||0x1|1.5000000000|a|x=0xFF\n");
}

#[test]
fn wave_b_v1_comment_continuation_and_ternary_regressions() {
    let report = run(concat!(
        "/*\n",
        "#CommentFlag //\n",
        "#EscapeChar \\\n",
        "#Delimiter |\n",
        "*/\n",
        "a := \"n\"\n",
        "s := a\n",
        ".=\n",
        "+ 1\n",
        "k := 5\n",
        "m := k\n",
        "++\n",
        "cond := 1\n",
        "obj := {a: cond ? 10 : 20}\n",
        "FileAppend, % s \"|\" k \"|\" obj[\"a\"] \"`n\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(the_output(&report), "n1|5|10\n");
    assert!(ahk::parse_with("obj := {cond ? 10 : 20}\n", dialect::v1()).is_err());
}
