//! The hotkeys of the box.
//!
//! The keyboard of the box writes; the hotkeys read. The device that is
//! read is the physical keyboard of the machine: `/dev/input/eventN` is
//! opened, the events are read, and the state of the keys is kept.
//!
//! The device of the box itself is not read: a hotkey that fires on the
//! events of the keyboard of the box is a hotkey that fires on what the
//! script types, and that is a loop. The devices of the machine are in
//! `/proc/bus/input/devices`, and the block of the physical keyboard says
//! which event node it is. The virtual ones -- the device of the box among
//! them -- are skipped: their `Sysfs` is under `/devices/virtual/`, and
//! their `Phys` is empty.
//!
//! The device may also be named: the environment variable
//! `AHK_HOTKEY_DEVICE` says which one to read, and the watcher reads it
//! whatever it is. The variable may hold the path of the device or its
//! name, and a name is looked for in the devices of the machine -- the
//! virtual ones included, because the keyboard of the box is one of them
//! and its node is not known before the run.
//!
//! That is how the hotkeys are measured on the box: the variable points
//! the watcher at the device that the box writes, and a script that types
//! with `Send` fires its own hotkey.
//!
//! The watcher is here for the whole of the run, and the box runs one
//! script at a time: the functions of this module are the ones the
//! desktop of the box calls.

use ahk::hotkeys::Spec;
use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// The wait of the kernel, the way the C library makes it.
///
/// The device of the keyboard is watched with it, and the wait is bounded
/// by the timeout of the caller.
#[cfg(target_os = "linux")]
mod the_wait {
    use std::os::raw::{c_int, c_short};

    /// `struct pollfd`: the descriptor, the events that are wanted and the
    /// ones that came.
    #[repr(C)]
    pub struct PollFd {
        pub fd: c_int,
        pub events: c_short,
        pub revents: c_short,
    }

    /// The events that ask for the reading of the descriptor.
    pub const POLLIN: c_short = 0x001;
    pub const POLLERR: c_short = 0x008;
    pub const POLLHUP: c_short = 0x010;
    pub const POLLNVAL: c_short = 0x020;

    unsafe extern "C" {
        pub fn poll(fds: *mut PollFd, nfds: u64, timeout: c_int) -> c_int;
    }
}

#[cfg(target_os = "linux")]
use the_wait::{POLLERR, POLLHUP, POLLIN, POLLNVAL, PollFd, poll};

// The device is opened with `O_NONBLOCK`, and the flag is a Unix thing:
// the trait that carries it only exists there.
#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;

/// The name of the environment variable that says which device to watch.
pub const DEVICE_VARIABLE: &str = ahk::hotkeys::DEVICE_VARIABLE;

/// The reason of a box that is not Linux.
#[cfg(not(target_os = "linux"))]
const NOT_LINUX: &str = "the hotkeys of this box watch a Linux device; this is not Linux";

/// The kind of the events of the kernel.
const EV_KEY: u16 = 1;

/// The codes of the modifiers of the keyboard.
const LEFTCTRL: u16 = 29;
const RIGHTCTRL: u16 = 97;
const LEFTSHIFT: u16 = 42;
/// The right shift: the table of the tree has no code for it, and the
/// kernel numbers it 54.
const RIGHTSHIFT: u16 = 54;
const LEFTALT: u16 = 56;
const RIGHTALT: u16 = 100;
const LEFTMETA: u16 = 125;
const RIGHTMETA: u16 = 126;

/// The size of one event of the kernel.
const EVENT_SIZE: usize = 24;

/// The time of an event of the kernel.
#[repr(C)]
struct Timeval {
    seconds: i64,
    microseconds: i64,
}

/// The event of the kernel: the time, the kind, the code and the value.
#[repr(C)]
struct InputEvent {
    time: Timeval,
    kind: u16,
    code: u16,
    value: i32,
}

/// A hotkey the script registered.
struct Entry {
    /// The name of the hotkey, as the script spelled it.
    name: String,
    /// The spelling of it, read by the language.
    spec: Spec,
}

/// A hotstring the script registered.
#[derive(Clone, Debug)]
struct Hotstring {
    /// The name of it, as the script spelled it (e.g. `:C:BTW:`, `:?:btw:`, `:btw:`, `::btw`).
    name: String,
    /// Options parsed from the header (e.g. `"C"`, `"?"`, `"*"`).
    options: String,
    /// The text that triggers it.
    text: String,
}

impl Hotstring {
    fn from_name(name: &str) -> Option<Self> {
        let (options, text) = ahk::hotkeys::parse_hotstring(name)?;
        Some(Self {
            name: name.to_string(),
            options,
            text,
        })
    }

    /// Whether the hotstring requires an exact case match (`:C:` or `:C1:`, not `:C0:`).
    fn case_sensitive(&self) -> bool {
        let opts = self.options.to_ascii_uppercase();
        let bytes = opts.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b'C' && bytes.get(i + 1) != Some(&b'0') {
                return true;
            }
        }
        false
    }

    /// Whether the hotstring may trigger inside another word (`:?:`).
    fn inside_word(&self) -> bool {
        self.options.contains('?')
    }

    /// Whether the hotstring fires with no ending character after its trigger
    /// (`:*:`), measured on the binary of v2.0.33: the `:*:afk::` fires when
    /// the `afk` is typed, and the `::btw::` waits for a space, a period or
    /// another ending character -- a letter does not fire it.
    fn fires_without_an_end(&self) -> bool {
        ahk::hotkeys::hotstring_fires_without_an_end(&self.options)
    }
}

/// The place of the trigger at the end of the text that was typed, for the
/// first hotstring that has it there.
///
/// `without_an_end` says that only the hotstrings that fire with no ending
/// character are asked.
fn the_hotstring_at_the_tail<'a>(
    entries: &'a [Hotstring],
    typed: &str,
    without_an_end: bool,
) -> Option<(usize, &'a Hotstring)> {
    let typed_chars = typed.chars().count();
    for hotstring in entries {
        if without_an_end && !hotstring.fires_without_an_end() {
            continue;
        }
        let trigger_chars = hotstring.text.chars().count();
        if typed_chars < trigger_chars {
            continue;
        }
        let start = typed
            .char_indices()
            .nth(typed_chars - trigger_chars)
            .map(|(at, _)| at)
            .unwrap_or(0);
        let candidate = &typed[start..];
        let matched = if hotstring.case_sensitive() {
            candidate == hotstring.text
        } else {
            candidate.to_lowercase() == hotstring.text.to_lowercase()
        };
        if !matched {
            continue;
        }
        if !hotstring.inside_word()
            && start > 0
            && let Some(prev) = typed[..start].chars().next_back()
            && prev.is_alphanumeric()
        {
            continue;
        }
        return Some((start, hotstring));
    }
    None
}

/// Platform-independent hotstring matching state shared by the Linux, macOS,
/// and Windows keyboard hooks.
#[derive(Clone, Debug, Default)]
pub struct HotstringMatcher {
    entries: Vec<Hotstring>,
    typed: String,
    /// The options of the hotstring that fired on the last character that
    /// was given, and nothing when none did.
    fired_options: Option<String>,
}

impl HotstringMatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register (or replace) a hotstring spelling. Returns `false` if `name` is
    /// not a hotstring.
    pub fn register(&mut self, name: &str) -> bool {
        let Some(entry) = Hotstring::from_name(name) else {
            return false;
        };
        self.entries.retain(|existing| existing.name != name);
        self.entries.push(entry);
        true
    }

    /// Remove a previously registered hotstring spelling.
    pub fn unregister(&mut self, name: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|existing| existing.name != name);
        self.entries.len() != before
    }

    /// Registered hotstring spellings in registration order.
    pub fn list(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    /// Whether no hotstrings are currently registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Undo the last typed character (e.g. BackSpace).
    pub fn feed_backspace(&mut self) {
        self.typed.pop();
    }

    /// Clear the typing buffer (e.g. after navigation keys or focus changes).
    pub fn reset_buffer(&mut self) {
        self.typed.clear();
    }

    /// Feed a typed character and return the text that fired a hotstring,
    /// when one fired: the trigger, and the ending character after it when
    /// the ending character is what fired it.
    ///
    /// Measured on the binary of v2.0.33 (`target/tmp/hs1.ahk`): a hotstring
    /// fires when an ending character comes after its trigger, and the one
    /// with the option `*` fires when the trigger is complete.
    pub fn feed_char(&mut self, character: char) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        // An ending character asks the text that was typed before it.
        if ahk::hotkeys::is_an_ending_character(character)
            && let Some((start, hotstring)) = the_hotstring_at_the_tail(&self.entries, &self.typed, false)
        {
            let fired = format!("{}{character}", &self.typed[start..]);
            self.typed.truncate(start);
            self.fired_options = Some(hotstring.options.clone());
            return Some(fired);
        }
        self.typed.push(character);
        if self.typed.chars().count() > 128 {
            let keep_from = self
                .typed
                .char_indices()
                .rev()
                .nth(127)
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.typed.drain(..keep_from);
        }
        // A hotstring that needs no ending character fires on its trigger.
        if let Some((start, hotstring)) = the_hotstring_at_the_tail(&self.entries, &self.typed, true) {
            let fired = self.typed[start..].to_string();
            self.typed.truncate(start);
            self.fired_options = Some(hotstring.options.clone());
            return Some(fired);
        }
        None
    }

    /// Whether the hotstring that fired on a key wants the key taken away
    /// from the window that has the focus.
    ///
    /// The rule is the one of the reference (`hook.cpp`, `CollectHotstring`):
    /// the final key is suppressed when the hotstring backspaces -- the key
    /// would be backspaced over anyway -- and when it omits the ending
    /// character. A key taken is a key the window never sees, and the count
    /// of the backspaces of the hotstring is made without it.
    pub fn takes_the_final_key(&self) -> bool {
        // The character that fired it is not looked for in the text: an
        // abbreviation of the option `*` may end with a character that is an
        // ending one. The hotstring is the one that fired, and nothing else.
        let Some(options) = self.fired_options.as_deref() else {
            return false;
        };
        !ahk::hotkeys::hotstring_disables_backspace(options)
            || (ahk::hotkeys::hotstring_omits_the_end(options)
                && !ahk::hotkeys::hotstring_fires_without_an_end(options))
    }
}

/// Canonical lowercase key name used by [`HookHotkeyMatcher`] across platforms.
fn canonical_hook_key(name: &str) -> String {
    let trimmed = name
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_ascii_lowercase();
    match trimmed.as_str() {
        "lcontrol" | "lctrl" => "lctrl".to_string(),
        "rcontrol" | "rctrl" => "rctrl".to_string(),
        "control" | "ctrl" => "ctrl".to_string(),
        "lshift" => "lshift".to_string(),
        "rshift" => "rshift".to_string(),
        "shift" => "shift".to_string(),
        "lalt" | "lmenu" => "lalt".to_string(),
        "ralt" | "rmenu" => "ralt".to_string(),
        "alt" | "menu" => "alt".to_string(),
        "lwin" => "lwin".to_string(),
        "rwin" => "rwin".to_string(),
        "win" | "windows" => "win".to_string(),
        "esc" => "escape".to_string(),
        "bs" => "backspace".to_string(),
        "del" => "delete".to_string(),
        "ins" => "insert".to_string(),
        "return" => "enter".to_string(),
        other => other.to_string(),
    }
}

/// Whether a canonicalized key name identifies a mouse button or scroll wheel.
pub fn is_mouse_key(key: &str) -> bool {
    matches!(
        key,
        "lbutton"
            | "rbutton"
            | "mbutton"
            | "xbutton1"
            | "xbutton2"
            | "wheelup"
            | "wheeldown"
            | "wheelleft"
            | "wheelright"
    )
}

/// Whether a canonicalized key name identifies a momentary scroll-wheel tick
/// (which has no separate release event).
pub fn is_wheel_key(key: &str) -> bool {
    matches!(key, "wheelup" | "wheeldown" | "wheelleft" | "wheelright")
}

fn is_hook_modifier_key(key: &str) -> bool {
    matches!(
        key,
        "lctrl"
            | "rctrl"
            | "ctrl"
            | "lshift"
            | "rshift"
            | "shift"
            | "lalt"
            | "ralt"
            | "alt"
            | "lwin"
            | "rwin"
            | "win"
    )
}

fn parse_vk_spec(key: &str) -> Option<u16> {
    let lower = key.trim().to_ascii_lowercase();
    let hex = lower.strip_prefix("vk")?;
    let hex = hex.split("sc").next().unwrap_or(hex);
    u16::from_str_radix(hex, 16).ok().filter(|&v| v <= 0xFF)
}

#[derive(Clone, Debug)]
struct HookHotkeyEntry {
    name: String,
    key: String,
    vk_match: Option<u16>,
    combination_prefix: Option<String>,
    modifiers: Vec<String>,
    up: bool,
    tilde: bool,
    wildcard: bool,
    has_hotif: bool,
}

