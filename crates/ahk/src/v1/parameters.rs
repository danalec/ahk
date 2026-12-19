//! The parameters of the commands of the v1 that the v1 checks.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! command whose parameter the v1 does not want is refused when the script
//! loads -- before any line of it runs -- and the complaint of the v1 is
//! "Parameter #N invalid.\n     Specifically: {the text of the parameter
//! with its escapes read}". The text is the text of the parameter, and not its
//! value: the `SetTitleMatchMode, 1+1` is the "1+1".
//!
//! The command that reads one parameter takes the whole rest of the line:
//! the text that is left of the line goes into it, with a comma and a
//! space between -- the "AutoTrim, On, extra" is the "On, extra". The
//! command that reads more than one takes the text of each place, and the
//! text that is left of the line is not read.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::dialect::TheRefusalOfTheArity;
use crate::runtime::{CaseSense, FloatFormat, IntegerFormat, Value};

/// The refusal of the number of the parameters of a command of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// has two forms of the complaint, and the command says which one is the one
/// of it. The one that names the command is "\"X\" requires at least N
/// parameter(s)." with the text of the command after it; the other one names
/// the parameter that has to be there and has no text: "Parameter #N
/// required".
///
/// The commands of the v1 that do not have a rule here are the ones whose
/// complaint the table of the v1 carries: the number of the parameters that
/// it wants is the number of the table, and the name of the command is the
/// name of the table.
pub(crate) fn the_refusal_of_the_arity(name: &str, count: usize) -> Option<TheRefusalOfTheArity> {
    let rule = RULES_OF_THE_ARITY
        .iter()
        .find(|rule| rule.name.eq_ignore_ascii_case(name))?;
    // The complaint that names the command comes first: the "EnvSub" with no
    // parameter at all is refused with the number one, and the "EnvSub" with
    // one parameter is refused with the parameter that is missing.
    if count < rule.generic as usize {
        return Some(TheRefusalOfTheArity::AtLeast {
            name: rule.spelled.unwrap_or(rule.name),
            number: rule.generic,
        });
    }
    if rule.required != 0 && count < rule.required as usize {
        return Some(TheRefusalOfTheArity::Required {
            number: rule.required,
        });
    }
    // The two parameters that the command wants are named together.
    if let Some((first, second)) = rule.together
        && count < second as usize {
            return Some(TheRefusalOfTheArity::RequiredTogether { first, second });
        }
    None
}

/// The arity of a command of the v1 that the table of the v1 does not carry.
struct Arity {
    /// The name of the command, as the table of the v1 spells it.
    name: &'static str,
    /// The number of the parameters that the complaint of the v1 names.
    generic: u8,
    /// The parameter that has to be there: the complaint of the v1 is
    /// "Parameter #N required" and it names no text.
    required: u8,
    /// The two parameters that have to be there together: the complaint of
    /// the v1 is "Parameter #N and M required." and it names no text.
    together: Option<(u8, u8)>,
    /// The name that the complaint of the v1 writes: the binary spells the
    /// name of the `SetStoreCapsLockMode` the way it is inside it.
    spelled: Option<&'static str>,
}

/// The commands of the v1 whose complaint is not the one of the table.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// "EnvSub" wants two parameters, and the complaint of the v1 names the
/// number one when the command has no parameter at all; the "ControlSend",
/// the "ControlSendRaw" and the "GuiControl" want two, and the
/// "WinMenuSelectItem" wants three, and the complaint of the v1 names the
/// parameter that is missing.
const RULES_OF_THE_ARITY: &[Arity] = &[
    Arity {
        name: "EnvSub",
        generic: 1,
        required: 2,
        together: None,
        spelled: None,
    },
    Arity {
        name: "ControlSend",
        generic: 0,
        required: 2,
        together: None,
        spelled: None,
    },
    // Measured on the binary of v1.1.37.02: the `ControlSendRaw` is
    // refused like the `ControlSend` -- the two are the same case in the
    // source of the v1 (source/script.cpp:6564-6568 of v1.1.37.02), and
    // the text that goes into the control has to be there.
    Arity {
        name: "ControlSendRaw",
        generic: 0,
        required: 2,
        together: None,
        spelled: None,
    },
    Arity {
        name: "GuiControl",
        generic: 0,
        required: 2,
        together: None,
        spelled: None,
    },
    Arity {
        name: "WinMenuSelectItem",
        generic: 0,
        required: 3,
        together: None,
        spelled: None,
    },
    Arity {
        name: "SetStoreCapsLockMode",
        generic: 1,
        required: 0,
        together: None,
        spelled: Some("SetStoreCapslockMode"),
    },
    // Measured on the binary of AutoHotkey v1.1.37.02: the `MouseClickDrag`
    // wants the place of the end of the drag -- the fourth and the fifth --
    // and the complaint of the v1 names the two of them together: "Parameter
    // #4 and 5 required.".
    Arity {
        name: "MouseClickDrag",
        generic: 1,
        required: 0,
        together: Some((4, 5)),
        spelled: None,
    },
];

/// The refusal of a parameter of a command of the v1.
///
/// The name is the name of the command as the script wrote it, and the
/// parameters are the texts that the script wrote. `None` means that the
/// command is not one that the v1 checks, or that the parameters are the
/// ones that it wants.
pub(crate) fn the_refusal_of_a_parameter(name: &str, parameters: &[String]) -> Option<String> {
    // The `Transform` has checks of its own, read in the source of the v1
    // (`script.cpp`, the handling of `ACT_TRANSFORM`), and one of them is
    // the divisor of zero that the script wrote: that one comes before the
    // check of a parameter that carries a substitution.
    if name.eq_ignore_ascii_case("Transform")
        && let Some(refusal) = the_refusal_of_the_transform(parameters)
    {
        return Some(refusal);
    }
    // The divisor of zero of the `EnvDiv` is the same check, and the
    // divisor that the percent sign and the space force to be an expression
    // is checked the same way (`script.cpp`, the handling of `ACT_DIV`).
    if name.eq_ignore_ascii_case("EnvDiv")
        && let Some(refusal) = the_division_by_zero(parameters)
    {
        return Some(refusal);
    }
    // Measured on the binary of v1.1.37.02: the parameter that carries a
    // substitution is not checked at the load -- its value is not known
    // until the run: the `DetectHiddenWindows %mode%` is accepted.
    if parameters
        .iter()
        .any(|text| the_percent_sign_that_opens(text).is_some())
    {
        return None;
    }
    // The command whose complaint is a message of its own comes first.
    if let Some(rule) = MESSAGES
        .iter()
        .find(|rule| rule.name.eq_ignore_ascii_case(name))
    {
        return (rule.message)(parameters);
    }
    // The command whose parameter names a sub-command comes next: the
    // sub-command that the v1 does not know is refused, and the one that it
    // knows has rules of its own.
    if let Some(refusal) = crate::v1::the_refusal_of_a_sub_command(name, parameters) {
        return Some(refusal);
    }
    let rule = RULES
        .iter()
        .find(|rule| rule.name.eq_ignore_ascii_case(name))?;
    let texts = rule.the_texts(parameters);
    let place = (rule.check)(&texts)?;
    // Measured on the binary of v1.1.37.02: the text that the refusal names
    // is the text of the parameter with its escapes read -- the
    // `FileAppend, a, *, x`y` names "xy", and with a `#EscapeChar \` the
    // `FileAppend, a, *, x\y` names "xy" too, `x\\y` names "x\y" and `x\%y`
    // names "x%y".
    let text = the_escapes_of_the_v1(the_text_at(&texts, place));
    Some(format!(
        "Parameter #{} invalid.\n     Specifically: {text}",
        place + 1
    ))
}

