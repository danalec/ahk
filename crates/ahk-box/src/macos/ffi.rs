//! The calls into the libraries of macOS, declared by hand.
//!
//! The tree declares by hand the calls it needs -- the way `x11.rs` declares
//! `dlopen` and `sys.rs` declares `ioctl` -- and this is the whole of what the
//! macOS backend takes from CoreFoundation, CoreGraphics, the Accessibility
//! of ApplicationServices, the Carbon of the hotkeys, and the C library.
//! No crate of bindings is a dependency of the tree: the frameworks are
//! linked, and the declarations are here.
//!
//! Every declaration below was checked against bindings the Rust ecosystem
//! generated from the headers of the SDK (`core-graphics`,
//! `objc2-core-foundation`, `accessibility-sys`, `global-hotkey`, `libproc`,
//! `libc`), which were a second source and are not linked. The three that
//! the check changed are named where they are:
//!
//! * `getfsstat` is `getfsstat$INODE64` on the Intel (`drives.rs`);
//! * `RegisterEventHotKey` takes the keycode, the modifiers and the id
//!   first, in that order, on the SDK of today;
//! * `EventTimeout` is a double, and not the float of four bytes.

use std::ffi::{c_char, c_int, c_void};

// -- CoreFoundation ---------------------------------------------------------------

/// A string of CoreFoundation: opaque, and carried by a pointer.
///
/// WHY `repr(C)`: an opaque type of CoreFoundation is a pointer, and a
/// pointer is what the tree passes. The attribute is what makes the type
/// safe to name in an `extern` block: without it the compiler says that the
/// type is not FFI-safe, and the gate of the tree turns that warning into an
/// error.
#[repr(C)]
pub struct CFString {
    _private: [u8; 0],
}
/// A string of CoreFoundation.
pub type CFStringRef = *const CFString;
/// An array of CoreFoundation: opaque.
#[repr(C)]
pub struct CFArray {
    _private: [u8; 0],
}
/// An array of CoreFoundation.
pub type CFArrayRef = *const CFArray;
/// A dictionary of CoreFoundation: opaque.
#[repr(C)]
pub struct CFDictionary {
    _private: [u8; 0],
}
/// A dictionary of CoreFoundation.
pub type CFDictionaryRef = *const CFDictionary;
/// A Mach port of CoreFoundation: returned by `CGEventTapCreate`.
#[repr(C)]
pub struct CFMachPort {
    _private: [u8; 0],
}
/// A Mach port of CoreFoundation.
pub type CFMachPortRef = *mut CFMachPort;
/// A run loop of CoreFoundation.
#[repr(C)]
pub struct CFRunLoop {
    _private: [u8; 0],
}
/// A run loop of CoreFoundation.
pub type CFRunLoopRef = *mut CFRunLoop;
/// A run-loop source of CoreFoundation.
#[repr(C)]
pub struct CFRunLoopSource {
    _private: [u8; 0],
}
/// A run-loop source of CoreFoundation.
pub type CFRunLoopSourceRef = *mut CFRunLoopSource;
/// Anything of CoreFoundation: the base type, which every other one is.
pub type CFTypeRef = *const c_void;
/// The count of a thing, and an index into it.
pub type CFIndex = isize;
/// The identifier of a type of CoreFoundation.
pub type CFTypeID = usize;
/// The encoding of the characters of a string.
pub type CFStringEncoding = u32;
/// The yes or no of CoreFoundation: one byte.
pub type Boolean = u8;

/// The encoding of the strings of the tree: UTF-8.
pub const K_CF_STRING_ENCODING_UTF8: CFStringEncoding = 0x0800_0100;
/// The type of a number asked as a double: every number of CoreFoundation
/// answers it, and the window numbers and the coordinates of a Mac are small
/// enough to lose nothing in it.
pub const K_CF_NUMBER_FLOAT64: CFIndex = 6;

