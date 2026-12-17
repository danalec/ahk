//! The tools of a session of macOS, and the text they speak.
//!
//! The backend of Linux drives the machine with the tools of the session --
//! `zenity`, `notify-send`, `wl-copy` -- rather than linking a toolkit, and
//! the backend of macOS drives it the same way: `osascript` asks the
//! system to show a dialog, a notification or a chooser, `pbcopy` and
//! `pbpaste` carry the clipboard, and `afplay` plays a sound. Every Mac has
//! them, and nothing here is linked.
//!
//! This file is the half that is text and no machine: the scripts the tools
//! are given and the answers read back from them. The scripts are built
//! here and the answers are parsed here, so both are read by the suite on
//! every host -- and not only on the one CI job that is a Mac.

/// The volume of a Mac, as the machine says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TheVolume {
    /// How loud the output is, from nought to a hundred.
    pub output: u8,
    /// Whether the output is muted.
    pub muted: bool,
}

/// The volume in the answer of `get volume settings`.
///
/// The machine answers one line:
///
/// ```text
/// output volume:47, input volume:75, alert volume:100, output muted:false
/// ```
///
/// and the order of the parts is the one of the line. A line without the
/// two parts of the output is not an answer.
pub fn the_volume_in(text: &str) -> Option<TheVolume> {
    let mut output = None;
    let mut muted = None;
    for part in text.split(',') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("output volume:") {
            output = value.trim().parse::<u8>().ok();
        } else if let Some(value) = part.strip_prefix("output muted:") {
            muted = Some(value.trim() == "true");
        }
    }
    Some(TheVolume {
        output: output?,
        muted: muted?,
    })
}

/// A text the way an AppleScript string literal carries it.
///
/// The backslash and the double quote are the two characters a literal
/// cannot hold as they are: each is written after a backslash.
pub fn the_applescript_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// The script of an input box: a dialog with a field, and the answer of it
/// in two lines -- the button that was pressed, and the text that was typed.
///
/// The dialog closes by itself when the script asks it to, and the answer
/// says "Timeout" then. The `gave up` part is in the answer of the system
/// only when the dialog can give up, so the script asks for it only then.
/// A dialog that the person cancelled is not an answer at all: the tool
/// answers an error, and the caller reads it.
pub fn the_dialog_script(
    prompt: &str,
    title: &str,
    default: &str,
    hidden: bool,
    timeout: Option<f64>,
) -> String {
    let mut script = String::from("set the_dialog to (display dialog ");
    script.push_str(&the_applescript_string(prompt));
    if !title.is_empty() {
        script.push_str(" with title ");
        script.push_str(&the_applescript_string(title));
    }
    script.push_str(" default answer ");
    script.push_str(&the_applescript_string(default));
    if hidden {
        script.push_str(" with hidden answer");
    }
    script.push_str(" buttons {\"Cancel\", \"OK\"} default button \"OK\"");
    if let Some(seconds) = timeout {
        // The dialog takes whole seconds, and a fraction of one is no wait
        // at all: the ceiling of the number is the first whole one.
        script.push_str(&format!(" giving up after {}", seconds.ceil().max(1.0) as u64));
    }
    script.push_str(")\n");
    if timeout.is_some() {
        script.push_str("if gave up of the_dialog then return \"Timeout\" & linefeed & \"\"\n");
    }
    script.push_str(
        "return (button returned of the_dialog) & linefeed & (text returned of the_dialog)\n",
    );
    script
}

/// The answer of the script of an input box: the button and the text.
///
/// The text may hold line breaks of its own, so the answer is cut at the
/// first one and the rest is the text. The tool writes a line break after
/// the answer, so a box whose text is empty is read as one line: the text
/// of it is then empty. An answer with no button is no answer.
pub fn the_dialog_answer_in(text: &str) -> Option<(String, String)> {
    let text = text.trim_end_matches('\n');
    let (button, value) = text.split_once('\n').unwrap_or((text, ""));
    if button.is_empty() {
        return None;
    }
    Some((button.to_string(), value.to_string()))
}

/// The buttons of a box of a message, as the names of the system.
///
/// The number of v2 says which buttons the box has, and it is the number of
/// the machine of Windows: the low three bits are the shape of them, and
/// the shapes are the six of the message box of that machine. A number that
/// names no shape has the one of a box with a single button.
///
/// WHY the same numbering as the machine of Windows: the runtime hands the
/// number to the desktop of the machine, and the box of a Mac must have the
/// buttons that the box of the machine of Windows would have, in the same
/// order.
///
/// WHY the order is the order of the box and not the order of the addition:
/// the list is what the script sees, and the helper of a Mac is the one that
/// knows that the AppKit puts the first button that is added at the right of
/// the alert.
pub fn the_buttons_of_the_box(options: i64) -> Vec<&'static str> {
    match options & 0x07 {
        0 => vec!["OK"],
        1 => vec!["OK", "Cancel"],
        2 => vec!["Abort", "Retry", "Ignore"],
        3 => vec!["Yes", "No", "Cancel"],
        4 => vec!["Yes", "No"],
        5 => vec!["Retry", "Cancel"],
        6 => vec!["Cancel", "Try Again", "Continue"],
        _ => vec!["OK"],
    }
}

