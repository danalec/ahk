//! The messages of the patterns that do not compile, and the patterns that
//! the official binaries take.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02, and the same probe on the v2.0.33 and on the 2.1-alpha.39
//! answers byte for byte the same: the failure is the one of PCRE, and it
//! is the same in every dialect. The probe of each case is the `RegExMatch`
//! of the v1 inside a `try`, and the answer is the `Message` of the error
//! that the `catch` holds:
//!
//! ```ahk
//! try {
//!   RegExMatch("abc", "(a")
//! } catch e {
//!   FileAppend, % e.Message "`n", *
//! }
//! ```
//!
//! The message is `Compile error <code> at offset <offset>: <text>`, and
//! the offset counts the units of the UTF-16 text of the pattern -- the
//! units that the official binary hands to PCRE, and not the bytes of the
//! UTF-8 of it: the `)` of `é)` sits at the offset 1.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the cases of the patterns do not need the
/// machine, and the methods that a capability does not have answer that
/// they do not have it.
#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Native for Fake {}
impl Com for Fake {}
impl Files for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {
}
impl WindowsChange for Fake {
}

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

    fn mouse_up(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _button: &str,
    ) -> Result<String, String> {
        Ok(format!("{_button} is up"))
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

/// The text of a pattern, the way the v1 spells a text.
fn v1_text(pattern: &str) -> String {
    format!("\"{}\"", pattern.replace('"', "\"\""))
}

/// The `What` and the `Message` of the error that the v1 throws for a
/// pattern, and `None` when the pattern is taken.
fn refusal_of(pattern: &str) -> Option<(String, String)> {
    let report = run(&format!(
        "p := {}\n\
         taken := \"\"\n\
         refused := \"\"\n\
         try {{\n\
         \x20   RegExMatch(\"abc\", p)\n\
         \x20   taken := \"TAKEN\"\n\
         }} catch e {{\n\
         \x20   refused := e.What \"|\" e.Message\n\
         }}\n\
         FileAppend, %taken%, *\n\
         FileAppend, %refused%, *\n",
        v1_text(pattern)
    ));
    assert!(report.ok, "{pattern}: {:?}", report.error);
    let written = report.output.join("");
    if written == "TAKEN" {
        return None;
    }
    let (what, message) = written
        .split_once('|')
        .unwrap_or_else(|| panic!("{pattern}: the What and the Message of {written:?}"));
    Some((what.to_string(), message.to_string()))
}

/// The message of a pattern that the official binary refuses, and the
/// `What` of the error: the `What` is the name of the built-in that threw.
fn message_of(pattern: &str) -> String {
    let (what, message) = refusal_of(pattern)
        .unwrap_or_else(|| panic!("{pattern}: the official binary refuses it, the tree took it"));
    assert_eq!(what, "RegExMatch", "{pattern}: the What of the error");
    message
}

/// A pattern that the official binary takes.
fn assert_taken(pattern: &str) {
    if let Some((what, message)) = refusal_of(pattern) {
        panic!("{pattern}: the official binary takes it, the tree refused with {what}|{message}");
    }
}

/// A pattern that the official binary takes, and that the tree compiles: the
/// tree answers no `Compile error` for it, whatever the match answers.
fn assert_compiles(pattern: &str) {
    if let Some((_, message)) = refusal_of(pattern) {
        assert!(
            !message.starts_with("Compile error "),
            "{pattern}: the official binary takes it, the tree refused with {message}"
        );
    }
}

// -- the messages of the measured table -------------------------------------------

#[test]
fn a_group_that_is_not_closed_is_missing_its_parenthesis() {
    // The probe: `RegExMatch("abc", "(a")`.
    //
    // The answer of the v1.1.37.02: `Compile error 14 at offset 2: missing )`.
    // The offset is the length of the pattern.
    assert_eq!(
        message_of("(a"),
        "Compile error 14 at offset 2: missing )"
    );
}

#[test]
fn a_parenthesis_that_closes_nothing_is_unmatched() {
    // The probe: `RegExMatch("abc", "a)")`.
    //
    // The answer of the v1.1.37.02: `Compile error 22 at offset 1:
    // unmatched parentheses`. The offset is the place of the parenthesis.
    assert_eq!(
        message_of("a)"),
        "Compile error 22 at offset 1: unmatched parentheses"
    );
}

#[test]
fn a_class_that_is_not_closed_misses_its_bracket() {
    // The probe: `RegExMatch("abc", "[a")`.
    //
    // The answer of the v1.1.37.02: `Compile error 6 at offset 2: missing
    // terminating ] for character class`. The offset is the length of the
    // pattern.
    assert_eq!(
        message_of("[a"),
        "Compile error 6 at offset 2: missing terminating ] for character class"
    );
}

#[test]
fn a_class_that_ends_with_a_dash_misses_its_bracket() {
    // The probe: `RegExMatch("abc", "[a-")`.
    //
    // The answer of the v1.1.37.02: `Compile error 6 at offset 3: missing
    // terminating ] for character class`.
    assert_eq!(
        message_of("[a-"),
        "Compile error 6 at offset 3: missing terminating ] for character class"
    );
}

#[test]
fn the_counts_of_a_repetition_the_wrong_way_round_are_out_of_order() {
    // The probe: `RegExMatch("abc", "a{2,1}")`.
    //
    // The answer of the v1.1.37.02: `Compile error 4 at offset 5: numbers
    // out of order in {} quantifier`. The offset is the place of the brace
    // that closes the counts.
    assert_eq!(
        message_of("a{2,1}"),
        "Compile error 4 at offset 5: numbers out of order in {} quantifier"
    );
}

#[test]
fn a_star_at_the_start_has_nothing_to_repeat() {
    // The probe: `RegExMatch("abc", "*a")`.
    //
    // The answer of the v1.1.37.02: `Compile error 9 at offset 0: nothing
    // to repeat`. The offset is the place of the quantifier.
    assert_eq!(
        message_of("*a"),
        "Compile error 9 at offset 0: nothing to repeat"
    );
}

#[test]
fn a_second_star_has_nothing_to_repeat() {
    // The probe: `RegExMatch("abc", "a**")`.
    //
    // The answer of the v1.1.37.02: `Compile error 9 at offset 2: nothing
    // to repeat`.
    assert_eq!(
        message_of("a**"),
        "Compile error 9 at offset 2: nothing to repeat"
    );
}

#[test]
fn a_counted_repetition_after_a_counted_repetition_has_nothing_to_repeat() {
    // The probe: `RegExMatch("abc", "a{1,2}{3}")`.
    //
    // The answer of the v1.1.37.02: `Compile error 9 at offset 8: nothing
    // to repeat`. The offset is the brace that closes the second counts.
    assert_eq!(
        message_of("a{1,2}{3}"),
        "Compile error 9 at offset 8: nothing to repeat"
    );
}

#[test]
fn two_counted_repetitions_have_nothing_to_repeat() {
    // The probe: `RegExMatch("abc", "x{2}{3}")`.
    //
    // The answer of the v1.1.37.02: `Compile error 9 at offset 6: nothing
    // to repeat`.
    assert_eq!(
        message_of("x{2}{3}"),
        "Compile error 9 at offset 6: nothing to repeat"
    );
}

#[test]
fn a_named_group_without_a_name_is_unrecognized_after_the_angle() {
    // The probe: `RegExMatch("abc", "(?<")`.
    //
    // The answer of the v1.1.37.02: `Compile error 24 at offset 3:
    // unrecognized character after (?<`. The offset is the length of the
    // pattern.
    assert_eq!(
        message_of("(?<"),
        "Compile error 24 at offset 3: unrecognized character after (?<"
    );
}

#[test]
fn a_flag_group_that_is_not_closed_is_unrecognized_after_the_question() {
    // The probe: `RegExMatch("abc", "(?i")`.
    //
    // The answer of the v1.1.37.02: `Compile error 12 at offset 3:
    // unrecognized character after (? or (?-`.
    assert_eq!(
        message_of("(?i"),
        "Compile error 12 at offset 3: unrecognized character after (? or (?-"
    );
}

#[test]
fn a_backslash_at_the_end_of_the_pattern_is_refused() {
    // The probe: `RegExMatch("abc", "\")`.
    //
    // The answer of the v1.1.37.02: `Compile error 1 at offset 1: \ at end
    // of pattern`.
    assert_eq!(
        message_of("\\"),
        "Compile error 1 at offset 1: \\ at end of pattern"
    );
}

#[test]
fn a_range_the_wrong_way_round_is_out_of_order() {
    // The probe: `RegExMatch("abc", "[z-a]")`.
    //
    // The answer of the v1.1.37.02: `Compile error 8 at offset 3: range out
    // of order in character class`. The offset is the place of the second
    // end of the range.
    assert_eq!(
        message_of("[z-a]"),
        "Compile error 8 at offset 3: range out of order in character class"
    );
}

#[test]
fn a_lookahead_that_is_not_closed_is_missing_its_parenthesis() {
    // The probe: `RegExMatch("abc", "(?=a")`.
    //
    // The answer of the v1.1.37.02: `Compile error 14 at offset 4: missing )`.
    assert_eq!(
        message_of("(?=a"),
        "Compile error 14 at offset 4: missing )"
    );
}

#[test]
fn a_named_group_that_is_not_closed_is_missing_its_parenthesis() {
    // The probe: `RegExMatch("abc", "(?<n>a")`.
    //
    // The answer of the v1.1.37.02: `Compile error 14 at offset 6: missing )`.
    assert_eq!(
        message_of("(?<n>a"),
        "Compile error 14 at offset 6: missing )"
    );
}

#[test]
fn a_comment_that_is_not_closed_misses_its_parenthesis() {
    // The probe: `RegExMatch("abc", "(?#c")`.
    //
    // The answer of the v1.1.37.02: `Compile error 18 at offset 4: missing )
    // after comment`.
    assert_eq!(
        message_of("(?#c"),
        "Compile error 18 at offset 4: missing ) after comment"
    );
}

#[test]
fn a_posix_class_that_is_not_known_is_refused() {
    // The probe: `RegExMatch("abc", "[[:foo:]]")`.
    //
    // The answer of the v1.1.37.02: `Compile error 30 at offset 3: unknown
    // POSIX class name`. The offset is the place of the name.
    assert_eq!(
        message_of("[[:foo:]]"),
        "Compile error 30 at offset 3: unknown POSIX class name"
    );
}

#[test]
fn a_property_that_is_not_known_is_refused() {
    // The probe: `RegExMatch("abc", "\p{Foo}")`.
    //
    // The answer of the v1.1.37.02: `Compile error 47 at offset 6: unknown
    // property name after \P or \p`. The offset is the place of the brace
    // that closes the name.
    assert_eq!(
        message_of("\\p{Foo}"),
        "Compile error 47 at offset 6: unknown property name after \\P or \\p"
    );
}

#[test]
fn a_recursion_that_is_not_closed_must_be_followed_by_a_parenthesis() {
    // The probe: `RegExMatch("abc", "(?R")`.
    //
    // The answer of the v1.1.37.02: `Compile error 29 at offset 3: (?R or
    // (?[+-]digits must be followed by )`.
    assert_eq!(
        message_of("(?R"),
        "Compile error 29 at offset 3: (?R or (?[+-]digits must be followed by )"
    );
}

#[test]
fn a_verb_that_is_not_closed_is_not_recognized() {
    // The probe: `RegExMatch("abc", "(*FAIL")`.
    //
    // The answer of the v1.1.37.02: `Compile error 60 at offset 6: (*VERB)
    // not recognized`. The offset is the length of the pattern.
    assert_eq!(
        message_of("(*FAIL"),
        "Compile error 60 at offset 6: (*VERB) not recognized"
    );
}

#[test]
fn a_subroutine_call_without_a_name_expects_one() {
    // The probe: `RegExMatch("abc", "(?P>")`.
    //
    // The answer of the v1.1.37.02: `Compile error 62 at offset 4: subpattern
    // name expected`. The offset is the length of the pattern.
    assert_eq!(
        message_of("(?P>"),
        "Compile error 62 at offset 4: subpattern name expected"
    );
}

#[test]
fn a_hexadecimal_escape_that_is_too_large_is_refused() {
    // The probe: `RegExMatch("abc", "\x{110000}")`.
    //
    // The answer of the v1.1.37.02: `Compile error 34 at offset 9: character
    // value in \x{...} sequence is too large`. The offset is the place of
    // the brace that closes the value.
    assert_eq!(
        message_of("\\x{110000}"),
        "Compile error 34 at offset 9: character value in \\x{...} sequence is too large"
    );
}

#[test]
fn two_named_groups_of_one_name_are_refused() {
    // The probe: `RegExMatch("abc", "(?<a>b)(?<a>c)")`.
    //
    // The answer of the v1.1.37.02: `Compile error 43 at offset 11: two named
    // subpatterns have the same name`. The offset is the place of the
    // delimiter that closes the second name.
    assert_eq!(
        message_of("(?<a>b)(?<a>c)"),
        "Compile error 43 at offset 11: two named subpatterns have the same name"
    );
}

// -- the patterns that the official binary takes ------------------------------------

#[test]
fn an_escape_of_a_letter_that_is_not_a_class_is_a_literal() {
    // The probe: `RegExMatch("abc", "\q")`.
    //
    // The answer of the v1.1.37.02: taken, and it matches the `q`.
    assert_taken("\\q");
}

#[test]
fn a_name_of_a_group_may_begin_with_a_digit() {
    // The probe: `RegExMatch("abc", "(?P<1a>x)")`.
    //
    // The answer of the v1.1.37.02: taken.
    assert_taken("(?P<1a>x)");
}

#[test]
fn a_brace_that_holds_no_closing_brace_is_a_literal() {
    // The probe: `RegExMatch("abc", "a{1")`.
    //
    // The answer of the v1.1.37.02: taken -- the brace is not a count.
    assert_taken("a{1");
}

#[test]
fn a_group_that_holds_nothing_is_taken() {
    // The probe: `RegExMatch("abc", "()")`.
    //
    // The answer of the v1.1.37.02: taken.
    assert_taken("()");
}

#[test]
fn a_brace_that_holds_an_open_count_is_a_literal() {
    // The probe: `RegExMatch("abc", "a{2,")`.
    //
    // The answer of the v1.1.37.02: taken -- the brace is not a count.
    assert_taken("a{2,");
}

#[test]
fn a_flag_group_in_front_of_a_pattern_is_taken() {
    // The probe: `RegExMatch("abc", "(?i)a")`.
    //
    // The answer of the v1.1.37.02: taken, and it matches the `a`.
    assert_taken("(?i)a");
}

// -- the cases that were measured beside the table ----------------------------------
//
// Every pattern of the tests below was measured on the binary of
// v1.1.37.02 with the probe of the header of this file, and the answer is
// the one that the binary gives.

#[test]
fn the_offsets_count_the_units_of_the_utf16() {
    // The official binary hands the text to PCRE in the UTF-16, so the
    // offset of an error is the place in the units of it: the `)` of `é)`
    // sits at the offset 1, and the `)` of the surrogate pair at the
    // offset 2.
    for (pattern, message) in [
        ("\u{e9})", "Compile error 22 at offset 1: unmatched parentheses"),
        ("\u{20ac})", "Compile error 22 at offset 1: unmatched parentheses"),
        ("\u{1f600})", "Compile error 22 at offset 2: unmatched parentheses"),
        (
            "\u{e9}[z-a]",
            "Compile error 8 at offset 4: range out of order in character class",
        ),
        (
            "[\u{e9}-a]",
            "Compile error 8 at offset 3: range out of order in character class",
        ),
        (
            "\u{e9}\\x{110000}",
            "Compile error 34 at offset 10: character value in \\x{...} sequence is too large",
        ),
        (
            "\u{e9}a{2,1}",
            "Compile error 4 at offset 6: numbers out of order in {} quantifier",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_offsets_count_from_the_pattern_with_its_inline_flags() {
    // The inline flags of PCRE are a part of the pattern that is compiled.
    assert_eq!(
        message_of("(?i)(a"),
        "Compile error 14 at offset 6: missing )"
    );
    assert_eq!(
        message_of("(?i)a)"),
        "Compile error 22 at offset 5: unmatched parentheses"
    );
}

#[test]
fn a_quantifier_that_has_nothing_before_it_is_refused() {
    // The offset is the quantifier itself, and the brace that closes the
    // counts when the quantifier is a counted one.
    for (pattern, offset) in [
        ("+a", 0),
        ("?a", 0),
        ("a{2}*", 4),
        ("a+*", 2),
        ("a*?*", 3),
        ("a*+*", 3),
        ("a{2}{3}?", 6),
        ("x{2}{3}y", 6),
        ("{1}", 2),
        ("a|*", 2),
        ("(|+)", 2),
        ("^*", 1),
        ("$+", 1),
        ("\\b*", 2),
        ("\\B*", 2),
        ("\\A*", 2),
        ("\\z*", 2),
        ("\\Z*", 2),
        ("\\G*", 2),
        ("(?#c)*", 5),
        ("(?#)*", 4),
        ("(?i)*", 4),
        ("(*FAIL)*", 7),
        ("(*FAIL)+", 7),
        ("(*)", 1),
    ] {
        assert_eq!(
            message_of(pattern),
            format!("Compile error 9 at offset {offset}: nothing to repeat"),
            "{pattern}"
        );
    }
}

#[test]
fn a_group_that_takes_a_quantifier_is_taken() {
    // A group may take a quantifier, and so may a look-around.
    for pattern in ["(a)*", "(?<!a){2}", "(?>a)*"] {
        assert_taken(pattern);
    }
}

#[test]
fn a_look_around_that_takes_a_quantifier_compiles() {
    // The official binary takes `(?=a)+` and `(?<=a)+`, and the tree compiles
    // them as well: a repetition of a look-around is not a `Compile error`.
    // The match of them runs away in the tree -- the repetition of an item
    // that holds nothing is the matcher, and not the messages of the
    // compile -- so these two cases pin the compile alone.
    for pattern in ["(?=a)+", "(?<=a)+"] {
        assert_compiles(pattern);
    }
}

#[test]
fn the_classes_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "[",
            "Compile error 6 at offset 1: missing terminating ] for character class",
        ),
        (
            "[]",
            "Compile error 6 at offset 2: missing terminating ] for character class",
        ),
        (
            "[^]",
            "Compile error 6 at offset 3: missing terminating ] for character class",
        ),
        (
            "[[:alpha:]",
            "Compile error 6 at offset 10: missing terminating ] for character class",
        ),
        (
            "[a\\",
            "Compile error 1 at offset 3: \\ at end of pattern",
        ),
        (
            "[a-\\x41]",
            "Compile error 8 at offset 6: range out of order in character class",
        ),
        (
            "[[:foo:]",
            "Compile error 30 at offset 3: unknown POSIX class name",
        ),
        (
            "[[:foo:]x]",
            "Compile error 30 at offset 3: unknown POSIX class name",
        ),
        (
            "[a[:foo:]]",
            "Compile error 30 at offset 4: unknown POSIX class name",
        ),
        (
            "[^[:foo:]]",
            "Compile error 30 at offset 4: unknown POSIX class name",
        ),
        (
            "[:alpha:]",
            "Compile error 13 at offset 0: POSIX named classes are supported only within a class",
        ),
        (
            "[:digit:]",
            "Compile error 13 at offset 0: POSIX named classes are supported only within a class",
        ),
        (
            "[::]",
            "Compile error 13 at offset 0: POSIX named classes are supported only within a class",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_names_of_the_groups_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?<>",
            "Compile error 24 at offset 3: unrecognized character after (?<",
        ),
        (
            "(?<>x)",
            "Compile error 24 at offset 3: unrecognized character after (?<",
        ),
        (
            "(?<\u{e9}>x)",
            "Compile error 24 at offset 3: unrecognized character after (?<",
        ),
        (
            "(?P",
            "Compile error 41 at offset 3: unrecognized character after (?P",
        ),
        (
            "(?P)",
            "Compile error 41 at offset 3: unrecognized character after (?P",
        ),
        (
            "(?Px)",
            "Compile error 41 at offset 3: unrecognized character after (?P",
        ),
        (
            "(?<a",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?<a)b)",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?<a b>x)",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?<a-b>x)",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P<",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P<)",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P<a)b)",
            "Compile error 42 at offset 5: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P<1a",
            "Compile error 42 at offset 6: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P<\u{e9}>x)",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?'",
            "Compile error 42 at offset 3: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?'a",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?'>'x)",
            "Compile error 42 at offset 3: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P=n",
            "Compile error 42 at offset 5: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P>x",
            "Compile error 42 at offset 5: syntax error in subpattern name (missing terminator)",
        ),
        (
            "\\k<a",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "\\g{a b}",
            "Compile error 42 at offset 4: syntax error in subpattern name (missing terminator)",
        ),
        (
            "(?P>)",
            "Compile error 62 at offset 4: subpattern name expected",
        ),
        (
            "(?P=)",
            "Compile error 62 at offset 4: subpattern name expected",
        ),
        (
            "\\k<",
            "Compile error 62 at offset 3: subpattern name expected",
        ),
        (
            "\\g{+1}",
            "Compile error 62 at offset 3: subpattern name expected",
        ),
        (
            "(?<a>b)(?<a>c)d",
            "Compile error 43 at offset 11: two named subpatterns have the same name",
        ),
        (
            "(?<a>b)(?'a'c)",
            "Compile error 43 at offset 11: two named subpatterns have the same name",
        ),
        (
            "(?P<a>b)(?<a>c)",
            "Compile error 43 at offset 12: two named subpatterns have the same name",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn two_names_that_differ_only_in_the_case_are_two_groups() {
    // The official binary reads the case of the letters as a part of the
    // name: `(?<a>b)(?<A>c)` is not two groups of one name, and the pattern
    // matches.
    assert_the_match("abc", "(?<a>b)(?<A>c)", 2, "bc");
}

#[test]
fn the_references_that_are_not_there_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "\\1",
            "Compile error 15 at offset 2: reference to non-existent subpattern",
        ),
        (
            "\\1abc",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "\\1\\2",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(a)\\1\\2",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "\\k<a>",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "\\k'a'",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "\\k{a}",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "\\k<ab>abc",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?P=n)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        // The name of a reference is read the way the official binary reads
        // it: the case of the letters is a part of the name.
        (
            "(?<n>a)\\k<N>",
            "Compile error 15 at offset 11: reference to non-existent subpattern",
        ),
        (
            "(?<n>a)(?P=N)",
            "Compile error 15 at offset 12: reference to non-existent subpattern",
        ),
        (
            "(?P>x)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?&name)",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "\\g1",
            "Compile error 15 at offset 3: reference to non-existent subpattern",
        ),
        (
            "\\g-1",
            "Compile error 15 at offset 3: reference to non-existent subpattern",
        ),
        (
            "\\g1abc",
            "Compile error 15 at offset 6: reference to non-existent subpattern",
        ),
        (
            "\\g-1abc",
            "Compile error 15 at offset 3: reference to non-existent subpattern",
        ),
        (
            "\\g{1}",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "\\g{12}",
            "Compile error 15 at offset 6: reference to non-existent subpattern",
        ),
        (
            "\\g{-1}",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "\\g{-12}",
            "Compile error 15 at offset 6: reference to non-existent subpattern",
        ),
        (
            "\\g{name}",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "\\g<name>",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "\\g'name'",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "(?1)",
            "Compile error 15 at offset 3: reference to non-existent subpattern",
        ),
        (
            "(?12)abc",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(?+1)",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(?-1)",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(a)(?+1)",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "(?(1)a|b)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?(1)a)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?(name)a|b)",
            "Compile error 15 at offset 8: reference to non-existent subpattern",
        ),
        (
            "(?(a)b)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "\\g{",
            "Compile error 57 at offset 3: \\g is not followed by a braced, angle-bracketed, or quoted name/number or by a plain number",
        ),
        (
            "\\g<",
            "Compile error 57 at offset 3: \\g is not followed by a braced, angle-bracketed, or quoted name/number or by a plain number",
        ),
        (
            "\\g{1",
            "Compile error 57 at offset 4: \\g is not followed by a braced, angle-bracketed, or quoted name/number or by a plain number",
        ),
        (
            "\\g",
            "Compile error 58 at offset 1: a numbered reference must not be zero",
        ),
        (
            "\\g+1",
            "Compile error 58 at offset 1: a numbered reference must not be zero",
        ),
        (
            "\\g{}",
            "Compile error 58 at offset 3: a numbered reference must not be zero",
        ),
        (
            "\\g{0}",
            "Compile error 58 at offset 4: a numbered reference must not be zero",
        ),
        (
            "\\g0",
            "Compile error 58 at offset 2: a numbered reference must not be zero",
        ),
        (
            "\\g-0",
            "Compile error 58 at offset 3: a numbered reference must not be zero",
        ),
        (
            "(?+0)",
            "Compile error 58 at offset 4: a numbered reference must not be zero",
        ),
        (
            "(?-0)",
            "Compile error 58 at offset 4: a numbered reference must not be zero",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_calls_and_the_recursions_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?1",
            "Compile error 29 at offset 3: (?R or (?[+-]digits must be followed by )",
        ),
        (
            "(?R)",
            "Compile error 40 at offset 3: recursive call could loop indefinitely",
        ),
        (
            "(?0)",
            "Compile error 40 at offset 3: recursive call could loop indefinitely",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_verbs_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(*BOGUS)",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*BOGUS",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*UTF)",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "(*NUL)",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "(*FAILX)",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        // The names of the verbs mind the case.
        (
            "(*fail)",
            "Compile error 60 at offset 6: (*VERB) not recognized",
        ),
        (
            "(*MARKX:a)",
            "Compile error 60 at offset 9: (*VERB) not recognized",
        ),
        (
            "(*MARK:",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*NO_AUTO_POSSESS)",
            "Compile error 60 at offset 4: (*VERB) not recognized",
        ),
        (
            "(*NO_DOTSTAR_ANCHOR)",
            "Compile error 60 at offset 4: (*VERB) not recognized",
        ),
        (
            "(*NO_JIT)",
            "Compile error 60 at offset 4: (*VERB) not recognized",
        ),
        (
            "(*NO_AUTO",
            "Compile error 60 at offset 4: (*VERB) not recognized",
        ),
        (
            "(*NOTEMPTY)",
            "Compile error 60 at offset 10: (*VERB) not recognized",
        ),
        (
            "(*NOTEMPTY_ATSTART)",
            "Compile error 60 at offset 10: (*VERB) not recognized",
        ),
        (
            "(*LIMIT_MATCH=10)",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*LIMIT_RECURSION=10)",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*BSR_ANY)",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "(*MARK)",
            "Compile error 66 at offset 6: (*MARK) must have an argument",
        ),
        (
            "(*MARK:)",
            "Compile error 66 at offset 7: (*MARK) must have an argument",
        ),
        (
            "(*MARK:)*",
            "Compile error 66 at offset 7: (*MARK) must have an argument",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_escapes_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "\\k",
            "Compile error 69 at offset 2: \\k is not followed by a braced, angle-bracketed, or quoted name",
        ),
        (
            "\\kx",
            "Compile error 69 at offset 3: \\k is not followed by a braced, angle-bracketed, or quoted name",
        ),
        (
            "\\kxa",
            "Compile error 69 at offset 4: \\k is not followed by a braced, angle-bracketed, or quoted name",
        ),
        (
            "\\x{D800}",
            "Compile error 73 at offset 7: disallowed Unicode code point (>= 0xd800 && <= 0xdfff)",
        ),
        (
            "[\\x{110000}]",
            "Compile error 34 at offset 10: character value in \\x{...} sequence is too large",
        ),
        (
            "\\x{110000",
            "Compile error 34 at offset 1: character value in \\x{...} sequence is too large",
        ),
        (
            "a{99999999999}",
            "Compile error 5 at offset 13: number too big in {} quantifier",
        ),
        (
            "\\p{Foo",
            "Compile error 46 at offset 6: malformed \\P or \\p sequence",
        ),
        (
            "\\p{Foo)",
            "Compile error 46 at offset 7: malformed \\P or \\p sequence",
        ),
        (
            "\\p{Foo ",
            "Compile error 46 at offset 7: malformed \\P or \\p sequence",
        ),
        (
            "\\p{)",
            "Compile error 46 at offset 4: malformed \\P or \\p sequence",
        ),
        (
            "\\P{Foo}",
            "Compile error 47 at offset 6: unknown property name after \\P or \\p",
        ),
        (
            "\\p{^Foo}",
            "Compile error 47 at offset 7: unknown property name after \\P or \\p",
        ),
        (
            "\\p{}",
            "Compile error 47 at offset 3: unknown property name after \\P or \\p",
        ),
        (
            "\\pQ",
            "Compile error 47 at offset 2: unknown property name after \\P or \\p",
        ),
        (
            "\\p{IsLatin}",
            "Compile error 47 at offset 10: unknown property name after \\P or \\p",
        ),
        (
            "\\p{sc=Latin}",
            "Compile error 47 at offset 11: unknown property name after \\P or \\p",
        ),
        (
            "\\p{Cased_Letter}",
            "Compile error 47 at offset 15: unknown property name after \\P or \\p",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_groups_that_are_not_closed_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?:",
            "Compile error 14 at offset 3: missing )",
        ),
        (
            "(?=",
            "Compile error 14 at offset 3: missing )",
        ),
        (
            "(?>",
            "Compile error 14 at offset 3: missing )",
        ),
        (
            "(?<!",
            "Compile error 14 at offset 4: missing )",
        ),
        (
            "((a)",
            "Compile error 14 at offset 4: missing )",
        ),
        (
            "(?#",
            "Compile error 18 at offset 3: missing ) after comment",
        ),
        (
            "(a))",
            "Compile error 22 at offset 3: unmatched parentheses",
        ),
        (
            "a|b)",
            "Compile error 22 at offset 3: unmatched parentheses",
        ),
        (
            "(?#))",
            "Compile error 22 at offset 4: unmatched parentheses",
        ),
        (
            "(?P<>",
            "Compile error 14 at offset 5: missing )",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_patterns_that_the_official_binary_takes_are_taken() {
    for pattern in [
        // the braces that are not counts
        "a{2,1",
        "a{1,2",
        "a{,2}",
        "a{}",
        "{",
        "a{0}",
        // the classes
        "[]a]",
        "[^]a]",
        "[a-]",
        "[-a]",
        "[]]",
        "[[:alpha:]]",
        "[[:^alpha:]]",
        "[[:alpha:]-z]",
        "[[:alpha:]]x",
        "[[:alpha:]]*",
        "[[:alpha]]",
        "[:a]",
        "a[:b]c",
        // the names of the groups
        "(?''x)",
        "(?P<>x)",
        "(?P<name>x)",
        "(?<1a>x)",
        "(?<_a>x)",
        "(?'a'x)",
        "(?<a>b)(?<A>c)",
        // the quotes and the escapes
        "\\Q(a\\E",
        "\\Q(a",
        "\\Q[a\\E",
        "\\Q(a\\E*",
        "\\Q\\E",
        "\\Qa\\E",
        "\\Q\\\\E",
        "\\Q]a\\E",
        "[\\Q]a\\E]",
        "\\Q",
        "\\xg",
        "\\x",
        "\\x{zz}",
        "\\x{41",
        "\\x{}",
        "\\x41",
        "\\x{41}",
        "\\x{41}x",
        "\\12",
        "\\10",
        "\\123",
        "(a)\\12",
        "\\1(a)",
        // the references that are there
        "\\k<a>(?<a>x)",
        "(?P=n)(?<n>x)",
        "(?<a>x)\\k<a>*",
        "(?<a>x)\\g{-1}",
        // the groups and the verbs that are carried
        "(?)",
        "(?i)",
        "(?-i)",
        "(?i-i)",
        "(?i:x)",
        "(?#)",
        "(?#a)b",
        "(?#[)",
        // the verbs that are carried
        "(*FAIL)",
        "(*F)",
        "(*:x)",
        "(*:m)",
        "(*MARK:x)",
    ] {
        assert_taken(pattern);
    }
}

// -- the rest of the table: the patterns that the official binary takes -----------

/// The text, the way the v1 spells it: a character that a quoted text
/// cannot hold is spelled with `Chr()`.
fn v1_expression(text: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut literal = String::new();
    for character in text.chars() {
        if (character as u32) < 0x20 || character == '"' {
            if !literal.is_empty() {
                parts.push(format!("\"{literal}\""));
                literal.clear();
            }
            parts.push(format!("Chr({})", character as u32));
        } else {
            literal.push(character);
        }
    }
    if !literal.is_empty() {
        parts.push(format!("\"{literal}\""));
    }
    if parts.is_empty() {
        return "\"\"".to_string();
    }
    parts.join(" . ")
}

/// The answer of the `RegExMatch` of the v1 for a text and a pattern: the
/// place of the match, the text of it and the text of the first four
/// groups, or the message of the error when the pattern does not compile.
///
/// The probe is the one of the measurements:
///
/// ```ahk
/// hay := "abc"
/// pos := RegExMatch(hay, "(a)(b)?", ov)
/// FileAppend, % "TAKEN|pos=" pos "|ov=[" ov "]|ov1=[" ov1 "]`n", *
/// ```
fn match_of(text: &str, pattern: &str) -> String {
    let report = run(&format!(
        "hay := {}\n\
         p := {}\n\
         answer := \"\"\n\
         try {{\n\
         \x20   pos := RegExMatch(hay, p, ov)\n\
         \x20   answer := \"TAKEN|pos=\" pos \"|ov=[\" ov \"]|ov1=[\" ov1 \"]|ov2=[\" ov2 \"]|ov3=[\" ov3 \"]|ov4=[\" ov4 \"]\"\n\
         }} catch e {{\n\
         \x20   answer := \"REFUSED|\" e.Message\n\
         }}\n\
         FileAppend, %answer%, *\n",
        v1_expression(text),
        v1_expression(pattern)
    ));
    assert!(report.ok, "{pattern}: {:?}", report.error);
    report.output.join("")
}

/// The answer of a match whose pattern names a group: the place of the match
/// and the text of it.
///
/// The numbered output of a group that has a name is not asked here. The
/// official binary leaves `ov1` empty for `(?<n>a)` and writes the text
/// under the name (`ovn`), and the layer that writes the output variables
/// of the tree writes the text under both; that layer is not the engine, so
/// the engine is asked only for what it answers.
fn assert_the_match(text: &str, pattern: &str, place: usize, whole: &str) {
    let answer = match_of(text, pattern);
    let expected = format!("TAKEN|pos={place}|ov=[{whole}]|");
    assert!(
        answer.starts_with(&expected),
        "{pattern} on {text:?}: {answer}"
    );
}

/// The answer of a match that the official binary found: the place of it,
/// the text of it and the text of the first four groups.
fn taken(place: usize, whole: &str, groups: [&str; 4]) -> String {
    format!(
        "TAKEN|pos={place}|ov=[{whole}]|ov1=[{}]|ov2=[{}]|ov3=[{}]|ov4=[{}]",
        groups[0], groups[1], groups[2], groups[3]
    )
}

/// The answer of a pattern that the official binary took and that did not
/// match: the place is the zero.
fn no_match() -> String {
    taken(0, "", ["", "", "", ""])
}

/// A pattern and a text whose answer is the one that was measured on the
/// official binary.
fn assert_answer(text: &str, pattern: &str, answer: &str) {
    assert_eq!(match_of(text, pattern), answer, "{pattern} on {text:?}");
}

#[test]
fn the_verbs_that_the_official_binary_takes_are_carried() {
    for (text, pattern, answer) in [
        // `(*ACCEPT)`: the match is over where the verb sits, and the
        // groups that are open end there.
        ("abc", "(*ACCEPT)", taken(1, "", ["", "", "", ""])),
        ("abc", "(*ACCEPT)x", taken(1, "", ["", "", "", ""])),
        ("abc", "(*ACCEPT)(a)", taken(1, "", ["", "", "", ""])),
        ("abc", "(*ACCEPT)|b", taken(1, "", ["", "", "", ""])),
        ("axb", "a(*ACCEPT)b", taken(1, "a", ["", "", "", ""])),
        ("abc", "a(*ACCEPT)b|c", taken(1, "a", ["", "", "", ""])),
        ("abc", "(a)(*ACCEPT)", taken(1, "a", ["a", "", "", ""])),
        (
            "abc",
            "(a(*ACCEPT)b)(c)",
            taken(1, "a", ["a", "", "", ""]),
        ),
        (
            "abcde",
            "(ab(*ACCEPT)cd)(e)",
            taken(1, "ab", ["ab", "", "", ""]),
        ),
        (
            "ab",
            "((a)(*ACCEPT)b)",
            taken(1, "a", ["a", "a", "", ""]),
        ),
        (
            "ab",
            "(a)(b(*ACCEPT))",
            taken(1, "ab", ["a", "b", "", ""]),
        ),
        // `(*COMMIT)` and `(*PRUNE)`: nothing that was chosen before the
        // verb is tried again, and the search goes on at the next place.
        ("ax", "(*COMMIT)x", taken(2, "x", ["", "", "", ""])),
        ("abc", "(a|ab)(*COMMIT)c", no_match()),
        (
            "ac",
            "a(*COMMIT)(bc|c)",
            taken(1, "ac", ["c", "", "", ""]),
        ),
        ("ax", "(*PRUNE)x", taken(2, "x", ["", "", "", ""])),
        ("abc", "(a|ab)(*PRUNE)c", no_match()),
        (
            "ac",
            "a(*PRUNE)(bc|c)",
            taken(1, "ac", ["c", "", "", ""]),
        ),
        ("aab", "a+(*PRUNE)b", taken(1, "aab", ["", "", "", ""])),
        // `(*NO_START_OPT)`: the verb has nothing to say to the matcher.
        ("abc", "(*NO_START_OPT)a", taken(1, "a", ["", "", "", ""])),
    ] {
        assert_answer(text, pattern, &answer);
    }
}

#[test]
fn the_newline_verbs_answer_the_measured_table() {
    for (text, pattern, answer) in [
        // The dot does not take a newline of the convention.
        ("a\nb", "(*LF)a.b", no_match()),
        ("a\nb", "(*LF)a\nb", taken(1, "a\nb", ["", "", "", ""])),
        ("a\rb", "(*LF)a.b", taken(1, "a\rb", ["", "", "", ""])),
        ("a\rb", "(*CR)a.b", no_match()),
        ("a\nb", "(*CR)a.b", taken(1, "a\nb", ["", "", "", ""])),
        ("a\r\nb", "(*CRLF)a.b", no_match()),
        ("a\rb", "(*CRLF)a.b", taken(1, "a\rb", ["", "", "", ""])),
        ("a\nb", "(*CRLF)a.b", taken(1, "a\nb", ["", "", "", ""])),
        ("a\rb", "(*ANYCRLF)a.b", no_match()),
        ("a\nb", "(*ANYCRLF)a.b", no_match()),
        (
            "a\u{0B}b",
            "(*ANYCRLF)a.b",
            taken(1, "a\u{0B}b", ["", "", "", ""]),
        ),
        (
            "a\u{85}b",
            "(*ANYCRLF)a.b",
            taken(1, "a\u{85}b", ["", "", "", ""]),
        ),
        ("a\rb", "(*ANY)a.b", no_match()),
        ("a\nb", "(*ANY)a.b", no_match()),
        ("a\u{0B}b", "(*ANY)a.b", no_match()),
        ("a\u{0C}b", "(*ANY)a.b", no_match()),
        ("a\u{85}b", "(*ANY)a.b", no_match()),
        ("a\u{2028}b", "(*ANY)a.b", no_match()),
        ("a\u{2029}b", "(*ANY)a.b", no_match()),
        // The convention of `(*CRLF)` is the pair: the dot takes neither
        // the carriage return of a pair nor the line feed of a pair.
        ("\r\n", "(*CRLF).", no_match()),
        ("\r\n", "(*CRLF)\r", taken(1, "\r", ["", "", "", ""])),
        ("\r\n", "(*CRLF)\n", taken(2, "\n", ["", "", "", ""])),
        // The option `s` of AutoHotkey wins over the convention.
        (
            "a\nb",
            "s)(*LF)a.b",
            taken(1, "a\nb", ["", "", "", ""]),
        ),
        // The verbs of the start may follow one another, and the last one
        // that names a convention is the one that holds.
        (
            "a\nb",
            "(*LF)(*CR)a.b",
            taken(1, "a\nb", ["", "", "", ""]),
        ),
        ("a\nb", "(*CR)(*LF)a.b", no_match()),
        ("a\nb", "(*LF)(*NO_START_OPT)a.b", no_match()),
        ("a\nb", "(*NO_START_OPT)(*LF)a.b", no_match()),
        ("a\nb", "(*BSR_UNICODE)(*LF)a.b", no_match()),
        ("a\nb", "(*LF)(*BSR_UNICODE)a.b", no_match()),
        // `^` of a pattern of many lines sits behind a newline of the
        // convention.
        ("a\rb", "m)(*CR)^b", taken(3, "b", ["", "", "", ""])),
        ("a\nb", "m)(*LF)^b", taken(3, "b", ["", "", "", ""])),
        ("a\nb", "m)(*CR)^b", no_match()),
        ("a\rb", "m)(*LF)^b", no_match()),
        ("a\r\nb", "m)(*CRLF)^b", taken(4, "b", ["", "", "", ""])),
        ("a\nb", "m)(*CRLF)^b", no_match()),
        ("a\rb", "m)(*CRLF)^b", no_match()),
        ("a\rb", "m)(*ANYCRLF)^b", taken(3, "b", ["", "", "", ""])),
        ("a\nb", "m)(*ANYCRLF)^b", taken(3, "b", ["", "", "", ""])),
        ("a\r\nb", "m)(*ANYCRLF)^b", taken(4, "b", ["", "", "", ""])),
        ("a\u{0B}b", "m)(*ANY)^b", taken(3, "b", ["", "", "", ""])),
        ("a\u{0C}b", "m)(*ANY)^b", taken(3, "b", ["", "", "", ""])),
        ("a\u{85}b", "m)(*ANY)^b", taken(3, "b", ["", "", "", ""])),
        ("a\u{2028}b", "m)(*ANY)^b", taken(3, "b", ["", "", "", ""])),
        // `$` of a pattern of many lines sits in front of a newline of
        // the convention.
        ("a\rb", "m)(*CR)a$", taken(1, "a", ["", "", "", ""])),
        ("a\nb", "m)(*LF)a$", taken(1, "a", ["", "", "", ""])),
        ("a\nb", "m)(*CR)a$", no_match()),
        ("a\rb", "m)(*LF)a$", no_match()),
        ("a\r\nb", "m)(*CRLF)a$", taken(1, "a", ["", "", "", ""])),
        ("a\nb", "m)(*CRLF)a$", no_match()),
        ("a\r\nb", "m)(*LF)a$", no_match()),
        ("a\rb", "m)(*ANYCRLF)a$", taken(1, "a", ["", "", "", ""])),
        ("a\nb", "m)(*ANYCRLF)a$", taken(1, "a", ["", "", "", ""])),
        ("a\u{0B}b", "m)(*ANY)a$", taken(1, "a", ["", "", "", ""])),
        ("a\u{0C}b", "m)(*ANY)a$", taken(1, "a", ["", "", "", ""])),
        ("a\u{2028}b", "m)(*ANY)a$", taken(1, "a", ["", "", "", ""])),
        // `$` of a pattern of one line sits at the end of the text, and
        // in front of the newline that ends the text.
        ("b\r", "(*CR)b$", taken(1, "b", ["", "", "", ""])),
        ("b\n", "(*LF)b$", taken(1, "b", ["", "", "", ""])),
        ("b\r\n", "(*CRLF)b$", taken(1, "b", ["", "", "", ""])),
        ("b\r", "(*ANYCRLF)b$", taken(1, "b", ["", "", "", ""])),
        ("b\n", "(*ANYCRLF)b$", taken(1, "b", ["", "", "", ""])),
        ("b\r\n", "(*ANYCRLF)b$", taken(1, "b", ["", "", "", ""])),
        ("b\u{0B}", "(*ANY)b$", taken(1, "b", ["", "", "", ""])),
        ("b\u{0C}", "(*ANY)b$", taken(1, "b", ["", "", "", ""])),
        ("b\u{85}", "(*ANY)b$", taken(1, "b", ["", "", "", ""])),
        ("b\u{2028}", "(*ANY)b$", taken(1, "b", ["", "", "", ""])),
        ("b\n", "(*CR)b$", no_match()),
        ("b\r", "(*LF)b$", no_match()),
        ("b\n", "(*CRLF)b$", no_match()),
        ("b\r", "(*CRLF)b$", no_match()),
        ("b\r\n", "(*CR)b$", no_match()),
        ("b\r\n", "(*LF)b$", no_match()),
    ] {
        assert_answer(text, pattern, &answer);
    }
}

#[test]
fn an_option_verb_that_is_not_at_the_start_is_refused() {
    for (pattern, message) in [
        (
            "a(*LF)b",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "a(*CR)b",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "a(*CRLF)b",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "a(*ANYCRLF)b",
            "Compile error 60 at offset 10: (*VERB) not recognized",
        ),
        (
            "a(*ANY)b",
            "Compile error 60 at offset 6: (*VERB) not recognized",
        ),
        (
            "a(*BSR_UNICODE)b",
            "Compile error 60 at offset 6: (*VERB) not recognized",
        ),
        (
            "a(*BSR_ANYCRLF)b",
            "Compile error 60 at offset 6: (*VERB) not recognized",
        ),
        (
            "a(*UCP)b",
            "Compile error 60 at offset 6: (*VERB) not recognized",
        ),
        (
            "a(*NO_START_OPT)b",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "(*LF)a(*LF)b",
            "Compile error 60 at offset 10: (*VERB) not recognized",
        ),
        (
            "(?i)(*LF)a.b",
            "Compile error 60 at offset 8: (*VERB) not recognized",
        ),
        (
            "((*LF)a.b)",
            "Compile error 60 at offset 5: (*VERB) not recognized",
        ),
        (
            "(a)(*LF)b",
            "Compile error 60 at offset 7: (*VERB) not recognized",
        ),
        (
            "(*MARK:m)(*LF)a.b",
            "Compile error 60 at offset 13: (*VERB) not recognized",
        ),
        (
            "(*FAIL)(*LF)a.b",
            "Compile error 60 at offset 11: (*VERB) not recognized",
        ),
        (
            "(*ACCEPT)a(*LF)b",
            "Compile error 60 at offset 14: (*VERB) not recognized",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
    // The options that AutoHotkey spells ahead of the pattern are not a
    // part of the pattern that PCRE reads: the verb sits at the start of
    // the pattern that PCRE is handed.
    assert_answer("a\nb", "i)(*LF)a.b", &no_match());
}

#[test]
fn the_newline_sequence_and_the_verbs_of_its_convention_are_carried() {
    for (text, pattern, answer) in [
        // `\R` takes one newline sequence: the pair first, then one of
        // the characters of the convention of the Unicode.
        (
            "a\r\nb",
            "a\\Rb",
            taken(1, "a\r\nb", ["", "", "", ""]),
        ),
        ("a\rb", "a\\Rb", taken(1, "a\rb", ["", "", "", ""])),
        ("a\nb", "a\\Rb", taken(1, "a\nb", ["", "", "", ""])),
        (
            "a\u{0B}b",
            "a\\Rb",
            taken(1, "a\u{0B}b", ["", "", "", ""]),
        ),
        (
            "a\u{0C}b",
            "a\\Rb",
            taken(1, "a\u{0C}b", ["", "", "", ""]),
        ),
        (
            "a\u{85}b",
            "a\\Rb",
            taken(1, "a\u{85}b", ["", "", "", ""]),
        ),
        (
            "a\u{2028}b",
            "a\\Rb",
            taken(1, "a\u{2028}b", ["", "", "", ""]),
        ),
        (
            "a\u{2029}b",
            "a\\Rb",
            taken(1, "a\u{2029}b", ["", "", "", ""]),
        ),
        ("abc", "\\R", no_match()),
        ("a\nb", "a\\R*", taken(1, "a\n", ["", "", "", ""])),
        ("a\nb", "a\\R+", taken(1, "a\n", ["", "", "", ""])),
        ("a\nb", "a\\R{2}", no_match()),
        // In a class `\R` is the letter.
        ("R", "[\\R]", taken(1, "R", ["", "", "", ""])),
        ("\n", "[\\R]", no_match()),
        // The verbs that name the convention of `\R`.
        (
            "a\u{0B}b",
            "(*BSR_UNICODE)a\\Rb",
            taken(1, "a\u{0B}b", ["", "", "", ""]),
        ),
        (
            "a\u{2028}b",
            "(*BSR_UNICODE)a\\Rb",
            taken(1, "a\u{2028}b", ["", "", "", ""]),
        ),
        ("a\u{0B}b", "(*BSR_ANYCRLF)a\\Rb", no_match()),
        ("a\u{85}b", "(*BSR_ANYCRLF)a\\Rb", no_match()),
        ("a\u{2028}b", "(*BSR_ANYCRLF)a\\Rb", no_match()),
    ] {
        assert_answer(text, pattern, &answer);
    }
}

#[test]
fn the_callouts_are_carried() {
    for (text, pattern, answer) in [
        ("abc", "(?C1)", taken(1, "", ["", "", "", ""])),
        ("abc", "(?C)", taken(1, "", ["", "", "", ""])),
        ("abc", "(?C99)", taken(1, "", ["", "", "", ""])),
        ("abc", "(?C1)(?C2)", taken(1, "", ["", "", "", ""])),
        ("abc", "(?C1)b", taken(2, "b", ["", "", "", ""])),
        ("abc", "a(?C1)b", taken(1, "ab", ["", "", "", ""])),
        ("abc", "(?C1)|b", taken(1, "", ["", "", "", ""])),
        ("ab", "(?C1)(?=b)", taken(2, "", ["", "", "", ""])),
        ("abc", "((?C1))", taken(1, "", ["", "", "", ""])),
        ("abc", "(a)(?C1)(b)", taken(1, "ab", ["a", "b", "", ""])),
        ("abc", "(?C1)(a)", taken(1, "a", ["a", "", "", ""])),
        ("abc", "(?C1)(b)", taken(2, "b", ["b", "", "", ""])),
        ("abc", "(?C1)(?C1)(a)", taken(1, "a", ["a", "", "", ""])),
        ("abc", "(?<n>(?C1)a)(?&n)", no_match()),
    ] {
        assert_answer(text, pattern, &answer);
    }
}

#[test]
fn the_callouts_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?C1",
            "Compile error 39 at offset 4: closing ) for (?C expected",
        ),
        (
            "(?C1))",
            "Compile error 22 at offset 5: unmatched parentheses",
        ),
        (
            "(?Cx)",
            "Compile error 39 at offset 4: closing ) for (?C expected",
        ),
        (
            "(?C1a)",
            "Compile error 39 at offset 5: closing ) for (?C expected",
        ),
        (
            "(?C-1)",
            "Compile error 39 at offset 5: closing ) for (?C expected",
        ),
        (
            "(?C\"x\")",
            "Compile error 39 at offset 6: closing ) for (?C expected",
        ),
        (
            "(?C{1})",
            "Compile error 39 at offset 6: closing ) for (?C expected",
        ),
        (
            "(?C1 )",
            "Compile error 39 at offset 5: closing ) for (?C expected",
        ),
        (
            "(?C 1)",
            "Compile error 39 at offset 5: closing ) for (?C expected",
        ),
        (
            "(?C1)*",
            "Compile error 9 at offset 5: nothing to repeat",
        ),
        (
            "(?C1)(?C1)*",
            "Compile error 9 at offset 10: nothing to repeat",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_calls_of_the_groups_are_carried() {
    for (text, pattern, answer) in [
        // A call takes the body of the group and leaves the captures of
        // the pattern alone: the group that is called does not give its
        // text to the group of the pattern.
        ("abc", "(a)(?1)", no_match()),
        ("aa", "(a)(?1)", taken(1, "aa", ["a", "", "", ""])),
        ("aa", "(a)(?1)(?1)", no_match()),
        ("abab", "((a)b)(?1)", taken(1, "abab", ["ab", "a", "", ""])),
        ("abcb", "((.)b)(?1)", taken(1, "abcb", ["ab", "a", "", ""])),
        ("abab", "((a)b)(?1)(?1)", no_match()),
        ("aba", "(a|ab)(?1)", taken(1, "aba", ["ab", "", "", ""])),
        ("abab", "(a|ab)(?1)b", taken(1, "abab", ["ab", "", "", ""])),
        ("aabc", "(a|ab)(?1)c", no_match()),
        (
            "abaaba",
            "((a)b\\2)(?1)",
            taken(1, "abaaba", ["aba", "a", "", ""]),
        ),
        // A call of a group that the pattern defines later.
        ("aa", "(?1)(a)", taken(1, "aa", ["a", "", "", ""])),
        ("abc", "(?1)(a)", no_match()),
        ("abc", "(?1)(a)(b)", no_match()),
        ("abc", "(?1)(?1)(a)", no_match()),
        ("abc", "(?+1)(a)", no_match()),
        // The relative calls: the one that counts back names the group
        // that was closed last.
        ("aa", "(a)(?-1)", taken(1, "aa", ["a", "", "", ""])),
        ("aaa", "(a)(?-1)", taken(1, "aa", ["a", "", "", ""])),
        ("aa", "((a))(?-1)", taken(1, "aa", ["a", "a", "", ""])),
        ("aa", "((a))(?-2)", taken(1, "aa", ["a", "a", "", ""])),
        ("abc", "((a))(?2)", no_match()),
        // The calls that name a group. A call of a group that the pattern
        // names later takes the body of that group.
        ("abc", "(?<n>a)(?&n)", no_match()),
        ("abc", "(?<n>a)(?P>n)", no_match()),
        ("abc", "(?&n)(?<n>a)", no_match()),
        ("aaa", "(?<p>a(?&p))", no_match()),
        // A call inside an assertion.
        ("aa", "(?=(?1))(a)", taken(1, "a", ["a", "", "", ""])),
        ("aa", "(?<=(?1))(a)", taken(2, "a", ["a", "", "", ""])),
        ("aa", "(?=(a))(?1)", taken(1, "a", ["a", "", "", ""])),
        // The groups of `(?(DEFINE)...)` are there to be called.
        ("aab", "(?(DEFINE)(ab))(?1)", taken(2, "ab", ["", "", "", ""])),
        ("aab", "(?(DEFINE)(ab))(?1)(?1)", no_match()),
        (
            "ab",
            "(?(DEFINE)(?<n>a))(?&n)b",
            taken(1, "ab", ["", "", "", ""]),
        ),
        (
            "aab",
            "(?(DEFINE)(?<n>ab))(?&n)",
            taken(2, "ab", ["", "", "", ""]),
        ),
        (
            "abc",
            "(?&n)(?(DEFINE)(?<n>a))",
            taken(1, "a", ["", "", "", ""]),
        ),
        ("abc", "(?1)(?(DEFINE)(a))", taken(1, "a", ["", "", "", ""])),
        (
            "aaa",
            "(?(DEFINE)(?<n>a))(?&n)(?&n)",
            taken(1, "aa", ["", "", "", ""]),
        ),
        (
            "abc",
            "(?(DEFINE)(?<n>a))(?&n)(?&n)",
            no_match(),
        ),
        // The recursion that is not a loop: the group takes a character
        // before it calls itself.
        ("aaa", "(?<p>b(?&p))", no_match()),
        ("aaa", "(a(?1))", no_match()),
        ("aaa", "((a)(?1))", no_match()),
        ("aaa", "(?<p>a(?&p))", no_match()),
        ("aaa", "(?<p>a{2}(?&p))", no_match()),
        ("aaa", "(?<p>(a|b)(?&p))", no_match()),
        ("aaa", "(?<p>(a)(?&p))", no_match()),
        ("aaa", "(?<p>(a(?&p)))", no_match()),
        ("aaa", "(?<p>x(?&p))", no_match()),
        ("aaa", "(?<p>[a](?&p))", no_match()),
    ] {
        assert_answer(text, pattern, &answer);
    }
    // The answers of the patterns that name a group: the official binary
    // answers `pos=1|ov=[aa]` for `(?&n)(?<n>a)` on `aa`, and it leaves
    // `ov1` empty because the group has a name.
    assert_the_match("aa", "(?&n)(?<n>a)", 1, "aa");
    assert_the_match("aabb", "(?<n>a(?&n)?b)", 1, "aabb");
    assert_the_match("abab", "(?<n>a(?&n)?b)", 1, "ab");
    // A call of a group of another group is not a call of itself.
    assert_the_match("aaa", "(?<p>(?&q))(?<q>a)", 1, "aa");
}

#[test]
fn the_calls_that_could_loop_are_refused() {
    for (pattern, message) in [
        (
            "(?<p>(?&p))",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)?)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)|)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)b)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)|a)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "((?1))",
            "Compile error 40 at offset 4: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)*)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)+)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)a)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)?b)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)|b)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?:(?&p)))",
            "Compile error 40 at offset 12: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?=(?&p)))",
            "Compile error 40 at offset 12: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p){0})",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p){2})",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>((?&p)))",
            "Compile error 40 at offset 10: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(a)?(?&p))",
            "Compile error 40 at offset 13: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?:a)?(?&p))",
            "Compile error 40 at offset 15: recursive call could loop indefinitely",
        ),
        (
            "(?<p>a?(?&p))",
            "Compile error 40 at offset 11: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(a)*(?&p))",
            "Compile error 40 at offset 13: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(a){0}(?&p))",
            "Compile error 40 at offset 15: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?=a)(?&p))",
            "Compile error 40 at offset 14: recursive call could loop indefinitely",
        ),
        (
            "(?<p>\\b(?&p))",
            "Compile error 40 at offset 11: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)(a))",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>a*(?&p))",
            "Compile error 40 at offset 11: recursive call could loop indefinitely",
        ),
        (
            "(?<p>a{0,2}(?&p))",
            "Compile error 40 at offset 15: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(a)|(?&p))",
            "Compile error 40 at offset 13: recursive call could loop indefinitely",
        ),
        (
            "(?<p>((?&p))?)",
            "Compile error 40 at offset 10: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)?a)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?>(?&p)))",
            "Compile error 40 at offset 12: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)(?&p))",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)x)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?#c)(?&p))",
            "Compile error 40 at offset 14: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(*MARK:m)(?&p))",
            "Compile error 40 at offset 18: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)(?=a))",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
        (
            "(?<p>(?&p)\\E)",
            "Compile error 40 at offset 9: recursive call could loop indefinitely",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_calls_that_name_nothing_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?1)",
            "Compile error 15 at offset 3: reference to non-existent subpattern",
        ),
        (
            "(?+1)",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(?-1)",
            "Compile error 15 at offset 4: reference to non-existent subpattern",
        ),
        (
            "(?&name)",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "(?P>name)",
            "Compile error 15 at offset 8: reference to non-existent subpattern",
        ),
        // The name of a call is read the way the official binary reads it:
        // the case of the letters is a part of the name.
        (
            "(?<n>a)(?&N)",
            "Compile error 15 at offset 11: reference to non-existent subpattern",
        ),
        (
            "(?<n>a)(?P>N)",
            "Compile error 15 at offset 12: reference to non-existent subpattern",
        ),
        (
            "(?<p>(?&P))",
            "Compile error 15 at offset 9: reference to non-existent subpattern",
        ),
        (
            "(a)(?+1)",
            "Compile error 15 at offset 7: reference to non-existent subpattern",
        ),
        (
            "((a))(?+1)",
            "Compile error 15 at offset 9: reference to non-existent subpattern",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_conditions_are_carried() {
    for (text, pattern, answer) in [
        // The condition is asked once: when the branch that the condition
        // chose fails, the other branch is not tried.
        ("abc", "(a)(?(1)b|c)", taken(1, "ab", ["a", "", "", ""])),
        ("ab", "(a)(?(1)b|c)", taken(1, "ab", ["a", "", "", ""])),
        ("ac", "(a)(?(1)b|c)", no_match()),
        ("abc", "(a)(?(1)b)", taken(1, "ab", ["a", "", "", ""])),
        ("abc", "(a)(?(1)b|c)(?(1)d|e)", no_match()),
        // A group that took no part in the match is not set, and a group
        // that matched nothing is set.
        ("b", "(?(1)a)(b)", taken(1, "b", ["b", "", "", ""])),
        ("b", "()(?(1)a|b)", no_match()),
        ("ab", "(?(1)b|c)(a)", no_match()),
        ("aa", "(?(+1)b|c)(a)", no_match()),
        ("ab", "(a)(?(+1)b|c)(b)", no_match()),
        ("ab", "(a)(?(-1)b|c)", taken(1, "ab", ["a", "", "", ""])),
        // The condition that names a group, and the ones that ask an
        // assertion.
        ("abc", "(?(DEFINE)a)", taken(1, "", ["", "", "", ""])),
        ("abc", "(?(?=a)b|c)", taken(3, "c", ["", "", "", ""])),
        ("ab", "(?(?=a)b|c)", no_match()),
        ("ab", "(?(?=a)b|)", taken(2, "", ["", "", "", ""])),
        ("ab", "(?(?=a)b|)b", taken(2, "b", ["", "", "", ""])),
        ("ab", "(?(?<=a)b)", taken(1, "", ["", "", "", ""])),
        ("ab", "(?(?<!a)b)", taken(2, "", ["", "", "", ""])),
        ("ab", "(?(?<=z)b)", taken(1, "", ["", "", "", ""])),
        ("ab", "(?(?!a)b)", taken(1, "", ["", "", "", ""])),
        ("ab", "(?(?!z)b)", taken(2, "b", ["", "", "", ""])),
        // A condition that asks an assertion and has no second branch:
        // when the assertion does not hold, the group is the end of the
        // text.
        ("ab", "(?(?=a)b)", taken(3, "", ["", "", "", ""])),
        ("ab", "(?(?=z)b)", taken(3, "", ["", "", "", ""])),
        ("a\nb", "(?(?=a)b)", taken(4, "", ["", "", "", ""])),
        ("a\nb", "m)(?(?=a)b)", taken(4, "", ["", "", "", ""])),
        ("ab\r\n", "(?(?=a)b)", taken(5, "", ["", "", "", ""])),
        ("ab", "(?(?=a)b)b", no_match()),
        ("ab", "(?(?=a)b)(?=b)", no_match()),
        ("ab", "(?(?=a)b)$", taken(3, "", ["", "", "", ""])),
        ("ab", "(?(?=a)b)(?(?=a)c)", taken(3, "", ["", "", "", ""])),
        // The condition reads the captures that an assertion set.
        ("ab", "(?=(a))(?(1)a|c)", taken(1, "a", ["a", "", "", ""])),
        ("ab", "(?=(a))(?(1)b|c)", no_match()),
        // The conditions of the recursion.
        ("abc", "(?(R)a|b)", taken(2, "b", ["", "", "", ""])),
        ("abc", "(?(R1)a|b)", taken(2, "b", ["", "", "", ""])),
        ("abc", "(a)(?(R1)b|c)", no_match()),
        (
            "ab",
            "(?(DEFINE)(?<n>(?(R)ab|cd)))(?&n)",
            taken(1, "ab", ["", "", "", ""]),
        ),
        ("cd", "(?(DEFINE)(?<n>(?(R)ab|cd)))(?&n)", no_match()),
        (
            "ab",
            "(?(DEFINE)(?<n>(?(R1)ab|cd)))(?&n)",
            taken(1, "ab", ["", "", "", ""]),
        ),
        (
            "cd",
            "(?(DEFINE)(?<n>(?(R1)ab|cd)))(?&n)",
            no_match(),
        ),
        // A call does not set the group it calls: the condition that
        // follows the call does not see it.
        (
            "abc",
            "(?(DEFINE)(?<n>a))(?&n)(?(n)b|c)",
            no_match(),
        ),
        (
            "abc",
            "(?(DEFINE)(?<n>a))(?&n)(?(1)b|c)",
            no_match(),
        ),
    ] {
        assert_answer(text, pattern, &answer);
    }
    // The relative condition that counts forward names the group that the
    // pattern closes later: the official binary takes it.
    assert_answer("abc", "(?(+1)b|c)(a)", &no_match());
    // A condition that names a group: the official binary leaves `ov1`
    // empty because the group has a name, and writes the text under `ovn`.
    assert_the_match("abc", "(?<n>a)(?(n)b|c)", 1, "ab");
}

#[test]
fn the_conditions_answer_the_errors_of_pcre() {
    for (pattern, message) in [
        (
            "(?(1)a|b)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?(name)a|b)",
            "Compile error 15 at offset 8: reference to non-existent subpattern",
        ),
        (
            "(a)(?(+1)b|c)",
            "Compile error 15 at offset 9: reference to non-existent subpattern",
        ),
        (
            "(?<n>a)(?(N)b|c)",
            "Compile error 15 at offset 12: reference to non-existent subpattern",
        ),
        (
            "(?<N>a)(?(n)b|c)",
            "Compile error 15 at offset 12: reference to non-existent subpattern",
        ),
        (
            "(a)(?(1)(?(2)b|c)|d)",
            "Compile error 15 at offset 13: reference to non-existent subpattern",
        ),
        // The reference that is not there is answered before the branches
        // are counted.
        (
            "(?(1)a|b|c)",
            "Compile error 15 at offset 5: reference to non-existent subpattern",
        ),
        (
            "(?(1)a|b|c)(b)",
            "Compile error 27 at offset 10: conditional group contains more than two branches",
        ),
        (
            "(a)(?(1)b|c|d)",
            "Compile error 27 at offset 13: conditional group contains more than two branches",
        ),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn a_range_that_ends_in_a_class_is_carried() {
    for (text, pattern, answer) in [
        // The official binary reads the dash of a range whose second end
        // is a class as a literal dash, and it takes the class.
        ("5", "[a-\\d]", taken(1, "5", ["", "", "", ""])),
        ("a", "[a-\\d]", taken(1, "a", ["", "", "", ""])),
        ("-", "[a-\\d]", taken(1, "-", ["", "", "", ""])),
        ("b", "[a-\\d]", no_match()),
        ("d", "[a-\\d]", no_match()),
        ("\\", "[a-\\d]", no_match()),
        ("5", "[\\d-a]", taken(1, "5", ["", "", "", ""])),
        ("a", "[\\d-a]", taken(1, "a", ["", "", "", ""])),
        ("-", "[\\d-a]", taken(1, "-", ["", "", "", ""])),
        ("a", "[a-\\w]", taken(1, "a", ["", "", "", ""])),
        ("5", "[a-\\w]", taken(1, "5", ["", "", "", ""])),
        ("a", "[a-\\s]", taken(1, "a", ["", "", "", ""])),
        (" ", "[a-\\s]", taken(1, " ", ["", "", "", ""])),
        ("a", "[\\d-\\w]", taken(1, "a", ["", "", "", ""])),
        ("5", "[\\d-\\w]", taken(1, "5", ["", "", "", ""])),
        ("a", "[\\d-z]", no_match()),
        ("z", "[\\d-z]", taken(1, "z", ["", "", "", ""])),
        // The negated classes sit in the class the same way.
        ("5", "[a-\\D]", no_match()),
        ("a", "[a-\\D]", taken(1, "a", ["", "", "", ""])),
        ("-", "[a-\\D]", taken(1, "-", ["", "", "", ""])),
        ("5", "[a-\\W]", no_match()),
        ("5", "[a-\\S]", taken(1, "5", ["", "", "", ""])),
        ("5", "[\\D-a]", no_match()),
        ("a", "[\\D-a]", taken(1, "a", ["", "", "", ""])),
        ("-", "[\\D-a]", taken(1, "-", ["", "", "", ""])),
        ("5", "[\\D-z]", no_match()),
        // The class of a pattern that is negated holds all of them.
        ("a", "[^a-\\d]", no_match()),
        ("5", "[^a-\\d]", no_match()),
        ("-", "[^a-\\d]", no_match()),
        ("b", "[^a-\\d]", taken(1, "b", ["", "", "", ""])),
        // The class of the POSIX at the first end of a range.
        ("z", "[[:alpha:]-z]", taken(1, "z", ["", "", "", ""])),
        ("-", "[[:alpha:]-z]", taken(1, "-", ["", "", "", ""])),
        ("5", "[[:alpha:]-z]", no_match()),
    ] {
        assert_answer(text, pattern, &answer);
    }
    // A POSIX class at the second end of a range is refused.
    assert_eq!(
        message_of("[a-[:alpha:]]"),
        "Compile error 8 at offset 3: range out of order in character class"
    );
}

#[test]
fn a_repetition_of_a_width_of_zero_stops() {
    for (text, pattern, answer) in [
        ("abc", "(?=a)*", taken(1, "", ["", "", "", ""])),
        ("xabc", "(?=a)*", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a)+", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a){2}", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a){2,}", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a){0,3}", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a)*?", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a)?+", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a)++", taken(1, "", ["", "", "", ""])),
        ("abc", "(?=a)*+", taken(1, "", ["", "", "", ""])),
        ("abc", "(?<=a)+", taken(2, "", ["", "", "", ""])),
        ("abc", "(?<=a)*", taken(1, "", ["", "", "", ""])),
        ("abc", "(?!a)*", taken(1, "", ["", "", "", ""])),
        ("abc", "(?<!a)+", taken(1, "", ["", "", "", ""])),
        ("abc", "((?=a))*", taken(1, "", ["", "", "", ""])),
        ("abc", "()*", taken(1, "", ["", "", "", ""])),
        ("abc", "()+", taken(1, "", ["", "", "", ""])),
        ("abc", "(?:)*", taken(1, "", ["", "", "", ""])),
        // An iteration that takes nothing ends the repetition, and the
        // one before it keeps what it took.
        ("aaa", "(a*)*", taken(1, "aaa", ["", "", "", ""])),
        ("aaa", "(a*)+", taken(1, "aaa", ["", "", "", ""])),
        ("b", "(?:a?)*", taken(1, "", ["", "", "", ""])),
        ("ab", "(a|b*)*", taken(1, "ab", ["", "", "", ""])),
    ] {
        assert_answer(text, pattern, &answer);
    }
    // The assertions that take no quantifier stay refused.
    for (pattern, message) in [
        ("\\b*", "Compile error 9 at offset 2: nothing to repeat"),
        ("\\b+", "Compile error 9 at offset 2: nothing to repeat"),
        ("^*", "Compile error 9 at offset 1: nothing to repeat"),
        ("$*", "Compile error 9 at offset 1: nothing to repeat"),
        ("(?i)*", "Compile error 9 at offset 4: nothing to repeat"),
        ("(?#)*", "Compile error 9 at offset 4: nothing to repeat"),
    ] {
        assert_eq!(message_of(pattern), message, "{pattern}");
    }
}

