//! The text functions of the v1.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! `SubStr` of the v1 counts the places the way the v1 counts them -- the
//! place that is zero is the last character of the text, and a place that is
//! negative counts from the end of it and takes one character more than the v2
//! takes -- and the `InStr` of the v1 reads the sense of the case as the
//! number that the text holds: "1" is the case that is sensitive and "on" is
//! not.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The text with one character for every code unit of the UTF-16 text.
///
/// Measured on the binary of v1.1.37.02: the text of the v1 is held in the
/// code units of UTF-16, so a place of a text is the place of a unit. The
/// tree holds a lone surrogate as the character of the private-use block
/// that stands for it, and a character above the BMP as one character of two
/// units: this writing puts one character on every unit, so that a search
/// over the characters of it answers the place of a unit.
pub(crate) fn the_text_of_the_code_units(text: &str) -> String {
    crate::text16::the_code_units_of(text)
        .iter()
        .map(|unit| crate::text16::the_text_of(&[*unit]))
        .collect()
}

/// The text of a writing that carries one character for every code unit.
pub(crate) fn the_text_of_the_characters_of_the_units(text: &str) -> String {
    crate::text16::the_text_of(&crate::text16::the_code_units_of(text))
}

/// Whether a text holds a character that stands for a surrogate code unit.
pub(crate) fn holds_a_stand_in(text: &str) -> bool {
    text.chars()
        .any(|character| crate::text16::the_surrogate_of_a_character(character).is_some())
}

/// `SubStr(String, StartingPos, Length)`: the part of the text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the place
/// that is zero is the last character of the text, and a place that is
/// negative counts from the end of it: "-1" is the last two characters and
/// "-2" the last three. A place that is beyond the text is the empty text,
/// and the number of the characters that is negative leaves that many out at
/// the end of it.
///
/// The places count the code units of the UTF-16 text and not the characters
/// of it: `SubStr(Chr(0x1F600) . "b", 2, 1)` is the second code unit of the
/// pair -- `Asc` of it is 56832 -- and the `SubStr` of a text that holds a
/// pair is one unit longer than the number of the characters of it.
pub(crate) fn sub_str(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text: Vec<u16> = values
        .first()
        .map(|value| value.to_text_in(_rt))
        .map(|text| crate::text16::the_code_units_of(&text))
        .unwrap_or_default();
    let start = values
        .get(1)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i64;
    let from = the_place_of_the_start(start, text.len());
    let answer: Vec<u16> = match values.get(2).and_then(|value| value.to_number()) {
        Some(length) => {
            let length = length as i64;
            if length < 0 {
                // A negative number of the characters leaves that many out at
                // the end of the text.
                let to = text.len().saturating_sub(length.unsigned_abs() as usize).max(from);
                text[from.min(to)..to].to_vec()
            } else {
                let to = from.saturating_add(length as usize).min(text.len());
                text[from..to].to_vec()
            }
        }
        None => text[from..].to_vec(),
    };
    Ok(Value::Text(crate::text16::the_text_of(&answer).into()))
}

/// The place of the first character, counting from one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the place
/// that is zero is the last character of the text, and a place that is
/// negative counts from the end of it and takes one character more than the v2
/// takes.
fn the_place_of_the_start(start: i64, length: usize) -> usize {
    if start < 0 {
        (length as i64)
            .saturating_add(start)
            .saturating_sub(1)
            .max(0)
            .min(length as i64) as usize
    } else if start == 0 {
        length.saturating_sub(1)
    } else {
        ((start - 1) as usize).min(length)
    }
}

