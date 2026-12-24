//! An X11 desktop driven through runtime-loaded Xlib, XTEST, SHAPE, RandR, and XI2.
//!
//! No X11 library is linked at build time: `ffi` loads symbols via `dlopen` on first
//! use so non-X11 machines continue building cleanly and fall back without panicking.

use std::collections::VecDeque;
use std::ffi::{
    CStr, CString, c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void,
};
use std::sync::atomic::{AtomicI8, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ahk::desktop::{Desktop, TitleMatch};

pub(crate) mod ffi;
mod hook;
mod input;
mod keymap;
mod region;
mod screen;
mod system;
mod window_model;
mod windows;
#[cfg(test)]
mod tests;

pub use keymap::{
    button_number, character_stroke, is_shifted_character, keysym_of, keysym_of_the_code,
    modifier_keysym,
};
pub use screen::{XImageLayout, ximage_pixel_layout};
pub use window_model::{
    StyleAction, WindowFacts, XWindowAttributesMirror, plan_style_change, style_bits,
    trans_colour,
};

pub(crate) use region::{TheShapeOfTheServer, XRectangle};

use hook::*;
use keymap::*;

/// Whether the Xlib and XTEST libraries resolved.
///
/// WHY: `crate::x11_available()` asks this once, without opening a display,
/// so the caller can fall back to the uinput/Wayland desktop on a machine
/// that has no X11. `dlopen` happens exactly once, in the symbol table.
pub fn available() -> bool {
    ffi::available()
}

/// The display to open: `AHK_DISPLAY`, else `DISPLAY`, else `:0`.
///
/// WHY: over SSH both variables are usually empty, and the local Xorg or
/// XWayland server is almost always `:0`. A caller that needs another one
/// sets `AHK_DISPLAY` without disturbing the session's own `DISPLAY`.
pub fn display_name() -> String {
    for key in ["AHK_DISPLAY", "DISPLAY"] {
        if let Ok(value) = std::env::var(key)
            && !value.is_empty() {
                return value;
            }
    }
    ":0".to_string()
}

// ---------------------------------------------------------------------------
// The desktop.
// ---------------------------------------------------------------------------

/// `ZPixmap`: pixels stored as packed integers, the format `XGetImage` needs.
const ZPIXMAP: c_int = 2;
/// Every bit-plane of the drawable.
const ALL_PLANES: c_ulong = c_ulong::MAX;
/// `CurrentTime`: let the X server use its own clock for the focus change.
const CURRENT_TIME: c_ulong = 0;
/// `RevertToParent`: give the focus back when the focused window goes away.
const REVERT_TO_PARENT: c_int = 2;
/// `KeyPress`, the event type whose keysym `pending_keys` reports.
const KEY_PRESS: c_int = 2;
/// `KeyRelease`, the event type of the key that comes up.
const KEY_RELEASE: c_int = 3;
/// `GenericEvent`, the X11 event type used by XInput2 raw input events.
const GENERIC_EVENT: c_int = 35;
/// `GrabModeAsync` for `XGrabKeyboard`.
const GRAB_MODE_ASYNC: c_int = 1;
/// `XIAllMasterDevices` for `XISelectEvents`.
const XI_ALL_MASTER_DEVICES: c_int = 1;
/// `XI_RawKeyPress` event type.
const XI_RAW_KEY_PRESS: c_int = 13;
/// `XI_RawKeyRelease` event type.
const XI_RAW_KEY_RELEASE: c_int = 14;
/// `XI_RawButtonPress` event type.
const XI_RAW_BUTTON_PRESS: c_int = 15;
/// `XI_RawButtonRelease` event type.
const XI_RAW_BUTTON_RELEASE: c_int = 16;

/// `KeyPressMask`: the window is asked for the keys that go down.
const KEY_PRESS_MASK: c_long = 0x0001;
/// `KeyReleaseMask`: the window is asked for the keys that come up.
const KEY_RELEASE_MASK: c_long = 0x0002;

// ---------------------------------------------------------------------------
// The modifiers of the keys, in the bits of the X11.
// ---------------------------------------------------------------------------

/// `ShiftMask`: the shift key.
const SHIFT_MASK: u32 = 0x0001;
/// `LockMask`: the caps lock and the num lock.
const LOCK_MASK: u32 = 0x0002;
/// `ControlMask`: the control key.
const CONTROL_MASK: u32 = 0x0004;
/// `Mod1Mask`: the alt key.
const MOD1_MASK: u32 = 0x0008;
/// `Mod3Mask`: free in most of the keyboards.
const MOD3_MASK: u32 = 0x0020;
/// `Mod4Mask`: the windows key.
const MOD4_MASK: u32 = 0x0040;
/// `Mod5Mask`: free in most of the keyboards.
const MOD5_MASK: u32 = 0x0080;
/// The masks of the buttons of the pointer: a grab of the keyboard does
/// not care of them.
const BUTTON_MASK: u32 = 0x0001_ff00;

/// The event of a request of a selection: another client asks.
const SELECTION_REQUEST: c_int = 30;
/// The event that carries the answer of the owner of a selection.
const SELECTION_NOTIFY: c_int = 31;

// ---------------------------------------------------------------------------
// The errors of the X server.
// ---------------------------------------------------------------------------

/// The mirror of Xlib's `XErrorEvent`, used only for its offsets.
///
/// WHY a mirror and not a cast: Xlib writes the struct itself and this
/// one is never handed to it. The layout is the one of the X11 headers --
/// `int type; Display *display; XID resourceid; unsigned long serial;`
/// and then the three bytes -- and the assertions below pin the offsets
/// of the bytes this tree reads.
#[repr(C)]
struct XErrorEvent {
    kind: c_int,
    display: *mut c_void,
    resourceid: c_ulong,
    serial: c_ulong,
    error_code: u8,
    request_code: u8,
    minor_code: u8,
}

const _: () = {
    assert!(std::mem::offset_of!(XErrorEvent, error_code) == 32);
    assert!(std::mem::offset_of!(XErrorEvent, request_code) == 33);
    assert!(std::mem::offset_of!(XErrorEvent, minor_code) == 34);
};

/// The error the X server reported last, as the handler caught it.
#[derive(Clone, Copy)]
struct XErrorRecord {
    code: u8,
    request: u8,
}

/// The last error the X server reported, if any.
///
/// WHY a slot: the handler must not print and must not exit, so it has
/// to leave the error somewhere the call that failed can read it.
static LAST_X_ERROR: std::sync::Mutex<Option<XErrorRecord>> = std::sync::Mutex::new(None);

/// The handler of the errors of the X server: record the error, and let
/// the program live.
///
/// WHY return zero: Xlib reads the value as "the error is not fatal". Any
/// other value makes Xlib call `exit()`, which would take the runner
/// with it and leave the report of the run empty.
unsafe extern "C" fn the_error_handler(_display: *mut c_void, event: *mut c_void) -> c_int {
    if !event.is_null() {
        // SAFETY: Xlib hands a pointer to an `XErrorEvent` that lives as
        // long as the call; the mirror has the layout of that struct.
        let record = unsafe {
            let event = event.cast::<XErrorEvent>();
            XErrorRecord {
                code: std::ptr::addr_of!((*event).error_code).read(),
                request: std::ptr::addr_of!((*event).request_code).read(),
            }
        };
        if let Ok(mut slot) = LAST_X_ERROR.lock() {
            *slot = Some(record);
        }
    }
    0
}

/// Install the handler of the errors of the X server, once per process.
///
/// WHY once: the handler is global to the process, not to a display, and
/// it must be there before the first call that can fail.
fn install_the_error_handler() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        ffi::XSetErrorHandler(Some(the_error_handler));
    });
}

