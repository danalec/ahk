//! The controls of the windows of the machine.
//!
//! A control of a window is a window of its own: the machine finds it
//! with `FindWindowExW`, and it talks with it with the messages of the
//! windows -- `WM_GETTEXT` and `WM_SETTEXT` for the text, `BM_CLICK`
//! for the click, and the answers of the machine for the flags.
//!
//! The name of a control is the name of the v2: "Edit1" is the class
//! "Edit" and the first one of them, and "Edit1.the text" is the class
//! "Edit" with that text.

use ahk::desktop::{ControlAnswer, ControlEdit, ControlFlag};

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, FindWindowExW, GetClassNameW, GetParent, IsChild, IsWindow, IsWindowVisible,
    SendMessageW, WM_GETTEXT, WM_SETTEXT, WS_CHILD,
};

use super::sys::Wide;

/// The class of a control, the text of it and the number of it.
///
/// The name of the v2 is "ClassNN", "ClassNN.Text" or "ClassNN.NN":
/// the letters are the class of the control, the number is how many of
/// them are in the window, and the text is what is written in it.
fn the_parts_of_a_control(control: &str) -> (String, Option<String>, usize) {
    let control = control.trim();
    // The text of the control comes after the last dot, and the number
    // of it is the number that ends the name.
    if let Some((before, text)) = control.rsplit_once('.') {
        if let Ok(number) = text.parse::<usize>() {
            return (the_class_of(before), None, number.max(1));
        }
        return (the_class_of(before), Some(text.to_string()), 1);
    }
    let digits = control.len() - control.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 {
        let number: usize = control[control.len() - digits..].parse().unwrap_or(1);
        return (
            the_class_of(&control[..control.len() - digits]),
            None,
            number.max(1),
        );
    }
    (the_class_of(control), None, 1)
}

/// The class of a control, the way the machine spells it.
///
/// The name of the v2 has the number of the control at its end, and
/// the class is the name without it.
fn the_class_of(name: &str) -> String {
    let name = name.trim();
    let class = name.trim_end_matches(|c: char| c.is_ascii_digit());
    if class.is_empty() {
        name.to_string()
    } else {
        class.to_string()
    }
}

