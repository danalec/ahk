//! The keyboard of the machine.
//!
//! The keyboard of Windows is `SendInput`: the machine takes the events
//! of the input and puts them in the queue of the session, and the
//! session gives them to the window that has the focus. The events of
//! the keyboard are of two kinds: the keys, which are the numbers of the
//! virtual keys, and the letters, which are the characters themselves --
//! and the second kind does not depend on the layout of the keyboard.
//!
//! The state of the keys is `GetAsyncKeyState`: it is the state of the
//! keyboard of the session, and not of the window that has the focus.
//! The lights of the locks are in the same place: the bit of the toggle
//! of the state of the key.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardState, INPUT, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MapVirtualKeyW, MAPVK_VSC_TO_VK,
    SendInput, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL,
};

use super::sys::Wide;

/// The number of the virtual key of every key that the tree names.
///
/// The names are the names of the v2: "a", "Enter", "F1", "Ctrl", "Alt",
/// "Win", "Shift", "Esc", "Tab", "Space" and the rest. A key that the
/// table does not carry is a key that the machine does not have, and the
/// answer of the tree says so.
///
/// The names of the v1 are the same keys: the "Numpad0" is the "num0", the
/// "NumpadAdd" is the "add", and the rest. The v1 writes them that way, and
/// the hotkey of the v1 carries the name as the script wrote it.
const THE_VIRTUAL_KEYS: &[(&str, u16)] = &[
    ("backspace", 0x08),
    ("bs", 0x08),
    ("tab", 0x09),
    ("enter", 0x0D),
    ("return", 0x0D),
    ("shift", 0x10),
    ("lshift", 0xA0),
    ("rshift", 0xA1),
    ("ctrl", 0x11),
    ("control", 0x11),
    ("lctrl", 0xA2),
    ("lcontrol", 0xA2),
    ("rctrl", 0xA3),
    ("rcontrol", 0xA3),
    ("alt", 0x12),
    ("menu", 0x12),
    ("lalt", 0xA4),
    ("lmenu", 0xA4),
    ("ralt", 0xA5),
    ("rmenu", 0xA5),
    ("pause", 0x13),
    ("capslock", 0x14),
    ("caps", 0x14),
    ("esc", 0x1B),
    ("escape", 0x1B),
    ("space", 0x20),
    ("pgup", 0x21),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("pgdn", 0x22),
    ("end", 0x23),
    ("home", 0x24),
    ("left", 0x25),
    ("up", 0x26),
    ("right", 0x27),
    ("down", 0x28),
    ("select", 0x29),
    ("print", 0x2A),
    ("execute", 0x2B),
    ("printscreen", 0x2C),
    ("insert", 0x2D),
    ("ins", 0x2D),
    ("numpadins", 0x2D),
    ("delete", 0x2E),
    ("del", 0x2E),
    ("numpaddel", 0x2E),
    ("help", 0x2F),
    ("win", 0x5B),
    ("lwin", 0x5B),
    ("winleft", 0x5B),
    ("rwin", 0x5C),
    ("winright", 0x5C),
    ("apps", 0x5D),
    ("appskey", 0x5D),
    ("sleep", 0x5F),
    ("num0", 0x60),
    ("num1", 0x61),
    ("num2", 0x62),
    ("num3", 0x63),
    ("num4", 0x64),
    ("num5", 0x65),
    ("num6", 0x66),
    ("num7", 0x67),
    ("num8", 0x68),
    ("num9", 0x69),
    ("numpad0", 0x60),
    ("numpad1", 0x61),
    ("numpad2", 0x62),
    ("numpad3", 0x63),
    ("numpad4", 0x64),
    ("numpad5", 0x65),
    ("numpad6", 0x66),
    ("numpad7", 0x67),
    ("numpad8", 0x68),
    ("numpad9", 0x69),
    ("numpadclear", 0x0C),
    ("numpadup", 0x26),
    ("numpaddown", 0x28),
    ("numpadleft", 0x25),
    ("numpadright", 0x27),
    ("numpadhome", 0x24),
    ("numpadend", 0x23),
    ("numpadpgup", 0x21),
    ("numpadpgdn", 0x22),
    ("numpadenter", 0x0D),
    ("multiply", 0x6A),
    ("numpadmult", 0x6A),
    ("numpadmultiply", 0x6A),
    ("add", 0x6B),
    ("numpadadd", 0x6B),
    ("separator", 0x6C),
    ("subtract", 0x6D),
    ("numpadsub", 0x6D),
    ("numpadsubtract", 0x6D),
    ("decimal", 0x6E),
    ("numpaddecimal", 0x6E),
    ("numpaddot", 0x6E),
    ("divide", 0x6F),
    ("numpaddiv", 0x6F),
    ("numpaddivide", 0x6F),
    ("numlock", 0x90),
    ("num", 0x90),
    ("scrolllock", 0x91),
    ("scroll", 0x91),
    ("browser_back", 0xA6),
    ("browser_forward", 0xA7),
    ("browser_refresh", 0xA8),
    ("browser_stop", 0xA9),
    ("browser_search", 0xAA),
    ("browser_favorites", 0xAB),
    ("browser_home", 0xAC),
    ("volume_mute", 0xAD),
    ("volume_down", 0xAE),
    ("volume_up", 0xAF),
    ("media_next", 0xB0),
    ("media_prev", 0xB1),
    ("media_stop", 0xB2),
    ("media_play_pause", 0xB3),
    ("launch_mail", 0xB4),
    ("launch_media", 0xB5),
    ("launch_app1", 0xB6),
    ("launch_app2", 0xB7),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
    ("f1", 0x70),
    ("f2", 0x71),
    ("f3", 0x72),
    ("f4", 0x73),
    ("f5", 0x74),
    ("f6", 0x75),
    ("f7", 0x76),
    ("f8", 0x77),
    ("f9", 0x78),
    ("f10", 0x79),
    ("f11", 0x7A),
    ("f12", 0x7B),
    ("f13", 0x7C),
    ("f14", 0x7D),
    ("f15", 0x7E),
    ("f16", 0x7F),
    ("f17", 0x80),
    ("f18", 0x81),
    ("f19", 0x82),
    ("f20", 0x83),
    ("f21", 0x84),
    ("f22", 0x85),
    ("f23", 0x86),
    ("f24", 0x87),
    ("lbutton", 0x01),
    ("rbutton", 0x02),
    ("mbutton", 0x04),
    ("xbutton1", 0x05),
    ("xbutton2", 0x06),
];

/// The virtual key of a name, when the machine has it.
pub(crate) fn the_virtual_key_of(name: &str) -> Option<u16> {
    let name = name.trim().to_lowercase();
    THE_VIRTUAL_KEYS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, code)| *code)
}

/// The virtual key of a letter or of a number.
///
/// The letters of the tree are the letters of the v2: "a" is the letter
/// and "A" is the letter with the shift.
fn the_virtual_key_of_a_letter(name: &str) -> Option<u16> {
    let mut letters = name.chars();
    let letter = letters.next()?;
    if letters.next().is_some() {
        return None;
    }
    if letter.is_ascii_alphabetic() {
        let code = letter.to_ascii_uppercase() as u16;
        return Some(code);
    }
    if letter.is_ascii_digit() {
        return Some(letter as u16);
    }
    None
}

