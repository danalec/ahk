//! The dump of an object of the AHK_H, against a fake desktop: the bytes of
//! the container of the fork under the two gates.
//!
//! The format was measured on the binaries of the fork (the v1-H 1.1.37.02
//! and the v2-H 2.0-beta.1) through the MCP server of the headless builds,
//! and the vectors of this file are the ones of those measurements: the dump
//! of the tree is the dump of the fork, byte for byte.
//!
//! The compressed container is carried as well: the head of twenty bytes, the
//! body of the stream of deflate, the hash of the body that `shlwapi` gives
//! and the cipher of the machine when a password is named. The hash is not
//! the tree's: the fork calls `HashData` of `shlwapi` and the tree calls it
//! too, so a desktop that cannot make the call refuses with the reason of the
//! machine. The desktop of the tests answers the hashes that were measured on
//! the host of the measurement, and only for the bodies they belong to.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeType, NativeValue};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing: the dump asks it for nothing, and the
/// compressed container asks it for the hash of `shlwapi`.
/// The ciphers the run asked the machine for: the password, whether it was
/// to cipher, and the bytes it was given. A run keeps its desktop, so the
/// record is shared with the test that reads it.
type TheCiphers = std::rc::Rc<std::cell::RefCell<Vec<(String, bool, Vec<u8>)>>>;

#[derive(Debug, Default)]
struct Fake {
    /// The hash the machine answers, when it has one: a machine that has
    /// none cannot make a native call at all.
    hash: Option<[u8; 4]>,
    /// The calls the run asked the machine to make, as `library!function`.
    calls: Vec<String>,
    /// Whether the cipher answers to the password: every byte is turned by a
    /// byte of the password, so that another password makes another text.
    /// The tests that look at the text under the cipher want the bytes as
    /// they come.
    the_cipher_of_the_password: bool,
    /// The ciphers the run asked the machine for.
    ciphers: TheCiphers,
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    /// The file of the runtime is a file of the machine: the dump refuses
    /// it by the name of its class, and the test needs one.
    fn open_file(&mut self, _path: &str, _mode: &str) -> Result<i64, String> {
        Ok(1)
    }
}
impl Hotkeys for Fake {}
impl Machine for Fake {
    /// The cipher of the machine, as the tests need it: the bytes go out as
    /// they come in, and the size is the size of them; or, for a machine
    /// whose cipher answers to the password, every byte is turned by a byte
    /// of the password and the same password turns it back. The cipher of
    /// the CryptoAPI is measured in the tests of the cipher (`h_crypt`);
    /// what this pins is the shape of the container around it.
    fn crypt_aes(
        &mut self,
        data: &mut Vec<u8>,
        password: &str,
        encrypt: bool,
        _algorithm: u32,
    ) -> Result<Option<u32>, String> {
        self.ciphers
            .borrow_mut()
            .push((password.to_string(), encrypt, data.clone()));
        if self.the_cipher_of_the_password {
            // The key of the CryptoAPI comes from the password, so another
            // password makes another text.
            let turn = password
                .bytes()
                .fold(0u8, |at, byte| at.wrapping_mul(31).wrapping_add(byte))
                | 1;
            for byte in data.iter_mut() {
                *byte ^= turn;
            }
        }
        Ok(Some(data.len() as u32))
    }
}
impl Native for Fake {
    /// `HashData` of `shlwapi`: the four bytes the machine of the
    /// measurement gave for the body of the container, and only for the
    /// bodies that were measured. A body that was not measured is given a
    /// hash that is not the one of the head, so that the tree refuses it.
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        self.calls
            .push(format!("{}!{}", call.library, call.function));
        if self.hash.is_none() {
            return Err(NativeFailure::invalid(
                "this desktop cannot make a native call.",
            ));
        }
        if call.library != "shlwapi" || call.function != "HashData" {
            return Err(NativeFailure::no_function("Call to nonexistent function."));
        }
        assert_eq!(call.arguments.len(), 4, "HashData takes four arguments");
        // The address of the bytes, the number of them, the address of the
        // four bytes of the hash, and the number of those.
        let NativeValue::Bytes(body) = &call.arguments[0].value else {
            panic!("the first argument of HashData is the address of the body");
        };
        assert!(
            !call.arguments[0].address,
            "the body of the container is not written by the callee"
        );
        assert_eq!(call.arguments[1].kind, NativeType::UInt);
        assert_eq!(
            call.arguments[1].value,
            NativeValue::Integer(body.len() as i64),
            "the second argument is the number of the bytes of the body"
        );
        assert!(call.arguments[2].address, "the hash is written by the callee");
        assert_eq!(call.arguments[3].kind, NativeType::UInt);
        assert_eq!(call.arguments[3].value, NativeValue::Integer(4));
        let measured = THE_HASHES_OF_THE_MEASUREMENT
            .iter()
            .find(|(bytes, _)| *bytes == body.as_slice())
            .map(|(_, hash)| *hash);
        call.arguments[2].value = NativeValue::Bytes(measured.unwrap_or([0, 0, 0, 0]).to_vec());
        Ok(NativeResult {
            kind: NativeType::HResult,
            value: NativeValue::Integer(0),
        })
    }
}
impl Network for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}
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

/// Run a script of the dialect, and answer the report.
fn run(source: &str, dialect: &'static dyn Dialect) -> Report {
    run_with(source, dialect, Fake::default())
}

