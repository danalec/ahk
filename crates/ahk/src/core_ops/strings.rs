//! Dialect-neutral string, numeric conversion, and `Format` pattern primitives.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::runtime::{RuntimeError, TypeName, Value};

/// Which end(s) `trim_str` removes characters from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimMode {
    Both,
    Left,
    Right,
}

impl TrimMode {
    pub const fn from_variant(variant: u8) -> Self {
        match variant {
            1 => Self::Left,
            2 => Self::Right,
            _ => Self::Both,
        }
    }
}

/// Code point (or lone UTF-16 surrogate unit) of the first character of `text`, or `0` if empty.
pub fn ord_first_codepoint(text: &str) -> i64 {
    match text.chars().next() {
        None => 0,
        Some(character) => match crate::text16::the_surrogate_of_a_character(character) {
            Some(unit) => unit as i64,
            None => character as u32 as i64,
        },
    }
}

/// Length of `text` in UTF-16 code units.
pub fn str_len_code_units(text: &str) -> i64 {
    let len = if text.is_ascii() {
        text.len()
    } else {
        crate::text16::the_number_of_the_code_units(text)
    };
    len as i64
}

/// Trim leading and/or trailing characters (`[' ', '\t']` when `omit` is `None`).
pub fn trim_str<'a>(text: &'a str, omit: Option<&str>, mode: TrimMode) -> &'a str {
    match omit {
        None => match mode {
            TrimMode::Left => text.trim_start_matches([' ', '\t']),
            TrimMode::Right => text.trim_end_matches([' ', '\t']),
            TrimMode::Both => text
                .trim_start_matches([' ', '\t'])
                .trim_end_matches([' ', '\t']),
        },
        Some(omit_chars) => match mode {
            TrimMode::Left => text.trim_start_matches(|c| omit_chars.contains(c)),
            TrimMode::Right => text.trim_end_matches(|c| omit_chars.contains(c)),
            TrimMode::Both => text
                .trim_start_matches(|c| omit_chars.contains(c))
                .trim_end_matches(|c| omit_chars.contains(c)),
        },
    }
}

/// Single-character 1-to-1 uppercase matching Windows `CharUpperW` (used by
/// AutoHotkey `v1`, `v2`, `v2.1`, `h1`, and `h2`).
///
/// Measured live across `U+00C0..U+024F`, `U+0370..U+04FF`, `U+FB00..U+FB06`,
/// and `U+1E9E`: multi-character expansions (`ß`→`SS`, `ﬁ`→`FI`, `ﬂ`→`FL`) as
/// well as `ı`, `ſ`, `ς`, titlecase digraphs, and Greek variant symbols stay
/// unchanged.
pub fn upper_char_1to1(character: char) -> char {
    match character {
        '\u{0131}' | '\u{017F}' | '\u{01C5}' | '\u{01C8}' | '\u{01CB}' | '\u{01F2}'
        | '\u{023F}' | '\u{0240}' | '\u{03C2}' | '\u{03D0}' | '\u{03D1}' | '\u{03D5}'
        | '\u{03D6}' | '\u{03F0}' | '\u{03F1}' | '\u{03F3}' | '\u{03F5}' => character,
        _ => {
            let mut it = character.to_uppercase();
            match (it.next(), it.next()) {
                (Some(upper), None) => upper,
                _ => character,
            }
        }
    }
}

/// Single-character 1-to-1 lowercase matching Windows `CharLowerW`.
pub fn lower_char_1to1(character: char) -> char {
    match character {
        '\u{01C5}' | '\u{01C8}' | '\u{01CB}' | '\u{01F2}' | '\u{037F}' | '\u{03F4}'
        | '\u{1E9E}' => character,
        _ => {
            let mut it = character.to_lowercase();
            match (it.next(), it.next()) {
                (Some(lower), None) => lower,
                _ => character,
            }
        }
    }
}

/// Uppercase a string using 1-to-1 `CharUpperW` semantics.
pub fn to_upper_1to1(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        out.push(upper_char_1to1(character));
    }
    out
}

/// Lowercase a string using 1-to-1 `CharLowerW` semantics.
pub fn to_lower_1to1(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        out.push(lower_char_1to1(character));
    }
    out
}

