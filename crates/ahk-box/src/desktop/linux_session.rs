//! Linux/Wayland/XWayland session, cursor, capture, and window-matching helpers.

use super::*;

#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd")),
    allow(dead_code)
)]
/// The name of the shape of the cursor, with the name of the dialect.
///
/// The names of the X server are the ones of the font of the cursor, and
/// the names of the dialect are the ones of the Windows: the "left_ptr" of
/// the X server is the "Arrow" of the dialect, and the "xterm" is the
/// "IBeam" of it.
///
/// Measured on the binary of v2.0.19: the `A_Cursor` answers the name of
/// the shape -- "IBeam" for the shape of a field of text.
///
/// WHY it is here and not in the module of the X11: the table is text, and
/// the suite reads it on every host.
pub(crate) fn the_shape_of_the_cursor(name: &str) -> Option<&'static str> {
    match name {
        // The server has no name for the cursor of the pointer, and the
        // shape of it is not a thing that the tree can name.
        "" => None,
        "left_ptr" | "default" | "arrow" => Some("Arrow"),
        "xterm" | "text" | "ibeam" => Some("IBeam"),
        "watch" | "wait" => Some("Wait"),
        "left_ptr_watch" | "progress" => Some("AppStarting"),
        "crosshair" | "cross" => Some("Cross"),
        "hand2" | "pointer" | "hand" => Some("Hand"),
        "not-allowed" | "crossed_circle" => Some("No"),
        "fleur" | "move" | "all-scroll" => Some("SizeAll"),
        "sb_v_double_arrow" | "ns-resize" => Some("SizeNS"),
        "sb_h_double_arrow" | "ew-resize" => Some("SizeWE"),
        "top_left_corner" | "nwse-resize" => Some("SizeNWSE"),
        "top_right_corner" | "nesw-resize" => Some("SizeNESW"),
        "question_arrow" | "help" => Some("Help"),
        _ => Some("Unknown"),
    }
}

/// The reason of a server that has no name for the cursor of the pointer.
///
/// WHY it is here and not in the two places: the backend of the X11 and the
/// one of the box say the same thing, and a reason that is written twice is
/// a reason that drifts.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd")),
    allow(dead_code)
)]
pub(crate) const THE_X_SERVER_HAS_NO_NAME: &str = "the X server has no name for the cursor of the pointer: the shape of it is a thing that the server draws.";

/// Query the current X11/XWayland cursor name via shared `libXfixes` loader when `DISPLAY` is set.
#[cfg(target_os = "linux")]
pub(super) fn linux_xfixes_cursor_shape() -> Result<Option<String>, String> {
    let raw_name = crate::x11::ffi::xlib::xfixes_cursor_name()?.unwrap_or_default();
    Ok(the_shape_of_the_cursor(&raw_name).map(|shape| shape.to_string()))
}

/// Read the usable monitor work area from Hyprland, Sway, or X11/XWayland `_NET_WORKAREA`.
#[cfg(target_os = "linux")]
pub(super) fn linux_monitor_work_area(monitor: usize) -> Option<(i64, i64, i64, i64)> {
    // 1. Hyprland (`hyprctl monitors -j`): x, y, width, height, reserved: [L, T, R, B]
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        && let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut rects = Vec::new();
                for block in text.split("\"id\":") {
                    let Some(x) = the_number_in(block, "\"x\": ") else {
                        continue;
                    };
                    let Some(y) = the_number_in(block, "\"y\": ") else {
                        continue;
                    };
                    let Some(w) = the_number_in(block, "\"width\": ") else {
                        continue;
                    };
                    let Some(h) = the_number_in(block, "\"height\": ") else {
                        continue;
                    };
                    let (mut rl, mut rt, mut rr, mut rb) = (0i64, 0i64, 0i64, 0i64);
                    if let Some(pos) = block.find("\"reserved\": [") {
                        let tail = &block[pos + 13..];
                        if let Some(end) = tail.find(']') {
                            let nums: Vec<i64> = tail[..end]
                                .split(',')
                                .filter_map(|s| s.trim().parse::<i64>().ok())
                                .collect();
                            if nums.len() == 4 {
                                rl = nums[0];
                                rt = nums[1];
                                rr = nums[2];
                                rb = nums[3];
                            }
                        }
                    }
                    rects.push((x + rl, y + rt, x + w - rr, y + h - rb));
                }
                if let Some(&area) = rects.get(monitor.saturating_sub(1)) {
                    return Some(area);
                }
            }
    // 2. X11 / XWayland `_NET_WORKAREA` via `xprop`
    if std::env::var_os("DISPLAY").is_some()
        && let Ok(out) = Command::new("xprop")
            .args(["-root", "-notype", "_NET_WORKAREA"])
            .output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some((_, rhs)) = text.split_once('=') {
                    let nums: Vec<i64> = rhs
                        .split(',')
                        .filter_map(|s| s.trim().parse::<i64>().ok())
                        .collect();
                    let base = monitor.saturating_sub(1) * 4;
                    if base + 3 < nums.len() {
                        let (x, y, w, h) = (nums[base], nums[base + 1], nums[base + 2], nums[base + 3]);
                        return Some((x, y, x + w, y + h));
                    } else if nums.len() >= 4 {
                        return Some((nums[0], nums[1], nums[0] + nums[2], nums[1] + nums[3]));
                    }
                }
            }
    None
}

