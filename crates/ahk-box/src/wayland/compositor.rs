//! Wayland compositor IPC helpers for Hyprland, Sway, Niri, KDE KWin, GNOME
//! (via optional `org.ahk.GnomeBridge` extension or `org.gnome.Shell.Eval`),
//! and XWayland.
//!
//! Covers window listing (with PID, exe, geometry, opacity, pinned/sticky,
//! minimized/maximized, and borderless state), activation, moving/resizing,
//! opacity, always-on-top pinning (idempotent on Hyprland), minimize, maximize,
//! restore, hide/show, closing, borderless style toggling, title override,
//! focus disable, rounded corners, live cursor position/shape, and point hit-testing.

use ahk::desktop::{WindowGeometry, WindowInfo};
use std::process::Command;

use super::bridge;

/// Supported Linux Wayland compositors with IPC window-control channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compositor {
    Hyprland,
    Sway,
    Niri,
    KWin,
    Gnome,
}

/// Enriched window snapshot from a Wayland compositor's IPC channel.
#[derive(Debug, Clone)]
pub struct CompositorWindow {
    pub info: WindowInfo,
    pub geometry: Option<WindowGeometry>,
    pub pinned: Option<bool>,
    pub opacity: Option<i64>,
    pub minimized: bool,
    pub maximized: bool,
    pub borderless: Option<bool>,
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
        if std::env::var_os("NIRI_SOCKET").is_some() {
            return Some(Self::Niri);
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

/// List session windows with rich metadata (geometry, opacity, pinned, state).
pub fn list_windows_rich() -> Option<Result<Vec<CompositorWindow>, String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let output = Command::new("hyprctl").args(["-j", "clients"]).output();
            Some(match output {
                Ok(out) if out.status.success() => Ok(parse_hyprland_clients_rich(
                    &String::from_utf8_lossy(&out.stdout),
                )),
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
                    Ok(parse_sway_tree_rich(&String::from_utf8_lossy(&out.stdout)))
                }
                Ok(out) => Err(format!(
                    "swaymsg -t get_tree failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(err) => Err(format!("swaymsg could not be started: {err}")),
            })
        }
        Compositor::Niri => {
            let output = Command::new("niri").args(["msg", "-j", "windows"]).output();
            Some(match output {
                Ok(out) if out.status.success() => Ok(parse_niri_windows_rich(
                    &String::from_utf8_lossy(&out.stdout),
                )),
                Ok(out) => Err(format!(
                    "niri msg -j windows failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(err) => Err(format!("niri could not be started: {err}")),
            })
        }
        Compositor::KWin => kwin_list_windows_rich(),
        Compositor::Gnome => {
            // 1. Optional AHK GNOME Shell D-Bus bridge (works on GNOME 45-48 without unsafe-mode).
            if let Ok(raw) = call_gnome_bridge("ListWindows", &[]) {
                let windows = parse_gnome_windows_rich(&raw);
                if !windows.is_empty() {
                    return Some(Ok(windows));
                }
            }
            // 2. GNOME Shell Eval (when unsafe-mode / Eval extension is enabled).
            let js = "JSON.stringify(global.get_window_actors().map(a => { let w = a.meta_window; let r = w.get_frame_rect(); return { id: w.get_id(), title: w.get_title() || '', class: w.get_wm_class() || '', pid: w.get_pid(), active: w.has_focus(), x: r.x, y: r.y, width: r.width, height: r.height, minimized: w.minimized, maximized: w.get_maximized() !== 0, above: w.is_above(), opacity: a.get_opacity() }; }))";
            if let Ok(raw) = run_gnome_eval(js) {
                let windows = parse_gnome_windows_rich(&raw);
                if !windows.is_empty() {
                    return Some(Ok(windows));
                }
            }
            // 3. XWayland fallback via wmctrl.
            if std::env::var_os("DISPLAY").is_some()
                && let Ok(out) = Command::new("wmctrl").args(["-l", "-p", "-G"]).output()
                    && out.status.success() {
                        let windows = parse_wmctrl_lpg(&String::from_utf8_lossy(&out.stdout));
                        if !windows.is_empty() {
                            return Some(Ok(windows));
                        }
                    }
            None
        }
    }
}

/// List session windows via compositor IPC when `ext-foreign-toplevel-list-v1`
/// is unavailable (for example on Hyprland, Sway, Niri, KWin, or GNOME).
pub fn list_windows() -> Option<Result<Vec<WindowInfo>, String>> {
    Some(
        list_windows_rich()?
            .map(|list| list.into_iter().map(|w| w.info).collect()),
    )
}

fn matches_compositor_window(cw: &CompositorWindow, window: &WindowInfo) -> bool {
    if window.id > 0 && cw.info.id == window.id {
        return true;
    }
    if window.pid > 0
        && cw.info.pid == window.pid
        && (window.title.is_empty() || cw.info.title == window.title)
    {
        return true;
    }
    if !window.title.is_empty() && cw.info.title == window.title {
        return true;
    }
    if !window.class.is_empty() && cw.info.class.eq_ignore_ascii_case(&window.class) {
        return true;
    }
    false
}

fn find_rich_window(window: &WindowInfo) -> Option<CompositorWindow> {
    let list = list_windows_rich()?.ok()?;
    list.into_iter().find(|cw| matches_compositor_window(cw, window))
}

/// Query a window's screen rectangle via compositor IPC or XWayland `xwininfo`.
pub fn window_geometry(window: &WindowInfo) -> Option<WindowGeometry> {
    if let Some(cw) = find_rich_window(window)
        && let Some(geom) = cw.geometry {
            return Some(geom);
        }
    if std::env::var_os("DISPLAY").is_some() && window.id > 0
        && let Ok(out) = Command::new("xwininfo")
            .args(["-id", &window.id.to_string()])
            .output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let (mut x, mut y, mut w, mut h) = (None, None, None, None);
                for line in text.lines() {
                    let line = line.trim();
                    let num = |p: &str| line.strip_prefix(p).and_then(|r| r.trim().parse::<i64>().ok());
                    if let Some(v) = num("Absolute upper-left X:") { x = Some(v); }
                    if let Some(v) = num("Absolute upper-left Y:") { y = Some(v); }
                    if let Some(v) = num("Width:") { w = Some(v); }
                    if let Some(v) = num("Height:") { h = Some(v); }
                }
                if let (Some(x), Some(y), Some(width), Some(height)) = (x, y, w, h) {
                    return Some(WindowGeometry { x, y, width, height });
                }
            }
    None
}

/// Query a window's opacity (0..=255) via compositor IPC or XWayland.
pub fn window_opacity(window: &WindowInfo) -> Option<i64> {
    if let Some(cw) = find_rich_window(window)
        && let Some(alpha) = cw.opacity {
            return Some(alpha);
        }
    bridge::xwayland_get_opacity(window.id)
}

/// Set a foreign window's opacity (0..=255) via compositor IPC or XWayland.
pub fn set_window_opacity(window: &WindowInfo, alpha: i64) -> Option<Result<(), String>> {
    let clamped = alpha.clamp(0, 255);
    let frac = (clamped as f64) / 255.0;
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            let selector = hyprland_selector(window)?;
            let status = Command::new("hyprctl")
                .args(["dispatch", "setprop", &selector, "alpha", &format!("{frac:.3}")])
                .status();
            Some(status_result(status, "hyprctl could not set window alpha"))
        }
        Some(Compositor::Sway) => {
            let selector = sway_selector(window)?;
            let status = Command::new("swaymsg")
                .arg(format!("{selector} opacity {frac:.3}"))
                .status();
            Some(status_result(status, "swaymsg could not set window opacity"))
        }
        Some(Compositor::KWin) => {
            let js = kwin_script_for_action(window, KWinAction::Opacity(frac))?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            if call_gnome_bridge(
                "SetOpacity",
                &[&window.pid.to_string(), &window.title, &clamped.to_string()],
            )
            .is_ok()
            {
                return Some(Ok(()));
            }
            if let Some(js) = gnome_opacity_script(window, clamped)
                && run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_opacity(window.id, clamped));
            }
            None
        }
        Some(Compositor::Niri) | None => {
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_opacity(window.id, clamped));
            }
            None
        }
    }
}

