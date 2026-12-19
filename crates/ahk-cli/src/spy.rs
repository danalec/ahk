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

//! Native Apache-2.0 Window Spy (`tools/spy.ahk` with UIA on Windows; GTK on Linux).
//!
//! - `ahk --spy`: automatically prefers the Window Spy GUI when an interactive
//!   desktop is available, falling back to streaming text mode in headless /
//!   non-GUI sessions.
//! - `ahk --spy --gui`: force the GUI mode.
//! - `ahk --spy --text` (`--console` / `--cli`): force text streaming mode.
//! - `ahk --spy --once [--json]`: capture one full snapshot (including UIA
//!   element, patterns, and ancestor path on Windows) and exit.

#[cfg(not(target_os = "linux"))]
use ahk::desktop::Desktop;
#[cfg(not(target_os = "linux"))]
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

#[cfg(windows)]
fn windows_has_interactive_gui() -> bool {
    const UOI_FLAGS: u32 = 1;
    const WSF_VISIBLE: u32 = 0x0001;

    #[repr(C)]
    struct UserObjectFlags {
        f_inherit: i32,
        f_reserved: i32,
        dw_flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDesktopWindow() -> *mut core::ffi::c_void;
        fn GetProcessWindowStation() -> *mut core::ffi::c_void;
        fn GetUserObjectInformationW(
            obj: *mut core::ffi::c_void,
            index: u32,
            info: *mut core::ffi::c_void,
            len: u32,
            needed: *mut u32,
        ) -> i32;
    }

    unsafe {
        if GetDesktopWindow().is_null() {
            return false;
        }
        let winsta = GetProcessWindowStation();
        if winsta.is_null() {
            return false;
        }
        let mut flags = UserObjectFlags {
            f_inherit: 0,
            f_reserved: 0,
            dw_flags: 0,
        };
        let mut needed = 0u32;
        if GetUserObjectInformationW(
            winsta,
            UOI_FLAGS,
            (&mut flags as *mut UserObjectFlags).cast(),
            core::mem::size_of::<UserObjectFlags>() as u32,
            &mut needed,
        ) == 0
        {
            return false;
        }
        (flags.dw_flags & WSF_VISIBLE) != 0
    }
}

#[cfg(windows)]
const EMBEDDED_SPY_SCRIPT: &str = include_str!("../../../tools/spy.ahk");

