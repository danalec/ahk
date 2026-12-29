//! The math functions of the v1.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! functions of the v1 take the text that holds a number, and a text that
//! does not hold one is the number zero for most of them -- and the empty
//! text for the `Abs`, the `Max` and the `Min`. The number that is outside
//! of the domain of the function is the empty text as well.
//!
//! The four functions that want a number that is a number -- the `Abs`, the
//! `Max`, the `Min` and the `Mod` -- and the other thirteen, that want the
//! number that the text starts with, are told apart in the module of the
//! numbers of the v1.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The number of the argument, and zero when the text does not hold one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the functions that
/// compute with the number read it through `ParamIndexToDouble` and `ATOF`
/// of the v1 (`source/util.h`), which reads the text as the C library reads
/// a double: the exponent does not need the point, the number that is too
/// big for the whole number of the machine stays a double, and the sign of
/// the minus is kept on the zero (`Sqrt("-0")` is `-0.000000`).
fn the_number_or_zero(rt: &mut Runtime<'_>, values: &[Value], at: usize) -> f64 {
    let Some(value) = values.get(at) else {
        return 0.0;
    };
    match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        other => crate::v1::the_double_at_the_start_of_a_text(&rt.the_text_of(other)),
    }
}

/// The whole number of the argument, the way `ParamIndexToInt` reads it.
///
/// Read in `ATOF`/`ATOI` of the v1: a text starts with the whole number it
/// holds -- the hex after `0x`, the sign, the spaces and the tabs -- and the
/// exponent is not read (`"1e2"` is one, not a hundred).
fn the_int_of(rt: &mut Runtime<'_>, values: &[Value], at: usize) -> i64 {
    let Some(value) = values.get(at) else {
        return 0;
    };
    match value {
        Value::Int(number) => *number,
        Value::Float(number) => *number as i64,
        other => {
            let text = rt.the_text_of(other);
            crate::v1::the_whole_number_at_the_start_of_a_text(&text).unwrap_or(0)
        }
    }
}

/// The number of the argument, when the text is a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Abs`,
/// the `Max`, the `Min` and the `Mod` want a text that is a number, and the
/// answer of a text that is not a number is the empty text.
fn the_whole_number(rt: &mut Runtime<'_>, values: &[Value], at: usize) -> Option<Value> {
    let value = values.get(at)?;
    match value {
        Value::Int(_) | Value::Float(_) => Some(value.clone()),
        other => crate::v1::the_number_of_a_text(&rt.the_text_of(other)),
    }
}

/// `Abs(x)`: the absolute value of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the answer
/// keeps the kind of the number -- a whole number stays a whole number --
/// and a text that is not a number is the empty text.
pub(crate) fn abs(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(number) = the_whole_number(rt, values, 0) else {
        return Ok(Value::Text("".into()));
    };
    Ok(match number {
        Value::Int(number) => Value::Int(number.wrapping_abs()),
        other => Value::Float(other.to_number().unwrap_or(0.0).abs()),
    })
}

/// `Ceil(x)`: the whole number that is not less than the number.
pub(crate) fn ceil(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        crate::runtime::ceil(the_number_or_zero(rt, values, 0)) as i64,
    ))
}

/// `Floor(x)`: the whole number that is not greater than the number.
pub(crate) fn floor(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        crate::runtime::floor(the_number_or_zero(rt, values, 0)) as i64,
    ))
}

/// `Round(x, n)`: the number rounded, and the digits when there are some.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a half is
/// rounded away from the zero, the digits are the ones of the second
/// argument, and the answer is a text with that many digits. The answer is
/// a whole number when there are no digits.
pub(crate) fn round(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // `BIF_Round` of `source/script2.cpp`: the value is read by
    // `ParamIndexToDouble` and the digits by `ParamIndexToInt` (an `ATOI`,
    // which does not read the exponent: `"1e2"` is one digit).
    let value = the_number_or_zero(rt, values, 0);
    let (param2, multiplier) = if values.get(1).is_some() {
        let digits = the_int_of(rt, values, 1) as i32;
        if digits > 100_000 {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "Round"),
                line,
            });
        }
        (digits, crate::runtime::powf(10.0, digits as f64))
    } else {
        (0, 1.0)
    };
    let rounded = if value >= 0.0 {
        crate::runtime::floor(value * multiplier + 0.5)
    } else {
        crate::runtime::ceil(value * multiplier - 0.5)
    } / multiplier;
    if param2 > 0 {
        Ok(Value::Text(
            the_rounded_text_of_the_v1(rounded, param2 as usize).into(),
        ))
    } else {
        let answer = (rounded + if rounded > 0.0 { 0.2 } else { -0.2 }) as i64;
        Ok(Value::Int(answer))
    }
}

