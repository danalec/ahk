//! Dialect-neutral runtime, timer, file, picture, hotkey, and setting primitives.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::desktop::PictureOptions;
use crate::hotkeys::{self, Kind, Shape};
use crate::runtime::{Runtime, RuntimeError, TypeName, Value};
use crate::settings;

/// Pause execution for `millis` while allowing timers to fire.
pub fn sleep_ms(rt: &mut Runtime<'_>, millis: u64, line: u32) -> Result<(), RuntimeError> {
    rt.the_run_waits_for(millis, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

/// Emit a speaker tone of `frequency` Hz (validated to `37..=32767`) for `duration` ms.
pub fn sound_beep_ms(
    rt: &mut Runtime<'_>,
    frequency: f64,
    duration_ms: f64,
    line: u32,
) -> Result<(), RuntimeError> {
    if !(37.0..=32767.0).contains(&frequency) {
        return Err(RuntimeError {
            message: "the frequency of a tone is between 37 and 32767.".into(),
            line,
        });
    }
    let duration = if duration_ms > 0.0 {
        duration_ms as u64
    } else {
        150
    };
    rt.desktop()
        .sound_beep(frequency, duration)
        .map(|_| ())
        .map_err(|message| RuntimeError { message, line })
}

/// Terminate script execution with `code`.
pub fn exit_script_code(rt: &mut Runtime<'_>, code: i32) -> Value {
    rt.exit_with(code);
    Value::Int(code as i64)
}

/// Whether a script label exists in the current runtime scope.
pub fn is_label_defined(rt: &Runtime<'_>, name: &str) -> bool {
    rt.has_label(name)
}

/// Whether `value` is an object reference (anything other than Int/Float/Text).
pub fn is_object_value(value: &Value) -> bool {
    !matches!(value, Value::Int(_) | Value::Float(_) | Value::Text(_))
}

/// Parse picture options (`Wn`, `Hn`, `IconN`) without inspecting any dialect.
pub fn parse_picture_options(options: &str) -> PictureOptions {
    let mut read = PictureOptions::default();
    for token in options.split([' ', '\t']).filter(|token| !token.is_empty()) {
        let mut letters = token.chars();
        let letter = letters.next().unwrap_or_default().to_ascii_lowercase();
        let rest = letters.as_str();
        let number = if rest.is_empty() {
            None
        } else {
            rest.parse::<f64>().ok().map(|n| n as i64)
        };
        match letter {
            'w' => read.width = number,
            'h' => read.height = number,
            'i' => read.icon = number,
            _ => {}
        }
    }
    read
}

/// Load a picture file using `desktop().load_picture`, returning the handle (`0` if not found).
pub fn load_picture_raw(
    rt: &mut Runtime<'_>,
    filename: &str,
    options: &str,
    line: u32,
) -> Result<i64, RuntimeError> {
    let parsed = parse_picture_options(options);
    let handle = rt
        .desktop()
        .load_picture(filename, &parsed)
        .map_err(|message| RuntimeError { message, line })?;
    Ok(handle.unwrap_or(0) as i64)
}

/// Query raw attribute letters for `pattern` from the desktop.
pub fn file_attributes_raw(
    rt: &mut Runtime<'_>,
    pattern: &str,
    line: u32,
) -> Result<Vec<String>, RuntimeError> {
    rt.desktop()
        .attributes_of_the_pattern(pattern, "")
        .map_err(|message| RuntimeError { message, line })
}

/// Format file attributes in the canonical classic order (`RASHNDOCT`, omitting `E`).
pub fn format_v1_file_attributes(letters: &[String]) -> String {
    let mut present = Vec::new();
    for letter in letters {
        present.extend(letter.chars());
    }
    let mut text = String::new();
    for letter in ['R', 'A', 'S', 'H', 'N', 'D', 'O', 'C', 'T'] {
        if present.contains(&letter) {
            text.push(letter);
        }
    }
    text
}

/// Create a bound-method callable object targeting `object.method(bound...)`.
pub fn obj_bind_method_raw(
    rt: &mut Runtime<'_>,
    object: Value,
    method: String,
    bound: Vec<Value>,
) -> Value {
    rt.bound_method_with_args(object, method, bound)
}

/// Extract callback object for anonymous timer targets (`func`/`boundfunc`/`closure` without a name).
pub fn the_function_of_the_timer(value: &Value) -> Option<Value> {
    let Value::Object(object) = value else {
        return None;
    };
    let class = object.borrow().class.clone();
    if !matches!(class.as_str(), "func" | "boundfunc" | "closure") {
        return None;
    }
    let name = object
        .borrow()
        .value_of("name")
        .map(|name| name.to_text())
        .unwrap_or_default();
    if name.is_empty() {
        return Some(value.clone());
    }
    None
}

/// Extract label/function name for a timer target.
pub fn the_name_of_the_timer(value: &Value) -> String {
    if let Value::Object(object) = value {
        let object = object.borrow();
        if matches!(object.class.as_str(), "func" | "boundfunc" | "closure") {
            let name = object
                .value_of("name")
                .map(|name| name.to_text())
                .unwrap_or_default();
            if !name.is_empty() {
                return name;
            }
            return String::from("Object");
        }
    }
    value.to_text()
}

/// Apply or delete a timer on `rt` with explicit resolved period/priority.
pub fn apply_timer_raw(
    rt: &mut Runtime<'_>,
    name: &str,
    function: Option<&Value>,
    off: bool,
    period: f64,
    priority: i64,
) {
    if off || period == 0.0 {
        rt.delete_timer(name, function);
        return;
    }
    let (period_ms, once) = if period > 0.0 {
        (period as u64, false)
    } else {
        ((-period) as u64, true)
    };
    rt.add_the_timer_with_a_function(name, function.cloned(), period_ms, priority, once);
}

// -- Neutral settings accessors (wrapping crate::settings) ---------------------

pub fn send_mode_is_play() -> bool {
    settings::send_mode_is_play()
}

pub fn play_delays() -> (i64, i64) {
    settings::play_delays()
}

pub fn current_send_level() -> i64 {
    settings::the_send_level()
}

pub fn swap_send_level_raw(level: i32) -> i64 {
    settings::swap_send_level_value(level)
}

pub fn set_reg_view_raw(view: i32) -> String {
    settings::swap_reg_view_value(view)
}

pub fn set_title_match_mode_raw(first: &Value) -> Option<Value> {
    settings::swap_title_match_setting(first)
}

pub fn set_default_mouse_speed_raw(
    rt: &mut Runtime<'_>,
    speed: i64,
    line: u32,
) -> Result<i64, RuntimeError> {
    let previous = settings::swap_mouse_speed_value(speed as i32);
    rt.desktop()
        .set_mouse_speed(speed)
        .map_err(|message| RuntimeError { message, line })?;
    Ok(previous)
}

pub fn key_code(name: &str) -> u32 {
    settings::key_code(name)
}

pub fn com_obj_error() -> bool {
    settings::com_obj_error()
}

pub fn set_com_obj_error(on: bool) {
    settings::set_com_obj_error(on);
}

pub fn set_send_mode(mode: &str) -> Result<&'static str, String> {
    settings::set_send_mode(mode)
}

pub fn read_setting(name: &str) -> Option<Result<Value, &'static str>> {
    settings::value_of(name)
}