/// The refusal of the first parameter of a command of the v1 that may not be
/// blank.
///
/// Measured on the binary of v1.1.37.02: the first parameter of the
/// `FileSetAttrib` -- the attributes -- may not be blank. The
/// `FileSetAttrib, , C:\a.txt` is refused when the script loads, with
/// "\"FileSetAttrib\" requires that parameter #1 be non-blank." and the text
/// of the command with the comma that ends the parameter: the
/// `filesetattrib, , x` names "filesetattrib,", the
/// `FileSetAttrib , , x` names "FileSetAttrib ," and the line that is
/// indented names the command without the spaces that come before it. The
/// command that has no parameter at all is refused by the arity, and the
/// parameter that carries a substitution is not checked at the load -- the
/// `FileSetAttrib, % "", C:\a.txt` runs. The tree ran every one of them.
pub(crate) fn the_refusal_of_a_parameter_that_may_not_be_blank(
    name: &str,
    parameters: &[String],
    the_text_of_the_command: &str,
) -> Option<String> {
    if !name.eq_ignore_ascii_case("FileSetAttrib") || parameters.is_empty() {
        return None;
    }
    if parameters
        .iter()
        .any(|text| the_percent_sign_that_opens(text).is_some())
    {
        return None;
    }
    if !the_text_at(parameters, 0).trim().is_empty() {
        return None;
    }
    Some(format!(
        "\"FileSetAttrib\" requires that parameter #1 be non-blank.\n     Specifically: {the_text_of_the_command}"
    ))
}

/// The rule of a command of the v1 that checks a parameter.
struct Rule {
    /// The name of the command, as the table of the v1 spells it.
    name: &'static str,
    /// The check of the parameters: the answer is the place of the
    /// parameter that the v1 does not want.
    check: fn(&[String]) -> Option<usize>,
}

impl Rule {
    /// The texts of the parameters that the command reads.
    ///
    /// The parser has already given the last parameter of the command the
    /// text that is left of the line: the `AutoTrim, On,extra` names
    /// "On,extra" and not "On, extra". The text of each one of them is the
    /// text that the script wrote, without the spaces that surround it.
    fn the_texts(&self, parameters: &[String]) -> Vec<String> {
        parameters
            .iter()
            .map(|parameter| parameter.trim().to_string())
            .collect()
    }
}

/// The commands of the v1 that check a parameter, and the check of each.
const RULES: &[Rule] = &[
    Rule {
        name: "AutoTrim",
        check: the_switch,
    },
    Rule {
        name: "DetectHiddenText",
        check: the_switch,
    },
    Rule {
        name: "DetectHiddenWindows",
        check: the_switch,
    },
    Rule {
        name: "SetStoreCapsLockMode",
        check: the_switch,
    },
    Rule {
        name: "SetCapsLockState",
        check: the_state_of_a_lock,
    },
    Rule {
        name: "SetNumLockState",
        check: the_state_of_a_lock,
    },
    Rule {
        name: "SetScrollLockState",
        check: the_state_of_a_lock,
    },
    Rule {
        name: "StringCaseSense",
        check: the_case_sense,
    },
    Rule {
        name: "SetTitleMatchMode",
        check: the_title_match_mode,
    },
    Rule {
        name: "SendMode",
        check: the_send_mode,
    },
    Rule {
        name: "SetRegView",
        check: the_reg_view,
    },
    Rule {
        name: "FileEncoding",
        check: the_encoding,
    },
    Rule {
        name: "FileAppend",
        check: the_encoding_of_the_append,
    },
    Rule {
        name: "SetBatchLines",
        check: the_batch_lines,
    },
    Rule {
        name: "SetFormat",
        check: the_format,
    },
    Rule {
        name: "Transform",
        check: the_transform,
    },
    Rule {
        name: "StringGetPos",
        check: the_occurrence,
    },
    Rule {
        name: "FileGetTime",
        check: the_time_of_a_file,
    },
    Rule {
        name: "FileGetSize",
        check: the_size_of_a_file,
    },
    Rule {
        name: "FileSetAttrib",
        check: the_attributes_of_a_file,
    },
    Rule {
        name: "EnvAdd",
        check: the_units_of_the_time,
    },
    Rule {
        name: "EnvSub",
        check: the_unit_and_the_date_of_the_subtraction,
    },
    Rule {
        name: "FileMoveDir",
        check: the_way_of_the_move_of_a_directory,
    },
    Rule {
        name: "GroupActivate",
        check: the_mode_of_a_group,
    },
    Rule {
        name: "Thread",
        check: the_priority_of_the_thread,
    },
    Rule {
        name: "GroupClose",
        check: the_mode_of_the_close_of_a_group,
    },
    Rule {
        name: "GroupDeactivate",
        check: the_mode_of_a_group,
    },
    Rule {
        name: "IfMsgBox",
        check: the_button_of_a_message_box,
    },
    Rule {
        name: "KeyHistory",
        check: the_command_without_a_parameter,
    },
    Rule {
        name: "StringMid",
        check: the_letter_of_the_string_mid,
    },
    Rule {
        name: "MouseClickDrag",
        check: the_button_of_the_mouse,
    },
    Rule {
        name: "MouseMove",
        check: the_speed_and_the_fourth_parameter_of_the_mouse_move,
    },
    Rule {
        name: "GetKeyState",
        check: the_name_of_a_key,
    },
    Rule {
        name: "KeyWait",
        check: the_name_of_a_key_in_the_first_parameter,
    },
    Rule {
        name: "SendLevel",
        check: the_send_level_of_the_v1,
    },
];

/// The commands of the v1 whose complaint is a message of its own.
///
/// Measured on the binary of v1.1.37.02: the division by zero
/// of the `EnvDiv` is refused when the script loads, and the complaint of
/// the v1 is "Divide by zero" with the text of the divisor.
struct Message {
    /// The name of the command, as the table of the v1 spells it.
    name: &'static str,
    /// The complaint of the command: the answer is the message, and `None`
    /// means that the command lets the script run.
    message: fn(&[String]) -> Option<String>,
}

/// The commands of the v1 that refuse with a message of their own.
const MESSAGES: &[Message] = &[
    Message {
        name: "ImageSearch",
        message: the_place_of_the_image,
    },
    Message {
        // Measured on the binary of v1.1.37.02: the `PixelSearch` checks
        // the third through the seventh parameters when the script loads, and
        // the complaint of the v1 is "Parameters 3 through 7 must not be
        // blank.".
        name: "PixelSearch",
        message: the_place_of_the_image,
    },
    Message {
        name: "WinWait",
        message: the_window_of_the_win_wait,
    },
    Message {
        name: "WinActivateBottom",
        message: the_window_of_the_win_activate_bottom,
    },
];

/// The place of the image of the `ImageSearch` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// through the seventh parameters may not be blank -- the third is the
/// place of the search and the seventh is the picture -- and the complaint
/// of the v1 names the whole range: "Parameters 3 through 7 must not be
/// blank.".
fn the_place_of_the_image(parameters: &[String]) -> Option<String> {
    for place in 2..7 {
        if the_text_at(parameters, place).trim().is_empty() {
            return Some("Parameters 3 through 7 must not be blank.".to_string());
        }
    }
    None
}

/// The window of the `WinWait` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `WinWait` wants at least one of its window parameters -- the title, the
/// text, the exclude title and the exclude text -- and the complaint of
/// the v1 is "Requires at least one of its window parameters.". The
/// timeout, which is the third parameter, is not one of them.
fn the_window_of_the_win_wait(parameters: &[String]) -> Option<String> {
    the_refusal_of_the_window(parameters, &[0, 1, 3, 4])
}

/// The window of the `WinActivateBottom` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `WinActivateBottom` wants at least one of its window parameters -- the
/// title, the text, the exclude title and the exclude text -- and the
/// complaint of the v1 is "Requires at least one of its window
/// parameters.".
fn the_window_of_the_win_activate_bottom(parameters: &[String]) -> Option<String> {
    the_refusal_of_the_window(parameters, &[0, 1, 2, 3])
}

/// The refusal of a command that wants at least one of its window
/// parameters.
fn the_refusal_of_the_window(parameters: &[String], places: &[usize]) -> Option<String> {
    for place in places {
        if !the_text_at(parameters, *place).trim().is_empty() {
            return None;
        }
    }
    Some("Requires at least one of its window parameters.".to_string())
}

