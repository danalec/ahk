//! The memory of the v1: the `NumPut`, the `NumGet` and the
//! `VarSetCapacity` read and write the real bytes of a variable or of an
//! address, the way the binary does.
//!
//! The target of a `NumPut`/`NumGet` is a variable or an address: a bare
//! variable name answers the address of its memory, and an expression
//! answers the number that is the address.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::dll::NativeType;
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

/// Whether the access of `NumGet`/`NumPut` lies outside the bounds of the
/// binary of the v1.
///
/// Measured on the binary of v1.1.37.02 and read in `script2.cpp`
/// (`BIF_NumGet`, `BIF_NumPut`): an address below 65536 answers the empty
/// text, and a target that is the variable itself answers the empty text
/// when the bytes to read or to write pass the `ByteCapacity` of the
/// variable (the `target + size == right_side_bound` is allowed).
fn the_access_is_outside_the_variable(
    rt: &Runtime<'_>,
    target: &Value,
    address: i64,
    at: i64,
    size: usize,
) -> bool {
    if at < 65536 {
        return true;
    }
    if let Value::Reference(reference) = target
        && crate::v1::is_the_name_of_a_variable(&reference.name)
    {
        let capacity = rt.the_capacity_of_a_variable_of_the_v1(reference);
        let byte_capacity = if capacity > 0 {
            capacity.saturating_add(2)
        } else {
            0
        };
        let bound = address.saturating_add(byte_capacity);
        if at.saturating_add(size as i64) > bound {
            return true;
        }
    }
    false
}

/// The address of the target of a `NumPut`/`NumGet`.
///
/// The target arrives as a reference: a bare variable name is the memory
/// of that variable, and anything else is an expression whose number is
/// the address. A number that reaches here directly is an address too.
fn the_target_address(
    rt: &mut Runtime<'_>,
    target: &Value,
    line: u32,
) -> Result<i64, RuntimeError> {
    match target {
        Value::Reference(reference) => {
            if crate::v1::is_the_name_of_a_variable(&reference.name) {
                Ok(rt.the_variable_address(reference))
            } else {
                let value = rt
                    .the_value_of_the_expression_text(&reference.name, line)
                    .map_err(|failure| match failure {
                        RuntimeFailure::Error(error) => error,
                        RuntimeFailure::Detailed(error, _) => error,
                        _ => RuntimeError {
                            message: "the target of the memory is not an address.".to_string(),
                            line,
                        },
                    })?;
                Ok(value.to_number().unwrap_or(0.0) as i64)
            }
        }
        Value::Int(number) => Ok(*number),
        Value::Float(number) => Ok(*number as i64),
        Value::Text(text) => Ok(text.trim().parse::<i64>().unwrap_or(0)),
        _ => Err(RuntimeError {
            message: "the target of a NumPut/NumGet is a variable or an address.".to_string(),
            line,
        }),
    }
}

/// The offset and the type of a `NumPut`/`NumGet`.
///
/// The argument that is a type name is the type and the offset is zero;
/// the argument that is a number is the offset, and the type is the one
/// that comes after it. The type that is not there is the `UPtr`.
fn the_offset_and_type(values: &[Value], start: usize) -> (i64, NativeType) {
    let mut offset = 0i64;
    let mut kind = NativeType::UPtr;
    if let Some(value) = values.get(start) {
        let text = value.to_text();
        if let Some(named) = crate::core_ops::memory::number_type(&text) {
            kind = named;
        } else {
            offset = value.to_number().unwrap_or(0.0) as i64;
            if let Some(named) = values
                .get(start + 1)
                .and_then(|value| crate::core_ops::memory::number_type(&value.to_text()))
            {
                kind = named;
            }
        }
    }
    (offset, kind)
}

