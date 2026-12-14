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

//! Native Apache-2.0 Windows Spy GUI with UI Automation (UIA) inspection,
//! Golden-Ratio ($\varphi \approx 1.618$) DPI-aware layout, and live highlight overlay.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FF_MODERN, FillRect, FrameRect, GetDC,
    GetDeviceCaps, HBRUSH, HDC, HFONT, HGDIOBJ, InvalidateRect, LOGPIXELSY, MapWindowPoints,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE,
    RDW_UPDATENOW, RedrawWindow, ReleaseDC, SelectObject, SetBkColor, SetBkMode, SetTextColor,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_OWNERDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY,
    EnumChildWindows, GUITHREADINFO, GetClassNameW, GetClientRect, GetCursorPos, GetDesktopWindow,
    GetDlgItem, GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST,
    IDC_ARROW, IsWindow, IsWindowVisible, KillTimer, LWA_COLORKEY, LoadCursorW, MINMAXINFO, MSG,
    PostQuitMessage, RegisterClassExW, SMTO_ABORTIFHUNG, SW_HIDE, SW_SHOW, SW_SHOWNA,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW,
    SendMessageW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY,
    WM_DRAWITEM, WM_ERASEBKGND, WM_GETTEXT, WM_PAINT, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE,
    WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_HSCROLL, WS_OVERLAPPEDWINDOW,
    WS_VISIBLE, WS_VSCROLL,
};
use windows_sys::core::BOOL;

use super::clipboard::clipboard_write;
use super::controls::control_classnn;
use super::processes::the_path_of_the_process;
use super::screen::pixel;
use super::sys::Wide;
use super::toplevel::the_window_and_the_control_under_the_pointer;
use super::uia::{UiaClient, UiaElementInfo, UiaRect};

const SS_NOPREFIX_U: u32 = 0x0080;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const TRANSPARENT_BK: i32 = 1;
const OPAQUE_BK: i32 = 2;

const IDC_FOLLOW_MOUSE: usize = 1001;
const IDC_ALWAYS_ON_TOP: usize = 1002;
const IDC_HIGHLIGHT_UIA: usize = 1003;
const IDC_FREEZE: usize = 1004;
const IDC_COPY_AHK: usize = 1005;
const IDC_COPY_UIA: usize = 1006;
const IDC_COPY_JSON: usize = 1007;
const IDC_STATUS_LABEL: usize = 1008;
const IDC_THEME_BUTTON: usize = 1010;
const IDC_EVENT_LOG_BUTTON: usize = 1011;

const ID_LBL_UIA: i32 = 2001;
const ID_LBL_TREE: i32 = 2002;
const ID_LBL_WINDOW: i32 = 2003;
const ID_LBL_MOUSE: i32 = 2004;
const ID_LBL_TEXT: i32 = 2005;

const TIMER_POLL_ID: usize = 1;
const POLL_INTERVAL_MS: u32 = 120;

const TRANSPARENT_KEY: u32 = 0x00FF_00FF;
const HIGHLIGHT_COLOR: u32 = 0x0035_39E5; // #E53935 highlight frame

/// Window Spy color theme preference.
///
/// [`ThemePref::Auto`] follows the OS preference (`AppsUseLightTheme`) when
/// supported and defaults to Dark on Windows versions without theme detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePref {
    Auto,
    Dark,
    Light,
}

impl ThemePref {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "system" | "os" => Some(Self::Auto),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Auto,
        }
    }

    pub fn button_label(self) -> &'static str {
        match self {
            Self::Auto => "Theme: Auto",
            Self::Dark => "Theme: Dark",
            Self::Light => "Theme: Light",
        }
    }
}

/// Resolve whether dark mode should be active for a preference and OS probe result.
///
/// When the OS does not report a preference (`os_dark == None`), defaults to Dark.
pub fn resolve_is_dark(pref: ThemePref, os_dark: Option<bool>) -> bool {
    match pref {
        ThemePref::Dark => true,
        ThemePref::Light => false,
        ThemePref::Auto => os_dark.unwrap_or(true),
    }
}

/// Query Windows OS app theme preference (`HKCU\...\Personalize\AppsUseLightTheme`).
///
/// Returns `Some(true)` for Dark, `Some(false)` for Light, or `None` when unsupported
/// (for example on Windows XP / 7 or when the registry key/value is absent).
pub fn detect_os_dark_theme() -> Option<bool> {
    let subkey = Wide::of("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value_name = Wide::of("AppsUseLightTheme");
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS || hkey.is_null() {
        return None;
    }
    let mut reg_type = 0u32;
    let mut val = 0u32;
    let mut size = core::mem::size_of::<u32>() as u32;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            (&mut val as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if query_status == ERROR_SUCCESS
        && reg_type == REG_DWORD
        && size == core::mem::size_of::<u32>() as u32
    {
        Some(val == 0)
    } else {
        None
    }
}

fn load_saved_theme_pref() -> ThemePref {
    let subkey = Wide::of("Software\\AHK\\WindowSpy");
    let value_name = Wide::of("Theme");
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS || hkey.is_null() {
        return ThemePref::Auto;
    }
    let mut reg_type = 0u32;
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * core::mem::size_of::<u16>()) as u32;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr().cast::<u8>(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if query_status != ERROR_SUCCESS || reg_type != REG_SZ {
        return ThemePref::Auto;
    }
    let u16_len = (size as usize / 2).min(buf.len());
    let text = String::from_utf16_lossy(&buf[..u16_len]);
    let clean = text.trim_end_matches('\0');
    ThemePref::parse(clean).unwrap_or(ThemePref::Auto)
}

fn save_theme_pref(pref: ThemePref) {
    let subkey = Wide::of("Software\\AHK\\WindowSpy");
    let value_name = Wide::of("Theme");
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS || hkey.is_null() {
        return;
    }
    let val_str = pref.as_str();
    let wide = Wide::of(val_str);
    let byte_len = ((val_str.encode_utf16().count() + 1) * core::mem::size_of::<u16>()) as u32;
    unsafe {
        RegSetValueExW(
            hkey,
            value_name.as_ptr(),
            0,
            REG_SZ,
            wide.as_ptr().cast::<u8>(),
            byte_len,
        );
        RegCloseKey(hkey);
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

#[derive(Clone, Copy)]
pub(crate) struct ThemePalette {
    pub bg: u32,
    pub card_bg: u32,
    pub btn_bg: u32,
    pub btn_pressed: u32,
    pub border: u32,
    pub text: u32,
    pub accent: u32,
    pub accent_ink: u32,
    pub frozen: u32,
}

pub(crate) const DARK_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x0D, 0x11, 0x17),
    card_bg: rgb(0x16, 0x1B, 0x22),
    btn_bg: rgb(0x21, 0x26, 0x2D),
    btn_pressed: rgb(0x30, 0x36, 0x3D),
    border: rgb(0x30, 0x36, 0x3D),
    text: rgb(0xE6, 0xED, 0xF3),
    accent: rgb(0x58, 0xA6, 0xFF),
    accent_ink: rgb(0x0D, 0x11, 0x17),
    frozen: rgb(0xF8, 0x51, 0x49),
};

pub(crate) const LIGHT_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0xF5, 0xF6, 0xF8),
    card_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_pressed: rgb(0xEA, 0xEC, 0xEF),
    border: rgb(0xD0, 0xD7, 0xDE),
    text: rgb(0x1F, 0x23, 0x28),
    accent: rgb(0x09, 0x69, 0xDA),
    accent_ink: rgb(0xFF, 0xFF, 0xFF),
    frozen: rgb(0xCF, 0x22, 0x2E),
};

fn enable_process_dark_mode_if_supported() {
    // Only probe uxtheme ordinal #135 on Windows versions that expose Personalize theme keys,
    // avoiding mismatched undocumented ordinals on XP / Windows 7 / 8.
    if detect_os_dark_theme().is_none() {
        return;
    }
    unsafe {
        let hmod = LoadLibraryW(Wide::of("uxtheme.dll").as_ptr());
        if hmod.is_null() {
            return;
        }
        if let Some(proc_fn) = GetProcAddress(hmod, 135usize as *const u8) {
            type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
            let f: SetPreferredAppModeFn = core::mem::transmute(proc_fn);
            let _ = f(1); // AllowDark
        }
    }
}

pub(crate) fn apply_titlebar_dark_mode(hwnd: HWND, dark: bool) {
    unsafe {
        let hmod = LoadLibraryW(Wide::of("dwmapi.dll").as_ptr());
        if hmod.is_null() {
            return;
        }
        if let Some(proc_fn) = GetProcAddress(hmod, c"DwmSetWindowAttribute".as_ptr().cast()) {
            type DwmSetAttrFn =
                unsafe extern "system" fn(HWND, u32, *const core::ffi::c_void, u32) -> i32;
            let f: DwmSetAttrFn = core::mem::transmute(proc_fn);
            let val: i32 = i32::from(dark);
            let size = core::mem::size_of::<i32>() as u32;
            // DWMWA_USE_IMMERSIVE_DARK_MODE: 20 on Win10 20H1+/Win11, fallback 19 on Win10 1903-1909.
            if f(hwnd, 20, (&val as *const i32).cast(), size) != 0 {
                let _ = f(hwnd, 19, (&val as *const i32).cast(), size);
            }
        }
    }
}

