//! The object of the `O)` mode of the `RegExMatch` of the v1.
//!
//! Every case of this file was measured on the official binary of AutoHotkey
//! v1.1.37.02 through the headless build
//! (`ahk-v1-headless/bin/AutoHotkeyU64.exe`, run on a desktop of its own):
//! the answer of the probe was written to a file next to it and read back,
//! and the answers below are the answers of that binary.
//!
//! One measured answer is not here: a text that holds a number is a name for
//! v1.1.37.02 -- `o.Pos["1"]` is a blank text -- and the v1 of the tree holds
//! its numbers as texts, so the tree reads that key as a place.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the object of a match does not need the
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

/// The text of a script that answers with one text: the statements that
/// build `out` and the `FileAppend` that writes it.
fn the_answer(body: &str) -> String {
    let script = format!("out := \"\"\n{body}\nFileAppend, %out%, *\n");
    let report = run(&script);
    assert!(report.ok, "{body}: {:?}", report.error);
    the_output(&report)
}

/// The object of the `O)` mode answers the whole match and the groups.
///
/// Measured on the binary of v1.1.37.02: the answer of the `RegExMatch` is
/// the place of the match, the variable holds an object that reads as a blank
/// text, `Pos`, `Len` and `Value` answer the whole match, `Name` and `Mark`
/// answer a blank text, `Count` answers the number of the groups without the
/// whole match, and a place or a name that is not one of the groups is a
/// blank text and not a refusal. The tree answered a refusal for `Value`,
/// for `Name` without a place and for a place that is out of the range.
#[test]
fn the_object_of_the_o_mode_answers_the_whole_match_and_the_groups() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(c)", o)
out .= "pos=" pos " isobject=" IsObject(o) " asis=[" o "]`n"
out .= "pos=" o.Pos " len=" o.Len " value=[" o.Value "] count=" o.Count " mark=[" o.Mark "] name=[" o.Name "]`n"
out .= "item0=[" o[0] "] item1=[" o[1] "] item2=[" o[2] "] item9=[" o[9] "] itemneg=[" o[-1] "]`n"
out .= "itemzz=[" o["zz"] "] itemempty=[" o[""] "] item1.5=[" o[1.5] "]`n"
out .= "pos1=" o.Pos[1] " len1=" o.Len[1] " value1=[" o.Value[1] "] name1=[" o.Name[1] "]`n"
out .= "pos0=" o.Pos[0] " len0=" o.Len[0] " value0=[" o.Value[0] "] name0=[" o.Name[0] "]`n"
out .= "pos2=[" o.Pos[2] "] len2=[" o.Len[2] "] posneg=[" o.Pos[-1] "] pos1.5=" o.Pos[1.5] "`n"
"#,
    );
    assert_eq!(
        answer,
        "pos=2 isobject=1 asis=[]\n\
         pos=2 len=2 value=[bc] count=1 mark=[] name=[]\n\
         item0=[bc] item1=[c] item2=[] item9=[] itemneg=[]\n\
         itemzz=[] itemempty=[] item1.5=[c]\n\
         pos1=3 len1=1 value1=[c] name1=[]\n\
         pos0=2 len0=2 value0=[bc] name0=[]\n\
         pos2=[] len2=[] posneg=[] pos1.5=3\n"
    );
}

/// The methods of the object of the `O)` mode.
///
/// Measured on the binary of v1.1.37.02: `Pos`, `Len`, `Value` and `Name` take
/// the place of a group and answer the whole match without one, `Count`
/// answers the number of the groups and a blank text when it is called with
/// an argument, and a method or a property that is not there is a blank text:
/// `MaxIndex()`, `Length()`, `Foo()`, `Foo`, `Foo[1]` and `Base`. The tree
/// answered the count for `Length()` and refused `Count(1)` and `Value[1]`.
#[test]
fn the_methods_of_the_object_of_the_o_mode() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(c)", o)
out .= "pos(1)=" o.Pos(1) " len(1)=" o.Len(1) " value(1)=[" o.Value(1) "] name(1)=[" o.Name(1) "] pos()=" o.Pos() "`n"
out .= "count()=" o.Count() " count(1)=[" o.Count(1) "] maxindex=[" o.MaxIndex() "] length=[" o.Length() "] foo()=[" o.Foo() "]`n"
out .= "foo=[" o.Foo "] foo1=[" o.Foo[1] "] base=[" o.Base "]`n"
"#,
    );
    assert_eq!(
        answer,
        "pos(1)=3 len(1)=1 value(1)=[c] name(1)=[] pos()=2\n\
         count()=1 count(1)=[] maxindex=[] length=[] foo()=[]\n\
         foo=[] foo1=[] base=[]\n"
    );
}

