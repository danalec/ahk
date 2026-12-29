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

use crate::core_ops::builtin_spec::BuiltinHandler;
use crate::desktop::PixelRead;
use crate::runtime::{Runtime, RuntimeError, Value};

mod builtins_bridge;
mod chars;
mod commands;
mod controls;
mod dates;
mod events;
pub(crate) mod families;
mod files;
mod hotkeys;
mod keys;
mod keynames;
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
mod patterns;
pub(crate) mod random;
mod strings;
mod sub_commands;
mod table;
pub(crate) mod variables;
pub(crate) mod windows;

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
    answers_with_the_value, carries as carries_variable, may_not_be_declared,
    refusal_of as refusal_of_variable,
};

pub(crate) use chars::chr;
pub(crate) use chars::asc;

pub(crate) use keynames::{get_key_name, get_key_sc, get_key_vk};
pub(crate) use patterns::{regex_match, regex_replace};

pub(crate) use events::{on_clipboard_change, on_error, on_exit};

pub(crate) use dates::the_date_of_the_v1;

pub(crate) use kinds::{
    keeps_its_text, the_output_may_be_blank, the_transform_wants_a_number, wants_a_number,
};

pub(crate) use labels::the_label_of_the_command;
pub(crate) use labels::the_refusal_of_a_gosub;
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

pub(crate) use crate::core_ops::desktop_ops::critical;

pub(crate) use numbers::{
    the_count_of_the_loop, the_double_at_the_start_of_a_text, the_number_at_the_start_of_a_text,
    the_number_is_a_number, the_number_of_a_text, the_text_is_a_float, the_text_is_a_hex,
    the_text_is_a_whole_number_of_the_v1, the_text_is_a_number_for_the_arithmetic_of_the_v1,
    the_text_is_a_pure_number_of_the_v1, the_text_is_the_count_of_a_loop,
    the_text_of_the_number_that_fits,
    the_whole_number_at_the_start_of_a_text, the_whole_number_of_a_hex,
};

pub(crate) use parameters::is_the_name_of_a_variable;
pub(crate) use parameters::is_the_name_of_a_variable_that_may_carry_a_point;
pub(crate) use parameters::the_escapes_of_the_v1;
pub(crate) use parameters::the_refusal_of_a_parameter;
pub(crate) use parameters::the_refusal_of_a_parameter_that_may_not_be_blank;
pub(crate) use parameters::the_refusal_of_the_arity;
pub(crate) use parameters::the_refusal_of_the_name_of_a_variable;
pub(crate) use parameters::the_refusal_of_the_name_that_carries_an_illegal_character;
pub(crate) use parameters::the_refusal_of_the_name_that_the_percent_signs_hold;
pub(crate) use parameters::the_refusal_of_the_percent_sign_of_a_parameter;
pub(crate) use parameters::the_refusal_of_the_percent_sign_of_an_expression;
pub(crate) use parameters::the_refusal_of_the_point_of_an_operand;
pub(crate) use parameters::the_refusal_of_the_text_of_a_member;
pub(crate) use parameters::the_text_is_an_expression_of_the_v1;
pub(crate) use sub_commands::the_parameter_may_not_be_blank;
pub(crate) use sub_commands::the_refusal_of_a_sub_command;

pub(crate) use strings::{in_str, str_split, sub_str};
pub(crate) use strings::{the_text_of_the_characters_of_the_units, the_text_of_the_code_units};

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
    "ifwinexist",
    "ifwinnotactive",
    "ifwinnotexist",
    "installkeybdhook",
    "installmousehook",
    "keyhistory",
    "maxhotkeysperinterval",
    "maxmem",
    "menumaskkey",
    "noenv",
    "ltrim",
    "persistent",
];

/// Complete allowlist of all directives recognized by AutoHotkey v1.1.37.02.
///
/// Using an explicit allowlist prevents v2/v2.1/h2-only directives from
/// leaking into `v1` or `h1` by inheritance.
pub const ALL_V1_DIRECTIVES: &[&str] = &[
    // Shared directives carried by v1.1.37.02
    "clipboardtimeout",
    "errorstdout",
    "hotstring",
    "include",
    "includeagain",
    "inputlevel",
    "maxthreads",
    "maxthreadsbuffer",
    "maxthreadsperhotkey",
    "notrayicon",
    "requires",
    "singleinstance",
    "usehook",
    "warn",
    "winactivateforce",
    // v1-only directives
    "commentflag",
    "delimiter",
    "derefchar",
    "escapechar",
    "hotkeyinterval",
    "hotkeymodifiertimeout",
    "if",
    "iftimeout",
    "ifwinactive",
    "ifwinexist",
    "ifwinnotactive",
    "ifwinnotexist",
    "installkeybdhook",
    "installmousehook",
    "keyhistory",
    "maxhotkeysperinterval",
    "maxmem",
    "menumaskkey",
    "noenv",
    "ltrim",
    "persistent",
];

/// Whether `v1` knows the directive of this name (explicit allowlist).
pub fn carries_v1_directive(name: &str) -> bool {
    let wanted = name.to_lowercase();
    ALL_V1_DIRECTIVES.iter().any(|carried| *carried == wanted)
}

/// Whether the v1 knows the directive of this name (v1-only table).
pub fn carries_directive(name: &str) -> bool {
    let wanted = name.to_lowercase();
    DIRECTIVES.iter().any(|carried| *carried == wanted)
}

/// The value of the built-in variable of this name, when the name is one.
///
/// `None` means the name is not a built-in variable of the v1: the name is a
/// variable of the script.
pub(crate) fn lookup_variable(name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
    if let Some(answer) = variables::lookup(name, rt) {
        return Some(answer.map(|value| variables::the_built_in_value_of_the_v1(name, value)));
    }
    if variables::is_v1_shared_a_variable(name)
        || rt.dialect().carries_the_variable_of_the_extension(name)
    {
        return crate::core_ops::runtime_ops::builtin_var_lookup(name, rt)
            .map(|answer| answer.map(|value| variables::the_built_in_value_of_the_v1(name, value)));
    }
    None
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

/// The `MsgBox` of the v1: the forms of its parameters.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the handling of the `MsgBox`): with one parameter the
/// parameter is the text, and with three the parameters are the options, the
/// title and the text; a fourth one is the timeout in seconds. How many
/// parameters there are is decided by the parser, which reads the modes of
/// the command. The box of the tree reads the text, the title and the
/// options, so the three are handed to it in its own order.
///
/// **The timeout of the fourth parameter is carried**: the box closes by
/// itself when the time runs out, and it answers `"Timeout"` -- the name
/// that the `IfMsgBox` of the v1 reads.
pub(crate) fn msg_box_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let reordered: Vec<Value> = match values.len() {
        0 => vec![Value::Text("Press OK to continue.".into())],
        1 => vec![values[0].clone()],
        2 => vec![Value::Text("".into()), values[1].clone(), values[0].clone()],
        _ => vec![values[2].clone(), values[1].clone(), values[0].clone()],
    };
    // The fourth parameter is the time the box waits for the person.
    let timeout = values
        .get(3)
        .and_then(|value| the_timeout_of_the_v1(&value.to_text_in(rt)));
    let answer =
        crate::core_ops::fs_reg::msg_box_with_timeout(rt, &reordered, line, variant, timeout)?;
    // The `IfMsgBox` of the v1 reads the button of the last box.
    rt.the_button_of_the_last_msg_box = Some(answer.to_text_in(rt));
    Ok(answer)
}

/// The time the box of the v1 waits for the person, from the text of its
/// fourth parameter.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`window.cpp`, `MsgBox`): the number is read the way `ATOF` reads it, a
/// time that is longer than 2147483 seconds is that number, a time that is
/// negative is a tenth of a second, and the machine arms a timer of whole
/// milliseconds -- a time that is shorter than a millisecond is no timer at
/// all, and the box waits for the person.
fn the_timeout_of_the_v1(text: &str) -> Option<f64> {
    let mut seconds = crate::core_ops::strings::text_to_double(text);
    if seconds > 2147483.0 {
        seconds = 2147483.0;
    }
    if seconds < 0.0 {
        seconds = 0.1;
    }
    if (seconds * 1000.0) as u32 == 0 {
        return None;
    }
    Some(seconds)
}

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
        .map(|value| value.to_text_in(rt))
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
    match text.to_lowercase().as_str() {
        "endchars" => {
            let old = rt.hotstring_end_chars.clone();
            if let Some(new_val) = values.get(1)
                && !matches!(new_val, Value::Unset)
            {
                rt.hotstring_end_chars = new_val.to_text_in(rt);
            }
            return Ok(Value::Text(old.into()));
        }
        "mousereset" => {
            let old = if rt.hotstring_mouse_reset { "1" } else { "0" };
            if let Some(new_val) = values.get(1)
                && !matches!(new_val, Value::Unset)
            {
                rt.hotstring_mouse_reset = new_val.truthy();
            }
            return Ok(Value::Text(old.into()));
        }
        "reset" => return Ok(Value::Text("".into())),
        _ => {}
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
    //
    // The name of the load-time registration is the text up to the last `::`
    // (`::btw`), and the name of the command is the spelling of the v2
    // (`:btw:`): the guard has to know both, or the hotstring is watched
    // twice and the second one shadows the first.
    let the_name_of_the_load = text.rfind("::").map(|at| &text[..at]).unwrap_or("");
    if values.len() == 1
        && action.is_some()
        && rt.hotkeys().iter().any(|h| {
            crate::core_ops::desktop_ops::is_hotstring_kind(h.kind)
                && (h.name == definition || h.name == the_name_of_the_load)
        })
    {
        return Ok(Value::Text("".into()));
    }
    let mut arguments = alloc::vec![Value::Text(definition.into())];
    if let Some(action) = action {
        arguments.push(Value::Text(action.to_string().into()));
    } else if let Some(second) = values.get(1) {
        arguments.push(second.clone());
    }
    if let Some(third) = values.get(2) {
        while arguments.len() < 2 {
            arguments.push(Value::Unset);
        }
        arguments.push(third.clone());
    }
    crate::core_ops::desktop_ops::hotstring(rt, &arguments, line, 1)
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
    the_answer_goes_into_the_first_output(rt, "EnvGet", values, line, crate::core_ops::fs_reg::env_get, 0)
}