/// Title-case helper matching AutoHotkey `StrTitle` / `Format("{:T}")`.
pub fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_a_word = true;
    for character in text.chars() {
        if character.is_alphabetic() {
            if at_a_word {
                out.push(upper_char_1to1(character));
                at_a_word = false;
            } else {
                out.push(lower_char_1to1(character));
            }
        } else {
            out.push(character);
            if character.is_whitespace() {
                at_a_word = true;
            }
        }
    }
    out
}

/// Shared `StrLower` (`variant != 1`) and `StrUpper` (`variant == 1`) primitive.
pub fn change_case(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    _line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    Ok(Value::Text(
        (if variant == 1 {
            to_upper_1to1(&text)
        } else {
            to_lower_1to1(&text)
        })
        .into(),
    ))
}

/// Whether the value holds a number or a string that parses completely as a number.
pub fn is_numeric_value(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::Text(text) => is_numeric_text(text),
        _ => false,
    }
}

/// Whether `text` holds a number and nothing else (matching `IsNumeric`).
pub fn is_numeric_text(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    if at >= bytes.len() {
        return false;
    }
    if bytes[at] == b'-' || bytes[at] == b'+' {
        at += 1;
    }
    let hex = is_hex_at(bytes, at);
    if hex {
        at += 2;
    }
    let mut point = false;
    let mut exponent = false;
    let mut digit = false;
    while at < bytes.len() {
        let character = bytes[at];
        if character == b' ' || character == b'\t' {
            let mut next = at;
            while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t') {
                next += 1;
            }
            if next < bytes.len() {
                return false;
            }
            break;
        }
        if character == b'.' {
            if point || hex {
                return false;
            }
            point = true;
            at += 1;
            continue;
        }
        let is_digit = if hex {
            character.is_ascii_hexdigit()
        } else {
            character.is_ascii_digit()
        };
        if !is_digit {
            if hex || (character != b'e' && character != b'E') || !digit || exponent {
                return false;
            }
            let mut next = at + 1;
            if next < bytes.len() && (bytes[next] == b'+' || bytes[next] == b'-') {
                next += 1;
            }
            if next >= bytes.len() || !bytes[next].is_ascii_digit() {
                return false;
            }
            exponent = true;
            point = true;
            at = next + 1;
            continue;
        }
        digit = true;
        at += 1;
    }
    digit
}

pub fn is_hex_at(bytes: &[u8], at: usize) -> bool {
    at + 2 < bytes.len()
        && bytes[at] == b'0'
        && (bytes[at + 1] == b'x' || bytes[at + 1] == b'X')
        && bytes[at + 2].is_ascii_hexdigit()
}

pub fn hex_digit(character: u8) -> u64 {
    match character {
        b'0'..=b'9' => (character - b'0') as u64,
        b'a'..=b'f' => (character - b'a') as u64 + 10,
        _ => (character - b'A') as u64 + 10,
    }
}

/// Parse an `i64` from a value using AHK's C-runtime `nstrtoi64` conversion rules.
pub fn token_to_int64(value: &Value) -> i64 {
    match value {
        Value::Int(number) => *number,
        Value::Float(number) => double_to_int64(*number),
        Value::Text(text) => text_to_int64(text),
        _ => 0,
    }
}

/// Cast a float to `i64`, saturating out-of-range/NaN to `i64::MIN` (x86 `cvttsd2si` behavior).
pub fn double_to_int64(number: f64) -> i64 {
    if !(-9223372036854775808.0..9223372036854775808.0).contains(&number) {
        return i64::MIN;
    }
    number as i64
}

/// Parse an `f64` from a value using AHK's C-runtime `ATOF` conversion rules.
pub fn token_to_double(value: &Value) -> f64 {
    match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        Value::Text(text) => text_to_double(text),
        _ => 0.0,
    }
}

