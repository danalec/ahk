//! The COM of the language, and the memory of the machine.
//!
//! The cases are the ones of the v2 that the binary of v2.0.33 answers:
//!
//! - the `ObjAddRef` and the `ObjRelease` count the references of a
//!   **pointer**, and the refusal of a pointer that is not one carries the
//!   name of the function that was called;
//! - the `StrGet` of the address of a text that the machine made reads the
//!   memory of the process, and not only the buffers that the script knows.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dll::{NativeFailure, NativeResult, NativeType};
use ahk::parse;
use ahk::runtime::{Report, Runtime, Value};
use std::time::Duration;

/// The address of the memory of the fake.
const AT: i64 = 0x20000;

/// A desktop that carries the COM of a machine, and the memory of it.
#[derive(Debug, Default)]
struct TheMachine {
    /// The count of the references of the pointer.
    references: u64,
    /// The bytes of the memory of the machine, at the address `AT`.
    memory: Vec<u8>,
}

impl Desktop for TheMachine {}

// The machine of this case is a machine of the COM and of the memory: the
// rest of the desktop answers the way of a desktop that does not carry the
// thing, and no case of this file asks for it.
impl Keyboard for TheMachine {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this machine has no keyboard.".to_string())
    }

    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this machine has no keyboard.".to_string())
    }
}

impl Pointer for TheMachine {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this machine has no pointer.".to_string())
    }
}

impl Screen for TheMachine {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _format: &str,
    ) -> Result<String, String> {
        Err("this machine has no screen.".to_string())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this machine has no screen.".to_string())
    }
}

impl Processes for TheMachine {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this machine has no processes.".to_string())
    }
}

impl Windows for TheMachine {}
impl WindowsRead for TheMachine {
}
impl WindowsChange for TheMachine {
}
impl Files for TheMachine {}
impl Timers for TheMachine {}
impl Hotkeys for TheMachine {}
impl Native for TheMachine {}
impl Sound for TheMachine {}
impl Machine for TheMachine {}
impl Dialogs for TheMachine {}
impl Network for TheMachine {}
impl Pictures for TheMachine {}

impl Com for TheMachine {
    fn com_pointer_is_counted(&mut self, _pointer: u64) -> Result<u64, String> {
        self.references += 1;
        Ok(self.references)
    }

    fn com_pointer_is_released(&mut self, _pointer: u64) -> Result<u64, String> {
        self.references = self.references.saturating_sub(1);
        Ok(self.references)
    }
}

/// The machine that answers that every call of the COM faults.
#[derive(Debug, Default)]
struct TheBrokenMachine {
    /// The machine of the case, and the code of the exception.
    inner: TheMachine,
}

impl Desktop for TheBrokenMachine {}
impl Keyboard for TheBrokenMachine {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this machine has no keyboard.".to_string())
    }

    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this machine has no keyboard.".to_string())
    }
}
impl Pointer for TheBrokenMachine {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this machine has no pointer.".to_string())
    }
}
impl Screen for TheBrokenMachine {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _format: &str,
    ) -> Result<String, String> {
        Err("this machine has no screen.".to_string())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this machine has no screen.".to_string())
    }
}
impl Processes for TheBrokenMachine {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this machine has no processes.".to_string())
    }
}
impl Windows for TheBrokenMachine {}
impl WindowsRead for TheBrokenMachine {
}
impl WindowsChange for TheBrokenMachine {
}
impl Files for TheBrokenMachine {}
impl Timers for TheBrokenMachine {}
impl Hotkeys for TheBrokenMachine {}
impl Native for TheBrokenMachine {}
impl Sound for TheBrokenMachine {}
impl Machine for TheBrokenMachine {}
impl Dialogs for TheBrokenMachine {}
impl Network for TheBrokenMachine {}
impl Pictures for TheBrokenMachine {}

impl Com for TheBrokenMachine {
    fn com_object_of_the_class(
        &mut self,
        _class: &str,
        _interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        // The object of the case: the call of its method is the one that
        // faults.
        Ok(ahk::desktop::ComObject {
            pointer: 0x30000,
            kind: 0,
        })
    }

