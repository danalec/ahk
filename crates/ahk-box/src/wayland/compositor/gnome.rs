//! GNOME Shell bridge / Eval scripting and window list parser.

use std::process::Command;

use ahk::desktop::{WindowGeometry, WindowInfo};

use super::{CompositorWindow, bridge};
use super::json::{json_bool_field, json_int_field, json_string_field, top_level_json_objects};

pub(super) fn call_gnome_bridge(method: &str, args: &[&str]) -> Result<String, String> {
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

pub(super) fn run_gnome_eval(js: &str) -> Result<String, String> {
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

