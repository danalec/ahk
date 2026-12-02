//! The legacy dialect: the names of AutoHotkey v1.1.37.02.
//!
//! The table of the v1 is the table of the v1, measured on the binary of
//! v1.1.37.02 and kept in
//! `crates/ahk/reference/ahk-v1.1.37.02.surface.tsv`. The names are the
//! ones that the v1 spells, and the shape of each parameter is the one
//! that the v1 has: the value of an expression, the name of a variable of
//! the script, or the name of the variable that the command writes into.
//!
//! A name that the v1 has and the v2 does not is here; a name that the two
//! share is a row of the v2, and the table of the v1 points at it.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::builtins::BuiltinHandler;
use crate::runtime::{Reference, Runtime, RuntimeError, Value};

mod chars;
mod commands;
mod controls;
mod dates;
mod events;
mod families;
mod files;
mod hotkeys;
mod keys;
mod kinds;
mod labels;
mod loops;
mod math;
pub(crate) mod memory;
pub(crate) mod menus;
mod names;
mod numbers;
mod only_in_the_v1;
mod parameters;
mod strings;
mod sub_commands;
mod table;
mod variables;
mod windows;

pub(crate) use names::the_command_has_a_body;
pub(crate) use names::the_command_is_the_else;
pub(crate) use names::the_illegal_letters_of_a_name;
pub(crate) use names::the_place_of_the_argument_that_wants_the_name;
pub(crate) use names::the_place_of_the_argument_that_wants_the_variable;
pub(crate) use names::every_argument_that_is_a_variable_keeps_it;
pub(crate) use names::{
    else_of_the_v1, if_equal, if_exist, if_greater, if_greater_or_equal, if_in_string,
    if_less, if_less_or_equal, if_msg_box, if_not_equal, if_not_exist, if_not_in_string,
    if_win_active, if_win_exist, if_win_not_active, if_win_not_exist,
    the_type_of_the_is_is_known, the_value_is_of_the_type,
};
pub use table::BUILTINS;
pub use variables::{
    carries as carries_variable, may_not_be_declared, refusal_of as refusal_of_variable,
};

pub(crate) use chars::chr;

pub(crate) use events::{on_clipboard_change, on_error, on_exit};

pub(crate) use dates::{the_date_of_the_v1, the_text_is_a_number_of_days};

pub(crate) use kinds::{keeps_its_text, the_output_may_be_blank, wants_a_number};

pub(crate) use labels::the_label_of_the_command;
pub(crate) use labels::the_refusal_of_a_goto;
pub(crate) use labels::the_word_of_a_hotkey;

pub(crate) use loops::the_delimiters_ask_for_the_comma_separated_values;
pub(crate) use loops::the_fields_of_the_comma_separated_values;
pub(crate) use loops::the_flag_asks_for_the_recursion;
pub(crate) use loops::the_mode_of_the_loop_of_the_files;
pub(crate) use loops::the_refusal_of_the_name_of_the_parse_loop;
pub(crate) use loops::the_refusal_of_the_mode_at;
pub(crate) use loops::the_refusal_of_the_parameters_of_the_loop;
pub(crate) use loops::the_refusal_of_the_reg_mode;
pub(crate) use sub_commands::the_text_begins_with_a_root_of_the_registry;
pub(crate) use loops::{THE_FILES, THE_FILES_AND_THE_FOLDERS, THE_FOLDERS};

pub(crate) use hotkeys::TheName;
pub(crate) use hotkeys::is_the_name_of_a_command;
pub(crate) use hotkeys::the_context_of_the_v1_is_refused_in_a_hotkey;
pub(crate) use hotkeys::the_name_of_a_hotkey;
pub(crate) use hotkeys::the_remap_of_the_action;

pub(crate) use math::{
    abs, acos, asin, atan, ceil, cos, exp, floor, ln, log, max, min, modulo, round, sin, sqrt, tan,
};

pub(crate) use crate::builtins::critical;

pub(crate) use numbers::{
    the_count_of_the_loop, the_number_at_the_start_of_a_text, the_number_is_a_number,
    the_number_of_a_text, the_text_is_a_float, the_text_is_a_hex, the_text_is_the_count_of_a_loop,
    the_text_of_the_number_that_fits, the_whole_number_at_the_start_of_a_text,
    the_whole_number_of_a_hex,
};

pub(crate) use parameters::is_the_name_of_a_variable;
pub(crate) use parameters::is_the_name_of_a_variable_that_may_carry_a_point;
pub(crate) use parameters::the_refusal_of_a_parameter;
pub(crate) use parameters::the_refusal_of_the_arity;
pub(crate) use parameters::the_refusal_of_the_name_of_a_variable;
pub(crate) use parameters::the_refusal_of_the_percent_sign_of_a_parameter;
pub(crate) use parameters::the_refusal_of_the_percent_sign_of_an_expression;
pub(crate) use parameters::the_refusal_of_the_point_of_an_operand;
pub(crate) use parameters::the_refusal_of_the_text_of_a_member;
pub(crate) use parameters::the_text_is_an_expression_of_the_v1;
pub(crate) use sub_commands::the_parameter_may_not_be_blank;
pub(crate) use sub_commands::the_refusal_of_a_sub_command;

pub(crate) use strings::{in_str, sub_str};

pub(crate) use names::{
    auto_trim, coord_mode_of_the_v1, file_encoding_of_the_v1, file_read_line, func, input,
    is_by_ref, is_func, is_set, object, set_batch_lines, set_control_delay_of_the_v1,
    set_detect_hidden_text_of_the_v1, set_detect_hidden_windows_of_the_v1, set_format,
    set_key_delay_of_the_v1, set_mouse_delay_of_the_v1, set_store_caps_lock_mode_of_the_v1,
    set_win_delay_of_the_v1, string_case_sense, transform,
};

/// The built-in variables of the v1 that the v2 does not carry.
///
/// The name of a variable of the v1 has the prefix that the dialect gives
/// it: `A_Clipboard` and not `Clipboard`.
///
/// The value of each one of them, and the reason the two of them that the
/// machine knows are refused, are in the module of the variables.
pub const VARIABLES: &[&str] = &[
    "A_Args",
    "A_AutoTrim",
    "A_BatchLines",
    "A_CaretX",
    "A_CaretY",
    "A_DefaultGui",
    "A_DefaultListView",
    "A_DefaultTreeView",
    "A_ExitReason",
    "A_FormatFloat",
    "A_FormatInteger",
    "A_Gui",
    "A_GuiControl",
    "A_GuiControlEvent",
    "A_GuiEvent",
    "A_GuiHeight",
    "A_GuiWidth",
    "A_GuiX",
    "A_GuiY",
    "A_IPAddress1",
    "A_IsUnicode",
    "A_NumBatchLines",
    "A_OSType",
    "A_StringCaseSense",
    "A_ThisLabel",
    "A_ThisMenu",
    "A_ThisMenuItem",
    "A_ThisMenuItemPos",
];

/// The directives of the v1 that the v2 does not know.
///
/// The name of a directive is the one of the dialect without the hash,
/// and the case of it does not matter.
pub const DIRECTIVES: &[&str] = &[
    "commentflag",
    "delimiter",
    "derefchar",
    "escapechar",
    "hotkeyinterval",
    "hotkeymodifiertimeout",
    "if",
    "iftimeout",
    "ifwinactive",
    "installkeybdhook",
    "installmousehook",
    "keyhistory",
    "maxhotkeysperinterval",
    "maxmem",
    "menumaskkey",
    "noenv",
    "persistent",
];

/// Whether the v1 knows the directive of this name.
pub fn carries_directive(name: &str) -> bool {
    let wanted = name.to_lowercase();
    DIRECTIVES.iter().any(|carried| *carried == wanted)
}

/// The value of the built-in variable of this name, when the name is one.
///
/// `None` means the name is not a built-in variable of the v1: the name is a
/// variable of the script.
pub(crate) fn lookup_variable(name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
    variables::lookup(name, rt)
}