/// The divisor of the `EnvDiv` of the v1 is not a zero.
///
/// Measured on the binary of v1.1.37.02 and read in the source of it
/// (`script.cpp`, the handling of `ACT_DIV`): the division by zero is refused
/// when the script loads, and only the divisor that is a literal -- a pure
/// number, or blank, with the percent sign and the space of a forced
/// expression left out -- is a zero at the load. The divisor that is an
/// expression -- the "0abc", the "1-1" and the quoted "0" -- is not known at
/// the load, and the variable is blank when the script runs.
fn the_division_by_zero(parameters: &[String]) -> Option<String> {
    let text = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 1))?;
    if crate::v1::the_double_at_the_start_of_a_text(&text) != 0.0 {
        return None;
    }
    if text.is_empty() {
        return Some("Divide by zero".to_string());
    }
    Some(format!(
        "Divide by zero\n     Specifically: {}",
        the_escapes_of_the_v1(&text)
    ))
}

/// The refusal of the percent sign of a parameter of a command.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the escape
/// of the v1 makes the character that follows it a literal: the percent sign
/// that the escape carries does not open the name of a variable, and the
/// complaint of the v1 names the text that the escape made.
///
/// The v1 checks the percent sign of every parameter of its commands: the
/// `FileAppend, a%b, *` is refused when the script loads.
pub(crate) fn the_refusal_of_the_percent_sign_of_a_parameter(text: &str) -> Option<String> {
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // percent sign and a space in front of a parameter force it to be an
    // expression, and the percent sign of it does not open the name of a
    // variable.
    if the_text_is_an_expression_of_the_v1(text) {
        return None;
    }
    let expanded = the_escapes_of_the_v1(text);
    let mut rest = text;
    while let Some(at) = the_percent_sign_that_opens(rest) {
        let after = &rest[at + 1..];
        // Measured on the binary of v1.1.37.02: while the v1 looks for the
        // percent sign that closes the name, the percent sign that an escape
        // carries is refused with a complaint of its own -- the `FileAppend,
        // a%b`%c, *` is refused with "Invalid `%." and the whole parameter
        // with its escapes read. An escape that carries another character is
        // a part of the name: the `FileAppend, a%b`,c%, *` is refused with
        // the name "b,c".
        if the_escape_carries_a_percent_sign_before_the_end(after) {
            return Some(format!("Invalid `%.\n     Specifically: {expanded}"));
        }
        let Some(end) = the_percent_sign_that_opens(after) else {
            return Some(format!(
                "This parameter contains a variable name missing its ending percent sign.\n     Specifically: {expanded}"
            ));
        };
        if end == 0 {
            return Some(format!(
                "Empty variable reference (%%).\n     Specifically: {expanded}"
            ));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02:
        // the name between the percent signs is the name of a variable, and
        // a name that is not one is refused: the `FileAppend, %f()%, *` is
        // refused with "The following variable name contains an illegal
        // character: "f()"".
        let name = the_escapes_of_the_v1(&after[..end]);
        // Measured on the binary of v1.1.37.02: the name between the percent
        // signs may not be longer than 253 characters, and the refusal names
        // the whole parameter -- the `FileAppend, a%<254>%b, *` is refused
        // with "Variable name too long." and `a%<254>%b`.
        if crate::parser::the_refusal_of_the_length_of_a_name(&name).is_some() {
            return Some(format!(
                "Variable name too long.\n     Specifically: {expanded}"
            ));
        }
        if !is_the_name_of_a_variable(&name) {
            return Some(the_refusal_of_the_name_that_carries_an_illegal_character(
                &name,
            ));
        }
        rest = &after[end + 1..];
    }
    None
}

/// Whether an escape carries a percent sign before the percent sign that
/// closes the name.
///
/// Measured on the binary of v1.1.37.02: the v1 reads the name from the
/// percent sign that opens it to the first percent sign that comes after it,
/// and the percent sign that an escape carries is not one that closes it: it
/// is refused with "Invalid `%.".
fn the_escape_carries_a_percent_sign_before_the_end(text: &str) -> bool {
    let mut index = 0;
    while index < text.len() {
        let Some(character) = text[index..].chars().next() else {
            break;
        };
        if character == '`' {
            let next = text[index + 1..].chars().next();
            if next == Some('%') {
                return true;
            }
            index += 1;
            if let Some(next) = next {
                index += next.len_utf8();
            }
            continue;
        }
        if character == '%' {
            return false;
        }
        index += character.len_utf8();
    }
    false
}

/// Whether the text of a parameter of the v1 is an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// percent sign and a space in front of a parameter force it to be an
/// expression: the `FileAppend, % "hello", *` writes "hello", and the
/// `FileAppend, % n, *` writes the number of the variable.
pub(crate) fn the_text_is_an_expression_of_the_v1(text: &str) -> bool {
    let text = text.trim_start();
    let Some(rest) = text.strip_prefix('%') else {
        return false;
    };
    rest.starts_with(' ') || rest.starts_with('\t')
}

/// The refusal of the percent sign of an expression of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// opens the name of a variable with the percent sign, and the name that is
/// not closed is refused with "This parameter contains a variable name
/// missing its ending percent sign." and the name that is empty is refused
/// with "Empty variable reference (%%).". The text that is named is the run
/// of the name -- the characters of the name and the percent signs that are
/// glued to them -- and not the rest of the line.
pub(crate) fn the_refusal_of_the_percent_sign_of_an_expression(
    run: &str,
    empty: bool,
) -> Option<String> {
    if empty {
        return Some(format!(
            "Empty variable reference (%%).\n     Specifically: {run}"
        ));
    }
    Some(format!(
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: {run}"
    ))
}

/// The refusal of the point of the operand of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that the script builds may not carry a point: the `x := a.b%c` is refused
/// with "Ambiguous or invalid use of \".\"". The text that is named is the
/// operand from its first point to its end.
pub(crate) fn the_refusal_of_the_point_of_an_operand(text: &str) -> Option<String> {
    Some(format!(
        "Ambiguous or invalid use of \".\"\n     Specifically: {text}"
    ))
}

/// The refusal of the text that is the name of a member of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// a member may not be a text: the `x := a."b"` is refused with "This
/// character is not allowed here." and the rest of the line, from the quote.
pub(crate) fn the_refusal_of_the_text_of_a_member(text: &str) -> Option<String> {
    Some(format!(
        "This character is not allowed here.\n     Specifically: {text}"
    ))
}

/// The complaint of the v1 about the name of a variable that carries an illegal character.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and read in the source of the v1
/// (`var.cpp`): the complaint is two lines and the name comes between double quotes --
/// the `Sleep, a`b` is refused with the name "a<backspace>" and the `Sleep, a"b` with
/// the name `a"b` --, the escapes of the name being applied before it is looked at, and
/// the name is cut at three hundred characters.
pub(crate) fn the_refusal_of_the_name_that_carries_an_illegal_character(name: &str) -> String {
    let cut: String = name.chars().take(300).collect();
    format!("The following variable name contains an illegal character:\n\"{cut}\"")
}

/// The refusal of the name of a variable of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of a variable
/// may not carry a character that is not a letter, a digit or the underscore
/// -- the "a b" is refused, and the complaint of the v1 is "The following
/// variable name contains an illegal character." with the name after it. The
/// percent sign opens the name of another variable: the one that is not
/// closed is refused with "This parameter contains a variable name missing
/// its ending percent sign.", and the one that is empty is refused with
/// "Empty variable reference (%%).". The name that carries a percent sign
/// is an expression, and the v1 does not check it here.
pub(crate) fn the_refusal_of_the_name_of_a_variable(text: &str) -> Option<String> {
    if let Some(refusal) = the_refusal_of_the_percent_sign_of_a_parameter(text) {
        return Some(refusal);
    }
    // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
    // percent sign that opens the name of a variable is a literal when the
    // escape of the v1 carries it, and the name that carries it is not a
    // legal name of a variable: the `StringLen, out, a`%b` is refused with
    // "The following variable name contains an illegal character:" and the
    // name "a%b".
    //
    // The percent sign that is not carried by the escape opens the name of
    // another variable, and the text is not the name of one: the
    // `StringLen, out, a%b%` is a script that loads.
    if the_percent_sign_that_opens(text).is_some() {
        return None;
    }
    let expanded = the_escapes_of_the_v1(text);
    // Measured on the binary of v1.1.37.02: the length of the name is checked
    // before the letters of it -- the `StringLen, <254>, text` is refused
    // with "Variable name too long." and the name.
    if crate::parser::the_refusal_of_the_length_of_a_name(&expanded).is_some() {
        return Some(format!(
            "Variable name too long.\n     Specifically: {expanded}"
        ));
    }
    if is_the_name_of_a_variable(&expanded) {
        return None;
    }
    Some(the_refusal_of_the_name_that_carries_an_illegal_character(
        &expanded,
    ))
}

/// The refusal of the name that the percent signs of a parameter that is read
/// as an expression hold.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the parameter of a command
/// that wants a number is read as an expression when the script loads, and the
/// parameter that begins with the percent sign and a space is one too. The name
/// that the percent signs of it hold is checked the way the name of an
/// expression is: the `Sleep, %a`b%`, the `Sleep, a%a`b%`, the `Sleep, 1 %a`b%`
/// and the `FileAppend, % %a`b%, *` are refused with "The following variable
/// name contains an illegal character:" and the name between quotes.
///
/// The name that a space or a tab ends is not closed, and the refusal of it is
/// the one of the percent sign that is missing: the `Sleep, %a b%` is refused
/// with "This parameter contains a variable name missing its ending percent
/// sign." and not with this one. The name that is empty and the name that an
/// escaped percent sign holds are not this refusal either: the `Sleep, %%` is
/// refused with "Empty variable reference (%%)." and the `Sleep, %a`%b%` with
/// "Invalid `%.".
///
/// The point is not a letter of the name of a parameter that wants a number --
/// the `Sleep, %a.b%` is refused with the name "a.b" --, and it is one when the
/// percent sign and the space force the expression of a parameter that does not
/// want a number: the `FileAppend, % %a.b%, *` is refused with "Ambiguous or
/// invalid use of "."." and not with this one.
pub(crate) fn the_refusal_of_the_name_that_the_percent_signs_hold(
    text: &str,
    the_point_is_a_letter_of_a_name: bool,
) -> Option<String> {
    // The percent sign and the space in front of a parameter force it to be an
    // expression: the names that are read are the ones that come after them.
    let (forced, text) = match text.strip_prefix('%') {
        Some(rest) if rest.starts_with(char::is_whitespace) => (true, rest.trim_start()),
        _ => (false, text),
    };
    let mut rest = text;
    let mut in_quotes = false;
    while !rest.is_empty() {
        let at = if forced {
            let mut found = None;
            let bytes = rest.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    if in_quotes && i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    in_quotes = !in_quotes;
                    i += 1;
                    continue;
                }
                if !in_quotes && bytes[i] == b'%' {
                    // Check backtick-escaped % (`%) via the_percent_sign_that_opens rule
                    let escapes_before = rest[..i].chars().rev().take_while(|&c| c == '`').count();
                    if escapes_before % 2 == 0 {
                        found = Some(i);
                        break;
                    }
                }
                i += 1;
            }
            match found {
                Some(idx) => idx,
                None => break,
            }
        } else {
            match the_percent_sign_that_opens(rest) {
                Some(idx) => idx,
                None => break,
            }
        };
        let after = &rest[at + 1..];
        let mut index = 0;
        let mut end = None;
        let mut holds_a_percent_sign = false;
        while index < after.len() {
            let Some(character) = after[index..].chars().next() else {
                break;
            };
            if character == '`' {
                let next = after[index + 1..].chars().next();
                if next == Some('%') {
                    holds_a_percent_sign = true;
                }
                index += 1;
                if let Some(next) = next {
                    index += next.len_utf8();
                }
                continue;
            }
            if character == '%' {
                end = Some(index);
                break;
            }
            // The name that a space or a tab ends is not closed.
            if character.is_whitespace() {
                break;
            }
            index += character.len_utf8();
        }
        // The name that is not closed is the refusal of the percent sign.
        let end = end?;
        if end == 0 || holds_a_percent_sign {
            return None;
        }
        let name = the_escapes_of_the_v1(&after[..end]);
        // Measured on the binary of v1.1.37.02: the name that the percent
        // signs hold may not be longer than 253 characters.
        if crate::parser::the_refusal_of_the_length_of_a_name(&name).is_some() {
            return Some(format!(
                "Variable name too long.\n     Specifically: {}",
                the_escapes_of_the_v1(text)
            ));
        }
        if !is_the_name_of_a_variable_of_a_parameter_that_wants_a_number(
            &name,
            the_point_is_a_letter_of_a_name,
        ) {
            return Some(the_refusal_of_the_name_that_carries_an_illegal_character(
                &name,
            ));
        }
        rest = &after[end + 1..];
    }
    None
}