/// The text of a rounded number with the digits that were asked for.
///
/// The v1 formats the number with `_stprintf(buf, "%0.*f", digits, value)`
/// of the MSVC runtime. A finite number is the decimal text of the Rust
/// format; a NaN and an infinity are the marker of the MSVC runtime
/// (`1.#IND`, `1.#INF`, with the minus when the sign is set), and the
/// precision cuts the marker or pads it with zeros the way the runtime
/// does: with fewer than four digits the next letter of the marker rounds
/// the last letter (`1.$` for one digit, `1.#J` for two, `1.#IO` for
/// three), and with more than four the digits after the marker are zeros.
///
/// Measured on the binary of v1.1.37.02: the `Round(1.5, 309)` of a
/// script answers `-1.#IND` followed by 305 zeros, and the `Round(1.5,
/// 320)` answers the marker followed by 316 zeros.
fn the_rounded_text_of_the_v1(number: f64, digits: usize) -> String {
    if !number.is_nan() && !number.is_infinite() {
        return format!("{:.*}", digits, number);
    }
    let marker = if number.is_nan() { b"#IND" } else { b"#INF" };
    let mut text = String::new();
    if number.is_sign_negative() {
        text.push('-');
    }
    text.push_str("1.");
    if digits < marker.len() {
        let mut kept = marker[..digits].to_vec();
        if digits > 0 && marker[digits] > b'4' {
            let last = kept.len() - 1;
            kept[last] = kept[last].wrapping_add(1);
        }
        text.push_str(core::str::from_utf8(&kept).unwrap_or(""));
    } else {
        text.push_str(core::str::from_utf8(marker).unwrap_or("#IND"));
        for _ in marker.len()..digits {
            text.push('0');
        }
    }
    text
}

/// `Exp(x)`: the exponential of the number.
pub(crate) fn exp(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::exp(the_number_or_zero(
        rt, values, 0,
    ))))
}

/// `Ln(x)`: the natural logarithm of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a number
/// that is negative is the empty text, and the logarithm of the zero is the
/// infinity of the C library.
pub(crate) fn ln(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_or_zero(rt, values, 0);
    if number < 0.0 {
        return Ok(Value::Text("".into()));
    }
    Ok(Value::Float(crate::runtime::ln(number)))
}

/// `Log(x)`: the logarithm of the number in base ten.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a number
/// that is negative is the empty text, and the logarithm of the zero is the
/// infinity of the C library.
pub(crate) fn log(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_or_zero(rt, values, 0);
    if number < 0.0 {
        return Ok(Value::Text("".into()));
    }
    Ok(Value::Float(crate::runtime::log10(number)))
}

/// `Sqrt(x)`: the square root of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a number
/// that is negative is the empty text.
pub(crate) fn sqrt(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_or_zero(rt, values, 0);
    if number < 0.0 {
        return Ok(Value::Text("".into()));
    }
    Ok(Value::Float(crate::runtime::sqrt(number)))
}

/// `Mod(x, y)`: the remainder of the division of the first by the second.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// divisor of zero is the empty text, and so is a text that is not a
/// number. The remainder has the sign of the dividend, and it is a whole
/// number when the two numbers are whole numbers.
pub(crate) fn modulo(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (Some(dividend), Some(divisor)) = (
        the_whole_number(rt, values, 0),
        the_whole_number(rt, values, 1),
    ) else {
        return Ok(Value::Text("".into()));
    };
    let (dividend_number, divisor_number) = (
        dividend.to_number().unwrap_or(0.0),
        divisor.to_number().unwrap_or(0.0),
    );
    if divisor_number == 0.0 {
        return Ok(Value::Text("".into()));
    }
    Ok(match (dividend, divisor) {
        (Value::Int(dividend), Value::Int(divisor)) => Value::Int(dividend.wrapping_rem(divisor)),
        _ => Value::Float(dividend_number % divisor_number),
    })
}