/// The number of the text of a legacy assignment of the v1.
///
/// Measured on the binary of v1.1.37.02: the text of the
/// legacy assignment is a whole number when it is one in base ten. "5" and
/// "007" and "+5" and "-5" are numbers, and "5.5" and "0x10" and "1e3" and
/// "5 5" are texts.
pub(crate) fn the_number_of_a_legacy_text(text: &str) -> Option<Value> {
    let mut body = text;
    if let Some(rest) = body.strip_prefix('+') {
        body = rest;
    } else if let Some(rest) = body.strip_prefix('-') {
        body = rest;
    }
    if body.is_empty() || !body.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok().map(Value::Int)
}

/// The write of the built-in variable of this name, when the name is one.
///
/// `None` means the name is not a built-in variable of the v1, or that the
/// v1 lets a script write it: the runtime keeps the value in the table of
/// the script.
pub(crate) fn write_variable(
    name: &str,
    op: crate::ast::AssignOp,
    value: &Value,
    line: u32,
    rt: &mut Runtime,
) -> Option<Result<Value, RuntimeError>> {
    variables::write(name, op, value, line, rt)
}

/// Whether the v1 does not let a script write the built-in variable of this
/// name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the write of
/// every built-in variable of the v1 is refused at the load, and the only
/// ones that a script may write are the clipboard, the last error of the run
/// and the arguments of the script.
pub(crate) fn is_read_only(name: &str) -> bool {
    variables::is_read_only(name)
}

// -- the answer that goes into the variable of the caller ---------------------

/// The hotstring of the v1: `::btw::by the way`.
///
/// Measured on the binary of v1.1.37.02: the line is a
/// hotstring, and the text that comes after the second pair of colons is
/// the action of it.
pub(crate) fn hotstring_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let invalid = RuntimeError {
        message: "Parameter #1 invalid.".to_string(),
        line,
    };
    // The three names of the v1 that are not hotstrings.
    //
    // Measured on the binary of v1.1.37.02: the `Hotstring("EndChars")`
    // answers the old value of the end characters, the
    // `Hotstring("MouseReset")` answers the old value of the flag of the
    // mouse, and the `Hotstring("Reset")` answers the empty text. The
    // second parameter of the first two sets the new value.
    //
    // The tree answers the empty text for the three of them: it does not
    // carry the end characters of the machine.
    if matches!(
        text.to_lowercase().as_str(),
        "endchars" | "mousereset" | "reset"
    ) {
        return Ok(Value::Text("".into()));
    }
    // The trigger of the hotstring is between the two pairs of colons, and
    // the action is what comes after them.
    //
    // Measured on the binary of v1.1.37.02: the hotstring of the v1 may
    // carry the options of the v2 between the first colon and the next one,
    // and the v1 reads them and does not refuse them: the `:*:np::` is a
    // hotstring.
    let (opts, after) = if let Some(rest) = text.strip_prefix("::") {
        // A naked "::" is not a hotstring.
        if rest.is_empty() {
            return Err(invalid);
        }
        ("", rest)
    } else if text.starts_with(':') {
        // The options are between the first colon and the next one, and
        // the hotstring is what comes after it.
        //
        // Measured on the binary of v1.1.37.02: the `Hotstring(":x")` of a
        // name that begins with a colon and has no other one is refused
        // with "Parameter #1 invalid.".
        let Some(at) = text.get(1..).and_then(|rest| rest.find(':')) else {
            return Err(invalid);
        };
        (&text[1..at + 1], &text[at + 2..])
    } else if values.len() == 1 {
        // The options of the hotstring: the v1 reads them and answers the
        // empty text.
        //
        // Measured on the binary of v1.1.37.02: the `Hotstring` of a text
        // that is not the definition of a hotstring answers the empty text,
        // and it does not kill the script. The cut of the text may not be
        // made on a text that is shorter than it: the text of a variable
        // that does not exist is the empty text, and the cut of it killed
        // the script.
        //
        // Measured on the binary of v1.1.37.02: the options are the
        // options only when the call has one parameter: the
        // `Hotstring("a", "b")` is refused with "Parameter #1 invalid.",
        // and so is the `Hotstring("a", "b", "c")".
        return Ok(Value::Text("".into()));
    } else {
        return Err(invalid);
    };
    // The trigger of the hotstring is what comes before the pair of colons,
    // and the action is what comes after it. A hotstring without an action
    // is a hotstring.
    let (trigger, action) = match after.split_once("::") {
        Some((trigger, action)) => (trigger, Some(action)),
        None => (after, None),
    };
    if trigger.is_empty() {
        return Err(invalid);
    }
    // The v2 writes the trigger between two colons (preserving any options).
    let definition = if opts.is_empty() {
        format!(":{trigger}:")
    } else {
        format!(":{opts}:{trigger}:")
    };
    // If a declarative v1 hotstring was already registered at load time by
    // `register_the_hotkeys_of_the_v1`, do not register it a second time when
    // the auto-execute section reaches that line.
    if values.len() == 1
        && action.is_some()
        && rt
            .hotkeys()
            .iter()
            .any(|h| h.kind == crate::hotkeys::Kind::Hotstring && h.name == definition)
    {
        return Ok(Value::Text("".into()));
    }
    let mut arguments = alloc::vec![Value::Text(definition.into())];
    if let Some(action) = action {
        arguments.push(Value::Text(action.to_string().into()));
    } else if let Some(second) = values.get(1) {
        arguments.push(second.clone());
    }
    crate::builtins::hotstring(rt, &arguments, line, 1)
}

/// The answer of a command of the v1 goes into the variable of the caller.
///
/// The command of the v1 writes its answer into a variable of the script,
/// and the function of the v2 answers with the value: the function of the
/// v2 answers, and the answer goes into the first parameter of the command,
/// which is the name of that variable.
fn the_answer_goes_into_the_first_output(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
    handler: BuiltinHandler,
    flavour: u8,
) -> Result<Value, RuntimeError> {
    let answer = handler(rt, values.get(1..).unwrap_or(&[]), line, flavour)?;
    write_the_answer(rt, name, values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// Write the answer of a command of the v1 into the variable of the caller.
pub(crate) fn write_the_answer(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    at: usize,
    answer: Value,
    line: u32,
) -> Result<(), RuntimeError> {
    let Some(value) = values.get(at) else {
        return Ok(());
    };
    if !matches!(value, Value::Reference(_)) {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(at + 1, name, "a VarRef", value),
            line,
        });
    }
    rt.write_reference(value, answer);
    Ok(())
}

/// `EnvGet, name, value`: the value of an environment variable.
pub(crate) fn env_get(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(rt, "EnvGet", values, line, crate::builtins::env_get, 0)
}

/// `EnvSet, name, value`: the value of an environment variable.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is one when there was a problem and zero otherwise, and the v1
/// goes on: the name of the variable of the environment may not carry the
/// equal sign, the machine refuses it, and the reason of it is a note.
pub(crate) fn env_set(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let value = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    match rt.desktop().env_set(&name, &value) {
        Ok(answer) => {
            rt.set_the_error_level(Value::Int(0));
            Ok(Value::Text(answer.into()))
        }
        Err(reason) => {
            rt.set_the_error_level(Value::Int(1));
            rt.note(format!(
                "the variable of the environment was not set: {reason}"
            ));
            Ok(Value::Text(value.into()))
        }
    }
}

/// `EnvUpdate`: the environment of the script again.
///
/// Measured on the binary of v1.1.37.02: the v1 takes the
/// environment of the process again, and the tree shares the environment of
/// the process with the script: the command has nothing to do.
pub(crate) fn env_update(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text("".into()))
}

/// `FileGetAttrib, name, file`: the attributes of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one, the script
/// goes on, and the variable of the caller is empty.
pub(crate) fn file_get_attrib(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_of_a_file_of_the_loop(
        rt,
        "FileGetAttrib",
        values,
        line,
        crate::builtins::file_get_attrib,
        4,
    )
}

/// `FileGetSize, name, file, unit`: the size of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one, the script
/// goes on, and the variable of the caller is empty.
pub(crate) fn file_get_size(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_of_a_file_of_the_loop(
        rt,
        "FileGetSize",
        values,
        line,
        crate::builtins::file_get_size,
        4,
    )
}

/// `FileGetTime, name, file, unit`: the time of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one, the script
/// goes on, and the variable of the caller is empty.
pub(crate) fn file_get_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_of_a_file_of_the_loop(
        rt,
        "FileGetTime",
        values,
        line,
        crate::builtins::file_get_time,
        4,
    )
}

