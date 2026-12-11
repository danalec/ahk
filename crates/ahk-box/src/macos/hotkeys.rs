//! The hotkeys, hotstrings, and `InputHook` of a Mac.
//!
//! - **Hotkeys** use Carbon `RegisterEventHotKey` on a dedicated event loop
//!   thread so key combinations work without grabbing every keystroke.
//! - **Hotstrings** (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, etc.) use a
//!   CoreGraphics `CGEventTap` (`kCGEventTapOptionListenOnly`) that reads the
//!   active macOS layout's Unicode text via `CGEventKeyboardGetUnicodeString`
//!   and feeds [`crate::hotkeys::HotstringMatcher`], waking the exact same
//!   queue and condvar as Carbon hotkeys.
//! - **`InputHook`** uses [`MacInputHook`], backed by `CGEventTap`
//!   (`kCGEventTapOptionDefault`) for live keyboard/mouse events and per-key
//!   suppression (`VisibleText`, `VisibleNonText`, `KeyOpt("S")`).
//!
//! All pure-Rust parsing, matching, keycode translation, and suppression rules
//! compile and are unit-tested on every host (`#[cfg(any(target_os = "macos", test))]`).

#[cfg(any(target_os = "macos", test))]
use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::collections::BTreeMap;
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
#[cfg(target_os = "macos")]
use std::sync::{Arc, Condvar};
#[cfg(target_os = "macos")]
use std::thread::JoinHandle;

use super::keys::{self, TheModifier};

// -- the parts that call no framework ----------------------------------------------

/// The four characters that mark a hotkey as ours: `ahk\0`.
#[cfg(target_os = "macos")]
const SIGNATURE: [u8; 4] = *b"ahk\0";

/// macOS virtual keycodes used by the hotstring & `InputHook` translators.
#[cfg(any(target_os = "macos", test))]
pub const MAC_KEY_BACKSPACE: u16 = 0x33;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_ESCAPE: u16 = 0x35;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_HOME: u16 = 0x73;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_PAGE_UP: u16 = 0x74;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_END: u16 = 0x77;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_PAGE_DOWN: u16 = 0x79;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_LEFT: u16 = 0x7B;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_RIGHT: u16 = 0x7C;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_DOWN: u16 = 0x7D;
#[cfg(any(target_os = "macos", test))]
const MAC_KEY_UP: u16 = 0x7E;

#[cfg(any(target_os = "macos", test))]
const CG_FLAG_SHIFT: u64 = 0x0002_0000;
#[cfg(any(target_os = "macos", test))]
const CG_FLAG_CONTROL: u64 = 0x0004_0000;
#[cfg(any(target_os = "macos", test))]
const CG_FLAG_OPTION: u64 = 0x0008_0000;
#[cfg(any(target_os = "macos", test))]
const CG_FLAG_COMMAND: u64 = 0x0010_0000;

/// Feed one macOS key transition into a [`crate::hotkeys::HookHotkeyMatcher`]
/// (accounting for macOS Command/Control swap when enabled) and return
/// `(fired_hotkey_names, should_suppress)`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_feed_key_to_hook_hotkeys(
    matcher: &mut crate::hotkeys::HookHotkeyMatcher,
    keycode: u16,
    is_down: bool,
    swapped: bool,
) -> (Vec<String>, bool) {
    let (_, raw_name) = mac_keycode_to_ahk_key(keycode);
    let key_name = if swapped {
        match raw_name.as_str() {
            "LControl" => "LWin",
            "RControl" => "RWin",
            "LWin" => "LControl",
            "RWin" => "RControl",
            other => other,
        }
    } else {
        raw_name.as_str()
    };
    matcher.feed_key(key_name, is_down)
}

/// Determine whether a macOS modifier keycode is pressed given `CGEventFlags`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_modifier_keycode_is_down(keycode: u16, flags: u64) -> Option<bool> {
    match keycode {
        0x38 | 0x3C => Some((flags & CG_FLAG_SHIFT) != 0),
        0x3B | 0x3E => Some((flags & CG_FLAG_CONTROL) != 0),
        0x3A | 0x3D => Some((flags & CG_FLAG_OPTION) != 0),
        0x37 | 0x36 => Some((flags & CG_FLAG_COMMAND) != 0),
        _ => None,
    }
}

/// Feed one macOS key-down event (keycode, `CGEventFlags`, Unicode string from
/// `CGEventKeyboardGetUnicodeString`) into a [`crate::hotkeys::HotstringMatcher`]
/// and return any hotstring trigger texts that fired.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_feed_key_to_hotstrings(
    matcher: &mut crate::hotkeys::HotstringMatcher,
    keycode: u16,
    flags: u64,
    unicode: &str,
) -> Vec<String> {
    // Shortcut chords with Command or Control do not type text into hotstrings.
    if (flags & (CG_FLAG_COMMAND | CG_FLAG_CONTROL)) != 0 {
        return Vec::new();
    }
    if keycode == MAC_KEY_BACKSPACE {
        matcher.feed_backspace();
        return Vec::new();
    }
    if matches!(
        keycode,
        MAC_KEY_ESCAPE
            | MAC_KEY_HOME
            | MAC_KEY_PAGE_UP
            | MAC_KEY_END
            | MAC_KEY_PAGE_DOWN
            | MAC_KEY_LEFT
            | MAC_KEY_RIGHT
            | MAC_KEY_DOWN
            | MAC_KEY_UP
    ) {
        matcher.reset_buffer();
        return Vec::new();
    }
    let mut fired = Vec::new();
    for raw in unicode.chars() {
        let ch = if raw == '\r' { '\n' } else { raw };
        if ch.is_control() && ch != '\t' && ch != '\n' {
            continue;
        }
        if let Some(matched) = matcher.feed_char(ch) {
            fired.push(matched);
        }
    }
    fired
}

/// Convert `CGEventFlags` into an AHK modifier prefix string (`^`, `+`, `!`, `#`).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_flags_to_modifiers(flags: u64, swapped: bool) -> String {
    let mut out = String::new();
    let ctrl_down = (flags & CG_FLAG_CONTROL) != 0;
    let cmd_down = (flags & CG_FLAG_COMMAND) != 0;
    if (!swapped && ctrl_down) || (swapped && cmd_down) {
        out.push('^');
    }
    if (flags & CG_FLAG_SHIFT) != 0 {
        out.push('+');
    }
    if (flags & CG_FLAG_OPTION) != 0 {
        out.push('!');
    }
    if (!swapped && cmd_down) || (swapped && ctrl_down) {
        out.push('#');
    }
    out
}

