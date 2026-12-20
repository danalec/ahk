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

    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        let pointer = match (kind, value) {
            (11, ahk::desktop::ComValue::Number(n)) => (n as i64 as u16) as u64,
            (_, ahk::desktop::ComValue::Number(n)) => n as i64 as u64,
            _ => 0,
        };
        Ok(ahk::desktop::ComObject { pointer, kind })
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
        Value::Text(text) => text
            .as_str()
            .parse()
            .unwrap_or_else(|_| panic!("{name} is {text:?} and not a whole number")),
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

#[test]
fn com_obj_array_returned_by_com_member_has_official_v2_shape() {
    use ahk::desktop::{ComAnswer, ComObject, ComValue, MemberWhat};

    #[derive(Default)]
    struct DictMachine;
    impl Desktop for DictMachine {}
    impl Keyboard for DictMachine {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Err("no keyboard".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Err("no keyboard".into())
        }
    }
    impl Pointer for DictMachine {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Err("no pointer".into())
        }
    }
    impl Screen for DictMachine {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Err("no screen".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Err("no screen".into())
        }
    }
    impl Processes for DictMachine {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Err("no processes".into())
        }
    }
    impl Windows for DictMachine {}
    impl WindowsRead for DictMachine {}
    impl WindowsChange for DictMachine {}
    impl Files for DictMachine {}
    impl Timers for DictMachine {}
    impl Hotkeys for DictMachine {}
    impl Native for DictMachine {}
    impl Sound for DictMachine {}
    impl Machine for DictMachine {}
    impl Dialogs for DictMachine {}
    impl Network for DictMachine {}
    impl Pictures for DictMachine {}
    impl Clipboard for DictMachine {}
    impl Com for DictMachine {
        fn com_object_of_the_class(
            &mut self,
            _class: &str,
            _interface: Option<&str>,
        ) -> Result<ComObject, String> {
            Ok(ComObject {
                pointer: 0x1000,
                kind: 9,
            })
        }
        fn com_member(
            &mut self,
            _object: &ComObject,
            _what: MemberWhat,
            name: &str,
            _arguments: &[ComValue],
        ) -> Result<ComAnswer, String> {
            match name.to_ascii_lowercase().as_str() {
                "keys" => Ok(ComAnswer::Array {
                    kind: 0x200C,
                    pointer: 0x40000,
                    dims: vec![(0, 2)],
                    items: vec![
                        ComAnswer::Text("one".into()),
                        ComAnswer::Text("two".into()),
                    ],
                }),
                "items" => Ok(ComAnswer::Array {
                    kind: 0x200C,
                    pointer: 0x40008,
                    dims: vec![(0, 2)],
                    items: vec![ComAnswer::Number(1.0), ComAnswer::Text("zwei".into())],
                }),
                _ => Err(format!("unknown member {name}")),
            }
        }
    }

    let mut machine = DictMachine;
    let source = r#"
d := ComObject("Scripting.Dictionary")
ks := d.Keys()
ks_prop := d.Keys
its := d.Items()
t := Type(ks)
is_arr := ks is ComObjArray
is_cv := ks is ComValue
vt := ComObjType(ks)
val := ComObjValue(ks)
ptr := ks.Ptr
flags := ComObjFlags(ks)
lo := ks.MinIndex()
hi := ks.MaxIndex()
k0 := ks[0]
k1 := ks[1]
kp0 := ks_prop[0]
ks[1] := "dos"
k1_after := ks[1]
cloned := ks.Clone()
cloned[0] := "uno"
orig0 := ks[0]
clone0 := cloned[0]
joined := ""
for k in ks {
    joined .= k ","
}
pairs := ""
for i, v in its {
    pairs .= i ":" v ","
}
"#;
    let statements = parse(source).expect("parses");
    let report = Runtime::new(&mut machine, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "t"), Value::Text("ComObjArray".into()));
    assert_eq!(int_of(&report, "is_arr"), 1);
    assert_eq!(int_of(&report, "is_cv"), 1);
    assert_eq!(int_of(&report, "vt"), 0x200C);
    assert_eq!(int_of(&report, "val"), 0x40000);
    assert_eq!(int_of(&report, "ptr"), 0x40000);
    assert_eq!(int_of(&report, "flags"), 1);
    assert_eq!(int_of(&report, "lo"), 0);
    assert_eq!(int_of(&report, "hi"), 1);
    assert_eq!(value_of(&report, "k0"), Value::Text("one".into()));
    assert_eq!(value_of(&report, "k1"), Value::Text("two".into()));
    assert_eq!(value_of(&report, "kp0"), Value::Text("one".into()));
    assert_eq!(value_of(&report, "k1_after"), Value::Text("dos".into()));
    assert_eq!(value_of(&report, "orig0"), Value::Text("one".into()));
    assert_eq!(value_of(&report, "clone0"), Value::Text("uno".into()));
    assert_eq!(value_of(&report, "joined"), Value::Text("one,dos,".into()));
    // Official v2.0.33: 2-var ComObjArray enumeration yields (index, value).
    assert_eq!(
        value_of(&report, "pairs"),
        Value::Text("0:1,1:zwei,".into())
    );
}