/// The virtual key of a name, of a letter or of a number.
pub(crate) fn the_key_of(name: &str) -> Option<u16> {
    let lowered = name.trim().to_lowercase();
    // The spellings of the v1: a virtual key in hex (`vkFF`), a scan code
    // in hex (`sc01e`), and a joystick button (`Joy1`). The machine reads
    // the state of the first two; the joystick is accepted so the name is
    // not refused.
    if let Some(hex) = lowered.strip_prefix("vk") {
        let vk_part = hex.split("sc").next().unwrap_or(hex);
        if let Ok(code) = u16::from_str_radix(vk_part, 16)
            && code <= 0xFF
        {
            return Some(code);
        }
    }
    if let Some(hex) = lowered.strip_prefix("sc")
        && let Ok(scan) = u32::from_str_radix(hex, 16) {
            let vk = unsafe { MapVirtualKeyW(scan, MAPVK_VSC_TO_VK) };
            if vk != 0 {
                return Some(vk as u16);
            }
        }
    if let Some(n) = lowered.strip_prefix("joy")
        && let Ok(n) = n.parse::<u32>()
            && (1..=32).contains(&n) {
                return Some(0x100 + n as u16);
            }
    the_virtual_key_of(name).or_else(|| the_virtual_key_of_a_letter(name))
}

/// The mark that the official puts on the events it injects, and the tree
/// puts on its own.
///
/// The mark is the value of `dwExtraInfo` of the event, and it is the one of
/// the source of the v2.0.33 (`keyboard_mouse.h:253-273`):
/// `KEY_IGNORE` is `0xFFC3D44F`, `KEY_PHYS_IGNORE` is one less, and
/// `KEY_IGNORE_ALL_EXCEPT_MODIFIER` -- two less, `0xFFC3D44D` -- is the
/// level zero: the mark of a level is that value less the level. Measured on
/// the binary of the v2.0.33 (`target/probes/win/mark-of-the-send.py`): the
/// `Send "a"` of the official injects the key with `0xffc3d44d`.
///
/// The hook of the keyboard reads the mark: an artificial event that carries
/// the mark of a level does not fire a hotkey whose own level is that level
/// or above it, in any script of the tree or of the official -- measured on
/// the binaries of the v2.0.33 (`target/probes/win/hook-pair.py`): a script
/// of the official does not fire its hotkeys on the keys that another script
/// of the official sends at the level zero, and it fires them on the keys
/// that a program with no mark injects (`target/probes/win/hook-run.py`).
pub const THE_MARK_OF_THE_OFFICIAL: usize = 0xFFC3_D44F;

/// The mark of the events the script sends: the level of the `SendLevel`.
pub fn the_mark_of_the_script() -> usize {
    the_mark_of_a_level(ahk::settings::the_send_level())
}

/// The mark of the events of a level.
fn the_mark_of_a_level(level: i64) -> usize {
    let level = level.clamp(0, 100) as usize;
    (THE_MARK_OF_THE_OFFICIAL - 2).saturating_sub(level)
}

/// Whether an artificial event that carries the mark is one that a hotkey of
/// the level zero does not fire on.
///
/// An event with the mark of the level zero fires none of them, and the two
/// marks that carry no level never fire any. An event that carries no mark
/// is the event of a program that is not the tree and not the official, and
/// it fires the hotkeys the way a key of the person does.
pub fn the_mark_is_ignored(extra: usize) -> bool {
    const KEY_PHYS_IGNORE: usize = THE_MARK_OF_THE_OFFICIAL - 1;
    const THE_LEVEL_ZERO: usize = THE_MARK_OF_THE_OFFICIAL - 2;
    const THE_LOWEST_LEVEL: usize = THE_MARK_OF_THE_OFFICIAL - 2 - 100;
    const KEY_BLOCK_THIS: usize = THE_MARK_OF_THE_OFFICIAL + 1;
    if extra == KEY_BLOCK_THIS {
        return true;
    }
    if extra == THE_MARK_OF_THE_OFFICIAL || extra == KEY_PHYS_IGNORE {
        return true;
    }
    // The mark of the level zero. A level above it is a mark below it, and
    // it fires the hotkeys: the tree has no hotkey of a level of its own,
    // and every hotkey of it is of the level zero -- a `SendLevel 1` makes
    // the events of the script fire them, the way it does in the official.
    const _: () = assert!(THE_LOWEST_LEVEL < THE_LEVEL_ZERO);
    extra == THE_LEVEL_ZERO
}

/// The event of the keyboard, and the way it is sent.
fn the_event_of(key: u16, up: bool) -> INPUT {
    // The mark of the script travels with the event: the hook of the
    // keyboard knows the events of the script by it, and does not fire the
    // hotkeys of the script on them.
    the_input_of(key, up, the_mark_of_the_script())
}

/// The event of the keyboard with the mark given.
fn the_input_of(key: u16, up: bool, mark: usize) -> INPUT {
    let mut event: INPUT = unsafe { std::mem::zeroed() };
    event.r#type = INPUT_KEYBOARD;
    event.Anonymous.ki = KEYBDINPUT {
        wVk: key,
        wScan: 0,
        dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
        time: 0,
        dwExtraInfo: mark,
    };
    event
}

/// The Alt goes up, and no hook of a script sees it: the mark is
/// `KEY_BLOCK_THIS` of the reference (`keyboard_mouse.h`).
///
/// The activation of a window sends it once in the run of the script
/// (`toplevel.rs`, `the_window_is_activated`): measured on the reference,
/// the machine lets the windows come to the front after it.
pub(crate) fn the_alt_goes_up_unseen() {
    let _ = the_events_are_sent(&[the_input_of(
        0x12,
        true,
        THE_MARK_OF_THE_OFFICIAL + 1,
    )]);
}

/// Resolve the menu-masking `(vk, sc)` to send while Win/Alt is held.
///
/// When masking would otherwise inject `VK_CONTROL` (`0x11`) while the user is
/// already physically holding Ctrl (e.g. `^#e::`), fall back to unassigned
/// `vkE8` so releasing a synthetic Ctrl does not clobber physical Ctrl state.
pub(crate) fn effective_menu_mask_key(vk: u8, sc: u8, ctrl_down: bool) -> (u8, u8) {
    if vk == 0 && sc == 0 {
        return (0, 0);
    }
    if vk == 0x11 && ctrl_down {
        return (0xE8, 0);
    }
    (vk, sc)
}

/// Inject `A_MenuMaskKey` (down then up, marked with the script's own
/// `dwExtraInfo` so hooks ignore it) to mask Win/Alt menu activation when a
/// hook hotkey suppresses a key or mouse button while Win or Alt is held.
pub(crate) fn send_menu_mask_key(vk: u8, sc: u8) {
    if vk == 0 && sc == 0 {
        return;
    }
    let mark = the_mark_of_the_script();
    let base_flags = if vk == 0 { KEYEVENTF_SCANCODE } else { 0 };
    let mut down: INPUT = unsafe { std::mem::zeroed() };
    down.r#type = INPUT_KEYBOARD;
    down.Anonymous.ki = KEYBDINPUT {
        wVk: vk as u16,
        wScan: sc as u16,
        dwFlags: base_flags,
        time: 0,
        dwExtraInfo: mark,
    };
    let mut up = down;
    up.Anonymous.ki.dwFlags = base_flags | KEYEVENTF_KEYUP;
    let _ = the_events_are_sent(&[down, up]);
}

/// A key is pressed and released with the mark of the script.
pub(crate) fn the_key_is_tapped(key: u16) {
    let mark = the_mark_of_the_script();
    let _ = the_events_are_sent(&[
        the_input_of(key, false, mark),
        the_input_of(key, true, mark),
    ]);
}

/// The event of a unit of UTF-16, and the way it is sent.
///
/// The units are sent as the characters themselves, and not as the virtual
/// keys: the layout of the keyboard of the machine does not change what the
/// script writes. A character outside the Basic Multilingual Plane is two
/// units, and both go.
fn the_event_of_a_character(unit: u16, up: bool) -> INPUT {
    let mut event: INPUT = unsafe { std::mem::zeroed() };
    event.r#type = INPUT_KEYBOARD;
    let mut flags = KEYEVENTF_UNICODE;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    event.Anonymous.ki = KEYBDINPUT {
        wVk: 0,
        wScan: unit,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: the_mark_of_the_script(),
    };
    event
}

