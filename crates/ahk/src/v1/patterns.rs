//! The `RegExMatch` and the `RegExReplace` of the v1 over the code units.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the text of the v1 is
//! held in the code units of UTF-16, and the engine of the official binary
//! reads them one by one -- a pair of surrogates is one character to it, and
//! the place it answers is the place of a code unit. The engine of the tree
//! reads the characters of a text, so the text that is handed to it is
//! written with the pairs joined (`the_text_of` of the code units of the
//! text), and the places that come back are turned into the places of the
//! units.
//!
//! Two rules of the official binary are not reachable from the characters of
//! a text and are carried here:
//!
//! - a pattern that holds a high surrogate with no low surrogate after it
//!   never matches: `RegExMatch("a" . Chr(0xD83D) . Chr(0xDE00) . "b",
//!   Chr(0xD83D))` is zero, and the `RegExReplace` of it leaves the text as
//!   it is and answers zero replacements;
//! - a low surrogate with no high surrogate before it is a unit that a
//!   pattern may match, and the place of it is the place of that unit.
//!
//! The pattern that holds a low surrogate with no high surrogate before it is
//! carried only when the unit stands alone in the text: a unit of a pair is
//! inside the character that the engine reads, and it cannot be matched
//! without an engine that reads the units.

use alloc::format;
use alloc::string::{String, ToString};

use crate::runtime::{Runtime, RuntimeError, Value};
use crate::v1::strings::{holds_a_stand_in, holds_an_unpaired_high_surrogate};

/// `RegExMatch(Haystack, Pattern, OutputVar, StartingPos)`: where the pattern
/// is in the text.
///
/// The places count the code units of the UTF-16 text: the emoji of the
/// pattern is found at the place two of `"a" . Chr(0xD83D) . Chr(0xDE00) .
/// "b"`, and the text of the match is two units long.
pub(crate) fn regex_match(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(text) = the_text_of_the_subject(values) else {
        return crate::builtins::regex_match(rt, values, line, variant);
    };
    let Some(pattern) = the_text_of_the_pattern(values) else {
        return crate::builtins::regex_match(rt, values, line, variant);
    };
    // The pattern that holds a high surrogate with no low surrogate after it
    // never matches, and the output variable is written with the empty text
    // the way a text that does not match writes it.
    if holds_an_unpaired_high_surrogate(&pattern) {
        if let Some(output) = values.get(2)
            && matches!(output, Value::Reference(_))
        {
            rt.write_reference(output, Value::Text("".into()));
        }
        return Ok(Value::Int(0));
    }
    let units_matter = the_units_are_not_the_characters(&text)
        || the_units_are_not_the_characters(&pattern);
    let subject = crate::text16::the_text_of(&crate::text16::the_code_units_of(&text));
    let pattern = crate::text16::the_text_of(&crate::text16::the_code_units_of(&pattern));
    let regex = match rt.the_regex_of(&pattern) {
        Ok(regex) => regex,
        // The built-in names the failure of the pattern.
        Err(_) => return crate::builtins::regex_match(rt, values, line, variant),
    };
    let places_mode = rt.dialect().legacy_commands() && regex.options().position_mode;
    if !units_matter && !places_mode {
        // Nothing of the v1 changes: every character of the text is one code
        // unit, and the built-in answers the places of the characters.
        return crate::builtins::regex_match(rt, values, line, variant);
    }
    let mut values = values.to_vec();
    values[0] = Value::Text(subject.clone().into());
    values[1] = Value::Text(pattern.into());
    if !places_mode {
        return crate::builtins::regex_match(rt, &values, line, variant);
    }
    // The mode of the places: the numbers that are written are the places
    // and the lengths in the code units, and a text that does not match
    // writes the zero into the output variable and nothing into the ones of
    // the groups.
    let output = values.get(2).cloned();
    let Some(output) = output.filter(|value| matches!(value, Value::Reference(_))) else {
        // Nothing is written, and the place is still answered.
        return crate::builtins::regex_match(rt, &values, line, variant);
    };
    let start = the_start_in_the_characters(&values, &subject);
    let found = regex
        .find_at(&subject, start)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let Some(found) = found else {
        rt.write_reference(&output, Value::Int(0));
        return Ok(Value::Int(0));
    };
    let (from, to) = found.span();
    rt.write_reference(&output, Value::Int(the_units_between(&subject, from, to) as i64));
    for group in 1..regex.group_count() {
        let (place, length) = match found.span_of(group) {
            Some((start, end)) => (
                the_units_before(&subject, start) as i64 + 1,
                the_units_between(&subject, start, end) as i64,
            ),
            None => (0, 0),
        };
        rt.write_reference_suffix(&output, &format!("Pos{group}"), Value::Int(place));
        rt.write_reference_suffix(&output, &format!("Len{group}"), Value::Int(length));
        if let Some(name) = regex.name_of(group) {
            rt.write_reference_suffix(&output, &format!("Pos{name}"), Value::Int(place));
            rt.write_reference_suffix(&output, &format!("Len{name}"), Value::Int(length));
        }
    }
    Ok(Value::Int(the_units_before(&subject, from) as i64 + 1))
}