/// Run a script of the dialect on a desktop of the tests, and answer the
/// report.
fn run_with(source: &str, dialect: &'static dyn Dialect, mut desktop: Fake) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The bytes of the dump of the object of the script, as the script prints
/// them.
fn the_bytes_of_the_dump(source: &str, dialect: &'static dyn Dialect) -> Vec<u8> {
    the_bytes_of_the_dump_with(source, dialect, Fake::default())
}

/// The bytes of the dump of the object of the script on a desktop of the
/// tests, as the script prints them.
fn the_bytes_of_the_dump_with(
    source: &str,
    dialect: &'static dyn Dialect,
    desktop: Fake,
) -> Vec<u8> {
    let report = run_with(source, dialect, desktop);
    assert!(report.ok, "{:?}", report.error);
    let printed = report.output.first().expect("the script prints the dump");
    let units: Vec<char> = printed.chars().collect();
    let mut bytes = Vec::new();
    let mut at = 0;
    while at + 1 < units.len() {
        let hex: String = units[at..at + 2].iter().collect();
        bytes.push(u8::from_str_radix(&hex, 16).expect("the script prints the bytes in hex"));
        at += 2;
    }
    bytes
}

/// The script of the h1 that dumps the object of the first line and prints
/// the bytes of the dump.
fn the_script_of_the_h1(object: &str) -> String {
    format!(
        "o := {object}\n\
         buf := \"\"\n\
         n := ObjDump(o, buf)\n\
         out := \"\"\n\
         Loop % n\n\
         \x20   out .= Format(\"{{:02X}}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
         FileAppend, %out%, *\n"
    )
}

/// The script of the h2 that dumps the object of the first line and prints
/// the bytes of the dump.
fn the_script_of_the_h2(object: &str) -> String {
    format!(
        "o := {object}\n\
         b := ObjDump(o)\n\
         out := \"\"\n\
         Loop b.Size\n\
         \x20   out .= Format(\"{{:02X}}\", NumGet(b.Ptr, A_Index-1, \"UChar\"))\n\
         FileAppend(out, \"*\")\n"
    )
}

#[test]
fn the_dump_of_the_h1_is_the_container_of_the_fork() {
    // Measured on the binary of the v1-H: the dump of `{key:"value", "1":"test",
    // 2:10}` is 71 bytes, and they are these.
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h1("{key:\"value\", \"1\":\"test\", 2:10}"),
        ahk::dialect::h1(),
    );
    assert_eq!(
        bytes,
        vec![
            // The size of the body.
            0x3F, 0, 0, 0, 0, 0, 0, 0,
            // The key 2 and the value 10.
            0xFE, 0x02, 0x02, 0x0A,
            // The key 1 and the value "test".
            0xFE, 0x01, 0x0A, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0x74, 0, 0x65, 0, 0x73, 0, 0x74, 0, 0, 0,
            // The key "key" and the value "value".
            0xF6, 0x08, 0, 0, 0, 0, 0, 0, 0, 0x6B, 0, 0x65, 0, 0x79, 0, 0, 0, 0x0A, 0x0C, 0, 0, 0, 0, 0,
            0, 0, 0x76, 0, 0x61, 0, 0x6C, 0, 0x75, 0, 0x65, 0, 0, 0,
        ],
        "the dump of the h1 is the vector of the fork"
    );
}

#[test]
fn the_dump_of_the_h2_is_the_container_of_the_fork() {
    // Measured on the binary of the v2-H: the dump of `{a:1, b:"two"}` is 54
    // bytes, and they are these.
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h2("{a:1, b:\"two\"}"),
        ahk::dialect::h2(),
    );
    assert_eq!(
        bytes,
        vec![
            // The tag of an object and the size of the body.
            0xF3, 0x2D, 0, 0, 0, 0, 0, 0, 0,
            // The name "a" and the value 1.
            0xF5, 0x04, 0, 0, 0, 0, 0, 0, 0, 0x61, 0, 0, 0, 0x02, 0x01,
            // The name "b" and the value "two".
            0xF5, 0x04, 0, 0, 0, 0, 0, 0, 0, 0x62, 0, 0, 0, 0x0A, 0x08, 0, 0, 0, 0, 0, 0, 0, 0x74, 0,
            0x77, 0, 0x6F, 0, 0, 0,
        ],
        "the dump of the h2 is the vector of the fork"
    );
}

#[test]
fn the_tags_of_the_magnitudes_are_the_tags_of_the_fork() {
    // The tag of a number is the tag of its magnitude: a byte for the
    // numbers of eight bits, a word for the ones of sixteen bits, and so on.
    // Measured on the binary of the v1-H.
    let magnitudes: [(i64, &[u8]); 14] = [
        (0, &[0x02, 0x00]),
        (255, &[0x02, 0xFF]),
        (256, &[0x04, 0x00, 0x01]),
        (65535, &[0x04, 0xFF, 0xFF]),
        (65536, &[0x06, 0x00, 0x00, 0x01, 0x00]),
        (4294967295, &[0x06, 0xFF, 0xFF, 0xFF, 0xFF]),
        (4294967296, &[0x08, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]),
        (-1, &[0x01, 0xFF]),
        (-128, &[0x01, 0x80]),
        (-129, &[0x03, 0x7F, 0xFF]),
        (-32768, &[0x03, 0x00, 0x80]),
        (-32769, &[0x05, 0xFF, 0x7F, 0xFF, 0xFF]),
        (-2147483648, &[0x05, 0x00, 0x00, 0x00, 0x80]),
        (-2147483649, &[0x07, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF, 0xFF]),
    ];
    for (number, expected) in magnitudes {
        let bytes = the_bytes_of_the_dump(
            &the_script_of_the_h1(&format!("{{a: {number}}}")),
            ahk::dialect::h1(),
        );
        assert!(
            bytes.ends_with(expected),
            "the number {number} is written as {expected:?} and not as {bytes:?}"
        );
    }
}

#[test]
fn a_text_that_is_not_the_canonical_text_of_a_number_is_a_text() {
    // "01", " 1" and "0x10" are not the canonical text of the number they
    // hold, and the fork writes them as texts. The empty text has a length of
    // zero and no NUL. Measured on the binary of the v1-H.
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h1("{a:\"01\", b:\" 1\", c:\"0x10\", d:\"\"}"),
        ahk::dialect::h1(),
    );
    assert!(
        bytes.ends_with(&[
            0x0A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, //
        ]),
        "the empty text has a length of zero and no NUL: {bytes:?}"
    );
    // The text "01" is written with the tag of a text, the length of eight
    // bytes and the six bytes of it and its NUL.
    let text = [
        0x0A, 0x06, 0, 0, 0, 0, 0, 0, 0, 0x30, 0, 0x31, 0, 0, 0,
    ];
    assert!(
        bytes.windows(text.len()).any(|window| window == text),
        "the text \"01\" is written as a text: {bytes:?}"
    );
}

#[test]
fn the_text_of_the_h1_is_read_again_by_the_contents_and_the_h2_keeps_the_kind() {
    // The fork reads the contents of the variable that holds the value under
    // the h1, and the contents decide the tag: the text "1" is the number 1.
    // Under the h2 the kind of the value is kept, and the text "1" is a text.
    // Measured on the binaries of the v1-H and of the v2-H.
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h1("{a:\"1\"}"),
        ahk::dialect::h1(),
    );
    assert!(
        bytes.ends_with(&[0x02, 0x01]),
        "the text \"1\" is the number 1 under the h1: {bytes:?}"
    );
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h2("{a:\"1\"}"),
        ahk::dialect::h2(),
    );
    assert!(
        bytes.ends_with(&[0x0A, 0x04, 0, 0, 0, 0, 0, 0, 0, 0x31, 0, 0, 0]),
        "the text \"1\" is a text under the h2: {bytes:?}"
    );
}