/// Query whether a foreign window is pinned / always-on-top.
pub fn window_always_on_top(window: &WindowInfo) -> Option<bool> {
    if let Some(cw) = find_rich_window(window)
        && let Some(pinned) = cw.pinned {
            return Some(pinned);
        }
    bridge::xwayland_is_above(window.id)
}

/// Synthesize Win32 style (`extended == false`) or ex-style (`extended == true`)
/// bitmasks from real compositor window state.
pub fn window_style_bits(window: &WindowInfo, extended: bool) -> Option<i64> {
    let cw = find_rich_window(window)?;
    if extended {
        let mut ex: i64 = 0;
        if cw.pinned == Some(true) {
            ex |= 0x0000_0008; // WS_EX_TOPMOST
        }
        if cw.opacity.is_some_and(|a| a < 255) {
            ex |= 0x0008_0000; // WS_EX_LAYERED
        }
        Some(ex)
    } else {
        let mut bits: i64 = 0x1000_0000; // WS_VISIBLE
        if cw.minimized {
            bits |= 0x2000_0000; // WS_MINIMIZE
        }
        if cw.maximized {
            bits |= 0x0100_0000; // WS_MAXIMIZE
        }
        if cw.borderless != Some(true) {
            bits |= 0x00C0_0000 | 0x0004_0000; // WS_CAPTION | WS_THICKFRAME
        }
        Some(bits)
    }
}

/// Toggle borderless decorations (`-0xC00000` / `+0xC00000`) on a foreign window.
pub fn set_window_borderless(window: &WindowInfo, borderless: bool) -> Option<Result<(), String>> {
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            let selector = hyprland_selector(window)?;
            let flag = if borderless { "1" } else { "0" };
            let status = Command::new("hyprctl")
                .args(["dispatch", "setprop", &selector, "noborder", flag])
                .status();
            Some(status_result(status, "hyprctl could not change window border"))
        }
        Some(Compositor::Sway) => {
            let selector = sway_selector(window)?;
            let verb = if borderless { "border none" } else { "border normal" };
            let status = Command::new("swaymsg")
                .arg(format!("{selector} {verb}"))
                .status();
            Some(status_result(status, "swaymsg could not change window border"))
        }
        Some(Compositor::KWin) => {
            let js = kwin_script_for_action(window, KWinAction::Borderless(borderless))?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) | Some(Compositor::Niri) | None => {
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_borderless(window.id, borderless));
            }
            None
        }
    }
}

/// Set a foreign window's displayed title where the compositor or XWayland allows it.
pub fn set_window_title(window: &WindowInfo, title: &str) -> Option<Result<(), String>> {
    match Compositor::detect() {
        Some(Compositor::Sway) => {
            let selector = sway_selector(window)?;
            let escaped = title.replace('\\', "\\\\").replace('"', "\\\"");
            let status = Command::new("swaymsg")
                .arg(format!("{selector} title_format \"{escaped}\""))
                .status();
            Some(status_result(status, "swaymsg could not set window title_format"))
        }
        _ => {
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_title(window.id, title));
            }
            None
        }
    }
}

/// Enable or disable focus/input on a foreign window where supported (`nofocus` / `acceptsFocus`).
pub fn set_window_enabled(window: &WindowInfo, enabled: bool) -> Option<Result<(), String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let selector = hyprland_selector(window)?;
            let nofocus = if enabled { "0" } else { "1" };
            let status = Command::new("hyprctl")
                .args(["dispatch", "setprop", &selector, "nofocus", nofocus])
                .status();
            Some(status_result(status, "hyprctl could not change window nofocus"))
        }
        Compositor::KWin => {
            let js = kwin_script_for_action(window, KWinAction::NoFocus(!enabled))?;
            Some(run_kwin_script(&js))
        }
        _ => None,
    }
}