/// Whether the text is the name of a variable that a parameter that is read as
/// an expression holds.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name that an escape
/// makes a space or a tab of is a legal name in a parameter that wants a
/// number -- the `Sleep, %a`sb%` is a script that loads -- and the name that
/// carries the null is one too: the `Sleep, %a`0b%` is a script that loads. The
/// name that carries a point is not one: the `Sleep, %a.b%` is refused with the
/// name "a.b", and the point is a letter of the name when the percent sign and
/// the space force the expression of a parameter that does not want a number.
fn is_the_name_of_a_variable_of_a_parameter_that_wants_a_number(
    text: &str,
    the_point_is_a_letter_of_a_name: bool,
) -> bool {
    !text.is_empty()
        && text.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '#' | '$' | '@' | '?' | ' ' | '\t' | '\0')
                || character >= '\u{80}'
                || (the_point_is_a_letter_of_a_name && character == '.')
        })
}

/// The place of the percent sign that opens the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the escape
/// of the v1 makes the character that follows it a literal, and the percent
/// sign that it carries does not open the name of a variable.
fn the_percent_sign_that_opens(text: &str) -> Option<usize> {
    let mut index = 0;
    while index < text.len() {
        let character = text[index..].chars().next()?;
        if character == '`' {
            index += 1;
            if let Some(next) = text[index..].chars().next() {
                index += next.len_utf8();
            }
            continue;
        }
        if character == '%' {
            return Some(index);
        }
        index += character.len_utf8();
    }
    None
}

/// The text that the escape of the v1 makes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the escape
/// of the v1 is the backtick, and the character that follows it is what it
/// stands for: the `a`b` is the text "`a<backspace>`".
pub(crate) fn the_escapes_of_the_v1(text: &str) -> String {
    let dialect = crate::dialect::v1();
    let mut result = String::with_capacity(text.len());
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '`' {
            // Measured on the binary of v1.1.37.02: the escape that ends a
            // text is dropped -- the refusal of the `FileAppend, a, *, x``
            // names the "x" and not the "x`".
            if let Some(next) = characters.next() {
                result.push(dialect.the_escape_of_the_dialect(next));
            }
            continue;
        }
        result.push(character);
    }
    result
}

/// Whether the text is the name of a variable of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// is made of letters, of digits, of the underscore and of the "#", the "$"
/// and the "@", and the number may begin it.
pub(crate) fn is_the_name_of_a_variable(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '#' | '$' | '@' | '?')
                || character >= '\u{80}'
        })
}

/// Whether the text is the name of a variable that the script writes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// a variable may carry a point: the `0.0 := 5` writes the variable "0.0",
/// and the v1 does not refuse it. The name of a substitution may not: the
/// `%0.0%` is refused with "The following variable name contains an illegal
/// character: \"0.0\"".
pub(crate) fn is_the_name_of_a_variable_that_may_carry_a_point(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '_' | '#' | '$' | '@' | '?' | '.')
                || character >= '\u{80}'
        })
}

/// The button of a message box of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the button is one of
/// the "Yes", the "No", the "OK", the "Cancel", the "Abort", the "Ignore",
/// the "Retry", the "Continue", the "TryAgain" or the "Timeout", and the
/// case of the word does not matter. The number is not a button.
fn the_button_of_a_message_box(texts: &[String]) -> Option<usize> {
    let raw = the_text_at(texts, 0).trim();
    let text = raw
        .trim_end_matches('{')
        .trim_end()
        .trim_end_matches(',')
        .trim();
    if matches!(
        text.to_lowercase().as_str(),
        "yes"
            | "no"
            | "ok"
            | "cancel"
            | "abort"
            | "ignore"
            | "retry"
            | "continue"
            | "tryagain"
            | "timeout"
    ) {
        return None;
    }
    Some(0)
}