#[test]
fn the_number_with_a_point_is_a_text_under_the_h1_and_a_number_under_the_h2() {
    // Under the h1 the fork reads the contents of the variable that holds
    // the value, and the contents of the number with a point are its text:
    // the dump of it is the text "3.5". The format of the floats of the v1
    // does not change the contents: the `SetFormat` of the v1 leaves them
    // alone.
    //
    // Under the h2 the kind of the value is kept, and the number with a
    // point is the tag 9 and the number.
    //
    // Measured on the binaries of the v1-H and of the v2-H.
    let bytes = the_bytes_of_the_dump(
        "o := {}\n\
         o.f := 3.5\n\
         buf := \"\"\n\
         n := ObjDump(o, buf)\n\
         out := \"\"\n\
         Loop % n\n\
         \x20   out .= Format(\"{:02X}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
         FileAppend, %out%, *\n",
        ahk::dialect::h1(),
    );
    assert!(
        bytes.ends_with(&[
            0x0A, 0x08, 0, 0, 0, 0, 0, 0, 0, 0x33, 0, 0x2E, 0, 0x35, 0, 0, 0,
        ]),
        "the number with a point is the text \"3.5\" under the h1: {bytes:?}"
    );
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h2("{f:1.5}"),
        ahk::dialect::h2(),
    );
    assert!(
        bytes.ends_with(&[0x09, 0, 0, 0, 0, 0, 0, 0xF8, 0x3F]),
        "the number with a point is the tag 9 under the h2: {bytes:?}"
    );
}

#[test]
fn an_object_that_is_met_twice_is_a_reference() {
    // The root is the place 0, and the object that is met again is written
    // with the tag 12 and its place. Measured on the binary of the v1-H.
    let bytes = the_bytes_of_the_dump(
        "inner := {x:1}\n\
         o := {one:inner, two:inner}\n\
         buf := \"\"\n\
         n := ObjDump(o, buf)\n\
         out := \"\"\n\
         Loop % n\n\
         \x20   out .= Format(\"{:02X}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
         FileAppend, %out%, *\n",
        ahk::dialect::h1(),
    );
    assert_eq!(bytes.len(), 75, "the dump of the shared object is 75 bytes");
    assert!(
        bytes.ends_with(&[0x0C, 0x01, 0, 0, 0, 0, 0, 0, 0]),
        "the second object is the place 1: {bytes:?}"
    );
    assert!(
        bytes.windows(9).any(|window| window == [0x0B, 0x0F, 0, 0, 0, 0, 0, 0, 0]),
        "the first object is written with its size: {bytes:?}"
    );
}

#[test]
fn the_order_of_the_pairs_is_the_order_of_the_fork() {
    // The integer keys of an object come first, and the string keys after,
    // without regard to the case. Measured on the binary of the v1-H: the
    // dump of `{a:1, b:2, 1:3, 2:4, "01":5, " 1":6}` is in the order
    // 1, 2, " 1", "01", "a", "b".
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h1("{a:1, b:2, 1:3, 2:4, \"01\":5, \" 1\":6}"),
        ahk::dialect::h1(),
    );
    let names = the_names_of_the_dump(&bytes, false);
    assert_eq!(
        names,
        vec!["1", "2", " 1", "01", "a", "b"],
        "the order of the pairs is the order of the fork"
    );
    // Under the h2 the properties are enumerated in the order of their
    // names, without regard to the case. Measured on the binary of the v2-H.
    let bytes = the_bytes_of_the_dump(
        &the_script_of_the_h2("{B:1, a:2, C:3}"),
        ahk::dialect::h2(),
    );
    let names = the_names_of_the_dump(&bytes, true);
    assert_eq!(names, vec!["a", "B", "C"], "the order of the h2 is by the names");
}

/// The names of the pairs of a dump, in the order they are written.
///
/// The h1 writes the size of the body in its first eight bytes, and the name
/// of a property is the tag of a text; the h2 writes the tag of the root
/// before the size, and the name of a property is the tag of a new object.
fn the_names_of_the_dump(bytes: &[u8], the_h2: bool) -> Vec<String> {
    let mut names = Vec::new();
    let at_of_the_size = usize::from(the_h2);
    let size = u64::from_le_bytes(
        bytes[at_of_the_size..at_of_the_size + 8]
            .try_into()
            .expect("the size of the body of the dump"),
    ) as usize;
    let mut at = 8 + at_of_the_size;
    while at < 8 + at_of_the_size + size {
        // The key of a pair is the negative tag of what it carries.
        let tag = bytes[at] as i8;
        at += 1;
        let name = if the_h2 {
            assert_eq!(tag, -11, "the tag {tag} is not the name of a property");
            let length = u64::from_le_bytes(
                bytes[at..at + 8].try_into().expect("the length of the name"),
            ) as usize;
            at += 8;
            let text = crate_text(&bytes[at..at + length - 2]);
            at += length;
            text
        } else {
            match tag {
                -10 => {
                    let length = u64::from_le_bytes(
                        bytes[at..at + 8].try_into().expect("the length of the name"),
                    ) as usize;
                    at += 8;
                    let text = crate_text(&bytes[at..at + length - 2]);
                    at += length;
                    text
                }
                -2 => {
                    let number = bytes[at] as i64;
                    at += 1;
                    number.to_string()
                }
                other => panic!("the tag {other} is not the key of a pair"),
            }
        };
        names.push(name);
        // The value of the pair is skipped: the tests of the order do not
        // need it.
        let tag = bytes[at] as i8;
        at += 1;
        at += match tag {
            1 | 2 => 1,
            3 | 4 => 2,
            5 | 6 => 4,
            7..=9 => 8,
            10 => {
                let length = u64::from_le_bytes(
                    bytes[at..at + 8].try_into().expect("the length of the text"),
                ) as usize;
                at += 8 + length;
                0
            }
            12 => 8,
            other => panic!("the tag {other} is not the value of a pair"),
        };
    }
    names
}

/// The text of the units of a text of a dump.
fn crate_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

#[test]
fn the_modes_of_the_h1_that_ask_for_the_capacity_of_an_object_are_refused() {
    // The mode 1 and the mode 3 ask for the capacity of an object and the
    // address of it, and the tree has no such memory. Measured on the binary
    // of the v1-H: the mode 3 writes the capacity and the address of the
    // buffer of a variable instead of the text of it.
    for mode in [1, 3] {
        let source = format!(
            "o := {{a:1}}\n\
             buf := \"\"\n\
             ObjDump(o, buf, {mode})\n"
        );
        let report = run(&source, ahk::dialect::h1());
        assert!(!report.ok, "the mode {mode} is refused");
        let error = report.error.as_deref().unwrap_or_default();
        assert!(
            error.contains("the capacity and the address of an object of the fork"),
            "the mode {mode} is refused with the reason and not with \"{error}\""
        );
    }
}

