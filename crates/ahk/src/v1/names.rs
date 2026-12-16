//! The names of the v1 that the tree answers now.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! answer of each one of them, and the way the argument of the ones that
//! ask for a name arrives.
//!
//! The handler of a name of the v1 that the v2 shares is the handler of the
//! v2, and the handler of the names that are here is one of their own.

use alloc::format;
use alloc::string::{String, ToString};

use crate::ast::BinaryOp;
use crate::runtime::{Runtime, RuntimeError, Value};

/// The letters that the v1 does not accept in the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02
/// (the probe of the measurement): the name that the script builds may not have a space,
/// a tab, or one of the characters that are special in an expression. The
/// `#`, the `$` and the `@` are legal in the name of a variable, even
/// though they are special somewhere else.
pub(crate) fn the_illegal_letters_of_a_name() -> &'static [char] {
    &[
        ' ', '\t', '!', '"', '%', '&', '\'', '(', ')', '*', '+', ',', '-', '.', '/', ':', ';', '<',
        '=', '>', '?', '[', '\\', ']', '^', '`', '{', '|', '}', '~',
    ]
}

/// The place of the argument of this function that asks for the name of a
/// variable.
///
/// Measured on the binary of v1.1.37.02: the `IsSet` asks
/// for the name of the variable and not for its value -- `IsSet(y)` asks
/// whether the variable `y` has a value, and not whether the value of `y`
/// is the name of a variable -- and the `IsByRef` asks for the name as
/// well. The `IsFunc` asks for the value.
pub(crate) fn the_place_of_the_argument_that_wants_the_name(name: &str) -> Option<usize> {
    // The name is read without a copy of it: the question is asked for
    // every call of a built-in, and the copy of the name of it is a block
    // of the heap in every one of those calls.
    if name.eq_ignore_ascii_case("isset") || name.eq_ignore_ascii_case("isbyref") {
        Some(0)
    } else {
        None
    }
}

/// The place of the argument of this function that asks for the variable of
/// the caller and not for its value.
///
/// Measured on the binary of v1.1.37.02: the
/// `VarSetCapacity` takes the variable itself and not its value --
/// `VarSetCapacity(y, 100)` empties `y`, and a target that is not a
/// variable is answered with zero -- and the variable is the first
/// argument. The `StrReplace` takes the variable that receives the number
/// of the replacements, and that variable is the fourth argument.
/// Whether every argument of this function that is a naked variable keeps
/// the variable of the caller.
///
/// Measured on the binary of v1.1.37.02: the `DllCall` of
/// the v1 writes the answer of the machine into the variable that the
/// parameter names. The source of the v1 says it at the line 13619 of
/// `script2.cpp`: "Output parameters are copied back only if its
/// counterpart parameter is a naked variable."
pub(crate) fn every_argument_that_is_a_variable_keeps_it(name: &str) -> bool {
    name.eq_ignore_ascii_case("DllCall")
}

/// The place of the argument of this function that asks for the variable of
/// the caller and not for its value.
pub(crate) fn the_place_of_the_argument_that_wants_the_variable(name: &str) -> Option<usize> {
    // The name is read without a copy of it: the question is asked for
    // every call of a built-in, and the copy of the name of it is a block
    // of the heap in every one of those calls.
    if name.eq_ignore_ascii_case("varsetcapacity") {
        Some(0)
    } else if name.eq_ignore_ascii_case("strreplace") {
        Some(3)
    } else if name.eq_ignore_ascii_case("numput") {
        // The target of a `NumPut`/`NumGet` is a variable or an address:
        // a bare variable goes as the reference of its memory, and an
        // expression goes as the number that is the address.
        Some(1)
    } else if name.eq_ignore_ascii_case("numget") {
        Some(0)
    } else if name.eq_ignore_ascii_case("loadpicture") {
        // Read in the CHM of the v1.1.37.02 (`LoadPicture.htm`): the third
        // parameter is `OutImageType`, the name of the variable that the
        // command writes into.
        Some(2)
    } else if name.eq_ignore_ascii_case("regexmatch") {
        // `RegExMatch(Haystack, Needle, OutputVar, StartingPos)` and
        // `RegExReplace(Haystack, Needle, Repl, OutputVarCount, Limit, Start)`.
        Some(2)
    } else if name.eq_ignore_ascii_case("regexreplace") {
        Some(3)
    } else if name.eq_ignore_ascii_case("lv_gettext") || name.eq_ignore_ascii_case("tv_gettext") {
        // `LV_GetText(OutputVar, RowNumber, ColumnNumber)` and
        // `TV_GetText(OutputVar, ItemID)`.
        Some(0)
    } else {
        None
    }
}

/// `SetFormat, Integer, H`: the format of the numbers of the v1.
///
/// Measured on the binary of v1.1.37.02: the number type is
/// "Integer", "IntegerFast", "Float" or "FloatFast", the format of the
/// whole numbers is "D", "H" or "h", and the format of the floats is
/// "<width>.<decimals>" with an optional "e" for the scientific notation.
/// The value that is not a format is refused with "Parameter #2 invalid."
/// and the value in the `Extra`.
pub(crate) fn set_format(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = |index: usize| {
        values
            .get(index)
            .map(|value| value.to_text_in(rt))
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let number_type = text(0);
    let format = text(1);
    match super::parameters::the_kind_of_a_number(&number_type) {
        Some(super::parameters::TheKindOfANumber::Integer) => {
            let format = match super::parameters::the_format_of_the_whole_numbers(&format) {
                Some(format) => format,
                None => {
                    return Err(RuntimeError {
                        message: format!("Parameter #2 invalid.\n     Specifically: {format}"),
                        line,
                    });
                }
            };
            rt.set_integer_format_mode(format, number_type.eq_ignore_ascii_case("integerfast"));
        }
        Some(super::parameters::TheKindOfANumber::Float) => {
            let name = super::parameters::the_name_of_the_format_of_the_floats(&format);
            let parsed = match super::parameters::the_format_of_the_floats(&format) {
                Some(format) => format,
                None => {
                    return Err(RuntimeError {
                        message: format!("Parameter #2 invalid.\n     Specifically: {format}"),
                        line,
                    });
                }
            };
            rt.set_float_format(parsed, &name);
        }
        None => {
            return Err(RuntimeError {
                message: format!("Parameter #1 invalid.\n     Specifically: {number_type}"),
                line,
            });
        }
    }
    Ok(Value::Text("".into()))
}

/// `AutoTrim, On`: the trim of the text of a legacy assignment.
///
/// Measured on the binary of v1.1.37.02: the command turns
/// the trim on and off, and the value that it does not know is refused with
/// "Parameter #1 invalid." and the value in the `Extra`.
pub(crate) fn auto_trim(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = the_one_parameter_of_a_command(rt, values);
    let trimmed = text.trim();
    match super::parameters::the_switch_of_the_v1(trimmed) {
        Some(trim) => rt.set_auto_trim(trim),
        None => {
            return Err(RuntimeError {
                message: format!("Parameter #1 invalid.\n     Specifically: {trimmed}"),
                line,
            });
        }
    }
    Ok(Value::Text("".into()))
}

/// `SetBatchLines, 20`: the number of the lines that the script runs at once.
///
/// Measured on the binary of v1.1.37.02: the parameter is a
/// whole number, and the value that is not one is refused with "Parameter #1
/// invalid." and the value in the message. The hex is a whole number as well
/// -- the "0x10" is sixteen -- and the number that is written is the one that
/// the name of the variable says: the "007" is seven. The zero is the default
/// of the dialect, and it is ten.
pub(crate) fn set_batch_lines(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = the_one_parameter_of_a_command(rt, values);
    let trimmed = text.trim();
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_SETBATCHLINES):
    // the "ms" anywhere in the text is the new mode, and `ArgToInt` reads
    // the number at the start of the text (zero when there is none).
    let is_ms = trimmed.to_ascii_lowercase().contains("ms");
    let number = crate::v1::the_whole_number_at_the_start_of_a_text(trimmed).unwrap_or(0);
    // The zero of the old mode is the default of the dialect, and it is ten;
    // the zero of the new mode is zero milliseconds.
    let number = if number == 0 && !is_ms { 10 } else { number };
    let formatted = if is_ms {
        format!("{number}ms")
    } else {
        number.to_string()
    };
    rt.set_batch_lines(&formatted);
    Ok(Value::Text("".into()))
}

