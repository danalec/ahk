//! v1-owned built-in bridges backed by dialect-neutral `core_ops` primitives.
//!
//! Every entry in `v1::table::BUILTINS` that shares underlying mechanics with v2
//! is routed through a handler here so v1 and v2 surfaces remain decoupled and
//! changes to v2 built-ins cannot silently alter v1 semantics.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::core_ops;
use crate::runtime::{Runtime, RuntimeError, TypeName, Value};

#[inline]
fn text_of(rt: &Runtime<'_>, values: &[Value], index: usize) -> String {
    values
        .get(index)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default()
}

#[inline]
fn number_of(values: &[Value], index: usize) -> f64 {
    values
        .get(index)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
}

#[inline]
fn words_of(rt: &Runtime<'_>, values: &[Value]) -> Vec<String> {
    let mut words = Vec::new();
    for value in values {
        for word in rt
            .the_text_of(value)
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
        {
            words.push(word.to_string());
        }
    }
    words
}

fn require_number_arg(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<f64, RuntimeError> {
    match values.get(index) {
        Some(value) => match value.to_number() {
            Some(n) => Ok(n),
            None => Err(RuntimeError {
                message: crate::runtime::requires(index + 1, name, TypeName::Number, value),
                line,
            }),
        },
        None => Err(RuntimeError {
            message: format!("Parameter #{} of {name} is missing.", index + 1),
            line,
        }),
    }
}

pub(crate) fn click(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let words = words_of(rt, values);
    let detail = core_ops::input::click_words(rt, &words, line)?;
    Ok(Value::Text(detail.into()))
}

pub(crate) fn obj_bind_method(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let object = values.first().cloned().unwrap_or(Value::Text("".into()));
    if !matches!(object, Value::Object(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjBindMethod", TypeName::Object, &object),
            line,
        });
    }
    let method = text_of(rt, values, 1);
    let bound = values.get(2..).map(|rest| rest.to_vec()).unwrap_or_default();
    Ok(core_ops::runtime_ops::obj_bind_method_raw(
        rt, object, method, bound,
    ))
}

pub(crate) fn exit_script(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let code = number_of(values, 0) as i32;
    Ok(core_ops::runtime_ops::exit_script_code(rt, code))
}

pub(crate) fn file_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let pattern = text_of(rt, values, 0);
    let attributes = core_ops::runtime_ops::file_attributes_raw(rt, &pattern, line)?;
    Ok(Value::Text(
        core_ops::runtime_ops::format_v1_file_attributes(&attributes).into(),
    ))
}

pub(crate) fn format(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(first) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    if matches!(first, Value::Object(_) | Value::List(_)) {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "Format", TypeName::String, first),
            line,
        });
    }
    let mut arguments = Vec::with_capacity(values.len());
    for value in values {
        arguments.push(match value {
            Value::Reference(reference) => rt
                .read_reference(reference)
                .unwrap_or_else(|| Value::Text("".into())),
            other => other.clone(),
        });
    }
    let pattern = match arguments.first() {
        Some(value @ (Value::Object(_) | Value::List(_))) => {
            return Err(RuntimeError {
                message: crate::runtime::requires(1, "Format", TypeName::String, value),
                line,
            });
        }
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    let round_half_away = rt.dialect().id() == crate::dialect::DialectId::V1;
    Ok(Value::Text(
        core_ops::strings::format_pattern(&pattern, &arguments, true, round_half_away, line)?
            .into(),
    ))
}

