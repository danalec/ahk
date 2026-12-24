//! Dialect-neutral numeric text, hex, pure-number, and UTF-16 code-unit span helpers.
//!
//! These primitives are pure parsers shared across `v1`, built-ins, and runtime classes
//! without coupling callers to `crate::v1`.

use alloc::format;
use alloc::string::String;

use crate::runtime::Value;

/// Whether `text` starts with `0x`/`0X` followed by at least one ASCII hex digit.
pub fn the_text_is_a_hex(text: &str) -> bool {
    text.strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .is_some_and(|digits| {
            digits
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_hexdigit())
        })
}

/// The signed integer value parsed from a hex string (`0x...`), saturating at `i64::MAX`.
pub fn the_whole_number_of_a_hex(text: &str) -> i64 {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    match u64::from_str_radix(digits, 16) {
        Ok(number) if number <= i64::MAX as u64 => number as i64,
        _ => i64::MAX,
    }
}

/// The sign of the text, and the text without it.
fn the_sign_of(text: &str) -> (bool, &str) {
    match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    }
}

/// The hex of the text, when it starts with one.
fn the_hex_of(body: &str) -> Option<&str> {
    body.strip_prefix("0x").or_else(|| body.strip_prefix("0X"))
}

/// Parse an entire string as a strict number (int or float, supporting hex and decimal).
pub fn the_number_of_a_text(text: &str) -> Option<Value> {
    the_number_that_the_text_holds(text, true)
}

/// Parse the leading number prefix of `text`, allowing trailing non-numeric text and exponent without `.`.
pub fn the_number_at_the_start_of_a_text(text: &str) -> Option<Value> {
    the_number_that_the_text_holds(text, false)
}

/// Parse the leading integer prefix of `text` (stopping at decimal point; supports hex).
pub fn the_whole_number_at_the_start_of_a_text(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, body) = the_sign_of(text);
    if body.is_empty() {
        return None;
    }
    if let Some(hex) = the_hex_of(body) {
        let digits: String = hex
            .chars()
            .take_while(|character| character.is_ascii_hexdigit())
            .collect();
        if digits.is_empty() {
            return None;
        }
        let number = the_whole_number_of_a_hex(&digits);
        return Some(if negative {
            number.wrapping_neg()
        } else {
            number
        });
    }
    let digits: String = body
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    let number: i64 = digits.parse().unwrap_or(i64::MAX);
    Some(if negative {
        number.wrapping_neg()
    } else {
        number
    })
}

fn the_number_that_the_text_holds(text: &str, whole: bool) -> Option<Value> {
    let text = text.trim();
    let (negative, body) = the_sign_of(text);
    if body.is_empty() {
        return None;
    }
    if let Some(hex) = the_hex_of(body) {
        let digits: String = hex
            .chars()
            .take_while(|character| character.is_ascii_hexdigit())
            .collect();
        if digits.is_empty() || (whole && digits.len() != hex.len()) {
            return None;
        }
        let number = the_whole_number_of_a_hex(&digits);
        return Some(Value::Int(if negative {
            number.wrapping_neg()
        } else {
            number
        }));
    }
    let mut number = String::new();
    let mut digits = 0usize;
    let mut point = false;
    for character in body.chars() {
        match character {
            '0'..='9' => {
                number.push(character);
                digits += 1;
            }
            '.' if !point => {
                point = true;
                number.push(character);
            }
            _ => break,
        }
    }
    if digits == 0 {
        return None;
    }
    let rest = body
        .chars()
        .skip(number.chars().count())
        .collect::<String>();
    let mut exponent = String::new();
    if rest.starts_with('e') || rest.starts_with('E') {
        let mut candidate = String::from("e");
        for character in rest.chars().skip(1) {
            match character {
                '+' | '-' if candidate.len() == 1 => candidate.push(character),
                '0'..='9' => candidate.push(character),
                _ => break,
            }
        }
        let has_digits = candidate
            .chars()
            .skip(1)
            .any(|character| character.is_ascii_digit());
        if has_digits && (!whole || point) {
            exponent = candidate;
        }
    }
    let rest = rest
        .chars()
        .skip(exponent.chars().count())
        .collect::<String>();
    if whole && !rest.is_empty() {
        return None;
    }
    let text = format!("{}{}{}", if negative { "-" } else { "" }, number, exponent);
    if number.contains('.') || !exponent.is_empty() {
        return text.parse::<f64>().ok().map(Value::Float);
    }
    match text.parse::<i64>() {
        Ok(number) => Some(Value::Int(number)),
        Err(_) => Some(Value::Int(if negative { i64::MIN } else { i64::MAX })),
    }
}

/// Whether `text` is a pure numeric literal (`Some(true)` float, `Some(false)` integer, `None` invalid).
pub fn pure_numeric_kind(text: &str, allow_float: bool) -> Option<bool> {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    if at >= bytes.len() {
        return None;
    }
    if bytes[at] == b'-' || bytes[at] == b'+' {
        at += 1;
    }
    let mut is_hex = false;
    if at + 2 < bytes.len()
        && bytes[at] == b'0'
        && (bytes[at + 1] == b'x' || bytes[at + 1] == b'X')
        && bytes[at + 2].is_ascii_hexdigit()
    {
        is_hex = true;
        at += 2;
    }
    let mut has_point = false;
    let mut has_digit = false;
    while at < bytes.len() {
        let character = bytes[at];
        if character == b' ' || character == b'\t' {
            let mut next = at;
            while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t') {
                next += 1;
            }
            if next < bytes.len() {
                return None;
            }
            break;
        }
        if character == b'.' {
            if !allow_float || has_point || is_hex {
                return None;
            }
            has_point = true;
        } else if is_hex {
            if !character.is_ascii_hexdigit() {
                return None;
            }
            has_digit = true;
        } else if character.is_ascii_digit() {
            has_digit = true;
        } else if (character == b'e' || character == b'E') && has_point && has_digit {
            let mut next = at + 1;
            if next < bytes.len() && (bytes[next] == b'+' || bytes[next] == b'-') {
                next += 1;
            }
            if next >= bytes.len() || !bytes[next].is_ascii_digit() {
                return None;
            }
            at = next;
            continue;
        } else {
            return None;
        }
        at += 1;
    }
    if has_digit { Some(has_point) } else { None }
}

/// Whether `text` is a pure numeric literal allowing floats (matching `IsPureNumeric`).
pub fn is_pure_numeric(text: &str) -> bool {
    pure_numeric_kind(text, true).is_some()
}

/// The number of UTF-16 code units before character index `at`.
pub fn the_units_before(text: &str, at: usize) -> usize {
    let before: String = text.chars().take(at).collect();
    crate::text16::the_number_of_the_code_units(&before)
}

/// The number of UTF-16 code units in character range `from..to`.
pub fn the_units_between(text: &str, from: usize, to: usize) -> usize {
    let part: String = text.chars().skip(from).take(to.saturating_sub(from)).collect();
    crate::text16::the_number_of_the_code_units(&part)
}
