//! The `ComValue` and the `ComObject` classes.
//!
//! The shape of them is the one of the v2.0.33, read in its source
//! (`source/script_com.cpp` of the reference tree):
//!
//! * `ComValue(vt, value [, flags])` makes a value of the COM: the first
//!   argument is the kind of it -- the `VARTYPE` -- and the second one is
//!   the value;
//! * `ComObject.Call(class [, iid])` makes the object of a class of the
//!   machine: the class is a `ProgID` or the text of a `CLSID`, and the
//!   interface is the text of an `IID`;
//! * the property `Ptr` of a value is the number of it -- the address of
//!   the object, or the value of the `VARIANT`.
//!
//! The COM is a thing of Windows: the desktop is the one that makes the
//! object, and a desktop that has no COM says what it does not have.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::classes::object_with;
use crate::desktop::{ComValue as TheValue, MemberWhat};
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, TypeName, Value, put};

/// The name of the constructor of the class, the way v2 spells it.
const CONSTRUCTOR: &str = "ComValue.Call";

/// The property that holds the state of the value.
const STATE: &str = "com value";

/// The class of the state of the value.
const STATE_CLASS: &str = "com-value";

/// The kind of a value that is nothing.
pub(crate) const THE_EMPTY: i64 = 0;
/// The kind of a 32-bit signed integer.
pub(crate) const THE_I4: i64 = 3;
/// The kind of a 64-bit floating-point number.
pub(crate) const THE_R8: i64 = 5;
/// The kind of a value that is a wide text.
pub(crate) const THE_BSTR: i64 = 8;
/// The kind of a value that is an object that knows dispatch.
pub(crate) const THE_DISPATCH: i64 = 9;
/// The kind of a `VARIANT`.
pub(crate) const THE_VARIANT: i64 = 12;
/// The kind of a value that is an object that does not know dispatch.
pub(crate) const THE_UNKNOWN: i64 = 13;
/// The kind of a 64-bit signed integer.
pub(crate) const THE_I8: i64 = 20;
/// The `VT_ARRAY` flag for COM safe arrays (`ComObjArray`).
pub(crate) const THE_ARRAY: i64 = 0x2000;
/// The `VT_BYREF` flag for COM typed references (`ComValueRef`).
pub(crate) const THE_BYREF: i64 = 0x4000;
/// `F_OWNVALUE` flag set on owned `ComObjArray` instances in official AutoHotkey.
pub(crate) const F_OWNVALUE: i64 = 1;

/// The value of the COM that the class `ComValue` makes.
pub(crate) fn construct(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let kind = the_kind_of(arguments, CONSTRUCTOR, line)?;
    let flags = arguments
        .get(2)
        .and_then(|v| v.to_number())
        .map(|n| n as i64)
        .unwrap_or(0);
    if kind & THE_BYREF != 0 {
        let pointer = arguments
            .get(1)
            .and_then(|v| v.to_number())
            .map(|n| n as i64 as u64)
            .unwrap_or(0);
        return Ok(the_value(pointer, kind, flags));
    }
    let number = rt
        .desktop()
        .com_value_is_made(kind, the_value_of(kind, arguments.get(1)))
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(the_value(number.pointer, kind, flags))
}

/// Construct a `ComValueRef(VarType, Ptr [, Flags])`.
pub(crate) fn construct_ref(
    arguments: &[Value],
    _rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let vt = the_kind_of(arguments, "ComValueRef.Call", line)?;
    let kind = vt | THE_BYREF;
    let pointer = arguments
        .get(1)
        .and_then(|v| v.to_number())
        .map(|n| n as i64 as u64)
        .unwrap_or(0);
    let flags = arguments
        .get(2)
        .and_then(|v| v.to_number())
        .map(|n| n as i64)
        .unwrap_or(0);
    Ok(the_value(pointer, kind, flags))
}

/// The object of a class of the machine, that the class `ComObject` makes.
pub(crate) fn construct_the_object(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let class = match arguments.first() {
        Some(class) => class.to_text(),
        None => String::new(),
    };
    let interface = arguments.get(1).map(|interface| interface.to_text());
    let object = rt
        .desktop()
        .com_object_of_the_class(&class, interface.as_deref())
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let val = the_value(object.pointer, object.kind, 0);
    // Measured on v2.0.33: `ComObject(ProgID)` (without an IID) wraps an
    // `IDispatch` object (`VT_DISPATCH`) whose `.Ptr` lookup delegates to COM
    // `IDispatch` rather than `ComValue.Prototype.Ptr`.
    if interface.is_none() && object.kind == THE_DISPATCH && object.pointer != 0 {
        the_state_is_written(&val, "is_com_object", 1);
    }
    Ok(val)
}

/// The kind of the value, the first argument of the call.
///
/// The number is the `VARTYPE` of v2, and a value that is not a number
/// is the refusal of v2: "Parameter #1 of ComValue.Call requires a
/// Number, but received a ...".
fn the_kind_of(arguments: &[Value], who: &str, line: u32) -> Result<i64, RuntimeFailure> {
    match arguments.first() {
        Some(Value::Int(number)) => Ok(*number),
        Some(Value::Float(number)) => Ok(*number as i64),
        Some(other) => Err(RuntimeFailure::Error(RuntimeError {
            message: crate::runtime::requires(1, who, TypeName::Number, other),
            line,
        })),
        None => Err(RuntimeFailure::Error(RuntimeError {
            message: format!("{who} wants the kind of the value."),
            line,
        })),
    }
}

