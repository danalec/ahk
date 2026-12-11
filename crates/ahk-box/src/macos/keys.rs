//! The keys of the keyboard of a Mac, by the names of the runtime.
//!
//! The runtime names a key the way it names it everywhere: `ahk::keys` turns
//! the spellings of a script -- `Enter`, `return`, `{Enter}`, `numpadenter` --
//! into the names of the table `EVDEV` of the Linux input. The Mac has no
//! Linux input, and it has the virtual keys of its own (`kVK_*`): the table
//! below is the bridge, from the canonical name of the tree to the number of
//! the SDK. The numbers are the ones `core-graphics` took from the header
//! `Events.h` of the SDK, which was the second source of every one of them.
//!
//! A key of Windows that a Mac does not have is not in the table, and the
//! desktop says so: `Insert`, `PrintScreen`, `NumLock`, `ScrollLock` and the
//! media keys are keys of the other machine.

use ahk::keys::{EVDEV, MODIFIERS};

/// The virtual keys of macOS, by the canonical name of the tree.
pub const MAC_KEYS: &[(&str, u16)] = &[
    ("ESC", 0x35),
    ("1", 0x12),
    ("2", 0x13),
    ("3", 0x14),
    ("4", 0x15),
    ("5", 0x17),
    ("6", 0x16),
    ("7", 0x1A),
    ("8", 0x1C),
    ("9", 0x19),
    ("0", 0x1D),
    ("MINUS", 0x1B),
    ("EQUAL", 0x18),
    // The key that says "delete" on a Mac is the backspace of the script.
    ("BACKSPACE", 0x33),
    ("TAB", 0x30),
    ("Q", 0x0C),
    ("W", 0x0D),
    ("E", 0x0E),
    ("R", 0x0F),
    ("T", 0x11),
    ("Y", 0x10),
    ("U", 0x20),
    ("I", 0x22),
    ("O", 0x1F),
    ("P", 0x23),
    ("LEFTBRACE", 0x21),
    ("RIGHTBRACE", 0x1E),
    ("ENTER", 0x24),
    ("LEFTCTRL", 0x3B),
    ("A", 0x00),
    ("S", 0x01),
    ("D", 0x02),
    ("F", 0x03),
    ("G", 0x05),
    ("H", 0x04),
    ("J", 0x26),
    ("K", 0x28),
    ("L", 0x25),
    ("SEMICOLON", 0x29),
    ("APOSTROPHE", 0x27),
    ("GRAVE", 0x32),
    ("LEFTSHIFT", 0x38),
    ("BACKSLASH", 0x2A),
    ("Z", 0x06),
    ("X", 0x07),
    ("C", 0x08),
    ("V", 0x09),
    ("B", 0x0B),
    ("N", 0x2D),
    ("M", 0x2E),
    ("COMMA", 0x2B),
    ("DOT", 0x2F),
    ("SLASH", 0x2C),
    ("SPACE", 0x31),
    ("CAPSLOCK", 0x39),
    ("F1", 0x7A),
    ("F2", 0x78),
    ("F3", 0x63),
    ("F4", 0x76),
    ("F5", 0x60),
    ("F6", 0x61),
    ("F7", 0x62),
    ("F8", 0x64),
    ("F9", 0x65),
    ("F10", 0x6D),
    ("F11", 0x67),
    ("F12", 0x6F),
    ("F13", 0x69),
    ("F14", 0x6B),
    ("F15", 0x71),
    ("F16", 0x6A),
    ("F17", 0x40),
    ("F18", 0x4F),
    ("F19", 0x50),
    ("F20", 0x5A),
    ("KP7", 0x59),
    ("KP8", 0x5B),
    ("KP9", 0x5C),
    ("KPMINUS", 0x4E),
    ("KP4", 0x56),
    ("KP5", 0x57),
    ("KP6", 0x58),
    ("KPPLUS", 0x45),
    ("KP1", 0x53),
    ("KP2", 0x54),
    ("KP3", 0x55),
    ("KP0", 0x52),
    ("KPDOT", 0x41),
    ("KPENTER", 0x4C),
    ("KPSLASH", 0x4B),
    ("KPASTERISK", 0x43),
    ("RIGHTCTRL", 0x3E),
    ("RIGHTALT", 0x3D),
    ("RIGHTSHIFT", 0x3C),
    ("LEFTALT", 0x3A),
    // The Command key is the one the tree calls the meta: the key of
    // Windows, on the machine of Windows.
    ("LEFTMETA", 0x37),
    ("RIGHTMETA", 0x36),
    ("HOME", 0x73),
    ("UP", 0x7E),
    ("PAGEUP", 0x74),
    ("LEFT", 0x7B),
    ("RIGHT", 0x7C),
    ("END", 0x77),
    ("DOWN", 0x7D),
    ("PAGEDOWN", 0x79),
    // The "delete" of the script is the forward delete of a Mac.
    ("DELETE", 0x75),
    ("MUTE", 0x4A),
    ("VOLUMEDOWN", 0x49),
    ("VOLUMEUP", 0x48),
    ("HELP", 0x72),
];

