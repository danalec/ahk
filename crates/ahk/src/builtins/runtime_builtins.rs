use super::*;

// -- the names that are carried, and that this runtime cannot answer ------------

/// `DllCall`: a call into a library of the machine.
///
/// v2 writes the library and the function in one string, the type of
/// every argument after it, and the type of the answer at the end. The
/// types and the values alternate, and the last parameter may be the
/// type of the answer alone: the count of the parameters tells the two
/// apart.
/// The native call with the runtime kept for the callbacks of the machine.
///
/// The desktop is called by its pointer, so the runtime is not borrowed
/// while a callback may run: the callback reads the runtime back for the
/// time of the call, and the caller does not use it until the call comes
/// back.
#[cfg(feature = "std")]
pub(super) fn the_native_call_with_the_callbacks<'a>(
    rt: &mut Runtime<'a>,
    call: &mut NativeCall,
    at: Option<u64>,
) -> Result<crate::dll::NativeResult, crate::dll::NativeFailure> {
    let prepared = match at {
        Some(address) => rt.desktop().prepare_native_call_at(address, call),
        None => rt.desktop().prepare_native_call(call),
    };
    if let Some(prepared) = prepared {
        let runner = prepared?;
        let _guard = crate::callback::guard_current(rt);
        return runner(call);
    }
    let desktop_ptr: *mut (dyn crate::desktop::Desktop + 'a) = rt.desktop();
    let _guard = crate::callback::guard_current(rt);
    unsafe {
        match at {
            Some(address) => (*desktop_ptr).call_native_at(address, call),
            None => (*desktop_ptr).call_native(call),
        }
    }
}

pub(crate) fn dll_call(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    dll_call_with_the_kind(rt, values, line).map_err(|(_, error)| error)
}

/// Parse a v1 `DllCall` numeric string target (decimal or `0x`/`0X` hex, with
/// optional surrounding ASCII whitespace).
pub(super) fn parse_v1_numeric_address(text: &str) -> Option<u64> {
    let trimmed = text.trim_ascii();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(hex, 16).ok()
    } else if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        trimmed.parse::<u64>().ok()
    } else {
        None
    }
}

/// The call of a library, with the kind of the failure.
///
/// The kind says what failed: the call itself, the library, or the function
/// in the library. The v1 turns it into the code that it writes in the
/// `ErrorLevel`, and the v2 does not use it: the wrapper above drops it.
pub(crate) fn dll_call_with_the_kind(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, (NativeFailureKind, RuntimeError)> {
    let Some(first) = values.first() else {
        return Err((
            NativeFailureKind::Invalid,
            RuntimeError {
                message: "DllCall wants the library and the function.".into(),
                line,
            },
        ));
    };
    // The trace of the call says what the script asked: the target as it
    // was written, and the arguments as they were given. The trace is off
    // in most of the runs, and nothing is gathered when it is.
    let file_traced = crate::trace::is_asked();
    #[cfg(feature = "std")]
    let mem_traced = rt.has_structured_trace();
    #[cfg(not(feature = "std"))]
    let mem_traced = false;
    let traced = file_traced || mem_traced;
    let the_target = if traced {
        the_target_as_written(rt, first)
    } else {
        String::new()
    };
    let arguments = if traced {
        the_arguments_of_the_call(values)
    } else {
        Vec::new()
    };
    #[cfg(feature = "std")]
    let call_started = if mem_traced {
        Some(std::time::Instant::now())
    } else {
        None
    };
    // The trace of a call that failed is a call with no answer.
    let trace_the_call = |_rt: &mut Runtime<'_>, answer: Option<&Value>, _err_msg: Option<&str>| {
        if file_traced {
            crate::trace::dll_call(&the_target, &arguments, answer);
        }
        #[cfg(feature = "std")]
        if mem_traced {
            let dur_us = call_started
                .map(|t| t.elapsed().as_secs_f64() * 1_000_000.0)
                .unwrap_or(0.0);
            let args_str: Vec<String> = arguments.iter().map(|v| v.to_text_in(_rt)).collect();
            let ret_str = answer.map(|v| v.to_text_in(_rt)).unwrap_or_default();
            let le = _rt.the_last_error() as u32;
            let ok = answer.is_some();
            let msg = if ok {
                None
            } else {
                Some(_err_msg.unwrap_or("DllCall failed"))
            };
            _rt.record_win32_outcome(
                line,
                &the_target,
                &args_str.join(", "),
                &ret_str,
                ok,
                le,
                dur_us,
                msg,
            );
        }
    };
    // The target is a library\function, or the address of a function of
    // the machine: `DllCall` of a number calls the address (the callback
    // of `CallbackCreate` is called this way).
    //
    // The target of the v1 may be a variable that holds the name of the
    // function, and the parser of the v1 makes every variable of a native
    // call a reference.
    //
    // Measured on the binary of the v1.1.37.02: the
    // `DllCall(fn, "Str", "Test")` of a script whose `fn` holds
    // "user32\RegisterWindowMessage" answers the number of the message.
    let first = &match values.first() {
        Some(Value::Reference(reference)) => match rt.read_reference(reference) {
            Some(value) => value,
            None => values[0].clone(),
        },
        _ => values[0].clone(),
    };
    let (library, function, at) = match first {
        Value::Text(target) => {
            // The machine code of the AHK_H: a target that begins with the
            // mark holds the digits of the code, and the call goes to the
            // block the desktop keeps for them. `MCodeH` and the code of a
            // `#DllImport` write the mark; a script does not write it.
            if let Some(code) = target
                .as_str()
                .strip_prefix(crate::h::native::THE_MARK_OF_THE_CODE)
            {
                let address = rt.the_address_of_the_code(code, line).map_err(|error| {
                    (NativeFailureKind::Invalid, error)
                })?;
                (String::new(), String::new(), Some(address))
            }
            // The v1 keeps the numbers of its variables as texts, and the
            // address that a script caches -- the answer of `GetProcAddress`
            // in a variable, the shape of `lib/hashtable.ahk` of the Quick
            // Picto Viewer and of every library that calls an export the
            // fast way -- arrives here as the text of its digits (decimal or
            // `0x` hex, with optional surrounding whitespace). Measured on
            // v1.1.37.02: a numeric string >= 65536 calls that address, while
            // a numeric string < 65536 fails with ErrorLevel = -4 (NoFunction).
            // Measured on v2.0.34: numeric strings are NEVER treated as raw
            // function pointers; they fail as nonexistent functions.
            else if rt.dialect().policy().runtime.dll_call_numeric_string_is_address
                && let Some(number) = parse_v1_numeric_address(target)
            {
                if number >= 65536 {
                    (String::new(), String::new(), Some(number))
                } else {
                    let message = format!("The function \"{target}\" was not found.");
                    trace_the_call(rt, None, Some(&message));
                    return Err((
                        NativeFailureKind::NoFunction,
                        RuntimeError { message, line },
                    ));
                }
            } else {
                let (library, function) = crate::dll::split_target(target);
                (library, function, None)
            }
        }
        Value::Int(number) if *number >= 65536 => {
            (String::new(), String::new(), Some(*number as u64))
        }
        Value::Float(number) if *number >= 65536.0 => {
            (String::new(), String::new(), Some(*number as u64))
        }
        _ => {
            let message = expected_type(TypeName::String, first.type_name());
            trace_the_call(rt, None, Some(&message));
            return Err((
                NativeFailureKind::Invalid,
                RuntimeError { message, line },
            ));
        }
    };
    let rest = &values[1..];
    let (returns, void, struct_return, convention, rest) = if rest.len() % 2 == 1 {
        let last = rest.last().expect("there is one");
        if let Some((ret_class, ret_is_ptr)) = rt
            .struct_class_of(last, line)
            .map_err(|f| (NativeFailureKind::Invalid, RuntimeError { message: the_message_of(f), line }))?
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
            (
                kind,
                false,
                Some((ret_class, ret_is_ptr)),
                Convention::Standard,
                &rest[..rest.len() - 1],
            )
        } else {
            let Value::Text(text) = last else {
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError {
                        message: expected_type(TypeName::String, last.type_name()),
                        line,
                    },
                ));
            };
            let (convention, name, has_convention) = split_convention(text);
            // The v2.1 keeps `CDecl` in the type list for old scripts, but the
            // word has no effect: the convention of the call is the default
            // one whether it is written or left out. The v2 still selects the
            // C convention with it.
            let convention = if rt.dialect().the_struct_keyword_is_known()
                && convention == Convention::Cdecl
            {
                Convention::Standard
            } else {
                convention
            };
            // The v2.1 lets the answer be `Void`: the call still goes, but the
            // answer is thrown away. A sentinel keeps `NativeType` as it is:
            // the desktop reads an integer answer it does not need, and the
            // script gets the blank-unset of the gate (alpha.30).
            let void =
                crate::dll::the_return_is_void(name, rt.dialect().the_struct_keyword_is_known());
            // Bare `"CDecl"` / `"StdCall"` (and empty string in v1) omits the
            // return type name, which defaults to `Int` in AutoHotkey.
            let default_int = name.is_empty()
                && (has_convention || rt.dialect().policy().runtime.dll_call_legacy_var_coercion);
            let Some((kind, _)) = crate::dll::parse_type(name)
                .or_else(|| (void || default_int).then_some((NativeType::Int, false)))
            else {
                trace_the_call(rt, None, Some("Invalid return type."));
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError {
                        message: "Invalid return type.".into(),
                        line,
                    },
                ));
            };
            if let Err(failure) = the_machine_has_the_type(kind, line) {
                trace_the_call(rt, None, Some(&failure.1.message));
                return Err(failure);
            }
            (kind, void, None, convention, &rest[..rest.len() - 1])
        }
    } else {
        (NativeType::Int, false, None, Convention::Standard, rest)
    };
    let mut arguments = Vec::new();
    let mut references = Vec::new();
    // The room of the buffer of each argument: the text that the machine
    // writes into it must be terminated inside that room.
    let mut rooms = Vec::new();
    let mut index = 0;
    while index < rest.len() {
        let (argument, reference, room) = if let Some((arg_class, arg_is_ptr)) = rt
            .struct_class_of(&rest[index], line)
            .map_err(|f| (NativeFailureKind::Invalid, RuntimeError { message: the_message_of(f), line }))?
        {
            marshal_struct_arg(rt, &arg_class, arg_is_ptr, &rest[index + 1], line)
                .map_err(|error| (NativeFailureKind::Invalid, error))?
        } else {
            let Value::Text(text) = &rest[index] else {
                // Measured on v2.1-alpha.40: passing a non-Struct class (such as a
                // plain `class` with typed fields) as a DllCall arg type throws
                // `ValueError: Invalid arg type.` rather than crashing or claiming
                // a generic type mismatch.
                if rt.dialect().the_struct_keyword_is_known()
                    && rt.class_name_of(&rest[index]).is_some()
                {
                    trace_the_call(rt, None, Some("Invalid arg type."));
                    return Err((
                        NativeFailureKind::Invalid,
                        RuntimeError {
                            message: "Invalid arg type.".into(),
                            line,
                        },
                    ));
                }
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError {
                        message: expected_type(TypeName::String, rest[index].type_name()),
                        line,
                    },
                ));
            };
            let Some((kind, address)) = crate::dll::parse_type(text) else {
                trace_the_call(rt, None, Some("Invalid arg type."));
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError {
                        message: "Invalid arg type.".into(),
                        line,
                    },
                ));
            };
            if let Err(failure) = the_machine_has_the_type(kind, line) {
                trace_the_call(rt, None, Some(&failure.1.message));
                return Err(failure);
            }
            marshal(rt, kind, address, &rest[index + 1], line)
                .map_err(|error| (NativeFailureKind::Invalid, error))?
        };
        arguments.push(argument);
        references.push(reference);
        rooms.push(room);
        index += 2;
    }
    let mut call = NativeCall {
        library,
        function,
        convention,
        returns,
        arguments,
    };
    // AutoHotkey v1 scripts free `RegisterCallback` pointers via
    // `DllCall("GlobalFree", "UPtr", cb)` because v1 allocates callback
    // thunks with `GlobalAlloc`. Our callbacks use static trampolines, so
    // intercept `GlobalFree` on a trampoline address and release the slot
    // instead of handing a `.text` pointer to Win32 `GlobalFree`.
    #[cfg(feature = "std")]
    if at.is_none()
        && call.function.eq_ignore_ascii_case("GlobalFree")
        && (call.library.is_empty()
            || call.library.eq_ignore_ascii_case("kernel32")
            || call.library.eq_ignore_ascii_case("kernel32.dll"))
        && call.arguments.len() == 1
        && let NativeValue::Integer(address) = call.arguments[0].value
            && crate::callback::release_if_callback(address as usize) {
                let value = Value::Int(0);
                trace_the_call(rt, Some(&value), None);
                return Ok(value);
            }
    // The callback of the machine runs while the native call goes on: the
    // runtime is kept for the thread, and the desktop is called by its
    // pointer, so the runtime is not borrowed while the callback may run.
    // The error of the machine is the error of the script: the machine is
    // told what it was before the call, and the error that the call leaves
    // is the one that the script keeps.
    //
    // Measured on the binary of v2.0.33: the `A_LastError` of a script
    // that called nothing is 0, and the tree answered 203: the calls that
    // the tree makes to find the library and the function left their own
    // error behind.
    let copy = rt.the_last_error();
    let _ = rt.desktop().set_last_error(copy);
    #[cfg(feature = "std")]
    let answer = the_native_call_with_the_callbacks(rt, &mut call, at);
    #[cfg(not(feature = "std"))]
    let answer = match at {
        Some(address) => rt.desktop().call_native_at(address, &mut call),
        None => rt.desktop().call_native(&mut call),
    };
    if let Ok(code) = rt.desktop().last_error() {
        rt.remember_the_last_error(code);
    }
    let answer = answer.map_err(|failure| {
        trace_the_call(rt, None, Some(&failure.reason));
        // The call faulted: the code of the exception of the machine goes
        // in the `Extra` of the failure.
        if let Some(code) = failure.code {
            rt.remember_the_fault(code);
        }
        (
            failure.kind,
            RuntimeError {
                message: failure.reason,
                line,
            },
        )
    })?;
    // The status of the machine is the answer of a call that answers one:
    // a status that is negative is the failure of the call, and the script
    // catches it as the `OSError` of the v2.
    if returns == NativeType::HResult
        && let NativeValue::Integer(number) = &answer.value {
            let code = *number as i32;
            if code < 0 {
                // Measured on v2.0.33: a failing HRESULT throws `OSError` whose
                // `Number` is the unsigned 32-bit HRESULT value (e.g. 0x800401F3
                // -> 2147746291) with empty `Extra`.
                let unsigned = (code as u32) as i64;
                let message = the_message_of_the_status(rt, unsigned, line);
                trace_the_call(rt, None, Some(&message));
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError { message, line },
                ));
            }
        }
    // The arguments that are the address of a variable of the script come
    // back into the variable: the machine wrote into the memory of it.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // `DllCall("f", "Ptr", &v)` writes into the variable itself -- the
    // `v` of the script holds the bytes that the callee left there. The
    // type of the argument does not ask for the address of a value -- the
    // `*` of the v2 does -- and the address of the variable is the value
    // of the argument all the same.
    if rt.dialect().policy().runtime.dll_call_legacy_var_coercion {
        for argument in call.arguments.iter() {
            if !argument.kind.is_integer() {
                continue;
            }
            let NativeValue::Integer(address) = argument.value else {
                continue;
            };
            rt.the_variable_at_an_address_is_read_back(address);
        }
    }
    // The arguments that are the address of a variable come back into
    // the variable.
    for ((argument, reference), room) in call.arguments.iter().zip(references).zip(rooms) {
        // Only the argument that is the address of a variable comes back.
        if !argument.address {
            continue;
        }
        let Some(reference) = reference else { continue };
        let NativeValue::Bytes(bytes) = &argument.value else {
            continue;
        };
        let written = if argument.kind.is_text() {
            // The text that the machine left in the buffer of the variable
            // must be terminated inside the buffer: a text that is longer
            // is not a text of the variable. A text that is not the buffer
            // of a variable is a temporary, and the machine does not fail.
            //
            // Measured on the binary of AutoHotkey v2.0.33: the
            // `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0,
            // "Str", "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a
            // script whose `Text1` holds "ab" is refused with "String not
            // null-terminated.".
            if room > 0
                && rt.dialect().the_native_call_checks_that_the_text_is_terminated()
                && !crate::dll::the_text_is_null_terminated(bytes, argument.kind, room)
            {
                return Err((
                    NativeFailureKind::Invalid,
                    RuntimeError {
                        message: "String not null-terminated.".into(),
                        line,
                    },
                ));
            }
            let text = crate::dll::decode(bytes, argument.kind);
            // The v1 keeps the length of the variable: the bytes of it
            // change and the text is the text that fits in it.
            //
            // Measured on the binary of v1.1.37.02: the
            // `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
            // "1149.99", "Ptr", 0, "Str", x, "Int", 10)` of a script whose `x`
            // had a room of six characters leaves a variable of six
            // characters.
            let text = if rt.dialect().the_native_call_keeps_the_length_of_the_variable() {
                // The length of the variable is the room of its buffer, and
                // the text is the text that fits in the room.
                let length = match &reference {
                    Value::Reference(target) => {
                        let width = argument.kind.character_width().max(1);
                        let room = rt.the_room_of_the_buffer_of_a_variable(target) / width;
                        if room > 0 {
                            room
                        } else {
                            let before = rt
                                .read_reference(target)
                                .map(|value| value.to_text_in(rt).chars().count())
                                .unwrap_or(0);
                            if before == 0 && !text.is_empty() {
                                return Err((
                                    NativeFailureKind::Invalid,
                                    RuntimeError {
                                        message: "This DllCall requires a prior VarSetCapacity."
                                            .into(),
                                        line,
                                    },
                                ));
                            }
                            before
                        }
                    }
                    _ => 0,
                };
                text.chars().take(length).collect()
            } else {
                text
            };
            Value::Text(text.into())
        } else if argument.kind.is_float() {
            Value::Float(crate::dll::decode_number(bytes, argument.kind))
        } else {
            Value::Int(crate::dll::decode_integer(bytes, argument.kind))
        };
        rt.write_reference(&reference, written);
    }
    let value = if void {
        // Measured on the binary of v2.1-alpha.40: compat mode returns "",
        // while true v2.1 mode (`#Requires AutoHotkey >=2.1-alpha`) returns unset.
        rt.the_blank_unset()
    } else if let Some((ret_class, ret_is_ptr)) = struct_return {
        unmarshal_struct_return(rt, &ret_class, ret_is_ptr, answer, line)
            .map_err(|error| (NativeFailureKind::Invalid, error))?
    } else {
        match answer.value {
            // The status of the machine is a signed number of four bytes:
            // the machine leaves the rest of the register as it was, and
            // the type says how to read it.
            NativeValue::Integer(number) if returns == NativeType::HResult => {
                Value::Int(returns.integer_answer(number as u64))
            }
            NativeValue::Integer(number) => Value::Int(number),
            NativeValue::Float(number) => Value::Float(number),
            NativeValue::Bytes(bytes) => {
                Value::Text((crate::dll::decode(&bytes, answer.kind)).into())
            }
        }
    };
    // The trace of the call: the answer of the call is the number it
    // returned, and a text is not a number.
    trace_the_call(rt, Some(&value), None);
    Ok(value)
}

