//! The dialogs: the questions the script asks the user.
//!
//! v2 has three of them: an input box, a file selection and a folder
//! selection. The runtime reads the options of each one, because the
//! options are the dialect's, and the desktop asks the question,
//! because the window is the machine's.
//!
//! Measured on the binary of v2.0.19.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU8, Ordering};

use crate::desktop::{FileAnswer, FileOptions, InputOptions};
use crate::runtime::{Object, Runtime, RuntimeError, RuntimeFailure, TypeName, Value, put};
use crate::runtime::SharedCell;

// -- the dialogs that answer themselves ---------------------------------------

/// The host said nothing about the dialogs.
const THE_FLAG_WAS_NOT_SET: u8 = 0;
/// The host asked for the dialogs to answer themselves.
const THE_DIALOGS_ANSWER: u8 = 1;
/// The host asked for the dialogs to wait for a person.
const THE_DIALOGS_WAIT: u8 = 2;

/// What the host said about the dialogs.
///
/// The three states are the whole of it: the host may say nothing, and then
/// the process decides. A host that puts the flag back the way it was needs
/// the state and not the answer: the answer of a host that said nothing is
/// the force of the process, and putting that back would turn the answer of
/// "not said" into an answer of "wait".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheDialogs {
    /// The host said nothing: the process decides.
    Unsaid,
    /// The host asked for the dialogs to answer themselves.
    Answer,
    /// The host asked for the dialogs to wait for a person.
    Wait,
}

/// Whether the dialogs of the machine answer themselves.
///
/// The flag is for the hosts that run a script with nobody in front of the
/// machine: the MCP server and the instruments of the tree. The dialog
/// answers by itself -- the box of a message presses the button it would
/// have focused, the box of a text answers the text of the default -- and
/// the text of a message box still goes to the report, so the run says what
/// the box said and no window waits for a click.
///
/// WHY an atomic and not the environment: the environment of a process is
/// read by every thread of it, and a run of a script has threads of its
/// own. The flag is one bit that the host sets and the host clears.
///
/// WHY the runtime reads it and not the backend of the machine: the
/// desktop is the machine's, and there is one desktop per host -- the box
/// of a Windows, the box of a Mac, the box of the lab. The runtime is the
/// one every one of them is under, so one flag reaches all of them.
///
/// WHY three states and not two: the host may say nothing about the
/// dialogs, and then the process is the one that decides. The host that
/// says something is stronger, because the host is the one that asks for
/// one run.
///
/// The flag is the answer of the host for one run, and it is stronger than
/// the force of the process: the variable of the environment
/// (`AHK_MSGBOX_OK`) is the force of the process, and it is what the
/// `--auto-ok` of the runner sets.
static THE_DIALOGS_ANSWER_THEMSELVES: AtomicU8 = AtomicU8::new(THE_FLAG_WAS_NOT_SET);

/// What the host said about the dialogs.
pub fn the_state_of_the_dialogs() -> TheDialogs {
    match THE_DIALOGS_ANSWER_THEMSELVES.load(Ordering::Relaxed) {
        THE_DIALOGS_ANSWER => TheDialogs::Answer,
        THE_DIALOGS_WAIT => TheDialogs::Wait,
        _ => TheDialogs::Unsaid,
    }
}

/// Say what the dialogs do.
pub fn set_the_state_of_the_dialogs(state: TheDialogs) {
    THE_DIALOGS_ANSWER_THEMSELVES.store(
        match state {
            TheDialogs::Answer => THE_DIALOGS_ANSWER,
            TheDialogs::Wait => THE_DIALOGS_WAIT,
            TheDialogs::Unsaid => THE_FLAG_WAS_NOT_SET,
        },
        Ordering::Relaxed,
    );
}

/// Whether the dialogs of the machine answer themselves.
///
/// The answer of the host wins, and the force of the process is the answer
/// when the host said nothing.
pub fn the_dialogs_answer_themselves() -> bool {
    match the_state_of_the_dialogs() {
        TheDialogs::Answer => true,
        TheDialogs::Wait => false,
        // The host said nothing: the process may still force the dialogs,
        // and the force of the process is the variable of the environment
        // that the `--auto-ok` of the runner sets.
        TheDialogs::Unsaid => the_process_forces_the_dialogs(),
    }
}

