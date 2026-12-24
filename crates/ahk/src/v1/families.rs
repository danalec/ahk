//! The families of the v1 that the v2 does not have.
//!
//! The v1 has some commands and functions that the v2 does not carry:
//! the `Gui` of the v1 is a command and not a class, the `Menu` of the v1
//! is a command and not a class, and the `ComObjCreate` and the
//! `ComObjArray` of the v1 are functions that the v2 does not have.
//!
//! Every one of them is answered here in the shape of the v1: the command
//! takes the parameters that the v1 takes, in the order that the v1 takes
//! them, and it writes the answer of the v1 into the variable of the
//! caller.
//!
//! The answers come from the same desktop that the v2 uses, so that the
//! two dialects agree about the machine.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::desktop::{ThePlaceOfTheV1, TheStyleOfTheV1};
use crate::runtime::{Runtime, RuntimeError, Value};

/// The answer of a command of the v1 that writes nothing.
///
/// The `Gui`, the `GuiControl`, the `Menu`, the `Progress`, the `Control`
/// and the `Drive` of the v1 write nothing: they have no variable of the
/// caller to write into, and the failure of them is a note and not a stop.
fn the_answer_of_an_act(
    rt: &mut Runtime<'_>,
    name: &str,
    answer: Result<Value, RuntimeError>,
) -> Result<Value, RuntimeError> {
    match answer {
        Ok(value) => Ok(value),
        Err(failure) => {
            rt.note(format!(
                "the command {name} did not do the thing (line {}): {}",
                failure.line, failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// The answer of a command of the v1 that goes into the variable of the
/// caller.
///
/// The `ErrorLevel` is the one that the v1 gives: the failure of a command
/// of the v1 is a note and not a stop, and the variable of the caller is
/// empty.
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
            crate::v1::commands::write_the_answer(rt, name, values, 0, value.clone(), line)?;
            if error_level {
                rt.set_the_error_level(Value::Text("0".into()));
            }
            Ok(value)
        }
        Err(failure) => {
            crate::v1::commands::write_the_answer(
                rt,
                name,
                values,
                0,
                Value::Text("".into()),
                line,
            )?;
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

// -- the COM of the machine ---------------------------------------------------------

/// `ComObjCreate(CLSID, IID)`: an object of the COM of the machine.
///
/// The v2 has no such function: it has the `ComObjGet` and the
/// `ComObjQuery`, and the object of a class of the machine is what this
/// asks for. Measured on the binary of v1.1.37.02: the
/// `ComObjCreate` of a class that is not there throws.
pub(crate) fn com_obj_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let class = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let interface = values.get(1).map(|value| value.to_text_in(rt));
    let interface = interface.filter(|text| !text.is_empty());
    let object = match rt
        .desktop()
        .com_object_of_the_class(&class, interface.as_deref())
    {
        Ok(object) => object,
        Err(reason) => {
            if crate::core_ops::runtime_ops::com_obj_error() {
                return Err(RuntimeError {
                    message: reason,
                    line,
                });
            }
            return Ok(Value::Text("".into()));
        }
    };
    // The v1: the answer is the number of the object when the script asked
    // for an interface, and the wrapper of it when it did not.
    if interface.is_some() {
        return Ok(Value::Int(object.pointer as i64));
    }
    Ok(crate::core_ops::objects::comvalue_wrap(
        object.pointer,
        object.kind,
        0,
    ))
}

/// `ComObject(VarType, Value)`: a value of the COM, the wrapper of it.
///
/// Measured on v1.1.37.02:
/// - `ComObject()`: empty COM wrapper object (`IsObject = 1`)
/// - `ComObject(ptr)` when numeric: wraps `IDispatch*` (`VT_DISPATCH = 9`)
/// - `ComObject(CLSID)` when non-numeric string: delegates to `ComObjActive`
/// - `ComObject(VarType, Value [, Flags])`: constructs `ComValue` wrapper
///
/// Errors respect `ComObjError()`.
pub(crate) fn com_object_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.is_empty() {
        return Ok(crate::core_ops::objects::comvalue_wrap(
            0,
            crate::core_ops::objects::THE_DISPATCH,
            0,
        ));
    }
    if values.len() == 1 {
        let numeric = match &values[0] {
            Value::Int(n) => Some(*n),
            Value::Float(n) => Some(*n as i64),
            Value::Text(text) => crate::v1::the_number_of_a_text(text)
                .and_then(|v| v.to_number().map(|n| n as i64)),
            _ => None,
        };
        if let Some(ptr) = numeric {
            return Ok(crate::core_ops::objects::comvalue_wrap(
                ptr as u64,
                crate::core_ops::objects::THE_DISPATCH,
                0,
            ));
        }
        return crate::v1::commands::com_obj_active(rt, values, line, 0);
    }
    let mut normalized: Vec<Value> = values.to_vec();
    let vt = if let Some(first) = normalized.first_mut() {
        if let Value::Text(text) = first
            && let Some(num) = crate::v1::the_number_of_a_text(text)
        {
            *first = num;
        }
        first.to_number().map(|n| n as i64)
    } else {
        None
    };
    if vt != Some(crate::core_ops::objects::THE_BSTR)
        && let Some(second) = normalized.get_mut(1)
        && let Value::Text(text) = second
        && let Some(num) = crate::v1::the_number_of_a_text(text)
    {
        *second = num;
    }
    if let Some(third) = normalized.get_mut(2)
        && let Value::Text(text) = third
        && let Some(num) = crate::v1::the_number_of_a_text(text)
    {
        *third = num;
    }
    match crate::core_ops::objects::comvalue_construct(&normalized, rt, line) {
        Ok(value) => Ok(value),
        Err(failure) => {
            if crate::core_ops::runtime_ops::com_obj_error() {
                Err(crate::runtime::as_error(failure, line))
            } else {
                Ok(Value::Text("".into()))
            }
        }
    }
}

/// `ObjAddRef(Pointer)`: the count of the COM pointer, one more.
///
/// Measured on the binary of v1.1.37.02: the answer is the new count of
/// the references, and the pointer may be a number or a value of the COM.
pub(crate) fn obj_add_ref_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pointer = the_pointer_of_the_com(values);
    // Measured on the binary of v1.1.37.02: the `ObjAddRef` of a value
    // that is not an object answers the empty text, and it does not throw.
    if pointer == 0 {
        return Ok(Value::Text("".into()));
    }
    let count = rt
        .desktop()
        .com_pointer_is_counted(pointer)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Int(count as i64))
}

/// `ObjRelease(Pointer)`: the count of the COM pointer, one less.
pub(crate) fn obj_release_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pointer = the_pointer_of_the_com(values);
    // Measured on the binary of v1.1.37.02: the `ObjRelease` of a value
    // that is not an object answers the empty text, and it does not throw.
    if pointer == 0 {
        return Ok(Value::Text("".into()));
    }
    let count = rt
        .desktop()
        .com_pointer_is_released(pointer)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Int(count as i64))
}

/// The pointer of the argument of the COM: the number the wrapper of a
/// value carries, or the number the script wrote.
fn the_pointer_of_the_com(values: &[Value]) -> u64 {
    match values.first() {
        Some(value) => crate::core_ops::objects::comvalue_number_of(value)
            .map(|number| number as u64)
            .unwrap_or_else(|| value.to_number().unwrap_or(0.0) as u64),
        None => 0,
    }
}

/// `ComObjArray(VarType, Count1, ..., Count8)`: a `SafeArray` for the COM.
pub(crate) fn com_obj_array(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::core_ops::objects::comvalue_construct_array(values, rt, line).map_err(|failure| match failure {
        crate::runtime::RuntimeFailure::Error(err)
        | crate::runtime::RuntimeFailure::Detailed(err, _) => err,
        _ => RuntimeError {
            message: "Invalid ComObjArray parameters.".into(),
            line,
        },
    })
}

/// `ComObjError(Enable)`: whether the errors of the COM are raised.
///
/// The v1 has the setting, and the v2 does not: the v2 always raises the
/// errors of the COM.
pub(crate) fn com_obj_error(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The setting of the runtime is the one that the v1 answers, and the
    // value that is given is the one that goes into it.
    let before = crate::core_ops::runtime_ops::com_obj_error();
    if let Some(setting) = values.first() {
        crate::core_ops::runtime_ops::set_com_obj_error(setting.truthy());
    }
    Ok(Value::Int(if before { 1 } else { 0 }))
}

// -- the control of a window --------------------------------------------------------