/// Forget the error the server reported last.
///
/// WHY: an error of an earlier call must not be reported as the reason
/// of a later one.
fn clear_the_x_error() {
    if let Ok(mut slot) = LAST_X_ERROR.lock() {
        *slot = None;
    }
}

/// The reason of the error the server reported, if it reported one.
///
/// The name of the error comes from the server itself (`XGetErrorText`),
/// and from the table of the protocol when the server does not name it:
/// the codes of the core errors are fixed by the X11 headers, so the tree
/// always says what happened and not only a number.
fn take_the_reason_of_the_x_error(display: *mut c_void) -> Option<String> {
    let record = LAST_X_ERROR.lock().ok().and_then(|mut slot| slot.take())?;
    let mut buffer = [0u8; 256];
    let length = ffi::XGetErrorText(
        display,
        record.code as c_int,
        buffer.as_mut_ptr().cast::<c_char>(),
        buffer.len() as c_int,
    );
    let text = if length > 0 {
        let bytes = &buffer[..buffer.len().min(length as usize)];
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        let named = String::from_utf8_lossy(&bytes[..end]).into_owned();
        if named.is_empty() {
            the_name_of_the_x_error(record.code).map(str::to_string)
        } else {
            Some(named)
        }
    } else {
        the_name_of_the_x_error(record.code).map(str::to_string)
    };
    let text = text.unwrap_or_else(|| format!("error code {}", record.code));
    Some(format!(
        "the X server refused it: {text} (code {}, request {})",
        record.code, record.request
    ))
}

/// The name of a core error of the X protocol.
///
/// WHY a table: the codes of the core errors are fixed by the X11
/// headers, and `XGetErrorText` answers nothing for a code it does not
/// know -- and this tree must always name what happened.
fn the_name_of_the_x_error(code: u8) -> Option<&'static str> {
    Some(match code {
        1 => "BadRequest",
        2 => "BadValue",
        3 => "BadWindow",
        4 => "BadPixmap",
        5 => "BadAtom",
        6 => "BadCursor",
        7 => "BadFont",
        8 => "BadMatch",
        9 => "BadDrawable",
        10 => "BadAccess",
        11 => "BadAlloc",
        12 => "BadColor",
        13 => "BadGC",
        14 => "BadIDChoice",
        15 => "BadName",
        16 => "BadLength",
        17 => "BadImplementation",
        _ => return None,
    })
}
/// Xlib's `XEvent` is a union of 24 `long`s on LP64.
const EVENT_WORDS: usize = 24;
/// Xlib's `XWindowAttributes` is 136 bytes on LP64; a larger buffer is safe.
/// The events of the selections of X11.
///
/// WHY one mirror for the two: `XSelectionRequestEvent` and
/// `XSelectionNotifyEvent` carry the SAME fields in the SAME order, and
/// the `type` of the event says which one it is.
///
/// WHY the word before the requestor: the measurement on the VM read the words of the event and found the window of the
/// requestor in TWO of them -- the one that is at the offset 32 and the
/// one that is at the offset 40. The requestor is the second one: the
/// selection of the event was read at the offset 48, the target at the
/// offset 56, the property at the offset 64 and the time at the offset
/// 72. The mirror carries the word that is before the requestor, and the
/// offsets are pinned so that a wrong one is a failure of the build and
/// not a wrong answer at the run.
#[repr(C)]
struct XSelectionRequestEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    owner: c_ulong,
    requestor: c_ulong,
    selection: c_ulong,
    target: c_ulong,
    property: c_ulong,
    time: c_ulong,
}

#[repr(C)]
struct XSelectionEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    requestor: c_ulong,
    selection: c_ulong,
    target: c_ulong,
    property: c_ulong,
    time: c_ulong,
}

const _: () = assert!(std::mem::offset_of!(XSelectionRequestEvent, requestor) == 40);
const _: () = assert!(std::mem::offset_of!(XSelectionRequestEvent, selection) == 48);
const _: () = assert!(std::mem::offset_of!(XSelectionRequestEvent, target) == 56);
const _: () = assert!(std::mem::offset_of!(XSelectionRequestEvent, property) == 64);
const _: () = assert!(std::mem::offset_of!(XSelectionRequestEvent, time) == 72);
const _: () = assert!(std::mem::offset_of!(XSelectionEvent, requestor) == 32);
const _: () = assert!(std::mem::offset_of!(XSelectionEvent, selection) == 40);
const _: () = assert!(std::mem::offset_of!(XSelectionEvent, target) == 48);
const _: () = assert!(std::mem::offset_of!(XSelectionEvent, property) == 56);
const _: () = assert!(std::mem::offset_of!(XSelectionEvent, time) == 64);
const ATTRS_BYTES: usize = 256;