#[test]
fn the_password_of_the_h1_is_ignored_when_the_mode_is_not_above_one() {
    // "Password: If Mode includes 2 ... Ignored otherwise." Measured on the
    // binary of the v1-H: `ObjDump(o, buf, 0, "secret")` answers 53, the size
    // of the plain dump of `{a:1, b:"two"}`, and the bytes are the plain
    // ones. A mode that is not above one -- 0 and -1 -- leaves the dump
    // plain, and the mode 2.9 and the text "2" are read as the mode 2.
    let plain = the_bytes_of_the_dump(
        &the_script_of_the_h1("{a:1, b:\"two\"}"),
        ahk::dialect::h1(),
    );
    assert_eq!(plain.len(), 53, "the plain dump of the fork is 53 bytes");
    for mode in ["0", "-1"] {
        let source = format!(
            "o := {{a:1, b:\"two\"}}\n\
             buf := \"\"\n\
             n := ObjDump(o, buf, {mode}, \"secret\")\n\
             out := \"\"\n\
             Loop % n\n\
             \x20   out .= Format(\"{{:02X}}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
             FileAppend, %out%, *\n"
        );
        let bytes = the_bytes_of_the_dump(&source, ahk::dialect::h1());
        assert_eq!(
            bytes, plain,
            "the mode {mode} leaves the dump plain whatever the password is"
        );
    }
}

#[test]
fn a_damaged_dump_is_refused() {
    // The h2: the size of the body is longer than the bytes of the dump.
    // The tag of the root comes before the size, and the tag of an object is
    // the 0xF3.
    let source = "b := Buffer(16, 0)\n\
                  NumPut(\"UChar\", 0xF3, b.Ptr)\n\
                  NumPut(\"Int64\", 100, b.Ptr, 1)\n\
                  ObjLoad(b)\n";
    let report = run(source, ahk::dialect::h2());
    assert!(!report.ok, "the dump is refused");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("the dump ends before its values do"),
        "{:?}",
        report.error
    );
    // The h2: a tag the format does not have.
    let source = "b := Buffer(16, 0)\n\
                  NumPut(\"UChar\", 0x7F, b.Ptr)\n\
                  ObjLoad(b)\n";
    let report = run(source, ahk::dialect::h2());
    assert!(!report.ok, "the dump is refused");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("is not one of the dump"),
        "{:?}",
        report.error
    );
    // The h1 answers the empty text when the dump is not one it can read.
    // The `NumPut` of the v1 takes the number first and the target after it,
    // and the v1 has no `Type`: `IsObject` says what the answer is.
    let source = "VarSetCapacity(buf, 64, 0)\n\
                  NumPut(100, buf, 0, \"Int64\")\n\
                  o := ObjLoad(&buf)\n\
                  text := IsObject(o) ? \"an object\" : \"a text\"\n\
                  FileAppend, %text%, *\n";
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("a text"));
}

#[test]
fn the_objects_come_back_under_both_gates() {
    // The h1: the dump goes into a variable, and the load reads it back.
    // The v1 reads the text of a command in a variable: the expression of it
    // is not run inside the command.
    // Official h-v1 (1.1.37.02-H) restores canonical integer keys ("1" and 2) as
    // integer keys (copy[1], copy[2]), leaving string lookups copy["1"]/copy["2"] empty.
    let source = "o := {key:\"value\", \"1\":\"test\", 2:10}\n\
                  buf := \"\"\n\
                  ObjDump(o, buf)\n\
                  copy := ObjLoad(&buf)\n\
                  text := copy.key \"|\" copy[1] \"|\" copy[2] \"|\" copy[\"1\"] \"|\" copy[\"2\"]\n\
                  FileAppend, %text%, *\n";
    let report = run(source, ahk::dialect::h1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("value|test|10||"));
    // The h2: the dump is a buffer, and the load reads it back.
    let source = "o := {a:1, b:\"two\"}\n\
                  b := ObjDump(o)\n\
                  copy := ObjLoad(b)\n\
                  FileAppend(copy.a \"|\" copy.b, \"*\")\n";
    let report = run(source, ahk::dialect::h2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));
}

#[test]
fn an_object_of_the_runtime_is_refused() {
    // The objects of the runtime -- a file, a function, a window -- are
    // refused by the name of their class.
    let source = "f := FileOpen(\"a.txt\", \"w\")\n\
                  buf := \"\"\n\
                  ObjDump(f, buf)\n";
    let report = run(source, ahk::dialect::h1());
    assert!(!report.ok, "the file is refused");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("is not one the dump carries"),
        "{:?}",
        report.error
    );
}

// -- the compressed container -------------------------------------------------------

/// The hashes that were measured on the host of the measurement: the body of
/// a container of the fork and the four bytes `HashData` of `shlwapi` gave
/// for it. The desktop of the tests answers these and nothing else.
const THE_HASHES_OF_THE_MEASUREMENT: [(&[u8], [u8; 4]); 5] = [
    // The body of the container of `{a:1, b:"two"}` under the h1.
    (
        &[
            0xD3, 0x65, 0x80, 0x80, 0x6F, 0x2C, 0x50, 0x46, 0x22, 0x10, 0x33, 0x31, 0xC2, 0xB9,
            0x49, 0x40, 0xCC, 0xC5, 0x01, 0xE5, 0x94, 0x30, 0x94, 0x33, 0xE4, 0x03, 0x69, 0x00,
        ],
        [0x74, 0x43, 0x94, 0x0B],
    ),
    // The body of the container of `{}` under the h1.
    (&[0x63, 0x60, 0x80, 0x00, 0x00], [0x85, 0xDE, 0x0D, 0xE7]),
    // The body of the container of `{a:1, b:"two"}` under the h2.
    (
        &[
            0xFB, 0xAC, 0xCB, 0x00, 0x01, 0x5F, 0x59, 0xA0, 0x8C, 0x44, 0x20, 0x66, 0x62, 0x84,
            0x73, 0x93, 0x80, 0x98, 0x8B, 0x03, 0xCA, 0x29, 0x61, 0x28, 0x67, 0xC8, 0x07, 0xD2,
            0x00,
        ],
        [0xA0, 0x36, 0xCB, 0x1B],
    ),
    // The ciphered body of the container of `{a:1, b:"two"}` under the h1,
    // with the password `secret`: the hash of the head is the one of the
    // bytes that are stored, and not of the stream under the cipher.
    (
        &[
            0x0B, 0x71, 0x26, 0x01, 0x5A, 0x41, 0xB0, 0x50, 0x58, 0xB6, 0xD5, 0x5E, 0x5C, 0x63,
            0x51, 0xCF, 0x69, 0x84, 0x79, 0xDF, 0x1B, 0xF5, 0x0F, 0x7A, 0xC6, 0xD3, 0x04, 0x76,
            0xC8, 0x91, 0xDA, 0x87, 0xE5, 0xAD, 0x86, 0x00, 0xA4, 0x15, 0x64, 0xF9, 0xED, 0xF2,
            0xCF, 0x49, 0xA9, 0x1B, 0x45, 0x14,
        ],
        [0x50, 0x93, 0x5F, 0x61],
    ),
    // The ciphered body of the container of `{a:1, b:"two"}` under the h2,
    // with the password `secret`.
    (
        &[
            0x90, 0xF3, 0x75, 0xD6, 0xD3, 0xA6, 0x4D, 0x85, 0x79, 0x8F, 0xE6, 0xF1, 0x92, 0x35,
            0x90, 0x75, 0x4B, 0x49, 0x3E, 0x53, 0x60, 0xA9, 0xBC, 0xCA, 0xB2, 0x54, 0xA1, 0xC1,
            0x83, 0x80, 0x2D, 0x1A, 0xE0, 0xE5, 0xE1, 0x30, 0x99, 0x52, 0xB4, 0xB6, 0x77, 0xF8,
            0x03, 0xA0, 0x21, 0x63, 0xA7, 0xC1,
        ],
        [0x9B, 0xD5, 0x40, 0xB8],
    ),
];