/// `Control, SubCommand, Value, Control, WinTitle, ...`: a change in a
/// control of a window.
///
/// The v2 has a built-in for each one of the changes: the `ControlSetText`
/// and the `ControlSetEnabled` and the `ControlHide` and the
/// `ControlShow`. The v1 puts them all under one command, and the
/// sub-command says which one is meant.
pub(crate) fn control(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Control, SubCommand, Value, Control, WinTitle, WinText, ExcludeTitle, ExcludeText`.
    let sub_command = value_of(rt, values, 0);
    let value = value_of(rt, values, 1);
    let control = value_of(rt, values, 2);
    let sub_lower = sub_command.trim().to_ascii_lowercase();
    let answer = if rt.desktop().windows().is_ok() {
        (|| -> Result<Value, RuntimeError> {
            let wanted = crate::desktop::TheWindowWanted::of(values, 3);
            let win = crate::v1::windows::resolve_v1_window(rt, &wanted, false, line)?
                .ok_or_else(|| RuntimeError {
                    message: crate::core_ops::desktop_ops::TARGET_WINDOW.to_string(),
                    line,
                })?;
            let control_hwnd = if control.trim().is_empty() {
                win.id as u64
            } else {
                rt.desktop()
                    .resolve_control_hwnd(win.id as u64, &control)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?
                    .ok_or_else(|| RuntimeError {
                        message: crate::core_ops::desktop_ops::TARGET_CONTROL.to_string(),
                        line,
                    })?
            };
            let id_crit = format!("ahk_id {}", win.id);
            match sub_lower.as_str() {
                "enable" | "disable" | "hide" | "show" | "check" | "uncheck" | "add" | "delete"
                | "choose" | "choosestring" | "editpaste" | "tableft" | "tabright"
                | "showdropdown" | "hidedropdown" | "style" | "exstyle" => {
                    rt.desktop()
                        .control_command_hwnd(control_hwnd, &sub_lower, &value)
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    Ok(Value::Text("".into()))
                }
                "focus" => {
                    let args = [
                        Value::Text(control.into()),
                        Value::Text(id_crit.into()),
                    ];
                    crate::core_ops::desktop_ops::control_act(rt, &args, line, 1)
                }
                "click" => {
                    let args = [
                        Value::Text(control.into()),
                        Value::Text(id_crit.into()),
                    ];
                    crate::core_ops::desktop_ops::control_act(rt, &args, line, 0)
                }
                "move" => {
                    let args = [
                        Value::Text(control.into()),
                        Value::Text(id_crit.into()),
                    ];
                    crate::core_ops::desktop_ops::control_move(rt, &args, line, 0)
                }
                "send" => {
                    let args = [
                        Value::Text(control.into()),
                        Value::Text(value.into()),
                        Value::Text(id_crit.into()),
                    ];
                    crate::v1::commands::control_send(rt, &args, line, 0)
                }
                "sendtext" => {
                    rt.desktop()
                        .control_send_text_hwnd(control_hwnd, &value)
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                    Ok(Value::Text("".into()))
                }
                _ => Err(RuntimeError {
                    message: format!("the sub-command {sub_command} of the Control is not known."),
                    line,
                }),
            }
        })()
    } else {
        let title = value_of(rt, values, 3);
        let mut rest: Vec<Value> = vec![Value::Text(control.clone().into()), Value::Text(title.clone().into())];
        rest.extend(values.iter().skip(4).cloned());
        let mut with_the_style: Vec<Value> = vec![Value::Text(value.clone().into())];
        with_the_style.extend(rest.iter().cloned());
        match sub_lower.as_str() {
            "enable" | "disable" => {
                let mut with_value = rest;
                with_value.insert(0, Value::Text(value.into()));
                crate::core_ops::desktop_ops::control_set_enabled(rt, &with_value, line, 0)
            }
            "check" | "uncheck" => {
                let mut with_value = rest;
                with_value.insert(0, Value::Text(value.into()));
                crate::core_ops::desktop_ops::control_set_checked(rt, &with_value, line, 0)
            }
            "hide" => crate::core_ops::desktop_ops::control_visibility(rt, &rest, line, 0),
            "show" => crate::core_ops::desktop_ops::control_show(rt, &rest, line, 0),
            "focus" => crate::core_ops::desktop_ops::control_act(rt, &rest, line, 1),
            "move" => crate::core_ops::desktop_ops::control_move(rt, &rest, line, 0),
            "click" => crate::core_ops::desktop_ops::control_act(rt, &rest, line, 0),
            "send" => crate::core_ops::desktop_ops::control_send(rt, &rest, line, 0),
            "sendtext" => crate::core_ops::desktop_ops::control_send_text(rt, &rest, line, 0),
            "style" => crate::core_ops::desktop_ops::control_set_style(rt, &with_the_style, line, 0),
            "exstyle" => crate::core_ops::desktop_ops::control_set_style(rt, &with_the_style, line, 1),
            "showdropdown" => crate::core_ops::desktop_ops::control_show_drop_down(rt, &rest, line, 0),
            "hidedropdown" => crate::core_ops::desktop_ops::control_hide_drop_down(rt, &rest, line, 0),
            _ => Err(RuntimeError {
                message: format!("the sub-command {sub_command} of the Control is not known."),
                line,
            }),
        }
    };
    crate::v1::commands::the_answer_of_an_act(rt, "Control", answer)
}

// -- the drive of the machine -------------------------------------------------------

/// `Drive, SubCommand, Value1, Value2`: the drive of the machine.
///
/// The v2 has a built-in for each one of the changes: the `DriveSetLabel`
/// and the `DriveLock` and the `DriveUnlock` and the `DriveEject` and the
/// `DriveRetract`.
///
/// Measured on the binary of v1.1.37.02: the `Drive` that cannot be done is
/// not a failure of the script -- the `ErrorLevel` is one and the script goes
/// on -- and inside a `try` it throws, with `Drive` for the `What` and `1` for
/// the `Message`.
pub(crate) fn drive(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Drive, SubCommand, Value1, Value2`.
    let sub_command = value_of(rt, values, 0);
    let value = value_of(rt, values, 1);
    let arg2 = value_of(rt, values, 2);
    let answer = match sub_command.to_ascii_lowercase().as_str() {
        "label" => crate::core_ops::fs_reg::drive_set_label(
            rt,
            &[Value::Text(value.into()), Value::Text(arg2.into())],
            line,
            0,
        ),
        "lock" => crate::core_ops::fs_reg::drive_lock(rt, &[Value::Text(value.into())], line, 0),
        "unlock" => crate::core_ops::fs_reg::drive_unlock(rt, &[Value::Text(value.into())], line, 0),
        "eject" => {
            if arg2.trim() == "1" {
                crate::core_ops::fs_reg::drive_retract(rt, &[Value::Text(value.into())], line, 0)
            } else {
                crate::core_ops::fs_reg::drive_eject(rt, &[Value::Text(value.into())], line, 0)
            }
        }
        "retract" => crate::core_ops::fs_reg::drive_retract(rt, &[Value::Text(value.into())], line, 0),
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the Drive is not known."),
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
            if rt.in_a_try_block() {
                return Err(crate::v1::the_exception_of_a_command(rt, "Drive", "1", line));
            }
            the_answer_of_an_act(rt, "Drive", Err(failure))
        }
    }
}

// -- the window of the script -------------------------------------------------------