/// The mirror of Xlib's `XKeyEvent`, in the union of the events.
///
/// WHY a mirror: the event of the X11 is a union of 24 `long`s, and the
/// key that it carries is in the words of the union. The offsets are
/// pinned so that a wrong one is a failure of the build and not a wrong
/// answer at the run.
///
/// WHY the two fields of the root are here: the header of Xlib has them
/// between the place of the pointer and the state of the modifiers --
/// `int x, y; int x_root, y_root; unsigned int state;` -- and a mirror
/// without them reads the place of the pointer as the state of the
/// modifiers. That is what the tree did, and the hotkey of the X11 never
/// fired because of it. Measured on the machine: the state is at the
/// offset 80 and the keycode at the offset 84.
#[repr(C)]
struct XKeyEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    /// The place of the pointer in the root of the screen.
    x_root: c_int,
    y_root: c_int,
    /// The modifiers that were down when the key went down.
    state: c_uint,
    /// The key, in the numbering of the server.
    keycode: c_uint,
    same_screen: c_int,
}

const _: () = assert!(std::mem::offset_of!(XKeyEvent, state) == 80);
const _: () = assert!(std::mem::offset_of!(XKeyEvent, keycode) == 84);


/// The mirror of the `XRRMonitorInfo` of the RandR extension.
///
/// WHY the whole: the fields are the ones of the header of the
/// extension, and the tree reads some of them. The ones that it does not
/// read are the shape of the fields that come after them.
#[allow(dead_code)]
#[repr(C)]
struct XrrMonitorInfo {
    /// The atom of the name of the monitor.
    name: c_ulong,
    /// Whether the monitor is the primary one.
    primary: c_int,
    /// Whether the monitor was made by the server itself.
    automatic: c_int,
    /// How many outputs the monitor holds.
    noutput: c_int,
    /// The left of the monitor.
    x: c_int,
    /// The top of the monitor.
    y: c_int,
    /// How wide the monitor is.
    width: c_int,
    /// How tall the monitor is.
    height: c_int,
    /// How wide the monitor is, in millimetres.
    mwidth: c_int,
    /// How tall the monitor is, in millimetres.
    mheight: c_int,
}

/// A monitor of the server of the X11, and what it says of itself.
struct MonitorOfTheServer {
    /// The monitor, the way the runtime asks for it.
    monitor: ahk::desktop::Monitor,
    /// Whether the server says that this is the primary one.
    primary: bool,
}

/// The number of monitors that the tree asks the server for.
///
/// WHY a number and not the count of the outputs: the number of the
/// monitors is not the number of the outputs on every server, and the
/// server says that there is no more when the index is past the last
/// one. The number is the bound of the walk.
const MAX_MONITORS: c_int = 64;

/// A key that the desktop is holding down.
struct HeldKey {
    /// The keycode of the key, the number that XTEST wants.
    code: c_uchar,
    /// The name of the key, the way the runtime names it.
    name: String,
}

/// A hotkey the script registered, and the grab of it.
///
/// WHY the name is kept beside the grab: the server says which key went
/// down, and the name that the script wrote is the name that the tree
/// answers when the hotkey fires.
#[derive(Clone)]
struct X11Hotkey {
    /// The name of the hotkey, as the script spelled it.
    name: String,
    keycode: c_uchar,
    /// The bits of the modifiers of the grab.
    mask: u32,
    /// Whether the hotkey fires when the key comes up.
    up: bool,
}

/// The name of a key, the way the runtime names it.
///
/// WHY: the list of the keys that are down is written with the names of the
/// runtime, and the name that a script wrote is not always one of them:
/// `Ctrl` and `ctrl` are the same key.
fn the_name_of_the_key(name: &str) -> String {
    match ahk::keys::resolve_name(name) {
        Ok(code) => crate::hotkeys::name_of(code),
        Err(_) => name.to_lowercase(),
    }
}

/// The X11 desktop, implementing `Keyboard`, `Pointer`, `Screen` and `Windows`.
///
/// WHY one struct for both capabilities: `desktop.rs` implements the traits
/// on the one `LabDesktop`, and a single `Display*` is shared by XTEST keys,
/// XTEST buttons and XGetImage. Opening it lazily (and caching the failure)
/// means a missing library or a missing display is a clear `Err` from every
/// method, never a panic at construction. `X11Keyboard` and `X11Pointer` are
/// aliases of this type so a caller may hold either capability by name.
pub struct X11Desktop {
    /// The open `Display*`, or null until the first method is called.
    display: *mut c_void,
    /// A cached reason for a failed open, so the error is stable and clear.
    failure: Option<String>,
    /// The keycodes that this desktop is holding down right now.
    ///
    /// WHY they are remembered: the X server keeps the state of its own
    /// keyboard, and a key that the script pressed and never released stays
    /// down in it after the script ends. The official releases the keys
    /// that the script holds when it ends: measured on the binary of the
    /// v2.0.33, the script that sends `{F13 down}` and ends leaves the key
    /// up -- the next script asks `GetKeyState("F13")` and the answer is 0.
    ///
    /// WHY the name is kept beside the keycode: the list of the keys that
    /// are down is written with the names of the runtime, and the name of a
    /// keycode is not a thing that can be read back.
    held: Vec<HeldKey>,

    /// The desktop of the box, for the capabilities that are not about
    /// X11: the files, the dialogs, the machine, the pictures and the
    /// network.
    ///
    /// WHY it is kept and not made for each call: the files that are
    /// open and the pictures that were loaded are STATE, and a desktop
    /// made for each call would lose them between the calls.
    lab: crate::desktop::LabDesktop,
    /// The window of the script that owns the clipboard of the
    /// session.
    ///
    /// WHY a window of its own: the owner of a selection is a
    /// WINDOW, and the root window of the screen is not one.
    clipboard_window: c_ulong,
    /// The text the script owns in the clipboard of the session.
    clipboard_text: Option<String>,
    /// The hotkeys that the script registered, and the grab of each of
    /// them.
    ///
    /// WHY they are here: the X11 takes the keys of the hotkeys on the
    /// root window of the display, and a box that has no keyboard of its
    /// own to watch has nothing else to answer with.
    hotkeys: Vec<X11Hotkey>,
    /// The names of the hotkeys that fired, in the order they fired.
    fired: VecDeque<String>,
    /// The events that the root window of the display is asked for.
    input_mask: c_long,
    /// Cached XInput2 extension major opcode once queried.
    xi_opcode: Option<c_int>,
    /// Whether `XI_RawKey*` / `XI_RawButton*` events are subscribed on the root window.
    xi_raw_selected: bool,
    /// Whether `XGrabKeyboard` is currently active for selective `InputHook` capture.
    x11_keyboard_grabbed: bool,
    /// Whether `XGrabPointer` is currently active for `BlockInput("On")`.
    x11_pointer_grabbed: bool,
    /// InputOnly window created for `clip_cursor`, destroyed on unclip or Drop.
    clip_confine_window: c_ulong,
    /// Pure-Rust X11 hotstrings, hook-level hotkeys, and `InputHook` state.
    hook_state: X11HookState,
}