/// The text of the parameter of a command of the v1 that takes one.
///
/// Measured on the binary of v1.1.37.02: the command takes the
/// parameter that it wants, and the text that is left of the line goes into it,
/// with a comma and a space between: the "AutoTrim, On, extra" is the
/// "On, extra", and it is refused because it is not "On".
pub(crate) fn the_one_parameter_of_a_command(
    rt: &Runtime<'_>,
    values: &[Value],
) -> String {
    let mut text = String::new();
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            text.push_str(", ");
        }
        text.push_str(&rt.the_text_of(value));
    }
    text
}

/// `StringCaseSense, On`: the sense of the case of the comparisons.
///
/// Measured on the binary of v1.1.37.02: the command takes
/// "On", "Off" or "Locale", and the numbers one and zero are the two
/// first. The value that it does not know is refused with "Parameter #1
/// invalid." and the value in the `Extra`.
pub(crate) fn string_case_sense(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = the_one_parameter_of_a_command(rt, values);
    let trimmed = text.trim();
    let sense = match super::parameters::the_case_sense_of_the_v1(trimmed) {
        Some(sense) => sense,
        None => {
            return Err(RuntimeError {
                message: format!("Parameter #1 invalid.\n     Specifically: {trimmed}"),
                line,
            });
        }
    };
    rt.set_case_sense(sense);
    Ok(Value::Text("".into()))
}

/// `DetectHiddenText, On`: the text of the hidden windows is read.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the word "On" and the word "Off" -- and the numbers one and zero --
/// and the v2 takes a value that is true when it is not empty.
pub(crate) fn set_detect_hidden_text_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = super::parameters::the_switch_of_the_v1(
        &values
            .first()
            .map(|value| value.to_text_in(rt))
            .unwrap_or_default(),
    )
    .unwrap_or(false);
    crate::settings::set_detect_hidden_text(rt, &[Value::Int(on as i64)], line, 0)
}

/// `DetectHiddenWindows, On`: the windows that are hidden are found.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the word "On" and the word "Off" -- and the numbers one and zero --
/// and the v2 takes a value that is true when it is not empty.
pub(crate) fn set_detect_hidden_windows_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = super::parameters::the_switch_of_the_v1(
        &values
            .first()
            .map(|value| value.to_text_in(rt))
            .unwrap_or_default(),
    )
    .unwrap_or(false);
    crate::settings::set_detect_hidden_windows(rt, &[Value::Int(on as i64)], line, 0)
}

/// `SetStoreCapsLockMode, On`: whether the state of the caps lock is put back.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the word "On" and the word "Off" -- and the numbers one and zero --
/// and the v2 takes a value that is true when it is not empty.
pub(crate) fn set_store_caps_lock_mode_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let on = super::parameters::the_switch_of_the_v1(
        &values
            .first()
            .map(|value| value.to_text_in(rt))
            .unwrap_or_default(),
    )
    .unwrap_or(false);
    crate::settings::set_store_caps_lock_mode(rt, &[Value::Int(on as i64)], line, 0)
}

/// `CoordMode, Mouse, Screen`: the way the coordinates are read.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the target -- the "abc" changes nothing -- and the mode that it
/// does not know sets every mode to the "Event". The v2 refuses the target
/// and the mode that it does not know.
pub(crate) fn coord_mode_of_the_v1(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .map(|value| value.to_text_in(_rt))
        .unwrap_or_default();
    let relative = values
        .get(1)
        .map(|value| value.to_text_in(_rt))
        .unwrap_or_default();
    crate::settings::set_the_coord_mode_of_the_v1(&target, &relative);
    Ok(Value::Text("".into()))
}

/// `SetControlDelay, 20`: the pause after a change of a control.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the parameter -- the "abc" is zero and the "20abc" is zero -- and
/// the number that does not fit in the machine wraps around it. The v2
/// refuses a parameter that is not a number and a delay that is out of the
/// range of the machine.
pub(crate) fn set_control_delay_of_the_v1(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text_in(_rt))
        .unwrap_or_default();
    let delay = crate::v1::the_number_of_a_text(&text)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i32;
    let previous = crate::settings::set_the_control_delay_of_the_v1(delay);
    Ok(Value::Int(previous as i64))
}

/// `SetWinDelay, 20`: the pause after a windowing function.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the parameter -- the "abc" is zero -- and the v2 refuses a
/// parameter that is not a number.
pub(crate) fn set_win_delay_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let delay = crate::v1::the_number_of_a_text(&text)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    crate::settings::set_win_delay(rt, &[Value::Float(delay)], line, 0)
}

/// `SetMouseDelay, 20`: the pause after a movement of the mouse.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the mode -- the "abc" is not the "Play" -- and the v2 refuses it.
pub(crate) fn set_mouse_delay_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay = values
        .first()
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    let mode = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let mode = if mode.trim().eq_ignore_ascii_case("play") {
        "Play"
    } else {
        ""
    };
    crate::settings::set_mouse_delay(
        rt,
        &[Value::Float(delay), Value::Text(mode.to_string().into())],
        line,
        0,
    )
}