/// `SetEnv, Var, Value`: assign `Value` to the script variable `Var` (legacy
/// command equivalent of `Var = Value`). Measured on v1.1.37.02: `SetEnv` NEVER
/// mutates OS environment variables; it writes the script variable and respects
/// `AutoTrim` for text values.
pub(crate) fn set_env(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = match values.get(1) {
        None | Some(Value::Unset) => Value::Text("".into()),
        Some(Value::Text(raw)) => {
            let text = if rt.auto_trim() {
                raw.trim_matches([' ', '\t']).to_string()
            } else {
                raw.to_string()
            };
            the_number_of_a_legacy_text(&text).unwrap_or(Value::Text(text.into()))
        }
        Some(other) => other.clone(),
    };
    write_the_answer(rt, "SetEnv", values, 0, answer.clone(), line)?;
    Ok(answer)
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let value = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    match rt.desktop().env_set(&name, &value) {
        Ok(answer) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(Value::Text(answer.into()))
        }
        Err(reason) => {
            rt.set_the_error_level(Value::Text("1".into()));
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
    rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    rt.set_the_error_level(Value::Text("0".into()));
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
        crate::core_ops::fs_reg::file_get_attrib,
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
        crate::core_ops::fs_reg::file_get_size,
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
        crate::core_ops::fs_reg::file_get_time,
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
/// The exception of a command of the v1 that failed inside a `try`.
///
/// Measured on the binary of v1.1.37.02: inside a `try` the v1 throws -- the
/// `What` is the name of the command, the `Message` is the value of the
/// failure and the `Extra` is empty -- and outside a `try` it only sets the
/// `ErrorLevel`. The fork does the same (`Script::SetErrorLevelOrThrowStr`,
/// `source/script.cpp:18761-18767`).
pub(crate) fn the_exception_of_a_command(
    rt: &mut Runtime<'_>,
    what: &str,
    message: &str,
    line: u32,
) -> RuntimeError {
    rt.command_exception(what, message, line)
}

/// `FileRead, OutputVar, Filename`: the text of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not there is not a
/// failure of the script -- the `ErrorLevel` is one, the script goes on, and
/// the variable of the caller is empty -- but inside a `try` the v1 throws,
/// with `FileRead` for the `What` and `1` for the `Message`. Inside the
/// `try` the `ErrorLevel` is not set at all: the value it had before the
/// command is the one the `catch` reads.
pub(crate) fn file_read(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let raw_spec = values.get(1).map(|v| v.to_text_in(rt)).unwrap_or_default();
    let answer = the_read_of_the_file_of_the_options_of_the_v1(rt, &raw_spec, line);
    if answer.is_err() && rt.in_a_try_block() {
        // The variable of the caller is written empty, and the `ErrorLevel`
        // is not set at all: the value it had before the command is the one
        // the `catch` reads. The tree wrote the `ErrorLevel` one before it
        // threw.
        write_the_answer(rt, "FileRead", values, 0, Value::Text("".into()), line)?;
        return Err(the_exception_of_a_command(rt, "FileRead", "1", line));
    }
    let answer = the_error_level_of_a_command_that_goes_on(rt, answer)?;
    write_the_answer(rt, "FileRead", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The file read of the v1, with the options that its filename carries.
///
/// Read in the source of v1.1.37.02 (`script2.cpp`, `Line::FileRead`): the
/// options are the asterisk and the letter in front of the name of the file;
/// the letter `T` reads the CR+LF of the file as the LF, the letter `M` and
/// the letter `P` take the digits after them as the number of the bytes or
/// of the code page, and one space or tab follows them; the letter `T` and
/// any other letter skip the letter and the character after it, so a second
/// space is the first character of the name of the file.
fn the_read_of_the_file_of_the_options_of_the_v1(
    rt: &mut Runtime<'_>,
    raw_spec: &str,
    line: u32,
) -> Result<Value, RuntimeError> {
    let trimmed = raw_spec.trim_start_matches([' ', '\t']);
    if !trimmed.starts_with('*') {
        return crate::core_ops::fs_reg::file_read(rt, &[Value::Text(raw_spec.into())], line, 0);
    }
    let bytes = raw_spec.as_bytes();
    let mut filename_at = 0usize;
    let mut options: Vec<String> = Vec::new();
    loop {
        let mut cp = filename_at;
        while cp < bytes.len() && (bytes[cp] == b' ' || bytes[cp] == b'\t') {
            cp += 1;
        }
        if cp >= bytes.len() || bytes[cp] != b'*' {
            break;
        }
        let letter_index = cp + 1;
        if letter_index >= bytes.len() {
            filename_at = bytes.len();
            break;
        }
        let letter = bytes[letter_index].to_ascii_uppercase();
        match letter {
            b'T' => options.push("\n".to_string()),
            b'M' | b'P' => {
                let number_start = letter_index + 1;
                let mut number_end = number_start;
                while number_end < bytes.len() && bytes[number_end].is_ascii_digit() {
                    number_end += 1;
                }
                let number_text = &raw_spec[number_start..number_end];
                let Some(offset) = raw_spec[letter_index..]
                    .bytes()
                    .position(|byte| byte == b' ' || byte == b'\t')
                else {
                    // The v1 sets the last error to the invalid parameter and
                    // fails the command: the invalid option has no space.
                    rt.remember_the_last_error(87);
                    return Err(RuntimeError {
                        message: "1".to_string(),
                        line,
                    });
                };
                let separator = letter_index + offset;
                filename_at = separator + 1;
                if letter == b'M' {
                    let number = number_text.parse::<u64>().unwrap_or(0);
                    options.push(format!("m{number}"));
                } else {
                    // The code page of the machine and the two code pages
                    // of the Unicode have the names that the tree knows.
                    let number = number_text.parse::<i64>().unwrap_or(0);
                    let name = match number {
                        65001 => "UTF-8".to_string(),
                        1200 => "UTF-16".to_string(),
                        0 => "CP0".to_string(),
                        other => format!("CP{other}"),
                    };
                    options.push(name);
                }
                continue;
            }
            _ => {}
        }
        // The letter and one character after it are skipped.
        let mut next = letter_index + 1;
        if next < bytes.len() {
            next += 1;
        }
        filename_at = next;
    }
    let rest = &raw_spec[filename_at.min(raw_spec.len())..];
    let args = [
        Value::Text(rest.into()),
        Value::Text(options.join(" ").into()),
    ];
    crate::core_ops::fs_reg::file_read(rt, &args, line, 0)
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
        crate::core_ops::date::format_time,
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
    let name = name.map(|value| value.to_text_in(rt)).unwrap_or_default();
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
    match crate::core_ops::fs_reg::ini_read(rt, values.get(1..).unwrap_or(&[]), line, 4) {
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
    let answer = crate::core_ops::fs_reg::ini_write_in(rt, values, line, variant, "UTF-16", "\r\n");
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
    let answer = crate::core_ops::fs_reg::ini_delete(rt, values, line, variant);
    match answer {
        Ok(value) => Ok(value),
        Err(failure) => {
            rt.note(format!("the command IniDelete did not do the thing: {failure}"));
            Ok(Value::Text("".into()))
        }
    }
}

/// `PixelGetColor, name, x, y [, Mode]`: the colour of a pixel of the screen.
/// Returns `0xBBGGRR` by default and `0xRRGGBB` when `RGB` is present in `Mode`.
///
/// Measured on the isolated desktop of `ahk-mcp` against the v1.1.37.02,
/// where the `GetPixel` of the desktop answers `CLR_INVALID`
/// (`0xFFFFFFFF`):
/// - the default mode and `Alt` print the dword whole, `0xFFFFFFFF`, with
///   `ErrorLevel` zero (`script_autoit.cpp:201` of the v1.1 formats
///   `color`, and only the `RGB` mode formats `bgr_to_rgb(color)`);
/// - `RGB` prints `0xFFFFFF`, the low three bytes of the sentinel;
/// - `Slow` copies the pixel and answers the blank text with `ErrorLevel`
///   one when the copy fails, because the `PixelSearch` of the `Slow` mode
///   sets `ErrorLevel` for a `PixelGetColor`.
pub(crate) fn pixel_get_color(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let x = values.get(1).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let y = values.get(2).and_then(|v| v.to_number()).unwrap_or(0.0) as i64;
    let mode = values
        .get(3)
        .map(Value::to_text)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_rgb = mode.contains("rgb");
    let read = if mode.contains("slow") {
        rt.desktop()
            .the_pixel_of_a_capture(x, y)
            .and_then(|colour| {
                PixelRead::of_the_colour(&colour)
                    .ok_or_else(|| format!("the machine gave no colour: {colour}"))
            })
    } else {
        rt.desktop().the_pixel_read(x, y)
    };
    match read {
        Ok(PixelRead::Colour(red, green, blue)) => {
            let formatted = if is_rgb {
                format!("0x{red:02X}{green:02X}{blue:02X}")
            } else {
                format!("0x{blue:02X}{green:02X}{red:02X}")
            };
            let val = Value::Text(formatted.into());
            write_the_answer(rt, "PixelGetColor", values, 0, val.clone(), line)?;
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(val)
        }
        Ok(PixelRead::Sentinel) => {
            // The official does not ask what `GetPixel` answered; it
            // formats the sentinel. Measured on v1.1.37.02.
            let formatted = if is_rgb { "0xFFFFFF" } else { "0xFFFFFFFF" };
            let val = Value::Text(formatted.into());
            write_the_answer(rt, "PixelGetColor", values, 0, val.clone(), line)?;
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(val)
        }
        Err(reason) => {
            write_the_answer(rt, "PixelGetColor", values, 0, Value::Text("".into()), line)?;
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!("the command PixelGetColor did not do the thing: {reason}"));
            Ok(Value::Text("".into()))
        }
    }
}

/// `Random, name, min, max`: a number between the two.
///
/// Read in `script.cpp`, `ACT_RANDOM`: the numbers come out of the
/// Mersenne Twister of the v1 (`mt19937ar-cok.cpp`), seeded by the
/// `Random, , Seed` form when the output variable is not there. The min
/// and the max that are a float -- the whole text, the point or the
/// exponent as `IsPureNumeric` reads one -- take the float path:
/// `genrand_real1() * (max - min) + min`. Every other min and max is the
/// 32-bit int of `ArgToInt`, the default is `0` and `INT_MAX`, and the
/// answer is `genrand_int32() % (max - min + 1) + min` cut to 32 bits.
pub(crate) fn random(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let missing_output = match values.first() {
        None | Some(Value::Unset) => true,
        Some(Value::Reference(reference)) => reference.name.trim().is_empty(),
        _ => false,
    };
    let text_of = |at: usize| -> String {
        values
            .get(at)
            .map(|value| value.to_text_in(rt))
            .unwrap_or_default()
    };
    if missing_output {
        let seed_text = text_of(1);
        let seed = the_whole_number_at_the_start_of_a_text(&seed_text).unwrap_or(0) as u32;
        rt.seed_the_random_of_the_v1(seed);
        return Ok(Value::Text("".into()));
    }
    let min_text = text_of(1);
    let max_text = text_of(2);
    let is_float_of_the_random = |text: &str| {
        matches!(the_number_of_a_text(text), Some(Value::Float(_)))
    };
    let answer = if is_float_of_the_random(&min_text) || is_float_of_the_random(&max_text) {
        let mut low = if min_text.is_empty() {
            0.0
        } else {
            the_double_at_the_start_of_a_text(&min_text)
        };
        let mut high = if max_text.is_empty() {
            i32::MAX as f64
        } else {
            the_double_at_the_start_of_a_text(&max_text)
        };
        if low > high {
            core::mem::swap(&mut low, &mut high);
        }
        Value::Float(rt.next_random_real1_of_the_v1() * (high - low) + low)
    } else {
        let mut low = if min_text.is_empty() {
            0i32
        } else {
            the_whole_number_at_the_start_of_a_text(&min_text).unwrap_or(0) as i32
        };
        let mut high = if max_text.is_empty() {
            i32::MAX
        } else {
            the_whole_number_at_the_start_of_a_text(&max_text).unwrap_or(0) as i32
        };
        if low > high {
            core::mem::swap(&mut low, &mut high);
        }
        // The span of the whole range is 2^32, which does not fit the
        // 32-bit int of the source: it is read in the 64-bit arithmetic
        // of `(__int64)rand_max - rand_min + 1`.
        let span = (high as i64 - low as i64 + 1) as u64;
        let offset = rt.next_random_int32_of_the_v1() as u64 % span;
        Value::Int((offset as i64 + low as i64) as i32 as i64)
    };
    write_the_answer(rt, "Random", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// `WinGetTitle, name, title, ...`: the title of a window.
///
/// Measured on the binary of v1.1.37.02: the window that is
/// not there is not a failure of the script: the variable of the caller is
/// empty, the `ErrorLevel` keeps the value it had, and the script goes on.
///
/// The exclusions -- the third and the fourth parameters -- are carried:
/// the window that matches the title and the text is not the excluded one.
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
    match crate::core_ops::desktop_ops::win_get_title(
        rt,
        values.get(1..).unwrap_or(&[]),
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
    let answer = crate::core_ops::fs_reg::set_working_dir(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// `FileInstall, source, destination, ...`: take a copy of a file.
///
/// Measured on the binary of v1.1.37.02: the file that is not
/// there is not a failure of the script: the `ErrorLevel` is one and the
/// script goes on -- and inside a `try` the command throws, with
/// `FileInstall` for the `What` and `1` for the `Message`.
pub(crate) fn file_install(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let answer = crate::core_ops::fs_reg::file_install(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileInstall", answer, line)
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
        builtins_bridge::str_len,
        0,
    )
}

/// `StringMid, name, text, start [, length [, L]]`: a part of the text of a
/// variable.
///
/// Measured on the binary of v1.1.37.02: the start counts from one, and a
/// start that is less than one is the first character; a length that is
/// negative answers the empty text; a length that is left out takes the
/// text to the end. With the letter `L` the length characters are the ones
/// that end at the start (the character at the start is included), the
/// length that is left out is the start, and a window that would begin
/// before the first character is narrowed to begin at the first.
pub(crate) fn string_mid(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let start = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0) as i64;
    let count = match values.get(3) {
        Some(value) if !value.to_text_in(rt).trim().is_empty() => {
            Some(value.to_number().unwrap_or(0.0) as i64)
        }
        _ => None,
    };
    let leftwards = values
        .get(4)
        .map(|value| value.to_text_in(rt).trim().eq_ignore_ascii_case("L"))
        .unwrap_or(false);
    let answer = Value::Text(the_part_of_the_string_mid(&text, start, count, leftwards).into());
    write_the_answer(rt, "StringMid", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The part of a `StringMid` of the v1, the way the binary answers it.
fn the_part_of_the_string_mid(
    text: &str,
    start: i64,
    count: Option<i64>,
    leftwards: bool,
) -> String {
    let characters: Vec<char> = text.chars().collect();
    let length = characters.len() as i64;
    let (start, count) = if leftwards {
        let count = count.unwrap_or(start);
        let begin = start - count + 1;
        if begin < 1 {
            (1, count - (1 - begin))
        } else {
            (begin, count)
        }
    } else {
        (start, count.unwrap_or(length))
    };
    if count <= 0 || start > length {
        return String::new();
    }
    let begin = (start.max(1) - 1) as usize;
    let end = (begin as i64 + count).min(length) as usize;
    characters[begin..end].iter().collect()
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let needle = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let occurrence = values
        .get(3)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let offset = values
        .get(4)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0);
    let (from_the_right, number) = the_occurrence_of_the_v1(&occurrence);
    let method = rt.case_sense().the_method();
    let offset = if offset < 0.0 {
        0usize
    } else {
        offset as usize
    };
    // The places of the v1 count the code units of the UTF-16 text: the
    // `StringGetPos, p, "a" . Chr(0x1F600) . "b", "b"` is three.
    let haystack_characters: Vec<char> =
        the_text_of_the_code_units(&haystack).chars().collect();
    let needle_characters: Vec<char> = the_text_of_the_code_units(&needle).chars().collect();
    // Measured on the binary of v1.1.37.02: the occurrence that is zero or
    // less is no occurrence at all, and the empty needle is at the first
    // character of the text, whatever the direction and the offset are --
    // the text of the search is checked after the number of the occurrence.
    let place = if number <= 0 {
        None
    } else if needle_characters.is_empty() {
        Some(0)
    } else if from_the_right {
        // The offset skips the units of the end, and the search runs from
        // the right, without overlapping: the second occurrence of "FF" in
        // "FFFF" is the first pair.
        let end = haystack_characters.len().saturating_sub(offset);
        the_place_of_the_needle_from_the_right(
            &haystack_characters[..end],
            &needle_characters,
            number,
            method,
        )
    } else {
        // The offset skips the units of the beginning, and the search runs
        // from the left, without overlapping.
        let from = offset.min(haystack_characters.len());
        the_place_of_the_needle_from_the_left(
            &haystack_characters[from..],
            &needle_characters,
            number,
            method,
        )
        .map(|place| place + from)
    };
    let answer = match place {
        Some(place) => Value::Int(place as i64),
        None => Value::Int(-1),
    };
    // Measured on the binary of v1.1.37.02: the `ErrorLevel`
    // of the v1 is zero when the text is there and one when it is not.
    rt.set_the_error_level(Value::Text((if place.is_some() { "0" } else { "1" }).into()));
    write_the_answer(rt, "StringGetPos", values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The occurrence of the `StringGetPos` of the v1.
///
/// Measured on the binary of v1.1.37.02: the occurrence is the letter "L"
/// or "R", from the left or from the right, with the number of the one that
/// the caller wants -- the letter that stands alone is the first one -- and
/// the number that is alone is the first from the right. The number after
/// the letter is read the way the v1 reads a number of a command: the hex
/// when it starts with "0x", the digits at its start, and the rest of the
/// text is left out. The text that is not one of these is the first from
/// the left. The number that is zero or less is no occurrence at all.
fn the_occurrence_of_the_v1(text: &str) -> (bool, i64) {
    let Some(first) = text.chars().next() else {
        // The occurrence that is not there is the first from the left.
        return (false, 1);
    };
    match first {
        'L' | 'l' | 'R' | 'r' => {
            let from_the_right = first == 'R' || first == 'r';
            let rest = &text[1..];
            let number = if rest.is_empty() {
                1
            } else {
                the_whole_number_at_the_start_of_a_text(rest).unwrap_or(0)
            };
            (from_the_right, number)
        }
        // The number that is alone is the first from the right.
        '1' => (true, 1),
        // Measured on the binary of v1.1.37.02: the text that the v1 does
        // not know as an occurrence is the first from the left, and the
        // script goes on -- the load-time check refuses the literal, and
        // the value that comes from a variable does not fail the run.
        _ => (false, 1),
    }
}

/// Whether the needle is at this place of the text, with the method of the
/// case.
fn the_needle_is_at(
    text: &[char],
    at: usize,
    wanted: &str,
    length: usize,
    method: crate::runtime::CaseMethod,
) -> bool {
    let found: String = text[at..at + length].iter().collect();
    crate::runtime::the_same_text(&found, wanted, method)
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
    let length = needle.len();
    for at in 0..=(text.len() - length) {
        if the_needle_is_at(text, at, &wanted, length, method) {
            places.push(at);
        }
    }
    places
}

/// The place of the occurrence of the needle from the left, without
/// overlapping.
///
/// Measured on the binary of v1.1.37.02: the search goes on after the
/// occurrence that was found, so the second occurrence of "FF" in "FFFF" is
/// the second pair, at the place two.
fn the_place_of_the_needle_from_the_left(
    text: &[char],
    needle: &[char],
    number: i64,
    method: crate::runtime::CaseMethod,
) -> Option<usize> {
    let wanted: String = needle.iter().collect();
    let length = needle.len();
    let mut at = 0usize;
    let mut seen = 0i64;
    while at + length <= text.len() {
        if the_needle_is_at(text, at, &wanted, length, method) {
            seen += 1;
            if seen >= number {
                return Some(at);
            }
            at += length;
        } else {
            at += 1;
        }
    }
    None
}

/// The place of the occurrence of the needle from the right, without
/// overlapping.
///
/// Measured on the binary of v1.1.37.02: the second occurrence of "FF" in
/// "FFFF" searched from the right is the first pair, at the place zero, and
/// the search goes on in the text that comes before the occurrence that was
/// found.
fn the_place_of_the_needle_from_the_right(
    text: &[char],
    needle: &[char],
    number: i64,
    method: crate::runtime::CaseMethod,
) -> Option<usize> {
    let wanted: String = needle.iter().collect();
    let length = needle.len();
    let mut limit = text.len();
    let mut seen = 0i64;
    while limit >= length {
        let mut at = limit - length;
        let mut found = None;
        loop {
            if the_needle_is_at(text, at, &wanted, length, method) {
                found = Some(at);
                break;
            }
            if at == 0 {
                break;
            }
            at -= 1;
        }
        let place = found?;
        seen += 1;
        if seen >= number {
            return Some(place);
        }
        limit = place;
    }
    None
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
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    let needle = values
        .get(2)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    let replacement = values
        .get(3)
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    let every = values
        .get(4)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let method = rt.case_sense().the_method();
    let limit = if the_replace_all_of_the_v1(&every) {
        usize::MAX
    } else {
        1
    };
    let (answer, count) =
        the_text_with_the_needle_in_it(&haystack, &needle, &replacement, limit, method);
    // Read in `script2.cpp`, Line::StringReplace: when the parameter says
    // "useerrorlevel" the `ErrorLevel` is the number of the replacements;
    // otherwise it is the old rule of the v1 -- zero when at least one
    // replacement was made, and one when none was made.
    let error_level = if the_use_error_level_of_the_v1(&every) {
        count as i64
    } else if count == 0 {
        1
    } else {
        0
    };
    rt.set_the_error_level(Value::Int(error_level));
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
    // Measured on the binary of v1.1.37.02: the needle that is empty finds
    // nothing to replace -- the `StrReplace("abcabc", "", "Y", count)` is
    // "abcabc" with the count zero -- and the text stays as it is.
    if needle.is_empty() {
        return (haystack.to_string(), 0);
    }
    let characters: Vec<char> = haystack.chars().collect();
    let needle_characters: Vec<char> = needle.chars().collect();
    let places = the_places_of_the_needle(&characters, &needle_characters, method);
    let mut answer = String::new();
    let mut at = 0usize;
    let mut count = 0usize;
    for place in places {
        if count >= limit {
            break;
        }
        if place < at {
            continue;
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let needle = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let replacement = values
        .get(2)
        .map(|value| value.to_text_in(rt))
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
    // The needle is looked for among the code units of the UTF-16 text: the
    // writing that puts one character on every unit makes the places of the
    // search the places of the units, and the text that comes out of it is
    // turned back into the text of the units.
    let (answer, count) = the_text_with_the_needle_in_it(
        &the_text_of_the_code_units(&haystack),
        &the_text_of_the_code_units(&needle),
        &the_text_of_the_code_units(&replacement),
        limit,
        method,
    );
    let answer = the_text_of_the_characters_of_the_units(&answer);
    // The number of the replacements goes into the variable of the caller,
    // and a fourth argument that is not a variable has nowhere to go.
    if let Some(Value::Reference(_)) = values.get(3) {
        rt.write_reference(&values[3], Value::Int(count as i64));
    }
    Ok(Value::Text(answer.into()))
}

/// `StringSplit, name, text, delimiters, chars`: the parts of a text.
///
/// The parts go into the pseudo-array that the name of the first parameter
/// names: `<name>0` is the count and `<name>1` .. `<name>N` are the parts,
/// and `<name>` itself is left alone. Measured on the binary of
/// v1.1.37.02:
///
/// - the delimiters that are blank -- omitted or an empty parameter --
///   make every character of the text a part of its own, and the
///   characters to omit are not parts at all;
/// - every character of the Delimiters text is a delimiter, and the empty
///   parts are kept: `a--b` split at `-` is `a`, empty and `b`;
/// - the OmitChars are cut from both ends of every part;
/// - an empty text has no part (the count is zero);
/// - the text of the parts is not trimmed (`a - b` split at `-` is
///   `a ` and ` b`).
pub(crate) fn string_split(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(Value::Reference(reference)) = values.first() else {
        let value = values.first().cloned().unwrap_or(Value::Text("".into()));
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(1, "StringSplit", "a VarRef", &value),
            line,
        });
    };
    let base = reference.name.clone();
    let text = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let delimiters = values.get(2).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let omit = values.get(3).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let parts = the_parts_of_the_string_split(&text, &delimiters, &omit);
    rt.assign_the_variable_of_the_pseudo_array(
        &format!("{base}0"),
        Value::Int(parts.len() as i64),
    );
    for (index, part) in parts.into_iter().enumerate() {
        rt.assign_the_variable_of_the_pseudo_array(
            &format!("{base}{}", index + 1),
            Value::Text(part.into()),
        );
    }
    Ok(Value::Text("".into()))
}

/// The parts of a `StringSplit` of the v1.
///
/// The delimiters of the v1 are the characters of one text, and not a text
/// that is one delimiter: every character of it is a delimiter of its own,
/// and a delimiter that follows another one leaves an empty part. The
/// delimiters that are blank make every character a part, without the
/// characters to omit.
fn the_parts_of_the_string_split(text: &str, delimiters: &str, omit: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    if delimiters.is_empty() {
        return text
            .chars()
            .filter(|character| !omit.contains(*character))
            .map(|character| character.to_string())
            .collect();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if delimiters.contains(character) {
            parts.push(core::mem::take(&mut current));
        } else {
            current.push(character);
        }
    }
    parts.push(current);
    for part in &mut parts {
        *part = part
            .trim_matches(|character| omit.contains(character))
            .to_string();
    }
    parts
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let count = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
        .max(0.0) as usize;
    let answer = Value::Text(
        the_text_of_the_characters_of_the_units(
            &the_text_of_the_code_units(&text)
                .chars()
                .skip(count)
                .collect::<String>(),
        )
        .into(),
    );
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let count = values
        .get(2)
        .and_then(|value| value.to_number())
        .unwrap_or(0.0)
        .max(0.0) as usize;
    let letters: Vec<char> = the_text_of_the_code_units(&text).chars().collect();
    let keep = letters.len().saturating_sub(count);
    let answer = Value::Text(
        the_text_of_the_characters_of_the_units(&letters[..keep].iter().collect::<String>())
            .into(),
    );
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
    if the_third_parameter_is_the_title_case(values) {
        return the_answer_of_the_title_case(rt, "StringLower", values, line);
    }
    the_answer_goes_into_the_first_output(
        rt,
        "StringLower",
        values,
        line,
        crate::core_ops::strings::change_case,
        0,
    )
}

/// Whether the third parameter of the `StringUpper` or of the
/// `StringLower` of the v1 is the letter T: the title case.
///
/// Measured on the binary of v1.1.37.02: the letter does not know the
/// case, and a third parameter that is not the "T" is ignored.
fn the_third_parameter_is_the_title_case(values: &[Value]) -> bool {
    values
        .get(2)
        .map(|value| value.to_text().trim().eq_ignore_ascii_case("T"))
        .unwrap_or(false)
}

/// The answer of the `StringUpper` or of the `StringLower` of the v1 in
/// the title case.
fn the_answer_of_the_title_case(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    let text = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    let answer = Value::Text(the_title_case_of_a_text(&text).into());
    write_the_answer(rt, name, values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// The title case of the `StringUpper` and the `StringLower` of the v1.
///
/// Read in `util.h`, StrToTitleCase of v1.1.37.02: the first letter of
/// every word is the upper one and the rest of the letters are the lower
/// ones; a word begins at the start of the text and after a whitespace.
/// The letter that is not the first of a word is the lower one, even
/// after a "-" or an apostrophe: the `hello WORLD-foo's bar_baz` is
/// `Hello World-foo's Bar_baz`. The case is the case of the letters of
/// the machine and not of the ASCII alone: the `école ÜBER` is `École
/// Über`, and a digit before the first letter does not take the first
/// letter away: the `a1b 2c` is `A1b 2C`.
fn the_title_case_of_a_text(text: &str) -> String {
    let mut answer = String::with_capacity(text.len());
    let mut a_word_begins = true;
    for character in text.chars() {
        if character.is_whitespace() {
            answer.push(character);
            a_word_begins = true;
            continue;
        }
        if !character.is_alphabetic() {
            answer.push(character);
            continue;
        }
        if a_word_begins {
            answer.push(crate::core_ops::strings::upper_char_1to1(character));
            a_word_begins = false;
        } else {
            answer.push(crate::core_ops::strings::lower_char_1to1(character));
        }
    }
    answer
}

/// `StringUpper, name, text, case`: a text with the letters in upper case.
pub(crate) fn string_upper(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if the_third_parameter_is_the_title_case(values) {
        return the_answer_of_the_title_case(rt, "StringUpper", values, line);
    }
    the_answer_goes_into_the_first_output(
        rt,
        "StringUpper",
        values,
        line,
        crate::core_ops::strings::change_case,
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
        crate::core_ops::strings::sub_str(rt, &[text, Value::Int(-count)], line, 0)?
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
    //
    // Measured on the binary of v1.1.37.02: inside a `try` the `FileAppend`
    // that could not write throws -- the `What` is `FileAppend`, the
    // `Message` is `1` and the `Extra` is empty -- and the `ErrorLevel` is
    // not set at all, so it is zero after the `catch`.
    if values.get(1).is_none() && rt.the_output_file_of_the_loop().is_none() {
        if rt.in_a_try_block() {
            return Err(the_exception_of_a_command(rt, "FileAppend", "1", line));
        }
        rt.set_the_error_level(Value::Text("1".into()));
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
        let text = name.to_text_in(rt);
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
    if translation
        && values
            .first()
            .is_some_and(|v| !matches!(v, Value::Object(_)) && v.to_text_in(rt).contains("\r\n"))
    {
        translation = false;
    }
    // The encoding of the third parameter is the encoding of the v1, and
    // not the options of the v2: `script2.cpp`, `Line::FileAppend`, and
    // `script.h`, `ConvertFileEncoding`. It is checked when the file is
    // opened; the file that the loop that reads keeps open is not checked.
    let the_file_is_open =
        values.get(1).is_none() && rt.the_output_file_of_the_loop().is_some();
    if !the_file_is_open
        && let Some(encoding_value) = values.get(2).cloned()
    {
        let text = encoding_value.to_text_in(rt);
        match the_encoding_option_of_the_v1(&text) {
            Some(normalized) => values[2] = Value::Text(normalized.into()),
            None => {
                rt.remember_the_last_error(87);
                if rt.in_a_try_block() {
                    return Err(the_exception_of_a_command(rt, "FileAppend", "1", line));
                }
                rt.set_the_error_level(Value::Text("1".into()));
                rt.note(
                    "the command FileAppend did not do the thing: the encoding of the file is not known.",
                );
                return Ok(Value::Text("".into()));
            }
        }
    }
    let answer = crate::core_ops::fs_reg::file_append_with_translation(
        rt,
        &values,
        line,
        variant,
        translation,
    );
    let failed = answer.is_err();
    if failed && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(rt, "FileAppend", "1", line));
    }
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// The encoding of the third parameter of the `FileAppend` of the v1.
///
/// Read in the source of v1.1.37.02 (`script2.cpp`, `Line::FileAppend`, and
/// `script.h`, `ConvertFileEncoding`): the names are `UTF-8`, `UTF-8-RAW`,
/// `UTF-16`, `UTF-16-RAW` and `CP` followed by the digits of a code page;
/// the empty text is the encoding of the script. The code page 65001 is
/// UTF-8 and the code page 1200 is UTF-16. Any other text is not an
/// encoding: the caller fails the command with the last error 87.
fn the_encoding_option_of_the_v1(text: &str) -> Option<String> {
    if text.is_empty() {
        return Some(String::new());
    }
    let lowered = text.to_ascii_lowercase();
    match lowered.as_str() {
        "utf-8" => return Some("UTF-8".to_string()),
        "utf-8-raw" => return Some("UTF-8-RAW".to_string()),
        "utf-16" => return Some("UTF-16".to_string()),
        "utf-16-raw" => return Some("UTF-16-RAW".to_string()),
        _ => {}
    }
    let digits = lowered.strip_prefix("cp")?;
    let digits = digits.trim();
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<u64>().unwrap_or(0);
    Some(match number {
        65001 => "UTF-8".to_string(),
        1200 => "UTF-16".to_string(),
        0 => "CP0".to_string(),
        other => format!("CP{other}"),
    })
}

/// `FileCreateDir, folder`: make a folder.
///
/// Measured on the binary of v1.1.37.02: the folder that is
/// already there is not a failure of the script: the `ErrorLevel` is zero
/// and the script goes on. The folder that cannot be made -- a drive that is
/// not there -- is not a failure of the script either: the `ErrorLevel` is
/// one and the script goes on, and inside a `try` the command throws, with
/// `FileCreateDir` for the `What` and `1` for the `Message`.
pub(crate) fn file_create_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    // The folder that is already there is not an error of the machine: the
    // v1 does nothing and the `ErrorLevel` is zero.
    if let Ok(attributes) = rt.desktop().attributes_of_the_pattern(&path, "D")
        && attributes.iter().any(|attribute| attribute.contains('D')) {
            rt.set_the_error_level(Value::Text("0".into()));
            return Ok(Value::Text("".into()));
        }
    let answer = crate::core_ops::fs_reg::dir_create(rt, values, line, variant);
    the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileCreateDir", answer, line)
}

/// `FileSetAttrib, attributes, file`: change the attributes of a file.
///
/// Measured on the binary of v1.1.37.02: the name of the
/// file may be left out, and the file of the loop that runs is the one
/// that is changed. The name that names no file -- a file that is not there,
/// or a pattern that names nothing -- is not a failure of the command: the
/// `ErrorLevel` is zero. There is no file at all: the `ErrorLevel` is one,
/// and inside a `try` the command throws, with `FileSetAttrib` for the
/// `What` and `1` for the `Message`.
pub(crate) fn file_set_attrib(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // The name of the file may be left out, and the file of the loop that
    // runs is the one that is changed.
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        if rt.in_a_try_block() {
            return Err(the_exception_of_a_command(rt, "FileSetAttrib", "1", line));
        }
        rt.set_the_error_level(Value::Text("1".into()));
        rt.note("the command FileSetAttrib did not do the thing: there is no file of a loop.");
        return Ok(Value::Text("".into()));
    };
    if the_name_of_the_file_names_nothing(rt, &values, 1) {
        rt.set_the_error_level(Value::Int(0));
        return Ok(Value::Text("".into()));
    }
    let answer = crate::core_ops::fs_reg::file_set_attrib(rt, &values, line, variant);
    the_error_level_as_a_number_of_a_command_that_goes_on(rt, answer)
}

/// `FileCopyDir, source, destination`: take a copy of a folder.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on -- and inside a `try` the command throws, with
/// `FileCopyDir` for the `What` and `1` for the `Message`.
pub(crate) fn file_copy_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILECOPYDIR): the
    // flag is read with ArgToInt, and the flag of the overwrite is the one.
    let mut values = values.to_vec();
    if values.len() > 2 {
        let number = the_integer_of_an_argument_of_the_v1(rt, values.get(2));
        values[2] = Value::Int(if number == 1 { 1 } else { 0 });
    }
    let answer = crate::core_ops::fs_reg::dir_copy(rt, &values, line, variant);
    the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileCopyDir", answer, line)
}

/// `FileMoveDir, source, destination, way`: move a folder.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on -- and inside a `try` the command throws, with
/// `FileMoveDir` for the `What` and `1` for the `Message`.
pub(crate) fn file_move_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILEMOVEDIR): the
    // mode whose first character is "R" is the rename, and the other mode
    // is read with ArgToInt; the mode one and the mode two overwrite.
    let mut values = values.to_vec();
    if values.len() > 2 {
        let text = values[2].to_text_in(rt);
        let rename = text
            .chars()
            .next()
            .is_some_and(|letter| letter.eq_ignore_ascii_case(&'r'));
        if rename {
            values[2] = Value::Text("r".into());
        } else {
            let number = the_integer_of_an_argument_of_the_v1(rt, values.get(2));
            values[2] = Value::Int(match number {
                1 => 1,
                2 => 2,
                _ => 0,
            });
        }
    }
    let answer = crate::core_ops::fs_reg::dir_move(rt, &values, line, variant);
    the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileMoveDir", answer, line)
}

/// `FileRemoveDir, folder`: take a folder away.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the folder
/// that is not there is not a failure of the script: the `ErrorLevel` is one
/// and the script goes on -- and inside a `try` the command throws, with
/// `FileRemoveDir` for the `What` and `1` for the `Message`.
pub(crate) fn file_remove_dir(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILEREMOVEDIR):
    // the flag is read with ArgToInt, and the flag of the recursion is the
    // one.
    let mut values = values.to_vec();
    if values.len() > 1 {
        let number = the_integer_of_an_argument_of_the_v1(rt, values.get(1));
        values[1] = Value::Int(if number == 1 { 1 } else { 0 });
    }
    let answer = crate::core_ops::fs_reg::dir_delete(rt, &values, line, variant);
    the_error_level_of_a_command_that_goes_on_or_throws(rt, "FileRemoveDir", answer, line)
}

/// The whole number of an argument of a command of the v1, the way `ArgToInt`
/// of the v1 reads it: the number at the start of the text, cut to 32 bits.
pub(crate) fn the_integer_of_an_argument_of_the_v1(rt: &Runtime<'_>, value: Option<&Value>) -> i32 {
    let Some(value) = value else {
        return 0;
    };
    let text = value.to_text_in(rt);
    crate::v1::the_whole_number_at_the_start_of_a_text(&text).unwrap_or(0) as i32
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
    let from = crate::core_ops::runtime_ops::file_path_arg(values, 0, 1, "FileCopy", line)?;
    let to = crate::core_ops::runtime_ops::file_path_arg(values, 1, 2, "FileCopy", line)?;
    let overwrite = crate::core_ops::runtime_ops::file_flag_arg(values, 2, "FileCopy", line)?;
    let files = match files::the_files_of_the_pattern(rt, &from, line) {
        Ok(files) => files,
        // Measured on the binary of v1.1.37.02: the source whose folder
        // cannot be read is not a failure of the command -- the
        // `ErrorLevel` is the number zero and the script goes on, inside a
        // `try` as well.
        Err(reason) => {
            rt.note(format!(
                "the pattern {from} was not read: {}",
                reason.message
            ));
            rt.set_the_error_level(Value::Int(0));
            return Ok(Value::Text("".into()));
        }
    };
    let mut failed = 0;
    for file in files {
        let destination = files::the_destination_of_the_copy(rt, &from, &file, &to);
        if let Err(reason) = rt.desktop().copy_file(&file, &destination, overwrite) {
            failed += 1;
            rt.note(format!("the file {file} was not copied: {reason}"));
        }
    }
    // Measured on the binary of v1.1.37.02: inside a `try` the `FileCopy`
    // that could not copy a file throws -- the `What` is `FileCopy`, the
    // `Message` is the number of the files that failed and the `Extra` is
    // empty -- and the `ErrorLevel` is not set at all.
    if failed > 0 && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(
            rt,
            "FileCopy",
            &failed.to_string(),
            line,
        ));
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
    let path = crate::core_ops::runtime_ops::file_path_arg(values, 0, 1, "FileDelete", line)?;
    let is_a_pattern = files::is_a_pattern(&path);
    let files = if is_a_pattern {
        // Measured on the binary of v1.1.37.02: the pattern whose folder
        // cannot be read is not a failure of the command -- the `ErrorLevel`
        // is the number zero and the script goes on, inside a `try` as well,
        // and the pattern that matches nothing is not a failure either.
        match files::the_files_of_the_pattern(rt, &path, line) {
            Ok(files) => files,
            Err(reason) => {
                rt.note(format!(
                    "the pattern {path} was not read: {}",
                    reason.message
                ));
                rt.set_the_error_level(Value::Int(0));
                return Ok(Value::Text("".into()));
            }
        }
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
    // Measured on the binary of v1.1.37.02: inside a `try` the `FileDelete`
    // that could not delete a file throws -- the `What` is `FileDelete`, the
    // `Message` is the number of the files that failed and the `Extra` is
    // empty -- and the `ErrorLevel` is not set at all.
    if failed > 0 && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(
            rt,
            "FileDelete",
            &failed.to_string(),
            line,
        ));
    }
    // Measured on the binary of v1.1.37.02: the `ErrorLevel` of a pattern
    // is the number of the files that failed -- a number, "0x0" under the
    // `SetFormat, Integer, H` -- and the `ErrorLevel` of the name of one
    // file is the literal text "0" or "1".
    if is_a_pattern {
        rt.set_the_error_level(Value::Int(failed));
    } else {
        rt.set_the_error_level(Value::Text(failed.to_string().into()));
    }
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
    let from = crate::core_ops::runtime_ops::file_path_arg(values, 0, 1, "FileMove", line)?;
    let to = crate::core_ops::runtime_ops::file_path_arg(values, 1, 2, "FileMove", line)?;
    let overwrite = crate::core_ops::runtime_ops::file_flag_arg(values, 2, "FileMove", line)?;
    let files = match files::the_files_of_the_pattern(rt, &from, line) {
        Ok(files) => files,
        Err(reason) => {
            rt.note(format!(
                "the pattern {from} was not read: {}",
                reason.message
            ));
            rt.set_the_error_level(Value::Int(0));
            return Ok(Value::Text("".into()));
        }
    };
    let mut failed = 0;
    for file in files {
        let destination = files::the_destination_of_the_copy(rt, &from, &file, &to);
        if let Err(reason) = rt.desktop().move_file(&file, &destination, overwrite) {
            failed += 1;
            rt.note(format!("the file {file} was not moved: {reason}"));
        }
    }
    // Measured on the binary of v1.1.37.02: inside a `try` the `FileMove`
    // that could not move a file throws -- the `What` is `FileMove`, the
    // `Message` is the number of the files that failed and the `Extra` is
    // empty -- and the `ErrorLevel` is not set at all.
    if failed > 0 && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(
            rt,
            "FileMove",
            &failed.to_string(),
            line,
        ));
    }
    rt.set_the_error_level(Value::Int(failed));
    Ok(Value::Text("".into()))
}

/// `FileSetTime, file, ...`: change the time of a file.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` of
/// the v1 is the number of the files that failed to be changed. The name that
/// names no file -- a file that is not there, or a pattern that names nothing
/// -- is not a failure of the command: the `ErrorLevel` is zero. There is no
/// file at all: the `ErrorLevel` is one, and inside a `try` the command
/// throws, with `FileSetTime` for the `What` and `1` for the `Message`.
pub(crate) fn file_set_time(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        if rt.in_a_try_block() {
            return Err(the_exception_of_a_command(rt, "FileSetTime", "1", line));
        }
        rt.set_the_error_level(Value::Text("1".into()));
        rt.note("the command FileSetTime did not do the thing: there is no file of a loop.");
        return Ok(Value::Text("".into()));
    };
    if the_name_of_the_file_names_nothing(rt, &values, 1) {
        rt.set_the_error_level(Value::Int(0));
        return Ok(Value::Text("".into()));
    }
    let answer = crate::core_ops::fs_reg::file_set_time(rt, &values, line, variant);
    the_error_level_as_a_number_of_a_command_that_goes_on(rt, answer)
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
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(value)
        }
        Err(failure) => {
            rt.set_the_error_level(Value::Text("1".into()));
            rt.note(format!(
                "the command did not do the thing: {}",
                failure.message
            ));
            Ok(Value::Text("".into()))
        }
    }
}