#[test]
fn com_obj_array_constructor_supports_1d_and_2d_in_v2_and_v1() {
    let mut machine = TheMachine::default();
    let v2_source = r#"
a := ComObjArray(12, 3)
ta := Type(a)
vta := ComObjType(a)
a[0] := "x"
a[2] := 99
enum_a := ""
for i, v in a {
    enum_a .= i ":" v ";"
}
m := ComObjArray(3, 2, 3)
vtm := ComObjType(m)
d1lo := m.MinIndex(1)
d1hi := m.MaxIndex(1)
d2lo := m.MinIndex(2)
d2hi := m.MaxIndex(2)
m[1, 2] := 42
m12 := m[1, 2]
m00 := m[0, 0]
empty_arr := ComObjArray(12, 0)
empty_hi := empty_arr.MaxIndex()
"#;
    let report = run(v2_source, &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "ta"), Value::Text("ComObjArray".into()));
    assert_eq!(int_of(&report, "vta"), 0x200C);
    // Official v2.0.33: 2-var ComObjArray enumeration yields (index, value).
    assert_eq!(
        value_of(&report, "enum_a"),
        Value::Text("0:x;1:;2:99;".into())
    );
    assert_eq!(int_of(&report, "vtm"), 0x2003);
    assert_eq!(int_of(&report, "d1lo"), 0);
    assert_eq!(int_of(&report, "d1hi"), 1);
    assert_eq!(int_of(&report, "d2lo"), 0);
    assert_eq!(int_of(&report, "d2hi"), 2);
    assert_eq!(int_of(&report, "m12"), 42);
    assert_eq!(int_of(&report, "m00"), 0);
    assert_eq!(int_of(&report, "empty_hi"), -1);

    // v1 ComObjArray with 2D indexing (must NOT be turned into nested v1 chaining).
    let v1_source = "a := ComObjArray(12, 2, 2)\na[1, 0] := \"hi\"\nr := a[1, 0]\nhi := a.MaxIndex(2)\n";
    let statements = ahk::parse_with(v1_source, ahk::dialect::v1()).expect("parses v1");
    let v1_report = Runtime::new(&mut machine, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&statements);
    assert!(v1_report.ok, "{:?}", v1_report.error);
    assert_eq!(value_of(&v1_report, "r"), Value::Text("hi".into()));
    assert_eq!(int_of(&v1_report, "hi"), 1);
}

#[test]
fn obj_ptr_add_ref_release_and_from_ptr_round_trip() {
    let mut machine = TheMachine::default();
    let source = r#"
o := {a: 1}
p1 := ObjPtr(o)
ge64k := (p1 >= 65536)
c1 := ObjAddRef(p1)
c2 := ObjAddRef(p1)
r1 := ObjRelease(p1)
r2 := ObjRelease(p1)
p2 := ObjPtrAddRef(o)
same := (p1 == p2)
ra := ObjRelease(p2)
from1 := (ObjFromPtr(p1) == o)
from2 := (ObjFromPtrAddRef(p1) == o)
try {
    ObjFromPtr(0)
} catch Any as e {
    zerr := e.__Class
}
try {
    ObjFromPtrAddRef(0)
} catch Any as e {
    zaerr := e.__Class
}
"#;
    let report = run(source, &mut machine);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "ge64k"), 1);
    assert_eq!(int_of(&report, "c1"), 2);
    assert_eq!(int_of(&report, "c2"), 3);
    assert_eq!(int_of(&report, "r1"), 2);
    assert_eq!(int_of(&report, "r2"), 1);
    assert_eq!(int_of(&report, "same"), 1);
    assert_eq!(int_of(&report, "ra"), 1);
    assert_eq!(int_of(&report, "from1"), 1);
    assert_eq!(int_of(&report, "from2"), 1);
    assert_eq!(value_of(&report, "zerr"), Value::Text("ValueError".into()));
    assert_eq!(value_of(&report, "zaerr"), Value::Text("ValueError".into()));
}

