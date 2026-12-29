//! Desktop capability traits for the runtime (no direct I/O in `ahk`).
//!
//! [`Desktop`] aggregates per-subsystem traits. Unsupported methods return an
//! error (`"this desktop cannot ..."`) rather than silently returning `false`.

pub mod criteria;

use crate::dll::{NativeArg, NativeCall, NativeFailure, NativeResult, NativeType};
use crate::runtime::Value;
use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

/// The answer to a question about a window.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowAnswer {
    /// The window is there and is the active one.
    Active,
    /// The window exists and is not the active one.
    NotActive,
    /// Window is absent (not an error — `WinExist`/`WinActive` return false).
    Absent,
    /// The desktop cannot tell; the reason says why.
    Unknown(String),
}

/// One key event delivered by a desktop keyboard/mouse input hook (`InputHook`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputHookEvent {
    /// Windows-compatible virtual key code (VK).
    pub vk: u16,
    /// Hardware scan code (SC).
    pub sc: u16,
    /// Canonical AutoHotkey key name (e.g. `"a"`, `"Enter"`, `"Escape"`, `"BackSpace"`).
    pub key_name: String,
    /// Translated character produced by this key press, if printable.
    pub ch: Option<char>,
    /// `true` for key-down, `false` for key-up.
    pub is_down: bool,
    /// Active modifier prefix string at the time of the event (e.g. `"<+"`, `"<^"`).
    pub modifiers: String,
}

/// One keyboard event delivered by `SendPlay` (or `Send` under `SendMode("Play")`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayStep {
    /// Type literal text characters.
    Text(String),
    /// Press and release one named key with optional modifiers.
    Key { name: String, modifiers: Vec<String> },
    /// Hold a named key down.
    Down(String),
    /// Release a named key.
    Up(String),
    /// Pause for a number of milliseconds inside the event sequence (AHK_H `SendPlay` `{N}`).
    Pause(u64),
}

/// The keyboard of the desktop.
pub trait Keyboard {
    /// Type text exactly, and say how it was typed.
    ///
    /// The characters are the characters themselves: this is the way
    /// `{Text}` and `SendText` write them.
    fn type_text(&mut self, text: &str) -> Result<String, String>;

    /// Type text using keyboard layout keys (shifting uppercase; unmapped chars emitted directly).
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.type_text(text)
    }

    /// Press one key, and say how it was pressed.
    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String>;

    /// Put a key down, and leave it down.
    fn key_down(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot hold a key down".to_string())
    }

    /// Let a key come up.
    fn key_up(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot hold a key down".to_string())
    }

    /// Whether a key is down right now.
    fn key_is_down(&mut self, _name: &str) -> Result<bool, String> {
        Err("this desktop cannot tell which keys are down".to_string())
    }

    /// The keys that are down right now.
    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        Err("this desktop cannot tell which keys are down".to_string())
    }

    /// Lock-light state (`CapsLock`, `NumLock`, `ScrollLock`); `None` if unknown.
    ///
    /// v2.0.19: `SetCapsLockState("On"/"Off")` reflects in `GetKeyState(..., "T")`.
    fn lock_light(&mut self, _name: &str) -> Result<Option<bool>, String> {
        Err("this desktop cannot tell the state of a lock light".to_string())
    }

    /// Joystick state text, or `""` when unattached.
    ///
    /// v2.0.33: unattached returns `""`; resting axis on DirectInput (`dinput8.dll`)
    /// returns percentage of range (e.g. `"49.999237048905165"` for `-32767..32768`).
    /// Currently unimplemented (returns `""`; `winmm.dll` returns error 165 here).
    fn joystick_state(&mut self, _joystick: &crate::keys::TheJoystick) -> Result<String, String> {
        Ok(String::new())
    }

    /// Set a lock light of the keyboard, and say whether it is on now.
    fn set_lock_light(&mut self, _name: &str, _on: bool) -> Result<bool, String> {
        Err("this desktop cannot set a lock light".to_string())
    }

    /// Whether a key is physically down right now (`GetKeyState(key, "P")` / `KeyWait`).
    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        self.key_is_down(name)
    }

    /// Turn a lock key on or off.
    ///
    /// The desktop that can read the state of a lock key but not change it
    /// says so, and the state of the key is not touched.
    fn set_lock(&mut self, _lock: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot change the state of the lock keys".to_string())
    }

    /// Set a lock key's `AlwaysOn` (`Some(true)`), `AlwaysOff` (`Some(false)`),
    /// or clear permanent enforcement (`None`).
    fn set_lock_always(&mut self, _lock: &str, _mode: Option<bool>) -> Result<(), String> {
        Ok(())
    }

    /// Toggle state (`"T"` mode in `GetKeyState`) for `CapsLock`/`NumLock`/`ScrollLock` (v2.0.19).
    fn lock_is_on(&mut self, _lock: &str) -> Result<bool, String> {
        Err("this desktop cannot read the state of the lock keys".to_string())
    }

    /// Active keyboard layout identifier (KLID on Windows, keymap name on Unix; `""` if none per KeySharp).
    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the keyboard layout".to_string())
    }

    /// Resolve `(vk, sc)` for a key in a specific `layout` (KeySharp `GetKeyInfo(KeyName, Layout)`).
    fn key_in_layout(&mut self, _vk: u32, _name: &str, _layout: &str) -> Result<(u32, u32), String> {
        Err("this desktop cannot resolve a key in a keyboard layout".to_string())
    }

    /// Whether this desktop carries a live `InputHook` keyboard/mouse hook.
    fn supports_input_hook(&mut self) -> bool {
        false
    }

    /// Install the desktop input hook for keyboard and/or mouse capture.
    fn input_hook_install(&mut self, _keyboard: bool, _mouse: bool) -> Result<(), String> {
        Err("this desktop has no keyboard hook".to_string())
    }

    /// Uninstall the desktop input hook.
    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Whether the keyboard hook and mouse hook are currently installed
    /// (`A_KeybdHookInstalled`, `A_MouseHookInstalled`).
    fn input_hook_installed(&mut self) -> (bool, bool) {
        (false, false)
    }

    /// Poll for queued input hook events, waiting up to `timeout_ms` milliseconds.
    fn input_hook_poll(&mut self, _timeout_ms: u64) -> Result<Vec<InputHookEvent>, String> {
        Ok(Vec::new())
    }

    /// Configure `InputHook` suppression rules (`VisibleText`, `VisibleNonText`,
    /// and comma-separated suppressed `KeyOpt` names). v2.0.33 captures matching keys.
    fn input_hook_capture(
        &mut self,
        _visible_text: bool,
        _visible_non_text: bool,
        _suppressed: &str,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Deliver keystrokes using `SendPlay` (`WH_JOURNALPLAYBACK` with automatic
    /// `SendInput` fallback on Windows; paced keyboard delivery on Unix),
    /// honoring `delay_ms` (`A_KeyDelayPlay`) and `duration_ms` (`A_KeyDurationPlay`).
    fn send_play(
        &mut self,
        steps: &[PlayStep],
        delay_ms: i64,
        duration_ms: i64,
    ) -> Result<String, String> {
        let _ = (delay_ms, duration_ms);
        let mut out = String::new();
        for step in steps {
            let said = match step {
                PlayStep::Text(t) => self.type_text(t)?,
                PlayStep::Key { name, modifiers } => self.press_key(name, modifiers)?,
                PlayStep::Down(name) => self.key_down(name)?,
                PlayStep::Up(name) => self.key_up(name)?,
                PlayStep::Pause(_) => String::new(),
            };
            out.push_str(&said);
        }
        Ok(out)
    }

    /// Enable or disable blocking of physical keyboard and mouse input (`BlockInput`).
    ///
    /// On Windows, calls `user32!BlockInput(BOOL)`. On Unix desktops where the
    /// compositor does not allow a client to lock out all input, `on = false`
    /// succeeds and `on = true` refuses with an explicit reason.
    fn block_input(&mut self, on: bool) -> Result<(), String> {
        if !on {
            return Ok(());
        }
        Err(
            "blocking the input of the whole machine is a privilege this compositor does not give a client"
                .to_string(),
        )
    }
}

/// The pointer of the desktop.
pub trait Pointer {
    /// The name of the shape of the cursor of the machine.
    ///
    /// Measured on the binary of v2.0.19: `A_Cursor` answers
    /// the name of the shape -- "IBeam" for the shape of a field of text.
    fn cursor_shape(&mut self) -> Result<String, String> {
        Err("this desktop cannot tell the shape of the cursor".to_string())
    }

    /// Click at a screen position.
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String>;

    /// Put a mouse button down, and leave it down.
    fn mouse_down(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _button: &str,
    ) -> Result<String, String> {
        Err("this desktop cannot hold a mouse button down".to_string())
    }

    /// Let a mouse button come up.
    fn mouse_up(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _button: &str,
    ) -> Result<String, String> {
        Err("this desktop cannot hold a mouse button down".to_string())
    }

    /// Scroll the mouse wheel (`WheelUp`/`WheelDown`/`WheelLeft`/`WheelRight`) by `amount` notches.
    fn mouse_wheel(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _direction: &str,
        _amount: u32,
    ) -> Result<String, String> {
        Err("this desktop cannot turn the wheel of the mouse".to_string())
    }

    /// Move pointer to screen coordinates (errors if unsupported rather than faking success).
    fn move_pointer(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this desktop cannot move the pointer".to_string())
    }

    /// Where the pointer is, in screen pixels.
    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        Err("this desktop cannot tell where the pointer is".to_string())
    }

    /// Pointer speed `0..=100` (v2 default `2`, not Win32 `1..=20`).
    fn set_mouse_speed(&mut self, _speed: i64) -> Result<String, String> {
        Err("this desktop cannot change the speed of the pointer".to_string())
    }

    /// The delay between two movements of the pointer, in milliseconds.
    fn set_mouse_delay(&mut self, _delay: i64) -> Result<String, String> {
        Err("this desktop cannot change the delay of the pointer".to_string())
    }

    /// Confine pointer to `(left, top, right, bottom)` (exclusive far edges), or `None` to release.
    fn clip_cursor(&mut self, _rect: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        Err("this desktop cannot confine the pointer".to_string())
    }
}

/// What the read of one pixel of the screen answered.
///
/// A colour is its three parts, red first. The sentinel is the all-ones
/// answer of a machine that refused to read the pixel: on Windows
/// `GetPixel` answers `CLR_INVALID` (`0xFFFFFFFF`) there. The official
/// does not ask whether the read failed: it formats the sentinel the way
/// it formats a colour. Measured on the isolated desktop of `ahk-mcp`:
/// the v1.1.37.02 prints `0xFFFFFFFF` in the default and `Alt` modes and
/// `0xFFFFFF` in the `RGB` mode, and the v2 family prints `0xFFFFFF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelRead {
    /// The colour of the pixel, red first.
    Colour(u8, u8, u8),
    /// The all-ones sentinel of a read that the machine refused.
    Sentinel,
}

impl PixelRead {
    /// The reading of a colour written the way the tree writes one, `#rrggbb`.
    pub fn of_the_colour(text: &str) -> Option<Self> {
        let trimmed = text.trim().trim_start_matches('#');
        if !trimmed.is_ascii() || trimmed.len() != 6 {
            return None;
        }
        let red = u8::from_str_radix(&trimmed[0..2], 16).ok()?;
        let green = u8::from_str_radix(&trimmed[2..4], 16).ok()?;
        let blue = u8::from_str_radix(&trimmed[4..6], 16).ok()?;
        Some(Self::Colour(red, green, blue))
    }
}

/// The screen of the desktop.
pub trait Screen {
    /// Capture a region of the screen into a file; return the path.
    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String>;

    /// The colour of one pixel, as `#rrggbb`.
    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String>;

    /// The read of one pixel, with the sentinel of a refused read kept
    /// apart from a colour.
    ///
    /// The desktop whose machine has a sentinel of its own -- the Windows
    /// desktop, with `CLR_INVALID` -- overrides this. The rest give the
    /// colour of `pixel`, and refuse as it refuses.
    fn the_pixel_read(&mut self, x: i64, y: i64) -> Result<PixelRead, String> {
        let colour = self.pixel(x, y)?;
        PixelRead::of_the_colour(&colour)
            .ok_or_else(|| alloc::format!("the machine gave no colour: {colour}"))
    }

    /// The colour of one pixel read out of a capture of the screen, the
    /// way the `Slow` mode of the official reads it.
    ///
    /// The desktop that reads a pixel out of a capture -- the Windows
    /// desktop, with the copy of a 1x1 rectangle -- overrides this. The
    /// rest read the pixel itself.
    fn the_pixel_of_a_capture(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.pixel(x, y)
    }

    /// `ClassNN` of each control in the script's window, one per line (e.g. `Static1`, `Edit1`, `Button1`).
    fn gui_controls(&mut self) -> Result<String, String> {
        Err("this desktop cannot list the controls of the window of the script".to_string())
    }

    /// The text of every control of the script's window, each followed by a line break.
    ///
    /// Measured on the binary of v2.0.19: `WinGetText` of a window with a
    /// label and an edit answers the two texts, one after the other, each with a break.
    fn gui_all_text(&mut self) -> Result<String, String> {
        Err("this desktop cannot read the text of the window of the script".to_string())
    }

    /// Get or set script window opacity (`0..=255`).
    ///
    /// v2.0.33 (`lib/win.cpp:1859`): non-layered windows return `None` (`""`).
    fn gui_opacity(&mut self, _setting: Option<i64>) -> Result<Option<i64>, String> {
        Err("this desktop cannot read the opacity of the window of the script".to_string())
    }

    /// Put a text into a control of the script at its cursor.
    ///
    /// Measured on the binary of v2.0.19: `EditPaste` takes the text
    /// **first** and the handle second, as the whole family does.
    fn gui_paste(&mut self, _number: u64, _text: &str) -> Result<(), String> {
        Err("this desktop cannot put a text into a control of the script".to_string())
    }

    /// Whether a check box of the script is ticked, and ticking it.
    ///
    /// Measured on the binary of v2.0.19: the `Value` of a check box
    /// is a **number**, nought or one, and its `Text` is its label.
    fn gui_checked(&mut self, _number: u64, _setting: Option<bool>) -> Result<i64, String> {
        Err("this desktop cannot read the tick of a check box of the script".to_string())
    }

    /// Output DPI for `A_ScreenDPI` (`96 * scale`, e.g. 120 at 125%, 144 at 150%, 192 at 200%).
    fn screen_dpi(&mut self) -> Result<i64, String> {
        Err("this desktop does not know the scale of the output".to_string())
    }

    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        Err("this desktop cannot tell how big the screen is".to_string())
    }

    /// Show a small window of text, and answer the number that names it. An empty
    /// text takes it away. Measured on the binary of v2.0.19:
    /// showing one answers an Integer and `ToolTip()` clears it.
    fn tooltip_show(&mut self, _text: &str, _x: i64, _y: i64) -> Result<i64, String> {
        Err("this desktop cannot show a tooltip".to_string())
    }

    /// Move and size the window of the script. Measured on the binary of v2.0.19
    ///: `WinMove` of the window the script made works and answers
    /// nothing. A Wayland compositor places windows itself, so the call is the
    /// one the toolkit offers and need not be honoured on the screen.
    fn window_move(&mut self, _x: i64, _y: i64, _width: i64, _height: i64) -> Result<(), String> {
        Err("this desktop cannot move the window of the script".to_string())
    }

    /// Monitors in desktop order (v2.0.19 `MonitorGetCount`/`MonitorGetName`).
    fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        Err("this desktop cannot list the monitors".to_string())
    }

    /// The first pixel of a colour inside a region, if there is one.
    fn pixel_search(
        &mut self,
        _x1: i64,
        _y1: i64,
        _x2: i64,
        _y2: i64,
        _colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        Err("this desktop cannot search the screen for a colour".to_string())
    }

    /// The work area of a monitor: left, top, right and bottom.
    ///
    /// The work area is the part of the monitor that the panels and the
    /// taskbars leave. `None` is a monitor that is not there.
    fn monitor_work_area(
        &mut self,
        _monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        Err("this desktop cannot say the work area of its monitors".to_string())
    }

    /// The place of the primary monitor, counted from one, among the
    /// monitors of the desktop.
    fn primary_monitor(&mut self) -> Result<usize, String> {
        Err("this desktop cannot say which monitor is the primary one".to_string())
    }

    /// A metric of the system (`SysGet` of a number that is not about the
    /// monitors): the window manager of the machine answers it, and a
    /// desktop that has no window manager of its own has none.
    fn system_metric(&mut self, _metric: i32) -> Option<i64> {
        None
    }
}

/// Coordinate origin for menus (`v1.1.37.02` `Menu.htm`: active window by default,
/// or screen via `CoordMode, Menu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheOriginOfTheMenu {
    /// The place of the screen: the origin is the place zero.
    Screen,
    /// The place of the window that is in front of the machine.
    Window,
    /// The place of the client area of the window that is in front.
    Client,
}

/// Title matching mode (v2.0.19: `1` starts with, `2` contains, `3` exact, `RegEx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleMatch {
    /// The title of the window starts with the text that is wanted.
    Starts,
    /// The title of the window has the text that is wanted in it.
    Contains,
    /// The title of the window is the text that is wanted.
    Exact,
    /// The text that is wanted is a pattern of a regular expression.
    Pattern,
}

impl TitleMatch {
    /// Case-sensitive title match unless prefixed with `i)` (v2 semantics); invalid patterns error.
    pub fn matches(self, title: &str, wanted: &str) -> Result<bool, String> {
        match self {
            TitleMatch::Starts => Ok(title.starts_with(wanted)),
            TitleMatch::Contains => Ok(title.contains(wanted)),
            TitleMatch::Exact => Ok(title == wanted),
            TitleMatch::Pattern => {
                // v2 spells the case-insensitive option of a title with an
                // `i)` at the front of it, and the engine of the tree spells
                // it with `(?i)`.
                let (pattern, ignore_case) = match wanted.strip_prefix("i)") {
                    Some(rest) => (rest, true),
                    None => (wanted, false),
                };
                let pattern = if ignore_case {
                    alloc::format!("(?i){pattern}")
                } else {
                    pattern.to_string()
                };
                let regex = crate::regex::Regex::new(&pattern)?;
                Ok(regex.find(title)?.is_some())
            }
        }
    }
}

/// The shape of the region of a window.
///
/// The `None` is the region of the window itself: the window takes the
/// shape that it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowRegionKind {
    /// The window has no region of its own.
    #[default]
    None,
    /// The region is a rectangle.
    Rectangle,
    /// The region is a rectangle with rounded corners.
    RoundedRectangle,
    /// The region is an ellipse.
    Ellipse,
    /// The region is a polygon.
    Polygon,
}

/// The region of a window: the shape that the window takes on the screen.
///
/// The region of the v1 is a text of points and of letters, and the
/// runtime reads that text and gives the shape to the machine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowRegion {
    /// The shape of the region.
    pub kind: WindowRegionKind,
    /// The points of the polygon, when the region is one.
    pub points: Vec<(i64, i64)>,
    /// The left of the shape.
    pub x: i64,
    /// The top of the shape.
    pub y: i64,
    /// The width of the shape.
    pub width: i64,
    /// The height of the shape.
    pub height: i64,
    /// The width of the corner of the rounded rectangle.
    pub radius_x: i64,
    /// The height of the corner of the rounded rectangle.
    pub radius_y: i64,
    /// Whether the polygon is filled by the winding rule, and not by the
    /// rule of the alternate areas.
    pub winding: bool,
}

/// Desktop window entry (`WinGetID`/`WinGetList` id, `WinGetClass` class).
///
/// Stored as text because Wayland compositor tokens are non-numeric (unlike Win32 HWND in v2.0.19).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowRef {
    /// The identifier the compositor gives the window, or the empty text when
    /// it did not give one.
    pub id: String,
    /// The class of the window: the application id of it on Wayland, and the
    /// class of the window on X11.
    pub class: String,
}

/// Where a window is and how big it is.
///
/// The x and the y are the upper-left corner of the window, and not its
/// center; the width and the height are of the window that the user sees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowGeometry {
    /// The left of the window.
    pub x: i64,
    /// The top of the window.
    pub y: i64,
    /// How wide the window is.
    pub width: i64,
    /// How tall the window is.
    pub height: i64,
}

/// What a command of the `WinWait` family waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitFor {
    /// A window that matches exists.
    Present,
    /// A window that matches exists and has the focus.
    Active,
    /// No window that matches has the focus.
    NotActive,
    /// No window that matches exists.
    Close,
}

/// Drive free space and capacity in MiB (v2.0.19 returns whole MB; mapped to the path's mount point on Linux).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriveSpace {
    /// The space that is free, in megabytes.
    pub free: i64,
    /// The capacity of the drive, in megabytes.
    pub capacity: i64,
    /// The filesystem of the drive, as the machine names it: "ext4", "zfs".
    pub filesystem: String,
    /// The kind of the drive, in the word of v2: "Fixed", "Network",
    /// "Removable", "CDROM", "RAMDisk" or "Unknown".
    pub kind: String,
}

