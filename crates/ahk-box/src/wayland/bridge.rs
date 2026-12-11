//! Wayland session bridges: XWayland `dlopen` property/shape/pointer helpers,
//! Win32 message translation, cross-script Unix-socket IPC, `/proc` + `.desktop`
//! process correlation, XCursor sprite matching, optional OCR fallback, and the
//! GNOME Shell D-Bus bridge extension installer.

use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use std::io::{Read, Write};
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ahk::desktop::{WindowRegion, WindowRegionKind};

// ---------------------------------------------------------------------------
// 1. Win32 PostMessage / SendMessage translation for Wayland
// ---------------------------------------------------------------------------

/// High-level action translated from a Win32 `SendMessage`/`PostMessage` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandWin32Action {
    Close,
    Quit,
    Minimize,
    Maximize,
    Restore,
    Activate,
    Char(char),
    KeyDown(i64),
    KeyUp(i64),
    Custom,
}

/// Translate common Win32 window messages to native Wayland actions.
pub fn wayland_win32_message_action(message: i64, wparam: i64) -> Option<WaylandWin32Action> {
    match message {
        0x0010 => Some(WaylandWin32Action::Close),     // WM_CLOSE
        0x0012 => Some(WaylandWin32Action::Quit),      // WM_QUIT
        0x0006 => Some(WaylandWin32Action::Activate),  // WM_ACTIVATE
        0x0100 => Some(WaylandWin32Action::KeyDown(wparam)), // WM_KEYDOWN
        0x0101 => Some(WaylandWin32Action::KeyUp(wparam)),   // WM_KEYUP
        0x0102 => char::from_u32(wparam as u32).map(WaylandWin32Action::Char), // WM_CHAR
        0x0112 => match wparam & 0xFFF0 {
            // WM_SYSCOMMAND
            0xF020 => Some(WaylandWin32Action::Minimize), // SC_MINIMIZE
            0xF030 => Some(WaylandWin32Action::Maximize), // SC_MAXIMIZE
            0xF120 => Some(WaylandWin32Action::Restore),  // SC_RESTORE
            0xF060 => Some(WaylandWin32Action::Close),    // SC_CLOSE
            _ => None,
        },
        m if m >= 0x0400 || m == 0x004A => Some(WaylandWin32Action::Custom), // WM_USER+ / WM_COPYDATA
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 2. Cross-script Unix-socket IPC ($XDG_RUNTIME_DIR/ahk/<pid>.sock)
// ---------------------------------------------------------------------------

/// Per-process non-blocking Unix datagram mailbox so two `ahk` processes on
/// Wayland can exchange `PostMessage`/`SendMessage`/`OnMessage` custom events.
pub struct ScriptMailbox {
    socket: UnixDatagram,
    path: PathBuf,
}

impl ScriptMailbox {
    /// Directory where per-process AHK IPC sockets live.
    pub fn dir() -> PathBuf {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("ahk")
    }

    /// Socket path for a given PID.
    pub fn path_for_pid(pid: u32) -> PathBuf {
        Self::dir().join(format!("{pid}.sock"))
    }

    /// Bind the mailbox for the current process.
    pub fn bind_current() -> Option<Self> {
        let dir = Self::dir();
        std::fs::create_dir_all(&dir).ok()?;
        let path = Self::path_for_pid(std::process::id());
        let _ = std::fs::remove_file(&path);
        let socket = UnixDatagram::bind(&path).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(Self { socket, path })
    }

    /// Drain all queued `(message, wparam, lparam)` datagrams without blocking.
    pub fn drain(&self) -> Vec<(i64, i64, i64)> {
        let mut out = Vec::new();
        let mut buf = [0u8; 24];
        while let Ok(n) = self.socket.recv(&mut buf) {
            if n == 24 {
                let msg = i64::from_le_bytes(buf[0..8].try_into().unwrap());
                let wp = i64::from_le_bytes(buf[8..16].try_into().unwrap());
                let lp = i64::from_le_bytes(buf[16..24].try_into().unwrap());
                out.push((msg, wp, lp));
            }
        }
        out
    }

    /// Post a `(message, wparam, lparam)` datagram to another AHK script by PID
    /// (or broadcast to all AHK sockets when `target_pid` is `None`).
    pub fn send_to(target_pid: Option<u32>, message: i64, wparam: i64, lparam: i64) -> bool {
        let Ok(sender) = UnixDatagram::unbound() else {
            return false;
        };
        let mut payload = [0u8; 24];
        payload[0..8].copy_from_slice(&message.to_le_bytes());
        payload[8..16].copy_from_slice(&wparam.to_le_bytes());
        payload[16..24].copy_from_slice(&lparam.to_le_bytes());

        if let Some(pid) = target_pid {
            let path = Self::path_for_pid(pid);
            return path.exists() && sender.send_to(&payload, &path).is_ok();
        }
        let mut sent_any = false;
        let my_pid = std::process::id();
        if let Ok(entries) = std::fs::read_dir(Self::dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("sock") {
                    continue;
                }
                if path.file_stem().and_then(|s| s.to_str()) == Some(&my_pid.to_string()) {
                    continue;
                }
                if sender.send_to(&payload, &path).is_ok() {
                    sent_any = true;
                }
            }
        }
        sent_any
    }
}

impl Drop for ScriptMailbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// ---------------------------------------------------------------------------
// 3. /proc + .desktop PID / exe correlation for ext-foreign-toplevel-list-v1
// ---------------------------------------------------------------------------

/// Resolve the executable path of a Linux PID via `/proc/<pid>/exe`.
pub fn exe_of_pid(pid: i64) -> String {
    if pid <= 0 {
        return String::new();
    }
    std::fs::read_link(format!("/proc/{pid}/exe"))
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|_| {
            std::fs::read_to_string(format!("/proc/{pid}/comm"))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_default()
}

/// Best-effort lookup of `(pid, exe)` for a Wayland `app_id` by matching
/// `.desktop` `Exec=`/`StartupWMClass=` entries and `/proc/<pid>/comm` + `cmdline`.
pub fn pid_and_exe_for_app_id(app_id: &str) -> Option<(i64, String)> {
    let clean = app_id.trim();
    if clean.is_empty() {
        return None;
    }
    let mut candidates = vec![clean.to_ascii_lowercase()];
    if let Some(last) = clean.rsplit('.').next() {
        let low = last.to_ascii_lowercase();
        if !low.is_empty() && !candidates.contains(&low) {
            candidates.push(low);
        }
    }
    if let Some(exec_bin) = desktop_exec_for_app_id(clean) {
        let low = exec_bin.to_ascii_lowercase();
        if !low.is_empty() && !candidates.contains(&low) {
            candidates.push(low);
        }
    }

    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<i64>() else {
            continue;
        };
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if candidates.iter().any(|c| c == &comm) {
            return Some((pid, exe_of_pid(pid)));
        }
        let exe = exe_of_pid(pid);
        let exe_base = Path::new(&exe)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !exe_base.is_empty() && candidates.iter().any(|c| c == &exe_base) {
            return Some((pid, exe));
        }
    }
    None
}

/// Inspect XDG `.desktop` files to map an `app_id` (e.g. `org.gnome.Nautilus`)
/// to its executable basename (e.g. `nautilus`).
pub fn desktop_exec_for_app_id(app_id: &str) -> Option<String> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    if let Some(data_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        for d in std::env::split_paths(&data_dirs) {
            dirs.push(d.join("applications"));
        }
    } else {
        dirs.push(PathBuf::from("/usr/local/share/applications"));
        dirs.push(PathBuf::from("/usr/share/applications"));
    }

    let file_name = format!("{app_id}.desktop");
    for dir in dirs {
        let direct = dir.join(&file_name);
        if let Ok(text) = std::fs::read_to_string(&direct)
            && let Some(bin) = parse_desktop_exec_binary(&text) {
                return Some(bin);
            }
    }
    None
}

