//! The name of a variable in a parameter that wants a number, and the other
//! refusals of the load that the v1 makes before the tree made them.
//!
//! Every case here was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as `/ErrorStdOut --headless`):
//! the text of the refusal, the line it names, what is loaded and what is not,
//! and the values that the script wrote to `*`. When the binary and the tree
//! disagree, the binary is the authority.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the cases of the names do not need the
/// machine, and the methods that a capability does not have answer that they
/// do not have it.
#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Network for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Dialogs for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Hotkeys for Fake {}
impl Native for Fake {}
impl Com for Fake {}
impl Files for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        Ok(format!("typed {text}"))
    }

    fn press_key(&mut self, name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(format!("pressed {name}"))
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, button: &str, _count: u32) -> Result<String, String> {
        Ok(format!("{button} is down"))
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

impl Processes for Fake {
    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, format!("ran {command}"), String::new()))
    }
}

/// Run a script of the v1 and answer with the report.
fn run(script: &str) -> Report {
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .run(&statements)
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

/// The name of a variable of the v1 may not be longer than 253 characters.
///
/// Measured on the binary of v1.1.37.02: the v1 keeps the name in a buffer of
/// `MAX_VAR_NAME_LENGTH` characters, which is `UCHAR_MAX - 2` -- 253 --, so
/// the name of 253 characters loads and the name of 254 is refused with
/// "Variable name too long." and the name. The refusal is the same in a
/// parameter that wants a number, in an expression, in the argument of a
/// call, in an index, in a `local`, in a `global`, in a `static`, in the
/// name that the percent signs hold and in the variable that a command writes
/// into. The name that the percent signs hold is named with its percent
/// signs, and the whole parameter is named when the text around it is not a
/// part of the name.
#[test]
fn the_name_of_254_characters_is_refused() {
    let long = name_of(254);
    let short = name_of(253);
    assert!(ahk::parse_with(&format!("Sleep, {short}"), dialect::v1()).is_ok());
    assert!(ahk::parse_with(&format!("FileAppend, %{short}%, *"), dialect::v1()).is_ok());

    for script in [
        format!("Sleep, {long}"),
        format!("x := {long}"),
        format!("f({long})"),
        format!("x[{long}] := 1"),
        format!("f() {{\nlocal {long}\n}}"),
        format!("f() {{\nglobal {long}\n}}"),
        format!("f() {{\nstatic {long}\n}}"),
        format!("StringLen, {long}, text"),
        format!("StringLen, out, {long}"),
    ] {
        assert_eq!(
            the_refusal(&script),
            format!("Variable name too long.\n     Specifically: {long}"),
            "{script}"
        );
    }

    // The name that the percent signs hold: the refusal names the whole
    // parameter, the percent signs and the text around the name included.
    assert_eq!(
        the_refusal(&format!("FileAppend, %{long}%, *")),
        format!("Variable name too long.\n     Specifically: %{long}%")
    );
    assert_eq!(
        the_refusal(&format!("FileAppend, a%{long}%b, *")),
        format!("Variable name too long.\n     Specifically: a%{long}%b")
    );
    assert_eq!(
        the_refusal(&format!("Sleep, 1 + %{long}%")),
        format!("Variable name too long.\n     Specifically: %{long}%")
    );
}

/// The v1 checks the length of the name before it checks the letters of it.
///
/// Measured on the binary of v1.1.37.02: the `Sleep, <253 letters><backspace>`
/// -- the name that the escape makes, and that is 254 characters long and
/// carries a character that is not a letter of a name -- is refused with
/// "Variable name too long." and not with the illegal character of the name.
/// The name of 253 characters that carries the same character is refused with
/// the illegal character.
#[test]
fn the_length_of_the_name_comes_before_the_letters_of_it() {
    // 253 letters and the backspace that the escape makes: 254 characters.
    assert_eq!(
        the_refusal(&format!("Sleep, {}`b", name_of(253))),
        format!(
            "Variable name too long.\n     Specifically: {}\u{8}",
            name_of(253)
        )
    );
    // 252 letters and the backspace: 253 characters.
    assert_eq!(
        the_refusal(&format!("Sleep, {}`b", name_of(252))),
        format!(
            "The following variable name contains an illegal character:\n\"{}\u{8}\"",
            name_of(252)
        )
    );
}

/// The line that begins with a name that is too long holds no action.
///
/// Measured on the binary of v1.1.37.02: the name of 254 characters is not the
/// name of a variable, so the line that begins with it is not an assignment
/// and not a command -- the `<254> := 5`, the `<254> = 5`, the `<254> += 1`,
/// the `<254>, 1` and the `<254>` alone are refused with "This line does not
/// contain a recognized action." and the whole line. The call is the one that
/// is not: the `<254>(1)` is a call to a function that is not there, and the
/// `<254>:` is a label that loads.
#[test]
fn the_line_that_begins_with_a_name_that_is_too_long_holds_no_action() {
    let long = name_of(254);
    for script in [
        format!("{long} := 5"),
        format!("{long} = 5"),
        format!("{long} += 1"),
        format!("{long}, 1"),
        long.clone(),
    ] {
        assert_eq!(
            the_refusal(&script),
            format!("This line does not contain a recognized action.\n     Specifically: {script}"),
            "{script}"
        );
    }
    assert_eq!(
        the_refusal(&format!("{long}(1)")),
        format!("Call to nonexistent function.\n     Specifically: {long}(1)")
    );
    assert!(ahk::parse_with(&format!("{long}:"), dialect::v1()).is_ok());
}

/// The backtick that the escape carries is an illegal character in an
/// expression, and the complaint names the symbol that begins at it.
///
/// Measured on the binary of v1.1.37.02: the `Sleep, a``b` is refused with
/// "The leftmost character above is illegal in an expression." and the symbol
/// "`b", and the `Sleep, a``b\c` with the symbol "`b\c". The backtick that
/// the escape makes a backspace of is not one: the `Sleep, a`b` is refused
/// with the name "a<backspace>".
#[test]
fn the_backtick_that_the_escape_carries_is_an_illegal_character() {
    assert_eq!(
        the_refusal("Sleep, a``b"),
        "The leftmost character above is illegal in an expression.\n     Specifically: `b"
    );
    assert_eq!(
        the_refusal("Sleep, a``b\\c"),
        "The leftmost character above is illegal in an expression.\n     Specifically: `b\\c"
    );
    assert_eq!(
        the_refusal("Sleep, a`b"),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
}

/// The percent sign of a parameter that the percent sign and the space force
/// to be an expression opens a name, and the name has to close.
///
/// Measured on the binary of v1.1.37.02: the v1 leaves the percent sign and
/// the space out and reads what comes after them as an expression, and the
/// percent signs of it are still the ones of a parameter. The `FileAppend, %
/// a%b, *` is refused with "This parameter contains a variable name missing
/// its ending percent sign." and the operand `a%b`, the `FileAppend, % %%, *`
/// with "Empty variable reference (%%)." and the operand `%%`, and the
/// `` FileAppend, % a`b%c, * `` with the operand whose escape was read --
/// `a<backspace>%c`.
#[test]
fn the_percent_sign_of_a_forced_expression_opens_a_name() {
    assert_eq!(
        the_refusal("FileAppend, % a%b, *"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert_eq!(
        the_refusal("FileAppend, % %%, *"),
        "Empty variable reference (%%).\n     Specifically: %%"
    );
    assert_eq!(
        the_refusal("FileAppend, % a`b%c, *"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\u{8}%c"
    );
    // The name that closes is the name of a variable, and the script loads.
    assert!(ahk::parse_with("FileAppend, % %a%, *", dialect::v1()).is_ok());
}

/// The percent sign of a parameter that wants a number opens a name too.
///
/// Measured on the binary of v1.1.37.02: the `Sleep, a%b` is refused with
/// "This parameter contains a variable name missing its ending percent sign."
/// and the operand `a%b`.
#[test]
fn the_percent_sign_of_a_parameter_that_wants_a_number_opens_a_name() {
    assert_eq!(
        the_refusal("Sleep, a%b"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert_eq!(
        the_refusal("Sleep, a%b.c"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b.c"
    );
}

/// The parameter that a command writes into may not be an expression.
///
/// Measured on the binary of v1.1.37.02: the variable that a command writes
/// into, and the variable that the `Sort` and the `If` commands read, may not
/// begin with the percent sign and the space: the `` StringLen, % a`b, out ``
/// is refused with "Unexpected %" and the text of the parameter with its
/// escape read, and so are the `Sort, % a, b` and the `IfEqual, % a, 1`. The
/// `Loop, % a` is a parameter that wants a number, and it loads.
#[test]
fn the_output_parameter_may_not_begin_with_the_percent_sign_and_the_space() {
    assert_eq!(
        the_refusal("StringLen, % a`b, out"),
        "Unexpected %\n     Specifically: % a\u{8}"
    );
    assert_eq!(
        the_refusal("Sort, % a, b"),
        "Unexpected %\n     Specifically: % a"
    );
    assert_eq!(
        the_refusal("IfEqual, % a, 1"),
        "Unexpected %\n     Specifically: % a"
    );
    assert!(ahk::parse_with("Loop, % a", dialect::v1()).is_ok());
    // The output variable that begins with a percent sign that opens a name
    // is not an expression: the name has to close.
    assert_eq!(
        the_refusal("StringLen, %a, out"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %a"
    );
    assert!(ahk::parse_with("StringLen, %a%, out", dialect::v1()).is_ok());
}

/// The operand that holds a point and a percent sign after it is refused.
///
/// Measured on the binary of v1.1.37.02: the v1 looks at the operands of a
/// parameter that it reads as an expression one after the other, and an
/// operand whose first point is followed by a percent sign is refused with
/// `Ambiguous or invalid use of "."` and the text from that point to the end
/// of the operand -- the `Sleep, a.b%c` names `.b%c`, the `Sleep, a.b%c + 1`
/// names `.b%c` as well, the `Sleep, a.b%c%` names `.b%c%`, the
/// `Sleep, 1.5%c` names `.5%c`, the `Sleep, (a.b%c)` names `.b%c` and the
/// `Sleep, a."b"%c` names `."b"%c`. The operand that holds no percent sign
/// after the point is not refused, and the operand that is a text between the
/// double quotes is a literal.
#[test]
fn the_operand_that_holds_a_point_and_a_percent_sign_is_refused() {
    for (script, named) in [
        ("Sleep, a.b%c", ".b%c"),
        ("Sleep, a.b%c + 1", ".b%c"),
        ("Sleep, a.b%c%", ".b%c%"),
        ("Sleep, 1.5%c", ".5%c"),
        ("Sleep, (a.b%c)", ".b%c"),
        ("Sleep, a.\"b\"%c", ".\"b\"%c"),
        ("FileAppend, % a.b%c, *", ".b%c"),
    ] {
        assert_eq!(
            the_refusal(script),
            format!("Ambiguous or invalid use of \".\"\n     Specifically: {named}"),
            "{script}"
        );
    }
    assert!(ahk::parse_with("Sleep, a.b", dialect::v1()).is_ok());
    assert!(ahk::parse_with("Sleep, \"a.b%c\"", dialect::v1()).is_ok());
}

/// The operands are looked at one after the other, and each one in one order.
///
/// Measured on the binary of v1.1.37.02: the illegal character of an operand
/// comes before the point of it, and the point before the percent sign of it;
/// the first operand that is refused is the one that is reported. The
/// `Sleep, a``b.c%d` is refused with the character that the escape carries,
/// the `Sleep, a.b%c d`e` with the point of the first operand and not with
/// the character of the second one, and the `Sleep, a%b c.d%e` with the
/// percent sign of the first operand and not with the point of the second.
#[test]
fn the_operands_are_looked_at_in_the_order_of_the_v1() {
    assert_eq!(
        the_refusal("Sleep, a``b.c%d"),
        "The leftmost character above is illegal in an expression.\n     Specifically: `b.c%d"
    );
    assert_eq!(
        the_refusal("Sleep, a.b%c d`e"),
        "Ambiguous or invalid use of \".\"\n     Specifically: .b%c"
    );
    assert_eq!(
        the_refusal("Sleep, a%b c.d%e"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
}

/// The value of a legacy assignment that begins with the percent sign and a
/// space is an expression of the v1 and not a text.
///
/// Measured on the binary of v1.1.37.02: the `x = % 1+1` leaves `x` at 2, the
/// `x = % "ab"` leaves it at `ab`, the `x = % f()` runs `f()` and leaves `x`
/// at 7, the `x = % y` reads the variable and the `x = %<tab>1+1` is 2 as
/// well. The percent signs of the operand are still the ones of a parameter:
/// the `x = % %` and the `x = % a%b` are refused with the complaint of the
/// percent sign and the operand, and the `x = % %%` with "Empty variable
/// reference (%%).". The value that does not begin with the percent sign and
/// the space is a text: the `x = %y` is refused, and the `x = %y%` reads the
/// variable.
#[test]
fn the_legacy_assignment_that_begins_with_the_percent_sign_and_the_space_is_an_expression() {
    for (script, answer) in [
        ("x = % 1+1\nFileAppend, %x%, *\n", "2"),
        ("x = % \"ab\"\nFileAppend, %x%, *\n", "ab"),
        ("f() {\nreturn 7\n}\nx = % f()\nFileAppend, %x%, *\n", "7"),
        ("y := 5\nx = % y\nFileAppend, %x%, *\n", "5"),
        ("x = %\t1+1\nFileAppend, %x%, *\n", "2"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output.concat(), answer, "{script}");
    }

    assert_eq!(
        the_refusal("x = % %"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %"
    );
    assert_eq!(
        the_refusal("x = % a%b"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert_eq!(
        the_refusal("x = % %%"),
        "Empty variable reference (%%).\n     Specifically: %%"
    );
    // The value that does not begin with the percent sign and the space is a
    // text, and the percent sign of it is the one of a parameter.
    assert_eq!(
        the_refusal("x = %y"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %y"
    );
    let report = run("y := 5\nx = %y%\nFileAppend, %x%, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "5");
}