/// The children of a window, in the order of the machine.
fn the_children_of(window: HWND) -> Vec<HWND> {
    let mut found = Vec::new();
    let mut child = unsafe {
        FindWindowExW(
            window,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    while !child.is_null() {
        found.push(child);
        child = unsafe { FindWindowExW(window, child, std::ptr::null(), std::ptr::null()) };
    }
    found
}

/// The control of a window, when the window has it.
///
/// The search is the one of the v2: the children of the window and the
/// children of them, in the order of the machine, and the control is
/// the n-th of the class that is wanted.
///
/// A control whose name is empty is the window itself when the window is a
/// child of another one, and the topmost child of it otherwise: the v1
/// (source `window.cpp:874-878` of v1.1.37.02, `ControlExist`):
/// "In v1.0.43.06, the parent window itself is returned if it's a child
/// rather than its top child because it seems more useful and intuitive.
/// This change allows ahk_id %ControlHwnd% to always operate directly on the
/// specified control's HWND rather than some sub-child."
fn the_control_by_hwnd(window: HWND, raw: usize) -> Option<HWND> {
    if raw == 0 {
        return None;
    }
    let handle = raw as HWND;
    let is_valid = unsafe { IsWindow(handle) != 0 && (handle == window || IsChild(window, handle) != 0) };
    is_valid.then_some(handle)
}

pub fn the_control_of(window: HWND, control: &str) -> Option<HWND> {
    if control.trim().is_empty() {
        return the_control_of_an_empty_name(window);
    }
    if let Ok(raw) = control.trim().parse::<usize>()
        && let Some(handle) = the_control_by_hwnd(window, raw)
    {
        return Some(handle);
    }
    let (class, text, number) = the_parts_of_a_control(control);
    let mut seen = 0usize;
    for child in the_children_of(window) {
        if let Some(found) = the_control_among(&[child], &class, text.as_deref(), &mut seen, number)
        {
            return Some(found);
        }
        let children = the_children_of(child);
        if let Some(found) =
            the_control_among(&children, &class, text.as_deref(), &mut seen, number)
        {
            return Some(found);
        }
    }
    None
}

/// The control of an empty name: the window itself when the window is
/// a child of another one, and the topmost child of it otherwise.
///
/// The handle of the window goes through this private function on purpose:
/// the public functions of this file hand the handle of the machine to the
/// machine, and the clippy of the project asks for the `unsafe` in the ones
/// that do it.
fn the_control_of_an_empty_name(window: HWND) -> Option<HWND> {
    let is_child = unsafe { super::styles::the_style_of(window, false) }
        .map(|style| style & WS_CHILD as i64 != 0)
        .unwrap_or(false);
    if is_child {
        return Some(window);
    }
    // The topmost child of the window: the `FindWindowExW` of the
    // machine starts the search at the top of the Z order.
    let top = unsafe {
        FindWindowExW(
            window,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if top.is_null() {
        return None;
    }
    Some(top)
}

/// The control among the ones that are given, when it is there.
///
/// The number counts the controls of the class: the n-th of them is the
/// one that is wanted.
fn the_control_among(
    controls: &[HWND],
    class: &str,
    text: Option<&str>,
    seen: &mut usize,
    number: usize,
) -> Option<HWND> {
    for control in controls {
        let name = the_class_name_of(*control);
        if !name.eq_ignore_ascii_case(class) {
            continue;
        }
        *seen += 1;
        if *seen != number {
            continue;
        }
        match text {
            Some(wanted) => {
                if the_text_of(*control) == wanted {
                    return Some(*control);
                }
            }
            None => return Some(*control),
        }
    }
    None
}

/// The class of a window, the way the machine spells it.
fn the_class_name_of(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    let read = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if read <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..read as usize])
}

/// The text of a window.
///
/// The message of the text takes the buffer of it: the control copies
/// the text in it and answers how many letters it copied. The buffer is
/// of four thousand letters, and the text that is longer than that is
/// cut.
fn the_text_of(window: HWND) -> String {
    let mut buffer = vec![0u16; 4096];
    let read = unsafe {
        SendMessageW(
            window,
            WM_GETTEXT,
            buffer.len() as usize,
            buffer.as_mut_ptr() as LPARAM,
        )
    };
    if read <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..read as usize])
}

/// The text of a control of a window.
pub fn control_text(window: HWND, control: &str) -> ControlAnswer {
    match the_control_of(window, control) {
        Some(found) => ControlAnswer::Found(the_text_of(found)),
        None => ControlAnswer::NoSuchControl,
    }
}

/// Whether a control of a window is visible.
pub fn control_visible(window: HWND, control: &str) -> ControlFlag {
    match the_control_of(window, control) {
        Some(found) => {
            if unsafe { IsWindowVisible(found) } != 0 {
                ControlFlag::Yes
            } else {
                ControlFlag::No
            }
        }
        None => ControlFlag::NoSuchControl,
    }
}

/// Whether a control of a window is enabled.
pub fn control_enabled(window: HWND, control: &str) -> ControlFlag {
    match the_control_of(window, control) {
        Some(found) => {
            if unsafe { IsWindowEnabled(found) } != 0 {
                ControlFlag::Yes
            } else {
                ControlFlag::No
            }
        }
        None => ControlFlag::NoSuchControl,
    }
}

/// The text of a control of a window is written.
pub fn control_set_text(window: HWND, control: &str, text: &str) -> ControlEdit {
    let Some(found) = the_control_of(window, control) else {
        return ControlEdit::NoSuchControl;
    };
    let wide = Wide::of(text);
    unsafe {
        SendMessageW(found, WM_SETTEXT, 0, wide.as_ptr() as LPARAM);
    }
    ControlEdit::Done
}