/// The keyboard half of [`X11Desktop`], by name.
///
/// WHY: the rest of the stack asks for a `Keyboard` explicitly; the
/// alias makes that request readable without introducing a second connection.
pub type X11Keyboard = X11Desktop;
/// The pointer half of [`X11Desktop`], by name.
///
/// WHY: the same connection drives keys and buttons, but a caller that only
/// wants the pointer should be able to say so.
pub type X11Pointer = X11Desktop;

impl Default for X11Desktop {
    fn default() -> Self {
        Self::new()
    }
}

impl X11Desktop {
    /// A desktop that has not opened a display yet.
    ///
    /// WHY: constructing must never fail, so a caller on a machine without
    /// X11 can still build the value and get an honest error on first use.
    pub fn new() -> Self {
        Self {
            display: std::ptr::null_mut(),
            failure: None,
            lab: crate::desktop::LabDesktop::new(),
            clipboard_window: 0,
            clipboard_text: None,
            held: Vec::new(),
            hotkeys: Vec::new(),
            fired: VecDeque::new(),
            input_mask: 0,
            xi_opcode: None,
            xi_raw_selected: false,
            x11_keyboard_grabbed: false,
            x11_pointer_grabbed: false,
            clip_confine_window: 0,
            hook_state: X11HookState::default(),
        }
    }

    /// Open the display now, and say why it could not be opened.
    ///
    /// WHY: a caller that wants to fail early (rather than at the first
    /// statement of a script) can ask for the connection up front.
    pub fn open() -> Result<Self, String> {
        let mut desktop = Self::new();
        desktop.connection()?;
        Ok(desktop)
    }

    /// The open `Display*`, opened on first use and reused afterwards.
    fn connection(&mut self) -> Result<*mut c_void, String> {
        if let Some(reason) = &self.failure {
            return Err(reason.clone());
        }
        if !self.display.is_null() {
            return Ok(self.display);
        }
        if !ffi::available() {
            let reason = "libX11.so.6 / libXtst.so.6 or one of their symbols is missing: this \
                          desktop cannot drive X11"
                .to_string();
            self.failure = Some(reason.clone());
            return Err(reason);
        }
        let name = display_name();
        let c_name = CString::new(name.as_str())
            .map_err(|_| format!("the display name {name:?} is not a C string"))?;
        let display = ffi::XOpenDisplay(c_name.as_ptr());
        if display.is_null() {
            let reason = format!(
                "XOpenDisplay({name:?}) failed: no X server at that display (set AHK_DISPLAY or DISPLAY)"
            );
            self.failure = Some(reason.clone());
            return Err(reason);
        }
        self.display = display;
        // The handler goes in BEFORE the first call that can fail: Xlib's
        // own handler exits the process, and a run that dies leaves no
        // report at all.
        install_the_error_handler();
        Ok(display)
    }

    /// The keycode of an X11 keysym name, with a reason for every failure.
    fn keycode(&self, display: *mut c_void, keysym: &str) -> Result<c_uchar, String> {
        let name = CString::new(keysym).map_err(|_| format!("{keysym:?} is not a C string"))?;
        let sym = ffi::XStringToKeysym(name.as_ptr());
        if sym == 0 {
            return Err(format!("X11 has no keysym named {keysym:?}"));
        }
        let code = ffi::XKeysymToKeycode(display, sym);
        if code == 0 {
            return Err(format!(
                "the X server has no keycode for the keysym {keysym:?} (it is not on this keyboard)"
            ));
        }
        Ok(code)
    }

    /// The keycode for an AHK key or modifier name.
    fn named_keycode(&self, display: *mut c_void, name: &str) -> Result<c_uchar, String> {
        let keysym = modifier_keysym(name)
            .or_else(|| keysym_of(name))
            .ok_or_else(|| format!("unknown X11 key name: {name:?}"))?;
        self.keycode(display, keysym)
    }

    /// The keys that the X server says are down, as a bitmap of the
    /// keycodes.
    ///
    /// The bit of the keycode is in the byte of it: the keycode 8 is the
    /// bit 0 of the byte 1.
    fn the_keys_that_are_down(&self, display: *mut c_void) -> [u8; 32] {
        let mut keys = [0u8; 32];
        ffi::XQueryKeymap(display, keys.as_mut_ptr());
        keys
    }

    /// Whether the keyboard of the box can be watched by the lab.
    ///
    /// WHY the question: the lab reads the keyboard of the machine from a
    /// device of Linux, and a FreeBSD has no such device. On Linux the
    /// watcher of the device is the truth about the hotkeys and about the
    /// keys that are down, and on a box without it the X11 answers for
    /// both.
    fn the_box_watches_its_own_keyboard(&mut self) -> bool {
        crate::hotkeys::the_keyboard_can_be_watched().unwrap_or(false)
    }