/// A range of a string of CoreFoundation.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct CFRange {
    /// The place the range starts.
    pub location: CFIndex,
    /// How many characters it holds.
    pub length: CFIndex,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    /// Release a thing that is owned.
    pub fn CFRelease(cf: CFTypeRef);
    /// Make a string of the characters of a C string.
    pub fn CFStringCreateWithCString(
        allocator: *const c_void,
        c_str: *const c_char,
        encoding: CFStringEncoding,
    ) -> CFStringRef;
    /// How many characters a string holds.
    pub fn CFStringGetLength(the_string: CFStringRef) -> CFIndex;
    /// Write the characters of a string as UTF-16.
    pub fn CFStringGetCharacters(the_string: CFStringRef, range: CFRange, buffer: *mut u16);
    /// How many things an array holds.
    pub fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
    /// The thing of an array at a place. It is not owned by the caller.
    pub fn CFArrayGetValueAtIndex(the_array: CFArrayRef, at: CFIndex) -> CFTypeRef;
    /// The value a dictionary holds for a key. It is not owned by the caller.
    pub fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
    /// Read a number of CoreFoundation as a number of the type asked.
    pub fn CFNumberGetValue(number: CFTypeRef, the_type: CFIndex, value: *mut c_void) -> Boolean;
    /// Whether a thing is the yes of CoreFoundation.
    pub fn CFBooleanGetValue(value: CFTypeRef) -> Boolean;
    /// CoreFoundation singleton true boolean.
    pub static kCFBooleanTrue: CFTypeRef;
    /// CoreFoundation singleton false boolean.
    pub static kCFBooleanFalse: CFTypeRef;
    /// The type of a thing.
    pub fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    /// The type of the strings.
    pub fn CFStringGetTypeID() -> CFTypeID;
    /// The type of the numbers.
    pub fn CFNumberGetTypeID() -> CFTypeID;
    /// The type of the yes and the no.
    pub fn CFBooleanGetTypeID() -> CFTypeID;
    /// The common run-loop modes constant (`kCFRunLoopCommonModes`).
    pub static kCFRunLoopCommonModes: CFStringRef;
    /// Wrap a Mach port as a run-loop source.
    pub fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: CFMachPortRef,
        order: CFIndex,
    ) -> CFRunLoopSourceRef;
    /// Invalidate a Mach port (such as a `CGEventTap` port) before releasing it.
    pub fn CFMachPortInvalidate(port: CFMachPortRef);
    /// The run loop of the current thread.
    pub fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    /// Attach a source to a run loop.
    pub fn CFRunLoopAddSource(
        rl: CFRunLoopRef,
        source: CFRunLoopSourceRef,
        mode: CFStringRef,
    );
    /// Detach a source from a run loop.
    pub fn CFRunLoopRemoveSource(
        rl: CFRunLoopRef,
        source: CFRunLoopSourceRef,
        mode: CFStringRef,
    );
    /// Run the current thread's run loop until stopped.
    pub fn CFRunLoopRun();
    /// Stop a run loop from another thread.
    pub fn CFRunLoopStop(rl: CFRunLoopRef);
}

// -- CoreGraphics -----------------------------------------------------------------

/// A point of the screen, in the coordinates of the global display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct CGPoint {
    /// The distance from the left.
    pub x: f64,
    /// The distance from the top.
    pub y: f64,
}

/// A size, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct CGSize {
    /// How wide.
    pub width: f64,
    /// How high.
    pub height: f64,
}

/// A rectangle: a point and a size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct CGRect {
    /// The corner at the top left.
    pub origin: CGPoint,
    /// How wide and how high.
    pub size: CGSize,
}

/// The geometry is the one of the SDK: a point and a size are sixteen bytes,
/// and a rectangle is thirty-two.
const _: () = assert!(std::mem::size_of::<CGPoint>() == 16);
const _: () = assert!(std::mem::size_of::<CGSize>() == 16);
const _: () = assert!(std::mem::size_of::<CGRect>() == 32);

/// An event, made and posted by the tree.
pub type CGEventRef = *mut c_void;
/// The source the events of the tree come from.
pub type CGEventSourceRef = *mut c_void;
/// The answer of a call of CoreGraphics: nought when it did what was asked.
pub type CGError = c_int;
/// A display of the machine.
pub type CGDirectDisplayID = u32;
/// A window of the machine: the number the window server gives it.
pub type CGWindowID = u32;
/// A key of the keyboard, by the number of the virtual key.
pub type CGKeyCode = u16;
/// A field of an event.
pub type CGEventField = u32;
/// The modifiers an event carries, as bits.
pub type CGEventFlags = u64;

/// `kCGEventLeftMouseDown`, and the mouse events that follow it.
pub const LEFT_MOUSE_DOWN: u32 = 1;
/// `kCGEventLeftMouseUp`.
pub const LEFT_MOUSE_UP: u32 = 2;
/// `kCGEventRightMouseDown`.
pub const RIGHT_MOUSE_DOWN: u32 = 3;
/// `kCGEventRightMouseUp`.
pub const RIGHT_MOUSE_UP: u32 = 4;
/// `kCGEventMouseMoved`.
pub const MOUSE_MOVED: u32 = 5;
/// `kCGEventLeftMouseDragged`.
pub const LEFT_MOUSE_DRAGGED: u32 = 6;
/// `kCGEventRightMouseDragged`.
pub const RIGHT_MOUSE_DRAGGED: u32 = 7;
/// `kCGEventKeyDown`.
pub const KEY_DOWN: u32 = 10;
/// `kCGEventKeyUp`.
pub const KEY_UP: u32 = 11;
/// `kCGEventFlagsChanged`: modifier key press/release.
pub const FLAGS_CHANGED: u32 = 12;
/// `kCGEventScrollWheel`.
pub const SCROLL_WHEEL: u32 = 22;
/// `kCGEventOtherMouseDown`: every button but the left and the right.
pub const OTHER_MOUSE_DOWN: u32 = 25;
/// `kCGEventOtherMouseUp`.
pub const OTHER_MOUSE_UP: u32 = 26;
/// `kCGEventTapDisabledByTimeout`: macOS disabled the tap because a callback took too long.
pub const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
/// `kCGEventTapDisabledByUserInput`: macOS disabled the tap due to user input.
pub const TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