pub(crate) fn apply_control_scrollbar_theme(hwnd: HWND, dark: bool) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let hmod = LoadLibraryW(Wide::of("uxtheme.dll").as_ptr());
        if hmod.is_null() {
            return;
        }
        if let Some(proc_fn) = GetProcAddress(hmod, c"SetWindowTheme".as_ptr().cast()) {
            type SetWindowThemeFn =
                unsafe extern "system" fn(HWND, *const u16, *const u16) -> i32;
            let f: SetWindowThemeFn = core::mem::transmute(proc_fn);
            let app_name = Wide::of(if dark { "DarkMode_Explorer" } else { "Explorer" });
            let _ = f(hwnd, app_name.as_ptr(), std::ptr::null());
        }
    }
}

/// Complete Win32 + UIA snapshot at one instant.
#[derive(Clone, Debug, Default)]
pub struct SpySnapshot {
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub win_mouse_x: i32,
    pub win_mouse_y: i32,
    pub client_mouse_x: i32,
    pub client_mouse_y: i32,
    pub pixel_hex: String,
    pub pixel_colorref: Option<u32>,

    pub window_hwnd: isize,
    pub window_title: String,
    pub window_class: String,
    pub window_exe: String,
    pub window_pid: u32,
    pub window_rect: (i32, i32, i32, i32),
    pub client_rect: (i32, i32, i32, i32),

    pub control_hwnd: isize,
    pub control_classnn: String,
    pub control_text: String,
    pub control_win_rect: (i32, i32, i32, i32),
    pub control_screen_rect: (i32, i32, i32, i32),

    pub visible_text: String,
    pub uia: Option<UiaElementInfo>,
    pub uia_status: String,
    pub preserved_self: bool,
}

impl SpySnapshot {
    pub fn format_window_section(&self) -> String {
        if self.window_hwnd == 0 {
            return "(no window)".to_string();
        }
        let (wx, wy, ww, wh) = self.window_rect;
        let (cx, cy, cw, ch) = self.client_rect;
        format!(
            "{title}\r\nahk_class {cls}\r\nahk_exe {exe}\r\nahk_pid {pid}\r\nahk_id {hwnd} (0x{hwnd:X})\r\nScreen: x: {wx} y: {wy} w: {ww} h: {wh}\r\nClient: x: {cx} y: {cy} w: {cw} h: {ch}",
            title = self.window_title,
            cls = self.window_class,
            exe = self.window_exe,
            pid = self.window_pid,
            hwnd = self.window_hwnd,
        )
    }

    pub fn format_mouse_and_control_section(&self) -> String {
        let mut out = format!(
            "Screen:  {}, {}\r\nWindow:  {}, {}\r\nClient:  {}, {}\r\nColor:   {}\r\n",
            self.mouse_x,
            self.mouse_y,
            self.win_mouse_x,
            self.win_mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            self.pixel_hex
        );
        if self.control_hwnd != 0 {
            let (sx, sy, sw, sh) = self.control_screen_rect;
            let (wx, wy, ww, wh) = self.control_win_rect;
            out.push_str(&format!(
                "\r\nClassNN: {}\r\nHWND:    0x{:X} ({})\r\nWinPos:  x: {} y: {} w: {} h: {}\r\nScreen:  x: {} y: {} w: {} h: {}\r\nText:    {}",
                self.control_classnn,
                self.control_hwnd,
                self.control_hwnd,
                wx,
                wy,
                ww,
                wh,
                sx,
                sy,
                sw,
                sh,
                sanitize_single_line(&self.control_text, 240)
            ));
        } else {
            out.push_str("\r\nControl: (none)");
        }
        out
    }

    pub fn format_uia_section(&self) -> String {
        match &self.uia {
            Some(uia) => uia.format_multiline(),
            None => format!("UIA status: {}", self.uia_status),
        }
    }

    pub fn format_uia_path_section(&self) -> String {
        match &self.uia {
            Some(uia) => uia.format_tree_and_patterns(),
            None => "(no UIA element)".to_string(),
        }
    }

    pub fn format_visible_text_section(&self) -> String {
        if self.visible_text.is_empty() {
            "(none)".to_string()
        } else {
            self.visible_text.clone()
        }
    }

    /// Generate a ready-to-paste AutoHotkey v2 automation snippet from the snapshot.
    pub fn format_ahk_snippet(&self) -> String {
        let mut criteria = Vec::new();
        if !self.window_title.is_empty() {
            criteria.push(self.window_title.clone());
        }
        if !self.window_class.is_empty() {
            criteria.push(format!("ahk_class {}", self.window_class));
        }
        if !self.window_exe.is_empty() {
            criteria.push(format!("ahk_exe {}", self.window_exe));
        }
        let win_title = escape_ahk_string(&criteria.join(" "));
        let mut out = format!(
            "; Generated by AHK Window Spy (UIA) - Apache-2.0\r\nwinTitle := \"{win_title}\"\r\nWinActivate(winTitle)\r\nMouseMove({}, {}) ; Screen: {}, {} | Client: {}, {} | Color: {}",
            self.win_mouse_x,
            self.win_mouse_y,
            self.mouse_x,
            self.mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            self.pixel_hex,
        );
        if !self.control_classnn.is_empty() {
            out.push_str(&format!(
                "\r\n; ControlClick(\"{}\", winTitle)",
                escape_ahk_string(&self.control_classnn)
            ));
        }
        if let Some(u) = &self.uia {
            out.push_str(&format!(
                "\r\n; UIA: Type={} Name={:?} AutomationId={:?}",
                u.control_type, u.name, u.automation_id
            ));
        }
        out
    }

    /// Full human-readable CLI report (`ahk --spy --once`).
    pub fn format_cli_report(&self) -> String {
        format!(
            "=== Window ===\n{}\n\n=== Mouse & Control ===\n{}\n\n=== UI Automation ===\n{}\n\n{}\n\n=== Visible Window Text ===\n{}",
            self.format_window_section().replace("\r\n", "\n"),
            self.format_mouse_and_control_section().replace("\r\n", "\n"),
            self.format_uia_section().replace("\r\n", "\n").trim_end(),
            self.format_uia_path_section().replace("\r\n", "\n"),
            self.format_visible_text_section().replace("\r\n", "\n"),
        )
    }

    /// Compact single-line output (`ahk --spy --console`).
    pub fn format_console_line(&self) -> String {
        let uia = self
            .uia
            .as_ref()
            .map(UiaElementInfo::format_one_line)
            .unwrap_or_else(|| "-".to_string());
        format!(
            "{},{} {} [{}] ({}) | ctrl={} | UIA: {}",
            self.mouse_x,
            self.mouse_y,
            self.window_title,
            self.window_class,
            self.window_exe,
            if self.control_classnn.is_empty() {
                "-"
            } else {
                &self.control_classnn
            },
            uia
        )
    }

    /// JSON report for `ahk --spy --once --json` and `Copy JSON`.
    pub fn to_json(&self) -> String {
        let uia_json = match &self.uia {
            Some(u) => format!(
                "{{\"control_type\":{},\"control_type_id\":{},\"name\":{},\"automation_id\":{},\"class_name\":{},\"framework_id\":{},\"aria_role\":{},\"value\":{},\"is_enabled\":{},\"has_keyboard_focus\":{},\"is_offscreen\":{},\"native_hwnd\":{},\"process_id\":{},\"rect\":{{\"left\":{},\"top\":{},\"width\":{},\"height\":{}}},\"patterns\":[{}],\"path\":{}}}",
                json_str(u.control_type),
                u.control_type_id,
                json_str(&u.name),
                json_str(&u.automation_id),
                json_str(&u.class_name),
                json_str(&u.framework_id),
                json_str(&u.aria_role),
                match &u.value {
                    Some(v) => json_str(v),
                    None => "null".to_string(),
                },
                u.is_enabled,
                u.has_keyboard_focus,
                u.is_offscreen,
                u.native_hwnd,
                u.process_id,
                u.rect.left,
                u.rect.top,
                u.rect.width(),
                u.rect.height(),
                u.patterns
                    .iter()
                    .map(|p| json_str(p))
                    .collect::<Vec<_>>()
                    .join(","),
                json_str(&u.path),
            ),
            None => "null".to_string(),
        };
        format!(
            "{{\"license\":\"Apache-2.0\",\"mouse\":{{\"x\":{},\"y\":{},\"win_x\":{},\"win_y\":{},\"client_x\":{},\"client_y\":{},\"pixel\":{}}},\"window\":{{\"hwnd\":{},\"title\":{},\"class\":{},\"exe\":{},\"pid\":{},\"rect\":[{},{},{},{}],\"client_rect\":[{},{},{},{}]}},\"control\":{{\"hwnd\":{},\"classnn\":{},\"text\":{}}},\"uia_status\":{},\"uia\":{},\"visible_text\":{}}}",
            self.mouse_x,
            self.mouse_y,
            self.win_mouse_x,
            self.win_mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            json_str(&self.pixel_hex),
            self.window_hwnd,
            json_str(&self.window_title),
            json_str(&self.window_class),
            json_str(&self.window_exe),
            self.window_pid,
            self.window_rect.0,
            self.window_rect.1,
            self.window_rect.2,
            self.window_rect.3,
            self.client_rect.0,
            self.client_rect.1,
            self.client_rect.2,
            self.client_rect.3,
            self.control_hwnd,
            json_str(&self.control_classnn),
            json_str(&self.control_text),
            json_str(&self.uia_status),
            uia_json,
            json_str(&self.visible_text),
        )
    }
}

