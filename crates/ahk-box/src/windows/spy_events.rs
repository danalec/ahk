// Copyright (c) 2026 Dan Alec and contributors
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Native Apache-2.0 Event History Log window for Window Spy.
//!
//! Captures live Keyboard (`WH_KEYBOARD_LL`), Mouse (`WH_MOUSE_LL`), WinAPI
//! (`SetWinEventHook`), COM (Running Object Table + COM UIA focus), and
//! D-Bus (`dbus-monitor` / `busctl`) events with UTC timestamps, Screen/Window/Client
//! coordinates, Win32 context, and UIA element snapshots, with JSON export.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject,
    DrawTextW, FF_DONTCARE, FF_MODERN, FillRect, FrameRect, HBRUSH, HDC, HFONT, HGDIOBJ,
    InvalidateRect, PAINTSTRUCT, BeginPaint, EndPaint, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME,
    RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, SelectObject, SetBkColor, SetBkMode,
    SetTextColor,
};
use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_OWNERDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GetClientRect,
    GetCursorPos, GetDlgItem, GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId,
    HWND_TOPMOST, IDC_ARROW, IsWindow, KillTimer, LoadCursorW, MINMAXINFO, MSG, RegisterClassExW,
    SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DRAWITEM,
    WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SETFONT, WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_XBUTTONDOWN,
    WM_XBUTTONUP, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOPMOST, WS_HSCROLL,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};

use super::clipboard::clipboard_write;
use super::controls::control_classnn;
use super::picker::Classic;
use super::processes::the_path_of_the_process;
use super::spy_gui::{
    DARK_PALETTE, LIGHT_PALETTE, ThemePalette, active_window_and_focus_control,
    apply_control_scrollbar_theme, apply_titlebar_dark_mode, client_screen_rect_tuple,
    create_dpi_font, draw_checkmark, json_str, rect_tuple, scale_px, screen_dpi, window_class_of,
    window_text_timeout, window_title_of,
};
use super::sys::{Wide, the_symbol_of};
use super::toplevel::the_window_and_the_control_under_the_pointer;
use super::uia::{UiaClient, UiaElementInfo};

const MAX_STORED_EVENTS: usize = 10_000;
const MAX_DISPLAY_LINES: usize = 500;
const TIMER_REFRESH_ID: usize = 1;
const REFRESH_INTERVAL_MS: u32 = 100;
const CREATE_NO_WINDOW_U: u32 = 0x0800_0000;

const WH_KEYBOARD_LL_I: i32 = 13;
const WH_MOUSE_LL_I: i32 = 14;
const WINEVENT_OUTOFCONTEXT_U: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS_U: u32 = 0x0002;
const MAPVK_VK_TO_VSC_U: u32 = 0;

const SS_NOPREFIX_U: u32 = 0x0080;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const EM_SETSEL_U: u32 = 0x00B1;
const EM_SCROLLCARET_U: u32 = 0x00B7;
const TRANSPARENT_BK: i32 = 1;
const OPAQUE_BK: i32 = 2;

const IDC_EVT_RECORD: usize = 4001;
const IDC_EVT_KEYBOARD: usize = 4002;
const IDC_EVT_MOUSE: usize = 4003;
const IDC_EVT_MOUSEMOVE: usize = 4004;
const IDC_EVT_WINAPI: usize = 4005;
const IDC_EVT_COM: usize = 4006;
const IDC_EVT_DBUS: usize = 4007;
const IDC_EVT_GRAB_W32: usize = 4008;
const IDC_EVT_GRAB_UIA: usize = 4009;
const IDC_EVT_SAVE_JSON: usize = 4010;
const IDC_EVT_COPY_JSON: usize = 4011;
const IDC_EVT_CLEAR: usize = 4012;
const IDC_EVT_STATUS: usize = 4013;
const IDC_EVT_EDIT_STREAM: usize = 4020;
const IDC_EVT_EDIT_DETAIL: usize = 4021;
const ID_EVT_LBL_STREAM: i32 = 4030;
const ID_EVT_LBL_DETAIL: i32 = 4031;

/// High-level source category of a captured event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventCategory {
    Keyboard,
    Mouse,
    WinApi,
    Com,
    Dbus,
}

impl EventCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Mouse => "mouse",
            Self::WinApi => "winapi",
            Self::Com => "com",
            Self::Dbus => "dbus",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Keyboard => "KEY",
            Self::Mouse => "MOUSE",
            Self::WinApi => "WINAPI",
            Self::Com => "COM",
            Self::Dbus => "DBUS",
        }
    }
}

/// Captured Win32 window and control context at event time.
#[derive(Debug, Clone, Default)]
pub struct Win32EventContext {
    pub hwnd: isize,
    pub title: String,
    pub class: String,
    pub exe: String,
    pub pid: u32,
    pub control_hwnd: isize,
    pub control_classnn: String,
    pub control_text: String,
}

/// Captured Windows UI Automation (UIA) context at event time.
#[derive(Debug, Clone, Default)]
pub struct UiaEventContext {
    pub control_type: String,
    pub name: String,
    pub automation_id: String,
    pub class_name: String,
    pub framework_id: String,
    pub value: Option<String>,
    pub rect: (i32, i32, i32, i32),
    pub path: String,
}

/// Complete captured event record with timestamps, coordinates, and context.
#[derive(Debug, Clone)]
pub struct SpyEventRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub timestamp_iso: String,
    pub elapsed_ms: u64,
    pub category: EventCategory,
    pub event_type: String,
    pub detail: String,
    pub vk: Option<u32>,
    pub scan_code: Option<u32>,
    pub key_name: Option<String>,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub win_x: Option<i32>,
    pub win_y: Option<i32>,
    pub client_x: Option<i32>,
    pub client_y: Option<i32>,
    pub win32: Option<Win32EventContext>,
    pub uia: Option<UiaEventContext>,
}

