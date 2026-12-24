//! Pure-Rust XInput2 hook, hotstring, and InputHook event state machine.

use std::ffi::{c_int, c_uchar, c_uint, c_ulong, c_void};

use super::*;

/// Mirror of `XGenericEventCookie` from `<X11/Xlib.h>`.
#[repr(C)]
pub(super) struct XGenericEventCookie {
    pub(super) kind: c_int,
    pub(super) serial: c_ulong,
    pub(super) send_event: c_int,
    pub(super) display: *mut c_void,
    pub(super) extension: c_int,
    pub(super) evtype: c_int,
    pub(super) cookie: c_uint,
    pub(super) data: *mut c_void,
}

/// Mirror of `XIEventMask` from `<X11/extensions/XInput2.h>`.
#[repr(C)]
pub(super) struct XIEventMask {
    pub(super) deviceid: c_int,
    pub(super) mask_len: c_int,
    pub(super) mask: *mut c_uchar,
}

/// Prefix of `XIRawEvent` from `<X11/extensions/XInput2.h>` up to `flags`.
#[repr(C)]
pub(super) struct XIRawEvent {
    pub(super) kind: c_int,
    pub(super) serial: c_ulong,
    pub(super) send_event: c_int,
    pub(super) display: *mut c_void,
    pub(super) extension: c_int,
    pub(super) evtype: c_int,
    pub(super) time: c_ulong,
    pub(super) deviceid: c_int,
    pub(super) sourceid: c_int,
    pub(super) detail: c_int,
    pub(super) flags: c_int,
}

/// Pure-Rust X11 keyboard/mouse hook state driving hotstrings, hook-level
/// hotkeys (`*a`, `a & b`, `~^c`, `<^a`, `>^a`, `$a`), `InputHook` events,
/// and per-key `CaptureRules` when Linux `evdev` is not in use (FreeBSD X11
/// and Linux X11 without `/dev/input`).
#[derive(Default)]
pub(super) struct X11HookState {
    pub(super) hotstrings: crate::hotkeys::HotstringMatcher,
    pub(super) hook_hotkeys: crate::hotkeys::HookHotkeyMatcher,
    pub(super) capture: crate::hotkeys::CaptureRules,
    pub(super) hook_keyboard: bool,
    pub(super) hook_mouse: bool,
    pub(super) hook_events: Vec<ahk::desktop::InputHookEvent>,
    pub(super) left_ctrl: bool,
    pub(super) right_ctrl: bool,
    pub(super) left_shift: bool,
    pub(super) right_shift: bool,
    pub(super) left_alt: bool,
    pub(super) right_alt: bool,
    pub(super) left_win: bool,
    pub(super) right_win: bool,
}

impl X11HookState {
    pub(super) fn active_modifiers(&self) -> String {
        let mut out = String::new();
        if self.left_ctrl {
            out.push_str("<^");
        }
        if self.right_ctrl {
            out.push_str(">^");
        }
        if self.left_shift {
            out.push_str("<+");
        }
        if self.right_shift {
            out.push_str(">+");
        }
        if self.left_alt {
            out.push_str("<!");
        }
        if self.right_alt {
            out.push_str(">!");
        }
        if self.left_win {
            out.push_str("<#");
        }
        if self.right_win {
            out.push_str(">#");
        }
        out
    }

    pub(super) fn modifier_state_mask(&self) -> u32 {
        let mut mask = 0u32;
        if self.left_shift || self.right_shift {
            mask |= SHIFT_MASK;
        }
        if self.left_ctrl || self.right_ctrl {
            mask |= CONTROL_MASK;
        }
        if self.left_alt || self.right_alt {
            mask |= MOD1_MASK;
        }
        if self.left_win || self.right_win {
            mask |= MOD4_MASK;
        }
        mask
    }

