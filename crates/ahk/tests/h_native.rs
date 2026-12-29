//! The native calls of the AHK_H under the two gates, against a machine
//! of the test.
//!
//! The family of the phase H4 -- `DynaCall`, `#DllImport`, `WinApi`,
//! `MCodeH` and `ComObjDll` -- goes through the marshalling of `DllCall`
//! and then through the desktop. The desktop of these tests is a machine
//! of the test: it answers the functions of the pages with the arithmetic
//! of their prototypes, it writes the parameters that are addresses, and
//! it holds the code that `MCodeH` places. The numbers the scripts print
//! are the ones the functions of Windows answer for the same arguments;
//! the tests of the CLI ask the machine itself
//! (`crates/ahk-cli/tests/h_native.rs`).
//!
//! The binaries of the releases of the fork run on this host, and what they
//! answer is measured here: the readings of the pages are named where the
//! page and the binary disagree, and a shape the binary does not answer --
//! a numeric name of a method under the v1-H, whose first parameter is read
//! as the type of the answer from a token that carries no text -- is named
//! as undefined.

use ahk::desktop::{
    Clipboard, Com, ComObject, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native,
    Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange,
    WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeArg, NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::time::Duration;

/// The bytes of the code of the page of `MCodeH`: `mov ah, cl; mov al,
/// ch; ret` -- the high and the low byte of the answer change places.
const THE_SWAP: [u8; 5] = [0x8A, 0xE1, 0x8A, 0xC5, 0xC3];

/// The bytes of the `RGB_TO_BGR` of the page of `#DllImport`, the half
/// of sixty-four bits: the red and the blue byte change places.
const THE_COLOURS: [u8; 22] = [
    0x0F, 0xB6, 0xC1, 0x8B, 0xD1, 0xC1, 0xE9, 0x10, 0xC1, 0xE0, 0x10, 0x81, 0xE2, 0x00, 0xFF,
    0x00, 0x00, 0x0B, 0xC2, 0x0B, 0xC1, 0xC3,
];

/// The desktop of the tests: a machine of the test behind the traits
/// the runtime asks.
#[derive(Debug, Default)]
struct Fake {
    /// The calls the script made, the way the machine saw them.
    calls: Vec<String>,
    /// The type of the answer of every call, the way the machine saw it.
    answers: Vec<String>,
    /// The code that was placed, by the address of it.
    code: BTreeMap<u64, Vec<u8>>,
    /// Whether a dll of the desktop serves the class `X.Y` at the
    /// module `0x10000`.
    the_dll_serves: bool,
    /// Whether the machine answers nothing.
    silent: bool,
}

impl Clipboard for Fake {}
impl Com for Fake {
    fn com_object_of_the_dll(
        &mut self,
        module: u64,
        class: &str,
        _interface: Option<&str>,
    ) -> Result<ComObject, String> {
        if self.the_dll_serves && module == 0x10000 && class == "X.Y" {
            Ok(ComObject {
                pointer: 0x1234,
                kind: 9,
            })
        } else {
            Err("the dll serves no such class".to_string())
        }
    }
}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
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
impl Machine for Fake {}
impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        if self.silent {
            return Err(NativeFailure::invalid("the machine of the test is silent"));
        }
        self.calls.push(format!(
            "{}\\{}({})",
            call.library,
            call.function,
            the_arguments(call)
        ));
        self.answers.push(format!("{:?}", call.returns));
        answer(call)
    }

    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        self.calls
            .push(format!("{address:#x}({})", the_arguments(call)));
        let returns = call.returns;
        let Some(code) = self.code.get(&address) else {
            return Err(NativeFailure::invalid(
                "the machine of the test holds no code at the address",
            ));
        };
        let number = the_number(&call.arguments[0]);
        // The arithmetic of the two codes of the pages, on the four bytes
        // they work on.
        let answer = if code.as_slice() == THE_SWAP {
            ((number & 0xFF) << 8) | ((number >> 8) & 0xFF)
        } else if code.as_slice() == THE_COLOURS {
            ((number & 0xFF) << 16) | (number & 0xFF00) | ((number >> 16) & 0xFF)
        } else {
            return Err(NativeFailure::invalid(
                "the machine of the test knows the two codes of the pages only",
            ));
        };
        Ok(NativeResult {
            kind: returns,
            value: NativeValue::Integer(answer),
        })
    }

    fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        // The code is placed once: the desktop of Windows keeps one block
        // for one content too.
        if let Some(address) = self
            .code
            .iter()
            .find(|(_, held)| held.as_slice() == bytes)
            .map(|(address, _)| *address)
        {
            return Ok(address);
        }
        let address = 0x1_0000 + (self.code.len() as u64) * 0x1000;
        self.code.insert(address, bytes.to_vec());
        Ok(address)
    }
}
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
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// The number of an argument of a call.
fn the_number(argument: &NativeArg) -> i64 {
    match argument.value {
        NativeValue::Integer(number) => number,
        NativeValue::Float(number) => number as i64,
        NativeValue::Bytes(_) => 0,
    }
}

/// The arguments of a call, the way the log of the machine writes them.
fn the_arguments(call: &NativeCall) -> String {
    let arguments: Vec<String> = call
        .arguments
        .iter()
        .map(|argument| match &argument.value {
            NativeValue::Integer(number) => number.to_string(),
            NativeValue::Float(number) => number.to_string(),
            // The text of the v1 is the buffer of the variable: the bytes
            // after the text of it are the room of the buffer, and they are
            // not a part of the text.
            NativeValue::Bytes(bytes) => {
                let text = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
                format!("'{}'", String::from_utf8_lossy(text))
            }
        })
        .collect();
    arguments.join(", ")
}

/// The answer of the machine of the test to a call of a library.
///
/// The functions are the ones the pages call, and each answers what its
/// prototype says for the arguments it was given: `MulDiv` divides and
/// answers -1 for a denominator of zero, `GetExitCodeProcess` writes 259
/// -- `STILL_ACTIVE` -- into the parameter that is an address, and the
/// rest answer one number.
fn answer(call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
    let function = call.function.to_lowercase();
    let returns = call.returns;
    let integer = |value: i64| NativeResult {
        kind: returns,
        value: NativeValue::Integer(value),
    };
    match function.as_str() {
        "muldiv" => {
            let (a, b, c) = (
                the_number(&call.arguments[0]),
                the_number(&call.arguments[1]),
                the_number(&call.arguments[2]),
            );
            Ok(integer(if c == 0 {
                -1
            } else {
                a.wrapping_mul(b).wrapping_div(c)
            }))
        }
        "sleep" => Ok(integer(0)),
        "getcurrentprocess" => Ok(integer(-1)),
        "getexitcodeprocess" => {
            // The machine wrote into the memory of the address, and the
            // desktop puts the bytes it left there into the argument.
            call.arguments[1].value = NativeValue::Bytes(259u32.to_ne_bytes().to_vec());
            Ok(integer(1))
        }
        "iswindowvisible" | "findwindowa" => Ok(integer(0)),
        "gettickcount" => Ok(integer(1234)),
        "sqrt" => {
            let number = match &call.arguments[0].value {
                NativeValue::Float(number) => *number,
                _ => the_number(&call.arguments[0]) as f64,
            };
            Ok(NativeResult {
                kind: returns,
                value: NativeValue::Float(number.sqrt()),
            })
        }
        _ => Err(NativeFailure::no_function(&format!(
            "there is no {function} in the machine of the test"
        ))),
    }
}

/// Run a script of a gate against a desktop, and answer the report.
fn run_with(desktop: &mut Fake, source: &str, dialect: &'static dyn Dialect) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// Run a script of a gate against the machine of the test, and answer the
/// report and the calls the machine saw.
fn run(source: &str, dialect: &'static dyn Dialect) -> (Report, Vec<String>) {
    let mut fake = Fake::default();
    let report = run_with(&mut fake, source, dialect);
    (report, fake.calls)
}

/// Run a script of a gate against the machine of the test, and answer the
/// report, the calls the machine saw and the type of the answer of each.
fn run_with_the_answers(
    source: &str,
    dialect: &'static dyn Dialect,
) -> (Report, Vec<String>, Vec<String>) {
    let mut fake = Fake::default();
    let report = run_with(&mut fake, source, dialect);
    (report, fake.calls, fake.answers)
}

/// The two gates.
fn the_gates() -> [(&'static str, &'static dyn Dialect); 2] {
    [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())]
}