/// `SetKeyDelay, 20`: the pause between the keys.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the mode -- the "abc" is not the "Play" -- and the v2 refuses it.
pub(crate) fn set_key_delay_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay_val = values
        .first()
        .and_then(|value| value.to_number())
        .map(Value::Float)
        .unwrap_or(Value::Unset);
    let raw_p1 = values.get(1);
    let raw_p2 = values.get(2);
    let (duration_val, play) = if raw_p2.is_none()
        && raw_p1
            .map(|value| value.to_text_in(rt).trim().eq_ignore_ascii_case("play"))
            .unwrap_or(false)
    {
        (Value::Unset, "Play")
    } else {
        let duration = raw_p1
            .and_then(|value| value.to_number())
            .map(Value::Float)
            .unwrap_or(Value::Unset);
        let play_flag = if raw_p2
            .map(|value| value.to_text_in(rt).trim().eq_ignore_ascii_case("play"))
            .unwrap_or(false)
        {
            "Play"
        } else {
            ""
        };
        (duration, play_flag)
    };
    crate::settings::set_key_delay(
        rt,
        &[delay_val, duration_val, Value::Text(play.to_string().into())],
        line,
        0,
    )
}

/// `FileEncoding, UTF-8`: the encoding the files are opened with.
///
/// Measured on the binary of v1.1.37.02: the text that is
/// empty changes nothing, and the v2 refuses it.
pub(crate) fn file_encoding_of_the_v1(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(_rt))
        .unwrap_or_default();
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILEENCODING):
    // the blank is the code page of the machine, and the encoding is the
    // one of ConvertFileEncoding (UTF-8, UTF-8-RAW, UTF-16, UTF-16-RAW or
    // CPnnn). The code page 65001 is UTF-8 and 1200 is UTF-16.
    let normalized = match super::the_encoding_option_of_the_v1(&name) {
        Some(text) if text.is_empty() => "CP0".to_string(),
        Some(text) => text,
        None => {
            return Err(RuntimeError {
                message: format!("Parameter #1 invalid.\n     Specifically: {name}"),
                line,
            });
        }
    };
    crate::settings::set_file_encoding_of_the_v1(&normalized)
        .map(|encoding| Value::Text(encoding.to_string().into()))
        .map_err(|message| RuntimeError { message, line })
}

/// The text of a value of a command, without the quotes that surround it.
///
/// Measured on the binary of v1.1.37.02: the numbers of the
/// `Transform` are the numbers of the text without its quotes: `Ceil, "1.2"`
/// is 2, and `Abs, "-5"` is "5". The `Asc` and the `Deref` see the text as
/// it is.
fn the_text_without_the_quotes(text: &str) -> &str {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        return &trimmed[1..trimmed.len() - 1];
    }
    // The text that is not quoted keeps its whitespace: the expression of
    // the `Transform` is the text with the spaces that it has, and the
    // `Abs, "  -5 "` is "5 ".
    text
}

/// Whether the command of this name has a body.
///
/// Measured on the binary of v1.1.37.02: the `IfInString`,
/// the `IfNotInString` and the `IfMsgBox` have an action: the command that
/// is on the same line, the block, or the statement of the next line.
pub(crate) fn the_command_has_a_body(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "ifinstring"
            | "ifnotinstring"
            | "ifmsgbox"
            | "ifexist"
            | "ifnotexist"
            | "ifequal"
            | "ifnotequal"
            | "ifless"
            | "iflessorequal"
            | "ifgreater"
            | "ifgreaterorequal"
            | "ifwinactive"
            | "ifwinnotactive"
            | "ifwinexist"
            | "ifwinnotexist"
    )
}

/// Whether the command of this name is the `else` of the v1.
///
/// Measured on the binary of v1.1.37.02: the `else` of the v1
/// is a command of its own, and it takes no parameter.
pub(crate) fn the_command_is_the_else(name: &str) -> bool {
    name.to_lowercase() == "else"
}

/// The condition of the `IfInString` of the v1.
///
/// Measured on the binary of v1.1.37.02: the command holds
/// when the text of the needle is in the variable, and the sense of the
/// case says whether the letters of them are the same. The needle that is
/// not there is a failure.
pub(crate) fn if_in_string(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_search(rt, values, line, "IfInString")
}

/// The condition of the `IfNotInString` of the v1.
///
/// Measured on the binary of v1.1.37.02: the command is the
/// other side of the `IfInString`.
pub(crate) fn if_not_in_string(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_search(rt, values, line, "IfNotInString")
}

/// The condition of a search of the v1 that has a body.
///
/// Measured on the binary of v1.1.37.02: the command holds
/// when the text of the needle is in the variable, and the sense of the
/// case says whether the letters of them are the same.
///
/// The needle that is empty is a refusal of the load, and not of the run:
/// the number of the parameters is checked there, and the needle that is
/// written as nothing does not count. The needle that becomes empty at the
/// run -- the substitution of a name that has no value -- is a text that is
/// in every text, and the command holds.
fn the_condition_of_the_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    name: &str,
) -> Result<Value, RuntimeError> {
    let haystack = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let needle = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let holds = crate::runtime::the_text_contains(&haystack, &needle, rt.case_sense().the_method());
    Ok(Value::Int(if name == "IfNotInString" {
        !holds
    } else {
        holds
    } as i64))
}

/// The condition of the `IfMsgBox` of the v1.
///
/// Measured on the binary of v1.1.37.02: the command holds when the person
/// pressed the button that is named, a box that closed by itself because its
/// time ran out is the "Timeout", and the case of the letters does not
/// matter. A name that is not a button is the number zero, and so is a box
/// that was never shown: the condition holds when the two are the same
/// (`ConvertMsgBoxResult` of `script.h:1672` and `g->MsgBoxResult` of
/// `script.cpp:11046`). The spaces around the name are not a part of it.
pub(crate) fn if_msg_box(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let named = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let pressed = rt
        .the_button_of_the_last_msg_box
        .clone()
        .unwrap_or_default();
    let holds = the_number_of_a_button(&named) == the_number_of_a_button(&pressed);
    Ok(Value::Int(holds as i64))
}

/// The number of a button of the v1: the `ID` of the machine, and the
/// `AHK_TIMEOUT` of a box that closed by itself. A name that is not a
/// button is the zero.
fn the_number_of_a_button(name: &str) -> i64 {
    match name.trim().to_lowercase().as_str() {
        "ok" => 1,
        "cancel" => 2,
        "abort" => 3,
        "retry" => 4,
        "ignore" => 5,
        "yes" => 6,
        "no" => 7,
        "tryagain" => 10,
        "continue" => 11,
        "timeout" => -2,
        _ => 0,
    }
}

/// `IfExist, FilePattern`: the file or the folder is there.
pub(crate) fn if_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_existence(rt, values, line, false)
}

/// `IfNotExist, FilePattern`: the other side of the `IfExist`.
pub(crate) fn if_not_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_existence(rt, values, line, true)
}

/// The condition of the existence of a file: the attributes of the pattern
/// are not empty when the file or the folder is there.
fn the_condition_of_existence(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    negated: bool,
) -> Result<Value, RuntimeError> {
    let pattern = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let attributes = rt
        .desktop()
        .attributes_of_the_pattern(&pattern, "")
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let holds = !attributes.concat().is_empty();
    Ok(Value::Int((holds ^ negated) as i64))
}