    /// Subscribe to XInput2 raw keyboard and pointer events on the root window
    /// (`XI_RawKeyPress`, `XI_RawKeyRelease`, `XI_RawButtonPress`,
    /// `XI_RawButtonRelease`) so hotstrings, hook-level hotkeys (`*a`, `a & b`,
    /// `~^c`, `<^a`, `>^a`, `$a`), and `InputHook` work on any X11 server even
    /// without Linux `/dev/input/eventN`.
    fn ensure_xi2_raw_events(&mut self, display: *mut c_void) -> Result<c_int, String> {
        if let Some(opcode) = self.xi_opcode
            && self.xi_raw_selected {
                return Ok(opcode);
            }
        if !ffi::xi_is_there() {
            return Err(
                "libXi.so.6 (XInput2) is not available on this machine for global X11 raw input hooks"
                    .to_string(),
            );
        }
        let mut opcode: c_int = 0;
        let mut first_event: c_int = 0;
        let mut first_error: c_int = 0;
        let ok = ffi::XQueryExtension(
            display,
            c"XInputExtension".as_ptr(),
            &mut opcode,
            &mut first_event,
            &mut first_error,
        );
        if ok == 0 {
            return Err("the X server does not support XInputExtension (XI2)".to_string());
        }
        let mut major: c_int = 2;
        let mut minor: c_int = 0;
        if ffi::XIQueryVersion(display, &mut major, &mut minor) != 0 || major < 2 {
            return Err("the X server does not support XInput2 >= 2.0".to_string());
        }
        let mut mask_bytes = [0u8; 4];
        for evtype in [
            XI_RAW_KEY_PRESS,
            XI_RAW_KEY_RELEASE,
            XI_RAW_BUTTON_PRESS,
            XI_RAW_BUTTON_RELEASE,
        ] {
            mask_bytes[(evtype >> 3) as usize] |= 1u8 << (evtype & 7);
        }
        let mut evmask = XIEventMask {
            deviceid: XI_ALL_MASTER_DEVICES,
            mask_len: mask_bytes.len() as c_int,
            mask: mask_bytes.as_mut_ptr(),
        };
        let root = ffi::XDefaultRootWindow(display);
        clear_the_x_error();
        ffi::XISelectEvents(display, root, (&mut evmask as *mut XIEventMask).cast(), 1);
        ffi::XFlush(display);
        if let Some(reason) = take_the_reason_of_the_x_error(display) {
            return Err(format!("XISelectEvents failed: {reason}"));
        }
        self.xi_opcode = Some(opcode);
        self.xi_raw_selected = true;
        Ok(opcode)
    }

    /// Decode an X11 keycode (with modifier state mask) into `(keysym_name, char)`
    /// via `XLookupString` and `XKeysymToString`.
    fn decode_x11_keycode(
        &self,
        display: *mut c_void,
        keycode: c_uint,
        state: u32,
    ) -> (String, Option<char>) {
        let root = ffi::XDefaultRootWindow(display);
        let ev = XKeyEvent {
            kind: KEY_PRESS,
            serial: 0,
            send_event: 0,
            display,
            window: root,
            root,
            subwindow: 0,
            time: CURRENT_TIME,
            x: 0,
            y: 0,
            x_root: 0,
            y_root: 0,
            state,
            keycode,
            same_screen: 1,
        };
        let mut buf = [0u8; 16];
        let mut keysym: c_ulong = 0;
        let n = ffi::XLookupString(
            (&ev as *const XKeyEvent).cast(),
            buf.as_mut_ptr().cast(),
            buf.len() as c_int,
            &mut keysym,
            std::ptr::null_mut(),
        );
        let keysym_name = if keysym != 0 {
            ffi::cstring(ffi::XKeysymToString(keysym)).unwrap_or_default()
        } else {
            String::new()
        };
        let ch = if n > 0 {
            let slice = &buf[..(n as usize).min(buf.len())];
            std::str::from_utf8(slice)
                .ok()
                .and_then(|s| s.chars().next())
                .filter(|c| !c.is_control() || *c == '\t' || *c == '\n' || *c == '\r')
                .map(|c| if c == '\r' { '\n' } else { c })
        } else {
            None
        };
        (keysym_name, ch)
    }

    /// Register a hotkey or hotstring with the X server.
    ///
    /// Hotstrings (`::btw::`, `:C:`, `:?:`, Unicode) and hook-level hotkeys
    /// (`*a`, `a & b`, `~^c`, `<^a`, `>^a`, `$a`) are handled globally via
    /// XInput2 raw key events (`XI_RawKeyPress` / `XI_RawKeyRelease`); standard
    /// hotkeys (`^a`, `!F1`, etc.) use passive `XGrabKey` on the root window.
    fn register_the_x11_hotkey(&mut self, name: &str) -> Result<String, String> {
        if ahk::hotkeys::parse_hotstring(name).is_some() {
            let display = self.connection()?;
            self.ensure_xi2_raw_events(display)?;
            self.hook_state.hotstrings.register(name);
            return Ok(name.to_string());
        }
        if crate::hotkeys::HookHotkeyMatcher::needs_keyboard_hook(name) {
            let display = self.connection()?;
            if self.ensure_xi2_raw_events(display).is_ok() {
                self.hook_state.hook_hotkeys.register(name)?;
                return Ok(name.to_string());
            }
        }
        let spec = ahk::hotkeys::parse(name, true)?;
        if let Some(reason) = the_reason_the_x11_cannot_carry(name, &spec) {
            return Err(reason);
        }
        let display = self.connection()?;
        let keycode = self.the_keycode_of_the_hotkey(display, &spec)?;
        let mask = the_mask_of_the_modifiers(&spec.modifiers);
        let root = ffi::XDefaultRootWindow(display);
        // The root window has to receive the keys: the grab gives the key
        // that it takes, and the mask of the window is what lets the
        // release of a key arrive too.
        self.select_the_events_of_the_hotkeys(display, spec.up);
        clear_the_x_error();
        ffi::XGrabKey(
            display,
            keycode as c_uint,
            mask,
            root,
            0,
            GRAB_MODE_ASYNC,
            GRAB_MODE_ASYNC,
        );
        ffi::XFlush(display);
        if let Some(reason) = take_the_reason_of_the_x_error(display) {
            return Err(format!(
                "the X server did not accept the grab of the hotkey {name:?}: {reason}"
            ));
        }
        self.hotkeys.retain(|hotkey| hotkey.name != name);
        self.hotkeys.push(X11Hotkey {
            name: name.to_string(),
            keycode,
            mask,
            up: spec.up,
        });
        Ok(name.to_string())
    }

    /// Take a hotkey or hotstring away from the X server: the grab of the key
    /// goes with it.
    fn unregister_the_x11_hotkey(&mut self, name: &str) -> Result<String, String> {
        let removed_hook =
            self.hook_state.hotstrings.unregister(name) || self.hook_state.hook_hotkeys.unregister(name);
        let Some(hotkey) = self.hotkeys.iter().find(|hotkey| hotkey.name == name).cloned() else {
            let _ = removed_hook;
            return Ok(name.to_string());
        };
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        ffi::XUngrabKey(display, hotkey.keycode as c_uint, hotkey.mask, root);
        ffi::XFlush(display);
        self.hotkeys.retain(|hotkey| hotkey.name != name);
        Ok(name.to_string())
    }

