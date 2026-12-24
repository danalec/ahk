//! Hyprland IPC window, monitor, cursor, and selector helpers.

use ahk::desktop::{Monitor, WindowGeometry, WindowInfo};

use super::{CompositorWindow, bridge, escape_regex};
use super::json::{
    json_bool_field, json_float_field, json_int_field, json_int_pair, json_string_field,
    top_level_json_objects,
};

/// Parse `hyprctl -j monitors` into `(Monitor, focused)` entries.
pub fn parse_hyprland_monitors_json(raw: &str) -> Vec<(Monitor, bool)> {
    let mut out = Vec::new();
    for block in top_level_json_objects(raw) {
        let name = json_string_field(block, "name").unwrap_or_default();
        let x = json_int_field(block, "x").unwrap_or(0);
        let y = json_int_field(block, "y").unwrap_or(0);
        let width = json_int_field(block, "width").unwrap_or(0);
        let height = json_int_field(block, "height").unwrap_or(0);
        let scale = json_float_field(block, "scale").unwrap_or(1.0);
        let focused = json_bool_field(block, "focused").unwrap_or(false);
        if width > 0 && height > 0 {
            let dpi = (96.0 * scale.max(0.5)).round() as i64;
            let logical_w = ((width as f64) / scale.max(0.5)).round() as i64;
            let logical_h = ((height as f64) / scale.max(0.5)).round() as i64;
            out.push((
                Monitor {
                    name,
                    left: x,
                    top: y,
                    right: x + logical_w,
                    bottom: y + logical_h,
                    scale: dpi,
                },
                focused,
            ));
        }
    }
    out
}


pub(super) fn hyprland_selector(window: &WindowInfo) -> Option<String> {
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

