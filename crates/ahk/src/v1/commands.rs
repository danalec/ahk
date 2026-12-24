//! The commands of the v1 that the tree now carries.
//!
//! The v1 writes the answer of a command into the variable of the caller,
//! and the v2 answers with the value. The command of the v1 is therefore
//! the command of the v2 with the values of the caller and the answer
//! written into the first parameter.
//!
//! The failures of the v1 are not the failures of the v2. Measured on the
//! binary of v1.1.37.02, the command that does not find
//! what it asks for is not a failure of the script: the variable of the
//! caller is empty, the `ErrorLevel` says whether the command did the
//! thing, and the script goes on.
//!
//! The `ErrorLevel` of each command is the one the binary gives, and it is
//! not the same for all of them:
//!
//! | the command | the `ErrorLevel` when the thing is not there |
//! | --- | --- |
//! | the `WinGetTitle`, the `WinGetClass`, the `WinGetPos` | zero |
//! | the `WinGetText`, the `ControlGetText`, the `ControlGetFocus` | one |
//! | the `RegRead`, the `ControlGet` | one |
//!
//! The names of the v1 that the v2 does not have are here too: the
//! `RegRead` of the v1 is a command that writes into a variable and the
//! `RegRead` of the v2 is a function that answers with the value, and the
//! `SysGet` of the v1 is a command with a sub-command where the `SysGet`
//! of the v2 is a command with a number.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::core_ops::{
    builtin_spec::BuiltinHandler, desktop_ops, fs_reg, input as core_input, objects, runtime_ops,
    strings as core_strings,
};
use crate::runtime::{Runtime, RuntimeError, Value};

pub(crate) use super::write_the_answer;

/// The answer of a command of the v1 that goes into the variable of the
/// caller, and the failure of it is a note and not a failure of the script.
///
/// The `ErrorLevel` is one when the command did not do the thing, and the
/// variable of the caller is empty.
fn the_answer_that_goes_on(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
    answer: Result<Value, RuntimeError>,
    error_level: bool,
) -> Result<Value, RuntimeError> {
    match answer {
        Ok(value) => {
            write_the_answer(rt, name, values, 0, value.clone(), line)?;
            if error_level {
                rt.set_the_error_level(Value::Text("0".into()));
            }
            Ok(value)
        }
        Err(failure) => {
            write_the_answer(rt, name, values, 0, Value::Text("".into()), line)?;
            if error_level {
                rt.set_the_error_level(Value::Text("1".into()));
            }
            rt.note(format!(
                "the command {name} did not do the thing (line {}): {}",
                failure.line, failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// The function of the v1 that calls the function of the v2 with the
/// values of the caller.
///
/// The failure of the v2 is the failure of the v1: a function of the v1
/// that cannot answer throws.
fn the_function_of_the_v2(
    rt: &mut Runtime<'_>,
    handler: BuiltinHandler,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    handler(rt, values, line, 0)
}

// -- the registry ----------------------------------------------------------------

/// `RegRead, OutputVar, KeyName, ValueName`: the value of the registry.
///
/// The `ErrorLevel` is one when the value is not there: measured on the
/// binary of v1.1.37.02.
///
/// Measured on the binary of v1.1.37.02: the `RegRead` of a
/// key that is not there is not something that the v1 says: the text of
/// the caller stays empty, the `ErrorLevel` is one, and the script goes
/// on.
fn is_v1_root_key(text: &str) -> bool {
    let trimmed = text.trim();
    let bare = if let Some((_, hive)) = trimmed.split_once(':') {
        hive
    } else {
        trimmed
    };
    !bare.contains(['\\', '/'])
        && matches!(
            bare.to_ascii_uppercase().as_str(),
            "HKEY_LOCAL_MACHINE"
                | "HKLM"
                | "HKEY_USERS"
                | "HKU"
                | "HKEY_CURRENT_USER"
                | "HKCU"
                | "HKEY_CLASSES_ROOT"
                | "HKCR"
                | "HKEY_CURRENT_CONFIG"
                | "HKCC"
        )
}

fn join_v1_reg_key(root: &str, sub: &str) -> String {
    let root = root.trim();
    let sub = sub.trim();
    if sub.is_empty() {
        root.to_string()
    } else if root.ends_with('\\') || sub.starts_with('\\') {
        format!("{}{}", root.trim_end_matches('\\'), sub)
    } else {
        format!("{root}\\{sub}")
    }
}

pub(crate) fn reg_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let args: Vec<Value> = if values.len() >= 3 && is_v1_root_key(&values[1].to_text_in(rt)) {
        let key = join_v1_reg_key(&values[1].to_text_in(rt), &values[2].to_text_in(rt));
        let mut v = vec![Value::Text(key.into())];
        if let Some(val_name) = values.get(3) {
            v.push(val_name.clone());
        }
        v
    } else {
        values.get(1..).unwrap_or(&[]).to_vec()
    };
    let answer = fs_reg::reg_read(rt, &args, line, 0);
    match answer {
        Ok(value) => {
            write_the_answer(rt, "RegRead", values, 0, value.clone(), line)?;
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(_) => {
            // The v1 says nothing outside `try`, and throws inside `try`.
            write_the_answer(rt, "RegRead", values, 0, Value::Text("".into()), line)?;
            if rt.in_a_try_block() {
                return Err(crate::v1::the_exception_of_a_command(
                    rt,
                    "RegRead",
                    "1",
                    line,
                ));
            }
            rt.set_the_error_level(Value::Text("1".into()));
            Ok(Value::Text("".into()))
        }
    }
}

/// `RegWrite, ValueType, KeyName, ValueName, Value`: write into the
/// registry.
///
/// The order of the parameters of the v1 is the value, the type, the key
/// and the name, and the order of the v2 is the type, the key, the name
/// and the value.
pub(crate) fn reg_write(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Legacy v1: `RegWrite, ValueType, RootKey, SubKey [, ValueName, Value]`
    // New v1: `RegWrite, ValueType, KeyName [, ValueName, Value]`
    // v2: `RegWrite(Value, ValueType, KeyName, ValueName)`.
    let mut reordered: Vec<Value> = Vec::with_capacity(4);
    if values.len() >= 5
        || (values.len() >= 3 && is_v1_root_key(&values[1].to_text_in(rt)))
    {
        let root = values.get(1).map(Value::to_text).unwrap_or_default();
        let sub = values.get(2).map(Value::to_text).unwrap_or_default();
        let key = join_v1_reg_key(&root, &sub);
        reordered.push(values.get(4).cloned().unwrap_or_else(|| Value::Text("".into())));
        reordered.push(values.first().cloned().unwrap_or(Value::Int(0)));
        reordered.push(Value::Text(key.into()));
        reordered.push(values.get(3).cloned().unwrap_or_else(|| Value::Text("".into())));
    } else {
        reordered.push(values.get(3).cloned().unwrap_or_else(|| Value::Text("".into())));
        reordered.push(values.first().cloned().unwrap_or(Value::Int(0)));
        reordered.push(values.get(1).cloned().unwrap_or(Value::Int(0)));
        reordered.push(values.get(2).cloned().unwrap_or_else(|| Value::Text("".into())));
    }
    let answer = fs_reg::reg_write(rt, &reordered, line, 0);
    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command RegWrite did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `RegDelete, KeyName, ValueName`: remove a value of the registry, or a
/// key of it.
///
/// The name of the value is not needed to remove the key: the v1 removes
/// the key itself when the name is left out (source `script.cpp:15953-15966`
/// of v1.1.37.02, `RegDelete`: the name of the value is the second
/// parameter, and the key is removed when it is empty).
///
/// The `ErrorLevel` is one when the thing is not there: measured on the
/// binary of v1.1.37.02.
pub(crate) fn reg_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let legacy = values.len() >= 2
        && values.first().is_some_and(|v| is_v1_root_key(&v.to_text_in(rt)));
    let (key_str, name) = if legacy {
        let key = join_v1_reg_key(&values[0].to_text_in(rt), &values[1].to_text_in(rt));
        let name = values
            .get(2)
            .map(Value::to_text)
            .unwrap_or_default()
            .trim()
            .to_string();
        (Some(key), name)
    } else {
        let name = values
            .get(1)
            .map(Value::to_text)
            .unwrap_or_default()
            .trim()
            .to_string();
        (None, name)
    };
    let answer = if name.is_empty() {
        let key = match key_str {
            Some(k) => fs_reg::reg_key_of(rt, &[Value::Text(k.into())], 0, "RegDelete", line)?,
            None => fs_reg::reg_key_of(rt, values, 0, "RegDelete", line)?,
        };
        rt.desktop()
            .registry_delete_key(&key)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            .map(|_| Value::Text("".into()))
    } else if name.eq_ignore_ascii_case("ahk_default") {
        let key = match key_str {
            Some(k) => fs_reg::reg_key_of(rt, &[Value::Text(k.into())], 0, "RegDelete", line)?,
            None => fs_reg::reg_key_of(rt, values, 0, "RegDelete", line)?,
        };
        rt.desktop()
            .registry_delete(&key, "")
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            .map(|_| Value::Text("".into()))
    } else if let Some(k) = key_str {
        fs_reg::reg_delete(rt, &[Value::Text(k.into()), Value::Text(name.into())], line, 0)
    } else {
        fs_reg::reg_delete(rt, values, line, 0)
    };
    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command RegDelete did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

// -- the screen ------------------------------------------------------------------

/// `SysGet, OutputVar, N`: a number of the screen.
///
/// The `SysGet` of the v1 has a sub-command, and the `SysGet` of the v2
/// has a number: the sub-command of the v1 is the question about the
/// monitors of the screen, and the v2 has a name for each one of them.
pub(crate) fn sys_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `SysGet, OutputVar, SubCommand, Value`.
    // The sub-command is the second parameter, and the number is the
    // third.
    let sub_command = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let number = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = the_answer_of_the_sub_command(rt, values, &sub_command, &number, line);
    the_answer_that_goes_on(rt, "SysGet", values, line, answer, false)
}

/// The name of the variable of the caller that holds one of the four places
/// of a monitor: the name of the caller and the "Left", the "Top", the
/// "Right" or the "Bottom".
fn the_name_of_the_monitor_variable(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
) -> String {
    let base = values
        .first()
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    let suffix = match index {
        0 => "Left",
        1 => "Top",
        2 => "Right",
        _ => "Bottom",
    };
    format!("{base}{suffix}")
}

/// The answer of the sub-command of the `SysGet` of the v1.
fn the_answer_of_the_sub_command(
    rt: &mut Runtime<'_>,
    values: &[Value],
    sub_command: &str,
    number: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    match sub_command.to_ascii_lowercase().as_str() {
        "" => {
            // The v1 without a sub-command is the metric of the screen.
            let metric = number.trim().parse::<i64>().unwrap_or(0);
            desktop_ops::sys_get(rt, &[Value::Int(metric)], line, 0)
        }
        // The number of a metric of the screen is a sub-command of the v1:
        // the `SysGet, out, 0` is the width of the screen. Measured on the
        // binary of v1.1.37.02: the answer was "3840", and
        // the number of the metric is in the place of the sub-command.
        _ if sub_command.trim().parse::<i64>().is_ok() => {
            let metric = sub_command.trim().parse::<i64>().unwrap_or(0);
            desktop_ops::sys_get(rt, &[Value::Int(metric)], line, 0)
        }
        "monitorcount" => desktop_ops::monitor_get_count(rt, &[], line, 0),
        // The number of the primary monitor of the v1 is one-based: it is
        // always one on a machine with one monitor -- measured on the
        // binary of v1.1.37.02. The number that the v2
        // answers counts from one too, so it is the number itself.
        "monitorprimary" => desktop_ops::monitor_get_primary(rt, &[], line, 0),
        "monitor" | "monitorworkarea" => {
            // The v1 writes the four places into the four variables whose
            // names begin with the name of the caller: the "Mon2" of the
            // "SysGet, Mon2, Monitor, 2" is the "Mon2Left", the "Mon2Top",
            // the "Mon2Right" and the "Mon2Bottom".
            let index = number.trim().parse::<usize>().unwrap_or(1);
            let monitors = rt
                .desktop()
                .monitors()
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            let Some(monitor) = monitors.get(index.saturating_sub(1)) else {
                // The monitor that is not there leaves the four variables
                // of the caller blank.
                return Ok(Value::Text("".into()));
            };
            let places = [
                Value::Int(monitor.left),
                Value::Int(monitor.top),
                Value::Int(monitor.right),
                Value::Int(monitor.bottom),
            ];
            for (index, place) in places.iter().enumerate() {
                let name = the_name_of_the_monitor_variable(rt, values, index);
                rt.assign_the_variable_of_the_pseudo_array(&name, place.clone());
            }
            Ok(Value::Text("".into()))
        }
        "monitorname" => desktop_ops::monitor_get_name(rt, &[Value::Text(number.to_string().into())], line, 0),
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the SysGet is not known."),
            line,
        }),
    }
}

// -- the controls ----------------------------------------------------------------

fn parse_control_click_coords(spec: &str) -> Option<(i64, i64)> {
    let mut x = None;
    let mut y = None;
    for tok in spec.split_whitespace() {
        if let Some(rest) = tok.strip_prefix('x').or_else(|| tok.strip_prefix('X'))
            && let Ok(val) = rest.parse::<i64>()
        {
            x = Some(val);
            continue;
        }
        if let Some(rest) = tok.strip_prefix('y').or_else(|| tok.strip_prefix('Y'))
            && let Ok(val) = rest.parse::<i64>()
        {
            y = Some(val);
            continue;
        }
        return None;
    }
    Some((x?, y?))
}

fn resolve_v1_window_from(
    rt: &mut Runtime<'_>,
    wanted: &crate::desktop::TheWindowWanted,
    line: u32,
) -> Result<Option<i64>, RuntimeError> {
    if rt.desktop().windows().is_ok() {
        let win = crate::v1::windows::resolve_v1_window(rt, wanted, false, line)?
            .ok_or_else(|| RuntimeError {
                message: desktop_ops::TARGET_WINDOW.to_string(),
                line,
            })?;
        return Ok(Some(win.id));
    }
    Ok(None)
}

fn resolve_v1_control_pair(
    rt: &mut Runtime<'_>,
    control: &str,
    wanted: &crate::desktop::TheWindowWanted,
    allow_ahk_parent: bool,
    line: u32,
) -> Result<Option<(i64, u64)>, RuntimeError> {
    let Some(win_id) = resolve_v1_window_from(rt, wanted, line)? else {
        return Ok(None);
    };
    let trimmed = control.trim();
    let ctrl_hwnd = if trimmed.is_empty()
        || (allow_ahk_parent && trimmed.eq_ignore_ascii_case("ahk_parent"))
    {
        win_id as u64
    } else {
        rt.desktop()
            .resolve_control_hwnd(win_id as u64, trimmed)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?
            .ok_or_else(|| RuntimeError {
                message: desktop_ops::TARGET_CONTROL.to_string(),
                line,
            })?
    };
    Ok(Some((win_id, ctrl_hwnd)))
}

/// `ControlGetText, OutputVar, Control, WinTitle, WinText, ExcludeTitle, ExcludeText`.
pub(crate) fn control_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let wanted = crate::desktop::TheWindowWanted::of(values, 2);
        if let Some(win_id) = resolve_v1_window_from(rt, &wanted, line)? {
            let control = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
            let target = format!("ahk_id {win_id}");
            return match rt
                .desktop()
                .control_text(&control, &target)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?
            {
                crate::desktop::ControlAnswer::Found(text) => Ok(Value::Text(text.into())),
                crate::desktop::ControlAnswer::NoSuchWindow => Err(RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                }),
                crate::desktop::ControlAnswer::NoSuchControl => Err(RuntimeError {
                    message: desktop_ops::TARGET_CONTROL.to_string(),
                    line,
                }),
            };
        }
        desktop_ops::control_get_text(rt, values.get(1..).unwrap_or(&[]), line, 0)
    })();
    the_answer_that_goes_on(rt, "ControlGetText", values, line, answer, true)
}

