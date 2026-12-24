//! The JSON the runner writes, and the one it reads back, backed by
//! [`tanukijson`].
//!
//! Writing streams compact RFC 8259 JSON fields directly into an output
//! `String` without materializing a value tree, delegating string escaping and
//! integer formatting to `tanukijson::JsonWriter` (runtime-dispatched SIMD /
//! 64-bit SWAR).
//!
//! Reading parses via `tanukijson::parse_tape` (two-stage SIMD / SWAR tape
//! parser, `#![no_std]` + `alloc` compatible) and projects the root tape into
//! [`Read`] for callers and tests that inspect reports by field name or array
//! index.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// A builder for one JSON object.
///
/// It writes the opening brace when the first field arrives, so an object
/// that has no field is `{}` and not a broken one.
pub struct Object {
    text: String,
    first: bool,
}

impl Object {
    /// A new object, with room for `capacity` bytes.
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
        self.field(name, |out| write_i64(out, value))
    }

    /// Write a field whose value is a truth value.
    pub fn boolean(&mut self, name: &str, value: bool) -> &mut Object {
        self.field(name, |out| {
            crate::bpath_prim::fast_push_str(out, if value { "true" } else { "false" });
        })
    }

    /// Write a field whose value is null.
    pub fn nothing(&mut self, name: &str) -> &mut Object {
        self.field(name, |out| crate::bpath_prim::fast_push_str(out, "null"))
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

    pub fn text(&mut self, name: &str, value: &str) -> &mut Self {
        self.field(name, |out| write_text(out, value))
    }

    pub fn number(&mut self, name: &str, value: i64) -> &mut Self {
        self.field(name, |out| write_i64(out, value))
    }

    pub fn boolean(&mut self, name: &str, value: bool) -> &mut Self {
        self.field(name, |out| {
            crate::bpath_prim::fast_push_str(out, if value { "true" } else { "false" });
        })
    }

    pub fn nothing(&mut self, name: &str) -> &mut Self {
        self.field(name, |out| crate::bpath_prim::fast_push_str(out, "null"))
    }

    /// Write a field whose value is a whole number, or null when absent.
    pub fn optional_number(&mut self, name: &str, value: Option<i64>) -> &mut Self {
        match value {
            Some(value) => self.number(name, value),
            None => self.nothing(name),
        }
    }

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

/// Write a signed 64-bit integer using `tanukijson`'s divisionless `DIGITS2` formatter.
#[inline]
fn write_i64(out: &mut String, value: i64) {
    // SAFETY: `JsonWriter::value_i64` only appends ASCII sign and digit bytes.
    tanukijson::JsonWriter::new(unsafe { out.as_mut_vec() }).value_i64(value);
}

/// Write the name of a field: the text, quoted and escaped.
#[inline]
fn write_name(out: &mut String, name: &str) {
    write_text(out, name);
}

/// Write a text as a JSON text, with the quotes, using `tanukijson`'s
/// runtime-dispatched SIMD/SWAR string escaping.
#[inline]
pub fn write_text(out: &mut String, value: &str) {
    // SAFETY: `JsonWriter::value_str` only appends valid UTF-8 bytes
    // (ASCII quotes, valid UTF-8 slices of `value`, and ASCII escape sequences).
    tanukijson::JsonWriter::new(unsafe { out.as_mut_vec() }).value_str(value);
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
    /// A number, kept as the text of it.
    Number(String),
    /// A text.
    Text(String),
    /// An array.
    Array(Vec<Read>),
    /// An object, keyed by member name.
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

    /// The names of the members of an object, in key order.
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

#[cfg(feature = "std")]
const MAX_RETAINED_READ_SCRATCH_INPUT_BYTES: usize = 256 * 1024;

#[cfg(feature = "std")]
std::thread_local! {
    static JSON_READ_SCRATCH: core::cell::RefCell<tanukijson::ParserScratch> =
        core::cell::RefCell::new(tanukijson::ParserScratch::new());
}

/// Read a JSON document via [`tanukijson::parse_tape_into`] (reusing a TLS
/// scratch buffer under `std`, falling back to [`tanukijson::parse_tape`] in
/// `no_std`).
pub fn read(text: &str) -> Result<Read, ReadError> {
    #[cfg(feature = "std")]
    {
        let mut scratch = JSON_READ_SCRATCH.with(|cell| cell.take());
        let mut tape = tanukijson::Tape::new();
        let res = tanukijson::parse_tape_into(text, &mut scratch, &mut tape);
        if text.len() <= MAX_RETAINED_READ_SCRATCH_INPUT_BYTES {
            JSON_READ_SCRATCH.with(|cell| {
                *cell.borrow_mut() = scratch;
            });
        }
        res.map_err(|err| ReadError {
            reason: err.message,
            at: line_col_to_byte_offset(text, err.line, err.col),
        })?;
        Ok(read_from_tape(tape.root()))
    }
    #[cfg(not(feature = "std"))]
    {
        let tape = tanukijson::parse_tape(text).map_err(|err| ReadError {
            reason: err.message,
            at: line_col_to_byte_offset(text, err.line, err.col),
        })?;
        Ok(read_from_tape(tape.root()))
    }
}

fn line_col_to_byte_offset(text: &str, line: usize, col: usize) -> usize {
    let bytes = text.as_bytes();
    let mut cur_line = 1usize;
    let mut line_start = 0usize;
    for (idx, &b) in bytes.iter().enumerate() {
        if cur_line == line {
            break;
        }
        if b == b'\n' {
            cur_line += 1;
            line_start = idx + 1;
        }
    }
    line_start
        .saturating_add(col.saturating_sub(1))
        .min(bytes.len())
}

fn read_from_tape(val: tanukijson::TapeValue<'_, '_>) -> Read {
    match val.node() {
        tanukijson::TapeNode::Null => Read::Null,
        tanukijson::TapeNode::Bool(b) => Read::Bool(b),
        tanukijson::TapeNode::I64(n) => Read::Number(n.to_string()),
        tanukijson::TapeNode::U64(n) => Read::Number(n.to_string()),
        tanukijson::TapeNode::F64(_) => Read::Number(val.to_json_string()),
        tanukijson::TapeNode::StrBorrowed { .. } | tanukijson::TapeNode::StrOwned { .. } => {
            Read::Text(val.as_str().unwrap_or_default().to_string())
        }
        tanukijson::TapeNode::Array { count, .. } => {
            let mut values = Vec::with_capacity(count as usize);
            for item in val.array_iter() {
                values.push(read_from_tape(item));
            }
            Read::Array(values)
        }
        tanukijson::TapeNode::Object { .. } => {
            let mut members = BTreeMap::new();
            for (name, member) in val.object_iter() {
                members.insert(name.to_string(), read_from_tape(member));
            }
            Read::Object(members)
        }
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
    fn write_text_simd_matches_all_control_and_unaligned_boundaries() {
        for pad in 0..=68 {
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