/// Apply a rounded-corner radius to a foreign window on Hyprland (`setprop rounding`).
pub fn set_window_rounding(window: &WindowInfo, radius: i64) -> Option<Result<(), String>> {
    if Compositor::detect()? != Compositor::Hyprland {
        return None;
    }
    let selector = hyprland_selector(window)?;
    let status = Command::new("hyprctl")
        .args([
            "dispatch",
            "setprop",
            &selector,
            "rounding",
            &radius.max(0).to_string(),
        ])
        .status();
    Some(status_result(status, "hyprctl could not set window rounding"))
}

/// Read the active keyboard layout name on Wayland without requiring X11/`setxkbmap`.
pub fn keyboard_layout_name() -> Option<String> {
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            if let Ok(out) = Command::new("hyprctl").args(["-j", "devices"]).output()
                && out.status.success() {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    if let Some(name) = json_string_field(&raw, "active_keymap")
                        && !name.is_empty() {
                            return Some(name);
                        }
                }
        }
        Some(Compositor::Sway) => {
            if let Ok(out) = Command::new("swaymsg").args(["-t", "get_inputs"]).output()
                && out.status.success() {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    if let Some(name) = json_string_field(&raw, "xkb_active_layout_name")
                        && !name.is_empty() {
                            return Some(name);
                        }
                }
        }
        Some(Compositor::Gnome) => {
            if let Ok(out) = Command::new("gsettings")
                .args(["get", "org.gnome.desktop.input-sources", "mru-sources"])
                .output()
                && out.status.success() {
                    let raw = String::from_utf8_lossy(&out.stdout);
                    // Format: `[('xkb', 'us'), ('xkb', 'de')]`
                    let mut quoted = raw.split('\'');
                    let _ = quoted.next();
                    let _kind = quoted.next();
                    let _ = quoted.next();
                    if let Some(layout) = quoted.next()
                        && !layout.is_empty() {
                            return Some(layout.to_string());
                        }
                }
        }
        _ => {}
    }
    if let Ok(layout) = std::env::var("XKB_DEFAULT_LAYOUT") {
        let first = layout.split(',').next().unwrap_or("").trim();
        if !first.is_empty() {
            return Some(first.to_string());
        }
    }
    if let Ok(out) = Command::new("localectl").arg("status").output()
        && out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed
                    .strip_prefix("X11 Layout:")
                    .or_else(|| trimmed.strip_prefix("VC Keymap:"))
                {
                    let first = rest.split(',').next().unwrap_or("").trim();
                    if !first.is_empty() && first != "(unset)" {
                        return Some(first.to_string());
                    }
                }
            }
        }
    if let Ok(text) = std::fs::read_to_string("/etc/vconsole.conf") {
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("KEYMAP=") {
                let val = rest.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

/// Query the live cursor position `(x, y)` via compositor IPC or XWayland.
pub fn cursor_position() -> Option<(i64, i64)> {
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            if let Ok(out) = Command::new("hyprctl").args(["-j", "cursorpos"]).output()
                && out.status.success()
                    && let Some(pos) =
                        parse_hyprland_cursorpos_json(&String::from_utf8_lossy(&out.stdout))
                    {
                        return Some(pos);
                    }
        }
        Some(Compositor::KWin) => {
            if let Ok(out) = Command::new("kdotool").arg("getmouselocation").output()
                && out.status.success()
                && let Some(pos) =
                    parse_kdotool_mouse_location(&String::from_utf8_lossy(&out.stdout))
            {
                return Some(pos);
            }
        }
        Some(Compositor::Gnome) => {
            if let Ok(raw) = call_gnome_bridge("GetCursorPos", &[])
                && let Some(pos) = parse_two_ints(&raw) {
                    return Some(pos);
                }
            if let Ok(raw) = run_gnome_eval("JSON.stringify(global.get_pointer().slice(0,2))")
                && let Some(pos) = parse_two_ints(&raw) {
                    return Some(pos);
                }
        }
        _ => {}
    }
    bridge::xwayland_query_pointer()
}

/// Parse `kdotool getmouselocation` output (`x:640 y:360 screen:0 ...` or fractional floats).
pub fn parse_kdotool_mouse_location(raw: &str) -> Option<(i64, i64)> {
    let mut x = None;
    let mut y = None;
    for token in raw.split_whitespace() {
        if let Some(rest) = token.strip_prefix("x:") {
            x = rest
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| v.round() as i64);
        } else if let Some(rest) = token.strip_prefix("y:") {
            y = rest
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| v.round() as i64);
        }
    }
    Some((x?, y?))
}

/// Query the live cursor shape on compositors that publish it (GNOME Bridge / Eval).
pub fn cursor_shape() -> Option<String> {
    if Compositor::detect() == Some(Compositor::Gnome) {
        if let Ok(raw) = call_gnome_bridge("GetCursorShape", &[])
            && let Some(hint) = extract_first_quoted(&raw) {
                return Some(bridge::ahk_cursor_name_from_hint(&hint).to_string());
            }
        let js = "(() => { const c = global.display.get_cursor(); for (const [k,v] of Object.entries(Meta.Cursor)) { if (v === c) return k.toLowerCase(); } return 'default'; })()";
        if let Ok(raw) = run_gnome_eval(js)
            && let Some(hint) = extract_first_quoted(&raw) {
                return Some(bridge::ahk_cursor_name_from_hint(&hint).to_string());
            }
    }
    None
}

/// Hit-test `(x, y)` against compositor window rectangles (preferring the active window).
pub fn window_at_point(x: i64, y: i64) -> Option<WindowInfo> {
    let list = list_windows_rich()?.ok()?;
    hit_test_windows(&list, x, y)
}

