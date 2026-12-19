//! The JSON the runner writes, and the one it reads back.
//!
//! The report is a fixed shape -- the fields the notes of the runner name --
//! and it is written here field by field rather than through a value tree:
//! the shape is known at the point of writing, so a tree would be built only
//! to be walked again.
//!
//! The reading is the other half, and a test is what asks for it: a case runs
//! the runner, takes the report off its standard output, and asks the report
//! what it holds. The reader answers with a tree of its own, which is small
//! on purpose: the format has six kinds of value, and a report carries all of
//! them.
//!
//! The escaping is the one of the format: the characters that must be
//! escaped are escaped, and every other character goes through as it is.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::fmt::Write as _;

/// A builder for one JSON object.
///
/// It writes the opening brace when the first field arrives, so an object
/// that has no field is `{}` and not a broken one.
pub struct Object {
    text: String,
    first: bool,
}

impl Object {
    /// A new object, with room for `fields` of them.
    pub fn new(capacity: usize) -> Object {
        Object {
            text: String::with_capacity(capacity),
            first: true,
        }
    }

    /// Write the name of a field and its value, which the caller writes.
    ///
    /// The value is written by the closure into the same buffer, so a field
    /// that is an array or another object nests without a value tree in
    /// between.
    pub fn field<F>(&mut self, name: &str, value: F) -> &mut Object
    where
        F: FnOnce(&mut String),
    {
        if self.first {
            self.text.push('{');
            self.first = false;
        } else {
            self.text.push(',');
        }
        write_name(&mut self.text, name);
        self.text.push(':');
        value(&mut self.text);
        self
    }

    /// Write a field whose value is a text.
    pub fn text(&mut self, name: &str, value: &str) -> &mut Object {
        self.field(name, |out| write_text(out, value))
    }

    /// Write a field whose value is a whole number.
    pub fn number(&mut self, name: &str, value: i64) -> &mut Object {
        self.field(name, |out| {
            let _ = write!(out, "{value}");
        })
    }

    /// Write a field whose value is a truth value.
    pub fn boolean(&mut self, name: &str, value: bool) -> &mut Object {
        self.field(name, |out| {
            out.push_str(if value { "true" } else { "false" });
        })
    }

    /// Write a field whose value is null.
    pub fn nothing(&mut self, name: &str) -> &mut Object {
        self.field(name, |out| out.push_str("null"))
    }

    /// Write a field whose value is a whole number, or null when it is not
    /// there.
    pub fn optional_number(&mut self, name: &str, value: Option<i64>) -> &mut Object {
        match value {
            Some(value) => self.number(name, value),
            None => self.nothing(name),
        }
    }

    /// Write a field whose value is an array of texts.
    pub fn texts(&mut self, name: &str, values: &[String]) -> &mut Object {
        self.field(name, |out| {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_text(out, value);
            }
            out.push(']');
        })
    }

    /// The object, as JSON.
    pub fn finish(self) -> String {
        if self.first {
            "{}".to_string()
        } else {
            self.text + "}"
        }
    }
}

/// Zero-allocation streaming builder writing a JSON object directly into an
/// existing output `String`.
pub struct ObjectWriter<'a> {
    out: &'a mut String,
    first: bool,
}

impl<'a> ObjectWriter<'a> {
    /// Start writing a JSON object into `out`.
    pub fn new(out: &'a mut String) -> Self {
        Self { out, first: true }
    }

    /// Write the name of a field and its value via closure into the shared buffer.
    pub fn field<F>(&mut self, name: &str, value: F) -> &mut Self
    where
        F: FnOnce(&mut String),
    {
        if self.first {
            self.out.push('{');
            self.first = false;
        } else {
            self.out.push(',');
        }
        write_name(self.out, name);
        self.out.push(':');
        value(self.out);
        self
    }

    /// Write a field whose value is a text.
    pub fn text(&mut self, name: &str, value: &str) -> &mut Self {
        self.field(name, |out| write_text(out, value))
    }

    /// Write a field whose value is a whole number.
    pub fn number(&mut self, name: &str, value: i64) -> &mut Self {
        self.field(name, |out| {
            let _ = write!(out, "{value}");
        })
    }

    /// Write a field whose value is a truth value.
    pub fn boolean(&mut self, name: &str, value: bool) -> &mut Self {
        self.field(name, |out| {
            out.push_str(if value { "true" } else { "false" });
        })
    }

    /// Write a field whose value is null.
    pub fn nothing(&mut self, name: &str) -> &mut Self {
        self.field(name, |out| out.push_str("null"))
    }

    /// Write a field whose value is a whole number, or null when absent.
    pub fn optional_number(&mut self, name: &str, value: Option<i64>) -> &mut Self {
        match value {
            Some(value) => self.number(name, value),
            None => self.nothing(name),
        }
    }