/// Perform one synchronous Win32 + UIA capture at the current cursor position.
pub fn capture_once() -> SpySnapshot {
    let uia = UiaClient::new();
    let mut prev = SpySnapshot::default();
    match uia {
        Ok(ref client) => capture_snapshot(Some(client), true, Some(&prev)),
        Err(ref err) => {
            prev.uia_status = err.clone();
            capture_snapshot(None, true, Some(&prev))
        }
    }
}

/// Core capture function safe for both synchronous CLI and background MTA worker.
pub fn capture_snapshot(
    uia: Option<&UiaClient>,
    follow_mouse: bool,
    previous: Option<&SpySnapshot>,
) -> SpySnapshot {
    let (mx, my) = cursor_position();
    let px_hex = pixel(mx as i64, my as i64).unwrap_or_else(|_| "N/A".to_string());
    let px_colorref = parse_hex_colorref(&px_hex);
    let own_pid = unsafe { GetCurrentProcessId() };

    let (win_id, ctrl_id) = if follow_mouse {
        the_window_and_the_control_under_the_pointer(mx as i64, my as i64, false)
    } else {
        active_window_and_focus_control()
    };

    let win_hwnd = win_id as HWND;
    let mut win_pid = 0u32;
    if !win_hwnd.is_null() {
        unsafe { GetWindowThreadProcessId(win_hwnd, &mut win_pid) };
    }

    // Hovering or focusing our own Window Spy keeps the last inspected target
    // intact so the user can move the mouse to click Copy AHK / UIA / JSON.
    if win_pid == own_pid
        && let Some(prev) = previous
        && prev.window_hwnd != 0
    {
        let mut kept = prev.clone();
        kept.mouse_x = mx;
        kept.mouse_y = my;
        kept.pixel_hex = px_hex;
        kept.pixel_colorref = px_colorref;
        kept.preserved_self = true;
        return kept;
    }

    let window_title = if win_hwnd.is_null() {
        String::new()
    } else {
        window_title_of(win_hwnd)
    };
    let window_class = if win_hwnd.is_null() {
        String::new()
    } else {
        window_class_of(win_hwnd)
    };
    let window_exe = if win_pid != 0 {
        the_path_of_the_process(win_pid)
            .and_then(|p| Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    } else {
        String::new()
    };

    let window_rect = rect_tuple(win_hwnd);
    let client_rect = client_screen_rect_tuple(win_hwnd);
    let win_mouse_x = mx - window_rect.0;
    let win_mouse_y = my - window_rect.1;
    let client_mouse_x = mx - client_rect.0;
    let client_mouse_y = my - client_rect.1;

    let ctrl_hwnd = if ctrl_id != 0 && ctrl_id != win_id {
        ctrl_id as HWND
    } else {
        std::ptr::null_mut()
    };
    let control_classnn = if !ctrl_hwnd.is_null() {
        control_classnn(ctrl_hwnd)
    } else {
        String::new()
    };
    let control_text = if !ctrl_hwnd.is_null() {
        window_text_timeout(ctrl_hwnd, 512)
    } else {
        String::new()
    };
    let control_screen_rect = rect_tuple(ctrl_hwnd);
    let control_win_rect = if !ctrl_hwnd.is_null() && !win_hwnd.is_null() {
        (
            control_screen_rect.0 - window_rect.0,
            control_screen_rect.1 - window_rect.1,
            control_screen_rect.2,
            control_screen_rect.3,
        )
    } else {
        (0, 0, 0, 0)
    };

    let visible_text = if !win_hwnd.is_null() {
        collect_visible_window_text(win_hwnd)
    } else {
        String::new()
    };

    let (uia_elem, uia_status) = match uia {
        Some(client) => {
            let found = if follow_mouse {
                client
                    .element_from_point(mx, my)
                    .or_else(|| client.element_from_hwnd(win_hwnd as isize))
            } else {
                client
                    .focused_element()
                    .or_else(|| client.element_from_hwnd(win_hwnd as isize))
            };
            match found {
                Some(info) => (Some(info), "OK".to_string()),
                None => (None, "No UIA element found".to_string()),
            }
        }
        None => (
            None,
            previous
                .map(|p| p.uia_status.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "UIA unavailable".to_string()),
        ),
    };

    SpySnapshot {
        mouse_x: mx,
        mouse_y: my,
        win_mouse_x,
        win_mouse_y,
        client_mouse_x,
        client_mouse_y,
        pixel_hex: px_hex,
        pixel_colorref: px_colorref,
        window_hwnd: win_id as isize,
        window_title,
        window_class,
        window_exe,
        window_pid: win_pid,
        window_rect,
        client_rect,
        control_hwnd: ctrl_hwnd as isize,
        control_classnn,
        control_text,
        control_win_rect,
        control_screen_rect,
        visible_text,
        uia: uia_elem,
        uia_status,
        preserved_self: false,
    }
}

/// Return `true` if the current process is attached to an interactive, visible
/// Windows desktop session capable of hosting the Window Spy GUI.
pub fn has_interactive_gui() -> bool {
    const UOI_FLAGS: u32 = 1;
    const WSF_VISIBLE: u32 = 0x0001;

    #[repr(C)]
    struct UserObjectFlags {
        f_inherit: i32,
        f_reserved: i32,
        dw_flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetProcessWindowStation() -> *mut core::ffi::c_void;
        fn GetUserObjectInformationW(
            obj: *mut core::ffi::c_void,
            index: u32,
            info: *mut core::ffi::c_void,
            len: u32,
            needed: *mut u32,
        ) -> i32;
    }

    unsafe {
        if GetDesktopWindow().is_null() {
            return false;
        }
        let winsta = GetProcessWindowStation();
        if winsta.is_null() {
            return false;
        }
        let mut flags = UserObjectFlags {
            f_inherit: 0,
            f_reserved: 0,
            dw_flags: 0,
        };
        let mut needed = 0u32;
        if GetUserObjectInformationW(
            winsta,
            UOI_FLAGS,
            (&mut flags as *mut UserObjectFlags).cast(),
            core::mem::size_of::<UserObjectFlags>() as u32,
            &mut needed,
        ) == 0
        {
            return false;
        }
        (flags.dw_flags & WSF_VISIBLE) != 0
    }
}

struct WorkerState {
    follow_mouse: bool,
    frozen: bool,
    latest: SpySnapshot,
}

struct GuiData {
    shared: Arc<Mutex<WorkerState>>,
    stop: Arc<AtomicBool>,
    dpi: i32,
    overlay: HWND,
    theme_pref: ThemePref,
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
    follow_check: HWND,
    topmost_check: HWND,
    highlight_check: HWND,
    freeze_check: HWND,
    event_log_button: HWND,
    theme_button: HWND,
    copy_ahk_button: HWND,
    copy_uia_button: HWND,
    copy_json_button: HWND,
    event_log_hwnd: HWND,
    open_event_log_on_start: bool,
    status_label: HWND,
    edit_uia: HWND,
    edit_uia_tree: HWND,
    edit_window: HWND,
    edit_mouse: HWND,
    edit_text: HWND,
    card_rects: [RECT; 5],
    swatch_rect: RECT,
    footer_line_y: i32,
    toolbar_line_y: i32,
    last_window_txt: String,
    last_mouse_txt: String,
    last_uia_txt: String,
    last_uia_tree_txt: String,
    last_text_txt: String,
    last_status_txt: String,
    last_highlight_rect: Option<UiaRect>,
    last_swatch_color: Option<u32>,
    is_frozen: bool,
    follow_mouse: bool,
    always_on_top: bool,
    highlight_enabled: bool,
    manual_freeze: bool,
}

unsafe fn rebuild_palette_brushes(data: &mut GuiData) {
    unsafe {
        if !data.bg_brush.is_null() {
            DeleteObject(data.bg_brush);
        }
        if !data.card_brush.is_null() {
            DeleteObject(data.card_brush);
        }
        if !data.border_brush.is_null() {
            DeleteObject(data.border_brush);
        }
        if !data.btn_brush.is_null() {
            DeleteObject(data.btn_brush);
        }
        if !data.btn_pressed_brush.is_null() {
            DeleteObject(data.btn_pressed_brush);
        }
        if !data.accent_brush.is_null() {
            DeleteObject(data.accent_brush);
        }
        data.bg_brush = CreateSolidBrush(data.palette.bg);
        data.card_brush = CreateSolidBrush(data.palette.card_bg);
        data.border_brush = CreateSolidBrush(data.palette.border);
        data.btn_brush = CreateSolidBrush(data.palette.btn_bg);
        data.btn_pressed_brush = CreateSolidBrush(data.palette.btn_pressed);
        data.accent_brush = CreateSolidBrush(data.palette.accent);
    }
}

/// Run the native Apache-2.0 Window Spy (UIA) GUI loop until closed.
pub fn run_window_spy() -> Result<(), String> {
    run_window_spy_with_options(None, false)
}

/// Run the native Apache-2.0 Window Spy (UIA) GUI loop with an optional theme override.
pub fn run_window_spy_with_theme(theme_override: Option<ThemePref>) -> Result<(), String> {
    run_window_spy_with_options(theme_override, false)
}

/// Run the native Apache-2.0 Window Spy (UIA) GUI loop with theme and event-log options.
pub fn run_window_spy_with_options(
    theme_override: Option<ThemePref>,
    open_event_log: bool,
) -> Result<(), String> {
    let initial_pref = theme_override.unwrap_or_else(load_saved_theme_pref);
    let initial_is_dark = resolve_is_dark(initial_pref, detect_os_dark_theme());
    let initial_palette = if initial_is_dark {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    };
    enable_process_dark_mode_if_supported();

    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let overlay_class_name = Wide::of("AhkWindowSpyUiaOverlay");
    let main_class_name = Wide::of("AhkWindowSpyUiaMain");

    let overlay_cls = WNDCLASSEXW {
        cbSize: core::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(overlay_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: overlay_class_name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&overlay_cls) };

    let main_cls = WNDCLASSEXW {
        cbSize: core::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: std::ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: main_class_name.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    if unsafe { RegisterClassExW(&main_cls) } == 0 {
        let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        if err != 1410 {
            return Err(format!("RegisterClassExW failed: {err}"));
        }
    }

    let overlay = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            overlay_class_name.as_ptr(),
            Wide::of("").as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::WS_POPUP,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if !overlay.is_null() {
        unsafe {
            SetLayeredWindowAttributes(overlay, TRANSPARENT_KEY, 0, LWA_COLORKEY);
            ShowWindow(overlay, SW_HIDE);
        }
    }

    let shared = Arc::new(Mutex::new(WorkerState {
        follow_mouse: true,
        frozen: false,
        latest: SpySnapshot::default(),
    }));
    let stop = Arc::new(AtomicBool::new(false));

    let worker_shared = Arc::clone(&shared);
    let worker_stop = Arc::clone(&stop);
    let worker = std::thread::spawn(move || {
        let uia = UiaClient::new();
        let uia_init_err = uia.as_ref().err().cloned();
        let uia_ref = uia.as_ref().ok();

        while !worker_stop.load(Ordering::Relaxed) {
            let (follow, frozen, prev) = {
                match worker_shared.lock() {
                    Ok(guard) => (guard.follow_mouse, guard.frozen, guard.latest.clone()),
                    Err(_) => break,
                }
            };
            if !frozen {
                let mut prev_mut = prev;
                if let Some(err) = &uia_init_err
                    && prev_mut.uia_status.is_empty()
                {
                    prev_mut.uia_status = err.clone();
                }
                let snap = capture_snapshot(uia_ref, follow, Some(&prev_mut));
                if let Ok(mut guard) = worker_shared.lock() {
                    guard.latest = snap;
                }
            }
            std::thread::sleep(Duration::from_millis(POLL_INTERVAL_MS as u64));
        }
    });

    let dpi = screen_dpi();
    let ui_font = create_dpi_font("Segoe UI", 9, 400, dpi, FF_DONTCARE as u32);
    let header_font = create_dpi_font("Segoe UI", 9, 600, dpi, FF_DONTCARE as u32);
    let mono_font = create_dpi_font("Consolas", 9, 400, dpi, FF_MODERN as u32);

    let mut boxed_data = Box::new(GuiData {
        shared: Arc::clone(&shared),
        stop: Arc::clone(&stop),
        dpi,
        overlay,
        theme_pref: initial_pref,
        is_dark: initial_is_dark,
        palette: initial_palette,
        bg_brush: std::ptr::null_mut(),
        card_brush: std::ptr::null_mut(),
        border_brush: std::ptr::null_mut(),
        btn_brush: std::ptr::null_mut(),
        btn_pressed_brush: std::ptr::null_mut(),
        accent_brush: std::ptr::null_mut(),
        ui_font,
        header_font,
        mono_font,
        follow_check: std::ptr::null_mut(),
        topmost_check: std::ptr::null_mut(),
        highlight_check: std::ptr::null_mut(),
        freeze_check: std::ptr::null_mut(),
        event_log_button: std::ptr::null_mut(),
        theme_button: std::ptr::null_mut(),
        copy_ahk_button: std::ptr::null_mut(),
        copy_uia_button: std::ptr::null_mut(),
        copy_json_button: std::ptr::null_mut(),
        event_log_hwnd: std::ptr::null_mut(),
        open_event_log_on_start: open_event_log,
        status_label: std::ptr::null_mut(),
        edit_uia: std::ptr::null_mut(),
        edit_uia_tree: std::ptr::null_mut(),
        edit_window: std::ptr::null_mut(),
        edit_mouse: std::ptr::null_mut(),
        edit_text: std::ptr::null_mut(),
        card_rects: [empty_rect(); 5],
        swatch_rect: empty_rect(),
        footer_line_y: 0,
        toolbar_line_y: 0,
        last_window_txt: String::new(),
        last_mouse_txt: String::new(),
        last_uia_txt: String::new(),
        last_uia_tree_txt: String::new(),
        last_text_txt: String::new(),
        last_status_txt: String::new(),
        last_highlight_rect: None,
        last_swatch_color: None,
        is_frozen: false,
        follow_mouse: true,
        always_on_top: true,
        highlight_enabled: true,
        manual_freeze: false,
    });
    unsafe { rebuild_palette_brushes(&mut boxed_data) };
    let data = Box::into_raw(boxed_data);

    // Golden ratio outer window size: 988 x 610 (988 / 610 = 1.6197 ~= phi)
    let win_w = scale_px(988, dpi);
    let win_h = scale_px(610, dpi);

    let title = Wide::of("AHK Window Spy (UIA)");
    let main_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            main_class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            data.cast(),
        )
    };
    if main_hwnd.is_null() {
        stop.store(true, Ordering::Relaxed);
        let _ = worker.join();
        unsafe {
            let boxed = Box::from_raw(data);
            cleanup_resources(&boxed);
        }
        return Err("Failed to create Window Spy window".to_string());
    }

    unsafe {
        ShowWindow(main_hwnd, SW_SHOW);
        let mut msg: MSG = core::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    stop.store(true, Ordering::Relaxed);
    let _ = worker.join();
    Ok(())
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rect: RECT = core::mem::zeroed();
            GetClientRect(hwnd, &mut rect);

            let key_brush = CreateSolidBrush(TRANSPARENT_KEY);
            FillRect(hdc, &rect, key_brush);
            DeleteObject(key_brush);

            let border_brush = CreateSolidBrush(HIGHLIGHT_COLOR);
            let t = 3i32;
            let top = RECT {
                left: 0,
                top: 0,
                right: rect.right,
                bottom: t.min(rect.bottom),
            };
            let bottom = RECT {
                left: 0,
                top: (rect.bottom - t).max(0),
                right: rect.right,
                bottom: rect.bottom,
            };
            let left = RECT {
                left: 0,
                top: 0,
                right: t.min(rect.right),
                bottom: rect.bottom,
            };
            let right = RECT {
                left: (rect.right - t).max(0),
                top: 0,
                right: rect.right,
                bottom: rect.bottom,
            };
            FillRect(hdc, &top, border_brush);
            FillRect(hdc, &bottom, border_brush);
            FillRect(hdc, &left, border_brush);
            FillRect(hdc, &right, border_brush);
            DeleteObject(border_brush);

            EndPaint(hwnd, &ps);
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => unsafe {
            let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let data = cs.lpCreateParams as *mut GuiData;
            SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                data as isize as _,
            );
            build_controls(hwnd, &mut *data);
            layout_controls(hwnd, &mut *data);
            let pref = (*data).theme_pref;
            apply_theme(hwnd, &mut *data, pref, detect_os_dark_theme(), true);
            if (*data).open_event_log_on_start {
                let dark = (*data).is_dark;
                super::spy_events::open_or_focus_event_log(
                    hwnd,
                    &mut (*data).event_log_hwnd,
                    dark,
                );
            }
            SetTimer(hwnd, TIMER_POLL_ID, POLL_INTERVAL_MS, None);
            0
        },
        WM_GETMINMAXINFO => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            let dpi = if ptr.is_null() {
                96
            } else {
                (*ptr).dpi
            };
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = scale_px(640, dpi);
            mmi.ptMinTrackSize.y = scale_px(440, dpi);
            0
        },
        WM_ERASEBKGND => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() {
                let hdc = wparam as HDC;
                let mut rc: RECT = core::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, (*ptr).bg_brush);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        },
        WM_SETTINGCHANGE => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() && (*ptr).theme_pref == ThemePref::Auto {
                apply_theme(hwnd, &mut *ptr, ThemePref::Auto, detect_os_dark_theme(), false);
            }
            0
        },
        WM_SIZE => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() {
                layout_controls(hwnd, &mut *ptr);
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            0
        },
        WM_PAINT => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let data = &*ptr;
                let mut rc: RECT = core::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, data.bg_brush);

                // Subtle hairline dividers beneath toolbar and above footer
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

                // Crisp themed cards with hairline border
                for card in &data.card_rects {
                    if card.right > card.left && card.bottom > card.top {
                        FillRect(hdc, card, data.card_brush);
                        FrameRect(hdc, card, data.border_brush);
                    }
                }

                // Live pixel color swatch next to Mouse/Control header
                let sw = &data.swatch_rect;
                if sw.right > sw.left && sw.bottom > sw.top {
                    let color = data.last_swatch_color.unwrap_or(data.palette.card_bg);
                    let sw_brush = CreateSolidBrush(color);
                    FillRect(hdc, sw, sw_brush);
                    DeleteObject(sw_brush);
                    FrameRect(hdc, sw, data.border_brush);
                }
            }
            EndPaint(hwnd, &ps);
            0
        },
        WM_DRAWITEM => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() && lparam != 0 {
                let dis = &*(lparam as *const DRAWITEMSTRUCT);
                draw_owner_control(&*ptr, dis);
                return 1;
            }
            0
        },
        WM_CTLCOLORSTATIC => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() {
                let data = &*ptr;
                let hdc = wparam as HDC;
                let ctrl = lparam as HWND;
                let is_edit = ctrl == data.edit_uia
                    || ctrl == data.edit_uia_tree
                    || ctrl == data.edit_window
                    || ctrl == data.edit_mouse
                    || ctrl == data.edit_text;
                if is_edit {
                    SetBkColor(hdc, data.palette.card_bg);
                    SetTextColor(hdc, data.palette.text);
                    SetBkMode(hdc, OPAQUE_BK);
                    return data.card_brush as LRESULT;
                }
                let lbl_uia = GetDlgItem(hwnd, ID_LBL_UIA);
                let lbl_tree = GetDlgItem(hwnd, ID_LBL_TREE);
                let ink = if ctrl == lbl_uia || ctrl == lbl_tree {
                    data.palette.accent
                } else if ctrl == data.status_label && data.is_frozen {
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
            if wparam == TIMER_POLL_ID {
                let ptr = GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                ) as *mut GuiData;
                if !ptr.is_null() {
                    refresh_ui(hwnd, &mut *ptr);
                }
            }
            0
        },
        WM_COMMAND => unsafe {
            let ptr = GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut GuiData;
            if !ptr.is_null() {
                let id = wparam & 0xFFFF;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    handle_command(hwnd, &mut *ptr, id);
                }
            }
            0
        },
        WM_CLOSE => unsafe {
            DestroyWindow(hwnd);
            0
        },
        WM_DESTROY => unsafe {
            KillTimer(hwnd, TIMER_POLL_ID);
            let ptr = SetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *mut GuiData;
            if !ptr.is_null() {
                let boxed = Box::from_raw(ptr);
                boxed.stop.store(true, Ordering::Relaxed);
                cleanup_resources(&boxed);
            }
            PostQuitMessage(0);
            0
        },
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn apply_theme(
    hwnd: HWND,
    data: &mut GuiData,
    pref: ThemePref,
    os_dark: Option<bool>,
    force_refresh: bool,
) {
    let new_is_dark = resolve_is_dark(pref, os_dark);
    data.theme_pref = pref;
    if !data.theme_button.is_null() {
        let label = Wide::of(pref.button_label());
        unsafe { SetWindowTextW(data.theme_button, label.as_ptr()) };
    }
    if new_is_dark != data.is_dark || force_refresh {
        data.is_dark = new_is_dark;
        data.palette = if new_is_dark {
            DARK_PALETTE
        } else {
            LIGHT_PALETTE
        };
        unsafe { rebuild_palette_brushes(data) };
        apply_titlebar_dark_mode(hwnd, new_is_dark);
        for edit in [
            data.edit_uia,
            data.edit_uia_tree,
            data.edit_window,
            data.edit_mouse,
            data.edit_text,
        ] {
            apply_control_scrollbar_theme(edit, new_is_dark);
        }
        if !data.event_log_hwnd.is_null() && unsafe { IsWindow(data.event_log_hwnd) } != 0 {
            unsafe { super::spy_events::sync_event_log_theme(data.event_log_hwnd, new_is_dark) };
        }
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
    } else if !data.theme_button.is_null() {
        unsafe { InvalidateRect(data.theme_button, std::ptr::null(), 0) };
    }
}