/// `FileRead, name, file`: the text of a file.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is zero when the load was successful and one when it was not.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one, the script
/// goes on, and the variable of the caller is empty.
pub(crate) fn file_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_of_a_file_command(rt, "FileRead", values, line, crate::builtins::file_read, 0)
}

/// `FormatTime, name, format, time`: the time of the machine as a text.
pub(crate) fn format_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "FormatTime",
        values,
        line,
        crate::builtins::format_time,
        2,
    )
}

/// `GetKeyState, name, key, mode`: the state of a key.
///
/// Measured on the binary of v1.1.37.02: the v1 has the
/// command and the function, and they are two things. The command writes
/// the letter D or U into the variable of the caller, and the function
/// answers one or zero. The variant of the row says which of the two is
/// the one that runs: the command is the first row of the table and the
/// function is the second one.
///
/// The name of the key is checked when the script loads, and the function
/// answers an empty text when the name is not a key: the v1 does not fail
/// for a name that it does not know.
pub(crate) fn get_key_state(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let is_the_command = variant == 0;
    // The name of the key is the second parameter of the command and the
    // first one of the function.
    let name = if is_the_command {
        values.get(1)
    } else {
        values.first()
    };
    let answer = match (is_the_command, the_state_of_a_key(rt, name, line)?) {
        // The command writes the letter D or U.
        (true, Some(true)) => Value::Text("D".into()),
        (true, Some(false)) => Value::Text("U".into()),
        // The function answers one or zero.
        (false, Some(true)) => Value::Int(1),
        (false, Some(false)) => Value::Int(0),
        // The state could not be determined: the v1 answers an empty text.
        (_, None) => Value::Text("".into()),
    };
    if is_the_command {
        write_the_answer(rt, "GetKeyState", values, 0, answer.clone(), line)?;
    }
    Ok(answer)
}

/// The state of the key of this name.
///
/// The answer is `None` when the name is not a key of the v1, and it is
/// the state of the key when it is one.
fn the_state_of_a_key(
    rt: &mut Runtime<'_>,
    name: Option<&Value>,
    _line: u32,
) -> Result<Option<bool>, RuntimeError> {
    let name = name.map(|value| value.to_text()).unwrap_or_default();
    let name = name.trim();
    if !keys::is_the_name_of_a_key(name) {
        return Ok(None);
    }
    match rt.desktop().key_is_down(name) {
        Ok(down) => Ok(Some(down)),
        // The state that the machine cannot read is the empty answer of
        // the v1: the key of the list that the machine does not know (the
        // LButton, the F13, the vkFF, the Joy1, the sc01e) answers nothing.
        Err(_) => Ok(None),
    }
}

/// `IniRead, name, file, section, key`: the value of a key of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the variable of the caller is
/// empty, the `ErrorLevel` keeps the value it had, and the script goes on.
pub(crate) fn ini_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    match crate::builtins::ini_read(rt, values.get(1..).unwrap_or(&[]), line, 4) {
        Ok(answer) => {
            write_the_answer(rt, "IniRead", values, 0, answer.clone(), line)?;
            Ok(answer)
        }
        Err(failure) => {
            // Measured on the binary of AutoHotkey v1.1.37.02: the output
            // variable of the IniRead holds "ERROR" when the key is not
            // there, and the command is not a failure of the script: the
            // ErrorLevel keeps the value it had, and the script goes on.
            let answer = Value::Text("ERROR".into());
            write_the_answer(rt, "IniRead", values, 0, answer.clone(), line)?;
            rt.note(format!("the command IniRead did not do the thing: {failure}"));
            Ok(answer)
        }
    }
}

