//! The `StrSplit` of the v1 over the code units of the text.
//!
//! Every case of this file was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run on a desktop of its own):
//! the answer of the probe was written to a file next to it and read back,
//! and the answers below are the answers of that binary. The text of the v1
//! is held in the code units of UTF-16, and the `StrSplit` counts and cuts
//! them.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the cases of the pieces of a text do not
/// need the machine, and the methods that a capability does not have answer
/// that they do not have it.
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

/// The text of a script that answers with one text: the statements that
/// build `out` and the `FileAppend` that writes it.
fn the_answer(body: &str) -> String {
    let script = format!("out := \"\"\n{body}\nFileAppend, %out%, *\n");
    let report = run(&script);
    assert!(report.ok, "{body}: {:?}", report.error);
    the_output(&report)
}

/// The blank delimiters make a piece of every code unit.
///
/// Measured on the binary of v1.1.37.02: the text of `"a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b"` is four pieces of one unit -- `Asc` of them is 97,
/// 55357, 56832 and 98 -- the delimiters that are not written are blank as
/// well, and the pair that is written with one number is two pieces of one
/// unit. The tree cut the characters, so the pair was one piece of two units.
#[test]
fn the_blank_delimiters_make_a_piece_of_every_code_unit() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         a := StrSplit(hay, \"\")\n\
         out .= \"count=\" a.MaxIndex() \"`n\"\n\
         Loop, % a.MaxIndex()\n\
         \x20   out .= \"piece.\" A_Index \".len=\" StrLen(a[A_Index]) \" asc=\" Asc(a[A_Index]) \"`n\"\n\
         b := StrSplit(hay)\n\
         out .= \"omitted.count=\" b.MaxIndex() \"`n\"\n\
         Loop, % b.MaxIndex()\n\
         \x20   out .= \"omitted.\" A_Index \".len=\" StrLen(b[A_Index]) \" asc=\" Asc(b[A_Index]) \"`n\"\n\
         c := StrSplit(Chr(0x1F600), \"\")\n\
         out .= \"pair.count=\" c.MaxIndex() \"`n\"\n\
         Loop, % c.MaxIndex()\n\
         \x20   out .= \"pair.\" A_Index \".len=\" StrLen(c[A_Index]) \" asc=\" Asc(c[A_Index]) \"`n\"",
    );
    assert_eq!(
        answer,
        "count=4\n\
         piece.1.len=1 asc=97\n\
         piece.2.len=1 asc=55357\n\
         piece.3.len=1 asc=56832\n\
         piece.4.len=1 asc=98\n\
         omitted.count=4\n\
         omitted.1.len=1 asc=97\n\
         omitted.2.len=1 asc=55357\n\
         omitted.3.len=1 asc=56832\n\
         omitted.4.len=1 asc=98\n\
         pair.count=2\n\
         pair.1.len=1 asc=55357\n\
         pair.2.len=1 asc=56832\n"
    );
}

/// A delimiter that is a pair is found in the units of the text.
///
/// Measured on the binary of v1.1.37.02: the pair cuts `"a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b"` into the letter and the letter, whether it is written
/// with one number or with the two units; a text that holds two pairs is cut
/// at the first one, and the piece that comes before it is empty. The tree
/// answered one piece that held the whole text, because the pair was not in
/// the units of it.
#[test]
fn a_delimiter_that_is_a_pair_is_found_in_the_units_of_the_text() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         d := StrSplit(hay, Chr(0x1F600))\n\
         out .= \"pair.count=\" d.MaxIndex() \"`n\"\n\
         Loop, % d.MaxIndex()\n\
         \x20   out .= \"pair.\" A_Index \".len=\" StrLen(d[A_Index]) \" asc=\" Asc(d[A_Index]) \"`n\"\n\
         e := StrSplit(hay, Chr(0xD83D) . Chr(0xDE00))\n\
         out .= \"units.count=\" e.MaxIndex() \"`n\"\n\
         Loop, % e.MaxIndex()\n\
         \x20   out .= \"units.\" A_Index \".len=\" StrLen(e[A_Index]) \" asc=\" Asc(e[A_Index]) \"`n\"\n\
         f := StrSplit(Chr(0x1F600) . \"x\" . Chr(0x1F601), Chr(0x1F600))\n\
         out .= \"twice.count=\" f.MaxIndex() \"`n\"\n\
         Loop, % f.MaxIndex()\n\
         \x20   out .= \"twice.\" A_Index \".len=\" StrLen(f[A_Index]) \" asc=\" Asc(f[A_Index]) \"`n\"\n\
         g := StrSplit(Chr(0x1F600) . \"b\", Chr(0x1F600))\n\
         out .= \"alone.count=\" g.MaxIndex() \"`n\"\n\
         Loop, % g.MaxIndex()\n\
         \x20   out .= \"alone.\" A_Index \".len=\" StrLen(g[A_Index]) \" asc=\" Asc(g[A_Index]) \"`n\"",
    );
    assert_eq!(
        answer,
        "pair.count=2\n\
         pair.1.len=1 asc=97\n\
         pair.2.len=1 asc=98\n\
         units.count=2\n\
         units.1.len=1 asc=97\n\
         units.2.len=1 asc=98\n\
         twice.count=2\n\
         twice.1.len=0 asc=0\n\
         twice.2.len=3 asc=120\n\
         alone.count=2\n\
         alone.1.len=0 asc=0\n\
         alone.2.len=1 asc=98\n"
    );
}

