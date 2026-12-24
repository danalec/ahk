use super::*;

/// `ComObjGet(Name)`: the object of the COM of a name.
///
/// Measured on the binary of v2.0.19: an empty string and an
/// Integer where the class string is wanted both throw "(0x80070057) The
/// parameter is incorrect.". That is the answer of a machine that has no COM
/// to answer, and the desktop that has one gives the object of the name.
///
/// The shape of it is the one of the v2.0.33, read in its source
/// (`source/script_com.cpp` of the reference tree): the name is a moniker of
/// the machine, and the object of it is asked with the `IDispatch`.
pub(crate) fn com_obj_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let object = rt
        .desktop()
        .com_object_of_the_name(&name)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(crate::classes::comvalue::the_value(
        object.pointer,
        object.kind,
        0,
    ))
}

/// `ComObjActive(CLSID)`: the COM object that a program has running.
///
/// Measured on the binary of v2.0.19: a class string that no
/// running program owns throws "(0x800401F3) Invalid class string". That is
/// the answer of a machine that has no COM to answer.
///
/// The shape of it is the one of the v2.0.33, read in its source: the class
/// is the text of a `CLSID`, and the object of it is asked with the
/// `IDispatch`.
pub(crate) fn com_obj_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let class = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let object = rt
        .desktop()
        .com_object_of_the_running(&class)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(crate::classes::comvalue::the_value(
        object.pointer,
        object.kind,
        0,
    ))
}

/// `ComObjType(ComValue [, Info])`: the kind of a value of the COM.
///
/// Measured on the binary of v2.0.19: an Integer where a COM
/// object is wanted answers the EMPTY TEXT -- not a failure.
///
/// The kind is the `VARTYPE` of v2. The second parameter asks the machine
/// for the type of the object -- the text of its class, the name of its
/// interface -- and the tree does not carry that part.
pub(crate) fn com_obj_type(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    match crate::classes::comvalue::the_kind_of_the_value(&first) {
        Some(kind) => {
            // The second answer is the name of the class or of the
            // interface, and the machine is the owner of it.
            if let Some(what) = values.get(1) {
                let what = what.to_text_in(rt);
                let pointer = crate::classes::comvalue::the_number_of(&first).unwrap_or(0);
                let object = crate::desktop::ComObject {
                    pointer: pointer as u64,
                    kind,
                };
                let answer = rt
                    .desktop()
                    .com_type_of_the_object(&object, what.trim())
                    .map_err(|reason| desktop_failure(reason, line))?;
                return Ok(Value::Text(answer.into()));
            }
            Ok(Value::Int(kind))
        }
        // The empty text is the answer of the v2 for a value that is not a
        // COM object: it is not a failure.
        None => Ok(Value::Text("".into())),
    }
}

/// `ComObjQuery(ComValue, IID)`: another interface of the same object.
///
/// Measured on the binary of v2.0.19: an Integer where a COM
/// object is wanted throws "Parameter #1 of ComObjQuery is invalid." -- a
/// wording of its own, and not the one its siblings use.
///
/// The shape of it is the one of the v2.0.33, read in its source: the first
/// argument is the object, the second one is the text of an `IID`, and the
/// machine is the one that turns the text into the number.
pub(crate) fn com_obj_query(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    let pointer = match crate::classes::comvalue::the_number_of(&first) {
        Some(pointer) if pointer >= 65536 => pointer,
        _ => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(1, "ComObjQuery"),
                line,
            });
        }
    };
    let interface = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let object = rt
        .desktop()
        .com_object_is_queried(
            &crate::desktop::ComObject {
                pointer: pointer as u64,
                kind: crate::classes::comvalue::the_kind_of_the_value(&first).unwrap_or(0),
            },
            &interface,
        )
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(crate::classes::comvalue::the_value(
        object.pointer,
        object.kind,
        0,
    ))
}

/// `ListLines(Setting)`: the log of the lines that the script runs.
///
/// Measured on the binary of v2.0.19: the shape is
/// `ListLines Setting`, where the setting is a **number** -- a text throws
/// "Parameter #1 of ListLines requires a Number, but received a String." --
/// and the answer is the **previous** setting: one when the log was on, and
/// zero when it was off. The log is on by default, and the built-in variable
/// `A_ListLines` carries it and may be written.
///
/// Without the setting the call shows the history of the lines in the window
/// of the debugger of v2 and answers the previous setting too. This runtime
/// has no debugger, so it answers the number and keeps the log.
pub(crate) fn list_lines(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The setting that is there now is the one the call answers.
    let before = match crate::settings::value_of("listlines") {
        Some(Ok(Value::Int(on))) => Value::Int(on),
        _ => Value::Int(1),
    };
    let Some(setting) = values.first() else {
        return Ok(before);
    };
    if !matches!(setting, Value::Int(_) | Value::Float(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ListLines", TypeName::Number, setting),
            line,
        });
    }
    let on = setting.to_number_lenient() != 0.0;
    match crate::settings::write_of("listlines", &Value::Int(on as i64)) {
        Some(Ok(_)) => Ok(before),
        Some(Err(why)) => Err(RuntimeError { message: why, line }),
        None => Err(RuntimeError {
            message: "the log of the lines is not carried.".to_string(),
            line,
        }),
    }
}

/// The kinds of a value that the v2 carries.
///
/// Measured on the binary of v2.0.19: a kind that is not one
/// of these throws "Parameter #2 of RegWrite is invalid.".
pub(super) const REGISTRY_KINDS: [&str; 5] = [
    "REG_SZ",
    "REG_EXPAND_SZ",
    "REG_MULTI_SZ",
    "REG_DWORD",
    "REG_BINARY",
];

/// The failure of the machine when a key or a value is not there.
pub(super) const NOTHING_THERE: &str = "(2) The system cannot find the file specified.";

/// The name of the key of a registry call, and the failure when it is not
/// there.
///
/// The place of the key is not the same in every call: `RegWrite` takes the
/// value and the kind first, so its key is the third parameter.
///
/// The hive is **required**: measured on the binary of v2.0.19,
/// `RegCreateKey("Software\X")` throws "Parameter #1 of RegCreateKey is
/// invalid." -- and so does the registry of another machine, whose name
/// comes first and is not a hive.
pub(crate) fn the_key_of(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    let key = values
        .get(index)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
        .trim()
        .to_string();
    let hive = key.split('\\').next().unwrap_or("").trim().to_uppercase();
    let known = matches!(
        hive.as_str(),
        "HKCU"
            | "HKEY_CURRENT_USER"
            | "HKLM"
            | "HKEY_LOCAL_MACHINE"
            | "HKU"
            | "HKEY_USERS"
            | "HKCR"
            | "HKEY_CLASSES_ROOT"
            | "HKCC"
            | "HKEY_CURRENT_CONFIG"
    );
    if !known {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(index + 1, name),
            line,
        });
    }
    Ok(key)
}

/// `RegCreateKey`: make a key of the registry of the machine.
///
/// Measured on the binary of v2.0.19: it answers the empty
/// text and makes the key; a key that is not given throws "Parameter #1 of
/// RegCreateKey must not be omitted in this case."; and a key with no hive
/// throws "Parameter #1 of RegCreateKey is invalid.".
pub(crate) fn reg_create_key(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.is_empty() {
        return Err(RuntimeError {
            message: "Parameter #1 of RegCreateKey must not be omitted in this case.".to_string(),
            line,
        });
    }
    let key = the_key_of(rt, values, 0, "RegCreateKey", line)?;
    rt.desktop()
        .registry_create_key(&key)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `RegWrite`: write a value into the registry of the machine.
///
/// Measured on the binary of v2.0.19: the shape is
/// `RegWrite Value, ValueType, KeyName, ValueName` -- the **value comes
/// first** and the type is the second -- and the call answers the empty
/// text. A key that is not given throws "Parameter #3 of RegWrite must not
/// be omitted in this case." -- the key is checked before the kind -- a
/// kind that is not one of the five throws "Parameter #2 of RegWrite is
/// invalid.", a name of a value that is not given throws "(161) The
/// specified path is invalid.", and the key is **made** when it is not
/// there -- with its ancestors.
pub(crate) fn reg_write(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.len() < 3 {
        return Err(RuntimeError {
            message: "Parameter #3 of RegWrite must not be omitted in this case.".to_string(),
            line,
        });
    }
    let kind = text_of(rt, values, 1).trim().to_uppercase();
    if !REGISTRY_KINDS.contains(&kind.as_str()) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(2, "RegWrite"),
            line,
        });
    }
    let key = the_key_of(rt, values, 2, "RegWrite", line)?;
    let name = values
        .get(3)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default()
        .trim()
        .to_string();
    // A value of REG_DWORD is a number, and the registry holds it as one.
    let value = if kind == "REG_DWORD" {
        format!("{}", number_argument(values, 0, line, "RegWrite")? as i64)
    } else {
        text_of(rt, values, 0)
    };
    rt.desktop()
        .registry_write(&key, &name, &kind, &value)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `RegRead`: the value of the registry of the machine.
///
/// Measured on the binary of v2.0.19: the shape is
/// `RegRead KeyName, ValueName, Default`; a key that is not given throws
/// "Parameter #1 of RegRead must not be omitted in this case."; omitting
/// `ValueName` (or passing `""`) accesses the key's `(Default)` value; a
/// value that is not there throws "(2) The system cannot find the file
/// specified." unless a default is given, which is then the answer.
pub(crate) fn reg_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.is_empty() {
        return Err(RuntimeError {
            message: "Parameter #1 of RegRead must not be omitted in this case.".to_string(),
            line,
        });
    }
    let key = the_key_of(rt, values, 0, "RegRead", line)?;
    // In AutoHotkey v2, omitting `ValueName` (or passing `""`) in `RegRead`
    // reads the key's `(Default)` value.
    let name = values
        .get(1)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default()
        .trim()
        .to_string();
    let default = values.get(2).filter(|v| !matches!(v, Value::Unset));
    match rt.desktop().registry_value(&key, &name) {
        Ok(Some((kind, value))) => {
            // A value of REG_DWORD is a number, and the registry holds it as
            // one: the binary answers 42 for the 42 that was written.
            if kind == "REG_DWORD" {
                Ok(match value.parse::<i64>() {
                    Ok(number) => Value::Int(number),
                    Err(_) => Value::Text(value.into()),
                })
            } else {
                Ok(Value::Text(value.into()))
            }
        }
        // The value is not there: the default is the answer when there is
        // one, and the machine's failure is the answer when there is not.
        Ok(None) => match default {
            Some(default) => Ok(default.clone()),
            None => Err(RuntimeError {
                message: NOTHING_THERE.to_string(),
                line,
            }),
        },
        Err(reason) => match default {
            Some(default) => Ok(default.clone()),
            None => Err(desktop_failure(reason, line)),
        },
    }
}

/// `RegDelete`: remove a value of the registry of the machine.
///
/// Measured on the binary of v2.0.19: the shape is
/// `RegDelete KeyName, ValueName` and the call answers the empty text;
/// omitting `ValueName` (or passing `""`) deletes the key's `(Default)` value.
pub(crate) fn reg_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.is_empty() {
        return Err(RuntimeError {
            message: "Parameter #1 of RegDelete must not be omitted in this case.".to_string(),
            line,
        });
    }
    let key = the_key_of(rt, values, 0, "RegDelete", line)?;
    let name = values
        .get(1)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default()
        .trim()
        .to_string();
    rt.desktop()
        .registry_delete(&key, &name)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `RegDeleteKey`: remove a key of the registry of the machine.
///
/// Measured on the binary of v2.0.19: the shape is
/// `RegDeleteKey KeyName` and the call answers the empty text; a key that is
/// not there throws "(2) The system cannot find the file specified.".
pub(crate) fn reg_delete_key(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if values.is_empty() {
        return Err(RuntimeError {
            message: "Parameter #1 of RegDeleteKey must not be omitted in this case.".to_string(),
            line,
        });
    }
    let key = the_key_of(rt, values, 0, "RegDeleteKey", line)?;
    rt.desktop()
        .registry_delete_key(&key)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// The icon that `TraySetIcon` names is loaded and remembered by the script.
///
/// The answer is the canonical path and the number of the icon, or nothing
/// when the call gave no file. The icon is loaded before it is set: an icon
/// that cannot be loaded is the failure of the call, and the icon of the
/// script stays as it was. The binary does not tell the reasons apart --
/// every icon that cannot be loaded is "Can't load icon.".
pub(super) fn the_icon_of_the_script_is_loaded(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Option<(String, i64)>, RuntimeError> {
    let Some(file) = values.first() else {
        // A call with no argument changes nothing.
        return Ok(None);
    };
    let file = file.to_text_in(rt);
    let number = values
        .get(1)
        .map(|value| value.to_number().unwrap_or(1.0) as i64);
    let options = crate::desktop::PictureOptions {
        width: None,
        height: None,
        icon: number,
    };
    let image = rt.desktop().load_picture(&file, &options).ok().flatten();
    if image.is_none() {
        return Err(RuntimeError {
            message: "Can't load icon.".to_string(),
            line,
        });
    }
    let canonical = rt
        .desktop()
        .canonical_path(&file)
        .unwrap_or_else(|_| file.clone());
    let number = number.unwrap_or(1);
    rt.set_the_icon_of_the_script(canonical.clone(), number);
    Ok(Some((canonical, number)))
}

/// The tray of the session takes the icon, when it has a tray.
///
/// A desktop with no tray is not a failure of the call -- the icon of the
/// script is set either way. A tray that refused is said in the report.
pub(super) fn the_tray_takes_the_icon(rt: &mut Runtime<'_>, canonical: &str) {
    let refused = rt.desktop().tray_set_icon(canonical).err();
    if let Some(reason) = refused {
        rt.note(format!(
            "the tray of the session did not take the icon: {reason}"
        ));
    }
}

/// `TraySetIcon(IconFile, IconNumber)`: the icon of the script.
///
/// Measured on the binary of v2.0.19: the call answers the
/// empty text, and the built-in variables carry the icon afterwards --
/// `A_IconFile` answers the path of the file and `A_IconNumber` the number
/// of the icon in it. An icon that cannot be loaded throws **"Can't load
/// icon."**, and the icon of the script is not changed. A call with no
/// argument answers the empty text and changes nothing.
///
/// The path that the binary answers is the canonical one of Windows, which
/// is in upper case; this tree answers the path as the script wrote it,
/// because the path of a file is the path of the machine it is on.
pub(crate) fn tray_set_icon(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some((canonical, _)) = the_icon_of_the_script_is_loaded(rt, values, line)? else {
        return Ok(Value::Text("".into()));
    };
    the_tray_takes_the_icon(rt, &canonical);
    Ok(Value::Text("".into()))
}

/// `TraySetIcon` of the v2.1: the icon goes on the main window as well.
///
/// Measured on the source of the alpha (commit `ee94035c`,
/// `source/script.cpp:960-969`): the window of the script takes the small
/// and the big icon before the tray is updated. A call without a file
/// changes nothing, and a desktop with no window accepts the call.
pub(crate) fn v21_tray_set_icon(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some((canonical, number)) = the_icon_of_the_script_is_loaded(rt, values, line)? else {
        return Ok(Value::Text("".into()));
    };
    if let Err(reason) = rt.desktop().main_window_set_icon(&canonical, number) {
        rt.note(format!(
            "the main window of the script did not take the icon: {reason}"
        ));
    }
    the_tray_takes_the_icon(rt, &canonical);
    Ok(Value::Text("".into()))
}

/// `CallbackFree(Callback)`: let a callback of the machine go.
///
/// Measured on the binary of v2.0.19: the first parameter
/// wants a number, and a text throws "Parameter #1 of CallbackFree requires
/// a Number, but received a String."; and every number throws "Parameter #1
/// of CallbackFree is invalid.", because the only callback it would let go
/// is one that it made itself.
///
/// This runtime makes no callback for the machine, so every number is the
/// invalid one.
pub(crate) fn callback_free(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    let address = match first {
        Value::Int(n) if n >= 65536 => n as u64,
        Value::Int(_) | Value::Float(_) => {
            return Err(RuntimeError {
                message: "Parameter #1 of CallbackFree is invalid.".to_string(),
                line,
            });
        }
        _ => {
            return Err(RuntimeError {
                message: crate::runtime::requires(1, "CallbackFree", TypeName::Number, &first),
                line,
            });
        }
    };
    rt.desktop().free_callback(address);
    Ok(Value::Text("".into()))
}

/// `ComCall(Method, Object, RetType)`: call a method of a COM object.
///
/// Measured on the binary of v2.0.19: the shape is
/// `ComCall Method, Object, RetType` -- the object is the second parameter
/// and the type of the return is the third. The type is looked at **first**:
/// a type that the dialect does not know throws "Invalid return type." --
/// and the ones it knows are the types of a native call, with the address
/// of the value written after them ("Int*" and "IntP" are read too).
/// The object is looked at after it, and anything that is not a COM object
/// throws "Parameter #2 of ComCall is invalid.".
///
/// The COM objects are objects of the component model of Windows, and this
/// platform has no component model: there is no object of COM to call, so
/// the call answers the failure of the object.
/// `ComCall(Index, Object, Types...)`: the call of a method of an object.
///
/// Measured on the binary of v2.0.19: the shape of ComCall
/// is (Method, Object, RetType), and the type of the return is looked at
/// FIRST -- a type the dialect does not know throws "Invalid return
/// type." -- and the ones it knows are the types of a native call, with
/// the address of the value written after them. The object is looked at
/// after it, and anything that is not a COM object throws "Parameter #2
/// of ComCall is invalid.".
///
/// The shape of the v2.0.33 is the one of its source (`source/lib/DllCall.cpp`
/// of the reference tree): the first argument is the place of the method in
/// the table of the object, the second one is the object itself -- a value
/// of the COM, or the address of one -- and the rest are the pairs of a
/// native call, with the type of the answer at the end when the number of
/// them is odd.
///
/// The answer of a call whose type is not given is an `HRESULT`, and an
/// `HRESULT` that failed is the failure of the call.
pub(crate) fn com_call(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let rest = if values.len() > 2 {
        &values[2..]
    } else {
        &[][..]
    };
    // The type of the return is looked at before the object. As in
    // `DllCall`, the v2.1 accepts `Void` or a struct class there (alpha.30).
    let has_return_type = rest.len() % 2 == 1;
    let (returns, void, struct_return, rest) = if has_return_type {
        let last = rest.last().expect("there is one");
        if let Some((ret_class, ret_is_ptr)) = rt
            .struct_class_of(last, line)
            .map_err(|f| RuntimeError { message: the_message_of(f), line })?
        {
            let kind = if ret_is_ptr {
                NativeType::UPtr
            } else {
                let size = rt
                    .the_struct_layout(&ret_class)
                    .map(|l| l.size)
                    .unwrap_or(8);
                native_type_for_struct_size(size)
            };
            (kind, false, Some((ret_class, ret_is_ptr)), &rest[..rest.len() - 1])
        } else {
            let Value::Text(text) = last else {
                return Err(RuntimeError {
                    message: "Invalid return type.".to_string(),
                    line,
                });
            };
            let (_convention, name, has_convention) = split_convention(text);
            let void =
                crate::dll::the_return_is_void(name, rt.dialect().the_struct_keyword_is_known());
            let default_int = name.is_empty() && has_convention;
            let Some((kind, _)) = crate::dll::parse_type(name)
                .or_else(|| (void || default_int).then_some((NativeType::Int, false)))
            else {
                return Err(RuntimeError {
                    message: "Invalid return type.".to_string(),
                    line,
                });
            };
            (kind, void, None, &rest[..rest.len() - 1])
        }
    } else {
        (NativeType::HResult, false, None, rest)
    };
    // The object: a `VT_UNKNOWN` `ComValue` (e.g. `ComObjQuery` or `ComObject(CLSID, IID)`),
    // any object/class exposing a `.Ptr` property (such as UIA.ahk), or a raw interface
    // address. A `VT_DISPATCH` `ComObject` (such as `ComObject("Scripting.Dictionary")`)
    // delegates `.Ptr` to COM `IDispatch` and throws `PropertyError`, matching v2.0.33.
    let second = values.get(1).cloned().unwrap_or(Value::Int(0));
    let is_dispatch_obj = crate::classes::comvalue::is_dispatch_com_object(&second);
    let pointer = match (
        is_dispatch_obj,
        crate::classes::comvalue::the_number_of(&second),
        crate::classes::comvalue::the_kind_of_the_value(&second),
    ) {
        (false, Some(pointer), Some(kind)) if pointer >= 65536 && matches!(kind, 0 | 9 | 13) => {
            pointer
        }
        (true, _, _) => match rt.read_property(&second, "Ptr", line) {
            Ok(Value::Int(pointer)) if pointer >= 65536 => pointer,
            Ok(Value::Float(pointer)) if pointer as i64 >= 65536 => pointer as i64,
            Ok(_) => {
                return Err(RuntimeError {
                    message: crate::runtime::invalid_parameter(2, "ComCall"),
                    line,
                });
            }
            Err(failure) => {
                return Err(RuntimeError {
                    message: the_message_of(failure),
                    line,
                });
            }
        },
        (false, None, None) => match second {
            // The v2.0.33 takes the address of one too.
            Value::Int(pointer) if pointer >= 65536 => pointer,
            Value::Float(pointer) if pointer as i64 >= 65536 => pointer as i64,
            Value::Object(_) => match rt.read_property(&second, "Ptr", line) {
                Ok(ptr_val) => match ptr_val {
                    Value::Int(pointer) if pointer >= 65536 => pointer,
                    Value::Float(pointer) if pointer as i64 >= 65536 => pointer as i64,
                    _ => {
                        return Err(RuntimeError {
                            message: crate::runtime::invalid_parameter(2, "ComCall"),
                            line,
                        });
                    }
                },
                Err(_) => {
                    return Err(RuntimeError {
                        message: crate::runtime::invalid_parameter(2, "ComCall"),
                        line,
                    });
                }
            },
            _ => {
                return Err(RuntimeError {
                    message: crate::runtime::invalid_parameter(2, "ComCall"),
                    line,
                });
            }
        },
        _ => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(2, "ComCall"),
                line,
            });
        }
    };
    let index = values
        .first()
        .map(|value| value.to_number().unwrap_or(0.0) as i64);
    let Some(index) = index else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ComCall"),
            line,
        });
    };
    if index < 0 {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ComCall"),
            line,
        });
    }
    // The arguments after the object: the pairs of a native call.
    let mut arguments = Vec::new();
    let mut references = Vec::new();
    let mut place = 0;
    while place < rest.len() {
        let (argument, reference, _room) = if let Some((arg_class, arg_is_ptr)) = rt
            .struct_class_of(&rest[place], line)
            .map_err(|f| RuntimeError { message: the_message_of(f), line })?
        {
            marshal_struct_arg(rt, &arg_class, arg_is_ptr, &rest[place + 1], line)?
        } else {
            let Value::Text(text) = &rest[place] else {
                return Err(RuntimeError {
                    message: "Invalid arg type.".to_string(),
                    line,
                });
            };
            let Some((kind, address)) = crate::dll::parse_type(text) else {
                return Err(RuntimeError {
                    message: "Invalid arg type.".to_string(),
                    line,
                });
            };
            marshal(rt, kind, address, &rest[place + 1], line)?
        };
        arguments.push(argument);
        references.push(reference);
        place += 2;
    }
    // The object is the first argument of the call.
    let mut all = vec![NativeArg {
        kind: NativeType::Ptr,
        address: false,
        value: NativeValue::Integer(pointer),
    }];
    all.extend(arguments);
    let object = crate::desktop::ComObject {
        pointer: pointer as u64,
        kind: crate::classes::comvalue::the_kind_of_the_value(&second).unwrap_or(0),
    };
    // The kind of the answer that is not given is an `HRESULT`, and an
    // `HRESULT` that failed is the failure of the call.
    let failure_is_an_error = !has_return_type || returns == NativeType::HResult;
    let outcome = rt.desktop().com_method_is_called(
        &object,
        index as usize,
        &mut all,
        returns,
        failure_is_an_error,
    );
    let answer = match outcome {
        Ok(answer) => answer,
        Err(failure) => {
            // The call faulted: the code of the exception of the machine
            // goes in the `Extra` of the failure.
            if let Some(code) = failure.code {
                rt.remember_the_fault(code);
            }
            return Err(desktop_failure(failure.reason, line));
        }
    };
    for (argument, reference) in all[1..].iter().zip(references) {
        if !argument.address {
            continue;
        }
        let Some(reference) = reference else { continue };
        let NativeValue::Bytes(bytes) = &argument.value else {
            continue;
        };
        let written = if argument.kind.is_text() {
            Value::Text((crate::dll::decode(bytes, argument.kind)).into())
        } else if argument.kind.is_float() {
            Value::Float(crate::dll::decode_number(bytes, argument.kind))
        } else {
            Value::Int(crate::dll::decode_integer(bytes, argument.kind))
        };
        rt.write_reference(&reference, written);
    }
    Ok(if void {
        Value::Unset
    } else if let Some((ret_class, ret_is_ptr)) = struct_return {
        unmarshal_struct_return(rt, &ret_class, ret_is_ptr, answer, line)?
    } else {
        match answer.value {
            NativeValue::Integer(number) => Value::Int(number),
            NativeValue::Float(number) => Value::Float(number),
            NativeValue::Bytes(bytes) => {
                Value::Text((crate::dll::decode(&bytes, answer.kind)).into())
            }
        }
    })
}