/// Capture the Linux screen (or a region) trying `grim` (wlroots/Hyprland/Sway/COSMIC),
/// then `spectacle` (KDE Plasma), `gnome-screenshot` (GNOME), `xdg-desktop-portal`
/// Screenshot D-Bus, and `import` (ImageMagick X11/XWayland). When a full-screen
/// backend is used with a requested region, the PNG is cropped in-process.
#[cfg(not(target_os = "macos"))]
pub(super) fn linux_capture_screen(
    path: &std::path::Path,
    region: Option<(i64, i64, i64, i64)>,
) -> Result<(), String> {
    let dest = path.to_string_lossy().to_string();
    // 1. `grim` (wlroots, Hyprland, Sway, COSMIC) — supports native `-g` region crop.
    let mut grim = Command::new("grim");
    if let Some((x, y, w, h)) = region {
        grim.arg("-g").arg(format!("{x},{y} {w}x{h}"));
    }
    grim.arg(&dest);
    if let Ok(out) = grim.output()
        && out.status.success() && path.exists() {
            return Ok(());
        }

    // 2. KDE Plasma `spectacle -b -n -f -o <path>` (headless background fullscreen).
    if let Ok(out) = Command::new("spectacle")
        .args(["-b", "-n", "-f", "-o", &dest])
        .output()
        && out.status.success() && path.exists() {
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 3. GNOME `gnome-screenshot -f <path>`.
    if let Ok(out) = Command::new("gnome-screenshot")
        .args(["-f", &dest])
        .output()
        && out.status.success() && path.exists() {
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 4. Universal `xdg-desktop-portal` Screenshot (`org.freedesktop.portal.Screenshot`).
    if let Ok(portal_path) = capture_via_xdg_portal()
        && std::fs::copy(&portal_path, path).is_ok() {
            let _ = std::fs::remove_file(&portal_path);
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 5. X11/XWayland ImageMagick `import -window root`.
    if std::env::var_os("DISPLAY").is_some() {
        let mut import = Command::new("import");
        import.args(["-window", "root"]);
        if let Some((x, y, w, h)) = region {
            import.args(["-crop", &format!("{w}x{h}+{x}+{y}")]);
        }
        import.arg(&dest);
        if let Ok(out) = import.output()
            && out.status.success() && path.exists() {
                return Ok(());
            }
    }

    Err("no Linux screenshot tool succeeded (tried grim, spectacle, gnome-screenshot, xdg-desktop-portal, import)".to_string())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn is_empty_wayland_clipboard_stderr(stderr: &str) -> bool {
    let low = stderr.to_ascii_lowercase();
    low.contains("nothing is copied")
        || low.contains("no selection")
        || low.contains("selection is empty")
}

#[cfg(not(target_os = "macos"))]
pub(super) fn pipe_text_to_clipboard(cmd: &mut Command, text: &str) -> Result<String, (bool, String)> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            (
                error.kind() == std::io::ErrorKind::NotFound,
                error.to_string(),
            )
        })?;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| (false, "the tool of the clipboard takes no input".to_string()))?;
    let _ = input.write_all(text.as_bytes());
    drop(input);
    let status = child
        .wait()
        .map_err(|error| (false, error.to_string()))?;
    if !status.success() {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        return Err((
            false,
            format!("the text did not go on the clipboard: {}", stderr.trim()),
        ));
    }
    Ok(format!("put {text:?} on the clipboard"))
}