/// A monitor: an output of the desktop, and the rectangle of it.
///
/// The rectangle is in the space of the desktop, which is the space the windows
/// are placed in. It is what `MonitorGet` answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Monitor {
    /// The name of the output, when the desktop gives one.
    pub name: String,
    /// The left of the monitor.
    pub left: i64,
    /// The top of the monitor.
    pub top: i64,
    /// The right of the monitor.
    pub right: i64,
    /// The bottom of the monitor.
    pub bottom: i64,
    /// The scale of the monitor: the dots per inch of it, 96 for the ordinary
    /// one, the same number `screen_dpi` answers for the screen.
    pub scale: i64,
}

/// Distinguishes `"Target window not found."` from `"Target control not found."` (v2.0.19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlAnswer {
    /// The control is there, and this is its text.
    Found(String),
    /// No window of the session has this title.
    NoSuchWindow,
    /// The window is there and the control is not in it.
    NoSuchControl,
}

/// Control flag query result (`1`/`0` integer per v2.0.19 `ControlGetVisible`/`ControlGetEnabled`, or window/control error).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlFlag {
    /// The control is there and the flag is set.
    Yes,
    /// The control is there and the flag is not set.
    No,
    NoSuchWindow,
    NoSuchControl,
}

/// Control write result (returns `""` on success per v2.0.19 `ControlSetText`, or window/control error).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEdit {
    /// The text was written.
    Done,
    NoSuchWindow,
    NoSuchControl,
}

/// Read-only window queries (split from [`WindowsChange`] for hosts without write privileges).
pub trait WindowsRead {
    /// Whether the matching window is active, using script `mode`.
    fn window_active(&mut self, _title: &str, _mode: TitleMatch) -> Result<WindowAnswer, String> {
        Err("this desktop cannot tell which window is active".to_string())
    }
    /// Whether a matching window exists, using script `mode`.
    fn window_exists(&mut self, _title: &str, _mode: TitleMatch) -> Result<WindowAnswer, String> {
        Err("this desktop cannot list the windows".to_string())
    }
    /// The active foreground window only, without enumerating the rest of the desktop.
    fn active_window(&mut self, _include_text: bool) -> Result<Option<WindowInfo>, String> {
        Ok(self.windows()?.into_iter().find(|window| window.active))
    }
    /// The title of the active window.
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        Err("this desktop cannot tell which window is active".to_string())
    }
    /// Windows matching `title` in desktop order. Empty `title` matches all windows
    /// (v2.0.19: last-found resolution happens in the runtime before calling here).
    fn matching_windows(
        &mut self,
        _title: &str,
        _mode: TitleMatch,
    ) -> Result<Vec<WindowRef>, String> {
        Err("this desktop cannot list the windows".to_string())
    }
    /// Newline-separated `ClassNN` list (or HWNDs when `handles` is true) for window `id`.
    /// v1.1.37.02: `WinGet, out, ControlList` returns `""` when the window is absent.
    fn window_controls(&mut self, _id: &str, _handles: bool) -> Result<Option<String>, String> {
        Err("this desktop cannot list the controls of a window".to_string())
    }
    /// Newline-separated child-control texts for window `id`, or `""` if none
    /// (v2.0.33 `lib/win.cpp:2075`, `EnumChildWindows`). Use `gui_all_text` for script GUIs.
    fn window_text(&mut self, _id: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot read the text of a window of another program".to_string())
    }
    /// Opacity of an external window, or `None` if non-layered (v2.0.33 `lib/win.cpp:1859`).
    fn window_transparent(&mut self, _id: &str) -> Result<Option<i64>, String> {
        Err("this desktop cannot read the transparency of a window of another program".to_string())
    }
    /// Set the alpha transparency (`0..=255`) of a window identified by `id`.
    fn window_set_transparent(&mut self, _id: &str, _alpha: i64) -> Result<(), String> {
        Err("this desktop cannot set the transparency of a window".to_string())
    }
    /// Executable basename for `ahk_exe` matching (e.g. `python.exe`), or `""`.
    /// Queried lazily because opening each process is expensive.
    fn window_exe(&mut self, _id: i64) -> String {
        String::new()
    }
    /// Window bounds. `None` when absent; returns `Err` (never zeros) if the compositor omits geometry.
    /// v2.0.19: `WinGetPos` errors `"Target window not found."` when missing.
    fn window_geometry(
        &mut self,
        _title: &str,
        _mode: TitleMatch,
    ) -> Result<Option<WindowGeometry>, String> {
        Err("this desktop cannot tell where a window is".to_string())
    }
    /// Read the outer or client rectangle of a script `Gui` window (including when hidden).
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        _client: bool,
    ) -> Result<Option<WindowGeometry>, String> {
        self.window_geometry(&alloc::format!("ahk_id {handle}"), TitleMatch::Starts)
    }
    /// Window state per v2.0.19: `1` maximized, `-1` minimized, `0` normal, `None` absent.
    fn window_min_max(&mut self, _title: &str, _mode: TitleMatch) -> Result<Option<i64>, String> {
        Err("this desktop cannot tell whether a window is maximized".to_string())
    }
    /// Wait for a window condition. Returns `Some(id)` (or `Some("")` for `NotActive`/`Close`),
    /// or `None` on timeout.
    ///
    /// Empty title with no exclusions means "no window" (`NotActive`/`Close` succeed immediately;
    /// `Wait`/`Active` time out — v1.1.37.02, v2.0.19, v2.0.33). Empty title *with* exclusions
    /// matches any window not excluded. Last-found resolution runs in the runtime before calling here.
    fn window_wait(
        &mut self,
        _title: &str,
        _mode: TitleMatch,
        _what: WaitFor,
        _timeout_ms: u64,
        _excludes: &[String],
    ) -> Result<Option<String>, String> {
        Err("this desktop cannot wait for a window".to_string())
    }
    /// Control text via accessibility (AT-SPI over D-Bus on Wayland).
    /// Lives on `Windows` rather than a separate trait to avoid empty impls across test fakes.
    fn control_text(&mut self, _control: &str, _title: &str) -> Result<ControlAnswer, String> {
        Err("this desktop cannot read the controls of a window".to_string())
    }
    /// Whether a named control of the window with this title is visible.
    fn control_visible(&mut self, _control: &str, _title: &str) -> Result<ControlFlag, String> {
        Err("this desktop cannot read the controls of a window".to_string())
    }
    /// Whether a named control of the window with this title is enabled.
    fn control_enabled(&mut self, _control: &str, _title: &str) -> Result<ControlFlag, String> {
        Err("this desktop cannot read the controls of a window".to_string())
    }
    /// List the items of an external window's list/combo control (e.g. via AT-SPI2).
    fn control_get_items(
        &mut self,
        _control: &str,
        _title: &str,
    ) -> Result<Option<Vec<String>>, String> {
        Ok(None)
    }
    /// Read the currently selected item text of an external window's list/combo control.
    fn control_get_choice(
        &mut self,
        _control: &str,
        _title: &str,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// The style of a control of a window, or its extended style.
    ///
    /// A control is a window of its own, and its style is the number of
    /// the bits of Windows the way the style of a window is.
    fn control_style(
        &mut self,
        _control: &str,
        _title: &str,
        _extended: bool,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the style of a control".to_string())
    }
    /// The handles of the controls of a window given its handle: the
    /// `WinGetControlsHwnd` of a window of another program, whose controls
    /// the machine enumerates.
    fn control_hwnds_of(&mut self, _window: i64) -> Result<Vec<i64>, String> {
        Err("this desktop cannot list the controls of a window".to_string())
    }
    /// The class and number that name a control given its handle.
    fn control_classnn_of(&mut self, _control: i64) -> Result<String, String> {
        Err("this desktop cannot name a control by its handle".to_string())
    }
    /// The style of a control given its handle, or its extended style.
    fn control_style_of_hwnd(&mut self, _control: i64, _extended: bool) -> Result<i64, String> {
        Err("this desktop cannot read the style of a control".to_string())
    }
    /// The process of the window with this title.
    ///
    /// `None` is a window that is not there. Measured on the binary of v2.0.19 `WinGetPID` answers the number of the process, and a title that
    /// no window has is "Target window not found.".
    fn window_pid(&mut self, _title: &str) -> Result<Option<i64>, String> {
        Err("this desktop cannot say the process of a window".to_string())
    }
    /// Win32 `WS_*` (or `WS_EX_*` when `extended`) style bits; errors if window is absent.
    /// v2.0.33: default script window is `0x04CF0000` (with `WS_CLIPSIBLINGS`), extended `0x100` (`WS_EX_WINDOWEDGE`).
    fn window_style(&mut self, _title: &str, _extended: bool) -> Result<i64, String> {
        Err("this desktop cannot read the style of a window".to_string())
    }
    /// Transparent color of a layered window, or `""` (v2.0.33).
    fn window_trans_color(&mut self, _title: &str) -> Result<String, String> {
        Err("this desktop cannot read the transparent colour of a window".to_string())
    }
    /// Handle of the hidden main script window (owns tray/hotkeys).
    fn script_window(&mut self) -> Result<i64, String> {
        Err("this desktop has no window of the script".to_string())
    }
    /// Whether this desktop implements script GUI windows (Windows: yes; Wayland box: no).
    fn carries_the_gui(&mut self) -> bool {
        false
    }
    /// Whether a script GUI window is currently open (lets lazy opens avoid calling `gui_open` twice).
    fn gui_is_open(&mut self) -> bool {
        false
    }
    /// The items of a list-shaped control of the script's window, one per line.
    /// Measured on the binary of v2.0.19: `ControlGetItems`
    /// answers an array of them.
    fn gui_combo_items(&mut self, _number: u64) -> Result<String, String> {
        Err("this desktop cannot read the items of a list-shaped control".to_string())
    }
    /// The chosen item as (index, text). Measured on the same day: nothing
    /// chosen is (0, ""), and `ControlGetChoice` reads the text alone.
    fn gui_combo_choice(&mut self, _number: u64) -> Result<(i64, String), String> {
        Err("this desktop cannot read the choice of a list-shaped control".to_string())
    }
    /// The 1-based index of the first item that is this text, or zero.
    fn gui_combo_find(&mut self, _number: u64, _text: &str) -> Result<i64, String> {
        Err("this desktop cannot find an item of a list-shaped control".to_string())
    }
    /// The text of the status bar of the script's window. Measured on the
    /// binary of v2.0.19: `StatusBarGetText(1, WinTitle)`
    /// answers it.
    fn gui_status_text(&mut self) -> Result<String, String> {
        Err("this desktop cannot read the text of a status bar".to_string())
    }
    /// Read text of 1-based `part` of a window's status bar (identified by HWND).
    fn window_status_bar_text(&mut self, _window_hwnd: u64, _part: i64) -> Result<String, String> {
        self.gui_status_text()
    }
    /// Set the horizontal and/or vertical margin of a v2 Gui window.
    fn gui_margin(
        &mut self,
        _handle: u64,
        _x: Option<i64>,
        _y: Option<i64>,
    ) -> Result<(), String> {
        Ok(())
    }
    /// The number of rows.
    fn gui_list_count(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot count the rows of a list view".to_string())
    }
    /// The number of columns of a list view, if supported by the desktop.
    fn gui_list_column_count(&mut self, _number: u64) -> Option<i64> {
        None
    }
    /// Insert a column into a list view; returns 1-based column index when
    /// handled natively by the desktop.
    fn gui_list_insert_col(
        &mut self,
        _number: u64,
        _col: i64,
        _options: &str,
        _title: Option<&str>,
    ) -> Option<i64> {
        None
    }
    /// Modify a column of a list view.
    fn gui_list_modify_col(
        &mut self,
        _number: u64,
        _col: i64,
        _options: &str,
        _title: Option<&str>,
    ) -> Option<bool> {
        None
    }
    /// Delete a 1-based column of a list view.
    fn gui_list_delete_col(&mut self, _number: u64, _col: i64) -> Option<bool> {
        None
    }
    /// Delete a 1-based row of a list view (0 deletes all rows).
    fn gui_list_delete(&mut self, _number: u64, _row: i64) -> Option<bool> {
        None
    }
    /// The text of one cell, by 1-based row and column.
    fn gui_list_text(&mut self, _number: u64, _row: i64, _col: i64) -> Result<String, String> {
        Err("this desktop cannot read a cell of a list view".to_string())
    }
    /// Every row, cells by tabs and rows by line breaks; `selected` limits it
    /// to the row that is chosen.
    fn gui_list_content(&mut self, _number: u64, _selected: bool) -> Result<String, String> {
        Err("this desktop cannot read the content of a list view".to_string())
    }
    /// The row after this one, or zero when there is none.
    fn gui_list_next(&mut self, _number: u64, _start: i64) -> Result<i64, String> {
        Err("this desktop cannot read the next row of a list view".to_string())
    }
    /// The row after `start` matching `mode` (`""` selected, `"C"` checked, `"F"` focused).
    fn gui_list_next_with_mode(
        &mut self,
        number: u64,
        start: i64,
        mode: &str,
    ) -> Result<i64, String> {
        let _ = mode;
        self.gui_list_next(number, start)
    }
    /// Whether a TreeView item has `attribute` (`Expand`, `Check`, `Bold`).
    fn gui_tree_get(&mut self, _number: u64, _item: i64, _attribute: &str) -> Result<bool, String> {
        Ok(false)
    }
    /// The number of items.
    fn gui_tree_count(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot count the items of a tree view".to_string())
    }
    /// The text of an item.
    fn gui_tree_text(&mut self, _number: u64, _item: i64) -> Result<String, String> {
        Err("this desktop cannot read the text of an item of a tree view".to_string())
    }
    /// A related item's id: "parent", "child", "next" or "prev".
    fn gui_tree_relation(
        &mut self,
        _number: u64,
        _item: i64,
        _relation: &str,
    ) -> Result<i64, String> {
        Err("this desktop cannot walk a tree view".to_string())
    }
    /// The id of the selected item, or zero.
    fn gui_tree_selection(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot read the selection of a tree view".to_string())
    }
    // -- named v1 GUI windows (unnamed default is `"1"`) --
    /// Names of all v1 GUI windows created by the script.
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        Err("this desktop cannot name the windows of the script".to_string())
    }
    /// The window of the v1 that a name names, when it is there.
    fn v1_gui_is_open(&mut self, _name: &str) -> Result<bool, String> {
        Err("this desktop cannot find the window of the script".to_string())
    }
    /// The window of the v1 that a name names, and the number of it.
    ///
    /// The number of a window of the v1 is the one that the script uses to
    /// name it when it has no name of its own.
    fn v1_gui_number_of(&mut self, _name: &str) -> Result<i64, String> {
        Err("this desktop cannot number the windows of the script".to_string())
    }
    /// The caption of a control of the window of the v1: the text that
    /// the machine shows in it.
    fn v1_gui_caption(&mut self, _window: &str, _number: u64) -> Result<String, String> {
        Err("this desktop cannot read the caption of a control of a window of the script".to_string())
    }
    /// The number of the control of the window of the v1 that a name names.
    ///
    /// The name of a control of the v1 is the name of the variable that it
    /// is bound to, or the `ClassNN` of it.
    fn v1_gui_number_named(&mut self, _window: &str, _name: &str) -> Result<i64, String> {
        Err("this desktop cannot find a control of a window of the script".to_string())
    }
    /// The handle of the machine of a control of the window of the v1.
    fn v1_gui_handle(&mut self, _window: &str, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot find the handle of a control of a window".to_string())
    }
    /// The handle of the machine of the window of the v1.
    fn v1_gui_window_handle(&mut self, _window: &str) -> Result<i64, String> {
        Err("this desktop cannot find the handle of a window of the script".to_string())
    }
    /// The control of the window of the v1 that has the focus.
    fn v1_gui_focused(&mut self, _window: &str) -> Result<String, String> {
        Err("this desktop cannot find the control of a window that has the focus".to_string())
    }
    /// The place and the size of a control of the window of the v1.
    fn v1_gui_control_pos(
        &mut self,
        _window: &str,
        _number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        Err("this desktop cannot place a control of a window of the script".to_string())
    }
    /// The class of a control of the window of the v1: the "ClassNN" of it.
    fn v1_gui_classnn(&mut self, _window: &str, _number: u64) -> Result<String, String> {
        Err("this desktop cannot name a control of a window of the script".to_string())
    }
    /// The name of the variable of a control of the window of the v1.
    ///
    /// The name is the one that the `v` of the options of the `Gui, Add`
    /// gave to the control, and it is empty when the control has none.
    fn v1_gui_control_name(&mut self, _window: &str, _number: u64) -> Result<String, String> {
        Err("this desktop cannot name the variable of a control of a window".to_string())
    }
    /// The name of the window of the v1 that a handle names.
    ///
    /// The v1 names a window by its handle as well as by its name, and
    /// the name of the window with no name is empty.
    fn v1_gui_name_of_handle(&mut self, _handle: i64) -> Result<String, String> {
        Err("this desktop cannot find the window of a handle".to_string())
    }
    /// Resolve a control specifier (ClassNN, text, or numeric HWND) inside `window_hwnd`.
    fn resolve_control_hwnd(
        &mut self,
        _window_hwnd: u64,
        _control: &str,
    ) -> Result<Option<u64>, String> {
        Ok(None)
    }
    /// Read a control's `(x, y, width, height)` relative to `window_hwnd`.
    fn window_control_pos(
        &mut self,
        _window_hwnd: u64,
        _control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        Err("this desktop cannot read control position".to_string())
    }
    /// Return the ClassNN of the currently focused control inside `window_hwnd`.
    fn window_focused_control(&mut self, _window_hwnd: u64) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// Read the check state (`0` or `1`) of a Win32 control HWND.
    fn control_checked_hwnd(&mut self, _control_hwnd: u64) -> Result<i64, String> {
        Err("this desktop cannot read control check state".to_string())
    }
    /// Read the 1-based selected index and text of a ComboBox/ListBox/Tab HWND.
    fn control_choice_hwnd(&mut self, _control_hwnd: u64) -> Result<(i64, String), String> {
        Err("this desktop cannot read control choice".to_string())
    }
    /// Find an exact item string inside a ComboBox/ListBox HWND (1-based index or 0).
    fn control_find_string_hwnd(
        &mut self,
        _control_hwnd: u64,
        _needle: &str,
    ) -> Result<i64, String> {
        Err("this desktop cannot search control items".to_string())
    }
    /// The contents of the controls of the window of the v1 that a name names
    /// are read, and the answer is the text of every control that has a
    /// variable of its own.
    fn v1_gui_submit(&mut self, _window: &str) -> Result<Vec<(String, String)>, String> {
        Err("this desktop cannot read the controls of a window of the script".to_string())
    }
    /// `LV_GetCount`: the rows, the chosen ones or the columns.
    fn v1_lv_count(&mut self, _number: u64, _mode: &str) -> Result<i64, String> {
        Err("this desktop cannot count the rows of a list view".to_string())
    }
    /// `LV_GetNext`: the next row that is chosen, checked or focused.
    fn v1_lv_next(&mut self, _number: u64, _start: i64, _mode: &str) -> Result<i64, String> {
        Err("this desktop cannot read the next row of a list view".to_string())
    }
    /// `LV_GetText`: the text of one cell.
    fn v1_lv_text(&mut self, _number: u64, _row: i64, _col: i64) -> Result<String, String> {
        Err("this desktop cannot read a cell of a list view".to_string())
    }
    /// The first row that is seen.
    fn v1_lv_firstvisible(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot read the first visible row of a list view".to_string())
    }
    /// `TV_GetCount`: the number of items.
    fn v1_tv_count(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot count the items of a tree view".to_string())
    }
    /// `TV_GetText`: the text of an item.
    fn v1_tv_text(&mut self, _number: u64, _item: i64) -> Result<String, String> {
        Err("this desktop cannot read the text of an item of a tree view".to_string())
    }
    /// `TV_Get`: the item is expanded, checked or bold.
    fn v1_tv_get(&mut self, _number: u64, _item: i64, _attribute: &str) -> Result<bool, String> {
        Err("this desktop cannot read the state of an item of a tree view".to_string())
    }
    /// `TV_GetChild`: the first child of a parent.
    fn v1_tv_child(&mut self, _number: u64, _parent: i64) -> Result<i64, String> {
        Err("this desktop cannot walk a tree view".to_string())
    }
    /// `TV_GetParent`: the parent of an item.
    fn v1_tv_parent(&mut self, _number: u64, _item: i64) -> Result<i64, String> {
        Err("this desktop cannot walk a tree view".to_string())
    }
    /// `TV_GetNext`: the next item, checked or not.
    fn v1_tv_next(&mut self, _number: u64, _item: i64, _mode: &str) -> Result<i64, String> {
        Err("this desktop cannot walk a tree view".to_string())
    }
    /// `TV_GetPrev`: the previous sibling of an item.
    fn v1_tv_prev(&mut self, _number: u64, _item: i64) -> Result<i64, String> {
        Err("this desktop cannot walk a tree view".to_string())
    }
    /// `Gui.TreeView.GetNext`: next sibling or preorder walk (`"Full"` / `"Checked"`).
    fn gui_tree_next(&mut self, number: u64, item: i64, _mode: &str) -> Result<i64, String> {
        self.gui_tree_relation(number, item, "next")
    }
    /// `TV_GetSelection`: the item that is chosen.
    fn v1_tv_selection(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot read the selection of a tree view".to_string())
    }
    /// Control client-relative `(x, y, width, height)` (v2.0.19 `ControlGetPos`).
    fn gui_control_pos(&mut self, _number: u64) -> Result<(i64, i64, i64, i64), String> {
        Err("this desktop cannot say where a control of the window is".to_string())
    }
    /// The handle of the machine of a menu.
    fn menu_handle(&mut self, _menu: u64) -> Result<i64, String> {
        Err("this desktop cannot give the handle of a menu".to_string())
    }
    /// The number of items of a menu.
    fn menu_count(&mut self, _menu: u64) -> Result<i64, String> {
        Err("this desktop cannot count the items of a menu".to_string())
    }
    /// Whether the item of a name is enabled.
    fn menu_is_enabled(&mut self, _menu: u64, _name: &str) -> Result<bool, String> {
        Err("this desktop cannot say whether an item of a menu is enabled".to_string())
    }
    /// Whether the item of a name is checked.
    fn menu_is_checked(&mut self, _menu: u64, _name: &str) -> Result<bool, String> {
        Err("this desktop cannot say whether an item of a menu is checked".to_string())
    }
    /// Menu coordinate origin (`v1.1.37.02` `Menu.htm`: active window, screen, or client via `CoordMode, Menu`).
    fn the_origin_of_the_menu(
        &mut self,
        _origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        Err("this desktop cannot tell where the origin of the menu is".to_string())
    }
    /// The font handle of a window. A desktop that has no window answers
    /// the nought handle.
    fn gui_font_handle(&mut self, _handle: u64) -> Result<i64, String> {
        Ok(0)
    }
    /// Caret position in script-window client coordinates, or `None` if absent (v2.0.19).
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        Err("this desktop cannot find the caret of the window".to_string())
    }
    /// The items of a list-shaped control of a window of the script: the
    /// items of a list box, of a combo box, of a drop-down list, or the
    /// names of the tabs of a tab control. A desktop with no such control
    /// answers none.
    fn gui_control_items(&mut self, _number: u64) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// The number of the chosen item of a list-shaped control, counted
    /// from one, or zero when no item is chosen.
    fn gui_control_choice(&mut self, _number: u64) -> Result<i64, String> {
        Ok(0)
    }
    /// All chosen 1-based item indices of a multi-select ListBox (empty if none).
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        let single = self.gui_control_choice(number)?;
        Ok(if single > 0 { alloc::vec![single] } else { Vec::new() })
    }
    /// The number that names a control of the script's window, from its `ClassNN`.
    fn gui_number_named(&mut self, _classnn: &str) -> Result<i64, String> {
        Err("this desktop cannot find a control of the script by its name".to_string())
    }
    /// `ClassNN` of control `number` (e.g. `"Edit1"`; inverse of `gui_number_named`).
    fn gui_classnn(&mut self, _number: u64) -> Result<String, String> {
        Err("this desktop cannot name a control of the script".to_string())
    }
    /// Native OS handle (HWND) for script GUI control `number`.
    fn gui_handle(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop has no handle for a control of the script".to_string())
    }
    /// Which control of the script's window has the focus, as its `ClassNN`.
    fn gui_focused(&mut self) -> Result<String, String> {
        Err("this desktop cannot read the focus of a control of the script".to_string())
    }
    /// The text a control of the script has selected.
    fn gui_selection(&mut self, _number: u64) -> Result<String, String> {
        Err("this desktop cannot read the selection of a control of the script".to_string())
    }
    /// Where the cursor of a control of the script is, as a place in its text.
    fn gui_cursor(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot read the cursor of a control of the script".to_string())
    }
    /// How many lines the text of a control of the script holds.
    ///
    /// Measured on the binary of v2.0.19: `EditGetLineCount` of a
    /// control added with three lines answers 3.
    fn gui_line_count(&mut self, _number: u64) -> Result<i64, String> {
        Err("this desktop cannot count the lines of a control of the script".to_string())
    }
    /// Drain queued GUI events since last poll (v2.0.19: `close`, `escape`, control click).
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// Prepare a detached message pump for GUI/hotkey events so `&mut self`
    /// is released before callbacks can re-enter `Runtime::desktop()`.
    fn prepare_gui_events(&mut self) -> Option<GuiEventsRunner> {
        None
    }
    /// Post-process raw events returned by `prepare_gui_events` after
    /// callbacks have settled and `&mut self` is exclusive again.
    fn resolve_gui_events(&mut self, events: Vec<String>) -> Vec<String> {
        events
    }
    /// Supported `WinGetCapability` names (only capabilities this backend actually implements).
    fn window_capabilities(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// Whether window is enabled (on Wayland, approximated as mapped and non-minimized).
    fn window_enabled(&mut self, _window: &WindowInfo) -> Result<Option<bool>, String> {
        Err("this desktop cannot say whether a window is enabled".to_string())
    }
    /// Whether window is always-on-top (`Ok(None)` when the backend cannot query it).
    fn always_on_top(&mut self, _window: &WindowInfo) -> Result<Option<bool>, String> {
        Err("this desktop cannot say whether a window is above the others".to_string())
    }
    /// Session windows in desktop order (`WinGetList`/`WinGetCount`, v2.0.19).
    /// `class` is the X11 class name or Wayland app id.
    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        Err("this desktop cannot list the windows".to_string())
    }

    /// List windows, optionally including hidden ones (AHK_H `WinGetPIDList`; errors if unsupported).
    fn windows_including_hidden(&mut self, _hidden: bool) -> Result<Vec<WindowInfo>, String> {
        Err("this desktop cannot list the windows".to_string())
    }
    /// Look up window by handle, including child windows (`ahk_id`; v1.1.37.02 `window.cpp:586-606,626`).
    fn window_by_id(&mut self, _id: i64) -> Option<WindowInfo> {
        None
    }
    /// Parent/owner handle for AHK_H `ahk_parent` (`GetParent`, v1-H `window.cpp:1815-1816,1906-1907`).
    fn window_parent(&mut self, _id: i64) -> Result<Option<i64>, String> {
        Err("this desktop cannot say the parent of a window".to_string())
    }
    /// Window handle at screen point `(x, y)` (`None` if empty; errors if unsupported).
    fn the_window_at(&mut self, _x: i64, _y: i64) -> Result<Option<i64>, String> {
        Err("this desktop cannot say which window is at a point".to_string())
    }
    /// `(window_hwnd, control_hwnd)` under the pointer (`0` if absent) for v1.1.37.02 `MouseGetPos`.
    /// Bit 1 of `mode` skips control lookup.
    fn the_window_under_the_pointer(&mut self, _mode: i64) -> Result<(i64, i64), String> {
        // A desktop that does not publish what is under the pointer
        // answers that there is no window under it: the v1 answers the
        // empty text when there is no window.
        Ok((0, 0))
    }
}