/// Extract the binary basename from a `.desktop` file's `Exec=` line.
pub fn parse_desktop_exec_binary(desktop_text: &str) -> Option<String> {
    for line in desktop_text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Exec=") {
            for tok in rest.split_whitespace() {
                let tok = tok.trim_matches('"').trim_matches('\'');
                // Skip `env` wrapper and `VAR=val` prefixes.
                if tok == "env" || tok.contains('=') {
                    continue;
                }
                let base = Path::new(tok)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(tok);
                if !base.is_empty() {
                    return Some(base.to_string());
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 4. XWayland runtime-loaded libX11 / libXext helpers
// ---------------------------------------------------------------------------

const RTLD_LAZY: c_int = 1;
const PROP_MODE_REPLACE: c_int = 0;
const XA_CARDINAL: c_ulong = 6;
const XA_STRING: c_ulong = 31;
const XA_ATOM: c_ulong = 4;

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

struct X11Lib {
    handle: *mut c_void,
    open_display: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    default_root_window: unsafe extern "C" fn(*mut c_void) -> c_ulong,
    intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
    change_property: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_ulong,
        c_int,
        c_int,
        *const c_uchar,
        c_int,
    ) -> c_int,
    get_window_property: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_long,
        c_long,
        c_int,
        c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_uchar,
    ) -> c_int,
    free: unsafe extern "C" fn(*mut c_void) -> c_int,
    flush: unsafe extern "C" fn(*mut c_void) -> c_int,
    query_pointer: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_int,
        *mut c_int,
        *mut c_int,
        *mut c_uint,
    ) -> c_int,
    send_event: unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int,
}

impl X11Lib {
    unsafe fn load() -> Option<Self> {
        let name = CString::new("libX11.so.6").ok()?;
        let handle = unsafe { dlopen(name.as_ptr(), RTLD_LAZY) };
        if handle.is_null() {
            return None;
        }
        macro_rules! sym {
            ($n:literal, $t:ty) => {{
                let cname = CString::new($n).ok()?;
                let p = unsafe { dlsym(handle, cname.as_ptr()) };
                if p.is_null() {
                    unsafe { dlclose(handle) };
                    return None;
                }
                unsafe { std::mem::transmute::<*mut c_void, $t>(p) }
            }};
        }
        Some(Self {
            handle,
            open_display: sym!("XOpenDisplay", unsafe extern "C" fn(*const c_char) -> *mut c_void),
            close_display: sym!("XCloseDisplay", unsafe extern "C" fn(*mut c_void) -> c_int),
            default_root_window: sym!("XDefaultRootWindow", unsafe extern "C" fn(*mut c_void) -> c_ulong),
            intern_atom: sym!("XInternAtom", unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong),
            change_property: sym!(
                "XChangeProperty",
                unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, c_ulong, c_int, c_int, *const c_uchar, c_int) -> c_int
            ),
            get_window_property: sym!(
                "XGetWindowProperty",
                unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, c_long, c_long, c_int, c_ulong, *mut c_ulong, *mut c_int, *mut c_ulong, *mut c_ulong, *mut *mut c_uchar) -> c_int
            ),
            free: sym!("XFree", unsafe extern "C" fn(*mut c_void) -> c_int),
            flush: sym!("XFlush", unsafe extern "C" fn(*mut c_void) -> c_int),
            query_pointer: sym!(
                "XQueryPointer",
                unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, *mut c_ulong, *mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_uint) -> c_int
            ),
            send_event: sym!(
                "XSendEvent",
                unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int
            ),
        })
    }

    unsafe fn atom(&self, display: *mut c_void, name: &str) -> c_ulong {
        let Ok(c) = CString::new(name) else {
            return 0;
        };
        unsafe { (self.intern_atom)(display, c.as_ptr(), 0) }
    }
}

