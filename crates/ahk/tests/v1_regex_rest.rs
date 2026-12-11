//! The verbs `(*COMMIT)` and `(*THEN)` of the `RegExMatch` of the v1, and
//! the range that ends in a class.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02, and the same probe on the v2.0.33 and on the 2.1-alpha.39
//! answers the same: the answers are the ones of PCRE, and they are the same
//! in every dialect. The probe of each case is the `RegExMatch` of the v1
//! inside a `try`:
//!
//! ```ahk
//! hay := "aab"
//! pos := RegExMatch(hay, "a(*COMMIT)b", ov)
//! FileAppend, % "TAKEN|pos=" pos "|ov=[" ov "]`n", *
//! ```
//!
//! The `(*COMMIT)` of the official binary ends the whole search when what
//! comes after the verb does not match, and the matcher of PCRE skips the
//! places of the text that cannot start a match, so a place where the verb
//! fails is not always tried at all. The `(*THEN)` goes on with the next
//! alternative of the innermost group that holds more than one alternative
//! when the verb is in the alternative that is running.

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

/// The answer of a match whose place and text are the ones that were
/// measured on the official binary.
fn assert_the_match(text: &str, pattern: &str, place: usize, whole: &str) {
    let answer = match_of(text, pattern);
    let expected = format!("TAKEN|pos={place}|ov=[{whole}]|");
    assert!(
        answer.starts_with(&expected),
        "{pattern} on {text:?}: {answer}"
    );
}

/// The answer of a pattern that the official binary took and that did not
/// match: the place is the zero and the text is empty.
fn assert_no_match(text: &str, pattern: &str) {
    assert_the_match(text, pattern, 0, "");
}

/// The message of the error that the official binary throws for a pattern.
fn assert_refused(text: &str, pattern: &str, message: &str) {
    assert_eq!(
        match_of(text, pattern),
        format!("REFUSED|{message}"),
        "{pattern} on {text:?}"
    );
}

// -- the verb `(*COMMIT)` ----------------------------------------------------------

/// The `(*COMMIT)` ends the whole search when what comes after the verb
/// does not match: the official binary does not try another place of the
/// text, and it does not try the alternative of a group that holds the verb
/// either.
///
/// Measured on the binary of v1.1.37.02: the `a(*COMMIT)b` of the text
/// `aab` finds nothing, where the pattern without the verb finds the `ab`
/// at the place 2.
#[test]
fn the_verb_commit_ends_the_search_when_what_follows_it_does_not_match() {
    for (text, pattern) in [
        ("aab", "a(*COMMIT)b"),
        ("aab", "(a(*COMMIT)b|ab)"),
        ("aab", "a(*COMMIT)b|ab"),
        ("aab", "(?:a(*COMMIT)b)"),
        ("aab", "a(*COMMIT)b|c"),
        ("aab", "a(*COMMIT)b|ab|c"),
        ("aab", "a(?:(*COMMIT)b)"),
        ("aab", "(a)(*COMMIT)b"),
        ("aab", "a(*COMMIT)(b)"),
        ("aab", "a(*COMMIT)(*PRUNE)b"),
        ("aab", "a(*PRUNE)(*COMMIT)b"),
        ("aab", "a(*MARK:x)(*COMMIT)b"),
        ("aab", "(a(*COMMIT)b)|(?1)"),
        ("aab", "(a(*COMMIT)b)(?1)|ab"),
        ("aab", "(?>a(*COMMIT)b)|ab"),
        ("aab", "(?>a(*COMMIT)b)ab"),
        ("aab", "(?=a(*COMMIT)b)ab"),
        ("aab", "(?!a(*COMMIT)b)ab"),
        ("aab", "(a(*COMMIT)b)?ab"),
        ("aab", "(a(*COMMIT)b)?c"),
        ("aab", "(?:a(*COMMIT)b)*c"),
        ("aab", "(?:a(*COMMIT)b)+c"),
        ("aab", "(?:a(*COMMIT)b)+ab"),
        ("aab", "a(*COMMIT)b(*COMMIT)c"),
        ("aab", "(?:a(*COMMIT)b)(?:a(*COMMIT)b)"),
        ("ac", "a(*COMMIT)(b|c)x"),
        ("abd", "a(*COMMIT)(bc|b)c"),
        ("aac", "(?<=a(*COMMIT)b)c"),
        ("aacabc", "(?<=a(*COMMIT)b)c"),
        ("aacabc", "(?<=a(*COMMIT)b)"),
        ("aacabc", "(?(?<=a(*COMMIT)b)x|c)"),
        ("ac", "(?(?=a(*COMMIT)b)x|c)"),
        ("ac", "(?(?=a(*COMMIT)b)x|y)"),
        ("ac", "(?(?=a(*COMMIT)b)x|y)c"),
        ("xac", "(x)?(?(1)a(*COMMIT)b|c)"),
        ("xac", "(x)?(?(1)a(*COMMIT)b|c)d"),
        // A failing `(*COMMIT)` inside a positive assertion ends the
        // attempt at once: the alternative of the group that holds the
        // assertion is not tried.
        ("aab", "(?=a(*COMMIT)b)x|ab"),
        ("aab", "(?=a(*COMMIT)b)x|ab|c"),
        ("aab", "(?>a(*COMMIT)b)x|ab"),
        ("aab", "(?=a(*COMMIT)b)(?:x|ab)"),
        ("aab", "(?:(?=a(*COMMIT)b)x|ab)"),
    ] {
        assert_no_match(text, pattern);
    }
}