/// `NumPut(Number, VarOrAddress [, Offset, Type])`: the number is written
/// into the memory, and the answer is the address to the right of it.
pub(crate) fn num_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = values.first().cloned().unwrap_or(Value::Int(0));
    // The number of the v1 knows the hexadecimal: the `NumPut(0x83, buf, 0,
    // "UInt")` writes the 131.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // `NumPut(0x00000083, buf, 4, "UInt")` writes the 131, and the tree
    // wrote the zero.
    let number = match &number {
        Value::Text(text) => crate::v1::numbers::the_number_of_a_text(text)
            .unwrap_or_else(|| number.clone()),
        _ => number,
    };
    let Some(target) = values.get(1) else {
        return Err(RuntimeError {
            message: "NumPut requires a target.".to_string(),
            line,
        });
    };
    let address = the_target_address(rt, target, line)?;
    let (offset, kind) = the_offset_and_type(values, 2);
    let bytes = crate::core_ops::memory::number_bytes(&number, kind);
    let at = address.saturating_add(offset);
    if the_access_is_outside_the_variable(rt, target, address, at, bytes.len()) {
        return Ok(Value::Text("".into()));
    }
    // The write is safe: the memory of the script is written out of the
    // block of it, and the memory of the machine is written by the desktop,
    // which says that it did not when the address is not there.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the `NumPut` of an
    // address that is not there does not crash the binary.
    //
    // A buffer of the script whose address the script holds is written in
    // the block of it, and not in the memory of the machine past its end.
    let in_the_script = rt.the_bytes_are_written_at_an_address(at, &bytes);
    if in_the_script.is_none()
        && !rt.the_bytes_are_written_at_a_text(at, &bytes)
        && !rt.the_bytes_are_written_into_a_buffer_at_an_address(at, &bytes)
        && !rt.desktop().the_memory_is_written(at as u64, &bytes)
    {
        return Err(RuntimeError {
            message: "NumPut: the address cannot be written.".to_string(),
            line,
        });
    }
    Ok(Value::Int(at + bytes.len() as i64))
}

/// `NumGet(VarOrAddress [, Offset, Type])`: the number read from the
/// memory.
pub(crate) fn num_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(target) = values.first() else {
        return Err(RuntimeError {
            message: "NumGet requires a target.".to_string(),
            line,
        });
    };
    let address = the_target_address(rt, target, line)?;
    let (offset, kind) = the_offset_and_type(values, 1);
    let at = address.saturating_add(offset);
    let width = kind.width();
    if the_access_is_outside_the_variable(rt, target, address, at, width) {
        // Measured on AutoHotkeyU64.exe v1.1.37.02: NumGet on address 0 or
        // blank returns "", and a read past the capacity of the variable
        // returns "" as well.
        return Ok(Value::Text("".into()));
    }
    // The read is safe: the memory of the script is read out of the block
    // of it, and the memory of the machine is read by the desktop, which
    // says that it cannot when the address is not there.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the `NumGet` of an
    // address that is not there answers the empty text, and the binary
    // does not crash. The tree read the memory without asking, and the
    // process died with it.
    let mut stack = [0u8; 8];
    if width <= stack.len()
        && let Some(n) = rt.read_bytes_at_an_address(at, &mut stack[..width])
    {
        for byte in &mut stack[n..width] {
            *byte = 0;
        }
        return Ok(crate::core_ops::memory::number_from_bytes(&stack[..width], kind));
    }
    let mut bytes = match rt.the_bytes_at_an_address_bounded(at, width) {
        Some(bytes) => bytes,
        None => match rt.desktop().read_memory(at, width as i64) {
            Ok(bytes) => bytes,
            Err(_) => return Ok(Value::Text("".into())),
        },
    };
    if bytes.len() < width {
        bytes.resize(width, 0);
    }
    Ok(crate::core_ops::memory::number_from_bytes(&bytes, kind))
}

/// `VarSetCapacity(Var [, Capacity, FillByte])`: the memory of a variable
/// is allocated, filled, or freed; the answer is the capacity.
///
/// Measured on the binary of v1.1.37.02 and read in its source
/// (`script2.cpp`, `BIF_VarSetCapacity`; `var.cpp`, `Var::AssignString`,
/// `Var::Free`, `Var::SetCapacity`): the capacity is in bytes and is the
/// `ByteCapacity` of the variable less the two bytes of the terminator;
/// the request is rounded the way the source rounds it, a variable that
/// already holds the room keeps its capacity, and the fill writes the
/// whole capacity of the variable, the text of it being the bytes of the
/// fill, of two bytes a character. The `-1` answers the length of the
/// contents in bytes and does not change the capacity; the `-2` and the
/// `-3` wrap to a request of zero bytes, blank the contents and answer
/// the capacity; the other negatives are the "Out of memory." of the
/// source.
fn v1_number_of(value: &Value) -> f64 {
    match value {
        Value::Text(text) => crate::v1::numbers::the_number_of_a_text(text)
            .as_ref()
            .and_then(|v| v.to_number())
            .or_else(|| value.to_number())
            .unwrap_or(0.0),
        _ => value.to_number().unwrap_or(0.0),
    }
}