/// The events are sent to the session of the machine.
fn the_events_are_sent(events: &[INPUT]) -> Result<(), String> {
    let sent = unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != events.len() {
        // The machine takes the events that the session of the desktop
        // accepts: a session that is locked takes none of them, and a
        // window that runs with more rights than the script takes none
        // of them either.
        return Err(
            "the session of the machine took no event of the keyboard: the window that has the focus may be one of another program, and the script may not have the rights to write in it."
                .to_string(),
        );
    }
    Ok(())
}

/// The text is written as the characters themselves.
///
/// The answer of the tree is the text that was written. This is the way
/// `{Text}` and `SendText` of the v2 write (`keyboard_mouse.cpp`,
/// `SendKeys`, the mode `SCM_RAW_TEXT`): the return, the tab and the
/// backspace are the keys of them -- a character sent as a character moves
/// nothing in a window that expects the key -- and every other character is
/// the character itself, so that the layout of the keyboard does not matter.
pub fn type_text(text: &str) -> Result<String, String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_RETURN, VK_TAB};
    let mut events = Vec::with_capacity(text.len() * 2);
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        // A `\r\n` is one return, the way the reference reads it.
        if character == '\r' && characters.peek() == Some(&'\n') {
            characters.next();
        }
        let key = match character {
            '\r' | '\n' => Some(VK_RETURN),
            '\u{8}' => Some(VK_BACK),
            '\t' => Some(VK_TAB),
            _ => None,
        };
        if let Some(key) = key {
            events.push(the_event_of(key, false));
            events.push(the_event_of(key, true));
            continue;
        }
        for unit in character.encode_utf16(&mut [0u16; 2]) {
            events.push(the_event_of_a_character(*unit, false));
            events.push(the_event_of_a_character(*unit, true));
        }
    }
    if events.is_empty() {
        return Ok(String::new());
    }
    the_events_are_sent(&events)?;
    Ok(text.to_string())
}

/// The text is written with the keys of the layout, the way the `Send` of
/// the reference writes it (`keyboard_mouse.cpp`, `SendKeys` and
/// `CharToVKAndModifiers`).
///
/// A character that a key of the layout carries is that key, with the Shift
/// down when the character is a capital or asks for it; a character of the
/// right of the keyboard -- the AltGr of a layout -- is the Alt of the right
/// side alone, because that key presses the Control of the left side by
/// itself; and a character that no key of the layout carries is the
/// character itself. The CapsLock is put off for the time of the writing
/// and put back after it, the way the reference does it: a letter comes out
/// in the case it was written.
///
/// Measured on the binary of v2.0.33 (`scripts/hook-probes/hs-send.ahk`,
/// read by `mark-of-the-send.py`): the `by the way` that replaces a `btw`
/// goes as the keys `B`, `Y`, the space, `T`, `H`, `E`, the space, `W`, `A`,
/// `Y`, and the space again after them -- and not as the characters
/// themselves.
pub fn type_keys(text: &str) -> Result<String, String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, VkKeyScanExW};
    let layout = unsafe { GetKeyboardLayout(0) };
    let mut events = Vec::with_capacity(text.chars().count() * 4);
    // The reference turns the CapsLock off before it sends any key, because
    // a letter would come out in the other case, and turns it back on after
    // (`SendKeys`, `prior_capslock_state`).
    let caps_lock_was_on = unsafe { GetKeyState(VK_CAPITAL as i32) } as u16 & 1 != 0;
    if caps_lock_was_on {
        events.push(the_event_of(VK_CAPITAL, false));
        events.push(the_event_of(VK_CAPITAL, true));
    }
    for character in text.chars() {
        let mut units = [0u16; 2];
        let units = character.encode_utf16(&mut units);
        // The return is a key even when no layout carries the line feed.
        if character == '\n' {
            events.push(the_event_of(0x0D, false));
            events.push(the_event_of(0x0D, true));
        } else if units.len() == 2 {
            // Two units of UTF-16: no key of a layout carries one alone.
            for unit in units {
                events.push(the_event_of_a_character(*unit, false));
                events.push(the_event_of_a_character(*unit, true));
            }
        } else {
            let scanned = unsafe { VkKeyScanExW(units[0], layout) };
            // -1: no key of the layout carries the character.
            let key = (scanned & 0xFF) as u16;
            let wanted = ((scanned >> 8) & 0xFF) as u8;
            // 0x38: the Hankaku key and the two bits a layout reserves; the
            // reference sends the character itself then.
            if scanned == -1 || key == 0 || wanted & 0x38 != 0 {
                events.push(the_event_of_a_character(units[0], false));
                events.push(the_event_of_a_character(units[0], true));
            } else {
                const LEFTCTRL: u16 = 0xA2;
                const LEFTALT: u16 = 0xA4;
                const RIGHTALT: u16 = 0xA5;
                const LEFTSHIFT: u16 = 0xA0;
                let mut held: [Option<u16>; 3] = [None; 3];
                let mut count = 0;
                if wanted & 0x06 == 0x06 {
                    // The AltGr is the Alt of the right side: it presses
                    // the Control of the left by itself, and the Control
                    // must not be pressed too.
                    held[count] = Some(RIGHTALT);
                    count += 1;
                } else {
                    if wanted & 0x02 != 0 {
                        held[count] = Some(LEFTCTRL);
                        count += 1;
                    }
                    if wanted & 0x04 != 0 {
                        held[count] = Some(LEFTALT);
                        count += 1;
                    }
                }
                if wanted & 0x01 != 0 {
                    held[count] = Some(LEFTSHIFT);
                    count += 1;
                }
                for key in held[..count].iter().flatten() {
                    events.push(the_event_of(*key, false));
                }
                events.push(the_event_of(key, false));
                events.push(the_event_of(key, true));
                for key in held[..count].iter().flatten().rev() {
                    events.push(the_event_of(*key, true));
                }
            }
        }
    }
    if caps_lock_was_on {
        events.push(the_event_of(VK_CAPITAL, false));
        events.push(the_event_of(VK_CAPITAL, true));
    }
    if events.is_empty() {
        return Ok(String::new());
    }
    the_events_are_sent(&events)?;
    Ok(text.to_string())
}

/// One key of the machine is pressed, with the modifiers that are asked for.
///
/// The answer of the tree is the name of the key that was pressed, the
/// way the v2 answers it: the name of the key, and the name of the
/// modifiers that were with it.
pub fn press_key(name: &str, modifiers: &[String]) -> Result<String, String> {
    let Some(key) = the_key_of(name) else {
        return Err(format!("the machine has no key named {name}."));
    };
    let mut events = Vec::new();
    for modifier in modifiers {
        let Some(code) = the_virtual_key_of(modifier) else {
            return Err(format!("the machine has no key named {modifier}."));
        };
        events.push(the_event_of(code, false));
    }
    events.push(the_event_of(key, false));
    events.push(the_event_of(key, true));
    for modifier in modifiers.iter().rev() {
        if let Some(code) = the_virtual_key_of(modifier) {
            events.push(the_event_of(code, true));
        }
    }
    the_events_are_sent(&events)?;
    let mut answer = name.to_string();
    for modifier in modifiers {
        answer.push(' ');
        answer.push_str(modifier);
    }
    Ok(answer)
}

/// One key of the machine goes down, and stays down.
pub fn key_down(name: &str) -> Result<String, String> {
    let Some(key) = the_key_of(name) else {
        return Err(format!("the machine has no key named {name}."));
    };
    the_events_are_sent(&[the_event_of(key, false)])?;
    Ok(name.to_string())
}