/// A control of a window is clicked.
///
/// The click is the message of the machine: `BM_CLICK` is the button
/// that clicks itself, and the mouse of the session is the one of the
/// machine.
pub fn control_click(window: HWND, control: &str) -> ControlEdit {
    let Some(found) = the_control_of(window, control) else {
        return ControlEdit::NoSuchControl;
    };
    unsafe {
        SendMessageW(found, BM_CLICK, 0, 0);
    }
    ControlEdit::Done
}

/// A control of a window has the focus.
pub fn control_focus(window: HWND, control: &str) -> ControlEdit {
    let Some(found) = the_control_of(window, control) else {
        return ControlEdit::NoSuchControl;
    };
    unsafe {
        SetFocus(found);
    }
    ControlEdit::Done
}

/// The text is written in a control of a window, key by key.
///
/// The machine sends the characters to the control with `WM_CHAR`, and
/// the control of the window answers what it does with them.
pub fn control_send_text(window: HWND, control: &str, text: &str) -> ControlEdit {
    let Some(found) = the_control_of(window, control) else {
        return ControlEdit::NoSuchControl;
    };
    for letter in text.encode_utf16() {
        unsafe {
            SendMessageW(found, 0x0102, letter as usize, 1);
        }
    }
    ControlEdit::Done
}

/// The style of a control of a window, or its extended style.
///
/// A control is a window of its own, and its style is read the same way
/// as the one of a window: the number of bits of Windows.
pub fn control_style(window: HWND, control: &str, extended: bool) -> Result<i64, String> {
    let Some(found) = the_control_of(window, control) else {
        return Err(format!("the window has no control named {control:?}."));
    };
    unsafe { super::styles::the_style_of(found, extended) }
}

/// The style of a control of a window is written.
///
/// The `style` is the new **absolute** style: the runtime has already
/// computed the `+`, the `-` and the `^` over the style that was there.
///
/// The `SetWindowPos` is the one of the top-level windows, and the v2
/// does not call it for a control (source `lib/win.cpp:1826-1834` of
/// v2.0.33): the drawing again of the control is the `InvalidateRect`.
pub fn control_set_style(
    window: HWND,
    control: &str,
    style: i64,
    extended: bool,
) -> Result<(), String> {
    let Some(found) = the_control_of(window, control) else {
        return Err(format!("the window has no control named {control:?}."));
    };
    unsafe { super::styles::the_style_is_written(found, style, extended, false) }
}

/// The handles of the controls of a window, in the order of the machine.
///
/// `WinGetControlsHwnd` of a window of another program answers the handle
/// of every control of it: the children the machine enumerates.
pub fn control_hwnds(window: HWND) -> Vec<i64> {
    the_children_of(window)
        .into_iter()
        .map(|child| child as isize as i64)
        .collect()
}

/// The class and number that name a control, given its handle.
///
/// `ControlGetClassNN` of a handle answers the class of the control and
/// the place of it among the controls of the same class of its parent:
/// the first button is "Button1", the second "Button2".
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_classnn(control: HWND) -> String {
    let class = the_class_name_of(control);
    let parent = unsafe { GetParent(control) };
    let mut number = 0usize;
    if !parent.is_null() {
        for sibling in the_children_of(parent) {
            if the_class_name_of(sibling).eq_ignore_ascii_case(&class) {
                number += 1;
            }
            if sibling == control {
                break;
            }
        }
    }
    if number == 0 {
        number = 1;
    }
    format!("{class}{number}")
}

/// The style of a control given its handle, or its extended style.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_style_by_hwnd(control: HWND, extended: bool) -> Result<i64, String> {
    unsafe { super::styles::the_style_of(control, extended) }
}

/// Write the style of a control given its handle.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_set_style_by_hwnd(
    control: HWND,
    style: i64,
    extended: bool,
) -> Result<(), String> {
    unsafe { super::styles::the_style_is_written(control, style, extended, false) }
}

/// Resolve `control` (empty -> `window`, numeric HWND, or ClassNN/text) to a Win32 HWND.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn resolve_control_hwnd(window: HWND, control: &str) -> Option<u64> {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    let trimmed = control.trim();
    if trimmed.is_empty() {
        return Some(window as usize as u64);
    }
    let parsed = if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<usize>().ok()
    };
    if let Some(num) = parsed
        && num != 0
        && unsafe { IsWindow(num as HWND) } != 0
    {
        return Some(num as u64);
    }
    the_control_of(window, trimmed).map(|h| h as usize as u64)
}

