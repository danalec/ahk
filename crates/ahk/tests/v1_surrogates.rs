//! The code units of the text of the v1: the pair of surrogates of a
//! character that is not in the plane of the BMP.
//!
//! Every case of this file was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run as `--headless
//! /ErrorStdOut`), and the answers below are the answers of that binary. The
//! text of the v1 is held in the code units of UTF-16: `Chr(0xD83D)` is one
//! unit of its own, the `Asc` answers the first unit and not the code point,
//! and the places of the `SubStr`, of the `InStr`, of the `StrReplace` and of
//! the `RegExMatch` count the units.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the cases of the code units do not need the
/// machine, and the methods that a capability does not have answer that they
/// do not have it.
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
        button: &str,
    ) -> Result<String, String> {
        Ok(format!("{button} is up"))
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

/// Everything that the script wrote to `*`.
fn the_output(report: &Report) -> String {
    report.output.concat()
}

/// The text of a script that answers with one line: the statements that
/// build `out` and the `FileAppend` that writes it.
fn the_answer(body: &str) -> String {
    let script = format!("out := \"\"\n{body}\nFileAppend, %out%, *\n");
    let report = run(&script);
    assert!(report.ok, "{body}: {:?}", report.error);
    the_output(&report)
}

/// The pair of surrogates that is built with `Chr` stays in the text.
///
/// Measured on the binary of v1.1.37.02: the `hay` of `"a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b"` is four code units long, and the `Asc` of every place
/// of it is 97, 55357, 56832 and 98. The tree answered `StrLen=2` and
/// `hay=[ab]`: the `Chr` of a surrogate was the empty text.
#[test]
fn the_pair_of_surrogates_stays_in_the_text() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         out .= \"StrLen=\" . StrLen(hay) . \"`n\"\n\
         out .= \"Asc1=\" . Asc(SubStr(hay, 1, 1)) . \"`n\"\n\
         out .= \"Asc2=\" . Asc(SubStr(hay, 2, 1)) . \"`n\"\n\
         out .= \"Asc3=\" . Asc(SubStr(hay, 3, 1)) . \"`n\"\n\
         out .= \"Asc4=\" . Asc(SubStr(hay, 4, 1)) . \"`n\"\n\
         out .= \"Asc5=\" . Asc(SubStr(hay, 5, 1)) . \"`n\"",
    );
    assert_eq!(
        answer,
        "StrLen=4\nAsc1=97\nAsc2=55357\nAsc3=56832\nAsc4=98\nAsc5=0\n"
    );
}

/// The `Chr` of a surrogate is a code unit of its own.
///
/// Measured on the binary of v1.1.37.02: `StrLen(Chr(0xD83D))` is one and
/// `StrLen(Chr(0xDFFF))` is one, and the code that is zero, that is negative
/// or that is not a character of the Unicode is the empty text. The tree
/// answered the empty text for every surrogate.
#[test]
fn the_chr_of_a_surrogate_is_a_unit_of_its_own() {
    let answer = the_answer(
        "out .= \"D83D=\" . StrLen(Chr(0xD83D)) . \"`n\"\n\
         out .= \"D800=\" . StrLen(Chr(0xD800)) . \"`n\"\n\
         out .= \"DFFF=\" . StrLen(Chr(0xDFFF)) . \"`n\"\n\
         out .= \"1F600=\" . StrLen(Chr(0x1F600)) . \"`n\"\n\
         out .= \"110000=\" . StrLen(Chr(0x110000)) . \"`n\"\n\
         out .= \"zero=\" . StrLen(Chr(0)) . \"`n\"\n\
         out .= \"negative=\" . StrLen(Chr(-1)) . \"`n\"\n\
         out .= \"ascD83D=\" . Asc(Chr(0xD83D)) . \"`n\"\n\
         out .= \"ascDFFF=\" . Asc(Chr(0xDFFF)) . \"`n\"",
    );
    assert_eq!(
        answer,
        "D83D=1\nD800=1\nDFFF=1\n1F600=2\n110000=0\nzero=0\nnegative=0\nascD83D=55357\nascDFFF=57343\n"
    );
}

/// The `Asc` of the v1 answers the first code unit and not the code point.
///
/// Measured on the binary of v1.1.37.02: `Asc(Chr(0x1F600))` is 55357 -- the
/// high surrogate of the pair -- and the `Asc` of the second unit of the pair
/// is 56832. The tree answered 128512, the code point of the character.
#[test]
fn the_asc_answers_the_first_code_unit() {
    let answer = the_answer(
        "out .= \"pair=\" . Asc(Chr(0x1F600)) . \"`n\"\n\
         out .= \"low=\" . Asc(SubStr(Chr(0x1F600), 2, 1)) . \"`n\"\n\
         out .= \"empty=\" . Asc(\"\") . \"`n\"\n\
         out .= \"letter=\" . Asc(\"abc\") . \"`n\"",
    );
    assert_eq!(answer, "pair=55357\nlow=56832\nempty=0\nletter=97\n");
}

