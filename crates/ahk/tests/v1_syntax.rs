//! The lines of the v1 that the binary reads one way and the tree another.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build: the text of the refusal, the line
//! it names, what is loaded and what is not. When the binary and the tree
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
        Err("this fake has no screen".into())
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
///
/// Measured on the binary of v1.1.37.02: the value of a parameter of a
/// command of the v1 is checked when the script loads, and the script does
/// not run at all.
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

/// The name of a variable of a parameter that is read as an expression is refused.
///
/// Measured on the binary of v1.1.37.02: the parameter that wants a number is
/// read as an expression when the script loads, and so is the parameter that
/// begins with the percent sign and a space. Every name of it that carries an
/// illegal character is refused with "The following variable name contains an
/// illegal character:" and the name between double quotes, the escapes of the
/// name being applied before it is looked at -- the `Sleep, a`b` is refused
/// with the name "a<backspace>" and the `Sleep, a"b` with the name `a"b` --
/// and the leftmost name that is not one is the one that is named. The name
/// that the percent signs hold is refused the same way; the name that a
/// percent sign is glued to is a piece of a name that the script builds, and
/// the v1 does not check it.
#[test]
fn the_name_of_a_parameter_that_wants_a_number_is_refused() {
    for (script, name) in [
        ("Sleep, a`b", "a\u{8}"),
        ("Sleep, a`b + 1", "a\u{8}"),
        ("Sleep, 1 + a`b", "a\u{8}"),
        ("Sleep, 1 + 1 + a`b", "a\u{8}"),
        ("Sleep, a + a`b", "a\u{8}"),
        ("Sleep, \"x\" + a`b", "a\u{8}"),
        ("Sleep, (a`b)", "a\u{8}"),
        ("Sleep, (a + a`b)", "a\u{8}"),
        ("Sleep, a + (a`b)", "a\u{8}"),
        ("Sleep, f(x, a`b)", "a\u{8}"),
        ("Sleep, a`b.c", "a\u{8}"),
        ("Sleep, 1`b", "1\u{8}"),
        ("Sleep, `b", "\u{8}"),
        ("Sleep, a\"b", "a\"b"),
        ("Sleep, a`nb", "a\nb"),
        ("Sleep, a`rb", "a\rb"),
        ("Sleep, a`vb", "a\u{b}b"),
        ("Sleep, a`fb", "a\u{c}b"),
        ("Sleep, % a`b", "a\u{8}"),
        ("Sleep, a`b, 5", "a\u{8}"),
        ("Sleep, %a`b%", "a\u{8}"),
        ("Sleep, %a`b% + 1", "a\u{8}"),
        ("Sleep, %a-b%", "a-b"),
        ("Sleep, %a.b%", "a.b"),
        ("Sleep, a%a`b%", "a\u{8}"),
        ("Sleep, 1 %a`b%", "a\u{8}"),
        ("Sleep, x %a`b%", "a\u{8}"),
        ("Sleep, %a% + %a`b%", "a\u{8}"),
        ("Sleep, %a%+%a`b%", "a\u{8}"),
        ("Sleep, %a`b% %c%", "a\u{8}"),
        ("Sleep, a`b %c%", "a\u{8}"),
        ("Sleep, a`b %c`d", "a\u{8}"),
        ("Sleep, a`b%a`b%", "a\u{8}"),
        ("Random, x, a`b, 5", "a\u{8}"),
        ("EnvAdd, x, a`b", "a\u{8}"),
        ("IfEqual, 1, 1, Sleep, a`b", "a\u{8}"),
        ("#EscapeChar \\\nSleep, a\\b", "a\u{8}"),
        // The parameter that the percent sign and the space force to be an
        // expression is read the way the one that wants a number is.
        ("FileAppend, % a`b, *", "a\u{8}"),
        ("FileAppend, % a\"b, *", "a\"b"),
        ("FileAppend, % \"a`\"b\", *", "b\""),
        ("FileAppend, % \"ab\"c\"d\", *", "c\"d\""),
        ("FileAppend, % 1 + a`b, *", "a\u{8}"),
        ("StringLen, out, % a`b", "a\u{8}"),
        ("FileAppend, % %a`b%, *", "a\u{8}"),
        ("FileAppend, % f(x, a`b), *", "a\u{8}"),
        ("FileAppend, % (a`b), *", "a\u{8}"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("The following variable name contains an illegal character:\n\"{name}\""),
            "{script}"
        );
    }
    // The character that ends a name is refused before the name: the single
    // quote and the backslash are illegal in an expression.
    for (script, refusal, place) in [
        (
            "Sleep, a'b",
            "The leftmost character above is illegal in an expression.\n     Specifically: 'b",
            (1, 9),
        ),
        (
            "Sleep, 1'2",
            "The leftmost character above is illegal in an expression.\n     Specifically: '2",
            (1, 9),
        ),
        (
            "Sleep, a\\b",
            "The leftmost character above is illegal in an expression.\n     Specifically: \\b",
            (1, 9),
        ),
        (
            "Sleep, a`b\\c",
            "The leftmost character above is illegal in an expression.\n     Specifically: \\c",
            (1, 11),
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
        assert_eq!(
            the_place_of_the_refusal_of_the_load(script),
            place,
            "{script}"
        );
    }
    // The names that the v1 does not check: the script loads.
    for script in [
        "Sleep, a`c",
        "Sleep, a`%b",
        "Sleep, 1`2",
        "Sleep, a`.b",
        "Sleep, a`sb",
        "Sleep, a`tb",
        "Sleep, a`0b",
        "Sleep, a b",
        "Sleep, a.b",
        "Sleep, 100abc",
        "Sleep, 1+",
        "Sleep, \"abc\"",
        "Sleep, a[b]",
        "Sleep, (1)",
        "Sleep, 1 + 2",
        "Sleep, a%b%",
        "Sleep, a`b%c%",
        "Sleep, %c%a`b",
        "Sleep, %a`sb%",
        "Sleep, %a`0b%",
        "Sleep, % a.b",
        "FileAppend, % %a`sb%, *",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "{script} loads"
        );
    }
}