impl Drop for X11Lib {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { dlclose(self.handle) };
        }
    }
}

/// Query the live pointer coordinates from XWayland via `XQueryPointer`.
pub fn xwayland_query_pointer() -> Option<(i64, i64)> {
    std::env::var_os("DISPLAY")?;
    unsafe {
        let lib = X11Lib::load()?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return None;
        }
        let root = (lib.default_root_window)(dpy);
        let (mut rr, mut cr) = (0, 0);
        let (mut rx, mut ry, mut wx, mut wy) = (0, 0, 0, 0);
        let mut mask = 0;
        let ok = (lib.query_pointer)(dpy, root, &mut rr, &mut cr, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask);
        (lib.close_display)(dpy);
        if ok != 0 {
            Some((i64::from(rx), i64::from(ry)))
        } else {
            None
        }
    }
}

/// Read `_NET_WM_WINDOW_OPACITY` (0..=255) on an XWayland window.
pub fn xwayland_get_opacity(win_id: i64) -> Option<i64> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return None;
    }
    unsafe {
        let lib = X11Lib::load()?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return None;
        }
        let atom = lib.atom(dpy, "_NET_WM_WINDOW_OPACITY");
        let (mut actual_type, mut actual_format, mut nitems, mut bytes_after) = (0, 0, 0, 0);
        let mut prop: *mut c_uchar = std::ptr::null_mut();
        let status = (lib.get_window_property)(
            dpy,
            win_id as c_ulong,
            atom,
            0,
            1,
            0,
            XA_CARDINAL,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );
        let result = if status == 0 && !prop.is_null() && nitems >= 1 && actual_format == 32 {
            let raw = *(prop as *const c_ulong) as u32;
            Some(((u64::from(raw) * 255 + u64::from(u32::MAX / 2)) / u64::from(u32::MAX)) as i64)
        } else {
            None
        };
        if !prop.is_null() {
            (lib.free)(prop as *mut c_void);
        }
        (lib.close_display)(dpy);
        result
    }
}

/// Write `_NET_WM_WINDOW_OPACITY` on an XWayland window.
pub fn xwayland_set_opacity(win_id: i64, alpha: i64) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return Err("no XWayland display or window id".to_string());
    }
    let clamped = alpha.clamp(0, 255) as u64;
    let raw = ((clamped * u64::from(u32::MAX)) / 255) as c_ulong;
    unsafe {
        let lib = X11Lib::load().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return Err("could not open XWayland display".to_string());
        }
        let atom = lib.atom(dpy, "_NET_WM_WINDOW_OPACITY");
        (lib.change_property)(
            dpy,
            win_id as c_ulong,
            atom,
            XA_CARDINAL,
            32,
            PROP_MODE_REPLACE,
            &raw as *const c_ulong as *const c_uchar,
            1,
        );
        (lib.flush)(dpy);
        (lib.close_display)(dpy);
    }
    Ok(())
}

/// Write `_NET_WM_NAME` and `WM_NAME` on an XWayland window.
pub fn xwayland_set_title(win_id: i64, title: &str) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return Err("no XWayland display or window id".to_string());
    }
    unsafe {
        let lib = X11Lib::load().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return Err("could not open XWayland display".to_string());
        }
        let net_wm_name = lib.atom(dpy, "_NET_WM_NAME");
        let utf8_string = lib.atom(dpy, "UTF8_STRING");
        let wm_name = lib.atom(dpy, "WM_NAME");
        let bytes = title.as_bytes();
        (lib.change_property)(
            dpy,
            win_id as c_ulong,
            net_wm_name,
            utf8_string,
            8,
            PROP_MODE_REPLACE,
            bytes.as_ptr(),
            bytes.len() as c_int,
        );
        (lib.change_property)(
            dpy,
            win_id as c_ulong,
            wm_name,
            XA_STRING,
            8,
            PROP_MODE_REPLACE,
            bytes.as_ptr(),
            bytes.len() as c_int,
        );
        (lib.flush)(dpy);
        (lib.close_display)(dpy);
    }
    Ok(())
}