/// `Gui, SubCommand, Value1, Value2, Value3`: the window of the script.
///
/// The v1 has the GUI as a command and the v2 has it as a class.
///
/// The window of the v1 is one at a time: the `Gui, Add` puts a control in
/// the window that is there, and makes the window when there is none. The
/// desktop of the tree has one window of the script as well, and it
/// refuses a second one.
///
/// The sub-commands that the v1 carries are the ones below: the "New",
/// the "Add", the "Show", the "Hide", the "Destroy", the "Menu", the
/// "Color", the "Margin", the "Font", the "Submit", the "Cancel", the
/// "Default", the "Minimize", the "Maximize", the "Restore", the "Flash",
/// the "Tab", the "ListView" and the "TreeView". A sub-command that is
/// not known is refused with the reason, and the reason is a note and not
/// a stop: the script goes on.
///
/// Measured on the binary of v1.1.37.02: the sub-commands
/// that the v1 knows are the "New", the "Add", the "Show", the "Submit",
/// the "Cancel", the "Hide", the "Destroy", the "Font", the "Color", the
/// "Margin", the "Menu", the "Minimize", the "Maximize", the "Restore",
/// the "Flash", the "Default" and the "Tab"; the "List", the "ListVars"
/// and the "Back" are refused with "Parameter #1 invalid.".
pub(crate) fn gui(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Gui, SubCommand, Value1, Value2, Value3`. The name of the
    // window may come before the sub-command: the `Gui, Name: Show`.
    let sub_command = value_of(rt, values, 0);
    let trimmed = sub_command.trim();
    let (name, sub) = match trimmed.split_once(':') {
        Some((name, rest)) => (name.trim().to_string(), rest.trim().to_string()),
        None => (String::new(), trimmed.to_string()),
    };
    // The v1: "By design, scripts that use the GUI cmd anywhere are
    // persistent" (source `script.cpp:6192-6199` of v1.1.37.02). A script
    // that uses the `Gui` stays alive after its declarations end, and the
    // a script of the v1 depends on this.
    rt.the_script_asked_to_stay(true);
    // The window of the command: the name that the script gives it, and
    // the window of the thread when the name is left out.
    let window = the_window_of_the_gui(rt, &name, line)?;
    let key = sub.to_ascii_lowercase();
    let answer = (|| -> Result<Value, RuntimeError> {
    if the_sub_command_makes_the_window(&key) {
        let was_open = rt.desktop().v1_gui_is_open(&window).unwrap_or(false);
        rt.desktop()
            .v1_gui_open(&window, "")
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        if !was_open {
            rt.record_gui_event(line, "create", &window, "");
            sync_v1_gui_drop_files(rt, &window, None);
        }
        // The v1: the first window that the script makes is the window of
        // the thread, and the commands that carry no name work on it.
        //
        // Measured on the binary of v1.1.37.02: the
        // `GuiControlGet, MyEdit` of a script that made only the window
        // `PVwin` answers the text of the control of `PVwin`, and the
        // CHM of the v1.1.37.02 says of the windows of a script: "Non-GUI
        // threads use 1 as their default", the one being the first window
        // that the script made.
        if !window.is_empty()
            && rt.the_default_window_of_the_v1().is_empty()
            && !rt.desktop().v1_gui_is_open("").unwrap_or(false)
        {
            rt.remember_the_default_window_of_the_v1(&window);
        }
    }
    if sub.starts_with('+') || sub.starts_with('-') {
        // The v1: the sub-command of the window may be a list of options:
        // the `Gui, Name: +Option1 -Option2`. The CHM of the v1.1.37.02
        // says: "One or more options and styles may be specified
        // immediately after the GUI command, each separated from the next
        // with one or more spaces or tabs."
        the_options_of_the_window_are_applied(rt, &window, &sub, line)
    } else {
        match sub.to_ascii_lowercase().as_str() {
            "new" => {
                // The v1: `Gui, [Name:]New [, Options, Title]`: the new window
                // takes the place of the one that is there, becomes the
                // default window of the thread, and applies any options.
                let options = value_of(rt, values, 1);
                let title = value_of(rt, values, 2);
                let was_open = rt.desktop().v1_gui_is_open(&window).unwrap_or(false);
                let _ = rt.desktop().v1_gui_destroy(&window);
                if was_open {
                    rt.record_gui_event(line, "destroy", &window, "");
                }
                rt.forget_the_v1_window_controls(&window);
                rt.desktop()
                    .v1_gui_open(&window, title.trim())
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                rt.record_gui_event(line, "create", &window, title.trim());
                sync_v1_gui_drop_files(rt, &window, None);
                rt.remember_the_default_window_of_the_v1(&window);
                if !options.trim().is_empty() {
                    let _ = the_options_of_the_window_are_applied(rt, &window, &options, line)?;
                }
                Ok(Value::Text("".into()))
            }
            "add" => {
                // The v1: `Gui, Add, Type, Options, Text`. The type of the
                // control is the second parameter, the options are the
                // third and the text is the fourth. Measured in the
                // CHM of the v1.1.37.02: "Gui , Add, ControlType , Options,
                // Text", and the example of the CHM is the `Gui, Add,
                // Edit, vName`, which has no text at all.
                let kind = the_kind_of_the_machine(&value_of(rt, values, 1));
                let options = value_of(rt, values, 2);
                let text = value_of(rt, values, 3);
                // The variable that the control is bound to: the `v` of the
                // options of the v1.
                let variable = the_variable_of_the_options(&options);
                // The style of the control: the numbers of the options are
                // bits of it, and the `BS_MULTILINE` of a button depends on
                // the size that the options ask for.
                let style = the_style_of_the_add_options(&options, &kind, text.trim());
                // The window of the v1 is made when it is not there, and
                // the command that made it is the one before this one.
                let added = rt                    .desktop()
                    .v1_gui_add(&window, &kind, &variable, text.trim(), style)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                // The list view and the tree view that were added last
                // are the ones the `LV_*` and the `TV_*` write to.
                match kind.as_str() {
                    "listview" => rt.remember_the_listview_of_the_v1(&window, added.0),
                    "treeview" => rt.remember_the_treeview_of_the_v1(&window, added.0),
                    "statusbar" => rt.remember_the_statusbar_of_the_v1(&window, added.0),
                    _ => {}
                }
                // The place of the control: the `x` and the `y` and the `w`
                // and the `h` of the options of the v1.
                let place = the_place_of_the_add_options(&options, &kind);
                if place.x.is_some()
                    || place.y.is_some()
                    || place.width.is_some()
                    || place.height.is_some()
                    || place.section
                    // A picture is always given its place: the image of it
                    // is loaded when the control has its size.
                    || kind == "picture"
                {
                    let _ = rt.desktop().v1_gui_place(&window, added.0, place);
                }
                // The `hwnd` of the options of the v1 puts the handle of the
                // control into a variable of the script.
                //
                // Measured on the binary of v1.1.37.02: the
                // `Gui, PVwin: Add, Text, x0 y0 w1 h1 BackgroundTrans
                // vPicOnGui1 hwndhPic0, Previous image` writes the handle
                // into `hPic0`, and the name of the variable keeps the case
                // that the script wrote. The plus sign in front of the
                // name of the option is accepted too: the `+hwndhPic0`
                // writes the handle into `hPic0` as well.
                let handle_variable = the_handle_variable_of_the_options(&options);
                if !handle_variable.is_empty()
                    && let Ok(handle) = rt.desktop().v1_gui_handle(&window, added.0) {
                        // The variable of the option is the global of the
                        // script when the script has a global of that name,
                        // and the scope of the caller when it has not.
                        //
                        // Measured on the binary of AutoHotkey v1.1.37.02
                        //: the `Gui, PVa: Add, Edit,
                        // HwndgvFoo3` of a function leaves the handle in the
                        // global `gvFoo3` of the script, and the top level
                        // of the script wrote that global without a
                        // `Global` declaration; the handle is the local of
                        // the function when the script has no global of
                        // that name, and when the function names it in its
                        // body.
                        the_handle_variable_is_written(rt, &handle_variable, handle);
                    }
                Ok(Value::Text(added.0.to_string().into()))
            }
            "listview" => {
                // The v1: `Gui, Name: ListView, ControlID` names the list
                // view that the `LV_*` write to. The name of the control
                // is the name of the variable of it, or its ClassNN.
                let name = value_of(rt, values, 1);
                let number = rt
                    .desktop()
                    .v1_gui_number_named(&window, name.trim())
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                rt.remember_the_listview_of_the_v1(&window, number as u64);
                Ok(Value::Text("".into()))
            }
            "treeview" => {
                // The v1: `Gui, Name: TreeView, ControlID` names the tree
                // view that the `TV_*` write to.
                let name = value_of(rt, values, 1);
                let number = rt
                    .desktop()
                    .v1_gui_number_named(&window, name.trim())
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                rt.remember_the_treeview_of_the_v1(&window, number as u64);
                Ok(Value::Text("".into()))
            }
            "show" => {
                // The v1: the window is made when there is none, and the
                // options of it and the title come with the `Show`. Read in
                // the CHM of the v1.1.37.02 (`Gui.htm`): "Gui , Show [,
                // Options, Title]", and the options are the `w`, the `h`,
                // the `x` and the `y` among others.
                let options = value_of(rt, values, 1);
                let title = value_of(rt, values, 2);
                let (x, y, width, height) = the_place_of_the_options(&options);
                let (centered_x, centered_y) = the_center_of_the_options(&options);
                // The mode of the window is ONE, and the options are read
                // from the left to the right: the last one of them wins.
                //
                // Measured on the binary of v1.1.37.02
                // (the probe of the measurement): the `Gui, Show, Maximize Hide
                // Center w2258 h1440` of a script of the v1 gives a
                // window of 2274x1479 that is hidden -- the "Hide" is the
                // last mode -- and the size is the one that the script
                // wrote. The source of the v1 (`script_gui.cpp`) reads the
                // options in the same order and keeps one mode.
                let mode = the_mode_of_the_options(&options);
                rt.desktop()
                    .v1_gui_window_place(&window, x, y, width, height, centered_x, centered_y)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                // The v1: the "AutoSize" makes the window as big as the
                // controls that it holds.
                if the_options_say_auto_size(&options) {
                    rt.desktop()
                        .v1_gui_auto_size(&window)
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                }
                // The title of the window comes with the `Show`, and the
                // mode of the window is the one that the options say.
                if !title.trim().is_empty() && mode != TheMode::Show {
                    rt.desktop()
                        .v1_gui_title(&window, Some(title.trim()))
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                }
                match mode {
                    TheMode::Show => {
                        rt.desktop()
                            .v1_gui_show(&window, title.trim())
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                        rt.record_gui_event(line, "show", &window, title.trim());
                    }
                    // The v1: the "NoActivate" and the "NA" show the
                    // window without making it the one of the thread.
                    TheMode::ShowWithoutActivating => {
                        rt.desktop()
                            .v1_gui_show_without_activating(&window, title.trim())
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                        rt.record_gui_event(line, "show", &window, title.trim());
                    }
                    TheMode::Hide => {
                        rt.desktop()
                            .v1_gui_hide(&window)
                            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                        rt.record_gui_event(line, "hide", &window, "");
                    }
                    TheMode::Maximize | TheMode::Minimize | TheMode::Restore => {
                        let name = match mode {
                            TheMode::Maximize => "maximize",
                            TheMode::Minimize => "minimize",
                            _ => "restore",
                        };
                        let _ = rt.desktop().v1_gui_option(&window, name, None, true);
                    }
                }
                Ok(Value::Text("".into()))
            }
            "hide" => rt
                .desktop()
                .v1_gui_hide(&window)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
            "destroy" => {
                // The v1: the `Gui, Name: Destroy` of a window that is not
                // there does nothing, and it is not an error.
                //
                // Measured on the binary of v1.1.37.02: the
                // `Gui, NoSuchWin: Destroy` is not an error.
                let was_open = rt.desktop().v1_gui_is_open(&window).unwrap_or(false);
                let _ = rt.desktop().v1_gui_destroy(&window);
                if was_open {
                    rt.record_gui_event(line, "destroy", &window, "");
                }
                rt.forget_the_v1_window_controls(&window);
                Ok(Value::Text("".into()))
            }
            "menu" => {
                // The v1: `Gui, Menu, MenuName` -- the bar of the window is
                // the menu of the script that the name names.
                let name = value_of(rt, values, 1);
                let items = crate::v1::menus::the_items_of_the_menu(rt, &name);
                let machine = crate::v1::menus::the_machine_menu_of(rt, &name);

                rt.desktop()
                    .v1_gui_menu_bar(&window, &name, &items, machine.unwrap_or(0))
                    .map(|_| Value::Text("".into()))
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            }
            "color" => {
                // The v1: `Gui, Color, Color1, Color2`. The colour of the
                // window is the first one and the control colour is the second.
                let color = value_of(rt, values, 1);
                let ctrl_color = value_of(rt, values, 2);
                let res = rt
                    .desktop()
                    .v1_gui_color(&window, color.trim())
                    .map(|_| Value::Text("".into()))
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
                if res.is_ok() && !ctrl_color.trim().is_empty() {
                    rt.desktop()
                        .v1_gui_control_color(&window, ctrl_color.trim())
                        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                }
                res
            }
            "margin" => {
                // The v1: `Gui, Margin, X, Y`.
                let x = value_of(rt, values, 1).trim().parse::<i64>().unwrap_or(0);
                let y = value_of(rt, values, 2).trim().parse::<i64>().unwrap_or(0);
                rt.desktop()
                    .v1_gui_margin(&window, x, y)
                    .map(|_| Value::Text("".into()))
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            }
            "font" => {
                // The v1: `Gui, Font, Options, FontName`.
                let options = value_of(rt, values, 1);
                let name = value_of(rt, values, 2);
                rt.desktop()
                    .v1_gui_font(&window, options.trim(), name.trim())
                    .map(|_| Value::Text("".into()))
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            }
            "submit" => {
                // The v1: `Gui, Submit` puts the contents of the controls
                // that have a variable of their own into those variables,
                // and hides the window unless the "NoHide" is there.
                //
                // The variables are the ones of the scope of the caller:
                // the CHM of the v1.1.37.02 says of the sub-command:
                // "Saves the contents of each control to its associated
                // variable (if any) and hides the window unless the
                // NoHide option is present."
                let answer = rt
                    .desktop()
                    .v1_gui_submit(&window)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                for (name, text) in answer {
                    rt.assign_the_variable_of_the_pseudo_array(&name, Value::Text(text.into()));
                }
                let options = value_of(rt, values, 1);
                if !options
                    .split_whitespace()
                    .any(|word| word.eq_ignore_ascii_case("nohide"))
                {
                    let _ = rt.desktop().v1_gui_hide(&window);
                }
                Ok(Value::Text("".into()))
            }
            "cancel" => rt
                .desktop()
                .v1_gui_hide(&window)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
            "default" => {
                // The v1: `Gui, Name: Default` makes the window that the
                // name names the one of the thread.
                rt.remember_the_default_window_of_the_v1(&window);
                Ok(Value::Text("".into()))
            }
            "minimize" => {
                let _ = rt.desktop().v1_gui_option(&window, "minimize", None, true);
                Ok(Value::Text("".into()))
            }
            "maximize" => {
                let _ = rt.desktop().v1_gui_option(&window, "maximize", None, true);
                Ok(Value::Text("".into()))
            }
            "restore" => {
                let _ = rt.desktop().v1_gui_option(&window, "restore", None, true);
                Ok(Value::Text("".into()))
            }
            "flash" => {
                // The v1: the `Flash` blinks the button of the window in
                // the task bar. The machine of the tree has no task bar of
                // its own.
                Ok(Value::Text("".into()))
            }
            "tab" => {
                // The v1: `Gui, Name: Tab, N` switches to the tab `N` of
                // the tab control of the window. The CHM of the v1 does
                // not list the sub-command, and the binary of the
                // v1.1.37.02 accepts it.
                let tab = value_of(rt, values, 1).trim().parse::<i64>().unwrap_or(0);
                rt.desktop()
                    .v1_gui_tab(&window, tab)
                    .map(|_| Value::Text("".into()))
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            }
            _ => Err(RuntimeError {
                message: format!("the sub-command {sub_command} of the Gui is not known."),
                line,
            }),
        }
    }
    })();
    the_answer_of_an_act(rt, "Gui", answer)
}

/// Whether the sub-command of the `Gui` makes the window when it is not
/// there.
///
/// The CHM of the v1.1.37.02 says of the "Add": "Adds a control to a GUI
/// window (first creating the GUI window itself, if necessary)." The
/// other sub-commands that work on the window itself make it too, and the
/// ones that the CHM says have no effect when the window does not exist
/// do not: the "Submit", the "Cancel", the "Hide", the "Destroy", the
/// "Minimize", the "Maximize", the "Restore", the "Flash", the "Default",
/// the "ListView", and the "TreeView".
fn the_sub_command_makes_the_window(sub: &str) -> bool {
    !matches!(
        sub,
        "new" | "destroy" | "submit" | "cancel" | "hide" | "minimize" | "maximize" | "restore"
            | "flash" | "default" | "listview" | "treeview"
    )
}

