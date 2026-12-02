// SPDX-License-Identifier: Apache-2.0
//! The `Module` class of the v2.1.
//!
//! `#Import Name` binds a variable of that name holding a `Module` object:
//! the namespace of the module the runner read from disk. Reading a member
//! of it finds the function or the variable of that name in the module,
//! the way `Name.Func()` and `Name.Var` do when the name is written out.

use alloc::string::ToString;

use crate::runtime::{RuntimeError, RuntimeFailure, Runtime, Value};

/// The object a `Module` makes, when the script makes one by name.
pub(crate) fn construct(
    class: &str,
    arguments: &[Value],
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("module") {
        return None;
    }
    let Some(name) = arguments.first().map(|value| value.to_text().to_string()) else {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        })));
    };
    if name.is_empty() {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        })));
    }
    Some(Ok(the_module_object(&name)))
}

/// The object of the namespace of a module the runner read.
pub(crate) fn the_module_object(name: &str) -> Value {
    let object = crate::classes::object("module");
    if let Value::Object(cell) = &object {
        cell.borrow_mut().put(THE_NAME, Value::Text(name.to_string().into()));
    }
    object
}

/// A member of a `Module`, as a property read: the function or the variable
/// of the module of that name.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("module") {
        return None;
    }
    let Value::Object(object) = this else {
        return None;
    };
    let module = object.borrow().value_of(THE_NAME)?.to_text().to_string();
    rt.the_module_member(&module, name)
        .map(Ok)
}

/// The key of the name of the module held by the object.
const THE_NAME: &str = "\u{1}module name";
