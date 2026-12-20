//! The names of the AHK_H that the phase H1 carries, against a fake
//! desktop: the function form of the pure names, and the two gates that do
//! not leak into each other.
//!
//! The semantics are the ones of the CHM pages of the fork (`ToChar.htm`,
//! `MAKELONG.htm`, `Between.htm`, `Cast.htm`), which spell the Windows
//! macros of the API. The binary probe the plan asks for **was** made since:
//! the two releases of the fork run behind
//! `scripts/h5-threads-probes/launcher.py`, and the measured answers are in
//! the tests of `crates/ahk/tests/h_struct.rs` and in the modules of
//! `crates/ahk/src/h/`; what the headless builds cannot answer is named there.
//! The answers the pages leave open are named in the comments
//! of `crates/ahk/src/h.rs`.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the pure names of the fork do not ask it.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    /// The file of the test is taken away, and the write of the text
    /// after it is accepted: the answer of `FileReplace` is what the test
    /// reads, and the bytes are the ones of `FileAppend`.
    fn delete_file(&mut self, _path: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for Fake {
    /// The identity of the thread of the test.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(4242)
    }
    /// The executable of the test: the module the script runs in, which
    /// `A_AhkPath`, `A_AhkDir`, `A_DllPath` and `A_DllDir` answer.
    fn executable(&mut self) -> Result<String, String> {
        Ok("/opt/ahk/AutoHotkey.exe".to_string())
    }
    /// The handle of the module of the test, the way `A_ModuleHandle`
    /// answers it.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        Ok(5_368_709_120)
    }
}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
    /// The environment of the test: one variable, which the answer of
    /// `GetEnv` carries.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Ok(vec![("HOME".to_string(), "/home/test".to_string())])
    }
    /// The table of the messages of the test: one line per number.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        Ok(format!("the message of {code}"))
    }
    /// The process of the pid 4321 is the one of the test; the others are
    /// not there.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        Ok(if pid == 4321 {
            Some("/bin/prog --flag".to_string())
        } else {
            None
        })
    }
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        Ok(if pid == 4321 {
            Some("/tmp".to_string())
        } else {
            None
        })
    }
}