/// `kCGMouseEventClickState`: the number of the click of a double one.
pub const FIELD_CLICK_STATE: CGEventField = 1;
/// `kCGMouseEventButtonNumber`.
pub const FIELD_BUTTON_NUMBER: CGEventField = 3;
/// `kCGKeyboardEventKeycode`.
pub const FIELD_KEYCODE: CGEventField = 9;
/// `kCGScrollWheelEventDeltaAxis1`: the vertical axis.
pub const FIELD_SCROLL_AXIS_1: CGEventField = 11;
/// `kCGScrollWheelEventDeltaAxis2`: the horizontal axis.
pub const FIELD_SCROLL_AXIS_2: CGEventField = 12;
/// `kCGEventSourceUserData`: custom tag identifying synthetic events posted by `ahk`.
pub const FIELD_EVENT_SOURCE_USER_DATA: CGEventField = 42;
/// Tag written into `FIELD_EVENT_SOURCE_USER_DATA` on events posted by `ahk` so
/// our own `Send` / hotstring replacements do not re-trigger `CGEventTap`.
pub const AHK_SYNTHETIC_USER_DATA: i64 = 0x4148_4B31;

/// `kCGEventFlagMaskAlphaShift`: Caps Lock.
pub const FLAG_CAPS_LOCK: CGEventFlags = 0x0001_0000;
/// `kCGEventFlagMaskShift`.
pub const FLAG_SHIFT: CGEventFlags = 0x0002_0000;
/// `kCGEventFlagMaskControl`.
pub const FLAG_CONTROL: CGEventFlags = 0x0004_0000;
/// `kCGEventFlagMaskAlternate`: the Option key.
pub const FLAG_OPTION: CGEventFlags = 0x0008_0000;
/// `kCGEventFlagMaskCommand`.
pub const FLAG_COMMAND: CGEventFlags = 0x0010_0000;
/// `kCGEventFlagMaskSecondaryFn`: the Fn key.
pub const FLAG_FUNCTION: CGEventFlags = 0x0080_0000;

/// `kCGEventSourceStateCombinedSessionState`: the state the machine has,
/// with the events of the tree and the ones of the person both in it.
pub const STATE_COMBINED: c_int = 0;
/// `kCGEventSourceStateHIDSystemState`: the state of the devices of the
/// person, and the one that knows a key of the keyboard is down.
pub const STATE_HID: c_int = 1;

