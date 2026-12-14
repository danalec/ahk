// SPDX-License-Identifier: Apache-2.0
//! The window of the messages of the thread of the script.
//!
//! The reference keeps a main window on the thread of the script, and a
//! modal dialog announces itself to it before it pumps: `WM_COMMNOTIFY`
//! with `AHK_DIALOG` (1027) in wParam (`POST_AHK_DIALOG` of
//! `source/window.h`, `source/window.cpp:1012`). The modal loop of the
//! machine pumps the messages of every window of the thread, so the
//! announcement arrives while the box waits, and the handler `OnMessage`
//! registered for 0x44 runs inside the wait -- the way a script themes
//! the box dark: it enumerates the windows of the thread and subclasses
//! the dialog while the box pumps.
//!
//! This window is that window: hidden, on the thread that asks for it,
//! and its procedure runs the handler of the message synchronously, on
//! the runtime the thread keeps while the modal call goes on. A message
//! with no handler goes to the procedure of the machine.
//!
//! The announcement carries the time the box waits for the person in its
//! `lParam`, in milliseconds, the way `POST_AHK_DIALOG` of the reference
//! does. The procedure arms the timer of the box then: the callback of the
//! timer closes the dialog by itself (`SetTimer` of `source/script2.cpp:4927`
//! and `MsgBoxTimeout` of `source/application.cpp:2065`), and the caller
//! reads the flag that says the box closed because its time ran out.

use std::cell::Cell;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindow, KillTimer,
    PostMessageW, SetTimer, WM_COMMNOTIFY,
};

use super::dyn_api;

thread_local! {
    /// The window of this thread: each thread that shows a modal dialog
    /// has its own, because the modal loop only pumps the windows of its
    /// own thread.
    static THE_WINDOW: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    /// The dialog whose timer this thread armed.
    ///
    /// The callback of a timer that outlived its dialog must not say that
    /// the box of another dialog timed out, so the flag below is written
    /// only for this window -- the way the reference compares
    /// `g->DialogHWND` with the window of the callback.
    static THE_DIALOG_OF_THE_TIMER: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    /// Whether the box of this thread closed because its time ran out.
    static THE_BOX_TIMED_OUT: Cell<bool> = const { Cell::new(false) };
}

/// `AHK_DIALOG` of the reference: `WM_USER + 3` (`source/hook.h`).
const AHK_DIALOG: WPARAM = 0x0400 + 3;

/// `AHK_TIMEOUT` of the reference: the result of a dialog that closed by
/// itself (`source/defines.h:342`).
const AHK_TIMEOUT: isize = -2;

/// The number of the timer of a box: a timer belongs to its window, and one
/// box is one window.
const THE_TIMER_OF_THE_BOX: usize = 1;