/// Parse leading whole number from `text` (matching `nstrtoi64`).
pub fn text_to_int64(text: &str) -> i64 {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    let negative = at < bytes.len() && bytes[at] == b'-';
    if negative || (at < bytes.len() && bytes[at] == b'+') {
        at += 1;
    }
    let mut value: u64;
    if is_hex_at(bytes, at) {
        at += 2;
        value = 0;
        while at < bytes.len() && bytes[at].is_ascii_hexdigit() {
            value = value.wrapping_mul(16).wrapping_add(hex_digit(bytes[at]));
            at += 1;
        }
    } else {
        value = 0;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            value = value
                .wrapping_mul(10)
                .wrapping_add((bytes[at] - b'0') as u64);
            at += 1;
        }
        let end_integer = at;
        if at < bytes.len() && bytes[at] == b'.' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
        }
        let end_fraction = at;
        if at < bytes.len() && (bytes[at] == b'e' || bytes[at] == b'E') {
            at += 1;
            let exponent_negative = at < bytes.len() && bytes[at] == b'-';
            if exponent_negative || (at < bytes.len() && bytes[at] == b'+') {
                at += 1;
            }
            let digits_start = at;
            let mut exponent: u64 = 0;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                exponent = exponent
                    .wrapping_mul(10)
                    .wrapping_add((bytes[at] - b'0') as u64);
                at += 1;
            }
            if at > digits_start {
                if !exponent_negative && end_integer < end_fraction && bytes[end_integer] == b'.' {
                    let mut next = end_integer + 1;
                    while next < end_fraction && exponent > 0 {
                        value = value
                            .wrapping_mul(10)
                            .wrapping_add((bytes[next] - b'0') as u64);
                        next += 1;
                        exponent -= 1;
                    }
                }
                if exponent >= if exponent_negative { 20 } else { 64 } {
                    value = 0;
                } else if exponent != 0 {
                    let mut multiplier: u64 = 1;
                    let mut base: u64 = 10;
                    let mut left = exponent;
                    while left > 1 {
                        if left & 1 == 1 {
                            multiplier = multiplier.wrapping_mul(base);
                        }
                        left >>= 1;
                        base = base.wrapping_mul(base);
                    }
                    multiplier = multiplier.wrapping_mul(base);
                    if exponent_negative {
                        value /= multiplier;
                    } else {
                        value = value.wrapping_mul(multiplier);
                    }
                }
            }
        }
    }
    if negative {
        (value as i64).wrapping_neg()
    } else {
        value as i64
    }
}

/// Parse leading floating-point number from `text` (matching `ATOF`).
pub fn text_to_double(text: &str) -> f64 {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    let mut probe = at;
    if probe < bytes.len() && (bytes[probe] == b'-' || bytes[probe] == b'+') {
        probe += 1;
    }
    if is_hex_at(bytes, probe) {
        return text_to_int64(text) as f64;
    }
    let start = at;
    if at < bytes.len() && (bytes[at] == b'-' || bytes[at] == b'+') {
        at += 1;
    }
    let mut digit = false;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
        digit = true;
    }
    if at < bytes.len() && bytes[at] == b'.' {
        at += 1;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
            digit = true;
        }
    }
    if digit && at < bytes.len() && (bytes[at] == b'e' || bytes[at] == b'E') {
        let mut next = at + 1;
        if next < bytes.len() && (bytes[next] == b'+' || bytes[next] == b'-') {
            next += 1;
        }
        if next < bytes.len() && bytes[next].is_ascii_digit() {
            while next < bytes.len() && bytes[next].is_ascii_digit() {
                next += 1;
            }
            at = next;
        }
    }
    if !digit {
        return 0.0;
    }
    text[start..at].parse::<f64>().unwrap_or(0.0)
}

// -- Format pattern engine -----------------------------------------------------

const FORMAT_LIMIT: usize = 100_000;