/// Mutating window operations (split from [`WindowsRead`]).
pub trait WindowsChange {
    /// Write a text into a named control of the window with this title.
    fn control_set_text(
        &mut self,
        _control: &str,
        _title: &str,
        _text: &str,
    ) -> Result<ControlEdit, String> {
        Err("this desktop cannot write to the controls of a window".to_string())
    }
    /// Click a named control of the window with this title.
    fn control_click(&mut self, _control: &str, _title: &str) -> Result<ControlEdit, String> {
        Err("this desktop cannot click the controls of a window".to_string())
    }
    /// Put the focus on a named control of the window with this title.
    fn control_focus(&mut self, _control: &str, _title: &str) -> Result<ControlEdit, String> {
        Err("this desktop cannot focus the controls of a window".to_string())
    }
    /// Type a text into a named control of the window with this title.
    ///
    /// The way in is two capabilities together: the focus goes on the control
    /// through the accessibility layer, and the keys go through the keyboard.
    fn control_send_text(
        &mut self,
        _control: &str,
        _title: &str,
        _text: &str,
    ) -> Result<ControlEdit, String> {
        Err("this desktop cannot type into the controls of a window".to_string())
    }
    /// Select a 1-based item in an external window's list/combo control (e.g. via AT-SPI2).
    /// Returns `Ok(true)` if handled externally, or `Ok(false)` when unsupported.
    fn control_choose_index(
        &mut self,
        _control: &str,
        _title: &str,
        _index: i64,
    ) -> Result<bool, String> {
        Ok(false)
    }
    /// Write the style of a control of a window, or its extended style.
    fn control_set_style(
        &mut self,
        _control: &str,
        _title: &str,
        _style: i64,
        _extended: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot write the style of a control".to_string())
    }
    /// Write the style of a control given its handle.
    fn control_set_style_of_hwnd(
        &mut self,
        _control: i64,
        _style: i64,
        _extended: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot write the style of a control".to_string())
    }
    /// Set Win32 `WS_*` (or `WS_EX_*`) window style bits and redraw frame.
    fn window_set_style(
        &mut self,
        _title: &str,
        _style: i64,
        _extended: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot write the style of a window".to_string())
    }
    /// Write the colour a window lets through.
    ///
    /// The window becomes a layered one, and the machine draws it again.
    fn window_set_trans_color(&mut self, _title: &str, _color: &str) -> Result<(), String> {
        Err("this desktop cannot write the transparent colour of a window".to_string())
    }
    /// Create a hidden script GUI window and return its handle (v2.0.19: `Show()` displays it).
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        Err("this desktop cannot make a window of the script".to_string())
    }
    /// Add a control and return `(control_id, ClassNN)` (v2.0.19, e.g. `Edit1`).
    fn gui_add(&mut self, _handle: u64, _kind: &str, _text: &str) -> Result<(u64, String), String> {
        Err("this desktop cannot add a control to a window of the script".to_string())
    }
    /// Select target script window for subsequent `gui_*` calls (each `Gui()` has its own handle, v2.0.33).
    /// Control numbers are 1-based per selected window. Default `Ok(())` assumes a single window.
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    /// Add a control with parsed v1/v2 `Options` (layout, flags, name). Defaults to `gui_add`.
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        _name: &str,
        text: &str,
        _style: TheStyleOfTheV1,
        _place: ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.gui_add(handle, kind, text)
    }
    /// Append an item to a list-shaped control. Measured on the same day:
    /// `ControlAddItem("gamma", ...)` makes the array one longer.
    fn gui_combo_add(&mut self, _number: u64, _text: &str) -> Result<(), String> {
        Err("this desktop cannot add an item to a list-shaped control".to_string())
    }
    /// Choose an item by its 1-based index or by its text. Returns the index.
    /// Measured on the same day: `ControlChooseIndex(2, ...)` leaves the
    /// control's `Value` at 2.
    fn gui_combo_select(
        &mut self,
        _number: u64,
        _wanted: &str,
        _by_text: bool,
    ) -> Result<i64, String> {
        Err("this desktop cannot choose an item of a list-shaped control".to_string())
    }
    /// Remove an item by its 1-based index. Measured on the binary of v2.0.19
    ///: `ControlDeleteItem(1, ...)` leaves the array one shorter.
    fn gui_combo_delete(&mut self, _number: u64, _index: &str) -> Result<(), String> {
        Err("this desktop cannot remove an item of a list-shaped control".to_string())
    }
    /// Open or close the pop-up of a list-shaped control. Measured on the
    /// binary of v2.0.19: `ControlShowDropDown` and
    /// `ControlHideDropDown` both answer the empty text.
    fn gui_combo_dropdown(&mut self, _number: u64, _show: bool) -> Result<(), String> {
        Err("this desktop cannot open the pop-up of a list-shaped control".to_string())
    }
    // -- list view (`SysListView321`, v2.0.19: 1-based rows, tab-separated cells) --
    /// Append a row of cells; returns its 1-based row number.
    fn gui_list_add(&mut self, _number: u64, _cells: &[String]) -> Result<i64, String> {
        Err("this desktop cannot add a row to a list view".to_string())
    }
    /// Append a row of cells with ListView row options (`Select`, `Check`, etc.).
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        _options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.gui_list_add(number, cells)
    }
    /// Insert a row at 1-based `row` (clamped to end + 1) with ListView options.
    fn gui_list_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let _ = row;
        self.gui_list_add_with_options(number, options, cells)
    }
    /// Write text and optional style to 1-based `part` of a v2 StatusBar control.
    fn gui_status_text_part(
        &mut self,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<(), String> {
        let _ = style;
        if part == 1 {
            self.gui_value(number, Some(text)).map(|_| ())
        } else {
            Ok(())
        }
    }
    /// Configure parts on a v2 StatusBar control; returns control handle.
    fn gui_status_parts(&mut self, number: u64, widths: &[i32]) -> Result<i64, String> {
        let _ = widths;
        Ok(number as i64)
    }
    /// Load and set an icon on a v2 StatusBar part; returns the icon handle.
    fn gui_status_icon(
        &mut self,
        number: u64,
        filename: &str,
        icon_number: i64,
        part: i64,
    ) -> Result<i64, String> {
        let _ = (number, icon_number, part);
        if filename.trim().is_empty() {
            Err("Can't load icon.".to_string())
        } else {
            Ok(1)
        }
    }
    /// Change the cells of a row and select it; answers 1.
    fn gui_list_modify(
        &mut self,
        _number: u64,
        _row: i64,
        _cells: &[String],
    ) -> Result<i64, String> {
        Err("this desktop cannot change a row of a list view".to_string())
    }
    /// Change the cells of a row with ListView row options.
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        _options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.gui_list_modify(number, row, cells)
    }
    // -- tree view (`SysTreeView321`, v2.0.19; sequential item ids starting at 1) --
    /// Add an item under `parent` (`0` = root); returns its id.
    fn gui_tree_add(
        &mut self,
        _number: u64,
        _text: &str,
        _parent: i64,
        _options: &str,
    ) -> Result<i64, String> {
        Err("this desktop cannot add an item to a tree view".to_string())
    }
    /// Select or expand an item; answers its id.
    fn gui_tree_modify(&mut self, _number: u64, _item: i64, _options: &str) -> Result<i64, String> {
        Err("this desktop cannot change an item of a tree view".to_string())
    }
    /// Modify a TreeView item, optionally updating its text label.
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        _text: Option<&str>,
    ) -> Result<i64, String> {
        self.gui_tree_modify(number, item, options)
    }
    /// Remove an item.
    fn gui_tree_delete(&mut self, _number: u64, _item: i64) -> Result<i64, String> {
        Err("this desktop cannot delete an item of a tree view".to_string())
    }
    /// The window of the v1 that a name names, made when it is not there.
    ///
    /// The answer is the name of the window that is there, and the name
    /// that the script gave is the one that is answered.
    fn v1_gui_open(&mut self, _name: &str, _title: &str) -> Result<String, String> {
        Err("this desktop cannot make a window of the script".to_string())
    }
    /// Add a control with v1 style deltas to a named v1 GUI window; returns `(id, ClassNN)`.
    fn v1_gui_add(
        &mut self,
        _window: &str,
        _kind: &str,
        _variable: &str,
        _text: &str,
        _style: TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        Err("this desktop cannot add a control to a window of the script".to_string())
    }
    fn v1_gui_place(
        &mut self,
        _window: &str,
        _number: u64,
        _place: ThePlaceOfTheV1,
    ) -> Result<(), String> {
        Err("this desktop cannot place a control of a window of the script".to_string())
    }
    /// Place and size a named v1 GUI window (supports `Center`, `xCenter`, `yCenter`).
    #[allow(clippy::too_many_arguments)]
    fn v1_gui_window_place(
        &mut self,
        _window: &str,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
        _centered_x: bool,
        _centered_y: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot place a window of the script".to_string())
    }
    /// The text of a control of the window of the v1 is read or written.
    fn v1_gui_value(
        &mut self,
        _window: &str,
        _number: u64,
        _setting: Option<&str>,
    ) -> Result<String, String> {
        Err("this desktop cannot read the text of a control of a window".to_string())
    }
    /// The state of a control of the window of the v1: the "enabled" of it
    /// and the "visible" of it.
    fn v1_gui_flag(
        &mut self,
        _window: &str,
        _number: u64,
        _what: &str,
        _setting: Option<bool>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the state of a control of a window".to_string())
    }
    /// A control of the window of the v1 is shown or hidden.
    fn v1_gui_visible(&mut self, _window: &str, _number: u64, _on: bool) -> Result<(), String> {
        Err("this desktop cannot show a control of a window of the script".to_string())
    }
    /// A control of the window of the v1 has the focus.
    fn v1_gui_focus(&mut self, _window: &str, _number: u64) -> Result<(), String> {
        Err("this desktop cannot give the focus to a control of a window".to_string())
    }
    /// The window of the v1 that a name names is shown.
    fn v1_gui_show(&mut self, _window: &str, _title: &str) -> Result<(), String> {
        Err("this desktop cannot show a window of the script".to_string())
    }
    /// Show a named v1 GUI window without activating it (`NoActivate` / `NA`, v1.1.37.02).
    fn v1_gui_show_without_activating(
        &mut self,
        _window: &str,
        _title: &str,
    ) -> Result<(), String> {
        Err("this desktop cannot show a window of the script without waking it".to_string())
    }
    /// Resize a named v1 GUI window to fit its visible controls (`AutoSize`, v1.1.37.02).
    fn v1_gui_auto_size(&mut self, _window: &str) -> Result<(), String> {
        Err("this desktop cannot size a window of the script to its controls".to_string())
    }
    /// The window of the v1 that a name names is hidden.
    fn v1_gui_hide(&mut self, _window: &str) -> Result<(), String> {
        Err("this desktop cannot hide a window of the script".to_string())
    }
    /// The window of the v1 that a name names is closed.
    fn v1_gui_destroy(&mut self, _window: &str) -> Result<(), String> {
        Err("this desktop cannot close a window of the script".to_string())
    }
    /// The title of the window of the v1 that a name names is read or written.
    fn v1_gui_title(&mut self, _window: &str, _setting: Option<&str>) -> Result<String, String> {
        Err("this desktop cannot name the window of the script".to_string())
    }
    /// Apply a v1 GUI window option (`value` used for `minsize`/`maxsize`/`delimiter`).
    fn v1_gui_option(
        &mut self,
        _window: &str,
        _name: &str,
        _value: Option<&str>,
        _on: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot apply an option to a window of the script".to_string())
    }
    /// Apply raw v1 window style delta (`+0x...` normal, `+E0x...` extended).
    fn v1_gui_style(
        &mut self,
        _window: &str,
        _extended: bool,
        _style: u32,
        _on: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot apply a style to a window of the script".to_string())
    }
    /// Set owner (or parent when `parent` is true) of a named v1 GUI window; `None` clears owner.
    fn v1_gui_owner(
        &mut self,
        _window: &str,
        _owner: Option<&str>,
        _parent: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot give an owner to a window of the script".to_string())
    }
    /// An item of a control of the window of the v1 is chosen.
    ///
    /// The item is the number of it, or its text when the `by_text` says
    /// so. The answer is the number of the item that was chosen.
    fn v1_gui_choose(
        &mut self,
        _window: &str,
        _number: u64,
        _value: &str,
        _by_text: bool,
    ) -> Result<i64, String> {
        Err("this desktop cannot choose an item of a control of a window".to_string())
    }
    /// The tab of the window of the v1 is chosen.
    fn v1_gui_tab(&mut self, _window: &str, _tab: i64) -> Result<(), String> {
        Err("this desktop cannot choose a tab of a window of the script".to_string())
    }
    /// The background of the window of the v1 that a name names is written.
    fn v1_gui_color(&mut self, _window: &str, _color: &str) -> Result<(), String> {
        Err("this desktop cannot write the colour of a window of the script".to_string())
    }
    /// The control background color of the v1 GUI window (`Gui, Color, WinColor, CtrlColor`).
    fn v1_gui_control_color(&mut self, _window: &str, _color: &str) -> Result<(), String> {
        Ok(())
    }
    /// The margin of the window of the v1 that a name names is written.
    fn v1_gui_margin(&mut self, _window: &str, _x: i64, _y: i64) -> Result<(), String> {
        Err("this desktop cannot write the margin of a window of the script".to_string())
    }
    /// The font of the window of the v1 that a name names is written.
    fn v1_gui_font(
        &mut self,
        _window: &str,
        _options: &str,
        _name: &str,
    ) -> Result<(), String> {
        Err("this desktop cannot write the font of a window of the script".to_string())
    }
    /// Apply the window's current font to an existing control (`GuiControl, Font`).
    fn v1_gui_control_font(&mut self, _window: &str, _number: u64) -> Result<(), String> {
        Err("this desktop cannot apply the font of a window to a control".to_string())
    }
    /// Attach a menu bar to a named v1 GUI window (falls back to `json` when `menu == 0`).
    fn v1_gui_menu_bar(
        &mut self,
        _window: &str,
        _name: &str,
        _json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        Err("this desktop cannot write the menu of a window of the script".to_string())
    }
    /// The bar of the menu of the windows that use the menu of the script
    /// that a name names is written again: the menu of the script has
    /// changed, and the bar of the window shows it.
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        _name: &str,
        _json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Whether any v1 GUI window currently attaches `name` as its menu bar.
    fn v1_gui_uses_menu_bar(&self, _name: &str) -> bool {
        true
    }
    /// Whether building or updating a v1 GUI menu bar needs serialized JSON items.
    fn v1_gui_menu_bar_needs_json(&self, _machine: Option<u64>) -> bool {
        true
    }
    /// Update windows attached to `name` when one of its submenus changed structure.
    fn v1_gui_submenu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.v1_gui_menu_bar_is_updated(name, json, menu)
    }
    /// Enable or disable `WS_EX_ACCEPTFILES` (`DragAcceptFiles`) on a v1 GUI window
    /// when `<Name>GuiDropFiles` / `GuiDropFiles` exists (measured on v1.1.37.02).
    fn v1_gui_accept_files(&mut self, _window: &str, _on: bool) {}
    // -- v1 ListView / TreeView (`LV_*`, `TV_*`) --
    /// Select target v1 GUI window for subsequent `LV_*`/`TV_*` calls.
    fn v1_gui_use_window(&mut self, _window: &str) -> Result<(), String> {
        Ok(())
    }
    /// Execute a v1 `Control` sub-command directly on a resolved control HWND.
    fn control_command_hwnd(
        &mut self,
        _control_hwnd: u64,
        _sub_command: &str,
        _value: &str,
    ) -> Result<(), String> {
        Err("this desktop cannot execute control sub-command".to_string())
    }
    /// Move/resize a control HWND relative to its parent window.
    #[allow(clippy::too_many_arguments)]
    fn control_move_hwnd(
        &mut self,
        _window_hwnd: u64,
        _control_hwnd: u64,
        _x: Option<i64>,
        _y: Option<i64>,
        _w: Option<i64>,
        _h: Option<i64>,
    ) -> Result<(), String> {
        Err("this desktop cannot move a control".to_string())
    }
    /// Click coordinates `(x, y)` inside `window_hwnd`.
    fn control_click_pos(
        &mut self,
        _window_hwnd: u64,
        _x: i64,
        _y: i64,
        _button: &str,
        _count: u32,
    ) -> Result<(), String> {
        Err("this desktop cannot click coordinates in a window".to_string())
    }
    /// Send literal text to a control HWND.
    fn control_send_text_hwnd(&mut self, _control_hwnd: u64, _text: &str) -> Result<(), String> {
        Err("this desktop cannot send text to a control handle".to_string())
    }
    /// Post key down/up messages for `vk` directly to a control HWND.
    fn control_post_key_hwnd(
        &mut self,
        _control_hwnd: u64,
        _vk: u16,
        _down: bool,
        _up: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot send key to a control handle".to_string())
    }
    /// `LV_Add`: a row at the end; the answer is its number, from one.
    fn v1_lv_add(&mut self, _number: u64, _options: &str, _cells: &[String]) -> Result<i64, String> {
        Err("this desktop cannot add a row to a list view".to_string())
    }
    /// `LV_Delete`: a row, or them all when the row is zero.
    fn v1_lv_delete(&mut self, _number: u64, _row: i64) -> Result<bool, String> {
        Err("this desktop cannot delete a row of a list view".to_string())
    }
    /// `LV_Insert`: insert a row at the given position, returning its row number.
    fn v1_lv_insert(
        &mut self,
        _number: u64,
        _row: i64,
        _options: &str,
        _cells: &[String],
    ) -> Result<i64, String> {
        Ok(0)
    }
    /// `LV_InsertCol`: insert a column at the given position, returning its index.
    fn v1_lv_insertcol(
        &mut self,
        _number: u64,
        _col: i64,
        _options: &str,
        _title: &str,
    ) -> Result<i64, String> {
        Ok(0)
    }
    /// `LV_DeleteCol`: delete a column by 1-based index.
    fn v1_lv_deletecol(&mut self, _number: u64, _col: i64) -> Result<bool, String> {
        Ok(false)
    }
    /// `LV_Modify`: the options and the texts of a row, or of them all.
    fn v1_lv_modify(
        &mut self,
        _number: u64,
        _row: i64,
        _options: &str,
        _cells: &[String],
    ) -> Result<bool, String> {
        Err("this desktop cannot change a row of a list view".to_string())
    }
    /// `LV_ModifyCol`: a column, made when it is not there.
    fn v1_lv_modifycol(
        &mut self,
        _number: u64,
        _col: i64,
        _options: &str,
        _title: Option<&str>,
    ) -> Result<bool, String> {
        Err("this desktop cannot change a column of a list view".to_string())
    }
    /// `LV_SetImageList`: the list of images of the control.
    fn v1_lv_setimagelist(&mut self, _number: u64, _list: i64, _large: bool) -> Result<i64, String> {
        Err("this desktop cannot set the image list of a list view".to_string())
    }
    /// `SB_SetText(Text, PartNumber, Style)`: write text into a 1-based part of
    /// the v1 status bar control. Returns true on success.
    fn v1_sb_set_text(
        &mut self,
        _window: &str,
        _number: u64,
        _text: &str,
        _part: i64,
        _style: i64,
    ) -> Result<bool, String> {
        Err("this desktop cannot set the text of a status bar".to_string())
    }
    /// `SB_SetParts(Width1, ...)`: set the widths of the parts of the v1 status
    /// bar control. Returns the HWND of the status bar (non-zero) on success.
    fn v1_sb_set_parts(
        &mut self,
        _window: &str,
        _number: u64,
        _widths: &[i32],
    ) -> Result<i64, String> {
        Err("this desktop cannot set the parts of a status bar".to_string())
    }
    /// `IL_Create`: a list of images; the answer is its handle.
    fn v1_il_create(&mut self, _initial: i32, _grow: i32, _large: bool) -> Result<i64, String> {
        Err("this desktop cannot make a list of images".to_string())
    }
    /// `IL_Add`: an image in a list; the answer is its place, from one.
    fn v1_il_add(&mut self, _list: i64, _source: &str, _icon_number: i64) -> Result<i64, String> {
        Err("this desktop cannot add an image to a list".to_string())
    }
    /// `IL_Destroy`: a list of images given back.
    fn v1_il_destroy(&mut self, _list: i64) -> Result<bool, String> {
        Err("this desktop cannot destroy a list of images".to_string())
    }
    /// `TV_Add`: an item under a parent; the answer is its handle.
    fn v1_tv_add(
        &mut self,
        _number: u64,
        _text: &str,
        _parent: i64,
        _options: &str,
    ) -> Result<i64, String> {
        Err("this desktop cannot add an item to a tree view".to_string())
    }
    /// `TV_Delete`: an item, or them all when the item is zero.
    fn v1_tv_delete(&mut self, _number: u64, _item: i64) -> Result<bool, String> {
        Err("this desktop cannot delete an item of a tree view".to_string())
    }
    /// `TV_Modify`: the options and the text of an item.
    fn v1_tv_modify(
        &mut self,
        _number: u64,
        _item: i64,
        _options: &str,
        _text: Option<&str>,
    ) -> Result<bool, String> {
        Err("this desktop cannot change an item of a tree view".to_string())
    }
    /// Independent secondary text slot for controls where `Value` and `Text` diverge (v2.0.19: `Hotkey`, `Link`).
    fn gui_second_value(&mut self, _number: u64, _setting: Option<&str>) -> Result<String, String> {
        Err("this desktop has no second text slot for a control".to_string())
    }
    /// Attach a menu bar from JSON `[name, checked, enabled, callback]` entries (v2.0.19).
    fn gui_menu_bar(&mut self, _json: &str) -> Result<(), String> {
        Err("this desktop cannot show a menu bar on the window of the script".to_string())
    }
    /// Make a menu of the script, and answer the number that names it.
    fn menu_create(&mut self) -> Result<u64, String> {
        Err("this desktop cannot make a menu".to_string())
    }
    /// Add an item to a menu. The callback is the name of the function
    /// the item runs when it is chosen.
    fn menu_add(&mut self, _menu: u64, _name: &str, _callback: &str) -> Result<(), String> {
        Err("this desktop cannot add an item to a menu".to_string())
    }
    /// Add a menu item, or update its callback/submenu if `name` already exists (v1.1.37.02 `Menu.htm`).
    fn menu_update(&mut self, _menu: u64, _name: &str, _callback: &str) -> Result<(), String> {
        Err("this desktop cannot add an item to a menu".to_string())
    }
    /// Delete the item of a name from a menu.
    fn menu_delete(&mut self, _menu: u64, _name: &str) -> Result<(), String> {
        Err("this desktop cannot delete an item of a menu".to_string())
    }
    /// Delete a menu and reclaim its Win32 command IDs (< 65536), including submenu references (v1.1.37.02 `Menu.htm`).
    fn menu_delete_the_menu(&mut self, _menu: u64) -> Result<(), String> {
        Err("this desktop cannot delete a menu".to_string())
    }
    /// Permanently release a script-created menu when its object is no longer
    /// reachable (unlike `menu_delete_the_menu`, `v1` does not keep it alive
    /// for recreation).
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        self.menu_delete_the_menu(menu)
    }
    /// Remove all custom items while keeping the menu handle valid for submenus (v1.1.37.02 `Menu.htm`).
    fn menu_delete_all(&mut self, _menu: u64) -> Result<(), String> {
        Err("this desktop cannot empty a menu".to_string())
    }
    /// Insert a menu item before the named item (or append if unnamed); errors if target missing (v1.1.37.02).
    fn menu_insert(
        &mut self,
        _menu: u64,
        _name: &str,
        _callback: &str,
        _above: &str,
    ) -> Result<(), String> {
        Err("this desktop cannot insert an item into a menu".to_string())
    }
    /// Attach a submenu to a menu item (`:MenuName`, v1.1.37.02 `Menu.htm`).
    fn menu_set_submenu(
        &mut self,
        _menu: u64,
        _item: &str,
        _submenu: u64,
    ) -> Result<(), String> {
        Err("this desktop cannot attach a menu to an item of a menu".to_string())
    }
    /// The icon of an item of a menu.
    ///
    /// The v1: "Menu, MenuName, Icon, MenuItemName, FileName, IconNumber,
    /// IconWidth" (the CHM of the v1.1.37.02, `Menu.htm`).
    fn menu_set_icon(
        &mut self,
        _menu: u64,
        _item: &str,
        _icon: &str,
        _number: i64,
    ) -> Result<(), String> {
        Err("this desktop cannot set the icon of an item of a menu".to_string())
    }
    /// Rename the item of a name in a menu.
    fn menu_rename(&mut self, _menu: u64, _name: &str, _new: &str) -> Result<(), String> {
        Err("this desktop cannot rename an item of a menu".to_string())
    }
    /// Enable or disable the item of a name in a menu.
    fn menu_enable(&mut self, _menu: u64, _name: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot enable an item of a menu".to_string())
    }
    /// Check or uncheck the item of a name in a menu.
    fn menu_check(&mut self, _menu: u64, _name: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot check an item of a menu".to_string())
    }
    /// Set or clear the default item of a menu.
    fn menu_set_default(&mut self, _menu: u64, _name: &str) -> Result<(), String> {
        Ok(())
    }
    /// Set or clear the background color of a menu.
    fn menu_set_color(&mut self, _menu: u64, _color: &str, _single: bool) -> Result<(), String> {
        Ok(())
    }
    /// Assign the menu opened by right-clicking the tray icon (`Menu, Tray, Show`, v1.1.37.02).
    fn the_menu_of_the_tray_of_the_script(&mut self, _menu: u64) -> Result<(), String> {
        Err("this desktop does not give a menu to the icon of the tray".to_string())
    }
    /// Launch the built-in Window Spy (UIA) tool.
    fn launch_window_spy(&mut self) -> Result<(), String> {
        Err("this desktop does not carry Window Spy.".into())
    }
    /// Show a menu as a popup, and answer the callback of the item chosen.
    fn menu_show(&mut self, _menu: u64) -> Result<Option<String>, String> {
        Err("this desktop cannot show a menu".to_string())
    }
    /// Prepare a detached menu popup runner so `&mut self` is released while
    /// the OS modal menu loop dispatches messages and AHK callbacks.
    fn prepare_menu_show(
        &mut self,
        _menu: u64,
        _position: Option<(i32, i32)>,
    ) -> Option<Result<MenuShowRunner, String>> {
        None
    }
    /// Resolve the chosen menu item identifier to its callback string after
    /// `prepare_menu_show` completes.
    fn resolve_menu_chosen(&mut self, _menu: u64, _chosen: usize) -> Option<String> {
        None
    }
    /// Add an item to a menu, with the `RTL` option of the v2.1. A desktop
    /// that has no right-to-left writing ignores the option.
    fn menu_add_rtl(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        _rtl: bool,
    ) -> Result<(), String> {
        self.menu_add(menu, name, callback)
    }
    /// Show a menu as a popup, waiting for it to close when the v2.1
    /// `Wait` option is given. A desktop that has no menu to wait on shows
    /// it as before.
    fn menu_show_wait(&mut self, menu: u64, _wait: bool) -> Result<Option<String>, String> {
        self.menu_show(menu)
    }
    /// Register a handler for a message of a window of the script. A
    /// desktop with no window to subclass accepts the registration.
    fn gui_on_message(
        &mut self,
        _handle: u64,
        _message: i64,
        _callback: &str,
        _on: bool,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Register a handler for a message of a control of a window of the
    /// script. The control is named by its ClassNN. A desktop with no
    /// control to subclass accepts the registration.
    fn gui_control_on_message(
        &mut self,
        _control: &str,
        _message: i64,
        _callback: &str,
        _on: bool,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Set the cue (the hint) of an Edit or a ComboBox control. The name
    /// says which control of the window takes it. A desktop with no such
    /// control accepts the text.
    fn gui_set_cue(
        &mut self,
        _handle: u64,
        _control: &str,
        _cue: &str,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Display popup menu at `(x, y)` (cursor position if omitted) and return chosen callback (v1.1.37.02 `Menu.htm`).
    fn menu_show_at(&mut self, _menu: u64, _x: i32, _y: i32) -> Result<Option<String>, String> {
        Err("this desktop cannot show a menu".to_string())
    }
    /// Attach a menu to the window of the script as its menu bar.
    fn menu_attach(&mut self, _menu: u64) -> Result<(), String> {
        Err("this desktop cannot attach a menu to the window of the script".to_string())
    }
    /// Put a window of the script on the screen.
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        Err("this desktop cannot show a window of the script".to_string())
    }
    /// Set the current font of a v2 `Gui` window (`Gui.SetFont(Options, FontName)`).
    fn gui_font(&mut self, _handle: u64, _options: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }
    /// Set the font and/or text colour of an existing v2 `Gui` control
    /// (`GuiCtrl.SetFont(Options, FontName)`).
    fn gui_control_font(
        &mut self,
        _handle: u64,
        _number: u64,
        _options: &str,
        _name: &str,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Set the background colour of a v2 `Gui` window (`Gui.BackColor := Color`).
    fn gui_back_color(&mut self, _handle: u64, _color: &str) -> Result<(), String> {
        Ok(())
    }
    /// Show a v2 GUI window (`Show("w321 h123 x222 y111")`, v2.0.33).
    ///
    /// `width`/`height` are client dimensions (`None` keeps current; unset size auto-sizes to controls).
    /// `mode` is one of `""`, `"noactivate"`, `"minimize"`, `"maximize"`, `"restore"`.
    /// First show without coordinates centers in the work area (`centered` = `(xCenter, yCenter)`).
    /// Defaults to `gui_place` + show + `gui_option`.
    #[allow(clippy::too_many_arguments)]
    fn gui_window_is_shown(
        &mut self,
        handle: u64,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        hide: bool,
        mode: &str,
        centered: (bool, bool),
    ) -> Result<(), String> {
        if centered.0 || centered.1 {
            return Err("this desktop cannot center a window of the script".to_string());
        }
        self.gui_place(x, y, width, height)?;
        if hide {
            return self.gui_hide();
        }
        self.gui_show(handle)?;
        if matches!(mode, "minimize" | "maximize" | "restore") {
            self.gui_option(mode, true)?;
        }
        Ok(())
    }
    /// Take a window of the script away.
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        Err("this desktop cannot take away a window of the script".to_string())
    }
    /// Snapshot live script GUI windows and controls for interactive debugger inspection.
    fn dbg_gui_snapshot(&mut self) -> Vec<DebugGuiWindowInfo> {
        Vec::new()
    }
    /// Show or hide script GUI windows on demand during debugging.
    fn dbg_gui_set_visible(&mut self, _hwnd: Option<u64>, _show: bool) -> Vec<u64> {
        Vec::new()
    }
    /// Get or set control `Value` text by control handle/id (v2.0.19).
    fn gui_value(&mut self, _number: u64, _setting: Option<&str>) -> Result<String, String> {
        Err("this desktop cannot read the text of a control of the script".to_string())
    }
    /// Choose the item of a list-shaped control by its number, counted
    /// from one; zero takes the choice away.
    fn gui_control_select(&mut self, _number: u64, _index: i64) -> Result<(), String> {
        Err("this desktop cannot choose an item of a control of a window".to_string())
    }
    /// Read a flag of a control of a window of the script, or write it.
    ///
    /// The flag is `"enabled"` or `"visible"`. Measured on the binary of v2.0.19
    ///: both are integers of nought and one, read and written.
    fn gui_flag(
        &mut self,
        _number: u64,
        _name: &str,
        _setting: Option<bool>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read a flag of a control of the script".to_string())
    }
    /// Set a state of a control of the script's window, named by its `ClassNN`.
    ///
    /// The states are `"visible"` and `"enabled"`.
    fn gui_control_state(&mut self, _classnn: &str, _what: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot set a state of a control of the script".to_string())
    }
    /// Show or hide a control of the script's window, named by its `ClassNN`.
    fn gui_visibility(&mut self, _classnn: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot show or hide a control of the script".to_string())
    }
    /// Apply one option to a window of the script, with the sign the script wrote.
    ///
    /// The options a program controls under this compositor are `AlwaysOnTop`,
    /// `Resize`, `Caption` and `Disabled`; the rest are refused with the reason.
    fn gui_option(&mut self, _name: &str, _on: bool) -> Result<(), String> {
        Err("this desktop cannot set an option of the window of the script".to_string())
    }
    /// Take a window of the script off the screen.
    ///
    /// Measured on the binary of v2.0.19: `Hide` answers the empty
    /// text and takes no parameters.
    fn gui_hide(&mut self) -> Result<(), String> {
        Err("this desktop cannot hide the window of the script".to_string())
    }
    /// Show or hide the hidden main script window (`A_AllowMainWindow`).
    fn main_window_is_shown(&mut self, _show: bool) {}
    /// Set the main script window title (used by external tools to identify the script path).
    fn the_script_window_is_named(&mut self, _title: &str) {}
    /// Put the focus on a control of a window of the script.
    ///
    /// Measured on the binary of v2.0.19: `Focus` answers the empty
    /// text and takes no parameters.
    fn gui_focus(&mut self, _number: u64) -> Result<(), String> {
        Err("this desktop cannot put the focus on a control of the script".to_string())
    }
    /// Resize control (size only — GTK flow layouts own child position).
    fn gui_size(&mut self, _number: u64, _width: i64, _height: i64) -> Result<(), String> {
        Err("this desktop cannot size a control of the script".to_string())
    }
    /// Watch a message of the window of the script.
    ///
    /// The `OnMessage` registers a handler for the number, and the
    /// desktop queues the message when it arrives at the window.
    fn watch_a_message(&mut self, _number: i64) -> Result<(), String> {
        Err("this desktop cannot watch a message of the window of the script".to_string())
    }

    /// Override main/GUI window class names (AHK_H `#WindowClassMain`/`#WindowClassGui`).
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Err("this desktop does not name the class of the windows of the script".to_string())
    }
    /// Post a message to a window of the machine.
    fn post_a_message(
        &mut self,
        _window: i64,
        _message: i64,
        _wparam: i64,
        _lparam: i64,
    ) -> Result<(), String> {
        Err("this desktop cannot post a message to a window".to_string())
    }
    /// Send a message to a window of the machine, and answer what it said.
    fn send_a_message(
        &mut self,
        _window: i64,
        _message: i64,
        _wparam: i64,
        _lparam: i64,
    ) -> Result<i64, String> {
        Err("this desktop cannot send a message to a window".to_string())
    }
    /// Read the title of a window of the script, or write it.
    fn gui_title(&mut self, _handle: u64, _setting: Option<&str>) -> Result<String, String> {
        Err("this desktop cannot say the title of a window of the script".to_string())
    }
    /// Position/resize script window (`w`/`h`/`x`/`y`; omitted fields keep current values, v1.1.37.02 `Gui.htm`).
    fn gui_place(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
    ) -> Result<(), String> {
        Err("this desktop cannot place the window of the script".to_string())
    }
    /// Flash a script `Gui` window's title bar / taskbar button.
    fn gui_flash(&mut self, _handle: u64, _blink: bool) -> Result<(), String> {
        Err(
            "Gui cannot flash the window: this tree does not carry that part of the window yet."
                .to_string(),
        )
    }
    /// Toggle always-on-top on a window; errors if unsupported.
    fn set_always_on_top(&mut self, _window: &WindowInfo, _on: bool) -> Result<(), String> {
        Err("this desktop cannot put a window above the others".to_string())
    }
    /// Enable a window of the machine, or disable it.
    ///
    /// The window of the v1 that is disabled stops answering to the mouse
    /// and to the keyboard, and the one that is enabled answers again.
    fn set_window_enabled(&mut self, _window: &WindowInfo, _on: bool) -> Result<(), String> {
        Err("this desktop cannot enable or disable a window".to_string())
    }
    /// Change the state of an external window (`"activate"`, `"minimize"`,
    /// `"maximize"`, `"restore"`, `"close"`).
    ///
    /// Returns `Ok(true)` if the desktop handled the external window, or
    /// `Ok(false)` when unsupported so callers preserve their default behavior.
    fn set_window_state(
        &mut self,
        _window: &WindowInfo,
        _state: &str,
    ) -> Result<bool, String> {
        Ok(false)
    }
    /// Move a window of the machine, and change its size.
    ///
    /// The place and the size are the ones of the machine: the pixels.
    fn move_window(
        &mut self,
        _window: &WindowInfo,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
    ) -> Result<(), String> {
        Err("this desktop cannot move a window".to_string())
    }
    /// The transparency of a window of the machine: the alpha of it.
    ///
    /// The alpha is a number from 0 to 255, and the window becomes
    /// layered before the alpha is written.
    fn set_window_alpha(&mut self, _window: &WindowInfo, _alpha: i64) -> Result<(), String> {
        Err("this desktop cannot change the transparency of a window".to_string())
    }
    /// Bring a window of the machine to the front, and give it the focus.
    fn activate_window(&mut self, _window: &WindowInfo) -> Result<(), String> {
        Err("this desktop cannot bring a window to the front".to_string())
    }
    /// Give a window of the machine another title.
    ///
    /// The v1: the `WinSetTitle` renames the window that its criteria
    /// name, and it says nothing when the window is not there.
    fn set_window_title(&mut self, _window: &WindowInfo, _title: &str) -> Result<(), String> {
        Err("this desktop cannot give a window another title".to_string())
    }
    /// Minimize all desktop windows (`undo = false`) or undo (`undo = true`).
    fn minimize_all_windows(&mut self, _undo: bool) -> Result<(), String> {
        Ok(())
    }
    /// Select a menu bar item path (e.g. `["File", "Open"]` or `["1&", "2&"]`) on a window HWND.
    fn window_menu_select(&mut self, _window_hwnd: u64, _items: &[String]) -> Result<(), String> {
        Err("this desktop cannot select an item of a window menu".to_string())
    }
    /// Set window clipping region (`None` restores default window shape).
    fn set_window_region(
        &mut self,
        _window: &WindowInfo,
        _region: &WindowRegion,
    ) -> Result<(), String> {
        Err("this desktop cannot give a region to a window".to_string())
    }
}

