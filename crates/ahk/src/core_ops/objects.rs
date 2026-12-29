//! Dialect-neutral runtime object, array, error, COM wrapper, and InputHook primitives.

use alloc::string::String;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

pub const THE_BSTR: i64 = crate::classes::comvalue::THE_BSTR;
pub const THE_DISPATCH: i64 = crate::classes::comvalue::THE_DISPATCH;

pub fn new_object(class: &str) -> Value {
    crate::classes::object(class)
}

pub fn new_object_with(class: &str, properties: Vec<(&str, Value)>) -> Value {
    crate::classes::object_with(class, properties)
}

pub fn construct_class(
    class: &str,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    crate::classes::construct(class, arguments, rt, line)
}

pub fn array_items(array: &Value) -> Vec<Value> {
    crate::classes::array::the_items(array)
}

pub fn construct_error(
    class: &str,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    crate::classes::error::construct(class, arguments, rt, line)
}

pub fn failure_message(failure: RuntimeFailure) -> String {
    crate::builtins::the_message_of(failure)
}

pub fn comvalue_wrap(pointer: u64, kind: i64, flags: i64) -> Value {
    crate::classes::comvalue::the_value(pointer, kind, flags)
}

pub fn comvalue_construct(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    crate::classes::comvalue::construct(arguments, rt, line)
}

pub fn comvalue_number_of(this: &Value) -> Option<i64> {
    crate::classes::comvalue::the_number_of(this)
}

pub fn comvalue_construct_array(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    crate::classes::comvalue::construct_array(arguments, rt, line)
}

pub fn inputhook_construct(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    crate::classes::inputhook::construct(arguments, rt, line)
}

pub fn inputhook_call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    crate::classes::inputhook::call(method, this, arguments, rt, line)
}

pub fn inputhook_property(
    name: &str,
    this: &Value,
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    crate::classes::inputhook::property(name, this, rt, line)
}

pub fn com_obj_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_active(rt, values, line, variant)
}

pub fn com_obj_connect(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_connect(rt, values, line, variant)
}

pub fn com_obj_flags(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_flags(rt, values, line, variant)
}

pub fn com_obj_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_get(rt, values, line, variant)
}

pub fn com_obj_query(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_query(rt, values, line, variant)
}

pub fn com_obj_type(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_type(rt, values, line, variant)
}

pub fn com_obj_value(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::com_obj_value(rt, values, line, variant)
}
