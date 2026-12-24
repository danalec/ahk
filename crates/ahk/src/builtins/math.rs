use super::*;

// -- the numbers ----------------------------------------------------------------

/// `Abs`: the distance from zero.
///
/// An integer stays an integer, which is what AutoHotkey v2 does: the
/// handler keeps the whole number and only the rest becomes a float.
pub(crate) fn abs(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Int(0));
    // The number is checked first, so that the message of v2 comes
    // before the answer.
    number_argument(values, 0, line, "Abs")?;
    Ok(match number_value(&value) {
        Some(Value::Int(number)) => Value::Int(number.wrapping_abs()),
        Some(Value::Float(number)) => Value::Float(number.abs()),
        _ => Value::Int(0),
    })
}

/// `Ceil` and `Floor`: the whole number above or below.
///
/// They share one handler, and the variant says which of the two it is.
pub(crate) fn round_to(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = if variant == 1 { "Ceil" } else { "Floor" };
    let number = number_argument(values, 0, line, name)?;
    let rounded = if variant == 1 {
        crate::runtime::ceil(number)
    } else {
        crate::runtime::floor(number)
    };
    Ok(Value::from_number(rounded))
}

/// `Max` and `Min`: the largest and the smallest of the numbers.
///
/// They share one handler, and the variant says which of the two it is.
pub(crate) fn extreme(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = if variant == 1 { "Max" } else { "Min" };
    if values.is_empty() {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        });
    }
    let the_biggest = variant == 1;
    let mut parsed: Vec<Value> = Vec::with_capacity(values.len());
    let mut whole: Option<(i64, usize)> = None;
    let mut fraction: Option<(f64, usize)> = None;
    for (at, value) in values.iter().enumerate() {
        let Some(number) = number_value(value) else {
            return Err(RuntimeError {
                message: crate::runtime::requires(at + 1, name, TypeName::Number, value),
                line,
            });
        };
        match &number {
            Value::Int(v)
                if whole.is_none_or(|(best, _)| if the_biggest { *v > best } else { *v < best }) =>
            {
                whole = Some((*v, at));
            }
            Value::Float(v)
                if fraction
                    .is_none_or(|(best, _)| if the_biggest { *v > best } else { *v < best }) =>
            {
                fraction = Some((*v, at));
            }
            _ => {}
        }
        parsed.push(number);
    }
    let index = match (whole, fraction) {
        (None, None) => return Ok(Value::Int(0)),
        (Some((_, idx)), None) | (None, Some((_, idx))) => idx,
        (Some((w, w_idx)), Some((f, f_idx))) => {
            let whole_wins = if the_biggest {
                (w as f64) > f
            } else {
                (w as f64) < f
            };
            if whole_wins { w_idx } else { f_idx }
        }
    };
    Ok(parsed[index].clone())
}

/// `Mod`: the remainder of a division.
///
/// The sign of the remainder is the sign of the dividend, and the answer
/// is a whole number when both of the arguments are.
pub(crate) fn modulo(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let dividend = values.first().cloned().unwrap_or(Value::Int(0));
    let divisor = values.get(1).cloned().unwrap_or(Value::Int(0));
    // v2 does not name the type that was wrong here: it says that the
    // parameters are invalid.
    let invalid = || RuntimeError {
        message: "Invalid parameter(s).".into(),
        line,
    };
    let left = number_value(&dividend).ok_or_else(invalid)?;
    let right = number_value(&divisor).ok_or_else(invalid)?;
    if right.to_number() == Some(0.0) {
        return Err(RuntimeError {
            message: "Divide by zero.".into(),
            line,
        });
    }
    Ok(match (left, right) {
        (Value::Int(left), Value::Int(right)) => Value::Int(left.wrapping_rem(right)),
        (left, right) => {
            let left = left.to_number().unwrap_or(0.0);
            let right = right.to_number().unwrap_or(0.0);
            Value::Float(left % right)
        }
    })
}