/// `IfEqual, Var, Value`: the comparison of the legacy `if`.
pub(crate) fn if_equal(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::Equal)
}

/// `IfNotEqual, Var, Value`: the other side of the `IfEqual`.
pub(crate) fn if_not_equal(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::NotEqual)
}

/// `IfLess, Var, Value`: the order of the legacy `if`.
pub(crate) fn if_less(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::Less)
}

/// `IfLessOrEqual, Var, Value`: the order that holds the equal.
pub(crate) fn if_less_or_equal(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::LessEqual)
}

/// `IfGreater, Var, Value`: the order of the legacy `if`.
pub(crate) fn if_greater(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::Greater)
}

/// `IfGreaterOrEqual, Var, Value`: the order that holds the equal.
pub(crate) fn if_greater_or_equal(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_comparison(rt, values, line, BinaryOp::GreaterEqual)
}

/// The comparison of the commands of the legacy `if`: the numbers when
/// both sides are numbers, and the texts otherwise, with the sense of the
/// case of the script.
fn the_condition_of_the_comparison(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    op: BinaryOp,
) -> Result<Value, RuntimeError> {
    let left = values
        .first()
        .cloned()
        .unwrap_or(Value::Text("".into()));
    let right = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let left_number = match &left {
        Value::Int(number) => Some(Value::Int(*number)),
        Value::Float(number) => Some(Value::Float(*number)),
        Value::Text(text) => crate::v1::the_number_of_a_text(text),
        _ => None,
    };
    let right_number = crate::v1::the_number_of_a_text(&right);
    let answer = match op {
        BinaryOp::Equal | BinaryOp::NotEqual => {
            let method = rt.case_sense().the_method();
            let same = match (left_number, right_number) {
                (Some(one), Some(other)) => crate::runtime::the_same_number(&one, &other),
                _ => crate::runtime::the_same_text(&left.to_text_in(rt), &right, method),
            };
            if op == BinaryOp::Equal {
                same
            } else {
                !same
            }
        }
        _ => {
            let numbers = match (left_number, right_number) {
                (Some(one), Some(other)) => Some((
                    one.to_number().unwrap_or(0.0),
                    other.to_number().unwrap_or(0.0),
                )),
                _ => None,
            };
            rt.the_order_of_the_v1(numbers, &left.to_text_in(rt), &right, &op)
        }
    };
    Ok(Value::Int(answer as i64))
}

/// `IfWinExist, WinTitle, ...`: the window is there.
pub(crate) fn if_win_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_window(rt, values, line, false, false)
}

/// `IfWinNotExist, WinTitle, ...`: the window is not there.
pub(crate) fn if_win_not_exist(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_window(rt, values, line, false, true)
}

/// `IfWinActive, WinTitle, ...`: the window is there and has the focus.
pub(crate) fn if_win_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_window(rt, values, line, true, false)
}

/// `IfWinNotActive, WinTitle, ...`: the window is not the one with the focus.
pub(crate) fn if_win_not_active(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_condition_of_the_window(rt, values, line, true, true)
}

/// The condition of a window of the legacy `if`.
///
/// The listing of the desktop answers first, with the filter of the runtime
/// -- the criteria of the machine, the text of a text element and the
/// membership in a group are asked there -- and the desktop itself answers
/// when its listing is not there.
fn the_condition_of_the_window(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    active: bool,
    negated: bool,
) -> Result<Value, RuntimeError> {
    let title = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let mode = crate::settings::title_match_mode();
    let holds = match crate::builtins::the_windows_a_title_names(rt, &title) {
        Ok(windows) => {
            if active {
                windows.iter().any(|window| window.active)
            } else if let Some(window) = windows.first() {
                // The window that is found is the last found window.
                rt.remember_the_last_window_of_the_v1(&window.id.to_string());
                true
            } else {
                false
            }
        }
        Err(_) if active => {
            match rt
                .desktop()
                .window_active(&title, mode)
                .map_err(|reason| RuntimeError {
                    message: reason,
                    line,
                })? {
                crate::desktop::WindowAnswer::Active => true,
                crate::desktop::WindowAnswer::NotActive
                | crate::desktop::WindowAnswer::Absent => false,
                crate::desktop::WindowAnswer::Unknown(reason) => {
                    return Err(RuntimeError {
                        message: reason,
                        line,
                    });
                }
            }
        }
        Err(_) => {
            let windows = rt
                .desktop()
                .matching_windows(&title, mode)
                .map_err(|reason| RuntimeError {
                    message: reason,
                    line,
                })?;
            if let Some(window) = windows.first() {
                rt.remember_the_last_window_of_the_v1(&window.id);
                true
            } else {
                false
            }
        }
    };
    Ok(Value::Int((holds ^ negated) as i64))
}

/// The types of the `if x is Type` of the v1, and the check of each.
///
/// Measured on the binary of v1.1.37.02: the empty text is digit, xdigit,
/// alpha, upper, lower, alnum and space; the number trims the spaces and
/// the tabs, takes the sign and the hex, and takes the exponent of the
/// float when the point and a digit come before it; the timestamp is the
/// `YYYYMMDDHH24MISS` of the machine, from the year 1601 on, cut at
/// fourteen digits and read in pairs.
pub(crate) fn the_type_of_the_is_is_known(word: &str) -> bool {
    matches!(
        word.trim().to_ascii_lowercase().as_str(),
        "integer"
            | "float"
            | "number"
            | "digit"
            | "xdigit"
            | "alpha"
            | "upper"
            | "lower"
            | "alnum"
            | "space"
            | "time"
            | "date"
    )
}

/// Whether the text is of the type the `is` of the v1 names.
///
/// Read in `script.cpp`, ACT_IFIS of v1.1.37.02, and in `util.h`:
/// - the letters of `alpha`, `alnum`, `upper` and `lower` are the ASCII
///   letters when the sense of the case is Off or On, and the letters of
///   the machine when it is Locale (`aisalpha`, `aisalnum`, `aisupper` and
///   `aislower` of `util.h`);
/// - the number, the integer and the float are the `IsPureNumeric` of
///   `util.cpp` with the arguments of the source: the sign, the hex, the
///   spaces and the tabs around, and the exponent after the point.
pub(crate) fn the_value_is_of_the_type(text: &str, word: &str, locale: bool) -> bool {
    match word.trim().to_ascii_lowercase().as_str() {
        "integer" => matches!(the_pure_number_of_the_is(text, false), Some(false)),
        "float" => matches!(the_pure_number_of_the_is(text, true), Some(true)),
        "number" => the_pure_number_of_the_is(text, true).is_some(),
        "digit" => text.chars().all(|character| character.is_ascii_digit()),
        "xdigit" => {
            // Measured on the binary of v1.1.37.02: the `0x` prefix is a
            // part of the hex: the `0x10` is xdigit, and the `0x` alone is
            // too; the sign and the spaces are not.
            let rest = text
                .strip_prefix("0x")
                .or_else(|| text.strip_prefix("0X"))
                .unwrap_or(text);
            rest.chars().all(|character| character.is_ascii_hexdigit())
        }
        "alpha" => text.chars().all(|character| {
            if locale {
                character.is_alphabetic()
            } else {
                character.is_ascii_alphabetic()
            }
        }),
        "upper" => text.chars().all(|character| {
            if locale {
                character.is_uppercase()
            } else {
                character.is_ascii_uppercase()
            }
        }),
        "lower" => text.chars().all(|character| {
            if locale {
                character.is_lowercase()
            } else {
                character.is_ascii_lowercase()
            }
        }),
        "alnum" => text.chars().all(|character| {
            if locale {
                character.is_alphanumeric()
            } else {
                character.is_ascii_alphanumeric()
            }
        }),
        "space" => text.chars().all(|character| character.is_whitespace()),
        "time" | "date" => the_text_is_a_timestamp_of_the_is(text),
        _ => false,
    }
}