/// Make the dialogs of the machine answer themselves, or not.
///
/// The host sets it before a run and clears it after, and the runtime
/// reads it when a box would open: the box answers by itself and the
/// desktop of the machine is never asked.
///
/// WHY this and not the state: the state is the whole of it, and this is
/// the answer of a host that wants to say one thing and put it back. A
/// host that puts the flag back the way it was uses
/// [`set_the_state_of_the_dialogs`] with the state of
/// [`the_state_of_the_dialogs`], and the state of "not said" survives the
/// round trip.
pub fn set_the_dialogs_answer_themselves(answer: bool) {
    set_the_state_of_the_dialogs(if answer {
        TheDialogs::Answer
    } else {
        TheDialogs::Wait
    });
}

/// Whether the process forces the dialogs to answer themselves.
///
/// The force is the variable of the environment that the `--auto-ok` of the
/// runner sets: it is the force of the process, and every run of it is
/// under it. The answer of the host is stronger than it, because the host
/// is the one that asks for one run.
#[cfg(feature = "std")]
fn the_process_forces_the_dialogs() -> bool {
    std::env::var_os("AHK_MSGBOX_OK").is_some()
}

// -- headless / memory-only GUI rendering --------------------------------------

/// Whether GUIs and ToolTips should be suppressed on screen and kept in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheGuiRender {
    /// Follow process environment (`AHK_HEADLESS_GUI`).
    Unsaid,
    /// Keep all GUI/ToolTip state in memory without showing windows on screen.
    MemoryOnly,
    /// Render GUI/ToolTip windows normally.
    Render,
}

const THE_GUI_UNSAID: u8 = 0;
const THE_GUI_MEMORY_ONLY: u8 = 1;
const THE_GUI_RENDER: u8 = 2;

static THE_GUI_RENDER_STATE: AtomicU8 = AtomicU8::new(THE_GUI_UNSAID);

pub fn the_state_of_gui_render() -> TheGuiRender {
    match THE_GUI_RENDER_STATE.load(Ordering::Relaxed) {
        THE_GUI_MEMORY_ONLY => TheGuiRender::MemoryOnly,
        THE_GUI_RENDER => TheGuiRender::Render,
        _ => TheGuiRender::Unsaid,
    }
}

pub fn set_the_state_of_gui_render(state: TheGuiRender) {
    THE_GUI_RENDER_STATE.store(
        match state {
            TheGuiRender::Unsaid => THE_GUI_UNSAID,
            TheGuiRender::MemoryOnly => THE_GUI_MEMORY_ONLY,
            TheGuiRender::Render => THE_GUI_RENDER,
        },
        Ordering::Relaxed,
    );
}

pub fn set_the_gui_is_headless(headless: bool) {
    set_the_state_of_gui_render(if headless {
        TheGuiRender::MemoryOnly
    } else {
        TheGuiRender::Render
    });
}

#[cfg(feature = "std")]
fn the_process_forces_headless_gui() -> bool {
    let Some(val) = std::env::var_os("AHK_HEADLESS_GUI") else {
        return false;
    };
    let s = val.to_string_lossy();
    let trimmed = s.trim();
    !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
}

#[cfg(not(feature = "std"))]
fn the_process_forces_headless_gui() -> bool {
    false
}

/// Returns `true` when GUI windows/ToolTips should stay purely in memory and
/// skip Win32 `ShowWindow`/`SWP_SHOWWINDOW` rendering.
pub fn the_gui_is_headless() -> bool {
    match the_state_of_gui_render() {
        TheGuiRender::MemoryOnly => true,
        TheGuiRender::Render => false,
        TheGuiRender::Unsaid => the_process_forces_headless_gui(),
    }
}

/// Whether the process forces the dialogs to answer themselves.
///
/// A program with no standard library has no environment: the answer of
/// the host is the only force there is.
#[cfg(not(feature = "std"))]
fn the_process_forces_the_dialogs() -> bool {
    false
}