/// `ComObjFromPtr(Ptr)`: the COM object of a pointer.
///
/// Measured on the binary of v2.0.19: the first parameter
/// wants a number, and a text throws "Parameter #1 of ComObjFromPtr
/// requires a Number, but received a String."; the **null** pointer throws
/// "Parameter #1 of ComObjFromPtr is invalid.".
///
/// The pointer is not touched: the value of the COM carries the address,
/// and the object it points at is the script's.
pub(crate) fn com_obj_from_ptr(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    if !matches!(first, Value::Int(_) | Value::Float(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ComObjFromPtr", TypeName::Number, &first),
            line,
        });
    }
    let pointer = first.to_number_lenient() as i64;
    if pointer == 0 {
        return Err(RuntimeError {
            message: "Parameter #1 of ComObjFromPtr is invalid.".to_string(),
            line,
        });
    }
    Ok(crate::classes::comvalue::the_value(
        pointer as u64,
        crate::classes::comvalue::THE_DISPATCH,
        0,
    ))
}

/// `IL_Create(Width, Height, Grow)`: make a list of images.
///
/// Measured on the binary of v2.0.19: it answers the number
/// that names the list it made.
pub(crate) fn il_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let initial = values
        .first()
        .and_then(|v| v.to_number())
        .map(|n| n as i32)
        .unwrap_or(2);
    let grow = values
        .get(1)
        .and_then(|v| v.to_number())
        .map(|n| n as i32)
        .unwrap_or(5);
    let large = values
        .get(2)
        .and_then(|v| v.to_number())
        .map(|n| n != 0.0)
        .unwrap_or(false);
    if let Ok(handle) = rt.desktop().v1_il_create(initial, grow, large)
        && handle != 0
    {
        return Ok(Value::Int(handle));
    }
    Ok(Value::Int(rt.make_an_image_list()))
}

/// `IL_Add(ImageList, IconFile, IconIndex)`: put an image in a list of images.
///
/// Measured on the binary of v2.0.19: it answers the place of
/// the image in the list -- one for the first -- and **zero** when the image
/// could not be loaded: a file that is not there, and a file that is not an
/// image, are both zero and not a failure. The list is looked at first: a
/// number that names no list is zero as well, and the **null** handle is
/// refused with "Parameter #1 of IL_Add is invalid.". A first parameter
/// that is not a number throws "Parameter #1 of IL_Add requires a Number,
/// but received a String.".
pub(crate) fn il_add(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    if !matches!(first, Value::Int(_) | Value::Float(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "IL_Add", TypeName::Number, &first),
            line,
        });
    }
    let list = number_of(values, 0) as i64;
    if list == 0 {
        return Err(RuntimeError {
            message: "Parameter #1 of IL_Add is invalid.".to_string(),
            line,
        });
    }
    let file = text_of(rt, values, 1);
    let icon = values
        .get(2)
        .and_then(|value| value.to_number())
        .map(|n| n as i64);
    if let Ok(index) = rt.desktop().v1_il_add(list, &file, icon.unwrap_or(1)) {
        return Ok(Value::Int(index));
    }
    // The image is the one of the machine: the same path that `LoadPicture`
    // takes, with the icon that the call names.
    let options = crate::desktop::PictureOptions {
        width: None,
        height: None,
        icon,
    };
    // An image that cannot be loaded is zero, and not a failure -- the
    // binary answers zero for a file that is not there and for a file that
    // is not an image.
    let image = rt.desktop().load_picture(&file, &options).ok().flatten();
    let Some(image) = image else {
        return Ok(Value::Int(0));
    };
    // A list that is not there is zero as well.
    Ok(Value::Int(
        rt.put_an_image_in_a_list(list, image as i64).unwrap_or(0),
    ))
}

/// `IL_Destroy(ImageList)`: take a list of images away.
///
/// Measured on the binary of v2.0.19: it answers **one** when
/// the list was there and **zero** when it was not -- the null handle among
/// them -- and a first parameter that is not a number throws "Parameter #1
/// of IL_Destroy requires a Number, but received a String.".
pub(crate) fn il_destroy(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = values.first().cloned().unwrap_or(Value::Int(0));
    if !matches!(first, Value::Int(_) | Value::Float(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "IL_Destroy", TypeName::Number, &first),
            line,
        });
    }
    let list = number_of(values, 0) as i64;
    if let Ok(ok) = rt.desktop().v1_il_destroy(list) {
        return Ok(Value::Int(ok as i64));
    }
    Ok(Value::Int(rt.take_an_image_list(list) as i64))
}

/// `SetCapsLockState`: the state of the lamp of the Caps Lock.
pub(crate) fn set_caps_lock_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_lock_state(rt, values, line, "CapsLock")
}

/// `SetNumLockState`: the state of the lamp of the Num Lock.
pub(crate) fn set_num_lock_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_lock_state(rt, values, line, "NumLock")
}

/// `SetScrollLockState`: the state of the lamp of the Scroll Lock.
pub(crate) fn set_scroll_lock_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    set_lock_state(rt, values, line, "ScrollLock")
}

/// The failure v2 gives when a window is looked for and is not there.
///
/// Measured on the binary of v2.0.19: `WinGetID` and
/// `WinGetClass` fail with it, while `WinGetList` answers an empty array and
/// `WinGetCount` answers the zero.
///
/// It is public because the backends answer it too: the desktop that finds
/// no window says it with these words, and the words are the ones of the
/// dialect.
pub const TARGET_WINDOW: &str = "Target window not found.";

/// The failure of a question about a control, when the window is there.
///
/// Measured on the binary of v2.0.19: `ControlGetText("x", "A")`
/// -- a window that is there -- fails with this, and not with an empty text.
///
/// It is public for the same reason as the one above.
pub const TARGET_CONTROL: &str = "Target control not found.";

/// The window that a `WinGet*` command asks about.
///
/// The parameters after the first are the text of the window and the two
/// exclusions, and the desktop of the box has none of them.
pub(super) fn window_target(
    values: &[Value],
) -> Result<crate::desktop::TheWindowWanted, RuntimeError> {
    Ok(crate::desktop::TheWindowWanted::of(values, 0))
}

/// `CaretGetPos`: where the caret of the text is.
///
/// Measured on the binary of v2.0.19: with a focused Edit it
/// answers 1 and writes the place of the caret into the two variables of the
/// caller; with no window, or nothing focused that holds a caret, it answers
/// 0 and the variables stay as they were. A call with no variables at all
/// still answers the one or the zero.
pub(crate) fn caret_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let caret = rt
        .desktop()
        .gui_caret()
        .map_err(|e| desktop_failure(e, line))?;
    match caret {
        Some((x, y)) => {
            if let Some(value) = values.first() {
                rt.write_reference(value, Value::Int(x));
            }
            if let Some(value) = values.get(1) {
                rt.write_reference(value, Value::Int(y));
            }
            Ok(Value::Int(1))
        }
        None => Ok(Value::Int(0)),
    }
}

/// The wording of a drive that is not there, measured on the binary of
/// v2.0.19: the readers of a drive -- the label and the serial
/// -- throw the path wording, and the operations on the hardware -- eject,
/// lock, unlock and retract -- throw the file wording. Both are the code of
/// the system in front of what it says.
pub(super) const DRIVE_PATH: &str = "(3) The system cannot find the path specified.";

pub(super) const DRIVE_FILE: &str = "(2) The system cannot find the file specified.";

/// `DriveGetLabel`: the label of the drive that a path is on.
pub(crate) fn drive_get_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_label(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(label) => Ok(Value::Text(label.into())),
        None => Err(RuntimeError {
            message: DRIVE_PATH.to_string(),
            line,
        }),
    }
}

/// `DriveGetSerial`: the serial of the drive that a path is on.
///
/// Measured on the binary of the same day: `DriveGetSerial` of a drive that
/// is there answers a whole number -- the volume serial of Windows. The
/// serial of a Linux drive is the string of the hardware, so a serial that
/// reads as a whole number is answered as one and the rest rides as text.
pub(crate) fn drive_get_serial(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_serial(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(serial) => match serial.parse::<i64>() {
            Ok(number) => Ok(Value::Int(number)),
            Err(_) => Ok(Value::Text(serial.into())),
        },
        None => Err(RuntimeError {
            message: DRIVE_PATH.to_string(),
            line,
        }),
    }
}

/// `DriveGetList`: the drives of the machine.
///
/// Measured on the binary of the same day: `DriveGetList` answers the drive
/// letters run together -- a letter is one character, so no separator is
/// needed -- and a call whose argument is not a drive type throws
/// "Parameter #1 of DriveGetList is invalid.". A drive of this platform is a
/// device name, which is more than one character, so the names ride apart on
/// newlines.
pub(crate) fn drive_get_list(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The optional type filter of v2: CDROM, REMOVABLE, FIXED, NETWORK,
    // RAMDISK or UNKNOWN, in any case. Any other text -- a path such as
    // "/" -- is refused with "Parameter #1 of DriveGetList is invalid.".
    let wanted = match values.first() {
        None => None,
        Some(value) => {
            let text = value.to_text_in(rt);
            if text.is_empty() {
                None
            } else {
                const TYPES: [&str; 6] =
                    ["cdrom", "removable", "fixed", "network", "ramdisk", "unknown"];
                let lower = text.to_ascii_lowercase();
                if !TYPES.contains(&lower.as_str()) {
                    return Err(RuntimeError {
                        message: crate::runtime::invalid_parameter(1, "DriveGetList"),
                        line,
                    });
                }
                Some(lower)
            }
        }
    };
    let drives = rt
        .desktop()
        .drive_list()
        .map_err(|e| desktop_failure(e, line))?;
    let drives = match wanted {
        None => drives,
        Some(wanted) => {
            let mut kept = Vec::new();
            for drive in drives {
                let kind = rt
                    .desktop()
                    .drive_type(&drive)
                    .ok()
                    .flatten()
                    .or_else(|| {
                        rt.desktop()
                            .drive_space(&drive)
                            .ok()
                            .flatten()
                            .map(|space| space.kind)
                    })
                    .map(|kind| kind.to_ascii_lowercase())
                    .unwrap_or_else(|| "unknown".to_string());
                if kind == wanted {
                    kept.push(drive);
                }
            }
            kept
        }
    };
    // Windows `drive_list()` yields drive roots like `["C:", "D:"]`. Official
    // AutoHotkey's `DriveGetList` concatenates the bare drive letters without
    // colons or separators (e.g. `"CD"`), so `Loop Parse DriveGetList("FIXED")`
    // yields one letter per iteration. Multi-character Unix device names ride
    // apart on newlines.
    let is_windows_letters = !drives.is_empty()
        && drives.iter().all(|d| {
            let bytes = d.as_bytes();
            bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
        });
    let text = if is_windows_letters {
        drives
            .iter()
            .map(|d| d.as_bytes()[0] as char)
            .collect::<String>()
    } else {
        drives.join("\n")
    };
    Ok(Value::Text(text.into()))
}

/// `DriveGetStatusCD`: the status of the drive a path is on, when it is a
/// CD or DVD reader.
///
/// Measured on the binary of the same day: `DriveGetStatusCD` of a drive
/// that is not a reader throws "Failed".
pub(crate) fn drive_get_status_cd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_status_cd(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(status) => Ok(Value::Text(status.into())),
        None => Err(RuntimeError {
            message: "Failed".to_string(),
            line,
        }),
    }
}

/// The shape of the hardware operations -- eject, lock, unlock and retract:
/// the drive has to be there first, and a drive that is not there throws the
/// file wording. Measured on the binary of the same day.
pub(super) fn the_drive_for_the_operation(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<String, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_label(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(_) => Ok(path),
        None => Err(RuntimeError {
            message: DRIVE_FILE.to_string(),
            line,
        }),
    }
}

/// `DriveEject`: eject the drive of a path.
pub(crate) fn drive_eject(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = the_drive_for_the_operation(rt, values, line)?;
    rt.desktop()
        .drive_eject(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `DriveLock`: lock the drive of a path against removal.
pub(crate) fn drive_lock(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = the_drive_for_the_operation(rt, values, line)?;
    rt.desktop()
        .drive_lock(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `DriveUnlock`: unlock the drive of a path.
pub(crate) fn drive_unlock(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = the_drive_for_the_operation(rt, values, line)?;
    rt.desktop()
        .drive_unlock(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `DriveRetract`: spin the drive of a path down.
pub(crate) fn drive_retract(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = the_drive_for_the_operation(rt, values, line)?;
    rt.desktop()
        .drive_retract(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `DriveSetLabel`: write a new label on the drive of a path.
///
/// Measured on the binary of the same day: `DriveSetLabel` of a drive that
/// is not there throws the path wording, like the readers do.
pub(crate) fn drive_set_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_label(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(_) => {}
        None => {
            return Err(RuntimeError {
                message: DRIVE_PATH.to_string(),
                line,
            });
        }
    }
    let label = text_of(rt, values, 1);
    rt.desktop()
        .drive_set_label(&path, &label)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `WinGetID`: the identifier of the first window that matches.
///
/// The answer is a number and not a text: measured on the binary of the
/// v2.0.33, the `Type(WinGetID())` is "Integer" and the `Type(WinGetIDLast())`
/// is "Integer" as well (source `lib/win.cpp:1699-1717` of it: the
/// identifier is a `UINT`).
///
/// **The call does not remember the window it found.** Measured on the binary
/// of the v2.0.33: after the `WinGetID("Magnifier")`, the `WinGetIDLast()` is
/// refused with "Target window not found." -- the window that a call names
/// no window after is about is the one that the `WinExist` found, and not
/// the one that a `WinGet*` read (source `window.cpp:490-494` of the
/// v2.0.33: "the window most recently found by WinExist()").
pub(crate) fn win_get_id(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = window_target(values)?;
    let windows = the_windows_that_answer(rt, &wanted, line)?;
    match the_window_named_by(rt, &windows, values.first()) {
        Some(window) => Ok(Value::Int(window.id)),
        None => Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        }),
    }
}

/// The window that the value names, inside a listing of the windows.
///
/// A number is the identifier of the window, and the text is its title:
/// measured on the binary of v2.0.19, the `WinGetID(102)`
/// is the window that has the identifier 102.
///
/// **The script that names no window asks about the window that it found
/// last.** Measured on the binary of the v2.0.33: the `WinGetClass` and the
/// `WinGetID` without a parameter are refused with "Target window not
/// found.", and they answer about the window that the script found last
/// when there is one -- the "Magnifier", in the measurement. The tree
/// answered with the first window of the listing, and with the window that
/// is in the foreground of the machine.
pub(super) fn the_window_named_by(
    rt: &mut Runtime<'_>,
    windows: &[crate::desktop::WindowInfo],
    value: Option<&Value>,
) -> Option<crate::desktop::WindowInfo> {
    if let Some(id) = crate::desktop::direct_hwnd_of(value) {
        return windows.iter().find(|window| window.id == id).cloned();
    }
    match value {
        Some(Value::Int(id)) => windows.iter().find(|window| window.id == *id).cloned(),
        Some(value) if !value.to_text_in(rt).is_empty() => {
            let wanted = value.to_text_in(rt);
            // The "A" is the window that is in the foreground of the machine:
            // the v2 resolves the target that way for every name of the
            // family (source `window.h:30-31` of the v2.0.33,
            // `USE_FOREGROUND_WINDOW`).
            if wanted.eq_ignore_ascii_case("A") {
                return windows.iter().find(|window| window.active).cloned();
            }
            let mode = crate::settings::title_match_mode();
            let carried = rt.dialect().the_struct_keyword_is_known();
            for window in windows {
                let parent = rt.desktop().window_parent(window.id).ok().flatten();
                if a_window_answers(mode, rt.dialect(), window, &wanted, carried, parent) {
                    return Some(window.clone());
                }
            }
            None
        }
        _ => the_window_the_script_found_last(rt, windows),
    }
}

/// `WinGetIDLast()`: the identifier of the window a `Win*` call last found.
///
/// Measured on the binary of v2.0.19: after `WinGetID()` finds a
/// window, `WinGetIDLast()` answers that window's id, and with no `Win*` call
/// before it, it answers "Target window not found." (round 222). On this
/// platform a window id is the text the compositor gives, so that is what is
/// answered. `WinExist` cannot set it: its desktop call says only whether a
/// window is there, not which one, and the fake desktop of the language tests
/// carries that call alone.
pub(crate) fn win_get_id_last(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match rt.the_last_window().and_then(|id| id.parse::<i64>().ok()) {
        Some(id) => Ok(Value::Int(id)),
        None => Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        }),
    }
}

/// `WinGetClass`: the class of the first window that matches.
pub(crate) fn win_get_class(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = window_target(values)?;
    let windows = the_windows_that_answer(rt, &wanted, line)?;
    match the_window_named_by(rt, &windows, values.first()) {
        Some(window) => Ok(Value::Text(window.class.clone().into())),
        None => Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        }),
    }
}

/// `WinGetList`: the identifiers of every window that matches.
///
/// A title that matches nothing is an empty array, and not a failure: measured
/// on the binary of v2.0.19.
///
/// The answer is an array of v2 and not a bare list of values, because a
/// script reads the `Length` of it and the places of it, and a list carries
/// neither.
///
/// **Every item is an Integer** -- the identifier of the window -- and not
/// the text of it. Measured on the binary of v2.0.33: `Type(WinGetList("ahk_class
/// AutoHotkeyGUI")[1])` is `Integer`, the item is the `Hwnd` of the `Gui`
/// that made the window, and `WinGetTitle(item)` answers the title. The tree
/// answered a String, and the `WinGetTitle(item)` looked for a window whose
/// title was the number.
pub(crate) fn win_get_list(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = window_target(values)?;
    let windows = the_windows_that_answer(rt, &wanted, line)?;
    let ids: Vec<Value> = windows.iter().map(|window| Value::Int(window.id)).collect();
    match crate::classes::construct("array", &ids, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(ids)),
    }
}

/// `WinGetCount`: how many windows match.
pub(crate) fn win_get_count(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = window_target(values)?;
    let windows = the_windows_that_answer(rt, &wanted, line)?;
    Ok(Value::Int(windows.len() as i64))
}

/// `WinGetPos`: where the window is and how big it is.
pub(crate) fn win_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    window_geometry_into(rt, values, line, "WinGetPos")
}

/// `WinGetClientPos`: the same place, of the part of the window that the
/// program draws in.
///
/// A Wayland client does not draw its own frame -- the compositor does -- so
/// the geometry that the compositor reports is the window the user sees, and
/// it is the answer of both commands here. On Windows the two differ by the
/// frame: measured on the binary of v2.0.19, the frame was
/// 819,479 1787x1262 and the client area 827,479 1771x1254.
pub(crate) fn win_get_client_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    window_geometry_into(rt, values, line, "WinGetClientPos")
}

/// `ControlGetText`: the text of a control of a window.
///
/// The control is found by its name and the window by its title, through the
/// accessibility layer, because that is the only description of the controls of
/// a window that a Wayland session keeps.
///
/// **A control that the application does not publish answers the empty text,
/// and that is not a failure.** Measured on the box with a dump of
/// the whole tree: `zenity` publishes its dialog -- the `Name` of the window is
/// the title of the window, and it is a `dialog` -- and publishes no name and no
/// text for anything inside it. Any client of AT-SPI sees the same nothing. The
/// walk therefore answers what the tree holds, which for that program is the
/// empty text.
pub(super) fn control_hwnd_arg(values: &[Value], index: usize) -> Option<i64> {
    match values.get(index) {
        Some(Value::Int(hwnd)) if *hwnd != 0 => Some(*hwnd),
        Some(value) => the_object_hwnd(value),
        None => None,
    }
}

pub(super) fn control_spec_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> String {
    match values.get(index) {
        Some(value) if the_object_hwnd(value).is_some() => {
            the_object_hwnd(value).unwrap_or_default().to_string()
        }
        _ => text_of(rt, values, index),
    }
}

/// Resolve `(control_spec, target_window_title)` for `Control*` builtins, falling
/// back to a `Gui.Control` object's or integer control HWND when `WinTitle` is omitted.
pub(super) fn resolve_control_and_title(
    rt: &mut Runtime<'_>,
    values: &[Value],
    ctrl_index: usize,
    title_index: usize,
    line: u32,
) -> Result<(String, String), RuntimeError> {
    let control = control_spec_of(rt, values, ctrl_index);
    let wanted = crate::desktop::TheWindowWanted::of(values, title_index);
    if wanted.title.is_empty() {
        if !wanted.asked
            && let Some(hwnd) = control_hwnd_arg(values, ctrl_index)
        {
            return Ok((hwnd.to_string(), hwnd.to_string()));
        }
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    let title = the_title_of_the_window(rt, &wanted, line)?;
    Ok((control, title))
}

pub(crate) fn control_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The empty title is the window that is not there: measured on the
    // binary of v2.0.33, the `ControlGetText` of a control with an
    // empty title is refused with "Target window not found.".
    let (control, title) = resolve_control_and_title(rt, values, 0, 1, line)?;
    match rt
        .desktop()
        .control_text(&control, &title)
        .map_err(|e| desktop_failure(e, line))?
    {
        crate::desktop::ControlAnswer::Found(text) => Ok(Value::Text(text.into())),
        crate::desktop::ControlAnswer::NoSuchWindow => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
        crate::desktop::ControlAnswer::NoSuchControl => Err(RuntimeError {
            message: TARGET_CONTROL.into(),
            line,
        }),
    }
}