impl HookHotkeyEntry {
    fn from_name(name: &str, has_hotif: bool) -> Result<Self, String> {
        let spelling: String = name.chars().filter(|c| *c != '{' && *c != '}').collect();
        let spec = ahk::hotkeys::parse(&spelling, true)?;
        let mut modifiers = Vec::new();
        for m in &spec.modifiers {
            let lower = m.to_ascii_lowercase();
            let mapped = match lower.as_str() {
                "ctrl" if name.contains("<^") && !name.contains("^>") && !name.contains(">^") => {
                    "lctrl".to_string()
                }
                "shift" if name.contains("<+") && !name.contains("+>") && !name.contains(">+") => {
                    "lshift".to_string()
                }
                "alt" if name.contains("<!") && !name.contains("!>") && !name.contains(">!") => {
                    "lalt".to_string()
                }
                "win" if name.contains("<#") && !name.contains("#>") && !name.contains(">#") => {
                    "lwin".to_string()
                }
                _ => canonical_hook_key(&lower),
            };
            modifiers.push(mapped);
        }
        let key = canonical_hook_key(&spec.key);
        let vk_match = parse_vk_spec(&key);
        Ok(Self {
            name: name.to_string(),
            key,
            vk_match,
            combination_prefix: spec.combination.as_deref().map(canonical_hook_key),
            modifiers,
            up: spec.up,
            tilde: spec.tilde,
            wildcard: spec.custom,
            has_hotif,
        })
    }

    fn modifier_matches(&self, down: &[String], required: &str) -> bool {
        match required {
            "ctrl" => down.iter().any(|k| k == "lctrl" || k == "rctrl" || k == "ctrl"),
            "shift" => down.iter().any(|k| k == "lshift" || k == "rshift" || k == "shift"),
            "alt" => down.iter().any(|k| k == "lalt" || k == "ralt" || k == "alt"),
            "win" => down.iter().any(|k| k == "lwin" || k == "rwin" || k == "win"),
            exact => down.iter().any(|k| k == exact),
        }
    }

    fn held_modifier_is_expected(&self, held: &str) -> bool {
        let generic = match held {
            "lctrl" | "rctrl" => "ctrl",
            "lshift" | "rshift" => "shift",
            "lalt" | "ralt" => "alt",
            "lwin" | "rwin" => "win",
            other => other,
        };
        self.modifiers.iter().any(|m| m == held || m == generic)
    }

    fn matches_event(&self, down: &[String], key: &str, vk: u16, is_down: bool) -> bool {
        if self.up == is_down {
            return false;
        }
        if self.key != key && !(vk != 0 && self.vk_match == Some(vk)) {
            return false;
        }
        if let Some(ref prefix) = self.combination_prefix {
            return !prefix.is_empty() && down.iter().any(|k| k == prefix);
        }
        for req in &self.modifiers {
            if !self.modifier_matches(down, req) {
                return false;
            }
        }
        if !self.wildcard {
            for held in down {
                if !is_hook_modifier_key(held) || held == key {
                    continue;
                }
                if !self.held_modifier_is_expected(held) {
                    return false;
                }
            }
        }
        true
    }
}

/// Platform-independent keyboard-hook hotkey matcher shared by Windows
/// (`WH_KEYBOARD_LL`) and macOS (`CGEventTap`).
///
/// Supports key-up (`^a up`), wildcards (`*a`), passthrough (`~^c`), forced
/// hook (`$a`), custom two-key combinations (`a & b`), and side-specific
/// left/right modifiers (`<^a`, `>^a`).
#[derive(Clone, Debug, Default)]
pub struct HookHotkeyMatcher {
    entries: Vec<HookHotkeyEntry>,
    down: Vec<String>,
    suppressed_down: Vec<String>,
}

impl HookHotkeyMatcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a hotkey spelling requires the mouse hook (`WH_MOUSE_LL`).
    pub fn needs_mouse_hook(name: &str) -> bool {
        if ahk::hotkeys::parse_hotstring(name).is_some() {
            return false;
        }
        let spelling: String = name.chars().filter(|c| *c != '{' && *c != '}').collect();
        let Ok(spec) = ahk::hotkeys::parse(&spelling, true) else {
            return false;
        };
        is_mouse_key(&canonical_hook_key(&spec.key))
            || spec
                .combination
                .as_deref()
                .is_some_and(|prefix| is_mouse_key(&canonical_hook_key(prefix)))
    }

    /// Whether a hotkey spelling requires the low-level hook instead of OS
    /// `RegisterHotKey` / Carbon `RegisterEventHotKey`.
    pub fn needs_keyboard_hook(name: &str) -> bool {
        if ahk::hotkeys::parse_hotstring(name).is_some() {
            return false;
        }
        let spelling: String = name.chars().filter(|c| *c != '{' && *c != '}').collect();
        let Ok(spec) = ahk::hotkeys::parse(&spelling, true) else {
            return false;
        };
        spec.up
            || spec.custom
            || spec.tilde
            || spec.use_hook
            || spec.combination.is_some()
            || name.contains('<')
            || name.contains('>')
            || is_mouse_key(&canonical_hook_key(&spec.key))
            || spec
                .combination
                .as_deref()
                .is_some_and(|prefix| is_mouse_key(&canonical_hook_key(prefix)))
    }

    /// Register (or replace) a keyboard-hook hotkey spelling.
    pub fn register(&mut self, name: &str) -> Result<(), String> {
        self.register_with_hotif(name, false)
    }

    /// Register (or replace) a keyboard-hook hotkey spelling, optionally marking
    /// it as conditioned (`#HotIf`) for synchronous hook-time evaluation.
    pub fn register_with_hotif(&mut self, name: &str, has_hotif: bool) -> Result<(), String> {
        let entry = HookHotkeyEntry::from_name(name, has_hotif)?;
        if let Some(existing) = self.entries.iter_mut().find(|existing| existing.name == name) {
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
        Ok(())
    }

    /// Remove a previously registered keyboard-hook hotkey spelling.
    pub fn unregister(&mut self, name: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|existing| existing.name != name);
        self.entries.len() != before
    }

    /// Registered keyboard-hook hotkey spellings in registration order.
    pub fn list(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    /// Whether no keyboard-hook hotkeys are registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clear held-key state (e.g. when the hook is uninstalled).
    pub fn reset(&mut self) {
        self.down.clear();
        self.suppressed_down.clear();
    }

    /// Remember that a suppressed key-down event blocked the physical key, so its
    /// matching key-up event is also suppressed cleanly.
    pub fn mark_suppressed_down(&mut self, key_name: &str) {
        let key = canonical_hook_key(key_name);
        if !is_wheel_key(&key) && !self.suppressed_down.iter().any(|k| k == &key) {
            self.suppressed_down.push(key);
        }
    }

    /// Feed one key transition with optional VK code and return:
    /// `(candidates: Vec<(name, has_hotif, tilde)>, suppressed_orphan_up)`.
    pub fn feed_key_candidates(
        &mut self,
        key_name: &str,
        vk: u16,
        is_down: bool,
    ) -> (Vec<(String, bool, bool)>, bool) {
        let key = canonical_hook_key(key_name);
        let wheel = is_wheel_key(&key);
        let mut suppressed_orphan_up = false;
        if is_down && !wheel {
            if !self.down.iter().any(|k| k == &key) {
                self.down.push(key.clone());
            }
        } else {
            self.down.retain(|k| k != &key);
            if !is_down && let Some(pos) = self.suppressed_down.iter().position(|k| k == &key) {
                self.suppressed_down.remove(pos);
                suppressed_orphan_up = true;
            }
        }
        let mut matched = Vec::new();
        for entry in &self.entries {
            if entry.matches_event(&self.down, &key, vk, is_down) {
                matched.push((entry.name.clone(), entry.has_hotif, entry.tilde));
            }
        }
        (matched, suppressed_orphan_up)
    }

    /// Feed one key transition and return `(fired_names, should_suppress)`.
    ///
    /// `should_suppress` is `true` when at least one matched hotkey does not
    /// carry the `~` passthrough prefix.
    pub fn feed_key(&mut self, key_name: &str, is_down: bool) -> (Vec<String>, bool) {
        let (candidates, _) = self.feed_key_candidates(key_name, 0, is_down);
        let mut fired = Vec::new();
        let mut suppress = false;
        for (name, _, tilde) in candidates {
            fired.push(name);
            if !tilde {
                suppress = true;
            }
        }
        (fired, suppress)
    }
}

/// The watcher of the keyboard of the machine.
pub struct Watcher {
    /// The device the events are read from.
    ///
    /// The watcher of the cases has no device: the matching is what they
    /// are about.
    device: Option<File>,
    /// The reason the device could not be read, when it could not be.
    failure: Option<String>,
    /// Active keyboard keymap for character decoding (all XKB layouts via `libxkbcommon` + fallbacks).
    keymap: crate::keymap::ActiveKeymap,
    /// The codes of the keys that are down.
    down: Vec<u16>,
    /// The hotkeys the script registered.
    hotkeys: Vec<Entry>,
    /// The hotstrings the script registered.
    hotstrings: Vec<Hotstring>,
    /// The text that was typed since the last hotstring.
    typed: String,
    /// The hotkey that was pressed since the last question.
    fired: Option<String>,
    /// Additional fired hotkeys/hotstrings queued when multiple trigger in one poll.
    queued_fired: VecDeque<String>,
}

impl Watcher {
    /// The watcher of the keyboard of the machine.
    ///
    /// The device is not opened here: it is opened when the first events
    /// are wanted. The keyboard of the box is made when the script types
    /// for the first time, and a watcher that wanted a device that is not
    /// there yet would say that the hotkeys cannot be watched.
    pub fn open() -> Result<Self, String> {
        Ok(Watcher {
            device: None,
            failure: None,
            keymap: crate::keymap::ActiveKeymap::detect(),
            down: Vec::new(),
            hotkeys: Vec::new(),
            hotstrings: Vec::new(),
            typed: String::new(),
            fired: None,
            queued_fired: VecDeque::new(),
        })
    }

    /// A watcher with no device, for the cases that are about the
    /// matching.
    #[cfg(test)]
    fn bare() -> Self {
        Watcher {
            device: None,
            failure: None,
            keymap: crate::keymap::ActiveKeymap::default(),
            down: Vec::new(),
            hotkeys: Vec::new(),
            hotstrings: Vec::new(),
            typed: String::new(),
            fired: None,
            queued_fired: VecDeque::new(),
        }
    }

    fn push_fired(&mut self, name: String) {
        if self.fired.is_none() {
            self.fired = Some(name);
        } else {
            self.queued_fired.push_back(name);
        }
    }

    fn take_fired(&mut self) -> Option<String> {
        let next = self.fired.take();
        if self.fired.is_none() {
            self.fired = self.queued_fired.pop_front();
        }
        next
    }

    /// Read the events that are waiting, and answer what they say.
    pub fn read_events(&mut self) {
        let events = self.read();
        for event in &events {
            self.handle(event);
        }
    }

    /// Open the device of the keyboard, when it is not open yet.
    ///
    /// The device is not opened here: it is opened when the first events
    /// are wanted. The keyboard of the box is made when the script types
    /// for the first time, and a watcher that wanted a device that is not
    /// there yet would say that the hotkeys cannot be watched.
    fn ensure_the_device(&mut self) -> Result<(), String> {
        if self.device.is_some() {
            return Ok(());
        }
        let path = match device_path() {
            Ok(path) => path,
            Err(reason) => {
                self.failure = Some(reason.clone());
                return Err(reason);
            }
        };
        match open_device(&path) {
            Ok(device) => {
                self.device = Some(device);
                Ok(())
            }
            Err(reason) => {
                self.failure = Some(reason.clone());
                Err(reason)
            }
        }
    }