/// The refusal of a call that names a type the machine does not have.
///
/// The text of the COM of Windows is a text of the machine of Windows,
/// and the call is refused before it goes: the name of the type is read
/// on every machine, and the type itself is not.
pub(super) fn the_machine_has_the_type(
    kind: NativeType,
    line: u32,
) -> Result<(), (NativeFailureKind, RuntimeError)> {
    if kind == NativeType::BStr && !cfg!(windows) {
        return Err((
            NativeFailureKind::Invalid,
            RuntimeError {
                message: "BStr is a Windows type.".into(),
                line,
            },
        ));
    }
    Ok(())
}

/// The message of the `OSError` of the v2 for a code of the machine.
///
/// The `OSError` of the v2 is the error of the machine: its first
/// parameter is the code of the error, and its message is the code and
/// the text that the machine says about it. The object of the class
/// carries the message, and the failure of the call takes it: the
/// message of the failure is the message of the `OSError` of the code.
pub(super) fn the_message_of_the_status(rt: &mut Runtime<'_>, code: i64, line: u32) -> String {
    let arguments = [Value::Int(code)];
    let Ok(value) = crate::classes::error::construct("oserror", &arguments, rt, line) else {
        return format!("({code})");
    };
    let Value::Object(object) = value else {
        return format!("({code})");
    };
    match object.borrow().value_of("message") {
        Some(message) => message.to_text_in(rt),
        None => format!("({code})"),
    }
}

/// The target of a native call, as the script wrote it.
///
/// The target is the text of the first argument -- `user32\GetWindowRect`
/// -- and a call of an address has no name: the address is the target.
pub(super) fn the_target_as_written(rt: &Runtime<'_>, first: &Value) -> String {
    match first {
        Value::Text(text) => text.to_string(),
        other => rt.the_text_of(other),
    }
}

/// The arguments of a native call, as the script gave them.
///
/// The types of the arguments are not there: the values are, and the type
/// of the answer is not one of them.
pub(super) fn the_arguments_of_the_call(values: &[Value]) -> Vec<Value> {
    let rest = &values[1..];
    // The type of the answer is the last argument when the count of the
    // parameters is odd: the types and the values alternate.
    let rest = if rest.len() % 2 == 1 {
        &rest[..rest.len() - 1]
    } else {
        rest
    };
    rest.iter().skip(1).step_by(2).cloned().collect()
}

/// The `NativeType` matching a struct's byte width: single integer register
/// up to 8 bytes, or `NativeType::Struct(size)` for multi-register / `sret`
/// struct returns (> 8 bytes).
pub(super) fn native_type_for_struct_size(size: usize) -> NativeType {
    match size {
        0 | 1 => NativeType::UChar,
        2 => NativeType::UShort,
        3 | 4 => NativeType::UInt,
        5..=8 => NativeType::Int64,
        n => NativeType::Struct(n),
    }
}

/// Marshal a v2.1 struct class argument (`Point`, `Point.Ptr`, `BSTR`, ...) for
/// `DllCall` / `ComCall`.
pub(super) fn marshal_struct_arg(
    rt: &mut Runtime<'_>,
    class: &str,
    is_ptr: bool,
    value: &Value,
    line: u32,
) -> Result<(NativeArg, Option<Value>, usize), RuntimeError> {
    if is_ptr {
        if matches!(value, Value::Unset) {
            return Ok((
                NativeArg {
                    kind: NativeType::Ptr,
                    address: false,
                    value: NativeValue::Integer(0),
                },
                None,
                0,
            ));
        }
        let instance = match value {
            Value::Reference(var_ref) => {
                let target = rt.the_variable_of_the_reference(var_ref);
                let existing = rt.read_reference(&target);
                match existing {
                    Some(cur)
                        if rt.is_instance_of_struct(&cur, class)
                            || (class == "struct" && rt.is_struct_instance(&cur)) =>
                    {
                        cur
                    }
                    _ => {
                        let inst = rt.construct_struct_empty(class, line).map_err(|f| {
                            RuntimeError {
                                message: the_message_of(f),
                                line,
                            }
                        })?;
                        rt.write_reference(&Value::Reference(Box::new(target)), inst.clone());
                        inst
                    }
                }
            }
            other => {
                // Accept a matching struct instance, a compatible boxed pointer
                // (`Point.Ptr` -> dereference stored `Value`), or a `Struct.Array`
                // of `class` (alpha.34 array-to-pointer decay).
                if let Value::Object(obj) = other {
                    let obj_class = obj.borrow().class.clone();
                    if obj_class == "structarray" {
                        let elem = obj
                            .borrow()
                            .value_of("array class")
                            .map(|v| v.to_text_in(rt).to_lowercase())
                            .unwrap_or_default();
                        if class == "struct" || elem == class.to_lowercase() {
                            let ptr_val =
                                rt.read_property(other, "Ptr", line).map_err(|f| RuntimeError {
                                    message: the_message_of(f),
                                    line,
                                })?;
                            let ptr = ptr_val.to_number().unwrap_or(0.0) as i64;
                            return Ok((
                                NativeArg {
                                    kind: NativeType::Ptr,
                                    address: false,
                                    value: NativeValue::Integer(ptr),
                                },
                                None,
                                0,
                            ));
                        }
                    } else if let Some(pointed) = rt.pointed_class_of(&obj_class)
                        && (class == "struct" || pointed.eq_ignore_ascii_case(class)) {
                            let val =
                                rt.read_property(other, "Value", line).map_err(|f| RuntimeError {
                                    message: the_message_of(f),
                                    line,
                                })?;
                            let ptr = val.to_number().unwrap_or(0.0) as i64;
                            return Ok((
                                NativeArg {
                                    kind: NativeType::Ptr,
                                    address: false,
                                    value: NativeValue::Integer(ptr),
                                },
                                None,
                                0,
                            ));
                        }
                }
                if rt.is_instance_of_struct(other, class)
                    || (class == "struct" && rt.is_struct_instance(other))
                {
                    other.clone()
                } else {
                    let got = rt.the_type_of(other);
                    return Err(RuntimeError {
                        message: crate::runtime::expected_the_class(class, &got),
                        line,
                    });
                }
            }
        };
        let ptr_val = rt.read_property(&instance, "Ptr", line).map_err(|f| RuntimeError {
            message: the_message_of(f),
            line,
        })?;
        let ptr = ptr_val.to_number().unwrap_or(0.0) as i64;
        return Ok((
            NativeArg {
                kind: NativeType::Ptr,
                address: false,
                value: NativeValue::Integer(ptr),
            },
            None,
            0,
        ));
    }
    // By-value struct parameter: accept an instance of `class`, or convert via
    // `__value` setter (e.g. `BSTR`, numeric struct classes).
    let instance = if rt.is_instance_of_struct(value, class)
        || (class == "struct" && rt.is_struct_instance(value))
    {
        value.clone()
    } else {
        let temp = rt.construct_struct_empty(class, line).map_err(|f| RuntimeError {
            message: the_message_of(f),
            line,
        })?;
        if crate::structs::numeric(class).is_some()
            || rt.has_struct_value_accessor(&temp, class, true)
        {
            rt.write_property(&temp, "__value", value.clone(), line)
                .map_err(|f| RuntimeError {
                    message: the_message_of(f),
                    line,
                })?;
            temp
        } else {
            let got = rt.the_type_of(value);
            return Err(RuntimeError {
                message: crate::runtime::expected_the_class(class, &got),
                line,
            });
        }
    };
    let bytes = rt.read_struct_bytes(&instance, line).map_err(|f| RuntimeError {
        message: the_message_of(f),
        line,
    })?;
    if bytes.len() <= 8 {
        let mut buf = [0u8; 8];
        buf[..bytes.len()].copy_from_slice(&bytes);
        let packed = i64::from_le_bytes(buf);
        Ok((
            NativeArg {
                kind: native_type_for_struct_size(bytes.len()),
                address: false,
                value: NativeValue::Integer(packed),
            },
            None,
            0,
        ))
    } else {
        let ptr = rt
            .read_property(&instance, "Ptr", line)
            .ok()
            .and_then(|v| v.to_number())
            .map(|n| n as i64)
            .unwrap_or(0);
        if ptr != 0 {
            Ok((
                NativeArg {
                    kind: NativeType::Ptr,
                    address: false,
                    value: NativeValue::Integer(ptr),
                },
                None,
                0,
            ))
        } else {
            Ok((
                NativeArg {
                    kind: NativeType::Ptr,
                    address: false,
                    value: NativeValue::Bytes(bytes),
                },
                None,
                0,
            ))
        }
    }
}

/// Unmarshal a `DllCall` / `ComCall` return value into a v2.1 struct instance
/// (or invoke its `__value` getter when defined, as with `BSTR` or `LoadedHModule`).
pub(super) fn unmarshal_struct_return(
    rt: &mut Runtime<'_>,
    class: &str,
    is_ptr: bool,
    answer: crate::dll::NativeResult,
    line: u32,
) -> Result<Value, RuntimeError> {
    if is_ptr {
        let addr = match answer.value {
            NativeValue::Integer(n) => n,
            NativeValue::Float(f) => f as i64,
            NativeValue::Bytes(bytes) => {
                let mut buf = [0u8; 8];
                let count = bytes.len().min(8);
                buf[..count].copy_from_slice(&bytes[..count]);
                i64::from_le_bytes(buf)
            }
        };
        if addr == 0 {
            return Ok(Value::Int(0));
        }
        return Ok(rt.the_struct_at(class, addr, line).unwrap_or(Value::Int(addr)));
    }
    let inst = rt.construct_struct_empty(class, line).map_err(|f| RuntimeError {
        message: the_message_of(f),
        line,
    })?;
    match answer.value {
        NativeValue::Integer(n) => {
            rt.write_struct_bytes(&inst, &n.to_le_bytes(), line)
                .map_err(|f| RuntimeError {
                    message: the_message_of(f),
                    line,
                })?;
        }
        NativeValue::Float(f) => {
            rt.write_struct_bytes(&inst, &f.to_bits().to_le_bytes(), line)
                .map_err(|f| RuntimeError {
                    message: the_message_of(f),
                    line,
                })?;
        }
        NativeValue::Bytes(bytes) => {
            rt.write_struct_bytes(&inst, &bytes, line)
                .map_err(|f| RuntimeError {
                    message: the_message_of(f),
                    line,
                })?;
        }
    }
    if crate::structs::numeric(class).is_some() || rt.has_struct_value_accessor(&inst, class, false)
    {
        return rt.read_property(&inst, "__value", line).map_err(|f| RuntimeError {
            message: the_message_of(f),
            line,
        });
    }
    Ok(inst)
}

/// The argument of a native call, out of the value the script wrote.
///
/// A value behind a reference is the value of the variable, and the
/// call writes into the variable: the reference comes back with the
/// argument.
pub(super) fn marshal(
    rt: &mut Runtime<'_>,
    kind: NativeType,
    address: bool,
    value: &Value,
    line: u32,
) -> Result<(NativeArg, Option<Value>, usize), RuntimeError> {
    // The alpha.37 change: an unset value passed as Str, WStr, AStr, Ptr or
    // UPtr means null in the v2.1, and not a type failure.
    if matches!(value, Value::Unset)
        && rt.dialect().the_struct_keyword_is_known()
        && (kind.is_text() || matches!(kind, NativeType::Ptr | NativeType::UPtr))
    {
        return Ok((
            NativeArg {
                kind,
                address,
                value: if kind.is_text() {
                    NativeValue::Bytes(Vec::new())
                } else {
                    NativeValue::Integer(0)
                },
            },
            None,
            0,
        ));
    }
    let (value, reference) = match value {
        // A parameter that is an alias of a variable of the caller is that
        // variable: the value that goes out is the value of the variable of
        // the caller, and the native call writes into it.
        //
        // Measured on the binary of v1.1.37.02: the
        // `DllCall("user32\GetWindowThreadProcessId", "UPtr", hwnd, "UInt*",
        // w)` of a `f(ByRef w)` writes into the variable of the caller -- the
        // width of the caller is the pid of the process after the call. The
        // parameter that is not `ByRef` keeps the write in the copy of it.
        Value::Reference(reference) => {
            let target = rt.the_variable_of_the_reference(reference);
            match rt.read_reference(&target) {
                Some(current) => (current, Some(Value::Reference(Box::new(target)))),
                // The built-in variables are not variables of the script:
                // they are read from the table of them, and the value of
                // them is what goes to the machine.
                //
                // Measured on the binary of the v1.1.37.02:
                // the DllCall of GetWindowThreadProcessId with
                // A_ScriptHwnd answers the thread of the window of the
                // script in the v1, and the tree answered zero.
                None => match crate::variables::lookup(&target.name, rt) {
                    Some(Ok(built_in)) => (built_in, None),
                    Some(Err(error)) => return Err(error),
                    // Measured on the binary of the v1.1.37.02: the
                    // variable that was never assigned is blank, and the native
                    // call that takes it as a number takes the zero of the blank.
                    None if rt.dialect().unset_is_blank() => {
                        (Value::Text("".into()), Some(Value::Reference(Box::new(target))))
                    }
                    None if address => {
                        let blank = if kind.is_text() {
                            Value::Text("".into())
                        } else {
                            Value::Int(0)
                        };
                        (blank, Some(Value::Reference(Box::new(target))))
                    }
                    None => {
                        return Err(RuntimeError {
                            message: rt.the_unassigned(&target.name),
                            line,
                        });
                    }
                },
            }
        }
        other => (other.clone(), None),
    };
    // A text goes out as its bytes.
    if kind.is_text() {
        // The text of a variable is the buffer that the machine writes
        // into, and the number of a variable is the text of the number.
        //
        // Measured on the binary of AutoHotkey v2.0.33: the
        // `DllCall("kernel32\lstrlenW", "Str", x)` of a script whose `x`
        // holds the number 1149 answers four -- the length of the text of
        // the number -- and a number that is not the variable of the script
        // is refused with "Expected a String but got an Integer.".
        let text = match &value {
            Value::Text(text) => text.clone(),
            Value::Int(_) | Value::Float(_)
                if reference.is_some()
                    || rt.dialect().policy().runtime.dll_call_legacy_var_coercion =>
            {
                value.to_text_in(rt).into()
            }
            _ => {
                return Err(RuntimeError {
                    message: expected_type(TypeName::String, value.type_name()),
                    line,
                });
            }
        };
        let mut bytes = crate::dll::encode(&text, kind);
        let length = if kind == NativeType::AStr {
            bytes.len()
        } else {
            crate::text16::the_code_units_of(&text).len()
        };
        // The room of the buffer is the text of it, the terminator, and the
        // room that the allocator of the machine gives: the machine may
        // write past the text, and the room keeps the write from going over
        // the memory of the tree.
        bytes = crate::dll::the_room_of_a_buffer(length + 1, kind, bytes);
        // The limit of the text that the machine writes is the capacity of
        // the variable, and there is no limit at all when the text is a
        // temporary: the text of an expression is lost, and the machine does
        // not fail.
        //
        // Measured on the binary of AutoHotkey v2.0.33: the
        // `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
        // "1149.99", "Ptr", 0, "Str", "x" . "y", "Int", Size)` of a script
        // answers nothing and does not fail.
        let mut limit = 0;
        // The room of the buffer of a variable is the capacity of it: the
        // `VarSetStrCapacity` of it asks for the room that the machine
        // writes into.
        //
        // Measured on the binary of AutoHotkey v2.0.33: the
        // `VarSetStrCapacity(&Text1, 10)` of a script gives the variable a
        // buffer of ten characters, and the machine writes its text into it.
        if let Some(Value::Reference(reference)) = &reference {
            let capacity = rt.string_capacity(reference).max(0) as usize;
            // The v1 gives the variable a buffer of its own, and the room of
            // it is the room of that buffer.
            let width = kind.character_width().max(1);
            let buffer = rt.the_room_of_the_buffer_of_a_variable(reference) / width;
            limit = capacity.max(buffer).max(length) + 1;
            bytes = crate::dll::the_room_of_a_buffer(limit, kind, bytes);
        }
        // The machine may write into the buffer of a variable, and the text
        // that it leaves there comes back into the variable.
        let address = address || reference.is_some();
        return Ok((
            NativeArg {
                kind,
                address,
                value: NativeValue::Bytes(bytes),
            },
            reference,
            limit,
        ));
    }
    // A pointer may be an object, and then it is the address of the
    // object that goes.
    if matches!(kind, NativeType::Ptr | NativeType::UPtr)
        && let Value::Object(_) = &value
            && let Some(place) = rt.property_of(&value, "ptr", line) {
                let place = place.to_number_strict().map_err(|got| RuntimeError {
                    message: expected_type(TypeName::Integer, got),
                    line,
                })?;
                return Ok((
                    NativeArg {
                        kind,
                        address,
                        value: NativeValue::Integer(place as i64),
                    },
                    reference,
                    0,
                ));
            }
    let value = if kind.is_float() {
        let number = native_number(rt, &value, line)?;
        NativeValue::Float(number)
    } else if let Value::Int(whole) = value {
        NativeValue::Integer(whole)
    } else {
        let number = native_number(rt, &value, line)?;
        NativeValue::Integer(number as i64)
    };
    Ok((
        NativeArg {
            kind,
            address,
            value,
        },
        reference,
        0,
    ))
}