/// The button of the box that the return key presses.
///
/// The bit 256 of the number is the one that says that the second button is
/// the one that the return key presses; the 512 says the third, and the 768
/// the fourth. Without them the first one is.
pub fn the_default_button_of_the_box(options: i64) -> &'static str {
    let buttons = the_buttons_of_the_box(options);
    let at = if options & 0x300 != 0 {
        // The number of the button of the default: 256 is the second, 512
        // the third, and 768 the fourth.
        match options & 0x300 {
            0x100 => 1,
            0x200 => 2,
            _ => 3,
        }
    } else {
        0
    };
    buttons
        .get(at)
        // WHY the first button when the number asks for one that the box
        // does not have: the fourth button needs the one of the help, and
        // a box with three buttons has none.
        .or_else(|| buttons.first())
        .copied()
        .unwrap_or("OK")
}

/// The alert icon style corresponding to AHK v1/v2 `MsgBox` option bits
/// (`16` = Critical/Stop, `32` = Question, `48` = Warning/Exclamation,
/// `64` = Info/Asterisk).
pub fn the_icon_style_of_the_box(options: i64) -> &'static str {
    match options & 0x70 {
        0x10 => "critical",
        0x20 => "question",
        0x30 => "warning",
        0x40 => "info",
        _ => "",
    }
}

/// Short keyboard layout name extracted from a macOS Carbon TIS input source ID
/// (e.g. `"com.apple.keylayout.US"` -> `"US"`,
/// `"com.apple.inputmethod.Kotoeri.RomajiTyping"` -> `"RomajiTyping"`).
pub fn the_layout_short_name(source_id: &str) -> String {
    let trimmed = source_id.trim();
    if let Some((_, leaf)) = trimmed.rsplit_once('.')
        && !leaf.is_empty()
    {
        return leaf.to_string();
    }
    trimmed.to_string()
}

/// Parse a `Key: Value` field from macOS `diskutil info` output.
pub fn diskutil_field(output: &str, key: &str) -> Option<String> {
    for line in output.lines() {
        let Some((lhs, rhs)) = line.split_once(':') else {
            continue;
        };
        if lhs.trim().eq_ignore_ascii_case(key) {
            let val = rhs.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Parse top-level disk identifiers (e.g. `"disk0"`, `"disk3"`) from `diskutil list` output.
pub fn diskutil_list_disks(output: &str) -> Vec<String> {
    let mut disks = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("/dev/") {
            let disk = rest.split_whitespace().next().unwrap_or("");
            if !disk.is_empty() && !disks.iter().any(|d| d == disk) {
                disks.push(disk.to_string());
            }
        }
    }
    disks
}

/// The script of a box of a message, and the name of the button that was
/// pressed.
///
/// The box of the system is the `display dialog`, and the answer of it is
/// the name of the button: the names of the system are the names of v2, so
/// the answer needs no translation.
pub fn the_message_script(text: &str, title: &str, options: i64) -> String {
    the_message_script_with_the_timeout(text, title, options, None)
}

/// The script of a box of a message that closes by itself when its time
/// runs out, and the name of the button that was pressed -- or the
/// `"Timeout"` of a box that gave up.
///
/// The `giving up after` of the system takes whole seconds, and a fraction
/// of one is no wait at all: the ceiling of the number is the first whole
/// one, the way the box of a text does it. The `gave up` part is in the
/// answer of the system only when the dialog can give up, so the script
/// asks for it only then.
pub fn the_message_script_with_the_timeout(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> String {
    let buttons = the_buttons_of_the_box(options)
        .iter()
        .map(|name| the_applescript_string(name))
        .collect::<Vec<String>>()
        .join(", ");
    let mut script = String::from("set the_dialog to (display dialog ");
    script.push_str(&the_applescript_string(text));
    if !title.is_empty() {
        script.push_str(" with title ");
        script.push_str(&the_applescript_string(title));
    }
    script.push_str(&format!(" buttons {{{buttons}}}"));
    script.push_str(&format!(
        " default button {}",
        the_applescript_string(the_default_button_of_the_box(options))
    ));
    if let Some(seconds) = timeout {
        script.push_str(&format!(" giving up after {}", seconds.ceil().max(1.0) as u64));
    }
    script.push_str(")\n");
    if timeout.is_some() {
        script.push_str("if gave up of the_dialog then return \"Timeout\"\n");
    }
    script.push_str("return (button returned of the_dialog)\n");
    script
}

/// The name of the button that the box of the system answered.
///
/// The name is the one of the system, and the ones of the system are the
/// ones of v2: "OK", "Cancel", "Yes" and "No" are the same words on the
/// two machines.
pub fn the_button_in(text: &str) -> Option<String> {
    let button = text.trim();
    if button.is_empty() {
        return None;
    }
    Some(button.to_string())
}

/// The script of a notification: a title and a text, shown by the system.
pub fn the_notification_script(title: &str, text: &str) -> String {
    format!(
        "display notification {} with title {}",
        the_applescript_string(text),
        the_applescript_string(title)
    )
}

/// The script that sets the volume of the output, and its mute.
pub fn the_volume_script(output: u8, muted: bool) -> String {
    format!(
        "set volume output volume {} {} output muted",
        output,
        if muted { "with" } else { "without" }
    )
}

/// The script that sets the volume of the input.
pub fn the_input_volume_script(input: u8) -> String {
    format!("set volume input volume {input}")
}

/// The volume of the input in the answer of `get volume settings`.
pub fn the_input_volume_in(text: &str) -> Option<u8> {
    text.split(',').find_map(|part| {
        part.trim()
            .strip_prefix("input volume:")
            .and_then(|value| value.trim().parse::<u8>().ok())
    })
}

/// Whether a component of the sound asks for the input: the "Microphone" of
/// the dialect, by its first letters.
pub fn the_input_is_asked(component: &str) -> bool {
    component.trim().to_ascii_lowercase().starts_with("mic")
}

/// The part of the sound that a component of the v2 names.
///
/// The component of the v2 is the empty text -- the master of the device
/// -- or the "Microphone", which is the input of the machine. Every other
/// name is a component that the machine does not have: the v2 refuses it
/// with the phrase of its own, and the master is not the master of the
/// v2 -- the "SoundGetVolume("Master")" of the binary of v2.0.33 refuses
/// with "Component not found".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThePart {
    /// The output of the machine: the master of the device.
    TheOutput,
    /// The input of the machine: the microphone.
    TheInput,
}

/// The part of the sound that the component of the v2 names.
///
/// The phrase of the refusal is the one of the v2: "Component not found".
pub fn the_part_of_the_v2(component: &str) -> Result<ThePart, String> {
    let wanted = component.trim().to_ascii_lowercase();
    // The name of a component may carry the number of the instance after
    // a colon: the "Microphone:2" is the second microphone.
    let wanted = wanted.split(':').next().unwrap_or_default();
    match wanted {
        "" => Ok(ThePart::TheOutput),
        "microphone" => Ok(ThePart::TheInput),
        _ => Err("Component not found".to_string()),
    }
}

/// The control of the sound of a Mac that a component and a control name.
///
/// Both output (master/speakers) and input (microphone) carry volume and mute
/// (output via AppleScript, microphone mute via CoreAudio `kAudioDevicePropertyMute`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheSoundControl {
    /// The volume of the output or of the input.
    Volume { input: bool },
    /// The mute of the output or of the input.
    Mute { input: bool },
}

/// The control of the sound that the two names ask for.
///
/// The names are the ones of the v1: the component is the "Master", the
/// "Speakers", the "Microphone" or the "Wave", and the control is the
/// "Volume" or the "Mute". The empty text is the master and the volume,
/// the way the v1 reads it.
///
/// The reason of a refusal is the one of the v1: the component that the
/// machine does not have is "Mixer Doesn't Support This Component Type",
/// and the control that the component does not have is "Component
/// Doesn't Support This Control Type".
pub fn the_sound_control(
    component: &str,
    control: &str,
) -> Result<TheSoundControl, ahk::desktop::SoundFailure> {
    use ahk::desktop::SoundFailure;
    let wanted = component.trim().to_lowercase();
    // The name of a component may carry the number of the instance after
    // a colon: the "Microphone:2" is the second microphone.
    let wanted = wanted.split(':').next().unwrap_or_default();
    let input = match wanted {
        "" | "master" | "speakers" => false,
        "microphone" => true,
        // The `Wave` is the component that the v1 has and that has no
        // control at all: measured on the binary of v1.1.37.02, the
        // `SoundGet, out, Wave, Volume` answers the empty text and the
        // `ErrorLevel` is "Component Doesn't Support This Control Type".
        "wave" => return Err(SoundFailure::NoControl),
        _ => return Err(SoundFailure::NoComponent),
    };
    let control = control.trim().to_lowercase();
    let is_the_volume = matches!(control.as_str(), "" | "volume" | "vol");
    let is_the_mute = control == "mute";
    if !is_the_volume && !is_the_mute {
        return Err(SoundFailure::NoControl);
    }
    if is_the_mute {
        return Ok(TheSoundControl::Mute { input });
    }
    Ok(TheSoundControl::Volume { input })
}

/// The kind of thing a chooser asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheChoice {
    /// A file that is there.
    File,
    /// The name of a file to write: the chooser of a save dialog.
    FileName,
    /// A folder.
    Folder,
}