/// The value of the script, in the shape the desktop understands.
///
/// The shape of the value follows the kind of it: a text is a text, a
/// number is a number, and a pointer is a pointer.
fn the_value_of(kind: i64, value: Option<&Value>) -> TheValue {
    let Some(value) = value else {
        return TheValue::Number(0.0);
    };
    match kind {
        THE_BSTR => TheValue::Text(value.to_text()),
        THE_DISPATCH | THE_UNKNOWN => TheValue::Pointer(value.to_number().unwrap_or(0.0) as u64),
        _ => match value {
            Value::Text(text) => TheValue::Text(text.clone().into_string()),
            other => TheValue::Number(other.to_number().unwrap_or(0.0)),
        },
    }
}

/// The object of the COM that the script carries.
///
/// The state of the value -- its kind and its number -- is in a hidden
/// property, and the property `Ptr` of v2 is the reading of it.
pub(crate) fn the_value(pointer: u64, kind: i64, flags: i64) -> Value {
    let state = object_with(
        STATE_CLASS,
        vec![
            ("kind", Value::Int(kind)),
            ("pointer", Value::Int(pointer as i64)),
            ("flags", Value::Int(flags)),
        ],
    );
    let class = if kind & THE_BYREF != 0 {
        "comvalueref"
    } else {
        "comvalue"
    };
    object_with(class, vec![(STATE, state)])
}

/// The state of the value of the COM, if the script carries one.
fn the_state_of(this: &Value) -> Option<crate::runtime::Object> {
    let Value::Object(object) = this else {
        return None;
    };
    let state = object.borrow().value_of(STATE)?;
    let Value::Object(state) = state else {
        return None;
    };
    Some(state.borrow().clone())
}

/// A number of a value of the COM.
fn the_number_of_state(state: &crate::runtime::Object, name: &str) -> Option<i64> {
    state
        .value_of(name)
        .map(|value| value.to_number().unwrap_or(0.0) as i64)
}

/// Truthiness of a `ComValue` under AHK_H v2 (`h2`):
/// `VT_EMPTY` (0) and `VT_NULL` (1) are false, `VT_BOOL` (11) is true iff its
/// value is non-zero, and all other `ComValue` objects are true.
/// Returns `None` when `value` is not a `ComValue`.
pub(crate) fn the_truth_of_a_com_value(value: &Value) -> Option<bool> {
    let state = the_state_of(value)?;
    let kind = the_number_of_state(&state, "kind")?;
    let pointer = the_number_of_state(&state, "pointer").unwrap_or(0);
    Some(match kind {
        THE_EMPTY | 1 => false,
        11 => pointer != 0,
        _ => true,
    })
}

/// The number of the value of the COM, if the script carries one.
pub(crate) fn the_number_of(this: &Value) -> Option<i64> {
    the_number_of_state(&the_state_of(this)?, "pointer")
}

/// The kind of the value of the COM, if the script carries one.
pub(crate) fn the_kind_of_the_value(this: &Value) -> Option<i64> {
    the_number_of_state(&the_state_of(this)?, "kind")
}

/// The flags of the value of the COM, if the script carries one.
pub(crate) fn the_flags_of_the_value(this: &Value) -> Option<i64> {
    the_number_of_state(&the_state_of(this)?, "flags")
}

/// A number of the state of the value is written.
fn the_state_is_written(this: &Value, name: &str, number: i64) {
    let Value::Object(object) = this else {
        return;
    };
    let Some(Value::Object(state)) = object.borrow().value_of(STATE) else {
        return;
    };
    let mut state = state.borrow_mut();
    put(&mut state.properties, name, Value::Int(number));
}

/// The number of the value of the COM is written.
pub(crate) fn the_number_is_written(this: &Value, number: i64) {
    the_state_is_written(this, "pointer", number);
}

/// Whether `this` is a `ComObject` (`VT_DISPATCH` wrapper created via `ComObject(ProgID)`),
/// whose property accesses delegate to COM `IDispatch` rather than `ComValue.Prototype.Ptr`.
pub(crate) fn is_dispatch_com_object(this: &Value) -> bool {
    the_state_of(this)
        .and_then(|state| the_number_of_state(&state, "is_com_object"))
        .unwrap_or(0)
        != 0
}

/// The flags of the value of the COM are written.
pub(crate) fn the_flags_are_written(this: &Value, flags: i64) {
    the_state_is_written(this, "flags", flags);
}

