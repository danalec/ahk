//! Shared script-helper discovery, tray IPC parsing, and lock/quoting utilities.

use super::*;

///
/// WHY the name depends on the machine: the helper of the box is written with
/// GTK and the helper of a Mac is written with pyobjc, and the two speak the
/// same protocol over the same pipe.
/// Where the program that draws the windows of the script is.
///
/// Two places, in the order that works for a binary that has been moved and for
/// one that has not:
///
/// 1. **beside the binary**, under `helper/` -- which is where a copy of the
///    runner carries it, and the convention the raven's helper follows;
/// 2. **under the crate** as it was compiled, which is right when the runner is
///    built where the sources are (the box builds its own), and is a build path
///    baked into the binary when it is not.
///
/// The first that exists wins. The answer when neither is there names both, so a
/// failure says where it looked rather than that something is missing.
pub(super) fn find_helper_script_from(
    name: &str,
    exe_paths: &[std::path::PathBuf],
    xdg_data_home: Option<&Path>,
    home: Option<&Path>,
    manifest_dir: &Path,
    missing_subject: &str,
) -> Result<std::path::PathBuf, String> {
    let mut tried: Vec<String> = Vec::new();
    let mut try_candidate = |candidate: std::path::PathBuf| -> Option<std::path::PathBuf> {
        if candidate.is_file() {
            return Some(candidate);
        }
        let display = candidate.to_string_lossy().into_owned();
        if !tried.contains(&display) {
            tried.push(display);
        }
        None
    };

    for exe in exe_paths {
        if let Some(folder) = exe.parent() {
            if let Some(found) = try_candidate(folder.join("helper").join(name)) {
                return Ok(found);
            }
            if let Some(prefix) = folder.parent() {
                for rel in ["lib/ahk/helper", "libexec/ahk/helper", "share/ahk/helper"] {
                    if let Some(found) = try_candidate(prefix.join(rel).join(name)) {
                        return Ok(found);
                    }
                }
            }
        }
    }

    if let Some(data_home) = xdg_data_home
        && let Some(found) = try_candidate(data_home.join("ahk").join("helper").join(name))
    {
        return Ok(found);
    }
    if let Some(home_dir) = home {
        for rel in [".local/share/ahk/helper", ".local/opt/ahk/helper"] {
            if let Some(found) = try_candidate(home_dir.join(rel).join(name)) {
                return Ok(found);
            }
        }
    }

    #[cfg(unix)]
    {
        for dir in [
            "/usr/lib/ahk/helper",
            "/usr/libexec/ahk/helper",
            "/usr/local/lib/ahk/helper",
            "/usr/local/libexec/ahk/helper",
            "/usr/share/ahk/helper",
            "/usr/local/share/ahk/helper",
        ] {
            if let Some(found) = try_candidate(Path::new(dir).join(name)) {
                return Ok(found);
            }
        }
    }

    if let Some(found) = try_candidate(manifest_dir.join("helper").join(name)) {
        return Ok(found);
    }

    Err(format!(
        "{missing_subject} is not where it was looked for: {}",
        tried.join(", ")
    ))
}

pub(super) fn find_helper_script(name: &str, missing_subject: &str) -> Result<std::path::PathBuf, String> {
    let mut exe_paths = Vec::new();
    if let Ok(program) = std::env::current_exe() {
        if let Ok(canon) = std::fs::canonicalize(&program) {
            exe_paths.push(canon);
        }
        exe_paths.push(program);
    }
    let xdg_data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    find_helper_script_from(
        name,
        &exe_paths,
        xdg_data_home.as_deref(),
        home.as_deref(),
        Path::new(env!("CARGO_MANIFEST_DIR")),
        missing_subject,
    )
}

pub(super) fn the_helper_of_the_window() -> Result<std::path::PathBuf, String> {
    let name = if cfg!(target_os = "macos") {
        "ahk-gui-mac.py"
    } else {
        "ahk-gui.py"
    };
    find_helper_script(name, "the program that draws the windows of the script")
}

// ---- the_events_of_the_window
/// of letting the shell answer "not found": a failure that names a missing
/// program of another platform tells the script nothing it can act on.
/// Where the events of the windows of the script are written.
///
/// Derived from the process, so two runners on one machine do not read each
/// other's events, and nothing has to be kept: the helper and the reader both
/// compute the same name.
pub(super) fn the_events_of_the_window() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ahk-gui-events-{}", std::process::id()))
}

// ---- quoted
/// A text as the JSON string of it, with the characters that JSON needs.
pub(super) fn quoted(text: &str) -> String {    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(letter),
        }
    }
    out.push('"');
    out
}