/// Supertrait combining [`WindowsRead`] and [`WindowsChange`].
pub trait Windows: WindowsRead + WindowsChange {}



/// The processes of the desktop.
pub trait Processes {
    /// Run a command; return its exit code, stdout and stderr.
    fn run(&mut self, command: &str, window: &str) -> Result<(i32, String, String), String>;

    /// Run a command and answer the pid of the process too.
    ///
    /// The `Run` with the variable that takes the pid uses this. A
    /// desktop that cannot say the pid answers zero.
    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        let (code, stdout, stderr) = self.run(command, window)?;
        Ok((code, stdout, stderr, 0))
    }

    /// Spawn a process without waiting and return its PID (v1.1.37.02 `Run`).
    fn launch(&mut self, _command: &str, _working_dir: &str) -> Result<u32, String> {
        Err("this desktop cannot launch a program".to_string())
    }

    /// Launch a program without waiting for it, with the window of it shown
    /// the way the options of a `Run` say (`Min`, `Max`, `Hide`); return the
    /// pid of it.
    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        self.launch(command, working_dir)
    }

    /// Launch a program and wait for it, with the window of it shown the way
    /// the options say; return the pid of it, the code and what it wrote.
    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.run_and_wait(command, working_dir)
    }

    /// Spawn a process and wait for exit; returns `(pid, exit_code, stdout)` (v1.1.37.02 `RunWait`).
    fn run_and_wait(
        &mut self,
        _command: &str,
        _working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        Err("this desktop cannot launch a program".to_string())
    }

    /// Configure credentials for subsequent `Run` / `RunWait` calls (`RunAs`).
    /// Passing an empty `user` clears stored credentials back to the current user.
    fn set_run_as(&mut self, _user: &str, _password: &str, _domain: &str) -> Result<(), String> {
        Ok(())
    }

    /// Read environment variable; `None` if unset (`Some("")` if set and empty, v1.1.37.02).
    fn env_get(&mut self, _name: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot read the environment".to_string())
    }

    /// Set an environment variable; answer what it was set to.
    fn env_set(&mut self, _name: &str, _value: &str) -> Result<String, String> {
        Err("this desktop cannot write the environment".to_string())
    }

    /// All environment variables as `(name, value)` pairs (AHK_H `GetEnv`).
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Err("this desktop cannot read the environment".to_string())
    }

    /// Format OS error message text for `code` (AHK_H `ErrorMessage`).
    fn the_message_of_the_system(&mut self, _code: u32) -> Result<String, String> {
        Err("this desktop cannot read the message table of the system".to_string())
    }

    // -- processes (v2.0.19: `None` means current process; missing PID returns 0, never Err) --

    /// The pid of a process, and zero when there is no such process.
    fn process_exist(&mut self, _which: Option<&str>) -> Result<u32, String> {
        Err("this desktop cannot read the processes of the machine".to_string())
    }

    /// Executable basename of a process, or `None` if absent (`TargetError: Target process not found.`).
    fn process_name(&mut self, _which: Option<&str>) -> Result<Option<String>, String> {
        Err("this desktop cannot read the processes of the machine".to_string())
    }

    /// The full path of the executable of a process.
    ///
    /// `None` is a process that is not there, which the caller says with the
    /// words of the dialect.
    fn process_path(&mut self, _which: Option<&str>) -> Result<Option<String>, String> {
        Err("this desktop cannot read the processes of the machine".to_string())
    }

    /// The pid of the parent of a process, and zero when there is no such
    /// process.
    fn process_parent(&mut self, _which: Option<&str>) -> Result<u32, String> {
        Err("this desktop cannot read the processes of the machine".to_string())
    }

    /// Close a process: answer the pid that was closed, and zero when the
    /// process was not there or could not be closed.
    fn process_close(&mut self, _which: &str) -> Result<u32, String> {
        Err("this desktop cannot close a process of the machine".to_string())
    }

    /// Wait for process to exist; returns PID or `0` on timeout (`None` waits forever).
    fn process_wait(&mut self, _which: &str, _timeout: Option<f64>) -> Result<u32, String> {
        Err("this desktop cannot wait for a process of the machine".to_string())
    }

    /// Wait for process to exit (v2.0.19: `0` if absent/exited, PID on timeout).
    fn process_wait_close(&mut self, _which: &str, _timeout: Option<f64>) -> Result<u32, String> {
        Err("this desktop cannot wait for a process of the machine".to_string())
    }

    /// Set process priority (`Low`/`BelowNormal`/`Normal`/`AboveNormal`/`High`/`Realtime`); returns PID or `None` if absent.
    fn process_set_priority(
        &mut self,
        _priority: &str,
        _which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        Err("this desktop cannot set the priority of a process".to_string())
    }

    /// Kill a process.
    ///
    /// The answer is a failure with the reason when the machine cannot do
    /// it: a process that is not killed is never reported as killed.
    fn kill_a_process(&mut self, _pid: u32) -> Result<(), String> {
        Err("this desktop cannot kill a process".to_string())
    }

    fn the_state_of_a_process(&mut self, _pid: u32) -> Result<Option<ProcessState>, String> {
        Err("this desktop cannot say the state of a process".to_string())
    }

    /// Hold an OS process handle so exit status remains readable after termination.
    fn open_process(&mut self, _pid: u32) -> Result<Option<i64>, String> {
        Err("this desktop cannot keep a handle of a process".to_string())
    }

    /// Query process state from a handle returned by `open_process`.
    fn the_state_of_a_process_handle(&mut self, _handle: i64) -> Result<ProcessState, String> {
        Err("this desktop cannot say the state of a process".to_string())
    }

    /// Release a handle that `open_process` answered.
    fn close_process(&mut self, _handle: i64) -> Result<(), String> {
        Err("this desktop cannot keep a handle of a process".to_string())
    }

    /// Command line of `pid`, or `None` if absent (AHK_H `GetProcessParameter`).
    fn process_command_line(&mut self, _pid: u32) -> Result<Option<String>, String> {
        Err("this desktop cannot read the command line of a process".to_string())
    }

    /// The working directory of a process, and `None` when the machine
    /// has no such process.
    fn process_working_dir(&mut self, _pid: u32) -> Result<Option<String>, String> {
        Err("this desktop cannot read the working directory of a process".to_string())
    }

    /// Start a program with a text on its standard input and wait for
    /// it; return the pid, the code of the exit and what it wrote.
    fn run_with_stdin(
        &mut self,
        _program: &str,
        _arguments: &[String],
        _standard_input: &str,
        _working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        Err("this desktop cannot launch a program".to_string())
    }

    /// Spawn a process with `stdin` data without waiting; returns its PID.
    fn launch_with_stdin(
        &mut self,
        _program: &str,
        _arguments: &[String],
        _standard_input: &str,
        _working_dir: &str,
    ) -> Result<u32, String> {
        Err("this desktop cannot launch a program".to_string())
    }

    /// Execute a raw binary image and return its PID (AHK_H `BinRun`).
    fn run_binary(
        &mut self,
        _image: &[u8],
        _arguments: &[String],
        _hide: bool,
        _host_exe: Option<&str>,
    ) -> Result<u32, String> {
        Err("this desktop cannot run an in-memory binary image".to_string())
    }

    // -- KeySharp v0.0.0.19 inter-script IPC (codec in `crate::script_message`) --

    /// The PID of the process that runs this script.
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        Err("this desktop cannot say the process it runs in".to_string())
    }

    /// Opaque OS process start timestamp used to guard against PID reuse (`0` if unavailable).
    fn the_process_start_ticks(&mut self, _pid: u32) -> Result<i64, String> {
        Err("this desktop cannot say when a process started".to_string())
    }

    /// Start listening for KeySharp inter-script IPC messages (failure leaves script unreachable).
    fn start_script_endpoint(&mut self, _script_full_path: &str) -> Result<(), String> {
        Err("this desktop cannot listen for the messages of a script".to_string())
    }

    /// Stop listening and take the socket of this script away.
    fn stop_script_endpoint(&mut self) {}

    /// The scripts answering now, oldest first, including this one.
    fn the_running_scripts(&mut self) -> Result<Vec<ScriptPeer>, String> {
        Err("this desktop cannot find the running scripts".to_string())
    }

    /// The identity of the script answering at a PID, and `None` when no
    /// script answers there.
    fn the_script_peer(&mut self, _pid: u32) -> Result<Option<ScriptPeer>, String> {
        Err("this desktop cannot ask a script for its identity".to_string())
    }

    /// Start an async IPC request (poll via `poll_script_request`; `timeout == 0` waits while target lives).
    fn begin_script_request(
        &mut self,
        _pid: u32,
        _expected_ticks: i64,
        _frame: Vec<u8>,
        _timeout_ms: u64,
    ) -> Result<u64, String> {
        Err("this desktop cannot send a message to a script".to_string())
    }

    /// The state of a request begun with `begin_script_request`.
    fn poll_script_request(&mut self, _handle: u64) -> ScriptRequestState {
        ScriptRequestState::Failed("this desktop cannot send a message to a script".to_string())
    }

    /// Give up on a request: the answer, when it comes, is dropped.
    fn cancel_script_request(&mut self, _handle: u64) {}

    /// The messages waiting for the callbacks of this script, in the
    /// order they arrived. Each one is answered with `reply_script_message`.
    fn take_script_messages(&mut self) -> Vec<ScriptMessage> {
        Vec::new()
    }

    /// Answer a message: the frame is the one the codec built, or the
    /// single `EMPTY` byte when no callback answered.
    fn reply_script_message(&mut self, _id: u64, _frame: Vec<u8>) {}

    /// The reasons of the exit requests other scripts sent, waiting for
    /// the script to end itself with them.
    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        Vec::new()
    }
}