/// `IniWrite, value, file, section, key`: write a key of a file.
///
/// Measured on the binary of v1.1.37.02: the file that cannot
/// be written is not a failure of the script: the `ErrorLevel` is one and
/// the script goes on.
pub(crate) fn ini_write(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1 writes the
    // file of an ini in Unicode when the file is not there yet, and it
    // keeps the encoding that the file has when it is there. The lines of
    // the file end with a carriage return and a linefeed.
    let answer = crate::files::ini_write_in(rt, values, line, variant, "UTF-16", "\r\n");
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `IniDelete, file, section, key`: take a key of a file away.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` keeps the value it
/// had, and the script goes on.
pub(crate) fn ini_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::files::ini_delete(rt, values, line, variant);
    match answer {
        Ok(value) => Ok(value),
        Err(failure) => {
            rt.note(format!("the command IniDelete did not do the thing: {failure}"));
            Ok(Value::Text("".into()))
        }
    }
}

/// `PixelGetColor, name, x, y`: the colour of a pixel of the screen.
pub(crate) fn pixel_get_color(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "PixelGetColor",
        values,
        line,
        crate::builtins::pixel_get_color,
        0,
    )
}

/// `Random, name, min, max`: a number between the two.
pub(crate) fn random(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(rt, "Random", values, line, crate::builtins::random, 0)
}

/// `WinGetTitle, name, title, ...`: the title of a window.
///
/// Measured on the binary of v1.1.37.02: the window that is
/// not there is not a failure of the script: the variable of the caller is
/// empty, the `ErrorLevel` keeps the value it had, and the script goes on.
///
/// The exclusions -- the third and the fourth parameters -- are not carried
/// yet, and the refusal of the tree stands for them.
pub(crate) fn win_get_title(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The `WinGetTitle` of the v1 never stops the script: measured on
    // the binary of v1.1.37.02, the `WinGetTitle` of a
    // window that is not there writes the empty text into the variable
    // of the caller and the script goes on. And the `ErrorLevel` does
    // not change: measured on the same day, the `WinGetTitle` leaves the
    // `ErrorLevel` as it was.
    match crate::builtins::win_get_title(
        rt,
        &windows::the_target_of_the_v1(values.get(1..).unwrap_or(&[]), 0),
        line,
        variant,
    ) {
        Ok(answer) => {
            write_the_answer(rt, "WinGetTitle", values, 0, answer.clone(), line)?;
            Ok(answer)
        }
        Err(failure) => {
            write_the_answer(rt, "WinGetTitle", values, 0, Value::Text("".into()), line)?;
            rt.note(format!(
                "the command WinGetTitle did not do the thing: {failure}"
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// `SetWorkingDir, folder`: the folder where the files of the script are.
///
/// Measured on the binary of v1.1.37.02: the folder that is
/// not there is not a failure of the script: the `ErrorLevel` is one and the
/// script goes on.
pub(crate) fn set_working_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::builtins::set_working_dir(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileInstall, source, destination, ...`: take a copy of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one and the
/// script goes on.
pub(crate) fn file_install(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::builtins::file_install(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `StringLen, name, text`: the length of the text of a variable.
pub(crate) fn string_len(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "StringLen",
        values,
        line,
        crate::builtins::str_len,
        0,
    )
}

/// `StringMid, name, text, start, length`: a part of the text of a variable.
pub(crate) fn string_mid(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "StringMid",
        values,
        line,
        crate::builtins::sub_str,
        0,
    )
}

/// `StringGetPos, name, text, search, occurrence, offset`: the place of a text.
///
/// Measured on the binary of v1.1.37.02: the place counts from
/// zero, and it is minus one when the text is not there. The occurrence is
/// the one that the caller wants: "L1" is the first from the left and "R1" is
/// the first from the right, and the number that is alone is the first from
/// the right. The offset is the number of characters that the search skips
/// over, and it is on the side that the occurrence names.
pub(crate) fn string_get_pos(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let haystack = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let needle = values
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let occurrence = values
        .get(3)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let offset = values
        .get(4)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    let (from_the_right, number) = the_occurrence_of_the_v1(&occurrence, line)?;
    let method = rt.case_sense().the_method();
    let offset = if offset < 0.0 {
        0usize
    } else {
        offset as usize
    };
    let characters: Vec<char> = haystack.chars().collect();
    let needle_characters: Vec<char> = needle.chars().collect();
    // The offset is on the side that the occurrence names: the left one
    // skips the characters of the beginning, and the right one skips the
    // characters of the end.
    let (text, from) = if from_the_right {
        let end = characters.len().saturating_sub(offset);
        (characters[..end].to_vec(), 0usize)
    } else {
        let from = offset.min(characters.len());
        (characters[from..].to_vec(), from)
    };
    let places = the_places_of_the_needle(&text, &needle_characters, method);
    // The place is the one of the occurrence that the caller wants, and it
    // is always relative to the first character of the text.
    let place = if number == 0 {
        None
    } else if from_the_right {
        places.iter().rev().nth(number - 1).copied()
    } else {
        places.get(number - 1).copied()
    };
    let answer = match place {
        Some(place) => Value::Int((place + from) as i64),
        None => Value::Int(-1),
    };
    // Measured on the binary of v1.1.37.02: the `ErrorLevel`
    // of the v1 is zero when the text is there and one when it is not.
    rt.set_the_error_level(Value::Int(if place.is_some() { 0 } else { 1 }));
    write_the_answer(rt, "StringGetPos", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The occurrence of the `StringGetPos` of the v1.
///
/// Measured on the binary of v1.1.37.02: the occurrence is the
/// letter "L" or "R" and the number of the one that the caller wants, and
/// the number that is alone is the first from the right. The number that is
/// not a number is no occurrence at all, and the place is minus one.
fn the_occurrence_of_the_v1(text: &str, line: u32) -> Result<(bool, usize), RuntimeError> {
    let wanted = text.trim();
    if !parameters::is_an_occurrence(wanted) {
        return Err(RuntimeError {
            message: format!("Parameter #4 invalid.\n     Specifically: {wanted}"),
            line,
        });
    }
    let Some(first) = wanted.chars().next() else {
        // The occurrence that is not there is the first from the left.
        return Ok((false, 1));
    };
    let from_the_right = match first {
        'L' | 'l' => false,
        'R' | 'r' => true,
        // The number that is alone is the first from the right.
        _ => return Ok((true, 1)),
    };
    let number = wanted[1..].trim().parse::<usize>().unwrap_or(0);
    Ok((from_the_right, number))
}

/// The places where the needle is in the text, with the method of the case.
fn the_places_of_the_needle(
    text: &[char],
    needle: &[char],
    method: crate::runtime::CaseMethod,
) -> Vec<usize> {
    let mut places = Vec::new();
    if needle.len() > text.len() {
        return places;
    }
    let wanted: String = needle.iter().collect();
    for at in 0..=(text.len() - needle.len()) {
        let found: String = text[at..at + needle.len()].iter().collect();
        if crate::runtime::the_same_text(&found, &wanted, method) {
            places.push(at);
        }
    }
    places
}

/// `StringReplace, name, text, search, replace, all`: a text with another.
///
/// Measured on the binary of v1.1.37.02: the first occurrence
/// of the text is the one that is replaced, and the parameter that says
/// "all" replaces every one of them. The sense of the case says whether the
/// letters of the text and of the search are the same.
pub(crate) fn string_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let haystack = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let needle = values
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let replacement = values
        .get(3)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let every = values
        .get(4)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let method = rt.case_sense().the_method();
    let limit = if the_replace_all_of_the_v1(&every) {
        usize::MAX
    } else {
        1
    };
    let (answer, count) =
        the_text_with_the_needle_in_it(&haystack, &needle, &replacement, limit, method);
    // Measured on the binary of v1.1.37.02: the `ErrorLevel`
    // of the v1 is the number of the replacements when the parameter says
    // "useerrorlevel", and zero when it does not.
    rt.set_the_error_level(Value::Int(if the_use_error_level_of_the_v1(&every) {
        count as i64
    } else {
        0
    }));
    write_the_answer(
        rt,
        "StringReplace",
        values,
        0,
        Value::Text(answer.clone().into()),
        line,
    )?;
    Ok(Value::Text(answer.into()))
}

/// Whether the `ReplaceAll` of the `StringReplace` of the v1 replaces every
/// occurrence of the text.
///
/// Measured on the binary of v1.1.37.02: the parameter says
/// "all" when it has the letter "a" -- in any case -- or the digit "1" in
/// it, and when it has the word "useerrorlevel" in it -- in any case, and
/// wherever it is in the parameter. The parameter that says nothing replaces
/// the first occurrence and no other.
fn the_replace_all_of_the_v1(text: &str) -> bool {
    let wanted = text.trim();
    if the_use_error_level_of_the_v1(wanted) {
        return true;
    }
    wanted.contains('a') || wanted.contains('A') || wanted.contains('1')
}

/// Whether the parameter of the `StringReplace` of the v1 says that the
/// number of the replacements goes into the `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the parameter says
/// it when it has the word "useerrorlevel" in it, in any case, and wherever
/// it is in the parameter.
fn the_use_error_level_of_the_v1(text: &str) -> bool {
    text.trim().to_lowercase().contains("useerrorlevel")
}

/// The text with the needle in it replaced by the other text, and the number
/// of the replacements.
///
/// The limit is the number of the replacements that the caller allows, and the
/// part of the text that is at the right of the last one is left as it is.
fn the_text_with_the_needle_in_it(
    haystack: &str,
    needle: &str,
    replacement: &str,
    limit: usize,
    method: crate::runtime::CaseMethod,
) -> (String, usize) {
    let characters: Vec<char> = haystack.chars().collect();
    let needle_characters: Vec<char> = needle.chars().collect();
    let places = the_places_of_the_needle(&characters, &needle_characters, method);
    let mut answer = String::new();
    let mut at = 0usize;
    let mut count = 0usize;
    for place in places {
        if place < at || count >= limit {
            break;
        }
        answer.extend(characters[at..place].iter());
        answer.push_str(replacement);
        at = place + needle_characters.len();
        count += 1;
    }
    answer.extend(characters[at.min(characters.len())..].iter());
    (answer, count)
}

/// `StrReplace(Haystack, Needle, ReplaceText, OutputVarCount, Limit)`: a text
/// with another.
///
/// Measured on the binary of v1.1.37.02: the needle is not
/// with the case when the sense of the case is Off, and every occurrence of
/// it is replaced when the limit is not there. The fourth parameter is the
/// variable that receives the number of the replacements -- a bare name
/// receives it and a text, a number or an expression does not -- and the
/// fifth is the number of the replacements that the caller allows. The limit
/// that is zero replaces none of them.
pub(crate) fn str_replace(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let haystack = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let needle = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let replacement = values
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let limit = values
        .get(4)
        .and_then(|value| value.to_number())
        .unwrap_or(-1.0);
    let method = rt.case_sense().the_method();
    let limit = if limit < 0.0 {
        usize::MAX
    } else {
        limit as usize
    };
    let (answer, count) =
        the_text_with_the_needle_in_it(&haystack, &needle, &replacement, limit, method);
    // The number of the replacements goes into the variable of the caller,
    // and a fourth argument that is not a variable has nowhere to go.
    if let Some(Value::Reference(_)) = values.get(3) {
        rt.write_reference(&values[3], Value::Int(count as i64));
    }
    Ok(Value::Text(answer.into()))
}

/// `StringSplit, name, text, delimiters, chars`: the parts of a text.
pub(crate) fn string_split(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "StringSplit",
        values,
        line,
        crate::builtins::str_split,
        0,
    )
}

/// `StringTrimLeft, name, text, count`: a text without the letters of its
/// left, as many as the count says.
pub(crate) fn string_trim_left(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let count = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
        .max(0.0) as usize;
    let answer = Value::Text(text.chars().skip(count).collect::<String>().into());
    write_the_answer(rt, "StringTrimLeft", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// `StringTrimRight, name, text, count`: a text without the letters of its
/// right.
pub(crate) fn string_trim_right(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let count = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
        .max(0.0) as usize;
    let letters: Vec<char> = text.chars().collect();
    let keep = letters.len().saturating_sub(count);
    let answer = Value::Text(letters[..keep].iter().collect::<String>().into());
    write_the_answer(rt, "StringTrimRight", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// `StringLower, name, text, case`: a text with the letters in lower case.
pub(crate) fn string_lower(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "StringLower",
        values,
        line,
        crate::builtins::change_case,
        0,
    )
}

/// `StringUpper, name, text, case`: a text with the letters in upper case.
pub(crate) fn string_upper(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "StringUpper",
        values,
        line,
        crate::builtins::change_case,
        1,
    )
}

/// `StringRight, name, text, count`: the letters of the right of a text.
pub(crate) fn string_right(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    let count = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i64;
    let part = if count <= 0 {
        Value::Text("".into())
    } else {
        crate::builtins::sub_str(rt, &[text, Value::Int(-count)], line, 0)?
    };
    write_the_answer(rt, "StringRight", values, 0, part.clone(), line)?;
    Ok(part)
}

// -- the files of the machine, and the ErrorLevel ---------------------------------

/// `FileAppend, text, file`: add to the end of a file.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is one when there was a problem and zero otherwise.
///
/// Measured on the binary of v1.1.37.02: the file that cannot
/// be written is not a failure of the script: the `ErrorLevel` is one and the
/// script goes on.
pub(crate) fn file_append(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // `FileAppend` that has no name of its own writes the text nowhere -- not
    // even in the file of the script -- and the `ErrorLevel` is one. The
    // `ErrorLevel` is zero when the loop that reads has a file of its own:
    // the text goes to that file.
    if values.get(1).is_none() && rt.the_output_file_of_the_loop().is_none() {
        rt.set_the_error_level(Value::Int(1));
        rt.note("the command FileAppend did not do the thing: the text has no file to go to.");
        return Ok(Value::Text("".into()));
    }
    // The v1 writes the linefeeds of the text as CR+LF, and the asterisk
    // in front of the name of the file turns that off.
    //
    // Measured on the binary of v1.1.37.02: the
    // `FileAppend, "A`nB", f.txt` writes the text with CR+LF, and the
    // `FileAppend, "A`nB", *f.txt` writes it with LF alone. The text that
    // carries CR+LF is written as it is: the v1 does not add a carriage
    // return to a linefeed that has one, and it adds one to the linefeeds
    // that have none.
    let mut values = values.to_vec();
    let mut translation = true;
    if let Some(name) = values.get(1).cloned() {
        let text = name.to_text();
        // The asterisk alone is the standard output, and the two of them
        // are the standard error; the asterisk in front of the name of a
        // file turns the translation of the linefeeds off.
        if text == "*" || text == "**" {
            // The name is the console of the machine.
        } else if let Some(rest) = text.strip_prefix('*') {
            translation = false;
            values[1] = Value::Text(rest.to_string().into());
        }
    }
    let answer = crate::files::file_append_with_the_translation(
        rt,
        &values,
        line,
        variant,
        translation,
    );
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileCreateDir, folder`: make a folder.
///
/// Measured on the binary of v1.1.37.02: the folder that is
/// already there is not a failure of the script: the `ErrorLevel` is zero
/// and the script goes on. The folder that cannot be made is not a failure
/// of the script either: the `ErrorLevel` is one and the script goes on.
pub(crate) fn file_create_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    // The folder that is already there is not an error of the machine: the
    // v1 does nothing and the `ErrorLevel` is zero.
    if let Ok(attributes) = rt.desktop().attributes_of_the_pattern(&path, "D") {
        if attributes.iter().any(|attribute| attribute.contains('D')) {
            rt.set_the_error_level(Value::Int(0));
            return Ok(Value::Text("".into()));
        }
    }
    let answer = crate::builtins::dir_create(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileSetAttrib, attributes, file`: change the attributes of a file.
///
/// Measured on the binary of v1.1.37.02: the name of the
/// file may be left out, and the file of the loop that runs is the one
/// that is changed. The command that cannot be done is not a failure of
/// the script: the `ErrorLevel` is one and the script goes on.
pub(crate) fn file_set_attrib(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The name of the file may be left out, and the file of the loop that
    // runs is the one that is changed.
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        rt.set_the_error_level(Value::Int(1));
        rt.note("the command FileSetAttrib did not do the thing: there is no file of a loop.");
        return Ok(Value::Text("".into()));
    };
    let answer = crate::files::file_set_attrib(rt, &values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileCopyDir, source, destination`: take a copy of a folder.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on.
pub(crate) fn file_copy_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::files::dir_copy(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileMoveDir, source, destination, way`: move a folder.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on.
pub(crate) fn file_move_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::files::dir_move(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileRemoveDir, folder`: take a folder away.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on.
pub(crate) fn file_remove_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::builtins::dir_delete(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileCopy, source, destination`: take a copy of a file.
///
/// Measured on the binary of v1.1.37.02: the source of the
/// v1 may be a pattern, and the command takes a copy of every file that
/// matches it -- into the folder of the destination, with the name of the
/// file. The `ErrorLevel` is the number of the files that could not be
/// copied, and the v1 goes on: the `ErrorLevel` is the only report of it.
pub(crate) fn file_copy(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let from = crate::files::the_name_of_a_file(values, 0, 1, "FileCopy", line)?;
    let to = crate::files::the_name_of_a_file(values, 1, 2, "FileCopy", line)?;
    let overwrite = crate::files::flag_of(values, 2, "FileCopy", line)?;
    let files = files::the_files_of_the_pattern(rt, &from, line)?;
    let mut failed = 0;
    for file in files {
        let destination = if files::is_a_pattern(&from) {
            files::the_path_in_the_folder(&to, files::the_name_of_the_file(&file))
        } else {
            to.clone()
        };
        if let Err(reason) = rt.desktop().copy_file(&file, &destination, overwrite) {
            failed += 1;
            rt.note(format!("the file {file} was not copied: {reason}"));
        }
    }
    rt.set_the_error_level(Value::Int(failed));
    Ok(Value::Text("".into()))
}

/// `FileDelete, file`: delete a file.
///
/// Measured on the binary of v1.1.37.02: the file of the v1
/// may be a pattern, and the command deletes every file that matches it. The
/// `ErrorLevel` is the number of the files that failed to be deleted, and it
/// is zero when the pattern matches nothing.
///
/// Measured on the binary of v1.1.37.02: the name that is not
/// a pattern is the name of one file, and the file that is not there is a
/// failure of the command: the `ErrorLevel` is one.
pub(crate) fn file_delete(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = crate::files::the_name_of_a_file(values, 0, 1, "FileDelete", line)?;
    let files = if files::is_a_pattern(&path) {
        files::the_files_of_the_pattern(rt, &path, line)?
    } else {
        // The name that is not a pattern is the name of one file.
        vec![path.clone()]
    };
    let mut failed = 0;
    for file in files {
        if let Err(reason) = rt.desktop().delete_file(&file) {
            failed += 1;
            rt.note(format!("the file {file} was not deleted: {reason}"));
        }
    }
    rt.set_the_error_level(Value::Int(failed));
    Ok(Value::Text("".into()))
}

/// `FileMove, source, destination`: move a file.
///
/// Measured on the binary of v1.1.37.02: the source of the v1
/// may be a pattern, and the command moves every file that matches it -- into
/// the folder of the destination, with the name of the file. The `ErrorLevel`
/// is the number of the files that could not be moved, and the v1 goes on.
pub(crate) fn file_move(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let from = crate::files::the_name_of_a_file(values, 0, 1, "FileMove", line)?;
    let to = crate::files::the_name_of_a_file(values, 1, 2, "FileMove", line)?;
    let overwrite = crate::files::flag_of(values, 2, "FileMove", line)?;
    let files = files::the_files_of_the_pattern(rt, &from, line)?;
    let mut failed = 0;
    for file in files {
        let destination = if files::is_a_pattern(&from) {
            files::the_path_in_the_folder(&to, files::the_name_of_the_file(&file))
        } else {
            to.clone()
        };
        if let Err(reason) = rt.desktop().move_file(&file, &destination, overwrite) {
            failed += 1;
            rt.note(format!("the file {file} was not moved: {reason}"));
        }
    }
    rt.set_the_error_level(Value::Int(failed));
    Ok(Value::Text("".into()))
}

/// `FileSetTime, file, ...`: change the time of a file.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is the number of the files that failed to be changed.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the file
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on.
pub(crate) fn file_set_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The name of the file may be left out, and the file of the loop that
    // runs is the one that is changed.
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        rt.set_the_error_level(Value::Int(1));
        rt.note("the command FileSetTime did not do the thing: there is no file of a loop.");
        return Ok(Value::Text("".into()));
    };
    let answer = crate::files::file_set_time(rt, &values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// The `ErrorLevel` of a command of the v1 that the machine could not do.
///
/// Measured on the binary of v1.1.37.02: the command that
/// cannot be done is not a failure of the script: the `ErrorLevel` is one and
/// the script goes on. The `ErrorLevel` is zero when the command did the
/// thing.
pub(crate) fn the_error_level_of_a_command_that_goes_on(
    rt: &mut Runtime<'_>,
    answer: Result<Value, RuntimeError>,
) -> Result<Value, RuntimeError> {    match answer {
        Ok(value) => {
            rt.set_the_error_level(Value::Int(0));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Int(1));
            rt.note(format!(
                "the command did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// The answer of a command of the files of the v1 that writes into a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command that cannot be done is not a failure of the script: the
/// `ErrorLevel` is one and the script goes on, and the variable of the caller
/// is empty.
fn the_answer_of_a_file_command(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
    handler: BuiltinHandler,
    flavour: u8,
) -> Result<Value, RuntimeError> {
    let answer = handler(rt, values.get(1..).unwrap_or(&[]), line, flavour);
    let answer = the_error_level_of_a_command_that_goes_on(rt, answer)?;
    write_the_answer(rt, name, values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The values of a command of the files of the v1 whose name of the file may
/// be left out.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the file may be left out, and the file of the loop that runs is the one
/// that is used. The answer is nothing when there is no file at all.
fn the_values_of_the_file_of_the_loop(
    rt: &mut Runtime<'_>,
    values: &[Value],
) -> Option<Vec<Value>> {
    // The name of the file is the second parameter of the command of the v1.
    let file = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    if !file.is_empty() {
        return Some(values.to_vec());
    }
    let current = rt.the_file_of_the_loop()?;
    let mut values = values.to_vec();
    if values.len() < 2 {
        values.push(Value::Text(current.into()));
    } else {
        values[1] = Value::Text(current.into());
    }
    Some(values)
}

/// The answer of a command of the files of the v1 whose name of the file may
/// be left out.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the file may be left out, and the file of the loop that runs is the one
/// that is used. There is no file at all: the `ErrorLevel` is one, the script
/// goes on, and the variable of the caller is empty.
fn the_answer_of_a_file_of_the_loop(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
    handler: BuiltinHandler,
    flavour: u8,
) -> Result<Value, RuntimeError> {
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        rt.set_the_error_level(Value::Int(1));
        rt.note(format!(
            "the command {name} did not do the thing: there is no file of a loop."
        ));
        write_the_answer(rt, name, values, 0, Value::Text("".into()), line)?;
        return Ok(Value::Text("".into()));
    };
    the_answer_of_a_file_command(rt, name, &values, line, handler, flavour)
}

/// `FileSelectFile, name, ...`: the file that the user chose.
pub(crate) fn file_select_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "FileSelectFile",
        values,
        line,
        crate::builtins::file_select,
        0,
    )
}

/// `FileSelectFolder, name, ...`: the folder that the user chose.
pub(crate) fn file_select_folder(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    the_answer_goes_into_the_first_output(
        rt,
        "FileSelectFolder",
        values,
        line,
        crate::builtins::dir_select,
        0,
    )
}

/// `InputBox, name, ...`: the text that the user wrote.
pub(crate) fn input_box_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The v2 answers with an object that carries the text of the user in
    // its `Value`, and the v1 writes that text into the variable of the
    // caller.
    let answer = crate::builtins::input_box(rt, values.get(1..).unwrap_or(&[]), line, 0)?;
    let text = match rt.read_property(&answer, "Value", line) {
        Ok(value) => value,
        Err(failure) => {
            return Err(RuntimeError {
                message: crate::runtime::the_message_of(&failure),
                line,
            });
        }
    };
    write_the_answer(rt, "InputBox", values, 0, text, line)?;
    Ok(answer)
}

/// `Run, target, dir, options, pid`: the program that runs.
///
/// Measured on the binary of v1.1.37.02: the shape of the v1
/// is the target, the working directory, the options and the variable that
/// takes the pid of the process. The `ErrorLevel` is not touched, unless the
/// options say "useerrorlevel": then it is zero when the program starts, and
/// the word "ERROR" when it does not.
///
/// Measured on the binary of v1.1.37.02: the `Run` does not
/// wait for the program: the script that starts a program that takes four
/// seconds ends at once, and the `RunWait` waits for it.
pub(crate) fn run_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    run_or_wait_of_the_v1(rt, values, line, false)
}

/// `RunWait, target, dir, options, pid`: the program that runs, and the wait.
///
/// The `RunWait` of the v1 is a command of its own, and the page of the
/// documentation carries it with the `Run`. Measured on the binary of
/// v1.1.37.02: the shape is the one of the `Run`, and the
/// `ErrorLevel` is the code of the program that ran.
///
/// The pid of the program that ran is not carried: the desktop that waits
/// for a program does not give the pid of it, and the parameter is refused
/// with the reason.
pub(crate) fn run_wait_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    run_or_wait_of_the_v1(rt, values, line, true)
}

/// The program that runs, and the `ErrorLevel` of it.
///
/// The two commands of the v1 have the same shape, and the `ErrorLevel` of
/// them is not the same: the `RunWait` writes the code of the program, and
/// the `Run` writes nothing unless the options say "useerrorlevel". The pid
/// of the program goes into the variable of the caller in the two of them.
fn run_or_wait_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    waits: bool,
) -> Result<Value, RuntimeError> {
    let target = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let dir = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let options = values
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let says = the_options_say_use_error_level(&options);
    if waits {
        // The `RunWait` waits for the program, and the pid of it goes into
        // the variable of the caller.
        let (pid, code, stdout, stderr) = match rt.desktop().run_and_wait(&target, &dir) {
            Ok(answer) => answer,
            Err(reason) => {
                // The v1 goes on when the program does not start, and the
                // `ErrorLevel` is the word that says it.
                if says {
                    rt.set_the_error_level(Value::Text("ERROR".into()));
                }
                return Err(RuntimeError {
                    message: reason,
                    line,
                });
            }
        };
        if !stdout.trim().is_empty() {
            rt.write_to_the_console(stdout.trim_end().to_string());
        }
        if !stderr.trim().is_empty() {
            rt.write_to_the_console(stderr.trim_end().to_string());
        }
        // The code of the program is the `ErrorLevel` of the `RunWait`.
        rt.set_the_error_level(Value::Int(code as i64));
        write_the_answer(rt, "RunWait", values, 3, Value::Int(pid as i64), line)?;
        return Ok(Value::Int(code as i64));
    }
    // The `Run` does not wait for the program: it starts it and goes on.
    let pid = match rt.desktop().launch(&target, &dir) {
        Ok(pid) => pid,
        Err(reason) => {
            if says {
                rt.set_the_error_level(Value::Text("ERROR".into()));
            }
            return Err(RuntimeError {
                message: reason,
                line,
            });
        }
    };
    if says {
        rt.set_the_error_level(Value::Int(0));
    }
    // The pid of the process goes into the variable of the caller.
    write_the_answer(rt, "Run", values, 3, Value::Int(pid as i64), line)?;
    Ok(Value::Int(pid as i64))
}

/// Whether the options of the command say "useerrorlevel".
///
/// Measured on the binary of v1.1.37.02: the word is in the
/// options in any case, and wherever it is in them -- "xUseErrorLevel" says
/// it as well, and an option that is not known is ignored.
fn the_options_say_use_error_level(options: &str) -> bool {
    options.to_lowercase().contains("useerrorlevel")
}

/// `ClipWait, timeout, kind`: the wait for the clipboard.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is one when the wait expires and zero when the clipboard has data
/// -- the other way round from the answer of the v2.
pub(crate) fn clip_wait_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::builtins::clip_wait(rt, values, line, variant)?;
    let expired = matches!(answer, Value::Int(0));
    rt.set_the_error_level(Value::Int(if expired { 1 } else { 0 }));
    Ok(answer)
}

/// `DllCall("function", ...)`: the call into a library of the machine.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is zero when the call works, and the code of the failure when it
/// does not -- the minus three when the library is not there, the minus four
/// when the function is not in it, and the minus two when the call itself is
/// not valid. The v1 goes on when the call fails, and the tree fails the
/// script with the reason of the machine.
pub(crate) fn dll_call_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The "Str" of the v1 writes into the variable of the script, and the
    // variable needs a buffer of its own: the call is a critical error when
    // it has none, and the script ends with it.
    //
    // Measured on the binary of v1.1.37.02: the
    // `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
    // "1149.99", "Ptr", 0, "Str", CurrencyStr, "Int", Size)` of a script
    // whose `CurrencyStr` had no `VarSetCapacity` before it is a critical
    // error: "This DllCall requires a prior VarSetCapacity.".
    if let Some(error) = the_call_that_needs_a_capacity(rt, values, line) {
        return Err(error);
    }
    match crate::builtins::dll_call_with_the_kind(rt, values, line) {
        Ok(answer) => {
            rt.set_the_error_level(Value::Int(0));
            Ok(answer)
        }
        Err((kind, error)) => {
            // The code of the failure is the `ErrorLevel` of the v1.
            rt.set_the_error_level(Value::Int(the_code_of_the_failure(kind)));
            // The v1 goes on when the call fails: the answer of the call is
            // the empty text, and the script does not stop.
            //
            // Measured on the binary of v1.1.37.02
            // (the probe of the measurement): the `DllCall("kernel32\NoSuchFunction")`
            // answers an empty text with the `ErrorLevel` at minus four, and
            // the `DllCall` of a library that is not there answers an empty
            // text with the `ErrorLevel` at minus three.
            rt.note(format!("the call did not go: {}", error.message));
            Ok(Value::Text("".into()))
        }
    }
}

/// The failure of a native call that writes into a variable with no room.
///
/// The arguments of a native call are the target, and then the pairs of a
/// type and of a value. A "Str" that is a variable is the buffer that the
/// machine writes into, and the v1 refuses the call when the variable has
/// no buffer of its own.
///
/// The variable that has content of its own is not refused: the machine
/// reads the content of it, and the call goes on.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("kernel32\lstrlenA", "Str", s)` of a script whose `s` holds
/// "hello" answers one -- the length of the ANSI text of the buffer of the
/// variable -- and the call is not refused. The
/// `DllCall("ole32\CLSIDFromString", "WStr", String, "UPtr", &CLSID)` of a
/// script whose `String` holds a GUID is the same: the call goes on and
/// answers zero.
fn the_call_that_needs_a_capacity(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Option<RuntimeError> {
    let mut index = 1;
    while index + 1 < values.len() {
        let Value::Text(kind) = &values[index] else {
            return None;
        };
        let value = &values[index + 1];
        let (kind, _) = crate::dll::parse_type(kind)?;
        if kind.is_text() {
            if let Value::Reference(reference) = value {
                if rt.the_room_of_the_buffer_of_a_variable(reference) == 0
                    && !the_variable_has_content(rt, reference)
                {
                    return Some(RuntimeError {
                        message: "This DllCall requires a prior VarSetCapacity.".to_string(),
                        line,
                    });
                }
            }
        }
        index += 2;
    }
    None
}

/// Whether the variable has content of its own.
///
/// The content is what the machine reads when the variable is the argument
/// of a native call as a "Str" or as a "WStr", and a variable that has none
/// of it is the one that the call refuses.
fn the_variable_has_content(rt: &Runtime<'_>, reference: &Reference) -> bool {
    let target = rt.the_variable_of_the_reference(reference);
    match rt.read_reference(&target) {
        Some(value) => !value.to_text().is_empty(),
        None => false,
    }
}

/// The code that the `ErrorLevel` of the v1 carries when a native call fails.
///
/// Measured on the binary of v1.1.37.02: the code is the
/// minus three when the library is not there, the minus four when the
/// function is not in it, and the minus two when the call itself is not
/// valid.
fn the_code_of_the_failure(kind: crate::dll::NativeFailureKind) -> i64 {
    match kind {
        crate::dll::NativeFailureKind::Invalid => -2,
        crate::dll::NativeFailureKind::NoLibrary => -3,
        crate::dll::NativeFailureKind::NoFunction => -4,
    }
}

/// `SoundPlay, Filename [, Wait]`: the sound of the machine.
///
/// Read in the CHM of the v1.1.37.02 (`SoundPlay.htm`): "To produce
/// standard system sounds, specify an asterisk followed by a number":
/// `*16` is the hand, `*32` the question, `*48` the exclamation, `*64`
/// the asterisk, and `*-1` the simple beep. "ErrorLevel is set to 1 if
/// there was a problem or 0 otherwise", and the command does not throw
/// when the sound of a file that is not there does not play -- the
/// a script of the v1 plays the system sound of its own dialogue of the
/// error, and it reads `ErrorLevel` afterwards.
pub(crate) fn sound_play_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let name = name.trim();
    // The asterisk names a sound of the system, and the system plays it:
    // the desktop of the tree cannot, and the sound of the system is the
    // one that the machine plays anyway.
    if name.starts_with('*') {
        rt.set_the_error_level(Value::Int(0));
        return Ok(Value::Int(1));
    }
    let played = rt.desktop().sound_play(name);
    rt.set_the_error_level(Value::Int(if played.is_err() { 1 } else { 0 }));
    // Measured on the binary of v1.1.37.02: the SoundPlay of
    // a file that is not there answers with the ErrorLevel and not with
    // the failure of the run.
    Ok(Value::Int(1))
}

/// `StringLeft, name, text, count`: the left of a text.
pub(crate) fn string_left(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    // The left of a text is the part of it that begins at its first
    // letter, and the count says how many letters it has.
    let text = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    let count = values.get(2).cloned().unwrap_or(Value::Text("".into()));
    let part = crate::builtins::sub_str(rt, &[text, Value::Int(1), count], line, 0)?;
    write_the_answer(rt, "StringLeft", values, 0, part.clone(), line)?;
    Ok(part)
}

// -- the environment of the machine ---------------------------------------------

/// The arithmetic of the v1 on a variable of the script.
///
/// Measured on the binary of v1.1.37.02: the `EnvAdd`, the
/// `EnvSub`, the `EnvMult` and the `EnvDiv` of the v1 are the arithmetic of
/// the v1 on a variable of the script -- the `EnvAdd, x, 3` with `x` at five
/// leaves `x` at eight -- and not the arithmetic of a variable of the
/// environment. The number that is not there is a zero, and the command
/// writes the result into the variable.
///
/// The two whole numbers give a whole number, and the division of them is
/// rounded towards the zero: the `EnvDiv, x, 3` with `x` at five leaves `x`
/// at one, and the `EnvDiv, x, 2` with `x` at five and a half leaves `x` at
/// two and three quarters.
fn env_arithmetic(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    name: &str,
    operation: TheArithmetic,
) -> Result<Value, RuntimeError> {
    let Some(variable) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    let Value::Reference(reference) = variable else {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(1, name, "a VarRef", variable),
            line,
        });
    };
    // The units of the time are the third parameter of the `EnvAdd` and of
    // the `EnvSub`, and they are the arithmetic of the date of the v1.
    if let Some(units) = values.get(2) {
        if !units.to_text().trim().is_empty() {
            return the_arithmetic_of_the_date(rt, values, line, name, operation, &units.to_text());
        }
    }
    let current = rt
        .read_reference(reference)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let current = crate::v1::the_number_at_the_start_of_a_text(&current);
    let other = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let other = crate::v1::the_number_at_the_start_of_a_text(&other);
    let left = the_number_of_the_v1(&current);
    let right = the_number_of_the_v1(&other);
    // The two whole numbers give a whole number, and the division of them is
    // rounded towards the zero. The number that is not there is a whole one.
    let whole =
        !matches!(current, Some(Value::Float(_))) && !matches!(other, Some(Value::Float(_)));
    let answer = match operation {
        TheArithmetic::Add => left + right,
        TheArithmetic::Subtract => left - right,
        TheArithmetic::Multiply => left * right,
        TheArithmetic::Divide => {
            if right == 0.0 {
                // The division by zero is refused when the script loads; the
                // variable is blank when it is not.
                rt.write_reference(variable, Value::Text("".into()));
                return Ok(Value::Text("".into()));
            }
            if whole {
                ((left as i64) / (right as i64)) as f64
            } else {
                left / right
            }
        }
    };
    let value = if whole {
        Value::Int(answer as i64)
    } else {
        Value::Float(answer)
    };
    rt.write_reference(variable, value.clone());
    Ok(value)
}

/// The arithmetic of the date of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// parameter of the `EnvAdd` and of the `EnvSub` is the unit of the time, and
/// the command is the arithmetic of the date of the machine. The `EnvAdd`
/// adds the amount to the date of the machine and answers with the date --
/// the `EnvAdd, out, 3, S` answers with the date of the machine three
/// seconds ahead -- and the `EnvSub` takes the unit from a date and answers
/// with the number of the units that are between the date and the date of the
/// machine: the `EnvSub, out, 20200101120000, S` answers with the number of
/// the seconds since the noon of the first of January of 2020.
///
/// The amount that is not a number leaves the variable empty, and the date
/// that is not a date answers with zero.
fn the_arithmetic_of_the_date(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    name: &str,
    operation: TheArithmetic,
    units: &str,
) -> Result<Value, RuntimeError> {
    let Some(variable) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    let Value::Reference(reference) = variable else {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(1, name, "a VarRef", variable),
            line,
        });
    };
    let Some(clock) = rt.wall_clock() else {
        return Err(RuntimeError {
            message: "the date of the machine is not known.".to_string(),
            line,
        });
    };
    let unit = the_number_of_the_unit_of_the_time(units);
    let text = values
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    match operation {
        TheArithmetic::Add => {
            // The amount that is not a number leaves the variable empty: the
            // "abc" is not a number, and the "5abc" is five.
            let Some(amount) = crate::v1::the_number_at_the_start_of_a_text(&text) else {
                return the_variable_is_empty(rt, variable);
            };
            let amount = the_number_of_the_v1(&Some(amount)) * unit as f64;
            // The base is the value of the variable: a timestamp of the v1.
            // A blank value is the moment of the machine; a value that is
            // not a date leaves the variable empty (the "5" is not a date).
            let base_text = rt
                .read_reference(reference)
                .map(|value| value.to_text())
                .unwrap_or_default();
            let base_time = if base_text.trim().is_empty() {
                the_file_time_of_the_machine(&clock.local)
            } else {
                let Some(base_number) =
                    crate::v1::the_number_at_the_start_of_a_text(&base_text)
                else {
                    return the_variable_is_empty(rt, variable);
                };
                let whole = the_number_of_the_v1(&Some(base_number)) as i64;
                let Some(base_date) = crate::v1::the_date_of_the_v1(&whole.to_string()) else {
                    return the_variable_is_empty(rt, variable);
                };
                the_file_time_of_the_machine(&base_date)
            };
            // The time is a number of a hundred of nanoseconds since the
            // first of January of 1601, and the arithmetic of it goes
            // around: the amount of the biggest number of the machine
            // leaves the date where it was.
            let file_time = base_time
                .wrapping_add(the_hundred_of_nanoseconds_of_the_amount(amount));
            let millis = (file_time / 10_000) as i64 - THE_MILLIS_BETWEEN_1601_AND_1970;
            let date = crate::date::from_unix_millis(millis);
            // The date that the machine does not read leaves the variable
            // empty: the machine reads the years from 1601 to 30827.
            if !(THE_FIRST_YEAR..=THE_LAST_YEAR).contains(&date.year) {
                return the_variable_is_empty(rt, variable);
            }
            let answer = crate::date::the_number_text(&date);
            let answer = Value::Text(answer.into());
            rt.write_reference(variable, answer.clone());
            Ok(answer)
        }
        TheArithmetic::Subtract => {
            // The text that is empty is zero.
            if text.is_empty() {
                rt.write_reference(variable, Value::Int(0));
                return Ok(Value::Int(0));
            }
            // The date that is not a date leaves the variable empty: the
            // "abc" is not a date, and the "5" is not one either.
            let Some(number) = crate::v1::the_number_at_the_start_of_a_text(&text) else {
                return the_variable_is_empty(rt, variable);
            };
            // The date of the v1 is the whole number of the amount: the
            // "20200101120000.5" is the noon of the first of January of 2020.
            let whole = the_number_of_the_v1(&Some(number)) as i64;
            let Some(date) = crate::v1::the_date_of_the_v1(&whole.to_string()) else {
                return the_variable_is_empty(rt, variable);
            };
            let difference =
                crate::date::to_unix_millis(&clock.local) - crate::date::to_unix_millis(&date);
            let answer = difference / 1000 / unit;
            rt.write_reference(variable, Value::Int(answer));
            Ok(Value::Int(answer))
        }
        // The `EnvMult` and the `EnvDiv` have no arithmetic of the date.
        _ => Ok(Value::Text("".into())),
    }
}

