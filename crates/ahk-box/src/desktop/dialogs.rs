//! `Dialogs` implementation (GTK helper, zenity, kdialog, xmessage) and folder walking.

use super::*;

impl ahk::desktop::Dialogs for LabDesktop {
    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::dialogs::notify(title, text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            // `notify-send` is standard on Linux desktops and available via
            // `devel/libnotify` on FreeBSD desktops.
            #[cfg(not(target_os = "freebsd"))]
            box_tools_are_near()?;
            let mut command = Command::new("notify-send");
            if !title.is_empty() {
                command.arg(format!("--app-name={title}"));
            }
            if !text.is_empty() {
                command.arg(text);
            }
            let output = command.output().map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    "desktop notifications require `notify-send` (`libnotify`), which is not \
                     installed on this machine."
                        .to_string()
                } else {
                    error.to_string()
                }
            })?;
            if !output.status.success() {
                let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(if reason.is_empty() {
                    "the notification could not be shown: notify-send failed".to_string()
                } else {
                    format!("the notification could not be shown: {reason}")
                });
            }
            Ok(())
        }
    }
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &InputOptions,
        default: &str,
    ) -> Result<InputAnswer, String> {
        #[cfg(target_os = "macos")]
        {
            let (value, result) = crate::macos::dialogs::input_box(
                prompt,
                title,
                default,
                options.password,
                options.timeout,
            )?;
            Ok(InputAnswer {
                value,
                result: result.to_string(),
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> = vec!["--entry".to_string()];
            if !prompt.is_empty() {
                args.push(format!("--text={prompt}"));
            }
            if !title.is_empty() {
                args.push(format!("--title={title}"));
            }
            if !default.is_empty() {
                args.push(format!("--entry-text={default}"));
            }
            if options.password {
                args.push("--password".to_string());
            }
            if let Some(timeout) = options.timeout {
                args.push(format!("--timeout={timeout}"));
            }
            let (text, code) = zenity(&args)?;
            Ok(InputAnswer {
                value: match code {
                    0 => text,
                    _ => String::new(),
                },
                result: the_result_of_the_dialog(code).to_string(),
            })
        }
    }

    /// The box of a message, and the name of the button that was pressed.
    ///
    /// The names of the buttons are the ones of v2: "OK", "Cancel", "Yes"
    /// and "No" are the same words on the two machines.
    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        self.msg_box_with_the_timeout(text, title, options, None)
    }

    /// The box of a message that optionally closes itself when its time runs out.
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        // Headless test harnesses and `--auto-ok` return immediately without
        // blocking on a graphical session.
        if ahk::dialogs::the_dialogs_answer_themselves() || ahk::dialogs::the_gui_is_headless() {
            return Ok("OK".to_string());
        }
        let effective_timeout = timeout.filter(|&seconds| seconds > 0.0);
        #[cfg(target_os = "macos")]
        {
            if let Some(seconds) = effective_timeout {
                return crate::macos::dialogs::msg_box_with_the_timeout(
                    text, title, options, seconds,
                );
            }
            let command = self.the_message_command(text, title, options, None);
            match self.msg_box_via_gui_helper(&command) {
                Ok(button) => Ok(button),
                Err(_) => crate::macos::dialogs::msg_box(text, title, options),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            if !has_graphical_session() {
                return Ok("OK".to_string());
            }
            let command = self.the_message_command(text, title, options, effective_timeout);
            let mut failures = Vec::new();
            match self.msg_box_via_gui_helper(&command) {
                Ok(button) => return Ok(button),
                Err(reason) => failures.push(format!("gtk-helper: {reason}")),
            }
            match msg_box_via_zenity(text, title, options, effective_timeout) {
                Ok(button) => return Ok(button),
                Err(reason) => failures.push(format!("zenity: {reason}")),
            }
            match msg_box_via_kdialog(text, title, options, effective_timeout) {
                Ok(button) => return Ok(button),
                Err(reason) => failures.push(format!("kdialog: {reason}")),
            }
            if has_x11_display() {
                match msg_box_via_xmessage(text, title, options, effective_timeout) {
                    Ok(button) => return Ok(button),
                    Err(reason) => failures.push(format!("xmessage: {reason}")),
                }
            }
            Err(format!(
                "MsgBox could not open a dialog on this Linux/Unix desktop ({}). \
                 Install `python3-gi` (GTK 3), `zenity`, `kdialog`, or `xmessage`, \
                 or pass `--auto-ok` for headless execution.",
                failures.join("; ")
            ))
        }
    }

    fn file_select(
        &mut self,
        options: &FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<FileAnswer, String> {
        #[cfg(target_os = "macos")]
        {
            // The prompt of the picker of the system is the title of the
            // question, and the root of it when the title is empty.
            let prompt = if title.is_empty() { root } else { title };
            // The save mode of the picker of a Mac is the `choose file name`
            // of the system: it answers with the place that was named, and
            // the script asks for the POSIX path of it.
            if options.save {
                let (path, result) = crate::macos::dialogs::choose_a_name(prompt, root)?;
                if result != "OK" {
                    return Ok(FileAnswer::One(String::new()));
                }
                return Ok(FileAnswer::One(path));
            }
            // The filter of v2 is the spelling of the tree, and the picker
            // of the system takes the extensions of it: the guide of the
            // automation of a Mac says that the types may be written as
            // the extensions without the leading period.
            let types = crate::macos::tools::the_types_of_the_filter(filter);
            let (paths, result) = crate::macos::dialogs::choose_a_file(
                prompt,
                options.directory,
                options.multiple,
                &types,
                crate::macos::dialogs::the_starting_place(root),
            )?;
            if result != "OK" {
                return Ok(FileAnswer::One(String::new()));
            }
            if options.multiple {
                Ok(FileAnswer::Many(paths))
            } else {
                Ok(FileAnswer::One(paths.first().cloned().unwrap_or_default()))
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> = vec!["--file-selection".to_string()];
            if options.directory {
                args.push("--directory".to_string());
            }
            if options.multiple {
                args.push("--multiple".to_string());
                // The separator of zenity is a bar, and the paths of the
                // files are read one by one.
                args.push("--separator=\n".to_string());
            }
            if options.save {
                args.push("--save".to_string());
            }
            if !root.is_empty() {
                args.push(format!("--filename={root}"));
            }
            if !title.is_empty() {
                args.push(format!("--title={title}"));
            }
            if let Some(filter) = the_filter_of_zenity(filter) {
                args.push(format!("--file-filter={filter}"));
            }
            let (text, code) = zenity(&args)?;
            match code {
                0 => {
                    if options.multiple {
                        // Zenity writes one path per line.
                        let paths = text.lines().map(|line| line.to_string()).collect();
                        Ok(FileAnswer::Many(paths))
                    } else {
                        Ok(FileAnswer::One(text))
                    }
                }
                _ => Ok(FileAnswer::One(String::new())),
            }
        }
    }

    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            if crate::macos::dialogs::the_chooser_of_the_folders_uses_save_name(options) {
                let (path, result) = crate::macos::dialogs::choose_a_name(prompt, starting)?;
                if result != "OK" {
                    return Ok(String::new());
                }
                return Ok(path);
            }
            let (paths, result) = crate::macos::dialogs::choose_a_file(
                prompt,
                true,
                false,
                &[],
                crate::macos::dialogs::the_starting_place(starting),
            )?;
            if result != "OK" {
                return Ok(String::new());
            }
            Ok(paths.first().cloned().unwrap_or_default())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> =
                vec!["--file-selection".to_string(), "--directory".to_string()];
            // The options of v2: 1 is the button that makes a new folder and
            // 2 is the field where the name is written. The save mode of
            // zenity has both of them, and it is the only one that has: the
            // "--create" of the older versions of zenity is not there, and
            // it is not there with a folder either.
            if options & 3 != 0 {
                args.push("--save".to_string());
            }
            if !starting.is_empty() {
                args.push(format!("--filename={starting}"));
            }
            if !prompt.is_empty() {
                args.push(format!("--title={prompt}"));
            }
            let (text, code) = zenity(&args)?;
            match code {
                0 => Ok(text),
                _ => Ok(String::new()),
            }
        }
    }
}

