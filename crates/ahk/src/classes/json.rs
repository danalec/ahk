//! The `JSON` class of the AHK_H: `Parse` and `Stringify`.
//!
//! The page of the fork says that `JSON` is a built-in class that can
//! stringify objects and parse a JSON string into a Map or an Array. The
//! name is read as the object of this class (the variable of the extension
//! in `crate::h`), and the two static methods of the page are the methods
//! of it.
//!
//! **The mapping of the values was measured on the release of the v2-H**
//! (the release runs behind the launcher; the headless builds carry no
//! library, so they cannot answer it): the fork's default maps a `null` and
//! a truth value to objects of the class `ComValue` (`JSON.Null`,
//! `JSON.True`, `JSON.False`), refuses a second parameter, a comment and a
//! top-level scalar, and `Stringify` takes an optional indent and refuses
//! anything that is not an object. What the tree answers is the shape of
//! the source of the fork alone: a `null` reads as the empty text, a truth
//! value as 1 or 0, a number as an integer when the text is one and as a
//! float otherwise, a text as itself, an array as an `Array` and an object
//! as a `Map` whose keys are texts. Carrying the measured one asks for the
//! three `ComValue` objects, which the tree makes through the COM of the
//! desktop.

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

/// The one text an argument of a method of the class has to be.
fn the_text_of(
    arguments: &[Value],
    name: &str,
    line: u32,
) -> Result<String, RuntimeFailure> {
    let Some(value) = arguments.first() else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        }));
    };
    match value {
        Value::Text(text) => Ok(text.to_string()),
        other => Err(RuntimeFailure::Error(RuntimeError {
            message: crate::runtime::requires(1, name, TypeName::String, other),
            line,
        })),
    }
}

/// `JSON.Parse(text)`: the Map or the Array of the text.
fn parse(arguments: &[Value], rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let text = the_text_of(arguments, "JSON.Parse", line)?;
    let read = crate::json::read(&text).map_err(|error| {
        RuntimeFailure::Error(RuntimeError {
            message: format!("JSON.Parse: {error}"),
            line,
        })
    })?;
    the_value_of(&read, rt, line)
}

/// The value of a node of the document.
fn the_value_of(
    read: &crate::json::Read,
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    match read {
        crate::json::Read::Null => Ok(Value::Text("".into())),
        crate::json::Read::Bool(yes) => Ok(Value::Int(*yes as i64)),
        crate::json::Read::Number(text) => Ok(match text.parse::<i64>() {
            Ok(number) => Value::Int(number),
            Err(_) => match text.parse::<f64>() {
                Ok(number) => Value::Float(number),
                // A number the tree cannot hold is kept as the text of it.
                Err(_) => Value::Text(text.clone().into()),
            },
        }),
        crate::json::Read::Text(text) => Ok(Value::Text(text.clone().into())),
        crate::json::Read::Array(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(the_value_of(item, rt, line)?);
            }
            crate::classes::array::construct(&values, rt, line)
        }
        crate::json::Read::Object(members) => {
            let mut pairs = Vec::with_capacity(members.len() * 2);
            for (name, member) in members {
                pairs.push(Value::Text(name.clone().into()));
                pairs.push(the_value_of(member, rt, line)?);
            }
            crate::classes::map::construct(&pairs, rt, line)
        }
    }
}

/// `JSON.Stringify(object)`: the JSON text of the object.
fn stringify(arguments: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let Some(value) = arguments.first() else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        }));
    };
    let mut out = String::new();
    write_the_value(&mut out, value, 0, line)?;
    Ok(Value::Text(out.into()))
}

/// Write the value as the JSON text of it.
fn write_the_value(
    out: &mut String,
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
            crate::json::write_text(out, text);
            Ok(())
        }
        Value::Int(number) => {
            out.push_str(&number.to_string());
            Ok(())
        }
        Value::Float(number) => {
            out.push_str(&number.to_string());
            Ok(())
        }
        Value::Unset => {
            out.push_str("null");
            Ok(())
        }
        Value::Object(object) => {
            let class = object.borrow().class.clone();
            if class.eq_ignore_ascii_case("array") {
                out.push('[');
                let items = crate::classes::array::the_items(value);
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    write_the_value(out, item, depth + 1, line)?;
                }
                out.push(']');
                return Ok(());
            }
            if class.eq_ignore_ascii_case("map")
                && let Some(pairs) = crate::classes::map::the_pairs(value)
            {
                out.push('{');
                for (index, (key, item)) in pairs.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    crate::json::write_text(out, &key.to_text());
                    out.push(':');
                    write_the_value(out, item, depth + 1, line)?;
                }
                out.push('}');
                return Ok(());
            }
            // A plain object: the properties it owns, in the order of the
            // table of the names.
            let members: Vec<(String, Value)> = {
                let borrowed = object.borrow();
                borrowed
                    .properties
                    .iter()
                    .map(|(key, property)| (key.clone(), property.value.clone()))
                    .collect()
            };
            out.push('{');
            for (index, (name, item)) in members.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                crate::json::write_text(out, name);
                out.push(':');
                write_the_value(out, item, depth + 1, line)?;
            }
            out.push('}');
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