/// The variable of the script that the command leaves empty.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the amount
/// of the `EnvAdd` that is not a number leaves the variable empty, and the
/// answer of the command is the empty text.
fn the_variable_is_empty(rt: &mut Runtime<'_>, variable: &Value) -> Result<Value, RuntimeError> {
    rt.write_reference(variable, Value::Text("".into()));
    Ok(Value::Text("".into()))
}

/// The reach of the time of the machine.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the time of
/// the machine is a number of a hundred of nanoseconds since the first of
/// January of 1601, and the arithmetic of it goes around the largest number
/// of the machine. The machine reads the years from 1601 to 30827, and the
/// date that is not one of them leaves the variable empty: the `EnvAdd` of
/// a hundred thousand years is empty, and the `EnvAdd` of a hundred thousand
/// years before the machine is a date of the year 28793.
const THE_HUNDRED_OF_NANOSECONDS: u64 = 10_000_000;

/// The number of the milliseconds between the first of January of 1601 and the
/// first of January of 1970.
const THE_MILLIS_BETWEEN_1601_AND_1970: i64 = 11_644_473_600_000;

/// The first year that the machine reads.
const THE_FIRST_YEAR: i64 = 1601;

/// The last year that the machine reads.
const THE_LAST_YEAR: i64 = 30827;