/// The value as a number, the way a native call wants it.
pub(super) fn native_number(rt: &Runtime<'_>, value: &Value, line: u32) -> Result<f64, RuntimeError> {
    // Measured on the binary of v1.1.37.02: the parameter
    // that wants a number takes the text that is not a number, and the
    // number of it is the number at the start of the text -- a zero when
    // there is none. The `NULL` of a script of the v1 is the variable
    // that was never assigned, and the cursor of it is loaded.
    if rt.dialect().a_text_that_is_not_a_number_is_a_zero()
        && let Value::Text(text) = value {
            return Ok(match crate::core_ops::parsing::the_number_at_the_start_of_a_text(text) {
                Some(Value::Int(number)) => number as f64,
                Some(Value::Float(number)) => number,
                _ => 0.0,
            });
        }
    match rt.number(value, line) {
        Ok(number) => Ok(number),
        Err(RuntimeFailure::Error(error)) => Err(error),
        Err(RuntimeFailure::Detailed(error, _)) => Err(error),
        Err(RuntimeFailure::Fatal(error)) => Err(error),
        Err(RuntimeFailure::Timeout(_)) => Err(RuntimeError {
            message: "the script ran out of time.".into(),
            line,
        }),
        Err(RuntimeFailure::Flow(_)) => Err(RuntimeError {
            message: "a number was expected.".into(),
            line,
        }),
        Err(RuntimeFailure::Thrown(_, _)) => Err(RuntimeError {
            message: "a number was expected.".into(),
            line,
        }),
    }
}

/// The convention and the type of the answer, read out of the last
/// parameter.
///
/// v2 writes the convention and the type of the answer in one string:
/// "CDecl Int", or "CDecl" alone, or the type alone. The word is still
/// split off in the v2.1, where the caller of `dll_call` ignores it: a
/// type list may leave it out and a written one has no effect.
pub(super) fn split_convention(text: &str) -> (Convention, &str, bool) {
    let trimmed = text.trim();
    let (head, tail) = match trimmed.split_once(char::is_whitespace) {
        Some((head, tail)) => (head, tail.trim()),
        None => (trimmed, ""),
    };
    if head.eq_ignore_ascii_case("cdecl") {
        return (Convention::Cdecl, tail, true);
    }
    if head.eq_ignore_ascii_case("stdcall") {
        return (Convention::Standard, tail, true);
    }
    (Convention::Standard, trimmed, false)
}

/// The variant that says the name is refused.
///
/// The variants below it belong to the handlers that answer a value, and
/// the ones from it up are the refusals: the reason of a refusal is
/// told from the variant of the row.
pub const REFUSAL: u8 = 100;

/// The reason the tree does not answer a name, when it does not.
///
/// The refusals are the names whose handler is the refusal, and the
/// variant of the row says which reason it is.
pub fn refusal_of(name: &str) -> Option<&'static str> {
    find(name).and_then(refusal_of_the)
}

/// The reason the tree does not answer a built-in, when it does not.
///
/// The refusal is told from the variant of the row, and the row may be
/// the one of any dialect.
pub fn refusal_of_the(builtin: &Builtin) -> Option<&'static str> {
    if builtin.variant < REFUSAL {
        return None;
    }
    Some(refusal_message(builtin.variant - REFUSAL))
}

/// The reason of a refusal.
///
/// The variant is the one of the row, without the offset of the
/// refusals.
pub(super) fn refusal_message(variant: u8) -> &'static str {
    match variant {
        0 => "this is a name of Windows, and this desktop is not Windows.",
        1 => "this runtime has no hotkeys yet.",
        2 => {
            "the clock of this runtime counts from an arbitrary origin, and it does not know the date."
        }
        3 => "this runtime is one script that ends when it ends, and it cannot do that.",
        4 => "this desktop cannot serve that with the files it has.",
        5 => {
            "the pointer and the keyboard of this runtime are the ones of the box, and they have no setting of that kind."
        }
        // The reason of a method: a name of a class that the tree does
        // not carry. The names of v2 that were in this slot were not
        // methods at all -- the tables that were read out of the binary
        // had them in a table of methods -- and the reason moved with
        // them.
        6 => "a method of this runtime is not bound to an object.",
        // The shape of the runtime: each name of the group says what it
        // wants, and the group of them is gone.
        8 => "this runtime runs one script in one thread, and it cannot make it critical.",
        9 => "this runtime runs one script in one thread, and it cannot start another.",
        10 => "this runtime cannot wait for a key to continue: the script ends when it ends.",
        11 => "this runtime is a script that ends when it ends, and it cannot be kept alive.",
        12 => "this runtime runs one script once, and it cannot run itself again.",
        13 => "this runtime cannot stop itself: it would never end.",
        14 => {
            "the lines are listed in a window of v2, and this runtime has no window to show them in."
        }
        15 => {
            "the variables are listed in a window of v2, and this runtime has no window to show them in."
        }
        16 => {
            "the question of the user is asked in a window of v2, and this runtime has no window to ask in."
        }
        17 => "the download is made by the desktop, and this desktop does not reach the network.",
        18 => {
            "the picture is read by the desktop, and this desktop does not read the images of the machine."
        }
        19 => {
            "the search of a picture is made by the desktop, and this desktop does not read the images of the machine."
        }
        21 => crate::settings::NO_TEXT_OF_A_WINDOW,
        23 => "the registry is a thing of Windows, and this runtime does not carry it.",
        // No name of the surface has this variant: the `ObjBindMethod` was
        // the last one, and it is carried now. The arm is the fallback of a
        // variant that the table does not have.
        _ => crate::dialect::NOT_CARRIED_YET,
    }
}

/// A name that this runtime carries, and cannot answer.
///
/// The variant says why: the name is shaped for Windows, it is a
/// hotkey, or it is a name of the script that this runtime does not
/// have. The script knows which name it called, so the reason names the
/// group and not the name.
///
/// No name of the v1 or of the v2 refuses at the load any more (the last
/// fifteen names that only the v1 has), and the handler is kept
/// for the next name that will need one: the surface has a state for it
/// and the reason of it is a row of the table of the built-ins.
#[allow(dead_code)]
pub(crate) fn not_carried(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let message = refusal_message(variant.saturating_sub(REFUSAL));
    Err(RuntimeError {
        message: message.to_string(),
        line,
    })
}

// -- the environment ---------------------------------------------------------------

/// `EnvGet`: the value of an environment variable.
pub(crate) fn env_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    // Measured on the binary of AutoHotkey v2.0.19: the
    // variable that the environment does not have is an empty text, and it is
    // not a failure. Measured on the binary of AutoHotkey v1.1.37.02 the `EnvGet` of a name that is not there leaves the output
    // empty, and the `ErrorLevel` is zero.
    let value = rt
        .desktop()
        .env_get(&name)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?
        .unwrap_or_default();
    Ok(Value::Text(value.into()))
}

/// `EnvSet`: set an environment variable, and answer its value.
pub(crate) fn env_set(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    let value = text_of(rt, values, 1);
    rt.desktop()
        .env_set(&name, &value)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Text(value.into()))
}

// -- the files of the disk ----------------------------------------------------------

/// `FileExist`: the attributes of the first entry that matches.
///
/// v2 answers with the attributes of the file and not with a number: a
/// file that is there is `A`, a folder is `D`, and a file that is not
/// there is the empty text.
///
/// Measured on the binary of v2.0.19 and:
/// the pattern may carry the wildcards `*` and `?`, and the answer is
/// the attributes of the first entry that matches, a folder among them.
pub(crate) fn file_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pattern = text_of(rt, values, 0);
    let attributes = crate::core_ops::runtime_ops::file_attributes_raw(rt, &pattern, line)?;
    Ok(Value::Text(attributes.concat().into()))
}

/// `DirExist`: the attributes of the first folder that matches.
///
/// The answer of v2 is `D` when it is there, and the empty text when it
/// is not. A file that matches the pattern is not a folder, and the
/// answer is the empty text.
pub(crate) fn dir_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pattern = text_of(rt, values, 0);
    let attributes = rt
        .desktop()
        .attributes_of_the_pattern(&pattern, "D")
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Text(attributes.concat().into()))
}

/// `FileDelete`: take a file away, or the files that a pattern names.
///
/// Measured on the binary of v2.0.19: the name may be a pattern
/// whose last part holds a `*`, which is any run of characters, and a `?`,
/// which is one character; a pattern that names no file is not a failure.
pub(crate) fn file_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = crate::files::the_name_of_a_file(values, 0, 1, "FileDelete", line)?;
    let files = if crate::files::is_a_pattern(&path) {
        crate::files::the_files_of_the_pattern(rt, &path, line)?
    } else {
        vec![path]
    };
    for file in files {
        rt.desktop()
            .delete_file(&file)
            .map_err(|reason| RuntimeError {
                message: reason,
                line,
            })?;
    }
    // Measured on the binary of v2.0.19: the answer of the
    // command is an empty text.
    Ok(Value::Text("".into()))
}

/// `DirCreate`: make a directory.
pub(crate) fn dir_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    rt.desktop()
        .create_dir(&path)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    // Measured on the binary of v2.0.19: the answer of the
    // command is an empty text.
    Ok(Value::Text("".into()))
}

/// `DirDelete`: take a directory away.
///
/// Measured on the binary of v2.0.19: the second parameter
/// is the recursion, and a folder that is not empty stays without it.
///
/// Measured on the binary of v2.0.19: the name answers
/// nothing -- `r := DirDelete("empty")` answers the empty text -- and the
/// folder that is not empty fails with "Failed" without the recursion.
pub(crate) fn dir_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    let recurse = crate::files::flag_of(values, 1, "DirDelete", line)?;
    rt.desktop()
        .dir_delete(&path, recurse)
        .map_err(|reason| RuntimeError {
            message: if rt.dialect().policy().runtime.dir_delete_preserves_os_reason {
                reason
            } else {
                "Failed".to_string()
            },
            line,
        })?;
    Ok(Value::Text("".into()))
}

/// `FileCreateShortcut(LinkFile, Target, WorkingDir, Args, Description, Icon,
/// IconNumber, Run)`: make a shortcut to a program.
///
/// Measured on the binary of v2.0.19: `FileCreateShortcut`
/// answers the empty text and makes the file, and it makes it even for a
/// target that is not there.
///
/// Measured on the binary of v2.0.33: the order of the parameters is the
/// one of the documentation -- the target is the first and the file of the
/// shortcut is the second -- and the shortcut key, the number of the icon
/// and the state of the window are the last three. The number of the icon
/// is one when the script does not name it, and the state of the window is
/// the one.
pub(crate) fn file_create_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = text_of(rt, values, 0);
    let shortcut = text_of(rt, values, 1);
    let working_directory = text_of(rt, values, 2);
    let arguments = text_of(rt, values, 3);
    let description = text_of(rt, values, 4);
    let icon = text_of(rt, values, 5);
    let shortcut_key = text_of(rt, values, 6);
    let icon_number = the_number_of(values, 7, 1);
    let run_state = the_number_of(values, 8, 1);
    rt.desktop()
        .create_shortcut(
            &target,
            &shortcut,
            &working_directory,
            &arguments,
            &description,
            &icon,
            &shortcut_key,
            icon_number,
            run_state,
        )
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// The shortcut key of the v2.1: the leading `^`, `!` and `+` are the
/// modifiers, and the rest is the key.
///
/// Measured on the source of the alpha (`source/script_autoit.cpp`, commit
/// `fe609385`): the modifiers are read one by one until the key, and a key
/// with no modifier is given Ctrl+Alt for the sake of the older scripts. A
/// key the tree does not know is left out, the way the shell gets no hotkey
/// when `TextToVK` answers zero. The answer is the canonical AHK spelling of
/// the combination, so that a desktop carrying a text can carry the
/// modifiers as well.
pub(crate) fn v21_shortcut_key(spelling: &str) -> String {
    let mut control = false;
    let mut alt = false;
    let mut shift = false;
    let mut rest = spelling;
    while let Some(first) = rest.chars().next() {
        // The last character is never a modifier: it is the key.
        let mut after = rest.chars();
        after.next();
        if after.next().is_none() {
            break;
        }
        match first {
            '^' => control = true,
            '!' => alt = true,
            '+' => shift = true,
            _ => break,
        }
        rest = &rest[first.len_utf8()..];
    }
    if !control && !alt && !shift {
        control = true;
        alt = true;
    }
    if crate::settings::key_code(rest) == 0 {
        return String::new();
    }
    let mut key = String::new();
    if control {
        key.push('^');
    }
    if alt {
        key.push('!');
    }
    if shift {
        key.push('+');
    }
    key.push_str(rest);
    key
}

/// `FileCreateShortcut` of the v2.1: the shortcut key is read as a
/// combination of modifiers and a key before it reaches the desktop.
pub(crate) fn v21_file_create_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let mut carried = values.to_vec();
    if let Some(key) = carried.get_mut(6) {
        *key = Value::Text(v21_shortcut_key(&key.to_text_in(rt)).into());
    }
    file_create_shortcut(rt, &carried, line, variant)
}

/// `FileGetShortcut(LinkFile, &OutTarget, &OutDir, &OutArgs, &OutDesc,
/// &OutIcon, &OutIconNum, &OutRun)`: read a shortcut back.
///
/// Measured on the binary of v2.0.19: all eight fields of a
/// shortcut `FileCreateShortcut` made come back -- target, working directory,
/// arguments, description, icon, icon number and run state. This tree reads
/// the `.desktop` file `FileCreateShortcut` wrote; the icon NUMBER and the run
/// state have no counterpart there, so those two answers are the empty text.
pub(crate) fn file_get_shortcut(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let shortcut = text_of(rt, values, 0);
    let (target, dir, args, desc, icon, icon_number, run) = rt
        .desktop()
        .read_shortcut(&shortcut)
        .map_err(|reason| desktop_failure(reason, line))?;
    let places: [(&str, Value); 7] = [
        ("target", Value::Text(target.into())),
        ("dir", Value::Text(dir.into())),
        ("args", Value::Text(args.into())),
        ("desc", Value::Text(desc.into())),
        ("icon", Value::Text(icon.into())),
        ("iconnum", Value::Text(icon_number.into())),
        ("run", Value::Text(run.into())),
    ];
    for (index, (name, value)) in places.iter().enumerate() {
        let at = index + 1;
        let Some(slot) = values.get(at) else {
            continue;
        };
        if matches!(slot, Value::Unset | Value::Skipped) {
            continue;
        }
        if !matches!(slot, Value::Reference(_)) {
            return Err(RuntimeError {
                message: format!(
                    "the {} of FileGetShortcut is written back, so parameter #{} wants a variable",
                    name,
                    at + 1
                ),
                line,
            });
        }
        rt.write_reference(slot, value.clone());
    }
    Ok(Value::Text("".into()))
}

// -- the pieces of a text ----------------------------------------------------------

/// `StrSplit`: the pieces of a text, cut at the delimiters.
///
/// v2 cuts the text where a delimiter is, and a delimiter is a literal: a
/// text is one delimiter and an array of texts is a set of them, and the
/// first one of them that is there wins. The characters to omit are cut
/// from the beginning and the end of every piece, and the number of the
/// pieces says how many times the text is cut: the rest of the text is
/// the last piece.
///
/// Measured on the binary of v2.0.19.
pub(crate) fn str_split(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let delimiters = the_delimiters(rt, values.get(1), line)?;
    let omit = text_of(rt, values, 2);
    // The number of the pieces is not there: there is no limit.
    let max = match values.get(3) {
        None => -1.0,
        Some(value) => value.to_number().unwrap_or(-1.0),
    };
    let pieces = the_pieces(&text, &delimiters, &omit, max);
    let values: Vec<Value> = pieces.into_iter().map(Value::text).collect();
    Ok(crate::classes::array::of_items(values))
}

/// The delimiters of a `StrSplit`: the literals the text is cut at.
///
/// v2 takes a text or an array of texts, and refuses anything else with
/// "Parameter #2 of StrSplit is invalid.". An array that is empty is
/// refused as well: the delimiters that are blank are a text that is
/// empty, and not an array with nothing in it.
pub(crate) fn the_delimiters(
    rt: &Runtime<'_>,
    value: Option<&Value>,
    line: u32,
) -> Result<Vec<String>, RuntimeError> {
    let invalid = || RuntimeError {
        message: "Parameter #2 of StrSplit is invalid.".into(),
        line,
    };
    match value {
        None => Ok(Vec::new()),
        Some(Value::List(items)) => {
            if items.is_empty() {
                return Err(invalid());
            }
            Ok(items.iter().map(|item| item.to_text_in(rt)).collect())
        }
        Some(value) => {
            // The array of the delimiters is a class of the runtime.
            if rt.class_of(value).as_deref() == Some("Array") {
                let items = crate::classes::array::the_items(value);
                if items.is_empty() {
                    return Err(invalid());
                }
                return items
                    .iter()
                    .map(|item| match item {
                        Value::Text(text) => {
                            if text.is_empty() {
                                Err(invalid())
                            } else {
                                Ok(text.to_string())
                            }
                        }
                        other => Err(RuntimeError {
                            message: crate::runtime::requires(
                                2,
                                "StrSplit",
                                TypeName::String,
                                other,
                            ),
                            line,
                        }),
                    })
                    .collect::<Result<Vec<String>, RuntimeError>>();
            }
            // The other objects are not delimiters.
            if matches!(value, Value::Object(_)) {
                return Err(invalid());
            }
            // A text that is empty is a blank delimiter: every character of
            // the text is a piece of its own.
            let text = value.to_text_in(rt);
            if text.is_empty() {
                return Ok(Vec::new());
            }
            Ok(vec![text])
        }
    }
}

