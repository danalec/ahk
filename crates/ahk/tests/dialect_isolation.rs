//! The dialects do not leak into one another.
//!
//! The tree speaks seven dialects: the v1 family (`v1`, `h1`) and the v2
//! family (`v2`, `v2.1`, `h2`, `ks`, `ks20`). A rule of one family is not a
//! rule of the other, and this file asks every dialect the same questions so
//! that a rule that leaks fails here and not in a script of a user.
//!
//! The questions are of four kinds:
//!
//! - the `StartingPos` of `RegExMatch` and of `RegExReplace`: the v1 family
//!   counts it from the end of the text, and the v2 family counts a positive
//!   one from the one and a negative one from the end;
//! - the target of the `DllCall`: a numeric string of the v1 family is an
//!   address of the machine, and the v2 family takes the address alone;
//! - the `SetEnv` of the v1 family: it writes a variable of the script, and
//!   the `EnvSet` of the same family writes the environment of the machine;
//! - the names a dialect carries: the classes, the built-in variables, the
//!   directives and the methods of one family are not names of the other.
//!
//! The desktop is the test's own: it answers the native calls with an
//! address that it records, it writes the memory it is asked to write, and
//! it records the environment variables that it is asked to set.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that records what a script asks of its machine, and answers the
/// calls into the machine itself.
#[derive(Debug, Default)]
struct TestDesktop {
    /// The addresses a native call was made to, in the order of the calls.
    addresses: Vec<u64>,
    /// The writes into the memory of the machine: the address, and the
    /// number of the bytes that went into it.
    writes: Vec<(u64, usize)>,
    /// The environment variables the machine was asked to write.
    environment: Vec<(String, String)>,
    /// When it is set, the read of a pixel answers the all-ones sentinel
    /// of a read the machine refused, and a copy of a pixel fails with
    /// the failure the isolated desktop answers.
    refused_the_pixel: bool,
    /// Opt-in GUI support for isolated dialect parity tests.
    carries_gui: bool,
    next_ctrl: u64,
}

impl Clipboard for TestDesktop {}
impl Com for TestDesktop {}
impl Desktop for TestDesktop {}
impl Dialogs for TestDesktop {}
impl Files for TestDesktop {}
impl Hotkeys for TestDesktop {}

impl Keyboard for TestDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for TestDesktop {
    fn folders(&mut self) -> Result<ahk::desktop::Folders, String> {
        Ok(ahk::desktop::Folders {
            temp: Some("C:\\Users\\test\\Temp\\".to_string()),
            ..Default::default()
        })
    }
}
impl Network for TestDesktop {}

impl Native for TestDesktop {
    /// A call that names a function of a library finds none here: the test
    /// desktop carries no library, and the failure is the one of a function
    /// that no library carries.
    fn call_native(&mut self, _call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        Err(NativeFailure::no_function(
            "Call to nonexistent function.",
        ))
    }

    /// A call to an address of the machine is the one the test answers: the
    /// address is recorded, and the answer is the number 42.
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        self.addresses.push(address);
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(42),
        })
    }

    /// The library of the machine of the test is always there: the
    /// `#DllLoad` of a script names what the test desktop takes.
    fn load_library(&mut self, _name: &str) -> Result<(), String> {
        Ok(())
    }

    /// The memory of the machine of the test takes every write: the number
    /// of the bytes is recorded, so that a write that did not happen is not
    /// mistaken for one that did.
    fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
        self.writes.push((address, bytes.len()));
        true
    }
}

impl Pictures for TestDesktop {}

impl Pointer for TestDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Processes for TestDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }

    /// The environment of the machine of the test: the write is recorded,
    /// and the answer is the empty text of the variable that was not there.
    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        self.environment.push((name.to_string(), value.to_string()));
        Ok(String::new())
    }
}

impl Screen for TestDesktop {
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
        Ok("#000000".to_string())
    }
    fn the_pixel_read(
        &mut self,
        x: i64,
        y: i64,
    ) -> Result<ahk::desktop::PixelRead, String> {
        if self.refused_the_pixel {
            return Ok(ahk::desktop::PixelRead::Sentinel);
        }
        let colour = self.pixel(x, y)?;
        Ok(ahk::desktop::PixelRead::of_the_colour(&colour).expect("a colour of the test"))
    }
    fn the_pixel_of_a_capture(&mut self, x: i64, y: i64) -> Result<String, String> {
        if self.refused_the_pixel {
            return Err("(6) The handle is invalid.".to_string());
        }
        self.pixel(x, y)
    }
}

impl Sound for TestDesktop {}
impl Timers for TestDesktop {}
impl Windows for TestDesktop {}
impl WindowsChange for TestDesktop {
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        Ok(1)
    }
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_add_with_options(
        &mut self,
        _handle: u64,
        kind: &str,
        _name: &str,
        _text: &str,
        _style: ahk::desktop::TheStyleOfTheV1,
        _place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        if kind.eq_ignore_ascii_case("activex") {
            return Err(format!("the machine has no control of the kind {kind}"));
        }
        self.next_ctrl += 1;
        Ok((self.next_ctrl, format!("{kind}{}", self.next_ctrl)))
    }
    fn gui_place(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _w: Option<i64>,
        _h: Option<i64>,
    ) -> Result<(), String> {
        Ok(())
    }
    fn gui_on_message(
        &mut self,
        _handle: u64,
        _message: i64,
        _callback: &str,
        _on: bool,
    ) -> Result<(), String> {
        Ok(())
    }
    fn v1_gui_open(&mut self, name: &str, _title: &str) -> Result<String, String> {
        Ok(name.to_string())
    }
    fn v1_gui_add(
        &mut self,
        _window: &str,
        kind: &str,
        _variable: &str,
        _text: &str,
        _style: ahk::desktop::TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.next_ctrl += 1;
        Ok((self.next_ctrl, format!("{kind}{}", self.next_ctrl)))
    }
    fn v1_gui_show_without_activating(&mut self, _window: &str, _title: &str) -> Result<(), String> {
        Ok(())
    }
    fn v1_gui_destroy(&mut self, _window: &str) -> Result<(), String> {
        Ok(())
    }
}
impl WindowsRead for TestDesktop {
    fn carries_the_gui(&mut self) -> bool {
        self.carries_gui
    }
    fn v1_gui_window_handle(&mut self, _window: &str) -> Result<i64, String> {
        Ok(2001)
    }
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        Ok(Vec::new())
    }
    fn control_text(
        &mut self,
        _control: &str,
        _title: &str,
    ) -> Result<ahk::desktop::ControlAnswer, String> {
        Ok(ahk::desktop::ControlAnswer::NoSuchWindow)
    }
}

/// The dialects of the family of the v1.
const THE_V1_FAMILY: &[fn() -> &'static dyn Dialect] = &[dialect::v1, dialect::h1];

/// The dialects that follow the rules of the v2.
const THE_V2_FAMILY: &[fn() -> &'static dyn Dialect] =
    &[dialect::v2, dialect::v2_1, dialect::h2, dialect::ks, dialect::ks_20];

/// The dialects that carry the extensions of KeySharp.
const THE_KEYSHARP: &[fn() -> &'static dyn Dialect] = &[dialect::ks, dialect::ks_20];

/// The dialects of the v2 that carry the extension of the v2.1 and not the
/// one of KeySharp.
const THE_V2_WITHOUT_THE_EXTENSIONS: &[fn() -> &'static dyn Dialect] =
    &[dialect::v2, dialect::v2_1, dialect::h2];

/// The dialects of the v2 that carry neither extension.
const THE_V2_AND_THE_H2: &[fn() -> &'static dyn Dialect] = &[dialect::v2, dialect::h2];

/// The report of a script in a dialect, and what the desktop saw.
fn run(source: &str, the_dialect: &'static dyn Dialect) -> (Report, TestDesktop) {
    let statements = ahk::parse_with(source, the_dialect).expect("the script parses");
    let mut desktop = TestDesktop::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(the_dialect)
        .run(&statements);
    (report, desktop)
}

/// The text that the script wrote to the standard output.
fn output(report: &Report) -> String {
    report.output.concat()
}

/// Whether the dialect refuses the script when it reads it.
fn the_load_refuses(source: &str, the_dialect: &'static dyn Dialect) -> bool {
    ahk::parse_with(source, the_dialect).is_err()
}

/// The `i64::MIN` of a limit is no overflow: the run finishes, and a limit
/// that does not go positive replaces every match.
fn the_least_number_answers(the_script: &str, the_dialect: &'static dyn Dialect) {
    let (report, _) = run(the_script, the_dialect);
    assert!(
        report.ok,
        "{}: the least number: {:?}",
        the_dialect.name(),
        report.error
    );
    assert_eq!(
        output(&report),
        "XXX",
        "{}: the least number replaces every match",
        the_dialect.name()
    );
}

/// The names of the classes of the v2, and the names that the v1 knows as a
/// variable of the script and as nothing else.
const THE_CLASSES_OF_THE_V2: &[&str] = &[
    "Map", "Buffer", "Error", "File", "String", "Integer", "Float", "Func", "Class", "Array",
    "Object",
];

/// The names of the variables that only the v2 family carries.
const THE_VARIABLES_OF_THE_V2: &[&str] = &[
    "A_AllowMainWindow",
    "A_HotkeyInterval",
    "A_HotkeyModifierTimeout",
    "A_MaxHotkeysPerInterval",
    "A_MenuMaskKey",
    "A_TrayMenu",
];

// -- the positions of a regular expression -----------------------------------

/// The `StartingPos` is the one of the family of the dialect.
#[test]
fn regex_starting_pos_is_dialect_isolated() {
    // The v1 counts the place from the end of the text: the `-1` is the
    // second character of "abc" and the `0` is the third, so the search
    // starts on the "b" and on the "c".
    let the_script = r#"
p1 := RegExMatch("abc", ".", m1, -1)
p2 := RegExMatch("abc", ".", m2, 0)
s1 := RegExReplace("abc", ".", "X", , , -1)
s2 := RegExReplace("abc", ".", "X", , , 0)
FileAppend, % p1 . "|" . m1 . "|" . p2 . "|" . m2 . "|" . s1 . "|" . s2, *
"#;
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the positions of the v1: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "2|b|3|c|aXX|abX",
            "{}: the positions of the v1",
            the_dialect.name()
        );
    }

    // The v2 counts a positive place from the one and a negative one from
    // the end of the text: the `-3` is the first character of "abc", the
    // `-1` is the third, and the `0` and the `4` are past the text.
    let the_script = r#"
a1 := RegExMatch("abc", ".", &o, -3)
c1 := a1 . ":" . o[0]
a2 := RegExMatch("abc", ".", &o, -2)
c2 := a2 . ":" . o[0]
a3 := RegExMatch("abc", ".", &o, -1)
c3 := a3 . ":" . o[0]
a4 := RegExMatch("abc", ".", &o, 0)
a5 := RegExMatch("abc", ".", &o, 1)
c5 := a5 . ":" . o[0]
a6 := RegExMatch("abc", ".", &o, 2)
c6 := a6 . ":" . o[0]
a7 := RegExMatch("abc", ".", &o, 3)
c7 := a7 . ":" . o[0]
a8 := RegExMatch("abc", ".", &o, 4)
FileAppend(c1 . "|" . c2 . "|" . c3 . "|" . a4 . "|" . c5 . "|" . c6 . "|" . c7 . "|" . a8, "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the places of the match: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "1:a|2:b|3:c|0|1:a|2:b|3:c|0",
            "{}: the places of the match",
            the_dialect.name()
        );
    }

    // The replacement follows the same places.
    let the_script = r#"
s1 := RegExReplace("abc", ".", "X", , , -3)
s2 := RegExReplace("abc", ".", "X", , , -2)
s3 := RegExReplace("abc", ".", "X", , , -1)
s4 := RegExReplace("abc", ".", "X", , , 0)
s5 := RegExReplace("abc", ".", "X", , , 1)
s6 := RegExReplace("abc", ".", "X", , , 2)
s7 := RegExReplace("abc", ".", "X", , , 3)
s8 := RegExReplace("abc", ".", "X", , , 4)
FileAppend(s1 . "|" . s2 . "|" . s3 . "|" . s4 . "|" . s5 . "|" . s6 . "|" . s7 . "|" . s8, "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the places of the replacement: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "XXX|aXX|abX|abc|XXX|aXX|abX|abc",
            "{}: the places of the replacement",
            the_dialect.name()
        );
    }

    // The end of the text is the place four whatever the place that is
    // asked for is, and the place that is past the end of the text is the
    // end of the text and not a refusal.
    let the_script = r#"
m := RegExMatch("abc", "$", &o1, -4) . RegExMatch("abc", "$", &o2, -1)
m := m . RegExMatch("abc", "$", &o3, 0) . RegExMatch("abc", "$", &o4, 1)
m := m . RegExMatch("abc", "$", &o5, 3) . RegExMatch("abc", "$", &o6, 4)
m := m . RegExMatch("abc", "$", &o7, 5)
r := RegExReplace("abc", "$", "X", , , -4) . RegExReplace("abc", "$", "X", , , -1)
r := r . RegExReplace("abc", "$", "X", , , 0) . RegExReplace("abc", "$", "X", , , 1)
r := r . RegExReplace("abc", "$", "X", , , 3) . RegExReplace("abc", "$", "X", , , 4)
r := r . RegExReplace("abc", "$", "X", , , 5)
FileAppend(m . "|" . r, "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the end of the text: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            format!("4444444|{}", "abcX".repeat(7)),
            "{}: the end of the text",
            the_dialect.name()
        );
    }

    // The number of a replacement is `i64::MIN`: the arithmetic of the tree
    // must not overflow, and a number that does not go negative replaces
    // every match. The two families write the same call in their own
    // grammar: the command form of the v1, and the call of the v2.
    let the_call = "RegExReplace(\"abc\", \".\", \"X\", , -9223372036854775808)";
    for build in THE_V1_FAMILY {
        let the_script = format!("FileAppend, % {the_call}, *\n");
        the_least_number_answers(&the_script, build());
    }
    for build in THE_V2_FAMILY {
        let the_script = format!("FileAppend({the_call}, \"*\")\n");
        the_least_number_answers(&the_script, build());
    }
}

// -- the target of a native call ---------------------------------------------

/// The target of a `DllCall` that is a numeric string is an address of the
/// machine in the v1 family, and the v2 family takes the number alone.
#[test]
fn dllcall_numeric_string_target_is_v1_only() {
    // The v1 reads a text that is a number of at least 65536 as an address
    // of the machine, in the decimal and in the hex spelling, with or
    // without the spaces around it. The text that is a smaller number is
    // not an address: it is a name of a function that no library carries,
    // and the v1 answers the -4 of the `ErrorLevel`.
    let the_script = r#"
r1 := DllCall("70000", "UInt")
e1 := ErrorLevel
r2 := DllCall("0x11170", "UInt")
e2 := ErrorLevel
r3 := DllCall("  0x11170  ", "UInt")
e3 := ErrorLevel
r4 := DllCall("100", "UInt")
e4 := ErrorLevel
FileAppend, % "[" . r1 . "]" . e1 . "[" . r2 . "]" . e2 . "[" . r3 . "]" . e3 . "[" . r4 . "]" . e4, *
"#;
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, desktop) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the address of a `DllCall`: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "[42]0[42]0[42]0[]-4",
            "{}: the address of a `DllCall`",
            the_dialect.name()
        );
        assert_eq!(
            desktop.addresses,
            [70000, 70000, 70000],
            "{}: the addresses the machine was called at",
            the_dialect.name()
        );
    }

    // The v2 takes a text that is a number as the name of a function that
    // no library carries: the call fails, and the machine is not asked for
    // an address.
    for text in ["70000", "0x11170"] {
        let the_script = format!("DllCall(\"{text}\", \"UInt\")\n");
        for build in THE_V2_FAMILY {
            let the_dialect = build();
            let (report, desktop) = run(&the_script, the_dialect);
            assert!(
                !report.ok,
                "{}: the text {text} is not an address of this dialect",
                the_dialect.name()
            );
            assert!(
                desktop.addresses.is_empty(),
                "{}: the text {text} is not an address of this dialect",
                the_dialect.name()
            );
        }
    }

    // The number itself is an address of the v2 family.
    let the_script = r#"
r := DllCall(70000, "UInt")
FileAppend(r, "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, desktop) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the number of a `DllCall`: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(output(&report), "42", "{}", the_dialect.name());
        assert_eq!(
            desktop.addresses,
            [70000],
            "{}: the address the machine was called at",
            the_dialect.name()
        );
    }
}

// -- the two writers of a name -----------------------------------------------

/// The `SetEnv` of the v1 family writes a variable of the script, and the
/// `EnvSet` of the same family writes the environment of the machine.
#[test]
fn v1_setenv_writes_script_variable_not_os_env() {
    let the_script = r#"
SetEnv, MyLocalVar, hello world
SetEnv, EmptyVar
FileAppend, % "[" . MyLocalVar . "][" . EmptyVar . "]", *
"#;
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, desktop) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the `SetEnv` of the script: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "[hello world][]",
            "{}: the variable of the script that the `SetEnv` writes",
            the_dialect.name()
        );
        assert!(
            desktop.environment.is_empty(),
            "{}: the `SetEnv` writes no variable of the machine",
            the_dialect.name()
        );
    }

    let the_script = r#"
EnvSet, RealEnvVar, val
FileAppend, % "done", *
"#;
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, desktop) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the `EnvSet` of the machine: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            desktop.environment,
            [("RealEnvVar".to_string(), "val".to_string())],
            "{}: the variable of the machine that the `EnvSet` writes",
            the_dialect.name()
        );
    }
}

// -- the error level ---------------------------------------------------------

/// The v2 family has no `ErrorLevel`: a name that a built-in writes inside
/// itself is not a variable of the script.
#[test]
fn v2_family_never_pollutes_errorlevel() {
    // The `KeyWait` of the test desktop fails, because the desktop cannot
    // tell which keys are down, and the `try` takes the failure: what is
    // asked here is what the failure left behind.
    let the_script = r#"
try {
    KeyWait("Shift", "T0.01")
}
FileAppend(IsSet(ErrorLevel), "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the `ErrorLevel` of a failure: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "0",
            "{}: the v2 has no `ErrorLevel`",
            the_dialect.name()
        );
    }
}

// -- the names of the classes ------------------------------------------------

/// The classes of the v2 are not names of the v1: an unassigned one is the
/// empty text of a variable, and the class of the script is still a class.
#[test]
fn v1_does_not_leak_v2_builtin_classes() {
    let mut the_script = String::from("class MyV1Class {\n    static x := 7\n}\nout := \"\"\n");
    for name in THE_CLASSES_OF_THE_V2 {
        the_script.push_str(&format!("out := out . \"[\" . {name} . \"]\"\n"));
    }
    the_script.push_str("out := out . \"|\"\n");
    for name in THE_CLASSES_OF_THE_V2 {
        the_script.push_str(&format!("out := out . ({name} ? 1 : 0)\n"));
    }
    the_script.push_str("out := out . \"|\" . MyV1Class.x\n");
    the_script.push_str("FileAppend, % out, *\n");

    let the_answer = format!(
        "{}|{}|7",
        "[]".repeat(THE_CLASSES_OF_THE_V2.len()),
        "0".repeat(THE_CLASSES_OF_THE_V2.len())
    );
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, _) = run(&the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the classes of the v2 in the v1: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            the_answer,
            "{}: the classes of the v2 in the v1",
            the_dialect.name()
        );
    }

    // The v2 answers the class of every one of them.
    let the_script = r#"
FileAppend(Type(Map) . "|" . Type(Buffer) . "|" . Type(Error), "*")
"#;
    for build in THE_V2_FAMILY {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the classes of the v2: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            "Class|Class|Class",
            "{}: the classes of the v2",
            the_dialect.name()
        );
    }
}

// -- the names of the variables ----------------------------------------------

/// The built-in variables of one family are not names of the other.
#[test]
fn v1_does_not_leak_v2_only_builtin_variables_or_bare_names() {
    // The names of the v2 are variables of the script in the v1: the read
    // of one that was not assigned is the empty text, and the write of one
    // is the write of a variable.
    let mut the_script = String::new();
    for name in THE_VARIABLES_OF_THE_V2 {
        the_script.push_str(&format!("out := out . \"[\" . {name} . \"]\"\n"));
    }
    the_script.push_str("A_TrayMenu := \"custom\"\n");
    the_script.push_str(
        "out := out . \"|\" . IsSet(temp) . IsSet(index) . IsSet(space) . IsSet(now)\n",
    );
    the_script.push_str("temp := 123\n");
    the_script.push_str("out := out . \"|\" . A_TrayMenu . \"|\" . temp\n");
    let the_script = format!("out := \"\"\n{the_script}FileAppend, % out, *\n");

    let the_answer = format!(
        "{}|0000|custom|123",
        "[]".repeat(THE_VARIABLES_OF_THE_V2.len())
    );
    for build in THE_V1_FAMILY {
        let the_dialect = build();
        let (report, _) = run(&the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the variables of the v2 in the v1: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(
            output(&report),
            the_answer,
            "{}: the variables of the v2 in the v1",
            the_dialect.name()
        );
    }

    // The variables the v2.1 carries are there, and the bare names that
    // look like them are not.
    let the_script = r#"
FileAppend(IsSet(A_HotIf) . IsSet(A_KeybdHookInstalled) . IsSet(A_MouseHookInstalled), "*")
"#;
    let (report, _) = run(the_script, dialect::v2_1());
    assert!(
        report.ok,
        "the v2.1 of the variables: {:?}",
        report.error
    );
    assert_eq!(output(&report), "111", "the variables of the v2.1");

    let the_script = r#"
FileAppend(IsSet(keybdhookinstalled) . IsSet(mousehookinstalled) . Type(hotif), "*")
"#;
    let (report, _) = run(the_script, dialect::v2_1());
    assert!(
        report.ok,
        "the v2.1 of the bare names: {:?}",
        report.error
    );
    // `HotIf` is the built-in function (Type == "Func"), never the `A_HotIf` variable.
    assert_eq!(output(&report), "00Func", "the bare names of the v2.1");

    // The bare name is not a variable at all: the read of it throws.
    for name in ["keybdhookinstalled", "mousehookinstalled"] {
        let the_script = format!("x := {name}\n");
        let (report, _) = run(&the_script, dialect::v2_1());
        assert!(
            !report.ok,
            "the v2.1 reads the unassigned `{name}` as a value"
        );
    }

    // The KeySharp dialects carry the separator and the newline, and not
    // the bare names that the tree keeps for them.
    for build in THE_KEYSHARP {
        let the_dialect = build();
        let (report, _) = run(
            "FileAppend(IsSet(A_DirSeparator) . IsSet(A_NewLine), \"*\")\n",
            the_dialect,
        );
        assert!(
            report.ok,
            "{}: the variables of the separator: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(output(&report), "11", "{}", the_dialect.name());

        let (report, _) = run(
            concat!(
                "FileAppend(IsSet(dirseparator) . IsSet(newline) . IsSet(timers)",
                " . IsSet(modules), \"*\")\n"
            ),
            the_dialect,
        );
        assert!(
            report.ok,
            "{}: the bare names of the separator: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(output(&report), "0000", "{}", the_dialect.name());
    }
}

// -- the directives ----------------------------------------------------------

/// The directives that the v2 carries, and the v1 refuses when it reads the
/// script.
const THE_V2_ONLY_DIRECTIVES: &[&str] = &[
    "#DllLoad \"kernel32.dll\"",
    "#HotIf",
    "#HotIfTimeout 1000",
    "#SuspendExempt",
];

/// A directive of the v2 is refused by the v1 when the script loads.
#[test]
fn v1_rejects_v2_only_directives() {
    for directive in THE_V2_ONLY_DIRECTIVES {
        let the_script = format!("{directive}\nFileAppend(\"ok\", \"*\")\n");
        for build in THE_V1_FAMILY {
            let the_dialect = build();
            assert!(
                the_load_refuses(&the_script, the_dialect),
                "{}: the directive {directive} is not a directive of this dialect",
                the_dialect.name()
            );
        }
        let (report, _) = run(&the_script, dialect::v2());
        assert!(report.ok, "v2: the directive {directive}: {:?}", report.error);
        assert_eq!(output(&report), "ok", "v2: the directive {directive}");
    }
}

// -- the methods and the classes of the extensions ---------------------------

/// The methods and the classes that one dialect adds are not names of the
/// dialects that do not carry them.
#[test]
fn dialect_extension_methods_and_classes_do_not_leak() {
    // The `Show` of an `Error` is of the v2.1.
    let the_script = r#"
e := Error("x")
e.Show()
FileAppend("shown", "*")
"#;
    let (report, _) = run(the_script, dialect::v2_1());
    assert!(
        report.ok,
        "the v2.1 shows an error: {:?}",
        report.error
    );
    // `e.Show()` writes the error message to the report output in headless mode.
    assert_eq!(output(&report), "xshown", "the v2.1 shows an error");
    for build in THE_V2_AND_THE_H2 {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            !report.ok,
            "{}: the `Show` of an `Error` is a method of the v2.1",
            the_dialect.name()
        );
    }

    // The `StartsWith` and the `EndsWith` of a text are of the KeySharp
    // dialects.
    let the_script = r#"
FileAppend("hello".StartsWith("he") . "|" . "hello".EndsWith("lo"), "*")
"#;
    for build in THE_KEYSHARP {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the methods of a text: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(output(&report), "1|1", "{}", the_dialect.name());
    }
    for build in THE_V2_WITHOUT_THE_EXTENSIONS {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            !report.ok,
            "{}: the methods of a text are of the KeySharp dialects",
            the_dialect.name()
        );
    }

    // The members that KeySharp adds to the `InputHook` are of its dialects.
    let the_script = r#"
ih := InputHook()
FileAppend(ih.BufferLengthMax, "*")
"#;
    for build in THE_KEYSHARP {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            report.ok,
            "{}: the length of the buffer of the `InputHook`: {:?}",
            the_dialect.name(),
            report.error
        );
        assert_eq!(output(&report), "1023", "{}", the_dialect.name());
    }
    for build in THE_V2_WITHOUT_THE_EXTENSIONS {
        let the_dialect = build();
        let (report, _) = run(the_script, the_dialect);
        assert!(
            !report.ok,
            "{}: the length of the buffer of the `InputHook` is a member of the KeySharp dialects",
            the_dialect.name()
        );
    }

    // The number of the KeySharp is a typed scalar class (`Int32(77)` -> `.Value`),
    // the number of the v2.1 is a struct class (rejecting KeySharp's `Int32.At`),
    // and the v2 has no `Int32` class at all.
    let ks_script = r#"
n := Int32(77)
FileAppend(Type(Int32) . "|" . Type(n) . "|" . n.Size, "*")
"#;
    let (report, _) = run(ks_script, dialect::ks());
    assert!(
        report.ok,
        "the KeySharp number: {:?}",
        report.error
    );
    assert_eq!(
        output(&report),
        "Class|Int32|4",
        "the KeySharp number constructs a typed scalar class"
    );

    let (report, _) = run("FileAppend(Type(Int32), \"*\")\n", dialect::v2_1());
    assert!(report.ok, "the v2.1 number: {:?}", report.error);
    assert_eq!(output(&report), "Class", "the v2.1 carries Int32 as a struct class");

    let (report, _) = run("x := Int32.At(1)\n", dialect::v2_1());
    assert!(
        !report.ok,
        "the v2.1 Int32.At(1) fails as a struct lookup, not KeySharp's scalar class"
    );
    assert!(
        report
            .error
            .as_deref()
            .is_some_and(|e| e.contains("no struct at address")),
        "expected v2.1 struct-at-address error, got: {:?}",
        report.error
    );

    let (report, _) = run("FileAppend(Type(Int32), \"*\")\n", dialect::v2());
    assert!(
        !report.ok,
        "the v2 carries no class of the numbers of the two extensions"
    );

    // The ks dialect carries the names of both extensions: the `Throw` of
    // the function of KeySharp, and the `Type` of the v2.1 that takes no
    // parameter at all.
    let the_script = r#"
caught := "none"
try {
    Throw("boom")
} catch Any {
    caught := "thrown"
}
FileAppend(caught . "|" . Type(), "*")
"#;
    let (report, _) = run(the_script, dialect::ks());
    assert!(report.ok, "the ks dialect of both: {:?}", report.error);
    assert!(
        output(&report).starts_with("thrown|"),
        "the ks dialect carries the `Throw` of KeySharp and the `Type` of the v2.1: {}",
        output(&report)
    );

    // The `#Requires` of the two forks names the fork.
    for name in ["h1", "h2"] {
        let source = format!("#Requires {name}\n");
        let asked = ahk::dialect::the_dialect_of_the_source(&source);
        let asked = asked.unwrap_or_else(|| panic!("#Requires {name} names a dialect"));
        assert_eq!(
            asked.the_name_to_parse_again(),
            name,
            "#Requires {name} selects the fork it names"
        );
        assert!(
            ahk::parse_with(&source, asked).is_ok(),
            "#Requires {name} parses in the dialect it selects"
        );
    }

    // The names of the numbers of the structs of the v2.1 are the types of
    // a write into the memory of an address. The v2 has no struct of them.
    let the_script = r#"
NumPut("Int32", 1, 0x200000000, 0)
FileAppend("written", "*")
"#;
    let (report, desktop) = run(the_script, dialect::v2_1());
    assert!(
        report.ok,
        "the v2.1 writes the number of a struct: {:?}",
        report.error
    );
    assert_eq!(output(&report), "written", "the v2.1 writes the number of a struct");
    assert_eq!(
        desktop.writes,
        [(0x2_0000_0000, 4)],
        "the v2.1 writes the four bytes of the `Int32` at the address it was given"
    );

    let (report, desktop) = run(the_script, dialect::v2());
    assert!(
        !report.ok,
        "the v2 has no struct whose number is `Int32`"
    );
    assert!(
        desktop.writes.is_empty(),
        "the v2 writes nothing at an address for a type it does not know"
    );
}