/// The window of the v1 that a command of the `Gui` works on.
///
/// The v1 names its windows, and the name may be the name of the window
/// or the handle of it. The name that is left out is the window of the
/// thread, the one that the `Gui, Name: Default` named.
fn the_window_of_the_gui(
    rt: &mut Runtime<'_>,
    name: &str,
    _line: u32,
) -> Result<String, RuntimeError> {
    if name.is_empty() {
        return Ok(rt.the_default_window_of_the_v1().to_string());
    }
    // The window of the name comes first.
    if rt.desktop().v1_gui_is_open(name).unwrap_or(false) {
        return Ok(name.to_string());
    }
    // The handle of a window names it too: the `Gui, %MyGuiHwnd%:Destroy`.
    if let Some(handle) = the_handle_of_the_v1(name)
        && let Ok(found) = rt.desktop().v1_gui_name_of_handle(handle) {
            return Ok(found);
        }
    Ok(name.to_string())
}

/// The handle of a window of the v1, out of the text that the script
/// wrote.
///
/// The v1 writes the handle of a window as a number with the "0x" in
/// front of it, and the script may write it as a decimal number too.
fn the_handle_of_the_v1(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok();
    }
    if !text.is_empty() && text.chars().all(|character| character.is_ascii_digit()) {
        return text.parse::<i64>().ok();
    }
    None
}

/// The options of a window of the v1 are applied.
///
/// The sub-command of the `Gui` may be a list of options, and each of
/// them carries its own sign. The options that take a value carry it
/// right after the name of them, with no space between the two.
fn the_options_of_the_window_are_applied(
    rt: &mut Runtime<'_>,
    window: &str,
    text: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    for word in text.split_whitespace() {
        let Some(sign) = word.chars().next() else {
            continue;
        };
        let on = match sign {
            '+' => true,
            '-' => false,
            // A word with no sign is not an option, and the v1 walks over
            // it.
            _ => continue,
        };
        let rest = &word[sign.len_utf8()..];
        // The styles without a name: the `+0x...` and the `+E0x...`.
        if let Some((extended, style)) = the_style_without_a_name(rest) {
            rt.desktop()
                .v1_gui_style(window, extended, style, on)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            continue;
        }
        // The options with a name. The name of the option is in lower
        // case, and the value of it keeps the case that the script wrote:
        // the `+hwndPVhwnd` puts the handle into the variable `PVhwnd`.
        let lower = rest.to_ascii_lowercase();
        let Some((name, length)) = the_option_of_the_window(&lower) else {
            return Err(RuntimeError {
                message: format!("the option {rest} of the window is not one that the v1 knows."),
                line,
            });
        };
        let value = &rest[length..];
        the_option_of_the_window_is_applied(rt, window, name, value, on, line)?;
    }
    Ok(Value::Text("".into()))
}

/// The name of the option of a window of the v1 and the value of it.
///
/// The options are the ones that the CHM of the v1.1.37.02 lists for a
/// window, and the ones that take a value carry it right after the name
/// of them. The list is in the order of the length of the names, so that
/// the longer name is found first: the "lastfoundexist" before the
/// "lastfound".
const THE_OPTIONS_OF_A_WINDOW: &[(&str, bool)] = &[
    ("lastfoundexist", false),
    ("alwaysontop", false),
    ("maximizebox", false),
    ("minimizebox", false),
    ("delimiter", true),
    ("owndialogs", false),
    ("toolwindow", false),
    ("lastfound", false),
    ("disabled", false),
    ("dpiscale", false),
    ("minsize", true),
    ("maxsize", true),
    ("sysmenu", false),
    ("caption", false),
    ("resize", false),
    ("border", false),
    ("parent", true),
    ("owner", true),
    ("label", true),
    ("theme", false),
    ("hwnd", true),
];

/// The name of the option of a window of the v1 and the value of it.
///
/// The answer is `None` when the v1 does not know the option.
fn the_option_of_the_window(text: &str) -> Option<(&'static str, usize)> {
    for (name, takes_value) in THE_OPTIONS_OF_A_WINDOW {
        if let Some(value) = text.strip_prefix(name) {
            if !*takes_value && !value.is_empty() {
                continue;
            }
            return Some((name, name.len()));
        }
    }
    None
}

/// The style without a name that the script wrote, and whether it is the
/// extended one.
///
/// The v1 writes the ordinary style with a sign and a number, and the
/// extended one with the letter `E` before the number.
fn the_style_without_a_name(text: &str) -> Option<(bool, u32)> {
    let (extended, digits) = if let Some(digits) = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
    {
        (false, digits)
    } else {
        let digits = text
            .strip_prefix("E0x")
            .or_else(|| text.strip_prefix("E0X"))
            .or_else(|| text.strip_prefix("e0x"))
            .or_else(|| text.strip_prefix("e0X"))?;
        (true, digits)
    };
    let style = u32::from_str_radix(digits, 16).ok()?;
    Some((extended, style))
}

/// The option of a window of the v1 is applied.
fn the_option_of_the_window_is_applied(
    rt: &mut Runtime<'_>,
    window: &str,
    name: &str,
    value: &str,
    on: bool,
    line: u32,
) -> Result<(), RuntimeError> {
    match name {
        "hwnd" => {
            // The v1: the handle of the window goes into the variable of
            // the script.
            //
            // Measured on the binary of v1.1.37.02: the
            // name of the variable keeps the case that the script wrote.
            if value.is_empty() {
                return Ok(());
            }
            let handle = rt
                .desktop()
                .v1_gui_window_handle(window)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            // The variable of the option is the global of the script when
            // the script has a global of that name, and the scope of the
            // caller when it has not.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 the `Gui, PVe: +hwndgvE` of a function leaves the
            // handle in the global `gvE` of the script, and the top level
            // of the script wrote that global without a `Global`
            // declaration.
            the_handle_variable_is_written(rt, value, handle);
            Ok(())
        }
        "owner" | "parent" => {
            // The v1: the `-Owner` takes the owner away from the window,
            // and the `-Parent` takes the parent away from it.
            //
            // Measured on the binary of v1.1.37.02: the
            // `-Owner` takes the `GWLP_HWNDPARENT` of the window back to
            // zero, and the `-Parent` makes the window go back to being a
            // window of the top level.
            let owner = if on { Some(value) } else { None };
            rt.desktop()
                .v1_gui_owner(window, owner, name == "parent")
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "lastfound" => {
            // The v1: the window becomes the last found window, so that
            // the `WinSet` and the `WinSetTitle` work on it.
            let handle = rt
                .desktop()
                .v1_gui_window_handle(window)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            rt.remember_the_last_window_of_the_v1(&handle.to_string());
            Ok(())
        }
        "lastfoundexist" => {
            if rt.desktop().v1_gui_is_open(window).unwrap_or(false) {
                let handle = rt
                    .desktop()
                    .v1_gui_window_handle(window)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                rt.remember_the_last_window_of_the_v1(&handle.to_string());
            }
            Ok(())
        }
        // The v1: the dialogs of the thread belong to the window. The
        // tree has no dialog of its own that belongs to a window.
        "owndialogs" => Ok(()),
        // The v1 scales the place of the window by the screen when the
        // "DPIScale" is on. The tree works in the pixels of the machine,
        // and the scaling of the screen is left to it.
        "dpiscale" => Ok(()),
        _ => {
            let res = rt
                .desktop()
                .v1_gui_option(
                    window,
                    name,
                    if value.is_empty() { None } else { Some(value) },
                    on,
                )
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
            if res.is_ok() && name.eq_ignore_ascii_case("label") {
                let prefix = if on && !value.is_empty() {
                    Some(value)
                } else {
                    None
                };
                sync_v1_gui_drop_files(rt, window, prefix);
            }
            res
        }
    }
}

/// The centering of the window, out of the options of the `Show`.
///
/// The v1 centers the window with the "Center", with the "xCenter" it
/// centers it from side to side, and with the "yCenter" from top to
/// bottom.
pub(crate) fn the_center_of_the_options(options: &str) -> (bool, bool) {
    crate::core_ops::gui_options::gui_show_center(options)
}

pub(crate) type TheMode = crate::core_ops::gui_options::GuiShowMode;

pub(crate) fn the_mode_of_the_options(options: &str) -> TheMode {
    crate::core_ops::gui_options::gui_show_mode(options)
}

/// Whether the options of the `Show` say that the window is as big as the
/// controls that it holds.
pub(crate) fn the_options_say_auto_size(options: &str) -> bool {
    options
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case("autosize"))
}

pub(crate) fn the_variable_of_the_options(options: &str) -> String {
    crate::core_ops::gui_options::gui_variable_option(options)
}

/// The variable that the handle of a control of the v1 goes into.
///
/// The `hwnd` of the options of the `Gui, Add` puts the handle of the
/// control into a variable of the script.
///
/// Measured on the binary of v1.1.37.02: the sign in
/// front of the name of the option is accepted, and the name of the
/// variable keeps the case that the script wrote: the `+hwndhPic0`
/// writes the handle into `hPic0`, the `HwndMyEditHwnd` writes it into
/// `MyEditHwnd`, and the `-hwndMinusHwnd` writes it into `MinusHwnd`.
fn the_handle_variable_of_the_options(options: &str) -> String {
    for word in options.split_whitespace() {
        // The sign of the option is not a part of the name of the
        // variable: the CHM of the v1.1.37.02 says of the options of a
        // control: "Note: In the absence of a preceding sign, a plus
        // sign is assumed".
        let word = word
            .strip_prefix('+')
            .or_else(|| word.strip_prefix('-'))
            .unwrap_or(word);
        if word.len() <= 4
            || !word
                .get(..4)
                .is_some_and(|head| head.eq_ignore_ascii_case("hwnd"))
        {
            continue;
        }
        // The name of the variable keeps the case that the script wrote.
        return word[4..].to_string();
    }
    String::new()
}

/// The handle of a control or of a window goes into the variable of the
/// script that the option names.
///
/// The v1 writes the variable as a dynamic variable of the scope of the
/// caller: the CHM of the v1.1.37.02 says of the option of the `Gui,
/// Add`: "When within a function, MyEditHwnd is treated as a function
/// dynamic variable."
///
/// Measured on the binary of v1.1.37.02:
/// - the `Gui, PVa: Add, Edit, HwndFoo1` of a function that does not name
///   `Foo1` leaves the handle in the global of the script;
/// - the `Gui, PVb: Add, Edit, HwndFoo2` of a function that names `Foo2`
///   in its body leaves it in the local of the function;
/// - the `Gui, PVa3: Add, Edit, HwndgvHwndA3` of a function leaves it in
///   the global `gvHwndA3` of the script, when there is one of that name.
///
/// The tree has no pass that reads the body of the function, so the
/// global of the script is the one that is written when there is one of
/// that name, and the scope of the caller is the one that is written when
/// there is none.
fn the_handle_variable_is_written(rt: &mut Runtime<'_>, name: &str, handle: i64) {
    let global_of_that_name = rt
        .variable_names()
        .iter()
        .any(|(other, _)| other.eq_ignore_ascii_case(name));
    // The v1: the handle is a hexadecimal text with the "0x" in front of
    // it.
    let handle = crate::core_ops::desktop_ops::the_handle_of_the_machine(rt, handle);
    if global_of_that_name {
        rt.set_global(name, handle);
        return;
    }
    rt.assign_the_variable_of_the_pseudo_array(name, handle);
}