/// The property `Ptr` of a value of the COM.
///
/// The v2 reads it as the number of the value -- the address of the
/// object, or the value of the `VARIANT` -- and only when the kind of
/// the value is one of those.
pub(crate) fn property(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if name.to_lowercase() == "ptr" && !is_dispatch_com_object(this) {
        let kind = the_kind_of_the_value(this);
        let number = the_number_of(this);
        return Some(match (kind, number) {
            (Some(kind), Some(number))
                if kind == THE_DISPATCH
                    || kind == THE_UNKNOWN
                    || kind == THE_EMPTY
                    || kind & 0x6000 != 0 =>
            {
                Ok(Value::Int(number))
            }
            _ => Err(RuntimeFailure::Detailed(
                RuntimeError {
                    message: "Invalid usage.".into(),
                    line,
                },
                crate::runtime::Detail {
                    what: "ComValue.Prototype.Ptr.Get".into(),
                    extra: String::new(),
                },
            )),
        });
    }
    // The member of the object: the machine answers.
    let object = the_object_of(this)?;
    let is_v1 = rt.dialect().policy().runtime.com_legacy_v1_dispatch;
    let answer = rt
        .desktop()
        .com_member(&object, MemberWhat::Get, name, &[])
        .map_err(|reason| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        });
    Some(answer.map(|a| the_value_of_answer_in(a, is_v1)))
}

/// Read a parameterized COM property (`obj.Item[key]`).
pub(crate) fn property_with_params(
    name: &str,
    params: &[Value],
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let object = the_object_of(this)?;
    let is_v1 = rt.dialect().policy().runtime.com_legacy_v1_dispatch;
    let args: Vec<TheValue> = params
        .iter()
        .enumerate()
        .map(|(idx, p)| the_com_value_of_arg(p, idx, rt))
        .collect();
    let answer = rt
        .desktop()
        .com_member(&object, MemberWhat::Get, name, &args)
        .map_err(|reason| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        });
    Some(answer.map(|a| the_value_of_answer_in(a, is_v1)))
}

/// Write a parameterized COM property (`obj.Item[key] := val`).
pub(crate) fn set_property_with_params(
    name: &str,
    params: &[Value],
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let object = the_object_of(this)?;
    let mut args: Vec<TheValue> = Vec::with_capacity(params.len() + 1);
    for (idx, p) in params.iter().enumerate() {
        args.push(the_com_value_of_arg(p, idx, rt));
    }
    args.push(the_com_value_of_arg(&value, params.len(), rt));
    let answer = rt
        .desktop()
        .com_member(&object, MemberWhat::Set, name, &args)
        .map(|_| ());
    Some(answer.map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    }))
}

/// The write of the property `Ptr` of a value of the COM.
///
/// The v2 takes a number in the place of the address of an object, and
/// refuses the rest.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if name.to_lowercase() == "ptr" {
        let kind = the_kind_of_the_value(this).unwrap_or(THE_EMPTY);
        if kind != THE_DISPATCH && kind != THE_UNKNOWN {
            return Some(Err(RuntimeFailure::Error(RuntimeError {
                message: "Invalid usage.".into(),
                line,
            })));
        }
        the_number_is_written(this, value.to_number().unwrap_or(0.0) as i64);
        return Some(Ok(()));
    }
    // The member of the object: the machine writes it.
    let object = the_object_of(this)?;
    let val = the_com_value_of_arg(&value, 0, rt);
    let answer = rt
        .desktop()
        .com_member(&object, MemberWhat::Set, name, &[val])
        .map(|_| ());
    Some(answer.map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    }))
}

/// The call of a method of the object of the COM.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let object = the_object_of(this)?;
    if method.eq_ignore_ascii_case("__enum") {
        match rt.desktop().com_enum_items(&object) {
            Ok(Some(items)) => return Some(Ok(enumerator_from_com_items(items))),
            Ok(None) => {}
            Err(reason) => {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: reason,
                    line,
                })));
            }
        }
    }
    let is_v1 = rt.dialect().policy().runtime.com_legacy_v1_dispatch;
    let values: Vec<TheValue> = arguments
        .iter()
        .enumerate()
        .map(|(idx, v)| the_com_value_of_arg(v, idx, rt))
        .collect();
    let answer = rt
        .desktop()
        .com_member(&object, MemberWhat::Call, method, &values);
    Some(answer.map(|a| the_value_of_answer_in(a, is_v1)).map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    }))
}

/// Read the indexed item (`obj[key]`) of a COM object.
///
/// Measured on official interpreters:
/// - In AutoHotkey v2.0.33, `obj[key]` invokes `DISPID_VALUE` (`""`).
/// - In AutoHotkey v1.1.37.02, `obj[key]` looks up the named member `key`
///   (`d["Count"] == 1`, `d["a"]` raises `0x80020006 - Unknown name.`).
pub(crate) fn item(
    key: &Value,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let object = the_object_of(this)?;
    let is_v1 = rt.dialect().policy().runtime.com_legacy_v1_dispatch;
    let answer = if is_v1 {
        let member = key.to_text_in(rt);
        rt.desktop().com_member(&object, MemberWhat::Get, &member, &[])
    } else {
        let args = [the_com_value_of_arg(key, 0, rt)];
        rt.desktop().com_member(&object, MemberWhat::Get, "", &args)
    };
    Some(answer.map(|a| the_value_of_answer_in(a, is_v1)).map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    }))
}

