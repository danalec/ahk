//! The class of the `ObjByRef` of the AHK_H: an object whose properties are
//! the variables of the script.
//!
//! The page of the fork says that `obj.var` reads the content of the
//! variable and that `obj.var := value` writes it. Measured on the tree of
//! this round, a plain object does neither: a property that holds a
//! reference reads back the `VarRef` itself (the concatenation of it
//! refuses with "Expected a String but got a VarRef."), and a write
//! replaces the property (`Type(o.p)` answers "Integer" and the variable
//! keeps its value). The class of this module is the one that reads and
//! writes through the reference the object holds.
//!
//! The object carries one property per variable, under the name of the
//! variable as the call wrote it, and the lookup is by that spelling.

use crate::runtime::{Runtime, RuntimeFailure, Value};

/// A property of the object, as a read: the content of the variable.
///
/// A name that the object does not hold is not a property of this class:
/// `None` lets the runtime read the property table of the object.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("byrefobject") {
        return None;
    }
    let Value::Object(object) = this else {
        return None;
    };
    let stored = object.borrow().value_of(name)?;
    let Value::Reference(reference) = stored else {
        return None;
    };
    // A variable that has no value reads as the absent value, the way the
    // read of a variable of the script does.
    Some(Ok(rt.read_reference(&reference).unwrap_or(Value::Unset)))
}

/// A property of the object, as a write: the variable takes the value.
pub(crate) fn set_property(
    class: &str,
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("byrefobject") {
        return None;
    }
    let Value::Object(object) = this else {
        return None;
    };
    let stored = object.borrow().value_of(name)?;
    let Value::Reference(reference) = stored else {
        return None;
    };
    rt.write_reference(&Value::Reference(reference), value);
    Some(Ok(()))
}