/// Check if an XWayland window has `_NET_WM_STATE_ABOVE` set.
pub fn xwayland_is_above(win_id: i64) -> Option<bool> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return None;
    }
    unsafe {
        let lib = X11Lib::load()?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return None;
        }
        let state_atom = lib.atom(dpy, "_NET_WM_STATE");
        let above_atom = lib.atom(dpy, "_NET_WM_STATE_ABOVE");
        let (mut actual_type, mut actual_format, mut nitems, mut bytes_after) = (0, 0, 0, 0);
        let mut prop: *mut c_uchar = std::ptr::null_mut();
        let status = (lib.get_window_property)(
            dpy,
            win_id as c_ulong,
            state_atom,
            0,
            64,
            0,
            XA_ATOM,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );
        let mut found = false;
        if status == 0 && !prop.is_null() && actual_format == 32 {
            let slice = std::slice::from_raw_parts(prop as *const c_ulong, nitems as usize);
            found = slice.contains(&above_atom);
        }
        if !prop.is_null() {
            (lib.free)(prop as *mut c_void);
        }
        (lib.close_display)(dpy);
        if status == 0 { Some(found) } else { None }
    }
}

/// Toggle `_NET_WM_STATE_ABOVE` on an XWayland window via EWMH ClientMessage.
pub fn xwayland_set_above(win_id: i64, on: bool) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return Err("no XWayland display or window id".to_string());
    }
    #[repr(C)]
    struct XClientMessageEvent {
        kind: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        message_type: c_ulong,
        format: c_int,
        data: [c_long; 5],
        _pad: [c_long; 16],
    }
    unsafe {
        let lib = X11Lib::load().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return Err("could not open XWayland display".to_string());
        }
        let root = (lib.default_root_window)(dpy);
        let state_atom = lib.atom(dpy, "_NET_WM_STATE");
        let above_atom = lib.atom(dpy, "_NET_WM_STATE_ABOVE");
        let mut ev = XClientMessageEvent {
            kind: 33, // ClientMessage
            serial: 0,
            send_event: 1,
            display: dpy,
            window: win_id as c_ulong,
            message_type: state_atom,
            format: 32,
            data: [if on { 1 } else { 0 }, above_atom as c_long, 0, 1, 0],
            _pad: [0; 16],
        };
        let mask: c_long = (1 << 19) | (1 << 20); // SubstructureNotifyMask | SubstructureRedirectMask
        (lib.send_event)(dpy, root, 0, mask, &mut ev as *mut _ as *mut c_void);
        (lib.flush)(dpy);
        (lib.close_display)(dpy);
    }
    Ok(())
}

/// Set or clear `_MOTIF_WM_HINTS` decorations (borderless window) on an XWayland window.
pub fn xwayland_set_borderless(win_id: i64, borderless: bool) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return Err("no XWayland display or window id".to_string());
    }
    // MotifWmHints: flags=2 (MWM_HINTS_DECORATIONS), decorations=0 (none) or 1 (all).
    let hints: [c_ulong; 5] = [2, 0, if borderless { 0 } else { 1 }, 0, 0];
    unsafe {
        let lib = X11Lib::load().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
        let dpy = (lib.open_display)(std::ptr::null());
        if dpy.is_null() {
            return Err("could not open XWayland display".to_string());
        }
        let atom = lib.atom(dpy, "_MOTIF_WM_HINTS");
        (lib.change_property)(
            dpy,
            win_id as c_ulong,
            atom,
            atom,
            32,
            PROP_MODE_REPLACE,
            hints.as_ptr() as *const c_uchar,
            5,
        );
        (lib.flush)(dpy);
        (lib.close_display)(dpy);
    }
    Ok(())
}