#[test]
fn dialect_id_is_distinct_and_roundtrips_for_all_seven_dialects() {
    use std::collections::BTreeSet;
    let mut seen_ids = BTreeSet::new();
    let mut seen_names = BTreeSet::new();
    for id in dialect::DialectId::ALL {
        let d = dialect::by_id(id);
        assert_eq!(d.id(), id);
        assert_eq!(d.the_name_to_parse_again(), id.as_str());
        assert!(seen_ids.insert(id.as_str()));
        assert!(seen_names.insert(d.the_name_to_parse_again()));
        assert_eq!(d.is_the_v1(), id.is_v1_family());
        assert_eq!(d.is_keysharp(), id.is_keysharp());
    }
    assert_eq!(seen_ids.len(), dialect::DialectId::ALL.len());
    assert_eq!(seen_names.len(), dialect::DialectId::ALL.len());
}

#[test]
fn v1_directive_allowlist_blocks_all_v2_v21_h2_only_directives() {
    for d in THE_V1_FAMILY {
        let inst = d();
        for dir in [
            "DllLoad",
            "HotIf",
            "HotIfTimeout",
            "SuspendExempt",
            "Module",
            "Import",
            "StructPack",
            "DefineDefaultObjectValue",
        ] {
            assert!(
                !inst.carries_directive(dir),
                "{} must not carry v2/v2.1/h2-only directive #{dir}",
                inst.the_name_to_parse_again()
            );
        }
    }
}

#[test]
fn v1_variable_allowlist_blocks_all_v2_v21_ks_only_variables() {
    let v1 = dialect::v1();
    for var in [
        "A_TrayMenu",
        "A_AllowMainWindow",
        "A_HotIf",
        "A_KeybdHookInstalled",
        "A_MouseHookInstalled",
        "A_NowMS",
        "A_DirSeparator",
        "A_Modules",
    ] {
        assert!(
            !v1.carries_variable(var),
            "v1 carries_variable({var}) must be false"
        );
        assert!(
            !v1.carries_variable_at_run_time(var),
            "v1 carries_variable_at_run_time({var}) must be false"
        );
    }
}

#[test]
fn h1_extension_variables_work_in_h1_without_leaking_into_vanilla_v1() {
    assert!(!dialect::v1().carries_variable_at_run_time("A_MemoryModule"));
    assert!(dialect::h1().carries_variable_at_run_time("A_MemoryModule"));

    let (v1_report, _) = run("FileAppend, % \"[\" A_MemoryModule \"]\", *\n", dialect::v1());
    assert!(v1_report.ok, "{:?}", v1_report.error);
    assert_eq!(output(&v1_report), "[]");

    let (h1_report, _) = run("FileAppend, % \"[\" A_MemoryModule \"]\", *\n", dialect::h1());
    assert!(h1_report.ok, "{:?}", h1_report.error);
    assert_eq!(output(&h1_report), "[0]");
}

/// Measured on AutoHotkey v1.1.37.02 vs v2.0.33:
/// In v1, quoted string literals and `.` concatenation operands inside `?:`, `!`, `&&`, `||`
/// are `SYM_STRING` (truthy when non-empty, even `"0"`), whereas variables holding `"0"` and
/// `if ("0")` statement conditions evaluate false (`0`). In v2 / v2.1, `"0"` is false everywhere.
#[test]
fn v1_quoted_string_ternary_truthiness_does_not_leak_into_v2() {
    let v1_script = r#"
z := "0"
a := ("0" ? 1 : 0)
b := (("0") ? 1 : 0)
c := ("0" . "" ? 1 : 0)
d := (z ? 1 : 0)
e := 0
if ("0")
    e := 1
FileAppend, % a "|" b "|" c "|" d "|" e, *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (report, _) = run(v1_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "1|1|1|0|0",
            "{}: v1 ternary string-operand truthiness",
            inst.the_name_to_parse_again()
        );
    }

    let v2_script = r#"
z := "0"
a := ("0" ? 1 : 0)
b := ("0" . "" ? 1 : 0)
c := (z ? 1 : 0)
d := 0
if ("0")
    d := 1
FileAppend(a "|" b "|" c "|" d, "*")
"#;
    for build in THE_V2_FAMILY {
        let inst = build();
        let (report, _) = run(v2_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "0|0|0|0",
            "{}: v2 family string truthiness must stay false for \"0\"",
            inst.the_name_to_parse_again()
        );
    }
}

/// Measured on AutoHotkey v1.1.37.02 vs v2.0.33:
/// - In v1, `ErrorLevel` is always a global built-in variable even inside assume-local functions,
///   and `Object(k1, v1, ...)` populates keys/pointer roundtrips/odd->"".
/// - In v2, `ErrorLevel` is not a built-in variable and `Object()` takes 0 arguments.
#[test]
fn v1_errorlevel_inside_functions_and_object_constructor_isolated_from_v2() {
    let v1_script = r#"
f() {
    x := "aba"
    StringReplace, out, x, a, Z, UseErrorLevel
    a := ErrorLevel
    ErrorLevel := 55
    return a . ":" . ErrorLevel
}
r := f()
o1 := Object(1, "int", "1", "str")
o2 := Object("a", 1, "b")
o3 := Object("base", {x: 9})
p := Object(o1)
back := Object(p)
FileAppend, % r "|" ErrorLevel "|" o1.Count() ":" o1[1] ":" o1["1"] "|[" o2 "]|" o3.x "|" (back == o1), *, UTF-8
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (report, _) = run(v1_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "2:55|55|2:int:str|[]|9|1",
            "{}: v1 ErrorLevel inside functions + Object()",
            inst.the_name_to_parse_again()
        );
    }

    for build in THE_V2_FAMILY {
        let inst = build();
        let (el_report, _) = run("f() => ErrorLevel\nf()\n", inst);
        assert!(
            !el_report.ok,
            "{}: ErrorLevel must remain unset/non-builtin in v2 family",
            inst.the_name_to_parse_again()
        );
        let (obj_report, _) = run("o := Object(1, \"int\")\n", inst);
        assert!(
            !obj_report.ok,
            "{}: v2 Object(1, \"int\") must fail arity check",
            inst.the_name_to_parse_again()
        );
    }
}

/// Measured on AutoHotkey v1.1.37.02 vs v2.0.33:
/// - In v1, quoted string literals keep their `SYM_STRING` tag across ternary branches and groups
///   in boolean expressions (`&&`, `!`, ternary conditions): `((0 ? 5 : "0") && 6)` is `1`,
///   `((1 ? "0" : 5) ? "T" : "F")` is `"T"`, `!(0 ? 1 : "0")` is `0`, while variable `v := "0"` is
///   falsy (`0`).
/// - In v2, `"0"` is always falsy (`0`, `"F"`, `1`, `0`).
#[test]
fn v1_ternary_quoted_string_truthiness_isolated_from_v2() {
    let v1_script = r#"
v := "0"
a := ((0 ? 5 : "0") && 6)
b := ((1 ? "0" : 5) ? "T" : "F")
c := (!(0 ? 1 : "0"))
d := ((0 ? 1 : v) && 1)
FileAppend, % a "|" b "|" c "|" d, *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (report, _) = run(v1_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "1|T|0|0",
            "{}: v1 ternary SYM_STRING truthiness",
            inst.the_name_to_parse_again()
        );
    }

    let v2_script = r#"
v := "0"
a := ((0 ? 5 : "0") && 6)
b := ((1 ? "0" : 5) ? "T" : "F")
c := (!(0 ? 1 : "0"))
d := ((0 ? 1 : v) && 1)
FileAppend a "|" b "|" c "|" d, "*"
"#;
    for build in THE_V2_FAMILY {
        let inst = build();
        let (report, _) = run(v2_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "0|F|1|0",
            "{}: v2 string \"0\" must stay falsy in ternary",
            inst.the_name_to_parse_again()
        );
    }
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - In v2 / v2.1+, default parameter expressions evaluate sequentially left-to-right
///   in the callee's scope/closure (never reading the caller's locals), can reference
///   earlier parameters (including `&ByRef` and v2.1 `?` optional params), and still
///   see the caller's `A_ThisFunc`.
/// - In v1, literal defaults remain unaffected.
#[test]
fn v2_and_v21_default_params_callee_scope_isolated_from_v1() {
    let v2_script = r#"
g := 100
f(a := g, b := a + 1, c := A_ThisFunc) {
    return a ":" b ":" c
}
caller() {
    g := 999
    a := 888
    return f() "|" f(5)
}
byref_fn(&x, y := x * 10) {
    x += 1
    return x ":" y
}
make(k) {
    return (a := k, b := a + k) => a ":" b
}
class Box {
    __New(v) => this.v := v
    Calc(a := this.v, b := a * 2, c := A_ThisFunc) => a ":" b ":" c
}
mcaller() => Box(7).Calc()
n := 7
fn := make(5)
FileAppend(caller() "|" byref_fn(&n) ":" n "|" fn() "|" fn(20) "|" mcaller(), "*")
"#;
    for inst in [dialect::v2(), dialect::v2_1()] {
        let (report, _) = run(v2_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(
            output(&report),
            "100:101:caller|5:6:caller|8:70:8|5:10|20:25|7:14:mcaller",
            "{}: default parameter callee scope",
            inst.the_name_to_parse_again()
        );
    }

    let v21_optional = r#"
f(a?, b := IsSet(a) ? a * 2 : 99) => (IsSet(a) ? a : "U") ":" b
FileAppend(f() "|" f(7) "|" f(unset), "*")
"#;
    let (report, _) = run(v21_optional, dialect::v2_1());
    assert!(report.ok, "v2.1 optional default: {:?}", report.error);
    assert_eq!(output(&report), "U:99|7:14|U:99");

    let v1_script = r#"
f(a := 10, b := "ok") {
    return a . ":" . b
}
FileAppend, % f() "|" f(5), *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (report, _) = run(v1_script, inst);
        assert!(report.ok, "{}: {:?}", inst.the_name_to_parse_again(), report.error);
        assert_eq!(output(&report), "10:ok|5:ok");
    }
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - `OnError` fires once per unhandled error, never once per unwinding stack frame.
/// - `try { ... } finally { ... }` without `catch` does not suppress `OnError`:
///   `OnError` runs at the failure site before `finally`, and returning `-1` continues
///   inside `try`.
/// - Recursion limit triggers `OnError(e, "ExitApp")` once even inside `try/catch`.
#[test]
fn onerror_single_fire_try_finally_and_recursion_across_dialects() {
    let v2_stack = r#"
OnError((e, m) => (FileAppend("ERR:" m ":" Type(e) "|", "*"), 1))
c() => 1 // 0
b() => c()
a() => b()
a()
FileAppend("AFTER", "*")
"#;
    let v2_finally_hide = r#"
OnError((e, m) => (FileAppend("ERR:" m ":" Type(e) "|", "*"), 1))
c() {
    try {
        x := 1 // 0
    } finally {
        FileAppend("FIN", "*")
    }
}
b() => c()
b()
"#;
    let v2_finally_cont = r#"
OnError((e, m) => (FileAppend("ERR:" m ":" Type(e) "|", "*"), -1))
c() {
    try {
        x := 1 // 0
        FileAppend("CONT|", "*")
    } finally {
        FileAppend("FIN|", "*")
    }
}
b() => c()
b()
FileAppend("DONE", "*")
"#;
    let v2_recursion = r#"
OnError((e, m) => (FileAppend("ERR:" m ":" Type(e) ":" e.Message, "*"), 1))
rec() => rec()
try {
    rec()
} catch as e {
    FileAppend("CAUGHT", "*")
}
"#;
    for inst in [dialect::v2(), dialect::v2_1()] {
        let (r1, _) = run(v2_stack, inst);
        assert_eq!(output(&r1), "ERR:Return:ZeroDivisionError|", "{}", inst.the_name_to_parse_again());

        let (r2, _) = run(v2_finally_hide, inst);
        assert_eq!(output(&r2), "ERR:Return:ZeroDivisionError|FIN", "{}", inst.the_name_to_parse_again());

        let (r3, _) = run(v2_finally_cont, inst);
        assert!(r3.ok, "{}: {:?}", inst.the_name_to_parse_again(), r3.error);
        assert_eq!(output(&r3), "ERR:Return:ZeroDivisionError|CONT|FIN|DONE", "{}", inst.the_name_to_parse_again());

        let r4 = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let mut desktop = TestDesktop::default();
                let statements = ahk::parse_with(v2_recursion, inst).expect("parses");
                Runtime::new(&mut desktop, Duration::from_secs(10))
                    .with_dialect(inst)
                    .with_stack_budget(4 * 1024 * 1024)
                    .run(&statements)
            })
            .expect("spawn")
            .join()
            .expect("join");
        assert_eq!(
            output(&r4),
            "ERR:ExitApp:Error:Function recursion limit exceeded.",
            "{}",
            inst.the_name_to_parse_again()
        );
    }

    let v1_stack = r#"
OnError("OnErr")
OnErr(e) {
    FileAppend, % "ERR:" e.Message "|", *
    return 1
}
a() {
    b()
}
b() {
    throw Exception("boom")
}
a()
FileAppend, AFTER, *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (report, _) = run(v1_stack, inst);
        assert_eq!(output(&report), "ERR:boom|", "{}", inst.the_name_to_parse_again());
    }
}

/// Measured on AutoHotkey v2.0.33 vs v2.1-alpha.40 (and v1.1.37.02 non-regression):
/// - Any non-Class object with an own `__Class` property (data or dynamic) has
///   `Type(obj) == "Prototype"`.
/// - When an object's base has a non-string or dynamic own `__Class`, v2.0 returns
///   `""` while v2.1 falls back to `"Object"`.
/// - `C.Prototype is Base` checks strict ancestors (`Array.Prototype is Array == 0`,
///   `Any.Prototype is Any == 0`).
#[test]
fn v2_and_v21_type_own_class_prop_and_proto_is_isolated_from_v1() {
    let script = r#"
o1 := { __Class: "Custom" }
o2 := Object()
o2.DefineProp("__Class", { Value: "Custom2" })
o3 := { __Class: 123 }
o4 := Object()
ObjSetBase(o4, o1)
o5 := Object()
ObjSetBase(o5, o3)
o6 := Object()
o6.DefineProp("__Class", { Get: (*) => "Dyn" })
o7 := Object()
ObjSetBase(o7, o6)
m := Map()
m.__Class := "FakeMap"
FileAppend(
    Type(o1) "|" Type(o2) "|" Type(o3) "|" Type(o4) "|" Type(o5) "|" Type(o6) "|" Type(o7) "|" Type(m) "|"
    (Array.Prototype is Array) "|" (Array.Prototype is Object) "|" (Array.Prototype is Any) "|"
    (Any.Prototype is Object) "|" (Any.Prototype is Any),
    "*"
)
"#;
    let (r2, _) = run(script, dialect::v2());
    assert!(r2.ok, "v2: {:?}", r2.error);
    assert_eq!(
        output(&r2),
        "Prototype|Prototype|Prototype|Custom||Prototype||Prototype|0|1|1|0|0"
    );

    let (r21, _) = run(script, dialect::v2_1());
    assert!(r21.ok, "v2.1: {:?}", r21.error);
    assert_eq!(
        output(&r21),
        "Prototype|Prototype|Prototype|Custom|Object|Prototype|Object|Prototype|0|1|1|0|0"
    );

    // Paired v1 non-regression: plain objects with `__Class` keep v1 behavior.
    let v1_script = r#"
o := { __Class: "Custom" }
FileAppend, % IsObject(o) "|" o.__Class, *
"#;
    let (r1, _) = run(v1_script, dialect::v1());
    assert!(r1.ok, "v1: {:?}", r1.error);
    assert_eq!(output(&r1), "1|Custom");
}

/// Measured on AutoHotkey v2.1-alpha.40 (with v2 / ks non-regression):
/// - `Struct` derives directly from `Any` (`Struct.Base == Any`,
///   `ObjGetBase(Struct.Prototype) == Any.Prototype`, `p is Object == 0`,
///   `Pair.Prototype is Struct == 1`, `Pair.Prototype is Object == 0`).
/// - Struct instances and prototypes do not inherit `Object.Prototype` methods
///   (`OwnProps`, `HasOwnProp`, `Clone`, `DefineProp` raise `MethodError`).
/// - `ObjGetDataSize` returns `0` for Class objects (`Pair`, `Int32`, `Struct`)
///   and returns layout size for struct prototypes and instances.
#[test]
fn v21_struct_inherits_any_not_object_and_objgetdatasize_isolated() {
    let v21_script = r#"
struct Pair {
    a : Int32
    b : Int32
}
struct ChildP extends Pair {
    c : Int32
}
p := Pair(10, 20)
res := (p is Any) "|" (p is Struct) "|" (p is Object)
    . "|" (Pair is Class) "|" (Pair is Object) "|" (Pair is Struct)
    . "|" (Pair.Prototype is Struct) "|" (Pair.Prototype is Object) "|" (Pair.Prototype is Any)
    . "|" (Struct.Base == Any) "|" (ObjGetBase(Struct.Prototype) == Any.Prototype)
    . "|" HasMethod(p, "OwnProps") "|" HasMethod(p, "HasOwnProp") "|" HasMethod(p, "Clone")
    . "|" HasMethod(p, "HasProp") "|" HasMethod(p, "HasBase")
    . "|" ObjGetDataSize(Pair) "|" ObjGetDataSize(Pair.Prototype) "|" ObjGetDataSize(p)
    . "|" ObjGetDataSize(ChildP.Prototype) "|" ObjGetDataSize(Int32) "|" ObjGetDataSize(Int32.Prototype)
try p.OwnProps()
catch Error as e
    res .= "|OP:" Type(e)
try p.HasOwnProp("a")
catch Error as e
    res .= "|HOP:" Type(e)
try p.Clone()
catch Error as e
    res .= "|CL:" Type(e)
try Pair.Prototype.DefineProp("sum", { Get: (this) => this.a + this.b })
catch Error as e
    res .= "|DP:" Type(e)
FileAppend(res, "*")
"#;
    let (r21, _) = run(v21_script, dialect::v2_1());
    assert!(r21.ok, "v2.1 struct hierarchy: {:?}", r21.error);
    assert_eq!(
        output(&r21),
        "1|1|0|1|1|0|1|0|1|1|1|0|0|0|1|1|0|8|8|12|0|4|OP:MethodError|HOP:MethodError|CL:MethodError|DP:MethodError"
    );

    // Paired non-regression: KeySharp keeps its own `Int32.Size` and `ObjGetDataSize(Int32(5))`
    // and vanilla v2 has no `Struct` class.
    let (r_ks, _) = run("FileAppend(Int32.Size \"|\" ObjGetDataSize(Int32(5)), \"*\")\n", dialect::ks());
    assert!(r_ks.ok, "ks: {:?}", r_ks.error);
    assert_eq!(output(&r_ks), "4|4");

    let (r_v2, _) = run("x := Struct\n", dialect::v2());
    assert!(!r_v2.ok, "v2 must not expose Struct class");
}