/// The pieces of a text, cut at the delimiters.
///
/// The text is cut where a delimiter is, and the delimiters are tried in
/// the order they were given: the first one of them that is there wins.
/// The characters to omit are cut from the beginning and the end of every
/// piece. When the delimiters are blank every character of the text is a
/// piece of its own, and the characters to omit are not pieces at all.
pub(crate) fn the_pieces(text: &str, delimiters: &[String], omit: &str, max: f64) -> Vec<String> {
    // Truncate fractional MaxParts (e.g. `0.5` -> `0`) to match official v2.
    let max_whole = crate::math::trunc(max);
    if max_whole == 0.0 {
        return Vec::new();
    }
    // Blank delimiter: split into individual UTF-16 code units, preserving
    // omit chars inside the unsplit tail when `MaxParts` limits splits.
    if delimiters.is_empty() {
        let units = crate::text16::the_code_units_of(text);
        let limit = if max_whole >= 1.0 {
            max_whole as usize
        } else {
            0
        };
        let mut pieces: Vec<String> = Vec::new();
        let mut at = 0usize;
        while at < units.len() {
            if limit > 0 && pieces.len() + 1 == limit {
                let tail = crate::text16::the_text_of(&units[at..]);
                let trimmed = trim_the_omit(&tail, omit);
                if !trimmed.is_empty() {
                    pieces.push(trimmed);
                }
                return pieces;
            }
            let unit_str = crate::text16::the_text_of(&[units[at]]);
            at += 1;
            if !omit.is_empty() && unit_str.chars().all(|c| omit.contains(c)) {
                continue;
            }
            pieces.push(unit_str);
        }
        return pieces;
    }
    // Measured on the binary of v2.0.19: a text that is empty
    // has no piece at all, and the piece that is empty is not a piece.
    if text.is_empty() {
        return Vec::new();
    }
    // The number of the pieces says how many times the text is cut: the
    // rest of the text is the last piece.
    let cuts = if max >= 1.0 { (max as usize).saturating_sub(1) } else { 0 };
    let mut pieces: Vec<String> = Vec::new();
    let mut rest = text;
    let mut made = 0;
    while let Some((at, length)) = the_first_delimiter(rest, delimiters) {
        if max > 0.0 && made >= cuts {
            pieces.push(trim_the_omit(rest, omit));
            return pieces;
        }
        pieces.push(trim_the_omit(&rest[..at], omit));
        rest = &rest[at + length..];
        made += 1;
    }
    pieces.push(trim_the_omit(rest, omit));
    pieces
}

/// Where the text is cut: the place of the first delimiter that is there,
/// and how long it is.
///
/// The delimiters are tried in the order they were given, and the first
/// one of them that is there wins.
pub(super) fn the_first_delimiter(text: &str, delimiters: &[String]) -> Option<(usize, usize)> {
    let mut found: Option<(usize, usize)> = None;
    for delimiter in delimiters {
        if delimiter.is_empty() {
            continue;
        }
        let Some(at) = text.find(delimiter.as_str()) else {
            continue;
        };
        match found {
            // The one that is there first wins, and the order of the
            // delimiters decides between the ones that are at the same
            // place: the first of them is the one that is kept.
            Some((first, _)) if first <= at => continue,
            _ => found = Some((at, delimiter.len())),
        }
    }
    found
}

/// The text without the characters to omit at its beginning and its end.
pub(crate) fn trim_the_omit(text: &str, omit: &str) -> String {
    if omit.is_empty() {
        return text.to_string();
    }
    let mut start = 0;
    while start < text.len() {
        let Some(character) = text[start..].chars().next() else {
            break;
        };
        if !omit.contains(character) {
            break;
        }
        start += character.len_utf8();
    }
    let mut end = text.len();
    while end > start {
        let Some(character) = text[..end].chars().next_back() else {
            break;
        };
        if !omit.contains(character) {
            break;
        }
        end -= character.len_utf8();
    }
    text[start..end].to_string()
}

/// `SplitPath`: the pieces of a path.
///
/// v2 writes the pieces into the variables of the caller, and it
/// answers with nothing. The pieces are the name of the file, the
/// directory, the extension, the name without the extension and the
/// drive.
pub(crate) fn split_path(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_argument(rt, "SplitPath", values, 0, line)?;
    let pieces = split_the_path(&path);
    for (index, piece) in pieces.into_iter().enumerate() {
        let Some(value) = values.get(index + 1) else {
            continue;
        };
        // A parameter that the caller left out is a hole: the piece that
        // would go there is not written, and the piece keeps the place
        // that it has in the order.
        //
        // Measured on the binary of v2.0.33: the
        // `SplitPath "C:\tmp\a.txt",,, &e` writes "txt" into the `e`, and
        // the `SplitPath "C:\tmp\a.txt",,,,, &dr` writes "C:" into the
        // `dr`: the holes are skipped, and the hole is not a failure.
        if matches!(value, Value::Unset) {
            continue;
        }
        // The pieces are written into the variables of the caller, and
        // those are given by reference.
        if !is_writable_reference(rt, value) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    index + 2,
                    "SplitPath",
                    "a variable reference",
                    value,
                ),
                line,
            });
        }
        rt.write_reference(value, Value::Text(piece.into()));
    }
    Ok(Value::Text("".into()))
}

/// Whether `value` is accepted as an output variable reference by built-ins
/// (`VarRef`, plus `PropRef` in v2.1+).
pub(super) fn is_writable_reference(rt: &Runtime<'_>, value: &Value) -> bool {
    matches!(value, Value::Reference(_))
        || (rt.dialect().the_struct_keyword_is_known()
            && matches!(value, Value::Object(object) if object.borrow().class.eq_ignore_ascii_case("propref")))
}

/// The pieces of a path, the way v2 cuts it.
///
/// The name of the file, the directory, the extension, the name
/// without the extension and the drive. A path of a file is cut at the
/// backslash and a URL at the slash, and v2 keeps that difference: the
/// backslash is the separator of a file and the slash is the one of a
/// URL.
pub(crate) fn split_the_path(path: &str) -> [String; 5] {
    // A URL: the drive is the scheme and the host.
    if let Some(at) = path.find("://") {
        let scheme = &path[..at];
        let rest = &path[at + 3..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        let drive = format!("{scheme}://{}", &rest[..host_end]);
        let tail = &rest[host_end..];
        let separator = tail.rfind('/');
        let name = match separator {
            Some(at) => tail[at + 1..].to_string(),
            None => tail.to_string(),
        };
        let directory = match separator {
            Some(at) => format!("{drive}{}", &tail[..at]),
            None => drive.clone(),
        };
        let (stem, extension) = the_extension(&name);
        return [name, directory, extension, stem, drive];
    }
    // A file: the drive is the letters and the colon, or the server of
    // a share. The drive is cut off the path first: the name of v2 does
    // not carry it, and a path with a drive and no backslash keeps the
    // slash in the name.
    let (drive, rest) = the_drive_and_the_rest_of_a_path(path);
    let separator = rest.rfind(SEPARATOR);
    let name = match separator {
        Some(at) => rest[at + 1..].to_string(),
        None => rest.to_string(),
    };
    // Without a separator the name is the whole path after the drive,
    // and the directory is the drive alone.
    let directory = match separator {
        Some(at) => format!("{drive}{}", &rest[..at]),
        None => drive.clone(),
    };
    let (stem, extension) = the_extension(&name);
    [name, directory, extension, stem, drive]
}

/// The separator of the paths of this platform.
///
/// WHY: the paths of the machine that runs the tree are the paths of that
/// machine, and the separator of a path of a Unix machine is the slash.
/// The official only runs on Windows, where the separator of a file is the
/// backslash: measured on the binary of the v2.0.33, `SplitPath
/// "C:/tmp/a.txt"` puts the whole tail in the name -- the slash is not a
/// separator there.
#[cfg(target_os = "windows")]
const SEPARATOR: char = '\\';
#[cfg(not(target_os = "windows"))]
const SEPARATOR: char = '/';

/// The drive of a path, and the path without it.
///
/// WHY: a drive is a thing of Windows, and a Unix path has none. A path of
/// a Unix machine may have a colon in it -- "/tmp/a:b" is a file -- and the
/// colon is not a drive.
pub(super) fn the_drive_and_the_rest_of_a_path(path: &str) -> (String, &str) {
    #[cfg(target_os = "windows")]
    {
        if let Some(rest) = path.strip_prefix("\\\\") {
            let end = rest.find('\\').unwrap_or(rest.len());
            return (format!("\\\\{}", &rest[..end]), &rest[end..]);
        }
        if path.len() >= 2 && path.as_bytes()[1] == b':' {
            return (path[..2].to_string(), &path[2..]);
        }
    }
    (String::new(), path)
}

/// The name of a file without its extension, and the extension.
///
/// A dot that opens the name is not one: the name of a file that
/// begins with one has no extension.
pub(super) fn the_extension(name: &str) -> (String, String) {
    // Measured live on v1.1.37.02, v2.0.33, and v2.1-alpha.40:
    // dotfiles split at the leading dot (`.gitignore` -> `("", "gitignore")`,
    // `..` -> `(".", "")`, `file.` -> `("file", "")`).
    match name.rfind('.') {
        Some(at) => (name[..at].to_string(), name[at + 1..].to_string()),
        None => (name.to_string(), String::new()),
    }
}

// -- the objects -------------------------------------------------------------------

/// The text of an argument, when it is a text.
///
/// A reference is not a text, and the built-in that wants one says
/// which parameter got it.
pub(super) fn text_argument(
    rt: &Runtime<'_>,
    name: &str,
    values: &[Value],
    index: usize,
    line: u32,
) -> Result<String, RuntimeError> {
    match values.get(index) {
        None => Ok(String::new()),
        // Measured on the binary of v2.0.19: the absent value is
        // no argument, and the text of no argument is the empty text.
        Some(Value::Unset) => Ok(String::new()),
        Some(Value::Reference(_)) => Err(RuntimeError {
            message: format!(
                "Parameter #{} of {} requires a String, but received a VarRef.",
                index + 1,
                name
            ),
            line,
        }),
        Some(value) => Ok(rt.the_text_of(value)),
    }
}

/// `ObjBindMethod`: the function that calls the method of an object.
///
/// Measured on the binary of AutoHotkey v2.0.19: the value is
/// of the class `BoundFunc`, and the call of it calls the method of the
/// object with the object as its `this`. The name of the method is not
/// checked when the value is made: the `ObjBindMethod(t, "Nope")` is made,
/// and the call of it fails.
///
/// The v1 makes the binding too, and it refuses the call of the name that
/// holds it: the v1 does not know that the name is a function.
pub(crate) fn obj_bind_method(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let object = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    if !matches!(object, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjBindMethod", TypeName::Object, &object),
            line,
        });
    }
    let method = if matches!(values.get(1), None | Some(Value::Unset | Value::Skipped)) {
        "Call".to_string()
    } else {
        text_of(rt, values, 1)
    };
    // The arguments that come after the name are bound: they go before the
    // arguments of the call.
    let bound = values.get(2..).map(|rest| rest.to_vec()).unwrap_or_default();
    Ok(crate::core_ops::runtime_ops::obj_bind_method_raw(
        rt, object, method, bound,
    ))
}

/// `HasProp`: whether an object has a property.
pub(crate) fn has_prop(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let name = text_of(rt, values, 1);
    // Measured on the binary of v2.0.19: a value that is
    // not an object has no property, and the answer is zero and not a
    // refusal. The one property that every value has is its class.
    if !matches!(target, Value::Object(_)) {
        if rt.dialect().the_object_has_the_methods_of_the_base_object()
            && matches!(
                target,
                Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Reference(_)
            )
        {
            return rt.base_object(&target, "hasprop", &[Value::Text(name.into())], line);
        }
        return Ok(Value::Int(if name.eq_ignore_ascii_case("__class") {
            1
        } else {
            0
        }));
    }
    // A class is not an instance of itself: the question is about the
    // class, and the properties of the instances are not its own.
    if rt.class_name_of(&target).is_some() {
        return rt.base_object(&target, "hasprop", &[Value::Text(name.into())], line);
    }
    rt.own_method(&target, "hasprop", &[Value::Text(name.into())], line)
}

/// `HasMethod`: whether an object has a method.
pub(crate) fn has_method(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let name_omitted = matches!(values.get(1), None | Some(Value::Unset | Value::Skipped));
    // The third parameter of v2 is the number of parameters that would
    // be passed to the method, and the tree asks the method whether it
    // could take them.
    let count = match values.get(2) {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(value) => Some(value.to_number().unwrap_or(0.0)),
    };
    // When `Name` is omitted, pass `Value::Unset` so `base_object` can
    // distinguish omitted `Name` from an explicit `"Call"`.
    let mut arguments = Vec::new();
    if name_omitted {
        arguments.push(Value::Unset);
    } else {
        arguments.push(Value::Text(text_of(rt, values, 1).into()));
    }
    if let Some(count) = count {
        arguments.push(Value::Int(count as i64));
    }
    // A value that is not an object has no method, and the answer is zero.
    if !matches!(target, Value::Object(_)) {
        if rt.dialect().the_object_has_the_methods_of_the_base_object()
            && matches!(
                target,
                Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Reference(_)
            )
        {
            return rt.base_object(&target, "hasmethod", &arguments, line);
        }
        return Ok(Value::Int(0));
    }
    if rt.class_name_of(&target).is_some() {
        return rt.base_object(&target, "hasmethod", &arguments, line);
    }
    rt.own_method(&target, "hasmethod", &arguments, line)
}

/// `GetMethod`: the method of an object, as a value.
pub(crate) fn get_method(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let name_omitted = matches!(values.get(1), None | Some(Value::Unset | Value::Skipped));
    let name = if name_omitted {
        "Call".to_string()
    } else {
        text_of(rt, values, 1)
    };
    // The third parameter of v2 is the number of parameters that would
    // be passed to the method.
    let count = match values.get(2) {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(value) => Some(value.to_number().unwrap_or(0.0)),
    };
    let mut arguments = vec![Value::Text(name.into())];
    if let Some(count) = count {
        arguments.push(Value::Int(count as i64));
    }
    if !matches!(target, Value::Object(_))
        && rt.dialect().the_object_has_the_methods_of_the_base_object()
        && matches!(
            target,
            Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Reference(_)
        )
    {
        return rt.base_object(&target, "getmethod", &arguments, line);
    }
    if rt.class_name_of(&target).is_some() {
        return rt
            .the_static_method(&target, &arguments, line)
            .map_err(|failure| crate::runtime::as_error(failure, line));
    }
    rt.own_method(&target, "getmethod", &arguments, line)
}

/// `HasBase`: whether the base of an object is another object.
pub(crate) fn has_base(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let base = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    // Measured on the binary of v2.0.19: the base is an
    // object, and the refusal of a base that is not one comes before the
    // question of the object itself.
    if !matches!(base, Value::Object(_)) {
        return Err(RuntimeError {
            message: format!(
                "Expected an object but got {}.",
                crate::runtime::the_kind_of(&base)
            ),
            line,
        });
    }
    // A value that is not an object has no base, and the answer is zero.
    if !matches!(target, Value::Object(_)) {
        if rt.dialect().the_object_has_the_methods_of_the_base_object()
            && matches!(
                target,
                Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Reference(_)
            )
        {
            return rt.base_object(&target, "hasbase", &[base], line);
        }
        return Ok(Value::Int(0));
    }
    rt.own_method(&target, "hasbase", &[base], line)
}

/// Per-parameter `IsByRef` / `IsOptional` flags for built-in `Func` values.
pub(crate) fn builtin_param_flags(name: &str, min: u8, max: u32, v2_1: bool) -> Vec<Value> {
    let lower = name.to_lowercase();
    let byref: &[usize] = match lower.as_str() {
        "caretgetpos" => &[1, 2],
        "controlgetpos" => &[1, 2, 3, 4],
        "filegetshortcut" => &[2, 3, 4, 5, 6, 7, 8],
        "imagesearch" => &[1, 2],
        "issetref" => &[1],
        "monitorget" | "monitorgetworkarea" => &[2, 3, 4, 5],
        "mousegetpos" => &[1, 2, 3, 4],
        "pixelsearch" => &[1, 2],
        "regexmatch" => &[3],
        "regexreplace" => &[4],
        "run" => &[4],
        "runwait" => {
            if v2_1 {
                &[]
            } else {
                &[4]
            }
        }
        "splitpath" => &[2, 3, 4, 5, 6],
        "strreplace" => &[5],
        "varsetstrcapacity" => &[1],
        "wingetclientpos" | "wingetpos" => &[1, 2, 3, 4],
        _ => &[],
    };
    let early_opt: &[usize] = if v2_1 {
        match lower.as_str() {
            "controlgetpos" => &[1, 2, 3, 4],
            "imagesearch" | "pixelsearch" => &[1, 2],
            _ => &[],
        }
    } else {
        &[]
    };
    let count = (max.min(32)) as usize;
    let mut flags = Vec::with_capacity(count);
    for idx in 1..=count {
        let is_byref = byref.contains(&idx);
        let is_opt = idx > min as usize || early_opt.contains(&idx);
        flags.push(Value::Int((is_byref as i64) | ((is_opt as i64) << 1)));
    }
    flags
}