/// The container the binary of the v1-H wrote for `{a:1, b:"two"}` with the
/// mode 2: 48 bytes, of which the head is twenty and the body is the stream
/// of deflate of the 53 plain bytes.
const THE_CONTAINER_OF_THE_H1: &[u8] = &[
    0x50, 0x4B, 0x03, 0x04, 0x74, 0x43, 0x94, 0x0B, 0x1C, 0, 0, 0, 0x35, 0, 0, 0, 0, 0, 0, 0,
    0xD3, 0x65, 0x80, 0x80, 0x6F, 0x2C, 0x50, 0x46, 0x22, 0x10, 0x33, 0x31, 0xC2, 0xB9, 0x49,
    0x40, 0xCC, 0xC5, 0x01, 0xE5, 0x94, 0x30, 0x94, 0x33, 0xE4, 0x03, 0x69, 0x00,
];

/// The container the binary of the v1-H wrote for `{}` with the mode 2: 25
/// bytes, and the body of five bytes is the stream of the eight plain bytes.
const THE_CONTAINER_OF_THE_EMPTY: &[u8] = &[
    0x50, 0x4B, 0x03, 0x04, 0x85, 0xDE, 0x0D, 0xE7, 0x05, 0, 0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0,
    0x63, 0x60, 0x80, 0x00, 0x00,
];

/// The container the binary of the v2-H wrote for `{a:1, b:"two"}` with an
/// empty password: 49 bytes, of which the body is the stream of the 54 plain
/// bytes.
const THE_CONTAINER_OF_THE_H2: &[u8] = &[
    0x50, 0x4B, 0x03, 0x04, 0xA0, 0x36, 0xCB, 0x1B, 0x1D, 0, 0, 0, 0x36, 0, 0, 0, 0, 0, 0, 0,
    0xFB, 0xAC, 0xCB, 0x00, 0x01, 0x5F, 0x59, 0xA0, 0x8C, 0x44, 0x20, 0x66, 0x62, 0x84, 0x73,
    0x93, 0x80, 0x98, 0x8B, 0x03, 0xCA, 0x29, 0x61, 0x28, 0x67, 0xC8, 0x07, 0xD2, 0x00,
];

/// The container the binary of the v1-H wrote for `{a:1, b:"two"}` with the
/// mode 2 and the password `secret`: 68 bytes, of which the head says that
/// the body is 28 bytes, the plain bytes 53 and the ciphered body 48.
const THE_CONTAINER_OF_THE_H1_WITH_THE_PASSWORD: &[u8] = &[
    0x50, 0x4B, 0x03, 0x04, 0x50, 0x93, 0x5F, 0x61, 0x1C, 0, 0, 0, 0x35, 0, 0, 0, 0x30, 0, 0, 0,
    0x0B, 0x71, 0x26, 0x01, 0x5A, 0x41, 0xB0, 0x50, 0x58, 0xB6, 0xD5, 0x5E, 0x5C, 0x63, 0x51,
    0xCF, 0x69, 0x84, 0x79, 0xDF, 0x1B, 0xF5, 0x0F, 0x7A, 0xC6, 0xD3, 0x04, 0x76, 0xC8, 0x91,
    0xDA, 0x87, 0xE5, 0xAD, 0x86, 0x00, 0xA4, 0x15, 0x64, 0xF9, 0xED, 0xF2, 0xCF, 0x49, 0xA9,
    0x1B, 0x45, 0x14,
];

/// The container the binary of the v2-H wrote for `{a:1, b:"two"}` with the
/// password `secret`: 68 bytes, of which the head says that the body is 29
/// bytes, the plain bytes 54 and the ciphered body 48.
const THE_CONTAINER_OF_THE_H2_WITH_THE_PASSWORD: &[u8] = &[
    0x50, 0x4B, 0x03, 0x04, 0x9B, 0xD5, 0x40, 0xB8, 0x1D, 0, 0, 0, 0x36, 0, 0, 0, 0x30, 0, 0, 0,
    0x90, 0xF3, 0x75, 0xD6, 0xD3, 0xA6, 0x4D, 0x85, 0x79, 0x8F, 0xE6, 0xF1, 0x92, 0x35, 0x90,
    0x75, 0x4B, 0x49, 0x3E, 0x53, 0x60, 0xA9, 0xBC, 0xCA, 0xB2, 0x54, 0xA1, 0xC1, 0x83, 0x80,
    0x2D, 0x1A, 0xE0, 0xE5, 0xE1, 0x30, 0x99, 0x52, 0xB4, 0xB6, 0x77, 0xF8, 0x03, 0xA0, 0x21,
    0x63, 0xA7, 0xC1,
];

/// A desktop whose machine answers the hashes of the measurement, and whose
/// cipher leaves the bytes as they come.
fn the_machine() -> Fake {
    Fake {
        hash: Some([0, 0, 0, 0]),
        ..Fake::default()
    }
}