/// A delimiter that is one unit of the pair cuts the text at that unit.
///
/// Measured on the binary of v1.1.37.02: the high surrogate of the pair
/// leaves the letter and then the low surrogate with the letter that follows
/// it, and the low surrogate leaves the letter with the high surrogate and
/// then the letter.
#[test]
fn a_delimiter_that_is_one_unit_of_the_pair_cuts_the_text_at_that_unit() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         f := StrSplit(hay, Chr(0xD83D))\n\
         out .= \"high.count=\" f.MaxIndex() \"`n\"\n\
         Loop, % f.MaxIndex()\n\
         \x20   out .= \"high.\" A_Index \".len=\" StrLen(f[A_Index]) \" asc=\" Asc(f[A_Index]) \"`n\"\n\
         g := StrSplit(hay, Chr(0xDE00))\n\
         out .= \"low.count=\" g.MaxIndex() \"`n\"\n\
         Loop, % g.MaxIndex()\n\
         \x20   out .= \"low.\" A_Index \".len=\" StrLen(g[A_Index]) \" asc=\" Asc(g[A_Index]) \"`n\"",
    );
    assert_eq!(
        answer,
        "high.count=2\n\
         high.1.len=1 asc=97\n\
         high.2.len=2 asc=56832\n\
         low.count=2\n\
         low.1.len=2 asc=97\n\
         low.2.len=1 asc=98\n"
    );
}

/// The number of the pieces is a limit with the blank delimiters too.
///
/// Measured on the binary of v1.1.37.02: every piece but the last one is one
/// unit and the last piece is the rest of the text -- two pieces are the
/// letter and three units -- one piece is the whole text, zero pieces are no
/// piece at all, and a number that is not a whole one is cut at the point.
/// The tree answered every unit of the text, whatever the number was.
#[test]
fn the_number_of_the_pieces_is_a_limit_with_the_blank_delimiters() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         p2 := StrSplit(hay, \"\", \"\", 2)\n\
         out .= \"two.count=\" p2.MaxIndex() \"`n\"\n\
         Loop, % p2.MaxIndex()\n\
         \x20   out .= \"two.\" A_Index \".len=\" StrLen(p2[A_Index]) \" asc=\" Asc(p2[A_Index]) \"`n\"\n\
         p1 := StrSplit(hay, \"\", \"\", 1)\n\
         out .= \"one.count=\" p1.MaxIndex() \"`n\"\n\
         Loop, % p1.MaxIndex()\n\
         \x20   out .= \"one.\" A_Index \".len=\" StrLen(p1[A_Index]) \" asc=\" Asc(p1[A_Index]) \"`n\"\n\
         p0 := StrSplit(hay, \"\", \"\", 0)\n\
         out .= \"zero.length=\" p0.Length() \"`n\"\n\
         pm := StrSplit(hay, \"\", \"\", -1)\n\
         out .= \"minus.count=\" pm.MaxIndex() \"`n\"\n\
         Loop, % pm.MaxIndex()\n\
         \x20   out .= \"minus.\" A_Index \".len=\" StrLen(pm[A_Index]) \" asc=\" Asc(pm[A_Index]) \"`n\"\n\
         pf := StrSplit(hay, \"\", \"\", 2.7)\n\
         out .= \"frac.count=\" pf.MaxIndex() \"`n\"\n\
         Loop, % pf.MaxIndex()\n\
         \x20   out .= \"frac.\" A_Index \".len=\" StrLen(pf[A_Index]) \" asc=\" Asc(pf[A_Index]) \"`n\"",
    );
    assert_eq!(
        answer,
        "two.count=2\n\
         two.1.len=1 asc=97\n\
         two.2.len=3 asc=55357\n\
         one.count=1\n\
         one.1.len=4 asc=97\n\
         zero.length=0\n\
         minus.count=4\n\
         minus.1.len=1 asc=97\n\
         minus.2.len=1 asc=55357\n\
         minus.3.len=1 asc=56832\n\
         minus.4.len=1 asc=98\n\
         frac.count=2\n\
         frac.1.len=1 asc=97\n\
         frac.2.len=3 asc=55357\n"
    );
}