unsafe fn draw_owner_control(data: &GuiData, dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as usize;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;

    let (label, is_checkbox, checked) = match id {
        IDC_FOLLOW_MOUSE => ("Follow Mouse", true, data.follow_mouse),
        IDC_ALWAYS_ON_TOP => ("Always on Top", true, data.always_on_top),
        IDC_HIGHLIGHT_UIA => ("Highlight UIA", true, data.highlight_enabled),
        IDC_FREEZE => ("Freeze (Ctrl+Shift)", true, data.manual_freeze),
        IDC_EVENT_LOG_BUTTON => ("Event Log", false, false),
        IDC_THEME_BUTTON => (data.theme_pref.button_label(), false, false),
        IDC_COPY_AHK => ("Copy AHK", false, false),
        IDC_COPY_UIA => ("Copy UIA", false, false),
        IDC_COPY_JSON => ("Copy JSON", false, false),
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
            if checked {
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
            let prev_font = SelectObject(hdc, data.ui_font as HGDIOBJ);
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
            SelectObject(hdc, prev_font);
        } else {
            let fill = if pressed {
                data.btn_pressed_brush
            } else {
                data.btn_brush
            };
            FillRect(hdc, &rc, fill);
            let frame = if focused {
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
            let prev_font = SelectObject(hdc, data.ui_font as HGDIOBJ);
            SetBkMode(hdc, TRANSPARENT_BK);
            SetTextColor(hdc, data.palette.text);
            let wide = Wide::of(label);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, prev_font);
        }
    }
}

