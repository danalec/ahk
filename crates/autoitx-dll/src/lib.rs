// SPDX-License-Identifier: AGPL-3.0-only
//! Clean-room AutoItX v3 C ABI (`AU3_*`) backed by `ahk` and `ahk-box`.
//!
//! Exports all 117 `AU3_*` functions matching `AutoItX3_DLL.h` using the
//! platform `extern "system"` calling convention (`WINAPI` / `stdcall` on
//! 32-bit Windows, C ABI on 64-bit Windows and Unix), UTF-16 `LPCWSTR`/`LPWSTR`
//! buffers with `nBufSize` character-count truncation including NUL, and
//! `AU3_INTDEFAULT = -2147483647`.

#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::cell::RefCell;
use std::time::Duration;

use ahk::au3::options::Au3Options;
use ahk::desktop::{
    ControlAnswer, ControlEdit, Desktop, TitleMatch, WaitFor, WindowAnswer, WindowInfo,
};

/// Sentinel "default" value for integer parameters in AutoItX (`-2147483647`).
pub const AU3_INTDEFAULT: i32 = -2147483647;

/// C-compatible Win32 `LPCWSTR` (const pointer to NUL-terminated UTF-16).
pub type Lpcwstr = *const u16;
/// C-compatible Win32 `LPWSTR` (mutable pointer to UTF-16 buffer).
pub type Lpwstr = *mut u16;
/// C-compatible Win32 `HWND`.
pub type Hwnd = *mut core::ffi::c_void;
/// C-compatible Win32 `DWORD`.
pub type Dword = u32;

/// C-compatible Win32 `RECT`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// C-compatible Win32 `POINT`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

struct Au3XState {
    options: Au3Options,
    last_error: i32,
    desktop: Box<dyn Desktop>,
}

impl Au3XState {
    fn new() -> Self {
        Self {
            options: Au3Options::default(),
            last_error: 0,
            desktop: make_desktop(),
        }
    }

    fn reset(&mut self) {
        self.options = Au3Options::default();
        self.last_error = 0;
    }

    fn title_match(&self) -> TitleMatch {
        match self.options.win_title_match_mode.abs() {
            2 => TitleMatch::Contains,
            3 => TitleMatch::Exact,
            _ => TitleMatch::Starts,
        }
    }

    fn find_window(&mut self, title: &str) -> Option<WindowInfo> {
        let mode = self.title_match();
        let list = self.desktop.matching_windows(title, mode).ok()?;
        let first = list.into_iter().next()?;
        let h = parse_hwnd_str(&first.id);
        if let Ok(all) = self.desktop.windows()
            && let Some(w) = all.into_iter().find(|w| w.id as usize == h)
        {
            return Some(w);
        }
        Some(WindowInfo {
            id: h as i64,
            title: String::new(),
            class: first.class,
            active: false,
            exe: String::new(),
            pid: 0,
            text: String::new(),
        })
    }

    fn window_by_hwnd(&mut self, hwnd: Hwnd) -> Option<WindowInfo> {
        let h = hwnd as usize;
        if h == 0 {
            return None;
        }
        if let Ok(all) = self.desktop.windows()
            && let Some(w) = all.into_iter().find(|w| w.id as usize == h)
        {
            return Some(w);
        }
        Some(WindowInfo {
            id: h as i64,
            title: String::new(),
            class: String::new(),
            active: false,
            exe: String::new(),
            pid: 0,
            text: String::new(),
        })
    }
}

fn make_desktop() -> Box<dyn Desktop> {
    #[cfg(windows)]
    {
        Box::new(ahk_box::windows::WindowsDesktop::new())
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "linux")]
        {
            if ahk_box::desktop_kind().eq_ignore_ascii_case("x11") && ahk_box::x11_available() {
                return Box::new(ahk_box::x11::X11Desktop::new());
            }
        }
        Box::new(ahk_box::LabDesktop::new())
    }
}

thread_local! {
    static STATE: RefCell<Au3XState> = RefCell::new(Au3XState::new());
}

fn with_state<R>(f: impl FnOnce(&mut Au3XState) -> R) -> R {
    STATE.with(|cell| f(&mut cell.borrow_mut()))
}

fn parse_hwnd_str(id: &str) -> usize {
    let t = id.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).unwrap_or(0)
    } else {
        t.parse::<usize>().unwrap_or(0)
    }
}

unsafe fn read_utf16(ptr: Lpcwstr) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 1_048_576 {
            break;
        }
    }
    let slice = unsafe { core::slice::from_raw_parts(ptr, len) };
    String::from_utf16_lossy(slice)
}

/// Write `text` into a caller-provided UTF-16 buffer of `buf_size` UTF-16 code units
/// (including the terminating NUL). Truncates at `buf_size - 1` units.
unsafe fn write_utf16(buf: Lpwstr, buf_size: i32, text: &str) {
    if buf.is_null() || buf_size <= 0 {
        return;
    }
    let cap = (buf_size as usize).saturating_sub(1);
    let mut written = 0usize;
    for unit in text.encode_utf16().take(cap) {
        unsafe { *buf.add(written) = unit };
        written += 1;
    }
    unsafe { *buf.add(written) = 0 };
}

fn norm_button(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "left" | "main" | "primary" => "left",
        "right" | "menu" | "secondary" => "right",
        "middle" => "middle",
        _ => "left",
    }
}

fn hwnd_query(hwnd: Hwnd) -> String {
    format!("ahk_id {}", hwnd as usize)
}

fn title_query(title: &str) -> String {
    if title.eq_ignore_ascii_case("[ACTIVE]") {
        "A".to_string()
    } else {
        title.to_string()
    }
}