/// The characters to omit are code units.
///
/// Measured on the binary of v1.1.37.02: a unit that is to be omitted is not
/// a piece, and the last piece of a limited split is the rest of the text
/// with the units to omit cut from its two ends -- the ones in the middle of
/// it stay. A last piece that holds nothing is not a piece at all.
#[test]
fn the_characters_to_omit_are_code_units() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         low := Chr(0xDE00)\n\
         o := StrSplit(hay, \"\", low)\n\
         out .= \"all.count=\" o.MaxIndex() \"`n\"\n\
         Loop, % o.MaxIndex()\n\
         \x20   out .= \"all.\" A_Index \".len=\" StrLen(o[A_Index]) \" asc=\" Asc(o[A_Index]) \"`n\"\n\
         ol := StrSplit(hay, \"\", low, 2)\n\
         out .= \"mid.count=\" ol.MaxIndex() \"`n\"\n\
         Loop, % ol.MaxIndex()\n\
         \x20   out .= \"mid.\" A_Index \".len=\" StrLen(ol[A_Index]) \" asc=\" Asc(ol[A_Index]) \"`n\"\n\
         b := StrSplit(\"a\" . low . \"b\", \"\", low, 2)\n\
         out .= \"begin.count=\" b.MaxIndex() \"`n\"\n\
         Loop, % b.MaxIndex()\n\
         \x20   out .= \"begin.\" A_Index \".len=\" StrLen(b[A_Index]) \" asc=\" Asc(b[A_Index]) \"`n\"\n\
         l := StrSplit(\"a\" . \"b\" . low, \"\", low, 2)\n\
         out .= \"end.count=\" l.MaxIndex() \"`n\"\n\
         Loop, % l.MaxIndex()\n\
         \x20   out .= \"end.\" A_Index \".len=\" StrLen(l[A_Index]) \" asc=\" Asc(l[A_Index]) \"`n\"\n\
         n := StrSplit(\"a\" . low, \"\", low, 2)\n\
         out .= \"only.count=\" n.MaxIndex() \"`n\"\n\
         Loop, % n.MaxIndex()\n\
         \x20   out .= \"only.\" A_Index \".len=\" StrLen(n[A_Index]) \" asc=\" Asc(n[A_Index]) \"`n\"\n\
         z := StrSplit(low, \"\", low, 1)\n\
         out .= \"nothing.length=\" z.Length() \"`n\"",
    );
    assert_eq!(
        answer,
        "all.count=3\n\
         all.1.len=1 asc=97\n\
         all.2.len=1 asc=55357\n\
         all.3.len=1 asc=98\n\
         mid.count=2\n\
         mid.1.len=1 asc=97\n\
         mid.2.len=3 asc=55357\n\
         begin.count=2\n\
         begin.1.len=1 asc=97\n\
         begin.2.len=1 asc=98\n\
         end.count=2\n\
         end.1.len=1 asc=97\n\
         end.2.len=1 asc=98\n\
         only.count=1\n\
         only.1.len=1 asc=97\n\
         nothing.length=0\n"
    );
}

/// The number of the pieces is read the way the v1 reads a number.
///
/// Measured on the binary of v1.1.37.02: a text that holds no number is the
/// zero, so a blank number and a text that is not a number have no piece at
/// all, a text that holds a number is that number, and a number that is not
/// a whole one is cut at the point -- 0.4 and -0.5 have no piece at all.
#[test]
fn the_number_of_the_pieces_is_read_the_way_the_v1_reads_a_number() {
    let answer = the_answer(
        "hay := \"a\" . Chr(0xD83D) . Chr(0xDE00) . \"b\"\n\
         p := StrSplit(hay, \"\", \"\", \"\")\n\
         out .= \"blank.length=\" p.Length() \"`n\"\n\
         q := StrSplit(hay, \"\", \"\", \"x\")\n\
         out .= \"text.length=\" q.Length() \"`n\"\n\
         r := StrSplit(hay, \"\", \"\", \"2\")\n\
         out .= \"two.count=\" r.MaxIndex() \"`n\"\n\
         Loop, % r.MaxIndex()\n\
         \x20   out .= \"two.\" A_Index \".len=\" StrLen(r[A_Index]) \" asc=\" Asc(r[A_Index]) \"`n\"\n\
         s := StrSplit(hay, \"\", \"\", 0.4)\n\
         out .= \"frac.length=\" s.Length() \"`n\"\n\
         t := StrSplit(hay, \"\", \"\", -0.5)\n\
         out .= \"negfrac.length=\" t.Length() \"`n\"",
    );
    assert_eq!(
        answer,
        "blank.length=0\n\
         text.length=0\n\
         two.count=2\n\
         two.1.len=1 asc=97\n\
         two.2.len=3 asc=55357\n\
         frac.length=0\n\
         negfrac.length=0\n"
    );
}

