use super::*;

// -- the helpers ----------------------------------------------------------------

/// The text of the argument at this place, or the empty string.
pub(super) fn text_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> String {
    values
        .get(index)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
}

/// The number of the argument at this place, or zero.
pub(super) fn number_of(values: &[Value], index: usize) -> f64 {
    values
        .get(index)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
}

/// The number of the argument at this place, or the number that is the
/// default of it when it is not there.
///
/// Measured on the binary of v2.0.33: the number of the icon of a
/// `FileCreateShortcut` that does not name it is the one, and the state of
/// the window of it is the one too.
pub(super) fn the_number_of(values: &[Value], index: usize, default: i64) -> i64 {
    match values.get(index) {
        Some(Value::Unset) | None => default,
        Some(value) => value.to_number().map(|number| number as i64).unwrap_or(default),
    }
}

/// The number a value holds, and the kind it has.
///
/// A text that holds a number is a number: a whole one is an integer and
/// one with a point is a float, the way v2 reads them.
pub(crate) fn number_value(value: &Value) -> Option<Value> {
    match value {
        Value::Int(_) | Value::Float(_) => Some(value.clone()),
        Value::Text(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (neg, body) = if let Some(rest) = trimmed.strip_prefix('-') {
                (true, rest)
            } else if let Some(rest) = trimmed.strip_prefix('+') {
                (false, rest)
            } else {
                (false, trimmed)
            };
            if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
                if hex.is_empty() {
                    return None;
                }
                let mag = u64::from_str_radix(hex, 16).ok()?;
                let signed = if neg {
                    (mag as i64).wrapping_neg()
                } else {
                    mag as i64
                };
                return Some(Value::Int(signed));
            }
            if !trimmed.contains('.') && !trimmed.contains('e') && !trimmed.contains('E')
                && let Ok(int) = trimmed.parse::<i64>() {
                    return Some(Value::Int(int));
                }
            let number: f64 = trimmed.parse().ok()?;
            if trimmed.contains('.') || trimmed.contains('e') || trimmed.contains('E') {
                Some(Value::Float(number))
            } else {
                Some(Value::Int(number as i64))
            }
        }
        _ => None,
    }
}

/// Whether a value is a number, the way a parameter that wants one is
/// checked.
///
/// Measured on the binary of v2.0.19: a value is a number when
/// it is one, and a text is one when it holds a number and nothing else. The
/// spaces and tabs at the two ends are allowed, the `0x` of a hex number is
/// allowed, a fraction and an exponent are allowed, and a letter after the
/// number is not.
pub(crate) use crate::core_ops::strings::{
    double_to_int64, is_hex_at, is_numeric_value, text_to_double, text_to_int64, title_case,
    token_to_double, token_to_int64,
};

/// Whether the number a text holds is a whole number.
///
/// Measured on the binary of v2.0.19: `Number("0x10")` is the
/// integer 16 and `Number("1.5")` is the float 1.5, so the shape the number
/// was written with is the shape of the answer.
pub(crate) fn text_holds_an_integer(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    if at < bytes.len() && (bytes[at] == b'-' || bytes[at] == b'+') {
        at += 1;
    }
    if is_hex_at(bytes, at) {
        return true;
    }
    !bytes[at..]
        .iter()
        .any(|character| *character == b'.' || *character == b'e' || *character == b'E')
}

/// The number of the argument at this place, as the maths wants it.
///
/// A string that holds a number is a number; a string that holds anything
/// else is not one, and the runtime says so the way v2 says it:
/// "Parameter #1 of Abs requires a Number, but received a String."
pub(super) fn number_argument(
    values: &[Value],
    index: usize,
    line: u32,
    name: &str,
) -> Result<f64, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Int(0));
    value.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::requires(index + 1, name, TypeName::Number, &value),
        line,
    })
}

/// The numbers of the arguments, as the maths wants them.
///
/// Every one of them has to be a number, and the message names the one
/// that was not.
pub(super) fn numbers_argument(values: &[Value], line: u32, name: &str) -> Result<Vec<f64>, RuntimeError> {
    let mut numbers = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        numbers.push(value.to_number_strict().map_err(|_| RuntimeError {
            message: crate::runtime::requires(index + 1, name, TypeName::Number, value),
            line,
        })?);
    }
    Ok(numbers)
}

/// The whole number of the argument at this place.
pub(super) fn integer_argument(values: &[Value], index: usize, line: u32) -> Result<i64, RuntimeError> {
    match values.get(index) {
        Some(Value::Int(number)) => Ok(*number),
        Some(other) => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::Integer, other.type_name()),
            line,
        }),
        None => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::Integer, TypeName::String),
            line,
        }),
    }
}