/// The places of the text that cannot start a match are not tried by the
/// official binary, so a `(*COMMIT)` that fails in one of them does not end
/// the search.
///
/// Measured on the binary of v1.1.37.02: the `(*COMMIT)b` of the text `aab`
/// answers the place 3, because the matcher starts at the first `b`; the
/// `(*NO_START_OPT)(*COMMIT)b` of the same text answers the place 0,
/// because the verb asks the matcher to try every place.
#[test]
fn the_verb_commit_answers_what_the_places_that_are_tried_ask() {
    for (text, pattern, place, whole) in [
        ("aab", "(*COMMIT)b", 3, "b"),
        ("ax", "(*COMMIT)x", 2, "x"),
        ("aab", "(*MARK:x)(*COMMIT)b", 3, "b"),
        ("aab", "(*PRUNE)(*COMMIT)b", 3, "b"),
        ("aab", "(*SKIP)(*COMMIT)b", 3, "b"),
        ("aab", "(*THEN)(*COMMIT)b", 3, "b"),
        ("aab", "(*:x)(*COMMIT)b", 3, "b"),
        ("aab", "(?#c)(*COMMIT)b", 3, "b"),
        ("aab", "(?=)(*COMMIT)b", 3, "b"),
        ("aab", "(?<=)(*COMMIT)b", 3, "b"),
        ("aab", "\\B(*COMMIT)b", 3, "b"),
        ("aab", "(?!a)(*COMMIT)b", 3, "b"),
        ("aab", "(?<=a)(*COMMIT)b", 3, "b"),
        ("aab", "(?:(*COMMIT)b)", 3, "b"),
        ("aab", "((*COMMIT)b)", 3, "b"),
        ("aab", "(?:(?:(*COMMIT)b))", 3, "b"),
        ("aab", "(?:(*COMMIT)b|bc)", 3, "b"),
        ("aab", "(?:(*COMMIT)b|b)", 3, "b"),
        ("aab", "(?:bc|(*COMMIT)b)", 3, "b"),
        ("aab", "(*COMMIT)[b]", 3, "b"),
        ("aab", "(*COMMIT)\\x62", 3, "b"),
        ("aab", "(*COMMIT)b{1}", 3, "b"),
        ("aab", "(*COMMIT)(b)", 3, "b"),
        ("aab", "(*COMMIT)b+", 3, "b"),
        ("aab", "(*COMMIT)(?:b)", 3, "b"),
        ("aab", "(*COMMIT)(?:b|[b])", 3, "b"),
        ("aab", "(*COMMIT)(?:[b]|b)", 3, "b"),
        ("aab", "(*COMMIT)(?:b|bc)", 3, "b"),
        ("aab", "(*COMMIT)(?:bb|b)", 3, "b"),
        ("aab", "(?i)(*COMMIT)b", 3, "b"),
        ("aaB", "(?i)(*COMMIT)b", 3, "B"),
        ("aaB", "(*COMMIT)(?i:b)", 3, "B"),
        ("xab", "a(*COMMIT)b", 2, "ab"),
        ("aab", "a*(*COMMIT)b", 1, "aab"),
        ("aab", "(*COMMIT)b?", 1, ""),
        ("aab", "(*COMMIT)b*", 1, ""),
        ("aab", "(*COMMIT)(?:b)?", 1, ""),
        ("aab", "(*PRUNE)b", 3, "b"),
        ("ax", "(*PRUNE)x", 2, "x"),
        ("aab", "a(*PRUNE)b", 2, "ab"),
        ("aab", "a(*SKIP)b", 2, "ab"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
}

/// The places of the text that the official binary does try, and where the
/// verb fails, end the search: a pattern whose first character is not known
/// tries every place.
#[test]
fn the_verb_commit_ends_the_search_where_the_pattern_may_start_with_anything() {
    for (text, pattern) in [
        ("aab", "(*NO_START_OPT)(*COMMIT)b"),
        ("aab", "(*COMMIT)ab"),
        ("aab", "(?:(*COMMIT)b|x)"),
        ("aab", "x|(*COMMIT)b"),
        ("aab", "(*COMMIT)b|(*COMMIT)c"),
        ("aab", "(?:(*COMMIT))*b"),
        ("aab", "(?:(*COMMIT))b"),
        ("aab", "(?:)(*COMMIT)b"),
        ("aab", "(?>)(*COMMIT)b"),
        ("aab", "()(*COMMIT)b"),
        ("aab", "(?=a)(*COMMIT)b"),
        ("aab", "(?!)(*COMMIT)b"),
        ("aab", "^(*COMMIT)b"),
        ("aab", "$(*COMMIT)b"),
        ("aab", "\\b(*COMMIT)b"),
        ("aab", "(?:a|)(*COMMIT)b"),
        ("aab", "a?(*COMMIT)b"),
        ("aab", "(?:a)?(*COMMIT)b"),
        ("aab", "(*COMMIT)[bc]"),
        ("aab", "(*COMMIT)(?:b|B)"),
        ("aab", "(?i)(*COMMIT)(?:b|B)"),
        ("aab", "(*COMMIT)(b|B)"),
        ("aab", "(*COMMIT)b|B"),
        ("aa1", "(*COMMIT)\\d"),
        ("aa1", "(*COMMIT)[0-9]"),
        ("aab", "(*COMMIT)b."),
        ("aab", "(?:(*COMMIT)b)*"),
        ("aab", "(?:(*COMMIT)b)+"),
        ("aab", "(?:(*COMMIT)b)+x"),
        ("aaB", "(*COMMIT)b"),
    ] {
        assert_no_match(text, pattern);
    }
}

/// The alternatives that come after the verb are tried: the `(*COMMIT)`
/// gives up only what was chosen before it.
#[test]
fn the_verb_commit_keeps_the_alternatives_that_follow_it() {
    for (text, pattern, place, whole) in [
        ("abd", "a(*COMMIT)(bc|b)", 1, "ab"),
        ("abd", "a(*COMMIT)(b|bc)", 1, "ab"),
        ("abd", "a(*COMMIT)(?:bc|b)", 1, "ab"),
        ("abd", "(?>a(*COMMIT)(bc|b))", 1, "ab"),
        ("abd", "a(*COMMIT)(b|bc)(d|c)", 1, "abd"),
        ("abd", "a(*COMMIT)(bc|b)*", 1, "ab"),
        ("ac", "a(*COMMIT)(b|c)", 1, "ac"),
        ("ac", "a(*COMMIT)(bc|c)", 1, "ac"),
        ("ac", "a(*PRUNE)(bc|c)", 1, "ac"),
        ("abc", "a(*COMMIT)b|c", 1, "ab"),
        ("abc", "a(*PRUNE)b|c", 1, "ab"),
        ("abc", "a(*SKIP)b|c", 1, "ab"),
        ("ab", "a(*COMMIT)b|c", 1, "ab"),
        ("ab", "a(*COMMIT)b|x", 1, "ab"),
        ("ab", "a(*COMMIT)b", 1, "ab"),
        ("ab", "a(?:(*COMMIT)b)", 1, "ab"),
        ("ab", "(a)(*COMMIT)(b)", 1, "ab"),
        ("aab", "a(*COMMIT)", 1, "a"),
        ("aab", "a(*COMMIT)b?", 1, "a"),
        ("aab", "a(*COMMIT)b*", 1, "a"),
        ("aab", "a+(*COMMIT)b", 1, "aab"),
        ("aab", "a+(*PRUNE)b", 1, "aab"),
        ("aab", "a(*COMMIT)ab", 1, "aab"),
        ("aab", "a(*COMMIT)ab|ab", 1, "aab"),
        ("ab", "(?=a(*COMMIT))ab", 1, "ab"),
        ("ab", "(?=a(*COMMIT)b)", 1, ""),
        ("ab", "(?>a(*COMMIT))b", 1, "ab"),
        ("ab", "(?<=a(*COMMIT))b", 2, "b"),
        ("ax", "(*COMMIT)", 1, ""),
        ("abc", "(*COMMIT)b", 2, "b"),
        ("ab", "(*COMMIT)a", 1, "a"),
        ("abc", "(a(*SKIP)b)|c", 1, "ab"),
        ("aab", "a(*SKIP:x)b", 2, "ab"),
        ("aab", "a(*SKIP:)b", 2, "ab"),
        ("ac", "a(*SKIP:x)b|ac", 1, "ac"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
    // The verb takes no quantifier: the official binary refuses it the way
    // it refuses a quantifier that has nothing before it.
    assert_refused(
        "ab",
        "a(*COMMIT)*b",
        "Compile error 9 at offset 10: nothing to repeat",
    );
    assert_refused(
        "ab",
        "a(*COMMIT)?b",
        "Compile error 9 at offset 10: nothing to repeat",
    );
}

/// A `(*COMMIT)` that fails inside an assertion does not end the search
/// when the assertion is a negative one: the official binary answers that
/// the assertion holds.
///
/// Measured on the binary of v1.1.37.02: the `(?!a(*COMMIT)b)c` of the text
/// `ac` answers the place 2, where a `(*COMMIT)` that ended the search
/// would answer the place 0.
#[test]
fn the_verb_commit_inside_a_negative_assertion_does_not_end_the_search() {
    for (text, pattern, place, whole) in [
        ("ac", "(?!a(*COMMIT)b)c", 2, "c"),
        ("ac", "(?!(a(*COMMIT)b))c", 2, "c"),
        ("ac", "(?<!a(*COMMIT)b)c", 2, "c"),
        ("ac", "(?!a(*COMMIT)b)", 1, ""),
        ("ac", "(?!a(*PRUNE)b)c", 2, "c"),
        ("ac", "(?(?!a(*COMMIT)b)c|x)", 2, "c"),
        ("ac", "(?(?<!a(*COMMIT)b)c|x)", 2, "c"),
        ("aacabc", "(?<!a(*COMMIT)b)c", 3, "c"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
    // A lookbehind whose body is wider than the text behind the place is
    // not tried at all by the official binary, so the verb inside it does
    // not end the search there.
    assert_the_match("ac", "(?(?<=a(*COMMIT)b)x|c)", 2, "c");
    assert_the_match("abc", "(?<=a(*COMMIT)b)c", 3, "c");
    assert_no_match("ab", "(?=a(*COMMIT))b");
    assert_no_match("ab", "(?=a(*COMMIT))bx");
    assert_no_match("xb", "a(*COMMIT)b");
    assert_no_match("ac", "a(*COMMIT)b|ac");
    assert_no_match("abc", "(a|ab)(*COMMIT)c");
    assert_no_match("abc", "(a|ab)(*PRUNE)c");
    assert_no_match("ac", "a(*SKIP)b|ac");
    assert_no_match("aab", "a+(*SKIP)ab");
}

// -- the verb `(*THEN)` ------------------------------------------------------------

/// The `(*THEN)` answers what the pattern without the verb answers when
/// nothing was chosen before the verb in the alternative that holds it.
///
/// Measured on the binary of v1.1.37.02: the `a(*THEN)b` of the text `aab`
/// answers the place 2, the place of the `ab`, and the
/// `(a(*THEN)b|ab)` of the same text answers the place 2 as well, where
/// the pattern without the verb answers the place 1.
#[test]
fn the_verb_then_answers_what_the_pattern_without_it_answers() {
    for (text, pattern, place, whole) in [
        ("aab", "a(*THEN)b", 2, "ab"),
        ("aab", "(a(*THEN)b|ab)", 2, "ab"),
        ("aab", "a(*THEN)b|ab", 2, "ab"),
        ("aab", "a(*THEN)b|c", 2, "ab"),
        ("aab", "(?:a(*THEN)b|ab)", 2, "ab"),
        ("abc", "a(*THEN)b|c", 1, "ab"),
        ("abc", "(a(*THEN)b|c)", 1, "ab"),
        ("abc", "(a(*THEN)b)", 1, "ab"),
        ("abc", "((a(*THEN)b)|c)", 1, "ab"),
        ("aab", "((a)(*THEN)b|ab)", 2, "ab"),
        ("ab", "(a|b(*THEN))", 1, "a"),
        ("ab", "(a(*THEN)b|b)", 1, "ab"),
        ("aab", "(?=a(*THEN)b)ab", 2, "ab"),
        ("aab", "(?>a(*THEN)b)ab", 0, ""),
        ("aaab", "a(*THEN)b|aab", 2, "aab"),
        ("abc", "(a(*THEN)b|c|d)", 1, "ab"),
        ("aab", "a(*THEN)(b|ab)", 1, "aab"),
        ("ab", "(a(*THEN)b)?c", 0, ""),
        ("aab", "a(*THEN)b?", 1, "a"),
        ("abc", "(*THEN)", 1, ""),
        ("abc", "(*THEN)a", 1, "a"),
        ("abc", "a(*THEN)", 1, "a"),
        ("aab", "a(*THEN:name)b", 2, "ab"),
        ("aab", "(a(*THEN:name)b|ab)", 2, "ab"),
        ("aab", "a(*THEN:)b", 2, "ab"),
        ("abd", "a(*THEN)(?:bc|b)d", 1, "abd"),
        ("abd", "(?:a(*THEN)(?:bc|b)d|x)", 1, "abd"),
        ("abd", "(a(*THEN)(?:bc|b)d|x)", 1, "abd"),
        ("abd", "(a(*THEN)(?:bc|b)d|x|y)", 1, "abd"),
        ("abd", "a(*THEN)(?:bc|b)d|x", 1, "abd"),
        ("abd", "(a(*THEN)b(c|b)d|x)", 0, ""),
        ("abd", "a(*THEN)b?c", 0, ""),
        ("abd", "(a(*THEN)b?c|x)", 0, ""),
        ("aabd", "a+(*THEN)(?:bc|b)d", 1, "aabd"),
        ("aabd", "(a+(*THEN)(?:bc|b)d|x)", 1, "aabd"),
        ("abd", "(?:a(*THEN)b)(?:c|d)", 1, "abd"),
        ("abd", "(?:a(*THEN)b)(?:cd|d)", 1, "abd"),
        ("abd", "(?:a(*THEN)b|ax)(?:cd|d)", 1, "abd"),
        ("aabd", "(?:a(*THEN)(?:bc|b)d)+", 2, "abd"),
        ("abd", "(?:a(*THEN)(?:bc|b)d)*x", 0, ""),
        ("abd", "(?=a(*THEN)(?:bc|b)d)abd", 1, "abd"),
        ("abd", "a(*THEN:name)(?:bc|b)d", 1, "abd"),
        ("abd", "(a(*THEN:name)(?:bc|b)d|x)", 1, "abd"),
        ("abd", "a(*MARK:m)(*THEN)(?:bc|b)d", 1, "abd"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
}

/// The `(*THEN)` goes on with the next alternative of the innermost group
/// that holds more than one alternative when a choice was made before the
/// verb in the alternative that is running.
///
/// Measured on the binary of v1.1.37.02: the `a*(*THEN)ab` of the text
/// `aab` finds nothing, where the pattern without the verb finds the `aab`
/// at the place 1, and the `(?:a*(*THEN)ab|ab)` of the same text answers
/// the place 2 -- the alternative that follows the one that holds the verb.
#[test]
fn the_verb_then_goes_on_with_the_alternative_that_follows() {
    for (text, pattern) in [
        ("aab", "a*(*THEN)ab"),
        ("aab", "(?:a*(*THEN)ab|x)"),
        ("aab", "(?:x|a*(*THEN)ab)"),
        ("aab", "(?:a*(*THEN)ab|x|y)"),
        ("aab", "((a*(*THEN)ab))"),
        ("aab", "((?:a*(*THEN)ab|x))"),
        ("aab", "(?:(?:a*(*THEN)ab|x)|y)"),
        ("aab", "(?:a*(*THEN)ab|x)z"),
        ("aab", "(?:a*(*THEN)ab)*"),
        ("aab", "(?:a*(*THEN)ab)+x"),
        ("aab", "(?=a*(*THEN)ab)x"),
        ("aab", "(?:(?=a*(*THEN)ab)x|y)"),
        ("aab", "(?>a*(*THEN)ab)x"),
        ("aab", "(?:(?>a*(*THEN)ab)x|y)"),
        ("aab", "(a*(*THEN)ab)(?1)"),
        ("aab", "a*(*THEN)b*(*THEN)ab"),
        ("aab", "a*(*MARK:m)(*THEN)ab"),
        ("aab", "a*(*THEN:name)ab"),
        ("aab", "(?:a*(*THEN:name)ab|x)"),
    ] {
        assert_no_match(text, pattern);
    }
    assert_the_match("aab", "(?:a*(*THEN)ab|ab)", 2, "ab");
    assert_the_match("aab", "(?:(*THEN)a*ab|x)", 1, "aab");
}

/// A `(*THEN)` that leaves the body of an atomic group goes on with the
/// alternative of the group that holds the atomic group, and a `(*THEN)`
/// inside an assertion is not let out of it.
///
/// Measured on the binary of v1.1.37.02 on the text `abbcx`: the
/// `(?:(?:a|ab)(?>b(*THEN)cx)|z)` finds nothing, where the pattern without
/// the verb finds the `abbcx` at the place 1, and the
/// `(?:(?:a|ab)(?=b(*THEN)cx)|z)` answers the place 1 with the `ab`.
#[test]
fn the_verb_then_inside_an_atomic_group_and_an_assertion() {
    for (text, pattern) in [
        ("abbcx", "(?:(?:a|ab)(?>b(*THEN)cx)|z)"),
        ("abbcx", "(?:(?:a|ab)(?>b(*THEN)cx)|z)x"),
        ("abbcx", "(?:(?:a|ab)(?>b(*THEN)cx))"),
        ("abbcx", "(?:(?:a|ab)(?>b(*THEN)cx)|z|y)"),
        ("abbcx", "(?:(?:a|ab)(b(*THEN)cx)|z)"),
        ("abbcx", "(?:(?:a|ab)(?1)|z)(b(*THEN)cx)"),
        ("abbcx", "(?:(?:a|ab)(?<=b(*THEN)cx)|z)"),
        ("abbcx", "(?:(?:a|ab)(?>(?>b(*THEN)cx))|z)"),
        ("abbcx", "(?:a|ab)(?>b(*THEN)cx)"),
        ("xabbcx", "(?:(?:a|ab)(?>b(*THEN)cx)|z)"),
    ] {
        assert_no_match(text, pattern);
    }
    assert_the_match("abbcx", "(?:(?:a|ab)(?=b(*THEN)cx)|z)", 1, "ab");
    assert_the_match("abbcx", "(?:(?:a|ab)(?=(?>b(*THEN)cx))|z)", 1, "ab");
}

// -- the range that ends in a class ------------------------------------------------

/// The range that ends in a class is carried: the `[a-\p{Any}]` of the
/// official binary holds every character, and so does the one of the tree.
///
/// Measured on the binary of v1.1.37.02: the `[a-\p{Any}]` holds the `a`,
/// the `b`, the `A`, the `0`, the `é`, the newline and a character outside
/// the BMP, and the `[^a-\p{Any}]` holds nothing.
#[test]
fn the_range_that_ends_in_a_class_holds_every_character() {
    for (text, pattern, place, whole) in [
        ("a", "[a-\\p{Any}]", 1, "a"),
        ("b", "[a-\\p{Any}]", 1, "b"),
        ("A", "[a-\\p{Any}]", 1, "A"),
        ("0", "[a-\\p{Any}]", 1, "0"),
        ("\u{e9}", "[a-\\p{Any}]", 1, "\u{e9}"),
        ("\n", "[a-\\p{Any}]", 1, "\n"),
        ("ab", "[a-\\p{Any}]+", 1, "ab"),
        ("b", "[a-\\p{Any}]+", 1, "b"),
        ("a", "[\\p{Any}-a]", 1, "a"),
        ("b", "[\\p{Any}-a]", 1, "b"),
        ("a", "[a-\\p{Any}b]", 1, "a"),
        ("b", "[a-\\p{Any}b]", 1, "b"),
        ("a", "[a-\\p{Any}]?", 1, "a"),
        ("ab", "[a-\\p{Any}]{2}", 1, "ab"),
        ("a", "\\p{Any}", 1, "a"),
        ("b", "\\p{Any}", 1, "b"),
        ("\n", "\\p{Any}", 1, "\n"),
        ("a", "[\\p{Any}]", 1, "a"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
    assert_no_match("a", "[^a-\\p{Any}]");
    assert_no_match("b", "[^a-\\p{Any}]");
    assert_no_match("a", "[\\P{Any}]");
}

// -- the patterns that ask for the Unicode tables ---------------------------------

/// The patterns that ask for the Unicode tables and for the `(*UCP)` are
/// taken, and they are the ones of the tables of the Unicode 6.0.0.
///
/// Measured on the binary of v1.1.37.02: `(*UCP)\d` holds U+0663 and `\d`
/// does not, `\p{L}` does not hold U+0345, U+05B0, U+0E31 or U+2160 (which
/// `char::is_alphabetic` holds), `\p{Lu}` does not hold U+2160 (which
/// `char::is_uppercase` holds), `\p{Nd}` does not hold U+00B2 or U+2160
/// (which `char::is_numeric` holds), `\p{Xan}` does not hold U+0345,
/// U+05B0 or U+0E31 (which `char::is_alphanumeric` holds), and `\p{Z}`
/// holds U+180E and does not hold the tab (which `char::is_whitespace`
/// holds). The predicates of the core are not the ones of PCRE, and the
/// tables of the module `crate::regex::unicode` are the ones of PCRE.
/// Script names such as `\p{Greek}` are read from the same tables.
#[test]
fn the_patterns_that_ask_for_the_unicode_tables_are_taken() {
    for pattern in [
        "(*UCP)",
        "(*UCP)\\d",
        "(*UCP)\\w",
        "(*UCP)\\s",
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
    ] {
        let answer = match_of("abc", pattern);
        assert!(answer.starts_with("TAKEN|"), "{pattern}: {answer}");
    }
    assert_eq!(match_of("\u{2160}", "\\p{Lu}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    assert_eq!(match_of("\u{00B2}", "\\p{Nd}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    assert_eq!(match_of("\u{2160}", "\\p{Nd}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    for mark in ["\u{0345}", "\u{05B0}", "\u{0E31}"] {
        assert_eq!(
            match_of(mark, "\\p{Xan}"),
            "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]"
        );
    }
    assert_eq!(
        match_of("\u{180E}", "\\p{Z}"),
        "TAKEN|pos=1|ov=[\u{180E}]|ov1=[]|ov2=[]|ov3=[]|ov4=[]"
    );
    assert_eq!(match_of("\t", "\\p{Z}"), "TAKEN|pos=0|ov=[]|ov1=[]|ov2=[]|ov3=[]|ov4=[]");
    // The scripts are read from the tables too: measured on the binary of
    // v1.1.37.02, the `\p{Greek}` holds the U+03B1 at the place one
    // (`official-rest3.ahk`, answer `propGreek`).
    assert_eq!(
        match_of("\u{3B1}", "\\p{Greek}"),
        "TAKEN|pos=1|ov=[\u{3B1}]|ov1=[]|ov2=[]|ov3=[]|ov4=[]"
    );
}
