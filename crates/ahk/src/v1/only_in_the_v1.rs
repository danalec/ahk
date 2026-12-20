//! The names that the v1 has and the v2 does not: the `ComObjMissing`, the
//! `ComObjParameter`, the `ObjRawGet`, the `OnClipboardChange`, the
//! `SB_SetText` and the `SB_SetParts`.
//!
//! Measured on the binary of v1.1.37.02: the six are functions of the v1,
//! and the table of the surface of the v1 did not carry them. Their arity
//! was measured with the probe of the surface: the `ComObjMissing` and the
//! `ComObjParameter` take up to three parameters, the `ObjRawGet` takes
//! two, the `OnClipboardChange` takes one or two, the `SB_SetText` takes
//! one to three and the `SB_SetParts` takes any number of them.
//!
//! The tree does not carry the variant of the COM that marks an argument
//! that is missing, and the value of the `ComObjMissing` and of the
//! `ComObjParameter` is the empty text -- which is what the v1 answers
//! when the value is printed.
//!
//! The `OnClipboardChange` watches the write of the clipboard that the
//! script makes itself (`Clipboard := ...`) and calls the callback with 1
//! for it, the way the v2 `OnClipboardChange` does; a change made by
//! another program is not watched. The status bar of the window of the
//! script is carried: the `SB_SetText` and the `SB_SetParts` work on it.

use alloc::format;
use alloc::string::String;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The text of a parameter, the way the functions of the v1 read it.
fn text_of(rt: &Runtime<'_>, values: &[Value], at: usize) -> String {
    values
        .get(at)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
}

/// `ObjRawGet(Object, Key)`: the value of a property of an object, without
/// the getter of it.
///
/// Measured on the binary of v1.1.37.02: the value of the property is the
/// answer, and the property that is not there answers the empty text.
pub(crate) fn obj_raw_get(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let object = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let Value::Object(obj) = &object else {
        return Err(RuntimeError {
            message: crate::runtime::requires(
                1,
                "ObjRawGet",
                crate::runtime::TypeName::Object,
                &object,
            ),
            line,
        });
    };
    let key_arg = values.get(1);
    let int_key = match key_arg {
        Some(Value::Int(n)) => Some(*n),
        Some(Value::Text(t)) => {
            let trimmed = t.trim();
            if !trimmed.is_empty()
                && !trimmed.contains('.')
                && !trimmed.contains('e')
                && !trimmed.contains('E')
            {
                trimmed.parse::<i64>().ok()
            } else {
                None
            }
        }
        _ => None,
    };
    if obj.borrow().properties.contains_key("array state") {
        if let Some(index) = int_key {
            return Ok(_rt
                .v1_raw_get_array(&object, index)
                .unwrap_or_else(|| Value::Text("".into())));
        }
    } else if let Some(n) = int_key {
        let int_str_key = format!("\u{2}int:{n}");
        if let Some(val) = obj.borrow().value_of(&int_str_key) {
            return Ok(val);
        }
    }
    let key = text_of(_rt, values, 1);
    Ok(obj.borrow().value_of(&key).unwrap_or(Value::Text("".into())))
}

/// `ComObj(VarType, Value [, Flags])` or `ComObj(CLSID [, IID])`: legacy v1
/// alias for `ComObject` / `ComObjCreate` / `ComObjParameter`.
///
/// Measured on 2026-11-28 on AutoHotkey v1.1.37.02: numeric first argument with
/// 2+ arguments wraps a `ComValue(VarType, Value [, Flags])`; otherwise creates
/// a COM object by ProgID/CLSID via `ComObjCreate`.
pub(crate) fn com_obj(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let first_is_numeric = match values.first() {
        Some(Value::Int(_) | Value::Float(_)) => true,
        Some(Value::Text(text)) => crate::v1::the_number_of_a_text(text).is_some(),
        _ => false,
    };
    if values.len() >= 2 && first_is_numeric {
        return crate::v1::families::com_object_of_the_v1(rt, values, line, variant);
    }
    crate::v1::families::com_obj_create(rt, values, line, variant)
}