/// Run the script of each gate against the machine, and compare what it
/// wrote and what the machine saw with the expected. The scripts are
/// written out whole: the v1 and the v2 do not write the same.
fn both_gates(v1: &str, v2: &str, output: &[&str], calls: &[&str]) {
    for (gate, dialect, source) in [
        ("h1", ahk::dialect::h1() as &'static dyn Dialect, v1),
        ("h2", ahk::dialect::h2() as &'static dyn Dialect, v2),
    ] {
        let (report, seen) = run(source, dialect);
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(report.output, output, "{gate} wrote");
        assert_eq!(seen, calls, "{gate} asked the machine");
    }
}

/// The refusal of the load of a script under a dialect, if there is one.
fn the_load_refusal(source: &str, dialect: &'static dyn Dialect) -> Option<String> {
    ahk::parse_with(source, dialect)
        .err()
        .map(|error| error.message)
}

/// `DynaCall` calls the function of the library with the arguments of the
/// script: the ones the script gives, and the defaults for the ones it
/// leaves out.
///
/// The page: `TrueSleep := DynaCall("kernel32\Sleep","ui",100)` and then
/// `TrueSleep(1000)`. The binary of the v1-H refuses that call at the load
/// -- `TrueSleep` is no function -- so the h1 calls the object through the
/// parenthesis after the point, `TrueSleep.(1000)`, which the binary
/// answers the same way. A parameter with no default takes the empty text
/// for a text and zero otherwise, and an argument that has no parameter
/// is not passed (the tree's reading: the page says nothing of it).
#[test]
fn dynacall_calls_the_function_with_the_arguments_of_the_script() {
    both_gates(
        r#"
TrueSleep := DynaCall("kernel32\Sleep", "ui", 100)
TrueSleep.(1)
x := TrueSleep.()
FileAppend, %x%, *
mul := DynaCall("kernel32\MulDiv", "iii")
x := mul.(6, 7, 2)
FileAppend, %x%, *
x := mul.(6, 7, 2, 9)
FileAppend, %x%, *
x := mul.(6)
FileAppend, %x%, *
x := mul.()
FileAppend, %x%, *
x := mul.6
FileAppend, %x%, *
x := mul[6]
FileAppend, %x%, *
"#,
        r#"
TrueSleep := DynaCall("kernel32\Sleep", "ui", 100)
TrueSleep(1)
FileAppend(TrueSleep(), "*")
Mul := DynaCall("kernel32\MulDiv", "iii")
FileAppend(Mul(6, 7, 2), "*")
FileAppend(Mul(6, 7, 2, 9), "*")
FileAppend(Mul(6), "*")
FileAppend(Mul(), "*")
FileAppend(Mul.6, "*")
FileAppend(Mul[6], "*")
"#,
        &["0", "21", "21", "-1", "-1", "-1", "-1"],
        &[
            "kernel32\\Sleep(1)",
            "kernel32\\Sleep(100)",
            "kernel32\\MulDiv(6, 7, 2)",
            "kernel32\\MulDiv(6, 7, 2)",
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(0, 0, 0)",
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(6, 0, 0)",
        ],
    );
}

/// The object of a `DynaCall` is an object, and the v2 names its class.
#[test]
fn the_object_of_a_dynacall_is_an_object() {
    let (report, _) = run(
        r#"
Mul := DynaCall("kernel32\MulDiv", "iii")
FileAppend(Type(Mul), "*")
FileAppend(IsObject(Mul), "*")
"#,
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["DynaCall", "1"]);
    let (report, _) = run(
        r#"
Mul := DynaCall("kernel32\MulDiv", "iii")
x := IsObject(Mul)
FileAppend, %x%, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1"]);
}

/// `DynaCall` takes the order of the parameters from an array: the
/// definition, and the places of the parameters the call fills first.
///
/// The page: `DynaCall("SendMessage", ["t=tuitt", 3], A_ScriptHwnd,
/// 0x111)`, and `AHKCMD[65305]` is the call
/// `DllCall("SendMessage","PTR",A_ScriptHwnd,"UINT",0x111,"PTR",65305,
/// "PTR",0)`. The defaults are the ones of the parameters in the order
/// the library takes them. An argument that is not there keeps its place:
/// the `md(, 5)` gives nothing to the third parameter of the library and
/// 5 to the first.
#[test]
fn dynacall_changes_the_order_of_the_parameters() {
    both_gates(
        r#"
md := DynaCall("kernel32\MulDiv", ["i=iii", 3], 30, 1)
x := md.(2)
FileAppend, %x%, *
x := md.(3, 60, 1)
FileAppend, %x%, *
x := md.()
FileAppend, %x%, *
x := md.(, 5)
FileAppend, %x%, *
x := md[7]
FileAppend, %x%, *
"#,
        r#"
MD := DynaCall("kernel32\MulDiv", ["i=iii", 3], 30, 1)
FileAppend(MD(2), "*")
FileAppend(MD(3, 60, 1), "*")
FileAppend(MD(), "*")
FileAppend(MD(, 5), "*")
FileAppend(MD[7], "*")
"#,
        &["15", "20", "-1", "-1", "4"],
        &[
            "kernel32\\MulDiv(30, 1, 2)",
            "kernel32\\MulDiv(60, 1, 3)",
            "kernel32\\MulDiv(30, 1, 0)",
            "kernel32\\MulDiv(5, 1, 0)",
            "kernel32\\MulDiv(30, 1, 7)",
        ],
    );
}

/// A parameter of a definition that is an address writes the variable
/// the script gives in its place.
///
/// The page: the `*` and the `p` are the ones of `DllCall`. The binary of
/// the v1-H refuses the call of the name that holds the object, so the h1
/// calls it through the parenthesis after the point, which writes the
/// variable as well.
#[test]
fn the_parameter_that_is_an_address_writes_the_variable() {
    both_gates(
        r#"
h := DynaCall("kernel32\GetCurrentProcess", "t")
h := h.()
code := 0
getexit := DynaCall("kernel32\GetExitCodeProcess", "i=tui*")
r := getexit.(h, code)
FileAppend, %r% %code%, *
code := 0
r := getexit.(h, code)
FileAppend, %r% %code%, *
"#,
        r#"
h := DynaCall("kernel32\GetCurrentProcess", "t")()
code := 0
GetExit := DynaCall("kernel32\GetExitCodeProcess", "i=tui*")
r := GetExit(h, code)
FileAppend(r " " code, "*")
code := 0
r := GetExit(h, code)
FileAppend(r " " code, "*")
"#,
        &["1 259", "1 259"],
        &[
            // The definition `t` names one parameter of a pointer and no
            // type of the answer: the answer is an `Int`.
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
        ],
    );
}

/// The parameter that writes a variable is written through the method call
/// as well.
///
/// Under the h1 the name of the method is the type of the answer and the
/// arguments of the call are the rest: the machine sees the handle and the
/// address of the variable. Under the h2 the name is the first argument of
/// the call, and the variable that is written is the one of the argument
/// that comes after the place of the parameter, whose room starts with the
/// value of the argument of the place: the machine sees the name in the
/// place of the handle and that value in the place of the address.
///
/// The function of the machine refuses a handle that is no handle under the
/// h2 -- the v2-H answers `0` and leaves `4294967295` in the variable, the
/// low half of the handle its room started with -- and the machine of the
/// test writes `259` wherever the parameter that is an address is.
#[test]
fn the_parameter_that_is_an_address_writes_through_the_method_call() {
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\nh := h.()\ncode := 0\ngetexit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nr := getexit.Int(h, code)\nFileAppend, %r% %code%, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h1 wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
        ],
        "h1 asked the machine"
    );
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\ncode := 0\nGetExit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nr := GetExit.Int(h, code)\nFileAppend(r \" \" code, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h2 wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(0, -1)",
        ],
        "h2 asked the machine"
    );
}

/// The keys of one pair of brackets are the arguments of one call, and the
/// parameter that is an address writes the variable the script gives in its
/// place: measured on both binaries, `getexit[h, code]` answers `1` and
/// `code` is `259`, and `f[6, 7, 2]` is `MulDiv(6, 7, 2)` under both gates.
#[test]
fn the_index_of_the_object_writes_the_parameter_that_is_an_address() {
    both_gates(
        r#"
h := DynaCall("kernel32\GetCurrentProcess", "t")
h := h.()
code := 0
getexit := DynaCall("kernel32\GetExitCodeProcess", "i=tui*")
r := getexit[h, code]
FileAppend, %r% %code%, *
mul := DynaCall("kernel32\MulDiv", "iii")
FileAppend, % mul[6, 7, 2], *
"#,
        r#"
h := DynaCall("kernel32\GetCurrentProcess", "t")()
code := 0
GetExit := DynaCall("kernel32\GetExitCodeProcess", "i=tui*")
r := GetExit[h, code]
FileAppend(r " " code, "*")
Mul := DynaCall("kernel32\MulDiv", "iii")
FileAppend(Mul[6, 7, 2], "*")
"#,
        &["1 259", "21"],
        &[
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
            "kernel32\\MulDiv(6, 7, 2)",
        ],
    );
}

/// A text key of an index is the number at its start under the h1 alone.
///
/// Measured on the binaries of the releases, with `abs` of the C library
/// (`m := DynaCall("msvcrt\abs", "i")`): the v1-H answers `6` for `m[6]`,
/// `6` for `m["6"]`, `0` for `m["Int"]` and `7` for `m[7]`; the v2-H answers
/// `6` for `m[6]` and `7` for `m[7]`, and **the address of the text** for
/// `m["6"]` and for `m["Int"]` -- the keys of an index are read like the
/// arguments of a call there, which the tree does not carry: it reads a text
/// in the place of a parameter that is a number the way the v2 `DllCall`
/// does, and refuses a text that is no number.
#[test]
fn a_text_key_of_an_index_is_a_number_under_the_h1_alone() {
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := mul[6]\ny := mul[\"6\"]\nz := mul[\"Int\"]\nw := mul[7]\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 did not run: {:?}", report.error);
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(0, 0, 0)",
            "kernel32\\MulDiv(7, 0, 0)",
        ],
        "h1 called"
    );
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := mul[6]\ny := mul[7]\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2 did not run: {:?}", report.error);
    assert_eq!(
        calls,
        ["kernel32\\MulDiv(6, 0, 0)", "kernel32\\MulDiv(7, 0, 0)"],
        "h2 called"
    );
    // Under the h2 a text key goes through the reading of an argument: the
    // number of the text, and a refusal for a text that is no number.
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := mul[\"6\"]\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2 with a number did not run: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(6, 0, 0)"], "h2 with a number called");
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := mul[\"Int\"]\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "h2 with a text was not refused: {calls:?}");
    assert!(calls.is_empty(), "h2 with a text called {calls:?}");
}

