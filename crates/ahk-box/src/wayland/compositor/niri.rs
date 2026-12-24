//! Niri IPC window list parser.

use ahk::desktop::{WindowGeometry, WindowInfo};

use super::{CompositorWindow, bridge};
use super::json::{
    json_bool_field, json_int_field, json_int_pair, json_string_field, top_level_json_objects,
};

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

