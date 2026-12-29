//! The `File` class.
//!
//! A file is an open file on the disk. The box can serve this one: it
//! is the class that touches the machine.
//!
//! The class does no I/O of its own: it asks the desktop for the bytes
//! and it keeps the handle, the position and the encoding of the file
//! in the property table of the object, under one key.
//!
//! The text of a file is the code page of the machine, or UTF-8, or
//! UTF-16: the three encodings the runtime carries. An encoding it does
//! not carry is a failure with the reason, and not a text that is
//! written in the wrong bytes.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::classes::buffer;
use crate::classes::enumerator;
use crate::classes::object_with;
use crate::runtime::{
    Object, Runtime, RuntimeError, RuntimeFailure, SharedCell, TypeName, Value, expected_number, expected_type,
    put,
};

/// The key the state of a file lives under.
///
/// The key has a space in it, so that a script cannot reach the inside
/// of a file by name.
const STATE: &str = "file state";

/// The class of the object that carries the state of a file.
const STATE_CLASS: &str = "file-state";

/// The properties of a file.
const PROPERTIES: [&str; 5] = ["pos", "length", "ateof", "encoding", "handle"];

/// The methods of a file.
///
/// The binary of v2.0.19 has no other: a file is not made again, and it
/// has no unsigned number of sixty-four bits.
const METHODS: [&str; 35] = [
    "read",
    "readline",
    "readchar",
    "readuchar",
    "readshort",
    "readushort",
    "readint",
    "readuint",
    "readint64",
    "readfloat",
    "readdouble",
    "write",
    "writeline",
    "writechar",
    "writeuchar",
    "writeshort",
    "writeushort",
    "writeint",
    "writeuint",
    "writeint64",
    "writefloat",
    "writedouble",
    "rawread",
    "rawwrite",
    "seek",
    "close",
    "ownprops",
    "hasownprop",
    "defineprop",
    "deleteprop",
    "getownpropdesc",
    "hasprop",
    "hasmethod",
    "getmethod",
    "hasbase",
];

/// The handle of a file that is closed.
const CLOSED: i64 = -1;

/// The handle of the console of the machine.
///
/// The star is the name of the standard output and of the standard
/// input, and v2 opens them as files.
const CONSOLE: i64 = -2;

/// The handle of standard error (`**`).
const STDERR: i64 = -3;

/// How many bytes are read at a time when a line is looked for.
const CHUNK: i64 = 4096;

/// The state of a file: the handle, the position, the encoding and the
/// mode it was opened with.
struct File {
    handle: i64,
    pos: i64,
    encoding: Encoding,
    mode: String,
    /// The last character written, for the translation of the CRLF of the
    /// v1 across two writes.
    last_write: char,
}

impl File {
    /// The access of the mode: the letter of it, without the flags.
    fn access(&self) -> Option<&'static str> {
        match crate::files::the_mode_of_a_file(&self.mode) {
            Some(crate::files::TheModeOfAFile::ByPath { access, .. }) => Some(access),
            _ => None,
        }
    }

    /// Whether the file may be read.
    ///
    /// The access comes first in the mode: the denial of a sharing and the
    /// flags do not give the file an access it does not have.
    fn can_read(&self) -> bool {
        self.access().is_some_and(|access| access.contains('r'))
    }

    /// Whether the file may be written.
    fn can_write(&self) -> bool {
        self.access()
            .is_some_and(|access| access.contains('w') || access.contains('a'))
    }

    /// Whether the CRLF of the read becomes a LF (the `\n` flag).
    fn eol_crlf(&self) -> bool {
        self.mode.contains('\n')
    }

    /// Whether an orphan carriage return becomes a line feed (the `\r` flag).
    fn eol_orphan_cr(&self) -> bool {
        self.mode.contains('\r')
    }

    /// The text with the ends of the lines of the write of the v1.
    ///
    /// Read in the source of v1.1.37.02 (`TextIO.cpp`, `TextStream::Write`):
    /// the `\n` flag puts a carriage return before every line feed that has
    /// none before it, and the carriage return of the previous write counts.
    fn the_text_of_the_write(&mut self, text: &str) -> String {
        let mut out = String::new();
        for character in text.chars() {
            if character == '\n' && self.last_write != '\r' {
                out.push('\r');
            }
            out.push(character);
            self.last_write = character;
        }
        out
    }
}

/// The encodings the runtime carries.
///
/// The code page of the machine is one of them: it is the encoding of
/// the files when the script does not say which one it wants, and it is
/// the code page of the machine where the dialect was measured.
///
/// The raw files have no byte order mark: the suffix of their name says
/// so.
#[derive(Clone, Copy)]
pub(crate) enum Encoding {
    /// The code page of the machine.
    Cp1252,
    /// The code page of central Europe (v1 `FileEncoding, CP1250`).
    Cp1250,
    /// A code page of the machine, the number of it: the `CP437` of the
    /// OEM of the United States, and the others that the machine knows.
    CodePage(u32),
    /// The text of v2, in UTF-8.
    Utf8 { raw: bool },
    /// The text of v2, in UTF-16.
    Utf16 { raw: bool },
}

/// The object a `File` makes.
/// The names a file answers: its properties and its methods.
pub(crate) fn names() -> Vec<&'static str> {
    PROPERTIES.iter().chain(METHODS.iter()).copied().collect()
}

/// Open a file, and answer the object of it.
///
/// The class of v2 is not made: `File(...)` answers "Invalid base.". The
/// file is made by the `FileOpen` built-in, and this is what it asks.
pub(crate) fn open_file(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let file = open(arguments, rt, line)?;
    Ok(object_with("file", vec![(STATE, stored(&file))]))
}

/// A method of a `File`.
///
/// `None` means the method is not one of this class's: the runtime then
/// says the value has no such method.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let method = method.to_lowercase();
    // The member that the KeySharp extension adds: none of its names is a
    // method of the v2.
    if rt
        .dialect()
        .carries_the_member_of_the_extension("file", &method)
    {
        if method == "flush" {
            // The writes of a file of this runtime reach the disk as the
            // statements write them, so there is nothing to flush: the
            // answer is the empty text, the way the writes answer.
            return Some(Ok(Value::Text("".into())));
        }
        return None;
    }
    match method.as_str() {
        "read" => Some(read_text(this, arguments, rt, line)),
        "readline" => Some(read_line(this, rt, line)),
        "readchar" => Some(read_number(rt, this, 1, line, |bytes| {
            Value::Int(bytes[0] as i8 as i64)
        })),
        "readuchar" => Some(read_number(rt, this, 1, line, |bytes| {
            Value::Int(bytes[0] as i64)
        })),
        "readshort" => Some(read_number(rt, this, 2, line, |bytes| {
            Value::Int(little(bytes) as u16 as i16 as i64)
        })),
        "readushort" => Some(read_number(rt, this, 2, line, |bytes| {
            Value::Int(little(bytes) as u16 as i64)
        })),
        "readint" => Some(read_number(rt, this, 4, line, |bytes| {
            Value::Int(little(bytes) as u32 as i32 as i64)
        })),
        "readuint" => Some(read_number(rt, this, 4, line, |bytes| {
            Value::Int(little(bytes) as u32 as i64)
        })),
        "readint64" => Some(read_number(rt, this, 8, line, |bytes| {
            Value::Int(little(bytes) as i64)
        })),
        "readuint64" if rt.dialect().policy().runtime.file_object_legacy_v1_api => Some(read_number(rt, this, 8, line, |bytes| {
            Value::Int(little(bytes) as i64)
        })),
        "readptr" | "readuintptr" if rt.dialect().policy().runtime.file_object_legacy_v1_api => {
            Some(read_number(rt, this, 8, line, |bytes| {
                Value::Int(little(bytes) as i64)
            }))
        }
        "readfloat" => Some(read_number(rt, this, 4, line, |bytes| {
            Value::Float(f32::from_bits(little(bytes) as u32) as f64)
        })),
        "readdouble" => Some(read_number(rt, this, 8, line, |bytes| {
            Value::Float(f64::from_bits(little(bytes)))
        })),
        "write" => Some(write_text(this, arguments, rt, line)),
        "writeline" => Some(write_line(this, arguments, rt, line)),
        "writechar" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFF, 1)
        })),
        "writeuchar" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFF, 1)
        })),
        "writeshort" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFFFF, 2)
        })),
        "writeushort" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFFFF, 2)
        })),
        "writeint" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFFFF_FFFF, 4)
        })),
        "writeuint" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64 & 0xFFFF_FFFF, 4)
        })),
        "writeint64" => Some(write_int(rt, this, arguments, line, |value| {
            little_bytes(value as u64, 8)
        })),
        "writeuint64" | "writeptr" | "writeuintptr" if rt.dialect().policy().runtime.file_object_legacy_v1_api => {
            Some(write_int(rt, this, arguments, line, |value| {
                little_bytes(value as u64, 8)
            }))
        }
        "writefloat" => Some(write_number(rt, this, arguments, line, |value| {
            float_bytes(value, true)
        })),
        "writedouble" => Some(write_number(rt, this, arguments, line, |value| {
            float_bytes(value, false)
        })),
        "rawread" => Some(raw_read(this, arguments, rt, line)),
        "rawwrite" => Some(raw_write(this, arguments, rt, line)),
        "seek" => Some(seek(this, arguments, rt, line)),
        "position" | "tell" | "pos" if rt.dialect().policy().runtime.file_object_legacy_v1_api => {
            Some(seek(this, arguments, rt, line))
        }
        "close" => Some(close(this, rt, line)),
        // The methods of the base object are answered here too: the
        // runtime knows nothing of the class types of the runtime.
        _ => base_method(&method, this, arguments, rt, line),
    }
}