#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub(super) fn is_empty_wayland_clipboard_stderr(_stderr: &str) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub(super) fn capture_via_xdg_portal() -> Result<PathBuf, String> {
    let token = format!("ahk_shot_{}", millis());
    let dest = std::env::temp_dir().join(format!("{token}.png"));
    // On GNOME Wayland, `org.gnome.Shell.Screenshot.Screenshot` writes directly when enabled.
    let dest_str = dest.to_string_lossy().to_string();
    if let Ok(out) = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell.Screenshot",
            "--object-path",
            "/org/gnome/Shell/Screenshot",
            "--method",
            "org.gnome.Shell.Screenshot.Screenshot",
            "false",
            "false",
            &dest_str,
        ])
        .output()
        && out.status.success()
        && dest.is_file()
    {
        return Ok(dest);
    }

    // Standard `org.freedesktop.portal.Screenshot`: subscribe to the Request `Response` signal
    // bounded cleanly so non-portal desktops fail fast instead of hanging.
    let py = r#"
import os, sys, time
from gi.repository import Gio, GLib

tok = sys.argv[1]
conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
sender = conn.get_unique_name().lstrip(":").replace(".", "_")
req_path = f"/org/freedesktop/portal/desktop/request/{sender}/{tok}"
loop = GLib.MainLoop()
uri = [None]

def on_sig(c, s, p, i, sig, params):
    code, res = params.unpack()
    if code == 0 and isinstance(res, dict) and "uri" in res:
        uri[0] = res["uri"]
    loop.quit()

sub = conn.signal_subscribe(
    "org.freedesktop.portal.Desktop",
    "org.freedesktop.portal.Request",
    "Response",
    req_path,
    None,
    Gio.DBusSignalFlags.NONE,
    on_sig,
)
conn.call_sync(
    "org.freedesktop.portal.Desktop",
    "/org/freedesktop/portal/desktop",
    "org.freedesktop.portal.Screenshot",
    "Screenshot",
    GLib.Variant("(sa{sv})", ("", {"handle_token": GLib.Variant("s", tok), "interactive": GLib.Variant("b", False)})),
    GLib.VariantType("(o)"),
    Gio.DBusCallFlags.NONE,
    2000,
    None,
)
GLib.timeout_add(3000, lambda: (loop.quit(), False)[1])
loop.run()
conn.signal_unsubscribe(sub)
if uri[0]:
    sys.stdout.write(uri[0])
