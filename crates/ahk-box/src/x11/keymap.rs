//! X11 keysym tables, modifier masks, and keystroke conversion.

use std::ffi::c_uint;

use super::{BUTTON_MASK, CONTROL_MASK, LOCK_MASK, MOD1_MASK, MOD3_MASK, MOD4_MASK, MOD5_MASK, SHIFT_MASK, XrrMonitorInfo};


/// The X11 spelling of every key that the runtime knows.
///
/// WHY: XTEST takes a *keycode*, and the keycode comes from the keysym.
/// The names of the runtime are the ones of AutoHotkey (`Esc`,
/// `CapsLock`, `Numpad5`, `F13`), and the names of X11 are their own
/// (`Escape`, `Caps_Lock`, `KP_5`, `F13`). The table below is the bridge:
/// the name that the table of the runtime carries (`ahk::keys::EVDEV`) and
/// the keysym of X11 that stands for it.
///
/// The letters and the digits are not in it: in X11 a letter is its own
/// keysym, and the table of the runtime spells them in upper case.
///
/// The keys that the table of the runtime has no keysym for -- the codes of
/// the mouse buttons -- are not in it either: they are not keys of a
/// keyboard.
const KEYSYMS: &[(&str, &str)] = &[
    ("ESC", "Escape"),
    ("MINUS", "minus"),
    ("EQUAL", "equal"),
    ("BACKSPACE", "BackSpace"),
    ("TAB", "Tab"),
    ("LEFTBRACE", "braceleft"),
    ("RIGHTBRACE", "braceright"),
    ("ENTER", "Return"),
    ("LEFTCTRL", "Control_L"),
    ("RIGHTCTRL", "Control_R"),
    ("LEFTSHIFT", "Shift_L"),
    ("RIGHTSHIFT", "Shift_R"),
    ("LEFTALT", "Alt_L"),
    ("RIGHTALT", "Alt_R"),
    ("LEFTMETA", "Super_L"),
    ("RIGHTMETA", "Super_R"),
    ("SEMICOLON", "semicolon"),
    ("APOSTROPHE", "apostrophe"),
    ("GRAVE", "grave"),
    ("BACKSLASH", "backslash"),
    ("COMMA", "comma"),
    ("DOT", "period"),
    ("SLASH", "slash"),
    ("SPACE", "space"),
    ("CAPSLOCK", "Caps_Lock"),
    ("NUMLOCK", "Num_Lock"),
    ("SCROLLLOCK", "Scroll_Lock"),
    ("SYSRQ", "Print"),
    ("PAUSE", "Pause"),
    ("HOME", "Home"),
    ("END", "End"),
    ("PAGEUP", "Prior"),
    ("PAGEDOWN", "Next"),
    ("UP", "Up"),
    ("DOWN", "Down"),
    ("LEFT", "Left"),
    ("RIGHT", "Right"),
    ("INSERT", "Insert"),
    ("DELETE", "Delete"),
    ("KP0", "KP_0"),
    ("KP1", "KP_1"),
    ("KP2", "KP_2"),
    ("KP3", "KP_3"),
    ("KP4", "KP_4"),
    ("KP5", "KP_5"),
    ("KP6", "KP_6"),
    ("KP7", "KP_7"),
    ("KP8", "KP_8"),
    ("KP9", "KP_9"),
    ("KPMINUS", "KP_Subtract"),
    ("KPPLUS", "KP_Add"),
    ("KPDOT", "KP_Decimal"),
    ("KPENTER", "KP_Enter"),
    ("KPSLASH", "KP_Divide"),
    ("KPASTERISK", "KP_Multiply"),
    ("F1", "F1"),
    ("F2", "F2"),
    ("F3", "F3"),
    ("F4", "F4"),
    ("F5", "F5"),
    ("F6", "F6"),
    ("F7", "F7"),
    ("F8", "F8"),
    ("F9", "F9"),
    ("F10", "F10"),
    ("F11", "F11"),
    ("F12", "F12"),
    ("F13", "F13"),
    ("F14", "F14"),
    ("F15", "F15"),
    ("F16", "F16"),
    ("F17", "F17"),
    ("F18", "F18"),
    ("F19", "F19"),
    ("F20", "F20"),
    ("F21", "F21"),
    ("F22", "F22"),
    ("F23", "F23"),
    ("F24", "F24"),
    ("MUTE", "XF86AudioMute"),
    ("VOLUMEDOWN", "XF86AudioLowerVolume"),
    ("VOLUMEUP", "XF86AudioRaiseVolume"),
    ("POWER", "XF86PowerOff"),
    ("COMPOSE", "Multi_key"),
    ("STOP", "Cancel"),
    ("HELP", "Help"),
    ("SLEEP", "XF86Sleep"),
    ("MAIL", "XF86Mail"),
    ("BOOKMARKS", "XF86Favorites"),
    ("COMPUTER", "XF86MyComputer"),
    ("BACK", "XF86Back"),
    ("FORWARD", "XF86Forward"),
    ("NEXTSONG", "XF86AudioNext"),
    ("PLAYPAUSE", "XF86AudioPlay"),
    ("PREVIOUSSONG", "XF86AudioPrev"),
    ("STOPCD", "XF86AudioStop"),
    ("HOMEPAGE", "XF86HomePage"),
    ("REFRESH", "XF86Refresh"),
    ("SEARCH", "XF86Search"),
    ("MEDIA", "XF86AudioMedia"),
    ("CALC", "XF86Calculator"),
];