    /// Wait for an event of the keyboard, at most `timeout` milliseconds.
    ///
    /// The device is watched with `poll`: the wait blocks until the kernel
    /// says that the device has something to say, or until the timeout is
    /// over. The answer says whether something arrived.
    pub fn wait_for_an_event(&mut self, timeout: u64) -> Result<bool, String> {
        self.ensure_the_device()?;
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            let Some(device) = self.device.as_ref() else {
                return Err(
                    self.failure
                        .clone()
                        .unwrap_or_else(|| "the keyboard of this box cannot be watched.".to_string()),
                );
            };
            let mut fds = [PollFd {
                fd: device.as_raw_fd(),
                events: POLLIN,
                revents: 0,
            }];
            let ready = unsafe { poll(fds.as_mut_ptr(), 1, timeout.min(i32::MAX as u64) as i32) };
            if ready < 0 {
                return Err("the wait of the keyboard of this box failed".to_string());
            }
            if ready == 0 {
                return Ok(false);
            }
            if (fds[0].revents & (POLLHUP | POLLERR | POLLNVAL)) != 0 && (fds[0].revents & POLLIN) == 0 {
                self.device = None;
                let msg = "the watched input device disconnected".to_string();
                self.failure = Some(msg.clone());
                return Err(msg);
            }
            self.read_events();
            if self.device.is_none()
                && let Some(msg) = self.failure.clone()
            {
                return Err(msg);
            }
            Ok(true)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = timeout;
            Err(NOT_LINUX.to_string())
        }
    }

    /// The events that are waiting at the device.
    fn read(&mut self) -> Vec<InputEvent> {
        if self.device.is_none() {
            let path = match device_path() {
                Ok(path) => path,
                Err(reason) => {
                    self.failure = Some(reason);
                    return Vec::new();
                }
            };
            match open_device(&path) {
                Ok(device) => self.device = Some(device),
                Err(reason) => {
                    self.failure = Some(reason);
                    return Vec::new();
                }
            }
        }
        let Some(device) = self.device.as_mut() else {
            return Vec::new();
        };
        let mut buffer = [0u8; EVENT_SIZE * 64];
        let mut events: Vec<InputEvent> = Vec::new();
        let mut disconnected = false;
        loop {
            let read = match device.read(&mut buffer) {
                Ok(0) => {
                    disconnected = true;
                    break;
                }
                Ok(read) => read,
                // The device is not blocking: there is nothing to read
                // now, and that is not a failure.
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) => {
                    if error.raw_os_error() == Some(19) {
                        disconnected = true;
                        self.failure = Some("the watched input device disconnected".to_string());
                    }
                    break;
                }
            };
            let mut offset = 0;
            while offset + EVENT_SIZE <= read {
                let event = unsafe {
                    std::ptr::read_unaligned(buffer.as_ptr().add(offset) as *const InputEvent)
                };
                offset += EVENT_SIZE;
                events.push(event);
            }
        }
        if disconnected {
            self.device = None;
        }
        events
    }

    /// What one event of the kernel says.
    ///
    /// Returns `true` if a non-passthrough (`~`-less) hotkey matched this event.
    fn handle(&mut self, event: &InputEvent) -> bool {
        if event.kind != EV_KEY {
            return false;
        }
        match event.value {
            // The key went down.
            1 => {
                record_prior_key(&name_of(event.code));
                if !self.down.contains(&event.code) {
                    self.down.push(event.code);
                }
                self.key_down(event.code)
            }
            // The key came up.
            0 => {
                self.down.retain(|held| *held != event.code);
                self.key_up(event.code)
            }
            // The key repeats: it is already down.
            _ => false,
        }
    }

    /// The hotkey that the key that went down is, if it is one.
    fn key_down(&mut self, code: u16) -> bool {
        let mut suppressed = false;
        let mut matched_name: Option<String> = None;
        for entry in &self.hotkeys {
            if entry.spec.up {
                continue;
            }
            if entry.spec.code != code {
                continue;
            }
            if !self.entry_holds(entry) {
                continue;
            }
            matched_name = Some(entry.name.clone());
            if !entry.spec.tilde {
                suppressed = true;
            }
            break;
        }
        if let Some(name) = matched_name {
            self.push_fired(name);
        }
        // Ctrl / Alt / Meta shortcuts do not type text into hotstrings.
        let shortcut_mod = self.down.contains(&LEFTCTRL)
            || self.down.contains(&RIGHTCTRL)
            || self.down.contains(&LEFTALT)
            || self.down.contains(&RIGHTALT)
            || self.down.contains(&LEFTMETA)
            || self.down.contains(&RIGHTMETA);
        if shortcut_mod {
            return suppressed;
        }
        // BackSpace (evdev code 14) undoes the last typed character for hotstrings.
        if code == 14 {
            self.typed.pop();
            return suppressed;
        }
        // Escape / navigation keys (Esc=1, Home=102, Up=103, PgUp=104, Left=105,
        // Right=106, End=107, Down=108, PgDn=109) reset the hotstring buffer.
        if matches!(code, 1 | 102..=109) {
            self.typed.clear();
            return suppressed;
        }
        // The text that was typed may be the text of a hotstring.
        if let Some(character) = self.character_of(code) {
            self.typed.push(character);
            if self.typed.chars().count() > 128 {
                let keep_from = self
                    .typed
                    .char_indices()
                    .rev()
                    .nth(127)
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                self.typed.drain(..keep_from);
            }
            self.hotstring_fired();
        }
        suppressed
    }

    /// The hotkey that the key that came up is, if it is one.
    fn key_up(&mut self, code: u16) -> bool {
        let mut suppressed = false;
        let mut matched_name: Option<String> = None;
        for entry in &self.hotkeys {
            if !entry.spec.up {
                continue;
            }
            if entry.spec.code != code {
                continue;
            }
            if !self.entry_holds(entry) {
                continue;
            }
            matched_name = Some(entry.name.clone());
            if !entry.spec.tilde {
                suppressed = true;
            }
            break;
        }
        if let Some(name) = matched_name {
            self.push_fired(name);
        }
        suppressed
    }

    /// The hotstring that the text that was typed is, if it is one.
    ///
    /// Respects `:C:` (case-sensitive) and `:?:` (trigger inside a word), and
    /// consumes the matched suffix out of the typing buffer (char-safe for Unicode).
    fn hotstring_fired(&mut self) {
        // The character that came last is the one the question is about: an
        // ending character asks the text that was typed before it, and any
        // other one asks the text that ends with it.
        let fired = match self.typed.chars().next_back() {
            Some(last) if ahk::hotkeys::is_an_ending_character(last) => {
                let before = &self.typed[..self.typed.len() - last.len_utf8()];
                the_hotstring_at_the_tail(&self.hotstrings, before, false)
                    .map(|(start, _)| format!("{}{last}", &before[start..]))
            }
            _ => None,
        };
        let fired = match fired {
            Some(fired) => Some(fired),
            None => the_hotstring_at_the_tail(&self.hotstrings, &self.typed, true)
                .map(|(start, _)| self.typed[start..].to_string()),
        };
        if let Some(fired) = fired {
            let keep = self.typed.len() - fired.len();
            self.push_fired(fired);
            self.typed.truncate(keep);
        }
    }

    /// Whether a hotkey's modifiers or custom combination prefix (`a & b`) hold.
    fn entry_holds(&self, entry: &Entry) -> bool {
        if let Some(ref prefix) = entry.spec.combination {
            if prefix.is_empty() {
                return false;
            }
            let Ok(prefix_code) = ahk::keys::resolve_name(prefix) else {
                return false;
            };
            return self.down.contains(&prefix_code);
        }
        self.modifiers_hold(entry)
    }

    /// Whether the modifiers the hotkey wants are down.
    ///
    /// Generic modifiers (`ctrl`, `shift`, `alt`, `win`) match either the left
    /// or right physical key; side-specific modifiers (`<^`/`>^`, `<+`/`>+`,
    /// `<!`/`>!`, `<#`/`>#`) match only that side. A hotkey with the `*` prefix
    /// fires for any extra modifiers.
    fn modifiers_hold(&self, entry: &Entry) -> bool {
        let spec = &entry.spec;
        let name = &entry.name;
        let left_only_ctrl = name.contains("<^") && !name.contains("^>") && !name.contains(">^");
        let left_only_shift = name.contains("<+") && !name.contains("+>") && !name.contains(">+");
        let left_only_alt = name.contains("<!") && !name.contains("!>") && !name.contains(">!");
        let left_only_win = name.contains("<#") && !name.contains("#>") && !name.contains(">#");

        for modifier in &spec.modifiers {
            let holds = match modifier.as_str() {
                "ctrl" if left_only_ctrl => self.down.contains(&LEFTCTRL),
                "ctrl" => self.down.contains(&LEFTCTRL) || self.down.contains(&RIGHTCTRL),
                "shift" if left_only_shift => self.down.contains(&LEFTSHIFT),
                "shift" => self.down.contains(&LEFTSHIFT) || self.down.contains(&RIGHTSHIFT),
                "alt" if left_only_alt => self.down.contains(&LEFTALT),
                "alt" => self.down.contains(&LEFTALT) || self.down.contains(&RIGHTALT),
                "win" if left_only_win => self.down.contains(&LEFTMETA),
                "win" => self.down.contains(&LEFTMETA) || self.down.contains(&RIGHTMETA),
                other => self.down.contains(&code_of_modifier(other)),
            };
            if !holds {
                return false;
            }
        }
        if spec.custom {
            return true;
        }
        for held in &self.down {
            if !is_modifier(*held) {
                continue;
            }
            let exact = name_of_modifier(*held);
            let allowed = match *held {
                LEFTCTRL => spec.modifiers.iter().any(|m| m == "ctrl" || m == "lctrl"),
                RIGHTCTRL => {
                    spec.modifiers.iter().any(|m| m == "rctrl")
                        || (!left_only_ctrl && spec.modifiers.iter().any(|m| m == "ctrl"))
                }
                LEFTSHIFT => spec.modifiers.iter().any(|m| m == "shift" || m == "lshift"),
                RIGHTSHIFT => {
                    spec.modifiers.iter().any(|m| m == "rshift")
                        || (!left_only_shift && spec.modifiers.iter().any(|m| m == "shift"))
                }
                LEFTALT => spec.modifiers.iter().any(|m| m == "alt" || m == "lalt"),
                RIGHTALT => {
                    spec.modifiers.iter().any(|m| m == "ralt")
                        || (!left_only_alt && spec.modifiers.iter().any(|m| m == "alt"))
                }
                LEFTMETA => spec.modifiers.iter().any(|m| m == "win" || m == "lwin"),
                RIGHTMETA => {
                    spec.modifiers.iter().any(|m| m == "rwin")
                        || (!left_only_win && spec.modifiers.iter().any(|m| m == "win"))
                }
                _ => spec.modifiers.iter().any(|m| m == &exact),
            };
            if !allowed {
                return false;
            }
        }
        true
    }

    /// The character the key that went down typed, if it typed one.
    fn character_of(&self, code: u16) -> Option<char> {
        let shifted = self.down.contains(&LEFTSHIFT) || self.down.contains(&RIGHTSHIFT);
        self.keymap
            .key_to_char(code, shifted)
            .or_else(|| characters().get(&(code, shifted)).copied())
    }
}

/// The characters the keys of the layout type.
///
/// The table of the language says which key types a character, and the
/// watcher asks the other way round.
fn characters() -> &'static BTreeMap<(u16, bool), char> {
    static CHARACTERS: OnceLock<BTreeMap<(u16, bool), char>> = OnceLock::new();
    CHARACTERS.get_or_init(|| {
        let mut table: BTreeMap<(u16, bool), char> = BTreeMap::new();
        for code in 0x20u8..0x7f {
            let character = code as char;
            if let Some((key, shifted)) = ahk::keys::character_stroke(character) {
                table.entry((key, shifted)).or_insert(character);
            }
        }
        table
    })
}

/// The code of a modifier, by the name the runtime gives it.
fn code_of_modifier(name: &str) -> u16 {
    match name {
        "rctrl" => RIGHTCTRL,
        "shift" | "lshift" => LEFTSHIFT,
        "rshift" => RIGHTSHIFT,
        "alt" | "lalt" => LEFTALT,
        "ralt" => RIGHTALT,
        "win" | "lwin" => LEFTMETA,
        "rwin" => RIGHTMETA,
        _ => LEFTCTRL,
    }
}

/// The name of a modifier, by the name the runtime gives it.
fn name_of_modifier(code: u16) -> String {
    match code {
        RIGHTCTRL => "rctrl".to_string(),
        LEFTSHIFT => "shift".to_string(),
        RIGHTSHIFT => "rshift".to_string(),
        LEFTALT => "alt".to_string(),
        RIGHTALT => "ralt".to_string(),
        LEFTMETA => "win".to_string(),
        RIGHTMETA => "rwin".to_string(),
        _ => "ctrl".to_string(),
    }
}

/// Whether a code is one of the modifiers.
fn is_modifier(code: u16) -> bool {
    matches!(
        code,
        LEFTCTRL | RIGHTCTRL | LEFTSHIFT | RIGHTSHIFT | LEFTALT | RIGHTALT | LEFTMETA | RIGHTMETA
    )
}

/// The name of a key, the way the runtime names it.
///
/// WHY it is public: the two backends of the box name a key the same way,
/// and the X11 one has to name the keys that its own server says are down
/// with the names that the runtime uses.
pub fn name_of(code: u16) -> String {
    if is_modifier(code) {
        return name_of_modifier(code);
    }
    ahk::keys::EVDEV
        .iter()
        .find(|(_, key_code)| *key_code == code)
        .map(|(name, _)| name.to_lowercase())
        .unwrap_or_default()
}

/// The watcher of the keyboard.
///
/// The box runs one script at a time, and the watcher belongs to the
/// machine: it is opened when the first hotkey is registered.
static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);

/// The watcher, opened when it is not there yet.
fn watcher() -> Result<MutexGuard<'static, Option<Watcher>>, String> {
    let mut guard = WATCHER
        .lock()
        .map_err(|_| "the watcher of the keyboard is broken.".to_string())?;
    if guard.is_none() {
        *guard = Some(Watcher::open()?);
    }
    Ok(guard)
}

/// The watcher of the keyboard, and the keyboard it watches.
fn watching() -> Result<MutexGuard<'static, Option<Watcher>>, String> {
    watcher()
}