    pub(super) fn update_modifier(&mut self, keysym_name: &str, is_down: bool) -> bool {
        match keysym_name {
            "Control_L" => {
                self.left_ctrl = is_down;
                true
            }
            "Control_R" => {
                self.right_ctrl = is_down;
                true
            }
            "Shift_L" => {
                self.left_shift = is_down;
                true
            }
            "Shift_R" => {
                self.right_shift = is_down;
                true
            }
            "Alt_L" | "Meta_L" => {
                self.left_alt = is_down;
                true
            }
            "Alt_R" | "ISO_Level3_Shift" | "Mode_switch" => {
                self.right_alt = is_down;
                true
            }
            "Super_L" => {
                self.left_win = is_down;
                true
            }
            "Super_R" => {
                self.right_win = is_down;
                true
            }
            _ => false,
        }
    }

    /// Process a translated X11 key transition and return `(fired_names, should_suppress)`.
    pub(super) fn feed_key(
        &mut self,
        keysym_name: &str,
        keycode: u16,
        is_down: bool,
        ch: Option<char>,
    ) -> (Vec<String>, bool) {
        let is_mod = self.update_modifier(keysym_name, is_down);
        let mods = self.active_modifiers();
        let event = x11_keysym_to_hook_event(keysym_name, keycode, is_down, ch, mods);

        let (mut fired, hotkey_suppress) = self.hook_hotkeys.feed_key(&event.key_name, is_down);

        // Hotstrings only consume non-shortcut key-down characters.
        if is_down {
            let shortcut_mod = self.left_ctrl
                || self.right_ctrl
                || self.left_alt
                || self.right_alt
                || self.left_win
                || self.right_win;
            if !shortcut_mod {
                match event.key_name.as_str() {
                    "Backspace" => self.hotstrings.feed_backspace(),
                    "Escape" | "Home" | "End" | "PgUp" | "PgDn" | "Up" | "Down" | "Left"
                    | "Right" => self.hotstrings.reset_buffer(),
                    _ => {
                        if let Some(c) = event.ch
                            && let Some(hit) = self.hotstrings.feed_char(c) {
                                fired.push(hit);
                            }
                    }
                }
            }
        }

        let value = if is_down { 1 } else { 0 };
        let capture_suppress = self.capture.decide(keycode, value, &event, is_mod);
        if self.hook_keyboard {
            self.hook_events.push(event);
        }
        (fired, hotkey_suppress || capture_suppress)
    }

    /// Process a raw X11 mouse button transition (for `InputHook` mouse monitoring).
    pub(super) fn feed_button(&mut self, button: u32, is_down: bool) {
        if !self.hook_mouse {
            return;
        }
        if let Some(ev) = x11_button_to_hook_event(button, is_down, self.active_modifiers()) {
            self.hook_events.push(ev);
        }
    }
}