#[cfg(windows)]
fn find_spy_script() -> Option<std::path::PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for rel in ["tools/spy.ahk", "TOOLS/spy.ahk", "spy.ahk"] {
            let candidate = dir.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let mut ancestor = Some(dir);
        for _ in 0..4 {
            if let Some(anc) = ancestor {
                roots.push(anc.to_path_buf());
                ancestor = anc.parent();
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    roots.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    for root in roots {
        let candidate = root.join("tools").join("spy.ahk");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg_attr(not(windows), allow(dead_code))]
fn windows_spy_args(flags: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip_next = false;
    let mut has_theme = false;
    for (idx, flag) in flags.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        let lower = flag.to_ascii_lowercase();
        if matches!(lower.as_str(), "--events" | "--event-log" | "--smoke") {
            out.push(flag.clone());
        } else if lower.starts_with("--theme=") {
            has_theme = true;
            out.push(flag.clone());
        } else if lower == "--theme"
            && let Some(val) = flags.get(idx + 1)
        {
            has_theme = true;
            out.push(flag.clone());
            out.push(val.clone());
            skip_next = true;
        } else if lower.starts_with("--view=") {
            out.push(flag.clone());
        } else if lower == "--view"
            && let Some(val) = flags.get(idx + 1)
        {
            out.push(flag.clone());
            out.push(val.clone());
            skip_next = true;
        }
    }
    if !has_theme && let Some(theme) = parse_theme_flag(flags) {
        out.push(format!("--theme={theme}"));
    }
    out
}

#[cfg(windows)]
fn run_windows_spy_source(
    source: &str,
    base: &std::path::Path,
    path_opt: Option<&std::path::Path>,
    script_path: String,
    script_args: &[String],
) -> Result<std::process::ExitCode, String> {
    let loaded = crate::load::the_load(source, base, path_opt, None)
        .map_err(|refusal| format!("line {}: {}", refusal.line, refusal.message))?;
    let args = script_args.to_vec();
    let (error, ok, exit_code) = crate::run::the_run(move |desktop| {
        let mut runtime = ahk::Runtime::new(desktop.as_desktop(), std::time::Duration::ZERO)
            .with_stack_budget(crate::run::STACK_BUDGET)
            .with_source(&loaded.source)
            .with_dialect(loaded.dialect)
            .with_no_budget(true)
            .with_line_files(loaded.line_files)
            .with_line_origins(loaded.line_origins)
            .with_script_path(&script_path);
        for module in &loaded.modules {
            runtime = runtime.with_module(&module.name, &module.source);
        }
        runtime = runtime.with_module_loader(crate::load::the_module_loader(
            &loaded.base,
            loaded.dialect,
        ));
        if !args.is_empty() {
            runtime = runtime.with_args(args);
        }
        let report = runtime.run_and_stay_owned(loaded.statements);
        if !report.console.is_empty() {
            print!("{}", report.console);
        }
        if !report.stderr_console.is_empty() {
            eprint!("{}", report.stderr_console);
        }
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let _ = std::io::Write::flush(&mut std::io::stderr());
        (report.error, report.ok, report.exit_code)
    })?;
    if let Some(err) = error {
        return Err(err);
    }
    let code = exit_code.unwrap_or(if ok { 0 } else { 1 });
    Ok(std::process::ExitCode::from(code as u8))
}

#[cfg(windows)]
fn run_windows_spy(script_args: &[String]) -> Result<std::process::ExitCode, String> {
    if let Some(path) = find_spy_script() {
        let source = crate::includes::read_script_file(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let base = path.parent().unwrap_or_else(|| std::path::Path::new("."));
        let script_path = path.to_string_lossy().into_owned();
        run_windows_spy_source(&source, base, Some(&path), script_path, script_args)
    } else {
        let base = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        run_windows_spy_source(
            EMBEDDED_SPY_SCRIPT,
            &base,
            None,
            "<embedded:tools/spy.ahk>".to_string(),
            script_args,
        )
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
        windows_has_interactive_gui()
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

/// Parse `--theme=<name>` (or `--theme <val>`) from CLI flags,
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
    #[cfg(target_os = "linux")]
    if flags.iter().any(|f| f == "--enable-atspi")
        && let Err(err) = ahk_box::atspi::enable_a11y()
    {
        eprintln!("warning: failed to enable AT-SPI2 accessibility: {err}");
    }
    let explicit_gui = flags.iter().any(|f| f == "--gui");
    match detect_mode(flags, gui_is_available()) {
        SpyMode::Once { json } => spy_once(json, flags),
        SpyMode::Text => spy_console_loop(flags),
        SpyMode::Gui => {
            #[cfg(windows)]
            {
                let res = run_windows_spy(&windows_spy_args(flags));
                match res {
                    Ok(code) => code,
                    Err(err) => {
                        if explicit_gui {
                            eprintln!("window spy GUI error: {err}");
                            std::process::ExitCode::from(1)
                        } else {
                            eprintln!(
                                "window spy GUI unavailable ({err}), falling back to text mode"
                            );
                            spy_console_loop(flags)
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
                let smoke = flags.iter().any(|f| f == "--smoke");
                match ahk_box::linux_spy::run_window_spy_with_options(
                    theme_override,
                    open_events,
                    smoke,
                ) {
                    Ok(()) => std::process::ExitCode::SUCCESS,
                    Err(err) => {
                        if explicit_gui || smoke {
                            eprintln!("window spy GUI error: {err}");
                            std::process::ExitCode::from(1)
                        } else {
                            eprintln!("window spy GUI unavailable ({err}), falling back to text mode");
                            spy_console_loop(flags)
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
                    spy_console_loop(flags)
                }
            }
        }
    }
}

fn spy_once(json: bool, flags: &[String]) -> std::process::ExitCode {
    #[cfg(not(windows))]
    let _ = flags;
    #[cfg(windows)]
    {
        let mut args = vec!["--once".to_string()];
        if json {
            args.push("--json".to_string());
        }
        for flag in windows_spy_args(flags) {
            let lower = flag.to_ascii_lowercase();
            if lower.starts_with("--view") || (!lower.starts_with("--") && args.last().is_some_and(|p| p.eq_ignore_ascii_case("--view"))) {
                args.push(flag);
            }
        }
        match run_windows_spy(&args) {
            Ok(code) => code,
            Err(err) => {
                eprintln!("window spy error: {err}");
                std::process::ExitCode::from(1)
            }
        }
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

fn spy_console_loop(flags: &[String]) -> std::process::ExitCode {
    #[cfg(not(windows))]
    let _ = flags;
    #[cfg(windows)]
    {
        let mut args = vec!["--text".to_string()];
        for flag in windows_spy_args(flags) {
            let lower = flag.to_ascii_lowercase();
            if lower.starts_with("--view") || (!lower.starts_with("--") && args.last().is_some_and(|p| p.eq_ignore_ascii_case("--view"))) {
                args.push(flag);
            }
        }
        if let Ok(code) = run_windows_spy(&args) {
            return code;
        }
        let mut desktop = ahk_box::windows::WindowsDesktop::new();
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
    #[cfg(target_os = "linux")]
    {
        ahk_box::linux_spy::run_console_loop()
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

/// The line of the turn on Windows and non-Linux desktop backends.
#[cfg(not(target_os = "linux"))]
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

    #[test]
    fn windows_spy_args_forwards_view_theme_events_and_smoke() {
        let forwarded = windows_spy_args(&[
            "--spy".into(),
            "--view=raw".into(),
            "--theme".into(),
            "light".into(),
            "--events".into(),
            "--smoke".into(),
        ]);
        assert!(forwarded.contains(&"--view=raw".to_string()));
        assert!(forwarded.contains(&"--theme".to_string()));
        assert!(forwarded.contains(&"light".to_string()));
        assert!(forwarded.contains(&"--events".to_string()));
        assert!(forwarded.contains(&"--smoke".to_string()));

        let split_view = windows_spy_args(&["--view".into(), "content".into()]);
        assert_eq!(split_view[0], "--view");
        assert_eq!(split_view[1], "content");
    }
}
