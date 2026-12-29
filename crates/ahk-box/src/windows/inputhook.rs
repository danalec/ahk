//! The hook of the input of the machine.
//!
//! The v2 has the class `InputHook`: it watches the keyboard and the mouse
//! and tells the script which key went down and which came up. The way of
//! it on Windows is the low-level hook of the machine: `SetWindowsHookExW`
//! with `WH_KEYBOARD_LL` and `WH_MOUSE_LL`.
//!
//! The hook is called in the thread that pumps the messages of the
//! machine, and the thread of the hotkeys is the one that is always in
//! `GetMessageW`: so the install and the give-back are messages of the
//! window of the hotkeys, and the procedure of that window does them.
//!
//! The names of the keys are the names of the v2, and they are the names
//! that the tree uses on the box: "Enter", "Escape", "LControl", "a", and
//! the rest. The mouse answers "LButton", "RButton", "MButton",
//! "XButton1", "XButton2" and the wheel "WheelUp" and the rest -- the same
//! names that the hook of the box gives.

use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use ahk::desktop::InputHookEvent;
use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, HHOOK, HOOKPROC, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLMHF_INJECTED,
    MSLLHOOKSTRUCT, SendMessageW, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;

// Dynamic `user32.dll` resolution for the four hook/translation calls so the
// PE import table stays strictly within the measured Windows XP SP3 / XP x64
// floor (`scripts/xp/floor-xp-*.txt`) while working on every Windows version.

type SetWindowsHookExWFn =
    unsafe extern "system" fn(i32, HOOKPROC, HINSTANCE, u32) -> HHOOK;
type UnhookWindowsHookExFn = unsafe extern "system" fn(HHOOK) -> i32;
type CallNextHookExFn = unsafe extern "system" fn(HHOOK, i32, WPARAM, LPARAM) -> LRESULT;
type ToUnicodeExFn = unsafe extern "system" fn(
    u32,
    u32,
    *const u8,
    *mut u16,
    i32,
    u32,
    *mut core::ffi::c_void,
) -> i32;

unsafe fn dyn_set_windows_hook_ex(
    id_hook: i32,
    lpfn: HOOKPROC,
    hmod: HINSTANCE,
    thread_id: u32,
) -> HHOOK {
    static FN: OnceLock<Option<SetWindowsHookExWFn>> = OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "SetWindowsHookExW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, SetWindowsHookExWFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(id_hook, lpfn, hmod, thread_id) },
        None => std::ptr::null_mut(),
    }
}

unsafe fn dyn_unhook_windows_hook_ex(hhk: HHOOK) -> i32 {
    static FN: OnceLock<Option<UnhookWindowsHookExFn>> = OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "UnhookWindowsHookEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, UnhookWindowsHookExFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(hhk) },
        None => 0,
    }
}

unsafe fn dyn_call_next_hook_ex(
    hhk: HHOOK,
    n_code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    static FN: OnceLock<Option<CallNextHookExFn>> = OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "CallNextHookEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, CallNextHookExFn>(p) })
    });
    match f {
        Some(func) => unsafe { func(hhk, n_code, wparam, lparam) },
        None => 0,
    }
}

unsafe fn dyn_to_unicode_ex(
    wvirt_key: u32,
    wscan_code: u32,
    lp_key_state: *const u8,
    pwsz_buff: *mut u16,
    cch_buff: i32,
    wflags: u32,
    dwhkl: *mut core::ffi::c_void,
) -> i32 {
    static FN: OnceLock<Option<ToUnicodeExFn>> = OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("user32.dll", "ToUnicodeEx")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, ToUnicodeExFn>(p) })
    });
    match f {
        Some(func) => unsafe {
            func(
                wvirt_key,
                wscan_code,
                lp_key_state,
                pwsz_buff,
                cch_buff,
                wflags,
                dwhkl,
            )
        },
        None => 0,
    }
}

/// The state of the hook of the input.
#[derive(Debug)]
pub struct TheState {
    /// The hook of the keyboard, when it is installed.
    ///
    /// The handle is a number and not a pointer: the pointer of the
    /// machine is not `Send`, and the state travels to the thread of the
    /// machine.
    pub keyboard: Option<usize>,
    /// The hook of the mouse, when it is installed.
    pub mouse: Option<usize>,
    /// The events that the machine gave and that the script did not read.
    pub events: Vec<InputHookEvent>,
    /// The state of the keys of the machine, for the character of a key.
    pub keys: [u8; 256],
    /// The keys that write text, by their virtual key.
    ///
    /// The character of a key is the empty text when the key comes up, so
    /// the rule of the capture cannot ask the event: it asks this.
    pub writes_text: [bool; 256],
    /// The modifiers that are down, and the side of each of them.
    pub modifiers: TheModifiers,
    /// Whether the keys that write text are seen by the window that has the
    /// focus.
    ///
    /// The official of v2.0.33 captures them: the window does not see the
    /// key, and the script does.
    pub visible_text: bool,
    /// Whether the keys that do not write text are seen by the window that
    /// has the focus.
    pub visible_non_text: bool,
    /// The keys that the `KeyOpt` of the script suppresses, the names of
    /// them separated by a comma.
    pub suppressed: String,
    /// Whether an `InputHook` object is actively consuming keyboard events.
    pub input_hook_keyboard: bool,
    /// Whether an `InputHook` object is actively consuming mouse events.
    pub input_hook_mouse: bool,
    /// Registered hotstrings watched on the same `WH_KEYBOARD_LL` hook.
    pub hotstrings: crate::hotkeys::HotstringMatcher,
    /// The window that had the focus when the hotstrings saw the last key
    /// that wrote a character: what was typed is forgotten when it is
    /// another one, the way the reference does it.
    pub foreground_of_the_hotstrings: usize,
    /// Registered keyboard-hook keybindings (`*a`, `~^c`, `$a`, `^a up`, `a & b`, `<^a`, `>^a`).
    pub hook_hotkeys: crate::hotkeys::HookHotkeyMatcher,
    /// Physical down state per VK tracked by `WH_KEYBOARD_LL` / `WH_MOUSE_LL`.
    pub physical_down: [bool; 256],
    /// Immediately prior physical key name (`A_PriorKey`).
    pub prior_key: String,
    /// Most recent physical key name observed by hooks (shifts into `prior_key`).
    pub last_event_key: String,
    /// Explicit hook installation requested via `InstallKeybdHook` / `#InstallKeybdHook`.
    pub explicit_kb: bool,
    /// Explicit hook installation requested via `InstallMouseHook` / `#InstallMouseHook`.
    pub explicit_mouse: bool,
    /// Lock enforcement from `SetCapsLockState`/`SetNumLockState`/`SetScrollLockState` (`AlwaysOn`/`AlwaysOff`).
    pub always_locks: [Option<bool>; 3],
    /// The reason of the failure of the last install, when it failed.
    pub failure: Option<String>,
}