pub(crate) unsafe fn draw_checkmark(hdc: HDC, box_rc: &RECT, ink: u32) {
    let w = box_rc.right - box_rc.left;
    let h = box_rc.bottom - box_rc.top;
    if w < 8 || h < 8 {
        return;
    }
    let ink_brush = unsafe { CreateSolidBrush(ink) };
    if ink_brush.is_null() {
        return;
    }
    let px = (w / 10).max(1);
    let steps: [(i32, i32); 7] = [
        (w * 24 / 100, h * 52 / 100),
        (w * 33 / 100, h * 62 / 100),
        (w * 42 / 100, h * 70 / 100),
        (w * 51 / 100, h * 60 / 100),
        (w * 60 / 100, h * 49 / 100),
        (w * 69 / 100, h * 38 / 100),
        (w * 77 / 100, h * 28 / 100),
    ];
    for (dx, dy) in steps {
        let dot = RECT {
            left: box_rc.left + dx,
            top: box_rc.top + dy,
            right: box_rc.left + dx + px + 1,
            bottom: box_rc.top + dy + px + 1,
        };
        unsafe { FillRect(hdc, &dot, ink_brush) };
    }
    unsafe { DeleteObject(ink_brush) };
}

unsafe fn build_controls(parent: HWND, data: &mut GuiData) {
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let button_cls = Wide::of("BUTTON");
    let static_cls = Wide::of("STATIC");
    let edit_cls = Wide::of("EDIT");

    data.follow_check = create_child(
        parent,
        instance,
        &button_cls,
        "Follow Mouse",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_FOLLOW_MOUSE,
        data.ui_font,
    );

    data.topmost_check = create_child(
        parent,
        instance,
        &button_cls,
        "Always on Top",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_ALWAYS_ON_TOP,
        data.ui_font,
    );

    data.highlight_check = create_child(
        parent,
        instance,
        &button_cls,
        "Highlight UIA",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_HIGHLIGHT_UIA,
        data.ui_font,
    );

    data.freeze_check = create_child(
        parent,
        instance,
        &button_cls,
        "Freeze (Ctrl+Shift)",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_FREEZE,
        data.ui_font,
    );

    data.event_log_button = create_child(
        parent,
        instance,
        &button_cls,
        "Event Log",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_EVENT_LOG_BUTTON,
        data.ui_font,
    );

    data.theme_button = create_child(
        parent,
        instance,
        &button_cls,
        data.theme_pref.button_label(),
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_THEME_BUTTON,
        data.ui_font,
    );

    data.copy_ahk_button = create_child(
        parent,
        instance,
        &button_cls,
        "Copy AHK",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_COPY_AHK,
        data.ui_font,
    );
    data.copy_uia_button = create_child(
        parent,
        instance,
        &button_cls,
        "Copy UIA",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_COPY_UIA,
        data.ui_font,
    );
    data.copy_json_button = create_child(
        parent,
        instance,
        &button_cls,
        "Copy JSON",
        WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32,
        IDC_COPY_JSON,
        data.ui_font,
    );

    // Left (61.8% golden-ratio primary) column: UI Automation
    create_child(
        parent,
        instance,
        &static_cls,
        "UI Automation (UIA) Element",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_LBL_UIA as usize,
        data.header_font,
    );
    data.edit_uia = create_edit_card(parent, instance, &edit_cls, 3001, data.mono_font, false);

    create_child(
        parent,
        instance,
        &static_cls,
        "UIA Patterns & Ancestor Tree",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_LBL_TREE as usize,
        data.header_font,
    );
    data.edit_uia_tree = create_edit_card(parent, instance, &edit_cls, 3002, data.mono_font, true);

    // Right (38.2% golden-ratio secondary) column: Window, Mouse/Control & Text
    create_child(
        parent,
        instance,
        &static_cls,
        "Window (Title, Class, Process & Geometry)",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_LBL_WINDOW as usize,
        data.header_font,
    );
    data.edit_window = create_edit_card(parent, instance, &edit_cls, 3003, data.mono_font, false);

    create_child(
        parent,
        instance,
        &static_cls,
        "Mouse, Pixel & Win32 Control",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_LBL_MOUSE as usize,
        data.header_font,
    );
    data.edit_mouse = create_edit_card(parent, instance, &edit_cls, 3004, data.mono_font, false);

    create_child(
        parent,
        instance,
        &static_cls,
        "Visible Window Text",
        WS_CHILD | WS_VISIBLE | SS_NOPREFIX_U,
        ID_LBL_TEXT as usize,
        data.header_font,
    );
    data.edit_text = create_edit_card(parent, instance, &edit_cls, 3005, data.mono_font, false);

    data.status_label = create_child(
        parent,
        instance,
        &static_cls,
        "Live \u{2022} Hold Ctrl+Shift to freeze",
        WS_CHILD | WS_VISIBLE,
        IDC_STATUS_LABEL,
        data.ui_font,
    );
}