/// The time of the machine, in the hundred of nanoseconds that it counts.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the time
/// of the machine is a number of a hundred of nanoseconds since the first of
/// January of 1601.
fn the_file_time_of_the_machine(local: &crate::date::DateTime) -> u64 {
    let millis = crate::date::to_unix_millis(local) + THE_MILLIS_BETWEEN_1601_AND_1970;
    (millis as u64) * 10_000
}

/// The amount of the seconds, in the hundred of nanoseconds that the time of
/// the machine counts.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// multiplication goes around the largest number of the machine, and so does
/// the amount of the seconds that does not fit in it.
fn the_hundred_of_nanoseconds_of_the_amount(amount: f64) -> u64 {
    let whole = amount as i64;
    let fraction = amount - whole as f64;
    (whole as u64)
        .wrapping_mul(THE_HUNDRED_OF_NANOSECONDS)
        .wrapping_add((fraction * THE_HUNDRED_OF_NANOSECONDS as f64) as u64)
}

/// The number of the seconds of the unit of the time.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the unit
/// is the first letter of the text -- the "Seconds" is the "S" -- and it is
/// the second, the minute, the hour or the day.
fn the_number_of_the_unit_of_the_time(units: &str) -> i64 {
    match units
        .trim()
        .chars()
        .next()
        .map(|letter| letter.to_ascii_uppercase())
    {
        Some('M') => 60,
        Some('H') => 3600,
        Some('D') => 86400,
        _ => 1,
    }
}