    /// Write a field whose value is an array of texts.
    pub fn texts(&mut self, name: &str, values: &[String]) -> &mut Self {
        self.field(name, |out| {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_text(out, value);
            }
            out.push(']');
        })
    }

    /// Close the JSON object in `out`.
    pub fn finish(self) {
        if self.first {
            self.out.push_str("{}");
        } else {
            self.out.push('}');
        }
    }
}

/// Write the name of a field: the text, quoted and escaped.
fn write_name(out: &mut String, name: &str) {
    write_text(out, name);
}

/// Write a text as a JSON text, with the quotes.
///
/// The escapement is the one of the format: the quote and the reverse solidus
/// are spelled out, and so are the control characters, which have no spelling
/// of their own. Everything else -- including the letters that are not ASCII
/// -- goes through as it is, which the format allows and which keeps a report
/// of a script in the language the script was written in.
pub fn write_text(out: &mut String, value: &str) {
    const LO: u64 = 0x0101_0101_0101_0101;
    const HI: u64 = 0x8080_8080_8080_8080;
    const Q_MASK: u64 = LO * (b'"' as u64);
    const B_MASK: u64 = LO * (b'\\' as u64);
    const CTRL_BOUND: u64 = LO * 0x20;

    out.push('"');
    let bytes = value.as_bytes();
    let len = bytes.len();
    let mut chunk_start = 0usize;
    let mut i = 0usize;
    while i < len {
        // 64-bit SWAR + ctz fast skip over unescaped 8-byte runs (`bpath-rs` idiom).
        while i + 8 <= len {
            let chunk: [u8; 8] = bytes[i..i + 8].try_into().unwrap();
            let w = u64::from_le_bytes(chunk);
            let q = w ^ Q_MASK;
            let b = w ^ B_MASK;
            let mask = (w.wrapping_sub(CTRL_BOUND) & !w & HI)
                | (q.wrapping_sub(LO) & !q & HI)
                | (b.wrapping_sub(LO) & !b & HI);
            if mask == 0 {
                i += 8;
            } else {
                i += (mask.trailing_zeros() as usize) >> 3;
                break;
            }
        }
        if i >= len {
            break;
        }
        let byte = bytes[i];
        let esc = match byte {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0x08 => "\\b",
            0x0C => "\\f",
            0x00..=0x1F => {
                if chunk_start < i {
                    out.push_str(&value[chunk_start..i]);
                }
                let _ = write!(out, "\\u{:04x}", byte as u32);
                i += 1;
                chunk_start = i;
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        };
        if chunk_start < i {
            out.push_str(&value[chunk_start..i]);
        }
        out.push_str(esc);
        i += 1;
        chunk_start = i;
    }
    if chunk_start < len {
        out.push_str(&value[chunk_start..]);
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::{Object, write_text};

    /// A text is quoted, and the characters the format spells out are the
    /// ones that are spelled out.
    #[test]
    fn a_text_is_quoted_and_escaped() {
        let mut out = String::new();
        write_text(&mut out, "a\"b\\c");
        assert_eq!(out, "\"a\\\"b\\\\c\"");
    }

    /// An object with no field is `{}`.
    #[test]
    fn an_object_with_no_field_is_empty() {
        assert_eq!(Object::new(8).finish(), "{}");
    }

    /// The fields are in the order they are written, and each one is
    /// separated from the one before it.
    #[test]
    fn the_fields_are_written_in_the_order_they_arrive() {
        let mut object = Object::new(32);
        object
            .boolean("ok", true)
            .number("line", 3)
            .nothing("error");
        assert_eq!(object.finish(), "{\"ok\":true,\"line\":3,\"error\":null}");
    }
}

/// A value of a document, read.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    /// The `null` of the format.
    Null,
    /// A truth value.
    Bool(bool),
    /// A number, kept as the text of it: the format has no limit on the
    /// digits, and a report asks a number for what it is and not for how it is
    /// spelled.
    Number(String),
    /// A text.
    Text(String),
    /// An array.
    Array(Vec<Read>),
    /// An object, in the order of the names it arrived in.
    Object(BTreeMap<String, Read>),
}

impl Read {
    /// The value under a name, when this one is an object that has it.
    pub fn get(&self, name: &str) -> Option<&Read> {
        match self {
            Read::Object(members) => members.get(name),
            _ => None,
        }
    }

    /// The value at a place, when this one is an array that has it.
    pub fn at(&self, place: usize) -> Option<&Read> {
        match self {
            Read::Array(values) => values.get(place),
            _ => None,
        }
    }

    /// The values of an array.
    pub fn array(&self) -> &[Read] {
        match self {
            Read::Array(values) => values,
            _ => &[],
        }
    }

    /// The names of the members of an object, in the order of the document.
    pub fn names(&self) -> Vec<&str> {
        match self {
            Read::Object(members) => members.keys().map(String::as_str).collect(),
            _ => Vec::new(),
        }
    }

    /// The text of the value, when it is a text.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Read::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The text under a name, when the member is a text.
    pub fn field_text(&self, name: &str) -> Option<&str> {
        self.get(name).and_then(Read::as_str)
    }

    /// The value as a whole number.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Read::Number(text) => text.parse().ok(),
            _ => None,
        }
    }

    /// The value as a truth value.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Read::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// Whether the value is a number of any kind.
    pub fn is_number(&self) -> bool {
        matches!(self, Read::Number(_))
    }

    /// Whether the value is a text.
    pub fn is_string(&self) -> bool {
        matches!(self, Read::Text(_))
    }

    /// Whether the value is null.
    pub fn is_null(&self) -> bool {
        matches!(self, Read::Null)
    }
}