/// The script of a chooser, and the answer of it in one line per thing.
///
/// The paths are POSIX paths -- the ones the tree speaks everywhere -- and
/// they are joined with a line break, so a comma in a name is not a
/// separator. A place to start from is given as a path that may not be
/// there, and the chooser opens where the desktop is when it is not.
///
/// The box of the save mode is the one exception: it answers with one
/// place and not with a list of them, and the path of it is asked the way
/// the file branch asks it.
pub fn the_chooser_script(
    choice: TheChoice,
    prompt: &str,
    several: bool,
    the_types: &[String],
    starting: &str,
) -> String {
    let mut script = match choice {
        TheChoice::File => String::from("set the_choice to (choose file with prompt "),
        TheChoice::FileName => String::from("set the_choice to (choose file name with prompt "),
        TheChoice::Folder => String::from("set the_choice to (choose folder with prompt "),
    };
    script.push_str(&the_applescript_string(prompt));
    if choice == TheChoice::FileName {
        // A save dialog with several names is not a dialog the system has,
        // and the name it starts from is the one the script gave.
        script.push_str(" default name ");
        let name = starting.rsplit('/').next().unwrap_or("untitled");
        script.push_str(&the_applescript_string(if name.is_empty() { "untitled" } else { name }));
    } else {
        if several {
            script.push_str(" multiple selections allowed");
        }
        if choice == TheChoice::File && !the_types.is_empty() {
            // The extensions of the filter, as the system takes them.
            let listed = the_types
                .iter()
                .map(|the_type| the_applescript_string(the_type))
                .collect::<Vec<_>>()
                .join(", ");
            script.push_str(&format!(" of type {{{listed}}}"));
        }
        if !starting.is_empty() {
            script.push_str(&format!(
                " default location (POSIX file {})",
                the_applescript_string(starting)
            ));
        }
    }
    script.push_str(")\n");
    if choice == TheChoice::FileName {
        // The box of the save mode answers with one place, and not with a
        // list of them: the path of the place is asked the way the file
        // branch asks it.
        script.push_str("set the_lines to POSIX path of the_choice\n");
        script.push_str("return the_lines as text\n");
        return script;
    }
    // One line per thing chosen: the list is walked, and the POSIX path of
    // each thing is written.
    script.push_str("set the_lines to {}\n");
    script.push_str("repeat with the_thing in the_choice\n");
    script.push_str("set end of the_lines to POSIX path of the_thing\n");
    script.push_str("end repeat\n");
    script.push_str("set AppleScript's text item delimiters to linefeed\n");
    script.push_str("return the_lines as text\n");
    script
}