/// Window-relative position and size `(x, y, width, height)` of `control` inside `window`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn window_control_pos(window: HWND, control: HWND) -> Result<(i64, i64, i64, i64), String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindow};
    unsafe {
        if IsWindow(window) == 0 || IsWindow(control) == 0 {
            return Err("the control or window handle is not valid.".to_string());
        }
        let mut wr: RECT = std::mem::zeroed();
        let mut cr: RECT = std::mem::zeroed();
        if GetWindowRect(window, &mut wr) == 0 || GetWindowRect(control, &mut cr) == 0 {
            return Err("failed to read control rectangle.".to_string());
        }
        Ok((
            (cr.left - wr.left) as i64,
            (cr.top - wr.top) as i64,
            (cr.right - cr.left) as i64,
            (cr.bottom - cr.top) as i64,
        ))
    }
}

/// Focused control ClassNN inside `window`, if any.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn window_focused_control(window: HWND) -> Result<Option<String>, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, IsChild, IsWindow,
    };
    unsafe {
        if IsWindow(window) == 0 {
            return Err("the target window does not exist.".to_string());
        }
        let tid = GetWindowThreadProcessId(window, std::ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut info) == 0 || info.hwndFocus.is_null() {
            return Ok(None);
        }
        if info.hwndFocus == window || IsChild(window, info.hwndFocus) != 0 {
            Ok(Some(control_classnn(info.hwndFocus)))
        } else {
            Ok(None)
        }
    }
}