impl Default for TheState {
    fn default() -> Self {
        Self {
            keyboard: None,
            mouse: None,
            events: Vec::new(),
            keys: [0; 256],
            writes_text: [false; 256],
            modifiers: TheModifiers::default(),
            visible_text: false,
            visible_non_text: false,
            suppressed: String::new(),
            input_hook_keyboard: false,
            input_hook_mouse: false,
            hotstrings: crate::hotkeys::HotstringMatcher::new(),
            foreground_of_the_hotstrings: 0,
            hook_hotkeys: crate::hotkeys::HookHotkeyMatcher::new(),
            physical_down: [false; 256],
            prior_key: String::new(),
            last_event_key: String::new(),
            explicit_kb: false,
            explicit_mouse: false,
            always_locks: [None; 3],
            failure: None,
        }
    }
}

/// The modifiers that are down.
///
/// The side of each of them is what the prefix of the event says: `<^` is
/// the control of the left, and `>^` is the one of the right.
#[derive(Debug, Default, Clone, Copy)]
pub struct TheModifiers {
    pub left_ctrl: bool,
    pub right_ctrl: bool,
    pub left_shift: bool,
    pub right_shift: bool,
    pub left_alt: bool,
    pub right_alt: bool,
    pub left_win: bool,
    pub right_win: bool,
}

impl TheModifiers {
    /// The prefix of the modifiers, the way the v2 spells it.
    ///
    /// The control comes first, then the shift, the alt and the win: the
    /// order is the one of the v2, and it is the same that the hook of the
    /// box gives.
    pub fn the_prefix(&self) -> String {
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
}

/// The hook of the input and the wait of it.
pub struct TheHook {
    state: Mutex<TheState>,
    signal: Condvar,
}

impl Default for TheHook {
    fn default() -> Self {
        Self {
            state: Mutex::new(TheState::default()),
            signal: Condvar::new(),
        }
    }
}

static THE_HOOK: OnceLock<TheHook> = OnceLock::new();

/// The hook of the input of the machine.
///
/// The state is shared by the threads of the machine: the thread that
/// pumps the messages installs the hook and receives the events of it, and
/// the thread of the script reads them.
pub fn the_hook() -> &'static TheHook {
    THE_HOOK.get_or_init(TheHook::default)
}