/// The enumeration of the object of the `O)` mode has no turn.
///
/// Measured on the binary of v1.1.37.02: the `for k, v in o` and the
/// `for v in o` of the v1 walk nothing at all, and they do not fail. The tree
/// walked the state of the object.
#[test]
fn the_enumeration_of_the_object_of_the_o_mode_has_no_turn() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(c)", o)
n := 0
for k, v in o
{
    n += 1
}
out .= "enum=" n "`n"
m := 0
for v in o
{
    m += 1
}
out .= "enum1=" m "`n"
"#,
    );
    assert_eq!(answer, "enum=0\nenum1=0\n");
}

/// Two groups, a group that took no part and a named group that took no part.
///
/// Measured on the binary of v1.1.37.02: `Count` is the number of the groups
/// without the whole match, a group that took no part is a blank text at the
/// place zero and of the length zero, and a named group that took no part
/// still answers its name. The tree refused the places and the lengths.
#[test]
fn the_groups_that_took_no_part_are_at_the_place_zero() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)(b)(c)", t)
out .= "two.pos=" pos " count=" t.Count " item0=[" t[0] "] item1=[" t[1] "] item2=[" t[2] "] item3=[" t[3] "]`n"
out .= "two.pos1=" t.Pos[1] " len1=" t.Len[1] " pos2=" t.Pos[2] " len2=" t.Len[2] "`n"
pos := RegExMatch(hay, "O)(b)(z)?", g)
out .= "group.pos=" pos " count=" g.Count " item0=[" g[0] "] item1=[" g[1] "] item2=[" g[2] "] pos2=" g.Pos[2] " len2=" g.Len[2] "`n"
pos := RegExMatch(hay, "O)(b)(?<nm>z)?", h)
out .= "named.pos=" pos " count=" h.Count " item2=[" h[2] "] pos2=" h.Pos[2] " len2=" h.Len[2] " name2=[" h.Name[2] "]`n"
out .= "byname=[" h["nm"] "] byprop=[" h.nm "] posnm=" h.Pos["nm"] "`n"
"#,
    );
    assert_eq!(
        answer,
        "two.pos=2 count=2 item0=[bc] item1=[b] item2=[c] item3=[]\n\
         two.pos1=2 len1=1 pos2=3 len2=1\n\
         group.pos=2 count=2 item0=[b] item1=[b] item2=[] pos2=0 len2=0\n\
         named.pos=2 count=2 item2=[] pos2=0 len2=0 name2=[nm]\n\
         byname=[] byprop=[] posnm=0\n"
    );
}

/// A named group is read by its name.
///
/// Measured on the binary of v1.1.37.02: the name is read without regard to
/// the case, the members take the name in the place of a place, and the
/// `Pos<name>` and `Len<name>` of the plain mode are not there. The tree
/// refused the members and the places.
#[test]
fn a_named_group_is_read_by_its_name() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(?<nm>c)", n)
out .= "pos=" pos " count=" n.Count " item0=[" n[0] "] item1=[" n[1] "]`n"
out .= "byname=[" n["nm"] "] byprop=[" n.nm "] upper=[" n["NM"] "]`n"
out .= "name1=[" n.Name[1] "] pos1=" n.Pos[1] " len1=" n.Len[1] "`n"
out .= "posnm=" n.Pos["nm"] " lennm=" n.Len["nm"] " valuenm=[" n.Value["nm"] "] namenm=[" n.Name["nm"] "]`n"
out .= "posNM=[" n.PosNM "] lenNM=[" n.LenNM "]`n"
"#,
    );
    assert_eq!(
        answer,
        "pos=2 count=1 item0=[bc] item1=[c]\n\
         byname=[c] byprop=[c] upper=[c]\n\
         name1=[nm] pos1=3 len1=1\n\
         posnm=3 lennm=1 valuenm=[c] namenm=[nm]\n\
         posNM=[] lenNM=[]\n"
    );
}