"#;
    if let Ok(out) = Command::new("python3").args(["-c", py, &token]).output()
        && out.status.success()
    {
        let raw = String::from_utf8_lossy(&out.stdout);
        let path_str = raw.trim().strip_prefix("file://").unwrap_or(raw.trim());
        if !path_str.is_empty() {
            let p = PathBuf::from(path_str);
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    Err("xdg-desktop-portal screenshot did not produce a local image".to_string())
}

#[cfg(not(target_os = "macos"))]
pub(super) fn crop_png_in_place(path: &std::path::Path, (x, y, w, h): (i64, i64, i64, i64)) -> Result<(), String> {
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let image = crate::picture::png::read(&bytes)?;
    let img_w = image.width as i64;
    let img_h = image.height as i64;
    let x0 = x.clamp(0, img_w) as usize;
    let y0 = y.clamp(0, img_h) as usize;
    let cw = (w.min(img_w - x0 as i64).max(1)) as usize;
    let ch = (h.min(img_h - y0 as i64).max(1)) as usize;
    let mut rgb = Vec::with_capacity(cw * ch * 3);
    for row in 0..ch {
        for col in 0..cw {
            let (r, g, b) = image.colour_at(x0 + col, y0 + row).unwrap_or((0, 0, 0));
            rgb.push(r);
            rgb.push(g);
            rgb.push(b);
        }
    }
    let encoded = crate::picture::png::write_rgb(cw, ch, &rgb)?;
    std::fs::write(path, encoded).map_err(|e| e.to_string())
}

/// Move/resize an external window on Hyprland or Sway when their IPC is active.
#[cfg(target_os = "linux")]
pub(super) fn linux_compositor_move_window(
    window: &ahk::desktop::WindowInfo,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Option<Result<(), String>> {
    crate::wayland::compositor::move_window(window, x, y, width, height)
}

/// Pin/unpin an external window (always-on-top) on Hyprland, Sway, or KWin.
#[cfg(target_os = "linux")]
pub(super) fn linux_compositor_pin_window(
    window: &ahk::desktop::WindowInfo,
    on: bool,
) -> Option<Result<(), String>> {
    crate::wayland::compositor::pin_window(window, on)
}

/// Send an X11 `ClientMessage` to an XWayland/X11 window when `DISPLAY` is set.
#[cfg(target_os = "linux")]
pub(super) fn linux_x11_send_client_message(
    window: i64,
    message: i64,
    wparam: i64,
    lparam: i64,
) -> Result<(), String> {
    use std::ffi::{c_long, c_ulong};
    let dpy = crate::x11::ffi::xlib::XDisplay::open()?;
    let atom = dpy.atom("AHK_MESSAGE");
    let ok = dpy.send_client_message(
        window as c_ulong,
        0,
        window as c_ulong,
        atom,
        [message as c_long, wparam as c_long, lparam as c_long, 0, 0],
    );
    if ok == 0 {
        Err("XSendEvent refused the client message".to_string())
    } else {
        Ok(())
    }
}


/// The display of the X server of the session, when there is one.
/// (On Wayland, the rootless XWayland socket beside it.)
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn x_display() -> Option<String> {
    if let Ok(display) = std::env::var("DISPLAY")
        && !display.is_empty() {
            return Some(display);
        }
    for number in 0..8 {
        if Path::new(&format!("/tmp/.X11-unix/X{number}")).exists() {
            return Some(format!(":{number}"));
        }
    }
    None
}

/// Whether the session is Wayland.
///
/// WHY it is public: the X11 backend needs it to know who owns the physical
/// keyboard -- the compositor of a Wayland session does, and the X server
/// only sees the keys that reach its own clients.
pub fn wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// The reason the windows of the session cannot be listed.
///
/// The window list is a thing of the Linux box: the compositor of a Wayland
/// session publishes it, and X11 is the other path. A host that is not Linux
/// has neither, and it says so instead of describing a session it is not in.
///
/// WHY the attribute: a Mac lists its windows with CoreGraphics, and this
/// reason is not the one of a Mac.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn no_window_list_reason() -> String {
    if cfg!(target_os = "linux") {
        return "there is no X server on this box to ask: the session is Wayland, and the \
                compositor exposes no window list to D-Bus."
            .to_string();
    }
    "the windows of the desktop are a thing of the Linux box: this host has neither the \
     compositor of a Wayland session nor an X server to ask."
        .to_string()
}

/// The client of the compositor, opened when it is first needed.
///
/// The connection is kept: the compositor is asked again with every
/// question, and the answers arrive on the same connection.
#[cfg(target_os = "linux")]
pub(super) struct EnrichedWaylandWindow {
    id: i64,
    window: crate::wayland::Window,
    pid: i64,
    exe: String,
}

#[cfg(target_os = "linux")]
pub(super) fn match_compositor_window<'a>(
    rich: &'a [crate::wayland::compositor::CompositorWindow],
    app_id: &str,
    title: &str,
) -> Option<&'a crate::wayland::compositor::CompositorWindow> {
    rich.iter()
        .find(|cw| {
            !app_id.is_empty()
                && !title.is_empty()
                && cw.info.class.eq_ignore_ascii_case(app_id)
                && cw.info.title == title
        })
        .or_else(|| {
            rich.iter()
                .find(|cw| !app_id.is_empty() && cw.info.class.eq_ignore_ascii_case(app_id))
        })
        .or_else(|| {
            rich.iter()
                .find(|cw| !title.is_empty() && cw.info.title == title)
        })
}