pub(crate) fn var_set_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(Value::Reference(reference)) = values.first() else {
        return Ok(Value::Int(0));
    };
    // The capacity that is not asked for answers the one the variable has.
    let Some(capacity_value) = values.get(1) else {
        return Ok(Value::Int(
            rt.the_capacity_of_a_variable_of_the_v1(reference),
        ));
    };
    // The second parameter that is there but blank is the `SYM_MISSING` of
    // the v1: `VarSetCapacity(v, , b)` fills the capacity that the variable
    // already has.
    let missing = matches!(capacity_value, Value::Unset);
    let capacity = if missing {
        0
    } else {
        v1_number_of(capacity_value) as i64
    };
    if capacity == -1 && !missing {
        // `VarSetCapacity(var, -1)` answers the string length in bytes up to
        // the NUL and does not change the capacity of the variable.
        if let Some(bytes) = rt.the_bytes_of_variable_memory(reference) {
            let text = crate::dll::decode(&bytes, crate::dll::NativeType::WStr);
            let byte_len = (text.encode_utf16().count() * 2) as i64;
            rt.write_reference(
                values.first().expect("the reference"),
                Value::Text(text.into()),
            );
            return Ok(Value::Int(byte_len));
        }
        if let Some(value) = rt.read_reference(reference) {
            let text = value.to_text_in(rt);
            return Ok(Value::Int((text.encode_utf16().count() * 2) as i64));
        }
        return Ok(Value::Int(0));
    }
    // The fill value is the low byte of the whole number of the parameter,
    // the way the source casts the `TokenToInt64` to a `BYTE`: `-1` fills
    // 255 and a text that is not a number fills 0.
    let fill = values.get(2).filter(|value| !matches!(value, Value::Unset)).map(|value| {
        (v1_number_of(value) as i64) as u8
    });
    let capacity = rt.set_the_capacity_of_a_variable_of_the_v1(
        reference,
        capacity as u64,
        missing,
        fill,
        line,
    )?;
    Ok(Value::Int(capacity))
}

// -- the text of the v1 ---------------------------------------------------------------

/// The encoding that a string function of the v1 was given.
///
/// Measured on the binary of v1.1.37.02:
///
/// - the names are `UTF-8`, `UTF-16` and the number of a code page -- the
///   `CP0` is the code page of the machine, and the `CP936` is another one;
/// - a name that is empty is the code page of the machine;
/// - a call that does not name an encoding reads and writes the text in the
///   encoding of the machine, which is the `UTF-16` of the build of Unicode:
///   `StrGet(&buf)` reads the buffer that `StrPut(text, &buf, "UTF-16")`
///   wrote, and gives the same text back;
/// - a name that is not one of them is refused;
/// - the tree has one text for all the code pages: the letters of ASCII are
///   the same bytes in all of them, and the others are the ones that the
///   tree can hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TheEncoding {
    /// The bytes of the text, as the `UTF-8` writes them.
    Utf8,
    /// The units of the text, of two bytes each.
    Utf16,
    /// The bytes of the text, as the code page of the machine writes them.
    Cp0,
}

/// The encoding that a name asks for.
///
/// The answer is `None` when the name is not one that the v1 takes.
fn the_encoding_of(name: Option<&Value>) -> Option<TheEncoding> {
    match name {
        // A call that does not name an encoding uses the encoding of the
        // machine.
        None => Some(TheEncoding::Utf16),
        // Read in the source of v1.1.37.02 (`script2.cpp`, `BIF_StrGetPut`):
        // the encoding may be the number of the code page.
        Some(Value::Int(number)) => Some(the_encoding_of_a_number(*number)),
        Some(Value::Float(number)) => Some(the_encoding_of_a_number(*number as i64)),
        Some(Value::Text(text)) => {
            let name = text.trim();
            if name.is_empty() {
                return Some(TheEncoding::Cp0);
            }
            // A variable that holds a whole number is the number of the code
            // page: the v1 asks the token whether it is a pure number.
            if let Some(number) = crate::v1::the_number_of_a_text(name)
                .and_then(|number| number.to_number())
            {
                return Some(the_encoding_of_a_number(number as i64));
            }
            match name.to_ascii_lowercase().as_str() {
                "utf-8" => Some(TheEncoding::Utf8),
                "utf-16" => Some(TheEncoding::Utf16),
                other if other.starts_with("cp") => Some(TheEncoding::Cp0),
                _ => None,
            }
        }
        Some(_) => None,
    }
}