/// Whether a text is a pure number with the arguments that the
/// `RegExReplace` of the v1 gives to `IsPureNumeric`: the sign, the float and
/// the hex are allowed, the empty text is not a number, and the spaces and
/// the tabs around the number are allowed.
pub(crate) fn is_pure_numeric_of_the_v1(text: &str) -> bool {
    the_pure_number_of_the_is(text, true).is_some()
}

/// The pure number of the `is` of the v1: `Some(true)` for the float,
/// `Some(false)` for the whole number, and `None` for the text that is
/// not a number.
///
/// Read in `util.cpp`, IsPureNumeric of v1.1.37.02, with the arguments of
/// the ACT_IFIS of `script.cpp` (`true, false, allow_float`): the sign is
/// allowed, the text that is only the whitespace is not a number, and the
/// whitespace is the space and the tab. The hex is `0x` and a hex digit;
/// the point makes the float, and the exponent needs the point and a digit
/// before it, and the sign and at least one digit after it. The source
/// tolerates a second `E` the same way, and so does this.
fn the_pure_number_of_the_is(text: &str, allow_float: bool) -> Option<bool> {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() && (bytes[at] == b' ' || bytes[at] == b'\t') {
        at += 1;
    }
    if at >= bytes.len() {
        return None;
    }
    if bytes[at] == b'-' || bytes[at] == b'+' {
        at += 1;
    }
    let mut is_hex = false;
    if at + 2 < bytes.len()
        && bytes[at] == b'0'
        && (bytes[at + 1] == b'x' || bytes[at + 1] == b'X')
        && bytes[at + 2].is_ascii_hexdigit()
    {
        is_hex = true;
        at += 2;
    }
    let mut has_point = false;
    let mut has_digit = false;
    while at < bytes.len() {
        let character = bytes[at];
        if character == b' ' || character == b'\t' {
            let mut next = at;
            while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t') {
                next += 1;
            }
            if next < bytes.len() {
                return None;
            }
            break;
        }
        if character == b'.' {
            if !allow_float || has_point || is_hex {
                return None;
            }
            has_point = true;
        } else if is_hex {
            if !character.is_ascii_hexdigit() {
                return None;
            }
            has_digit = true;
        } else if character.is_ascii_digit() {
            has_digit = true;
        } else if (character == b'e' || character == b'E') && has_point && has_digit {
            let mut next = at + 1;
            if next < bytes.len() && (bytes[next] == b'+' || bytes[next] == b'-') {
                next += 1;
            }
            if next >= bytes.len() || !bytes[next].is_ascii_digit() {
                return None;
            }
            at = next;
            continue;
        } else {
            return None;
        }
        at += 1;
    }
    if has_digit { Some(has_point) } else { None }
}

/// The timestamp of the `is`: the pairs of the digits, from the year on,
/// and the year is the one of the machine, 1601 or later.
fn the_text_is_a_timestamp_of_the_is(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|character| character.is_ascii_digit()) {
        return false;
    }
    let length = trimmed.len().min(14);
    if length < 4 || !length.is_multiple_of(2) {
        return false;
    }
    let part = |from: usize, to: usize| -> u32 {
        trimmed[from..to].parse().unwrap_or(0)
    };
    let year = part(0, 4);
    if year < 1601 {
        return false;
    }
    if length >= 6 {
        let month = part(4, 6);
        if !(1..=12).contains(&month) {
            return false;
        }
        if length >= 8 {
            let day = part(6, 8);
            if day < 1 || day > the_days_of_the_month(year, month) {
                return false;
            }
            if length >= 10 && part(8, 10) > 23 {
                return false;
            }
            if length >= 12 && part(10, 12) > 59 {
                return false;
            }
            if length >= 14 && part(12, 14) > 59 {
                return false;
            }
        }
    }
    true
}

/// The days of the month, and the leap year of the Gregorian calendar.
fn the_days_of_the_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// The `else` of the v1 that has no `if`.
///
/// Measured on the binary of v1.1.37.02: the `else` without
/// an `if` is refused at the load with "ELSE with no matching IF".
pub(crate) fn else_of_the_v1(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Err(RuntimeError {
        message: "ELSE with no matching IF".into(),
        line,
    })
}

