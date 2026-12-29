//! The dump of an object: `ObjDump` writes what an object holds to a memory,
//! and `ObjLoad` makes the object back.
//!
//! # The format
//!
//! The dump is the container of the fork of the AHK_H, and not the container
//! the tree wrote before: the bytes that a binary of the fork writes are the
//! bytes that the tree reads, and the bytes that the tree writes are the
//! bytes that the fork reads. The format was measured on the binaries of the
//! fork (the v1-H 1.1.37.02 and the v2-H 2.0-beta.1), and the source of the
//! v1-H is the authority of the rules of the h1
//! (`source/script_object_bif.cpp`: `ObjRawDump` 665-985, `BIF_ObjDump`
//! 991-1081, `ObjRawLoad` 1087-1322, `BIF_ObjLoad` 1329-1400).
//!
//! Under the h1 the container is an `__int64` with the size of the body and
//! the body, and the body is the pairs of the object: the key of a pair takes
//! the negative tag and the value the positive one.
//!
//! | the tag of the key | the tag of the value | what it carries |
//! |---|---|---|
//! | -12 | 12 | the place of an object the dump met already |
//! | -11 | 11 | the size of the dump of an object and its dump |
//! | -10 | 10 | the length of a text and its bytes |
//! | -9 | 9 | a number with a point |
//! | -8 | 8 | a whole number that does not fit in thirty-two bits |
//! | -7 | 7 | a whole number that does not fit in the machine |
//! | -6 | 6 | a whole number above 65535 |
//! | -5 | 5 | a whole number of thirty-two bits |
//! | -4 | 4 | a whole number above 255 |
//! | -3 | 3 | a whole number of sixteen bits |
//! | -2 | 2 | a whole number of eight bits |
//! | -1 | 1 | a whole number of eight bits and a sign |
//!
//! Under the h2 the container is a tag that says what the thing is, an
//! `__int64` with the size of the body and the body: the tag of the root is
//! -13 for an object, -15 for an array, -17 for a map and -19 for a buffer,
//! and the tag of a value is 13 for an object, 15 for an array, 17 for a map
//! and 19 for a buffer. The name of a property is the tag -11 and a text, and
//! the key of a map is the tag -10 and a text. The object the dump met
//! already is the tag 12 and its place, in both gates, and a value of the
//! COM is the tag 20, the kind of it and the value of it.
//!
//! # The text of a pair
//!
//! Under the h1 the fork reads the contents of the variable that holds the
//! value, and the contents decide the tag: a text that is the canonical text
//! of the number it holds is written with the tag of that number, and every
//! other text is written with the tag of a text. The number with a point is
//! a text as well -- the fork writes "1.5" and not the number -- and the
//! empty text has a length of zero and no NUL. The contents of a variable of
//! a number are the text of the number itself, and not the text of the
//! format of the floats: the `SetFormat` of the v1 does not change them.
//!
//! Under the h2 the kind of the value is kept: a number is a number, a text
//! is a text, and a number with a point is the tag 9 and the number.
//!
//! # The order of the pairs
//!
//! The fork keeps the integer keys of an object in a section of their own and
//! the string keys in another, and the dump writes the integer section first
//! (the keys by their value) and the string section after (the names by
//! `_tcsicmp`, the comparison without regard to the case). The tree has one
//! table of names and cannot tell an integer key of the fork from a string
//! key that looks like one -- `o[1]` and `o["1"]` are two fields of the fork
//! and one property of the tree -- and it reads the value of the pair for the
//! answer: the pair of a number is a pair of the integer section, and the pair
//! of a text is a pair of the string section.
//!
//! Under the h2 there is no section: the properties of an object are
//! enumerated in the order of their names.
//!
//! # Nothing here trusts its input
//!
//! A dump arrives from a file or from the memory of a script. A size that is
//! longer than the bytes left, a tag the format does not have, a text that is
//! not a whole number of units, a nesting deeper than the tree walks, a place
//! that names no object: each is an error with the reason, and nothing is
//! made for what the dump asks before the bytes are seen to be there.
//!
//! # The compressed container
//!
//! `ObjDump` may wrap the plain container in the compressed one of the fork
//! (`CompressBuffer` and `DecompressBuffer` of `source/util.cpp` of both
//! forks): a head of twenty bytes and a body. The head is the signature of a
//! local file of a zip, the hash of the body, the size of the body, the size
//! of the plain bytes and the size of the ciphered body.
//!
//! | the place | what it holds |
//! |---|---|
//! | 0 | the signature `0x04034b50`, the four bytes of `PK\x03\x04` |
//! | 4 | the four bytes `HashData` of `shlwapi` gives for the body |
//! | 8 | the size of the body |
//! | 12 | the size of the plain bytes |
//! | 16 | the size of the ciphered body, and zero when there is no password |
//!
//! The body is a stream of deflate with nothing around it -- the raw memory
//! of the fork -- and it is the plain bytes themselves when the stream is not
//! shorter than they are. With a password the body is the base64 of that
//! stream, `CryptBinaryToStringA` of the machine writes it sixty-four
//! characters a line with a CRLF after every line, and the cipher of the
//! machine (`CryptAES`, AES of 256 bits by default) is applied to it and to
//! the NUL that ends it; the size the cipher answers is what the head holds
//! at the place 16.
//!
//! The hash is not the tree's: both forks call `HashData` of `shlwapi`, and
//! the tree calls it too. A desktop that cannot make the call refuses with
//! the reason of the machine, and so does one whose cipher is not there.
//!
//! Measured on the binaries of the fork: the dump of `{a:1, b:"two"}` under
//! the h1 is 53 bytes plain and 48 in the container; under the h2 it is 54
//! and 49; with the password `secret` it is 68 under both gates; and a
//! container whose hash is not the one of its body, whose password is not
//! the one of the cipher, or whose body is not all there, is refused with
//! `ObjLoad: Password mismatch.`.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::runtime::{Object, Runtime, RuntimeFailure, SharedCell, Value};

/// The deepest the values may nest before the tree refuses to walk them.
const THE_DEPTH: usize = 256;

// -- the tags of the pairs ----------------------------------------------------------

/// A value that is an object the dump met already: the place of it among the
/// objects of the dump.
const THE_SAME_OBJECT: u8 = 12;
/// A value that is an object the dump meets for the first time: the size of
/// its dump and its dump.
const AN_OBJECT: u8 = 11;
/// A value that is a text: the length of it and its bytes.
const A_TEXT: u8 = 10;
/// A value that is a number with a point.
const A_DOUBLE: u8 = 9;
/// A value that is a whole number that does not fit in thirty-two bits.
const A_WHOLE_NUMBER: u8 = 8;
/// A value that is a whole number that does not fit in the machine.
const A_BIG_NUMBER: u8 = 7;
/// A value that is a whole number above 65535.
const AN_UINT: u8 = 6;
/// A value that is a whole number of thirty-two bits.
const AN_INT: u8 = 5;
/// A value that is a whole number above 255.
const A_USHORT: u8 = 4;
/// A value that is a whole number of sixteen bits.
const A_SHORT: u8 = 3;
/// A value that is a whole number of eight bits.
const A_BYTE: u8 = 2;
/// A value that is a whole number of eight bits and a sign.
const A_CHAR: u8 = 1;

// -- the kinds of the h2 ------------------------------------------------------------

/// A value that is an object: the size of its dump and its dump.
const AN_OBJECT_OF_THE_H2: u8 = 13;
/// A value that is an array: the size of its dump and its dump.
const AN_ARRAY_OF_THE_H2: u8 = 15;
/// A value that is a map: the size of its dump and its dump.
const A_MAP_OF_THE_H2: u8 = 17;
/// A value that is a buffer: the size of it and its bytes.
const A_BUFFER_OF_THE_H2: u8 = 19;
/// A value of the COM: the kind of it, and the number or the text of it.
const A_COM_VALUE: u8 = 20;

/// The classes whose objects the dump carries without being a class of the
/// script. Every other class of the runtime is refused.
const THE_CLASSES_CARRIED: &[&str] = &["object", "map", "array", "buffer", "struct", "comvalue"];