/// Write the indexed item (`obj[key] := val`) of a COM object.
///
/// Measured on official interpreters:
/// - In AutoHotkey v2.0.33, `obj[key] := val` invokes `DISPID_VALUE` (`""`).
/// - In AutoHotkey v1.1.37.02, `obj[key] := val` writes the named member `key`
///   (`d["b"] := 2` raises `0x80020006 - Unknown name.`).
pub(crate) fn set_item(
    key: &Value,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let object = the_object_of(this)?;
    let answer = if rt.dialect().policy().runtime.com_legacy_v1_dispatch {
        let member = key.to_text_in(rt);
        let args = [the_com_value_of_arg(&value, 0, rt)];
        rt.desktop()
            .com_member(&object, MemberWhat::Set, &member, &args)
            .map(|_| ())
    } else {
        let args = [
            the_com_value_of_arg(key, 0, rt),
            the_com_value_of_arg(&value, 1, rt),
        ];
        rt.desktop()
            .com_member(&object, MemberWhat::Set, "", &args)
            .map(|_| ())
    };
    Some(answer.map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    }))
}

/// The object of the machine that the script carries, if it carries one.
///
/// Only a value whose kind is a real object of the COM -- a dispatch or
/// an unknown, possibly by reference -- is dereferenced. A value of
/// another kind (the `ComValue(1, 2)`) is not an object: its pointer is
/// a number of the VARIANT, and reading a member of it is a property
/// that is not there, not a dereference of the number.
pub(crate) fn the_object_of(this: &Value) -> Option<crate::desktop::ComObject> {
    let pointer = the_number_of(this)? as u64;
    let kind = the_kind_of_the_value(this)?;
    let base = kind & 0x0FFF;
    if base != THE_DISPATCH && base != THE_UNKNOWN {
        return None;
    }
    Some(crate::desktop::ComObject { pointer, kind })
}

/// The value of the script, in the shape the desktop takes.
pub(crate) fn the_com_value_of(value: &Value) -> TheValue {
    match value {
        Value::Text(text) => TheValue::Text(text.clone().into()),
        Value::Object(object)
            if matches!(
                object.borrow().class.as_str(),
                "comvalue" | "comobjarray" | "comvalueref"
            ) =>
        {
            TheValue::Pointer(the_number_of(value).unwrap_or(0) as u64)
        }
        other => TheValue::Number(other.to_number().unwrap_or(0.0)),
    }
}

/// Returns `true` when `text` is a canonical v1 numeric representation whose
/// unquoted value should marshal to COM `VT_I4`/`VT_R8` rather than `VT_BSTR`.
fn is_canonical_v1_com_number(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    // Preserve zero-padded decimal strings such as `"007"` as text while
    // converting standard integers (`0`, `1`, `-42`), hex (`0x10`), and floats (`0.5`).
    if unsigned.starts_with('0')
        && unsigned.len() > 1
        && !unsigned.starts_with("0x")
        && !unsigned.starts_with("0X")
        && !unsigned.starts_with("0.")
    {
        return false;
    }
    crate::core_ops::parsing::the_number_of_a_text(trimmed).is_some()
}

/// Marshal a COM argument or value, coercing unquoted v1 numeric strings
/// (such as `wb.Worksheets(1)`) into COM numbers.
pub(crate) fn the_com_value_of_arg(value: &Value, index: usize, rt: &Runtime) -> TheValue {
    let quoted = *rt.com_quoted_args.get(index).unwrap_or(&false);
    if rt.dialect().policy().runtime.com_legacy_v1_dispatch
        && !quoted
        && let Value::Text(text) = value
        && is_canonical_v1_com_number(text)
        && let Some(parsed) = crate::core_ops::parsing::the_number_of_a_text(text)
    {
        return match parsed {
            Value::Int(n) => TheValue::Number(n as f64),
            Value::Float(f) => TheValue::Number(f),
            _ => the_com_value_of(value),
        };
    }
    the_com_value_of(value)
}

/// Infer the COM `VARTYPE` of a script `Value` for elements of a `VT_VARIANT` safe array.
fn the_vartype_of_value(value: &Value) -> i64 {
    match value {
        Value::Int(n) => {
            if *n >= i32::MIN as i64 && *n <= i32::MAX as i64 {
                THE_I4
            } else {
                THE_I8
            }
        }
        Value::Float(_) => THE_R8,
        Value::Text(_) => THE_BSTR,
        Value::Object(_) => the_kind_of_the_value(value).unwrap_or(THE_DISPATCH),
        _ => THE_EMPTY,
    }
}

/// Infer the COM `VARTYPE` of a `ComAnswer` element.
fn the_vartype_of_answer(answer: &crate::desktop::ComAnswer) -> i64 {
    match answer {
        crate::desktop::ComAnswer::Empty => THE_EMPTY,
        crate::desktop::ComAnswer::Bool(_) => 11,
        crate::desktop::ComAnswer::Number(number) => {
            if *number == crate::math::trunc(*number)
                && *number >= i32::MIN as f64
                && *number <= i32::MAX as f64
            {
                THE_I4
            } else {
                THE_R8
            }
        }
        crate::desktop::ComAnswer::Text(_) => THE_BSTR,
        crate::desktop::ComAnswer::Object { kind, .. } => *kind,
        crate::desktop::ComAnswer::Array { kind, .. } => *kind,
    }
}

