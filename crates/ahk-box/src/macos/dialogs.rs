//! The dialogs of a Mac, and its notifications.
//!
//! The dialogs of macOS are the ones of the system, and the system asks for
//! them with AppleScript: `osascript` runs the script of the dialog and
//! writes the answer on its output. The tree shells out to it, the way it
//! shells out to `zenity` on the box and to `notify-send` for the
//! notification.
//!
//! This half is the execution and no text. [`super::tools`] writes the
//! scripts and reads the answers; this half gives the scripts to the tool
//! and maps its answer to the result of the dialog. What is here and what
//! is not:
//!
//! * the box of a text is the `display dialog` of the system;
//! * the box of a message is the `display dialog` as well, and it answers
//!   the name of the button that was pressed;
//! * the picker of a file and the picker of a folder are the `choose file`
//!   and the `choose folder`;
//! * the notification is the `display notification`;
//! * the picker of the save mode is the `choose file name`: it answers with
//!   the place that was named, and the script asks for the POSIX path of it
//!   the way the file branch asks for the path of what was chosen.

use super::tools::{
    TheChoice, the_button_in, the_chooser_script, the_chosen_in, the_dialog_answer_in,
    the_dialog_script, the_dialog_was_cancelled, the_message_script,
    the_message_script_with_the_timeout, the_notification_script,
};
use std::process::Command;

/// The answer of `osascript`, or the reason it did not run.
///
/// The code of the exit is not asked: every failure of a script is an error,
/// and the words on the error output say which one it was. A script that the
/// person cancelled says "User canceled" with the code `-128`, and
/// [`the_dialog_was_cancelled`] reads it. A refusal that says nothing is
/// reported with the code of the exit, so no failure is quiet.
fn the_answer_of(script: &str) -> Result<String, String> {
    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "the script of the system is not on this machine, and a Mac has no other dialog"
                    .to_string()
            } else {
                format!("the script of the system did not run: {error}")
            }
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end_matches(['\r', '\n'])
            .to_string());
    }
    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if reason.is_empty() {
        format!(
            "the dialog of the system failed with the code {}",
            output.status.code().unwrap_or(-1)
        )
    } else {
        reason
    })
}

/// The box of a text, and the answer of the person.
///
/// The answer is the text and the way the dialog ended: "OK" when the
/// person wrote something and pressed the button, "Cancel" when the person
/// closed the box, and "Timeout" when the box gave up waiting. The script
/// and the reading of its two lines are [`super::tools`]'s; this half only
/// maps the button to the result.
pub fn input_box(
    prompt: &str,
    title: &str,
    default: &str,
    password: bool,
    timeout: Option<f64>,
) -> Result<(String, &'static str), String> {
    let script = the_dialog_script(prompt, title, default, password, timeout);
    match the_answer_of(&script) {
        Ok(answer) => {
            let (button, value) = the_dialog_answer_in(&answer).ok_or_else(|| {
                format!(
                    "the dialog of the system answered in a shape the tree cannot read: {answer:?}"
                )
            })?;
            let result = match button.as_str() {
                "OK" => "OK",
                "Cancel" => "Cancel",
                "Timeout" => "Timeout",
                other => {
                    return Err(format!(
                        "the dialog of the system named a button the tree does not know: {other:?}"
                    ));
                }
            };
            Ok((value, result))
        }
        // The system raises an error for the person who presses Cancel; the
        // giving up of the dialog is an answer of the script, not an error.
        Err(reason) if the_dialog_was_cancelled(&reason) => Ok((String::new(), "Cancel")),
        Err(reason) => Err(reason),
    }
}

/// The file that the person chose, and whether it was a folder.
///
/// The answer of the system is the path in the spelling of the files: the
/// script asks for the `POSIX path` of the choice, and not for the choice
/// itself, which is a reference to an object of the machine.
///
/// The filter of the script is the list of the extensions, and the chooser
/// of the system takes them: the guide of the automation of a Mac says that
/// the types may be written as the extensions without the leading period
/// (`"jpg"`), and the tree writes them that way.
pub fn choose_a_file(
    prompt: &str,
    folder: bool,
    multiple: bool,
    the_types: &[String],
    starting: &str,
) -> Result<(Vec<String>, &'static str), String> {
    let choice = if folder {
        TheChoice::Folder
    } else {
        TheChoice::File
    };
    let script = the_chooser_script(choice, prompt, multiple, the_types, starting);
    match the_answer_of(&script) {
        // An empty answer is the chooser that was cancelled: the one empty
        // line of [`super::tools`] is not a file to give back.
        Ok(answer) if answer.is_empty() => Ok((Vec::new(), "Cancel")),
        Ok(answer) => Ok((
            the_chosen_in(&answer)
                .into_iter()
                .filter(|path| !path.is_empty())
                .collect(),
            "OK",
        )),
        Err(reason) if the_dialog_was_cancelled(&reason) => Ok((Vec::new(), "Cancel")),
        Err(reason) => Err(reason),
    }
}

/// The place that the picker of the system starts in, when it is there.
///
/// WHY the place has to be there: the `default location` of the chooser
/// wants an alias, and an alias of a place that is not there cannot be
/// made. A place that is not there leaves the chooser where the session
/// is, and the answer of the picker is the same.
///
/// WHY a function of its own: the rule is read by the suite on every host,
/// and not only on the one CI job that is a Mac.
pub fn the_starting_place(starting: &str) -> &str {
    if starting.is_empty() {
        return "";
    }
    if std::path::Path::new(starting).is_dir() {
        return starting;
    }
    ""
}