/// The name of a key of the machine, the way the v2 spells it.
///
/// The names are the names of the v2: "Enter", "Escape", "LControl",
/// "BackSpace", "F1", "Space" and the rest. A key that the table does not
/// carry is named by its scan code, the way the v1 names it: "sc01E".
const THE_NAMES_OF_THE_KEYS: &[(u16, &str)] = &[
    (0x08, "BackSpace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x12, "Alt"),
    (0x14, "CapsLock"),
    (0x1B, "Escape"),
    (0x20, "Space"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2C, "PrintScreen"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x5B, "LWin"),
    (0x5C, "RWin"),
    (0x90, "NumLock"),
    (0x91, "ScrollLock"),
    (0xA0, "LShift"),
    (0xA1, "RShift"),
    (0xA2, "LControl"),
    (0xA3, "RControl"),
    (0xA4, "LAlt"),
    (0xA5, "RAlt"),
];

/// The name of a key, from its virtual key.
///
/// A letter is its own name, a number is its own name, and a key of the
/// machine that the table does not carry is named by its scan code.
pub fn the_name_of_a_key(vk: u16, scan: u16) -> String {
    the_name_of_a_key_with(vk, scan, false)
}

/// The name of a key, from its virtual key and from the flags of the hook.
///
/// The enter of the number pad is the enter of the machine (`VK_RETURN`), and
/// the flag `LLKHF_EXTENDED` is what says that it came from the pad: the v2
/// names that one "NumpadEnter", and the hook of the box tells them apart
/// the same way.
pub fn the_name_of_a_key_with(vk: u16, scan: u16, extended: bool) -> String {
    if vk == 0x0D && extended {
        return "NumpadEnter".to_string();
    }
    if let Some((_, name)) = THE_NAMES_OF_THE_KEYS.iter().find(|(code, _)| *code == vk) {
        return (*name).to_string();
    }
    if (0x30..=0x39).contains(&vk) {
        // The row of the numbers: the name of the key is the number.
        let digit = (b'0' as u16 + (vk - 0x30)) as u8 as char;
        return digit.to_string();
    }
    if (0x41..=0x5A).contains(&vk) {
        // The letter: the name of it is the letter itself, in lower case.
        let letter = (vk as u8) as char;
        return letter.to_ascii_lowercase().to_string();
    }
    if (0x60..=0x69).contains(&vk) {
        // The number pad: the v2 names them "Numpad0" and the rest.
        return format!("Numpad{}", vk - 0x60);
    }
    if (0x70..=0x87).contains(&vk) {
        // The function keys: from the F1 to the F24.
        return format!("F{}", vk - 0x6F);
    }
    match vk {
        0x6A => "NumpadMultiply".to_string(),
        0x6B => "NumpadAdd".to_string(),
        0x6D => "NumpadSubtract".to_string(),
        0x6E => "NumpadDot".to_string(),
        0x6F => "NumpadDivide".to_string(),
        0x10 => "Shift".to_string(),
        0x11 => "Ctrl".to_string(),
        0x13 => "Pause".to_string(),
        0x7B => "NumpadEnter".to_string(),
        _ => format!("sc{scan:03X}"),
    }
}

/// The character of a key, when it has one.
///
/// The machine translates the key with the state of the keyboard: the
/// state is the one that the hook keeps, and the shift of it is in it.
fn the_character_of_a_key(vk: u16, scan: u16, keys: &[u8; 256]) -> Option<char> {
    let state = *keys;
    let mut buffer = [0u16; 4];
    // The translation can change the state of the dead keys of the
    // machine, and the state of the hook is not changed by it.
    let count = unsafe {
        dyn_to_unicode_ex(
            vk as u32,
            scan as u32,
            state.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            0,
            std::ptr::null_mut(),
        )
    };
    if count <= 0 {
        return None;
    }
    char::from_u32(buffer[0] as u32)
}

fn lock_slot_of(vk: u16) -> Option<usize> {
    match vk {
        0x14 => Some(0), // CapsLock
        0x90 => Some(1), // NumLock
        0x91 => Some(2), // ScrollLock
        _ => None,
    }
}

fn dispatch_hook_hotkey_candidates(
    state: &mut MutexGuard<'_, TheState>,
    key_name: &str,
    vk: u16,
    is_down: bool,
) -> (Vec<String>, Vec<String>, bool, bool) {
    if state.hook_hotkeys.is_empty() {
        return (Vec::new(), Vec::new(), false, false);
    }
    let (candidates, orphan_up) = state.hook_hotkeys.feed_key_candidates(key_name, vk, is_down);
    let any_hotif = candidates.iter().any(|(_, has_hotif, _)| *has_hotif);
    if any_hotif {
        let names: Vec<String> = candidates.into_iter().map(|(n, _, _)| n).collect();
        return (Vec::new(), names, false, orphan_up);
    }
    let mut fired = Vec::with_capacity(candidates.len());
    let mut suppress = false;
    for (name, _, tilde) in candidates {
        fired.push(name);
        if !tilde {
            suppress = true;
        }
    }
    if is_down && suppress {
        state.hook_hotkeys.mark_suppressed_down(key_name);
    }
    (fired, Vec::new(), suppress, orphan_up)
}

/// The event of a key, put in the queue of the hook.
///
/// The state of the key is kept, the modifiers are followed, and the
/// character is the one that the machine translates.
fn the_event_of_a_key(
    vk: u16,
    scan: u16,
    is_down: bool,
    extended: bool,
    is_physical: bool,
) -> (Option<InputHookEvent>, bool) {
    let hook = the_hook();
    let Ok(mut state) = hook.state.lock() else {
        return (None, false);
    };
    let vk_slot = usize::from(vk);
    if vk_slot < state.keys.len() {
        state.keys[vk_slot] = if is_down { 0x80 } else { 0 };
    }
    let is_repeat = is_down
        && is_physical
        && state.physical_down.get(vk_slot).copied().unwrap_or(false);
    if is_physical {
        if vk_slot < state.physical_down.len() {
            state.physical_down[vk_slot] = is_down;
        }
        match vk {
            0xA0 | 0xA1 => {
                state.physical_down[0x10] = state.physical_down[0xA0] || state.physical_down[0xA1];
            }
            0xA2 | 0xA3 => {
                state.physical_down[0x11] = state.physical_down[0xA2] || state.physical_down[0xA3];
            }
            0xA4 | 0xA5 => {
                state.physical_down[0x12] = state.physical_down[0xA4] || state.physical_down[0xA5];
            }
            _ => {}
        }
    }
    match vk {
        0xA2 => state.modifiers.left_ctrl = is_down,
        0xA3 => state.modifiers.right_ctrl = is_down,
        0xA0 => state.modifiers.left_shift = is_down,
        0xA1 => state.modifiers.right_shift = is_down,
        0xA4 => state.modifiers.left_alt = is_down,
        0xA5 => state.modifiers.right_alt = is_down,
        0x5B => state.modifiers.left_win = is_down,
        0x5C => state.modifiers.right_win = is_down,
        _ => {}
    }
    // Keep generic VK_SHIFT / VK_CONTROL / VK_MENU in sync so `ToUnicodeEx`
    // translates shifted letters (e.g. for `:C:BTW:` hotstrings and InputHook).
    state.keys[0x10] = if state.modifiers.left_shift || state.modifiers.right_shift {
        0x80
    } else {
        0
    };
    state.keys[0x11] = if state.modifiers.left_ctrl || state.modifiers.right_ctrl {
        0x80
    } else {
        0
    };
    state.keys[0x12] = if state.modifiers.left_alt || state.modifiers.right_alt {
        0x80
    } else {
        0
    };
    let character = if is_down {
        let character = the_character_of_a_key(vk, scan, &state.keys);
        // The key writes text or it does not, and the answer is kept: the
        // key coming up has no character of its own, and the rule of the
        // capture asks the key, not the event.
        if vk_slot < state.writes_text.len() {
            state.writes_text[vk_slot] = character.is_some();
        }
        character
    } else {
        None
    };
    let key_name = the_name_of_a_key_with(vk, scan, extended);
    if is_physical && !is_repeat {
        state.prior_key = core::mem::replace(&mut state.last_event_key, key_name.clone());
    }
    let event = InputHookEvent {
        vk,
        sc: scan,
        key_name: key_name.clone(),
        ch: character,
        is_down,
        modifiers: state.modifiers.the_prefix(),
    };
    let (fired_hook_hotkeys, hotif_candidates, suppress_direct, orphan_up) =
        dispatch_hook_hotkey_candidates(&mut state, &event.key_name, vk, is_down);
    let always_suppress_lock = lock_slot_of(vk).is_some_and(|i| state.always_locks[i].is_some());
    // The key that fires a hotstring is taken away from the window when the
    // hotstring wants it so: the answer is made while the state is held.
    let mut key_is_taken = suppress_direct || orphan_up || always_suppress_lock;
    let fired_hotstring = if is_down
        && !state.hotstrings.is_empty()
        && !suppress_direct
        && hotif_candidates.is_empty()
    {
        let fired = the_hotstring_sees_the_key(&mut state, vk, character);
        if fired.is_some() {
            key_is_taken = state.hotstrings.takes_the_final_key();
        }
        fired
    } else {
        None
    };
    let notify_input_hook = state.input_hook_keyboard;
    if notify_input_hook {
        state.events.push(event.clone());
    }
    let win_or_alt_down = state.modifiers.left_win
        || state.modifiers.right_win
        || state.modifiers.left_alt
        || state.modifiers.right_alt;
    let ctrl_down = state.modifiers.left_ctrl || state.modifiers.right_ctrl;
    drop(state);
    let mut suppressed_by_hotif = false;
    if !hotif_candidates.is_empty()
        && let Some((matched, suppress_hotif)) = super::hotkeys::eval_hotif_sync(hotif_candidates, 200)
    {
        if is_down && suppress_hotif
            && let Ok(mut guard) = hook.state.lock()
        {
            guard.hook_hotkeys.mark_suppressed_down(&key_name);
        }
        suppressed_by_hotif = suppress_hotif;
        key_is_taken |= suppress_hotif;
        super::hotkeys::push_fired(matched);
    }
    let suppressed_hotkey_down =
        is_down && !matches!(vk, 0x5B | 0x5C | 0xA4 | 0xA5) && (suppress_direct || suppressed_by_hotif);
    if suppressed_hotkey_down && win_or_alt_down {
        let (raw_vk, raw_sc) = ahk::settings::menu_mask_key();
        let (mask_vk, mask_sc) =
            super::keyboard::effective_menu_mask_key(raw_vk, raw_sc, ctrl_down);
        super::keyboard::send_menu_mask_key(mask_vk, mask_sc);
    }
    if let Some(fired) = fired_hotstring {
        super::hotkeys::push_fired(fired);
    }
    for matched in fired_hook_hotkeys {
        super::hotkeys::push_fired(matched);
    }
    if notify_input_hook {
        // The script waits for the event: the wait ends here.
        hook.signal.notify_all();
        (Some(event), key_is_taken)
    } else {
        (None, key_is_taken)
    }
}

/// Give a key that went down to the hotstrings, and answer the one that
/// fired on it.
///
/// The rule is the one of the reference (`hook.cpp`, `LowLevelKeyParser` and
/// `CollectHotstring`): the hotstrings see a key when it writes a character
/// and no modifier but Shift is down -- Ctrl and Alt together are the
/// AltGr of a layout, and they write characters; a Backspace with no
/// modifier takes the last character back; the keys that navigate in a
/// text, `Left` to `End`, empty what was typed; and what was typed is
/// forgotten when the window that has the focus is another one than before.
fn the_hotstring_sees_the_key(
    state: &mut MutexGuard<'_, TheState>,
    vk: u16,
    character: Option<char>,
) -> Option<String> {
    let modifiers = state.modifiers;
    let ctrl = modifiers.left_ctrl || modifiers.right_ctrl;
    let alt = modifiers.left_alt || modifiers.right_alt;
    let shift = modifiers.left_shift || modifiers.right_shift;
    if modifiers.left_win || modifiers.right_win || ((ctrl || alt) && !(ctrl && alt)) {
        return None;
    }
    if vk == 0x08 {
        if !ctrl && !alt && !shift && !modifiers.left_win && !modifiers.right_win {
            state.hotstrings.feed_backspace();
        }
        return None;
    }
    let foreground = unsafe { GetForegroundWindow() } as usize;
    if state.foreground_of_the_hotstrings != foreground {
        state.foreground_of_the_hotstrings = foreground;
        state.hotstrings.reset_buffer();
    }
    if (0x21..=0x28).contains(&vk) {
        state.hotstrings.reset_buffer();
        return None;
    }
    let character = character?;
    let normalized = if character == '\r' { '\n' } else { character };
    if normalized.is_control() && normalized != '\t' && normalized != '\n' {
        return None;
    }
    state.hotstrings.feed_char(normalized)
}

/// The event of a button of the mouse, put in the queue of the hook.
///
/// The names are the names of the v1 and of the v2: "LButton",
/// "RButton", "MButton", "XButton1" and "XButton2" -- the same names that
/// the hook of the box gives.
fn the_event_of_a_button(vk: u16, name: &str, is_down: bool, is_physical: bool) -> bool {
    let hook = the_hook();
    let Ok(mut state) = hook.state.lock() else {
        return false;
    };
    let wheel = crate::hotkeys::is_wheel_key(&name.to_ascii_lowercase());
    if is_physical && (vk as usize) < state.physical_down.len() {
        if !wheel {
            state.physical_down[vk as usize] = is_down;
        }
        state.prior_key = core::mem::replace(&mut state.last_event_key, name.to_string());
    }
    let (fired_hook_hotkeys, hotif_candidates, suppress_direct, orphan_up) =
        dispatch_hook_hotkey_candidates(&mut state, name, vk, is_down);
    let mut suppress_hotkey = suppress_direct || orphan_up;
    let notify_mouse = state.input_hook_mouse;
    if notify_mouse {
        let event = InputHookEvent {
            vk,
            sc: vk,
            key_name: name.to_string(),
            ch: None,
            is_down,
            modifiers: state.modifiers.the_prefix(),
        };
        state.events.push(event);
    }
    let win_or_alt_down = state.modifiers.left_win
        || state.modifiers.right_win
        || state.modifiers.left_alt
        || state.modifiers.right_alt;
    let ctrl_down = state.modifiers.left_ctrl || state.modifiers.right_ctrl;
    drop(state);
    let mut suppressed_by_hotif = false;
    if !hotif_candidates.is_empty()
        && let Some((matched, suppress_hotif)) = super::hotkeys::eval_hotif_sync(hotif_candidates, 200)
    {
        if is_down && suppress_hotif && !wheel
            && let Ok(mut guard) = hook.state.lock()
        {
            guard.hook_hotkeys.mark_suppressed_down(name);
        }
        suppressed_by_hotif = suppress_hotif;
        suppress_hotkey |= suppress_hotif;
        super::hotkeys::push_fired(matched);
    }
    if is_down && !wheel && (suppress_direct || suppressed_by_hotif) && win_or_alt_down {
        let (raw_vk, raw_sc) = ahk::settings::menu_mask_key();
        let (mask_vk, mask_sc) =
            super::keyboard::effective_menu_mask_key(raw_vk, raw_sc, ctrl_down);
        super::keyboard::send_menu_mask_key(mask_vk, mask_sc);
    }
    for matched in fired_hook_hotkeys {
        super::hotkeys::push_fired(matched);
    }
    if notify_mouse {
        hook.signal.notify_all();
    }
    suppress_hotkey
}

/// The mask of the modifiers of the machine, the way `RegisterHotKey` wants
/// them.
fn the_mask_of_the_modifiers(modifiers: &TheModifiers) -> u32 {
    let mut mask = 0;
    if modifiers.left_ctrl || modifiers.right_ctrl {
        mask |= MOD_CONTROL;
    }
    if modifiers.left_shift || modifiers.right_shift {
        mask |= MOD_SHIFT;
    }
    if modifiers.left_alt || modifiers.right_alt {
        mask |= MOD_ALT;
    }
    if modifiers.left_win || modifiers.right_win {
        mask |= MOD_WIN;
    }
    mask
}

/// Whether a key writes text.
///
/// The character of a key is the empty text when the key comes up, so the
/// rule of the capture asks the key: the answer is kept when the key goes
/// down.
pub fn the_key_writes_text(vk: u16) -> bool {
    let hook = the_hook();
    let Ok(state) = hook.state.lock() else {
        return false;
    };
    state.writes_text.get(usize::from(vk)).copied().unwrap_or(false)
}

/// Whether the key of an event is taken away from the window that has the
/// focus.
///
/// The official of v2.0.33 captures the keys: the window does not see them,
/// and the script does. The two rules are the property `VisibleText` and the
/// property `VisibleNonText` of the `InputHook`.
///
/// **A key that is a hotkey of the script is never taken away.** The hotkey
/// of the machine is fired by the system, and a key that the hook takes
/// away never reaches it.
fn the_key_is_captured(
    event: &InputHookEvent,
    writes_text: bool,
    visible_text: bool,
    visible_non_text: bool,
    suppressed: &str,
) -> bool {
    // The `KeyOpt` of the script says that the key is not passed to the
    // window that has the focus, whatever the two rules say.
    if !suppressed.is_empty()
        && suppressed
            .split(',')
            .any(|name| name.trim() == event.key_name.to_lowercase())
    {
        return true;
    }
    let visible = if writes_text {
        visible_text
    } else {
        visible_non_text
    };
    if visible {
        return false;
    }
    !super::hotkeys::the_key_is_a_hotkey(event.vk, the_mask_of_the_modifiers(&the_modifiers_of()))
}

/// The modifiers that are down, for the comparison with a hotkey.
fn the_modifiers_of() -> TheModifiers {
    the_hook()
        .state
        .lock()
        .map(|state| state.modifiers)
        .unwrap_or_default()
}

/// The procedure of the hook of the keyboard.
///
/// The machine calls it in the thread that pumps the messages of the
/// session, and the event of the key goes in the queue of the hook.
unsafe extern "system" fn the_hook_of_the_keyboard(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let message = wparam as u32;
        let is_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let is_up = message == WM_KEYUP || message == WM_SYSKEYUP;
        if is_down || is_up {
            let structure = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            // An artificial event is judged by its mark and not by the fact
            // that it is artificial: the official of v2.0.33 -- and the
            // tree with it -- does not see the keys that a script of the
            // tree or of the official sends at the level zero, and it sees
            // the keys that a program with no mark injects. Measured on the
            // binary of the v2.0.33 (`target/probes/win/hook-run.py` and
            // `hook-pair.py`): the hotstring and the hook hotkey of a script
            // of the official fire on the keys that Python injects, and do
            // not fire on the keys that another script of the official
            // sends. The tree ignored every artificial event before.
            let ignored = structure.flags & LLKHF_INJECTED != 0
                && super::keyboard::the_mark_is_ignored(structure.dwExtraInfo);
            let is_physical = (structure.flags & LLKHF_INJECTED) == 0;
                if !ignored {
                    let (event, key_is_taken) = the_event_of_a_key(
                        structure.vkCode as u16,
                        structure.scanCode as u16,
                        is_down,
                        structure.flags & LLKHF_EXTENDED != 0,
                        is_physical,
                    );
                    if key_is_taken {
                        return 1;
                    }
                if let Some(event) = event {
                    let (visible_text, visible_non_text, suppressed) = the_visibility_now();
                    // The key is judged by the key: the character of a key
                    // that comes up is the empty text, and the rule of the
                    // capture must not answer differently for the going up
                    // and the coming down of it.
                    let writes_text = the_key_writes_text(event.vk);
                    if the_key_is_captured(
                        &event,
                        writes_text,
                        visible_text,
                        visible_non_text,
                        &suppressed,
                    ) {
                        // The key is taken away: the window that has the
                        // focus does not see it, and the script does.
                        return 1;
                    }
                }
            }
        }
    }
    unsafe { dyn_call_next_hook_ex(std::ptr::null_mut(), code, wparam, lparam) }
}