    fn com_value_is_made(
        &mut self,
        _kind: i64,
        _value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        Ok(ahk::desktop::ComObject {
            pointer: 0x30000,
            kind: 0,
        })
    }

    fn com_object_is_queried(
        &mut self,
        object: &ahk::desktop::ComObject,
        _interface: &str,
    ) -> Result<ahk::desktop::ComObject, String> {
        Ok(*object)
    }

    fn com_method_is_called(
        &mut self,
        _object: &ahk::desktop::ComObject,
        _index: usize,
        _arguments: &mut [ahk::dll::NativeArg],
        _returns: NativeType,
        _failure_is_an_error: bool,
    ) -> Result<NativeResult, NativeFailure> {
        // The call faulted: the machine threw an exception.
        Err(NativeFailure::faulted(0xc0000005))
    }
}

impl Clipboard for TheBrokenMachine {
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        self.inner.read_memory(address, size)
    }
}

impl Clipboard for TheMachine {
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        // The read of an address that is not there is a reason, and not a
        // crash: the same is the way of the machine.
        if address < AT || address >= AT + self.memory.len() as i64 {
            return Err("the address is not readable.".to_string());
        }
        let start = (address - AT) as usize;
        let end = (start + size.max(0) as usize).min(self.memory.len());
        Ok(self.memory[start..end].to_vec())
    }
}

/// Run a script against the machine of the case and answer with its report.
fn run(source: &str, machine: &mut TheMachine) -> Report {
    let statements = parse(source).expect("parses");
    Runtime::new(machine, Duration::from_secs(10)).run(&statements)
}

/// The value of a variable, as the script left it.
fn value_of(report: &Report, name: &str) -> Value {
    report
        .variables
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("{name} has no value"))
}

/// The value of a variable, as a whole number.
fn int_of(report: &Report, name: &str) -> i64 {
    match value_of(report, name) {
        Value::Int(number) => number,
        other => panic!("{name} is {other:?} and not a whole number"),
    }
}

/// The message of the failure, when the script failed.
fn failure_of(report: &Report) -> String {
    assert!(!report.ok, "the script was expected to fail");
    report.error.clone().expect("the failure has a message")
}

#[test]
fn the_release_of_a_pointer_answers_the_count_of_the_references() {
    // Measured on the binary of v2.0.33: the `ObjRelease` of a pointer
    // answers the new count of the references of the object that the pointer
    // names.
    let mut machine = TheMachine {
        references: 1,
        ..Default::default()
    };
    let report = run("a := ObjRelease(0x30000)", &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 0);
}

#[test]
fn the_add_of_a_reference_of_a_pointer_answers_the_count_of_them() {
    // Measured on the binary of v2.0.33: the `ObjAddRef` of a pointer
    // answers the new count of the references.
    let mut machine = TheMachine {
        references: 1,
        ..Default::default()
    };
    let report = run("a := ObjAddRef(0x30000)", &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 2);
}

#[test]
fn the_release_of_a_pointer_that_is_not_one_is_refused_with_its_own_name() {
    // Measured on the binary of v2.0.33: the refusal of the `ObjRelease`
    // carries the name of the `ObjRelease`, and not the name of another
    // function: "Parameter #1 of ObjRelease is invalid.".
    let mut machine = TheMachine::default();
    let report = run("a := ObjRelease(0)", &mut machine);
    assert_eq!(failure_of(&report), "Parameter #1 of ObjRelease is invalid.");
}

#[test]
fn the_release_of_a_pointer_of_the_null_page_is_refused() {
    // Measured on the binary of v2.0.33: a pointer below the first 64 KiB of
    // the address space of the machine is refused before the call.
    let mut machine = TheMachine::default();
    let report = run("a := ObjRelease(100)", &mut machine);
    assert_eq!(failure_of(&report), "Parameter #1 of ObjRelease is invalid.");
}