fn create_edit_card(
    parent: HWND,
    instance: windows_sys::Win32::Foundation::HMODULE,
    edit_cls: &Wide,
    id: usize,
    font: HFONT,
    hscroll: bool,
) -> HWND {
    let mut style =
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE as u32 | ES_READONLY as u32
            | ES_AUTOVSCROLL as u32;
    if hscroll {
        style |= WS_HSCROLL | ES_AUTOHSCROLL as u32;
    }
    create_child(parent, instance, edit_cls, "", style, id, font)
}

fn create_child(
    parent: HWND,
    instance: windows_sys::Win32::Foundation::HMODULE,
    class: &Wide,
    text: &str,
    style: u32,
    id: usize,
    font: HFONT,
) -> HWND {
    let label = Wide::of(text);
    let child = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            label.as_ptr(),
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
}

unsafe fn layout_controls(parent: HWND, data: &mut GuiData) {
    let mut rc: RECT = unsafe { core::mem::zeroed() };
    unsafe { GetClientRect(parent, &mut rc) };
    let dpi = data.dpi;
    let s = |px: i32| scale_px(px, dpi);

    let w = (rc.right - rc.left).max(s(600));
    let h = (rc.bottom - rc.top).max(s(400));

    // Fibonacci rhythm: 5 / 8 / 13
    let m = s(13);
    let gap = s(13);
    let hdr_gap = s(5);
    let hdr_h = s(18);
    let pad_x = s(7);
    let pad_y = s(5);

    let move_ctrl = |ctrl: HWND, x: i32, y: i32, ctrl_w: i32, ctrl_h: i32| {
        if !ctrl.is_null() {
            unsafe {
                SetWindowPos(
                    ctrl,
                    std::ptr::null_mut(),
                    x,
                    y,
                    ctrl_w.max(10),
                    ctrl_h.max(14),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    };

    // Toolbar layout: 1 row when wide enough, clean 2-row wrap when narrow.
    let cb_w1 = s(100);
    let cb_w2 = s(106);
    let cb_w3 = s(100);
    let cb_w4 = s(128);
    let cb_gap = s(8);
    let evt_btn_w = s(78);
    let theme_btn_w = s(90);
    let btn_w = s(74);
    let btn_json_w = s(78);
    let btn_gap = s(6);
    let btn_h = s(24);
    let cb_h = s(22);

    let checks_total = cb_w1 + cb_w2 + cb_w3 + cb_w4 + cb_gap * 3;
    let btns_total = evt_btn_w + theme_btn_w + btn_w * 2 + btn_json_w + btn_gap * 4;
    let single_row = (w - 2 * m) >= (checks_total + btns_total + gap);

    let y0 = s(9);
    let mut cx = m;
    move_ctrl(data.follow_check, cx, y0 + 1, cb_w1, cb_h);
    cx += cb_w1 + cb_gap;
    move_ctrl(data.topmost_check, cx, y0 + 1, cb_w2, cb_h);
    cx += cb_w2 + cb_gap;
    move_ctrl(data.highlight_check, cx, y0 + 1, cb_w3, cb_h);
    cx += cb_w3 + cb_gap;
    move_ctrl(data.freeze_check, cx, y0 + 1, cb_w4, cb_h);

    let (btn_y, toolbar_line_y) = if single_row {
        (y0, y0 + btn_h + s(9))
    } else {
        (y0 + cb_h + s(6), y0 + cb_h + s(6) + btn_h + s(9))
    };

    let mut bx = if single_row { w - m - btns_total } else { m };
    move_ctrl(data.event_log_button, bx, btn_y, evt_btn_w, btn_h);
    bx += evt_btn_w + btn_gap;
    move_ctrl(data.theme_button, bx, btn_y, theme_btn_w, btn_h);
    bx += theme_btn_w + btn_gap;
    move_ctrl(data.copy_ahk_button, bx, btn_y, btn_w, btn_h);
    bx += btn_w + btn_gap;
    move_ctrl(data.copy_uia_button, bx, btn_y, btn_w, btn_h);
    bx += btn_w + btn_gap;
    move_ctrl(data.copy_json_button, bx, btn_y, btn_json_w, btn_h);

    data.toolbar_line_y = toolbar_line_y;

    // Footer status bar at bottom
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

    // Content region: split horizontally by phi (61.8% UIA / 38.2% Win32)
    let content_top = toolbar_line_y + s(11);
    let content_bottom = footer_line_y - s(11);
    let avail_h = (content_bottom - content_top).max(s(220));
    let avail_w = (w - 2 * m - gap).max(s(300));

    let left_w = (avail_w * 618) / 1000;
    let right_w = avail_w - left_w;
    let left_x = m;
    let right_x = left_x + left_w + gap;

    let place_card = |idx: usize,
                      lbl_id: i32,
                      edit: HWND,
                      x: i32,
                      y: i32,
                      cw: i32,
                      card_h: i32,
                      cards: &mut [RECT; 5]| {
        let lbl = unsafe { GetDlgItem(parent, lbl_id) };
        move_ctrl(lbl, x, y, cw, hdr_h);
        let box_top = y + hdr_h + hdr_gap;
        let card = RECT {
            left: x,
            top: box_top,
            right: x + cw,
            bottom: box_top + card_h,
        };
        cards[idx] = card;
        move_ctrl(
            edit,
            card.left + pad_x,
            card.top + pad_y,
            (cw - 2 * pad_x).max(20),
            (card_h - 2 * pad_y).max(20),
        );
    };

    // Left column (UIA): 61.8% Element / 38.2% Tree & Patterns
    let left_cards_h = (avail_h - 2 * (hdr_h + hdr_gap) - gap).max(s(120));
    let h_uia = (left_cards_h * 618) / 1000;
    let h_tree = left_cards_h - h_uia;

    let mut cards = [empty_rect(); 5];
    place_card(0, ID_LBL_UIA, data.edit_uia, left_x, content_top, left_w, h_uia, &mut cards);
    let tree_y = content_top + hdr_h + hdr_gap + h_uia + gap;
    place_card(
        1,
        ID_LBL_TREE,
        data.edit_uia_tree,
        left_x,
        tree_y,
        left_w,
        h_tree,
        &mut cards,
    );

    // Right column (Win32): 38.2% Window / 38.2% Mouse+Control / 23.6% Text
    let right_cards_h = (avail_h - 3 * (hdr_h + hdr_gap) - 2 * gap).max(s(150));
    let h_win = (right_cards_h * 382) / 1000;
    let h_mouse = (right_cards_h * 382) / 1000;
    let h_text = right_cards_h - h_win - h_mouse;

    let mut ry = content_top;
    place_card(2, ID_LBL_WINDOW, data.edit_window, right_x, ry, right_w, h_win, &mut cards);
    ry += hdr_h + hdr_gap + h_win + gap;

    // Position swatch cleanly on the right edge of the Mouse header row
    let sw_w = s(24);
    let sw_h = s(14);
    let lbl_mouse = unsafe { GetDlgItem(parent, ID_LBL_MOUSE) };
    move_ctrl(lbl_mouse, right_x, ry, (right_w - sw_w - s(6)).max(80), hdr_h);
    data.swatch_rect = RECT {
        left: right_x + right_w - sw_w,
        top: ry + 1,
        right: right_x + right_w,
        bottom: ry + 1 + sw_h,
    };
    let mouse_box_top = ry + hdr_h + hdr_gap;
    cards[3] = RECT {
        left: right_x,
        top: mouse_box_top,
        right: right_x + right_w,
        bottom: mouse_box_top + h_mouse,
    };
    move_ctrl(
        data.edit_mouse,
        cards[3].left + pad_x,
        cards[3].top + pad_y,
        (right_w - 2 * pad_x).max(20),
        (h_mouse - 2 * pad_y).max(20),
    );

    ry = mouse_box_top + h_mouse + gap;
    place_card(4, ID_LBL_TEXT, data.edit_text, right_x, ry, right_w, h_text, &mut cards);

    data.card_rects = cards;
}

unsafe fn handle_command(hwnd: HWND, data: &mut GuiData, id: usize) {
    match id {
        IDC_FOLLOW_MOUSE => {
            data.follow_mouse = !data.follow_mouse;
            if let Ok(mut guard) = data.shared.lock() {
                guard.follow_mouse = data.follow_mouse;
            }
            if !data.follow_check.is_null() {
                unsafe { InvalidateRect(data.follow_check, std::ptr::null(), 0) };
            }
        }
        IDC_ALWAYS_ON_TOP => {
            data.always_on_top = !data.always_on_top;
            let insert_after = if data.always_on_top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            unsafe {
                SetWindowPos(
                    hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                if !data.topmost_check.is_null() {
                    InvalidateRect(data.topmost_check, std::ptr::null(), 0);
                }
            }
        }
        IDC_HIGHLIGHT_UIA => {
            data.highlight_enabled = !data.highlight_enabled;
            if !data.highlight_enabled {
                hide_overlay(data);
            }
            if !data.highlight_check.is_null() {
                unsafe { InvalidateRect(data.highlight_check, std::ptr::null(), 0) };
            }
        }
        IDC_FREEZE => {
            data.manual_freeze = !data.manual_freeze;
            if let Ok(mut guard) = data.shared.lock() {
                guard.frozen = data.manual_freeze || hotkey_freeze_held();
            }
            if !data.freeze_check.is_null() {
                unsafe { InvalidateRect(data.freeze_check, std::ptr::null(), 0) };
            }
        }
        IDC_EVENT_LOG_BUTTON => {
            unsafe {
                super::spy_events::open_or_focus_event_log(
                    hwnd,
                    &mut data.event_log_hwnd,
                    data.is_dark,
                );
            }
            set_text_if_changed(
                data.status_label,
                &mut data.last_status_txt,
                "Event History Log opened",
            );
        }
        IDC_THEME_BUTTON => {
            let next = data.theme_pref.next();
            save_theme_pref(next);
            let os_dark = detect_os_dark_theme();
            unsafe { apply_theme(hwnd, data, next, os_dark, false) };
            let msg = match (next, os_dark) {
                (ThemePref::Auto, Some(true)) => "Theme: Auto (OS Dark)",
                (ThemePref::Auto, Some(false)) => "Theme: Auto (OS Light)",
                (ThemePref::Auto, None) => "Theme: Auto (Dark default)",
                (ThemePref::Dark, _) => "Theme: Dark",
                (ThemePref::Light, _) => "Theme: Light",
            };
            set_text_if_changed(data.status_label, &mut data.last_status_txt, msg);
        }
        IDC_COPY_AHK => {
            if let Some(snap) = data.shared.lock().ok().map(|g| g.latest.clone())
                && clipboard_write(&snap.format_ahk_snippet()).is_ok()
            {
                set_text_if_changed(
                    data.status_label,
                    &mut data.last_status_txt,
                    "Copied AHK snippet to clipboard!",
                );
            }
        }
        IDC_COPY_UIA => {
            if let Some(snap) = data.shared.lock().ok().map(|g| g.latest.clone()) {
                let text = snap
                    .uia
                    .as_ref()
                    .map(UiaElementInfo::format_selector)
                    .unwrap_or_else(|| snap.format_window_section());
                if clipboard_write(&text).is_ok() {
                    set_text_if_changed(
                        data.status_label,
                        &mut data.last_status_txt,
                        "Copied UIA selector to clipboard!",
                    );
                }
            }
        }
        IDC_COPY_JSON => {
            if let Some(snap) = data.shared.lock().ok().map(|g| g.latest.clone())
                && clipboard_write(&snap.to_json()).is_ok()
            {
                set_text_if_changed(
                    data.status_label,
                    &mut data.last_status_txt,
                    "Copied JSON snapshot to clipboard!",
                );
            }
        }
        _ => {}
    }
}

unsafe fn refresh_ui(main_hwnd: HWND, data: &mut GuiData) {
    let key_freeze = hotkey_freeze_held();
    let frozen = data.manual_freeze || key_freeze;
    data.is_frozen = frozen;

    let snap = if let Ok(mut guard) = data.shared.lock() {
        guard.frozen = frozen;
        guard.latest.clone()
    } else {
        return;
    };

    let status = if frozen {
        if key_freeze {
            "FROZEN (Ctrl+Shift held) \u{2014} release to resume"
        } else {
            "FROZEN \u{2014} uncheck Freeze to resume"
        }
    } else if snap.preserved_self {
        "Target preserved while hovering Window Spy \u{2014} ready to copy"
    } else if snap.uia.is_some() {
        "Live \u{2022} UIA: OK \u{2014} Hold Ctrl+Shift to freeze"
    } else {
        &snap.uia_status
    };
    set_text_if_changed(data.status_label, &mut data.last_status_txt, status);

    let uia_txt = snap.format_uia_section();
    set_text_if_changed(data.edit_uia, &mut data.last_uia_txt, &uia_txt);

    let tree_txt = snap.format_uia_path_section();
    set_text_if_changed(data.edit_uia_tree, &mut data.last_uia_tree_txt, &tree_txt);

    let win_txt = snap.format_window_section();
    set_text_if_changed(data.edit_window, &mut data.last_window_txt, &win_txt);

    let mouse_txt = snap.format_mouse_and_control_section();
    set_text_if_changed(data.edit_mouse, &mut data.last_mouse_txt, &mouse_txt);

    let text_txt = snap.format_visible_text_section();
    set_text_if_changed(data.edit_text, &mut data.last_text_txt, &text_txt);

    if data.last_swatch_color != snap.pixel_colorref {
        data.last_swatch_color = snap.pixel_colorref;
        unsafe { InvalidateRect(main_hwnd, &data.swatch_rect, 0) };
    }

    update_overlay(data, &snap);
}

fn update_overlay(data: &mut GuiData, snap: &SpySnapshot) {
    if data.overlay.is_null() || !data.highlight_enabled {
        hide_overlay(data);
        return;
    }
    let Some(uia) = &snap.uia else {
        hide_overlay(data);
        return;
    };
    if !uia.rect.is_valid_nonempty() || snap.preserved_self {
        hide_overlay(data);
        return;
    }
    if data.last_highlight_rect == Some(uia.rect) {
        return;
    }
    data.last_highlight_rect = Some(uia.rect);
    unsafe {
        SetWindowPos(
            data.overlay,
            HWND_TOPMOST,
            uia.rect.left,
            uia.rect.top,
            uia.rect.width().max(4),
            uia.rect.height().max(4),
            SWP_NOACTIVATE,
        );
        ShowWindow(data.overlay, SW_SHOWNA);
        InvalidateRect(data.overlay, std::ptr::null(), 1);
    }
}

fn hide_overlay(data: &mut GuiData) {
    if !data.overlay.is_null() && data.last_highlight_rect.is_some() {
        data.last_highlight_rect = None;
        unsafe { ShowWindow(data.overlay, SW_HIDE) };
    }
}

unsafe fn cleanup_resources(data: &GuiData) {
    if !data.event_log_hwnd.is_null() && unsafe { IsWindow(data.event_log_hwnd) } != 0 {
        unsafe { DestroyWindow(data.event_log_hwnd) };
    }
    if !data.overlay.is_null() {
        unsafe { DestroyWindow(data.overlay) };
    }
    if !data.bg_brush.is_null() {
        unsafe { DeleteObject(data.bg_brush) };
    }
    if !data.card_brush.is_null() {
        unsafe { DeleteObject(data.card_brush) };
    }
    if !data.border_brush.is_null() {
        unsafe { DeleteObject(data.border_brush) };
    }
    if !data.btn_brush.is_null() {
        unsafe { DeleteObject(data.btn_brush) };
    }
    if !data.btn_pressed_brush.is_null() {
        unsafe { DeleteObject(data.btn_pressed_brush) };
    }
    if !data.accent_brush.is_null() {
        unsafe { DeleteObject(data.accent_brush) };
    }
    if !data.ui_font.is_null() {
        unsafe { DeleteObject(data.ui_font) };
    }
    if !data.header_font.is_null() {
        unsafe { DeleteObject(data.header_font) };
    }
    if !data.mono_font.is_null() {
        unsafe { DeleteObject(data.mono_font) };
    }
}

fn set_text_if_changed(hwnd: HWND, cached: &mut String, next: &str) {
    if !hwnd.is_null() && *cached != next {
        *cached = next.to_string();
        let wide = Wide::of(next);
        unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
    }
}

fn hotkey_freeze_held() -> bool {
    unsafe {
        (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
            && (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0
    }
}

pub(crate) fn screen_dpi() -> i32 {
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSY as i32);
        ReleaseDC(std::ptr::null_mut(), hdc);
        dpi.max(96)
    }
}

pub(crate) fn scale_px(px: i32, dpi: i32) -> i32 {
    (px * dpi + 48) / 96
}

pub(crate) fn create_dpi_font(
    face: &str,
    pt: i32,
    weight: i32,
    dpi: i32,
    pitch_and_family: u32,
) -> HFONT {
    let height = -((pt * dpi + 36) / 72);
    let mut name = [0u16; 32];
    for (idx, code) in face.encode_utf16().take(31).enumerate() {
        name[idx] = code;
    }
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH as u32) | pitch_and_family,
            name.as_ptr(),
        )
    }
}

fn empty_rect() -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }
}