pub fn write_setting(name: &str, value: &Value) -> Option<Result<Value, String>> {
    settings::write_of(name, value)
}

pub fn file_encoding() -> &'static str {
    settings::file_encoding()
}

pub fn is_a_code_page(name: &str) -> bool {
    settings::is_a_code_page(name)
}

pub fn title_match_mode() -> crate::desktop::TitleMatch {
    settings::title_match_mode()
}

pub fn menu_origin() -> crate::desktop::TheOriginOfTheMenu {
    settings::the_origin_of_the_menu()
}

pub fn set_detect_hidden_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_detect_hidden_text(rt, values, line, variant)
}

pub fn set_detect_hidden_windows(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_detect_hidden_windows(rt, values, line, variant)
}

pub fn set_store_caps_lock_mode(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_store_caps_lock_mode(rt, values, line, variant)
}

pub fn set_coord_mode_target(target: &str, relative: &str) {
    settings::set_the_coord_mode_of_the_v1(target, relative);
}

pub fn set_control_delay_ms(delay: i32) -> i32 {
    settings::set_the_control_delay_of_the_v1(delay)
}

pub fn set_win_delay(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_win_delay(rt, values, line, variant)
}

pub fn set_mouse_delay(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_mouse_delay(rt, values, line, variant)
}