/// A method bound with `ObjBindMethod` writes the parameter that is an
/// address as well: measured on the binary of the v1-H,
/// `ObjBindMethod(g, "Int").Call(h, code)` answers `1` and `code` is `259`,
/// and the bound value is the first argument under the v2-H, which writes
/// the variable of the argument that comes after the place.
#[test]
fn the_bound_method_writes_the_parameter_that_is_an_address() {
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\nh := h.()\ncode := 0\ngetexit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nb := ObjBindMethod(getexit, \"Int\")\nr := b.Call(h, code)\nFileAppend, %r% %code%, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h1 wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
        ],
        "h1 asked the machine"
    );
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\ncode := 0\nGetExit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nb := ObjBindMethod(GetExit, \"Int\")\nr := b(h, code)\nFileAppend(r \" \" code, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h2 wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(0, -1)",
        ],
        "h2 asked the machine"
    );
}

/// Under the h2, where the name of the method is the first argument of the
/// call, the parameter that is an address takes the value of the argument of
/// its place and writes what the call leaves in that room into the variable
/// of the argument that comes after it.
///
/// Measured on the binary of the v2-H: `g.Int(12345, code)` answers `0` and
/// `code` is `12345`; `g.Int(a, 5)` writes nothing; `g.Int(a)` writes
/// nothing; `g.Int(a, &b)` is refused with "This value of type \"VarRef\"
/// has no property named \"Ptr\"."; and `g.Int(a, b, c)` leaves `c` alone.
/// The arguments that follow the name of `ObjBindMethod` are bound: they
/// come before the arguments of the call.
///
/// Measured on the binaries of the releases:
/// `ObjBindMethod(f, "Int", 6, 7)` followed by `b.Call(2)` is
/// `MulDiv(6, 7, 2)` under the v1-H, and `b(2)` is `MulDiv(0, 6, 7)` under
/// the v2-H, where the name is the first argument and the fourth argument
/// is beyond the parameters. A parameter that writes a variable is written
/// by the argument of the call that comes after the bound ones: under the
/// v1-H `ObjBindMethod(g, "Int", h)` followed by `b.Call(code)` answers `1`
/// and `code` is `259`, and under the v2-H `b(code)` answers `0` and `code`
/// is `4294967295` -- the room of the parameter starts with the handle, and
/// the machine of the test writes `259` wherever the parameter that is an
/// address is.
#[test]
fn the_arguments_of_obj_bind_method_are_bound() {
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nb := ObjBindMethod(f, \"Int\", 6, 7)\nx := b.Call(2)\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(6, 7, 2)"], "h1 called");
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nb := ObjBindMethod(f, \"Int\", 6, 7)\nx := b(2)\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(0, 6, 7)"], "h2 called");
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\nh := h.()\ncode := 0\ng := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nb := ObjBindMethod(g, \"Int\", h)\nr := b.Call(code)\nFileAppend, %r% %code%, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 with an address: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h1 with an address wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(-1, 0)",
        ],
        "h1 with an address asked the machine"
    );
    let (report, calls) = run(
        "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\ncode := 0\nG := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\nb := ObjBindMethod(G, \"Int\", h)\nr := b(code)\nFileAppend(r \" \" code, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2 with an address: {:?}", report.error);
    assert_eq!(report.output, ["1 259"], "h2 with an address wrote");
    assert_eq!(
        calls,
        [
            "kernel32\\GetCurrentProcess(0)",
            "kernel32\\GetExitCodeProcess(0, -1)",
        ],
        "h2 with an address asked the machine"
    );
}

/// Under the h1 the name is the type of the answer and the arguments are
/// the rest, so the parameter writes the variable of its own place.
#[test]
fn the_parameter_of_a_method_is_written_to_the_next_argument_under_the_h2() {
    let (report, calls) = run(
        "w := DynaCall(\"user32\\IsWindowVisible\", \"i=tui*\")\na := 111\nb := 222\nc := 333\nx := w.Int(a, b, c)\nFileAppend(x \" \" a \" \" b \" \" c, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(report.output, ["0 111 111 333"], "h2 wrote");
    assert_eq!(calls, ["user32\\IsWindowVisible(0, 111)"], "h2 asked the machine");
    let (report, calls) = run(
        "w := DynaCall(\"user32\\IsWindowVisible\", \"i=tui*\")\na := 111\nb := 222\nx := w.Int(a, 5)\nFileAppend(x \" \" a \" \" b, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2 with a literal: {:?}", report.error);
    assert_eq!(report.output, ["0 111 222"], "h2 with a literal wrote");
    assert_eq!(
        calls,
        ["user32\\IsWindowVisible(0, 111)"],
        "h2 with a literal asked the machine"
    );
    let (report, calls) = run(
        "w := DynaCall(\"user32\\IsWindowVisible\", \"i=tui*\")\na := 111\nx := w.Int(a)\nFileAppend(x \" \" a, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2 with no argument after: {:?}", report.error);
    assert_eq!(report.output, ["0 111"], "h2 with no argument after wrote");
    assert_eq!(
        calls,
        ["user32\\IsWindowVisible(0, 111)"],
        "h2 with no argument after asked the machine"
    );
    let (report, _) = run(
        "w := DynaCall(\"user32\\IsWindowVisible\", \"i=tui*\")\na := 111\nb := 222\nx := w.Int(a, &b)\nFileAppend(x \" \" a \" \" b, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "h2 with a reference was not refused");
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"VarRef\" has no property named \"Ptr\"."),
        "h2 with a reference refused with"
    );
    let (report, calls) = run(
        "w := DynaCall(\"user32\\IsWindowVisible\", \"i=tui*\")\na := 111\nb := 222\nx := w.Int(a, b)\nFileAppend, %x% %a% %b%, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(report.output, ["0 111 222"], "h1 wrote");
    assert_eq!(
        calls,
        ["user32\\IsWindowVisible(111, 222)"],
        "h1 asked the machine"
    );
}

/// The name of a method of the object is the type of the answer of the call
/// under the h1: the fork reads the first parameter of a call as the type
/// of the answer (`source/script2.cpp:13928-13939`). Under the h2 the name
/// is the first argument of the call. A property and an item are not calls
/// under either gate, and they keep the name for the first argument.
///
/// Measured on the binaries of the releases: under the v1-H `f.6` and
/// `f[6]` are `MulDiv(6, 0, 0)`, `f.Int(6, 7, 2)` is `MulDiv(6, 7, 2)`,
/// `f.(6, 7, 2)` is `MulDiv(6, 7, 2)` and `f["Int"](6, 7, 2)` is
/// `MulDiv(6, 7, 2)` as well -- the parenthesis after an index is the call
/// of the method whose name is the key; under the v2-H `f.Int(6, 7, 2)` is
/// `MulDiv(0, 6, 7)` and `f(6, 7, 2)` is `MulDiv(6, 7, 2)`.
#[test]
fn the_name_of_a_method_is_the_type_of_the_answer() {
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := f.6\ny := f[6]\nz := f.Int(6, 7, 2)\nw := f.(6, 7, 2)\nv := f[\"Int\"](6, 7, 2)\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(6, 7, 2)",
            "kernel32\\MulDiv(6, 7, 2)",
            "kernel32\\MulDiv(6, 7, 2)",
        ],
        "h1 called"
    );
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := f.6\ny := f[6]\nz := f.Int(6, 7, 2)\nw := f(6, 7, 2)\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(6, 0, 0)",
            "kernel32\\MulDiv(0, 6, 7)",
            "kernel32\\MulDiv(6, 7, 2)",
        ],
        "h2 called"
    );
}

/// A name of a method that is no type is `Invalid return type.` under the
/// h1, the refusal of the fork; the page says that `base` and `__Class` are
/// not asked for with a dot for that reason. Under the h2 there is no such
/// slot: the name is the first argument of the call, and the v2-H answers
/// `0` for `f.NewText(6, 7, 2)`.
///
/// A numeric name under the h1 is undefined in the fork: the token of the
/// number carries no text, and the fork reads the type of the answer from
/// what the token holds in that place
/// (`source/script2.cpp:13929-13933`) -- `f.6(7, 2)` answers `4294967295`
/// and `f.0`, `f.9` and `f.10` hang. The tree reads the text of the name,
/// so it answers the `Int64` that `6` names.
#[test]
fn the_name_of_a_method_that_is_no_type_is_refused() {
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := f.NewText(6, 7, 2)\n",
        ahk::dialect::h1(),
    );
    assert!(!report.ok, "h1 was not refused");
    assert_eq!(
        report.error.as_deref(),
        Some("Invalid return type."),
        "h1 refused with"
    );
    assert!(calls.is_empty(), "h1 called {calls:?}");
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := f.NewText(6, 7, 2)\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(0, 6, 7)"], "h2 called");
}