/// Pure hit-testing over `CompositorWindow` rectangles, preferring the active window.
pub fn hit_test_windows(windows: &[CompositorWindow], x: i64, y: i64) -> Option<WindowInfo> {
    let contains = |w: &CompositorWindow| -> bool {
        if w.minimized {
            return false;
        }
        let Some(g) = w.geometry else {
            return false;
        };
        g.width > 0 && g.height > 0 && x >= g.x && x < g.x + g.width && y >= g.y && y < g.y + g.height
    };
    windows
        .iter()
        .find(|w| w.info.active && contains(w))
        .or_else(|| windows.iter().find(|w| contains(w)))
        .map(|w| w.info.clone())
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
        Compositor::Niri => {
            let id = window.id;
            if id <= 0 {
                return None;
            }
            let status = Command::new("niri")
                .args(["msg", "action", "focus-window", "--id", &id.to_string()])
                .status();
            Some(status_result(status, "niri could not focus the window"))
        }
        Compositor::KWin => {
            let js = kwin_script_for_action(window, KWinAction::Activate)?;
            Some(run_kwin_script(&js))
        }
        Compositor::Gnome => {
            if call_gnome_bridge("Activate", &[&window.pid.to_string(), &window.title]).is_ok() {
                return Some(Ok(()));
            }
            if let Some(js) = gnome_script_for_action(window, "activate")
                && run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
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
        Some(Compositor::Niri) => {
            if window.id <= 0 {
                return None;
            }
            let id = window.id.to_string();
            let _ = Command::new("niri")
                .args(["msg", "action", "focus-window", "--id", &id])
                .status();
            let w_st = Command::new("niri")
                .args(["msg", "action", "set-window-width", &width.to_string()])
                .status();
            let h_st = Command::new("niri")
                .args(["msg", "action", "set-window-height", &height.to_string()])
                .status();
            Some(match (w_st, h_st) {
                (Ok(s1), Ok(s2)) if s1.success() && s2.success() => Ok(()),
                _ => Err("niri could not resize the window".to_string()),
            })
        }
        Some(Compositor::KWin) => {
            let js = kwin_script_for_action(window, KWinAction::Move { x, y, width, height })?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            if call_gnome_bridge(
                "MoveResize",
                &[
                    &window.pid.to_string(),
                    &window.title,
                    &x.to_string(),
                    &y.to_string(),
                    &width.to_string(),
                    &height.to_string(),
                ],
            )
            .is_ok()
            {
                return Some(Ok(()));
            }
            let js = gnome_move_script(window, x, y, width, height);
            if let Some(js) = js
                && run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            xwayland_move_window(window, x, y, width, height)
        }
        None => xwayland_move_window(window, x, y, width, height),
    }
}

/// Pin/unpin an external window (always-on-top) via compositor IPC or XWayland.
pub fn pin_window(window: &WindowInfo, on: bool) -> Option<Result<(), String>> {
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            // `hyprctl dispatch pin` is a toggle; check current state so `on` is idempotent.
            if let Some(current) = window_always_on_top(window)
                && current == on {
                    return Some(Ok(()));
                }
            let selector = hyprland_selector(window)?;
            let status = Command::new("hyprctl")
                .args(["dispatch", "pin", &selector])
                .status();
            Some(status_result(
                status,
                "hyprctl could not toggle pin on the window",
            ))
        }
        Some(Compositor::Sway) => {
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
        Some(Compositor::KWin) => {
            let js = kwin_script_for_action(window, KWinAction::Pin(on))?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            if call_gnome_bridge(
                "SetAbove",
                &[&window.pid.to_string(), &window.title, if on { "true" } else { "false" }],
            )
            .is_ok()
            {
                return Some(Ok(()));
            }
            let action = if on { "pin" } else { "unpin" };
            if let Some(js) = gnome_script_for_action(window, action)
                && run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
                }
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_above(window.id, on));
            }
            None
        }
        Some(Compositor::Niri) | None => {
            if std::env::var_os("DISPLAY").is_some() && window.id > 0 {
                return Some(bridge::xwayland_set_above(window.id, on));
            }
            None
        }
    }
}