/// `kCGHIDEventTap`: the place an event enters the stream of the machine.
pub const TAP_HID: u32 = 0;
/// `kCGSessionEventTap`: events for the active login session.
pub const TAP_SESSION: u32 = 1;
/// `kCGHeadInsertEventTap`: insert at the head of active taps.
pub const TAP_HEAD_INSERT: u32 = 0;
/// `kCGEventTapOptionDefault`: active filter tap (may swallow or modify events).
pub const TAP_OPTION_DEFAULT: u32 = 0;
/// `kCGEventTapOptionListenOnly`: passive observer tap.
pub const TAP_OPTION_LISTEN_ONLY: u32 = 1;
/// Opaque proxy passed into a `CGEventTapCallBack`.
pub type CGEventTapProxy = *mut c_void;
/// Callback invoked by CoreGraphics for each tapped event.
pub type CGEventTapCallBack = unsafe extern "C" fn(
    proxy: CGEventTapProxy,
    kind: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef;

/// `kCGScrollEventUnitPixel`.
pub const SCROLL_PIXEL: u32 = 0;
/// `kCGScrollEventUnitLine`.
pub const SCROLL_LINE: u32 = 1;

/// `kCGWindowListOptionOnScreenOnly`.
pub const WINDOWS_ON_SCREEN: u32 = 1 << 0;
/// `kCGWindowListOptionExcludeDesktopElements`.
pub const WINDOWS_EXCLUDE_DESKTOP: u32 = 1 << 4;

/// `kCGWindowNumber`, and the names of the keys of the dictionary of a
/// window. The value of each constant of the SDK is its own name.
pub const WINDOW_NUMBER: &str = "kCGWindowNumber";
/// `kCGWindowOwnerPID`.
pub const WINDOW_OWNER_PID: &str = "kCGWindowOwnerPID";
/// `kCGWindowOwnerName`.
pub const WINDOW_OWNER_NAME: &str = "kCGWindowOwnerName";
/// `kCGWindowName`: the title, which the machine gives only to a process
/// that the person allowed to record the screen.
pub const WINDOW_NAME: &str = "kCGWindowName";
/// `kCGWindowBounds`.
pub const WINDOW_BOUNDS: &str = "kCGWindowBounds";
/// `kCGWindowLayer`.
pub const WINDOW_LAYER: &str = "kCGWindowLayer";
/// `kCGWindowAlpha`.
pub const WINDOW_ALPHA: &str = "kCGWindowAlpha";

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// The display of the menu bar: the one the person calls the main one.
    pub fn CGMainDisplayID() -> CGDirectDisplayID;
    /// The displays that are on, in the order the machine lists them.
    pub fn CGGetActiveDisplayList(
        max_displays: u32,
        active_displays: *mut CGDirectDisplayID,
        display_count: *mut u32,
    ) -> CGError;
    /// How many pixels a display is wide, in the pixels of the screen.
    pub fn CGDisplayPixelsWide(display: CGDirectDisplayID) -> usize;
    /// How many pixels a display is high.
    pub fn CGDisplayPixelsHigh(display: CGDirectDisplayID) -> usize;
    /// Where a display is and how big it is, in the points of the screen.
    pub fn CGDisplayBounds(display: CGDirectDisplayID) -> CGRect;
    /// Whether a display is the main one. The answer is the `boolean_t` of
    /// the kernel, which is a word of thirty-two bits.
    pub fn CGDisplayIsMain(display: CGDirectDisplayID) -> u32;
    /// Whether this process is allowed to record the screen. Without it a
    /// capture shows the desktop and the windows of this process alone, and
    /// the list of the windows has no title in it.
    pub fn CGPreflightScreenCaptureAccess() -> u32;
    /// The windows of the machine, as a dictionary per window. The array is
    /// owned by the caller.
    pub fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: CGWindowID) -> CFArrayRef;
    /// Make a source of events of a state of the machine. It is owned.
    pub fn CGEventSourceCreate(state_id: c_int) -> CGEventSourceRef;
    /// Make an event of the mouse at a place.
    pub fn CGEventCreateMouseEvent(
        source: CGEventSourceRef,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> CGEventRef;
    /// Make an event of a key of the keyboard, by its virtual key.
    pub fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        keycode: CGKeyCode,
        key_down: u8,
    ) -> CGEventRef;
    /// Make an event of the wheel. The rest of the arguments are the turns
    /// of each wheel, and there are as many as `wheel_count` says.
    pub fn CGEventCreateScrollWheelEvent(
        source: CGEventSourceRef,
        units: u32,
        wheel_count: u32,
        ...
    ) -> CGEventRef;
    /// Make an event of nothing, to read the state of the machine from.
    pub fn CGEventCreate(source: CGEventSourceRef) -> CGEventRef;
    /// Put an event into the stream of the machine.
    pub fn CGEventPost(tap_location: u32, event: CGEventRef);
    /// Post a `CGEvent` directly to a specific process by PID (`macOS 10.11+`).
    pub fn CGEventPostToPid(pid: c_int, event: CGEventRef);
    /// Write a field of an event.
    pub fn CGEventSetIntegerValueField(event: CGEventRef, field: CGEventField, value: i64);
    /// Write the modifiers an event carries.
    pub fn CGEventSetFlags(event: CGEventRef, flags: CGEventFlags);
    /// Write the characters a keyboard event types, whatever key it is.
    pub fn CGEventKeyboardSetUnicodeString(
        event: CGEventRef,
        length: std::ffi::c_ulong,
        string: *const u16,
    );
    /// Where an event happened, in the points of the screen.
    pub fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    /// Put the pointer at a place, without an event of a movement.
    pub fn CGWarpMouseCursorPosition(point: CGPoint) -> CGError;
    /// Whether a key is down in a state of the machine. The answer is the
    /// `bool_t` of the kernel, which is a word of thirty-two bits.
    pub fn CGEventSourceKeyState(state_id: c_int, key: CGKeyCode) -> u32;
    /// Whether a button of the mouse is down in a state of the machine.
    pub fn CGEventSourceButtonState(state_id: c_int, button: u32) -> u32;
    /// The modifiers that are down in a state of the machine.
    pub fn CGEventSourceFlagsState(state_id: c_int) -> CGEventFlags;
    /// How long ago the last event of a kind was, in seconds.
    pub fn CGEventSourceSecondsSinceLastEventType(state_id: c_int, event_type: u32) -> f64;
    /// Create a CoreGraphics event tap for observing or filtering HID/session input.
    pub fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    /// Enable or re-enable an event tap.
    pub fn CGEventTapEnable(tap: CFMachPortRef, enable: u8);
    /// Read the modifier flags carried by an event.
    pub fn CGEventGetFlags(event: CGEventRef) -> CGEventFlags;
    /// Read an integer field from an event.
    pub fn CGEventGetIntegerValueField(event: CGEventRef, field: CGEventField) -> i64;
    /// Read the Unicode text generated by a keyboard event under the active macOS layout.
    pub fn CGEventKeyboardGetUnicodeString(
        event: CGEventRef,
        max_string_length: std::ffi::c_ulong,
        actual_string_length: *mut std::ffi::c_ulong,
        unicode_string: *mut u16,
    );
}