/// The procedure of the hook of the mouse.
unsafe extern "system" fn the_hook_of_the_mouse(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let message = wparam as u32;
        let structure = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let button = match message {
            WM_LBUTTONDOWN => Some((0x01u16, "LButton", true)),
            WM_LBUTTONUP => Some((0x01u16, "LButton", false)),
            WM_RBUTTONDOWN => Some((0x02u16, "RButton", true)),
            WM_RBUTTONUP => Some((0x02u16, "RButton", false)),
            WM_MBUTTONDOWN => Some((0x04u16, "MButton", true)),
            WM_MBUTTONUP => Some((0x04u16, "MButton", false)),
            WM_XBUTTONDOWN | WM_XBUTTONUP => {
                let which = if structure.mouseData >> 16 == 1 { 0x05 } else { 0x06 };
                let name = if which == 0x05 { "XButton1" } else { "XButton2" };
                Some((which, name, message == WM_XBUTTONDOWN))
            }
            WM_MOUSEWHEEL => {
                let delta = (structure.mouseData >> 16) as i16;
                if delta > 0 {
                    Some((0x9Fu16, "WheelUp", true))
                } else if delta < 0 {
                    Some((0x9Eu16, "WheelDown", true))
                } else {
                    None
                }
            }
            WM_MOUSEHWHEEL => {
                let delta = (structure.mouseData >> 16) as i16;
                if delta > 0 {
                    Some((0x9Du16, "WheelRight", true))
                } else if delta < 0 {
                    Some((0x9Cu16, "WheelLeft", true))
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some((vk, name, is_down)) = button {
            // The click of a program is judged by its mark, the way a key
            // is: the clicks that the tree and the official send are not
            // seen, and the ones that another program injects are seen.
            let ignored = structure.flags & LLMHF_INJECTED != 0
                && super::keyboard::the_mark_is_ignored(structure.dwExtraInfo);
            let is_physical = (structure.flags & LLMHF_INJECTED) == 0;
            if !ignored && the_event_of_a_button(vk, name, is_down, is_physical) {
                return 1;
            }
        }
    }
    unsafe { dyn_call_next_hook_ex(std::ptr::null_mut(), code, wparam, lparam) }
}

/// The rules of the capture that the hook has now: the keys that write
/// text, and the keys that do not, are seen by the window that has the
/// focus, and the keys that the `KeyOpt` of the script suppresses.
pub fn the_visibility_now() -> (bool, bool, String) {
    let hook = the_hook();
    let Ok(state) = hook.state.lock() else {
        return (false, false, String::new());
    };
    (
        state.visible_text,
        state.visible_non_text,
        state.suppressed.clone(),
    )
}

/// The rules of the capture: the keys that write text, and the keys that do
/// not, are seen by the window that has the focus.
///
/// The official of v2.0.33 captures the keys: the window does not see them,
/// and the script does. The property `VisibleText` and the property
/// `VisibleNonText` of the `InputHook` are the two rules.
pub fn the_capture_is_set(
    visible_text: bool,
    visible_non_text: bool,
    suppressed: &str,
) -> Result<(), String> {
    let hook = the_hook();
    let mut state = hook
        .state
        .lock()
        .map_err(|_| "the machine is busy.".to_string())?;
    state.visible_text = visible_text;
    state.visible_non_text = visible_non_text;
    state.suppressed = suppressed.to_lowercase();
    Ok(())
}

/// The hook of the keyboard is installed, in the thread that pumps the
/// messages of the machine.
///
/// The hook belongs to the thread that installs it: the machine calls the
/// procedure of it in that thread, and the thread has to pump the messages
/// for the events to arrive.
pub fn the_hook_is_installed(keyboard: bool, mouse: bool) -> Result<(), String> {
    let hook = the_hook();
    let mut state = hook
        .state
        .lock()
        .map_err(|_| "the machine is busy.".to_string())?;
    state.failure = None;
    if keyboard && state.keyboard.is_none() {
        let module: HINSTANCE = unsafe { GetModuleHandleW(std::ptr::null()) };
        let installed = unsafe {
            dyn_set_windows_hook_ex(WH_KEYBOARD_LL, Some(the_hook_of_the_keyboard), module, 0)
        };
        if installed.is_null() {
            let reason = "the machine did not give the hook of the keyboard.".to_string();
            state.failure = Some(reason.clone());
            return Err(reason);
        }
        state.keyboard = Some(installed as usize);
    }
    if mouse && state.mouse.is_none() {
        let module: HINSTANCE = unsafe { GetModuleHandleW(std::ptr::null()) };
        let installed =
            unsafe { dyn_set_windows_hook_ex(WH_MOUSE_LL, Some(the_hook_of_the_mouse), module, 0) };
        if installed.is_null() {
            let reason = "the machine did not give the hook of the mouse.".to_string();
            state.failure = Some(reason.clone());
            return Err(reason);
        }
        state.mouse = Some(installed as usize);
    }
    Ok(())
}

/// The hook of the input is installed by the script.
///
/// The hook belongs to the thread that pumps the messages of the machine,
/// and the thread of the hotkeys is that one: so the question goes to the
/// window of the hotkeys, and the procedure of it installs the hook. The
/// answer is the error of the machine, or zero when the machine gave it.
pub fn install(shared: &super::hotkeys::TheShared, keyboard: bool, mouse: bool) -> Result<(), String> {
    let window = super::hotkeys::the_window_of_the_hotkeys(shared)?;
    let mut wanted = 0u32;
    if keyboard {
        wanted |= 1;
    }
    if mouse {
        wanted |= 2;
    }
    let answer =
        unsafe { SendMessageW(window, super::hotkeys::THE_INSTALL_OF_A_HOOK, wanted as WPARAM, 0) };
    if answer != 0 {
        let reason = the_failure();
        return Err(reason.unwrap_or_else(|| "the machine did not give the hook.".to_string()));
    }
    if (keyboard || mouse)
        && let Ok(mut state) = the_hook().state.lock()
    {
        if keyboard {
            state.input_hook_keyboard = true;
        }
        if mouse {
            state.input_hook_mouse = true;
        }
    }
    Ok(())
}

/// Register a hotstring on Windows using the shared `WH_KEYBOARD_LL` hook.
pub fn register_hotstring(shared: &super::hotkeys::TheShared, name: &str) -> Result<String, String> {
    let window = super::hotkeys::the_window_of_the_hotkeys(shared)?;
    let answer = unsafe { SendMessageW(window, super::hotkeys::THE_INSTALL_OF_A_HOOK, 1, 0) };
    if answer != 0 {
        let reason = the_failure();
        return Err(
            reason.unwrap_or_else(|| "the machine did not give the keyboard hook for hotstrings.".to_string())
        );
    }
    let mut state = the_hook()
        .state
        .lock()
        .map_err(|_| "the machine is busy.".to_string())?;
    state.hotstrings.register(name);
    Ok(name.to_string())
}

/// Unregister a hotstring on Windows and release the keyboard hook if nothing
/// else needs it.
pub fn unregister_hotstring(
    shared: &super::hotkeys::TheShared,
    name: &str,
) -> Result<String, String> {
    let (removed, should_unhook) = {
        let mut state = the_hook()
            .state
            .lock()
            .map_err(|_| "the machine is busy.".to_string())?;
        let removed = state.hotstrings.unregister(name);
        let should_unhook = removed
            && state.hotstrings.is_empty()
            && state.hook_hotkeys.is_empty()
            && !state.input_hook_keyboard
            && !state.input_hook_mouse
            && !state.explicit_kb
            && !state.explicit_mouse;
        (removed, should_unhook)
    };
    if !removed {
        return Err(format!("the machine has no hotstring named {name}."));
    }
    if should_unhook {
        let _ = uninstall(shared);
    }
    Ok(name.to_string())
}

/// Register a keyboard-hook keybinding on Windows (`*a`, `~^c`, `$a`, `^a up`,
/// `a & b`, `<^a`, `>^a`) using the shared `WH_KEYBOARD_LL` hook.
pub fn register_hook_hotkey(shared: &super::hotkeys::TheShared, name: &str) -> Result<String, String> {
    register_hook_hotkey_ex(shared, name, false)
}

/// Register a keyboard-hook keybinding on Windows with explicit `#HotIf` flag.
pub fn register_hook_hotkey_ex(
    shared: &super::hotkeys::TheShared,
    name: &str,
    has_hotif: bool,
) -> Result<String, String> {
    let window = super::hotkeys::the_window_of_the_hotkeys(shared)?;
    let needs_mouse = crate::hotkeys::HookHotkeyMatcher::needs_mouse_hook(name);
    let wanted: WPARAM = if needs_mouse { 3 } else { 1 };
    let answer = unsafe { SendMessageW(window, super::hotkeys::THE_INSTALL_OF_A_HOOK, wanted, 0) };
    if answer != 0 {
        let reason = the_failure();
        return Err(
            reason.unwrap_or_else(|| "the machine did not give the keyboard hook for hotkeys.".to_string())
        );
    }
    let mut state = the_hook()
        .state
        .lock()
        .map_err(|_| "the machine is busy.".to_string())?;
    state.hook_hotkeys.register_with_hotif(name, has_hotif)?;
    Ok(name.to_string())
}

/// Explicitly install or uninstall `WH_KEYBOARD_LL` / `WH_MOUSE_LL` (`InstallKeybdHook` / `InstallMouseHook`).
pub fn install_explicit_hook(
    shared: &super::hotkeys::TheShared,
    keyboard: bool,
    install: bool,
    force: bool,
) -> Result<(), String> {
    let window = super::hotkeys::the_window_of_the_hotkeys(shared)?;
    if install {
        if let Ok(mut state) = the_hook().state.lock() {
            if keyboard {
                state.explicit_kb = true;
                if force && let Some(handle) = state.keyboard.take() {
                    unsafe { dyn_unhook_windows_hook_ex(handle as HHOOK) };
                }
            } else {
                state.explicit_mouse = true;
                if force && let Some(handle) = state.mouse.take() {
                    unsafe { dyn_unhook_windows_hook_ex(handle as HHOOK) };
                }
            }
        }
        let wanted: WPARAM = if keyboard { 1 } else { 2 };
        let answer =
            unsafe { SendMessageW(window, super::hotkeys::THE_INSTALL_OF_A_HOOK, wanted, 0) };
        if answer != 0 {
            let reason = the_failure();
            return Err(reason.unwrap_or_else(|| "the machine did not give the hook.".to_string()));
        }
    } else {
        if let Ok(mut state) = the_hook().state.lock() {
            if keyboard {
                state.explicit_kb = false;
            } else {
                state.explicit_mouse = false;
            }
        }
        unsafe {
            SendMessageW(window, super::hotkeys::THE_GIVE_BACK_OF_A_HOOK, 0, 0);
        }
    }
    Ok(())
}

/// Return hook-tracked physical key-down state for `vk` if the relevant hook is active.
pub fn physical_key_down(vk: u16) -> Option<bool> {
    if (vk as usize) >= 256 {
        return None;
    }
    let hook = the_hook();
    let state = hook.state.lock().ok()?;
    let is_mouse = matches!(vk, 0x01 | 0x02 | 0x04 | 0x05 | 0x06);
    if is_mouse {
        state.mouse.as_ref()?;
    } else {
        state.keyboard.as_ref()?;
    }
    Some(state.physical_down[vk as usize])
}

/// Name of the physical key pressed immediately prior (`A_PriorKey`).
pub fn prior_key_name() -> Option<String> {
    let hook = the_hook();
    let state = hook.state.lock().ok()?;
    Some(state.prior_key.clone())
}

/// Set or clear lock key permanent enforcement (`AlwaysOn` / `AlwaysOff`).
pub fn set_lock_always(lock: &str, mode: Option<bool>) {
    let idx = match lock.trim().to_ascii_lowercase().as_str() {
        "capslock" | "caps" => 0,
        "numlock" | "num" => 1,
        "scrolllock" | "scroll" => 2,
        _ => return,
    };
    if let Ok(mut state) = the_hook().state.lock() {
        state.always_locks[idx] = mode;
    }
}

/// Unregister a keyboard-hook keybinding on Windows and release the hook if
/// nothing else needs it.
pub fn unregister_hook_hotkey(
    shared: &super::hotkeys::TheShared,
    name: &str,
) -> Result<String, String> {
    let (removed, should_unhook) = {
        let mut state = the_hook()
            .state
            .lock()
            .map_err(|_| "the machine is busy.".to_string())?;
        let removed = state.hook_hotkeys.unregister(name);
        let should_unhook = removed
            && state.hotstrings.is_empty()
            && state.hook_hotkeys.is_empty()
            && !state.input_hook_keyboard
            && !state.input_hook_mouse
            && !state.explicit_kb
            && !state.explicit_mouse;
        (removed, should_unhook)
    };
    if !removed {
        return Err(format!("the machine has no hotkey named {name}."));
    }
    if should_unhook {
        let _ = uninstall(shared);
    }
    Ok(name.to_string())
}

/// List all keyboard-hook hotkeys currently registered on Windows.
pub fn hook_hotkey_list() -> Vec<String> {
    the_hook()
        .state
        .lock()
        .map(|state| state.hook_hotkeys.list())
        .unwrap_or_default()
}

/// List all hotstrings currently registered on Windows.
pub fn hotstring_list() -> Vec<String> {
    the_hook()
        .state
        .lock()
        .map(|state| state.hotstrings.list())
        .unwrap_or_default()
}

/// The hook of the input is given back by the script.
///
/// The give-back is a message of the window of the hotkeys, the same way
/// the install was: the hook belongs to the thread of the machine.
pub fn uninstall(shared: &super::hotkeys::TheShared) -> Result<(), String> {
    let window = super::hotkeys::the_window_of_the_hotkeys(shared)?;
    unsafe {
        SendMessageW(window, super::hotkeys::THE_GIVE_BACK_OF_A_HOOK, 0, 0);
    }
    Ok(())
}

/// The reason of the failure of the last install.
fn the_failure() -> Option<String> {
    let hook = the_hook();
    let state = hook.state.lock().ok()?;
    state.failure.clone()
}

/// The hook of the input is given back to the machine.
pub fn the_hook_is_given_back() {
    let hook = the_hook();
    let Ok(mut state) = hook.state.lock() else {
        return;
    };
    state.input_hook_keyboard = false;
    state.input_hook_mouse = false;
    if !state.explicit_kb
        && state.hotstrings.is_empty()
        && state.hook_hotkeys.is_empty()
        && let Some(handle) = state.keyboard.take()
    {
        unsafe {
            dyn_unhook_windows_hook_ex(handle as HHOOK);
        }
    }
    let has_mouse_hotkeys = state
        .hook_hotkeys
        .list()
        .iter()
        .any(|h| crate::hotkeys::HookHotkeyMatcher::needs_mouse_hook(h));
    if !state.explicit_mouse
        && !has_mouse_hotkeys
        && let Some(handle) = state.mouse.take()
    {
        unsafe {
            dyn_unhook_windows_hook_ex(handle as HHOOK);
        }
    }
    state.events.clear();
    if state.keyboard.is_none() {
        state.keys = [0; 256];
        state.physical_down = [false; 256];
        state.prior_key.clear();
        state.last_event_key.clear();
        state.modifiers = TheModifiers::default();
        state.hook_hotkeys.reset();
    }
}

/// The hook of the keyboard and the hook of the mouse, when they are
/// installed.
pub fn the_hook_is_installed_now() -> (bool, bool) {
    let hook = the_hook();
    let Ok(state) = hook.state.lock() else {
        return (false, false);
    };
    (state.keyboard.is_some(), state.mouse.is_some())
}

/// The events of the hook that the script did not read yet.
///
/// The wait is the wait of the machine: the run asks for the events, and
/// the answer is the ones that arrived, or the empty list when the time
/// ends.
pub fn the_events(timeout_ms: u64) -> Result<Vec<InputHookEvent>, String> {
    let hook = the_hook();
    let mut state = hook
        .state
        .lock()
        .map_err(|_| "the machine is busy.".to_string())?;
    if state.events.is_empty() && timeout_ms > 0 {
        let duration = Duration::from_millis(timeout_ms);
        let (guard, _waited) = hook
            .signal
            .wait_timeout(state, duration)
            .map_err(|_| "the machine is busy.".to_string())?;
        state = guard;
    }
    Ok(std::mem::take(&mut state.events))
}

#[cfg(test)]
mod tests {
    use super::{
        TheModifiers, the_capture_is_set, the_key_is_captured, the_mask_of_the_modifiers,
        the_name_of_a_key, the_name_of_a_key_with, the_visibility_now,
    };

    /// The name of a key is the name of the v2.
    #[test]
    fn the_name_of_a_key_is_the_name_of_the_v2() {
        assert_eq!(the_name_of_a_key(0x0D, 0x1C), "Enter");
        assert_eq!(the_name_of_a_key(0x1B, 0x01), "Escape");
        assert_eq!(the_name_of_a_key(0x08, 0x0E), "BackSpace");
        assert_eq!(the_name_of_a_key(0xA2, 0x1D), "LControl");
        assert_eq!(the_name_of_a_key(0x41, 0x1E), "a");
        assert_eq!(the_name_of_a_key(0x31, 0x02), "1");
        assert_eq!(the_name_of_a_key(0x70, 0x3B), "F1");
    }

    /// A key that the machine has and that the table does not carry is
    /// named by its scan code, the way the v1 names it.
    #[test]
    fn a_key_that_is_not_known_is_named_by_its_scan_code() {
        assert_eq!(the_name_of_a_key(0xFF, 0x01E), "sc01E");
    }

    /// The enter of the number pad is the enter of the machine, and the
    /// flag of the hook is what says that it came from the pad.
    #[test]
    fn the_enter_of_the_number_pad_is_its_own_name() {
        assert_eq!(the_name_of_a_key(0x0D, 0x1C), "Enter");
        assert_eq!(the_name_of_a_key_with(0x0D, 0x1C, true), "NumpadEnter");
    }

    /// The prefix of the modifiers is the one of the v2: the control
    /// first, and the side of each of them in the name of it.
    #[test]
    fn the_prefix_of_the_modifiers_is_the_one_of_the_v2() {
        let mut modifiers = TheModifiers::default();
        assert_eq!(modifiers.the_prefix(), "");
        modifiers.left_ctrl = true;
        modifiers.right_shift = true;
        modifiers.left_win = true;
        assert_eq!(modifiers.the_prefix(), "<^>+<#");
    }

    /// The mask of the modifiers is the one that `RegisterHotKey` wants: the
    /// side of the key does not count, the key does.
    #[test]
    fn the_mask_of_the_modifiers_is_the_one_of_the_machine() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN,
        };
        let mut modifiers = TheModifiers::default();
        assert_eq!(the_mask_of_the_modifiers(&modifiers), 0);
        modifiers.right_ctrl = true;
        modifiers.left_shift = true;
        modifiers.left_alt = true;
        modifiers.right_win = true;
        assert_eq!(
            the_mask_of_the_modifiers(&modifiers),
            MOD_CONTROL | MOD_SHIFT | MOD_ALT | MOD_WIN
        );
    }

    /// The rules of the capture are kept by the hook: the keys that write
    /// text, and the keys that do not, are seen by the window that has the
    /// focus or they are not.
    #[test]
    fn the_rules_of_the_capture_are_kept() {
        the_capture_is_set(true, false, "").expect("the machine takes the rules");
        assert_eq!(the_visibility_now(), (true, false, String::new()));
        the_capture_is_set(false, false, "").expect("the machine takes the rules");
        assert_eq!(the_visibility_now(), (false, false, String::new()));
        the_capture_is_set(false, true, "a,f9").expect("the machine takes the rules");
        assert_eq!(
            the_visibility_now(),
            (false, true, "a,f9".to_string())
        );
    }

    /// A key that writes text and a key that does not are judged by their
    /// own rule.
    #[test]
    fn the_rule_of_a_key_is_the_one_of_its_text() {
        let text = ahk::desktop::InputHookEvent {
            vk: 0x41,
            sc: 0x1E,
            key_name: "a".to_string(),
            ch: Some('a'),
            is_down: true,
            modifiers: String::new(),
        };
        let other = ahk::desktop::InputHookEvent {
            vk: 0xA0,
            sc: 0x2A,
            key_name: "LShift".to_string(),
            ch: None,
            is_down: true,
            modifiers: String::new(),
        };
        // The text is seen, the other key is taken away.
        assert!(!the_key_is_captured(&text, true, true, false, ""));
        assert!(the_key_is_captured(&other, false, true, false, ""));
        // The other way round.
        assert!(the_key_is_captured(&text, true, false, true, ""));
        assert!(!the_key_is_captured(&other, false, false, true, ""));
        // The two rules on: nothing is taken away.
        assert!(!the_key_is_captured(&text, true, true, true, ""));
        assert!(!the_key_is_captured(&other, false, true, true, ""));
    }

    /// **The key coming up is judged like the key going down.** The
    /// character of a key is the empty text when it comes up, so the rule
    /// that asks the event would answer differently for the two halves of
    /// the same key — and a key that is seen when it goes down and taken
    /// away when it comes up stays pressed on the screen.
    #[test]
    fn the_key_that_comes_up_is_judged_like_the_one_that_goes_down() {
        let down = ahk::desktop::InputHookEvent {
            vk: 0x41,
            sc: 0x1E,
            key_name: "a".to_string(),
            ch: Some('a'),
            is_down: true,
            modifiers: String::new(),
        };
        let up = ahk::desktop::InputHookEvent {
            vk: 0x41,
            sc: 0x1E,
            key_name: "a".to_string(),
            ch: None,
            is_down: false,
            modifiers: String::new(),
        };
        // The text is seen: the going down and the coming up of it are both
        // seen.
        assert!(!the_key_is_captured(&down, true, true, false, ""));
        assert!(!the_key_is_captured(&up, true, true, false, ""));
        // The text is not seen: the two halves of it are both taken away.
        assert!(the_key_is_captured(&down, true, false, false, ""));
        assert!(the_key_is_captured(&up, true, false, false, ""));
    }

    /// **With the defaults of the official, the text is taken away and the
    /// keys that do not write it are seen.**
    ///
    /// Measured on the binary of the v2.0.33: a fresh `InputHook` answers
    /// `VisibleText` 0 and `VisibleNonText` 1. So the letters and the
    /// numbers are taken away from the window that has the focus, and the
    /// modifiers and the function keys are not.
    #[test]
    fn the_defaults_take_the_text_away_and_leave_the_rest() {
        let text = ahk::desktop::InputHookEvent {
            vk: 0x41,
            sc: 0x1E,
            key_name: "a".to_string(),
            ch: Some('a'),
            is_down: true,
            modifiers: String::new(),
        };
        let modifier = ahk::desktop::InputHookEvent {
            vk: 0xA0,
            sc: 0x2A,
            key_name: "LShift".to_string(),
            ch: None,
            is_down: true,
            modifiers: String::new(),
        };
        // The rules of the official: the text is not seen, the rest is.
        assert!(the_key_is_captured(&text, true, false, true, ""));
        assert!(!the_key_is_captured(&modifier, false, false, true, ""));
    }

    /// The `KeyOpt` of the script says that the key is not passed to the
    /// window that has the focus, whatever the two rules say.
    #[test]
    fn the_key_opt_of_the_script_takes_the_key_away() {
        let text = ahk::desktop::InputHookEvent {
            vk: 0x41,
            sc: 0x1E,
            key_name: "a".to_string(),
            ch: Some('a'),
            is_down: true,
            modifiers: String::new(),
        };
        // The key is in the list of the `KeyOpt`: it is taken away.
        assert!(the_key_is_captured(&text, true, true, true, "a"));
        assert!(the_key_is_captured(&text, true, true, true, "a,f9"));
        // The key is not in the list: the rules answer.
        assert!(!the_key_is_captured(&text, true, true, true, "f9"));
    }
}