/// A running script, as the endpoint of the machine answers it.
#[derive(Debug, Clone)]
pub struct ScriptPeer {
    /// The PID of the process.
    pub pid: u32,
    /// The full path of the script, the `A_ScriptFullPath` of it.
    pub full_path: String,
    /// The start ticks of the process: the identity of the original one.
    pub start_ticks: i64,
    /// The path of the script file, as the script itself names it.
    pub script_path: String,
}

/// A message waiting for the callbacks of this script.
#[derive(Debug, Clone)]
pub struct ScriptMessage {
    /// The number that answers it, given by the endpoint.
    pub id: u64,
    /// Whether the payload is bytes and not text.
    pub binary: bool,
    /// The bytes of the message.
    pub payload: Vec<u8>,
    /// The PID of the sender.
    pub sender_pid: u32,
    /// The start ticks of the sender's process.
    pub sender_ticks: i64,
    /// The full path of the sender's script.
    pub sender_path: String,
}

/// The state of a request to another script.
#[derive(Debug, Clone)]
pub enum ScriptRequestState {
    /// The answer has not come yet.
    Pending,
    /// The reply frame, as the codec reads it.
    Answered(Vec<u8>),
    /// The timeout ran out before the answer came.
    TimedOut,
    /// The original process is not running: it ended, or its PID was
    /// reused by another process.
    TargetGone,
    /// The exchange failed for another reason.
    Failed(String),
}

/// Shortcut fields: `(target, dir, args, description, icon, icon_number, run_state)`.
pub type TheShortcut = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

/// The files of the desktop.
pub trait Files {
    /// Create a platform shortcut even if the target does not exist (v2.0.19/v2.0.33; `icon_number` is 1-based).
    #[allow(clippy::too_many_arguments)]
    fn create_shortcut(
        &mut self,
        _target: &str,
        _shortcut: &str,
        _working_directory: &str,
        _arguments: &str,
        _description: &str,
        _icon: &str,
        _shortcut_key: &str,
        _icon_number: i64,
        _run_state: i64,
    ) -> Result<(), String> {
        Err("this desktop cannot create a shortcut".to_string())
    }

    /// Empty the trash of the machine.
    ///
    /// Measured on the binary of v2.0.19: `FileRecycleEmpty` answers the
    /// empty text.
    fn empty_the_trash(&mut self) -> Result<(), String> {
        Err("this desktop cannot empty the trash".to_string())
    }

    /// Move a single file to trash (v2.0.19 `FileRecycle`; missing path errors `"Failed"`).
    fn recycle_a_file(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot put a file in the trash".to_string())
    }

    /// Read shortcut fields (v2.0.19/v2.0.33: 1-based `icon_number`, `run_state` in `{1, 3, 7}`).
    /// `.desktop` files leave icon number and run state empty.
    fn read_shortcut(&mut self, _shortcut: &str) -> Result<TheShortcut, String> {
        Err("this desktop cannot read a shortcut".to_string())
    }

    /// The directory the script is in.
    ///
    /// The name of the directory is a subfolder of the working directory
    /// when it is not an absolute path.
    fn set_working_directory(&mut self, _directory: &str) -> Result<String, String> {
        Err("this desktop cannot change the working directory".to_string())
    }

    /// List entries matching `pattern` (`R` recurse, `D` dirs only, `A` files and dirs).
    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Err("this desktop cannot list the files of a directory".to_string())
    }

    /// Startup working directory (unaffected by later `SetWorkingDir`).
    fn initial_working_directory(&mut self) -> Result<String, String> {
        Err("this desktop cannot say where the run started".to_string())
    }

    /// The directory the script runs in.
    fn working_directory(&mut self) -> Result<String, String> {
        Err("this desktop cannot tell where the script runs".to_string())
    }

    /// The lines of a file.
    fn read_file(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Err("this desktop cannot read a file".to_string())
    }

    /// The bytes of a file.
    ///
    /// The read of a file is the bytes of it: the dialect reads them in the
    /// encoding that it asks for, and the machine keeps them as they are.
    fn read_the_bytes_of_a_file(&mut self, _path: &str) -> Result<Vec<u8>, String> {
        Err("this desktop cannot read a file".to_string())
    }

    /// Canonical OS-cased path (v2.0.19 `A_IconFile` e.g. `"C:\WINDOWS\System32\SHELL32.dll"`).
    fn canonical_path(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot write the canonical form of a path".to_string())
    }

    /// 8.3 short path for every component (preserving `.`/`..`) for `A_LoopFileShortPath`/`ShortName`
    /// (v1.1.37.02, v2.0.33, v2.1-alpha.39). Returns `Err` if unsupported rather than fabricating names.
    fn short_path_of(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot tell the short path of a path".to_string())
    }

    /// Write a file, replacing what was in it; return what was written.
    fn write_file(&mut self, _path: &str, _text: &str) -> Result<String, String> {
        Err("this desktop cannot write a file".to_string())
    }

    /// Append `bytes`, writing encoding BOM `mark` only when creating a new file.
    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Err("this desktop cannot write a file".to_string())
    }

    /// Attributes of the first entry matching wildcard `pattern` (`*`/`?`; `"D"` for dirs only).
    fn attributes_of_the_pattern(
        &mut self,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Err("this desktop cannot look for a file".to_string())
    }

    /// Take a file away.
    fn delete_file(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot delete a file".to_string())
    }

    /// Make a directory.
    fn create_dir(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot make a directory".to_string())
    }

    /// Take a directory away.
    ///
    /// The flag asks for the folder with the contents of it: v2 has the
    /// option, and without it a folder that is not empty stays.
    fn dir_delete(&mut self, _path: &str, _recurse: bool) -> Result<String, String> {
        Err("this desktop cannot delete a directory".to_string())
    }

    /// Open a file and answer the handle of it.
    ///
    /// The mode is the way AutoHotkey spells it: `r`, `w`, `a` or `rw`.
    fn open_file(&mut self, _path: &str, _mode: &str) -> Result<i64, String> {
        Err("this desktop cannot open a file".to_string())
    }

    /// Open a file with the OS default handler (v2.0.33 `Edit`).
    fn open_with_the_default_program(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot open a file with the program of the machine".to_string())
    }

    /// Open a file in the machine's editor (verb "edit" on Windows).
    fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
        self.open_with_the_default_program(path)
    }

    /// The bytes of an open file, at a place in it.
    fn read_file_at(&mut self, _handle: i64, _pos: i64, _count: i64) -> Result<Vec<u8>, String> {
        Err("this desktop cannot read a file".to_string())
    }

    /// Write bytes to an open file, at a place in it; answer how many
    /// were written.
    fn write_file_at(&mut self, _handle: i64, _pos: i64, _bytes: &[u8]) -> Result<usize, String> {
        Err("this desktop cannot write a file".to_string())
    }

    /// How big an open file is.
    fn file_size(&mut self, _handle: i64) -> Result<i64, String> {
        Err("this desktop cannot tell how big a file is".to_string())
    }

    /// Resize (truncate or extend with zeros) an open file.
    fn set_file_length(&mut self, _handle: i64, _size: i64) -> Result<(), String> {
        Err("this desktop cannot resize a file".to_string())
    }

    /// How big a file is, in the bytes of it.
    ///
    /// The answer is the size of the file and not the size of a folder: the
    /// machine gives the size of a folder as zero.
    fn the_size_of_a_file(&mut self, _path: &str) -> Result<i64, String> {
        Err("this desktop cannot tell how big a file is".to_string())
    }

    /// Close an open file.
    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Err("this desktop cannot close a file".to_string())
    }

    /// Take a copy of a file.
    fn copy_file(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
        Err("this desktop cannot copy a file".to_string())
    }

    /// Move a file.
    fn move_file(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
        Err("this desktop cannot move a file".to_string())
    }

    /// Take a copy of a folder and of everything in it.
    fn copy_dir(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
        Err("this desktop cannot copy a folder".to_string())
    }

    /// Move a folder (`FileMoveDir`, v1.1.37.02 `script_autoit.cpp` `Util_CopyDir`).
    /// `mode`: `0` no overwrite, `1` overwrite/move into existing, `2` merge contents.
    fn move_dir_of_the_v1(
        &mut self,
        from: &str,
        to: &str,
        overwrite_mode: u8,
    ) -> Result<String, String> {
        self.move_dir(from, to, overwrite_mode == 1 || overwrite_mode == 2)
    }

    fn move_dir(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
        Err("this desktop cannot move a folder".to_string())
    }

    /// The attributes of a file.
    fn file_attributes(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Err("this desktop cannot read the attributes of a file".to_string())
    }

    /// Change the attributes of a file.
    fn set_file_attributes(
        &mut self,
        _path: &str,
        _attributes: &[String],
    ) -> Result<String, String> {
        Err("this desktop cannot change the attributes of a file".to_string())
    }

    /// The times of a file: when it was made, when it was changed, when it
    /// was read.
    fn file_times(&mut self, _path: &str) -> Result<(i64, i64, i64), String> {
        Err("this desktop cannot read the times of a file".to_string())
    }

    /// Change the times of a file.
    ///
    /// A time of nothing is a time that does not change.
    fn set_file_times(
        &mut self,
        _path: &str,
        _created: Option<i64>,
        _modified: Option<i64>,
        _accessed: Option<i64>,
    ) -> Result<String, String> {
        Err("this desktop cannot change the times of a file".to_string())
    }

    /// The value of a key of an ini file.
    fn ini_read(
        &mut self,
        _path: &str,
        _section: &str,
        _key: &str,
        _default: &str,
    ) -> Result<String, String> {
        Err("this desktop cannot read an ini file".to_string())
    }

    /// Write a key of an ini file.
    fn ini_write(
        &mut self,
        _path: &str,
        _section: &str,
        _key: &str,
        _value: &str,
    ) -> Result<String, String> {
        Err("this desktop cannot write an ini file".to_string())
    }

    /// Write an INI key with explicit encoding (v1.1.37.02 creates missing files in Unicode).
    fn ini_write_in(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
        _encoding: &str,
        _ending: &str,
    ) -> Result<String, String> {
        self.ini_write(path, section, key, value)
    }

    /// Take a key of an ini file away.
    fn ini_delete(&mut self, _path: &str, _section: &str, _key: &str) -> Result<String, String> {
        Err("this desktop cannot write an ini file".to_string())
    }

    /// Empty recycle bin/trash (optional `drive`; unified trash ignores it).
    fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
        Err("this desktop has no trash to empty".to_string())
    }

    /// Recycle path/pattern (v2.0.19: missing literal path throws `"Failed"`; empty glob succeeds).
    fn recycle(&mut self, _pattern: &str) -> Result<(), String> {
        Err("this desktop has no trash to recycle a file into".to_string())
    }

    /// Make an empty temporary file, and answer its full path.
    ///
    /// Measured on the documentation of KeySharp:
    /// `FileCreateTemp()` makes the file and answers where it is.
    fn create_temp_file(&mut self) -> Result<String, String> {
        Err("this desktop cannot make a temporary file".to_string())
    }

    /// Canonical full path for a file (KeySharp `FileFullPath`).
    fn full_path(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot say the full path of a file".to_string())
    }

    /// Whether a PE resource exists (AHK_H `ResExist`/`ResGet`; `language: None` uses file language).
    fn resource_exists(
        &mut self,
        _path: &str,
        _name: &TheNameOfAResource,
        _kind: &TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<bool, String> {
        Err("this desktop cannot read the resources of a file".to_string())
    }

    /// The bytes of a resource of an executable file, or the reason why
    /// there are none: the file is no module the machine can load, or the
    /// module has no resource of that name and kind.
    fn resource_read(
        &mut self,
        _path: &str,
        _name: &TheNameOfAResource,
        _kind: &TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<TheResourceOfAFile, String> {
        Err("this desktop cannot read the resources of a file".to_string())
    }

    /// Write or delete (empty bytes) a PE resource; returns `false` if file cannot be opened for update.
    fn resource_write(
        &mut self,
        _path: &str,
        _name: &TheNameOfAResource,
        _kind: &TheNameOfAResource,
        _language: u16,
        _data: Option<&[u8]>,
    ) -> Result<bool, String> {
        Err("this desktop cannot write the resources of a file".to_string())
    }

    /// Open and immediately discard a PE resource update (AHK_H `ResPutFile` with empty file).
    fn resource_discard(&mut self, _path: &str) -> Result<bool, String> {
        Err("this desktop cannot write the resources of a file".to_string())
    }
}

/// PE resource name or type (AHK_H `ResExist`: numeric -> ID, text -> string).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TheNameOfAResource {
    /// The name as the script wrote it.
    Text(String),
    /// The identifier of the resource.
    Id(u16),
}

