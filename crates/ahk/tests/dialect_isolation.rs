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

impl Machine for TestDesktop {}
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
}

impl Sound for TestDesktop {}
impl Timers for TestDesktop {}
impl Windows for TestDesktop {}
impl WindowsChange for TestDesktop {}
impl WindowsRead for TestDesktop {}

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
    assert_eq!(seen_ids.len(), 7);
    assert_eq!(seen_names.len(), 7);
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