/// A desktop whose machine answers the hashes of the measurement, and whose
/// cipher answers to the password: another password makes another text.
fn the_machine_with_the_cipher() -> Fake {
    Fake {
        hash: Some([0, 0, 0, 0]),
        the_cipher_of_the_password: true,
        ..Fake::default()
    }
}

/// The numbers of the bytes, as the text of an array of the dialect.
fn the_array_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("0x{byte:02X}"))
        .collect::<Vec<String>>()
        .join(",")
}

/// The script of the h1 that puts the bytes into a variable and loads them:
/// the answer is the text of what came back.
fn the_script_of_the_h1_that_loads(bytes: &[u8]) -> String {
    format!(
        "data := [{array}]\n\
         VarSetCapacity(buf, {size}, 0)\n\
         Loop {size}\n\
         \x20   NumPut(data[A_Index], buf, A_Index-1, \"UChar\")\n\
         o := ObjLoad(&buf)\n\
         text := IsObject(o) ? (o.a \"|\" o.b) : \"a text\"\n\
         FileAppend, %text%, *\n",
        array = the_array_of(bytes),
        size = bytes.len()
    )
}

/// The script of the h2 that puts the bytes into a `Buffer` and loads them:
/// the answer is the text of what came back.
fn the_script_of_the_h2_that_loads(bytes: &[u8]) -> String {
    format!(
        "data := [{array}]\n\
         b := Buffer({size}, 0)\n\
         Loop {size}\n\
         \x20   NumPut(\"UChar\", data[A_Index], b.Ptr, A_Index-1)\n\
         o := ObjLoad(b)\n\
         FileAppend(IsObject(o) ? (o.a \"|\" o.b) : \"a text\", \"*\")\n",
        array = the_array_of(bytes),
        size = bytes.len()
    )
}

/// The script of the h1 that puts the bytes into a variable and loads them
/// with the password of the second place, as it is written in the script:
/// the answer is the text of what came back.
fn the_script_of_the_h1_that_loads_with_the_password(bytes: &[u8], password: &str) -> String {
    format!(
        "data := [{array}]\n\
         VarSetCapacity(buf, {size}, 0)\n\
         Loop {size}\n\
         \x20   NumPut(data[A_Index], buf, A_Index-1, \"UChar\")\n\
         o := ObjLoad(&buf, {password})\n\
         text := IsObject(o) ? (o.a \"|\" o.b) : \"a text\"\n\
         FileAppend, %text%, *\n",
        array = the_array_of(bytes),
        size = bytes.len(),
        password = password
    )
}

/// The script of the h2 that puts the bytes into a `Buffer` and loads them
/// with the password of the second place, as it is written in the script:
/// the answer is the text of what came back.
fn the_script_of_the_h2_that_loads_with_the_password(bytes: &[u8], password: &str) -> String {
    format!(
        "data := [{array}]\n\
         b := Buffer({size}, 0)\n\
         Loop {size}\n\
         \x20   NumPut(\"UChar\", data[A_Index], b.Ptr, A_Index-1)\n\
         o := ObjLoad(b, {password})\n\
         FileAppend(IsObject(o) ? (o.a \"|\" o.b) : \"a text\", \"*\")\n",
        array = the_array_of(bytes),
        size = bytes.len(),
        password = password
    )
}

/// The script of the h1 that dumps the object with the mode and prints the
/// bytes of the dump.
fn the_script_of_the_h1_with_the_mode(object: &str, mode: &str) -> String {
    format!(
        "o := {object}\n\
         buf := \"\"\n\
         n := ObjDump(o, buf, {mode})\n\
         out := \"\"\n\
         Loop % n\n\
         \x20   out .= Format(\"{{:02X}}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
         FileAppend, %out%, *\n"
    )
}

/// The script of the h2 that dumps the object with the second parameter and
/// prints the bytes of the dump.
fn the_script_of_the_h2_with_the_password(object: &str, password: &str) -> String {
    format!(
        "o := {object}\n\
         b := ObjDump(o, {password})\n\
         out := \"\"\n\
         Loop b.Size\n\
         \x20   out .= Format(\"{{:02X}}\", NumGet(b.Ptr, A_Index-1, \"UChar\"))\n\
         FileAppend(out, \"*\")\n"
    )
}

/// The number of four bytes at a place of the bytes.
fn the_number_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[test]
fn the_container_of_the_fork_is_read_under_both_gates() {
    // The containers the binaries of the fork wrote, read back by the tree.
    // The desktop answers the hash of the body only for the bodies of the
    // measurement, so the read stands when the tree asks `HashData` of
    // `shlwapi` for the body of the container and for nothing else.
    let report = run_with(
        &the_script_of_the_h1_that_loads(THE_CONTAINER_OF_THE_H1),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));

    let report = run_with(
        &the_script_of_the_h2_that_loads(THE_CONTAINER_OF_THE_H2),
        ahk::dialect::h2(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));

    // The container of the empty object: the answer is an object, and the
    // script says so when it holds nothing.
    let report = run_with(
        &the_script_of_the_h1_that_loads(THE_CONTAINER_OF_THE_EMPTY),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("|"));
}

#[test]
fn the_compressed_container_of_the_h1_is_the_head_of_the_fork() {
    // Measured on the binary of the v1-H: the dump of `{a:1, b:"two"}` with
    // the mode 2 is 48 bytes, the head says that the body is 28 bytes and
    // that the plain bytes are 53, and the hash is the one of `shlwapi`.
    let bytes = the_bytes_of_the_dump_with(
        &the_script_of_the_h1_with_the_mode("{a:1, b:\"two\"}", "2"),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert_eq!(&bytes[..4], &[0x50, 0x4B, 0x03, 0x04], "the signature");
    assert_eq!(the_number_at(&bytes, 12), 53, "the size of the plain bytes");
    assert_eq!(the_number_at(&bytes, 16), 0, "no cipher without a password");
    let size = the_number_at(&bytes, 8) as usize;
    assert_eq!(size, bytes.len() - 20, "the head says the size of the body");
    // The stream of deflate of the tree is the stream of the fork for this
    // object, and so the whole container is the container of the fork, byte
    // for byte: the machine of the tests answers the measured hash for the
    // measured body alone, and the head carries it.
    assert_eq!(
        bytes, THE_CONTAINER_OF_THE_H1,
        "the container of the tree is the container of the fork"
    );
    // The tree reads its own container back.
    let report = run_with(
        &the_script_of_the_h1_that_loads(&bytes),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));
}