/// What the reading of a resource of a file answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TheResourceOfAFile {
    /// The file is no module the machine could load.
    NoFile,
    /// The module is there, and it has no resource of that name and kind.
    NoResource,
    /// The bytes of the resource.
    Bytes(Vec<u8>),
}

/// The clipboard of the desktop.
pub trait Clipboard {
    /// What is on the clipboard.
    fn clipboard_read(&mut self) -> Result<String, String> {
        Err("this desktop cannot read the clipboard".to_string())
    }

    /// Put something on the clipboard.
    fn clipboard_write(&mut self, _text: &str) -> Result<String, String> {
        Err("this desktop cannot write the clipboard".to_string())
    }

    /// Raw multi-format clipboard snapshot (`ClipboardAll`).
    fn clipboard_read_all(&mut self) -> Result<Vec<u8>, String> {
        Err("this desktop cannot read the binary clipboard".to_string())
    }

    /// Put the bytes of every format back on the clipboard.
    fn clipboard_write_all(&mut self, _data: &[u8]) -> Result<(), String> {
        Err("this desktop cannot write the binary clipboard".to_string())
    }

    /// Safely read process memory bytes for `ClipboardAll(address, size)` (errors on unreadable region).
    fn read_memory(&mut self, _address: i64, _size: i64) -> Result<Vec<u8>, String> {
        Err("this desktop cannot read the memory of the process".to_string())
    }
}

/// Optional backend-owned timers (runtime executes callbacks between statements).
pub trait Timers {
    /// Whether the desktop takes the timers of the script over.
    fn takes_over_timers(&mut self) -> bool {
        false
    }

    /// True while a script/tray menu is open; suppresses timers (v1.1.37.02 `script2.cpp:5529-5535`).
    fn the_menu_is_visible(&mut self) -> bool {
        false
    }
}

/// The hotkeys of the desktop.
pub trait Hotkeys {
    /// Register a hotkey, spelled the way the script spells it.
    fn register_hotkey(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot register a hotkey".to_string())
    }

    /// Register a hotkey, optionally forcing hook routing (e.g. when `#HotIf` applies).
    fn register_hotkey_ex(&mut self, name: &str, force_hook: bool) -> Result<String, String> {
        let _ = force_hook;
        self.register_hotkey(name)
    }

    /// Take pending hook candidate hotkeys waiting for synchronous `#HotIf` evaluation.
    fn pending_hotif_check(&mut self) -> Option<Vec<String>> {
        None
    }

    /// Supply the synchronous `#HotIf` decision `Some((matched_name, should_suppress))` or `None`.
    fn complete_hotif_check(&mut self, _decision: Option<(String, bool)>) {}

    /// Install or uninstall the keyboard hook (`InstallKeybdHook` / `#InstallKeybdHook`).
    fn install_keybd_hook(&mut self, _install: bool, _force: bool) -> Result<(), String> {
        Ok(())
    }

    /// Install or uninstall the mouse hook (`InstallMouseHook` / `#InstallMouseHook`).
    fn install_mouse_hook(&mut self, _install: bool, _force: bool) -> Result<(), String> {
        Ok(())
    }

    /// Name of the physical key pressed immediately before the current/most recent one (`A_PriorKey`).
    fn prior_key(&self) -> Option<String> {
        None
    }

    /// Take a hotkey away.
    fn unregister_hotkey(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot register a hotkey".to_string())
    }

    /// The hotkeys that are registered.
    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        Err("this desktop cannot list the hotkeys".to_string())
    }

    /// Next fired hotkey name since last poll.
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        Err("this desktop cannot watch the keyboard".to_string())
    }

    /// True if the input hook swallows the hotstring trigger key (so backspacing excludes it).
    fn the_hook_takes_the_key_of_a_hotstring(&mut self) -> bool {
        false
    }

    /// Block up to `timeout` ms for a desktop event; returns `true` if one arrived.
    fn wait_for_event(&mut self, _timeout: u64) -> Result<bool, String> {
        Err("this desktop cannot wait for an event".to_string())
    }
}

/// Detached GUI/hotkey event pump returned by [`WindowsRead::prepare_gui_events`].
pub type GuiEventsRunner = Box<dyn FnOnce() -> Result<Vec<String>, String>>;

/// Detached popup menu loop runner returned by [`WindowsChange::prepare_menu_show`].
pub type MenuShowRunner = Box<dyn FnOnce() -> Result<Option<usize>, String>>;

/// Detached native FFI runner returned by [`Native::prepare_native_call`] and
/// [`Native::prepare_native_call_at`].
pub type NativeCallRunner = Box<dyn FnOnce(&mut NativeCall) -> Result<NativeResult, NativeFailure>>;

/// Native library call capability (`DllCall` bridge; crate `ahk` performs no FFI).
pub trait Native {
    /// Prepare a detached native library call so `&mut self` is not held
    /// across FFI execution and `CallbackCreate` re-entry.
    fn prepare_native_call(
        &mut self,
        _call: &mut NativeCall,
    ) -> Option<Result<NativeCallRunner, NativeFailure>> {
        None
    }

    /// Prepare a detached native call by address so `&mut self` is not held
    /// across FFI execution and `CallbackCreate` re-entry.
    fn prepare_native_call_at(
        &mut self,
        _address: u64,
        _call: &mut NativeCall,
    ) -> Option<Result<NativeCallRunner, NativeFailure>> {
        None
    }

    /// The call of a function of a library.
    fn call_native(&mut self, _call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        Err(NativeFailure::invalid(
            "this desktop cannot make a native call.",
        ))
    }

    /// A call to an address of the machine: `DllCall` of a number (the
    /// callback of `CallbackCreate`, say) calls the place itself, and not
    /// a library that carries the function.
    fn call_native_at(
        &mut self,
        _address: u64,
        _call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        Err(NativeFailure::invalid(
            "this desktop cannot make a native call.",
        ))
    }

    /// Preload a library (`#DllLoad`): a call that names only the function
    /// may find it among the loaded libraries.
    fn load_library(&mut self, _name: &str) -> Result<(), String> {
        Err("this desktop cannot load a library.".to_string())
    }

    /// Check whether a function exists in an already-loaded library (AHK_H `DynaCall`,
    /// v2-H `lib/DllCall.cpp:1352-1373`, v1-H `script2.cpp:13679-13686`). Does **not** load the library.
    fn the_function_of_a_library_is_found(
        &mut self,
        _library: &str,
        _function: &str,
    ) -> Result<bool, String> {
        Err("this desktop cannot look a function of a library up.".to_string())
    }

    /// `CallbackCreate`: a callable address that runs the function when the
    /// machine calls it. A desktop with no native callbacks refuses.
    fn create_callback(
        &mut self,
        _func: &crate::runtime::Value,
        _param_count: usize,
    ) -> Result<u64, String> {
        Err("this desktop cannot create a native callback.".to_string())
    }

    /// `CallbackFree`: release a callback address.
    fn free_callback(&mut self, _address: u64) {}

    /// Read up to `length` readable bytes at `address` (stops at end of readable region; used by v1 `StrGet`).
    fn the_bytes_of_the_memory(&mut self, _address: u64, _length: usize) -> Option<Vec<u8>> {
        None
    }

    /// Write bytes into the memory of the machine at an address.
    ///
    /// The answer is whether the bytes were written: a desktop that cannot
    /// write into the memory of its machine says that it did not.
    fn the_memory_is_written(&mut self, _address: u64, _bytes: &[u8]) -> bool {
        false
    }

    /// Allocate executable memory for AHK_H `MCodeH` (deduplicated per identical byte slice).
    fn the_code_is_placed(&mut self, _bytes: &[u8]) -> Result<u64, String> {
        Err("this desktop does not hold the code of a script.".to_string())
    }
}

/// The answer of a member of an object of the COM.
#[derive(Clone, Debug, PartialEq)]
pub enum ComAnswer {
    /// Nothing: the member had no value.
    Empty,
    /// A boolean (`VT_BOOL`): `-1` (`VARIANT_TRUE`) in v1/h1, `1` in v2/v2.1/h2/ks.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// Another object: the pointer and its kind.
    Object { pointer: u64, kind: i64 },
    /// A COM safe array (`VT_ARRAY | elem_vt`).
    Array {
        /// The full `VARTYPE` including `VT_ARRAY` (`0x2000`), e.g. `0x200C` (`VT_ARRAY | VT_VARIANT`).
        kind: i64,
        /// Native `SAFEARRAY*` pointer (or `0` when synthesized without one).
        pointer: u64,
        /// Per-dimension `(lbound, count)` pairs in 1-based dimension order.
        dims: Vec<(i64, usize)>,
        /// Flattened elements in row-major order.
        items: Vec<ComAnswer>,
    },
}

/// What the script is doing with the member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberWhat {
    /// Reading a property.
    Get,
    /// Writing a property.
    Set,
    /// Calling a method.
    Call,
}

/// Opaque COM object handle `(pointer, VARTYPE)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComObject {
    /// The pointer of the object.
    pub pointer: u64,
    /// The kind of the value: the `VARTYPE` of v2.
    pub kind: i64,
}

/// One item of a key of the registry, as the `Loop, Reg` of the v1 reads
/// it: the `A_LoopRegName`, the `A_LoopRegType`, the `A_LoopRegKey`, the
/// `A_LoopRegSubKey` and the `A_LoopRegTimeModified`.
#[derive(Clone, Debug, Default)]
pub struct TheRegEntry {
    /// The name of the value or of the subkey.
    pub name: String,
    /// "KEY" for a subkey, and the `REG_*` kind for a value.
    pub kind: String,
    /// The root of the key, spelled whole: "HKEY_CURRENT_USER".
    pub root: String,
    /// The key that is enumerated, without the root of it.
    pub subkey: String,
    /// The time the subkey was written last, `YYYYMMDDHH24MISS`; a value
    /// has none.
    pub modified: String,
}

/// A value that goes into the COM of the machine.
#[derive(Clone, Debug, PartialEq)]
pub enum ComValue {
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// The pointer of an object.
    Pointer(u64),
}

/// Fired COM event dispatched to `<prefix><member>`.
#[derive(Clone, Debug, PartialEq)]
pub struct ComEvent {
    /// The name of the event: the prefix and the name of the member.
    pub name: String,
    /// The pointer of the object that fired the event.
    pub object: u64,
    /// The kind of the value of the object: the `VARTYPE` of v2.
    pub kind: i64,
    /// The arguments of the event.
    pub arguments: Vec<ComValue>,
}

/// Win32 COM capability (v2.0.33 `script_com.cpp`: ProgID/CLSID, IID defaulting to `IDispatch`).
pub trait Com {
    /// Instantiate COM class by ProgID/CLSID (`IID` defaults to `IDispatch`).
    fn com_object_of_the_class(
        &mut self,
        _class: &str,
        _interface: Option<&str>,
    ) -> Result<ComObject, String> {
        Err(
            "the COM objects are a thing of Windows, and this runtime does not carry them."
                .to_string(),
        )
    }

    /// The object that a program of the machine has running.
    fn com_object_of_the_running(&mut self, _class: &str) -> Result<ComObject, String> {
        Err("(0x800401F3) Invalid class string".to_string())
    }

    /// Instantiate unregistered COM class from a loaded DLL handle (AHK_H `ComObjDll`).
    fn com_object_of_the_dll(
        &mut self,
        _module: u64,
        _class: &str,
        _interface: Option<&str>,
    ) -> Result<ComObject, String> {
        Err(
            "this platform has no COM: there is no dll of the machine to ask for an object"
                .to_string(),
        )
    }

    /// The object that the machine gives for a name.
    ///
    /// The name is a moniker of the machine: the text of a `CLSID`, or
    /// the name of a file, or the name of an object that is running.
    fn com_object_of_the_name(&mut self, _name: &str) -> Result<ComObject, String> {
        Err("(0x80070057) The parameter is incorrect.".to_string())
    }

    /// Another interface of the same object.
    fn com_object_is_queried(
        &mut self,
        _object: &ComObject,
        _interface: &str,
    ) -> Result<ComObject, String> {
        Err(
            "this platform has no COM: there is no object model for an interface to be asked of"
                .to_string(),
        )
    }

    /// Query COM type info (`"Name"`, `"IID"`, `"Class"`, `"CLSID"`).
    fn com_type_of_the_object(
        &mut self,
        _object: &ComObject,
        _what: &str,
    ) -> Result<String, String> {
        Err(
            "this platform has no COM: there is no object model for a class to be asked of"
                .to_string(),
        )
    }

    /// Wrap a typed COM `VARTYPE` value.
    fn com_value_is_made(&mut self, _kind: i64, _value: ComValue) -> Result<ComObject, String> {
        Err(
            "the COM objects are a thing of Windows, and this runtime does not carry them."
                .to_string(),
        )
    }

    /// The count of a COM pointer, one more: the `ObjAddRef` of the v1.
    fn com_pointer_is_counted(&mut self, _pointer: u64) -> Result<u64, String> {
        Err(
            "the COM objects are a thing of Windows, and this runtime does not carry them."
                .to_string(),
        )
    }

    /// The count of a COM pointer, one less: the `ObjRelease` of the v1.
    fn com_pointer_is_released(&mut self, _pointer: u64) -> Result<u64, String> {
        Err(
            "the COM objects are a thing of Windows, and this runtime does not carry them."
                .to_string(),
        )
    }

    /// The write of the default member of the object: the `obj := value`
    /// of the v1, the `DISPID_VALUE` of the COM.
    fn com_default_is_written(&mut self, _object: &ComObject, _value: ComValue) -> Result<(), String> {
        Err(
            "the COM objects are a thing of Windows, and this runtime does not carry them."
                .to_string(),
        )
    }

    /// Invoke a COM method by vtable index.
    fn com_method_is_called(
        &mut self,
        _object: &ComObject,
        _index: usize,
        _arguments: &mut [NativeArg],
        _returns: NativeType,
        _failure_is_an_error: bool,
    ) -> Result<NativeResult, crate::dll::NativeFailure> {
        Err(crate::dll::NativeFailure::invalid(
            "this platform has no COM: there is no object model behind the call of a method",
        ))
    }

    /// Subscribe to COM object events using handler prefix `<prefix><member>`.
    fn com_object_is_connected(
        &mut self,
        _object: &ComObject,
        _prefix: &str,
    ) -> Result<(), String> {
        Err(
            "the events of a COM object are a sink that this runtime does not carry: the script cannot be called back by the machine."
                .to_string(),
        )
    }

    /// Pump queued COM apartment events, waiting up to `wait_ms`.
    fn com_events_are_taken(&mut self, _wait_ms: u64) -> Vec<ComEvent> {
        Vec::new()
    }

    /// Prepare a detached COM message pump so `&mut self` is released before
    /// pumping events that may re-enter `Runtime`.
    fn prepare_com_events_pump(&mut self, _wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        None
    }

    /// Drain queued COM events after `prepare_com_events_pump` completes.
    fn drain_com_events(&mut self) -> Vec<ComEvent> {
        Vec::new()
    }

    /// Enumerate items of a COM `IDispatch` object via `DISPID_NEWENUM` (`IEnumVARIANT`).
    ///
    /// Returns `Ok(Some(items))` of `(value, vartype)` pairs when the object
    /// exposes `_NewEnum`, or `Ok(None)` when it is not enumerable.
    fn com_enum_items(
        &mut self,
        _object: &ComObject,
    ) -> Result<Option<Vec<(ComAnswer, i64)>>, String> {
        Ok(None)
    }

    /// A member of an object of the COM, got, set or called.
    ///
    /// The member is named by the script, and the machine turns the name
    /// into its number and answers with the value of the `VARIANT`.
    fn com_member(
        &mut self,
        _object: &ComObject,
        _what: MemberWhat,
        _name: &str,
        _arguments: &[ComValue],
    ) -> Result<ComAnswer, String> {
        Err(
            "this platform has no COM: there is no object model for a member to be asked of"
                .to_string(),
        )
    }
}

/// The pictures of the desktop.
///
/// A picture is an image of the machine, and the machine is the one
/// that reads it: a desktop that does not read the images says so.
pub trait Pictures {
    /// Load a picture handle (`None` returns `0` in v2).
    fn load_picture(
        &mut self,
        _filename: &str,
        _options: &PictureOptions,
    ) -> Result<Option<u32>, String> {
        Err("the picture is read by the desktop, and this desktop does not read the images of the machine.".to_string())
    }

    /// Look for a picture on the screen.
    fn image_search(
        &mut self,
        _x1: i64,
        _y1: i64,
        _x2: i64,
        _y2: i64,
        _image: &Image,
        _options: &ImageOptions,
    ) -> Result<ImageSearch, String> {
        Err("the search of a picture is made by the desktop, and this desktop does not read the images of the machine.".to_string())
    }
}

/// The network of the desktop.
///
/// A download is a file that comes from the network, and the network is
/// the machine's: a desktop that does not reach it says so.
pub trait Network {
    /// Fetch a file of the network and write it on the disk.
    ///
    /// The answer is the path of the file that was written.
    fn download(&mut self, _url: &str, _file: &str) -> Result<String, String> {
        Err(
            "the download is made by the desktop, and this desktop does not reach the network."
                .to_string(),
        )
    }

    /// IPv4 interface addresses in OS order (v2.0.19 `SysGetIPAddresses`).
    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        Err("this desktop cannot list the addresses of its interfaces.".to_string())
    }

    /// Send a mail message through the network of the machine.
    ///
    /// A desktop that cannot send a mail says so with the reason: a
    /// message that was not sent is never reported as sent.
    fn send_mail(&mut self, _message: &MailMessage) -> Result<(), String> {
        Err("this desktop cannot send mail".to_string())
    }
}

/// Picture loading options (size and icon index).
#[derive(Clone, Debug, Default)]
pub struct PictureOptions {
    /// The width of the picture, in pixels.
    pub width: Option<i64>,
    /// The height of the picture, in pixels.
    pub height: Option<i64>,
    /// The icon of a file that has many.
    pub icon: Option<i64>,
}

/// The options of a search of the screen for a picture.
#[derive(Clone, Debug, Default)]
pub struct ImageOptions {
    /// How much the colours of the screen may differ from the picture.
    pub variation: i64,
    /// The size the picture is looked for at.
    pub width: Option<i64>,
    pub height: Option<i64>,
    /// The colour of the picture that matches any colour of the screen.
    pub transparent: Option<String>,
}