/// Measured on official AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - v2/v2.1 integer-only operators (`//`, `//=`, `&`, `&=`, `|`, `^`, shifts, `~`)
///   strictly reject floats (even `5.0`) and float-formatted strings (`"5.0"`, `"1e2"`),
///   including inside fast-loops, while `Array`/`Map` index/length/capacity truncate floats.
/// - v1.1.37.02 keeps float floor-div (`5.0 // 2 = 2.000000`) and float bitwise truncation.
#[test]
fn v2_strict_integer_operators_and_v1_float_floor_div_isolated() {
    let v2_script = r#"
res := []
check(fn) {
    try {
        res.Push(String(fn()))
    } catch as e {
        res.Push(Type(e) ":" e.Message)
    }
}
check(() => 5.0 // 2)
check(() => 5 // 2.0)
check(() => "5.0" // 2)
check(() => "1e2" // 2)
check(() => "5" // 2)
check(() => "0x10" // 2)
check(() => 5.0 & 2)
check(() => ~5.0)
check(() => ~"5.0")
check(() => ~"5")
check(() => (x := 5.0, x //= 2, x))
check(() => (a := [10, 20], a.Get(1.5)))
check(() => (a := [10], a.Length := 2.5, a.Length))
check(() => (m := Map(), m.Capacity := 4.5, m.Capacity))
try {
    s := 0
    Loop 3
        s += (5.0 // 2)
    res.Push(String(s))
} catch as e {
    res.Push(Type(e) ":" e.Message)
}
out := ""
for i, v in res
    out .= (i > 1 ? "|" : "") v
FileAppend(out, "*")
"#;
    let expected = "TypeError:Expected an Integer but got a Float.\
|TypeError:Expected an Integer but got a Float.\
|TypeError:Expected an Integer but got a String.\
|TypeError:Expected an Integer but got a String.\
|2|8\
|TypeError:Expected an Integer but got a Float.\
|TypeError:Expected a Number but got a Float.\
|TypeError:Expected a Number but got a String.\
|-6\
|TypeError:Expected an Integer but got a Float.\
|10|2|4\
|TypeError:Expected an Integer but got a Float.";

    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} strict integer operator mismatch");
    }

    // Paired v1.1.37.02 non-regression: floats still work for //, &, and ~.
    let v1_script = "FileAppend, % (5.0 // 2) \"|\" (5.0 & 2) \"|\" (~5.0), *\n";
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "2.000000|0|4294967290");
}

/// Measured on official AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - v2/v2.1 `for` invokes own/descriptor `__Enum` properties (with 1..N loop vars),
///   accepts closures and objects with a `Call` method or own `Call` property directly
///   as enumerators, and rejects non-callable `__Enum` return values with `Type mismatch.`.
/// - v1.1.37.02 keeps its own `for` property/object walk unaffected.
#[test]
fn v2_custom_own_enum_and_direct_callable_for_loops_isolated() {
    let v2_script = r#"
gen(n) {
    i := 0
    return (&a, &b, &c) => (++i <= 2 ? (a := i, b := i * 10, c := i * 100, true) : false)
}
o := {__Enum: (this, n) => gen(n)}
s1 := ""
for x, y, z in o
    s1 .= x ":" y ":" z ";"

make_fn() {
    i := 0
    return (&a, &b) => (++i <= 2 ? (a := i, b := i * 10, true) : false)
}
s2 := ""
for x, y in make_fn()
    s2 .= x ":" y ";"

make_call_obj() {
    i := 0
    return {Call: (this, &a) => (++i <= 2 ? (a := i, true) : false)}
}
s3 := ""
for x in make_call_obj()
    s3 .= x ";"

class C {
    i := 0
    Call(&a, &b) {
        if ++this.i <= 2 {
            a := this.i, b := this.i * 10
            return true
        }
        return false
    }
}
s4 := ""
for x, y in C()
    s4 .= x ":" y ";"

o_ret := {__Enum: (this, n) => 42}
err1 := ""
try {
    for k in o_ret
        err1 := k
} catch as e {
    err1 := Type(e) ":" e.Message
}
FileAppend(s1 "|" s2 "|" s3 "|" s4 "|" err1, "*")
"#;
    let expected = "1:10:100;2:20:200;|1:10;2:20;|1;2;|1:10;2:20;|TypeError:Type mismatch.";
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} custom enum mismatch");
    }

    // Paired v1.1.37.02 non-regression: plain object enumerates own keys.
    let v1_script = "o := {a: 1, b: 2}\ns := \"\"\nfor k, v in o\n    s .= k \"=\" v \";\"\nFileAppend, % s, *\n";
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "a=1;b=2;");
}

/// Measured on official AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - PCRE2 branch-reset `(?|...)` resets capture numbers per branch, supports
///   nested resets, backrefs, same-name captures, and refuses conflicting names
///   for the same capture number with Compile error 65.
/// - Whole-pattern recursion `(?R)` / `(?0)` matches balanced constructs when
///   progress is consumed while rejecting zero-width left recursion with Compile error 40.
#[test]
fn regex_branch_reset_and_whole_pattern_recursion_across_dialects() {
    let v2_script = r#"
p1 := RegExMatch("b", "(?|(a)|(b))", &m1)
p2 := RegExMatch("cd", "(?|(a)|(c)(d))", &m2)
p3 := RegExMatch("a", "(?|(a)|(c)(d))", &m3)
p4 := RegExMatch("bx", "(?|(a)|(?|(b)|(c)))(x)", &m4)
p5 := RegExMatch("bb", "(?|(a)|(b))\1", &m5)
p6 := RegExMatch("b", "(?|(?<x>a)|(?<x>b))", &m6)
p7 := RegExMatch("x(a(b)c)y", "\((?:[^()]|(?R))*\)", &m7)
p8 := RegExMatch("x(a(b)c)y", "\((?:[^()]|(?0))*\)", &m8)
e65 := ""
try RegExMatch("b", "(?|(?<x>a)|(?<y>b))")
catch as e
    e65 := e.Message
e40 := ""
try RegExMatch("a", "(?R)")
catch as e
    e40 := e.Message
FileAppend(
    p1 ":" m1[1] ":" m1.Count "|"
    p2 ":" m2[1] ":" m2[2] ":" m2.Count "|"
    p3 ":" m3[1] ":" m3[2] ":" m3.Count "|"
    p4 ":" m4[1] ":" m4[2] ":" m4.Count "|"
    p5 ":" m5[0] ":" m5[1] "|"
    p6 ":" m6["x"] ":" m6.Count "|"
    p7 ":" m7[0] "|"
    p8 ":" m8[0] "|"
    e65 "|" e40,
    "*"
)
"#;
    let expected = "1:b:1|1:c:d:2|1:a::2|1:b:x:2|1:bb:b|1:b:1|2:(a(b)c)|2:(a(b)c)\
|Compile error 65 at offset 15: different names for subpatterns of the same number are not allowed\
|Compile error 40 at offset 3: recursive call could loop indefinitely";

    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} regex branch-reset/recursion mismatch");
    }

    // Paired v1.1.37.02 check: same PCRE engine supports (?|...) and (?R) in v1 too.
    let v1_script = "p1 := RegExMatch(\"b\", \"O)(?|(a)|(b))\", m1)\np2 := RegExMatch(\"x(a(b)c)y\", \"O)\\((?:[^()]|(?R))*\\)\", m2)\nFileAppend, % p1 \":\" m1[1] \"|\" p2 \":\" m2[0], *\n";
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "1:b|2:(a(b)c)");
}

/// Measured on official AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - In v2/v2.1, assigning over a class/built-in/descriptor method on an instance
///   throws `Error: Property is read-only.`, while own properties created by object
///   literals or `DefineProp(..., {Value: ...})` remain writable.
/// - Deleting an instance field initialized by `class Base { X := 1 }` causes
///   `b.HasProp("X")` to return `0` (while getters and methods still return `1`).
/// - In v1.1.37.02, assigning over a class method creates an own property.
#[test]
fn v2_readonly_methods_and_deleted_field_hasprop_isolated_from_v1() {
    let v2_script = r#"
class A {
    X := 1
    Val => 42
    Foo() => 1
}
class B extends A {
}
inst := B()
errs := []
try_set(fn) {
    try {
        errs.Push(String(fn()))
    } catch as e {
        errs.Push(Type(e) ":" e.Message)
    }
}
try_set(() => (inst.Foo := 2, inst.Foo))
try_set(() => (arr := [1], arr.Push := 2, arr.Push))
try_set(() => (o := {}, o.Clone := 1, o.Clone))
try_set(() => (baseObj := {}, baseObj.DefineProp("M", {Call: (this) => 1}), o := {base: baseObj}, o.M := 2, o.M))
try_set(() => (o := {HasOwnProp: 1}, o.HasOwnProp))
try_set(() => (inst.DefineProp("Foo", {Value: 2}), inst.Foo := 3, inst.Foo))
inst.DeleteProp("X")
errs.Push(inst.HasOwnProp("X") ":" inst.HasProp("X") ":" inst.HasProp("Val") ":" inst.HasProp("Foo"))
out := ""
for i, v in errs
    out .= (i > 1 ? "|" : "") v
FileAppend(out, "*")
"#;
    let expected = "Error:Property is read-only.|Error:Property is read-only.|Error:Property is read-only.|Error:Property is read-only.|1|3|0:0:1:1";
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} readonly method / HasProp mismatch");
    }

    // Paired v1.1.37.02 non-regression: assigning over a method name succeeds.
    let v1_script = "class C {\n    Foo() {\n        return 1\n    }\n}\ninst := new C()\ninst.Foo := 2\nFileAppend, % inst.Foo, *\n";
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "2");
}

/// Measured on official AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - v2/v2.1 exponentiation (`**`) refuses `0 ** 0` / `0.0 ** 0` and `(-2) ** 0.5`
///   with `Error: Error evaluating expression.`, refuses `0 ** -1` with
///   `ZeroDivisionError: Divide by zero.`, and uses wrapping 64-bit integer
///   exponentiation for `Int ** (Int >= 0)` (e.g. `2 ** 63 = -9223372036854775808`,
///   `2 ** 64 = 0`, `3 ** 40 = -6289078614652622815`, `(-1) ** 1001 = -1`) in both
///   AST and fast-loop VM.
/// - v2/v2.1 ordered numeric comparisons (`<`, `>`, `<=`, `>=`) preserve full 64-bit
///   integer precision (`9007199254740993 > "9007199254740992" == 1`) in AST and fast-loop.
/// - v2/v2.1 out-of-range shifts throw `Error: Error evaluating expression.`.
/// - v1.1.37.02 preserves `0 ** 0 = 1`, `0 ** -1 = ""`, `(-2) ** 0.5 = ""`,
///   `1 << 64 = 1`, and rejects quoted string literals on unary `~` (`~"5" = ""`,
///   `~("5") = ""`) while still accepting variables holding numeric strings (`~x = 4294967290`).
#[test]
fn v2_power_64bit_cmp_shift_and_v1_quoted_bitnot_isolated() {
    let v2_script = r#"
res := []
check(fn) {
    try {
        v := fn()
        res.Push(Type(v) ":" String(v))
    } catch as e {
        res.Push(Type(e) ":" e.Message)
    }
}
check(() => 0 ** 0)
check(() => 0.0 ** 0)
check(() => 0 ** -1)
check(() => (-2) ** 0.5)
check(() => 2 ** 63)
check(() => 2 ** 64)
check(() => 3 ** 40)
check(() => 10 ** 20)
check(() => (-1) ** 1001)
check(() => 2 ** 10000)
check(() => (9007199254740993 > 9007199254740992))
check(() => (9007199254740993 > "9007199254740992"))
check(() => 1 << 64)
check(() => 1 << -1)
check(() => ~"5")
s1 := 0
Loop 2
    s1 := 2 ** 63
s2 := 0
Loop 2
    s2 := (9007199254740993 > "9007199254740992")
res.Push(Type(s1) ":" s1)
res.Push(Type(s2) ":" s2)
out := ""
for i, v in res
    out .= (i > 1 ? "|" : "") v
FileAppend(out, "*")
"#;
    let expected = "Error:Error evaluating expression.\
|Error:Error evaluating expression.\
|ZeroDivisionError:Divide by zero.\
|Error:Error evaluating expression.\
|Integer:-9223372036854775808\
|Integer:0\
|Integer:-6289078614652622815\
|Integer:7766279631452241920\
|Integer:-1\
|Integer:0\
|Integer:1\
|Integer:1\
|Error:Error evaluating expression.\
|Error:Error evaluating expression.\
|Integer:-6\
|Integer:-9223372036854775808\
|Integer:1";

    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} power/64bit-cmp/shift mismatch");
    }

    // Paired v1.1.37.02 non-regression + quoted bitnot fix.
    let v1_script = "x := \"5\"\ny := \"5.0\"\nFileAppend, % (0 ** 0) \"|\" (0 ** -1) \"|\" ((-2) ** 0.5) \"|\" (1 << 64) \"|\" (~\"5\") \"|\" (~(\"5\")) \"|\" (~x) \"|\" (~y), *\n";
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "1|||1|||4294967290|4294967290");
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - Bare `static` (assume-static) persists undeclared assigned locals across
///   calls while keeping parameters, explicit `local` declarations, and explicit
///   `global` declarations isolated, and works with closures capturing static vars.
/// - `DefineProp` own descriptors (`{Get}`, `{Value}`, `{Get, Set}`) shadow class
///   prototype accessors AND static class accessors (without borrow conflicts).
#[test]
fn assume_static_and_defineprop_shadowing_cross_dialect() {
    let v2_script = r#"
g := 100
f(p) {
    static
    local tmp := p "!"
    global g
    g += 1
    n := IsSet(n) ? n + 1 : 1
    return n ":" p ":" tmp ":" g
}
make() {
    static
    x := IsSet(x) ? x + 10 : 10
    return () => (++x)
}
class C {
    X => 1
    static S => 10
}
i1 := C()
i1.DefineProp("X", {Get: (this) => 2})
i2 := C()
i2.DefineProp("X", {Value: 99})
i2.X := 100
i3 := C()
i3.DefineProp("X", {Get: (this) => this._x, Set: (this, v) => (this._x := v)})
i3.X := 55
C.DefineProp("S", {Get: (this) => 20, Set: (this, v) => (this._s := v)})
C.S := 77
fn1 := make(), fn2 := make()
isset_err := ""
try IsSetRef(1)
catch Any as e
    isset_err := Type(e) ":" e.Message
FileAppend(f("a") "|" f("b") "|" fn1() "," fn2() "," fn1() "|" i1.X ":" C().X ":" i2.X ":" i3.X ":" C.S ":" C._s "|" isset_err, "*")
"#;
    let expected_v2 = "1:a:a!:101|2:b:b!:102|21,22,23|2:1:100:55:20:77|TypeError:Parameter #1 of IsSetRef requires a variable reference, but received an Integer.";
    let (r_v2, _) = run(v2_script, dialect::v2());
    assert!(r_v2.ok, "v2: {:?}", r_v2.error);
    assert_eq!(output(&r_v2), expected_v2);

    let (r_v21, _) = run(v2_script, dialect::v2_1());
    assert!(r_v21.ok, "v2.1: {:?}", r_v21.error);
    assert_eq!(output(&r_v21), expected_v2);

    // Paired v1.1.37.02 assume-static parity.
    let v1_script = r#"
#NoEnv
f(p) {
    static
    local tmp := p . "!"
    n := (n = "") ? 1 : (n + 1)
    return n . ":" . p . ":" . tmp
}
FileAppend, % f("a") "|" f("b") "|" f("c"), *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (rep, _) = run(v1_script, inst);
        assert!(rep.ok, "{}: {:?}", inst.the_name_to_parse_again(), rep.error);
        assert_eq!(output(&rep), "1:a:a!|2:b:b!|3:c:c!");
    }
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, v1.1.37.02, and AHK_H v1:
/// - In v2/v2.1, `ObjSetBase` and `.Base :=` reject self/2/3-cycles with
///   `ValueError: Invalid base.` and reject `""` with
///   `TypeError: Expected an Object but got an empty string.`.
/// - In v1, `ObjGetBase` / `ObjSetBase` share the real `BASE` slot with `.base`
///   and class instances, clearing base with `""` (or non-object `.base := 123`)
///   detaches inheritance, `ObjSetBase(a, 123)` throws `"Parameter #2 invalid."`,
///   and cycle assignment is permitted.
/// - In h1, `Struct("Int x, Int y", 0, {x: 10, y: 20})` allocates own memory
///   and initializes fields (`10|20|8`), while h2 rejects pointer `0`.
#[test]
fn base_cycles_v1_objgetbase_setbase_and_h1_struct_ptr0_isolated() {
    let v2_script = r#"
chk(fn) {
    try {
        fn()
        return "OK"
    } catch Any as e {
        return Type(e) ":" e.Message
    }
}
a := {}, b := {}, c := {}
r1 := chk(() => (a.Base := a))
r2 := chk(() => (a.Base := b, b.Base := a))
d := {}, e := {}, f := {}
r3 := chk(() => (ObjSetBase(d, e), ObjSetBase(e, f), ObjSetBase(f, d)))
g := {}
r4 := chk(() => (g.Base := ""))
r5 := chk(() => ObjSetBase(g, ""))
FileAppend(r1 "|" r2 "|" r3 "|" r4 "|" r5, "*")
"#;
    let expected_v2 = "ValueError:Invalid base.|ValueError:Invalid base.|ValueError:Invalid base.|TypeError:Expected an Object but got an empty string.|TypeError:Expected an Object but got an empty string.";
    for (label, inst) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, inst);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected_v2, "{label} base cycle/empty-str mismatch");
    }

    let v1_script = r#"
#NoEnv
class Foo {
    static s := 9
}
f := new Foo()
c1 := (ObjGetBase(f) == Foo) ":" (f.base == Foo)
f.base := ""
c2 := "[" f.s "]:" IsObject(ObjGetBase(f)) ":" IsObject(f.base)
b := {k: 42}
a := {}
ObjSetBase(a, b)
c3 := a.k ":" (a.base == b) ":" (ObjGetBase(a) == b)
ObjSetBase(a, "")
c4 := "[" a.k "]:" IsObject(ObjGetBase(a))
a.base := b
a.base := 123
c5 := "[" a.k "]:" IsObject(ObjGetBase(a)) ":" a.base
err := ""
try ObjSetBase(a, 123)
catch e
    err := e.Message
x := {}, y := {}
x.base := y
y.base := x
c6 := (ObjGetBase(x) == y) ":" (ObjGetBase(y) == x)
FileAppend, % c1 "|" c2 "|" c3 "|" c4 "|" c5 "|" err "|" c6, *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (rep, _) = run(v1_script, inst);
        assert!(rep.ok, "{}: {:?}", inst.the_name_to_parse_again(), rep.error);
        assert_eq!(
            output(&rep),
            "1:1|[]:0:0|42:1:1|[]:0|[]:0:|Parameter #2 invalid.|1:1",
            "{}: v1 ObjGetBase/ObjSetBase/.base parity",
            inst.the_name_to_parse_again()
        );
    }

    // Paired h1 vs h2 Struct(..., 0, init) behavior.
    let h1_script = "#NoEnv\npt := Struct(\"Int x, Int y\", 0, {x: 10, y: 20})\nFileAppend, % pt.x \"|\" pt.y \"|\" pt.Size(), *\n";
    let (r_h1, _) = run(h1_script, dialect::h1());
    assert!(r_h1.ok, "h1: {:?}", r_h1.error);
    assert_eq!(output(&r_h1), "10|20|8");

    let h2_script = "try {\n  Struct(\"Int x, Int y\", 0, {x: 10, y: 20})\n  FileAppend(\"OK\", \"*\")\n} catch Any as e {\n  FileAppend(Type(e), \"*\")\n}\n";
    let (r_h2, _) = run(h2_script, dialect::h2());
    assert!(r_h2.ok, "h2: {:?}", r_h2.error);
    assert_eq!(output(&r_h2), "Error");
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - `FormatTime` splits the format string into at most two contiguous segments
///   (date->time or time->date); specifiers of the earlier kind in the second
///   segment remain literal (`yyyy-MM-dd HH:mm:ss ddd` -> `... ddd`, `yyyy HH MM` -> `2024 15 MM`,
///   `HH yyyy mm` -> `15 2024 mm`, `HH:mm:ss yyyy-MM-dd ddd` -> `... Thu`).
/// - Omitted arguments and `u?` (unset) produce holes in `Array` (`[1, u?, 3]`,
///   `Array(1, , 3)`, `Push`, `InsertAt`) and skip pairs in `Map` (`Map("a", 1, "b", , "c", 3)`,
///   `Map("a", 1, "b", u?, "c", 3)`, `m.Set("b", u?)`).
/// - In v1, `Add(args*)` defers arity checks to runtime even when `min > 1`,
///   `a.Push(, 3)` leaves index 2 as a hole, and `Gosub` resolves labels inside
///   enclosing `try` blocks and inside functions.
#[test]
fn formattime_two_segment_array_map_unset_holes_and_v1_spread_gosub_parity() {
    let v2_script = r#"
ft1 := FormatTime("20240229153045", "yyyy-MM-dd HH:mm:ss ddd")
ft2 := FormatTime("20240229153045", "HH:mm:ss yyyy-MM-dd ddd")
ft3 := FormatTime("20240229153045", "yyyy HH MM")
ft4 := FormatTime("20240229153045", "HH yyyy mm")
u := unset
a1 := [1, u?, 3]
a2 := Array(1, , 3)
a3 := [1]
a3.Push(u?, 3)
a4 := [1, 3]
a4.InsertAt(2, u?)
m1 := Map("a", 1, "b", , "c", 3)
m2 := Map("a", 1, "b", u?, "c", 3)
m3 := Map("b", 9)
m3.Set("b", u?)
m4 := Map("a", 1, u?, 2)
Add(x, y, z := 1) => x + y + z
args := [20, 30]
FileAppend(
    ft1 "|" ft2 "|" ft3 "|" ft4
    "|" a1.Has(2) a2.Has(2) a3.Has(2) a4.Has(2) ":" a4.Length
    "|" m1.Count ":" m1.Has("b") "|" m2.Count ":" m2.Has("b")
    "|" m3.Count ":" m3["b"] "|" m4.Count "|" Add(args*),
    "*"
)
"#;
    let expected_v2 = "2024-02-29 15:30:45 ddd|15:30:45 2024-02-29 Thu|2024 15 MM|15 2024 mm|0000:3|2:0|2:0|1:9|1|51";
    for (label, inst) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1()), ("h2", dialect::h2())] {
        let (rep, _) = run(v2_script, inst);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected_v2, "{label} FormatTime/Array/Map/spread mismatch");
    }

    // Paired KeySharp (measured on Keysharp.exe 0.0.0.19 via ahk-mcp): .NET
    // DateTime formatting expands date and time specifiers in any order without
    // the Win32 two-segment split.
    let ks_ft = r#"
FileAppend(
    FormatTime("20240229153045", "yyyy-MM-dd HH:mm:ss ddd")
    "|" FormatTime("20240229153045", "HH yyyy mm"),
    "*"
)
"#;
    for (label, inst) in [("ks", dialect::ks()), ("ks20", dialect::ks_20())] {
        let (rep, _) = run(ks_ft, inst);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(
            output(&rep),
            "2024-02-29 15:30:45 Thu|15 2024 30",
            "{label}: KeySharp FormatTime must not apply Win32 two-segment split"
        );
    }

    // Paired v1.1.37.02 parity (FormatTime split, Push hole, variadic spread arity, Gosub in try & fn).
    let v1_script = r#"
#NoEnv
Add(a, b, c := 1) {
    return a + b + c
}
RunLocal() {
    s := "A"
    Gosub, LocalSub
    s .= "C"
    return s
    LocalSub:
        s .= "B"
    return
}
FormatTime, s1, 20240229153045, yyyy-MM-dd HH:mm:ss ddd
FormatTime, s2, 20240229153045, HH:mm:ss yyyy-MM-dd ddd
arr := [1]
arr.Push(, 3)
args := [20, 30]
res := ""
try {
    Loop, 2 {
        oi := A_Index
        Gosub, InTrySub
    }
    Goto, AfterTrySub
    InTrySub:
        res .= oi ","
    return
    AfterTrySub:
}
FileAppend, % s1 "|" s2 "|" arr.Length() ":" arr.HasKey(2) "|" Add(args*) "|" res "|" RunLocal(), *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (rep, _) = run(v1_script, inst);
        assert!(rep.ok, "{}: {:?}", inst.the_name_to_parse_again(), rep.error);
        assert_eq!(
            output(&rep),
            "2024-02-29 15:30:45 ddd|15:30:45 2024-02-29 Thu|3:0|51|1,2,|ABC",
            "{}: v1 FormatTime/Push/spread/Gosub parity",
            inst.the_name_to_parse_again()
        );
    }
}