/// `IsSetRef`: whether a variable holds a value.
///
/// v2 takes the variable by reference and answers one when the variable
/// is set and zero when it is not. A variable that was never given a
/// value is not set, and the reference to it is still a reference.
pub(crate) fn is_set_ref(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "IsSetRef"),
            line,
        });
    };
    // Measured on v2.1-alpha.40: `IsSetRef` strictly requires a `VarRef`,
    // refusing `PropRef` with `TypeError: Parameter #1 of IsSetRef requires a VarRef, but received a PropRef.`.
    if rt.dialect().the_struct_keyword_is_known()
        && !rt.dialect().is_keysharp()
        && matches!(value, Value::Object(object) if object.borrow().class.eq_ignore_ascii_case("propref"))
    {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(1, "IsSetRef", "a VarRef", value),
            line,
        });
    }
    let Value::Reference(reference) = value else {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(
                1,
                "IsSetRef",
                "a variable reference",
                value,
            ),
            line,
        });
    };
    Ok(Value::Int(rt.read_reference(reference).is_some() as i64))
}

// -- the keys ----------------------------------------------------------------------

/// `SendMode`: how the keys are sent.
///
/// The keys of this runtime go through the keyboard of the box, one at
/// a time, and that is the mode of the box. The other modes of v2 are
/// the ones of Windows.
pub(crate) fn send_mode(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The mode of v2 is the way the keys are sent, and the machine of
    // the tree has one way: the keyboard.
    //
    // Measured on the binary of v2.0.33: the `SendMode`
    // answers the name of the mode -- "Input" -- and the "Event" and the
    // "Play" are accepted and give the same name. A mode that is not one
    // of the three is refused with "Parameter #1 of SendMode is invalid.".
    let mode = text_of(rt, values, 0).to_lowercase();
    match mode.as_str() {
        "input" | "event" | "play" => {
            rt.note("the keys go through the keyboard of the box, one at a time");
            Ok(Value::Text("Input".into()))
        }
        _ => Err(RuntimeError {
            message: "Parameter #1 of SendMode is invalid.".into(),
            line,
        }),
    }
}

/// The gap between the reads of the state of a key while a wait goes on.
pub(super) const KEY_POLL_MS: u64 = 10;

/// The handle of a window, the way the dialect writes it.
///
/// The v1 writes it as a hexadecimal text -- the "0x77c0f70" -- and the
/// v2 writes it as a number.
///
/// Measured on the binary of v1.1.37.02: the handle is stored as a
/// hexadecimal text, "for backward compatibility, tradition, and the fact
/// that operations involving HWNDs tend not to be nearly as
/// performance-critical as pure-math expressions" (source/var.cpp of
/// v1.1.37.02, `Var::AssignHWND`, and the `HwndToString` of
/// source/util.h).
pub(crate) fn the_handle_of_the_machine(rt: &Runtime<'_>, handle: i64) -> Value {
    if rt.dialect().policy().runtime.hwnd_answers_hex_string {
        Value::Text((format!("0x{handle:x}")).into())
    } else {
        Value::Int(handle)
    }
}

/// `KeyWait`: wait for a key to be up, or to go down.
///
/// Measured on the binary of v1.1.37.02: the wait is for the key to be
/// released -- the "D" of the second parameter waits for it to go down
/// -- and the "T" of it is the timeout in seconds. The wait without a
/// timeout does not end, and the `ErrorLevel` is one when it ran out.
///
/// Measured on the binary of v1.1.37.02: the `KeyWait, a` of a key that
/// is not down ends at once, and the `KeyWait, a, D, T1` of a key that
/// does not go down ends after the second of the timeout, with the
/// `ErrorLevel` of one.
///
/// The state of the key is the one that the machine reads, the same one
/// that the `GetKeyState` reads: the "L" of the v1 asks for the logical
/// state -- the state of the key as the script sees it -- and the tree
/// does not keep it apart from the physical one.
///
/// The wait lets the timers of the script run, the way the wait of the
/// v1 does.
pub(crate) fn key_wait(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    let options = text_of(rt, values, 1);
    if crate::keys::resolve_name(&name).is_err() {
        return Err(RuntimeError {
            message: "Parameter #1 of KeyWait is invalid.".to_string(),
            line,
        });
    }
    // The "D" waits for the key to go down; the default waits for it to
    // come up. The "L" polls logical state rather than physical hook state.
    let upper = options.to_ascii_uppercase();
    let wait_for_keydown = upper.contains('D');
    let logical = upper.contains('L');
    // The "T" is the timeout in seconds: the number that comes after it.
    let timeout = the_timeout_of_the_key_wait(rt, &options, line)?;
    let start = rt.now_ms();
    // The `ErrorLevel` is zero while the wait goes on.
    rt.set_the_error_level(Value::Text("0".into()));
    let mut timed_out = false;
    loop {
        let down = if logical {
            rt.desktop().key_is_down(&name)
        } else {
            rt.desktop().key_is_down_physical(&name)
        }
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
        // The key is in the state that is waited for: the wait is over.
        if down == wait_for_keydown {
            break;
        }
        // The timeout ran out: the `ErrorLevel` is one.
        if let Some(millis) = timeout {
            let left = millis.saturating_sub(rt.now_ms() - start);
            if left == 0 {
                rt.set_the_error_level(Value::Text("1".into()));
                timed_out = true;
                break;
            }
            // The wait does not go past the timeout.
            rt.the_run_waits_for(left.min(KEY_POLL_MS), line)
                .map_err(|failure| crate::runtime::as_error(failure, line))?;
            continue;
        }
        rt.the_run_waits_for(KEY_POLL_MS, line)
            .map_err(|failure| crate::runtime::as_error(failure, line))?;
    }
    if rt.dialect().policy().runtime.key_wait_legacy_return_and_negative_timeout {
        Ok(Value::Text("".into()))
    } else {
        Ok(Value::Int(if timed_out { 0 } else { 1 }))
    }
}

/// The timeout of the `KeyWait`, in milliseconds.
///
/// The "T" of the options of the command is the timeout in seconds, and
/// the number that comes after it is the one that the v1 reads: the
/// "T1" is a second, and the "T" alone is a timeout that is over.
///
/// Measured on the binary of AutoHotkey v2.0.19: a timeout that is
/// negative is refused with "Parameter #2 of KeyWait is invalid.". The
/// v1 has no refusal for it: the wait is over at once.
pub(super) fn the_timeout_of_the_key_wait(
    rt: &Runtime<'_>,
    options: &str,
    line: u32,
) -> Result<Option<u64>, RuntimeError> {
    let upper = options.to_ascii_uppercase();
    let Some(at) = upper.find('T') else {
        // The wait without a timeout does not end.
        return Ok(None);
    };
    let rest = &options[at + 1..];
    let seconds = match crate::core_ops::parsing::the_number_at_the_start_of_a_text(rest) {
        Some(Value::Int(number)) => number as f64,
        Some(Value::Float(number)) => number,
        _ => 0.0,
    };
    if seconds < 0.0
        && !rt
            .dialect()
            .policy()
            .runtime
            .key_wait_legacy_return_and_negative_timeout
    {
        return Err(RuntimeError {
            message: "Parameter #2 of KeyWait is invalid.".to_string(),
            line,
        });
    }
    // A timeout that is over is a timeout that is over.
    Ok(Some(if seconds < 0.0 {
        0
    } else {
        (seconds * 1000.0) as u64
    }))
}

// -- the timers ---------------------------------------------------------------------

/// `SetTimer`: a function of the script that runs between the statements.
///
/// The runtime is one thread, so the timer is not a thread of its own:
/// it runs between the statements of the script, and its budget is the
/// budget of the script.
pub(crate) fn set_timer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let omitted = matches!(values.first(), None | Some(Value::Unset | Value::Skipped));
    let (name, function) = if omitted {
        if let Some((cur_name, cur_fn)) = rt.current_timer().cloned() {
            (cur_name, cur_fn)
        } else {
            return Err(RuntimeError {
                message: "Parameter #1 of SetTimer must not be omitted in this case.".to_string(),
                line,
            });
        }
    } else {
        let first = values.first().expect("not omitted");
        (
            crate::core_ops::runtime_ops::the_name_of_the_timer(first),
            crate::core_ops::runtime_ops::the_function_of_the_timer(first),
        )
    };
    let priority = number_of(values, 2) as i64;
    let off = if values.len() > 1 {
        let asked = values[1].to_text_in(rt);
        let asked = asked.trim();
        asked.eq_ignore_ascii_case("off") || asked.eq_ignore_ascii_case("delete")
    } else {
        false
    };
    let period = match values.get(1) {
        None | Some(Value::Unset) | Some(Value::Skipped) => 250.0,
        Some(_) => number_of(values, 1),
    };
    crate::core_ops::runtime_ops::apply_timer_raw(
        rt,
        &name,
        function.as_ref(),
        off,
        period,
        priority,
    );
    Ok(Value::Int(1))
}

// -- the sound ---------------------------------------------------------------------

/// `SoundBeep`: a tone of a frequency, for a number of milliseconds.
///
/// The frequency of v2 is between 37 and 32767, and it is 523 when the
/// script does not say. The duration is in milliseconds, and it is 150
/// when the script does not say.
pub(crate) fn sound_beep(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let frequency = match values.first() {
        Some(value) => value.to_number().unwrap_or(523.0),
        None => 523.0,
    };
    let duration = match values.get(1) {
        Some(value) => value.to_number().unwrap_or(150.0),
        None => 150.0,
    };
    crate::core_ops::runtime_ops::sound_beep_ms(rt, frequency, duration, line)?;
    Ok(Value::Int(1))
}

/// `SoundPlay`: a sound file.
///
/// The volume, the speed and the pitch of the v2 come in, and the box
/// plays the file as it is: the volume and the pitch are of the sound
/// that the machine plays, and there is no sound here to change.
///
/// Measured on the binary of v2.0.33: the `SoundPlay("zzz.wav",
/// 50)` is refused with "Failed", and the `SoundPlay("zzz.wav")` gives
/// the same refusal.
pub(crate) fn sound_play(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    if path.is_empty() {
        return Err(RuntimeError {
            message: "the sound file is missing.".into(),
            line,
        });
    }
    // The sound that the machine does not play is refused with "Failed",
    // which is the word of the v2 -- and not with the reason of the box.
    rt.desktop()
        .sound_play(&path)
        .map_err(|_| RuntimeError {
            message: "Failed".into(),
            line,
        })?;
    Ok(Value::Int(1))
}

/// `SoundGetVolume`: the volume of a device, in percent.
///
/// The component of the v2 is a part of the device -- the master, the
/// microphone -- and the empty text is the master of the device.
///
/// Measured on the binary of v2.0.33: the
/// `SoundGetVolume("Microphone")` answers the volume of the microphone,
/// the `SoundGetVolume("Master")` is refused with "Component not found"
/// and the `SoundGetVolume("1")` is refused with "Component doesn't
/// support this control type".
///
/// The device that does not exist is refused with "Device not found".
pub(crate) fn sound_get_volume(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let component = component_of(rt, values, 0).map_err(|message| RuntimeError { message, line })?;
    let device = device_of(rt, values, 1);
    let volume = rt
        .desktop()
        .sound_volume(&device, &component)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Float(volume))
}

/// `SoundSetVolume`: the volume of a device, in percent.
///
/// The setting of v2 is a percentage between -100 and 100, and a sign
/// in front of it adjusts the volume instead of setting it.
pub(crate) fn sound_set_volume(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let setting = text_of(rt, values, 0);
    let (adjust, number) = match setting.strip_prefix('+') {
        Some(rest) => (true, rest.to_string()),
        None => match setting.strip_prefix('-') {
            Some(rest) => (true, format!("-{rest}")),
            None => (false, setting.clone()),
        },
    };
    let number: f64 = number.trim().parse().map_err(|_| RuntimeError {
        message: format!(
            "the volume of a device is a percentage between -100 and 100, and {setting:?} is not one."
        ),
        line,
    })?;
    if !(-100.0..=100.0).contains(&number) {
        return Err(RuntimeError {
            message: "the volume of a device is a percentage between -100 and 100.".into(),
            line,
        });
    }
    let component = component_of(rt, values, 1).map_err(|message| RuntimeError { message, line })?;
    let device = device_of(rt, values, 2);
    if adjust {
        let current = rt
            .desktop()
            .sound_volume(&device, &component)
            .map_err(|e| desktop_failure(e, line))?;
        let wanted = (current + number).clamp(0.0, 100.0);
        rt.desktop()
            .sound_set_volume(&device, &component, wanted)
            .map_err(|e| desktop_failure(e, line))?;
    } else {
        rt.desktop()
            .sound_set_volume(&device, &component, number)
            .map_err(|e| desktop_failure(e, line))?;
    }
    Ok(Value::Int(1))
}

/// `SoundGetMute`: whether a device is muted.
pub(crate) fn sound_get_mute(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let component = component_of(rt, values, 0).map_err(|message| RuntimeError { message, line })?;
    let device = device_of(rt, values, 1);
    let muted = rt
        .desktop()
        .sound_muted(&device, &component)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(muted as i64))
}

/// `SoundSetMute`: mute a device, or unmute it.
///
/// The setting of v2 is 1 to mute, 0 to unmute, and -1 to turn the
/// mute of the device around.
pub(crate) fn sound_set_mute(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(setting) = values.first().and_then(Value::to_number) else {
        return Err(RuntimeError {
            message: "Parameter #1 of SoundSetMute is invalid.".to_string(),
            line,
        });
    };
    if !(-1.0..=1.0).contains(&setting) {
        return Err(RuntimeError {
            message: "the mute of a device is 1, 0 or -1.".into(),
            line,
        });
    }
    let component = component_of(rt, values, 1).map_err(|message| RuntimeError { message, line })?;
    let device = device_of(rt, values, 2);
    let muted = if setting < 0.0 {
        let current = rt
            .desktop()
            .sound_muted(&device, &component)
            .map_err(|e| desktop_failure(e, line))?;
        !current
    } else {
        setting != 0.0
    };
    rt.desktop()
        .sound_set_muted(&device, &component, muted)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(1))
}

/// The component of the sound that the script asks about.
///
/// v2 names a part of a device -- the master volume, the microphone --
/// and the box has one volume per device: the master one. A component
/// that is not the master fails with the reason.
/// The component that the script asks about.
///
/// The v2 does not take the named component: measured on the binary of
/// v2.0.33, the `SoundGetVolume("Master")` answers
/// `Component not found`, and the same holds for `Microphone`, `Line
/// in` and `Speakers`.
///
/// The numeric component is the place of the component in the list of
/// the connectors of the device, and the volume is not a component:
/// measured on the binary of v2.0.33, the
/// `SoundGetVolume("1")` answers `Component doesn't support this
/// control type`, and the `SoundGetVolume("2")` answers `Component not
/// found`.
///
/// The tree does not enumerate the connectors of the device, and so the
/// numeric component is never resolved: the first is the one that exists
/// and has no volume control, and the others do not exist.
///
/// The component that is not written is the master volume of the
/// device, and it is what the v2 answers.
pub(super) fn component_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> Result<String, String> {
    let component = match values.get(index) {
        Some(value) => rt.the_text_of(value),
        None => return Ok(String::new()),
    };
    if component.is_empty() {
        return Ok(String::new());
    }
    // The numeric component is the place of the component in the list of
    // the components of the device, and the box looks for it by the
    // number: measured on the binary of v2.0.33, the
    // `SoundGetVolume("1")` is the first component of the topology.
    //
    // The named component is a part of the device, and the box looks for
    // it by its kind.
    Ok(component)
}

/// The device that the script asks about.
///
/// v2 names a device by its name or by its number. The device of the
/// system is the empty name, and a number is the place of the device
/// in the list of every device of the machine.
///
/// The shape is the one of the v2.0.33, read in its source
/// (`source/lib/sound.cpp` of the reference tree): the number of the
/// device is a number -- the place of it in the list -- and the name of
/// it is a name, which may carry the number of the device among the
/// devices of that name after a colon.
pub(super) fn device_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> String {
    match values.get(index) {
        Some(Value::Int(number)) => number.to_string(),
        Some(value) => rt.the_text_of(value),
        None => String::new(),
    }
}

// -- the suspend and the pause ----------------------------------------------------

/// The number of `Suspend` and of `Pause`: on, off, or the toggle of the
/// omitted one.
///
/// Measured on the binary of v2.0.19: the parameter is a Number,
/// and a text is the TypeError "Parameter #1 of Suspend requires a Number, but
/// received a String." with the text in the `Extra` -- "On", "Off" and
/// "Toggle" are not taken. The number one turns the state on, the zero turns
/// it off, and the minus one toggles, the way the omitted parameter toggles.
/// Any other number is "Parameter #1 of <name> is invalid." with the number in
/// the `Extra`: `Suspend 2` answers it.
pub(super) fn the_on_or_off_of_a_command(
    values: &[Value],
    name: &str,
    line: u32,
) -> Result<Option<bool>, RuntimeError> {
    let Some(value) = values.first() else {
        return Ok(None);
    };
    match token_to_int64(value) {
        1 => Ok(Some(true)),
        0 => Ok(Some(false)),
        -1 => Ok(None),
        _ => Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        }),
    }
}

/// `Suspend`: the hotkeys of the script off, or on.
///
/// The answer is the empty text, and the command is observable through
/// `A_IsSuspended` and through the enabled flag of the hotkey table: the
/// runner has no keyboard, so no hotkey fires here, and a test reads the
/// table instead.
pub(crate) fn suspend(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match the_on_or_off_of_a_command(values, "Suspend", line)? {
        Some(suspended) => rt.set_suspended(suspended),
        None => {
            let now = rt.is_suspended();
            rt.set_suspended(!now);
        }
    }
    Ok(Value::Text("".into()))
}