#[cfg(target_os = "linux")]
impl LabDesktop {
    /// Unified Wayland window list combining native Wayland protocols with
    /// compositor IPC (`list_windows_rich`) enrichment and fallback.
    fn wayland_enriched_windows(&mut self) -> Result<Vec<EnrichedWaylandWindow>, String> {
        let rich = crate::wayland::compositor::list_windows_rich()
            .and_then(Result::ok)
            .unwrap_or_default();
        match self.wayland().and_then(|client| client.windows_with_ids()) {
            Ok(windows) if !windows.is_empty() || rich.is_empty() => Ok(windows
                .into_iter()
                .map(|(id, mut window)| {
                    let mut pid = 0;
                    let mut exe = String::new();
                    if let Some(cw) = match_compositor_window(&rich, &window.app_id, &window.title)
                    {
                        pid = cw.info.pid;
                        exe = cw.info.exe.clone();
                        if !window.active && cw.info.active {
                            window.active = true;
                        }
                        if !window.maximized && cw.maximized {
                            window.maximized = true;
                        }
                        if !window.minimized && cw.minimized {
                            window.minimized = true;
                        }
                        if !window.sticky && cw.pinned == Some(true) {
                            window.sticky = true;
                        }
                        if window.geometry.is_none()
                            && let Some(g) = cw.geometry
                        {
                            window.geometry = Some(crate::wayland::Geometry {
                                x: g.x as i32,
                                y: g.y as i32,
                                width: g.width as i32,
                                height: g.height as i32,
                            });
                        }
                    }
                    EnrichedWaylandWindow {
                        id,
                        window,
                        pid,
                        exe,
                    }
                })
                .collect()),
            Ok(_) | Err(_) if !rich.is_empty() => Ok(rich
                .into_iter()
                .map(|cw| EnrichedWaylandWindow {
                    id: cw.info.id,
                    window: crate::wayland::Window {
                        identifier: Some(format!("ipc:{}", cw.info.id)),
                        title: cw.info.title,
                        app_id: cw.info.class,
                        active: cw.info.active,
                        maximized: cw.maximized,
                        minimized: cw.minimized,
                        fullscreen: cw.maximized,
                        sticky: cw.pinned.unwrap_or(false),
                        geometry: cw.geometry.map(|g| crate::wayland::Geometry {
                            x: g.x as i32,
                            y: g.y as i32,
                            width: g.width as i32,
                            height: g.height as i32,
                        }),
                    },
                    pid: cw.info.pid,
                    exe: cw.info.exe,
                })
                .collect()),
            Ok(_) => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    pub(super) fn wayland_matching(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        let windows = self.wayland_enriched_windows()?;
        let mut matched = Vec::new();
        for entry in &windows {
            if !title.is_empty()
                && !title_matches(&entry.window.title, title, mode, entry.window.active)?
            {
                continue;
            }
            matched.push(ahk::desktop::WindowRef {
                id: entry.id.to_string(),
                class: entry.window.app_id.clone(),
            });
        }
        Ok(matched)
    }

    pub(super) fn wayland_geometry(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.wayland_enriched_windows()?;
        for entry in &windows {
            if !title_matches(&entry.window.title, title, mode, entry.window.active)? {
                continue;
            }
            let Some(geometry) = entry.window.geometry else {
                return Err(
                    "the compositor did not say where this window is, so its place is not known"
                        .to_string(),
                );
            };
            return Ok(Some(ahk::desktop::WindowGeometry {
                x: i64::from(geometry.x),
                y: i64::from(geometry.y),
                width: i64::from(geometry.width),
                height: i64::from(geometry.height),
            }));
        }
        Ok(None)
    }

    pub(super) fn wayland_min_max(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.wayland_enriched_windows()?;
        for entry in &windows {
            if !title_matches(&entry.window.title, title, mode, entry.window.active)? {
                continue;
            }
            if entry.window.maximized {
                return Ok(Some(1));
            }
            if entry.window.minimized {
                return Ok(Some(-1));
            }
            return Ok(Some(0));
        }
        Ok(None)
    }

    pub(super) fn wayland_wait(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
    ) -> Result<Option<String>, String> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            if let Some(answer) = self.the_window_condition(title, mode, what)? {
                return Ok(Some(answer));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            pause_before_the_next_look();
        }
    }

    fn the_window_condition(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
    ) -> Result<Option<String>, String> {
        use ahk::desktop::WaitFor;
        if title.is_empty() {
            return Ok(match what {
                WaitFor::NotActive | WaitFor::Close => Some(String::new()),
                WaitFor::Present | WaitFor::Active => None,
            });
        }
        let windows = self.wayland_enriched_windows()?;
        let found = windows
            .into_iter()
            .map(|e| e.window)
            .find(|w| title_matches(&w.title, title, mode, w.active).unwrap_or(false));
        Ok(match what {
            WaitFor::Present => found.map(|window| window.identifier.unwrap_or_default()),
            WaitFor::Active => found
                .filter(|window| window.active)
                .map(|window| window.identifier.unwrap_or_default()),
            WaitFor::NotActive => match found {
                Some(window) if window.active => None,
                _ => Some(String::new()),
            },
            WaitFor::Close => match found {
                Some(_) => None,
                None => Some(String::new()),
            },
        })
    }

    pub(super) fn wayland(&mut self) -> Result<&mut crate::wayland::Client, String> {
        if self.wayland.is_none() {
            self.wayland = Some(crate::wayland::Client::open()?);
        }
        Ok(self.wayland.as_mut().expect("the client was just opened"))
    }

    pub(super) fn wayland_active_title(&mut self) -> Result<Option<String>, String> {
        match self.wayland().and_then(|c| c.active()) {
            Ok(Some(window)) => Ok(Some(window.title)),
            Ok(None) | Err(_) => {
                if let Some(Ok(rich)) = crate::wayland::compositor::list_windows_rich() {
                    return Ok(rich.into_iter().find(|w| w.info.active).map(|w| w.info.title));
                }
                Ok(self.wayland()?.active()?.map(|w| w.title))
            }
        }
    }

    pub(super) fn wayland_active(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        let active = match self.wayland().and_then(|c| c.active()) {
            Ok(w) => w,
            Err(err) => {
                if let Some(Ok(rich)) = crate::wayland::compositor::list_windows_rich() {
                    rich.into_iter().find(|w| w.info.active).map(|cw| crate::wayland::Window {
                        title: cw.info.title,
                        app_id: cw.info.class,
                        active: true,
                        ..Default::default()
                    })
                } else {
                    return Err(err);
                }
            }
        };
        if title.is_empty() {
            return Ok(empty_title());
        }
        let Some(window) = active else {
            return Ok(WindowAnswer::Absent);
        };
        if title_matches(&window.title, title, mode, window.active)? {
            return Ok(WindowAnswer::Active);
        }
        Ok(WindowAnswer::NotActive)
    }

    pub(super) fn wayland_exists(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(empty_title());
        }
        let windows = self.wayland_enriched_windows()?;
        for entry in &windows {
            if title_matches(&entry.window.title, title, mode, entry.window.active)? {
                return Ok(if entry.window.active {
                    WindowAnswer::Active
                } else {
                    WindowAnswer::NotActive
                });
            }
        }
        Ok(WindowAnswer::Absent)
    }