/// The X11 KeySym spelling of an AutoHotkey key name.
///
/// WHY: the name is resolved with the resolver of the runtime -- the same
/// one that the lab uses -- so both backends know the same keys, and the
/// answer is the keysym that X11 gives for that key. A single character
/// keeps its case (`a` and `A` are different keys in AHK); the named keys
/// are matched case-insensitively by the resolver.
///
/// The answer is passed straight to `XStringToKeysym`, so an unknown name
/// is `None` rather than a guess.
pub fn keysym_of(name: &str) -> Option<&'static str> {
    if name.chars().count() == 1 {
        return name
            .chars()
            .next()
            .and_then(|c| character_stroke(c).map(|(sym, _)| sym));
    }
    let code = ahk::keys::resolve_name(name).ok()?;
    keysym_of_the_code(code)
}

/// The X11 KeySym of a code of the table of the runtime.
///
/// WHY: the code is the number that the runtime gives to a key, and the
/// table of the runtime is the one that names it; the keysym is the name
/// that X11 gives to the same key.
pub fn keysym_of_the_code(code: u16) -> Option<&'static str> {
    let canonical = ahk::keys::EVDEV
        .iter()
        .find(|(_, key_code)| *key_code == code)
        .map(|(name, _)| *name)?;
    // A letter and a digit are their own keysym in X11.
    if canonical.len() == 1 {
        return Some(canonical);
    }
    KEYSYMS
        .iter()
        .find(|(name, _)| *name == canonical)
        .map(|(_, keysym)| *keysym)
}

/// The bits of one modifier of the runtime, in the bits of the X11.
///
/// WHY the pair of the extra bits: the server of the X11 does not tell
/// the left key from the right one -- it gives the same bit for the two
/// of them -- so the right-hand variants ask for a bit that the keyboard
/// has to be set with. `Mod3` and `Mod5` are the two bits that most of
/// the keyboards leave free, and they are the pair that this tree uses:
/// `rctrl` and `rshift` ask for `Mod3`, and `ralt` and `rwin` ask for
/// `Mod5`. A grab of a right-hand variant fires only on a keyboard that
/// says which side the key is on.
pub(super) fn the_mask_of_the_modifier(name: &str) -> u32 {
    match name {
        "ctrl" => CONTROL_MASK,
        "rctrl" => CONTROL_MASK | MOD3_MASK,
        "alt" => MOD1_MASK,
        "ralt" => MOD1_MASK | MOD5_MASK,
        "shift" => SHIFT_MASK,
        "rshift" => SHIFT_MASK | MOD3_MASK,
        "win" => MOD4_MASK,
        "rwin" => MOD4_MASK | MOD5_MASK,
        _ => 0,
    }
}

/// The bits of the modifiers of a hotkey, in the bits of the X11.
pub(super) fn the_mask_of_the_modifiers(modifiers: &[String]) -> u32 {
    let mut mask = 0;
    for modifier in modifiers {
        mask |= the_mask_of_the_modifier(modifier);
    }
    mask
}

/// The bits of the state of an event that a grab of the keyboard does
/// not care of.
///
/// WHY: the lock of the caps and of the num is not a modifier of a
/// hotkey, and the buttons of the pointer are not either.
pub(super) fn the_state_of_the_event(state: c_uint) -> u32 {
    state & !(LOCK_MASK | BUTTON_MASK)
}

/// The scale of a monitor of the server: the dots per inch of it.
///
/// WHY: the server knows the size of the monitor in millimetres and the
/// rectangle of it in pixels, and the two give the density of the screen.
/// A server that does not know the size of the monitor answers the
/// ordinary one.
pub(super) fn the_scale_of_the_monitor(info: &XrrMonitorInfo) -> i64 {
    if info.mwidth <= 0 || info.width <= 0 {
        return 96;
    }
    let dots = (info.width as f64 * 25.4) / info.mwidth as f64;
    if !(1.0..=1000.0).contains(&dots) {
        return 96;
    }
    dots.round() as i64
}