/// A property of a `File`.
///
/// `None` means the name is not a property of this class: the runtime
/// then looks in the property table of the object.
pub(crate) fn property(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    match name.to_lowercase().as_str() {
        "pos" => Some(state(this, line).map(|file| {
            // v2 answers minus one when the file is closed.
            Value::Int(if is_closed(&file) { -1 } else { file.pos })
        })),
        "position" if rt.dialect().policy().runtime.file_object_legacy_v1_api => Some(state(this, line).map(|file| {
            Value::Int(if is_closed(&file) { -1 } else { file.pos })
        })),
        "length" => Some(length(rt, this, line)),
        "ateof" => Some(at_eof(rt, this, line)),
        "encoding" => {
            Some(state(this, line).map(|file| Value::Text(file.encoding.name().into())))
        }
        "handle" => Some(state(this, line).map(|file| Value::Int(file.handle))),
        _ => None,
    }
}

/// A property of a `File` that is written.
///
/// `None` means the class does not own the name: the runtime then
/// writes it in the property table of the object.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    match name.to_lowercase().as_str() {
        "pos" => Some(set_pos(this, value, rt, line)),
        "position" if rt.dialect().policy().runtime.file_object_legacy_v1_api => Some(set_pos(this, value, rt, line)),
        "length" => Some(set_length(rt, this, value, line)),
        "encoding" => Some(set_encoding(this, value, line)),
        _ => None,
    }
}

/// The item of a `File`: the `__Item` of the class.
///
/// `None` means the class has no `__Item` of its own.
pub(crate) fn item(
    _key: &Value,
    _this: &Value,
    _rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    None
}

// -- the state ------------------------------------------------------------------

/// The failure of a file, with the line the script was on.
///
/// The reason of the machine carries the code of the system at its end,
/// and v2 puts it in front.
fn fail(message: impl Into<String>, line: u32) -> RuntimeFailure {
    let message = message.into();
    RuntimeFailure::Error(RuntimeError {
        message: the_reason_of_the_machine(&message),
        line,
    })
}

/// The reason of the machine, the way v2 writes it.
///
/// v2 puts the code of the system in front of what it says: "(2) The
/// system cannot find the file specified."
fn the_reason_of_the_machine(reason: &str) -> String {
    let Some(without_the_bracket) = reason.strip_suffix(')') else {
        return reason.to_string();
    };
    let Some((message, number)) = without_the_bracket.rsplit_once(" (os error ") else {
        return reason.to_string();
    };
    match number.parse::<i64>() {
        Ok(number) => format!("({number}) {message}"),
        Err(_) => reason.to_string(),
    }
}

/// The whole number an argument holds.
///
/// A float is truncated, the way AutoHotkey truncates it.
fn whole(value: &Value, line: u32) -> Result<i64, RuntimeFailure> {
    match value {
        Value::Int(number) => Ok(*number),
        Value::Float(number) => Ok(*number as i64),
        other => Err(fail(
            expected_type(TypeName::Integer, other.type_name()),
            line,
        )),
    }
}

/// The number an argument of a method of the `File` holds in the v1.
///
/// Read in the source of v1.1.37.02 (`script_expression.cpp`,
/// `TokenToInt64`): the number of the expression, the float cut down to a
/// whole number, and the text read from its front -- the sign, the hex and
/// the digits -- with the zero for a text that holds no number.
fn the_number_of_an_argument_of_the_v1(value: &Value, rt: &Runtime<'_>) -> i64 {
    match value {
        Value::Int(number) => *number,
        Value::Float(number) => *number as i64,
        Value::Text(text) => {
            crate::core_ops::parsing::the_whole_number_at_the_start_of_a_text(text.as_str()).unwrap_or(0)
        }
        other => {
            let text = other.to_text_in(rt);
            crate::core_ops::parsing::the_whole_number_at_the_start_of_a_text(&text).unwrap_or(0)
        }
    }
}

/// The number an argument holds: the strict integer of v2 and the number of
/// the v1.
fn whole_in(value: &Value, rt: &Runtime<'_>, line: u32) -> Result<i64, RuntimeFailure> {
    if rt.dialect().policy().runtime.file_object_legacy_v1_api {
        Ok(the_number_of_an_argument_of_the_v1(value, rt))
    } else {
        whole(value, line)
    }
}

/// The number an argument holds.
fn number(value: &Value, line: u32) -> Result<f64, RuntimeFailure> {
    value
        .to_number_strict()
        .map_err(|_| fail(expected_number(value), line))
}

/// The state of a file, as the object holds it.
fn state(this: &Value, line: u32) -> Result<File, RuntimeFailure> {
    let Value::Object(object) = this else {
        return Err(fail("this value is not a file.", line));
    };
    let inner = match object.borrow().value_of(STATE) {
        Some(Value::Object(inner)) => inner.clone(),
        _ => return Err(fail("this value is not a file.", line)),
    };
    let inner = inner.borrow();
    let handle = inner
        .value_of("handle")
        .and_then(|value| value.to_number())
        .unwrap_or(CLOSED as f64) as i64;
    let pos = inner
        .value_of("pos")
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i64;
    let mode = inner
        .value_of("mode")
        .map(|value| value.to_text())
        .unwrap_or_else(|| "rw".to_string());
    let encoding = match inner.value_of("encoding") {
        Some(value) => Encoding::of(&value.to_text()).map_err(|reason| fail(reason, line))?,
        None => Encoding::of(crate::files::encoding()).map_err(|reason| fail(reason, line))?,
    };
    let last_write = inner
        .value_of("last_write")
        .and_then(|value| value.to_number())
        .map(|code| char::from_u32(code as u32).unwrap_or('\0'))
        .unwrap_or('\0');
    Ok(File {
        handle,
        pos,
        encoding,
        mode,
        last_write,
    })
}

/// The state of a file, as the property table holds it.
fn stored(file: &File) -> Value {
    object_with(
        STATE_CLASS,
        vec![
            ("handle", Value::Int(file.handle)),
            ("pos", Value::Int(file.pos)),
            ("encoding", Value::Text(file.encoding.name().into())),
            ("mode", Value::Text(file.mode.clone().into())),
            ("last_write", Value::Int(file.last_write as u32 as i64)),
        ],
    )
}

/// Put the state back into the object.
fn restore(this: &Value, file: &File) {
    let Value::Object(object) = this else { return };
    put(&mut object.borrow_mut().properties, STATE, stored(file));
}

/// Whether the file is closed.
///
/// A file that is closed has no handle, and v2 answers the operations on
/// it with a value and not with a failure.
fn is_closed(file: &File) -> bool {
    file.handle == CLOSED
}

/// Whether the file is the console of the machine.
fn is_console(file: &File) -> bool {
    file.handle == CONSOLE
}

/// Whether the file is standard error (`**`).
fn is_stderr(file: &File) -> bool {
    file.handle == STDERR
}

/// Whether the file targets standard output (`*`) or standard error (`**`).
fn is_stdio(file: &File) -> bool {
    is_console(file) || is_stderr(file)
}

/// Write raw encoded bytes to the standard output or standard error buffer.
fn write_to_stdio_bytes(rt: &mut Runtime, file: &File, bytes: &[u8], encoding: Encoding) {
    let text = match decode(bytes, encoding) {
        Ok((text, _)) => text,
        Err(_) => String::new(),
    };
    write_to_stdio_text(rt, file, text);
}

/// Write UTF-8 text to standard output (`*`) or standard error (`**`).
fn write_to_stdio_text(rt: &mut Runtime, file: &File, text: String) {
    if is_stderr(file) {
        rt.write_to_stderr(text);
    } else {
        rt.write_to_the_console(text);
    }
}

/// The bytes of the file at a place in it.
fn read_at(
    rt: &mut Runtime,
    handle: i64,
    pos: i64,
    count: i64,
    line: u32,
) -> Result<Vec<u8>, RuntimeFailure> {
    rt.desktop()
        .read_file_at(handle, pos, count)
        .map_err(|reason| fail(reason, line))
}