/// The escape that ends a text is dropped.
///
/// Measured on the binary of v1.1.37.02: the v1 drops the escape that ends a
/// text -- the `x = a`` leaves `x` at "a", the `x = a``` leaves it at "a`",
/// the `x := "a`"` is the text "a" and, with a `#EscapeChar \`, the `x = a\`
/// leaves it at "a". The escape that ends a line of a section is dropped too
/// and the linefeed that joins the lines stays: the body `a`` and `b` writes
/// "a\nb", and the string of the option `Join` that is a lone escape joins
/// the lines with nothing.
#[test]
fn the_escape_that_ends_a_text_is_dropped() {
    for (script, output) in [
        ("x = a`\nFileAppend, [%x%], *", "[a]"),
        ("x = a``\nFileAppend, [%x%], *", "[a`]"),
        ("x := \"a`\"\nFileAppend, [%x%], *", "[a]"),
        ("#EscapeChar \\\nx = a\\\nFileAppend, [%x%], *", "[a]"),
        ("FileAppend,\n(\na`\nb\n), *", "a\nb"),
        ("FileAppend,\n( Join`\na\nb\n), *", "ab"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{script}");
    }
}

/// The refusal of a parameter names the text without the escape that ends it.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, a, *, x`` is
/// refused with "Parameter #3 invalid." and the "x", and the
/// `FileAppend, a, *, x``` with the "x`".
#[test]
fn the_refusal_of_a_parameter_drops_the_escape_that_ends_the_text() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend, a, *, x`"),
        "Parameter #3 invalid.\n     Specifically: x"
    );
    assert_eq!(
        the_refusal_of_the_load("FileAppend, a, *, x``"),
        "Parameter #3 invalid.\n     Specifically: x`"
    );
}

/// The escape that ends the line of a command carries the first character of
/// the line that continues it.
///
/// Measured on the binary of v1.1.37.02: the v1 joins the line that continues
/// a line to it before it reads the escapes, so the escape that ends the line
/// of a command carries the first character of the line that comes: the
/// `FileAppend, a`` and the `, *` are the one parameter "a, *" and the command
/// writes nothing, and so do the `, b`, the `+ *` and the `, *` that comes
/// after a section whose last line ends with the escape.
#[test]
fn the_escape_that_ends_the_line_of_a_command_carries_the_line_that_continues_it() {
    for script in [
        "FileAppend, a`\n, *",
        "FileAppend, a`\n, b",
        "FileAppend, a`\n+ *",
        "FileAppend,\n(\na`\n), *",
        "FileAppend,\n(\na`\n)\n, *",
        "#EscapeChar \\\nFileAppend, a\\\n, *",
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert!(report.output.is_empty(), "{script}: {:?}", report.output);
    }
}