#[test]
fn the_compressed_container_of_the_h2_is_asked_for_by_any_second_parameter() {
    // Measured on the binary of the v2-H: `ObjDump(o)` is the plain dump of
    // 54 bytes, `ObjDump(o, "")` is the container of 49 bytes, and
    // `ObjDump(o, 0)` is the container under the cipher of the password
    // "0" -- a number in that place is the text of the number.
    let plain = the_bytes_of_the_dump(
        &the_script_of_the_h2("{a:1, b:\"two\"}"),
        ahk::dialect::h2(),
    );
    assert_eq!(plain.len(), 54, "the plain dump of the fork is 54 bytes");

    let bytes = the_bytes_of_the_dump_with(
        &the_script_of_the_h2_with_the_password("{a:1, b:\"two\"}", "\"\""),
        ahk::dialect::h2(),
        the_machine(),
    );
    assert_eq!(&bytes[..4], &[0x50, 0x4B, 0x03, 0x04], "the signature");
    assert_eq!(the_number_at(&bytes, 12), 54, "the size of the plain bytes");
    assert_eq!(the_number_at(&bytes, 16), 0, "an empty password is no cipher");
    assert_eq!(
        bytes, THE_CONTAINER_OF_THE_H2,
        "the container of the tree is the container of the fork"
    );

    let bytes = the_bytes_of_the_dump_with(
        &the_script_of_the_h2_with_the_password("{a:1, b:\"two\"}", "0"),
        ahk::dialect::h2(),
        the_machine(),
    );
    assert_eq!(&bytes[..4], &[0x50, 0x4B, 0x03, 0x04], "the signature");
    assert_ne!(
        the_number_at(&bytes, 16),
        0,
        "a number in the second place is the password"
    );
}

#[test]
fn a_container_whose_hash_is_not_the_hash_of_its_body_is_a_mismatch() {
    // Measured on the binaries of the v1-H and of the v2-H: the answer is
    // the empty text and the reason is `ObjLoad: Password mismatch.`
    let mut bytes = THE_CONTAINER_OF_THE_H1.to_vec();
    bytes[4] ^= 0xFF;
    let report = run_with(
        &the_script_of_the_h1_that_loads(&bytes),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.first().map(String::as_str),
        Some("a text"),
        "the h1 answers the empty text"
    );

    let mut bytes = THE_CONTAINER_OF_THE_H2.to_vec();
    bytes[4] ^= 0xFF;
    let report = run_with(
        &the_script_of_the_h2_that_loads(&bytes),
        ahk::dialect::h2(),
        the_machine(),
    );
    assert!(!report.ok, "the h2 raises the reason");
    assert_eq!(
        report.error.as_deref(),
        Some("ObjLoad: Password mismatch."),
        "the reason is the one of the fork"
    );
}

#[test]
fn a_container_whose_body_is_not_all_there_is_a_mismatch() {
    // Measured on the binary of the v1-H: a container whose head says more
    // than the memory holds answers the empty text and the reason of a
    // mismatch. The tree does not read past the bytes it was given.
    let bytes = &THE_CONTAINER_OF_THE_H1[..30];
    let report = run_with(
        &the_script_of_the_h1_that_loads(bytes),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("a text"));

    let bytes = &THE_CONTAINER_OF_THE_H2[..30];
    let report = run_with(
        &the_script_of_the_h2_that_loads(bytes),
        ahk::dialect::h2(),
        the_machine(),
    );
    assert!(!report.ok, "the h2 raises the reason");
    assert_eq!(
        report.error.as_deref(),
        Some("ObjLoad: Password mismatch.")
    );
}

#[test]
fn a_machine_that_cannot_hash_refuses_the_container() {
    // The hash of the body is `HashData` of `shlwapi`, and a machine that
    // cannot make the call refuses with the reason of the machine: nothing
    // is written and nothing is read.
    let source = the_script_of_the_h1_with_the_mode("{a:1}", "2");
    let report = run_with(&source, ahk::dialect::h1(), Fake::default());
    assert!(!report.ok, "the container is not written");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("this desktop cannot make a native call."),
        "{:?}",
        report.error
    );

    let report = run_with(
        &the_script_of_the_h1_that_loads(THE_CONTAINER_OF_THE_H1),
        ahk::dialect::h1(),
        Fake::default(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.first().map(String::as_str),
        Some("a text"),
        "the h1 answers the empty text"
    );

    let report = run_with(
        &the_script_of_the_h2_that_loads(THE_CONTAINER_OF_THE_H2),
        ahk::dialect::h2(),
        Fake::default(),
    );
    assert!(!report.ok, "the h2 raises the reason of the machine");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("this desktop cannot make a native call."),
        "{:?}",
        report.error
    );
}

#[test]
fn the_password_makes_the_body_of_the_container_the_base64_under_the_cipher() {
    // Measured on the binary of the v1-H: with the password `secret` the
    // head says that the ciphered body is 48 bytes for a body of 28, and
    // what the cipher carries is the base64 of the body -- forty characters,
    // a CRLF and a NUL.
    // The dump without a password: the head says the size of the body, and
    // that nothing is ciphered.
    let bytes = the_bytes_of_the_dump_with(
        &the_script_of_the_h1_with_the_mode("{a:1, b:\"two\"}", "2"),
        ahk::dialect::h1(),
        the_machine(),
    );
    let size_of_the_body = the_number_at(&bytes, 8) as usize;
    assert_eq!(the_number_at(&bytes, 12), 53, "the size of the plain bytes");
    assert_eq!(the_number_at(&bytes, 16), 0, "no cipher without a password");
    assert_eq!(size_of_the_body, bytes.len() - 20, "the size of the body");

    // The same dump with a password: the text under the cipher is the base64
    // of the stream of deflate. The cipher of the tests leaves the bytes as
    // they are, so the shape of the text is the one the fork writes.
    let source = "o := {a:1, b:\"two\"}\n\
                  buf := \"\"\n\
                  n := ObjDump(o, buf, 2, \"senha\")\n\
                  out := \"\"\n\
                  Loop % n\n\
                  \x20   out .= Format(\"{:02X}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
                  FileAppend, %out%, *\n";
    let ciphered = the_bytes_of_the_dump_with(source, ahk::dialect::h1(), the_machine());
    assert_eq!(&ciphered[..4], &[0x50, 0x4B, 0x03, 0x04], "the signature");
    assert_eq!(
        the_number_at(&ciphered, 8) as usize,
        size_of_the_body,
        "the body under the cipher is the body of the dump without a password"
    );
    assert_eq!(the_number_at(&ciphered, 12), 53, "the size of the plain bytes");
    let size_of_the_cipher = the_number_at(&ciphered, 16) as usize;
    assert_eq!(
        size_of_the_cipher,
        ciphered.len() - 20,
        "the head says the size of the ciphered body"
    );
    assert!(
        size_of_the_cipher > size_of_the_body,
        "the cipher is longer than the body it carries"
    );
    let text = &ciphered[20..20 + size_of_the_cipher];
    assert_eq!(
        text.last(),
        Some(&0),
        "the text under the cipher ends with the NUL the fork ciphers with it"
    );
    let text = &text[..text.len() - 1];
    assert!(
        text.ends_with(b"\r\n"),
        "the base64 of the machine ends its last line with a CRLF"
    );
    for line in text.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        assert!(line.len() <= 64, "a line of the base64 is at most 64 characters");
    }
    // The bytes of the base64 are the body of the container without a
    // password, and the tree reads them back with the password.
    let report = run_with(
        &the_script_of_the_h1_that_loads_with_the_password(&ciphered, "\"senha\""),
        ahk::dialect::h1(),
        the_machine(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));
}