/// The role a modifier key plays on a Mac.
///
/// The keys of Windows play the roles with other names: the Alt of the
/// script is the Option of the Mac, and the Win of the script is its Command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheModifier {
    /// The Shift keys.
    Shift,
    /// The Control keys.
    Control,
    /// The Option keys: the Alt of the script.
    Option,
    /// The Command keys: the Win of the script.
    Command,
}

/// The role of a modifier key of the table, and `None` for a key that is not
/// a modifier.
pub fn the_modifier_of(code: u16) -> Option<TheModifier> {
    let (name, _) = MAC_KEYS.iter().find(|(_, number)| *number == code)?;
    Some(match *name {
        "LEFTSHIFT" | "RIGHTSHIFT" => TheModifier::Shift,
        "LEFTCTRL" | "RIGHTCTRL" => TheModifier::Control,
        "LEFTALT" | "RIGHTALT" => TheModifier::Option,
        "LEFTMETA" | "RIGHTMETA" => TheModifier::Command,
        _ => return None,
    })
}

/// The role a modifier means once the choice of the script is applied.
///
/// WHY the choice: a script of AutoHotkey is written for Windows, where
/// `^c` is the shortcut of the copy -- and on a Mac the copy is Command-C,
/// and Control-C is nothing (or the end of a program in a terminal). The
/// tree does not decide for the script: by default it sends what the script
/// says -- Control for `^` -- and `AHK_MAC_MODIFIERS=swap` in the
/// environment says that the script means the Mac, in which case the Control
/// of the script is the Command of the Mac and the Win of the script is its
/// Control. The two are swapped, and not merged, so that every key of the
/// Mac stays reachable from the script.
pub fn the_modifier_as_meant(role: TheModifier, swapped: bool) -> TheModifier {
    if !swapped {
        return role;
    }
    match role {
        TheModifier::Control => TheModifier::Command,
        TheModifier::Command => TheModifier::Control,
        other => other,
    }
}

/// Whether the environment asked for the Control and the Command swapped.
pub fn the_modifiers_are_swapped() -> bool {
    std::env::var("AHK_MAC_MODIFIERS").is_ok_and(|value| value.eq_ignore_ascii_case("swap"))
}

/// The spellings of the modifiers that the v2 has and the tree does not
/// list among its aliases -- the way `x11.rs` takes them too.
const THE_SPELLINGS: &[(&str, &str)] = &[
    ("ctrlleft", "LEFTCTRL"),
    ("ctrlright", "RIGHTCTRL"),
    ("shiftleft", "LEFTSHIFT"),
    ("shiftright", "RIGHTSHIFT"),
    ("altleft", "LEFTALT"),
    ("altright", "RIGHTALT"),
    ("altgr", "RIGHTALT"),
    ("winleft", "LEFTMETA"),
    ("winright", "RIGHTMETA"),
];