/// The encoding of a number of a code page of the v1.
fn the_encoding_of_a_number(number: i64) -> TheEncoding {
    match number {
        65001 => TheEncoding::Utf8,
        1200 => TheEncoding::Utf16,
        _ => TheEncoding::Cp0,
    }
}

/// The bytes of a text in an encoding, and the number of the units of it.
///
/// The unit of an encoding is the byte of the `UTF-8` and of the code
/// pages, and the unit of two bytes of the `UTF-16`. Measured on the
/// binary of v1.1.37.02: `StrPut("hello", "UTF-16")` answers
/// six -- five units and the terminator -- and `StrPut("hello", "UTF-8")`
/// answers six as well; a text of six letters that are not ASCII needs nine
/// in the `UTF-8` and seven in the `UTF-16`.
fn the_bytes_of(text: &str, encoding: TheEncoding) -> (Vec<u8>, usize) {
    match encoding {
        TheEncoding::Utf8 | TheEncoding::Cp0 => {
            let bytes = text.as_bytes().to_vec();
            let units = bytes.len();
            (bytes, units)
        }
        TheEncoding::Utf16 => {
            let mut bytes = Vec::with_capacity(text.len() * 2);
            let mut units = 0;
            for unit in text.encode_utf16() {
                bytes.extend_from_slice(&unit.to_le_bytes());
                units += 1;
            }
            (bytes, units)
        }
    }
}

/// The terminator of an encoding: the bytes that end a text in it.
fn the_terminator_of(encoding: TheEncoding) -> Vec<u8> {
    match encoding {
        TheEncoding::Utf8 | TheEncoding::Cp0 => alloc::vec![0],
        TheEncoding::Utf16 => alloc::vec![0, 0],
    }
}

/// The text of some bytes in an encoding, up to a terminator or a length.
///
/// The length is the number of the units of the encoding: the bytes of the
/// `UTF-8` and of the code pages, and the units of two bytes of the
/// `UTF-16`. Measured on the binary of v1.1.37.02:
/// `StrGet(&buf, 3, "UTF-16")` gives the three first letters of the text
/// that was written in the `UTF-16`.
fn the_text_of(bytes: &[u8], encoding: TheEncoding, length: Option<usize>) -> String {
    match encoding {
        TheEncoding::Utf8 | TheEncoding::Cp0 => {
            let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
            let end = length.map(|length| end.min(length)).unwrap_or(end);
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        }
        TheEncoding::Utf16 => {
            // A length of zero is the empty text: the v1 reads nothing.
            if length == Some(0) {
                return String::new();
            }
            let mut units: Vec<u16> = Vec::new();
            let mut at = 0;
            while at + 1 < bytes.len() {
                let unit = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
                if unit == 0 {
                    break;
                }
                units.push(unit);
                at += 2;
                if let Some(length) = length
                    && units.len() >= length {
                        break;
                    }
            }
            String::from_utf16_lossy(&units)
        }
    }
}

/// The address of the source of a `StrGet` or of the target of a `StrPut`.
fn the_address_of(rt: &mut Runtime<'_>, value: &Value) -> Option<i64> {
    match value {
        Value::Int(number) => Some(*number),
        Value::Float(number) => Some(*number as i64),
        Value::Reference(reference) => Some(rt.the_variable_address(reference)),
        _ => None,
    }
}