fn parse_hex_colorref(hex: &str) -> Option<u32> {
    let clean = hex.strip_prefix('#')?;
    if clean.len() != 6 {
        return None;
    }
    let r = u32::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u32::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u32::from_str_radix(&clean[4..6], 16).ok()?;
    Some((b << 16) | (g << 8) | r)
}

fn cursor_position() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        (pt.x, pt.y)
    } else {
        (0, 0)
    }
}

pub(crate) fn active_window_and_focus_control() -> (i64, i64) {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() {
        return (0, 0);
    }
    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(fg, &mut pid) };
    let mut gui: GUITHREADINFO = unsafe { core::mem::zeroed() };
    gui.cbSize = core::mem::size_of::<GUITHREADINFO>() as u32;
    if unsafe { GetGUIThreadInfo(tid, &mut gui) } != 0 && !gui.hwndFocus.is_null() {
        (fg as i64, gui.hwndFocus as i64)
    } else {
        (fg as i64, fg as i64)
    }
}

pub(crate) fn window_title_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

pub(crate) fn window_class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

pub(crate) fn window_text_timeout(hwnd: HWND, max_chars: usize) -> String {
    let cap = max_chars.clamp(16, 4096);
    let mut buf = vec![0u16; cap];
    let mut copied = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            buf.len(),
            buf.as_mut_ptr() as LPARAM,
            SMTO_ABORTIFHUNG,
            50,
            &mut copied,
        )
    };
    if ok == 0 || copied == 0 {
        return String::new();
    }
    let len = copied.min(buf.len() - 1);
    String::from_utf16_lossy(&buf[..len])
}