/// Build a `ComObjArray` object carrying its COM header (`kind`, `pointer`, `flags`),
/// dimension bounds `(lbound, count)`, element values, and per-element `VARTYPE`s.
pub(crate) fn the_array(
    kind: i64,
    pointer: u64,
    flags: i64,
    dims: &[(i64, usize)],
    items: Vec<Value>,
    vts: Vec<i64>,
) -> Value {
    let full_kind = if kind & THE_ARRAY != 0 {
        kind
    } else {
        THE_ARRAY | (kind & 0x0FFF)
    };
    let mut flat_dims = Vec::with_capacity(dims.len() * 2);
    for &(lbound, count) in dims {
        flat_dims.push(Value::Int(lbound));
        flat_dims.push(Value::Int(count as i64));
    }
    let flat_vts: Vec<Value> = vts.into_iter().map(Value::Int).collect();
    let state = object_with(
        STATE_CLASS,
        vec![
            ("kind", Value::Int(full_kind)),
            ("pointer", Value::Int(pointer as i64)),
            ("flags", Value::Int(flags)),
            ("dims", Value::List(flat_dims)),
            ("items", Value::List(items)),
            ("vts", Value::List(flat_vts)),
        ],
    );
    object_with("comobjarray", vec![(STATE, state)])
}

/// Construct a `ComObjArray(VarType, Count1 [, Count2, ..., Count8])`.
pub(crate) fn construct_array(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let vt = match arguments.first() {
        Some(Value::Int(n)) => *n,
        Some(Value::Float(n)) => *n as i64,
        Some(other) => {
            if let Ok(n) = other.to_number_strict() {
                n as i64
            } else {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: crate::runtime::requires(
                            1,
                            "ComObjArray.Call",
                            TypeName::Number,
                            other,
                        ),
                        line,
                    },
                    crate::runtime::Detail {
                        what: "ComObjArray.Call".into(),
                        extra: other.to_text(),
                    },
                ));
            }
        }
        None => {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Too few parameters passed to function.".into(),
                line,
            }));
        }
    };
    if arguments.len() < 2 {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line,
        }));
    }
    let mut dims = Vec::with_capacity(arguments.len() - 1);
    let mut total: usize = 1;
    for (i, arg) in arguments.iter().skip(1).enumerate() {
        let param_no = i + 2;
        let count_i64 = match arg {
            Value::Int(n) => *n,
            Value::Float(n) => *n as i64,
            other => match other.to_number_strict() {
                Ok(n) => n as i64,
                Err(_) => {
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: crate::runtime::requires(
                                param_no,
                                "ComObjArray.Call",
                                TypeName::Number,
                                other,
                            ),
                            line,
                        },
                        crate::runtime::Detail {
                            what: "ComObjArray.Call".into(),
                            extra: other.to_text(),
                        },
                    ));
                }
            },
        };
        if count_i64 < 0 {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: crate::runtime::invalid_parameter(param_no, "ComObjArray.Call"),
                line,
            }));
        }
        let count = count_i64 as usize;
        dims.push((0i64, count));
        total = total.checked_mul(count).ok_or_else(|| {
            RuntimeFailure::Error(RuntimeError {
                message: "Out of memory.".into(),
                line,
            })
        })?;
    }
    const MAX_COM_ARRAY_ELEMENTS: usize = 16 * 1024 * 1024;
    if total > MAX_COM_ARRAY_ELEMENTS {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Out of memory.".into(),
            line,
        }));
    }
    let elem_vt = vt & 0x0FFF;
    let full_kind = THE_ARRAY | elem_vt;
    let pointer = rt
        .desktop()
        .com_value_is_made(
            full_kind,
            TheValue::Number(dims.first().map(|(_, c)| *c as f64).unwrap_or(0.0)),
        )
        .map(|obj| obj.pointer)
        .unwrap_or(0);
    let (default_val, default_vt) = match elem_vt {
        THE_VARIANT => (Value::Text("".into()), THE_EMPTY),
        THE_BSTR => (Value::Text("".into()), THE_BSTR),
        THE_R8 | 4 => (Value::Float(0.0), elem_vt),
        _ => (Value::Int(0), elem_vt),
    };
    let mut items = Vec::new();
    let mut vts = Vec::new();
    if items.try_reserve_exact(total).is_err() || vts.try_reserve_exact(total).is_err() {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Out of memory.".into(),
            line,
        }));
    }
    items.resize(total, default_val);
    vts.resize(total, default_vt);
    Ok(the_array(full_kind, pointer, F_OWNVALUE, &dims, items, vts))
}

/// Read the dimension table `[(lbound, count)]` of a `ComObjArray`.
fn array_dims(state: &crate::runtime::Object) -> Vec<(i64, usize)> {
    let Some(Value::List(flat)) = state.value_of("dims") else {
        return Vec::new();
    };
    let mut dims = Vec::with_capacity(flat.len() / 2);
    let mut i = 0;
    while i + 1 < flat.len() {
        let lbound = flat[i].to_number().unwrap_or(0.0) as i64;
        let count = (flat[i + 1].to_number().unwrap_or(0.0) as i64).max(0) as usize;
        dims.push((lbound, count));
        i += 2;
    }
    dims
}