/// Map a macOS `CGKeyCode` (`kVK_*`) into `(vk, AHK key name)`.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_keycode_to_ahk_key(keycode: u16) -> (u16, String) {
    match keycode {
        0x35 => (0x1B, "Escape".to_string()),
        0x33 => (0x08, "BackSpace".to_string()),
        0x30 => (0x09, "Tab".to_string()),
        0x24 => (0x0D, "Enter".to_string()),
        0x4C => (0x0D, "NumpadEnter".to_string()),
        0x31 => (0x20, "Space".to_string()),
        0x75 => (0x2E, "Delete".to_string()),
        0x73 => (0x24, "Home".to_string()),
        0x77 => (0x23, "End".to_string()),
        0x74 => (0x21, "PgUp".to_string()),
        0x79 => (0x22, "PgDn".to_string()),
        0x7B => (0x25, "Left".to_string()),
        0x7C => (0x27, "Right".to_string()),
        0x7E => (0x26, "Up".to_string()),
        0x7D => (0x28, "Down".to_string()),
        0x39 => (0x14, "CapsLock".to_string()),
        0x38 => (0xA0, "LShift".to_string()),
        0x3C => (0xA1, "RShift".to_string()),
        0x3B => (0xA2, "LControl".to_string()),
        0x3E => (0xA3, "RControl".to_string()),
        0x3A => (0xA4, "LAlt".to_string()),
        0x3D => (0xA5, "RAlt".to_string()),
        0x37 => (0x5B, "LWin".to_string()),
        0x36 => (0x5C, "RWin".to_string()),
        0x7A => (0x70, "F1".to_string()),
        0x78 => (0x71, "F2".to_string()),
        0x63 => (0x72, "F3".to_string()),
        0x76 => (0x73, "F4".to_string()),
        0x60 => (0x74, "F5".to_string()),
        0x61 => (0x75, "F6".to_string()),
        0x62 => (0x76, "F7".to_string()),
        0x64 => (0x77, "F8".to_string()),
        0x65 => (0x78, "F9".to_string()),
        0x6D => (0x79, "F10".to_string()),
        0x67 => (0x7A, "F11".to_string()),
        0x6F => (0x7B, "F12".to_string()),
        0x00 => (0x41, "a".to_string()),
        0x0B => (0x42, "b".to_string()),
        0x08 => (0x43, "c".to_string()),
        0x02 => (0x44, "d".to_string()),
        0x0E => (0x45, "e".to_string()),
        0x03 => (0x46, "f".to_string()),
        0x05 => (0x47, "g".to_string()),
        0x04 => (0x48, "h".to_string()),
        0x22 => (0x49, "i".to_string()),
        0x26 => (0x4A, "j".to_string()),
        0x28 => (0x4B, "k".to_string()),
        0x25 => (0x4C, "l".to_string()),
        0x2E => (0x4D, "m".to_string()),
        0x2D => (0x4E, "n".to_string()),
        0x1F => (0x4F, "o".to_string()),
        0x23 => (0x50, "p".to_string()),
        0x0C => (0x51, "q".to_string()),
        0x0F => (0x52, "r".to_string()),
        0x01 => (0x53, "s".to_string()),
        0x11 => (0x54, "t".to_string()),
        0x20 => (0x55, "u".to_string()),
        0x09 => (0x56, "v".to_string()),
        0x0D => (0x57, "w".to_string()),
        0x07 => (0x58, "x".to_string()),
        0x10 => (0x59, "y".to_string()),
        0x06 => (0x5A, "z".to_string()),
        0x1D => (0x30, "0".to_string()),
        0x12 => (0x31, "1".to_string()),
        0x13 => (0x32, "2".to_string()),
        0x14 => (0x33, "3".to_string()),
        0x15 => (0x34, "4".to_string()),
        0x17 => (0x35, "5".to_string()),
        0x16 => (0x36, "6".to_string()),
        0x1A => (0x37, "7".to_string()),
        0x1C => (0x38, "8".to_string()),
        0x19 => (0x39, "9".to_string()),
        _ => (keycode, format!("sc{keycode:03X}")),
    }
}

/// Build an [`ahk::desktop::InputHookEvent`] from a macOS keyboard event.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_key_to_hook_event(
    keycode: u16,
    is_down: bool,
    flags: u64,
    unicode: &str,
    swapped: bool,
) -> ahk::desktop::InputHookEvent {
    let (vk, key_name) = mac_keycode_to_ahk_key(keycode);
    let ch = if is_down && (flags & (CG_FLAG_COMMAND | CG_FLAG_CONTROL)) == 0 {
        unicode
            .chars()
            .find(|c| !c.is_control() || *c == '\t')
    } else {
        None
    };
    ahk::desktop::InputHookEvent {
        vk,
        sc: keycode,
        key_name,
        ch,
        is_down,
        modifiers: mac_flags_to_modifiers(flags, swapped),
    }
}

/// Decide whether a macOS `CGEventTap` callback should suppress a key event
/// according to `InputHook` `VisibleText`, `VisibleNonText`, and `KeyOpt("S")`.
///
/// `writes_text` is tracked per keycode on `KEY_DOWN` so `KEY_UP` receives the
/// exact same suppression decision (avoiding stuck keys when `VisibleText` and
/// `VisibleNonText` differ).
#[cfg(any(target_os = "macos", test))]
pub(crate) fn mac_should_suppress(
    visible_text: bool,
    visible_non_text: bool,
    suppressed_keys: &[String],
    writes_text: bool,
    event: &ahk::desktop::InputHookEvent,
) -> bool {
    if suppressed_keys
        .iter()
        .any(|k| k.eq_ignore_ascii_case(&event.key_name))
    {
        return true;
    }
    if writes_text {
        !visible_text
    } else {
        !visible_non_text
    }
}

/// What a spelling asks the machine to watch, before the machine is called.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, PartialEq, Eq)]
struct TheWanted {
    /// The virtual key of the Mac.
    key: u16,
    /// The roles of the modifiers that have to be down.
    modifiers: Vec<TheModifier>,
    /// Whether the hotkey fires when the key comes up.
    up: bool,
}

/// The hotkey a spelling names, with no call into a framework.
///
/// The parser of the runtime reads the modifiers and the key, and the table
/// of [`super::keys`] turns the names into the virtual keys of a Mac. The
/// choice of the script about the Control and the Command is applied here,
/// where it can be tested without a Mac.
#[cfg(any(target_os = "macos", test))]
fn the_wanted(name: &str, swapped: bool) -> Result<TheWanted, String> {
    if ahk::hotkeys::hotstring_text(name).is_some() {
        // WHY the refusal names the tap: the Carbon of a Mac watches one
        // combination of keys, and a hotstring is a stream of characters.
        // The tap of the keyboard watches it, and the Carbon does not.
        return Err(
            "a hotstring is a stream of characters and the Carbon of a Mac watches \
             combinations of keys only: the tap of the keyboard watches this one, and \
             not the Carbon."
                .to_string(),
        );
    }
    let hotkey = keys::the_hotkey_in(name, swapped)
        .map_err(|reason| format!("the system of this Mac cannot watch {name:?}: {reason}"))?;
    Ok(TheWanted {
        key: hotkey.key,
        modifiers: hotkey.modifiers,
        up: hotkey.up,
    })
}

/// Take the first name of the queue of fired hotkeys.
///
/// The queue is shared by the loop of Carbon and the script; the lock is the
/// whole of the transaction, so a name is taken once.
#[cfg(any(target_os = "macos", test))]
fn take_from(queue: &Mutex<Vec<String>>) -> Result<Option<String>, String> {
    let mut names = queue
        .lock()
        .map_err(|_| "the queue of the hotkeys of this Mac is broken.".to_string())?;
    Ok(if names.is_empty() {
        None
    } else {
        Some(names.remove(0))
    })
}

// -- the parts that call Carbon -----------------------------------------------------

#[cfg(target_os = "macos")]
use super::ffi as f;

/// The number of a hotkey, as Carbon sees it.
#[cfg(target_os = "macos")]
const SIGNATURE_NUMBER: u32 = u32::from_be_bytes(SIGNATURE);

/// The wait of one turn of the loop, in seconds.
///
/// The loop has to notice the flag that `drop` sets, so the wait is short and
/// not the `EVENT_DURATION_FOREVER` of Carbon.
#[cfg(target_os = "macos")]
const THE_POLL_SECONDS: f64 = 0.05;

/// The next number of a hotkey of the process.
///
/// WHY a counter of the process and not of the run: the desktops of the
/// workers register hotkeys in the same process, and Carbon names a hotkey
/// by its signature and its number.
#[cfg(target_os = "macos")]
static THE_NEXT_NUMBER: AtomicU32 = AtomicU32::new(1);

