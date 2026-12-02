//! Wayland compositor IPC helpers for Hyprland, Sway, KDE KWin, and XWayland.
//!
//! Wayland's portable `ext-foreign-toplevel-list-v1` protocol is read-only.
//! When running under a compositor that exposes its own IPC channel (Hyprland
//! via `hyprctl`, Sway via `swaymsg`, KDE Plasma via KWin D-Bus scripting, or
//! XWayland windows via `xdotool`/`wmctrl`), these helpers provide window
//! listing, activation, moving/resizing, always-on-top pinning, minimize,
//! maximize, restore, and closing.

use ahk::desktop::WindowInfo;
use std::process::Command;

/// Supported Linux Wayland compositors with IPC window-control channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compositor {
    Hyprland,
    Sway,
    KWin,
    Gnome,
}

impl Compositor {
    /// Detect the active Wayland compositor from session environment variables.
    pub fn detect() -> Option<Self> {
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            return Some(Self::Hyprland);
        }
        if std::env::var_os("SWAYSOCK").is_some() {
            return Some(Self::Sway);
        }
        let desktop = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_uppercase();
        if std::env::var_os("KDE_FULL_SESSION").is_some() || desktop.contains("KDE") {
            return Some(Self::KWin);
        }
        if desktop.contains("GNOME") || std::env::var_os("GNOME_DESKTOP_SESSION_ID").is_some() {
            return Some(Self::Gnome);
        }
        None
    }
}

/// List session windows via compositor IPC when `ext-foreign-toplevel-list-v1`
/// is unavailable (for example on Hyprland, Sway, or GNOME).
pub fn list_windows() -> Option<Result<Vec<WindowInfo>, String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let output = Command::new("hyprctl").args(["-j", "clients"]).output();
            Some(match output {
                Ok(out) if out.status.success() => {
                    Ok(parse_hyprland_clients_json(&String::from_utf8_lossy(&out.stdout)))
                }
                Ok(out) => Err(format!(
                    "hyprctl -j clients failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(err) => Err(format!("hyprctl could not be started: {err}")),
            })
        }
        Compositor::Sway => {
            let output = Command::new("swaymsg").args(["-t", "get_tree"]).output();
            Some(match output {
                Ok(out) if out.status.success() => {
                    Ok(parse_sway_tree_json(&String::from_utf8_lossy(&out.stdout)))
                }
                Ok(out) => Err(format!(
                    "swaymsg -t get_tree failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(err) => Err(format!("swaymsg could not be started: {err}")),
            })
        }
        Compositor::KWin => None,
        Compositor::Gnome => {
            // Try GNOME Shell D-Bus Eval first (when unsafe-mode / Eval extension is enabled),
            // otherwise fall back to XWayland `wmctrl -lp` if `DISPLAY` is present.
            let js = "JSON.stringify(global.get_window_actors().map(a => { let w = a.meta_window; return { id: w.get_id(), title: w.get_title() || '', class: w.get_wm_class() || '', pid: w.get_pid(), active: w.has_focus() }; }))";
            if let Ok(raw) = run_gnome_eval(js) {
                let windows = parse_gnome_windows_json(&raw);
                if !windows.is_empty() {
                    return Some(Ok(windows));
                }
            }
            if std::env::var_os("DISPLAY").is_some() {
                if let Ok(out) = Command::new("wmctrl").args(["-l", "-p"]).output() {
                    if out.status.success() {
                        let windows = parse_wmctrl_lp(&String::from_utf8_lossy(&out.stdout));
                        if !windows.is_empty() {
                            return Some(Ok(windows));
                        }
                    }
                }
            }
            None
        }
    }
}

/// Focus / activate a window via compositor IPC.
pub fn activate_window(window: &WindowInfo) -> Option<Result<(), String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let selector = hyprland_selector(window)?;
            let status = Command::new("hyprctl")
                .args(["dispatch", "focuswindow", &selector])
                .status();
            Some(status_result(status, "hyprctl could not focus the window"))
        }
        Compositor::Sway => {
            let selector = sway_selector(window)?;
            let status = Command::new("swaymsg")
                .arg(format!("{selector} focus"))
                .status();
            Some(status_result(status, "swaymsg could not focus the window"))
        }
        Compositor::KWin => {
            let js = kwin_script_for_action(window, KWinAction::Activate)?;
            Some(run_kwin_script(&js))
        }
        Compositor::Gnome => {
            if let Some(js) = gnome_script_for_action(window, "activate") {
                if run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            }
            xwayland_window_action(window, "activate")
        }
    }
}