/// The dialog of zenity, and how it ended.
///
/// The text of the answer is what zenity wrote on its standard output,
/// and the code is what it exited with.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn zenity(args: &[String]) -> Result<(String, i32), String> {
    let output = Command::new("zenity")
        .args(args)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                // WHY the reason of a FreeBSD names the machine: the
                // `zenity` is a program of a Linux desktop, and a FreeBSD
                // has none of them -- the reason says the machine and not
                // a program that is not there.
                if cfg!(target_os = "freebsd") {
                    return "the dialog of a FreeBSD is the `zenity` of a Linux desktop, and a \
                            FreeBSD has none of them."
                        .to_string();
                }
                "zenity is not on this machine, and the box has no other dialog".to_string()
            } else {
                format!("the dialog of the box did not open: {error}")
            }
        })?;
    let code = output.status.code().unwrap_or(-1);
    if !(0..=5).contains(&code) {
        // The dialog failed: zenity says why on its error output.
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("the dialog of the box failed: {}", reason.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_string();
    Ok((text, code))
}

/// How a dialog of the box ended.
///
/// The words are the ones of v2: "OK", "Cancel" and "Timeout".
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_result_of_the_dialog(code: i32) -> &'static str {
    match code {
        0 => "OK",
        5 => "Timeout",
        _ => "Cancel",
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn has_x11_display() -> bool {
    std::env::var("DISPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn has_graphical_session() -> bool {
    has_x11_display()
        || std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
pub(super) enum ChildOutcome {
    TimedOut,
    Exited {
        code: i32,
        stdout: String,
        stderr: String,
    },
}

#[cfg(not(target_os = "macos"))]
pub(super) fn run_dialog_command_with_timeout(
    program: &str,
    args: &[String],
    timeout: Option<f64>,
) -> Result<ChildOutcome, String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let Some(limit_secs) = timeout.filter(|&s| s > 0.0) else {
        let output = cmd.output().map_err(|e| e.to_string())?;
        return Ok(ChildOutcome::Exited {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    };
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(limit_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Ok(ChildOutcome::TimedOut);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(error) => return Err(error.to_string()),
        }
    };
    let mut stdout = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut stdout);
    }
    let mut stderr = String::new();
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut stderr);
    }
    Ok(ChildOutcome::Exited {
        code: status.code().unwrap_or(-1),
        stdout,
        stderr,
    })
}