/// The button of the mouse of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the first
/// parameter of the `MouseClickDrag` is the button of the mouse -- the
/// "Left", the "Right" or the "Middle" -- and the letter that names it is
/// the one that the v1 takes: the "L", the "R" and the "M". The case of the
/// word does not matter. The number is not a button.
fn the_send_level_of_the_v1(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 0).trim();
    if text.is_empty() {
        return None;
    }
    match text.parse::<i64>() {
        Ok(level) if (0..=100).contains(&level) => None,
        _ => Some(0),
    }
}

fn the_button_of_the_mouse(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 0).trim();
    if matches!(
        text.to_lowercase().as_str(),
        "l" | "r" | "m" | "left" | "right" | "middle" | "x1" | "x2"
    ) {
        return None;
    }
    Some(0)
}

/// The letter of the `StringMid` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the fifth parameter is
/// the letter "L", and the case of it does not matter. The letter that is
/// not the "L" is refused.
fn the_letter_of_the_string_mid(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 4).trim();
    if text.is_empty() || text.eq_ignore_ascii_case("L") {
        return None;
    }
    Some(4)
}

/// The mode of a group of windows of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the second parameter is
/// the letter "R", and the case of it does not matter. The mode that is not
/// there is the oldest window of the group.
fn the_mode_of_a_group(texts: &[String]) -> Option<usize> {
    // The mode may be left out, and the text that is there has to be the
    // "R" -- the "R" is the mode that restores the windows.
    //
    // Measured on the binary of v1.1.37.02: the
    // `GroupActivate, a, ""` is refused at the load with "Parameter #2
    // invalid.", and the `GroupActivate, a` is not.
    if texts.len() < 2 {
        return None;
    }
    let text = the_text_at(texts, 1).trim();
    if text.eq_ignore_ascii_case("R") {
        return None;
    }
    Some(1)
}

/// The first parameter of the `Thread` of the v1.
///
/// Measured on the binary of v1.1.37.02: the first parameter
/// is a sub-command -- the "Interrupt", the "Priority" or the "NoTimers",
/// without regard to the case -- or an expression written with the percent
/// signs. A literal that is neither is refused: the `Thread, 5` is refused
/// at the load with "Parameter #1 invalid.", and the `Thread, %5%` is not.
fn the_priority_of_the_thread(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 0);
    // The sub-commands of the Thread are accepted as they are written,
    // without regard to the case: the Interrupt, the Priority and the
    // NoTimers. Measured on the binary of v1.1.37.02.
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("interrupt")
        || trimmed.eq_ignore_ascii_case("priority")
        || trimmed.eq_ignore_ascii_case("notimers")
    {
        return None;
    }
    let Some(start) = the_percent_sign_that_opens(text) else {
        return Some(0);
    };
    // The name of the variable that the percent signs open has to be the
    // name of a variable: the `Thread, %-1%` is refused by the v1 with
    // "The following variable name contains an illegal character".
    let rest = &text[start + 1..];
    let Some(end) = rest.find('%') else {
        return Some(0);
    };
    if !is_the_name_of_a_variable(&rest[..end]) {
        return Some(0);
    }
    None
}

/// The mode of the `GroupClose` of the v1.
///
/// Measured on the binary of v1.1.37.02: the second
/// parameter of the `GroupClose` is the mode of the group, and it is the
/// "R" -- the mode that restores the windows -- or the "A". The mode may
/// be left out, and the text that is there and is empty is refused.
fn the_mode_of_the_close_of_a_group(texts: &[String]) -> Option<usize> {
    if texts.len() < 2 {
        return None;
    }
    let text = the_text_at(texts, 1).trim();
    if text.eq_ignore_ascii_case("R") || text.eq_ignore_ascii_case("A") {
        return None;
    }
    Some(1)
}

/// The way of the move of a directory of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third parameter is
/// the number zero, one or two, or the letter "R", and the case of the
/// letter does not matter. The number that is not one of them is refused,
/// and so is the letter that is not the "R".
fn the_way_of_the_move_of_a_directory(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 2).trim();
    if text.is_empty() || matches!(text, "0" | "1" | "2") || text.eq_ignore_ascii_case("r") {
        return None;
    }
    Some(2)
}

/// The command of the v1 that takes no parameter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `KeyHistory` takes
/// no parameter, and the one that is there is refused.
fn the_command_without_a_parameter(texts: &[String]) -> Option<usize> {
    if texts.is_empty() {
        return None;
    }
    Some(0)
}

/// The text of the parameter at this place, or the empty text.
fn the_text_at(texts: &[String], place: usize) -> &str {
    texts.get(place).map(String::as_str).unwrap_or("")
}

/// The speed of the move of the mouse of the v1 and its fourth parameter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// parameter of the `MouseMove` is the speed of the move, and it may not be
/// negative: the "-1" is refused with "Parameter #3 invalid." and the text
/// that was written. The text that is not a number is the speed of nothing,
/// and it is not refused: the "abc" is let through.
///
/// The `MouseMove` of the v1 takes three parameters, and the fourth one is
/// refused when it is not blank: the "1" is refused with "Parameter #4
/// invalid." and the text that was written.
fn the_speed_and_the_fourth_parameter_of_the_mouse_move(texts: &[String]) -> Option<usize> {
    if let Some(place) = the_speed_of_the_move_of_the_mouse(texts) {
        return Some(place);
    }
    the_fourth_parameter_of_the_mouse_move(texts)
}

/// The speed of the move of the mouse of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the speed
/// may not be negative, and the text that is not a number is the speed of
/// nothing.
fn the_speed_of_the_move_of_the_mouse(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 2).trim();
    if text.is_empty() {
        return None;
    }
    let number = crate::v1::the_number_at_the_start_of_a_text(text);
    let negative = match number {
        Some(Value::Int(number)) => number < 0,
        Some(Value::Float(number)) => number < 0.0,
        _ => false,
    };
    if !negative {
        return None;
    }
    Some(2)
}

/// The fourth parameter of the `MouseMove` of the v1.
///
/// Measured on the binary of v1.1.37.02: the fourth parameter is the "R"
/// of the relative move, and the case of the letter does not matter; the
/// text that is not the "R" is refused when it is not blank.
fn the_fourth_parameter_of_the_mouse_move(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 3).trim();
    if text.is_empty() || text.eq_ignore_ascii_case("r") || text.contains('%') {
        return None;
    }
    Some(3)
}

/// The name of the key, in the second parameter of the `GetKeyState`.
///
/// Measured on the binary of v1.1.37.02: the name of the key
/// is checked when the script loads, and the complaint of the v1 is the one
/// of a parameter: "Parameter #2 invalid." with the text that the script
/// wrote. The name is one of the keys of the v1, a single character, or the
/// spelling of a virtual key or of a scan code.
///
/// The text of a substitution is not checked: the name of the key that
/// comes out of it is not known at the load.
fn the_name_of_a_key(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 1);
    if text.contains('%') {
        return None;
    }
    if super::keys::is_the_name_of_a_key(text) {
        return None;
    }
    Some(1)
}

/// The name of the key, in the first parameter of the `KeyWait`.
///
/// Measured on the binary of v1.1.37.02: the name of the key of the
/// `KeyWait` is checked when the script loads, and the complaint of the
/// v1 is the one of a parameter: "Parameter #1 invalid." with the text
/// that the script wrote.
///
/// The text of a substitution is not checked: the name of the key that
/// comes out of it is not known at the load.
fn the_name_of_a_key_in_the_first_parameter(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 0);
    if text.contains('%') {
        return None;
    }
    if super::keys::is_the_name_of_a_key(text) {
        return None;
    }
    Some(0)
}

/// The switch of the v1: "On", "Off" and the numbers one and zero.
///
/// Measured on the binary of v1.1.37.02: the case of the
/// words does not matter, and the numbers one and zero are the two
/// switches. The word that is not one of them is refused: the "true" is
/// not a switch of the v1.
fn the_switch(texts: &[String]) -> Option<usize> {
    if the_switch_of_the_v1(the_text_at(texts, 0)).is_some() {
        return None;
    }
    Some(0)
}