/// Open a file and answer the state of it.
fn open(arguments: &[Value], rt: &mut Runtime, line: u32) -> Result<File, RuntimeFailure> {
    let path = match arguments.first() {
        Some(value) => value.to_text(),
        None => return Err(fail("the file needs a path.", line)),
    };
    let mode = match arguments.get(1) {
        Some(value) => {
            // The mode of v2 may be the flags of the machine, and the
            // tree does not carry them: the flags are the numbers of the
            // machine, and the tree opens the file by the spelling of
            // the access.
            //
            // Measured on the binary of v2.0.33: the `FileOpen(path, 1)`
            // Measured on v2.0.33 and v1.1.37.02 (`TextIO.h` / `TextIO.cpp`):
            // numeric flags encode access in bits 0..=1 (0=r, 1=w, 2=a, 3=rw),
            // EOL translation in 0x04 (`n) and 0x08 (`r), sharing in
            // 0x100/0x200/0x400, and handle mode in 0x10000000.
            if matches!(value.type_name(), TypeName::Integer | TypeName::Float) {
                let flags = whole_in(value, rt, line)? as u32;
                if flags & 0x1000_0000 != 0 {
                    return Err(fail(
                        "this runtime does not open a file from a handle yet.",
                        line,
                    ));
                }
                mode_from_numeric_flags(flags)
            } else {
                value.to_text()
            }
        }
        None => "r".to_string(),
    };
    // The mode of v2 is the access of the file and the sharing that the
    // file does not have, and the grammar of it is the one of the source
    // of v2.0.33.
    let parsed = match crate::files::the_mode_of_a_file(&mode) {
        Some(parsed) => parsed,
        None => return Err(fail("Invalid parameter(s).", line)),
    };
    // The access `h` is a handle of the machine, and the tree does not
    // open a file from a handle.
    let crate::files::TheModeOfAFile::ByPath { access, .. } = &parsed else {
        return Err(fail(
            "this runtime does not open a file from a handle yet.",
            line,
        ));
    };
    let kind = access.to_string();
    // The file is opened with the encoding of the script when the
    // script does not say which one it wants.
    let encoding = match arguments.get(2) {
        Some(value) => Encoding::of(&value.to_text()).map_err(|reason| fail(reason, line))?,
        None => Encoding::of(crate::files::encoding()).map_err(|reason| fail(reason, line))?,
    };
    // The star is the console of the machine: `*` for stdout and `**` for stderr.
    if path == "*" || path == "**" {
        return Ok(File {
            handle: if path == "**" { STDERR } else { CONSOLE },
            pos: 0,
            encoding,
            mode,
            last_write: '\0',
        });
    }
    let handle = rt
        .desktop()
        .open_file(&path, &crate::files::the_canonical_mode_of_a_file(&parsed))
        .map_err(|reason| fail(reason, line))?;
    // A file that is opened to be appended to starts at its end.
    let pos = if kind == "a" {
        rt.desktop()
            .file_size(handle)
            .map_err(|reason| fail(reason, line))?
    } else {
        0
    };
    let mut file = File {
        handle,
        pos,
        encoding,
        mode,
        last_write: '\0',
    };
    // The bytes of the file decide the encoding of it: a file that
    // begins with a byte order mark is read with the encoding of that
    // mark, whatever the script asked for. The desktop that cannot read
    // the head of the file keeps the encoding of the script.
    if (kind.contains('r') || kind == "a")
        && let Ok(bytes) = read_at(rt, handle, 0, 3, line)
            && let Some((encoding, at)) = Encoding::detect(&bytes) {
                file.encoding = encoding;
                if file.pos == 0 {
                    file.pos = at as i64;
                }
            }
    // The mark of the encoding is written when the file is written from
    // its start. The raw files have none.
    if (kind == "w" || kind == "a") && file.pos == 0
        && let Some(mark) = file.encoding.mark() {
            write_bytes(rt, &mut file, &mark, line)?;
        }
    Ok(file)
}

/// `Read`: the text of the file at its position.
fn read_text(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    let count = match arguments.first() {
        Some(value) => Some(whole_in(value, rt, line)?),
        None => None,
    };
    let text = read_chars(rt, &mut file, count, line)?;
    restore(this, &file);
    Ok(Value::Text(text.into()))
}

/// The text of the file at its position, and the position moves on.
fn read_chars(
    rt: &mut Runtime,
    file: &mut File,
    count: Option<i64>,
    line: u32,
) -> Result<String, RuntimeFailure> {
    // v2 answers an empty text when the file is closed, and when it
    // was opened to be written. The console has no more to give: the
    // standard input of the tree is the script itself.
    if is_closed(file) || is_console(file) || !file.can_read() {
        return Ok(String::new());
    }
    let handle = file.handle;
    if rt.dialect().policy().runtime.file_object_legacy_v1_api
        && let Some(count) = count
        && (count < 0 || count as u32 == u32::MAX)
    {
        // The `Read` of the v1 with the length -1 -- or with any length
        // that the unsigned integer of the source cannot take -- answers
        // the empty text and does not move the file (`TextIO.cpp`,
        // `FileObject::Invoke`, `case Read`).
        return Ok(String::new());
    }
    // Both v1 and v2 translate the ends of the lines when the mode carries
    // the `\n` or the `\r` flag (`TextStream::Read`).
    if file.eol_crlf() || file.eol_orphan_cr() {
        if let Some(count) = count
            && count < 0
        {
            return Err(fail("the count of characters cannot be negative.", line));
        }
        let size = rt
            .desktop()
            .file_size(handle)
            .map_err(|reason| fail(reason, line))?;
        let bytes = read_at(rt, handle, file.pos, (size - file.pos).max(0), line)?;
        let (text, used) = decode(&bytes, file.encoding).map_err(|reason| fail(reason, line))?;
        let limit = count.map(|count| count as usize);
        let (out, source_chars) =
            translate_read_text(&text, file.eol_crlf(), file.eol_orphan_cr(), limit);
        let consumed = match limit {
            Some(_) => {
                let at = text
                    .char_indices()
                    .nth(source_chars)
                    .map(|(at, _)| at)
                    .unwrap_or(text.len());
                encode(&text[..at], file.encoding).len().min(used)
            }
            None => used,
        };
        file.pos += consumed as i64;
        return Ok(out);
    }
    let (text, used) = match count {
        Some(count) => {
            if count < 0 {
                return Err(fail("the count of characters cannot be negative.", line));
            }
            // A character is at most four bytes, and a UTF-16 one is
            // two: the read is wide enough for what was asked for.
            let mut wide = match file.encoding {
                // A character of the code page is one byte.
                Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) => count,
                Encoding::Utf8 { .. } => count.saturating_mul(4),
                Encoding::Utf16 { .. } => count.saturating_mul(2),
            };
            // Clamp read width to remaining file size so a large count (e.g. from
            // `f.Read(10000000000)`) does not attempt an unbounded OOM allocation.
            let size = rt
                .desktop()
                .file_size(handle)
                .map_err(|reason| fail(reason, line))?;
            let remaining = size.saturating_sub(file.pos).max(0);
            wide = wide.min(remaining);
            let bytes = read_at(rt, handle, file.pos, wide, line)?;
            let (text, used) =
                decode(&bytes, file.encoding).map_err(|reason| fail(reason, line))?;
            match file.encoding {
                // The characters of a UTF-8 text are counted by the
                // bytes they take, so the cut is where the text says.
                Encoding::Utf8 { .. } => {
                    let (text, used) = take(&text, count as usize);
                    (text, used)
                }
                // A character of a single-byte code page already used one source
                // byte per character; return `used` directly rather than its
                // re-encoded UTF-8 byte count.
                Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) => (text, used),
                // A UTF-16 character is two bytes, and the read was
                // wide enough for the units that were asked for.
                Encoding::Utf16 { .. } => (text, used),
            }
        }
        None => {
            let size = rt
                .desktop()
                .file_size(handle)
                .map_err(|reason| fail(reason, line))?;
            let bytes = read_at(rt, handle, file.pos, (size - file.pos).max(0), line)?;
            decode(&bytes, file.encoding).map_err(|reason| fail(reason, line))?
        }
    };
    file.pos += used as i64;
    Ok(text)
}

/// `ReadLine`: the line of the file at its position.
fn read_line(this: &Value, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    // v2 answers an empty text when the file is closed, and when it
    // was opened to be written. The console has no more to give: the
    // standard input of the tree is the script itself.
    if is_closed(&file) || is_console(&file) || !file.can_read() {
        return Ok(Value::Text("".into()));
    }
    let handle = file.handle;
    let is_v1 = rt.dialect().policy().runtime.file_object_legacy_v1_api;
    let translated = is_v1 && (file.eol_crlf() || file.eol_orphan_cr());
    let mut raw: Vec<u8> = Vec::new();
    let text = loop {
        let bytes = read_at(rt, handle, file.pos + raw.len() as i64, CHUNK, line)?;
        let at_end = bytes.is_empty();
        raw.extend_from_slice(&bytes);
        let end = if is_v1 {
            if translated {
                line_end_of_the_v1(&raw, file.encoding, file.eol_orphan_cr(), at_end)
                    .map(|after| (after, after))
            } else {
                line_of(&raw, file.encoding)
            }
        } else {
            // Measured on v2.0.33: `File.ReadLine()` always splits on `\r\n`,
            // `\n`, or standalone `\r`, and strips the line ending regardless
            // of whether `` `r `` / `` `n `` mode flags were given.
            line_of_v2(&raw, file.encoding, at_end)
        };
        match end {
            Some((end, after)) => {
                let slice = if is_v1 {
                    &raw[..after]
                } else {
                    &raw[..end]
                };
                let (text, _) =
                    decode(slice, file.encoding).map_err(|reason| fail(reason, line))?;
                let text = if translated {
                    translate_read_text(&text, file.eol_crlf(), file.eol_orphan_cr(), None).0
                } else {
                    text
                };
                file.pos += after as i64;
                break text;
            }
            // The last line of a file has no newline after it.
            None if at_end => {
                let (text, used) =
                    decode(&raw, file.encoding).map_err(|reason| fail(reason, line))?;
                let text = if translated {
                    translate_read_text(&text, file.eol_crlf(), file.eol_orphan_cr(), None).0
                } else {
                    text
                };
                file.pos += used as i64;
                break text;
            }
            None => {}
        }
    };
    restore(this, &file);
    Ok(Value::Text(text.into()))
}