/// Translate an X11 keysym name + keycode into an AHK `InputHookEvent`.
pub(crate) fn x11_keysym_to_hook_event(
    keysym_name: &str,
    keycode: u16,
    is_down: bool,
    ch: Option<char>,
    modifiers: String,
) -> ahk::desktop::InputHookEvent {
    let (vk, key_name, fallback_ch): (u16, String, Option<char>) = match keysym_name {
        "Return" | "KP_Enter" => (0x0D, "Enter".to_string(), Some('\n')),
        "Tab" | "ISO_Left_Tab" => (0x09, "Tab".to_string(), Some('\t')),
        "space" => (0x20, "Space".to_string(), Some(' ')),
        "BackSpace" => (0x08, "Backspace".to_string(), None),
        "Escape" => (0x1B, "Escape".to_string(), None),
        "Delete" | "KP_Delete" => (0x2E, "Delete".to_string(), None),
        "Insert" | "KP_Insert" => (0x2D, "Insert".to_string(), None),
        "Home" | "KP_Home" => (0x24, "Home".to_string(), None),
        "End" | "KP_End" => (0x23, "End".to_string(), None),
        "Prior" | "Page_Up" | "KP_Prior" => (0x21, "PgUp".to_string(), None),
        "Next" | "Page_Down" | "KP_Next" => (0x22, "PgDn".to_string(), None),
        "Left" | "KP_Left" => (0x25, "Left".to_string(), None),
        "Up" | "KP_Up" => (0x26, "Up".to_string(), None),
        "Right" | "KP_Right" => (0x27, "Right".to_string(), None),
        "Down" | "KP_Down" => (0x28, "Down".to_string(), None),
        "Caps_Lock" => (0x14, "CapsLock".to_string(), None),
        "Num_Lock" => (0x90, "NumLock".to_string(), None),
        "Scroll_Lock" => (0x91, "ScrollLock".to_string(), None),
        "Control_L" => (0xA2, "LControl".to_string(), None),
        "Control_R" => (0xA3, "RControl".to_string(), None),
        "Shift_L" => (0xA0, "LShift".to_string(), None),
        "Shift_R" => (0xA1, "RShift".to_string(), None),
        "Alt_L" | "Meta_L" => (0xA4, "LAlt".to_string(), None),
        "Alt_R" | "ISO_Level3_Shift" | "Mode_switch" => (0xA5, "RAlt".to_string(), None),
        "Super_L" => (0x5B, "LWin".to_string(), None),
        "Super_R" => (0x5C, "RWin".to_string(), None),
        "Print" => (0x2C, "PrintScreen".to_string(), None),
        "Pause" => (0x13, "Pause".to_string(), None),
        "Menu" => (0x5D, "AppsKey".to_string(), None),
        s if s.starts_with('F')
            && (2..=3).contains(&s.len())
            && s[1..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            let n: u16 = s[1..].parse().unwrap_or(1);
            let vk = if (1..=24).contains(&n) {
                0x70 + (n - 1)
            } else {
                0
            };
            (vk, s.to_string(), None)
        }
        other => {
            if let Some(c) = ch {
                let lower = c.to_ascii_lowercase();
                let vk = match lower {
                    'a'..='z' => (lower as u16) - b'a' as u16 + 0x41,
                    '0'..='9' => lower as u16,
                    _ => 0,
                };
                (vk, lower.to_string(), Some(c))
            } else if other.chars().count() == 1 {
                let c = other.chars().next().unwrap();
                let lower = c.to_ascii_lowercase();
                let vk = match lower {
                    'a'..='z' => (lower as u16) - b'a' as u16 + 0x41,
                    '0'..='9' => lower as u16,
                    _ => 0,
                };
                (vk, lower.to_string(), Some(c))
            } else {
                (0, other.to_string(), None)
            }
        }
    };
    let final_ch = if is_down { ch.or(fallback_ch) } else { None };
    ahk::desktop::InputHookEvent {
        vk,
        sc: keycode,
        key_name,
        ch: final_ch,
        is_down,
        modifiers,
    }
}

/// Translate an X11 mouse button (`1..=7`) into an AHK `InputHookEvent`.
pub(crate) fn x11_button_to_hook_event(
    button: u32,
    is_down: bool,
    modifiers: String,
) -> Option<ahk::desktop::InputHookEvent> {
    let (vk, name, wheel) = match button {
        1 => (0x01, "LButton", false),
        2 => (0x04, "MButton", false),
        3 => (0x02, "RButton", false),
        4 => (0x9F, "WheelUp", true),
        5 => (0x9E, "WheelDown", true),
        6 => (0x9C, "WheelLeft", true),
        7 => (0x9D, "WheelRight", true),
        8 => (0x05, "XButton1", false),
        9 => (0x06, "XButton2", false),
        _ => return None,
    };
    if wheel && !is_down {
        return None;
    }
    Some(ahk::desktop::InputHookEvent {
        vk,
        sc: button as u16,
        key_name: name.to_string(),
        ch: None,
        is_down,
        modifiers,
    })
}