/// Measured on live ahk-mcp oracles (`v2 2.0.33`, `v2.1-alpha.40`, `h-v2 2.0-H`,
/// `keysharp 0.0.0.19`, `v1 1.1.37.02`, `h-v1 1.1.37.02-H`):
/// - `HasMethod` / `HasProp` on `Array` / `Map` respect dialect extension methods
///   (`Join`/`Filter`/`ToString` in `ks`, `DefineDefault` in `h2`, own `DefineProp`
///   `{Call}` descriptors on `Array`) without leaking into `v2` or `v2.1`.
/// - `Module` runtime class is visible (`IsSet(Module) == 1`, `Type(Module) == "Class"`)
///   in `v2.1` and `ks`, and absent in `v2`, `h2`, `ks20`, `v1`, `h1`.
/// - In `h1`, `IsFunc("ObjDump") == 2` (`min == 1`), vs `0` in `v1`.
#[test]
fn hasmethod_extension_reflection_ks_module_and_h1_objdump_arity_isolated() {
    let probe = r#"
a := [1]
a.DefineProp("OwnM", {Call: (this) => 1})
m := Map()
FileAppend(
    HasMethod(a, "OwnM")
    ":" HasMethod(a, "Join")
    ":" HasMethod(a, "Filter")
    ":" HasMethod(m, "ToString")
    ":" HasMethod(a, "DefineDefault")
    ":" HasMethod(m, "DefineDefault")
    ":" IsSet(Module),
    "*"
)
"#;
    let cases = [
        ("v2", dialect::v2(), "1:0:0:0:0:0:0"),
        ("v2.1", dialect::v2_1(), "1:0:0:0:0:0:1"),
        ("h2", dialect::h2(), "1:0:0:0:1:1:0"),
        ("ks", dialect::ks(), "1:1:1:1:0:0:1"),
        ("ks20", dialect::ks_20(), "1:1:1:1:0:0:0"),
    ];
    for (label, inst, expected) in cases {
        let (rep, _) = run(probe, inst);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} HasMethod/Module isolation mismatch");
    }

    // KeySharp `Type(Module)` & `A_ThisModule is Module` parity (measured on Keysharp.exe 0.0.0.19).
    let (r_ks, _) = run("FileAppend(Type(Module) \":\" (A_ThisModule is Module), \"*\")\n", dialect::ks());
    assert!(r_ks.ok, "ks Module: {:?}", r_ks.error);
    assert_eq!(output(&r_ks), "Class:1");

    // Paired h1 vs v1 `IsFunc("ObjDump")` (measured on h-v1 1.1.37.02-H vs v1 1.1.37.02).
    let v1_isfunc = "#NoEnv\nFileAppend, % IsFunc(\"Struct\") \"|\" IsFunc(\"DynaCall\") \"|\" IsFunc(\"ObjDump\"), *\n";
    let (r_v1, _) = run(v1_isfunc, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "0|0|0");

    let (r_h1, _) = run(v1_isfunc, dialect::h1());
    assert!(r_h1.ok, "h1: {:?}", r_h1.error);
    assert_eq!(output(&r_h1), "2|2|2");
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, and v1.1.37.02:
/// - `ObjBindMethod(callable, , 7)` defaults omitted `Method` to `"Call"` in v2/v2.1,
///   whereas explicit `""` binds `""` (throwing `MethodError`).
/// - `HasMethod(target, name, ParamCount)` validates arity for instance methods,
///   variadic methods, static methods, closures/funcs, named `"Call"`, and
///   `DefineProp` `{Call}`, while omitted `name` on plain `{Call}` accepts any count.
/// - `GetMethod(target, name, ParamCount)` dispatches static methods on classes and
///   throws `ValueError: Invalid callback function.` on out-of-range `ParamCount`
///   (while missing methods still throw `MethodError` in v2).
/// - In v1.1.37.02, `ObjBindMethod(o, "", 7).Call()` returns `""` without throwing.
#[test]
fn v2_objbindmethod_call_default_and_hasmethod_getmethod_paramcount_isolated() {
    let v2_script = r#"
class C {
    InstM(a, b := 2) => a + b
    VarM(a, rest*) => a
    static StatM(x) => x * 10
}
o := C()
o.DefineProp("M", {Call: (this, x) => x + 1})
callable := {Call: (this, x) => x + 100}
fn := (x, y := 1) => x + y

parts := []
parts.Push(String(ObjBindMethod(callable, , 7)()))
try {
    ObjBindMethod(callable, "", 7)()
    parts.Push("NOERR")
} catch as e {
    parts.Push(Type(e))
}

parts.Push(HasMethod(o, "InstM", 1) ":" HasMethod(o, "InstM", 2) ":" HasMethod(o, "InstM", 3) ":" HasMethod(o, "InstM", 0))
parts.Push(HasMethod(o, "VarM", 0) ":" HasMethod(o, "VarM", 1) ":" HasMethod(o, "VarM", 99))
parts.Push(HasMethod(C, "StatM", 1) ":" HasMethod(C, "StatM", 2) ":" HasMethod(C, "StatM", 0))
parts.Push(HasMethod(fn, , 1) ":" HasMethod(fn, , 2) ":" HasMethod(fn, , 3) ":" HasMethod(fn, , 0))
parts.Push(HasMethod(callable, , 0) ":" HasMethod(callable, , 1) ":" HasMethod(callable, , 2) ":" HasMethod(callable, , 3))
parts.Push(HasMethod(callable, "Call", 0) ":" HasMethod(callable, "Call", 1) ":" HasMethod(callable, "Call", 2))
parts.Push(HasMethod(o, "M", 0) ":" HasMethod(o, "M", 1) ":" HasMethod(o, "M", 2))

parts.Push(GetMethod(o, "InstM", 1).Name)
try {
    GetMethod(o, "InstM", 3)
    parts.Push("NOERR")
} catch as e {
    parts.Push(Type(e) ":" e.Message)
}
parts.Push(GetMethod(C, "StatM", 1).Name)
try {
    GetMethod(C, "StatM", 2)
    parts.Push("NOERR")
} catch as e {
    parts.Push(Type(e) ":" e.Message)
}
out := ""
for i, v in parts
    out .= (i > 1 ? "|" : "") v
FileAppend(out, "*")
"#;
    let expected = "107|MethodError|1:1:0:0|0:1:1|1:0:0|1:1:0:0|1:1:1:1|0:1:0|0:1:0|C.Prototype.InstM|ValueError:Invalid callback function.|C.StatM|ValueError:Invalid callback function.";
    for (label, inst) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, inst);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} OOP reflection mismatch");
    }

    // Missing method throws MethodError in v2.
    let missing_v2 = r#"
class C {
    InstM(a) => a
}
try {
    GetMethod(C(), "NoSuch")
    FileAppend("NOERR", "*")
} catch as e {
    FileAppend(Type(e), "*")
}
"#;
    let (r_miss, _) = run(missing_v2, dialect::v2());
    assert!(r_miss.ok, "v2 missing: {:?}", r_miss.error);
    assert_eq!(output(&r_miss), "MethodError");

    // Paired v1 non-regression (measured on v1.1.37.02).
    let v1_script = r#"
#NoEnv
o := {}
FileAppend, % "[" ObjBindMethod(o, "", 7).Call() "]", *
"#;
    let (r_v1, _) = run(v1_script, dialect::v1());
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "[]");
}

/// Measured on AutoHotkey v2.0.33, v2.1-alpha.40, v1.1.37.02, h-v2 2.0-H, and Keysharp 0.0.0.19:
/// - v2 / v2.1 / h2 reject v1-only `#Warn` types (`UseEnv`, `UseUnsetLocal`,
///   `UseUnsetGlobal`, `ClassOverwrite`), with `"Parameter #1 invalid."` in v2/h2
///   and `"Invalid parameter(s)."` in v2.1.
/// - Bare `#Warn` leaves `LocalSameAsGlobal` off in v2.1 (even without `#Requires >=2.1-alpha`)
///   and on in v2.
/// - `#Warn All, StdOut` followed by `#Warn VarUnset, Off` suppresses `VarUnset` in v2.
/// - A label clears `Unreachable` in v2, v2.1, and v1; `throw` triggers `Unreachable`
///   in v2/v1 but not in v2.1.
/// - In v1, `LocalSameAsGlobal` does not fire on class names, and `ClassOverwrite`
///   skips explicitly declared `local` shadows.
/// - In KeySharp, `String.StartsWith`/`EndsWith` default to case-insensitive and
///   accept `CaseSense`, `HasMethod("a", "StartsWith")` is 1 (0 in v2), and
///   `Array.IndexOf(10, 0)` throws `IndexError`.
#[test]
fn warn_policies_gui_error_classes_and_ks_string_array_parity_isolated() {
    // 1. v1-only #Warn types rejected in v2, v2.1, and h2; accepted in v1.
    for kw in ["UseEnv", "UseUnsetLocal", "UseUnsetGlobal", "ClassOverwrite"] {
        let src = format!("#Warn {kw}, StdOut\nFileAppend(\"ok\", \"*\")\n");
        let e_v2 = ahk::parse_with(&src, dialect::v2()).expect_err("v2 must reject");
        assert!(
            e_v2.message.starts_with("Parameter #1 invalid."),
            "v2 {kw}: {}",
            e_v2.message
        );
        let e_h2 = ahk::parse_with(&src, dialect::h2()).expect_err("h2 must reject");
        assert!(
            e_h2.message.starts_with("Parameter #1 invalid."),
            "h2 {kw}: {}",
            e_h2.message
        );
        let e_v21 = ahk::parse_with(&src, dialect::v2_1()).expect_err("v2.1 must reject");
        assert!(
            e_v21.message.starts_with("Invalid parameter(s)."),
            "v2.1 {kw}: {}",
            e_v21.message
        );
        assert!(
            ahk::parse_with(&format!("#Warn {kw}, StdOut\nFileAppend, ok, *\n"), dialect::v1())
                .is_ok(),
            "v1 must accept {kw}"
        );
    }

    // 2. Bare `#Warn` and `LocalSameAsGlobal`.
    let bare = "#Warn\nx := 1\nf() {\n    x := 2\n    return x\n}\nf()\n";
    let (rb2, _) = run(bare, dialect::v2());
    assert!(
        rb2.warnings.iter().any(|w| w.message.contains("same name as a global")),
        "v2 bare #Warn must enable LocalSameAsGlobal"
    );
    let (rb21, _) = run(bare, dialect::v2_1());
    assert!(
        rb21.warnings.is_empty(),
        "v2.1 bare #Warn must keep LocalSameAsGlobal off: {:?}",
        rb21.warnings
    );

    // 3. `#Warn All, StdOut` overridden by `#Warn VarUnset, Off`.
    let override_src = "#Warn All, StdOut\n#Warn VarUnset, Off\na := b\n";
    let (ro, _) = run(override_src, dialect::v2());
    assert!(
        ro.warnings.is_empty(),
        "VarUnset Off after All must suppress warnings: {:?}",
        ro.warnings
    );

    // 4. `Unreachable` after `Label` and `Throw`.
    let unreach = "#Warn All, StdOut\nf() {\n    return 1\n    lbl:\n    x := 2\n}\ng() {\n    throw Error(\"x\")\n    y := 3\n}\n";
    let (ru2, _) = run(unreach, dialect::v2());
    assert_eq!(ru2.warnings.len(), 1, "v2 unreach: {:?}", ru2.warnings);
    assert_eq!(ru2.warnings[0].line, 9);
    let (ru21, _) = run(unreach, dialect::v2_1());
    assert!(ru21.warnings.is_empty(), "v2.1 unreach: {:?}", ru21.warnings);

    // 5. v1 class name in `LocalSameAsGlobal` vs `ClassOverwrite` with `local`.
    let v1_cls = "#Warn LocalSameAsGlobal, StdOut\n#Warn ClassOverwrite, StdOut\nclass MyCls {\n    static v := 1\n}\nf() {\n    MyCls := 6\n    return MyCls\n}\ng() {\n    local MyCls := 7\n    return MyCls\n}\nf()\ng()\n";
    let (rv1c, _) = run(v1_cls, dialect::v1());
    assert_eq!(rv1c.warnings.len(), 1, "v1 class warns: {:?}", rv1c.warnings);
    assert_eq!(rv1c.warnings[0].line, 7);
    assert!(rv1c.warnings[0].message.contains("Class may be overwritten."));

    // 6. Error classes for SoundSetVolume and ControlGetPos in v2 (measured on v2.0.33).
    let win_errs = r#"
out := []
try SoundSetVolume("bad")
catch as e
    out.Push("SSV:" Type(e))
try ControlGetPos(, , , , "Edit1", "NoSuchWin_XYZ_99999")
catch as e
    out.Push("CGP:" Type(e))
FileAppend(out[1] "|" out[2], "*")
"#;
    let (rw, _) = run(win_errs, dialect::v2());
    assert!(rw.ok, "v2 win errs: {:?}", rw.error);
    assert_eq!(output(&rw), "SSV:ValueError|CGP:TargetError");

    // 7. KeySharp `StartsWith`/`EndsWith` `CaseSense`, `HasMethod`, and `Array.IndexOf` `IndexError`.
    let ks_probe = r#"
s := "Hello World"
a := [10, 20, 30]
err := ""
try a.IndexOf(10, 0)
catch as e
    err := Type(e) ":" e.Message
FileAppend(
    s.StartsWith("hel") ":" s.StartsWith("hel", 1) ":" s.StartsWith("hel", "Off")
    ":" s.EndsWith("RLD") ":" s.EndsWith("RLD", "On")
    ":" HasMethod("a", "StartsWith") ":" HasMethod("a", "EndsWith")
    "|" err,
    "*"
)
"#;
    let (rks, _) = run(ks_probe, dialect::ks());
    assert!(rks.ok, "ks probe: {:?}", rks.error);
    assert_eq!(
        output(&rks),
        "1:0:1:1:0:1:1|IndexError:Invalid search start index of 0."
    );

    // Paired v2 non-regression: `HasMethod("a", "StartsWith")` must stay 0 in v2.
    let (rv2_sw, _) = run("FileAppend(HasMethod(\"a\", \"StartsWith\") \":\" HasMethod(\"a\", \"EndsWith\"), \"*\")\n", dialect::v2());
    assert!(rv2_sw.ok, "v2 sw: {:?}", rv2_sw.error);
    assert_eq!(output(&rv2_sw), "0:0");
}

/// Measured on AutoHotkey v1.1.37.02 (with paired v2.0.33 non-regression):
/// - Standalone `x /= y` lowers to `EnvDiv` (integer division on whole ints),
///   while expression `/=` (`a := 24, a /= 4`, `(e /= 2)`, `p.x /= 2`) is float
///   division and preserves float into `//=`, and `"5abc" /= 2` is `""`.
/// - Float compound floor-div `a := 6.0; a //= 2` preserves float type (`3.000000`).
/// - `Exception(msg, what, extra)` populates `Line` and `File`.
/// - `ObjHasKey`, `ObjCount`, `ObjMinIndex`, `ObjMaxIndex`, `ObjLength`, and `ObjNewEnum`
///   fall through to v1 object methods without being masked by the `ObjBindMethod` `""` fallback.
/// - Non-object `ObjSetCapacity`/`ObjHasKey`/`ObjCount`/`ObjLength` return `""` silently,
///   while `ObjGetBase("")` and `ObjSetBase("", {})` throw `"Parameter #1 invalid."`.
/// - `o._NewEnum()` + `e.Next(k, v)` binds output vars implicitly by reference (`1:k:v:0`).
/// - `Switch` in v1 ignores any second argument and follows `StringCaseSense` (while v2
///   still validates parameter #2).
/// - `#Warn All, StdOut` in v1 does not trigger v2's load-time `VarUnset` warning.
#[test]
fn v1_full_parity_floor_div_exception_obj_bifs_newenum_switch_and_warn_isolated() {
    let v1_script = r#"
#NoEnv
a := 6.0
a //= 2
sd := 5
sd /= 2
ea := 10, ea += 5, ea -= 3, ea *= 2, ea /= 4, ea //= 2
ep := 5
ep := (ep /= 2)
po := {x: 5}
po.x /= 2
imp := "5abc"
imp := (imp /= 2)
e := Exception("boom", "mywhat", "myextra")
o := {a: 1, b: 2}
o[10] := "ten"
ns := ""
nonobj := ObjHasKey(ns, "a") ":" ObjCount(ns) ":" ObjLength(ns) ":" ObjSetCapacity(ns, 32)
enumObj := {k: "v"}
en := enumObj._NewEnum()
ek := "", ev := ""
ok1 := en.Next(ek, ev)
ok2 := en.Next(ek, ev)
s_off := ""
switch "ABC", "xyz"
{
    case "abc": s_off := "lo"
    case "ABC": s_off := "hi"
}
StringCaseSense, On
s_on := ""
switch "ABC"
{
    case "abc": s_on := "lo"
    case "ABC": s_on := "hi"
}
StringCaseSense, Off
FileAppend, % a "|" sd ":" ea ":" ep ":" po.x ":" imp "|" (e.Line > 0) ":" e.Message ":" e.What ":" e.Extra
    . "|" ObjHasKey(o, "a") ":" ObjHasKey(o, 10) ":" ObjHasKey(o, "10") ":" ObjCount(o) ":" ObjMinIndex(o) ":" ObjMaxIndex(o) ":" ObjLength(o)
    . "|" nonobj
    . "|" ok1 ":" ek ":" ev ":" ok2
    . "|" s_off ":" s_on
    . "|[" ObjBindMethod({}, "", 7).Call() "]", *
"#;
    let (r1, _) = run(v1_script, dialect::v1());
    assert!(r1.ok, "v1 full parity: {:?}", r1.error);
    assert_eq!(
        output(&r1),
        "3.000000|2:3.000000:2.500000:2.500000:|1:boom:mywhat:myextra|1:1:0:3:10:10:10|:::|1:k:v:0|lo:hi|[]"
    );

    let (rgb, _) = run("s := \"\"\nObjGetBase(s)\n", dialect::v1());
    assert!(!rgb.ok);
    assert!(
        rgb.error.as_deref().is_some_and(|e| e.contains("Parameter #1 invalid.")),
        "ObjGetBase non-obj: {:?}",
        rgb.error
    );
    let (rsb, _) = run("s := \"\"\nObjSetBase(s, {})\n", dialect::v1());
    assert!(!rsb.ok);
    assert!(
        rsb.error.as_deref().is_some_and(|e| e.contains("Parameter #1 invalid.")),
        "ObjSetBase non-obj: {:?}",
        rsb.error
    );

    // v1 `#Warn All, StdOut` must not emit v2's load-time `VarUnset` wording.
    let v1_warn = "#NoEnv\n#Warn All, StdOut\nf() {\n    z := nope\n    return z\n}\nf()\n";
    let (rw1, _) = run(v1_warn, dialect::v1());
    assert!(rw1.ok, "v1 warn: {:?}", rw1.error);
    assert!(
        !rw1.warnings
            .iter()
            .any(|w| w.message.contains("appears to never be assigned")),
        "v1 must not emit v2 VarUnset load warning: {:?}",
        rw1.warnings
    );

    // Paired v2 non-regression: standalone `x /= 2` stays floating-point (`2.5`).
    let (rv2_div, _) = run("x := 5\nx /= 2\nFileAppend(x, \"*\")\n", dialect::v2());
    assert!(rv2_div.ok, "v2 div: {:?}", rv2_div.error);
    assert_eq!(output(&rv2_div), "2.5");

    // Paired v2 non-regression: `Switch` validates parameter #2 (`Parameter #2 invalid.`).
    let (rv2, _) = run("switch \"ABC\", \"xyz\" {\n    case \"abc\": FileAppend(\"lo\", \"*\")\n}\n", dialect::v2());
    assert!(!rv2.ok, "v2 must reject invalid Switch CaseSense");
    assert!(
        rv2.error
            .as_deref()
            .is_some_and(|e| e.contains("Parameter #2 invalid.")),
        "v2 Switch error: {:?}",
        rv2.error
    );
}

/// Measured on live official oracles (`h-v1 1.1.37.02-H`, `h-v2 2.0-beta.1`,
/// `v2 2.0.33`, `v2.1-alpha.40`, `v1 1.1.37.02`):
/// - AHK_H `Struct` character arrays (`Char c[4]`) are object views (`IsObject == 1`, `s.c.1 == "D"`).
/// - AHK_H `s.p[""] := addr` writes the pointer field without dereferencing null.
/// - AHK_H `h1` `ObjDump(o)` and `ObjDump(o, "")` return the required dump byte size.
/// - `RegExReplace` in `v2.0` rejects `Func`/`Array`/`Object` as parameter #3 with `TypeError`,
///   while `v2.1` invokes `Func` and functor `Object` (and raises `MethodError` if no `Call`).
#[test]
fn ahk_h_struct_objdump_and_regex_replace_callback_isolated() {
    let h1_script = r#"#NoEnv
s := Struct("union { Int i; UInt u; Char c[4]; }")
s.i := 0x41424344
p := Struct("Int v; Int *p")
p.v := 77
p.p[""] := p.GetAddress("v")
r := p.p.1
p.p.1 := 99
o := {a: 1}
FileAppend, % IsObject(s.c) ":" s.c ":" s.c.1 ":" s.c.4 "|" r ":" p.v "|" (ObjDump(o) > 0) ":" (ObjDump(o) = ObjDump(o, "")), *
"#;
    let (rh1, _) = run(h1_script, dialect::h1());
    assert!(rh1.ok, "h1: {:?}", rh1.error);
    assert_eq!(output(&rh1), "1::D:A|77:99|1:1");

    let h2_script = r#"
s := Struct("union { Int i; UInt u; Char c[4]; }")
s.i := 0x41424344
p := Struct("Int v; Int *p")
p.v := 77
p.p[""] := p.GetAddress("v")
r := p.p.1
p.p.1 := 99
FileAppend(IsObject(s.c) ":" (s.c is String) ":" s.c.1 ":" s.c.4 "|" r ":" p.v, "*")
"#;
    let (rh2, _) = run(h2_script, dialect::h2());
    assert!(rh2.ok, "h2: {:?}", rh2.error);
    assert_eq!(output(&rh2), "1:0:D:A|77:99");

    // Paired v2.0 vs v2.1 `RegExReplace` parameter #3 check.
    let (rv2_fn, _) = run(
        "try FileAppend(RegExReplace(\"abc\", \"a\", (m) => \"x\"), \"*\")\ncatch TypeError as e\n    FileAppend(e.Message, \"*\")\n",
        dialect::v2(),
    );
    assert!(rv2_fn.ok, "v2 fn: {:?}", rv2_fn.error);
    assert_eq!(
        output(&rv2_fn),
        "Parameter #3 of RegExReplace requires a String, but received a Func."
    );
    let (rv2_arr, _) = run(
        "try FileAppend(RegExReplace(\"abc\", \"a\", [1, 2]), \"*\")\ncatch TypeError as e\n    FileAppend(e.Message, \"*\")\n",
        dialect::v2(),
    );
    assert!(rv2_arr.ok, "v2 arr: {:?}", rv2_arr.error);
    assert_eq!(
        output(&rv2_arr),
        "Parameter #3 of RegExReplace requires a String, but received an Array."
    );
    let (rv2_int, _) = run("FileAppend(RegExReplace(\"a1b\", \"\\d\", 99), \"*\")\n", dialect::v2());
    assert!(rv2_int.ok, "v2 int: {:?}", rv2_int.error);
    assert_eq!(output(&rv2_int), "a99b");

    let (rv21, _) = run(
        "class F {\n    Call(m) => \"Z\" m[0]\n}\nFileAppend(RegExReplace(\"a1b2\", \"\\d\", F()) \"|\", \"*\")\ntry FileAppend(RegExReplace(\"abc\", \"a\", {}), \"*\")\ncatch Error as e\n    FileAppend(Type(e) \":\" e.Message, \"*\")\n",
        dialect::v2_1(),
    );
    assert!(rv21.ok, "v2.1: {:?}", rv21.error);
    assert_eq!(
        output(&rv21),
        "aZ1bZ2|MethodError:This value of type \"Object\" has no method named \"Call\"."
    );
}

/// Measured on live official oracles (`h-v1 1.1.37.02-H`, `h-v2 2.0-beta.1`,
/// `v2 2.0.33`, `v2.1-alpha.40`):
/// - AHK_H `Struct.IsPointer` is `0` for integer typedefs (`Ptr`, `HANDLE`, `LPARAM`)
///   and `1` for explicit `*` pointers (`UInt *q`, `Int *r`).
/// - `v2.0` `ddl.Choose("nope")`, `ddl.Value := 99`, `Menu.ClickCount := 5`,
///   `ih.KeyOpt("{Enter}", "Q")`, and `HotIf("NonExistent")` all raise `ValueError`.
/// - `InputHook("Z99")` ignores unknown option characters in `v2.0` and `v2.1`.
/// - `GetKeyVK("vk42")` returns `0x42`.
#[test]
fn deeper_audit_ispointer_gui_menu_inputhook_getkeyvk_and_hotif_errors() {
    let h1_script = "#NoEnv\ns := Struct(\"Ptr p; UInt *q; Int *r; Int a; HANDLE h; LPARAM l\")\nFileAppend, % s.IsPointer(\"p\") \":\" s.IsPointer(\"q\") \":\" s.IsPointer(\"r\") \":\" s.IsPointer(\"a\") \":\" s.IsPointer(\"h\") \":\" s.IsPointer(\"l\"), *\n";
    let (rh1, _) = run(h1_script, dialect::h1());
    assert!(rh1.ok, "h1 isptr: {:?}", rh1.error);
    assert_eq!(output(&rh1), "0:1:1:0:0:0");

    let h2_script = "s := Struct(\"Ptr p; UInt *q; Int *r; Int a; HANDLE h; LPARAM l\")\nFileAppend(s.IsPointer(\"p\") \":\" s.IsPointer(\"q\") \":\" s.IsPointer(\"r\") \":\" s.IsPointer(\"a\") \":\" s.IsPointer(\"h\") \":\" s.IsPointer(\"l\"), \"*\")\n";
    let (rh2, _) = run(h2_script, dialect::h2());
    assert!(rh2.ok, "h2 isptr: {:?}", rh2.error);
    assert_eq!(output(&rh2), "0:1:1:0:0:0");

    let v2_script = r#"
out := ""
try HotIf("NonExistent")
catch ValueError as e
    out .= "H:" Type(e)
out .= "|VK:" (GetKeyVK("vk42") = 0x42)
FileAppend(out, "*")
"#;
    let (rv2, _) = run(v2_script, dialect::v2());
    assert!(rv2.ok, "v2 errors: {:?}", rv2.error);
    assert_eq!(output(&rv2), "H:ValueError|VK:1");

    // Paired v2.1 check: `HotIf("NonExistent")` raises `ValueError`.
    let (rv21, _) = run(
        "out := \"\"\ntry HotIf(\"NonExistent\")\ncatch ValueError as e\n    out .= Type(e)\nFileAppend(out, \"*\")\n",
        dialect::v2_1(),
    );
    assert!(rv21.ok, "v2.1: {:?}", rv21.error);
    assert_eq!(output(&rv21), "ValueError");
}

