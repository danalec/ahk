// SPDX-License-Identifier: AGPL-3.0-only
//! The `Module` class of the v2.1.
//!
//! `#Import Name` binds a variable of that name holding a `Module` object:
//! the namespace of the module the runner read from disk. Reading a member
//! of it finds the function or the variable of that name in the module,
//! the way `Name.Func()` and `Name.Var` do when the name is written out.

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{RuntimeFailure, Runtime, RuntimeError, Value};

/// The object of the namespace of a module the runner read.
pub(crate) fn the_module_object(name: &str) -> Value {
    let object = crate::classes::object("module");
    if let Value::Object(cell) = &object {
        cell.borrow_mut().put(THE_NAME, Value::Text(name.to_string().into()));
    }
    object
}

/// The names of the members of a `Module` the extensions add.
pub(crate) fn names() -> Vec<&'static str> {
    vec!["__enum", "import"]
}

/// A method of a `Module`, as a call.
///
/// The `Import` of KeySharp v0.0.0.19 loads a module while the script runs
/// and answers its shared object. The enumeration of a module object walks
/// the names the module declares, in name order, without what it imports:
/// one variable takes the name, two take the name and the value under it.
pub(crate) fn call(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("module") {
        return None;
    }
    let Value::Object(object) = this else {
        return None;
    };
    let module = object.borrow().value_of(THE_NAME)?.to_text().to_string();
    match method.to_lowercase().as_str() {
        "import"
            if rt
                .dialect()
                .carries_the_member_of_the_extension("module", "import") =>
        {
            let Some(name) = arguments.first() else {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: "Too few parameters passed to function.".to_string(),
                    line,
                })));
            };
            let name = name.to_text();
            Some(rt.import_the_module(&name, line))
        }
        "__enum"
            if rt
                .dialect()
                .carries_the_member_of_the_extension("module", "__enum") =>
        {
            let names = rt.the_declared_names_of_the_module(&module);
            let mut pairs = Vec::new();
            for name in names {
                let value = rt
                    .the_declared_value_of_the_module(&module, &name)
                    .unwrap_or(Value::Unset);
                pairs.push((Value::Text(name.into()), value));
            }
            Some(Ok(crate::classes::enumerator::make(
                pairs,
                crate::classes::enumerator::Alone::TheKey,
            )))
        }
        _ => None,
    }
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