// ============================================================================
// Init, Error, Options (4 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Init() {
    with_state(|st| st.reset());
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_error() -> i32 {
    with_state(|st| st.last_error)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_AutoItSetOption(szOption: Lpcwstr, nValue: i32) -> i32 {
    let opt = unsafe { read_utf16(szOption) };
    let lower = opt.to_ascii_lowercase();
    with_state(|st| {
        st.last_error = 0;
        // Measured live against official AutoItX3_x64.dll (3.3.18.0):
        // negative delays are ignored, and invalid WinTextMatchMode/WinTitleMatchMode reset to 1.
        let effective = match lower.as_str() {
            "mouseclickdelay" | "mouseclickdowndelay" | "mouseclickdragdelay" | "winwaitdelay"
                if nValue < 0 =>
            {
                return st.options.get_or_set(&opt, None).ok().map_or(0, |p| p.to_i64() as i32);
            }
            "wintextmatchmode" if !matches!(nValue, 1 | 2) => 1,
            "wintitlematchmode" if !matches!(nValue, 1..=4) => 1,
            _ => nValue,
        };
        match st.options.set_int(&opt, effective) {
            Some(prev) => prev,
            None => {
                st.last_error = 1;
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Opt(szOption: Lpcwstr, nValue: i32) -> i32 {
    unsafe { AU3_AutoItSetOption(szOption, nValue) }
}

// ============================================================================
// Clipboard (2 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ClipGet(szClip: Lpwstr, nBufSize: i32) {
    let txt = with_state(|st| {
        st.last_error = 0;
        match st.desktop.clipboard_read() {
            Ok(s) => s,
            Err(_) => {
                st.last_error = 1;
                String::new()
            }
        }
    });
    unsafe { write_utf16(szClip, nBufSize, &txt) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ClipPut(szClip: Lpcwstr) {
    let txt = unsafe { read_utf16(szClip) };
    with_state(|st| {
        st.last_error = if st.desktop.clipboard_write(&txt).is_ok() {
            0
        } else {
            1
        };
    });
}

// ============================================================================
// Controls (30 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlClick(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    _szButton: Lpcwstr,
    _nNumClicks: i32,
    _nX: i32,
    _nY: i32,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_click(&ctrl, &title), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlClickByHandle(
    hWnd: Hwnd,
    hCtrl: Hwnd,
    _szButton: Lpcwstr,
    _nNumClicks: i32,
    _nX: i32,
    _nY: i32,
) -> i32 {
    let q = hwnd_query(hWnd);
    let ctrl = format!("{}", hCtrl as usize);
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_click(&ctrl, &q), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlCommand(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    szCommand: Lpcwstr,
    szExtra: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    let cmd = unsafe { read_utf16(szCommand) };
    let extra = unsafe { read_utf16(szExtra) };
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(w.id as u64, &ctrl)
            && st.desktop.control_command_hwnd(ch, &cmd, &extra).is_ok()
        {
            return "1".to_string();
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szResult, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlCommandByHandle(
    _hWnd: Hwnd,
    hCtrl: Hwnd,
    szCommand: Lpcwstr,
    szExtra: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    let cmd = unsafe { read_utf16(szCommand) };
    let extra = unsafe { read_utf16(szExtra) };
    let out = with_state(|st| {
        st.last_error = 0;
        if st.desktop.control_command_hwnd(hCtrl as u64, &cmd, &extra).is_ok() {
            "1".to_string()
        } else {
            st.last_error = 1;
            String::new()
        }
    });
    unsafe { write_utf16(szResult, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlListView(
    _szTitle: Lpcwstr,
    _szText: Lpcwstr,
    _szControl: Lpcwstr,
    _szCommand: Lpcwstr,
    _szExtra1: Lpcwstr,
    _szExtra2: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szResult, nBufSize, "") };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlListViewByHandle(
    _hWnd: Hwnd,
    _hCtrl: Hwnd,
    _szCommand: Lpcwstr,
    _szExtra1: Lpcwstr,
    _szExtra2: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szResult, nBufSize, "") };
}

fn ctrl_state_op(title: &str, ctrl: &str, sub: &str) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(title)
            && let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(w.id as u64, ctrl)
            && st.desktop.control_command_hwnd(ch, sub, "").is_ok()
        {
            return 1;
        }
        st.last_error = 1;
        0
    })
}

fn ctrl_state_op_hwnd(hCtrl: Hwnd, sub: &str) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if hCtrl as usize != 0 && st.desktop.control_command_hwnd(hCtrl as u64, sub, "").is_ok() {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlDisable(szTitle: Lpcwstr, _szText: Lpcwstr, szControl: Lpcwstr) -> i32 {
    ctrl_state_op(&title_query(&unsafe { read_utf16(szTitle) }), &unsafe { read_utf16(szControl) }, "Disable")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlDisableByHandle(_hWnd: Hwnd, hCtrl: Hwnd) -> i32 {
    ctrl_state_op_hwnd(hCtrl, "Disable")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlEnable(szTitle: Lpcwstr, _szText: Lpcwstr, szControl: Lpcwstr) -> i32 {
    ctrl_state_op(&title_query(&unsafe { read_utf16(szTitle) }), &unsafe { read_utf16(szControl) }, "Enable")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlEnableByHandle(_hWnd: Hwnd, hCtrl: Hwnd) -> i32 {
    ctrl_state_op_hwnd(hCtrl, "Enable")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlFocus(szTitle: Lpcwstr, _szText: Lpcwstr, szControl: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_focus(&ctrl, &title), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlFocusByHandle(hWnd: Hwnd, hCtrl: Hwnd) -> i32 {
    let q = hwnd_query(hWnd);
    let ctrl = format!("{}", hCtrl as usize);
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_focus(&ctrl, &q), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetFocus(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControlWithFocus: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(Some(cls)) = st.desktop.window_focused_control(w.id as u64)
        {
            return cls;
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szControlWithFocus, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetFocusByHandle(
    hWnd: Hwnd,
    szControlWithFocus: Lpwstr,
    nBufSize: i32,
) {
    let out = with_state(|st| {
        st.last_error = 0;
        if let Ok(Some(cls)) = st.desktop.window_focused_control(hWnd as u64) {
            return cls;
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szControlWithFocus, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetHandle(hWnd: Hwnd, szControl: Lpcwstr) -> Hwnd {
    let ctrl = unsafe { read_utf16(szControl) };
    with_state(|st| {
        st.last_error = 0;
        if let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(hWnd as u64, &ctrl) {
            return ch as usize as Hwnd;
        }
        st.last_error = 1;
        core::ptr::null_mut()
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetHandleAsText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    szRetText: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(w.id as u64, &ctrl)
        {
            return format!("0x{:08X}", ch);
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetPos(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    lpRect: *mut Rect,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(w.id as u64, &ctrl)
            && let Ok((x, y, wi, hi)) = st.desktop.window_control_pos(w.id as u64, ch)
        {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: x as i32,
                        top: y as i32,
                        right: (x + wi) as i32,
                        bottom: (y + hi) as i32,
                    };
                }
            }
            return 1;
        }
        if !lpRect.is_null() {
            unsafe { *lpRect = Rect::default() };
        }
        st.last_error = 1;
        1
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetPosByHandle(hWnd: Hwnd, hCtrl: Hwnd, lpRect: *mut Rect) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Ok((x, y, wi, hi)) = st.desktop.window_control_pos(hWnd as u64, hCtrl as u64) {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: x as i32,
                        top: y as i32,
                        right: (x + wi) as i32,
                        bottom: (y + hi) as i32,
                    };
                }
            }
            return 1;
        }
        st.last_error = 1;
        0
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    szControlText: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    let out = with_state(|st| {
        st.last_error = 0;
        match st.desktop.control_text(&ctrl, &title) {
            Ok(ControlAnswer::Found(t)) => t,
            _ => {
                st.last_error = 1;
                String::new()
            }
        }
    });
    unsafe { write_utf16(szControlText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlGetTextByHandle(
    hWnd: Hwnd,
    hCtrl: Hwnd,
    szControlText: Lpwstr,
    nBufSize: i32,
) {
    let q = hwnd_query(hWnd);
    let ctrl = format!("{}", hCtrl as usize);
    let out = with_state(|st| {
        st.last_error = 0;
        match st.desktop.control_text(&ctrl, &q) {
            Ok(ControlAnswer::Found(t)) => t,
            _ => {
                st.last_error = 1;
                String::new()
            }
        }
    });
    unsafe { write_utf16(szControlText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlHide(szTitle: Lpcwstr, _szText: Lpcwstr, szControl: Lpcwstr) -> i32 {
    ctrl_state_op(&title_query(&unsafe { read_utf16(szTitle) }), &unsafe { read_utf16(szControl) }, "Hide")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlHideByHandle(_hWnd: Hwnd, hCtrl: Hwnd) -> i32 {
    ctrl_state_op_hwnd(hCtrl, "Hide")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlMove(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    nX: i32,
    nY: i32,
    nWidth: i32,
    nHeight: i32,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(Some(ch)) = st.desktop.resolve_control_hwnd(w.id as u64, &ctrl)
            && st
                .desktop
                .control_move_hwnd(
                    w.id as u64,
                    ch,
                    Some(nX as i64),
                    Some(nY as i64),
                    (nWidth >= 0).then_some(nWidth as i64),
                    (nHeight >= 0).then_some(nHeight as i64),
                )
                .is_ok()
        {
            return 1;
        }
        st.last_error = 1;
        0
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlMoveByHandle(
    hWnd: Hwnd,
    hCtrl: Hwnd,
    nX: i32,
    nY: i32,
    nWidth: i32,
    nHeight: i32,
) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if st
            .desktop
            .control_move_hwnd(
                hWnd as u64,
                hCtrl as u64,
                Some(nX as i64),
                Some(nY as i64),
                (nWidth >= 0).then_some(nWidth as i64),
                (nHeight >= 0).then_some(nHeight as i64),
            )
            .is_ok()
        {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlSend(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    szSendText: Lpcwstr,
    _nMode: i32,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    let text = unsafe { read_utf16(szSendText) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_send_text(&ctrl, &title, &text), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlSendByHandle(
    hWnd: Hwnd,
    hCtrl: Hwnd,
    szSendText: Lpcwstr,
    _nMode: i32,
) -> i32 {
    let q = hwnd_query(hWnd);
    let ctrl = format!("{}", hCtrl as usize);
    let text = unsafe { read_utf16(szSendText) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_send_text(&ctrl, &q, &text), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlSetText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szControl: Lpcwstr,
    szControlText: Lpcwstr,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let ctrl = unsafe { read_utf16(szControl) };
    let text = unsafe { read_utf16(szControlText) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_set_text(&ctrl, &title, &text), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlSetTextByHandle(
    hWnd: Hwnd,
    hCtrl: Hwnd,
    szControlText: Lpcwstr,
) -> i32 {
    let q = hwnd_query(hWnd);
    let ctrl = format!("{}", hCtrl as usize);
    let text = unsafe { read_utf16(szControlText) };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.control_set_text(&ctrl, &q, &text), Ok(ControlEdit::Done)) {
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlShow(szTitle: Lpcwstr, _szText: Lpcwstr, szControl: Lpcwstr) -> i32 {
    ctrl_state_op(&title_query(&unsafe { read_utf16(szTitle) }), &unsafe { read_utf16(szControl) }, "Show")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlShowByHandle(_hWnd: Hwnd, hCtrl: Hwnd) -> i32 {
    ctrl_state_op_hwnd(hCtrl, "Show")
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlTreeView(
    _szTitle: Lpcwstr,
    _szText: Lpcwstr,
    _szControl: Lpcwstr,
    _szCommand: Lpcwstr,
    _szExtra1: Lpcwstr,
    _szExtra2: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szResult, nBufSize, "") };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ControlTreeViewByHandle(
    _hWnd: Hwnd,
    _hCtrl: Hwnd,
    _szCommand: Lpcwstr,
    _szExtra1: Lpcwstr,
    _szExtra2: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szResult, nBufSize, "") };
}

// ============================================================================
// DriveMap & Admin (4 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_DriveMapAdd(
    _szDevice: Lpcwstr,
    _szShare: Lpcwstr,
    _nFlags: i32,
    _szUser: Lpcwstr,
    _szPwd: Lpcwstr,
    szResult: Lpwstr,
    nBufSize: i32,
) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szResult, nBufSize, "") };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_DriveMapDel(_szDevice: Lpcwstr) -> i32 {
    with_state(|st| st.last_error = 1);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_DriveMapGet(_szDevice: Lpcwstr, szMapping: Lpwstr, nBufSize: i32) {
    with_state(|st| st.last_error = 1);
    unsafe { write_utf16(szMapping, nBufSize, "") };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_IsAdmin() -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if st.desktop.is_admin().unwrap_or(false) { 1 } else { 0 }
    })
}

// ============================================================================
// Mouse (8 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseClick(
    szButton: Lpcwstr,
    nX: i32,
    nY: i32,
    nClicks: i32,
    _nSpeed: i32,
) -> i32 {
    let btn = norm_button(&unsafe { read_utf16(szButton) });
    let clicks = nClicks.max(1) as u32;
    with_state(|st| {
        st.last_error = 0;
        let (x, y) = if nX == AU3_INTDEFAULT || nY == AU3_INTDEFAULT {
            st.desktop.mouse_position().unwrap_or((0, 0))
        } else {
            (nX as i64, nY as i64)
        };
        if st.desktop.click(x, y, btn, clicks).is_ok() { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseClickDrag(
    szButton: Lpcwstr,
    nX1: i32,
    nY1: i32,
    nX2: i32,
    nY2: i32,
    _nSpeed: i32,
) -> i32 {
    let btn = norm_button(&unsafe { read_utf16(szButton) });
    with_state(|st| {
        st.last_error = 0;
        let _ = st.desktop.move_pointer(nX1 as i64, nY1 as i64);
        let _ = st.desktop.mouse_down(Some(nX1 as i64), Some(nY1 as i64), btn);
        let _ = st.desktop.move_pointer(nX2 as i64, nY2 as i64);
        let _ = st.desktop.mouse_up(Some(nX2 as i64), Some(nY2 as i64), btn);
        1
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseDown(szButton: Lpcwstr) {
    let btn = norm_button(&unsafe { read_utf16(szButton) });
    with_state(|st| {
        let _ = st.desktop.mouse_down(None, None, btn);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseGetCursor() -> i32 {
    with_state(|st| {
        st.last_error = 0;
        match st.desktop.cursor_shape().ok().as_deref() {
            Some("AppStarting") => 1,
            Some("Arrow") => 2,
            Some("Cross") => 3,
            Some("Help") => 4,
            Some("IBeam") => 5,
            Some("No") => 9,
            Some("SizeAll") => 10,
            Some("SizeNESW") => 11,
            Some("SizeNS") => 12,
            Some("SizeNWSE") => 13,
            Some("SizeWE") => 14,
            Some("UpArrow") => 15,
            Some("Wait") => 16,
            _ => 0,
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseGetPos(lpPoint: *mut Point) {
    let (x, y) = with_state(|st| st.desktop.mouse_position().unwrap_or((0, 0)));
    if !lpPoint.is_null() {
        unsafe {
            *lpPoint = Point { x: x as i32, y: y as i32 };
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseMove(nX: i32, nY: i32, _nSpeed: i32) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if st.desktop.move_pointer(nX as i64, nY as i64).is_ok() { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseUp(szButton: Lpcwstr) {
    let btn = norm_button(&unsafe { read_utf16(szButton) });
    with_state(|st| {
        let _ = st.desktop.mouse_up(None, None, btn);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_MouseWheel(szDirection: Lpcwstr, nClicks: i32) {
    let dir_raw = unsafe { read_utf16(szDirection) };
    let dir = if dir_raw.eq_ignore_ascii_case("up") { "WheelUp" } else { "WheelDown" };
    let amount = nClicks.max(1) as u32;
    with_state(|st| {
        let _ = st.desktop.mouse_wheel(None, None, dir, amount);
    });
}

// ============================================================================
// Pixel (3 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_PixelChecksum(lpRect: *mut Rect, nStep: i32) -> u32 {
    if lpRect.is_null() {
        return 0;
    }
    let r = unsafe { *lpRect };
    let step = nStep.max(1);
    with_state(|st| {
        st.last_error = 0;
        let mut s1: u32 = 1;
        let mut s2: u32 = 0;
        let mut y = r.top;
        while y <= r.bottom {
            let mut x = r.left;
            while x <= r.right {
                if let Ok(hex) = st.desktop.pixel(x as i64, y as i64) {
                    let v = u32::from_str_radix(hex.trim_start_matches("0x"), 16).unwrap_or(0);
                    for b in [(v >> 16) as u8, (v >> 8) as u8, v as u8] {
                        s1 = (s1 + b as u32) % 65521;
                        s2 = (s2 + s1) % 65521;
                    }
                }
                x += step;
            }
            y += step;
        }
        (s2 << 16) | s1
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_PixelGetColor(nX: i32, nY: i32) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        match st.desktop.pixel(nX as i64, nY as i64) {
            Ok(hex) => {
                let cleaned = hex
                    .trim()
                    .trim_start_matches('#')
                    .trim_start_matches("0x")
                    .trim_start_matches("0X");
                i32::from_str_radix(cleaned, 16).unwrap_or(-1)
            }
            Err(_) => {
                st.last_error = 1;
                -1
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_PixelSearch(
    lpRect: *mut Rect,
    nCol: i32,
    _nVar: i32,
    _nStep: i32,
    pPointResult: *mut Point,
) {
    if lpRect.is_null() {
        with_state(|st| st.last_error = 1);
        return;
    }
    let r = unsafe { *lpRect };
    let color = format!("0x{:06X}", nCol & 0xFF_FFFF);
    with_state(|st| {
        st.last_error = 0;
        match st
            .desktop
            .pixel_search(r.left as i64, r.top as i64, r.right as i64, r.bottom as i64, &color)
        {
            Ok(Some((px, py))) => {
                if !pPointResult.is_null() {
                    unsafe {
                        *pPointResult = Point { x: px as i32, y: py as i32 };
                    }
                }
            }
            _ => {
                st.last_error = 1;
            }
        }
    });
}

// ============================================================================
// Process & Run (9 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ProcessClose(szProcess: Lpcwstr) -> i32 {
    let target = unsafe { read_utf16(szProcess) };
    with_state(|st| {
        st.last_error = 0;
        if st.desktop.process_close(&target).is_ok() { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ProcessExists(szProcess: Lpcwstr) -> i32 {
    let target = unsafe { read_utf16(szProcess) };
    with_state(|st| {
        st.last_error = 0;
        let which = if target.is_empty() { None } else { Some(target.as_str()) };
        st.desktop.process_exist(which).unwrap_or(0) as i32
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ProcessSetPriority(szProcess: Lpcwstr, nPriority: i32) -> i32 {
    let target = unsafe { read_utf16(szProcess) };
    let level = match nPriority {
        0 => "Low",
        1 => "BelowNormal",
        3 => "AboveNormal",
        4 => "High",
        5 => "Realtime",
        _ => "Normal",
    };
    with_state(|st| {
        st.last_error = 0;
        let which = if target.is_empty() { None } else { Some(target.as_str()) };
        if matches!(st.desktop.process_set_priority(level, which), Ok(Some(_))) { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ProcessWait(szProcess: Lpcwstr, nTimeout: i32) -> i32 {
    let target = unsafe { read_utf16(szProcess) };
    let secs = (nTimeout > 0).then_some(nTimeout as f64);
    with_state(|st| {
        st.last_error = 0;
        st.desktop.process_wait(&target, secs).unwrap_or(0) as i32
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ProcessWaitClose(szProcess: Lpcwstr, nTimeout: i32) -> i32 {
    let target = unsafe { read_utf16(szProcess) };
    let secs = (nTimeout > 0).then_some(nTimeout as f64);
    with_state(|st| {
        st.last_error = 0;
        // process_wait_close returns 0 when exited/absent, PID on timeout.
        if matches!(st.desktop.process_wait_close(&target, secs), Ok(0)) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Run(szProgram: Lpcwstr, szDir: Lpcwstr, _nShowFlag: i32) -> i32 {
    let prog = unsafe { read_utf16(szProgram) };
    let dir = unsafe { read_utf16(szDir) };
    with_state(|st| {
        st.last_error = 0;
        match st.desktop.launch(&prog, &dir) {
            Ok(pid) => pid as i32,
            Err(_) => {
                st.last_error = 1;
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_RunWait(szProgram: Lpcwstr, szDir: Lpcwstr, _nShowFlag: i32) -> i32 {
    let prog = unsafe { read_utf16(szProgram) };
    let dir = unsafe { read_utf16(szDir) };
    with_state(|st| {
        st.last_error = 0;
        match st.desktop.run(&prog, &dir) {
            Ok((code, _, _)) => code,
            Err(_) => {
                st.last_error = 1;
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_RunAs(
    _szUser: Lpcwstr,
    _szDomain: Lpcwstr,
    _szPassword: Lpcwstr,
    _nLogonFlag: i32,
    szProgram: Lpcwstr,
    szDir: Lpcwstr,
    nShowFlag: i32,
) -> i32 {
    unsafe { AU3_Run(szProgram, szDir, nShowFlag) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_RunAsWait(
    _szUser: Lpcwstr,
    _szDomain: Lpcwstr,
    _szPassword: Lpcwstr,
    _nLogonFlag: i32,
    szProgram: Lpcwstr,
    szDir: Lpcwstr,
    nShowFlag: i32,
) -> i32 {
    unsafe { AU3_RunWait(szProgram, szDir, nShowFlag) }
}

// ============================================================================
// Send, Shutdown, Sleep, Statusbar, ToolTip (6 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Send(szSendText: Lpcwstr, _nMode: i32) {
    let txt = unsafe { read_utf16(szSendText) };
    with_state(|st| {
        let _ = st.desktop.type_text(&txt);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Shutdown(nFlags: i32) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if st.desktop.shutdown(nFlags as i64).is_ok() { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_Sleep(nMilliseconds: i32) {
    if nMilliseconds > 0 {
        std::thread::sleep(Duration::from_millis(nMilliseconds as u64));
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_StatusbarGetText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    nPart: i32,
    szStatusText: Lpwstr,
    nBufSize: i32,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let (ok, out) = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && let Ok(txt) = st.desktop.window_status_bar_text(w.id as u64, nPart.max(1) as i64)
        {
            return (1, txt);
        }
        st.last_error = 1;
        (1, String::new())
    });
    unsafe { write_utf16(szStatusText, nBufSize, &out) };
    ok
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_StatusbarGetTextByHandle(
    hWnd: Hwnd,
    nPart: i32,
    szStatusText: Lpwstr,
    nBufSize: i32,
) -> i32 {
    let (ok, out) = with_state(|st| {
        st.last_error = 0;
        if let Ok(txt) = st.desktop.window_status_bar_text(hWnd as u64, nPart.max(1) as i64) {
            return (1, txt);
        }
        st.last_error = 1;
        (0, String::new())
    });
    unsafe { write_utf16(szStatusText, nBufSize, &out) };
    ok
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_ToolTip(szTip: Lpcwstr, nX: i32, nY: i32) {
    let txt = unsafe { read_utf16(szTip) };
    with_state(|st| {
        let (x, y) = if nX == AU3_INTDEFAULT || nY == AU3_INTDEFAULT {
            st.desktop.mouse_position().unwrap_or((0, 0))
        } else {
            (nX as i64, nY as i64)
        };
        let _ = st.desktop.tooltip_show(&txt, x, y);
    });
}

// ============================================================================
// Windows (47 exports)
// ============================================================================

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinActivate(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            let _ = st.desktop.activate_window(&w);
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinActivateByHandle(hWnd: Hwnd) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) {
            let _ = st.desktop.activate_window(&w);
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinActive(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        let mode = st.title_match();
        if matches!(st.desktop.window_active(&title, mode), Ok(WindowAnswer::Active)) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinActiveByHandle(hWnd: Hwnd) -> i32 {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.window_active(&q, TitleMatch::Exact), Ok(WindowAnswer::Active)) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinClose(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) && st.desktop.set_window_state(&w, "close").is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinCloseByHandle(hWnd: Hwnd) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) && st.desktop.set_window_state(&w, "close").is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinExists(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        let mode = st.title_match();
        if matches!(
            st.desktop.window_exists(&title, mode),
            Ok(WindowAnswer::Active | WindowAnswer::NotActive)
        ) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinExistsByHandle(hWnd: Hwnd) -> i32 {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        if matches!(
            st.desktop.window_exists(&q, TitleMatch::Exact),
            Ok(WindowAnswer::Active | WindowAnswer::NotActive)
        ) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetCaretPos(lpPoint: *mut Point) -> i32 {
    // Official AutoItX3_x64.dll returns 0 (last_error = 0) when no active caret exists.
    with_state(|st| st.last_error = 0);
    if !lpPoint.is_null() {
        unsafe { *lpPoint = Point::default() };
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct GuiThreadInfo {
            cb_size: u32,
            flags: u32,
            hwnd_active: *mut core::ffi::c_void,
            hwnd_focus: *mut core::ffi::c_void,
            hwnd_capture: *mut core::ffi::c_void,
            hwnd_menu_owner: *mut core::ffi::c_void,
            hwnd_move_size: *mut core::ffi::c_void,
            hwnd_caret: *mut core::ffi::c_void,
            rc_caret: Rect,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetGUIThreadInfo(id_thread: u32, lpgui: *mut GuiThreadInfo) -> i32;
            fn ClientToScreen(hwnd: *mut core::ffi::c_void, lp_point: *mut Point) -> i32;
        }
        let mut info = GuiThreadInfo {
            cb_size: core::mem::size_of::<GuiThreadInfo>() as u32,
            flags: 0,
            hwnd_active: core::ptr::null_mut(),
            hwnd_focus: core::ptr::null_mut(),
            hwnd_capture: core::ptr::null_mut(),
            hwnd_menu_owner: core::ptr::null_mut(),
            hwnd_move_size: core::ptr::null_mut(),
            hwnd_caret: core::ptr::null_mut(),
            rc_caret: Rect::default(),
        };
        let ok = unsafe { GetGUIThreadInfo(0, &mut info) };
        if ok != 0 && !info.hwnd_caret.is_null() {
            let mut pt = Point {
                x: info.rc_caret.left,
                y: info.rc_caret.top,
            };
            let _ = unsafe { ClientToScreen(info.hwnd_caret, &mut pt) };
            if !lpPoint.is_null() {
                unsafe { *lpPoint = pt };
            }
            return 1;
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetClassList(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szRetText: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            let id = format!("{}", w.id);
            if let Ok(Some(s)) = st.desktop.window_controls(&id, false) {
                return s;
            }
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetClassListByHandle(hWnd: Hwnd, szRetText: Lpwstr, nBufSize: i32) {
    let id = format!("{}", hWnd as usize);
    let out = with_state(|st| {
        st.last_error = 0;
        match st.desktop.window_controls(&id, false) {
            Ok(Some(s)) => s,
            _ => {
                st.last_error = 1;
                String::new()
            }
        }
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetClientSize(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    lpRect: *mut Rect,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        let mode = st.title_match();
        if let Ok(Some(g)) = st.desktop.window_geometry(&title, mode) {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: 0,
                        top: 0,
                        right: g.width as i32,
                        bottom: g.height as i32,
                    };
                }
            }
            1
        } else {
            if !lpRect.is_null() {
                unsafe { *lpRect = Rect::default() };
            }
            st.last_error = 1;
            1
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetClientSizeByHandle(hWnd: Hwnd, lpRect: *mut Rect) -> i32 {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        if let Ok(Some(g)) = st.desktop.window_geometry(&q, TitleMatch::Exact) {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: 0,
                        top: 0,
                        right: g.width as i32,
                        bottom: g.height as i32,
                    };
                }
            }
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetHandle(szTitle: Lpcwstr, _szText: Lpcwstr) -> Hwnd {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            w.id as usize as Hwnd
        } else {
            st.last_error = 1;
            core::ptr::null_mut()
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetHandleAsText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szRetText: Lpwstr,
    nBufSize: i32,
) {
    let h = unsafe { AU3_WinGetHandle(szTitle, _szText) };
    let out = if usize::BITS == 64 {
        format!("0x{:016X}", h as usize)
    } else {
        format!("0x{:08X}", h as usize)
    };
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetPos(szTitle: Lpcwstr, _szText: Lpcwstr, lpRect: *mut Rect) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        let mode = st.title_match();
        if let Ok(Some(g)) = st.desktop.window_geometry(&title, mode) {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: g.x as i32,
                        top: g.y as i32,
                        right: (g.x + g.width) as i32,
                        bottom: (g.y + g.height) as i32,
                    };
                }
            }
            1
        } else {
            if !lpRect.is_null() {
                unsafe { *lpRect = Rect::default() };
            }
            st.last_error = 1;
            1
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetPosByHandle(hWnd: Hwnd, lpRect: *mut Rect) -> i32 {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        if let Ok(Some(g)) = st.desktop.window_geometry(&q, TitleMatch::Exact) {
            if !lpRect.is_null() {
                unsafe {
                    *lpRect = Rect {
                        left: g.x as i32,
                        top: g.y as i32,
                        right: (g.x + g.width) as i32,
                        bottom: (g.y + g.height) as i32,
                    };
                }
            }
            1
        } else {
            st.last_error = 1;
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetProcess(szTitle: Lpcwstr, _szText: Lpcwstr) -> Dword {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        st.desktop.window_pid(&title).ok().flatten().map_or(u32::MAX, |p| p as Dword)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetProcessByHandle(hWnd: Hwnd) -> Dword {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        st.desktop.window_pid(&q).ok().flatten().map_or(u32::MAX, |p| p as Dword)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetState(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        let mode = st.title_match();
        match st.desktop.window_exists(&title, mode) {
            Ok(WindowAnswer::Active) => 1 | 2 | 4 | 8,
            Ok(WindowAnswer::NotActive) => 1 | 2 | 4,
            _ => {
                st.last_error = 1;
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetStateByHandle(hWnd: Hwnd) -> i32 {
    let q = hwnd_query(hWnd);
    with_state(|st| {
        st.last_error = 0;
        match st.desktop.window_exists(&q, TitleMatch::Exact) {
            Ok(WindowAnswer::Active) => 1 | 2 | 4 | 8,
            Ok(WindowAnswer::NotActive) => 1 | 2 | 4,
            _ => {
                st.last_error = 1;
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetText(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szRetText: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            let id = format!("{}", w.id);
            return st.desktop.window_text(&id).ok().flatten().unwrap_or_default();
        }
        st.last_error = 1;
        String::new()
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetTextByHandle(hWnd: Hwnd, szRetText: Lpwstr, nBufSize: i32) {
    let id = format!("{}", hWnd as usize);
    let out = with_state(|st| {
        st.last_error = 0;
        st.desktop.window_text(&id).ok().flatten().unwrap_or_default()
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetTitle(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szRetText: Lpwstr,
    nBufSize: i32,
) {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            w.title
        } else {
            st.last_error = 1;
            String::new()
        }
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinGetTitleByHandle(hWnd: Hwnd, szRetText: Lpwstr, nBufSize: i32) {
    let out = with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) {
            w.title
        } else {
            st.last_error = 1;
            String::new()
        }
    });
    unsafe { write_utf16(szRetText, nBufSize, &out) };
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinKill(szTitle: Lpcwstr, _szText: Lpcwstr) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) && st.desktop.set_window_state(&w, "kill").is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinKillByHandle(hWnd: Hwnd) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) && st.desktop.set_window_state(&w, "kill").is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "system" fn AU3_WinMenuSelectItem(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szItem1: Lpcwstr,
    szItem2: Lpcwstr,
    szItem3: Lpcwstr,
    szItem4: Lpcwstr,
    szItem5: Lpcwstr,
    szItem6: Lpcwstr,
    szItem7: Lpcwstr,
    szItem8: Lpcwstr,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let items: Vec<String> = [szItem1, szItem2, szItem3, szItem4, szItem5, szItem6, szItem7, szItem8]
        .into_iter()
        .map(|p| unsafe { read_utf16(p) })
        .filter(|s| !s.is_empty())
        .collect();
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && st.desktop.window_menu_select(w.id as u64, &items).is_ok()
        {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "system" fn AU3_WinMenuSelectItemByHandle(
    hWnd: Hwnd,
    szItem1: Lpcwstr,
    szItem2: Lpcwstr,
    szItem3: Lpcwstr,
    szItem4: Lpcwstr,
    szItem5: Lpcwstr,
    szItem6: Lpcwstr,
    szItem7: Lpcwstr,
    szItem8: Lpcwstr,
) -> i32 {
    let items: Vec<String> = [szItem1, szItem2, szItem3, szItem4, szItem5, szItem6, szItem7, szItem8]
        .into_iter()
        .map(|p| unsafe { read_utf16(p) })
        .filter(|s| !s.is_empty())
        .collect();
    with_state(|st| {
        st.last_error = 0;
        if st.desktop.window_menu_select(hWnd as u64, &items).is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinMinimizeAll() {
    with_state(|st| {
        let _ = st.desktop.minimize_all_windows(false);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinMinimizeAllUndo() {
    with_state(|st| {
        let _ = st.desktop.minimize_all_windows(true);
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinMove(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    nX: i32,
    nY: i32,
    nWidth: i32,
    nHeight: i32,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) {
            let _ = st
                .desktop
                .move_window(&w, nX as i64, nY as i64, nWidth as i64, nHeight as i64);
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinMoveByHandle(
    hWnd: Hwnd,
    nX: i32,
    nY: i32,
    nWidth: i32,
    nHeight: i32,
) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) {
            let _ = st
                .desktop
                .move_window(&w, nX as i64, nY as i64, nWidth as i64, nHeight as i64);
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetOnTop(szTitle: Lpcwstr, _szText: Lpcwstr, nFlag: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && st.desktop.set_always_on_top(&w, nFlag != 0).is_ok()
        {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetOnTopByHandle(hWnd: Hwnd, nFlag: i32) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd)
            && st.desktop.set_always_on_top(&w, nFlag != 0).is_ok()
        {
            1
        } else {
            0
        }
    })
}

fn map_sw_flag(flags: i32) -> &'static str {
    match flags {
        0 => "hide",
        2 | 6 | 7 => "minimize",
        3 => "maximize",
        9 => "restore",
        _ => "show",
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetState(szTitle: Lpcwstr, _szText: Lpcwstr, nFlags: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let state = map_sw_flag(nFlags);
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) && st.desktop.set_window_state(&w, state).is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetStateByHandle(hWnd: Hwnd, nFlags: i32) -> i32 {
    let state = map_sw_flag(nFlags);
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd) && st.desktop.set_window_state(&w, state).is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetTitle(
    szTitle: Lpcwstr,
    _szText: Lpcwstr,
    szNewTitle: Lpcwstr,
) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let new_title = unsafe { read_utf16(szNewTitle) };
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title) && st.desktop.set_window_title(&w, &new_title).is_ok() {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetTitleByHandle(hWnd: Hwnd, szNewTitle: Lpcwstr) -> i32 {
    let new_title = unsafe { read_utf16(szNewTitle) };
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd)
            && st.desktop.set_window_title(&w, &new_title).is_ok()
        {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetTrans(szTitle: Lpcwstr, _szText: Lpcwstr, nTrans: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.find_window(&title)
            && st.desktop.set_window_alpha(&w, nTrans as i64).is_ok()
        {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinSetTransByHandle(hWnd: Hwnd, nTrans: i32) -> i32 {
    with_state(|st| {
        st.last_error = 0;
        if let Some(w) = st.window_by_hwnd(hWnd)
            && st.desktop.set_window_alpha(&w, nTrans as i64).is_ok()
        {
            1
        } else {
            0
        }
    })
}

fn win_wait_impl(query: &str, mode: TitleMatch, what: WaitFor, timeout_sec: i32) -> i32 {
    let ms = if timeout_sec > 0 {
        (timeout_sec as u64).saturating_mul(1000)
    } else {
        500
    };
    with_state(|st| {
        st.last_error = 0;
        if matches!(st.desktop.window_wait(query, mode, what, ms, &[]), Ok(Some(_))) {
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWait(szTitle: Lpcwstr, _szText: Lpcwstr, nTimeout: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let mode = with_state(|st| st.title_match());
    win_wait_impl(&title, mode, WaitFor::Present, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitByHandle(hWnd: Hwnd, nTimeout: i32) -> i32 {
    win_wait_impl(&hwnd_query(hWnd), TitleMatch::Exact, WaitFor::Present, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitActive(szTitle: Lpcwstr, _szText: Lpcwstr, nTimeout: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let mode = with_state(|st| st.title_match());
    win_wait_impl(&title, mode, WaitFor::Active, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitActiveByHandle(hWnd: Hwnd, nTimeout: i32) -> i32 {
    win_wait_impl(&hwnd_query(hWnd), TitleMatch::Exact, WaitFor::Active, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitClose(szTitle: Lpcwstr, _szText: Lpcwstr, nTimeout: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let mode = with_state(|st| st.title_match());
    win_wait_impl(&title, mode, WaitFor::Close, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitCloseByHandle(hWnd: Hwnd, nTimeout: i32) -> i32 {
    win_wait_impl(&hwnd_query(hWnd), TitleMatch::Exact, WaitFor::Close, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitNotActive(szTitle: Lpcwstr, _szText: Lpcwstr, nTimeout: i32) -> i32 {
    let title = title_query(&unsafe { read_utf16(szTitle) });
    let mode = with_state(|st| st.title_match());
    win_wait_impl(&title, mode, WaitFor::NotActive, nTimeout)
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn AU3_WinWaitNotActiveByHandle(hWnd: Hwnd, nTimeout: i32) -> i32 {
    win_wait_impl(&hwnd_query(hWnd), TitleMatch::Exact, WaitFor::NotActive, nTimeout)
}

/// All 117 `AU3_*` C ABI symbol names exported by this crate (matching `AutoItX3_DLL.h`).
pub const EXPORTED_AU3_SYMBOLS: &[&str] = &[
    "AU3_Init",
    "AU3_error",
    "AU3_AutoItSetOption",
    "AU3_Opt",
    "AU3_ClipGet",
    "AU3_ClipPut",
    "AU3_ControlClick",
    "AU3_ControlClickByHandle",
    "AU3_ControlCommand",
    "AU3_ControlCommandByHandle",
    "AU3_ControlListView",
    "AU3_ControlListViewByHandle",
    "AU3_ControlDisable",
    "AU3_ControlDisableByHandle",
    "AU3_ControlEnable",
    "AU3_ControlEnableByHandle",
    "AU3_ControlFocus",
    "AU3_ControlFocusByHandle",
    "AU3_ControlGetFocus",
    "AU3_ControlGetFocusByHandle",
    "AU3_ControlGetHandle",
    "AU3_ControlGetHandleAsText",
    "AU3_ControlGetPos",
    "AU3_ControlGetPosByHandle",
    "AU3_ControlGetText",
    "AU3_ControlGetTextByHandle",
    "AU3_ControlHide",
    "AU3_ControlHideByHandle",
    "AU3_ControlMove",
    "AU3_ControlMoveByHandle",
    "AU3_ControlSend",
    "AU3_ControlSendByHandle",
    "AU3_ControlSetText",
    "AU3_ControlSetTextByHandle",
    "AU3_ControlShow",
    "AU3_ControlShowByHandle",
    "AU3_ControlTreeView",
    "AU3_ControlTreeViewByHandle",
    "AU3_DriveMapAdd",
    "AU3_DriveMapDel",
    "AU3_DriveMapGet",
    "AU3_IsAdmin",
    "AU3_MouseClick",
    "AU3_MouseClickDrag",
    "AU3_MouseDown",
    "AU3_MouseGetCursor",
    "AU3_MouseGetPos",
    "AU3_MouseMove",
    "AU3_MouseUp",
    "AU3_MouseWheel",
    "AU3_PixelChecksum",
    "AU3_PixelGetColor",
    "AU3_PixelSearch",
    "AU3_ProcessClose",
    "AU3_ProcessExists",
    "AU3_ProcessSetPriority",
    "AU3_ProcessWait",
    "AU3_ProcessWaitClose",
    "AU3_Run",
    "AU3_RunWait",
    "AU3_RunAs",
    "AU3_RunAsWait",
    "AU3_Send",
    "AU3_Shutdown",
    "AU3_Sleep",
    "AU3_StatusbarGetText",
    "AU3_StatusbarGetTextByHandle",
    "AU3_ToolTip",
    "AU3_WinActivate",
    "AU3_WinActivateByHandle",
    "AU3_WinActive",
    "AU3_WinActiveByHandle",
    "AU3_WinClose",
    "AU3_WinCloseByHandle",
    "AU3_WinExists",
    "AU3_WinExistsByHandle",
    "AU3_WinGetCaretPos",
    "AU3_WinGetClassList",
    "AU3_WinGetClassListByHandle",
    "AU3_WinGetClientSize",
    "AU3_WinGetClientSizeByHandle",
    "AU3_WinGetHandle",
    "AU3_WinGetHandleAsText",
    "AU3_WinGetPos",
    "AU3_WinGetPosByHandle",
    "AU3_WinGetProcess",
    "AU3_WinGetProcessByHandle",
    "AU3_WinGetState",
    "AU3_WinGetStateByHandle",
    "AU3_WinGetText",
    "AU3_WinGetTextByHandle",
    "AU3_WinGetTitle",
    "AU3_WinGetTitleByHandle",
    "AU3_WinKill",
    "AU3_WinKillByHandle",
    "AU3_WinMenuSelectItem",
    "AU3_WinMenuSelectItemByHandle",
    "AU3_WinMinimizeAll",
    "AU3_WinMinimizeAllUndo",
    "AU3_WinMove",
    "AU3_WinMoveByHandle",
    "AU3_WinSetOnTop",
    "AU3_WinSetOnTopByHandle",
    "AU3_WinSetState",
    "AU3_WinSetStateByHandle",
    "AU3_WinSetTitle",
    "AU3_WinSetTitleByHandle",
    "AU3_WinSetTrans",
    "AU3_WinSetTransByHandle",
    "AU3_WinWait",
    "AU3_WinWaitByHandle",
    "AU3_WinWaitActive",
    "AU3_WinWaitActiveByHandle",
    "AU3_WinWaitClose",
    "AU3_WinWaitCloseByHandle",
    "AU3_WinWaitNotActive",
    "AU3_WinWaitNotActiveByHandle",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(core::iter::once(0)).collect()
    }

    #[test]
    fn all_117_autoitx_exports_are_declared_and_unique() {
        assert_eq!(EXPORTED_AU3_SYMBOLS.len(), 117);
        let uniq: std::collections::BTreeSet<&str> =
            EXPORTED_AU3_SYMBOLS.iter().copied().collect();
        assert_eq!(uniq.len(), 117);
    }

    #[test]
    fn opt_init_error_and_utf16_truncation_match_autoitx_contract() {
        unsafe {
            AU3_Init();
            assert_eq!(AU3_error(), 0);
            let opt = wide("WinTitleMatchMode");
            let prev = AU3_Opt(opt.as_ptr(), 2);
            assert_eq!(prev, 1);
            assert_eq!(AU3_error(), 0);
            let prev2 = AU3_AutoItSetOption(opt.as_ptr(), 3);
            assert_eq!(prev2, 2);

            let bad = wide("NoSuchAutoItXOption");
            assert_eq!(AU3_Opt(bad.as_ptr(), 1), 0);
            assert_eq!(AU3_error(), 1);

            // AutoItX3_DLL.h contract: nBufSize=10 writes 9 UTF-16 chars + NUL in 10th.
            let mut buf = [0xFFFFu16; 12];
            write_utf16(buf.as_mut_ptr(), 10, "0123456789ABCDEF");
            assert_eq!(buf[9], 0);
            assert_eq!(buf[10], 0xFFFF);
            assert_eq!(read_utf16(buf.as_ptr()), "012345678");

            AU3_Init();
            assert_eq!(AU3_error(), 0);
        }
    }

    #[test]
    fn sleep_and_null_pointer_safety() {
        unsafe {
            AU3_Sleep(1);
            let mut pt = Point { x: 9, y: 9 };
            // Measured against official AutoItX3_x64.dll (3.3.18.0): returns 0 when no
            // active caret exists (and 1 with screen coordinates when a caret is focused).
            let caret_res = AU3_WinGetCaretPos(&mut pt);
            #[cfg(windows)]
            assert!(caret_res == 0 || caret_res == 1);
            #[cfg(not(windows))]
            {
                assert_eq!(caret_res, 0);
                assert_eq!(pt, Point { x: 0, y: 0 });
            }
            // Measured against official AutoItX3_x64.dll (3.3.18.0): NULL title reads as ""
            // and returns 1 when any desktop window exists (Windows) or 0 on an empty desktop.
            let null_res = AU3_WinExists(core::ptr::null(), core::ptr::null());
            assert!(null_res == 0 || null_res == 1);
            let missing = wide("__ahk_nonexistent_au3_probe_window__");
            assert_eq!(AU3_WinExists(missing.as_ptr(), core::ptr::null()), 0);
        }
    }
}