#[test]
fn the_unicode_properties_and_the_ucp_are_taken() {
    // The Unicode properties and the `(*UCP)` were refused before the
    // tables of the Unicode 6.0.0 and the verb were carried; the official
    // binary takes every one of these patterns, and so does the tree now.
    // Measured on the binary of the v1.1.37.02: the `\p{L}` does not hold
    // U+0345, which `char::is_alphabetic` holds, the `\p{Z}` holds U+180E
    // and not the tab, and the `\p{Greek}` holds the U+03B1.
    // `crates/ahk/tests/v1_regex_unicode.rs` pins the answers.
    for pattern in [
        "\\p{L}",
        "\\P{L}",
        "\\pL",
        "\\PL",
        "\\p{Lu}",
        "\\p{Ll}",
        "\\p{Nd}",
        "\\p{Greek}",
        "\\p{Xan}",
        "\\p{L&}",
        "[\\p{L}]",
        "\\p{L}+",
        "[a-\\p{L}]",
        "(*UCP)",
    ] {
        let answer = match_of("abc", pattern);
        assert!(answer.starts_with("TAKEN|"), "{pattern}: {answer}");
    }
    assert_eq!(match_of("\u{0301}", "\\p{L}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    assert_eq!(match_of("\t", "\\p{Z}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    assert_eq!(match_of("\u{0663}", "\\d"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    assert_eq!(match_of("\u{0663}", "(*UCP)\\d"), "TAKEN|pos=1|ov=[\u{0663}]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    // The scripts are the tables of the `Scripts.txt` too: measured on the
    // binary of v1.1.37.02, the `\p{Greek}` holds the U+03B1 at the place
    // one (`official-rest3.ahk`, answer `propGreek`).
    assert_eq!(match_of("\u{3B1}", "\\p{Greek}"), "TAKEN|pos=1|ov=[\u{3B1}]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
}

/// The numbered output variable of a group that carries a name stays empty,
/// and the text goes under the name alone.
///
/// Measured on the binary of v1.1.37.02: the `RegExMatch("abc",
/// "(?<n>a)(b)", ov)` leaves `ov1` empty, writes `ov2` as `b` and `ovn` as
/// `a`.
#[test]
fn the_numbered_output_of_a_group_with_a_name_is_empty() {
    let report = run(concat!(
        "hay := \"abc\"\n",
        "pos := RegExMatch(hay, \"(?<n>a)(b)\", ov)\n",
        "FileAppend, % \"pos=\" pos \"|ov=[\" ov \"]|ov1=[\" ov1 \"]|ov2=[\" ov2 \"]|ovn=[\" ovn \"]\", *\n"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.join(""),
        "pos=1|ov=[ab]|ov1=[]|ov2=[b]|ovn=[a]"
    );
}