/// `ControlGetFocus, OutputVar [, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_get_focus(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let wanted = crate::desktop::TheWindowWanted::of(values, 1);
        if let Some(win_id) = resolve_v1_window_from(rt, &wanted, line)? {
            let focused = rt
                .desktop()
                .window_focused_control(win_id as u64)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            match focused {
                Some(name) if !name.is_empty() => Ok(Value::Text(name.into())),
                _ => Err(RuntimeError {
                    message: desktop_ops::TARGET_CONTROL.to_string(),
                    line,
                }),
            }
        } else {
            desktop_ops::control_get_focus(rt, values.get(1..).unwrap_or(&[]), line, 0)
        }
    })();
    the_answer_that_goes_on(rt, "ControlGetFocus", values, line, answer, true)
}

/// `ControlGetPos [, OutX, OutY, OutWidth, OutHeight, Control, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let control = values.get(4).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let wanted = crate::desktop::TheWindowWanted::of(values, 5);
    let answer = (|| -> Result<(i64, i64, i64, i64), RuntimeError> {
        if let Some((win_id, ctrl_hwnd)) = resolve_v1_control_pair(rt, &control, &wanted, false, line)? {
            rt.desktop()
                .window_control_pos(win_id as u64, ctrl_hwnd)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        } else {
            desktop_ops::control_get_pos(rt, values, line, 0)?;
            Ok((0, 0, 0, 0))
        }
    })();
    match answer {
        Ok((x, y, w, h)) => {
            if rt.desktop().windows().is_ok() {
                let coords = [x, y, w, h];
                for (index, val) in coords.iter().enumerate() {
                    if values.get(index).is_some() {
                        write_the_answer(rt, "ControlGetPos", values, index, Value::Int(*val), line)?;
                    }
                }
            }
            Ok(Value::Text("".into()))
        }
        Err(failure) => {
            for index in 0..4 {
                if values.get(index).is_some() {
                    write_the_answer(
                        rt,
                        "ControlGetPos",
                        values,
                        index,
                        Value::Text("".into()),
                        line,
                    )?;
                }
            }
            rt.note(format!(
                "the command ControlGetPos did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `ControlClick [, Control-or-Pos, WinTitle, WinText, WhichButton, ClickCount, Options, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_click(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let ctrl_spec = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
        let title = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let text = values.get(2).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let button = values.get(3).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let count_raw = values.get(4).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let options = values.get(5).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let ex_title = values.get(6).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let ex_text = values.get(7).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let count = count_raw.trim().parse::<u32>().ok().filter(|&c| c > 0).unwrap_or(1);
        let button_name = if button.trim().is_empty() { "Left" } else { button.trim() };
        let wanted = crate::desktop::TheWindowWanted {
            asked: !title.is_empty(),
            title,
            text,
            exclude_titles: if ex_title.is_empty() { Vec::new() } else { vec![ex_title] },
            exclude_texts: if ex_text.is_empty() { Vec::new() } else { vec![ex_text] },
            direct_hwnd: None,
        };
        if let Some(win_id) = resolve_v1_window_from(rt, &wanted, line)? {
            if let Some((x, y)) = parse_control_click_coords(&ctrl_spec)
                .or_else(|| parse_control_click_coords(&options))
            {
                rt.desktop()
                    .control_click_pos(win_id as u64, x, y, button_name, count)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                return Ok(Value::Text("".into()));
            }
            let target = format!("ahk_id {win_id}");
            let edit = rt
                .desktop()
                .control_click(&ctrl_spec, &target)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            return match edit {
                crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
                crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                }),
                crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
                    message: desktop_ops::TARGET_CONTROL.to_string(),
                    line,
                }),
            };
        }
        desktop_ops::control_act(rt, values, line, 0)
    })();
    the_answer_of_an_act(rt, "ControlClick", answer)
}

/// `ControlFocus [, Control, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_focus(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let wanted = crate::desktop::TheWindowWanted::of(values, 1);
        if let Some(win_id) = resolve_v1_window_from(rt, &wanted, line)? {
            let control = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
            let target = format!("ahk_id {win_id}");
            let edit = rt
                .desktop()
                .control_focus(&control, &target)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            return match edit {
                crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
                crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                }),
                crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
                    message: desktop_ops::TARGET_CONTROL.to_string(),
                    line,
                }),
            };
        }
        desktop_ops::control_act(rt, values, line, 1)
    })();
    the_answer_of_an_act(rt, "ControlFocus", answer)
}