/// `Pause`: the script paused, or not.
///
/// Measured on the binary of v2.0.19: the shapes of the
/// parameter are the ones of `Suspend`, and the answer is the empty text. A
/// `Pause` with no parameter pauses the *current thread* of the binary, which
/// waits for a key and hangs a script that has no keyboard -- the tree keeps a
/// state instead, and says so in `A_IsPaused`.
pub(crate) fn pause(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match the_on_or_off_of_a_command(values, "Pause", line)? {
        Some(paused) => rt.set_paused(paused),
        None => {
            let now = rt.is_paused();
            rt.set_paused(!now);
        }
    }
    Ok(Value::Text("".into()))
}

// -- the script ---------------------------------------------------------------------

/// `Exit` and `ExitApp`: stop the script.
///
/// The code is kept and the script stops at the end of the statement
/// it was asked in, the way the statement of the same name stops it.
pub(crate) fn exit_script(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let code = number_of(values, 0) as i32;
    Ok(crate::core_ops::runtime_ops::exit_script_code(rt, code))
}

/// `OnExit`: the function the script asks to run when it ends.
///
/// The runtime is one script that ends when it ends, and the end is the
/// moment the runtime knows: the function runs then, whatever the reason
/// the script ended -- the end of the last statement, the code it asked to
/// stop with, or the error that stopped it.
///
/// The callback is a function object, and its prototype has to take the two
/// parameters of v2: the reason of the exit and the code.
pub(crate) fn on_exit(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let callback = rt.the_callback(values.first(), "OnExit", line)?;
    // The order of the callbacks: 1 calls it after the ones that are
    // registered, -1 before them, and 0 does not call it at all.
    match the_order(values.get(1), "OnExit", line)? {
        1 => rt.set_exit_callback_value(callback),
        -1 => {
            rt.set_exit_callback_value(callback.clone());
            rt.order_exit_callback_value(&callback, true);
        }
        0 => rt.remove_exit_callback_value(&callback),
        _ => {
            return Err(RuntimeError {
                message: format!(
                    "{}\n     Specifically: {}",
                    crate::runtime::invalid_parameter(2, "OnExit"),
                    values
                        .get(1)
                        .map(|value| value.to_text_in(rt))
                        .unwrap_or_default()
                ),
                line,
            });
        }
    }
    Ok(Value::Int(1))
}

/// `OnError`: the function the script asks to run when a failure is not
/// caught.
///
/// The callback is a function object, and its prototype has to take the two
/// parameters of v2: the value that was thrown and the mode of the
/// failure.
pub(crate) fn on_error(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let callback = rt.the_callback(values.first(), "OnError", line)?;
    match the_order(values.get(1), "OnError", line)? {
        1 => rt.set_error_callback_value(callback),
        -1 => {
            rt.set_error_callback_value(callback.clone());
            rt.order_error_callback_value(&callback, true);
        }
        0 => rt.remove_error_callback_value(&callback),
        _ => {
            return Err(RuntimeError {
                message: format!(
                    "{}\n     Specifically: {}",
                    crate::runtime::invalid_parameter(2, "OnError"),
                    values
                        .get(1)
                        .map(|value| value.to_text_in(rt))
                        .unwrap_or_default()
                ),
                line,
            });
        }
    }
    Ok(Value::Int(1))
}

/// The order of the callbacks: 1, -1 or 0.
///
/// The order is a number of v2, and it is cut to a whole number: 1.5 is
/// 1. The order that is not there is 1.
pub(super) fn the_order(value: Option<&Value>, name: &str, line: u32) -> Result<i32, RuntimeError> {
    let Some(value) = value else { return Ok(1) };
    let number = value.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::wants_a_reference(2, name, "a Number", value),
        line,
    })?;
    Ok(number as i32)
}

/// What a parameter of a built-in wants.
///
/// The dialect has two ways of saying that a value is not the one it
/// wanted. A parameter that declares its kind says "Parameter #1 of Abs
/// requires a Number, but received a String.", and a check that the body
/// of the function makes says "Expected an Object but got a String.".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    /// A parameter that declares its kind: the dialect converts the value
    /// to it, and the message of the failure names it.
    Declared(TypeName),
    /// A check that the body of the function makes: the kind of the value
    /// is the kind itself.
    Checked(TypeName),
    /// A parameter that wants a reference. The wording is the one of the
    /// dialect: "a variable reference", "a VarRef".
    Reference(&'static str),
    /// A value of any kind.
    Value,
}

/// The type the parameters of a built-in declare.
///
/// The tables were measured on the binary of v2.0.19:
/// every built-in of the tree was called with an object where the
/// parameter goes, and the refusal of the binary named the parameter and
/// the kind it wanted. A built-in that is not in them takes a value of
/// any kind, and the guard on a reference says so.
///
/// The number of the parameter is the one of the call: the first is the
/// first, and the two of `StrReplace` are the text and the needle.
/// The parameters that want a text.
pub(super) const THE_TEXTS: &[(&str, &[u8])] = &[
    ("CoordMode", &[0, 1]),
    ("DateAdd", &[0, 2]),
    ("DateDiff", &[0, 1, 2]),
    ("DirCopy", &[0, 1]),
    ("DirCreate", &[0]),
    ("DirDelete", &[0]),
    ("DirExist", &[0]),
    ("DirMove", &[0, 1]),
    ("DirSelect", &[0, 2]),
    ("Download", &[0, 1]),
    ("EnvGet", &[0]),
    ("EnvSet", &[0, 1]),
    ("FileAppend", &[1, 2]),
    ("FileCopy", &[0, 1]),
    ("FileDelete", &[0]),
    ("FileEncoding", &[0]),
    ("FileExist", &[0]),
    ("FileGetAttrib", &[0]),
    ("FileGetSize", &[0, 1]),
    ("FileGetTime", &[0, 1]),
    ("FileInstall", &[0, 1]),
    ("FileMove", &[0, 1]),
    ("FileRead", &[0, 1]),
    ("FileSelect", &[0, 1, 2, 3]),
    ("FileSetAttrib", &[0, 1]),
    ("FileSetTime", &[0, 1, 2]),
    ("Format", &[0]),
    ("FormatTime", &[0, 1]),
    ("GetKeyName", &[0]),
    ("GetKeySC", &[0]),
    ("GetKeyState", &[0, 1]),
    ("GetKeyVK", &[0]),
    ("HotIfWinActive", &[0]),
    ("HotIfWinExist", &[0]),
    ("HotIfWinNotActive", &[0]),
    ("HotIfWinNotExist", &[0]),
    ("Hotkey", &[0, 2]),
    ("Hotstring", &[0, 2]),
    ("InStr", &[0, 1]),
    ("IniDelete", &[0, 1, 2]),
    ("IniRead", &[0, 1, 2, 3]),
    ("IniWrite", &[0, 1, 2, 3]),
    ("InputBox", &[0, 1, 2, 3]),
    ("IsAlnum", &[0, 1]),
    ("IsAlpha", &[0, 1]),
    ("IsDigit", &[0]),
    ("IsLabel", &[0]),
    ("IsLower", &[0, 1]),
    ("IsSpace", &[0]),
    ("IsTime", &[0]),
    ("IsUpper", &[0, 1]),
    ("IsXDigit", &[0]),
    ("KeyWait", &[0, 1]),
    ("LTrim", &[0, 1]),
    ("LoadPicture", &[0, 1]),
    ("MouseClick", &[0]),
    ("MouseClickDrag", &[0]),
    ("MouseMove", &[3]),
    ("MsgBox", &[0, 1, 2]),
    ("Ord", &[0]),
    ("RTrim", &[0, 1]),
    ("RegExMatch", &[0, 1]),
    ("RegExReplace", &[0, 1]),
    ("Run", &[0, 1, 2]),
    ("RunWait", &[0, 1, 2]),
    ("Send", &[0]),
    ("SendEvent", &[0]),
    ("SendInput", &[0]),
    ("SendMode", &[0]),
    ("SendPlay", &[0]),
    ("SendText", &[0]),
    ("SetKeyDelay", &[2]),
    ("SetMouseDelay", &[1]),
    ("SetWorkingDir", &[0]),
    ("Sort", &[0, 1]),
    ("SoundGetMute", &[0, 1]),
    ("SoundGetVolume", &[0, 1]),
    ("SoundPlay", &[0]),
    ("SoundSetMute", &[1, 2]),
    ("SoundSetVolume", &[1, 2]),
    ("SplitPath", &[0]),
    ("StrCompare", &[0, 1]),
    ("StrLen", &[0]),
    ("StrLower", &[0]),
    ("StrReplace", &[0, 1]),
    ("StrSplit", &[0, 2]),
    ("StrTitle", &[0]),
    ("StrUpper", &[0]),
    ("SubStr", &[0]),
    ("Trim", &[0, 1]),
    ("VerCompare", &[0, 1]),
    ("WinGetTitle", &[1, 2, 3]),
];

/// The parameters that want a number.
pub(super) const THE_NUMBERS: &[(&str, &[u8])] = &[
    ("ACos", &[0]),
    ("ASin", &[0]),
    ("ATan", &[0]),
    ("Abs", &[0]),
    ("Ceil", &[0]),
    ("Chr", &[0]),
    ("ClipWait", &[0, 1]),
    ("Cos", &[0]),
    ("DateAdd", &[1]),
    ("DirSelect", &[1]),
    ("Exit", &[0]),
    ("ExitApp", &[0]),
    ("Exp", &[0]),
    ("FileCopy", &[2]),
    ("FileInstall", &[2]),
    ("FileMove", &[2]),
    ("Floor", &[0]),
    ("InStr", &[3, 4]),
    ("KeyHistory", &[0]),
    ("Ln", &[0]),
    ("Log", &[0]),
    ("MouseClick", &[1, 2, 3, 4]),
    ("MouseClickDrag", &[1, 2, 3, 4]),
    ("MouseMove", &[0, 1, 2]),
    ("PixelGetColor", &[0, 1]),
    ("Random", &[0, 1]),
    ("Round", &[0, 1]),
    ("SendLevel", &[0]),
    ("SetDefaultMouseSpeed", &[0]),
    ("SetKeyDelay", &[0, 1]),
    ("SetMouseDelay", &[0]),
    ("Sin", &[0]),
    ("Sleep", &[0]),
    ("SoundBeep", &[0, 1]),
    ("Sqrt", &[0]),
    ("StrSplit", &[3]),
    ("SubStr", &[1, 2]),
    ("Tan", &[0]),
];

