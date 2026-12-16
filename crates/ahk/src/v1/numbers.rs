//! The numbers of the v1.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the v1
//! reads a text as a number in three ways, and the built-ins do not all use
//! the same one.
//!
//! - The `Abs`, the `Max`, the `Min` and the `Mod` want a text that *is* a
//!   number: "5.5" is 5.5, "0x10" is 16 and " 5 " is 5, and "5abc" is not
//!   a number at all.
//! - The other functions of the math want the number that the text *starts*
//!   with: "65abc" is 65 and "1e3" is 1000.
//! - The `Chr` wants the whole number that the text starts with: "1e3" is 1.
//!
//! The exponent of the v1 needs the point of the number: "1.5e2" is 150 and
//! "1e2" is not a number of the first way. The second way takes the
//! exponent either way, and the third one stops at the point.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;

use crate::runtime::Value;

/// Whether the number of the v1 is a number and not a pure number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// whole number of base ten that is written without the zeros in front of
/// it is a number -- the `255` is the number 255, and the format of the
/// integers writes it -- and the number with the zeros in front of it,
/// the hex and the float are pure numbers: they keep the text that was
/// written.
///
/// The sign of the minus is a number of its own: the v1 computes it, and
/// the format writes it -- the `-00123` is the number -123.
pub(crate) fn the_number_is_a_number(text: &str) -> bool {
    let negative = text.starts_with('-');
    let body = text.strip_prefix('-').unwrap_or(text);
    // The float is a pure number: it keeps the text that was written.
    if the_text_is_a_float(body) {
        return false;
    }
    // The sign of the minus makes the number a number.
    if negative {
        return true;
    }
    // The zeros in front of the number make it a pure number: they are a
    // part of the text that was written.
    !(body.len() > 1 && body.starts_with('0'))
}

/// The text of the number of the v1, when the number does not fit.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// whole number of base ten that does not fit in the machine is the one
/// that fits -- the "100000000000000000000" is "9223372036854775807", and
/// the "-100000000000000000000" is "-9223372036854775808". The hex and the
/// float keep the text that was written: the "0xFFFFFFFFFFFFFFFF" is
/// "0xFFFFFFFFFFFFFFFF", and the "1.5e400" is "1.5e400".
pub(crate) fn the_text_of_the_number_that_fits(text: &str) -> String {
    if the_text_is_a_hex(text) || the_text_is_a_float(text) {
        return text.to_string();
    }
    match text.parse::<i64>() {
        Ok(_) => text.to_string(),
        Err(_) => {
            // The number does not fit in the machine, and the v1 keeps the
            // one that fits: the largest, or the smallest when the sign is
            // the minus.
            let number = if text.starts_with('-') {
                i64::MIN
            } else {
                i64::MAX
            };
            number.to_string()
        }
    }
}

/// Whether the text is the hex of a number.
///
/// The `IS_HEX` of `source/util.h` asks for a hexadecimal digit after the
/// `0x`: measured on v1.1.37.02, the `Loop, 0x` and the `Loop, 0xZZ` are file
/// patterns and not the count of a loop, while the `Loop, 0x3` is three
/// turns.
pub(crate) fn the_text_is_a_hex(text: &str) -> bool {
    text.strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .is_some_and(|digits| {
            digits
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_hexdigit())
        })
}

/// Whether the text is a number with a point or with an exponent.
pub(crate) fn the_text_is_a_float(text: &str) -> bool {
    !the_text_is_a_hex(text) && (text.contains('.') || text.contains('e') || text.contains('E'))
}

/// Whether the text is a number of the arithmetic of the date of the v1.
///
/// Read in the source of v1.1.37.02 (`util.cpp`, `IsPureNumeric` with the
/// negative, the float and the impure flags -- the flags of `ACT_ADD` and
/// `ACT_SUB`): the leading spaces and tabs are left out, the sign is
/// allowed, the hex is a number, one point is allowed, and the text that
/// starts with a digit is a number even when the rest of it is not -- the
/// "5abc" is 5 and the "1e2" is 100 for `ATOF`. The empty text, the text
/// of spaces only, the text that does not start with a digit and the text
/// with two points are not numbers.
pub(crate) fn the_text_is_a_number_for_the_arithmetic_of_the_v1(text: &str) -> bool {
    the_text_is_a_number_of_the_v1(text, true)
}

/// Whether the text is a pure number of the v1.
///
/// Read in the source of v1.1.37.02 (`util.cpp`, `IsPureNumeric` with the
/// negative and the float flags and without the impure flag): the flags of
/// the numeric literal that the loader does not treat as an expression.
/// The "3", the "-1", the "+1", the "5.5", the ".5", the "5." and the
/// "1.5e2" are pure numbers; the "1e2" without a point is not one (the
/// exponent of the v1 needs the point), and neither is the text that ends
/// with something that is not a number ("5abc", "1.0e2x", "0x10.5").
pub(crate) fn the_text_is_a_pure_number_of_the_v1(text: &str) -> bool {
    the_text_is_a_number_of_the_v1(text, false)
}