/// The state of a lock key of the keyboard, as the commands of the v1 want
/// it.
///
/// Measured on the binary of v1.1.37.02 (source/script.h:1819,
/// `ConvertOnOffAlways`): the v1 takes the words "On" and "Off" -- and the
/// numbers one and zero -- and the words "AlwaysOn" and "AlwaysOff", and
/// the word that is not one of them is refused with the words of the v1.
/// The blank is not a refusal: the v1 does nothing with it.
fn the_state_of_a_lock(texts: &[String]) -> Option<usize> {
    match the_text_at(texts, 0).trim().to_lowercase().as_str() {
        "" | "on" | "1" | "off" | "0" | "alwayson" | "alwaysoff" => None,
        _ => Some(0),
    }
}

/// The switch of the v1: the sense that the text names.
///
/// Measured on the binary of v1.1.37.02: the case of the
/// words does not matter, and the numbers one and zero are the two
/// switches. The word that is not one of them is refused: the "true" is
/// not a switch of the v1.
pub(crate) fn the_switch_of_the_v1(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "on" | "1" => Some(true),
        "off" | "0" => Some(false),
        _ => None,
    }
}

/// The sense of the case of the v1: the sense that the text names.
///
/// Measured on the binary of v1.1.37.02: the case of the
/// words does not matter, and the numbers one and zero are the two
/// switches.
fn the_case_sense(texts: &[String]) -> Option<usize> {
    if the_case_sense_of_the_v1(the_text_at(texts, 0)).is_some() {
        return None;
    }
    Some(0)
}

/// The sense of the case of the v1: the sense that the text names.
pub(crate) fn the_case_sense_of_the_v1(text: &str) -> Option<CaseSense> {
    match text.trim().to_lowercase().as_str() {
        "on" | "1" => Some(CaseSense::On),
        "off" | "0" => Some(CaseSense::Off),
        "locale" => Some(CaseSense::Locale),
        _ => None,
    }
}

/// The mode of the matching of the titles of the v1.
///
/// Measured on the binary of v1.1.37.02: the mode is the
/// number one, two or three, or the word "RegEx", and the words "Fast" and
/// "Slow" are the speed of the matching. The zero and the four are not
/// modes.
fn the_title_match_mode(texts: &[String]) -> Option<usize> {
    match the_text_at(texts, 0).trim().to_lowercase().as_str() {
        "1" | "2" | "3" | "regex" | "fast" | "slow" => None,
        _ => Some(0),
    }
}

/// The method of the sending of the v1.
///
/// Measured on the binary of v1.1.37.02: the method is
/// "Event", "Input", "Play" or "InputThenPlay", and the case of the word
/// does not matter.
fn the_send_mode(texts: &[String]) -> Option<usize> {
    match the_text_at(texts, 0).trim().to_lowercase().as_str() {
        "event" | "input" | "play" | "inputthenplay" => None,
        _ => Some(0),
    }
}

/// The view of the registry of the v1.
///
/// Measured on the binary of v1.1.37.02: the view is the
/// number thirty-two, the number sixty-four or the word "Default", and the
/// case of the word does not matter.
fn the_reg_view(texts: &[String]) -> Option<usize> {
    match the_text_at(texts, 0).trim().to_lowercase().as_str() {
        "32" | "64" | "default" => None,
        _ => Some(0),
    }
}

/// The encoding of the files of the v1.
///
/// Measured on the binary of v1.1.37.02: the encoding is
/// "UTF-8", "UTF-8-RAW", "UTF-16" or "UTF-16-RAW", or a code page -- the
/// "CP0" is the code page of the machine. The text that is empty is the
/// encoding that is there, and the words "ANSI" and "OEM" are not
/// encodings of the v1.
fn the_encoding(texts: &[String]) -> Option<usize> {
    the_encoding_at(texts, 0)
}

/// The encoding of the files of the v1, at this place of the parameters.
///
/// The `FileAppend` of the v1 carries the encoding of the file in its third
/// parameter, and not the options of v2: the `FileAppend, text, *, extra` is
/// refused with "Parameter #3 invalid." and the text "extra".
fn the_encoding_at(texts: &[String], place: usize) -> Option<usize> {
    let text = the_text_at(texts, place).trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    match text.as_str() {
        "utf-8" | "utf-8-raw" | "utf-16" | "utf-16-raw" => None,
        // The name of a code page is the "CP" and a number, and the case of
        // the letters does not matter.
        _ if crate::settings::is_a_code_page(&text.to_uppercase()) => None,
        _ => Some(place),
    }
}

/// The encoding of the file that the v1 appends to.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// parameter of the `FileAppend` is the encoding of the file, and the
/// encoding is checked when the script loads: the `FileAppend, text, *,
/// extra` is refused with "Parameter #3 invalid." and the text "extra".
fn the_encoding_of_the_append(texts: &[String]) -> Option<usize> {
    if texts.len() < 3 {
        return None;
    }
    the_encoding_at(texts, 2)
}

/// The number of the lines of the v1: a whole number, and the hex is one.
///
/// Measured on the binary of v1.1.37.02: the number is a
/// whole number of base ten -- the "007" is seven -- or a hex -- the
/// "0x10" is sixteen. The "20.5" and the "1e2" are not numbers.
fn the_batch_lines(texts: &[String]) -> Option<usize> {
    if is_a_whole_number_of_the_lines(the_text_at(texts, 0)) {
        return None;
    }
    Some(0)
}

/// Whether the text is the parameter of the `SetBatchLines` of the v1.
///
/// Read in the source of v1.1.37.02 (`script.cpp`, the validation of
/// `ACT_SETBATCHLINES`): the text that carries the "ms" anywhere is
/// accepted, and the other text is a whole number of the v1 -- the sign and
/// the hex are allowed, and the point and the exponent are not.
pub(crate) fn is_a_whole_number_of_the_lines(text: &str) -> bool {
    let text = text.trim();
    if text.to_ascii_lowercase().contains("ms") {
        return true;
    }
    crate::v1::the_text_is_a_whole_number_of_the_v1(text)
}

/// The format of the numbers of the v1.
///
/// Measured on the binary of v1.1.37.02: the type of the
/// number is "Integer", "IntegerFast", "Float" or "FloatFast", and the
/// text that begins with one of them is the same one -- the "IntegerX" is
/// the "Integer". The format of the whole numbers is "D", "H" or "h", and
/// the text that begins with one of them is the same one -- the "H2" is
/// the "H". The format of the floats is "<width>.<decimals>" with an
/// optional "e" for the scientific notation.
fn the_format(texts: &[String]) -> Option<usize> {
    match the_kind_of_a_number(the_text_at(texts, 0)) {
        Some(TheKindOfANumber::Integer) => {
            if the_format_of_the_whole_numbers(the_text_at(texts, 1)).is_some() {
                return None;
            }
            Some(1)
        }
        Some(TheKindOfANumber::Float) => {
            if the_format_of_the_floats(the_text_at(texts, 1)).is_some() {
                return None;
            }
            Some(1)
        }
        None => Some(0),
    }
}

/// The kind of the number whose format the `SetFormat` sets.
pub(crate) enum TheKindOfANumber {
    /// The whole numbers: "Integer" and "IntegerFast".
    Integer,
    /// The floats: "Float" and "FloatFast".
    Float,
}

/// The kind of the number that the text names.
pub(crate) fn the_kind_of_a_number(text: &str) -> Option<TheKindOfANumber> {
    let text = text.trim().to_lowercase();
    if text.starts_with("integer") {
        return Some(TheKindOfANumber::Integer);
    }
    if text.starts_with("float") {
        return Some(TheKindOfANumber::Float);
    }
    None
}

/// The format of the whole numbers of the v1.
///
/// Measured on the binary of v1.1.37.02: the "D" is the base
/// ten, the "H" is the base sixteen with the prefix and the upper case
/// digits, and the "h" is the same with the lower case ones.
pub(crate) fn the_format_of_the_whole_numbers(text: &str) -> Option<IntegerFormat> {
    match text.trim().chars().next() {
        Some('D') | Some('d') => Some(IntegerFormat::Decimal),
        Some('H') => Some(IntegerFormat::Hexadecimal),
        Some('h') => Some(IntegerFormat::HexadecimalLower),
        _ => None,
    }
}

