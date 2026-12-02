//! The window spy: the window under the pointer, and the keys that are down.
//!
//! `ahk --spy` prints what the pointer is over and what the keyboard is
//! doing, until it is stopped. It is the window spy of the AHK_X11, in the
//! tree: the pieces are the place of the pointer, the window at that
//! place, and the keys that are down.

use ahk::desktop::Desktop;

use std::time::Duration;

/// The spy of the windows.
///
/// The answer is one line per turn: the place of the pointer, the title
/// and the class of the window that is there, and the keys that are down.
pub fn spy() -> std::process::ExitCode {
    #[cfg(windows)]
    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    #[cfg(not(windows))]
    let mut desktop = ahk_box::LabDesktop::new();
    let mut last = String::new();
    loop {
        let line = the_line(&mut desktop);
        if line != last {
            println!("{line}");
            last = line;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The line of the turn: the pointer, the window under it, and the keys.
fn the_line(desktop: &mut dyn Desktop) -> String {
    let (x, y) = match desktop.mouse_position() {
        Ok(place) => place,
        Err(reason) => return format!("the pointer: {reason}"),
    };
    let window = match desktop.the_window_at(x, y) {
        Ok(Some(id)) => desktop
            .window_by_id(id)
            .map(|window| format!("{} [{}]", window.title, window.class))
            .unwrap_or_else(|| format!("the window {id}")),
        Ok(None) => "no window".to_string(),
        Err(reason) => format!("the window: {reason}"),
    };
    let keys = match desktop.keys_down() {
        Ok(keys) => keys.join("+"),
        Err(reason) => format!("the keys: {reason}"),
    };
    format!("{x},{y} {window} | {keys}")
}
