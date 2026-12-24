//! The `JSON` class of the AHK_H: `Parse` and `Stringify`, powered by
//! [`tanukijson`].
//!
//! The page of the fork says that `JSON` is a built-in class that can
//! stringify objects and parse a JSON string into a Map or an Array. The
//! name is read as the object of this class (the variable of the extension
//! in `crate::h`), and the two static methods of the page are the methods
//! of it.
//!
//! `Parse` decodes directly from [`tanukijson::parse_tape_into`] (reusing a
//! thread-local [`tanukijson::ParserScratch`] under `std`, falling back to
//! [`tanukijson::parse_tape`] in `no_std`) into AutoHotkey values without an
//! intermediate DOM or input string copy (`null` -> `""`, `bool` -> `1`/`0`,
//! integers -> `Value::Int`, floats -> `Value::Float`, strings ->
//! `Value::Text`, arrays -> `Array`, objects -> `Map`).
//!
//! `Stringify` streams directly through [`tanukijson::JsonWriter`] without
//! intermediate property/item clones (including the optional second `indent`
//! parameter measured on `2.0-H`: numeric space count or custom indent string).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, TypeName, Value};

/// The deepest an object may nest before `Stringify` refuses it.
const THE_DEPTH: usize = 64;

/// A method of the `JSON` class.
///
/// `None` means the method is not one of this class's: the runtime then
/// says the value has no such method.
pub(crate) fn call(
    class: &str,
    method: &str,
    _this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("json") {
        return None;
    }
    match method.to_lowercase().as_str() {
        "parse" => Some(parse(arguments, rt, line)),
        "stringify" => Some(stringify(arguments, line)),
        _ => None,
    }
}

/// Maximum input size (bytes) whose Stage-1 `ParserScratch` capacity is retained
/// in thread-local storage, preventing one giant document from pinning heap RAM.
#[cfg(feature = "std")]
const MAX_RETAINED_SCRATCH_INPUT_BYTES: usize = 256 * 1024;

#[cfg(feature = "std")]
std::thread_local! {
    static JSON_CLASS_SCRATCH: core::cell::RefCell<tanukijson::ParserScratch> =
        core::cell::RefCell::new(tanukijson::ParserScratch::new());
}

/// The one text an argument of a method of the class has to be (borrowed zero-copy).
fn the_text_of<'a>(
    arguments: &'a [Value],
    name: &str,
    line: u32,
) -> Result<&'a str, RuntimeFailure> {
    let Some(value) = arguments.first() else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        }));
    };
    match value {
        Value::Text(text) => Ok(text.as_str()),
        other => Err(RuntimeFailure::Error(RuntimeError {
            message: crate::runtime::requires(1, name, TypeName::String, other),
            line,
        })),
    }
}

/// `JSON.Parse(text)`: decode directly from a [`tanukijson::Tape`] into `Map`/`Array`/scalar values.
fn parse(arguments: &[Value], rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let text = the_text_of(arguments, "JSON.Parse", line)?;
    #[cfg(feature = "std")]
    {
        let mut scratch = JSON_CLASS_SCRATCH.with(|cell| cell.take());
        let mut tape = tanukijson::Tape::new();
        let parse_res = tanukijson::parse_tape_into(text, &mut scratch, &mut tape);
        if text.len() <= MAX_RETAINED_SCRATCH_INPUT_BYTES {
            JSON_CLASS_SCRATCH.with(|cell| {
                *cell.borrow_mut() = scratch;
            });
        }
        parse_res.map_err(|error| {
            RuntimeFailure::Error(RuntimeError {
                message: format!("JSON.Parse: {error}"),
                line,
            })
        })?;
        Ok(the_value_of_tape(tape.root(), rt))
    }
    #[cfg(not(feature = "std"))]
    {
        let tape = tanukijson::parse_tape(text).map_err(|error| {
            RuntimeFailure::Error(RuntimeError {
                message: format!("JSON.Parse: {error}"),
                line,
            })
        })?;
        Ok(the_value_of_tape(tape.root(), rt))
    }
}

/// Project one node of a [`tanukijson::Tape`] directly into an AutoHotkey [`Value`].
fn the_value_of_tape(val: tanukijson::TapeValue<'_, '_>, rt: &Runtime) -> Value {
    match val.node() {
        tanukijson::TapeNode::Null => Value::Text("".into()),
        tanukijson::TapeNode::Bool(yes) => Value::Int(yes as i64),
        tanukijson::TapeNode::I64(number) => Value::Int(number),
        tanukijson::TapeNode::U64(number) => match i64::try_from(number) {
            Ok(signed) => Value::Int(signed),
            Err(_) => Value::Float(number as f64),
        },
        tanukijson::TapeNode::F64(number) => Value::Float(number),
        tanukijson::TapeNode::StrBorrowed { .. } | tanukijson::TapeNode::StrOwned { .. } => {
            Value::Text(val.as_str().unwrap_or_default().into())
        }
        tanukijson::TapeNode::Array { count, .. } => {
            let mut values = Vec::with_capacity(count as usize);
            for item in val.array_iter() {
                values.push(the_value_of_tape(item, rt));
            }
            crate::classes::array::of_items(values)
        }
        tanukijson::TapeNode::Object { count, .. } => {
            let map = crate::classes::map::new_empty_with_capacity(count as usize, rt);
            for (name, member) in val.object_iter() {
                let value = the_value_of_tape(member, rt);
                crate::classes::map::insert_owned(&map, Value::Text(name.into()), value);
            }
            map
        }
    }
}