pub(crate) fn hotkey(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match values.first() {
        Some(Value::Text(text)) => text.to_string(),
        _ => {
            return Err(RuntimeError {
                message: "Parameter #1 of Hotkey is invalid.".to_string(),
                line,
            });
        }
    };
    if matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "ifwinactive" | "ifwinnotactive" | "ifwinexist" | "ifwinnotexist" | "if"
    ) {
        rt.set_the_error_level(Value::Text("0".into()));
        return Ok(Value::Text("".into()));
    }
    let Some(action) = values.get(1).cloned() else {
        return Err(RuntimeError {
            message: "Nonexistent hotkey.".to_string(),
            line,
        });
    };
    let raw_options = match values.get(2) {
        Some(value) => value.to_text(),
        None => String::new(),
    };
    let use_error_level = raw_options
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case("useerrorlevel"));
    let options = raw_options
        .split_whitespace()
        .filter(|word| !word.eq_ignore_ascii_case("useerrorlevel"))
        .collect::<Vec<_>>()
        .join(" ");
    let wrap_err = |rt: &mut Runtime<'_>, err: RuntimeError| -> Result<Value, RuntimeError> {
        if use_error_level {
            let code = if err.message.contains("Nonexistent hotkey") {
                5
            } else if err.message.contains("Invalid key") || err.message.contains("key name") {
                2
            } else {
                1
            };
            rt.set_the_error_level(Value::Text(code.to_string().into()));
            Ok(Value::Text("".into()))
        } else {
            Err(err)
        }
    };
    if let Value::Text(word) = &action {
        match word.to_lowercase().as_str() {
            "on" | "off" | "toggle" => {
                return match core_ops::runtime_ops::hotkey_toggle(rt, &name, word, line) {
                    Ok(v) => {
                        if use_error_level {
                            rt.set_the_error_level(Value::Text("0".into()));
                        }
                        Ok(v)
                    }
                    Err(e) => wrap_err(rt, e),
                };
            }
            _ => {}
        }
    }
    if let Value::Text(label) = &action {
        let label = match rt.the_substitution_of_the_v1(label, line) {
            Ok(label) => label,
            Err(failure) => return wrap_err(rt, crate::runtime::as_error(failure, line)),
        };
        return match core_ops::runtime_ops::hotkey_register_label(rt, name, label, options, line) {
            Ok(()) => {
                if use_error_level {
                    rt.set_the_error_level(Value::Text("0".into()));
                }
                Ok(Value::Text("".into()))
            }
            Err(err) => wrap_err(rt, err),
        };
    }
    match core_ops::runtime_ops::hotkey_register_callback(rt, name, &action, options, line) {
        Ok(()) => {
            if use_error_level {
                rt.set_the_error_level(Value::Text("0".into()));
            }
            Ok(Value::Text("".into()))
        }
        Err(err) => wrap_err(rt, err),
    }
}

pub(crate) fn is_label(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(rt, values, 0);
    Ok(Value::Int(
        if core_ops::runtime_ops::is_label_defined(rt, &name) {
            1
        } else {
            0
        },
    ))
}

pub(crate) fn is_object(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Int(0));
    Ok(Value::Int(
        if core_ops::runtime_ops::is_object_value(&value) {
            1
        } else {
            0
        },
    ))
}

pub(crate) fn load_picture(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let filename = values.first().map(|v| v.to_text()).unwrap_or_default();
    let options = values.get(1).map(|v| v.to_text()).unwrap_or_default();
    let handle = core_ops::runtime_ops::load_picture_raw(rt, &filename, &options, line)?;
    if let Some(value) = values.get(2) {
        if !matches!(value, Value::Reference(_)) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(3, "LoadPicture", "a VarRef", value),
                line,
            });
        }
        rt.write_reference(value, Value::Int(0));
    }
    Ok(Value::Int(handle))
}

pub(crate) fn mouse_click(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let spelled = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let x = values
        .get(1)
        .and_then(|value| value.to_number())
        .map(|number| number as i64);
    let y = values
        .get(2)
        .and_then(|value| value.to_number())
        .map(|number| number as i64);
    let raw_count = values
        .get(3)
        .and_then(|value| value.to_number())
        .unwrap_or(1.0);
    let options = values
        .get(5)
        .map(|value| value.to_text_in(rt).trim().to_lowercase())
        .unwrap_or_default();
    let rel_flag = values
        .get(6)
        .map(|value| value.to_text_in(rt).trim().to_lowercase())
        .unwrap_or_default();
    let relative = matches!(rel_flag.as_str(), "r" | "rel" | "relative");
    let detail = core_ops::input::mouse_click_raw(
        rt,
        &spelled,
        x,
        y,
        raw_count,
        &options,
        relative,
        true,
        line,
    )?;
    Ok(Value::Text(detail.into()))
}