/// Measured on live official oracles (`v2 2.0.33`, `v2.1-alpha.40`, `v1 1.1.37.02`):
/// - `ObjOwnPropCount` and 1-variable `OwnProps()` iteration never invoke getters.
/// - 2-variable `OwnProps()` iteration evaluates getters lazily per step, skips
///   `Call`-only and `Set`-only descriptors, and propagates getter errors.
/// - Class static `OwnProps()` skips `__Init`, static methods, and `Set`-only
///   descriptors in 2-variable mode while lazily evaluating static getters.
/// - `v1.1.37.02` object `for k, v in o` remains unaffected.
#[test]
fn v2_ownprops_lazy_getters_skip_write_only_and_propagate_errors() {
    let v2_script = r#"
class C {
    static m() => 1
    static x := 10
    static calls := [0]
    static p {
        get {
            C.calls[1] += 1
            return 20
        }
    }
    static s {
        set => ""
    }
}
o := {a: 1}
calls := [0]
o.DefineProp("b", {Get: (this) => (calls[1] += 1, 42)})
o.DefineProp("c", {Call: (this) => 9})
o.DefineProp("wo", {Set: (this, v) => ""})
out := ObjOwnPropCount(o) ":" calls[1] ":"
s1 := ""
for k in o.OwnProps()
    s1 .= k ","
out .= s1 ":" calls[1] ":"
e_mix := o.OwnProps()
e_mix(&mk1, &mv1)
e_mix(&mk2)
out .= mk1 "=" mv1 "," mk2 ":" calls[1] ":"
s2 := ""
for k, v in o.OwnProps()
    s2 .= k "=" v ","
out .= s2 ":" calls[1]

bad := {a: 1}
bad.DefineProp("boom", {Get: (this) => 1 / 0})
bad_err := ""
try {
    for k, v in bad.OwnProps()
        bad_err .= k "=" v ","
} catch as e {
    bad_err .= Type(e) ":" e.Message
}

cs1 := ""
for k in C.OwnProps()
    cs1 .= k ","
cc0 := C.calls[1]
cs2 := ""
for k, v in C.OwnProps()
    cs2 .= k "=" (IsObject(v) ? Type(v) : v) ","
FileAppend(out "|" bad_err "|" cs1 ":" cc0 "|" cs2 ":" C.calls[1], "*")
"#;
    let expected = "4:0:a,b,c,wo,:0:a=1,b:0:a=1,b=42,:1\
|a=1,ZeroDivisionError:Divide by zero.\
|__Init,calls,m,p,Prototype,s,x,:0\
|calls=Array,p=20,Prototype=Prototype,x=10,:1";
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} OwnProps lazy mismatch");
    }

    // Paired Array DefineProp lazy getter check.
    let arr_script = r#"
a := [1, 2]
calls := [0]
a.DefineProp("b", {Get: (this) => (calls[1] += 1, 77)})
c0 := ObjOwnPropCount(a) ":" calls[1]
s1 := ""
for k in a.OwnProps()
    s1 .= k ","
c1 := calls[1]
s2 := ""
for k, v in a.OwnProps()
    s2 .= k "=" v ","
FileAppend(c0 ":" s1 ":" c1 ":" s2 ":" calls[1], "*")
"#;
    let (ra, _) = run(arr_script, dialect::v2());
    assert!(ra.ok, "arr: {:?}", ra.error);
    assert_eq!(output(&ra), "1:0:b,:0:b=77,:1");

    // Paired v1.1.37.02 non-regression.
    let (rv1, _) = run(
        "o := {a: 1, b: 2}\ns := \"\"\nfor k, v in o\n    s .= k \"=\" v \",\"\nFileAppend, % s, *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(output(&rv1), "a=1,b=2,");
}

/// Measured on live official oracles (`v2 2.0.33`, `v2.1-alpha.40`, `v1 1.1.37.02`):
/// - Named fat-arrow expressions (`f := fact(n) => ...`, `{m: g(x) => ...}`)
///   preserve `.Name`, hoist into the enclosing scope, and keep identity (`f == fact`).
/// - Anonymous fat-arrow expressions keep empty `.Name`.
/// - Static class field named fat arrows stay scoped inside class init (`IsSet(sm) == 0`).
/// - `v1.1.37.02` rejects fat-arrow expressions at parse time.
#[test]
fn v2_named_fat_arrow_preserves_name_hoists_and_identity() {
    // Recursive debug frames on Windows exceed the default 2 MiB test thread stack;
    // match `onerror_single_fire_try_finally_and_recursion_across_dialects`.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let v2_script = r#"
top_pre := IsSet(fact) ":" fact(5)
f := fact(n) => (n <= 1 ? 1 : n * fact(n - 1))
test(x) {
    r1 := IsSet(addx) ":" addx(3)
    h := addx(n) => n + x
    a := 1
    b := {m: g(y) => y + a}
    return r1 ":" h.Name ":" (h == addx) ":" h(4) ":" b.m.Name ":" IsSet(g) ":" g(6)
}
class C {
    static m := sm(x) => x + 10
}
anon1 := () => 1
anon2 := x => x + 1
FileAppend(
    top_pre "|" f.Name ":" (f == fact) ":" f(6) "|" test(10) "|" C.m.Name ":" IsSet(sm) "|" anon1.Name ":" anon2.Name,
    "*"
)
"#;
            let expected = "1:120|fact:1:720|1:13:addx:1:14:g:1:7|sm:0|:";
            for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
                let (rep, _) = run(v2_script, d);
                assert!(rep.ok, "{label}: {:?}", rep.error);
                assert_eq!(output(&rep), expected, "{label} named fat-arrow mismatch");
            }

            // Paired v1.1.37.02 non-regression: fat-arrow syntax is rejected.
            assert!(
                the_load_refuses("f := fact(n) => n + 1\n", dialect::v1()),
                "v1 must reject named fat-arrow syntax"
            );
        })
        .expect("spawn test thread")
        .join()
        .expect("test thread panicked");
}

/// Measured on live official oracles (`v2 2.0.33`, `v2.1-alpha.40`, `h-v1 1.1.37.02-H`,
/// `h-v2 2.0-beta.1`, `v1 1.1.37.02`):
/// - `++g`, `g++`, `--g`, and `g--` declare `g` as an implicit local in `v2`/`v2.1`
///   (even inside dead branches), throwing `UnsetError` if read before local assignment.
/// - `Prototype.OwnProps()` 2-variable iteration returns only `__Class` and plain/`Value`
///   own properties (skipping `__Init`, methods, and `Get`/`Set`/`Call` descriptors).
/// - `DeleteProp` returns plain/`Value` payloads and empty string (or `unset` in v2.1)
///   for `Get`/`Set`/`Call` descriptors or missing properties without invoking getters
///   or leaking internal `"Property descriptor"`.
/// - AHK_H `Struct.Size(field)` returns element/pointee size for arrays and typed non-text
///   pointers while `sizeof(...)` keeps the full byte size.
/// - `v1.1.37.02` global/assume-global semantics remain unaffected.
#[test]
fn wave3_inc_dec_locals_proto_ownprops_deleteprop_and_struct_size_isolated() {
    let v2_script = r#"
g := 10
f1() => (++g)
f2() => (g += 1)
f3() => (g := 9)
f4() {
    if false
        ++g
    return IsSet(g)
}
f5() {
    if false
        g++
    return IsSet(g)
}
f6() {
    if false
        --g
    return IsSet(g)
}
f7() {
    if false
        g--
    return IsSet(g)
}
s_err := ""
for i, fn in [f1, f2, f3] {
    try s_err .= i ":" fn() "|"
    catch as e
        s_err .= i ":" Type(e) "|"
}
s_dead := f4() ":" f5() ":" f6() ":" f7() ":" g

class C {
    x := 1
    ip {
        get => 10
    }
    im() => 5
}
C.Prototype.DefineProp("valp", {Value: 42})
C.Prototype.DefineProp("getp", {Get: (this) => 99})
ps := ""
for k, v in C.Prototype.OwnProps()
    ps .= k "=" (IsObject(v) ? Type(v) : v) ","

o := {a: 42}
o.DefineProp("b", {Value: 99})
o.DefineProp("g", {Get: (this) => 77})
o.DefineProp("s", {Set: (this, v) => ""})
o.DefineProp("c", {Call: (this) => 11})
da := o.DeleteProp("a")
db := o.DeleteProp("b")
dg := o.DeleteProp("g")
ds := o.DeleteProp("s")
dc := o.DeleteProp("c")
dm := o.DeleteProp("missing")
dp := Type(da) ":" da "|" Type(db) ":" db "|" Type(dg) ":" (IsSet(dg) ? dg : "<u/>") "|" Type(ds) ":" (IsSet(ds) ? ds : "<u/>") "|" Type(dc) ":" (IsSet(dc) ? dc : "<u/>") "|" Type(dm) ":" (IsSet(dm) ? dm : "<u/>")
FileAppend(s_err s_dead "|" ps "|" dp, "*")
"#;
    let (rv2, _) = run(v2_script, dialect::v2());
    assert!(rv2.ok, "v2: {:?}", rv2.error);
    assert_eq!(
        output(&rv2),
        "1:UnsetError|2:UnsetError|3:9|0:0:0:0:10|__Class=C,valp=42,|Integer:42|Integer:99|String:|String:|String:|String:"
    );

    let (rv21, _) = run(v2_script, dialect::v2_1());
    assert!(rv21.ok, "v2.1: {:?}", rv21.error);
    assert_eq!(
        output(&rv21),
        "1:UnsetError|2:UnsetError|3:9|0:0:0:0:10|__Class=C,valp=42,|Integer:42|Integer:99|String:|String:|String:|String:"
    );

    // Paired AHK_H `Struct.Size(field)` check (`h-v1` and `h-v2`).
    let (rh1, _) = run(
        "#NoEnv\ns := Struct(\"Ptr vp; Int *p; Char str[10]; WChar wstr[5]; Int arr[4]\")\nFileAppend, % s.Size(\"vp\") \":\" s.Size(\"p\") \":\" s.Size(\"str\") \":\" s.Size(\"wstr\") \":\" s.Size(\"arr\") \":\" sizeof(s.arr) \":\" sizeof(s.str) \":\" sizeof(s.p), *\n",
        dialect::h1(),
    );
    assert!(rh1.ok, "h1: {:?}", rh1.error);
    assert_eq!(output(&rh1), "8:4:1:2:4:16:10:8");

    let (rh2, _) = run(
        "s := Struct(\"Ptr vp; Int *p; Char str[10]; WChar wstr[5]; Int arr[4]\")\nFileAppend(s.Size(\"vp\") \":\" s.Size(\"p\") \":\" s.Size(\"str\") \":\" s.Size(\"wstr\") \":\" s.Size(\"arr\") \":\" sizeof(s.arr) \":\" sizeof(s.str) \":\" sizeof(s.p), \"*\")\n",
        dialect::h2(),
    );
    assert!(rh2.ok, "h2: {:?}", rh2.error);
    assert_eq!(output(&rh2), "8:4:1:2:4:16:10:8");

    // Paired v1.1.37.02 non-regression: inside function, `++g` on unset local yields blank string, leaving global intact.
    let (rv1, _) = run(
        "#NoEnv\ng := 10\nf() {\n  return ++g\n}\nFileAppend, % f() \":\" g, *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(output(&rv1), ":10");
}

/// Measured on live official oracles (`v1 1.1.37.02`, `v2 2.0.33`, `v2.1-alpha.40`):
/// - `(*SKIP)` advances the outer bump-along start position to where `(*SKIP)`
///   was passed on failure; `(*SKIP:name)` advances to the matching `(*MARK:name)`
///   position and is a no-op if unmarked or empty.
/// - `v1` `SetFormat, FloatFast, ...` keeps binary floats in variables until
///   formatted (matching `IntegerFast`), while slow `SetFormat, Float, ...`
///   formats eagerly on assignment.
#[test]
fn wave4_regex_skip_verbs_and_v1_floatfast_isolated() {
    let v2_script = r#"
p1 := RegExMatch("foo bar baz", "foo(*SKIP)(*FAIL)|\w+", &m1)
p2 := RegExMatch("foo1 foo2 bar", "foo\d(*SKIP)(*FAIL)|\w+", &m2)
p3 := RegExMatch("ab12 cd34", "(*MARK:M)ab(*SKIP:M)(*FAIL)|\w+", &m3)
p4 := RegExMatch("ab12 cd34", "ab(*MARK:M)12(*SKIP:M)(*FAIL)|\w+", &m4)
p5 := RegExMatch("aab", "a(*SKIP:missing)b|ab", &m5)
p6 := RegExMatch("aax", "a(*SKIP)b|ax", &m6)
FileAppend(
    p1 ":" (p1 ? m1[0] : "") "|"
    p2 ":" (p2 ? m2[0] : "") "|"
    p3 ":" (p3 ? m3[0] : "") "|"
    p4 ":" (p4 ? m4[0] : "") "|"
    p5 ":" (p5 ? m5[0] : "") "|"
    p6 ":" (p6 ? m6[0] : ""),
    "*"
)
"#;
    let expected = "5:bar|11:bar|2:b12|3:12|2:ab|0:";
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected, "{label} (*SKIP) mismatch");
    }

    let v1_script = r#"
#NoEnv
p1 := RegExMatch("foo bar baz", "foo(*SKIP)(*FAIL)|\w+", m1)
p2 := RegExMatch("ab12 cd34", "(*MARK:M)ab(*SKIP:M)(*FAIL)|\w+", m2)
p3 := RegExMatch("aax", "a(*SKIP)b|ax", m3)
zd := 3.14159 + 0
SetFormat, FloatFast, 0.2
zf := 3.14159 + 0
zdf := zd
SetFormat, FloatFast, 0.6
fast_out := zd "|" zf "|" zdf
SetFormat, Float, 0.2
zs := 3.14159 + 0
SetFormat, Float, 0.6
FileAppend, % p1 ":" m1 "|" p2 ":" m2 "|" p3 ":" m3 "|" fast_out "|" zs, *
"#;
    let (rv1, _) = run(v1_script, dialect::v1());
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(
        output(&rv1),
        "5:bar|2:b12|0:|3.141590|3.141590|3.141590|3.14"
    );
}

/// Measured live on official oracles (`v1 1.1.37.02`, `v2 2.0.33`, `v2.1-alpha.40`,
/// `h-v1 1.1.37.02-H`, `h-v2 2.0-beta.1`):
/// - `SplitPath` splits dotfiles at the leading dot (`.gitignore` -> ext `gitignore`,
///   stem `""`) across `v1`, `v2`, and `v2.1`.
/// - `x)` extended `#` comments respect the active newline convention (`CRLF` default
///   in `v1` vs `LF`/`AnyCrLf` in `v2`/`v2.1`).
/// - `ComObjValue` sign-extends `VT_BOOL` (`0xB`) as `-1` in `v1`/`h1`, while `v2`/`v2.1`
///   expose unsigned `65535`.
/// - AHK_H `Struct.IsPointer` returns `0` for `LPTSTR`/`LPCTSTR`/`PSTR` and `1` for
///   explicit `*` pointers (`Int *`, `Char *`, `WChar *`).
#[test]
fn wave5_splitpath_dotfiles_regex_x_crlf_vtbool_and_lptstr_ispointer_isolated() {
    let dotfile = if cfg!(target_os = "windows") {
        r"C:\dir\.gitignore"
    } else {
        "/dir/.gitignore"
    };
    let v2_script = format!(
        r#"
SplitPath("{dotfile}", &n, &d, &e, &ne, &drv)
p1 := RegExMatch("ab12", "x) ab # c`n \d+", &m1)
FileAppend(n "|" e "|" ne "|" p1 ":" m1[0], "*")
"#
    );
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(&v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(
            output(&rep),
            ".gitignore|gitignore||1:ab12",
            "{label} wave5 mismatch"
        );
    }

    let v1_script = r#"
#NoEnv
p := "C:\dir\.gitignore"
SplitPath, p, n, d, e, ne, drv
p1 := RegExMatch("ab12", "x) ab # c`n \d+", m1)
p2 := RegExMatch("ab12", "x) ab # c`r`n \d+", m2)
p3 := RegExMatch("ab12", "x)(*LF) ab # c`n \d+", m3)
FileAppend, % n "|" e "|" ne "|" p1 ":" m1 "|" p2 ":" m2 "|" p3 ":" m3, *
"#;
    let (rv1, _) = run(v1_script, dialect::v1());
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(
        output(&rv1),
        ".gitignore|gitignore||1:ab|1:ab12|1:ab12"
    );

    let (rh1, _) = run(
        "#NoEnv\ns := Struct(\"LPTSTR a; LPCTSTR b; PSTR c; Int *d; Char *e; WChar *f\")\nFileAppend, % s.IsPointer(\"a\") \":\" s.IsPointer(\"b\") \":\" s.IsPointer(\"c\") \":\" s.IsPointer(\"d\") \":\" s.IsPointer(\"e\") \":\" s.IsPointer(\"f\"), *\n",
        dialect::h1(),
    );
    assert!(rh1.ok, "h1: {:?}", rh1.error);
    assert_eq!(output(&rh1), "0:0:0:1:1:1");

    let (rh2, _) = run(
        "s := Struct(\"LPTSTR a; LPCTSTR b; PSTR c; Int *d; Char *e; WChar *f\")\nFileAppend(s.IsPointer(\"a\") \":\" s.IsPointer(\"b\") \":\" s.IsPointer(\"c\") \":\" s.IsPointer(\"d\") \":\" s.IsPointer(\"e\") \":\" s.IsPointer(\"f\"), \"*\")\n",
        dialect::h2(),
    );
    assert!(rh2.ok, "h2: {:?}", rh2.error);
    assert_eq!(output(&rh2), "0:0:0:1:1:1");
}

/// Measured live on official oracles (`v1 1.1.37.02`, `v2 2.0.33`, `v2.1-alpha.40`,
/// `h-v1 1.1.37.02-H`, `h-v2 2.0-beta.1`):
/// - `CaseSense = "Off"` (`false`) is ASCII-only in `InStr`, `StrCompare`, and
///   string equality; full Unicode folding requires `"Locale"`.
/// - AHK_H `Struct.GetCapacity()` returns `0` on non-pointer structs, and
///   `SetCapacity`/`GetCapacity` work on non-pointer fields (`64:0:64:64`).
#[test]
fn wave6_ascii_casesense_off_and_struct_nonptr_capacity_isolated() {
    let v2_script = r#"
FileAppend(
    InStr("ação", "ÇÃ", false) ":" InStr("ação", "ÇÃ", "Off") ":" InStr("ação", "ÇÃ", "Locale") ":"
    InStr("café", "CAFÉ", false) ":" InStr("café", "CAFÉ", "Locale") ":"
    InStr("abc", "ABC", false) ":" ("ação" = "AÇÃO") ":" (StrCompare("ação", "AÇÃO", false) = 0) ":" (StrCompare("ação", "AÇÃO", "Locale") = 0),
    "*"
)
"#;
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), "0:0:2:0:1:1:0:0:1", "{label} CaseSense mismatch");
    }

    let (rv1, _) = run(
        "#NoEnv\nFileAppend, % InStr(\"ação\", \"ÇÃ\", false) \":\" (\"ação\" = \"AÇÃO\"), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(output(&rv1), "0:0");

    let (rh1, _) = run(
        "#NoEnv\ns := Struct(\"Int a\")\nFileAppend, % s.SetCapacity(64) \":\" s.GetCapacity() \":\" s.SetCapacity(\"a\", 64) \":\" s.GetCapacity(\"a\"), *\n",
        dialect::h1(),
    );
    assert!(rh1.ok, "h1: {:?}", rh1.error);
    assert_eq!(output(&rh1), "64:0:64:64");

    let (rh2, _) = run(
        "s := Struct(\"Int a\")\nFileAppend(s.SetCapacity(64) \":\" s.GetCapacity() \":\" s.SetCapacity(\"a\", 64) \":\" s.GetCapacity(\"a\"), \"*\")\n",
        dialect::h2(),
    );
    assert!(rh2.ok, "h2: {:?}", rh2.error);
    assert_eq!(output(&rh2), "64:0:64:64");
}

/// Measured live on official oracles (`v1 1.1.37.02`, `h-v1 1.1.37.02-H`,
/// `v2 2.0.33`, `v2.1-alpha.40`, `h-v2 2.0-beta.1`):
/// - Backtick-0 (`` `0 ``) yields digit `'0'` (code 48), not NUL, across every dialect.
/// - `StrUpper`/`StrLower`/`StrTitle`, `Format("{:U}/{:L}/{:T}")`, and `RegExReplace`
///   `$U`/`$L`/`$T` use 1-to-1 `CharUpperW`/`CharLowerW` mappings (`ß`, `ı`, `ﬁ`, `ﬂ`,
///   `ς`, `İ` unchanged rather than expanded).
/// - `Format("{:.nf}")` uses MSVCRT round-half-away-from-zero in vanilla `v1` and
///   UCRT round-half-to-even in `v2`, `v2.1`, `h1`, and `h2`.
/// - `v1`/`h1` decimal float literals inside object/array literals preserve their
///   written text (`{f: 1.5}` -> `"1.5"`, `1.50` -> `"1.50"`, `.5` -> `".5"`),
///   including across `h1` `ObjDump`/`ObjLoad`.
#[test]
fn wave7_backtick0_case1to1_v1_format_rounding_and_container_floats_isolated() {
    let v2_script = r#"
FileAppend(
    Ord("`0") ":" StrLen("a`0b") ":" Ord(SubStr("a" Chr(0) "b", 2, 1)) "|"
    StrUpper("ß ı i İ ﬁ ﬂ ς σ ω äöü çã") "|"
    StrLower("ß İ I Σ ς Ω ÄÖÜ ÇÃ") "|"
    StrTitle("hello ßtest café-bar 123abc don't") "|"
    Format("{:.0f},{:.0f},{:.0f},{:.0f},{:.0f},{:.1f},{:.2f},{:.2f}", 0.5, 1.5, 2.5, -0.5, -2.5, 1.25, 1.125, 2.675) "|"
    RegExReplace("ßtest", "(.*)", "$U1:$T1"),
    "*"
)
"#;
    let expected_v2 = "48:3:0|ß ı I İ ﬁ ﬂ ς Σ Ω ÄÖÜ ÇÃ|ß İ i σ ς ω äöü çã|Hello ßtest Café-bar 123Abc Don't|0,2,2,-0,-2,1.2,1.12,2.67|ßTEST:ßtest:";
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1()), ("h2", dialect::h2())] {
        let (rep, _) = run(v2_script, d);
        assert!(rep.ok, "{label}: {:?}", rep.error);
        assert_eq!(output(&rep), expected_v2, "{label} wave7 mismatch");
    }

    let v1_script = r#"
#NoEnv
o := {a: 0x10, b: 1.50, c: 1.5, d: .5, g: 1.5 + 0}
FileAppend, % Asc("`0") ":" StrLen("a`0b") "|"
    . Format("{:U}|{:L}|{:T}", "ß ı i İ ﬁ ﬂ ς σ", "ß İ I Σ ς", "hello ßtest") "|"
    . Format("{:.0f},{:.0f},{:.0f},{:.0f},{:.0f},{:.1f},{:.2f},{:.2f}", 0.5, 1.5, 2.5, -0.5, -2.5, 1.25, 1.125, 2.675) "|"
    . o.a ":" o.b ":" o.c ":" o.d ":" o.g ":" ([1.5])[1], *
"#;
    let (rv1, _) = run(v1_script, dialect::v1());
    assert!(rv1.ok, "v1: {:?}", rv1.error);
    assert_eq!(
        output(&rv1),
        "48:3|ß ı I İ ﬁ ﬂ ς Σ|ß İ i σ ς|Hello ßtest|1,2,3,-1,-3,1.3,1.13,2.67|16:1.50:1.5:.5:1.500000:1.5"
    );

    let h1_script = r#"
#NoEnv
SetFormat, Float, 0.2
data := {f: 1.5, g: 1.5 + 0}
ObjDump(data, buf)
l := ObjLoad(&buf)
FileAppend, % Format("{:.0f},{:.0f},{:.0f}", 0.5, 1.5, 2.5) "|" data.f ":" data.g "|" l.f ":" l.g, *
"#;
    let (rh1, _) = run(h1_script, dialect::h1());
    assert!(rh1.ok, "h1: {:?}", rh1.error);
    assert_eq!(output(&rh1), "0,2,2|1.5:1.50|1.5:1.50");
}

#[test]
fn wave9_regex_anchors_clone_desc_atemp_and_v1_get_isolated() {
    // Measured live on v2.0.33, v2.1-alpha.40, h-v2 2.0-beta.1, v1.1.37.02, and h-v1 1.1.37.02-H:
    // 1. RegEx `\A`, `\z`, `\Z`, `\G` anchors (kept literal inside character classes).
    // 2. Object.Clone() copies DefineProp descriptor cells instead of sharing them.
    // 3. A_Temp omits trailing path separator (except filesystem root).
    // 4. v1 `base.M()` calls the base method with `this = Base` (while `base.__New()` keeps `this`),
    //    `Sub.s` triggers `Base.__Get(Sub, "s")`, `Base.s` reads own key `s`, `s.base` triggers
    //    `Base.__Get(s, "base")`, and explicit bare `return` in `__Get`/`__Set`/`__Call` stops
    //    propagation whereas falling off the end continues.
    let v2_script = r#"
o := Object()
o.DefineProp("q", {Value: 42})
c := o.Clone()
c.q := 77
class Base {
    __New(x) {
        this.x := x
    }
    M() => "BM:" (this = Base ? 1 : 0) ":" this.x
}
class Sub extends Base {
    M() => "SM:" super.M()
}
s := Sub(5)
t := A_Temp
endsSep := (StrLen(t) > 3 && (SubStr(t, -1) = "\" || SubStr(t, -1) = "/")) ? 1 : 0
FileAppend(
    RegExMatch("a`nb", "(?m)\Ab") ":"
    . RegExMatch("a`nb", "(?m)\Aa") ":"
    . RegExMatch("a`nb`n", "(?m)b\z") ":"
    . RegExMatch("a`nb`n", "(?m)b\Z") ":"
    . RegExMatch("a`nb", "(?m)b\Z") ":"
    . RegExMatch("a`nb`n", "D)b\Z") ":"
    . RegExMatch("xay", "(?<=\Gx)a") ":"
    . RegExMatch("xay", "(?<=\Ga)y", , 2) ":"
    . RegExMatch("aaa", "\Ga", , 2) ":"
    . RegExMatch("aba", "\Ga", , 4) ":"
    . RegExMatch("A", "[\A]") ":"
    . RegExMatch("Z", "[\Z]") ":"
    . RegExMatch("G", "[\G]") ":"
    . RegExMatch("z", "[\z]") "|"
    . RegExReplace("aaab", "\Ga", "X") ":"
    . RegExReplace("aaba", "\Ga", "X") ":"
    . RegExReplace("a`nb`n", "(?m)\Aa", "X") ":"
    . RegExReplace("a`nb`n", "(?m)b\Z", "X") "|"
    . o.q ":" c.q "|"
    . s.M() "|"
    . endsSep,
    "*"
)
"#;
    let expected_v2 = "0:1:0:3:3:3:2:3:2:0:1:1:1:1|XXXb:XXba:X\nb\n:a\nX\n|42:77|SM:BM:0:5|0";
    for d in [dialect::v2(), dialect::v2_1(), dialect::h2()] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), expected_v2, "{}", d.name());
    }

    let v1_script = r#"