/// `ComObjMissing()`: the COM wrapper representing an omitted optional argument
/// (`VT_ERROR = 10`, `DISP_E_PARAMNOTFOUND = 0x80020004 = -2147352572`).
///
/// Measured on 2026-11-28 on AutoHotkey v1.1.37.02: `IsObject(m) = 1`,
/// `ComObjType(m) = 10`, `ComObjValue(m) = -2147352572`, `ComObjFlags(m) = 0`.
pub(crate) fn com_obj_missing(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    const VT_ERROR: i64 = 10;
    const DISP_E_PARAMNOTFOUND: i64 = 0x8002_0004u32 as i32 as i64;
    Ok(crate::core_ops::objects::comvalue_wrap(
        DISP_E_PARAMNOTFOUND as u64,
        VT_ERROR,
        0,
    ))
}

/// `ComObjParameter(VarType, Value [, Flags])`: wraps a typed value for a COM
/// call, identical to `ComObject(VarType, Value [, Flags])`.
///
/// Measured on 2026-11-28 on AutoHotkey v1.1.37.02: `ComObjParameter(3, 42)`
/// produces a `ComValue` with `ComObjType = 3`, `ComObjValue = 42`,
/// `ComObjFlags = 0`; the optional third parameter sets flags.
pub(crate) fn com_obj_parameter(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::v1::families::com_object_of_the_v1(rt, values, line, variant)
}

/// `ComObjEnwrap(DispPtr [, Flags])` or `ComObjEnwrap(VarType, Value [, Flags])`:
/// legacy v1 wrapper matching `ComObject` for IDispatch / typed COM values.
pub(crate) fn com_obj_enwrap(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    if values.len() <= 2 && values.first().is_some_and(|v| matches!(v, Value::Int(_))) {
        let ptr = values.first().cloned().unwrap_or(Value::Int(0));
        let wrapped = [Value::Int(9), ptr];
        return crate::v1::families::com_object_of_the_v1(rt, &wrapped, line, variant);
    }
    crate::v1::families::com_object_of_the_v1(rt, values, line, variant)
}

/// `ComObjUnwrap(ComObj)`: returns the wrapped interface pointer / value.
pub(crate) fn com_obj_unwrap(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    crate::v1::commands::com_obj_value(rt, values, line, variant).or(Ok(Value::Int(0)))
}

/// `SB_SetText(NewText [, PartNumber, Style])`: set the text of a part of the
/// v1 GUI status bar.
///
/// Measured on 2026-11-28 on AutoHotkey v1.1.37.02: returns `0` when the
/// window has no status bar or when `PartNumber` is out of range (1..=256),
/// and `1` on success. `PartNumber` defaults to `1` and `Style` defaults to
/// `0` (`0` = normal, `1` = `SBT_NOBORDERS`, `2` = `SBT_POPOUT`).
pub(crate) fn sb_set_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some((window, number)) = rt.the_default_statusbar_of_the_v1() else {
        return Ok(Value::Int(0));
    };
    let text = text_of(rt, values, 0);
    let part = match values.get(1) {
        None => 1i64,
        Some(Value::Text(s)) if s.trim().is_empty() => 1i64,
        Some(v) => v.to_number().unwrap_or(1.0) as i64,
    };
    if !(1..=256).contains(&part) {
        return Ok(Value::Int(0));
    }
    let style = values
        .get(2)
        .and_then(|v| v.to_number())
        .unwrap_or(0.0) as i64;
    match rt
        .desktop()
        .v1_sb_set_text(&window, number, &text, part, style)
    {
        Ok(true) => Ok(Value::Int(1)),
        Ok(false) => Ok(Value::Int(0)),
        Err(reason) => {
            rt.note(reason);
            Ok(Value::Int(0))
        }
    }
}

/// `SB_SetParts([Width1, Width2, ...])`: divide the v1 GUI status bar into
/// parts of the given widths (plus a trailing auto-sized part).
///
/// Measured on 2026-11-28 on AutoHotkey v1.1.37.02: returns `0` when the
/// window has no status bar, and returns the HWND of the status bar (non-zero)
/// on success. Calling with no arguments resets to a single full-width part.
pub(crate) fn sb_set_parts(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some((window, number)) = rt.the_default_statusbar_of_the_v1() else {
        return Ok(Value::Int(0));
    };
    let widths: alloc::vec::Vec<i32> = values
        .iter()
        .take(255)
        .map(|v| v.to_number().unwrap_or(0.0) as i32)
        .collect();
    match rt.desktop().v1_sb_set_parts(&window, number, &widths) {
        Ok(hwnd) => Ok(Value::Int(hwnd)),
        Err(reason) => {
            rt.note(reason);
            Ok(Value::Int(0))
        }
    }
}