/// The buttons of a `MsgBox` given AHK `options & 0x07`, in Windows left-to-right order.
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

/// The button of the box that Return selects (`0x100` = 2nd, `0x200` = 3rd, `0x300` = 4th).
pub fn the_default_button_of_the_box(options: i64) -> &'static str {
    let buttons = the_buttons_of_the_box(options);
    let at = if options & 0x300 != 0 {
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

#[cfg(not(target_os = "macos"))]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ZenityMessageSpec {
    pub(super) args: Vec<String>,
    ok_label: &'static str,
    cancel_label: &'static str,
    extra_buttons: Vec<&'static str>,
}

#[cfg(not(target_os = "macos"))]
pub(super) fn the_zenity_message_spec(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> ZenityMessageSpec {
    let display_title = if title.is_empty() { "ahk" } else { title };
    let buttons = the_buttons_of_the_box(options);
    let style = the_icon_style_of_the_box(options);
    let mut args = Vec::new();
    let (ok_label, cancel_label, extra_buttons) = match buttons.as_slice() {
        ["OK"] => {
            match style {
                "critical" => args.push("--error".to_string()),
                "warning" => args.push("--warning".to_string()),
                "question" => {
                    args.push("--question".to_string());
                    args.push("--ok-label=OK".to_string());
                }
                _ => args.push("--info".to_string()),
            }
            ("OK", "OK", Vec::new())
        }
        [b0, b1] => {
            args.push("--question".to_string());
            args.push(format!("--ok-label={b0}"));
            args.push(format!("--cancel-label={b1}"));
            (*b0, *b1, Vec::new())
        }
        ["Yes", "No", "Cancel"] => {
            args.push("--question".to_string());
            args.push("--ok-label=Yes".to_string());
            args.push("--cancel-label=Cancel".to_string());
            args.push("--extra-button=No".to_string());
            ("Yes", "Cancel", vec!["No"])
        }
        ["Abort", "Retry", "Ignore"] => {
            args.push("--question".to_string());
            args.push("--ok-label=Retry".to_string());
            args.push("--cancel-label=Abort".to_string());
            args.push("--extra-button=Ignore".to_string());
            ("Retry", "Abort", vec!["Ignore"])
        }
        ["Cancel", "Try Again", "Continue"] => {
            args.push("--question".to_string());
            args.push("--ok-label=Continue".to_string());
            args.push("--cancel-label=Cancel".to_string());
            args.push("--extra-button=Try Again".to_string());
            ("Continue", "Cancel", vec!["Try Again"])
        }
        _ => {
            args.push("--info".to_string());
            let first = buttons.first().copied().unwrap_or("OK");
            let last = buttons.last().copied().unwrap_or("OK");
            (first, last, Vec::new())
        }
    };
    args.push("--no-markup".to_string());
    args.push(format!("--title={display_title}"));
    args.push(format!("--text={text}"));
    if let Some(secs) = timeout.filter(|&s| s > 0.0) {
        args.push(format!("--timeout={}", secs.ceil().max(1.0) as u64));
    }
    ZenityMessageSpec {
        args,
        ok_label,
        cancel_label,
        extra_buttons,
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn interpret_zenity_message_result(
    spec: &ZenityMessageSpec,
    stdout: &str,
    code: i32,
) -> Result<&'static str, String> {
    if code == 5 {
        return Ok("Timeout");
    }
    let trimmed = stdout.trim_end_matches(['\r', '\n']);
    if !trimmed.is_empty()
        && let Some(&matched) = spec.extra_buttons.iter().find(|&&label| label == trimmed)
    {
        return Ok(matched);
    }
    match code {
        0 => Ok(spec.ok_label),
        1 => Ok(spec.cancel_label),
        other => Err(format!("exited with code {other}")),
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn msg_box_via_zenity(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> Result<String, String> {
    let spec = the_zenity_message_spec(text, title, options, timeout);
    match run_dialog_command_with_timeout("zenity", &spec.args, timeout)? {
        ChildOutcome::TimedOut => Ok("Timeout".to_string()),
        ChildOutcome::Exited {
            code,
            stdout,
            stderr,
        } => interpret_zenity_message_result(&spec, &stdout, code)
            .map(str::to_string)
            .map_err(|msg| {
                let err = stderr.trim();
                if err.is_empty() {
                    msg
                } else {
                    format!("{msg}: {err}")
                }
            }),
    }
}

#[cfg(not(target_os = "macos"))]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct KdialogMessageSpec {
    args: Vec<String>,
    code0: &'static str,
    code1: &'static str,
    code2: &'static str,
}

#[cfg(not(target_os = "macos"))]
pub(super) fn the_kdialog_message_spec(text: &str, title: &str, options: i64) -> KdialogMessageSpec {
    let display_title = if title.is_empty() { "ahk" } else { title };
    let buttons = the_buttons_of_the_box(options);
    let style = the_icon_style_of_the_box(options);
    let mut args = vec!["--title".to_string(), display_title.to_string()];
    let (code0, code1, code2) = match buttons.as_slice() {
        ["OK"] => {
            let mode = match style {
                "critical" => "--error",
                "warning" => "--sorry",
                _ => "--msgbox",
            };
            args.push(mode.to_string());
            args.push(text.to_string());
            ("OK", "OK", "OK")
        }
        [b0, b1] => {
            args.push("--yesno".to_string());
            args.push(text.to_string());
            args.push("--yes-label".to_string());
            args.push((*b0).to_string());
            args.push("--no-label".to_string());
            args.push((*b1).to_string());
            (*b0, *b1, *b1)
        }
        ["Yes", "No", "Cancel"] => {
            args.push("--yesnocancel".to_string());
            args.push(text.to_string());
            ("Yes", "No", "Cancel")
        }
        ["Abort", "Retry", "Ignore"] => {
            args.push("--yesnocancel".to_string());
            args.push(text.to_string());
            args.push("--yes-label".to_string());
            args.push("Retry".to_string());
            args.push("--no-label".to_string());
            args.push("Ignore".to_string());
            args.push("--cancel-label".to_string());
            args.push("Abort".to_string());
            ("Retry", "Ignore", "Abort")
        }
        ["Cancel", "Try Again", "Continue"] => {
            args.push("--yesnocancel".to_string());
            args.push(text.to_string());
            args.push("--yes-label".to_string());
            args.push("Continue".to_string());
            args.push("--no-label".to_string());
            args.push("Try Again".to_string());
            args.push("--cancel-label".to_string());
            args.push("Cancel".to_string());
            ("Continue", "Try Again", "Cancel")
        }
        _ => {
            args.push("--msgbox".to_string());
            args.push(text.to_string());
            ("OK", "OK", "OK")
        }
    };
    KdialogMessageSpec {
        args,
        code0,
        code1,
        code2,
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn interpret_kdialog_message_result(spec: &KdialogMessageSpec, code: i32) -> Result<&'static str, String> {
    match code {
        0 => Ok(spec.code0),
        1 => Ok(spec.code1),
        2 => Ok(spec.code2),
        other => Err(format!("exited with code {other}")),
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn msg_box_via_kdialog(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> Result<String, String> {
    let spec = the_kdialog_message_spec(text, title, options);
    match run_dialog_command_with_timeout("kdialog", &spec.args, timeout)? {
        ChildOutcome::TimedOut => Ok("Timeout".to_string()),
        ChildOutcome::Exited { code, stderr, .. } => interpret_kdialog_message_result(&spec, code)
            .map(str::to_string)
            .map_err(|msg| {
                let err = stderr.trim();
                if err.is_empty() {
                    msg
                } else {
                    format!("{msg}: {err}")
                }
            }),
    }
}

#[cfg(not(target_os = "macos"))]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct XmessageSpec {
    args: Vec<String>,
    pub(super) buttons: Vec<&'static str>,
    has_timeout: bool,
}

#[cfg(not(target_os = "macos"))]
pub(super) fn the_xmessage_spec(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> XmessageSpec {
    let display_title = if title.is_empty() { "ahk" } else { title };
    let buttons = the_buttons_of_the_box(options);
    let default_button = the_default_button_of_the_box(options);
    let button_arg = buttons
        .iter()
        .enumerate()
        .map(|(idx, name)| format!("{name}:{}", 101 + idx))
        .collect::<Vec<_>>()
        .join(",");
    let mut args = vec![
        "-center".to_string(),
        "-title".to_string(),
        display_title.to_string(),
        "-buttons".to_string(),
        button_arg,
        "-default".to_string(),
        default_button.to_string(),
    ];
    let has_timeout = if let Some(secs) = timeout.filter(|&s| s > 0.0) {
        args.push("-timeout".to_string());
        args.push((secs.ceil().max(1.0) as u64).to_string());
        true
    } else {
        false
    };
    args.push(if text.is_empty() { " " } else { text }.to_string());
    XmessageSpec {
        args,
        buttons,
        has_timeout,
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn interpret_xmessage_result(spec: &XmessageSpec, code: i32) -> Result<&'static str, String> {
    if code >= 101 {
        let idx = (code - 101) as usize;
        if let Some(&label) = spec.buttons.get(idx) {
            return Ok(label);
        }
    }
    match code {
        0 => Ok(if spec.has_timeout { "Timeout" } else { "OK" }),
        1 => Ok(if spec.buttons.as_slice() == ["OK"] {
            "OK"
        } else {
            "Cancel"
        }),
        other => Err(format!("exited with code {other}")),
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn msg_box_via_xmessage(
    text: &str,
    title: &str,
    options: i64,
    timeout: Option<f64>,
) -> Result<String, String> {
    let spec = the_xmessage_spec(text, title, options, timeout);
    match run_dialog_command_with_timeout("xmessage", &spec.args, timeout)? {
        ChildOutcome::TimedOut => Ok("Timeout".to_string()),
        ChildOutcome::Exited { code, stderr, .. } => interpret_xmessage_result(&spec, code)
            .map(str::to_string)
            .map_err(|msg| {
                let err = stderr.trim();
                if err.is_empty() {
                    msg
                } else {
                    format!("{msg}: {err}")
                }
            }),
    }
}

/// The filter of v2, in the spelling of zenity.
///
/// v2 writes the name of the filter and its patterns in one string,
/// between parentheses: "Documents (*.txt; *.doc)". Zenity wants the
/// name and the patterns apart: "Documents | *.txt *.doc".
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_filter_of_zenity(filter: &str) -> Option<String> {
    let filter = filter.trim();
    if filter.is_empty() {
        return None;
    }
    let open = filter.find('(');
    let close = filter.rfind(')');
    let (name, patterns) = match (open, close) {
        (Some(open), Some(close)) if close > open => (
            filter[..open].trim(),
            filter[open + 1..close]
                .split(';')
                .map(|pattern| pattern.trim())
                .filter(|pattern| !pattern.is_empty())
                .collect::<Vec<_>>(),
        ),
        _ => (filter, Vec::new()),
    };
    if patterns.is_empty() {
        return Some(format!("{name} | *"));
    }
    Some(format!("{name} | {}", patterns.join(" ")))
}

/// The files of a folder that match a pattern.
///
/// The mode is v2's: "R" walks into the subfolders as well, and "D"
/// gives the directories instead of the files. The "A" gives the files and
/// the directories together, and it is the mode of the v1 that has the
/// number one.
///
/// Measured on the binary of v2.0.19 and on the binary of
/// AutoHotkey v1.1.37.02: the files of a folder come first,
/// and the walk into the folders of it comes after them.
pub(crate) fn walk_the_folder(
    folder: &Path,
    pattern: &str,
    mode: &str,
    files: &mut Vec<String>,
) -> Result<(), String> {
    let mut entries: Vec<(String, bool, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(folder)
        .map_err(|error| format!("the folder {folder:?} cannot be read: {error}"))?
    {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let is_file = path.is_file();
        entries.push((name, is_file, path));
    }
    // The order of a directory is not the order of its name, and a script
    // that loops over the files wants the same order every time.
    //
    // Measured on the binary of v2.0.19: the files of a folder
    // of NTFS come in the order of the name with the case taken away, and the
    // tree sorts them the same way.
    entries.sort_by(|one, other| {
        one.0
            .to_uppercase()
            .cmp(&other.0.to_uppercase())
            .then_with(|| one.0.cmp(&other.0))
    });
    // The mode is a set of letters: the "F" and the "V" give the files, the
    // "D" and the "K" give the folders, and the "A" gives the two of them --
    // it is the way that the tree asks for the two of them. The mode that
    // asks for neither of them gives the files.
    //
    // Measured on the binary of AutoHotkey v2.0.19: the "FD"
    // gives the files and the folders, and the "K" gives the folders like the
    // "D".
    let wants_the_files = mode.contains('F')
        || mode.contains('V')
        || mode.contains('A')
        || !(mode.contains('D') || mode.contains('K'));
    let wants_the_folders = mode.contains('D') || mode.contains('K') || mode.contains('A');
    for (name, is_file, path) in &entries {
        // The directories are not files: a loop over the files of a
        // folder does not walk into them, unless the mode asks for the
        // directories instead, or for the two of them.
        let wanted = if *is_file {
            wants_the_files
        } else {
            wants_the_folders
        };
        if wanted && name_matches(pattern, name) {
            files.push(path.to_string_lossy().to_string());
        }
    }
    // The walk into the folders of the folder comes after the files of it.
    if mode.contains('R') {
        for (_, _is_file, path) in entries.iter().filter(|(_, is_file, _)| !*is_file) {
            let _ = walk_the_folder(path, pattern, mode, files);
        }
    }
    Ok(())
}