/// The procedure of the window: the handler of the message runs now,
/// while the modal dialog pumps, and its number is the answer of the
/// procedure. The runtime is the one the thread keeps for the modal call.
unsafe extern "system" fn the_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The dialog that announces itself with a time to wait gets its timer
    // before the handlers run: a handler that answers the message must not
    // leave the box waiting for a person.
    if message == WM_COMMNOTIFY && wparam == AHK_DIALOG && lparam > 0 {
        the_timer_of_the_box_is_armed(lparam as u32);
    }
    if let Some(answer) = ahk::callback::the_message_runs(
        message as i64,
        wparam as i64,
        lparam as i64,
        window as isize as i64,
    ) {
        return answer as LRESULT;
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Arm the timer of the box that is up: the time is in milliseconds, and a
/// dialog that is not there gets no timer.
fn the_timer_of_the_box_is_armed(milliseconds: u32) {
    let Some(dialog) = the_top_dialog_of_the_thread() else {
        return;
    };
    THE_DIALOG_OF_THE_TIMER.with(|cell| cell.set(dialog));
    unsafe {
        SetTimer(
            dialog,
            THE_TIMER_OF_THE_BOX,
            milliseconds,
            Some(the_timeout_of_the_box),
        );
    }
}

/// The callback of the timer of the box: the time is up, and the box closes.
unsafe extern "system" fn the_timeout_of_the_box(
    window: HWND,
    _message: u32,
    id_event: usize,
    _time: u32,
) {
    unsafe {
        // The window may be gone already -- the person closed the box --
        // and a dialog that is not there is not one that timed out.
        if IsWindow(window) != 0 {
            dyn_api::end_dialog(window, AHK_TIMEOUT);
        }
        KillTimer(window, id_event);
    }
    // The reference says that a box with only an OK button does not always
    // give the result of `EndDialog` back, so the flag is what the caller
    // reads (`g->MsgBoxTimedOut` of `source/application.cpp:2091`).
    let armed = THE_DIALOG_OF_THE_TIMER.with(|cell| cell.get());
    if armed == window {
        THE_BOX_TIMED_OUT.with(|cell| cell.set(true));
    }
}

/// The dialog of this thread that is up.
///
/// A message box of the machine is a window of the class `#32770` of the
/// thread that shows it, and the reference takes the first one that the
/// enumeration gives (`FindOurTopDialog` of `source/window.cpp:1164`). The
/// thread is the one of the timer: `SetTimer` arms a timer of a window for
/// the thread that owns it, and the modal loop of the box pumps that thread.
fn the_top_dialog_of_the_thread() -> Option<HWND> {
    let mut found: HWND = std::ptr::null_mut();
    unsafe {
        let _ = EnumWindows(
            Some(the_callback_of_the_dialogs),
            &mut found as *mut HWND as LPARAM,
        );
    }
    if found.is_null() {
        None
    } else {
        Some(found)
    }
}

/// The callback of the enumeration: the first dialog of this thread ends it.
unsafe extern "system" fn the_callback_of_the_dialogs(window: HWND, found: LPARAM) -> BOOL {
    unsafe {
        // The call answers the thread of the window and writes the process
        // of it into the place that is given: the thread is the one that a
        // timer of the window needs.
        let mut process = 0u32;
        let thread = GetWindowThreadProcessId(window, &mut process);
        let mine = GetCurrentThreadId();
        if thread != mine {
            return 1;
        }
        let mut name = [0u16; 32];
        let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32);
        if length <= 0 {
            return 1;
        }
        let name = String::from_utf16_lossy(&name[..length as usize]);
        if name != "#32770" {
            return 1;
        }
        *(found as *mut HWND) = window;
        0
    }
}

/// Announce a modal dialog to the thread, the way `POST_AHK_DIALOG` does.
///
/// The window is made once per thread and stays hidden; the message is
/// posted, and the modal loop of the machine dispatches it while the
/// dialog waits. A thread that cannot make the window still shows the
/// dialog: the announcement is the way of the handlers, not of the box.
pub fn the_dialog_is_announced() {
    the_box_is_announced(0);
}

/// Announce a modal dialog that waits `milliseconds` for the person: the
/// procedure of the window arms the timer of the box when the message
/// arrives, and the box closes by itself when the time runs out.
pub fn the_box_is_announced(milliseconds: u32) {
    // The box that is announced is a new one: what the box before it left
    // behind says nothing of this one.
    THE_BOX_TIMED_OUT.with(|cell| cell.set(false));
    THE_DIALOG_OF_THE_TIMER.with(|cell| cell.set(std::ptr::null_mut()));
    let window = THE_WINDOW.with(|cell| {
        let held = cell.get();
        if !held.is_null() {
            return Ok(held);
        }
        let window =
            crate::windows::toplevel::a_window_of_the_script("ahk-rs-messages", the_procedure)?;
        cell.set(window);
        Ok::<HWND, String>(window)
    });
    let Ok(window) = window else { return };
    let _ = unsafe {
        PostMessageW(
            window,
            WM_COMMNOTIFY,
            AHK_DIALOG,
            milliseconds as LPARAM,
        )
    };
}

/// Whether the box of this thread closed because its time ran out.
pub fn the_box_timed_out() -> bool {
    THE_BOX_TIMED_OUT.with(|cell| cell.get())
}