/// `ControlGetVisible` and `ControlGetEnabled`: a flag of a control of a window.
///
/// Measured on the binary of v2.0.19 against a window of its own
/// making: both answer the integer **1** for a control that is there and visible
/// or enabled, and the two failures are the two of `ControlGetText`. The variant
/// is the name -- this one is `ControlGetVisible` and the other is
/// `ControlGetEnabled`.
pub(crate) fn control_flag(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let (control, title) = resolve_control_and_title(rt, values, 0, 1, line)?;
    let answer = if variant == 0 {
        rt.desktop().control_visible(&control, &title)
    } else {
        rt.desktop().control_enabled(&control, &title)
    }
    .map_err(|e| desktop_failure(e, line))?;
    match answer {
        crate::desktop::ControlFlag::Yes => Ok(Value::Int(1)),
        crate::desktop::ControlFlag::No => Ok(Value::Int(0)),
        crate::desktop::ControlFlag::NoSuchWindow => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
        crate::desktop::ControlFlag::NoSuchControl => Err(RuntimeError {
            message: TARGET_CONTROL.into(),
            line,
        }),
    }
}

/// `ControlSetText`: write a text into a control of a window.
///
/// Measured on the binary of v2.0.19: the answer is the **empty
/// text**, and the text of the control is the new one afterwards. The
/// parameters are the *new text first*, then the control, then the title --
/// which is the order of v2 and not the order of `ControlGetText`.
pub(crate) fn control_set_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let (control, title) = resolve_control_and_title(rt, values, 1, 2, line)?;
    match rt
        .desktop()
        .control_set_text(&control, &title, &text)
        .map_err(|e| desktop_failure(e, line))?
    {
        crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
        crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
        crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
            message: TARGET_CONTROL.into(),
            line,
        }),
    }
}

/// `ControlClick` and `ControlFocus`: an act on a named control of a window.
///
/// Measured on the binary of v2.0.19: both answer the **empty
/// text**, and the two failures are the two of `ControlGetText`. The variant is
/// the name -- this one is `ControlClick` and the other is `ControlFocus`.
pub(crate) fn control_act(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let (control, title) = resolve_control_and_title(rt, values, 0, 1, line)?;
    let answer = if variant == 0 {
        rt.desktop().control_click(&control, &title)
    } else {
        rt.desktop().control_focus(&control, &title)
    }
    .map_err(|e| desktop_failure(e, line))?;
    match answer {
        crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
        crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
        crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
            message: TARGET_CONTROL.into(),
            line,
        }),
    }
}

/// `ControlSendText`: type a text into a control of a window.
///
/// Measured on the binary of v2.0.19: the answer is the **empty
/// text**, and the control holds the text afterwards. The parameters are the
/// text first, then the control, then the title.
pub(crate) fn control_send_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let (control, title) = resolve_control_and_title(rt, values, 1, 2, line)?;
    match rt
        .desktop()
        .control_send_text(&control, &title, &text)
        .map_err(|e| desktop_failure(e, line))?
    {
        crate::desktop::ControlEdit::Done => Ok(Value::Text("".into())),
        crate::desktop::ControlEdit::NoSuchWindow => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
        crate::desktop::ControlEdit::NoSuchControl => Err(RuntimeError {
            message: TARGET_CONTROL.into(),
            line,
        }),
    }
}

/// `WinGetPID`: the process of a window.
///
/// Measured on the binary of v2.0.19: it answers the **Integer** of
/// the process, and a title that no window has is "Target window not found.".
///
/// The chain on this desktop is the accessibility bus: the registry names the
/// applications, a window is a child of one and its `Name` is its title, and the
/// bus answers the `PID` of a name -- measured on the box.
pub(crate) fn win_get_pid(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = crate::desktop::TheWindowWanted::of(values, 0);
    if wanted.asked && wanted.title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    // **The call that names no window asks about the window that the script
    // found last.** Measured on the binary of the v2.0.33: the `WinGetPID()`
    // of a script that found the "Magnifier" answers the process of it, and
    // the `WinGetPID()` of a script that found no window at all is refused
    // with "Target window not found.".
    let title = if values.is_empty() {
        the_title_of_the_window_the_script_found_last(rt, line)?
    } else {
        the_title_of_the_window(rt, &wanted, line)?
    };
    let listed_pid = if !values.is_empty()
        && let Ok(windows) = rt.desktop().windows()
    {
        the_windows_of_the_listing(rt, &windows, &wanted)
            .into_iter()
            .next()
            .and_then(|w| (w.pid > 0).then_some(w.pid))
    } else {
        None
    };
    let pid = match rt
        .desktop()
        .window_pid(&title)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(pid) => Some(pid),
        None => listed_pid,
    };
    match pid {
        Some(pid) => Ok(Value::Int(pid)),
        None => Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        }),
    }
}

/// `WinGetProcessName` and `WinGetProcessPath`: the program of a window.
///
/// Measured on the binary of v2.0.19: the name is the file name of
/// the program (`AutoHotkey64.exe`) and the path is the whole of it, and a title
/// that no window has is "Target window not found.".
///
/// They ride the chain of `WinGetPID`: the window's title names an application on
/// the accessibility bus, the bus answers its process, and the process table
/// answers the name and the path -- which the `Processes` capability already
/// reads.
pub(crate) fn win_get_process(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = crate::desktop::TheWindowWanted::of(values, 0);
    if wanted.asked && wanted.title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    // **The call that names no window asks about the window that the script
    // found last.** Measured on the binary of the v2.0.33: the
    // `WinGetProcessName()` of a script that found the "Magnifier" answers
    // "Magnify.exe", and the `WinGetProcessName()` of a script that found no
    // window at all is refused with "Target window not found.".
    let title = if values.is_empty() {
        the_title_of_the_window_the_script_found_last(rt, line)?
    } else {
        the_title_of_the_window(rt, &wanted, line)?
    };
    let listed_pid = if !values.is_empty()
        && let Ok(windows) = rt.desktop().windows()
    {
        the_windows_of_the_listing(rt, &windows, &wanted)
            .into_iter()
            .next()
            .and_then(|w| (w.pid > 0).then_some(w.pid))
    } else {
        None
    };
    let pid = match rt
        .desktop()
        .window_pid(&title)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(pid) => pid,
        None => match listed_pid {
            Some(pid) => pid,
            None => {
                return Err(RuntimeError {
                    message: TARGET_WINDOW.into(),
                    line,
                });
            }
        },
    };
    let number = pid.to_string();
    let answer = if variant == 0 {
        rt.desktop().process_name(Some(&number))
    } else {
        rt.desktop().process_path(Some(&number))
    }
    .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(text) => Ok(Value::Text(text.into())),
        None => Err(RuntimeError {
            message: "Target process not found.".into(),
            line,
        }),
    }
}

/// `Persistent`: whether the script keeps running after its auto-execute ends.
///
/// Measured on the binary of v2.0.19: it answers the Integer **0**.
/// The answer is the value that the script had before the call: the
/// `Persistent` of v2.0.33 (`source/script2.cpp:1988-1996` of the reference)
/// writes the new value and answers the old one, and the old one of a script
/// that never asked is the zero.
///
/// The ask is the thing that keeps the run alive: a script that asked for it
/// does not end with its statements, and the run goes on with the events of
/// the machine. The argument is the ask: the `Persistent` without an argument
/// asks the script to live, and the `Persistent false` asks it not to.
pub(crate) fn persistent(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let asked = match values.first() {
        // The `Persistent` without an argument is the request to stay:
        // it is the commonest use, and it is what the v2 does
        // (`aNewValue.value_or(TRUE)`).
        None => true,
        // The v2 takes a number that is not zero as the true, and a text
        // that is not a number as the false.
        Some(value) => token_to_int64(value) != 0,
    };
    let was = rt.the_script_is_persistent();
    rt.the_script_asked_to_stay(asked);
    Ok(Value::Int(was as i64))
}

/// `Critical`: whether the script is not interrupted while it runs.
///
/// Measured on the binary of v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// FileAppend "1: crit=" Critical() " is=" A_IsCritical "`n", "*"
/// Critical(true)
/// FileAppend "2: was=" Critical(true) " is=" A_IsCritical "`n", "*"
/// ```
///
/// - `Critical()` answers the criticality that was there -- the zero
///   before the first call -- and leaves sixteen in it: the thread is
///   critical;
/// - `Critical(x)` answers the criticality that was there and leaves the
///   number of `x` in it: `Critical(true)` leaves one there and
///   `Critical(false)` leaves zero there;
/// - `A_IsCritical` answers the number that is there: sixteen while the
///   thread is critical, one after a `Critical(true)` and zero after a
///   `Critical(false)`.
///
/// The setting is read as a text, the way the official reads it: a
/// setting that is not there or that is empty is the "On" of the v1, the
/// word "On" -- whatever its case -- is the "On" too, and anything else is
/// the number that the text begins with. The number that is not zero
/// turns the criticality on, and the zero turns it off.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// FileAppend("on=" Critical("On") " is=" A_IsCritical "`n", "*")
/// FileAppend("blank=" Critical("") " is=" A_IsCritical "`n", "*")
/// FileAppend("off=" Critical("Off") " is=" A_IsCritical "`n", "*")
/// ```
///
/// The answer of the official is that the "On" leaves the sixteen of the
/// criticality there, that the empty text leaves the sixteen there and
/// that the "Off" leaves the zero there. The probe of the measurement is
/// `p1-critical-official.ahk`, and its answer is `on=7 is=16`,
/// `blank=0 is=16` and `off=16 is=0`: the first number of each line is
/// the criticality that was there, and the second is the criticality that
/// the call leaves.
///
/// The criticality of the official is a `DWORD` and the answer of the
/// `Critical` is a whole number of thirty-two bits: the `Critical(-1)`
/// leaves the 4294967295 there, and the answer of the call that comes
/// after is the minus one of that.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// FileAppend("neg=" Critical(-1) " is=" A_IsCritical "`n", "*")
/// FileAppend("next=" Critical(1.5) " is=" A_IsCritical "`n", "*")
/// ```
///
/// The answer of the official is `neg=5 is=4294967295` and `next=-1 is=1`:
/// the criticality that the official keeps is the biggest whole number
/// that fits, and the answer of the call that comes after is the minus
/// one of it.
pub(crate) fn critical(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The setting of the official is read as a text
    // (`bif_impl void Critical(optl<StrArg> aSetting, int &aRetVal)`,
    // `source/script2.cpp:2578` of the v2.0.33), and the text is read as
    // the number that it begins with.
    let setting = match values.first() {
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    let flag = if setting.is_empty() || setting.eq_ignore_ascii_case("on") {
        // The criticality of the official is the sixteen when it is turned
        // on without a number (`UNINTERRUPTIBLE_PEEK_FREQUENCY`,
        // `source/defines.h:1006` of the v2.0.33).
        16
    } else {
        let number = the_number_that_the_setting_begins_with(&setting);
        if number == 0 {
            0
        } else {
            number as i64
        }
    };
    let previous = rt.set_the_critical_flag(flag);
    // The answer of the official is a whole number of thirty-two bits
    // (`int &aRetVal`), and the criticality that it keeps is a `DWORD`.
    Ok(Value::Int(previous as i32 as i64))
}

/// The number that the setting of the `Critical` begins with, the way the
/// official reads it.
///
/// The official reads the setting with `ATOU`, which is `(UINT)ATOI64(...)`
/// (`source/util.h:499` of the v2.0.33): the whole number that the text
/// begins with, and the sign of it counts -- the minus one is the biggest
/// whole number that fits.
pub(super) fn the_number_that_the_setting_begins_with(text: &str) -> u32 {
    let text = text.trim_start();
    let (body, negative) = match text.strip_prefix('-') {
        Some(body) => (body, true),
        None => (text.strip_prefix('+').unwrap_or(text), false),
    };
    let mut number: i64 = 0;
    for character in body.chars() {
        let Some(digit) = character.to_digit(10) else {
            break;
        };
        number = number.saturating_mul(10).saturating_add(digit as i64);
    }
    let number = if negative {
        number.wrapping_neg()
    } else {
        number
    };
    number as u32
}

/// `ListVars`: show the variables of the script.
///
/// Measured on the binary of v2.0.19: it answers the **empty
/// text**, and it does not block. A window of v2 shows the variables; this
/// runtime has one channel for what a script shows -- the `output` of the
/// report, which is where a `MsgBox` goes -- so a line for each variable goes
/// there, and the answer is the empty text.
///
/// **The names are the keys the runtime keeps**, which are the names of the
/// script without their case. A script that writes `MyVar` is listed as `myvar`,
/// and that is a difference from v2 that is written down rather than hidden.
///
/// Measured on the notes of v2.1-alpha.3: a variable with no value is shown
/// as `name: unset` behind the gate. The v2 has no line for such a name.
pub(crate) fn list_vars(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mut lines: BTreeMap<String, String> = rt
        .variable_names()
        .into_iter()
        .map(|(name, value)| (name, format!("[{value}]")))
        .collect();
    // The v2.1 shows a variable that holds no value as `name: unset`
    // (alpha.3). The v2 leaves such a name out of the listing, the way this
    // runtime has always done.
    if rt.dialect().the_struct_keyword_is_known() {
        for name in rt.the_names_of_the_unset_variables() {
            lines
                .entry(name.clone())
                .or_insert_with(|| ": unset".to_string());
        }
    }
    for (name, suffix) in lines {
        rt.push_output(format!("{name}{suffix}"));
    }
    Ok(Value::Text("".into()))
}

/// The four bounds of a monitor, written into the references of the call.
pub(super) fn the_monitor_bounds_into(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    name: &str,
) -> Result<Value, RuntimeError> {
    // The bounds are the parameters after the number, and they are given by
    // reference: the second parameter of the call is the first of them.
    for index in 0..4 {
        let Some(value) = values.get(index + 1) else {
            continue;
        };
        if !is_writable_reference(rt, value) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(index + 2, name, "a VarRef", value),
                line,
            });
        }
    }
    let (index, monitors) = the_monitor_of(rt, values, name, line)?;
    let Some(monitor) = the_monitor_at(&monitors, index) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        });
    };
    let places = [monitor.left, monitor.top, monitor.right, monitor.bottom];
    for (index, place) in places.iter().enumerate() {
        if values.get(index + 1).is_some() {
            rt.write_reference(&values[index + 1], Value::Int(*place));
        }
    }
    Ok(Value::Int(1))
}

/// The drive that a path is on, and the failure v2 gives when it is not there.
///
/// Measured on the binary of v2.0.19: `DriveGetSpaceFree` of a
/// drive that is not there is a failure, while `DriveGetType` of one answers
/// the empty text -- the two commands disagree about the same question.
pub(super) fn the_drive_of(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    name: &str,
) -> Result<crate::desktop::DriveSpace, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_space(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(space) => Ok(space),
        None => Err(RuntimeError {
            message: format!("{name}: the drive of {path} is not there."),
            line,
        }),
    }
}

/// `DriveGetSpaceFree`: the free space of a drive, in megabytes.
pub(crate) fn drive_get_space_free(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        the_drive_of(rt, values, line, "DriveGetSpaceFree")?.free,
    ))
}

/// `DriveGetCapacity`: the capacity of a drive, in megabytes.
pub(crate) fn drive_get_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(
        the_drive_of(rt, values, line, "DriveGetCapacity")?.capacity,
    ))
}

/// `DriveGetStatus`: whether the drive is ready.
///
/// Measured on the binary of v2.0.19: a drive that is there is
/// "Ready". The answer for a drive that is not there was **not** measured; the
/// empty text is used, which is what `DriveGetType` answers for the same drive.
pub(crate) fn drive_get_status(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_space(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(_) => Ok(Value::Text("Ready".into())),
        None => Ok(Value::Text("".into())),
    }
}

/// `DriveGetFilesystem`: the filesystem of a drive, as the machine names it.
///
/// Measured on the binary of v2.0.19: a drive that is not there
/// answers the empty text, the way `DriveGetType` does -- and not a failure,
/// the way `DriveGetSpaceFree` does.
pub(crate) fn drive_get_filesystem(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_space(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(space) => Ok(Value::Text(space.filesystem.into())),
        None => Ok(Value::Text("".into())),
    }
}

/// `DriveGetType`: the kind of a drive, in the word of v2.
pub(crate) fn drive_get_type(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    match rt
        .desktop()
        .drive_space(&path)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(space) => Ok(Value::Text(space.kind.into())),
        None => Ok(Value::Text("".into())),
    }
}

/// The longest a wait for a window may block.
///
/// It is the cap of `Sleep`, and it is there for the same reason: the runner's
/// timeout is checked between two statements, so a call that blocked forever
/// could not be stopped by it. The binary of v2.0.19 waits for a long time when
/// the seconds are left out of a `WinWait`, measured; this
/// runtime bounds it.
pub(super) const MAX_WINDOW_WAIT_MS: u64 = 60_000;

/// The seconds of a wait, in milliseconds.
///
/// The third parameter of v2 is the seconds. A call without it waits the
/// cap.
///
/// The timeout that is not written is a wait that does not end: it is
/// what the v1 does with the `WinWait, title` without a timeout,
/// measured on the binary of v1.1.37.02.
///
/// The zero is not the same thing in the two dialects, and the difference
/// was measured on the binaries:
///
/// - the v1 says that the zero is the half second, and a wait of the
///   half second is what the binary of v1.1.37.02 does;
/// - the v2 answers at once, without waiting, and that is what the
///   binary of v2.0.33 does.
pub(super) fn window_wait_timeout(rt: &Runtime<'_>, values: &[Value]) -> u64 {
    let seconds = match values.get(2) {
        Some(value) => match value.to_number() {
            Some(seconds) => seconds,
            // The timeout that is not a number is the timeout that is
            // not written: the wait does not end.
            None => return MAX_WINDOW_WAIT_MS,
        },
        None => return MAX_WINDOW_WAIT_MS,
    };
    if seconds < 0.0 {
        return MAX_WINDOW_WAIT_MS;
    }
    if seconds == 0.0 {
        // The zero of the v1 is the half second, and the zero of the v2
        // is a wait that comes back at once.
        return if rt
            .dialect()
            .policy()
            .runtime
            .win_wait_zero_timeout_is_half_second
        {
            500
        } else {
            0
        };
    }
    (seconds * 1000.0).min(MAX_WINDOW_WAIT_MS as f64) as u64
}

/// The title that a wait looks for.
///
/// The title that is not written is the last window that a script found:
/// the v1 and the v2 ask for it that way. The source of the v1
/// (`window.cpp:571-576` of v1.1.37.02) says it for the `WinExist`, and
/// the waits ask the `WinExist` for the window.
///
/// The rule needs nothing else: a text or an exclusion makes the title a
/// plain title, and the title that is empty with an exclusion is the title
/// of every window.
///
/// The window is named by its title, and not by its identifier: the
/// desktop of the box matches the titles. With no window found the title
/// stays empty, and the empty title is the title of no window at all.
pub(super) fn the_title_of_a_wait(rt: &mut Runtime<'_>, values: &[Value]) -> String {
    let title = text_of(rt, values, 0);
    if !title.is_empty() {
        return title;
    }
    let text = text_of(rt, values, 1);
    let excludes: Vec<String> = values
        .iter()
        .skip(3)
        .take(2)
        .map(|value| value.to_text_in(rt))
        .filter(|text| !text.is_empty())
        .collect();
    if !text.is_empty() || !excludes.is_empty() {
        return title;
    }
    let id = rt.active_last_window().map(|id| id.to_string());
    let Some(id) = id else {
        return title;
    };
    let Ok(windows) = rt.desktop().windows() else {
        return title;
    };
    windows
        .into_iter()
        .find(|window| window.id.to_string() == id)
        .map(|window| window.title)
        .unwrap_or(title)
}

/// Wait for the condition of a `WinWait` family command.
pub(super) fn window_wait_into(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    what: crate::desktop::WaitFor,
) -> Result<Option<String>, RuntimeError> {
    let title = the_title_of_a_wait(rt, values);
    let mode = crate::settings::title_match_mode();
    let timeout = window_wait_timeout(rt, values);
    // A title that names a window group is waited for by the runtime: the
    // groups of the script are the runtime's, and the desktop would find
    // no window at all.
    if crate::desktop::criteria::WindowCriteria::parse_in(&title, rt.dialect()).the_group_is_named()
    {
        return the_group_is_waited_for(rt, &title, timeout, what, line);
    }
    // The exclusions are the titles of the windows that do not answer
    // the wait. The title is what the script excludes, and the text of
    // the window needs the text of the controls, which the desktop of
    // the box does not have.
    let excludes: Vec<String> = values
        .iter()
        .skip(3)
        .take(1)
        .map(|value| value.to_text_in(rt))
        .filter(|text| !text.is_empty())
        .collect();
    rt.desktop()
        .window_wait(&title, mode, what, timeout, &excludes)
        .map_err(|e| desktop_failure(e, line))
}

/// Wait for a window of a group, by the listing of the desktop.
///
/// The answers are the ones of the wait of the desktop: the identifier of
/// the window for the two waits that find one, the empty text when the two
/// waits that wait for the absence end well, and `None` when the time ran
/// out.
pub(super) fn the_group_is_waited_for(
    rt: &mut Runtime<'_>,
    title: &str,
    timeout: u64,
    what: crate::desktop::WaitFor,
    line: u32,
) -> Result<Option<String>, RuntimeError> {
    let waited = rt.now_ms();
    loop {
        let windows = the_windows_a_title_names(rt, title)
            .map_err(|reason| RuntimeError {
                message: reason,
                line,
            })?;
        let found = windows.first();
        let holds = match what {
            crate::desktop::WaitFor::Present => found.is_some(),
            crate::desktop::WaitFor::Active => found.is_some_and(|window| window.active),
            crate::desktop::WaitFor::NotActive => found.is_none_or(|window| !window.active),
            crate::desktop::WaitFor::Close => found.is_none(),
        };
        if holds {
            return Ok(match what {
                crate::desktop::WaitFor::Present | crate::desktop::WaitFor::Active => {
                    found.map(|window| window.id.to_string())
                }
                _ => Some(String::new()),
            });
        }
        if rt.now_ms().saturating_sub(waited) >= timeout {
            return Ok(None);
        }
        rt.sleep_ms(50);
    }
}

/// `WinWait`: wait for a window that matches to exist.
///
/// The answer of v2 is the identifier of the window, or the zero when the
/// timeout ran out -- measured on the binary of v2.0.19. The
/// identifier of a Wayland window is a token, so it is text here.
pub(crate) fn win_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match window_wait_into(rt, values, line, crate::desktop::WaitFor::Present)? {
        Some(id) => Ok(Value::Text(id.into())),
        None => Ok(Value::Int(0)),
    }
}

/// `WinWaitActive`: wait for a window that matches to have the focus.
pub(crate) fn win_wait_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match window_wait_into(rt, values, line, crate::desktop::WaitFor::Active)? {
        Some(id) => Ok(Value::Text(id.into())),
        None => Ok(Value::Int(0)),
    }
}

/// `WinWaitNotActive`: wait for no matching window to have the focus.
///
/// v2 answers `1` and `0` for this one, and not the identifier -- measured on
/// the binary of v2.0.19.
pub(crate) fn win_wait_not_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let met = window_wait_into(rt, values, line, crate::desktop::WaitFor::NotActive)?.is_some();
    Ok(Value::Int(if met { 1 } else { 0 }))
}

/// `WinWaitClose`: wait for a matching window to be gone.
pub(crate) fn win_wait_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let met = window_wait_into(rt, values, line, crate::desktop::WaitFor::Close)?.is_some();
    Ok(Value::Int(if met { 1 } else { 0 }))
}