/// The bytes of a number of the file at its position.
fn read_number(
    rt: &mut Runtime,
    this: &Value,
    count: usize,
    line: u32,
    of: fn(&[u8]) -> Value,
) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    // v2 answers an empty text when the file is closed, and when it
    // was opened to be written. The console has no more to give: the
    // standard input of the tree is the script itself.
    if is_closed(&file) || is_console(&file) || !file.can_read() {
        return Ok(Value::Text("".into()));
    }
    let handle = file.handle;
    let bytes = read_at(rt, handle, file.pos, count as i64, line)?;
    if bytes.is_empty() {
        if rt.dialect().policy().runtime.file_object_legacy_v1_api {
            // Read in the source of v1.1.37.02 (`TextIO.cpp`,
            // `FileObject::Invoke`, `case NumReadWrite`): a read that reads
            // nothing answers the empty text, and inside a `try` it throws
            // with `FileObject` for the `What` and `1` for the `Message`.
            if rt.in_a_try_block() {
                return Err(RuntimeFailure::Error(rt.command_exception(
                    "FileObject",
                    "1",
                    line,
                )));
            }
            return Ok(Value::Text("".into()));
        }
        return Err(fail("the read is past the end of the file.", line));
    }
    // A number that is cut in half at the end of the file is zero on
    // the bytes that are missing, the way v2 reads one.
    let mut full = bytes.clone();
    full.resize(count, 0);
    file.pos += bytes.len() as i64;
    restore(this, &file);
    Ok(of(&full))
}

/// `Write`: the text of the script into the file.
fn write_text(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let text = match arguments.first() {
        Some(value) => value.to_text(),
        None => return Err(fail("Too few parameters passed to function.", line)),
    };
    let mut file = state(this, line)?;
    let text = if file.eol_crlf() {
        file.the_text_of_the_write(&text)
    } else {
        text
    };
    let bytes = encode(&text, file.encoding);
    // Measured on v1.1.37.02 and v2.0.33: `File.Write` returns the number of
    // bytes written after EOL translation and encoding (even on a closed file).
    let written = bytes.len() as i64;
    if !is_closed(&file) && file.can_write() {
        if is_stdio(&file) {
            write_to_stdio_text(rt, &file, text);
            file.pos += written;
        } else {
            write_bytes(rt, &mut file, &bytes, line)?;
        }
        restore(this, &file);
    }
    Ok(Value::Int(written))
}

/// `WriteLine`: the text of the script, and a newline, into the file.
fn write_line(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let text = match arguments.first() {
        Some(value) => value.to_text(),
        None => String::new(),
    };
    let mut file = state(this, line)?;
    // The newline is a character of the file too.
    let mut line_of_text = text;
    line_of_text.push('\n');
    if file.eol_crlf() {
        line_of_text = file.the_text_of_the_write(&line_of_text);
    }
    let bytes = encode(&line_of_text, file.encoding);
    // Measured on v1.1.37.02 and v2.0.33: `File.WriteLine` returns the number
    // of bytes written after EOL translation and encoding.
    let written = bytes.len() as i64;
    if !is_closed(&file) && file.can_write() {
        if is_stdio(&file) {
            write_to_stdio_text(rt, &file, line_of_text);
            file.pos += written;
        } else {
            write_bytes(rt, &mut file, &bytes, line)?;
        }
        restore(this, &file);
    }
    Ok(Value::Int(written))
}

/// The bytes of a whole number, written into the file at its position without
/// losing 64-bit integer precision through `f64`.
fn write_int(
    rt: &mut Runtime,
    this: &Value,
    arguments: &[Value],
    line: u32,
    of: fn(i64) -> Vec<u8>,
) -> Result<Value, RuntimeFailure> {
    let value = match arguments.first() {
        Some(Value::Int(n)) => *n,
        Some(other) => {
            if rt.dialect().policy().runtime.file_object_legacy_v1_api {
                the_number_of_an_argument_of_the_v1(other, rt)
            } else {
                number(other, line)? as i64
            }
        }
        None => return Err(fail("Too few parameters passed to function.", line)),
    };
    let mut file = state(this, line)?;
    let bytes = of(value);
    let written = bytes.len() as i64;
    if !is_closed(&file) && file.can_write() {
        if is_stdio(&file) {
            write_to_stdio_bytes(rt, &file, &bytes, file.encoding);
            file.pos += written;
        } else {
            write_bytes(rt, &mut file, &bytes, line)?;
        }
        restore(this, &file);
    }
    Ok(Value::Int(written))
}

/// The bytes of a number, written into the file at its position.
fn write_number(
    rt: &mut Runtime,
    this: &Value,
    arguments: &[Value],
    line: u32,
    of: fn(f64) -> Vec<u8>,
) -> Result<Value, RuntimeFailure> {
    let value = match arguments.first() {
        Some(value) => number(value, line)?,
        None => return Err(fail("Too few parameters passed to function.", line)),
    };
    let mut file = state(this, line)?;
    let bytes = of(value);
    let written = bytes.len() as i64;
    if !is_closed(&file) && file.can_write() {
        if is_stdio(&file) {
            write_to_stdio_bytes(rt, &file, &bytes, file.encoding);
            file.pos += written;
        } else {
            write_bytes(rt, &mut file, &bytes, line)?;
        }
        restore(this, &file);
    }
    Ok(Value::Int(written))
}

/// The bytes of the file at its position, written over what is there.
fn write_bytes(
    rt: &mut Runtime,
    file: &mut File,
    bytes: &[u8],
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let handle = file.handle;
    let written = rt
        .desktop()
        .write_file_at(handle, file.pos, bytes)
        .map_err(|reason| fail(reason, line))?;
    file.pos += written as i64;
    Ok(Value::Int(written as i64))
}

/// `RawRead`: the bytes of the file, into a buffer.
fn raw_read(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    // v2 answers zero when the file is closed, and when it was opened
    // to be written.
    if is_closed(&file) || !file.can_read() {
        return Ok(Value::Int(0));
    }
    let handle = file.handle;
    let target = match arguments.first() {
        Some(value) => value.clone(),
        None => return Err(fail("Too few parameters passed to function.", line)),
    };
    // The bytes are read into a buffer, and the buffer takes them all.
    let count = match arguments.get(1) {
        Some(value) => whole_in(value, rt, line)?,
        None => buffer::size_of(&target, line)?,
    };
    if count < 0 {
        return Err(fail("the count of bytes cannot be negative.", line));
    }
    let mut clamped_count = count.min(crate::classes::buffer::MAX_BUFFER_BYTES as i64);
    if let Ok(buf_size) = buffer::size_of(&target, line) {
        clamped_count = clamped_count.min(buf_size);
    }
    if !is_console(&file)
        && let Ok(size) = rt.desktop().file_size(handle)
    {
        let remaining = size.saturating_sub(file.pos).max(0);
        clamped_count = clamped_count.min(remaining);
    }
    let bytes = read_at(rt, handle, file.pos, clamped_count, line)?;
    let written = buffer::fill(&target, &bytes, line)?;
    file.pos += bytes.len() as i64;
    restore(this, &file);
    Ok(Value::Int(written as i64))
}

/// `RawWrite`: the bytes of a buffer or of a string, into the file.
fn raw_write(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    let bytes = match arguments.first() {
        // A buffer is written as it is, and a string is written as it
        // is: the bytes of the UTF-16, the way v2 writes it.
        Some(Value::Object(_)) => buffer::raw_bytes(&arguments[0], line)?,
        Some(Value::Text(text)) => encode(text, Encoding::Utf16 { raw: false }),
        Some(other) => {
            return Err(fail(
                expected_type(TypeName::Object, other.type_name()),
                line,
            ));
        }
        None => return Err(fail("Too few parameters passed to function.", line)),
    };
    let count = match arguments.get(1) {
        Some(value) => whole_in(value, rt, line)?,
        None => bytes.len() as i64,
    };
    if count < 0 || count as usize > bytes.len() {
        return Err(fail("there are not that many bytes to write.", line));
    }
    if !is_closed(&file) && file.can_write() {
        if is_stdio(&file) {
            write_to_stdio_bytes(rt, &file, &bytes[..count as usize], file.encoding);
            file.pos += count;
        } else {
            write_bytes(rt, &mut file, &bytes[..count as usize], line)?;
        }
        restore(this, &file);
        return Ok(Value::Int(count));
    }
    Ok(Value::Int(0))
}

/// `Seek`: the position of the file, somewhere else.
fn seek(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    if arguments.is_empty() {
        if rt.dialect().policy().runtime.file_object_legacy_v1_api {
            // `Pos`, `Position`, `Seek` and `Tell` with no argument ask for
            // the position (`TextIO.cpp`, `FileObject::Invoke`,
            // `case Position`).
            return Ok(Value::Int(if is_closed(&file) { -1 } else { file.pos }));
        }
        return Err(fail("Too few parameters passed to function.", line));
    }
    let distance = whole_in(&arguments[0], rt, line)?;
    // v2 answers zero when the file is closed, and when the file is
    // the console of the machine.
    if is_closed(&file) || is_stdio(&file) {
        return Ok(Value::Int(0));
    }
    let handle = file.handle;
    // A distance that is negative moves from the end of the file, the
    // way v2 moves it.
    let origin = match arguments.get(1) {
        Some(value) => whole_in(value, rt, line)?,
        None => {
            if distance < 0 {
                2
            } else {
                0
            }
        }
    };
    let target = match origin {
        0 => Some(distance),
        1 => file.pos.checked_add(distance),
        2 => {
            let size = rt
                .desktop()
                .file_size(handle)
                .map_err(|reason| fail(reason, line))?;
            size.checked_add(distance)
        }
        _ => return Ok(Value::Int(0)),
    };
    let Some(target) = target.filter(|&t| t >= 0) else {
        if rt.dialect().policy().runtime.file_object_legacy_v1_api && rt.in_a_try_block() {
            return Err(RuntimeFailure::Error(rt.command_exception(
                "FileObject",
                "1",
                line,
            )));
        }
        return Ok(Value::Int(0));
    };
    file.pos = target;
    restore(this, &file);
    Ok(Value::Int(1))
}