/// Apply an X11 SHAPE region to an XWayland window via `libXext.so.6`.
pub fn xwayland_set_region(win_id: i64, region: &WindowRegion) -> Result<(), String> {
    if std::env::var_os("DISPLAY").is_none() || win_id <= 0 {
        return Err("no XWayland display or window id".to_string());
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XRectangle {
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    }
    type CombineRectsFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_int,
        c_int,
        c_int,
        *const XRectangle,
        c_int,
        c_int,
        c_int,
    );
    type CombineMaskFn =
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_int, c_ulong, c_int);
    unsafe {
        let x11 = X11Lib::load().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
        let xext_name = CString::new("libXext.so.6").unwrap();
        let xext = dlopen(xext_name.as_ptr(), RTLD_LAZY);
        if xext.is_null() {
            return Err("libXext.so.6 is not available".to_string());
        }
        let rects_sym = dlsym(xext, c"XShapeCombineRectangles".as_ptr());
        let mask_sym = dlsym(xext, c"XShapeCombineMask".as_ptr());
        if rects_sym.is_null() || mask_sym.is_null() {
            dlclose(xext);
            return Err("XShape symbols are not available in libXext.so.6".to_string());
        }
        let combine_rects: CombineRectsFn = std::mem::transmute(rects_sym);
        let combine_mask: CombineMaskFn = std::mem::transmute(mask_sym);

        let dpy = (x11.open_display)(std::ptr::null());
        if dpy.is_null() {
            dlclose(xext);
            return Err("could not open XWayland display".to_string());
        }
        // ShapeBounding = 0, ShapeSet = 0, Unsorted = 0
        match region.kind {
            WindowRegionKind::None => {
                combine_mask(dpy, win_id as c_ulong, 0, 0, 0, 0, 0);
            }
            WindowRegionKind::Rectangle | WindowRegionKind::RoundedRectangle => {
                let rect = XRectangle {
                    x: region.x.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                    y: region.y.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                    width: region.width.clamp(0, u16::MAX as i64) as u16,
                    height: region.height.clamp(0, u16::MAX as i64) as u16,
                };
                combine_rects(dpy, win_id as c_ulong, 0, 0, 0, &rect, 1, 0, 0);
            }
            WindowRegionKind::Ellipse => {
                let mut rects = Vec::new();
                let rx = (region.width as f64) / 2.0;
                let ry = (region.height as f64) / 2.0;
                let h = region.height.max(0);
                for row in 0..h {
                    let dy = (row as f64 + 0.5) - ry;
                    let ratio = 1.0 - (dy * dy) / (ry * ry).max(1.0);
                    if ratio <= 0.0 {
                        continue;
                    }
                    let half = (rx * ratio.sqrt()).round() as i64;
                    let left = region.x + (region.width / 2) - half;
                    let span = (half * 2).max(1);
                    rects.push(XRectangle {
                        x: left.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                        y: (region.y + row).clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                        width: span.clamp(0, u16::MAX as i64) as u16,
                        height: 1,
                    });
                }
                if !rects.is_empty() {
                    combine_rects(
                        dpy,
                        win_id as c_ulong,
                        0,
                        0,
                        0,
                        rects.as_ptr(),
                        rects.len() as c_int,
                        0,
                        0,
                    );
                }
            }
            WindowRegionKind::Polygon => {
                if let (Some(min_x), Some(max_x), Some(min_y), Some(max_y)) = (
                    region.points.iter().map(|p| p.0).min(),
                    region.points.iter().map(|p| p.0).max(),
                    region.points.iter().map(|p| p.1).min(),
                    region.points.iter().map(|p| p.1).max(),
                ) {
                    let rect = XRectangle {
                        x: min_x.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                        y: min_y.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                        width: (max_x - min_x).clamp(1, u16::MAX as i64) as u16,
                        height: (max_y - min_y).clamp(1, u16::MAX as i64) as u16,
                    };
                    combine_rects(dpy, win_id as c_ulong, 0, 0, 0, &rect, 1, 0, 0);
                }
            }
        }
        (x11.flush)(dpy);
        (x11.close_display)(dpy);
        dlclose(xext);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. XCursor binary parser & cursor sprite matcher (for PipeWire / Wayland)
// ---------------------------------------------------------------------------

/// Compute a 64-bit FNV-1a digest of an ARGB/RGBA cursor sprite.
pub fn cursor_bitmap_hash(width: u32, height: u32, pixels: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in width.to_le_bytes().into_iter().chain(height.to_le_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    for &b in pixels {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Parse an Xcursor binary file (`Xcur` magic) and return `(width, height, hash)`
/// for every image chunk contained in it.
pub fn parse_xcursor_image_hashes(bytes: &[u8]) -> Vec<(u32, u32, u64)> {
    const IMAGE_TYPE: u32 = 0xfffd_0002;
    if bytes.len() < 16 || &bytes[0..4] != b"Xcur" {
        return Vec::new();
    }
    let header_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let ntoc = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut out = Vec::new();
    for i in 0..ntoc {
        let Some(toc_off) = i.checked_mul(12).and_then(|off| header_len.checked_add(off)) else {
            break;
        };
        let Some(toc_end) = toc_off.checked_add(12) else {
            break;
        };
        if toc_end > bytes.len() {
            break;
        }
        let kind = u32::from_le_bytes(bytes[toc_off..toc_off + 4].try_into().unwrap());
        if kind != IMAGE_TYPE {
            continue;
        }
        let pos = u32::from_le_bytes(bytes[toc_off + 8..toc_off + 12].try_into().unwrap()) as usize;
        let Some(pixel_start) = pos.checked_add(36) else {
            continue;
        };
        if pixel_start > bytes.len() {
            continue;
        }
        let w = u32::from_le_bytes(bytes[pos + 16..pos + 20].try_into().unwrap());
        let h = u32::from_le_bytes(bytes[pos + 20..pos + 24].try_into().unwrap());
        let Some(pixel_bytes) = (w as usize)
            .checked_mul(h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
        else {
            continue;
        };
        if let Some(pixel_end) = pixel_start.checked_add(pixel_bytes)
            && pixel_end <= bytes.len()
        {
            let pixels = &bytes[pixel_start..pixel_end];
            out.push((w, h, cursor_bitmap_hash(w, h, pixels)));
        }
    }
    out
}

/// Map a standard XCursor / CSS / GNOME `Meta.Cursor` name to an AHK `A_Cursor` name.
pub fn ahk_cursor_name_from_hint(name: &str) -> &'static str {
    let low = name.trim().to_ascii_lowercase();
    match low.as_str() {
        "default" | "left_ptr" | "arrow" | "top_left_arrow" => "Arrow",
        "text" | "xterm" | "ibeam" | "vertical-text" => "IBeam",
        "wait" | "watch" => "Wait",
        "progress" | "left_ptr_watch" | "appstarting" => "AppStarting",
        "crosshair" | "cross" | "tcross" | "plus" => "Cross",
        "pointer" | "hand" | "hand1" | "hand2" | "pointing_hand" => "Hand",
        "not-allowed" | "no-drop" | "crossed_circle" | "pirate" | "no" => "No",
        "move" | "fleur" | "all-scroll" | "sizeall" => "SizeAll",
        "ns-resize" | "sb_v_double_arrow" | "v_double_arrow" | "row-resize" | "sizens" => "SizeNS",
        "ew-resize" | "sb_h_double_arrow" | "h_double_arrow" | "col-resize" | "sizewe" => "SizeWE",
        "nwse-resize" | "bd_double_arrow" | "top_left_corner" | "bottom_right_corner"
        | "sizenwse" => "SizeNWSE",
        "nesw-resize" | "fd_double_arrow" | "top_right_corner" | "bottom_left_corner"
        | "sizenesw" => "SizeNESW",
        "help" | "question_arrow" => "Help",
        "up_arrow" | "center_ptr" | "uparrow" => "UpArrow",
        _ => "Unknown",
    }
}

/// Match a cursor RGBA/ARGB bitmap against the active XCursor theme on disk.
pub fn match_xcursor_bitmap(width: u32, height: u32, pixels: &[u8]) -> Option<&'static str> {
    let target = cursor_bitmap_hash(width, height, pixels);
    let theme = std::env::var("XCURSOR_THEME").unwrap_or_else(|_| "default".to_string());
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(&home).join(format!(".icons/{theme}/cursors")));
        dirs.push(PathBuf::from(home).join(format!(".local/share/icons/{theme}/cursors")));
    }
    dirs.push(PathBuf::from(format!("/usr/share/icons/{theme}/cursors")));
    dirs.push(PathBuf::from("/usr/share/icons/Adwaita/cursors"));
    dirs.push(PathBuf::from("/usr/share/icons/breeze_cursors/cursors"));

    const PROBES: &[(&str, &str)] = &[
        ("left_ptr", "Arrow"),
        ("xterm", "IBeam"),
        ("text", "IBeam"),
        ("hand2", "Hand"),
        ("pointer", "Hand"),
        ("watch", "Wait"),
        ("wait", "Wait"),
        ("left_ptr_watch", "AppStarting"),
        ("crosshair", "Cross"),
        ("fleur", "SizeAll"),
        ("sb_h_double_arrow", "SizeWE"),
        ("sb_v_double_arrow", "SizeNS"),
        ("bd_double_arrow", "SizeNWSE"),
        ("fd_double_arrow", "SizeNESW"),
        ("crossed_circle", "No"),
        ("question_arrow", "Help"),
    ];
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        for &(file, ahk_name) in PROBES {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                for (w, h, hash) in parse_xcursor_image_hashes(&bytes) {
                    if w == width && h == height && hash == target {
                        return Some(ahk_name);
                    }
                }
            }
        }
    }
    None
}