/// The arithmetic that a command of the v1 does.
#[derive(Clone, Copy)]
enum TheArithmetic {
    /// The sum.
    Add,
    /// The difference.
    Subtract,
    /// The product.
    Multiply,
    /// The quotient.
    Divide,
}

/// The number that the v1 reads in a value.
///
/// The number that is not there is a zero, and so is the text that does not
/// start with a number.
fn the_number_of_the_v1(value: &Option<Value>) -> f64 {
    match value {
        Some(Value::Int(number)) => *number as f64,
        Some(Value::Float(number)) => *number,
        _ => 0.0,
    }
}

/// `EnvAdd, variable, value`: add to the number of a variable of the script.
pub(crate) fn env_add(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    env_arithmetic(rt, values, line, "EnvAdd", TheArithmetic::Add)
}

/// `EnvSub, variable, value`: take from the number of a variable of the script.
pub(crate) fn env_sub(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    env_arithmetic(rt, values, line, "EnvSub", TheArithmetic::Subtract)
}

/// `EnvMult, variable, value`: multiply the number of a variable of the script.
pub(crate) fn env_mult(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    env_arithmetic(rt, values, line, "EnvMult", TheArithmetic::Multiply)
}

/// `EnvDiv, variable, value`: divide the number of a variable of the script.
pub(crate) fn env_div(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    env_arithmetic(rt, values, line, "EnvDiv", TheArithmetic::Divide)
}