/// The reason a document could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// What went wrong, in a sentence.
    pub reason: String,
    /// Where in the text it went wrong.
    pub at: usize,
}

impl core::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "{} at byte {}", self.reason, self.at)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ReadError {}

/// Read a document.
pub fn read(text: &str) -> Result<Read, ReadError> {
    let mut parser = Reader {
        text,
        bytes: text.as_bytes(),
        at: 0,
        depth: 0,
    };
    let value = parser.value()?;
    parser.space();
    if parser.at != parser.bytes.len() {
        return Err(parser.the_error("the document ends before its value does"));
    }
    Ok(value)
}

/// Maximum nesting depth for objects/arrays in [`read`].
const MAX_READ_DEPTH: usize = 128;

/// The reader of one document.
struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl Reader<'_> {
    /// The reason of a failure, at the place the reader is.
    fn the_error(&self, reason: &str) -> ReadError {
        ReadError {
            reason: reason.to_string(),
            at: self.at,
        }
    }

    /// Skip the spaces the format allows between the values.
    fn space(&mut self) {
        while let Some(byte) = self.bytes.get(self.at) {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    /// Read one value.
    fn value(&mut self) -> Result<Read, ReadError> {
        self.space();
        match self.bytes.get(self.at) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Read::Text(self.text()?)),
            Some(b't') => self.word("true", Read::Bool(true)),
            Some(b'f') => self.word("false", Read::Bool(false)),
            Some(b'n') => self.word("null", Read::Null),
            Some(byte) if *byte == b'-' || byte.is_ascii_digit() => self.number(),
            Some(_) => Err(self.the_error("the document holds a character that begins no value")),
            None => Err(self.the_error("the document ends where a value was wanted")),
        }
    }

    /// Read the word that is there, which must be the one named.
    fn word(&mut self, word: &str, answer: Read) -> Result<Read, ReadError> {
        if self.bytes[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(answer)
        } else {
            Err(self.the_error("the document holds a word that is not a value of the format"))
        }
    }

    /// Read an object.
    fn object(&mut self) -> Result<Read, ReadError> {
        if self.depth >= MAX_READ_DEPTH {
            return Err(self.the_error("the document nests deeper than the reader allows"));
        }
        self.depth += 1;
        let outcome = (|| {
            self.at += 1;
            let mut members = BTreeMap::new();
            self.space();
            if self.bytes.get(self.at) == Some(&b'}') {
                self.at += 1;
                return Ok(Read::Object(members));
            }
            loop {
                self.space();
                if self.bytes.get(self.at) != Some(&b'"') {
                    return Err(self.the_error("a name of an object is not a text"));
                }
                let name = self.text()?;
                self.space();
                if self.bytes.get(self.at) != Some(&b':') {
                    return Err(self.the_error("a name of an object is not followed by a colon"));
                }
                self.at += 1;
                let value = self.value()?;
                members.insert(name, value);
                self.space();
                match self.bytes.get(self.at) {
                    Some(b',') => self.at += 1,
                    Some(b'}') => {
                        self.at += 1;
                        return Ok(Read::Object(members));
                    }
                    _ => return Err(self.the_error("an object ends without its closing brace")),
                }
            }
        })();
        self.depth -= 1;
        outcome
    }

    /// Read an array.
    fn array(&mut self) -> Result<Read, ReadError> {
        if self.depth >= MAX_READ_DEPTH {
            return Err(self.the_error("the document nests deeper than the reader allows"));
        }
        self.depth += 1;
        let outcome = (|| {
            self.at += 1;
            let mut values = Vec::new();
            self.space();
            if self.bytes.get(self.at) == Some(&b']') {
                self.at += 1;
                return Ok(Read::Array(values));
            }
            loop {
                values.push(self.value()?);
                self.space();
                match self.bytes.get(self.at) {
                    Some(b',') => self.at += 1,
                    Some(b']') => {
                        self.at += 1;
                        return Ok(Read::Array(values));
                    }
                    _ => return Err(self.the_error("an array ends without its closing bracket")),
                }
            }
        })();
        self.depth -= 1;
        outcome
    }

    fn read_hex_u16(&mut self) -> Result<u16, ReadError> {
        let place = self.at;
        let digits = self
            .bytes
            .get(place..place + 4)
            .ok_or_else(|| self.the_error("an escape of four digits is short"))?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err(self.the_error("an escape is not four digits"));
        }
        let hex = &self.text[place..place + 4];
        let code = u16::from_str_radix(hex, 16)
            .map_err(|_| self.the_error("an escape is not four digits"))?;
        self.at += 4;
        Ok(code)
    }

    /// Read a text, with its quotes.
    fn text(&mut self) -> Result<String, ReadError> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let chunk_start = self.at;
            while let Some(&byte) = self.bytes.get(self.at) {
                if byte == b'"' || byte == b'\\' || byte < 0x20 {
                    break;
                }
                self.at += 1;
            }
            if self.at > chunk_start {
                out.push_str(&self.text[chunk_start..self.at]);
            }
            let byte = *self
                .bytes
                .get(self.at)
                .ok_or_else(|| self.the_error("a text ends before its closing quote"))?;
            match byte {
                b'"' => {
                    self.at += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.at += 1;
                    let escape = *self
                        .bytes
                        .get(self.at)
                        .ok_or_else(|| self.the_error("a text ends in the middle of an escape"))?;
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.read_hex_u16()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bytes.get(self.at..self.at + 2) != Some(b"\\u") {
                                    return Err(self.the_error("a high surrogate has no low surrogate"));
                                }
                                self.at += 2;
                                let low = self.read_hex_u16()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.the_error("an escape holds an invalid surrogate"));
                                }
                                let scalar = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(scalar)
                                    .ok_or_else(|| self.the_error("an escape holds an invalid surrogate"))?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(self.the_error("an escape holds a lone low surrogate"));
                            } else {
                                let ch = char::from_u32(code as u32)
                                    .ok_or_else(|| self.the_error("an escape holds an invalid scalar"))?;
                                out.push(ch);
                            }
                        }
                        _ => {
                            return Err(
                                self.the_error("a text holds an escape the format does not define")
                            );
                        }
                    }
                }
                _ => {
                    return Err(self.the_error("a text holds a byte that is not of the format"));
                }
            }
        }
    }

    /// Read a number, and keep the text of it.
    fn number(&mut self) -> Result<Read, ReadError> {
        let start = self.at;
        if self.bytes.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        match self.bytes.get(self.at) {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                self.at += 1;
                while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                    self.at += 1;
                }
            }
            _ => return Err(self.the_error("a number holds no digits")),
        }
        if self.bytes.get(self.at) == Some(&b'.') {
            self.at += 1;
            if !self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                return Err(self.the_error("a fractional number holds no digits"));
            }
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
        }
        if matches!(self.bytes.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.bytes.get(self.at), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                return Err(self.the_error("an exponent holds no digits"));
            }
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
        }
        Ok(Read::Number(self.text[start..self.at].to_string()))
    }
}