/// The format of the floats of the v1, when the text is one.
///
/// Measured on the binary of v1.1.37.02: the format is
/// "<width>.<decimals>", and the width may be in zero ("06.2") or in minus
/// ("-6.2") for the padding, and the "e" at the end asks for the scientific
/// notation.
pub(crate) fn the_format_of_the_floats(text: &str) -> Option<FloatFormat> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (body, scientific) = match text.strip_suffix('e') {
        Some(body) => (body, true),
        None => match text.strip_suffix('E') {
            Some(body) => (body, true),
            None => (text, false),
        },
    };
    let (width, decimals) = body.split_once('.').unwrap_or((body, "0"));
    let (left, width) = match width.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, width),
    };
    // Measured on the binary of v1.1.37.02: the width "0" is
    // the width zero, and the zeroes that pad the text are a zero in front
    // of a width that has more digits ("06.2").
    let (zeroes, width) = match width.strip_prefix('0') {
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, width),
    };
    let width: u32 = if width.is_empty() && body.contains('.') {
        0
    } else {
        width.parse().ok()?
    };
    // Read in the source of v1.1.37.02 (`script.cpp`, ACT_SETFORMAT): the
    // decimals are read with ATOI64, so the digits at their start are the
    // number and the rest of the text is left out (the "0.6f" has six).
    let decimals: u32 = decimals.bytes().take_while(|byte| byte.is_ascii_digit()).fold(
        0u32,
        |number, byte| {
            number
                .saturating_mul(10)
                .saturating_add(u32::from(byte - b'0'))
        },
    );
    Some(FloatFormat {
        width,
        zeroes,
        left,
        decimals,
        scientific,
        upper: text.ends_with('E'),
    })
}

/// The name of the format of the floats that the `A_FormatFloat` says.
///
/// Read in the source of v1.1.37.02 (`script.cpp`, `ACT_SETFORMAT` and
/// `script2.cpp`, `BIV_FormatFloat`): the name is the text that was
/// written, with the point added when it has none, and the letter "f" taken
/// off the end when that is the last character.
pub(crate) fn the_name_of_the_format_of_the_floats(text: &str) -> String {
    let mut name = text.to_string();
    if !name.contains('.') {
        name.push('.');
    }
    if name.ends_with('f') {
        name.pop();
    }
    name
}

/// The text of a parameter of the `Transform` of the v1, without the
/// percent sign and the space that force an expression.
fn the_text_of_the_transform_argument(text: &str) -> &str {
    let trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix('%')
        && (rest.starts_with(' ') || rest.starts_with('\t'))
    {
        return rest.trim_start();
    }
    trimmed
}

/// The text of a parameter that wants a number in the `Transform` of the
/// v1, when the argument is a literal and not an expression or a
/// substitution (`ArgHasDeref` is false).
///
/// Read in the source of v1.1.37.02 (`script.cpp`): the argument that is
/// not an expression and carries no dereference is a pure numeric literal
/// -- the one that the v1 turns from an expression back into a text -- or
/// blank.
fn the_whole_literal_argument_of_the_v1(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix('%') {
        if rest.starts_with(' ') || rest.starts_with('\t') {
            rest.trim_start()
        } else {
            return None;
        }
    } else {
        trimmed
    };
    if the_percent_sign_that_opens(stripped).is_some() {
        return None;
    }
    if stripped.is_empty() || crate::v1::the_number_of_a_text(stripped).is_some() {
        Some(stripped.to_string())
    } else {
        None
    }
}

/// The text of a parameter that is a text in the `Transform` of the v1,
/// when it carries no dereference.
fn the_text_argument_of_the_transform(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if the_percent_sign_that_opens(trimmed).is_some() {
        return None;
    }
    Some(trimmed.to_string())
}

/// Whether the text is a whole number of the `Transform` of the v1:
/// `IsPureNumeric(text, true, false)`.
fn the_text_is_a_whole_number(text: &str) -> bool {
    matches!(
        crate::v1::the_number_of_a_text(text),
        Some(crate::runtime::Value::Int(_))
    )
}

/// Whether the text is a number of the `Transform` of the v1:
/// `IsPureNumeric(text, true, false, true)`.
fn the_text_is_a_number(text: &str) -> bool {
    crate::v1::the_number_of_a_text(text).is_some()
}

/// Whether the text is a positive number of the `Transform` of the v1:
/// `IsPureNumeric(text, false, false, true)`.
fn the_text_is_a_positive_number(text: &str) -> bool {
    !text.trim_start_matches([' ', '\t']).starts_with('-') && the_text_is_a_number(text)
}

/// Whether the text is a positive whole number of the `Transform` of the
/// v1: `IsPureNumeric(text, false, false)`.
fn the_text_is_a_positive_whole_number(text: &str) -> bool {
    !text.trim_start_matches([' ', '\t']).starts_with('-') && the_text_is_a_whole_number(text)
}

/// The refusal of a parameter of the `Transform` of the v1 at the load.
///
/// Read in the source of v1.1.37.02 (`script.cpp`, the handling of
/// `ACT_TRANSFORM`): the sub-command that is written chooses the checks of
/// the third and of the fourth parameter. The `Asc`, the `Deref` and the
/// `Html` take their text as it is, and the other sub-commands take the
/// third and the fourth parameter as numbers; the literal that is not a
/// number of the kind that the sub-command wants is refused with the
/// message of the parameter. The `Transform` whose sub-command is a
/// variable is not checked.
fn the_refusal_of_the_transform(parameters: &[String]) -> Option<String> {
    let subcommand = the_text_at(parameters, 1).trim();
    if subcommand.is_empty() || the_percent_sign_that_opens(subcommand).is_some() {
        return None;
    }
    let sub = subcommand.to_ascii_lowercase();
    if !is_a_sub_command_of_the_transform(&sub) {
        return Some(format!(
            "Parameter #2 invalid.\n     Specifically: {}",
            the_escapes_of_the_v1(subcommand)
        ));
    }
    let the_message = |message: &str, text: &str| {
        if text.is_empty() {
            // Measured on the binary of v1.1.37.02: the message of a
            // parameter that is blank has no line of the text.
            Some(message.to_string())
        } else {
            Some(format!(
                "{}\n     Specifically: {}",
                message,
                the_escapes_of_the_v1(text)
            ))
        }
    };
    let third = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 2));
    if let Some(text) = third.as_deref() {
        let the_whole = matches!(
            sub.as_str(),
            "chr"
                | "bitnot"
                | "bitshiftleft"
                | "bitshiftright"
                | "bitand"
                | "bitor"
                | "bitxor"
        );
        let the_number = matches!(
            sub.as_str(),
            "mod"
                | "exp"
                | "round"
                | "ceil"
                | "floor"
                | "abs"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
        );
        if the_whole && !the_text_is_a_whole_number(text) {
            return the_message("Parameter #3 must be an integer in this case.", text);
        }
        if the_number && !the_text_is_a_number(text) {
            return the_message("Parameter #3 must be a number in this case.", text);
        }
        if matches!(sub.as_str(), "pow" | "sqrt" | "log" | "ln")
            && !the_text_is_a_positive_number(text)
        {
            return the_message(
                "Parameter #3 must be a positive integer in this case.",
                text,
            );
        }
    }
    let fourth_text = the_text_of_the_transform_argument(the_text_at(parameters, 3));
    match sub.as_str() {
        "asc" | "chr" | "deref" | "exp" | "sqrt" | "log" | "ln" | "ceil" | "floor" | "abs"
        | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "bitnot" => {
            if !fourth_text.is_empty() {
                return the_message("Parameter #4 must be blank in this case.", fourth_text);
            }
        }
        "bitand" | "bitor" | "bitxor" => {
            if let Some(text) = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 3))
                && !the_text_is_a_whole_number(&text)
            {
                return the_message("Parameter #4 must be an integer in this case.", &text);
            }
        }
        "bitshiftleft" | "bitshiftright" => {
            if let Some(text) = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 3))
                && !the_text_is_a_positive_whole_number(&text)
            {
                return the_message(
                    "Parameter #4 must be a positive integer in this case.",
                    &text,
                );
            }
        }
        "round" => {
            if !fourth_text.is_empty()
                && let Some(text) = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 3))
                && !the_text_is_a_whole_number(&text)
            {
                return the_message(
                    "Parameter #4 must be blank or an integer in this case.",
                    &text,
                );
            }
        }
        "html" => {
            if !fourth_text.is_empty()
                && let Some(text) = the_text_argument_of_the_transform(the_text_at(parameters, 3))
                && !the_text_is_a_whole_number(&text)
            {
                return the_message(
                    "Parameter #4 must be blank or an integer in this case.",
                    &text,
                );
            }
        }
        "mod" | "pow" => {
            if let Some(text) = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 3))
                && !the_text_is_a_number(&text)
            {
                return the_message("Parameter #4 must be a number in this case.", &text);
            }
        }
        _ => {}
    }
    match sub.as_str() {
        "chr" => {
            if let Some(text) = third
                && (!the_text_is_a_positive_whole_number(&text)
                    || crate::v1::the_whole_number_at_the_start_of_a_text(&text).unwrap_or(0)
                        > 255)
            {
                return the_message("Parameter #3 invalid.", &text);
            }
        }
        "mod" => {
            if let Some(text) = the_whole_literal_argument_of_the_v1(the_text_at(parameters, 3))
                && crate::v1::the_double_at_the_start_of_a_text(&text) == 0.0
            {
                return the_message("Divide by zero", &text);
            }
        }
        _ => {}
    }
    None
}