/// `Round`: the number to the number of decimals the caller asks for.
///
/// Measured on the binary of v2.0.19: with a positive number of
/// decimals the answer is a text of exactly that many digits after the point,
/// zeros kept -- `Round(2.567, 2)` is "2.57", `Round(2, 2)` is "2.00" and
/// `Round(1.005, 2)` is "1.00" -- and with the number omitted, zero or
/// negative it is a whole number. The number is scaled by the power of ten
/// and rounded away from zero on the half, and the two parameters are
/// numbers: a text that does not hold one is refused.
pub(crate) fn round_to_digits(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let decimals = match values.get(1) {
        None => 0i32,
        Some(value) => {
            if !is_numeric_value(value) {
                return Err(RuntimeError {
                    message: crate::runtime::requires(2, "Round", TypeName::Number, value),
                    line,
                });
            }
            token_to_int64(value) as i32
        }
    };
    let number = match values.first() {
        None => 0.0,
        Some(value) => {
            if !is_numeric_value(value) {
                return Err(RuntimeError {
                    message: crate::runtime::requires(1, "Round", TypeName::Number, value),
                    line,
                });
            }
            token_to_double(value)
        }
    };
    let multiplier = crate::runtime::powi(10.0, decimals);
    let rounded = if number >= 0.0 {
        crate::runtime::floor(number * multiplier + 0.5)
    } else {
        crate::runtime::ceil(number * multiplier - 0.5)
    } / multiplier;
    if decimals > 0 {
        // The text is a text of the given number of decimals, and the shape
        // of a text that large is not one a script writes: the answer is
        // refused rather than allocated, and the reason says the parameter.
        if decimals as usize > 100_000 {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "Round"),
                line,
            });
        }
        let body = if rounded.is_nan() {
            if rounded.is_sign_negative() {
                "-nan(ind)".to_string()
            } else {
                "nan(ind)".to_string()
            }
        } else if rounded.is_infinite() {
            if rounded < 0.0 {
                "-inf".to_string()
            } else {
                "inf".to_string()
            }
        } else {
            format!("{:.*}", decimals as usize, rounded)
        };
        return Ok(Value::Text(body.into()));
    }
    // The whole number the rounded value is, with the nudge of the binary
    // that keeps a value such as 1039.9999999999999 out of the answer.
    let nudged = rounded + if rounded > 0.0 { 0.2 } else { -0.2 };
    Ok(Value::Int(double_to_int64(nudged)))
}

/// `Sqrt`: the square root.
pub(crate) fn square_root(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_argument(values, 0, line, "Sqrt")?;
    if number < 0.0 {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "Sqrt"),
            line,
        });
    }
    // AutoHotkey v2 always answers a float here, even for a square.
    Ok(Value::Float(crate::runtime::sqrt(number)))
}

/// `Cos`, `Sin` and `Tan`: the trigonometry of a number.
///
/// They share one handler, and the variant says which of the three it is.
/// AutoHotkey v2 answers a float here, whatever went in.
pub(crate) fn trigonometry(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match variant {
        0 => "Sin",
        1 => "Cos",
        _ => "Tan",
    };
    let number = number_argument(values, 0, line, name)?;
    let result = match variant {
        0 => crate::runtime::sin(number),
        1 => crate::runtime::cos(number),
        _ => crate::runtime::tan(number),
    };
    Ok(Value::Float(result))
}

/// `ASin`, `ACos` and `ATan`: the angle whose sine, cosine or tangent is
/// the number.
pub(crate) fn inverse_trigonometry(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match variant {
        0 => "ASin",
        1 => "ACos",
        _ => "ATan",
    };
    let number = number_argument(values, 0, line, name)?;
    if variant != 2 && !(-1.0..=1.0).contains(&number) {
        // The sine and the cosine are not there outside the unit range,
        // and v2 says that the parameter is invalid.
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        });
    }
    let result = match variant {
        0 => crate::runtime::asin(number),
        1 => crate::runtime::acos(number),
        _ => crate::runtime::atan(number),
    };
    Ok(Value::Float(result))
}

/// `Exp`: e raised to the number.
pub(crate) fn exponential(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Float(crate::runtime::exp(number_argument(
        values, 0, line, "Exp",
    )?)))
}