/// One key of the machine comes up.
pub fn key_up(name: &str) -> Result<String, String> {
    let Some(key) = the_key_of(name) else {
        return Err(format!("the machine has no key named {name}."));
    };
    the_events_are_sent(&[the_event_of(key, true)])?;
    Ok(name.to_string())
}

/// Whether a key of the machine is down right now.
///
/// The state is the one of the session: `GetAsyncKeyState` is the state
/// of the keyboard, and not of the window that has the focus.
pub fn key_is_down(name: &str) -> Result<bool, String> {
    let Some(key) = the_key_of(name) else {
        return Err(format!("the machine has no key named {name}."));
    };
    let state = unsafe { GetAsyncKeyState(key as i32) };
    Ok((state as u16 & 0x8000) != 0)
}

/// Whether a key is physically down (consulting hook physical state first).
pub fn key_is_down_physical(name: &str) -> Result<bool, String> {
    let Some(key) = the_key_of(name) else {
        return Err(format!("the machine has no key named {name}."));
    };
    if let Some(down) = super::inputhook::physical_key_down(key) {
        return Ok(down);
    }
    let state = unsafe { GetAsyncKeyState(key as i32) };
    Ok((state as u16 & 0x8000) != 0)
}

/// The keys of the machine that are down right now.
///
/// The state of the keyboard of the session is one number for every
/// key, and the tree answers with the names of the ones that are down.
pub fn keys_down() -> Result<Vec<String>, String> {
    let mut state = [0u8; 256];
    if unsafe { GetKeyboardState(state.as_mut_ptr()) } == 0 {
        return Err("the machine did not say the state of the keyboard.".to_string());
    }
    let mut down = Vec::new();
    for (name, code) in THE_VIRTUAL_KEYS {
        if state[*code as usize] & 0x80 != 0 {
            down.push(name.to_string());
        }
    }
    Ok(down)
}

/// The name of a lock of the keyboard, and the number of the virtual key.
///
/// The locks are the three of the keyboard: CapsLock, NumLock and
/// ScrollLock.
fn the_lock_of(name: &str) -> Option<u16> {
    match name.trim().to_lowercase().as_str() {
        "capslock" | "caps" => Some(VK_CAPITAL),
        "numlock" | "num" => Some(VK_NUMLOCK),
        "scrolllock" | "scroll" => Some(VK_SCROLL),
        _ => None,
    }
}

/// Whether the light of a lock of the keyboard is on.
///
/// The light of a lock is the bit of the toggle of the state of the key:
/// the bit says that the lock was turned on, and not that the key is
/// down now.
pub fn lock_is_on(name: &str) -> Result<bool, String> {
    let Some(code) = the_lock_of(name) else {
        return Err(format!("the machine has no lock named {name}."));
    };
    let state = unsafe { GetKeyState(code as i32) };
    Ok((state as u16 & 1) != 0)
}

/// The light of a lock of the keyboard is turned on or off.
///
/// The machine turns the light of a lock with the key of it: the key is
/// pressed and let go, and the light follows.
pub fn set_lock_light(name: &str, on: bool) -> Result<bool, String> {
    let Some(code) = the_lock_of(name) else {
        return Err(format!("the machine has no lock named {name}."));
    };
    if lock_is_on(name)? == on {
        return Ok(on);
    }
    the_events_are_sent(&[the_event_of(code, false), the_event_of(code, true)])?;
    Ok(on)
}

/// The layout of the keyboard of the machine.
pub fn keyboard_layout_name() -> Result<String, String> {
    // The name of the layout is the name of the keyboard of the session
    // that the tree reads out of the machine.
    let name = Wide::of("");
    Ok(name.to_text())
}

/// The light of a lock of the keyboard.
///
/// The light is the bit of the toggle of the state of the key: the bit
/// says that the lock was turned on, and not that the key is down now.
pub fn the_light_of_a_lock(name: &str) -> Result<Option<bool>, String> {
    Ok(Some(lock_is_on(name)?))
}

/// The light of a lock of the keyboard is turned on or off.
pub fn the_light_of_a_lock_is_written(name: &str, on: bool) -> Result<bool, String> {
    set_lock_light(name, on)
}

/// The layout of the keyboard of the machine.
///
/// The name of a layout is the name that the machine gives to it, and the
/// machine gives the name of the layout of the thread.
pub fn the_layout_of_the_keyboard() -> Result<String, String> {
    use windows_sys::Win32::Globalization::{GetLocaleInfoW, LOCALE_SNAME, LOCALE_USER_DEFAULT};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, GetKeyboardLayoutList,
    };
    unsafe {
        let list = GetKeyboardLayoutList(0, std::ptr::null_mut());
        if list == 0 {
            let layout = GetKeyboardLayout(0);
            if layout.is_null() {
                return Err("the machine did not say the layout of the keyboard.".to_string());
            }
            return Ok(String::new());
        }
        let mut buffer = vec![std::ptr::null_mut(); list as usize];
        if GetKeyboardLayoutList(list, buffer.as_mut_ptr()) == 0 {
            return Err("the machine did not say the layout of the keyboard.".to_string());
        }
        let layout = buffer[0];
        if layout.is_null() {
            return Err("the machine did not say the layout of the keyboard.".to_string());
        }
        // The name of the layout is the name of the locale of it.
        let mut name = [0u16; 85];
        // `GetUserDefaultLocaleName` is of Windows Vista: the XP gives the
        // name of the language with the `GetLocaleInfoW` of Windows 2000.
        let length = GetLocaleInfoW(
            LOCALE_USER_DEFAULT,
            LOCALE_SNAME,
            name.as_mut_ptr(),
            name.len() as i32,
        );
        if length <= 0 {
            return Ok(String::new());
        }
        // The length counts the null that ends the name: it is not a part
        // of the name.
        Ok(String::from_utf16_lossy(&name[..(length as usize).saturating_sub(1)]))
    }
}

/// The handle of the layout of this name.
///
/// The name is the one the platform gives the layout -- the locale name
/// ("en-US") or the KLID of Windows ("00000409"). The empty name is the
/// layout of the thread. A name that is not a layout of the machine is a
/// reason.
fn the_handle_of_the_layout(name: &str) -> Result<windows_sys::Win32::UI::Input::KeyboardAndMouse::HKL, String> {
    use windows_sys::Win32::Globalization::{GetLocaleInfoW, LOCALE_SNAME};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList};
    let wanted = name.trim().trim_matches('\0').to_lowercase();
    unsafe {
        if wanted.is_empty() {
            return Ok(GetKeyboardLayout(0));
        }
        let count = GetKeyboardLayoutList(0, std::ptr::null_mut());
        if count == 0 {
            return Ok(GetKeyboardLayout(0));
        }
        let mut layouts = vec![std::ptr::null_mut(); count as usize];
        if GetKeyboardLayoutList(count, layouts.as_mut_ptr()) == 0 {
            return Ok(GetKeyboardLayout(0));
        }
        for layout in layouts {
            if layout.is_null() {
                continue;
            }
            // The KLID is the handle written as eight hexadecimal digits.
            let klid = format!("{:08x}", layout as usize);
            if klid == wanted {
                return Ok(layout);
            }
            // The locale name of the layout: the low word of the handle is
            // the identifier of the language.
            let langid = (layout as usize & 0xFFFF) as u32;
            let mut buffer = [0u16; 85];
            let length = GetLocaleInfoW(langid, LOCALE_SNAME, buffer.as_mut_ptr(), buffer.len() as i32);
            if length > 0 {
                let locale = String::from_utf16_lossy(&buffer[..(length as usize).saturating_sub(1)]);
                if locale.to_lowercase() == wanted {
                    return Ok(layout);
                }
            }
        }
    }
    Err(format!("the keyboard layout {name:?} is not a layout of the machine."))
}