/// The canonical name of a key of the tree, for any spelling the runtime
/// takes: an alias, the name of a modifier, a `vk` or an `sc`, or a single
/// character.
pub fn the_canonical_of(name: &str) -> Option<&'static str> {
    let lowered = name.trim().to_ascii_lowercase();
    if let Some((_, canonical)) = MODIFIERS.iter().find(|(alias, _)| *alias == lowered) {
        return Some(canonical);
    }
    if let Some((_, canonical)) = THE_SPELLINGS.iter().find(|(alias, _)| *alias == lowered) {
        return Some(canonical);
    }
    let code = ahk::keys::resolve_name(name).ok()?;
    let (canonical, _) = EVDEV.iter().find(|(_, number)| *number == code)?;
    Some(canonical)
}

/// The virtual key of a Mac for a key of the runtime, and `None` for a key
/// that the Mac does not have.
pub fn code_of(name: &str) -> Option<u16> {
    let canonical = the_canonical_of(name)?;
    MAC_KEYS
        .iter()
        .find(|(name_, _)| *name_ == canonical)
        .map(|(_, code)| *code)
}

/// The name the runtime gives a virtual key of the Mac.
///
/// The modifiers are named the way the runtime names them -- `ctrl`,
/// `shift`, `alt` and `win` -- and the rest is the canonical name in lower
/// case.
pub fn the_runtime_name_of(code: u16) -> Option<String> {
    let (name, _) = MAC_KEYS.iter().find(|(_, number)| *number == code)?;
    Some(match *name {
        "LEFTCTRL" | "RIGHTCTRL" => "ctrl".to_string(),
        "LEFTSHIFT" | "RIGHTSHIFT" => "shift".to_string(),
        "LEFTALT" | "RIGHTALT" => "alt".to_string(),
        "LEFTMETA" | "RIGHTMETA" => "win".to_string(),
        other => other.to_lowercase(),
    })
}

/// The names the tree gives the three locks of a keyboard, and whether a Mac
/// has a key for the lock. Only Caps Lock is a key of a Mac: NumLock is not
/// on its keyboards, and Scroll Lock is not either.
pub fn the_lock_code_of(lock: &str) -> Option<u16> {
    match lock.to_ascii_lowercase().as_str() {
        "capslock" => code_of("CapsLock"),
        _ => None,
    }
}

/// A hotkey of the script the way the Mac takes it: a key, the roles of its
/// modifiers, and the moment it fires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TheHotkey {
    /// The virtual key of the Mac.
    pub key: u16,
    /// The roles of the modifiers that have to be down.
    pub modifiers: Vec<TheModifier>,
    /// Whether the hotkey fires when the key comes up, and not when it goes
    /// down: the ` up` of the spelling.
    pub up: bool,
}

/// The hotkey a spelling of the script names, for a Mac.
///
/// The spelling is read by the language (`ahk::hotkeys::parse`), which
/// answers the modifiers by the names of the runtime and the key by its
/// name; the names are the ones the table above turns into the keys of the
/// Mac, with the choice of the script about the Control and the Command
/// applied to the modifiers.
///
/// Three spellings are refused with the reason, and none of them is
/// registered as something else:
///
/// * a key the Mac does not have -- `^ScrollLock`;
/// * the wildcard `*c`, which fires with any modifiers: the system of a Mac
///   registers one combination of modifiers and one key;
/// * a custom combination `a & b`, which fires when the second key is
///   pressed while the first is held.
pub fn the_hotkey_in(name: &str, swapped: bool) -> Result<TheHotkey, String> {
    let spec = ahk::hotkeys::parse(name, true)?;
    if spec.custom {
        return Err(
            "the wildcard of a hotkey fires with any modifiers, and the system of a Mac \
             registers one combination of modifiers and one key: the hotkey is not registered \
             here."
                .to_string(),
        );
    }
    if spec.combination.is_some() {
        return Err(
            "a custom combination fires when the second key is pressed while the first is \
             held, and the system of a Mac registers modifiers and one key only: the hotkey \
             is not registered here."
                .to_string(),
        );
    }
    let key = code_of(&spec.key)
        .ok_or_else(|| format!("the Mac has no key named {:?}, and the hotkey is not registered", spec.key))?;
    let mut modifiers = Vec::new();
    for modifier in &spec.modifiers {
        let code = code_of(modifier).ok_or_else(|| {
            format!("the Mac has no modifier named {modifier:?}, and the hotkey is not registered")
        })?;
        let role = the_modifier_of(code)
            .ok_or_else(|| format!("{modifier:?} is a key and not a modifier."))?;
        modifiers.push(the_modifier_as_meant(role, swapped));
    }
    Ok(TheHotkey {
        key,
        modifiers,
        up: spec.up,
    })
}