/// The state shared by the script, the handler and the loop.
#[cfg(target_os = "macos")]
struct TheShared {
    /// The number of each registered hotkey, its name and its moment.
    hotkeys: BTreeMap<u32, (String, bool)>,
    /// The numbers the handler saw, waiting for the loop to name them.
    fired: Vec<(u32, bool)>,
}

/// The address the system hands back to the handler.
///
/// WHY behind a box: the handler receives only the address given when it was
/// installed, and it must live until the handler is taken away.
#[cfg(target_os = "macos")]
struct TheHandlerState {
    shared: Arc<Mutex<TheShared>>,
}

/// The handler of Carbon: it runs on the thread that hands the events over.
///
/// # Safety
///
/// `user` must be the address of a live `TheHandlerState`, the one `new`
/// gave to `InstallEventHandler`. The owner keeps it alive until `drop`
/// removes the handler and joins the loop, so no call can race with its free.
#[cfg(target_os = "macos")]
unsafe extern "C" fn the_handler(
    _call: f::EventHandlerCallRef,
    event: f::EventRef,
    user: *mut std::ffi::c_void,
) -> f::OSStatus {
    // SAFETY: `user` is the address boxed by `new` and freed by `drop`, after
    // the handler was removed and the loop joined.
    let state = unsafe { &*(user as *const TheHandlerState) };
    let mut id = f::EventHotKeyID {
        signature: 0,
        id: 0,
    };
    // SAFETY: `event` is the one Carbon is handling, and the buffer is the
    // size of `EventHotKeyID` that the call asks to write into.
    let status = unsafe {
        f::GetEventParameter(
            event,
            f::EVENT_PARAM_DIRECT_OBJECT,
            f::TYPE_EVENT_HOT_KEY_ID,
            std::ptr::null_mut(),
            std::mem::size_of::<f::EventHotKeyID>() as std::ffi::c_ulong,
            std::ptr::null_mut(),
            std::ptr::from_mut(&mut id).cast(),
        )
    };
    if status != f::NO_ERR {
        return status;
    }
    // The handler sees the hotkeys of other programs too: only ours have
    // this signature.
    if id.signature != SIGNATURE_NUMBER {
        return f::NO_ERR;
    }
    // SAFETY: `event` is valid for the length of this call.
    let released = unsafe { f::GetEventKind(event) } == f::EVENT_HOT_KEY_RELEASED;
    if let Ok(mut shared) = state.shared.lock() {
        shared.fired.push((id.id, released));
    }
    f::NO_ERR
}

/// One turn of the loop, repeated until `drop` sets the flag.
///
/// The names go into `queue` and the condvar is woken, so a script that is
/// waiting for an event does not have to poll.
#[cfg(target_os = "macos")]
fn run_the_loop(
    shared: Arc<Mutex<TheShared>>,
    queue: Arc<Mutex<Vec<String>>>,
    wake: Arc<Condvar>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        let mut event: f::EventRef = std::ptr::null_mut();
        // SAFETY: no type filter (`0` and a null list) asks for every event,
        // `out_event` is a valid place to write, and the short timeout lets
        // the loop see the flag.
        let status = unsafe {
            f::ReceiveNextEvent(0, std::ptr::null(), THE_POLL_SECONDS, 1, &mut event)
        };
        if status != f::NO_ERR {
            // The time ran out, or the system had nothing to give: either
            // way the flag is checked again at the top of the loop.
            continue;
        }
        // SAFETY: Carbon gave us this event and `ReceiveNextEvent` pulled it,
        // so it is ours to hand to the handlers and then to release.
        unsafe {
            f::SendEventToEventTarget(event, f::GetEventDispatcherTarget());
            f::ReleaseEvent(event);
        }
        let names = {
            let Ok(mut shared) = shared.lock() else {
                continue;
            };
            let numbers = std::mem::take(&mut shared.fired);
            numbers
                .into_iter()
                .filter_map(|(number, released)| {
                    shared
                        .hotkeys
                        .get(&number)
                        .filter(|(_, up)| *up == released)
                        .map(|(name, _)| name.clone())
                })
                .collect::<Vec<String>>()
        };
        if names.is_empty() {
            continue;
        }
        if let Ok(mut names_in_queue) = queue.lock() {
            names_in_queue.extend(names);
            wake.notify_all();
        }
    }
}

/// One hotkey registered with Carbon.
#[cfg(target_os = "macos")]
struct TheEntry {
    /// The spelling the script used.
    name: String,
    /// The number Carbon knows it by.
    number: u32,
    /// The reference answered by the registration.
    reference: f::EventHotKeyRef,
}