/// `Sin(x)`: the sine of the number.
pub(crate) fn sin(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::sin(the_number_or_zero(
        rt, values, 0,
    ))))
}

/// `Cos(x)`: the cosine of the number.
pub(crate) fn cos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::cos(the_number_or_zero(
        rt, values, 0,
    ))))
}

/// `Tan(x)`: the tangent of the number.
pub(crate) fn tan(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::tan(the_number_or_zero(
        rt, values, 0,
    ))))
}

/// `ASin(x)`: the arc sine of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a number
/// that is outside of the domain is the empty text.
pub(crate) fn asin(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_or_zero(rt, values, 0);
    if !(-1.0..=1.0).contains(&number) {
        return Ok(Value::Text("".into()));
    }
    Ok(Value::Float(crate::runtime::asin(number)))
}

/// `ACos(x)`: the arc cosine of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a number
/// that is outside of the domain is the empty text.
pub(crate) fn acos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_or_zero(rt, values, 0);
    if !(-1.0..=1.0).contains(&number) {
        return Ok(Value::Text("".into()));
    }
    Ok(Value::Float(crate::runtime::acos(number)))
}

/// `ATan(x)`: the arc tangent of the number.
pub(crate) fn atan(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::atan(the_number_or_zero(
        rt, values, 0,
    ))))
}

/// `Max(a, b, ...)`: the biggest of the numbers.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a text
/// that is not a number is the empty text, and the answer keeps the
/// kind of the number.
pub(crate) fn max(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_biggest_or_the_smallest(rt, values, true)
}

/// `Min(a, b, ...)`: the smallest of the numbers.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a text
/// that is not a number is the empty text, and the answer keeps the
/// kind of the number.
pub(crate) fn min(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_biggest_or_the_smallest(rt, values, false)
}

/// The biggest of the numbers, or the smallest of them.
///
/// The answer keeps the kind of the number that won, and a text that is not
/// a number is the empty text of the answer.
fn the_biggest_or_the_smallest(
    rt: &mut Runtime<'_>,
    values: &[Value],
    the_biggest: bool,
) -> Result<Value, RuntimeError> {
    // `BIF_MinMax` of `source/script2.cpp`: the whole numbers are compared
    // among themselves and the floats among themselves, and when both are
    // there the one that wins is the whole number only when it is strictly
    // greater (or smaller); a tie answers the float.
    let mut numbers: Vec<Value> = Vec::with_capacity(values.len());
    let mut whole: Option<(i64, usize)> = None;
    let mut fraction: Option<(f64, usize)> = None;
    for at in 0..values.len() {
        let Some(number) = the_whole_number(rt, values, at) else {
            return Ok(Value::Text("".into()));
        };
        match &number {
            Value::Int(value)
                if whole.is_none_or(|(best, _)| {
                    if the_biggest {
                        *value > best
                    } else {
                        *value < best
                    }
                }) =>
            {
                whole = Some((*value, at));
            }
            Value::Float(value)
                if fraction.is_none_or(|(best, _)| {
                    if the_biggest {
                        *value > best
                    } else {
                        *value < best
                    }
                }) =>
            {
                fraction = Some((*value, at));
            }
            _ => {}
        }
        numbers.push(number);
    }
    let index = match (whole, fraction) {
        (None, None) => return Ok(Value::Text("".into())),
        (Some((_, index)), None) | (None, Some((_, index))) => index,
        (Some((whole, whole_index)), Some((fraction, fraction_index))) => {
            let whole_wins = if the_biggest {
                (whole as f64) > fraction
            } else {
                (whole as f64) < fraction
            };
            if whole_wins {
                whole_index
            } else {
                fraction_index
            }
        }
    };
    Ok(numbers
        .get(index)
        .cloned()
        .unwrap_or(Value::Text("".into())))
}