/// `StrGet(Source, Length, Encoding)`: the text at an address.
///
/// Measured on the binary of v1.1.37.02:
///
/// - the source is the address of the text: `&buf` is the address of the
///   memory of the variable, and a call of the machine answers the address
///   of the memory that it filled;
/// - the length is the number of the units of the encoding of the source,
///   and the second parameter is the encoding when it is not a number;
/// - the answer is the text of the memory, and the empty text when the
///   parameters are not ones that the v1 takes -- the v1 does not fail
///   here, it answers the empty text.
pub(crate) fn str_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(source) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    let Some(address) = the_address_of(rt, source) else {
        return Ok(Value::Text("".into()));
    };
    // Read in the source of v1.1.37.02 (`script2.cpp`, `BIF_StrGetPut`):
    // the length 0 or less than -1 answers the empty text; the length -1 is
    // the actual length (up to the terminator); a length that is not there
    // (omitted) lets the next parameter be the encoding.
    let (length, encoding_name) = match values.get(1) {
        Some(value) if value.to_number().is_some() => {
            let number = value.to_number().unwrap_or(0.0) as i64;
            if number == 0 || number < -1 {
                return Ok(Value::Text("".into()));
            }
            let length = if number == -1 {
                None
            } else {
                Some(number as usize)
            };
            (length, values.get(2))
        }
        Some(Value::Unset) => (None, values.get(2)),
        Some(value) => (None, Some(value)),
        None => (None, None),
    };
    let Some(encoding) = the_encoding_of(encoding_name) else {
        return Ok(Value::Text("".into()));
    };
    // Read in the source of v1.1.37.02: the address below the first
    // address that a text can have answers the empty text.
    if address < 65536 {
        return Ok(Value::Text("".into()));
    }
    // The bytes of the memory of the script, or the bytes of the memory of
    // the machine, bounded to the requested length (or the first NUL unit).
    let unit = the_size_of_the_unit(encoding);
    let wanted = match length {
        Some(length) => length
            .checked_mul(unit)
            .unwrap_or(THE_LIMIT_OF_A_READ)
            .min(THE_LIMIT_OF_A_READ),
        None => THE_LIMIT_OF_A_READ,
    };
    let script_bytes = match length {
        Some(_) => rt.the_bytes_at_an_address_bounded(address, wanted),
        None => rt.the_cstr_bytes_at_an_address(address, unit, wanted),
    };
    let bytes = match script_bytes {
        Some(bytes) => bytes,
        None => match rt.desktop().the_bytes_of_the_memory(address as u64, wanted) {
            Some(bytes) => bytes,
            None => return Ok(Value::Text("".into())),
        },
    };
    let _ = line;
    Ok(Value::Text(the_text_of(&bytes, encoding, length).into()))
}
/// `StrPut(String, Target, Length, Encoding)`: the writing of a text in a
/// memory.
///
/// Measured on the binary of v1.1.37.02:
///
/// - the target is the address of the memory: `&buf` is the address of the
///   memory of the variable;
/// - the length is the number of the units that may be written, the
///   terminator included, and the third parameter is the encoding when it
///   is not a number;
/// - the answer is the number of the units that were written, the
///   terminator included, and it is zero when the length is smaller than
///   the text that was converted;
/// - a text that is exactly the length that was asked for is written
///   without the terminator, and a length of zero is refused: the answer
///   is the empty text;
/// - a call with two parameters asks for the size that the text needs, and
///   the answer is that size in the units of the encoding;
/// - the answer is the empty text when the parameters are not ones that the
///   v1 takes.
pub(crate) fn str_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = match values.first() {
        Some(Value::Text(text)) => text.clone(),
        Some(value @ (Value::Object(_) | Value::List(_))) => {
            let _ = value;
            return Ok(Value::Text("".into()));
        }
        Some(value) => value.to_text_in(rt).into(),
        None => return Ok(Value::Text("".into())),
    };
    let Some(target) = values.get(1) else {
        // The one parameter: the size that the text needs, in the
        // encoding of the machine.
        let (_, units) = the_bytes_of(&text, TheEncoding::Utf16);
        return Ok(Value::Int((units + 1) as i64));
    };
    // The two parameters: the size that the text needs.
    if let Value::Text(name) = target {
        // A second parameter that is not a number is the Address only when
        // it is omitted: with more than two parameters the v1 answers the
        // empty text (`script2.cpp`, `BIF_StrGetPut`: `aParamCount > 2`).
        if values.len() > 2 {
            return Ok(Value::Text("".into()));
        }
        // Read in the source of v1.1.37.02 (`script2.cpp`, `BIF_StrGetPut`):
        // a pure number is the address and not the encoding; the address
        // below the first address that a text can have answers the empty
        // text.
        if crate::v1::the_number_of_a_text(name).is_some() {
            return Ok(Value::Text("".into()));
        }
        let Some(encoding) = the_encoding_of(Some(&Value::Text(name.clone()))) else {
            return Ok(Value::Text("".into()));
        };
        let (_, units) = the_bytes_of(&text, encoding);
        return Ok(Value::Int((units + 1) as i64));
    }
    let Some(address) = the_address_of(rt, target) else {
        return Ok(Value::Text("".into()));
    };
    if address < 65536 {
        return Ok(Value::Text("".into()));
    }
    // The third parameter is the length when it is a number, and the
    // encoding when it is a text; the fourth one is the encoding, and a
    // number there is the number of a code page. A length that is there
    // but blank is the length omitted, and the next parameter is the
    // encoding (`script2.cpp`, the `SYM_MISSING` of the length). A length
    // of -1 is the whole text; the length 0 or less than -1 answers the
    // empty text and writes nothing.
    let encoding_after_the_length = |index: usize| match values.get(index) {
        Some(Value::Unset) => Some(TheEncoding::Utf16),
        Some(value) => the_encoding_of(Some(value)),
        None => Some(TheEncoding::Utf16),
    };
    let (length, encoding) = match values.get(2) {
        Some(Value::Unset) => (None, encoding_after_the_length(3)),
        Some(value) if value.to_number().is_some() => {
            let number = value.to_number().unwrap_or(0.0) as i64;
            if number == 0 || number < -1 {
                return Ok(Value::Text("".into()));
            }
            let length = if number == -1 { None } else { Some(number) };
            (length, encoding_after_the_length(3))
        }
        Some(value) => (None, the_encoding_of(Some(value))),
        None => (None, Some(TheEncoding::Utf16)),
    };
    let Some(encoding) = encoding else {
        return Ok(Value::Text("".into()));
    };
    let (bytes, units) = the_bytes_of(&text, encoding);
    let terminator = the_terminator_of(encoding);
    // The length that was asked for decides what goes into the memory.
    let mut the_answer: Option<i64> = None;
    let (bytes, units) = match length {
        None => {
            let mut all = bytes;
            all.extend_from_slice(&terminator);
            (all, units + 1)
        }
        Some(length) => {
            // A length of zero is refused by the v1, and the answer is the
            // empty text.
            if length == 0 {
                return Ok(Value::Text("".into()));
            }
            // The text does not fit in the room that was asked for. For the
            // UTF-8 the conversion of the machine writes the whole
            // characters whose bytes fit in the room and answers zero
            // (`WideCharToMultiByte`); for the UTF-16 the room too small
            // writes nothing. Measured on the binary of v1.1.37.02:
            // `StrPut("abcdef", &buf, 4, "UTF-8")` answers zero and leaves
            // "abcd" in the buffer, and the same with "UTF-16" leaves the
            // buffer as it was.
            if length < units as i64 {
                if matches!(encoding, TheEncoding::Utf8 | TheEncoding::Cp0) {
                    let limit = length as usize;
                    let mut prefix: Vec<u8> = Vec::new();
                    for character in text.chars() {
                        let mut scratch = [0u8; 4];
                        let encoded = character.encode_utf8(&mut scratch).as_bytes();
                        if prefix.len() + encoded.len() > limit {
                            break;
                        }
                        prefix.extend_from_slice(encoded);
                    }
                    the_answer = Some(0);
                    (prefix, 0)
                } else {
                    return Ok(Value::Int(0));
                }
            }
            // The text fills the room that it was given: there is no room
            // for the terminator.
            else if length == units as i64 {
                (bytes, units)
            } else {
                let mut all = bytes;
                all.extend_from_slice(&terminator);
                (all, units + 1)
            }
        }
    };
    // The write of the bytes in the memory of the target. A buffer of the
    // script whose address the script holds -- the block of a pointer of a
    // `Struct` -- is written in the block of it, and the write stops at the
    // end of the block. The write of the bytes does not change the value
    // of the variable nor its length: measured on the binary of
    // v1.1.37.02, the `StrPut("abc", &buf, "UTF-8")` of a variable with a
    // capacity leaves `StrLen(buf)` at zero, and the bytes are read back
    // with `StrGet`/`NumGet`.
    let _ = rt.the_bytes_are_written_at_an_address(address, &bytes);
    if !rt.the_bytes_are_written_at_a_text(address, &bytes)
        && !rt.the_bytes_are_written_into_a_buffer_at_an_address(address, &bytes)
    {
        rt.desktop().the_memory_is_written(address as u64, &bytes);
    }
    let _ = line;
    Ok(Value::Int(the_answer.unwrap_or(units as i64)))
}

/// The size of the unit of an encoding, in bytes.
fn the_size_of_the_unit(encoding: TheEncoding) -> usize {
    match encoding {
        TheEncoding::Utf16 => 2,
        TheEncoding::Utf8 | TheEncoding::Cp0 => 1,
    }
}

/// The number of the bytes that a read of the memory of the machine takes
/// when the length of the text is not known.
const THE_LIMIT_OF_A_READ: usize = 64 * 1024;