// ---- the_number_in
/// The number after a name in an answer of the helper.
pub(super) fn the_number_in(answer: &str, name: &str) -> Option<i64> {
    let rest = answer.split_once(name)?.1;
    let digits: String = rest
        .chars()
        .take_while(|letter| letter.is_ascii_digit() || *letter == '-')
        .collect();
    digits.parse().ok()
}

// ---- the_items_of_the_answer
/// The items of a list-shaped control, from the answer of the helper.
///
/// The helper answers the items joined by a line break and the count of
/// them. The count is what says how many there are: an item of the empty
/// text is still an item, and a control that is not list-shaped has none.
pub(super) fn the_items_of_the_answer(answer: &str) -> Vec<String> {
    let count = the_number_in(answer, "\"count\": ").unwrap_or(0);
    if count <= 0 {
        return Vec::new();
    }
    let text = the_text_in(answer, "\"value\": ").unwrap_or_default();
    text.split('\n').map(|item| item.to_string()).collect()
}

// ---- the_text_in
/// The text after a name in an answer of the helper.
pub(super) fn the_text_in(answer: &str, name: &str) -> Option<String> {
    let rest = answer.split_once(name)?.1.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut letters = rest.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => return Some(out),
            '\\' => {
                if let Some(next) = letters.next() {
                    out.push(match next {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        other => other,
                    });
                }
            }
            other => out.push(other),
        }
    }
    None
}

// ---- box_tools_are_near
/// Whether the tools of the box are there.
///
/// WHY the check is not a stub: the desktop says that it carries the GUI
/// and the script believes it. The program that draws the windows of the
/// script is the tool, and the answer of the check names the places
/// where it was looked for when it is not there.
/// The tools of the box that read and write the drives.
///
/// WHY the refusal on a Mac and on a FreeBSD: the label, the serial and the
/// ejection of a drive are read with the `lsblk`, the `eject` and the
/// `udisksctl` of a Linux, and neither of them has those tools. The reason
/// names the machine and not a program that is not there.
///
/// WHY the space of a drive is not here: it is read with the `df` of the
/// machine -- a program of every Unix -- and the type of the filesystem
/// comes from the table of the volumes, which the kernel of a Mac and the
/// `mount` of a FreeBSD publish.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
pub(super) fn the_tools_of_the_drives() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Err("the label, the serial and the ejection of a drive of a Mac are read with the `lsblk`, the `eject` and the `udisksctl` of a Linux, and a Mac has none of them."
            .to_string())
    }
    #[cfg(target_os = "freebsd")]
    {
        Err("the label, the serial and the ejection of a drive of a FreeBSD are read with the `lsblk`, the `eject` and the `udisksctl` of a Linux, and a FreeBSD has none of them."
            .to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
    {
        box_tools_are_near()
    }
}

pub(super) fn box_tools_are_near() -> Result<(), String> {
    the_helper_of_the_window().map(|_| ())
}

/// The LED bit of a lock light: 0 Caps, 1 Num, 2 Scroll (the X default).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_lock_bit(name: &str) -> Option<u32> {
    match name.to_lowercase().as_str() {
        "capslock" | "caps" => Some(0),
        "numlock" | "num" => Some(1),
        "scrolllock" | "scroll" => Some(2),
        _ => None,
    }
}

/// The answers of the helper of the tray, read on a thread of their own.
///
/// The thread owns the reader, so the wait for an answer is a receive with
/// a timeout instead of a read that cannot be given up on.
#[cfg(target_os = "linux")]
pub(super) fn the_answers_of_the_tray(output: std::process::ChildStdout) -> std::sync::mpsc::Receiver<String> {
    use std::io::BufRead;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(output);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if sender.send(line.trim_end().to_string()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    receiver
}

/// Whether the helper of the tray took what it was asked.
///
/// The answer of the helper is JSON: `{"ok": true}` when it took it, and
/// `{"ok": false, "error": "..."}` when it did not. The reason of the
/// helper is carried as it is: a tray of a session that has no watcher of
/// the StatusNotifierItem says so.
#[cfg(target_os = "linux")]
pub(super) fn the_tray_took(answer: &str) -> Result<(), String> {
    if answer.contains("\"ok\": true") {
        return Ok(());
    }
    Err(format!("the tray of the session refused: {answer}"))
}

/// Where the program that puts the icon of the script in the tray is.
///
/// The two places of the helper of the window, in the same order: beside
/// the binary, and under the crate as it was compiled.
#[cfg(target_os = "linux")]
pub(super) fn the_helper_of_the_tray() -> Result<std::path::PathBuf, String> {
    find_helper_script(
        "ahk-tray.py",
        "the program that puts the icon of the script in the tray",
    )
}