/// The sub-command of the `Transform` of the v1.
///
/// Measured on the binary of v1.1.37.02: the sub-command
/// that the v1 does not know is refused with "Parameter #2 invalid.", and
/// the case of the word does not matter.
fn the_transform(texts: &[String]) -> Option<usize> {
    if is_a_sub_command_of_the_transform(the_text_at(texts, 1)) {
        return None;
    }
    Some(1)
}

/// Whether the text is a sub-command of the `Transform` that the v1 knows.
pub(crate) fn is_a_sub_command_of_the_transform(text: &str) -> bool {
    matches!(
        text.trim().to_lowercase().as_str(),
        "asc"
            | "chr"
            | "mod"
            | "exp"
            | "sqrt"
            | "log"
            | "ln"
            | "round"
            | "ceil"
            | "floor"
            | "abs"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "pow"
            | "bitnot"
            | "bitand"
            | "bitor"
            | "bitxor"
            | "bitshiftleft"
            | "bitshiftright"
            | "deref"
            | "html"
    )
}

/// The occurrence of the `StringGetPos` of the v1.
///
/// Measured on the binary of v1.1.37.02: the occurrence is
/// the letter "L" or "R" and the number of the one that the caller wants,
/// and the number that is alone is the first from the right. The zero is
/// not an occurrence.
fn the_occurrence(texts: &[String]) -> Option<usize> {
    if is_an_occurrence(the_text_at(texts, 3)) {
        return None;
    }
    Some(3)
}

/// Whether the text is the occurrence that the `StringGetPos` wants.
pub(crate) fn is_an_occurrence(text: &str) -> bool {
    let text = text.trim();
    let Some(first) = text.chars().next() else {
        // The occurrence that is not there is the first from the left.
        return true;
    };
    matches!(first, 'L' | 'l' | 'R' | 'r' | '1')
}

/// The time of a file that the v1 asks for.
///
/// Measured on the binary of v1.1.37.02: the time is the one
/// of the modification -- the "M" and the "m" -- or the one of the access --
/// the "a". The creation and the last access of the documentation are not
/// times that this build knows.
fn the_time_of_a_file(texts: &[String]) -> Option<usize> {
    // Measured on the binary of v1.1.37.02: the time is
    // optional, and the command is refused when it is there and it is not
    // one of the three: the modification, the access and the creation. The
    // last access of the documentation is not a time that this build knows.
    if texts.len() < 3 {
        return None;
    }
    match the_text_at(texts, 2).trim().to_lowercase().as_str() {
        "m" | "a" | "c" => None,
        _ => Some(2),
    }
}

/// The size of a file that the v1 asks for.
///
/// Measured on the binary of v1.1.37.02: the size is the one
/// of the kilobytes -- the "K" -- or the one of the megabytes -- the "M".
/// The gigabytes are a unit that the v1 does not have.
///
/// Measured on the binary of v1.1.37.02: the bytes are a unit
/// of the v1 too -- the "B" -- and the unit that is not there is the bytes.
fn the_size_of_a_file(texts: &[String]) -> Option<usize> {
    // Measured on the binary of v1.1.37.02: the unit is
    // optional, and the command is refused when it is there and it is not
    // one of the two.
    if texts.len() < 3 {
        return None;
    }
    match the_text_at(texts, 2).trim().to_lowercase().as_str() {
        "b" | "k" | "m" => None,
        _ => Some(2),
    }
}

/// The attributes of a file that the v1 sets.
///
/// Measured on the binary of v1.1.37.02: the attributes are
/// the letters of the ones that the v1 knows -- the "R" of the read-only,
/// the "A" of the archive, the "H" of the hidden, the "S" of the system,
/// the "N" of the normal, the "T" of the temporary and the "O" of the
/// offline -- and the signs that come before them. The sparse and the
/// encrypted are not attributes that the v1 knows.
fn the_units_of_the_time(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 2);
    if text.trim().is_empty() {
        return None;
    }
    if is_a_unit_of_the_time(text) {
        return None;
    }
    Some(2)
}

/// The unit of the time and the date of the subtraction of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// parameter of the `EnvSub` is the unit of the time, and the second is the
/// date that the time comes from. The v1 checks the unit first, and the date
/// after it.
fn the_unit_and_the_date_of_the_subtraction(texts: &[String]) -> Option<usize> {
    if let Some(place) = the_units_of_the_time(texts) {
        return Some(place);
    }
    the_date_of_the_subtraction(texts)
}

/// The date of the subtraction of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and read in the source
/// of it (`script.cpp`, the validation of `ACT_SUB` with a third parameter):
/// the date of the `EnvSub` is the second parameter, and the v1 checks it
/// when the script loads. The text that is a pure number is a date of the
/// v1, and it is refused when it is not one: the "3", the "20201301", the
/// "-1" and the "1.5e2" are refused with "Parameter #2 invalid." and the
/// text that was written. The text that is not a pure number is read as a
/// name or an expression, and the v1 lets it through: the "1e2" without a
/// point, the "abc" and the "1+1" are let through, and the date that is not
/// one then leaves the variable empty.
fn the_date_of_the_subtraction(texts: &[String]) -> Option<usize> {
    // The command with two parameters is the arithmetic of a number.
    if texts.len() < 3 {
        return None;
    }
    let text = the_text_at(texts, 1);
    if crate::v1::the_date_of_the_v1(text).is_some() {
        return None;
    }
    if !crate::v1::the_text_is_a_pure_number_of_the_v1(text) {
        return None;
    }
    Some(1)
}

/// Whether the text is a unit of the time of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: it is the first
/// letter of the text that tells -- the "Seconds", the "Sec", the "SX" and
/// the "S, extra" are all the seconds -- and the unit that is not one of
/// them is refused: the "Furlongs" is not a unit of the v1, and the "4" is
/// not one either.
fn is_a_unit_of_the_time(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    match text.chars().next() {
        Some(letter) => matches!(letter, 's' | 'm' | 'h' | 'd'),
        None => false,
    }
}

/// The attributes of a file of the v1.
///
/// Measured on the binary of v1.1.37.02: every character of the
/// attributes is one of the "+", the "-", the "^", the "R", the "A", the
/// "S", the "H", the "N", the "O" or the "T", and the case of the letter
/// does not matter. The character that is not one of them is refused.
fn the_attributes_of_a_file(texts: &[String]) -> Option<usize> {
    let text = the_text_at(texts, 0).trim();
    let wanted = text.chars().all(|character| {
        matches!(
            character,
            '+' | '-' | '^'
                | 'R'
                | 'r'
                | 'A'
                | 'a'
                | 'H'
                | 'h'
                | 'S'
                | 's'
                | 'N'
                | 'n'
                | 'T'
                | 't'
                | 'O'
                | 'o'
        )
    });
    if wanted {
        return None;
    }
    Some(0)
}
