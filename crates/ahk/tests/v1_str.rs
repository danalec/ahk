//! The `StrGet` and the `StrPut` of the v1.
//!
//! The v1 reads and writes the memory of the script and the memory of the
//! machine: the target of a `StrPut` is an address -- `&buf` is the address
//! of the memory of the variable -- and the answer of a `StrPut` is the
//! number of the units that were written, the terminator included.
//!
//! Every case of this file was measured on the binary of AutoHotkey
//! v1.1.37.02, and the probe of each one is written in the
//! comment of it. The probes went to
//! the probe of the measurement and
//! the probe of the measurement, and the answers
//! of them to the files next to them.
//!
//! The cases run against a fake desktop: the memory of the script is the
//! business of the runtime, and the memory of the machine is not asked here.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the cases of the text do not need the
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

// -- the size that a text needs -----------------------------------------------------

#[test]
fn the_size_of_a_text_in_the_utf16_is_the_number_of_the_units() {
    // The probe:
    //
    // ```ahk
    // s := StrPut("hello", "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: 6 -- the five units of the
    // text and the terminator. The answer is the number of the units of the
    // encoding, and not the number of the bytes.
    let report = run(
        "s := StrPut(\"hello\", \"UTF-16\")\n\
         FileAppend, %s%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6"]);
}

#[test]
fn the_size_of_a_text_in_the_utf8_is_the_number_of_the_bytes() {
    // The probe:
    //
    // ```ahk
    // s := StrPut("hello", "UTF-8")
    // ```
    //
    // The answer of the v1.1.37.02: 6. The unit of the `UTF-8`
    // is the byte, and the answer counts the bytes and the terminator.
    let report = run(
        "s := StrPut(\"hello\", \"UTF-8\")\n\
         FileAppend, %s%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6"]);
}

#[test]
fn the_size_of_a_text_without_an_encoding_is_the_size_in_the_encoding_of_the_machine() {
    // The probe:
    //
    // ```ahk
    // s := StrPut("hello")
    // ```
    //
    // The answer of the v1.1.37.02: 6. The encoding of the
    // machine is the `UTF-16` of the build of Unicode, and the answer counts
    // the units of it.
    let report = run(
        "s := StrPut(\"hello\")\n\
         FileAppend, %s%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6"]);
}

#[test]
fn the_size_of_a_text_with_a_name_that_is_not_an_encoding_is_empty() {
    // The probe:
    //
    // ```ahk
    // s := StrPut("hello", "not a variable")
    // ```
    //
    // The answer of the v1.1.37.02: the empty text. The v1
    // does not fail here: it answers the empty text when the parameters are
    // not ones that it takes.
    let report = run(
        "s := StrPut(\"hello\", \"not a variable\")\n\
         FileAppend, %s%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec![""]);
}

// -- the writing of a text -----------------------------------------------------------

#[test]
fn the_writing_of_a_text_answers_the_number_of_the_units_that_were_written() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // n := StrPut("hello world", &buf, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: 12 -- the eleven units of
    // the text and the terminator.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         n := StrPut(\"hello world\", &buf, \"UTF-16\")\n\
         FileAppend, %n%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12"]);
}

#[test]
fn the_writing_of_a_text_at_an_offset_of_a_variable_writes_there() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(st, 16, 0)
    // n := StrPut("XY", &st+4, "UTF-16")
    // t := StrGet(&st+4, "UTF-16")
    // w := StrGet(&st, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: 3, "XY" and the empty
    // text. The address of a variable with an offset is a place inside the
    // memory of it, and the whole memory starts with the zeros that the
    // `VarSetCapacity` left there.
    let report = run(
        "VarSetCapacity(st, 16, 0)\n\
         n := StrPut(\"XY\", &st+4, \"UTF-16\")\n\
         t := StrGet(&st+4, \"UTF-16\")\n\
         w := StrGet(&st, \"UTF-16\")\n\
         r := n \"|\" t \"|[\" w \"]\"\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3|XY|[]"]);
}

#[test]
fn a_text_that_fills_the_length_that_was_asked_for_is_written_without_the_terminator() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // n := StrPut("hello", &buf, 5, "UTF-16")
    // t := StrGet(&buf, 5, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: 5 and "hello". The text is
    // exactly the length that was asked for, and there is no room for the
    // terminator.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         n := StrPut(\"hello\", &buf, 5, \"UTF-16\")\n\
         t := StrGet(&buf, 5, \"UTF-16\")\n\
         r := n \"|\" t\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5|hello"]);
}

#[test]
fn a_text_that_does_not_fit_in_the_length_that_was_asked_for_is_not_written() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // n := StrPut("hello", &buf, 4, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: 0. The text is longer than
    // the room that was given, and nothing is written.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         n := StrPut(\"hello\", &buf, 4, \"UTF-16\")\n\
         FileAppend, %n%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_length_of_zero_is_refused_and_the_answer_is_the_empty_text() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // n := StrPut("hello", &buf, 0, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: the empty text. The
    // `StrPut(str, address, 0)` is not supported by the v1.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         n := StrPut(\"hello\", &buf, 0, \"UTF-16\")\n\
         r := \"[\" n \"]\"\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

