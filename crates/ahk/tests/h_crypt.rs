//! The cipher of the AHK_H that the phase H6 carries, against a fake
//! desktop: the parameters of `CryptAES` under the two gates.
//!
//! The bytes of the cipher are the ones of the CryptoAPI of Windows, and they
//! are measured on the machine itself in `crates/ahk-box/src/windows/machine.rs`
//! against the vectors of the binaries of the fork. What is measured here is
//! what the handler does with the parameters and with the answer: the
//! semantics of the binaries of the v1-H (1.1.37.02) and of the v2-H
//! (2.0-beta.1), read through the MCP server of the headless builds.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop whose cipher answers what the test says it answers.
#[derive(Debug, Default)]
struct Fake {
    /// The calls, in the order they came: the size of the memory, the
    /// password, whether it encrypts and the number of the algorithm.
    calls: Vec<(usize, String, bool, u32)>,
    /// The size the cipher answers, or `None` when the key cannot be
    /// derived.
    answer: Option<u32>,
    /// Whether the machine refuses to cipher at all.
    refuses: bool,
    /// The sizes of the blocks the tree wrote into the memory of the
    /// machine, in the order they came.
    written: Vec<usize>,
}

impl Fake {
    /// A desktop whose cipher answers the size and writes `0x5A` everywhere.
    fn answering(size: u32) -> Self {
        Self {
            answer: Some(size),
            ..Self::default()
        }
    }

    /// A desktop whose key cannot be derived.
    fn without_a_key() -> Self {
        Self::default()
    }
}

impl Clipboard for Fake {
    /// The memory of the machine is a block of zeros of the size the call
    /// asks for: the tree reads it and cannot grow it.
    fn read_memory(&mut self, _address: i64, size: i64) -> Result<Vec<u8>, String> {
        Ok(vec![0u8; size.max(0) as usize])
    }
}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Ok(())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        Err(format!("the file {path} is not there"))
    }

    fn append_file(
        &mut self,
        _path: &str,
        _bytes: &[u8],
        _mark: &[u8],
    ) -> Result<String, String> {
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
    fn crypt_aes(
        &mut self,
        data: &mut Vec<u8>,
        password: &str,
        encrypt: bool,
        algorithm: u32,
    ) -> Result<Option<u32>, String> {
        if self.refuses {
            return Err("this desktop has no AES of the machine to cipher with".to_string());
        }
        self.calls
            .push((data.len(), password.to_string(), encrypt, algorithm));
        let Some(size) = self.answer else {
            return Ok(None);
        };
        // The encryption is given sixteen bytes more than the data has.
        if encrypt {
            data.resize(data.len() + 16, 0);
        }
        for byte in data.iter_mut() {
            *byte = 0x5A;
        }
        Ok(Some(size))
    }
}