/// Image search source (file path or `"HBITMAP:*123"` handle).
#[derive(Clone, Debug)]
pub enum Image {
    /// A picture of a file.
    File(String),
    /// A picture that was loaded before.
    Loaded(u32),
}

/// The answer of a search of the screen for a picture.
#[derive(Clone, Debug)]
pub enum ImageSearch {
    /// The picture is not on the screen.
    NotFound,
    /// The picture is on the screen, at this place.
    Found(i64, i64),
    /// The picture could not be loaded.
    NotLoadable,
}

/// Audio device controls (v2.0.33 `lib/sound.cpp`: `""` = default, number = index, text = case-insensitive prefix).
pub trait Sound {
    /// `(playback, recording)` audio device names (v2.0.19 `SoundGetName`).
    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        Err("this desktop cannot tell the names of the sound devices".to_string())
    }

    /// Audio device name lookup (`None` throws `"Component not found."` in v2.0.19).
    fn sound_device_named(&mut self, _device: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot tell the names of the sound devices".to_string())
    }
    /// Volume in `0..=100` for `component` (`""` = master, v2.0.33).
    fn sound_volume(&mut self, _device: &str, _component: &str) -> Result<f64, String> {
        Err("this desktop cannot say the volume of a device".to_string())
    }

    /// Set the volume of a device, as a number between 0 and 100.
    fn sound_set_volume(
        &mut self,
        _device: &str,
        _component: &str,
        _volume: f64,
    ) -> Result<(), String> {
        Err("this desktop cannot set the volume of a device".to_string())
    }

    /// Whether a device is muted.
    fn sound_muted(&mut self, _device: &str, _component: &str) -> Result<bool, String> {
        Err("this desktop cannot say whether a device is muted".to_string())
    }

    /// Mute a device, or unmute it.
    fn sound_set_muted(
        &mut self,
        _device: &str,
        _component: &str,
        _muted: bool,
    ) -> Result<(), String> {
        Err("this desktop cannot mute a device".to_string())
    }

    /// Pointer to audio interface `iid`, or `0` if unsupported/absent (v2.0.19 `SoundGetInterface`).
    fn sound_interface_of_the_device(
        &mut self,
        _device: &str,
        _interface: &str,
    ) -> Result<u64, String> {
        Ok(0)
    }

    /// Play a sound file.
    fn sound_play(&mut self, _path: &str) -> Result<String, String> {
        Err("this desktop cannot play a sound".to_string())
    }

    /// v1 `SoundGet` control value for `(component, control)` (e.g. `Master`/`Microphone`, `Volume`/`Mute`; v1.1.37.02).
    fn sound_control(
        &mut self,
        _component: &str,
        _control: &str,
        _device: &str,
    ) -> Result<SoundControl, SoundFailure> {
        Err(SoundFailure::NoControl)
    }

    /// Write the value of a control of a component of a device.
    fn sound_control_is_set(
        &mut self,
        _component: &str,
        _control: &str,
        _value: f64,
        _device: &str,
    ) -> Result<(), SoundFailure> {
        Err(SoundFailure::NoControl)
    }

    /// Play a tone of a frequency, for a number of milliseconds.
    fn sound_beep(&mut self, _frequency: f64, _duration_ms: u64) -> Result<String, String> {
        Err("this desktop cannot play a tone".to_string())
    }
}

/// The value of a control of the sound of the machine.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundControl {
    /// A number between zero and a hundred: the volume of a device.
    Volume(f64),
    /// Whether a control is on or off: the mute of a device.
    Switch(bool),
}

/// Missing sound control error (v1.1.37.02 `ErrorLevel` strings for `SoundGet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundFailure {
    /// The machine has no such component: "Mixer Doesn't Support This
    /// Component Type".
    NoComponent,
    /// The component has no such control: "Component Doesn't Support This
    /// Control Type".
    NoControl,
    /// The mixer of the device cannot be opened: "Can't Open Specified
    /// Mixer".
    NoMixer,
    /// The setting cannot be read: "Can't Get Current Setting".
    NoSetting,
    /// `"Can't Change Setting"` (v1.1.37.02 `SoundSet`).
    NoChange,
}

impl SoundFailure {
    /// v2.0.33 error wording (`"Component not found"`, `"Component doesn't support this control type"`, `"Device not found"`).
    pub fn the_words_of_the_v2(&self) -> &'static str {
        match self {
            SoundFailure::NoComponent => "Component not found",
            SoundFailure::NoControl => "Component doesn't support this control type",
            SoundFailure::NoMixer => "Device not found",
            SoundFailure::NoSetting => "Cannot get current setting",
            SoundFailure::NoChange => "Cannot change setting",
        }
    }

    /// The words of the v1 for this reason.
    ///
    /// Measured on the binary of v1.1.37.02: the phrases
    /// are the ones of the `ErrorLevel` of the v1.
    pub fn the_words_of_the_v1(&self) -> &'static str {
        match self {
            SoundFailure::NoComponent => "Mixer Doesn't Support This Component Type",
            SoundFailure::NoControl => "Component Doesn't Support This Control Type",
            SoundFailure::NoMixer => "Can't Open Specified Mixer",
            SoundFailure::NoSetting => "Can't Get Current Setting",
            SoundFailure::NoChange => "Can't Change Setting",
        }
    }
}

/// Send-safe value passed across AHK_H worker thread boundaries.
#[derive(Clone, Debug, PartialEq)]
pub enum ThreadValue {
    Int(i64),
    Float(f64),
    Text(String),
    /// A list of values that cross: the items are numbers, text, or lists
    /// of them. An object of the script holds references that do not cross.
    Array(Vec<ThreadValue>),
}

impl ThreadValue {
    /// The value of the script of a value that crossed a thread.
    pub fn to_value(&self) -> crate::runtime::Value {
        match self {
            ThreadValue::Int(number) => crate::runtime::Value::Int(*number),
            ThreadValue::Float(number) => crate::runtime::Value::Float(*number),
            ThreadValue::Text(text) => crate::runtime::Value::Text(text.as_str().into()),
            ThreadValue::Array(items) => crate::classes::array::of_items(
                items.iter().map(|item| item.to_value()).collect(),
            ),
        }
    }

    /// The value that crosses a thread of a value of the script: the
    /// numbers, the text and the lists of them. An object becomes the text
    /// of it, for its references do not cross.
    pub fn of_value(value: &crate::runtime::Value) -> ThreadValue {
        match value {
            crate::runtime::Value::Int(number) => ThreadValue::Int(*number),
            crate::runtime::Value::Float(number) => ThreadValue::Float(*number),
            crate::runtime::Value::Text(text) => ThreadValue::Text(text.clone().into()),
            crate::runtime::Value::List(items) => {
                ThreadValue::Array(items.iter().map(ThreadValue::of_value).collect())
            }
            crate::runtime::Value::Object(object)
                if object.borrow().class.eq_ignore_ascii_case("array") =>
            {
                ThreadValue::Array(
                    crate::classes::array::the_items(value)
                        .iter()
                        .map(ThreadValue::of_value)
                        .collect(),
                )
            }
            other => match other.to_number() {
                Some(number) if crate::runtime::fract(number) == 0.0 => ThreadValue::Int(number as i64),
                Some(number) => ThreadValue::Float(number),
                None => ThreadValue::Text(other.to_text()),
            },
        }
    }
}

/// The table of the globals a run shares with its workers, live.
///
/// With the std it is a table the threads share behind a lock; without the
/// std there are no worker threads, and the type is a placeholder.
#[cfg(feature = "std")]
pub type SharedGlobals =
    std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, crate::runtime::Value>>>;
#[cfg(not(feature = "std"))]
pub type SharedGlobals = ();

/// The state of a worker thread.
#[derive(Clone, Debug, Default)]
pub struct WorkerState {
    /// Whether the worker is still running.
    pub alive: bool,
    /// Whether the worker has finished.
    pub terminated: bool,
    /// The answer of the function, when it has finished.
    pub result: Option<ThreadValue>,
    /// The code the worker ended with.
    pub exit_code: i64,
    /// The name of the function the worker runs.
    pub task: String,
    /// The failure of the function, when it did not answer.
    pub error: Option<String>,
}

pub trait Machine {
    /// Log off, shut down, reboot, or power off the system (`Shutdown(Flags)`).
    ///
    /// Default returns `Ok(())` so in-memory/mock test desktops never affect the host OS.
    fn shutdown(&mut self, _flags: i64) -> Result<(), String> {
        Ok(())
    }

    /// The name of the user that launched the session.
    fn user_name(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the name of the user".to_string())
    }

    /// The name of the computer, as the network sees it.
    fn computer_name(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the name of the computer".to_string())
    }

    /// The program that runs a command of the session.
    ///
    /// v2 calls it `A_ComSpec`, and on the machine of the box it is the
    /// shell of the session.
    fn shell(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the shell of the session".to_string())
    }

    /// The folders of the machine.
    fn folders(&mut self) -> Result<Folders, String> {
        Err("this desktop cannot say the folders of the machine".to_string())
    }

    /// The version of the operating system.
    fn os_version(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the version of the operating system".to_string())
    }

    /// The language of the session.
    fn language(&mut self) -> Result<String, String> {
        Err("this desktop cannot say the language of the session".to_string())
    }

    /// System UI `LANGID` for v1 `A_Language`.
    fn system_language_id(&mut self) -> Result<u16, String> {
        Err("this desktop cannot say the language identifier of the system".to_string())
    }

    /// Whether the script runs with the rights of an administrator.
    fn is_admin(&mut self) -> Result<bool, String> {
        Err("this desktop cannot say whether the script is elevated".to_string())
    }

    /// OS last-error code used by v2.0.33 `OSError()`.
    fn last_error(&mut self) -> Result<i64, String> {
        Err("this desktop cannot say the last error of the machine".to_string())
    }

    /// Set thread last-error code seen by subsequent `DllCall` (v2.0.33).
    fn set_last_error(&mut self, _code: i64) -> Result<(), String> {
        Err("this desktop cannot set the last error of the machine".to_string())
    }

    /// The text that the machine says about the code of an error.
    ///
    /// Measured on the binary of v2.0.33: the `OSError(87)` answers "(87)
    /// The parameter is incorrect.".
    fn the_text_of_an_error(&mut self, _code: i64) -> Result<String, String> {
        Err("this desktop cannot say what the code of an error means".to_string())
    }

    /// Running interpreter executable path (`A_AhkPath`; errors if unknown).
    fn executable(&mut self) -> Result<String, String> {
        Err("this desktop cannot tell the path of the interpreter".to_string())
    }

    /// The space of the drive that a path is on.
    ///
    /// `None` is a path whose drive is not there. A path that is there and a
    /// drive whose space cannot be read is a failure with the reason.
    fn drive_space(&mut self, _path: &str) -> Result<Option<DriveSpace>, String> {
        Err("this desktop cannot tell the space of a drive".to_string())
    }

    /// Read registry value and type (`None` if absent; missing key throws per v2.0.19 `RegRead`).
    fn registry_value(
        &mut self,
        _key: &str,
        _name: &str,
    ) -> Result<Option<(String, String)>, String> {
        Err("this desktop cannot read the registry of the machine".to_string())
    }

    /// Write a value into the registry of the machine.
    ///
    /// The key is made when it is not there, with its ancestors: measured
    /// on the binary of v2.0.19.
    fn registry_write(
        &mut self,
        _key: &str,
        _name: &str,
        _kind: &str,
        _value: &str,
    ) -> Result<(), String> {
        Err("this desktop cannot write the registry of the machine".to_string())
    }

    /// Remove a value of the registry of the machine.
    fn registry_delete(&mut self, _key: &str, _name: &str) -> Result<(), String> {
        Err("this desktop cannot remove a value of the registry".to_string())
    }

    /// Remove a key of the registry of the machine.
    fn registry_delete_key(&mut self, _key: &str) -> Result<(), String> {
        Err("this desktop cannot remove a key of the registry".to_string())
    }

    /// Make a key of the registry of the machine.
    fn registry_create_key(&mut self, _key: &str) -> Result<(), String> {
        Err("this desktop cannot make a key of the registry".to_string())
    }

    /// Enumerate registry entries for `Loop Reg` (unreadable-key flag ignores errors in v1, throws in v2).
    fn registry_enumerate(
        &mut self,
        _key: &str,
        _mode: &str,
        _quiet: bool,
    ) -> Result<Vec<TheRegEntry>, String> {
        Err("this desktop cannot enumerate the registry of the machine".to_string())
    }

    /// The directory of the Windows of the machine.
    ///
    /// Measured on the binary of v2.0.19: `A_WinDir` answers
    /// "C:\WINDOWS" on a machine of Windows.
    fn windows_directory(&mut self) -> Result<String, String> {
        Err("this desktop cannot tell the directory of the Windows of the machine".to_string())
    }

    /// The directory of the programs of the user, in the Windows of the machine.
    ///
    /// Measured on the binary of v2.0.19: `A_ProgramFiles`
    /// answers "C:\Program Files" on a machine of Windows.
    fn program_files(&mut self) -> Result<String, String> {
        Err("this desktop cannot tell the directory of the programs of the machine".to_string())
    }

    /// Set tray icon (v2.0.19 `TraySetIcon`).
    fn tray_set_icon(&mut self, _name: &str) -> Result<(), String> {
        Err("this desktop has no tray to put the icon of the script in".to_string())
    }

    /// Set small/big main-window icon via `WM_SETICON` (v2.1 commit `ee94035c`; no-op headless).
    fn main_window_set_icon(&mut self, _name: &str, _number: i64) -> Result<(), String> {
        Ok(())
    }

    /// Record custom icon from v1 `Menu, Tray, Icon, File, Number` to inherit on
    /// subsequently created v1 `Gui` windows (measured on v1.1.37.02).
    fn v1_tray_icon_for_guis(&mut self, _name: Option<&str>, _number: i64) {}

    /// The path of the file of a module of the machine (`shell32.dll` and
    /// its kind), resolved through the search order of the machine
    /// (measured on v1.1.37.02: `A_IconFile` of a bare module name answers
    /// the path of the file of the module, and not the name as it was
    /// given).
    fn the_path_of_a_module(&mut self, _name: &str) -> Result<String, String> {
        Err("this desktop cannot resolve the modules of the machine".to_string())
    }

    /// Probe whether `path` contains 1-based icon `number` (errors if absent).
    fn icon_of_a_file(&mut self, _path: &str, _number: i64) -> Result<(), String> {
        Err("this desktop cannot read the icons of the files of the machine".to_string())
    }

    /// Show the persistent tray icon for scripts kept alive by hotkeys/GUIs/monitors.
    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        Err("this desktop has no tray to put the icon of the script in".to_string())
    }

    /// Whether the Exit of the tray of the script was chosen.
    fn tray_exit_was_asked(&mut self) -> bool {
        false
    }

    /// Take the icon of the script out of the tray of the session.
    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Drive volume label (`None` throws `"(3) ..."` in v2.0.19 `DriveGetLabel`).
    fn drive_label(&mut self, _path: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot tell the label of a drive".to_string())
    }

    /// Volume serial (integer on Windows, hardware string on Linux; v2.0.19 throws `"(3) ..."` if absent).
    fn drive_serial(&mut self, _path: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot tell the serial of a drive".to_string())
    }

    /// Drive names (letters on Windows; device names on Linux, joined with newlines).
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        Err("this desktop cannot list the drives".to_string())
    }

    /// Optical drive status (`None` throws `"Failed"` in v2.0.19 `DriveGetStatusCD`).
    fn drive_status_cd(&mut self, _path: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot tell the status of a CD drive".to_string())
    }

    /// Eject the drive of a path.
    fn drive_eject(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot eject a drive".to_string())
    }

    /// Lock the drive of a path against removal.
    fn drive_lock(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot lock a drive".to_string())
    }

    /// Unlock the drive of a path.
    fn drive_unlock(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot unlock a drive".to_string())
    }

    /// Spin the drive of a path down.
    fn drive_retract(&mut self, _path: &str) -> Result<(), String> {
        Err("this desktop cannot spin a drive down".to_string())
    }

    /// Write a new label on the drive of a path.
    fn drive_set_label(&mut self, _path: &str, _label: &str) -> Result<(), String> {
        Err("this desktop cannot write the label of a drive".to_string())
    }

    fn idle_times(&mut self) -> Result<Idle, String> {
        Err("this desktop cannot say how long the session has been idle".to_string())
    }

    /// The state of the drive that a path is on.
    ///
    /// `None` is a path that is not a drive of this machine: the binary
    /// answers "Invalid" for it.
    fn drive_status(&mut self, _path: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot say what state a drive is in".to_string())
    }

    /// The kind of the drive that a path is on.
    ///
    /// `None` is a path that is not a drive of this machine: the binary
    /// answers the empty text for it.
    fn drive_type(&mut self, _path: &str) -> Result<Option<String>, String> {
        Err("this desktop cannot say what kind a drive is".to_string())
    }

    /// Drive info (`None` yields `""` for `DriveGetType` and `"Invalid"` for `DriveGetStatus`, v2.0.19).
    fn drive(&mut self, _path: &str) -> Result<Option<Drive>, String> {
        Err("this desktop cannot say what a drive is".to_string())
    }

    /// Write text to the OS debugger (stderr where unavailable; v2.0.19 `OutputDebug`).
    fn output_debug(&mut self, _text: &str) -> Result<(), String> {
        Err("this desktop has no debugger to write to".to_string())
    }

    /// Current OS thread ID (errors if unavailable).
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Err("this desktop cannot say the thread it runs on".to_string())
    }

    /// Main thread ID (`A_MainThreadID` / `g_FirstThreadID` in AHK_H; fixed at load time).
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        Err("this desktop cannot say the thread that started it".to_string())
    }

    /// Base handle of the running executable (AHK_H `A_ModuleHandle`).
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        Err("this desktop cannot say the handle of its module".to_string())
    }

    /// AHK_H `CryptAES` (`source/util.cpp`): `PROV_RSA_AES`, SHA-1 over UTF-16 password, derived key.
    ///
    /// `data` takes +16 bytes headroom on encrypt. `algorithm` 128/192 selects AES-128/192;
    /// anything else uses AES-256 with `algorithm` in the key-length flags (`0`/`65536` default).
    /// Returns output `DWORD` size (even on cipher failure), or `None` if key derivation fails.
    fn crypt_aes(
        &mut self,
        _data: &mut Vec<u8>,
        _password: &str,
        _encrypt: bool,
        _algorithm: u32,
    ) -> Result<Option<u32>, String> {
        Err("this desktop cannot cipher with the AES of the machine".to_string())
    }

    /// Map a PE image into memory (`MemoryLoadLibraryEx`, AHK_H `source/MemoryModule.cpp`)
    /// and return its base handle.
    fn memory_load_library(&mut self, _image: &[u8]) -> Result<i64, String> {
        Err("this desktop cannot load a module into the memory of the machine".to_string())
    }

    /// Export address from an in-memory PE module, or `0` if missing.
    /// h1 resolves numeric `ordinal`; h2 treats numbers as export names.
    fn memory_get_proc_address(
        &mut self,
        _module: i64,
        _name: &str,
        _ordinal: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the exports of a module in memory".to_string())
    }

    /// Release a module that was loaded into the memory of the machine.
    ///
    /// The entry point of the module is called with `DLL_PROCESS_DETACH`,
    /// the way the fork calls it.
    fn memory_free_library(&mut self, _module: i64) -> Result<(), String> {
        Err("this desktop cannot release a module of the memory of the machine".to_string())
    }

    /// Resource handle in an in-memory PE module (`0` if absent; `language: None` uses thread lang).
    fn memory_find_resource(
        &mut self,
        _module: i64,
        _name: &TheNameOfAResource,
        _kind: &TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }

    /// Resource byte size in an in-memory PE module (`0` if absent).
    fn memory_size_of_resource(&mut self, _module: i64, _resource: i64) -> Result<u32, String> {
        Err("this desktop cannot measure the resources of a module in memory".to_string())
    }

    /// Address of resource bytes in an in-memory PE module (`0` if absent).
    fn memory_load_resource(&mut self, _module: i64, _resource: i64) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }

    /// String-table entry (bundle `id / 16 + 1`) from an in-memory PE module, or `""`.
    fn memory_load_string(
        &mut self,
        _module: i64,
        _id: u32,
        _language: Option<u16>,
    ) -> Result<String, String> {
        Err("this desktop cannot read the strings of a module in memory".to_string())
    }

    /// Spawn a worker thread re-parsing script source in `dialect` (`"v1"`/`"v2"`/`"ks"`).
    fn create_worker_thread(
        &mut self,
        _source: &str,
        _dialect: &str,
        _function: &str,
        _args: Vec<ThreadValue>,
        _globals: Vec<(String, ThreadValue)>,
        _shared: Option<SharedGlobals>,
    ) -> Result<u64, String> {
        Err("this desktop cannot create a worker thread".to_string())
    }

    /// Spawn an AHK_H worker thread with its own runtime, desktop, and globals (`"h1"`/`"h2"`/`"v1"`/`"v2"`).
    #[cfg(feature = "std")]
    fn start_a_thread_of_the_ahk_h(
        &mut self,
        _thread: std::sync::Arc<crate::h::threads::live::TheThread>,
        _script: crate::h::threads::live::TheScript,
        _dialect: &'static str,
    ) -> Result<(), String> {
        Err("this desktop cannot start a thread of the AHK_H".to_string())
    }

    /// The state of a worker thread: alive, terminated, and the answer.
    fn worker_thread_state(&mut self, _id: u64) -> Result<WorkerState, String> {
        Err("this desktop cannot say the state of a worker thread".to_string())
    }

    /// The workers that are alive: the number, the task, of each.
    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        Err("this desktop cannot list the worker threads".to_string())
    }
}