// -- the Accessibility ------------------------------------------------------------

/// An element of the tree of the Accessibility: a window, a control, an
/// application.
pub type AXUIElementRef = *mut c_void;
/// A value of the Accessibility: a point, a size, a range.
pub type AXValueRef = *mut c_void;
/// The answer of a call of the Accessibility.
pub type AXError = c_int;
/// The kind of a value of the Accessibility.
pub type AXValueType = u32;

/// `kAXErrorSuccess`.
pub const AX_SUCCESS: AXError = 0;
/// `kAXErrorIllegalArgument`.
pub const AX_ILLEGAL_ARGUMENT: AXError = -25201;
/// `kAXErrorInvalidUIElement`: the element went away.
pub const AX_INVALID_ELEMENT: AXError = -25202;
/// `kAXErrorCannotComplete`: the application did not answer in time, or it
/// is busy.
pub const AX_CANNOT_COMPLETE: AXError = -25204;
/// `kAXErrorAttributeUnsupported`: the element has no such attribute.
pub const AX_ATTRIBUTE_UNSUPPORTED: AXError = -25205;
/// `kAXErrorActionUnsupported`.
pub const AX_ACTION_UNSUPPORTED: AXError = -25206;
/// `kAXErrorAPIDisabled`: the person has not allowed the process in.
pub const AX_API_DISABLED: AXError = -25211;

/// `kAXValueCGPointType`.
pub const AX_VALUE_CGPOINT: AXValueType = 1;
/// `kAXValueCGSizeType`.
pub const AX_VALUE_CGSIZE: AXValueType = 2;

/// The names of the attributes and of the actions of the tree, the way the
/// applications match them. They are strings of the SDK whose value is the
/// name, and the tree makes them when it asks.
pub const AX_TITLE: &str = "AXTitle";
/// The role of an element: "AXWindow", "AXButton", "AXTextField" and the like.
pub const AX_ROLE: &str = "AXRole";
/// The elements inside one.
pub const AX_CHILDREN: &str = "AXChildren";
/// The windows of an application.
pub const AX_WINDOWS: &str = "AXWindows";
/// The window that has the focus in an application.
pub const AX_FOCUSED_WINDOW: &str = "AXFocusedWindow";
/// The application that has the focus.
pub const AX_FOCUSED_APPLICATION: &str = "AXFocusedApplication";
/// The corner at the top left of an element.
pub const AX_POSITION: &str = "AXPosition";
/// The size of an element.
pub const AX_SIZE: &str = "AXSize";
/// Whether a window is minimized.
pub const AX_MINIMIZED: &str = "AXMinimized";
/// Whether an application is hidden (`Cmd+H`).
pub const AX_HIDDEN: &str = "AXHidden";
/// The button that closes a window.
pub const AX_CLOSE_BUTTON: &str = "AXCloseButton";
/// The button that minimizes a window: the yellow one, that puts the window
/// into the Dock.
pub const AX_MINIMIZE_BUTTON: &str = "AXMinimizeButton";
/// The button that zooms a window: the green one, that adjusts the size of
/// the window.
pub const AX_ZOOM_BUTTON: &str = "AXZoomButton";
/// The value of a control: the text of a field, the state of a check box.
pub const AX_VALUE: &str = "AXValue";
/// Whether a control takes the input.
pub const AX_ENABLED: &str = "AXEnabled";
/// Whether an application is the one in front.
pub const AX_FRONTMOST: &str = "AXFrontmost";
/// The main window of an application.
pub const AX_MAIN_WINDOW: &str = "AXMainWindow";
/// The action of pressing a control.
pub const AX_PRESS: &str = "AXPress";
/// The action of bringing a window to the front.
pub const AX_RAISE: &str = "AXRaise";

/// The size of the buffer of the path of a program.
///
/// `MAXPATHLEN` of the SDK of the BSD.
pub const MAXPATHLEN: usize = 1024;

/// Flavor for `proc_pidinfo` returning a `ProcBsdInfo` (`PROC_PIDTBSDINFO`).
pub const PROC_PIDTBSDINFO: c_int = 3;