/// Cursor snapshot obtained from an opt-in PipeWire/xdg-desktop-portal metadata probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortalCursorSnapshot {
    pub x: i64,
    pub y: i64,
    pub shape: Option<&'static str>,
}

/// Parse a PipeWire cursor probe line `<x> <y> <width> <height> <hex_rgba>` and
/// match the sprite against the active XCursor theme.
pub fn parse_portal_cursor_line(line: &str) -> Option<PortalCursorSnapshot> {
    let mut parts = line.split_whitespace();
    let x = parts.next()?.parse::<i64>().ok()?;
    let y = parts.next()?.parse::<i64>().ok()?;
    let shape = match (parts.next(), parts.next(), parts.next()) {
        (Some(ws), Some(hs), Some(hex)) => {
            let w = ws.parse::<u32>().ok()?;
            let h = hs.parse::<u32>().ok()?;
            let mut pixels = Vec::with_capacity(hex.len() / 2);
            let bytes = hex.as_bytes();
            let mut i = 0;
            while i + 1 < bytes.len() {
                if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i..i + 2]).ok()?, 16) {
                    pixels.push(b);
                }
                i += 2;
            }
            if w > 0 && h > 0 && pixels.len() == (w as usize) * (h as usize) * 4 {
                match_xcursor_bitmap(w, h, &pixels)
            } else {
                None
            }
        }
        _ => None,
    };
    Some(PortalCursorSnapshot { x, y, shape })
}

/// Opt-in PipeWire / `xdg-desktop-portal` ScreenCast (`cursor_mode = 4` metadata)
/// cursor probe, enabled only when `AHK_WAYLAND_PORTAL_CURSOR=1` so normal runs
/// never trigger an interactive portal permission dialog.
pub fn portal_cursor_snapshot() -> Option<PortalCursorSnapshot> {
    if !std::env::var("AHK_WAYLAND_PORTAL_CURSOR")
        .is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "yes" | "on"))
    {
        return None;
    }
    // Allow an external PipeWire helper or cache file at `$XDG_RUNTIME_DIR/ahk/cursor.txt`
    // (`<x> <y> [w h hex_rgba]`) produced by a persistent ScreenCast session.
    let cache = ScriptMailbox::dir().join("cursor.txt");
    if let Ok(line) = std::fs::read_to_string(&cache)
        && let Some(snap) = parse_portal_cursor_line(&line) {
            return Some(snap);
        }
    None
}

/// Infer `A_Cursor` from the AT-SPI2 accessible role at `(x, y)` when neither
/// compositor cursor info nor XFixes is available.
pub fn cursor_shape_from_atspi_role(role: &str) -> &'static str {
    match role.to_ascii_lowercase().as_str() {
        "text" | "entry" | "password text" | "document text" | "document web"
        | "terminal" | "paragraph" => "IBeam",
        "link" | "hyperlink" => "Hand",
        _ => "Arrow",
    }
}

// ---------------------------------------------------------------------------
// 6. Optional OCR fallback for WinGetText on non-AT-SPI Wayland windows
// ---------------------------------------------------------------------------