/// The sense of the case, the way v2 reads it.
///
/// Measured on the binary of v2.0.19: the parameter takes a
/// whole number -- 1 is case-sensitive and 0 is not -- or a text. The text
/// "On" or "1" is case-sensitive, "Off" or "0" is case-insensitive,
/// "Locale" looks at the letters through the locale, and "Logical" is the
/// logical order, which reads the run of digits of a name as a number
/// ("A2" comes before "A10"). A float is not a value the parameter takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CaseSense {
    Sensitive,
    Insensitive,
    Locale,
    Logical,
}

/// The sense of the case of one parameter.
pub(super) fn case_sense(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<CaseSense, RuntimeError> {
    let invalid = || RuntimeError {
        message: crate::runtime::invalid_parameter(index + 1, name),
        line,
    };
    match values.get(index) {
        None => Ok(CaseSense::Insensitive),
        Some(Value::Unset) => Ok(CaseSense::Insensitive),
        Some(Value::Int(1)) => Ok(CaseSense::Sensitive),
        Some(Value::Int(0)) => Ok(CaseSense::Insensitive),
        Some(Value::Text(text)) => case_sense_of_a_text(text).ok_or_else(invalid),
        Some(_) => Err(invalid()),
    }
}

/// The sense of the case that a text names, when it names one.
pub(super) fn case_sense_of_a_text(text: &str) -> Option<CaseSense> {
    if text.eq_ignore_ascii_case("On") || text == "1" {
        Some(CaseSense::Sensitive)
    } else if text.eq_ignore_ascii_case("Off") || text == "0" {
        Some(CaseSense::Insensitive)
    } else if text.eq_ignore_ascii_case("Locale") {
        Some(CaseSense::Locale)
    } else if text.eq_ignore_ascii_case("Logical") {
        Some(CaseSense::Logical)
    } else {
        None
    }
}

/// How two texts stand to each other, in this sense of the case.
pub(super) fn compare_texts(left: &str, right: &str, sense: CaseSense) -> Ordering {
    match sense {
        CaseSense::Sensitive => left.cmp(right),
        CaseSense::Logical => compare_logically(left, right),
        // The locale of the machine is not the tree's to look at, and the
        // letters of the two texts are compared without the case, which is
        // what the locale does for the letters a script sorts.
        CaseSense::Insensitive | CaseSense::Locale => {
            left.to_lowercase().cmp(&right.to_lowercase())
        }
    }
}

/// How two texts stand to each other in the logical order.
///
/// The run of digits of a name is a number there: "A2" comes before "A10".
/// The letters themselves are compared without the case.
pub(super) fn compare_logically(left: &str, right: &str) -> Ordering {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut at = 0usize;
    while at < left.len() && at < right.len() {
        let a = left[at];
        let b = right[at];
        if a.is_ascii_digit() && b.is_ascii_digit() {
            // The two runs of digits are the numbers they write, and more
            // leading zeros sorts first (`StrCmpLogicalW`: `"a02"` < `"a2"`,
            // `"00"` < `"0"`).
            let mut end_a = at;
            while end_a < left.len() && left[end_a].is_ascii_digit() {
                end_a += 1;
            }
            let mut end_b = at;
            while end_b < right.len() && right[end_b].is_ascii_digit() {
                end_b += 1;
            }
            let number_a: &str = &left[at..end_a].iter().collect::<String>();
            let number_b: &str = &right[at..end_b].iter().collect::<String>();
            let trimmed_a = number_a.trim_start_matches('0');
            let trimmed_b = number_b.trim_start_matches('0');
            let order = trimmed_a
                .len()
                .cmp(&trimmed_b.len())
                .then_with(|| trimmed_a.cmp(trimmed_b))
                .then_with(|| number_b.len().cmp(&number_a.len()));
            if order != Ordering::Equal {
                return order;
            }
            at = end_a.min(end_b);
            continue;
        }
        let folded_a = a.to_lowercase().next().unwrap_or(a);
        let folded_b = b.to_lowercase().next().unwrap_or(b);
        if folded_a != folded_b {
            return folded_a.cmp(&folded_b);
        }
        at += 1;
    }
    left.len().cmp(&right.len())
}

/// Whether two letters are the same, with or without the case.
pub(super) fn same_letter(left: char, right: char, sense: CaseSense) -> bool {
    match sense {
        CaseSense::Sensitive => left == right,
        // The locale is read as the case-insensitive compare of the tree.
        CaseSense::Insensitive | CaseSense::Locale | CaseSense::Logical => {
            left.to_lowercase().eq(right.to_lowercase())
        }
    }
}

/// An error the desktop reported, with the line of the statement.
pub(crate) fn desktop_failure(message: String, line: u32) -> RuntimeError {
    crate::core_ops::runtime_ops::desktop_failure(message, line)
}