/// `WinGetMinMax`: whether the window is maximized, minimized, or neither.
///
/// The answer is the number of v2: `1`, `-1` or `0`. A window that is not
/// there is the failure of v2, measured on the binary of v2.0.19.
pub(crate) fn win_get_min_max(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = window_target(values)?;
    let mode = crate::settings::title_match_mode();
    // **The call that names no window asks about the window that the script
    // found last.** Measured on the binary of the v2.0.33: the
    // `WinGetMinMax()` of a script that found the "Magnifier" answers 0, and
    // the `WinGetMinMax()` of a script that found no window at all is
    // refused with "Target window not found.".
    let title = if values.is_empty() {
        the_title_of_the_window_the_script_found_last(rt, line)?
    } else {
        wanted.title.clone()
    };
    if title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        });
    }
    match rt
        .desktop()
        .window_min_max(&title, mode)
        .map_err(|e| desktop_failure(e, line))?
    {
        Some(answer) => Ok(Value::Int(answer)),
        None => Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        }),
    }
}

/// The four places of a `WinGetPos`, written into the references of the call.
pub(super) fn window_geometry_into(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    name: &str,
) -> Result<Value, RuntimeError> {
    // The four places of v2 are given by reference, and a value where a
    // variable is wanted is refused the way v2 refuses it.
    for index in 0..4 {
        let Some(value) = values.get(index) else {
            continue;
        };
        // A place that the caller left out is a hole: the place is not
        // written, and the hole is not a failure.
        //
        // Measured on the binary of v2.0.33: the `WinGetPos(, , , &h)` of
        // a window writes the height of it into the `h`, and the
        // `WinGetPos(&x, , , )` writes the place of it into the `x`.
        if matches!(value, Value::Unset) {
            continue;
        }
        if !matches!(value, Value::Reference(_)) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(index + 1, name, "a VarRef", value),
                line,
            });
        }
    }
    // **The call that names no window asks about the window that the script
    // found last**, and the fifth parameter is the window. Measured on the
    // binary of the v2.0.33: the `WinGetPos()` of a script that found the
    // "Magnifier" answers the place of it, and the `WinGetPos()` of a script
    // that found no window at all is refused with "Target window not
    // found.".
    let title = match values.get(4) {
        None => the_title_of_the_window_the_script_found_last(rt, line)?,
        Some(_) => text_of(rt, values, 4),
    };
    if title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        });
    }
    let mode = crate::settings::title_match_mode();
    let geometry = rt
        .desktop()
        .window_geometry(&title, mode)
        .map_err(|e| desktop_failure(e, line))?;
    let Some(geometry) = geometry else {
        return Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        });
    };
    let places = [geometry.x, geometry.y, geometry.width, geometry.height];
    for (index, place) in places.iter().enumerate() {
        if values.get(index).is_some() {
            rt.write_reference(&values[index], Value::Int(*place));
        }
    }
    // The answer of v2 is the empty text.
    Ok(Value::Text("".into()))
}

/// `Sleep`: the pause, in milliseconds.
/// `EditGetLineCount(Hwnd)`: how many lines the text of a control holds.
///
/// Measured on the binary of v2.0.19: a control added with three
/// lines answers 3. The handle of the control is the number that names it.
pub(crate) fn edit_get_line_count(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as u64;
    rt.desktop()
        .gui_line_count(number)
        .map(Value::Int)
        .map_err(|reason| desktop_failure(reason, line))
}

/// `EditGetLine(N, Hwnd)`: the text of the Nth line of a control.
///
/// Measured on the binary of v2.0.19: **the number comes first and
/// the handle second**, and called the other way round the reference answers
/// "Target window not found.", which reads as though the handle were wrong while
/// the two parameters had traded places. The text is read through the channel of
/// `Value`, which already answers the whole text of a control.
pub(crate) fn edit_get_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = number_of(values, 0).max(1.0) as usize;
    let number = number_of(values, 1) as u64;
    let text = rt
        .desktop()
        .gui_value(number, None)
        .map_err(|reason| desktop_failure(reason, line))?;
    let found = text.split('\n').nth(wanted - 1).unwrap_or("");
    Ok(Value::Text(found.to_string().into()))
}

/// `EditGetCurrentLine(Hwnd)`: which line the cursor of a control is on.
///
/// The place of the cursor is the helper's answer, and the line is the number of
/// breaks before it plus one -- the text of an entry carries its breaks, measured
/// in round 143.
pub(crate) fn edit_get_current_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as u64;
    let cursor = rt
        .desktop()
        .gui_cursor(number)
        .map_err(|reason| desktop_failure(reason, line))?;
    let text = rt
        .desktop()
        .gui_value(number, None)
        .map_err(|reason| desktop_failure(reason, line))?;
    let before: usize = (cursor.max(0) as usize).min(text.chars().count());
    let breaks = text.chars().take(before).filter(|c| *c == '\n').count();
    Ok(Value::Int(breaks as i64 + 1))
}

/// `EditGetCurrentCol(Hwnd)`: which column of its line the cursor is at.
///
/// The place is the helper's answer and the text comes through the channel of
/// `Value`; the column is the distance from the last break before it, counted from
/// one, and the first line has no break to measure from.
pub(crate) fn edit_get_current_col(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as u64;
    let cursor = rt
        .desktop()
        .gui_cursor(number)
        .map_err(|reason| desktop_failure(reason, line))?;
    let text = rt
        .desktop()
        .gui_value(number, None)
        .map_err(|reason| desktop_failure(reason, line))?;
    let before: usize = (cursor.max(0) as usize).min(text.chars().count());
    let seen: Vec<char> = text.chars().take(before).collect();
    let column = match seen.iter().rposition(|held| *held == '\n') {
        Some(at) => seen.len() - at,
        None => seen.len() + 1,
    };
    Ok(Value::Int(column as i64))
}

/// `EditGetSelectedText(Hwnd)`: the text a control of the script has selected.
pub(crate) fn edit_get_selected_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as u64;
    rt.desktop()
        .gui_selection(number)
        .map(Value::text)
        .map_err(|reason| desktop_failure(reason, line))
}

/// `ControlGetFocus(Title?)`: the `ClassNN` of the control that has the focus.
///
/// Answered for a window of the script's own, which the helper made and therefore
/// knows the focus of; the focus of another program's window is not read, and says
/// so rather than answering a control that is not the one the script meant.
pub(crate) fn control_get_focus(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "the focus of a window of another program is not read by this runtime, and this script has no window of its own".to_string(),
            line,
        });
    }
    rt.desktop()
        .gui_focused()
        .map(Value::text)
        .map_err(|reason| desktop_failure(reason, line))
}

/// `ControlGetHwnd(Control)`: the handle of a control of the script's window.
///
/// The control is named by its `ClassNN`, and the answer is the number that names
/// it -- the same number an event about it carries.
pub(crate) fn control_get_hwnd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    if let Some(hwnd) = control_hwnd_arg(values, 0) {
        return Ok(Value::Int(hwnd));
    }
    let number = gui_control_number_of(rt, values, 0, line)?;
    if let Ok(hwnd) = rt.desktop().gui_handle(number)
        && hwnd != 0
    {
        return Ok(Value::Int(hwnd));
    }
    Ok(Value::Int(number as i64))
}

/// `ControlHide(Control)` and `ControlShow(Control)`: hide or show a control of
/// the script's window, named by its `ClassNN`.
pub(super) fn the_visibility_of_a_control(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    on: bool,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    let classnn = values
        .first()
        .and_then(|v| crate::classes::the_property_of_a_control(v, "classnn"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| control_spec_of(rt, values, 0));
    rt.desktop()
        .gui_visibility(&classnn, on)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn control_visibility(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_visibility_of_a_control(rt, values, line, false)
}

pub(crate) fn control_show(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_visibility_of_a_control(rt, values, line, true)
}

/// `ControlGetClassNN(Control)`: the class and number that name a control.
///
/// Answered for a window of the script's own. The name is what v2 gives a control
/// of a window it made, and the lookup that already exists is what checks that the
/// control is really there.
pub(crate) fn control_get_classnn(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // A control given by its handle is named by the class of it and its
    // place among the controls of the same class of its parent.
    if let Some(hwnd) = control_hwnd_arg(values, 0) {
        let classnn = rt
            .desktop()
            .control_classnn_of(hwnd)
            .map_err(|reason| desktop_failure(reason, line))?;
        return Ok(Value::Text(classnn.into()));
    }
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    let classnn = values
        .first()
        .and_then(|v| crate::classes::the_property_of_a_control(v, "classnn"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| control_spec_of(rt, values, 0));
    rt.desktop()
        .gui_number_named(&classnn)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text(classnn.into()))
}

/// `ControlSetEnabled(Value, Control)`: set the sensitivity of a control of the
/// script's window.
///
/// Round 35 refused this because the accessibility layer has no call to change
/// another program's control state -- true, and not this case: the control is the
/// helper's own, and `set_sensitive` is one call.
pub(super) fn the_state_of_a_control(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    what: &str,
    on: bool,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    let classnn = values
        .get(1)
        .and_then(|v| crate::classes::the_property_of_a_control(v, "classnn"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| control_spec_of(rt, values, 1));
    rt.desktop()
        .gui_control_state(&classnn, what, on)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn control_set_enabled(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = number_of(values, 0) != 0.0;
    the_state_of_a_control(rt, values, line, "enabled", on)
}

/// `ControlGetChecked(Control)` and `ControlSetChecked(Value, Control)`: whether a
/// check box of the script's window is ticked.
///
/// Round 35 refused this because the accessibility layer reports no `CHECKED` state
/// and a click toggles, which is true of another program's window and not of this
/// one: the check box is the helper's own and its state is one call.
pub(super) fn the_tick_of_a_control(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    at: usize,
    setting: Option<bool>,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    let number = gui_control_number_of(rt, values, at, line)?;
    let checked = rt
        .desktop()
        .gui_checked(number, setting)
        .map_err(|reason| desktop_failure(reason, line))?;
    match setting {
        Some(_) => Ok(Value::Text("".into())),
        None => Ok(Value::Int(checked)),
    }
}

pub(crate) fn control_get_checked(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_tick_of_a_control(rt, values, line, 0, None)
}

pub(crate) fn control_set_checked(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = number_of(values, 0) != 0.0;
    the_tick_of_a_control(rt, values, line, 1, Some(on))
}

/// `EditPaste(Text, Hwnd)`: put a text into a control of the script at its cursor.
///
/// Measured on the binary of v2.0.19: the **text comes first** and
/// the handle second, as the whole family does.
pub(crate) fn edit_paste(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let number = gui_control_number_of(rt, values, 1, line)?;
    rt.desktop()
        .gui_paste(number, &text)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `ControlMove(X, Y, W, H, Control, WinTitle)`: moves a control of a window.
///
/// Measured on the binary of v2.0.19: the shape is
/// `ControlMove X, Y, W, H, Control, WinTitle` -- the **control is the
/// fifth parameter**, and a call that leaves it out is refused with
/// "Parameter #5 of ControlMove must not be omitted in this case."; the
/// first parameter is a number, and a text throws "Parameter #1 of
/// ControlMove requires a Number, but received a String."; and a control
/// or a window that is not there throws "Target window not found.".
///
/// **A call that names a control that IS there hangs the binary.** Measured
///: `ControlMove("10", "20", "100", "30", "Edit1", "title")`
/// on a window of the script never came back, and the run was killed after
/// ten seconds. There is no answer of the binary to match, and this runtime
/// does not wait forever either -- so the call that names a control that is
/// there answers the reason of this tree.
pub(crate) fn control_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The control is the fifth parameter, and the binary wants it.
    if values.len() < 5 {
        return Err(RuntimeError {
            message: "Parameter #5 of ControlMove must not be omitted in this case.".to_string(),
            line,
        });
    }
    let opt_coord = |index: usize| -> Result<Option<i64>, RuntimeError> {
        match values.get(index) {
            None | Some(Value::Unset) => Ok(None),
            Some(Value::Text(t)) if t.is_empty() => Ok(None),
            _ => Ok(Some(number_argument(values, index, line, "ControlMove")? as i64)),
        }
    };
    let x = opt_coord(0)?;
    let y = opt_coord(1)?;
    let w = opt_coord(2)?;
    let h = opt_coord(3)?;
    // If Control is a `Gui.Control` object (with `__number`) or integer HWND of
    // our own GUI control, move/resize it directly via the desktop.
    if let Some(control_val) = values.get(4) {
        let ctrl_hwnd = crate::classes::object_get_slot(control_val, "hwnd")
            .and_then(|v| v.to_number())
            .map(|n| n as u64)
            .or(match control_val {
                Value::Int(h) if *h > 0 => Some(*h as u64),
                _ => None,
            })
            .unwrap_or(0);
        if ctrl_hwnd != 0 {
            let win_hwnd = the_target_of_a_window(rt, values, 5, line)
                .ok()
                .map(|(_, win)| win.id as u64)
                .unwrap_or(0);
            if rt
                .desktop()
                .control_move_hwnd(win_hwnd, ctrl_hwnd, x, y, w, h)
                .is_ok()
            {
                return Ok(Value::Text("".into()));
            }
        }
        if let Some(number) = crate::classes::the_number_of_a_control(control_val)
            && number > 0
        {
            if w.is_some() || h.is_some() {
                let (_, _, cur_w, cur_h) = rt.desktop().gui_control_pos(number).unwrap_or((0, 0, 0, 0));
                let _ = rt
                    .desktop()
                    .gui_size(number, w.unwrap_or(cur_w), h.unwrap_or(cur_h));
            }
            return Ok(Value::Text("".into()));
        }
    }
    // The target: the window of the script by its title, and the control of
    // it by its ClassNN.
    let title = text_of(rt, values, 5);
    the_window_of_the_script(rt, &title, line)?;
    let classnn = control_spec_of(rt, values, 4);
    match rt.desktop().gui_number_named(&classnn) {
        Ok(number) => {
            if let Ok(ctrl_hwnd) = rt.desktop().gui_handle(number as u64)
                && ctrl_hwnd > 0
            {
                let win_hwnd = the_target_of_a_window(rt, values, 5, line)
                    .ok()
                    .map(|(_, win)| win.id as u64)
                    .unwrap_or(0);
                if rt
                    .desktop()
                    .control_move_hwnd(win_hwnd, ctrl_hwnd as u64, x, y, w, h)
                    .is_ok()
                {
                    return Ok(Value::Text("".into()));
                }
            }
            if w.is_some() || h.is_some() {
                let (_, _, cur_w, cur_h) = rt
                    .desktop()
                    .gui_control_pos(number as u64)
                    .unwrap_or((0, 0, 0, 0));
                let _ = rt.desktop().gui_size(
                    number as u64,
                    w.unwrap_or(cur_w),
                    h.unwrap_or(cur_h),
                );
            }
            Ok(Value::Text("".into()))
        }
        // A control that is not there is the failure of the target.
        Err(_) => Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        }),
    }
}

/// `WinSetTitle(NewTitle, WinTitle)`: rename a window of the script.
///
/// Measured on the binary of v2.0.19: it answers the empty text after
/// renaming, and a window that is not there answers *"Target window not found."*
///
/// **The script's own window and not another program's**: renaming someone else's
/// window is not something a Wayland client can do, and the title of its own window
/// is the `Title` this tree already answers (round 71).
pub(crate) fn win_set_title(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let new_title = text_of(rt, values, 0);
    let target = text_of(rt, values, 1);
    the_window_of_the_script(rt, &target, line)?;
    rt.desktop()
        .gui_title(0, Some(&new_title))
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// The window of the script, if the title the script named is that window.
///
/// The title is matched the way the script matches the titles -- the v2 by
/// default is that the title **contains** the text and the case matters --
/// and a window that does not match is not there: *"Target window not
/// found."* Shared by the names that act on the script's own window. A
/// target with a criterion of the machine is not answered here: the caller
/// asks the listing of the desktop.
pub(super) fn the_window_of_the_script(
    rt: &mut Runtime<'_>,
    target: &str,
    line: u32,
) -> Result<(), RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        });
    }
    let current = rt
        .desktop()
        .gui_title(0, None)
        .map_err(|reason| desktop_failure(reason, line))?;
    // The target that names the active window is not a text of the title:
    // it is the window that has the focus, and the tree moves the window
    // of the script.
    //
    // Measured on the binary of v2.0.33: the `WinMove(, , 300, 200, "A")`
    // moves the window that has the focus.
    let active = crate::desktop::criteria::the_title_is_the_active_window(target);
    // The call that names no window is the window of the script, as it
    // always was here.
    if target.is_empty() || active {
        return Ok(());
    }
    let criteria =
        crate::desktop::criteria::WindowCriteria::parse_in(target, rt.dialect());
    if criteria.a_criterion_beside_the_title_is_written() {
        if criteria.id.is_some()
            && let Ok(windows) = rt.desktop().windows()
        {
            let wanted = crate::desktop::TheWindowWanted {
                title: target.to_string(),
                text: String::new(),
                exclude_titles: Vec::new(),
                exclude_texts: Vec::new(),
                asked: true,
                direct_hwnd: None,
            };
            if let Some(matched) = the_windows_of_the_listing(rt, &windows, &wanted).first()
                && matched.title == current
            {
                return Ok(());
            }
        }
        return Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        });
    }
    // The title is matched with the mode of the script, and not by the
    // "contains" of the v2 alone: measured on the binary of v1.1.37.02
    // (`scripts/v1-probes/probe-winquote.ahk`), the v1 begins in the mode
    // where the title of the window **starts** with the text.
    let mode = criteria.the_title_match_mode(crate::settings::title_match_mode(), rt.dialect());
    if !mode.matches(&current, &criteria.title).unwrap_or(false) {
        return Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        });
    }
    Ok(())
}

/// `WinHide(WinTitle)` and `WinShow(WinTitle)`: take the script's window off the
/// screen and put it back.
///
/// Measured on the binary of v2.0.19: both answer the empty text, and
/// a window that is not there answers *"Target window not found."*
pub(super) fn the_visibility_of_the_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    shown: bool,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    let state = if shown { "show" } else { "hide" };
    if let Err(script_err) = the_window_of_the_script(rt, &target, line) {
        let every_window = the_command_acts_on_every_window_of_the_group(rt, &target);
        if try_external_window_state(rt, values, state, line, every_window)? {
            return Ok(Value::Text("".into()));
        }
        return Err(script_err);
    }
    let answer = if shown {
        rt.desktop().gui_show(0)
    } else {
        rt.desktop().gui_hide()
    };
    answer.map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn win_hide(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_visibility_of_the_window(rt, values, line, false)
}

pub(crate) fn win_show(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_visibility_of_the_window(rt, values, line, true)
}

/// `WinActivate`, `WinMinimize`, `WinMaximize` and `WinRestore` of the script's
/// window.
///
/// Measured on the binary of v2.0.19: all four answer the empty text,
/// and a window that is not there answers *"Target window not found."*
///
/// They go through the option channel of round 132, which already asks the helper to
/// act on the window, so none of them needs a method of its own.
pub(super) fn try_external_window_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    state: &str,
    line: u32,
    every_window: bool,
) -> Result<bool, RuntimeError> {
    // A number is the identifier of a window of the machine, and the
    // listing is the one that knows it: the window is acted on as it is,
    // with no title to match.
    if let Some(id) = crate::desktop::direct_hwnd_of(values.first()) {
        let Some(window) = rt.desktop().window_by_id(id) else {
            return Ok(false);
        };
        let handled = rt
            .desktop()
            .set_window_state(&window, state)
            .map_err(|reason| desktop_failure(reason, line))?;
        if handled {
            the_last_window_is_remembered(rt, &window);
        }
        return Ok(handled);
    }
    let wanted = crate::desktop::TheWindowWanted::of(values, 0);
    if wanted.title.is_empty() && wanted.text.is_empty() {
        // A command that names no window acts on the last one a `Win*` call
        // found. Measured on the binary of v2.0.33:
        // the `WinMinimize`, the `WinRestore` and the `WinMaximize` that
        // come after a `WinActivate` act on the window it found, and the
        // `WinActivate` that names no title brings that window to the front.
        let Some(id) = the_last_window_of_the_dialect(rt) else {
            return Ok(false);
        };
        let Some(window) = rt.desktop().window_by_id(id) else {
            return Ok(false);
        };
        let handled = rt
            .desktop()
            .set_window_state(&window, state)
            .map_err(|reason| desktop_failure(reason, line))?;
        if handled {
            the_last_window_is_remembered(rt, &window);
        }
        return Ok(handled);
    }
    let Ok(windows) = rt.desktop().windows() else {
        return Ok(false);
    };
    let found = the_windows_of_the_listing(rt, &windows, &wanted);
    // The commands that act upon every window of a group act on each one
    // that answers the target, the top one first.
    if every_window {
        let mut handled = false;
        for window in found {
            if rt
                .desktop()
                .set_window_state(&window, state)
                .map_err(|reason| desktop_failure(reason, line))?
            {
                handled = true;
            }
        }
        return Ok(handled);
    }
    let Some(window) = found.into_iter().next() else {
        return Ok(false);
    };
    let handled = rt
        .desktop()
        .set_window_state(&window, state)
        .map_err(|reason| desktop_failure(reason, line))?;
    if handled {
        the_last_window_is_remembered(rt, &window);
    }
    Ok(handled)
}

/// The window a `Win*` call found last, the way the dialect remembers it.
///
/// The text a target carries may be the `ahk_id` of a window: the number
/// is the answer either way.
pub(super) fn the_last_window_of_the_dialect(rt: &Runtime<'_>) -> Option<i64> {
    let said = rt.active_last_window()?;
    let said = said.trim();
    said.strip_prefix("ahk_id ")
        .unwrap_or(said)
        .parse::<i64>()
        .ok()
}

/// The window that was acted on is the last one found: a `Win*` call that
/// names no window after this one acts on it, the way the reference carries
/// the last found window.
pub(super) fn the_last_window_is_remembered(rt: &mut Runtime<'_>, window: &crate::desktop::WindowInfo) {
    rt.remember_active_last_window(&window.id.to_string());
}

/// Whether the command that changes the state of the windows acts on every
/// window that the target names.
///
/// Measured on the page of the `GroupAdd` of the v1.1.37.02: "The commands
/// `WinMinimize`, `WinMaximize`, `WinRestore`, `WinHide`, `WinShow`,
/// `WinClose`, and `WinKill` will operate upon all the group's windows" --
/// and every other windowing command operates upon the topmost one only.
/// A target that names no group is one window, as it always was.
pub(crate) fn the_command_acts_on_every_window_of_the_group(rt: &Runtime<'_>, target: &str) -> bool {
    crate::desktop::criteria::WindowCriteria::parse_in(target, rt.dialect()).the_group_is_named()
}

pub(super) fn the_state_of_the_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    state: &str,
) -> Result<Value, RuntimeError> {
    // The v2 reads the .Hwnd of an object target: a plain object has none,
    // and the read is a PropertyError, not a target that is not found.
    if let Some(value @ Value::Object(_)) = values.first() {
        rt.read_property(value, "Hwnd", line)
            .map_err(|failure| RuntimeError {
                message: the_message_of(failure),
                line,
            })?;
    }
    let target = text_of(rt, values, 0);
    if let Err(script_err) = the_window_of_the_script(rt, &target, line) {
        let every_window = the_command_acts_on_every_window_of_the_group(rt, &target);
        if try_external_window_state(rt, values, state, line, every_window)? {
            return Ok(Value::Text("".into()));
        }
        return Err(script_err);
    }
    rt.desktop()
        .gui_option(state, true)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn win_activate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "activate")
}