#[derive(Clone, Copy, Default)]
struct FormatFlags {
    minus: bool,
    plus: bool,
    space: bool,
    hash: bool,
    zero: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormatKind {
    Int,
    Float,
    Char,
    Pointer,
    Str(Option<char>),
}

struct FormatSpec {
    flags: FormatFlags,
    width: usize,
    precision: Option<usize>,
    kind: FormatKind,
    letter: char,
}

enum FormatValue {
    Int(i64),
    Float(f64),
    Text(String),
}

fn parse_spec_number(chars: &[char]) -> Option<usize> {
    let mut value = 0usize;
    for character in chars {
        if !character.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(character.to_digit(10)? as usize)?;
        if value > FORMAT_LIMIT {
            return None;
        }
    }
    Some(value)
}

fn parse_format_spec(chars: &[char], mut at: usize) -> Option<(FormatSpec, usize)> {
    let start = at;
    let mut spec = FormatSpec {
        flags: FormatFlags::default(),
        width: 0,
        precision: None,
        kind: FormatKind::Str(None),
        letter: 's',
    };
    while at < chars.len() {
        match chars[at] {
            '-' => spec.flags.minus = true,
            '+' => spec.flags.plus = true,
            ' ' => spec.flags.space = true,
            '#' => spec.flags.hash = true,
            '0' => spec.flags.zero = true,
            _ => break,
        }
        at += 1;
    }
    let width_start = at;
    while at < chars.len() && chars[at].is_ascii_digit() {
        at += 1;
    }
    if at > width_start {
        spec.width = parse_spec_number(&chars[width_start..at])?;
    }
    if at < chars.len() && chars[at] == '.' {
        at += 1;
        let precision_start = at;
        while at < chars.len() && chars[at].is_ascii_digit() {
            at += 1;
        }
        spec.precision = Some(parse_spec_number(&chars[precision_start..at])?);
    }
    if at - start + 4 >= 52 {
        return None;
    }
    let letter = *chars.get(at)?;
    match letter {
        'd' | 'i' | 'o' | 'u' | 'x' | 'X' => {
            spec.kind = FormatKind::Int;
            spec.letter = letter;
            at += 1;
        }
        'e' | 'E' | 'f' | 'g' | 'G' | 'a' | 'A' => {
            spec.kind = FormatKind::Float;
            spec.letter = letter;
            at += 1;
        }
        'c' | 'C' => {
            spec.kind = FormatKind::Char;
            spec.letter = letter;
            at += 1;
        }
        'p' => {
            spec.kind = FormatKind::Pointer;
            spec.letter = letter;
            at += 1;
        }
        _ => {
            if "ULlTt".contains(letter) {
                spec.kind = FormatKind::Str(Some(letter.to_ascii_uppercase()));
                at += 1;
            }
            if chars.get(at) == Some(&'s') {
                at += 1;
            }
            spec.letter = 's';
        }
    }
    Some((spec, at))
}

fn format_argument(
    spec: &FormatSpec,
    value: &Value,
    allow_non_numeric: bool,
    parameter: usize,
    line: u32,
) -> Result<FormatValue, RuntimeError> {
    if matches!(value, Value::Unset) {
        return Ok(FormatValue::Text("".into()));
    }
    match spec.kind {
        FormatKind::Str(_) => match value {
            Value::Int(number) => Ok(FormatValue::Text(number.to_string())),
            Value::Float(number) => Ok(FormatValue::Text(crate::float_text::the_text_of(*number))),
            Value::Text(text) => Ok(FormatValue::Text(text.to_string())),
            other => Err(RuntimeError {
                message: crate::runtime::requires(parameter, "Format", TypeName::String, other),
                line,
            }),
        },
        FormatKind::Float => {
            if !is_numeric_value(value) && !allow_non_numeric {
                return Err(RuntimeError {
                    message: crate::runtime::requires(parameter, "Format", TypeName::Number, value),
                    line,
                });
            }
            Ok(FormatValue::Float(token_to_double(value)))
        }
        _ => {
            if !is_numeric_value(value) && !allow_non_numeric {
                return Err(RuntimeError {
                    message: crate::runtime::requires(parameter, "Format", TypeName::Number, value),
                    line,
                });
            }
            Ok(FormatValue::Int(token_to_int64(value)))
        }
    }
}

/// Format `values` according to `pattern`.
///
/// When `allow_non_numeric` is `true`, non-numeric arguments to numeric specifiers
/// coerce to `0`/`0.0` (classic AHK coercion); otherwise they raise a `TypeError`.
/// When `round_half_away` is `true` (vanilla `v1.1.37.02` MSVCRT), exact decimal
/// half ties round away from zero rather than to even (UCRT used by `v2`, `v2.1`,
/// `h-v1`, and `h-v2`).
pub fn format_pattern(
    pattern: &str,
    values: &[Value],
    allow_non_numeric: bool,
    round_half_away: bool,
    line: u32,
) -> Result<String, RuntimeError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 8);
    let mut lit = 0usize;
    let mut position = 0usize;
    let mut last_parameter = 0usize;
    loop {
        let mut at = position;
        while at < chars.len() && chars[at] != '{' {
            at += 1;
        }
        if lit < at {
            out.extend(chars[lit..at].iter());
        }
        lit = at;
        if at >= chars.len() {
            break;
        }
        let mut cursor = at + 1;
        if cursor + 1 < chars.len()
            && (chars[cursor] == '{' || chars[cursor] == '}')
            && chars[cursor + 1] == '}'
        {
            out.push(chars[cursor]);
            cursor += 2;
            lit = cursor;
            position = cursor;
            continue;
        }
        let digits_start = cursor;
        while cursor < chars.len() && chars[cursor].is_ascii_digit() {
            cursor += 1;
        }
        let parameter = if cursor > digits_start {
            match parse_spec_number(&chars[digits_start..cursor]) {
                Some(number) => number,
                None => usize::MAX,
            }
        } else {
            last_parameter + 1
        };
        if parameter >= values.len() || parameter < 1 {
            position = cursor;
            continue;
        }
        let parsed = if cursor < chars.len() && chars[cursor] == ':' {
            parse_format_spec(&chars, cursor + 1)
        } else {
            Some((
                FormatSpec {
                    flags: FormatFlags::default(),
                    width: 0,
                    precision: None,
                    kind: FormatKind::Str(None),
                    letter: 's',
                },
                cursor,
            ))
        };
        let Some((spec, next)) = parsed else {
            position = cursor;
            continue;
        };
        let argument =
            format_argument(&spec, &values[parameter], allow_non_numeric, parameter + 1, line)?;
        if next >= chars.len() || chars[next] != '}' {
            position = next;
            continue;
        }
        out.push_str(&format_spec(&spec, &argument, round_half_away));
        last_parameter = parameter;
        lit = next + 1;
        position = next + 1;
    }
    Ok(out)
}