/// Move and resize an external window via compositor IPC (or XWayland fallback).
pub fn move_window(
    window: &WindowInfo,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Option<Result<(), String>> {
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            let selector = hyprland_selector(window)?;
            let m = Command::new("hyprctl")
                .args([
                    "dispatch",
                    "movewindowpixel",
                    &format!("exact {x} {y},{selector}"),
                ])
                .status();
            let r = Command::new("hyprctl")
                .args([
                    "dispatch",
                    "resizewindowpixel",
                    &format!("exact {width} {height},{selector}"),
                ])
                .status();
            Some(match (m, r) {
                (Ok(s1), Ok(s2)) if s1.success() && s2.success() => Ok(()),
                _ => Err("hyprctl could not move the window".to_string()),
            })
        }
        Some(Compositor::Sway) => {
            let selector = sway_selector(window)?;
            let cmd = format!("{selector} move position {x} {y}, resize set {width} {height}");
            let status = Command::new("swaymsg").arg(&cmd).status();
            Some(status_result(status, "swaymsg could not move the window"))
        }
        Some(Compositor::KWin) => {
            let js = kwin_script_for_action(window, KWinAction::Move { x, y, width, height })?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            let js = gnome_move_script(window, x, y, width, height);
            if let Some(js) = js {
                if run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            }
            xwayland_move_window(window, x, y, width, height)
        }
        None => xwayland_move_window(window, x, y, width, height),
    }
}

/// Pin/unpin an external window (always-on-top) via compositor IPC.
pub fn pin_window(window: &WindowInfo, on: bool) -> Option<Result<(), String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let selector = hyprland_selector(window)?;
            let status = Command::new("hyprctl")
                .args(["dispatch", "pin", &selector])
                .status();
            Some(status_result(
                status,
                "hyprctl could not toggle pin on the window",
            ))
        }
        Compositor::Sway => {
            let selector = sway_selector(window)?;
            let state = if on { "enable" } else { "disable" };
            let status = Command::new("swaymsg")
                .arg(format!("{selector} sticky {state}"))
                .status();
            Some(status_result(
                status,
                "swaymsg could not change sticky state on the window",
            ))
        }
        Compositor::KWin => {
            let js = kwin_script_for_action(window, KWinAction::Pin(on))?;
            Some(run_kwin_script(&js))
        }
        Compositor::Gnome => {
            let action = if on { "pin" } else { "unpin" };
            if let Some(js) = gnome_script_for_action(window, action) {
                if run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            }
            None
        }
    }
}