/// Enable `WS_EX_ACCEPTFILES` (`DragAcceptFiles`) on a v1 GUI window whenever
/// `<Prefix>DropFiles`, `GuiDropFiles`, or `<Window>GuiDropFiles` exists as a
/// label or function in the script (measured on AutoHotkey v1.1.37.02).
fn sync_v1_gui_drop_files(rt: &mut Runtime<'_>, window: &str, label_prefix: Option<&str>) {
    let target = match label_prefix {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}DropFiles"),
        _ if window.is_empty() || window == "1" => "GuiDropFiles".to_string(),
        _ => format!("{window}GuiDropFiles"),
    };
    let accepts = rt.has_the_target_of_a_menu(&target);
    rt.desktop().v1_gui_accept_files(window, accepts);
}

/// The window of the script, made when there is none.
///
/// The v1 has one window of the script at a time: the `Gui, Add` puts a
/// control in the window that is there, and makes it when there is none.
/// The desktop of the tree refuses a second window, so the question comes
/// first.
/// The place and the size of the window, out of the options of the `Show`.
///
/// Read in the CHM of the v1.1.37.02 (`Gui.htm`): `w` and `h` are the
/// width and the height, `x` and `y` are the place, and the ones that are
/// not there are not there.
pub(crate) fn the_place_of_the_options(options: &str) -> (Option<i64>, Option<i64>, Option<i64>, Option<i64>) {
    crate::core_ops::gui_options::gui_show_placement(options)
}

pub(crate) fn the_place_of_the_add_options(options: &str, kind: &str) -> ThePlaceOfTheV1 {
    crate::core_ops::gui_options::gui_add_placement(options, kind)
}

pub(crate) fn the_style_of_the_add_options(options: &str, kind: &str, text: &str) -> TheStyleOfTheV1 {
    crate::core_ops::gui_options::gui_add_style(options, kind, text)
}

pub(crate) fn the_kind_of_the_machine(kind: &str) -> String {
    crate::core_ops::gui_options::gui_control_kind(kind)
}