impl WindowsRead for Fake {
    /// The listing of the test: two windows, of the pids 11 and 22, and the
    /// second one is hidden. The flag of the call decides whether the hidden
    /// window is in the listing, so that the answer of a call that asks for
    /// the hidden windows is not the answer of a call that does not.
    fn windows_including_hidden(
        &mut self,
        hidden: bool,
    ) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let first = ahk::desktop::WindowInfo {
            id: 1,
            title: "one".to_string(),
            pid: 11,
            ..ahk::desktop::WindowInfo::default()
        };
        let second = ahk::desktop::WindowInfo {
            id: 2,
            title: "two".to_string(),
            pid: 22,
            ..ahk::desktop::WindowInfo::default()
        };
        Ok(if hidden {
            vec![first, second]
        } else {
            vec![first]
        })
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

impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {
    /// The desktop of the test accepts the names of the classes: the
    /// windows it makes are the ones of the fake, and the case asks only
    /// that the directives are read.
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// Run a script of the dialect, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    let mut desktop = Fake;
    Some(
        Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The output line of the report.
fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

#[test]
fn the_pure_names_answer_under_both_gates() {
    // The v1 writes a command, and the expression is forced with the
    // percent signs; the v2 calls the function of the output.
    let expressions = [
        "ToChar(255)",
        "ToUChar(255)",
        "ToShort(65535)",
        "ToUShort(65535)",
        "ToInt(4294967295)",
        "ToUInt(-1)",
        "HIBYTE(0x1234)",
        "LOBYTE(0x1234)",
        "HIWORD(0x12345678)",
        "LOWORD(0x12345678)",
        "MAKEWORD(1, 2)",
        "MAKELONG(1, 2)",
        "MAKEWPARAM(1, 2)",
        "MAKELPARAM(1, 2)",
        "MAKELRESULT(1, 2)",
        "MAKELANGID(9, 1)",
        "MAKELCID(0x409, 1)",
    ];
    let expected = [
        "-1", "255", "-1", "65535", "-1", "4294967295", "18", "52", "4660", "22136", "513",
        "131073", "131073", "131073", "131073", "1033", "66569",
    ];
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let mut source = String::new();
        for expression in expressions {
            source.push_str(&format!("x := {expression}\n"));
            if gate == "h1" {
                source.push_str("FileAppend, %x%, *\n");
            } else {
                source.push_str("FileAppend(x, \"*\")\n");
            }
        }
        let report = run(&source, dialect).expect("the names of the fork load");
        assert!(report.ok, "{gate}: {:?}", report.error);
        for (index, answer) in expected.iter().enumerate() {
            assert_eq!(&line(&report, index), answer, "{gate}: the row {index}");
        }
    }
}

/// The identity of the thread the script runs on, and the map of its
/// arguments.
///
/// Measured on the binary of the v2-H: `A_ThreadID` answers the id of the
/// thread the script runs on, and `A_ArgsMap` is a `Map` -- the run of the
/// main thread takes no argument, so it has no pair in it. `A_MainThreadID`
/// and `A_ModuleHandle` stay pending: the first needs the id of the main
/// thread to reach a worker, and the second a handle of the module from the
/// machine.
#[test]
fn the_thread_id_and_the_map_of_the_arguments_answer_under_the_h2() {
    let source = concat!(
        "MsgBox A_ThreadID\n",
        "MsgBox Type(A_ArgsMap)\n",
        "MsgBox A_ArgsMap.Count\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the names of the v2-H load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "4242");
    assert_eq!(line(&report, 1), "Map");
    assert_eq!(line(&report, 2), "0");
}

#[test]
fn the_names_of_the_v2_answer_under_the_h2_only() {
    // The contract gives `Between` and `Cast` to the v2-H alone.
    let source = concat!(
        "MsgBox Between(\"blur\", \"blue\", \"red\")\n",
        "MsgBox Between(11, 1, 10)\n",
        "MsgBox Cast(\"float\", 1.4, \"int\")\n",
        "MsgBox Cast(\"int\", -1, \"uchar\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("the names of the v2-H load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "0");
    assert_eq!(line(&report, 2), "1");
    // Measured on the binary of the v2-H: the value that is read in `int` is
    // written in four bytes and read back as the whole of the eight, so the
    // `-1` is 4294967295, which is out of the range of the type it is written
    // in and answers the indefinite value of the machine -- zero in the low
    // byte of `uchar`.
    assert_eq!(line(&report, 3), "0");
    // The 64-bit types are the whole of the number, and a sign does not
    // shift the mask of the type.
    let wide = concat!(
        "MsgBox Cast(\"int64\", -1, \"int64\")\n",
        "MsgBox Cast(\"ptr\", -1, \"ptr\")\n",
        "MsgBox Cast(\"int64\", -2, \"int\")\n",
    );
    let report = run(wide, ahk::dialect::h2()).expect("the 64-bit types load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "-1");
    assert_eq!(line(&report, 1), "-1");
    assert_eq!(line(&report, 2), "-2");
    // The h1 does not see them, and the load says so.
    assert!(run("x := Between(5, 1, 9)\n", ahk::dialect::h1()).is_none());
    assert!(run("x := Cast(\"int\", 1, \"uint\")\n", ahk::dialect::h1()).is_none());
}

#[test]
fn cast_reads_the_value_in_one_type_and_writes_it_in_the_other() {
    // Measured on the binary of the v2-H (`scripts/h5-threads-probes/launcher.py`,
    // `cast-v2.ahk` to `cast4-v2.ahk`, 137 answers).
    //
    // The value is written in the width of the type it is read in and read
    // back as the whole of the eight bytes, so a type of fewer than eight
    // bytes is read without a sign; the value then goes through a double,
    // and the type it is written in cuts the fraction toward zero and
    // answers the indefinite value of the machine when the double is out of
    // its range -- -2147483648 for the types that are converted in four bytes
    // and -9223372036854775808 for the ones that are converted in eight. The
    // unsigned type of four bytes is converted in eight. The names are the
    // ones of the table of the `DllCall` of the fork: `int8` and `uint8` are
    // the types of four bytes, `int16` and `uint16` the ones of eight, `Str`
    // is the `Short` of two bytes, and a name that is not in the table is
    // the `Int64` -- nothing is refused, and neither is a value that is not a
    // number.
    let cases: &[(&str, &str)] = &[
        // the types of four bytes, read and written
        ("Cast(\"int\", -1, \"uint\")", "4294967295"),
        ("Cast(\"int\", -1, \"int\")", "-2147483648"),
        ("Cast(\"int\", -1, \"int64\")", "4294967295"),
        ("Cast(\"int\", 2147483647, \"int\")", "2147483647"),
        ("Cast(\"int\", 2147483648, \"int\")", "-2147483648"),
        ("Cast(\"uint\", 4294967295, \"int\")", "-2147483648"),
        ("Cast(\"uint\", 4294967295, \"uint\")", "4294967295"),
        ("Cast(\"uint\", 4294967295, \"int64\")", "4294967295"),
        // the types of eight bytes
        ("Cast(\"int64\", -1, \"int\")", "-1"),
        ("Cast(\"int64\", -1, \"int64\")", "-1"),
        ("Cast(\"int64\", -1, \"char\")", "-1"),
        ("Cast(\"int64\", 9223372036854775807, \"int64\")", "-9223372036854775808"),
        ("Cast(\"int64\", 9223372036854775806, \"int64\")", "-9223372036854775808"),
        ("Cast(\"int64\", 4611686018427387904, \"int64\")", "4611686018427387904"),
        ("Cast(\"int64\", -9223372036854775807, \"int64\")", "-9223372036854775808"),
        ("Cast(\"ptr\", -1, \"ptr\")", "-1"),
        ("Cast(\"uptr\", -1, \"uptr\")", "-1"),
        ("Cast(\"uptr\", -1, \"int\")", "-1"),
        ("Cast(\"int\", -1, \"uint64\")", "4294967295"),
        // the types of one and two bytes
        ("Cast(\"int\", 300, \"char\")", "44"),
        ("Cast(\"int\", 300, \"uchar\")", "44"),
        ("Cast(\"int\", -1, \"char\")", "0"),
        ("Cast(\"int\", -1, \"short\")", "0"),
        ("Cast(\"int\", -1, \"ushort\")", "0"),
        ("Cast(\"int64\", 200, \"char\")", "-56"),
        ("Cast(\"int64\", 200, \"uchar\")", "200"),
        ("Cast(\"int64\", -1, \"uchar\")", "255"),
        ("Cast(\"int64\", 40000, \"short\")", "-25536"),
        ("Cast(\"int64\", 40000, \"ushort\")", "40000"),
        ("Cast(\"int64\", -1, \"ushort\")", "65535"),
        ("Cast(\"char\", 300, \"int\")", "44"),
        ("Cast(\"char\", -1, \"int\")", "255"),
        ("Cast(\"short\", 70000, \"int\")", "4464"),
        // the names the table of the v2 does not have
        ("Cast(\"int\", -1, \"int8\")", "-2147483648"),
        ("Cast(\"int\", -1, \"uint8\")", "4294967295"),
        ("Cast(\"int\", -1, \"int16\")", "4294967295"),
        ("Cast(\"int64\", -1, \"uint16\")", "-1"),
        ("Cast(\"int64\", 300, \"int8\")", "300"),
        ("Cast(\"int64\", -1, \"str\")", "-1"),
        ("Cast(\"int64\", 40000, \"str\")", "-25536"),
        ("Cast(\"str\", -1, \"int\")", "65535"),
        // a name that is not one of the table
        ("Cast(\"nosuch\", -1, \"int\")", "-1"),
        ("Cast(\"nosuch\", 4294967295, \"int\")", "-2147483648"),
        ("Cast(\"int\", -1, \"nosuch\")", "4294967295"),
        ("Cast(\"int\", 300, \"nosuch\")", "300"),
        // the case of the names
        ("Cast(\"INT\", 1, \"int\")", "1"),
        ("Cast(\"PTR\", -1, \"int\")", "-1"),
        ("Cast(\"int\", -1, \"UPTR\")", "4294967295"),
        // a value that is not a number
        ("Cast(\"int\", \"12abc\", \"int\")", "12"),
        ("Cast(\"int\", \"3.5\", \"int\")", "3"),
        ("Cast(\"int\", \"0x10\", \"int\")", "16"),
        ("Cast(\"int\", \"\", \"int\")", "0"),
        ("Cast(\"int\", \" 7 \", \"int\")", "7"),
        ("Cast(\"int\", \"abc\", \"int\")", "0"),
        ("Cast(\"int\", [1], \"int\")", "0"),
        // a double that is out of the range of the type it is written in
        ("Cast(\"double\", 4294967295, \"int\")", "-2147483648"),
        ("Cast(\"double\", 2147483647, \"int\")", "2147483647"),
        ("Cast(\"double\", 2147483648, \"int\")", "-2147483648"),
        ("Cast(\"double\", -2147483649, \"int\")", "-2147483648"),
        ("Cast(\"double\", 1e20, \"int64\")", "-9223372036854775808"),
        ("Cast(\"double\", 1e20, \"uint\")", "0"),
        ("Cast(\"double\", -1, \"uint\")", "4294967295"),
        ("Cast(\"double\", 1e20, \"uint64\")", "-9223372036854775808"),
        ("Cast(\"int\", 1e20, \"int\")", "0"),
        ("Cast(\"int64\", 1e20, \"int64\")", "-9223372036854775808"),
        // the rounding of a float into an integer: the fraction is cut
        // toward zero
        ("Cast(\"double\", 2.5, \"int\")", "2"),
        ("Cast(\"double\", 2.4, \"int\")", "2"),
        ("Cast(\"double\", -2.5, \"int\")", "-2"),
        ("Cast(\"double\", 3.5, \"int\")", "3"),
        ("Cast(\"double\", 0.5, \"int\")", "0"),
        ("Cast(\"double\", -0.5, \"int\")", "0"),
        ("Cast(\"double\", 1.5, \"int\")", "1"),
        ("Cast(\"double\", 2.5, \"uint\")", "2"),
        ("Cast(\"double\", 2.5, \"int64\")", "2"),
        ("Cast(\"double\", 2.5, \"short\")", "2"),
        ("Cast(\"float\", 2.5, \"int\")", "2"),
        ("Cast(\"int\", 2.5, \"int\")", "2"),
    ];
    let mut source = String::new();
    for (index, (expression, _)) in cases.iter().enumerate() {
        source.push_str(&format!("x{index} := {expression}\n"));
        source.push_str(&format!("FileAppend(x{index}, \"*\")\n"));
    }
    let report = run(&source, ahk::dialect::h2()).expect("Cast loads");
    assert!(report.ok, "{:?}", report.error);
    for (index, (expression, expected)) in cases.iter().enumerate() {
        assert_eq!(&line(&report, index), expected, "{expression}");
    }
}

#[test]
fn cast_answers_a_float_in_the_type_it_is_written_in() {
    // Measured on the binary of the v2-H: a value that is read in `float` is
    // narrowed to the four bytes of the machine, and a value that is written
    // in `float` keeps the four bytes of it -- `0.1` is
    // 0.10000000149011612 either way.
    let cases: &[(&str, f64)] = &[
        ("Cast(\"float\", 0.1, \"double\")", 0.10000000149011612),
        ("Cast(\"double\", 0.1, \"float\")", 0.10000000149011612),
        ("Cast(\"double\", 2.5, \"double\")", 2.5),
        ("Cast(\"double\", -1, \"double\")", -1.0),
        ("Cast(\"int\", 2, \"double\")", 2.0),
        ("Cast(\"int\", -1, \"double\")", 4294967295.0),
        ("Cast(\"uint\", 4294967295, \"double\")", 4294967295.0),
        ("Cast(\"uint64\", -1, \"double\")", -1.0),
        ("Cast(\"uptr\", -1, \"double\")", -1.0),
        ("Cast(\"int\", 1, \"float\")", 1.0),
    ];
    let mut source = String::new();
    for (index, (expression, _)) in cases.iter().enumerate() {
        source.push_str(&format!("x{index} := {expression}\n"));
        source.push_str(&format!("FileAppend(x{index}, \"*\")\n"));
    }
    let report = run(&source, ahk::dialect::h2()).expect("Cast loads");
    assert!(report.ok, "{:?}", report.error);
    for (index, (expression, expected)) in cases.iter().enumerate() {
        let answer: f64 = line(&report, index)
            .parse()
            .unwrap_or_else(|_| panic!("{expression} is not a number: {:?}", line(&report, index)));
        assert_eq!(answer, *expected, "{expression}");
    }
}

/// A script that answers the expressions, in the shape of the gate.
///
/// The v1 writes a command and forces the expression with the percent
/// signs; the v2 calls the function of the output.
fn the_script_of(gate: &str, expressions: &[&str]) -> String {
    let mut source = String::new();
    for (index, expression) in expressions.iter().enumerate() {
        source.push_str(&format!("x{index} := {expression}\n"));
        if gate == "h1" {
            source.push_str(&format!("FileAppend, %x{index}%, *\n"));
        } else {
            source.push_str(&format!("FileAppend(x{index}, \"*\")\n"));
        }
    }
    source
}

#[test]
fn the_bytes_of_a_buffer_are_the_text_of_bin_to_hex() {
    // `HexToBin` writes a buffer of this tree into the variable of its
    // first parameter: with the `&var` of the v2, and with the output
    // shape of the v1 (the runtime turns it into the same reference). The
    // other names read the buffer back, under both gates.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let write = if gate == "h1" {
            "HexToBin(back, \"4142\")"
        } else {
            "HexToBin(&back, \"4142\")"
        };
        let expressions = [
            write,
            "BinToHex(back)",
            "IsBOM(back)",
            "IsBOM(back, \"UTF-8\")",
        ];
        let report =
            run(&the_script_of(gate, &expressions), dialect).expect("the names of the bytes load");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 1), "4142", "{gate}");
        assert_eq!(line(&report, 2), "CP0", "{gate}");
        assert_eq!(line(&report, 3), "0", "{gate}");
    }
}