/// Convert Unix epoch milliseconds into UTC ISO-8601 (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
pub fn format_unix_ms_iso(unix_ms: u64) -> String {
    let millis = unix_ms % 1000;
    let total_secs = unix_ms / 1000;
    let secs_of_day = total_secs % 86_400;
    let days = (total_secs / 86_400) as i64;

    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

fn short_time_from_iso(iso: &str) -> &str {
    iso.get(11..23).unwrap_or(iso)
}

/// Format a single compact line for the Event History Stream view.
pub fn format_event_log_line(rec: &SpyEventRecord) -> String {
    let time = short_time_from_iso(&rec.timestamp_iso);
    let tag = rec.category.short_tag();
    let mut subject = String::new();
    if let Some(k) = &rec.key_name {
        subject.push_str(k);
        if let (Some(vk), Some(sc)) = (rec.vk, rec.scan_code) {
            subject.push_str(&format!(" (VK=0x{vk:02X} SC=0x{sc:02X})"));
        }
    }
    if !rec.detail.is_empty() {
        if !subject.is_empty() {
            subject.push(' ');
        }
        subject.push_str(&rec.detail);
    }

    let mut ctx = String::new();
    if let Some(w) = &rec.win32 {
        let exe = if w.exe.is_empty() { &w.class } else { &w.exe };
        if !exe.is_empty() {
            ctx.push_str(&format!(" | Win: {exe}"));
            if !w.control_classnn.is_empty() {
                ctx.push_str(&format!(" [{}]", w.control_classnn));
            }
        }
    }
    if let Some(u) = &rec.uia {
        ctx.push_str(&format!(" | UIA: {}", u.control_type));
        if !u.name.is_empty() {
            ctx.push_str(&format!(" \"{}\"", single_line_trim(&u.name, 42)));
        } else if !u.automation_id.is_empty() {
            ctx.push_str(&format!(" #{}", u.automation_id));
        }
    }

    format!(
        "#{:04}  {}  [{:<6}]  {:<18} ({},{})  {}{}",
        rec.seq,
        time,
        tag,
        rec.event_type,
        rec.mouse_x,
        rec.mouse_y,
        single_line_trim(&subject, 96),
        ctx
    )
}

/// Format a detailed multi-line summary for the Latest Event Details pane.
pub fn format_event_inspector(rec: &SpyEventRecord) -> String {
    let mut out = format!(
        "Seq:        #{}\r\nTimestamp:  {} (unix_ms: {}, +{} ms)\r\nSource:     {} / {}\r\n",
        rec.seq,
        rec.timestamp_iso,
        rec.timestamp_ms,
        rec.elapsed_ms,
        rec.category.as_str(),
        rec.event_type
    );
    if !rec.detail.is_empty() {
        out.push_str(&format!("Detail:     {}\r\n", rec.detail));
    }
    if rec.key_name.is_some() || rec.vk.is_some() {
        out.push_str(&format!(
            "Key:        {}  (VK=0x{:02X}  SC=0x{:02X})\r\n",
            rec.key_name.as_deref().unwrap_or("-"),
            rec.vk.unwrap_or(0),
            rec.scan_code.unwrap_or(0)
        ));
    }
    let rel_win = match (rec.win_x, rec.win_y) {
        (Some(x), Some(y)) => format!("{x}, {y}"),
        _ => "-".to_string(),
    };
    let rel_cli = match (rec.client_x, rec.client_y) {
        (Some(x), Some(y)) => format!("{x}, {y}"),
        _ => "-".to_string(),
    };
    out.push_str(&format!(
        "Coords:     Screen({}, {})  |  Window({})  |  Client({})\r\n",
        rec.mouse_x, rec.mouse_y, rel_win, rel_cli
    ));

    if let Some(w) = &rec.win32 {
        out.push_str(&format!(
            "\r\n[Win32]     {}  |  ahk_class {}  |  ahk_exe {} (pid {}, hwnd 0x{:X})\r\n",
            single_line_trim(&w.title, 80),
            w.class,
            w.exe,
            w.pid,
            w.hwnd
        ));
        if w.control_hwnd != 0 || !w.control_classnn.is_empty() {
            out.push_str(&format!(
                "[Control]   ClassNN={}  hwnd=0x{:X}  Text=\"{}\"\r\n",
                w.control_classnn,
                w.control_hwnd,
                single_line_trim(&w.control_text, 80)
            ));
        }
    }
    if let Some(u) = &rec.uia {
        out.push_str(&format!(
            "\r\n[UIA]       Type={}  Name=\"{}\"  AutoId=\"{}\"  Class=\"{}\"  Framework={}\r\n",
            u.control_type,
            single_line_trim(&u.name, 72),
            u.automation_id,
            u.class_name,
            u.framework_id
        ));
        if let Some(val) = &u.value {
            out.push_str(&format!(
                "[UIA Value] {}\r\n",
                single_line_trim(val, 96)
            ));
        }
        out.push_str(&format!(
            "[UIA Rect]  x={} y={} w={} h={}\r\n[UIA Path]  {}",
            u.rect.0, u.rect.1, u.rect.2, u.rect.3, u.path
        ));
    }
    out
}

/// Export captured events as a complete Apache-2.0 JSON document.
pub fn events_to_json(records: &[SpyEventRecord]) -> String {
    let exported_ms = now_unix_ms();
    let exported_iso = format_unix_ms_iso(exported_ms);

    let mut items = String::new();
    for (idx, rec) in records.iter().enumerate() {
        if idx > 0 {
            items.push(',');
        }
        let vk_json = rec
            .vk
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let sc_json = rec
            .scan_code
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let key_json = match &rec.key_name {
            Some(k) => json_str(k),
            None => "null".to_string(),
        };
        let win_x_json = rec
            .win_x
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let win_y_json = rec
            .win_y
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let cli_x_json = rec
            .client_x
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let cli_y_json = rec
            .client_y
            .map_or_else(|| "null".to_string(), |v| v.to_string());

        let win32_json = match &rec.win32 {
            Some(w) => format!(
                "{{\"hwnd\":{},\"title\":{},\"class\":{},\"exe\":{},\"pid\":{},\"control_hwnd\":{},\"control_classnn\":{},\"control_text\":{}}}",
                w.hwnd,
                json_str(&w.title),
                json_str(&w.class),
                json_str(&w.exe),
                w.pid,
                w.control_hwnd,
                json_str(&w.control_classnn),
                json_str(&w.control_text)
            ),
            None => "null".to_string(),
        };

        let uia_json = match &rec.uia {
            Some(u) => format!(
                "{{\"control_type\":{},\"name\":{},\"automation_id\":{},\"class_name\":{},\"framework_id\":{},\"value\":{},\"rect\":{{\"left\":{},\"top\":{},\"width\":{},\"height\":{}}},\"path\":{}}}",
                json_str(&u.control_type),
                json_str(&u.name),
                json_str(&u.automation_id),
                json_str(&u.class_name),
                json_str(&u.framework_id),
                match &u.value {
                    Some(v) => json_str(v),
                    None => "null".to_string(),
                },
                u.rect.0,
                u.rect.1,
                u.rect.2,
                u.rect.3,
                json_str(&u.path)
            ),
            None => "null".to_string(),
        };

        items.push_str(&format!(
            "{{\"seq\":{},\"timestamp_ms\":{},\"timestamp_iso\":{},\"elapsed_ms\":{},\"category\":{},\"event_type\":{},\"detail\":{},\"vk\":{},\"scan_code\":{},\"key_name\":{},\"coords\":{{\"screen_x\":{},\"screen_y\":{},\"win_x\":{},\"win_y\":{},\"client_x\":{},\"client_y\":{}}},\"win32\":{},\"uia\":{}}}",
            rec.seq,
            rec.timestamp_ms,
            json_str(&rec.timestamp_iso),
            rec.elapsed_ms,
            json_str(rec.category.as_str()),
            json_str(&rec.event_type),
            json_str(&rec.detail),
            vk_json,
            sc_json,
            key_json,
            rec.mouse_x,
            rec.mouse_y,
            win_x_json,
            win_y_json,
            cli_x_json,
            cli_y_json,
            win32_json,
            uia_json
        ));
    }

    format!(
        "{{\"license\":\"Apache-2.0\",\"generator\":\"AHK Window Spy Event History\",\"exported_at\":{},\"count\":{},\"events\":[{}]}}",
        json_str(&exported_iso),
        records.len(),
        items
    )
}

/// Parse a line emitted by `dbus-monitor --session` or `busctl --user monitor`.
pub fn parse_dbus_monitor_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("signal ") {
        return Some(("DBUS_SIGNAL".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("method call ") {
        return Some(("DBUS_METHOD_CALL".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("method return ") {
        return Some(("DBUS_METHOD_RETURN".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("error ") {
        return Some(("DBUS_ERROR".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(idx) = trimmed.find("Type=signal") {
        return Some(("DBUS_SIGNAL".to_string(), trimmed[idx..].to_string()));
    }
    if let Some(idx) = trimmed.find("Type=method_call") {
        return Some(("DBUS_METHOD_CALL".to_string(), trimmed[idx..].to_string()));
    }
    None
}

fn extract_dbus_summary(rest: &str) -> String {
    let mut iface = None;
    let mut member = None;
    let mut path = None;
    for part in rest.split(';') {
        let p = part.trim();
        if let Some(v) = p.split_whitespace().find_map(|tok| tok.strip_prefix("interface=")) {
            iface = Some(v);
        }
        if let Some(v) = p.split_whitespace().find_map(|tok| tok.strip_prefix("member=")) {
            member = Some(v);
        }
        if let Some(v) = p.split_whitespace().find_map(|tok| tok.strip_prefix("path=")) {
            path = Some(v);
        }
    }
    match (iface, member, path) {
        (Some(i), Some(m), Some(p)) => format!("{i}.{m} ({p})"),
        (Some(i), Some(m), None) => format!("{i}.{m}"),
        _ => rest.to_string(),
    }
}

struct EventFilterFlags {
    recording: AtomicBool,
    track_keyboard: AtomicBool,
    track_mouse: AtomicBool,
    track_mouse_move: AtomicBool,
    track_winapi: AtomicBool,
    track_com: AtomicBool,
    track_dbus: AtomicBool,
    grab_win32: AtomicBool,
    grab_uia: AtomicBool,
    stop: AtomicBool,
}

impl Default for EventFilterFlags {
    fn default() -> Self {
        Self {
            recording: AtomicBool::new(true),
            track_keyboard: AtomicBool::new(true),
            track_mouse: AtomicBool::new(true),
            track_mouse_move: AtomicBool::new(false),
            track_winapi: AtomicBool::new(false),
            track_com: AtomicBool::new(false),
            track_dbus: AtomicBool::new(false),
            grab_win32: AtomicBool::new(true),
            grab_uia: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        }
    }
}

#[derive(Clone, Debug)]
enum RawKind {
    Keyboard {
        vk: u32,
        scan: u32,
        flags: u32,
    },
    Mouse,
    WinApi {
        hwnd: isize,
    },
    Com,
    Dbus,
}

#[derive(Clone, Debug)]
struct RawEvent {
    timestamp_ms: u64,
    category: EventCategory,
    event_type: String,
    detail: String,
    mouse_x: i32,
    mouse_y: i32,
    kind: RawKind,
}

#[derive(Default)]
struct EventLogStore {
    records: VecDeque<SpyEventRecord>,
    next_seq: u64,
    version: u64,
    start_unix_ms: u64,
}

#[repr(C)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
struct MsLlHookStruct {
    pt: POINT,
    mouse_data: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

struct HookSink {
    flags: Arc<EventFilterFlags>,
    tx: SyncSender<RawEvent>,
    last_move_ms: u64,
    last_move_pt: (i32, i32),
}

static HOOK_SINK: Mutex<Option<HookSink>> = Mutex::new(None);

type SetWindowsHookExWFn =
    unsafe extern "system" fn(i32, *const c_void, *mut c_void, u32) -> *mut c_void;
type UnhookWindowsHookExFn = unsafe extern "system" fn(*mut c_void) -> i32;
type CallNextHookExFn =
    unsafe extern "system" fn(*mut c_void, i32, WPARAM, LPARAM) -> LRESULT;
type SetWinEventHookFn =
    unsafe extern "system" fn(u32, u32, *mut c_void, *const c_void, u32, u32, u32) -> *mut c_void;
type UnhookWinEventFn = unsafe extern "system" fn(*mut c_void) -> i32;
type MapVirtualKeyWFn = unsafe extern "system" fn(u32, u32) -> u32;
type GetKeyNameTextWFn = unsafe extern "system" fn(i32, *mut u16, i32) -> i32;
type PostThreadMessageWFn = unsafe extern "system" fn(u32, u32, WPARAM, LPARAM) -> i32;

fn call_next_hook_ex(hhk: *mut c_void, code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static FN: OnceLock<Option<CallNextHookExFn>> = OnceLock::new();
    let func = FN.get_or_init(|| {
        the_symbol_of("user32.dll", "CallNextHookEx")
            .map(|p| unsafe { core::mem::transmute::<*const c_void, CallNextHookExFn>(p) })
    });
    match func {
        Some(f) => unsafe { f(hhk, code, wparam, lparam) },
        None => 0,
    }
}

fn post_thread_quit(tid: u32) {
    if tid == 0 {
        return;
    }
    if let Some(p) = the_symbol_of("user32.dll", "PostThreadMessageW") {
        let f: PostThreadMessageWFn = unsafe { core::mem::transmute(p) };
        unsafe { f(tid, WM_QUIT, 0, 0) };
    }
}

unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let kb = unsafe { &*(lparam as *const KbdLlHookStruct) };
        if let Ok(guard) = HOOK_SINK.try_lock()
            && let Some(sink) = guard.as_ref()
            && sink.flags.recording.load(Ordering::Relaxed)
            && sink.flags.track_keyboard.load(Ordering::Relaxed)
        {
            let msg = wparam as u32;
            let event_type = match msg {
                WM_KEYDOWN => "KeyDown",
                WM_KEYUP => "KeyUp",
                WM_SYSKEYDOWN => "SysKeyDown",
                WM_SYSKEYUP => "SysKeyUp",
                _ => "KeyEvent",
            };
            let (mx, my) = cursor_pos_now();
            let detail = if (kb.flags & 0x10) != 0 {
                "injected".to_string()
            } else {
                String::new()
            };
            let _ = sink.tx.try_send(RawEvent {
                timestamp_ms: now_unix_ms(),
                category: EventCategory::Keyboard,
                event_type: event_type.to_string(),
                detail,
                mouse_x: mx,
                mouse_y: my,
                kind: RawKind::Keyboard {
                    vk: kb.vk_code,
                    scan: kb.scan_code,
                    flags: kb.flags,
                },
            });
        }
    }
    call_next_hook_ex(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let ms = unsafe { &*(lparam as *const MsLlHookStruct) };
        let msg = wparam as u32;
        if let Ok(mut guard) = HOOK_SINK.try_lock()
            && let Some(sink) = guard.as_mut()
            && sink.flags.recording.load(Ordering::Relaxed)
        {
            let now = now_unix_ms();
            let is_move = msg == WM_MOUSEMOVE;
            let wanted = if is_move {
                sink.flags.track_mouse_move.load(Ordering::Relaxed)
            } else {
                sink.flags.track_mouse.load(Ordering::Relaxed)
            };
            if wanted {
                let pass_throttle = if is_move {
                    let dx = (ms.pt.x - sink.last_move_pt.0).abs();
                    let dy = (ms.pt.y - sink.last_move_pt.1).abs();
                    let dt = now.saturating_sub(sink.last_move_ms);
                    if dt >= 50 || dx >= 8 || dy >= 8 {
                        sink.last_move_ms = now;
                        sink.last_move_pt = (ms.pt.x, ms.pt.y);
                        true
                    } else {
                        false
                    }
                } else {
                    true
                };

                if pass_throttle {
                    let (event_type, detail) = match msg {
                        WM_LBUTTONDOWN => ("LButtonDown", String::new()),
                        WM_LBUTTONUP => ("LButtonUp", String::new()),
                        WM_RBUTTONDOWN => ("RButtonDown", String::new()),
                        WM_RBUTTONUP => ("RButtonUp", String::new()),
                        WM_MBUTTONDOWN => ("MButtonDown", String::new()),
                        WM_MBUTTONUP => ("MButtonUp", String::new()),
                        WM_XBUTTONDOWN => {
                            let xbtn = (ms.mouse_data >> 16) & 0xFFFF;
                            ("XButtonDown", format!("button={xbtn}"))
                        }
                        WM_XBUTTONUP => {
                            let xbtn = (ms.mouse_data >> 16) & 0xFFFF;
                            ("XButtonUp", format!("button={xbtn}"))
                        }
                        WM_MOUSEWHEEL => {
                            let delta = ((ms.mouse_data >> 16) as u16) as i16;
                            ("WheelVertical", format!("delta={delta}"))
                        }
                        WM_MOUSEHWHEEL => {
                            let delta = ((ms.mouse_data >> 16) as u16) as i16;
                            ("WheelHorizontal", format!("delta={delta}"))
                        }
                        WM_MOUSEMOVE => ("MouseMove", String::new()),
                        other => ("MouseEvent", format!("msg=0x{other:X}")),
                    };
                    let _ = sink.tx.try_send(RawEvent {
                        timestamp_ms: now,
                        category: EventCategory::Mouse,
                        event_type: event_type.to_string(),
                        detail,
                        mouse_x: ms.pt.x,
                        mouse_y: ms.pt.y,
                        kind: RawKind::Mouse,
                    });
                }
            }
        }
    }
    call_next_hook_ex(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: *mut c_void,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    let Some(name) = winapi_event_name(event, id_object, id_child) else {
        return;
    };
    if let Ok(guard) = HOOK_SINK.try_lock()
        && let Some(sink) = guard.as_ref()
        && sink.flags.recording.load(Ordering::Relaxed)
        && sink.flags.track_winapi.load(Ordering::Relaxed)
    {
        let (mx, my) = cursor_pos_now();
        let hwnd_val = hwnd as isize;
        let _ = sink.tx.try_send(RawEvent {
            timestamp_ms: now_unix_ms(),
            category: EventCategory::WinApi,
            event_type: name.to_string(),
            detail: format!("event=0x{event:04X} obj={id_object} child={id_child} hwnd=0x{hwnd_val:X}"),
            mouse_x: mx,
            mouse_y: my,
            kind: RawKind::WinApi {
                hwnd: hwnd_val,
            },
        });
    }
}

fn winapi_event_name(event: u32, id_object: i32, id_child: i32) -> Option<&'static str> {
    match event {
        0x0003 => Some("EVENT_SYSTEM_FOREGROUND"),
        0x0004 => Some("EVENT_SYSTEM_MENUSTART"),
        0x0005 => Some("EVENT_SYSTEM_MENUEND"),
        0x0006 => Some("EVENT_SYSTEM_MENUPOPUPSTART"),
        0x000A => Some("EVENT_SYSTEM_MOVESIZESTART"),
        0x000B => Some("EVENT_SYSTEM_MOVESIZEEND"),
        0x0010 => Some("EVENT_SYSTEM_DIALOGSTART"),
        0x0011 => Some("EVENT_SYSTEM_DIALOGEND"),
        0x0016 => Some("EVENT_SYSTEM_MINIMIZESTART"),
        0x0017 => Some("EVENT_SYSTEM_MINIMIZEEND"),
        0x8002 if id_object == 0 && id_child == 0 => Some("EVENT_OBJECT_SHOW"),
        0x8003 if id_object == 0 && id_child == 0 => Some("EVENT_OBJECT_HIDE"),
        0x8005 => Some("EVENT_OBJECT_FOCUS"),
        0x800C if id_object == 0 && id_child == 0 => Some("EVENT_OBJECT_NAMECHANGE"),
        0x8013 => Some("EVENT_OBJECT_INVOKED"),
        _ => None,
    }
}

/// Enumerate display names registered in the Windows COM Running Object Table (ROT).
pub fn enumerate_com_rot() -> Result<Vec<String>, String> {
    let get_rot_addr = the_symbol_of("ole32.dll", "GetRunningObjectTable")
        .ok_or_else(|| "GetRunningObjectTable unavailable".to_string())?;
    let create_bctx_addr = the_symbol_of("ole32.dll", "CreateBindCtx")
        .ok_or_else(|| "CreateBindCtx unavailable".to_string())?;

    type GetRunningObjectTableFn = unsafe extern "system" fn(u32, *mut *mut c_void) -> i32;
    type CreateBindCtxFn = unsafe extern "system" fn(u32, *mut *mut c_void) -> i32;
    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
    type EnumRunningFn = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type EnumNextFn =
        unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, *mut u32) -> i32;
    type GetDisplayNameFn = unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut *mut u16,
    ) -> i32;

    struct ComGuard(*mut c_void);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let vtbl = *(self.0 as *const *const *const c_void);
                    let release: ReleaseFn = core::mem::transmute(*vtbl.add(2));
                    release(self.0);
                }
            }
        }
    }

    unsafe {
        let get_rot: GetRunningObjectTableFn = core::mem::transmute(get_rot_addr);
        let create_bctx: CreateBindCtxFn = core::mem::transmute(create_bctx_addr);

        let mut rot_ptr: *mut c_void = std::ptr::null_mut();
        let hr = get_rot(0, &mut rot_ptr);
        if hr < 0 || rot_ptr.is_null() {
            return Err(format!("GetRunningObjectTable failed: 0x{hr:08X}"));
        }
        let _rot_guard = ComGuard(rot_ptr);

        let mut bctx_ptr: *mut c_void = std::ptr::null_mut();
        let hr = create_bctx(0, &mut bctx_ptr);
        if hr < 0 || bctx_ptr.is_null() {
            return Err(format!("CreateBindCtx failed: 0x{hr:08X}"));
        }
        let _bctx_guard = ComGuard(bctx_ptr);

        let rot_vtbl = *(rot_ptr as *const *const *const c_void);
        let enum_running: EnumRunningFn = core::mem::transmute(*rot_vtbl.add(9));
        let mut enum_ptr: *mut c_void = std::ptr::null_mut();
        let hr = enum_running(rot_ptr, &mut enum_ptr);
        if hr < 0 || enum_ptr.is_null() {
            return Err(format!("IRunningObjectTable::EnumRunning failed: 0x{hr:08X}"));
        }
        let _enum_guard = ComGuard(enum_ptr);

        let enum_vtbl = *(enum_ptr as *const *const *const c_void);
        let next_fn: EnumNextFn = core::mem::transmute(*enum_vtbl.add(3));

        let mut names = Vec::new();
        for _ in 0..256 {
            let mut moniker: *mut c_void = std::ptr::null_mut();
            let mut fetched = 0u32;
            let hr = next_fn(enum_ptr, 1, &mut moniker, &mut fetched);
            if hr != 0 || fetched == 0 || moniker.is_null() {
                break;
            }
            let _moniker_guard = ComGuard(moniker);
            let mon_vtbl = *(moniker as *const *const *const c_void);
            let get_name: GetDisplayNameFn = core::mem::transmute(*mon_vtbl.add(20));
            let mut pwsz: *mut u16 = std::ptr::null_mut();
            if get_name(moniker, bctx_ptr, std::ptr::null_mut(), &mut pwsz) >= 0 && !pwsz.is_null()
            {
                let mut len = 0usize;
                while len < 1024 && *pwsz.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(core::slice::from_raw_parts(pwsz, len));
                CoTaskMemFree(pwsz.cast());
                if !s.is_empty() {
                    names.push(s);
                }
            }
        }
        names.sort();
        names.dedup();
        Ok(names)
    }
}

fn spawn_dbus_monitor_child() -> Result<Child, String> {
    for (prog, args) in [
        ("dbus-monitor", &["--session"][..]),
        ("busctl", &["--user", "monitor"][..]),
    ] {
        match Command::new(prog)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW_U)
            .spawn()
        {
            Ok(child) => return Ok(child),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => return Err(format!("{prog} spawn error: {err}")),
        }
    }
    Err("No session D-Bus monitor binary found on PATH (`dbus-monitor` / `busctl`)".to_string())
}

struct MonitorWorkers {
    flags: Arc<EventFilterFlags>,
    hook_tid: Arc<AtomicU32>,
    hook_thread: Option<JoinHandle<()>>,
    monitor_thread: Option<JoinHandle<()>>,
    enrich_thread: Option<JoinHandle<()>>,
}

impl MonitorWorkers {
    fn start(store: Arc<Mutex<EventLogStore>>) -> Self {
        let flags = Arc::new(EventFilterFlags::default());
        let hook_tid = Arc::new(AtomicU32::new(0));
        let (tx, rx) = mpsc::sync_channel::<RawEvent>(2048);

        if let Ok(mut guard) = HOOK_SINK.lock() {
            *guard = Some(HookSink {
                flags: Arc::clone(&flags),
                tx: tx.clone(),
                last_move_ms: 0,
                last_move_pt: (i32::MIN, i32::MIN),
            });
        }

        // Thread 1: Low-level Keyboard/Mouse hooks & SetWinEventHook message loop.
        let hook_flags = Arc::clone(&flags);
        let hook_tid_clone = Arc::clone(&hook_tid);
        let hook_thread = std::thread::spawn(move || {
            let tid = unsafe { GetCurrentThreadId() };
            hook_tid_clone.store(tid, Ordering::Release);

            let set_hook = the_symbol_of("user32.dll", "SetWindowsHookExW")
                .map(|p| unsafe { core::mem::transmute::<*const c_void, SetWindowsHookExWFn>(p) });
            let unhook = the_symbol_of("user32.dll", "UnhookWindowsHookEx")
                .map(|p| unsafe { core::mem::transmute::<*const c_void, UnhookWindowsHookExFn>(p) });
            let set_win_event = the_symbol_of("user32.dll", "SetWinEventHook")
                .map(|p| unsafe { core::mem::transmute::<*const c_void, SetWinEventHookFn>(p) });
            let unhook_win_event = the_symbol_of("user32.dll", "UnhookWinEvent")
                .map(|p| unsafe { core::mem::transmute::<*const c_void, UnhookWinEventFn>(p) });

            let mut kbd_hook: *mut c_void = std::ptr::null_mut();
            let mut ms_hook: *mut c_void = std::ptr::null_mut();
            let mut we_sys: *mut c_void = std::ptr::null_mut();
            let mut we_obj: *mut c_void = std::ptr::null_mut();

            if let Some(f) = set_hook {
                let hmod = unsafe { GetModuleHandleW(std::ptr::null()) };
                kbd_hook = unsafe {
                    f(
                        WH_KEYBOARD_LL_I,
                        low_level_keyboard_proc as *const () as *const c_void,
                        hmod.cast(),
                        0,
                    )
                };
                ms_hook = unsafe {
                    f(
                        WH_MOUSE_LL_I,
                        low_level_mouse_proc as *const () as *const c_void,
                        hmod.cast(),
                        0,
                    )
                };
            }
            if let Some(f) = set_win_event {
                let proc_ptr = win_event_proc as *const () as *const c_void;
                let flags_we = WINEVENT_OUTOFCONTEXT_U | WINEVENT_SKIPOWNPROCESS_U;
                we_sys = unsafe {
                    f(
                        0x0003,
                        0x0017,
                        std::ptr::null_mut(),
                        proc_ptr,
                        0,
                        0,
                        flags_we,
                    )
                };
                we_obj = unsafe {
                    f(
                        0x8002,
                        0x8013,
                        std::ptr::null_mut(),
                        proc_ptr,
                        0,
                        0,
                        flags_we,
                    )
                };
            }

            unsafe {
                let mut msg: MSG = core::mem::zeroed();
                while !hook_flags.stop.load(Ordering::Relaxed)
                    && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0
                {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            if let Some(f) = unhook {
                if !kbd_hook.is_null() {
                    unsafe { f(kbd_hook) };
                }
                if !ms_hook.is_null() {
                    unsafe { f(ms_hook) };
                }
            }
            if let Some(f) = unhook_win_event {
                if !we_sys.is_null() {
                    unsafe { f(we_sys) };
                }
                if !we_obj.is_null() {
                    unsafe { f(we_obj) };
                }
            }
            if let Ok(mut guard) = HOOK_SINK.lock() {
                *guard = None;
            }
        });

        // Thread 2: COM (ROT + COM UIA focus) and D-Bus monitor thread.
        let mon_flags = Arc::clone(&flags);
        let mon_tx = tx.clone();
        let monitor_thread = std::thread::spawn(move || {
            let coinit_ok = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) } >= 0;
            let uia = UiaClient::new().ok();
            let own_pid = unsafe { GetCurrentProcessId() };

            let mut prev_rot: Option<Vec<String>> = None;
            let mut last_com_focus = String::new();
            let mut tick = 0u32;
            let mut dbus_child: Option<Child> = None;
            let mut dbus_reader: Option<JoinHandle<()>> = None;
            let mut dbus_reported_absent = false;

            while !mon_flags.stop.load(Ordering::Relaxed) {
                let recording = mon_flags.recording.load(Ordering::Relaxed);
                let com_on = recording && mon_flags.track_com.load(Ordering::Relaxed);
                let dbus_on = recording && mon_flags.track_dbus.load(Ordering::Relaxed);

                if com_on {
                    if tick.is_multiple_of(4)
                        && let Ok(curr_rot) = enumerate_com_rot()
                    {
                        match &prev_rot {
                            None => {
                                let preview: Vec<&str> =
                                    curr_rot.iter().take(6).map(String::as_str).collect();
                                let suffix = if curr_rot.len() > 6 { " ..." } else { "" };
                                let detail = format!(
                                    "count={} [{}]{suffix}",
                                    curr_rot.len(),
                                    preview.join(", ")
                                );
                                let (mx, my) = cursor_pos_now();
                                let _ = mon_tx.try_send(RawEvent {
                                    timestamp_ms: now_unix_ms(),
                                    category: EventCategory::Com,
                                    event_type: "COM_ROT_ACTIVE".to_string(),
                                    detail,
                                    mouse_x: mx,
                                    mouse_y: my,
                                    kind: RawKind::Com,
                                });
                            }
                            Some(prev) => {
                                let (mx, my) = cursor_pos_now();
                                for item in &curr_rot {
                                    if !prev.iter().any(|p| p == item) {
                                        let _ = mon_tx.try_send(RawEvent {
                                            timestamp_ms: now_unix_ms(),
                                            category: EventCategory::Com,
                                            event_type: "COM_ROT_ADDED".to_string(),
                                            detail: item.clone(),
                                            mouse_x: mx,
                                            mouse_y: my,
                                            kind: RawKind::Com,
                                        });
                                    }
                                }
                                for item in prev {
                                    if !curr_rot.iter().any(|c| c == item) {
                                        let _ = mon_tx.try_send(RawEvent {
                                            timestamp_ms: now_unix_ms(),
                                            category: EventCategory::Com,
                                            event_type: "COM_ROT_REMOVED".to_string(),
                                            detail: item.clone(),
                                            mouse_x: mx,
                                            mouse_y: my,
                                            kind: RawKind::Com,
                                        });
                                    }
                                }
                            }
                        }
                        prev_rot = Some(curr_rot);
                    }

                    if let Some(client) = uia.as_ref()
                        && let Some(elem) = client.focused_element()
                        && elem.process_id != own_pid as i32
                    {
                        let sig = format!(
                            "{}|{}|{}|{}",
                            elem.control_type, elem.name, elem.automation_id, elem.native_hwnd
                        );
                        if sig != last_com_focus {
                            last_com_focus = sig;
                            let (mx, my) = cursor_pos_now();
                            let _ = mon_tx.try_send(RawEvent {
                                timestamp_ms: now_unix_ms(),
                                category: EventCategory::Com,
                                event_type: "COM_UIA_FOCUS".to_string(),
                                detail: elem.format_one_line(),
                                mouse_x: mx,
                                mouse_y: my,
                                kind: RawKind::Com,
                            });
                        }
                    }
                } else {
                    prev_rot = None;
                    last_com_focus.clear();
                }

                if dbus_on {
                    if dbus_child.is_none() && !dbus_reported_absent {
                        match spawn_dbus_monitor_child() {
                            Ok(mut child) => {
                                if let Some(stdout) = child.stdout.take() {
                                    let reader_tx = mon_tx.clone();
                                    let reader_flags = Arc::clone(&mon_flags);
                                    let jh = std::thread::spawn(move || {
                                        let reader = BufReader::new(stdout);
                                        for line in reader.lines().map_while(Result::ok) {
                                            if reader_flags.stop.load(Ordering::Relaxed) {
                                                break;
                                            }
                                            if let Some((ev_type, detail)) =
                                                parse_dbus_monitor_line(&line)
                                            {
                                                let (mx, my) = cursor_pos_now();
                                                let _ = reader_tx.try_send(RawEvent {
                                                    timestamp_ms: now_unix_ms(),
                                                    category: EventCategory::Dbus,
                                                    event_type: ev_type,
                                                    detail,
                                                    mouse_x: mx,
                                                    mouse_y: my,
                                                    kind: RawKind::Dbus,
                                                });
                                            }
                                        }
                                    });
                                    dbus_reader = Some(jh);
                                }
                                dbus_child = Some(child);
                            }
                            Err(msg) => {
                                dbus_reported_absent = true;
                                let (mx, my) = cursor_pos_now();
                                let _ = mon_tx.try_send(RawEvent {
                                    timestamp_ms: now_unix_ms(),
                                    category: EventCategory::Dbus,
                                    event_type: "DBUS_STATUS".to_string(),
                                    detail: msg,
                                    mouse_x: mx,
                                    mouse_y: my,
                                    kind: RawKind::Dbus,
                                });
                            }
                        }
                    }
                } else {
                    if !mon_flags.track_dbus.load(Ordering::Relaxed) {
                        dbus_reported_absent = false;
                    }
                    if let Some(mut child) = dbus_child.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    if let Some(jh) = dbus_reader.take() {
                        let _ = jh.join();
                    }
                }

                tick = tick.wrapping_add(1);
                std::thread::sleep(Duration::from_millis(250));
            }

            if let Some(mut child) = dbus_child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(jh) = dbus_reader.take() {
                let _ = jh.join();
            }
            drop(uia);
            if coinit_ok {
                unsafe { CoUninitialize() };
            }
        });

        // Thread 3: Enrichment thread (key names, Win32 context, UIA snapshot).
        let enr_flags = Arc::clone(&flags);
        let enr_store = Arc::clone(&store);
        let enrich_thread = std::thread::spawn(move || {
            let coinit_ok = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) } >= 0;
            let uia = UiaClient::new().ok();

            loop {
                if enr_flags.stop.load(Ordering::Relaxed) {
                    break;
                }
                match rx.recv_timeout(Duration::from_millis(120)) {
                    Ok(raw) => {
                        let rec = enrich_raw_event(&raw, &enr_flags, uia.as_ref());
                        if let Ok(mut guard) = enr_store.lock() {
                            if guard.start_unix_ms == 0 {
                                guard.start_unix_ms = rec.timestamp_ms;
                            }
                            let seq = guard.next_seq + 1;
                            guard.next_seq = seq;
                            let elapsed_ms = rec.timestamp_ms.saturating_sub(guard.start_unix_ms);
                            let mut finalized = rec;
                            finalized.seq = seq;
                            finalized.elapsed_ms = elapsed_ms;
                            if guard.records.len() >= MAX_STORED_EVENTS {
                                guard.records.pop_front();
                            }
                            guard.records.push_back(finalized);
                            guard.version = guard.version.wrapping_add(1);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }

            drop(uia);
            if coinit_ok {
                unsafe { CoUninitialize() };
            }
        });

        Self {
            flags,
            hook_tid,
            hook_thread: Some(hook_thread),
            monitor_thread: Some(monitor_thread),
            enrich_thread: Some(enrich_thread),
        }
    }

    fn shutdown(&mut self) {
        self.flags.stop.store(true, Ordering::Relaxed);
        post_thread_quit(self.hook_tid.load(Ordering::Acquire));
        if let Some(h) = self.hook_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.monitor_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.enrich_thread.take() {
            let _ = h.join();
        }
    }
}

fn enrich_raw_event(
    raw: &RawEvent,
    flags: &EventFilterFlags,
    uia: Option<&UiaClient>,
) -> SpyEventRecord {
    let grab_w32 = flags.grab_win32.load(Ordering::Relaxed);
    let grab_uia = flags.grab_uia.load(Ordering::Relaxed);

    let (vk, scan_code, key_name, detail) = match raw.kind {
        RawKind::Keyboard { vk, scan, flags: kflags } => {
            let name = resolve_key_name(vk, scan, kflags);
            let d = if raw.detail.is_empty() {
                name.clone()
            } else {
                format!("{name} ({})", raw.detail)
            };
            (Some(vk), Some(scan), Some(name), d)
        }
        _ => (None, None, None, raw.detail.clone()),
    };

    let (win_hwnd, ctrl_hwnd) = match raw.kind {
        RawKind::WinApi { hwnd, .. } if hwnd != 0 => (hwnd as i64, 0),
        RawKind::Mouse => {
            the_window_and_the_control_under_the_pointer(raw.mouse_x as i64, raw.mouse_y as i64, false)
        }
        RawKind::Keyboard { .. } | RawKind::Com | RawKind::Dbus | RawKind::WinApi { .. } => {
            active_window_and_focus_control()
        }
    };

    let (win_x, win_y, client_x, client_y) = if win_hwnd != 0 {
        let wrect = rect_tuple(win_hwnd as HWND);
        let crect = client_screen_rect_tuple(win_hwnd as HWND);
        (
            Some(raw.mouse_x - wrect.0),
            Some(raw.mouse_y - wrect.1),
            Some(raw.mouse_x - crect.0),
            Some(raw.mouse_y - crect.1),
        )
    } else {
        (None, None, None, None)
    };

    let win32 = if grab_w32 && win_hwnd != 0 {
        let whwnd = win_hwnd as HWND;
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(whwnd, &mut pid) };
        let title = window_title_of(whwnd);
        let class = window_class_of(whwnd);
        let exe = if pid != 0 {
            the_path_of_the_process(pid)
                .and_then(|p| {
                    std::path::Path::new(&p)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        let ch = if ctrl_hwnd != 0 && ctrl_hwnd != win_hwnd {
            ctrl_hwnd as HWND
        } else {
            std::ptr::null_mut()
        };
        let control_classnn = if !ch.is_null() {
            control_classnn(ch)
        } else {
            String::new()
        };
        let control_text = if !ch.is_null() {
            window_text_timeout(ch, 256)
        } else {
            String::new()
        };
        Some(Win32EventContext {
            hwnd: win_hwnd as isize,
            title,
            class,
            exe,
            pid,
            control_hwnd: ch as isize,
            control_classnn,
            control_text,
        })
    } else {
        None
    };

    let uia_ctx = if grab_uia {
        uia.and_then(|client| {
            let elem = match raw.kind {
                RawKind::Mouse => client
                    .element_from_point(raw.mouse_x, raw.mouse_y)
                    .or_else(|| {
                        if win_hwnd != 0 {
                            client.element_from_hwnd(win_hwnd as isize)
                        } else {
                            None
                        }
                    }),
                RawKind::WinApi { hwnd, .. } if hwnd != 0 => {
                    client.element_from_hwnd(hwnd).or_else(|| client.focused_element())
                }
                _ => client.focused_element().or_else(|| {
                    if win_hwnd != 0 {
                        client.element_from_hwnd(win_hwnd as isize)
                    } else {
                        None
                    }
                }),
            };
            elem.map(|e| uia_context_from_info(&e))
        })
    } else {
        None
    };

    SpyEventRecord {
        seq: 0,
        timestamp_ms: raw.timestamp_ms,
        timestamp_iso: format_unix_ms_iso(raw.timestamp_ms),
        elapsed_ms: 0,
        category: raw.category,
        event_type: raw.event_type.clone(),
        detail,
        vk,
        scan_code,
        key_name,
        mouse_x: raw.mouse_x,
        mouse_y: raw.mouse_y,
        win_x,
        win_y,
        client_x,
        client_y,
        win32,
        uia: uia_ctx,
    }
}

fn uia_context_from_info(e: &UiaElementInfo) -> UiaEventContext {
    UiaEventContext {
        control_type: e.control_type.to_string(),
        name: e.name.clone(),
        automation_id: e.automation_id.clone(),
        class_name: e.class_name.clone(),
        framework_id: e.framework_id.clone(),
        value: e.value.clone(),
        rect: (e.rect.left, e.rect.top, e.rect.width(), e.rect.height()),
        path: e.path.clone(),
    }
}

fn resolve_key_name(vk: u32, scan_code: u32, ll_flags: u32) -> String {
    if let Some(known) = fallback_vk_name(vk) {
        return known.to_string();
    }
    let map_vk = the_symbol_of("user32.dll", "MapVirtualKeyW")
        .map(|p| unsafe { core::mem::transmute::<*const c_void, MapVirtualKeyWFn>(p) });
    let get_key_text = the_symbol_of("user32.dll", "GetKeyNameTextW")
        .map(|p| unsafe { core::mem::transmute::<*const c_void, GetKeyNameTextWFn>(p) });

    if let (Some(map_fn), Some(text_fn)) = (map_vk, get_key_text) {
        let mut sc = scan_code;
        if sc == 0 {
            sc = unsafe { map_fn(vk, MAPVK_VK_TO_VSC_U) };
        }
        if sc != 0 {
            let mut lparam = ((sc & 0xFF) as i32) << 16;
            if (ll_flags & 0x01) != 0 {
                lparam |= 1 << 24;
            }
            let mut buf = [0u16; 64];
            let len = unsafe { text_fn(lparam, buf.as_mut_ptr(), buf.len() as i32) };
            if len > 0 {
                return String::from_utf16_lossy(&buf[..len as usize]);
            }
        }
    }
    if (b'A' as u32..=b'Z' as u32).contains(&vk) || (b'0' as u32..=b'9' as u32).contains(&vk) {
        return char::from_u32(vk).map_or_else(|| format!("VK_0x{vk:02X}"), |c| c.to_string());
    }
    format!("VK_0x{vk:02X}")
}

fn fallback_vk_name(vk: u32) -> Option<&'static str> {
    match vk {
        0x08 => Some("Backspace"),
        0x09 => Some("Tab"),
        0x0D => Some("Enter"),
        0x13 => Some("Pause"),
        0x14 => Some("CapsLock"),
        0x1B => Some("Esc"),
        0x20 => Some("Space"),
        0x21 => Some("PgUp"),
        0x22 => Some("PgDn"),
        0x23 => Some("End"),
        0x24 => Some("Home"),
        0x25 => Some("Left"),
        0x26 => Some("Up"),
        0x27 => Some("Right"),
        0x28 => Some("Down"),
        0x2C => Some("PrintScreen"),
        0x2D => Some("Insert"),
        0x2E => Some("Delete"),
        0x5B => Some("LWin"),
        0x5C => Some("RWin"),
        0x5D => Some("AppsKey"),
        0x70..=0x87 => Some(match vk {
            0x70 => "F1",
            0x71 => "F2",
            0x72 => "F3",
            0x73 => "F4",
            0x74 => "F5",
            0x75 => "F6",
            0x76 => "F7",
            0x77 => "F8",
            0x78 => "F9",
            0x79 => "F10",
            0x7A => "F11",
            0x7B => "F12",
            0x7C => "F13",
            0x7D => "F14",
            0x7E => "F15",
            0x7F => "F16",
            0x80 => "F17",
            0x81 => "F18",
            0x82 => "F19",
            0x83 => "F20",
            0x84 => "F21",
            0x85 => "F22",
            0x86 => "F23",
            _ => "F24",
        }),
        0xA0 => Some("LShift"),
        0xA1 => Some("RShift"),
        0xA2 => Some("LCtrl"),
        0xA3 => Some("RCtrl"),
        0xA4 => Some("LAlt"),
        0xA5 => Some("RAlt"),
        _ => None,
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn cursor_pos_now() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        (pt.x, pt.y)
    } else {
        (0, 0)
    }
}

fn single_line_trim(text: &str, max_chars: usize) -> String {
    let clean: String = text
        .chars()
        .take(max_chars)
        .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
        .collect();
    if text.chars().count() > max_chars {
        format!("{clean}...")
    } else {
        clean
    }
}

struct EventLogData {
    store: Arc<Mutex<EventLogStore>>,
    workers: MonitorWorkers,
    dpi: i32,
    is_dark: bool,
    palette: ThemePalette,
    bg_brush: HBRUSH,
    card_brush: HBRUSH,
    border_brush: HBRUSH,
    btn_brush: HBRUSH,
    btn_pressed_brush: HBRUSH,
    accent_brush: HBRUSH,
    ui_font: HFONT,
    header_font: HFONT,
    mono_font: HFONT,
    btn_record: HWND,
    chk_keyboard: HWND,
    chk_mouse: HWND,
    chk_mouse_move: HWND,
    chk_winapi: HWND,
    chk_com: HWND,
    chk_dbus: HWND,
    chk_grab_w32: HWND,
    chk_grab_uia: HWND,
    btn_save_json: HWND,
    btn_copy_json: HWND,
    btn_clear: HWND,
    status_label: HWND,
    edit_stream: HWND,
    edit_detail: HWND,
    card_rects: [RECT; 2],
    toolbar_line_y: i32,
    footer_line_y: i32,
    last_version: u64,
    last_status: String,
    start_instant: Instant,
}

unsafe fn rebuild_event_brushes(data: &mut EventLogData) {
    unsafe {
        for b in [
            data.bg_brush,
            data.card_brush,
            data.border_brush,
            data.btn_brush,
            data.btn_pressed_brush,
            data.accent_brush,
        ] {
            if !b.is_null() {
                DeleteObject(b);
            }
        }
        data.bg_brush = CreateSolidBrush(data.palette.bg);
        data.card_brush = CreateSolidBrush(data.palette.card_bg);
        data.border_brush = CreateSolidBrush(data.palette.border);
        data.btn_brush = CreateSolidBrush(data.palette.btn_bg);
        data.btn_pressed_brush = CreateSolidBrush(data.palette.btn_pressed);
        data.accent_brush = CreateSolidBrush(data.palette.accent);
    }
}

/// Open the Event History Log window or bring the existing one to focus.
pub(crate) unsafe fn open_or_focus_event_log(_owner: HWND, slot: &mut HWND, is_dark: bool) {
    if !slot.is_null() && unsafe { IsWindow(*slot) } != 0 {
        unsafe {
            ShowWindow(*slot, SW_SHOW);
            SetWindowPos(*slot, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            SetForegroundWindow(*slot);
            sync_event_log_theme(*slot, is_dark);
        }
        return;
    }

    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_name = Wide::of("AhkWindowSpyEventLog");
    let cls = WNDCLASSEXW {
        cbSize: core::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(event_log_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&cls) };

    let dpi = screen_dpi();
    let palette = if is_dark { DARK_PALETTE } else { LIGHT_PALETTE };
    let store = Arc::new(Mutex::new(EventLogStore::default()));
    let workers = MonitorWorkers::start(Arc::clone(&store));

    let mut boxed = Box::new(EventLogData {
        store,
        workers,
        dpi,
        is_dark,
        palette,
        bg_brush: std::ptr::null_mut(),
        card_brush: std::ptr::null_mut(),
        border_brush: std::ptr::null_mut(),
        btn_brush: std::ptr::null_mut(),
        btn_pressed_brush: std::ptr::null_mut(),
        accent_brush: std::ptr::null_mut(),
        ui_font: create_dpi_font("Segoe UI", 9, 400, dpi, FF_DONTCARE as u32),
        header_font: create_dpi_font("Segoe UI", 9, 600, dpi, FF_DONTCARE as u32),
        mono_font: create_dpi_font("Consolas", 9, 400, dpi, FF_MODERN as u32),
        btn_record: std::ptr::null_mut(),
        chk_keyboard: std::ptr::null_mut(),
        chk_mouse: std::ptr::null_mut(),
        chk_mouse_move: std::ptr::null_mut(),
        chk_winapi: std::ptr::null_mut(),
        chk_com: std::ptr::null_mut(),
        chk_dbus: std::ptr::null_mut(),
        chk_grab_w32: std::ptr::null_mut(),
        chk_grab_uia: std::ptr::null_mut(),
        btn_save_json: std::ptr::null_mut(),
        btn_copy_json: std::ptr::null_mut(),
        btn_clear: std::ptr::null_mut(),
        status_label: std::ptr::null_mut(),
        edit_stream: std::ptr::null_mut(),
        edit_detail: std::ptr::null_mut(),
        card_rects: [RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        }; 2],
        toolbar_line_y: 0,
        footer_line_y: 0,
        last_version: u64::MAX,
        last_status: String::new(),
        start_instant: Instant::now(),
    });
    unsafe { rebuild_event_brushes(&mut boxed) };
    let ptr = Box::into_raw(boxed);

    let win_w = scale_px(988, dpi);
    let win_h = scale_px(610, dpi);
    let title = Wide::of("AHK Window Spy \u{2014} Event History Log");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            ptr.cast(),
        )
    };
    if hwnd.is_null() {
        unsafe {
            let mut b = Box::from_raw(ptr);
            b.workers.shutdown();
            cleanup_event_resources(&b);
        }
        return;
    }
    *slot = hwnd;
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Synchronize the Event History Log window theme with Window Spy's active theme.
pub(crate) unsafe fn sync_event_log_theme(hwnd: HWND, is_dark: bool) {
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return;
    }
    let ptr = unsafe {
        GetWindowLongPtrW(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
        )
    } as *mut EventLogData;
    if !ptr.is_null() {
        unsafe { apply_event_theme(hwnd, &mut *ptr, is_dark, true) };
    }
}

unsafe fn apply_event_theme(
    hwnd: HWND,
    data: &mut EventLogData,
    is_dark: bool,
    force_refresh: bool,
) {
    if data.is_dark != is_dark || force_refresh {
        data.is_dark = is_dark;
        data.palette = if is_dark { DARK_PALETTE } else { LIGHT_PALETTE };
        unsafe { rebuild_event_brushes(data) };
        apply_titlebar_dark_mode(hwnd, is_dark);
        apply_control_scrollbar_theme(data.edit_stream, is_dark);
        apply_control_scrollbar_theme(data.edit_detail, is_dark);
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            RedrawWindow(
                hwnd,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME | RDW_UPDATENOW,
            );
        }
    }
}

unsafe extern "system" fn event_log_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => unsafe {
            let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let data = cs.lpCreateParams as *mut EventLogData;
            SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                data as isize as _,
            );
            build_event_controls(hwnd, &mut *data);
            layout_event_controls(hwnd, &mut *data);
            let dark = (*data).is_dark;
            apply_event_theme(hwnd, &mut *data, dark, true);
            refresh_event_ui(&mut *data);
            SetTimer(hwnd, TIMER_REFRESH_ID, REFRESH_INTERVAL_MS, None);
            0
        },
        WM_GETMINMAXINFO => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            let dpi = if ptr.is_null() { 96 } else { (*ptr).dpi };
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = scale_px(680, dpi);
            mmi.ptMinTrackSize.y = scale_px(440, dpi);
            0
        },
        WM_ERASEBKGND => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            if !ptr.is_null() {
                let hdc = wparam as HDC;
                let mut rc: RECT = core::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, (*ptr).bg_brush);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        },
        WM_SIZE => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            if !ptr.is_null() {
                layout_event_controls(hwnd, &mut *ptr);
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            0
        },
        WM_PAINT => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let data = &*ptr;
                let mut rc: RECT = core::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, data.bg_brush);
                if data.toolbar_line_y > 0 {
                    let div = RECT {
                        left: 0,
                        top: data.toolbar_line_y,
                        right: rc.right,
                        bottom: data.toolbar_line_y + 1,
                    };
                    FillRect(hdc, &div, data.border_brush);
                }
                if data.footer_line_y > 0 {
                    let div = RECT {
                        left: 0,
                        top: data.footer_line_y,
                        right: rc.right,
                        bottom: data.footer_line_y + 1,
                    };
                    FillRect(hdc, &div, data.border_brush);
                }
                for card in &data.card_rects {
                    if card.right > card.left && card.bottom > card.top {
                        FillRect(hdc, card, data.card_brush);
                        FrameRect(hdc, card, data.border_brush);
                    }
                }
            }
            EndPaint(hwnd, &ps);
            0
        },
        WM_DRAWITEM => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            if !ptr.is_null() && lparam != 0 {
                let dis = &*(lparam as *const DRAWITEMSTRUCT);
                draw_event_owner_control(&*ptr, dis);
                return 1;
            }
            0
        },
        WM_CTLCOLORSTATIC => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            if !ptr.is_null() {
                let data = &*ptr;
                let hdc = wparam as HDC;
                let ctrl = lparam as HWND;
                if ctrl == data.edit_stream || ctrl == data.edit_detail {
                    SetBkColor(hdc, data.palette.card_bg);
                    SetTextColor(hdc, data.palette.text);
                    SetBkMode(hdc, OPAQUE_BK);
                    return data.card_brush as LRESULT;
                }
                let lbl_stream = GetDlgItem(hwnd, ID_EVT_LBL_STREAM);
                let ink = if ctrl == lbl_stream {
                    data.palette.accent
                } else if ctrl == data.status_label
                    && !data.workers.flags.recording.load(Ordering::Relaxed)
                {
                    data.palette.frozen
                } else {
                    data.palette.text
                };
                SetBkColor(hdc, data.palette.bg);
                SetTextColor(hdc, ink);
                SetBkMode(hdc, OPAQUE_BK);
                return data.bg_brush as LRESULT;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        },
        WM_TIMER => unsafe {
            if wparam == TIMER_REFRESH_ID {
                let ptr = GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                ) as *mut EventLogData;
                if !ptr.is_null() {
                    refresh_event_ui(&mut *ptr);
                }
            }
            0
        },
        WM_COMMAND => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut EventLogData;
            if !ptr.is_null() {
                let id = wparam & 0xFFFF;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    handle_event_command(hwnd, &mut *ptr, id);
                }
            }
            0
        },
        WM_CLOSE => unsafe {
            DestroyWindow(hwnd);
            0
        },
        WM_DESTROY => unsafe {
            KillTimer(hwnd, TIMER_REFRESH_ID);
            let ptr = SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *mut EventLogData;
            if !ptr.is_null() {
                let mut boxed = Box::from_raw(ptr);
                boxed.workers.shutdown();
                cleanup_event_resources(&boxed);
            }
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn draw_event_owner_control(data: &EventLogData, dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as usize;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;
    let f = &data.workers.flags;

    let (label, is_checkbox, active) = match id {
        IDC_EVT_RECORD => {
            let paused = !f.recording.load(Ordering::Relaxed);
            (
                if paused {
                    "Resume"
                } else {
                    "Pause"
                },
                false,
                paused,
            )
        }
        IDC_EVT_KEYBOARD => ("Keyboard", true, f.track_keyboard.load(Ordering::Relaxed)),
        IDC_EVT_MOUSE => ("Mouse", true, f.track_mouse.load(Ordering::Relaxed)),
        IDC_EVT_MOUSEMOVE => (
            "Mouse Move",
            true,
            f.track_mouse_move.load(Ordering::Relaxed),
        ),
        IDC_EVT_WINAPI => ("WinAPI", true, f.track_winapi.load(Ordering::Relaxed)),
        IDC_EVT_COM => ("COM", true, f.track_com.load(Ordering::Relaxed)),
        IDC_EVT_DBUS => ("D-Bus", true, f.track_dbus.load(Ordering::Relaxed)),
        IDC_EVT_GRAB_W32 => ("Win32 Data", true, f.grab_win32.load(Ordering::Relaxed)),
        IDC_EVT_GRAB_UIA => ("UIA Data", true, f.grab_uia.load(Ordering::Relaxed)),
        IDC_EVT_SAVE_JSON => ("Save JSON...", false, false),
        IDC_EVT_COPY_JSON => ("Copy JSON", false, false),
        IDC_EVT_CLEAR => ("Clear", false, false),
        _ => return,
    };

    unsafe {
        if is_checkbox {
            FillRect(hdc, &rc, data.bg_brush);
            let box_sz = scale_px(14, data.dpi);
            let box_top = rc.top + ((rc.bottom - rc.top - box_sz) / 2);
            let box_rc = RECT {
                left: rc.left + 1,
                top: box_top,
                right: rc.left + 1 + box_sz,
                bottom: box_top + box_sz,
            };
            if active {
                FillRect(hdc, &box_rc, data.accent_brush);
                draw_checkmark(hdc, &box_rc, data.palette.accent_ink);
            } else {
                let fill = if pressed {
                    data.btn_pressed_brush
                } else {
                    data.card_brush
                };
                FillRect(hdc, &box_rc, fill);
                let frame = if focused {
                    data.accent_brush
                } else {
                    data.border_brush
                };
                FrameRect(hdc, &box_rc, frame);
            }
            let mut text_rc = RECT {
                left: box_rc.right + scale_px(6, data.dpi),
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            };
            let prev = SelectObject(hdc, data.ui_font as HGDIOBJ);
            SetBkMode(hdc, TRANSPARENT_BK);
            SetTextColor(hdc, data.palette.text);
            let wide = Wide::of(label);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, prev);
        } else {
            let (fill, text_ink) = if id == IDC_EVT_RECORD && active {
                (data.accent_brush, data.palette.accent_ink)
            } else if pressed {
                (data.btn_pressed_brush, data.palette.text)
            } else {
                (data.btn_brush, data.palette.text)
            };
            FillRect(hdc, &rc, fill);
            let frame = if focused || (id == IDC_EVT_RECORD && active) {
                data.accent_brush
            } else {
                data.border_brush
            };
            FrameRect(hdc, &rc, frame);

            let mut text_rc = rc;
            if pressed {
                text_rc.left += 1;
                text_rc.top += 1;
            }
            let prev = SelectObject(hdc, data.ui_font as HGDIOBJ);
            SetBkMode(hdc, TRANSPARENT_BK);
            SetTextColor(hdc, text_ink);
            let wide = Wide::of(label);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, prev);
        }
    }
}

