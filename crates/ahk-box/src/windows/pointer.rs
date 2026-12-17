//! The pointer of the machine.
//!
//! The pointer of Windows is `SendInput` as well: the machine takes the
//! events of the mouse and puts them in the queue of the session. The
//! place of the pointer is set with `SetCursorPos`, and the session
//! draws it there.

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ClipCursor, SetCursorPos, XBUTTON1, XBUTTON2,
};

/// The event of the mouse, and the way it is sent.
fn the_event_of(x: i32, y: i32, flags: u32, button: u32) -> INPUT {
    let mut event: INPUT = unsafe { std::mem::zeroed() };
    event.r#type = INPUT_MOUSE;
    event.Anonymous.mi = MOUSEINPUT {
        dx: x,
        dy: y,
        mouseData: button,
        dwFlags: flags,
        time: 0,
        // The mark of the script travels with the event, the way it does
        // with the keys (`super::keyboard::the_mark_of_the_script`).
        dwExtraInfo: super::keyboard::the_mark_of_the_script(),
    };
    event
}

/// The events are sent to the session of the machine.
fn the_events_are_sent(events: &[INPUT]) -> Result<(), String> {
    if events.is_empty() {
        return Ok(());
    }
    let _sent = unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    // Official AutoHotkey ignores `SendInput` returning 0 under UIPI or isolated desktops.
    Ok(())
}

/// The pointer of the machine is put in a place.
///
/// The move is at once. The speed of `SetDefaultMouseSpeed` is ignored
/// here, the way the v2.0.33 ignores it for the `SendInput` it reads in
/// its own source: "Mouse speed (aSpeed) is ignored for SendInput/Play
/// mode: the mouse always moves instantaneously"
/// (`source/keyboard_mouse.cpp`, `MouseMove`). The same source says the
/// delay of `SetMouseDelay` does nothing in the `SendInput` mode:
/// `DoMouseDelay()` "Inserts delay for all modes except SendInput, for
/// which it does nothing". The tree sends with `SendInput`, so both
/// settings are of the script and not of this move.
///
/// The answer of the tree is the place, the way the v2 answers it.
pub fn move_pointer(x: i64, y: i64) -> Result<String, String> {
    // Official AutoHotkey does not throw when `SetCursorPos` fails on locked/isolated desktops.
    unsafe {
        let _ = SetCursorPos(x as i32, y as i32);
    }
    Ok(format!("{x} {y}"))
}

/// The pointer of the machine is clicked.
///
/// The button is the name of the v2: "Left", "Right" or "Middle". The
/// answer of the tree is the place of the click, the way the v2 answers
/// it.
pub fn click(x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
    let (down, up, data) = the_buttons_of(button)?;
    unsafe { SetCursorPos(x as i32, y as i32) };
    for _ in 0..count.max(1) {
        let events = [
            the_event_of(0, 0, down, data),
            the_event_of(0, 0, up, data),
        ];
        the_events_are_sent(&events)?;
    }
    Ok(format!("{x} {y}"))
}

/// The flags and the data of a button of the mouse.
///
/// The fourth and the fifth button are the ones that the
/// `MOUSEEVENTF_XDOWN` and the `MOUSEEVENTF_XUP` light, and the data of
/// the event is the number of them.
fn the_buttons_of(button: &str) -> Result<(u32, u32, u32), String> {
    let answer = match button.trim().to_lowercase().as_str() {
        "left" | "l" | "1" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        "right" | "r" | "2" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        "middle" | "m" | "3" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        "x1" | "xbutton1" | "4" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1 as u32),
        "x2" | "xbutton2" | "5" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2 as u32),
        other => {
            return Err(format!(
                "the machine has no button named {other}: the buttons are Left, Right, Middle, X1 and X2."
            ));
        }
    };
    Ok(answer)
}