    pub(super) fn wayland_windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let enriched = self.wayland_enriched_windows()?;
        Ok(enriched
            .into_iter()
            .map(|entry| ahk::desktop::WindowInfo {
                id: entry.id,
                title: entry.window.title,
                class: entry.window.app_id,
                active: entry.window.active,
                exe: entry.exe,
                pid: entry.pid,
                text: String::new(),
            })
            .collect())
    }
}

#[allow(dead_code)]
pub(super) fn the_pid_of_the_window(
    known: &[ahk::desktop::WindowInfo],
    app_id: &str,
    title: &str,
) -> i64 {
    let mut by_application = 0;
    let mut by_title = 0;
    for window in known {
        if window.pid <= 0 {
            continue;
        }
        let same_application = !app_id.is_empty() && window.class == app_id;
        let same_title = !title.is_empty() && window.title == title;
        if same_application && same_title {
            return window.pid;
        }
        if same_application && by_application == 0 {
            by_application = window.pid;
        }
        if same_title && by_title == 0 {
            by_title = window.pid;
        }
    }
    if by_application != 0 {
        by_application
    } else {
        by_title
    }
}

/// The windows of a Wayland session, on a platform that has no Wayland.
///
/// The protocols of the compositor are Linux ones, and the client of the
/// compositor is a Unix program. The questions therefore fail with the
/// reason, and the box says that it is not Linux.
#[cfg(not(target_os = "linux"))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
impl LabDesktop {
    // ---- wayland_matching
    /// The windows whose title matches, on a platform that has no Wayland.
    pub(super) fn wayland_matching(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        Err(not_linux())
    }

    // ---- wayland_geometry
    /// Where the window is, on a platform that has no Wayland.
    pub(super) fn wayland_geometry(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        Err(not_linux())
    }

    // ---- wayland_min_max
    /// Whether the window is maximized, on a platform that has no Wayland.
    pub(super) fn wayland_min_max(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        Err(not_linux())
    }