// -- the reading of a text -----------------------------------------------------------

#[test]
fn the_reading_of_a_text_gives_the_text_that_was_written() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // StrPut("hello world", &buf, "UTF-16")
    // t := StrGet(&buf, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: "hello world".
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         StrPut(\"hello world\", &buf, \"UTF-16\")\n\
         t := StrGet(&buf, \"UTF-16\")\n\
         FileAppend, %t%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello world"]);
}

#[test]
fn the_reading_without_an_encoding_reads_the_encoding_of_the_machine() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // StrPut("hello world", &buf, "UTF-16")
    // t := StrGet(&buf)
    // ```
    //
    // The answer of the v1.1.37.02: "hello world". The
    // encoding of the machine is the `UTF-16` of the build of Unicode, and
    // the text that was written in the `UTF-16` is read back as it is.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         StrPut(\"hello world\", &buf, \"UTF-16\")\n\
         t := StrGet(&buf)\n\
         FileAppend, %t%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello world"]);
}

#[test]
fn the_reading_with_a_length_reads_that_many_units() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // StrPut("hello world", &buf, "UTF-16")
    // t := StrGet(&buf, 3, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: "hel".
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         StrPut(\"hello world\", &buf, \"UTF-16\")\n\
         t := StrGet(&buf, 3, \"UTF-16\")\n\
         FileAppend, %t%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hel"]);
}