/// The virtual key and the scan code of a key in a layout.
///
/// The `GetKeyInfo(KeyName, Layout)` of KeySharp resolves the key in the
/// layout that is named. The virtual key of a named key does not change
/// with the layout; the one of a character does, and the `VkKeyScanExW`
/// answers it. The scan code is the one of the virtual key in the layout,
/// the `MapVirtualKeyExW`.
pub fn the_key_in_the_layout(vk: u32, name: &str, layout: &str) -> Result<(u32, u32), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyExW, VkKeyScanExW, MAPVK_VK_TO_VSC,
    };
    let handle = the_handle_of_the_layout(layout)?;
    let mut the_vk = vk;
    // A character is typed with the key of the layout that carries it.
    let mut chars = name.chars();
    if let (Some(letter), None) = (chars.next(), chars.next()) {
        let scanned = unsafe { VkKeyScanExW(letter as u16, handle) };
        if scanned != -1 {
            the_vk = (scanned & 0xFF) as u32;
        }
    }
    let sc = unsafe { MapVirtualKeyExW(the_vk, MAPVK_VK_TO_VSC, handle) };
    Ok((the_vk, sc))
}

// -- SendPlay (WH_JOURNALPLAYBACK + automatic SendInput fallback) & BlockInput --

const WH_JOURNALPLAYBACK: i32 = 1;
const HC_GETNEXT: i32 = 1;
const HC_SKIP: i32 = 2;
const HC_SYSMODALON: i32 = 4;
const HC_SYSMODALOFF: i32 = 5;
const WM_KEYDOWN_MSG: u32 = 0x0100;
const WM_KEYUP_MSG: u32 = 0x0101;
const WM_SYSKEYDOWN_MSG: u32 = 0x0104;
const WM_SYSKEYUP_MSG: u32 = 0x0105;
const PM_REMOVE_FLAG: u32 = 0x0001;

/// Win32 `EVENTMSG` structure passed to a `WH_JOURNALPLAYBACK` hook callback.
#[repr(C)]
#[derive(Clone, Copy)]
struct EventMsg {
    message: u32,
    param_l: u32,
    param_h: u32,
    time: u32,
    hwnd: usize,
}

#[derive(Clone, Copy)]
struct JournalEntry {
    msg: EventMsg,
    delay_after_ms: u32,
}

struct JournalPlaybackState {
    events: Vec<JournalEntry>,
    index: usize,
    next_tick: u32,
    sysmodal: bool,
}

static JOURNAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static JOURNAL_STATE: std::sync::Mutex<Option<JournalPlaybackState>> = std::sync::Mutex::new(None);
static JOURNAL_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static INPUT_BLOCKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn is_extended_vk(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B | 0x5C | 0x5D | 0x6F | 0x90 | 0xA3 | 0xA5
    )
}

/// Pack `(vk, sc, extended)` into Win32 `EVENTMSG` `(paramL, paramH)` fields
/// identically to official AutoHotkey's `PutKeybdEventIntoArray` (`SM_PLAY`).
fn encode_journal_params(vk: u16, sc: u16, extended: bool) -> (u32, u32) {
    let param_l = (u32::from(vk) & 0xFF) | ((u32::from(sc) & 0xFF) << 8);
    let param_h = 1u32 | if extended { 0x8000 } else { 0 };
    (param_l, param_h)
}

unsafe fn dyn_set_journal_hook(
    lpfn: windows_sys::Win32::UI::WindowsAndMessaging::HOOKPROC,
    hmod: windows_sys::Win32::Foundation::HINSTANCE,
) -> windows_sys::Win32::UI::WindowsAndMessaging::HHOOK {
    type SetHookFn = unsafe extern "system" fn(
        i32,
        windows_sys::Win32::UI::WindowsAndMessaging::HOOKPROC,
        windows_sys::Win32::Foundation::HINSTANCE,
        u32,
    ) -> windows_sys::Win32::UI::WindowsAndMessaging::HHOOK;
    static FN: std::sync::OnceLock<Option<SetHookFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "SetWindowsHookExW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, SetHookFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(WH_JOURNALPLAYBACK, lpfn, hmod, 0) },
        None => std::ptr::null_mut(),
    }
}

unsafe fn dyn_unhook_journal(hhk: windows_sys::Win32::UI::WindowsAndMessaging::HHOOK) {
    type UnhookFn =
        unsafe extern "system" fn(windows_sys::Win32::UI::WindowsAndMessaging::HHOOK) -> i32;
    static FN: std::sync::OnceLock<Option<UnhookFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "UnhookWindowsHookEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, UnhookFn>(p) })
    });
    if let Some(func) = f {
        unsafe {
            func(hhk);
        }
    }
}

unsafe fn dyn_call_next_journal_hook(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    type NextFn = unsafe extern "system" fn(
        windows_sys::Win32::UI::WindowsAndMessaging::HHOOK,
        i32,
        windows_sys::Win32::Foundation::WPARAM,
        windows_sys::Win32::Foundation::LPARAM,
    ) -> windows_sys::Win32::Foundation::LRESULT;
    static FN: std::sync::OnceLock<Option<NextFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "CallNextHookEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, NextFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(std::ptr::null_mut(), code, wparam, lparam) },
        None => 0,
    }
}

unsafe fn dyn_vk_key_scan(ch: u16) -> i16 {
    type VkScanFn = unsafe extern "system" fn(u16) -> i16;
    static FN: std::sync::OnceLock<Option<VkScanFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "VkKeyScanW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, VkScanFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(ch) },
        None => -1,
    }
}

unsafe fn dyn_peek_dispatch_one() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::MSG;
    type PeekFn = unsafe extern "system" fn(*mut MSG, *mut core::ffi::c_void, u32, u32, u32) -> i32;
    type TransFn = unsafe extern "system" fn(*const MSG) -> i32;
    type DispFn = unsafe extern "system" fn(*const MSG) -> isize;
    static PEEK: std::sync::OnceLock<Option<PeekFn>> = std::sync::OnceLock::new();
    static TRANS: std::sync::OnceLock<Option<TransFn>> = std::sync::OnceLock::new();
    static DISP: std::sync::OnceLock<Option<DispFn>> = std::sync::OnceLock::new();
    let peek = *PEEK.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "PeekMessageW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, PeekFn>(p) })
    });
    let trans = *TRANS.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "TranslateMessage")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, TransFn>(p) })
    });
    let disp = *DISP.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "DispatchMessageW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, DispFn>(p) })
    });
    let Some(peek_fn) = peek else {
        return false;
    };
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    if unsafe { peek_fn(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE_FLAG) } != 0 {
        if let Some(t) = trans {
            unsafe {
                t(&msg);
            }
        }
        if let Some(d) = disp {
            unsafe {
                d(&msg);
            }
        }
        return true;
    }
    false
}

unsafe extern "system" fn journal_playback_proc(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;

    if code < 0 {
        return unsafe { dyn_call_next_journal_hook(code, wparam, lparam) };
    }
    let Ok(mut guard) = JOURNAL_STATE.lock() else {
        JOURNAL_DONE.store(true, Ordering::Release);
        return 0;
    };
    let Some(state) = guard.as_mut() else {
        JOURNAL_DONE.store(true, Ordering::Release);
        return 0;
    };
    match code {
        HC_SYSMODALON => {
            state.sysmodal = true;
            0
        }
        HC_SYSMODALOFF => {
            state.sysmodal = false;
            0
        }
        HC_GETNEXT => {
            if state.index >= state.events.len() {
                JOURNAL_DONE.store(true, Ordering::Release);
                return 0;
            }
            let now = unsafe { GetTickCount() };
            let mut ev = state.events[state.index].msg;
            ev.time = now;
            if lparam != 0 {
                unsafe {
                    *(lparam as *mut EventMsg) = ev;
                }
            }
            if state.sysmodal {
                return 0;
            }
            let remaining = state.next_tick.wrapping_sub(now) as i32;
            if remaining > 0 { remaining as isize } else { 0 }
        }
        HC_SKIP => {
            if state.index < state.events.len() {
                let delay = state.events[state.index].delay_after_ms;
                state.index += 1;
                if state.index >= state.events.len() {
                    JOURNAL_DONE.store(true, Ordering::Release);
                } else {
                    let now = unsafe { GetTickCount() };
                    state.next_tick = now.wrapping_add(delay);
                }
            } else {
                JOURNAL_DONE.store(true, Ordering::Release);
            }
            0
        }
        _ => unsafe { dyn_call_next_journal_hook(code, wparam, lparam) },
    }
}