/// Whether the keyboard of this machine can be watched.
///
/// WHY the question is asked: the watcher opens the device of the
/// keyboard when the first events are wanted, so a box without a device
/// to watch accepts the hotkeys and says why only when they are asked
/// for. The X11 backend asks this question before it takes the hotkeys
/// into its own hands: on Linux the watcher of the device is the truth
/// about the keys, and on a box without one the X11 grabs the keys of
/// the server.
pub fn the_keyboard_can_be_watched() -> Result<bool, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    Ok(watcher.ensure_the_device().is_ok())
}

/// Register a hotkey with the watcher.
///
/// The name is the spelling of the script. A name that is a hotstring is
/// a text that fires a function when it is typed, and everything else is
/// a key.
pub fn register(name: &str) -> Result<String, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    if let Some(entry) = Hotstring::from_name(name) {
        watcher
            .hotstrings
            .retain(|hotstring| hotstring.name != name);
        watcher.hotstrings.push(entry);
        return Ok(name.to_string());
    }
    // The spelling of the hotkey is the one of the v2, and the name of one
    // character is the name of a key there: the machine refuses the key that
    // it does not have.
    let spec = ahk::hotkeys::parse(name, true)?;
    watcher.hotkeys.retain(|entry| entry.name != name);
    watcher.hotkeys.push(Entry {
        name: name.to_string(),
        spec,
    });
    Ok(name.to_string())
}

/// Take a hotkey away from the watcher.
pub fn unregister(name: &str) -> Result<String, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    watcher.hotkeys.retain(|entry| entry.name != name);
    watcher
        .hotstrings
        .retain(|hotstring| hotstring.name != name);
    Ok(name.to_string())
}

/// The hotkeys that are registered.
pub fn list() -> Result<Vec<String>, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    let mut names: Vec<String> = watcher
        .hotkeys
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    names.extend(
        watcher
            .hotstrings
            .iter()
            .map(|hotstring| hotstring.name.clone()),
    );
    Ok(names)
}

/// The hotkey that was pressed since the last question.
///
/// The name of a hotkey is the name the script gave it, and the name of
/// a hotstring is the text that was typed.
pub fn fired() -> Result<Option<String>, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    watcher.read_events();
    if let Some(reason) = watcher.failure.take() {
        return Err(reason);
    }
    Ok(watcher.take_fired())
}

/// Feed an `evdev` key transition read by `LinuxInputHook` (while it holds an
/// exclusive `EVIOCGRAB`) into the global hotkey/hotstring [`Watcher`] so
/// registered hotkeys and hotstrings continue firing seamlessly during active
/// capture. Returns `true` if a non-passthrough (`~`-less) hotkey matched.
pub fn feed_external_key(code: u16, value: i32) -> bool {
    let Ok(mut guard) = WATCHER.lock() else {
        return false;
    };
    let Some(watcher) = guard.as_mut() else {
        return false;
    };
    watcher.handle(&InputEvent {
        time: Timeval {
            seconds: 0,
            microseconds: 0,
        },
        kind: EV_KEY,
        code,
        value,
    })
}

/// Whether an event of the keyboard is waiting, and the wait for it.
///
/// The wait blocks until the kernel says that the device has something to
/// say, or until the timeout is over. The answer says whether something
/// arrived.
pub fn an_event_is_waited(timeout: u64) -> Result<bool, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    watcher.wait_for_an_event(timeout)
}

static PRIOR_KEY: Mutex<Option<String>> = Mutex::new(None);

/// Record the most recently observed physical key name (`A_PriorKey`).
pub fn record_prior_key(name: &str) {
    if name.is_empty() {
        return;
    }
    if let Ok(mut guard) = PRIOR_KEY.lock() {
        *guard = Some(name.to_string());
    }
}

/// Return the most recently observed physical key name (`A_PriorKey`).
pub fn prior_key() -> Option<String> {
    PRIOR_KEY.lock().ok().and_then(|g| g.clone())
}

/// Whether a key is down right now.
pub fn key_is_down(name: &str) -> Result<bool, String> {
    let code = ahk::keys::resolve_name(name)
        .map_err(|_| format!("the keyboard of this box has no key named {name}."))?;
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    watcher.read_events();
    Ok(watcher.down.contains(&code))
}

/// The keys that are down right now.
pub fn keys_down() -> Result<Vec<String>, String> {
    let mut guard = watching()?;
    let watcher = guard
        .as_mut()
        .ok_or_else(|| "the keyboard of this box cannot be watched.".to_string())?;
    watcher.read_events();
    Ok(watcher.down.iter().map(|code| name_of(*code)).collect())
}

/// The device the events of the keyboard are read from.
///
/// The variable may hold the path of the device or its name: a path that
/// is there is the device, and a name is looked for in the devices of the
/// machine.
fn device_path() -> Result<PathBuf, String> {
    match std::env::var(DEVICE_VARIABLE) {
        Ok(name) if !name.is_empty() => {
            let path = PathBuf::from(&name);
            if path.exists() {
                return Ok(path);
            }
            device_named(&name).ok_or_else(|| {
                format!("the device {name:?} is not one of the devices of the machine.")
            })
        }
        _ => device_of_the_machine(),
    }
}

/// The event node of the device with this name.
///
/// The text is the one of `/proc/bus/input/devices`, and the name is the
/// one of the `N: Name=` field. The virtual devices are not skipped: the
/// keyboard of the box is one of them, and it is the one that the
/// measurement watches.
#[cfg(target_os = "linux")]
fn device_named(name: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string("/proc/bus/input/devices").ok()?;
    let wanted = name.to_lowercase();
    for block in text.split("\n\n") {
        if field(block, "N: Name=").to_lowercase() != wanted {
            continue;
        }
        let handlers = field(block, "H: Handlers=");
        let event = handlers
            .split_whitespace()
            .find(|word| word.starts_with("event"))?;
        return Some(PathBuf::from(format!("/dev/input/{event}")));
    }
    None
}

/// The device the events of the keyboard are read from, on a box that is
/// not Linux.
#[cfg(not(target_os = "linux"))]
fn device_named(_name: &str) -> Option<PathBuf> {
    None
}

/// The device the events of the keyboard are read from.
///
/// The devices of the machine are in `/proc/bus/input/devices`, and the
/// block of the physical keyboard says which event node it is.
#[cfg(target_os = "linux")]
fn device_of_the_machine() -> Result<PathBuf, String> {
    let text = std::fs::read_to_string("/proc/bus/input/devices")
        .map_err(|error| format!("the devices of the machine cannot be read: {error}"))?;
    match device_in(&text) {
        Some(event) => Ok(PathBuf::from(format!("/dev/input/{event}"))),
        None => Err(
            "this machine has no keyboard to watch: the devices of /proc/bus/input/devices say so."
                .to_string(),
        ),
    }
}

/// The device of the keyboard, on a box that is not Linux.
#[cfg(not(target_os = "linux"))]
fn device_of_the_machine() -> Result<PathBuf, String> {
    Err(NOT_LINUX.to_string())
}

/// The event node of the physical keyboard, in the devices of the
/// machine.
///
/// The text is the one of `/proc/bus/input/devices`. The keyboard of the
/// machine is the one whose name says it is a keyboard, whose `Phys` is
/// not empty and whose `Sysfs` is not under `/devices/virtual/`: the
/// devices that the box makes are virtual, and a hotkey that fires on
/// them is a hotkey that fires on what the script types.
#[cfg(any(target_os = "linux", test))]
fn device_in(text: &str) -> Option<String> {
    for block in text.split("\n\n") {
        let name = field(block, "N: Name=");
        let phys = field(block, "P: Phys=");
        let sysfs = field(block, "S: Sysfs=");
        let handlers = field(block, "H: Handlers=");
        if !name.to_lowercase().contains("keyboard") {
            continue;
        }
        if sysfs.starts_with("/devices/virtual/") || phys.is_empty() {
            continue;
        }
        let event = handlers
            .split_whitespace()
            .find(|word| word.starts_with("event"))?;
        return Some(event.to_string());
    }
    None
}

/// The value of a field of a block of the devices.
fn field(block: &str, prefix: &str) -> String {
    for line in block.lines() {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest.trim().trim_matches('"').to_string();
        }
    }
    String::new()
}

/// The device the events are read from.
#[cfg(target_os = "linux")]
fn open_device(path: &Path) -> Result<File, String> {
    std::fs::OpenOptions::new()
        .read(true)
        // The device is not blocking: the watcher asks it for the events
        // that are there and comes back.
        .custom_flags(crate::sys::O_NONBLOCK)
        .open(path)
        .map_err(|error| format!("the keyboard of this box cannot be read: {error}"))
}

/// The device the events are read from, on a box that is not Linux.
#[cfg(not(target_os = "linux"))]
fn open_device(_path: &Path) -> Result<File, String> {
    Err(NOT_LINUX.to_string())
}

// -- Live Linux evdev InputHook ------------------------------------------------

#[cfg(target_os = "linux")]
const EV_REL: u16 = 0x02;
const REL_HWHEEL: u16 = 0x06;
const REL_WHEEL: u16 = 0x08;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;
#[cfg(target_os = "linux")]
const EVIOCGRAB: u64 = 0x4004_4590;