/// Execute a v1 `Control` sub-command directly on a control HWND.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_command_hwnd(hwnd: HWND, sub_command: &str, value: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{LPARAM, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BM_SETCHECK, CB_ADDSTRING, CB_DELETESTRING, CB_SETCURSEL, CB_SHOWDROPDOWN, IsWindow,
        LB_ADDSTRING, LB_SETCURSEL, SW_HIDE, SW_SHOWNA, ShowWindow,
    };
    const LB_DELETESTRING: u32 = 0x0182;
    const CB_SELECTSTRING: u32 = 0x014D;
    const LB_SELECTSTRING: u32 = 0x018C;
    const EM_REPLACESEL: u32 = 0x00C2;
    const TCM_GETITEMCOUNT: u32 = 0x1304;
    const TCM_GETCURSEL: u32 = 0x130B;
    const TCM_SETCURSEL: u32 = 0x130C;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err("target control does not exist.".to_string());
        }
        let cls = the_class_name_of(hwnd);
        let is_lb = cls.eq_ignore_ascii_case("ListBox");
        let is_tab = cls.eq_ignore_ascii_case("SysTabControl32");
        match sub_command {
            "enable" => {
                EnableWindow(hwnd, 1);
            }
            "disable" => {
                EnableWindow(hwnd, 0);
            }
            "show" => {
                ShowWindow(hwnd, SW_SHOWNA);
            }
            "hide" => {
                ShowWindow(hwnd, SW_HIDE);
            }
            "check" => {
                SendMessageW(hwnd, BM_SETCHECK, 1, 0);
            }
            "uncheck" => {
                SendMessageW(hwnd, BM_SETCHECK, 0, 0);
            }
            "add" => {
                let wide = Wide::of(value);
                let msg = if is_lb { LB_ADDSTRING } else { CB_ADDSTRING };
                let res = SendMessageW(hwnd, msg, 0, wide.as_ptr() as LPARAM);
                if res < 0 {
                    return Err("failed to add item.".to_string());
                }
            }
            "delete" => {
                let idx = value
                    .trim()
                    .parse::<isize>()
                    .map_err(|_| "invalid item index.".to_string())?
                    - 1;
                if idx < 0 {
                    return Err("invalid item index.".to_string());
                }
                let msg = if is_lb { LB_DELETESTRING } else { CB_DELETESTRING };
                let res = SendMessageW(hwnd, msg, idx as WPARAM, 0);
                if res < 0 {
                    return Err("failed to delete item.".to_string());
                }
            }
            "choose" => {
                let idx = value
                    .trim()
                    .parse::<isize>()
                    .map_err(|_| "invalid item index.".to_string())?
                    - 1;
                if idx < 0 {
                    return Err("invalid item index.".to_string());
                }
                let msg = if is_tab {
                    TCM_SETCURSEL
                } else if is_lb {
                    LB_SETCURSEL
                } else {
                    CB_SETCURSEL
                };
                let res = SendMessageW(hwnd, msg, idx as WPARAM, 0);
                if res < 0 {
                    return Err("failed to choose item.".to_string());
                }
            }
            "choosestring" => {
                let wide = Wide::of(value);
                let msg = if is_lb { LB_SELECTSTRING } else { CB_SELECTSTRING };
                let res = SendMessageW(hwnd, msg, -1isize as WPARAM, wide.as_ptr() as LPARAM);
                if res < 0 {
                    return Err("item text not found.".to_string());
                }
            }
            "editpaste" => {
                let wide = Wide::of(value);
                SendMessageW(hwnd, EM_REPLACESEL, 1, wide.as_ptr() as LPARAM);
            }
            "tableft" | "tabright" => {
                let step = value.trim().parse::<isize>().unwrap_or(1).max(1);
                let cur = SendMessageW(hwnd, TCM_GETCURSEL, 0, 0).max(0) as isize;
                let total = SendMessageW(hwnd, TCM_GETITEMCOUNT, 0, 0) as isize;
                if total <= 0 {
                    return Err("tab control has no tabs.".to_string());
                }
                let next = if sub_command == "tableft" {
                    (cur - step).clamp(0, total - 1)
                } else {
                    (cur + step).clamp(0, total - 1)
                };
                SendMessageW(hwnd, TCM_SETCURSEL, next as WPARAM, 0);
            }
            "showdropdown" => {
                SendMessageW(hwnd, CB_SHOWDROPDOWN, 1, 0);
            }
            "hidedropdown" => {
                SendMessageW(hwnd, CB_SHOWDROPDOWN, 0, 0);
            }
            "style" | "exstyle" => {
                let extended = sub_command == "exstyle";
                let Some(change) = ahk::window_style::the_style_change_of_a_text(value.trim()) else {
                    return Err("Parameter #2 invalid.".to_string());
                };
                let current = control_style_by_hwnd(hwnd, extended)? as u32;
                let wanted = change.the_style_of(current) as i64;
                control_set_style_by_hwnd(hwnd, wanted, extended)?;
            }
            _ => return Err(format!("unknown Control sub-command: {sub_command}")),
        }
    }
    Ok(())
}

/// Move and/or resize a control HWND relative to its parent window.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_move_hwnd(
    window: HWND,
    control: HWND,
    x: Option<i64>,
    y: Option<i64>,
    w: Option<i64>,
    h: Option<i64>,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindow, MoveWindow};
    unsafe {
        if IsWindow(control) == 0 {
            return Err("target control does not exist.".to_string());
        }
        let mut cr: RECT = std::mem::zeroed();
        if GetWindowRect(control, &mut cr) == 0 {
            return Err("failed to read control position.".to_string());
        }
        let parent = {
            let p = GetParent(control);
            if p.is_null() { window } else { p }
        };
        let mut pt = POINT {
            x: cr.left,
            y: cr.top,
        };
        ScreenToClient(parent, &mut pt);
        let nx = x.unwrap_or(pt.x as i64) as i32;
        let ny = y.unwrap_or(pt.y as i64) as i32;
        let nw = w.unwrap_or((cr.right - cr.left) as i64) as i32;
        let nh = h.unwrap_or((cr.bottom - cr.top) as i64) as i32;
        if MoveWindow(control, nx, ny, nw, nh, 1) == 0 {
            return Err("failed to move control.".to_string());
        }
    }
    Ok(())
}