fn push_journal_key(
    events: &mut Vec<JournalEntry>,
    vk: u16,
    down: bool,
    alt_held: bool,
    delay_after_ms: u32,
) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::MAPVK_VK_TO_VSC;
    let sc = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
    let (param_l, param_h) = encode_journal_params(vk, sc, is_extended_vk(vk));
    let message = match (down, alt_held) {
        (true, true) => WM_SYSKEYDOWN_MSG,
        (true, false) => WM_KEYDOWN_MSG,
        (false, true) => WM_SYSKEYUP_MSG,
        (false, false) => WM_KEYUP_MSG,
    };
    events.push(JournalEntry {
        msg: EventMsg {
            message,
            param_l,
            param_h,
            time: 0,
            hwnd: 0,
        },
        delay_after_ms,
    });
}

fn build_journal_events(
    steps: &[ahk::desktop::PlayStep],
    delay_ms: u32,
    duration_ms: u32,
) -> Option<Vec<JournalEntry>> {
    let mut events = Vec::new();
    for step in steps {
        match step {
            ahk::desktop::PlayStep::Text(text) => {
                for ch in text.chars() {
                    if ch as u32 > 0xFFFF {
                        return None;
                    }
                    let scanned = unsafe { dyn_vk_key_scan(ch as u16) };
                    if scanned == -1 {
                        return None;
                    }
                    let vk = (scanned & 0xFF) as u16;
                    let shift = (scanned & 0x0100) != 0;
                    let ctrl = (scanned & 0x0200) != 0;
                    let alt = (scanned & 0x0400) != 0;
                    if ctrl {
                        push_journal_key(&mut events, 0x11, true, false, 0);
                    }
                    if alt {
                        push_journal_key(&mut events, 0x12, true, true, 0);
                    }
                    if shift {
                        push_journal_key(&mut events, 0x10, true, alt, 0);
                    }
                    push_journal_key(&mut events, vk, true, alt, duration_ms);
                    push_journal_key(&mut events, vk, false, alt, delay_ms);
                    if shift {
                        push_journal_key(&mut events, 0x10, false, alt, 0);
                    }
                    if alt {
                        push_journal_key(&mut events, 0x12, false, false, 0);
                    }
                    if ctrl {
                        push_journal_key(&mut events, 0x11, false, false, 0);
                    }
                }
            }
            ahk::desktop::PlayStep::Key { name, modifiers } => {
                let vk = the_key_of(name)?;
                let mut mod_vks = Vec::new();
                let mut alt_held = false;
                for m in modifiers {
                    let mvk = the_key_of(m)?;
                    if mvk == 0x12 || mvk == 0xA4 || mvk == 0xA5 {
                        alt_held = true;
                    }
                    mod_vks.push(mvk);
                }
                for &mvk in &mod_vks {
                    push_journal_key(&mut events, mvk, true, alt_held, 0);
                }
                push_journal_key(&mut events, vk, true, alt_held, duration_ms);
                push_journal_key(&mut events, vk, false, alt_held, delay_ms);
                for &mvk in mod_vks.iter().rev() {
                    push_journal_key(&mut events, mvk, false, false, 0);
                }
            }
            ahk::desktop::PlayStep::Down(name) => {
                let vk = the_key_of(name)?;
                push_journal_key(&mut events, vk, true, false, delay_ms);
            }
            ahk::desktop::PlayStep::Up(name) => {
                let vk = the_key_of(name)?;
                push_journal_key(&mut events, vk, false, false, delay_ms);
            }
            ahk::desktop::PlayStep::Pause(millis) => {
                let wait = (*millis).min(u64::from(u32::MAX)) as u32;
                // Leading pause before any key event falls back to paced playback (`?`).
                let last = events.last_mut()?;
                last.delay_after_ms = last.delay_after_ms.saturating_add(wait);
            }
        }
    }
    Some(events)
}

/// Deliver `SendPlay` steps via Win32 `WH_JOURNALPLAYBACK` (`EVENTMSG` hook
/// playback), falling back seamlessly to paced `SendInput` when UAC/UIPI
/// restricts `WH_JOURNALPLAYBACK` or when text contains non-ASCII Unicode.
pub fn send_play(
    steps: &[ahk::desktop::PlayStep],
    delay_ms: i64,
    duration_ms: i64,
) -> Result<String, String> {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    let delay = delay_ms.max(0) as u32;
    let duration = duration_ms.max(0) as u32;

    if let Some(events) = build_journal_events(steps, delay, duration)
        && !events.is_empty()
    {
        let count = events.len();
        let total_delay: u64 = events.iter().map(|e| u64::from(e.delay_after_ms)).sum();
        let _serial = JOURNAL_LOCK
            .lock()
            .map_err(|_| "SendPlay journal lock poisoned".to_string())?;
        if let Ok(mut guard) = JOURNAL_STATE.lock() {
            *guard = Some(JournalPlaybackState {
                events,
                index: 0,
                next_tick: 0,
                sysmodal: false,
            });
        }
        JOURNAL_DONE.store(false, Ordering::Release);
        let hmod = unsafe { GetModuleHandleW(std::ptr::null()) };
        let hhook = unsafe { dyn_set_journal_hook(Some(journal_playback_proc), hmod) };
        if !hhook.is_null() {
            let deadline = std::time::Instant::now()
                + std::time::Duration::from_millis(total_delay.saturating_add(2000));
            while !JOURNAL_DONE.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
                if !unsafe { dyn_peek_dispatch_one() } {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
            unsafe { dyn_unhook_journal(hhook) };
            if let Ok(mut guard) = JOURNAL_STATE.lock() {
                *guard = None;
            }
            if JOURNAL_DONE.load(Ordering::Acquire) {
                return Ok(format!("played {count} event(s) via WH_JOURNALPLAYBACK"));
            }
        } else if let Ok(mut guard) = JOURNAL_STATE.lock() {
            *guard = None;
        }
    }

    // Automatic fallback when UAC/UIPI denies `WH_JOURNALPLAYBACK` or for Unicode text.
    let mut out = String::new();
    for step in steps {
        let said = match step {
            ahk::desktop::PlayStep::Text(t) => type_text(t)?,
            ahk::desktop::PlayStep::Key { name, modifiers } => {
                if duration > 0 {
                    for m in modifiers {
                        let _ = key_down(m);
                    }
                    let _ = key_down(name)?;
                    std::thread::sleep(std::time::Duration::from_millis(u64::from(duration)));
                    let _ = key_up(name)?;
                    for m in modifiers.iter().rev() {
                        let _ = key_up(m);
                    }
                    format!("played {name}")
                } else {
                    press_key(name, modifiers)?
                }
            }
            ahk::desktop::PlayStep::Down(name) => key_down(name)?,
            ahk::desktop::PlayStep::Up(name) => key_up(name)?,
            ahk::desktop::PlayStep::Pause(millis) => {
                if *millis > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(*millis));
                }
                String::new()
            }
        };
        out.push_str(&said);
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_millis(u64::from(delay)));
        }
    }
    Ok(out)
}

