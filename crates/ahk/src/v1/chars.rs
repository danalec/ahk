//! The characters of the v1.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the `Chr`
//! of the v1 takes the whole number that the text of its argument starts
//! with -- "65abc" is 65 -- and a text that does not start with a number is
//! the empty text. The code that is zero, that is negative or that is not a
//! character of the Unicode is the empty text as well, and a surrogate code
//! unit is a text of its own: the text of the v1 is UTF-16, so `Chr(0xD83D)`
//! is one code unit and not nothing.

use alloc::string::ToString;

use crate::runtime::{Runtime, RuntimeError, Value};

/// `Chr(n)`: the character of the code.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the code
/// is the number that the argument holds, and the text of the argument is
/// read as the whole number that it starts with. A code that is zero, that
/// is negative or that is not a character is the empty text.
pub(crate) fn chr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(code) = the_code_of(rt, values) else {
        return Ok(Value::Text("".into()));
    };
    if code <= 0 {
        return Ok(Value::Text("".into()));
    }
    // Measured on the binary of v1.1.37.02: a surrogate code unit is a text
    // of its own -- `StrLen(Chr(0xD83D))` is one and `Asc(Chr(0xD83D))` is
    // 55357 -- so the unit is kept as it is and is not dropped. Every other
    // code that is not a character of the Unicode is the empty text.
    if (0xD800..=0xDFFF).contains(&code) {
        return Ok(Value::Text(crate::text16::the_text_of(&[code as u16]).into()));
    }
    match u32::try_from(code).ok().and_then(char::from_u32) {
        Some(character) => Ok(Value::Text(character.to_string().into())),
        None => Ok(Value::Text("".into())),
    }
}

/// `Asc(String)`: the code of the first character.
///
/// Measured on the binary of v1.1.37.02: the code is the first code unit of
/// the UTF-16 text and not the code point -- `Asc(Chr(0x1F600))` is 55357 and
/// not 128512, and `Asc(SubStr(Chr(0x1F600), 2))` is 56832. A text of no
/// character has the code zero.
pub(crate) fn asc(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text_in(_rt))
        .unwrap_or_default();
    let code = match text.as_bytes().first() {
        // The text of one byte per code unit: the first byte is the code.
        Some(first) if text.is_ascii() => *first as i64,
        _ => crate::text16::the_code_units_of(&text)
            .first()
            .copied()
            .unwrap_or(0) as i64,
    };
    Ok(Value::Int(code))
}

/// The code that the argument of the `Chr` holds.
fn the_code_of(rt: &mut Runtime<'_>, values: &[Value]) -> Option<i64> {
    match values.first() {
        Some(Value::Int(number)) => Some(*number),
        Some(Value::Float(number)) => Some(*number as i64),
        Some(other) => crate::v1::the_whole_number_at_the_start_of_a_text(&rt.the_text_of(other)),
        None => None,
    }
}