/// `RegExReplace(Haystack, Pattern, Replacement, OutputVarCount, Limit,
/// StartingPos)`: the text with the matches of the pattern replaced.
///
/// The pattern that holds a high surrogate with no low surrogate after it
/// replaces nothing: the text comes back as it is and the count is zero.
pub(crate) fn regex_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(text) = the_text_of_the_subject(values) else {
        return crate::builtins::regex_replace(rt, values, line, variant);
    };
    let Some(pattern) = the_text_of_the_pattern(values) else {
        return crate::builtins::regex_replace(rt, values, line, variant);
    };
    // The pattern that holds a high surrogate with no low surrogate after it
    // replaces nothing: the text comes back as it is and the count is zero.
    if holds_an_unpaired_high_surrogate(&pattern) {
        if let Some(output) = values.get(3)
            && matches!(output, Value::Reference(_))
        {
            rt.write_reference(output, Value::Int(0));
        }
        return Ok(Value::Text(text.into()));
    }
    if !the_units_are_not_the_characters(&text) && !the_units_are_not_the_characters(&pattern) {
        // Nothing of the v1 changes: every character of the text is one code
        // unit.
        return crate::builtins::regex_replace(rt, values, line, variant);
    }
    let subject = crate::text16::the_text_of(&crate::text16::the_code_units_of(&text));
    let pattern = crate::text16::the_text_of(&crate::text16::the_code_units_of(&pattern));
    let mut values = values.to_vec();
    values[0] = Value::Text(subject.into());
    values[1] = Value::Text(pattern.into());
    crate::builtins::regex_replace(rt, &values, line, variant)
}

/// The text of the subject of a `RegExMatch` or of a `RegExReplace`, when it
/// is a value whose text the built-in reads.
fn the_text_of_the_subject(values: &[Value]) -> Option<String> {
    match values.first() {
        Some(Value::Text(text)) => Some(text.to_string()),
        Some(value @ (Value::Int(_) | Value::Float(_))) => Some(value.to_text()),
        _ => None,
    }
}

/// The text of the pattern of a `RegExMatch` or of a `RegExReplace`, when it
/// is a value whose text the built-in reads.
fn the_text_of_the_pattern(values: &[Value]) -> Option<String> {
    match values.get(1) {
        None | Some(Value::Unset) => Some(String::new()),
        Some(Value::Text(text)) => Some(text.to_string()),
        Some(value @ (Value::Int(_) | Value::Float(_))) => Some(value.to_text()),
        _ => None,
    }
}

/// Whether the places of the units of a text are not the places of the
/// characters of it.
fn the_units_are_not_the_characters(text: &str) -> bool {
    crate::text16::the_number_of_the_code_units(text) != text.chars().count()
        || holds_a_stand_in(text)
}

/// The number of the code units of the characters of a text that come before
/// the character at this place.
pub(crate) fn the_units_before(text: &str, at: usize) -> usize {
    let before: String = text.chars().take(at).collect();
    crate::text16::the_number_of_the_code_units(&before)
}

/// The number of the code units of the characters of a text between two
/// places.
pub(crate) fn the_units_between(text: &str, from: usize, to: usize) -> usize {
    let part: String = text.chars().skip(from).take(to.saturating_sub(from)).collect();
    crate::text16::the_number_of_the_code_units(&part)
}

/// The place where the search begins, in the characters of the text that is
/// handed to the engine, counted from zero.
///
/// Measured on the binary of v1.1.37.02: the place that is zero or that is
/// negative counts from the end of the text, and the place that is beyond the
/// end of it is the end of the text. The places are the places of the code
/// units here, and they are turned into the places of the characters.
fn the_start_in_the_characters(values: &[Value], subject: &str) -> usize {
    let Some(value) = values.get(3) else {
        return 0;
    };
    if !matches!(value, Value::Int(_) | Value::Float(_)) {
        // The v1: a fourth parameter that is not a number is the place zero,
        // and the search begins at the start of the text.
        return 0;
    }
    let length = crate::text16::the_number_of_the_code_units(subject) as i64;
    let mut place = (value.to_number().unwrap_or(0.0) as i64) as i32 as i64;
    if place <= 0 {
        place += length;
        if place < 0 {
            place = 0;
        }
    } else if place > length {
        place = length;
    } else {
        place -= 1;
    }
    // The number of the characters of the text whose units come before the
    // unit at this place.
    let mut units = 0i64;
    let mut characters = 0usize;
    for character in subject.chars() {
        if units >= place {
            break;
        }
        units += crate::text16::the_number_of_the_code_units(&character.to_string()) as i64;
        characters += 1;
    }
    characters
}
