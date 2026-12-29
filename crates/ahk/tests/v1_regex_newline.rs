//! The convention of the newline of a pattern of the v1.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02 through `scripts/h5-threads-probes/launcher.py`, by the probes
//! `scripts/v1-regex-rest3-probes/official-rest3g.ahk`, `official-rest3h.ahk`,
//! `official-rest3i.ahk` and `official-rest3k.ahk`; the answers are in the
//! `.txt` files beside them.
//!
//! The v1 hands the pattern to a PCRE whose convention is the pair of the
//! carriage return and of the line feed: the dot refuses the carriage return
//! of a pair, the line feed of a pair is not the one that the dot refuses,
//! and the anchors of many lines sit in front of a pair and behind one. The
//! `m` of the options is the `PCRE_MULTILINE` of that convention, and it does
//! not change the convention itself.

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
/// place of the match and the text of it, or the message of the error when
/// the pattern does not compile.
fn match_of(text: &str, pattern: &str) -> String {
    let report = run(&format!(
        "hay := {}\n\
         p := {}\n\
         answer := \"\"\n\
         try {{\n\
         \x20   pos := RegExMatch(hay, p, ov)\n\
         \x20   answer := \"TAKEN|pos=\" pos \"|ov=[\" ov \"]\"\n\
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
    assert_eq!(
        answer,
        format!("TAKEN|pos={place}|ov=[{whole}]"),
        "{pattern} on {text:?}"
    );
}

/// The place of a match that did not find anything.
fn assert_no_match(text: &str, pattern: &str) {
    assert_the_match(text, pattern, 0, "");
}

/// The carriage return and the line feed of the cases.
const LF: char = '\n';
const CR: char = '\r';

/// The text of a case, from the characters of it.
fn the_text(parts: &[char]) -> String {
    parts.iter().collect()
}

/// The dot of a pattern that asks for no convention and no option refuses
/// the carriage return of a pair, and it takes the line feed of it and the
/// carriage return that stands alone.
///
/// Measured on the binary of v1.1.37.02: the `a.` of `a\r\nb` is zero, the
/// one of `a\nb` and the one of `a\rb` are one, and the `\r.` of `a\r\nb`
/// takes the line feed of the pair and answers the place two. A class is
/// not the dot: the `a[^x]` of `a\r\nb` takes the carriage return.
#[test]
fn the_dot_refuses_the_carriage_return_of_a_pair() {
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "a.");
    assert_the_match(&the_text(&['a', LF, 'b']), "a.", 1, "a\n");
    assert_the_match(&the_text(&['a', CR, 'b']), "a.", 1, "a\r");
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "a.*b");
    assert_the_match(&the_text(&['a', LF, 'b']), "a.*b", 1, "a\nb");
    assert_the_match(&the_text(&['a', CR, LF, 'b']), "\r.", 2, "\r\n");
    assert_the_match(&the_text(&['a', CR, LF, 'b']), "a[^x]", 1, "a\r");
}

/// The dot of a pattern that starts a match does not start it at the line
/// feed of a pair, while the dot inside a match takes it.
///
/// Measured on the binary of v1.1.37.02: the `\r.` of `a\r\nb` is a match of
/// the pair at the place two, the `(*CRLF).` of `\r\n` finds nothing, the
/// `(*CRLF).` of `\r\nb` finds the `b` at the place three, and a literal
/// does start at the line feed of the pair -- the `(*CRLF)\n` of `\r\n` is a
/// match at the place two.
#[test]
fn a_match_does_not_start_at_the_line_feed_of_a_pair() {
    let pair = the_text(&[CR, LF]);
    assert_the_match(&format!("a{pair}b"), "\r.", 2, "\r\n");
    assert_no_match(&pair, ".");
    assert_no_match(&pair, "(*CRLF).");
    assert_the_match(&format!("{pair}b"), "(*CRLF).", 3, "b");
    assert_the_match(&pair, "(*CRLF)\r", 1, "\r");
    assert_the_match(&pair, "(*CRLF)\n", 2, "\n");
}

/// The `^` and the `$` of a pattern of one line are the start and the end of
/// the text, and the `$` of the v1 sits in front of the pair that ends the
/// text.
///
/// Measured on the binary of v1.1.37.02: the `^b` of `a\nb` is zero, the
/// `a$` of `a\nb` is zero, the `a$` of `a\r\n` is one, the `a$` of `a\r` is
/// zero and the `a\r$` of `a\r\n` is zero.
#[test]
fn the_anchors_of_one_line_are_the_ends_of_the_text() {
    assert_no_match(&the_text(&['a', LF, 'b']), "^b");
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "^b");
    assert_no_match(&the_text(&['a', LF, 'b']), "a$");
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "a$");
    assert_no_match(&the_text(&['a', LF]), "a$");
    assert_the_match(&the_text(&['a', CR, LF]), "a$", 1, "a");
    assert_no_match(&the_text(&['a', CR]), "a$");
    assert_no_match(&the_text(&['a', CR, LF]), "a\r$");
}

/// The `m` of AutoHotkey is the `PCRE_MULTILINE` of the convention, and it
/// does not change the convention: the `^` of a pattern of many lines sits
/// behind a pair and not between the two of it, and the `$` of it sits in
/// front of a pair and not between the two of it.
///
/// Measured on the binary of v1.1.37.02: the `m)^b` of `a\r\nb` is four,
/// the `m)^b` of `a\nb` is zero, the `m)a$` of `a\r\nb` is one, the
/// `m)a$` of `a\nb` is zero, the `m)^\n` of `a\r\nb` is zero and the
/// `m)\r$` of `a\r\nb` is zero. The `(?m)` of PCRE answers the same, and so
/// does the pair that comes after a carriage return of its own.
#[test]
fn the_m_of_the_pattern_keeps_the_convention() {
    assert_the_match(&the_text(&['a', CR, LF, 'b']), "m)^b", 4, "b");
    assert_no_match(&the_text(&['a', LF, 'b']), "m)^b");
    assert_the_match(&the_text(&['a', CR, LF, 'b']), "m)a$", 1, "a");
    assert_no_match(&the_text(&['a', LF, 'b']), "m)a$");
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "m)^\n");
    assert_no_match(&the_text(&['a', CR, LF, 'b']), "m)\r$");
    assert_the_match(&the_text(&['a', CR, LF, 'b']), "(?m)^b", 4, "b");
    assert_no_match(&the_text(&['a', LF, 'b']), "(?m)^b");
    assert_the_match(&the_text(&['a', CR, CR, LF, 'b']), "(?m)^b", 5, "b");
}