#[test]
fn the_string_is_put_in_a_variable_with_its_size() {
    // `StrPutVar` writes the variable through the output shape of the v1
    // and counts the terminator: two bytes of text and one of the UTF-8
    // end are three. The width of the terminator is not measured.
    let expressions = ["StrPutVar(\"AB\", var)", "BinToHex(var)"];
    let report = run(&the_script_of("h1", &expressions), ahk::dialect::h1())
        .expect("StrPutVar loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "3");
    assert_eq!(line(&report, 1), "4142");
    // The name is the h1's alone in the contract, and the v1 defers the
    // unresolved call to the run.
    match run("x := StrPutVar(\"AB\", var)\n", ahk::dialect::h2()) {
        None => {}
        Some(report) => assert!(!report.ok, "StrPutVar ran under the h2"),
    }
}

#[test]
fn the_bytes_of_a_buffer_of_the_v2_are_a_bom() {
    // The buffer made by the script, and the three bytes of the marker.
    let expressions = [
        "b := Buffer(3, 0)",
        "NumPut(\"UChar\", 0xEF, b, 0)",
        "NumPut(\"UChar\", 0xBB, b, 1)",
        "NumPut(\"UChar\", 0xBF, b, 2)",
        "BinToHex(b)",
        "IsBOM(b)",
        "IsBOM(b, \"UTF-8\")",
        "IsBOM(b, \"UTF-16\")",
    ];
    let report =
        run(&the_script_of("h2", &expressions), ahk::dialect::h2()).expect("the names of the bytes load");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 4), "EFBBBF");
    assert_eq!(line(&report, 5), "UTF-8");
    assert_eq!(line(&report, 6), "1");
    assert_eq!(line(&report, 7), "0");
}

#[test]
fn the_parent_of_a_path_is_the_one_the_page_names() {
    let expressions = [
        // The text of a script of the fork has no escape: the backslash of
        // the path is one character.
        "DirGetParent(\"C:\\dir\\file.txt\")",
        "DirGetParent(\"C:\\dir\")",
        "DirGetParent(\"C:\\\")",
        "DirGetParent(\"/a/b\")",
        "DirGetParent(\"/a\")",
        "DirGetParent(\"/\")",
        "DirGetParent(\"C:\\a\\b\\c\", 3)",
        "DirGetParent(\"plain\")",
    ];
    let expected = ["C:\\dir", "C:\\", "", "/a", "/", "", "C:\\", ""];
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let report =
            run(&the_script_of(gate, &expressions), dialect).expect("DirGetParent loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        for (index, answer) in expected.iter().enumerate() {
            assert_eq!(&line(&report, index), answer, "{gate}: the row {index}");
        }
    }
}

#[test]
fn the_environment_and_the_messages_answer_under_both_gates() {
    // `GetEnv()` is the object of the variables, and `ErrorMessage` the
    // text of the table of the system: the two are the desktop's, and the
    // fake has one of each.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let mut source = String::from("e := GetEnv()\nx0 := e.HOME\nx1 := ErrorMessage(87)\n");
        if gate == "h1" {
            source.push_str("FileAppend, %x0%|%x1%, *\n");
        } else {
            source.push_str("FileAppend(x0 \"|\" x1, \"*\")\n");
        }
        let report = run(&source, dialect).expect("the names of the machine load");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "/home/test|the message of 87", "{gate}");
    }
}

#[test]
fn the_string_is_the_bytes_of_its_encoding() {
    // `StrBuf` answers the buffer of a string in the encoding the page
    // names, and it is the h2's (the contract gives it to the v2-H).
    let expressions = [
        "BinToHex(StrBuf(\"AB\"))",
        "BinToHex(StrBuf(\"AB\", \"UTF-16\"))",
    ];
    let report = run(&the_script_of("h2", &expressions), ahk::dialect::h2())
        .expect("StrBuf loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "4142");
    assert_eq!(line(&report, 1), "41004200");
}

#[test]
fn the_file_is_replaced_with_the_text() {
    // The file of the test is taken away and made again: the answer is
    // the true of the page, in the number of the dialect.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let report = run(
            &the_script_of(gate, &["FileReplace(\"hi\", \"a.txt\")"]),
            dialect,
        )
        .expect("FileReplace loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "1", "{gate}");
    }
}

#[test]
fn the_variables_of_the_fork_answer_under_both_gates() {
    // `Null` is 0 and `A_IsDll` is 0: this tree is not a dll (the embedding
    // is the phase H8). `A_DllPath` and `A_DllDir` are the path of the
    // module the script runs in and the directory of it -- the executable
    // of the runner, the way the binaries of the v1-H and of the v2-H
    // answer them when the script does not run in a dll.
    let expressions = ["Null", "A_IsDll", "A_DllPath", "A_DllDir"];
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let report =
            run(&the_script_of(gate, &expressions), dialect).expect("the variables load");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "0", "{gate}");
        assert_eq!(line(&report, 1), "0", "{gate}");
        assert_eq!(line(&report, 2), "/opt/ahk/AutoHotkey.exe", "{gate}");
        assert_eq!(line(&report, 3), "/opt/ahk", "{gate}");
    }
}

#[test]
fn the_variables_of_the_resources_answer_under_the_gates_of_the_contract() {
    // `A_ModuleHandle` is the handle of the module the script runs in under
    // both gates; `A_IsMini` and `A_MemoryModule` are the v1-H's alone.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let expressions: &[&str] = if gate == "h1" {
            &["A_ModuleHandle", "A_IsMini", "A_MemoryModule"]
        } else {
            &["A_ModuleHandle"]
        };
        let report =
            run(&the_script_of(gate, expressions), dialect).expect("the variables load");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "5368709120", "{gate}");
        if gate == "h1" {
            assert_eq!(line(&report, 1), "0", "{gate}");
            assert_eq!(line(&report, 2), "0", "{gate}");
        }
    }
    // The two names of the v1-H are not names of the h2: the script loads
    // and the read of the variable fails, the way the read of a variable
    // that has no value does.
    for name in ["A_IsMini", "A_MemoryModule"] {
        let report =
            run(&format!("x := {name}\n"), ahk::dialect::h2()).expect("the script loads");
        assert!(!report.ok, "{name} is a name of the h2");
    }
}