pub(crate) fn mouse_click_drag(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let words = words_of(rt, values);
    core_ops::input::mouse_click_drag_words(rt, &words, true, line)?;
    Ok(Value::Int(1))
}

pub(crate) fn mouse_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mode = values
        .get(4)
        .map(|value| value.to_text_in(rt).trim().parse::<i64>().unwrap_or(0))
        .unwrap_or(0);
    let info = core_ops::input::mouse_get_pos_raw(rt, values.len() > 2, mode, false, line)?;
    let control_place = match info.control {
        core_ops::input::MouseControlInfo::Empty => Value::Text("".into()),
        core_ops::input::MouseControlInfo::Handle(h) => Value::Text(format!("0x{h:x}").into()),
        core_ops::input::MouseControlInfo::ClassNn(name) => Value::Text(name.into()),
    };
    let places = [
        Value::Int(info.x),
        Value::Int(info.y),
        if info.window != 0 {
            Value::Text(format!("0x{:x}", info.window).into())
        } else {
            Value::Text("".into())
        },
        control_place,
    ];
    for (index, place) in places.into_iter().enumerate() {
        let Some(value) = values.get(index) else {
            continue;
        };
        if !matches!(value, Value::Reference(_)) {
            return Err(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    index + 1,
                    "MouseGetPos",
                    "a VarRef",
                    value,
                ),
                line,
            });
        }
        rt.write_reference(value, place);
    }
    Ok(Value::Text("".into()))
}

pub(crate) fn mouse_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = values.get(2);
    let relative = match values.get(3) {
        None => false,
        Some(value) => {
            let text = value.to_text_in(rt);
            let text = text.trim();
            if text.is_empty() {
                false
            } else if text.eq_ignore_ascii_case("R") {
                true
            } else {
                return Err(RuntimeError {
                    message: "Parameter #4 of MouseMove is invalid.".into(),
                    line,
                });
            }
        }
    };
    let x = number_of(values, 0) as i64;
    let y = number_of(values, 1) as i64;
    let detail = core_ops::input::mouse_move_raw(rt, x, y, relative, line)?;
    Ok(Value::Text(detail.into()))
}

pub(crate) fn ord(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    Ok(Value::Int(core_ops::strings::ord_first_codepoint(&text)))
}

pub(crate) fn send(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    if core_ops::runtime_ops::send_mode_is_play() {
        return send_play(rt, values, line, variant);
    }
    send_event(rt, values, line, variant)
}

pub(crate) fn send_event(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let sleep_braces = rt.dialect().carries_the_sleep_of_a_send();
    let said = core_ops::input::send_keys_parts(rt, &text, sleep_braces, line)?;
    Ok(Value::Text(said.into()))
}

pub(crate) fn send_input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    send_event(rt, values, line, variant)
}

pub(crate) fn send_play(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(rt, values, 0);
    let (delay_ms, duration_ms) = core_ops::runtime_ops::play_delays();
    let sleep_braces = rt.dialect().carries_the_sleep_of_a_send();
    let said =
        core_ops::input::send_play_parts(rt, &text, sleep_braces, delay_ms, duration_ms, line)?;
    Ok(Value::Text(said.into()))
}

pub(crate) fn send_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let raw = values.first().map(|v| v.to_text()).unwrap_or_default();
    let said = core_ops::input::send_text_raw(rt, &raw, line)?;
    Ok(Value::Text(said.into()))
}

pub(crate) fn send_level(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let level = values
        .first()
        .and_then(|v| v.to_text().trim().parse::<i32>().ok());
    let Some(level) = level.filter(|l| (0..=100).contains(l)) else {
        return Ok(Value::Int(core_ops::runtime_ops::current_send_level()));
    };
    Ok(Value::Int(core_ops::runtime_ops::swap_send_level_raw(
        level,
    )))
}