/// `InputBox`: ask the user for a text.
///
/// The answer of v2 is an object: the text the user typed is in its
/// `Value` and the way the dialog was closed is in its `Result`, which
/// is "OK", "Cancel" or "Timeout".
///
/// Measured on the binary of v2.0.19: the answer is an
/// object of the class `Object`, and the timeout of the options closes
/// the dialog with the result "Timeout".
pub fn input_box(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let prompt = text_of(values, 0);
    let title = text_of(values, 1);
    let options = text_of(values, 2);
    let default = text_of(values, 3);
    let options = the_options_of_the_input_box(&options, line)?;
    // The host that runs a script with nobody in front of the machine asks
    // for the dialogs to answer themselves: the box answers the text of the
    // default and the result "OK", the way it answers when the person
    // presses OK without typing.
    if the_dialogs_answer_themselves() {
        return Ok(the_answer_of_the_input_box(&default, "OK"));
    }
    let answer = rt
        .desktop()
        .input_box(&prompt, &title, &options, &default)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(the_answer_of_the_input_box(&answer.value, &answer.result))
}

/// The answer of an input box: the text the user typed, and the way the
/// dialog was closed.
fn the_answer_of_the_input_box(value: &str, result: &str) -> Value {
    let mut properties = BTreeMap::new();
    put(&mut properties, "value", Value::Text(value.into()));
    put(&mut properties, "result", Value::Text(result.into()));
    Value::Object(SharedCell::new(Object {
        class: "object".to_string(),
        properties,
    }))
}

/// `FileSelect`: ask the user for a file, or for a folder.
///
/// The answer of v2 is the path of what the user chose, and it is an
/// array of paths when the user may choose more than one.
///
/// Measured on the binary of v2.0.19: the options are
/// one letter -- "D", "M" or "S" -- with a number after it, or a
/// number alone, and the filter is not there when the user chooses a
/// folder.
pub fn file_select(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let options = text_of(values, 0);
    let root = text_of(values, 1);
    let title = text_of(values, 2);
    let filter = text_of(values, 3);
    let options = the_options_of_the_file_select(&options, line)?;
    // The filter of v2 is not there when the user chooses a folder.
    if options.directory && !filter.is_empty() {
        return Err(RuntimeError {
            message: crate::runtime::invalid_parameter(4, "FileSelect"),
            line,
        });
    }
    // The host that runs a script with nobody in front of the machine asks
    // for the dialogs to answer themselves: the person chose no file, and
    // the answer of v2 is the empty text.
    if the_dialogs_answer_themselves() {
        return Ok(Value::Text("".into()));
    }
    let answer = rt
        .desktop()
        .file_select(&options, &root, &title, &filter)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(match answer {
        FileAnswer::One(path) => Value::Text(path.into()),
        FileAnswer::Many(paths) => {
            // The answer of v2 is an array of the paths, and an array is
            // a class of the runtime.
            let paths: Vec<Value> = paths.into_iter().map(Value::text).collect();
            match crate::classes::array::construct(&paths, rt, line) {
                Ok(array) => array,
                Err(RuntimeFailure::Error(error)) => return Err(error),
                Err(RuntimeFailure::Detailed(error, _)) => return Err(error),
                Err(_) => {
                    return Err(RuntimeError {
                        message: "the array of the files cannot be made.".to_string(),
                        line,
                    });
                }
            }
        }
    })
}

/// `DirSelect`: ask the user for a folder.
///
/// The answer of v2 is the path of the folder, and it is the empty text
/// when the user closes the dialog without choosing one.
///
/// Measured on the binary of v2.0.19: the options are a
/// number, and a text that is not a number is refused.
pub fn dir_select(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let starting = text_of(values, 0);
    let prompt = text_of(values, 2);
    // The options of v2 are a number, and the tree says so the way v2
    // says it.
    let options = values.get(1).cloned().unwrap_or(Value::Int(1));
    let options = options.to_number_strict().map_err(|_| RuntimeError {
        message: crate::runtime::requires(2, "DirSelect", TypeName::Number, &options),
        line,
    })? as i64;
    // The host that runs a script with nobody in front of the machine asks
    // for the dialogs to answer themselves: the person chose no folder, and
    // the answer of v2 is the empty text.
    if the_dialogs_answer_themselves() {
        return Ok(Value::Text("".into()));
    }
    let folder = rt
        .desktop()
        .dir_select(&starting, options, &prompt)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Text(folder.into()))
}

