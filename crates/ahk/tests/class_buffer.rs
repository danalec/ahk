//! The `Buffer` class, against a fake desktop.
//!
//! A buffer is the one class that does not touch the machine: the
//! desktop is here because `Desktop` is the sum of the capabilities,
//! and the runtime drives one.
//!
//! v2.0.19 gives a buffer a size, an address and a constructor, and
//! nothing else. The reads and the writes of bytes belong to the file,
//! which reads into a buffer and writes out of one. Measured on the
//! binary of v2.0.19, with `HasProp` and `HasMethod`.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::parse;
use ahk::runtime::{Report, Runtime, Value};
use std::time::Duration;

/// A desktop that answers nothing: a buffer does not ask it anything.
#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {}

impl Clipboard for Fake {}

impl Timers for Fake {}

impl Hotkeys for Fake {}

impl Windows for Fake {}
impl WindowsRead for Fake {
}
impl WindowsChange for Fake {
}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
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
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Native for Fake {}
impl Com for Fake {}

/// Run a script and answer the report of it.
fn run(source: &str) -> Report {
    let mut desktop = Fake;
    let statements = parse(source).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements)
}

#[test]
fn a_buffer_is_as_big_as_it_was_asked_for() {
    let report = run("b := Buffer(4)\nMsgBox \"%b.Size%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4"]);
}

#[test]
fn a_buffer_has_an_address() {
    let report = run("b := Buffer(4)\naddress := b.Ptr");
    assert!(report.ok, "{:?}", report.error);
    match report.variables.get("address") {
        Some(Value::Int(number)) => assert!(*number > 0, "the address is {number}"),
        other => panic!("the address is {other:?}"),
    }
}

#[test]
fn a_buffer_may_be_made_again_by_its_constructor() {
    let report = run("b := Buffer(2)\nb.__New(3)\nMsgBox \"%b.Size%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn a_buffer_of_a_negative_size_fails() {
    // Measured on the binary of v2.0.19: `Buffer(-1)`
    // answers "Invalid value.", of the class `ValueError`, and the
    // constructor is named in the `What`.
    let report = run(
        "try {\n    b := Buffer(-1)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Invalid value. | Buffer.Prototype.__New | "]
    );
}

#[test]
fn a_buffer_may_be_made_of_another_size() {
    let report = run("b := Buffer(2)\nb.Size := 4\nMsgBox \"%b.Size%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4"]);
}

#[test]
fn a_buffer_has_no_position() {
    // v2.0.19 does not give a buffer one: the position was never there.
    let report = run("b := Buffer(4)\nposition := b.Pos");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Buffer\" has no property named \"Pos\".")
    );
}

#[test]
fn a_buffer_does_not_read_bytes() {
    // The reads and the writes belong to the file, which reads into a
    // buffer and writes out of one.
    let report = run("b := Buffer(4)\nb.ReadUChar()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Buffer\" has no method named \"ReadUChar\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_buffer_has_no_item() {
    let report = run("b := Buffer(2)\nbyte := b[1]");
    assert!(!report.ok);
    // The buffer of v2 has no item either: the name of the item is the
    // name of the property that carries it.
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Buffer\" has no property named \"__Item\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn the_fill_of_a_buffer_is_the_byte_of_the_number() {
    // Measured on the binary of v2.0.19: a number that is
    // not a byte is not refused, and the byte of it is the fill.
    let report = run("b := Buffer(3, 0x414243)\nMsgBox b.Size \" \" NumGet(b, 0, \"UChar\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3 67"]);
}

#[test]
fn a_buffer_has_the_methods_of_the_base_object() {
    let report = run(
        "b := Buffer(4)\nmethod := b.HasMethod(\"ReadUChar\")\nprop := b.HasProp(\"Size\")\nbase := b.HasBase(Object.Prototype)\nMsgBox \"%method% %prop% %base%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    // The buffer has no method of its own but the constructor, so the
    // read is not one of them.
    assert_eq!(report.output, vec!["0 1 1"]);
}

#[test]
fn the_inside_of_a_buffer_is_not_a_property_of_it() {
    let report = run(
        "b := Buffer(4)\ncount := ObjOwnPropCount(b)\ninside := b.HasOwnProp(\"buffer state\")\nMsgBox \"%count% %inside%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0 0"]);
}