#[test]
fn a_container_whose_password_is_not_the_one_of_the_cipher_is_a_mismatch() {
    // The dump is written with the password `senha` and read with another
    // one, with a shorter one and with none: each is a mismatch, the way the
    // fork answers it.
    let source = "o := {a:1, b:\"two\"}\n\
                  buf := \"\"\n\
                  n := ObjDump(o, buf, 2, \"senha\")\n\
                  out := \"\"\n\
                  Loop % n\n\
                  \x20   out .= Format(\"{:02X}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
                  FileAppend, %out%, *\n";
    let ciphered =
        the_bytes_of_the_dump_with(source, ahk::dialect::h1(), the_machine_with_the_cipher());
    // The cipher of this machine answers to the password, so the text under
    // it is not the base64 of the body when the password is not the one the
    // dump was written with. The password it was written with comes back.
    let report = run_with(
        &the_script_of_the_h1_that_loads_with_the_password(&ciphered, "\"senha\""),
        ahk::dialect::h1(),
        the_machine_with_the_cipher(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));
    // Another password and a shorter one: the empty text, the way the fork
    // answers it.
    for password in ["\"x\"", "\"s\""] {
        let report = run_with(
            &the_script_of_the_h1_that_loads_with_the_password(&ciphered, password),
            ahk::dialect::h1(),
            the_machine_with_the_cipher(),
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output.first().map(String::as_str),
            Some("a text"),
            "the password {password} is not the one of the cipher"
        );
    }
    // And none at all.
    let report = run_with(
        &the_script_of_the_h1_that_loads(&ciphered),
        ahk::dialect::h1(),
        the_machine_with_the_cipher(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.first().map(String::as_str),
        Some("a text"),
        "no password is not the one of the cipher"
    );
}

#[test]
fn the_number_in_the_second_place_of_the_load_is_the_password() {
    // Measured on the binary of the v1-H: `ObjLoad(&dump, 48)` reads the
    // number as the password `48`, and not as a size. The dump of this case
    // is written with the password `48` by a cipher that answers to the
    // password: it comes back with the number, and it does not come back
    // with another text or with none.
    let source = "o := {a:1, b:\"two\"}\n\
                  buf := \"\"\n\
                  n := ObjDump(o, buf, 2, \"48\")\n\
                  out := \"\"\n\
                  Loop % n\n\
                  \x20   out .= Format(\"{:02X}\", NumGet(&buf, A_Index-1, \"UChar\"))\n\
                  FileAppend, %out%, *\n";
    let ciphered =
        the_bytes_of_the_dump_with(source, ahk::dialect::h1(), the_machine_with_the_cipher());
    let report = run_with(
        &the_script_of_the_h1_that_loads_with_the_password(&ciphered, "48"),
        ahk::dialect::h1(),
        the_machine_with_the_cipher(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("1|two"));
    for password in ["\"4\"", "\"480\""] {
        let report = run_with(
            &the_script_of_the_h1_that_loads_with_the_password(&ciphered, password),
            ahk::dialect::h1(),
            the_machine_with_the_cipher(),
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output.first().map(String::as_str),
            Some("a text"),
            "the password {password} is not the text of the number"
        );
    }
    let report = run_with(
        &the_script_of_the_h1_that_loads(&ciphered),
        ahk::dialect::h1(),
        the_machine_with_the_cipher(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("a text"));
}

#[test]
fn the_password_container_of_the_fork_is_deciphered_with_the_password_it_names() {
    // Measured on the binaries of the fork: with the password `secret` the
    // head says that the body is 28 bytes, the plain bytes 53 and the
    // ciphered body 48, and the hash is the one of the 48 bytes that are
    // stored. The cipher of the tests is not the CryptoAPI, so what comes
    // back is not the base64 of the body and the load is a mismatch: what
    // this pins is that the tree asks the machine for the hash of the stored
    // bytes, and hands it the bytes the head names with the password the
    // script named.
    let machine = the_machine();
    let ciphers = machine.ciphers.clone();
    let report = run_with(
        &the_script_of_the_h1_that_loads_with_the_password(
            THE_CONTAINER_OF_THE_H1_WITH_THE_PASSWORD,
            "\"secret\"",
        ),
        ahk::dialect::h1(),
        machine,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.first().map(String::as_str), Some("a text"));
    let ciphers = ciphers.borrow();
    assert_eq!(ciphers.len(), 1, "the load deciphers once");
    assert_eq!(ciphers[0].0, "secret", "the password the script named");
    assert!(!ciphers[0].1, "the load deciphers");
    assert_eq!(
        ciphers[0].2,
        &THE_CONTAINER_OF_THE_H1_WITH_THE_PASSWORD[20..],
        "the machine is given the 48 bytes the head names"
    );

    // The h2: the body is 29 bytes and the plain bytes 54, and the load
    // raises the reason of the fork.
    let machine = the_machine();
    let ciphers = machine.ciphers.clone();
    let report = run_with(
        &the_script_of_the_h2_that_loads_with_the_password(
            THE_CONTAINER_OF_THE_H2_WITH_THE_PASSWORD,
            "\"secret\"",
        ),
        ahk::dialect::h2(),
        machine,
    );
    assert!(!report.ok, "the h2 raises the reason");
    assert_eq!(
        report.error.as_deref(),
        Some("ObjLoad: Password mismatch.")
    );
    let ciphers = ciphers.borrow();
    assert_eq!(ciphers.len(), 1, "the load deciphers once");
    assert_eq!(ciphers[0].0, "secret", "the password the script named");
    assert!(!ciphers[0].1, "the load deciphers");
    assert_eq!(
        ciphers[0].2,
        &THE_CONTAINER_OF_THE_H2_WITH_THE_PASSWORD[20..],
        "the machine is given the 48 bytes the head names"
    );
}