/// The hotkey a spelling of the script names, with the choice of the
/// environment about the Control and the Command applied.
pub fn the_hotkey_of(name: &str) -> Result<TheHotkey, String> {
    the_hotkey_in(name, the_modifiers_are_swapped())
}

#[cfg(test)]
mod tests {
    use super::{TheModifier, code_of, the_canonical_of, the_modifier_as_meant, the_modifier_of};

    /// Every spelling the runtime takes answers the one virtual key of the
    /// Mac, and the letters and the digits are where the ANSI layout has them.
    #[test]
    fn the_names_of_the_runtime_answer_the_keys_of_the_mac() {
        assert_eq!(code_of("a"), Some(0x00));
        assert_eq!(code_of("A"), Some(0x00));
        assert_eq!(code_of("m"), Some(0x2E));
        assert_eq!(code_of("1"), Some(0x12));
        assert_eq!(code_of("0"), Some(0x1D));
        assert_eq!(code_of("Enter"), Some(0x24));
        assert_eq!(code_of("return"), Some(0x24));
        assert_eq!(code_of("numpadenter"), Some(0x4C));
        assert_eq!(code_of("Escape"), Some(0x35));
        assert_eq!(code_of("esc"), Some(0x35));
        assert_eq!(code_of("Backspace"), Some(0x33));
        assert_eq!(code_of("bs"), Some(0x33));
        // The delete of the script is the forward delete of the Mac, and the
        // backspace is the key that says "delete" on it: two keys, two codes.
        assert_eq!(code_of("Delete"), Some(0x75));
        assert_ne!(code_of("Delete"), code_of("Backspace"));
        assert_eq!(code_of("F1"), Some(0x7A));
        assert_eq!(code_of("F13"), Some(0x69));
        assert_eq!(code_of("F20"), Some(0x5A));
        assert_eq!(code_of("PgUp"), Some(0x74));
        assert_eq!(code_of("Numpad5"), Some(0x57));
        assert_eq!(code_of("NumpadDiv"), Some(0x4B));
        assert_eq!(code_of("Volume_Mute"), Some(0x4A));
    }

    /// The modifiers answer the left key and the right one, and the roles of
    /// the Mac are the ones the script means.
    #[test]
    fn the_modifiers_answer_their_roles() {
        assert_eq!(the_canonical_of("ctrl"), Some("LEFTCTRL"));
        assert_eq!(the_canonical_of("super"), Some("LEFTMETA"));
        assert_eq!(the_canonical_of("LWin"), Some("LEFTMETA"));
        assert_eq!(code_of("ctrl"), Some(0x3B));
        assert_eq!(code_of("RCtrl"), Some(0x3E));
        assert_eq!(code_of("shift"), Some(0x38));
        assert_eq!(code_of("RShift"), Some(0x3C));
        assert_eq!(code_of("alt"), Some(0x3A));
        assert_eq!(code_of("AltGr"), Some(0x3D));
        assert_eq!(code_of("win"), Some(0x37));
        assert_eq!(code_of("RWin"), Some(0x36));
        assert_eq!(the_modifier_of(0x3B), Some(TheModifier::Control));
        assert_eq!(the_modifier_of(0x38), Some(TheModifier::Shift));
        assert_eq!(the_modifier_of(0x3A), Some(TheModifier::Option));
        assert_eq!(the_modifier_of(0x37), Some(TheModifier::Command));
        assert_eq!(the_modifier_of(0x00), None);
    }