/// `Transform, out, SubCommand, Value1, Value2`: the math of the v1.
///
/// Measured on the binary of v1.1.37.02: the command takes
/// the name of the variable of the answer, the sub-command and the two
/// values, and the answer goes into the variable. The sub-command that it
/// does not know is refused with "Parameter #2 invalid.".
pub(crate) fn transform(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let sub = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let first = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let second = values
        .get(3)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let answer = the_answer_of_the_transform(rt, &sub, &first, &second, line)?;
    crate::v1::write_the_answer(rt, "Transform", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The answer of one sub-command of the `Transform`.
///
/// Measured on the binary of v1.1.37.02: every sub-command
/// has its own answer, and some of them have their own failure.
fn the_answer_of_the_transform(
    rt: &mut Runtime<'_>,
    sub: &str,
    first: &str,
    second: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    // The number of a value of the command is the one of `ATOF` of the v1
    // (`util.h`): the hex of the text, or the float of the C library at its
    // start, and the zero when there is none.
    let number = |text: &str| crate::v1::the_double_at_the_start_of_a_text(text);
    // The value of the v1 as a number: a whole one or a float.
    let value = |text: &str| crate::v1::the_number_of_a_text(text);
    // The whole number of the text of the v1, the one of `ATOI64`: the hex
    // when the text starts with "0x", and the digits at its start.
    let whole = |text: &str| crate::v1::the_whole_number_at_the_start_of_a_text(text).unwrap_or(0);
    // The numbers of the command are the numbers of the text without the
    // quotes that surround it.
    fn plain(text: &str) -> &str {
        the_text_without_the_quotes(text)
    }
    match sub.trim().to_lowercase().as_str() {
        // The code unit of the first character of the text, and an empty
        // text is an empty answer. The text of this one is the text as it
        // is: the quotes are a part of it.
        "asc" => Ok(match crate::text16::the_code_units_of(first).first() {
            Some(unit) => Value::Int(*unit as i64),
            None => Value::Text("".into()),
        }),
        // The letter of a code: the code zero and the code outside of the
        // code units of the UTF-16 text are an empty letter.
        "chr" => {
            let code = whole(plain(first));
            if !(0..=65535).contains(&code) {
                return Ok(Value::Text("".into()));
            }
            let code = code as u16;
            if code == 0 {
                return Ok(Value::Text("".into()));
            }
            Ok(Value::Text(crate::text16::the_text_of(&[code]).into()))
        }
        // The remainder of a division: the divisor that is zero or not a
        // number makes the answer blank.
        "mod" => {
            let divisor = number(plain(second));
            if divisor == 0.0 {
                return Ok(Value::Text("".into()));
            }
            let left = number(plain(first));
            let remainder = left % divisor;
            // Measured on the binary of v1.1.37.02: the remainder is a
            // fraction when one of the two numbers is one -- the "5.5" by
            // the "2" is the "1.500000" -- and a whole number when the two
            // are whole.
            let is_a_fraction = matches!(value(plain(first)), Some(Value::Float(_)))
                || matches!(value(plain(second)), Some(Value::Float(_)));
            if is_a_fraction {
                Ok(Value::Float(remainder))
            } else {
                Ok(Value::Int(crate::builtins::double_to_int64(remainder)))
            }
        }
        "exp" => Ok(Value::Float(crate::runtime::exp(number(plain(first))))),
        // The square root, and the number of the root that is not one.
        "sqrt" => {
            let root = number(plain(first));
            if root < 0.0 {
                return Ok(Value::Text("".into()));
            }
            Ok(Value::Float(crate::runtime::sqrt(root)))
        }
        // The logarithm, and the number of it that is not one.
        "log" | "ln" => {
            let logarithm = number(plain(first));
            if logarithm < 0.0 {
                return Ok(Value::Text("".into()));
            }
            let answer = if sub.trim().eq_ignore_ascii_case("log") {
                crate::runtime::log10(logarithm)
            } else {
                crate::runtime::ln(logarithm)
            };
            Ok(Value::Float(answer))
        }
        // The number rounded to the digits of the second value: the answer
        // is a float when the number is one and the digits are more than
        // zero, and the whole number of the cast otherwise (`script2.cpp`,
        // `TRANS_CMD_ROUND`).
        "round" => {
            let digits = whole(plain(second)) as i32;
            let multiplier = crate::runtime::powf(10.0, digits as f64);
            let rounded = number(plain(first));
            let scaled = rounded * multiplier;
            let answer = if rounded >= 0.0 {
                crate::runtime::floor(scaled + 0.5)
            } else {
                crate::runtime::ceil(scaled - 0.5)
            } / multiplier;
            if matches!(value(plain(first)), Some(Value::Float(_))) && digits > 0 {
                Ok(Value::Float(answer))
            } else {
                Ok(Value::Int(crate::builtins::double_to_int64(answer)))
            }
        }
        "ceil" | "floor" => {
            let rounded = number(plain(first));
            let answer = if sub.trim().eq_ignore_ascii_case("floor") {
                crate::runtime::floor(rounded)
            } else {
                crate::runtime::ceil(rounded)
            };
            let adjusted = answer + if answer > 0.0 { 0.2 } else { -0.2 };
            Ok(Value::Int(crate::builtins::double_to_int64(adjusted)))
        }
        // The absolute value of the v1 is the text without the sign of the
        // minus and the whitespace in front of it: "5.50" stays "5.50".
        "abs" => {
            let text = plain(first).trim_start_matches([' ', '\t']);
            match text.strip_prefix('-') {
                Some(rest) => Ok(Value::Text(rest.to_string().into())),
                None => Ok(Value::Text(text.to_string().into())),
            }
        }
        "sin" => Ok(Value::Float(crate::runtime::sin(number(plain(first))))),
        "cos" => Ok(Value::Float(crate::runtime::cos(number(plain(first))))),
        "tan" => Ok(Value::Float(crate::runtime::tan(number(plain(first))))),
        // The arc of the trigonometry: a number that is out of the arc is
        // not a number, and the v1 answers nothing.
        "asin" | "acos" | "atan" => {
            let arc = number(plain(first));
            if (sub.trim().eq_ignore_ascii_case("asin")
                || sub.trim().eq_ignore_ascii_case("acos"))
                && !(-1.0..=1.0).contains(&arc)
            {
                return Ok(Value::Text("".into()));
            }
            let answer = match sub.trim().to_lowercase().as_str() {
                "asin" => crate::runtime::asin(arc),
                "acos" => crate::runtime::acos(arc),
                _ => crate::runtime::atan(arc),
            };
            Ok(Value::Float(answer))
        }
        // The power, the way the v1 computes it (`script2.cpp`,
        // `TRANS_CMD_POW`): the base that is negative with an exponent that
        // is not a whole number is blank, and the base that is zero with a
        // negative exponent is blank. The answer is a float when one of the
        // two is a float or the exponent is negative.
        "pow" => {
            let base = number(plain(first));
            let exponent = number(plain(second));
            let base_was_negative = base < 0.0;
            if (base == 0.0 && exponent < 0.0)
                || (base_was_negative && exponent % 1.0 != 0.0)
            {
                return Ok(Value::Text("".into()));
            }
            let positive_base = if base_was_negative { -base } else { base };
            let mut answer = crate::runtime::powf(positive_base, exponent);
            if base_was_negative && (exponent % 2.0).abs() == 1.0 {
                answer = -answer;
            }
            let is_a_fraction = matches!(value(plain(first)), Some(Value::Float(_)))
                || matches!(value(plain(second)), Some(Value::Float(_)))
                || exponent < 0.0;
            if is_a_fraction {
                Ok(Value::Float(answer))
            } else {
                Ok(Value::Int(crate::builtins::double_to_int64(answer)))
            }
        }
        // The bits of the v1: the `BitNot` is of thirty-two bits when the
        // number is not negative and fits in thirty-two, and of sixty-four
        // otherwise, and the rest is of sixty-four.
        "bitnot" => {
            let bits = whole(plain(first));
            if !(0..=0xFFFF_FFFF).contains(&bits) {
                Ok(Value::Int(!bits))
            } else {
                Ok(Value::Int((!(bits as u32)) as i64))
            }
        }
        "bitand" => Ok(Value::Int(whole(plain(first)) & whole(plain(second)))),
        "bitor" => Ok(Value::Int(whole(plain(first)) | whole(plain(second)))),
        "bitxor" => Ok(Value::Int(whole(plain(first)) ^ whole(plain(second)))),
        "bitshiftleft" => Ok(Value::Int(
            whole(plain(first)) << (whole(plain(second)) & 63) as u32,
        )),
        "bitshiftright" => Ok(Value::Int(
            whole(plain(first)) >> (whole(plain(second)) & 63) as u32,
        )),
        // The references that are inside the text are expanded.
        "deref" => {
            let text = rt
                .the_substitution_of_the_v1(first, line)
                .map_err(|failure| RuntimeError {
                    message: crate::runtime::the_message_of(&failure),
                    line,
                })?;
            Ok(Value::Text(text.into()))
        }
        // The HTML of the v1: converts ASCII special characters (`"`, `&`,
        // `\n`, `<`, `>`) and characters >= 0x80 according to the flags
        // (`1` = named entities, `2` = numbered entities; default `1`).
        "html" => {
            let flags = if plain(second).is_empty() {
                1u32
            } else {
                whole(plain(second)) as u32
            };
            Ok(Value::Text(transform_html(first, flags).into()))
        }
        // The sub-command that the v1 does not know -- from a variable --
        // makes the answer blank (`script2.cpp`, the `TRANS_CMD_INVALID`);
        // the one that the script wrote is refused when it loads.
        _ => Ok(Value::Text("".into())),
    }
}

/// The named HTML entities of the Unicode code points 0xA0 through 0xFF, matching
/// AutoHotkey v1.1.37.02 (`sHtml` in `source/script2.cpp`).
const HTML_LATIN1_ENTITIES: [&str; 96] = [
    "nbsp", "iexcl", "cent", "pound", "curren", "yen", "brvbar", "sect", "uml", "copy", "ordf",
    "laquo", "not", "shy", "reg", "macr", "deg", "plusmn", "sup2", "sup3", "acute", "micro",
    "para", "middot", "cedil", "sup1", "ordm", "raquo", "frac14", "frac12", "frac34", "iquest",
    "Agrave", "Aacute", "Acirc", "Atilde", "Auml", "Aring", "AElig", "Ccedil", "Egrave", "Eacute",
    "Ecirc", "Euml", "Igrave", "Iacute", "Icirc", "Iuml", "ETH", "Ntilde", "Ograve", "Oacute",
    "Ocirc", "Otilde", "Ouml", "times", "Oslash", "Ugrave", "Uacute", "Ucirc", "Uuml", "Yacute",
    "THORN", "szlig", "agrave", "aacute", "acirc", "atilde", "auml", "aring", "aelig", "ccedil",
    "egrave", "eacute", "ecirc", "euml", "igrave", "iacute", "icirc", "iuml", "eth", "ntilde",
    "ograve", "oacute", "ocirc", "otilde", "ouml", "divide", "oslash", "ugrave", "uacute", "ucirc",
    "uuml", "yacute", "thorn", "yuml",
];

/// Converts text into its HTML representation the way AutoHotkey v1.1.37.02
/// `Transform, OutputVar, HTML, String [, Flags]` does.
///
/// Flags:
/// - bit 0 (`1`, default): convert recognized non-ASCII characters to named entities;
/// - bit 1 (`2`): convert remaining characters `>= 0x80` to numbered `&#NNN;` entities.
fn transform_html(input: &str, flags: u32) -> String {
    let named = (flags & 1) != 0;
    let numbered = (flags & 2) != 0;
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\n' => out.push_str("<br>\n"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if (c as u32) >= 0x80 => {
                let code = c as u32;
                let entity = if named {
                    match code {
                        0x0152 => Some("OElig"),
                        0x0153 => Some("oelig"),
                        0x0160 => Some("Scaron"),
                        0x0161 => Some("scaron"),
                        0x0178 => Some("Yuml"),
                        0x0192 => Some("fnof"),
                        0x02C6 => Some("circ"),
                        0x02DC => Some("tilde"),
                        0x2013 => Some("ndash"),
                        0x2014 => Some("mdash"),
                        0x2018 => Some("lsquo"),
                        0x2019 => Some("rsquo"),
                        0x201A => Some("sbquo"),
                        0x201C => Some("ldquo"),
                        0x201D => Some("rdquo"),
                        0x201E => Some("bdquo"),
                        0x2020 => Some("dagger"),
                        0x2021 => Some("Dagger"),
                        0x2022 => Some("bull"),
                        0x2026 => Some("hellip"),
                        0x2030 => Some("permil"),
                        0x2039 => Some("lsaquo"),
                        0x203A => Some("rsaquo"),
                        0x20AC => Some("euro"),
                        0x2122 => Some("trade"),
                        0x00A0..=0x00FF => Some(HTML_LATIN1_ENTITIES[(code - 0xA0) as usize]),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(name) = entity {
                    out.push('&');
                    out.push_str(name);
                    out.push(';');
                } else if numbered {
                    out.push_str(&format!("&#{code};"));
                } else {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// `IsSet(name)`: whether the variable of that name has a value.
///
/// Measured on the binary of v1.1.37.02: the answer is 1 for
/// a variable that has a value and 0 for one that has none, and a built-in
/// variable of the v1 has a value.
pub(crate) fn is_set(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '#' | '@' | '$'))
    {
        return Err(RuntimeError {
            message: "Parameter #1 invalid.".to_string(),
            line,
        });
    }
    let answer = if rt.has_a_value(&name) { 1 } else { 0 };
    Ok(Value::Int(answer))
}

/// `IsFunc(name)`: whether the name is a function.
///
/// Read in `script2.cpp`, BIF_IsFunc of v1.1.37.02: the answer is the
/// minimum number of the parameters of the function plus one, and zero
/// when the name is not a function. The `Func` value answers the same,
/// and a command of the v1 is not a function: `IsFunc("MsgBox")` is zero.
///
/// The `IsFunc` of the v1 takes a value and not a name: `IsFunc("StrLen")`
/// asks about the function of that name, and `IsFunc(StrLen)` asks about the
/// value of the name -- which is a blank text, because the name of a
/// function is not a value -- and it is zero.
///
/// A reference to a function is a function: `IsFunc(Func("StrLen"))` is 2
/// and `IsFunc(Func("f"))` is the minimum of `f` plus one.
pub(crate) fn is_func(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Ok(Value::Int(0));
    };
    let of_a_function = |value: &Value| -> Option<i64> {
        let Value::Object(object) = value else {
            return None;
        };
        let object = object.borrow();
        if !matches!(
            object.class.to_lowercase().as_str(),
            "func" | "closure" | "boundfunc"
        ) {
            return None;
        }
        let fewest = object
            .value_of("minparams")
            .and_then(|number| number.to_number())
            .map(|number| number as i64)
            .unwrap_or(0);
        Some(fewest + 1)
    };
    if let Some(answer) = of_a_function(value) {
        return Ok(Value::Int(answer));
    }
    let name = value.to_text_in(rt);
    if let Some(function) = rt.the_function_of_the_script(&name)
        && let Some(answer) = of_a_function(&function)
    {
        return Ok(Value::Int(answer));
    }
    if let Some(function) = rt.the_builtin_function(&name)
        && let Some(answer) = of_a_function(&function)
    {
        return Ok(Value::Int(answer));
    }
    Ok(Value::Int(0))
}

/// `IsByRef(name)`: whether the variable of that name is a reference.
///
/// Measured on the binary of v1.1.37.02: the answer is 1 for
/// a variable that is a reference and 0 for one that is not.
pub(crate) fn is_by_ref(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let answer = if rt.is_a_reference(&name) { 1 } else { 0 };
    Ok(Value::Int(answer))
}

/// `Object()`: an object of the v1.
///
/// Measured on the binary of v1.1.37.02: the object of the
/// v1 has no class, and its `__Class` is empty, and a property that is
/// written on it is a property of it.
pub(crate) fn object(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(crate::classes::object(""))
}

/// `Func(name)`: the reference to the function of that name.
///
/// Measured on the binary of v1.1.37.02: the answer is a
/// value that carries the name of the function and the number of its
/// parameters, and the call of it is the call of the function. The name of a
/// built-in function is a function too, and the name of a command is not a
/// function at all -- `Func("MsgBox")` is zero, and so is the name of
/// nothing.
pub(crate) fn func(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    if let Some(value) = rt.the_function_of_the_script(&name) {
        return Ok(value);
    }
    if let Some(value) = rt.the_builtin_function(&name) {
        return Ok(value);
    }
    Ok(Value::Int(0))
}

/// `FileReadLine, name, file, n`: the n-th line of a file.
///
/// Measured on the binary of v1.1.37.02: the command wants
/// three parameters, and the answer is the line itself, without the line
/// ending, and it is empty when the file has no such line.
///
/// Read in `script2.cpp`, Line::FileReadLine: the line number is the
/// `ATOI64` of the third parameter, and a number less than one is a
/// failure; the read that reaches the end of the file is a failure too.
/// The `ErrorLevel` is zero when the line is read, and one when the
/// number is less than one, the file is not there, or the line is not
/// there. The failure is not a failure of the script: the variable of
/// the caller is empty and the script goes on.
pub(crate) fn file_read_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let number = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let lines = match rt.desktop().read_file(&path) {
        Ok(lines) => lines,
        Err(reason) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!("the file {path} was not read: {reason}"));
            let answer = Value::Text("".into());
            crate::v1::write_the_answer(rt, "FileReadLine", values, 0, answer.clone(), line)?;
            return Ok(answer);
        }
    };
    let number =
        crate::v1::the_whole_number_at_the_start_of_a_text(&number).unwrap_or(0);
    let found = if number < 1 {
        None
    } else {
        usize::try_from(number - 1)
            .ok()
            .and_then(|at| lines.get(at))
    };
    let answer = match found {
        Some(text) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Value::Text(text.clone().into())
        }
        None => {
            rt.set_the_error_level(Value::Text("1".into()));
            Value::Text("".into())
        }
    };
    crate::v1::write_the_answer(rt, "FileReadLine", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// `Input [, OutputVar, Options, EndKeys, MatchList]`: capture keyboard input
/// via the live `InputHook` backend when the desktop supports a keyboard hook
/// (Linux `evdev`, etc.), setting `ErrorLevel` to `"Max"`, `"Timeout"`,
/// `"Match"`, `"EndKey:<Name>"`, or `"NewInput"` as in AutoHotkey v1.
///
/// Falls back to an `InputBox` dialog on headless desktops without a keyboard
/// hook.
pub(crate) fn input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.desktop().supports_input_hook() {
        if values.is_empty() {
            let _ = rt.desktop().input_hook_uninstall();
            rt.set_the_error_level(Value::Text("NewInput".into()));
            return Ok(Value::Text("".into()));
        }
        let options = values.get(1).cloned().unwrap_or_else(|| Value::Text("".into()));
        let end_keys = values.get(2).cloned().unwrap_or_else(|| Value::Text("".into()));
        let match_list = values.get(3).cloned().unwrap_or_else(|| Value::Text("".into()));
        let fail = |rt: &Runtime<'_>, failure: crate::runtime::RuntimeFailure| match failure {
            crate::runtime::RuntimeFailure::Error(err) => err,
            crate::runtime::RuntimeFailure::Detailed(err, _) => err,
            crate::runtime::RuntimeFailure::Thrown(val, at) => RuntimeError {
                message: val.to_text_in(rt),
                line: if at == 0 { line } else { at },
            },
            _ => RuntimeError {
                message: "Input failed.".into(),
                line,
            },
        };
        let hook = crate::classes::inputhook::construct(
            &[options, end_keys, match_list],
            rt,
            line,
        )
        .map_err(|failure| fail(rt, failure))?;
        if let Some(res) = crate::classes::inputhook::call("start", &hook, &[], rt, line) {
            res.map_err(|failure| fail(rt, failure))?;
        }
        if let Some(res) = crate::classes::inputhook::call("wait", &hook, &[], rt, line) {
            res.map_err(|failure| fail(rt, failure))?;
        }
        let captured = crate::classes::inputhook::property("input", &hook, rt, line)
            .transpose()
            .map_err(|failure| fail(rt, failure))?
            .unwrap_or_else(|| Value::Text("".into()));
        let end_reason = crate::classes::inputhook::property("endreason", &hook, rt, line)
            .transpose()
            .map_err(|failure| fail(rt, failure))?
            .map(|v| v.to_text_in(rt))
            .unwrap_or_default();
        let end_key = crate::classes::inputhook::property("endkey", &hook, rt, line)
            .transpose()
            .map_err(|failure| fail(rt, failure))?
            .map(|v| v.to_text_in(rt))
            .unwrap_or_default();
        let error_level = match end_reason.as_str() {
            "EndKey" => alloc::format!("EndKey:{end_key}"),
            "Stopped" => "NewInput".into(),
            other => other.into(),
        };
        rt.set_the_error_level(Value::Text(error_level.into()));
        crate::v1::write_the_answer(rt, "Input", values, 0, captured.clone(), line)?;
        return Ok(captured);
    }

    let options = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let title = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let default = values
        .get(3)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    // The title of the v1 is the prompt of the dialogue, and the options
    // are the ones that the v2 reads.
    let options = crate::dialogs::the_options_of_the_input_box(&options, line)?;
    // The host that runs a script with nobody in front of the machine asks
    // for the dialogs to answer themselves: the box answers the text of the
    // default, the way it answers when the person presses OK without
    // typing.
    if crate::dialogs::the_dialogs_answer_themselves() {
        let answer = Value::Text(default.into());
        crate::v1::write_the_answer(rt, "Input", values, 0, answer.clone(), line)?;
        return Ok(answer);
    }
    let answer = rt
        .desktop()
        .input_box(&title, &title, &options, &default)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    let answer = Value::Text(answer.value.into());
    crate::v1::write_the_answer(rt, "Input", values, 0, answer.clone(), line)?;
    Ok(answer)
}