    /// The keycode of the key of a hotkey, in the numbering of the server.
    fn the_keycode_of_the_hotkey(
        &mut self,
        display: *mut c_void,
        spec: &ahk::hotkeys::Spec,
    ) -> Result<c_uchar, String> {
        let Some(keysym) = keysym_of_the_code(spec.code) else {
            return Err(format!(
                "the key {:?} of the hotkey is not a key that the X server knows",
                spec.key
            ));
        };
        self.keycode(display, keysym)
    }

    /// Ask the root window of the display for the events of the hotkeys.
    ///
    /// WHY the mask is kept: `XSelectInput` replaces the mask of the
    /// window, and a hotkey that fires when the key comes up needs the
    /// release of the key to arrive.
    fn select_the_events_of_the_hotkeys(&mut self, display: *mut c_void, want_the_release: bool) {
        let mut mask = self.input_mask | KEY_PRESS_MASK;
        if want_the_release {
            mask |= KEY_RELEASE_MASK;
        }
        if mask == self.input_mask {
            return;
        }
        self.input_mask = mask;
        let root = ffi::XDefaultRootWindow(display);
        ffi::XSelectInput(display, root, mask);
    }

    /// Read the events that are waiting on the display.
    ///
    /// WHY the selection is answered here: the events are read once, and
    /// the owner of the clipboard has to answer the request of another
    /// client even when the question came from the hotkeys.
    fn read_the_events(&mut self, display: *mut c_void) {
        while ffi::XPending(display) > 0 {
            let mut event = [0u64; EVENT_WORDS];
            ffi::XNextEvent(display, event.as_mut_ptr().cast::<c_void>());
            let kind = event[0] as c_int;
            if kind == SELECTION_REQUEST {
                let request = unsafe { &*(event.as_ptr().cast::<XSelectionRequestEvent>()) };
                self.serve_the_selection(display, request);
                continue;
            }
            if kind == GENERIC_EVENT {
                self.take_the_xi2_event(display, &mut event);
                continue;
            }
            if self.x11_keyboard_grabbed && (kind == KEY_PRESS || kind == KEY_RELEASE) {
                self.take_the_grabbed_key_event(display, &event);
                continue;
            }
            self.take_the_key_event(&event);
        }
    }

    /// Process an XInput2 `GenericEvent` (`XI_RawKeyPress`, `XI_RawKeyRelease`,
    /// `XI_RawButtonPress`, `XI_RawButtonRelease`).
    fn take_the_xi2_event(&mut self, display: *mut c_void, event: &mut [u64; EVENT_WORDS]) {
        let cookie_ptr = event.as_mut_ptr().cast::<XGenericEventCookie>();
        if ffi::XGetEventData(display, cookie_ptr.cast()) == 0 {
            return;
        }
        let (extension, evtype, data) = unsafe {
            let c = &*cookie_ptr;
            (c.extension, c.evtype, c.data)
        };
        if self.xi_opcode == Some(extension) && !data.is_null() {
            let detail = unsafe { (*(data as *const XIRawEvent)).detail };
            match evtype {
                XI_RAW_KEY_PRESS | XI_RAW_KEY_RELEASE => {
                    // When `XGrabKeyboard` is active, key events are processed
                    // in `take_the_grabbed_key_event` to avoid double-delivery.
                    if !self.x11_keyboard_grabbed && detail > 0 {
                        let is_down = evtype == XI_RAW_KEY_PRESS;
                        let state = self.hook_state.modifier_state_mask();
                        let (keysym_name, ch) =
                            self.decode_x11_keycode(display, detail as c_uint, state);
                        if is_down {
                            crate::hotkeys::record_prior_key(&keysym_name);
                        }
                        let (fired, _) = self.hook_state.feed_key(
                            &keysym_name,
                            detail as u16,
                            is_down,
                            ch,
                        );
                        for name in fired {
                            self.fired.push_back(name);
                        }
                    }
                }
                XI_RAW_BUTTON_PRESS | XI_RAW_BUTTON_RELEASE if detail > 0 => {
                    self.hook_state
                        .feed_button(detail as u32, evtype == XI_RAW_BUTTON_PRESS);
                }
                _ => {}
            }
        }
        ffi::XFreeEventData(display, cookie_ptr.cast());
    }

    /// Process a `KeyPress` / `KeyRelease` received while `XGrabKeyboard` is
    /// held for selective `InputHook` capture, forwarding non-suppressed keys
    /// to the focused window via `XSendEvent`.
    fn take_the_grabbed_key_event(&mut self, display: *mut c_void, event: &[u64; EVENT_WORDS]) {
        let key = unsafe { &*(event.as_ptr().cast::<XKeyEvent>()) };
        if key.send_event != 0 {
            return;
        }
        let is_down = key.kind == KEY_PRESS;
        let (keysym_name, ch) = self.decode_x11_keycode(display, key.keycode, key.state);
        if is_down {
            crate::hotkeys::record_prior_key(&keysym_name);
        }
        let (fired, suppress) =
            self.hook_state
                .feed_key(&keysym_name, key.keycode as u16, is_down, ch);
        for name in fired {
            self.fired.push_back(name);
        }
        self.take_the_key_event(event);
        if !suppress {
            let mut focus_win: c_ulong = 0;
            let mut revert_to: c_int = 0;
            ffi::XGetInputFocus(display, &mut focus_win, &mut revert_to);
            if focus_win > 1 {
                let mut forwarded = XKeyEvent {
                    kind: key.kind,
                    serial: 0,
                    send_event: 1,
                    display,
                    window: focus_win,
                    root: key.root,
                    subwindow: 0,
                    time: key.time,
                    x: key.x,
                    y: key.y,
                    x_root: key.x_root,
                    y_root: key.y_root,
                    state: key.state,
                    keycode: key.keycode,
                    same_screen: 1,
                };
                let mask = if is_down {
                    KEY_PRESS_MASK
                } else {
                    KEY_RELEASE_MASK
                };
                ffi::XSendEvent(
                    display,
                    focus_win,
                    1,
                    mask,
                    (&mut forwarded as *mut XKeyEvent).cast(),
                );
                ffi::XFlush(display);
            }
        }
    }