/// The `ErrorLevel` of a command of the v1 that counts what it could not
/// do -- `FileSetAttrib` and `FileSetTime`.
///
/// Measured on the binary of v1.1.37.02: the `FileSetAttrib, +R, a.txt`
/// under `SetFormat, Integer, H` leaves "0x0" -- the count is a number
/// and follows the format of the moment it is written.
fn the_error_level_as_a_number_of_a_command_that_goes_on(
    rt: &mut Runtime<'_>,
    answer: Result<Value, RuntimeError>,
) -> Result<Value, RuntimeError> {
    match answer {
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

/// The answer of a command of the v1 that the machine could not do, and the
/// exception of it inside a `try`.
///
/// Measured on the binary of v1.1.37.02: the `FileCreateDir` of a drive that
/// is not there, the `FileMoveDir`, the `FileRemoveDir`, the `FileCopyDir`
/// and the `FileInstall` of a file that is not there throw inside a `try` --
/// the `What` is the name of the command, the `Message` is `1`, the `Extra`
/// is empty and the `Line` is the line of the command -- and the
/// `ErrorLevel` is not set at all, so the value it had before the command is
/// the one the `catch` reads. Outside a `try` the `ErrorLevel` is one and the
/// script goes on.
pub(crate) fn the_error_level_of_a_command_that_goes_on_or_throws(
    rt: &mut Runtime<'_>,
    name: &str,
    answer: Result<Value, RuntimeError>,
    line: u32,
) -> Result<Value, RuntimeError> {
    if answer.is_err() && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(rt, name, "1", line));
    }
    the_error_level_of_a_command_that_goes_on(rt, answer)
}

