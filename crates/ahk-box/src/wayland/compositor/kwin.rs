//! KDE KWin D-Bus scripting, window list, keyboard layout, and kdotool helpers.

use std::process::Command;

use ahk::desktop::{WindowGeometry, WindowInfo};

use super::{CompositorWindow, bridge};
use super::json::{json_bool_field, json_int_field, json_string_field, top_level_json_objects};

/// Parse KDE Plasma's `kxkbrc` INI (`LayoutList=us,de`) for the primary layout.
pub fn parse_kxkbrc_layouts(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.trim().strip_prefix("LayoutList=") {
            let first = rest.split(',').next()?.trim();
            if !first.is_empty() {
                return Some(first.to_string());
            }
        }
    }
    None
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

pub(super) fn kwin_list_windows_rich() -> Option<Result<Vec<CompositorWindow>, String>> {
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

pub(super) fn run_kwin_script(js: &str) -> Result<(), String> {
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