/// The `SubStr` of the v1 cuts the code units.
///
/// Measured on the binary of v1.1.37.02: the `SubStr` of the pair cuts it in
/// its units -- `SubStr(Chr(0x1F600) . "b", 2, 1)` is the low surrogate -- and
/// the place that is zero and the place that is negative count the units too.
/// The tree cut the characters, so the second place of a pair was the letter
/// that came after it.
#[test]
fn the_substr_cuts_the_code_units() {
    let answer = the_answer(
        "e := Chr(0x1F600) . \"b\"\n\
         out .= \"len=\" . StrLen(e) . \"`n\"\n\
         out .= \"second=\" . Asc(SubStr(e, 2, 1)) . \"`n\"\n\
         out .= \"from2=\" . StrLen(SubStr(e, 2)) . \"`n\"\n\
         out .= \"from2asc=\" . Asc(SubStr(e, 2)) . \"`n\"\n\
         out .= \"two=\" . StrLen(SubStr(e, 2, 3)) . \"`n\"\n\
         out .= \"last2=\" . StrLen(SubStr(e, -1)) . \"`n\"\n\
         out .= \"last1=\" . StrLen(SubStr(e, 0)) . \"`n\"\n\
         hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         out .= \"pair=\" . StrLen(SubStr(hay, 2, 2)) . \"`n\"\n\
         out .= \"pairasc=\" . Asc(SubStr(hay, 2, 2)) . \"`n\"\n\
         out .= \"from3=\" . StrLen(SubStr(hay, 3)) . \"`n\"",
    );
    assert_eq!(
        answer,
        "len=3\nsecond=56832\nfrom2=2\nfrom2asc=56832\ntwo=2\nlast2=2\nlast1=1\npair=2\npairasc=55357\nfrom3=2\n"
    );
}

/// The emoji of a pattern is found at the place of the first unit of its
/// pair, and the text of the match is two units long.
///
/// Measured on the binary of v1.1.37.02: `RegExMatch("a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b", "\x{1F600}")` is two and the `StrLen` of the match is
/// two; the pattern that is built with `Chr` finds it at the same place; the
/// `.` of the engine matches the whole pair, so `a.b` is found at one and
/// `a..b` is not found at all. The tree dropped the pair, so the emoji was
/// never found.
#[test]
fn the_emoji_of_the_pattern_is_found_at_the_place_of_its_first_unit() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         out .= \"pos=\" . RegExMatch(hay, \"\\x{1F600}\") . \"`n\"\n\
         RegExMatch(hay, \"\\x{1F600}\", m)\n\
         out .= \"len=\" . StrLen(m) . \"`n\"\n\
         out .= \"asc=\" . Asc(m) . \"`n\"\n\
         out .= \"chr=\" . RegExMatch(hay, Chr(0xD83D) . Chr(0xDE00)) . \"`n\"\n\
         out .= \"dot=\" . RegExMatch(hay, \"a.b\") . \"`n\"\n\
         RegExMatch(hay, \"a.b\", m2)\n\
         out .= \"dotlen=\" . StrLen(m2) . \"`n\"\n\
         out .= \"twodots=\" . RegExMatch(hay, \"a..b\") . \"`n\"\n\
         out .= \"b=\" . RegExMatch(hay, \"b\") . \"`n\"",
    );
    assert_eq!(
        answer,
        "pos=2\nlen=2\nasc=55357\nchr=2\ndot=1\ndotlen=4\ntwodots=0\nb=4\n"
    );
}

/// The pattern that holds a high surrogate with no low surrogate after it
/// never matches.
///
/// Measured on the binary of v1.1.37.02: the `RegExMatch` of `Chr(0xD83D)` in
/// the text of the pair is zero and the output variable is written with the
/// empty text, and the `RegExReplace` of it leaves the text as it is and
/// answers zero replacements. The tree dropped the `Chr`, so the pattern was
/// the empty pattern and it matched everything.
#[test]
fn the_pattern_that_holds_an_unpaired_high_surrogate_never_matches() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         out .= \"pos=\" . RegExMatch(hay, Chr(0xD83D)) . \"`n\"\n\
         RegExMatch(hay, Chr(0xD83D), m)\n\
         out .= \"m=[\" . m . \"]`n\"\n\
         n := 77\n\
         r := RegExReplace(hay, Chr(0xD83D), \"X\", n)\n\
         out .= \"rlen=\" . StrLen(r) . \"`n\"\n\
         out .= \"n=\" . n . \"`n\"",
    );
    assert_eq!(answer, "pos=0\nm=[]\nrlen=4\nn=0\n");
}