// -- the options ----------------------------------------------------------------

/// The options of an input box, read the way v2 reads them.
///
/// The options are a list of tokens, separated by spaces or tabs. A
/// token is a letter and, for most of them, a number: "x0", "y0",
/// "w200", "h100", "T10" and "Password". The letter may be written in
/// any case, and the number may be left out.
///
/// An option that v2 does not know is refused with the words of v2:
/// "Invalid option.".
///
/// Measured on the binary of v2.0.19.
pub(crate) fn the_options_of_the_input_box(
    options: &str,
    line: u32,
) -> Result<InputOptions, RuntimeError> {
    match the_options_of_the_input_box_read(options) {
        Ok(read) => Ok(read),
        Err(_) => Err(invalid_option(line)),
    }
}

/// The options of an input box, and the token that v2 does not know.
///
/// The token comes back with the failure, because v2 carries it in the
/// `Extra` of the failure.
fn the_options_of_the_input_box_read(options: &str) -> Result<InputOptions, String> {
    let mut read = InputOptions::default();
    for token in options.split([' ', '\t']).filter(|token| !token.is_empty()) {
        let mut letters = token.chars();
        let letter = letters.next().unwrap_or_default().to_ascii_lowercase();
        let rest = letters.as_str();
        match letter {
            'x' => read.x = the_place_of_an_option(rest, token)?,
            'y' => read.y = the_place_of_an_option(rest, token)?,
            'w' => read.width = the_size_of_an_option(rest, token)?,
            'h' => read.height = the_size_of_an_option(rest, token)?,
            't' => read.timeout = the_timeout_of_an_option(rest, token)?,
            'p' => {
                // The password is the one option that is a word, and the
                // mask of v2 is the character that follows it.
                if !rest.to_ascii_lowercase().starts_with("assword") {
                    return Err(token.to_string());
                }
                read.password = true;
            }
            _ => return Err(token.to_string()),
        }
    }
    Ok(read)
}

/// The option of an input box that v2 does not know.
///
/// v2 carries the option in the `Extra` of the failure, and the tree
/// reads it there too.
pub(crate) fn the_option_that_failed(options: &str) -> Option<String> {
    the_options_of_the_input_box_read(options).err()
}

/// The place of the window: a number that may be negative.
fn the_place_of_an_option(rest: &str, token: &str) -> Result<Option<i64>, String> {
    match the_number_of_an_option(rest) {
        Ok(Some(number)) => Ok(Some(number as i64)),
        Ok(None) => Ok(None),
        Err(()) => Err(token.to_string()),
    }
}

/// The size of the window: a number that may not be negative.
fn the_size_of_an_option(rest: &str, token: &str) -> Result<Option<i64>, String> {
    match the_number_of_an_option(rest) {
        Ok(Some(number)) if number >= 0.0 => Ok(Some(number as i64)),
        Ok(Some(_)) => Err(token.to_string()),
        Ok(None) => Ok(None),
        Err(()) => Err(token.to_string()),
    }
}

/// The seconds the window waits for the user.
fn the_timeout_of_an_option(rest: &str, token: &str) -> Result<Option<f64>, String> {
    match the_number_of_an_option(rest) {
        Ok(Some(number)) => Ok(Some(number)),
        Ok(None) => Ok(None),
        Err(()) => Err(token.to_string()),
    }
}

/// The number that follows a letter of the options.
///
/// The number may be left out, and then the option says nothing.
fn the_number_of_an_option(rest: &str) -> Result<Option<f64>, ()> {
    if rest.is_empty() {
        return Ok(None);
    }
    rest.parse::<f64>().map(Some).map_err(|_| ())
}