/// A text that does not match writes no object, and a pattern without a group
/// has no item after the whole match.
///
/// Measured on the binary of v1.1.37.02: the answer is the place zero, the
/// variable is not an object and reads as a blank text, and the object of a
/// pattern without a group answers `Count` zero and a blank item one. The tree
/// refused the items.
#[test]
fn a_text_that_does_not_match_writes_no_object() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)z", z)
out .= "none.pos=" pos " isobject=" IsObject(z) " asis=[" z "]`n"
pos := RegExMatch(hay, "O)b", g)
out .= "nogroup.pos=" pos " count=" g.Count " item0=[" g[0] "] item1=[" g[1] "] pos=" g.Pos " len=" g.Len " value=[" g.Value "]`n"
w := "before"
pos := RegExMatch(hay, "O)b(c)", w)
out .= "reuse.pos=" pos " isobject=" IsObject(w) " value=[" w.Value "]`n"
pos := RegExMatch(hay, "O)z", w)
out .= "after.pos=" pos " isobject=" IsObject(w) " asis=[" w "]`n"
"#,
    );
    assert_eq!(
        answer,
        "none.pos=0 isobject=0 asis=[]\n\
         nogroup.pos=2 count=0 item0=[b] item1=[] pos=2 len=1 value=[b]\n\
         reuse.pos=2 isobject=1 value=[bc]\n\
         after.pos=0 isobject=0 asis=[]\n"
    );
}

/// The places and the lengths of the object are the code units of the text.
///
/// Measured on the binary of v1.1.37.02: the `Len` of `O)a.b` over
/// `"a" . Chr(0xD83D) . Chr(0xDE00) . "b"` is four and the group one of
/// `O)a(.)b` is at the place two and is two units long. The tree counted the
/// characters, so it answered three.
#[test]
fn the_places_and_the_lengths_are_the_code_units() {
    let answer = the_answer(
        r#"hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
pos := RegExMatch(hay, "O)a.b", u)
out .= "units.pos=" pos " pos=" u.Pos " len=" u.Len " vlen=" StrLen(u.Value) " item0len=" StrLen(u[0]) "`n"
pos := RegExMatch(hay, "O)a(.)b", v)
out .= "units2.pos=" pos " pos1=" v.Pos[1] " len1=" v.Len[1] " item1len=" StrLen(v[1]) "`n"
"#,
    );
    assert_eq!(
        answer,
        "units.pos=1 pos=1 len=4 vlen=4 item0len=4\n\
         units2.pos=1 pos1=2 len1=2 item1len=2\n"
    );
}

/// The place where the search begins moves the places of the object.
///
/// Measured on the binary of v1.1.37.02: the search that begins at the place
/// three finds the match at the place five, and the group one is at the place
/// six. The tree refused the places of the groups.
#[test]
fn the_place_where_the_search_begins_moves_the_places() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(c)", s, 3)
out .= "start.pos=" pos " pos=" s.Pos " len=" s.Len " value=[" s.Value "] item1=[" s[1] "] pos1=" s.Pos[1] "`n"
"#,
    );
    assert_eq!(
        answer,
        "start.pos=5 pos=5 len=2 value=[bc] item1=[c] pos1=6\n"
    );
}