    // ---- wayland_wait
    /// Wait for a window, on a platform that has no Wayland.
    pub(super) fn wayland_wait(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
        _what: ahk::desktop::WaitFor,
        _timeout_ms: u64,
    ) -> Result<Option<String>, String> {
        Err(not_linux())
    }

    // ---- wayland_monitors
    /// The monitors, on a platform that has no Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        Err(not_linux())
    }

    pub(super) fn wayland_active_title(&mut self) -> Result<Option<String>, String> {
        Err(not_linux())
    }

    pub(super) fn wayland_active(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        Err(not_linux())
    }

    pub(super) fn wayland_exists(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        Err(not_linux())
    }

    /// The windows of the session, with the ids this runtime gives them.
    pub(super) fn wayland_windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        Err(not_linux())
    }
}

/// The reason this platform cannot answer.
#[cfg(not(target_os = "linux"))]
pub(super) fn not_linux() -> String {
    "the windows of a Wayland session are asked of the compositor, and the protocols of this \
     crate are for Linux"
        .to_string()
}

/// The answer to a question about a window with no title.
///
/// The runtime asks the desktop by the title of the window that the script
/// found last, and an empty title means that that window has no title.
pub(super) fn empty_title() -> WindowAnswer {
    WindowAnswer::Unknown(
        "the title is empty: the runtime asks the desktop by the title of the window that the \
         script found last, and that window has no title."
            .to_string(),
    )
}

/// The window of an X11 session that a question names: the active one when
/// the question names nothing, and the first one whose title matches when
/// it names a title. The id it answers is the id of the X server, which the
/// client list carries.
///
/// WHY the attribute: the windows of a Mac come from the listing of
/// CoreGraphics, and the id of the X server is not read there.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn the_x_window_named(
    windows: &[ahk::desktop::WindowInfo],
    title: &str,
    mode: ahk::desktop::TitleMatch,
) -> Result<Option<i64>, String> {
    for window in windows {
        let matches = if title.is_empty() {
            window.active
        } else {
            title_matches(&window.title, title, mode, window.active)?
        };
        if matches {
            return Ok(Some(window.id));
        }
    }
    Ok(None)
}

/// Whether a title matches the one asked for.
///
/// The mode is the setting of the script, and the rule is the one of the
/// dialect: the crate of the language says which title matches, and the box
/// gives the titles of the machine.
pub(super) fn title_matches(
    title: &str,
    wanted: &str,
    mode: ahk::desktop::TitleMatch,
    active: bool,
) -> Result<bool, String> {
    if wanted.is_empty() {
        return Ok(false);
    }
    // The title `A` alone is the window that has the focus: the v1 and the
    // v2 ask for it that way, and the rule is the macro of the v1 (source
    // `window.h:30-31` of v1.1.37.02).
    if wanted == "A" || wanted == "a" {
        return Ok(active);
    }
    mode.matches(title, wanted)
}

/// Parse a colour: `#rrggbb`, `#rgb`, or `rrggbb`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn parse_colour(colour: &str) -> Result<[u8; 3], String> {
    let text = colour
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x");
    if !text.is_ascii() {
        return Err(format!("{colour:?} is not a colour: write it as #rrggbb"));
    }
    let parse = |part: &str| -> Result<u8, String> {
        u8::from_str_radix(part, 16).map_err(|error| error.to_string())
    };
    match text.len() {
        6 => {
            let red = parse(&text[0..2])?;
            let green = parse(&text[2..4])?;
            let blue = parse(&text[4..6])?;
            Ok([red, green, blue])
        }
        3 => {
            let expand = |part: &str| -> Result<u8, String> {
                let value = parse(part)?;
                Ok(value * 17)
            };
            Ok([
                expand(&text[0..1])?,
                expand(&text[1..2])?,
                expand(&text[2..3])?,
            ])
        }
        _ => Err(format!("{colour:?} is not a colour: write it as #rrggbb")),
    }
}

/// The milliseconds since the epoch, for the scratch file names.
pub(super) fn millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// The size of an image, read from its header.
///
/// WHY the gate: the size of the screen of a Mac comes from CoreGraphics,
/// and the capture is not read for it. The function is the one of the
/// hosts that read the size of the screen out of a capture.
#[cfg(not(target_os = "macos"))]
pub(super) fn image_size(path: &Path) -> Option<(i64, i64)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[1..4] != b"PNG" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as i64;
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as i64;
    Some((width, height))
}