/// Apply a state transition (`minimize`, `maximize`, `restore`, `close`) via
/// compositor IPC.
#[allow(dead_code)]
pub fn set_window_state(window: &WindowInfo, state: &str) -> Option<Result<(), String>> {
    let low = state.to_lowercase();
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            let selector = hyprland_selector(window)?;
            let args: Vec<String> = match low.as_str() {
                "close" => vec!["dispatch".into(), "closewindow".into(), selector],
                "maximize" => vec!["dispatch".into(), "fullscreen".into(), "1".into()],
                "restore" => vec!["dispatch".into(), "fullscreen".into(), "0".into()],
                "minimize" => vec![
                    "dispatch".into(),
                    "movetoworkspacesilent".into(),
                    format!("special:minimized,{selector}"),
                ],
                _ => return None,
            };
            let status = Command::new("hyprctl").args(&args).status();
            Some(status_result(
                status,
                "hyprctl could not change window state",
            ))
        }
        Some(Compositor::Sway) => {
            let selector = sway_selector(window)?;
            let verb = match low.as_str() {
                "close" => "kill",
                "maximize" => "fullscreen enable",
                "restore" => "fullscreen disable",
                "minimize" => "move scratchpad",
                _ => return None,
            };
            let status = Command::new("swaymsg")
                .arg(format!("{selector} {verb}"))
                .status();
            Some(status_result(
                status,
                "swaymsg could not change window state",
            ))
        }
        Some(Compositor::KWin) => {
            let action = match low.as_str() {
                "close" => KWinAction::Close,
                "minimize" => KWinAction::Minimize,
                "maximize" => KWinAction::Maximize,
                "restore" => KWinAction::Restore,
                _ => return None,
            };
            let js = kwin_script_for_action(window, action)?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            if let Some(js) = gnome_script_for_action(window, &low) {
                if run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            }
            xwayland_window_action(window, &low)
        }
        None => xwayland_window_action(window, &low),
    }
}

fn xwayland_move_window(
    window: &WindowInfo,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Option<Result<(), String>> {
    if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
        let id = window.id.to_string();
        let status = Command::new("xdotool")
            .args([
                "windowmove",
                &id,
                &x.to_string(),
                &y.to_string(),
                "windowsize",
                &id,
                &width.to_string(),
                &height.to_string(),
            ])
            .status();
        if let Ok(s) = status {
            if s.success() {
                return Some(Ok(()));
            }
        }
    }
    None
}

fn xwayland_window_action(window: &WindowInfo, state: &str) -> Option<Result<(), String>> {
    if std::env::var_os("DISPLAY").is_none() || window.id <= 0 {
        return None;
    }
    let id = window.id.to_string();
    let status = match state {
        "activate" => Command::new("xdotool").args(["windowactivate", &id]).status(),
        "minimize" => Command::new("xdotool").args(["windowminimize", &id]).status(),
        "close" => Command::new("xdotool").args(["windowclose", &id]).status(),
        "maximize" => Command::new("wmctrl")
            .args(["-i", "-r", &id, "-b", "add,maximized_vert,maximized_horz"])
            .status(),
        "restore" => Command::new("wmctrl")
            .args(["-i", "-r", &id, "-b", "remove,maximized_vert,maximized_horz,hidden"])
            .status(),
        _ => return None,
    };
    if let Ok(s) = status {
        if s.success() {
            return Some(Ok(()));
        }
    }
    None
}

fn run_gnome_eval(js: &str) -> Result<String, String> {
    let out = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/org/gnome/Shell",
            "--method",
            "org.gnome.Shell.Eval",
            js,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !text.starts_with("(true,") {
        return Err(format!("GNOME Shell Eval refused: {text}"));
    }
    Ok(text)
}

pub fn gnome_script_for_action(window: &WindowInfo, action: &str) -> Option<String> {
    let cond = if window.pid > 0 {
        format!("w.get_pid() === {}", window.pid)
    } else if !window.title.is_empty() {
        format!("w.get_title() === {:?}", window.title)
    } else {
        return None;
    };
    let body = match action {
        "activate" => "w.activate(global.get_current_time());",
        "minimize" => "w.minimize();",
        "maximize" => "w.maximize(Meta.MaximizeFlags.BOTH);",
        "restore" => "w.unmaximize(Meta.MaximizeFlags.BOTH); w.unminimize();",
        "close" => "w.delete(global.get_current_time());",
        "pin" => "w.make_above();",
        "unpin" => "w.unmake_above();",
        _ => return None,
    };
    Some(format!(
        "global.get_window_actors().forEach(a => {{ let w = a.meta_window; if ({cond}) {{ {body} }} }});"
    ))
}