/// Run `tesseract stdin stdout` on PNG bytes when OCR fallback is requested.
pub fn ocr_png_bytes(png: &[u8]) -> Option<String> {
    let mut child = Command::new("tesseract")
        .args(["stdin", "stdout", "--psm", "6"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(png).ok()?;
    }
    let mut text = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut text);
    }
    let status = child.wait().ok()?;
    if status.success() {
        let trimmed = text.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 7. GNOME Shell D-Bus bridge extension (GNOME 45-48 ESM, no unsafe-mode)
// ---------------------------------------------------------------------------

pub const GNOME_BRIDGE_UUID: &str = "ahk-bridge@ahk.local";
pub const GNOME_BRIDGE_DEST: &str = "org.ahk.GnomeBridge";
pub const GNOME_BRIDGE_PATH: &str = "/org/ahk/GnomeBridge";
pub const GNOME_BRIDGE_IFACE: &str = "org.ahk.GnomeBridge";

pub const GNOME_BRIDGE_METADATA_JSON: &str = r#"{
  "uuid": "ahk-bridge@ahk.local",
  "name": "AHK Wayland Bridge",
  "description": "Exposes local session D-Bus methods for ahk window and cursor automation on GNOME Wayland without unsafe-mode.",
  "shell-version": ["45", "46", "47", "48"],
  "version": 1
}
"#;

pub const GNOME_BRIDGE_EXTENSION_JS: &str = r#"import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

const IFACE_XML = `
<node>
  <interface name="org.ahk.GnomeBridge">
    <method name="ListWindows">
      <arg type="s" direction="out" name="json"/>
    </method>
    <method name="Activate">
      <arg type="x" direction="in" name="pid"/>
      <arg type="s" direction="in" name="title"/>
    </method>
    <method name="MoveResize">
      <arg type="x" direction="in" name="pid"/>
      <arg type="s" direction="in" name="title"/>
      <arg type="i" direction="in" name="x"/>
      <arg type="i" direction="in" name="y"/>
      <arg type="i" direction="in" name="w"/>
      <arg type="i" direction="in" name="h"/>
    </method>
    <method name="SetState">
      <arg type="x" direction="in" name="pid"/>
      <arg type="s" direction="in" name="title"/>
      <arg type="s" direction="in" name="state"/>
    </method>
    <method name="SetAbove">
      <arg type="x" direction="in" name="pid"/>
      <arg type="s" direction="in" name="title"/>
      <arg type="b" direction="in" name="on"/>
    </method>
    <method name="SetOpacity">
      <arg type="x" direction="in" name="pid"/>
      <arg type="s" direction="in" name="title"/>
      <arg type="i" direction="in" name="alpha"/>
    </method>
    <method name="GetCursorPos">
      <arg type="i" direction="out" name="x"/>
      <arg type="i" direction="out" name="y"/>
    </method>
    <method name="GetCursorShape">
      <arg type="s" direction="out" name="shape"/>
    </method>
  </interface>
</node>`;

function findWindow(pid, title) {
    for (const actor of global.get_window_actors()) {
        const w = actor.meta_window;
        if ((pid > 0 && w.get_pid() === pid) || (title && w.get_title() === title)) {
            return { actor, w };
        }
    }
    return null;
}

export default class AhkBridgeExtension extends Extension {
    enable() {
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE_XML, this);
        this._dbus.export(Gio.DBus.session, '/org/ahk/GnomeBridge');
        this._ownerId = Gio.bus_own_name(
            Gio.BusType.SESSION,
            'org.ahk.GnomeBridge',
            Gio.BusNameOwnerFlags.NONE,
            null,
            null,
            null
        );
    }

    disable() {
        if (this._ownerId) {
            Gio.bus_unown_name(this._ownerId);
            this._ownerId = null;
        }
        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }
    }

    ListWindows() {
        const list = global.get_window_actors().map(a => {
            const w = a.meta_window;
            const r = w.get_frame_rect();
            return {
                id: w.get_id(),
                title: w.get_title() || '',
                class: w.get_wm_class() || '',
                pid: w.get_pid(),
                active: w.has_focus(),
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
                minimized: w.minimized,
                maximized: w.get_maximized() !== 0,
                above: w.is_above(),
                opacity: a.get_opacity(),
            };
        });
        return JSON.stringify(list);
    }

    Activate(pid, title) {
        const found = findWindow(pid, title);
        if (found) found.w.activate(global.get_current_time());
    }

    MoveResize(pid, title, x, y, width, height) {
        const found = findWindow(pid, title);
        if (found) found.w.move_resize_frame(false, x, y, width, height);
    }

    SetState(pid, title, state) {
        const found = findWindow(pid, title);
        if (!found) return;
        const w = found.w;
        switch (state) {
            case 'minimize':
            case 'hide': w.minimize(); break;
            case 'maximize': w.maximize(Meta.MaximizeFlags.BOTH); break;
            case 'restore':
            case 'show': w.unmaximize(Meta.MaximizeFlags.BOTH); w.unminimize(); break;
            case 'close': w.delete(global.get_current_time()); break;
            case 'activate': w.activate(global.get_current_time()); break;
        }
    }

    SetAbove(pid, title, on) {
        const found = findWindow(pid, title);
        if (!found) return;
        if (on) found.w.make_above(); else found.w.unmake_above();
    }

    SetOpacity(pid, title, alpha) {
        const found = findWindow(pid, title);
        if (found) found.actor.set_opacity(Math.max(0, Math.min(255, alpha)));
    }

    GetCursorPos() {
        const [x, y] = global.get_pointer();
        return [x, y];
    }

    GetCursorShape() {
        const c = global.display.get_cursor();
        for (const [k, v] of Object.entries(Meta.Cursor)) {
            if (v === c) return k.toLowerCase();
        }
        return 'default';
    }
}
"#;

