// Copyright (c) 2026 Dan Alec and contributors
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Native Apache-2.0 Window Spy with Windows UI Automation (UIA) support.
//!
//! - `ahk --spy`: automatically prefers the native Win32 Window Spy (UIA) GUI
//!   when an interactive desktop is available, falling back to streaming text
//!   mode in headless / non-GUI sessions.
//! - `ahk --spy --gui`: force the GUI mode.
//! - `ahk --spy --text` (`--console` / `--cli`): force text streaming mode.
//! - `ahk --spy --once [--json]`: capture one full snapshot (including UIA
//!   element, patterns, and ancestor path on Windows) and exit.

#[cfg(not(any(windows, target_os = "linux")))]
use ahk::desktop::Desktop;

use std::time::Duration;

/// Output/UI mode selected for `ahk --spy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpyMode {
    Gui,
    Text,
    Once { json: bool },
}

/// Decide the spy mode from CLI flags and whether a GUI desktop is available.
///
/// Prefers GUI when no explicit mode flag overrides it and `gui_available` is `true`.
pub fn detect_mode(flags: &[String], gui_available: bool) -> SpyMode {
    if flags.iter().any(|f| f == "--once") {
        let json = flags.iter().any(|f| f == "--json");
        return SpyMode::Once { json };
    }
    if flags
        .iter()
        .any(|f| f == "--text" || f == "--console" || f == "--cli")
    {
        return SpyMode::Text;
    }
    if flags.iter().any(|f| f == "--gui") {
        return SpyMode::Gui;
    }
    if gui_available {
        SpyMode::Gui
    } else {
        SpyMode::Text
    }
}