/// Whether the name of the file of that place names no file at all.
///
/// Measured on the binary of v1.1.37.02: the `FileSetAttrib` and the
/// `FileSetTime` of a file that is not there -- and of a pattern that names
/// no file -- are not a failure of the command: the `ErrorLevel` is zero and
/// the script goes on.
fn the_name_of_the_file_names_nothing(rt: &mut Runtime<'_>, values: &[Value], index: usize) -> bool {
    let path = values
        .get(index)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    if path.is_empty() {
        return false;
    }
    matches!(
        rt.desktop().attributes_of_the_pattern(&path, ""),
        Ok(found) if found.is_empty()
    )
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
        .map(|value| value.to_text_in(rt))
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
/// goes on, and the variable of the caller is empty. Inside a `try` the
/// command that could not be done -- and the one of no file of a loop at all
/// -- throws, with the name of the command for the `What` and `1` for the
/// `Message`, and the `ErrorLevel` is not set at all.
fn the_answer_of_a_file_of_the_loop(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    line: u32,
    handler: BuiltinHandler,
    flavour: u8,
) -> Result<Value, RuntimeError> {
    let Some(values) = the_values_of_the_file_of_the_loop(rt, values) else {
        write_the_answer(rt, name, values, 0, Value::Text("".into()), line)?;
        // The source sets the error of the parameter that is blank, even
        // when it throws the command (`script2.cpp`, `Line::FileGetTime`,
        // `Line::FileGetAttrib`, `Line::FileGetSize`:
        // `SetErrorsOrThrow(true, ERROR_INVALID_PARAMETER)`).
        rt.remember_the_last_error(87);
        if rt.in_a_try_block() {
            return Err(the_exception_of_a_command(rt, name, "1", line));
        }
        rt.set_the_error_level(Value::Text("1".into()));
        rt.note(format!(
            "the command {name} did not do the thing: there is no file of a loop."
        ));
        return Ok(Value::Text("".into()));
    };
    let answer = handler(rt, values.get(1..).unwrap_or(&[]), line, flavour);
    // The source sets the error of the machine even when it throws the
    // command: the number in front of the reason of the desktop is the one.
    match &answer {
        Ok(_) => rt.remember_the_last_error(0),
        Err(error) => {
            let code = error
                .message
                .strip_prefix('(')
                .and_then(|rest| rest.split_once(')'))
                .and_then(|(code, _)| code.parse::<i64>().ok())
                .unwrap_or(0);
            rt.remember_the_last_error(code);
        }
    }
    if answer.is_err() && rt.in_a_try_block() {
        // The variable of the caller is written empty, and the `ErrorLevel`
        // is not set at all: the value it had before the command is the one
        // the `catch` reads.
        write_the_answer(rt, name, &values, 0, Value::Text("".into()), line)?;
        return Err(the_exception_of_a_command(rt, name, "1", line));
    }
    let answer = the_error_level_of_a_command_that_goes_on(rt, answer)?;
    write_the_answer(rt, name, &values, 0, answer.clone(), line)?;
    Ok(answer)
}

/// `FileSelectFile, name, ...`: the file that the user chose.
pub(crate) fn file_select_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let options = values.get(1).map(Value::to_text).unwrap_or_default();
    let root = values.get(2).map(Value::to_text).unwrap_or_default();
    let title = values.get(3).map(Value::to_text).unwrap_or_default();
    let filter = values.get(4).map(Value::to_text).unwrap_or_default();
    match crate::core_ops::fs_reg::file_select_dialog(rt, &options, &root, &title, &filter, line) {
        Ok((chosen, cancelled)) => {
            write_the_answer(rt, "FileSelectFile", values, 0, Value::Text(chosen.clone().into()), line)?;
            rt.set_the_error_level(Value::Text((if cancelled { "1" } else { "0" }).into()));
            Ok(Value::Text(chosen.into()))
        }
        Err(failure) => {
            write_the_answer(rt, "FileSelectFile", values, 0, Value::Text("".into()), line)?;
            if rt.in_a_try_block() {
                return Err(the_exception_of_a_command(
                    rt,
                    "FileSelectFile",
                    &failure.message,
                    line,
                ));
            }
            rt.set_the_error_level(Value::Text("1".into()));
            Ok(Value::Text("".into()))
        }
    }
}