/// Click coordinates `(x, y)` (client/window coordinates) inside `window`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_click_pos(
    window: HWND,
    x: i64,
    y: i64,
    button: &str,
    count: u32,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ChildWindowFromPointEx, CWP_ALL, IsWindow, PostMessageW,
    };
    const MK_LBUTTON: usize = 0x0001;
    const MK_RBUTTON: usize = 0x0002;
    const MK_MBUTTON: usize = 0x0010;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_RBUTTONDOWN: u32 = 0x0204;
    const WM_RBUTTONUP: u32 = 0x0205;
    const WM_MBUTTONDOWN: u32 = 0x0207;
    const WM_MBUTTONUP: u32 = 0x0208;
    unsafe {
        if IsWindow(window) == 0 {
            return Err("target window does not exist.".to_string());
        }
        let mut pt = POINT {
            x: x as i32,
            y: y as i32,
        };
        let child = ChildWindowFromPointEx(window, pt, CWP_ALL);
        let target = if child.is_null() { window } else { child };
        if target != window {
            ClientToScreen(window, &mut pt);
            ScreenToClient(target, &mut pt);
        }
        let lparam = ((pt.y as u16 as usize) << 16) | (pt.x as u16 as usize);
        let (down_msg, up_msg, wparam) = match button.trim().to_ascii_lowercase().as_str() {
            "right" | "r" => (WM_RBUTTONDOWN, WM_RBUTTONUP, MK_RBUTTON),
            "middle" | "m" => (WM_MBUTTONDOWN, WM_MBUTTONUP, MK_MBUTTON),
            _ => (WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON),
        };
        for _ in 0..count.max(1) {
            PostMessageW(target, down_msg, wparam, lparam as LPARAM);
            PostMessageW(target, up_msg, 0, lparam as LPARAM);
        }
    }
    Ok(())
}

/// Send literal text directly to a control HWND via `WM_CHAR`.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_send_text_hwnd(control: HWND, text: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    unsafe {
        if IsWindow(control) == 0 {
            return Err("target control does not exist.".to_string());
        }
        for letter in text.encode_utf16() {
            SendMessageW(control, 0x0102, letter as usize, 1);
        }
    }
    Ok(())
}

/// Post key down/up messages for virtual key `vk` directly to a control HWND.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_post_key_hwnd(control: HWND, vk: u16, down: bool, up: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_CHAR: u32 = 0x0102;
    const VK_BACK: u16 = 0x08;
    unsafe {
        if IsWindow(control) == 0 {
            return Err("target control does not exist.".to_string());
        }
        if down {
            SendMessageW(control, WM_KEYDOWN, vk as usize, 1);
            if vk == VK_BACK {
                SendMessageW(control, WM_CHAR, 0x08, 1);
            }
        }
        if up {
            SendMessageW(control, WM_KEYUP, vk as usize, 0xC000_0001usize as LPARAM);
        }
    }
    Ok(())
}

/// Read the check state (`0` or `1`) of a Win32 button/checkbox HWND.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_checked_hwnd(hwnd: HWND) -> Result<i64, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{BM_GETCHECK, IsWindow};
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err("target control does not exist.".to_string());
        }
        let state = SendMessageW(hwnd, BM_GETCHECK, 0, 0);
        Ok(if state == 1 { 1 } else { 0 })
    }
}