unsafe fn build_event_controls(parent: HWND, data: &mut EventLogData) {
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let btn_cls = Wide::of("BUTTON");
    let static_cls = Wide::of("STATIC");
    let edit_cls = Wide::of("EDIT");

    let mk = |cls: &Wide, text: &str, style: u32, id: usize, font: HFONT| -> HWND {
        let wide = Wide::of(text);
        let child = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                wide.as_ptr(),
                style,
                0,
                0,
                100,
                20,
                parent,
                id as _,
                instance,
                std::ptr::null(),
            )
        };
        if !child.is_null() && !font.is_null() {
            unsafe { SendMessageW(child, WM_SETFONT, font as usize, 1) };
        }
        child
    };

    let owner_btn = WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32;
    data.btn_record = mk(&btn_cls, "Pause", owner_btn, IDC_EVT_RECORD, data.ui_font);
    data.chk_keyboard = mk(&btn_cls, "Keyboard", owner_btn, IDC_EVT_KEYBOARD, data.ui_font);
    data.chk_mouse = mk(&btn_cls, "Mouse", owner_btn, IDC_EVT_MOUSE, data.ui_font);
    data.chk_mouse_move = mk(&btn_cls, "Mouse Move", owner_btn, IDC_EVT_MOUSEMOVE, data.ui_font);
    data.chk_winapi = mk(&btn_cls, "WinAPI", owner_btn, IDC_EVT_WINAPI, data.ui_font);
    data.chk_com = mk(&btn_cls, "COM", owner_btn, IDC_EVT_COM, data.ui_font);
    data.chk_dbus = mk(&btn_cls, "D-Bus", owner_btn, IDC_EVT_DBUS, data.ui_font);

    data.chk_grab_w32 = mk(&btn_cls, "Win32 Data", owner_btn, IDC_EVT_GRAB_W32, data.ui_font);
    data.chk_grab_uia = mk(&btn_cls, "UIA Data", owner_btn, IDC_EVT_GRAB_UIA, data.ui_font);

    data.btn_save_json = mk(&btn_cls, "Save JSON...", owner_btn, IDC_EVT_SAVE_JSON, data.ui_font);
    data.btn_copy_json = mk(&btn_cls, "Copy JSON", owner_btn, IDC_EVT_COPY_JSON, data.ui_font);
    data.btn_clear = mk(&btn_cls, "Clear", owner_btn, IDC_EVT_CLEAR, data.ui_font);

    mk(
        &static_cls,
        "Event History Stream (Timestamps, Coordinates & Context)",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_EVT_LBL_STREAM as usize,
        data.header_font,
    );
    let edit_style = WS_CHILD
        | WS_VISIBLE
        | WS_VSCROLL
        | WS_HSCROLL
        | ES_MULTILINE as u32
        | ES_READONLY as u32
        | ES_AUTOVSCROLL as u32
        | ES_AUTOHSCROLL as u32;
    data.edit_stream = mk(&edit_cls, "", edit_style, IDC_EVT_EDIT_STREAM, data.mono_font);

    mk(
        &static_cls,
        "Latest Event Details (Win32 + UIA Snapshot)",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_EVT_LBL_DETAIL as usize,
        data.header_font,
    );
    data.edit_detail = mk(&edit_cls, "", edit_style, IDC_EVT_EDIT_DETAIL, data.mono_font);

    data.status_label = mk(
        &static_cls,
        "Recording \u{2022} 0 events",
        WS_CHILD | WS_VISIBLE,
        IDC_EVT_STATUS,
        data.ui_font,
    );
}