fn gui_is_available() -> bool {
    if let Ok(mode) = std::env::var("AHK_SPY_MODE") {
        match mode.trim().to_ascii_lowercase().as_str() {
            "text" | "console" | "cli" => return false,
            "gui" => return true,
            _ => {}
        }
    }
    if let Ok(headless) = std::env::var("AHK_HEADLESS")
        && matches!(headless.trim(), "1" | "true" | "TRUE")
    {
        return false;
    }
    #[cfg(windows)]
    {
        ahk_box::windows::spy_gui::has_interactive_gui()
    }
    #[cfg(target_os = "linux")]
    {
        ahk_box::linux_spy::has_interactive_gui()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

/// Parse `--theme=auto|dark|light` (or `--theme <val>`) from CLI flags,
/// falling back to the `AHK_SPY_THEME` environment variable.
pub fn parse_theme_flag(flags: &[String]) -> Option<String> {
    let mut iter = flags.iter();
    while let Some(arg) = iter.next() {
        let lower = arg.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("--theme=") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        if lower == "--theme"
            && let Some(val) = iter.next()
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    std::env::var("AHK_SPY_THEME")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Default Window Spy entry point.
pub fn spy() -> std::process::ExitCode {
    spy_with_flags(&[])
}

/// Dispatch Window Spy according to CLI flags and environment GUI availability.
pub fn spy_with_flags(flags: &[String]) -> std::process::ExitCode {
    let explicit_gui = flags.iter().any(|f| f == "--gui");
    match detect_mode(flags, gui_is_available()) {
        SpyMode::Once { json } => spy_once(json),
        SpyMode::Text => spy_console_loop(),
        SpyMode::Gui => {
            #[cfg(windows)]
            {
                let theme_override = parse_theme_flag(flags)
                    .and_then(|v| ahk_box::windows::spy_gui::ThemePref::parse(&v));
                let open_events = flags
                    .iter()
                    .any(|f| f == "--events" || f == "--event-log");
                match ahk_box::windows::spy_gui::run_window_spy_with_options(
                    theme_override,
                    open_events,
                ) {
                    Ok(()) => std::process::ExitCode::SUCCESS,
                    Err(err) => {
                        if explicit_gui {
                            eprintln!("window spy GUI error: {err}");
                            std::process::ExitCode::from(1)
                        } else {
                            eprintln!("window spy GUI unavailable ({err}), falling back to text mode");
                            spy_console_loop()
                        }
                    }
                }
            }
            #[cfg(target_os = "linux")]
            {
                let theme_override = parse_theme_flag(flags)
                    .and_then(|v| ahk_box::linux_spy::ThemePref::parse(&v));
                let open_events = flags
                    .iter()
                    .any(|f| f == "--events" || f == "--event-log");
                match ahk_box::linux_spy::run_window_spy_with_options(
                    theme_override,
                    open_events,
                ) {
                    Ok(()) => std::process::ExitCode::SUCCESS,
                    Err(err) => {
                        if explicit_gui {
                            eprintln!("window spy GUI error: {err}");
                            std::process::ExitCode::from(1)
                        } else {
                            eprintln!("window spy GUI unavailable ({err}), falling back to text mode");
                            spy_console_loop()
                        }
                    }
                }
            }
            #[cfg(not(any(windows, target_os = "linux")))]
            {
                if explicit_gui {
                    eprintln!("window spy GUI is not yet available on this platform");
                    std::process::ExitCode::from(1)
                } else {
                    spy_console_loop()
                }
            }
        }
    }
}

fn spy_once(json: bool) -> std::process::ExitCode {
    #[cfg(windows)]
    {
        let snap = ahk_box::windows::spy_gui::capture_once();
        if json {
            println!("{}", snap.to_json());
        } else {
            println!("{}", snap.format_cli_report());
        }
        std::process::ExitCode::SUCCESS
    }
    #[cfg(target_os = "linux")]
    {
        let snap = ahk_box::linux_spy::capture_once();
        if json {
            println!("{}", snap.to_json());
        } else {
            println!("{}", snap.format_cli_report());
        }
        std::process::ExitCode::SUCCESS
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let mut desktop = ahk_box::LabDesktop::new();
        let line = the_line(&mut desktop);
        if json {
            let mut o = ahk::json::Object::new(4);
            o.text("license", "Apache-2.0");
            o.text("line", &line);
            println!("{}", o.finish());
        } else {
            println!("{line}");
        }
        std::process::ExitCode::SUCCESS
    }
}

fn spy_console_loop() -> std::process::ExitCode {
    #[cfg(windows)]
    {
        let uia = ahk_box::windows::uia::UiaClient::new().ok();
        let mut prev = ahk_box::windows::spy_gui::SpySnapshot::default();
        let mut last = String::new();
        loop {
            let snap =
                ahk_box::windows::spy_gui::capture_snapshot(uia.as_ref(), true, Some(&prev));
            let line = snap.format_console_line();
            if line != last {
                println!("{line}");
                last = line;
            }
            prev = snap;
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    #[cfg(target_os = "linux")]
    {
        let own = [std::process::id()];
        let mut prev = ahk_box::linux_spy::LinuxSpySnapshot::default();
        let mut last = String::new();
        loop {
            let snap = ahk_box::linux_spy::capture_snapshot(true, Some(&prev), &own);
            let line = snap.format_console_line();
            if line != last {
                println!("{line}");
                last = line;
            }
            prev = snap;
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let mut desktop = ahk_box::LabDesktop::new();
        let mut last = String::new();
        loop {
            let line = the_line(&mut desktop);
            if line != last {
                println!("{line}");
                last = line;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// The line of the turn on non-Windows/non-Linux desktop backends.
#[cfg(not(any(windows, target_os = "linux")))]
fn the_line(desktop: &mut dyn Desktop) -> String {
    let (x, y) = match desktop.mouse_position() {
        Ok(place) => place,
        Err(reason) => return format!("the pointer: {reason}"),
    };
    let window = match desktop.the_window_at(x, y) {
        Ok(Some(id)) => desktop
            .window_by_id(id)
            .map(|window| format!("{} [{}]", window.title, window.class))
            .unwrap_or_else(|| format!("the window {id}")),
        Ok(None) => "no window".to_string(),
        Err(reason) => format!("the window: {reason}"),
    };
    let keys = match desktop.keys_down() {
        Ok(keys) => keys.join("+"),
        Err(reason) => format!("the keys: {reason}"),
    };
    format!("{x},{y} {window} | {keys}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_mode_prefers_gui_when_available_and_falls_back_to_text() {
        let plain = vec!["--spy".to_string()];
        assert_eq!(detect_mode(&plain, true), SpyMode::Gui);
        assert_eq!(detect_mode(&plain, false), SpyMode::Text);

        for flag in ["--text", "--console", "--cli"] {
            let forced_text = vec!["--spy".to_string(), flag.to_string()];
            assert_eq!(detect_mode(&forced_text, true), SpyMode::Text);
        }

        let forced_gui = vec!["--spy".to_string(), "--gui".to_string()];
        assert_eq!(detect_mode(&forced_gui, false), SpyMode::Gui);

        let once = vec!["--spy".to_string(), "--once".to_string()];
        assert_eq!(detect_mode(&once, true), SpyMode::Once { json: false });

        let once_json = vec!["--spy".to_string(), "--once".to_string(), "--json".to_string()];
        assert_eq!(detect_mode(&once_json, false), SpyMode::Once { json: true });
    }

    #[test]
    fn spy_once_flags_complete_cleanly() {
        assert_eq!(
            spy_with_flags(&["--spy".into(), "--once".into()]),
            std::process::ExitCode::SUCCESS
        );
        assert_eq!(
            spy_with_flags(&["--spy".into(), "--once".into(), "--json".into()]),
            std::process::ExitCode::SUCCESS
        );
    }

    #[test]
    fn parse_theme_flag_extracts_equals_and_separate_forms() {
        assert_eq!(
            parse_theme_flag(&["--spy".into(), "--theme=DARK".into()]),
            Some("dark".to_string())
        );
        assert_eq!(
            parse_theme_flag(&["--spy".into(), "--theme".into(), "light".into()]),
            Some("light".to_string())
        );
        assert_eq!(
            parse_theme_flag(&["--spy".into(), "--theme=auto".into()]),
            Some("auto".to_string())
        );
    }
}