/// The things a chooser answered, one per line.
///
/// An empty answer is a chooser that was cancelled, and it is not a
/// failure: the caller says the empty path for it.
pub fn the_chosen_in(text: &str) -> Vec<String> {
    text.trim_end_matches('\n')
        .split('\n')
        .map(String::from)
        .collect()
}

/// The extensions a filter of `FileSelect` names.
///
/// The filter of v2 is a text in the shape `Documents (*.txt; *.doc)`, and
/// the types of the chooser of a Mac are the extensions without the star
/// and the dot. A filter that names none -- or that is empty -- asks for
/// every file.
pub fn the_types_of_the_filter(filter: &str) -> Vec<String> {
    let mut types = Vec::new();
    for part in filter.split(';') {
        // The description and the parentheses are around the patterns: the
        // first part carries the opening one, and the last the closing one.
        let pattern = part.rsplit_once('(').map_or(part, |(_, rest)| rest);
        let pattern = pattern.split_once(')').map_or(pattern, |(head, _)| head);
        let pattern = pattern.trim();
        let Some(extension) = pattern.strip_prefix("*.") else {
            continue;
        };
        let extension = extension.trim().to_ascii_lowercase();
        if !extension.is_empty() && !types.contains(&extension) {
            types.push(extension);
        }
    }
    types
}

/// Whether the error of `osascript` is the one of a dialog that was
/// cancelled.
///
/// The system answers `-128` when the person presses Cancel, and the text
/// of the error says so in the words of the tool: "User canceled". The code
/// of the exit is not asked: the tool exits with one for every error of a
/// script, and a cancellation is told apart from a failure by its words.
pub fn the_dialog_was_cancelled(stderr: &str) -> bool {
    stderr.contains("User canceled") || stderr.contains("-128")
}

/// A colour of the script -- `#rrggbb`, `#rgb` or `rrggbb` -- as the three
/// bytes of it.
pub fn the_colour_in(colour: &str) -> Result<[u8; 3], String> {
    let text = colour.trim().trim_start_matches('#').trim_start_matches("0x");
    if !text.is_ascii() {
        return Err(format!("{colour:?} is not a colour: write it as #rrggbb"));
    }
    let digit = |part: &str| u8::from_str_radix(part, 16).map_err(|error| error.to_string());
    let parsed = match text.len() {
        6 => [digit(&text[0..2])?, digit(&text[2..4])?, digit(&text[4..6])?],
        3 => {
            let expand = |part: &str| digit(part).map(|value| value * 17);
            [expand(&text[0..1])?, expand(&text[1..2])?, expand(&text[2..3])?]
        }
        _ => return Err(format!("{colour:?} is not a colour: write it as #rrggbb")),
    };
    Ok(parsed)
}

/// The rectangle a `PixelSearch` searches: the two corners are inclusive,
/// and they may be given in any order.
pub fn the_region_of(x1: i64, y1: i64, x2: i64, y2: i64) -> (i64, i64, i64, i64) {
    let (left, top) = (x1.min(x2), y1.min(y2));
    (left, top, x1.max(x2) - left + 1, y1.max(y2) - top + 1)
}

/// The first point of a colour in a picture, reading row by row from the
/// top left, as the place of the point in the picture.
pub fn the_first_of_a_colour(pixels: &[u8], width: usize, colour: [u8; 3]) -> Option<(usize, usize)> {
    if width == 0 {
        return None;
    }
    pixels
        .as_chunks::<3>()
        .0
        .iter()
        .position(|pixel| *pixel == colour)
        .map(|at| (at % width, at / width))
}

/// Map an AppKit `NSCursor` class method selector name to its AHK `A_Cursor` name.
pub fn cursor_shape_from_selector(selector: &str) -> &'static str {
    match selector {
        "arrowCursor" => "Arrow",
        "IBeamCursor" | "IBeamCursorForVerticalLayout" => "IBeam",
        "crosshairCursor" => "Cross",
        "pointingHandCursor" => "Hand",
        "operationNotAllowedCursor" => "No",
        "resizeUpDownCursor" | "resizeUpCursor" | "resizeDownCursor" => "SizeNS",
        "resizeLeftRightCursor" | "resizeLeftCursor" | "resizeRightCursor" => "SizeWE",
        "closedHandCursor" | "openHandCursor" => "SizeAll",
        _ => "Unknown",
    }
}

/// Ordered AppKit `NSCursor` class selectors checked by `macos::desktop::cursor_shape`.
pub const MACOS_CURSOR_SELECTORS: &[&str] = &[
    "arrowCursor",
    "IBeamCursor",
    "IBeamCursorForVerticalLayout",
    "crosshairCursor",
    "pointingHandCursor",
    "operationNotAllowedCursor",
    "resizeUpDownCursor",
    "resizeUpCursor",
    "resizeDownCursor",
    "resizeLeftRightCursor",
    "resizeLeftCursor",
    "resizeRightCursor",
    "closedHandCursor",
    "openHandCursor",
];