pub(crate) fn set_default_mouse_speed(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let speed = require_number_arg(values, 0, "SetDefaultMouseSpeed", line)?;
    if !(0.0..=100.0).contains(&speed) {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(1, "SetDefaultMouseSpeed"),
            line,
        });
    }
    let previous =
        core_ops::runtime_ops::set_default_mouse_speed_raw(rt, speed as i64, line)?;
    Ok(Value::Int(previous))
}

pub(crate) fn set_reg_view(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = match values.first() {
        Some(Value::Int(32)) => 32,
        Some(Value::Int(64)) => 64,
        Some(Value::Text(text)) if text == "32" => 32,
        Some(Value::Text(text)) if text == "64" => 64,
        Some(Value::Text(text)) if text.eq_ignore_ascii_case("default") => 0,
        _ => {
            return Err(RuntimeError {
                message: crate::runtime::invalid_parameter(1, "SetRegView"),
                line,
            });
        }
    };
    Ok(Value::Text(
        core_ops::runtime_ops::set_reg_view_raw(wanted).into(),
    ))
}

pub(crate) fn set_timer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let omitted = match values.first() {
        None | Some(Value::Unset | Value::Skipped) => true,
        Some(Value::Text(t)) if t.trim().is_empty() => true,
        Some(_) => false,
    };
    let (name, function) = if omitted {
        if let Some((cur_name, cur_fn)) = rt.current_timer().cloned() {
            (cur_name, cur_fn)
        } else {
            return Err(RuntimeError {
                message: "Parameter #1 must not be blank in this case.".to_string(),
                line,
            });
        }
    } else {
        let first = values.first().expect("not omitted");
        (
            core_ops::runtime_ops::the_name_of_the_timer(first),
            core_ops::runtime_ops::the_function_of_the_timer(first),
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
    core_ops::runtime_ops::apply_timer_raw(
        rt,
        &name,
        function.as_ref(),
        off,
        period,
        priority,
    );
    Ok(Value::Int(1))
}

pub(crate) fn set_title_match_mode(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if let Some(first) = values.first()
        && let Some(previous) = core_ops::runtime_ops::set_title_match_mode_raw(first)
    {
        return Ok(previous);
    }
    Err(RuntimeError {
        message: crate::runtime::invalid_parameter(1, "SetTitleMatchMode"),
        line,
    })
}

pub(crate) fn sleep(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let millis = number_of(values, 0).clamp(0.0, 60_000.0) as u64;
    core_ops::runtime_ops::sleep_ms(rt, millis, line)?;
    Ok(Value::Int(millis as i64))
}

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
    core_ops::runtime_ops::sound_beep_ms(rt, frequency, duration, line)?;
    Ok(Value::Int(1))
}

pub(crate) fn str_len(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if let Some(Value::Text(s)) = values.first() {
        return Ok(Value::Int(core_ops::strings::str_len_code_units(s.as_str())));
    }
    let text = text_of(rt, values, 0);
    Ok(Value::Int(core_ops::strings::str_len_code_units(&text)))
}

pub(crate) fn trim(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let text_owned;
    let text: &str = match values.first() {
        Some(Value::Text(s)) => s.as_str(),
        _ => {
            text_owned = text_of(rt, values, 0);
            text_owned.as_str()
        }
    };
    let mode = core_ops::strings::TrimMode::from_variant(variant);
    let trimmed: &str = match values.get(1) {
        None | Some(Value::Unset) => core_ops::strings::trim_str(text, None, mode),
        Some(arg) => {
            let omit_owned;
            let omit: &str = match arg {
                Value::Text(s) => s.as_str(),
                _ => {
                    omit_owned = arg.to_text_in(rt);
                    omit_owned.as_str()
                }
            };
            core_ops::strings::trim_str(text, Some(omit), mode)
        }
    };
    Ok(Value::Text(trimmed.into()))
}

pub(crate) fn ver_compare(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = text_of(rt, values, 0);
    let second = text_of(rt, values, 1);
    Ok(Value::Int(core_ops::version::ver_compare(&first, &second)))
}