#NoEnv
class Base {
    static s := 10
    __New(x) {
        this.x := x
    }
    __Get(k) {
        if (k = "bare")
            return
        if (k = "fall") {
            ; fall off end
        } else {
            return "BG:" k
        }
    }
    M() {
        return "BM:" (this = Base ? 1 : 0) ":" this.s
    }
}
class Sub extends Base {
    M() {
        return "SM:" base.M() ":" this.x
    }
}
s := new Sub(5)
class Base2 {
    __Get(k) {
        if (k = "stop")
            return
    }
    __Set(k, v) {
        if (k = "block")
            return
    }
}
class Sub2 extends Base2 {
}
s2 := new Sub2()
s2.block := 9
t := A_Temp
endsSep := (StrLen(t) > 3 && (SubStr(t, -1) = "\" || SubStr(t, -1) = "/")) ? 1 : 0
FileAppend, % s.M() "|" Sub.s "|" Base.s "|" s.base "|" s.bare "|" s2.base.__Class "|" s2.stop "|" (s2.HasKey("block") ? 1 : 0) "|" endsSep "|" RegExReplace("aaba", "\Ga", "X"), *
"#;
    let expected_v1 = "SM:BM:1:10:5|BG:s|10|BG:base||Sub2||0|0|XXba";
    for d in [dialect::v1(), dialect::h1()] {
        let (r, _) = run(v1_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), expected_v1, "{}", d.name());
    }
}

#[test]
fn wave11_getkey_sc_vk_name_and_v21_optional_chain_coalesce_isolated() {
    // Measured live on v2.0.33, v2.1-alpha.40, h-v2 2.0-beta.1, v1.1.37.02, and h-v1 1.1.37.02-H:
    // 1. GetKeyVK/GetKeySC/GetKeyName use Windows PC scan codes (extended keys include 0x100)
    //    and include F11-F24, RShift (0x136), LWin/RWin, Browser_*, etc.
    //    Non-extended NumpadIns..NumpadDel report Insert..Delete in v2 family vs NumpadIns..NumpadDel in v1.
    // 2. In v2.1-alpha.40, `o?.b ?? "M"` checks whether `o` is unset (throwing PropertyError if `o`
    //    is set and lacks `b`), whereas bare `o.b ?? "M"` and `o.b? ?? "M"` fall back to `"M"`.
    let v2_script = r#"
FileAppend(
    GetKeyVK("Delete") "/" GetKeySC("Delete") "/" GetKeyName("Delete") "|"
    . GetKeyVK("F12") "/" GetKeySC("F12") "/" GetKeyName("F12") "|"
    . GetKeyVK("F24") "/" GetKeySC("F24") "/" GetKeyName("F24") "|"
    . GetKeyVK("RShift") "/" GetKeySC("RShift") "/" GetKeyName("RShift") "|"
    . GetKeyVK("LWin") "/" GetKeySC("LWin") "/" GetKeyName("LWin") "|"
    . GetKeyVK("Browser_Back") "/" GetKeySC("Browser_Back") "/" GetKeyName("Browser_Back") "|"
    . GetKeyVK("NumpadIns") "/" GetKeySC("NumpadIns") "/" GetKeyName("NumpadIns") "|"
    . GetKeyName("NumpadEnter") "/" GetKeyName("vkD"),
    "*"
)
"#;
    let expected_v2 = "46/339/Delete|123/88/F12|135/118/F24|161/310/RShift|91/347/LWin|166/362/Browser_Back|45/82/Insert|NumpadEnter/Enter";
    for d in [dialect::v2(), dialect::v2_1(), dialect::h2()] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), expected_v2, "{}", d.name());
    }

    let v1_script = r#"
#NoEnv
FileAppend, % GetKeyVK("RShift") "/" GetKeySC("RShift") "/" GetKeyName("RShift") "|"
    . GetKeyVK("NumpadIns") "/" GetKeySC("NumpadIns") "/" GetKeyName("NumpadIns") "|"
    . GetKeyVK("NumpadDel") "/" GetKeySC("NumpadDel") "/" GetKeyName("NumpadDel"), *
"#;
    for d in [dialect::v1(), dialect::h1()] {
        let (r, _) = run(v1_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), "161/310/RShift|45/82/NumpadIns|46/83/NumpadDel", "{}", d.name());
    }

    let v21_script = r#"
o := {a: 1}
u := unset
r1 := o.b ?? "M"
try r2 := o?.b ?? "M"
catch as e
    r2 := "ERR:" e.__Class
try r3 := (o?.b) ?? "M"
catch as e
    r3 := "ERR:" e.__Class
r4 := o.b? ?? "M"
r5 := (o.b?) ?? "M"
r6 := u?.b ?? "M"
m := Map()
try r7 := m["k"] ?? "M"
catch as e
    r7 := "ERR:" e.__Class
FileAppend(r1 "|" r2 "|" r3 "|" r4 "|" r5 "|" r6 "|" r7, "*")
"#;
    let (rv21, _) = run(v21_script, dialect::v2_1());
    assert!(rv21.ok, "v2.1: {:?}", rv21.error);
    assert_eq!(
        output(&rv21),
        "M|ERR:PropertyError|ERR:PropertyError|M|M|M|ERR:UnsetItemError"
    );
}

#[test]
fn wave13_error_hierarchy_and_nested_class_statics_isolated() {
    // Measured live on v2.0.33, v2.1-alpha.40, h-v2 2.0-beta.1, v1.1.37.02, and h-v1 1.1.37.02-H:
    // 1. catch ValueError matches IndexError; catch UnsetError matches UnsetItemError,
    //    MemberError, PropertyError, and MethodError; catch MemberError matches PropertyError
    //    and MethodError.
    // 2. Nested classes initialize static fields and static __New after outer static fields
    //    and before outer static __New (`Oa,Ib,In,On`).
    let v2_script = r#"
global trace := ""
rec(m) {
    global trace
    trace .= m ","
    return m
}
class Outer {
    static a := rec("Oa")
    static __New() {
        rec("On")
    }
    class Inner {
        static b := rec("Ib")
        static __New() {
            rec("In")
        }
        Get() => Outer.Inner.b
    }
}
trace .= "MID,"
try {
    throw IndexError("idx")
} catch ValueError as e {
    c1 := e.__Class
}
try {
    throw PropertyError("prop")
} catch MemberError as e {
    c2 := e.__Class
}
try {
    throw MethodError("meth")
} catch UnsetError as e {
    c3 := e.__Class
}
try {
    throw UnsetItemError("item")
} catch UnsetError as e {
    c4 := e.__Class
}
FileAppend(trace "|" Outer.a ":" Outer.Inner.b ":" Outer.Inner().Get() "|" c1 ":" c2 ":" c3 ":" c4, "*")
"#;
    let expected_v2 = "Oa,Ib,In,On,MID,|Oa:Ib:Ib|IndexError:PropertyError:MethodError:UnsetItemError";
    for d in [dialect::v2(), dialect::v2_1(), dialect::h2()] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), expected_v2, "{}", d.name());
    }

    let v1_script = r#"
#NoEnv
class Outer {
    static a := "Oa"
    class Inner {
        static b := "Ib"
    }
}
FileAppend, % Outer.a ":" Outer.Inner.b, *
"#;
    for d in [dialect::v1(), dialect::h1()] {
        let (r, _) = run(v1_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), "Oa:Ib", "{}", d.name());
    }
}

#[test]
fn wave15_objgetbase_primitives_isolated() {
    // Measured live on v2.0.33 and v1.1.37.02:
    // In v2 family, ObjGetBase returns the prototype of Integer, Float, String,
    // and VarRef (and empty/unset for Any.Prototype). In v1 family, non-objects
    // are rejected.
    let v2_script = r#"
v := 1
r := &v
FileAppend(
    (ObjGetBase(1) == Integer.Prototype) ":"
    . (ObjGetBase(1.5) == Float.Prototype) ":"
    . (ObjGetBase("x") == String.Prototype) ":"
    . (ObjGetBase(r) == VarRef.Prototype) ":"
    . (ObjGetBase({}) == Object.Prototype) ":"
    . (ObjGetBase([]) == Array.Prototype) ":"
    . (ObjGetBase(Map()) == Map.Prototype) ":"
    . HasBase(1, Number.Prototype) ":"
    . (ObjGetBase(Any.Prototype) = ""),
    "*"
)
"#;
    for d in [dialect::v2(), dialect::h2()] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), "1:1:1:1:1:1:1:1:1", "{}", d.name());
    }

    let v21_script = v2_script.replace(
        "(ObjGetBase(Any.Prototype) = \"\")",
        "((ObjGetBase(Any.Prototype) ?? \"\") = \"\")",
    );
    let (rv21, _) = run(&v21_script, dialect::v2_1());
    assert!(rv21.ok, "v2.1: {:?}", rv21.error);
    assert_eq!(output(&rv21), "1:1:1:1:1:1:1:1:1");

    let v1_script = r#"
#NoEnv
FileAppend, % "[" ObjGetBase(1) "]", *
"#;
    let (rv1, _) = run(v1_script, dialect::v1());
    assert!(!rv1.ok);
    assert_eq!(rv1.error.as_deref(), Some("Parameter #1 invalid."));
}

#[test]
fn wave18_super_nested_closure_and_v21_maybe_compound_assign_isolated() {
    // Measured live on v2.0.33 and v2.1-alpha.40:
    // - `super` inside nested functions or nested fat-arrow closures is a load error:
    //   `"Super" is valid only inside a class.`
    // - Direct method fat-arrows, getters, static methods, and nested classes still allow `super`.
    let nested_fn = r#"
class Base {
    Get() => 1
}
class Sub extends Base {
    M() {
        inner() {
            return super.Get()
        }
        return inner()
    }
}
FileAppend(Sub().M(), "*")
"#;
    let nested_arrow = r#"
class Base {
    x := 1
}
class Sub extends Base {
    M() => () => super.x
}
FileAppend(Sub().M()(), "*")
"#;
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let e1 = ahk::parse_with(nested_fn, d).expect_err(&format!("{label} nested fn must fail"));
        assert!(
            e1.message.starts_with("\"Super\" is valid only inside a class."),
            "{label} nested fn error: {:?}",
            e1.message
        );
        let e2 = ahk::parse_with(nested_arrow, d).expect_err(&format!("{label} nested arrow must fail"));
        assert!(
            e2.message.starts_with("\"Super\" is valid only inside a class."),
            "{label} nested arrow error: {:?}",
            e2.message
        );
        // Non-regression: direct method arrow, getter, static method, and nested class still allow `super`.
        let ok_script = r#"
class Base {
    static sx := 9
    M() => 3
}
class Sub extends Base {
    static SM() => super.sx
    FM() => super.M()
    P {
        get => super.M() + 1
    }
    class Inner extends Base {
        IM() => super.M() + 2
    }
}
s := Sub()
FileAppend(Sub.SM() ":" s.FM() ":" s.P ":" Sub.Inner().IM(), "*")
"#;
        let (rok, _) = run(ok_script, d);
        assert!(rok.ok, "{label} valid super: {:?}", rok.error);
        assert_eq!(output(&rok), "9:3:4:5", "{label} valid super mismatch");
    }

    // Paired v1.1.37.02 non-regression: `base.M()` still works in v1.
    let (rv1, _) = run(
        "#NoEnv\nclass Base {\n    M() {\n        return 7\n    }\n}\nclass Sub extends Base {\n    M() {\n        return base.M() + 1\n    }\n}\ns := new Sub()\nFileAppend, % s.M(), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1 base.M: {:?}", rv1.error);
    assert_eq!(output(&rv1), "8");

    // Measured live on v2.1-alpha.40: compound assignment RHS that may be unset
    // (`o?.p`, `o?.f()`, `(x?)`, `(x ?? unset)`, `o?.a.b`) fails at load with
    // `This operator's right operand must not be unset.`, whereas `:=`, `??=`,
    // binary `+`/`.`, and `(x ?? 1)` load and run cleanly.
    for bad in [
        "o := {p: 1}\ns := \"\"\ns .= o?.p\n",
        "o := {p: 1}\ns := \"\"\ns .= (o?.p)\n",
        "o := {a: {b: 1}}\ns := \"\"\ns .= o?.a.b\n",
        "x := 1\ns := \"\"\ns .= (x?)\n",
        "x := 1\ns := \"\"\ns .= (x ?? unset)\n",
        "o := {p: 2}\ns := 4\ns /= o?.p\n",
        "o := {p: 2}\ns := 4\ns *= o?.p\n",
    ] {
        let err = ahk::parse_with(bad, dialect::v2_1())
            .expect_err(&format!("v2.1 must reject compound unset RHS: {bad}"));
        assert!(
            err.message.starts_with(
                "This operator's right operand must not be unset.\n     Specifically: "
            ),
            "case: {bad}, got: {:?}",
            err.message
        );
    }
    let (rv21_ok, _) = run(
        "o := {p: 1}\nx := 1\ns1 := o?.p\ns2 := unset\ns2 ??= o?.p\ns3 := \"\"\ns3 .= (x ?? 1)\nFileAppend(s1 \":\" s2 \":\" s3 \":\" (1 + o?.p) \":\" (\"a\" . o?.p), \"*\")\n",
        dialect::v2_1(),
    );
    assert!(rv21_ok.ok, "v2.1 ok: {:?}", rv21_ok.error);
    assert_eq!(output(&rv21_ok), "1:1:1:2:a1");
}

#[test]
fn wave19_static_super_prop_item_v21_unset_coalesce_maybe_and_h1_objdump() {
    // Measured live on v2.0.33 (and v2.1-alpha.40):
    // - In a static method, `super.__New()`, `super.M()`, `super.P`, `super.P := v`,
    //   `super.P[k]`, `super.P[k] := v`, `super.fn()`, and `DefineProp` descriptors
    //   keep `this` as the caller subclass, while plain `super.sx` reads base's own value.
    // - Instance `super.Prop[k] := value` invokes the base parameterized setter.
    let static_super = r#"
trace := ""
class Base0 {
    static F() => this.Prototype.__Class ":Base0"
}
class A extends Base0 {
    static sx := 1
    static __New() {
        global trace
        trace .= "A(" this.Prototype.__Class "),"
        this.sx += 10
    }
    static P {
        get => this.Prototype.__Class ":" this.sx
        set => this.who := this.Prototype.__Class "=" value
    }
    static M[k] {
        get => this.Prototype.__Class ":g:" k
        set => this.last := this.Prototype.__Class ":s:" k "=" value
    }
    static fn := (this, x) => this.Prototype.__Class ":" x
    Prop[k] {
        get => "Ag:" k
        set => this.last := "As:" k "=" value
    }
}
class B extends A {
    static __New() {
        global trace
        trace .= "B(" this.Prototype.__Class "),"
        super.__New()
        this.sx += 100
    }
    static T() {
        super.P := 42
        super.M["z"] := 9
        return super.P "|" super.sx "|" super.M["z"] "|" B.who "|" A.HasOwnProp("who") "|" B.last "|" A.HasOwnProp("last") "|" super.fn(7) "|" super.F()
    }
    Prop[k] {
        get => "Bg:" super.Prop[k]
        set {
            super.Prop[k] := value
            this.last .= "|B"
        }
    }
}
inst := B()
inst.Prop["x"] := 5
FileAppend(trace A.sx ":" B.sx "|" B.T() "|" inst.Prop["x"] "|" inst.last, "*")
"#;
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(static_super, d);
        assert!(r.ok, "{label} static_super: {:?}", r.error);
        assert_eq!(
            output(&r),
            "A(A),B(B),A(B),11:121|B:121|11|B:g:z|B=42|0|B:s:z=9|0|B:7|B:Base0|Bg:Ag:x|As:x=5|B",
            "{label} static_super mismatch"
        );
    }

    // Measured live on v2.1-alpha.40: optional `b := unset` coalesces with `??`,
    // `u?.a++` / `++u?.a` short-circuit cleanly, and `u?.a.b += bump()` skips `bump()`.
    let v21_script = r#"
g := (a, b := unset) => a ":" (b ?? "U")
calls := 0
bump() {
    global calls
    calls += 1
    return 5
}
o := {a: 10}
u := unset
o?.a++
++o?.a
u?.a++
++u?.a
(u?.a.b += bump())
FileAppend(g(1) "|" g(1, 2) "|" o.a "|" IsSet(u) "|" calls, "*")
"#;
    let (rv21, _) = run(v21_script, dialect::v2_1());
    assert!(rv21.ok, "v2.1 script: {:?}", rv21.error);
    assert_eq!(output(&rv21), "1:U|1:2|12|0|0");

    // Paired v1.1.37.02 non-regression: `base.M()` still binds `this` to Base class object in v1.
    let (rv1, _) = run(
        "#NoEnv\nclass A {\n    static sx := 1\n    M() {\n        return this.sx\n    }\n}\nclass B extends A {\n    static sx := 2\n    M() {\n        return base.M()\n    }\n}\no := new B()\nFileAppend, % o.M(), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1 base.M static: {:?}", rv1.error);
    assert_eq!(output(&rv1), "1");

    // Measured live on h-v1 1.1.37.02-H: non-numeric ObjDump Mode uses leading-integer atoi().
    // (TestDesktop has no Zip/AES provider, so mode "2abc" is verified live on target/debug/ahk.exe
    // against ahk-mcp h-v1; here we verify non-numeric "pw123" defaults to plain mode 0.)
    let (rh1, _) = run(
        "#NoEnv\nd := {a: 1}\ns1 := ObjDump(d, b1, \"pw123\")\nr1 := ObjLoad(&b1)\nFileAppend, % (s1 > 0) \":\" r1.a, *\n",
        dialect::h1(),
    );
    assert!(rh1.ok, "h1 objdump mode: {:?}", rh1.error);
    assert_eq!(output(&rh1), "1:1");
}

#[test]
fn wave20_switch_casesense_strcompare_off_and_v1_regex_mark() {
    // Measured live on v2.0.33 and v2.1-alpha.40:
    // - `Switch x` (no CaseSense arg) uses value equality (1 == 1.0 == "1" == "01" == "1.0", "a" != "A").
    // - `Switch x, "On"|"Off"|"Locale"` compares string forms (1 != 1.0, "01" != "1", 1 == "1").
    // - `StrCompare("ä", "Ä", "Off")` returns ASCII-folded UTF-16 code-unit diff (32), while
    //   `"On"` and `"Locale"` return -1/0/1.
    let script = r#"
s0(a, b) {
    switch a {
        case b: return 1
        default: return 0
    }
}
s_on(a, b) {
    switch a, "On" {
        case b: return 1
        default: return 0
    }
}
s_off(a, b) {
    switch a, "Off" {
        case b: return 1
        default: return 0
    }
}
s_loc(a, b) {
    switch a, "Locale" {
        case b: return 1
        default: return 0
    }
}
o := ""
o .= "NONE:" s0("a","A") s0(1,1.0) s0(1.0,1) s0(1,"1") s0(1,"01") s0(1,"1.0") "|"
o .= "ON:" s_on("a","A") s_on(1,1.0) s_on(1.0,1) s_on(1,"1") s_on(1,"01") s_on(1,"1.0") "|"
o .= "OFF:" s_off("a","A") s_off(1,1.0) s_off(1.0,1) s_off(1,"1") s_off(1,"01") s_off(1,"1.0") "|"
o .= "LOC:" s_loc("a","A") s_loc("ä","Ä") s_loc(1,1.0) s_loc(1,"1") s_loc(1,"01") "|"
o .= StrCompare("ä", "Ä", "Off") ":" StrCompare("ä", "Ä", "On") ":" StrCompare("z", "a", "Off") ":" StrCompare("a", "z", "On")
FileAppend(o, "*")
"#;
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(script, d);
        assert!(r.ok, "{label} wave20: {:?}", r.error);
        assert_eq!(
            output(&r),
            "NONE:011111|ON:000100|OFF:100100|LOC:11010|32:1:25:-1",
            "{label} wave20 mismatch"
        );
    }

    // Measured live on v1.1.37.02: `O)` match object exposes `Mark()` method, `Mark` property,
    // and bracket access `m["Mark"]` (plus `m["Count"]`, `m["Pos"]`, etc.); a group named `Mark`
    // shadows property/bracket reads while `m.Mark()` still returns the `(*MARK:...)` value.
    let (rv1, _) = run(
        "#NoEnv\np := RegExMatch(\"ab\", \"O)a(*MARK:MK)b\", m)\np2 := RegExMatch(\"ab\", \"O)a(*MARK:MK)(?P<Mark>b)\", m2)\nFileAppend, % p \":\" m.Mark() \":\" m.Mark \":\" m[\"Mark\"] \":\" m[\"Count\"] \"|\" m2.Mark \":\" m2[\"Mark\"] \":\" m2.Mark(), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1 regex mark: {:?}", rv1.error);
    assert_eq!(output(&rv1), "1:MK:MK:MK:0|b:b:MK");

    // Measured live on v2.1-alpha.40: deep optional chains skip index/argument/value evaluation.
    let (rv21_skip, _) = run(
        "calls := 0\nbump() {\n global calls\n calls += 1\n return 1\n}\nu := unset\nr := u?.a.b[bump()]\nu?.a.b[bump()] := bump()\nu?.a.b.m(bump())\nFileAppend(calls \":\" IsSet(r), \"*\")\n",
        dialect::v2_1(),
    );
    assert!(rv21_skip.ok, "v2.1 deep skip: {:?}", rv21_skip.error);
    assert_eq!(output(&rv21_skip), "0:0");

    // Paired v1.1.37.02 non-regression: Switch obeys StringCaseSense and ignores parameter #2.
    let (rv1_sw, _) = run(
        "#NoEnv\nStringCaseSense, On\ns := \"a\"\nSwitch, s\n{\ncase \"A\": r := \"UP\"\ndefault: r := \"LOW\"\n}\nFileAppend, % r, *\n",
        dialect::v1(),
    );
    assert!(rv1_sw.ok, "v1 switch: {:?}", rv1_sw.error);
    assert_eq!(output(&rv1_sw), "LOW");
}

#[test]
fn wave22_strreplace_locale_and_v21_maybe_dynamic_member() {
    // Measured live on v2.0.33: `StrReplace(..., "Locale")` uses Unicode folding
    // (`"äÄä"` -> `"XXX"`), while `"Off"` uses ASCII-only folding (`"XÄX"`).
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(
            "FileAppend(StrReplace(\"äÄä\", \"ä\", \"X\", \"Off\") \"|\" StrReplace(\"äÄä\", \"ä\", \"X\", \"Locale\") \"|\" StrReplace(\"äÄä\", \"ä\", \"X\", \"On\") \"|\" StrReplace(\"ßSS\", \"ss\", \"#\", \"Locale\"), \"*\")\n",
            d,
        );
        assert!(r.ok, "{label} strreplace: {:?}", r.error);
        assert_eq!(output(&r), "XÄX|XXX|XÄX|ß#", "{label} strreplace mismatch");
    }

    // Measured live on v2.1-alpha.40: `u?.%getKey()%`, `u?.%getKey()%(getKey())`, and
    // `u?.%getKey()% := getKey()` skip evaluating dynamic member names when `u` is unset.
    let (rv21, _) = run(
        "calls := 0\ngetKey() {\n global calls\n calls += 1\n return \"x\"\n}\no := {x: 42}\nu := unset\nr1 := o?.%getKey()%\nr2 := u?.%getKey()%\nr3 := u?.%getKey()%(getKey())\nu?.%getKey()% := getKey()\nFileAppend(r1 \":\" IsSet(r2) \":\" IsSet(r3) \":\" calls, \"*\")\n",
        dialect::v2_1(),
    );
    assert!(rv21.ok, "v2.1 maybe dyn: {:?}", rv21.error);
    assert_eq!(output(&rv21), "42:0:0:1");

    // Paired v1.1.37.02 non-regression: StrReplace defaults to ASCII-only insensitive match.
    let (rv1, _) = run(
        "#NoEnv\nFileAppend, % StrReplace(\"äÄä\", \"ä\", \"X\"), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1 strreplace: {:?}", rv1.error);
    assert_eq!(output(&rv1), "XÄX");
}

#[test]
fn wave23_super_dynamic_member_and_meta_call() {
    // Measured live on v2.0.33: `super.%name%(params*)` parses inside a class
    // and dispatches to the base class's `__Call` meta-function.
    let script = r#"
class Base {
    __New(a := 1) {
        this.a := a
    }
    Val => this.a * 2
    __Call(name, params) => "BC:" name ":" params.Length
}
class Sub extends Base {
    __New(a := 5) {
        super.__New(a + 1)
    }
    Val => super.Val + 10
    __Call(name, params) => "SC:" super.%name%(params*)
}
s := Sub(3)
FileAppend(s.a ":" s.Val ":" s.Missing(1, 2), "*")
"#;
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(script, d);
        assert!(r.ok, "{label} wave23: {:?}", r.error);
        assert_eq!(output(&r), "4:18:SC:BC:Missing:2", "{label} wave23 mismatch");
    }

    // Paired v1.1.37.02 non-regression: `base.Missing()` returns empty string without error.
    let (rv1, _) = run(
        "#NoEnv\nclass Base {\n    M() {\n        return 7\n    }\n}\nclass Sub extends Base {\n    M() {\n        return base.M() \":\" base.Missing()\n    }\n}\no := new Sub()\nFileAppend, % o.M(), *\n",
        dialect::v1(),
    );
    assert!(rv1.ok, "v1 wave23: {:?}", rv1.error);
    assert_eq!(output(&rv1), "7:");
}