#[test]
fn the_release_of_a_text_is_refused() {
    // Measured on the binary of v2.0.33: the parameter is a number, and a
    // text is not one.
    let mut machine = TheMachine::default();
    let report = run("a := ObjRelease(\"x\")", &mut machine);
    assert_eq!(failure_of(&report), "Parameter #1 of ObjRelease is invalid.");
}

#[test]
fn the_add_of_a_reference_of_a_value_of_a_script_is_refused() {
    // Measured on the binary of v2.0.33: the parameter is a pointer, and an
    // object of a script is not one.
    let mut machine = TheMachine::default();
    let report = run(
        "class Box {\n}\nb := Box()\na := ObjAddRef(b)",
        &mut machine,
    );
    assert_eq!(failure_of(&report), "Parameter #1 of ObjAddRef is invalid.");
}

#[test]
fn the_text_of_the_machine_is_read_at_an_address() {
    // Measured on the binary of v2.0.33: the `StrGet` of the address of a
    // text that the machine made answers the text -- the address is one that
    // the script never made.
    let mut bytes: Vec<u8> = Vec::new();
    for unit in "Hello".encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    let mut machine = TheMachine {
        memory: bytes,
        ..Default::default()
    };
    let report = run("a := StrGet(0x20000, \"UTF-16\")", &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Hello".into()));
}

#[test]
fn the_text_of_the_machine_is_read_with_a_length() {
    // Measured on the binary of v2.0.33: the length is a count of the
    // characters of the text, and the answer stops there.
    let mut bytes: Vec<u8> = Vec::new();
    for unit in "Hello".encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    let mut machine = TheMachine {
        memory: bytes,
        ..Default::default()
    };
    let report = run("a := StrGet(0x20000, 2, \"UTF-16\")", &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("He".into()));
}

#[test]
fn the_text_at_an_address_that_names_nothing_is_the_empty_text() {
    // Measured on the binary of v2.0.19: the `StrGet` of an address that
    // names no buffer and no text is the empty text, and not a failure.
    let mut machine = TheMachine::default();
    let report = run("a := StrGet(0x90000)", &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
}

#[test]
fn a_call_that_faults_is_a_failure_that_the_script_takes() {
    // Measured on the binary of v2.0.33: the `ComCall` of a method that
    // writes to an address that is not there is refused with "An exception
    // was thrown.", the code of the access violation goes in the `Extra` of
    // the failure ("0xc0000005"), and the script takes the refusal in a
    // `try`.
    let mut machine = TheBrokenMachine::default();
    let statements = parse(
        "try {\n  installed := ComObject(\"{0B124F8F-91F0-11D1-B8B5-006008059382}\", \
         \"{1BC752E1-9046-11D1-B8B3-006008059382}\")\n  app := 0\n  fetched := 0\n  \
         ComCall(3, installed, \"UInt\", 1, \"Ptr*\", &app, \"UInt*\", &fetched)\n\
         \n} catch as err {\n  message := err.Message\n  extra := err.Extra\n  what := err.What\n}",
    )
    .expect("parses");
    let report = Runtime::new(&mut machine, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "message"), Value::Text("An exception was thrown.".into()));
    assert_eq!(value_of(&report, "extra"), Value::Text("0xc0000005".into()));
    assert_eq!(value_of(&report, "what"), Value::Text("ComCall".into()));
}


/// The number at an address of the memory of the machine is read.
///
/// Measured on the binary of v2.0.33: the `NumGet` of an address reads the
/// number that is there, and the tree reads the memory of the process
/// itself -- the address is one that the script never made.
#[test]
fn the_number_at_an_address_of_the_machine_is_read() {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&7u32.to_le_bytes());
    bytes.extend_from_slice(&9u32.to_le_bytes());
    let mut machine = TheMachine {
        memory: bytes,
        ..Default::default()
    };
    let report = run(
        "a := NumGet(0x20000, 0, \"UInt\")\nb := NumGet(0x20000, 4, \"UInt\")",
        &mut machine,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 7);
    assert_eq!(int_of(&report, "b"), 9);
}