pub fn gnome_move_script(
    window: &WindowInfo,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Option<String> {
    let cond = if window.pid > 0 {
        format!("w.get_pid() === {}", window.pid)
    } else if !window.title.is_empty() {
        format!("w.get_title() === {:?}", window.title)
    } else {
        return None;
    };
    Some(format!(
        "global.get_window_actors().forEach(a => {{ let w = a.meta_window; if ({cond}) {{ w.move_resize_frame(false, {x}, {y}, {width}, {height}); }} }});"
    ))
}

pub fn parse_gnome_windows_json(raw: &str) -> Vec<WindowInfo> {
    // Strip gdbus tuple wrapper `(true, '...')` if present and unescape `\"`.
    let cleaned = if let Some(pos) = raw.find('[') {
        raw[pos..].replace("\\\"", "\"")
    } else {
        raw.to_string()
    };
    let mut out = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut depth = 0usize;
    let mut obj_start = None;
    let mut in_str = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(idx);
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let block = &cleaned[start..=idx];
                        let id = json_int_field(block, "id").unwrap_or(0);
                        let title = json_string_field(block, "title").unwrap_or_default();
                        let class = json_string_field(block, "class").unwrap_or_default();
                        let pid = json_int_field(block, "pid").unwrap_or(0);
                        let active = json_bool_field(block, "active").unwrap_or(false);
                        if !title.is_empty() || !class.is_empty() || pid > 0 {
                            out.push(WindowInfo {
                                id,
                                title,
                                class,
                                active,
                                exe: String::new(),
                                pid,
                                text: String::new(),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn parse_wmctrl_lp(raw: &str) -> Vec<WindowInfo> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim_start();
        let mut take_tok = || -> Option<&str> {
            let trimmed = rest.trim_start();
            let end = trimmed.find(char::is_whitespace)?;
            let tok = &trimmed[..end];
            rest = &trimmed[end..];
            Some(tok)
        };
        let (Some(id_hex), Some(_desk), Some(pid_s), Some(_host)) =
            (take_tok(), take_tok(), take_tok(), take_tok())
        else {
            continue;
        };
        let title = rest.trim();
        let id = i64::from_str_radix(id_hex.trim_start_matches("0x"), 16).unwrap_or(0);
        let pid = pid_s.parse::<i64>().unwrap_or(0);
        out.push(WindowInfo {
            id,
            title: title.to_string(),
            class: String::new(),
            active: false,
            exe: String::new(),
            pid,
            text: String::new(),
        });
    }
    out
}

fn hyprland_selector(window: &WindowInfo) -> Option<String> {
    if window.pid > 0 {
        Some(format!("pid:{}", window.pid))
    } else if !window.title.is_empty() {
        Some(format!("title:^{}$", escape_regex(&window.title)))
    } else if !window.class.is_empty() {
        Some(format!("class:^{}$", escape_regex(&window.class)))
    } else {
        None
    }
}

fn sway_selector(window: &WindowInfo) -> Option<String> {
    if window.pid > 0 {
        Some(format!("[pid={}]", window.pid))
    } else if !window.title.is_empty() {
        Some(format!("[title=\"{}\"]", window.title.replace('"', "\\\"")))
    } else if !window.class.is_empty() {
        Some(format!(
            "[app_id=\"{}\"]",
            window.class.replace('"', "\\\"")
        ))
    } else {
        None
    }
}

fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if "\\.^$|?*+()[]{}".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn status_result(
    status: std::io::Result<std::process::ExitStatus>,
    message: &str,
) -> Result<(), String> {
    match status {
        Ok(s) if s.success() => Ok(()),
        _ => Err(message.to_string()),
    }
}

/// Actions executed through a transient KDE KWin D-Bus script.
#[derive(Debug, Clone, Copy)]
pub enum KWinAction {
    Activate,
    Move {
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    },
    Pin(bool),
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Build a KWin 5/6 compatible JavaScript snippet targeting `window`.
pub fn kwin_script_for_action(window: &WindowInfo, action: KWinAction) -> Option<String> {
    let matcher = if window.pid > 0 {
        format!("w.pid === {}", window.pid)
    } else if !window.title.is_empty() {
        let escaped = window.title.replace('\\', "\\\\").replace('"', "\\\"");
        format!("w.caption === \"{escaped}\"")
    } else if !window.class.is_empty() {
        let escaped = window.class.replace('\\', "\\\\").replace('"', "\\\"");
        format!("w.resourceClass === \"{escaped}\"")
    } else {
        return None;
    };
    let body = match action {
        KWinAction::Activate => "workspace.activeWindow = w;".to_string(),
        KWinAction::Move {
            x,
            y,
            width,
            height,
        } => format!("w.frameGeometry = {{x: {x}, y: {y}, width: {width}, height: {height}}};"),
        KWinAction::Pin(on) => format!("w.keepAbove = {};", if on { "true" } else { "false" }),
        KWinAction::Minimize => "w.minimized = true;".to_string(),
        KWinAction::Maximize => "w.setMaximize(true, true);".to_string(),
        KWinAction::Restore => "w.minimized = false; w.setMaximize(false, false);".to_string(),
        KWinAction::Close => "w.closeWindow();".to_string(),
    };
    Some(format!(
        "var list = workspace.windowList ? workspace.windowList() : workspace.clientList();\n\
         for (var i = 0; i < list.length; i++) {{\n\
             var w = list[i];\n\
             if ({matcher}) {{ {body} break; }}\n\
         }}\n"
    ))
}

fn run_kwin_script(js: &str) -> Result<(), String> {
    let pid = std::process::id();
    let path = std::env::temp_dir().join(format!("ahk-kwin-{pid}.js"));
    std::fs::write(&path, js)
        .map_err(|e| format!("could not write temporary KWin script: {e}"))?;
    let path_str = path.to_string_lossy().to_string();
    let load = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/Scripting",
            "--method",
            "org.kde.kwin.Scripting.loadScript",
            &path_str,
        ])
        .output();
    let run = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/Scripting",
            "--method",
            "org.kde.kwin.Scripting.start",
        ])
        .status();
    let _ = std::fs::remove_file(&path);
    match (load, run) {
        (Ok(l), Ok(r)) if l.status.success() && r.success() => Ok(()),
        _ => Err("KWin scripting D-Bus call failed".to_string()),
    }
}