/// Whether the text is a whole number of the v1 with no float.
///
/// Read in the source of v1.1.37.02 (`util.cpp`, `IsPureNumeric` with the
/// negative flag and without the float and the impure flags -- the flags of
/// the check of the `SetBatchLines`): the spaces and the tabs around the
/// number are left out, the sign is allowed, the hex is a whole number, and
/// the point and the exponent are not.
pub(crate) fn the_text_is_a_whole_number_of_the_v1(text: &str) -> bool {
    let text = text.trim_matches([' ', '\t']);
    if text.is_empty() {
        return false;
    }
    let body = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text);
    if body.is_empty() {
        return false;
    }
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return hex
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_hexdigit())
            && hex.chars().all(|character| character.is_ascii_hexdigit());
    }
    body.chars().all(|character| character.is_ascii_digit())
}

/// Whether the text is a number of the v1, with or without the impure flag.
fn the_text_is_a_number_of_the_v1(text: &str, impure: bool) -> bool {
    let text = text.trim_start_matches([' ', '\t']);
    if text.is_empty() {
        return false;
    }
    let body = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text);
    let is_hex = body
        .strip_prefix("0x")
        .or_else(|| body.strip_prefix("0X"))
        .is_some_and(|hex| {
            hex.chars()
                .next()
                .is_some_and(|character| character.is_ascii_hexdigit())
        });
    let scan = if is_hex { &body[2..] } else { body };
    let mut characters = scan.chars().peekable();
    let mut point = false;
    let mut digit = false;
    while let Some(character) = characters.next() {
        if character == ' ' || character == '\t' {
            if !impure && characters.clone().any(|rest| rest != ' ' && rest != '\t') {
                return false;
            }
            // The spaces at the end are left out, and the impure flag makes
            // a space inside the text the end of the number.
            break;
        }
        if character == '.' {
            // One point is allowed, and the hex has none.
            if is_hex || point {
                return false;
            }
            point = true;
            continue;
        }
        if if is_hex {
            character.is_ascii_hexdigit()
        } else {
            character.is_ascii_digit()
        } {
            digit = true;
            continue;
        }
        if impure {
            // With the impure flag, the text is a number when a digit came
            // before the character that is not one.
            return digit;
        }
        // The exponent of the v1 needs the point and a digit before it, and
        // a digit after the optional sign.
        if (character == 'e' || character == 'E') && point && digit {
            let mut look = characters.clone();
            let next = look.next();
            let after_sign = if matches!(next, Some('+') | Some('-')) {
                look.next()
            } else {
                next
            };
            if !after_sign.is_some_and(|rest| rest.is_ascii_digit()) {
                return false;
            }
            if matches!(next, Some('+') | Some('-')) {
                characters.next();
            }
            continue;
        }
        return false;
    }
    digit
}

/// The count of the `Loop` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the count
/// of the `Loop` of the v1 is a number and not an expression, and the loop is
/// skipped when the text is not a number: the `loop n` is skipped, and so are
/// the `loop 1+1` and the `loop 2.7`. The hex is a number: the `loop 0x3` is
/// three turns.
///
/// The text is trimmed, and the sign of the plus is a part of it: the `loop
/// +3` is three turns.
pub(crate) fn the_count_of_the_loop(text: &str) -> i64 {
    let text = text.trim();
    if let Ok(number) = text.parse::<i64>() {
        return number;
    }
    if the_text_is_a_hex(text) {
        return the_whole_number_of_a_hex(text);
    }
    0
}

/// Whether the text is the count of a loop of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the count
/// of the `Loop` of the v1 is a number and not an expression, and the text
/// that is not a number is the pattern of the files of the loop. The hex is
/// a number: the `loop 0x3` is three turns.
pub(crate) fn the_text_is_the_count_of_a_loop(text: &str) -> bool {
    let text = text.trim();
    text.parse::<i64>().is_ok() || the_text_is_a_hex(text)
}

/// The whole number that the hex holds.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the hex
/// that does not fit in the machine is the largest whole number that
/// fits: the `0xFFFFFFFFFFFFFFFF` is 9223372036854775807, and not -1.
pub(crate) fn the_whole_number_of_a_hex(text: &str) -> i64 {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    match u64::from_str_radix(digits, 16) {
        Ok(number) if number <= i64::MAX as u64 => number as i64,
        _ => i64::MAX,
    }
}

/// The number of a text in the v1, when the text is one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: "5" is 5,
/// and "5.5" is 5.5, and " 5 " is 5, and "0x10" is 16, and "1.5e2" is 150.
/// A text that is not a number ("abc", "5abc", "1e2" and the empty text) is
/// not a number at all, and the operation that wants one is blank.
pub(crate) fn the_number_of_a_text(text: &str) -> Option<Value> {
    let number = the_number_that_the_text_holds(text, true)?;
    Some(number)
}