/// A low surrogate with no high surrogate before it is a unit that a pattern
/// may match.
///
/// Measured on the binary of v1.1.37.02: the `RegExMatch` of `Chr(0xDE00)` in
/// `"a" . Chr(0xDE00) . "b"` is two and the text of the match is one unit
/// long; the text that holds a lone high surrogate is two units long and the
/// letter after it is at the place two.
#[test]
fn a_low_surrogate_that_stands_alone_is_a_unit_that_a_pattern_matches() {
    let answer = the_answer(
        "sB := \"a\" . Chr(0xDE00) . \"b\"\n\
         out .= \"len=\" . StrLen(sB) . \"`n\"\n\
         out .= \"pos=\" . RegExMatch(sB, Chr(0xDE00)) . \"`n\"\n\
         RegExMatch(sB, Chr(0xDE00), m)\n\
         out .= \"mlen=\" . StrLen(m) . \"`n\"\n\
         out .= \"masc=\" . Asc(m) . \"`n\"\n\
         out .= \"b=\" . RegExMatch(sB, \"b\") . \"`n\"\n\
         sA := Chr(0xD83D) . \"b\"\n\
         out .= \"alen=\" . StrLen(sA) . \"`n\"\n\
         out .= \"ab=\" . RegExMatch(sA, \"b\") . \"`n\"\n\
         out .= \"ahigh=\" . RegExMatch(sA, Chr(0xD83D)) . \"`n\"",
    );
    assert_eq!(
        answer,
        "len=3\npos=2\nmlen=1\nmasc=56832\nb=3\nalen=2\nab=2\nahigh=0\n"
    );
}

/// The `InStr` and the `StrReplace` of the v1 count the code units.
///
/// Measured on the binary of v1.1.37.02: the `"b"` of `"a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b"` is at the place four, the pair is at the place two, the
/// low surrogate of the pair is at the place three, and the `StrReplace` of
/// the pair leaves a text of three units. The tree answered the places of
/// the characters and never found the pair.
#[test]
fn the_instr_and_the_strreplace_count_the_code_units() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         out .= \"b=\" . InStr(hay, \"b\") . \"`n\"\n\
         out .= \"pair=\" . InStr(hay, Chr(0x1F600)) . \"`n\"\n\
         out .= \"low=\" . InStr(hay, Chr(0xDE00)) . \"`n\"\n\
         out .= \"pairlen=\" . StrLen(StrReplace(hay, Chr(0x1F600), \"X\")) . \"`n\"\n\
         out .= \"lowlen=\" . StrLen(StrReplace(hay, Chr(0xDE00), \"X\")) . \"`n\"",
    );
    assert_eq!(answer, "b=4\npair=2\nlow=3\npairlen=3\nlowlen=4\n");
}

/// The `RegExReplace` of the emoji replaces the whole pair.
///
/// Measured on the binary of v1.1.37.02: the `RegExReplace` of `\x{1F600}` in
/// `"a" . Chr(0xD83D) . Chr(0xDE00) . "b"` is `"aXb"` -- three units -- and
/// the count of the replacements is one.
#[test]
fn the_regex_replace_of_the_emoji_replaces_the_whole_pair() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         n := 77\n\
         r := RegExReplace(hay, \"\\x{1F600}\", \"X\", n)\n\
         out .= \"r=[\" . r . \"]`n\"\n\
         out .= \"rlen=\" . StrLen(r) . \"`n\"\n\
         out .= \"n=\" . n . \"`n\"",
    );
    assert_eq!(answer, "r=[aXb]\nrlen=3\nn=1\n");
}

/// The `StringTrimLeft` and the `StringTrimRight` of the v1 count the code
/// units.
///
/// Measured on the binary of v1.1.37.02: the `StringTrimLeft` of two units of
/// `"a" . Chr(0x1F600) . "b"` leaves the low surrogate of the pair and the
/// letter -- two units -- and the `StringTrimRight` of two units leaves the
/// letter and the high surrogate. The tree left one character.
#[test]
fn the_string_trim_commands_count_the_code_units() {
    let answer = the_answer(
        "h2 := \"a\" . Chr(0x1F600) . \"b\"\n\
         StringTrimLeft, stl, h2, 2\n\
         out .= \"left=\" . Asc(stl) . \" len=\" . StrLen(stl) . \"`n\"\n\
         StringTrimRight, str, h2, 2\n\
         out .= \"right=\" . Asc(str) . \" len=\" . StrLen(str) . \"`n\"",
    );
    assert_eq!(answer, "left=56832 len=2\nright=97 len=2\n");
}

/// The mode of the places of the `RegExMatch` counts the code units.
///
/// Measured on the binary of v1.1.37.02: the `P)` mode of the pattern
/// `a(.)b` in the text of the pair writes the length four into the output
/// variable, the place two and the length two of the group; a text that does
/// not match writes the zero and leaves the places of the groups alone.
#[test]
fn the_mode_of_the_places_counts_the_code_units() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         pos := RegExMatch(hay, \"P)a(.)b\", pm)\n\
         out .= \"pos=\" . pos . \"`n\"\n\
         out .= \"len=\" . pm . \"`n\"\n\
         out .= \"pos1=\" . pmPos1 . \"`n\"\n\
         out .= \"len1=\" . pmLen1 . \"`n\"\n\
         none := RegExMatch(\"abc\", \"P)z\", pm2)\n\
         out .= \"none=\" . none . \"`n\"\n\
         out .= \"nonelen=\" . pm2 . \"`n\"\n\
         out .= \"nonepos1=[\" . pm2Pos1 . \"]`n\"",
    );
    assert_eq!(
        answer,
        "pos=1\nlen=4\npos1=2\nlen1=2\nnone=0\nnonelen=0\nnonepos1=[]\n"
    );
}