/// Find the physical mouse `/dev/input/eventN` handler in `/proc/bus/input/devices`.
pub fn mouse_device_in(text: &str) -> Option<String> {
    for block in text.split("\n\n") {
        let name = field(block, "N: Name=").trim_matches('"').to_string();
        let handlers = field(block, "H: Handlers=");
        let sysfs = field(block, "S: Sysfs=");
        let is_mouse = handlers.split_whitespace().any(|word| word.starts_with("mouse"));
        if !is_mouse {
            continue;
        }
        if sysfs.contains("/virtual/")
            || name.to_lowercase().contains("virtual")
            || name.to_lowercase().contains("ahk ")
        {
            continue;
        }
        if let Some(event) = handlers
            .split_whitespace()
            .find(|word| word.starts_with("event"))
        {
            return Some(event.to_string());
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn mouse_device_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("AHK_MOUSE_DEVICE")
        && !path.is_empty() {
            return Some(PathBuf::from(path));
        }
    let text = std::fs::read_to_string("/proc/bus/input/devices").ok()?;
    let handler = mouse_device_in(&text)?;
    Some(PathBuf::from(format!("/dev/input/{handler}")))
}

/// Per-key capture rules for `InputHook` (`VisibleText`, `VisibleNonText`,
/// and `KeyOpt(..., "S")`), shared across Linux (`evdev` + `uinput`) and X11
/// (`XGrabKeyboard` + `XTestFakeKeyEvent`).
#[derive(Clone, Debug)]
pub struct CaptureRules {
    pub visible_text: bool,
    pub visible_non_text: bool,
    pub suppressed: Vec<String>,
    /// Remembers whether each key slot was suppressed on `KEY_DOWN` so its
    /// matching repeats and `KEY_UP` always receive the identical decision
    /// (preventing stuck keys when rules change mid-keypress).
    suppressed_down: [bool; 512],
}

impl Default for CaptureRules {
    fn default() -> Self {
        Self {
            visible_text: true,
            visible_non_text: true,
            suppressed: Vec::new(),
            suppressed_down: [false; 512],
        }
    }
}

impl CaptureRules {
    /// Update capture visibility flags and explicit suppressed key list.
    pub fn update(&mut self, visible_text: bool, visible_non_text: bool, suppressed: &str) {
        self.visible_text = visible_text;
        self.visible_non_text = visible_non_text;
        self.suppressed = parse_suppressed_keys(suppressed);
    }

    /// Whether selective capture requires grabbing physical keyboard events
    /// and selectively re-injecting non-suppressed keys.
    pub fn needs_grab(&self) -> bool {
        !self.visible_text || !self.visible_non_text || !self.suppressed.is_empty()
    }

    /// Reset remembered per-key suppression flags (e.g. on ungrab/uninstall).
    pub fn clear_held(&mut self) {
        self.suppressed_down.fill(false);
    }

    /// Decide whether a key transition (`value`: `0` = up, `1` = down, `2` = repeat)
    /// should be suppressed (swallowed instead of forwarded to the focused app).
    ///
    /// Modifiers (`is_modifier == true`) are only suppressed if explicitly named
    /// in `suppressed` (or `{All}`), so `VisibleNonText=false` never leaves the
    /// compositor with stuck modifiers.
    pub fn decide(
        &mut self,
        slot: u16,
        value: i32,
        event: &ahk::desktop::InputHookEvent,
        is_modifier: bool,
    ) -> bool {
        let idx = (slot as usize) & 0x1FF;
        match value {
            0 => {
                let was = self.suppressed_down[idx];
                self.suppressed_down[idx] = false;
                was
            }
            2 => self.suppressed_down[idx],
            _ => {
                let explicit = self
                    .suppressed
                    .iter()
                    .any(|token| capture_token_matches(token, event));
                let suppress = if explicit {
                    true
                } else if is_modifier {
                    false
                } else if event.ch.is_some() {
                    !self.visible_text
                } else {
                    !self.visible_non_text
                };
                self.suppressed_down[idx] = suppress;
                suppress
            }
        }
    }
}

/// Parse an AHK `InputHook` suppressed-keys list (e.g. `"{Enter} {Tab}, a, vk41, sc01E"`).
pub fn parse_suppressed_keys(spec: &str) -> Vec<String> {
    spec.split(|c: char| c == ',' || c.is_whitespace())
        .map(|s| s.trim().trim_matches(|c| c == '{' || c == '}'))
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn capture_token_matches(token: &str, event: &ahk::desktop::InputHookEvent) -> bool {
    let lower = token.to_ascii_lowercase();
    if lower == "all" {
        return true;
    }
    if let Some(hex) = lower.strip_prefix("vk")
        && let Ok(vk) = u16::from_str_radix(hex, 16) {
            return event.vk == vk;
        }
    if let Some(hex) = lower.strip_prefix("sc")
        && let Ok(sc) = u16::from_str_radix(hex, 16) {
            return event.sc == sc;
        }
    if canonical_hook_key(&lower) == canonical_hook_key(&event.key_name) {
        return true;
    }
    if let Some(ch) = event.ch {
        let mut chars = token.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return c.eq_ignore_ascii_case(&ch) || c == ch;
        }
    }
    false
}

/// Live Linux keyboard/mouse hook backed by `/dev/input/eventN` (`evdev`), with
/// per-key selective capture via `EVIOCGRAB` + `/dev/uinput` pass-through.
#[derive(Default)]
pub struct LinuxInputHook {
    #[cfg(target_os = "linux")]
    device: Option<File>,
    #[cfg(target_os = "linux")]
    mouse_device: Option<File>,
    #[cfg(target_os = "linux")]
    passthrough: Option<crate::keyboard::Keyboard>,
    #[cfg(target_os = "linux")]
    grabbed: bool,
    capture: CaptureRules,
    keymap: crate::keymap::ActiveKeymap,
    keyboard_installed: bool,
    mouse_installed: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    left_shift: bool,
    right_shift: bool,
    left_alt: bool,
    right_alt: bool,
    left_win: bool,
    right_win: bool,
    queued: Vec<ahk::desktop::InputHookEvent>,
}

#[cfg(target_os = "linux")]
impl Drop for LinuxInputHook {
    fn drop(&mut self) {
        self.release_grab();
    }
}

impl LinuxInputHook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_keymap(&mut self, keymap: crate::keymap::ActiveKeymap) {
        self.keymap = keymap;
    }

    pub fn installed(&self) -> (bool, bool) {
        (self.keyboard_installed, self.mouse_installed)
    }

    /// Inspect active capture rules (used by unit tests and diagnostics).
    pub fn capture_rules(&self) -> &CaptureRules {
        &self.capture
    }

    #[cfg(target_os = "linux")]
    fn grab_disabled_by_env() -> bool {
        std::env::var("AHK_HOOK_GRAB")
            .ok()
            .is_some_and(|v| matches!(v.trim(), "0" | "false" | "no"))
    }

    #[cfg(target_os = "linux")]
    fn grab_forced_by_env() -> bool {
        std::env::var("AHK_HOOK_GRAB")
            .ok()
            .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes"))
    }

    #[cfg(target_os = "linux")]
    fn release_grab(&mut self) {
        if let Some(kb) = self.passthrough.as_mut() {
            kb.release_all_held();
        }
        if self.grabbed {
            if let Some(file) = self.device.as_ref() {
                use std::os::unix::io::AsRawFd;
                let _ = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 0) };
            }
            self.grabbed = false;
        }
        self.capture.clear_held();
    }

    #[cfg(target_os = "linux")]
    fn sync_grab_state(&mut self) -> Result<(), String> {
        if Self::grab_disabled_by_env() {
            self.release_grab();
            return Ok(());
        }
        let want_grab = Self::grab_forced_by_env() || self.capture.needs_grab();
        if !want_grab {
            self.release_grab();
            return Ok(());
        }
        if self.device.is_none()
            && let Ok(path) = device_path()
                && let Ok(file) = open_device(&path) {
                    self.device = Some(file);
                }
        if self.device.is_none() || self.grabbed {
            return Ok(());
        }
        // Ensure a virtual pass-through keyboard exists before grabbing so
        // non-suppressed keys continue reaching the focused application.
        if self.passthrough.is_none() && self.capture.needs_grab() {
            match crate::keyboard::Keyboard::open_passthrough() {
                Ok(kb) => self.passthrough = Some(kb),
                Err(error) => {
                    return Err(format!(
                        "selective InputHook capture requires /dev/uinput pass-through: {error}"
                    ));
                }
            }
        }
        if let Some(file) = self.device.as_ref() {
            use std::os::unix::io::AsRawFd;
            let rc = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 1) };
            if rc == 0 {
                self.grabbed = true;
            } else {
                return Err(format!(
                    "EVIOCGRAB on the keyboard device failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
        Ok(())
    }

    /// Configure per-key selective capture (`VisibleText`, `VisibleNonText`,
    /// `KeyOpt("S")`). When capture is active on Linux, grabs the physical
    /// `evdev` keyboard with `EVIOCGRAB` and selectively forwards non-suppressed
    /// keys through a virtual `/dev/uinput` pass-through keyboard while feeding
    /// all raw events to the hotkey/hotstring [`Watcher`].
    pub fn set_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        self.capture
            .update(visible_text, visible_non_text, suppressed);
        #[cfg(target_os = "linux")]
        {
            self.sync_grab_state()?;
        }
        Ok(())
    }

    /// Evaluate whether a raw `evdev` transition (`value`: `0` = up, `1` = down,
    /// `2` = repeat) is suppressed under the active capture rules, returning
    /// `(translated_event, should_suppress)`.
    pub fn process_evdev_transition(
        &mut self,
        code: u16,
        value: i32,
    ) -> (Option<ahk::desktop::InputHookEvent>, bool) {
        let is_down = value != 0;
        if value == 1 {
            record_prior_key(&name_of(code));
        }
        let event = self.translate_key(code, is_down);
        let suppress = match event.as_ref() {
            Some(ev) => self.capture.decide(code, value, ev, is_modifier(code)),
            None => false,
        };
        (event, suppress)
    }

    pub fn install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        self.keymap = crate::keymap::ActiveKeymap::detect();
        #[cfg(target_os = "linux")]
        {
            if keyboard && self.device.is_none()
                && let Ok(path) = device_path()
                    && let Ok(file) = open_device(&path) {
                        self.device = Some(file);
                    }
            if keyboard && (Self::grab_forced_by_env() || self.capture.needs_grab()) {
                let _ = self.sync_grab_state();
            }
            if mouse && self.mouse_device.is_none()
                && let Some(path) = mouse_device_path()
                    && let Ok(file) = open_device(&path) {
                        self.mouse_device = Some(file);
                    }
        }
        if keyboard {
            self.keyboard_installed = true;
        }
        if mouse {
            self.mouse_installed = true;
        }
        Ok(())
    }

    pub fn uninstall(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.release_grab();
            self.passthrough = None;
            self.device = None;
            self.mouse_device = None;
        }
        self.capture = CaptureRules::default();
        self.keyboard_installed = false;
        self.mouse_installed = false;
    }
}

/// Exclusive physical input blocker for Linux (`BlockInput("On")` / `BlockInput("Off")`)
/// backed by `evdev` `EVIOCGRAB` on the physical keyboard and mouse devices.
///
/// Works identically on both Linux X11 and Linux Wayland because `evdev` grabs
/// sit below the display server, while `ahk`'s own virtual `/dev/uinput`
/// keyboard and pointer continue injecting synthetic `Send`/`Click` events.
#[derive(Default)]
pub struct LinuxInputBlocker {
    #[cfg(target_os = "linux")]
    keyboard: Option<File>,
    #[cfg(target_os = "linux")]
    mouse: Option<File>,
    active: bool,
}

impl LinuxInputBlocker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_blocked(&mut self, on: bool) -> Result<(), String> {
        if !on {
            self.release();
            return Ok(());
        }
        if self.active {
            return Ok(());
        }
        if std::env::var_os("AHK_DRY_RUN_BLOCK_INPUT").is_some() {
            self.active = true;
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            let mut grabbed_any = false;
            if let Ok(path) = device_path()
                && let Ok(file) = open_device(&path)
                && unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 1) } == 0
            {
                self.keyboard = Some(file);
                grabbed_any = true;
            }
            if let Some(path) = mouse_device_path()
                && let Ok(file) = open_device(&path)
                && unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 1) } == 0
            {
                self.mouse = Some(file);
                grabbed_any = true;
            }
            if grabbed_any {
                self.active = true;
                return Ok(());
            }
            Err(
                "BlockInput requires read access to /dev/input/eventN (add user to the `input` group)"
                    .to_string(),
            )
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(NOT_LINUX.to_string())
        }
    }

    pub fn release(&mut self) {
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            if let Some(file) = self.keyboard.take() {
                let _ = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 0) };
            }
            if let Some(file) = self.mouse.take() {
                let _ = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), EVIOCGRAB, 0) };
            }
        }
        self.active = false;
    }
}

impl Drop for LinuxInputBlocker {
    fn drop(&mut self) {
        self.release();
    }
}

impl LinuxInputHook {

    /// Push a synthetic evdev keyboard event (used by tests and diagnostic harnesses).
    #[allow(dead_code)]
    pub fn push_evdev(&mut self, code: u16, is_down: bool) {
        if let Some(ev) = self.translate_key(code, is_down) {
            self.queued.push(ev);
        }
    }

    /// Push a synthetic evdev mouse button event (`BTN_LEFT`, `BTN_RIGHT`, etc.).
    #[allow(dead_code)]
    pub fn push_mouse_button_evdev(&mut self, code: u16, is_down: bool) {
        let mods = self.active_modifiers();
        if let Some(ev) = evdev_mouse_button_to_hook_event(code, is_down, mods) {
            self.queued.push(ev);
        }
    }

    /// Push a synthetic evdev mouse wheel event (`REL_WHEEL` / `REL_HWHEEL`).
    #[allow(dead_code)]
    pub fn push_mouse_wheel_evdev(&mut self, axis: u16, delta: i32) {
        let mods = self.active_modifiers();
        if let Some(ev) = evdev_mouse_wheel_to_hook_event(axis, delta, mods) {
            self.queued.push(ev);
        }
    }

    fn active_modifiers(&self) -> String {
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

    /// Translate a Linux `evdev` keycode (`KEY_*` or `BTN_*`) into an `InputHookEvent`
    /// while updating held modifier state.
    pub fn translate_key(
        &mut self,
        code: u16,
        is_down: bool,
    ) -> Option<ahk::desktop::InputHookEvent> {
        if (BTN_LEFT..=BTN_EXTRA).contains(&code) {
            return evdev_mouse_button_to_hook_event(code, is_down, self.active_modifiers());
        }
        match code {
            LEFTCTRL => self.left_ctrl = is_down,
            RIGHTCTRL => self.right_ctrl = is_down,
            LEFTSHIFT => self.left_shift = is_down,
            RIGHTSHIFT => self.right_shift = is_down,
            LEFTALT => self.left_alt = is_down,
            RIGHTALT => self.right_alt = is_down,
            LEFTMETA => self.left_win = is_down,
            RIGHTMETA => self.right_win = is_down,
            _ => {}
        }
        let shifted = self.left_shift || self.right_shift;
        let mods = self.active_modifiers();
        Some(evdev_code_to_hook_event_with_keymap(
            code,
            is_down,
            shifted,
            mods,
            &self.keymap,
        ))
    }

    pub fn poll(&mut self, timeout_ms: u64) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        if !self.queued.is_empty() {
            return Ok(std::mem::take(&mut self.queued));
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            let mut pfds: Vec<PollFd> = Vec::new();
            let kbd_idx = self.device.as_ref().map(|f| {
                let idx = pfds.len();
                pfds.push(PollFd {
                    fd: f.as_raw_fd(),
                    events: POLLIN,
                    revents: 0,
                });
                idx
            });
            let mouse_idx = self.mouse_device.as_ref().map(|f| {
                let idx = pfds.len();
                pfds.push(PollFd {
                    fd: f.as_raw_fd(),
                    events: POLLIN,
                    revents: 0,
                });
                idx
            });
            if pfds.is_empty() {
                return Ok(Vec::new());
            }
            let ready = unsafe {
                poll(
                    pfds.as_mut_ptr(),
                    pfds.len() as u64,
                    timeout_ms.min(i32::MAX as u64) as i32,
                )
            };
            if ready <= 0 {
                return Ok(Vec::new());
            }
            let mut raw_kbd_keys: Vec<(u16, i32)> = Vec::new();
            let mut raw_mouse_keys: Vec<(u16, bool)> = Vec::new();
            let mut raw_wheels: Vec<(u16, i32)> = Vec::new();
            let mut buf = [0u8; EVENT_SIZE];

            if let Some(idx) = kbd_idx
                && (pfds[idx].revents & (POLLHUP | POLLERR | POLLNVAL)) != 0
                && (pfds[idx].revents & POLLIN) == 0
            {
                self.device = None;
                return Err("the watched keyboard input device disconnected".to_string());
            }
            if let Some(idx) = mouse_idx
                && (pfds[idx].revents & (POLLHUP | POLLERR | POLLNVAL)) != 0
                && (pfds[idx].revents & POLLIN) == 0
            {
                self.mouse_device = None;
                return Err("the watched mouse input device disconnected".to_string());
            }
            if let (Some(idx), Some(file)) = (kbd_idx, self.device.as_mut())
                && pfds[idx].revents & POLLIN != 0 {
                    loop {
                        match file.read(&mut buf) {
                            Ok(EVENT_SIZE) => {
                                let ev: InputEvent = unsafe {
                                    std::ptr::read_unaligned(buf.as_ptr() as *const InputEvent)
                                };
                                if ev.kind == EV_KEY && (ev.value == 0 || ev.value == 1 || ev.value == 2) {
                                    raw_kbd_keys.push((ev.code, ev.value));
                                }
                            }
                            Ok(_) => break,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) if e.raw_os_error() == Some(19) => {
                                self.device = None;
                                return Err("the watched keyboard input device disconnected".to_string());
                            }
                            Err(_) => break,
                        }
                    }
                }
            if let (Some(idx), Some(file)) = (mouse_idx, self.mouse_device.as_mut())
                && pfds[idx].revents & POLLIN != 0 {
                    loop {
                        match file.read(&mut buf) {
                            Ok(EVENT_SIZE) => {
                                let ev: InputEvent = unsafe {
                                    std::ptr::read_unaligned(buf.as_ptr() as *const InputEvent)
                                };
                                if ev.kind == EV_KEY && (ev.value == 0 || ev.value == 1) {
                                    raw_mouse_keys.push((ev.code, ev.value != 0));
                                } else if ev.kind == EV_REL
                                    && (ev.code == REL_WHEEL || ev.code == REL_HWHEEL)
                                    && ev.value != 0
                                {
                                    raw_wheels.push((ev.code, ev.value));
                                }
                            }
                            Ok(_) => break,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) if e.raw_os_error() == Some(19) => {
                                self.mouse_device = None;
                                return Err("the watched mouse input device disconnected".to_string());
                            }
                            Err(_) => break,
                        }
                    }
                }