/// Resolve 1..=N indices against a `ComObjArray`'s dimension table into a flat offset.
fn array_offset(
    dims: &[(i64, usize)],
    keys: &[Value],
    line: u32,
) -> Result<usize, RuntimeFailure> {
    if keys.len() != dims.len() {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: if keys.len() < dims.len() {
                "Too few parameters passed to function.".into()
            } else {
                "Too many parameters passed to function.".into()
            },
            line,
        }));
    }
    let mut offset: usize = 0;
    for (key, &(lbound, count)) in keys.iter().zip(dims.iter()) {
        let idx = match key.to_number_strict() {
            Ok(n) => n as i64,
            Err(_) => {
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: "Invalid index.".into(),
                    line,
                }));
            }
        };
        let rel = idx.checked_sub(lbound).unwrap_or(-1);
        if rel < 0 || (rel as usize) >= count {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Invalid index.".into(),
                line,
            }));
        }
        offset = offset * count + (rel as usize);
    }
    Ok(offset)
}

/// Read an indexed element (`arr[i]` or `arr[i, j, ...]`) of a `ComObjArray`.
pub(crate) fn array_item(
    keys: &[Value],
    this: &Value,
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let state = the_state_of(this)?;
    let dims = array_dims(&state);
    let offset = match array_offset(&dims, keys, line) {
        Ok(offset) => offset,
        Err(failure) => return Some(Err(failure)),
    };
    let Some(Value::List(items)) = state.value_of("items") else {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid index.".into(),
            line,
        })));
    };
    match items.get(offset) {
        Some(value) => Some(Ok(value.clone())),
        None => Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid index.".into(),
            line,
        }))),
    }
}

/// Write an indexed element (`arr[i] := val` or `arr[i, j, ...] := val`) of a `ComObjArray`.
pub(crate) fn set_array_item(
    keys: &[Value],
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let Value::Object(object) = this else {
        return None;
    };
    let Some(Value::Object(state_cell)) = object.borrow().value_of(STATE) else {
        return None;
    };
    let mut state = state_cell.borrow_mut();
    let dims = array_dims(&state);
    let offset = match array_offset(&dims, keys, line) {
        Ok(offset) => offset,
        Err(failure) => return Some(Err(failure)),
    };
    let elem_vt = the_number_of_state(&state, "kind").unwrap_or(THE_ARRAY | THE_VARIANT) & 0x0FFF;
    let value_quoted = *rt.com_quoted_args.get(keys.len()).unwrap_or(&false);
    let new_vt = if elem_vt == THE_VARIANT {
        if rt.dialect().policy().runtime.com_legacy_v1_dispatch
            && !value_quoted
            && let Value::Text(text) = &value
            && is_canonical_v1_com_number(text)
            && let Some(parsed) = crate::core_ops::parsing::the_number_of_a_text(text)
        {
            the_vartype_of_value(&parsed)
        } else {
            the_vartype_of_value(&value)
        }
    } else {
        elem_vt
    };
    if let Some(prop) = state.properties.get_mut("items")
        && let Value::List(items) = &mut prop.value
        && let Some(slot) = items.get_mut(offset)
    {
        *slot = value;
    } else {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid index.".into(),
            line,
        })));
    }
    if let Some(prop) = state.properties.get_mut("vts")
        && let Value::List(vts) = &mut prop.value
        && let Some(slot) = vts.get_mut(offset)
    {
        *slot = Value::Int(new_vt);
    }
    Some(Ok(()))
}