/// `struct proc_bsdinfo` from `<sys/proc_info.h>` (136 bytes on 64-bit macOS,
/// Intel and Apple Silicon alike, since macOS 10.5).
#[repr(C)]
pub struct ProcBsdInfo {
    pub pbi_flags: u32,
    pub pbi_status: u32,
    pub pbi_xstatus: u32,
    pub pbi_pid: u32,
    pub pbi_ppid: u32,
    pub pbi_uid: u32,
    pub pbi_gid: u32,
    pub pbi_ruid: u32,
    pub pbi_rgid: u32,
    pub pbi_svuid: u32,
    pub pbi_svgid: u32,
    pub rfu_1: u32,
    pub pbi_comm: [u8; 16],
    pub pbi_name: [u8; 32],
    pub pbi_nfiles: u32,
    pub pbi_pgid: u32,
    pub pbi_pjobc: u32,
    pub e_tdev: u32,
    pub e_tpgid: u32,
    pub pbi_nice: i32,
    pub pbi_start_tvsec: u64,
    pub pbi_start_tvusec: u64,
}

// WHY no `#[link]`: the calls of `proc_pidpath` and `proc_pidinfo` are in the
// C library of the system -- the `libproc` of the SDK is a part of it and not
// a library of its own -- and the C library is the one that every program of a
// Mac links.
unsafe extern "C" {
    /// The path of the program of a process, written into the buffer.
    ///
    /// WHY the call of the kernel: the listing of CoreGraphics carries the
    /// number of the process and not the file of it, and the criterion of
    /// the executable of the machine compares the name of the file. The
    /// kernel answers the path of the program of a process that it lets be
    /// read, and it refuses the ones of the other users.
    ///
    /// The answer is the number of the bytes written, and it is zero when
    /// the kernel does not let the path be read.
    pub fn proc_pidpath(pid: c_int, buffer: *mut c_void, buffersize: u32) -> c_int;

    /// Query kernel process information (`libproc.h`).
    pub fn proc_pidinfo(
        pid: c_int,
        flavor: c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    /// Whether the person allowed this process into the Accessibility.
    pub fn AXIsProcessTrusted() -> u8;
    /// The root of the tree of the Accessibility of an application.
    pub fn AXUIElementCreateApplication(pid: c_int) -> AXUIElementRef;
    /// The root of the tree of every application. It is owned.
    pub fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    /// Read an attribute of an element. The value is owned by the caller
    /// when the call answers success.
    pub fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    /// Write an attribute of an element.
    pub fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    /// Make an element do an action.
    pub fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> AXError;
    /// Read a value of the Accessibility into the shape of its kind.
    pub fn AXValueGetValue(value: AXValueRef, the_type: AXValueType, value: *mut c_void) -> u8;
    /// Make a value of the Accessibility. It is owned.
    pub fn AXValueCreate(the_type: AXValueType, value: *const c_void) -> AXValueRef;
}

// -- the Objective-C of the Foundation ---------------------------------------------

/// A class of the runtime of Objective-C.
pub type ObjClass = *mut c_void;
/// A selector of the runtime of Objective-C.
pub type ObjSelector = *const c_void;
/// An object of the runtime of Objective-C.
pub type ObjObject = *mut c_void;

// The two frameworks of the Objective-C: the AppKit and the Foundation.
// One attribute for each of them, and the lint that says that the
// attributes are repeated does not know that the names of them are not.
#[allow(clippy::duplicated_attributes)]
#[link(name = "AppKit", kind = "framework")]
#[link(name = "Foundation", kind = "framework")]
#[link(name = "objc")]
unsafe extern "C" {
    /// The class of a name.
    pub fn objc_getClass(name: *const c_char) -> ObjClass;
    /// The selector of a name.
    pub fn sel_registerName(name: *const c_char) -> ObjSelector;
    /// The dispatch of the runtime. It has no signature of its own: every
    /// call goes through the signature of the method it makes.
    pub fn objc_msgSend();
}

// -- the Carbon of the hotkeys ----------------------------------------------------

/// An event of Carbon: opaque.
pub type EventRef = *mut c_void;
/// The target an event goes to: opaque.
pub type EventTargetRef = *mut c_void;
/// A handler that was installed: opaque.
pub type EventHandlerRef = *mut c_void;
/// The call of a handler, while it runs: opaque.
pub type EventHandlerCallRef = *mut c_void;
/// A hotkey that was registered: opaque.
pub type EventHotKeyRef = *mut c_void;
/// The answer of a call of Carbon: nought when it did what was asked.
pub type OSStatus = c_int;

/// The identifier of a hotkey: the number the tree gives it, and a
/// signature that says it is the one of the tree.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct EventHotKeyID {
    /// The four characters that say the hotkey is ours.
    pub signature: u32,
    /// The number of the hotkey among the ones of the script.
    pub id: u32,
}