/// `ControlMove, Control, X, Y, Width, Height [, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let control = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
        let opt_i64 = |idx: usize| -> Option<i64> {
            let s = values.get(idx)?.to_text_in(rt);
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<i64>().ok()
            }
        };
        let opt_x = opt_i64(1);
        let opt_y = opt_i64(2);
        let opt_w = opt_i64(3);
        let opt_h = opt_i64(4);
        let wanted = crate::desktop::TheWindowWanted::of(values, 5);
        if let Some((win_id, ctrl_hwnd)) = resolve_v1_control_pair(rt, &control, &wanted, false, line)? {
            rt.desktop()
                .control_move_hwnd(
                    win_id as u64,
                    ctrl_hwnd,
                    opt_x,
                    opt_y,
                    opt_w,
                    opt_h,
                )
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            return Ok(Value::Text("".into()));
        }
        desktop_ops::control_move(rt, values, line, 0)
    })();
    the_answer_of_an_act(rt, "ControlMove", answer)
}

/// `ControlSend [, Control, Keys, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_send(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let control = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
        let keys = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let wanted = crate::desktop::TheWindowWanted::of(values, 2);
        let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, &control, &wanted, true, line)? else {
            return desktop_ops::control_send(rt, &the_text_first(values), line, 0);
        };
        let mod_vk = |m: &str| -> Option<u16> {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "lctrl" | "control" => Some(0x11),
                "rctrl" => Some(0xA3),
                "shift" | "lshift" => Some(0x10),
                "rshift" => Some(0xA1),
                "alt" | "lalt" => Some(0x12),
                "ralt" => Some(0xA5),
                "lwin" | "win" => Some(0x5B),
                "rwin" => Some(0x5C),
                _ => None,
            }
        };
        for part in core_input::split_send(&keys, false) {
            match part {
                core_input::SendPart::Text(t) | core_input::SendPart::Characters(t) => {
                    rt.desktop()
                        .control_send_text_hwnd(ctrl_hwnd, &t)
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                }
                core_input::SendPart::Key { name, modifiers } => {
                    if modifiers.is_empty() && name.eq_ignore_ascii_case("space") {
                        rt.desktop()
                            .control_send_text_hwnd(ctrl_hwnd, " ")
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    } else if modifiers.is_empty() && name.eq_ignore_ascii_case("enter") {
                        rt.desktop()
                            .control_send_text_hwnd(ctrl_hwnd, "\r")
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    } else if modifiers.is_empty() && name.eq_ignore_ascii_case("tab") {
                        rt.desktop()
                            .control_send_text_hwnd(ctrl_hwnd, "\t")
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    } else {
                        let vk = runtime_ops::key_code(&name) as u16;
                        if vk == 0 {
                            return Err(RuntimeError {
                                message: format!("the key {name} is not known."),
                                line,
                            });
                        }
                        let mod_vks: Vec<u16> = modifiers.iter().filter_map(|m| mod_vk(m)).collect();
                        for &mv in &mod_vks {
                            let _ = rt.desktop().control_post_key_hwnd(ctrl_hwnd, mv, true, false);
                        }
                        rt.desktop()
                            .control_post_key_hwnd(ctrl_hwnd, vk, true, true)
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                        for &mv in mod_vks.iter().rev() {
                            let _ = rt.desktop().control_post_key_hwnd(ctrl_hwnd, mv, false, true);
                        }
                    }
                }
                core_input::SendPart::Down(ref name) | core_input::SendPart::Up(ref name) => {
                    let is_down = matches!(part, core_input::SendPart::Down(_));
                    let vk = runtime_ops::key_code(name) as u16;
                    if vk != 0 {
                        rt.desktop()
                            .control_post_key_hwnd(ctrl_hwnd, vk, is_down, !is_down)
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    }
                }
                core_input::SendPart::Sleep(ms) => {
                    rt.sleep_ms(ms);
                }
                core_input::SendPart::Click { .. } => {}
            }
        }
        Ok(Value::Text("".into()))
    })();
    the_answer_of_an_act(rt, "ControlSend", answer)
}

/// `ControlSendRaw [, Control, Keys, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_send_raw(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let control = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
        let keys = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let wanted = crate::desktop::TheWindowWanted::of(values, 2);
        if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, &control, &wanted, true, line)? {
            rt.desktop()
                .control_send_text_hwnd(ctrl_hwnd, &keys)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            return Ok(Value::Text("".into()));
        }
        desktop_ops::control_send_text(rt, &the_text_first(values), line, 0)
    })();
    the_answer_of_an_act(rt, "ControlSendRaw", answer)
}

/// The values of a command of the v1 with the first two of them swapped.
fn the_text_first(values: &[Value]) -> Vec<Value> {
    let mut ordered = values.to_vec();
    if ordered.len() > 1 {
        ordered.swap(0, 1);
    }
    ordered
}

/// `ControlSetText [, Control, NewText, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn control_set_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let control = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
        let new_text = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
        let wanted = crate::desktop::TheWindowWanted::of(values, 2);
        if let Some(win_id) = resolve_v1_window_from(rt, &wanted, line)? {
            let target = format!("ahk_id {win_id}");
            return match rt
                .desktop()
                .control_set_text(&control, &target, &new_text)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?
            {
                crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
                crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                }),
                crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
                    message: desktop_ops::TARGET_CONTROL.to_string(),
                    line,
                }),
            };
        }
        desktop_ops::control_set_text(rt, &the_text_first(values), line, 0)
    })();
    the_answer_of_an_act(rt, "ControlSetText", answer)
}

/// The answer of an act on a control of a window.
///
/// The `ErrorLevel` is one when the act did not happen.
pub(crate) fn the_answer_of_an_act(
    rt: &mut Runtime<'_>,
    name: &str,
    answer: Result<Value, RuntimeError>,
) -> Result<Value, RuntimeError> {
    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command {name} did not do the thing (line {}): {}",
                failure.line, failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `ControlGet, OutputVar, SubCommand, ...`: a question about a control of
/// a window.
///
/// The `ErrorLevel` is one when the control is not there: measured on the
/// binary of v1.1.37.02.
pub(crate) fn control_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let sub_command = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    // The v1 has a parameter between the sub-command and the control: the
    // `ControlGet, OutputVar, SubCommand, Value, Control, WinTitle, ...`
    // (source `script.cpp:15107-15108` of v1.1.37.02,
    // `ControlGet(ARG2, ARG3, ARG4, ARG5, ARG6, ARG7, ARG8)`). The value
    // is the options of the `List`, and it has to be blank for the other
    // sub-commands (`script.cpp:6948-6950`, "Parameter #3 must be blank in
    // this case"). So the control is the fourth parameter and the window
    // is the fifth.
    //
    // Measured on the binary of v1.1.37.02: the
    // `ControlGet, Style, , , ahk_id %hButton%` of a button of a GUI of
    // the script answers the style of the button, and the
    // `ControlGetText, , ahk_id %hButton%` answers the text of it.
    let value_arg = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let control = values.get(3).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let title = values.get(4).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let wanted = crate::desktop::TheWindowWanted::of(values, 4);
    let answer = the_answer_of_the_control(
        rt,
        &sub_command,
        &value_arg,
        &control,
        &title,
        &wanted,
        line,
    );
    the_answer_that_goes_on(rt, "ControlGet", values, line, answer, true)
}

/// The answer of the flag of a control: one for the flag that is set, zero
/// for the one that is not, and the failure of the v2 for the control that
/// is not there.
fn the_answer_of_the_flag(
    flag: crate::desktop::ControlFlag,
    line: u32,
) -> Result<Value, RuntimeError> {
    match flag {
        crate::desktop::ControlFlag::Yes => Ok(Value::Int(1)),
        crate::desktop::ControlFlag::No => Ok(Value::Int(0)),
        crate::desktop::ControlFlag::NoSuchWindow => Err(RuntimeError {
            message: desktop_ops::TARGET_WINDOW.to_string(),
            line,
        }),
        crate::desktop::ControlFlag::NoSuchControl => Err(RuntimeError {
            message: desktop_ops::TARGET_CONTROL.to_string(),
            line,
        }),
    }
}

fn resolve_v1_control_handle(
    rt: &mut Runtime<'_>,
    control: &str,
    title: &str,
    line: u32,
) -> Result<i64, RuntimeError> {
    let trimmed_ctrl = control.trim();
    if !trimmed_ctrl.is_empty() {
        if let Some(n) = crate::v1::the_number_of_a_text(trimmed_ctrl)
            .and_then(|v| v.to_number())
            .filter(|&n| n != 0.0)
        {
            return Ok(n as i64);
        }
        return rt
            .desktop()
            .gui_number_named(trimmed_ctrl)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
    }
    let trimmed_title = title.trim();
    if let Some((_, rest)) = trimmed_title.split_once(' ')
        && trimmed_title
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("ahk_id"))
        && let Some(n) =
            crate::v1::the_number_of_a_text(rest.trim()).and_then(|v| v.to_number())
    {
        return Ok(n as i64);
    }
    rt.desktop()
        .gui_number_named(trimmed_title)
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
}