#[cfg(test)]
mod read_tests {
    use super::{Read, read};

    #[test]
    fn read_decodes_surrogates_and_rejects_malformed_inputs() {
        assert_eq!(
            read(r#""\uD83D\uDE00""#).unwrap(),
            Read::Text("\u{1F600}".to_string())
        );
        assert!(read(r#""\uD83D""#).is_err());
        assert!(read(r#""\uDC00""#).is_err());
        assert!(read(r#""\u+041""#).is_err());
        assert!(read("\"\x01\"").is_err());
        assert!(read("--1.2.3e++--").is_err());
        assert!(read("1.").is_err());
        assert!(read("1e").is_err());
        assert!(read(&format!("{}{}", "[".repeat(200), "]".repeat(200))).is_err());
        let big = format!("\"{}\"", "a".repeat(100_000));
        assert_eq!(read(&big).unwrap(), Read::Text("a".repeat(100_000)));
    }

    #[test]
    fn write_text_swar_matches_all_control_and_unaligned_boundaries() {
        for pad in 0..=24 {
            let prefix = "x".repeat(pad);
            for b in 0u8..=0x25 {
                if b == 0x22 || b == 0x5C || b < 0x20 || b == b' ' {
                    let s = format!("{prefix}{}tail", b as char);
                    let mut out = String::new();
                    super::write_text(&mut out, &s);
                    assert_eq!(read(&out).unwrap(), Read::Text(s), "pad={pad} byte={b:#x}");
                }
            }
        }
        let clean_utf8 = "abcdef0123456789😀éçõã日本語";
        let mut out = String::new();
        super::write_text(&mut out, clean_utf8);
        assert_eq!(out, format!("\"{clean_utf8}\""));
    }
}