/// The percent sign that an escape carries inside a name is refused.
///
/// Measured on the binary of v1.1.37.02: while the v1 looks for the percent
/// sign that closes the name that a percent sign opened, the percent sign
/// that an escape carries is refused with "Invalid `%." and the text with its
/// escapes read -- the whole parameter for a parameter of a command or for the
/// value of a legacy assignment, and the operand for an expression.
#[test]
fn the_percent_sign_that_an_escape_carries_inside_a_name_is_refused() {
    for (script, text) in [
        ("FileAppend, a%b`%c, *", "a%b%c"),
        ("FileAppend, %a`%b%, *", "%a%b%"),
        ("FileAppend, %a`%b, *", "%a%b"),
        ("FileAppend, a%b`%, *", "a%b%"),
        ("FileAppend, a%b`%c`%d, *", "a%b%c%d"),
        ("FileAppend, a%b%c%`%d, *", "a%b%c%%d"),
        ("FileAppend, a%b c`%d, *", "a%b c%d"),
        ("x = a%b`%c", "a%b%c"),
        ("#EscapeChar \\\nFileAppend, a%b\\%c, *", "a%b%c"),
        ("x := a%b`%c", "a%b%c"),
        ("x := %a`%b%", "%a%b%"),
        ("x := a%b`%c + 1", "a%b%c"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Invalid `%.\n     Specifically: {text}"),
            "{script}"
        );
    }
}

/// The percent sign that an escape carries is a literal when no name is open,
/// and an escape that carries another character is a part of the name.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, a`%b, *` writes
/// "a%b", the `FileAppend, a%b%c`%d, *` writes "aBc%d" when `b` is "B", and
/// the `FileAppend, % "a%b`%c", *` writes "a%b%c". The `a%b`,c%` is refused
/// with the name "b,c" and not with the percent sign, the `a`%b%c` is refused
/// with the name that misses its ending percent sign, the `a%%`%b` with the
/// empty reference, and the `x := a % b`%c` with the operand "%" that misses
/// its ending percent sign.
#[test]
fn the_percent_sign_that_an_escape_carries_is_a_literal_when_no_name_is_open() {
    for (script, output) in [
        ("FileAppend, a`%b, *", "a%b"),
        ("b = B\nFileAppend, a%b%c`%d, *", "aBc%d"),
        ("FileAppend, % \"a%b`%c\", *", "a%b%c"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{script}");
    }
    for (script, refusal) in [
        (
            "FileAppend, a`%b%c, *",
            "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b%c",
        ),
        (
            "FileAppend, a%b`,c%, *",
            "The following variable name contains an illegal character:\n\"b,c\"",
        ),
        (
            "FileAppend, a%%`%b, *",
            "Empty variable reference (%%).\n     Specifically: a%%%b",
        ),
        (
            "x := a % b`%c",
            "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
    }
}

/// The `#EscapeChar %` is refused, and the `#EscapeChar ,` is not read as an
/// escape character.
///
/// Measured on the binary of v1.1.37.02: the `#EscapeChar %` is refused when
/// the script loads with "Parameter #1 invalid." and the line of the directive
/// the way the script wrote it, without its comment -- the case of the name
/// and the spaces of the line are kept, the line and the column of the
/// directive are the ones it names, and the first character of the argument is
/// the one that is looked at. The `#EscapeChar ,` is not read as an escape
/// character: the lines that follow it keep the escape character that was in
/// force, so the `x = a,n` is the text "a,n", the backtick still escapes, and
/// the commas of a command still separate its parameters.
#[test]
fn the_escape_char_of_the_percent_sign_is_refused_and_the_comma_is_not_an_escape() {
    for (script, text) in [
        ("#EscapeChar %", "#EscapeChar %"),
        ("#escapechar %", "#escapechar %"),
        ("#EscapeChar  %", "#EscapeChar  %"),
        ("#EscapeChar %x", "#EscapeChar %x"),
        ("#EscapeChar % ; comment", "#EscapeChar %"),
        ("  #EscapeChar %", "#EscapeChar %"),
        ("x := 1\n#EscapeChar %", "#EscapeChar %"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Parameter #1 invalid.\n     Specifically: {text}"),
            "{script}"
        );
    }
    assert_eq!(the_place_of_the_refusal_of_the_load("  #EscapeChar %"), (1, 3));
    assert_eq!(
        the_place_of_the_refusal_of_the_load("x := 1\n#EscapeChar %"),
        (2, 1)
    );
    for (script, output) in [
        ("#EscapeChar ,\nx = a,n\nFileAppend, [%x%], *", "[a,n]"),
        ("#EscapeChar ,\nx = a,,b\nFileAppend, [%x%], *", "[a,,b]"),
        ("#EscapeChar ,\nx = a`b\nFileAppend, [%x%], *", "[a\u{8}]"),
        ("#EscapeChar ,\nFileAppend, a`,b, *", "a,b"),
        ("#EscapeChar ,\nFileAppend, a, *", "a"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{script}");
    }
    // The commas still separate the parameters: the `a,b, *` is three
    // parameters and the third is not one that `FileAppend` takes.
    assert_eq!(
        the_refusal_of_the_load("#EscapeChar ,\nFileAppend, a,b, *"),
        "Parameter #3 invalid.\n     Specifically: *"
    );
    // The first character of the argument is the one that is looked at.
    assert!(ahk::parse_with("#EscapeChar x%", dialect::v1()).is_ok());
}

/// The statement that comes after the `else` of the v1 is the body of it, and
/// the one that holds no action is refused where it begins.
///
/// Measured on the binary of v1.1.37.02: the `else` of the v1 takes no
/// parameter, and what comes after it is a statement of its own -- one comma
/// may come between the two, and the statement is named from the place where
/// it begins, without its comment and without the whitespace around it. A
/// statement that begins with a comma, with an operator or with a label holds
/// no action the way a name or a number does.
#[test]
fn the_else_of_the_v1_names_the_statement_that_holds_no_action() {
    for (script, text, place) in [
        ("else, something", "something", (1, 7)),
        ("else something", "something", (1, 6)),
        ("else 5", "5", (1, 6)),
        ("else, a, b", "a, b", (1, 7)),
        ("else,   something", "something", (1, 9)),
        ("else , something", "something", (1, 8)),
        ("else, something ; comment", "something", (1, 7)),
        ("else,, something", ", something", (1, 6)),
        ("else, , something", ", something", (1, 7)),
        ("else StrLen \"abc\"", "StrLen \"abc\"", (1, 6)),
        ("else, %x%", "%x%", (1, 7)),
        ("else\tsomething", "something", (1, 6)),
        ("else + something", "+ something", (1, 6)),
        ("else foo, 1", "foo, 1", (1, 6)),
        ("else 1 + 2", "1 + 2", (1, 6)),
        ("else, \"text\"", "\"text\"", (1, 7)),
        ("else mylabel:", "mylabel:", (1, 6)),
        ("if 1\nelse, something", "something", (2, 7)),
        ("if 1\nelse something", "something", (2, 6)),
        ("if 1\n{\n}\nelse, something", "something", (4, 7)),
        ("if 1\n{\n}\nelse 5", "5", (4, 6)),
        ("if 1\n{\n}\nelse,\nsomething", "something", (5, 1)),
        ("if 1\nFileAppend, [yes], *\nelse, something", "something", (3, 7)),
        (
            "x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse, something",
            "something",
            (4, 7),
        ),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script}"
        );
        assert_eq!(
            the_place_of_the_refusal_of_the_load(script),
            place,
            "{script}"
        );
    }
}

/// The fourth parameter of the `MsgBox` of the v1 is read with its escapes.
///
/// Measured on the binary of v1.1.37.02: the v1 reads the text of the
/// parameter with its escapes before it asks whether it is a number, so the
/// ``MsgBox, 0, T, hello, 0.00`1`` closes by itself after a millisecond -- and
/// so does the `0.00\1` of a `#EscapeChar \`, whose elapsed time was measured
/// at 63 ms against the 2046 ms of a plain `2` -- and the `` `1 `` of the
/// first parameter keeps the four parameters as well. A text that is not a
/// number once its escapes are read is a part of the text of the box: the
/// ``1`x``, the ``1 `2`` and the `1 + 1` leave the box waiting for the person,
/// and so does a fifth parameter.
///
/// The options of the box are the number that the first parameter makes once
/// its escapes are read: the `` `1 `` of the first parameter is the options 1,
/// the way a plain `1` is, and the `0` of the other cases is the options 0.
#[test]
fn the_fourth_parameter_of_the_msg_box_of_the_v1_is_read_with_its_escapes() {
    for (script, text, options, timeout) in [
        ("MsgBox, 0, T, hello, 0.00`1", "hello", 0, Some(0.001)),
        ("MsgBox, 0, T, hello, 0.00`2", "hello", 0, Some(0.002)),
        ("MsgBox, 0, T, hello, `1", "hello", 0, Some(1.0)),
        (
            "#EscapeChar \\\nMsgBox, 0, T, hello, 0.00\\1",
            "hello",
            0,
            Some(0.001),
        ),
        ("MsgBox, `1, T, hello, 2", "hello", 1, Some(2.0)),
        (
            "#EscapeChar \\\nMsgBox, \\1, T, hello, 2",
            "hello",
            1,
            Some(2.0),
        ),
        ("MsgBox, 0, T, hello, %t%`1", "hello", 0, Some(1.0)),
        ("MsgBox, 0, T, hello, 1`x", "hello, 1x", 0, None),
        ("MsgBox, 0, T, hello, 1 `2", "hello, 1 2", 0, None),
        ("MsgBox, 0, T, hello, 1 + 1", "hello, 1 + 1", 0, None),
        ("MsgBox, 0, T, hello, 2, extra", "hello, 2, extra", 0, None),
        (
            "MsgBox, 0, T, hello, 0.00`1, extra",
            "hello, 0.001, extra",
            0,
            None,
        ),
    ] {
        let (report, boxes) = run_and_the_boxes(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(boxes.len(), 1, "{script}");
        assert_eq!(boxes[0].0, text, "{script}");
        assert_eq!(boxes[0].1, "T", "{script}");
        assert_eq!(boxes[0].2, options, "{script}");
        assert_eq!(boxes[0].3, timeout, "{script}");
    }
}

/// The `else` of the v1 that a parenthesis follows is a call to a function.
///
/// Measured on the binary of v1.1.37.02: the `else(something)` is refused with
/// "Call to nonexistent function." and the text `else(something)` at the
/// column of the word -- with an `if` before it and without one -- and a
/// script may define the function: the `else(x) { return x * 2 }` loads and
/// the `y := else(3)` is a call of it. The parenthesis that a space comes
/// before is the body of the `else` and not a call.
#[test]
fn the_else_that_a_parenthesis_follows_is_a_call_to_a_function() {
    for (script, place) in [
        ("else(something)", (1, 1)),
        ("else()", (1, 1)),
        ("if 1\n{\n}\nelse(something)", (4, 1)),
        ("if 1\nFileAppend, [yes], *\nelse(something)", (3, 1)),
        (
            "x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse(something)",
            (4, 1),
        ),
    ] {
        let text = if script.ends_with("else()") {
            "else()".to_string()
        } else {
            "else(something)".to_string()
        };
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Call to nonexistent function.\n     Specifically: {text}"),
            "{script}"
        );
        assert_eq!(
            the_place_of_the_refusal_of_the_load(script),
            place,
            "{script}"
        );
    }
    let report = run("else(x) {\nreturn x * 2\n}\ny := else(3)\nFileAppend, [%y%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[6]".to_string()]);
}

/// The `else` that an operator of an assignment follows is the name of a
/// variable.
///
/// Measured on the binary of v1.1.37.02: the `else = 5` writes the variable
/// "else" with the 5, the `else += 1` writes it with the 1 and the `else := 2`
/// writes it with the 2 -- and none of them is the other side of the `if` that
/// comes before it: the `if 1 { } else = 5` writes the variable and runs
/// nothing of the `if`.
#[test]
fn the_else_that_an_assignment_follows_is_the_name_of_a_variable() {
    for (script, output) in [
        ("else = 5\nFileAppend, [%else%], *", vec!["[5]"]),
        ("else += 1\nFileAppend, [%else%], *", vec!["[1]"]),
        ("else := 2\nFileAppend, [%else%], *", vec!["[2]"]),
        (
            "if 1\n{\n}\nelse = 5\nFileAppend, [%else%], *",
            vec!["[5]"],
        ),
        (
            "if 1\nFileAppend, [yes], *\nelse = 5\nFileAppend, [%else%], *",
            vec!["[yes]", "[5]"],
        ),
        (
            "x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse = 5\nFileAppend, [%else%], *",
            vec!["[5]"],
        ),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(
            report.output,
            output.iter().map(|text| text.to_string()).collect::<Vec<_>>(),
            "{script}"
        );
    }
}

/// The statement that comes after the `else` of the v1 runs, and it is the
/// other side of the `if`.
///
/// Measured on the binary of v1.1.37.02: the `else, FileAppend, hello, *` of
/// an `if` whose condition is false writes "hello", the one whose body is on
/// the line that comes writes "hi", and the `else (x := 1)` writes the
/// variable. The `else` of an `if` whose condition is true runs nothing.
#[test]
fn the_else_of_the_v1_runs_the_statement_that_comes_after_it() {
    for (script, output) in [
        ("if 0\n{\n}\nelse, FileAppend, hello, *", vec!["hello"]),
        ("if 0\n{\n}\nelse FileAppend, hello, *", vec!["hello"]),
        ("if 0\n{\n}\nelse,\nFileAppend, hi, *", vec!["hi"]),
        (
            "if 0\n{\n}\nelse (x := 1)\nFileAppend, [%x%], *",
            vec!["[1]"],
        ),
        (
            "x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse, FileAppend, [no], *",
            vec!["[no]"],
        ),
        ("if 1\n{\n}\nelse, FileAppend, hello, *", vec![]),
        ("if 1\n{\n}\nelse,", vec![]),
        ("if 1\n{\n}\nelse", vec![]),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(
            report.output,
            output.iter().map(|text| text.to_string()).collect::<Vec<_>>(),
            "{script}"
        );
    }
}

/// The refusal of the body of the `else` comes before the one of the `else`,
/// and the `else` that no `if` takes is refused when the load is over.
///
/// Measured on the binary of v1.1.37.02: the refusal of the statement that
/// comes after the `else` is the refusal of the load, in the order of the
/// lines -- the call of a name that is no function, the number of the
/// arguments of a call, and the line that holds no action. The "ELSE with no
/// matching IF" comes after the calls of the script are checked: a call of a
/// later line that is no function is named instead of it, and a function that
/// the script defines further down is known. It comes before the label that a
/// command names, and the first `else` of the script is the one that is named.
#[test]
fn the_else_without_an_if_is_refused_after_the_calls_of_the_script() {
    // The refusal of the body of the `else`.
    for (script, refusal, place) in [
        (
            "else foo(1)",
            "Call to nonexistent function.\n     Specifically: foo(1)",
            (1, 6),
        ),
        (
            "else, foo(1)",
            "Call to nonexistent function.\n     Specifically: foo(1)",
            (1, 7),
        ),
        (
            "else StrLen()",
            "Too few parameters passed to function.\n     Specifically: StrLen()",
            (1, 6),
        ),
        (
            "else something\nbar(2)",
            "This line does not contain a recognized action.\n     Specifically: something",
            (1, 6),
        ),
        (
            "else\nsomething",
            "This line does not contain a recognized action.\n     Specifically: something",
            (2, 1),
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
        assert_eq!(
            the_place_of_the_refusal_of_the_load(script),
            place,
            "{script}"
        );
    }
    // The `else` that no `if` takes.
    for script in [
        "else",
        "else,",
        "else ; comment",
        "else FileAppend, hello, *",
        "else, FileAppend, hello, *",
        "else, x := 1",
        "else FileAppend",
        "else (something)",
        "if 1\nelse x := 1",
        "if 1\nelse,",
        "if (1) FileAppend, tail, *\nelse FileAppend, other, *",
        "else myfunc(1)\nmyfunc(x) {\nreturn x\n}",
        "myfunc(x) {\nreturn x\n}\nelse myfunc(1)",
        "else\nGosub, nope",
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "ELSE with no matching IF",
            "{script}"
        );
    }
    // The first `else` of the script is the one that is named.
    assert_eq!(the_place_of_the_refusal_of_the_load("else\nelse"), (1, 1));
    // The calls of the script are checked before it.
    for (script, refusal, place) in [
        (
            "else foo(1)\nbar(2)",
            "Call to nonexistent function.\n     Specifically: foo(1)",
            (1, 6),
        ),
        (
            "else FileAppend, hello, *\nbar(2)",
            "Call to nonexistent function.\n     Specifically: bar(2)",
            (2, 1),
        ),
        (
            "else\nbar(2)",
            "Call to nonexistent function.\n     Specifically: bar(2)",
            (2, 1),
        ),
        (
            "else\nx := 1\nbar(2)",
            "Call to nonexistent function.\n     Specifically: bar(2)",
            (3, 1),
        ),
        (
            "else myfunc(1)\nmyfunc(x) {\nreturn x\n}\nbar(2)",
            "Call to nonexistent function.\n     Specifically: bar(2)",
            (5, 1),
        ),
        (
            "else\nelse\nbar(2)",
            "Call to nonexistent function.\n     Specifically: bar(2)",
            (3, 1),
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
        assert_eq!(
            the_place_of_the_refusal_of_the_load(script),
            place,
            "{script}"
        );
    }
}

/// The name that the script builds inside a function of the v1 is written in
/// the variable of the function when the function holds one of that name, and
/// in the variable of the script when it does not.
///
/// Measured on the binary of v1.1.37.02: the v1 decides with the table of the
/// variables of the function, and the table is made when the script loads. A
/// name that the function holds -- a parameter, a name it declares `local` or
/// `static`, a name it names anywhere in its body, even in a line that never
/// runs, or any name when the body is in the force-local mode -- is written in
/// the scope of the function. A name that it does not hold is written in the
/// scope of the script, and the name that is not there yet is made there. A
/// name that the function declares `global`, and any name when the body
/// assumes the scope of the script, is written in the scope of the script; a
/// parameter and a static still win over the bare `global`.
///
/// A name that the body names is a name that it reads or writes: the text of a
/// parameter of a command that is the name of a variable counts (`StringLen,
/// n, x5`), the call of a function of that name does not (`x5()`), and the
/// text of an expression does not (`"%x5%"`). The read of a name that the
/// script builds follows the scope of the function and never falls back to
/// the script.
#[test]
fn the_name_that_the_script_builds_is_written_where_the_function_names_it() {
    for (script, output) in [
        // The function does not name `x5`: the name is written in the scope of
        // the script, and it is made there when it is not there yet.
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\n}\nf()\nFileAppend, [x=%x%][x5=%x5%], *",
            vec!["[x=][x5=7]"],
        ),
        (
            "f() {\na := 5\nx%a% = 7\n}\nf()\nFileAppend, [x=%x%][x5=%x5%], *",
            vec!["[x=][x5=7]"],
        ),
        // A line that never runs still names the variable of the function.
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\nif (0) {\nr := x5\n}\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        (
            "x5 := 1\nf() {\nr := x5\na := 5\nx%a% = 7\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        // The call of a function of that name does not name a variable, and
        // the text of an expression does not either.
        (
            "x5 := 1\nx5() {\nreturn 1\n}\nf() {\na := 5\nx%a% = 7\nx5()\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[7]"],
        ),
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\ns := \"%x5%\"\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[7]"],
        ),
        // The text of a legacy assignment and the text of the parameter of a
        // command that is the name of a variable do name it.
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\ns = %x5%\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\nStringLen, n, x5\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\nStringReplace, out, x5, a\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        (
            "x5 := 1\nf() {\na := 5\nx%a% = 7\nIfInString, x5, b\nn := 1\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        // The force-local mode holds every name.
        (
            "x5 := 1\nf() {\nlocal\na := 5\nx%a% = 7\n}\nf()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        // The method holds the name that its body names, and the script holds
        // the name that it does not.
        (
            "x5 := 1\nclass C {\nm() {\na := 5\nx%a% = 7\nr := x5\n}\n}\nc := new C\nc.m()\nFileAppend, [%x5%], *",
            vec!["[1]"],
        ),
        (
            "x5 := 1\nclass C {\nm() {\na := 5\nx%a% = 7\n}\n}\nc := new C\nc.m()\nFileAppend, [%x5%], *",
            vec!["[7]"],
        ),
        // The local of the function: the global `x5` stays empty.
        (
            "f() {\na := 5\nx%a% = 7\nFileAppend, [in=%x5%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[out=]"],
        ),
        // The `a` of the function is a local of it: the name that the script
        // builds is `x` and it is a local too.
        (
            "a := 5\nf() {\nx%a% = 7\nFileAppend, [in=%x%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[out=]"],
        ),
        // The `global a` makes the read of `a` global and not the write.
        (
            "a := 5\nf() {\nglobal a\nx%a% = 7\nFileAppend, [in=%x5%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[out=]"],
        ),
        // The function that declares the name global writes the global.
        (
            "f() {\nglobal x5\na := 5\nx%a% = 7\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[out=7]"],
        ),
        (
            "a := 5\nf() {\nglobal\nx%a% = 7\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[out=7]"],
        ),
        // The local that the function declares, the parameter it takes and the
        // static it declares are the variables of the function.
        (
            "f() {\nlocal x5\na := 5\nx%a% = 7\nFileAppend, [in=%x5%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[out=]"],
        ),
        (
            "f(x5) {\na := 5\nx%a% = 7\nFileAppend, [in=%x5%], *\n}\nf(1)\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[out=]"],
        ),
        (
            "f() {\nstatic x5\na := 5\nx%a% = 7\nFileAppend, [in=%x5%], *\n}\nf()\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=7]", "[in=7]", "[out=]"],
        ),
        // A `global` declaration outside of any function is not one of the
        // function.
        (
            "global x5\na := 5\nf() {\nx%a% = 7\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[out=]"],
        ),
        // The compound operators read the variable of the function.
        (
            "f() {\na := 5\nx%a% += 1\nFileAppend, [in=%x5%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=1]", "[out=]"],
        ),
        (
            "f() {\na := 5\nx%a% .= \"z\"\nFileAppend, [in=%x5%], *\n}\nf()\nFileAppend, [out=%x5%], *",
            vec!["[in=z]", "[out=]"],
        ),
        // The top level is the scope of the script.
        (
            "a := 5\nx%a% = 7\nFileAppend, [out=%x5%], *",
            vec!["[out=7]"],
        ),
        // The read of a name that the script builds follows the same scope.
        (
            "a := 5\nx5 := 9\nf() {\nb := x%a%\nFileAppend, [%b%], *\n}\nf()",
            vec!["[]"],
        ),
        (
            "a := 5\nx5 := 9\nf() {\nglobal\nb := x%a%\nFileAppend, [%b%], *\n}\nf()",
            vec!["[9]"],
        ),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(
            report.output,
            output.iter().map(|text| text.to_string()).collect::<Vec<_>>(),
            "{script}"
        );
    }
}