/// The reason the X11 cannot carry a hotkey, when it cannot.
///
/// WHY: a grab of the X11 is one key with its modifiers, and there is no
/// grab for a text, for a wildcard, for two keys at once or for a
/// modifier that is held on its own. The reason names the cause, so that
/// the script knows what to change.
pub(super) fn the_reason_the_x11_cannot_carry(name: &str, spec: &ahk::hotkeys::Spec) -> Option<String> {
    if spec.key.is_empty() {
        return Some(format!(
            "the hotkey {name:?} is a modifier that is held on its own, and the X11 grabs a key \
             with its modifiers: there is no key to grab"
        ));
    }
    if spec.combination.is_some() {
        return Some(format!(
            "the hotkey {name:?} is a combination of two keys, and the X11 grabs one key at a time"
        ));
    }
    if spec.custom {
        return Some(format!(
            "the hotkey {name:?} is a wildcard: it fires for any combination of the modifiers, and \
             the X11 grabs one combination at a time"
        ));
    }
    None
}

/// The KeySym name of a modifier, for `press_key`'s modifier list.
///
/// WHY: the runtime hands modifiers as AHK names (`ctrl`, `shift`, `alt`,
/// `super`); XTEST needs the keycode of a *specific* modifier key, so the
/// name is turned into a left/right keysym first.
pub fn modifier_keysym(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "lctrl" | "lcontrol" | "ctrlleft" => Some("Control_L"),
        "rctrl" | "rcontrol" | "ctrlright" => Some("Control_R"),
        "shift" | "lshift" | "shiftleft" => Some("Shift_L"),
        "rshift" | "shiftright" => Some("Shift_R"),
        "alt" | "lalt" | "altleft" => Some("Alt_L"),
        "ralt" | "altright" | "altgr" => Some("Alt_R"),
        "super" | "win" | "lwin" | "winleft" | "meta" | "cmd" => Some("Super_L"),
        "rwin" | "winright" => Some("Super_R"),
        _ => None,
    }
}

const UPPER: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
const LOWER: [&str; 26] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z",
];
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// The keysym that types one character, and whether Shift must be held.
///
/// WHY: `type_text` must send every character exactly, capitals and `>`
/// included. On a US layout the shifted punctuation shares a keycode with
/// its unshifted partner, and `XKeysymToKeycode` finds that base keycode even
/// when given the shifted keysym — so the shifted keysym is named here AND
/// Shift is pressed around it. A character with no keysym is `None`, so the
/// caller says it cannot be typed instead of typing something else.
pub fn character_stroke(character: char) -> Option<(&'static str, bool)> {
    match character {
        '\n' | '\r' => return Some(("Return", false)),
        '\t' => return Some(("Tab", false)),
        ' ' => return Some(("space", false)),
        'A'..='Z' => return Some((UPPER[(character as usize) - ('A' as usize)], true)),
        'a'..='z' => return Some((LOWER[(character as usize) - ('a' as usize)], false)),
        '0'..='9' => return Some((DIGITS[(character as usize) - ('0' as usize)], false)),
        _ => {}
    }
    Some(match character {
        '-' => ("minus", false),
        '_' => ("underscore", true),
        '=' => ("equal", false),
        '+' => ("plus", true),
        '[' => ("bracketleft", false),
        '{' => ("braceleft", true),
        ']' => ("bracketright", false),
        '}' => ("braceright", true),
        ';' => ("semicolon", false),
        ':' => ("colon", true),
        '\'' => ("apostrophe", false),
        '"' => ("quotedbl", true),
        '`' => ("grave", false),
        '~' => ("asciitilde", true),
        '\\' => ("backslash", false),
        '|' => ("bar", true),
        ',' => ("comma", false),
        '<' => ("less", true),
        '.' => ("period", false),
        '>' => ("greater", true),
        '/' => ("slash", false),
        '?' => ("question", true),
        '!' => ("exclam", true),
        '@' => ("at", true),
        '#' => ("numbersign", true),
        '$' => ("dollar", true),
        '%' => ("percent", true),
        '^' => ("asciicircum", true),
        '&' => ("ampersand", true),
        '*' => ("asterisk", true),
        '(' => ("parenleft", true),
        ')' => ("parenright", true),
        _ => return None,
    })
}

/// Whether a character is an uppercase letter or shifted punctuation.
///
/// WHY: it is the decision `type_text` makes about holding Shift, kept pure
/// so the unit test can state the rule without a display.
pub fn is_shifted_character(character: char) -> bool {
    character_stroke(character)
        .map(|(_, shifted)| shifted)
        .unwrap_or(false)
}

/// The XTEST button number for an AHK button name.
///
/// WHY: XTEST numbers buttons 1..5, while AHK writes `Left`, `RButton`,
/// `XButton1` and so on. An unknown button is `None`, never button 1 by
/// accident — a wrong button is a click in the wrong place.
pub fn button_number(button: &str) -> Option<u32> {
    match button.to_ascii_lowercase().as_str() {
        "left" | "lbutton" | "1" => Some(1),
        "middle" | "mbutton" | "2" => Some(2),
        "right" | "rbutton" | "3" => Some(3),
        "xbutton1" | "4" => Some(4),
        "xbutton2" | "5" => Some(5),
        _ => None,
    }
}

