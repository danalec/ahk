//! The rest of what was measured on the `RegExMatch` of the v1 and was not
//! carried: the lookbehind whose body is not of one length, the classes of
//! the word characters and of the white space outside the ASCII, the escape
//! `\v`, and the boundaries with a text outside the ASCII.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02 (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as
//! `/ErrorStdOut --headless`): the answer of the probe is written to a file
//! and read back. The probe of each case is the `RegExMatch` of the v1
//! inside a `try`:
//!
//! ```ahk
//! hay := "aac"
//! pos := RegExMatch(hay, "(?<=a+)c", ov)
//! FileAppend, % "TAKEN|pos=" pos "|ov=[" ov "]`n", *
//! ```
//!
//! The offsets of the messages count the units of the UTF-16 text of the
//! pattern, the way the official binary hands the pattern to PCRE.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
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
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}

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
/// place of the match, the text of it and the text of the first two
/// groups, or the message of the error when the pattern does not compile.
fn match_of(text: &str, pattern: &str) -> String {
    let report = run(&format!(
        "hay := {}\n\
         p := {}\n\
         answer := \"\"\n\
         try {{\n\
         \x20   pos := RegExMatch(hay, p, ov)\n\
         \x20   answer := \"TAKEN|pos=\" pos \"|ov=[\" ov \"]|ov1=[\" ov1 \"]|ov2=[\" ov2 \"]\"\n\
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

/// The message of the lookbehind that is not of one length, at an offset.
fn the_message_of_the_length(offset: usize) -> String {
    format!("Compile error 25 at offset {offset}: lookbehind assertion is not fixed length")
}

// -- the lookbehind whose body is not of one length ---------------------------

/// The official binary takes a lookbehind only when every way through the
/// body of each of its branches is of one length, and the message is
/// answered where the branch that is not of one length ends: at the bar
/// that follows it, or at the parenthesis that closes the lookbehind.
///
/// Measured on the binary of v1.1.37.02: the `(?<=a+)c` of the text `aac`
/// is refused with `Compile error 25 at offset 6: lookbehind assertion is
/// not fixed length`, where the parenthesis that closes the lookbehind
/// sits at the offset 6.
#[test]
fn a_lookbehind_whose_branch_is_not_of_one_length_is_refused() {
    for (text, pattern, offset) in [
        ("aac", "(?<=a+)c", 6),
        ("abc", "(?<=ab?)c", 7),
        ("aac", "(?<=a*)c", 6),
        ("ac", "(?<=a?)c", 6),
        ("aac", "(?<!a+)c", 6),
        ("aaac", "(?<=a{2,3})c", 10),
        ("aaac", "(?<=a{2,})c", 9),
        // A group whose branches are not of the same length makes the
        // branch of the lookbehind that holds it variable.
        ("abcd", "(?<=a(?:bc|b))d", 13),
        ("abd", "(?<=(?:ab|c))d", 12),
        ("abc", "(?<!(?:ab|c))c", 12),
        // A backreference and a newline sequence are not of one length.
        ("aac", "(a)(?<=\\1)c", 9),
        ("a\r\nc", "(?<=\\R)c", 6),
        ("a\r\nc", "(?<=(?:\\R))c", 10),
        ("aac", "(?<=(?>a+))c", 10),
        // The lazy and the possessive quantifiers are not of one length
        // either.
        ("aac", "(?<=a+?)c", 7),
        ("aac", "(?<=a++)c", 7),
        ("abc", "(?<=(?:ab)+?)c", 12),
        ("abc", "(?<=(?:ab)++)c", 12),
        // The first lookbehind that is not of one length is the one of the
        // message, and a lookbehind that sits inside another one is read
        // before it.
        ("aac", "(?<=a+)(?<=a)c", 6),
        ("aac", "(?<=a+)cx", 6),
        ("aac", "(?<=a+)c|x", 6),
        ("aac", "x|(?<=a+)c", 8),
        ("aac", "(?<=(?<=a+)a)c", 10),
        ("aac", "(?<=(?<=a+)a)c", 10),
        ("aac", "(?<=(?<=a+)a(?<=a+))c", 10),
        ("aac", "(?<=a(?<=a+)a)c", 11),
        ("aac", "(?<=a(?<=a+)a(?<=a+))c", 11),
        ("aac", "(?<=(?:(?<=a+))a)c", 13),
        ("aac", "(?<=(?<=a+)(?<=a+))c", 10),
        ("aac", "(?<=(?<=a+)|b)c", 10),
        ("aac", "(?<=b|(?<=a+))c", 12),
        ("aac", "(?<=(?<=a+))c", 10),
        ("aac", "(?<!a+)(?<!b+)c", 6),
        ("aac", "(?(DEFINE)(?<n>a+))(?<=a+)c", 25),
        ("aac", "(?<=(*MARK:m)a+)c", 15),
        ("aac", "(?<=^a+)c", 7),
        ("aac", "(?<=a+$)c", 7),
        ("aac", "(?<=\\ba+)c", 8),
        ("aac", "(?<=[a]+)c", 8),
        ("aac", "(?<=.+)c", 6),
        ("aac", "(?<=[[:alpha:]]+)c", 16),
        ("aac", "(?<=a{2}b*)c", 10),
        // The branches of a lookbehind may be of different lengths, and the
        // message of the one that is variable sits where that branch ends.
        ("aac", "(?<=a+|b+)c", 6),
        ("xaac", "(?<=x|a+|b+)c", 8),
        ("xyaac", "(?<=x|y|a+)c", 10),
        ("aac", "(?<=a+|x|y)c", 6),
        ("xyaac", "(?<=x|y|a+|z)c", 10),
        ("aac", "(?<=x|(?:a+)|b)c", 12),
        // A count of zero on a group is not of one length, where it is on
        // a character.
        ("c", "(?<=(?:a){0})c", 12),
        ("c", "(?<=(?:a){0,0})c", 14),
        ("c", "(?<=(?:a|b){0})c", 14),
        ("c", "(?<=(a){0})c", 10),
        ("c", "(?<=(?:(?:a)){0})c", 16),
        ("ac", "(?<=(?:b){0}a)c", 13),
        ("ac", "(?<=(?=a)(?:b){0}a)c", 18),
        ("ac", "(?<=(?:b){0}a*)c", 14),
        // The backreferences that are spelled with `\g`.
        ("aac", "(a)(?<=\\g{1})c", 12),
        ("aac", "(a)(?<=\\g1)c", 10),
        ("aac", "(a)(?<=\\g{-1})c", 13),
        ("aac", "(?<=\\g{1})c", 9),
        // A named backreference whose name is in the pattern.
        ("ac", "(?<=\\k<n>)c(?<n>a)", 9),
        ("ac", "(?<n>a)(?<=\\k<n>)c", 16),
        ("aac", "(?<n>a+)(?<=\\k<n>)c", 17),
        ("aac", "(?<n>a)(?<=(a|\\k<n>))c", 20),
        ("abc", "(?<n>a)(?<!\\k<n>)c", 16),
        ("aac", "(?<n>a+)(?<!\\k<n>)c", 17),
        // A backreference to a group that is not there is still read as a
        // backreference by the lookbehind, and the message of the length
        // comes before the one of the reference.
        ("ac", "(?<=\\1)c", 6),
        ("ac", "(?<=\\1)c(a)", 6),
        ("aac", "(?<=a+\\1)c", 8),
        ("aac", "(?<=a+)\\1", 6),
        ("aac", "\\1(?<=a+)c", 8),
        // The message of the length comes before the ones that are answered
        // when the whole pattern was read.
        ("aac", "(?<=a+)(?(1)a|b|c)", 6),
        ("aac", "(?<=a+)c)", 6),
        // The offsets count the units of the UTF-16 text of the pattern.
        ("aac", "(?<=\u{e9}+)c", 6),
        ("aac", "(?<=\u{1F600}+)c", 7),
    ] {
        assert_refused(text, pattern, &the_message_of_the_length(offset));
    }
}

/// The lookbehind whose every branch is of one length is taken, and the
/// branches of the body may be of different lengths from one another.
///
/// Measured on the binary of v1.1.37.02: the `(?<=ab|c)d` of the text `abd`
/// finds the `d` at the place 3 and the same pattern on the text `cd` finds
/// it at the place 2, and the `(?<=(?:a){0})c` is refused where the
/// `(?<=a{0})c` is taken.
#[test]
fn a_lookbehind_whose_every_branch_is_of_one_length_is_taken() {
    for (text, pattern, place, whole) in [
        ("ac", "(?<=a)c", 2, "c"),
        ("abc", "(?<=ab)c", 3, "c"),
        ("abd", "(?<=ab|c)d", 3, "d"),
        ("cd", "(?<=ab|c)d", 2, "d"),
        ("abd", "(?<=ab|cd)d", 3, "d"),
        ("abd", "(?<=a|b|cd)d", 3, "d"),
        ("aac", "(?<=a{2})c", 3, "c"),
        ("abd", "(?<=a(?:b|c))d", 3, "d"),
        ("abc", "(?<=(?>ab))c", 3, "c"),
        ("abc", "(?<=(?=ab)ab)c", 3, "c"),
        ("abc", "(?<=(?=a+)ab)c", 3, "c"),
        ("c", "(?<=)c", 1, "c"),
        ("ac", "(?<=|a)c", 2, "c"),
        ("ac", "(?<=a|)c", 2, "c"),
        ("c", "(?<=|a)c", 1, "c"),
        ("ac", "(?<=(?#c)a)c", 2, "c"),
        ("Ac", "(?<=(?i)a)c", 2, "c"),
        ("Ac", "(?<=(?i:a))c", 2, "c"),
        ("abc", "(?<=\\Qab\\E)c", 3, "c"),
        ("abc", "(?<=\\x{61}b)c", 3, "c"),
        ("a\nc", "(?<=(?s).)c", 3, "c"),
        ("ababc", "(?<=(?:ab){2})c", 5, "c"),
        ("aac", "(?<=(?:a){2,2})c", 3, "c"),
        ("ac", "(?<=(?:a){1})c", 2, "c"),
        ("aabbc", "(?<=a{2}b{2})c", 5, "c"),
        ("abc", "(?<=(ab){1})c", 3, "c"),
        ("abc", "(?<=(?:[ab]){2})c", 3, "c"),
        ("c", "(?<=a{0})c", 1, "c"),
        ("bc", "(?<=a{0}b)c", 2, "c"),
        ("c", "(?<=a{0,0})c", 1, "c"),
        ("c", "(?<=[a]{0})c", 1, "c"),
        ("c", "(?<=\\d{0})c", 1, "c"),
        ("c", "(?<=\\d{0,0})c", 1, "c"),
        // The verbs of the body take no width.
        ("ac", "(?<=(*PRUNE)a)c", 2, "c"),
        ("ac", "(?<=(*ACCEPT))c", 2, "c"),
        ("ac", "(?<=(*ACCEPT)a)c", 2, "c"),
        ("ac", "(?<=(*COMMIT)a)c", 2, "c"),
        ("ac", "(?<=(*MARK:m)a)c", 2, "c"),
        ("ac", "(?<=(*SKIP)a)c", 2, "c"),
        ("ac", "(?<=a(*THEN))c", 2, "c"),
        ("ac", "(?<=(*PRUNE))c", 2, "c"),
        ("ac", "(?<=())c", 2, "c"),
        ("ac", "(?<=(?(DEFINE)a))c", 2, "c"),
        ("ac", "(?<=(?C1)a)c", 2, "c"),
        ("ac", "(?<=(?#x))c", 2, "c"),
        ("\nc", "(?<=\\v)c", 2, "c"),
        ("ac", "(?<=\\p{Any})c", 2, "c"),
        ("abc", "(?<=(?(?=a)ab|cd))c", 3, "c"),
        // The calls of a group whose body is of one length.
        ("aac", "(a)(?<=(?1))c", 2, "ac"),
        ("aac", "(?<n>a)(?<=(?&n))c", 2, "ac"),
        // The patterns that are taken and that do not match.
        ("aac", "(?<=\\12)c", 0, ""),
        ("aac", "(?<=\\08)c", 0, ""),
        ("ac", "(?<=\\0)c", 0, ""),
        ("aac", "(?<=\\x)c", 0, ""),
        ("ac", "(?<=\\x{zz})c", 0, ""),
        ("ac", "(?<=\\P{Any})c", 0, ""),
        ("ac", "(?<=^)c", 0, ""),
        ("ac", "(?<=$)c", 0, ""),
        ("ac", "(?<=\\b)c", 0, ""),
        ("abc", "(?<=(?<=a)ab)c", 0, ""),
        ("ac", "(?<=(*FAIL)a)c", 0, ""),
        ("ac", "(?<=(?1))c(a)", 0, ""),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
}

/// A call of a group that is not in the pattern is refused with the message
/// of the reference, and that message comes before the one of the length of
/// the lookbehind that holds the call.
///
/// Measured on the binary of v1.1.37.02: the `(?<=a+(?1))c` answers
/// `Compile error 15 at offset 9: reference to non-existent subpattern`,
/// where the parenthesis that closes the call sits at the offset 9.
#[test]
fn a_call_of_a_group_that_is_not_there_is_refused_before_the_length() {
    for (text, pattern, offset) in [
        ("ac", "(?<=(?1))c", 7),
        ("ac", "(?<=(?2))c(a+)", 7),
        ("ac", "(?<=(?&n))c", 8),
        ("aac", "(?<=a+(?1))c", 9),
        ("aac", "(?<=(?1)a+)c", 7),
        ("ac", "(?<=\\g<1>)c", 8),
    ] {
        assert_refused(
            text,
            pattern,
            &format!("Compile error 15 at offset {offset}: reference to non-existent subpattern"),
        );
    }
}

/// The width of a call is known only when the whole pattern was read, so the
/// message of a lookbehind whose body is not of one length because of a call
/// carries the end of the pattern.
///
/// Measured on the binary of v1.1.37.02: the `(a+)(?<=(?1))c` answers
/// `Compile error 25 at offset 14: lookbehind assertion is not fixed length`,
/// where the pattern is 14 units long, and the `(a+)(?<=(a+)(?1))c` answers
/// the same message at the offset 16, where the lookbehind is closed.
#[test]
fn the_length_of_a_call_is_answered_at_the_end_of_the_pattern() {
    for (text, pattern, offset) in [
        ("aac", "(a+)(?<=(?1))c", 14),
        ("aac", "(a+)(?<=(?1)a+)c", 16),
        ("aac", "(a+)(?<=(a+)(?1))c", 16),
        ("aac", "(a)(?<=(?1)+)c", 14),
        ("aac", "(a+)(?<=(?1)+)c", 15),
        ("aac", "(a+)(?<=(a|(?1)))c", 18),
        ("aac", "(?<n>a+)(?<=(?&n))c", 19),
        ("aac", "(a+)(?<!(?1))c", 14),
        ("aac", "(ab|c)(?<=(?1))d", 16),
        ("aac", "(?<=(?1))c(a+)", 14),
        // The message of the length comes before the one of a reference
        // that is not in the lookbehind.
        ("aac", "\\2(?<=(?1))c(a+)", 16),
        ("aac", "(?<=(?1))c\\2(a+)", 16),
    ] {
        assert_refused(text, pattern, &the_message_of_the_length(offset));
    }
}

// -- the word characters and the white space ---------------------------------

/// The `\w`, the `\d` and the POSIX classes of the letters are the ones of
/// the ASCII: the official binary does not ask for the properties of the
/// Unicode, so a letter outside the ASCII is not a word character.
///
/// Measured on the binary of v1.1.37.02: the `\w` of the text that holds
/// only the U+0345, the U+05B0, the U+0E31, the U+2160, the U+00B2 or the
/// U+00AA finds nothing, and so do the `\w` of the U+00E9, of the U+00DF,
/// of the U+0131, of the U+212A, of the U+4E2D, of the U+0301, of the
/// U+0660, of the U+00B5 and of the U+2116.
#[test]
fn the_word_characters_are_the_ones_of_the_ascii() {
    for text in [
        "\u{345}", "\u{5B0}", "\u{E31}", "\u{2160}", "\u{B2}", "\u{AA}", "\u{E9}", "\u{DF}",
        "\u{131}", "\u{212A}", "\u{4E2D}", "\u{301}", "\u{660}", "\u{B5}", "\u{2116}", "\u{1F600}",
    ] {
        assert_no_match(text, "\\w");
        assert_no_match(text, "[\\w]");
        assert_no_match(text, "[[:word:]]");
        assert_no_match(text, "[[:alpha:]]");
        assert_no_match(text, "[[:alnum:]]");
        assert_no_match(text, "[[:upper:]]");
        assert_no_match(text, "[[:lower:]]");
        assert_no_match(text, "[[:punct:]]");
        assert_no_match(text, "[[:graph:]]");
        assert_no_match(text, "[[:print:]]");
        assert_no_match(text, "[[:ascii:]]");
    }
    {
        let text = "\u{660}";
        assert_no_match(text, "\\d");
        assert_no_match(text, "[\\d]");
        assert_no_match(text, "[[:digit:]]");
        assert_no_match(text, "[[:xdigit:]]");
    }
    // The ones of the ASCII are taken.
    assert_the_match("a", "\\w", 1, "a");
    assert_the_match("_", "\\w", 1, "_");
    assert_the_match("0", "\\w", 1, "0");
    assert_the_match("Z", "[[:upper:]]", 1, "Z");
    assert_the_match("z", "[[:lower:]]", 1, "z");
    assert_the_match("7", "\\d", 1, "7");
    assert_no_match("-", "\\w");
    // The negations take what the ASCII does not hold.
    assert_the_match("\u{E9}", "\\W", 1, "\u{E9}");
    assert_the_match("\u{345}", "\\W", 1, "\u{345}");
    assert_the_match("\u{E9}", "[^\\w]", 1, "\u{E9}");
    assert_the_match("\u{660}", "\\D", 1, "\u{660}");
    assert_the_match("\u{660}", "[^\\d]", 1, "\u{660}");
}

/// The `\s` of the official binary takes the space, the tab, the line feed,
/// the form feed and the carriage return: it does not take the vertical tab,
/// and it takes nothing outside the ASCII.
///
/// Measured on the binary of v1.1.37.02: the `\s` of the U+000B finds
/// nothing and the `\S` of the U+000B takes it, the `\s` of the U+000C takes
/// it, and the `\s` of the U+00A0, of the U+2003, of the U+0085, of the
/// U+2028, of the U+3000 and of the U+1680 finds nothing. The POSIX class
/// `[:space:]` is not the `\s`: it takes the vertical tab.
#[test]
fn the_white_space_of_the_escape_s_takes_no_vertical_tab() {
    for (text, whole) in [
        (" ", " "),
        ("\t", "\t"),
        ("\n", "\n"),
        ("\u{0C}", "\u{0C}"),
        ("\r", "\r"),
    ] {
        assert_the_match(text, "\\s", 1, whole);
    }
    for text in [
        "\u{0B}", "\u{1C}", "\u{1F}", "\u{08}", "\u{7F}", "\u{A0}", "\u{2003}", "\u{85}",
        "\u{2028}", "\u{2029}", "\u{3000}", "\u{1680}", "\u{180E}",
    ] {
        assert_no_match(text, "\\s");
    }
    assert_the_match("\u{0B}", "\\S", 1, "\u{0B}");
    assert_no_match("\u{0C}", "\\S");
    // The POSIX class `[:space:]` takes the vertical tab and the form feed.
    for (text, whole) in [
        (" ", " "),
        ("\t", "\t"),
        ("\n", "\n"),
        ("\u{0B}", "\u{0B}"),
        ("\u{0C}", "\u{0C}"),
        ("\r", "\r"),
    ] {
        assert_the_match(text, "[[:space:]]", 1, whole);
    }
    for text in [
        "\u{1C}", "\u{1F}", "\u{08}", "\u{7F}", "\u{A0}", "\u{85}", "\u{2003}",
    ] {
        assert_no_match(text, "[[:space:]]");
    }
}

/// The `\v` of the official binary is the vertical white space: the line
/// feed, the vertical tab, the form feed, the carriage return, the U+0085,
/// the U+2028 and the U+2029. It is not the letter `v`, and it sits in a
/// class the way it sits outside one.
///
/// Measured on the binary of v1.1.37.02: the `\v` of the U+000B, of the
/// U+000C, of the U+000A, of the U+000D, of the U+0085, of the U+2028 and of
/// the U+2029 takes them, and the `\v` of the space, of the tab, of the
/// U+00A0, of the U+2003, of the U+3000, of the U+001C, of the U+001F and of
/// the letter `v` finds nothing.
#[test]
fn the_escape_v_is_the_vertical_white_space() {
    for (text, whole) in [
        ("\n", "\n"),
        ("\u{0B}", "\u{0B}"),
        ("\u{0C}", "\u{0C}"),
        ("\r", "\r"),
        ("\u{85}", "\u{85}"),
        ("\u{2028}", "\u{2028}"),
        ("\u{2029}", "\u{2029}"),
    ] {
        assert_the_match(text, "\\v", 1, whole);
        assert_the_match(text, "[\\v]", 1, whole);
        assert_no_match(text, "\\V");
    }
    for text in [
        " ", "\t", "\u{A0}", "\u{2003}", "\u{3000}", "\u{1C}", "\u{1F}", "v", "V",
    ] {
        assert_no_match(text, "\\v");
        assert_no_match(text, "[\\v]");
    }
    assert_the_match("a", "[^\\v]", 1, "a");
    assert_the_match("a", "\\V", 1, "a");
}

// -- the boundaries ----------------------------------------------------------

/// A boundary is asked of the word characters of the ASCII, so a letter
/// outside the ASCII is not a word character for the `\b` and for the `\B`
/// either.
///
/// Measured on the binary of v1.1.37.02: the `\bé` of the text `aé` finds
/// the `é` at the place 2, where the boundary sits between the `a` and the
/// `é`; the `\ba` of the text `éa` finds the `a` at the place 2; the `\bé`
/// of the text `éa` finds nothing, because no boundary sits in front of a
/// letter that is not a word character of the ASCII.
#[test]
fn the_boundaries_ask_the_word_characters_of_the_ascii() {
    for (text, pattern, place, whole) in [
        ("a\u{e9}", "\\b\u{e9}", 2, "\u{e9}"),
        ("\u{e9}a", "\\ba", 2, "a"),
        ("\u{e9} a", "\\ba", 3, "a"),
        ("a\u{e9}b", "\\b\u{e9}", 2, "\u{e9}"),
        ("a\u{e9}b", "\\bb", 3, "b"),
        ("a\u{e9}", "a\\b", 1, "a"),
        ("\u{345}a", "\\ba", 2, "a"),
        ("\u{4E2D}\u{6587}a", "\\ba", 3, "a"),
        ("\u{660}a", "\\ba", 2, "a"),
        ("_\u{e9}", "\\b\u{e9}", 2, "\u{e9}"),
        ("\u{e9} a", "\\ba", 3, "a"),
    ] {
        assert_the_match(text, pattern, place, whole);
    }
    for (text, pattern) in [
        ("\u{e9}a", "\\b\u{e9}"),
        ("a\u{e9}", "\\B\u{e9}"),
        ("\u{e9}a", "\\Ba"),
        ("a\u{e9}b", "\\B\u{e9}"),
        ("a\u{e9}b", "\\Bb"),
        ("\u{e9}", "\\b"),
        ("\u{345}", "\\b"),
        ("\u{4E2D}", "\\b"),
    ] {
        assert_no_match(text, pattern);
    }
}