/// The keys the runtime keeps the state of a collection under: they are
/// properties of the object, and they are not a thing of the script.
const THE_STATES: [&str; 3] = [
    crate::classes::array::STATE,
    crate::classes::map::STATE,
    crate::classes::buffer::STATE,
];

/// The kinds of the values of the COM the page of the h2 lists, by the
/// `VARENUM` of the machine: `VT_EMPTY`, `VT_NULL`, `VT_BOOL`, `VT_I2`,
/// `VT_I4`, `VT_R4`, `VT_R8`, `VT_CY`, `VT_DATE`, `VT_BSTR`, `VT_I1`,
/// `VT_UI1`, `VT_UI2`, `VT_UI4`, `VT_I8`, `VT_UI8`, `VT_INT` and `VT_UINT`.
const THE_KINDS_OF_THE_COM: &[i64] = &[
    crate::classes::comvalue::THE_EMPTY,
    1,
    2,
    crate::classes::comvalue::THE_I4,
    4,
    crate::classes::comvalue::THE_R8,
    6,
    7,
    crate::classes::comvalue::THE_BSTR,
    11,
    16,
    17,
    18,
    19,
    crate::classes::comvalue::THE_I8,
    21,
    22,
    23,
];

/// The reason of a failure of the runtime, as the dump gives it.
fn the_reason(failure: &RuntimeFailure) -> String {
    crate::runtime::the_message_of(failure)
}

/// Whether a property of an object is one the script wrote: the runtime
/// keeps the state of its collections and the base of an object under keys
/// of its own, which a name of a property does not repeat.
fn the_name_is_of_the_script(name: &str) -> bool {
    !THE_STATES.contains(&name)
        && name != crate::runtime::BASE
        && name != crate::runtime::CLASS_NAME
        && !name.starts_with('\u{0}')
        && !name.starts_with('\u{1}')
}

/// The value a property reads. A property the script defined is a
/// descriptor of the runtime, and the dump keeps the value of it; a
/// property that only gets, sets or calls keeps code, and is not carried.
fn the_value_of_the_property(value: &Value) -> Option<Value> {
    match value {
        Value::Object(object) if object.borrow().class == crate::runtime::DESCRIPTOR => {
            object.borrow().value_of("value")
        }
        other => Some(other.clone()),
    }
}

/// The properties of an object the dump carries, in the order the object
/// keeps them.
///
/// The name of a property is the one the script wrote it with, and not the
/// key of the table of the runtime: the key is the name in lower case, and
/// the fork writes the name as it is.
fn the_properties(object: &Object) -> Vec<(String, Value)> {
    let mut carried = Vec::new();
    for (_, property) in crate::runtime::the_properties_in_the_order_of_the_object(object) {
        if !the_name_is_of_the_script(&property.name) {
            continue;
        }
        if let Some(value) = the_value_of_the_property(&property.value) {
            carried.push((property.name.clone(), value));
        }
    }
    carried
}

/// Whether an object is one the dump carries: a plain object, a collection,
/// a buffer, a structure, a value of the COM, or an instance of a class the
/// script wrote.
///
/// The plain object of the dialect is carried as well: the object of the v1
/// has no class at all -- its `__Class` is empty -- and the object of the v2
/// is of the class of the dialect.
fn the_class_is_carried(rt: &Runtime<'_>, class: &str) -> bool {
    THE_CLASSES_CARRIED.contains(&class)
        || rt.the_class_is_of_the_script(class)
        || class.eq_ignore_ascii_case(rt.dialect().class_of_an_object())
}

/// The text of a `VT_BSTR` of the COM: the machine keeps the length of the
/// string in the four bytes before the pointer, and the units of two bytes
/// after it.
fn the_text_of_the_bstr(rt: &mut Runtime<'_>, address: i64) -> Result<String, String> {
    const THE_MOST_A_STRING_HOLDS: usize = 0x7fff_ffff;
    const NOT_READABLE: &str = "the text of the value of the COM is not readable.";
    if address == 0 {
        return Ok(String::new());
    }
    let prefix = rt.desktop().read_memory(address - 4, 4).map_err(|_| NOT_READABLE)?;
    let Some(prefix) = prefix.get(..4) else {
        return Err(NOT_READABLE.to_string());
    };
    let bytes = u32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
    if bytes > THE_MOST_A_STRING_HOLDS {
        return Err("the text of the value of the COM is not a string.".to_string());
    }
    let body = rt.desktop().read_memory(address, bytes as i64).map_err(|_| NOT_READABLE)?;
    if body.len() < bytes {
        return Err(NOT_READABLE.to_string());
    }
    let (pairs, _) = body[..bytes].as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Ok(crate::text16::the_text_of(&units))
}

/// The number a text holds, when the text is the canonical text of that
/// number.
///
/// The fork writes a text with the tag of a number when the text is the
/// canonical text of the number it holds: `ITOA64(ATOI64(text)) == text`
/// (`source/script_object_bif.cpp:772`). The tree reads the number the text
/// holds and writes the text of the number back, and the two are the same
/// when the text is the canonical text of the number.
fn the_number_of_the_text(text: &str) -> Option<i64> {
    let number = text.parse::<i64>().ok()?;
    (number.to_string() == text).then_some(number)
}

/// The text of a value, the way the fork reads the contents of the variable
/// that holds it.
///
/// The contents of a variable of a number are the text of the number itself,
/// and not the text of the format of the floats: the `SetFormat` of the v1
/// does not change them. Measured on the binary of the v1-H: the contents of
/// a variable of the float 3.5 are "3.5" and not "3.500000", and the dump of
/// it is the text "3.5".
fn the_text_of_the_value(value: &Value) -> String {
    match value {
        Value::Int(number) => number.to_string(),
        Value::Text(text) => text.as_str().to_string(),
        // The absent value has no contents: the fork writes the empty text.
        Value::Unset | Value::Skipped => String::new(),
        other => other.to_text(),
    }
}

/// The names of the fork are compared without regard to the case: `_tcsicmp`
/// (`source/script_object.h:137`).
fn the_names_are_told_apart(left: &str, right: &str) -> Ordering {
    let left = left.as_bytes();
    let right = right.as_bytes();
    for (left, right) in left.iter().zip(right.iter()) {
        let left = left.to_ascii_lowercase();
        let right = right.to_ascii_lowercase();
        if left != right {
            return left.cmp(&right);
        }
    }
    left.len().cmp(&right.len())
}

/// The number of the key of a pair, when the pair is of the integer section
/// of the fork: the key is the canonical text of a number and the value is
/// a number.
fn the_number_of_the_pair(pair: &(String, Value)) -> Option<i64> {
    let key = the_number_of_the_text(&pair.0)?;
    the_number_of_the_text(&the_text_of_the_value(&pair.1))?;
    Some(key)
}

/// The pairs of an object in the order of the fork: the integer section
/// first, and the string section after.
fn the_pairs_in_the_order_of_the_fork(pairs: &[(String, Value)]) -> Vec<&(String, Value)> {
    let mut ordered: Vec<&(String, Value)> = pairs.iter().collect();
    ordered.sort_by(|left, right| {
        let number_of_the_left = the_number_of_the_pair(left);
        let number_of_the_right = the_number_of_the_pair(right);
        match (number_of_the_left, number_of_the_right) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => the_names_are_told_apart(&left.0, &right.0),
        }
    });
    ordered
}

/// The pairs of an object in the order of the h2: the order of the names.
fn the_pairs_in_the_order_of_the_h2(pairs: &[(String, Value)]) -> Vec<&(String, Value)> {
    let mut ordered: Vec<&(String, Value)> = pairs.iter().collect();
    ordered.sort_by(|left, right| the_names_are_told_apart(&left.0, &right.0));
    ordered
}

/// The place of an item of an array: the number of its key.
fn the_place_of_the_key(key: &Value) -> Option<i64> {
    match key {
        Value::Int(number) => Some(*number),
        Value::Text(text) => text.as_str().parse::<i64>().ok(),
        _ => None,
    }
}