/// `Close`: the file is closed and the handle is gone.
fn close(this: &Value, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let mut file = state(this, line)?;
    if file.handle == CONSOLE {
        return Ok(Value::Text("".into()));
    }
    if file.handle >= 0 {
        rt.desktop()
            .close_file(file.handle)
            .map_err(|reason| fail(reason, line))?;
        file.handle = CLOSED;
        restore(this, &file);
    }
    Ok(Value::Text("".into()))
}

/// How long the file is.
fn length(rt: &mut Runtime, this: &Value, line: u32) -> Result<Value, RuntimeFailure> {
    let file = state(this, line)?;
    // v2 answers zero when the file is closed. The console is as long
    // as what was written to it.
    if is_closed(&file) {
        return Ok(Value::Int(0));
    }
    if is_console(&file) {
        return Ok(Value::Int(file.pos));
    }
    let handle = file.handle;
    let size = rt
        .desktop()
        .file_size(handle)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(size))
}

/// Whether the file is at its end.
fn at_eof(rt: &mut Runtime, this: &Value, line: u32) -> Result<Value, RuntimeFailure> {
    let file = state(this, line)?;
    // v2 answers one when the file is closed: there is nothing more to
    // read. The console is at its end too.
    if is_closed(&file) || is_console(&file) {
        return Ok(Value::Int(1));
    }
    let handle = file.handle;
    let size = rt
        .desktop()
        .file_size(handle)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(if file.pos >= size { 1 } else { 0 }))
}

/// Put the position of the file somewhere else.
fn set_pos(
    this: &Value,
    value: Value,
    rt: &Runtime<'_>,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let pos = whole_in(&value, rt, line)?;
    if pos < 0 {
        return Err(fail("the position of a file cannot be negative.", line));
    }
    let mut file = state(this, line)?;
    // v2 keeps the position of a file that is closed.
    if is_closed(&file) {
        return Ok(());
    }
    file.pos = pos;
    restore(this, &file);
    Ok(())
}

/// Make the file of another length.
///
/// The desktop can make a file longer, by writing at its end, but it
/// cannot cut one: a file that is made shorter fails with the reason.
fn set_length(
    rt: &mut Runtime,
    this: &Value,
    value: Value,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let size = whole_in(&value, rt, line)?;
    if size < 0 {
        return Err(fail("the length of a file cannot be negative.", line));
    }
    let mut file = state(this, line)?;
    // v2 keeps the length of a file that is closed.
    if is_closed(&file) {
        return Ok(());
    }
    let handle = file.handle;
    let current = rt
        .desktop()
        .file_size(handle)
        .map_err(|reason| fail(reason, line))?;
    if size == current {
        return Ok(());
    }
    if rt.desktop().set_file_length(handle, size).is_ok() {
        // Measured on v2.0.33: truncating a file below `Pos` clamps `Pos` to
        // the new length.
        if file.pos > size {
            file.pos = size;
            restore(this, &file);
        }
        return Ok(());
    }
    if size < current {
        return Err(fail(
            "this desktop cannot make a file shorter: it cannot cut one.",
            line,
        ));
    }
    const CHUNK: usize = 64 * 1024;
    let zeros = [0u8; CHUNK];
    let mut pos = current;
    while pos < size {
        let step = ((size - pos) as usize).min(CHUNK);
        rt.desktop()
            .write_file_at(handle, pos, &zeros[..step])
            .map_err(|reason| fail(reason, line))?;
        pos += step as i64;
    }
    Ok(())
}

/// Put the encoding of the file somewhere else.
fn set_encoding(this: &Value, value: Value, line: u32) -> Result<(), RuntimeFailure> {
    let encoding = Encoding::of(&value.to_text()).map_err(|reason| fail(reason, line))?;
    let mut file = state(this, line)?;
    file.encoding = encoding;
    restore(this, &file);
    Ok(())
}

// -- the encoding ---------------------------------------------------------------

impl Encoding {
    /// The encoding of a name, as v2 spells it.
    ///
    /// The suffix of the raw files says that the file has no byte order
    /// mark: v2 keeps the suffix in the name of the encoding of the
    /// script, and the file of a raw script has no mark.
    pub(crate) fn of(name: &str) -> Result<Encoding, String> {
        let name = name.trim().to_uppercase();
        let (name, raw) = match name.strip_suffix("-RAW") {
            Some(short) => (short, true),
            None => (name.as_str(), false),
        };
        match name {
            "UTF-8" | "UTF8" => Ok(Encoding::Utf8 { raw }),
            "UTF-16" | "UTF16" => Ok(Encoding::Utf16 { raw }),
            // The code page of the machine is the one of the machine
            // where the dialect was measured.
            "CP0" | "CP1252" => Ok(Encoding::Cp1252),
            "CP1250" => Ok(Encoding::Cp1250),
            other => {
                // A code page of the machine: the `CP437`, and the
                // `windows-1252` that names the same page as the `CP1252`.
                let number = other
                    .strip_prefix("CP")
                    .or_else(|| other.strip_prefix("WINDOWS-"));
                match number.and_then(|digits| digits.parse::<u32>().ok()) {
                    Some(page) if page > 0 && page != 1252 && page != 1250 => {
                        Ok(Encoding::CodePage(page))
                    }
                    Some(1252) => Ok(Encoding::Cp1252),
                    Some(1250) => Ok(Encoding::Cp1250),
                    _ => Err(format!(
                        "the encoding {other:?} is not one this runtime carries: it knows the code page of the machine (CP1252), UTF-8 and UTF-16."
                    )),
                }
            }
        }
    }

    /// The name of the encoding, as v2 spells it.
    ///
    /// The suffix of the raw files is not in the name: v2 answers the
    /// encoding of a file of raw text with the name of the encoding.
    fn name(self) -> String {
        match self {
            Encoding::Cp1252 => "CP1252".to_string(),
            Encoding::Cp1250 => "CP1250".to_string(),
            Encoding::CodePage(page) => format!("CP{page}"),
            Encoding::Utf8 { .. } => "UTF-8".to_string(),
            Encoding::Utf16 { .. } => "UTF-16".to_string(),
        }
    }

    /// The bytes of the byte order mark of the encoding, if it has one.
    ///
    /// Measured on the binary of v2.0.19: a file of UTF-8
    /// begins with the mark of three bytes, and a file of UTF-16 with the
    /// mark of two, and the code page has none.
    pub(crate) fn mark(self) -> Option<Vec<u8>> {
        match self {
            Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) => None,
            Encoding::Utf8 { raw } => {
                if raw {
                    None
                } else {
                    Some(vec![0xEF, 0xBB, 0xBF])
                }
            }
            Encoding::Utf16 { raw } => {
                if raw {
                    None
                } else {
                    Some(vec![0xFF, 0xFE])
                }
            }
        }
    }

    /// The encoding of the bytes of a file that begin with a mark.
    ///
    /// Measured on the binary of v2.0.19: the bytes of a
    /// file decide the encoding of it, whatever the script asked for: a
    /// file that begins with the mark of UTF-8 is read with UTF-8, and
    /// the position of the file goes over the mark.
    pub(crate) fn detect(bytes: &[u8]) -> Option<(Encoding, usize)> {
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            return Some((Encoding::Utf8 { raw: false }, 3));
        }
        if bytes.starts_with(&[0xFF, 0xFE]) {
            return Some((Encoding::Utf16 { raw: false }, 2));
        }
        None
    }
}

/// The characters of the code page of the machine that are not Latin-1.
///
/// The code page is CP1252, and the range 0x80-0x9F is the one that is
/// not Latin-1: the euro, the quotes of Windows and the letters with a
/// cedilla and a caron.
const CP1252: [(u8, char); 27] = [
    (0x80, '\u{20AC}'),
    (0x82, '\u{201A}'),
    (0x83, '\u{0192}'),
    (0x84, '\u{201E}'),
    (0x85, '\u{2026}'),
    (0x86, '\u{2020}'),
    (0x87, '\u{2021}'),
    (0x88, '\u{02C6}'),
    (0x89, '\u{2030}'),
    (0x8A, '\u{0160}'),
    (0x8B, '\u{2039}'),
    (0x8C, '\u{0152}'),
    (0x8E, '\u{017D}'),
    (0x91, '\u{2018}'),
    (0x92, '\u{2019}'),
    (0x93, '\u{201C}'),
    (0x94, '\u{201D}'),
    (0x95, '\u{2022}'),
    (0x96, '\u{2013}'),
    (0x97, '\u{2014}'),
    (0x98, '\u{02DC}'),
    (0x99, '\u{2122}'),
    (0x9A, '\u{0161}'),
    (0x9B, '\u{203A}'),
    (0x9C, '\u{0153}'),
    (0x9E, '\u{017E}'),
    (0x9F, '\u{0178}'),
];

/// The bytes of the text, in the code page of the machine.
///
/// A character that the code page does not have is a question mark: the
/// machine has no way to write it.
fn encode_cp1252(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for character in text.chars() {
        match the_byte_of_cp1252(character) {
            Some(byte) => bytes.push(byte),
            None => bytes.push(b'?'),
        }
    }
    bytes
}