/// Parse the JSON array returned by `hyprctl -j clients` into `WindowInfo` rows.
pub fn parse_hyprland_clients_json(raw: &str) -> Vec<WindowInfo> {
    let mut out = Vec::new();
    let mut id_counter: i64 = 1;
    // Split top-level objects inside the JSON array by tracking brace depth
    // outside string literals.
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    let mut start = None;
    for (idx, ch) in raw.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = Some(idx);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        let block = &raw[s..=idx];
                        let title = json_string_field(block, "title").unwrap_or_default();
                        let class = json_string_field(block, "class").unwrap_or_default();
                        let pid = json_int_field(block, "pid").unwrap_or(0) as u32;
                        let focus_id = json_int_field(block, "focusHistoryID").unwrap_or(-1);
                        let addr_id = json_string_field(block, "address")
                            .and_then(|a| {
                                i64::from_str_radix(a.trim_start_matches("0x"), 16).ok()
                            })
                            .unwrap_or(id_counter);
                        id_counter += 1;
                        if !title.is_empty() || !class.is_empty() || pid > 0 {
                            out.push(WindowInfo {
                                id: addr_id,
                                title,
                                class,
                                active: focus_id == 0,
                                exe: String::new(),
                                pid: i64::from(pid),
                                text: String::new(),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Parse the JSON tree returned by `swaymsg -t get_tree` into `WindowInfo` rows.
pub fn parse_sway_tree_json(raw: &str) -> Vec<WindowInfo> {
    let mut out = Vec::new();
    // Scan each object containing `"pid":` (leaf window nodes in Sway's tree).
    let bytes = raw.as_bytes();
    let mut stack: Vec<usize> = Vec::new();
    let mut in_str = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => stack.push(idx),
            b'}' => {
                if let Some(start) = stack.pop() {
                    let block = &raw[start..=idx];
                    // Leaf window nodes carry `"pid": <n>` and have no nested `"nodes": [{...}]`.
                    if let Some(pid) = json_int_field(block, "pid") {
                        if pid > 0 && !block.contains("\"nodes\": [{") && !block.contains("\"nodes\":[{") {
                            let id = json_int_field(block, "id").unwrap_or(pid);
                            let title = json_string_field(block, "name").unwrap_or_default();
                            let class = json_string_field(block, "app_id")
                                .or_else(|| json_string_field(block, "class"))
                                .unwrap_or_default();
                            let active = json_bool_field(block, "focused").unwrap_or(false);
                            out.push(WindowInfo {
                                id,
                                title,
                                class,
                                active,
                                exe: String::new(),
                                pid,
                                text: String::new(),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn json_string_field(block: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn json_int_field(block: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i64>().ok()
}

fn json_bool_field(block: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_clients_json() {
        let json = r#"[
            {"address": "0x55a1", "title": "Editor", "class": "code", "pid": 1234, "focusHistoryID": 0},
            {"address": "0x55a2", "title": "Terminal", "class": "kitty", "pid": 5678, "focusHistoryID": 1}
        ]"#;
        let wins = parse_hyprland_clients_json(json);
        assert_eq!(wins.len(), 2);
        assert_eq!(wins[0].title, "Editor");
        assert_eq!(wins[0].class, "code");
        assert_eq!(wins[0].pid, 1234);
        assert!(wins[0].active);
        assert_eq!(wins[0].id, 0x55a1);
        assert!(!wins[1].active);
        assert_eq!(wins[1].title, "Terminal");
    }

    #[test]
    fn parses_sway_tree_json() {
        let json = r#"{"id": 1, "nodes": [{"id": 42, "name": "Firefox", "app_id": "firefox", "pid": 9001, "focused": true, "nodes": []}]}"#;
        let wins = parse_sway_tree_json(json);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].id, 42);
        assert_eq!(wins[0].title, "Firefox");
        assert_eq!(wins[0].class, "firefox");
        assert_eq!(wins[0].pid, 9001);
        assert!(wins[0].active);
    }

    #[test]
    fn generates_kwin_scripts_for_window_actions() {
        let win = WindowInfo {
            id: 1,
            title: "Notes".into(),
            class: "kate".into(),
            active: false,
            exe: String::new(),
            pid: 4321,
            text: String::new(),
        };
        let mv = kwin_script_for_action(
            &win,
            KWinAction::Move {
                x: 10,
                y: 20,
                width: 800,
                height: 600,
            },
        )
        .unwrap();
        assert!(mv.contains("w.pid === 4321"));
        assert!(mv.contains("width: 800, height: 600"));
        let pin = kwin_script_for_action(&win, KWinAction::Pin(true)).unwrap();
        assert!(pin.contains("w.keepAbove = true"));
    }

    #[test]
    fn parses_gnome_windows_json_and_wmctrl_and_generates_gnome_scripts() {
        let raw = r#"(true, '[{"id":101,"title":"Files","class":"org.gnome.Nautilus","pid":2222,"active":true}]')"#;
        let wins = parse_gnome_windows_json(raw);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].id, 101);
        assert_eq!(wins[0].title, "Files");
        assert_eq!(wins[0].class, "org.gnome.Nautilus");
        assert_eq!(wins[0].pid, 2222);
        assert!(wins[0].active);

        let script = gnome_script_for_action(&wins[0], "minimize").unwrap();
        assert!(script.contains("w.get_pid() === 2222"));
        assert!(script.contains("w.minimize()"));

        let mv = gnome_move_script(&wins[0], 10, 20, 640, 480).unwrap();
        assert!(mv.contains("move_resize_frame(false, 10, 20, 640, 480)"));

        let wmctrl = "0x02a00003  0 3333 host Terminal Window\n";
        let xw = parse_wmctrl_lp(wmctrl);
        assert_eq!(xw.len(), 1);
        assert_eq!(xw[0].id, 0x02a00003);
        assert_eq!(xw[0].pid, 3333);
        assert_eq!(xw[0].title, "Terminal Window");
    }
}