/// The delimiters that are not blank cut the units of the text.
///
/// Measured on the binary of v1.1.37.02: a delimiter is a literal and not a
/// set of characters, the pieces keep the units of a pair, the characters to
/// omit are cut from the two ends of every piece, and the number of the
/// pieces is read the way the v1 reads a number.
#[test]
fn the_delimiters_that_are_not_blank_cut_the_units_of_the_text() {
    let answer = the_answer(
        "s := StrSplit(\"aXbYc\", \"XY\")\n\
         out .= \"set.count=\" s.MaxIndex() \"`n\"\n\
         Loop, % s.MaxIndex()\n\
         \x20   out .= \"set.\" A_Index \"=[\" s[A_Index] \"]`n\"\n\
         l := StrSplit(\"aXYbXYc\", \"XY\")\n\
         out .= \"literal.count=\" l.MaxIndex() \"`n\"\n\
         Loop, % l.MaxIndex()\n\
         \x20   out .= \"literal.\" A_Index \"=[\" l[A_Index] \"]`n\"\n\
         p := StrSplit(Chr(0x1F600) . \"b\", \"b\")\n\
         out .= \"pair.count=\" p.MaxIndex() \"`n\"\n\
         Loop, % p.MaxIndex()\n\
         \x20   out .= \"pair.\" A_Index \".len=\" StrLen(p[A_Index]) \" asc=\" Asc(p[A_Index]) \"`n\"\n\
         t := StrSplit(Chr(0xD83D) . Chr(0xDE00) . \"x\" . Chr(0xD83D) . Chr(0xDE00), \"x\", Chr(0xDE00))\n\
         out .= \"trim.count=\" t.MaxIndex() \"`n\"\n\
         Loop, % t.MaxIndex()\n\
         \x20   out .= \"trim.\" A_Index \".len=\" StrLen(t[A_Index]) \" asc=\" Asc(t[A_Index]) \"`n\"\n\
         x := StrSplit(\"aXbXcXd\", \"X\", \"\", 2)\n\
         out .= \"limit.count=\" x.MaxIndex() \"`n\"\n\
         Loop, % x.MaxIndex()\n\
         \x20   out .= \"limit.\" A_Index \"=[\" x[A_Index] \"]`n\"\n\
         y := StrSplit(\"aXbXc\", \"X\", \"c\", 2)\n\
         out .= \"rest.count=\" y.MaxIndex() \"`n\"\n\
         Loop, % y.MaxIndex()\n\
         \x20   out .= \"rest.\" A_Index \"=[\" y[A_Index] \"]`n\"\n\
         e := StrSplit(\"\", \"X\")\n\
         out .= \"empty.length=\" e.Length() \"`n\"\n\
         f := StrSplit(\"aXbXc\", \"X\", \"\", 0.4)\n\
         out .= \"frac.length=\" f.Length() \"`n\"\n\
         g := StrSplit(\"aXbXc\", \"X\", \"\", \"\")\n\
         out .= \"blank.length=\" g.Length() \"`n\"",
    );
    assert_eq!(
        answer,
        "set.count=1\n\
         set.1=[aXbYc]\n\
         literal.count=3\n\
         literal.1=[a]\n\
         literal.2=[b]\n\
         literal.3=[c]\n\
         pair.count=2\n\
         pair.1.len=2 asc=55357\n\
         pair.2.len=0 asc=0\n\
         trim.count=2\n\
         trim.1.len=1 asc=55357\n\
         trim.2.len=1 asc=55357\n\
         limit.count=2\n\
         limit.1=[a]\n\
         limit.2=[bXcXd]\n\
         rest.count=2\n\
         rest.1=[a]\n\
         rest.2=[bX]\n\
         empty.length=0\n\
         frac.length=0\n\
         blank.length=0\n"
    );
}