/// The byte of a character in the code page of the machine.
fn the_byte_of_cp1252(character: char) -> Option<u8> {
    let code = character as u32;
    if code < 0x80 || (0xA0..=0xFF).contains(&code) {
        return Some(code as u8);
    }
    CP1252
        .iter()
        .find(|(_, other)| *other == character)
        .map(|(byte, _)| *byte)
}

/// The text of the bytes of the code page of the machine.
///
/// Every byte is a character, and the byte that the code page does not
/// have is the replacement character.
fn decode_cp1252(bytes: &[u8]) -> (String, usize) {
    let mut text = String::new();
    for byte in bytes {
        text.push(the_character_of_cp1252(*byte));
    }
    (text, bytes.len())
}

/// The character of a byte in the code page of the machine.
fn the_character_of_cp1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => match CP1252.iter().find(|(code, _)| *code == byte) {
            Some((_, character)) => *character,
            None => '\u{FFFD}',
        },
        other => other as char,
    }
}

/// The high half (0x80-0xFF) of the code page of central Europe.
const CP1250: [char; 128] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{FFFD}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{FFFD}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{015A}', '\u{0164}', '\u{017D}', '\u{0179}',
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{FFFD}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{015B}', '\u{0165}', '\u{017E}', '\u{017A}',
    '\u{00A0}', '\u{02C7}', '\u{02D8}', '\u{0141}', '\u{00A4}', '\u{0104}', '\u{00A6}', '\u{00A7}',
    '\u{00A8}', '\u{00A9}', '\u{015E}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{017B}',
    '\u{00B0}', '\u{00B1}', '\u{02DB}', '\u{0142}', '\u{00B4}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
    '\u{00B8}', '\u{0105}', '\u{015F}', '\u{00BB}', '\u{013D}', '\u{02DD}', '\u{013E}', '\u{017C}',
    '\u{0154}', '\u{00C1}', '\u{00C2}', '\u{0102}', '\u{00C4}', '\u{0139}', '\u{0106}', '\u{00C7}',
    '\u{010C}', '\u{00C9}', '\u{0118}', '\u{00CB}', '\u{011A}', '\u{00CD}', '\u{010E}', '\u{0110}',
    '\u{0143}', '\u{0147}', '\u{00D2}', '\u{00D3}', '\u{0150}', '\u{00D5}', '\u{00D6}', '\u{00D7}',
    '\u{0158}', '\u{016E}', '\u{00DA}', '\u{0170}', '\u{00DC}', '\u{00DD}', '\u{0162}', '\u{00DF}',
    '\u{0155}', '\u{00E1}', '\u{00E2}', '\u{0103}', '\u{00E4}', '\u{013A}', '\u{0107}', '\u{00E7}',
    '\u{010D}', '\u{00E9}', '\u{0119}', '\u{00EB}', '\u{011B}', '\u{00ED}', '\u{010F}', '\u{0111}',
    '\u{0144}', '\u{0148}', '\u{00F2}', '\u{00F3}', '\u{0151}', '\u{00F5}', '\u{00F6}', '\u{00F7}',
    '\u{0159}', '\u{016F}', '\u{00FA}', '\u{0171}', '\u{00FC}', '\u{00FD}', '\u{0163}', '\u{02D9}',
];

fn encode_cp1250(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for character in text.chars() {
        let code = character as u32;
        if code < 0x80 {
            bytes.push(code as u8);
        } else if let Some(at) = CP1250.iter().position(|c| *c == character) {
            bytes.push(0x80 + at as u8);
        } else {
            bytes.push(b'?');
        }
    }
    bytes
}

fn decode_cp1250(bytes: &[u8]) -> (String, usize) {
    let mut text = String::new();
    for byte in bytes {
        text.push(if *byte < 0x80 { *byte as char } else { CP1250[*byte as usize - 0x80] });
    }
    (text, bytes.len())
}

/// The bytes of the text, in the encoding.
pub(crate) fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Cp1252 => encode_cp1252(text),
        Encoding::Cp1250 => encode_cp1250(text),
        Encoding::CodePage(page) => encode_code_page(text, page),
        Encoding::Utf8 { .. } => text.as_bytes().to_vec(),
        Encoding::Utf16 { .. } => {
            let mut bytes = Vec::new();
            for character in text.chars() {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
            }
            bytes
        }
    }
}

/// The text of the bytes, in the encoding, and how many bytes of them
/// the text is.
pub(crate) fn decode(bytes: &[u8], encoding: Encoding) -> Result<(String, usize), String> {
    match encoding {
        Encoding::Cp1252 => Ok(decode_cp1252(bytes)),
        Encoding::Cp1250 => Ok(decode_cp1250(bytes)),
        Encoding::CodePage(page) => Ok(decode_code_page(bytes, page)),
        Encoding::Utf8 { .. } => decode_utf8(bytes),
        Encoding::Utf16 { .. } => decode_utf16(bytes),
    }
}

/// The high half (0x80-0xFF) of the code page of the OEM of the United
/// States, the `CP437`.
const CP437: [char; 128] = [
    '\u{00C7}', '\u{00FC}', '\u{00E9}', '\u{00E2}', '\u{00E4}', '\u{00E0}', '\u{00E5}', '\u{00E7}',
    '\u{00EA}', '\u{00EB}', '\u{00E8}', '\u{00EF}', '\u{00EE}', '\u{00EC}', '\u{00C4}', '\u{00C5}',
    '\u{00C9}', '\u{00E6}', '\u{00C6}', '\u{00F4}', '\u{00F6}', '\u{00F2}', '\u{00FB}', '\u{00F9}',
    '\u{00FF}', '\u{00D6}', '\u{00DC}', '\u{00A2}', '\u{00A3}', '\u{00A5}', '\u{20A7}', '\u{0192}',
    '\u{00E1}', '\u{00ED}', '\u{00F3}', '\u{00FA}', '\u{00F1}', '\u{00D1}', '\u{00AA}', '\u{00BA}',
    '\u{00BF}', '\u{2310}', '\u{00AC}', '\u{00BD}', '\u{00BC}', '\u{00A1}', '\u{00AB}', '\u{00BB}',
    '\u{2591}', '\u{2592}', '\u{2593}', '\u{2502}', '\u{2524}', '\u{2561}', '\u{2562}', '\u{2556}',
    '\u{2555}', '\u{2563}', '\u{2551}', '\u{2557}', '\u{255D}', '\u{255C}', '\u{255B}', '\u{2510}',
    '\u{2514}', '\u{2534}', '\u{252C}', '\u{251C}', '\u{2500}', '\u{253C}', '\u{255E}', '\u{255F}',
    '\u{255A}', '\u{2554}', '\u{2569}', '\u{2566}', '\u{2560}', '\u{2550}', '\u{256C}', '\u{2567}',
    '\u{2568}', '\u{2564}', '\u{2565}', '\u{2559}', '\u{2558}', '\u{2552}', '\u{2553}', '\u{256B}',
    '\u{256A}', '\u{2518}', '\u{250C}', '\u{2588}', '\u{2584}', '\u{258C}', '\u{2590}', '\u{2580}',
    '\u{03B1}', '\u{00DF}', '\u{0393}', '\u{03C0}', '\u{03A3}', '\u{03C3}', '\u{00B5}', '\u{03C4}',
    '\u{03A6}', '\u{0398}', '\u{03A9}', '\u{03B4}', '\u{221E}', '\u{03C6}', '\u{03B5}', '\u{2229}',
    '\u{2261}', '\u{00B1}', '\u{2265}', '\u{2264}', '\u{2320}', '\u{2321}', '\u{00F7}', '\u{2248}',
    '\u{00B0}', '\u{2219}', '\u{00B7}', '\u{221A}', '\u{207F}', '\u{00B2}', '\u{25A0}', '\u{00A0}',
];

/// The bytes of a text in a code page of the machine.
///
/// The `CP437` is the one the tree carries as a table; the other code
/// pages are the machine's, and the byte of a character that the page
/// does not have is the question mark.
fn encode_code_page(text: &str, page: u32) -> Vec<u8> {
    if page != 437 {
        return encode_cp1252(text);
    }
    let mut bytes = Vec::new();
    for character in text.chars() {
        let code = character as u32;
        if code < 0x80 {
            bytes.push(code as u8);
            continue;
        }
        match CP437.iter().position(|other| *other == character) {
            Some(at) => bytes.push(0x80 + at as u8),
            None => bytes.push(b'?'),
        }
    }
    bytes
}

/// The text of the bytes of a code page of the machine.
fn decode_code_page(bytes: &[u8], page: u32) -> (String, usize) {
    if page != 437 {
        return decode_cp1252(bytes);
    }
    let mut text = String::new();
    for byte in bytes {
        let character = match byte {
            0x80..=0xFF => CP437[(*byte - 0x80) as usize],
            other => *other as char,
        };
        text.push(character);
    }
    (text, bytes.len())
}

/// The text of the bytes of a UTF-8 file, and how many of them it used.
///
/// A character that is cut in half at the end of the bytes is not text
/// yet: it is left for the next read.
fn decode_utf8(bytes: &[u8]) -> Result<(String, usize), String> {
    match core::str::from_utf8(bytes) {
        Ok(text) => Ok((text.to_string(), bytes.len())),
        Err(error) if error.error_len().is_none() => {
            let used = error.valid_up_to();
            let text = core::str::from_utf8(&bytes[..used]).map_err(|_| broken())?;
            Ok((text.to_string(), used))
        }
        Err(_) => Err(broken()),
    }
}