    /// A key that a Mac does not have is not answered, and it is not
    /// answered with the key of another one.
    #[test]
    fn a_key_of_windows_that_the_mac_does_not_have_is_not_answered() {
        for name in ["Insert", "Ins", "PrintScreen", "NumLock", "ScrollLock", "Pause", "F21", "F24", "AppsKey", "no-such-key", ""] {
            assert_eq!(code_of(name), None, "{name} is not a key of a Mac");
        }
    }

    /// The swap is a swap: Control becomes Command and Command becomes
    /// Control, and the Shift and the Option stay.
    #[test]
    fn the_swap_exchanges_the_control_and_the_command() {
        assert_eq!(
            the_modifier_as_meant(TheModifier::Control, false),
            TheModifier::Control
        );
        assert_eq!(
            the_modifier_as_meant(TheModifier::Control, true),
            TheModifier::Command
        );
        assert_eq!(
            the_modifier_as_meant(TheModifier::Command, true),
            TheModifier::Control
        );
        assert_eq!(the_modifier_as_meant(TheModifier::Shift, true), TheModifier::Shift);
        assert_eq!(the_modifier_as_meant(TheModifier::Option, true), TheModifier::Option);
    }

    /// The numbers of the table are the ones of the SDK, and none is of
    /// another key: two names of the tree that answer the same number would
    /// make one key of the Mac unnameable.
    #[test]
    fn the_table_has_one_number_per_key() {
        let mut numbers: Vec<u16> = super::MAC_KEYS.iter().map(|(_, code)| *code).collect();
        let count = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), count);
    }

    /// A hotkey of the script is a key of the Mac and the roles of its
    /// modifiers, and the ` up` of the spelling is kept.
    #[test]
    fn a_hotkey_of_the_script_is_a_key_and_the_roles_of_its_modifiers() {
        let hotkey = super::the_hotkey_in("^!c", false).expect("the spelling is a hotkey");
        assert_eq!(
            hotkey,
            super::TheHotkey {
                key: 0x08,
                modifiers: vec![TheModifier::Control, TheModifier::Option],
                up: false,
            }
        );
        let hotkey = super::the_hotkey_in("#F1", false).expect("the spelling is a hotkey");
        assert_eq!(hotkey.key, 0x7A);
        assert_eq!(hotkey.modifiers, vec![TheModifier::Command]);
        // With the choice of the script, the Win is the Control of the Mac.
        let hotkey = super::the_hotkey_in("#F1", true).expect("the spelling is a hotkey");
        assert_eq!(hotkey.modifiers, vec![TheModifier::Control]);
        // The key coming up is a hotkey of its own.
        let hotkey = super::the_hotkey_in("^c up", false).expect("the spelling is a hotkey");
        assert!(hotkey.up);
        assert_eq!(hotkey.modifiers, vec![TheModifier::Control]);
        // A lone modifier is the key itself, with nothing held: `^::` in a
        // script names the hotkey `^`.
        let hotkey = super::the_hotkey_in("^", false).expect("the spelling is a hotkey");
        assert_eq!(hotkey.key, 0x3B);
        assert!(hotkey.modifiers.is_empty(), "{:?}", hotkey.modifiers);
        // The right side of a modifier is the right key.
        let hotkey = super::the_hotkey_in(">^n", false).expect("the spelling is a hotkey");
        assert_eq!(hotkey.modifiers, vec![TheModifier::Control]);
        assert_eq!(hotkey.key, 0x2D);
    }

    /// A hotkey the Mac cannot register is refused with the reason: a key it
    /// does not have, the wildcard, and a custom combination.
    #[test]
    fn a_hotkey_the_mac_cannot_register_is_refused() {
        let refused = super::the_hotkey_in("^ScrollLock", false).unwrap_err();
        assert!(refused.contains("no key"), "{refused}");
        let refused = super::the_hotkey_in("*c", false).unwrap_err();
        assert!(refused.contains("wildcard"), "{refused}");
        let refused = super::the_hotkey_in("a & b", false).unwrap_err();
        assert!(refused.contains("custom combination"), "{refused}");
        assert!(super::the_hotkey_in("^!", false).is_err(), "two modifiers with no key");
        assert!(super::the_hotkey_in("", false).is_err(), "no spelling");
    }
}
