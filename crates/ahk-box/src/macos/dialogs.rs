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
    the_dialog_script, the_dialog_was_cancelled, the_message_script, the_notification_script,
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
/// itself, which is a reference to an object of the machine. The tree
/// carries neither a filter nor a starting place for the chooser, so both
/// are empty in the script of [`super::tools`].
pub fn choose_a_file(
    prompt: &str,
    folder: bool,
    multiple: bool,
) -> Result<(Vec<String>, &'static str), String> {
    let choice = if folder {
        TheChoice::Folder
    } else {
        TheChoice::File
    };
    let script = the_chooser_script(choice, prompt, multiple, &[], "");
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
    if std::env::var_os("AHK_MSGBOX_OK").is_some() {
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