/// Read the colour of the first pixel of a PNG, as `#rrggbb`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn read_pixel(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(Path::new(path)).map_err(|error| error.to_string())?;
    let image = crate::picture::read(&bytes)?;
    let (red, green, blue) = image
        .colour_at(0, 0)
        .ok_or_else(|| "the capture is empty".to_string())?;
    Ok(format!("#{red:02x}{green:02x}{blue:02x}"))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn parse_ppm_p6(bytes: &[u8]) -> Option<crate::pictures::Picture> {
    if !bytes.starts_with(b"P6") {
        return None;
    }
    let mut pos = 2usize;
    let mut next_token = || -> Option<usize> {
        while pos < bytes.len() {
            let b = bytes[pos];
            if b.is_ascii_whitespace() {
                pos += 1;
            } else if b == b'#' {
                while pos < bytes.len() && bytes[pos] != b'\n' {
                    pos += 1;
                }
            } else {
                break;
            }
        }
        let start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if start == pos {
            return None;
        }
        std::str::from_utf8(&bytes[start..pos]).ok()?.parse().ok()
    };
    let width = next_token()?;
    let height = next_token()?;
    let maxval = next_token()?;
    if maxval != 255 || !bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
        return None;
    }
    pos += 1;
    let needed = width.checked_mul(height)?.checked_mul(3)?;
    let data = bytes.get(pos..pos.checked_add(needed)?)?;
    Some(crate::pictures::Picture {
        pixels: data.to_vec(),
        width,
        height,
    })
}

/// Capture a region via `grim -t ppm -` directly in memory without touching disk.
#[cfg(not(target_os = "macos"))]
pub(super) fn grim_capture_rgb(region: (i64, i64, i64, i64)) -> Option<crate::pictures::Picture> {
    let (x, y, w, h) = region;
    let out = Command::new("grim")
        .args(["-t", "ppm", "-g", &format!("{x},{y} {w}x{h}"), "-"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ppm_p6(&out.stdout)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn search_rgb_pixel(pixels: &[u8], width: usize, target: [u8; 3]) -> Option<(i64, i64)> {
    if width == 0 {
        return None;
    }
    for (idx, chunk) in pixels.as_chunks::<3>().0.iter().enumerate() {
        if *chunk == target {
            return Some(((idx % width) as i64, (idx / width) as i64));
        }
    }
    None
}

/// Find a colour in an image; the position is relative to the image.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) fn search_pixel(path: &str, target: [u8; 3]) -> Option<(i64, i64)> {
    let bytes = std::fs::read(Path::new(path)).ok()?;
    let image = crate::picture::read(&bytes).ok()?;
    let (want_red, want_green, want_blue) = (target[0], target[1], target[2]);
    for y in 0..image.height {
        for x in 0..image.width {
            let (red, green, blue) = image.colour_at(x, y)?;
            if red == want_red && green == want_green && blue == want_blue {
                return Some((x as i64, y as i64));
            }
        }
    }
    None
}

/// The modifier names, for the report.
pub fn modifier_names() -> Vec<String> {
    MODIFIERS
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect()
}

/// Whether a name matches a pattern with the stars and the question
/// marks of a shell glob.
///
/// The pattern of a `Loop Files` is a glob: `*` is any number of
/// characters and `?` is one. The matcher is the same in every
/// language, so it is written out here.
pub(crate) fn name_matches(pattern: &str, name: &str) -> bool {
    // Measured on the binary of v2.0.19: the case of the
    // pattern and the case of the name do not count: the machine of v2 is
    // one that does not tell them apart.
    let pattern: Vec<char> = pattern
        .chars()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let name: Vec<char> = name
        .chars()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let mut table = vec![vec![false; name.len() + 1]; pattern.len() + 1];
    table[0][0] = true;
    for p in 1..=pattern.len() {
        if pattern[p - 1] == '*' {
            table[p][0] = table[p - 1][0];
        }
    }
    for p in 1..=pattern.len() {
        for n in 1..=name.len() {
            table[p][n] = match pattern[p - 1] {
                '*' => table[p - 1][n] || table[p][n - 1],
                '?' => table[p - 1][n - 1],
                letter => letter == name[n - 1] && table[p - 1][n - 1],
            };
        }
    }
    table[pattern.len()][name.len()]
}

// ---- the_helper_of_the_window