/// `FileSelectFolder, name, ...`: the folder that the user chose.
pub(crate) fn file_select_folder(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let starting = values.get(1).cloned().unwrap_or_else(|| Value::Text("".into()));
    let options = match values.get(2) {
        None | Some(Value::Unset) => Value::Int(3),
        Some(v) => {
            let text = v.to_text_in(rt);
            if text.trim().is_empty() {
                Value::Int(3)
            } else {
                v.clone()
            }
        }
    };
    let prompt = values.get(3).cloned().unwrap_or_else(|| Value::Text("".into()));
    let dir_args = [starting, options, prompt];
    match crate::core_ops::fs_reg::dir_select(rt, &dir_args, line, 0) {
        Ok(answer) => {
            let empty = answer.to_text_in(rt).is_empty();
            write_the_answer(rt, "FileSelectFolder", values, 0, answer.clone(), line)?;
            rt.set_the_error_level(Value::Text((if empty { "1" } else { "0" }).into()));
            Ok(answer)
        }
        Err(failure) => {
            write_the_answer(rt, "FileSelectFolder", values, 0, Value::Text("".into()), line)?;
            if rt.in_a_try_block() {
                return Err(the_exception_of_a_command(
                    rt,
                    "FileSelectFolder",
                    &failure.message,
                    line,
                ));
            }
            rt.set_the_error_level(Value::Text("1".into()));
            Ok(Value::Text("".into()))
        }
    }
}