/// The kinds of the parameters of the names the tree does not carry.
///
/// Measured on the binary of v2.0.19: every name that the
/// tree does not carry was called with a reference where the parameter
/// goes, and the refusal of the binary named the kind it wanted. The
/// dialect converts the arguments from the left, so a refusal about a
/// later parameter was read and the probe was asked again. A parameter
/// that wants a reference takes one, and it is not in this table: the
/// table of the references is the one of the binary.
pub(super) const THE_REFUSED: &[(&str, usize, Wants)] = &[
    ("BlockInput", 0, Wants::Declared(TypeName::String)),
    ("CallbackFree", 0, Wants::Declared(TypeName::Number)),
    ("CaretGetPos", 0, Wants::Reference("a variable reference")),
    ("CaretGetPos", 1, Wants::Reference("a variable reference")),
    ("ComCall", 0, Wants::Declared(TypeName::Integer)),
    ("ComObjFlags", 0, Wants::Declared(TypeName::ComValue)),
    ("ComObjFromPtr", 0, Wants::Declared(TypeName::Number)),
    ("ComObjValue", 0, Wants::Declared(TypeName::ComValue)),
    ("ControlAddItem", 0, Wants::Declared(TypeName::String)),
    ("ControlAddItem", 3, Wants::Declared(TypeName::String)),
    ("ControlAddItem", 4, Wants::Declared(TypeName::String)),
    ("ControlAddItem", 5, Wants::Declared(TypeName::String)),
    ("ControlChooseIndex", 0, Wants::Declared(TypeName::Number)),
    ("ControlChooseIndex", 3, Wants::Declared(TypeName::String)),
    ("ControlChooseIndex", 4, Wants::Declared(TypeName::String)),
    ("ControlChooseIndex", 5, Wants::Declared(TypeName::String)),
    ("ControlChooseString", 0, Wants::Declared(TypeName::String)),
    ("ControlChooseString", 3, Wants::Declared(TypeName::String)),
    ("ControlChooseString", 4, Wants::Declared(TypeName::String)),
    ("ControlChooseString", 5, Wants::Declared(TypeName::String)),
    ("ControlClick", 2, Wants::Declared(TypeName::String)),
    ("ControlClick", 3, Wants::Declared(TypeName::String)),
    ("ControlClick", 4, Wants::Declared(TypeName::Number)),
    ("ControlClick", 5, Wants::Declared(TypeName::String)),
    ("ControlClick", 6, Wants::Declared(TypeName::String)),
    ("ControlClick", 7, Wants::Declared(TypeName::String)),
    ("ControlDeleteItem", 0, Wants::Declared(TypeName::Number)),
    ("ControlDeleteItem", 3, Wants::Declared(TypeName::String)),
    ("ControlDeleteItem", 4, Wants::Declared(TypeName::String)),
    ("ControlDeleteItem", 5, Wants::Declared(TypeName::String)),
    ("ControlFindItem", 0, Wants::Declared(TypeName::String)),
    ("ControlFindItem", 3, Wants::Declared(TypeName::String)),
    ("ControlFindItem", 4, Wants::Declared(TypeName::String)),
    ("ControlFindItem", 5, Wants::Declared(TypeName::String)),
    ("ControlFocus", 2, Wants::Declared(TypeName::String)),
    ("ControlFocus", 3, Wants::Declared(TypeName::String)),
    ("ControlFocus", 4, Wants::Declared(TypeName::String)),
    ("ControlGetChecked", 2, Wants::Declared(TypeName::String)),
    ("ControlGetChecked", 3, Wants::Declared(TypeName::String)),
    ("ControlGetChecked", 4, Wants::Declared(TypeName::String)),
    ("ControlGetChoice", 2, Wants::Declared(TypeName::String)),
    ("ControlGetChoice", 3, Wants::Declared(TypeName::String)),
    ("ControlGetChoice", 4, Wants::Declared(TypeName::String)),
    ("ControlGetClassNN", 2, Wants::Declared(TypeName::String)),
    ("ControlGetClassNN", 3, Wants::Declared(TypeName::String)),
    ("ControlGetClassNN", 4, Wants::Declared(TypeName::String)),
    ("ControlGetEnabled", 2, Wants::Declared(TypeName::String)),
    ("ControlGetEnabled", 3, Wants::Declared(TypeName::String)),
    ("ControlGetEnabled", 4, Wants::Declared(TypeName::String)),
    ("ControlGetExStyle", 2, Wants::Declared(TypeName::String)),
    ("ControlGetExStyle", 3, Wants::Declared(TypeName::String)),
    ("ControlGetExStyle", 4, Wants::Declared(TypeName::String)),
    ("ControlGetFocus", 1, Wants::Declared(TypeName::String)),
    ("ControlGetFocus", 2, Wants::Declared(TypeName::String)),
    ("ControlGetFocus", 3, Wants::Declared(TypeName::String)),
    ("ControlGetHwnd", 2, Wants::Declared(TypeName::String)),
    ("ControlGetHwnd", 3, Wants::Declared(TypeName::String)),
    ("ControlGetHwnd", 4, Wants::Declared(TypeName::String)),
    ("ControlGetIndex", 2, Wants::Declared(TypeName::String)),
    ("ControlGetIndex", 3, Wants::Declared(TypeName::String)),
    ("ControlGetIndex", 4, Wants::Declared(TypeName::String)),
    ("ControlGetItems", 2, Wants::Declared(TypeName::String)),
    ("ControlGetItems", 3, Wants::Declared(TypeName::String)),
    ("ControlGetItems", 4, Wants::Declared(TypeName::String)),
    ("ControlGetPos", 0, Wants::Reference("a VarRef")),
    ("ControlGetPos", 1, Wants::Reference("a VarRef")),
    ("ControlGetPos", 2, Wants::Reference("a VarRef")),
    ("ControlGetPos", 3, Wants::Reference("a VarRef")),
    ("ControlGetPos", 6, Wants::Declared(TypeName::String)),
    ("ControlGetPos", 7, Wants::Declared(TypeName::String)),
    ("ControlGetPos", 8, Wants::Declared(TypeName::String)),
    ("ControlGetStyle", 2, Wants::Declared(TypeName::String)),
    ("ControlGetStyle", 3, Wants::Declared(TypeName::String)),
    ("ControlGetStyle", 4, Wants::Declared(TypeName::String)),
    ("ControlGetText", 2, Wants::Declared(TypeName::String)),
    ("ControlGetText", 3, Wants::Declared(TypeName::String)),
    ("ControlGetText", 4, Wants::Declared(TypeName::String)),
    ("ControlGetVisible", 2, Wants::Declared(TypeName::String)),
    ("ControlGetVisible", 3, Wants::Declared(TypeName::String)),
    ("ControlGetVisible", 4, Wants::Declared(TypeName::String)),
    ("ControlHide", 2, Wants::Declared(TypeName::String)),
    ("ControlHide", 3, Wants::Declared(TypeName::String)),
    ("ControlHide", 4, Wants::Declared(TypeName::String)),
    ("ControlHideDropDown", 2, Wants::Declared(TypeName::String)),
    ("ControlHideDropDown", 3, Wants::Declared(TypeName::String)),
    ("ControlHideDropDown", 4, Wants::Declared(TypeName::String)),
    ("ControlMove", 0, Wants::Declared(TypeName::Number)),
    ("ControlMove", 1, Wants::Declared(TypeName::Number)),
    ("ControlMove", 2, Wants::Declared(TypeName::Number)),
    ("ControlMove", 3, Wants::Declared(TypeName::Number)),
    ("ControlMove", 6, Wants::Declared(TypeName::String)),
    ("ControlMove", 7, Wants::Declared(TypeName::String)),
    ("ControlMove", 8, Wants::Declared(TypeName::String)),
    ("ControlSend", 0, Wants::Declared(TypeName::String)),
    ("ControlSend", 3, Wants::Declared(TypeName::String)),
    ("ControlSend", 4, Wants::Declared(TypeName::String)),
    ("ControlSend", 5, Wants::Declared(TypeName::String)),
    ("ControlSendText", 0, Wants::Declared(TypeName::String)),
    ("ControlSendText", 3, Wants::Declared(TypeName::String)),
    ("ControlSendText", 4, Wants::Declared(TypeName::String)),
    ("ControlSendText", 5, Wants::Declared(TypeName::String)),
    ("ControlSetChecked", 0, Wants::Declared(TypeName::Number)),
    ("ControlSetChecked", 3, Wants::Declared(TypeName::String)),
    ("ControlSetChecked", 4, Wants::Declared(TypeName::String)),
    ("ControlSetChecked", 5, Wants::Declared(TypeName::String)),
    ("ControlSetEnabled", 0, Wants::Declared(TypeName::Number)),
    ("ControlSetEnabled", 3, Wants::Declared(TypeName::String)),
    ("ControlSetEnabled", 4, Wants::Declared(TypeName::String)),
    ("ControlSetEnabled", 5, Wants::Declared(TypeName::String)),
    ("ControlSetExStyle", 0, Wants::Declared(TypeName::String)),
    ("ControlSetExStyle", 3, Wants::Declared(TypeName::String)),
    ("ControlSetExStyle", 4, Wants::Declared(TypeName::String)),
    ("ControlSetExStyle", 5, Wants::Declared(TypeName::String)),
    ("ControlSetStyle", 0, Wants::Declared(TypeName::String)),
    ("ControlSetStyle", 3, Wants::Declared(TypeName::String)),
    ("ControlSetStyle", 4, Wants::Declared(TypeName::String)),
    ("ControlSetStyle", 5, Wants::Declared(TypeName::String)),
    ("ControlSetText", 0, Wants::Declared(TypeName::String)),
    ("ControlSetText", 3, Wants::Declared(TypeName::String)),
    ("ControlSetText", 4, Wants::Declared(TypeName::String)),
    ("ControlSetText", 5, Wants::Declared(TypeName::String)),
    ("ControlShow", 2, Wants::Declared(TypeName::String)),
    ("ControlShow", 3, Wants::Declared(TypeName::String)),
    ("ControlShow", 4, Wants::Declared(TypeName::String)),
    ("ControlShowDropDown", 2, Wants::Declared(TypeName::String)),
    ("ControlShowDropDown", 3, Wants::Declared(TypeName::String)),
    ("ControlShowDropDown", 4, Wants::Declared(TypeName::String)),
    ("Critical", 0, Wants::Declared(TypeName::String)),
    ("DriveEject", 0, Wants::Declared(TypeName::String)),
    ("DriveGetCapacity", 0, Wants::Declared(TypeName::String)),
    ("DriveGetFilesystem", 0, Wants::Declared(TypeName::String)),
    ("DriveGetLabel", 0, Wants::Declared(TypeName::String)),
    ("DriveGetList", 0, Wants::Declared(TypeName::String)),
    ("DriveGetSerial", 0, Wants::Declared(TypeName::String)),
    ("DriveGetSpaceFree", 0, Wants::Declared(TypeName::String)),
    ("DriveGetStatus", 0, Wants::Declared(TypeName::String)),
    ("DriveGetStatusCD", 0, Wants::Declared(TypeName::String)),
    ("DriveGetType", 0, Wants::Declared(TypeName::String)),
    ("DriveLock", 0, Wants::Declared(TypeName::String)),
    ("DriveRetract", 0, Wants::Declared(TypeName::String)),
    ("DriveSetLabel", 0, Wants::Declared(TypeName::String)),
    ("DriveSetLabel", 1, Wants::Declared(TypeName::String)),
    ("DriveUnlock", 0, Wants::Declared(TypeName::String)),
    ("EditGetCurrentCol", 2, Wants::Declared(TypeName::String)),
    ("EditGetCurrentCol", 3, Wants::Declared(TypeName::String)),
    ("EditGetCurrentCol", 4, Wants::Declared(TypeName::String)),
    ("EditGetCurrentLine", 2, Wants::Declared(TypeName::String)),
    ("EditGetCurrentLine", 3, Wants::Declared(TypeName::String)),
    ("EditGetCurrentLine", 4, Wants::Declared(TypeName::String)),
    ("EditGetLine", 0, Wants::Declared(TypeName::Number)),
    ("EditGetLine", 3, Wants::Declared(TypeName::String)),
    ("EditGetLine", 4, Wants::Declared(TypeName::String)),
    ("EditGetLine", 5, Wants::Declared(TypeName::String)),
    ("EditGetLineCount", 2, Wants::Declared(TypeName::String)),
    ("EditGetLineCount", 3, Wants::Declared(TypeName::String)),
    ("EditGetLineCount", 4, Wants::Declared(TypeName::String)),
    ("EditGetSelectedText", 2, Wants::Declared(TypeName::String)),
    ("EditGetSelectedText", 3, Wants::Declared(TypeName::String)),
    ("EditGetSelectedText", 4, Wants::Declared(TypeName::String)),
    ("EditPaste", 0, Wants::Declared(TypeName::String)),
    ("EditPaste", 3, Wants::Declared(TypeName::String)),
    ("EditPaste", 4, Wants::Declared(TypeName::String)),
    ("EditPaste", 5, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 0, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 1, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 2, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 3, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 4, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 5, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 6, Wants::Declared(TypeName::String)),
    ("FileCreateShortcut", 7, Wants::Declared(TypeName::Number)),
    ("FileCreateShortcut", 8, Wants::Declared(TypeName::Number)),
    ("FileGetShortcut", 0, Wants::Declared(TypeName::String)),
    ("FileGetShortcut", 1, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 2, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 3, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 4, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 5, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 6, Wants::Reference("a VarRef")),
    ("FileGetShortcut", 7, Wants::Reference("a VarRef")),
    ("FileGetVersion", 0, Wants::Declared(TypeName::String)),
    ("FileRecycle", 0, Wants::Declared(TypeName::String)),
    ("FileRecycleEmpty", 0, Wants::Declared(TypeName::String)),
    ("GroupActivate", 0, Wants::Declared(TypeName::String)),
    ("GroupActivate", 1, Wants::Declared(TypeName::String)),
    ("GroupAdd", 0, Wants::Declared(TypeName::String)),
    ("GroupAdd", 1, Wants::Declared(TypeName::String)),
    ("GroupAdd", 2, Wants::Declared(TypeName::String)),
    ("GroupAdd", 3, Wants::Declared(TypeName::String)),
    ("GroupAdd", 4, Wants::Declared(TypeName::String)),
    ("GroupClose", 0, Wants::Declared(TypeName::String)),
    ("GroupClose", 1, Wants::Declared(TypeName::String)),
    ("GroupDeactivate", 0, Wants::Declared(TypeName::String)),
    ("GroupDeactivate", 1, Wants::Declared(TypeName::String)),
    ("GuiCtrlFromHwnd", 0, Wants::Declared(TypeName::Number)),
    ("GuiFromHwnd", 0, Wants::Declared(TypeName::Number)),
    ("IL_Add", 0, Wants::Declared(TypeName::Number)),
    ("IL_Add", 1, Wants::Declared(TypeName::String)),
    ("IL_Add", 2, Wants::Declared(TypeName::Number)),
    ("IL_Create", 0, Wants::Declared(TypeName::Number)),
    ("IL_Create", 1, Wants::Declared(TypeName::Number)),
    ("IL_Destroy", 0, Wants::Declared(TypeName::Number)),
    ("ListLines", 0, Wants::Declared(TypeName::Number)),
    ("ListViewGetContent", 0, Wants::Declared(TypeName::String)),
    ("ListViewGetContent", 3, Wants::Declared(TypeName::String)),
    ("ListViewGetContent", 4, Wants::Declared(TypeName::String)),
    ("ListViewGetContent", 5, Wants::Declared(TypeName::String)),
    ("MenuFromHandle", 0, Wants::Declared(TypeName::Number)),
    ("MenuSelect", 1, Wants::Declared(TypeName::String)),
    ("MenuSelect", 2, Wants::Declared(TypeName::String)),
    ("MenuSelect", 3, Wants::Declared(TypeName::String)),
    ("MenuSelect", 4, Wants::Declared(TypeName::String)),
    ("MenuSelect", 5, Wants::Declared(TypeName::String)),
    ("MenuSelect", 6, Wants::Declared(TypeName::String)),
    ("MenuSelect", 7, Wants::Declared(TypeName::String)),
    ("MenuSelect", 8, Wants::Declared(TypeName::String)),
    ("MenuSelect", 9, Wants::Declared(TypeName::String)),
    ("MenuSelect", 10, Wants::Declared(TypeName::String)),
    ("MonitorGet", 0, Wants::Declared(TypeName::Number)),
    // The four that follow are values of the kind VarRef in the table of the
    // binary, and the kind is named by the match at the end of this function:
    // a `Wants::Reference` here would say the same words but would put the
    // empty text in the `What`, and the binary puts the name of the built-in
    // there (measured on the binary of v2.0.19).
    ("MonitorGetName", 0, Wants::Declared(TypeName::Number)),
    ("MonitorGetWorkArea", 0, Wants::Declared(TypeName::Number)),
    ("OnMessage", 0, Wants::Declared(TypeName::Number)),
    ("OutputDebug", 0, Wants::Declared(TypeName::String)),
    ("Pause", 0, Wants::Declared(TypeName::Number)),
    ("PostMessage", 0, Wants::Declared(TypeName::Number)),
    ("PostMessage", 5, Wants::Declared(TypeName::String)),
    ("PostMessage", 6, Wants::Declared(TypeName::String)),
    ("PostMessage", 7, Wants::Declared(TypeName::String)),
    ("ProcessClose", 0, Wants::Declared(TypeName::String)),
    ("ProcessExist", 0, Wants::Declared(TypeName::String)),
    ("ProcessGetName", 0, Wants::Declared(TypeName::String)),
    ("ProcessGetParent", 0, Wants::Declared(TypeName::String)),
    ("ProcessGetPath", 0, Wants::Declared(TypeName::String)),
    ("ProcessSetPriority", 0, Wants::Declared(TypeName::String)),
    ("ProcessSetPriority", 1, Wants::Declared(TypeName::String)),
    ("ProcessWait", 0, Wants::Declared(TypeName::String)),
    ("ProcessWait", 1, Wants::Declared(TypeName::Number)),
    ("ProcessWaitClose", 0, Wants::Declared(TypeName::String)),
    ("ProcessWaitClose", 1, Wants::Declared(TypeName::Number)),
    ("RunAs", 0, Wants::Declared(TypeName::String)),
    ("RunAs", 1, Wants::Declared(TypeName::String)),
    ("RunAs", 2, Wants::Declared(TypeName::String)),
    ("SendMessage", 0, Wants::Declared(TypeName::Number)),
    ("SendMessage", 5, Wants::Declared(TypeName::String)),
    ("SendMessage", 6, Wants::Declared(TypeName::String)),
    ("SendMessage", 7, Wants::Declared(TypeName::String)),
    ("SendMessage", 8, Wants::Declared(TypeName::Number)),
    ("SetCapsLockState", 0, Wants::Declared(TypeName::String)),
    ("SetNumLockState", 0, Wants::Declared(TypeName::String)),
    ("SetScrollLockState", 0, Wants::Declared(TypeName::String)),
    ("Shutdown", 0, Wants::Declared(TypeName::Number)),
    ("SoundGetName", 0, Wants::Declared(TypeName::String)),
    ("SoundGetName", 1, Wants::Declared(TypeName::String)),
    ("StatusBarGetText", 0, Wants::Declared(TypeName::Number)),
    ("StatusBarGetText", 2, Wants::Declared(TypeName::String)),
    ("StatusBarGetText", 3, Wants::Declared(TypeName::String)),
    ("StatusBarGetText", 4, Wants::Declared(TypeName::String)),
    ("StatusBarWait", 0, Wants::Declared(TypeName::String)),
    ("StatusBarWait", 1, Wants::Declared(TypeName::Number)),
    ("StatusBarWait", 2, Wants::Declared(TypeName::Number)),
    ("StatusBarWait", 4, Wants::Declared(TypeName::String)),
    ("StatusBarWait", 5, Wants::Declared(TypeName::Number)),
    ("StatusBarWait", 6, Wants::Declared(TypeName::String)),
    ("StatusBarWait", 7, Wants::Declared(TypeName::String)),
    ("StrPtr", 0, Wants::Checked(TypeName::String)),
    ("StrPut", 0, Wants::Declared(TypeName::String)),
    ("Suspend", 0, Wants::Declared(TypeName::Number)),
    ("SysGet", 0, Wants::Declared(TypeName::Number)),
    ("Thread", 0, Wants::Declared(TypeName::String)),
    ("Thread", 1, Wants::Declared(TypeName::Number)),
    ("Thread", 2, Wants::Declared(TypeName::Number)),
    ("ToolTip", 0, Wants::Declared(TypeName::String)),
    ("ToolTip", 1, Wants::Declared(TypeName::Number)),
    ("ToolTip", 2, Wants::Declared(TypeName::Number)),
    ("ToolTip", 3, Wants::Declared(TypeName::Number)),
    ("TraySetIcon", 0, Wants::Declared(TypeName::String)),
    ("TraySetIcon", 1, Wants::Declared(TypeName::Number)),
    ("TrayTip", 0, Wants::Declared(TypeName::String)),
    ("TrayTip", 1, Wants::Declared(TypeName::String)),
    ("TrayTip", 2, Wants::Declared(TypeName::String)),
    ("WinActivate", 1, Wants::Declared(TypeName::String)),
    ("WinActivate", 2, Wants::Declared(TypeName::String)),
    ("WinActivate", 3, Wants::Declared(TypeName::String)),
    ("WinActivateBottom", 1, Wants::Declared(TypeName::String)),
    ("WinActivateBottom", 2, Wants::Declared(TypeName::String)),
    ("WinActivateBottom", 3, Wants::Declared(TypeName::String)),
    ("WinClose", 1, Wants::Declared(TypeName::String)),
    ("WinClose", 2, Wants::Declared(TypeName::Number)),
    ("WinClose", 3, Wants::Declared(TypeName::String)),
    ("WinClose", 4, Wants::Declared(TypeName::String)),
    ("WinGetClass", 1, Wants::Declared(TypeName::String)),
    ("WinGetClass", 2, Wants::Declared(TypeName::String)),
    ("WinGetClass", 3, Wants::Declared(TypeName::String)),
    ("WinGetClientPos", 0, Wants::Reference("a VarRef")),
    ("WinGetClientPos", 1, Wants::Reference("a VarRef")),
    ("WinGetClientPos", 2, Wants::Reference("a VarRef")),
    ("WinGetClientPos", 3, Wants::Reference("a VarRef")),
    ("WinGetClientPos", 5, Wants::Declared(TypeName::String)),
    ("WinGetClientPos", 6, Wants::Declared(TypeName::String)),
    ("WinGetClientPos", 7, Wants::Declared(TypeName::String)),
    ("WinGetControls", 1, Wants::Declared(TypeName::String)),
    ("WinGetControls", 2, Wants::Declared(TypeName::String)),
    ("WinGetControls", 3, Wants::Declared(TypeName::String)),
    ("WinGetControlsHwnd", 1, Wants::Declared(TypeName::String)),
    ("WinGetControlsHwnd", 2, Wants::Declared(TypeName::String)),
    ("WinGetControlsHwnd", 3, Wants::Declared(TypeName::String)),
    ("WinGetCount", 1, Wants::Declared(TypeName::String)),
    ("WinGetCount", 2, Wants::Declared(TypeName::String)),
    ("WinGetCount", 3, Wants::Declared(TypeName::String)),
    ("WinGetExStyle", 1, Wants::Declared(TypeName::String)),
    ("WinGetExStyle", 2, Wants::Declared(TypeName::String)),
    ("WinGetExStyle", 3, Wants::Declared(TypeName::String)),
    ("WinGetID", 1, Wants::Declared(TypeName::String)),
    ("WinGetID", 2, Wants::Declared(TypeName::String)),
    ("WinGetID", 3, Wants::Declared(TypeName::String)),
    ("WinGetIDLast", 1, Wants::Declared(TypeName::String)),
    ("WinGetIDLast", 2, Wants::Declared(TypeName::String)),
    ("WinGetIDLast", 3, Wants::Declared(TypeName::String)),
    ("WinGetList", 1, Wants::Declared(TypeName::String)),
    ("WinGetList", 2, Wants::Declared(TypeName::String)),
    ("WinGetList", 3, Wants::Declared(TypeName::String)),
    ("WinGetMinMax", 1, Wants::Declared(TypeName::String)),
    ("WinGetMinMax", 2, Wants::Declared(TypeName::String)),
    ("WinGetMinMax", 3, Wants::Declared(TypeName::String)),
    ("WinGetPID", 1, Wants::Declared(TypeName::String)),
    ("WinGetPID", 2, Wants::Declared(TypeName::String)),
    ("WinGetPID", 3, Wants::Declared(TypeName::String)),
    ("WinGetPos", 0, Wants::Reference("a VarRef")),
    ("WinGetPos", 1, Wants::Reference("a VarRef")),
    ("WinGetPos", 2, Wants::Reference("a VarRef")),
    ("WinGetPos", 3, Wants::Reference("a VarRef")),
    ("WinGetPos", 5, Wants::Declared(TypeName::String)),
    ("WinGetPos", 6, Wants::Declared(TypeName::String)),
    ("WinGetPos", 7, Wants::Declared(TypeName::String)),
    ("WinGetProcessName", 1, Wants::Declared(TypeName::String)),
    ("WinGetProcessName", 2, Wants::Declared(TypeName::String)),
    ("WinGetProcessName", 3, Wants::Declared(TypeName::String)),
    ("WinGetProcessPath", 1, Wants::Declared(TypeName::String)),
    ("WinGetProcessPath", 2, Wants::Declared(TypeName::String)),
    ("WinGetProcessPath", 3, Wants::Declared(TypeName::String)),
    ("WinGetStyle", 1, Wants::Declared(TypeName::String)),
    ("WinGetStyle", 2, Wants::Declared(TypeName::String)),
    ("WinGetStyle", 3, Wants::Declared(TypeName::String)),
    ("WinGetText", 1, Wants::Declared(TypeName::String)),
    ("WinGetText", 2, Wants::Declared(TypeName::String)),
    ("WinGetText", 3, Wants::Declared(TypeName::String)),
    ("WinGetTransColor", 1, Wants::Declared(TypeName::String)),
    ("WinGetTransColor", 2, Wants::Declared(TypeName::String)),
    ("WinGetTransColor", 3, Wants::Declared(TypeName::String)),
    ("WinGetTransparent", 1, Wants::Declared(TypeName::String)),
    ("WinGetTransparent", 2, Wants::Declared(TypeName::String)),
    ("WinGetTransparent", 3, Wants::Declared(TypeName::String)),
    ("WinHide", 1, Wants::Declared(TypeName::String)),
    ("WinHide", 2, Wants::Declared(TypeName::String)),
    ("WinHide", 3, Wants::Declared(TypeName::String)),
    ("WinKill", 1, Wants::Declared(TypeName::String)),
    ("WinKill", 2, Wants::Declared(TypeName::Number)),
    ("WinKill", 3, Wants::Declared(TypeName::String)),
    ("WinKill", 4, Wants::Declared(TypeName::String)),
    ("WinMaximize", 1, Wants::Declared(TypeName::String)),
    ("WinMaximize", 2, Wants::Declared(TypeName::String)),
    ("WinMaximize", 3, Wants::Declared(TypeName::String)),
    ("WinMinimize", 1, Wants::Declared(TypeName::String)),
    ("WinMinimize", 2, Wants::Declared(TypeName::String)),
    ("WinMinimize", 3, Wants::Declared(TypeName::String)),
    ("WinMove", 0, Wants::Declared(TypeName::Number)),
    ("WinMove", 1, Wants::Declared(TypeName::Number)),
    ("WinMove", 2, Wants::Declared(TypeName::Number)),
    ("WinMove", 3, Wants::Declared(TypeName::Number)),
    ("WinMove", 5, Wants::Declared(TypeName::String)),
    ("WinMove", 6, Wants::Declared(TypeName::String)),
    ("WinMove", 7, Wants::Declared(TypeName::String)),
    ("WinMoveBottom", 1, Wants::Declared(TypeName::String)),
    ("WinMoveBottom", 2, Wants::Declared(TypeName::String)),
    ("WinMoveBottom", 3, Wants::Declared(TypeName::String)),
    ("WinMoveTop", 1, Wants::Declared(TypeName::String)),
    ("WinMoveTop", 2, Wants::Declared(TypeName::String)),
    ("WinMoveTop", 3, Wants::Declared(TypeName::String)),
    ("WinRedraw", 1, Wants::Declared(TypeName::String)),
    ("WinRedraw", 2, Wants::Declared(TypeName::String)),
    ("WinRedraw", 3, Wants::Declared(TypeName::String)),
    ("WinRestore", 1, Wants::Declared(TypeName::String)),
    ("WinRestore", 2, Wants::Declared(TypeName::String)),
    ("WinRestore", 3, Wants::Declared(TypeName::String)),
    ("WinSetAlwaysOnTop", 0, Wants::Declared(TypeName::Number)),
    ("WinSetAlwaysOnTop", 2, Wants::Declared(TypeName::String)),
    ("WinSetAlwaysOnTop", 3, Wants::Declared(TypeName::String)),
    ("WinSetAlwaysOnTop", 4, Wants::Declared(TypeName::String)),
    ("WinSetEnabled", 0, Wants::Declared(TypeName::Number)),
    ("WinSetEnabled", 2, Wants::Declared(TypeName::String)),
    ("WinSetEnabled", 3, Wants::Declared(TypeName::String)),
    ("WinSetEnabled", 4, Wants::Declared(TypeName::String)),
    ("WinSetExStyle", 0, Wants::Declared(TypeName::String)),
    ("WinSetExStyle", 2, Wants::Declared(TypeName::String)),
    ("WinSetExStyle", 3, Wants::Declared(TypeName::String)),
    ("WinSetExStyle", 4, Wants::Declared(TypeName::String)),
    ("WinSetRegion", 0, Wants::Declared(TypeName::String)),
    ("WinSetRegion", 2, Wants::Declared(TypeName::String)),
    ("WinSetRegion", 3, Wants::Declared(TypeName::String)),
    ("WinSetRegion", 4, Wants::Declared(TypeName::String)),
    ("WinSetStyle", 0, Wants::Declared(TypeName::String)),
    ("WinSetStyle", 2, Wants::Declared(TypeName::String)),
    ("WinSetStyle", 3, Wants::Declared(TypeName::String)),
    ("WinSetStyle", 4, Wants::Declared(TypeName::String)),
    ("WinSetTitle", 0, Wants::Declared(TypeName::String)),
    ("WinSetTitle", 2, Wants::Declared(TypeName::String)),
    ("WinSetTitle", 3, Wants::Declared(TypeName::String)),
    ("WinSetTitle", 4, Wants::Declared(TypeName::String)),
    ("WinSetTransColor", 2, Wants::Declared(TypeName::String)),
    ("WinSetTransColor", 3, Wants::Declared(TypeName::String)),
    ("WinSetTransColor", 4, Wants::Declared(TypeName::String)),
    ("WinSetTransparent", 0, Wants::Declared(TypeName::String)),
    ("WinSetTransparent", 2, Wants::Declared(TypeName::String)),
    ("WinSetTransparent", 3, Wants::Declared(TypeName::String)),
    ("WinSetTransparent", 4, Wants::Declared(TypeName::String)),
    ("WinShow", 1, Wants::Declared(TypeName::String)),
    ("WinShow", 2, Wants::Declared(TypeName::String)),
    ("WinShow", 3, Wants::Declared(TypeName::String)),
    ("WinWait", 1, Wants::Declared(TypeName::String)),
    ("WinWait", 2, Wants::Declared(TypeName::Number)),
    ("WinWait", 3, Wants::Declared(TypeName::String)),
    ("WinWait", 4, Wants::Declared(TypeName::String)),
    ("WinWaitActive", 1, Wants::Declared(TypeName::String)),
    ("WinWaitActive", 2, Wants::Declared(TypeName::Number)),
    ("WinWaitActive", 3, Wants::Declared(TypeName::String)),
    ("WinWaitActive", 4, Wants::Declared(TypeName::String)),
    ("WinWaitClose", 1, Wants::Declared(TypeName::String)),
    ("WinWaitClose", 2, Wants::Declared(TypeName::Number)),
    ("WinWaitClose", 3, Wants::Declared(TypeName::String)),
    ("WinWaitClose", 4, Wants::Declared(TypeName::String)),
    ("WinWaitNotActive", 1, Wants::Declared(TypeName::String)),
    ("WinWaitNotActive", 2, Wants::Declared(TypeName::Number)),
    ("WinWaitNotActive", 3, Wants::Declared(TypeName::String)),
    ("WinWaitNotActive", 4, Wants::Declared(TypeName::String)),
    // The parameters that the caller passes a variable reference to.
    // Measured on the binary of v2.0.19: a value that is not
    // a reference is refused with "requires a variable reference, but
    // received a ...", and the failure carries no name of the built-in in
    // its `What` -- the caller's check makes it, and not the built-in.
    ("RegExMatch", 2, Wants::Reference("a variable reference")),
    ("RegExReplace", 3, Wants::Reference("a variable reference")),
    ("StrReplace", 4, Wants::Reference("a variable reference")),
    (
        "VarSetStrCapacity",
        0,
        Wants::Reference("a variable reference"),
    ),
];