/// The text of the bytes of a UTF-16 file, and how many of them it used.
///
/// The units are little endian, and a unit that is cut in half at the
/// end of the bytes is left for the next read.
fn decode_utf16(bytes: &[u8]) -> Result<(String, usize), String> {
    let mut text = String::new();
    let mut used = 0usize;
    let mut lead: Option<u16> = None;
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        let unit = u16::from_le_bytes([bytes[index], bytes[index + 1]]);
        match lead.take() {
            Some(high) => {
                if !(0xDC00..0xE000).contains(&unit) {
                    return Err(broken());
                }
                let code = 0x10000 + ((high as u32 - 0xD800) << 10) + (unit as u32 - 0xDC00);
                text.push(char::from_u32(code).ok_or_else(broken)?);
                used = index + 2;
            }
            None => {
                if (0xD800..0xDC00).contains(&unit) {
                    // The unit is the first half of a pair: the second
                    // half may be in the next read.
                    lead = Some(unit);
                } else if (0xDC00..0xE000).contains(&unit) {
                    return Err(broken());
                } else {
                    text.push(char::from_u32(unit as u32).ok_or_else(broken)?);
                    used = index + 2;
                }
            }
        }
        index += 2;
    }
    Ok((text, used))
}

/// The reason why the bytes of a file are not text.
fn broken() -> String {
    "the bytes of the file are not text in this encoding.".to_string()
}

/// The first characters of the text, and the bytes they take.
fn take(text: &str, count: usize) -> (String, usize) {
    match text.char_indices().nth(count) {
        Some((at, _)) => (text[..at].to_string(), at),
        None => (text.to_string(), text.len()),
    }
}

/// Convert numeric `FileOpen` flags into the canonical mode string.
fn mode_from_numeric_flags(flags: u32) -> String {
    let access = match flags & 3 {
        0 => "r",
        1 => "w",
        2 => "a",
        _ => "rw",
    };
    let mut allowed = 0u8;
    if flags & 0x0000_0100 != 0 {
        allowed |= 1;
    }
    if flags & 0x0000_0200 != 0 {
        allowed |= 2;
    }
    if flags & 0x0000_0400 != 0 {
        allowed |= 4;
    }
    let denied = 7 & !allowed;
    let mut mode = String::from(access);
    if denied != 0 {
        mode.push('-');
        if denied & 1 != 0 {
            mode.push('r');
        }
        if denied & 2 != 0 {
            mode.push('w');
        }
        if denied & 4 != 0 {
            mode.push('d');
        }
    }
    if flags & 0x04 != 0 {
        mode.push('\n');
    }
    if flags & 0x08 != 0 {
        mode.push('\r');
    }
    mode
}

/// The bytes of the line for v2 `ReadLine`, stripping `\r\n`, `\n`, or `\r`.
fn line_of_v2(bytes: &[u8], encoding: Encoding, at_end: bool) -> Option<(usize, usize)> {
    match encoding {
        Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) | Encoding::Utf8 { .. } => {
            let mut at = 0usize;
            while at < bytes.len() {
                match bytes[at] {
                    0x0A => return Some((at, at + 1)),
                    0x0D => {
                        if at + 1 < bytes.len() {
                            if bytes[at + 1] == 0x0A {
                                return Some((at, at + 2));
                            }
                            return Some((at, at + 1));
                        } else if at_end {
                            return Some((at, at + 1));
                        } else {
                            // Need one more byte to see if `\r` is followed by `\n`.
                            return None;
                        }
                    }
                    _ => {}
                }
                at += 1;
            }
            None
        }
        Encoding::Utf16 { .. } => {
            let units = bytes.len() / 2;
            let mut at = 0usize;
            while at < units {
                let unit = u16::from_le_bytes([bytes[at * 2], bytes[at * 2 + 1]]);
                match unit {
                    0x000A => return Some((at * 2, (at + 1) * 2)),
                    0x000D => {
                        if at + 1 < units {
                            let next = u16::from_le_bytes([
                                bytes[(at + 1) * 2],
                                bytes[(at + 1) * 2 + 1],
                            ]);
                            if next == 0x000A {
                                return Some((at * 2, (at + 2) * 2));
                            }
                            return Some((at * 2, (at + 1) * 2));
                        } else if at_end {
                            return Some((at * 2, (at + 1) * 2));
                        } else {
                            return None;
                        }
                    }
                    _ => {}
                }
                at += 1;
            }
            None
        }
    }
}

/// The bytes of the line, and the byte after the newline that ends it.
fn line_of(bytes: &[u8], encoding: Encoding) -> Option<(usize, usize)> {
    match encoding {
        // The line of a text of the code page ends with the same byte
        // as the line of a text of UTF-8.
        Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) | Encoding::Utf8 { .. } => {
            let at = bytes.iter().position(|byte| *byte == 0x0A)?;
            // A line that ends with a carriage return and a newline
            // does not carry the carriage return.
            let end = if at > 0 && bytes[at - 1] == 0x0D {
                at - 1
            } else {
                at
            };
            Some((end, at + 1))
        }
        Encoding::Utf16 { .. } => {
            let unit = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .position(|&pair| pair == [0x0A, 0x00])?;
            let at = unit * 2;
            let end = if at >= 2 && bytes[at - 2] == 0x0D && bytes[at - 1] == 0x00 {
                at - 2
            } else {
                at
            };
            Some((end, at + 2))
        }
    }
}

/// The end of a line of the read of the v1 with the translation of the ends
/// of the lines.
///
/// Read in the source of v1.1.37.02 (`TextIO.cpp`, `TextStream::Read`): the
/// newline ends the line; an orphan carriage return ends it too when the
/// `\r` flag turns it into a newline. The answer is the number of bytes of
/// the line, the terminator included.
fn line_end_of_the_v1(
    bytes: &[u8],
    encoding: Encoding,
    orphan_cr: bool,
    at_end: bool,
) -> Option<usize> {
    match encoding {
        Encoding::Cp1252 | Encoding::Cp1250 | Encoding::CodePage(_) | Encoding::Utf8 { .. } => {
            let mut at = 0usize;
            while at < bytes.len() {
                match bytes[at] {
                    0x0A => return Some(at + 1),
                    0x0D => {
                        if at + 1 < bytes.len() {
                            if bytes[at + 1] != 0x0A && orphan_cr {
                                return Some(at + 1);
                            }
                        } else if orphan_cr && at_end {
                            return Some(at + 1);
                        }
                    }
                    _ => {}
                }
                at += 1;
            }
            None
        }
        Encoding::Utf16 { .. } => {
            let units = bytes.len() / 2;
            let mut at = 0usize;
            while at < units {
                let unit = u16::from_le_bytes([bytes[at * 2], bytes[at * 2 + 1]]);
                match unit {
                    0x000A => return Some((at + 1) * 2),
                    0x000D => {
                        if at + 1 < units {
                            let next = u16::from_le_bytes([
                                bytes[(at + 1) * 2],
                                bytes[(at + 1) * 2 + 1],
                            ]);
                            if next != 0x000A && orphan_cr {
                                return Some((at + 1) * 2);
                            }
                        } else if orphan_cr && at_end {
                            return Some((at + 1) * 2);
                        }
                    }
                    _ => {}
                }
                at += 1;
            }
            None
        }
    }
}

/// The text of the read of the v1 with the translation of the ends of the
/// lines, and the number of characters of the source that it took.
///
/// Read in the source of v1.1.37.02 (`TextIO.cpp`, `TextStream::Read`): the
/// `\n` flag drops the carriage return of a CRLF pair, and the `\r` flag
/// turns an orphan carriage return into a line feed. The CRLF pair is not
/// an orphan carriage return, whatever the `\r` flag says.
fn translate_read_text(
    text: &str,
    crlf: bool,
    orphan_cr: bool,
    limit: Option<usize>,
) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut out_len = 0usize;
    let mut at = 0usize;
    while at < chars.len() {
        if limit.is_some_and(|limit| out_len >= limit) {
            break;
        }
        let character = chars[at];
        if character == '\r' {
            if at + 1 < chars.len() && chars[at + 1] == '\n' {
                if !crlf {
                    out.push('\r');
                    out_len += 1;
                }
                at += 1;
                continue;
            }
            out.push(if orphan_cr { '\n' } else { '\r' });
            out_len += 1;
            at += 1;
            continue;
        }
        out.push(character);
        out_len += 1;
        at += 1;
    }
    (out, at)
}

/// A whole number out of the bytes, little endian.
fn little(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0u64, |acc, byte| (acc << 8) | *byte as u64)
}

/// The bytes of a whole number, little endian, as many as the type
/// takes.
fn little_bytes(number: u64, count: usize) -> Vec<u8> {
    let mut bytes = vec![0u8; count];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = ((number >> (index * 8)) & 0xFF) as u8;
    }
    bytes
}

/// The bytes of a float, little endian: four of them for a single
/// precision float, eight for a double.
fn float_bytes(number: f64, single: bool) -> Vec<u8> {
    if single {
        little_bytes((number as f32).to_bits() as u64, 4)
    } else {
        little_bytes(number.to_bits(), 8)
    }
}

// -- the base object ----------------------------------------------------------