/// Read the Unicode text generated by a `CGEventRef` under the active macOS layout.
#[cfg(target_os = "macos")]
unsafe fn mac_event_unicode(event: f::CGEventRef) -> String {
    let mut buf = [0u16; 8];
    let mut actual: std::ffi::c_ulong = 0;
    unsafe {
        f::CGEventKeyboardGetUnicodeString(
            event,
            buf.len() as std::ffi::c_ulong,
            &mut actual,
            buf.as_mut_ptr(),
        );
    }
    let len = (actual as usize).min(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Shared state read by the hotstring & hook-hotkey `CGEventTap` callback.
#[cfg(target_os = "macos")]
struct HotstringTapContext {
    port: AtomicUsize,
    hotstrings: Arc<Mutex<crate::hotkeys::HotstringMatcher>>,
    hook_hotkeys: Arc<Mutex<crate::hotkeys::HookHotkeyMatcher>>,
    queue: Arc<Mutex<Vec<String>>>,
    wake: Arc<Condvar>,
}

/// CoreGraphics event tap callback that watches keystrokes for macOS hotstrings
/// and keyboard-hook keybindings (`*a`, `~^c`, `$a`, `^a up`, `a & b`, `<^a`, `>^a`).
#[cfg(target_os = "macos")]
unsafe extern "C" fn hotstring_tap_callback(
    _proxy: f::CGEventTapProxy,
    kind: u32,
    event: f::CGEventRef,
    user_info: *mut std::ffi::c_void,
) -> f::CGEventRef {
    if user_info.is_null() {
        return event;
    }
    let ctx = unsafe { &*(user_info as *const HotstringTapContext) };
    if kind == f::TAP_DISABLED_BY_TIMEOUT || kind == f::TAP_DISABLED_BY_USER_INPUT {
        let port = ctx.port.load(Ordering::Acquire) as f::CFMachPortRef;
        if !port.is_null() {
            unsafe { f::CGEventTapEnable(port, true) };
        }
        return event;
    }
    if event.is_null() {
        return event;
    }
    let user_data = unsafe { f::CGEventGetIntegerValueField(event, f::FIELD_EVENT_SOURCE_USER_DATA) };
    if user_data == f::AHK_SYNTHETIC_USER_DATA {
        return event;
    }
    let keycode = unsafe { f::CGEventGetIntegerValueField(event, f::FIELD_KEYCODE) } as u16;
    let flags = unsafe { f::CGEventGetFlags(event) };
    let swapped = keys::the_modifiers_are_swapped();

    if kind == f::FLAGS_CHANGED {
        if let Some(is_down) = mac_modifier_keycode_is_down(keycode, flags) {
            let (fired, _) = if let Ok(mut matcher) = ctx.hook_hotkeys.lock() {
                if matcher.is_empty() {
                    (Vec::new(), false)
                } else {
                    mac_feed_key_to_hook_hotkeys(&mut matcher, keycode, is_down, swapped)
                }
            } else {
                (Vec::new(), false)
            };
            if !fired.is_empty()
                && let Ok(mut names) = ctx.queue.lock()
            {
                names.extend(fired);
                ctx.wake.notify_all();
            }
        }
        return event;
    }

    if kind != f::KEY_DOWN && kind != f::KEY_UP {
        return event;
    }
    let is_down = kind == f::KEY_DOWN;
    let (fired_hotkeys, suppress) = if let Ok(mut matcher) = ctx.hook_hotkeys.lock() {
        if matcher.is_empty() {
            (Vec::new(), false)
        } else {
            mac_feed_key_to_hook_hotkeys(&mut matcher, keycode, is_down, swapped)
        }
    } else {
        (Vec::new(), false)
    };
    if !fired_hotkeys.is_empty()
        && let Ok(mut names) = ctx.queue.lock()
    {
        names.extend(fired_hotkeys);
        ctx.wake.notify_all();
    }
    if suppress {
        return std::ptr::null_mut();
    }

    if is_down {
        let unicode = unsafe { mac_event_unicode(event) };
        let fired = if let Ok(mut matcher) = ctx.hotstrings.lock() {
            mac_feed_key_to_hotstrings(&mut matcher, keycode, flags, &unicode)
        } else {
            Vec::new()
        };
        if !fired.is_empty()
            && let Ok(mut names) = ctx.queue.lock()
        {
            names.extend(fired);
            ctx.wake.notify_all();
        }
    }
    event
}

/// Background `CGEventTap` thread feeding hotstrings and keyboard-hook hotkeys
/// into `TheHotkeys::queue`.
#[cfg(target_os = "macos")]
struct MacHotstringTap {
    run_loop: AtomicUsize,
    thread: Option<JoinHandle<()>>,
}

#[cfg(target_os = "macos")]
impl MacHotstringTap {
    fn start(
        hotstrings: Arc<Mutex<crate::hotkeys::HotstringMatcher>>,
        hook_hotkeys: Arc<Mutex<crate::hotkeys::HookHotkeyMatcher>>,
        queue: Arc<Mutex<Vec<String>>>,
        wake: Arc<Condvar>,
    ) -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<usize, String>>(1);
        let thread = std::thread::Builder::new()
            .name("ahk-mac-hotstrings".to_string())
            .spawn(move || {
                let ctx = Box::into_raw(Box::new(HotstringTapContext {
                    port: AtomicUsize::new(0),
                    hotstrings,
                    hook_hotkeys,
                    queue,
                    wake,
                }));
                let mask: u64 =
                    (1u64 << f::KEY_DOWN) | (1u64 << f::KEY_UP) | (1u64 << f::FLAGS_CHANGED);
                let port = unsafe {
                    f::CGEventTapCreate(
                        f::TAP_SESSION,
                        f::TAP_HEAD_INSERT,
                        f::TAP_OPTION_DEFAULT,
                        mask,
                        hotstring_tap_callback,
                        ctx.cast(),
                    )
                };
                if port.is_null() {
                    unsafe { drop(Box::from_raw(ctx)) };
                    let _ = tx.send(Err(
                        "this Mac refused to create the CGEventTap for hotstrings: grant \
                         Accessibility or Input Monitoring in System Settings > Privacy & \
                         Security."
                            .to_string(),
                    ));
                    return;
                }
                unsafe { (*ctx).port.store(port as usize, Ordering::Release) };
                let source = unsafe { f::CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0) };
                if source.is_null() {
                    unsafe {
                        f::CFMachPortInvalidate(port);
                        f::CFRelease(port as f::CFTypeRef);
                        drop(Box::from_raw(ctx));
                    }
                    let _ = tx.send(Err(
                        "this Mac could not create a run-loop source for the hotstring event tap."
                            .to_string(),
                    ));
                    return;
                }
                let rl = unsafe { f::CFRunLoopGetCurrent() };
                unsafe {
                    f::CFRunLoopAddSource(rl, source, f::kCFRunLoopCommonModes);
                    f::CGEventTapEnable(port, true);
                }
                let _ = tx.send(Ok(rl as usize));
                unsafe {
                    f::CFRunLoopRun();
                    f::CFRunLoopRemoveSource(rl, source, f::kCFRunLoopCommonModes);
                    f::CFMachPortInvalidate(port);
                    f::CFRelease(source as f::CFTypeRef);
                    f::CFRelease(port as f::CFTypeRef);
                    drop(Box::from_raw(ctx));
                }
            })
            .map_err(|e| format!("this Mac did not start the hotstring event tap thread: {e}"))?;

        let rl_addr = rx
            .recv()
            .map_err(|_| "the macOS hotstring event tap thread exited before starting.".to_string())??;
        Ok(Self {
            run_loop: AtomicUsize::new(rl_addr),
            thread: Some(thread),
        })
    }
}