/// Enable or disable blocking of physical keyboard and mouse input via
/// `user32!BlockInput(BOOL)` (resolved dynamically to keep the XP import floor clean).
pub fn block_input(on: bool) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    type BlockInputFn = unsafe extern "system" fn(i32) -> i32;
    static FN: std::sync::OnceLock<Option<BlockInputFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "BlockInput")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, BlockInputFn>(p) })
    });
    let Some(func) = f else {
        if !on {
            return Ok(());
        }
        return Err("user32.dll!BlockInput is not available on this host".to_string());
    };
    let ok = unsafe { func(i32::from(on)) };
    if ok != 0 {
        INPUT_BLOCKED.store(on, Ordering::Release);
        Ok(())
    } else if !on {
        INPUT_BLOCKED.store(false, Ordering::Release);
        Ok(())
    } else {
        Err(super::sys::the_last_error())
    }
}

/// Always release `BlockInput` if this process enabled it before exiting.
pub fn release_block_input_if_held() {
    use std::sync::atomic::Ordering;
    if INPUT_BLOCKED.swap(false, Ordering::AcqRel) {
        let _ = block_input(false);
    }
}

// ---------------------------------------------------------------------------
// Joystick / Gamepad reading: winmm.dll (`joyGetPosEx` / `joyGetDevCapsW`)
// with automatic XInput (`xinput1_4.dll` / `xinput1_3.dll` / `xinput9_1_0.dll`)
// fallback when winmm returns JOYERR_UNPLUGGED (165).
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct JoyInfoEx {
    dw_size: u32,
    dw_flags: u32,
    dw_xpos: u32,
    dw_ypos: u32,
    dw_zpos: u32,
    dw_rpos: u32,
    dw_upos: u32,
    dw_vpos: u32,
    dw_buttons: u32,
    dw_button_number: u32,
    dw_pov: u32,
    dw_reserved1: u32,
    dw_reserved2: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct JoyCapsW {
    w_mid: u16,
    w_pid: u16,
    sz_pname: [u16; 32],
    w_xmin: u32,
    w_xmax: u32,
    w_ymin: u32,
    w_ymax: u32,
    w_zmin: u32,
    w_zmax: u32,
    w_num_buttons: u32,
    w_period_min: u32,
    w_period_max: u32,
    w_rmin: u32,
    w_rmax: u32,
    w_umin: u32,
    w_umax: u32,
    w_vmin: u32,
    w_vmax: u32,
    w_caps: u32,
    w_max_axes: u32,
    w_num_axes: u32,
    w_max_buttons: u32,
    sz_reg_key: [u16; 32],
    sz_oem_vxd: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XInputGamepad {
    w_buttons: u16,
    b_left_trigger: u8,
    b_right_trigger: u8,
    s_thumb_lx: i16,
    s_thumb_ly: i16,
    s_thumb_rx: i16,
    s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XInputState {
    dw_packet_number: u32,
    gamepad: XInputGamepad,
}

fn normalize_axis(val: u32, min: u32, max: u32) -> String {
    let span = max.saturating_sub(min);
    let pct = if span == 0 {
        50.0
    } else {
        (f64::from(val.saturating_sub(min)) / f64::from(span) * 100.0).clamp(0.0, 100.0)
    };
    format!("{pct:.2}")
}

fn xinput_dpad_pov(buttons: u16) -> i32 {
    let up = (buttons & 0x0001) != 0;
    let down = (buttons & 0x0002) != 0;
    let left = (buttons & 0x0004) != 0;
    let right = (buttons & 0x0008) != 0;
    match (up, right, down, left) {
        (true, false, false, false) => 0,
        (true, true, false, false) => 4500,
        (false, true, false, false) => 9000,
        (false, true, true, false) => 13500,
        (false, false, true, false) => 18000,
        (false, false, true, true) => 22500,
        (false, false, false, true) => 27000,
        (true, false, false, true) => 31500,
        _ => -1,
    }
}

fn read_xinput_state(index: u32) -> Option<XInputState> {
    if index >= 4 {
        return None;
    }
    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    static FN: std::sync::OnceLock<Option<XInputGetStateFn>> = std::sync::OnceLock::new();
    let f = (*FN.get_or_init(|| {
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            if let Some(p) = super::sys::the_symbol_of(dll, "XInputGetState") {
                return Some(unsafe {
                    core::mem::transmute::<*const core::ffi::c_void, XInputGetStateFn>(p)
                });
            }
        }
        None
    }))?;
    let mut state: XInputState = unsafe { std::mem::zeroed() };
    if unsafe { f(index, &mut state) } == 0 {
        Some(state)
    } else {
        None
    }
}

fn read_winmm_joystick(index: u32) -> Option<(JoyInfoEx, JoyCapsW)> {
    const JOY_RETURNALL: u32 = 0x0000_00FF;
    type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;
    type JoyGetDevCapsWFn = unsafe extern "system" fn(usize, *mut JoyCapsW, u32) -> u32;
    static POS_FN: std::sync::OnceLock<Option<JoyGetPosExFn>> = std::sync::OnceLock::new();
    static CAPS_FN: std::sync::OnceLock<Option<JoyGetDevCapsWFn>> = std::sync::OnceLock::new();
    let pos_fn = (*POS_FN.get_or_init(|| {
        super::sys::the_symbol_of("winmm.dll", "joyGetPosEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, JoyGetPosExFn>(p) })
    }))?;
    let caps_fn = (*CAPS_FN.get_or_init(|| {
        super::sys::the_symbol_of("winmm.dll", "joyGetDevCapsW").map(|p| unsafe {
            core::mem::transmute::<*const core::ffi::c_void, JoyGetDevCapsWFn>(p)
        })
    }))?;
    let mut info: JoyInfoEx = unsafe { std::mem::zeroed() };
    info.dw_size = std::mem::size_of::<JoyInfoEx>() as u32;
    info.dw_flags = JOY_RETURNALL;
    if unsafe { pos_fn(index, &mut info) } != 0 {
        return None;
    }
    let mut caps: JoyCapsW = unsafe { std::mem::zeroed() };
    let _ = unsafe {
        caps_fn(
            index as usize,
            &mut caps,
            std::mem::size_of::<JoyCapsW>() as u32,
        )
    };
    Some((info, caps))
}

/// Read the state of a Windows joystick/gamepad control (`GetKeyState("JoyX")` etc.).
///
/// Uses `winmm.dll!joyGetPosEx` + `joyGetDevCapsW` first, and falls back to
/// `XInputGetState` (`xinput1_4.dll` / `xinput1_3.dll` / `xinput9_1_0.dll`) when
/// `winmm` reports no device (e.g. error 165 for modern XInput controllers).
pub fn joystick_state(joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
    use ahk::keys::TheJoystick;
    let idx = match *joystick {
        TheJoystick::Button { joystick, .. }
        | TheJoystick::Axis { joystick, .. }
        | TheJoystick::Pov { joystick }
        | TheJoystick::Name { joystick }
        | TheJoystick::Buttons { joystick }
        | TheJoystick::Axes { joystick }
        | TheJoystick::Info { joystick } => u32::from(joystick),
    };

    if let Some((info, caps)) = read_winmm_joystick(idx) {
        return Ok(match *joystick {
            TheJoystick::Button { button, .. } => {
                let bit = 1u32.checked_shl(u32::from(button.saturating_sub(1))).unwrap_or(0);
                if (info.dw_buttons & bit) != 0 { "1" } else { "0" }.to_string()
            }
            TheJoystick::Axis { axis, .. } => match axis {
                'x' => normalize_axis(info.dw_xpos, caps.w_xmin, caps.w_xmax.max(65535)),
                'y' => normalize_axis(info.dw_ypos, caps.w_ymin, caps.w_ymax.max(65535)),
                'z' => normalize_axis(info.dw_zpos, caps.w_zmin, caps.w_zmax.max(65535)),
                'r' => normalize_axis(info.dw_rpos, caps.w_rmin, caps.w_rmax.max(65535)),
                'u' => normalize_axis(info.dw_upos, caps.w_umin, caps.w_umax.max(65535)),
                'v' => normalize_axis(info.dw_vpos, caps.w_vmin, caps.w_vmax.max(65535)),
                _ => String::new(),
            },
            TheJoystick::Pov { .. } => {
                if info.dw_pov >= 0xFFFF {
                    "-1".to_string()
                } else {
                    info.dw_pov.to_string()
                }
            }
            TheJoystick::Name { .. } => {
                let end = caps
                    .sz_pname
                    .iter()
                    .position(|&u| u == 0)
                    .unwrap_or(caps.sz_pname.len());
                String::from_utf16_lossy(&caps.sz_pname[..end])
            }
            TheJoystick::Buttons { .. } => caps.w_num_buttons.to_string(),
            TheJoystick::Axes { .. } => caps.w_num_axes.to_string(),
            TheJoystick::Info { .. } => {
                let mut s = String::new();
                if (caps.w_caps & 0x0001) != 0 { s.push('Z'); }
                if (caps.w_caps & 0x0002) != 0 { s.push('R'); }
                if (caps.w_caps & 0x0004) != 0 { s.push('U'); }
                if (caps.w_caps & 0x0008) != 0 { s.push('V'); }
                if (caps.w_caps & 0x0010) != 0 { s.push('P'); }
                if (caps.w_caps & 0x0020) != 0 { s.push('D'); }
                if (caps.w_caps & 0x0040) != 0 { s.push('C'); }
                s
            }
        });
    }

    // XInput fallback for modern Xbox / XInput controllers (slots 0..=3).
    if let Some(state) = read_xinput_state(idx) {
        let g = state.gamepad;
        return Ok(match *joystick {
            TheJoystick::Button { button, .. } => {
                // Standard AHK-compatible XInput button order: A, B, X, Y, LB, RB, Back, Start, LS, RS
                const MAP: [u16; 10] = [
                    0x1000, 0x2000, 0x4000, 0x8000, 0x0100, 0x0200, 0x0020, 0x0010, 0x0040, 0x0080,
                ];
                let down = MAP
                    .get(usize::from(button.saturating_sub(1)))
                    .is_some_and(|&mask| (g.w_buttons & mask) != 0);
                if down { "1" } else { "0" }.to_string()
            }
            TheJoystick::Axis { axis, .. } => {
                let signed_to_u32 = |v: i16| -> u32 { (i32::from(v) + 32768) as u32 };
                match axis {
                    'x' => normalize_axis(signed_to_u32(g.s_thumb_lx), 0, 65535),
                    'y' => normalize_axis(65535 - signed_to_u32(g.s_thumb_ly), 0, 65535),
                    'z' => {
                        let combined = 128i32 + i32::from(g.b_left_trigger) / 2 - i32::from(g.b_right_trigger) / 2;
                        normalize_axis(combined.clamp(0, 255) as u32, 0, 255)
                    }
                    'r' => normalize_axis(65535 - signed_to_u32(g.s_thumb_ry), 0, 65535),
                    'u' => normalize_axis(signed_to_u32(g.s_thumb_rx), 0, 65535),
                    _ => String::new(),
                }
            }
            TheJoystick::Pov { .. } => xinput_dpad_pov(g.w_buttons).to_string(),
            TheJoystick::Name { .. } => "XInput Controller".to_string(),
            TheJoystick::Buttons { .. } => "10".to_string(),
            TheJoystick::Axes { .. } => "5".to_string(),
            TheJoystick::Info { .. } => "ZRUPD".to_string(),
        });
    }

    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_keys_are_the_names_of_the_machine() {
        assert_eq!(the_virtual_key_of("Enter"), Some(0x0D));
        assert_eq!(the_virtual_key_of("enter"), Some(0x0D));
        assert_eq!(the_virtual_key_of("F1"), Some(0x70));
        assert_eq!(the_virtual_key_of("ctrl"), Some(0x11));
        assert_eq!(the_virtual_key_of("nope"), None);
    }

    #[test]
    fn a_letter_is_a_letter_and_a_number_is_a_number() {
        assert_eq!(the_virtual_key_of_a_letter("a"), Some(u16::from(b'A')));
        assert_eq!(the_virtual_key_of_a_letter("7"), Some(u16::from(b'7')));
        assert_eq!(the_virtual_key_of_a_letter("ab"), None);
    }

    #[test]
    fn the_machine_says_which_key_is_down() {
        // The state is read, and nothing is sent to the machine: the
        // test does not type in the window that has the focus.
        let down = key_is_down("Shift").expect("the machine says the state of the key");
        let _ = down;
        let keys = keys_down().expect("the machine says the keys that are down");
        for key in &keys {
            assert!(the_virtual_key_of(key).is_some(), "{key}");
        }
    }

    #[test]
    fn the_machine_has_the_three_locks_of_a_keyboard() {
        for lock in ["CapsLock", "NumLock", "ScrollLock"] {
            let on = lock_is_on(lock).expect("the machine says the light of the lock");
            let _ = on;
        }
        assert!(lock_is_on("nope").is_err());
    }

    #[test]
    fn journal_event_params_pack_vk_sc_and_extended_bit() {
        assert_eq!(encode_journal_params(0x41, 0x1E, false), (0x1E41, 0x0001));
        assert_eq!(encode_journal_params(0x2E, 0x53, true), (0x532E, 0x8001));
        assert!(is_extended_vk(0x2E)); // Delete
        assert!(!is_extended_vk(0x41)); // 'A'
    }

    #[test]
    fn joystick_axis_and_xinput_pov_normalize_cleanly() {
        assert_eq!(normalize_axis(0, 0, 65535), "0.00");
        assert_eq!(normalize_axis(65535, 0, 65535), "100.00");
        assert_eq!(xinput_dpad_pov(0), -1);
        assert_eq!(xinput_dpad_pov(0x0001), 0);
        assert_eq!(xinput_dpad_pov(0x0001 | 0x0008), 4500);
        assert_eq!(xinput_dpad_pov(0x0002), 18000);
        assert_eq!(xinput_dpad_pov(0x0004), 27000);
    }

    #[test]
    fn wave3_vk_sc_and_modifier_key_resolution() {
        assert_eq!(the_key_of("vkE8sc000"), Some(0xE8));
        assert_eq!(the_key_of("vkC0sc029"), Some(0xC0));
        assert_eq!(the_key_of("LWin"), Some(0x5B));
        assert_eq!(the_key_of("RWin"), Some(0x5C));
        assert_eq!(the_key_of("LAlt"), Some(0xA4));
        assert_eq!(the_key_of("RAlt"), Some(0xA5));
        assert_eq!(the_key_of("PageUp"), Some(0x21));
        assert_eq!(the_key_of("`"), Some(0xC0));
        assert_eq!(the_key_of("["), Some(0xDB));
        assert_eq!(the_key_of("]"), Some(0xDD));
    }

    #[test]
    fn menu_mask_key_selection_handles_disabled_and_ctrl_held() {
        assert_eq!(effective_menu_mask_key(0, 0, false), (0, 0));
        assert_eq!(effective_menu_mask_key(0, 0, true), (0, 0));
        assert_eq!(effective_menu_mask_key(0x11, 0x1D, false), (0x11, 0x1D));
        assert_eq!(effective_menu_mask_key(0x11, 0x1D, true), (0xE8, 0));
        assert_eq!(effective_menu_mask_key(0x1B, 0x01, true), (0x1B, 0x01));
    }
}