/// Install the optional GNOME Shell D-Bus bridge extension into
/// `~/.local/share/gnome-shell/extensions/ahk-bridge@ahk.local/`.
pub fn install_gnome_bridge() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME environment variable is not set".to_string())?;
    let dir = home
        .join(".local/share/gnome-shell/extensions")
        .join(GNOME_BRIDGE_UUID);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("could not create extension directory {}: {e}", dir.display()))?;
    std::fs::write(dir.join("metadata.json"), GNOME_BRIDGE_METADATA_JSON)
        .map_err(|e| format!("could not write metadata.json: {e}"))?;
    std::fs::write(dir.join("extension.js"), GNOME_BRIDGE_EXTENSION_JS)
        .map_err(|e| format!("could not write extension.js: {e}"))?;
    let _ = Command::new("gnome-extensions")
        .args(["enable", GNOME_BRIDGE_UUID])
        .status();
    Ok(dir)
}

// Keep unused imports clean on all configurations
#[allow(dead_code)]
fn _keep_cstr(_: &CStr, _: Option<UnixStream>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_win32_messages_for_wayland() {
        assert_eq!(wayland_win32_message_action(0x0010, 0), Some(WaylandWin32Action::Close));
        assert_eq!(wayland_win32_message_action(0x0012, 0), Some(WaylandWin32Action::Quit));
        assert_eq!(wayland_win32_message_action(0x0006, 1), Some(WaylandWin32Action::Activate));
        assert_eq!(wayland_win32_message_action(0x0112, 0xF020), Some(WaylandWin32Action::Minimize));
        assert_eq!(wayland_win32_message_action(0x0112, 0xF030), Some(WaylandWin32Action::Maximize));
        assert_eq!(wayland_win32_message_action(0x0112, 0xF120), Some(WaylandWin32Action::Restore));
        assert_eq!(wayland_win32_message_action(0x0112, 0xF060), Some(WaylandWin32Action::Close));
        assert_eq!(wayland_win32_message_action(0x0102, 0x41), Some(WaylandWin32Action::Char('A')));
        assert_eq!(wayland_win32_message_action(0x0401, 42), Some(WaylandWin32Action::Custom));
        assert_eq!(wayland_win32_message_action(0x004A, 0), Some(WaylandWin32Action::Custom));
    }

    #[test]
    fn parses_desktop_exec_binary_with_env_wrapper() {
        let desktop = "[Desktop Entry]\nName=Editor\nExec=env GDK_BACKEND=wayland /usr/bin/code %F\n";
        assert_eq!(parse_desktop_exec_binary(desktop).as_deref(), Some("code"));
    }

    #[test]
    fn parses_minimal_xcursor_image_chunk_and_hashes_deterministically() {
        // Minimal Xcur header (16 bytes) + 1 TOC entry (12 bytes) + image chunk (36 + 16 bytes)
        let mut buf = Vec::new();
        buf.extend_from_slice(b"Xcur");
        buf.extend_from_slice(&16u32.to_le_bytes()); // header len
        buf.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // version
        buf.extend_from_slice(&1u32.to_le_bytes()); // ntoc
        // TOC: type=0xfffd0002, subtype=2, position=28
        buf.extend_from_slice(&0xfffd_0002u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&28u32.to_le_bytes());
        // Image chunk at offset 28: header(36), type, subtype, version, w=2, h=2, xhot=0, yhot=0, delay=0
        buf.extend_from_slice(&36u32.to_le_bytes());
        buf.extend_from_slice(&0xfffd_0002u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        let pixels = [0xFFu8; 16];
        buf.extend_from_slice(&pixels);

        let hashes = parse_xcursor_image_hashes(&buf);
        assert_eq!(hashes.len(), 1);
        assert_eq!(hashes[0], (2, 2, cursor_bitmap_hash(2, 2, &pixels)));
    }

    #[test]
    fn maps_cursor_hints_and_atspi_roles() {
        assert_eq!(ahk_cursor_name_from_hint("left_ptr"), "Arrow");
        assert_eq!(ahk_cursor_name_from_hint("xterm"), "IBeam");
        assert_eq!(ahk_cursor_name_from_hint("pointer"), "Hand");
        assert_eq!(ahk_cursor_name_from_hint("ns-resize"), "SizeNS");
        assert_eq!(cursor_shape_from_atspi_role("entry"), "IBeam");
        assert_eq!(cursor_shape_from_atspi_role("link"), "Hand");
        assert_eq!(cursor_shape_from_atspi_role("push button"), "Arrow");
    }

    #[test]
    fn script_mailbox_roundtrips_custom_message() {
        let Some(mailbox) = ScriptMailbox::bind_current() else {
            return;
        };
        assert!(ScriptMailbox::send_to(Some(std::process::id()), 0x0405, 11, 22));
        let msgs = mailbox.drain();
        assert_eq!(msgs, vec![(0x0405, 11, 22)]);
    }

    #[test]
    fn parses_portal_cursor_snapshot_lines() {
        let snap = parse_portal_cursor_line("640 360").unwrap();
        assert_eq!(snap.x, 640);
        assert_eq!(snap.y, 360);
        assert_eq!(snap.shape, None);
        assert!(parse_portal_cursor_line("not-a-number").is_none());
    }
}