#[test]
fn the_object_of_the_variables_reads_and_writes_them() {
    // `ObjByRef(x, y)` answers the object of the class `byrefobject`, whose
    // property reads the variable and whose write assigns it. Both gates
    // write the variables without an `&`, the output shape of a call.
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let mut source = if gate == "h1" {
            String::from("x = 1\ny = two\no := ObjByRef(x, y)\n")
        } else {
            String::from("x := 1\ny := \"two\"\no := ObjByRef(x, y)\n")
        };
        if gate == "h1" {
            source.push_str("FileAppend, % o.x \"|\" o.y, *\n");
            source.push_str("o.x := 5\no.y := \"five\"\n");
            source.push_str("FileAppend, % x \"|\" y, *\n");
        } else {
            source.push_str("FileAppend(o.x \"|\" o.y, \"*\")\n");
            source.push_str("o.x := 5\no.y := \"five\"\n");
            source.push_str("FileAppend(x \"|\" y, \"*\")\n");
        }
        let report = run(&source, dialect).expect("ObjByRef loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "1|two", "{gate}");
        assert_eq!(line(&report, 1), "5|five", "{gate}");
    }
}

#[test]
fn the_json_class_parses_and_stringifies_under_the_h2() {
    // The class of the fork: the name reads as the object of the class
    // `json`, whose two methods are the ones of the page. The mapping of
    // the values (null as the empty text, a truth value as 1 or 0) is
    // not measured against the fork.
    let source = concat!(
        "m := JSON.Parse('{\"a\":1,\"b\":[2,3],\"c\":\"x\",\"d\":true,\"e\":null}')\n",
        "FileAppend(m[\"a\"] \"|\" m[\"b\"].Length \"|\" m[\"c\"] \"|\" m[\"d\"] \"|\" m[\"e\"] \"|\", \"*\")\n",
        "FileAppend(JSON.Stringify({a: 1, b: [2, 3]}), \"*\")\n",
        "FileAppend(JSON.Stringify(Map(\"d\", 5)), \"*\")\n",
        "s := '{\"k\":7}'\n",
        "FileAppend(JSON.Stringify(JSON.Parse(s)), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("JSON loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1|2|x|1||");
    assert_eq!(line(&report, 1), "{\"a\":1,\"b\":[2,3]}");
    assert_eq!(line(&report, 2), "{\"d\":5}");
    assert_eq!(line(&report, 3), "{\"k\":7}");
    // The row of the contract is the v2-H's alone: the h1 does not answer it.
    // The v1 defers the call of a name it does not know to the statement
    // that reads the variable, so the read is what refuses.
    match run(
        "x := JSON.Parse(\"{}\")\nFileAppend(\"[\" x \"]\", \"*\")\n",
        ahk::dialect::h1(),
    ) {
        None => {}
        Some(report) => assert!(!report.ok, "JSON ran under the h1"),
    }
}

#[test]
fn json_class_tanukijson_floats_indent_and_cross_dialect_isolation() {
    // Measured against official AutoHotkey_H v2 (`h-v2` 2.0-H via ahk-mcp):
    // - `1.0` formats as `1.0` (`[1,1.0,1.5,"a\nb"]`),
    // - `JSON.Stringify(obj, indent)` accepts numeric space counts (`2`, `"2"`, `0`, `-1`)
    //   and custom indent strings (`"`t"`), keeping empty `[]` / `{}` inline.
    let source = concat!(
        "FileAppend(JSON.Stringify([1, 1.0, 1.5, \"a`nb\"]), \"*\")\n",
        "FileAppend(JSON.Stringify({a: [], b: Map()}, 2), \"*\")\n",
        "FileAppend(JSON.Stringify({a: 1}, \"2\"), \"*\")\n",
        "FileAppend(JSON.Stringify({a: [1, 2]}, \"`t\"), \"*\")\n",
        "FileAppend(JSON.Stringify({a: 1}, 0) \"|\" JSON.Stringify({a: 1}, -1), \"*\")\n",
        "FileAppend(JSON.Stringify([1, , 3]), \"*\")\n",
        "m := JSON.Parse('{\"u\":\"\\uD83D\\uDE00\",\"f\":1.5,\"i\":-42}')\n",
        "FileAppend(m[\"u\"] \"|\" m[\"f\"] \"|\" m[\"i\"], \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("JSON loads under h2");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "[1,1.0,1.5,\"a\\nb\"]");
    assert_eq!(line(&report, 1), "{\n  \"a\": [],\n  \"b\": {}\n}");
    assert_eq!(line(&report, 2), "{\n  \"a\": 1\n}");
    assert_eq!(line(&report, 3), "{\n\t\"a\": [\n\t\t1,\n\t\t2\n\t]\n}");
    assert_eq!(line(&report, 4), "{\"a\":1}|{\"a\":1}");
    assert_eq!(line(&report, 5), "[1,null,3]");
    assert_eq!(line(&report, 6), "\u{1F600}|1.5|-42");

    // Paired sibling non-regression (`v1`, `h1`, `v2`, `v2.1`): `JSON` remains exclusive to `h2`.
    for (label, dialect) in [
        ("v1", ahk::dialect::v1()),
        ("h1", ahk::dialect::h1()),
        ("v2", ahk::dialect::v2()),
        ("v2.1", ahk::dialect::v2_1()),
    ] {
        if let Some(rep) = run(
            "x := JSON.Stringify({a: 1})\nFileAppend(x, \"*\")\n",
            dialect,
        ) {
            assert!(!rep.ok, "JSON.Stringify unexpectedly succeeded in {label}");
        }
    }
}

#[test]
fn json_tanukijson_080_scratch_reuse_cyclic_depth_and_large_payload() {
    // Exercises tanukijson 0.8.0 TLS `ParserScratch` reuse across repeated
    // `JSON.Parse` calls (including malformed recovery), zero-clone `Array`/`Map`
    // construction, and reentrant immutable streaming on self-referencing cycles.
    let source = concat!(
        "ok_count := 0\n",
        "Loop 16 {\n",
        "    m := JSON.Parse('{\"n\":' A_Index ',\"arr\":[1,2,3],\"nested\":{\"k\":\"v\"}}')\n",
        "    if (m[\"n\"] = A_Index && m[\"arr\"].Length = 3 && m[\"nested\"][\"k\"] = \"v\")\n",
        "        ok_count += 1\n",
        "}\n",
        "bad_err := 0\n",
        "try JSON.Parse('{invalid')\n",
        "catch\n",
        "    bad_err := 1\n",
        "after := JSON.Parse('{\"recovered\":true}')\n",
        "cyc_arr := []\n",
        "cyc_arr.Push(cyc_arr)\n",
        "arr_err := 0\n",
        "try JSON.Stringify(cyc_arr)\n",
        "catch\n",
        "    arr_err := 1\n",
        "cyc_obj := {}\n",
        "cyc_obj.self := cyc_obj\n",
        "obj_err := 0\n",
        "try JSON.Stringify(cyc_obj, \"`t\")\n",
        "catch\n",
        "    obj_err := 1\n",
        "FileAppend(ok_count \"|\" bad_err \"|\" after[\"recovered\"] \"|\" arr_err \"|\" obj_err, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("JSON 0.8.0 stress loads under h2");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "16|1|1|1|1");

    // Verify `ahk::json::read` TLS scratch reuse & recovery after parse error
    // plus large payload (`> 256 KiB` scratch cap path).
    assert!(ahk::json::read("{bad").is_err());
    let big = format!("{{\"payload\":\"{}\"}}", "x".repeat(300_000));
    let parsed_big = ahk::json::read(&big).expect("large json::read succeeds");
    assert_eq!(
        parsed_big.get("payload").and_then(|v| v.as_str()).map(str::len),
        Some(300_000)
    );
    let small = ahk::json::read(r#"{"ok":42}"#).expect("post-large json::read succeeds");
    assert_eq!(small.get("ok").and_then(|v| v.as_i64()), Some(42));
}

#[test]
fn swap_takes_the_values_of_two_variables() {
    // Measured on the binary of the v2-H (`scripts/h5-threads-probes/launcher.py`,
    // `swap2-v2.ahk` and `swap3-v2.ahk`): the two variables are written
    // without an `&` and the answer is 1; an argument that is not a variable
    // of the script is refused with `Invalid arg type.` -- a reference of its
    // own, a number, a text and a built-in variable, in either place -- and a
    // variable that has no value is refused with the reason of the read of it.
    let source = concat!(
        "a := 1\nb := \"two\"\n",
        "FileAppend(Swap(a, b) \"|\" a \"|\" b, \"*\")\n",
        "c := 3\n",
        "FileAppend(Swap(a, c) \"|\" a \"|\" c, \"*\")\n",
        "try {\nFileAppend(Swap(&a, &b), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
        "try {\nFileAppend(Swap(a, 2), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
        "try {\nFileAppend(Swap(a, \"text\"), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
        "try {\nFileAppend(Swap(a, A_ScriptDir), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
        "try {\nFileAppend(Swap(A_ScriptDir, a), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
        "try {\nFileAppend(Swap(a, unset), \"*\")\n} catch as e {\nFileAppend(e.Message, \"*\")\n}\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("Swap loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1|two|1");
    assert_eq!(line(&report, 1), "1|3|two");
    for index in 2..=6 {
        assert_eq!(line(&report, index), "Invalid arg type.", "the row {index}");
    }
    // The fork of the measurement is a beta of the v2 and answers the text of
    // its own dialect; the reason of the tree is the one of the v2.0.33.
    assert_eq!(
        line(&report, 7),
        "This global variable has not been assigned a value."
    );
    // The row is the v2-H's alone.
    match run("x := Swap(a, b)\nFileAppend(\"[\" x \"]\", \"*\")\n", ahk::dialect::h1()) {
        None => {}
        Some(report) => assert!(!report.ok, "Swap ran under the h1"),
    }
}

#[test]
fn the_command_line_and_the_working_directory_of_a_process() {
    // The two answers come from the desktop: the fake has one process, and
    // the others are not there.
    let source = concat!(
        "FileAppend(GetProcessParameter(4321), \"*\")\n",
        "FileAppend(GetProcessParameter(4321, 1), \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("GetProcessParameter loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "/bin/prog --flag");
    assert_eq!(line(&report, 1), "/tmp");
    // A process that is not there is refused with the reason.
    let gone = run("x := GetProcessParameter(1)\n", ahk::dialect::h2()).expect("loads");
    assert!(!gone.ok, "the process that is not there answered");
    // The row is the v2-H's alone.
    match run("x := GetProcessParameter(4321)\nFileAppend(\"[\" x \"]\", \"*\")\n", ahk::dialect::h1()) {
        None => {}
        Some(report) => assert!(!report.ok, "GetProcessParameter ran under the h1"),
    }
}

#[test]
fn the_pids_of_the_windows_that_answer_the_criteria() {
    // The listing of the fake has two windows -- the one of the pid 11 is
    // visible and the one of the pid 22 is hidden -- and the answer is the
    // pid of each window the call asked for. The array form takes the flag
    // of the hidden windows, and the two values of the flag are pinned: the
    // hidden window is in the listing only when the call asks for it.
    let source = concat!(
        "FileAppend(WinGetPIDList().Length \"|\" WinGetPIDList()[1], \"*\")\n",
        "FileAppend(WinGetPIDList([\"one\", false]).Length, \"*\")\n",
        "FileAppend(WinGetPIDList([\"two\", false]).Length, \"*\")\n",
        "FileAppend(WinGetPIDList([\"one\", true]).Length, \"*\")\n",
        "FileAppend(WinGetPIDList([\"two\", true]).Length \"|\" WinGetPIDList([\"two\", true])[1], \"*\")\n",
        "FileAppend(WinGetPIDList(\"no such window\").Length, \"*\")\n",
    );
    let report = run(source, ahk::dialect::h2()).expect("WinGetPIDList loads");
    assert!(report.ok, "{:?}", report.error);
    // Without the flag only the visible window is in the listing.
    assert_eq!(line(&report, 0), "1|11");
    // The criterion filters, and the hidden window is not in the listing.
    assert_eq!(line(&report, 1), "1");
    assert_eq!(line(&report, 2), "0");
    // With the flag the hidden window is in the listing, and the criterion
    // finds it.
    assert_eq!(line(&report, 3), "1");
    assert_eq!(line(&report, 4), "1|22");
    // A criterion that no window answers.
    assert_eq!(line(&report, 5), "0");
    // The row is the v2-H's alone.
    match run("x := WinGetPIDList()\nFileAppend(\"[\" x.Length \"]\", \"*\")\n", ahk::dialect::h1()) {
        None => {}
        Some(report) => assert!(!report.ok, "WinGetPIDList ran under the h1"),
    }
}

#[test]
fn the_commands_of_the_v1_answer_under_the_h2() {
    // The three commands of the v1 that the v2-H carries, with the handlers
    // of the v1 dialect. The desktop of the test refuses the windows they
    // make, so the answer may be the reason of the machine -- what the case
    // pins is that the name is the one of the h2 and not an unknown one.
    for source in [
        "EnvUpdate()\n",
        "SplashTextOn(200, 100, \"t\", \"x\")\n",
        "Progress(\"A\", \"B\", \"C\")\n",
    ] {
        match run(source, ahk::dialect::h2()) {
            None => panic!("{source} does not load under the h2"),
            Some(report) => {
                let message = report.error.unwrap_or_default();
                assert!(
                    !message.contains("nonexistent") && !message.contains("has not been assigned"),
                    "{source}: {message}"
                );
            }
        }
        // The plain v2 does not carry them: the load refuses the call, or
        // the run does.
        match run(source, ahk::dialect::v2()) {
            None => {}
            Some(report) => assert!(!report.ok, "{source} ran under the v2"),
        }
    }
}

#[test]
fn the_directive_of_the_continuable_exception_is_accepted_under_the_h1() {
    // The fork shows a message of an access violation for a continuable
    // exception unless the directive turns it off; this runtime shows none,
    // so the directive is accepted and changes nothing.
    let report = run("#WarnContinuableException Off\nx = 1\n", ahk::dialect::h1())
        .expect("the script of the h1 loads");
    assert!(report.ok, "{:?}", report.error);
    let comma_report = run("#WarnContinuableException, Off\nx = 1\n", ahk::dialect::h1())
        .expect("the comma form script of the h1 loads");
    assert!(comma_report.ok, "{:?}", comma_report.error);
    // A word that is not one of the switches is refused.
    let refused = run(
        "#WarnContinuableException maybe\nx = 1\n",
        ahk::dialect::h1(),
    )
    .expect("the script loads");
    assert!(!refused.ok, "a word that is not a switch was accepted");
    // The plain v1 does not know the directive.
    match run("#WarnContinuableException Off\nx = 1\n", ahk::dialect::v1()) {
        None => {}
        Some(report) => assert!(!report.ok, "the directive ran under the v1"),
    }
}

#[test]
fn the_directives_of_the_class_of_the_windows_are_read() {
    // The desktop of the test accepts the names; the windows it makes are
    // the ones of the fake. The behaviour is measured with the runner on
    // Windows, where the class of the window is the one the directive
    // named.
    for dialect in [ahk::dialect::h1(), ahk::dialect::h2()] {
        let report = run(
            "#WindowClassMain Main1\n#WindowClassGui Gui1\nx := 1\n",
            dialect,
        )
        .expect("the script loads");
        assert!(report.ok, "{:?}", report.error);
    }
    // The plain dialects do not know them.
    for dialect in [ahk::dialect::v1(), ahk::dialect::v2()] {
        match run("#WindowClassMain Main1\nx := 1\n", dialect) {
            None => {}
            Some(report) => assert!(!report.ok, "the directive ran in a plain dialect"),
        }
    }
}

#[test]
fn the_plain_dialects_do_not_see_the_names_of_the_fork() {
    // The v2 refuses the name at the load, and the v1 defers the call to
    // the run: either way the name of the fork does not answer in a plain
    // dialect.
    for (gate, dialect) in [("v1", ahk::dialect::v1()), ("v2", ahk::dialect::v2())] {
        for source in [
            "x := ToChar(255)\n",
            "x := Between(5, 1, 9)\n",
            "x := ObjByRef(x)\n",
            "x := JSON.Parse(\"{}\")\nFileAppend(\"[\" x \"]\", \"*\")\n",
        ] {
            match run(source, dialect) {
                None => {}
                Some(report) => assert!(!report.ok, "{gate}: the name of the fork ran"),
            }
        }
    }
}

// -- the handles of the phase H3 ---------------------------------------------------

/// The lines a script of a gate wrote; the script has to load and to run.
fn the_lines_of(gate: &str, source: &str) -> Vec<String> {
    let dialect = match gate {
        "h1" => ahk::dialect::h1(),
        _ => ahk::dialect::h2(),
    };
    let report = run(source, dialect).unwrap_or_else(|| panic!("{gate}: the script does not load"));
    assert!(report.ok, "{gate}: {:?}", report.error);
    report.output.clone()
}

#[test]
fn the_page_of_alias_is_answered_under_both_gates() {
    // The example of the page: a variable is made an alias of another by
    // the variable, and then by the handle `GetVar` answers. A read of the
    // alias reads the variable, and a write of it writes there.
    let scripts = [
        (
            "h1",
            concat!(
                "var:=\"Hello World!\"\n",
                "Alias(refvar, var)\n",
                "FileAppend, % refvar \"|\", *\n",
                "refvar:=\"AutoHotkey\"\n",
                "FileAppend, % var \"|\", *\n",
                "var:=\"Hello World!\"\n",
                "Alias(refvar, getvar(var))\n",
                "FileAppend, % refvar \"|\", *\n",
                "refvar:=\"AutoHotkey\"\n",
                "FileAppend, % var \"|\", *\n",
            ),
        ),
        (
            "h2",
            concat!(
                "var:=\"Hello World!\"\n",
                "Alias(refvar, var)\n",
                "FileAppend(refvar \"|\", \"*\")\n",
                "refvar:=\"AutoHotkey\"\n",
                "FileAppend(var \"|\", \"*\")\n",
                "var:=\"Hello World!\"\n",
                "Alias(refvar, getvar(var))\n",
                "FileAppend(refvar \"|\", \"*\")\n",
                "refvar:=\"AutoHotkey\"\n",
                "FileAppend(var \"|\", \"*\")\n",
            ),
        ),
    ];
    let expected = [
        "Hello World!|",
        "AutoHotkey|",
        "Hello World!|",
        "AutoHotkey|",
    ];
    for (gate, source) in scripts {
        assert_eq!(the_lines_of(gate, source), expected, "{gate}");
    }
}

#[test]
fn a_variable_is_made_an_alias_by_its_name_under_the_h2() {
    // The page of the v2-H writes `Alias "MyVar", VariableOrPointer`: the
    // first parameter is the name of the variable, in a call and in the
    // command form of the v2.
    let source = concat!(
        "var := \"V\"\n",
        "Alias(\"byname\", var)\n",
        "FileAppend(byname \"|\", \"*\")\n",
        "byname := \"through the name\"\n",
        "FileAppend(var \"|\", \"*\")\n",
        "var2 := \"V2\"\n",
        "Alias \"bycmd\", var2\n",
        "FileAppend(bycmd \"|\", \"*\")\n",
    );
    assert_eq!(
        the_lines_of("h2", source),
        ["V|", "through the name|", "V2|"]
    );
}

#[test]
fn the_handle_is_of_the_variable_or_of_the_primary_variable_behind_it() {
    // `ResolveAlias`: with the 1 the handle is of the primary variable
    // behind an alias, and with the 0 -- and when it is left out, which the
    // page does not say -- of the variable itself. The alias `ali` is
    // pointed at another variable after the handles were taken: the aliases
    // made of its own handle follow it, and the one made of the primary
    // does not.
    let statements = concat!(
        "p := \"primary\"\n",
        "other := \"other\"\n",
        "Alias(ali, p)\n",
        "Alias(ali2, GetVar(ali, 1))\n",
        "Alias(ali3, GetVar(ali, 0))\n",
        "Alias(ali4, GetVar(ali))\n",
        "Alias(ali, other)\n",
        "ali2 := \"two\"\n",
        "THE_LINE\n",
        "ali3 := \"three\"\n",
        "THE_LINE\n",
        "ali4 := \"four\"\n",
        "THE_LINE\n",
    );
    for (gate, the_line) in [
        ("h1", "FileAppend, % p \"|\" other \"|\", *\n"),
        ("h2", "FileAppend(p \"|\" other \"|\", \"*\")\n"),
    ] {
        let source = statements.replace("THE_LINE", the_line);
        assert_eq!(
            the_lines_of(gate, &source),
            ["two|other|", "two|three|", "two|four|"],
            "{gate}"
        );
    }
}

#[test]
fn a_function_and_a_label_are_found_or_answer_zero() {
    // The page: "the function pointer in or 0 if the function was not
    // found". The handle is an object of the class `Handle`, and it counts
    // as true where the 0 counts as false. A built-in that is a function is
    // found, and a command is not.
    let definitions = concat!("MyFunc() {\n}\n", "MyLabel:\n", "return\n");
    let asked = concat!(
        "(FindFunc(\"MyFunc\") ? \"found\" : \"not\") \"|\" ",
        "(FindFunc(\"NoFunc\") ? \"found\" : \"not\") \"|\" ",
        "(FindLabel(\"MyLabel\") ? \"found\" : \"not\") \"|\" ",
        "(FindLabel(\"NoLabel\") ? \"found\" : \"not\") \"|\" ",
        "FindFunc(\"NoFunc\") \"|\" FindLabel(\"NoLabel\") \"|\" ",
        "(FindFunc(\"StrLen\") ? \"found\" : \"not\") \"|\" ",
        "(FindFunc(\"MsgBox\") ? \"found\" : \"not\")",
    );
    let of_the_v1 = the_lines_of(
        "h1",
        &format!("FileAppend, % {asked}, *\nreturn\n{definitions}"),
    );
    assert_eq!(of_the_v1, ["found|not|found|not|0|0|found|not"]);
    let of_the_v2 = the_lines_of(
        "h2",
        &format!(
            "FileAppend(Type(FindFunc(\"MyFunc\")) \"|\" {asked}, \"*\")\n{definitions}"
        ),
    );
    assert_eq!(
        of_the_v2,
        ["Handle|found|not|found|not|0|0|found|not"]
    );
}

#[test]
fn the_script_and_its_globals_answer_the_handles_of_the_tree() {
    // The fork answers the address of its `g_script` structure and of `g`.
    // The tree answers the handle that the decision D2 asks for: an object of
    // the class `Handle`, which the names that consume a handle ask for what
    // it names, and which a `Struct` is told the reason over.
    let report = run(
        "FileAppend(Type(A_ScriptStruct) \"|\" Type(A_GlobalStruct), \"*\")\n",
        ahk::dialect::h2(),
    )
    .unwrap_or_else(|| panic!("the script loads"));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Handle|Handle".to_string()]);
    // Under the h1 the two names are variables of the script, and what they
    // hold is an object.
    let report = run(
        "x := A_ScriptStruct\ny := A_GlobalStruct\nFileAppend, % IsObject(x) \"|\" IsObject(y), *\n",
        ahk::dialect::h1(),
    )
    .unwrap_or_else(|| panic!("the script loads"));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1".to_string()]);
}

#[test]
fn a_struct_is_not_laid_over_a_handle() {
    // The examples of the pages lay the layouts of the fork over the pointer
    // `GetVar` answers. The tree answers a handle: the reason is given, and
    // nothing is read.
    let statements = concat!(
        "var := \"V\"\n",
        "try x := Struct(\"Int a\", GetVar(var))\n",
        "catch ",
    );
    for (gate, caught) in [
        (
            "h1",
            concat!("e\n", "    FileAppend, % e.Message \"|\", *\n"),
        ),
        (
            "h2",
            concat!("as e\n", "    FileAppend(e.Message \"|\", \"*\")\n"),
        ),
    ] {
        let lines = the_lines_of(gate, &format!("{statements}{caught}"));
        assert_eq!(lines.len(), 1, "{gate}: {lines:?}");
        let reason = &lines[0];
        assert!(
            reason.starts_with("the handle names the variable var of the script"),
            "{gate}: {reason}"
        );
        assert!(reason.contains("not an address"), "{gate}: {reason}");
    }
}

#[test]
fn alias_refuses_what_is_not_a_variable_of_the_script() {
    // A built-in variable, a handle of a function, a number, the variable
    // itself and a ring of two aliases are refused with the reason, and the
    // variable that was to be aliased keeps its value.
    let refusals = concat!(
        "try Alias(A_ScriptName, var)\n",
        "catch CAUGHT\n",
        "    OUTPUT \"A: \" e.Message \"|\" TAIL\n",
        "try Alias(x3, FindFunc(\"MyFunc\"))\n",
        "catch CAUGHT\n",
        "    OUTPUT \"B: \" e.Message \"|\" TAIL\n",
        "try Alias(x4, x4)\n",
        "catch CAUGHT\n",
        "    OUTPUT \"C: \" e.Message \"|\" TAIL\n",
        "ALIAS_OF_A_NUMBER",
        "Alias(r1, var)\n",
        "try Alias(var, r1)\n",
        "catch CAUGHT\n",
        "    OUTPUT \"D: \" e.Message \"|\" TAIL\n",
        "GETVAR_OF_A_NUMBER",
        "OUTPUT var \"|\" TAIL\n",
    );
    // The v1 reads every parameter of the command as the name of a
    // variable, so a number in the place of the second parameter is a name
    // there, and not a value the tree has to refuse.
    let of_the_v1 = the_lines_of(
        "h1",
        &format!(
            "var := \"V\"\n{}MyFunc() {{\n}}\n",
            refusals
                .replace("CAUGHT", "e")
                .replace("OUTPUT", "FileAppend, %")
                .replace(" TAIL", ", *")
                .replace("ALIAS_OF_A_NUMBER", "")
                .replace("GETVAR_OF_A_NUMBER", "")
        ),
    );
    assert_eq!(
        of_the_v1,
        [
            "A: Alias: A_ScriptName is a built-in variable, and it is not made an alias|",
            "B: Alias: the handle names the function MyFunc of the script, and no variable is made an alias of it|",
            "C: Alias: x4 is not made an alias of itself|",
            "D: Alias: r1 is an alias of var already, and the two would read each other for ever|",
            "V|",
        ]
    );
    let of_the_v2 = the_lines_of(
        "h2",
        &format!(
            "var := \"V\"\n{}MyFunc() {{\n}}\n",
            refusals
                .replace("CAUGHT", "as e")
                .replace("OUTPUT", "FileAppend")
                .replace(" TAIL", ", \"*\"")
                .replace(
                    "ALIAS_OF_A_NUMBER",
                    concat!(
                        "try Alias(x5, 5)\n",
                        "catch as e\n",
                        "    FileAppend(\"E: \" e.Message \"|\", \"*\")\n",
                        "f_alias := Alias\n",
                        "try f_alias()\n",
                        "catch as e\n",
                        "    FileAppend(\"F: \" e.Message \"|\", \"*\")\n",
                    ),
                )
                .replace(
                    "GETVAR_OF_A_NUMBER",
                    concat!(
                        // The fork answers 0 for an argument that is not a
                        // variable (`source/lowlevelbif.cpp:50-51`).
                        "x := GetVar(5)\n",
                        "FileAppend(\"G: \" x \"|\", \"*\")\n",
                    ),
                )
        ),
    );
    assert_eq!(
        of_the_v2,
        [
            "A: Alias: A_ScriptName is a built-in variable, and it is not made an alias|",
            "B: Alias: the handle names the function MyFunc of the script, and no variable is made an alias of it|",
            "C: Alias: x4 is not made an alias of itself|",
            "E: Alias: the parameter 2 is a variable or the name of one, not an Integer|",
            "F: Too few parameters passed to function.|",
            "D: Alias: r1 is an alias of var already, and the two would read each other for ever|",
            "G: 0|",
            "V|",
        ]
    );
}

#[test]
fn an_alias_inside_a_function_is_of_its_local_or_of_a_global() {
    // "Convert a local variable to an alias": inside a function the alias is
    // of a local of the function, or of a global the function names. The
    // write of the alias reaches the variable it names.
    let of_the_v1 = the_lines_of(
        "h1",
        concat!(
            "g1 := \"g1\"\n",
            "MyFunc()\n",
            "G()\n",
            "FileAppend, % g1 \"|\", *\n",
            "return\n",
            "MyFunc() {\n",
            "  local a\n",
            "  a := \"local-a\"\n",
            "  b := \"local-b\"\n",
            "  Alias(b, a)\n",
            "  FileAppend, % b \"|\", *\n",
            "  b := \"changed\"\n",
            "  FileAppend, % a \"|\", *\n",
            "}\n",
            "G() {\n",
            "  global g1\n",
            "  local l1\n",
            "  l1 := \"l1\"\n",
            "  Alias(l1, g1)\n",
            "  FileAppend, % l1 \"|\", *\n",
            "  l1 := \"written in G\"\n",
            "}\n",
        ),
    );
    let of_the_v2 = the_lines_of(
        "h2",
        concat!(
            "g1 := \"g1\"\n",
            "F()\n",
            "G()\n",
            "FileAppend(g1 \"|\", \"*\")\n",
            "F() {\n",
            "  a := \"a\"\n",
            "  b := \"b\"\n",
            "  Alias(b, a)\n",
            "  FileAppend(b \"|\" a \"|\", \"*\")\n",
            "  b := \"changed\"\n",
            "  FileAppend(a \"|\", \"*\")\n",
            "}\n",
            "G() {\n",
            "  global g1\n",
            "  local l1 := \"l1\"\n",
            "  Alias(l1, g1)\n",
            "  FileAppend(l1 \"|\", \"*\")\n",
            "  l1 := \"written in G\"\n",
            "}\n",
        ),
    );
    assert_eq!(
        of_the_v1,
        ["local-a|", "changed|", "g1|", "written in G|"]
    );
    assert_eq!(of_the_v2, ["a|a|", "changed|", "g1|", "written in G|"]);
}

#[test]
fn a_loop_writes_through_an_alias() {
    // The variable of a loop that is an alias writes into the variable it
    // names on every turn, and the loop gives the variable the value it had
    // before through the alias.
    let statements = concat!(
        "var := \"keep\"\n",
        "Alias(refvar, var)\n",
        "total := 0\n",
        "for refvar in [1, 2, 3]\n",
        "  total += refvar\n",
        "THE_FOR_LINE\n",
        "var3 := \"x\"\n",
        "Alias(r3, var3)\n",
        "n := 0\n",
        "Loop 3\n",
        "{\n",
        "  r3 := A_Index\n",
        "  n += r3\n",
        "}\n",
        "THE_LOOP_LINE\n",
    );
    for (gate, the_for, the_loop) in [
        (
            "h1",
            "FileAppend, % total \"|\" var \"|\", *\n",
            "FileAppend, % n \"|\" var3 \"|\", *\n",
        ),
        (
            "h2",
            "FileAppend(total \"|\" var \"|\", \"*\")\n",
            "FileAppend(n \"|\" var3 \"|\", \"*\")\n",
        ),
    ] {
        let source = statements
            .replace("THE_FOR_LINE", the_for)
            .replace("THE_LOOP_LINE", the_loop);
        // Measured on official `h-v1 1.1.37.02-H`: `For` does not restore the
        // iteration variable after finishing (`var = 3`), whereas `h2` restores
        // it (`var = "keep"`).
        let expected = if gate == "h1" {
            ["6|3|", "6|3|"]
        } else {
            ["6|keep|", "6|3|"]
        };
        assert_eq!(the_lines_of(gate, &source), expected, "{gate}");
    }
}

#[test]
fn the_names_of_the_handles_are_behind_the_two_gates() {
    // The guardrail of the plan: a plain dialect does not see the additions
    // of the fork. The v2 refuses the names at the load, and the v1 defers
    // the call to the run.
    for (gate, dialect) in [("v1", ahk::dialect::v1()), ("v2", ahk::dialect::v2())] {
        for source in [
            "v := \"V\"\nx := GetVar(v)\n",
            "x := FindFunc(\"StrLen\")\n",
            "x := FindLabel(\"NoLabel\")\n",
            "a := 1\nb := 2\nx := Alias(a, b)\n",
        ] {
            match run(source, dialect) {
                None => {}
                Some(report) => assert!(!report.ok, "{gate}: the name of the fork ran"),
            }
        }
    }
}

#[test]
fn an_alias_that_is_a_static_is_read_and_written_through() {
    // A static lives in the table of its function and not in a scope: the
    // alias that is made of one is followed there, to another static and to
    // a global the function names.
    let scripts = [
        (
            "h1",
            concat!(
                "glob := \"glob\"\n",
                "FileAppend, % S() \"|\" S2() \"|\", *\n",
                "return\n",
                "S() {\n",
                "  static s := \"s\"\n",
                "  static t := \"t\"\n",
                "  Alias(t, s)\n",
                "  t := \"static-write\"\n",
                "  return s\n",
                "}\n",
                "S2() {\n",
                "  static u := \"u\"\n",
                "  global glob\n",
                "  Alias(u, glob)\n",
                "  u := \"through the static\"\n",
                "  return glob\n",
                "}\n",
            ),
        ),
        (
            "h2",
            concat!(
                "glob := \"glob\"\n",
                "FileAppend(S() \"|\" S2() \"|\", \"*\")\n",
                "S() {\n",
                "  static s := \"s\"\n",
                "  static t := \"t\"\n",
                "  Alias(t, s)\n",
                "  t := \"static-write\"\n",
                "  return s\n",
                "}\n",
                "S2() {\n",
                "  static u := \"u\"\n",
                "  global glob\n",
                "  Alias(u, glob)\n",
                "  u := \"through the static\"\n",
                "  return glob\n",
                "}\n",
            ),
        ),
    ];
    for (gate, source) in scripts {
        assert_eq!(
            the_lines_of(gate, source),
            ["static-write|through the static|"],
            "{gate}"
        );
    }
}

#[test]
fn a_handle_that_a_variable_holds_is_the_handle() {
    // The handle of a static names the function that owns the static: it
    // is read from any function. A variable that holds a handle of a
    // variable is read as the handle.
    let scripts = [
        (
            "h1",
            concat!(
                "h := S(0)\n",
                "T()\n",
                "FileAppend, % S(1) \"|\", *\n",
                "return\n",
                "S(mode) {\n",
                "  static s := \"s\"\n",
                "  if (mode)\n",
                "    return s\n",
                "  return GetVar(s)\n",
                "}\n",
                "T() {\n",
                "  global h\n",
                "  Alias(x, h)\n",
                "  FileAppend, % x \"|\", *\n",
                "  x := \"written in T\"\n",
                "}\n",
            ),
        ),
        (
            "h2",
            concat!(
                "h := S(0)\n",
                "T()\n",
                "FileAppend(S(1) \"|\", \"*\")\n",
                "S(mode) {\n",
                "  static s := \"s\"\n",
                "  return mode ? s : GetVar(s)\n",
                "}\n",
                "T() {\n",
                "  global h\n",
                "  Alias(x, h)\n",
                "  FileAppend(x \"|\", \"*\")\n",
                "  x := \"written in T\"\n",
                "}\n",
            ),
        ),
    ];
    for (gate, source) in scripts {
        assert_eq!(the_lines_of(gate, source), ["s|", "written in T|"], "{gate}");
    }
}

#[test]
fn an_alias_may_not_outlive_the_variable_it_names() {
    // The alias names the variable by its place in the stack of the scopes,
    // so a global is not made an alias of a local. Under the h2 a local of
    // an outer function is not made an alias of one of a function inside it
    // either. The variable keeps its value.
    let the_global = "Alias: gg lives longer than the local loc, and an alias may not outlive the variable it names";
    let of_the_v1 = the_lines_of(
        "h1",
        concat!(
            "gg := \"gg\"\n",
            "F()\n",
            "FileAppend, % gg \"|\", *\n",
            "return\n",
            "F() {\n",
            "  global gg\n",
            "  loc := \"loc\"\n",
            "  try Alias(gg, loc)\n",
            "  catch e\n",
            "    FileAppend, % \"L: \" e.Message \"|\", *\n",
            "  FileAppend, % gg \"|\", *\n",
            "}\n",
        ),
    );
    assert_eq!(
        of_the_v1,
        [format!("L: {the_global}|"), "gg|".to_string(), "gg|".to_string()]
    );
    let of_the_v2 = the_lines_of(
        "h2",
        concat!(
            "gg := \"gg\"\n",
            "F()\n",
            "FileAppend(gg \"|\", \"*\")\n",
            "Outer()\n",
            "F() {\n",
            "  global gg\n",
            "  loc := \"loc\"\n",
            "  try Alias(gg, loc)\n",
            "  catch as e\n",
            "    FileAppend(\"L: \" e.Message \"|\", \"*\")\n",
            "  FileAppend(gg \"|\", \"*\")\n",
            "}\n",
            "Outer() {\n",
            "  o := \"o\"\n",
            "  Inner()\n",
            "  FileAppend(o \"|\", \"*\")\n",
            "  Inner() {\n",
            "    i := \"i\"\n",
            "    try Alias(o, i)\n",
            "    catch as e\n",
            "      FileAppend(\"I: \" e.Message \"|\", \"*\")\n",
            "  }\n",
            "}\n",
        ),
    );
    assert_eq!(
        of_the_v2,
        [
            format!("L: {the_global}|"),
            "gg|".to_string(),
            "gg|".to_string(),
            "I: Alias: o lives longer than the local i, and an alias may not outlive the variable it names|".to_string(),
            "o|".to_string(),
        ]
    );
}

#[test]
fn an_alias_inside_a_closure_names_the_captured_variable_under_the_h2() {
    // A call of a closure pushes the scopes it captured a second time. The
    // alias names the variable by the lowest place of its scope, so it is
    // still read and written after the call returned. A variable whose scope
    // is on the stack only while a closure of it runs -- the function that
    // made the closure has returned -- is refused: its place changes with
    // every call.
    let lines = the_lines_of(
        "h2",
        concat!(
            "F()\n",
            "cl := Make()\n",
            "try\n",
            "  FileAppend(cl() \"|\", \"*\")\n",
            "catch as e\n",
            "  FileAppend(\"C: \" e.Message \"|\", \"*\")\n",
            "mk := F2()\n",
            "use := mk()\n",
            "FileAppend(use() \"|\", \"*\")\n",
            "F() {\n",
            "  a := \"a\"\n",
            "  b := \"b\"\n",
            "  g := MakeAlias\n",
            "  g()\n",
            "  FileAppend(b \"|\" a \"|\", \"*\")\n",
            "  b := \"changed\"\n",
            "  FileAppend(a \"|\", \"*\")\n",
            "  MakeAlias() {\n",
            "    Alias(b, a)\n",
            "  }\n",
            "}\n",
            "Make() {\n",
            "  a := \"a\"\n",
            "  b := \"b\"\n",
            "  return () => (Alias(b, a), b)\n",
            "}\n",
            // The same through two closures: the scope was pushed by the
            // call of the outer one, and is not the scope of any frame.
            "F2() {\n",
            "  c := \"c\"\n",
            "  d := \"d\"\n",
            "  MakeUseB() {\n",
            "    return UseB\n",
            "  }\n",
            "  UseB() {\n",
            "    try Alias(d, c)\n",
            "    catch as e\n",
            "      return \"N: \" e.Message\n",
            "    return d \"|\" c\n",
            "  }\n",
            "  return MakeUseB\n",
            "}\n",
        ),
    );
    let refused = "belongs to a closure whose function has returned, and the place of its scope changes with every call of the closure";
    assert_eq!(
        lines,
        [
            "a|a|".to_string(),
            "changed|".to_string(),
            format!("C: Alias: b {refused}|"),
            format!("N: Alias: d {refused}|"),
        ]
    );
}