#[test]
fn wave24_keysharp_array_stmt_argument_error_and_varref_name_isolated_from_v2() {
    // Measured live on Keysharp.exe 0.0.0.19 vs AutoHotkey v2.0.33 and v2.1-alpha.40:
    // - KeySharp allows expression statements starting with `[` (`[3, 1, 2].Sort()`),
    //   throws `ArgumentError` for too-few arguments, and exposes read-only `VarRef.Name`.
    // - Vanilla v2 and v2.1 reject leading `[` statements at load time and throw
    //   `PropertyError` on `vr.Name` and plain `Error` on too-few arguments.
    let ks_script = r#"
o := ""
try {
    [3, 1, 2].Sort()
    o .= "NOERR|"
} catch as e {
    o .= Type(e) ":" e.Message "|"
}
myVar := 42
vr := &myVar
o .= vr.Name ":" vr.HasProp("Name") "|"
try {
    vr.Name := "other"
    o .= "SET"
} catch as e {
    o .= Type(e) ":" e.Message
}
FileAppend(o, "*")
"#;
    let (r_ks, _) = run(ks_script, dialect::ks());
    assert!(r_ks.ok, "ks wave24: {:?}", r_ks.error);
    assert_eq!(
        output(&r_ks),
        "ArgumentError:Too few parameters passed to function.|myVar:1|Error:Property is read-only."
    );

    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let err = ahk::parse_with("[3, 1, 2].Push(4)\n", d)
            .expect_err("v2/v2.1 must reject leading array expression statement");
        assert!(
            err.message
                .starts_with("This line does not contain a recognized action."),
            "{label} parse err: {}",
            err.message
        );

        let (r_v2, _) = run(
            "myVar := 42\nvr := &myVar\no := vr.HasProp(\"Name\") \"|\"\ntry {\n    o .= vr.Name\n} catch as e {\n    o .= Type(e)\n}\no .= \"|\"\nf := (x) => x\ntry {\n    f()\n} catch as e {\n    o .= Type(e)\n}\nFileAppend(o, \"*\")\n",
            d,
        );
        assert!(r_v2.ok, "{label} wave24: {:?}", r_v2.error);
        assert_eq!(output(&r_v2), "0|PropertyError|Error", "{label} wave24 mismatch");
    }
}


#[test]
fn the_sentinel_of_a_refused_pixel_is_printed_by_each_family_the_way_its_official_prints_it() {
    // Measured on the isolated desktop of `ahk-mcp`, where the `GetPixel`
    // of the desktop answers `CLR_INVALID` (`0xFFFFFFFF`):
    // - the v1.1.37.02 prints the dword whole (`0xFFFFFFFF`) in the default
    //   and `Alt` modes and `0xFFFFFF` (the three bytes of `bgr_to_rgb`) in
    //   the `RGB` mode, with `ErrorLevel` zero; the `Slow` mode copies the
    //   pixel and answers the blank text with `ErrorLevel` one when the copy
    //   fails (`script_autoit.cpp:174-201` of the v1.1);
    // - the v2 family (v2.0.33, v2.1-alpha.40, h-v2) prints the String
    //   `0xFFFFFF` (`_stprintf(buf, _T("0x%06X"), bgr_to_rgb(color))`,
    //   `script_autoit.cpp:149-196` of the v2.0) and the `Slow` mode throws
    //   the failure of the copy, "(6) The handle is invalid.".
    for make in THE_V1_FAMILY {
        let the_dialect = make();
        let source = concat!(
            "PixelGetColor, c, 1, 2\n",
            "el1 := ErrorLevel\n",
            "PixelGetColor, cr, 1, 2, RGB\n",
            "el2 := ErrorLevel\n",
            "PixelGetColor, ca, 1, 2, Alt\n",
            "el3 := ErrorLevel\n",
            "PixelGetColor, cs, 1, 2, Slow\n",
            "el4 := ErrorLevel\n",
            "FileAppend, % c \"|\" el1 \"|\" cr \"|\" el2 \"|\" ca \"|\" el3 \"|\" cs \"|\" el4, *\n",
        );
        let statements = ahk::parse_with(source, the_dialect).expect("the script parses");
        let mut desktop = TestDesktop {
            refused_the_pixel: true,
            ..TestDesktop::default()
        };
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(the_dialect)
            .with_source(source)
            .run(&statements);
        assert!(report.ok, "{}: {:?}", the_dialect.name(), report.error);
        assert_eq!(
            output(&report),
            "0xFFFFFFFF|0|0xFFFFFF|0|0xFFFFFFFF|0||1",
            "{}: the sentinel of the v1 family",
            the_dialect.name()
        );
    }
    for make in THE_V2_FAMILY {
        let the_dialect = make();
        let source = concat!(
            "c := PixelGetColor(1, 2)\n",
            "o := c \"|\" Type(c)\n",
            "try {\n",
            "    s := PixelGetColor(1, 2, \"Slow\")\n",
            "    o .= \"|slow=ok\"\n",
            "} catch as e {\n",
            "    o .= \"|\" e.Message\n",
            "}\n",
            "FileAppend(o, \"*\")\n",
        );
        let statements = ahk::parse_with(source, the_dialect).expect("the script parses");
        let mut desktop = TestDesktop {
            refused_the_pixel: true,
            ..TestDesktop::default()
        };
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(the_dialect)
            .with_source(source)
            .run(&statements);
        assert!(report.ok, "{}: {:?}", the_dialect.name(), report.error);
        assert_eq!(
            output(&report),
            "0xFFFFFF|String|(6) The handle is invalid.",
            "{}: the sentinel of the v2 family",
            the_dialect.name()
        );
    }
}

#[test]
fn qpv_v1_object_identity_keys_pointer_roundtrip_and_call_precedence_isolated_from_v2() {
    // Measured live via ahk-mcp on v1.1.37.02 vs v2.0.34 / v2.1-alpha.40:
    // - v1 supports object-identity keys on `{}` (`o[a]`, `ObjRawSet`, `ObjRawGet`,
    //   `HasKey`, `Delete`), `&objVar` -> `Object(&b) == b`, and `__Call` intercepts
    //   built-in methods such as `.Clone()` before Object's built-in handler.
    let v1_script = concat!(
        "#NoEnv\n",
        "a := {}, b := {}, o := {}\n",
        "o[a] := \"KA\"\n",
        "ObjRawSet(o, b, \"KB\")\n",
        "r1 := o[a] \"|\" o.HasKey(b) \"|\" ObjHasKey(o, a) \"|\" ObjRawGet(o, b)\n",
        "o.Delete(a)\n",
        "r2 := o.HasKey(a) \"|\" (Object(&b) == b)\n",
        "class Router {\n",
        "    __Call(name, args*) {\n",
        "        if (name = \"Clone\")\n",
        "            return \"ROUTED\"\n",
        "    }\n",
        "}\n",
        "rc := new Router()\n",
        "r3 := rc.Clone()\n",
        "FileAppend, % r1 \"|\" r2 \"|\" r3, *\n",
    );
    for make in THE_V1_FAMILY {
        let d = make();
        let (r, _) = run(v1_script, d);
        assert!(r.ok, "{}: {:?}", d.name(), r.error);
        assert_eq!(output(&r), "KA|1|1|KB|0|1|ROUTED", "{}", d.name());
    }

    // Paired v2 / v2.1 non-regression: Map owns object-identity keys, `&b` yields VarRef,
    // and `.Clone()` calls built-in Clone instead of `__Call`.
    let v2_script = concat!(
        "a := {}, b := {}, m := Map()\n",
        "m[a] := \"KA\"\n",
        "m.Set(b, \"KB\")\n",
        "r1 := m[a] \"|\" m.Has(b) \"|\" m.Get(b)\n",
        "m.Delete(a)\n",
        "r2 := m.Has(a) \"|\" Type(&b)\n",
        "class Router {\n",
        "    __Call(name, args) {\n",
        "        return \"ROUTED\"\n",
        "    }\n",
        "}\n",
        "rc := Router()\n",
        "r3 := Type(rc.Clone())\n",
        "FileAppend(r1 \"|\" r2 \"|\" r3, \"*\")\n",
    );
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{label}: {:?}", r.error);
        assert_eq!(output(&r), "KA|1|KB|0|VarRef|Router", "{label}");
    }
}

#[test]
fn settimer_nested_closure_with_name_fires_and_cancels_in_v2_and_v21_without_breaking_v1() {
    // Measured live via ahk-mcp on v2.0.34 and v2.1-alpha.40: a nested function / closure
    // passed to SetTimer fires repeatedly and preserves captured locals across ticks even
    // though `.Name` is non-empty.
    let v2_script = concat!(
        "out := \"\"\n",
        "_Run() {\n",
        "    x := 0\n",
        "    Tick() {\n",
        "        global out\n",
        "        x += 1\n",
        "        out .= x \",\"\n",
        "        if (x >= 3) {\n",
        "            SetTimer(Tick, 0)\n",
        "        }\n",
        "    }\n",
        "    SetTimer(Tick, 10)\n",
        "}\n",
        "_Run()\n",
        "Sleep(200)\n",
        "FileAppend(out, \"*\")\n",
    );
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let (r, _) = run(v2_script, d);
        assert!(r.ok, "{label}: {:?}", r.error);
        assert_eq!(output(&r), "1,2,3,", "{label}");
    }

    // Paired v1.1.37.02 non-regression: SetTimer with label keeps running independently.
    let v1_script = concat!(
        "#NoEnv\n",
        "ticks := 0\n",
        "SetTimer, Tick, 10\n",
        "Sleep, 200\n",
        "FileAppend, % ticks, *\n",
        "return\n",
        "Tick:\n",
        "ticks += 1\n",
        "if (ticks >= 3)\n",
        "    SetTimer, Tick, Off\n",
        "return\n",
    );
    let (rv1, _) = run(v1_script, dialect::v1());
    assert!(rv1.ok, "v1 settimer: {:?}", rv1.error);
    assert_eq!(output(&rv1), "3");
}

#[test]
fn gui_control_casing_and_validation_parity_isolated_across_v2_v21_and_v1() {
    // Measured live via ahk-mcp on v2.0.34 and v2.1-alpha.40.
    let v2_script = concat!(
        "g := Gui()\n",
        "types := Type(g.AddCheckBox()) \"|\" Type(g.AddDDL()) \"|\" Type(g.AddDateTime()) \"|\" Type(g.AddGroupBox()) \"|\" Type(g.AddMonthCal()) \"|\" Type(g.AddStatusBar()) \"|\" Type(g.AddTreeView()) \"|\" Type(g.AddUpDown())\n",
        "errs := \"\"\n",
        "for label, fn in Map(\n",
        "    \"hwnd\", () => g.Hwnd(),\n",
        "    \"back\", () => g.BackColor(),\n",
        "    \"custom\", () => g.Add(\"Custom\"),\n",
        "    \"activex\", () => g.Add(\"ActiveX\"),\n",
        "    \"ddl\", () => g.Add(\"DDL\", \"\", \"a|b\"),\n",
        "    \"move\", () => g.Move(\"abc\"),\n",
        "    \"ev\", () => g.OnEvent(\"Close\", () => 1)\n",
        ") {\n",
        "    try {\n",
        "        fn()\n",
        "        errs .= label \"=OK;\"\n",
        "    } catch as e {\n",
        "        errs .= label \"=\" Type(e) \";\"\n",
        "    }\n",
        "}\n",
        "g.BackColor := \"Red\"\n",
        "try {\n",
        "    g.BackColor()\n",
        "} catch as e {\n",
        "    errs .= \"backset=\" Type(e)\n",
        "}\n",
        "FileAppend(types \"||\" errs, \"*\")\n",
    );
    for (label, d, expected_back) in [
        ("v2", dialect::v2(), "MethodError"),
        ("v2.1", dialect::v2_1(), "UnsetError"),
    ] {
        let statements = ahk::parse_with(v2_script, d).expect("v2 gui script parses");
        let mut desktop = TestDesktop {
            carries_gui: true,
            ..TestDesktop::default()
        };
        let r = Runtime::new(&mut desktop, Duration::from_secs(5))
            .with_dialect(d)
            .run(&statements);
        assert!(r.ok, "{label}: {:?}", r.error);
        let expected = format!(
            "Gui.CheckBox|Gui.DDL|Gui.DateTime|Gui.GroupBox|Gui.MonthCal|Gui.StatusBar|Gui.TreeView|Gui.UpDown||activex=Error;back={expected_back};custom=Error;ddl=TypeError;ev=ValueError;hwnd=MethodError;move=TypeError;backset=MethodError"
        );
        assert_eq!(output(&r), expected, "{label}");
    }

    // Paired v1.1.37.02 non-regression: Gui pipe-delimited DropDownList + Show work cleanly.
    let v1_script = concat!(
        "#NoEnv\n",
        "Gui, New, +Hwndgh\n",
        "Gui, Add, DropDownList, , A|B|C\n",
        "Gui, Show, Hide x10 y20\n",
        "Gui, Destroy\n",
        "FileAppend, % (gh > 0), *\n",
    );
    let statements = ahk::parse_with(v1_script, dialect::v1()).expect("v1 gui script parses");
    let mut desktop = TestDesktop {
        carries_gui: true,
        ..TestDesktop::default()
    };
    let rv1 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&statements);
    assert!(rv1.ok, "v1 gui: {:?}", rv1.error);
    assert_eq!(output(&rv1), "1");
}

#[test]
fn wave_b_gui_menu_listview_statusbar_inputhook_parity_isolated() {
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct WaveBDesktop {
        next_ctrl: u64,
        next_menu: u64,
        items: BTreeMap<u64, Vec<String>>,
        lv_cols: BTreeMap<u64, Vec<String>>,
        lv_rows: BTreeMap<u64, Vec<(Vec<String>, bool, bool)>>,
        tv_expanded: BTreeMap<i64, bool>,
        tv_next: i64,
    }
    impl Clipboard for WaveBDesktop {}
    impl Com for WaveBDesktop {}
    impl Desktop for WaveBDesktop {}
    impl Dialogs for WaveBDesktop {}
    impl Files for WaveBDesktop {}
    impl Hotkeys for WaveBDesktop {}
    impl Machine for WaveBDesktop {}
    impl Native for WaveBDesktop {}
    impl Network for WaveBDesktop {}
    impl Pictures for WaveBDesktop {}
    impl Sound for WaveBDesktop {}
    impl Timers for WaveBDesktop {}
    impl Windows for WaveBDesktop {}
    impl Keyboard for WaveBDesktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
        fn supports_input_hook(&mut self) -> bool {
            true
        }
        fn input_hook_poll(
            &mut self,
            _timeout_ms: u64,
        ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
            Ok(Vec::new())
        }
    }
    impl Pointer for WaveBDesktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Processes for WaveBDesktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Screen for WaveBDesktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".to_string())
        }
    }
    impl WindowsRead for WaveBDesktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
        fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
            Ok(menu as i64)
        }
        fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
            Ok(self.items.get(&number).cloned().unwrap_or_default())
        }
        fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
            Ok(self.lv_rows.get(&number).map_or(0, Vec::len) as i64)
        }
        fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
            Some(self.lv_cols.get(&number).map_or(0, Vec::len) as i64)
        }
        fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
            if col < 1 {
                return Ok(String::new());
            }
            if row <= 0 {
                return Ok(self
                    .lv_cols
                    .get(&number)
                    .and_then(|cols| cols.get((col - 1) as usize))
                    .cloned()
                    .unwrap_or_default());
            }
            Ok(self
                .lv_rows
                .get(&number)
                .and_then(|rows| rows.get((row - 1) as usize))
                .and_then(|(cells, _, _)| cells.get((col - 1) as usize))
                .cloned()
                .unwrap_or_default())
        }
        fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
            self.gui_list_next_with_mode(number, start, "")
        }
        fn gui_list_next_with_mode(
            &mut self,
            number: u64,
            start: i64,
            mode: &str,
        ) -> Result<i64, String> {
            let Some(rows) = self.lv_rows.get(&number) else {
                return Ok(0);
            };
            let found = rows
                .iter()
                .enumerate()
                .skip(start.max(0) as usize)
                .find(|(_, (_, checked, focused))| match mode {
                    "c" | "checked" => *checked,
                    "f" | "focused" => *focused,
                    _ => false,
                })
                .map_or(0, |(idx, _)| idx as i64 + 1);
            Ok(found)
        }
        fn gui_tree_get(&mut self, _number: u64, item: i64, attribute: &str) -> Result<bool, String> {
            if item <= 0 {
                return Ok(false);
            }
            Ok(match attribute.trim().as_bytes().first().map(u8::to_ascii_lowercase) {
                Some(b'e') => self.tv_expanded.get(&item).copied().unwrap_or(false),
                _ => false,
            })
        }
        fn gui_list_insert_col(
            &mut self,
            number: u64,
            col: i64,
            _options: &str,
            title: Option<&str>,
        ) -> Option<i64> {
            let cols = self.lv_cols.entry(number).or_default();
            let idx = (col - 1).clamp(0, cols.len() as i64) as usize;
            cols.insert(idx, title.unwrap_or("").to_string());
            Some((idx + 1) as i64)
        }
        fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
            let cols = self.lv_cols.entry(number).or_default();
            if col >= 1 && (col as usize) <= cols.len() {
                cols.remove((col - 1) as usize);
                Some(true)
            } else {
                Some(false)
            }
        }
        fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
            let rows = self.lv_rows.entry(number).or_default();
            if row <= 0 {
                rows.clear();
                Some(true)
            } else if (row as usize) <= rows.len() {
                rows.remove((row - 1) as usize);
                Some(true)
            } else {
                Some(false)
            }
        }
        fn v1_tv_get(&mut self, _n: u64, item: i64, attr: &str) -> Result<bool, String> {
            Ok(attr.to_ascii_lowercase().starts_with('e')
                && self.tv_expanded.get(&item).copied().unwrap_or(false))
        }
    }
    impl WindowsChange for WaveBDesktop {
        fn menu_create(&mut self) -> Result<u64, String> {
            self.next_menu += 1;
            Ok(self.next_menu)
        }
        fn menu_add(&mut self, _menu: u64, _name: &str, _cb: &str) -> Result<(), String> {
            Ok(())
        }
        fn gui_open(&mut self, _t: &str) -> Result<u64, String> {
            Ok(1)
        }
        fn gui_use(&mut self, _h: u64) -> Result<(), String> {
            Ok(())
        }
        fn gui_destroy(&mut self, _h: u64) -> Result<(), String> {
            Ok(())
        }
        fn gui_add_with_options(
            &mut self,
            _h: u64,
            kind: &str,
            _name: &str,
            text: &str,
            _s: ahk::desktop::TheStyleOfTheV1,
            _p: ahk::desktop::ThePlaceOfTheV1,
        ) -> Result<(u64, String), String> {
            self.next_ctrl += 1;
            let id = self.next_ctrl;
            if matches!(
                kind.to_ascii_lowercase().as_str(),
                "listbox" | "combobox" | "ddl" | "dropdownlist" | "tab" | "tab2" | "tab3"
            ) {
                let list = if text.is_empty() {
                    Vec::new()
                } else {
                    text.split('|').map(str::to_string).collect()
                };
                self.items.insert(id, list);
            }
            Ok((id, format!("{kind}{id}")))
        }
        fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
            self.items.entry(number).or_default().push(text.to_string());
            Ok(())
        }
        fn gui_list_add_with_options(
            &mut self,
            number: u64,
            options: &str,
            cells: &[String],
        ) -> Result<i64, String> {
            let rows = self.lv_rows.entry(number).or_default();
            let checked = options.to_ascii_lowercase().contains("check");
            let focused = options.to_ascii_lowercase().contains("focus");
            rows.push((cells.to_vec(), checked, focused));
            Ok(rows.len() as i64)
        }
        fn gui_list_insert(
            &mut self,
            number: u64,
            row: i64,
            options: &str,
            cells: &[String],
        ) -> Result<i64, String> {
            let rows = self.lv_rows.entry(number).or_default();
            let checked = options.to_ascii_lowercase().contains("check");
            let focused = options.to_ascii_lowercase().contains("focus");
            let idx = (row - 1).clamp(0, rows.len() as i64) as usize;
            rows.insert(idx, (cells.to_vec(), checked, focused));
            Ok((idx + 1) as i64)
        }
        fn gui_list_modify_with_options(
            &mut self,
            number: u64,
            row: i64,
            _options: &str,
            cells: &[String],
        ) -> Result<i64, String> {
            let rows = self.lv_rows.entry(number).or_default();
            if row >= 1 && (row as usize) <= rows.len() {
                rows[(row - 1) as usize].0 = cells.to_vec();
                Ok(row)
            } else {
                Ok(0)
            }
        }
        fn gui_tree_add(
            &mut self,
            _number: u64,
            _text: &str,
            _parent: i64,
            options: &str,
        ) -> Result<i64, String> {
            self.tv_next += 1;
            let id = self.tv_next;
            self.tv_expanded
                .insert(id, options.to_ascii_lowercase().contains("expand"));
            Ok(id)
        }
        fn gui_status_parts(&mut self, number: u64, _widths: &[i32]) -> Result<i64, String> {
            Ok(number as i64)
        }
        fn gui_status_icon(
            &mut self,
            _number: u64,
            filename: &str,
            _icon_number: i64,
            part: i64,
        ) -> Result<i64, String> {
            if !(1..=256).contains(&part) {
                return Err("Parameter #3 of Gui.StatusBar.Prototype.SetIcon is invalid.".to_string());
            }
            if filename.is_empty() || filename.contains("missing") {
                return Err("Can't load icon.".to_string());
            }
            Ok(42)
        }
        fn gui_value(&mut self, _n: u64, _s: Option<&str>) -> Result<String, String> {
            Ok(String::new())
        }
        fn gui_control_select(&mut self, _n: u64, _i: i64) -> Result<(), String> {
            Ok(())
        }
        fn v1_gui_open(&mut self, name: &str, _t: &str) -> Result<String, String> {
            Ok(name.to_string())
        }
        fn v1_gui_add(
            &mut self,
            _w: &str,
            k: &str,
            _v: &str,
            _t: &str,
            _s: ahk::desktop::TheStyleOfTheV1,
        ) -> Result<(u64, String), String> {
            self.next_ctrl += 1;
            Ok((self.next_ctrl, format!("{k}{}", self.next_ctrl)))
        }
        fn v1_gui_destroy(&mut self, _w: &str) -> Result<(), String> {
            Ok(())
        }
        fn v1_lv_deletecol(&mut self, _n: u64, col: i64) -> Result<bool, String> {
            Ok(col == 1)
        }
        fn v1_tv_add(
            &mut self,
            _n: u64,
            _t: &str,
            _p: i64,
            options: &str,
        ) -> Result<i64, String> {
            self.tv_next += 1;
            let id = self.tv_next;
            self.tv_expanded
                .insert(id, options.to_ascii_lowercase().contains("expand"));
            Ok(id)
        }
    }

    // Measured live via ahk-mcp on v2.0.34 and v2.1-alpha.40.
    let v2_script = concat!(
        "g := Gui()\n",
        "out := g.MarginX \"|\" g.MarginY\n",
        "g.MarginX := 12.7\n",
        "out .= \"|\" g.MarginX \"|\" Type(g.MarginX)\n",
        "ddl := g.AddDropDownList(\"\", [\"a\", \"b\"])\n",
        "ddl.Add([\"c\"])\n",
        "ddl.Choose(0)\n",
        "lv := g.AddListView(\"\", [\"A\", \"B\"])\n",
        "lv.Add(\"Check\", \"x\", \"y\")\n",
        "ins := lv.Insert(1, \"\", \"i1\", \"i2\")\n",
        "out .= \"|\" ins \"|\" lv.GetText(0, 1) \"|\" lv.GetText(1, 2) \"|\" lv.GetNext(0, \"C\") \"|\" Type(lv.Delete(99)) \":\" lv.Delete(99)\n",
        "tv := g.AddTreeView()\n",
        "r1 := tv.Add(\"Root\", 0, \"Expand\")\n",
        "out .= \"|\" (tv.Get(r1, \"E\") == r1) \"|\" tv.Get(0, \"Expand\")\n",
        "sb := g.AddStatusBar()\n",
        "out .= \"|\" (sb.SetParts(100, 100) == sb.Hwnd) \"|\" sb.SetIcon(\"ok.ico\", 1, 1)\n",
        "sb.SetText(\"ok\", 256)\n",
        "m := Menu()\n",
        "m.Add()\n",
        "m.Add(\"A\", (*) => 0)\n",
        "m.Insert(\"1&\")\n",
        "m.SetColor(\"0xFF0000\")\n",
        "ih := InputHook()\n",
        "out .= \"|\" ih.Wait(\"0.01\")\n",
        "errs := \"\"\n",
        "for label, fn in Map(\n",
        "    \"mx\", () => g.MarginX := \"\",\n",
        "    \"my\", () => g.MarginY := \"abc\",\n",
        "    \"ladd\", () => ddl.Add(\"bad\"),\n",
        "    \"lch99\", () => ddl.Choose(99),\n",
        "    \"lchflt\", () => ddl.Choose(2.0),\n",
        "    \"lchunset\", () => ddl.Choose(unset),\n",
        "    \"lvdc\", () => lv.DeleteCol(99),\n",
        "    \"lvdcstr\", () => lv.DeleteCol(\"abc\"),\n",
        "    \"lvd0\", () => lv.Delete(0),\n",
        "    \"lvdstr\", () => lv.Delete(\"abc\"),\n",
        "    \"lvmomit\", () => lv.Modify(, \"Select\"),\n",
        "    \"lvgtrow\", () => lv.GetText(99, 1),\n",
        "    \"lvgthdr\", () => lv.GetText(0, 99),\n",
        "    \"lvgt0col\", () => lv.GetText(1, 0),\n",
        "    \"lvgn\", () => lv.GetNext(0, \"Bad\"),\n",
        "    \"lvins0\", () => lv.Insert(0, \"\", \"x\"),\n",
        "    \"sb2\", () => g.AddStatusBar(),\n",
        "    \"sbp\", () => sb.SetParts(\"bad\"),\n",
        "    \"sbtxt0\", () => sb.SetText(\"x\", 0),\n",
        "    \"sbtxt99\", () => sb.SetText(\"x\", 99),\n",
        "    \"sbsty\", () => sb.SetText(\"x\", 1, \"bad\"),\n",
        "    \"sbico\", () => sb.SetIcon(\"missing.ico\"),\n",
        "    \"sbicop\", () => sb.SetIcon(\"ok.ico\", 1, 0),\n",
        "    \"mc\", () => m.ClickCount(),\n",
        "    \"md\", () => m.Default(),\n",
        "    \"mh\", () => m.Handle(),\n",
        "    \"ma1\", () => m.Add(\"Only\"),\n",
        "    \"maomit\", () => m.Add(\"Only\", , \"0\"),\n",
        "    \"mastr\", () => m.Add(\"A\", \"Nope\"),\n",
        "    \"masep\", () => m.Add(\"\", (*) => 0),\n",
        "    \"mamap\", () => m.Add(\"M\", Map(\"a\", 1)),\n",
        "    \"mcol1\", () => m.SetColor(\"ZZZZZZ\"),\n",
        "    \"mcol2\", () => m.SetColor(\"Orange\"),\n",
        "    \"ihk0\", () => ih.KeyOpt(),\n",
        "    \"ihk1\", () => ih.KeyOpt(\"a\"),\n",
        "    \"ihke\", () => ih.KeyOpt(\"\", \"+S\"),\n",
        "    \"ihkq\", () => ih.KeyOpt(\"{Enter}\", \"Q\"),\n",
        "    \"ihtm\", () => ih.Timeout(),\n",
        "    \"ihwait\", () => ih.Wait(\"abc\")\n",
        ") {\n",
        "    try {\n",
        "        fn()\n",
        "        errs .= label \"=OK;\"\n",
        "    } catch as e {\n",
        "        errs .= label \"=\" Type(e) \";\"\n",
        "    }\n",
        "}\n",
        "FileAppend(out \"||\" errs, \"*\")\n",
    );
    let expected = concat!(
        "10|6|12|Integer|1|A|i2|2|String:|1|0|1|42|Stopped||",
        "ihk0=Error;ihk1=Error;ihke=OK;ihkq=ValueError;ihtm=MethodError;ihwait=TypeError;",
        "ladd=TypeError;lch99=ValueError;lchflt=ValueError;lchunset=ValueError;",
        "lvd0=ValueError;lvdc=Error;lvdcstr=TypeError;lvdstr=TypeError;lvgn=ValueError;",
        "lvgt0col=ValueError;lvgthdr=Error;lvgtrow=Error;lvins0=ValueError;lvmomit=ValueError;",
        "ma1=ValueError;mamap=MethodError;maomit=ValueError;masep=Error;mastr=TypeError;",
        "mc=MethodError;mcol1=ValueError;mcol2=ValueError;md=MethodError;mh=MethodError;",
        "mx=TypeError;my=TypeError;sb2=Error;sbico=Error;sbicop=ValueError;sbp=TypeError;",
        "sbsty=TypeError;sbtxt0=ValueError;sbtxt99=Error;"
    );
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1())] {
        let statements = ahk::parse_with(v2_script, d).expect("v2 wave B script parses");
        let mut desktop = WaveBDesktop::default();
        let r = Runtime::new(&mut desktop, Duration::from_secs(5))
            .with_dialect(d)
            .run(&statements);
        assert!(r.ok, "{label}: {:?}", r.error);
        assert_eq!(output(&r), expected, "{label}");
    }

    // Paired v1.1.37.02 non-regression: v1 Menu, ListView, TreeView stay independent.
    let v1_script = concat!(
        "#NoEnv\n",
        "Menu, MyMenu, Add, OnlyItem\n",
        "Menu, MyMenu, Add\n",
        "Gui, Add, ListView, , A|B\n",
        "d1 := LV_DeleteCol(1)\n",
        "d9 := LV_DeleteCol(99)\n",
        "Gui, Add, TreeView\n",
        "tr := TV_Add(\"Root\", 0, \"Expand\")\n",
        "FileAppend, % d1 \"|\" d9 \"|\" (TV_Get(tr, \"Expand\") != 0), *\n",
        "ExitApp\n",
        "OnlyItem:\n",
        "return\n",
    );
    let statements = ahk::parse_with(v1_script, dialect::v1()).expect("v1 wave B script parses");
    let mut desktop = WaveBDesktop::default();
    let rv1 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&statements);
    assert!(rv1.ok, "v1 wave B: {:?}", rv1.error);
    assert_eq!(output(&rv1), "1|0|1");
}