/// Apply a state transition (`minimize`, `maximize`, `restore`, `close`, `hide`, `show`)
/// via compositor IPC or XWayland.
pub fn set_window_state(window: &WindowInfo, state: &str) -> Option<Result<(), String>> {
    let low = state.to_lowercase();
    match Compositor::detect() {
        Some(Compositor::Hyprland) => {
            let selector = hyprland_selector(window)?;
            let args: Vec<String> = match low.as_str() {
                "close" => vec!["dispatch".into(), "closewindow".into(), selector],
                "maximize" => vec!["dispatch".into(), "fullscreen".into(), "1".into()],
                "restore" => vec!["dispatch".into(), "fullscreen".into(), "0".into()],
                "minimize" | "hide" => vec![
                    "dispatch".into(),
                    "movetoworkspacesilent".into(),
                    format!("special:minimized,{selector}"),
                ],
                "show" => vec![
                    "dispatch".into(),
                    "movetoworkspacesilent".into(),
                    format!("e+0,{selector}"),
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
                "minimize" | "hide" => "move scratchpad",
                "show" => "scratchpad show",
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
        Some(Compositor::Niri) => {
            if window.id <= 0 {
                return None;
            }
            let id = window.id.to_string();
            let args: Vec<String> = match low.as_str() {
                "close" => vec!["msg".into(), "action".into(), "close-window".into(), "--id".into(), id],
                "activate" | "show" => {
                    vec!["msg".into(), "action".into(), "focus-window".into(), "--id".into(), id]
                }
                "maximize" => vec![
                    "msg".into(),
                    "action".into(),
                    "maximize-column".into(),
                ],
                "restore" => vec![
                    "msg".into(),
                    "action".into(),
                    "fullscreen-window".into(),
                    "--id".into(),
                    id,
                ],
                _ => return None,
            };
            let status = Command::new("niri").args(&args).status();
            Some(status_result(status, "niri could not change window state"))
        }
        Some(Compositor::KWin) => {
            let action = match low.as_str() {
                "close" => KWinAction::Close,
                "minimize" => KWinAction::Minimize,
                "maximize" => KWinAction::Maximize,
                "restore" => KWinAction::Restore,
                "hide" => KWinAction::Hide,
                "show" => KWinAction::Show,
                _ => return None,
            };
            let js = kwin_script_for_action(window, action)?;
            Some(run_kwin_script(&js))
        }
        Some(Compositor::Gnome) => {
            if call_gnome_bridge("SetState", &[&window.pid.to_string(), &window.title, &low]).is_ok()
            {
                return Some(Ok(()));
            }
            if let Some(js) = gnome_script_for_action(window, &low)
                && run_gnome_eval(&js).is_ok() {
                    return Some(Ok(()));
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
        if let Ok(s) = status
            && s.success() {
                return Some(Ok(()));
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
        "hide" => Command::new("xdotool").args(["windowunmap", &id]).status(),
        "show" => Command::new("xdotool").args(["windowmap", &id]).status(),
        "close" => Command::new("xdotool").args(["windowclose", &id]).status(),
        "maximize" => Command::new("wmctrl")
            .args(["-i", "-r", &id, "-b", "add,maximized_vert,maximized_horz"])
            .status(),
        "restore" => Command::new("wmctrl")
            .args(["-i", "-r", &id, "-b", "remove,maximized_vert,maximized_horz,hidden"])
            .status(),
        _ => return None,
    };
    if let Ok(s) = status
        && s.success() {
            return Some(Ok(()));
        }
    None
}

fn call_gnome_bridge(method: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("gdbus");
    cmd.args([
        "call",
        "--session",
        "--dest",
        bridge::GNOME_BRIDGE_DEST,
        "--object-path",
        bridge::GNOME_BRIDGE_PATH,
        "--method",
        &format!("{}.{method}", bridge::GNOME_BRIDGE_IFACE),
    ]);
    for a in args {
        cmd.arg(a);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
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
        "minimize" | "hide" => "w.minimize();",
        "maximize" => "w.maximize(Meta.MaximizeFlags.BOTH);",
        "restore" | "show" => "w.unmaximize(Meta.MaximizeFlags.BOTH); w.unminimize();",
        "close" => "w.delete(global.get_current_time());",
        "pin" => "w.make_above();",
        "unpin" => "w.unmake_above();",
        _ => return None,
    };
    Some(format!(
        "global.get_window_actors().forEach(a => {{ let w = a.meta_window; if ({cond}) {{ {body} }} }});"
    ))
}

pub fn gnome_opacity_script(window: &WindowInfo, alpha: i64) -> Option<String> {
    let cond = if window.pid > 0 {
        format!("w.get_pid() === {}", window.pid)
    } else if !window.title.is_empty() {
        format!("w.get_title() === {:?}", window.title)
    } else {
        return None;
    };
    let clamped = alpha.clamp(0, 255);
    Some(format!(
        "global.get_window_actors().forEach(a => {{ let w = a.meta_window; if ({cond}) {{ a.set_opacity({clamped}); }} }});"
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

pub fn parse_gnome_windows_rich(raw: &str) -> Vec<CompositorWindow> {
    let cleaned = if let Some(pos) = raw.find('[') {
        raw[pos..].replace("\\\"", "\"")
    } else {
        raw.to_string()
    };
    let mut out = Vec::new();
    for block in top_level_json_objects(&cleaned) {
        let id = json_int_field(block, "id").unwrap_or(0);
        let title = json_string_field(block, "title").unwrap_or_default();
        let class = json_string_field(block, "class").unwrap_or_default();
        let pid = json_int_field(block, "pid").unwrap_or(0);
        let active = json_bool_field(block, "active").unwrap_or(false);
        let geometry = match (
            json_int_field(block, "x"),
            json_int_field(block, "y"),
            json_int_field(block, "width"),
            json_int_field(block, "height"),
        ) {
            (Some(x), Some(y), Some(width), Some(height)) => Some(WindowGeometry { x, y, width, height }),
            _ => None,
        };
        let pinned = json_bool_field(block, "above");
        let opacity = json_int_field(block, "opacity");
        let minimized = json_bool_field(block, "minimized").unwrap_or(false);
        let maximized = json_bool_field(block, "maximized").unwrap_or(false);
        if !title.is_empty() || !class.is_empty() || pid > 0 {
            out.push(CompositorWindow {
                info: WindowInfo {
                    id,
                    title,
                    class,
                    active,
                    exe: bridge::exe_of_pid(pid),
                    pid,
                    text: String::new(),
                },
                geometry,
                pinned,
                opacity,
                minimized,
                maximized,
                borderless: None,
            });
        }
    }
    out
}

pub fn parse_gnome_windows_json(raw: &str) -> Vec<WindowInfo> {
    parse_gnome_windows_rich(raw).into_iter().map(|w| w.info).collect()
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
            exe: bridge::exe_of_pid(pid),
            pid,
            text: String::new(),
        });
    }
    out
}

pub fn parse_wmctrl_lpg(raw: &str) -> Vec<CompositorWindow> {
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
        let (
            Some(id_hex),
            Some(_desk),
            Some(pid_s),
            Some(x_s),
            Some(y_s),
            Some(w_s),
            Some(h_s),
            Some(_host),
        ) = (
            take_tok(),
            take_tok(),
            take_tok(),
            take_tok(),
            take_tok(),
            take_tok(),
            take_tok(),
            take_tok(),
        )
        else {
            continue;
        };
        let title = rest.trim();
        let id = i64::from_str_radix(id_hex.trim_start_matches("0x"), 16).unwrap_or(0);
        let pid = pid_s.parse::<i64>().unwrap_or(0);
        let geometry = match (
            x_s.parse::<i64>(),
            y_s.parse::<i64>(),
            w_s.parse::<i64>(),
            h_s.parse::<i64>(),
        ) {
            (Ok(x), Ok(y), Ok(width), Ok(height)) => Some(WindowGeometry { x, y, width, height }),
            _ => None,
        };
        out.push(CompositorWindow {
            info: WindowInfo {
                id,
                title: title.to_string(),
                class: String::new(),
                active: false,
                exe: bridge::exe_of_pid(pid),
                pid,
                text: String::new(),
            },
            geometry,
            pinned: None,
            opacity: None,
            minimized: false,
            maximized: false,
            borderless: None,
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
    Opacity(f64),
    Borderless(bool),
    NoFocus(bool),
    Minimize,
    Maximize,
    Restore,
    Hide,
    Show,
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
        KWinAction::Opacity(frac) => format!("w.opacity = {:.3};", frac.clamp(0.0, 1.0)),
        KWinAction::Borderless(on) => {
            format!("w.noBorder = {};", if on { "true" } else { "false" })
        }
        KWinAction::NoFocus(on) => {
            format!("w.skipTaskbar = {}; w.skipPager = {};", if on { "true" } else { "false" }, if on { "true" } else { "false" })
        }
        KWinAction::Minimize => "w.minimized = true;".to_string(),
        KWinAction::Maximize => "w.setMaximize(true, true);".to_string(),
        KWinAction::Restore => "w.minimized = false; w.setMaximize(false, false);".to_string(),
        KWinAction::Hide => "w.skipTaskbar = true; w.minimized = true;".to_string(),
        KWinAction::Show => "w.skipTaskbar = false; w.minimized = false; workspace.activeWindow = w;".to_string(),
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

/// Build a KWin 5/6 script that serializes all windows and delivers the JSON
/// payload back via `callDBus` to a transient listener.
pub fn kwin_list_script(service: &str, path: &str, iface: &str, method: &str) -> String {
    format!(
        "var list = workspace.windowList ? workspace.windowList() : workspace.clientList();\n\
         var active = workspace.activeWindow || workspace.activeClient;\n\
         var out = [];\n\
         for (var i = 0; i < list.length; i++) {{\n\
             var w = list[i];\n\
             var g = w.frameGeometry || {{x:0,y:0,width:0,height:0}};\n\
             out.push({{\n\
                 id: i + 1,\n\
                 title: w.caption || '',\n\
                 class: String(w.resourceClass || ''),\n\
                 pid: w.pid || 0,\n\
                 active: w === active,\n\
                 x: Math.round(g.x || 0),\n\
                 y: Math.round(g.y || 0),\n\
                 width: Math.round(g.width || 0),\n\
                 height: Math.round(g.height || 0),\n\
                 minimized: !!w.minimized,\n\
                 maximized: !!(w.maximizedVert || w.maximizedHorz),\n\
                 keepAbove: !!w.keepAbove,\n\
                 opacity: Math.round((w.opacity !== undefined ? w.opacity : 1.0) * 255),\n\
                 noBorder: !!w.noBorder\n\
             }});\n\
         }}\n\
         callDBus({service:?}, {path:?}, {iface:?}, {method:?}, JSON.stringify(out));\n"
    )
}

/// Parse JSON emitted by `kwin_list_script` into `CompositorWindow` rows.
pub fn parse_kwin_windows_rich(raw: &str) -> Vec<CompositorWindow> {
    let mut out = Vec::new();
    for block in top_level_json_objects(raw) {
        let id = json_int_field(block, "id").unwrap_or(0);
        let title = json_string_field(block, "title").unwrap_or_default();
        let class = json_string_field(block, "class").unwrap_or_default();
        let pid = json_int_field(block, "pid").unwrap_or(0);
        let active = json_bool_field(block, "active").unwrap_or(false);
        let geometry = match (
            json_int_field(block, "x"),
            json_int_field(block, "y"),
            json_int_field(block, "width"),
            json_int_field(block, "height"),
        ) {
            (Some(x), Some(y), Some(width), Some(height)) if width > 0 && height > 0 => {
                Some(WindowGeometry { x, y, width, height })
            }
            _ => None,
        };
        let pinned = json_bool_field(block, "keepAbove");
        let opacity = json_int_field(block, "opacity");
        let minimized = json_bool_field(block, "minimized").unwrap_or(false);
        let maximized = json_bool_field(block, "maximized").unwrap_or(false);
        let borderless = json_bool_field(block, "noBorder");
        if !title.is_empty() || !class.is_empty() || pid > 0 {
            out.push(CompositorWindow {
                info: WindowInfo {
                    id,
                    title,
                    class,
                    active,
                    exe: bridge::exe_of_pid(pid),
                    pid,
                    text: String::new(),
                },
                geometry,
                pinned,
                opacity,
                minimized,
                maximized,
                borderless,
            });
        }
    }
    out
}

fn kwin_list_windows_rich() -> Option<Result<Vec<CompositorWindow>, String>> {
    // Use python3 + Gio/DBus if available to catch KWin's callDBus reply cleanly.
    let pid = std::process::id();
    let svc = format!("org.ahk.KWinQuery{pid}");
    let js = kwin_list_script(&svc, "/reply", "org.ahk.KWinQuery", "Deliver");
    let script_path = std::env::temp_dir().join(format!("ahk-kwin-list-{pid}.js"));
    if std::fs::write(&script_path, &js).is_err() {
        return None;
    }
    let py = r#"
import sys, subprocess
from gi.repository import Gio, GLib

svc, path_js = sys.argv[1], sys.argv[2]
xml = '<node><interface name="org.ahk.KWinQuery"><method name="Deliver"><arg type="s" direction="in" name="payload"/></method></interface></node>'
loop = GLib.MainLoop()
result = [None]

def on_call(conn, sender, obj_path, iface, method, params, invocation):
    if method == 'Deliver':
        result[0] = params.unpack()[0]
        invocation.return_value(None)
        loop.quit()

def on_acquired(conn, name):
    node = Gio.DBusNodeInfo.new_for_xml(xml)
    conn.register_object('/reply', node.interfaces[0], on_call, None, None)
    subprocess.run(['gdbus','call','--session','--dest','org.kde.KWin','--object-path','/Scripting','--method','org.kde.kwin.Scripting.loadScript', path_js], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    subprocess.run(['gdbus','call','--session','--dest','org.kde.KWin','--object-path','/Scripting','--method','org.kde.kwin.Scripting.start'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

GLib.timeout_add(1500, lambda: (loop.quit(), False)[1])
own = Gio.bus_own_name(Gio.BusType.SESSION, svc, Gio.BusNameOwnerFlags.NONE, on_acquired, None, None)
loop.run()
Gio.bus_unown_name(own)
if result[0]:
    sys.stdout.write(result[0])
"#;
    let out = Command::new("python3")
        .args(["-c", py, &svc, &script_path.to_string_lossy()])
        .output();
    let _ = std::fs::remove_file(&script_path);
    match out {
        Ok(o) if o.status.success() && !o.stdout.is_empty() => {
            Some(Ok(parse_kwin_windows_rich(&String::from_utf8_lossy(&o.stdout))))
        }
        _ => None,
    }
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

/// Parse the JSON array returned by `hyprctl -j clients` into rich rows.
pub fn parse_hyprland_clients_rich(raw: &str) -> Vec<CompositorWindow> {
    let mut out = Vec::new();
    for (index, block) in top_level_json_objects(raw).into_iter().enumerate() {
        let id_counter: i64 = index as i64 + 1;
        let title = json_string_field(block, "title").unwrap_or_default();
        let class = json_string_field(block, "class").unwrap_or_default();
        let pid = json_int_field(block, "pid").unwrap_or(0);
        let focus_id = json_int_field(block, "focusHistoryID").unwrap_or(-1);
        let addr_id = json_string_field(block, "address")
            .and_then(|a| i64::from_str_radix(a.trim_start_matches("0x"), 16).ok())
            .unwrap_or(id_counter);
        let geometry = match (json_int_pair(block, "at"), json_int_pair(block, "size")) {
            (Some((x, y)), Some((width, height))) => Some(WindowGeometry { x, y, width, height }),
            _ => None,
        };
        let pinned = json_bool_field(block, "pinned");
        let minimized = json_bool_field(block, "hidden").unwrap_or(false);
        let maximized = json_int_field(block, "fullscreen").is_some_and(|v| v > 0);
        if !title.is_empty() || !class.is_empty() || pid > 0 {
            out.push(CompositorWindow {
                info: WindowInfo {
                    id: addr_id,
                    title,
                    class,
                    active: focus_id == 0,
                    exe: bridge::exe_of_pid(pid),
                    pid,
                    text: String::new(),
                },
                geometry,
                pinned,
                opacity: None,
                minimized,
                maximized,
                borderless: None,
            });
        }
    }
    out
}

/// Parse the JSON array returned by `hyprctl -j clients` into `WindowInfo` rows.
pub fn parse_hyprland_clients_json(raw: &str) -> Vec<WindowInfo> {
    parse_hyprland_clients_rich(raw)
        .into_iter()
        .map(|w| w.info)
        .collect()
}

/// Parse `hyprctl -j cursorpos` JSON (`{"x": 123, "y": 456}`).
pub fn parse_hyprland_cursorpos_json(raw: &str) -> Option<(i64, i64)> {
    Some((json_int_field(raw, "x")?, json_int_field(raw, "y")?))
}

/// Parse `niri msg -j windows` JSON array into rich rows.
pub fn parse_niri_windows_rich(raw: &str) -> Vec<CompositorWindow> {
    let mut out = Vec::new();
    for block in top_level_json_objects(raw) {
        let id = json_int_field(block, "id").unwrap_or(0);
        let title = json_string_field(block, "title").unwrap_or_default();
        let class = json_string_field(block, "app_id").unwrap_or_default();
        let pid = json_int_field(block, "pid").unwrap_or(0);
        let active = json_bool_field(block, "is_focused").unwrap_or(false);
        let geometry = json_int_pair(block, "window_size").map(|(width, height)| WindowGeometry {
            x: 0,
            y: 0,
            width,
            height,
        });
        if !title.is_empty() || !class.is_empty() || pid > 0 || id > 0 {
            out.push(CompositorWindow {
                info: WindowInfo {
                    id,
                    title,
                    class,
                    active,
                    exe: bridge::exe_of_pid(pid),
                    pid,
                    text: String::new(),
                },
                geometry,
                pinned: None,
                opacity: None,
                minimized: false,
                maximized: false,
                borderless: None,
            });
        }
    }
    out
}

/// Parse the JSON tree returned by `swaymsg -t get_tree` into rich rows.
pub fn parse_sway_tree_rich(raw: &str) -> Vec<CompositorWindow> {
    let mut out = Vec::new();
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
                    if let Some(pid) = json_int_field(block, "pid")
                        && pid > 0
                            && !block.contains("\"nodes\": [{")
                            && !block.contains("\"nodes\":[{")
                        {
                            let id = json_int_field(block, "id").unwrap_or(pid);
                            let title = json_string_field(block, "name").unwrap_or_default();
                            let class = json_string_field(block, "app_id")
                                .or_else(|| json_string_field(block, "class"))
                                .unwrap_or_default();
                            let active = json_bool_field(block, "focused").unwrap_or(false);
                            let geometry = json_rect_object(block, "rect");
                            let pinned = json_bool_field(block, "sticky");
                            let opacity = json_float_field(block, "opacity")
                                .map(|f| (f.clamp(0.0, 1.0) * 255.0).round() as i64);
                            let borderless = json_string_field(block, "border")
                                .map(|b| b.eq_ignore_ascii_case("none"));
                            let minimized = json_bool_field(block, "visible") == Some(false);
                            let maximized = json_int_field(block, "fullscreen_mode").is_some_and(|v| v > 0);
                            out.push(CompositorWindow {
                                info: WindowInfo {
                                    id,
                                    title,
                                    class,
                                    active,
                                    exe: bridge::exe_of_pid(pid),
                                    pid,
                                    text: String::new(),
                                },
                                geometry,
                                pinned,
                                opacity,
                                minimized,
                                maximized,
                                borderless,
                            });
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
    parse_sway_tree_rich(raw)
        .into_iter()
        .map(|w| w.info)
        .collect()
}

fn top_level_json_objects(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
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
                if depth == 0
                    && let Some(s) = start.take() {
                        out.push(&raw[s..=idx]);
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

fn json_float_field(block: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-' && c != '.')
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

fn json_int_pair(block: &str, key: &str) -> Option<(i64, i64)> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('[')?;
    let end = rest.find(']')?;
    let mut nums = rest[..end]
        .split(',')
        .filter_map(|p| p.trim().parse::<i64>().ok());
    Some((nums.next()?, nums.next()?))
}

fn json_rect_object(block: &str, key: &str) -> Option<WindowGeometry> {
    let needle = format!("\"{key}\"");
    let pos = block.find(&needle)?;
    let rest = block[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('{')?;
    let end = rest.find('}')?;
    let inner = &rest[..end];
    Some(WindowGeometry {
        x: json_int_field(inner, "x")?,
        y: json_int_field(inner, "y")?,
        width: json_int_field(inner, "width")?,
        height: json_int_field(inner, "height")?,
    })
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

fn parse_two_ints(raw: &str) -> Option<(i64, i64)> {
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_digit() || (ch == '-' && cur.is_empty()) {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<i64>() {
                nums.push(v);
            }
            cur.clear();
        }
    }
    if !cur.is_empty()
        && let Ok(v) = cur.parse::<i64>() {
            nums.push(v);
        }
    if nums.len() >= 2 {
        Some((nums[0], nums[1]))
    } else {
        None
    }
}

fn extract_first_quoted(raw: &str) -> Option<String> {
    let quote = if raw.contains('\'') { '\'' } else { '"' };
    raw.split(quote).nth(1).map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_clients_json_with_geometry_and_pin() {
        let json = r#"[
            {"address": "0x55a1", "title": "Editor", "class": "code", "pid": 1234, "focusHistoryID": 0, "at": [10, 20], "size": [1280, 720], "pinned": true, "hidden": false, "fullscreen": 0},
            {"address": "0x55a2", "title": "Terminal", "class": "kitty", "pid": 5678, "focusHistoryID": 1, "at": [100, 200], "size": [600, 400], "pinned": false, "hidden": false, "fullscreen": 1}
        ]"#;
        let wins = parse_hyprland_clients_rich(json);
        assert_eq!(wins.len(), 2);
        assert_eq!(wins[0].info.title, "Editor");
        assert_eq!(wins[0].info.class, "code");
        assert_eq!(wins[0].info.pid, 1234);
        assert!(wins[0].info.active);
        assert_eq!(wins[0].info.id, 0x55a1);
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 10, y: 20, width: 1280, height: 720 })
        );
        assert_eq!(wins[0].pinned, Some(true));
        assert!(!wins[0].maximized);
        assert!(wins[1].maximized);

        // Hit-test prefers active window on overlap
        let hit = hit_test_windows(&wins, 150, 250).unwrap();
        assert_eq!(hit.title, "Editor");
    }

    #[test]
    fn parses_sway_tree_json_with_rect_opacity_sticky_border() {
        let json = r#"{"id": 1, "nodes": [{"id": 42, "name": "Firefox", "app_id": "firefox", "pid": 9001, "focused": true, "sticky": true, "opacity": 0.8, "border": "none", "rect": {"x": 5, "y": 15, "width": 1000, "height": 800}, "nodes": []}]}"#;
        let wins = parse_sway_tree_rich(json);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].info.id, 42);
        assert_eq!(wins[0].info.title, "Firefox");
        assert_eq!(wins[0].pinned, Some(true));
        assert_eq!(wins[0].opacity, Some(204));
        assert_eq!(wins[0].borderless, Some(true));
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 5, y: 15, width: 1000, height: 800 })
        );
    }

    #[test]
    fn parses_niri_and_kwin_and_cursorpos_json() {
        let niri = r#"[{"id": 7, "title": "Alacritty", "app_id": "Alacritty", "pid": 4444, "is_focused": true, "layout": {"window_size": [900, 600]}}]"#;
        let nw = parse_niri_windows_rich(niri);
        assert_eq!(nw.len(), 1);
        assert_eq!(nw[0].info.id, 7);
        assert!(nw[0].info.active);
        assert_eq!(nw[0].geometry.unwrap().width, 900);

        let kwin = r#"[{"id": 1, "title": "Dolphin", "class": "dolphin", "pid": 7777, "active": true, "x": 10, "y": 20, "width": 800, "height": 500, "minimized": false, "maximized": true, "keepAbove": true, "opacity": 200, "noBorder": true}]"#;
        let kw = parse_kwin_windows_rich(kwin);
        assert_eq!(kw.len(), 1);
        assert_eq!(kw[0].pinned, Some(true));
        assert_eq!(kw[0].opacity, Some(200));
        assert_eq!(kw[0].borderless, Some(true));
        assert!(kw[0].maximized);

        assert_eq!(
            parse_hyprland_cursorpos_json(r#"{"x": 412, "y": 889}"#),
            Some((412, 889))
        );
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
        let op = kwin_script_for_action(&win, KWinAction::Opacity(0.5)).unwrap();
        assert!(op.contains("w.opacity = 0.500"));
        let nb = kwin_script_for_action(&win, KWinAction::Borderless(true)).unwrap();
        assert!(nb.contains("w.noBorder = true"));
    }

    #[test]
    fn parses_gnome_windows_json_and_wmctrl_and_generates_gnome_scripts() {
        let raw = r#"(true, '[{"id":101,"title":"Files","class":"org.gnome.Nautilus","pid":2222,"active":true,"x":30,"y":40,"width":700,"height":500,"above":true,"opacity":180}]')"#;
        let wins = parse_gnome_windows_rich(raw);
        assert_eq!(wins.len(), 1);
        assert_eq!(wins[0].info.id, 101);
        assert_eq!(wins[0].info.title, "Files");
        assert_eq!(wins[0].pinned, Some(true));
        assert_eq!(wins[0].opacity, Some(180));
        assert_eq!(
            wins[0].geometry,
            Some(WindowGeometry { x: 30, y: 40, width: 700, height: 500 })
        );

        let script = gnome_script_for_action(&wins[0].info, "minimize").unwrap();
        assert!(script.contains("w.get_pid() === 2222"));
        assert!(script.contains("w.minimize()"));

        let op = gnome_opacity_script(&wins[0].info, 128).unwrap();
        assert!(op.contains("a.set_opacity(128)"));

        let mv = gnome_move_script(&wins[0].info, 10, 20, 640, 480).unwrap();
        assert!(mv.contains("move_resize_frame(false, 10, 20, 640, 480)"));

        let wmctrl = "0x02a00003  0 3333 host Terminal Window\n";
        let xw = parse_wmctrl_lp(wmctrl);
        assert_eq!(xw.len(), 1);
        assert_eq!(xw[0].id, 0x02a00003);
        assert_eq!(xw[0].pid, 3333);
        assert_eq!(xw[0].title, "Terminal Window");

        assert_eq!(
            parse_kdotool_mouse_location("x:640 y:360 screen:0 window:12345\n"),
            Some((640, 360))
        );
        assert_eq!(
            parse_kdotool_mouse_location("x:1280.4 y:719.6"),
            Some((1280, 720))
        );
        assert_eq!(parse_kdotool_mouse_location("invalid"), None);
    }
}