    /// Take the key of an event of the display, when it is one of the
    /// hotkeys of the script.
    ///
    /// WHY the state of the event: the server says which modifiers were
    /// down, and the grab of a hotkey is one key with one set of
    /// modifiers.
    fn take_the_key_event(&mut self, event: &[u64; EVENT_WORDS]) {
        let kind = event[0] as c_int;
        if kind != KEY_PRESS && kind != KEY_RELEASE {
            return;
        }
        let key = unsafe { &*(event.as_ptr().cast::<XKeyEvent>()) };
        let state = the_state_of_the_event(key.state);
        let up = kind == KEY_RELEASE;
        let fired = self
            .hotkeys
            .iter()
            .find(|hotkey| {
                hotkey.up == up
                    && hotkey.keycode as c_uint == key.keycode
                    && hotkey.mask == state
            })
            .map(|hotkey| hotkey.name.clone());
        if let Some(name) = fired {
            self.fired.push_back(name);
        }
    }

    /// The monitors of the session, as the server of the X11 sees them.
    ///
    /// WHY the extension: the rectangles of the monitors of the screen are
    /// in the RandR extension, and a server without it says so instead of
    /// answering nothing.
    ///
    /// WHY the walk: the number of the monitors is not the number of the
    /// outputs on every server, and the server says that there is no more
    /// when the index is past the last one. The resources of the screen
    /// are a handle and are not read.
    fn the_monitors_of_the_server(&mut self) -> Result<Vec<MonitorOfTheServer>, String> {
        let display = self.connection()?;
        if !ffi::randr_is_there() {
            return Err(
                "the RandR extension is not on this machine, and the monitors of the session \
                 cannot be read"
                    .to_string(),
            );
        }
        let root = ffi::XDefaultRootWindow(display);
        clear_the_x_error();
        let mut resources = ffi::XRRGetScreenResourcesCurrent(display, root);
        if resources.is_null() {
            // The call of the current resources needs the version 1.3 of
            // the extension, and the older servers answer the other one.
            resources = ffi::XRRGetScreenResources(display, root);
        }
        if resources.is_null() {
            return Err(take_the_reason_of_the_x_error(display).unwrap_or_else(|| {
                "the X server did not give the resources of the screen".to_string()
            }));
        }
        struct ScreenResourcesGuard(*mut c_void);
        impl Drop for ScreenResourcesGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    ffi::XRRFreeScreenResources(self.0);
                }
            }
        }
        let resources_guard = ScreenResourcesGuard(resources);
        let mut monitors = Vec::new();
        if ffi::randr_has_the_monitors_of_15() {
            let mut index = 0;
            while index < MAX_MONITORS {
                let info = ffi::XRRGetMonitorInfo(display, resources_guard.0, index);
                if info.is_null() {
                    // The server says that there is no more monitor.
                    break;
                }
                let info = unsafe { &*info.cast::<XrrMonitorInfo>() };
                monitors.push(self.the_monitor_of_the_server(display, info));
                ffi::XRRFreeMonitorInfo(info as *const XrrMonitorInfo as *mut c_void);
                index += 1;
            }
        } else if ffi::randr_has_the_monitors_of_14() {
            // The library of the machine has the API of the version 1.4 of
            // the extension: the monitors come in one array.
            let mut count: c_int = 0;
            let array = ffi::XRRGetMonitors(display, root, 1, &mut count);
            if !array.is_null() {
                let one = std::mem::size_of::<XrrMonitorInfo>();
                for index in 0..(count.max(0) as usize).min(MAX_MONITORS as usize) {
                    let info = unsafe { &*array.add(index * one).cast::<XrrMonitorInfo>() };
                    monitors.push(self.the_monitor_of_the_server(display, info));
                }
                ffi::XRRFreeMonitors(array);
            }
        } else {
            return Err(
                "the library of RandR of this machine has no monitor API, and the monitors of \
                 the session cannot be read"
                    .to_string(),
            );
        }
        drop(resources_guard);
        if monitors.is_empty() {
            return Err("the RandR extension of this X server published no monitor".to_string());
        }
        Ok(monitors)
    }

    /// The monitor of the shape that the server gave.
    fn the_monitor_of_the_server(
        &mut self,
        display: *mut c_void,
        info: &XrrMonitorInfo,
    ) -> MonitorOfTheServer {
        MonitorOfTheServer {
            monitor: ahk::desktop::Monitor {
                name: self.the_name_of_the_atom(display, info.name),
                left: info.x as i64,
                top: info.y as i64,
                right: (info.x + info.width) as i64,
                bottom: (info.y + info.height) as i64,
                scale: the_scale_of_the_monitor(info),
            },
            primary: info.primary != 0,
        }
    }

    /// The name of an atom of the server.
    ///
    /// WHY the name is freed: the server gave the name of the atom to the
    /// client, and the client gives it back.
    fn the_name_of_the_atom(&mut self, display: *mut c_void, atom: c_ulong) -> String {
        let name = ffi::XGetAtomName(display, atom);
        let text = ffi::cstring(name.cast_const()).unwrap_or_default();
        if !name.is_null() {
            ffi::XFree(name.cast::<c_void>());
        }
        text
    }

    /// The RGB bytes of a rectangle of the root window.
    ///
    /// WHY: `capture`, `pixel` and `pixel_search` all read the same XImage;
    /// keeping the read here means the image is always released, even when
    /// the pixel layout cannot be decoded.
    fn image_rgb(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<Vec<u8>, String> {
        let (x, y, w, h) = rectangle(x, y, width, height)?;
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        // The slot is emptied before the call: an error of an earlier call
        // must not be the reason of this one.
        clear_the_x_error();
        let image = ffi::XGetImage(display, root, x, y, w, h, ALL_PLANES, ZPIXMAP);
        if image.is_null() {
            // The server refused the capture and said why in its own
            // words; the reason is the answer of the question, not a
            // crash of the run.
            return Err(take_the_reason_of_the_x_error(display).unwrap_or_else(|| {
                format!("XGetImage({x}, {y}, {w}x{h}) failed on the root window")
            }));
        }
        let res = ffi::ximage_to_rgb(image, w as c_int, h as c_int);
        ffi::ximage_free(image);
        res
    }

    /// The children of the root, and the id of the active one.
    ///
    /// WHY the name and not `windows`: the trait has a `windows` of its own
    /// -- the listing of the session -- and an inherent method of the same
    /// name would hide it from every call of the tree that asks for the
    /// listing of the windows.
    fn the_top_level_windows(&mut self) -> Result<(Vec<c_ulong>, c_ulong), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let children = ffi::query_tree(display, root);
        let active = ffi::active_window(display, root).unwrap_or(0);
        Ok((children, active))
    }

    /// The titles of every child of the root, with each window's id.
    fn titles(&mut self) -> Result<Vec<(c_ulong, String)>, String> {
        let display = self.connection()?;
        let (children, _) = self.the_top_level_windows()?;
        let mut out = Vec::new();
        for window in children {
            if let Some(title) = ffi::fetch_name(display, window) {
                out.push((window, title));
            }
        }
        Ok(out)
    }

    /// Key events the connection has already received, as X11 keysym names.
    ///
    /// WHY: `XPending`/`XNextEvent`/`XLookupString`/`XKeysymToString` are the
    /// read side of the X11 keyboard. A connection that has not selected
    /// `KeyPressMask` on a window has no such events, so the honest answer is
    /// an empty list; the runtime uses this to drain hotkeys, not to claim
    /// which keys are currently held (which XTEST cannot tell — see
    /// `Keyboard::key_is_down`).
    pub fn pending_keys(&mut self) -> Result<Vec<String>, String> {
        let display = self.connection()?;
        let mut names = Vec::new();
        while ffi::XPending(display) > 0 {
            let mut event = [0u64; EVENT_WORDS];
            ffi::XNextEvent(display, event.as_mut_ptr().cast::<c_void>());
            // A key of a hotkey of the script is one of the events, and the
            // queue of the hotkeys takes it.
            self.take_the_key_event(&event);
            if (event[0] as c_int) != KEY_PRESS {
                if (event[0] as c_int) == SELECTION_REQUEST {
                    // Another client asks for the clipboard: the script
                    // owns it, and the script answers.
                    let request = unsafe { &*(event.as_ptr().cast::<XSelectionRequestEvent>()) };
                    self.serve_the_selection(display, request);
                    continue;
                }
                continue;
            }
            let mut buffer: [c_char; 32] = [0; 32];
            let mut keysym: c_ulong = 0;
            ffi::XLookupString(
                event.as_ptr().cast::<c_void>(),
                buffer.as_mut_ptr(),
                buffer.len() as c_int,
                &mut keysym,
                std::ptr::null_mut(),
            );
            if let Some(name) = ffi::keysym_to_string(keysym) {
                names.push(name);
            }
        }
        Ok(names)
    }

    /// Raise and focus the first window whose title contains `title`.
    ///
    /// WHY: `XRaiseWindow` and `XSetInputFocus` are the X11 answer to AHK's
    /// `WinActivate`; the uinput backend cannot do this because it never sees
    /// the window manager's stacking order.
    pub fn activate(&mut self, title: &str) -> Result<String, String> {
        if title.is_empty() {
            return Err("the title to activate is empty".to_string());
        }
        let display = self.connection()?;
        let mut found = None;
        for (window, name) in self.titles()? {
            if name.contains(title) {
                found = Some((window, name));
                break;
            }
        }
        let Some((window, name)) = found else {
            return Err(format!("no X11 window has a title containing {title:?}"));
        };
        ffi::XRaiseWindow(display, window);
        ffi::XSetInputFocus(display, window, REVERT_TO_PARENT, CURRENT_TIME);
        ffi::XFlush(display);
        Ok(format!("raised and focused the X11 window {name:?}"))
    }
}