/// Method calls on a `ComObjArray` (`MinIndex`, `MaxIndex`, `Clone`, `__Enum`).
pub(crate) fn call_array(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let state = the_state_of(this)?;
    match method.to_lowercase().as_str() {
        "minindex" | "maxindex" => {
            let dims = array_dims(&state);
            let dim_no = match arguments.first() {
                None => 1i64,
                Some(v) => match v.to_number_strict() {
                    Ok(n) => n as i64,
                    Err(_) => {
                        return Some(Err(RuntimeFailure::Error(RuntimeError {
                            message: "Invalid index.".into(),
                            line,
                        })));
                    }
                },
            };
            if dim_no < 1 || (dim_no as usize) > dims.len() {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: "Invalid index.".into(),
                    line,
                })));
            }
            let (lbound, count) = dims[(dim_no - 1) as usize];
            let answer = if method.eq_ignore_ascii_case("minindex") {
                lbound
            } else {
                lbound + (count as i64) - 1
            };
            Some(Ok(Value::Int(answer)))
        }
        "clone" => {
            let dims = array_dims(&state);
            let kind = the_number_of_state(&state, "kind").unwrap_or(THE_ARRAY | THE_VARIANT);
            let flags = the_number_of_state(&state, "flags").unwrap_or(F_OWNVALUE);
            let items = match state.value_of("items") {
                Some(Value::List(list)) => list,
                _ => Vec::new(),
            };
            let vts = match state.value_of("vts") {
                Some(Value::List(list)) => list
                    .into_iter()
                    .map(|v| v.to_number().unwrap_or(0.0) as i64)
                    .collect(),
                _ => Vec::new(),
            };
            Some(Ok(the_array(kind, 0, flags, &dims, items, vts)))
        }
        "__enum" => {
            if !rt.dialect().policy().runtime.com_legacy_v1_dispatch && array_dims(&state).len() > 1 {
                // Measured on v2.0.33: enumerating a multi-dimensional `ComObjArray`
                // raises `OSError: (0x80004001) Not implemented`.
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: "(0x80004001) Not implemented".into(),
                    line,
                })));
            }
            let items = match state.value_of("items") {
                Some(Value::List(list)) => list,
                _ => Vec::new(),
            };
            let max_params = arguments
                .first()
                .and_then(|v| v.to_number())
                .map(|n| (n as i64).max(0))
                .unwrap_or(0);
            if !rt.dialect().policy().runtime.com_legacy_v1_dispatch {
                // Measured on v2.0.33: `for v in arr` yields values and
                // `for k, v in arr` yields `(index, value)` starting from LBound.
                let lbound = array_dims(&state).first().map(|(lb, _)| *lb).unwrap_or(0);
                let pairs: Vec<(Value, Value)> = items
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| (Value::Int(lbound + i as i64), item))
                    .collect();
                return Some(Ok(crate::classes::enumerator::with_max_params(
                    crate::classes::enumerator::make(
                        pairs,
                        crate::classes::enumerator::Alone::TheValue,
                    ),
                    max_params,
                )));
            }
            let elem_vt =
                the_number_of_state(&state, "kind").unwrap_or(THE_ARRAY | THE_VARIANT) & 0x0FFF;
            let vts = match state.value_of("vts") {
                Some(Value::List(list)) => list,
                _ => Vec::new(),
            };
            let pairs: Vec<(Value, Value)> = items
                .into_iter()
                .enumerate()
                .map(|(i, item)| {
                    let vt = vts
                        .get(i)
                        .map(|v| v.to_number().unwrap_or(0.0) as i64)
                        .unwrap_or_else(|| {
                            if elem_vt == THE_VARIANT {
                                the_vartype_of_value(&item)
                            } else {
                                elem_vt
                            }
                        });
                    (item, Value::Int(vt))
                })
                .collect();
            Some(Ok(crate::classes::enumerator::make(
                pairs,
                crate::classes::enumerator::Alone::TheKey,
            )))
        }
        _ => None,
    }
}

/// Map the base `VARTYPE` of a `ComValueRef` (`VT_BYREF`) to a `NativeType`.
fn byref_number_kind(vt: i64) -> Option<crate::dll::NativeType> {
    use crate::dll::NativeType;
    match vt & 0x0FFF {
        2 | 11 => Some(NativeType::Short),
        3 | 22 => Some(NativeType::Int),
        4 => Some(NativeType::Float),
        5 => Some(NativeType::Double),
        9 | 13 => Some(NativeType::Ptr),
        16 => Some(NativeType::Char),
        17 => Some(NativeType::UChar),
        18 => Some(NativeType::UShort),
        19 | 23 => Some(NativeType::UInt),
        20 => Some(NativeType::Int64),
        21 => Some(NativeType::UInt64),
        _ => None,
    }
}

/// Read the pointed-to value of a `ComValueRef` (`ref[]` / `ref.__Value`).
pub(crate) fn ref_read(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let pointer = the_number_of(this).unwrap_or(0);
    let vt = the_kind_of_the_value(this).unwrap_or(THE_EMPTY);
    let Some(kind) = byref_number_kind(vt) else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid usage.".into(),
            line,
        }));
    };
    if let Some(res) = crate::classes::buffer::read_number_at_address(pointer, 0, kind, line) {
        return res;
    }
    crate::classes::buffer::read_number_in_the_process(rt, pointer, 0, kind, line)
}

/// Write through a `ComValueRef` (`ref[] := v` / `ref.__Value := v`).
pub(crate) fn ref_write(
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let pointer = the_number_of(this).unwrap_or(0);
    let vt = the_kind_of_the_value(this).unwrap_or(THE_EMPTY);
    let Some(kind) = byref_number_kind(vt) else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid usage.".into(),
            line,
        }));
    };
    if let Some((owner, offset)) = crate::classes::buffer::the_buffer_at(pointer, line) {
        crate::classes::buffer::write_numbers(&owner, offset, &[(kind, value)], line)?;
        return Ok(());
    }
    let mut bytes = [0u8; 8];
    let len = crate::classes::buffer::number_bytes_into(&value, kind, &mut bytes);
    if rt.desktop().the_memory_is_written(pointer as u64, &bytes[..len]) {
        return Ok(());
    }
    Err(RuntimeFailure::Error(RuntimeError {
        message: "this runtime does not write to the memory of an address.".into(),
        line,
    }))
}

/// Property reads on a `ComValueRef` (`Ptr`, `__Value`).
pub(crate) fn property_ref(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if name.eq_ignore_ascii_case("ptr") {
        return property(name, this, rt, line);
    }
    if name.eq_ignore_ascii_case("__value") {
        return Some(ref_read(this, rt, line));
    }
    None
}