unsafe fn layout_event_controls(parent: HWND, data: &mut EventLogData) {
    let mut rc: RECT = unsafe { core::mem::zeroed() };
    unsafe { GetClientRect(parent, &mut rc) };
    let dpi = data.dpi;
    let s = |px: i32| scale_px(px, dpi);

    let w = (rc.right - rc.left).max(s(640));
    let h = (rc.bottom - rc.top).max(s(400));

    let m = s(13);
    let gap = s(13);
    let hdr_gap = s(5);
    let hdr_h = s(18);
    let pad_x = s(7);
    let pad_y = s(5);

    let move_ctrl = |ctrl: HWND, x: i32, y: i32, cw: i32, ch: i32| {
        if !ctrl.is_null() {
            unsafe {
                SetWindowPos(
                    ctrl,
                    std::ptr::null_mut(),
                    x,
                    y,
                    cw.max(10),
                    ch.max(14),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    };

    // Row 1: Record + Sources (Keyboard, Mouse, Mouse Move, WinAPI, COM, D-Bus)
    let y1 = s(9);
    let btn_h = s(24);
    let cb_h = s(22);
    let row_gap = s(6);
    let gap_ctrl = s(10);

    let mut x = m;
    let rec_w = s(96);
    move_ctrl(data.btn_record, x, y1, rec_w, btn_h);
    x += rec_w + gap_ctrl;
    for (ctrl, cw) in [
        (data.chk_keyboard, s(82)),
        (data.chk_mouse, s(66)),
        (data.chk_mouse_move, s(98)),
        (data.chk_winapi, s(70)),
        (data.chk_com, s(56)),
        (data.chk_dbus, s(64)),
    ] {
        move_ctrl(ctrl, x, y1 + 1, cw, cb_h);
        x += cw + gap_ctrl;
    }

    // Row 2: Context grab checkboxes (left) + Export actions (right)
    let y2 = y1 + btn_h + row_gap;
    let mut x2 = m;
    let w32_w = s(94);
    let uia_w = s(84);
    move_ctrl(data.chk_grab_w32, x2, y2 + 1, w32_w, cb_h);
    x2 += w32_w + gap_ctrl;
    move_ctrl(data.chk_grab_uia, x2, y2 + 1, uia_w, cb_h);

    let save_w = s(96);
    let copy_w = s(84);
    let clr_w = s(64);
    let btn_gap = s(6);
    let right_total = save_w + copy_w + clr_w + btn_gap * 2;
    let mut bx = (w - m - right_total).max(x2 + gap_ctrl);
    move_ctrl(data.btn_save_json, bx, y2, save_w, btn_h);
    bx += save_w + btn_gap;
    move_ctrl(data.btn_copy_json, bx, y2, copy_w, btn_h);
    bx += copy_w + btn_gap;
    move_ctrl(data.btn_clear, bx, y2, clr_w, btn_h);

    let toolbar_line_y = y2 + btn_h + s(9);
    data.toolbar_line_y = toolbar_line_y;

    // Footer
    let footer_h = s(22);
    let footer_line_y = h - s(8) - footer_h - s(4);
    data.footer_line_y = footer_line_y;
    let footer_y = footer_line_y + s(5);
    move_ctrl(
        data.status_label,
        m,
        footer_y,
        (w - 2 * m).max(120),
        s(18),
    );

    // Content: Golden Ratio vertical split (61.8% Stream / 38.2% Latest Event Details)
    let content_top = toolbar_line_y + s(11);
    let content_bottom = footer_line_y - s(11);
    let avail_h = (content_bottom - content_top).max(s(220));
    let avail_w = (w - 2 * m).max(s(300));
    let cards_h = (avail_h - 2 * (hdr_h + hdr_gap) - gap).max(s(140));
    let h_stream = (cards_h * 618) / 1000;
    let h_detail = cards_h - h_stream;

    let lbl_stream = unsafe { GetDlgItem(parent, ID_EVT_LBL_STREAM) };
    move_ctrl(lbl_stream, m, content_top, avail_w, hdr_h);
    let box1_top = content_top + hdr_h + hdr_gap;
    let card0 = RECT {
        left: m,
        top: box1_top,
        right: m + avail_w,
        bottom: box1_top + h_stream,
    };
    move_ctrl(
        data.edit_stream,
        card0.left + pad_x,
        card0.top + pad_y,
        (avail_w - 2 * pad_x).max(20),
        (h_stream - 2 * pad_y).max(20),
    );

    let y_detail = box1_top + h_stream + gap;
    let lbl_detail = unsafe { GetDlgItem(parent, ID_EVT_LBL_DETAIL) };
    move_ctrl(lbl_detail, m, y_detail, avail_w, hdr_h);
    let box2_top = y_detail + hdr_h + hdr_gap;
    let card1 = RECT {
        left: m,
        top: box2_top,
        right: m + avail_w,
        bottom: box2_top + h_detail,
    };
    move_ctrl(
        data.edit_detail,
        card1.left + pad_x,
        card1.top + pad_y,
        (avail_w - 2 * pad_x).max(20),
        (h_detail - 2 * pad_y).max(20),
    );

    data.card_rects = [card0, card1];
}

fn toggle_flag(flag: &AtomicBool, ctrl: HWND) {
    let prev = flag.load(Ordering::Relaxed);
    flag.store(!prev, Ordering::Relaxed);
    if !ctrl.is_null() {
        unsafe { InvalidateRect(ctrl, std::ptr::null(), 0) };
    }
}

unsafe fn handle_event_command(hwnd: HWND, data: &mut EventLogData, id: usize) {
    let f = Arc::clone(&data.workers.flags);
    match id {
        IDC_EVT_RECORD => {
            toggle_flag(&f.recording, data.btn_record);
            update_event_status_only(data, None);
            if !data.status_label.is_null() {
                unsafe { InvalidateRect(data.status_label, std::ptr::null(), 1) };
            }
        }
        IDC_EVT_KEYBOARD => {
            toggle_flag(&f.track_keyboard, data.chk_keyboard);
            update_event_status_only(data, None);
        }
        IDC_EVT_MOUSE => {
            toggle_flag(&f.track_mouse, data.chk_mouse);
            update_event_status_only(data, None);
        }
        IDC_EVT_MOUSEMOVE => {
            toggle_flag(&f.track_mouse_move, data.chk_mouse_move);
            update_event_status_only(data, None);
        }
        IDC_EVT_WINAPI => {
            toggle_flag(&f.track_winapi, data.chk_winapi);
            update_event_status_only(data, None);
        }
        IDC_EVT_COM => {
            toggle_flag(&f.track_com, data.chk_com);
            update_event_status_only(data, None);
        }
        IDC_EVT_DBUS => {
            toggle_flag(&f.track_dbus, data.chk_dbus);
            update_event_status_only(data, None);
        }
        IDC_EVT_GRAB_W32 => {
            toggle_flag(&f.grab_win32, data.chk_grab_w32);
            update_event_status_only(data, None);
        }
        IDC_EVT_GRAB_UIA => {
            toggle_flag(&f.grab_uia, data.chk_grab_uia);
            update_event_status_only(data, None);
        }
        IDC_EVT_SAVE_JSON => {
            let snapshot: Vec<SpyEventRecord> = data
                .store
                .lock()
                .map(|g| g.records.iter().cloned().collect())
                .unwrap_or_default();
            let json = events_to_json(&snapshot);
            let mut picker = Classic::new(true);
            picker.the_title_is_written("Save Event History as JSON");
            picker.the_file_name_is_written("ahk_events.json");
            picker.the_filter_is_written(&[
                ("JSON Files (*.json)", "*.json"),
                ("All Files (*.*)", "*.*"),
            ]);
            let _ = hwnd;
            match picker.the_picker_is_shown(false) {
                Ok(Some(paths)) if !paths.is_empty() => {
                    let mut path = PathBuf::from(&paths[0]);
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    match std::fs::write(&path, json.as_bytes()) {
                        Ok(()) => update_event_status_only(
                            data,
                            Some(&format!(
                                "Saved {} events to {}",
                                snapshot.len(),
                                path.display()
                            )),
                        ),
                        Err(err) => update_event_status_only(
                            data,
                            Some(&format!("Save failed: {err}")),
                        ),
                    }
                }
                Ok(_) => update_event_status_only(data, Some("Save cancelled")),
                Err(err) => update_event_status_only(data, Some(&format!("Dialog error: {err}"))),
            }
        }
        IDC_EVT_COPY_JSON => {
            let snapshot: Vec<SpyEventRecord> = data
                .store
                .lock()
                .map(|g| g.records.iter().cloned().collect())
                .unwrap_or_default();
            let json = events_to_json(&snapshot);
            if clipboard_write(&json).is_ok() {
                update_event_status_only(
                    data,
                    Some(&format!(
                        "Copied {} events as JSON to clipboard!",
                        snapshot.len()
                    )),
                );
            }
        }
        IDC_EVT_CLEAR => {
            if let Ok(mut guard) = data.store.lock() {
                guard.records.clear();
                guard.next_seq = 0;
                guard.start_unix_ms = 0;
                guard.version = guard.version.wrapping_add(1);
            }
            data.last_version = u64::MAX;
            unsafe { refresh_event_ui(data) };
            update_event_status_only(data, Some("Event history cleared"));
        }
        _ => {}
    }
}

fn format_active_sources_status(flags: &EventFilterFlags, count: usize) -> String {
    let rec = if flags.recording.load(Ordering::Relaxed) {
        "Recording"
    } else {
        "PAUSED"
    };
    let mut srcs = Vec::new();
    if flags.track_keyboard.load(Ordering::Relaxed) {
        srcs.push("Keyboard");
    }
    if flags.track_mouse.load(Ordering::Relaxed) {
        srcs.push("Mouse");
    }
    if flags.track_mouse_move.load(Ordering::Relaxed) {
        srcs.push("Move");
    }
    if flags.track_winapi.load(Ordering::Relaxed) {
        srcs.push("WinAPI");
    }
    if flags.track_com.load(Ordering::Relaxed) {
        srcs.push("COM");
    }
    if flags.track_dbus.load(Ordering::Relaxed) {
        srcs.push("D-Bus");
    }
    let src_txt = if srcs.is_empty() {
        "None".to_string()
    } else {
        srcs.join(", ")
    };

    let mut ctx = Vec::new();
    if flags.grab_win32.load(Ordering::Relaxed) {
        ctx.push("Win32");
    }
    if flags.grab_uia.load(Ordering::Relaxed) {
        ctx.push("UIA");
    }
    let ctx_txt = if ctx.is_empty() {
        "Off".to_string()
    } else {
        ctx.join("+")
    };

    format!("{rec} \u{2022} {count} events \u{2022} Sources: {src_txt} \u{2022} Context: {ctx_txt}")
}

fn update_event_status_only(data: &mut EventLogData, override_msg: Option<&str>) {
    let count = data
        .store
        .lock()
        .map_or(0, |g| g.records.len());
    let next = override_msg.map_or_else(
        || format_active_sources_status(&data.workers.flags, count),
        ToString::to_string,
    );
    if data.last_status != next && !data.status_label.is_null() {
        data.last_status = next.clone();
        let wide = Wide::of(&next);
        unsafe { SetWindowTextW(data.status_label, wide.as_ptr()) };
    }
}

unsafe fn refresh_event_ui(data: &mut EventLogData) {
    let (version, count, lines_text, latest_detail) = match data.store.lock() {
        Ok(guard) => {
            if guard.version == data.last_version {
                return;
            }
            let total = guard.records.len();
            let start = total.saturating_sub(MAX_DISPLAY_LINES);
            let mut stream = String::new();
            for (idx, rec) in guard.records.iter().skip(start).enumerate() {
                if idx > 0 {
                    stream.push_str("\r\n");
                }
                stream.push_str(&format_event_log_line(rec));
            }
            if stream.is_empty() {
                stream = "Waiting for events... Toggle Keyboard, Mouse, WinAPI, COM, or D-Bus above.".to_string();
            }
            let detail = guard.records.back().map_or_else(
                || "No events captured yet. Interact with any window or enable WinAPI / COM / D-Bus mode.".to_string(),
                format_event_inspector,
            );
            (guard.version, total, stream, detail)
        }
        Err(_) => return,
    };

    data.last_version = version;
    if !data.edit_stream.is_null() {
        let wide = Wide::of(&lines_text);
        unsafe {
            SetWindowTextW(data.edit_stream, wide.as_ptr());
            SendMessageW(data.edit_stream, EM_SETSEL_U, usize::MAX, -1isize);
            SendMessageW(data.edit_stream, EM_SCROLLCARET_U, 0, 0);
        }
    }
    if !data.edit_detail.is_null() {
        let wide = Wide::of(&latest_detail);
        unsafe { SetWindowTextW(data.edit_detail, wide.as_ptr()) };
    }
    if data.start_instant.elapsed().as_millis() > 250 {
        let status = format_active_sources_status(&data.workers.flags, count);
        if data.last_status != status && !data.status_label.is_null() {
            data.last_status = status.clone();
            let wide = Wide::of(&status);
            unsafe { SetWindowTextW(data.status_label, wide.as_ptr()) };
        }
    } else {
        update_event_status_only(data, None);
    }
}

unsafe fn cleanup_event_resources(data: &EventLogData) {
    unsafe {
        for b in [
            data.bg_brush,
            data.card_brush,
            data.border_brush,
            data.btn_brush,
            data.btn_pressed_brush,
            data.accent_brush,
        ] {
            if !b.is_null() {
                DeleteObject(b);
            }
        }
        for f in [data.ui_font, data.header_font, data.mono_font] {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_timestamp_formats_epoch_and_known_date() {
        assert_eq!(format_unix_ms_iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_unix_ms_iso(1_700_000_000_123),
            "2023-11-14T22:13:20.123Z"
        );
    }

    #[test]
    fn events_to_json_includes_timestamps_coords_win32_and_uia() {
        let sample = |seq: u64, category: EventCategory, event_type: &str, detail: &str| SpyEventRecord {
            seq,
            timestamp_ms: 1_700_000_000_123 + seq,
            timestamp_iso: format_unix_ms_iso(1_700_000_000_123 + seq),
            elapsed_ms: seq * 10,
            category,
            event_type: event_type.to_string(),
            detail: detail.to_string(),
            vk: if category == EventCategory::Keyboard {
                Some(0x41)
            } else {
                None
            },
            scan_code: if category == EventCategory::Keyboard {
                Some(0x1E)
            } else {
                None
            },
            key_name: if category == EventCategory::Keyboard {
                Some("A".to_string())
            } else {
                None
            },
            mouse_x: 512,
            mouse_y: 340,
            win_x: Some(100),
            win_y: Some(80),
            client_x: Some(92),
            client_y: Some(48),
            win32: Some(Win32EventContext {
                hwnd: 0x1234,
                title: "Editor \"Main\"".to_string(),
                class: "Notepad".to_string(),
                exe: "notepad.exe".to_string(),
                pid: 4242,
                control_hwnd: 0x5678,
                control_classnn: "Edit1".to_string(),
                control_text: "hello\nworld".to_string(),
            }),
            uia: Some(UiaEventContext {
                control_type: "Edit".to_string(),
                name: "Text Editor".to_string(),
                automation_id: "editor_1".to_string(),
                class_name: "RichEditD2DPT".to_string(),
                framework_id: "Win32".to_string(),
                value: Some("sample text".to_string()),
                rect: (10, 20, 400, 300),
                path: "Window/Pane/Edit".to_string(),
            }),
        };

        let records = vec![
            sample(1, EventCategory::Keyboard, "KeyDown", "A"),
            sample(2, EventCategory::Mouse, "LButtonDown", ""),
            sample(3, EventCategory::WinApi, "EVENT_SYSTEM_FOREGROUND", "hwnd=0x1234"),
            sample(4, EventCategory::Com, "COM_ROT_ADDED", "!{000209FF-0000-0000-C000-000000000046}"),
            sample(5, EventCategory::Dbus, "DBUS_SIGNAL", "org.freedesktop.Notifications.NotificationClosed"),
        ];

        let json = events_to_json(&records);
        assert!(json.contains("\"license\":\"Apache-2.0\""));
        assert!(json.contains("\"timestamp_iso\":\"2023-11-14T22:13:20.124Z\""));
        assert!(json.contains("\"screen_x\":512,\"screen_y\":340,\"win_x\":100,\"win_y\":80"));
        assert!(json.contains("\"category\":\"keyboard\""));
        assert!(json.contains("\"category\":\"mouse\""));
        assert!(json.contains("\"category\":\"winapi\""));
        assert!(json.contains("\"category\":\"com\""));
        assert!(json.contains("\"category\":\"dbus\""));
        assert!(json.contains("\"win32\":{"));
        assert!(json.contains("\"uia\":{"));
        assert!(json.contains("\"Editor \\\"Main\\\"\""));

        let line = format_event_log_line(&records[0]);
        assert!(line.contains("#0001"));
        assert!(line.contains("[KEY"));
        assert!(line.contains("(512,340)"));
        assert!(!format_event_inspector(&records[0]).is_empty());
    }

    #[test]
    fn dbus_monitor_line_parser_extracts_signals_and_methods() {
        let sig = "signal time=1700000000.123456 sender=:1.42 -> destination=(null destination) serial=9 path=/org/freedesktop/Notifications; interface=org.freedesktop.Notifications; member=NotificationClosed";
        assert_eq!(
            parse_dbus_monitor_line(sig),
            Some((
                "DBUS_SIGNAL".to_string(),
                "org.freedesktop.Notifications.NotificationClosed (/org/freedesktop/Notifications)"
                    .to_string()
            ))
        );

        let method = "method call time=1700000001.000 sender=:1.12 -> destination=org.freedesktop.DBus serial=3 path=/org/freedesktop/DBus; interface=org.freedesktop.DBus; member=ListNames";
        assert_eq!(
            parse_dbus_monitor_line(method),
            Some((
                "DBUS_METHOD_CALL".to_string(),
                "org.freedesktop.DBus.ListNames (/org/freedesktop/DBus)".to_string()
            ))
        );
    }

    #[test]
    fn com_rot_enumeration_does_not_panic() {
        let coinit = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
        let res = enumerate_com_rot();
        if coinit >= 0 {
            unsafe { CoUninitialize() };
        }
        assert!(res.is_ok(), "enumerate_com_rot failed: {res:?}");
    }
}