/// The exception that a `catch` takes when the name of a method is no type has
/// `:=` for its `What`.
///
/// Measured on the binary of the v1-H: the `What` is `:=`, the `Message` is
/// `Invalid return type.`, the `Extra` is empty and the `Line` is the line of
/// the call -- in the auto-execute section and in a function alike. The tree
/// answered an empty `What`.
#[test]
fn the_what_of_the_refusal_of_a_method_that_is_no_type_is_the_assignment() {
    for source in [
        concat!(
            "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
            "try\n{\nx := f.NewText(6, 7, 2)\n}\ncatch e\n{\n",
            "out := e.What . \"|\" . e.Message . \"|\" . e.Extra . \"|\" . e.Line\n",
            "FileAppend, %out%, *\n}\n"
        ),
        concat!(
            "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
            "g()\n{\nglobal f\ntry\n{\nx := f.NewText(6, 7, 2)\n}\ncatch e\n{\n",
            "out := e.What . \"|\" . e.Message . \"|\" . e.Extra . \"|\" . e.Line\n",
            "FileAppend, %out%, *\n}\nreturn\n}\ng()\n"
        ),
    ] {
        let (report, calls) = run(source, ahk::dialect::h1());
        assert!(report.ok, "h1: {:?}", report.error);
        assert!(calls.is_empty(), "h1 called {calls:?}");
        let answer = report.output.join("");
        assert!(
            answer.starts_with(":=|Invalid return type.||"),
            "h1 wrote {answer}"
        );
    }
}

/// A method bound with `ObjBindMethod` reads its name the way a method call
/// reads it: the fork binds with `IT_CALL` and calls the bound value through
/// the same `Invoke` (`source/script_object_bif.cpp:1816-1832`,
/// `source/script_object.cpp:2003-2033`), so the name is the first parameter
/// of the call there (`source/script2.cpp:13928-13939`).
///
/// Measured on the binaries of the releases: under the v1-H
/// `ObjBindMethod(f, "Int").Call(6, 7, 2)` is `MulDiv(6, 7, 2)`, the call of
/// the name that holds the value is refused at the load, and the binary
/// hangs on `ObjBindMethod(f, "NewText").Call(6, 7, 2)` -- the tree refuses
/// it with the words of the fork instead. Under the v2-H `b(6, 7, 2)` is
/// `MulDiv(0, 6, 7)`.
#[test]
fn a_bound_method_reads_its_name_as_the_type_of_the_answer() {
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nb := ObjBindMethod(f, \"Int\")\nx := b.Call(6, 7, 2)\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(6, 7, 2)"], "h1 called");
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nb := ObjBindMethod(f, \"NewText\")\nx := b.Call(6, 7, 2)\n",
        ahk::dialect::h1(),
    );
    assert!(!report.ok, "h1 was not refused");
    assert_eq!(
        report.error.as_deref(),
        Some("Invalid return type."),
        "h1 refused with"
    );
    assert!(calls.is_empty(), "h1 called {calls:?}");
    let (report, calls) = run(
        "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nb := ObjBindMethod(f, \"Int\")\nx := b(6, 7, 2)\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(0, 6, 7)"], "h2 called");
}

/// The letters of the definition of a `MCodeH` follow the `try` as well:
/// under the h1 the empty text and `-2` in `ErrorLevel` outside a `try`,
/// and the exception `-2` inside one; under the h2 the refusal is thrown at
/// the creation, with `Invalid arg type.` and `DynaCall` for the `What` and
/// the `Extra`.
#[test]
fn the_letters_of_an_mcodeh_follow_the_try() {
    let (report, _) = run(
        "bswap := MCodeH(\"8AE18AC5C3\", \"iiq\")\nFileAppend, % bswap \"|\" ErrorLevel, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 did not run: {:?}", report.error);
    assert_eq!(report.output, ["|-2"], "h1 wrote");
    let (report, _) = run(
        "bswap := MCodeH(\"8AE18AC5C3\", \"iiq\")\nFileAppend(bswap \"|\" ErrorLevel, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "h2 was not refused");
    assert_eq!(
        report.error.as_deref(),
        Some("Invalid arg type."),
        "h2 refused with"
    );
    let (report, _) = run(
        "try {\n    bswap := MCodeH(\"8AE18AC5C3\", \"iiq\")\n    FileAppend(\"no throw\", \"*\")\n} catch as e {\n    FileAppend(e.Message \"|\" e.What \"|\" e.Extra, \"*\")\n}\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "the script did not run: {:?}", report.error);
    assert_eq!(
        report.output,
        ["Invalid arg type.|DynaCall|DynaCall"],
        "the h2 wrote"
    );
}

/// The defaults that are more than the parameters are not read: the fork
/// reads the default of every parameter and nothing more
/// (`source/script2.cpp:13700-13703`), and the tree refused them.
///
/// Measured on the binary of the v1-H: `mul := DynaCall("kernel32\MulDiv",
/// "iii", 1, 2, 3, 4, 5)` and `mul.()` is `MulDiv(1, 2, 3)` -- `1`, the
/// `MulDiv` rounds `2 / 3` up -- and `mul.(9)` is `MulDiv(9, 2, 3)` -- `6`.
#[test]
fn the_defaults_that_are_more_than_the_parameters_are_not_read() {
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\", 1, 2, 3, 4, 5)\nx := mul.()\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(1, 2, 3)"], "h1 called");
    let (report, calls) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\", 1, 2, 3, 4, 5)\nx := mul()\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "h2: {:?}", report.error);
    assert_eq!(calls, ["kernel32\\MulDiv(1, 2, 3)"], "h2 called");
}