fn format_spec(spec: &FormatSpec, value: &FormatValue, round_half_away: bool) -> String {
    match spec.kind {
        FormatKind::Str(custom) => {
            let mut text = match value {
                FormatValue::Text(text) => text.clone(),
                _ => String::new(),
            };
            if let Some(precision) = spec.precision {
                text = text.chars().take(precision).collect();
            }
            let fill = if spec.flags.zero && !spec.flags.minus {
                '0'
            } else {
                ' '
            };
            let text = pad_text(&text, spec.width, fill, spec.flags.minus);
            match custom {
                Some('U') => to_upper_1to1(&text),
                Some('L') => to_lower_1to1(&text),
                Some('T') => title_case(&text),
                _ => text,
            }
        }
        FormatKind::Int => format_integer(
            spec,
            match value {
                FormatValue::Int(number) => *number,
                _ => 0,
            },
        ),
        FormatKind::Char => {
            let number = match value {
                FormatValue::Int(number) => *number,
                _ => 0,
            };
            let text = character_text(spec.letter, number);
            pad_text(&text, spec.width, ' ', spec.flags.minus)
        }
        FormatKind::Pointer => {
            let number = match value {
                FormatValue::Int(number) => *number,
                _ => 0,
            };
            let text = format!("{:016X}", number as u64);
            pad_text(&text, spec.width, ' ', spec.flags.minus)
        }
        FormatKind::Float => format_float(
            spec,
            match value {
                FormatValue::Float(number) => *number,
                _ => 0.0,
            },
            round_half_away,
        ),
    }
}

fn pad_text(text: &str, width: usize, fill: char, on_the_right: bool) -> String {
    let length = text.chars().count();
    if length >= width {
        return text.to_string();
    }
    let mut out = String::with_capacity(width);
    if on_the_right {
        out.push_str(text);
        for _ in length..width {
            out.push(fill);
        }
    } else {
        for _ in length..width {
            out.push(fill);
        }
        out.push_str(text);
    }
    out
}

fn format_integer(spec: &FormatSpec, number: i64) -> String {
    let unsigned = number as u64;
    let mut sign = String::new();
    let mut prefix = String::new();
    let mut digits: String;
    match spec.letter {
        'd' | 'i' => {
            if number < 0 {
                sign.push('-');
            } else if spec.flags.plus {
                sign.push('+');
            } else if spec.flags.space {
                sign.push(' ');
            }
            digits = number.unsigned_abs().to_string();
        }
        'u' => digits = unsigned.to_string(),
        'o' => {
            digits = format!("{unsigned:o}");
            if spec.flags.hash && !digits.starts_with('0') {
                prefix.push('0');
            }
        }
        'x' | 'X' => {
            digits = if spec.letter == 'X' {
                format!("{unsigned:X}")
            } else {
                format!("{unsigned:x}")
            };
            if spec.flags.hash && number != 0 {
                prefix.push_str(if spec.letter == 'X' { "0X" } else { "0x" });
            }
        }
        _ => digits = number.to_string(),
    }
    if let Some(precision) = spec.precision {
        if precision == 0 && number == 0 {
            digits.clear();
        } else if digits.len() < precision {
            let zeros = precision - digits.len();
            let mut padded = String::with_capacity(precision);
            padded.extend(core::iter::repeat_n('0', zeros));
            padded.push_str(&digits);
            digits = padded;
        }
    }
    let body_len = sign.len() + prefix.len() + digits.len();
    if body_len >= spec.width {
        let mut out = String::with_capacity(body_len);
        out.push_str(&sign);
        out.push_str(&prefix);
        out.push_str(&digits);
        return out;
    }
    let count = spec.width - body_len;
    let mut out = String::with_capacity(spec.width);
    if spec.flags.minus {
        out.push_str(&sign);
        out.push_str(&prefix);
        out.push_str(&digits);
        out.extend(core::iter::repeat_n(' ', count));
    } else if spec.flags.zero && spec.precision.is_none() {
        out.push_str(&sign);
        out.push_str(&prefix);
        out.extend(core::iter::repeat_n('0', count));
        out.push_str(&digits);
    } else {
        out.extend(core::iter::repeat_n(' ', count));
        out.push_str(&sign);
        out.push_str(&prefix);
        out.push_str(&digits);
    }
    out
}