#[test]
fn au3_dialect_stays_isolated_from_v1_and_v2_families() {
    // AutoIt 3.3.18.0: `$var`, `@LF`, `&` concat, left-associative `^`, `ConsoleWrite`.
    let au3_stmts = ahk::parse_with(
        "Local $x = 2 ^ 3 ^ 2\nConsoleWrite($x & \"|\" & VarGetType($x))\n",
        dialect::au3(),
    )
    .expect("au3 parses");
    let mut desktop = TestDesktop::default();
    let r_au3 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::au3())
        .run(&au3_stmts);
    assert!(r_au3.ok, "au3: {:?}", r_au3.error);
    assert_eq!(output(&r_au3), "64|Int64");

    // Paired non-regression: v2 (`2 ** 3 ** 2 == 512`, right-associative, v2.0.34)
    // and v1 (`2 ** 3 ** 2 == 64`, left-associative, v1.1.37.02) remain untouched by au3.
    let v2_stmts = ahk::parse_with("FileAppend(2 ** 3 ** 2, \"*\")", dialect::v2()).unwrap();
    let r_v2 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v2())
        .run(&v2_stmts);
    assert!(r_v2.ok, "v2: {:?}", r_v2.error);
    assert_eq!(output(&r_v2), "512");

    let v1_stmts = ahk::parse_with("FileAppend, % 2 ** 3 ** 2, *", dialect::v1()).unwrap();
    let r_v1 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&v1_stmts);
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "64");

    // AutoIt-only builtins/macros must NOT leak into v1/v2 surface, and AHK-only must NOT leak into au3.
    assert!(!dialect::v2().carries_macro("OSVersion"));
    assert!(!dialect::v1().carries_macro("OSVersion"));
    assert!(dialect::au3().carries_macro("OSVersion"));
    assert!(dialect::au3().carries_option("WinTitleMatchMode"));
    assert!(!dialect::v2().carries_option("WinTitleMatchMode"));
    let au3_entries = ahk::surface::entries_of(dialect::au3());
    assert!(au3_entries.iter().any(|e| e.name.eq_ignore_ascii_case("ConsoleWrite")));
    assert!(!au3_entries.iter().any(|e| e.name.eq_ignore_ascii_case("FileAppend")));
}

#[test]
fn v1_quoted_add_stays_string_and_au3_numeric_and_opt_parity_isolated() {
    // Measured on AutoHotkey v1.1.37.02 and h-v1 (1.1.37.02-H):
    // `("0" + 7)` yields string `"07"` preserving SYM_STRING so `("0" + 7) / 1.5 == ""`,
    // whereas assigning to a variable drops SYM_STRING so `a / 1.5 == 4.666667`.
    let v1_stmts = ahk::parse_with(
        "a := (\"0\" + 7)\nb := a / 1.5\nc := (\"0\" + 7) / 1.5\nFileAppend, % \"[\" a \"]|[\" b \"]|[\" c \"]\", *",
        dialect::v1(),
    )
    .expect("v1 quoted add parses");
    let mut desktop = TestDesktop::default();
    let r_v1 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&v1_stmts);
    assert!(r_v1.ok, "v1: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "[07]|[4.666667]|[]");

    // Paired non-regression on v2 (v2.0.34): variable `"0"` coerces to numeric 0 and adds to 7.
    let v2_stmts = ahk::parse_with(
        "x := \"0\"\na := (x + 7)\nFileAppend(a \"|\" Round((x + 7) / 1.5, 6), \"*\")",
        dialect::v2(),
    )
    .expect("v2 add parses");
    let r_v2 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v2())
        .run(&v2_stmts);
    assert!(r_v2.ok, "v2: {:?}", r_v2.error);
    assert_eq!(output(&r_v2), "7|4.666667");

    // Measured on AutoIt 3.3.18.0: Bool promotes to Double in +/-/*, `^` on ints yields Int64,
    // `-0.0` formats as `"-0"`, and boolean Opt flags clamp non-zero to `1`.
    let au3_stmts = ahk::parse_with(
        concat!(
            "Opt(\"WinSearchChildren\", 2)\n",
            "Local $w = Opt(\"WinSearchChildren\", 0)\n",
            "ConsoleWrite(VarGetType(True + 1) & \"|\" & VarGetType(2 ^ 3) & \"|\" & VarGetType(2.0 ^ 3)",
            " & \"|\" & VarGetType(True ^ 2) & \"|\" & String(0.0 * -1) & \"|\" & $w)",
        ),
        dialect::au3(),
    )
    .expect("au3 numeric/opt parses");
    let r_au3 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::au3())
        .run(&au3_stmts);
    assert!(r_au3.ok, "au3: {:?}", r_au3.error);
    assert_eq!(output(&r_au3), "Double|Int64|Double|Int64|-0|1");
}

#[test]
fn fast_int_vm_matches_v2_recursion_while_and_v1_counted_loop() {
    let mut desktop = TestDesktop::default();

    // v2.0.34: Fib(18) hits IntFnProgram, Loop/While hit IntLoopProgram.
    let v2_stmts = ahk::parse_with(
        concat!(
            "Fib(n) {\n",
            "    if n <= 1\n",
            "        return n\n",
            "    return Fib(n - 1) + Fib(n - 2)\n",
            "}\n",
            "s := 0\n",
            "Loop 10000 {\n",
            "    s += (A_Index * 3) & 255\n",
            "}\n",
            "i := 0\n",
            "w := 0\n",
            "while i < 1000 {\n",
            "    i += 1\n",
            "    if (i & 1)\n",
            "        w += i & 15\n",
            "    else\n",
            "        w -= i & 7\n",
            "}\n",
            "FileAppend(Fib(18) \"|\" s \"|\" w, \"*\")\n",
        ),
        dialect::v2(),
    )
    .expect("v2 fast_int parses");
    let r_v2 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v2())
        .run(&v2_stmts);
    assert!(r_v2.ok, "v2 fast_int: {:?}", r_v2.error);
    assert_eq!(output(&r_v2), "2584|1273368|2484");

    // Paired v1.1.37.02: counted loop with canonical int variable hits IntLoopProgram;
    // non-canonical "00" safely bypasses and yields v1 numeric semantics.
    let v1_stmts = ahk::parse_with(
        concat!(
            "#NoEnv\n",
            "s := 0\n",
            "Loop, 10000 {\n",
            "    s += (A_Index * 3) & 255\n",
            "}\n",
            "z := \"00\"\n",
            "Loop, 3 {\n",
            "    z += A_Index\n",
            "}\n",
            "FileAppend, % s \"|\" z, *\n",
        ),
        dialect::v1(),
    )
    .expect("v1 fast_int parses");
    let r_v1 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&v1_stmts);
    assert!(r_v1.ok, "v1 fast_int: {:?}", r_v1.error);
    assert_eq!(output(&r_v1), "1273368|6");
}

#[test]
fn au3_sprintf_float15g_udpbind_and_negative_opt_parity_isolated() {
    // Measured on AutoIt 3.3.18.0: sign before zero-padding, `%.15g` float formatting,
    // `UDPBind` without `UDPStartup` returns `-1` with `@error = 0`, `UDPOpen` without
    // `UDPStartup` returns `[-1, "", "", ""]` with `@error = 10093`, `GUICtrlSendToDummy`
    // updates control data while returning `0`, `GUISetIcon("")` returns `0`, and
    // `Opt(..., -1)` restores defaults except `WinTitleMatchMode` (which accepts `-1`).
    let mut desktop = TestDesktop::default();
    let au3_stmts = ahk::parse_with(
        concat!(
            "Local $u = UDPBind(\"127.0.0.1\", 0)\n",
            "Local $ue = @error\n",
            "Local $uo = UDPOpen(\"127.0.0.1\", 0)\n",
            "Local $uoe = @error\n",
            "Local $g = GUICreate(\"t\", 80, 60)\n",
            "Local $d = GUICtrlCreateDummy()\n",
            "Local $dr = GUICtrlSendToDummy($d, 7)\n",
            "Local $dv = GUICtrlRead($d)\n",
            "Local $ic = GUISetIcon(\"\", 0, $g)\n",
            "GUIDelete($g)\n",
            "Opt(\"MouseClickDelay\", 3)\n",
            "Opt(\"MouseClickDelay\", -1)\n",
            "Local $md = Opt(\"MouseClickDelay\", 10)\n",
            "Opt(\"WinTitleMatchMode\", -1)\n",
            "Local $wm = Opt(\"WinTitleMatchMode\", 1)\n",
            "ConsoleWrite(StringFormat(\"%+05d\", 7) & \"|\" & String(22 / 7) & \"|\" & $u & \":\" & $ue & \"|\" & UBound($uo) & \":\" & $uo[0] & \":\" & $uoe & \"|\" & $dr & \":\" & $dv & \":\" & $ic & \"|\" & $md & \"|\" & $wm)",
        ),
        dialect::au3(),
    )
    .expect("au3 edge cases parse");
    let r_au3 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::au3())
        .run(&au3_stmts);
    assert!(r_au3.ok, "au3: {:?}", r_au3.error);
    assert_eq!(output(&r_au3), "+0007|3.14285714285714|-1:0|4:-1:10093|0:7:0|10|-1");

    // Paired v2.0.34 non-regression: `Format("{:+05d}", 7)` stays `"+0007"`.
    let v2_stmts = ahk::parse_with("FileAppend(Format(\"{:+05d}\", 7), \"*\")", dialect::v2())
        .expect("v2 format parses");
    let r_v2 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v2())
        .run(&v2_stmts);
    assert!(r_v2.ok, "v2: {:?}", r_v2.error);
    assert_eq!(output(&r_v2), "+0007");
}

#[test]
fn headless_oracle_wave_load_checks_and_runtime_parity_isolated() {
    // Measured on official AutoHotkey v1.1.37.02, 1.1.37.02-H, v2.0.33, 2.0-H, and v2.1-alpha.40
    // via headless ahk-mcp (`render_gui: false`).

    // 1. Load-time checks: `unset` assignment, `&unset`, `&BuiltInVar`, dup param,
    // variadic not last, conflicting global/local/static, Goto("Missing"), dup prop get/set.
    for (label, d) in [("v2", dialect::v2()), ("v2.1", dialect::v2_1()), ("h2", dialect::h2())] {
        assert!(ahk::parse_with("unset := 1\n", d).is_err(), "{label}: unset :=");
        assert!(ahk::parse_with("(unset := 1)\n", d).is_err(), "{label}: (unset := 1)");
        assert!(ahk::parse_with("for unset in [1]\n    x := 1\n", d).is_err(), "{label}: for unset");
        assert!(ahk::parse_with("x := &unset\n", d).is_err(), "{label}: &unset");
        assert!(ahk::parse_with("x := &A_LineNumber\n", d).is_err(), "{label}: &A_LineNumber");
        assert!(ahk::parse_with("f(a, a) => a\n", d).is_err(), "{label}: dup param");
        assert!(ahk::parse_with("f(a, A) => a\n", d).is_err(), "{label}: dup param case");
        assert!(ahk::parse_with("f(a*, b) => 1\n", d).is_err(), "{label}: variadic not last");
        assert!(
            ahk::parse_with("f() {\n    global x\n    local x\n}\n", d).is_err(),
            "{label}: global/local conflict"
        );
        assert!(
            ahk::parse_with("f() {\n    local x\n    static x := 1\n}\n", d).is_err(),
            "{label}: local/static conflict"
        );
        assert!(
            ahk::parse_with("f() {\n    global x\n    static x := 1\n}\n", d).is_err(),
            "{label}: global/static conflict"
        );
        assert!(ahk::parse_with("Goto(\"NoSuchLabel\")\n", d).is_err(), "{label}: Goto missing");
        assert!(
            ahk::parse_with("class C {\n    p {\n        get => 1\n        get => 2\n    }\n}\n", d)
                .is_err(),
            "{label}: dup prop get"
        );
        assert!(
            ahk::parse_with("class C {\n    p {\n        set {\n        }\n        set {\n        }\n    }\n}\n", d)
                .is_err(),
            "{label}: dup prop set"
        );
    }

    // `&A_SendLevel`: refused in v2.0.33 / h2, allowed & writable in v2.1-alpha.40.
    assert!(ahk::parse_with("x := &A_SendLevel\n", dialect::v2()).is_err());
    assert!(ahk::parse_with("x := &A_SendLevel\n", dialect::h2()).is_err());
    let (r_v21_ref, _) = run(
        "SetRef(&r, v) => (r := v)\nold := A_SendLevel\nSetRef(&A_SendLevel, 4)\ngot := A_SendLevel\nA_SendLevel := old\nFileAppend(got, \"*\")\n",
        dialect::v2_1(),
    );
    assert!(r_v21_ref.ok, "v2.1 &A_SendLevel: {:?}", r_v21_ref.error);
    assert_eq!(output(&r_v21_ref), "4");

    // `&A_Args`: still allowed in v2.0.33 and v2.1-alpha.40.
    assert!(ahk::parse_with("x := &A_Args\n", dialect::v2()).is_ok());
    assert!(ahk::parse_with("x := &A_Args\n", dialect::v2_1()).is_ok());

    // Paired v1.1.37.02 load checks: `unset` is a normal variable name in v1/h1,
    // while dup param, variadic not last, and conflicting decls fail.
    assert!(ahk::parse_with("#NoEnv\nunset := 1\n", dialect::v1()).is_ok());
    let (r_v1_unset, _) = run("#NoEnv\nunset := 42\ny := unset\nFileAppend, % unset \"|\" y \"|\" (unset = 42), *\n", dialect::v1());
    assert!(r_v1_unset.ok && output(&r_v1_unset) == "42|42|1", "v1 unset var: {:?} {:?}", r_v1_unset.error, output(&r_v1_unset));
    let (r_h1_unset, _) = run("#NoEnv\nunset := 42\ny := unset\nFileAppend, % unset \"|\" y \"|\" (unset = 42), *\n", dialect::h1());
    assert!(r_h1_unset.ok && output(&r_h1_unset) == "42|42|1", "h1 unset var: {:?} {:?}", r_h1_unset.error, output(&r_h1_unset));
    assert!(ahk::parse_with("#NoEnv\nf(a, a) {\n    return a\n}\n", dialect::v1()).is_err());
    assert!(ahk::parse_with("#NoEnv\nf(a*, b) {\n    return 1\n}\n", dialect::v1()).is_err());
    assert!(
        ahk::parse_with("#NoEnv\nf() {\n    global x\n    local x\n}\n", dialect::v1()).is_err()
    );
    assert!(
        ahk::parse_with("#NoEnv\nf() {\n    local x\n    static x := 1\n}\n", dialect::v1())
            .is_err()
    );
    assert!(
        ahk::parse_with("#NoEnv\nf() {\n    global x\n    static x := 1\n}\n", dialect::v1())
            .is_err()
    );
    assert!(ahk::parse_with("#NoEnv\nd := 1\nd += 1, NotAUnit\n", dialect::v1()).is_err());
    assert!(ahk::parse_with("#NoEnv\nd := 1\nd += 1, % \"Hours\"\n", dialect::v1()).is_err());

    // 2. Runtime: v2/v2.1 fast_int safety + lazy static retry/recursion/partial throw.
    let v2_rt = r#"
F_Cond(n) {
    if n > 0
        x := 42
    return x
}
F_RecLeak(n) {
    if n > 0 {
        x := n * 10
        return F_RecLeak(n - 1)
    }
    return x
}
F_RecBlank(n) {
    if n > 0
        return 1 + F_RecBlank(n - 1)
}
F_BuiltinWrite(n) {
    A_SendLevel := n
    return A_SendLevel
}
_StaticThrow(fail) {
    static s := (fail ? _Fail() : 77)
    return s ?? "unset"
}
_Fail() {
    throw ValueError("init")
}
_StaticRec(d) {
    static s := (d < 2 ? _StaticRec(d + 1) + 10 : 5)
    return IsSet(s) ? s : "unset"
}
_StaticMulti(fail) {
    static a := 10, b := (fail ? _Fail() : 20)
    return (IsSet(a) ? a : "U") ":" (IsSet(b) ? b : "U")
}
_Chk(fn) {
    try return String(fn())
    catch as e
        return Type(e)
}
r_bw := F_BuiltinWrite(3) ":" A_SendLevel
A_SendLevel := 0
FileAppend(
    _Chk(() => F_Cond(0)) "|" _Chk(() => F_Cond(1))
    "|" _Chk(() => F_RecLeak(2)) "|" _Chk(() => F_RecBlank(1))
    "|" r_bw
    "|" _Chk(() => _StaticThrow(true)) ":" _Chk(() => _StaticThrow(false))
    "|" _StaticRec(0) ":" _StaticRec(0)
    "|" _Chk(() => _StaticMulti(true)) ":" _StaticMulti(false),
    "*"
)
"#;
    let (rv2, _) = run(v2_rt, dialect::v2());
    assert!(rv2.ok, "v2 rt: {:?}", rv2.error);
    assert_eq!(output(&rv2), "UnsetError|42|UnsetError|TypeError|3:3|ValueError:77|25:25|ValueError:10:20");

    // Official v2.1-alpha.40 returns TypeError in v2.0 compat mode (no #Requires)
    // and UnsetError with `#Requires AutoHotkey >=2.1-alpha`.
    let (rv21, _) = run(v2_rt, dialect::v2_1());
    assert!(rv21.ok, "v2.1 compat rt: {:?}", rv21.error);
    assert_eq!(output(&rv21), "UnsetError|42|UnsetError|TypeError|3:3|ValueError:77|25:25|ValueError:10:20");

    let v21_strict = format!("#Requires AutoHotkey >=2.1-alpha\n{v2_rt}");
    let (rv21s, _) = run(&v21_strict, dialect::v2_1());
    assert!(rv21s.ok, "v2.1 strict rt: {:?}", rv21s.error);
    assert_eq!(output(&rv21s), "UnsetError|42|UnsetError|UnsetError|3:3|ValueError:77|25:25|ValueError:10:20");

    // 3. Paired v1.1.37.02 & h1 runtime: 32-bit `~`, non-canonical literals, SetFormat H,
    // SYM_STRING propagation across Concat/Ternary, and `+=`/`-=` TimeUnits.
    let v1_rt = r#"
#NoEnv
x := 0, y := 0, z := 0
hx := 0, lz := 0, acc := 0
Loop, 2 {
    x := ~5
    y := ~(-1)
    z := ~0
    hx := 0x10
    lz := 007
    acc += 0x10
}
sf := 0
SetFormat, Integer, H
Loop, 3 {
    sf += 5
}
SetFormat, Integer, D
zv := "0", one := "1", seven := "7", t := 1
dt := "20240228120000"
dt += 2, Days
dt2 := "20240301153000"
dt2 -= "20240301120000", Minutes
FileAppend, % x "|" y "|" z "|" hx "|" lz "|" acc "|" sf
    . "|" (!(0 . 0)) (!(zv . zv)) (!(zv . "0")) (!("0" . zv))
    . "|" ((0 . 1) = 1) ((zv . one) = 1) ((zv . "1") = 1) (("0" . "1") = 1)
    . "|" ((7 . 1) + 1) ":" ((7 . 1) << 2) ":" ((seven . one) * 2) ":" ((seven . "1") + 1)
    . "|" ((t ? (7 . 1) : 2) + 1) ":" ((t ? "71" : 2) + 1) ":" ((t ? "01" : 2) = 1)
    . "|" dt "|" dt2, *
"#;
    for build in THE_V1_FAMILY {
        let inst = build();
        let (rep, _) = run(v1_rt, inst);
        assert!(rep.ok, "{}: {:?}", inst.the_name_to_parse_again(), rep.error);
        assert_eq!(
            output(&rep),
            "4294967290|0|4294967295|0x10|007|32|0xF|1100|1100|72:284:142:|72::0|20240301120000|210",
            "{} v1 fast/sym/date parity",
            inst.the_name_to_parse_again()
        );
    }
}