/// `WinActivateBottom`: activate the window at the bottom of the ones that
/// match.
///
/// Measured on the binary of v2.0.19, with two windows of the
/// script matching one title: the BOTTOM one -- the first the script made --
/// is the one that ends up active, and the call answers the empty text. This
/// runtime makes one window of the script, so the bottom one that matches is
/// the one there, and the activation is the same call `WinActivate` makes. A
/// target that does not match the window of the script is "Target window not
/// found.", the wording `WinActivate` answers for the same thing.
pub(crate) fn win_activate_bottom(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "activate")
}

pub(crate) fn win_minimize(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "minimize")
}

pub(crate) fn win_maximize(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "maximize")
}

pub(crate) fn win_restore(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "restore")
}

/// `WinSetEnabled(Value, WinTitle)`: the sensitivity of the script's window.
///
/// Measured on the binary of v2.0.19: it answers the empty text, and a
/// window that is not there answers *"Target window not found."* It goes through the
/// `disabled` word of the option channel, which is the same state the other way up.
pub(crate) fn win_set_enabled(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = number_of(values, 0) != 0.0;
    if let Ok((_, window)) = the_target_of_a_window(rt, values, 1, line)
        && rt.desktop().set_window_enabled(&window, on).is_ok()
    {
        return Ok(Value::Text("".into()));
    }
    let target = text_of(rt, values, 1);
    the_window_of_the_script(rt, &target, line)?;
    rt.desktop()
        .gui_option("disabled", !on)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `WinMoveTop(WinTitle)`: bring the script's window to the front.
///
/// Measured on the binary of v2.0.19: it answers the empty text, and a
/// window that is not there answers *"Target window not found."* It is the `activate`
/// word of the option channel: presenting a window raises it.
pub(crate) fn win_move_top(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "activate")
}

/// `WinMinimizeAll` and `WinMinimizeAllUndo`: minimize every window of the
/// session and undo it.
///
/// Measured on the binary of v2.0.19: both answer the empty
/// text. The effect reaches every window of the session, and the windows
/// this runtime can act on are the ones of the script: the wayland client
/// reads the listing of the compositor and carries no action that moves the
/// windows of other programs. The shape of the call is the contract here --
/// the same shape the binary answers -- and the effect is carried for the
/// window of the script alone.
pub(crate) fn win_minimize_all(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Ok(Value::Text("".into()));
    }
    rt.desktop()
        .gui_option("minimize", true)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `WinMinimizeAllUndo`: put the minimized windows back.
pub(crate) fn win_minimize_all_undo(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Ok(Value::Text("".into()));
    }
    rt.desktop()
        .gui_option("restore", true)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `WinMoveBottom(WinTitle)`: send the window to the bottom of the order.
///
/// Measured on the binary of v2.0.19: it answers the empty
/// text, and a window that is not there answers "Target window not found.".
/// An earlier note said GTK removed the call that lowers a window -- that is
/// true of GTK 4, and the helper draws with GTK 3, which carries it. On
/// Wayland the compositor decides the order and may refuse the request; the
/// request is the part a program owns, and the call is made either way.
pub(crate) fn win_move_bottom(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "movebottom")
}

/// `WinClose(WinTitle)` and `WinKill(WinTitle)`: close the script's window.
///
/// Measured on the binary of v2.0.19: both answer the empty text, and a
/// window that is not there answers *"Target window not found."*
///
/// **The script's own window and not another program's**: round 31 reverted a
/// `WinClose` because the compositor's toplevel listing publishes no close request,
/// and that is still true of a foreign window. Its own is the `close` word of the
/// option channel -- the helper made the window and can close it.
pub(super) fn the_close_of_the_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    state: &str,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    let every_window = the_command_acts_on_every_window_of_the_group(rt, &target);
    if try_external_window_state(rt, values, state, line, every_window)? {
        return Ok(Value::Text("".into()));
    }
    the_window_of_the_script(rt, &target, line)?;
    rt.desktop()
        .gui_destroy(0)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn win_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_close_of_the_window(rt, values, line, "close")
}

pub(crate) fn win_kill(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the page of the `WinKill` of the v1.1.37.02: the window
    // is closed "forcibly" -- the process of a window of another program is
    // terminated, and a window of the script is closed.
    the_close_of_the_window(rt, values, line, "kill")
}

/// `WinSetTransparent(Value, WinTitle)` and `WinGetTransparent(WinTitle)`: the
/// opacity of the script's window.
///
/// Measured on the binary of v2.0.19: the set answers the empty text,
/// the get answers the number that was set, `"Off"` means opaque, and a window that is
/// not there answers *"Target window not found."*
pub(crate) fn win_set_transparent(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let written = text_of(rt, values, 0);
    // "Off" is what v2 means by opaque.
    let setting = if written.eq_ignore_ascii_case("off") {
        255
    } else {
        number_of(values, 0) as i64
    };
    if let Ok((_, window)) = the_target_of_a_window(rt, values, 1, line)
        && rt
            .desktop()
            .window_set_transparent(&window.id.to_string(), setting)
            .is_ok()
    {
        return Ok(Value::Text("".into()));
    }
    let target = text_of(rt, values, 1);
    the_window_of_the_script(rt, &target, line)?;
    rt.desktop()
        .gui_opacity(Some(setting))
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn win_get_transparent(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    if the_script_owns_the_window(rt, &target, line)? {
        the_window_of_the_script(rt, &target, line)?;
        return rt
            .desktop()
            .gui_opacity(None)
            .map(|alpha| match alpha {
                Some(alpha) => Value::Int(alpha),
                None => Value::Text("".into()),
            })
            .map_err(|reason| desktop_failure(reason, line));
    }
    // Measured on the binary of the v2.0.33: the `WinGetTransparent` of a
    // window of another program reads the attributes of the layered window
    // (source `lib/win.cpp:1859` of it), and a window that is not layered
    // has no alpha at all: the answer of the official is the empty text.
    let id = the_identifier_of_the_window_the_call_names(rt, values, line)?;
    match rt
        .desktop()
        .window_transparent(&id)
        .map_err(|reason| desktop_failure(reason, line))?
    {
        Some(alpha) => Ok(Value::Int(alpha)),
        None => Ok(Value::Text("".into())),
    }
}

/// `WinRedraw(WinTitle)`: ask the script's window to draw itself again.
///
/// Measured on the binary of v2.0.19: it answers the empty text, and a
/// window that is not there answers *"Target window not found."* It is the `redraw`
/// word of the option channel.
pub(crate) fn win_redraw(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_state_of_the_window(rt, values, line, "redraw")
}

/// `ObjPtr(Object)` and `ObjFromPtr(Ptr)`: the number that names an object, and the
/// object a number names.
///
/// Measured on the binary of v2.0.19: `ObjPtr` answers an Integer and
/// `ObjFromPtr` of it answers the same object, so the pair round-trips. The number is
/// an **identity and not an address**: the same object always answers the same
/// number, and it is shaped like an address because that is what v2 answers.
pub(crate) fn obj_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value.clone(),
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    Ok(Value::Int(rt.the_pointer_of(&value)))
}

pub(crate) fn obj_from_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as i64;
    match rt.the_object_of(number) {
        Some(value) => Ok(value),
        None => Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ObjFromPtr"),
            line,
        }),
    }
}

/// `ObjPtrAddRef(Object)` and `ObjFromPtrAddRef(Ptr)`: the pair of `ObjPtr` that also
/// keeps a reference.
///
/// Measured on the binary of v2.0.19: the pair round-trips, and a value
/// that is not an object is refused as *"Expected an object but got an Integer."*
///
/// The reference this tree adds is the one its `Rc` already holds: the number that
/// names the object is kept in the runtime's table, which is a holder, so the object
/// outlives what would otherwise have dropped it.
pub(crate) fn obj_ptr_add_ref(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value.clone(),
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    if !matches!(value, Value::Object(_)) {
        let kind = the_kind_of(&value);
        // The reference says "an Integer", not "a Integer".
        let article = if kind.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        return Err(RuntimeError {
            message: format!("Expected an object but got {article} {kind}."),
            line,
        });
    }
    Ok(Value::Int(rt.the_pointer_of_add_ref(&value)))
}

pub(crate) fn obj_from_ptr_add_ref(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_of(values, 0) as i64;
    match rt.the_object_of(number) {
        Some(value) => Ok(value),
        None => Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "ObjFromPtrAddRef"),
            line,
        }),
    }
}

/// The name of the kind of a value, for the message of a refusal.
pub(super) fn the_kind_of(value: &Value) -> &'static str {
    match value {
        Value::Int(_) => "Integer",
        Value::Float(_) => "Float",
        Value::Text(_) => "String",
        Value::Object(_) => "Object",
        _ => "value that is not an object",
    }
}

/// `SoundGetName(Component, Device)`: the name of a sound device.
///
/// Measured on the binary of v2.0.19: the shape is
/// `SoundGetName Component, Device`; with no component the answer is the
/// name of the device that plays -- "Speakers" on the machine of that
/// day -- and with the component one the name of the one that records
/// -- "Microphone". The component two answers the **empty text**, and a
/// component that is not there throws **"Component not found."**.
///
/// The name of a device is the name that the machine shows of it, and
/// the v2.0.33 takes it from the property `PKEY_Device_FriendlyName`
/// of the device -- read in its source (`source/lib/sound.cpp` of the
/// reference tree). The tree answers the same way.
///
/// The name is the name of the machine: the mixer of the session publishes
/// it, and this runtime answers the volume and the mute of the same
/// device already.
pub(crate) fn sound_get_name(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let component = text_of(rt, values, 0).trim().to_string();
    let device = text_of(rt, values, 1).trim().to_string();
    let (plays, records) = rt
        .desktop()
        .sound_device_names()
        .map_err(|reason| desktop_failure(reason, line))?;
    // A device that is named is the one that is asked for.
    if !device.is_empty() {
        return match rt
            .desktop()
            .sound_device_named(&device)
            .map_err(|reason| desktop_failure(reason, line))?
        {
            Some(name) => Ok(Value::Text(name.into())),
            None => Err(RuntimeError {
                message: "Device not found".to_string(),
                line,
            }),
        };
    }
    match component.as_str() {
        // The device that plays, and the one that records.
        "" => Ok(Value::Text(plays.into())),
        "1" => Ok(Value::Text(records.into())),
        // The second component of the device is there and it has no name.
        "2" => Ok(Value::Text("".into())),
        _ => Err(RuntimeError {
            message: "Component not found".to_string(),
            line,
        }),
    }
}

/// `SoundGetInterface(IID, Component, Device)`: an interface of a sound device.
///
/// Measured on the binary of v2.0.19: the first parameter is
/// the **identifier of the interface** -- a GUID in the form
/// "{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}" -- and anything else throws
/// "Parameter #1 of SoundGetInterface is invalid.". A GUID that the machine
/// does not carry the interface of answers **zero**.
///
/// The interfaces of the sound of Windows are COM objects of Windows, and
/// this platform has no COM: every GUID that is a GUID answers zero, the
/// way the binary answers for the interfaces it does not support.
pub(crate) fn sound_get_interface(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let iid = text_of(rt, values, 0).trim().to_string();
    if !is_the_identifier_of_an_interface(&iid) {
        return Err(RuntimeError {
            message: "Parameter #1 of SoundGetInterface is invalid.".to_string(),
            line,
        });
    }
    let device = device_of(rt, values, 2);
    let pointer = rt
        .desktop()
        .sound_interface_of_the_device(&device, &iid)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Int(pointer as i64))
}

/// Whether a text is the identifier of an interface.
///
/// The form is the one of the binary of v2.0.19, measured:
/// the braces, and eight hexadecimal numbers, four, four, four and twelve.
pub(super) fn is_the_identifier_of_an_interface(text: &str) -> bool {
    let Some(inner) = text
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return false;
    };
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.len() != 5 {
        return false;
    }
    let widths = [8, 4, 4, 4, 12];
    parts
        .iter()
        .zip(widths)
        .all(|(part, width)| part.len() == width && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `WinGetTransColor`: the colour a window lets through.
///
/// The colour is the one of a **layered** window: the window that lets the
/// pixels of the screen through, and the colour that is not drawn. A window
/// that is not layered has no such colour, and the answer is the empty text.
///
/// Measured on the binary of v2.0.33: the window of the script
/// answered the empty text, and the colour is written as "0xRRGGBB" in the
/// order of the bits of the red, the green and the blue.
pub(crate) fn win_trans_color(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (_wanted, window) = the_target_of_a_window(rt, values, 0, line)?;
    let colour = rt
        .desktop()
        .window_trans_color(&window.title)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text(colour.into()))
}