impl Native for Fake {
    fn the_memory_is_written(&mut self, _address: u64, bytes: &[u8]) -> bool {
        self.written.push(bytes.len());
        true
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

/// Run a script of the dialect against the desktop, and answer the report
/// with the desktop.
fn run(source: &str, dialect: &'static dyn Dialect, desktop: &mut Fake) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    Some(
        Runtime::new(desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The output line of the report.
fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

#[test]
fn the_memory_of_the_v1_is_ciphered_in_place_and_the_answer_is_the_size() {
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
NumPut(1, &buf, 0, \"UChar\")\n\
n := CryptAES(&buf, 16, \"senha\", 1, 128)\n\
FileAppend, % n \"|\" NumGet(&buf, 0, \"UChar\") \"|\" NumGet(&buf, 31, \"UChar\"), *\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "32|90|90");
    // The cipher was given the sixteen bytes of the data, the password, the
    // flag and the number of the algorithm.
    assert_eq!(
        desktop.calls,
        vec![(16, "senha".to_string(), true, 128)]
    );
}

#[test]
fn the_key_that_cannot_be_derived_answers_the_empty_text_and_writes_nothing() {
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
NumPut(1, &buf, 0, \"UChar\")\n\
n := CryptAES(&buf, 16, \"senha\", 1, 64)\n\
FileAppend, % \"[\" n \"]|\" NumGet(&buf, 0, \"UChar\"), *\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "[]|1");
    // 64 is no length of a key: the number reaches the machine as it is.
    assert_eq!(desktop.calls[0].3, 64);
}

#[test]
fn a_machine_that_cannot_cipher_is_refused_with_its_reason() {
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
n := CryptAES(&buf, 16, \"senha\")\n\
FileAppend, % n, *\n";
    let mut desktop = Fake::answering(32);
    desktop.refuses = true;
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(!report.ok, "the call is refused");
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop has no AES of the machine to cipher with")
    );
}

#[test]
fn the_algorithm_is_the_number_the_script_wrote() {
    // 128 and 192 name their own AES, every other number is the AES of 256
    // with that number as the length of the key; a text that is no number
    // is 0, and the number that is left out is 256.
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
CryptAES(&buf, 16, \"senha\", 1, 64)\n\
CryptAES(&buf, 16, \"senha\", 1, 300)\n\
CryptAES(&buf, 16, \"senha\", 1, \"abc\")\n\
CryptAES(&buf, 16, \"senha\", 1, 65536)\n\
CryptAES(&buf, 16, \"senha\", 1, \"0x80\")\n\
CryptAES(&buf, 16, \"senha\", 1, 128.7)\n\
CryptAES(&buf, 16, \"senha\")\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    let algorithms: Vec<u32> = desktop.calls.iter().map(|call| call.3).collect();
    assert_eq!(algorithms, vec![64, 300, 0, 65_536, 128, 128, 256]);
}

#[test]
fn the_flag_is_the_truth_of_the_v1() {
    // `TokenToBOOL` of the v1: a number is true when it is not zero, a text
    // is true when it is not empty. The tree hands the handler a value, and
    // a number of the v1 arrives as the text of it, so the literal `"0"` is
    // read as the number it holds: it is the one answer that is not the one
    // of the fork, which encrypts there.
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
CryptAES(&buf, 16, \"senha\", \"0\", 128)\n\
CryptAES(&buf, 16, \"senha\", \"\", 128)\n\
CryptAES(&buf, 16, \"senha\", \"false\", 128)\n\
CryptAES(&buf, 16, \"senha\", 0, 128)\n\
CryptAES(&buf, 16, \"senha\", 1, 128)\n\
CryptAES(&buf, 16, \"senha\", 2, 128)\n\
CryptAES(&buf, 16, \"senha\", 0.5, 128)\n\
CryptAES(&buf, 16, \"senha\")\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    let flags: Vec<bool> = desktop.calls.iter().map(|call| call.2).collect();
    assert_eq!(flags, vec![false, false, true, false, true, true, true, true]);
}

#[test]
fn a_size_that_is_no_number_is_zero() {
    // `TokenToInt64` of a text that is no number is 0, and nothing is
    // raised: the fork ciphers no byte and answers the size of the padding.
    let source = "\
VarSetCapacity(buf, 64, 0)\n\
CryptAES(&buf, \"abc\", \"senha\", 1, 128)\n\
CryptAES(&buf, \"\", \"senha\", 1, 128)\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    let sizes: Vec<usize> = desktop.calls.iter().map(|call| call.0).collect();
    assert_eq!(sizes, vec![0, 0]);
}

#[test]
fn the_memory_that_cannot_take_the_result_is_refused() {
    // The page says to make the buffer sixteen bytes larger than the data;
    // the fork writes past the memory when it is not, and the tree refuses.
    let source = "\
VarSetCapacity(buf, 16, 0)\n\
n := CryptAES(&buf, 16, \"senha\", 1, 128)\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(!report.ok, "the memory of sixteen bytes takes no result of 32");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .starts_with("CryptAES: the memory did not take the result of 32 bytes."),
        "{:?}",
        report.error
    );
}

#[test]
fn the_memory_of_the_machine_is_not_grown_by_the_tree() {
    // An address the tree does not know is memory of the machine: the fork
    // writes `size + 16` bytes into it, and the tree refuses when the
    // result is longer than the data it was given.
    let source = "\
n := CryptAES(100000, 16, \"senha\", 1, 128)\n\
FileAppend, % n, *\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("CryptAES loads");
    assert!(!report.ok, "the memory of sixteen bytes takes no result of 32");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .starts_with("CryptAES: the memory did not take the result of 32 bytes."),
        "{:?}",
        report.error
    );
    assert!(desktop.written.is_empty(), "nothing is written into it");
}

#[test]
fn the_buffer_form_of_the_v2_answers_a_new_buffer() {
    let source = "\
buf := Buffer(16, 0)\n\
r := CryptAES(buf, \"senha\", 1, 128)\n\
FileAppend(r.Size \"|\" NumGet(r.Ptr, 0, \"UChar\") \"|\" NumGet(buf.Ptr, 0, \"UChar\"), \"*\")\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    // The answer is a `Buffer` of the size the cipher left, and the source
    // is left alone.
    assert_eq!(line(&report, 0), "32|90|0");
    assert_eq!(desktop.calls, vec![(16, "senha".to_string(), true, 128)]);
}

#[test]
fn the_address_form_of_the_v2_takes_the_size_and_the_password_after_it() {
    let source = "\
buf := Buffer(16, 0)\n\
r := CryptAES(buf.Ptr, 16, \"senha\")\n\
FileAppend(r.Size, \"*\")\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "32");
    // The flag and the algorithm are the ones the fork takes by itself:
    // it encrypts, with the AES of 256.
    assert_eq!(desktop.calls, vec![(16, "senha".to_string(), true, 256)]);
}

#[test]
fn the_text_form_of_the_v2_reads_the_memory_of_the_text() {
    // `TokenIsPureNumeric` is false of the first parameter, and the fork
    // reads the units of the string itself.
    let source = "\
r := CryptAES(\"0123456789abcdef\", 16, \"senha\", 1, 128)\n\
FileAppend(r.Size, \"*\")\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "32");
    assert_eq!(desktop.calls[0].0, 16);
}

#[test]
fn the_flag_of_the_v2_is_the_truth_of_the_v2() {
    // `ParamIndexToOptionalBOOL(2, TRUE)`: the text `"0"` is the number it
    // holds, and `"false"` is a text that is no number, which is true.
    let source = "\
buf := Buffer(16, 0)\n\
CryptAES(buf, \"senha\", \"0\", 128)\n\
CryptAES(buf, \"senha\", \"\", 128)\n\
CryptAES(buf, \"senha\", \"false\", 128)\n\
CryptAES(buf, \"senha\", 0, 128)\n\
CryptAES(buf, \"senha\", 1, 128)\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    let flags: Vec<bool> = desktop.calls.iter().map(|call| call.2).collect();
    assert_eq!(flags, vec![false, false, true, false, true]);
}

#[test]
fn the_failure_of_the_v2_is_the_empty_text() {
    let source = "\
buf := Buffer(16, 0)\n\
r := CryptAES(buf, \"senha\", 1, 64)\n\
FileAppend(\"[\" r \"]|\" Type(r), \"*\")\n";
    let mut desktop = Fake::without_a_key();
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "[]|String");
}

#[test]
fn a_size_the_cipher_left_that_the_memory_does_not_hold_is_refused() {
    // A decryption that failed leaves a `DWORD` no memory has, and the fork
    // answers a `Buffer` of that size over memory that is shorter.
    let source = "\
buf := Buffer(16, 0)\n\
r := CryptAES(buf, \"senha\", 0, 128)\n\
FileAppend(r.Size, \"*\")\n";
    let mut desktop = Fake::answering(4_294_967_098);
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(!report.ok, "the answer is refused");
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or_default()
            .starts_with("CryptAES: the cipher answered a size of 4294967098 bytes"),
        "{:?}",
        report.error
    );
}

#[test]
fn the_address_form_of_the_v2_without_a_password_is_refused() {
    // The binary reads a parameter that is not there: one run answered a
    // buffer and the next one read memory that is not the script's.
    let source = "\
buf := Buffer(16, 0)\n\
r := CryptAES(buf.Ptr, 16)\n";
    let mut desktop = Fake::answering(32);
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("CryptAES loads");
    assert!(!report.ok, "the call is refused");
    assert_eq!(
        report.error.as_deref(),
        Some("CryptAES: Parameter #3 is required when the first parameter is no Buffer.")
    );
}