#[test]
fn a_buffer_may_have_a_property_of_its_own() {
    let report = run(
        "b := Buffer(4)\nb.DefineProp(\"x\", {Value: 1})\nvalue := b.x\ngone := b.DeleteProp(\"x\")\nMsgBox \"%value% %gone%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 1"]);
}

// -- the numbers --------------------------------------------------------------

#[test]
fn a_number_goes_into_a_buffer_and_comes_back() {
    let report = run(
        "b := Buffer(8)\nNumPut(\"Int\", 42, b)\nvalue := NumGet(b, \"Int\")\nMsgBox \"%value%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42"]);
}

#[test]
fn every_type_of_a_number_is_a_number() {
    let report = run("b := Buffer(64)\n\
         NumPut(\"UInt\", 4294967295, b, 0)\n\
         NumPut(\"Int\", -2, b, 4)\n\
         NumPut(\"Int64\", -3, b, 8)\n\
         NumPut(\"Short\", -4, b, 16)\n\
         NumPut(\"UShort\", 65535, b, 18)\n\
         NumPut(\"Char\", -5, b, 20)\n\
         NumPut(\"UChar\", 255, b, 21)\n\
         NumPut(\"Float\", 1.5, b, 22)\n\
         NumPut(\"Double\", 2.25, b, 26)\n\
         u := NumGet(b, 0, \"UInt\")\n\
         i := NumGet(b, 4, \"Int\")\n\
         i64 := NumGet(b, 8, \"Int64\")\n\
         s := NumGet(b, 16, \"Short\")\n\
         us := NumGet(b, 18, \"UShort\")\n\
         c := NumGet(b, 20, \"Char\")\n\
         uc := NumGet(b, 21, \"UChar\")\n\
         f := NumGet(b, 22, \"Float\")\n\
         d := NumGet(b, 26, \"Double\")\n\
         MsgBox \"%u% %i% %i64% %s% %us% %c% %uc% %f% %d%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["4294967295 -2 -3 -4 65535 -5 255 1.5 2.25"]
    );
}

#[test]
fn a_pointer_is_a_number_of_the_size_of_a_pointer() {
    let report = run(
        "b := Buffer(16)\nNumPut(\"Ptr\", 1234, b, 0)\nNumPut(\"UPtr\", 4321, b, 8)\n\
         first := NumGet(b, 0, \"Ptr\")\nsecond := NumGet(b, 8, \"UPtr\")\nMsgBox \"%first% %second%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1234 4321"]);
}

#[test]
fn a_number_is_at_the_offset_it_is_written_at() {
    let report = run(
        "b := Buffer(8)\nNumPut(\"Int\", 42, b, 4)\nvalue := NumGet(b, 4, \"Int\")\n\
         empty := NumGet(b, 0, \"Int\")\nMsgBox \"%value% %empty%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42 0"]);
}

#[test]
fn a_write_takes_several_numbers() {
    let report = run("b := Buffer(8)\nNumPut(\"Int\", 1, \"Short\", 2, b)\n\
         first := NumGet(b, 0, \"Int\")\nsecond := NumGet(b, 4, \"Short\")\nMsgBox \"%first% %second%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 2"]);
}

#[test]
fn a_write_answers_the_address_to_the_right_of_the_last_number() {
    let report = run("b := Buffer(8)\naddress := NumPut(\"Int\", 42, b)\nright := address - b.Ptr");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("right"), Some(&Value::Int(4)));
}