/// The tag of a value: the key of a pair takes the negative one and the value
/// the positive one.
fn the_tag(tag: u8, as_a_key: bool) -> u8 {
    if as_a_key {
        (tag as i8).wrapping_neg() as u8
    } else {
        tag
    }
}

/// Dump the object: the container of the fork, with the body of it.
pub fn dump(value: &Value, rt: &mut Runtime<'_>, line: u32) -> Result<Vec<u8>, String> {
    if !matches!(value, Value::Object(_)) {
        return Err("ObjDump wants an object.".to_string());
    }
    let the_h2 = !rt.dialect().is_the_v1();
    let mut the_dump = TheDump {
        bytes: Vec::new(),
        met: Vec::new(),
        the_h2,
    };
    // The body of the container: the pairs of the object, or the items of an
    // array, or the pairs of a map, or the bytes of a buffer.
    let (tag, body) = the_dump.the_body_of_the_root(value, 0, rt, line)?;
    let mut out = Vec::new();
    if the_h2 {
        // The tag of the root says what the thing is.
        out.push((tag as i8).wrapping_neg() as u8);
    }
    out.extend_from_slice(&(body.len() as i64).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// The reason a dump is shorter than it says.
const THE_END: &str = "the dump ends before its values do";

/// Make the object back out of the bytes of a dump.
pub fn load(bytes: &[u8], rt: &mut Runtime<'_>, line: u32) -> Result<Value, String> {
    let the_h2 = !rt.dialect().is_the_v1();
    let mut source = TheSource {
        bytes,
        at: 0,
        end: bytes.len(),
        ends: Vec::new(),
        made: Vec::new(),
        the_h2,
    };
    if the_h2 {
        // The tag of the root says what the thing is.
        let tag = source.the_u8()? as i8;
        let size = source.the_size()?;
        source.the_body(size)?;
        let value = source.the_thing_of_the_root(tag, rt, line, 0);
        source.the_body_is_done();
        return value;
    }
    let size = source.the_size()?;
    source.the_body(size)?;
    let value = source.the_object_of_the_h1(0);
    source.the_body_is_done();
    value
}

/// The dump being written.
struct TheDump {
    /// The bytes of the body of the container.
    bytes: Vec<u8>,
    /// The objects written so far: the second time one of them is met, its
    /// place is written instead of the object again.
    met: Vec<SharedCell<Object>>,
    /// Whether the dump is the one of the h2.
    the_h2: bool,
}

impl TheDump {
    fn the_u8(&mut self, byte: u8) {
        self.bytes.push(byte);
    }

    fn the_i64(&mut self, number: i64) {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn the_u32(&mut self, number: u32) {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn the_u16(&mut self, number: u16) {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn the_i16(&mut self, number: i16) {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn the_i32(&mut self, number: i32) {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    fn the_double(&mut self, number: f64) {
        self.bytes.extend_from_slice(&number.to_bits().to_le_bytes());
    }

    /// A text: the length of it in bytes and the bytes of it. The length
    /// counts the NUL that ends the text of the fork, and the text that is
    /// empty has a length of zero and no NUL.
    fn the_text(&mut self, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.is_empty() {
            self.the_i64(0);
            return;
        }
        self.the_i64((units.len() * 2 + 2) as i64);
        for unit in units {
            self.bytes.extend_from_slice(&unit.to_le_bytes());
        }
        self.bytes.extend_from_slice(&[0, 0]);
    }

    /// A whole number: the tag of its magnitude and the number.
    ///
    /// The order of the branches is the order of the fork
    /// (`source/script_object_bif.cpp:791-846`).
    fn the_number(&mut self, number: i64, as_a_key: bool) {
        if number > 4294967295 {
            self.the_u8(the_tag(A_WHOLE_NUMBER, as_a_key));
            self.the_i64(number);
        } else if number > 65535 {
            self.the_u8(the_tag(AN_UINT, as_a_key));
            self.the_u32(number as u32);
        } else if number > 255 {
            self.the_u8(the_tag(A_USHORT, as_a_key));
            self.the_u16(number as u16);
        } else if number > -1 {
            self.the_u8(the_tag(A_BYTE, as_a_key));
            self.the_u8(number as u8);
        } else if number > -129 {
            self.the_u8(the_tag(A_CHAR, as_a_key));
            self.the_u8(number as i8 as u8);
        } else if number > -32769 {
            self.the_u8(the_tag(A_SHORT, as_a_key));
            self.the_i16(number as i16);
        } else if number >= i32::MIN as i64 {
            self.the_u8(the_tag(AN_INT, as_a_key));
            self.the_i32(number as i32);
        } else {
            self.the_u8(the_tag(A_BIG_NUMBER, as_a_key));
            self.the_i64(number);
        }
    }

    /// The body of the container of the root, and the tag that says what the
    /// root is under the h2.
    fn the_body_of_the_root(
        &mut self,
        value: &Value,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(u8, Vec<u8>), String> {
        let Value::Object(object) = value else {
            return Err("ObjDump wants an object.".to_string());
        };
        let class = object.borrow().class.clone();
        let tag = match class.as_str() {
            "array" => AN_ARRAY_OF_THE_H2,
            "map" => A_MAP_OF_THE_H2,
            "buffer" => A_BUFFER_OF_THE_H2,
            _ => AN_OBJECT_OF_THE_H2,
        };
        // The root is the place 0 of the objects of the dump: the object that
        // is met again is written with its place, and the place of the root
        // is the first one.
        self.met.push(object.clone());
        let body = self.the_body_of_the_object(object, depth, rt, line)?;
        Ok((tag, body))
    }

    /// The body of an object: the pairs of it, or the items of an array, or
    /// the pairs of a map, or the bytes of a buffer.
    ///
    /// The body is written apart, because the size of it comes before it.
    fn the_body_of_the_object(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<Vec<u8>, String> {
        let outer = core::mem::take(&mut self.bytes);
        let written = self.the_body_written(object, depth, rt, line);
        let body = core::mem::replace(&mut self.bytes, outer);
        written?;
        Ok(body)
    }

    /// The body of an object, written in the bytes of the dump.
    fn the_body_written(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        let class = object.borrow().class.clone();
        match class.as_str() {
            "array" => self.the_items_of_the_array(object, depth, rt, line),
            "map" => self.the_pairs_of_the_map(object, depth, rt, line),
            "buffer" => self.the_bytes_of_the_buffer(object, line),
            "struct" => self.the_fields_of_the_struct(object, depth, rt, line),
            "comvalue" => self.the_com_value(object, rt, line),
            _ => self.the_pairs_of_the_object(object, depth, rt, line),
        }
    }

    /// The pairs of an object: the key of each one and its value.
    fn the_pairs_of_the_object(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        let properties = the_properties(&object.borrow());
        let ordered = if self.the_h2 {
            the_pairs_in_the_order_of_the_h2(&properties)
        } else {
            the_pairs_in_the_order_of_the_fork(&properties)
        };
        for (name, value) in ordered {
            self.the_key_of_a_property(name);
            self.the_value(value, depth + 1, rt, line)?;
        }
        Ok(())
    }

    /// The items of an array: the key of each one is its place.
    fn the_items_of_the_array(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        let value = Value::Object(object.clone());
        let length = crate::classes::array::the_number_of_the_places(&value);
        for index in 1..=length as i64 {
            if !crate::classes::array::has_the_key(&value, index) {
                // A place without a value of its own is a hole, and the fork
                // has no tag for it: the empty text stands for it.
                self.the_key_of_a_place(index);
                self.the_text_of_the_empty();
                continue;
            }
            let item = crate::classes::array::item(&Value::Int(index), &value, rt, line)
                .unwrap_or(Ok(Value::Unset))
                .map_err(|failure| the_reason(&failure))?;
            self.the_key_of_a_place(index);
            self.the_value(&item, depth + 1, rt, line)?;
        }
        Ok(())
    }

    /// The pairs of a map: the key of each one is a value of its own.
    fn the_pairs_of_the_map(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        let value = Value::Object(object.clone());
        let pairs = crate::classes::map::the_pairs(&value).unwrap_or_default();
        for (key, item) in &pairs {
            self.the_key_of_a_map(key, depth, rt, line)?;
            self.the_value(item, depth + 1, rt, line)?;
        }
        Ok(())
    }

    /// The bytes of a buffer.
    fn the_bytes_of_the_buffer(
        &mut self,
        object: &SharedCell<Object>,
        line: u32,
    ) -> Result<(), String> {
        let value = Value::Object(object.clone());
        let bytes = crate::classes::buffer::raw_bytes(&value, line)
            .map_err(|failure| the_reason(&failure))?;
        self.bytes.extend_from_slice(&bytes);
        Ok(())
    }

    /// The fields of a structure: they are the properties of a plain object
    /// under the h1, and the pairs of an unsorted map under the h2.
    fn the_fields_of_the_struct(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        let value = Value::Object(object.clone());
        let pairs = crate::h::struct_object::the_pairs(&value, rt, line)
            .map_err(|failure| the_reason(&failure))?;
        for (name, field) in &pairs {
            self.the_key_of_a_property(&name.to_text());
            self.the_value(field, depth + 1, rt, line)?;
        }
        Ok(())
    }

    /// A value of the COM: the kind of it, and the number or the text of it.
    ///
    /// The h1 has no tag for it: the page of the h1 says that the objects of
    /// the COM are not carried.
    fn the_com_value(
        &mut self,
        object: &SharedCell<Object>,
        rt: &mut Runtime<'_>,
        _line: u32,
    ) -> Result<(), String> {
        if !self.the_h2 {
            return Err(
                "an object of the class comvalue is not one the dump carries.".to_string(),
            );
        }
        let value = Value::Object(object.clone());
        let (Some(kind), Some(number), Some(_flags)) = (
            crate::classes::comvalue::the_kind_of_the_value(&value),
            crate::classes::comvalue::the_number_of(&value),
            crate::classes::comvalue::the_flags_of_the_value(&value),
        ) else {
            return Err("the value of the COM has no state.".to_string());
        };
        if !THE_KINDS_OF_THE_COM.contains(&kind) {
            return Err(format!(
                "the kind {kind} of a value of the COM is not one the dump carries."
            ));
        }
        self.the_u8(A_COM_VALUE);
        if kind == crate::classes::comvalue::THE_BSTR {
            // The string of the machine at the pointer: what a dump keeps is
            // the text and not the pointer.
            let text = the_text_of_the_bstr(rt, number)?;
            let units: Vec<u16> = text.encode_utf16().collect();
            self.the_i64((units.len() * 2 + 2) as i64);
            self.the_u8(kind as u8);
            for unit in units {
                self.bytes.extend_from_slice(&unit.to_le_bytes());
            }
            self.bytes.extend_from_slice(&[0, 0]);
            return Ok(());
        }
        // The number of the value is the number of the machine, and the
        // bytes of it are the ones of the `VARIANT`.
        self.the_i64(9);
        self.the_u8(kind as u8);
        if kind == crate::classes::comvalue::THE_R8 {
            self.the_double(f64::from_bits(number as u64));
        } else {
            self.the_i64(number);
        }
        Ok(())
    }

    /// The key of a property: the name of it.
    ///
    /// Under the h1 the name is the text of the key, and the tag of it is the
    /// one the fork gives a text that is the canonical text of a number. Under
    /// the h2 the name is a text, and the tag of it is the one of a new
    /// object.
    fn the_key_of_a_property(&mut self, name: &str) {
        if self.the_h2 {
            self.the_u8(the_tag(AN_OBJECT, true));
            self.the_text(name);
            return;
        }
        match the_number_of_the_text(name) {
            Some(number) => self.the_number(number, true),
            None => {
                self.the_u8(the_tag(A_TEXT, true));
                self.the_text(name);
            }
        }
    }

    /// The key of a pair of a map: a value of its own (written with negative key tags).
    fn the_key_of_a_map(
        &mut self,
        key: &Value,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        match key {
            Value::Object(object) => {
                // The key of a map may be an object: the fork writes it as
                // one, and the tree writes it as one too.
                let place = self
                    .met
                    .iter()
                    .position(|seen| SharedCell::ptr_eq(seen, object));
                match place {
                    Some(place) => {
                        self.the_u8(the_tag(THE_SAME_OBJECT, true));
                        self.the_i64(place as i64);
                    }
                    None => {
                        let class = object.borrow().class.clone();
                        if !the_class_is_carried(rt, &class) {
                            return Err(format!(
                                "an object of the class {class} is not one the dump carries."
                            ));
                        }
                        self.met.push(object.clone());
                        let body = self.the_body_of_the_object(object, depth, rt, line)?;
                        self.the_u8(the_tag(AN_OBJECT, true));
                        self.the_i64(body.len() as i64);
                        self.bytes.extend_from_slice(&body);
                    }
                }
                Ok(())
            }
            Value::Int(number) if self.the_h2 => {
                self.the_number(*number, true);
                Ok(())
            }
            Value::Float(number) if self.the_h2 => {
                self.the_u8(the_tag(A_DOUBLE, true));
                self.the_double(*number);
                Ok(())
            }
            Value::Text(text) if self.the_h2 => {
                self.the_u8(the_tag(A_TEXT, true));
                self.the_text(text.as_str());
                Ok(())
            }
            Value::Unset | Value::Skipped => {
                self.the_u8(the_tag(A_TEXT, true));
                self.the_i64(0);
                Ok(())
            }
            other => {
                // Measured on h-v1 1.1.37.02-H: literal floats stay `Value::Text`
                // while computed `Value::Float` values format with the active
                // `SetFormat, Float` at dump time.
                let text = match other {
                    Value::Float(_) => rt.the_text_of(other),
                    _ => the_text_of_the_value(other),
                };
                match the_number_of_the_text(&text) {
                    Some(number) => self.the_number(number, true),
                    None => {
                        self.the_u8(the_tag(A_TEXT, true));
                        self.the_text(&text);
                    }
                }
                Ok(())
            }
        }
    }

    /// The key of a place of an array: the number of it.
    fn the_key_of_a_place(&mut self, index: i64) {
        self.the_number(index, true);
    }

    /// The empty text: the tag of a text and no length.
    fn the_text_of_the_empty(&mut self) {
        self.the_u8(A_TEXT);
        self.the_i64(0);
    }

    /// A value: the tag, and what the tag names.
    fn the_value(
        &mut self,
        value: &Value,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        if depth > THE_DEPTH {
            return Err(format!(
                "the object nests more than {THE_DEPTH} levels."
            ));
        }
        match value {
            Value::Object(object) => self.the_object(object, depth, rt, line),
            Value::Unset | Value::Skipped => {
                // The fork has no tag for the absent value: the contents of a
                // variable that has none are the empty text.
                self.the_text_of_the_empty();
                Ok(())
            }
            Value::Int(number) if self.the_h2 => {
                self.the_number(*number, false);
                Ok(())
            }
            Value::Float(number) if self.the_h2 => {
                self.the_u8(A_DOUBLE);
                self.the_double(*number);
                Ok(())
            }
            Value::Text(text) if self.the_h2 => {
                self.the_u8(A_TEXT);
                self.the_text(text.as_str());
                Ok(())
            }
            other => {
                // Under the h1 the contents of the variable decide the tag:
                // a text that is the canonical text of a number is a number,
                // and every other text is a text. Computed `Value::Float`
                // values format with the active `SetFormat, Float` (measured
                // on h-v1 1.1.37.02-H).
                let text = match other {
                    Value::Float(_) => rt.the_text_of(other),
                    _ => the_text_of_the_value(other),
                };
                match the_number_of_the_text(&text) {
                    Some(number) => self.the_number(number, false),
                    None => {
                        self.the_u8(A_TEXT);
                        self.the_text(&text);
                    }
                }
                Ok(())
            }
        }
    }

    /// An object: its place when it was met, and the first time everything
    /// its class keeps.
    fn the_object(
        &mut self,
        object: &SharedCell<Object>,
        depth: usize,
        rt: &mut Runtime<'_>,
        line: u32,
    ) -> Result<(), String> {
        if let Some(place) = self
            .met
            .iter()
            .position(|seen| SharedCell::ptr_eq(seen, object))
        {
            // The object is met again: its place is written.
            self.the_u8(THE_SAME_OBJECT);
            self.the_i64(place as i64);
            return Ok(());
        }
        let class = object.borrow().class.clone();
        if !the_class_is_carried(rt, &class) {
            return Err(format!(
                "an object of the class {class} is not one the dump carries."
            ));
        }
        // The object has its place before anything it holds is written: an
        // object that holds itself is a place, and not the walk of it again.
        self.met.push(object.clone());
        let body = self.the_body_of_the_object(object, depth, rt, line)?;
        let tag = match class.as_str() {
            "array" => AN_ARRAY_OF_THE_H2,
            "map" => A_MAP_OF_THE_H2,
            "buffer" => A_BUFFER_OF_THE_H2,
            _ => AN_OBJECT_OF_THE_H2,
        };
        if self.the_h2 {
            self.the_u8(tag);
        } else {
            self.the_u8(AN_OBJECT);
        }
        self.the_i64(body.len() as i64);
        self.bytes.extend_from_slice(&body);
        Ok(())
    }
}

/// The dump being read.
struct TheSource<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The end of the body that is read: the pairs of a body end there.
    end: usize,
    /// The ends of the bodies that are left, one for each body that is read.
    ends: Vec<usize>,
    /// The objects made so far: the place of one is what a tag names the
    /// second time the object is met.
    made: Vec<Value>,
    the_h2: bool,
}

impl<'a> TheSource<'a> {
    fn the_u8(&mut self) -> Result<u8, String> {
        if self.at >= self.end {
            return Err(THE_END.to_string());
        }
        let byte = *self
            .bytes
            .get(self.at)
            .ok_or_else(|| THE_END.to_string())?;
        self.at += 1;
        Ok(byte)
    }

    /// The next `count` bytes: the count is one the dump gave, and it is
    /// refused before anything is made for it.
    fn the_rest(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(count)
            .ok_or_else(|| THE_END.to_string())?;
        if end > self.end {
            return Err(THE_END.to_string());
        }
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| THE_END.to_string())?;
        self.at = end;
        Ok(slice)
    }

    fn the_i64(&mut self) -> Result<i64, String> {
        let bytes = self.the_rest(8)?;
        Ok(i64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    fn the_u32(&mut self) -> Result<u32, String> {
        let bytes = self.the_rest(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn the_u16(&mut self) -> Result<u16, String> {
        let bytes = self.the_rest(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn the_i16(&mut self) -> Result<i16, String> {
        let bytes = self.the_rest(2)?;
        Ok(i16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn the_i32(&mut self) -> Result<i32, String> {
        let bytes = self.the_rest(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn the_double(&mut self) -> Result<f64, String> {
        let bytes = self.the_rest(8)?;
        Ok(f64::from_bits(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ])))
    }

    /// The size of a body: it is the number of the bytes that follow, and it
    /// is never a negative one.
    fn the_size(&mut self) -> Result<usize, String> {
        let size = self.the_i64()?;
        if size < 0 {
            return Err("the dump says a body of a negative size.".to_string());
        }
        Ok(size as usize)
    }

    /// The body that follows: the pairs of it end where it ends.
    fn the_body(&mut self, size: usize) -> Result<(), String> {
        let end = self
            .at
            .checked_add(size)
            .ok_or_else(|| THE_END.to_string())?;
        if end > self.end {
            return Err(THE_END.to_string());
        }
        self.ends.push(self.end);
        self.end = end;
        Ok(())
    }

    /// The body that is read is over: the reading goes back to the body that
    /// holds it.
    fn the_body_is_done(&mut self) {
        self.at = self.end;
        self.end = self.ends.pop().unwrap_or(self.end);
    }

    /// A text: the length of it and its bytes. The length of the fork counts
    /// the NUL that ends the text, and the text that is empty has a length of
    /// zero and no NUL.
    fn the_text(&mut self) -> Result<String, String> {
        let length = self.the_i64()?;
        if length == 0 {
            return Ok(String::new());
        }
        if length < 2 || length % 2 != 0 {
            return Err("the text of the dump is not a whole number of units.".to_string());
        }
        let bytes = self.the_rest(length as usize)?;
        let units: Vec<u16> = bytes[..length as usize - 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok(crate::text16::the_text_of(&units))
    }

    /// The object the place names, when the dump made it.
    fn the_object_of_the_place(&self, place: usize) -> Result<Value, String> {
        self.made
            .get(place)
            .cloned()
            .ok_or_else(|| "the dump names an object it did not make".to_string())
    }

    /// The name of a property: the text of the key.
    ///
    /// The h1 writes the name of a property as the text of the key, and the
    /// h2 writes it with the tag of a new object.
    fn the_name_of_a_property(&mut self) -> Result<String, String> {
        if self.the_h2 {
            let tag = self.the_u8()? as i8;
            if tag != -(AN_OBJECT as i8) {
                return Err(format!(
                    "the tag {tag} is not the name of a property."
                ));
            }
            return self.the_text();
        }
        let tag = self.the_u8()? as i8;
        match tag {
            -9 => Ok(self.the_double()?.to_string()),
            -10 => self.the_text(),
            -8 | -7 => Ok(self.the_i64()?.to_string()),
            -6 => Ok(self.the_u32()?.to_string()),
            -5 => Ok(self.the_i32()?.to_string()),
            -4 => Ok(self.the_u16()?.to_string()),
            -3 => Ok(self.the_i16()?.to_string()),
            -2 => Ok(self.the_u8()?.to_string()),
            -1 => Ok(self.the_u8()?.to_string()),
            other => Err(format!("the tag {other} is not one of the dump.")),
        }
    }

    /// The key of a pair of a map: a text, a number or an object.
    fn the_key_of_a_map(&mut self, depth: usize) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        let tag = self.the_u8()? as i8;
        match tag {
            -12 => {
                let place = self.the_i64()?;
                self.the_object_of_the_place(place as usize)
            }
            -11 => {
                let size = self.the_size()?;
                self.the_body(size)?;
                let value = self.the_object_of_the_h1(depth + 1);
                self.the_body_is_done();
                value
            }
            -10 => Ok(Value::Text(self.the_text()?.into())),
            -9 => Ok(Value::Float(self.the_double()?)),
            -8 | -7 => Ok(Value::Int(self.the_i64()?)),
            -6 => Ok(Value::Int(self.the_u32()? as i64)),
            -5 => Ok(Value::Int(self.the_i32()? as i64)),
            -4 => Ok(Value::Int(self.the_u16()? as i64)),
            -3 => Ok(Value::Int(self.the_i16()? as i64)),
            -2 => Ok(Value::Int(self.the_u8()? as i64)),
            -1 => Ok(Value::Int(self.the_u8()? as i8 as i64)),
            other => Err(format!("the tag {other} is not one of the dump.")),
        }
    }

    /// A value: the tag says what follows.
    fn the_value(
        &mut self,
        rt: &mut Runtime<'_>,
        line: u32,
        depth: usize,
    ) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!(
                "the dump nests more than {THE_DEPTH} levels."
            ));
        }
        let tag = self.the_u8()? as i8;
        match tag {
            9 => Ok(Value::Float(self.the_double()?)),
            10 => Ok(Value::Text(self.the_text()?.into())),
            8 | 7 => Ok(Value::Int(self.the_i64()?)),
            6 => Ok(Value::Int(self.the_u32()? as i64)),
            5 => Ok(Value::Int(self.the_i32()? as i64)),
            4 => Ok(Value::Int(self.the_u16()? as i64)),
            3 => Ok(Value::Int(self.the_i16()? as i64)),
            2 => Ok(Value::Int(self.the_u8()? as i64)),
            1 => Ok(Value::Int(self.the_u8()? as i8 as i64)),
            12 => {
                let place = self.the_i64()?;
                self.the_object_of_the_place(place as usize)
            }
            11 => {
                let size = self.the_size()?;
                self.the_body(size)?;
                let value = self.the_object_of_the_h1(depth + 1);
                self.the_body_is_done();
                value
            }
            _ if self.the_h2 => {
                let size = self.the_size()?;
                self.the_body(size)?;
                let value = match tag {
                    tag if tag == AN_OBJECT_OF_THE_H2 as i8 => {
                        self.the_object_of_the_h2(rt, line, depth + 1)
                    }
                    tag if tag == AN_ARRAY_OF_THE_H2 as i8 => {
                        self.the_array_of_the_h2(rt, line, depth + 1)
                    }
                    tag if tag == A_MAP_OF_THE_H2 as i8 => {
                        self.the_map_of_the_h2(rt, line, depth + 1)
                    }
                    tag if tag == A_BUFFER_OF_THE_H2 as i8 => {
                        let bytes = self.the_rest(self.end - self.at)?.to_vec();
                        Ok(crate::classes::buffer::of_bytes(bytes))
                    }
                    tag if tag == A_COM_VALUE as i8 => self.the_com_value(rt, line),
                    other => Err(format!("the tag {other} is not one of the dump.")),
                };
                self.the_body_is_done();
                value
            }
            other => Err(format!("the tag {other} is not one of the dump.")),
        }
    }

    /// The thing of the root: the tag says what it is.
    fn the_thing_of_the_root(
        &mut self,
        tag: i8,
        rt: &mut Runtime<'_>,
        line: u32,
        depth: usize,
    ) -> Result<Value, String> {
        match tag {
            tag if tag == -(AN_OBJECT_OF_THE_H2 as i8) => {
                self.the_object_of_the_h2(rt, line, depth)
            }
            tag if tag == -(AN_ARRAY_OF_THE_H2 as i8) => {
                self.the_array_of_the_h2(rt, line, depth)
            }
            tag if tag == -(A_MAP_OF_THE_H2 as i8) => self.the_map_of_the_h2(rt, line, depth),
            tag if tag == -(A_BUFFER_OF_THE_H2 as i8) => {
                let bytes = self.the_rest(self.end - self.at)?.to_vec();
                Ok(crate::classes::buffer::of_bytes(bytes))
            }
            other => Err(format!("the tag {other} is not one of the dump.")),
        }
    }

    /// The object of the h1: the pairs of it, and the name of a property is
    /// the text of the key.
    ///
    /// The h1 has no kind of its own: every object of a dump of the h1 is a
    /// plain object (`ObjRawLoad`, `source/script_object_bif.cpp:1087`).
    fn the_object_of_the_h1(&mut self, depth: usize) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        let object = crate::classes::object("object");
        self.made.push(object.clone());
        while self.at < self.end {
            let tag = self.the_u8()? as i8;
            enum H1Key {
                Int(i64),
                Text(String),
            }
            let key = match tag {
                -10 => H1Key::Text(self.the_text()?),
                -9 => H1Key::Text(self.the_double()?.to_string()),
                -8 | -7 => H1Key::Int(self.the_i64()?),
                -6 => H1Key::Int(self.the_u32()? as i64),
                -5 => H1Key::Int(self.the_i32()? as i64),
                -4 => H1Key::Int(self.the_u16()? as i64),
                -3 => H1Key::Int(self.the_i16()? as i64),
                -2 => H1Key::Int(self.the_u8()? as i64),
                -1 => H1Key::Int(self.the_u8()? as i8 as i64),
                other => return Err(format!("the tag {other} is not one of the dump.")),
            };
            let value = self.the_value_of_the_h1(depth + 1)?;
            let Value::Object(cell) = &object else {
                return Err("the dump names a property of what is not an object".to_string());
            };
            match key {
                H1Key::Int(n) => {
                    crate::runtime::put_a_v1_int_field(&mut cell.borrow_mut(), n, value);
                }
                H1Key::Text(name) => {
                    crate::runtime::put(&mut cell.borrow_mut().properties, &name, value);
                }
            }
        }
        Ok(object)
    }

    /// A value of the h1: the tags of the h1, and no runtime is needed for
    /// them -- every object of a dump of the h1 is a plain object.
    fn the_value_of_the_h1(&mut self, depth: usize) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        let tag = self.the_u8()? as i8;
        match tag {
            9 => Ok(Value::Float(self.the_double()?)),
            10 => Ok(Value::Text(self.the_text()?.into())),
            8 | 7 => Ok(Value::Int(self.the_i64()?)),
            6 => Ok(Value::Int(self.the_u32()? as i64)),
            5 => Ok(Value::Int(self.the_i32()? as i64)),
            4 => Ok(Value::Int(self.the_u16()? as i64)),
            3 => Ok(Value::Int(self.the_i16()? as i64)),
            2 => Ok(Value::Int(self.the_u8()? as i64)),
            1 => Ok(Value::Int(self.the_u8()? as i8 as i64)),
            12 => {
                let place = self.the_i64()?;
                self.the_object_of_the_place(place as usize)
            }
            11 => {
                let size = self.the_size()?;
                self.the_body(size)?;
                let value = self.the_object_of_the_h1(depth + 1);
                self.the_body_is_done();
                value
            }
            other => Err(format!("the tag {other} is not one of the dump.")),
        }
    }

    /// The object of the h2: the pairs of it, and the name of a property is
    /// always a text.
    fn the_object_of_the_h2(
        &mut self,
        rt: &mut Runtime<'_>,
        line: u32,
        depth: usize,
    ) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        let object = crate::classes::object("object");
        self.made.push(object.clone());
        while self.at < self.end {
            let name = self.the_name_of_a_property()?;
            let value = self.the_value(rt, line, depth + 1)?;
            let Value::Object(cell) = &object else {
                return Err("the dump names a property of what is not an object".to_string());
            };
            crate::runtime::put(&mut cell.borrow_mut().properties, &name, value);
        }
        Ok(object)
    }

    /// The array of the h2: the items of it, and the key of each one is its
    /// place.
    fn the_array_of_the_h2(
        &mut self,
        rt: &mut Runtime<'_>,
        line: u32,
        depth: usize,
    ) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        const MAX_LOAD_ARRAY_GAP: i64 = 1_000_000;
        let array = crate::classes::array::construct(&[], rt, line)
            .map_err(|failure| the_reason(&failure))?;
        self.made.push(array.clone());
        while self.at < self.end {
            let key = self.the_key_of_a_map(depth + 1)?;
            let item = self.the_value(rt, line, depth + 1)?;
            let Some(place) = the_place_of_the_key(&key) else {
                return Err(
                    "the key of an item of the array is not a number.".to_string()
                );
            };
            let places = crate::classes::array::the_number_of_the_places(&array) as i64;
            if place < places + 1 {
                return Err(
                    "the dump names a place of the array that is not after the last one."
                        .to_string(),
                );
            }
            let gap = (place - 1)
                .checked_sub(places)
                .ok_or_else(|| "the dump names an invalid array index.".to_string())?;
            if gap > MAX_LOAD_ARRAY_GAP {
                return Err("the dump names an array index gap larger than the limit.".to_string());
            }
            // The places between the items are holes.
            while (crate::classes::array::the_number_of_the_places(&array) as i64) < place - 1 {
                crate::classes::array::push_a_hole(&array);
            }
            crate::classes::array::push_fast(&array, &[item]);
        }
        Ok(array)
    }

    /// The map of the h2: the pairs of it.
    fn the_map_of_the_h2(
        &mut self,
        rt: &mut Runtime<'_>,
        line: u32,
        depth: usize,
    ) -> Result<Value, String> {
        if depth > THE_DEPTH {
            return Err(format!("the dump nests more than {THE_DEPTH} levels."));
        }
        let map = crate::classes::map::construct(&[], rt, line)
            .map_err(|failure| the_reason(&failure))?;
        self.made.push(map.clone());
        while self.at < self.end {
            let key = self.the_key_of_a_map(depth + 1)?;
            let item = self.the_value(rt, line, depth + 1)?;
            let written = crate::classes::map::set_item(&key, &map, item, rt, line)
                .ok_or_else(|| "the dump names an item of what is not a map.".to_string())?;
            written.map_err(|failure| the_reason(&failure))?;
        }
        Ok(map)
    }

    /// A value of the COM: the kind of it, and the number or the text of it.
    ///
    /// The payload of the fork is the size of what follows, the kind of the
    /// value and the value itself: the number of it is the number of the
    /// machine, and the text of it is the text with its NUL.
    fn the_com_value(&mut self, rt: &mut Runtime<'_>, line: u32) -> Result<Value, String> {
        let size = self.the_size()?;
        if size < 1 {
            return Err("the value of the COM of the dump has no kind.".to_string());
        }
        let kind = self.the_u8()? as i64;
        if !THE_KINDS_OF_THE_COM.contains(&kind) {
            return Err(format!(
                "the kind {kind} of a value of the COM is not one the dump carries."
            ));
        }
        let rest = self.the_rest(size - 1)?;
        let given = if kind == crate::classes::comvalue::THE_BSTR {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            Value::Text(crate::text16::the_text_of(&units).into())
        } else if kind == crate::classes::comvalue::THE_R8 {
            let Some(bytes) = rest.get(..8) else {
                return Err("the number of the value of the COM of the dump is short.".to_string());
            };
            Value::Float(f64::from_bits(u64::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ])))
        } else {
            let Some(bytes) = rest.get(..8) else {
                return Err("the number of the value of the COM of the dump is short.".to_string());
            };
            Value::Int(i64::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]))
        };
        crate::classes::comvalue::construct(
            &[Value::Int(kind), given, Value::Int(0)],
            rt,
            line,
        )
        .map_err(|failure| the_reason(&failure))
    }
}

// -- the compressed container -------------------------------------------------------

/// The signature of the head of the container: the four bytes of a local
/// file of a zip, which the fork writes as `0x04034b50`.
const THE_SIGNATURE: u32 = 0x0403_4B50;

/// The size of the head of the container: the signature, the hash of the
/// body, the size of the body, the size of the plain bytes and the size of
/// the ciphered body.
const THE_HEAD: usize = 20;

/// The size of the hash of the body.
const THE_SIZE_OF_THE_HASH: usize = 4;

/// The library and the function that give the hash of the body: `HashData`
/// of `shlwapi`, which both forks call.
const THE_LIBRARY_OF_THE_HASH: &str = "shlwapi";
const THE_FUNCTION_OF_THE_HASH: &str = "HashData";

/// The algorithm of the cipher of the container: the default of `CryptAES`.
const THE_ALGORITHM_OF_THE_CIPHER: u32 = 256;

/// The reason of a container that is not opened. The fork gives this one for
/// a hash that is not the one of the body, for a password that is not the
/// one of the cipher, and for a body that is not all there.
const THE_MISMATCH: &str = "Password mismatch.";

/// Whether the bytes are the compressed container of the fork: the four
/// bytes of the signature are the first four bytes of them.
pub fn is_the_container(bytes: &[u8]) -> bool {
    bytes.len() >= 4
        && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == THE_SIGNATURE
}

/// The size of a container whose head is in the bytes: the head and the
/// body it names. The body is the ciphered one when there is a password,
/// and the compressed one when there is none.
pub fn the_size_of_the_container(bytes: &[u8]) -> Option<usize> {
    let head = bytes.get(..THE_HEAD)?;
    let body = the_number_at(head, 8);
    let ciphered = the_number_at(head, 16);
    let size = if ciphered != 0 { ciphered } else { body } as usize;
    THE_HEAD.checked_add(size)
}

/// The number of four bytes at a place of the head.
fn the_number_at(bytes: &[u8], at: usize) -> u32 {
    let Some(bytes) = bytes.get(at..at + 4) else {
        return 0;
    };
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The hash of the body of a container: the four bytes `HashData` of
/// `shlwapi` answers for it.
///
/// The hash is the machine's, and not the tree's: the forks call the
/// function of the library, and a desktop that cannot make the call answers
/// the reason of the machine.
fn the_hash_of_the_body(rt: &mut Runtime<'_>, body: &[u8]) -> Result<[u8; 4], String> {
    let mut call = crate::dll::NativeCall {
        library: THE_LIBRARY_OF_THE_HASH.to_string(),
        function: THE_FUNCTION_OF_THE_HASH.to_string(),
        convention: crate::dll::Convention::Standard,
        returns: crate::dll::NativeType::HResult,
        arguments: alloc::vec![
            // The address of the bytes of the body, and the number of them.
            crate::dll::NativeArg {
                kind: crate::dll::NativeType::Ptr,
                address: false,
                value: crate::dll::NativeValue::Bytes(body.to_vec()),
            },
            crate::dll::NativeArg {
                kind: crate::dll::NativeType::UInt,
                address: false,
                value: crate::dll::NativeValue::Integer(body.len() as i64),
            },
            // The address of the four bytes of the hash, and the number of
            // them: the function writes them, and they come back in the
            // argument.
            crate::dll::NativeArg {
                kind: crate::dll::NativeType::Ptr,
                address: true,
                value: crate::dll::NativeValue::Bytes(alloc::vec![0; THE_SIZE_OF_THE_HASH]),
            },
            crate::dll::NativeArg {
                kind: crate::dll::NativeType::UInt,
                address: false,
                value: crate::dll::NativeValue::Integer(THE_SIZE_OF_THE_HASH as i64),
            },
        ],
    };
    rt.desktop()
        .call_native(&mut call)
        .map_err(|failure| failure.reason)?;
    let Some(crate::dll::NativeValue::Bytes(hash)) = call.arguments.get(2).map(|arg| &arg.value)
    else {
        return Err("shlwapi\\HashData did not write the hash of the body.".to_string());
    };
    let Some(hash) = hash.get(..THE_SIZE_OF_THE_HASH) else {
        return Err("shlwapi\\HashData wrote fewer bytes than it was asked for.".to_string());
    };
    Ok([hash[0], hash[1], hash[2], hash[3]])
}

/// The base64 of the bytes, the way `CryptBinaryToStringA` of the machine
/// writes it for a text: sixty-four characters a line, a CRLF after every
/// line, and a NUL after the last one. The fork ciphers the text and the NUL
/// together.
fn the_base64(bytes: &[u8]) -> Vec<u8> {
    const THE_ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const THE_LINE: usize = 64;
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let chunk = &bytes[at..(at + 3).min(bytes.len())];
        let mut number = 0u32;
        for (place, byte) in chunk.iter().enumerate() {
            number |= (*byte as u32) << (16 - 8 * place);
        }
        for place in 0..4 {
            if place <= chunk.len() {
                let index = (number >> (18 - 6 * place)) & 0x3F;
                out.push(THE_ALPHABET[index as usize]);
            } else {
                out.push(b'=');
            }
        }
        at += 3;
        if out.len() % (THE_LINE + 2) == THE_LINE {
            out.extend_from_slice(b"\r\n");
        }
    }
    out.extend_from_slice(b"\r\n");
    out.push(0);
    out
}

/// The bytes of a base64 text: the white space is not part of it, and
/// neither is the NUL that ends it. A text that is not base64 is no bytes.
fn the_bytes_of_the_base64(text: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut number = 0u32;
    let mut bits = 0;
    for byte in text {
        let byte = *byte;
        if byte == 0 {
            break;
        }
        if byte == b'\r' || byte == b'\n' || byte == b' ' || byte == b'\t' {
            continue;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err(THE_MISMATCH.to_string()),
        };
        number = (number << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((number >> bits) as u8);
        }
    }
    Ok(out)
}

/// The compressed container of the fork around the plain bytes of a dump.
///
/// The body is the stream of deflate of the plain bytes, and the plain bytes
/// themselves when the stream is not shorter than they are; with a password
/// it is the base64 of that body under the cipher of the machine.
pub fn the_container(
    plain: &[u8],
    password: Option<&str>,
    rt: &mut Runtime<'_>,
) -> Result<Vec<u8>, String> {
    let deflated = crate::deflate::deflate(plain, super::zip::THE_LEVEL_AT_THE_START);
    let body = if deflated.len() < plain.len() {
        deflated
    } else {
        plain.to_vec()
    };
    // The size of the body is the one the head holds, and it is the size of
    // the stream: the cipher goes around it and the head says how long the
    // ciphered bytes are.
    let size_of_the_body = body.len();
    let (body, size_of_the_cipher) = match password {
        Some(password) => {
            let mut text = the_base64(&body);
            let Some(size) = rt
                .desktop()
                .crypt_aes(&mut text, password, true, THE_ALGORITHM_OF_THE_CIPHER)?
            else {
                return Err("the cipher of the machine did not make a key.".to_string());
            };
            let size = size as usize;
            if size > text.len() {
                return Err(format!(
                    "the cipher answered a size of {size} bytes and the memory it was given holds {}.",
                    text.len()
                ));
            }
            (text[..size].to_vec(), size as u32)
        }
        None => (body, 0),
    };
    let hash = the_hash_of_the_body(rt, &body)?;
    let mut out = Vec::with_capacity(THE_HEAD + body.len());
    out.extend_from_slice(&THE_SIGNATURE.to_le_bytes());
    out.extend_from_slice(&hash);
    out.extend_from_slice(&(size_of_the_body as u32).to_le_bytes());
    out.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    out.extend_from_slice(&size_of_the_cipher.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// The plain bytes of a compressed container of the fork.
///
/// The hash of the body is asked of the machine and compared with the one of
/// the head; the ciphered body is deciphered with the password and decoded;
/// and the body is inflated when it is not the plain bytes themselves. Every
/// failure of the container is the reason of the fork.
pub fn open_the_container(
    bytes: &[u8],
    password: Option<&str>,
    rt: &mut Runtime<'_>,
) -> Result<Vec<u8>, String> {
    let Some(head) = bytes.get(..THE_HEAD) else {
        return Err(THE_MISMATCH.to_string());
    };
    let size_of_the_body = the_number_at(head, 8) as usize;
    let size_of_the_plain = the_number_at(head, 12) as usize;
    let size_of_the_cipher = the_number_at(head, 16) as usize;
    let size = if size_of_the_cipher != 0 {
        size_of_the_cipher
    } else {
        size_of_the_body
    };
    let Some(end) = THE_HEAD.checked_add(size) else {
        return Err(THE_MISMATCH.to_string());
    };
    let Some(body) = bytes.get(THE_HEAD..end) else {
        return Err(THE_MISMATCH.to_string());
    };
    let hash = the_hash_of_the_body(rt, body)?;
    if hash != head[4..4 + THE_SIZE_OF_THE_HASH] {
        return Err(THE_MISMATCH.to_string());
    }
    let body = if size_of_the_cipher != 0 {
        let mut data = body.to_vec();
        let Some(size) = rt
            .desktop()
            .crypt_aes(
                &mut data,
                password.unwrap_or_default(),
                false,
                THE_ALGORITHM_OF_THE_CIPHER,
            )?
        else {
            return Err(THE_MISMATCH.to_string());
        };
        let size = size as usize;
        if size > data.len() {
            return Err(THE_MISMATCH.to_string());
        }
        let decoded = the_bytes_of_the_base64(&data[..size])?;
        if decoded.len() != size_of_the_body {
            return Err(THE_MISMATCH.to_string());
        }
        decoded
    } else {
        body.to_vec()
    };
    if size_of_the_plain == size_of_the_body {
        // The stream of deflate was not shorter than the plain bytes, and the
        // body is the plain bytes themselves.
        return Ok(body);
    }
    let limit = size_of_the_plain.clamp(1, 256 * 1024 * 1024);
    let (plain, _) =
        crate::deflate::inflate_with_limit(&body, limit).map_err(|_| THE_MISMATCH.to_string())?;
    if plain.len() != size_of_the_plain {
        return Err(THE_MISMATCH.to_string());
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use core::time::Duration;

    struct DummyDesktop;
    impl crate::desktop::Desktop for DummyDesktop {}
    impl crate::desktop::Keyboard for DummyDesktop {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl crate::desktop::Pointer for DummyDesktop {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl crate::desktop::Screen for DummyDesktop {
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
            Ok("#000000".to_string())
        }
    }
    impl crate::desktop::Processes for DummyDesktop {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl crate::desktop::Windows for DummyDesktop {}
    impl crate::desktop::WindowsRead for DummyDesktop {}
    impl crate::desktop::WindowsChange for DummyDesktop {}
    impl crate::desktop::Files for DummyDesktop {}
    impl crate::desktop::Clipboard for DummyDesktop {}
    impl crate::desktop::Timers for DummyDesktop {}
    impl crate::desktop::Hotkeys for DummyDesktop {}
    impl crate::desktop::Native for DummyDesktop {}
    impl crate::desktop::Com for DummyDesktop {}
    impl crate::desktop::Sound for DummyDesktop {}
    impl crate::desktop::Machine for DummyDesktop {}
    impl crate::desktop::Dialogs for DummyDesktop {}
    impl crate::desktop::Network for DummyDesktop {}
    impl crate::desktop::Pictures for DummyDesktop {}

    #[test]
    fn objload_rejects_deep_nesting_huge_array_gap_and_escaping_body() {
        let mut desktop = DummyDesktop;
        let mut rt_v2 =
            Runtime::new(&mut desktop, Duration::from_secs(5)).with_dialect(crate::dialect::h2());

        // 1. Deeply nested H2 objects (> THE_DEPTH) must fail cleanly instead of overflowing stack.
        let depth = THE_DEPTH + 10;
        let mut cur = vec![(AN_OBJECT_OF_THE_H2 as i8) as u8, 0, 0, 0, 0, 0, 0, 0, 0];
        for i in 0..depth {
            let is_root = i + 1 == depth;
            let prop = [(-(AN_OBJECT as i8)) as u8, 0, 0, 0, 0, 0, 0, 0, 0];
            let mut body = Vec::new();
            body.extend_from_slice(&prop);
            body.extend_from_slice(&cur);
            let tag = if is_root {
                (-(AN_OBJECT_OF_THE_H2 as i8)) as u8
            } else {
                AN_OBJECT_OF_THE_H2
            };
            let mut next = Vec::with_capacity(9 + body.len());
            next.push(tag);
            next.extend_from_slice(&(body.len() as i64).to_le_bytes());
            next.extend_from_slice(&body);
            cur = next;
        }
        let err = load(&cur, &mut rt_v2, 1).expect_err("deep H2 nesting must fail");
        assert!(err.contains("nests more than"), "unexpected error: {err}");

        // 2. Sparse H2 array with i64::MAX index must fail cleanly instead of looping to OOM.
        let mut arr_body = Vec::new();
        arr_body.push((-8i8) as u8);
        arr_body.extend_from_slice(&i64::MAX.to_le_bytes());
        arr_body.push(1u8); // int8
        arr_body.push(42u8);
        let mut arr_dump = vec![(-(AN_ARRAY_OF_THE_H2 as i8)) as u8];
        arr_dump.extend_from_slice(&(arr_body.len() as i64).to_le_bytes());
        arr_dump.extend_from_slice(&arr_body);
        let err_gap = load(&arr_dump, &mut rt_v2, 1).expect_err("huge array gap must fail");
        assert!(err_gap.contains("gap"), "unexpected error: {err_gap}");

        // 3. Nested body claiming size past parent end must be rejected.
        let mut inner = vec![AN_OBJECT_OF_THE_H2];
        inner.extend_from_slice(&100i64.to_le_bytes()); // exceeds outer size!
        let mut outer_body = vec![(-(AN_OBJECT as i8)) as u8, 0, 0, 0, 0, 0, 0, 0, 0];
        outer_body.extend_from_slice(&inner);
        let mut outer = vec![(-(AN_OBJECT_OF_THE_H2 as i8)) as u8];
        outer.extend_from_slice(&(outer_body.len() as i64).to_le_bytes());
        outer.extend_from_slice(&outer_body);
        assert!(load(&outer, &mut rt_v2, 1).is_err());
    }
}