fn character_text(letter: char, number: i64) -> String {
    let code = if letter == 'C' {
        (number as u64 & 0xff) as u32
    } else {
        (number as u64 & 0xffff) as u32
    };
    match char::from_u32(code) {
        Some(character) => character.to_string(),
        None => "\u{fffd}".to_string(),
    }
}

fn format_float(spec: &FormatSpec, number: f64, round_half_away: bool) -> String {
    if number.is_nan() {
        let text = if number.is_sign_negative() {
            "-nan(ind)"
        } else {
            "nan(ind)"
        };
        return pad_text(text, spec.width, ' ', spec.flags.minus);
    }
    if number.is_infinite() {
        let text = if number < 0.0 { "-inf" } else { "inf" };
        return pad_text(text, spec.width, ' ', spec.flags.minus);
    }
    let negative = number.is_sign_negative();
    let magnitude = number.abs();
    let mut sign = String::new();
    if negative {
        sign.push('-');
    } else if spec.flags.plus {
        sign.push('+');
    } else if spec.flags.space {
        sign.push(' ');
    }
    let letter = spec.letter.to_ascii_lowercase();
    let uppercase = spec.letter.is_ascii_uppercase();
    let body = match letter {
        'e' => exponent_text(magnitude, spec, uppercase),
        'g' => general_text(magnitude, spec, uppercase),
        'a' => hex_float_text(magnitude, spec, uppercase),
        _ => fixed_text(magnitude, spec, round_half_away),
    };
    let length = sign.len() + body.len();
    if length >= spec.width {
        let mut out = String::with_capacity(length);
        out.push_str(&sign);
        out.push_str(&body);
        return out;
    }
    let count = spec.width - length;
    let mut out = String::with_capacity(spec.width);
    if spec.flags.minus {
        out.push_str(&sign);
        out.push_str(&body);
        out.extend(core::iter::repeat_n(' ', count));
    } else if spec.flags.zero {
        out.push_str(&sign);
        out.extend(core::iter::repeat_n('0', count));
        out.push_str(&body);
    } else {
        out.extend(core::iter::repeat_n(' ', count));
        out.push_str(&sign);
        out.push_str(&body);
    }
    out
}

fn format_fixed_half_away(magnitude: f64, precision: usize) -> String {
    let mut raw = format!("{magnitude:.precision$}");
    if precision <= 20 && (1e-15..1e20).contains(&magnitude) {
        let ext = precision + 60;
        let exact = format!("{magnitude:.ext$}");
        if let Some(dot) = exact.find('.') {
            let tail_start = dot + 1 + precision;
            let trunc_end = if precision == 0 { dot } else { tail_start };
            if tail_start < exact.len() {
                let tail = &exact.as_bytes()[tail_start..];
                if tail.first() == Some(&b'5')
                    && tail[1..].iter().all(|&b| b == b'0')
                    && raw == exact[..trunc_end]
                {
                    let mut bytes = raw.into_bytes();
                    let mut carry = true;
                    for b in bytes.iter_mut().rev() {
                        if !b.is_ascii_digit() {
                            continue;
                        }
                        if carry {
                            if *b == b'9' {
                                *b = b'0';
                            } else {
                                *b += 1;
                                carry = false;
                                break;
                            }
                        }
                    }
                    if carry {
                        bytes.insert(0, b'1');
                    }
                    raw = String::from_utf8(bytes).expect("ascii digits and dot");
                }
            }
        }
    }
    raw
}