/// Read the 1-based selected index and item text of a ComboBox, ListBox, or Tab HWND.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_choice_hwnd(hwnd: HWND) -> Result<(i64, String), String> {
    use windows_sys::Win32::Foundation::{LPARAM, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CB_GETCURSEL, CB_GETLBTEXT, CB_GETLBTEXTLEN, IsWindow, LB_GETCURSEL,
    };
    const LB_GETTEXT: u32 = 0x0189;
    const LB_GETTEXTLEN: u32 = 0x018A;
    const TCM_GETCURSEL: u32 = 0x130B;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err("target control does not exist.".to_string());
        }
        let cls = the_class_name_of(hwnd);
        if cls.eq_ignore_ascii_case("SysTabControl32") {
            let sel = SendMessageW(hwnd, TCM_GETCURSEL, 0, 0);
            if sel < 0 {
                return Ok((0, String::new()));
            }
            return Ok((sel as i64 + 1, String::new()));
        }
        let (get_sel, get_len, get_text) = if cls.eq_ignore_ascii_case("ListBox") {
            (LB_GETCURSEL, LB_GETTEXTLEN, LB_GETTEXT)
        } else {
            (CB_GETCURSEL, CB_GETLBTEXTLEN, CB_GETLBTEXT)
        };
        let sel = SendMessageW(hwnd, get_sel, 0, 0);
        if sel < 0 {
            return Ok((0, String::new()));
        }
        let len = SendMessageW(hwnd, get_len, sel as WPARAM, 0);
        if len <= 0 {
            return Ok((sel as i64 + 1, String::new()));
        }
        let mut buf = vec![0u16; len as usize + 1];
        let read = SendMessageW(hwnd, get_text, sel as WPARAM, buf.as_mut_ptr() as LPARAM);
        let text = if read > 0 {
            String::from_utf16_lossy(&buf[..read as usize])
        } else {
            String::new()
        };
        Ok((sel as i64 + 1, text))
    }
}