/// Measured on the binary of the v1-H: inside a `try` every refusal of a
/// definition throws an exception whose `Message` is `-2`, whose `What` is
/// `DynaCall` and whose `Extra` is empty -- the letter that is no type, the
/// definition that is a number (which the code of the fork does not throw,
/// `source/script2.cpp:13559-13563`), an array whose first item is a number,
/// a first place that is not a number, a definition that holds a space, and
/// the definition of a `MCodeH`.
#[test]
fn the_refusal_of_a_definition_throws_minus_two_in_a_try_under_the_h1() {
    for definition in ["\"iiq\"", "5", "[5, 1]", "[\"iii\", \"x\"]", "\"i i i\""] {
        let (report, _) = run(
            &format!("try {{\n    mul := DynaCall(\"kernel32\\MulDiv\", {definition})\n    FileAppend, no throw, *\n}} catch e {{\n    FileAppend, % e.Message \"|\" e.What \"|\" e.Extra, *\n}}\n"),
            ahk::dialect::h1(),
        );
        assert!(report.ok, "{definition} did not run: {:?}", report.error);
        assert_eq!(report.output, ["-2|DynaCall|"], "{definition} wrote");
    }
    let (report, _) = run(
        "try {\n    mul := MCodeH(\"8AE18AC5C3\", \"iiq\")\n    FileAppend, no throw, *\n} catch e {\n    FileAppend, % e.Message \"|\" e.What \"|\" e.Extra, *\n}\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "the MCodeH did not run: {:?}", report.error);
    assert_eq!(report.output, ["-2|DynaCall|"], "the MCodeH wrote");
}

/// The shape of the definition and the places of the order, as the fork
/// reads them: under the h1 a definition that is a number answers the empty
/// text and `-2` outside a `try` and throws `-2` inside one; under the h2
/// the refusal is thrown at the creation with `Invalid arg type.`, and so
/// is the stage 2 -- an array whose first item is a number or an object and
/// a first place that is not a number (`13572-13576`, `13830-13834`). The
/// refusals the fork does not make stay refusals, because it reads
/// `mdyna_param[paramshift[i]]` without a check (`13836-13841` and `13949`).
#[test]
fn the_shape_of_the_definition_and_the_places() {
    let (report, _) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", 5)\nFileAppend, % mul \"|\" ErrorLevel, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 did not run: {:?}", report.error);
    assert_eq!(report.output, ["|-2"], "h1 wrote");
    let (report, _) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", 5)\nFileAppend(mul \"|\" ErrorLevel, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "h2 was not refused");
    assert_eq!(
        report.error.as_deref(),
        Some("Invalid arg type."),
        "h2 refused with"
    );
    // In a `try` the h2 takes the exception, and the `What` and the `Extra`
    // of it are `DynaCall`.
    let (report, _) = run(
        "try {\n    mul := DynaCall(\"kernel32\\MulDiv\", 5)\n    FileAppend(\"no throw\", \"*\")\n} catch as e {\n    FileAppend(e.Message \"|\" e.What \"|\" e.Extra, \"*\")\n}\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "the script did not run: {:?}", report.error);
    assert_eq!(
        report.output,
        ["Invalid arg type.|DynaCall|DynaCall"],
        "the h2 wrote"
    );
    // The stage 2: the first item of the array that is a number, and a
    // first place that is not a number.
    for definition in ["[5, 1]", "[\"iii\", \"x\"]"] {
        let (report, _) = run(
            &format!("mul := DynaCall(\"kernel32\\MulDiv\", {definition})\nFileAppend(mul \"|\" ErrorLevel, \"*\")\n"),
            ahk::dialect::h2(),
        );
        assert!(!report.ok, "{definition} was not refused");
        assert_eq!(
            report.error.as_deref(),
            Some("Invalid arg type."),
            "{definition} refused with"
        );
        let (report, _) = run(
            &format!("try {{\n    mul := DynaCall(\"kernel32\\MulDiv\", {definition})\n}} catch as e {{\n    FileAppend(e.Message, \"*\")\n}}\n"),
            ahk::dialect::h2(),
        );
        assert!(report.ok, "{definition} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            ["Invalid arg type."],
            "{definition} wrote in a try"
        );
    }
    // The refusals the fork does not make: a place out of the range of the
    // parameters, a place named twice, and a place after the first that is
    // not a number.
    for definition in ["[\"iii\", 9]", "[\"iii\", 1, 1]", "[\"iii\", 1, \"x\"]"] {
        let (report, calls) = run(
            &format!("mul := DynaCall(\"kernel32\\MulDiv\", {definition})\nx := mul()\n"),
            ahk::dialect::h2(),
        );
        assert!(!report.ok, "{definition} was not refused");
        assert!(calls.is_empty(), "{definition} called {calls:?}");
    }
}

/// A definition whose letter is no type: under the h1 the fork answers the
/// empty text and writes `-2` in `ErrorLevel` when the script is not in a
/// `try`, and throws when it is (`source/script2.cpp:13596-13599`,
/// `source/script.cpp:18761-18767`); under the h2 the refusal is thrown at
/// the creation, and the message tells the type of the answer -- which is
/// no type -- from the parameters: `Invalid return type.` for `"q=iii"` and
/// `Invalid arg type.` for `"iiq"`.
#[test]
fn the_letter_that_is_no_type_is_refused() {
    let (report, _) = run(
        "mul := DynaCall(\"kernel32\\MulDiv\", \"iiq\")\nFileAppend, % mul \"|\" ErrorLevel, *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "h1 did not run: {:?}", report.error);
    assert_eq!(report.output, ["|-2"], "h1 wrote");
    for (definition, message) in [("\"iiq\"", "Invalid arg type."), ("\"q=iii\"", "Invalid return type.")] {
        let (report, _) = run(
            &format!("mul := DynaCall(\"kernel32\\MulDiv\", {definition})\nFileAppend(mul \"|\" ErrorLevel, \"*\")\n"),
            ahk::dialect::h2(),
        );
        assert!(!report.ok, "{definition} was not refused under the h2");
        assert_eq!(
            report.error.as_deref(),
            Some(message),
            "{definition} refused with under the h2"
        );
    }
}

/// The same definition inside a `try`: the refusal is thrown, and the
/// `catch` takes it. A `catch` is not a `try` in the fork
/// (`source/script.cpp:14585-14624`), and it is not one here either.
#[test]
fn the_letter_that_is_no_type_throws_in_a_try() {
    let (report, _) = run(
        "try {\n    mul := DynaCall(\"kernel32\\MulDiv\", \"iiq\")\n} catch as e {\n    FileAppend(e.Message \"|\" e.What \"|\" e.Extra, \"*\")\n}\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "the script did not run: {:?}", report.error);
    assert_eq!(
        report.output,
        ["Invalid arg type.|DynaCall|DynaCall"],
        "the h2 wrote"
    );
}

/// The names of the table of the `WinApi` are functions of the script:
/// the page says that they are called directly by name, as if they were
/// built-in. The last letter of a row is the type of the answer.
///
/// The page: every parameter is optional; a parameter that is left out
/// is the empty text for a text and zero otherwise.
#[test]
fn the_names_of_the_winapi_are_functions() {
    both_gates(
        r#"
x := IsWindowVisible(0)
FileAppend, %x%, *
x := Sleep_(5)
FileAppend, %x%, *
x := MulDiv(3, 4, 2)
FileAppend, %x%, *
x := MulDiv()
FileAppend, %x%, *
x := FindWindowA()
FileAppend, %x%, *
x := GetTickCount()
FileAppend, %x%, *
x := gettickcount()
FileAppend, %x%, *
"#,
        r#"
FileAppend(IsWindowVisible(0), "*")
FileAppend(Sleep_(5), "*")
FileAppend(MulDiv(3, 4, 2), "*")
FileAppend(MulDiv(), "*")
FileAppend(FindWindowA(), "*")
FileAppend(GetTickCount(), "*")
FileAppend(gettickcount(), "*")
"#,
        &["0", "0", "6", "-1", "0", "1234", "1234"],
        &[
            "user32\\IsWindowVisible(0)",
            "kernel32\\Sleep(5)",
            "kernel32\\MulDiv(3, 4, 2)",
            "kernel32\\MulDiv(0, 0, 0)",
            "user32\\FindWindowA('', '')",
            "kernel32\\GetTickCount()",
            "kernel32\\GetTickCount()",
        ],
    );
}

/// A name that is no function of the table is no function: the call
/// fails the way the call of a name that is nothing fails in the dialect.
/// `WinApi` is no name of the fork -- its source has no built-in and no
/// library function of that name, and the page documents only
/// `OutputVar := Function(Arg1, Arg2, ...)` -- so the form
/// `WinApi("Function", arguments...)` is not carried either.
#[test]
fn a_name_that_is_no_winapi_is_refused() {
    let (report, _) = run(
        "x := NoSuchWinApi(1)\nFileAppend(x, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(
        the_load_refusal("x := NoSuchWinApi(1)\n", ahk::dialect::h1()).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: NoSuchWinApi(1)")
    );
    let (report, _) = run(
        "x := WinApi(\"MulDiv\", 3, 4, 2)\nFileAppend(x, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok, "the h2 answered WinApi");
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    let refusal = the_load_refusal("x := WinApi(\"MulDiv\", 3, 4, 2)\n", ahk::dialect::h1())
        .unwrap_or_else(|| panic!("the h1 loaded the call of WinApi"));
    assert!(
        refusal.starts_with("Call to nonexistent function."),
        "the h1 refused with {refusal:?}"
    );
}

/// A desktop that refuses the call of the machine answers the refusal of
/// it, and the script fails with the reason.
#[test]
fn the_refusal_of_the_machine_is_the_refusal_of_the_script() {
    let mut fake = Fake {
        silent: true,
        ..Fake::default()
    };
    let report = run_with(
        &mut fake,
        "x := MulDiv(3, 4, 2)\nFileAppend(x, \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_deref()
            .is_some_and(|message| message.contains("the machine of the test is silent")),
        "refused with {:?}",
        report.error
    );
    assert!(fake.calls.is_empty(), "a silent machine is asked nothing twice");
}

/// The `#DllImport` makes a function of the script, with the defaults of
/// the page: an omitted parameter takes its default.
///
/// The page: `#DllImport Function_Name, DllFile\Function, Type1, Arg1,
/// ..., Cdecl ReturnType`, and that is what the h1 reads. The h2 reads the
/// first item after the target as the definition of the mini-language of
/// `DynaCall` and the items after it as the defaults -- measured on the
/// binary of the v2-H, where a name of `DllCall` is refused at the load.
#[test]
fn a_dll_import_is_a_function_of_the_script() {
    both_gates(
        r#"
#DllImport Triple, kernel32\MulDiv, Int, 1, Int, 3, Int, 1
x := Triple(7)
FileAppend, %x%, *
x := Triple()
FileAppend, %x%, *
x := Triple(, 8)
FileAppend, %x%, *
x := Triple(, , 2)
FileAppend, %x%, *
"#,
        r#"
#DllImport Triple, kernel32\MulDiv, iii, 1, 3, 1
FileAppend(Triple(7), "*")
FileAppend(Triple(), "*")
FileAppend(Triple(, 8), "*")
FileAppend(Triple(, , 2), "*")
"#,
        &["21", "3", "8", "1"],
        &[
            "kernel32\\MulDiv(7, 3, 1)",
            "kernel32\\MulDiv(1, 3, 1)",
            "kernel32\\MulDiv(1, 8, 1)",
            "kernel32\\MulDiv(1, 3, 2)",
        ],
    );
    // The import is a function of the script: the v2 names its class and
    // the v1 finds it, and every parameter of it has a default, so `IsFunc`
    // answers the number of the parameters that are needed and one more.
    let (report, _) = run(
        "#DllImport Triple, kernel32\\MulDiv, iii, 1, 3, 1\nFileAppend(Type(Triple), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["Func"]);
    let (report, _) = run(
        "#DllImport Triple, kernel32\\MulDiv, Int, 1, Int, 3, Int, 1\nFileAppend, % IsFunc(\"Triple\"), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1"]);
}

/// The directive takes the comma after its name too, and the type of the
/// answer is written after the word `Cdecl` under the h1 and before the
/// equal sign of the definition under the h2.
#[test]
fn the_dll_import_takes_the_comma_and_the_cdecl() {
    both_gates(
        r#"
#DllImport, Triple, kernel32\MulDiv, Int, 1, Int, 3, Int, 1, CDecl Int
x := Triple(7)
FileAppend, %x%, *
x := Triple(7, 6)
FileAppend, %x%, *
"#,
        r#"
#DllImport, Triple, kernel32\MulDiv, i==iii, 1, 3, 1
FileAppend(Triple(7), "*")
FileAppend(Triple(7, 6), "*")
"#,
        &["21", "42"],
        &[
            "kernel32\\MulDiv(7, 3, 1)",
            "kernel32\\MulDiv(7, 6, 1)",
        ],
    );
}

/// The hex form of the target of a `#DllImport` is machine code: the page
/// gives the `RGB_TO_BGR` in the two halves, and the tree runs the half
/// of the machine.
#[test]
fn the_hex_target_of_a_dll_import_is_the_code() {
    both_gates(
        r#"
#DllImport,RGB_TO_BGR,8B4C24040FB6C18BD1C1E01081E200FF00000BC2C1E9100BC1C3:0FB6C18BD1C1E910C1E01081E200FF00000BC20BC1C3,UInt,,CDecl UInt
x := RGB_TO_BGR(0xAABBCC)
FileAppend, %x%, *
x := RGB_TO_BGR(0x112233)
FileAppend, %x%, *
"#,
        r#"
#DllImport,RGB_TO_BGR,8B4C24040FB6C18BD1C1E01081E200FF00000BC2C1E9100BC1C3:0FB6C18BD1C1E910C1E01081E200FF00000BC20BC1C3,ui=ui
FileAppend(RGB_TO_BGR(0xAABBCC), "*")
FileAppend(RGB_TO_BGR(0x112233), "*")
"#,
        &["13417386", "3351057"],
        &["0x10000(11189196)", "0x10000(1122867)"],
    );
}

/// `MCodeH` places the bytes of its code where the machine can run them
/// and answers the `DynaCall` that calls the place.
#[test]
fn mcodeh_places_the_code_and_answers_the_dynacall() {
    both_gates(
        r#"
bswap := MCodeH("8AE18AC5C3", "h==h")
x := bswap.(0x41)
FileAppend, %x%, *
x := bswap.(0x1234)
FileAppend, %x%, *
"#,
        r#"
bswap := MCodeH("8AE18AC5C3", "h==h")
FileAppend(bswap(0x41), "*")
FileAppend(bswap(0x1234), "*")
"#,
        &["16640", "13330"],
        &["0x10000(65)", "0x10000(4660)"],
    );
}

/// `MCodeH` answers one object for one code: the fork keeps them in a
/// cache by the code (`source/resources/reslib/MCodeH.ahk`), and a call
/// with a code it has already placed answers the object that was made
/// first, whatever the definition of the call -- the definition of the
/// second call is not even read. Measured on both binaries: `a == b` is 1
/// for the same code and 0 for another one.
#[test]
fn an_mcodeh_answers_one_object_for_one_code() {
    for (gate, dialect) in the_gates() {
        let source = if gate == "h1" {
            "a := MCodeH(\"8AE18AC5C3\", \"h==h\")\nb := MCodeH(\"8AE18AC5C3\", \"h==h\")\nc := MCodeH(\"8AE18AC5C4\", \"h==h\")\nFileAppend, % (a == b) (a == c), *\n"
        } else {
            "a := MCodeH(\"8AE18AC5C3\", \"h==h\")\nb := MCodeH(\"8AE18AC5C3\", \"h==h\")\nc := MCodeH(\"8AE18AC5C4\", \"h==h\")\nFileAppend((a == b) (a == c), \"*\")\n"
        };
        let (report, calls) = run(source, dialect);
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(report.output, ["10"], "{gate} wrote");
        assert!(calls.is_empty(), "{gate} asked the machine {calls:?}");
        // The definition of the second call is not read: the object of the
        // first one is answered, and the letter that is no type does not
        // refuse it.
        let source = if gate == "h1" {
            "a := MCodeH(\"8AE18AC5C3\", \"h==h\")\nb := MCodeH(\"8AE18AC5C3\", \"iiq\")\nFileAppend, % b.(0x41), *\n"
        } else {
            "a := MCodeH(\"8AE18AC5C3\", \"h==h\")\nb := MCodeH(\"8AE18AC5C3\", \"iiq\")\nFileAppend(b(0x41), \"*\")\n"
        };
        let (report, calls) = run(source, dialect);
        assert!(
            report.ok,
            "{gate} with a second definition: {:?}",
            report.error
        );
        assert_eq!(
            report.output,
            ["16640"],
            "{gate} with a second definition wrote"
        );
        assert_eq!(
            calls,
            ["0x10000(65)"],
            "{gate} with a second definition asked the machine"
        );
    }
}

/// The body of a code of `MCodeH` is placed the way the forks place it
/// (measured on the binaries 2026-12-16): the odd tail never reaches a
/// pair, so `8AE18AC5C3X` makes an object on both dialects. Under the h1
/// a pair that is not two digits writes a zero byte (`ZZZZ` answers an
/// object), and a number, the empty text and a `0x` text are read as an
/// address -- the refusal of the target of the `DynaCall`, `-4` with
/// `DynaCall` for its `What`, thrown in a `try`. Under the h2 the pair
/// that is not two digits is the error of the `NumPut` of the library --
/// `Invalid parameter(s).` with `NumPut` for its `What` -- while the
/// empty text and the number make an object.
#[test]
fn the_code_of_the_mcode_is_placed_the_way_the_forks_place_it() {
    for (gate, dialect) in the_gates() {
        // The odd tail is dropped: an object is made on both dialects.
        let source = if gate == "h1" {
            "bswap := MCodeH(\"8AE18AC5C3X\", \"h==h\")\nFileAppend, % IsObject(bswap), *\n"
        } else {
            "bswap := MCodeH(\"8AE18AC5C3X\", \"h==h\")\nFileAppend(IsObject(bswap), \"*\")\n"
        };
        let (report, _) = run(source, dialect);
        assert!(report.ok, "{gate} refused the odd tail: {:?}", report.error);
        assert_eq!(report.output, ["1"], "{gate} did not answer an object");

        if gate == "h1" {
            // A pair that is not two digits writes a zero byte: an object.
            let zzzz = "bswap := MCodeH(\"ZZZZ\", \"h==h\")\nFileAppend, % IsObject(bswap), *\n";
            let (report, _) = run(zzzz, dialect);
            assert!(report.ok, "the h1 refused ZZZZ: {:?}", report.error);
            assert_eq!(report.output, ["1"], "the h1 answered no object for ZZZZ");

            // The address forms: the refusal of the target, in a try.
            for code in ["0x8AE18AC5C3", ""] {
                let source = format!(
                    "r := \"E\"\ntry {{\n    v := MCodeH(\"{code}\", \"h==h\")\n    r := \"no throw\"\n}} catch e {{\n    r := e.Message \"|\" e.What \"|\" e.Extra\n}}\nFileAppend, %r%, *\n"
                );
                let (report, calls) = run(&source, dialect);
                assert!(report.ok, "the h1 did not catch the refusal of {code}: {:?}", report.error);
                assert_eq!(report.output, ["-4|DynaCall|"], "the h1 threw the wrong shape for {code}");
                assert!(calls.is_empty(), "the h1 placed the code of {code} all the same");
            }
            let number = "r := \"E\"\ntry {\n    v := MCodeH(123, \"h==h\")\n    r := \"no throw\"\n} catch e {\n    r := e.Message \"|\" e.What \"|\" e.Extra\n}\nFileAppend, %r%, *\n";
            let (report, _) = run(number, dialect);
            assert!(report.ok, "the h1 did not catch the refusal of 123: {:?}", report.error);
            assert_eq!(report.output, ["-4|DynaCall|"], "the h1 threw the wrong shape for 123");
        } else {
            // A pair that is not two digits is the error of the NumPut.
            let zzzz = "r := \"E\"\ntry {\n    v := MCodeH(\"ZZZZ\", \"h==h\")\n    r := \"no throw\"\n} catch as e {\n    r := e.Message \"|\" e.What \"|\" e.Extra\n}\nFileAppend(r, \"*\")\n";
            let (report, calls) = run(zzzz, dialect);
            assert!(report.ok, "the h2 did not catch ZZZZ: {:?}", report.error);
            assert_eq!(
                report.output,
                ["Invalid parameter(s).|NumPut|"],
                "the h2 threw the wrong shape for ZZZZ"
            );
            assert!(calls.is_empty(), "the h2 placed the code of ZZZZ all the same");

            // The empty text and the number are bodies the library reads.
            for code in ["", "123"] {
                let source = format!("v := MCodeH(\"{code}\", \"h==h\")\nFileAppend(IsObject(v), \"*\")\n");
                let (report, _) = run(&source, dialect);
                assert!(report.ok, "the h2 refused {code}: {:?}", report.error);
                assert_eq!(report.output, ["1"], "the h2 answered no object for {code}");
            }
        }
    }
}

/// `ComObjDll` answers the object the desktop makes of the dll, the
/// pointer of the interface when the script names one, and the empty text
/// when the desktop refuses: the page says that an error answers the empty
/// text.
///
/// The fork (`source/script_com.cpp:105-122`) asks for the interface only
/// when the third parameter is neither omitted nor empty, and then answers
/// the pointer of it as an integer, the way `ComObjCreate(CLSID, IID)`
/// does; the tree answered an object for it, which `ComObjValue` reads.
#[test]
fn comobjdll_answers_the_object_or_the_empty_text() {
    let v1 = r#"
x := ComObjDll(0x10000, "X.Y")
y := ComObjValue(x)
FileAppend, %y%, *
x := ComObjDll(0x10000, "X.Y", "{00000000-0000-0000-C000-000000000046}")
FileAppend, %x%, *
x := ComObjDll(0x10000, "X.Y", "")
y := ComObjValue(x)
FileAppend, %y%, *
x := ComObjDll(1, "X.Y")
FileAppend, [%x%], *
x := ComObjDll(0x10000, "No.Such")
FileAppend, [%x%], *
"#;
    let v2 = r#"
x := ComObjDll(0x10000, "X.Y")
FileAppend(ComObjValue(x), "*")
x := ComObjDll(0x10000, "X.Y", "{00000000-0000-0000-C000-000000000046}")
FileAppend(x, "*")
x := ComObjDll(0x10000, "X.Y", "")
FileAppend(ComObjValue(x), "*")
x := ComObjDll(1, "X.Y")
FileAppend("[" x "]", "*")
x := ComObjDll(0x10000, "No.Such")
FileAppend("[" x "]", "*")
"#;
    let without_v1 = "x := ComObjDll(0x10000, \"X.Y\")\nFileAppend, [%x%], *\n";
    let without_v2 = "x := ComObjDll(0x10000, \"X.Y\")\nFileAppend(\"[\" x \"]\", \"*\")\n";
    for (gate, dialect, source, without) in [
        (
            "h1",
            ahk::dialect::h1() as &'static dyn Dialect,
            v1,
            without_v1,
        ),
        (
            "h2",
            ahk::dialect::h2() as &'static dyn Dialect,
            v2,
            without_v2,
        ),
    ] {
        let mut fake = Fake {
            the_dll_serves: true,
            ..Fake::default()
        };
        let report = run_with(&mut fake, source, dialect);
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(
            report.output,
            ["4660", "4660", "4660", "[]", "[]"],
            "{gate} wrote; the variables are {:?}",
            report.variables
        );
        // A desktop that serves no dll answers the empty text: the
        // reason of the desktop is not thrown.
        let mut fake = Fake::default();
        let report = run_with(&mut fake, without, dialect);
        assert!(report.ok, "{gate} without the dll: {:?}", report.error);
        assert_eq!(report.output, ["[]"], "{gate} without the dll wrote");
    }
}

/// The load of the v1 refuses the call of a name that is not a function, and
/// the v1-H refuses it as well: measured on its binary, the page of the
/// `DynaCall` writes `TrueSleep := DynaCall("kernel32\Sleep","ui",100)` and
/// then `TrueSleep(1000)`, and the binary refuses that call at the load with
/// "Call to nonexistent function." -- at the top level and inside a function,
/// and before the list that is not closed. The fork has no exception for a
/// name that the script assigns: it looks the name up in the functions and
/// in the libraries, and refuses it (`source/script.cpp:11565-11582`).
///
/// A name of the `WinApi` is a function under the h1, and the v2-H calls the
/// value that the name holds.
#[test]
fn the_h1_load_refuses_the_call_of_a_name_that_the_script_assigns() {
    let h1 = ahk::dialect::h1();
    let v1 = ahk::dialect::v1();
    let assigned = "mul := 1\nx := mul(6, 7, 2) \" tail\"\n";
    for (gate, dialect) in [("h1", h1), ("v1", v1)] {
        assert_eq!(
            the_load_refusal(assigned, dialect).as_deref(),
            Some("Call to nonexistent function.\n     Specifically: mul(6, 7, 2) \" tail\""),
            "{gate} takes the call of the variable"
        );
    }
    let page = "TrueSleep := DynaCall(\"kernel32\\Sleep\", \"ui\", 100)\nTrueSleep(1000)\n";
    assert_eq!(
        the_load_refusal(page, h1).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: TrueSleep(1000)"),
        "the h1 takes the call of the page"
    );
    let before = "InFn() {\n    global mul\n    return mul(4, 5, 1)\n}\nmul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := InFn()\n";
    assert_eq!(
        the_load_refusal(before, h1).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: mul(4, 5, 1)"),
        "the h1 takes the call inside a function"
    );
    assert_eq!(
        the_load_refusal("x := NoSuchFn(1)\n", h1).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: NoSuchFn(1)")
    );
    assert_eq!(
        the_load_refusal("x := IsWindowVisible(0)\n", h1),
        None,
        "a name of the WinApi is a function under the h1"
    );
    assert_eq!(
        the_load_refusal("x := IsWindowVisible(0)\n", v1).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: IsWindowVisible(0)"),
        "the v1 alone has no WinApi"
    );
    // The name is refused before the list that is not closed: the binary
    // names the call as far as it was written.
    let unclosed = "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\nx := mul(6, 7, 2\n";
    assert_eq!(
        the_load_refusal(unclosed, h1).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: mul(6, 7, 2"),
        "the h1 takes the list that is not closed"
    );
    // The v2-H calls the value that the name holds.
    assert_eq!(
        the_load_refusal(page, ahk::dialect::h2()),
        None,
        "the h2 takes the call of the page"
    );
}

/// The refusals of the `#DllImport` at the load name the directive and
/// the word that is wrong.
///
/// The two gates refuse different shapes, and both were measured on the
/// binaries of the fork: the h1 reads pairs of a type and a default and
/// the last item as the type of the answer, and the h2 reads a definition
/// of the mini-language of `DynaCall` and refuses a name of `DllCall`, a
/// definition that holds a space and a directive with no item after the
/// target.
#[test]
fn the_dll_import_is_refused_with_the_reason() {
    for (gate, dialect) in the_gates() {
        let refusal = |source: &str| the_load_refusal(source, dialect);
        assert_eq!(
            refusal("#DllImport X\n").as_deref(),
            Some("#DllImport: the directive names a function and its target: #DllImport Name, DllFile\\Function, Type, Default, ..."),
            "{gate}"
        );
        assert_eq!(
            refusal("#DllImport , kernel32\\Sleep, Int\n").as_deref(),
            Some("#DllImport: the directive names a function and its target: #DllImport Name, DllFile\\Function, Type, Default, ..."),
            "{gate}: the name is no name"
        );
    }
    let h1 = ahk::dialect::h1();
    let refusal = |source: &str| the_load_refusal(source, h1);
    assert_eq!(
        refusal("#DllImport X, kernel32\\MulDiv, Intt, 1\n").as_deref(),
        Some("#DllImport: Intt is not a type of DllCall")
    );
    assert_eq!(
        refusal("#DllImport X, kernel32\\MulDiv, Int, 1, CDecl Str, 9\n").as_deref(),
        Some("#DllImport: CDecl Str is not a type of DllCall")
    );
    // The two letters of `i6` are the mini-language of a `DynaCall`, and
    // the reader of an item of the h1 reads one name or one letter.
    assert_eq!(
        refusal("#DllImport X, kernel32\\MulDiv, i6, 1\n").as_deref(),
        Some("#DllImport: i6 is not a type of DllCall")
    );
    // The count of the fork is the number of the commas and one more when
    // the rest does not begin with a number: `6, 0` reads `0` as the type
    // of the answer.
    assert_eq!(
        refusal("#DllImport X, kernel32\\MulDiv, 6, 0\n").as_deref(),
        Some("#DllImport: 0 is not a type of DllCall")
    );
    // A single item that is a number is a third parameter the fork asks
    // for, and an item that is empty where the answer is read is refused.
    assert!(refusal("#DllImport X, kernel32\\MulDiv, 6\n").is_some());
    assert_eq!(
        refusal("#DllImport X, kernel32\\MulDiv, i, 0,\n").as_deref(),
        Some("#DllImport: the item that names the type of the answer is empty")
    );
    for accepted in [
        "#DllImport X, kernel32\\MulDiv\n",
        "#DllImport X, kernel32\\MulDiv, Int\n",
        "#DllImport X, kernel32\\MulDiv, Int, 1, CDecl\n",
        "#DllImport X, kernel32\\MulDiv, Int, 1, CDecl Str*\n",
        "#DllImport X, %A_ScriptDir%\\my.dll\\F, Int\n",
        "#DllImport, SendMsg,user32\\SendMessage,PTR,0,UInt,0x999,PTR,111,PTR,222,PTR\n",
        "#DllImport X, kernel32\\MulDiv, i, 1, ui, 3, t, 1, ui\n",
        "#DllImport X, kernel32\\MulDiv, 6, 0, 7\n",
    ] {
        assert_eq!(refusal(accepted), None, "the h1: {accepted}");
    }
    let h2 = ahk::dialect::h2();
    let refusal = |source: &str| the_load_refusal(source, h2);
    // A name of `DllCall` is no definition of the mini-language, and a
    // definition that holds a space is refused the way the binary refuses
    // it (`Invalid arg type.`).
    assert!(refusal("#DllImport X, kernel32\\MulDiv, Int\n").is_some());
    assert!(refusal("#DllImport X, kernel32\\MulDiv, Int, 1\n").is_some());
    assert!(refusal("#DllImport X, kernel32\\MulDiv, i i\n").is_some());
    assert!(refusal("#DllImport X, kernel32\\MulDiv, q\n").is_some());
    // A directive with no item after the target is refused, and so is one
    // whose single item is a number (`Parameter #3 required`).
    assert!(refusal("#DllImport X, kernel32\\MulDiv\n").is_some());
    assert!(refusal("#DllImport X, kernel32\\MulDiv, 6\n").is_some());
    // A default that is no number for a parameter that takes one is
    // refused at the load.
    assert!(refusal("#DllImport X, kernel32\\MulDiv, i, abc\n").is_some());
    for accepted in [
        "#DllImport X, kernel32\\MulDiv, i\n",
        "#DllImport X, kernel32\\MulDiv, i6\n",
        "#DllImport X, kernel32\\MulDiv, ui=iii, 1, 3, 1\n",
        "#DllImport X, kernel32\\MulDiv, i==i\n",
        "#DllImport X, %A_ScriptDir%\\my.dll\\F, i\n",
    ] {
        assert_eq!(refusal(accepted), None, "the h2: {accepted}");
    }
}

/// The h1 reads the items after the target as pairs of a type and a
/// default, and the last item as the type of the answer when the count the
/// fork makes is odd.
///
/// Measured on the binary of the v1-H: the letters `i`, `ui`, `t` and `6`
/// are types, `i6` and `ui6` are refused, the type of the answer is the
/// one the last item names, a first item that is a number moves the
/// parity -- `6, 0, 7` reads one pair and leaves `7` out -- and a target
/// alone makes a function of no parameter.
#[test]
fn the_h1_reads_the_letters_of_the_types_and_the_answer() {
    let (report, calls) = run(
        "#DllImport Triple, kernel32\\MulDiv, i, 1, ui, 3, t, 1\n\
         FileAppend, % Triple(7), *\n\
         FileAppend, % Triple(7, 8), *\n\
         FileAppend, % Triple(7, 8, 2), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["21", "56", "28"]);
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(7, 3, 1)",
            "kernel32\\MulDiv(7, 8, 1)",
            "kernel32\\MulDiv(7, 8, 2)",
        ]
    );
    // The type of the answer is the last item: the machine is asked for a
    // `UInt` and for an `Int`. Measured on the binary of the v1-H, the
    // answer of `MulDiv(-7, 3, 1)` is `4294967275` with `ui` and `-21`
    // with `i`; the machine of the test hands the same number back for
    // both, so the type is what is pinned here.
    let (report, _, answers) = run_with_the_answers(
        "#DllImport Triple, kernel32\\MulDiv, i, 1, i, 3, i, 1, ui\n\
         FileAppend, % Triple(-7, 3), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(answers, ["UInt"]);
    let (report, _, answers) = run_with_the_answers(
        "#DllImport Triple, kernel32\\MulDiv, i, 1, i, 3, i, 1, i\n\
         FileAppend, % Triple(-7, 3), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(answers, ["Int"]);
    assert_eq!(report.output, ["-21"]);
    // A first item that is a number moves the parity: the count is two, so
    // the items are one pair of an `Int64` and its default, and the third
    // item is not read.
    let (report, calls) = run(
        "#DllImport Tick, kernel32\\GetTickCount, 6, 0, 7\nFileAppend, % Tick(), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1234"]);
    assert_eq!(calls, ["kernel32\\GetTickCount(0)"]);
    // A target alone makes a function of no parameter and of an `Int`.
    let (report, calls) = run(
        "#DllImport Tick, kernel32\\GetTickCount\nFileAppend, % Tick(), *\n",
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1234"]);
    assert_eq!(calls, ["kernel32\\GetTickCount()"]);
}

/// The h2 reads the first item after the target as the definition of the
/// mini-language of `DynaCall` and the items after it as the defaults.
///
/// Measured on the binary of the v2-H: `iii` is three parameters, `i=iii`
/// names the type of the answer before the equal sign, `ui=iii` answers a
/// `UInt`, `ii6` is three parameters out of `i`, `6` and `i`, a default
/// beyond the parameters is not read, and a parameter that has no default
/// takes zero.
#[test]
fn the_h2_reads_the_definition_and_the_defaults() {
    let (report, calls) = run(
        "#DllImport Triple, kernel32\\MulDiv, i=iii, 1, 3, 1\n\
         FileAppend(Triple(7), \"*\")\n\
         FileAppend(Triple(), \"*\")\n\
         FileAppend(Triple(, 8), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["21", "3", "8"]);
    assert_eq!(
        calls,
        [
            "kernel32\\MulDiv(7, 3, 1)",
            "kernel32\\MulDiv(1, 3, 1)",
            "kernel32\\MulDiv(1, 8, 1)",
        ]
    );
    // The type of the answer is the one before the equal sign. Measured on
    // the binary of the v2-H, `ui=iii` answers `4294967275` for
    // `MulDiv(-7, 3, 1)`; the machine of the test hands the same number
    // back for both types, so the type is what is pinned here.
    let (report, _, answers) = run_with_the_answers(
        "#DllImport Triple, kernel32\\MulDiv, ui=iii, 1, 3, 1\nFileAppend(Triple(-7, 3), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(answers, ["UInt"]);
    // `ii6` is three parameters: `i`, `6` and `i`.
    let (report, calls) = run(
        "#DllImport Triple, kernel32\\MulDiv, ii6, 1, 3, 1\nFileAppend(Triple(7), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["21"]);
    assert_eq!(calls, ["kernel32\\MulDiv(7, 3, 1)"]);
    // A default beyond the parameters is not read, and a parameter that
    // has none takes zero: `MulDiv(1, 0, 0)` is `-1`.
    let (report, calls) = run(
        "#DllImport Triple, kernel32\\MulDiv, iii, 1, 3, 1, 9\nFileAppend(Triple(), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["3"]);
    assert_eq!(calls, ["kernel32\\MulDiv(1, 3, 1)"]);
    let (report, calls) = run(
        "#DllImport Triple, kernel32\\MulDiv, iii, 1\nFileAppend(Triple(), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["-1"]);
    assert_eq!(calls, ["kernel32\\MulDiv(1, 0, 0)"]);
    // A first item that is a number is the definition, and the last item
    // is not read: `6, 0` is one `Int64` parameter.
    let (report, calls) = run(
        "#DllImport Tick, kernel32\\GetTickCount, 6, 0\nFileAppend(Tick(), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1234"]);
    assert_eq!(calls, ["kernel32\\GetTickCount(0)"]);
    // A definition of no parameter: `i=` names the `Int` of the answer
    // and no parameter. Measured on the binary of the v2-H, where
    // `GetTickCount` answers.
    let (report, calls) = run(
        "#DllImport Tick, kernel32\\GetTickCount, i=\nFileAppend(Tick(), \"*\")\n",
        ahk::dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["1234"]);
    assert_eq!(calls, ["kernel32\\GetTickCount()"]);
}

/// A name that is declared twice is refused the way the dialect refuses
/// a function that is declared twice.
#[test]
fn a_dll_import_twice_is_refused() {
    assert_eq!(
        the_load_refusal(
            "#DllImport X, kernel32\\MulDiv, Int\n#DllImport X, kernel32\\Sleep, Int\n",
            ahk::dialect::h1()
        )
        .as_deref(),
        Some("Duplicate function definition.\n     Specifically: X()")
    );
    assert_eq!(
        the_load_refusal(
            "#DllImport X, kernel32\\MulDiv, i\n#DllImport X, kernel32\\Sleep, i\n",
            ahk::dialect::h2()
        )
        .as_deref(),
        Some("This function declaration conflicts with an existing Func.\n     Specifically: X")
    );
}

/// The plain dialects do not have the names of the fork: the call of one
/// of them fails the way the call of a name that is nothing fails.
#[test]
fn the_plain_dialects_have_no_native_call_family() {
    assert_eq!(
        the_load_refusal("x := DynaCall(\"kernel32\\Sleep\", \"ui\", 100)\n", ahk::dialect::v1())
            .as_deref(),
        Some("Call to nonexistent function.\n     Specifically: DynaCall(\"kernel32\\Sleep\", \"ui\", 100)")
    );
    let (report, _) = run(
        "x := DynaCall(\"kernel32\\Sleep\", \"ui\", 100)\n",
        ahk::dialect::v2(),
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(
        the_load_refusal("x := IsWindowVisible(0)\n", ahk::dialect::v1()).as_deref(),
        Some("Call to nonexistent function.\n     Specifically: IsWindowVisible(0)")
    );
}

/// The script of the v1 reads the function of a `#DllImport` the way a
/// command is written, and a function of the script alone is not read
/// that way (measured on the binary of v1.1.37.02: `f , 3, 4` is "This
/// line does not contain a recognized action.").
#[test]
fn the_v1_reads_an_import_the_way_a_command_is_written() {
    let (report, calls) = run(
        r#"
#DllImport Triple, kernel32\MulDiv, Int, 1, Int, 3, Int, 1
Triple , 8
FileAppend, ran, *
"#,
        ahk::dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, ["ran"]);
    // The comma after the name makes the first parameter the empty one:
    // the function takes its default there, and 8 is its second argument.
    assert_eq!(calls, ["kernel32\\MulDiv(1, 8, 1)"]);
    let function = "f(a, b) {\n   return a + b\n}\nf , 3, 4\n";
    assert_eq!(
        the_load_refusal(function, ahk::dialect::v1()).as_deref(),
        Some("This line does not contain a recognized action.\n     Specifically: f , 3, 4"),
        "the plain v1 refuses the command form of a function"
    );
    assert!(
        the_load_refusal(function, ahk::dialect::h1()).is_some(),
        "the h1 refuses the command form of a function that is no import"
    );
}