pub(crate) fn rect_tuple(hwnd: HWND) -> (i32, i32, i32, i32) {
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return (0, 0, 0, 0);
    }
    let mut rc: RECT = unsafe { core::mem::zeroed() };
    if unsafe { GetWindowRect(hwnd, &mut rc) } != 0 {
        (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)
    } else {
        (0, 0, 0, 0)
    }
}

pub(crate) fn client_screen_rect_tuple(hwnd: HWND) -> (i32, i32, i32, i32) {
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return (0, 0, 0, 0);
    }
    let mut rc: RECT = unsafe { core::mem::zeroed() };
    if unsafe { GetClientRect(hwnd, &mut rc) } == 0 {
        return (0, 0, 0, 0);
    }
    let mut pt = POINT {
        x: rc.left,
        y: rc.top,
    };
    unsafe { MapWindowPoints(hwnd, std::ptr::null_mut(), &mut pt, 1) };
    (pt.x, pt.y, rc.right - rc.left, rc.bottom - rc.top)
}

fn collect_visible_window_text(root: HWND) -> String {
    struct Collector {
        lines: Vec<String>,
        bytes: usize,
    }
    unsafe extern "system" fn enum_proc(child: HWND, lparam: LPARAM) -> BOOL {
        let col = unsafe { &mut *(lparam as *mut Collector) };
        if col.bytes >= 4096 {
            return 0;
        }
        if unsafe { IsWindowVisible(child) } != 0 {
            let text = window_text_timeout(child, 512);
            let trimmed = text.trim();
            if !trimmed.is_empty() && !col.lines.iter().any(|existing| existing == trimmed) {
                col.bytes += trimmed.len() + 2;
                col.lines.push(trimmed.to_string());
            }
        }
        1
    }

    let mut col = Collector {
        lines: Vec::new(),
        bytes: 0,
    };
    unsafe {
        EnumChildWindows(root, Some(enum_proc), &mut col as *mut Collector as LPARAM);
    }
    col.lines.join("\r\n")
}

fn sanitize_single_line(text: &str, max_chars: usize) -> String {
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

fn escape_ahk_string(text: &str) -> String {
    text.replace('`', "``").replace('"', "`\"")
}

pub(crate) fn json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_once_returns_mouse_and_window_snapshot() {
        let snap = capture_once();
        assert!(!snap.format_window_section().is_empty());
        assert!(!snap.format_mouse_and_control_section().is_empty());
        assert!(!snap.format_cli_report().is_empty());
        assert!(snap.format_ahk_snippet().contains("WinActivate(winTitle)"));
        let json = snap.to_json();
        assert!(json.contains("\"license\":\"Apache-2.0\""));
        assert!(json.contains("\"uia_status\":"));
    }

    #[test]
    fn interactive_gui_probe_does_not_panic() {
        let _available = has_interactive_gui();
    }

    #[test]
    fn colorref_parser_handles_hex_and_invalid() {
        assert_eq!(parse_hex_colorref("#E53935"), Some(0x0035_39E5));
        assert_eq!(parse_hex_colorref("N/A"), None);
    }

    #[test]
    fn theme_resolution_follows_os_and_defaults_to_dark_when_unsupported() {
        assert!(resolve_is_dark(ThemePref::Auto, None));
        assert!(resolve_is_dark(ThemePref::Auto, Some(true)));
        assert!(!resolve_is_dark(ThemePref::Auto, Some(false)));
        assert!(resolve_is_dark(ThemePref::Dark, Some(false)));
        assert!(!resolve_is_dark(ThemePref::Light, Some(true)));
        assert!(!resolve_is_dark(ThemePref::Light, None));
    }

    #[test]
    fn theme_pref_roundtrips_and_cycles() {
        assert_eq!(ThemePref::parse("auto"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("SYSTEM"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("os"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("dark"), Some(ThemePref::Dark));
        assert_eq!(ThemePref::parse(" light "), Some(ThemePref::Light));
        assert_eq!(ThemePref::parse("unknown"), None);

        assert_eq!(ThemePref::Auto.as_str(), "auto");
        assert_eq!(ThemePref::Dark.as_str(), "dark");
        assert_eq!(ThemePref::Light.as_str(), "light");

        assert_eq!(ThemePref::Auto.next(), ThemePref::Dark);
        assert_eq!(ThemePref::Dark.next(), ThemePref::Light);
        assert_eq!(ThemePref::Light.next(), ThemePref::Auto);
    }
}