            let mut events = Vec::new();
            for (code, value) in raw_kbd_keys {
                // While grabbing `/dev/input/eventN`, share every transition with
                // the global hotkey/hotstring watcher so registered hotkeys never
                // starve during active capture.
                let hotkey_suppressed = if self.grabbed {
                    feed_external_key(code, value)
                } else {
                    false
                };
                let (ev, capture_suppressed) = self.process_evdev_transition(code, value);
                if self.grabbed && !capture_suppressed && !hotkey_suppressed
                    && let Some(kb) = self.passthrough.as_mut() {
                        let _ = kb.emit_raw(code, value);
                    }
                if let Some(ev) = ev {
                    events.push(ev);
                }
            }
            for (code, is_down) in raw_mouse_keys {
                if let Some(ev) = self.translate_key(code, is_down) {
                    events.push(ev);
                }
            }
            for (axis, delta) in raw_wheels {
                if let Some(ev) =
                    evdev_mouse_wheel_to_hook_event(axis, delta, self.active_modifiers())
                {
                    events.push(ev);
                }
            }
            Ok(events)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = timeout_ms;
            Ok(Vec::new())
        }
    }
}

/// Map a Linux `evdev` mouse button (`BTN_LEFT`, `BTN_RIGHT`, etc.) into an `InputHookEvent`.
pub fn evdev_mouse_button_to_hook_event(
    code: u16,
    is_down: bool,
    modifiers: String,
) -> Option<ahk::desktop::InputHookEvent> {
    let (vk, name) = match code {
        BTN_LEFT => (0x01, "LButton"),
        BTN_RIGHT => (0x02, "RButton"),
        BTN_MIDDLE => (0x04, "MButton"),
        BTN_SIDE => (0x05, "XButton1"),
        BTN_EXTRA => (0x06, "XButton2"),
        _ => return None,
    };
    Some(ahk::desktop::InputHookEvent {
        vk,
        sc: code,
        key_name: name.to_string(),
        ch: None,
        is_down,
        modifiers,
    })
}

/// Map a Linux `evdev` mouse wheel axis (`REL_WHEEL` / `REL_HWHEEL`) into an `InputHookEvent`.
pub fn evdev_mouse_wheel_to_hook_event(
    axis: u16,
    delta: i32,
    modifiers: String,
) -> Option<ahk::desktop::InputHookEvent> {
    if delta == 0 {
        return None;
    }
    let (vk, name) = match (axis, delta > 0) {
        (REL_WHEEL, true) => (0x9F, "WheelUp"),
        (REL_WHEEL, false) => (0x9E, "WheelDown"),
        (REL_HWHEEL, false) => (0x9C, "WheelLeft"),
        (REL_HWHEEL, true) => (0x9D, "WheelRight"),
        _ => return None,
    };
    Some(ahk::desktop::InputHookEvent {
        vk,
        sc: axis,
        key_name: name.to_string(),
        ch: None,
        is_down: true,
        modifiers,
    })
}

/// Map a Linux `evdev` keycode to an AHK `InputHookEvent` (VK, SC, name, char)
/// using the default US layout.
pub fn evdev_code_to_hook_event(
    code: u16,
    is_down: bool,
    shifted: bool,
    modifiers: String,
) -> ahk::desktop::InputHookEvent {
    evdev_code_to_hook_event_with_keymap(
        code,
        is_down,
        shifted,
        modifiers,
        &crate::keymap::ActiveKeymap::default(),
    )
}

/// Map a Linux `evdev` keycode to an AHK `InputHookEvent` respecting any
/// resolved XKB/built-in `ActiveKeymap`.
pub fn evdev_code_to_hook_event_with_keymap(
    code: u16,
    is_down: bool,
    shifted: bool,
    modifiers: String,
    keymap: &crate::keymap::ActiveKeymap,
) -> ahk::desktop::InputHookEvent {
    let mut ev = evdev_code_to_us_base(code, is_down, shifted, modifiers);
    if let Some(mapped) = keymap.key_to_char(code, shifted) {
        if is_down {
            ev.ch = Some(mapped);
        }
        // Preserve canonical named keys (Space, Tab, Enter, F1..F12, arrows),
        // while updating single-char key names for non-US layouts (e.g. 'ç', 'ñ', 'z'/'y').
        if ev.key_name.chars().count() == 1 || ev.key_name.starts_with("sc") {
            let unshifted = keymap.key_to_char(code, false).unwrap_or(mapped);
            ev.key_name = unshifted.to_string();
        }
    }
    ev
}

fn evdev_code_to_us_base(
    code: u16,
    is_down: bool,
    shifted: bool,
    modifiers: String,
) -> ahk::desktop::InputHookEvent {
    let (vk, key_name, unshifted_ch, shifted_ch): (u16, &str, Option<char>, Option<char>) =
        match code {
            1 => (0x1B, "Escape", None, None),
            2 => (0x31, "1", Some('1'), Some('!')),
            3 => (0x32, "2", Some('2'), Some('@')),
            4 => (0x33, "3", Some('3'), Some('#')),
            5 => (0x34, "4", Some('4'), Some('$')),
            6 => (0x35, "5", Some('5'), Some('%')),
            7 => (0x36, "6", Some('6'), Some('^')),
            8 => (0x37, "7", Some('7'), Some('&')),
            9 => (0x38, "8", Some('8'), Some('*')),
            10 => (0x39, "9", Some('9'), Some('(')),
            11 => (0x30, "0", Some('0'), Some(')')),
            12 => (0xBD, "-", Some('-'), Some('_')),
            13 => (0xBB, "=", Some('='), Some('+')),
            14 => (0x08, "BackSpace", None, None),
            15 => (0x09, "Tab", Some('\t'), Some('\t')),
            16 => (0x51, "q", Some('q'), Some('Q')),
            17 => (0x57, "w", Some('w'), Some('W')),
            18 => (0x45, "e", Some('e'), Some('E')),
            19 => (0x52, "r", Some('r'), Some('R')),
            20 => (0x54, "t", Some('t'), Some('T')),
            21 => (0x59, "y", Some('y'), Some('Y')),
            22 => (0x55, "u", Some('u'), Some('U')),
            23 => (0x49, "i", Some('i'), Some('I')),
            24 => (0x4F, "o", Some('o'), Some('O')),
            25 => (0x50, "p", Some('p'), Some('P')),
            26 => (0xDB, "[", Some('['), Some('{')),
            27 => (0xDD, "]", Some(']'), Some('}')),
            28 => (0x0D, "Enter", None, None),
            29 => (0xA2, "LControl", None, None),
            30 => (0x41, "a", Some('a'), Some('A')),
            31 => (0x53, "s", Some('s'), Some('S')),
            32 => (0x44, "d", Some('d'), Some('D')),
            33 => (0x46, "f", Some('f'), Some('F')),
            34 => (0x47, "g", Some('g'), Some('G')),
            35 => (0x48, "h", Some('h'), Some('H')),
            36 => (0x4A, "j", Some('j'), Some('J')),
            37 => (0x4B, "k", Some('k'), Some('K')),
            38 => (0x4C, "l", Some('l'), Some('L')),
            39 => (0xBA, ";", Some(';'), Some(':')),
            40 => (0xDE, "'", Some('\''), Some('"')),
            41 => (0xC0, "`", Some('`'), Some('~')),
            42 => (0xA0, "LShift", None, None),
            43 => (0xDC, "\\", Some('\\'), Some('|')),
            44 => (0x5A, "z", Some('z'), Some('Z')),
            45 => (0x58, "x", Some('x'), Some('X')),
            46 => (0x43, "c", Some('c'), Some('C')),
            47 => (0x56, "v", Some('v'), Some('V')),
            48 => (0x42, "b", Some('b'), Some('B')),
            49 => (0x4E, "n", Some('n'), Some('N')),
            50 => (0x4D, "m", Some('m'), Some('M')),
            51 => (0xBC, ",", Some(','), Some('<')),
            52 => (0xBE, ".", Some('.'), Some('>')),
            53 => (0xBF, "/", Some('/'), Some('?')),
            54 => (0xA1, "RShift", None, None),
            56 => (0xA4, "LAlt", None, None),
            57 => (0x20, "Space", Some(' '), Some(' ')),
            58 => (0x14, "CapsLock", None, None),
            59 => (0x70, "F1", None, None),
            60 => (0x71, "F2", None, None),
            61 => (0x72, "F3", None, None),
            62 => (0x73, "F4", None, None),
            63 => (0x74, "F5", None, None),
            64 => (0x75, "F6", None, None),
            65 => (0x76, "F7", None, None),
            66 => (0x77, "F8", None, None),
            67 => (0x78, "F9", None, None),
            68 => (0x79, "F10", None, None),
            87 => (0x7A, "F11", None, None),
            88 => (0x7B, "F12", None, None),
            97 => (0xA3, "RControl", None, None),
            100 => (0xA5, "RAlt", None, None),
            102 => (0x24, "Home", None, None),
            103 => (0x26, "Up", None, None),
            104 => (0x21, "PgUp", None, None),
            105 => (0x25, "Left", None, None),
            106 => (0x27, "Right", None, None),
            107 => (0x23, "End", None, None),
            108 => (0x28, "Down", None, None),
            109 => (0x22, "PgDn", None, None),
            110 => (0x2D, "Insert", None, None),
            111 => (0x2E, "Delete", None, None),
            125 => (0x5B, "LWin", None, None),
            126 => (0x5C, "RWin", None, None),
            _ => (0, "", None, None),
        };
    let name = if key_name.is_empty() {
        format!("sc{code:03X}")
    } else {
        key_name.to_string()
    };
    let ch = if is_down {
        if shifted { shifted_ch } else { unshifted_ch }
    } else {
        None
    };
    ahk::desktop::InputHookEvent {
        vk,
        sc: code,
        key_name: name,
        ch,
        is_down,
        modifiers,
    }
}

/// The keyboard of the machine, for the tests that grab it.
///
/// `EVIOCGRAB` is exclusive: two tests that grab the keyboard at the same
/// time race for the device, and the one that comes second is refused with
/// "Device or resource busy". The tests that grab it are the ones under
/// `tests` here that make a `LinuxInputHook` with a capture, and the lab
/// tests whose script starts an `InputHook`: the rules of an `InputHook`
/// that hides the text make the desktop grab the keyboard as well.
/// Measured on the CachyOS box on 2026-12-04: they failed in the run of the
/// whole crate and passed alone. They take the lock in turn.
#[cfg(test)]
static THE_KEYBOARD: Mutex<()> = Mutex::new(());