impl Drop for X11Desktop {
    fn drop(&mut self) {
        // The keys that the script held down are released before the
        // connection goes away: the X server keeps the state of its own
        // keyboard, and a key that stays down there is a key that the
        // machine thinks nobody pressed.
        //
        // Measured on the binary of the v2.0.33: the script that sends
        // `{F13 down}` and ends leaves the key up.
        if !self.display.is_null() {
            if self.clip_confine_window != 0 {
                ffi::XUngrabPointer(self.display, CURRENT_TIME);
                ffi::XDestroyWindow(self.display, self.clip_confine_window);
                self.clip_confine_window = 0;
            }
            if self.x11_pointer_grabbed {
                ffi::XUngrabPointer(self.display, CURRENT_TIME);
                self.x11_pointer_grabbed = false;
            }
            if self.x11_keyboard_grabbed {
                ffi::XUngrabKeyboard(self.display, CURRENT_TIME);
                self.x11_keyboard_grabbed = false;
            }
            for held in std::mem::take(&mut self.held) {
                ffi::XTestFakeKeyEvent(self.display, held.code as c_uint, 0, 0);
            }
            ffi::XFlush(self.display);
            Self::invalidate_atoms(self.display);
            ffi::XCloseDisplay(self.display);
            self.display = std::ptr::null_mut();
        }
    }
}

/// Validate a rectangle and turn it into Xlib's `int`/`unsigned int` shape.
///
/// WHY: a negative origin or a size that does not fit an `int` would be
/// silently truncated by the C cast and capture the wrong part of the screen.
fn rectangle(
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Result<(c_int, c_int, c_uint, c_uint), String> {
    if x < 0 || y < 0 || width <= 0 || height <= 0 {
        return Err(format!(
            "the region ({x}, {y}, {width}x{height}) is not a rectangle on the screen"
        ));
    }
    if x > c_int::MAX as i64 || y > c_int::MAX as i64 {
        return Err("the region starts outside the X11 coordinate range".to_string());
    }
    if width > c_int::MAX as i64 || height > c_int::MAX as i64 {
        return Err("the region is bigger than XGetImage can capture".to_string());
    }
    Ok((x as c_int, y as c_int, width as c_uint, height as c_uint))
}

/// Validate a screen position before handing it to `XTestFakeMotionEvent`.
fn position(x: i64, y: i64) -> Result<(c_int, c_int), String> {
    if x < c_int::MIN as i64
        || x > c_int::MAX as i64
        || y < c_int::MIN as i64
        || y > c_int::MAX as i64
    {
        return Err(format!(
            "the position ({x}, {y}) is outside the X11 coordinate range"
        ));
    }
    Ok((x as c_int, y as c_int))
}

/// Whether a title matches, with the same rule `desktop.rs` uses.
fn title_matches(title: &str, wanted: &str, mode: TitleMatch) -> Result<bool, String> {
    if wanted.is_empty() {
        return Ok(false);
    }
    mode.matches(title, wanted)
}

/// A scratch file name for a capture the caller did not name.
fn millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}


impl Desktop for X11Desktop {}