/// `WinSetTransColor`: the colour a window lets through.
///
/// The colour is written as the name of one of the seventeen colours of HTML,
/// as a hexadecimal number, or as the word "Off" -- and "Off" takes the colour
/// key away.
///
/// Measured on the binary of v2.0.33: a colour that is not a
/// colour is "Parameter #1 of WinSetTransColor is invalid." with the text in
/// the `Extra`; a number is the colour in the order of the bits of the red,
/// the green and the blue, and a float is a refusal.
pub(crate) fn win_set_trans_color(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let colour: u32 = match values.first() {
        Some(Value::Int(number)) => (number & 0x00FF_FFFF) as u32,
        Some(Value::Text(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("off") {
                crate::window_style::COLOUR_NONE
            } else {
                match crate::window_style::the_colour_of_a_text(trimmed) {
                    Some(colour) => colour,
                    None => {
                        return Err(RuntimeError {
                            message: "Parameter #1 of WinSetTransColor is invalid.".to_string(),
                            line,
                        });
                    }
                }
            }
        }
        // The v2 refuses a number that is not a whole one and an object: the
        // colour is a value of its own.
        _ => {
            return Err(RuntimeError {
                message: "Parameter #1 of WinSetTransColor is invalid.".to_string(),
                line,
            });
        }
    };
    let (_wanted, window) = the_target_of_a_window(rt, values, 1, line)?;
    // The desktop takes the colour in the order of the bits of the red, the
    // green and the blue, and the empty text is the colour key taken away.
    let written = if colour == crate::window_style::COLOUR_NONE {
        String::new()
    } else {
        format!("0x{:06X}", colour)
    };
    rt.desktop()
        .window_set_trans_color(&window.title, &written)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `WinGetStyle` and `WinGetExStyle`: the style of a window.
///
/// The style is the number of the bits of Windows: the `WS_*` bits say how a
/// window is decorated and what it may do, and the extended style is the
/// `WS_EX_*` of it. The machine is the one that keeps them, and the desktop
/// is asked.
///
/// Measured on the binary of v2.0.33: the style of the window
/// of the script is `80674816` (`0x04CF0000` -- `WS_OVERLAPPEDWINDOW` with
/// the `WS_CLIPSIBLINGS` the machine adds) and its extended style is `256`
/// (`WS_EX_WINDOWEDGE`); a window that is not there is "Target window not
/// found." with the title in the `Extra`.
pub(crate) fn win_style(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let extended = variant == 1;
    let (_wanted, window) = the_target_of_a_window(rt, values, 0, line)?;
    let style = rt
        .desktop()
        .window_style(&window.title, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Int(style))
}

/// `WinSetStyle` and `WinSetExStyle`: the style of a window is written.
///
/// The text of the style says what to do with the style that is there: `+`
/// adds the bits, `-` takes them away, `^` turns them around, and a text
/// without a prefix replaces the style.
///
/// Measured on the binary of v2.0.33: an empty text is
/// "Parameter #1 of WinSetStyle is invalid." with "empty string" in the
/// `Extra`, and a text that holds no number is **not** a refusal -- the v2
/// reads it as zero, the way its `ATOU` reads it.
pub(crate) fn win_set_style(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let extended = variant == 1;
    let name = if variant == 1 {
        "WinSetExStyle"
    } else {
        "WinSetStyle"
    };
    let text = text_of(rt, values, 0);
    let Some(change) = crate::window_style::the_style_change_of_a_text(&text) else {
        return Err(RuntimeError {
            message: format!("Parameter #1 of {name} is invalid."),
            line,
        });
    };
    let (_wanted, window) = the_target_of_a_window(rt, values, 1, line)?;
    let current = rt
        .desktop()
        .window_style(&window.title, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    let wanted = change.the_style_of(current as u32);
    rt.desktop()
        .window_set_style(&window.title, wanted as i64, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `ControlGetStyle` and `ControlGetExStyle`: the style of a control.
///
/// A control is a window of its own, and its style is the number of the bits
/// of Windows the way the style of a window is.
pub(crate) fn control_style(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let extended = variant == 1;
    // A control given by its handle: read its style directly without requiring
    // a visible WinTitle (e.g. `ControlGetStyle(this.hwnd)`).
    if let Some(hwnd) = control_hwnd_arg(values, 0) {
        let style = rt
            .desktop()
            .control_style_of_hwnd(hwnd, extended)
            .map_err(|reason| desktop_failure(reason, line))?;
        return Ok(Value::Int(style));
    }
    let control = control_spec_of(rt, values, 0);
    let wanted = crate::desktop::TheWindowWanted::of(values, 1);
    if wanted.title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    let title = the_title_of_the_window(rt, &wanted, line)?;
    // The window and the control have to be there: measured on the binary of
    // v2.0.33, the refusal is "Target window not found." or
    // "Target control not found." -- and not with the reason of the desktop.
    match rt
        .desktop()
        .control_text(&control, &title)
        .map_err(|reason| desktop_failure(reason, line))?
    {
        crate::desktop::ControlAnswer::Found(_) => {}
        crate::desktop::ControlAnswer::NoSuchWindow => {
            return Err(RuntimeError {
                message: TARGET_WINDOW.into(),
                line,
            });
        }
        crate::desktop::ControlAnswer::NoSuchControl => {
            return Err(RuntimeError {
                message: TARGET_CONTROL.into(),
                line,
            });
        }
    }
    let style = rt
        .desktop()
        .control_style(&control, &title, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Int(style))
}

/// `ControlSetStyle` and `ControlSetExStyle`: the style of a control is written.
///
/// The text of the style says what to do with the style that is there, the way
/// it says it for a window.
pub(crate) fn control_set_style(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let extended = variant == 1;
    let name = if variant == 1 {
        "ControlSetExStyle"
    } else {
        "ControlSetStyle"
    };
    let text = text_of(rt, values, 0);
    let Some(change) = crate::window_style::the_style_change_of_a_text(&text) else {
        return Err(RuntimeError {
            message: format!("Parameter #1 of {name} is invalid."),
            line,
        });
    };
    // A control given by its handle: the machine reads its style and
    // writes the new one, without a window of the script being open.
    if let Some(hwnd) = control_hwnd_arg(values, 1) {
        let current = rt
            .desktop()
            .control_style_of_hwnd(hwnd, extended)
            .map_err(|reason| desktop_failure(reason, line))?;
        let wanted = change.the_style_of(current as u32);
        rt.desktop()
            .control_set_style_of_hwnd(hwnd, wanted as i64, extended)
            .map_err(|reason| desktop_failure(reason, line))?;
        return Ok(Value::Text("".into()));
    }
    let control = control_spec_of(rt, values, 1);
    let wanted = crate::desktop::TheWindowWanted::of(values, 2);
    if wanted.title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    let title = the_title_of_the_window(rt, &wanted, line)?;
    // The window and the control have to be there: measured on the binary of
    // v2.0.33, the refusal is "Target window not found." or
    // "Target control not found." -- and not with the reason of the desktop.
    match rt
        .desktop()
        .control_text(&control, &title)
        .map_err(|reason| desktop_failure(reason, line))?
    {
        crate::desktop::ControlAnswer::Found(_) => {}
        crate::desktop::ControlAnswer::NoSuchWindow => {
            return Err(RuntimeError {
                message: TARGET_WINDOW.into(),
                line,
            });
        }
        crate::desktop::ControlAnswer::NoSuchControl => {
            return Err(RuntimeError {
                message: TARGET_CONTROL.into(),
                line,
            });
        }
    }
    let current = rt
        .desktop()
        .control_style(&control, &title, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    let wanted = change.the_style_of(current as u32);
    rt.desktop()
        .control_set_style(&control, &title, wanted as i64, extended)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// The window that a call of the family of the style names.
///
/// The target of a `WinGetStyle` is its first parameter and the target of a
/// `WinSetStyle` is its second one: the style itself comes first.
///
/// The title that is empty is the failure of v2: the v2 falls back to the last
/// found window, and this runtime keeps none. The window that is not there is
/// the same failure, and the desktop says it with the words of the dialect
/// (`ahk::builtins::TARGET_WINDOW`).
///
/// The parameters after the target are the text of the window and the
/// two exclusions, and the whole target is what the window names.
pub(super) fn the_target_of_a_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    index: usize,
    line: u32,
) -> Result<(crate::desktop::TheWindowWanted, crate::desktop::WindowInfo), RuntimeError> {
    let mut wanted = crate::desktop::TheWindowWanted::of(values, index);
    // A number is the identifier of the window of the machine: measured on
    // the binary of v2.0.33 (`target/probes/win/g20.ahk`), the
    // `WinGetStyle(g.Hwnd)` and the `WinGetExStyle(g.Hwnd)` answer the style
    // of the window of the `Gui`.
    if let Some(Value::Int(id)) = values.get(index) {
        wanted.asked = true;
        wanted.title = format!("ahk_id {id}");
    }
    if wanted.title.is_empty() {
        // A command of the family that names no window asks about the
        // last one a `Win*` call found (`WinExist` and the rest remember
        // it). With no window found yet, there is no target.
        match rt.the_last_window() {
            Some(id) => wanted.title = format!("ahk_id {id}"),
            None => {
                return Err(RuntimeError {
                    message: TARGET_WINDOW.to_string(),
                    line,
                });
            }
        }
    }
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    let found = the_windows_of_the_listing(rt, &windows, &wanted);
    match found.into_iter().next() {
        Some(window) => Ok((wanted, window)),
        None => Err(no_window(line)),
    }
}

/// The title of the window that the target names.
///
/// The window is the first one that answers the target, and its title is
/// what the desktop receives: the desktop looks for the window by the
/// title, and the target has already chosen which of the windows with
/// the same title is the one that answers.
///
/// The window that the criterion `ahk_id` names is the one that the
/// desktop receives by the handle: the handle is the one that the v1 uses
/// (source `window.cpp:586-606` of v1.1.37.02), and the title of a window
/// that is a child of another one does not name the window -- two windows
/// can have the same title, and only the handle says which of them is
/// the one that the script asked for.
///
/// Measured on the binary of v1.1.37.02: the
/// `ControlGetText, , ahk_id %hButton%` of a button of a GUI of the
/// script answers the text of the button.
pub(super) fn the_title_of_the_window(
    rt: &mut Runtime<'_>,
    wanted: &crate::desktop::TheWindowWanted,
    line: u32,
) -> Result<String, RuntimeError> {
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    match the_windows_of_the_listing(rt, &windows, wanted)
        .into_iter()
        .next()
    {
        Some(window) => {
            let criteria = crate::desktop::criteria::WindowCriteria::parse(&wanted.title);
            if criteria.id.is_some() {
                return Ok(format!("ahk_id {}", window.id));
            }
            Ok(window.title)
        }
        None => Err(no_window(line)),
    }
}


/// `WinGetText(WinTitle)`: the text of every control of the window.
///
/// Measured on the binary of v2.0.19: a window with a label and an edit
/// answers the two texts, one after the other, **each followed by a line break**, and a
/// window that is not there answers *"Target window not found."*
///
/// **The window of the script is the one that the tree made**, and the text
/// of it is the text of the controls that the script made. A window of
/// another program is a window of the machine, and the desktop reads the
/// texts of the child windows of it. Measured on the binary of the v2.0.33:
/// the `WinGetText` of a window of another program answers the texts of its
/// child windows, and the call that names no window asks about the window
/// that the script found last.
pub(crate) fn win_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    if the_script_owns_the_window(rt, &target, line)? {
        the_window_of_the_script(rt, &target, line)?;
        return rt
            .desktop()
            .gui_all_text()
            .map(Value::text)
            .map_err(|reason| desktop_failure(reason, line));
    }
    let id = the_identifier_of_the_window_the_call_names(rt, values, line)?;
    match rt
        .desktop()
        .window_text(&id)
        .map_err(|reason| desktop_failure(reason, line))?
    {
        Some(text) => Ok(Value::Text(text.into())),
        None => Err(no_window(line)),
    }
}

/// `WinGetControls(WinTitle)`: the `ClassNN` of every control of the script's window.
///
/// Measured on the binary of v2.0.19: a window with a label, an edit and a
/// button answers three items, `Static1`, `Edit1` and `Button1`, and a window that is not
/// there answers *"Target window not found."*
pub(crate) fn win_get_controls(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    // **The window of the script is the one that the tree made**, and the
    // controls of it are the ones of the tree. A window of another program
    // is a window of the machine, and the desktop enumerates the controls
    // of it by the identifier of it. Measured on the binary of the v2.0.33:
    // the `WinGetControls` of a window of another program answers the
    // controls of it, and the call that names no window asks about the
    // window that the script found last.
    let joined = if the_script_owns_the_window(rt, &target, line)? {
        the_window_of_the_script(rt, &target, line)?;
        rt.desktop()
            .gui_controls()
            .map_err(|reason| desktop_failure(reason, line))?
    } else {
        let id = the_identifier_of_the_window_the_call_names(rt, values, line)?;
        match rt
            .desktop()
            .window_controls(&id, false)
            .map_err(|reason| desktop_failure(reason, line))?
        {
            Some(joined) => joined,
            None => return Err(no_window(line)),
        }
    };
    let answers: Vec<Value> = if joined.is_empty() {
        Vec::new()
    } else {
        joined
            .split('\n')
            .map(|name| Value::Text(name.to_string().into()))
            .collect()
    };
    // The answer of v2 is an array, and this is how `StrSplit` makes one.
    match crate::classes::construct("array", &answers, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(answers)),
    }
}

/// `WinGetControlsHwnd(WinTitle)`: the handle of every control of the script's window.
///
/// Measured on the binary of v2.0.19: it answers as many Integers as the
/// window has controls. No channel of its own is needed: the names come from
/// `WinGetControls` and the number of a name from the lookup of round 164.
pub(crate) fn win_get_controls_hwnd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // A window given by its handle is a window of another program: the
    // machine enumerates its controls, and the answer is their handles.
    if let Some(Value::Int(hwnd)) = values.first() {
        let hwnds = rt
            .desktop()
            .control_hwnds_of(*hwnd)
            .map_err(|reason| desktop_failure(reason, line))?;
        let answers: Vec<Value> = hwnds.into_iter().map(Value::Int).collect();
        return match crate::classes::construct("array", &answers, rt, line) {
            Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
            None => Ok(Value::List(answers)),
        };
    }
    let target = text_of(rt, values, 0);
    // The window of the script is the one that the tree made, and the
    // controls of it are the ones of the tree. A window of another program
    // is a window of the machine, and the desktop enumerates the controls of
    // it by the identifier of it.
    let mut answers: Vec<Value> = Vec::new();
    if the_script_owns_the_window(rt, &target, line)? {
        the_window_of_the_script(rt, &target, line)?;
        let joined = rt
            .desktop()
            .gui_controls()
            .map_err(|reason| desktop_failure(reason, line))?;
        if !joined.is_empty() {
            for name in joined.split('\n') {
                let number = rt
                    .desktop()
                    .gui_number_named(name)
                    .map_err(|reason| desktop_failure(reason, line))?;
                let value = match rt.desktop().gui_handle(number as u64) {
                    Ok(hwnd) if hwnd != 0 => hwnd,
                    _ => number,
                };
                answers.push(Value::Int(value));
            }
        }
    } else {
        let id = the_identifier_of_the_window_the_call_names(rt, values, line)?;
        let joined = match rt
            .desktop()
            .window_controls(&id, true)
            .map_err(|reason| desktop_failure(reason, line))?
        {
            Some(joined) => joined,
            None => return Err(no_window(line)),
        };
        for item in joined.split('\n') {
            // The handles of the machine come as the "0x" and the number in
            // the hexadecimal, and the answer of the v2 is a number.
            let text = item.trim();
            let number = i64::from_str_radix(text.trim_start_matches("0x"), 16).unwrap_or(0);
            answers.push(Value::Int(number));
        }
    }
    match crate::classes::construct("array", &answers, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(answers)),
    }
}

/// `Edit()`: open the script of the run in the editor of the machine.
///
/// Measured on the binary of v2.0.33: the name takes no
/// parameter, and it opens the file of the script with the program that
/// the machine opens a file of that kind with.
///
/// The script of this runtime comes from the standard input unless the
/// host gave a file, and a script that comes from there has no file for an
/// editor to open: the name refuses with the reason of that fact.
pub(crate) fn edit(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(path) = rt.script_path().map(str::to_string) else {
        return Err(RuntimeError {
            message: "the script of this runtime is read from the standard input, so it has no file for an editor to open".to_string(),
            line,
        });
    };
    rt.desktop()
        .edit_with_the_default_editor(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `Edit(Filename?)` of the v2.1: the optional file is opened with the
/// program the machine uses for it. With no file the script of the run is
/// opened, the way the v2 does it. The name is passed to the desktop, whose
/// editor-open facility is the observable part of the call.
pub(crate) fn v21_edit(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = match values.first() {
        Some(value) => value.to_text_in(rt),
        None => {
            let Some(script) = rt.script_path() else {
                return Err(RuntimeError {
                    message: "the script of this runtime is read from the standard input, so it has no file for an editor to open".to_string(),
                    line,
                });
            };
            script.to_string()
        }
    };
    rt.desktop()
        .edit_with_the_default_editor(&path)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `Reload()`: the script is run again.
///
/// Measured on the binary of v2.0.33: the name takes no
/// parameter, and it starts the script again in a process of its own --
/// the old instance ends, and the new one carries on.
///
/// A script that comes from the standard input has no file to run
/// again, and the v2 does nothing in that case (the source of it says
/// so: `source/script.cpp:1168`, the `Script::Reload` answers `OK` for
/// a script that came from there).
pub(crate) fn reload(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.script_path().is_none() {
        // A script that comes from the standard input has no file, and the
        // v2 does nothing when the script is asked to run again.
        return Ok(Value::Text("".into()));
    }
    // The runner is the program of the script, and it is the runner that
    // starts the new instance: the arguments of the run -- the dialect and
    // the timeout of it -- are the runner's and not the runtime's. The
    // runner reads the request of the report, starts the script again, and
    // this instance ends.
    rt.ask_for_the_script_to_run_again();
    // The old instance ends: the new one is already on its way.
    rt.exit_with(0);
    Ok(Value::Text("".into()))
}

/// `Thread(Command, Value1?, Value2?)`: the state of the thread of the run.
///
/// Measured on the binary of v2.0.33: the commands are
/// "Priority", "Interrupt" and "NoTimers", and the word is read without
/// regard to its case. Any other word refuses, and the refusal carries
/// the name of the function and the word in the `Extra`.
///
/// The value of "Priority" is the priority of the thread, the two of
/// "Interrupt" are the milliseconds and the lines of the window of the
/// interruption, and the one of "NoTimers" says whether the timers may
/// run -- the double negative of the v2: "NoTimers" is zero when the
/// timers may run.
///
/// A value that is not there leaves the setting as it was.
///
/// The window of the interruption is the window of the threads that start
/// later: `Thread "Interrupt", 400` is the window of the threads that
/// start after it, and not the window of the thread that sets it.
/// Measured on the binary of v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// SetTimer(LongBody, 50)
/// Thread("Interrupt", 400)
/// SetTimer(ShortBody, 10)
/// Sleep(800)
/// ```
///
/// - the timer interrupts the thread that is busy fifteen milliseconds
///   after it started, and the duration of the window does not change
///   that: the same is measured with 0, 400 and 2000 as the duration;
/// - the timers of the script run during a wait with and without a
///   window;
/// - a line count of zero is the one that the official carries: the
///   timer that is due runs at its due time, and before the timer that
///   is not due yet.
///
/// The v1 is the other way round: the `Thread, Interrupt` of the v1 is
/// the window of the current thread, and the timers of the script wait
/// for it. Measured on the binary of v1.1.37.02.
pub(crate) fn thread_command(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let command = text_of(rt, values, 0);
    let mut state = rt.the_thread_state();
    match command.to_ascii_lowercase().as_str() {
        "priority" => {
            if let Some(value) = values.get(1).and_then(|value| value.to_number()) {
                state.priority = value as i64;
            }
        }
        "interrupt" => {
            let ms = values.get(1).and_then(|value| value.to_number());
            let lines = values.get(2).and_then(|value| value.to_number());
            if rt
                .dialect()
                .policy()
                .runtime
                .thread_interrupt_mutates_current_thread
            {
                // The v1: the window is the window of the current thread.
                if let Some(value) = ms {
                    state.uninterruptible_ms = value as i64;
                }
                if let Some(value) = lines {
                    state.uninterruptible_lines = value as i64;
                }
            } else {
                // The v2: the window is the window of the threads that
                // start later, and it is of the whole script: the thread
                // that writes it is not changed by it.
                //
                // Measured on the binary of AutoHotkey v2.0.33 (the headless
                // build): the timers of the script run during a wait, with
                // and without the window.
                let mut window_ms = rt.the_window_of_the_interruption_ms();
                let mut window_lines = rt.the_window_of_the_interruption_lines();
                if let Some(value) = ms {
                    window_ms = value as i64;
                }
                if let Some(value) = lines {
                    window_lines = value as i64;
                }
                rt.set_the_window_of_the_interruption(window_ms, window_lines);
            }
        }
        "notimers" => {
            if let Some(value) = values.get(1).and_then(|value| value.to_number()) {
                // The double negative of the v2: the timers may run when
                // the number of "NoTimers" is zero.
                state.allow_timers = value == 0.0;
            }
        }
        _ => {
            return Err(RuntimeError {
                message: "Parameter #1 of Thread is invalid.".to_string(),
                line,
            });
        }
    }
    rt.set_the_thread_state(state);
    Ok(Value::Text("".into()))
}

/// `ToolTip(Text, X, Y)`: show a small window of text, and answer its number.
///
/// Measured on the binary of v2.0.19: showing one answers an
/// Integer, and calling `ToolTip()` with no text takes it away. The number is an
/// identity in this tree, taken from the same table `ObjPtr` uses.
pub(crate) fn tooltip(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    if text.is_empty() {
        rt.desktop()
            .tooltip_show("", 0, 0)
            .map_err(|e| desktop_failure(e, line))?;
        return Ok(Value::Text("".into()));
    }
    let x = number_of(values, 1) as i64;
    let y = number_of(values, 2) as i64;
    let number = rt
        .desktop()
        .tooltip_show(&text, x, y)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(number))
}

/// `WinMove(X, Y, Width, Height, WinTitle)`: move the script's own window.
///
/// Measured on the binary of v2.0.19: moving the window the script
/// made works and answers nothing. This machine is a Wayland compositor, which
/// places windows itself and need not honour a place a client asks for, so the
/// tree makes the call the toolkit offers and says so in the answer of `GetPos`.
///
/// A parameter that the caller left out keeps the place or the size that
/// the window has now.
///
/// Measured on the binary of v2.0.33: the `WinMove(, , 300, 200)` of a
/// window at 1867,1048 of the size of 58 by 64 leaves it at 1867,1048 and
/// gives it the size of 300 by 200, and the `WinMove(500, 400, , )` of it
/// puts it at 500,400 and leaves the size of 300 by 200.
pub(crate) fn win_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if (!values.get(4).is_none_or(|v| matches!(v, Value::Unset))
        || rt.the_last_window().is_some())
        && let Ok((_, window)) = the_target_of_a_window(rt, values, 4, line)
    {
        let lookup_title = format!("ahk_id {}", window.id);
        let geometry = rt
            .desktop()
            .window_geometry(&lookup_title, crate::settings::title_match_mode())
            .ok()
            .flatten()
            .or_else(|| {
                rt.desktop()
                    .gui_window_geometry(window.id as u64, false)
                    .ok()
                    .flatten()
            });
        let x = the_place_of(values, 0, geometry.map(|place| place.x));
        let y = the_place_of(values, 1, geometry.map(|place| place.y));
        let width = the_place_of(values, 2, geometry.map(|place| place.width));
        let height = the_place_of(values, 3, geometry.map(|place| place.height));
        if rt.desktop().move_window(&window, x, y, width, height).is_ok() {
            return Ok(Value::Text("".into()));
        }
    }
    let title = text_of(rt, values, 4);
    the_window_of_the_script(rt, &title, line)?;
    // The place and the size that the window has now: a parameter that
    // the caller left out keeps them.
    let geometry = rt
        .desktop()
        .window_geometry(&title, crate::settings::title_match_mode())
        .ok()
        .flatten();
    let x = the_place_of(values, 0, geometry.map(|place| place.x));
    let y = the_place_of(values, 1, geometry.map(|place| place.y));
    let width = the_place_of(values, 2, geometry.map(|place| place.width));
    let height = the_place_of(values, 3, geometry.map(|place| place.height));
    rt.desktop()
        .window_move(x, y, width, height)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// The place of a window that a parameter of the `WinMove` asks for.
///
/// A parameter that the caller left out keeps the place that the window
/// has now, and a window that the desktop does not know keeps the zero.
pub(super) fn the_place_of(values: &[Value], index: usize, current: Option<i64>) -> i64 {
    match values.get(index) {
        None | Some(Value::Unset) => current.unwrap_or(0),
        Some(_) => number_of(values, index) as i64,
    }
}

/// `ControlSend(Keys, Control, WinTitle)`: send plain text into a control of the
/// script's own window.
///
/// Measured on the binary of v2.0.19: `ControlSend "abc", "Edit1"`
/// leaves `abc` in the edit, and `ControlSend "a{Enter}b"` leaves `ab` in a
/// single-line edit and `a` + a line break + `b` in a multi-line one. The tree
/// carries the text path and expands the keys that have a text effect -- Enter,
/// Tab and Backspace -- into that text. Keys that move a caret, press a modifier
/// or act on the window are refused with a reason rather than faked.
pub(crate) fn control_send(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let raw = rt.interpolate(&text_of(rt, values, 0), line)?;
    if !raw.contains('{') && !raw.contains('}') {
        return control_send_text(rt, values, line, 0);
    }
    let mut text = String::new();
    for part in split_send(&raw, rt.dialect().carries_the_sleep_of_a_send()) {
        match part {
            SendPart::Text(t) | SendPart::Characters(t) => text.push_str(&t),
            SendPart::Key { name, modifiers } => {
                if !modifiers.is_empty() {
                    return Err(RuntimeError {
                        message: format!(
                            "the {name} key with a modifier has no text to put into a control"
                        ),
                        line,
                    });
                }
                match name.to_ascii_lowercase().as_str() {
                    "enter" => text.push('\n'),
                    "tab" => text.push('\t'),
                    "backspace" | "bs" => {
                        text.pop();
                    }
                    other => {
                        return Err(RuntimeError {
                            message: format!(
                                "the {other} key has no text effect on a control, and this tree will not claim it did"
                            ),
                            line,
                        });
                    }
                }
            }
            SendPart::Down(name) | SendPart::Up(name) => {
                return Err(RuntimeError {
                    message: format!("holding the {name} key down has no text effect on a control"),
                    line,
                });
            }
            SendPart::Sleep(_) => {
                return Err(RuntimeError {
                    message: "a pause in braces has no text to put into a control".into(),
                    line,
                });
            }
            SendPart::Click { .. } => {
                return Err(RuntimeError {
                    message: "a mouse click in braces has no text to put into a control".into(),
                    line,
                });
            }
        }
    }
    let mut sent = values.to_vec();
    if sent.is_empty() {
        sent.push(Value::Text(text.into()));
    } else {
        sent[0] = Value::Text(text.into());
    }
    control_send_text(rt, &sent, line, 0)
}

/// `RunAs(User, Password, Domain)`: set the user a later `Run` would use.
///
/// Measured on the binary of v2.0.19: it answers the empty text.
/// The credentials are a setting of the machine and not a call that can be proved
/// here, so the tree keeps the shape of the answer and says in a note what it did
/// not do.
pub(crate) fn run_as(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let user = text_of(rt, values, 0);
    let password = text_of(rt, values, 1);
    let domain = text_of(rt, values, 2);
    rt.desktop()
        .set_run_as(&user, &password, &domain)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `BlockInput(Mode)`: enable/disable blocking of physical keyboard and mouse
/// input (`On`/`Off`/`1`/`0`) or configure Send/Mouse block policies.
pub(crate) fn block_input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mode = text_of(rt, values, 0).trim().to_ascii_lowercase();
    match mode.as_str() {
        "" | "off" | "0" | "false" => {
            rt.desktop()
                .block_input(false)
                .map_err(|e| desktop_failure(e, line))?;
            Ok(Value::Text("".into()))
        }
        "on" | "1" | "true" => {
            rt.desktop()
                .block_input(true)
                .map_err(|e| desktop_failure(e, line))?;
            Ok(Value::Text("".into()))
        }
        "send" | "mouse" | "sendandmouse" | "default" | "mousemove" | "mousemoveoff" => {
            Ok(Value::Text("".into()))
        }
        _ => Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "BlockInput"),
            line,
        }),
    }
}

/// `OnClipboardChange(Func, AddRemove)`: register a function for a change of
/// the clipboard.
///
/// Measured on the binary of v2.0.19: a `Func` answers the empty
/// text, a String is refused, and the function is called with 1 when the script
/// itself writes `A_Clipboard`. This runtime has no watcher of ANOTHER program's
/// clipboard -- its clipboard is a read and a write -- but its own write is a
/// change it can see, so the function is called for that one.
pub(crate) fn on_clipboard_change(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let callback = rt.the_callback_with_one_argument(values.first(), "OnClipboardChange", line)?;
    // Measured on the binary of v2.0.19: a second argument of
    // zero removes the function, and one (or none) registers it. The name
    // answers the empty text either way. The function is called with 1 when
    // the script itself writes `A_Clipboard` -- the only change this runtime
    // can see, since it has no watcher of another program's clipboard.
    let remove = match values.get(1) {
        Some(value) => value.to_number().unwrap_or(1.0) <= 0.0,
        None => false,
    };
    rt.set_the_clipboard_watcher(if remove { None } else { Some(callback.name) });
    Ok(Value::Text("".into()))
}

/// `CallbackCreate(Func)`: answer a number that names the function.
///
/// Measured on the binary of v2.0.19: it answers an Integer, the
/// address of a native thunk. This tree has no native thunks, but it does have
/// the same table of identities `ObjPtr` uses, and a number from it is a value a
/// script can hold and compare.
pub(crate) fn callback_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let func = match values.first() {
        Some(value) => value.clone(),
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    if !matches!(func, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "CallbackCreate", TypeName::Object, &func),
            line,
        });
    }
    let options = values
        .get(1)
        .filter(|v| !matches!(v, Value::Unset))
        .map(|v| v.to_text_in(rt))
        .unwrap_or_default();
    let pass_addr = options.contains('&');
    // The number of parameters the caller passes; the window procedures
    // of the machine pass four (hwnd, msg, wParam, lParam).
    let param_count = match values.get(2) {
        Some(Value::Int(n)) if *n >= 0 => *n as usize,
        _ => 4,
    };
    the_callback_takes_the_parameters(param_count, line)?;
    // With `&`, the script function receives a single argument (the address of
    // the parameter list), regardless of `param_count`.
    let check_count = if pass_addr { 1 } else { param_count };
    if let Value::Object(object) = &func {
        let borrowed = object.borrow();
        if matches!(borrowed.class.as_str(), "func" | "closure")
            && let (Some(min), Some(max)) = (
                borrowed.value_of("minparams").and_then(|v| v.to_number()),
                borrowed.value_of("maxparams").and_then(|v| v.to_number()),
            )
        {
            let is_variadic = borrowed
                .value_of("isvariadic")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0)
                != 0.0;
            let count = check_count as i64;
            if count < (min as i64) || (!is_variadic && count > (max as i64)) {
                return Err(RuntimeError {
                    message: "Invalid callback function.".to_string(),
                    line,
                });
            }
        }
    }
    let address = rt
        .desktop()
        .create_callback(&func, param_count)
        .map_err(|reason| RuntimeError { message: reason, line })?;
    #[cfg(feature = "std")]
    if pass_addr {
        crate::callback::record_pass_addr(address as usize, true);
    }
    Ok(Value::Int(address as i64))
}

/// The most parameters a callback of the machine carries.
///
/// The trampoline of the pool of the callbacks carries eight arguments:
/// the machine of x64 keeps the first ones in its registers and the rest
/// on its stack, and the arm of Apple keeps eight of them in its
/// registers.
pub const THE_PARAMETERS_OF_A_CALLBACK: usize = 8;

/// The refusal of a callback that asks for more parameters than the
/// machine carries.
///
/// The trampoline of the pool carries eight arguments, and a callback of
/// more is not a callback of the machine.
pub(super) fn the_callback_takes_the_parameters(params: usize, line: u32) -> Result<(), RuntimeError> {
    if params > THE_PARAMETERS_OF_A_CALLBACK {
        return Err(RuntimeError {
            message: format!(
                "A callback takes 0 to {} parameters.",
                THE_PARAMETERS_OF_A_CALLBACK
            ),
            line,
        });
    }
    Ok(())
}