enum IndentSpec<'a> {
    /// Compact (`0`) or space-indented (`1..=255` spaces per level), handled directly by [`tanukijson::JsonWriter`].
    Spaces(u8),
    /// Non-space custom indent string (e.g. `"\t"`, or `""` when an object is passed as indent in `2.0-H`).
    Custom(&'a str),
}

fn parse_indent_spec<'a>(arg: Option<&'a Value>) -> IndentSpec<'a> {
    match arg {
        None | Some(Value::Unset | Value::Skipped) => IndentSpec::Spaces(0),
        Some(Value::Int(n)) => IndentSpec::Spaces((*n).clamp(0, 255) as u8),
        Some(Value::Float(f)) => {
            let n = if f.is_finite() { *f as i64 } else { 0 };
            IndentSpec::Spaces(n.clamp(0, 255) as u8)
        }
        Some(Value::Text(s)) => {
            if s.is_empty() {
                return IndentSpec::Spaces(0);
            }
            let trimmed = s.trim();
            if let Ok(n) = trimmed.parse::<i64>() {
                return IndentSpec::Spaces(n.clamp(0, 255) as u8);
            }
            if let Ok(f) = trimmed.parse::<f64>()
                && f.is_finite()
            {
                return IndentSpec::Spaces((f as i64).clamp(0, 255) as u8);
            }
            if s.len() <= 255 && s.bytes().all(|b| b == b' ') {
                return IndentSpec::Spaces(s.len() as u8);
            }
            IndentSpec::Custom(s)
        }
        Some(Value::Object(_)) => IndentSpec::Custom(""),
        Some(_) => IndentSpec::Spaces(0),
    }
}

/// `JSON.Stringify(object[, indent])`: the JSON text of the value.
fn stringify(arguments: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let Some(value) = arguments.first() else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        }));
    };
    let mut buf = Vec::with_capacity(128);
    match parse_indent_spec(arguments.get(1)) {
        IndentSpec::Spaces(spaces) => {
            let mut writer = tanukijson::JsonWriter::with_indent(&mut buf, spaces);
            write_the_value(&mut writer, value, 0, line)?;
        }
        IndentSpec::Custom(unit) => {
            write_the_value_custom_indent(&mut buf, unit, value, 0, line)?;
        }
    }
    // SAFETY: `JsonWriter` and `write_the_value_custom_indent` only emit valid UTF-8 JSON bytes.
    let out = unsafe { String::from_utf8_unchecked(buf) };
    Ok(Value::Text(out.into()))
}

/// Stream `value` into a [`tanukijson::JsonWriter`].
fn write_the_value(
    writer: &mut tanukijson::JsonWriter<'_>,
    value: &Value,
    depth: usize,
    line: u32,
) -> Result<(), RuntimeFailure> {
    if depth > THE_DEPTH {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: format!("JSON.Stringify: the object nests more than {THE_DEPTH} levels."),
            line,
        }));
    }
    match value {
        Value::Text(text) => {
            writer.value_str(text);
            Ok(())
        }
        Value::Int(number) => {
            writer.value_i64(*number);
            Ok(())
        }
        Value::Float(number) => {
            writer.value_f64(*number);
            Ok(())
        }
        Value::Unset | Value::Skipped => {
            writer.value_null();
            Ok(())
        }
        Value::Object(object) => {
            let borrowed = object.borrow();
            if borrowed.class.eq_ignore_ascii_case("array") {
                drop(borrowed);
                writer.begin_array();
                crate::classes::array::try_for_each_item_preserving_unset(value, |item| {
                    write_the_value(writer, item, depth + 1, line)
                })?;
                writer.end_array();
                return Ok(());
            }
            if borrowed.class.eq_ignore_ascii_case("map") {
                drop(borrowed);
                if let Some(pairs) = crate::classes::map::the_pairs(value) {
                    writer.begin_object();
                    for (key, item) in &pairs {
                        writer.key(&key.to_text());
                        write_the_value(writer, item, depth + 1, line)?;
                    }
                    writer.end_object();
                    return Ok(());
                }
                let borrowed = object.borrow();
                writer.begin_object();
                for (name, property) in &borrowed.properties {
                    writer.key(name);
                    write_the_value(writer, &property.value, depth + 1, line)?;
                }
                writer.end_object();
                return Ok(());
            }
            writer.begin_object();
            for (name, property) in &borrowed.properties {
                writer.key(name);
                write_the_value(writer, &property.value, depth + 1, line)?;
            }
            writer.end_object();
            Ok(())
        }
        other => Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "JSON.Stringify: a value of the type {:?} is not one of the JSON.",
                other.type_name()
            ),
            line,
        })),
    }
}