/// The number that the text of the v1 starts with.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// number is the one that the text starts with -- "65abc" is 65 and
/// "abc65" is nothing -- and the exponent does not need the point of the
/// number: "1e3" is 1000.
pub(crate) fn the_number_at_the_start_of_a_text(text: &str) -> Option<Value> {
    the_number_that_the_text_holds(text, false)
}

/// The whole number that the text of the v1 starts with.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Chr`
/// wants the whole number that the text starts with, and it stops at the
/// point: "1e3" is 1 and "1.5e2" is 1. The hex is a whole number as well:
/// "0x41" is 65.
pub(crate) fn the_whole_number_at_the_start_of_a_text(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, body) = the_sign_of(text);
    if body.is_empty() {
        return None;
    }
    // The hex of the v1: 0x10 is 16.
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
    // The whole number of base ten: the digits, and nothing else.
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

/// The double of a text, the way `ATOF` of the v1 reads it.
///
/// Read in the source of v1.1.37.02 (`util.h`, `ATOF`): a hex number --
/// the "0x" and at least one hex digit -- is the whole number of it, and
/// any other text is the float of the C library at its start: the digits,
/// the point, the digits and the exponent, and the rest of the text is
/// left out. The text that holds no number is the zero.
pub(crate) fn the_double_at_the_start_of_a_text(text: &str) -> f64 {
    let text = text.trim_start_matches([' ', '\t']);
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    // `IsHex`: the zero, the "x" and a hex digit.
    if let Some(hex) = body
        .strip_prefix("0x")
        .or_else(|| body.strip_prefix("0X"))
        && hex
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_hexdigit())
    {
        let digits: String = hex
            .chars()
            .take_while(|character| character.is_ascii_hexdigit())
            .collect();
        let number = the_whole_number_of_a_hex(&digits);
        // A negative hex zero is the integer zero of the C library, and the
        // cast to double is the positive zero: measured on v1.1.37.02, the
        // `Sqrt("-0x0")` is `0.000000` while the `Sqrt("-0")` is `-0.000000`.
        let signed = if negative {
            number.wrapping_neg()
        } else {
            number
        };
        return signed as f64;
    }
    // The decimal number of the C library: the digits, the point and the
    // exponent, up to the first character that is not one of them.
    let mut number = String::new();
    let mut digits = 0usize;
    let mut point = false;
    let mut characters = body.chars().peekable();
    while let Some(&character) = characters.peek() {
        match character {
            '0'..='9' => {
                digits += 1;
                number.push(character);
            }
            '.' if !point => {
                point = true;
                number.push(character);
            }
            _ => break,
        }
        characters.next();
    }
    if digits == 0 {
        return 0.0;
    }
    if matches!(characters.peek(), Some('e') | Some('E')) {
        let mut candidate = String::from("e");
        let mut rest = characters;
        rest.next();
        let mut seen_digit = false;
        let mut sign_allowed = true;
        while let Some(&character) = rest.peek() {
            match character {
                '+' | '-' if sign_allowed => {
                    candidate.push(character);
                    sign_allowed = false;
                }
                '0'..='9' => {
                    candidate.push(character);
                    seen_digit = true;
                    sign_allowed = false;
                }
                _ => break,
            }
            rest.next();
        }
        if seen_digit {
            number.push_str(&candidate);
        }
    }
    let text = if negative {
        format!("-{number}")
    } else {
        number
    };
    text.parse::<f64>().unwrap_or(0.0)
}

/// The number that the text holds.
///
/// `whole` asks for the text to *be* the number. Without it, the number is
/// the one that the text starts with, and the rest of the text is left.
fn the_number_that_the_text_holds(text: &str, whole: bool) -> Option<Value> {
    let text = text.trim();
    let (negative, body) = the_sign_of(text);
    if body.is_empty() {
        return None;
    }
    // The hex of the v1: 0x10 is 16.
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
    // A number of base ten: the digits, the point and the exponent.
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
    // The exponent: the 'e', the sign and the digits. The exponent of the v1
    // needs the point of the number, and the way that takes the number that
    // the text starts with takes the exponent either way.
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
        // The number with a point or with an exponent is a float.
        return text.parse::<f64>().ok().map(Value::Float);
    }
    // The whole number that does not fit in the machine is the one that
    // fits: the largest, or the smallest when the sign is the minus.
    //
    // Measured on the binary of v1.1.37.02: the
    // "100000000000000000000" is 9223372036854775807, and the
    // "-100000000000000000000" is -9223372036854775808.
    match text.parse::<i64>() {
        Ok(number) => Some(Value::Int(number)),
        Err(_) => Some(Value::Int(if negative { i64::MIN } else { i64::MAX })),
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