/// The answer of the sub-command of the `ControlGet` of the v1.
fn the_answer_of_the_control(
    rt: &mut Runtime<'_>,
    sub_command: &str,
    value_arg: &str,
    control: &str,
    title: &str,
    wanted: &crate::desktop::TheWindowWanted,
    line: u32,
) -> Result<Value, RuntimeError> {
    match sub_command.to_ascii_lowercase().as_str() {
        "enabled" => {
            let flag = rt
                .desktop()
                .control_enabled(control, title)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            the_answer_of_the_flag(flag, line)
        }
        "visible" => {
            let flag = rt
                .desktop()
                .control_visible(control, title)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            the_answer_of_the_flag(flag, line)
        }
        "checked" => {
            if let Ok(hwnd) = resolve_v1_control_handle(rt, control, title, line)
                && let Ok(val) = rt.desktop().gui_checked(hwnd as u64, None)
            {
                return Ok(Value::Int(val));
            }
            if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, control, wanted, true, line)? {
                return rt
                    .desktop()
                    .control_checked_hwnd(ctrl_hwnd)
                    .map(Value::Int)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
            }
            let hwnd = resolve_v1_control_handle(rt, control, title, line)? as u64;
            rt.desktop()
                .gui_checked(hwnd, None)
                .map(Value::Int)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "tab" => {
            if let Ok(hwnd) = resolve_v1_control_handle(rt, control, title, line)
                && let Ok((idx, _)) = rt.desktop().gui_combo_choice(hwnd as u64)
            {
                return Ok(Value::Int(idx));
            }
            if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, control, wanted, true, line)? {
                let (idx, _) = rt
                    .desktop()
                    .control_choice_hwnd(ctrl_hwnd)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                return Ok(Value::Int(idx));
            }
            desktop_ops::control_get_index(
                rt,
                &[Value::Text(control.to_string().into()), Value::Text(title.to_string().into())],
                line,
                0,
            )
        }
        "choice" => {
            if let Ok(hwnd) = resolve_v1_control_handle(rt, control, title, line)
                && let Ok((_, text)) = rt.desktop().gui_combo_choice(hwnd as u64)
            {
                return Ok(Value::Text(text.into()));
            }
            if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, control, wanted, true, line)? {
                let (_, text) = rt
                    .desktop()
                    .control_choice_hwnd(ctrl_hwnd)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                return Ok(Value::Text(text.into()));
            }
            desktop_ops::control_get_choice(
                rt,
                &[Value::Text(control.to_string().into()), Value::Text(title.to_string().into())],
                line,
                0,
            )
        }
        "findstring" => {
            if let Ok(hwnd) = resolve_v1_control_handle(rt, control, title, line) {
                let index = rt
                    .desktop()
                    .gui_combo_find(hwnd as u64, value_arg)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                if index == 0 {
                    return Err(RuntimeError {
                        message: "Failed".to_string(),
                        line,
                    });
                }
                return Ok(Value::Int(index));
            }
            if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, control, wanted, true, line)? {
                let index = rt
                    .desktop()
                    .control_find_string_hwnd(ctrl_hwnd, value_arg)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                if index == 0 {
                    return Err(RuntimeError {
                        message: "Failed".to_string(),
                        line,
                    });
                }
                return Ok(Value::Int(index));
            }
            desktop_ops::control_find_item(
                rt,
                &[
                    Value::Text(value_arg.to_string().into()),
                    Value::Text(control.to_string().into()),
                    Value::Text(title.to_string().into()),
                ],
                line,
                0,
            )
        }
        "linecount" => {
            let hwnd = resolve_v1_control_handle(rt, control, title, line)?;
            desktop_ops::edit_get_line_count(rt, &[Value::Int(hwnd)], line, 0)
        }
        "currentline" => {
            let hwnd = resolve_v1_control_handle(rt, control, title, line)?;
            desktop_ops::edit_get_current_line(rt, &[Value::Int(hwnd)], line, 0)
        }
        "currentcol" => {
            let hwnd = resolve_v1_control_handle(rt, control, title, line)?;
            desktop_ops::edit_get_current_col(rt, &[Value::Int(hwnd)], line, 0)
        }
        "selected" => {
            let hwnd = resolve_v1_control_handle(rt, control, title, line)?;
            desktop_ops::edit_get_selected_text(rt, &[Value::Int(hwnd)], line, 0)
        }
        "line" => {
            let hwnd = resolve_v1_control_handle(rt, control, title, line)?;
            let n = value_arg.trim().parse::<i64>().unwrap_or(1);
            desktop_ops::edit_get_line(rt, &[Value::Int(n), Value::Int(hwnd)], line, 0)
        }
        "style" => rt
            .desktop()
            .control_style(control, title, false)
            .map(|style| Value::Text((format!("0x{:08X}", style as u32)).into()))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "exstyle" => rt
            .desktop()
            .control_style(control, title, true)
            .map(|style| Value::Text((format!("0x{:08X}", style as u32)).into()))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "hwnd" => {
            if let Ok(hwnd) = rt.desktop().gui_number_named(control) {
                return Ok(Value::Int(hwnd));
            }
            if let Some((_, ctrl_hwnd)) = resolve_v1_control_pair(rt, control, wanted, true, line)? {
                return Ok(Value::Int(ctrl_hwnd as i64));
            }
            rt.desktop()
                .gui_number_named(control)
                .map(Value::Int)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "list" => {
            let joined = rt
                .desktop()
                .gui_controls()
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            Ok(Value::Text(joined.into()))
        }
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the ControlGet is not known."),
            line,
        }),
    }
}

// -- the groups ------------------------------------------------------------------

/// The text of a parameter of the command, and the empty text when the
/// script left it out.
fn the_part(rt: &Runtime<'_>, values: &[Value], place: usize) -> String {
    values
        .get(place)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
}

/// `GroupAdd, GroupName, WinTitle, WinText, Label, ExcludeTitle, ExcludeText`:
/// add a window specification to a group.
///
/// **The label is the fourth parameter of the v1**, and the two exclusions
/// come after it (measured on the binary of v1.1.37.02: the
/// `GroupAdd, g, t,, e` is refused when the script loads with "Target label
/// does not exist." -- the `e` is read as a label). The v2 has no label.
///
/// The command writes nothing and the `ErrorLevel` stays where it was
/// (source `script.cpp` of v1.1.37.02, `ACT_GROUPADD`: the command adds the
/// specification and returns). The name that is blank is refused when the
/// script loads.
pub(crate) fn group_add(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let spec = crate::desktop::WindowSpec {
        title: the_part(rt, values, 1),
        text: the_part(rt, values, 2),
        exclude_title: the_part(rt, values, 4),
        exclude_text: the_part(rt, values, 5),
    };
    let label = the_part(rt, values, 3);
    let label = (!label.is_empty()).then_some(label);
    rt.add_a_window_spec(&the_part(rt, values, 0), spec, label.as_deref());
    Ok(Value::Text("".into()))
}

/// `GroupActivate, GroupName [, R]`: activate the next window of the group.
///
/// Measured on the binary of v1.1.37.02 (`scripts/v1-probes/probe-wingroup.ahk`):
/// the `ErrorLevel` is one when no window of the group was found to activate
/// and zero otherwise -- the group that has no specification is not a
/// failure -- and when no window was found the label of the group runs, the
/// way a `Gosub` would run it. The command answers nothing else.
pub(crate) fn group_activate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = the_part(rt, values, 0);
    let newest_first = the_part(rt, values, 1).eq_ignore_ascii_case("R");
    match desktop_ops::the_group_is_activated(rt, &name, newest_first, line)? {
        desktop_ops::TheWalk::NoWindow => {
            rt.set_the_error_level(Value::Text("1".into()));
            if let Some(label) = rt
                .the_window_group(&name)
                .and_then(|group| group.label.clone())
            {
                rt.the_label_is_run(&label, line)?;
            }
        }
        _ => rt.set_the_error_level(Value::Text("0".into())),
    }
    Ok(Value::Text("".into()))
}

/// `GroupClose, GroupName [, R|A]`: close a window of the group, or all of
/// them with the `A`.
///
/// Measured on the binary of v1.1.37.02: the command writes nothing and
/// the `ErrorLevel` stays where it was; the rule of which window closes is
/// the one of `desktop_ops::group_close`.
pub(crate) fn group_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    desktop_ops::group_close(rt, values, line, 0)
}

/// `GroupDeactivate, GroupName [, R]`: activate the next window that is not
/// in the group.
///
/// Measured on the binary of v1.1.37.02: the command writes nothing and
/// the `ErrorLevel` stays where it was.
pub(crate) fn group_deactivate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    desktop_ops::group_deactivate(rt, values, line, 0)
}

// -- the files -------------------------------------------------------------------

/// `FileCreateShortcut, Target, LinkFile, ...`: make a shortcut.
pub(crate) fn file_create_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = fs_reg::file_create_shortcut(rt, values, line, 0);
    the_answer_of_an_act(rt, "FileCreateShortcut", answer)
}

/// `FileGetShortcut, LinkFile, OutTarget, ...`: the pieces of a shortcut.
///
/// The `ErrorLevel` is one when the shortcut is not there: measured on
/// the binary of v1.1.37.02.
pub(crate) fn file_get_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = fs_reg::file_get_shortcut(rt, values, line, 0);
    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command FileGetShortcut did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `FileGetVersion, OutputVar, Filename`: the version of a program.