#[test]
fn the_reading_with_a_length_of_zero_is_the_empty_text() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // StrPut("hello", &buf, "UTF-16")
    // t := StrGet(&buf, 0, "UTF-16")
    // ```
    //
    // The answer of the v1.1.37.02: the empty text.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         StrPut(\"hello\", &buf, \"UTF-16\")\n\
         t := StrGet(&buf, 0, \"UTF-16\")\n\
         r := \"[\" t \"]\"\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn the_reading_with_a_name_that_is_not_an_encoding_is_the_empty_text() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // StrPut("hello", &buf, "UTF-16")
    // t := StrGet(&buf, "XXXX")
    // ```
    //
    // The answer of the v1.1.37.02: the empty text. The v1
    // does not fail here: it answers the empty text when the parameters are
    // not ones that it takes.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         StrPut(\"hello\", &buf, \"UTF-16\")\n\
         t := StrGet(&buf, \"XXXX\")\n\
         r := \"[\" t \"]\"\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn the_reading_of_a_text_that_is_not_an_address_is_the_empty_text() {
    // The probe:
    //
    // ```ahk
    // t := StrGet("hello")
    // ```
    //
    // The answer of the v1.1.37.02: the empty text. The source
    // of the `StrGet` of the v1 is the address of the text.
    let report = run(
        "t := StrGet(\"hello\")\n\
         r := \"[\" t \"]\"\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn a_text_that_is_written_in_the_utf8_is_read_back_in_the_utf8() {
    // The probe:
    //
    // ```ahk
    // VarSetCapacity(buf, 100, 0)
    // n := StrPut("hi", &buf, "UTF-8")
    // t := StrGet(&buf, "UTF-8")
    // ```
    //
    // The answer of the v1.1.37.02: 3 and "hi". The unit of
    // the `UTF-8` is the byte, and the answer of the writing counts the two
    // bytes of the text and the terminator.
    let report = run(
        "VarSetCapacity(buf, 100, 0)\n\
         n := StrPut(\"hi\", &buf, \"UTF-8\")\n\
         t := StrGet(&buf, \"UTF-8\")\n\
         r := n \"|\" t\n\
         FileAppend, %r%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3|hi"]);
}

/// The StrPut of the v1 follows the address, the measuring mode and the
/// missing length of the source, and the write of the bytes leaves the
/// length of the variable alone.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-strput.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-strput holds the tree to the same answer.
#[test]
fn v1_strput_address_measuring_mode_and_missing_length_follow_the_source() {
    let report = run(
        r###"out := ""

b1 := ""
VarSetCapacity(b1, 16, 0)
r1 := StrPut("abc", &b1, "UTF-8")
out .= "addr_utf8=" r1 "|" StrLen(b1) "|" StrGet(&b1, "UTF-8") "|" VarSetCapacity(b1) "|" NumGet(&b1, 0, "UInt") "`n"

b2 := ""
VarSetCapacity(b2, 16, 0)
r2 := StrPut("abc", &b2, , "UTF-8")
out .= "missing_len=" r2 "|" StrLen(b2) "|" StrGet(&b2, "UTF-8") "`n"

b3 := ""
VarSetCapacity(b3, 16, 0)
r3 := StrPut("abc", &b3, "UTF-16")
out .= "addr_utf16=" r3 "|" StrLen(b3) "|" StrGet(&b3, "UTF-16") "`n"

b4 := ""
VarSetCapacity(b4, 16, 0)
r4 := StrPut("abc", &b4, "UTF-8")
r5 := StrPut("xy", &b4, 16, "UTF-8")
out .= "overwrite=" r4 "|" r5 "|" StrGet(&b4, "UTF-8") "|" StrLen(b4) "`n"

s1 := ""
r6 := StrPut("abc", s1, "UTF-8")
out .= "noref3=[" r6 "]|" StrLen(s1) "`n"
s2 := ""
r7 := StrPut("abc", s2)
out .= "noref2_empty=[" r7 "]`n"
s3 := "UTF-8"
r8 := StrPut("abc", s3)
out .= "noref2_enc=[" r8 "]`n"
r9 := StrPut("abc", "UTF-8")
out .= "lit_enc=[" r9 "]`n"
r10 := StrPut("abc", "UTF-16")
out .= "lit_utf16=[" r10 "]`n"
r11 := StrPut("abc", 3)
out .= "lit_bad=[" r11 "]`n"

b5 := ""
VarSetCapacity(b5, 16, 0)
r12 := StrPut("", &b5, "UTF-8")
out .= "empty_src=" r12 "|" StrLen(b5) "|" NumGet(&b5, 0, "UInt") "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"addr_utf8=4|0|abc|16|6513249
missing_len=4|0|abc
addr_utf16=4|0|abc
overwrite=4|3|xy|0
noref3=[]|0
noref2_empty=[4]
noref2_enc=[4]
lit_enc=[4]
lit_utf16=[4]
lit_bad=[]
empty_src=1|0|0
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The StrPut of the v1 with a room smaller than the text writes the
/// whole UTF-8 characters that fit and nothing in the UTF-16.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-strput-partial.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-strput-partial holds the tree to the
/// same answer.
#[test]
fn v1_strput_with_a_small_room_writes_the_utf8_characters_that_fit() {
    let report = run(
        r###"out := ""

b0 := ""
VarSetCapacity(b0, 16, 0)
r := StrPut("abcdef", &b0, 4, "UTF-8")
out .= "u8_4=" r "|" NumGet(&b0, 0, "UInt") "|" NumGet(&b0, 4, "UInt") "|" StrGet(&b0, "UTF-8") "`n"

b1 := ""
VarSetCapacity(b1, 16, 0)
r := StrPut("abcdef", &b1, 2, "UTF-8")
out .= "u8_2=" r "|" NumGet(&b1, 0, "UInt") "|" StrGet(&b1, "UTF-8") "`n"

b2 := ""
VarSetCapacity(b2, 16, 0)
r := StrPut("abcdef", &b2, 5, "UTF-8")
out .= "u8_5=" r "|" NumGet(&b2, 0, "UInt") "|" NumGet(&b2, 4, "UInt") "|" StrGet(&b2, "UTF-8") "`n"

b3 := ""
VarSetCapacity(b3, 16, 0)
r := StrPut("abcdef", &b3, 6, "UTF-8")
out .= "u8_6=" r "|" NumGet(&b3, 0, "UInt") "|" NumGet(&b3, 4, "UInt") "|" StrGet(&b3, "UTF-8") "`n"

t := "a" . Chr(0x4E2D) . "b"
b4 := ""
VarSetCapacity(b4, 16, 0)
r := StrPut(t, &b4, 2, "UTF-8")
out .= "mb_2=" r "|" NumGet(&b4, 0, "UInt") "|" StrGet(&b4, "UTF-8") "`n"

b5 := ""
VarSetCapacity(b5, 16, 0)
r := StrPut(t, &b5, 4, "UTF-8")
out .= "mb_4=" r "|" NumGet(&b5, 0, "UInt") "|" NumGet(&b5, 4, "UInt") "`n"

b6 := ""
VarSetCapacity(b6, 16, 0)
r := StrPut("abcdef", &b6, 4, "UTF-16")
out .= "u16_4=" r "|" NumGet(&b6, 0, "UInt") "|" NumGet(&b6, 4, "UInt") "`n"

b7 := ""
VarSetCapacity(b7, 16, 66)
r := StrPut("abcdef", &b7, 4, "UTF-8")
out .= "keep_old=" r "|" NumGet(&b7, 0, "UInt") "|" NumGet(&b7, 4, "UInt") "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"u8_4=0|1684234849|0|abcd
u8_2=0|25185|ab
u8_5=0|1684234849|101|abcde
u8_6=6|1684234849|26213|abcdef
mb_2=0|97|a
mb_4=0|2914575457|0
u16_4=0|0|0
keep_old=0|1684234849|1111638594
"###;
    assert_eq!(report.output.concat(), expected);
}