/// The item of a list of the v1 that is not there keeps its place, and it
/// stops the line that holds it.
///
/// Measured on the binary of v1.1.37.02: the v1 reads a list that holds the
/// item that is not there -- the `(1,,2)`, the `(,1)`, the `(1,)` and the
/// `()` load -- and the value of the list is blank. The items that come
/// before the item that is not there run, and nothing that comes after it in
/// the line runs: the `(1, F(),, G())` runs `F()` and not `G()`, and when the
/// item that is not there is the first one of the list, the item that follows
/// it runs and the line stops there. The call that holds it is not made -- the
/// `f((1,,2))` does not run `f` -- and the command of the v1 runs with a blank
/// parameter and goes on with the parameters that come after it. The line that
/// follows is a new one. The list that holds nothing poisons the value that
/// holds it: the line goes on, and the value of what holds the list is blank.
#[test]
fn the_item_of_a_list_of_the_v1_that_is_not_there_stops_the_line() {
    let head = "g := \"\"\nF1() {\nglobal g\ng .= \"1\"\nreturn 1\n}\nF2() {\nglobal g\ng .= \"2\"\nreturn 2\n}\nF3() {\nglobal g\ng .= \"3\"\nreturn 3\n}\n";
    for (expression, output) in [
        // The value of the list, and the items that run.
        ("(1, 2)", "[1] g="),
        ("(1,, 2)", "[] g="),
        ("(1,)", "[] g="),
        ("(, 1)", "[] g="),
        ("(,)", "[] g="),
        ("()", "[] g="),
        ("(F1(),, F2())", "[] g=1"),
        ("(, F1(), F2())", "[] g=1"),
        ("(,, F1())", "[] g="),
        ("(F1(), F2(),, F3())", "[] g=12"),
        ("(, F1(),, F2())", "[] g=1"),
        ("(F1(), , F2(), F3())", "[] g=1"),
        ("(F1(), F2(), F3())", "[1] g=123"),
        ("((), F1())", "[] g=1"),
        // The line stops at the item that is not there.
        ("(1,, 2) + F1()", "[] g="),
        ("F1() + (1,, 2)", "[] g=1"),
        ("(F1(),, F2()) + F3()", "[] g=1"),
        ("(1,, 2) ? F1() : F2()", "[] g="),
        ("1 ? F1() : (1,, 2)", "[1] g=1"),
        ("F1() . (1,, 2) . F2()", "[] g=1"),
        ("((1,, 2)) + F1()", "[] g="),
        ("StrLen((1,, 2)) + F1()", "[] g="),
        ("(1,) + F1()", "[] g="),
        ("(,) + F1()", "[] g="),
        // The list that holds nothing poisons the value that holds it.
        ("() . \"a\"", "[] g="),
        ("() = \"\"", "[] g="),
        ("StrLen(())", "[] g="),
        ("1 ? () : 2", "[] g="),
        ("() . ()", "[] g="),
        ("F1() + ()", "[] g=1"),
        ("((), F1()) + F2()", "[] g=1"),
    ] {
        let script = format!("{head}x := {expression}\nFileAppend, [%x%] g=%g%, *");
        let report = run(&script);
        assert!(report.ok, "{expression}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{expression}");
    }
    // The call that holds the operand that is not there is not made.
    let call = format!("{head}f(a) {{\nglobal g\ng .= \"F\"\nreturn \"z\"\n}}\n");
    for expression in ["f((1,, 2))", "f(())", "f(() . \"a\")"] {
        let script = format!("{call}x := {expression}\nFileAppend, [%x%] g=%g%, *");
        let report = run(&script);
        assert!(report.ok, "{expression}: {:?}", report.error);
        assert_eq!(report.output, vec!["[] g=".to_string()], "{expression}");
    }
    // The command of the v1 runs, the parameter that holds the operand that
    // is not there is blank, and the parameters that come after it are read.
    for (line, output) in [
        (
            "StringReplace, out, % (1,, 2) + F1(), % F2(), x",
            "[] g=2",
        ),
        ("StringReplace, out, % () . \"a\", % F2(), x", "[] g=2"),
        ("StringLen, out, % (1,, 2) + F1()", "[0] g="),
    ] {
        let script = format!("{head}{line}\nFileAppend, [%out%] g=%g%, *");
        let report = run(&script);
        assert!(report.ok, "{line}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{line}");
    }
    // The value that the list leaves in a variable is the blank one, and the
    // line that follows is a new one.
    for (script, output) in [
        ("x := (1,, 2)\nFileAppend, [%x%], *", "[]"),
        ("x := (1,, 2)\ny := x + 0\nFileAppend, [%x%][%y%], *", "[][]"),
        ("x := (1,, 2)\ny := x . \"b\"\nFileAppend, [%y%], *", "[b]"),
        ("x := 5\nx := (1,, 2)\nFileAppend, [%x%], *", "[]"),
        (
            "x := (1,, 2)\ny := 1 + 2\nFileAppend, [%x%][%y%], *",
            "[][3]",
        ),
        (
            "if ((1,, 2))\nFileAppend, yes, *\nelse\nFileAppend, no, *",
            "no",
        ),
        (
            "while ((1,, 2))\ng .= \"L\"\nFileAppend, done g=%g%, *",
            "done g=",
        ),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{script}");
    }
    // The list may be written in more than one line, and the line that begins
    // with a comma is a part of it.
    for (script, output) in [
        ("x := (1\n, 2)\nFileAppend, [%x%], *", "[1]"),
        ("x := (1,\n, 2)\nFileAppend, [%x%], *", "[]"),
        ("x := (1\n,,2)\nFileAppend, [%x%], *", "[]"),
        ("x := (\n,2)\nFileAppend, [%x%], *", "[]"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![output.to_string()], "{script}");
    }
    // The continuation line that begins with a comma inside the list of the
    // arguments of a call is a part of the list: the argument that is not
    // there keeps its place, and the text that the refusal names is the
    // statement. The line that does not begin with a continuation line is a
    // line of its own.
    for (script, refusal) in [
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1, , 2)",
            "Blank parameter\n     Specifically: f(1, , 2)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1,\n, 2)",
            "Blank parameter\n     Specifically: f(1,, 2)",
        ),
        (
            "f(a, b, c) {\nreturn a + b + c\n}\nx := f(1,\n, 2)",
            "Blank parameter\n     Specifically: f(1,, 2)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nf(1,\n, 2)",
            "Blank parameter\n     Specifically: f(1,, 2)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1,\n,2)",
            "Blank parameter\n     Specifically: f(1,,2)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1,\n,\n, 2)",
            "Blank parameter\n     Specifically: f(1,,, 2)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1,\n, 2, 3)",
            "Blank parameter\n     Specifically: f(1,, 2, 3)",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1, 2,\n)",
            "This line does not contain a recognized action.\n     Specifically: )",
        ),
        (
            "f(a, b) {\nreturn a + b\n}\nx := f(1,\n2)",
            "This line does not contain a recognized action.\n     Specifically: 2)",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
    }
    let report = run("f(a, b) {\nreturn a + b\n}\nx := f(1\n, 2)\nFileAppend, [%x%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[3]".to_string()]);
}