/// `Ln` and `Log`: the logarithm of the number.
///
/// `Ln` is the natural one and `Log` the one of base ten.
pub(crate) fn logarithm(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = if variant == 1 { "Log" } else { "Ln" };
    let number = number_argument(values, 0, line, name)?;
    if number < 0.0 {
        // The logarithm of a negative number is not there, and v2 says
        // that the parameter is invalid.
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        });
    }
    let result = if variant == 0 {
        crate::runtime::ln(number)
    } else {
        crate::runtime::log10(number)
    };
    Ok(Value::Float(result))
}

pub(crate) fn random(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match values.len() {
        0 => Ok(Value::Float(rt.next_random_unit())),
        1 => {
            let bound = number_argument(values, 0, line, "Random")?;
            if matches!(number_value(&values[0]), Some(Value::Float(_))) {
                return Ok(Value::Float(rt.next_random_unit() * bound));
            }
            let bound_i = bound as i64;
            if bound_i == 0 {
                return Ok(Value::Int(0));
            }
            let (low, high) = if bound_i > 0 { (0i64, bound_i) } else { (bound_i, 0i64) };
            let span = (high as i128 - low as i128) as u128 + 1;
            let offset = (rt.next_random_u32() as u128 % span) as i128;
            Ok(Value::Int((low as i128 + offset) as i64))
        }
        _ => {
            let mut low = number_argument(values, 0, line, "Random")?;
            let mut high = number_argument(values, 1, line, "Random")?;
            if low > high {
                core::mem::swap(&mut low, &mut high);
            }
            let whole = !matches!(number_value(&values[0]), Some(Value::Float(_)))
                && !matches!(number_value(&values[1]), Some(Value::Float(_)));
            if whole {
                let low_i = low as i64;
                let high_i = high as i64;
                let (low_i, high_i) = if low_i <= high_i {
                    (low_i, high_i)
                } else {
                    (high_i, low_i)
                };
                let span = (high_i as i128 - low_i as i128) as u128 + 1;
                let offset = (rt.next_random_u32() as u128 % span) as i128;
                Ok(Value::Int((low_i as i128 + offset) as i64))
            } else {
                Ok(Value::Float(low + rt.next_random_unit() * (high - low)))
            }
        }
    }
}

/// `NumGet`: the number the bytes of a buffer hold.
///
/// v2 reads the memory of an address as well, and so does this runtime:
/// the source of a number is a buffer, and the bytes of a buffer live in
/// the runtime, and an address that is not one of them is read in the
/// memory of the process.
pub(crate) fn num_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let source = values.first().unwrap_or(&Value::Int(0));
    if !matches!(source, Value::Object(_) | Value::Int(_)) {
        let message = expected_type(TypeName::Object, source.type_name());
        return Err(RuntimeError { message, line });
    }
    // The offset is the second parameter when the type is the third.
    let (offset, type_index) = if values.len() > 2 {
        (integer_argument(values, 1, line)?, 2)
    } else {
        (0, 1)
    };
    let named_type = match values.get(type_index) {
        Some(Value::Text(text)) => text.to_string(),
        Some(other) => other.to_text_in(rt).to_string(),
        None => String::new(),
    };
    let kind = crate::classes::buffer::number_type(&named_type)
        .or_else(|| {
            // The v2.1 uses the numeric struct classes as the types of
            // NumGet and NumPut (`Int32`, `UInt8`, `Float64`, ...).
            if rt.dialect().the_struct_keyword_is_known() {
                crate::structs::numeric(&named_type)
            } else {
                None
            }
        })
        .ok_or_else(|| RuntimeError {
        // Measured on the binary of v2.0.33: the type of a number that the
        // v2 does not know is refused with "Invalid parameter(s).", and
        // not with the list of the types that it knows.
        message: "Invalid parameter(s).".into(),
        line,
    })?;
    // The source is a buffer, or the address of one: the v2 reads the
    // memory of the address, and the tree reads the buffer whose mirror
    // holds it. Measured on the binary of v2.0.33: the
    // `NumGet(Buf.Ptr + 4, 0, "UInt")` reads the number at the fourth
    // byte of the buffer.
    let result = match source {
        Value::Object(_) => crate::classes::buffer::read_number(source, offset, kind, line),
        Value::Int(address) => {
            match crate::classes::buffer::read_number_at_address(*address, offset, kind, line) {
                Some(result) => result,
                // The address is not one of the buffers of the tree: the
                // tree reads the memory of the process itself, the way the
                // official does, and a script that reads a number at the
                // address that a native call gave it is answered.
                None => crate::classes::buffer::read_number_in_the_process(
                    rt, *address, offset, kind, line,
                ),
            }
        }
        other => {
            let message = expected_type(TypeName::Object, other.type_name());
            return Err(RuntimeError { message, line });
        }
    };
    match result {
        Ok(number) => Ok(number),
        Err(RuntimeFailure::Error(error)) => Err(error),
        Err(RuntimeFailure::Detailed(error, _)) => Err(error),
        Err(_) => Err(RuntimeError {
            message: "the buffer did not answer.".into(),
            line,
        }),
    }
}

