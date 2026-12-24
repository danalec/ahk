//! Wayland compositor IPC helpers for Hyprland, Sway, Niri, KDE KWin, GNOME
//! (via optional `org.ahk.GnomeBridge` extension or `org.gnome.Shell.Eval`),
//! and XWayland.
//!
//! Covers window listing (with PID, exe, geometry, opacity, pinned/sticky,
//! minimized/maximized, and borderless state), activation, moving/resizing,
//! opacity, always-on-top pinning (idempotent on Hyprland), minimize, maximize,
//! restore, hide/show, closing, borderless style toggling, title override,
//! focus disable, rounded corners, live cursor position/shape, and point hit-testing.

use ahk::desktop::{Monitor, WindowGeometry, WindowInfo};
use std::process::Command;

use super::bridge;

mod gnome;
mod hyprland;
mod json;
mod kwin;
mod niri;
mod sway;
#[cfg(test)]
mod tests;

pub use gnome::{
    gnome_move_script, gnome_opacity_script, gnome_script_for_action, parse_gnome_windows_json,
    parse_gnome_windows_rich,
};
pub use hyprland::{
    parse_hyprland_clients_json, parse_hyprland_clients_rich, parse_hyprland_cursorpos_json,
    parse_hyprland_monitors_json,
};
pub use kwin::{
    KWinAction, kwin_list_script, kwin_script_for_action, parse_kdotool_mouse_location,
    parse_kwin_windows_rich, parse_kxkbrc_layouts,
};
pub use niri::parse_niri_windows_rich;
pub use sway::{parse_sway_outputs_json, parse_sway_tree_json, parse_sway_tree_rich};

use gnome::{call_gnome_bridge, run_gnome_eval};
use hyprland::hyprland_selector;
use json::{
    extract_first_quoted, json_float_field, json_rect_object, json_string_field, parse_two_ints,
    top_level_json_objects,
};
use kwin::{kwin_list_windows_rich, run_kwin_script};
use sway::sway_selector;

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
    if let Some(home) = std::env::var_os("HOME") {
        let cosmic_xkb = std::path::Path::new(&home)
            .join(".config/cosmic/com.system76.CosmicComp/v1/xkb_config");
        if let Ok(text) = std::fs::read_to_string(cosmic_xkb)
            && let Some(layout) = parse_cosmic_xkb_config(&text)
        {
            return Some(layout);
        }
    }
    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    if let Some(root) = config_root
        && let Ok(text) = std::fs::read_to_string(root.join("kxkbrc"))
        && let Some(layout) = parse_kxkbrc_layouts(&text)
    {
        return Some(layout);
    }
    None
}

/// Parse COSMIC's RON `xkb_config` (`layout: "us,..."`) to extract the first active layout.
pub fn parse_cosmic_xkb_config(raw: &str) -> Option<String> {
    let idx = raw.find("layout:")?;
    let after = raw[idx + "layout:".len()..].trim_start();
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = after[1..].find(quote)?;
    let first = after[1..1 + end].split(',').next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}




fn compositor_monitors_with_focus() -> Option<Result<Vec<(Monitor, bool)>, String>> {
    match Compositor::detect()? {
        Compositor::Hyprland => {
            let out = Command::new("hyprctl").args(["-j", "monitors"]).output();
            Some(match out {
                Ok(o) if o.status.success() => {
                    Ok(parse_hyprland_monitors_json(&String::from_utf8_lossy(&o.stdout)))
                }
                Ok(o) => Err(format!(
                    "hyprctl -j monitors failed: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                )),
                Err(e) => Err(format!("hyprctl could not be started: {e}")),
            })
        }
        Compositor::Sway => {
            let out = Command::new("swaymsg").args(["-t", "get_outputs"]).output();
            Some(match out {
                Ok(o) if o.status.success() => {
                    Ok(parse_sway_outputs_json(&String::from_utf8_lossy(&o.stdout)))
                }
                Ok(o) => Err(format!(
                    "swaymsg -t get_outputs failed: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                )),
                Err(e) => Err(format!("swaymsg could not be started: {e}")),
            })
        }
        Compositor::Niri => {
            let focused_name = Command::new("niri")
                .args(["msg", "-j", "focused-output"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| json_string_field(&String::from_utf8_lossy(&o.stdout), "name"));
            let out = Command::new("niri").args(["msg", "-j", "outputs"]).output();
            Some(match out {
                Ok(o) if o.status.success() => {
                    let raw = String::from_utf8_lossy(&o.stdout);
                    let mut list = Vec::new();
                    for block in top_level_json_objects(&raw) {
                        let name = json_string_field(block, "name").unwrap_or_default();
                        let Some(logical) = json_rect_object(block, "logical") else {
                            continue;
                        };
                        let scale = json_float_field(block, "scale").unwrap_or(1.0);
                        let is_focused = focused_name
                            .as_ref()
                            .is_some_and(|f| !f.is_empty() && f == &name);
                        list.push((
                            Monitor {
                                name,
                                left: logical.x,
                                top: logical.y,
                                right: logical.x + logical.width,
                                bottom: logical.y + logical.height,
                                scale: (96.0 * scale.max(0.5)).round() as i64,
                            },
                            is_focused,
                        ));
                    }
                    Ok(list)
                }
                Ok(o) => Err(format!(
                    "niri msg -j outputs failed: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                )),
                Err(e) => Err(format!("niri could not be started: {e}")),
            })
        }
        _ => None,
    }
}

/// Fallback monitor listing via compositor IPC when `wl_output` is unavailable.
pub fn list_monitors() -> Option<Result<Vec<Monitor>, String>> {
    Some(
        compositor_monitors_with_focus()?
            .map(|list| list.into_iter().map(|(m, _)| m).collect()),
    )
}

/// 1-based index of the compositor's focused/primary monitor inside `monitors`.
pub fn primary_monitor_index(monitors: &[Monitor]) -> Option<usize> {
    let entries = compositor_monitors_with_focus()?.ok()?;
    let focused_name = entries
        .into_iter()
        .find(|(_, focused)| *focused)
        .map(|(m, _)| m.name)?;
    if focused_name.is_empty() {
        return None;
    }
    monitors
        .iter()
        .position(|m| m.name == focused_name)
        .map(|idx| idx + 1)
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
                "maximize" => {
                    let already = find_rich_window(window).is_some_and(|cw| cw.maximized);
                    if already {
                        return Some(Ok(()));
                    }
                    vec!["msg".into(), "action".into(), "focus-window".into(), "--id".into(), id]
                }
                "fullscreen" => vec![
                    "msg".into(),
                    "action".into(),
                    "fullscreen-window".into(),
                    "--id".into(),
                    id,
                ],
                "restore" => {
                    let is_max = find_rich_window(window).is_some_and(|cw| cw.maximized);
                    if is_max {
                        let _ = Command::new("niri")
                            .args(["msg", "action", "focus-window", "--id", &id])
                            .status();
                        vec!["msg".into(), "action".into(), "maximize-column".into()]
                    } else {
                        vec![
                            "msg".into(),
                            "action".into(),
                            "fullscreen-window".into(),
                            "--id".into(),
                            id,
                        ]
                    }
                }
                _ => return None,
            };
            let status = Command::new("niri").args(&args).status();
            if low == "maximize" && matches!(status, Ok(ref s) if s.success()) {
                let st2 = Command::new("niri")
                    .args(["msg", "action", "maximize-column"])
                    .status();
                return Some(status_result(st2, "niri could not maximize window"));
            }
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