/// The options of a file selection, read the way v2 reads them.
///
/// The options are one letter -- "D", "M" or "S" -- with a number
/// after it, or a number alone. An option that v2 does not know is
/// refused with the words of v2: "Parameter #1 of FileSelect is
/// invalid.".
///
/// Measured on the binary of v2.0.19.
fn the_options_of_the_file_select(options: &str, line: u32) -> Result<FileOptions, RuntimeError> {
    let mut read = FileOptions::default();
    let trimmed = options.trim();
    if trimmed.is_empty() {
        return Ok(read);
    }
    let mut letters = trimmed.chars();
    let first = letters.next().unwrap_or_default();
    let rest = letters.as_str();
    // A number alone is the sum of the flags of the options.
    if first.is_ascii_digit() || first == '-' {
        read.flags = trimmed
            .parse::<i64>()
            .map_err(|_| invalid_file_option(line))?;
        return Ok(read);
    }
    let flags = if rest.is_empty() {
        0
    } else {
        rest.parse::<i64>().map_err(|_| invalid_file_option(line))?
    };
    match first.to_ascii_lowercase() {
        'd' => read.directory = true,
        'm' => read.multiple = true,
        's' => read.save = true,
        _ => return Err(invalid_file_option(line)),
    }
    read.flags = flags;
    Ok(read)
}

/// V1 `FileSelectFile` helper: accepts v1 option combinations (`M`/`S` + flags,
/// no `D`), returns `(output_text_with_newlines_for_multi, cancelled_or_empty)`.
pub(crate) fn file_select_for_v1(
    rt: &mut Runtime<'_>,
    options: &str,
    root: &str,
    title: &str,
    filter: &str,
    line: u32,
) -> Result<(String, bool), RuntimeError> {
    let mut parsed = FileOptions::default();
    let trimmed = options.trim();
    if !trimmed.is_empty() {
        let mut digits = String::new();
        for ch in trimmed.chars() {
            match ch.to_ascii_lowercase() {
                'm' => parsed.multiple = true,
                's' => parsed.save = true,
                '0'..='9' | '-' | '+' => digits.push(ch),
                c if c.is_ascii_whitespace() => {}
                _ => return Err(invalid_file_option(line)),
            }
        }
        if !digits.is_empty() {
            parsed.flags = digits.parse::<i64>().map_err(|_| invalid_file_option(line))?;
        }
    }
    if the_dialogs_answer_themselves() {
        return Ok((String::new(), true));
    }
    let answer = rt
        .desktop()
        .file_select(&parsed, root, title, filter)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(match answer {
        FileAnswer::One(path) => {
            let empty = path.is_empty();
            (path, empty)
        }
        FileAnswer::Many(paths) => {
            let joined = paths.join("\n");
            let empty = joined.is_empty();
            (joined, empty)
        }
    })
}

/// The refusal of an option of an input box that v2 does not know.
///
/// The option that was not known is in the `Extra` of the failure, and
/// the runtime reads it there.
fn invalid_option(line: u32) -> RuntimeError {
    RuntimeError {
        message: "Invalid option.".to_string(),
        line,
    }
}

/// The refusal of an option of a file selection that v2 does not know.
fn invalid_file_option(line: u32) -> RuntimeError {
    RuntimeError {
        message: crate::runtime::invalid_parameter(1, "FileSelect"),
        line,
    }
}

// -- the helpers ----------------------------------------------------------------

/// The text of the argument at this place, or the empty string.
fn text_of(values: &[Value], index: usize) -> String {
    values
        .get(index)
        .map(|value| value.to_text())
        .unwrap_or_default()
}

/// `TrayTip`: tell the user something, without asking anything back.
///
/// v2 has three parameters: the text, the title, and the options that carry
/// the icon and the duration. The text and the title are the two lines of the
/// notification, and the options are the desktop's business, because the icon
/// of a notification is the icon of the session the user is in.
///
/// The name is a Windows one -- a balloon in the notification area -- and the
/// thing it does is not: a notification of the desktop reaches the same user
/// with the same words, which is why `notify-send` is the answer of the box.
pub fn tray_tip(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = text_of(values, 0);
    let title = text_of(values, 1);
    rt.desktop()
        .notify(&title, &text)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    // The answer of the `TrayTip` of v2 is nothing the script reads.
    Ok(Value::Text("".into()))
}