/// `InputBox, OutputVar [, Title, Prompt, HIDE, Width, Height, X, Y, Font, Timeout, Default]`
pub(crate) fn input_box_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text_at = |idx: usize| -> String {
        values.get(idx).map(|v| v.to_text_in(rt)).unwrap_or_default()
    };
    let title = text_at(1);
    let prompt = text_at(2);
    let hide = text_at(3);
    let width = text_at(4);
    let height = text_at(5);
    let x = text_at(6);
    let y = text_at(7);
    let timeout = text_at(9);
    let default = text_at(10);

    let mut opts: Vec<String> = Vec::new();
    if hide.trim().eq_ignore_ascii_case("hide") {
        opts.push("Password".to_string());
    }
    let push_dim = |opts: &mut Vec<String>, prefix: &str, raw: &str| {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && trimmed.parse::<f64>().is_ok() {
            opts.push(format!("{prefix}{}", trimmed.parse::<f64>().unwrap_or(0.0) as i64));
        }
    };
    push_dim(&mut opts, "w", &width);
    push_dim(&mut opts, "h", &height);
    push_dim(&mut opts, "x", &x);
    push_dim(&mut opts, "y", &y);
    let timeout_trim = timeout.trim();
    if !timeout_trim.is_empty() && timeout_trim.parse::<f64>().is_ok() {
        opts.push(format!("T{timeout_trim}"));
    }
    let options = opts.join(" ");

    let answer = crate::core_ops::fs_reg::input_box(
        rt,
        &[
            Value::Text(prompt.into()),
            Value::Text(title.into()),
            Value::Text(options.into()),
            Value::Text(default.into()),
        ],
        line,
        0,
    )?;
    let text = match rt.read_property(&answer, "Value", line) {
        Ok(value) => value,
        Err(failure) => {
            return Err(RuntimeError {
                message: crate::runtime::the_message_of(&failure),
                line,
            });
        }
    };
    let result_str = rt
        .read_property(&answer, "Result", line)
        .map(|v| v.to_text_in(rt))
        .unwrap_or_default();
    let error_level = match result_str.as_str() {
        "OK" => 0,
        "Timeout" => 2,
        _ => 1,
    };
    write_the_answer(rt, "InputBox", values, 0, text, line)?;
    rt.set_the_error_level(Value::Text(error_level.to_string().into()));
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
/// The pid of the program that ran goes into the variable of the caller
/// (the fourth parameter), the way the `Run` does.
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let dir = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let options = values
        .get(2)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let says = the_options_say_use_error_level(&options);
    let (action, params) = the_action_and_the_params_of_a_run(&target);
    if waits {
        // The `RunWait` waits for the program, and the pid of it goes into
        // the variable of the caller.
        let (pid, code, stdout, stderr) =
            match rt.desktop().run_and_wait_shown(&target, &dir, &options) {
            Ok(answer) => answer,
            Err(reason) => {
                return the_failure_of_a_run(
                    rt, "RunWait", &action, &params, &reason, says, line,
                );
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
    let pid = match rt.desktop().launch_shown(&target, &dir, &options) {
        Ok(pid) => pid,
        Err(reason) => {
            return the_failure_of_a_run(rt, "Run", &action, &params, &reason, says, line);
        }
    };
    if says {
        rt.set_the_error_level(Value::Text("0".into()));
    }
    // The pid of the process goes into the variable of the caller.
    write_the_answer(rt, "Run", values, 3, Value::Int(pid as i64), line)?;
    Ok(Value::Int(pid as i64))
}

/// The action and the params of the target of a `Run`.
///
/// Measured on the binary of v1.1.37.02: the target that begins with a quote
/// is the action up to the quote that closes it, and the text after it is the
/// params -- the `"C:\no such dir\app.exe" arg1` is the action
/// `C:\no such dir\app.exe` and the params `arg1`. The target that does not
/// begin with a quote is the action up to the end of the first word that
/// holds a point: the `Z:\no-such-program.exe arg1 arg2` is the action
/// `Z:\no-such-program.exe` and the params `arg1 arg2`, and the
/// `C:\no such dir\app.exe arg1` is the action `C:\no such dir\app.exe` and
/// the params `arg1`. The target that holds no such word is the action, and
/// it has no params.
fn the_action_and_the_params_of_a_run(target: &str) -> (String, String) {
    let trimmed = target.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        return match rest.find('"') {
            Some(end) => (
                rest[..end].to_string(),
                rest[end + 1..].trim().to_string(),
            ),
            None => (rest.to_string(), String::new()),
        };
    }
    let mut end = trimmed.len();
    let mut at = 0usize;
    for word in trimmed.split(' ') {
        if word.contains('.') {
            end = at + word.len();
            break;
        }
        at += word.len() + 1;
    }
    (
        trimmed[..end].to_string(),
        trimmed[end..].trim().to_string(),
    )
}

/// The failure of a `Run` or of a `RunWait`.
///
/// Measured on the binary of v1.1.37.02: the options that say
/// "useerrorlevel" make the failure a value -- the `ErrorLevel` is the word
/// `ERROR`, nothing is thrown and the script goes on. Without them the
/// failure throws inside a `try` -- the `What` is the command, the `Message`
/// is "Failed attempt to launch program or document:" with the action and
/// the params between angle brackets on the lines under it, and the `Extra`
/// is the reason that the machine gave -- and outside a `try` it is an error
/// that stops the script, with the reason after "Specifically:".
fn the_failure_of_a_run(
    rt: &mut Runtime<'_>,
    what: &str,
    action: &str,
    params: &str,
    reason: &str,
    says: bool,
    line: u32,
) -> Result<Value, RuntimeError> {
    if says {
        rt.set_the_error_level(Value::Text("ERROR".into()));
        rt.note(format!("the command {what} did not do the thing: {reason}"));
        return Ok(Value::Text("".into()));
    }
    let message = format!(
        "Failed attempt to launch program or document:\nAction: <{action}>\nParams: <{params}>"
    );
    if rt.in_a_try_block() {
        return Err(the_exception_of_a_run(rt, what, &message, reason, line));
    }
    Err(RuntimeError {
        message: format!("{message}\n     Specifically: {reason}"),
        line,
    })
}

/// The error that a `Run` or a `RunWait` throws inside a `try`: the `Extra`
/// is the reason that the machine gave.
fn the_exception_of_a_run(
    rt: &mut Runtime<'_>,
    what: &str,
    message: &str,
    extra: &str,
    line: u32,
) -> RuntimeError {
    if let Ok(object) =
        crate::core_ops::objects::construct_error("error", &[Value::Text(message.into())], rt, line)
    {
        if let Value::Object(cell) = &object {
            let mut cell = cell.borrow_mut();
            cell.put("what", Value::Text(what.into()));
            cell.put("extra", Value::Text(extra.into()));
        }
        rt.throw_the_value(object);
    }
    RuntimeError {
        message: message.to_string(),
        line,
    }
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
    let slice = &values[..values.len().min(1)];
    let answer = crate::core_ops::fs_reg::clip_wait(rt, slice, line, variant)?;
    let expired = matches!(answer, Value::Int(0));
    rt.set_the_error_level(Value::Text((if expired { "1" } else { "0" }).into()));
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
    // Measured on v1.1.37.02: passing a `Str` variable with no buffer writes
    // into it fails with "This DllCall requires a prior VarSetCapacity.", while
    // read-only empty input strings (such as optional path parameters) proceed
    // without failing before the call.
    match crate::core_ops::desktop_ops::dll_call_with_the_kind(rt, values, line) {
        Ok(answer) => {
            rt.set_the_error_level(Value::Text("0".into()));
            Ok(answer)
        }
        Err((kind, error)) => {
            if error.message == "This DllCall requires a prior VarSetCapacity." {
                return Err(error);
            }
            // The code of the failure is the `ErrorLevel` of the v1.
            let code = the_code_of_the_failure(kind);
            rt.set_the_error_level(Value::Text(code.to_string().into()));
            // Measured on the binary of v1.1.37.02: inside a `try` the v1
            // throws -- the `What` is `DllCall`, the `Message` is the code of
            // the failure and the `Extra` is empty.
            if rt.in_a_try_block() {
                return Err(the_exception_of_a_command(
                    rt,
                    "DllCall",
                    &code.to_string(),
                    line,
                ));
            }
            // The v1 goes on when the call fails: the answer of the call is
            // the empty text, and the script does not stop.
            //
            // Measured on the binary of v1.1.37.02
            // (the probe of the measurement): the `DllCall("kernel32\NoSuchFunction")`
            // answers an empty text with the `ErrorLevel` at minus four, and
            // the `DllCall` of a library that is not there answers an empty
            // text with the `ErrorLevel` at minus three.
            rt.note(format!(
                "the call did not go: {} ({}), at the line {}",
                error.message,
                match values.first() {
                    Some(Value::Reference(reference)) => rt
                        .read_reference(reference)
                        .map(|value| value.to_text())
                        .unwrap_or_else(|| "?".into()),
                    other => other
                        .map(|value| value.to_text())
                        .unwrap_or_else(|| "?".into()),
                },
                line
            ));
            Ok(Value::Text("".into()))
        }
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
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let name = name.trim();
    // The asterisk names a sound of the system, and the system plays it:
    // the desktop of the tree cannot, and the sound of the system is the
    // one that the machine plays anyway.
    if name.starts_with('*') {
        rt.set_the_error_level(Value::Text("0".into()));
        return Ok(Value::Int(1));
    }
    let played = rt.desktop().sound_play(name);
    let failed = played.is_err();
    rt.set_the_error_level(Value::Text((if failed { "1" } else { "0" }).into()));
    // Measured on the binary of v1.1.37.02: the SoundPlay of
    // a file that is not there answers with the ErrorLevel and not with
    // the failure of the run -- and inside a `try` it throws, with
    // `SoundPlay` for the `What` and `1` for the `Message`.
    if failed && rt.in_a_try_block() {
        return Err(the_exception_of_a_command(rt, "SoundPlay", "1", line));
    }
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
    //
    // Measured on the binary of v1.1.37.02: a negative count is the empty
    // text -- the `StringLeft, out, "abcabc", -1` is blank -- and not the
    // count from the end that the `SubStr` of the v1 takes.
    let text = values.get(1).cloned().unwrap_or(Value::Text("".into()));
    let count = values.get(2).cloned().unwrap_or(Value::Text("".into()));
    if count
        .to_number()
        .is_some_and(|number| number < 0.0)
    {
        let part = Value::Text("".into());
        write_the_answer(rt, "StringLeft", values, 0, part.clone(), line)?;
        return Ok(part);
    }
    let part = crate::core_ops::strings::sub_str(rt, &[text, Value::Int(1), count], line, 0)?;
    write_the_answer(rt, "StringLeft", values, 0, part.clone(), line)?;
    Ok(part)
}

/// `SplitPath, path, name, dir, ext, name_no_ext, drive`: the parts of a
/// path of the v1.
///
/// Read in the source of v1.1.37.02 (`script2.cpp`, `Line::SplitPath`): the
/// drive is the letter and the colon of a path, or the server of a share,
/// or the scheme and the server of a URL; the name is what comes after the
/// last backslash (or colon, or slash of a URL); the extension is what
/// comes after the last dot of the name -- the dot at the start of the name
/// counts, so the extension of ".bashrc" is "bashrc" and the name without
/// it is empty -- and the directory is the path before the delimiter, the
/// drive included.
pub(crate) fn split_path(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = values
        .first()
        .map(|value| rt.the_text_of(value))
        .unwrap_or_default();
    let pieces = the_parts_of_the_path_of_the_v1(&path);
    for (index, piece) in pieces.into_iter().enumerate() {
        let at = index + 1;
        let Some(value) = values.get(at) else {
            continue;
        };
        if matches!(value, Value::Unset) {
            continue;
        }
        write_the_answer(rt, "SplitPath", values, at, Value::Text(piece.into()), line)?;
    }
    Ok(Value::Text("".into()))
}

/// The five parts of a path, the way the `SplitPath` of the v1 cuts it.
fn the_parts_of_the_path_of_the_v1(path: &str) -> [String; 5] {
    let mut name = String::new();
    let name_delimiter: Option<usize>;
    let mut drive = String::new();
    if let Some(colon) = path.find("://") {
        let after = colon + 3;
        let after_slice = &path[after..];
        let drive_end = if let Some(offset) = after_slice.find('/') {
            after + offset
        } else if let Some(offset) = after_slice.find('\\') {
            after + offset
        } else {
            path.len()
        };
        drive = path[..drive_end].to_string();
        name_delimiter = if drive_end < path.len() && drive_end + 1 < path.len() {
            let mut delimiter = path.rfind('/').unwrap_or(drive_end);
            if delimiter == colon + 2 {
                delimiter = path.rfind('\\').unwrap_or(delimiter);
            }
            name = path[delimiter + 1..].to_string();
            Some(delimiter)
        } else {
            Some(drive_end)
        };
    } else {
        let leading = path.trim_start_matches([' ', '\t']);
        let lead_offset = path.len() - leading.len();
        if let Some(rest) = leading.strip_prefix("\\\\") {
            let end = rest
                .find('\\')
                .map(|offset| lead_offset + 2 + offset)
                .unwrap_or(path.len());
            drive = path[lead_offset..end].to_string();
        } else if leading.as_bytes().get(1) == Some(&b':') {
            drive = path[lead_offset..lead_offset + 2].to_string();
        }
        let delimiter = path.rfind('\\').or_else(|| path.rfind(':'));
        name = match delimiter {
            Some(index) => path[index + 1..].to_string(),
            None => path.to_string(),
        };
        name_delimiter = delimiter;
    }
    let directory = match name_delimiter {
        None => String::new(),
        Some(index) if index >= path.len() => path.to_string(),
        Some(index) if path.as_bytes()[index] == b'\\' || path.as_bytes()[index] == b'/' => {
            path[..index].to_string()
        }
        Some(index) => path[..index + 1].to_string(),
    };
    let extension = match name.rfind('.') {
        Some(index) => name[index + 1..].to_string(),
        None => String::new(),
    };
    let name_without_extension = match name.rfind('.') {
        Some(index) => name[..index].to_string(),
        None => name.clone(),
    };
    [name, directory, extension, name_without_extension, drive]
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
    // the `EnvSub`, and they are the arithmetic of the date of the v1 when
    // the first character of the text is the one of the seconds, the
    // minutes, the hours or the days: the text is not trimmed, so a space
    // in front of the letter makes the command the arithmetic of the
    // numbers (source/script.cpp, ACT_ADD/ACT_SUB, the test of ARG3).
    if let Some(units) = values.get(2) {
        let text = units.to_text_in(rt);
        if text
            .chars()
            .next()
            .is_some_and(|letter| matches!(letter.to_ascii_uppercase(), 'S' | 'M' | 'H' | 'D'))
        {
            return the_arithmetic_of_the_date(rt, values, line, name, operation, &text);
        }
    }
    let current = rt
        .read_reference(reference)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    let other = values
        .get(1)
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    // Measured on the binary of v1.1.37.02 and read in the source of it
    // (`script.cpp`, the handling of `ACT_ADD`/`ACT_SUB`/`ACT_MULT`/
    // `ACT_DIV`): a text is a float when the number at its start holds a
    // point, and a whole one otherwise, and the text that is not a number
    // is the zero. The arithmetic of a float is the double of the text
    // (ATOF) and the arithmetic of the whole numbers is the whole number of
    // the text (ATOI64): the "EnvMult, 5, 2.5" is "12.500000" and the
    // "EnvMult, 5, 2abc" is "10".
    let is_a_float = |text: &str| the_text_of_the_environments_is_a_float(text);
    let whole_of = |text: &str| {
        crate::v1::the_whole_number_at_the_start_of_a_text(text).unwrap_or(0)
    };
    let double_of = |text: &str| crate::v1::the_double_at_the_start_of_a_text(text);
    let whole = !is_a_float(&current) && !is_a_float(&other);
    if whole {
        let left = whole_of(&current);
        let right = whole_of(&other);
        let answer = match operation {
            TheArithmetic::Add => left.wrapping_add(right),
            TheArithmetic::Subtract => left.wrapping_sub(right),
            TheArithmetic::Multiply => left.wrapping_mul(right),
            TheArithmetic::Divide => {
                if right == 0 {
                    // The division by zero is refused when the script loads;
                    // the variable is blank when it is not.
                    rt.write_reference(variable, Value::Text("".into()));
                    return Ok(Value::Text("".into()));
                }
                left.wrapping_div(right)
            }
        };
        let value = Value::Int(answer);
        rt.write_reference(variable, value.clone());
        return Ok(value);
    }
    let left = double_of(&current);
    let right = double_of(&other);
    let answer = match operation {
        TheArithmetic::Add => left + right,
        TheArithmetic::Subtract => left - right,
        TheArithmetic::Multiply => left * right,
        TheArithmetic::Divide => {
            if right == 0.0 {
                rt.write_reference(variable, Value::Text("".into()));
                return Ok(Value::Text("".into()));
            }
            left / right
        }
    };
    let value = Value::Float(answer);
    rt.write_reference(variable, value.clone());
    Ok(value)
}

/// Whether the text is a float for the arithmetic of a variable of the v1.
///
/// Read in the source of v1.1.37.02 (`util.cpp`, `IsPureNumeric` with the
/// impure flag): the number at the start of the text is a float when it
/// holds a point, and a whole one otherwise; the hex has no point, and the
/// exponent after a point is a part of the float while the exponent without
/// one is left out.
fn the_text_of_the_environments_is_a_float(text: &str) -> bool {
    let text = text.trim_start_matches([' ', '\t']);
    let text = match text.strip_prefix('-') {
        Some(rest) => rest,
        None => text.strip_prefix('+').unwrap_or(text),
    };
    let is_hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .is_some_and(|hex| hex.chars().next().is_some_and(|c| c.is_ascii_hexdigit()));
    let text = if is_hex {
        &text[2..]
    } else {
        text
    };
    let mut point = false;
    let mut digit = false;
    for character in text.chars() {
        if character == '.' {
            if is_hex || point {
                return false;
            }
            point = true;
        } else if if is_hex {
            character.is_ascii_hexdigit()
        } else {
            character.is_ascii_digit()
        } {
            digit = true;
        } else {
            return digit && point;
        }
    }
    digit && point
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
/// Read in the source of v1.1.37.02 (`script.cpp`, ACT_ADD/ACT_SUB and
/// `util.cpp`, `YYYYMMDDToSystemTime` and `YYYYMMDDSecondsUntil`): the
/// amount that is not a number of the arithmetic leaves the variable
/// unchanged, the date that is not a date leaves the variable empty, and
/// the blank second parameter of the `EnvSub` is the time of the machine.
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
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    match operation {
        TheArithmetic::Add => {
            // The amount that is not a number of the arithmetic leaves the
            // variable unchanged: the `ACT_ADD` returns OK when the amount is
            // not a pure number with the impure flag. The "abc" and the empty
            // text are not numbers, and the "5abc" and the "1e2" are five and
            // a hundred for ATOF.
            if !crate::v1::the_text_is_a_number_for_the_arithmetic_of_the_v1(&text) {
                return Ok(rt
                    .read_reference(reference)
                    .unwrap_or_else(|| Value::Text("".into())));
            }
            let amount = crate::v1::the_double_at_the_start_of_a_text(&text) * unit as f64;
            // The base is the value of the variable: a timestamp of the v1.
            // A blank value is the moment of the machine; a value that is
            // not a date leaves the variable empty (the "5" is not a date).
            let base_text = rt
                .read_reference(reference)
                .map(|value| value.to_text_in(rt))
                .unwrap_or_default();
            let base_time = if base_text.is_empty() {
                the_file_time_of_the_machine(&clock.local)
            } else {
                let Some(base_date) = crate::v1::the_date_of_the_v1(&base_text) else {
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
            let date = crate::core_ops::date::from_unix_millis(millis);
            // The date that the machine does not read leaves the variable
            // empty: the machine reads the years from 1601 to 30827.
            if !(THE_FIRST_YEAR..=THE_LAST_YEAR).contains(&date.year) {
                return the_variable_is_empty(rt, variable);
            }
            let answer = crate::core_ops::date::the_number_text(&date);
            let answer = Value::Text(answer.into());
            rt.write_reference(variable, answer.clone());
            Ok(answer)
        }
        TheArithmetic::Subtract => {
            // The blank second parameter is the time of the machine
            // (source/util.cpp, YYYYMMDDSecondsUntil): the answer is the
            // number of the units from it until the date of the variable.
            let start = if text.is_empty() {
                clock.local
            } else {
                let Some(date) = crate::v1::the_date_of_the_v1(&text) else {
                    return the_variable_is_empty(rt, variable);
                };
                date
            };
            let base_text = rt
                .read_reference(reference)
                .map(|value| value.to_text_in(rt))
                .unwrap_or_default();
            let end = if base_text.is_empty() {
                clock.local
            } else {
                let Some(date) = crate::v1::the_date_of_the_v1(&base_text) else {
                    return the_variable_is_empty(rt, variable);
                };
                date
            };
            let difference =
                crate::core_ops::runtime_ops::to_unix_millis(&end) - crate::core_ops::runtime_ops::to_unix_millis(&start);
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
/// Measured on the binary of AutoHotkey v1.1.37.02: the date that is not
/// a date leaves the variable empty, and the answer of the command is the
/// empty text.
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
fn the_file_time_of_the_machine(local: &crate::core_ops::date::DateTime) -> u64 {
    let millis = crate::core_ops::runtime_ops::to_unix_millis(local) + THE_MILLIS_BETWEEN_1601_AND_1970;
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

/// `Sort, VarName [, Options]`: sort the items of a variable in place.
pub(crate) fn sort(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(variable) = values.first() else {
        return Ok(Value::Text("".into()));
    };
    let Value::Reference(reference) = variable else {
        return Err(RuntimeError {
            message: crate::runtime::wants_a_reference(1, "Sort", "a VarRef", variable),
            line,
        });
    };
    let current = rt
        .read_reference(reference)
        .unwrap_or_else(|| Value::Text("".into()));
    let options = values
        .get(1)
        .cloned()
        .unwrap_or_else(|| Value::Text("".into()));
    let answer = crate::core_ops::strings::sort(rt, &[current, options], line, 1)?;
    rt.write_reference(variable, answer.clone());
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::the_encoding_option_of_the_v1;

    #[test]
    fn the_encoding_of_the_file_append_of_the_v1_is_the_one_of_the_source() {
        assert_eq!(the_encoding_option_of_the_v1(""), Some(String::new()));
        assert_eq!(
            the_encoding_option_of_the_v1("UTF-8"),
            Some(String::from("UTF-8"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("UTF-8-RAW"),
            Some(String::from("UTF-8-RAW"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("utf-16"),
            Some(String::from("UTF-16"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("CP65001"),
            Some(String::from("UTF-8"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("cp1200"),
            Some(String::from("UTF-16"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("CP0"),
            Some(String::from("CP0"))
        );
        assert_eq!(
            the_encoding_option_of_the_v1("CP1252"),
            Some(String::from("CP1252"))
        );
        assert_eq!(the_encoding_option_of_the_v1("RAW"), None);
        assert_eq!(the_encoding_option_of_the_v1("m5"), None);
        assert_eq!(the_encoding_option_of_the_v1("65001"), None);
    }
}