/// O(1) lookup table for `wants(name, index)` under `std`.
///
/// Built once per process from `THE_TEXTS`, `THE_NUMBERS`, `THE_REFUSED`, and
/// the dynamic arms below so hot built-ins like `NumGet` do not linearly scan
/// ~300 entries on every argument of every call.
#[cfg(feature = "std")]
pub(super) struct WantsTable {
    entries: std::collections::HashMap<
        &'static str,
        [Wants; 8],
        crate::fast_hash::FastHasherBuilder,
    >,
}

#[cfg(feature = "std")]
pub(super) fn wants_table() -> &'static WantsTable {
    static TABLE: std::sync::OnceLock<WantsTable> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        // The hash of the names of the built-ins is a fast one: the table
        // is looked up in every call.
        let mut entries: std::collections::HashMap<
            &'static str,
            [Wants; 8],
            crate::fast_hash::FastHasherBuilder,
        > = std::collections::HashMap::with_hasher(crate::fast_hash::FastHasherBuilder::default());
        for &(built_in, indexes) in THE_TEXTS {
            let row = entries.entry(built_in).or_insert([Wants::Value; 8]);
            for &place in indexes {
                if (place as usize) < 8 {
                    row[place as usize] = Wants::Declared(TypeName::String);
                }
            }
        }
        for &(built_in, indexes) in THE_NUMBERS {
            let row = entries.entry(built_in).or_insert([Wants::Value; 8]);
            for &place in indexes {
                if (place as usize) < 8 && matches!(row[place as usize], Wants::Value) {
                    row[place as usize] = Wants::Declared(TypeName::Number);
                }
            }
        }
        for &(built_in, place, kind) in THE_REFUSED {
            let row = entries.entry(built_in).or_insert([Wants::Value; 8]);
            if place < 8 && matches!(row[place], Wants::Value) {
                row[place] = kind;
            }
        }
        for built_in in ["ObjOwnProps", "ObjOwnPropCount", "ObjHasOwnProp", "ObjSetBase"] {
            let row = entries.entry(built_in).or_insert([Wants::Value; 8]);
            if matches!(row[0], Wants::Value) {
                row[0] = Wants::Checked(TypeName::Object);
            }
        }
        for built_in in ["MonitorGet", "MonitorGetWorkArea"] {
            let row = entries.entry(built_in).or_insert([Wants::Value; 8]);
            for slot in &mut row[1..=4] {
                if matches!(slot, Wants::Value) {
                    *slot = Wants::Declared(TypeName::VarRef);
                }
            }
        }
        WantsTable { entries }
    })
}

/// Whether the built-in `name` declares any parameter type constraint in `wants`.
#[inline]
pub fn has_wants(name: &str) -> bool {
    #[cfg(feature = "std")]
    {
        if matches!(name, "Min" | "Max") {
            return true;
        }
        wants_table().entries.contains_key(name)
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = name;
        true
    }
}

pub fn wants(name: &str, index: usize) -> Wants {
    if matches!(name, "Min" | "Max") {
        return Wants::Declared(TypeName::Number);
    }
    #[cfg(feature = "std")]
    if index < 8 {
        return wants_table()
            .entries
            .get(name)
            .map(|row| row[index])
            .unwrap_or(Wants::Value);
    }
    let place = index as u8;
    if THE_TEXTS
        .iter()
        .any(|(built_in, indexes)| *built_in == name && indexes.contains(&place))
    {
        return Wants::Declared(TypeName::String);
    }
    if THE_NUMBERS
        .iter()
        .any(|(built_in, indexes)| *built_in == name && indexes.contains(&place))
    {
        return Wants::Declared(TypeName::Number);
    }
    if let Some((_, _, kind)) = THE_REFUSED
        .iter()
        .find(|(built_in, place, _)| *built_in == name && *place == index)
    {
        return *kind;
    }
    match (name, place) {
        ("ObjOwnProps" | "ObjOwnPropCount" | "ObjHasOwnProp" | "ObjSetBase", 0) => {
            Wants::Checked(TypeName::Object)
        }
        ("MonitorGet" | "MonitorGetWorkArea", 1..=4) => Wants::Declared(TypeName::VarRef),
        _ => Wants::Value,
    }
}

/// The built-ins that refuse the parameter themselves.
///
/// Measured on the binary of v2.0.19: the `Mod` says
/// "Invalid parameter(s)." for anything that is not a number -- a text,
/// an object and a reference alike -- and it does not name the type that
/// was wrong. The tree says it in its handler, and the guard above lets
/// it speak.
pub fn refuses_itself(name: &str) -> bool {
    matches!(name, "Mod")
}

/// The handlers of the object model.
///
/// The names of v2 reach the object model from here: the base of an
/// object, the properties it owns, and the room it has for them.
pub(crate) fn obj_get_base(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    // Measured live on v2.0.33: ObjGetBase accepts primitives and VarRef,
    // returning Integer/Float/String/VarRef.Prototype (whereas v1.1.37.02
    // rejects non-objects with Parameter #1 invalid).
    if rt.dialect().every_value_carries_its_class() {
        let prim_class = match &target {
            Value::Int(_) => Some("integer"),
            Value::Float(_) => Some("float"),
            Value::Text(_) => Some("string"),
            Value::Reference(_) => Some("varref"),
            _ => None,
        };
        if let Some(cls) = prim_class
            && let Some(proto) = rt.the_prototype_of(cls)
        {
            return Ok(proto);
        }
    }
    match rt.the_base_of_the_value(&target) {
        Some(base) => Ok(base),
        None if matches!(target, Value::Object(_)) => Ok(rt.the_dialect_unset()),
        None => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::Object, target.type_name()),
            line,
        }),
    }
}

pub(crate) fn obj_set_base(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let base = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    if !matches!(base, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::expects_a_kind(TypeName::Object, &base),
            line,
        });
    }
    // The answer is the base the object had, and an object of a script
    // has none until the script gives it one.
    let old = rt
        .stored_base_of(&target)
        .unwrap_or(Value::Text("".into()));
    rt.set_base_of(&target, base, line)?;
    Ok(old)
}

pub(crate) fn obj_own_props(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    rt.own_method(&target, "ownprops", &[], line)
}

pub(crate) fn obj_own_prop_count(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let names = rt.own_method(&target, "ownprops", &[], line)?;
    // The own properties of v2 are an enumerator, and the count of them is
    // the number of the turns it has left.
    Ok(Value::Int(crate::classes::enumerator::the_count(&names)))
}

pub(crate) fn obj_has_own_prop(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let name = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    rt.own_method(&target, "hasownprop", &[name], line)
}

pub(crate) fn obj_get_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    if !matches!(target, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::Object, target.type_name()),
            line,
        });
    }
    // The room an object has is the capacity of its properties, and an
    // object without any has none.
    Ok(rt
        .property_of(&target, "capacity", line)
        .unwrap_or(Value::Int(0)))
}

pub(crate) fn obj_set_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let capacity = values.get(1).cloned().unwrap_or(Value::Int(0));
    if !matches!(target, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::Object, target.type_name()),
            line,
        });
    }
    rt.write_property_of(&target, "capacity", capacity, line)?;
    Ok(Value::Int(1))
}

/// `ObjAddRef(Pointer)` and `ObjRelease(Pointer)`: the count of the
/// references of a COM pointer, one more and one less.
///
/// The parameter is a **pointer**, not an object: the count of the
/// references of the COM object that the pointer names is the answer, and
/// the pointer itself is what the machine is given.
///
/// Measured on the binary of v2.0.33: the `ObjAddRef` of a pointer that is
/// not one answers "Parameter #1 of ObjAddRef is invalid." -- and the
/// `ObjRelease` answers the same with its own name -- and the value that
/// was refused is in the `Extra` of the failure. A pointer below the first
/// 64 KiB of the address space of the machine is refused the same way: the
/// binary refuses it before the call (`obj < (IObject *)65536` in
/// `source/script_object_bif.cpp` of the reference tree), and the tree
/// refuses it here.
///
/// The v1 of the same names is the one of the v1: measured on the binary of
/// v1.1.37.02, the `ObjAddRef` of a value that is not an object answers the
/// empty text, and it does not throw. The v1 has its own handlers, and this
/// one is the v2's.
pub(crate) fn obj_add_ref(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The variant tells the two apart: the `ObjRelease` is the one with the
    // variant one, and the message of the refusal carries its name.
    let name = if variant == 1 { "ObjRelease" } else { "ObjAddRef" };
    let pointer = the_pointer_of_the_argument(values);
    if pointer < 65536 {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, name),
            line,
        });
    }
    let script_count = if variant == 1 {
        rt.release_object_pointer(pointer)
    } else {
        rt.add_ref_object_pointer(pointer)
    };
    if let Some(count) = script_count {
        return Ok(Value::Int(count));
    }
    let count = if variant == 1 {
        rt.desktop().com_pointer_is_released(pointer as u64)
    } else {
        rt.desktop().com_pointer_is_counted(pointer as u64)
    }
    .map_err(|reason| RuntimeError { message: reason, line })?;
    Ok(Value::Int(count as i64))
}

/// The pointer that an argument names, or zero.
///
/// The v2 reads the argument as a number: a text is not a number, and the
/// value of the COM is not one either -- the binary asks the token for its
/// whole number, and the answer of a text and of an object is zero.
pub(super) fn the_pointer_of_the_argument(values: &[Value]) -> i64 {
    match values.first() {
        Some(Value::Int(number)) => *number,
        Some(Value::Float(number)) => *number as i64,
        _ => 0,
    }
}

