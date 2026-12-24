//! Sway IPC window, output, and selector helpers.

use ahk::desktop::{Monitor, WindowInfo};

use super::{CompositorWindow, bridge};
use super::json::{
    json_bool_field, json_float_field, json_int_field, json_rect_object, json_string_field,
    top_level_json_objects,
};

/// Parse `swaymsg -t get_outputs` into `(Monitor, focused)` entries.
pub fn parse_sway_outputs_json(raw: &str) -> Vec<(Monitor, bool)> {
    let mut out = Vec::new();
    for block in top_level_json_objects(raw) {
        if json_bool_field(block, "active") == Some(false) {
            continue;
        }
        let name = json_string_field(block, "name").unwrap_or_default();
        let Some(rect) = json_rect_object(block, "rect") else {
            continue;
        };
        let scale = json_float_field(block, "scale").unwrap_or(1.0);
        let focused = json_bool_field(block, "focused").unwrap_or(false);
        if rect.width > 0 && rect.height > 0 {
            out.push((
                Monitor {
                    name,
                    left: rect.x,
                    top: rect.y,
                    right: rect.x + rect.width,
                    bottom: rect.y + rect.height,
                    scale: (96.0 * scale.max(0.5)).round() as i64,
                },
                focused,
            ));
        }
    }
    out
}


pub(super) fn sway_selector(window: &WindowInfo) -> Option<String> {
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