pub(crate) fn file_get_version(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The name of the file may be left out, and the file of the loop that
    // runs is the one that is read (`script.cpp`, ACT_FILEGETVERSION). The
    // name that is blank without a file of a loop is the invalid parameter
    // of the source: "ErrorLevel" one, the last error 87, and the throw
    // inside a `try`.
    let Some(values) = super::the_values_of_the_file_of_the_loop(rt, values) else {
        super::write_the_answer(
            rt,
            "FileGetVersion",
            values,
            0,
            Value::Text("".into()),
            line,
        )?;
        rt.remember_the_last_error(87);
        if rt.in_a_try_block() {
            return Err(super::the_exception_of_a_command(
                rt,
                "FileGetVersion",
                "1",
                line,
            ));
        }
        rt.set_the_error_level(Value::Text("1".into()));
        rt.note("the command FileGetVersion did not do the thing: the file is blank.");
        return Ok(Value::Text("".into()));
    };
    let answer = fs_reg::file_get_version(rt, values.get(1..).unwrap_or(&[]), line, 0);
    match answer {
        Ok(value) => {
            // Read in the source of v1.1.37.02 (`script_autoit.cpp`,
            // `Line::FileGetVersion`): the success sets ErrorLevel zero and
            // the last error zero.
            rt.remember_the_last_error(0);
            rt.set_the_error_level(Value::Text("0".into()));
            super::write_the_answer(rt, "FileGetVersion", &values, 0, value.clone(), line)?;
            Ok(value)
        }
        Err(error) => {
            // The file without a version keeps the error of the machine in
            // the last error (1812 for the image without a resource, and 2
            // for the file that is not there).
            let code = error
                .message
                .strip_prefix('(')
                .and_then(|rest| rest.split_once(')'))
                .and_then(|(code, _)| code.parse::<i64>().ok())
                .unwrap_or(0);
            rt.remember_the_last_error(code);
            super::write_the_answer(
                rt,
                "FileGetVersion",
                &values,
                0,
                Value::Text("".into()),
                line,
            )?;
            if rt.in_a_try_block() {
                return Err(super::the_exception_of_a_command(
                    rt,
                    "FileGetVersion",
                    "1",
                    line,
                ));
            }
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command FileGetVersion did not do the thing: {}",
                error.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `FileRecycle, FilePattern`: send a file to the trash.
///
/// Measured on the binary of v1.1.37.02: the file that is not there -- and
/// the pattern whose folder cannot be read -- is a failure of the command:
/// inside a `try` the v1 throws, with `FileRecycle` for the `What`, `1` for
/// the `Message`, the empty text for the `Extra` and the line of the command
/// for the `Line`, and the `ErrorLevel` is not set at all, so it keeps the
/// value it had before the command. Outside a `try` the `ErrorLevel` is one
/// and the script goes on. The pattern that names no file at all is not a
/// failure: the `ErrorLevel` is zero, nothing is thrown and the script goes
/// on. The tree answered the `ErrorLevel` one for every one of them.
pub(crate) fn file_recycle(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pattern = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    if !pattern.is_empty() {
        if super::files::is_a_pattern(&pattern) {
            match super::files::the_files_of_the_pattern(rt, &pattern, line) {
                // The pattern that names no file is not a failure of the
                // command: the `ErrorLevel` is zero and nothing is thrown.
                Ok(files) if files.is_empty() => {
                    rt.set_the_error_level(Value::Text("0".into()));
                    return Ok(Value::Text("".into()));
                }
                Ok(_) => {}
                // The folder of the pattern cannot be read.
                Err(failure) => {
                    return super::the_error_level_of_a_command_that_goes_on_or_throws(
                        rt,
                        "FileRecycle",
                        Err(failure),
                        line,
                    );
                }
            }
        } else if let Ok(found) = rt.desktop().attributes_of_the_pattern(&pattern, "")
            && found.is_empty()
        {
            // The file that is not there.
            return super::the_error_level_of_a_command_that_goes_on_or_throws(
                rt,
                "FileRecycle",
                Err(RuntimeError {
                    message: "the file is not there".to_string(),
                    line,
                }),
                line,
            );
        }
    }
    let answer = fs_reg::file_recycle(rt, values, line, 0);
    super::the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileRecycle", answer, line)
}

/// `FileRecycleEmpty, DriveLetter`: empty the trash.
pub(crate) fn file_recycle_empty(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = fs_reg::file_recycle_empty(rt, values, line, 0);
    the_answer_of_an_act(rt, "FileRecycleEmpty", answer)
}

// -- the sound -------------------------------------------------------------------

/// `SoundGet, OutputVar, ComponentType, ...`: a number of the sound.
pub(crate) fn sound_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `SoundGet, OutputVar, ComponentType, ControlType, DeviceNumber`.
    // The component is the second parameter, the control is the third and
    // the device is the fourth.
    let component = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let control = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let device = values.get(3).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = rt
        .desktop()
        .sound_control(&component, &control, &device)
        .map(|answer| match answer {
            crate::desktop::SoundControl::Volume(volume) => Value::Float(volume),
            crate::desktop::SoundControl::Switch(on) => {
                Value::Text((if on { "On" } else { "Off" }).into())
            }
        })
        .map_err(|failure| RuntimeError {
            message: failure.the_words_of_the_v1().to_string(),
            line,
        });
    // The `ErrorLevel` of the v1 is the phrase of the failure, and not
    // a number: measured on the binary of v1.1.37.02.
    match answer {
        Ok(value) => {
            write_the_answer(rt, "SoundGet", values, 0, value.clone(), line)?;
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            write_the_answer(rt, "SoundGet", values, 0, Value::Text("".into()), line)?;
            rt.set_the_error_level(Value::Text(failure.message.clone().into()));
            rt.note(format!(
                "the command SoundGet did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `SoundSet, NewSetting, ComponentType, ...`: a number of the sound.
fn resolve_v1_sound_level(
    rt: &mut Runtime<'_>,
    component: &str,
    control: &str,
    setting: &str,
    device: &str,
    line: u32,
) -> Result<f64, RuntimeError> {
    let trimmed = setting.trim();
    if trimmed.starts_with('+') || trimmed.starts_with('-') {
        let current = rt
            .desktop()
            .sound_control(component, control, device)
            .map_err(|failure| RuntimeError {
                message: failure.the_words_of_the_v1().to_string(),
                line,
            })?;
        match current {
            crate::desktop::SoundControl::Switch(on) => {
                Ok(if on { 0.0 } else { 1.0 })
            }
            crate::desktop::SoundControl::Volume(vol) => {
                let delta = crate::v1::the_number_at_the_start_of_a_text(trimmed)
                    .and_then(|value| value.to_number())
                    .unwrap_or(0.0);
                Ok((vol + delta).clamp(0.0, 100.0))
            }
        }
    } else {
        Ok(crate::v1::the_number_at_the_start_of_a_text(trimmed)
            .and_then(|value| value.to_number())
            .unwrap_or(0.0))
    }
}

pub(crate) fn sound_set(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let setting = values.first().map(|value| value.to_text_in(rt)).unwrap_or_default();
    let component = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let control = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let device = values.get(3).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = resolve_v1_sound_level(rt, &component, &control, &setting, &device, line)
        .and_then(|number| {
            rt.desktop()
                .sound_control_is_set(&component, &control, number, &device)
                .map_err(|failure| RuntimeError {
                    message: failure.the_words_of_the_v1().to_string(),
                    line,
                })
        });
    match answer {
        Ok(()) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(Value::Text("".into()))
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text(failure.message.clone().into()));
            rt.note(format!(
                "the command SoundSet did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `SoundGetWaveVolume, OutputVar, DeviceNumber`: the volume of the wave
/// of a device.
pub(crate) fn sound_get_wave_volume(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `SoundGetWaveVolume, OutputVar, DeviceNumber`.
    //
    // On Windows Vista and later the v1 says that the command is the
    // same as the `SoundGet, OutputVar, Wave, Volume`: measured on the
    // binary of v1.1.37.02, the answer of the wave of a
    // machine that has no wave is the empty text and the `ErrorLevel` is
    // "Component Doesn't Support This Control Type".
    let device = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = rt
        .desktop()
        .sound_control("wave", "volume", &device)
        .map(|answer| match answer {
            crate::desktop::SoundControl::Volume(volume) => Value::Float(volume),
            crate::desktop::SoundControl::Switch(on) => {
                Value::Text((if on { "On" } else { "Off" }).into())
            }
        })
        .map_err(|failure| RuntimeError {
            message: failure.the_words_of_the_v1().to_string(),
            line,
        });
    match answer {
        Ok(value) => {
            write_the_answer(
                rt,
                "SoundGetWaveVolume",
                values,
                0,
                value.clone(),
                line,
            )?;
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            write_the_answer(
                rt,
                "SoundGetWaveVolume",
                values,
                0,
                Value::Text("".into()),
                line,
            )?;
            rt.set_the_error_level(Value::Text(failure.message.clone().into()));
            rt.note(format!(
                "the command SoundGetWaveVolume did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `SoundSetWaveVolume, Percent, DeviceNumber`: the volume of the wave of
/// a device.
pub(crate) fn sound_set_wave_volume(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `SoundSetWaveVolume, Percent, DeviceNumber`.
    //
    // On Windows Vista and later the v1 says that the command is the
    // same as the `SoundSet, Percent, Wave, Volume`: measured on the
    // binary of v1.1.37.02, the `ErrorLevel` of a machine
    // that has no wave is "Can't Open Specified Mixer".
    let percent = values.first().map(|value| value.to_text_in(rt)).unwrap_or_default();
    let device = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = resolve_v1_sound_level(rt, "wave", "volume", &percent, &device, line)
        .and_then(|number| {
            rt.desktop()
                .sound_control_is_set("wave", "volume", number, &device)
                .map_err(|failure| RuntimeError {
                    message: failure.the_words_of_the_v1().to_string(),
                    line,
                })
        });
    match answer {
        Ok(()) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(Value::Text("".into()))
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text(failure.message.clone().into()));
            rt.note(format!(
                "the command SoundSetWaveVolume did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

// -- the drives -----------------------------------------------------------------

/// `DriveGet, OutputVar, SubCommand, Value`: a number of a drive.
pub(crate) fn drive_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `DriveGet, OutputVar, SubCommand, Value`.
    let sub_command = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let drive = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = match sub_command.to_ascii_lowercase().as_str() {
        "label" => fs_reg::drive_get_label(rt, &[Value::Text(drive.into())], line, 0),
        "serial" => fs_reg::drive_get_serial(rt, &[Value::Text(drive.into())], line, 0),
        "type" => fs_reg::drive_get_type(rt, &[Value::Text(drive.into())], line, 0),
        "capacity" => fs_reg::drive_get_capacity(rt, &[Value::Text(drive.into())], line, 0),
        "fs" | "filesystem" => fs_reg::drive_get_filesystem(rt, &[Value::Text(drive.into())], line, 0),
        "status" => rt
            .desktop()
            .drive_status(&drive)
            .map(|status| {
                let text = status.unwrap_or_default();
                if text.is_empty() {
                    Value::Text("Invalid".into())
                } else {
                    Value::Text(text.into())
                }
            })
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "statuscd" => fs_reg::drive_get_status_cd(rt, &[Value::Text(drive.into())], line, 0),
        "list" => {
            if drive.is_empty() {
                fs_reg::drive_get_list(rt, &[], line, 0)
            } else {
                fs_reg::drive_get_list(rt, &[Value::Text(drive.into())], line, 0)
            }
        }
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the DriveGet is not known."),
            line,
        }),
    };
    the_answer_that_goes_on(rt, "DriveGet", values, line, answer, true)
}

/// `DriveSpaceFree, OutputVar, Path`: the space of a drive that is free.
pub(crate) fn drive_space_free(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = fs_reg::drive_get_space_free(rt, values.get(1..).unwrap_or(&[]), line, 0);
    the_answer_that_goes_on(rt, "DriveSpaceFree", values, line, answer, true)
}

// -- the processes ---------------------------------------------------------------

/// `Process, SubCommand, PIDOrName, Value`: a question about a process of
/// the machine.
pub(crate) fn process(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Process, SubCommand, PIDOrName, Value`.
    let sub_command = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let which = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let query_which = (!which.trim().is_empty()).then_some(which.as_str());
    let answer = match sub_command.to_ascii_lowercase().as_str() {
        "exist" => rt
            .desktop()
            .process_exist(query_which)
            .map(|pid| Value::Int(pid as i64))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "close" => rt
            .desktop()
            .process_close(&which)
            .map(|pid| Value::Int(pid as i64))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "priority" => {
            let level = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
            rt.desktop()
                .process_set_priority(&level, query_which)
                .map(|pid| match pid {
                    Some(pid) => Value::Int(pid as i64),
                    None => Value::Int(0),
                })
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "wait" => {
            let timeout = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
            let timeout = timeout.trim().parse::<f64>().ok();
            rt.desktop()
                .process_wait(&which, timeout)
                .map(|pid| Value::Int(pid as i64))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "waitclose" => {
            let timeout = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
            let timeout = timeout.trim().parse::<f64>().ok();
            rt.desktop()
                .process_wait_close(&which, timeout)
                .map(|pid| Value::Int(pid as i64))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the Process is not known."),
            line,
        }),
    };
    match answer {
        Ok(value) => {
            rt.set_the_error_level(value.clone());
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Int(0));
            rt.note(format!(
                "the command Process did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

// -- the COM --------------------------------------------------------------------

/// `ComObjActive(CLSID)`: the COM object of a class.
///
/// Measured on the binary of v1.1.37.02: the `ComObjActive` of a class
/// that the machine does not have answers the empty text, and it does not
/// throw.
pub(crate) fn com_obj_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match objects::com_obj_active(rt, values, line, 0) {
        Ok(value) => Ok(value),
        Err(err) => {
            if runtime_ops::com_obj_error() {
                Err(err)
            } else {
                Ok(Value::Text("".into()))
            }
        }
    }
}

/// `ComObjConnect(ComObject, PrefixOrSink)`: the events of a COM object.
pub(crate) fn com_obj_connect(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let call_values: &[Value] =
        if values.len() >= 2 && values[1].to_text_in(rt).is_empty() {
            &values[..1]
        } else {
            values
        };
    match objects::com_obj_connect(rt, call_values, line, 0) {
        Ok(value) => Ok(value),
        Err(err) => {
            if runtime_ops::com_obj_error() {
                Err(err)
            } else {
                Ok(Value::Text("".into()))
            }
        }
    }
}

/// `ComObjFlags(ComObject, NewFlags, Mask)`: the flags of a COM object.
pub(crate) fn com_obj_flags(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_function_of_the_v2(rt, objects::com_obj_flags, values, line)
}

/// `ComObjGet(Name)`: the COM object of a name.
pub(crate) fn com_obj_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match objects::com_obj_get(rt, values, line, 0) {
        Ok(value) => Ok(value),
        Err(err) => {
            if runtime_ops::com_obj_error() {
                Err(err)
            } else {
                Ok(Value::Text("".into()))
            }
        }
    }
}

/// `ComObjQuery(ComObject, SID, IID)`: the interface of a COM object.
pub(crate) fn com_obj_query(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_function_of_the_v2(rt, objects::com_obj_query, values, line)
}

/// `ComObjType(ComObject, InfoType)`: what is known of a COM object.
pub(crate) fn com_obj_type(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_function_of_the_v2(rt, objects::com_obj_type, values, line)
}

/// `ComObjValue(ComObject)`: the value of a COM object.
pub(crate) fn com_obj_value(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_function_of_the_v2(rt, objects::com_obj_value, values, line)
}

// -- the text --------------------------------------------------------------------

/// `StrGet(Source, Length, Encoding)`: the text at an address.
///
/// The v1 reads the memory of the script and the memory of the machine,
/// and the encoding of the machine is the `UTF-16` of the build of
/// Unicode: the handler of the v1 is its own.
pub(crate) fn str_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    super::memory::str_get(rt, values, line, _variant)
}

/// `StrPut(String, Target, Length, Encoding)`: the writing of a text in a
/// memory.
///
/// The v1 writes in the memory of the script and in the memory of the
/// machine, and the handler of the v1 is its own.
pub(crate) fn str_put(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    super::memory::str_put(rt, values, line, _variant)
}

// -- the script ------------------------------------------------------------------

/// `BlockInput, OnOff`: the input of the machine, blocked.
pub(crate) fn block_input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if let Err(failure) = desktop_ops::block_input(rt, values, line, 0) {
        rt.note(format!(
            "the command BlockInput did not do the thing: {}",
            failure.message
        ));
    }
    Ok(Value::Text("".into()))
}

/// `SendMode, Mode`: set the sending mode in v1 (`Input`, `Event`, `Play`, `InputThenPlay`).
/// `ImageSearch, OutputVarX, OutputVarY, X1, Y1, X2, Y2, ImageFile`: sets `ErrorLevel`
/// (`0` = found, `1` = not found, `2` = error/unloadable) without throwing.
pub(crate) fn image_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match desktop_ops::image_search(rt, values, line, 0) {
        Ok(Value::Int(1)) => {
            rt.set_the_error_level(Value::Text("0".into()));
        }
        Ok(_) => {
            rt.set_the_error_level(Value::Text("1".into()));
        }
        Err(err) => {
            write_the_answer(rt, "ImageSearch", values, 0, Value::Text("".into()), line)?;
            write_the_answer(rt, "ImageSearch", values, 1, Value::Text("".into()), line)?;
            rt.set_the_error_level(Value::Text("2".into()));
            rt.note(format!("the command ImageSearch did not do the thing: {}", err.message));
        }
    }
    Ok(Value::Text("".into()))
}

/// `PixelSearch, OutputVarX, OutputVarY, X1, Y1, X2, Y2, ColorID [, Variation, Mode]`:
/// sets `ErrorLevel` (`0` = found, `1` = not found, `2` = error).
pub(crate) fn pixel_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let x1 = values.get(2).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let y1 = values.get(3).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let x2 = values.get(4).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let y2 = values.get(5).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let mode = values
        .get(8)
        .map(Value::to_text)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_rgb = mode.contains("rgb");
    let color_num = values.get(6).and_then(|v| match v {
        Value::Int(n) => Some(*n as u32),
        Value::Float(n) => Some(*n as i64 as u32),
        Value::Text(s) => crate::v1::the_number_of_a_text(s.trim())
            .and_then(|n| n.to_number())
            .map(|n| n as i64 as u32),
        _ => None,
    });
    let Some(c) = color_num else {
        write_the_answer(rt, "PixelSearch", values, 0, Value::Text("".into()), line)?;
        write_the_answer(rt, "PixelSearch", values, 1, Value::Text("".into()), line)?;
        rt.set_the_error_level(Value::Text("2".into()));
        return Ok(Value::Text("".into()));
    };
    let (r, g, b) = if is_rgb {
        ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF)
    } else {
        (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF)
    };
    let hex_rgb = format!("#{r:02x}{g:02x}{b:02x}");
    match rt.desktop().pixel_search(x1, y1, x2, y2, &hex_rgb) {
        Ok(Some((fx, fy))) => {
            write_the_answer(rt, "PixelSearch", values, 0, Value::Int(fx), line)?;
            write_the_answer(rt, "PixelSearch", values, 1, Value::Int(fy), line)?;
            rt.set_the_error_level(Value::Text("0".into()));
        }
        Ok(None) => {
            write_the_answer(rt, "PixelSearch", values, 0, Value::Text("".into()), line)?;
            write_the_answer(rt, "PixelSearch", values, 1, Value::Text("".into()), line)?;
            rt.set_the_error_level(Value::Text("1".into()));
        }
        Err(reason) => {
            write_the_answer(rt, "PixelSearch", values, 0, Value::Text("".into()), line)?;
            write_the_answer(rt, "PixelSearch", values, 1, Value::Text("".into()), line)?;
            rt.set_the_error_level(Value::Text("2".into()));
            rt.note(format!("the command PixelSearch did not do the thing: {reason}"));
        }
    }
    Ok(Value::Text("".into()))
}

pub(crate) fn send_mode(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mode = values.first().map(Value::to_text).unwrap_or_default();
    runtime_ops::set_send_mode(&mode)
        .map(|s| Value::Text(s.into()))
        .map_err(|message| RuntimeError { message, line })
}

/// `Edit`: open the script in an editor (without changing `ErrorLevel`).
pub(crate) fn edit(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if let Some(path) = rt.script_path().map(str::to_string) {
        if let Err(err) = rt.desktop().edit_with_the_default_editor(&path) {
            rt.note(format!("the command Edit did not do the thing: {err}"));
        }
    } else {
        rt.note("the script of this runtime is read from the standard input, so it has no file for an editor to open");
    }
    Ok(Value::Text("".into()))
}

/// `URLDownloadToFile, Url, File`: fetch a file of the network.
///
/// Measured on the binary of v1.1.37.02: the failure of the download is
/// the `ErrorLevel` and not the end of the script: the
/// `URLDownloadToFile, a, b` of a url that is not one goes on, and the
/// `ErrorLevel` is one.
pub(crate) fn url_download_to_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = fs_reg::download(rt, values, line, 0);
    the_answer_of_an_act(rt, "URLDownloadToFile", answer)
}

/// `KeyHistory`: the keys that were pressed.
/// `KeyWait, key`: the v1 checks the name of the key before it waits.
///
/// Measured on the binary of v1.1.37.02: a name that is not a key is
/// "Parameter #1 invalid." with the name under it. The runtime that
/// cannot wait refuses only after the name is known to be a key.
pub(crate) fn key_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
    if crate::keys::resolve_name(&name).is_err() {
        return Err(RuntimeError {
            message: format!("Parameter #1 invalid.\n     Specifically: {name}"),
            line,
        });
    }
    desktop_ops::key_wait(rt, values, line, variant)
}

pub(crate) fn key_history(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    rt.note("the command KeyHistory has no window in headless mode");
    Ok(Value::Text("".into()))
}

/// `ListHotkeys`: the hotkeys of the script.
pub(crate) fn list_hotkeys(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    rt.note("the command ListHotkeys has no window in headless mode");
    Ok(Value::Text("".into()))
}

/// `ListLines [, OnOff]` (leaves `ErrorLevel` untouched).
pub(crate) fn list_lines(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(first) = values.first() else {
        rt.note("the command ListLines has no window in headless mode");
        return Ok(Value::Text("".into()));
    };
    let text = first.to_text_in(rt);
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("on") {
        let _ = runtime_ops::write_setting("listlines", &Value::Int(1));
    } else if trimmed.eq_ignore_ascii_case("off") {
        let _ = runtime_ops::write_setting("listlines", &Value::Int(0));
    } else if let Ok(num) = trimmed.parse::<f64>() {
        let _ = runtime_ops::write_setting("listlines", &Value::Int((num != 0.0) as i64));
    }
    Ok(Value::Text("".into()))
}

/// `ListVars`: the variables of the script, listed.
pub(crate) fn list_vars(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = desktop_ops::list_vars(rt, values, line, 0);
    the_answer_of_an_act(rt, "ListVars", answer)
}

/// `OnExit [, Label, AddRemove]`: the subroutine that runs when the
/// script ends. The v1 names a label or a function; the `-1` takes the
/// registration away.
pub(crate) fn on_exit_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let label = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let label = label.trim().to_string();
    if label.is_empty() {
        return Ok(Value::Text("".into()));
    }
    let add_remove = values
        .get(1)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i64;
    if add_remove == -1 {
        rt.remove_exit_callback(&label);
    } else {
        rt.set_exit_callback(&label, line);
    }
    Ok(Value::Text("".into()))
}

/// `OnMessage(MsgNumber, Callback, MaxThreads)`: a handler for a message.
///
/// The v1 keeps two kinds of handler for a message: the **legacy** one,
/// which the script registers by name, and the ones that are objects. The
/// legacy one is at most one for each number of message, and the name it
/// keeps is the name of the function of the script -- not the spelling that
/// the script wrote.
///
/// Measured on the binary of v1.1.37.02:
///
/// - `OnMessage(0x321)` answers the name of the legacy monitor of `0x321`,
///   and the empty text when there is none.
/// - `OnMessage(0x321, "MyHandler")` answers the name of the monitor that
///   was there before, and the name of the new one when there was none.
///   The name it answers is the name of the function: `OnMessage(0x321,
///   "myhandler")` answers `MyHandler`.
/// - `OnMessage(0x321, "")` takes the monitor away and answers the name it
///   had.
/// - `OnMessage(0x321, "MyHandler", 0)` takes the monitor away as well, and
///   answers the name it had.
/// - A callback that is not an object and not the name of a function of the
///   script answers the empty text, and the failure is silent: the v1 does
///   not raise an error for a name.
/// - A function that needs more than four parameters is refused: the empty
///   text, and no monitor.
/// - A callback that is an object answers the empty text, and the object is
///   registered as a monitor of its own.
pub(crate) fn on_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The number of the message is read the strict way: the v1 keeps the
    // spelling of a hexadecimal constant -- `OnMessage(0x324)` holds the
    // text "0x324" -- and the number of it is the hexadecimal one.
    let number = values
        .first()
        .map(|value| value.to_number_strict().unwrap_or(0.0) as i64)
        .unwrap_or(0);
    // The query: the name of the legacy monitor of the message.
    let Some(callback) = values.get(1) else {
        return Ok(Value::Text(rt.the_legacy_message_handler(number).unwrap_or_default().into()));
    };
    match callback {
        Value::Text(name) => {
            let max_threads = values
                .get(2)
                .map(|value| value.to_number_strict().unwrap_or(1.0) as i64)
                .unwrap_or(1);
            // The empty name takes the monitor away, and so does a
            // `MaxThreads` of zero: the v1 answers the name that the
            // monitor had, and the empty text when there was none.
            if name.is_empty() || max_threads == 0 {
                let previous = rt
                    .forget_a_legacy_message_handler(number)
                    .unwrap_or_default();
                return Ok(Value::Text(previous.into()));
            }
            // The name of a function of the script: the v1 refuses the
            // others, and the answer of the refusal is the empty text.
            let Some((canonical, required)) = rt.the_function_named(name) else {
                return Ok(Value::Text("".into()));
            };
            // The callback of a message takes four parameters: the v1
            // refuses a function that needs more than that.
            if required > 4 {
                return Ok(Value::Text("".into()));
            }
            let previous = rt
                .the_legacy_message_handler(number)
                .map(str::to_string)
                .unwrap_or_else(|| canonical.to_string());
            rt.remember_a_legacy_message_handler(number, canonical.to_string());
            // A message monitor keeps the script alive after its statements
            // end, the way the original AutoHotkey does.
            rt.the_script_asked_to_stay(true);
            // The window of the script watches the message: when it arrives,
            // the desktop queues it and the runtime calls the handler
            // between the statements.
            let _ = rt.desktop().watch_a_message(number);
            Ok(Value::Text(previous.into()))
        }
        Value::Object(_) => {
            // The object is a monitor of its own, and the answer of the v1
            // is the empty text.
            let answer = desktop_ops::on_message(rt, values, line, 0);
            the_answer_of_an_act(rt, "OnMessage", answer)
        }
        // A callback that is neither an object nor a name is a failure of
        // the v1, and the failure is silent.
        _ => Ok(Value::Text("".into())),
    }
}

/// `OutputDebug, Text`: a line in the log of the debugger.
pub(crate) fn output_debug(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = desktop_ops::output_debug(rt, values, line, 0);
    Ok(Value::Text("".into()))
}

/// `Pause, OnOffToggle`: the script, paused.
pub(crate) fn pause(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = match values.first() {
        None | Some(Value::Unset) => Ok(Value::Int(-1)),
        Some(value) => match value.to_text_in(rt).trim().to_ascii_lowercase().as_str() {
            "" | "toggle" | "-1" => Ok(Value::Int(-1)),
            "on" | "1" => Ok(Value::Int(1)),
            "off" | "0" => Ok(Value::Int(0)),
            _ => Err(RuntimeError {
                message: "Parameter #1 invalid.".to_string(),
                line,
            }),
        },
    }
    .and_then(|normalized| desktop_ops::pause(rt, &[normalized], line, 0));
    the_answer_of_an_act(rt, "Pause", answer)
}

/// `PostMessage, Msg, wParam, lParam, Control, WinTitle`: a message to a
/// window.
///
/// The v1 writes the control before the title, and the built-in reads
/// the title in the fourth place: the parameters are put in the order
fn resolve_v1_message_order(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Vec<Value>, RuntimeError> {
    let mut ordered: Vec<Value> = values.iter().take(3).cloned().collect();
    while ordered.len() < 3 {
        ordered.push(Value::Unset);
    }
    let ctrl_val = values.get(3);
    let ctrl_text = ctrl_val.map(|v| v.to_text_in(rt)).unwrap_or_default();
    let wanted = crate::desktop::TheWindowWanted::of(values, 4);
    let criteria_empty = wanted.title.is_empty()
        && wanted.text.is_empty()
        && wanted.exclude_titles.is_empty()
        && wanted.exclude_texts.is_empty();

    let parse_num = |s: &str| -> Option<i64> {
        let t = s.trim();
        let inner = t
            .strip_prefix("ahk_id ")
            .or_else(|| t.strip_prefix("AHK_ID "))
            .unwrap_or(t)
            .trim();
        if let Some(hex) = inner.strip_prefix("0x").or_else(|| inner.strip_prefix("0X")) {
            i64::from_str_radix(hex, 16).ok()
        } else {
            inner.parse::<i64>().ok()
        }
    };

    if criteria_empty {
        match ctrl_val {
            Some(Value::Int(n)) => {
                ordered.push(Value::Int(*n));
                return Ok(ordered);
            }
            Some(Value::Float(n)) => {
                ordered.push(Value::Int(*n as i64));
                return Ok(ordered);
            }
            _ => {
                if let Some(n) = parse_num(&ctrl_text) {
                    ordered.push(Value::Int(n));
                    return Ok(ordered);
                }
            }
        }
    }

    if let Some((_, ctrl_hwnd)) =
        resolve_v1_control_pair(rt, &ctrl_text, &wanted, false, line)?
    {
        ordered.push(Value::Int(ctrl_hwnd as i64));
        return Ok(ordered);
    }

    ordered.push(values.get(3).cloned().unwrap_or(Value::Unset));
    ordered.push(values.get(4).cloned().unwrap_or(Value::Unset));
    Ok(ordered)
}

/// `PostMessage, Msg [, wParam, lParam, Control, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn post_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let ordered = resolve_v1_message_order(rt, values, line)?;
        desktop_ops::post_message(rt, &ordered, line, 0)
    })();
    the_answer_of_an_act(rt, "PostMessage", answer)
}

/// `SendMessage, Msg [, wParam, lParam, Control, WinTitle, WinText, ExcludeTitle, ExcludeText, Timeout]`.
pub(crate) fn send_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = (|| -> Result<Value, RuntimeError> {
        let ordered = resolve_v1_message_order(rt, values, line)?;
        desktop_ops::send_message(rt, &ordered, line, 0)
    })();
    match answer {
        Ok(answer) => {
            rt.set_the_error_level(answer.clone());
            Ok(answer)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("FAIL".into()));
            rt.note(format!(
                "the command SendMessage did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `Reload`: the script, run again.
pub(crate) fn reload(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = desktop_ops::reload(rt, values, line, 0);
    the_answer_of_an_act(rt, "Reload", answer)
}

/// `RunAs, User, Password, Domain`: the script, run as another user.
pub(crate) fn run_as(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = desktop_ops::run_as(rt, values, line, 0);
    Ok(Value::Text("".into()))
}

/// `Shutdown, Flag`: the machine, shut down.
pub(crate) fn shutdown(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = desktop_ops::shutdown(rt, values, line, 0);
    the_answer_of_an_act(rt, "Shutdown", answer)
}

/// `Suspend, OnOffToggle`: the script, suspended.
pub(crate) fn suspend(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = match values.first() {
        None | Some(Value::Unset) => desktop_ops::suspend(rt, &[Value::Int(-1)], line, 0),
        Some(value) => match value.to_text_in(rt).trim().to_ascii_lowercase().as_str() {
            "" | "toggle" | "-1" => desktop_ops::suspend(rt, &[Value::Int(-1)], line, 0),
            "on" | "1" => desktop_ops::suspend(rt, &[Value::Int(1)], line, 0),
            "off" | "0" => desktop_ops::suspend(rt, &[Value::Int(0)], line, 0),
            "permit" => Ok(Value::Text("".into())),
            _ => Err(RuntimeError {
                message: "Parameter #1 invalid.".to_string(),
                line,
            }),
        },
    };
    the_answer_of_an_act(rt, "Suspend", answer)
}

/// `Thread, SubCommand, Value1, Value2`: the thread of the script.
pub(crate) fn thread(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Thread, SubCommand, Value1, Value2`.
    // The v2: `Thread(Priority)`.
    let sub_command = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let answer = match sub_command.to_ascii_lowercase().as_str() {
        // The three settings of the thread are the ones of the v2: the
        // priority, the interrupt (the milliseconds and the lines) and
        // the NoTimers.
        "priority" | "interrupt" => desktop_ops::thread_command(rt, values, line, 0),
        "notimers" => {
            let mut normalized = values.to_vec();
            let flag = match values.get(1) {
                None | Some(Value::Unset) => Some(1),
                Some(v) => {
                    let s = v.to_text_in(rt);
                    let t = s.trim();
                    if t.is_empty() || t.eq_ignore_ascii_case("true") {
                        Some(1)
                    } else if t.eq_ignore_ascii_case("false") {
                        Some(0)
                    } else {
                        v.to_number().map(|n| if n == 0.0 { 0 } else { 1 })
                    }
                }
            };
            if let Some(f) = flag {
                if normalized.len() < 2 {
                    normalized.resize(2, Value::Int(f));
                } else {
                    normalized[1] = Value::Int(f);
                }
            }
            desktop_ops::thread_command(rt, &normalized, line, 0)
        }
        _ => Err(RuntimeError {
            message: "Parameter #1 invalid.".to_string(),
            line,
        }),
    };
    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command Thread did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `ToolTip [, Text, X, Y, WhichToolTip]` (leaves `ErrorLevel` untouched).
pub(crate) fn tool_tip(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
    if text.is_empty() {
        if let Err(err) = rt.desktop().tooltip_show("", 0, 0) {
            rt.note(format!("the command ToolTip did not do the thing: {err}"));
        }
        return Ok(Value::Text("".into()));
    }
    let x_str = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let y_str = values.get(2).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let cursor = if x_str.trim().is_empty() || y_str.trim().is_empty() {
        rt.desktop().mouse_position().unwrap_or((0, 0))
    } else {
        (0, 0)
    };
    let x = if x_str.trim().is_empty() {
        cursor.0
    } else {
        core_strings::text_to_double(&x_str) as i64
    };
    let y = if y_str.trim().is_empty() {
        cursor.1
    } else {
        core_strings::text_to_double(&y_str) as i64
    };
    if let Err(err) = rt.desktop().tooltip_show(&text, x, y) {
        rt.note(format!("the command ToolTip did not do the thing: {err}"));
    }
    Ok(Value::Text("".into()))
}

/// `TrayTip [, Title, Text, Seconds, Options]` (leaves `ErrorLevel` untouched).
pub(crate) fn tray_tip(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let title = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
    let text = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    if let Err(err) = rt.desktop().notify(&title, &text) {
        rt.note(format!("the command TrayTip did not do the thing: {err}"));
    }
    Ok(Value::Text("".into()))
}

fn resolve_v1_statusbar_text(
    rt: &mut Runtime<'_>,
    part: i64,
    title: &str,
    text: &str,
    exclude_title: &str,
    exclude_text: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    let hwnd = if title.is_empty()
        && text.is_empty()
        && exclude_title.is_empty()
        && exclude_text.is_empty()
    {
        let last = rt.the_last_window_of_the_v1().ok_or_else(|| RuntimeError {
            message: desktop_ops::TARGET_WINDOW.to_string(),
            line,
        })?;
        last.trim().parse::<u64>().unwrap_or(0)
    } else if let Ok(listing) = rt.desktop().windows() {
        if crate::desktop::criteria::the_title_is_the_active_window(title) {
            listing
                .iter()
                .find(|w| w.active)
                .map(|w| w.id as u64)
                .ok_or_else(|| RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                })?
        } else {
            let wanted = crate::desktop::TheWindowWanted {
                asked: !title.is_empty(),
                title: title.to_string(),
                text: text.to_string(),
                exclude_titles: if exclude_title.is_empty() {
                    Vec::new()
                } else {
                    vec![exclude_title.to_string()]
                },
                exclude_texts: if exclude_text.is_empty() {
                    Vec::new()
                } else {
                    vec![exclude_text.to_string()]
                },
                direct_hwnd: None,
            };
            let matched = desktop_ops::the_windows_of_the_listing(rt, &listing, &wanted);
            matched
                .first()
                .map(|w| w.id as u64)
                .ok_or_else(|| RuntimeError {
                    message: desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                })?
        }
    } else {
        let mode = runtime_ops::title_match_mode();
        let matched = rt
            .desktop()
            .matching_windows(title, mode)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        let first = matched.first().ok_or_else(|| RuntimeError {
            message: desktop_ops::TARGET_WINDOW.to_string(),
            line,
        })?;
        first.id.trim().parse::<u64>().unwrap_or(0)
    };
    rt.desktop()
        .window_status_bar_text(hwnd, part)
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
}

/// `StatusBarGetText, OutputVar [, Part#, WinTitle, WinText, ExcludeTitle, ExcludeText]`.
pub(crate) fn status_bar_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let part_raw = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let part = if part_raw.trim().is_empty() {
        1
    } else {
        part_raw.trim().parse::<i64>().unwrap_or(1)
    };
    let title = values.get(2).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let text = values.get(3).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let ex_title = values.get(4).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let ex_text = values.get(5).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let answer =
        resolve_v1_statusbar_text(rt, part, &title, &text, &ex_title, &ex_text, line)
            .map(|s| Value::Text(s.into()));
    the_answer_that_goes_on(rt, "StatusBarGetText", values, line, answer, true)
}

/// `StatusBarWait [, BarText, Timeout, Part#, WinTitle, WinText, Interval, ExcludeTitle, ExcludeText]`.
pub(crate) fn status_bar_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let bar_text = values.first().map(|v| v.to_text_in(rt)).unwrap_or_default();
    let seconds_raw = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let part_raw = values.get(2).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let part = if part_raw.trim().is_empty() {
        1
    } else {
        match part_raw.trim().parse::<i64>() {
            Ok(p) if p >= 1 => p,
            _ => {
                rt.set_the_error_level(Value::Text("2".into()));
                rt.note(format!(
                    "the command StatusBarWait did not do the thing (line {line}): Parameter #3 invalid."
                ));
                return Ok(Value::Text("".into()));
            }
        }
    };
    let title = values.get(3).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let text = values.get(4).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let interval_raw = values.get(5).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let interval_ms = interval_raw
        .trim()
        .parse::<u64>()
        .unwrap_or(50)
        .clamp(1, 500);
    let ex_title = values.get(6).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let ex_text = values.get(7).map(|v| v.to_text_in(rt)).unwrap_or_default();

    let limit = if seconds_raw.trim().is_empty() {
        None
    } else {
        Some(core_strings::text_to_double(seconds_raw.trim()).max(0.0) * 1000.0)
    };
    let started = rt.now_ms();
    loop {
        let current = match resolve_v1_statusbar_text(
            rt,
            part,
            &title,
            &text,
            &ex_title,
            &ex_text,
            line,
        ) {
            Ok(s) => s,
            Err(err) => {
                rt.set_the_error_level(Value::Text("2".into()));
                rt.note(format!(
                    "the command StatusBarWait did not do the thing (line {}): {}",
                    err.line, err.message
                ));
                return Ok(Value::Text("".into()));
            }
        };
        let matched = if bar_text.is_empty() {
            current.is_empty()
        } else {
            current.contains(&bar_text)
        };
        if matched {
            rt.set_the_error_level(Value::Text("0".into()));
            return Ok(Value::Text("".into()));
        }
        let waited = rt.now_ms().saturating_sub(started) as f64;
        let left = match limit {
            Some(limit) => {
                if waited >= limit {
                    rt.set_the_error_level(Value::Text("1".into()));
                    return Ok(Value::Text("".into()));
                }
                limit - waited
            }
            None => {
                let left = rt.remaining_ms();
                if left == 0 {
                    rt.set_the_error_level(Value::Text("1".into()));
                    return Ok(Value::Text("".into()));
                }
                left as f64
            }
        };
        rt.sleep_ms((left as u64).clamp(1, interval_ms));
    }
}

/// `SetCapsLockState, On`: the state of the caps lock of the keyboard.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 takes the word
/// "On" and the word "Off" -- and the numbers one and zero -- and the word
/// that is not one of them is refused with "Parameter #1 invalid." and the
/// word under it.
pub(crate) fn set_caps_lock_state_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_the_state_of_a_lock_of_the_v1(rt, values, line, "CapsLock")
}

/// `SetNumLockState, On`: the state of the num lock of the keyboard.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 takes the word
/// "On" and the word "Off" -- and the numbers one and zero -- and the word
/// that is not one of them is refused with "Parameter #1 invalid." and the
/// word under it.
pub(crate) fn set_num_lock_state_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_the_state_of_a_lock_of_the_v1(rt, values, line, "NumLock")
}

/// `SetScrollLockState, On`: the state of the scroll lock of the keyboard.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 takes the word
/// "On" and the word "Off" -- and the numbers one and zero -- and the word
/// that is not one of them is refused with "Parameter #1 invalid." and the
/// word under it.
pub(crate) fn set_scroll_lock_state_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_the_state_of_a_lock_of_the_v1(rt, values, line, "ScrollLock")
}

/// The state of a lock key of the keyboard, as the command of the v1 asks.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the machine that cannot
/// change the state of the key does not fail the script: the `ErrorLevel` is
/// one and the script goes on.
fn set_the_state_of_a_lock_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    lock: &str,
) -> Result<Value, RuntimeError> {
    let word = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    // Measured on the binary of v1.1.37.02 (source/script2.cpp:10869,
    // `SetToggleState`): the v1 does nothing when the state is not
    // written -- the lock is not touched and the command goes on -- and
    // the words "AlwaysOn" and "AlwaysOff" turn the lock on and off.
    let on = match word.trim().to_lowercase().as_str() {
        "" => {
            return super::the_error_level_of_a_command_that_goes_on(rt, Ok(Value::Int(0)));
        }
        "on" | "1" | "alwayson" => true,
        "off" | "0" | "alwaysoff" => false,
        _ => {
            return Err(RuntimeError {
                message: format!("Parameter #1 invalid.\n     Specifically: {word}"),
                line,
            })
        }
    };
    let answer = rt.desktop().set_lock(lock, on).map_err(|reason| RuntimeError {
        message: reason,
        line,
    }).map(|_| Value::Int(0));
    super::the_error_level_of_a_command_that_goes_on(rt, answer)
}