/// The notification of the session.
///
/// The notification of a Mac is the one of the system, and the script of it
/// is the `display notification`: the title of it is the title, and the
/// text is the body.
pub fn notify(title: &str, text: &str) -> Result<(), String> {
    the_answer_of(&the_notification_script(title, text)).map(|_| ())
}

/// The box of a message, and the name of the button that was pressed.
///
/// The names of the system are the names of v2, so the answer of the script
/// is the answer of the runtime: "OK", "Cancel", "Yes" and "No" are the same
/// words on the two machines.
pub fn msg_box(text: &str, title: &str, options: i64) -> Result<String, String> {
    // The `--auto-ok` flag of the runner sets the variable of the
    // environment: a headless run answers the dialog with OK instead of
    // waiting for a click. The MCP server answers the dialogs the same
    // way, and it says so with the flag of the tree: the host that runs a
    // script with nobody in front of the machine asks for it.
    //
    // The getter of the tree knows both of them, and the answer of the host
    // is stronger than the force of the process: the getter is the only
    // question this file asks about the dialogs.
    if ahk::dialogs::the_dialogs_answer_themselves() {
        let _ = (text, title, options);
        return Ok("OK".to_string());
    }
    let script = the_message_script(text, title, options);
    match the_answer_of(&script) {
        Ok(answer) => the_button_in(&answer).ok_or_else(|| {
            format!("the box of the system answered in a shape the tree cannot read: {answer:?}")
        }),
        // The system raises an error when the person dismisses a box that
        // has no button of Cancel: the answer of that is the name of the
        // button that is not there.
        Err(reason) if the_dialog_was_cancelled(&reason) => Ok("Cancel".to_string()),
        Err(reason) => Err(reason),
    }
}

/// The box of a message that closes itself when its time runs out, and the
/// name of the button that was pressed -- or the "Timeout" of a box that
/// gave up waiting.
///
/// The script of the system is the one that gives up: the `giving up after`
/// of the `display dialog` takes whole seconds, and a fraction of one is the
/// first whole one.
pub fn msg_box_with_the_timeout(
    text: &str,
    title: &str,
    options: i64,
    seconds: f64,
) -> Result<String, String> {
    // The `--auto-ok` flag of the runner sets the variable of the
    // environment: a headless run answers the dialog with OK instead of
    // waiting for a click, and the time of the box is not waited for.
    if ahk::dialogs::the_dialogs_answer_themselves() {
        let _ = (text, title, options, seconds);
        return Ok("OK".to_string());
    }
    let script = the_message_script_with_the_timeout(text, title, options, Some(seconds));
    match the_answer_of(&script) {
        Ok(answer) => the_button_in(&answer).ok_or_else(|| {
            format!("the box of the system answered in a shape the tree cannot read: {answer:?}")
        }),
        Err(reason) if the_dialog_was_cancelled(&reason) => Ok("Cancel".to_string()),
        Err(reason) => Err(reason),
    }
}

/// The place that the person named in the box of the save mode.
///
/// The box of the system answers with the place itself, and the script asks
/// for the POSIX path of it. An empty answer is a box that was cancelled,
/// and it is not a failure: the caller says the empty path for it.
pub fn choose_a_name(prompt: &str, starting: &str) -> Result<(String, &'static str), String> {
    let script = the_chooser_script(TheChoice::FileName, prompt, false, &[], starting);
    match the_answer_of(&script) {
        Ok(answer) if answer.is_empty() => Ok((String::new(), "Cancel")),
        Ok(answer) => Ok((answer, "OK")),
        Err(reason) if the_dialog_was_cancelled(&reason) => Ok((String::new(), "Cancel")),
        Err(reason) => Err(reason),
    }
}

/// Whether `DirSelect` options request an editable name / save-path prompt
/// (`options & 2 != 0`), which macOS serves via `choose file name` (`choose_a_name`)
/// instead of `choose folder`.
pub fn the_chooser_of_the_folders_uses_save_name(options: i64) -> bool {
    options & 2 != 0
}

#[cfg(test)]
mod tests {
    use super::{the_chooser_of_the_folders_uses_save_name, the_starting_place};

    /// `DirSelect` options on macOS route normal/new-folder mode to `choose folder`
    /// and editable-name mode (bit 2) to `choose file name`.
    #[test]
    fn the_chooser_of_the_folders_routes_normal_and_save_name_modes() {
        assert!(!the_chooser_of_the_folders_uses_save_name(0));
        assert!(!the_chooser_of_the_folders_uses_save_name(1));
        assert!(!the_chooser_of_the_folders_uses_save_name(4));
        assert!(the_chooser_of_the_folders_uses_save_name(2));
        assert!(the_chooser_of_the_folders_uses_save_name(3));
    }

    /// The place that the picker starts in is the one of the script when it
    /// is there, and nothing when it is not: an alias of a place that is
    /// not there cannot be made.
    #[test]
    fn the_starting_place_is_the_one_of_the_script_when_it_is_there() {
        // The directory of the crate is there.
        let there = env!("CARGO_MANIFEST_DIR");
        assert_eq!(the_starting_place(there), there);
        // A place that is not there leaves the chooser where the session
        // is.
        assert_eq!(the_starting_place("/the/place/that/is/not/there"), "");
        assert_eq!(the_starting_place(""), "");
    }
}