fn push_indent_line(out: &mut Vec<u8>, unit: &str, level: usize) {
    out.push(b'\n');
    for _ in 0..level {
        out.extend_from_slice(unit.as_bytes());
    }
}

/// Fallback formatter for non-space custom indent strings (e.g. `"\t"`), still delegating
/// all scalar and key escaping/formatting to [`tanukijson::JsonWriter`].
fn write_the_value_custom_indent(
    out: &mut Vec<u8>,
    unit: &str,
    value: &Value,
    depth: usize,
    line: u32,
) -> Result<(), RuntimeFailure> {
    if depth > THE_DEPTH {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: format!("JSON.Stringify: the object nests more than {THE_DEPTH} levels."),
            line,
        }));
    }
    match value {
        Value::Text(text) => {
            tanukijson::JsonWriter::new(out).value_str(text);
            Ok(())
        }
        Value::Int(number) => {
            tanukijson::JsonWriter::new(out).value_i64(*number);
            Ok(())
        }
        Value::Float(number) => {
            tanukijson::JsonWriter::new(out).value_f64(*number);
            Ok(())
        }
        Value::Unset | Value::Skipped => {
            out.extend_from_slice(b"null");
            Ok(())
        }
        Value::Object(object) => {
            let borrowed = object.borrow();
            if borrowed.class.eq_ignore_ascii_case("array") {
                drop(borrowed);
                let mut count = 0usize;
                crate::classes::array::try_for_each_item_preserving_unset(value, |item| {
                    if count == 0 {
                        out.push(b'[');
                    } else {
                        out.push(b',');
                    }
                    count += 1;
                    push_indent_line(out, unit, depth + 1);
                    write_the_value_custom_indent(out, unit, item, depth + 1, line)
                })?;
                if count == 0 {
                    out.extend_from_slice(b"[]");
                } else {
                    push_indent_line(out, unit, depth);
                    out.push(b']');
                }
                return Ok(());
            }
            if borrowed.class.eq_ignore_ascii_case("map") {
                drop(borrowed);
                if let Some(pairs) = crate::classes::map::the_pairs(value) {
                    if pairs.is_empty() {
                        out.extend_from_slice(b"{}");
                        return Ok(());
                    }
                    out.push(b'{');
                    for (index, (key, item)) in pairs.iter().enumerate() {
                        if index > 0 {
                            out.push(b',');
                        }
                        push_indent_line(out, unit, depth + 1);
                        tanukijson::JsonWriter::new(out).value_str(&key.to_text());
                        out.extend_from_slice(b": ");
                        write_the_value_custom_indent(out, unit, item, depth + 1, line)?;
                    }
                    push_indent_line(out, unit, depth);
                    out.push(b'}');
                    return Ok(());
                }
                let borrowed = object.borrow();
                if borrowed.properties.is_empty() {
                    out.extend_from_slice(b"{}");
                    return Ok(());
                }
                out.push(b'{');
                for (index, (name, property)) in borrowed.properties.iter().enumerate() {
                    if index > 0 {
                        out.push(b',');
                    }
                    push_indent_line(out, unit, depth + 1);
                    tanukijson::JsonWriter::new(out).value_str(name);
                    out.extend_from_slice(b": ");
                    write_the_value_custom_indent(out, unit, &property.value, depth + 1, line)?;
                }
                push_indent_line(out, unit, depth);
                out.push(b'}');
                return Ok(());
            }
            if borrowed.properties.is_empty() {
                out.extend_from_slice(b"{}");
                return Ok(());
            }
            out.push(b'{');
            for (index, (name, property)) in borrowed.properties.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                push_indent_line(out, unit, depth + 1);
                tanukijson::JsonWriter::new(out).value_str(name);
                out.extend_from_slice(b": ");
                write_the_value_custom_indent(out, unit, &property.value, depth + 1, line)?;
            }
            push_indent_line(out, unit, depth);
            out.push(b'}');
            Ok(())
        }
        other => Err(RuntimeFailure::Error(RuntimeError {
            message: format!(
                "JSON.Stringify: a value of the type {:?} is not one of the JSON.",
                other.type_name()
            ),
            line,
        })),
    }
}