/// Find an exact item string inside a ComboBox or ListBox HWND (1-based index or 0 if not found).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control_find_string_hwnd(hwnd: HWND, needle: &str) -> Result<i64, String> {
    use windows_sys::Win32::Foundation::{LPARAM, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;
    const CB_FINDSTRINGEXACT: u32 = 0x0158;
    const LB_FINDSTRINGEXACT: u32 = 0x01A2;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err("target control does not exist.".to_string());
        }
        let msg = if the_class_name_of(hwnd).eq_ignore_ascii_case("ListBox") {
            LB_FINDSTRINGEXACT
        } else {
            CB_FINDSTRINGEXACT
        };
        let wide = Wide::of(needle);
        let res = SendMessageW(hwnd, msg, -1isize as WPARAM, wide.as_ptr() as LPARAM);
        Ok(if res < 0 { 0 } else { res as i64 + 1 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::HINSTANCE;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindowVisible, RegisterClassExW,
        SW_SHOW, SW_SHOWNA, ShowWindow, WNDCLASSEXW, WS_CHILD, WS_EX_TOOLWINDOW,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    /// The window of the test, with a button in it.
    ///
    /// The window is made by the machine and the button is a control of
    /// it: the test reads the text of the button and writes another one.
    ///
    /// The window is **visible** -- the flags of a control are the flags
    /// of a visible control -- and it is never on the desktop of the user:
    /// the thread of the test goes to the desktop of the tests before the
    /// window is made, and the thread that cannot be moved makes the window
    /// out of the screen.
    fn a_window_with_a_button() -> (HWND, HWND) {
        unsafe {
            let module: HINSTANCE = GetModuleHandleW(std::ptr::null());
            let class = Wide::of("ahk-rs-test-window");
            let window_class = WNDCLASSEXW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: module,
                lpszClassName: class.as_ptr(),
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                ..std::mem::zeroed()
            };
            RegisterClassExW(&window_class);
            let on_the_desktop_of_the_tests =
                crate::windows::desktop::windowless::the_thread_is_on_the_desktop_of_the_tests();
            let (exstyle, x, y) = if on_the_desktop_of_the_tests {
                (0, 0, 0)
            } else {
                (WS_EX_TOOLWINDOW, -32_000, -32_000)
            };
            let title = Wide::of("the window of the test");
            let class = Wide::of("ahk-rs-test-window");
            let window = CreateWindowExW(
                exstyle,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                320,
                240,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            let button_class = Wide::of("BUTTON");
            let button_text = Wide::of("the text of the button");
            let button = CreateWindowExW(
                0,
                button_class.as_ptr(),
                button_text.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                10,
                10,
                120,
                30,
                window,
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            ShowWindow(
                window,
                if on_the_desktop_of_the_tests {
                    SW_SHOW
                } else {
                    SW_SHOWNA
                },
            );
            (window, button)
        }
    }

    /// The window of the test is not on the desktop of the user.
    ///
    /// The window is visible for the machine -- the button of it answers
    /// that it is visible -- and it is not on the desktop of the user: it
    /// is not one of the windows of the interactive desktop, and it never
    /// has the focus of it.
    #[test]
    fn the_window_of_the_test_is_not_on_the_desktop_of_the_user() {
        use crate::windows::desktop::windowless;
        let watcher = windowless::the_watcher_of_the_user("ahk-rs-test-window");
        let (window, button) = a_window_with_a_button();
        assert_ne!(
            unsafe { IsWindowVisible(window) },
            0,
            "the window of the test is visible"
        );
        assert_ne!(
            unsafe { IsWindowVisible(button) },
            0,
            "the button of the test is visible"
        );
        assert_eq!(control_visible(window, "Button1"), ControlFlag::Yes);
        assert!(
            windowless::the_windows_of_the_desktop_of_the_thread().contains(&window),
            "the window of the test is on the desktop of the tests"
        );
        let on_the_desktop_of_the_tests = windowless::the_thread_is_on_the_desktop_of_the_tests();
        if on_the_desktop_of_the_tests {
            assert!(
                !windowless::the_windows_of_the_interactive_desktop().contains(&window),
                "the window of the test is not one of the windows of the interactive desktop"
            );
        } else {
            assert!(
                windowless::the_rect_is_out_of_the_screen(window),
                "the window of the test is out of the screen"
            );
            assert!(
                windowless::the_rect_is_out_of_the_screen(button),
                "the button of the test is out of the screen"
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
        assert!(
            !watcher.the_window_was_the_foreground(window),
            "the window of the test never has the focus of the desktop of the user"
        );
        if on_the_desktop_of_the_tests {
            assert!(
                !watcher.the_window_was_on_the_desktop_of_the_user(window),
                "the window of the test was never on the desktop of the user"
            );
        }
        watcher.stop();
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn the_text_of_a_control_is_the_text_of_it() {
        let (window, button) = a_window_with_a_button();
        let found = the_control_of(window, "Button1").expect("the button is there");
        assert_eq!(found, button);
        assert_eq!(the_text_of(button), "the text of the button");
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn the_text_of_a_control_is_written_and_read_back() {
        let (window, button) = a_window_with_a_button();
        let written = control_set_text(window, "Button1", "another text");
        assert_eq!(written, ControlEdit::Done);
        assert_eq!(the_text_of(button), "another text");
        let read = control_text(window, "Button1");
        assert_eq!(read, ControlAnswer::Found("another text".to_string()));
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn a_control_that_is_not_there_is_not_there() {
        let (window, _button) = a_window_with_a_button();
        assert_eq!(control_text(window, "Edit1"), ControlAnswer::NoSuchControl);
        assert_eq!(control_visible(window, "Edit1"), ControlFlag::NoSuchControl);
        assert_eq!(control_enabled(window, "Edit1"), ControlFlag::NoSuchControl);
        assert_eq!(control_click(window, "Edit1"), ControlEdit::NoSuchControl);
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn the_flags_of_a_control_are_the_flags_of_it() {
        let (window, button) = a_window_with_a_button();
        assert_eq!(control_visible(window, "Button1"), ControlFlag::Yes);
        assert_eq!(control_enabled(window, "Button1"), ControlFlag::Yes);
        let _ = button;
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn the_name_of_a_control_is_the_class_and_the_number_of_it() {
        assert_eq!(
            the_parts_of_a_control("Edit1"),
            ("Edit".to_string(), None, 1)
        );
        assert_eq!(
            the_parts_of_a_control("Edit12"),
            ("Edit".to_string(), None, 12)
        );
        assert_eq!(
            the_parts_of_a_control("Edit1.the text"),
            ("Edit".to_string(), Some("the text".to_string()), 1)
        );
        assert_eq!(
            the_parts_of_a_control("Button"),
            ("Button".to_string(), None, 1)
        );
    }
}