/// The class and the kind of the events a handler takes.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct EventTypeSpec {
    /// The class: the keyboard, for a hotkey.
    pub event_class: u32,
    /// The kind: a hotkey pressed, or released.
    pub event_kind: u32,
}

/// The two identifiers are two words of thirty-two bits.
const _: () = assert!(std::mem::size_of::<EventHotKeyID>() == 8);
const _: () = assert!(std::mem::size_of::<EventTypeSpec>() == 8);

/// The handler of Carbon: the call, the event, and the thing the installer
/// asked to be handed back.
pub type EventHandlerUPP =
    Option<unsafe extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> OSStatus>;

/// `noErr`.
pub const NO_ERR: OSStatus = 0;
/// `kEventClassKeyboard`: the four characters `keyb`.
pub const EVENT_CLASS_KEYBOARD: u32 = 1801812322;
/// `kEventHotKeyPressed`.
pub const EVENT_HOT_KEY_PRESSED: u32 = 5;
/// `kEventHotKeyReleased`.
pub const EVENT_HOT_KEY_RELEASED: u32 = 6;
/// `kEventParamDirectObject`: the four characters `----`.
pub const EVENT_PARAM_DIRECT_OBJECT: u32 = 757935405;
/// `typeEventHotKeyID`: the four characters `hkid`.
pub const TYPE_EVENT_HOT_KEY_ID: u32 = 1751869796;
/// `kEventDurationForever`: the time of a call that waits for an event and
/// has nothing else to do. It is a double, like every time of Carbon.
pub const EVENT_DURATION_FOREVER: f64 = -1.0;
/// `cmdKey`.
pub const CARBON_COMMAND: u32 = 0x100;
/// `shiftKey`.
pub const CARBON_SHIFT: u32 = 0x200;
/// `optionKey`.
pub const CARBON_OPTION: u32 = 0x800;
/// `controlKey`.
pub const CARBON_CONTROL: u32 = 0x1000;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    /// The target every event goes through before it reaches a handler.
    pub fn GetEventDispatcherTarget() -> EventTargetRef;
    /// Install a handler for the kinds of events of a list.
    pub fn InstallEventHandler(
        in_target: EventTargetRef,
        in_handler: EventHandlerUPP,
        in_num_types: std::ffi::c_ulong,
        in_list: *const EventTypeSpec,
        in_user_data: *mut c_void,
        out_ref: *mut EventHandlerRef,
    ) -> OSStatus;
    /// Register a hotkey. The virtual key comes first, then the modifiers,
    /// then the identifier, the target, the options, and the reference.
    pub fn RegisterEventHotKey(
        in_hot_key_code: u32,
        in_hot_key_modifiers: u32,
        in_hot_key_id: EventHotKeyID,
        in_target: EventTargetRef,
        in_options: u32,
        out_ref: *mut EventHotKeyRef,
    ) -> OSStatus;
    /// Take a hotkey away.
    pub fn UnregisterEventHotKey(in_hot_key: EventHotKeyRef) -> OSStatus;
    /// Take a handler away.
    pub fn RemoveEventHandler(in_handler: EventHandlerRef) -> OSStatus;
    /// Wait for the next event, at most for a time in seconds.
    pub fn ReceiveNextEvent(
        in_num_types: std::ffi::c_ulong,
        in_list: *const EventTypeSpec,
        in_timeout: f64,
        in_pull_event: Boolean,
        out_event: *mut EventRef,
    ) -> OSStatus;
    /// Send an event to the handlers of a target. The event is released by
    /// the caller afterwards.
    pub fn SendEventToEventTarget(the_event: EventRef, the_target: EventTargetRef) -> OSStatus;
    /// Release an event that was pulled.
    pub fn ReleaseEvent(the_event: EventRef);
    /// The kind of an event.
    pub fn GetEventKind(in_event: EventRef) -> u32;
    /// Read a parameter of an event.
    pub fn GetEventParameter(
        in_event: EventRef,
        in_name: u32,
        in_desired_type: u32,
        out_actual_type: *mut u32,
        in_buffer_size: std::ffi::c_ulong,
        out_actual_size: *mut std::ffi::c_ulong,
        out_data: *mut c_void,
    ) -> OSStatus;
    /// Current keyboard input source (`TISInputSourceRef`, owned by caller).
    pub fn TISCopyCurrentKeyboardInputSource() -> CFTypeRef;
    /// Read a property (such as `kTISPropertyInputSourceID`) from a `TISInputSourceRef`.
    pub fn TISGetInputSourceProperty(source: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    /// Property key for the reverse-DNS input source ID (e.g. `com.apple.keylayout.US`).
    pub static kTISPropertyInputSourceID: CFStringRef;
}

// -- the C library ----------------------------------------------------------------

unsafe extern "C" {
    /// The thread the call is made on.
    fn pthread_self() -> *mut c_void;
    /// The port of the kernel that names a thread.
    fn pthread_mach_thread_np(thread: *mut c_void) -> u32;
}

