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
//! The pair of surrogates that the text of the tree holds as two stand-in
//! characters is joined into the one character before the engine sees it, the
//! way the UTF-16 text of the official binary holds it as one character: the
//! `.` matches the pair and `a.b` finds the emoji. A high surrogate that no
//! low surrogate follows is an atom that never matches: the compiler of the
//! engine carries it as a failure, and the alternatives and the quantifiers
//! around it read it the way the official binary does. A low surrogate that
//! stands alone is a character that a pattern matches, and the places that
//! come back are the code units of the UTF-16 text. The low surrogate that
//! stands inside a pair is a unit that the official binary can match and the
//! engine of the tree, which reads characters, does not reach.

use alloc::string::{String, ToString};

use crate::runtime::{Runtime, RuntimeError, Value};
use crate::v1::strings::holds_a_stand_in;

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
    let Some(text) = the_text_of_the_subject(rt, values) else {
        return crate::builtins::regex_match(rt, values, line, variant);
    };
    let Some(pattern) = the_text_of_the_pattern(rt, values) else {
        return crate::builtins::regex_match(rt, values, line, variant);
    };
    if !the_units_are_not_the_characters(&text) && !the_units_are_not_the_characters(&pattern) {
        // Nothing of the v1 changes: every character of the text is one code
        // unit, and the built-in answers the places of the characters.
        return crate::builtins::regex_match(rt, values, line, variant);
    }
    // The pairs of surrogates are joined into the characters they stand for:
    // the text and the pattern are the UTF-16 text that the official binary
    // hands to the engine, one character for every code point.
    let subject = crate::text16::the_text_of(&crate::text16::the_code_units_of(&text));
    let pattern = crate::text16::the_text_of(&crate::text16::the_code_units_of(&pattern));
    let mut values = values.to_vec();
    values[0] = Value::Text(subject.into());
    values[1] = Value::Text(pattern.into());
    crate::builtins::regex_match(rt, &values, line, variant)
}

/// `RegExReplace(Haystack, Pattern, Replacement, OutputVarCount, Limit,
/// StartingPos)`: the text with the matches of the pattern replaced.
///
pub(crate) fn regex_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(text) = the_text_of_the_subject(rt, values) else {
        return crate::builtins::regex_replace(rt, values, line, variant);
    };
    let Some(pattern) = the_text_of_the_pattern(rt, values) else {
        return crate::builtins::regex_replace(rt, values, line, variant);
    };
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
fn the_text_of_the_subject(rt: &Runtime<'_>, values: &[Value]) -> Option<String> {
    match values.first() {
        Some(Value::Text(text)) => Some(text.to_string()),
        Some(value @ (Value::Int(_) | Value::Float(_))) => Some(rt.the_text_of(value)),
        _ => None,
    }
}

/// The text of the pattern of a `RegExMatch` or of a `RegExReplace`, when it
/// is a value whose text the built-in reads.
fn the_text_of_the_pattern(rt: &Runtime<'_>, values: &[Value]) -> Option<String> {
    match values.get(1) {
        None | Some(Value::Unset) => Some(String::new()),
        Some(Value::Text(text)) => Some(text.to_string()),
        Some(value @ (Value::Int(_) | Value::Float(_))) => Some(rt.the_text_of(value)),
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