/// The refusal of a call of the v1 names the statement, and a line that
/// begins with a comma holds no action.
///
/// Measured on the binary of v1.1.37.02: the text that the refusal of a call
/// names is the statement -- the lines that continue it are a part of it, and
/// the comment of the line is not -- and a line that begins with a comma is a
/// line that holds no action. The refusals come in the order of the lines:
/// the line that holds no action is refused before the line that follows it,
/// and the string that is not closed is refused before the call of the line
/// that comes before it.
#[test]
fn the_refusal_of_a_call_of_the_v1_names_the_statement() {
    for (script, refusal) in [
        (
            ", something",
            "This line does not contain a recognized action.\n     Specifically: , something",
        ),
        (
            ", something ; comment",
            "This line does not contain a recognized action.\n     Specifically: , something",
        ),
        (
            ",",
            "This line does not contain a recognized action.\n     Specifically: ,",
        ),
        (
            "+ something",
            "This line does not contain a recognized action.\n     Specifically: + something",
        ),
        (
            "foo(1) ; comment",
            "Call to nonexistent function.\n     Specifically: foo(1)",
        ),
        (
            "foo(1)\n, something",
            "Call to nonexistent function.\n     Specifically: foo(1), something",
        ),
        (
            "foo(1)\n, something ; comment",
            "Call to nonexistent function.\n     Specifically: foo(1), something",
        ),
        (
            "foo(1)\n+",
            "Call to nonexistent function.\n     Specifically: foo(1) +",
        ),
        (
            "foo(1)\n+ 2",
            "Call to nonexistent function.\n     Specifically: foo(1) + 2",
        ),
        (
            "foo(1)\n, something\n, more",
            "Call to nonexistent function.\n     Specifically: foo(1), something, more",
        ),
        (
            "foo(1)\n, something\n+ more",
            "Call to nonexistent function.\n     Specifically: foo(1), something + more",
        ),
        (
            "foo(1)\n+ more\n, something",
            "Call to nonexistent function.\n     Specifically: foo(1) + more, something",
        ),
        (
            "f(a, b) {\nreturn a\n}\nf(1, 2, 3)\n, x",
            "Too many parameters passed to function.\n     Specifically: f(1, 2, 3), x",
        ),
        (
            "f(a, b) {\nreturn a\n}\nf(1, 2, 3)\n+ x",
            "Too many parameters passed to function.\n     Specifically: f(1, 2, 3) + x",
        ),
        (
            "x := abc(c) + 1 ; comment",
            "Call to nonexistent function.\n     Specifically: abc(c) + 1",
        ),
        (
            "if (1) foo(1) ; comment",
            "Call to nonexistent function.\n     Specifically: foo(1)",
        ),
        (
            "zzz(1) {",
            "Call to nonexistent function.\n     Specifically: zzz(1)",
        ),
    ] {
        assert_eq!(the_refusal_of_the_load(script), refusal, "{script}");
    }
    // The order of the refusals is the order of the lines.
    assert_eq!(
        the_refusal_of_the_load(", something\nx := \"abc"),
        "This line does not contain a recognized action.\n     Specifically: , something"
    );
    assert_eq!(
        the_refusal_of_the_load("Sleep, a`b\nx := \"abc"),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_of_the_load("+\nfoo(1)"),
        "This line does not contain a recognized action.\n     Specifically: +"
    );
    // The string that is not closed is refused before the call of the line
    // that comes before it.
    assert_eq!(
        the_refusal_of_the_load("foo(1)\nx := \"abc"),
        "Missing close-quote\n     Specifically: \"abc"
    );
    for script in [
        ", something\nx := \"abc",
        "Sleep, a`b\nx := \"abc",
        "+\nfoo(1)",
    ] {
        assert_eq!(the_place_of_the_refusal_of_the_load(script).0, 1, "{script}");
    }
    assert_eq!(
        the_place_of_the_refusal_of_the_load("foo(1)\nx := \"abc").0,
        2
    );
}