/// The number the kernel gives the thread of the call.
///
/// It is the identity of the thread the way the kernel keeps it, which is
/// what a thread id is on a Mac: the Rust thread has no number of its own,
/// and `gettid` of Linux is not there.
pub fn the_current_thread() -> u32 {
    unsafe { pthread_mach_thread_np(pthread_self()) }
}

// -- CoreAudio --------------------------------------------------------------------

/// A device of the sound.
pub type AudioObjectID = u32;

/// The address of a property of an object of the sound: what is asked, of
/// which stream, and of which channel.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct AudioObjectPropertyAddress {
    /// The property.
    pub selector: u32,
    /// The stream: the input, the output, or the whole object.
    pub scope: u32,
    /// The channel. The main one is the object itself.
    pub element: u32,
}

/// The address is three words of thirty-two bits.
const _: () = assert!(std::mem::size_of::<AudioObjectPropertyAddress>() == 12);

/// `kAudioObjectSystemObject`: the machine, which holds the devices.
pub const AUDIO_SYSTEM_OBJECT: AudioObjectID = 1;
/// `kAudioObjectPropertyScopeGlobal`.
pub const AUDIO_SCOPE_GLOBAL: u32 = u32::from_be_bytes(*b"glob");
/// `kAudioObjectPropertyScopeOutput`.
pub const AUDIO_SCOPE_OUTPUT: u32 = u32::from_be_bytes(*b"outp");
/// `kAudioObjectPropertyScopeInput`.
pub const AUDIO_SCOPE_INPUT: u32 = u32::from_be_bytes(*b"inpt");
/// `kAudioObjectPropertyElementMain`.
pub const AUDIO_ELEMENT_MAIN: u32 = 0;
/// `kAudioHardwarePropertyDevices`.
pub const AUDIO_DEVICES: u32 = u32::from_be_bytes(*b"dev#");
/// `kAudioHardwarePropertyDefaultInputDevice`.
pub const AUDIO_DEFAULT_INPUT: u32 = u32::from_be_bytes(*b"dIn ");
/// `kAudioHardwarePropertyDefaultOutputDevice`.
pub const AUDIO_DEFAULT_OUTPUT: u32 = u32::from_be_bytes(*b"dOut");
/// `kAudioObjectPropertyName`: the name of a device, as a string of
/// CoreFoundation that the caller releases.
pub const AUDIO_NAME: u32 = u32::from_be_bytes(*b"lnam");
/// `kAudioDevicePropertyMute`: mute state (`u32`, 0 or 1) of a device stream.
pub const AUDIO_MUTE: u32 = u32::from_be_bytes(*b"mute");
/// `kAudioDevicePropertyVolumeScalar`: per-channel scalar volume (`f32` in `0.0..=1.0`).
pub const AUDIO_VOLUME_SCALAR: u32 = u32::from_be_bytes(*b"volm");
/// `kAudioHardwareServiceDeviceProperty_VirtualMainVolume`: virtual main volume (`f32` in `0.0..=1.0`).
pub const AUDIO_VIRTUAL_MAIN_VOLUME: u32 = u32::from_be_bytes(*b"vmvc");

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    /// Read a property of an object of the sound. The size that goes in is
    /// the room of the block, and the size that comes out is what was read.
    pub fn AudioObjectGetPropertyData(
        object: AudioObjectID,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        out: *mut c_void,
    ) -> OSStatus;
    /// Write a property of an audio object (e.g. `kAudioDevicePropertyMute`).
    pub fn AudioObjectSetPropertyData(
        object: AudioObjectID,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: u32,
        data: *const c_void,
    ) -> OSStatus;
}

// -- the Mach ---------------------------------------------------------------------

/// The answer of the kernel of Mach when the call did what it was asked.
pub const KERN_SUCCESS: i32 = 0;

/// A port of the kernel of Mach: the task, the thread, the space of memory.
pub type MachPort = u32;

unsafe extern "C" {
    /// The task of the process: the space of memory that the process has.
    ///
    /// WHY the static: `mach_task_self_` is a symbol of data on Darwin,
    /// and not a function that gives the port.
    #[link_name = "mach_task_self_"]
    pub static MACH_TASK_SELF: MachPort;

    /// Read the memory of a task into a block of bytes.
    ///
    /// WHY the overwrite: the kernel writes into the block of the caller,
    /// and it says how many bytes it wrote.
    pub fn mach_vm_read_overwrite(
        target_task: MachPort,
        address: u64,
        size: u64,
        data: u64,
        out_size: *mut u64,
    ) -> i32;

    /// Write a block of bytes into the memory of a task.
    pub fn mach_vm_write(
        target_task: MachPort,
        address: u64,
        data: u64,
        data_count: u32,
    ) -> i32;
}