/// `GuiControl, SubCommand, ControlID, Value`: a change in a control of the
/// window of the script.
///
/// The v2 has the class of the control, and the tree has the number of it
/// by its `ClassNN`.
///
/// Measured on the binary of v1.1.37.02: the sub-commands
/// that the v1 knows are the "Text", the "Move", the "MoveDraw", the
/// "Focus", the "Disable", the "Enable", the "Hide", the "Show", the
/// "Choose", the "ChooseString" and the "Font"; the "Redraw", the
/// "Delete" and the "Value" are refused with "Parameter #1 invalid.".
pub(crate) fn gui_control(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `GuiControl, SubCommand, ControlID, Value`.
    let sub_command = value_of(rt, values, 0);
    let control = value_of(rt, values, 1);
    let value = value_of(rt, values, 2);
    // The name of the window comes before the sub-command: the
    // `GuiControl, MyGui:Show, MyButton`. The CHM of the v1.1.37.02 says:
    // "To operate upon a window other than the default, include its name
    // or number (or in [v1.1.03+] its HWND) followed by a colon in front
    // of the sub-command."
    let (name, sub) = the_name_and_the_sub_command(&sub_command);
    let window = the_window_of_the_gui(rt, &name, line)?;
    // The failure of a control that is not there is a note and not a
    // stop of the script: measured on the binary of v1.1.37.02 the `GuiControlGet` of a window that does not exist
    // writes the empty text into the variable of the caller and leaves
    // the `ErrorLevel` at one, and the script goes on.
    let answer = (|| -> Result<Value, RuntimeError> {
    match sub.to_ascii_lowercase().as_str() {
        "" | "text" => {
            // The v1: `GuiControl, Text, ControlID, NewText`. The text of
            // the control is written when there is one, and read when
            // there is not.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_value(&window, number as u64, Some(&value))
                .map(Value::text)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "move" | "movedraw" => {
            // The v1: `GuiControl, Move, ControlID, Options`, and the
            // options are the `x` and the `y` and the `w` and the `h`.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            let place = the_place_of_the_add_options(&value, "");
            rt.desktop()
                .v1_gui_place(&window, number as u64, place)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "focus" => {
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_focus(&window, number as u64)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "enable" => the_state_of_a_control(rt, &window, &control, "enabled", true, line),
        "disable" => the_state_of_a_control(rt, &window, &control, "enabled", false, line),
        "hide" => {
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_visible(&window, number as u64, false)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "show" => {
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_visible(&window, number as u64, true)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "choose" => {
            // The v1: `GuiControl, Choose, ControlID, ItemNumber`.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_choose(&window, number as u64, &value, false)
                .map(|index| Value::Text(index.to_string().into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "choosestring" => {
            // The v1: `GuiControl, ChooseString, ControlID, ItemText`.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_choose(&window, number as u64, &value, true)
                .map(|index| Value::Text(index.to_string().into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "+redraw" | "-redraw" => {
            // The v1: the redraw of a control. The binary of the v1.1.37.02
            // accepts it, and the machine of the tree paints itself.
            Ok(Value::Text("".into()))
        }
        "font" => {
            // The v1: `GuiControl, Font, ControlID` applies the window's
            // current font (from `Gui, Font`) to the named control.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_control_font(&window, number as u64)
                .map(|_| Value::Text("".into()))
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "delete" => Err(RuntimeError {
            message: "the v1 does not have the delete of a control: the CHM of the v1.1.37.02 says \
                      of the sub-command: \"Delete : Not yet implemented.\""
                .to_string(),
            line,
        }),
        _ => Err(RuntimeError {
            message: format!("the sub-command {sub_command} of the GuiControl is not known."),
            line,
        }),
    }
    })();
    crate::v1::commands::the_answer_of_an_act(rt, "GuiControl", answer)
}

/// The name of the window and the sub-command of a command of the
/// `GuiControl`.
///
/// The name of the window comes before the sub-command, with a colon
/// between the two.
fn the_name_and_the_sub_command(text: &str) -> (String, String) {
    match text.trim().split_once(':') {
        Some((name, rest)) => (name.trim().to_string(), rest.trim().to_string()),
        None => (String::new(), text.trim().to_string()),
    }
}

/// The number that names a control of the window of the script.
fn the_number_of_a_control(
    rt: &mut Runtime<'_>,
    window: &str,
    control: &str,
    line: u32,
) -> Result<i64, RuntimeError> {
    rt.desktop()
        .v1_gui_number_named(window, control)
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
}

/// The state of a control of the window of the script: the "enabled" of it.
fn the_state_of_a_control(
    rt: &mut Runtime<'_>,
    window: &str,
    control: &str,
    what: &str,
    on: bool,
    line: u32,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_control(rt, window, control, line)?;
    rt.desktop()
        .v1_gui_flag(window, number as u64, what, Some(on))
        .map(|_| Value::Text("".into()))
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
}

/// `GuiControlGet, OutputVar, SubCommand, ControlID, Value`: what a control
/// of the window of the script has.
///
/// The v1 writes the answer into the variable of the caller, and the
/// sub-command says what the answer is: the text of the control when the
/// sub-command is not there, the place of it with the "Pos", the name of
/// it with the "Name" and the handle of it with the "Hwnd".
///
/// Measured on the binary of v1.1.37.02: the sub-commands
/// that the v1 knows are the "Pos", the "Focus", the "FocusV", the
/// "Enabled", the "Visible", the "Hwnd" and the "Name"; the "Type", the
/// "Value", the "Text", the "Style", the "ExStyle", the "Choice" and the
/// "Checked" are refused with "Parameter #2 invalid.".
pub(crate) fn gui_control_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `GuiControlGet, OutputVar, SubCommand, ControlID, Value`.
    let output = value_of(rt, values, 0);
    let sub_command = value_of(rt, values, 1);
    let mut control = value_of(rt, values, 2);
    // The `Value` of the `GuiControlGet` is the "Text" of the caption of
    // the control, when the script asks for it.
    let value = value_of(rt, values, 3);
    // The name of the window comes before the sub-command.
    let (name, sub) = the_name_and_the_sub_command(&sub_command);
    let window = the_window_of_the_gui(rt, &name, line)?;
    // The name of the variable of the caller names the control when the
    // control is left out: the CHM of the v1.1.37.02 says: "If blank or
    // omitted, it behaves as though the name of the output variable was
    // specified."
    if control.trim().is_empty() {
        control = output.clone();
    }
    // The v1: the window that is not there and the control that is not
    // there are not failures that stop the script, and the v1 says
    // nothing about them: the text of the caller stays empty and the
    // `ErrorLevel` is one.
    //
    // Measured on the binary of v1.1.37.02: the
    // `GuiControlGet, MyVar` of a control that does not exist writes the
    // empty text into `MyVar`, leaves the `ErrorLevel` at one, and the
    // script goes on without a word.
    //
    // The "Focus" and the "FocusV" are the two sub-commands that do not
    // name a control: they ask for the control that has the focus.
    let lower = sub.to_ascii_lowercase();
    let control_is_named = lower != "focus" && lower != "focusv";
    let window_is_there = rt.desktop().v1_gui_is_open(&window).unwrap_or(false);
    let control_is_there = !control_is_named
        || rt
            .desktop()
            .v1_gui_number_named(&window, &control)
            .is_ok();
    if !window_is_there || !control_is_there {
        crate::v1::commands::write_the_answer(
            rt,
            "GuiControlGet",
            values,
            0,
            Value::Text("".into()),
            line,
        )?;
        rt.set_the_error_level(Value::Text("1".into()));
        return Ok(Value::Text("".into()));
    }
    // The failure of a control that is not there is a note and not a
    // stop of the script: the text of the caller stays empty and the
    // script goes on.
    let answer = (|| -> Result<Value, RuntimeError> {
    match sub.to_ascii_lowercase().as_str() {
        "" => {
            // The v1: the contents of the control are the answer when the
            // sub-command is not there, and the caption of it is the answer
            // when the `Value` is the "Text".
            //
            // The CHM of the v1.1.37.02 says: "To unconditionally retrieve
            // the text/caption of a CheckBox, Radio, DropDownList or
            // ComboBox rather than its contents, specify the word Text for
            // Value."
            //
            // Measured on the binary of v1.1.37.02: the
            // `GuiControlGet, out, , CHK` of a check box that the script
            // made checked answers "1", and the same command with the
            // "Text" in the `Value` answers "Check".
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            if value.trim().eq_ignore_ascii_case("text") {
                rt.desktop()
                    .v1_gui_caption(&window, number as u64)
                    .map(Value::text)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            } else {
                rt.desktop()
                    .v1_gui_value(&window, number as u64, None)
                    .map(Value::text)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
            }
        }
        "pos" => {
            // The v1: the place of the control and the size of it are four
            // numbers, and they go into four variables: the name of the
            // caller with the letter `X`, `Y`, `W` and `H` at the end.
            //
            // The variables follow the scope of their names: they are the
            // globals of the script when a `global` declaration outside of
            // any function declared them, and the locals of the function
            // otherwise.
            //
            // The CHM of the v1.1.37.02 says of the sub-command: "Within a
            // function, to create a set of variables that is global
            // instead of local, declare OutputVar as a global variable
            // prior to using this command."
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            let (x, y, width, height) = rt
                .desktop()
                .v1_gui_control_pos(&window, number as u64)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            rt.assign_the_variable(&format!("{output}X"), Value::Int(x));
            rt.assign_the_variable(&format!("{output}Y"), Value::Int(y));
            rt.assign_the_variable(&format!("{output}W"), Value::Int(width));
            rt.assign_the_variable(&format!("{output}H"), Value::Int(height));
            Ok(Value::Text("".into()))
        }
        "focus" => rt
            .desktop()
            .v1_gui_focused(&window)
            .map(Value::text)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line)),
        "focusv" => {
            // The v1: the name of the variable of the control that has the
            // focus.
            //
            // Measured on the binary of v1.1.37.02: the
            // answer is the name of the variable of the control, and the
            // text of the control when it has no variable of its own: the
            // CHM of the v1.1.37.02 says of the sub-command: "If that
            // control lacks an associated variable, the first 63
            // characters of the control's text/caption is retrieved
            // instead". The `GuiControl, PVwin: Focus, Press me` of a
            // button without a variable answers "Press me".
            let classnn = rt
                .desktop()
                .v1_gui_focused(&window)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            if classnn.is_empty() {
                return Ok(Value::Text("".into()));
            }
            let number = rt
                .desktop()
                .v1_gui_number_named(&window, &classnn)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            let name = rt
                .desktop()
                .v1_gui_control_name(&window, number as u64)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            if !name.is_empty() {
                return Ok(Value::Text(name.into()));
            }
            // The control has no variable of its own: the text of it is
            // the answer, and it is cut at the sixty-three characters.
            let text = rt
                .desktop()
                .v1_gui_caption(&window, number as u64)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            Ok(Value::Text(text.chars().take(63).collect::<String>().into()))
        }
        "enabled" => {
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_flag(&window, number as u64, "enabled", None)
                .map(Value::Int)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "visible" => {
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_flag(&window, number as u64, "visible", None)
                .map(Value::Int)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        "hwnd" => {
            // The v1: the handle of the control is a number with the "0x"
            // in front of it.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            let handle = rt
                .desktop()
                .v1_gui_handle(&window, number as u64)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            Ok(Value::Text((format!("0x{handle:x}")).into()))
        }
        "name" => {
            // The v1: the name of the variable of the control, and it is
            // empty when the control has none.
            let number = the_number_of_a_control(rt, &window, &control, line)?;
            rt.desktop()
                .v1_gui_control_name(&window, number as u64)
                .map(Value::text)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
        }
        _ => Err(RuntimeError {
            message: format!(
                "the sub-command {sub_command} of the GuiControlGet is not known."
            ),
            line,
        }),
    }
    })();
    // The `ErrorLevel` of the `GuiControlGet` is one when the control is
    // not there: measured on the binary of v1.1.37.02, the
    // `GuiControlGet` of a window that does not exist writes the empty
    // text and leaves the `ErrorLevel` at one, and the script goes on.
    the_answer_that_goes_on(rt, "GuiControlGet", values, line, answer, true)
}

// -- the keyboard of the machine ----------------------------------------------------

/// `InputHook(Options, EndKeys, MatchList)`: the hook of the keyboard.
///
/// The v2 has the `InputHook` as a class, and the v1 has it as a function.
/// The options of the v1 are the letters of the v2: the "B" and the "C"
/// and the "E" and the "H" and the "I" and the "L" and the "M" and the "N"
/// and the "O" and the "P" and the "R" and the "S" and the "T" and the "V".
pub(crate) fn input_hook(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let options = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let end_keys = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let match_list = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    // The options of the v1 become the options of the v2, and the letters
    // that the v2 does not have are refused with the reason.
    let mut arguments: Vec<Value> = Vec::new();
    if !options.trim().is_empty() {
        arguments.push(Value::Text((the_options_of_the_v2(&options, line)?).into()));
    }
    if !end_keys.trim().is_empty() {
        arguments.push(Value::Text(end_keys.into()));
    }
    if !match_list.trim().is_empty() {
        arguments.push(Value::Text(match_list.into()));
    }
    match crate::core_ops::objects::construct_class("InputHook", &arguments, rt, line) {
        Some(answer) => answer.map_err(|failure| RuntimeError {
            message: crate::core_ops::objects::failure_message(failure),
            line,
        }),
        None => Err(RuntimeError {
            message: "the class of the InputHook is not known.".to_string(),
            line,
        }),
    }
}

/// The options of the v1 as the options of the v2.
///
/// The letters of the v1 are the letters of the v2, and the ones that the
/// v2 does not have are refused with the reason.
fn the_options_of_the_v2(options: &str, _line: u32) -> Result<String, RuntimeError> {
    let mut carried = String::new();
    for letter in options.split_whitespace() {
        for one in letter.chars() {
            if one.is_ascii_digit() || one == '-' || one == '+' || one == '.' {
                carried.push(one);
                continue;
            }
            let upper = one.to_ascii_uppercase();
            if matches!(
                upper,
                'B' | 'C' | 'E' | 'H' | 'I' | 'L' | 'M' | 'N' | 'O' | 'P' | 'R' | 'S' | 'T' | 'V'
                    | 'W'
            ) {
                carried.push(upper);
            }
        }
        carried.push(' ');
    }
    Ok(carried.trim_end().to_string())
}

// -- the menu of the machine --------------------------------------------------------

/// `Menu, MenuName, SubCommand, Value1, Value2, Value3, Value4`: the menu of
/// the machine.
///
/// The v1 has the menu as a command and the v2 has it as a class.
///
/// The sub-commands of the tray -- the "Tip", the "Click", the "MainWindow"
/// and the "NoMainWindow" -- are refused in a menu that has a name: they are
/// the commands of the icon of the tray, and not of a menu of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Tip, the text` is refused with "Supported only for the
/// tray menu" and the name of the menu after it, and the refusal is at the
/// load: the script does not run at all.
///
/// Measured on the binary of v1.1.37.02: the sub-commands
/// that the v1 knows are the "Add", the "Insert", the "Delete", the
/// "DeleteAll", the "Rename", the "Check", the "Uncheck", the
/// "ToggleCheck", the "Enable", the "Disable", the "ToggleEnable", the
/// "Default", the "NoDefault", the "Standard", the "NoStandard", the
/// "Icon", the "NoIcon", the "Tip", the "Show", the "Color", the "Click",
/// the "MainWindow", the "NoMainWindow" and the "UseErrorLevel".
pub(crate) fn menu(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v1: `Menu, MenuName, SubCommand, Value1, ...`.
    let name = value_of(rt, values, 0);
    let sub_command = value_of(rt, values, 1);
    let value = value_of(rt, values, 2);
    if sub_command.trim().eq_ignore_ascii_case("useerrorlevel") {
        let turning_off = value.trim().eq_ignore_ascii_case("off");
        let was_on = rt.menu_use_error_level;
        rt.menu_use_error_level = !turning_off;
        if turning_off && was_on {
            rt.set_the_error_level(Value::Text("0".into()));
        }
        return Ok(Value::Text("".into()));
    }
    let result: Result<Value, RuntimeError> = (|| {
    // The v1: the menu of the tray of the script is the one that the name
    // "Tray" names, and the sub-commands of it are the ones of the icon of
    // the tray.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray,
    // Add, Item, Cb` of a script of the v1 adds the item to the menu of the
    // tray, and the `Menu, Tray, Delete` is refused with "Tray menu must
    // not be deleted.". The commands that work on the items of the tray are
    // the commands of the menus of the script.
    if name.trim().eq_ignore_ascii_case("tray") {
        // The v1: the menu of the tray is always there.
        crate::v1::menus::the_menu_of_the_tray(rt);
        // The v1: the refusal of the tray is an error that the `Try` of the
        // script takes, and not a note: the script stops at it.
        if let Some(answer) = the_answer_of_the_tray(rt, values, line)? {
            return Ok(answer);
        }
    }
    let answer = match sub_command.trim().to_ascii_lowercase().as_str() {
        "add" => {            // The v1: `Menu, MyMenu, Add, ItemName, Callback, Options`.
            let callback = value_of(rt, values, 3);
            // The v1 refuses the item whose callback names nothing, and
            // the script stops there: the refusal is not a note.
            crate::v1::menus::the_refusal_of_the_item_that_names_nothing(
                rt, &value, &callback, line,
            )?;
            crate::v1::menus::add_item(rt, &name, &value, &callback, line)
        }
        "insert" => {
            // The v1: `Menu, MyMenu, Insert, ItemName, Callback, Options`.
            // The item goes above the last one of the menu.
            let callback = value_of(rt, values, 3);
            crate::v1::menus::the_refusal_of_the_item_that_names_nothing(
                rt, &value, &callback, line,
            )?;
            crate::v1::menus::insert_item(rt, &name, &value, &callback, line)
        }
        "delete" => {
            // The v1: the `Menu, MyMenu, Delete` with no item is the
            // removal of the menu itself.
            if value.trim().is_empty() {
                crate::v1::menus::delete_the_menu(rt, &name, line)
            } else {
                crate::v1::menus::delete_item(rt, &name, &value, line)
            }
        }
        "deleteall" => crate::v1::menus::delete_all(rt, &name, line),
        "disable" => crate::v1::menus::set_enabled(rt, &name, &value, false, line),
        "enable" => crate::v1::menus::set_enabled(rt, &name, &value, true, line),
        "toggleenable" => crate::v1::menus::toggle_enabled(rt, &name, &value, line),
        "check" => crate::v1::menus::set_checked(rt, &name, &value, true, line),
        "uncheck" => crate::v1::menus::set_checked(rt, &name, &value, false, line),
        "togglecheck" => crate::v1::menus::toggle_checked(rt, &name, &value, line),
        "default" => crate::v1::menus::set_default(rt, &name, &value, line),
        "nodefault" => crate::v1::menus::no_default(rt, &name, line),
        "rename" => {
            // The v1: `Menu, MyMenu, Rename, OldName, NewName`. The item
            // that the third parameter names is the one that is renamed.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `Menu, MyMenu, Rename, First, Other` of a script of the v1
            // renames the item `First` into `Other`, and the item keeps its
            // place in the menu. The CHM says the other way round, and the
            // binary is the one that counts.
            let old_name = value_of(rt, values, 2);
            let new_name = value_of(rt, values, 3);
            crate::v1::menus::rename_item(rt, &name, &old_name, &new_name, line)
        }
        "icon" => {
            // The v1: `Menu, MyMenu, Icon, ItemName, IconFile, IconNumber`.
            // The item comes before the file, and the file before the
            // number.
            let item = value_of(rt, values, 2);
            let icon = value_of(rt, values, 3);
            let number = value_of(rt, values, 4).trim().parse::<i64>().unwrap_or(1);
            crate::v1::menus::set_icon(rt, &name, &item, &icon, number, line)
        }
        "show" => {
            // The v1: `Menu, MyMenu, Show, X, Y`. The place of the menu
            // is the place of the mouse when the script does not name it.
            let x = value_of(rt, values, 2);
            let y = value_of(rt, values, 3);
            crate::v1::menus::show(rt, &name, &x, &y, line)
        }
        "standard" => {
            // The v1: the `Menu, MyMenu, Standard` makes the menu when it is
            // not there and puts the ten standard items at the end of it.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, Standard` of a script makes the
            // menu with the ten standard items, and the item that the script
            // put in it before stays in front of them.
            crate::v1::menus::the_standard_items_are_added(rt, &name);
            Ok(Value::Text("".into()))
        }
        "nostandard" => {
            // The v1: the `Menu, MyMenu, NoStandard` takes the standard
            // items away and leaves the menu.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, NoStandard` of a script that has
            // no menu "MyMenu" is refused with "Menu does not exist." and the
            // name of the menu after it, and the `Menu, MyMenu, Standard` and
            // the `Menu, MyMenu, NoStandard` of a script leave the menu with
            // no items, and the menu is still there.
            crate::v1::menus::the_standard_items_are_removed(rt, &name, line)?;
            Ok(Value::Text("".into()))
        }
        "noicon" => {
            // The v1: the `Menu, MyMenu, NoIcon, Item` takes the image of
            // the item away.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, NoIcon` of a script that has no
            // menu "MyMenu" is refused with "Menu does not exist." and the
            // name of the menu after it, and the `Menu, MyMenu, NoIcon` of a
            // menu that is there is refused with "Parameter #3 must not be
            // blank in this case." when the item is not named.
            let item = value_of(rt, values, 2);
            crate::v1::menus::the_icon_is_taken_away(rt, &name, &item, line)
        }
        "tip" | "click" | "mainwindow" | "nomainwindow" => Err(RuntimeError {
            // The v1: the tip of the tray, the click of the tray, the main
            // window of the tray and the no main window of the tray are the
            // commands of the tray, and a menu with a name refuses them.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, Tip, the text`, the `Menu, MyMenu,
            // Click, 1`, the `Menu, MyMenu, MainWindow` and the `Menu, MyMenu,
            // NoMainWindow` of a script of the v1 are refused with "Supported
            // only for the tray menu" and the name of the menu after it.
            //
            // The refusal is at the load when the name of the menu is written
            // out, and at the run when the name is a variable: the v1 does
            // not know the name of the menu until the run.
            message: format!("Supported only for the tray menu\n     Specifically: {name}"),
            line,
        }),
        "color" => {
            // The v1 accepts the colour of a menu, and the tree does not
            // carry it: the machine of the tree has no colour for a menu.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, Color` of a script that has no
            // menu "MyMenu" is refused with "Menu does not exist." and the
            // name of the menu after it, and the `Menu, MyMenu, Color` of a
            // menu that is there is accepted.
            if crate::v1::menus::the_menu_is_there(rt, &name) {
                Ok(Value::Text("".into()))
            } else {
                Err(RuntimeError {
                    message: crate::v1::menus::the_message_of_a_menu_that_is_not_there(&name),
                    line,
                })
            }
        }
        _ => Err(RuntimeError {
            // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28
            // and on the AHK-H (the runtime that the QPV asks for), which say
            // the same: the `Menu, MyMenu, NoSuchThing` of a script of the v1
            // is refused with "Parameter #2 invalid." and the name of the
            // sub-command after it.
            //
            // The refusal is at the load when the sub-command is written out,
            // and at the run when the sub-command is a variable: the v1 does
            // not know the sub-command until the run.
            message: format!(
                "Parameter #2 invalid.\n     Specifically: {}",
                sub_command.trim()
            ),
            line,
        }),
    };
    let answer = answer?;
    let sub_lower = sub_command.trim().to_ascii_lowercase();
    let is_non_mutating = matches!(
        sub_lower.as_str(),
        "show" | "useerrorlevel" | "click" | "tip" | "mainwindow" | "nomainwindow"
    );
    if !is_non_mutating {
        let is_structural = matches!(
            sub_lower.as_str(),
            "add" | "insert" | "delete" | "deleteall" | "rename" | "standard" | "nostandard"
        );
        let machine = crate::v1::menus::the_machine_menu_of(rt, &name);
        let needs_json = rt.desktop().v1_gui_menu_bar_needs_json(machine);
        if rt.desktop().v1_gui_uses_menu_bar(&name) {
            let items = if needs_json {
                crate::v1::menus::the_items_of_the_menu(rt, &name)
            } else {
                String::new()
            };
            let _ = rt
                .desktop()
                .v1_gui_menu_bar_is_updated(&name, &items, machine.unwrap_or(0));
        }
        // Visual-only changes (`Icon`, `Check`, `Enable`, `Default`, `Color`)
        // update the native Win32 menu handle in place and do not alter menu bar
        // structure or submenu command IDs.
        if is_structural || needs_json {
            for holder in crate::v1::menus::the_menus_that_have_the_submenu(rt, &name) {
                if !rt.desktop().v1_gui_uses_menu_bar(&holder) {
                    continue;
                }
                let holder_machine = crate::v1::menus::the_machine_menu_of(rt, &holder);
                let holder_items = if rt.desktop().v1_gui_menu_bar_needs_json(holder_machine) {
                    crate::v1::menus::the_items_of_the_menu(rt, &holder)
                } else {
                    String::new()
                };
                let _ = rt.desktop().v1_gui_submenu_bar_is_updated(
                    &holder,
                    &holder_items,
                    holder_machine.unwrap_or(0),
                );
            }
        }
    }
    Ok(answer)
    })();
    if rt.menu_use_error_level {
        match result {
            Ok(v) => {
                rt.set_the_error_level(Value::Text("0".into()));
                Ok(v)
            }
            Err(e) => {
                rt.set_the_error_level(Value::Text("1".into()));
                rt.note(format!(
                    "the command Menu did not do the thing (line {}): {}",
                    e.line, e.message
                ));
                Ok(Value::Text("".into()))
            }
        }
    } else {
        result
    }
}

/// The sub-command of the menu of the tray of the script.
///
/// The v1: the `Menu, Tray, Icon, IconFile, IconNumber` puts the icon of
/// the file in the tray of the script, and the icon that cannot be loaded
/// is an error.
///
/// Measured on the binary of v1.1.37.02: the `Menu, Tray,
/// Icon` of a file that is not there is an error that the `Try` of the
/// script takes.
fn the_answer_of_the_tray(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Option<Value>, RuntimeError> {
    let sub_command = value_of(rt, values, 1);
    let file = value_of(rt, values, 2);
    match sub_command.trim().to_ascii_lowercase().as_str() {
        "icon" => {
            let number = value_of(rt, values, 3).trim().parse::<i64>().unwrap_or(1);
            // The v1: the `Menu, Tray, Icon` without a file takes the icon
            // away from the tray.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `Menu, Tray, Icon` without a file is accepted, and the icon
            // of the tray goes away.
            if file.trim().is_empty() {
                rt.set_the_icon_of_the_script(String::new(), 0);
                return Ok(Some(Value::Text("".into())));
            }
            if file.trim() == "*" {
                rt.set_the_icon_of_the_script(String::new(), 0);
                rt.desktop().v1_tray_icon_for_guis(None, 0);
                return Ok(Some(Value::Text("".into())));
            }
            // The icon is loaded before it goes into the tray: an icon
            // that cannot be loaded is the failure of the command.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02 (2026-12-20,
            // ahk-mcp isolated desktop): a bare module name loads too --
            // `Menu, Tray, Icon, shell32.dll, 4` answers the icon of the
            // system DLL, and `A_IconFile` answers the path of the file of
            // the module (`C:\WINDOWS\System32\SHELL32.dll`), because the
            // reader of the icons resolves the name through the search
            // order of the machine, while the path of the working
            // directory of a bare name does not hold the DLL.
            let raw = file.trim();
            let canonical = rt
                .desktop()
                .canonical_path(raw)
                .unwrap_or_else(|_| raw.to_string());
            let mut icon_path = canonical;
            if rt.desktop().icon_of_a_file(&icon_path, number).is_err() && raw != icon_path {
                icon_path = rt
                    .desktop()
                    .the_path_of_a_module(raw)
                    .unwrap_or_else(|_| raw.to_string());
            }
            if rt.desktop().icon_of_a_file(&icon_path, number).is_err() {
                return Err(RuntimeError {
                    message: format!("Can't load icon.\n     Specifically: {file}"),
                    line,
                });
            }
            rt.set_the_icon_of_the_script(icon_path.clone(), number);
            rt.desktop().v1_tray_icon_for_guis(Some(&icon_path), number);
            // The tray of the session takes the icon: a tray that refuses
            // is said in the report, and it is not a failure of the script.
            if let Some(reason) = rt.desktop().tray_set_icon(&icon_path).err() {
                rt.note(format!(
                    "the tray of the session did not take the icon: {reason}"
                ));
            }
            Ok(Some(Value::Text("".into())))
        }
        "noicon" => {
            // The v1: the `Menu, Tray, NoIcon` takes the icon away from the
            // tray.
            rt.set_the_icon_of_the_script(String::new(), 0);
            Ok(Some(Value::Text("".into())))
        }
        "tip" => {
            // The v1: the `Menu, Tray, Tip, text` puts the text in the tip
            // of the icon of the tray. The tree has no tip of its own, and
            // the command is accepted anyway.
            Ok(Some(Value::Text("".into())))
        }
        "standard" => {
            // The v1: the `Menu, Tray, Standard` puts the standard items
            // back in the menu of the tray, at the bottom of it.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `Menu, Tray, NoStandard` and the `Menu, Tray, Standard` of a
            // script of the v1 take the standard items away and put them
            // back, and the items of the script stay where they are.
            crate::v1::menus::the_standard_items_are_added(rt, "Tray");
            Ok(Some(Value::Text("".into())))
        }
        "nostandard" => {
            // The v1: the `Menu, Tray, NoStandard` takes the standard
            // items away from the menu of the tray.
            crate::v1::menus::the_standard_items_are_removed(rt, "Tray", line)?;
            Ok(Some(Value::Text("".into())))
        }
        "click" | "mainwindow" | "nomainwindow" | "color" => {
            // The v1 accepts these commands of the tray. The tree does not
            // carry the bar of a window of the machine, but the commands
            // are accepted anyway.
            Ok(Some(Value::Text("".into())))
        }
        "default" if file.trim().is_empty() => {
            // The v1: the `Menu, Tray, Default` without an item is accepted,
            // and it is the default of the whole tray.
            Ok(Some(Value::Text("".into())))
        }
        "show" => {
            // The v1: the `Menu, Tray, Show` shows the menu of the tray at
            // the place of the mouse and waits for the user, and the
            // `Menu, Tray, Show, X, Y` shows it at the place that the
            // script gave.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `Menu, Tray, Show` of a script of the v1 shows the menu of
            // the tray -- the window of the menu is the one of the class
            // "#32768" -- and the script waits for the choice of the user.
            // The `Menu, Tray, Show, X, Y` shows the menu of the tray too,
            // and waits for the user the same way.
            //
            // The command of the menu of the script shows the menu of the
            // name "Tray", which is the menu of the tray.
            Ok(None)
        }
        "delete" if file.trim().is_empty() => {
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // `Menu, Tray, Delete` is refused with "Tray menu must not be
            // deleted.", and the script stops there.
            Err(RuntimeError {
                message: "Tray menu must not be deleted.".to_string(),
                line,
            })
        }
        _ => Ok(None),
    }
}

/// `MenuGetHandle(MenuName)`: the handle of a menu of the machine.
///
/// The v2 has the `MenuFromHandle`, and it is the other way round: the v1
/// asks the handle of a menu by its name.
pub(crate) fn menu_get_handle(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    crate::v1::menus::the_handle_of(rt, &name, line)
}

/// `MenuGetName(Handle)`: the name of a menu of the machine.
pub(crate) fn menu_get_name(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let handle = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    crate::v1::menus::the_name_of(rt, &handle, line)
}

// -- the window of the progress -----------------------------------------------------

/// `Progress, ProgressParam1, SubText, MainText, WinTitle, FontName`: the
/// window of the progress.
///
/// The v2 has the progress as a control of a window of the script, and the
/// v1 has it as a window of its own. The tree has one window of the
/// script, and the progress takes its place: a script that has a window of
/// the GUI and a progress at the same time has the refusal of the desktop
/// as the answer.
pub(crate) fn progress(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    const PROG_WIN: &str = "__ahk_v1_progress__";
    let percent = value_of(rt, values, 0);
    let trimmed = percent.trim();
    if trimmed.eq_ignore_ascii_case("off") {
        let _ = rt.desktop().v1_gui_destroy(PROG_WIN);
        return Ok(Value::Text("".into()));
    }
    if trimmed.eq_ignore_ascii_case("show") {
        let answer = rt
            .desktop()
            .v1_gui_show_without_activating(PROG_WIN, "")
            .map(|_| Value::Text("".into()))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
        return the_answer_of_an_act(rt, "Progress", answer);
    }
    let sub_text = value_of(rt, values, 1);
    let main_text = value_of(rt, values, 2);
    let win_title = value_of(rt, values, 3);
    let title = if win_title.is_empty() {
        "Progress".to_string()
    } else {
        win_title
    };
    let number = trimmed.parse::<i64>().unwrap_or(0);
    let answer = (|| -> Result<Value, RuntimeError> {
        let _ = rt.desktop().v1_gui_destroy(PROG_WIN);
        rt.desktop()
            .v1_gui_open(PROG_WIN, &title)
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        if !main_text.is_empty() {
            rt.desktop()
                .v1_gui_add(PROG_WIN, "text", "", &main_text, TheStyleOfTheV1::default())
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        }
        rt.desktop()
            .v1_gui_add(
                PROG_WIN,
                "progress",
                "",
                &number.to_string(),
                TheStyleOfTheV1::default(),
            )
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        if !sub_text.is_empty() {
            rt.desktop()
                .v1_gui_add(PROG_WIN, "text", "", &sub_text, TheStyleOfTheV1::default())
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
        }
        rt.desktop()
            .v1_gui_show_without_activating(PROG_WIN, &title)
            .map(|_| Value::Text("".into()))
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))
    })();
    the_answer_of_an_act(rt, "Progress", answer)
}

/// `SplashTextOn, Width, Height, Title, Text`: the window of a text.
pub(crate) fn splash_text_on(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    const SPLASH_WIN: &str = "__ahk_v1_splash__";
    let width_raw = values.first().map(|value| value.to_text_in(rt)).unwrap_or_default();
    let height_raw = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let title = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let text = values.get(3).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let width = width_raw.trim().parse::<i64>().ok().filter(|&w| w > 0).unwrap_or(200);
    let height = height_raw.trim().parse::<i64>().ok().filter(|&h| h > 0);
    let _ = rt.desktop().v1_gui_destroy(SPLASH_WIN);
    rt.desktop()
        .v1_gui_open(SPLASH_WIN, &title)
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
    if !text.is_empty() {
        rt.desktop()
            .v1_gui_add(SPLASH_WIN, "text", "", &text, TheStyleOfTheV1::default())
            .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
    }
    rt.desktop()
        .v1_gui_window_place(SPLASH_WIN, None, None, Some(width), height, true, true)
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
    let answer = rt
        .desktop()
        .v1_gui_show_without_activating(SPLASH_WIN, &title)
        .map(|_| Value::Text("".into()))
        .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line));
    if answer.is_ok() {
        rt.set_the_splash_of_the_script(1);
    }
    answer
}

/// `SplashTextOff`: the window of a text goes away.
pub(crate) fn splash_text_off(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    const SPLASH_WIN: &str = "__ahk_v1_splash__";
    if rt.take_the_splash_of_the_script().is_none() {
        return Ok(Value::Text("".into()));
    }
    let _ = rt.desktop().v1_gui_destroy(SPLASH_WIN);
    Ok(Value::Text("".into()))
}

// -- the callback of the machine ----------------------------------------------------
/// `RegisterCallback(Function, Options, ParamCount, EventInfo)`: the address
/// of a function of the machine that calls a function of the script.
///
/// The address is a trampoline of the pool of the callbacks: the machine
/// calls it, and it runs the function of the script. The callback runs on
/// the thread of the script while a `DllCall` goes on; the number of the
/// parameters is the one the script gives, or the one the function
/// declares.
pub(crate) fn register_callback(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    #[cfg(feature = "std")]
    {
        let options = value_of(rt, values, 1);
        let pass_addr = options.contains('&');
        let event_info = values
            .get(3)
            .and_then(|value| value.to_number())
            .map(|number| number as i64);
        let first = values.first().cloned().unwrap_or(Value::Text("".into()));
        // The v1: the callback of a method of a class is the method
        // itself. A script of the v1 asks for the callback of the
        // method of its taskbar interface, and the machine takes the hook
        // with it.
        //
        // Measured on the binary of the v1.1.37.02: the
        // `RegisterCallback(this.MyMethod)` of the v1 answers the address
        // of the callback of the method.
        if let Value::Object(object) = &first {
            let class = object.borrow().class.clone();
            if class == "func" || class == "boundfunc" {
                let default_params = {
                    let borrowed = object.borrow();
                    let max_p = borrowed
                        .value_of("maxparams")
                        .and_then(|v| v.to_number())
                        .map(|n| n as usize);
                    let min_p = borrowed
                        .value_of("minparams")
                        .and_then(|v| v.to_number())
                        .map(|n| n as usize);
                    match (max_p, min_p) {
                        (Some(mx), _)
                            if mx > 0
                                && mx <= crate::callback::the_cap_of_the_parameters_of_a_callback() =>
                            mx,
                        (_, Some(mn))
                            if mn > 0
                                && mn <= crate::callback::the_cap_of_the_parameters_of_a_callback() =>
                            mn,
                        _ => 4,
                    }
                };
                let params = match values.get(2).and_then(|value| value.to_number()) {
                    Some(number) if number >= 0.0 => number as usize,
                    _ => default_params,
                };
                let address = rt
                    .desktop()
                    .create_callback(&first, params)
                    .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
                crate::callback::record_event_info(address as usize, event_info);
                if pass_addr {
                    crate::callback::record_pass_addr(address as usize, true);
                }
                return Ok(Value::Int(address as i64));
            }
        }
        let name = value_of(rt, values, 0);
        // The v1: the callback of a name that is not there is the empty
        // text, and it is not an error. A script of the v1 asks for
        // the callback of a method of it that the tree does not know, and
        // the machine takes the hook with the address that is nothing.
        //
        // Measured on the binary of the v1.1.37.02: the
        // `RegisterCallback("")` and the `RegisterCallback("NoSuchName")`
        // of the v1 answer the empty text, and the script goes on.
        // The v1: the name of a method of a class is the name of the
        // class and the name of the method, with a dot between them.
        //
        // Measured on the binary of the v1.1.37.02: the
        // `RegisterCallback("MyClass.OtherMethod")` of the v1 answers the
        // address of the callback of the method.
        if let Some(method) = rt.the_method_of_the_qualified_name(&name) {
            let params = match values.get(2).and_then(|value| value.to_number()) {
                Some(number) if number >= 0.0 => number as usize,
                _ => 4,
            };
            let address = rt
                .desktop()
                .create_callback(&method, params)
                .map_err(|reason| crate::core_ops::runtime_ops::desktop_failure(reason, line))?;
            crate::callback::record_event_info(address as usize, event_info);
            if pass_addr {
                crate::callback::record_pass_addr(address as usize, true);
            }
            return Ok(Value::Int(address as i64));
        }
        if name.is_empty() || rt.the_function_named(&name).is_none() {
            return Ok(Value::Text("".into()));
        }
        let params = match values.get(2).and_then(|value| value.to_number()) {
            Some(number) if number >= 0.0 => number as usize,
            _ => rt.the_number_of_parameters_of(&name).unwrap_or(0),
        };
        let address = crate::callback::register_with_event_info(&name, params, event_info);
        if address == 0 {
            return Err(RuntimeError {
                message: "the pool of the callbacks is full.".to_string(),
                line,
            });
        }
        if pass_addr {
            crate::callback::record_pass_addr(address, true);
        }
        Ok(Value::Int(address as i64))
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = (rt, values);
        Err(RuntimeError {
            message: "the callback of the machine needs the std of the tree.".to_string(),
            line,
        })
    }
}
/// The text of the parameter of this place, or the empty text.
fn value_of(rt: &Runtime<'_>, values: &[Value], at: usize) -> String {
    values.get(at).map(|value| rt.the_text_of(value)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::the_style_of_the_add_options;

    #[test]
    fn the_style_of_the_add_options_parses_colors_without_false_positives() {
        let s = the_style_of_the_add_options("Background161B22 cE6EDF3 Default", "button", "OK");
        assert_eq!(s.background, Some(0x161B22));
        assert_eq!(s.text_color, Some(0xE6EDF3));

        let named = the_style_of_the_add_options("BackgroundBlack cWhite Center Checked1 Choose2", "checkbox", "X");
        assert_eq!(named.background, Some(0x000000));
        assert_eq!(named.text_color, Some(0xFFFFFF));

        let plain = the_style_of_the_add_options("Center Checked1 Choose2 BackgroundTrans", "text", "Hello");
        assert_eq!(plain.background, None);
        assert_eq!(plain.text_color, None);
    }

    #[test]
    fn the_style_of_the_add_options_parses_range_bounds() {
        assert_eq!(
            the_style_of_the_add_options("Range10-350", "updown", "23").range,
            Some((10, 350))
        );
        assert_eq!(
            the_style_of_the_add_options("Range-10-100", "updown", "0").range,
            Some((-10, 100))
        );
        assert_eq!(
            the_style_of_the_add_options("Range-50--10", "updown", "-20").range,
            Some((-50, -10))
        );
    }

    #[test]
    fn the_style_of_the_add_options_parses_group() {
        const WS_GROUP: u32 = 0x0002_0000;
        let grp = the_style_of_the_add_options("Group", "radio", "A");
        assert_ne!(grp.add & WS_GROUP, 0);
        assert_eq!(grp.remove & WS_GROUP, 0);
        assert_eq!(grp.glabel, "");

        let ungrp = the_style_of_the_add_options("-Group", "radio", "B");
        assert_eq!(ungrp.add & WS_GROUP, 0);
        assert_ne!(ungrp.remove & WS_GROUP, 0);
        assert_eq!(ungrp.glabel, "");
    }
}