/// The items of a value that is an array.
///
/// A script writes an array as an object of the class `Array`, whose state
/// owns the items; a list is the form the runtime keeps for the rows of
/// values that are not objects. Both are read here.
pub(super) fn the_items_of_an_array(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::List(items) => Some(items.clone()),
        Value::Object(cell) => {
            let state = cell.borrow().value_of("array state")?;
            let Value::Object(state) = state else {
                return None;
            };
            match state.borrow().value_of("items")? {
                Value::List(items) => Some(items),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `CallbackCreate` of the v2.1: the third argument may be an array of
/// types, one for every parameter and the return type at the end.
///
/// Measured on the documentation of v2.1-alpha (`CallbackCreate.htm`) and on
/// `source/lib/CCallback.cpp`: the last element is the return type, the
/// earlier ones are the types of the parameters, and the number of the
/// parameters is the length of the array less one. This tree keeps the
/// types in the pool of callbacks and reads the numeric ones when the
/// machine calls the address. A numeric third argument keeps the meaning
/// it has in the v2.
pub(crate) fn v21_callback_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(func) = values.first().cloned() else {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        });
    };
    if !matches!(func, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "CallbackCreate", TypeName::Object, &func),
            line,
        });
    }
    let invalid = || RuntimeError {
        message: "Parameter #3 of CallbackCreate is invalid.".to_string(),
        line,
    };
    let options = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let pass_params_pointer = options.contains('&');
    let types = match values.get(2).and_then(the_items_of_an_array) {
        Some(items) => {
            // Upstream `source/lib/CCallback.cpp`: `&` cannot be combined with
            // a parameter type array, and the array must contain at least the
            // return type (at most 255 parameters + 1 return type).
            if pass_params_pointer || items.is_empty() || items.len() - 1 > 255 {
                return Err(invalid());
            }
            let mut names = Vec::with_capacity(items.len());
            for (idx, item) in items.iter().enumerate() {
                let is_return = idx + 1 == items.len();
                let name = match item {
                    Value::Text(name) => {
                        if !is_return || !name.eq_ignore_ascii_case("void") {
                            return Err(invalid());
                        }
                        name.to_string()
                    }
                    Value::Object(object) => {
                        let borrowed = object.borrow();
                        if borrowed.class == "structarray"
                            || (borrowed.value_of("array class").is_some()
                                && borrowed.value_of("array count").is_some())
                        {
                            // Upstream `CCallback.cpp`: an array type is valid
                            // for parameters (decays to pointer), invalid as return.
                            if is_return {
                                return Err(invalid());
                            }
                            let elem = borrowed
                                .value_of("array class")
                                .map(|v| v.to_text_in(rt))
                                .unwrap_or_default();
                            if elem.is_empty() {
                                return Err(invalid());
                            }
                            format!("{elem}.ptr")
                        } else {
                            match borrowed.value_of(crate::runtime::CLASS_NAME) {
                                Some(Value::Text(name)) => name.to_string(),
                                _ => borrowed.class.clone(),
                            }
                        }
                    }
                    _ => return Err(invalid()),
                };
                if name.is_empty() {
                    return Err(invalid());
                }
                names.push(name);
            }
            Some(names)
        }
        _ => None,
    };
    let param_count = if pass_params_pointer {
        // The `&` form is one address: the callback takes the address of
        // the parameters of the machine, and not the parameters.
        1
    } else {
        match &types {
            Some(names) => match names.len().checked_sub(1) {
                Some(count) => count,
                None => return Err(invalid()),
            },
            None => match values.get(2) {
                Some(Value::Int(n)) if *n >= 0 => *n as usize,
                _ => 4,
            },
        }
    };
    the_callback_takes_the_parameters(param_count, line)?;
    if let Value::Object(object) = &func {
        let borrowed = object.borrow();
        if matches!(borrowed.class.as_str(), "func" | "closure")
            && let (Some(min), Some(max)) = (
                borrowed.value_of("minparams").and_then(|v| v.to_number()),
                borrowed.value_of("maxparams").and_then(|v| v.to_number()),
            )
        {
            let is_variadic = borrowed
                .value_of("isvariadic")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0)
                != 0.0;
            let count = param_count as i64;
            if count < (min as i64) || (!is_variadic && count > (max as i64)) {
                return Err(RuntimeError {
                    message: "Invalid callback function.".to_string(),
                    line,
                });
            }
        }
    }
    let address = rt
        .desktop()
        .create_callback(&func, param_count)
        .map_err(|reason| RuntimeError { message: reason, line })?;
    #[cfg(feature = "std")]
    if let Some(names) = &types {
        crate::callback::record_types(address as usize, names.clone());
    }
    Ok(Value::Int(address as i64))
}

/// `Shutdown(Flag)`: **refused, with a reason of its own.**
///
/// Logging off, rebooting or powering down the machine is not a question a
/// script runner answers; the reference was not executed for this reason.
/// `Shutdown`: end the session of the machine.
///
/// Measured on the binary of v2.0.19: a whole number -- even
/// one that names no real operation, like 99 -- answers the empty text, and
/// a text where a number is wanted throws "Parameter #1 of Shutdown requires
/// a Number, but received a String.". The number is answered the same way
/// here, and the session of the machine is deliberately left alone: the
/// runner does not end the session it runs in, because a script that asks
/// for it would take the whole desktop down with it. The shape of the call
/// is the contract, not the side effect.
pub(crate) fn shutdown(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let flags = number_argument(values, 0, line, "Shutdown")? as i64;
    rt.desktop()
        .shutdown(flags)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `FileGetVersion`: the version of a program of Windows.
///
/// Measured on the binary of v2.0.19: the shape is
/// `FileGetVersion FileName`; a program of Windows answers the version as
/// four numbers and a point between them -- "10.0.26100.9818" for the
/// notepad of that day -- a file that is not there throws "(2) The system
/// cannot find the file specified.", and a file that has no section of
/// resources throws "(1812) The specified image file did not contain a
/// resource section.".
///
/// The file is read as a program of Windows wherever it is: a program of
/// Windows may be read on any platform, and the version of it is a
/// resource of the file and not a thing of the machine that runs it.
pub(crate) fn file_get_version(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(path) = values.first() else {
        return Err(RuntimeError {
            message: "Parameter #1 of FileGetVersion must not be omitted in this case.".to_string(),
            line,
        });
    };
    let path = path.to_text_in(rt);
    let bytes = rt
        .desktop()
        .read_the_bytes_of_a_file(&path)
        .map_err(|reason| desktop_failure(reason, line))?;
    match crate::version::the_version_of(&bytes) {
        Some(version) => Ok(Value::Text(version.into())),
        // The file is there and it is not a program that carries a version.
        None => Err(RuntimeError {
            message: "(1812) The specified image file did not contain a resource section."
                .to_string(),
            line,
        }),
    }
}

/// `ControlGetPos(&X, &Y, &W, &H, Control, WinTitle)`: the place and size of a
/// control of the script's own window, relative to its client area.
///
/// Measured on the binary of v2.0.19: with four VarRef outputs it
/// answers the four numbers (e.g. `[10,6,31,21]` for an Edit), and the answer
/// of the command is the empty text. **An earlier note said the reference hangs
/// on this name** -- that was a call with plain strings in place of the VarRefs,
/// not the name itself. This tree reports the real allocation of the control in
/// its GTK box, which is the client-area rectangle v2 describes; the numbers
/// differ from Windows because the toolkit and the margins differ, but they are
/// this window's true places and not an invention.
pub(crate) fn control_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    for index in 0..4 {
        let Some(value) = values.get(index) else {
            continue;
        };
        if matches!(value, Value::Unset) {
            continue;
        }
        if !matches!(value, Value::Reference(_)) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    index + 1,
                    "ControlGetPos",
                    "a VarRef",
                    value,
                ),
                line,
            });
        }
    }
    let has_external_title = values
        .get(5)
        .is_some_and(|v| !matches!(v, Value::Unset | Value::Skipped) && !v.to_text_in(rt).is_empty());
    if has_external_title || !rt.desktop().gui_is_open() {
        let (control, title) = resolve_control_and_title(rt, values, 4, 5, line)?;
        match rt
            .desktop()
            .control_text(&control, &title)
            .map_err(|e| desktop_failure(e, line))?
        {
            crate::desktop::ControlAnswer::NoSuchWindow => {
                return Err(RuntimeError {
                    message: TARGET_WINDOW.into(),
                    line,
                });
            }
            crate::desktop::ControlAnswer::NoSuchControl => {
                return Err(RuntimeError {
                    message: TARGET_CONTROL.into(),
                    line,
                });
            }
            crate::desktop::ControlAnswer::Found(_) => {}
        }
    }
    let number = the_number_of_a_combo(rt, values, 4, line)?;
    let (x, y, width, height) = rt
        .desktop()
        .gui_control_pos(number)
        .map_err(|e| desktop_failure(e, line))?;
    let places = [x, y, width, height];
    for (index, place) in places.iter().enumerate() {
        if let Some(value) = values.get(index)
            && matches!(value, Value::Reference(_)) {
                rt.write_reference(value, Value::Int(*place));
            }
    }
    Ok(Value::Text("".into()))
}

/// `OnMessage`: register a handler for the messages of a number.
///
/// Measured on the binary of v2.0.19: the shape is
/// `OnMessage MsgNumber, Callback, MaxThreads` -- the callback is **required**
/// and a call with one parameter is refused at the load -- and the call
/// answers the empty text. A message number that is not a number throws
/// "Parameter #1 of OnMessage requires a Number, but received a String.".
///
/// The messages are the ones of a window procedure, and a script is not
/// one: the handler of the reference fires for the messages of the windows
/// of other programs. This runtime keeps the registry of the handlers, and
/// the drain of the events answers a `message:<number>` event of the helper
/// with the handler that is registered for it.
pub(crate) fn on_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_argument(values, 0, line, "OnMessage")? as i64;
    // The v2-H of the fork takes the window after the message:
    // `OnMessage(Msg, HWND, Fn, MaxThreads)`. The second parameter is a
    // number there, where the v2 takes the function.
    if rt.dialect().the_message_handler_takes_a_window()
        && values.len() >= 3
        && matches!(values.get(1), Some(Value::Int(_)) | Some(Value::Float(_)))
    {
        let hwnd = number_argument(values, 1, line, "OnMessage")? as i64;
        let callback = values.get(2);
        let max_threads = values.get(3).and_then(|value| value.to_number());
        // The page: omitting `Fn` with `MaxThreads` of zero deletes all for
        // the pair; providing `Fn` with `MaxThreads` of zero deletes only `Fn`.
        let add_remove = max_threads.map(|n| n as i64).unwrap_or(1);
        if add_remove == 0 {
            if let Some(cb @ Value::Object(_)) = callback {
                rt.remember_a_message_handler_of_a_window_with_order(number, hwnd, cb.clone(), 0);
            } else {
                rt.forget_the_message_handlers_of_a_window(number, hwnd);
            }
            return Ok(Value::Text("".into()));
        }
        let Some(callback) = callback else {
            return Err(RuntimeError {
                message: "Parameter #3 of OnMessage must not be omitted in this case."
                    .to_string(),
                line,
            });
        };
        if !matches!(callback, Value::Object(_)) {
            return Err(RuntimeError {
                message: crate::runtime::requires(3, "OnMessage", TypeName::Object, callback),
                line,
            });
        }
        rt.remember_a_message_handler_of_a_window_with_order(
            number,
            hwnd,
            callback.clone(),
            add_remove,
        );
        rt.the_script_asked_to_stay(true);
        let _ = rt.desktop().watch_a_message(number);
        return Ok(Value::Text("".into()));
    }
    let Some(callback) = values.get(1) else {
        return Err(RuntimeError {
            message: "Parameter #2 of OnMessage must not be omitted in this case.".to_string(),
            line,
        });
    };
    if !matches!(callback, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(2, "OnMessage", TypeName::Object, callback),
            line,
        });
    }
    let add_remove = values
        .get(2)
        .and_then(|value| value.to_number())
        .map(|n| n as i64)
        .unwrap_or(1);
    // `MaxThreads` of zero takes only this callback away; `-1` prepends before
    // existing handlers; `> 0` appends after existing handlers.
    if add_remove == 0 {
        rt.forget_a_specific_message_handler(number, callback);
        return Ok(Value::Text("".into()));
    }
    rt.remember_a_message_handler_with_order(number, callback.clone(), add_remove);
    // A message monitor keeps the script alive after its statements end,
    // the way the original AutoHotkey does.
    rt.the_script_asked_to_stay(true);
    // The window of the script watches the message: when it arrives,
    // the desktop queues it and the runtime calls the handler between
    // the statements. A desktop that cannot watch says so, and the
    // handler is kept anyway.
    let _ = rt.desktop().watch_a_message(number);
    Ok(Value::Text("".into()))
}

/// `PostMessage` and `SendMessage`: send a message to the window of a number.
///
/// Measured on the binary of v2.0.19: the first parameter is
/// the **number** of a window -- a text throws "Parameter #1 of PostMessage
/// requires a Number, but received a String." -- and every number throws
/// "Target window not found.", the window of the script included: the
/// messages go to the windows of other programs, and this runtime has no
/// window procedure to receive them.
/// Extract a numeric `wParam` or `lParam` value for `PostMessage`/`SendMessage`,
/// accepting `Buffer` objects and any object carrying a numeric `Ptr` property.
pub(super) fn the_message_param(rt: &mut Runtime<'_>, value: Option<&Value>, line: u32) -> i64 {
    match value {
        Some(Value::Int(n)) => *n,
        Some(Value::Float(n)) => *n as i64,
        Some(v @ Value::Object(_)) => {
            if let Some(Ok(ptr)) = crate::classes::buffer::property("ptr", v, rt, line)
                && let Some(n) = ptr.to_number()
            {
                return n as i64;
            }
            if let Some(ptr) =
                crate::classes::object_get_slot(v, "ptr").and_then(|p| p.to_number())
            {
                return ptr as i64;
            }
            v.to_number().unwrap_or(0.0) as i64
        }
        Some(v) => v.to_number().unwrap_or(0.0) as i64,
        None => 0,
    }
}

/// Extract a numeric `Hwnd` from a `Gui`, `Gui.Control`, or object with a numeric `Hwnd` slot.
pub(super) fn the_object_hwnd(value: &Value) -> Option<i64> {
    if !matches!(value, Value::Object(_)) {
        return None;
    }
    crate::classes::object_get_slot(value, "hwnd")
        .and_then(|h| h.to_number())
        .map(|h| h as i64)
        .filter(|&h| h != 0)
}

pub(crate) fn post_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let message = number_argument(values, 0, line, "PostMessage")? as i64;
    let wparam = the_message_param(rt, values.get(1), line);
    let lparam = the_message_param(rt, values.get(2), line);
    let window = the_hwnd_of_the_message_target(rt, values.get(3), values.get(4), line)?;
    rt.desktop()
        .post_a_message(window, message, wparam, lparam)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Text("".into()))
}

/// The window a `PostMessage` or a `SendMessage` goes to.
///
/// The signature in v2 is `(Msg, wParam, lParam, Control, WinTitle, ...)`:
/// - `Control` may be an integer HWND, a `Gui`/`Gui.Control` object (with `.Hwnd`),
///   an `"ahk_id <hwnd>"` string, a ClassNN string (when `WinTitle` is also given),
///   or a window title string (when `WinTitle` is omitted).
/// - When `Control` is omitted/empty, `WinTitle` is resolved the same way; when both
///   are empty, the target defaults to the script's own window (`A_ScriptHwnd`).
pub(super) fn the_hwnd_of_the_message_target(
    rt: &mut Runtime<'_>,
    control: Option<&Value>,
    win_title: Option<&Value>,
    line: u32,
) -> Result<i64, RuntimeError> {
    let is_omitted = |v: Option<&Value>| match v {
        None | Some(Value::Unset) => true,
        Some(Value::Text(t)) => t.trim().is_empty(),
        _ => false,
    };
    let resolve_single = |rt: &mut Runtime<'_>, val: Option<&Value>| -> Result<Option<i64>, RuntimeError> {
        match val {
            Some(Value::Int(number)) => return Ok(Some(*number)),
            Some(Value::Float(number)) => return Ok(Some(*number as i64)),
            Some(v) => {
                if let Some(hwnd) = the_object_hwnd(v) {
                    return Ok(Some(hwnd));
                }
            }
            None => return Ok(None),
        }
        let text = val.map(|v| v.to_text_in(rt)).unwrap_or_default();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        if let Some(rest) = trimmed.strip_prefix("ahk_id ") {
            let rest = rest.trim();
            let number = if let Some(hex) =
                rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
            {
                i64::from_str_radix(hex, 16).ok()
            } else {
                rest.parse::<i64>().ok()
            };
            if let Some(number) = number {
                return Ok(Some(number));
            }
        }
        let windows = rt.desktop().windows().map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
        let mode = crate::settings::title_match_mode();
        for window in windows {
            if mode.matches(&window.title, trimmed).unwrap_or(false) {
                return Ok(Some(window.id));
            }
        }
        Ok(None)
    };

    // If `Control` is present and `WinTitle` is also present, `Control` may be a ClassNN
    // (such as `'Button1'`) targeting a control of the script's GUI or `WinTitle`.
    if !is_omitted(control)
        && !is_omitted(win_title)
        && let Some(v) = control
    {
        match v {
            Value::Int(n) => return Ok(*n),
            Value::Float(n) => return Ok(*n as i64),
            _ => {
                if let Some(hwnd) = the_object_hwnd(v) {
                    return Ok(hwnd);
                }
            }
        }
        let classnn = v.to_text_in(rt);
        let trimmed = classnn.trim();
        if let Ok(number) = rt.desktop().gui_number_named(trimmed) {
            if let Ok(hwnd) = rt.desktop().gui_handle(number as u64)
                && hwnd != 0
            {
                return Ok(hwnd);
            }
            return Ok(number);
        }
    }

    if !is_omitted(control) {
        if let Some(hwnd) = resolve_single(rt, control)? {
            return Ok(hwnd);
        }
        return Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        });
    }
    if !is_omitted(win_title) {
        if let Some(hwnd) = resolve_single(rt, win_title)? {
            return Ok(hwnd);
        }
        return Err(RuntimeError {
            message: "Target window not found.".to_string(),
            line,
        });
    }
    rt.desktop().script_window().map_err(|reason| RuntimeError {
        message: reason,
        line,
    })
}

/// `SendMessage`: the same as `PostMessage`, and the answer is the same.
pub(crate) fn send_message(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let message = number_argument(values, 0, line, "SendMessage")? as i64;
    let wparam = the_message_param(rt, values.get(1), line);
    let lparam = the_message_param(rt, values.get(2), line);
    let window = the_hwnd_of_the_message_target(rt, values.get(3), values.get(4), line)?;
    let result = {
        #[cfg(feature = "std")]
        let _guard = crate::callback::guard_current(rt);
        rt.desktop()
            .send_a_message(window, message, wparam, lparam)
    };
    let answer = result.map_err(|reason| RuntimeError {
        message: reason,
        line,
    })?;
    Ok(Value::Int(answer))
}

/// `WinSetRegion`: the shape of a window, cut out of it.
///
/// Measured on the binary of v2.0.19: every target throws
/// "Target window not found." -- the window of the script included -- because
/// a region is a shape of Windows that this platform's windows do not have.
pub(crate) fn win_set_region(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (_wanted, window) = the_target_of_a_window(rt, values, 1, line)?;
    let options = text_of(rt, values, 0);
    let Some(region) = crate::core_ops::gui_options::parse_window_region(&options) else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "WinSetRegion"),
            line,
        });
    };
    rt.desktop()
        .set_window_region(&window, &region)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// What became of the traversal of a window group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TheWalk {
    /// A window was activated: the identifier of it.
    TheWindow(i64),
    /// No window is there to activate.
    NoWindow,
    /// The script did not add the group, or added no specification to it.
    ///
    /// Measured on the binaries of v1.1.37.02 and of v2.0.33: the
    /// `GroupActivate` of such a group is not a failure -- the v1 leaves the
    /// `ErrorLevel` at zero and runs no label, and the v2 answers zero.
    NoSpecification,
}

/// `GroupAdd(GroupName, WinTitle, WinText, ExcludeTitle, ExcludeText)`: add a
/// window specification to a group, creating the group if necessary.
///
/// Measured on the binaries of v1.1.37.02 and of v2.0.33
/// (`scripts/v1-probes/probe-wingroup.ahk`): the answer is the empty text,
/// and the group keeps the **specification** and not a window -- a
/// `GroupAdd` whose window is not there yet finds it when it comes. An
/// empty name is the failure "Blank group name." of the v2; the v1 refuses
/// the empty name when the script loads.
///
/// The same four parts twice is one entry, and a specification that names
/// nothing is every window of the machine but the desktop of it (the
/// `WindowSpec` says how).
pub(crate) fn group_add(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let group = text_of(rt, values, 0);
    if group.is_empty() {
        return Err(RuntimeError {
            message: "Blank group name.".to_string(),
            line,
        });
    }
    // Measured on the binary of v2.0.33: the name of a group is a name of
    // a variable of the v2 -- the letters (the accented ones too), the
    // digits and the `_` -- and every other character is refused with "The
    // following group name contains an illegal character:" and the name
    // between quotes on the next line. The `#`, the `$` and the `@` are
    // refused here and accepted by the v1.
    if !group.chars().all(|letter| letter.is_alphanumeric() || letter == '_') {
        return Err(RuntimeError {
            message: format!(
                "The following group name contains an illegal character:\n\"{group}\""
            ),
            line,
        });
    }
    let spec = crate::desktop::WindowSpec {
        title: text_of(rt, values, 1),
        text: text_of(rt, values, 2),
        exclude_title: text_of(rt, values, 3),
        exclude_text: text_of(rt, values, 4),
    };
    rt.add_a_window_spec(&group, spec, None);
    Ok(Value::Text("".into()))
}

/// The pause that follows a command that acts on a window of the machine.
pub(super) fn the_pause_after_a_window_command(rt: &mut Runtime<'_>) {
    let delay = crate::settings::the_win_delay();
    if delay > 0 {
        rt.sleep_ms(delay as u64);
    }
}

/// Whether the window is the desktop of the machine: the official leaves it
/// out of the traversal of the windows that are not in a group, with the
/// windows that are always on top (source `WinGroup.cpp` of the v1.1.37.02,
/// `EnumParentFindAnyExcept`). The listing does not say which windows are
/// always on top, and the desktop is known by its class.
pub(super) fn the_window_is_the_desktop(window: &crate::desktop::WindowInfo) -> bool {
    window.class.eq_ignore_ascii_case("Progman") || window.class.eq_ignore_ascii_case("WorkerW")
}

/// The window of the traversal that comes next.
///
/// `the_first_one` is the top one of the windows that were not visited; the
/// default is the bottom one -- the oldest. Measured on the page of the
/// `GroupActivate` of the v1: "the command activates the oldest window in
/// the series", and the `R` "the newest window".
pub(super) fn the_next_of_the_walk(
    candidates: &[crate::desktop::WindowInfo],
    the_first_one: bool,
    visited: &[i64],
) -> Option<crate::desktop::WindowInfo> {
    let mut the_last_one = None;
    for window in candidates
        .iter()
        .filter(|window| !visited.contains(&window.id))
    {
        if the_first_one {
            return Some(window.clone());
        }
        the_last_one = Some(window.clone());
    }
    the_last_one
}

/// Put the identifier at the end of the visited ones, when it is not there.
pub(super) fn the_window_is_marked_visited(visited: &mut Vec<i64>, id: i64) {
    if !visited.contains(&id) {
        visited.push(id);
    }
}