/// `InStr(Haystack, Needle, CaseSensitive, StartingPos, Occurrence)`: where
/// the needle is in the haystack.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the sense
/// of the case is the number that the text holds -- "1" is the case that is
/// sensitive and "on" is not -- and the needle that is empty is at the first
/// character of the haystack.
pub(crate) fn in_str(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let mut values = values.to_vec();
    // The search runs over the code units of the UTF-16 text: a surrogate
    // code unit is written with the character that stands for it, so that
    // every unit is one character and the place that is answered is the
    // place of a unit. The needle goes through the same writing.
    for index in [0usize, 1] {
        if let Some(Value::Text(text)) = values.get(index) {
            let units = the_text_of_the_code_units(text);
            if units != *text {
                values[index] = Value::Text(units.into());
            }
        }
    }
    // The sense of the case of the v1 is a number: the text that holds one
    // that is not zero is the case that is sensitive.
    if let Some(value) = values.get(2) {
        let number = crate::v1::the_number_at_the_start_of_a_text(&rt.the_text_of(value))
            .and_then(|number| number.to_number())
            .unwrap_or(0.0);
        values[2] = Value::Int(if number == 0.0 { 0 } else { 1 });
    }
    // The starting place and the occurrence are whole numbers of the v1:
    // the digits at the start of the text, and the place that is not there
    // is the one.
    let the_whole_number = |rt: &Runtime<'_>, value: Option<&Value>| -> Option<i64> {
        let value = value.filter(|value| !matches!(value, Value::Unset))?;
        Some(match value {
            Value::Int(number) => *number,
            Value::Float(number) => crate::core_ops::strings::double_to_int64(*number),
            other => crate::v1::the_whole_number_at_the_start_of_a_text(&rt.the_text_of(other))
                .unwrap_or(0),
        })
    };
    while values.len() < 5 {
        values.push(Value::Unset);
    }
    let start = the_whole_number(rt, values.get(3)).unwrap_or(1);
    let occurrence = the_whole_number(rt, values.get(4)).unwrap_or(1);
    // Measured on the binary of v1.1.37.02: the occurrence that is zero or
    // less is no occurrence at all, whatever the needle is.
    if occurrence <= 0 {
        return Ok(Value::Int(0));
    }
    // The needle that is empty is at the starting place on the left, and
    // one place after the end of the part that the starting place leaves on
    // the right: the `InStr("abc", "", 1, 0, 2)` is four.
    let needle_text = values[1].to_text_in(rt);
    if needle_text.is_empty() {
        let haystack_text = values[0].to_text_in(rt);
        let length = crate::text16::the_code_units_of(&haystack_text).len() as i64;
        if start > 0 {
            return Ok(Value::Int(if start <= length + 1 { start } else { 0 }));
        }
        let end = length + start;
        return Ok(Value::Int(if end < 0 { 0 } else { end + 1 }));
    }
    // Measured on the binary of AutoHotkey v1.1.37.02:
    // In v1, `StartingPos <= 0` searches right-to-left where `0` is the very
    // last character (`-1` in v2), `-1` is one character before the end (`-2`
    // in v2), etc., and a positive `Occurrence` still counts from the right.
    if start <= 0 {
        values[3] = Value::Int(start.saturating_sub(1));
        values[4] = Value::Int(-occurrence);
    } else {
        values[3] = Value::Int(start);
        values[4] = Value::Int(occurrence);
    }
    let _ = variant;
    crate::core_ops::strings::in_str(rt, &values, line, 1)
}

/// `StrSplit(String, Delimiters, OmitChars, MaxParts)`: the pieces of a text.
///
/// Measured on the binary of v1.1.37.02: the text of the v1 is held in the
/// code units of UTF-16, and the `StrSplit` counts and cuts them. Blank
/// delimiters make a piece of every code unit -- `"a" . Chr(0xD83D) .
/// Chr(0xDE00) . "b"` is four pieces of one unit, and the pair alone is two
/// of them -- a delimiter that is a pair is found in the units of the text,
/// and the characters to omit are units as well.
///
/// The number of the pieces is read the way the v1 reads a number: a text
/// that holds no number is the zero, and the number is cut at the point, so
/// `StrSplit(hay, "", "", "")`, `StrSplit(hay, "", "", "x")` and
/// `StrSplit(hay, "", "", 0.4)` have no piece at all, and
/// `StrSplit(hay, "", "", -1)` has no limit. With blank delimiters the number
/// is a limit as well: every piece but the last one is one unit, and the last
/// piece is the rest of the text without the characters to omit at its two
/// ends -- and it is not a piece when nothing is left of it.
pub(crate) fn str_split(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = the_text_of_the_code_units(&the_text_at(rt, values, 0));
    let delimiters: Vec<String> = the_v1_delimiters(rt, values.get(1))
        .iter()
        .map(|delimiter| the_text_of_the_code_units(delimiter))
        .collect();
    let omit = the_text_of_the_code_units(&the_text_at(rt, values, 2));
    let max = the_number_of_the_pieces(rt, values.get(3));
    let pieces = if delimiters.is_empty() {
        the_pieces_of_the_units(&text, &omit, max)
    } else {
        // The delimiters that are not blank cut the text the way the v2 cuts
        // it, over the units of the v1.
        crate::core_ops::strings::the_pieces(
            &text,
            &delimiters,
            &omit,
            max.map(|number| number as f64).unwrap_or(-1.0),
        )
    };
    let values: Vec<Value> = pieces.into_iter().map(Value::text).collect();
    // The answer of the v1 is an array, the one the v2 makes as well.
    match crate::core_ops::objects::construct_class("array", &values, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(values)),
    }
}