/// Property writes on a `ComValueRef` (`Ptr`, `__Value`).
pub(crate) fn set_property_ref(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if name.eq_ignore_ascii_case("ptr") {
        the_number_is_written(this, value.to_number().unwrap_or(0.0) as i64);
        return Some(Ok(()));
    }
    if name.eq_ignore_ascii_case("__value") {
        return Some(ref_write(this, value, rt, line));
    }
    None
}

/// Item reads on a `ComValueRef` (`ref[]`).
pub(crate) fn ref_item(
    key: &Value,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !matches!(key, Value::Unset) {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Too many parameters passed to function.".into(),
            line,
        })));
    }
    Some(ref_read(this, rt, line))
}

/// Item writes on a `ComValueRef` (`ref[] := v`).
pub(crate) fn set_ref_item(
    key: &Value,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !matches!(key, Value::Unset) {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Too many parameters passed to function.".into(),
            line,
        })));
    }
    Some(ref_write(this, value, rt, line))
}

/// Property reads on a `ComObjArray` (`Ptr`, inherited from `ComValue`).
pub(crate) fn property_array(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if name.eq_ignore_ascii_case("ptr") {
        return property(name, this, rt, line);
    }
    None
}

/// Property writes on a `ComObjArray` (`Ptr` is refused, inherited from `ComValue`).
pub(crate) fn set_property_array(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if name.eq_ignore_ascii_case("ptr") {
        return set_property(name, this, value, rt, line);
    }
    None
}

/// Convert desktop COM enumeration items into a two-argument `(value, vartype)` enumerator.
fn enumerator_from_com_items(items: Vec<(crate::desktop::ComAnswer, i64)>) -> Value {
    let pairs: Vec<(Value, Value)> = items
        .into_iter()
        .map(|(answer, vt)| (the_value_of_answer(answer), Value::Int(vt)))
        .collect();
    crate::classes::enumerator::make(pairs, crate::classes::enumerator::Alone::TheKey)
}

/// Enumerate a COM `IDispatch` object (when it supports `DISPID_NEWENUM`) or a
/// `ComObjArray` (`VT_ARRAY`).
pub(crate) fn try_enumerate(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if the_kind_of_the_value(this).is_some_and(|kind| (kind & THE_ARRAY) != 0) {
        return call_array("__enum", this, &[], rt, line);
    }
    let object = the_object_of(this)?;
    if (object.kind & 0x0FFF) != THE_DISPATCH {
        return None;
    }
    match rt.desktop().com_enum_items(&object) {
        Ok(Some(items)) => Some(Ok(enumerator_from_com_items(items))),
        Ok(None) => None,
        Err(reason) => Some(Err(RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        }))),
    }
}

/// The value of the script, out of the answer of the machine.
fn the_value_of_answer(answer: crate::desktop::ComAnswer) -> Value {
    the_value_of_answer_in(answer, false)
}

/// The value of the script, out of the answer of the machine, honoring
/// dialect-specific `VT_BOOL` representation (`-1` in v1/h1, `1` in v2+).
fn the_value_of_answer_in(answer: crate::desktop::ComAnswer, is_v1: bool) -> Value {
    match answer {
        crate::desktop::ComAnswer::Empty => Value::Text("".into()),
        crate::desktop::ComAnswer::Bool(flag) => {
            Value::Int(if flag { if is_v1 { -1 } else { 1 } } else { 0 })
        }
        crate::desktop::ComAnswer::Number(number) => {
            // The truncation is the one of the crate: the standard library
            // is not always there.
            if number == crate::math::trunc(number) && number.abs() < (i64::MAX as f64) {
                Value::Int(number as i64)
            } else {
                Value::Float(number)
            }
        }
        crate::desktop::ComAnswer::Text(text) => Value::Text(text.into()),
        crate::desktop::ComAnswer::Object { pointer, kind } => the_value(pointer, kind, 0),
        crate::desktop::ComAnswer::Array {
            kind,
            pointer,
            dims,
            items,
        } => {
            let elem_vt = kind & 0x0FFF;
            let mut values = Vec::with_capacity(items.len());
            let mut vts = Vec::with_capacity(items.len());
            for item in items {
                let vt = if elem_vt == THE_VARIANT {
                    the_vartype_of_answer(&item)
                } else {
                    elem_vt
                };
                vts.push(vt);
                values.push(the_value_of_answer_in(item, is_v1));
            }
            let effective_dims = if dims.is_empty() {
                vec![(0i64, values.len())]
            } else {
                dims
            };
            the_array(kind, pointer, F_OWNVALUE, &effective_dims, values, vts)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_of_the_com_carries_its_number_and_its_kind() {
        let value = the_value(1234, THE_DISPATCH, 0);
        assert_eq!(the_number_of(&value), Some(1234));
        assert_eq!(the_kind_of_the_value(&value), Some(THE_DISPATCH));
        assert_eq!(the_flags_of_the_value(&value), Some(0));
    }

    #[test]
    fn the_number_of_the_com_is_written() {
        let value = the_value(1234, THE_DISPATCH, 0);
        the_number_is_written(&value, 4321);
        assert_eq!(the_number_of(&value), Some(4321));
    }
}