/// Walk the machine through a window group: activate the next window of
/// the group (`GroupActivate`), or the next window that is not in it
/// (`GroupDeactivate`).
///
/// The rule is the one of the source of the v1.1.37.02
/// (`WinGroup::Activate` and `WinGroup::Deactivate` of `WinGroup.cpp`),
/// measured on that binary (`scripts/v1-probes/probe-wingroup.ahk`) and on
/// the v2.0.33:
///
/// - a member of the group that has the focus is visited, and the next one
///   is the oldest that was not visited yet; when every one was, the list
///   of the visited starts over;
/// - with no member in front, the default is still the oldest one, and the
///   `R` is the newest;
/// - **the resumption is decided before the window in front is marked
///   visited**: when the only member of the group is the window that has
///   the focus, nothing is found and nothing is resumed -- measured on the
///   binary of v2.0.33, the `GroupActivate` answers zero there;
/// - `GroupDeactivate` starts its list over when a member of the group has
///   the focus, and when it ran out of windows it starts over from the
///   oldest; it activates no window and says nothing when none is there.
///
/// The list of the visited is kept through the groups, and it starts over
/// when the script comes to the group from another one.
pub(super) fn the_group_is_walked(
    rt: &mut Runtime<'_>,
    name: &str,
    newest_first: bool,
    through_the_members: bool,
    line: u32,
) -> Result<TheWalk, RuntimeError> {
    let Some(mut group) = rt.the_window_group(name).cloned() else {
        return Ok(TheWalk::NoSpecification);
    };
    if group.specs.is_empty() {
        return Ok(TheWalk::NoSpecification);
    }
    // The traversal starts over when the script comes to the group from
    // another one.
    if rt
        .the_last_group_used()
        .is_none_or(|last| !last.eq_ignore_ascii_case(name))
    {
        group.visited.clear();
    }
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    let members = the_members_of_the_group(rt, &windows, &group);
    let active = windows.iter().find(|window| window.active).cloned();
    let the_active_is_a_member = |windows: &[crate::desktop::WindowInfo]| {
        windows.iter().any(|window| {
            window.active && members.iter().any(|member| member.id == window.id)
        })
    };
    let mut visited = group.visited.clone();

    let found = if through_the_members {
        if members.is_empty() {
            rt.the_group_is_walked_through(&group);
            return Ok(TheWalk::NoWindow);
        }
        let first_one = newest_first && !the_active_is_a_member(&windows);
        // The resumption is decided before the window in front is visited.
        let resume = !visited.is_empty();
        if let Some(window) = active
            .as_ref()
            .filter(|_| the_active_is_a_member(&windows))
        {
            the_window_is_marked_visited(&mut visited, window.id);
        }
        let mut found = the_next_of_the_walk(&members, first_one, &visited);
        if found.is_none() && resume {
            // Every one was visited: the list starts over.
            visited.clear();
            found = the_next_of_the_walk(&members, first_one, &visited);
        }
        found
    } else {
        // A member of the group that has the focus starts the list over.
        if the_active_is_a_member(&windows) {
            visited.clear();
        }
        let others: Vec<crate::desktop::WindowInfo> = windows
            .iter()
            .filter(|window| !members.iter().any(|member| member.id == window.id))
            .filter(|window| !the_window_is_the_desktop(window))
            .cloned()
            .collect();
        let mut found = the_next_of_the_walk(&others, newest_first && visited.is_empty(), &visited);
        if found.is_none() && !visited.is_empty() {
            // It ran out of windows: the list starts over from the oldest.
            let wrap_around = visited.len() > 1;
            visited.clear();
            if wrap_around {
                if let Some(window) = &active {
                    the_window_is_marked_visited(&mut visited, window.id);
                }
                if the_active_is_a_member(&windows) {
                    visited.clear();
                }
            }
            found = the_next_of_the_walk(&others, false, &visited);
        }
        found
    };
    group.visited = visited;
    rt.the_group_is_walked_through(&group);
    let Some(window) = found else {
        return Ok(TheWalk::NoWindow);
    };
    // The window is the answer even when the machine does not bring it to
    // the front: the source of the v2.0.33 (`WinGroup::Activate`) gives the
    // answer of `SetForegroundWindowEx` to nobody and answers the window.
    let _ = rt.desktop().activate_window(&window);
    the_window_is_marked_visited(&mut group.visited, window.id);
    group.the_last_walk_was_a_deactivation = !through_the_members;
    rt.the_group_is_walked_through(&group);
    the_pause_after_a_window_command(rt);
    Ok(TheWalk::TheWindow(window.id))
}

/// The traversal of a group for the `GroupActivate` of the v1, which asks
/// the three answers apart: the window, no window, and no specification.
pub(crate) fn the_group_is_activated(
    rt: &mut Runtime<'_>,
    name: &str,
    newest_first: bool,
    line: u32,
) -> Result<TheWalk, RuntimeError> {
    the_group_is_walked(rt, name, newest_first, true, line)
}

/// `GroupActivate(GroupName, Mode)`: activate the next window of the group.
///
/// Measured on the binaries of v1.1.37.02 and of v2.0.19: the answer is
/// the identifier of the window that was activated, and zero when no window
/// was. The v1 writes the `ErrorLevel` instead -- one when no window was
/// found and zero otherwise -- and runs the label of the group when no
/// window was found (`v1::commands::group_activate`).
pub(crate) fn group_activate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let newest_first = text_of(rt, values, 1).eq_ignore_ascii_case("R");
    Ok(Value::Int(
        match the_group_is_walked(rt, &text_of(rt, values, 0), newest_first, true, line)? {
            TheWalk::TheWindow(id) => id,
            _ => 0,
        },
    ))
}

/// `GroupDeactivate(GroupName, Mode)`: activate the next window that is
/// not in the group.
///
/// Measured on the binaries of v1.1.37.02 and of v2.0.19: the answer is
/// the empty text.
pub(crate) fn group_deactivate(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let newest_first = text_of(rt, values, 1).eq_ignore_ascii_case("R");
    the_group_is_walked(rt, &text_of(rt, values, 0), newest_first, false, line)?;
    Ok(Value::Text("".into()))
}

/// Close a window of the machine.
pub(super) fn the_window_is_closed(
    rt: &mut Runtime<'_>,
    window: &crate::desktop::WindowInfo,
    line: u32,
) -> Result<(), RuntimeError> {
    rt.desktop()
        .set_window_state(window, "close")
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(())
}

/// `GroupClose(GroupName, Mode)`.
///
/// Measured on the binaries of v1.1.37.02 and of v2.0.19: the answer is
/// the empty text. The rule is the one of the page of the `GroupClose` of
/// the v1 and of the source of it (`WinGroup::CloseAndGoToNext`), measured
/// on that binary (`scripts/v1-probes/probe-wingroup.ahk`):
///
/// - the `A` closes every window of the group -- "the same effect as
///   `WinClose ahk_group GroupName`";
/// - otherwise the active window is closed only when it is on the side of
///   the last walk: a member of the group after `GroupActivate` (or when
///   the script did nothing with the group yet), and a window that is not
///   a member after `GroupDeactivate`;
/// - when a window closes, the machine activates the next most recently
///   used one: when it is a member of the group it is left there, and
///   otherwise the walk goes on -- `GroupActivate` after the activation,
///   `GroupDeactivate` after it.
pub(crate) fn group_close(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    let mode = text_of(rt, values, 1);
    let Some(group) = rt.the_window_group(&name).cloned() else {
        return Ok(Value::Text("".into()));
    };
    if group.specs.is_empty() {
        return Ok(Value::Text("".into()));
    }
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    let members = the_members_of_the_group(rt, &windows, &group);
    if mode.eq_ignore_ascii_case("A") {
        // The top one first, the way the machine enumerates its windows.
        for window in &members {
            the_window_is_closed(rt, window, line)?;
        }
        the_pause_after_a_window_command(rt);
        return Ok(Value::Text("".into()));
    }
    let newest_first = mode.eq_ignore_ascii_case("R");
    let after_a_deactivation = group.the_last_walk_was_a_deactivation;
    // The active window is closed only when it is on the side of the last walk.
    if let Some(window) = windows.iter().find(|window| window.active) {
        let is_a_member = members.iter().any(|member| member.id == window.id);
        if is_a_member != after_a_deactivation {
            the_window_is_closed(rt, window, line)?;
            the_pause_after_a_window_command(rt);
        }
    }
    if after_a_deactivation {
        the_group_is_walked(rt, &name, newest_first, false, line)?;
        return Ok(Value::Text("".into()));
    }
    // When the active window closes, the machine activates the next most
    // recently used one: when it is a member of the group it is left there.
    let windows = rt
        .desktop()
        .windows()
        .map_err(|reason| desktop_failure(reason, line))?;
    let members = the_members_of_the_group(rt, &windows, &group);
    if windows.iter().any(|window| {
        window.active && members.iter().any(|member| member.id == window.id)
    }) {
        return Ok(Value::Text("".into()));
    }
    the_group_is_walked(rt, &name, newest_first, true, line)?;
    Ok(Value::Text("".into()))
}

/// `MenuSelect`: choose an item of the menu of a window.
///
/// Measured on the binary of v2.0.19, each shape in its own
/// try: a window that is not there is a throw of "Target window not found.";
/// the menu of a window that IS there -- the script's own, by position or by
/// path, an item that does not exist, or a window without a menu at all --
/// is a throw of "Non-existent or unsupported menu." (the reference avoids
/// driving a menu from its own thread and fails the same way for every
/// shape). This desktop cannot reach the menus of a foreign window either,
/// so the second wording is the answer for every window that is found.
pub(crate) fn menu_select(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The shape here is (WinTitle, Menu, SubMenu1, ...): the parameters after
    // the first are the path of the item and not the exclusions of a WinGet,
    // so the title alone is read from the first of them.
    let title = text_of(rt, values, 0);
    // The listing answers first, with the filter of the runtime.
    let a_window_is_there = match the_windows_a_title_names(rt, &title) {
        Ok(windows) => !windows.is_empty(),
        Err(_) => !rt
            .desktop()
            .matching_windows(&title, crate::settings::title_match_mode())
            .map_err(|e| desktop_failure(e, line))?
            .is_empty(),
    };
    if !a_window_is_there {
        return Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        });
    }
    Err(RuntimeError {
        message: "Non-existent or unsupported menu.".to_string(),
        line,
    })
}

/// `GuiFromHwnd`: the Gui object that a handle names.
pub(crate) fn gui_from_hwnd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_argument(values, 0, line, "GuiFromHwnd")? as i64;
    let recurse = values.get(1).is_some_and(|v| v.truthy());
    if number != 0 {
        if let Some(object) = rt.the_object_of(number)
            && matches!(&object, Value::Object(o) if o.borrow().class.eq_ignore_ascii_case("gui"))
        {
            return Ok(object);
        }
        for gui in rt.the_guis() {
            let Value::Object(window) = gui else {
                continue;
            };
            let stored = window
                .borrow()
                .value_of("hwnd")
                .and_then(|v| v.to_number())
                .map(|h| h as i64);
            if stored == Some(number) {
                return Ok(gui.clone());
            }
        }
        if recurse {
            for (_, gui, ctrl) in &rt.gui_controls {
                let Value::Object(control) = ctrl else {
                    continue;
                };
                let stored = control
                    .borrow()
                    .value_of("hwnd")
                    .and_then(|v| v.to_number())
                    .map(|h| h as i64);
                if stored == Some(number) {
                    return Ok(gui.clone());
                }
            }
        }
    }
    Ok(rt.the_blank_unset())
}

/// `GuiCtrlFromHwnd`: the control object that a handle names.
pub(crate) fn gui_ctrl_from_hwnd(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_argument(values, 0, line, "GuiCtrlFromHwnd")? as i64;
    if number == 0 {
        return Ok(rt.the_blank_unset());
    }
    // First the identity table: the number `Hwnd` mints today.
    if let Some(object) = rt.the_object_of(number) {
        let is_control = match &object {
            Value::Object(o) => o.borrow().class.to_lowercase().starts_with("gui."),
            _ => false,
        };
        if is_control {
            return Ok(object);
        }
    }
    for (_, _, ctrl) in &rt.gui_controls {
        let Value::Object(control) = ctrl else {
            continue;
        };
        let stored = control
            .borrow()
            .value_of("hwnd")
            .and_then(|v| v.to_number())
            .map(|h| h as i64);
        if stored == Some(number) {
            return Ok(ctrl.clone());
        }
    }
    // Legacy properties fallback for controls stored on window property maps.
    for gui in rt.the_guis() {
        let Value::Object(window) = gui else {
            continue;
        };
        for (key, property) in window.borrow().properties.iter() {
            if !key.starts_with("control:") {
                continue;
            }
            let Value::Object(control) = &property.value else {
                continue;
            };
            let stored = control
                .borrow()
                .value_of("hwnd")
                .map(|value| value.to_text_in(rt).parse::<i64>().unwrap_or(-1));
            if stored == Some(number) {
                return Ok(property.value.clone());
            }
        }
    }
    Ok(rt.the_blank_unset())
}

/// `MenuFromHandle`: the `Menu` / `MenuBar` object matching a menu handle (`HMENU` or desktop id).
pub(crate) fn menu_from_handle(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = number_argument(values, 0, line, "MenuFromHandle")? as i64;
    if number == 0 {
        return Ok(rt.the_blank_unset());
    }
    let menus: Vec<Value> = rt.the_menus().to_vec();
    for menu in menus {
        let id = match &menu {
            Value::Object(o) => o
                .borrow()
                .value_of("menu id")
                .and_then(|v| match v {
                    Value::Int(n) => Some(n as u64),
                    _ => None,
                }),
            _ => None,
        };
        if let Some(id) = id
            && rt.desktop().menu_handle(id).ok() == Some(number)
        {
            return Ok(menu);
        }
    }
    Ok(rt.the_blank_unset())
}

/// The number of a list-shaped control of the script's own window, from its
/// `ClassNN`. The `Control*` family names a control by its class and number;
/// the helper knows each one by the number it gave it when it was added.
pub(super) fn gui_control_number_of(
    rt: &mut Runtime<'_>,
    values: &[Value],
    control_index: usize,
    line: u32,
) -> Result<u64, RuntimeError> {
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: "this name asks about a window of another program, and this script has no window of its own".to_string(),
            line,
        });
    }
    if let Some(value) = values.get(control_index)
        && let Some(number) = crate::classes::the_number_of_a_control(value)
        && number > 0
    {
        return Ok(number);
    }
    let classnn = control_spec_of(rt, values, control_index);
    match rt.desktop().gui_number_named(&classnn) {
        Ok(number) if number > 0 => Ok(number as u64),
        Ok(_) => Err(RuntimeError {
            message: TARGET_CONTROL.to_string(),
            line,
        }),
        Err(reason) => {
            if let Some(Value::Int(number)) = values.get(control_index)
                && *number > 0
                && *number <= 1024
            {
                return Ok(*number as u64);
            }
            Err(desktop_failure(reason, line))
        }
    }
}

pub(super) fn the_number_of_a_combo(
    rt: &mut Runtime<'_>,
    values: &[Value],
    control_index: usize,
    line: u32,
) -> Result<u64, RuntimeError> {
    gui_control_number_of(rt, values, control_index, line)
}

/// `ControlGetItems(Control, WinTitle)`: the items of a list-shaped control.
///
/// Measured on the binary of v2.0.19: it answers an Array of the
/// texts, in order, and `ControlAddItem` makes it one longer.
pub(crate) fn control_get_items(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let items_vec = match the_number_of_a_combo(rt, values, 0, line) {
        Ok(number) => {
            let joined = rt
                .desktop()
                .gui_combo_items(number)
                .map_err(|e| desktop_failure(e, line))?;
            if joined.is_empty() {
                Vec::new()
            } else {
                joined.split('\n').map(|item| item.to_string()).collect()
            }
        }
        Err(own_err) => {
            let control = control_spec_of(rt, values, 0);
            let title = text_of(rt, values, 1);
            if !control.is_empty() && !title.is_empty() {
                if let Some(items) = rt
                    .desktop()
                    .control_get_items(&control, &title)
                    .map_err(|e| desktop_failure(e, line))?
                {
                    items
                } else {
                    return Err(own_err);
                }
            } else {
                return Err(own_err);
            }
        }
    };
    let answers: Vec<Value> = items_vec
        .into_iter()
        .map(|item| Value::Text(item.into()))
        .collect();
    match crate::classes::construct("array", &answers, rt, line) {
        Some(result) => result.map_err(|failure| crate::runtime::as_error(failure, line)),
        None => Ok(Value::List(answers)),
    }
}

/// `ControlAddItem(Text, Control, WinTitle)`: append an item.
///
/// Measured on the binary of v2.0.33: the answer is the
/// index of the new entry -- the number of the entry it made, counted
/// from one.
pub(crate) fn control_add_item(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_combo(rt, values, 1, line)?;
    let text = text_of(rt, values, 0);
    rt.desktop()
        .gui_combo_add(number, &text)
        .map_err(|e| desktop_failure(e, line))?;
    // The index of the new entry is the count of the entries of the
    // control, and the items are one per line.
    let items = rt
        .desktop()
        .gui_combo_items(number)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(items.lines().count() as i64))
}

/// `ControlChooseIndex(N, Control, WinTitle)`: choose by a 1-based index.
/// Measured on the same day: the control's `Value` becomes that index.
pub(crate) fn control_choose_index(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let index = number_of(values, 0) as i64;
    match the_number_of_a_combo(rt, values, 1, line) {
        Ok(number) => {
            rt.desktop()
                .gui_combo_select(number, &index.to_string(), false)
                .map_err(|e| desktop_failure(e, line))?;
            Ok(Value::Text("".into()))
        }
        Err(own_err) => {
            let control = control_spec_of(rt, values, 1);
            let title = text_of(rt, values, 2);
            if !control.is_empty()
                && !title.is_empty()
                && rt
                    .desktop()
                    .control_choose_index(&control, &title, index)
                    .map_err(|e| desktop_failure(e, line))?
            {
                return Ok(Value::Text("".into()));
            }
            Err(own_err)
        }
    }
}

/// `ControlChooseString(Text, Control, WinTitle)`: choose by the item's text.
pub(crate) fn control_choose_string(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    match the_number_of_a_combo(rt, values, 1, line) {
        Ok(number) => {
            rt.desktop()
                .gui_combo_select(number, &text, true)
                .map_err(|e| desktop_failure(e, line))?;
            Ok(Value::Text("".into()))
        }
        Err(own_err) => {
            let control = control_spec_of(rt, values, 1);
            let title = text_of(rt, values, 2);
            if !control.is_empty() && !title.is_empty()
                && let Some(items) = rt
                    .desktop()
                    .control_get_items(&control, &title)
                    .map_err(|e| desktop_failure(e, line))?
                    && let Some(pos) = {
                        let lower_needle = text.to_ascii_lowercase();
                        items
                            .iter()
                            .position(|item| item.to_ascii_lowercase().starts_with(&lower_needle))
                    }
                        && rt
                            .desktop()
                            .control_choose_index(&control, &title, (pos + 1) as i64)
                            .map_err(|e| desktop_failure(e, line))?
                        {
                            return Ok(Value::Text("".into()));
                        }
            Err(own_err)
        }
    }
}

/// `ControlGetChoice(Control, WinTitle)`: the text of the chosen item, or the
/// empty text when nothing is chosen.
pub(crate) fn control_get_choice(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match the_number_of_a_combo(rt, values, 0, line) {
        Ok(number) => {
            let (_index, text) = rt
                .desktop()
                .gui_combo_choice(number)
                .map_err(|e| desktop_failure(e, line))?;
            Ok(Value::Text(text.into()))
        }
        Err(own_err) => {
            let control = control_spec_of(rt, values, 0);
            let title = text_of(rt, values, 1);
            if !control.is_empty() && !title.is_empty()
                && let Some(choice) = rt
                    .desktop()
                    .control_get_choice(&control, &title)
                    .map_err(|e| desktop_failure(e, line))?
                {
                    return Ok(Value::Text(choice.into()));
                }
            Err(own_err)
        }
    }
}

/// `ControlGetIndex(Control, WinTitle)`: the 1-based index of the chosen item.
pub(crate) fn control_get_index(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_combo(rt, values, 0, line)?;
    let (index, _text) = rt
        .desktop()
        .gui_combo_choice(number)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(index))
}

/// `ControlDeleteItem(N, Control, WinTitle)`: remove an item by its 1-based
/// index. Measured on the same day: the array becomes one shorter.
pub(crate) fn control_delete_item(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_combo(rt, values, 1, line)?;
    let index = number_of(values, 0) as i64;
    rt.desktop()
        .gui_combo_delete(number, &index.to_string())
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `ControlFindItem(Text, Control, WinTitle)`: the 1-based index of the first
/// item that is this text.
///
/// Measured on the binary of v2.0.33: the answer is the
/// index of the entry, and a text that is not there fails with "Failed".
pub(crate) fn control_find_item(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_combo(rt, values, 1, line)?;
    let text = text_of(rt, values, 0);
    let index = rt
        .desktop()
        .gui_combo_find(number, &text)
        .map_err(|e| desktop_failure(e, line))?;
    if index == 0 {
        // The entry is not there, and the reference fails with "Failed".
        return Err(RuntimeError {
            message: "Failed".to_string(),
            line,
        });
    }
    Ok(Value::Int(index))
}

/// `ControlShowDropDown` and `ControlHideDropDown`: open or close the pop-up of
/// a list-shaped control.
///
/// Measured on the binary of v2.0.19: both answer the empty text.
/// They have one handler each because the variant field of a row is the count's
/// answer/refusal flag and cannot carry which one this is.
pub(super) fn the_drop_down_of_a_combo(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    show: bool,
) -> Result<Value, RuntimeError> {
    let number = the_number_of_a_combo(rt, values, 0, line)?;
    rt.desktop()
        .gui_combo_dropdown(number, show)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

pub(crate) fn control_show_drop_down(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_drop_down_of_a_combo(rt, values, line, true)
}

pub(crate) fn control_hide_drop_down(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_drop_down_of_a_combo(rt, values, line, false)
}

/// `StatusBarGetText(Part, WinTitle)`: the text of the status bar.
///
/// Measured on the binary of v2.0.19: with part 1 and the title
/// of a window holding a StatusBar, it answers the text the bar was made with.
/// This tree carries one part. A window that is not the script's own is not
/// asked of the accessibility layer, which has no status bar of its own.
pub(crate) fn status_bar_get_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let title = text_of(rt, values, 1);
    the_window_of_the_script(rt, &title, line)?;
    rt.desktop()
        .gui_status_text()
        .map(Value::text)
        .map_err(|e| desktop_failure(e, line))
}

/// `StatusBarWait(Text, Seconds, Part, WinTitle)`: wait for the status bar to
/// hold a text.
///
/// Measured on the binary of v2.0.19: the match is a
/// case-sensitive SUBSTRING of part 1 ("status" matches "the status"), the
/// answer is 1 on a match and 0 when the seconds run out, and a part other
/// than 1 is refused with "Parameter #3 of StatusBarWait is invalid.".
/// The status text of this runtime cannot change while a script runs, so the
/// answer is known at once -- but the wait is honoured in shape, polling until
/// the timeout like `ClipWait` does.
pub(crate) fn status_bar_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = text_of(rt, values, 0);
    let seconds = number_of(values, 1);
    let part = number_of(values, 2);
    let title = text_of(rt, values, 3);
    if part != 1.0 && values.len() > 2 {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(3, "StatusBarWait"),
            line,
        });
    }
    the_window_of_the_script(rt, &title, line)?;
    let limit = if values.len() > 1 && seconds > 0.0 {
        Some(seconds * 1000.0)
    } else if values.len() > 1 {
        Some(0.0)
    } else {
        None
    };
    let started = rt.now_ms();
    loop {
        let text = rt
            .desktop()
            .gui_status_text()
            .map_err(|e| desktop_failure(e, line))?;
        if text.contains(&wanted) {
            return Ok(Value::Int(1));
        }
        let waited = rt.now_ms().saturating_sub(started) as f64;
        let left = match limit {
            Some(limit) => {
                if waited >= limit {
                    return Ok(Value::Int(0));
                }
                limit - waited
            }
            None => {
                let left = rt.remaining_ms();
                if left == 0 {
                    return Ok(Value::Int(0));
                }
                left as f64
            }
        };
        rt.sleep_ms((left as u64).clamp(1, CLIP_POLL_MS));
    }
}

/// `ListViewGetContent(Options, Control, WinTitle)`: the rows of a list view,
/// cells by tabs and rows by line breaks.
///
/// Measured on the binary of v2.0.19: with no options it answers
/// "alpha\t10\nbeta\t20", and the "Selected" option answers only the rows that
/// are chosen. The control is named by its `ClassNN` (`SysListView321`).
pub(crate) fn list_view_get_content(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let options = text_of(rt, values, 0);
    let title = text_of(rt, values, 2);
    the_window_of_the_script(rt, &title, line)?;
    if !rt.desktop().gui_is_open() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.to_string(),
            line,
        });
    }
    let number = gui_control_number_of(rt, values, 1, line)? as i64;
    let selected = options.eq_ignore_ascii_case("selected");
    rt.desktop()
        .gui_list_content(number as u64, selected)
        .map(Value::text)
        .map_err(|e| desktop_failure(e, line))
}