fn fixed_text(magnitude: f64, spec: &FormatSpec, round_half_away: bool) -> String {
    let precision = spec.precision.unwrap_or(6);
    let mut text = if round_half_away {
        format_fixed_half_away(magnitude, precision)
    } else {
        format!("{magnitude:.precision$}")
    };
    if spec.flags.hash && precision == 0 {
        text.push('.');
    }
    text
}

fn exponent_text(magnitude: f64, spec: &FormatSpec, uppercase: bool) -> String {
    let precision = spec.precision.unwrap_or(6);
    let text = format!("{magnitude:.precision$e}");
    let Some((mantissa, exponent)) = text.split_once('e') else {
        return text;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return text;
    };
    let mut mantissa = mantissa.to_string();
    if spec.flags.hash && precision == 0 {
        mantissa.push('.');
    }
    format!(
        "{mantissa}{}{}{:02}",
        if uppercase { 'E' } else { 'e' },
        if exponent < 0 { '-' } else { '+' },
        exponent.abs()
    )
}

fn general_text(magnitude: f64, spec: &FormatSpec, uppercase: bool) -> String {
    let precision = spec.precision.unwrap_or(6);
    let precision = if precision == 0 { 1 } else { precision };
    if magnitude == 0.0 {
        return if spec.flags.hash {
            format!("{:.*}", precision - 1, 0.0)
        } else {
            "0".to_string()
        };
    }
    let scientific = format!("{:.*e}", precision - 1, magnitude);
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return scientific;
    };
    if exponent < -4 || exponent >= precision as i32 {
        let mut mantissa = mantissa.to_string();
        if !spec.flags.hash {
            strip_trailing_zeros(&mut mantissa);
        }
        return format!(
            "{mantissa}{}{}{:02}",
            if uppercase { 'E' } else { 'e' },
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        );
    }
    let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
    let mut text = format!("{magnitude:.decimals$}");
    if !spec.flags.hash {
        strip_trailing_zeros(&mut text);
    }
    text
}

fn strip_trailing_zeros(text: &mut String) {
    if !text.contains('.') {
        return;
    }
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
}

fn hex_float_text(magnitude: f64, spec: &FormatSpec, uppercase: bool) -> String {
    let bits = magnitude.to_bits();
    let exponent_field = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let (mut leading, exponent) = if magnitude == 0.0 {
        (0u64, 0i64)
    } else if exponent_field == 0 {
        (0u64, -1022i64)
    } else {
        (1u64, exponent_field - 1023)
    };
    let asked = spec.precision.unwrap_or(13);
    let precision = asked.min(13);
    let shift = 52 - 4 * precision;
    let mut kept = if shift > 0 {
        (fraction + (1u64 << (shift - 1))) >> shift
    } else {
        fraction
    };
    if precision < 13 && kept == (1u64 << (4 * precision)) {
        leading += 1;
        kept = 0;
    }
    let mut digits = if precision == 0 {
        String::new()
    } else {
        format!("{kept:0width$x}", width = precision)
    };
    if asked > 13 {
        digits.push_str(&"0".repeat(asked - 13));
    }
    let mut text = format!("0x{leading}");
    if !digits.is_empty() {
        text.push('.');
        text.push_str(&digits);
    }
    text.push(if uppercase { 'P' } else { 'p' });
    text.push(if exponent < 0 { '-' } else { '+' });
    text.push_str(&format!("{}", exponent.abs()));
    if uppercase {
        text = text.to_uppercase();
    }
    text
}

// -- Neutral string, sort, and regex operations --------------------------------

pub fn sub_str(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::sub_str(rt, values, line, variant)
}

pub fn in_str(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::in_str(rt, values, line, variant)
}

pub fn sort(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::sort(rt, values, line, variant)
}

pub fn the_pieces(text: &str, delimiters: &[String], omit: &str, max: f64) -> Vec<String> {
    crate::builtins::the_pieces(text, delimiters, omit, max)
}

pub fn trim_the_omit(text: &str, omit: &str) -> String {
    crate::builtins::trim_the_omit(text, omit)
}

pub fn regex_match(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::regex_match(rt, values, line, variant)
}

pub fn regex_replace(
    rt: &mut crate::runtime::Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::regex_replace(rt, values, line, variant)
}