/// The methods of the base object, answered for a file.
///
/// The runtime answers them for the classes of the script, and it knows
/// nothing of the class types of the runtime: a file has no method of
/// the script, and the handle of a file is not a property of it.
fn base_method(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let Value::Object(object) = this else {
        return None;
    };
    let failure = |message: &str| {
        Some(Err(RuntimeFailure::Error(RuntimeError {
            message: message.to_string(),
            line,
        })))
    };
    let name = arguments
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let key = name.to_lowercase();
    match method {
        "ownprops" => {
            // Measured on the binary of v2.0.19: the own
            // properties of v2 are an enumerator, and it gives the name
            // when the caller wants one value.
            let pairs: Vec<(Value, Value)> = object
                .borrow()
                .properties
                .iter()
                .filter(|(name, _)| name.as_str() != STATE)
                .map(|(_, property)| (Value::Text(property.name.clone().into()), property.value.clone()))
                .collect();
            Some(Ok(enumerator::make_own_props(
                this.clone(),
                pairs,
                enumerator::Alone::TheKey,
            )))
        }
        "hasownprop" => Some(Ok(Value::Int(own_property(object, &key) as i64))),
        "hasprop" => Some(Ok(Value::Int(
            (PROPERTIES.contains(&key.as_str())
                // The methods of the class are the properties of the value.
                //
                // Measured on the binary of v2.0.19:
                // `m.HasProp("Get")` answers 1.
                || METHODS.contains(&key.as_str())
                || own_property(object, &key)
                // Every value carries its class, and the base object has
                // the property of it.
                || key == "__class"
                // Every class has an initialiser, and every object has a
                // base.
                //
                // Measured on the binary of v2.0.19:
                // `m.HasProp("__Init")` and `m.HasProp("Base")` answer 1.
                || key == "__init"
                || key == "base"
                || rt
                    .dialect()
                    .carries_the_member_of_the_extension("file", &key)
                || rt.has_prop_on_base(this, &key)) as i64,
        ))),
        "hasmethod" => {
            let method_key = match arguments.first() {
                None | Some(Value::Unset | Value::Skipped) => "call".to_string(),
                Some(_) => key.clone(),
            };
            let own_method = object.borrow().value_of(&method_key).is_some_and(|v| {
                rt.is_a_function(&v)
                    || rt
                        .the_members_of_a_descriptor(&v)
                        .is_some_and(|members| members.contains_key("call"))
            });
            Some(Ok(Value::Int(
                (own_method
                    || METHODS.contains(&method_key.as_str())
                    || rt
                        .dialect()
                        .carries_the_member_of_the_extension("file", &method_key)
                    // Every class has an initialiser.
                    //
                    // Measured on the binary of v2.0.19:
                    // `m.HasMethod("__Init")` answers 1.
                    || method_key == "__init"
                    || rt.has_method_on_base(this, &method_key)) as i64,
            )))
        }
        "getownpropdesc" => {
            let name = arguments
                .first()
                .map(|value| value.to_text())
                .unwrap_or_default();
            let value = object.borrow().value_of(&key);
            match value {
                Some(value) => {
                    // Measured on the binary of v2.0.19: the
                    // descriptor that comes back is an object with the
                    // members of it.
                    let table = match rt.the_members_of_a_descriptor(&value) {
                        Some(members) => members,
                        None => {
                            let mut table = BTreeMap::new();
                            put(&mut table, "value", value);
                            table
                        }
                    };
                    Some(Ok(Value::Object(SharedCell::new(Object {
                        class: "object".to_string(),
                        properties: table,
                    }))))
                }
                // The property is not there: v2 says so.
                None => Some(Err(rt.no_property(this, &name, line))),
            }
        }
        "defineprop" => {
            if key == STATE {
                return failure("the state of a file is not a property of it.");
            }
            // Measured on the binary of v2.0.19: the second
            // parameter is a descriptor, and a value that is not one is
            // refused with the reason.
            let descriptor = match rt.the_descriptor(arguments.get(1), line) {
                Ok(descriptor) => descriptor,
                Err(failure) => return Some(Err(failure)),
            };
            put(&mut object.borrow_mut().properties, &name, descriptor);
            // The answer of v2 is the object itself.
            Some(Ok(this.clone()))
        }
        "deleteprop" => {
            if key == STATE {
                return Some(Ok(Value::Text("".into())));
            }
            let gone = object
                .borrow_mut()
                .properties
                .remove(&key)
                .map(|property| property.value);
            // Measured on the binary of v2.0.19: the answer
            // is the value of the property that is taken away, and an
            // empty text when there was none. The alpha.29 answers the
            // absent value there in the v2.1 mode.
            Some(Ok(match gone {
                None => rt.the_blank_unset(),
                Some(value) => match rt.the_value_of_the_descriptor(&value, this, &name, line) {
                    Ok(Some(value)) => value,
                    _ => value,
                },
            }))
        }
        _ => None,
    }
}

/// Whether the file has a property of that name.
///
/// The state of the file is not a property of it: it is the inside of
/// the file, and the script never wrote it.
fn own_property(object: &SharedCell<Object>, key: &str) -> bool {
    key != STATE && object.borrow().properties.contains_key(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_file(mode: &str) -> File {
        File {
            handle: 0,
            pos: 0,
            encoding: Encoding::Cp1252,
            mode: mode.to_string(),
            last_write: '\0',
        }
    }

    #[test]
    fn the_access_of_the_mode_of_a_file_is_the_letter_that_comes_first() {
        let file = a_file("w-r");
        assert!(!file.can_read());
        assert!(file.can_write());
        let file = a_file("r-wd");
        assert!(file.can_read());
        assert!(!file.can_write());
        let file = a_file("rw-r");
        assert!(file.can_read());
        assert!(file.can_write());
        let file = a_file("a-r");
        assert!(!file.can_read());
        assert!(file.can_write());
        assert!(a_file("r\n").eol_crlf());
        assert!(!a_file("r\n").eol_orphan_cr());
        assert!(!a_file("r\r").eol_crlf());
        assert!(a_file("r\r").eol_orphan_cr());
    }

    #[test]
    fn the_translation_of_the_read_of_the_v1_is_the_one_of_the_source() {
        assert_eq!(
            translate_read_text("a\r\nb\r\n", true, false, None),
            ("a\nb\n".to_string(), 6)
        );
        assert_eq!(
            translate_read_text("a\r\nb", false, false, None),
            ("a\r\nb".to_string(), 4)
        );
        // A CRLF is never an orphan carriage return.
        assert_eq!(
            translate_read_text("a\r\nb", false, true, None),
            ("a\r\nb".to_string(), 4)
        );
        assert_eq!(
            translate_read_text("a\rb\n", false, true, None),
            ("a\nb\n".to_string(), 4)
        );
        assert_eq!(
            translate_read_text("a\rb\r\n", true, true, None),
            ("a\nb\n".to_string(), 5)
        );
        // The limit counts the characters that come out.
        assert_eq!(
            translate_read_text("a\r\nb", true, false, Some(2)),
            ("a\n".to_string(), 3)
        );
        assert_eq!(
            translate_read_text("a\r\nb", false, false, Some(2)),
            ("a\r".to_string(), 2)
        );
        assert_eq!(
            translate_read_text("a\r\nb", true, false, Some(3)),
            ("a\nb".to_string(), 4)
        );
        assert_eq!(
            translate_read_text("a\r\nb", true, false, Some(0)),
            (String::new(), 0)
        );
    }

    #[test]
    fn the_end_of_a_line_of_the_read_of_the_v1_is_the_one_of_the_source() {
        assert_eq!(
            line_end_of_the_v1(b"a\r\nb", Encoding::Cp1252, false, true),
            Some(3)
        );
        assert_eq!(
            line_end_of_the_v1(b"a\rb\n", Encoding::Cp1252, true, true),
            Some(2)
        );
        assert_eq!(
            line_end_of_the_v1(b"a\rb\n", Encoding::Cp1252, false, true),
            Some(4)
        );
        assert_eq!(
            line_end_of_the_v1(b"a\r", Encoding::Cp1252, true, true),
            Some(2)
        );
        assert_eq!(
            line_end_of_the_v1(b"a\r", Encoding::Cp1252, true, false),
            None
        );
        assert_eq!(
            line_end_of_the_v1(b"a\n", Encoding::Cp1252, false, true),
            Some(2)
        );
        let crlf: Vec<u8> = "a\r\nb"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        assert_eq!(
            line_end_of_the_v1(&crlf, Encoding::Utf16 { raw: true }, false, true),
            Some(6)
        );
        let orphan: Vec<u8> = "a\rb\n"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        assert_eq!(
            line_end_of_the_v1(&orphan, Encoding::Utf16 { raw: true }, true, true),
            Some(4)
        );
        assert_eq!(
            line_end_of_the_v1(&orphan, Encoding::Utf16 { raw: true }, false, true),
            Some(8)
        );
    }

    #[test]
    fn the_translation_of_the_write_of_the_v1_is_the_one_of_the_source() {
        let mut file = a_file("w\n");
        assert_eq!(file.the_text_of_the_write("a\nb"), "a\r\nb");
        assert_eq!(file.the_text_of_the_write("\n"), "\r\n");
        let mut file = a_file("w\n");
        assert_eq!(file.the_text_of_the_write("a\r\n"), "a\r\n");
        let mut file = a_file("w\n");
        assert_eq!(file.the_text_of_the_write("a\r"), "a\r");
        assert_eq!(file.the_text_of_the_write("\n"), "\n");
    }
}