#[cfg(target_os = "macos")]
impl Drop for MacHotstringTap {
    fn drop(&mut self) {
        let rl = self.run_loop.swap(0, Ordering::AcqRel) as f::CFRunLoopRef;
        if !rl.is_null() {
            unsafe { f::CFRunLoopStop(rl) };
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The hotkeys and hotstrings of a run on macOS.
#[cfg(target_os = "macos")]
pub struct TheHotkeys {
    /// The hotkeys that are registered, in the order they were registered.
    entries: Vec<TheEntry>,
    /// The state the handler and the loop share with the script.
    shared: Arc<Mutex<TheShared>>,
    /// The address given to Carbon when the handler was installed.
    state: *mut TheHandlerState,
    /// The handler installed on the dispatcher of the process.
    handler: f::EventHandlerRef,
    /// Registered hotstrings matched by the `CGEventTap` thread.
    hotstrings: Arc<Mutex<crate::hotkeys::HotstringMatcher>>,
    /// Registered keyboard-hook keybindings (`*a`, `~^c`, `$a`, `^a up`, `a & b`, `<^a`, `>^a`).
    hook_hotkeys: Arc<Mutex<crate::hotkeys::HookHotkeyMatcher>>,
    /// Lazy `CGEventTap` thread started when the first hotstring or hook hotkey is registered.
    hotstring_tap: Option<MacHotstringTap>,
    /// The names of the hotkeys/hotstrings that fired, in order.
    queue: Arc<Mutex<Vec<String>>>,
    /// The wake of the script waiting for a name.
    wake: Arc<Condvar>,
    /// The flag that tells the loop to end.
    stop: Arc<AtomicBool>,
    /// The thread that hands the events of Carbon to the handler.
    thread: Option<JoinHandle<()>>,
}

#[cfg(target_os = "macos")]
impl TheHotkeys {
    /// A run with no hotkey: the permission is checked, a handler is
    /// installed on Carbon, and the loop thread is started.
    pub fn new() -> Result<Self, String> {
        // SAFETY: a plain question about the permission of this process; it
        // takes no argument and changes no state.
        if !unsafe { f::AXIsProcessTrusted() } {
            return Err(
                "this process is not allowed into the Accessibility of this Mac, so the \
                 system will not give it hotkeys: turn it on in System Settings > Privacy \
                 & Security > Accessibility."
                    .to_string(),
            );
        }
        let types = [
            f::EventTypeSpec {
                event_class: f::EVENT_CLASS_KEYBOARD,
                event_kind: f::EVENT_HOT_KEY_PRESSED,
            },
            f::EventTypeSpec {
                event_class: f::EVENT_CLASS_KEYBOARD,
                event_kind: f::EVENT_HOT_KEY_RELEASED,
            },
        ];
        let shared = Arc::new(Mutex::new(TheShared {
            hotkeys: BTreeMap::new(),
            fired: Vec::new(),
        }));
        let state = Box::into_raw(Box::new(TheHandlerState {
            shared: shared.clone(),
        }));
        let mut handler: f::EventHandlerRef = std::ptr::null_mut();
        // SAFETY: `types` lives through the call, `state` stays boxed until
        // `drop` removes the handler, and `handler` is a valid out parameter.
        let status = unsafe {
            f::InstallEventHandler(
                f::GetEventDispatcherTarget(),
                Some(the_handler),
                types.len() as std::ffi::c_ulong,
                types.as_ptr(),
                state.cast(),
                &mut handler,
            )
        };
        if status != f::NO_ERR {
            // SAFETY: the handler was not installed, so nothing points here.
            unsafe { drop(Box::from_raw(state)) };
            return Err(format!(
                "the system of this Mac did not take the handler of the hotkeys: Carbon \
                 answered {status}"
            ));
        }
        let queue = Arc::new(Mutex::new(Vec::new()));
        let wake = Arc::new(Condvar::new());
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new()
            .name("ahk-hotkeys".to_string())
            .spawn({
                let shared = shared.clone();
                let queue = queue.clone();
                let wake = wake.clone();
                let stop = stop.clone();
                move || run_the_loop(shared, queue, wake, stop)
            });
        let thread = match thread {
            Ok(thread) => thread,
            Err(error) => {
                stop.store(true, Ordering::Relaxed);
                // SAFETY: the handler was installed above and is taken away
                // here before the state is freed.
                unsafe {
                    f::RemoveEventHandler(handler);
                    drop(Box::from_raw(state));
                }
                return Err(format!(
                    "this Mac did not start the thread that watches the hotkeys: {error}"
                ));
            }
        };
        Ok(Self {
            entries: Vec::new(),
            shared,
            state,
            handler,
            hotstrings: Arc::new(Mutex::new(crate::hotkeys::HotstringMatcher::new())),
            hook_hotkeys: Arc::new(Mutex::new(crate::hotkeys::HookHotkeyMatcher::new())),
            hotstring_tap: None,
            queue,
            wake,
            stop,
            thread: Some(thread),
        })
    }

    /// The hotkeys and hotstrings that are registered, in the order of registration.
    pub fn list(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = self.entries.iter().map(|entry| entry.name.clone()).collect();
        if let Ok(matcher) = self.hook_hotkeys.lock() {
            names.extend(matcher.list());
        }
        if let Ok(matcher) = self.hotstrings.lock() {
            names.extend(matcher.list());
        }
        Ok(names)
    }

    /// Ensure the macOS `CGEventTap` thread is running.
    fn ensure_event_tap(&mut self) -> Result<(), String> {
        if self.hotstring_tap.is_none() {
            self.hotstring_tap = Some(MacHotstringTap::start(
                self.hotstrings.clone(),
                self.hook_hotkeys.clone(),
                self.queue.clone(),
                self.wake.clone(),
            )?);
        }
        Ok(())
    }

    /// Register a hotkey or hotstring, spelled the way the script spells it.
    ///
    /// Hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::btw`, etc.) and hook-requiring
    /// keybindings (`*a`, `~^c`, `$a`, `^a up`, `a & b`, `<^a`, `>^a`) are watched
    /// by a CoreGraphics `CGEventTap`; standard key combinations use Carbon
    /// `RegisterEventHotKey`.
    pub fn register(&mut self, name: &str) -> Result<String, String> {
        if ahk::hotkeys::parse_hotstring(name).is_some() {
            self.ensure_event_tap()?;
            let mut matcher = self
                .hotstrings
                .lock()
                .map_err(|_| "the hotstring state of this Mac is broken.".to_string())?;
            matcher.register(name);
            return Ok(format!("the event tap of this Mac watches for {name}"));
        }
        if crate::hotkeys::HookHotkeyMatcher::needs_keyboard_hook(name) {
            self.ensure_event_tap()?;
            let mut matcher = self
                .hook_hotkeys
                .lock()
                .map_err(|_| "the hook hotkey state of this Mac is broken.".to_string())?;
            matcher.register(name)?;
            return Ok(format!("the event tap of this Mac watches for {name}"));
        }
        let wanted = the_wanted(name, keys::the_modifiers_are_swapped())?;
        if let Some(at) = self.entries.iter().position(|entry| entry.name == name) {
            self.take_away(at);
        }
        let modifiers = wanted
            .modifiers
            .iter()
            .fold(0, |bits, role| bits | the_bits_of(*role));
        let number = THE_NEXT_NUMBER.fetch_add(1, Ordering::Relaxed);
        let mut reference: f::EventHotKeyRef = std::ptr::null_mut();
        // SAFETY: all the values are by value, the target comes from Carbon,
        // and `reference` is a valid out parameter kept by the entry.
        let status = unsafe {
            f::RegisterEventHotKey(
                u32::from(wanted.key),
                modifiers,
                f::EventHotKeyID {
                    signature: SIGNATURE_NUMBER,
                    id: number,
                },
                f::GetEventDispatcherTarget(),
                0,
                &mut reference,
            )
        };
        if status != f::NO_ERR {
            return Err(format!(
                "the system of this Mac did not take the hotkey {name:?}: Carbon answered \
                 {status}"
            ));
        }
        // The number reaches the loop only now that the system took the
        // hotkey: an event of a number it does not know is dropped.
        match self.shared.lock() {
            Ok(mut shared) => {
                shared
                    .hotkeys
                    .insert(number, (name.to_string(), wanted.up));
            }
            Err(_) => {
                // SAFETY: the hotkey was registered just above and is not in
                // any entry, so it is taken away exactly once here.
                unsafe { f::UnregisterEventHotKey(reference) };
                return Err(
                    "the state of the hotkeys of this Mac is broken: the hotkey was not kept."
                        .to_string(),
                );
            }
        }
        self.entries.push(TheEntry {
            name: name.to_string(),
            number,
            reference,
        });
        Ok(format!("the system of this Mac watches for {name}"))
    }

    /// Take a hotkey or hotstring away from the system.
    pub fn unregister(&mut self, name: &str) -> Result<String, String> {
        if let Some((_, trigger)) = ahk::hotkeys::parse_hotstring(name) {
            let removed = self
                .hotstrings
                .lock()
                .map_err(|_| "the hotstring state of this Mac is broken.".to_string())?
                .unregister(name);
            if !removed {
                return Err(format!("{name:?} is not a hotstring of this Mac."));
            }
            if let Ok(mut names) = self.queue.lock() {
                names.retain(|queued| !queued.eq_ignore_ascii_case(&trigger));
            }
            return Ok(format!("the event tap of this Mac no longer watches for {name}"));
        }
        if crate::hotkeys::HookHotkeyMatcher::needs_keyboard_hook(name) {
            let removed = self
                .hook_hotkeys
                .lock()
                .map_err(|_| "the hook hotkey state of this Mac is broken.".to_string())?
                .unregister(name);
            if !removed {
                return Err(format!("{name:?} is not a hotkey of this Mac."));
            }
            if let Ok(mut names) = self.queue.lock() {
                names.retain(|queued| queued != name);
            }
            return Ok(format!("the event tap of this Mac no longer watches for {name}"));
        }
        let Some(at) = self.entries.iter().position(|entry| entry.name == name) else {
            return Err(format!("{name:?} is not a hotkey of this Mac."));
        };
        self.take_away(at);
        Ok(format!("the system of this Mac no longer watches for {name}"))
    }

    /// Take the hotkey at a place away from the system, and forget it.
    fn take_away(&mut self, at: usize) {
        let entry = self.entries.remove(at);
        // SAFETY: the reference came from `RegisterEventHotKey` and is taken
        // away once, either here or in `drop`.
        unsafe { f::UnregisterEventHotKey(entry.reference) };
        if let Ok(mut shared) = self.shared.lock() {
            shared.hotkeys.remove(&entry.number);
            shared.fired.retain(|(number, _)| *number != entry.number);
        }
        if let Ok(mut names) = self.queue.lock() {
            // A press that arrived but was not taken is not a hotkey any more.
            names.retain(|name| name != &entry.name);
        }
    }

    /// The hotkey that fired since the last question.
    pub fn fired(&self) -> Result<Option<String>, String> {
        take_from(&self.queue)
    }

    /// Wait for a hotkey to fire, at most `timeout_ms` milliseconds.
    ///
    /// The answer is yes when a name is in the queue, and no only when the
    /// time ran out. A loop that stopped is a failure with the reason, and
    /// never a quiet no.
    pub fn wait_for_event(&self, timeout_ms: u64) -> Result<bool, String> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(
                "the loop of the hotkeys of this Mac has stopped: the hotkeys are not watched."
                    .to_string(),
            );
        }
        let stopped = || {
            "the loop of the hotkeys of this Mac has stopped: the hotkeys are not watched."
                .to_string()
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
        let mut names = self
            .queue
            .lock()
            .map_err(|_| "the queue of the hotkeys of this Mac is broken.".to_string())?;
        while names.is_empty() {
            let now = std::time::Instant::now();
            if now >= deadline {
                if self.stop.load(Ordering::Relaxed) {
                    return Err(stopped());
                }
                return Ok(false);
            }
            let (guard, timed_out) = self
                .wake
                .wait_timeout(names, deadline - now)
                .map_err(|_| "the wait for the hotkeys of this Mac is broken.".to_string())?;
            names = guard;
            if timed_out.timed_out() && names.is_empty() {
                if self.stop.load(Ordering::Relaxed) {
                    return Err(stopped());
                }
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(target_os = "macos")]
impl Drop for TheHotkeys {
    fn drop(&mut self) {
        // Stop the CGEventTap for hotstrings first so no more hotstrings fire.
        self.hotstring_tap = None;
        // The flag comes first: the loop will end at its next turn even if
        // an event keeps arriving.
        self.stop.store(true, Ordering::Relaxed);
        self.wake.notify_all();
        // A hotkey that stays registered is one the next run cannot take.
        for entry in self.entries.drain(..) {
            // SAFETY: each reference is taken away exactly once here or in
            // `take_away`, and no registration follows this loop.
            unsafe { f::UnregisterEventHotKey(entry.reference) };
        }
        if let Ok(mut shared) = self.shared.lock() {
            shared.hotkeys.clear();
            shared.fired.clear();
        }
        // SAFETY: the handler was installed by `new` and has not been taken
        // away yet. The state stays boxed until the loop is joined.
        unsafe { f::RemoveEventHandler(self.handler) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        // SAFETY: the handler is gone and the loop is joined, so nothing can
        // still hold the address handed to Carbon.
        unsafe { drop(Box::from_raw(self.state)) };
    }
}

/// The bits of Carbon for a role of a modifier.
#[cfg(target_os = "macos")]
fn the_bits_of(role: TheModifier) -> u32 {
    match role {
        TheModifier::Shift => f::CARBON_SHIFT,
        TheModifier::Control => f::CARBON_CONTROL,
        TheModifier::Option => f::CARBON_OPTION,
        TheModifier::Command => f::CARBON_COMMAND,
    }
}

// -- Live macOS InputHook via CGEventTap -------------------------------------------

#[cfg(target_os = "macos")]
struct MacCaptureRules {
    visible_text: bool,
    visible_non_text: bool,
    suppressed: Vec<String>,
    /// Tracks whether each macOS keycode (low 8 bits) produced text on `KEY_DOWN`
    /// so its matching `KEY_UP` gets the exact same suppression decision.
    writes_text: [bool; 256],
}

#[cfg(target_os = "macos")]
impl Default for MacCaptureRules {
    fn default() -> Self {
        Self {
            visible_text: false,
            visible_non_text: true,
            suppressed: Vec::new(),
            writes_text: [false; 256],
        }
    }
}

#[cfg(target_os = "macos")]
struct InputHookTapContext {
    port: AtomicUsize,
    keyboard: bool,
    mouse: bool,
    capture: Arc<Mutex<MacCaptureRules>>,
    events: Arc<Mutex<Vec<ahk::desktop::InputHookEvent>>>,
    wake: Arc<Condvar>,
}

#[cfg(target_os = "macos")]
unsafe extern "C" fn input_hook_tap_callback(
    _proxy: f::CGEventTapProxy,
    kind: u32,
    event: f::CGEventRef,
    user_info: *mut std::ffi::c_void,
) -> f::CGEventRef {
    if user_info.is_null() {
        return event;
    }
    let ctx = unsafe { &*(user_info as *const InputHookTapContext) };
    if kind == f::TAP_DISABLED_BY_TIMEOUT || kind == f::TAP_DISABLED_BY_USER_INPUT {
        let port = ctx.port.load(Ordering::Acquire) as f::CFMachPortRef;
        if !port.is_null() {
            unsafe { f::CGEventTapEnable(port, true) };
        }
        return event;
    }
    if event.is_null() {
        return event;
    }
    let user_data = unsafe { f::CGEventGetIntegerValueField(event, f::FIELD_EVENT_SOURCE_USER_DATA) };
    if user_data == f::AHK_SYNTHETIC_USER_DATA {
        return event;
    }
    let flags = unsafe { f::CGEventGetFlags(event) };
    let swapped = keys::the_modifiers_are_swapped();

    if ctx.keyboard && (kind == f::KEY_DOWN || kind == f::KEY_UP) {
        let is_down = kind == f::KEY_DOWN;
        let keycode = unsafe { f::CGEventGetIntegerValueField(event, f::FIELD_KEYCODE) } as u16;
        let unicode = if is_down {
            unsafe { mac_event_unicode(event) }
        } else {
            String::new()
        };
        let hook_ev = mac_key_to_hook_event(keycode, is_down, flags, &unicode, swapped);
        let suppress = if let Ok(mut rules) = ctx.capture.lock() {
            let slot = (keycode as usize) & 0xFF;
            let writes_text = if is_down {
                let wt = hook_ev.ch.is_some();
                rules.writes_text[slot] = wt;
                wt
            } else {
                rules.writes_text[slot]
            };
            mac_should_suppress(
                rules.visible_text,
                rules.visible_non_text,
                &rules.suppressed,
                writes_text,
                &hook_ev,
            )
        } else {
            false
        };
        if let Ok(mut queue) = ctx.events.lock() {
            queue.push(hook_ev);
            ctx.wake.notify_all();
        }
        if suppress {
            return std::ptr::null_mut();
        }
        return event;
    }

    if ctx.mouse {
        let mouse_ev = match kind {
            f::LEFT_MOUSE_DOWN => Some((0x01u16, "LButton", true)),
            f::LEFT_MOUSE_UP => Some((0x01, "LButton", false)),
            f::RIGHT_MOUSE_DOWN => Some((0x02, "RButton", true)),
            f::RIGHT_MOUSE_UP => Some((0x02, "RButton", false)),
            f::OTHER_MOUSE_DOWN | f::OTHER_MOUSE_UP => {
                let btn = unsafe { f::CGEventGetIntegerValueField(event, f::FIELD_BUTTON_NUMBER) };
                let is_down = kind == f::OTHER_MOUSE_DOWN;
                match btn {
                    2 => Some((0x04, "MButton", is_down)),
                    3 => Some((0x05, "XButton1", is_down)),
                    4 => Some((0x06, "XButton2", is_down)),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some((vk, name, is_down)) = mouse_ev {
            let hook_ev = ahk::desktop::InputHookEvent {
                vk,
                sc: 0,
                key_name: name.to_string(),
                ch: None,
                is_down,
                modifiers: mac_flags_to_modifiers(flags, swapped),
            };
            if let Ok(mut queue) = ctx.events.lock() {
                queue.push(hook_ev);
                ctx.wake.notify_all();
            }
        }
    }
    event
}

/// Live macOS `InputHook` backed by `CGEventTap` (`kCGEventTapOptionDefault`).
#[cfg(target_os = "macos")]
#[derive(Default)]
pub struct MacInputHook {
    run_loop: AtomicUsize,
    thread: Option<JoinHandle<()>>,
    keyboard_installed: bool,
    mouse_installed: bool,
    capture: Arc<Mutex<MacCaptureRules>>,
    events: Arc<Mutex<Vec<ahk::desktop::InputHookEvent>>>,
    wake: Arc<Condvar>,
}

#[cfg(target_os = "macos")]
impl MacInputHook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        self.uninstall();
        let mut mask: u64 = 0;
        if keyboard {
            mask |= (1u64 << f::KEY_DOWN) | (1u64 << f::KEY_UP);
        }
        if mouse {
            mask |= (1u64 << f::LEFT_MOUSE_DOWN)
                | (1u64 << f::LEFT_MOUSE_UP)
                | (1u64 << f::RIGHT_MOUSE_DOWN)
                | (1u64 << f::RIGHT_MOUSE_UP)
                | (1u64 << f::OTHER_MOUSE_DOWN)
                | (1u64 << f::OTHER_MOUSE_UP);
        }
        if mask == 0 {
            return Ok(());
        }
        let capture = self.capture.clone();
        let events = self.events.clone();
        let wake = self.wake.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<usize, String>>(1);
        let thread = std::thread::Builder::new()
            .name("ahk-mac-inputhook".to_string())
            .spawn(move || {
                let ctx = Box::into_raw(Box::new(InputHookTapContext {
                    port: AtomicUsize::new(0),
                    keyboard,
                    mouse,
                    capture,
                    events,
                    wake,
                }));
                let port = unsafe {
                    f::CGEventTapCreate(
                        f::TAP_SESSION,
                        f::TAP_HEAD_INSERT,
                        f::TAP_OPTION_DEFAULT,
                        mask,
                        input_hook_tap_callback,
                        ctx.cast(),
                    )
                };
                if port.is_null() {
                    unsafe { drop(Box::from_raw(ctx)) };
                    let _ = tx.send(Err(
                        "this Mac refused to create the InputHook CGEventTap: grant \
                         Accessibility or Input Monitoring in System Settings > Privacy & \
                         Security."
                            .to_string(),
                    ));
                    return;
                }
                unsafe { (*ctx).port.store(port as usize, Ordering::Release) };
                let source = unsafe { f::CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0) };
                if source.is_null() {
                    unsafe {
                        f::CFMachPortInvalidate(port);
                        f::CFRelease(port as f::CFTypeRef);
                        drop(Box::from_raw(ctx));
                    }
                    let _ = tx.send(Err(
                        "this Mac could not create a run-loop source for InputHook.".to_string(),
                    ));
                    return;
                }
                let rl = unsafe { f::CFRunLoopGetCurrent() };
                unsafe {
                    f::CFRunLoopAddSource(rl, source, f::kCFRunLoopCommonModes);
                    f::CGEventTapEnable(port, true);
                }
                let _ = tx.send(Ok(rl as usize));
                unsafe {
                    f::CFRunLoopRun();
                    f::CFRunLoopRemoveSource(rl, source, f::kCFRunLoopCommonModes);
                    f::CFMachPortInvalidate(port);
                    f::CFRelease(source as f::CFTypeRef);
                    f::CFRelease(port as f::CFTypeRef);
                    drop(Box::from_raw(ctx));
                }
            })
            .map_err(|e| format!("this Mac did not start the InputHook thread: {e}"))?;

        let rl_addr = rx
            .recv()
            .map_err(|_| "the macOS InputHook thread exited before starting.".to_string())??;
        self.run_loop.store(rl_addr, Ordering::Release);
        self.thread = Some(thread);
        self.keyboard_installed = keyboard;
        self.mouse_installed = mouse;
        Ok(())
    }

    pub fn uninstall(&mut self) {
        let rl = self.run_loop.swap(0, Ordering::AcqRel) as f::CFRunLoopRef;
        if !rl.is_null() {
            unsafe { f::CFRunLoopStop(rl) };
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.keyboard_installed = false;
        self.mouse_installed = false;
    }

    pub fn installed(&self) -> (bool, bool) {
        (self.keyboard_installed, self.mouse_installed)
    }

    pub fn set_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        let mut rules = self
            .capture
            .lock()
            .map_err(|_| "the capture state of this Mac is broken.".to_string())?;
        rules.visible_text = visible_text;
        rules.visible_non_text = visible_non_text;
        rules.suppressed = suppressed
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(|s| s.trim().trim_matches(|c| c == '{' || c == '}'))
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        Ok(())
    }

    pub fn poll(&mut self, timeout_ms: u64) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        let mut guard = self
            .events
            .lock()
            .map_err(|_| "the InputHook queue of this Mac is broken.".to_string())?;
        if guard.is_empty() && timeout_ms > 0 {
            let (new_guard, _) = self
                .wake
                .wait_timeout(guard, std::time::Duration::from_millis(timeout_ms))
                .map_err(|_| "the InputHook wait of this Mac is broken.".to_string())?;
            guard = new_guard;
        }
        Ok(std::mem::take(&mut *guard))
    }
}

#[cfg(target_os = "macos")]
impl Drop for MacInputHook {
    fn drop(&mut self) {
        self.uninstall();
    }
}

#[cfg(test)]
mod tests {
    use super::{TheWanted, take_from, the_wanted};

    /// A spelling of the v2 becomes a key of the Mac and the roles of its
    /// modifiers, without asking the machine for anything.
    #[test]
    fn a_spelling_becomes_a_key_and_its_modifiers() {
        assert_eq!(
            the_wanted("^c", false),
            Ok(TheWanted {
                key: 0x08,
                modifiers: vec![super::TheModifier::Control],
                up: false,
            })
        );
        assert_eq!(
            the_wanted("^!c", false),
            Ok(TheWanted {
                key: 0x08,
                modifiers: vec![super::TheModifier::Control, super::TheModifier::Option],
                up: false,
            })
        );
        // The Win of the script is the Command of the Mac until the script
        // asks for the swap; then it is its Control.
        assert_eq!(
            the_wanted("#F1", false).unwrap().modifiers,
            vec![super::TheModifier::Command]
        );
        assert_eq!(
            the_wanted("#F1", true).unwrap().modifiers,
            vec![super::TheModifier::Control]
        );
        // The ` up` of the spelling is kept: the moment of the fire belongs
        // to the registration.
        assert!(the_wanted("^c up", false).unwrap().up);
        assert!(!the_wanted("^c", false).unwrap().up);
        // A single name is a key with no modifier.
        assert_eq!(the_wanted("c", false).unwrap().key, 0x08);
        assert!(the_wanted("c", false).unwrap().modifiers.is_empty());
    }

    /// A spelling the Mac cannot watch is refused with the reason, and the
    /// reason names the machine.
    #[test]
    fn a_spelling_the_mac_cannot_watch_is_refused() {
        let reason = the_wanted("^ScrollLock", false).unwrap_err();
        assert!(reason.contains("Mac"), "{reason}");
        let reason = the_wanted("*c", false).unwrap_err();
        assert!(reason.contains("Mac"), "{reason}");
        let reason = the_wanted("a & b", false).unwrap_err();
        assert!(reason.contains("Mac"), "{reason}");
        let reason = the_wanted(":btw:", false).unwrap_err();
        assert!(reason.contains("Carbon"), "{reason}");
        // The refusal of the Carbon names the tap that watches it: the hot
        // string is carried by the tap of the keyboard.
        assert!(reason.contains("tap"), "{reason}");
    }

    /// The queue gives each name once, in the order the loop put them in.
    #[test]
    fn the_queue_gives_each_name_once_and_in_order() {
        let queue = std::sync::Mutex::new(Vec::new());
        assert_eq!(take_from(&queue), Ok(None));
        queue.lock().unwrap().push("^a".to_string());
        queue.lock().unwrap().push("^c".to_string());
        assert_eq!(take_from(&queue), Ok(Some("^a".to_string())));
        assert_eq!(take_from(&queue), Ok(Some("^c".to_string())));
        assert_eq!(take_from(&queue), Ok(None));
    }

    /// The signature and the bits are the ones of the SDK: a bit that is
    /// wrong makes a hotkey of another combination.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_signature_and_the_bits_are_the_ones_of_the_sdk() {
        assert_eq!(super::SIGNATURE_NUMBER, 0x6168_6B00);
        assert_eq!(super::the_bits_of(super::TheModifier::Command), 0x100);
        assert_eq!(super::the_bits_of(super::TheModifier::Shift), 0x200);
        assert_eq!(super::the_bits_of(super::TheModifier::Option), 0x800);
        assert_eq!(super::the_bits_of(super::TheModifier::Control), 0x1000);
    }

    /// macOS hotstrings support `:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`,
    /// BackSpace undo, navigation buffer reset, Command/Control shortcut
    /// filtering, and Unicode/international layout text from CoreGraphics.
    #[test]
    fn macos_hotstrings_match_options_backspace_and_unicode() {
        let mut matcher = crate::hotkeys::HotstringMatcher::new();
        assert!(matcher.register(":btw:"));
        assert!(matcher.register(":C:BTW:"));
        assert!(matcher.register(":?:sig:"));
        assert!(matcher.register("::aça"));
        assert_eq!(matcher.list(), vec![":btw:", ":C:BTW:", ":?:sig:", "::aça"]);

        // Command+B / Control+B shortcuts must NOT enter the hotstring buffer.
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x0B, super::CG_FLAG_COMMAND, "b").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x0B, super::CG_FLAG_CONTROL, "b").is_empty());

        // Word-boundary check: "xbtw" does NOT match `:btw:`, while "btw" after space DOES.
        for ch in ['x', 'b', 't', 'w'] {
            assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0, 0, &ch.to_string()).is_empty());
        }
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x31, 0, " ").is_empty());
        // Typo + BackSpace undo: "bx<BS>tw" -> fires "btw"
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x0B, 0, "b").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x07, 0, "x").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, super::MAC_KEY_BACKSPACE, 0, "").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x11, 0, "t").is_empty());
        // The hotstring waits for its ending character: the way the binary
        // of v2.0.33 does it (`scripts/hook-probes/hs-end.ahk`).
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x0D, 0, "w").is_empty());
        assert_eq!(
            super::mac_feed_key_to_hotstrings(&mut matcher, 0x31, 0, " "),
            vec!["btw ".to_string()]
        );

        // `:?:sig:` fires inside a word ("mysig")
        for ch in ['m', 'y', 's', 'i'] {
            assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0, 0, &ch.to_string()).is_empty());
        }
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0, 0, "g").is_empty());
        assert_eq!(
            super::mac_feed_key_to_hotstrings(&mut matcher, 0x31, 0, " "),
            vec!["sig ".to_string()]
        );

        // Arrow key resets buffer so "aça" works cleanly afterwards (Unicode layout)
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, super::MAC_KEY_LEFT, 0, "").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x00, 0, "a").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x29, 0, "ç").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut matcher, 0x00, 0, "a").is_empty());
        assert_eq!(
            super::mac_feed_key_to_hotstrings(&mut matcher, 0x31, 0, " "),
            vec!["aça ".to_string()]
        );

        // Case-sensitive `:C:BTW:` matches uppercase "BTW" when registered alone
        let mut cs = crate::hotkeys::HotstringMatcher::new();
        assert!(cs.register(":C:BTW:"));
        for ch in ['b', 't', 'w'] {
            assert!(super::mac_feed_key_to_hotstrings(&mut cs, 0, 0, &ch.to_string()).is_empty());
        }
        assert!(super::mac_feed_key_to_hotstrings(&mut cs, 0x31, 0, " ").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut cs, 0x0B, super::CG_FLAG_SHIFT, "B").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut cs, 0x11, super::CG_FLAG_SHIFT, "T").is_empty());
        assert!(super::mac_feed_key_to_hotstrings(&mut cs, 0x0D, super::CG_FLAG_SHIFT, "W").is_empty());
        assert_eq!(
            super::mac_feed_key_to_hotstrings(&mut cs, 0x31, 0, " "),
            vec!["BTW ".to_string()]
        );
    }

    /// macOS `InputHook` event translation and per-key suppression rules.
    #[test]
    fn macos_inputhook_translation_and_capture_rules() {
        let ev_a = super::mac_key_to_hook_event(0x00, true, super::CG_FLAG_SHIFT, "A", false);
        assert_eq!(ev_a.vk, 0x41);
        assert_eq!(ev_a.key_name, "a");
        assert_eq!(ev_a.ch, Some('A'));
        assert_eq!(ev_a.modifiers, "+");
        assert!(ev_a.is_down);

        // Default AHK rules: VisibleText=false suppresses text keys, VisibleNonText=true lets Esc through.
        assert!(super::mac_should_suppress(false, true, &[], true, &ev_a));
        assert!(!super::mac_should_suppress(true, true, &[], true, &ev_a));
        // Key-up for `'a'` uses the remembered `writes_text = true` from key-down so keys never stick.
        let ev_a_up = super::mac_key_to_hook_event(0x00, false, super::CG_FLAG_SHIFT, "", false);
        assert_eq!(ev_a_up.ch, None);
        assert!(super::mac_should_suppress(false, true, &[], true, &ev_a_up));
        assert!(!super::mac_should_suppress(true, false, &[], true, &ev_a_up));

        let ev_esc = super::mac_key_to_hook_event(0x35, true, 0, "", false);
        assert_eq!(ev_esc.key_name, "Escape");
        assert_eq!(ev_esc.ch, None);
        assert!(!super::mac_should_suppress(false, true, &[], false, &ev_esc));
        assert!(super::mac_should_suppress(
            false,
            true,
            &["Escape".to_string()],
            false,
            &ev_esc
        ));
    }

    /// macOS `CGEventTap` keyboard-hook keybindings (`*c`, `~^c`, `a & b`, `^c up`, swap).
    #[test]
    fn macos_hook_hotkeys_cover_wildcards_tilde_combos_and_swap() {
        let mut m = crate::hotkeys::HookHotkeyMatcher::new();
        m.register("*c").unwrap();
        m.register("~^a").unwrap();
        m.register("a & b").unwrap();
        m.register("^z up").unwrap();

        assert_eq!(
            super::mac_modifier_keycode_is_down(0x3B, super::CG_FLAG_CONTROL),
            Some(true)
        );
        assert_eq!(
            super::mac_modifier_keycode_is_down(0x3B, 0),
            Some(false)
        );

        // With swapped=true, Command (0x37) acts as AHK Control (`^`)
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x37, true, true),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x00, true, true),
            (vec!["~^a".to_string()], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x00, false, true),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x08, true, true),
            (vec!["*c".to_string()], true)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x08, false, true),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x06, true, true),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x06, false, true),
            (vec!["^z up".to_string()], true)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x37, false, true),
            (vec![], false)
        );

        // `a & b` combo (0x00 held -> 0x0B pressed)
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x0B, true, false),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x00, true, false),
            (vec![], false)
        );
        assert_eq!(
            super::mac_feed_key_to_hook_hotkeys(&mut m, 0x0B, true, false),
            (vec!["a & b".to_string()], true)
        );
    }
}