#[test]
fn v1_com_enum_and_unquoted_numeric_arguments() {
    use ahk::desktop::{ComAnswer, ComObject, ComValue, MemberWhat};

    struct V1ComMachine {
        seen_calls: Vec<(String, Vec<ComValue>)>,
    }
    impl Desktop for V1ComMachine {}
    impl Keyboard for V1ComMachine {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Err("no keyboard".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Err("no keyboard".into())
        }
    }
    impl Pointer for V1ComMachine {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Err("no pointer".into())
        }
    }
    impl Screen for V1ComMachine {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Err("no screen".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Err("no screen".into())
        }
    }
    impl Processes for V1ComMachine {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Err("no processes".into())
        }
    }
    impl Windows for V1ComMachine {}
    impl WindowsRead for V1ComMachine {}
    impl WindowsChange for V1ComMachine {}
    impl Files for V1ComMachine {}
    impl Timers for V1ComMachine {}
    impl Hotkeys for V1ComMachine {}
    impl Native for V1ComMachine {}
    impl Sound for V1ComMachine {}
    impl Machine for V1ComMachine {}
    impl Dialogs for V1ComMachine {}
    impl Network for V1ComMachine {}
    impl Pictures for V1ComMachine {}
    impl Clipboard for V1ComMachine {}
    impl Com for V1ComMachine {
        fn com_object_of_the_class(
            &mut self,
            _class: &str,
            _interface: Option<&str>,
        ) -> Result<ComObject, String> {
            Ok(ComObject {
                pointer: 0x2000,
                kind: 9,
            })
        }
        fn com_enum_items(
            &mut self,
            _object: &ComObject,
        ) -> Result<Option<Vec<(ComAnswer, i64)>>, String> {
            Ok(Some(vec![
                (ComAnswer::Text("first".into()), 8),
                (ComAnswer::Text("second".into()), 8),
            ]))
        }
        fn com_member(
            &mut self,
            _object: &ComObject,
            _what: MemberWhat,
            name: &str,
            arguments: &[ComValue],
        ) -> Result<ComAnswer, String> {
            self.seen_calls
                .push((name.to_string(), arguments.to_vec()));
            Ok(ComAnswer::Text("sheet1".into()))
        }
    }

    let mut machine = V1ComMachine {
        seen_calls: Vec::new(),
    };
    let source = concat!(
        "wb := ComObjCreate(\"Excel.Application\")\n",
        "s1 := wb.Worksheets(1)\n",
        "s2 := wb.Worksheets(\"1\")\n",
        "one := \"\"\n",
        "for item in wb\n",
        "    one .= item . \",\"\n",
        "two := \"\"\n",
        "for item, vt in wb\n",
        "    two .= item . \":\" . vt . \",\"\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v1()).expect("parses v1");
    let report = Runtime::new(&mut machine, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "one"), Value::Text("first,second,".into()));
    assert_eq!(
        value_of(&report, "two"),
        Value::Text("first:8,second:8,".into())
    );
    assert_eq!(machine.seen_calls.len(), 2);
    assert_eq!(machine.seen_calls[0].0, "Worksheets");
    assert_eq!(machine.seen_calls[0].1, vec![ComValue::Number(1.0)]);
    assert_eq!(machine.seen_calls[1].0, "Worksheets");
    assert_eq!(machine.seen_calls[1].1, vec![ComValue::Text("1".into())]);
}

/// Measured live on `v1 1.1.37.02` and `v2 2.0.33`:
/// `ComObjValue` sign-extends `VT_BOOL` (`0xB`) as `VARIANT_BOOL` (`-1:1:0`) in `v1`/`h1`,
/// while `v2`/`v2.1` expose the raw unsigned 16-bit value (`65535:0`).
#[test]
fn com_obj_value_vt_bool_signed_in_v1_unsigned_in_v2() {
    let mut machine = TheMachine::default();
    let v2_report = run(
        "v1 := ComValue(0xB, -1)\nv2 := ComValue(0xB, 0)\nr := ComObjType(v1) \":\" ComObjValue(v1) \"|\" ComObjType(v2) \":\" ComObjValue(v2)\n",
        &mut machine,
    );
    assert!(v2_report.ok, "v2: {:?}", v2_report.error);
    assert_eq!(value_of(&v2_report, "r"), Value::Text("11:65535|11:0".into()));

    let v1_stmts = ahk::parse_with(
        "#NoEnv\nv1 := ComObject(0xB, -1)\nv2 := ComObject(0xB, 1)\nv3 := ComObject(0xB, 0)\nr := ComObjValue(v1) \":\" ComObjValue(v2) \":\" ComObjValue(v3)\n",
        ahk::dialect::v1(),
    )
    .expect("parses v1");
    let v1_report = Runtime::new(&mut machine, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&v1_stmts);
    assert!(v1_report.ok, "v1: {:?}", v1_report.error);
    assert_eq!(value_of(&v1_report, "r"), Value::Text("-1:1:0".into()));
}