/// Take the keyboard of the machine, for a test that grabs it.
#[cfg(test)]
pub(crate) fn the_keyboard_is_taken() -> MutexGuard<'static, ()> {
    THE_KEYBOARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The devices of the box, measured.
    const DEVICES: &str = "\
I: Bus=0011 Vendor=0001 Product=0001 Version=ab41
N: Name=\"AT Translated Set 2 keyboard\"
P: Phys=isa0060/serio0
S: Sysfs=/devices/platform/i8042/serio0/input/input1
U: uniq=
H: Handlers=sysrq kbd mouse0 event1
B: PROP=0

I: Bus=0019 Vendor=0000 Product=0001 Version=0000
N: Name=\"libvirtualhid Keyboard\"
P: Phys=
S: Sysfs=/devices/virtual/input/input21
U: uniq=
H: Handlers=sysrq kbd event21
B: PROP=0

I: Bus=0019 Vendor=0000 Product=0006 Version=0000
N: Name=\"yubikey YubiKey OTP+FIDO+CCID\"
P: Phys=usb-0000:00:14.0-2/input0
S: Sysfs=/devices/pci0000:00/0000:00:14.0/usb1/1-2/input/input22
U: uniq=
H: Handlers=sysrq kbd event22
B: PROP=0
";

    /// The keyboard of the machine is the one that is not virtual.
    #[test]
    fn the_physical_keyboard_is_the_one_that_is_watched() {
        assert_eq!(device_in(DEVICES), Some("event1".to_string()));
    }

    /// A device that is not a keyboard is not the one.
    #[test]
    fn a_device_that_is_not_a_keyboard_is_not_watched() {
        let devices = DEVICES.replace("AT Translated Set 2 keyboard", "Some Mouse");
        assert_eq!(device_in(&devices), None);
    }

    /// The virtual keyboards are skipped: one of them is the device that
    /// the box makes, and a hotkey that fires on it fires on what the
    /// script types.
    #[test]
    fn the_virtual_keyboards_are_skipped() {
        let devices = DEVICES.replace(
            "N: Name=\"AT Translated Set 2 keyboard\"\nP: Phys=isa0060/serio0\nS: Sysfs=/devices/platform/i8042/serio0/input/input1",
            "N: Name=\"Virtual Keyboard\"\nP: Phys=\nS: Sysfs=/devices/virtual/input/input21",
        );
        assert_eq!(device_in(&devices), None);
    }

    /// A hotkey fires when the key it names goes down with its modifiers.
    #[test]
    fn a_hotkey_fires_when_the_key_goes_down() {
        let mut watcher = Watcher::bare();
        watcher.hotkeys.push(Entry {
            name: "^a".to_string(),
            spec: ahk::hotkeys::parse("^a", true).unwrap(),
        });
        watcher.handle(&event(LEFTCTRL, 1));
        watcher.handle(&event(30, 1));
        assert_eq!(watcher.fired, Some("^a".to_string()));
    }

    /// A hotkey that names a modifier does not fire without it.
    #[test]
    fn a_hotkey_without_its_modifier_does_not_fire() {
        let mut watcher = Watcher::bare();
        watcher.hotkeys.push(Entry {
            name: "^a".to_string(),
            spec: ahk::hotkeys::parse("^a", true).unwrap(),
        });
        watcher.handle(&event(30, 1));
        assert_eq!(watcher.fired, None);
    }

    /// A hotkey with the `*` prefix fires with the modifiers that are
    /// down.
    #[test]
    fn a_hotkey_with_the_star_prefix_fires_with_more_modifiers() {
        let mut watcher = Watcher::bare();
        watcher.hotkeys.push(Entry {
            name: "*a".to_string(),
            spec: ahk::hotkeys::parse("*a", true).unwrap(),
        });
        watcher.handle(&event(LEFTCTRL, 1));
        watcher.handle(&event(30, 1));
        assert_eq!(watcher.fired, Some("*a".to_string()));
    }

    /// The ` Up` variant of a hotkey fires when the key comes up.
    #[test]
    fn the_up_variant_fires_when_the_key_comes_up() {
        let mut watcher = Watcher::bare();
        watcher.hotkeys.push(Entry {
            name: "a Up".to_string(),
            spec: ahk::hotkeys::parse("a Up", true).unwrap(),
        });
        watcher.handle(&event(30, 1));
        assert_eq!(watcher.fired, None);
        watcher.handle(&event(30, 0));
        assert_eq!(watcher.fired, Some("a Up".to_string()));
    }

    /// A hotstring fires when its text is typed and the ending character
    /// comes after it -- and not before.
    ///
    /// Measured on the binary of v2.0.33 (`scripts/hook-probes/hs-end.ahk`):
    /// the `::btw::` fires on the space after the `btw`, and a letter after
    /// the `btw` fires nothing. The text of the run is the abbreviation and
    /// the ending character.
    #[test]
    fn a_hotstring_fires_when_the_text_is_typed() {
        let mut watcher = Watcher::bare();
        watcher
            .hotstrings
            .push(Hotstring::from_name(":btw:").unwrap());
        for code in [48, 20, 17] {
            watcher.handle(&event(code, 1));
            watcher.handle(&event(code, 0));
        }
        assert_eq!(watcher.fired, None);
        watcher.handle(&event(57, 1));
        watcher.handle(&event(57, 0));
        assert_eq!(watcher.fired, Some("btw ".to_string()));
    }

    /// A hotstring with the option `*` fires when its text is typed, with
    /// no ending character (`:*:afk:` on the binary of v2.0.33, the same
    /// probe).
    #[test]
    fn a_hotstring_with_the_asterisk_fires_with_no_ending_character() {
        let mut watcher = Watcher::bare();
        watcher
            .hotstrings
            .push(Hotstring::from_name(":*:afk:").unwrap());
        for code in [30, 33, 37] {
            watcher.handle(&event(code, 1));
            watcher.handle(&event(code, 0));
        }
        assert_eq!(watcher.fired, Some("afk".to_string()));
        assert!(watcher.typed.is_empty());
    }

    /// The text of a hotstring is eaten, and the text that follows it is
    /// the text of the next one.
    #[test]
    fn the_text_of_a_hotstring_is_eaten() {
        let mut watcher = Watcher::bare();
        watcher
            .hotstrings
            .push(Hotstring::from_name(":btw:").unwrap());
        for code in [48, 20, 17] {
            watcher.handle(&event(code, 1));
            watcher.handle(&event(code, 0));
        }
        watcher.handle(&event(57, 1));
        watcher.handle(&event(57, 0));
        assert_eq!(watcher.fired, Some("btw ".to_string()));
        assert!(watcher.typed.is_empty());
        watcher.handle(&event(48, 1));
        watcher.handle(&event(48, 0));
        assert_eq!(watcher.typed, "b".to_string());
    }

    /// An event of the kernel, for the cases.
    fn event(code: u16, value: i32) -> InputEvent {
        InputEvent {
            time: Timeval {
                seconds: 0,
                microseconds: 0,
            },
            kind: EV_KEY,
            code,
            value,
        }
    }

    #[test]
    fn linux_input_hook_translates_evdev_keys_and_modifiers() {
        let _held = the_keyboard_is_taken();
        let mut hook = LinuxInputHook::new();
        assert_eq!(hook.installed(), (false, false));

        hook.push_evdev(LEFTSHIFT, true);
        hook.push_evdev(30, true); // 'a' while LShift held -> 'A', "<+"
        hook.push_evdev(30, false); // key up -> ch == None
        hook.push_evdev(LEFTSHIFT, false);
        hook.push_evdev(28, true); // Enter

        let events = hook.poll(0).expect("poll");
        assert_eq!(events.len(), 5);
        assert_eq!(events[0].key_name, "LShift");
        assert!(events[0].is_down);
        assert_eq!(events[1].vk, 0x41);
        assert_eq!(events[1].key_name, "a");
        assert_eq!(events[1].ch, Some('A'));
        assert_eq!(events[1].modifiers, "<+");
        assert!(!events[2].is_down);
        assert_eq!(events[2].ch, None);
        assert_eq!(events[4].key_name, "Enter");
        assert_eq!(events[4].vk, 0x0D);
        assert_eq!(events[4].modifiers, "");
    }

    #[test]
    fn linux_input_hook_supports_all_layouts_and_mouse_evdev_events() {
        let _held = the_keyboard_is_taken();
        let mut hook = LinuxInputHook::new();
        hook.set_keymap(crate::keymap::ActiveKeymap::for_spec("br", ""));
        hook.push_evdev(39, true); // 'ç' on ABNT2
        hook.push_evdev(LEFTSHIFT, true);
        hook.push_evdev(39, true); // 'Ç'
        hook.push_evdev(89, true); // '?'
        hook.push_evdev(LEFTSHIFT, false);
        hook.push_mouse_button_evdev(BTN_LEFT, true);
        hook.push_mouse_wheel_evdev(REL_WHEEL, 1);
        hook.push_mouse_wheel_evdev(REL_WHEEL, -1);
        hook.push_mouse_wheel_evdev(REL_HWHEEL, 1);

        let events = hook.poll(0).expect("poll");
        assert_eq!(events[0].ch, Some('ç'));
        assert_eq!(events[2].ch, Some('Ç'));
        assert_eq!(events[3].ch, Some('?'));
        assert_eq!(events[5].key_name, "LButton");
        assert_eq!(events[5].vk, 0x01);
        assert_eq!(events[6].key_name, "WheelUp");
        assert_eq!(events[7].key_name, "WheelDown");
        assert_eq!(events[8].key_name, "WheelRight");

        // German QWERTZ + French AZERTY in LinuxInputHook
        hook.set_keymap(crate::keymap::ActiveKeymap::for_spec("de", ""));
        hook.push_evdev(21, true); // 'z' on QWERTZ
        hook.push_evdev(44, true); // 'y' on QWERTZ
        let de_events = hook.poll(0).expect("de poll");
        assert_eq!(de_events[0].ch, Some('z'));
        assert_eq!(de_events[1].ch, Some('y'));

        hook.set_keymap(crate::keymap::ActiveKeymap::for_spec("fr", ""));
        hook.push_evdev(16, true); // 'a' on AZERTY
        hook.push_evdev(39, true); // 'm' on AZERTY
        let fr_events = hook.poll(0).expect("fr poll");
        assert_eq!(fr_events[0].ch, Some('a'));
        assert_eq!(fr_events[1].ch, Some('m'));

        assert_eq!(mouse_device_in(DEVICES), Some("event1".to_string()));
    }

    #[test]
    fn watcher_hotstrings_support_case_sensitive_word_boundary_backspace_and_layouts() {
        // 1. `:C:BTW:` rejects lowercase "btw" and matches uppercase "BTW"
        let mut w = Watcher::bare();
        w.hotstrings.push(Hotstring::from_name(":C:BTW:").unwrap());
        for code in [48, 20, 17] {
            w.handle(&event(code, 1));
            w.handle(&event(code, 0));
        }
        assert_eq!(w.fired, None);
        w.typed.clear();
        w.handle(&event(LEFTSHIFT, 1));
        for code in [48, 20, 17] {
            w.handle(&event(code, 1));
            w.handle(&event(code, 0));
        }
        w.handle(&event(LEFTSHIFT, 0));
        assert_eq!(w.fired, None);
        w.handle(&event(57, 1));
        w.handle(&event(57, 0));
        assert_eq!(w.fired, Some("BTW ".to_string()));

        // 2. Word-boundary vs `:?:` inside-word + BackSpace undo
        let mut w2 = Watcher::bare();
        w2.hotstrings.push(Hotstring::from_name(":btw:").unwrap());
        for code in [45, 48, 20, 17] {
            // "xbtw" should NOT fire without `?`
            w2.handle(&event(code, 1));
            w2.handle(&event(code, 0));
        }
        assert_eq!(w2.fired, None);
        w2.typed.clear();
        // "bx<BS>tw" -> "btw" fires!
        for code in [48, 45, 14, 20, 17] {
            w2.handle(&event(code, 1));
            w2.handle(&event(code, 0));
        }
        assert_eq!(w2.fired, None);
        w2.handle(&event(57, 1));
        w2.handle(&event(57, 0));
        assert_eq!(w2.fired, Some("btw ".to_string()));

        // 3. `:?:btw:` fires inside a word ("xbtw")
        let mut w3 = Watcher::bare();
        w3.hotstrings.push(Hotstring::from_name(":?:btw:").unwrap());
        for code in [45, 48, 20, 17] {
            w3.handle(&event(code, 1));
            w3.handle(&event(code, 0));
        }
        assert_eq!(w3.fired, None);
        w3.handle(&event(57, 1));
        w3.handle(&event(57, 0));
        assert_eq!(w3.fired, Some("btw ".to_string()));

        // 4. Non-US layouts: ABNT2 ('aça') & French AZERTY ('am')
        let mut w4 = Watcher::bare();
        w4.keymap = crate::keymap::ActiveKeymap::for_spec("br", "");
        w4.hotstrings.push(Hotstring::from_name(":aça:").unwrap());
        for code in [30, 39, 30] {
            w4.handle(&event(code, 1));
            w4.handle(&event(code, 0));
        }
        assert_eq!(w4.fired, None);
        w4.handle(&event(57, 1));
        w4.handle(&event(57, 0));
        assert_eq!(w4.fired, Some("aça ".to_string()));

        let mut w5 = Watcher::bare();
        w5.keymap = crate::keymap::ActiveKeymap::for_spec("fr", "");
        w5.hotstrings.push(Hotstring::from_name(":am:").unwrap());
        for code in [16, 39] {
            // On French AZERTY: key 16 = 'a', key 39 = 'm'
            w5.handle(&event(code, 1));
            w5.handle(&event(code, 0));
        }
        assert_eq!(w5.fired, None);
        w5.handle(&event(57, 1));
        w5.handle(&event(57, 0));
        assert_eq!(w5.fired, Some("am ".to_string()));

        // 5. Ctrl shortcuts must NOT type into hotstrings, and arrow keys reset buffer
        let mut w6 = Watcher::bare();
        w6.hotstrings.push(Hotstring::from_name(":btw:").unwrap());
        w6.handle(&event(LEFTCTRL, 1));
        for code in [48, 20, 17] {
            w6.handle(&event(code, 1));
            w6.handle(&event(code, 0));
        }
        w6.handle(&event(LEFTCTRL, 0));
        assert_eq!(w6.fired, None);
        assert!(w6.typed.is_empty());
        w6.handle(&event(48, 1)); // 'b'
        w6.handle(&event(105, 1)); // Left arrow resets buffer
        assert!(w6.typed.is_empty());
    }

    #[test]
    fn watcher_handles_right_modifiers_and_custom_combinations() {
        // Right Ctrl must satisfy generic `^a`
        let mut w = Watcher::bare();
        w.hotkeys.push(Entry {
            name: "^a".to_string(),
            spec: ahk::hotkeys::parse("^a", true).unwrap(),
        });
        w.handle(&event(RIGHTCTRL, 1));
        w.handle(&event(30, 1));
        assert_eq!(w.fired, Some("^a".to_string()));

        // Custom two-key combination `a & b`
        let mut w2 = Watcher::bare();
        w2.hotkeys.push(Entry {
            name: "a & b".to_string(),
            spec: ahk::hotkeys::parse("a & b", true).unwrap(),
        });
        w2.handle(&event(48, 1)); // 'b' alone does not fire
        assert_eq!(w2.fired, None);
        w2.handle(&event(48, 0));
        w2.handle(&event(30, 1)); // hold 'a'
        w2.handle(&event(48, 1)); // press 'b' -> fires `a & b`
        assert_eq!(w2.fired, Some("a & b".to_string()));
    }

    #[test]
    fn hook_hotkey_matcher_covers_windows_and_macos_keyboard_hook_keybindings() {
        assert!(!HookHotkeyMatcher::needs_keyboard_hook("^a"));
        assert!(!HookHotkeyMatcher::needs_keyboard_hook(":btw:"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("^a up"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("*F1"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("~^c"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("$a"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("CapsLock & j"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook(">^a"));
        assert!(HookHotkeyMatcher::needs_keyboard_hook("<^a"));

        let mut m = HookHotkeyMatcher::new();
        m.register("*F1").unwrap();
        m.register("~^c").unwrap();
        m.register("$a").unwrap();
        m.register("^z up").unwrap();
        m.register("CapsLock & j").unwrap();
        m.register(">^k").unwrap();

        // `*F1` fires even with Shift+Ctrl held and suppresses the key (no `~`)
        assert_eq!(m.feed_key("LShift", true), (vec![], false));
        assert_eq!(m.feed_key("LControl", true), (vec![], false));
        assert_eq!(m.feed_key("F1", true), (vec!["*F1".to_string()], true));
        assert_eq!(m.feed_key("F1", false), (vec![], false));
        assert_eq!(m.feed_key("LShift", false), (vec![], false));

        // `~^c` fires and does NOT suppress (`tilde` passthrough)
        assert_eq!(m.feed_key("c", true), (vec!["~^c".to_string()], false));
        assert_eq!(m.feed_key("c", false), (vec![], false));

        // `^z up` fires only on key-up and suppresses
        assert_eq!(m.feed_key("z", true), (vec![], false));
        assert_eq!(m.feed_key("z", false), (vec!["^z up".to_string()], true));
        assert_eq!(m.feed_key("LControl", false), (vec![], false));

        // `$a` fires with no extra modifiers and suppresses
        assert_eq!(m.feed_key("a", true), (vec!["$a".to_string()], true));
        assert_eq!(m.feed_key("a", false), (vec![], false));

        // `CapsLock & j` custom two-key combo
        assert_eq!(m.feed_key("j", true), (vec![], false));
        assert_eq!(m.feed_key("j", false), (vec![], false));
        assert_eq!(m.feed_key("CapsLock", true), (vec![], false));
        assert_eq!(
            m.feed_key("j", true),
            (vec!["CapsLock & j".to_string()], true)
        );
        assert_eq!(m.feed_key("j", false), (vec![], false));
        assert_eq!(m.feed_key("CapsLock", false), (vec![], false));

        // `>^k` matches ONLY RControl, NOT LControl
        assert_eq!(m.feed_key("LControl", true), (vec![], false));
        assert_eq!(m.feed_key("k", true), (vec![], false));
        assert_eq!(m.feed_key("k", false), (vec![], false));
        assert_eq!(m.feed_key("LControl", false), (vec![], false));
        assert_eq!(m.feed_key("RControl", true), (vec![], false));
        assert_eq!(m.feed_key("k", true), (vec![">^k".to_string()], true));
    }

    #[test]
    fn linux_input_hook_selective_capture_rules_and_key_up_consistency() {
        let _held = the_keyboard_is_taken();
        let mut hook = LinuxInputHook::new();
        assert!(!hook.capture_rules().needs_grab());

        // VisibleText=false, VisibleNonText=true: suppress printable text, pass non-text.
        hook.set_capture(false, true, "").unwrap();
        assert!(hook.capture_rules().needs_grab());

        // 'a' (evdev 30): suppressed on down, repeat, and up.
        let (ev, suppress) = hook.process_evdev_transition(30, 1);
        assert_eq!(ev.as_ref().and_then(|e| e.ch), Some('a'));
        assert!(suppress, "printable 'a' must be suppressed when VisibleText=false");
        let (_, suppress_rep) = hook.process_evdev_transition(30, 2);
        assert!(suppress_rep, "repeat must match KEY_DOWN suppression");
        // Flip rules to visible BEFORE key-up: key-up must still match KEY_DOWN to avoid stuck keys!
        hook.capture.update(true, true, "");
        let (_, suppress_up) = hook.process_evdev_transition(30, 0);
        assert!(
            suppress_up,
            "KEY_UP must retain KEY_DOWN suppression decision even after rules change"
        );

        // Now with VisibleText=false, VisibleNonText=true again: F1 (evdev 59) is NOT suppressed.
        hook.capture.update(false, true, "");
        let (ev_f1, sup_f1) = hook.process_evdev_transition(59, 1);
        assert_eq!(ev_f1.unwrap().key_name, "F1");
        assert!(!sup_f1, "non-text F1 must pass when VisibleNonText=true");
        let (_, sup_f1_up) = hook.process_evdev_transition(59, 0);
        assert!(!sup_f1_up);

        // VisibleText=true, VisibleNonText=false: F1 suppressed, 'a' passes, LControl modifier passes.
        hook.capture.update(true, false, "");
        assert!(hook.process_evdev_transition(59, 1).1);
        assert!(hook.process_evdev_transition(59, 0).1);
        assert!(!hook.process_evdev_transition(30, 1).1);
        assert!(!hook.process_evdev_transition(30, 0).1);
        assert!(
            !hook.process_evdev_transition(LEFTCTRL, 1).1,
            "modifier key must not be implicitly swallowed by VisibleNonText=false"
        );
        assert!(!hook.process_evdev_transition(LEFTCTRL, 0).1);

        // Explicit KeyOpt("S") suppression by key name, VK, and SC.
        hook.capture.update(true, true, "{F1} {vk41} {sc010}");
        assert!(hook.process_evdev_transition(59, 1).1); // F1 by name
        assert!(hook.process_evdev_transition(59, 0).1);
        assert!(hook.process_evdev_transition(30, 1).1); // 'a' by vk41
        assert!(hook.process_evdev_transition(30, 0).1);
        assert!(hook.process_evdev_transition(16, 1).1); // 'q' by sc010
        assert!(hook.process_evdev_transition(16, 0).1);
        assert!(!hook.process_evdev_transition(48, 1).1); // 'b' not listed
        assert!(!hook.process_evdev_transition(48, 0).1);
    }

    #[test]
    fn watcher_distinguishes_left_and_right_modifiers_and_queues_bursts() {
        let mut w = Watcher::bare();
        w.hotkeys.push(Entry {
            name: "<^a".to_string(),
            spec: ahk::hotkeys::parse("<^a", true).unwrap(),
        });
        w.hotkeys.push(Entry {
            name: "~^b".to_string(),
            spec: ahk::hotkeys::parse("~^b", true).unwrap(),
        });

        // Right Ctrl + 'a' must NOT fire `<^a`!
        w.handle(&event(RIGHTCTRL, 1));
        assert!(!w.handle(&event(30, 1)));
        assert_eq!(w.take_fired(), None);
        w.handle(&event(30, 0));
        w.handle(&event(RIGHTCTRL, 0));

        // Left Ctrl + 'a' fires `<^a` (non-tilde -> suppressed=true),
        // followed immediately by Left Ctrl + 'b' firing `~^b` (tilde -> suppressed=false),
        // and BOTH are preserved in FIFO order!
        w.handle(&event(LEFTCTRL, 1));
        assert!(w.handle(&event(30, 1)));
        assert!(!w.handle(&event(48, 1)));
        w.handle(&event(30, 0));
        w.handle(&event(48, 0));
        w.handle(&event(LEFTCTRL, 0));

        assert_eq!(w.take_fired(), Some("<^a".to_string()));
        assert_eq!(w.take_fired(), Some("~^b".to_string()));
        assert_eq!(w.take_fired(), None);
    }

    #[test]
    fn hook_matcher_routes_and_fires_mouse_and_wheel_hotkeys() {
        for spelling in [
            "WheelUp",
            "^WheelDown",
            "+^WheelUp",
            "#WheelDown",
            "F1 & WheelUp",
            "MButton",
            "RButton",
        ] {
            assert!(
                HookHotkeyMatcher::needs_mouse_hook(spelling),
                "{spelling} should require mouse hook"
            );
            assert!(
                HookHotkeyMatcher::needs_keyboard_hook(spelling),
                "{spelling} should route through hook"
            );
        }
        assert!(!HookHotkeyMatcher::needs_mouse_hook("^a"));

        let mut matcher = HookHotkeyMatcher::new();
        matcher.register("WheelUp").unwrap();
        matcher.register("^WheelUp").unwrap();

        // Plain WheelUp fires twice consecutively without needing a WheelUp key-up event.
        assert_eq!(matcher.feed_key("WheelUp", true), (vec!["WheelUp".to_string()], true));
        assert_eq!(matcher.feed_key("WheelUp", true), (vec!["WheelUp".to_string()], true));

        // With LCtrl held down, ^WheelUp matches repeatedly.
        matcher.feed_key("LControl", true);
        assert_eq!(matcher.feed_key("WheelUp", true), (vec!["^WheelUp".to_string()], true));
        assert_eq!(matcher.feed_key("WheelUp", true), (vec!["^WheelUp".to_string()], true));
        matcher.feed_key("LControl", false);
    }

    #[test]
    fn hook_matcher_hotif_vk_and_suppressed_orphan_up() {
        let mut matcher = HookHotkeyMatcher::new();
        matcher.register("RButton").unwrap();
        matcher.register("^vkC0").unwrap();
        matcher.register_with_hotif("F1", true).unwrap();

        // Down-only RButton suppresses both DOWN and its matching UP via `feed_key_candidates`.
        let (rb_cands, rb_orphan) = matcher.feed_key_candidates("RButton", 0x02, true);
        assert_eq!(rb_cands, vec![("RButton".to_string(), false, false)]);
        assert!(!rb_orphan);
        matcher.mark_suppressed_down("RButton");
        assert_eq!(
            matcher.feed_key_candidates("RButton", 0x02, false),
            (Vec::new(), true)
        );

        // Ctrl + VK 0xC0 matches even when the hook names the event by scan code ("sc029").
        let (c0_ctrl, _) = matcher.feed_key_candidates("LControl", 0xA2, true);
        assert!(c0_ctrl.is_empty());
        let (cands, orphan) = matcher.feed_key_candidates("sc029", 0xC0, true);
        assert!(!orphan);
        assert_eq!(cands, vec![("^vkC0".to_string(), false, false)]);
        let _ = matcher.feed_key_candidates("LControl", 0xA2, false);

        // #HotIf candidate flags `has_hotif == true` for synchronous evaluation.
        let (f1_cands, _) = matcher.feed_key_candidates("F1", 0x70, true);
        assert_eq!(f1_cands, vec![("F1".to_string(), true, false)]);
    }
}