/// Standard Win32 window message actions translated natively for macOS foreign
/// windows (`PostMessage` / `SendMessage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacWin32Action {
    Close,
    Quit,
    Minimize,
    Maximize,
    Restore,
    Activate,
    Char(char),
    Custom,
}

/// Map a Win32 `(message, wparam)` pair into a native macOS window action.
pub fn macos_win32_message_action(message: i64, wparam: i64) -> Option<MacWin32Action> {
    match message {
        0x0010 => Some(MacWin32Action::Close), // WM_CLOSE
        0x0012 => Some(MacWin32Action::Quit),  // WM_QUIT
        0x0006 | 0x0007 => Some(MacWin32Action::Activate), // WM_ACTIVATE / WM_SETFOCUS
        0x0112 => match wparam & 0xFFF0 {
            // WM_SYSCOMMAND
            0xF020 => Some(MacWin32Action::Minimize), // SC_MINIMIZE
            0xF030 => Some(MacWin32Action::Maximize), // SC_MAXIMIZE
            0xF120 => Some(MacWin32Action::Restore),  // SC_RESTORE
            0xF060 => Some(MacWin32Action::Close),    // SC_CLOSE
            _ => None,
        },
        0x0102 => char::from_u32(wparam as u32).map(MacWin32Action::Char), // WM_CHAR
        m if m >= 0x0400 => Some(MacWin32Action::Custom), // WM_USER / WM_APP
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TheChoice, ThePart, TheSoundControl, TheVolume, the_applescript_string, the_button_in,
        the_buttons_of_the_box, the_chooser_script, the_chosen_in, the_colour_in,
        the_default_button_of_the_box, the_dialog_answer_in, the_dialog_script,
        the_dialog_was_cancelled, the_first_of_a_colour, the_message_script,
        the_notification_script, the_part_of_the_v2, the_region_of, the_types_of_the_filter,
        the_volume_in, the_volume_script, the_input_volume_in, the_input_volume_script,
        the_input_is_asked, the_sound_control,
    };

    /// The settings of the volume are read out of the line the machine
    /// answers, wherever the two parts of the output are in it.
    #[test]
    fn the_volume_is_read_out_of_the_line_of_the_machine() {
        let line = "output volume:47, input volume:75, alert volume:100, output muted:false\n";
        assert_eq!(the_volume_in(line), Some(TheVolume { output: 47, muted: false }));
        let line = "output volume:0, input volume:75, alert volume:100, output muted:true";
        assert_eq!(the_volume_in(line), Some(TheVolume { output: 0, muted: true }));
        // A line without the output is not an answer.
        assert_eq!(the_volume_in("input volume:75"), None);
        assert_eq!(the_volume_in(""), None);
    }

    /// The component of the v2 is the master of the device or the
    /// microphone, and every other name is a component that the machine
    /// does not have.
    #[test]
    fn the_part_of_the_v2_is_the_master_or_the_microphone() {
        assert_eq!(the_part_of_the_v2(""), Ok(ThePart::TheOutput));
        assert_eq!(the_part_of_the_v2("Microphone"), Ok(ThePart::TheInput));
        assert_eq!(the_part_of_the_v2("microphone:2"), Ok(ThePart::TheInput));
        // The master of the v1 is not the master of the v2: the binary of
        // v2.0.33 refuses the "Master" with "Component not found".
        assert_eq!(
            the_part_of_the_v2("Master"),
            Err("Component not found".to_string())
        );
        assert_eq!(
            the_part_of_the_v2("Speakers"),
            Err("Component not found".to_string())
        );
    }

    /// The names of the v1 ask for the control that the Mac has: the
    /// master is the output, the microphone is the input, and the input
    /// has no mute that the system tells.
    #[test]
    fn the_sound_control_is_the_one_that_the_machine_has() {
        use ahk::desktop::SoundFailure;
        assert_eq!(
            the_sound_control("", ""),
            Ok(TheSoundControl::Volume { input: false })
        );
        assert_eq!(
            the_sound_control("Master", "Volume"),
            Ok(TheSoundControl::Volume { input: false })
        );
        assert_eq!(
            the_sound_control("Speakers", "vol"),
            Ok(TheSoundControl::Volume { input: false })
        );
        assert_eq!(
            the_sound_control("Microphone", "Volume"),
            Ok(TheSoundControl::Volume { input: true })
        );
        assert_eq!(
            the_sound_control("master", "Mute"),
            Ok(TheSoundControl::Mute { input: false })
        );
        // Microphone mute is supported via CoreAudio `kAudioDevicePropertyMute`.
        assert_eq!(
            the_sound_control("Microphone", "Mute"),
            Ok(TheSoundControl::Mute { input: true })
        );
        // The wave is the component that has no control at all.
        assert_eq!(
            the_sound_control("Wave", "Volume"),
            Err(SoundFailure::NoControl)
        );
        // A component that the machine does not have.
        assert_eq!(
            the_sound_control("CD", "Volume"),
            Err(SoundFailure::NoComponent)
        );
        // A control that is not one of the two.
        assert_eq!(
            the_sound_control("Master", "Balance"),
            Err(SoundFailure::NoControl)
        );
    }

    /// The two characters a literal cannot hold are written after a
    /// backslash, and the quotes of the answer are the ones of the tool.
    #[test]
    fn the_string_of_applescript_carries_the_two_characters() {
        assert_eq!(the_applescript_string("plain"), "\"plain\"");
        assert_eq!(the_applescript_string("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(the_applescript_string("a\\b"), "\"a\\\\b\"");
        assert_eq!(the_applescript_string("ação"), "\"ação\"");
    }

    /// The dialog answers the button and the text in two lines, and the text
    /// keeps the line breaks of its own.
    #[test]
    fn the_dialog_answers_the_button_and_the_text() {
        assert_eq!(
            the_dialog_answer_in("OK\nhello\n"),
            Some(("OK".to_string(), "hello".to_string()))
        );
        assert_eq!(
            the_dialog_answer_in("OK\nfirst\nsecond\n"),
            Some(("OK".to_string(), "first\nsecond".to_string()))
        );
        // The line break the tool writes after the answer is trimmed: a box
        // whose text is empty is one line, with an empty text.
        assert_eq!(
            the_dialog_answer_in("OK"),
            Some(("OK".to_string(), String::new()))
        );
        assert_eq!(
            the_dialog_answer_in("Timeout"),
            Some(("Timeout".to_string(), String::new()))
        );
        assert_eq!(the_dialog_answer_in(""), None);
    }

    /// The script asks for the dialog the options say: a hidden field, a
    /// timeout, and the two buttons.
    #[test]
    fn the_script_of_the_dialog_carries_the_options() {
        let script = the_dialog_script("Name?", "The title", "Joe", false, None);
        assert!(script.contains("display dialog \"Name?\" with title \"The title\""), "{script}");
        assert!(script.contains("default answer \"Joe\""), "{script}");
        assert!(!script.contains("hidden answer"), "{script}");
        assert!(!script.contains("giving up after"), "{script}");
        let script = the_dialog_script("Password", "", "", true, Some(2.2));
        assert!(script.contains("with hidden answer"), "{script}");
        // A fraction of a second is the first whole one.
        assert!(script.contains("giving up after 3"), "{script}");
        assert!(!script.contains("with title"), "{script}");
        // A quote in the prompt is carried, and does not end the literal.
        let script = the_dialog_script("Say \"yes\"", "", "", false, None);
        assert!(script.contains("display dialog \"Say \\\"yes\\\"\""), "{script}");
    }

    /// The check of the giving up is written only for a dialog that can give
    /// up: the answer of another dialog has no `gave up` part in it.
    #[test]
    fn the_check_of_the_timeout_is_written_only_with_a_timeout() {
        let script = the_dialog_script("Name?", "", "", false, None);
        assert!(!script.contains("gave up"), "{script}");
        let script = the_dialog_script("Name?", "", "", false, Some(2.0));
        assert!(
            script.contains("if gave up of the_dialog then return \"Timeout\""),
            "{script}"
        );
    }

    /// The chooser answers one line per thing, and the filter is turned into
    /// the extensions the system takes.
    #[test]
    fn the_chooser_speaks_in_lines_and_in_extensions() {
        assert_eq!(the_chosen_in("/a/b.txt\n/c/d,e.txt\n"), vec!["/a/b.txt", "/c/d,e.txt"]);
        assert_eq!(the_chosen_in("/a/b.txt"), vec!["/a/b.txt"]);
        assert_eq!(the_chosen_in(""), vec![String::new()]);
        assert_eq!(
            the_types_of_the_filter("Documents (*.txt; *.doc)"),
            vec!["txt", "doc"]
        );
        assert_eq!(the_types_of_the_filter("Text (*.TXT)"), vec!["txt"]);
        assert_eq!(the_types_of_the_filter(""), Vec::<String>::new());
        let script = the_chooser_script(
            TheChoice::File,
            "Pick",
            true,
            &["txt".to_string(), "doc".to_string()],
            "/Users/u",
        );
        assert!(script.starts_with("set the_choice to (choose file with prompt \"Pick\""), "{script}");
        assert!(script.contains("multiple selections allowed"), "{script}");
        assert!(script.contains("of type {\"txt\", \"doc\"}"), "{script}");
        assert!(script.contains("default location (POSIX file \"/Users/u\")"), "{script}");
        assert!(script.ends_with("return the_lines as text\n"), "{script}");
        // A save dialog takes the name and not the types.
        let script = the_chooser_script(TheChoice::FileName, "Save", false, &[], "/Users/u/notes.txt");
        assert!(script.contains("choose file name with prompt \"Save\""), "{script}");
        assert!(script.contains("default name \"notes.txt\""), "{script}");
        assert!(!script.contains("of type"), "{script}");
        // The box of the save mode answers with one place, and the path of it
        // is asked the way the file branch asks it.
        assert!(script.contains("POSIX path of the_choice"), "{script}");
        assert!(!script.contains("repeat with the_thing"), "{script}");
        // A folder takes no types either.
        let script = the_chooser_script(TheChoice::Folder, "Where", false, &["txt".to_string()], "");
        assert!(script.contains("choose folder with prompt \"Where\""), "{script}");
        assert!(!script.contains("of type"), "{script}");
        assert!(!script.contains("default location"), "{script}");
    }

    /// The box of a message has the buttons that the number of v2 says, and
    /// the button that the return key presses is the first one or the
    /// second.
    ///
    /// The list is the order that the box of the Windows shows, and the
    /// default of v2 is the first of them.
    #[test]
    fn the_buttons_of_a_box_are_the_ones_of_the_number() {
        assert_eq!(the_buttons_of_the_box(0), vec!["OK"]);
        assert_eq!(the_buttons_of_the_box(1), vec!["OK", "Cancel"]);
        assert_eq!(the_buttons_of_the_box(2), vec!["Abort", "Retry", "Ignore"]);
        assert_eq!(the_buttons_of_the_box(3), vec!["Yes", "No", "Cancel"]);
        assert_eq!(the_buttons_of_the_box(4), vec!["Yes", "No"]);
        assert_eq!(the_buttons_of_the_box(5), vec!["Retry", "Cancel"]);
        // The sixth shape of the v2 is the one with the three buttons of a
        // program that asks again.
        assert_eq!(
            the_buttons_of_the_box(6),
            vec!["Cancel", "Try Again", "Continue"]
        );
        // A number that names no shape has the box of a single button.
        assert_eq!(the_buttons_of_the_box(7), vec!["OK"]);
        // The default of v2 is the first button of the order, and the
        // second one when the number says so.
        assert_eq!(the_default_button_of_the_box(0), "OK");
        assert_eq!(the_default_button_of_the_box(1), "OK");
        assert_eq!(the_default_button_of_the_box(1 + 256), "Cancel");
        assert_eq!(the_default_button_of_the_box(4), "Yes");
        assert_eq!(the_default_button_of_the_box(4 + 256), "No");
        assert_eq!(the_default_button_of_the_box(3), "Yes");
        assert_eq!(the_default_button_of_the_box(3 + 256), "No");
        // The 512 and the 768 say the third and the fourth.
        assert_eq!(the_default_button_of_the_box(3 + 512), "Cancel");
        assert_eq!(the_default_button_of_the_box(2 + 512), "Ignore");
        assert_eq!(the_default_button_of_the_box(2 + 768), "Abort");
    }

    /// The script of a box of a message carries the text, the title and the
    /// buttons, and it answers the name of the button that was pressed.
    #[test]
    fn the_script_of_a_box_carries_the_buttons() {
        let script = the_message_script("Are you sure?", "The title", 1);
        assert!(
            script.contains("display dialog \"Are you sure?\" with title \"The title\""),
            "{script}"
        );
        assert!(script.contains("buttons {\"OK\", \"Cancel\"}"), "{script}");
        assert!(script.contains("default button \"OK\""), "{script}");
        assert!(script.contains("button returned of the_dialog"), "{script}");
        // A box with no title has no title in it.
        let script = the_message_script("Just so", "", 4);
        assert!(!script.contains("with title"), "{script}");
        assert!(script.contains("buttons {\"Yes\", \"No\"}"), "{script}");
        // The name of the button is the one of the system, and the ones of
        // the system are the ones of v2.
        assert_eq!(the_button_in("OK\n"), Some("OK".to_string()));
        assert_eq!(the_button_in("Yes"), Some("Yes".to_string()));
        assert_eq!(the_button_in("  "), None);
    }

    /// The notification and the volume are two lines of AppleScript, and the
    /// mute is with or without.
    #[test]
    fn the_notification_and_the_volume_are_two_lines() {
        assert_eq!(
            the_notification_script("Title", "The body"),
            "display notification \"The body\" with title \"Title\""
        );
        assert_eq!(the_volume_script(47, false), "set volume output volume 47 without output muted");
        assert_eq!(the_volume_script(0, true), "set volume output volume 0 with output muted");
    }

    /// A dialog that was cancelled is said in the error of the tool, and an
    /// error of another kind is not a cancellation.
    #[test]
    fn the_cancellation_is_told_apart_from_a_failure() {
        assert!(the_dialog_was_cancelled("execution error: User canceled. (-128)"));
        assert!(the_dialog_was_cancelled("execution error: -128"));
        assert!(!the_dialog_was_cancelled(
            "execution error: some other failure (-1700)"
        ));
        assert!(!the_dialog_was_cancelled(""));
    }

    /// The icon style bits of `MsgBox` map to standard alert styles.
    #[test]
    fn the_icon_style_of_the_box_maps_option_bits() {
        use super::the_icon_style_of_the_box;
        assert_eq!(the_icon_style_of_the_box(0), "");
        assert_eq!(the_icon_style_of_the_box(16), "critical");
        assert_eq!(the_icon_style_of_the_box(32), "question");
        assert_eq!(the_icon_style_of_the_box(48), "warning");
        assert_eq!(the_icon_style_of_the_box(64), "info");
        assert_eq!(the_icon_style_of_the_box(1 + 48), "warning");
        assert_eq!(the_icon_style_of_the_box(4 + 32 + 256), "question");
    }

    /// Carbon TIS input source IDs shorten cleanly to layout names.
    #[test]
    fn the_layout_short_name_strips_reverse_dns_prefix() {
        use super::the_layout_short_name;
        assert_eq!(the_layout_short_name("com.apple.keylayout.US"), "US");
        assert_eq!(
            the_layout_short_name("com.apple.keylayout.Brazilian-ABNT2"),
            "Brazilian-ABNT2"
        );
        assert_eq!(the_layout_short_name("US"), "US");
    }

    /// `diskutil info` and `diskutil list` parsers extract labels, UUIDs, and disks.
    #[test]
    fn diskutil_parsers_extract_fields_and_disks() {
        use super::{diskutil_field, diskutil_list_disks};
        let info = "\
   Device Identifier:         disk3s1s1\n\
   Volume Name:               Macintosh HD\n\
   Volume UUID:               1234-5678-ABCD\n\
   Optical Media Type:        DVD-ROM\n";
        assert_eq!(diskutil_field(info, "Volume Name").as_deref(), Some("Macintosh HD"));
        assert_eq!(diskutil_field(info, "Volume UUID").as_deref(), Some("1234-5678-ABCD"));
        assert_eq!(diskutil_field(info, "Optical Media Type").as_deref(), Some("DVD-ROM"));
        assert_eq!(diskutil_field(info, "Missing Key"), None);

        let list = "\
/dev/disk0 (internal, physical):\n\
   #:                       TYPE NAME                    SIZE       IDENTIFIER\n\
   0:      GUID_partition_scheme                        *500.3 GB   disk0\n\
/dev/disk3 (synthesized):\n\
   0:      APFS Container Scheme -                      +494.4 GB   disk3\n";
        assert_eq!(diskutil_list_disks(list), vec!["disk0", "disk3"]);
    }

    /// The three spellings of a colour are read, and a text of another shape
    /// is refused with the reason.
    #[test]
    fn the_colour_is_read_in_its_three_spellings() {
        assert_eq!(the_colour_in("#ff0000"), Ok([255, 0, 0]));
        assert_eq!(the_colour_in("00ff42"), Ok([0, 255, 66]));
        assert_eq!(the_colour_in("#abc"), Ok([170, 187, 204]));
        assert_eq!(the_colour_in(" 0xFF00FF "), Ok([255, 0, 255]));
        assert!(the_colour_in("#ff").is_err());
        assert!(the_colour_in("zzzzzz").is_err());
        assert!(the_colour_in("").is_err());
    }

    /// The region of a search is inclusive and in order, and the first
    /// point of a colour is the one nearest the top left corner.
    #[test]
    fn the_region_and_the_first_point_of_a_colour() {
        assert_eq!(the_region_of(10, 20, 14, 22), (10, 20, 5, 3));
        assert_eq!(the_region_of(14, 22, 10, 20), (10, 20, 5, 3));
        assert_eq!(the_region_of(3, 3, 3, 3), (3, 3, 1, 1));
        // A picture of two by two: red, green, blue, red.
        let pixels = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 0, 0];
        assert_eq!(the_first_of_a_colour(&pixels, 2, [0, 0, 255]), Some((0, 1)));
        assert_eq!(the_first_of_a_colour(&pixels, 2, [255, 0, 0]), Some((0, 0)));
        assert_eq!(the_first_of_a_colour(&pixels, 2, [1, 2, 3]), None);
        assert_eq!(the_first_of_a_colour(&[], 2, [1, 2, 3]), None);
        assert_eq!(the_first_of_a_colour(&pixels, 0, [255, 0, 0]), None);
    }

    /// The volume of the input is read out of the line of the machine, and
    /// the component of the dialect says which of the two is asked.
    #[test]
    fn the_volume_of_the_input_is_read_and_the_component_says_which() {
        let line = "output volume:47, input volume:75, alert volume:100, output muted:false\n";
        assert_eq!(the_input_volume_in(line), Some(75));
        assert_eq!(the_input_volume_in("output volume:47"), None);
        assert_eq!(the_input_volume_in(""), None);
        assert_eq!(the_input_volume_script(75), "set volume input volume 75");
        assert!(the_input_is_asked("Microphone"));
        assert!(the_input_is_asked(" mic "));
        assert!(!the_input_is_asked(""));
        assert!(!the_input_is_asked("Master"));
        assert!(!the_input_is_asked("Speakers"));
    }

    #[test]
    fn macos_cursor_selector_maps_to_ahk_cursor_names() {
        use super::cursor_shape_from_selector;
        assert_eq!(cursor_shape_from_selector("arrowCursor"), "Arrow");
        assert_eq!(cursor_shape_from_selector("IBeamCursor"), "IBeam");
        assert_eq!(cursor_shape_from_selector("IBeamCursorForVerticalLayout"), "IBeam");
        assert_eq!(cursor_shape_from_selector("crosshairCursor"), "Cross");
        assert_eq!(cursor_shape_from_selector("pointingHandCursor"), "Hand");
        assert_eq!(cursor_shape_from_selector("operationNotAllowedCursor"), "No");
        assert_eq!(cursor_shape_from_selector("resizeUpDownCursor"), "SizeNS");
        assert_eq!(cursor_shape_from_selector("resizeLeftRightCursor"), "SizeWE");
        assert_eq!(cursor_shape_from_selector("closedHandCursor"), "SizeAll");
        assert_eq!(cursor_shape_from_selector("customCursor"), "Unknown");
    }

    #[test]
    fn macos_win32_messages_translate_to_native_actions() {
        use super::{MacWin32Action, macos_win32_message_action};
        assert_eq!(macos_win32_message_action(0x0010, 0), Some(MacWin32Action::Close));
        assert_eq!(macos_win32_message_action(0x0012, 0), Some(MacWin32Action::Quit));
        assert_eq!(macos_win32_message_action(0x0006, 1), Some(MacWin32Action::Activate));
        assert_eq!(macos_win32_message_action(0x0112, 0xF020), Some(MacWin32Action::Minimize));
        assert_eq!(macos_win32_message_action(0x0112, 0xF030), Some(MacWin32Action::Maximize));
        assert_eq!(macos_win32_message_action(0x0112, 0xF120), Some(MacWin32Action::Restore));
        assert_eq!(macos_win32_message_action(0x0112, 0xF060), Some(MacWin32Action::Close));
        assert_eq!(macos_win32_message_action(0x0102, b'A' as i64), Some(MacWin32Action::Char('A')));
        assert_eq!(macos_win32_message_action(0x0401, 0), Some(MacWin32Action::Custom));
        assert_eq!(macos_win32_message_action(0x0001, 0), None);
    }

    #[test]
    fn the_colour_in_rejects_multibyte_utf8_without_panicking() {
        assert!(the_colour_in("éa").is_err());
        assert!(the_colour_in("😀ab").is_err());
        assert_eq!(the_colour_in("#112233"), Ok([0x11, 0x22, 0x33]));
        assert_eq!(the_colour_in("#abc"), Ok([0xAA, 0xBB, 0xCC]));
    }
}