/// The last of the letters `O` and `P` governs the mode.
///
/// Measured on the binary of v1.1.37.02: `OP)` is the mode of the places and
/// writes the length of the match into the variable, `PO)` and `OPO)` are the
/// mode of the object, `POP)` is the mode of the places, and an `O` that is
/// not followed by a parenthesis is a letter of the pattern. The tree answered
/// the mode of the places for every one of them.
#[test]
fn the_last_of_the_letters_o_and_p_governs_the_mode() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "OP)b(c)", q1)
out .= "op.pos=" pos " isobject=" IsObject(q1) " asis=[" q1 "]`n"
pos := RegExMatch(hay, "PO)b(c)", q2)
out .= "po.pos=" pos " isobject=" IsObject(q2) " asis=[" q2 "]`n"
pos := RegExMatch(hay, "OPO)b(c)", q3)
out .= "opo.pos=" pos " isobject=" IsObject(q3) " pos=" q3.Pos " len=" q3.Len "`n"
pos := RegExMatch(hay, "POP)b(c)", q4)
out .= "pop.pos=" pos " isobject=" IsObject(q4) " asis=[" q4 "]`n"
pos := RegExMatch(hay, "Ob(c)", q5)
out .= "oalone.pos=" pos " q5=[" q5 "] q51=[" q51 "]`n"
pos := RegExMatch(hay, "P)b(c)", p1)
out .= "p.pos=" pos " p1=[" p1 "] pos1=" p1Pos1 " len1=" p1Len1 "`n"
"#,
    );
    assert_eq!(
        answer,
        "op.pos=2 isobject=0 asis=[2]\n\
         po.pos=2 isobject=1 asis=[]\n\
         opo.pos=2 isobject=1 pos=2 len=2\n\
         pop.pos=2 isobject=0 asis=[2]\n\
         oalone.pos=0 q5=[] q51=[]\n\
         p.pos=2 p1=[2] pos1=3 len1=1\n"
    );
}

/// The mark, the group of a lookbehind, the unpaired surrogate and the two
/// groups of one name.
///
/// Measured on the binary of v1.1.37.02: the `O)` mode carries the mark, a
/// group inside a lookbehind answers its place and its length, a pattern that
/// holds an unpaired high surrogate does not match, and two groups of one
/// name are a compile error.
#[test]
fn the_mark_the_lookbehind_and_the_unpaired_surrogate() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)(*MARK:m)b", mk)
out .= "mark.pos=" pos " mark=[" mk.Mark "] value=[" mk.Value "]`n"
pos := RegExMatch(hay, "O)(?<=(b))c", lb)
out .= "lookbehind.pos=" pos " count=" lb.Count " item0=[" lb[0] "] item1=[" lb[1] "] pos1=" lb.Pos[1] " len1=" lb.Len[1] "`n"
pos := RegExMatch("a" . Chr(0xD83D) . Chr(0xDE00) . "b", "O)" . Chr(0xD83D), u)
out .= "high.pos=" pos " isobject=" IsObject(u) " asis=[" u "]`n"
try {
    pos := RegExMatch("abc", "O)(?<n>b)(?<n>c)", d)
    out .= "samename.pos=" pos "`n"
} catch e {
    out .= "samename.thrown=" e.Message "`n"
}
"#,
    );
    assert_eq!(
        answer,
        "mark.pos=2 mark=[m] value=[b]\n\
         lookbehind.pos=3 count=1 item0=[c] item1=[b] pos1=2 len1=1\n\
         high.pos=0 isobject=0 asis=[]\n\
         samename.thrown=Compile error 43 at offset 11: two named subpatterns have the same name\n"
    );
}

/// The `O)` mode without an output variable, with a third parameter that is
/// not a variable, and in a `RegExReplace`.
///
/// Measured on the binary of v1.1.37.02: the mode is not refused when the
/// output variable is not there, and the `RegExReplace` does not read it.
#[test]
fn the_mode_without_an_output_variable_and_in_a_replace() {
    let answer = the_answer(
        r#"hay := "abcabc"
pos := RegExMatch(hay, "O)b(c)")
out .= "noout.pos=" pos "`n"
pos := RegExMatch(hay, "O)b(c)", "x")
out .= "notvar.pos=" pos "`n"
r := RegExReplace(hay, "O)b(c)", "X")
out .= "repl=[" r "]`n"
"#,
    );
    assert_eq!(answer, "noout.pos=2\nnotvar.pos=2\nrepl=[aXaX]\n");
}