/// `NumPut`: a number, into the bytes of a buffer.
///
/// The types and the numbers come in pairs, and the target and the
/// offset come after them: v2 writes the target last.
pub(crate) fn num_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The target is the last object of the arguments: the pairs come
    // before it, and the offset comes after it.
    // The target of a write is a buffer, or the address of one: the v2
    // writes the memory of the address, and the tree writes the buffer
    // whose mirror holds it. Measured on the binary of v2.0.33: the
    // `NumPut("UInt", 1, Buf.Ptr + 4)` writes the number at the fourth
    // byte of the buffer.
    let index = match values
        .iter()
        .rposition(|value| matches!(value, Value::Object(_)))
    {
        Some(index) => index,
        None => {
            // The address of a buffer is the address of the memory of it,
            // and the tree finds the buffer by it: the memory of the
            // machine is not there without the standard library.
            #[cfg(feature = "std")]
            let found = values.iter().enumerate().rfind(|(idx, value)| {
                *idx >= 2
                    && values.len() - *idx <= 2
                    && matches!(value, Value::Int(address) if crate::memory::the_mirror_at(*address).is_some())
            });
            #[cfg(not(feature = "std"))]
            let found: Option<(usize, &Value)> = None;
            match found {
                Some((index, _)) => index,
                None => {
                    // When there is no Buffer object and no buffer mirror, a raw
                    // integer target sits at the end (odd arg count) or before the
                    // optional offset (even arg count).
                    let candidate = if values.len() >= 3 {
                        if values.len() % 2 == 1 {
                            Some(values.len() - 1)
                        } else {
                            Some(values.len() - 2)
                        }
                    } else {
                        None
                    };
                    if let Some(target_idx) = candidate
                        && let Value::Int(address) = values[target_idx] {
                            let off = if target_idx + 1 < values.len() {
                                integer_argument(values, target_idx + 1, line)?
                            } else {
                                0
                            };
                            let at_addr = address.wrapping_add(off);
                            // Measured on the binary of v2.0.33: an address in the
                            // null page of the machine (the first 64 KiB) is invalid.
                            if (0..0x10000).contains(&address) || (0..0x10000).contains(&at_addr) {
                                return Err(RuntimeError {
                                    message: "Invalid parameter(s).".to_string(),
                                    line,
                                });
                            }
                            let pairs = &values[..target_idx];
                            rt.scratch_numbers.clear();
                            let mut at = 0;
                            while at < pairs.len() {
                                let named_type = match pairs.get(at) {
                                    Some(Value::Text(text)) => text.to_string(),
                                    Some(other) => other.to_text_in(rt).to_string(),
                                    None => String::new(),
                                };
                                let kind = crate::classes::buffer::number_type(&named_type)
                                    .or_else(|| {
                                        if rt.dialect().the_struct_keyword_is_known() {
                                            crate::structs::numeric(&named_type)
                                        } else {
                                            None
                                        }
                                    })
                                    .ok_or_else(|| RuntimeError {
                                        message: "Invalid parameter(s).".into(),
                                        line,
                                    })?;
                                let number = pairs[at + 1].clone();
                                let number = number_value(&number).ok_or_else(|| RuntimeError {
                                    message: crate::runtime::requires(
                                        at + 2,
                                        "NumPut",
                                        TypeName::Number,
                                        &number,
                                    ),
                                    line,
                                })?;
                                rt.scratch_numbers.push((kind, number));
                                at += 2;
                            }
                            let mut raw = Vec::new();
                            for (kind, number) in &rt.scratch_numbers {
                                raw.extend_from_slice(&crate::classes::buffer::number_bytes(
                                    number, *kind,
                                ));
                            }
                            if rt.desktop().the_memory_is_written(at_addr as u64, &raw) {
                                return Ok(Value::Int(at_addr.wrapping_add(raw.len() as i64)));
                            }
                            return Err(RuntimeError {
                                message: "this runtime does not write to the memory of an address: the target of a number is a buffer.".to_string(),
                                line,
                            });
                        }
                    let message = match values.last() {
                        Some(Value::Int(address)) => {
                            if (0..0x10000).contains(address) {
                                "Invalid parameter(s).".to_string()
                            } else {
                                "this runtime does not write to the memory of an address: the target of a number is a buffer.".to_string()
                            }
                        }
                        Some(other) => expected_type(TypeName::Object, other.type_name()),
                        None => expected_type(TypeName::Object, TypeName::String),
                    };
                    return Err(RuntimeError { message, line });
                }
            }
        }
    };
    let pairs = &values[..index];
    if !pairs.len().is_multiple_of(2) {
        return Err(RuntimeError {
            message: "the types and the numbers of a write come in pairs.".into(),
            line,
        });
    }
    if index + 2 < values.len() {
        return Err(RuntimeError {
            message: "a write takes the target and the offset after the pairs.".into(),
            line,
        });
    }
    let offset = match values.get(index + 1) {
        Some(_) => integer_argument(values, index + 1, line)?,
        None => 0,
    };
    // The types and the numbers of the write live in the vector of the
    // runtime: the vector of the pairs is an allocation in every call of
    // the `NumPut` otherwise, and the capacity of it is kept from one
    // call to the next.
    rt.scratch_numbers.clear();
    let mut at = 0;
    while at < pairs.len() {
        // The name of the type is read without a copy of it: the type of a
        // number is a name of the script, and the script writes the same
        // name in every write.
        let named_type = match pairs.get(at) {
            Some(Value::Text(text)) => text.to_string(),
            Some(other) => other.to_text_in(rt).to_string(),
            None => String::new(),
        };
        let kind = crate::classes::buffer::number_type(&named_type)
            .or_else(|| {
                if rt.dialect().the_struct_keyword_is_known() {
                    crate::structs::numeric(&named_type)
                } else {
                    None
                }
            })
            .ok_or_else(|| RuntimeError {
            // Measured on the binary of v2.0.33: the type of a number that
            // the v2 does not know is refused with "Invalid
            // parameter(s).", and not with the list of the types that it
            // knows.
            message: "Invalid parameter(s).".into(),
            line,
        })?;
        let number = pairs[at + 1].clone();
        let number = number_value(&number).ok_or_else(|| RuntimeError {
            message: crate::runtime::requires(at + 2, "NumPut", TypeName::Number, &number),
            line,
        })?;
        rt.scratch_numbers.push((kind, number));
        at += 2;
    }
    // The target is the buffer that the address names, and the offset of
    // it is the distance from the start of it.
    let (target, offset) = match &values[index] {
        Value::Int(address) => match crate::classes::buffer::the_buffer_at(*address, line) {
            Some((buffer, distance)) => (buffer, offset + distance),
            None => {
                let message = "this runtime does not write to the memory of an address: the target of a number is a buffer.".to_string();
                return Err(RuntimeError { message, line });
            }
        },
        other => (other.clone(), offset),
    };
    match crate::classes::buffer::write_numbers(&target, offset, &rt.scratch_numbers, line) {
        Ok(address) => Ok(Value::Int(address)),
        Err(RuntimeFailure::Error(error)) => Err(error),
        Err(RuntimeFailure::Detailed(error, _)) => Err(error),
        Err(_) => Err(RuntimeError {
            message: "the buffer did not answer.".into(),
            line,
        }),
    }
}