pub fn set_key_delay(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    settings::set_key_delay(rt, values, line, variant)
}

pub fn set_default_file_encoding(name: &str) -> Result<&'static str, String> {
    settings::set_file_encoding_of_the_v1(name)
}

pub fn builtin_var_lookup(name: &str, rt: &mut Runtime<'_>) -> Option<Result<Value, RuntimeError>> {
    crate::variables::lookup(name, rt)
}

pub fn builtin_var_write(
    name: &str,
    op: crate::ast::AssignOp,
    value: &Value,
    line: u32,
    rt: &mut Runtime<'_>,
) -> Option<Result<Value, RuntimeError>> {
    crate::variables::write(name, op, value, line, rt)
}

pub fn builtin_var_refusal(name: &str) -> Option<&'static str> {
    crate::variables::refusal_of(name)
}

// -- Neutral hotkey operations (wrapping crate::hotkeys) -----------------------

pub fn hotkey_toggle(
    rt: &mut Runtime<'_>,
    name: &str,
    word: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    hotkeys::toggle(rt, name, word, line)
}

pub fn hotkey_register_callback(
    rt: &mut Runtime<'_>,
    name: String,
    action: &Value,
    options: String,
    line: u32,
) -> Result<(), RuntimeError> {
    let (function, takes_name, callback) = hotkeys::action_of_callback(action, rt, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))?;
    let shape = Shape {
        kind: Kind::Hotkey,
        name,
        function,
        takes_name,
        options,
        object: None,
        callback,
    };
    hotkeys::register(rt, shape, line).map_err(|failure| crate::runtime::as_error(failure, line))
}

pub fn hotkey_register_label(
    rt: &mut Runtime<'_>,
    name: String,
    label: String,
    options: String,
    line: u32,
) -> Result<(), RuntimeError> {
    let shape = Shape {
        kind: Kind::Hotkey,
        name,
        function: label,
        takes_name: false,
        options,
        object: None,
        callback: None,
    };
    hotkeys::register_the_label(rt, shape, line)
        .map_err(|failure| crate::runtime::as_error(failure, line))
}

// -- Neutral error, file-arg, and date-math primitives -------------------------

/// Wrap a desktop error message into a [`RuntimeError`] on `line`.
pub fn desktop_failure(message: String, line: u32) -> RuntimeError {
    RuntimeError { message, line }
}

/// Extract a non-empty file path parameter from `values[index]` or report an invalid-parameter error.
pub fn file_path_arg(
    values: &[Value],
    index: usize,
    named: usize,
    name: &str,
    line: u32,
) -> Result<String, RuntimeError> {
    let text = values
        .get(index)
        .map(|value| value.to_text())
        .unwrap_or_default();
    if text.is_empty() {
        return Err(RuntimeError {
            message: format!("Parameter #{named} of {name} is invalid."),
            line,
        });
    }
    Ok(text)
}

/// Extract an optional boolean flag parameter from `values[index]` (defaulting to `false` when omitted).
pub fn file_flag_arg(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<bool, RuntimeError> {
    let Some(value) = values.get(index) else {
        return Ok(false);
    };
    let number = value.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::requires(index + 1, name, TypeName::Number, value),
        line,
    })?;
    Ok(number != 0.0)
}

/// Milliseconds since the Unix epoch in UTC for a civil [`crate::date::DateTime`].
pub fn to_unix_millis(date: &crate::date::DateTime) -> i64 {
    let year = date.year - i64::from(date.month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year =
        (153 * (date.month + if date.month > 2 { -3 } else { 9 }) + 2) / 5 + date.day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    days * 86_400_000
        + date.hour * 3_600_000
        + date.minute * 60_000
        + date.second * 1000
        + date.millisecond
}