/// The text of the argument at this place, or the empty text.
fn the_text_at(rt: &Runtime<'_>, values: &[Value], index: usize) -> String {
    values
        .get(index)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
}

/// The number of the pieces the fourth parameter asks for.
///
/// Measured on the binary of v1.1.37.02: a text that holds no number is the
/// zero -- `StrSplit(hay, "", "", "")` and `StrSplit(hay, "", "", "x")` have
/// no piece at all -- and the number is cut at the point: 2.7 is 2 and -0.5
/// is 0. A parameter that is not there is no limit at all.
fn the_number_of_the_pieces(rt: &Runtime<'_>, value: Option<&Value>) -> Option<i64> {
    let value = value.filter(|value| !matches!(value, Value::Unset))?;
    let number = match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        other => crate::v1::the_number_at_the_start_of_a_text(&rt.the_text_of(other))
            .and_then(|number| number.to_number())
            .unwrap_or(0.0),
    };
    Some(number as i64)
}

/// The pieces of a text whose delimiters are blank: one code unit for every
/// piece, and the rest of the text for the last one when the number of the
/// pieces says where to stop.
///
/// Measured on the binary of v1.1.37.02: the characters to omit are not
/// pieces at all, and the last piece is the rest of the text -- the units
/// that are to be omitted stay in the middle of it, and the ones at its two
/// ends are cut. A last piece that holds nothing is not a piece.
fn the_pieces_of_the_units(text: &str, omit: &str, max: Option<i64>) -> Vec<String> {
    // The number of the pieces is zero: there is no piece at all.
    if max == Some(0) {
        return Vec::new();
    }
    let limit = match max {
        Some(number) if number > 0 => number as usize,
        _ => 0,
    };
    let units: Vec<char> = text.chars().collect();
    let mut pieces: Vec<String> = Vec::new();
    let mut at = 0;
    while at < units.len() {
        // The last piece the number allows is the rest of the text.
        if limit > 0 && pieces.len() + 1 == limit {
            let rest: String = units[at..].iter().collect();
            let rest = crate::core_ops::strings::trim_the_omit(&rest, omit);
            if !rest.is_empty() {
                pieces.push(rest);
            }
            return pieces;
        }
        let unit = units[at];
        at += 1;
        if omit.contains(unit) {
            continue;
        }
        pieces.push(unit.to_string());
    }
    pieces
}

/// Extract delimiter strings for v1 `StrSplit`, treating `[]` and `""` as a
/// blank delimiter without borrowing v2's strict delimiter validation.
fn the_v1_delimiters(rt: &mut Runtime<'_>, value: Option<&Value>) -> Vec<String> {
    let Some(value) = value.filter(|v| !matches!(v, Value::Unset)) else {
        return Vec::new();
    };
    if let Value::Object(_) = value {
        let items = crate::core_ops::objects::array_items(value);
        if items.is_empty() {
            return Vec::new();
        }
        return items
            .into_iter()
            .filter_map(|item| {
                let s = rt.the_text_of(&item);
                if s.is_empty() { None } else { Some(s) }
            })
            .collect();
    }
    let text = rt.the_text_of(value);
    if text.is_empty() {
        Vec::new()
    } else {
        vec![text]
    }
}