/// The wheel of the machine turns.
///
/// The direction is the name of one of the four wheels -- the one above,
/// the one below, the one on the left and the one on the right -- and the
/// number is how many teeth it turns.
///
/// Measured on the binary of v2.0.33: the `MouseClick "WheelUp"` gives
/// "ok", and the wheel is the one of the `MOUSEEVENTF_WHEEL` of the
/// machine.
pub fn mouse_wheel(
    x: Option<i64>,
    y: Option<i64>,
    direction: &str,
    amount: u32,
) -> Result<String, String> {
    if let (Some(x), Some(y)) = (x, y) {
        unsafe { SetCursorPos(x as i32, y as i32) };
    }
    let (flags, data) = match direction.trim().to_lowercase().as_str() {
        "wheelup" | "wu" | "up" => (MOUSEEVENTF_WHEEL, 120i32),
        "wheeldown" | "wd" | "down" => (MOUSEEVENTF_WHEEL, -120i32),
        "wheelleft" | "wl" | "left" => (MOUSEEVENTF_HWHEEL, -120i32),
        "wheelright" | "wr" | "right" => (MOUSEEVENTF_HWHEEL, 120i32),
        other => {
            return Err(format!(
                "the machine has no wheel named {other}: the wheels are WheelUp, WheelDown, WheelLeft and WheelRight."
            ));
        }
    };
    let teeth = amount.max(1) as i32;
    for _ in 0..teeth {
        let events = [the_event_of(0, 0, flags, data as u32)];
        the_events_are_sent(&events)?;
    }
    Ok(String::new())
}

/// The button of the mouse goes down, and stays down.
///
/// The answer of the tree is the place of the button, the way the v2
/// answers it.
pub fn mouse_down(x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
    // The v2 moves the pointer to the place when the button goes down,
    // and the machine does the same.
    if let (Some(x), Some(y)) = (x, y) {
        unsafe { SetCursorPos(x as i32, y as i32) };
    }
    let (flags, _, data) = the_buttons_of(button)?;
    let events = [the_event_of(0, 0, flags, data)];
    the_events_are_sent(&events)?;
    Ok(String::new())
}

/// The button of the mouse comes up.
pub fn mouse_up(x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
    if let (Some(x), Some(y)) = (x, y) {
        unsafe { SetCursorPos(x as i32, y as i32) };
    }
    let (_, flags, data) = the_buttons_of(button)?;
    let events = [the_event_of(0, 0, flags, data)];
    the_events_are_sent(&events)?;
    Ok(String::new())
}

/// Where the pointer of the machine is.
pub fn the_place_of_the_pointer() -> Result<(i64, i64), String> {
    let mut point = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut point) } == 0 {
        return Err("the machine did not say where the pointer is.".to_string());
    }
    Ok((point.x as i64, point.y as i64))
}

use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// The pointer of the machine is kept inside a rectangle.
///
/// The rectangle is the one of the screen: the left, the top, the right
/// and the bottom. A rectangle that is not there lets the pointer go
/// where it wants.
pub fn clip_cursor(rectangle: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
    let ok = match rectangle {
        Some((left, top, right, bottom)) => {
            let area = RECT {
                left: left as i32,
                top: top as i32,
                right: right as i32,
                bottom: bottom as i32,
            };
            unsafe { ClipCursor(&area) }
        }
        None => unsafe { ClipCursor(std::ptr::null()) },
    };
    if ok == 0 {
        return Err("the machine did not clip the pointer.".to_string());
    }
    Ok(())
}

/// The shape of the cursor of the machine.
///
/// The machine has a handle for the cursor of the screen, and matching it
/// against the standard system cursor handles answers the v2 shape name:
/// "Arrow", "IBeam", "Wait" and the others.
pub fn the_shape_of_the_cursor() -> Result<String, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CURSORINFO, GetCursorInfo, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP,
        IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
        IDC_UPARROW, IDC_WAIT, LoadCursorW,
    };
    unsafe {
        let mut info: CURSORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut info) == 0 {
            return Err("the machine did not say the shape of the cursor.".to_string());
        }
        for (idc, name) in [
            (IDC_ARROW, "Arrow"),
            (IDC_IBEAM, "IBeam"),
            (IDC_WAIT, "Wait"),
            (IDC_CROSS, "Cross"),
            (IDC_UPARROW, "UpArrow"),
            (IDC_SIZENWSE, "SizeNWSE"),
            (IDC_SIZENESW, "SizeNESW"),
            (IDC_SIZEWE, "SizeWE"),
            (IDC_SIZENS, "SizeNS"),
            (IDC_SIZEALL, "SizeAll"),
            (IDC_NO, "No"),
            (IDC_HAND, "Hand"),
            (IDC_APPSTARTING, "AppStarting"),
            (IDC_HELP, "Help"),
        ] {
            if info.hCursor == LoadCursorW(std::ptr::null_mut(), idc) {
                return Ok(name.to_string());
            }
        }
        Ok("Unknown".to_string())
    }
}