/// Interactive dialogs (input box, file selection, message box, tray notifications).
/// Dialog options are validated in the runtime before calling here.
pub trait Dialogs {
    /// Ask the user for a text.
    ///
    /// The answer carries the text the user typed and the way the
    /// dialog was closed: "OK", "Cancel" or "Timeout".
    fn input_box(
        &mut self,
        _prompt: &str,
        _title: &str,
        _options: &InputOptions,
        _default: &str,
    ) -> Result<InputAnswer, String> {
        Err("this desktop cannot ask the user for a text".to_string())
    }

    /// Ask the user for a file, or for a folder.
    ///
    /// The answer is one path, or many of them when the user may choose
    /// more than one.
    fn file_select(
        &mut self,
        _options: &FileOptions,
        _root: &str,
        _title: &str,
        _filter: &str,
    ) -> Result<FileAnswer, String> {
        Err("this desktop cannot ask the user for a file".to_string())
    }

    /// Directory picker dialog (v2 flags: `1` new folder, `2` edit box, `4` old style).
    fn dir_select(
        &mut self,
        _starting: &str,
        _options: i64,
        _prompt: &str,
    ) -> Result<String, String> {
        Err("this desktop cannot ask the user for a folder".to_string())
    }

    /// Show a desktop notification (`TrayTip`: tray balloon on Windows, `notify-send` on Linux).
    fn notify(&mut self, _title: &str, _text: &str) -> Result<(), String> {
        Err("this desktop cannot show a notification".to_string())
    }

    /// Show a message box and answer the name of the button that was
    /// pressed (OK, Cancel, Yes, No, ...). The options are the number of
    /// v2, whose buttons and icon are the ones of the machine's message
    /// box. A desktop with no window answers OK without showing anything.
    fn msg_box(&mut self, _text: &str, _title: &str, _options: i64) -> Result<String, String> {
        Ok("OK".to_string())
    }

    /// Message box with optional timeout (seconds) returning button name or `"Timeout"`
    /// (v1.1.37.02 `window.cpp`/`application.cpp` `MsgBoxTimeout`). Headless desktops delegate to `msg_box`.
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        _timeout: Option<f64>,
    ) -> Result<String, String> {
        self.msg_box(text, title, options)
    }

    /// Prepare a detached `MsgBox` invocation so `&mut self` is not held while
    /// modal dialog message loops dispatch `OnMessage`/hook callbacks.
    fn prepare_msg_box_with_the_timeout(
        &mut self,
        _text: &str,
        _title: &str,
        _options: i64,
        _timeout: Option<f64>,
    ) -> Option<Box<dyn FnOnce() -> Result<String, String>>> {
        None
    }
}

/// The answer of an input box.
#[derive(Clone, Debug, Default)]
pub struct InputAnswer {
    /// The text the user typed.
    pub value: String,
    /// The way the dialog was closed: "OK", "Cancel" or "Timeout".
    pub result: String,
}

/// The answer of a file selection.
#[derive(Clone, Debug)]
pub enum FileAnswer {
    /// One file, or one folder.
    One(String),
    /// Many files, or many folders.
    Many(Vec<String>),
}

/// Input box options (geometry, timeout, password masking).
#[derive(Clone, Debug, Default)]
pub struct InputOptions {
    /// The seconds the window waits for the user before it closes itself.
    pub timeout: Option<f64>,
    /// Whether the text the user types is hidden.
    pub password: bool,
    /// The width of the window, in pixels.
    pub width: Option<i64>,
    /// The height of the window, in pixels.
    pub height: Option<i64>,
    /// Where the window is, in pixels, from the left of the screen.
    pub x: Option<i64>,
    /// Where the window is, in pixels, from the top of the screen.
    pub y: Option<i64>,
}

/// The options of a file selection.
#[derive(Clone, Debug, Default)]
pub struct FileOptions {
    /// Numeric file-dialog flags (`1` file exists, `2` path exists, `8` prompt create, `16` prompt overwrite, `32` keep shortcuts).
    pub flags: i64,
    /// Whether the user may choose a folder instead of a file.
    pub directory: bool,
    /// Whether the user may choose more than one file.
    pub multiple: bool,
    /// Whether the dialog is a save dialog.
    pub save: bool,
}

/// The folders of the machine, as the names of v2 ask for them.
///
/// A folder that is not there is a folder the machine does not have.
#[derive(Clone, Debug, Default)]
pub struct Folders {
    /// `A_AppData`: the application data of the user.
    pub app_data: Option<String>,
    /// `A_AppDataCommon`: the application data of everybody.
    pub app_data_common: Option<String>,
    /// `A_Desktop`: the desktop of the user.
    pub desktop: Option<String>,
    /// `A_DesktopCommon`: the desktop of everybody.
    pub desktop_common: Option<String>,
    /// `A_StartMenu`: the start menu of the user.
    pub start_menu: Option<String>,
    /// `A_StartMenuCommon`: the start menu of everybody.
    pub start_menu_common: Option<String>,
    /// `A_Programs`: the programs of the user.
    pub programs: Option<String>,
    /// `A_ProgramsCommon`: the programs of everybody.
    pub programs_common: Option<String>,
    /// `A_Startup`: the startup folder of the user.
    pub startup: Option<String>,
    /// `A_StartupCommon`: the startup folder of everybody.
    pub startup_common: Option<String>,
    /// `A_MyDocuments`: the documents of the user.
    pub my_documents: Option<String>,
    /// `A_Temp`: the folder of the temporary files.
    pub temp: Option<String>,
}

/// The idle times of the session, in milliseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Idle {
    /// `A_TimeIdle`: since the last input of any kind.
    pub any: u64,
    /// `A_TimeIdlePhysical`: since the last input of the user.
    pub physical: u64,
    /// `A_TimeIdleKeyboard`: since the last key of the user.
    pub keyboard: u64,
    /// `A_TimeIdleMouse`: since the last move of the mouse.
    pub mouse: u64,
}

/// Positioning mode from v1 `Gui, Add` options (v1.1.37.02 `Gui.htm`, `script_gui.cpp:5731-5835`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheCoordinate {
    /// `x10`: ten pixels of the client area of the window.
    Absolute(i64),
    /// `x+10`: the right edge of the control before it, ten pixels more.
    AfterThePrevious(i64),
    /// `x+m`: the right edge of the control before it, the margin more.
    AfterThePreviousWithTheMargin,
    /// `xm+10`: the margin of the window, ten pixels more.
    FromTheMargin(i64),
    /// `xp+10`: the left edge of the control before it, ten pixels more.
    FromThePrevious(i64),
    /// `xs+10`: the section of the window, ten pixels more.
    FromTheSection(i64),
}

/// The size of a control of the options of the `Gui, Add` of the v1.
///
/// Read in the source of the v1 (`script_gui.cpp:5717-5728`): the `wp` and
/// the `hp` are the size of the control that was added before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheSize {
    /// `w100`: a hundred pixels.
    Absolute(i64),
    /// `wp`: the size of the control before it.
    FromThePrevious(i64),
}

/// AHK_H GUI control auto-position / auto-size rules (`AX`, `AY`, `AW`, `AH`,
/// `AXP`, `AYP`, `AXA`, `AYA`, `AWA`, `AHA`, `AXR`, `AYR`, `AWR`, `AHR`).
/// Each field holds the optional scale factor (default `1.0`, or a decimal /
/// fraction such as `0.5` or `1/2`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AutoPos {
    pub ax: Option<f64>,
    pub ay: Option<f64>,
    pub aw: Option<f64>,
    pub ah: Option<f64>,
    pub axp: Option<f64>,
    pub ayp: Option<f64>,
    pub axa: Option<f64>,
    pub aya: Option<f64>,
    pub awa: Option<f64>,
    pub aha: Option<f64>,
    pub axr: Option<f64>,
    pub ayr: Option<f64>,
    pub awr: Option<f64>,
    pub ahr: Option<f64>,
}

impl AutoPos {
    /// Whether any AHK_H auto-position / auto-size flag is set.
    pub fn is_any(&self) -> bool {
        self.ax.is_some()
            || self.ay.is_some()
            || self.aw.is_some()
            || self.ah.is_some()
            || self.axp.is_some()
            || self.ayp.is_some()
            || self.axa.is_some()
            || self.aya.is_some()
            || self.awa.is_some()
            || self.aha.is_some()
            || self.axr.is_some()
            || self.ayr.is_some()
            || self.awr.is_some()
            || self.ahr.is_some()
    }

    /// Apply this rule to an initial `(x, y, w, h)` rectangle given window size deltas `(dw, dh)`.
    pub fn apply(&self, x: i64, y: i64, w: i64, h: i64, dw: f64, dh: f64) -> (i64, i64, i64, i64) {
        let mut nx = x as f64;
        let mut ny = y as f64;
        let mut nw = w as f64;
        let mut nh = h as f64;
        if let Some(f) = self.ax.or(self.axp).or(self.axa).or(self.axr) {
            nx += dw * f;
        }
        if let Some(f) = self.ay.or(self.ayp).or(self.aya).or(self.ayr) {
            ny += dh * f;
        }
        if let Some(f) = self.aw.or(self.awa).or(self.awr) {
            nw += dw * f;
        }
        if let Some(f) = self.ah.or(self.aha).or(self.ahr) {
            nh += dh * f;
        }
        let round_i64 = |v: f64| -> i64 {
            if v >= 0.0 {
                (v + 0.5) as i64
            } else {
                (v - 0.5) as i64
            }
        };
        (
            round_i64(nx),
            round_i64(ny),
            round_i64(nw).max(0),
            round_i64(nh).max(0),
        )
    }
}

/// Control position/size from v1 `Gui, Add` options (omitted fields auto-layout).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ThePlaceOfTheV1 {
    /// The `x` of the options: where the control goes from the left.
    pub x: Option<TheCoordinate>,
    /// The `y` of the options: where the control goes from the top.
    pub y: Option<TheCoordinate>,
    /// The `w` of the options: how wide the control is.
    pub width: Option<TheSize>,
    /// The `h` of the options: how high the control is.
    pub height: Option<TheSize>,
    /// The `r` of the options: how many rows tall the control is (`r1`, `r17`).
    pub rows: Option<i64>,
    /// Whether the options ask for a new section.
    ///
    /// The v1 keeps the place of a section, and the `xs` and the `ys` of
    /// the options of a control are the place of it.
    pub section: bool,
    /// AHK_H auto-position / auto-size rules (`AX`..`AHR`).
    pub auto_pos: AutoPos,
}

/// Control style delta (`style_add & ~style_remove`) from v1 `Gui, Add` options (v1.1.37.02 `script_gui.cpp:5564-5572`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TheStyleOfTheV1 {
    /// The bits that the options add.
    pub add: u32,
    /// The bits that the options take away.
    pub remove: u32,
    /// `Checked[0|1|2]` state (0 = unchecked, 1 = checked, 2 = indeterminate; v1.1.37.02 `script_gui.cpp:4632-4662`).
    pub checked: Option<i64>,
    /// 1-based icon index (`IconN`) for Picture controls (`SS_ICON`; v1.1.37.02 `script_gui.cpp:4632-4662`).
    pub icon: Option<u32>,
    /// The g-label callback of the control (`gMyLabel` in `Gui, Add`).
    pub glabel: String,
    /// The initial 1-based selected item/tab (`ChooseN` in `Gui, Add`).
    pub choose: Option<i64>,
    /// Optional `(min, max)` range (`RangeMin-Max` in `Gui, Add` for UpDown/Slider/Progress).
    pub range: Option<(i32, i32)>,
    /// Whether `AltSubmit` was set on the control (`Tab3`, `DDL`, `ComboBox`, `ListBox`).
    pub alt_submit: bool,
    /// Optional per-control background colour (`Background<color>` in options).
    pub background: Option<u32>,
    /// Optional per-control text colour (`c<color>` in options).
    pub text_color: Option<u32>,
}

/// The sum of the capabilities: what the runtime drives.
///
/// The trait has no methods of its own. It is the sum, so that the
/// runtime can hold one thing and ask it for everything.
pub trait Desktop:
    Keyboard
    + Pointer
    + Screen
    + Windows
    + Processes
    + Files
    + Clipboard
    + Timers
    + Hotkeys
    + Native
    + Com
    + Sound
    + Machine
    + Dialogs
    + Network
    + Pictures
{
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebugGuiControlInfo {
    pub hwnd: u64,
    pub kind: String,
    pub class_name: String,
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebugGuiWindowInfo {
    pub hwnd: u64,
    pub name: String,
    pub title: String,
    pub class_name: String,
    pub visible: bool,
    pub shown_in_memory: bool,
    pub rect: (i32, i32, i32, i32),
    pub controls: Vec<DebugGuiControlInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    /// The identifier of the window, as this runtime names it.
    pub id: i64,
    /// The title of the window.
    pub title: String,
    /// The class of the window.
    pub class: String,
    /// Whether the window is the active one.
    pub active: bool,
    /// Executable basename for `ahk_exe` (v1.1.37.02/v2.0.33: `python.exe` matches, `python` does not).
    pub exe: String,
    /// The process of the window, and zero when the desktop does not say.
    ///
    /// The `ahk_pid` criterion of the machine compares the number of the
    /// process with the number that the script gives.
    pub pid: i64,
    /// Newline-separated control texts matched by `WinText` (v1.1.37.02).
    pub text: String,
}

impl WindowInfo {
    /// True if any single control text element contains `wanted` (cannot span elements, v1.1.37.02).
    pub fn has_the_text(&self, wanted: &str) -> bool {
        if wanted.is_empty() {
            return true;
        }
        self.text.split('\n').any(|element| element.contains(wanted))
    }
}

/// Window matching criteria (`WinTitle`, `WinText`, `ExcludeTitle`, `ExcludeText`).
/// v1.1.37.02/v2.0.33: `ExcludeTitle` matches only the title, not full criteria.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TheWindowWanted {
    /// Whether `title` was passed explicitly (v2.0.33: omitted -> active window; `""` -> not found).
    pub asked: bool,
    /// The title of the window, with the criteria of the machine.
    pub title: String,
    /// The text of a text element of the window.
    pub text: String,
    /// The titles of the windows that do not answer.
    pub exclude_titles: Vec<String>,
    /// The texts of the windows that do not answer.
    pub exclude_texts: Vec<String>,
    /// Direct window handle supplied via a pure integer or an object carrying
    /// a numeric `Hwnd` property (e.g. a `Gui` or `Gui.Control`). Measured on
    /// AutoHotkey v2.0.33 and v2.1-alpha.40: direct HWND targets always detect
    /// hidden windows regardless of `DetectHiddenWindows`, whereas string
    /// `"ahk_id <hwnd>"` respects `DetectHiddenWindows`.
    pub direct_hwnd: Option<i64>,
}

/// Extract a direct window handle from a pure integer or an object with a
/// numeric `Hwnd` property (such as `Gui` or `Gui.Control`).
pub(crate) fn direct_hwnd_of(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Int(id)) => Some(*id),
        Some(v @ Value::Object(_)) => crate::classes::object_get_slot(v, "hwnd")
            .and_then(|h| h.to_number())
            .map(|h| h as i64)
            .filter(|&h| h != 0),
        _ => None,
    }
}

/// Convert value to title criterion (v2.0.19: integer `102` selects window id `102`).
fn the_title_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Int(_)) => String::new(),
        Some(value) => value.to_text(),
        None => String::new(),
    }
}

impl TheWindowWanted {
    /// The target of the first parameter of a command of the family.
    ///
    /// The text and the first exclusion go in the places where the
    /// machine puts them, and the exclusions that come after are the two.
    pub fn of(values: &[Value], title_at: usize) -> TheWindowWanted {
        let direct_hwnd = direct_hwnd_of(values.get(title_at));
        let wanted = TheWindowWanted {
            // A number or an object with an `Hwnd` property is the identifier
            // of the window and not its title: the `WinGetTitle(102)` and
            // `WinGetTitle(gui)` look up that window by handle.
            asked: direct_hwnd.is_none() && values.get(title_at).is_some(),
            title: if direct_hwnd.is_some() {
                String::new()
            } else {
                the_title_of(values.get(title_at))
            },
            text: values
                .get(title_at + 1)
                .map(|value| value.to_text())
                .unwrap_or_default(),
            exclude_titles: values
                .get(title_at + 2)
                .map(|value| vec![value.to_text()])
                .unwrap_or_default(),
            exclude_texts: values
                .get(title_at + 3)
                .map(|value| vec![value.to_text()])
                .unwrap_or_default(),
            direct_hwnd,
        };
        wanted.without_the_empty()
    }

    /// The target without the exclusions that are not written.
    pub fn without_the_empty(mut self) -> TheWindowWanted {
        self.exclude_titles.retain(|title| !title.is_empty());
        self.exclude_texts.retain(|text| !text.is_empty());
        self
    }
}

/// One `GroupAdd` rule, evaluated with the active `TitleMatchMode` at query time (not add time; v1.1.37.02 `WinGroup.cpp`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowSpec {
    pub title: String,
    pub text: String,
    /// The title of the windows that do not answer: a title and not a set of
    /// criteria.
    pub exclude_title: String,
    /// The text of a text element of the windows that do not answer.
    pub exclude_text: String,
}

impl WindowSpec {
    /// The specification as the target that the filter of the runtime asks.
    pub fn the_target(&self) -> TheWindowWanted {
        TheWindowWanted {
            // The title is not one the script wrote for this one search:
            // the empty title of a specification is every title, and not
            // the "Target window not found." of the v2.
            asked: false,
            title: self.title.clone(),
            text: self.text.clone(),
            exclude_titles: vec![self.exclude_title.clone()]
                .into_iter()
                .filter(|title| !title.is_empty())
                .collect(),
            exclude_texts: vec![self.exclude_text.clone()]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect(),
            direct_hwnd: None,
        }
    }

    /// Empty `GroupAdd` matches all windows except `"Program Manager"` (v1.1.37.02 `WinGroup::AddWindow`).
    pub fn with_the_rule_of_the_empty_one(self) -> WindowSpec {
        if !self.title.is_empty()
            || !self.text.is_empty()
            || !self.exclude_title.is_empty()
            || !self.exclude_text.is_empty()
        {
            return self;
        }
        WindowSpec {
            exclude_title: "Program Manager".to_string(),
            ..self
        }
    }
}

/// Named window group (`GroupAdd`, `ahk_group`, `GroupActivate`/`GroupDeactivate`/`GroupClose`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowGroup {
    /// The name of the group, as the script wrote it the first time. The
    /// names are read without a case: `ahk_group mygroup` names the group
    /// `MyGroup` (measured on the binary of v1.1.37.02).
    pub name: String,
    /// The specifications, in the order they were added. The same four
    /// parts twice -- with the case of each letter -- are one entry.
    pub specs: Vec<WindowSpec>,
    /// The label of the v1 that `GroupActivate` runs when no window of the
    /// group is there: the fourth parameter of the `GroupAdd` of the v1.
    pub label: Option<String>,
    /// True if the last group walk was `GroupDeactivate`; governs `GroupClose` side selection (v1.1.37.02).
    pub the_last_walk_was_a_deactivation: bool,
    /// The identifiers of the windows that the traversal already visited.
    pub visited: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct ProcessState {
    /// Whether the process has exited.
    pub has_exited: bool,
    /// The code it exited with, when it has exited.
    pub exit_code: Option<i32>,
    /// The moment it exited, as the text of the date and the time.
    pub exit_time: Option<String>,
}

/// Outgoing mail message validated by KeySharp `Mail` before dispatch to the desktop backend.
pub struct MailMessage {
    /// The recipients of the message.
    pub to: Vec<String>,
    /// The copies.
    pub cc: Vec<String>,
    /// The blind copies.
    pub bcc: Vec<String>,
    /// The subject of the message.
    pub subject: String,
    /// The body of the message.
    pub body: String,
    /// The sender.
    pub from: String,
    /// The address the replies go to, when it is not the sender.
    pub reply_to: Option<String>,
    /// The paths of the attachments.
    pub attachments: Vec<String>,
    /// The headers beside the ones the message carries.
    pub headers: Vec<(String, String)>,
    /// The SMTP server.
    pub host: String,
    /// The port of the server, 25 when the host named none.
    pub port: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drive {
    /// The kind of the drive: "Fixed", "Removable", "Network", "CDROM",
    /// "RAMDisk" or "Unknown".
    pub drive_type: String,
    /// The name of the format of the volume.
    pub filesystem: String,
    /// The label of the volume, and the empty text when it has none.
    pub label: String,
    /// The number that identifies the volume.
    pub serial: i64,
    /// The free space, in megabytes.
    pub free_megabytes: i64,
    /// The capacity, in megabytes.
    pub capacity_megabytes: i64,
    /// The state of the drive: "Ready" and the like.
    pub status: String,
}

impl Monitor {
    /// The number of the columns of the monitor.
    pub fn width(&self) -> i64 {
        self.right - self.left
    }

    /// The number of the rows of the monitor.
    pub fn height(&self) -> i64 {
        self.bottom - self.top
    }
}