#[test]
fn a_number_that_does_not_fit_in_the_buffer_fails() {
    let report = run("b := Buffer(2)\nNumPut(\"Int\", 42, b)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("the bytes do not fit in the buffer.")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_number_that_is_not_in_the_buffer_fails() {
    let report = run("b := Buffer(2)\nNumGet(b, 0, \"Int\")");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("the bytes do not fit in the buffer.")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_number_is_not_read_from_the_memory_of_an_address_that_the_desktop_cannot_read() {
    // The tree reads the memory of the process itself, the way the official
    // does, and the desktop that cannot read it says so.
    let report = run("NumGet(1234, \"Int\")");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop cannot read the memory of the process")
    );
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn a_number_is_not_written_to_the_null_page_of_the_machine() {
    // Measured on the binary of v2.0.33: an address in the null page (the
    // first 64 KiB, which the system reserves) is invalid, and the refusal
    // of it is the generic one.
    let report = run("NumPut(\"Int\", 42, 1234)");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Invalid parameter(s)."));
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn a_number_is_not_written_to_the_memory_of_an_address() {
    // The tree writes the memory of the buffers of the script, and not the
    // memory of the machine: the address of a buffer is the address of the
    // memory of it, and the tree finds the buffer by it.
    let report = run("NumPut(\"Int\", 42, 0x7fff0000)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "this runtime does not write to the memory of an address: the target of a number is a buffer."
        )
    );
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn a_number_is_not_read_from_a_value_that_is_not_a_buffer() {
    let report = run("a := Array()\nNumGet(a, \"Int\")");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("this value is not a buffer."));
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_type_that_is_not_a_type_of_a_number_fails() {
    // Measured on the binary of v2.0.33: the type of a number that the v2
    // does not know is refused with "Invalid parameter(s).".
    let report = run("b := Buffer(4)\nNumGet(b, \"Word\")");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Invalid parameter(s)."));
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn the_type_of_a_number_that_is_a_uint64_is_known() {
    // Measured on the binary of v2.0.33: the "UInt64" is one of the types
    // of a number, and the `NumGet` of it reads the eight bytes.
    let report = run("b := Buffer(8)\nNumPut(\"UInt64\", 42, b)\na := NumGet(b, 0, \"UInt64\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("a").map(|value| value.to_text()),
        Some("42".to_string())
    );
}

#[test]
fn the_type_of_a_number_may_carry_the_mark_of_the_address() {
    // Measured on the binary of v2.0.33: the "UInt*" is one of the types of
    // a number, and the number that is read is the one of the type without
    // the mark: the "UInt*" reads the four bytes and the "Ptr*" the eight.
    let report = run(concat!(
        "b := Buffer(16)\n",
        "NumPut(\"Int64\", 0x1122334455667788, b)\n",
        "four := NumGet(b, 0, \"UInt*\")\n",
        "eight := NumGet(b, 0, \"Ptr*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("four").map(|value| value.to_text()),
        Some("1432778632".to_string())
    );
    assert_eq!(
        report.variables.get("eight").map(|value| value.to_text()),
        Some("1234605616436508552".to_string())
    );
}

#[test]
fn a_number_that_is_not_a_number_fails() {
    let report = run("b := Buffer(4)\nNumPut(\"Int\", \"word\", b)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #2 of NumPut requires a Number, but received a String.")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn num_get_wants_a_source_and_a_type() {
    // The v2 checks the arity of a built-in at the load.
    let error = parse("b := Buffer(4)\nNumGet(b)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: NumGet"
    );
    assert_eq!(error.line, 2);
}

#[test]
fn num_put_wants_a_type_a_number_and_a_target() {
    // The v2 checks the arity of a built-in at the load.
    let error = parse("NumPut(\"Int\", 42)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: NumPut"
    );
    assert_eq!(error.line, 1);
}

#[test]
fn the_number_of_the_arguments_of_the_constructor_of_a_buffer_is_checked() {
    // Measured on the binary of v2.0.19: the call is in the
    // `What` of the error, and the constructor is in the `Extra`.
    let report = run(
        "try {\n    x := Buffer(1, 2, 3)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Too many parameters passed to function. | Buffer.Call | Buffer.Prototype.__New"]
    );
}

#[test]
fn the_size_of_a_buffer_is_a_number() {
    let report = run(
        "try {\n    x := Buffer(\"x\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Parameter #1 of Buffer.Prototype.__New requires a Number, but received a String. | Buffer.Prototype.__New | x"
        ]
    );
}

#[test]
fn the_ptr_of_a_buffer_may_not_be_written() {
    // Measured on the binary of v2.0.19: the pointer of a
    // buffer is a property that may not be written, and the write of it is
    // refused with "Property is read-only.", the name of the property is in
    // the Extra, and the What is empty.
    let report = run(
        "try {\n    b := Buffer(8)\n    b.Ptr := 1\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Property is read-only. |  | Ptr"]);
}

#[test]
fn the_size_of_a_buffer_may_be_written() {
    // Measured on the binary of v2.0.19: the size of a buffer
    // is a property that may be written, and the write of it changes it.
    let report = run("b := Buffer(8)\nb.Size := 4\nMsgBox b.Size");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4"]);
}

#[test]
fn num_put_accepts_hex_numeric_strings() {
    let report = run(concat!(
        "b := Buffer(8)\n",
        "NumPut(\"UInt\", \"0x3399FF\", \"Int\", \"-0x10\", b)\n",
        "MsgBox NumGet(b, 0, \"UInt\") \"|\" NumGet(b, 4, \"Int\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec![format!("{}|-16", 0x3399FFu32)]);
}

#[test]
fn num_put_writes_to_arbitrary_desktop_memory_address() {
    struct MemDesktop {
        base: u64,
        mem: Vec<u8>,
    }
    impl Desktop for MemDesktop {}
    impl Pictures for MemDesktop {}
    impl Network for MemDesktop {}
    impl Sound for MemDesktop {}
    impl Machine for MemDesktop {}
    impl Dialogs for MemDesktop {}
    impl Files for MemDesktop {}
    impl Timers for MemDesktop {}
    impl Hotkeys for MemDesktop {}
        impl Windows for MemDesktop {}
    impl WindowsRead for MemDesktop {
    }
    impl WindowsChange for MemDesktop {
    }
    impl Keyboard for MemDesktop {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for MemDesktop {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Screen for MemDesktop {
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
    impl Processes for MemDesktop {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Com for MemDesktop {}
    impl Clipboard for MemDesktop {
        fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
            let off = (address as u64).checked_sub(self.base).ok_or("oob")? as usize;
            let len = size as usize;
            self.mem.get(off..off + len).map(|s| s.to_vec()).ok_or_else(|| "oob".to_string())
        }
    }
    impl Native for MemDesktop {
        fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
            let off = address.checked_sub(self.base)? as usize;
            self.mem.get(off..off + length).map(|s| s.to_vec())
        }
        fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
            let Some(off) = address.checked_sub(self.base).map(|v| v as usize) else {
                return false;
            };
            let Some(slice) = self.mem.get_mut(off..off + bytes.len()) else {
                return false;
            };
            slice.copy_from_slice(bytes);
            true
        }
    }

    let mut desktop = MemDesktop {
        base: 0x200000,
        mem: vec![0u8; 32],
    };
    let statements = parse(concat!(
        "end1 := NumPut(\"UInt\", 0x11223344, 0x200000)\n",
        "end2 := NumPut(\"UShort\", \"0x5566\", 0x200000, 8)\n",
        "MsgBox (end1 - 0x200000) \"|\" (end2 - 0x200000) \"|\" NumGet(0x200000, 0, \"UInt\") \"|\" NumGet(0x200000, 8, \"UShort\")\n",
    ))
    .expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![format!("4|10|{}|{}", 0x11223344u32, 0x5566u16)]
    );
}

#[test]
fn numget_and_numput_oob_raise_value_error_with_what() {
    let report = run(concat!(
        "b := Buffer(4, 0)\n",
        "try NumGet(b, 2, \"Int\")\n",
        "catch as e\n",
        "  g := Type(e) \"|\" e.What\n",
        "try NumPut(\"Int64\", 1, b)\n",
        "catch as e2\n",
        "  p := Type(e2) \"|\" e2.What\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("g"),
        Some(&Value::Text("ValueError|NumGet".into()))
    );
    assert_eq!(
        report.variables.get("p"),
        Some(&Value::Text("ValueError|NumPut".into()))
    );
}

#[test]
fn buffer_negative_size_and_resize_raise_value_error() {
    let report = run(concat!(
        "try Buffer(-1)\n",
        "catch as e1\n",
        "  a := Type(e1) \"|\" e1.Message\n",
        "b := Buffer(4, 0)\n",
        "NumPut(\"UInt\", 0x12345678, b)\n",
        "try b.Size := -1\n",
        "catch as e2\n",
        "  r := Type(e2) \"|\" e2.Message\n",
        "b.Size := 8\n",
        "c := NumGet(b, 0, \"UInt\") \"|\" NumGet(b, 4, \"UInt\") \"|\" b.Size\n",
        "try b.Ptr := 0\n",
        "catch as e3\n",
        "  p := Type(e3) \"|\" e3.Message\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("a"),
        Some(&Value::Text("ValueError|Invalid value.".into()))
    );
    assert_eq!(
        report.variables.get("r"),
        Some(&Value::Text("ValueError|Invalid value.".into()))
    );
    assert_eq!(
        report.variables.get("c"),
        Some(&Value::Text("305419896|0|8".into()))
    );
    assert_eq!(
        report.variables.get("p"),
        Some(&Value::Text("Error|Property is read-only.".into()))
    );
}
