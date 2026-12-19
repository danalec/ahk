//! An X11 desktop, driven through Xlib and XTEST resolved at runtime.
//!
//! WHY: the uinput keyboard and the absolute pointer in `desktop.rs` only
//! work on Linux with `/dev/uinput`, and uinput injects events *below* the
//! display server, so it cannot follow X11 focus. FreeBSD has no uinput at
//! all. XTEST is the one interface that reaches an X server as a real
//! input device on both hosts and honours the server's focus, so an X11
//! session (Xorg, XWayland or FreeBSD X11) needs this backend.
//!
//! The backend is **additive**. Nothing in `desktop.rs` is changed: the
//! caller selects it with `AHK_DESKTOP=x11` (see `crate::desktop_kind`),
//! asks `crate::x11_available()`, and uses the `Keyboard`/`Pointer`/`Screen`/
//! `Windows` implementations here. `DISPLAY` comes from `AHK_DISPLAY` or
//! `DISPLAY`, defaulting to `:0`.
//!
//! No X11 library is linked at build time. `libX11.so.6` and `libXtst.so.6`
//! are opened with `dlopen` on the first call and every function pointer is
//! resolved with `dlsym`, so a machine without X11 still builds, links and
//! runs — every method then answers a clear `Err` instead of panicking.
//! `XDestroyImage` and `XGetPixel` are Xlib **macros**, not symbols, so they
//! are deliberately absent from the table: the image is released with
//! `XFree` and its pixels are read straight out of `XImage->data`.
//!
//! `libXext.so.6` is opened the same way, and it is **optional**: it holds
//! the SHAPE extension, the one that carries the region of a window. A
//! machine without it loses the region and nothing else — the symbols of the
//! other two libraries stay resolved.

use std::ffi::{
    CStr, CString, c_char, c_int, c_long, c_short, c_uchar, c_uint, c_ushort, c_ulong, c_void,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI8, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, TheOriginOfTheMenu, Timers, TitleMatch, WindowAnswer, Windows, WindowsChange, WindowsRead};

// ---------------------------------------------------------------------------
// The SHAPE extension: the region of a window.
// ---------------------------------------------------------------------------

/// A rectangle of the X11, in the shape the protocol carries it.
///
/// WHY it is declared here and not in the table of the symbols: it is a
/// STRUCT, not a call, and the calls of the extension take a pointer to it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct XRectangle {
    /// The left of the rectangle.
    pub x: c_short,
    /// The top of the rectangle.
    pub y: c_short,
    /// How wide the rectangle is.
    pub width: c_ushort,
    /// How tall the rectangle is.
    pub height: c_ushort,
}

/// The region of the window itself: the shape that the window lets through.
pub(crate) const SHAPE_BOUNDING: c_int = 0;
/// The operation that puts the region there, taking the place of the old one.
pub(crate) const SHAPE_SET: c_int = 0;
/// The rectangles of a region are not in any order.
pub(crate) const UNSORTED: c_int = 0;

/// The shape that the X server holds for a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TheShapeOfTheServer {
    /// Whether the window has a shape of its own.
    pub shaped: bool,
    /// The left of the shape.
    pub x: i64,
    /// The top of the shape.
    pub y: i64,
    /// How wide the shape is.
    pub width: i64,
    /// How tall the shape is.
    pub height: i64,
}

impl TheShapeOfTheServer {
    /// The shape, as the text of a reason.
    pub fn answer(&self) -> String {
        if !self.shaped {
            return "no shape at all".to_string();
        }
        format!("{},{} {}x{}", self.x, self.y, self.width, self.height)
    }
}

// ---------------------------------------------------------------------------
// The FFI seam: every `unsafe` in this file lives inside this module.
// ---------------------------------------------------------------------------

/// The Xlib / XTEST calls, resolved once at runtime.
///
/// WHY one table, one state: the two libraries are opened together and a
/// missing library or symbol must make *every* wrapper answer "absent", not
/// just the one that happened to be called first. `STATE` gates the load so
/// only the thread that wins `0 -> 2` writes `PTRS`, and readers spin until
/// it leaves `2`, so there is no torn read.
mod ffi {
    use super::*;

    /// The runtime soname of Xlib, NUL-terminated for `dlopen`.
    const LIBX11: &[u8] = b"libX11.so.6\0";
    /// The runtime soname of the XTEST extension library.
    const LIBXTST: &[u8] = b"libXtst.so.6\0";
    /// The runtime soname of the Xext library, where the SHAPE extension is.
    ///
    /// WHY it is optional: the SHAPE extension is the region of a window,
    /// and a machine without it loses that one capability -- not the
    /// keyboard, not the pointer and not the screen. Measured on the box
    /// (pod158c, the X server of the session): the extension is there and
    /// it is version 1.1.
    const LIBXEXT: &[u8] = b"libXext.so.6\0";
    /// The runtime soname of the RandR library, where the extension of
    /// the monitors is.
    ///
    /// WHY it is optional: the extension carries the rectangles of the
    /// monitors of the screen, and a machine without it loses that one
    /// answer -- the keyboard, the pointer and the windows stay.
    const LIBXRANDR: &[u8] = b"libXrandr.so.2\0";
    /// The runtime soname of the XInput2 library, used for raw global keyboard
    /// and mouse hooks (hotstrings, hook hotkeys, and `InputHook`) on X11 hosts
    /// without Linux `evdev` (FreeBSD X11, or Linux X11 without `/dev/input`).
    const LIBXI: &[u8] = b"libXi.so.6\0";
    /// `RTLD_LAZY`; `RTLD_LOCAL` is zero on both Linux and FreeBSD.
    const RTLD_LAZY: c_int = 1;
    /// The number of resolved symbols.
    pub(super) const SYMBOL_COUNT: usize = 69;
    /// The symbols of the RandR extension that every machine has.
    ///
    /// WHY the four: the symbols of the extension are the last of the
    /// table of the symbols, and the answer of the monitors needs to
    /// know whether they are all there. The resources of the screen and
    /// the output that is the primary one are in every version of the
    /// extension, and the monitor API is not: the library of a FreeBSD
    /// has the one of the version 1.4 and not the one of the version
    /// 1.5.
    const XRR_CORE: [usize; 4] = [44, 45, 48, 49];
    /// The two symbols of the monitor API of the version 1.5 of the
    /// extension.
    const XRR_MONITORS_15: usize = 46;
    const XRR_MONITORS_15_COUNT: usize = 2;
    /// The two symbols of the monitor API of the version 1.4 of the
    /// extension.
    const XRR_MONITORS_14: usize = 50;
    const XRR_MONITORS_14_COUNT: usize = 2;

    /// The library a symbol belongs to.
    ///
    /// WHY a table and not a cut in the list: the symbols of Xlib and the
    /// ones of XTEST are mixed in the list, and `dlsym` on the handle of
    /// libXtst finds the symbols of Xlib only through the chain of the
    /// dependencies of it. The table says which library each symbol is in,
    /// so the answer does not depend on how libXtst was built.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Lib {
        /// A symbol of libX11.
        X11,
        /// A symbol of libXtst.
        Xtst,
        /// A symbol of libXext: the SHAPE extension.
        Xext,
        /// A symbol of libXrandr: the RandR extension.
        RandR,
        /// A symbol of libXi: the XInput2 extension (optional).
        Xi,
    }

    /// The symbols, in a FIXED order: entry `i` belongs to wrapper `i`.
    ///
    /// `XDestroyImage` and `XGetPixel` are macros and are therefore NOT
    /// here. Each name is a NUL-terminated C string, because `dlsym` takes
    /// one.
    #[rustfmt::skip]
    pub(super) const SYMBOLS: [&[u8]; SYMBOL_COUNT] = [
        b"XOpenDisplay\0",          // 0  Xlib
        b"XCloseDisplay\0",         // 1
        b"XDefaultRootWindow\0",    // 2
        b"XStringToKeysym\0",       // 3
        b"XKeysymToKeycode\0",      // 4
        b"XFlush\0",                // 5
        b"XGetImage\0",             // 6
        b"XFree\0",                 // 7
        b"XGetWindowProperty\0",    // 8
        b"XInternAtom\0",           // 9
        b"XQueryTree\0",            // 10
        b"XFetchName\0",            // 11
        b"XGetWindowAttributes\0",  // 12
        b"XRaiseWindow\0",          // 13
        b"XSetInputFocus\0",        // 14
        b"XPending\0",              // 15
        b"XNextEvent\0",            // 16
        b"XLookupString\0",         // 17
        b"XKeysymToString\0",       // 18
        b"XTestFakeKeyEvent\0",     // 19 Xtst
        b"XTestFakeButtonEvent\0",  // 20
        b"XTestFakeMotionEvent\0",  // 21
        b"XSetErrorHandler\0",      // 22
        b"XGetErrorText\0",         // 23
        b"XQueryPointer\0",        // 24
        b"XConvertSelection\0",     // 25
        b"XSetSelectionOwner\0",   // 26
        b"XGetSelectionOwner\0",   // 27
        b"XCreateSimpleWindow\0",  // 28
        b"XChangeProperty\0",      // 29
        b"XSendEvent\0",           // 30
        b"XMapWindow\0",          // 31
        b"XUnmapWindow\0",        // 32
        b"XGetGeometry\0",        // 33
        b"XDeleteProperty\0",     // 34
        b"XShapeQueryExtension\0",  // 35 Xext
        b"XShapeCombineRectangles\0", // 36
        b"XShapeCombineMask\0",     // 37
        b"XShapeQueryExtents\0",    // 38
        b"XQueryKeymap\0",         // 39
        b"XGrabKey\0",             // 40
        b"XUngrabKey\0",           // 41
        b"XSelectInput\0",         // 42
        b"XGetAtomName\0",         // 43
        b"XRRGetScreenResourcesCurrent\0", // 44 RandR
        b"XRRGetScreenResources\0", // 45
        b"XRRGetMonitorInfo\0",    // 46
        b"XRRFreeMonitorInfo\0",   // 47
        b"XRRFreeScreenResources\0", // 48
        b"XRRGetOutputPrimary\0",  // 49
        b"XRRGetMonitors\0",       // 50
        b"XRRFreeMonitors\0",      // 51
        b"XDefaultScreen\0",       // 52 Xlib
        b"XDisplayWidth\0",        // 53
        b"XDisplayWidthMM\0",      // 54
        b"XGetKeyboardControl\0",  // 55
        b"XQueryExtension\0",      // 56 Xlib
        b"XGetEventData\0",        // 57
        b"XFreeEventData\0",       // 58
        b"XGrabKeyboard\0",        // 59
        b"XUngrabKeyboard\0",      // 60
        b"XGetInputFocus\0",       // 61
        b"XIQueryVersion\0",       // 62 Xi (optional)
        b"XISelectEvents\0",       // 63
        b"XGrabPointer\0",         // 64 Xlib
        b"XUngrabPointer\0",       // 65
        b"XCreateWindow\0",        // 66
        b"XDestroyWindow\0",       // 67
        b"XTranslateCoordinates\0", // 68
    ];

    /// The library of each symbol, in the order of `SYMBOLS`.
    ///
    /// WHY one entry per symbol: the list of the names is the list of the
    /// wrappers, and the table says where each one is looked for. Only
    /// the three `XTestFake*` calls are of libXtst, only the four
    /// `XShape*` calls are of libXext, only the eight `XRR*` calls are
    /// of libXrandr, and only the two `XI*` calls are of libXi; every other
    /// one is of libX11.
    #[rustfmt::skip]
    pub(super) const LIBRARIES: [Lib; SYMBOL_COUNT] = [
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::X11, Lib::X11, Lib::X11,
        Lib::Xtst, Lib::Xtst, Lib::Xtst,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::Xext, Lib::Xext, Lib::Xext, Lib::Xext,
        Lib::X11,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::RandR, Lib::RandR, Lib::RandR, Lib::RandR, Lib::RandR, Lib::RandR,
        Lib::RandR, Lib::RandR,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
        Lib::Xi, Lib::Xi,
        Lib::X11, Lib::X11, Lib::X11, Lib::X11, Lib::X11,
    ];

    const _: () = assert!(SYMBOLS.len() == SYMBOL_COUNT);
    const _: () = assert!(LIBRARIES.len() == SYMBOL_COUNT);
    const _: () = assert!(std::mem::size_of::<*mut c_void>() == std::mem::size_of::<usize>());

    /// The resolved pointers. Written once by the `0 -> 2` winner.
    static mut PTRS: [*mut c_void; SYMBOL_COUNT] = [std::ptr::null_mut(); SYMBOL_COUNT];
    /// Load state: 0 = not tried, 2 = loading, 1 = ready, -1 = failed.
    static STATE: AtomicI8 = AtomicI8::new(0);

    /// Whether both libraries and every symbol resolved, resolving once.
    ///
    /// WHY: `crate::x11_available()` must be able to answer without a display
    /// and without repeating the `dlopen` on every call.
    pub(super) fn available() -> bool {
        ensure_loaded();
        STATE.load(Ordering::Acquire) == 1
    }

    /// Resolve every symbol once, on the first call.
    fn ensure_loaded() {
        let state = STATE.load(Ordering::Acquire);
        if state == 1 || state == -1 {
            return;
        }
        if STATE
            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            while STATE.load(Ordering::Acquire) == 2 {
                std::hint::spin_loop();
            }
            return;
        }
        let ok = unsafe { load_all() };
        STATE.store(if ok { 1 } else { -1 }, Ordering::Release);
    }

    /// `dlopen` both sonames and resolve the whole table into `PTRS`.
    ///
    /// # Safety
    /// Only the `STATE == 2` winner calls this, once, before `STATE` is
    /// published as ready.
    unsafe fn load_all() -> bool {
        unsafe {
            let xlib = dlopen(LIBX11.as_ptr().cast(), RTLD_LAZY);
            let xtst = dlopen(LIBXTST.as_ptr().cast(), RTLD_LAZY);
            if xlib.is_null() || xtst.is_null() {
                return false;
            }
            // The SHAPE extension is the one optional library: a machine
            // without it keeps the keyboard, the pointer and the screen,
            // and loses the region of a window.
            let xext = dlopen(LIBXEXT.as_ptr().cast(), RTLD_LAZY);
            // The RandR extension is optional in the same way: a machine
            // without it keeps everything and loses the monitors.
            let xrandr = dlopen(LIBXRANDR.as_ptr().cast(), RTLD_LAZY);
            // XInput2 is optional in the same way: a machine without libXi
            // keeps core X11 and XGrabKey hotkeys.
            let xi = dlopen(LIBXI.as_ptr().cast(), RTLD_LAZY);
            for (i, name) in SYMBOLS.iter().enumerate() {
                let handle = match LIBRARIES[i] {
                    Lib::X11 => Some(xlib),
                    Lib::Xtst => Some(xtst),
                    Lib::Xext => {
                        if xext.is_null() {
                            None
                        } else {
                            Some(xext)
                        }
                    }
                    Lib::RandR => {
                        if xrandr.is_null() {
                            None
                        } else {
                            Some(xrandr)
                        }
                    }
                    Lib::Xi => {
                        if xi.is_null() {
                            None
                        } else {
                            Some(xi)
                        }
                    }
                };
                let Some(handle) = handle else {
                    // The library is not there: the wrapper of this symbol
                    // answers "absent" and the region of a window says why.
                    PTRS[i] = std::ptr::null_mut();
                    continue;
                };
                PTRS[i] = dlsym(handle, name.as_ptr().cast());
                if PTRS[i].is_null() {
                    if LIBRARIES[i] == Lib::Xext
                        || LIBRARIES[i] == Lib::RandR
                        || LIBRARIES[i] == Lib::Xi
                    {
                        // The library is there but the symbol is not: the
                        // optional extension is simply unavailable.
                        continue;
                    }
                    // Leave the libraries loaded: a wrapper may still be
                    // called and must answer zero, not jump into an unloaded
                    // library through a stale pointer.
                    return false;
                }
            }
            // Deliberately no dlclose: the pointers live as long as the process.
            true
        }
    }

    /// The pointer for symbol `i`, or null when X11 is absent.
    fn sym(i: usize) -> *mut c_void {
        ensure_loaded();
        if STATE.load(Ordering::Acquire) != 1 {
            return std::ptr::null_mut();
        }
        unsafe { PTRS[i] }
    }

    /// Whether the RandR extension is there.
    ///
    /// WHY: the extension is optional, and a server without it answers a
    /// reason about the monitors and not a crash.
    pub(super) fn randr_is_there() -> bool {
        ensure_loaded();
        if STATE.load(Ordering::Acquire) != 1 {
            return false;
        }
        unsafe { XRR_CORE.iter().all(|i| !PTRS[*i].is_null()) }
    }

    /// Whether the library of the machine has the monitor API of the version
    /// 1.5 of the extension.
    ///
    /// WHY the question: the library of a FreeBSD has the API of the version
    /// 1.4 and not the one of the version 1.5, and the monitors of such a
    /// machine are read with the other pair.
    pub(super) fn randr_has_the_monitors_of_15() -> bool {
        ensure_loaded();
        if STATE.load(Ordering::Acquire) != 1 {
            return false;
        }
        unsafe {
            (XRR_MONITORS_15..XRR_MONITORS_15 + XRR_MONITORS_15_COUNT)
                .all(|i| !PTRS[i].is_null())
        }
    }

    /// Whether the library of the machine has the monitor API of the version
    /// 1.4 of the extension.
    pub(super) fn randr_has_the_monitors_of_14() -> bool {
        ensure_loaded();
        if STATE.load(Ordering::Acquire) != 1 {
            return false;
        }
        unsafe {
            (XRR_MONITORS_14..XRR_MONITORS_14 + XRR_MONITORS_14_COUNT)
                .all(|i| !PTRS[i].is_null())
        }
    }

    /// Whether the XInput2 extension library (`libXi.so.6`) is resolved.
    pub(super) fn xi_is_there() -> bool {
        ensure_loaded();
        if STATE.load(Ordering::Acquire) != 1 {
            return false;
        }
        unsafe { !PTRS[62].is_null() && !PTRS[63].is_null() }
    }

    /// Generate one safe wrapper around a resolved Xlib/XTEST call.
    ///
    /// WHY safe: all `unsafe` is confined to this generated body, so the
    /// rest of the backend never writes an `unsafe` block. A missing library
    /// answers the zero value, which the caller reports as a clear `Err`.
    macro_rules! xfn {
        ($idx:expr, $name:ident ( $($a:ident : $t:ty),* ) -> $r:ty) => {
            #[allow(non_snake_case, clippy::too_many_arguments)]
            #[doc = concat!("The `", stringify!($name), "` X11 call, resolved at runtime.")]
            pub(super) fn $name($($a: $t),*) -> $r {
                const _: () = assert!(($idx as usize) < SYMBOL_COUNT);
                let p = sym($idx);
                if p.is_null() {
                    return unsafe { std::mem::zeroed::<$r>() };
                }
                unsafe {
                    let f: unsafe extern "C" fn($($t),*) -> $r = std::mem::transmute(p);
                    f($($a),*)
                }
            }
        };
    }

    #[rustfmt::skip]
    xfn!(0, XOpenDisplay(name: *const c_char) -> *mut c_void);
    #[rustfmt::skip]
    xfn!(1, XCloseDisplay(d: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(2, XDefaultRootWindow(d: *mut c_void) -> c_ulong);
    #[rustfmt::skip]
    xfn!(3, XStringToKeysym(name: *const c_char) -> c_ulong);
    #[rustfmt::skip]
    xfn!(4, XKeysymToKeycode(d: *mut c_void, ks: c_ulong) -> c_uchar);
    #[rustfmt::skip]
    xfn!(5, XFlush(d: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(6, XGetImage(d: *mut c_void, drawable: c_ulong, x: c_int, y: c_int, w: c_uint, h: c_uint, plane_mask: c_ulong, format: c_int) -> *mut c_void);
    #[rustfmt::skip]
    xfn!(7, XFree(p: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(8, XGetWindowProperty(d: *mut c_void, w: c_ulong, property: c_ulong, long_offset: c_long, long_length: c_long, delete: c_int, req_type: c_ulong, actual_type: *mut c_ulong, actual_format: *mut c_int, nitems: *mut c_ulong, bytes_after: *mut c_ulong, prop: *mut *mut c_uchar) -> c_int);
    #[rustfmt::skip]
    xfn!(9, XInternAtom(d: *mut c_void, name: *const c_char, only_if_exists: c_int) -> c_ulong);
    #[rustfmt::skip]
    xfn!(10, XQueryTree(d: *mut c_void, w: c_ulong, root: *mut c_ulong, parent: *mut c_ulong, children: *mut *mut c_ulong, count: *mut c_uint) -> c_int);
    #[rustfmt::skip]
    xfn!(11, XFetchName(d: *mut c_void, w: c_ulong, name: *mut *mut c_char) -> c_int);
    #[rustfmt::skip]
    xfn!(12, XGetWindowAttributes(d: *mut c_void, w: c_ulong, attrs: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(13, XRaiseWindow(d: *mut c_void, w: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(14, XSetInputFocus(d: *mut c_void, focus: c_ulong, revert_to: c_int, time: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(15, XPending(d: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(16, XNextEvent(d: *mut c_void, event: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(17, XLookupString(event: *const c_void, buffer: *mut c_char, bytes: c_int, keysym: *mut c_ulong, status: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(18, XKeysymToString(ks: c_ulong) -> *const c_char);
    #[rustfmt::skip]
    xfn!(19, XTestFakeKeyEvent(d: *mut c_void, keycode: c_uint, is_press: c_int, delay: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(20, XTestFakeButtonEvent(d: *mut c_void, button: c_uint, is_press: c_int, delay: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(21, XTestFakeMotionEvent(d: *mut c_void, screen: c_int, x: c_int, y: c_int, delay: c_ulong) -> c_int);
    // `XSetErrorHandler`: the handler of the errors of the server.
    //
    // WHY the handler is a symbol of the table: Xlib's OWN handler prints
    // the error and EXITS the process. A capture the server refuses would
    // then take the runner with it, and the report of the run would be
    // empty -- the tree would answer nothing where it must answer the
    // reason.
    #[rustfmt::skip]
    xfn!(22, XSetErrorHandler(handler: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>) -> Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int>);
    // `XGetErrorText`: the name of an error of the server.
    #[rustfmt::skip]
    xfn!(23, XGetErrorText(d: *mut c_void, code: c_int, buffer: *mut c_char, length: c_int) -> c_int);
    // `XQueryPointer`: the place of the pointer on the screen.
    #[rustfmt::skip]
    xfn!(24, XQueryPointer(d: *mut c_void, w: c_ulong, root_return: *mut c_ulong, child_return: *mut c_ulong, root_x: *mut c_int, root_y: *mut c_int, win_x: *mut c_int, win_y: *mut c_int, mask_return: *mut c_uint) -> c_int);
    // `XConvertSelection`: the ask of a selection to its owner.
    #[rustfmt::skip]
    xfn!(25, XConvertSelection(d: *mut c_void, selection: c_ulong, target: c_ulong, property: c_ulong, requestor: c_ulong, time: c_ulong) -> c_int);
    // `XSetSelectionOwner`: the script becomes the owner of a selection.
    #[rustfmt::skip]
    xfn!(26, XSetSelectionOwner(d: *mut c_void, selection: c_ulong, owner: c_ulong, time: c_ulong) -> c_int);
    // `XGetSelectionOwner`: the window that owns a selection.
    #[rustfmt::skip]
    xfn!(27, XGetSelectionOwner(d: *mut c_void, selection: c_ulong) -> c_ulong);
    // `XCreateSimpleWindow`: the window of the script.
    #[rustfmt::skip]
    xfn!(28, XCreateSimpleWindow(d: *mut c_void, parent: c_ulong, x: c_int, y: c_int, width: c_uint, height: c_uint, border_width: c_uint, border: c_ulong, background: c_ulong) -> c_ulong);
    // `XChangeProperty`: the answer of the owner of a selection.
    #[rustfmt::skip]
    xfn!(29, XChangeProperty(d: *mut c_void, w: c_ulong, property: c_ulong, kind: c_ulong, format: c_int, mode: c_int, data: *const c_uchar, items: c_int) -> c_int);
    // `XSendEvent`: the answer of the owner, sent to the one that asked.
    #[rustfmt::skip]
    xfn!(30, XSendEvent(d: *mut c_void, w: c_ulong, propagate: c_int, mask: c_long, event: *mut c_void) -> c_int);
    // `XMapWindow`: the window of the script, shown.
    //
    // WHY it is shown: the X server accepts the ownership of a selection
    // only from a VIEWABLE window, and an unmapped one is refused with
    // a `BadWindow` -- the clipboard would then have no owner at all.
    #[rustfmt::skip]
    xfn!(31, XMapWindow(d: *mut c_void, w: c_ulong) -> c_int);
    // `XUnmapWindow`: the window is taken out of the screen.
    //
    // WHY it is here and not `XMapWindow` alone: the style of a window
    // says whether it is visible, and the X server has one call for each
    // side of that question.
    #[rustfmt::skip]
    xfn!(32, XUnmapWindow(d: *mut c_void, w: c_ulong) -> c_int);
    // `XGetGeometry`: the place and the size of a window.
    #[rustfmt::skip]
    xfn!(33, XGetGeometry(d: *mut c_void, drawable: c_ulong, root: *mut c_ulong, x: *mut c_int, y: *mut c_int, width: *mut c_uint, height: *mut c_uint, border_width: *mut c_uint, depth: *mut c_uint) -> c_int);
    // `XDeleteProperty`: a property of a window is taken away.
    //
    // WHY it is needed: the opacity of a window is a property, and a
    // window that has no opacity is a window without that property --
    // there is no value that means "the window is not transparent".
    #[rustfmt::skip]
    xfn!(34, XDeleteProperty(d: *mut c_void, w: c_ulong, property: c_ulong) -> c_int);
    // `XShapeQueryExtension`: the SHAPE extension of THIS display.
    //
    // WHY it comes before every other call of the extension: libXext
    // keeps the major opcode of the extension per display, and it is
    // this query that fills it in. Measured on the box (pod158c): a
    // client that calls the extension without asking for it first takes
    // the process down.
    #[rustfmt::skip]
    xfn!(35, XShapeQueryExtension(d: *mut c_void, event_base: *mut c_int, error_base: *mut c_int) -> c_int);
    // `XQueryKeymap`: the keys that are down.
    //
    // WHY the symbol is in the table: the X server keeps the state of the
    // keyboard, and `XQueryKeymap` is the call that answers it. The answer
    // is a bitmap of the keycodes: the bit of the keycode is in the byte
    // of it.
    #[rustfmt::skip]
    xfn!(39, XQueryKeymap(d: *mut c_void, keys: *mut c_uchar) -> c_int);
    // `XShapeCombineRectangles`: the region of a window, as rectangles.
    //
    // WHY it returns nothing: the shape of the extension is named by a
    // number (0 = the bounding one, 1 = the clip one), not by a handle.
    // The failure of the call is an error of the server, and the error
    // handler of the tree catches it.
    #[rustfmt::skip]
    xfn!(36, XShapeCombineRectangles(d: *mut c_void, dest: c_ulong, dest_kind: c_int, x_off: c_int, y_off: c_int, rects: *mut XRectangle, n_rects: c_int, op: c_int, ordering: c_int) -> c_int);
    // `XShapeCombineMask`: the region of a window, as a mask of pixels.
    //
    // WHY a null pixmap takes the region away: that is what the
    // extension says -- a mask of no pixmap is the region of the window
    // itself.
    #[rustfmt::skip]
    xfn!(37, XShapeCombineMask(d: *mut c_void, dest: c_ulong, dest_kind: c_int, x_off: c_int, y_off: c_int, src: c_ulong, op: c_int) -> c_int);
    // `XShapeQueryExtents`: the region the server holds for the window.
    //
    // WHY the read-back: a change that did not happen is never reported
    // as a change that did, and the only witness of the shape is the
    // server itself.
    #[rustfmt::skip]
    xfn!(38, XShapeQueryExtents(d: *mut c_void, window: c_ulong, bounding_shaped: *mut c_int, x_bounding: *mut c_int, y_bounding: *mut c_int, w_bounding: *mut c_uint, h_bounding: *mut c_uint, clip_shaped: *mut c_int, x_clip: *mut c_int, y_clip: *mut c_int, w_clip: *mut c_uint, h_clip: *mut c_uint) -> c_int);
    // `XGrabKey`: the key is taken when it is pressed.
    //
    // WHY the root window: the grab is passive, and the events of it go
    // to the client that made it -- the root window of the display is
    // the one that every client of the session shares.
    #[rustfmt::skip]
    xfn!(40, XGrabKey(d: *mut c_void, key: c_uint, modifiers: c_uint, root: c_ulong, owner: c_int, pointer_mode: c_int, keyboard_mode: c_int) -> c_int);
    // `XUngrabKey`: the grab of the key is taken away.
    #[rustfmt::skip]
    xfn!(41, XUngrabKey(d: *mut c_void, key: c_uint, modifiers: c_uint, root: c_ulong) -> c_int);
    // `XSelectInput`: the window is asked for the events.
    //
    // WHY the mask of the window: the grab gives the key that it takes,
    // and the release of a key is another event: a hotkey that fires
    // when the key comes up needs it.
    #[rustfmt::skip]
    xfn!(42, XSelectInput(d: *mut c_void, window: c_ulong, event_mask: c_long) -> c_int);
    // `XGetAtomName`: the name of an atom of the server.
    #[rustfmt::skip]
    xfn!(43, XGetAtomName(d: *mut c_void, atom: c_ulong) -> *mut c_char);
    // `XRRGetScreenResourcesCurrent`: the outputs of the screen, as they
    // are now.
    #[rustfmt::skip]
    xfn!(44, XRRGetScreenResourcesCurrent(d: *mut c_void, window: c_ulong) -> *mut c_void);
    // `XRRGetScreenResources`: the outputs of the screen, as they were
    // when the server last answered.
    //
    // WHY the two: the first one needs the version 1.3 of the extension,
    // and the second one is the answer of the older servers.
    #[rustfmt::skip]
    xfn!(45, XRRGetScreenResources(d: *mut c_void, window: c_ulong) -> *mut c_void);
    // `XRRGetMonitorInfo`: the rectangle of one monitor of the screen.
    #[rustfmt::skip]
    xfn!(46, XRRGetMonitorInfo(d: *mut c_void, resources: *mut c_void, monitor: c_int) -> *mut c_void);
    // `XRRFreeMonitorInfo`: the rectangle is given back to the server.
    #[rustfmt::skip]
    xfn!(47, XRRFreeMonitorInfo(monitor_info: *mut c_void) -> ());
    // `XRRFreeScreenResources`: the outputs are given back to the server.
    #[rustfmt::skip]
    xfn!(48, XRRFreeScreenResources(resources: *mut c_void) -> ());
    // `XRRGetOutputPrimary`: the output that the server calls the primary
    // one.
    #[rustfmt::skip]
    xfn!(49, XRRGetOutputPrimary(d: *mut c_void, window: c_ulong) -> c_int);
    // `XRRGetMonitors`: the monitors of the screen, all of them, in the
    // shape of the version 1.4 of the extension.
    //
    // WHY the call: the library of a FreeBSD has the monitor API of the
    // version 1.4 and not the one of the version 1.5, and the shape of the
    // monitor is the same in the two.
    #[rustfmt::skip]
    xfn!(50, XRRGetMonitors(d: *mut c_void, window: c_ulong, get_active: c_int, count: *mut c_int) -> *mut c_void);
    // `XRRFreeMonitors`: the monitors are given back to the server.
    #[rustfmt::skip]
    xfn!(51, XRRFreeMonitors(monitors: *mut c_void) -> ());
    /// Xlib `XKeyboardState` layout from `<X11/Xlib.h>`.
    #[repr(C)]
    pub(super) struct XKeyboardState {
        pub key_click_percent: c_int,
        pub bell_percent: c_int,
        pub bell_pitch: c_uint,
        pub bell_duration: c_uint,
        pub led_mask: c_ulong,
        pub global_auto_repeat: c_int,
        pub auto_repeats: [u8; 32],
    }
    #[rustfmt::skip]
    xfn!(52, XDefaultScreen(d: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(53, XDisplayWidth(d: *mut c_void, screen: c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(54, XDisplayWidthMM(d: *mut c_void, screen: c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(55, XGetKeyboardControl(d: *mut c_void, values: *mut XKeyboardState) -> c_int);
    #[rustfmt::skip]
    xfn!(56, XQueryExtension(d: *mut c_void, name: *const c_char, major_opcode: *mut c_int, first_event: *mut c_int, first_error: *mut c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(57, XGetEventData(d: *mut c_void, cookie: *mut c_void) -> c_int);
    #[rustfmt::skip]
    xfn!(58, XFreeEventData(d: *mut c_void, cookie: *mut c_void) -> ());
    #[rustfmt::skip]
    xfn!(59, XGrabKeyboard(d: *mut c_void, grab_window: c_ulong, owner_events: c_int, pointer_mode: c_int, keyboard_mode: c_int, time: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(60, XUngrabKeyboard(d: *mut c_void, time: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(61, XGetInputFocus(d: *mut c_void, focus_return: *mut c_ulong, revert_to_return: *mut c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(62, XIQueryVersion(d: *mut c_void, major: *mut c_int, minor: *mut c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(63, XISelectEvents(d: *mut c_void, win: c_ulong, masks: *mut c_void, num_masks: c_int) -> c_int);
    #[rustfmt::skip]
    xfn!(64, XGrabPointer(d: *mut c_void, grab_window: c_ulong, owner_events: c_int, event_mask: c_uint, pointer_mode: c_int, keyboard_mode: c_int, confine_to: c_ulong, cursor: c_ulong, time: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(65, XUngrabPointer(d: *mut c_void, time: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(66, XCreateWindow(d: *mut c_void, parent: c_ulong, x: c_int, y: c_int, w: c_uint, h: c_uint, bw: c_uint, depth: c_int, class: c_uint, visual: *mut c_void, valuemask: c_ulong, attributes: *mut c_void) -> c_ulong);
    #[rustfmt::skip]
    xfn!(67, XDestroyWindow(d: *mut c_void, w: c_ulong) -> c_int);
    #[rustfmt::skip]
    xfn!(68, XTranslateCoordinates(d: *mut c_void, src_w: c_ulong, dest_w: c_ulong, src_x: c_int, src_y: c_int, dest_x_return: *mut c_int, dest_y_return: *mut c_int, child_return: *mut c_ulong) -> c_int);

    // The libc dynamic loader, declared by hand (no `#[link]`, no crate).
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// Read a NUL-terminated string Xlib handed back, without taking it.
    pub(super) fn cstring(p: *const c_char) -> Option<String> {
        if p.is_null() {
            return None;
        }
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    /// `XGetWindowProperty`'s 32-bit first value, or `None` when absent.
    ///
    /// WHY: `_NET_ACTIVE_WINDOW` is a 32-bit property whose values Xlib
    /// stores in `unsigned long`s; only the low word is the window id.
    pub(super) fn property_first(prop: *mut c_uchar) -> Option<c_ulong> {
        if prop.is_null() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(prop.cast::<c_ulong>()) } & 0xffff_ffff)
    }

    /// The title of a window, or `None`; the name Xlib allocated is freed.
    pub(super) fn fetch_name(d: *mut c_void, w: c_ulong) -> Option<String> {
        let mut name: *mut c_char = std::ptr::null_mut();
        if XFetchName(d, w, &mut name) == 0 {
            return None;
        }
        let title = cstring(name);
        if !name.is_null() {
            XFree(name.cast());
        }
        title
    }

    /// The parent of a window in the tree; `None` when the server does not
    /// know the window. The array Xlib allocated for the children is freed.
    pub(super) fn the_parent_of(d: *mut c_void, w: c_ulong) -> Option<c_ulong> {
        let mut root: c_ulong = 0;
        let mut parent: c_ulong = 0;
        let mut children: *mut c_ulong = std::ptr::null_mut();
        let mut count: c_uint = 0;
        if XQueryTree(d, w, &mut root, &mut parent, &mut children, &mut count) == 0 {
            return None;
        }
        if !children.is_null() {
            XFree(children.cast());
        }
        Some(parent)
    }

    /// The children of a window in the tree; the array Xlib allocated is freed.
    pub(super) fn query_tree(d: *mut c_void, w: c_ulong) -> Vec<c_ulong> {
        let mut root: c_ulong = 0;
        let mut parent: c_ulong = 0;
        let mut children: *mut c_ulong = std::ptr::null_mut();
        let mut count: c_uint = 0;
        if XQueryTree(d, w, &mut root, &mut parent, &mut children, &mut count) == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        if !children.is_null() {
            for index in 0..count as usize {
                out.push(unsafe { *children.add(index) });
            }
            XFree(children.cast());
        }
        out
    }

    /// The 32-bit values of a property, in the order the server holds them.
    ///
    /// WHY the stride is a `long` and not four bytes: Xlib hands back the
    /// properties of 32 bits in an array of `long`, and each one of them
    /// keeps the place of a `long` in the array. The value itself is the
    /// low word, and the mask takes it.
    pub(super) fn property_u32_list(
        d: *mut c_void,
        w: c_ulong,
        property: c_ulong,
        limit: c_long,
    ) -> Vec<c_ulong> {
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let status = XGetWindowProperty(
            d,
            w,
            property,
            0,
            limit,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        let mut out = Vec::new();
        if status == 0 && actual_format == 32 && !data.is_null() {
            let stride = std::mem::size_of::<c_ulong>();
            let count = (items as usize).min(limit.max(0) as usize);
            for index in 0..count {
                let atom =
                    unsafe { std::ptr::read_unaligned(data.add(index * stride).cast::<c_ulong>()) };
                out.push(atom & 0xffff_ffff);
            }
        }
        if !data.is_null() {
            XFree(data.cast());
        }
        out
    }

    /// The atoms of a property that holds a list of atoms.
    ///
    /// WHY a call and not a copy: a list of atoms and a list of window ids
    /// have the same shape on the wire -- both are properties of 32 bits --
    /// and only the meaning of the numbers is different.
    pub(super) fn property_atoms(
        d: *mut c_void,
        w: c_ulong,
        property: c_ulong,
        limit: c_long,
    ) -> Vec<c_ulong> {
        property_u32_list(d, w, property, limit)
    }

    /// The 32-bit value of a property, or `None` when it has none.
    pub(super) fn property_u32(d: *mut c_void, w: c_ulong, property: c_ulong) -> Option<u32> {
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let status = XGetWindowProperty(
            d,
            w,
            property,
            0,
            1,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        let value = if status == 0 && actual_format == 32 && items > 0 && !data.is_null() {
            Some(unsafe { std::ptr::read_unaligned(data.cast::<c_ulong>()) } as u32)
        } else {
            None
        };
        if !data.is_null() {
            XFree(data.cast());
        }
        value
    }

    /// The bytes of a property that holds text, or an empty list.
    ///
    /// The limit is in the units of the protocol -- 32 bits each -- and
    /// the text of a property of eight bits is one byte per item.
    pub(super) fn property_bytes(
        d: *mut c_void,
        w: c_ulong,
        property: c_ulong,
        limit: c_long,
    ) -> Vec<u8> {
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let status = XGetWindowProperty(
            d,
            w,
            property,
            0,
            limit,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        let mut out = Vec::new();
        if status == 0 && actual_format == 8 && !data.is_null() {
            let count = (items as usize).min(limit.max(0) as usize * 4);
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(data, count) });
        }
        if !data.is_null() {
            XFree(data.cast());
        }
        out
    }

    /// The attributes of a window, as Xlib fills them.
    ///
    /// WHY the mirror and not a buffer of bytes: the fields this tree
    /// reads -- `map_state` and `override_redirect` -- are in the middle
    /// of the struct, and their places are the ones of the X11 headers.
    pub(super) fn window_attributes(
        d: *mut c_void,
        w: c_ulong,
    ) -> Option<super::XWindowAttributesMirror> {
        let mut attributes = std::mem::MaybeUninit::<super::XWindowAttributesMirror>::zeroed();
        if XGetWindowAttributes(d, w, attributes.as_mut_ptr().cast::<c_void>()) == 0 {
            return None;
        }
        // SAFETY: the buffer is zeroed -- the bytes of the padding too --
        // and Xlib wrote every field of it. There is no byte of the
        // struct that was not initialized.
        Some(unsafe { attributes.assume_init() })
    }

    /// The id of the active window, from `_NET_ACTIVE_WINDOW` on the root.
    pub(super) fn active_window(d: *mut c_void, root: c_ulong) -> Option<c_ulong> {
        let atom = CString::new("_NET_ACTIVE_WINDOW").ok()?;
        let property = XInternAtom(d, atom.as_ptr(), 1);
        if property == 0 {
            return None;
        }
        let mut format: c_int = 0;
        let mut actual_type: c_ulong = 0;
        let mut nitems: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut prop: *mut c_uchar = std::ptr::null_mut();
        // AnyPropertyType is 0; one 32-bit item is one `long` of the reply.
        let status = XGetWindowProperty(
            d,
            root,
            property,
            0,
            1,
            0,
            0,
            &mut actual_type,
            &mut format,
            &mut nitems,
            &mut after,
            &mut prop,
        );
        let id = if status == 0 && format == 32 && nitems > 0 {
            property_first(prop)
        } else {
            None
        };
        if !prop.is_null() {
            XFree(prop.cast());
        }
        id.filter(|id| *id != 0)
    }

    /// The keysym's X11 name, or `None`; Xlib owns the returned string.
    pub(super) fn keysym_to_string(ks: c_ulong) -> Option<String> {
        cstring(XKeysymToString(ks))
    }

    /// The shape that the server holds for a window, or `None`.
    ///
    /// WHY the read-back: the shape of the extension is the only witness
    /// that the region of a window landed, and a change that did not
    /// happen is never reported as a change that did.
    pub(super) fn the_shape_of_the_server(
        d: *mut c_void,
        w: c_ulong,
    ) -> Option<super::TheShapeOfTheServer> {
        let mut bounding_shaped: c_int = 0;
        let mut x_bounding: c_int = 0;
        let mut y_bounding: c_int = 0;
        let mut w_bounding: c_uint = 0;
        let mut h_bounding: c_uint = 0;
        let mut clip_shaped: c_int = 0;
        let mut x_clip: c_int = 0;
        let mut y_clip: c_int = 0;
        let mut w_clip: c_uint = 0;
        let mut h_clip: c_uint = 0;
        if XShapeQueryExtents(
            d,
            w,
            &mut bounding_shaped,
            &mut x_bounding,
            &mut y_bounding,
            &mut w_bounding,
            &mut h_bounding,
            &mut clip_shaped,
            &mut x_clip,
            &mut y_clip,
            &mut w_clip,
            &mut h_clip,
        ) == 0
        {
            return None;
        }
        Some(super::TheShapeOfTheServer {
            shaped: bounding_shaped != 0,
            x: x_bounding as i64,
            y: y_bounding as i64,
            width: w_bounding as i64,
            height: h_bounding as i64,
        })
    }

    /// One pixel of an `XImage`, read from `data` at the documented offsets.
    ///
    /// WHY: `XGetPixel` is a macro, so there is no symbol to resolve. The
    /// colour masks are Xlib's own and are scaled to eight bits, so a 24-
    /// and a 32-bit visual answer the same `#rrggbb`.
    pub(super) fn ximage_to_rgb(image: *mut c_void, width: c_int, height: c_int) -> Result<Vec<u8>, String> {
        if image.is_null() {
            return Err("the XImage has a null pointer".to_string());
        }
        let layout = super::ximage_pixel_layout();
        unsafe {
            let base = image.cast::<u8>();
            let img_width = std::ptr::read_unaligned(base.add(layout.width).cast::<c_int>());
            let img_height = std::ptr::read_unaligned(base.add(layout.height).cast::<c_int>());
            let depth = std::ptr::read_unaligned(base.add(layout.depth).cast::<c_int>());
            let stride = std::ptr::read_unaligned(base.add(layout.bytes_per_line).cast::<c_int>());
            let bpp = std::ptr::read_unaligned(base.add(layout.bpp).cast::<c_int>());
            let data = std::ptr::read_unaligned(base.add(layout.data).cast::<*const u8>());
            if width <= 0
                || height <= 0
                || width > img_width
                || height > img_height
                || data.is_null()
                || bpp < 8
                || depth <= 0
                || stride <= 0
            {
                return Err("the XImage has a pixel layout this backend cannot read".to_string());
            }
            let w = width as usize;
            let h = height as usize;
            let bytes = (bpp / 8) as usize;
            if bytes > 4 {
                return Err("the XImage has a pixel layout this backend cannot read".to_string());
            }
            let r_mask = std::ptr::read_unaligned(base.add(layout.red_mask).cast::<c_ulong>()) as usize;
            let g_mask = std::ptr::read_unaligned(base.add(layout.green_mask).cast::<c_ulong>()) as usize;
            let b_mask = std::ptr::read_unaligned(base.add(layout.blue_mask).cast::<c_ulong>()) as usize;
            let stride_u = stride as usize;
            let row_bytes = w.checked_mul(bytes).ok_or_else(|| {
                "the XImage has a pixel layout this backend cannot read".to_string()
            })?;
            if stride_u < row_bytes {
                return Err("the XImage has a pixel layout this backend cannot read".to_string());
            }
            let byte_order = std::ptr::read_unaligned(base.add(layout.byte_order).cast::<c_int>());
            let mut rgb = Vec::with_capacity(w * h * 3);

            // Fast path for little-endian LSBFirst 32-bit BGRX pixel layout.
            if cfg!(target_endian = "little")
                && byte_order == 0
                && bytes == 4
                && r_mask == 0x00ff_0000
                && g_mask == 0x0000_ff00
                && b_mask == 0x0000_00ff
            {
                for row in 0..h {
                    let row_slice = std::slice::from_raw_parts(data.add(row * stride_u), w * 4);
                    for px in row_slice.as_chunks::<4>().0 {
                        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
                    }
                }
                return Ok(rgb);
            }

            let decode = |mask: usize| -> (usize, usize) {
                if mask == 0 {
                    (0, 1)
                } else {
                    let shift = mask.trailing_zeros() as usize;
                    let maximum = (mask >> shift).max(1);
                    (shift, maximum)
                }
            };
            let (r_shift, r_max) = decode(r_mask);
            let (g_shift, g_max) = decode(g_mask);
            let (b_shift, b_max) = decode(b_mask);

            for row in 0..h {
                let row_ptr = data.add(row * stride_u);
                for col in 0..w {
                    let at = row_ptr.add(col * bytes);
                    let pixel: usize = match bytes {
                        1 => *at as usize,
                        2 => std::ptr::read_unaligned(at.cast::<u16>()) as usize,
                        3 => {
                            (*at as usize)
                                | ((*at.add(1) as usize) << 8)
                                | ((*at.add(2) as usize) << 16)
                        }
                        _ => std::ptr::read_unaligned(at.cast::<u32>()) as usize,
                    };
                    let ch = |mask: usize, shift: usize, max: usize| -> u8 {
                        if mask == 0 {
                            (pixel & 0xff) as u8
                        } else {
                            let v = (pixel & mask) >> shift;
                            (v.saturating_mul(255) / max) as u8
                        }
                    };
                    rgb.push(ch(r_mask, r_shift, r_max));
                    rgb.push(ch(g_mask, g_shift, g_max));
                    rgb.push(ch(b_mask, b_shift, b_max));
                }
            }
            Ok(rgb)
        }
    }

    #[allow(dead_code)]
    pub(super) fn ximage_pixel(image: *mut c_void, x: c_int, y: c_int) -> Option<(u8, u8, u8)> {
        if image.is_null() {
            return None;
        }
        let layout = super::ximage_pixel_layout();
        unsafe {
            let base = image.cast::<u8>();
            let width = std::ptr::read_unaligned(base.add(layout.width).cast::<c_int>());
            let height = std::ptr::read_unaligned(base.add(layout.height).cast::<c_int>());
            let depth = std::ptr::read_unaligned(base.add(layout.depth).cast::<c_int>());
            let stride = std::ptr::read_unaligned(base.add(layout.bytes_per_line).cast::<c_int>());
            let bpp = std::ptr::read_unaligned(base.add(layout.bpp).cast::<c_int>());
            let data = std::ptr::read_unaligned(base.add(layout.data).cast::<*const u8>());
            if x < 0
                || y < 0
                || x >= width
                || y >= height
                || data.is_null()
                || bpp < 8
                || depth <= 0
            {
                return None;
            }
            let bytes = (bpp / 8) as usize;
            if bytes > 4 || stride <= 0 {
                return None;
            }
            let at = data.add(y as usize * stride as usize + x as usize * bytes);
            let pixel: usize = match bytes {
                1 => *at as usize,
                2 => std::ptr::read_unaligned(at.cast::<u16>()) as usize,
                3 => (*at as usize) | ((*at.add(1) as usize) << 8) | ((*at.add(2) as usize) << 16),
                _ => std::ptr::read_unaligned(at.cast::<u32>()) as usize,
            };
            let masks = [
                std::ptr::read_unaligned(base.add(layout.red_mask).cast::<c_ulong>()) as usize,
                std::ptr::read_unaligned(base.add(layout.green_mask).cast::<c_ulong>()) as usize,
                std::ptr::read_unaligned(base.add(layout.blue_mask).cast::<c_ulong>()) as usize,
            ];
            let mut channels = [0u8; 3];
            for (channel, mask) in channels.iter_mut().zip(masks) {
                *channel = if mask == 0 {
                    (pixel & 0xff) as u8
                } else {
                    let shift = mask.trailing_zeros() as usize;
                    let maximum = mask >> shift;
                    let value = (pixel & mask) >> shift;
                    (value.saturating_mul(255) / maximum.max(1)) as u8
                };
            }
            Some((channels[0], channels[1], channels[2]))
        }
    }

    /// Release an image from `XGetImage`.
    ///
    /// WHY: `XDestroyImage` is a macro, not a symbol. For an image Xlib made,
    /// its `destroy_image` frees `data` and then the struct, which is exactly
    /// these two `XFree` calls — so both halves are released without ever
    /// resolving a symbol that does not exist.
    pub(super) fn ximage_free(image: *mut c_void) {
        if image.is_null() {
            return;
        }
        let layout = super::ximage_pixel_layout();
        let data = unsafe {
            std::ptr::read_unaligned(image.cast::<u8>().add(layout.data).cast::<*mut c_void>())
        };
        XFree(image);
        if !data.is_null() {
            XFree(data);
        }
    }
}

// ---------------------------------------------------------------------------
// Pure helpers: no display, no library, no unsafe.
// ---------------------------------------------------------------------------

/// The LP64 byte offsets inside Xlib's `XImage` that this backend reads.
///
/// WHY: `XGetPixel` is a macro, so pixels have to be read from `data` by
/// hand. The offsets come from a `#[repr(C)]` mirror of Xlib's header rather
/// than from literals, so a target whose `unsigned long` is four bytes gets
/// its own correct offsets for the mask fields. The first twelve fields are
/// `int`s on every ABI, which is what the compile-time assertions below fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XImageLayout {
    /// Offset of `int width`.
    pub width: usize,
    /// Offset of `int height`.
    pub height: usize,
    /// Offset of `char *data`.
    pub data: usize,
    /// Offset of `int byte_order`.
    pub byte_order: usize,
    /// Offset of `int depth`.
    pub depth: usize,
    /// Offset of `int bytes_per_line`.
    pub bytes_per_line: usize,
    /// Offset of `int bits_per_pixel`.
    pub bpp: usize,
    /// Offset of `unsigned long red_mask`.
    pub red_mask: usize,
    /// Offset of `unsigned long green_mask`.
    pub green_mask: usize,
    /// Offset of `unsigned long blue_mask`.
    pub blue_mask: usize,
}

/// The mirror of the leading fields of Xlib's `XImage`, used only for its
/// offsets. Xlib writes the whole struct; this mirror is never passed to it.
#[repr(C)]
#[allow(dead_code)]
struct XImageHeader {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *const c_char,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
}

const _: () = {
    assert!(std::mem::offset_of!(XImageHeader, width) == 0);
    assert!(std::mem::offset_of!(XImageHeader, height) == 4);
    assert!(std::mem::offset_of!(XImageHeader, data) == 16);
    assert!(
        std::mem::offset_of!(XImageHeader, depth)
            < std::mem::offset_of!(XImageHeader, bytes_per_line)
    );
    assert!(
        std::mem::offset_of!(XImageHeader, bytes_per_line)
            < std::mem::offset_of!(XImageHeader, bits_per_pixel)
    );
    assert!(
        std::mem::offset_of!(XImageHeader, bits_per_pixel)
            < std::mem::offset_of!(XImageHeader, red_mask)
    );
};

/// The byte offsets of the `XImage` fields the backend reads.
///
/// WHY: a pure function so callers can see the layout the FFI uses, and so
/// the unit test can pin the LP64 numbers without opening a display.
pub fn ximage_pixel_layout() -> XImageLayout {
    use std::mem::offset_of;
    XImageLayout {
        width: offset_of!(XImageHeader, width),
        height: offset_of!(XImageHeader, height),
        data: offset_of!(XImageHeader, data),
        byte_order: offset_of!(XImageHeader, byte_order),
        depth: offset_of!(XImageHeader, depth),
        bytes_per_line: offset_of!(XImageHeader, bytes_per_line),
        bpp: offset_of!(XImageHeader, bits_per_pixel),
        red_mask: offset_of!(XImageHeader, red_mask),
        green_mask: offset_of!(XImageHeader, green_mask),
        blue_mask: offset_of!(XImageHeader, blue_mask),
    }
}

// LP64 is not the same as a 64-bit pointer: Windows x86_64 is LLP64, where
// `unsigned long` is four bytes. These are the Xlib offsets on the two hosts
// this module is compiled for, where a 64-bit pointer means a 64-bit `long`.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "freebsd")
))]
const _: () = {
    assert!(std::mem::offset_of!(XImageHeader, depth) == 40);
    assert!(std::mem::offset_of!(XImageHeader, bytes_per_line) == 44);
    assert!(std::mem::offset_of!(XImageHeader, bits_per_pixel) == 48);
    assert!(std::mem::offset_of!(XImageHeader, red_mask) == 56);
    assert!(std::mem::offset_of!(XImageHeader, green_mask) == 64);
    assert!(std::mem::offset_of!(XImageHeader, blue_mask) == 72);
};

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
fn the_mask_of_the_modifier(name: &str) -> u32 {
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
fn the_mask_of_the_modifiers(modifiers: &[String]) -> u32 {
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
fn the_state_of_the_event(state: c_uint) -> u32 {
    state & !(LOCK_MASK | BUTTON_MASK)
}

/// The scale of a monitor of the server: the dots per inch of it.
///
/// WHY: the server knows the size of the monitor in millimetres and the
/// rectangle of it in pixels, and the two give the density of the screen.
/// A server that does not know the size of the monitor answers the
/// ordinary one.
fn the_scale_of_the_monitor(info: &XrrMonitorInfo) -> i64 {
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
fn the_reason_the_x11_cannot_carry(name: &str, spec: &ahk::hotkeys::Spec) -> Option<String> {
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
    /// The place of the pointer in the root of the screen.
    y_root: c_int,
    /// The modifiers that were down when the key went down.
    state: c_uint,
    /// The key, in the numbering of the server.
    keycode: c_uint,
    same_screen: c_int,
}

const _: () = assert!(std::mem::offset_of!(XKeyEvent, state) == 80);
const _: () = assert!(std::mem::offset_of!(XKeyEvent, keycode) == 84);

/// Mirror of `XGenericEventCookie` from `<X11/Xlib.h>`.
#[repr(C)]
struct XGenericEventCookie {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    extension: c_int,
    evtype: c_int,
    cookie: c_uint,
    data: *mut c_void,
}

/// Mirror of `XIEventMask` from `<X11/extensions/XInput2.h>`.
#[repr(C)]
struct XIEventMask {
    deviceid: c_int,
    mask_len: c_int,
    mask: *mut c_uchar,
}

/// Prefix of `XIRawEvent` from `<X11/extensions/XInput2.h>` up to `flags`.
#[repr(C)]
struct XIRawEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    extension: c_int,
    evtype: c_int,
    time: c_ulong,
    deviceid: c_int,
    sourceid: c_int,
    detail: c_int,
    flags: c_int,
}

/// Pure-Rust X11 keyboard/mouse hook state driving hotstrings, hook-level
/// hotkeys (`*a`, `a & b`, `~^c`, `<^a`, `>^a`, `$a`), `InputHook` events,
/// and per-key `CaptureRules` when Linux `evdev` is not in use (FreeBSD X11
/// and Linux X11 without `/dev/input`).
#[derive(Default)]
struct X11HookState {
    hotstrings: crate::hotkeys::HotstringMatcher,
    hook_hotkeys: crate::hotkeys::HookHotkeyMatcher,
    capture: crate::hotkeys::CaptureRules,
    hook_keyboard: bool,
    hook_mouse: bool,
    hook_events: Vec<ahk::desktop::InputHookEvent>,
    left_ctrl: bool,
    right_ctrl: bool,
    left_shift: bool,
    right_shift: bool,
    left_alt: bool,
    right_alt: bool,
    left_win: bool,
    right_win: bool,
}

impl X11HookState {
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

    fn modifier_state_mask(&self) -> u32 {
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

    fn update_modifier(&mut self, keysym_name: &str, is_down: bool) -> bool {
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
    fn feed_key(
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
    fn feed_button(&mut self, button: u32, is_down: bool) {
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
    /// The key, in the numbering of the server.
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

impl Keyboard for X11Desktop {
    /// The layout of the keyboard of the session: the tree of the box reads
    /// the keymap of the server.
    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        self.lab.keyboard_layout_name()
    }

    fn key_in_layout(&mut self, vk: u32, name: &str, _layout: &str) -> Result<(u32, u32), String> {
        // The keysym of the name (or the vk given), and the keycode the
        // current layout maps it to: the scan code of the key.
        let display = self.connection()?;
        let keysym = if !name.is_empty() {
            let c = CString::new(name).map_err(|error| error.to_string())?;
            ffi::XStringToKeysym(c.as_ptr())
        } else {
            vk as c_ulong
        };
        if keysym == 0 {
            return Err(format!("the key {name:?} is not in the layout"));
        }
        let keycode = ffi::XKeysymToKeycode(display, keysym);
        Ok((keysym as u32, keycode as u32))
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        // Read lock LED mask directly from the X server via `XGetKeyboardControl`
        // (bit 0 = CapsLock, bit 1 = NumLock, bit 2 = ScrollLock), which works
        // natively on both Linux X11 and FreeBSD X11 without `/sys/class/leds` or `xset`.
        let bit = match name.to_ascii_lowercase().as_str() {
            "capslock" | "caps" => Some(0u32),
            "numlock" | "num" => Some(1u32),
            "scrolllock" | "scroll" => Some(2u32),
            _ => None,
        };
        let Some(bit) = bit else {
            return Ok(None);
        };
        if let Ok(display) = self.connection() {
            let mut state = ffi::XKeyboardState {
                key_click_percent: 0,
                bell_percent: 0,
                bell_pitch: 0,
                bell_duration: 0,
                led_mask: 0,
                global_auto_repeat: 0,
                auto_repeats: [0; 32],
            };
            ffi::XGetKeyboardControl(display, &mut state);
            return Ok(Some((state.led_mask & (1 << bit)) != 0));
        }
        self.lab.lock_light(name)
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        self.lab.set_lock_light(name, on)
    }
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        if text.is_empty() {
            return Ok(String::new());
        }
        let display = self.connection()?;
        let shift = self.keycode(display, "Shift_L")?;
        let mut typed = 0usize;
        for character in text.chars() {
            let (keysym, shifted) = character_stroke(character)
                .ok_or_else(|| format!("the X11 keyboard has no keysym for {character:?}"))?;
            let code = self.keycode(display, keysym)?;
            if shifted {
                ffi::XTestFakeKeyEvent(display, shift as c_uint, 1, 0);
            }
            ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
            ffi::XTestFakeKeyEvent(display, code as c_uint, 0, 0);
            if shifted {
                ffi::XTestFakeKeyEvent(display, shift as c_uint, 0, 0);
            }
            ffi::XFlush(display);
            typed += 1;
        }
        Ok(format!(
            "typed {typed} characters through XTEST on {}",
            display_name()
        ))
    }

    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        let display = self.connection()?;
        let main = self.named_keycode(display, name)?;
        let mut held = Vec::new();
        for modifier in modifiers {
            let code = self.named_keycode(display, modifier)?;
            ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
            held.push(code);
        }
        ffi::XFlush(display);
        ffi::XTestFakeKeyEvent(display, main as c_uint, 1, 0);
        ffi::XTestFakeKeyEvent(display, main as c_uint, 0, 0);
        for code in held.iter().rev() {
            ffi::XTestFakeKeyEvent(display, *code as c_uint, 0, 0);
        }
        ffi::XFlush(display);
        let spelling = if modifiers.is_empty() {
            name.to_string()
        } else {
            format!("{}+{name}", modifiers.join("+"))
        };
        Ok(format!("pressed {spelling} through XTEST"))
    }

    fn key_down(&mut self, name: &str) -> Result<String, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
        ffi::XFlush(display);
        if !self.held.iter().any(|held| held.code == code) {
            self.held.push(HeldKey {
                code,
                name: the_name_of_the_key(name),
            });
        }
        Ok(format!("{name} is down (keycode {code})"))
    }

    fn key_up(&mut self, name: &str) -> Result<String, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        ffi::XTestFakeKeyEvent(display, code as c_uint, 0, 0);
        ffi::XFlush(display);
        self.held.retain(|held| held.code != code);
        Ok(format!("{name} is up (keycode {code})"))
    }

    /// Whether a key is down right now.
    ///
    /// The state of the system is the state of the physical keyboard AND
    /// the state of the keys that the tree itself holds down.
    ///
    /// WHY the two: the keyboard of the box is read from the kernel, and it
    /// is the truth about the keys that a person pressed. The keys that the
    /// tree presses with XTEST are the ones that the tree knows, because
    /// XTEST does not touch the state of the server: measured on the box
    /// (pod158c), the keymap that the server answers does not move when
    /// XTEST presses F1.
    ///
    /// The keymap of the server is the third reading, and it is the one that
    /// is left when the keyboard of the box cannot be read: the server
    /// keeps the keys that it received as real events. It is not the state
    /// of the machine under a Wayland session, where the compositor owns
    /// the physical keyboard, and a key that the server kept by mistake
    /// (the box has one: the compositor forwarded a press and never the
    /// release) is in it while the keyboard of the box says that the key is
    /// up.
    ///
    /// Measured on the binary of the v2.0.33: `Send "{F13 down}"` and then
    /// `GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well
    /// -- the state of the system counts the key that the script injected.
    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        // The key that the tree itself holds down.
        if self.held.iter().any(|held| held.code == code) {
            return Ok(true);
        }
        // The keyboard of the box: the truth about the keys that a person
        // pressed.
        match self.lab.key_is_down(name) {
            Ok(true) => Ok(true),
            Ok(false) => {
                // The keyboard of the box says that the key is up. A box
                // that cannot watch its own keyboard does not know it: the
                // keymap of the server is the reading that is left.
                if self.the_box_watches_its_own_keyboard() {
                    return Ok(false);
                }
                let keys = self.the_keys_that_are_down(display);
                Ok(keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0)
            }
            Err(reason) => {
                // The keymap of the server is what is left.
                let keys = self.the_keys_that_are_down(display);
                if keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0 {
                    return Ok(true);
                }
                if crate::desktop::wayland_session() {
                    Err(format!(
                        "the compositor of this session owns the physical keyboard, and it cannot \
                         be read: {reason}"
                    ))
                } else {
                    Ok(false)
                }
            }
        }
    }

    /// The keys that are down right now.
    ///
    /// The names are the ones of the runtime: the modifiers are "ctrl",
    /// "shift", "alt" and "win", and the rest is the name of the key in
    /// lower case.
    ///
    /// WHY the two readings: the keys that the tree pressed with XTEST are
    /// the ones that the tree holds, and the keys that a person pressed are
    /// the ones that the keyboard of the box has. The keymap of the server
    /// is the reading that is left when the keyboard of the box cannot be
    /// read.
    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        let mut down = Vec::new();
        // The keys that the tree itself holds down.
        for held in &self.held {
            if !down.contains(&held.name) {
                down.push(held.name.clone());
            }
        }
        // The keyboard of the box.
        match self.lab.keys_down() {
            Ok(names) => {
                for name in names {
                    if !down.contains(&name) {
                        down.push(name);
                    }
                }
                Ok(down)
            }
            Err(reason) => {
                if crate::desktop::wayland_session() {
                    Err(format!(
                        "the compositor of this session owns the physical keyboard, and it cannot \
                         be read: {reason}"
                    ))
                } else {
                    // The keymap of the server is what is left.
                    let display = self.connection()?;
                    let keys = self.the_keys_that_are_down(display);
                    for (_name, code) in ahk::keys::EVDEV {
                        let Some(keysym) = keysym_of_the_code(*code) else {
                            continue;
                        };
                        let Ok(keycode) = self.keycode(display, keysym) else {
                            continue;
                        };
                        if keys[(keycode / 8) as usize] & (1u8 << (keycode % 8)) != 0 {
                            let name = crate::hotkeys::name_of(*code);
                            if !down.contains(&name) {
                                down.push(name);
                            }
                        }
                    }
                    Ok(down)
                }
            }
        }
    }

    fn lock_is_on(&mut self, lock: &str) -> Result<bool, String> {
        // On Linux with `/sys/class/leds`, read the kernel LED; otherwise
        // (FreeBSD X11, Xvfb, virtual keyboards) read the X server's LED mask
        // directly via `XGetKeyboardControl`.
        if let Ok(on) = crate::locks::is_on(lock) {
            return Ok(on);
        }
        match self.lock_light(lock)? {
            Some(on) => Ok(on),
            None => crate::locks::is_on(lock),
        }
    }

    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        let now = self.lock_is_on(lock)?;
        if now == on {
            return Ok(());
        }
        self.press_key(lock, &[])?;
        // The server answers the key at the pace of its own frame, and the
        // LED is what says that it did.
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if self.lock_is_on(lock)? == on {
                return Ok(());
            }
        }
        Err(format!(
            "the X server did not change the state of the {lock}: the key was sent, and the LED of \
             the key is still the one it was."
        ))
    }

    fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
        self.lab.set_lock_always(lock, mode)
    }

    fn supports_input_hook(&mut self) -> bool {
        self.lab.supports_input_hook() || ffi::available()
    }

    fn input_hook_install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_install(keyboard, mouse);
        }
        let display = self.connection()?;
        self.ensure_xi2_raw_events(display)?;
        if keyboard {
            self.hook_state.hook_keyboard = true;
        }
        if mouse {
            self.hook_state.hook_mouse = true;
        }
        Ok(())
    }

    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_uninstall();
        }
        if self.x11_keyboard_grabbed && !self.display.is_null() {
            ffi::XUngrabKeyboard(self.display, CURRENT_TIME);
            ffi::XFlush(self.display);
            self.x11_keyboard_grabbed = false;
        }
        self.hook_state.capture = crate::hotkeys::CaptureRules::default();
        self.hook_state.hook_keyboard = false;
        self.hook_state.hook_mouse = false;
        self.hook_state.hook_events.clear();
        Ok(())
    }

    fn input_hook_installed(&mut self) -> (bool, bool) {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_installed();
        }
        (self.hook_state.hook_keyboard, self.hook_state.hook_mouse)
    }

    fn input_hook_poll(
        &mut self,
        timeout_ms: u64,
    ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_poll(timeout_ms);
        }
        let display = self.connection()?;
        let start = std::time::Instant::now();
        loop {
            if ffi::XPending(display) > 0 {
                self.read_the_events(display);
            }
            if !self.hook_state.hook_events.is_empty() {
                return Ok(std::mem::take(&mut self.hook_state.hook_events));
            }
            if start.elapsed().as_millis() as u64 >= timeout_ms {
                return Ok(Vec::new());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn input_hook_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self
                .lab
                .input_hook_capture(visible_text, visible_non_text, suppressed);
        }
        self.hook_state
            .capture
            .update(visible_text, visible_non_text, suppressed);
        let display = self.connection()?;
        if self.hook_state.capture.needs_grab() {
            if !self.x11_keyboard_grabbed {
                let root = ffi::XDefaultRootWindow(display);
                self.select_the_events_of_the_hotkeys(display, true);
                let status = ffi::XGrabKeyboard(
                    display,
                    root,
                    0,
                    GRAB_MODE_ASYNC,
                    GRAB_MODE_ASYNC,
                    CURRENT_TIME,
                );
                ffi::XFlush(display);
                if status != 0 {
                    return Err(format!(
                        "XGrabKeyboard failed with status {status} while enabling selective InputHook capture"
                    ));
                }
                self.x11_keyboard_grabbed = true;
            }
        } else if self.x11_keyboard_grabbed {
            ffi::XUngrabKeyboard(display, CURRENT_TIME);
            ffi::XFlush(display);
            self.x11_keyboard_grabbed = false;
            self.hook_state.capture.clear_held();
        }
        Ok(())
    }

    fn send_play(
        &mut self,
        steps: &[ahk::desktop::PlayStep],
        delay_ms: i64,
        duration_ms: i64,
    ) -> Result<String, String> {
        let delay = delay_ms.max(0) as u64;
        let duration = duration_ms.max(0) as u64;
        let mut out = String::new();
        for step in steps {
            let said = match step {
                ahk::desktop::PlayStep::Text(t) => Keyboard::type_text(self, t)?,
                ahk::desktop::PlayStep::Key { name, modifiers } => {
                    if duration > 0 {
                        for m in modifiers {
                            let _ = Keyboard::key_down(self, m);
                        }
                        let _ = Keyboard::key_down(self, name)?;
                        std::thread::sleep(std::time::Duration::from_millis(duration));
                        let _ = Keyboard::key_up(self, name)?;
                        for m in modifiers.iter().rev() {
                            let _ = Keyboard::key_up(self, m);
                        }
                        format!("played {name}")
                    } else {
                        Keyboard::press_key(self, name, modifiers)?
                    }
                }
                ahk::desktop::PlayStep::Down(name) => Keyboard::key_down(self, name)?,
                ahk::desktop::PlayStep::Up(name) => Keyboard::key_up(self, name)?,
                ahk::desktop::PlayStep::Pause(millis) => {
                    if *millis > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(*millis));
                    }
                    String::new()
                }
            };
            out.push_str(&said);
            if delay > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
        }
        Ok(out)
    }

    fn block_input(&mut self, on: bool) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.block_input(on);
        }
        if std::env::var_os("AHK_DRY_RUN_BLOCK_INPUT").is_some() {
            return Ok(());
        }
        let display = self.connection()?;
        if on {
            let root = ffi::XDefaultRootWindow(display);
            let kb = ffi::XGrabKeyboard(
                display,
                root,
                0,
                GRAB_MODE_ASYNC,
                GRAB_MODE_ASYNC,
                CURRENT_TIME,
            );
            let ptr = ffi::XGrabPointer(
                display,
                root,
                0,
                0,
                GRAB_MODE_ASYNC,
                GRAB_MODE_ASYNC,
                0,
                0,
                CURRENT_TIME,
            );
            ffi::XFlush(display);
            if kb == 0 {
                self.x11_keyboard_grabbed = true;
            }
            if ptr == 0 {
                self.x11_pointer_grabbed = true;
            }
            if kb == 0 || ptr == 0 {
                return Ok(());
            }
            return Err(format!(
                "XGrabKeyboard/XGrabPointer failed (status {kb}/{ptr}) while enabling BlockInput"
            ));
        }
        if self.x11_pointer_grabbed {
            ffi::XUngrabPointer(display, CURRENT_TIME);
            self.x11_pointer_grabbed = false;
        }
        if self.x11_keyboard_grabbed && !self.hook_state.capture.needs_grab() {
            ffi::XUngrabKeyboard(display, CURRENT_TIME);
            self.x11_keyboard_grabbed = false;
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        if self.the_box_watches_its_own_keyboard()
            && let Ok(down) = crate::hotkeys::key_is_down(name)
        {
            return Ok(down);
        }
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        let keys = self.the_keys_that_are_down(display);
        Ok(keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0)
    }
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.type_text(text)
    }
    fn joystick_state(&mut self, joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
        self.lab.joystick_state(joystick)
    }
}

impl Pointer for X11Desktop {
    fn cursor_shape(&mut self) -> Result<String, String> {
        // XFixes publishes the image and the name of the current cursor.
        // The library is opened here, apart from the main table, so a
        // machine without XFixes still has the rest of the X11 backend.
        let display = self.connection()?;
        static XFIXES_GET_IMAGE: std::sync::OnceLock<
            Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
        > = std::sync::OnceLock::new();
        let get_image = *XFIXES_GET_IMAGE.get_or_init(|| unsafe {
            unsafe extern "C" {
                fn dlopen(f: *const c_char, flags: c_int) -> *mut c_void;
                fn dlsym(h: *mut c_void, s: *const c_char) -> *mut c_void;
            }
            let lib = dlopen(c"libXfixes.so.3".as_ptr(), 1);
            let lib = if lib.is_null() {
                dlopen(c"libXfixes.so.6".as_ptr(), 1)
            } else {
                lib
            };
            if lib.is_null() {
                return None;
            }
            let sym = dlsym(lib, c"XFixesGetCursorImage".as_ptr());
            if sym.is_null() {
                return None;
            }
            Some(std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(*mut c_void) -> *mut c_void,
            >(sym))
        });
        let Some(get_image) = get_image else {
            return Err("this desktop cannot read the cursor (no XFixes)".to_string());
        };
        let text = unsafe {
            #[repr(C)]
            struct CursorImage {
                x: i16,
                y: i16,
                width: u16,
                height: u16,
                xhot: u16,
                yhot: u16,
                serial: c_ulong,
                pixels: *mut c_ulong,
                atom: c_ulong,
                name: *const c_char,
            }
            let img = get_image(display) as *mut CursorImage;
            if img.is_null() {
                return Err("the cursor image is not readable".to_string());
            }
            let text = if (*img).name.is_null() {
                String::new()
            } else {
                CStr::from_ptr((*img).name).to_string_lossy().into_owned()
            };
            ffi::XFree(img.cast());
            text
        };
        // The name of the X server is the name of the font of the
        // cursor, and the dialect names the shape the way the Windows
        // does.
        match crate::desktop::the_shape_of_the_cursor(&text) {
                Some(shape) => Ok(shape.to_string()),
                None => {
                    #[cfg(target_os = "linux")]
                    if let Ok((x, y)) = self.mouse_position()
                        && let Ok(address) = crate::atspi::address()
                            && let Some(role) = crate::atspi::role_at(&address, x, y) {
                                return Ok(
                                    crate::wayland::bridge::cursor_shape_from_atspi_role(&role)
                                        .to_string(),
                                );
                            }
                    Err(crate::desktop::THE_X_SERVER_HAS_NO_NAME.to_string())
                }
        }
    }

    fn clip_cursor(&mut self, rect: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        let display = self.connection()?;
        let prev_win = self.clip_confine_window;
        if prev_win != 0 {
            ffi::XUngrabPointer(display, CURRENT_TIME);
            ffi::XDestroyWindow(display, prev_win);
            self.clip_confine_window = 0;
        }
        let Some((x, y, w, h)) = rect else {
            if prev_win == 0 {
                ffi::XUngrabPointer(display, CURRENT_TIME);
            }
            ffi::XFlush(display);
            return Ok(());
        };
        let root = ffi::XDefaultRootWindow(display);
        // InputOnly = 2, CopyFromParent visual = 0, depth 0.
        let win = ffi::XCreateWindow(
            display,
            root,
            x as c_int,
            y as c_int,
            w.max(1) as c_uint,
            h.max(1) as c_uint,
            0,
            0,
            2,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        );
        if win == 0 {
            return Err("this desktop cannot confine the pointer".to_string());
        }
        ffi::XMapWindow(display, win);
        let status = ffi::XGrabPointer(
            display,
            root,
            0,
            0,
            GRAB_MODE_ASYNC,
            GRAB_MODE_ASYNC,
            win,
            0,
            CURRENT_TIME,
        );
        if status != 0 {
            ffi::XDestroyWindow(display, win);
            ffi::XFlush(display);
            return Err(format!("XGrabPointer failed with status {status}"));
        }
        self.clip_confine_window = win;
        ffi::XFlush(display);
        Ok(())
    }
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        let (x, y) = position(x, y)?;
        let number =
            button_number(button).ok_or_else(|| format!("unknown X11 mouse button: {button:?}"))?;
        let display = self.connection()?;
        let times = count.max(1);
        // XTEST's motion takes a screen number; -1 means the current screen,
        // which is the one the pointer is on.
        ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        for index in 0..times {
            ffi::XTestFakeButtonEvent(display, number, 1, 0);
            ffi::XTestFakeButtonEvent(display, number, 0, 0);
            ffi::XFlush(display);
            if index + 1 < times {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        }
        let suffix = if times == 1 {
            String::new()
        } else {
            format!(" {times} times")
        };
        Ok(format!(
            "clicked ({x}, {y}){suffix} with button {number} through XTEST"
        ))
    }

    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        // The wheel is buttons 4..7 of the X server: up, down, left, right.
        let number = match direction.to_lowercase().as_str() {
            "up" => 4,
            "down" => 5,
            "left" => 6,
            "right" => 7,
            _ => return Err(format!("unknown wheel direction: {direction:?}")),
        };
        let display = self.connection()?;
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = position(x, y)?;
            ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        }
        let times = amount.max(1);
        for _ in 0..times {
            ffi::XTestFakeButtonEvent(display, number, 1, 0);
            ffi::XTestFakeButtonEvent(display, number, 0, 0);
        }
        ffi::XFlush(display);
        Ok(format!("turned the wheel {direction} {times} times through XTEST"))
    }

    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        let display = self.connection()?;
        self.press_button(display, x, y, button, 1)
    }

    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        let display = self.connection()?;
        self.press_button(display, x, y, button, 0)
    }

    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        let (x, y) = position(x, y)?;
        let display = self.connection()?;
        ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        ffi::XFlush(display);
        Ok(format!("moved the pointer to ({x}, {y}) through XTEST"))
    }

    /// The speed of the pointer: the tree of the box keeps it, and it is not
    /// about X11 at all.
    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        self.lab.set_mouse_speed(speed)
    }

    /// The delay between two movements of the pointer: the tree of the box
    /// keeps it, and it is not about X11 at all.
    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        self.lab.set_mouse_delay(delay)
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        // The X server knows where the pointer is, and it says it with
        // `XQueryPointer`: XTEST only WRITES places.
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_return: c_ulong = 0;
        let mut child_return: c_ulong = 0;
        let mut root_x: c_int = 0;
        let mut root_y: c_int = 0;
        let mut win_x: c_int = 0;
        let mut win_y: c_int = 0;
        let mut mask: c_uint = 0;
        let asked = ffi::XQueryPointer(
            display,
            root,
            &mut root_return,
            &mut child_return,
            &mut root_x,
            &mut root_y,
            &mut win_x,
            &mut win_y,
            &mut mask,
        );
        if asked == 0 {
            return Err("XQueryPointer answered nothing about the pointer".to_string());
        }
        Ok((root_x as i64, root_y as i64))
    }
}

impl X11Desktop {
    /// One half of a button press, with an optional move first.
    ///
    /// WHY: `mouse_down` and `mouse_up` share the move-then-button shape of
    /// the uinput backend, so the shape lives once here.
    fn press_button(
        &mut self,
        display: *mut c_void,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
        is_press: c_int,
    ) -> Result<String, String> {
        let number =
            button_number(button).ok_or_else(|| format!("unknown X11 mouse button: {button:?}"))?;
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = position(x, y)?;
            ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        }
        ffi::XTestFakeButtonEvent(display, number, is_press, 0);
        ffi::XFlush(display);
        let state = if is_press == 1 { "down" } else { "up" };
        Ok(format!("the {button} button is {state} through XTEST"))
    }
}

impl Screen for X11Desktop {
    fn system_metric(&mut self, metric: i32) -> Option<i64> {
        let (w, h) = self.screen_size().unwrap_or((1920, 1080));
        let dpi = self.screen_dpi().unwrap_or(96);
        let mons = self.monitors().map(|m| m.len() as i64).unwrap_or(1).max(1);
        crate::desktop::unix_system_metric(metric, w, h, dpi, mons)
    }

    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        // The `_NET_WORKAREA` of the root: four cardinals per monitor
        // (x, y, width, height), the area the panels do not take.
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_WORKAREA");
        if atom == 0 {
            return Ok(None);
        }
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let got = ffi::XGetWindowProperty(
            display,
            root,
            atom,
            0,
            1024,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        if got != 0 || data.is_null() || actual_format != 32 {
            if !data.is_null() {
                ffi::XFree(data.cast());
            }
            return Ok(None);
        }
        let Some(index) = monitor.checked_sub(1) else {
            ffi::XFree(data.cast());
            return Ok(None);
        };
        let need = (index + 1) * 4;
        let answer = if (items as usize) >= need {
            let base = index * 4;
            let value = |at: usize| unsafe {
                std::ptr::read_unaligned(data.cast::<c_ulong>().add(at)) as i64
            };
            let x = value(base);
            let y = value(base + 1);
            let w = value(base + 2);
            let h = value(base + 3);
            Some((x, y, x + w, y + h))
        } else {
            None
        };
        ffi::XFree(data.cast());
        Ok(answer)
    }
    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        let (_, _, w, h) = rectangle(x, y, width, height)?;
        let rgb = self.image_rgb(x, y, width, height)?;
        let path = if filename.is_empty() {
            format!("ahk-x11-{}.png", millis())
        } else {
            filename.to_string()
        };
        let mut file = std::fs::File::create(&path)
            .map_err(|error| format!("the capture {path:?} cannot be written: {error}"))?;
        // The reader of the box writes the file too: one implementation of
        // the format, and the same CRC that a capture written here is read
        // with by the other backend.
        let picture = crate::picture::write_rgb(w as usize, h as usize, &rgb)
            .map_err(|reason| format!("the capture {path:?} cannot be written: {reason}"))?;
        std::io::Write::write_all(&mut file, &picture)
            .map_err(|error| format!("the capture {path:?} cannot be written: {error}"))?;
        Ok(path)
    }

    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        let rgb = self.image_rgb(x, y, 1, 1)?;
        if rgb.len() < 3 {
            return Err("XGetImage answered no pixel".to_string());
        }
        Ok(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
    }

    /// The monitors of the session: the tree of the box reads them, and it
    /// is not about X11 at all.
    ///
    /// WHY the server answers too: the outputs of the screens of a box
    /// that has no compositor to publish them are in the RandR extension
    /// of the server, and a FreeBSD is such a box.
    fn monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        match self.lab.monitors() {
            Ok(monitors) => Ok(monitors),
            Err(reason) => match self.the_monitors_of_the_server() {
                Ok(monitors) => Ok(monitors
                    .into_iter()
                    .map(|monitor| monitor.monitor)
                    .collect()),
                Err(of_the_server) => Err(format!(
                    "{of_the_server}; the monitors of the box cannot be read either: {reason}"
                )),
            },
        }
    }

    /// The monitor that is the primary one: the tree of the box reads it,
    /// and it is not about X11 at all.
    ///
    /// WHY the server answers too: the server says which of its monitors is
    /// the primary one, and the index is counted from one, the way the v2
    /// counts it.
    fn primary_monitor(&mut self) -> Result<usize, String> {
        match self.lab.primary_monitor() {
            Ok(index) => Ok(index),
            Err(reason) => {
                let monitors = self.the_monitors_of_the_server()?;
                if let Some(at) = monitors.iter().position(|monitor| monitor.primary) {
                    return Ok(at + 1);
                }
                match monitors.len() {
                    0 => Err(
                        "the server of the X11 published no monitor, and there is no primary one."
                            .to_string(),
                    ),
                    1 => Ok(1),
                    count => {
                        let display = self.connection()?;
                        let root = ffi::XDefaultRootWindow(display);
                        let primary = ffi::XRRGetOutputPrimary(display, root);
                        if primary == 0 {
                            Err(format!(
                                "the server of the X11 published {count} monitors, and it does not \
                                 say which one is the primary one: {reason}"
                            ))
                        } else {
                            Err(format!(
                                "the server of the X11 published {count} monitors, and the primary \
                                 one is the output {primary} of the server, which is not one of \
                                 the monitors that it published: {reason}"
                            ))
                        }
                    }
                }
            }
        }
    }

    /// The tick of a check box of the script: the tree of the box keeps it,
    /// and it is not about X11 at all.
    fn gui_checked(&mut self, number: u64, setting: Option<bool>) -> Result<i64, String> {
        self.lab.gui_checked(number, setting)
    }

    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut attrs = [0u8; ATTRS_BYTES];
        if ffi::XGetWindowAttributes(display, root, attrs.as_mut_ptr().cast::<c_void>()) == 0 {
            return Err("XGetWindowAttributes failed on the root window".to_string());
        }
        // XWindowAttributes starts with `int x, y, width, height;`.
        let width = c_int::from_ne_bytes(attrs[8..12].try_into().expect("four bytes"));
        let height = c_int::from_ne_bytes(attrs[12..16].try_into().expect("four bytes"));
        if width <= 0 || height <= 0 {
            return Err("the X11 root window has no size".to_string());
        }
        Ok((width as i64, height as i64))
    }

    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        let target = parse_colour(colour)?;
        let (left, top) = (x1.min(x2), y1.min(y2));
        let (right, bottom) = (x1.max(x2), y1.max(y2));
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width <= 0 || height <= 0 {
            return Ok(None);
        }
        let rgb = self.image_rgb(left, top, width, height)?;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let at = (y * width as usize + x) * 3;
                if at + 2 < rgb.len()
                    && rgb[at] == target[0]
                    && rgb[at + 1] == target[1]
                    && rgb[at + 2] == target[2]
                {
                    return Ok(Some((left + x as i64, top + y as i64)));
                }
            }
        }
        Ok(None)
    }
    /// Screen dots per inch: read directly from Xlib `XDisplayWidth`/`XDisplayWidthMM`
    /// so Linux X11 and FreeBSD X11 answer without requiring the Python/GTK helper.
    fn screen_dpi(&mut self) -> Result<i64, String> {
        if let Ok(display) = self.connection() {
            let screen = ffi::XDefaultScreen(display);
            let width_px = ffi::XDisplayWidth(display, screen);
            let width_mm = ffi::XDisplayWidthMM(display, screen);
            return Ok(dpi_from_screen_dimensions(width_px, width_mm));
        }
        self.lab.screen_dpi()
    }
    /// The text that a tip shows.
    fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
        self.lab.tooltip_show(text, x, y)
    }
    /// The place and the size of a window of the script.
    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        self.lab.window_move(x, y, width, height)
    }
    /// The controls of the window of the script.
    fn gui_controls(&mut self) -> Result<String, String> {
        self.lab.gui_controls()
    }
    /// The text of every control of the window of the script.
    fn gui_all_text(&mut self) -> Result<String, String> {
        self.lab.gui_all_text()
    }
    /// The opacity of the window of the script.
    fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
        self.lab.gui_opacity(setting)
    }
    /// The paste of a text into a control of the window of the script.
    fn gui_paste(&mut self, number: u64, text: &str) -> Result<(), String> {
        self.lab.gui_paste(number, text)
    }
}

/// Parse `#rrggbb`, `#rgb` or `rrggbb` into three bytes.
fn parse_colour(colour: &str) -> Result<[u8; 3], String> {
    let text = colour
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x");
    if !text.is_ascii() {
        return Err(format!("{colour:?} is not a colour: write it as #rrggbb"));
    }
    let byte = |part: &str| u8::from_str_radix(part, 16).map_err(|error| error.to_string());
    match text.len() {
        6 => Ok([byte(&text[0..2])?, byte(&text[2..4])?, byte(&text[4..6])?]),
        3 => Ok([
            byte(&text[0..1])? * 17,
            byte(&text[1..2])? * 17,
            byte(&text[2..3])? * 17,
        ]),
        _ => Err(format!("{colour:?} is not a colour: write it as #rrggbb")),
    }
}

// ---------------------------------------------------------------------------
// The attributes of a window of the X11 and the mapping of the style bits.
// ---------------------------------------------------------------------------

/// The mirror of the `XWindowAttributes` of the Xlib.
///
/// WHY a mirror: the Xlib writes the structure and never gives it back
/// to him. The shape is the one of the headers of the X11, and the
/// assertions below pin the place of the fields that the tree reads -- a
/// wrong place is a failure of the compilation and not a wrong answer in
/// the run.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct XWindowAttributesMirror {
    /// The place of the window inside its mother.
    pub x: c_int,
    pub y: c_int,
    /// The width and the height of the window.
    pub width: c_int,
    pub height: c_int,
    pub border_width: c_int,
    pub depth: c_int,
    pub visual: *mut c_void,
    pub root: c_ulong,
    pub class: c_int,
    pub bit_gravity: c_int,
    pub win_gravity: c_int,
    pub backing_store: c_int,
    pub backing_planes: c_ulong,
    pub backing_pixel: c_ulong,
    pub save_under: c_int,
    pub colormap: c_ulong,
    pub map_installed: c_int,
    /// The state of the map of the window: `IsViewable` when it is on
    /// the screen.
    pub map_state: c_int,
    pub all_event_masks: c_long,
    pub your_event_mask: c_long,
    pub do_not_propagate_mask: c_long,
    /// The window commands the screen, and the window manager does not
    /// arrange it.
    pub override_redirect: c_int,
    pub screen: *mut c_void,
}

const _: () = {
    assert!(std::mem::offset_of!(XWindowAttributesMirror, map_state) > 0);
    assert!(
        std::mem::offset_of!(XWindowAttributesMirror, map_state)
            < std::mem::offset_of!(XWindowAttributesMirror, override_redirect)
    );
    assert!(
        std::mem::offset_of!(XWindowAttributesMirror, override_redirect)
            < std::mem::size_of::<XWindowAttributesMirror>()
    );
};

// The places of LP64, which is the shape of a machine of 64 bits of the
// Linux and of the FreeBSD. A wrong place here is a wrong answer in the
// run, and the assertion turns it into a failure of the compilation.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "freebsd")
))]
const _: () = {
    assert!(std::mem::offset_of!(XWindowAttributesMirror, map_state) == 92);
    assert!(std::mem::offset_of!(XWindowAttributesMirror, override_redirect) == 120);
    assert!(std::mem::size_of::<XWindowAttributesMirror>() == 136);
};

/// The event of a client message, the mirror of the `XClientMessageEvent`.
///
/// WHY a mirror: the message that asks a change of the window manager is
/// an event, and the Xlib writes the whole event in the structure that
/// the hand gives to it.
#[repr(C)]
struct XClientMessageEvent {
    /// The type of the event: `ClientMessage`.
    kind: c_int,
    serial: c_ulong,
    /// True when the event was sent by `XSendEvent`.
    send_event: c_int,
    display: *mut c_void,
    /// The window of whom the message is.
    window: c_ulong,
    /// The type of the message: the atom that says it.
    message_type: c_ulong,
    /// The shape of the data: 32 for the numbers of 32 bits.
    format: c_int,
    /// The data of the message.
    data: [c_long; 5],
}

const _: () = {
    assert!(std::mem::offset_of!(XClientMessageEvent, window) == 32);
    assert!(std::mem::offset_of!(XClientMessageEvent, message_type) == 40);
    assert!(std::mem::offset_of!(XClientMessageEvent, format) == 48);
    assert!(std::mem::offset_of!(XClientMessageEvent, data) == 56);
};

/// `ClientMessage`: the type of the event of a client message.
const CLIENT_MESSAGE: c_int = 33;
/// `SubstructureRedirectMask | SubstructureNotifyMask`: the mask that the
/// window manager listens to on the root window.
///
/// WHY the two: the EWMH says that the client message goes to the root
/// window of the screen, and the manager listens to it with the two masks
/// of the substructure.
const SUBSTRUCTURE_MASK: c_long = (1 << 20) | (1 << 19);
/// `XA_CARDINAL`: the type of a number of 32 bits in a property.
const XA_CARDINAL: c_ulong = 6;
/// `XA_STRING`: the type of a Latin-1 string in a property (`WM_NAME`).
const XA_STRING: c_ulong = 31;
/// `IsViewable`: the state of the map of a window that is on the screen.
const IS_VIEWABLE: c_int = 2;
/// `IconicState`: the state of the ICCCM of a minimized window.
const ICONIC_STATE: c_long = 3;
/// `NormalState`: the state of the ICCCM of a restored window.
const NORMAL_STATE: c_long = 1;

/// How many levels of the tree of the windows the walk goes.
const THE_DEPTH_OF_THE_TREE: usize = 3;
/// How many windows the walk reads at most.
///
/// WHY a ceiling: the walk asks the server for each window, and a
/// session with thousands of windows cannot make the tree wait for all
/// of them.
const THE_MANY_WINDOWS: usize = 512;

/// How many clients the listing of the session reads at most.
///
/// WHY a ceiling: the client list of the window manager is a property of the
/// root window, and a session with thousands of clients cannot make the tree
/// wait for all of them.
const THE_MANY_CLIENTS: usize = 512;

/// The atoms that the walk of the windows needs.
///
/// WHY only once: each atom is a trip to the server, and the walk asks
/// for them once and uses the list in every window.
struct TheAtoms {
    /// The list of the windows that the window manager of the session
    /// manages: the `_NET_CLIENT_LIST` of the root window.
    net_client_list: c_ulong,
    /// The stacking-ordered (bottom-to-top) managed client windows:
    /// `_NET_CLIENT_LIST_STACKING`.
    net_client_list_stacking: c_ulong,
    net_wm_name: c_ulong,
    wm_class: c_ulong,
    net_wm_pid: c_ulong,
    net_wm_state: c_ulong,
    net_wm_state_above: c_ulong,
    net_wm_state_fullscreen: c_ulong,
    net_wm_state_maximized_vert: c_ulong,
    net_wm_state_maximized_horz: c_ulong,
    net_wm_state_hidden: c_ulong,
    net_wm_window_opacity: c_ulong,
}

impl TheAtoms {
    /// The atoms that the walk needs, asked of the server only once.
    fn of(display: *mut c_void) -> Self {
        Self {
            net_client_list: X11Desktop::the_atom(display, "_NET_CLIENT_LIST"),
            net_client_list_stacking: X11Desktop::the_atom(display, "_NET_CLIENT_LIST_STACKING"),
            net_wm_name: X11Desktop::the_atom(display, "_NET_WM_NAME"),
            wm_class: X11Desktop::the_atom(display, "WM_CLASS"),
            net_wm_pid: X11Desktop::the_atom(display, "_NET_WM_PID"),
            net_wm_state: X11Desktop::the_atom(display, "_NET_WM_STATE"),
            net_wm_state_above: X11Desktop::the_atom(display, "_NET_WM_STATE_ABOVE"),
            net_wm_state_fullscreen: X11Desktop::the_atom(display, "_NET_WM_STATE_FULLSCREEN"),
            net_wm_state_maximized_vert: X11Desktop::the_atom(
                display,
                "_NET_WM_STATE_MAXIMIZED_VERT",
            ),
            net_wm_state_maximized_horz: X11Desktop::the_atom(
                display,
                "_NET_WM_STATE_MAXIMIZED_HORZ",
            ),
            net_wm_state_hidden: X11Desktop::the_atom(display, "_NET_WM_STATE_HIDDEN"),
            net_wm_window_opacity: X11Desktop::the_atom(display, "_NET_WM_WINDOW_OPACITY"),
        }
    }
}

/// What the walk reads of a window of the X11.
///
/// WHY a structure: the style of a window is a FUNCTION of these facts,
/// and the function is pure -- this way it is tested on any machine,
/// without a server and without a screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowFacts {
    /// The number of the window on the server of the X11.
    pub id: u64,
    /// The number of the window that contains it, when it is inside
    /// another one.
    pub parent: u64,
    /// The title of the window: `_NET_WM_NAME` when it has one, and
    /// `WM_NAME` when it does not.
    pub name: String,
    /// The instance of the window: the first half of the `WM_CLASS`.
    pub instance: String,
    /// The class of the window: the second half of the `WM_CLASS`.
    pub class: String,
    /// The process that made the window, by the `_NET_WM_PID`.
    pub pid: i64,
    /// The place of the window.
    pub x: i64,
    pub y: i64,
    /// The size of the window.
    pub width: i64,
    pub height: i64,
    /// The window is on the screen: its `map_state` is `IsViewable`.
    pub visible: bool,
    /// The window is inside another window.
    pub has_parent: bool,
    /// The window is override-redirect: it commands the screen and the
    /// window manager does not arrange it.
    pub override_redirect: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_ABOVE`.
    pub above: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_FULLSCREEN`.
    pub fullscreen: bool,
    /// The `_NET_WM_STATE` has the two states of maximized.
    pub maximized: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_HIDDEN`.
    pub hidden: bool,
    /// The `_NET_WM_WINDOW_OPACITY` of the window, when it has one.
    pub opacity: Option<u32>,
}

/// The style of a window of the X11, in the bits of Windows that the X11
/// expresses.
///
/// The table is the choice of the tree, and each line says where the X11
/// reads the bit:
///
/// | bit | value | where it comes from in the X11 |
/// |-----|-------|------------------------------|
/// | `WS_VISIBLE` | `0x10000000` | the window is mapped (`map_state` is `IsViewable`) |
/// | `WS_CHILD` | `0x40000000` | the window is inside another window (its mother is not the root of the screen) |
/// | `WS_POPUP` | `0x80000000` | the window is override-redirect, or it is a top-level one |
/// | `WS_MINIMIZE` | `0x20000000` | the `_NET_WM_STATE` has the `_NET_WM_STATE_HIDDEN` |
/// | `WS_MAXIMIZE` | `0x01000000` | the `_NET_WM_STATE` has the `_NET_WM_STATE_MAXIMIZED_VERT` and the `_NET_WM_STATE_MAXIMIZED_HORZ` |
/// | `WS_EX_TOPMOST` | `0x00000008` | the `_NET_WM_STATE` has the `_NET_WM_STATE_ABOVE` |
/// | `WS_EX_LAYERED` | `0x00080000` | the window has the `_NET_WM_WINDOW_OPACITY` |
/// | `WS_EX_TRANSPARENT` | `0x00000020` | the X11 does not express it: it is never put |
///
/// The window that has none of these bits answers 0.
///
/// The window that lives at the top of the screen always has the
/// `WS_POPUP` -- a window of the X11 that stands on its own is a popup,
/// and one that is inside another window is a child -- and the zero is
/// the one of the extended style of a plain window.
///
/// WHY the numbers of Windows and not the ones of the X11: a script of the
/// v2 writes the bits of Windows (`WinSetStyle("title", 0x10000000)`), and
/// the tree has to answer a number that the same script understands on
/// any desktop.
pub fn style_bits(facts: &WindowFacts, extended: bool) -> i64 {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_MAXIMIZE, WS_MINIMIZE, WS_POPUP, WS_VISIBLE,
    };
    if extended {
        let mut bits = 0i64;
        if facts.above {
            bits |= i64::from(WS_EX_TOPMOST);
        }
        if facts.opacity.is_some() {
            bits |= i64::from(WS_EX_LAYERED);
        }
        return bits;
    }
    let mut bits = 0i64;
    if facts.visible {
        bits |= i64::from(WS_VISIBLE);
    }
    if facts.has_parent {
        bits |= i64::from(WS_CHILD);
    }
    if facts.override_redirect || !facts.has_parent {
        bits |= i64::from(WS_POPUP);
    }
    if facts.hidden {
        bits |= i64::from(WS_MINIMIZE);
    }
    if facts.maximized {
        bits |= i64::from(WS_MAXIMIZE);
    }
    bits
}

/// What a change of style means for the server of the X11.
///
/// WHY a plan and not the application: the plan is a pure function of the
/// facts and of the new style, and it can be tested on any machine,
/// without a server and without a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleAction {
    /// Map the window, or take it off the screen (`WS_VISIBLE`).
    Map(bool),
    /// Minimize the window, or restore it (`WS_MINIMIZE`).
    Minimized(bool),
    /// Maximize the window, or take it off the maximum (`WS_MAXIMIZE`).
    Maximized(bool),
    /// Put the window above the others, or take it off there
    /// (`WS_EX_TOPMOST`).
    Above(bool),
    /// Give an opacity to the window, or take it off it (`WS_EX_LAYERED`).
    Layered(bool),
    /// Enable or disable pointer pass-through via XShape `ShapeInput` (`WS_EX_TRANSPARENT`).
    ClickThrough(bool),
}

/// The plan of a change of style, or the refusal with the reason.
///
/// The `style` is the new ABSOLUTE style: the runtime has already
/// computed the `+`, the `-` and the `^` over the style that was there.
///
/// The bits that the X11 does not express are refused with the reason --
/// a window that cannot be changed is a failure, and not a silent "0".
///
/// The refusal of the mother of a window holds for the `WS_CHILD` and for
/// the `WS_POPUP`: the mother of a window of the X11 is decided when it
/// is made, and a window that is at the top of the screen cannot go
/// inside another window. A style that does not carry the `WS_POPUP` of a
/// window that is at the top of the screen is refused with that reason.
pub fn plan_style_change(
    current: &WindowFacts,
    style: i64,
    extended: bool,
) -> Result<Vec<StyleAction>, String> {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZE, WS_MINIMIZE,
        WS_POPUP, WS_VISIBLE,
    };
    // The style of the v2 is of 32 bits, and this is how it is read: the
    // `ATOU` of the v2 stops at the number of 32 bits.
    let wanted = style as u32;
    let mut actions = Vec::new();
    if extended {
        let above = wanted & WS_EX_TOPMOST != 0;
        if above != current.above {
            actions.push(StyleAction::Above(above));
        }
        let layered = wanted & WS_EX_LAYERED != 0;
        if layered != current.opacity.is_some() {
            actions.push(StyleAction::Layered(layered));
        }
        if wanted & WS_EX_TRANSPARENT != 0 {
            actions.push(StyleAction::ClickThrough(true));
        }
        return Ok(actions);
    }
    let visible = wanted & WS_VISIBLE != 0;
    if visible != current.visible {
        actions.push(StyleAction::Map(visible));
    }
    // The `WS_CHILD` and the `WS_POPUP` say where the window lives: the
    // mother of a window of the X11 is decided when it is made, and the
    // X server does not have a call that changes it.
    let child = wanted & WS_CHILD != 0;
    let popup = wanted & WS_POPUP != 0;
    let is_child = current.has_parent;
    let is_popup = current.override_redirect || !current.has_parent;
    if child != is_child || popup != is_popup {
        return Err(
            "the X11 server does not express WS_CHILD (0x40000000) nor WS_POPUP \
             (0x80000000): the mother of a window is decided when the window is made, and \
             the X server has no call that changes it"
                .to_string(),
        );
    }
    let minimized = wanted & WS_MINIMIZE != 0;
    if minimized != current.hidden {
        actions.push(StyleAction::Minimized(minimized));
    }
    let maximized = wanted & WS_MAXIMIZE != 0;
    if maximized != current.maximized {
        actions.push(StyleAction::Maximized(maximized));
    }
    Ok(actions)
}

/// The colour that a window lets through.
///
/// WHY the empty text: the X11 does not have the colour key of a window
/// of Windows. The transparency of a window of the X11 is the alpha of
/// the `_NET_WM_WINDOW_OPACITY`, and it reaches the whole window -- there
/// is no colour that is not drawn. The answer is the same one that the v2
/// gives for a window that is not "layered": the empty text.
pub fn trans_colour(facts: &WindowFacts) -> String {
    let _ = facts;
    String::new()
}

// ---------------------------------------------------------------------------
// The region of a window: the shapes of it, as a mask of pixels.
// ---------------------------------------------------------------------------

/// The shape of a region, and the place of it in the window.
///
/// WHY rectangles and not a mask of pixels: the SHAPE extension takes the
/// region of a window as a list of rectangles, and a rounded corner, an
/// ellipse and a polygon are all a list of the rows of pixels that they
/// hold. The mask of pixels is the other way of the extension, and it
/// needs a bitmap whose layout the tree would have to guess -- measured on
/// the box (pod158c), the layout that `XCreateBitmapFromData` builds is
/// not the one that the server reads, and the rows of the mask land
/// shifted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TheShapeOfARegion {
    /// The rows of pixels that the shape holds, one rectangle for each of
    /// them, in the coordinates of the window.
    pub rectangles: Vec<XRectangle>,
    /// The box of the pixels that the shape holds, in the coordinates of
    /// the window.
    ///
    /// WHY it is not the box of the region: the server reads back the box
    /// of the pixels that are INSIDE the shape, and a shape that is flat --
    /// an ellipse of two pixels of height, say -- does not reach the sides
    /// of the box that was asked for.
    pub held: TheBox,
}

/// A box of a shape: the place and the size of it, in the coordinates of
/// the window that carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TheBox {
    /// The left of the box.
    pub left: i64,
    /// The top of the box.
    pub top: i64,
    /// How wide the box is.
    pub width: i64,
    /// How tall the box is.
    pub height: i64,
}

/// The rows of pixels that a shape holds, one rectangle for each of them.
///
/// WHY the rows and not the pixels: the SHAPE extension takes the region
/// of a window as rectangles, and a row of pixels that the shape holds is
/// a rectangle. The shape that the server draws is the same one that the
/// tree holds.
fn the_rectangles_of_a_shape(
    width: i64,
    height: i64,
    mut inside: impl FnMut(i64, i64) -> bool,
) -> (Vec<XRectangle>, Option<TheBox>) {
    let mut rectangles: Vec<XRectangle> = Vec::new();
    let mut left = width;
    let mut top = height;
    let mut right: i64 = -1;
    let mut bottom: i64 = -1;
    for y in 0..height {
        let mut x = 0;
        while x < width {
            if !inside(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && inside(x, y) {
                x += 1;
            }
            // The rectangle that the row holds, in the coordinates of the
            // shape.
            let rectangle = XRectangle {
                x: start as c_short,
                y: y as c_short,
                width: (x - start) as c_ushort,
                height: 1,
            };
            // WHY the merge with the row above: two rows that hold the
            // same run of pixels are one rectangle that is one pixel
            // taller, and the list of the rectangles stays short enough
            // for the request of the server.
            let merged = match rectangles.last_mut() {
                Some(last)
                    if last.x == rectangle.x
                        && last.width == rectangle.width
                        && last.y as i64 + last.height as i64 == y =>
                {
                    last.height += 1;
                    true
                }
                _ => false,
            };
            if !merged {
                rectangles.push(rectangle);
            }
            left = left.min(start);
            top = top.min(y);
            right = right.max(x - 1);
            bottom = bottom.max(y);
        }
    }
    // The box of the pixels that the shape holds: it is the shape that the
    // server reads back.
    let held = if right < 0 {
        None
    } else {
        Some(TheBox {
            left,
            top,
            width: right - left + 1,
            height: bottom - top + 1,
        })
    };
    (rectangles, held)
}

/// Whether a pixel is inside the ellipse that a box inscribes.
///
/// WHY the middle of the pixel and not its corner: a pixel is inside the
/// shape when the middle of it is, and that is what the machine of Windows
/// does with the region it draws.
fn the_ellipse_holds(x: i64, y: i64, box_of: &TheBox) -> bool {
    if box_of.width <= 0 || box_of.height <= 0 {
        return false;
    }
    let radius_x = box_of.width as f64 / 2.0;
    let radius_y = box_of.height as f64 / 2.0;
    let centre_x = box_of.left as f64 + radius_x;
    let centre_y = box_of.top as f64 + radius_y;
    let px = x as f64 + 0.5 - centre_x;
    let py = y as f64 + 0.5 - centre_y;
    (px * px) / (radius_x * radius_x) + (py * py) / (radius_y * radius_y) <= 1.0
}

/// Whether a pixel is inside a rectangle with rounded corners.
///
/// WHY the corners are ellipses: that is the shape that the machine of
/// Windows draws with `CreateRoundRectRgn`, and the region of the v1 asks
/// for it with the "R<w>-<h>" of its text.
fn the_rounded_rectangle_holds(
    x: i64,
    y: i64,
    box_of: &TheBox,
    radius_x: i64,
    radius_y: i64,
) -> bool {
    let (left, top, width, height) = (box_of.left, box_of.top, box_of.width, box_of.height);
    if width <= 0 || height <= 0 {
        return false;
    }
    let right = left + width;
    let bottom = top + height;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    // The corner that the pixel is in, and the ellipse of that corner.
    let radius_x = radius_x.clamp(0, width / 2);
    let radius_y = radius_y.clamp(0, height / 2);
    if radius_x == 0 || radius_y == 0 {
        return true;
    }
    let (centre_x, centre_y) = if x < left + radius_x {
        if y < top + radius_y {
            (left + radius_x, top + radius_y)
        } else if y >= bottom - radius_y {
            (left + radius_x, bottom - radius_y)
        } else {
            return true;
        }
    } else if x >= right - radius_x {
        if y < top + radius_y {
            (right - radius_x, top + radius_y)
        } else if y >= bottom - radius_y {
            (right - radius_x, bottom - radius_y)
        } else {
            return true;
        }
    } else {
        return true;
    };
    let px = x as f64 + 0.5 - centre_x as f64;
    let py = y as f64 + 0.5 - centre_y as f64;
    (px * px) / ((radius_x * radius_x) as f64) + (py * py) / ((radius_y * radius_y) as f64) <= 1.0
}

/// Whether a pixel is inside a polygon.
///
/// WHY the winding rule and the rule of the alternate areas: the region of
/// the v1 asks for the winding rule with the "Wind" of its text, and the
/// other rule is the one that the machine of Windows uses when the text
/// does not ask for it.
fn the_polygon_holds(x: i64, y: i64, points: &[(i64, i64)], winding: bool) -> bool {
    let px = x as f64 + 0.5;
    let py = y as f64 + 0.5;
    let mut crossings = 0;
    let mut turns = 0;
    for (index, first) in points.iter().enumerate() {
        let second = points[(index + 1) % points.len()];
        let (x1, y1) = (first.0 as f64, first.1 as f64);
        let (x2, y2) = (second.0 as f64, second.1 as f64);
        // The pixel is ON an edge of the polygon: it is inside it.
        let on_edge = ((x2 - x1) * (py - y1) - (y2 - y1) * (px - x1)).abs() < f64::EPSILON
            && px >= x1.min(x2)
            && px <= x1.max(x2)
            && py >= y1.min(y2)
            && py <= y1.max(y2);
        if on_edge {
            return true;
        }
        // The edge crosses the line of the pixel.
        if (y1 > py) != (y2 > py) {
            let at = (x2 - x1) * (py - y1) / (y2 - y1) + x1;
            if px < at {
                crossings += 1;
                if y2 > y1 {
                    turns += 1;
                } else {
                    turns -= 1;
                }
            }
        }
    }
    if winding {
        turns != 0
    } else {
        crossings % 2 == 1
    }
}

/// The box that holds a polygon.
fn the_box_of_a_polygon(points: &[(i64, i64)]) -> Option<TheBox> {
    let first = points.first()?;
    let mut left = first.0;
    let mut right = first.0;
    let mut top = first.1;
    let mut bottom = first.1;
    for (x, y) in points {
        left = left.min(*x);
        right = right.max(*x);
        top = top.min(*y);
        bottom = bottom.max(*y);
    }
    Some(TheBox {
        left,
        top,
        width: right - left,
        height: bottom - top,
    })
}

/// The box of a region: the place and the size of the shape it asks for.
pub(crate) fn the_box_of_a_region(
    region: &ahk::desktop::WindowRegion,
) -> Option<TheBox> {
    match region.kind {
        ahk::desktop::WindowRegionKind::Rectangle
        | ahk::desktop::WindowRegionKind::RoundedRectangle
        | ahk::desktop::WindowRegionKind::Ellipse => Some(TheBox {
            left: region.x,
            top: region.y,
            width: region.width,
            height: region.height,
        }),
        ahk::desktop::WindowRegionKind::Polygon => the_box_of_a_polygon(&region.points),
        ahk::desktop::WindowRegionKind::None => None,
    }
}

/// The box of a region, cut by the window that carries it.
///
/// WHY the cut: the region of the machine of Windows is cut by the window
/// too, and the part of a shape that is outside of the window is never
/// seen. It also keeps the memory of a mask the size of the window.
pub(crate) fn the_box_of_a_region_in_the_window(
    region: &ahk::desktop::WindowRegion,
    window_width: i64,
    window_height: i64,
) -> Option<TheBox> {
    let box_of = the_box_of_a_region(region)?;
    let left = box_of.left.max(0);
    let top = box_of.top.max(0);
    let width = box_of.width.min(window_width - left);
    let height = box_of.height.min(window_height - top);
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(TheBox {
        left,
        top,
        width,
        height,
    })
}

/// The shape of a region, as the rows of pixels that it holds.
///
/// The rectangle is not here: the extension takes it as a rectangle, and a
/// list of rows of it would be the same shape with more work.
pub(crate) fn the_shape_of_a_region(
    region: &ahk::desktop::WindowRegion,
    window_width: i64,
    window_height: i64,
) -> Option<TheShapeOfARegion> {
    let box_of = the_box_of_a_region_in_the_window(region, window_width, window_height)?;
    let radius_x = region.radius_x;
    let radius_y = region.radius_y;
    let winding = region.winding;
    let points = region.points.clone();
    let kind = region.kind;
    let (mut rectangles, held_in_the_shape) = the_rectangles_of_a_shape(
        box_of.width,
        box_of.height,
        |x, y| {
            let absolute_x = box_of.left + x;
            let absolute_y = box_of.top + y;
            match kind {
                ahk::desktop::WindowRegionKind::RoundedRectangle => {
                    the_rounded_rectangle_holds(absolute_x, absolute_y, &box_of, radius_x, radius_y)
                }
                ahk::desktop::WindowRegionKind::Ellipse => {
                    the_ellipse_holds(absolute_x, absolute_y, &box_of)
                }
                ahk::desktop::WindowRegionKind::Polygon => {
                    the_polygon_holds(absolute_x, absolute_y, &points, winding)
                }
                _ => false,
            }
        },
    );
    // The rows are in the coordinates of the shape; the shape is in the
    // coordinates of the window.
    for rectangle in rectangles.iter_mut() {
        rectangle.x += box_of.left as c_short;
        rectangle.y += box_of.top as c_short;
    }
    // The box of the pixels that the shape holds, in the coordinates of the
    // window: it is what the server reads back. A shape with no pixel
    // inside it is the shape of nothing, and the server says so with a
    // box of no size.
    let held = held_in_the_shape.map_or(
        TheBox {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        },
        |held| TheBox {
            left: held.left + box_of.left,
            top: held.top + box_of.top,
            width: held.width,
            height: held.height,
        },
    );
    Some(TheShapeOfARegion { rectangles, held })
}

/// The number of a window as the script reads it.
///
/// WHY a function: the number of a window of the X11 is an `XID` of 32
/// bits, and this is the only passage between the number of the server
/// and the number that the script reads. On a machine of 64 bits the
/// conversion is the same thing, and the `clippy` complains about it
/// without a reason.
#[allow(clippy::unnecessary_cast)]
fn the_number_of_a_window(id: c_ulong) -> u64 {
    id as u64
}

/// The number of a window as the server of the X11 calls it.
///
/// WHY a function: the passage on the other side of the same account, and
/// the same reason of the `clippy`.
#[allow(clippy::unnecessary_cast)]
fn the_window_id(id: u64) -> c_ulong {
    id as c_ulong
}

/// The number of a control, when its text is a number.
///
/// WHY the hexadecimal as well: the number of a window of the X11 is
/// written in decimal by the `xwininfo`, but a script can write the `0x`
/// that the rest of the tree uses.
fn the_number_of_a_control(text: &str) -> Option<u64> {
    let text = text.trim();
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u64::from_str_radix(digits, 16).ok();
    }
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok()
}

/// Scale a 32-bit `_NET_WM_WINDOW_OPACITY` cardinal into an AHK 0..=255 alpha.
fn opacity_to_alpha(opacity: u32) -> i64 {
    (((opacity as u64) * 255 + (u32::MAX as u64 / 2)) / (u32::MAX as u64)) as i64
}

/// Scale an AHK 0..=255 alpha into a 32-bit `_NET_WM_WINDOW_OPACITY` cardinal.
fn alpha_to_opacity(alpha: i64) -> c_ulong {
    let clamped = alpha.clamp(0, 255) as u64;
    ((clamped * u32::MAX as u64) / 255) as c_ulong
}

/// The AHK min/max state from X11 window facts: `1` maximized, `-1` minimized,
/// `0` normal.
fn window_min_max_state(facts: &WindowFacts) -> i64 {
    if facts.maximized {
        1
    } else if facts.hidden || !facts.visible {
        -1
    } else {
        0
    }
}

/// Whether a window matches a title query and is not excluded by `excludes`.
fn x11_window_matches(
    window: &ahk::desktop::WindowInfo,
    title: &str,
    mode: TitleMatch,
    excludes: &[String],
) -> Result<bool, String> {
    if title.is_empty() && excludes.is_empty() {
        return Ok(false);
    }
    let matched = if title.is_empty() {
        true
    } else if title.eq_ignore_ascii_case("A") {
        window.active
    } else {
        title_matches(&window.title, title, mode)?
    };
    if !matched {
        return Ok(false);
    }
    for excluded in excludes {
        if !excluded.is_empty() && title_matches(&window.title, excluded, mode)? {
            return Ok(false);
        }
    }
    Ok(true)
}

impl X11Desktop {
    /// The text of a property of a window, without the zero of the end.
    fn the_text_of_a_property(display: *mut c_void, window: c_ulong, property: c_ulong) -> String {
        let bytes = ffi::property_bytes(display, window, property, 4096);
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    /// The place (in root/screen coordinates) and the size of a window.
    fn the_geometry_of(display: *mut c_void, window: c_ulong) -> (i64, i64, i64, i64) {
        let mut root: c_ulong = 0;
        let mut x: c_int = 0;
        let mut y: c_int = 0;
        let mut width: c_uint = 0;
        let mut height: c_uint = 0;
        let mut border: c_uint = 0;
        let mut depth: c_uint = 0;
        let answered = ffi::XGetGeometry(
            display,
            window,
            &mut root,
            &mut x,
            &mut y,
            &mut width,
            &mut height,
            &mut border,
            &mut depth,
        );
        if answered == 0 {
            return (0, 0, 0, 0);
        }
        if root != 0 && window != root {
            let mut screen_x: c_int = 0;
            let mut screen_y: c_int = 0;
            let mut child: c_ulong = 0;
            if ffi::XTranslateCoordinates(
                display,
                window,
                root,
                0,
                0,
                &mut screen_x,
                &mut screen_y,
                &mut child,
            ) != 0
            {
                x = screen_x;
                y = screen_y;
            }
        }
        (x as i64, y as i64, width as i64, height as i64)
    }

    /// Screen-coordinate geometry of a specific X11 window ID.
    pub fn window_geometry_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowGeometry> {
        if id <= 0 {
            return None;
        }
        let display = self.connection().ok()?;
        let (x, y, width, height) = Self::the_geometry_of(display, id as c_ulong);
        if width <= 0 || height <= 0 {
            return None;
        }
        Some(ahk::desktop::WindowGeometry {
            x,
            y,
            width,
            height,
        })
    }

    /// Topmost viewable managed window containing `(x, y)` in Z-order, skipping
    /// `override_redirect` popups (e.g. overlays), hidden/minimized windows, and
    /// windows owned by any PID in `ignore_pids`.
    pub fn top_window_at(
        &mut self,
        x: i64,
        y: i64,
        ignore_pids: &[u32],
    ) -> Result<Option<i64>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let mut candidates = if atoms.net_client_list_stacking != 0 {
            ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list_stacking,
                THE_MANY_CLIENTS as c_long,
            )
        } else {
            Vec::new()
        };
        if candidates.is_empty() && atoms.net_client_list != 0 {
            candidates = ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list,
                THE_MANY_CLIENTS as c_long,
            );
        }
        if candidates.is_empty() {
            candidates = ffi::query_tree(display, root);
        }
        // Both `_NET_CLIENT_LIST_STACKING` and `XQueryTree` are ordered bottom-to-top.
        for window in candidates.into_iter().rev() {
            let Some(attrs) = ffi::window_attributes(display, window) else {
                continue;
            };
            if attrs.map_state != IS_VIEWABLE || attrs.override_redirect != 0 {
                continue;
            }
            if atoms.net_wm_state != 0 && atoms.net_wm_state_hidden != 0 {
                let states = ffi::property_atoms(display, window, atoms.net_wm_state, 32);
                if states.contains(&atoms.net_wm_state_hidden) {
                    continue;
                }
            }
            if !ignore_pids.is_empty()
                && atoms.net_wm_pid != 0
                && let Some(pid) = ffi::property_u32(display, window, atoms.net_wm_pid)
                && ignore_pids.contains(&pid)
            {
                continue;
            }
            let (wx, wy, ww, wh) = Self::the_geometry_of(display, window);
            if ww > 0 && wh > 0 && x >= wx && x < wx + ww && y >= wy && y < wy + wh {
                return Ok(Some(the_number_of_a_window(window) as i64));
            }
        }
        Ok(None)
    }

    /// Currently held X11 pointer buttons (`LButton`, `MButton`, `RButton`) via
    /// `XQueryPointer`'s modifier/button mask.
    pub fn pointer_buttons_down(&mut self) -> Result<Vec<String>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_return: c_ulong = 0;
        let mut child_return: c_ulong = 0;
        let mut root_x: c_int = 0;
        let mut root_y: c_int = 0;
        let mut win_x: c_int = 0;
        let mut win_y: c_int = 0;
        let mut mask: c_uint = 0;
        let asked = ffi::XQueryPointer(
            display,
            root,
            &mut root_return,
            &mut child_return,
            &mut root_x,
            &mut root_y,
            &mut win_x,
            &mut win_y,
            &mut mask,
        );
        if asked == 0 {
            return Err("XQueryPointer answered nothing about pointer buttons".to_string());
        }
        Ok(Self::pointer_buttons_from_mask(mask))
    }

    /// Decode X11 `XQueryPointer` button mask bits (`Button1Mask..Button3Mask`)
    /// into canonical AHK button names.
    pub fn pointer_buttons_from_mask(mask: c_uint) -> Vec<String> {
        let mut out = Vec::new();
        if (mask & (1 << 8)) != 0 {
            out.push("LButton".to_string());
        }
        if (mask & (1 << 9)) != 0 {
            out.push("MButton".to_string());
        }
        if (mask & (1 << 10)) != 0 {
            out.push("RButton".to_string());
        }
        out
    }

    /// The windows of the session, with the facts that the listing of them
    /// needs.
    ///
    /// WHY the client list: the EWMH says that the window manager of a
    /// session publishes the windows that it manages in the property
    /// `_NET_CLIENT_LIST` of the root window, and a client is a window of the
    /// top level -- the one that a script names. The children of the root are
    /// the answer when the manager publishes no list: they are the windows of
    /// the top level of the tree of the X11.
    ///
    /// WHY the order of the server: the listing is in the order the server
    /// publishes it, and the tree does not reorder it.
    fn the_windows_of_the_session(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let active = ffi::active_window(display, root).unwrap_or(0);
        let clients = if atoms.net_client_list == 0 {
            Vec::new()
        } else {
            ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list,
                THE_MANY_CLIENTS as c_long,
            )
        };
        let windows = if clients.is_empty() {
            ffi::query_tree(display, root)
        } else {
            clients
        };
        Ok(windows
            .into_iter()
            .map(|window| Self::the_window_of_the_listing(display, &atoms, window, active))
            .collect())
    }

    /// The listing of one window of the session.
    ///
    /// WHY the `_NET_WM_NAME` and not the `WM_NAME`: the first one is the
    /// UTF-8 title that the window manager shows, and the second one is the
    /// old title, in the encoding of the locale. A window that has no
    /// `_NET_WM_NAME` answers the `WM_NAME`.
    ///
    /// WHY the class is the second half of the `WM_CLASS`: the property brings
    /// the instance of the program and the class of the window, and the class
    /// is the one that names the window.
    ///
    /// WHY the text is empty: the X server publishes no text of a window. The
    /// texts of the controls of a window of another program are the business of
    /// the accessibility layer, and the tree reads them there.
    ///
    /// WHY the executable is empty: the name of the file of the program is read
    /// when a criterion asks for it -- it is a call that opens the process of
    /// every window, and a list that nobody asks for does not pay for it.
    fn the_window_of_the_listing(
        display: *mut c_void,
        atoms: &TheAtoms,
        window: c_ulong,
        active: c_ulong,
    ) -> ahk::desktop::WindowInfo {
        let mut title = String::new();
        if atoms.net_wm_name != 0 {
            title = Self::the_text_of_a_property(display, window, atoms.net_wm_name);
        }
        if title.is_empty() {
            title = ffi::fetch_name(display, window).unwrap_or_default();
        }
        let mut class = String::new();
        if atoms.wm_class != 0 {
            let bytes = ffi::property_bytes(display, window, atoms.wm_class, 1024);
            let text = String::from_utf8_lossy(&bytes);
            let mut parts = text.split('\0');
            let instance = parts.next().unwrap_or_default().to_string();
            class = parts.next().unwrap_or_default().to_string();
            if class.is_empty() {
                class = instance;
            }
        }
        let mut pid = 0;
        if atoms.net_wm_pid != 0
            && let Some(value) = ffi::property_u32(display, window, atoms.net_wm_pid) {
                pid = value as i64;
            }
        ahk::desktop::WindowInfo {
            id: the_number_of_a_window(window) as i64,
            title,
            class,
            active: window == active,
            exe: String::new(),
            pid,
            text: String::new(),
        }
    }

    /// The facts of all the windows of the session, in one walk.
    ///
    /// WHY one walk: each attribute of a window is a trip to the server
    /// of the X11, and a question per attribute and per window is a
    /// storm of questions. The walk reads what matters of each window
    /// only once, and the rest of the backend asks the list.
    fn the_facts_of_the_windows(&mut self) -> Result<Vec<WindowFacts>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let mut facts = Vec::new();
        let mut level = vec![root];
        for _ in 0..THE_DEPTH_OF_THE_TREE {
            let mut next = Vec::new();
            for parent in level {
                for window in ffi::query_tree(display, parent) {
                    facts.push(self.the_facts_of_a_window(display, root, &atoms, window, parent));
                    if facts.len() >= THE_MANY_WINDOWS {
                        return Ok(facts);
                    }
                    next.push(window);
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        Ok(facts)
    }

    /// The facts of a window, read one by one.
    #[allow(clippy::too_many_arguments)]
    fn the_facts_of_a_window(
        &self,
        display: *mut c_void,
        root: c_ulong,
        atoms: &TheAtoms,
        window: c_ulong,
        parent: c_ulong,
    ) -> WindowFacts {
        let mut facts = WindowFacts {
            id: the_number_of_a_window(window),
            parent: the_number_of_a_window(parent),
            ..WindowFacts::default()
        };
        // The title: the `_NET_WM_NAME` when the window has one, and the
        // `WM_NAME` when it does not.
        if atoms.net_wm_name != 0 {
            facts.name = Self::the_text_of_a_property(display, window, atoms.net_wm_name);
        }
        if facts.name.is_empty() {
            facts.name = ffi::fetch_name(display, window).unwrap_or_default();
        }
        // The class: the `WM_CLASS` brings the instance and the class,
        // separated by a zero.
        if atoms.wm_class != 0 {
            let bytes = ffi::property_bytes(display, window, atoms.wm_class, 1024);
            let text = String::from_utf8_lossy(&bytes);
            let mut parts = text.split('\0');
            facts.instance = parts.next().unwrap_or_default().to_string();
            facts.class = parts.next().unwrap_or_default().to_string();
        }
        // The process: the `_NET_WM_PID`.
        if atoms.net_wm_pid != 0
            && let Some(pid) = ffi::property_u32(display, window, atoms.net_wm_pid) {
                facts.pid = pid as i64;
            }
        // The geometry.
        let (x, y, width, height) = Self::the_geometry_of(display, window);
        facts.x = x;
        facts.y = y;
        facts.width = width;
        facts.height = height;
        // The map and the override-redirect.
        if let Some(attributes) = ffi::window_attributes(display, window) {
            facts.visible = attributes.map_state == IS_VIEWABLE;
            facts.override_redirect = attributes.override_redirect != 0;
        }
        // The mother: the window lives inside another one when its
        // mother is not the root of the screen.
        facts.has_parent = parent != 0 && parent != root;
        // The states.
        if atoms.net_wm_state != 0 {
            let states = ffi::property_atoms(display, window, atoms.net_wm_state, 64);
            let has = |atom: c_ulong| atom != 0 && states.contains(&atom);
            facts.above = has(atoms.net_wm_state_above);
            facts.fullscreen = has(atoms.net_wm_state_fullscreen);
            // The `WS_MAXIMIZE` is the window in both senses: the EWMH
            // says that a maximized window has the two states.
            facts.maximized =
                has(atoms.net_wm_state_maximized_vert) && has(atoms.net_wm_state_maximized_horz);
            facts.hidden = has(atoms.net_wm_state_hidden);
        }
        // The opacity.
        if atoms.net_wm_window_opacity != 0 {
            facts.opacity = ffi::property_u32(display, window, atoms.net_wm_window_opacity);
        }
        facts
    }

    /// The facts of the first window whose title matches what is looked
    /// for.
    ///
    /// WHY the mode of the runtime: the `SetTitleMatchMode` of the script
    /// holds for every question about a window, and the `WinGetStyle` of
    /// the v2 uses the mode that is in force.
    fn the_facts_of_the_window(&mut self, title: &str) -> Result<WindowFacts, String> {
        if title.is_empty() {
            return Err(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            );
        }
        let mode = ahk::settings::title_match_mode();
        for facts in self.the_facts_of_the_windows()? {
            if title_matches(&facts.name, title, mode)? {
                return Ok(facts);
            }
        }
        Err(format!("no X11 window has a title that matches {title:?}"))
    }

    /// The facts of a control of a window.
    ///
    /// WHY the control is looked for like this: the X11 does not have
    /// the named control of a window -- a control is a window of its own,
    /// inside the window -- and the v2 takes the name of a control, its
    /// number or its class. The number of a control of the X11 is the
    /// number of the window of the control, and its class is the one of
    /// the `WM_CLASS`.
    fn the_facts_of_the_control(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<WindowFacts, String> {
        let window = self.the_facts_of_the_window(title)?;
        let wanted = control.trim();
        if wanted.is_empty() {
            return Err("the control has no name".to_string());
        }
        let facts = self.the_facts_of_the_windows()?;
        let children: Vec<&WindowFacts> = facts
            .iter()
            .filter(|facts| facts.parent == window.id)
            .collect();
        // The number: the number of the window of the control.
        if let Some(number) = the_number_of_a_control(wanted) {
            if let Some(found) = children.iter().find(|facts| facts.id == number) {
                return Ok((*found).clone());
            }
            return Err(format!(
                "the window {title:?} has no control with the number {number}"
            ));
        }
        // The class: the `WM_CLASS` of the control.
        for facts in children {
            if facts.class.eq_ignore_ascii_case(wanted)
                || facts.instance.eq_ignore_ascii_case(wanted)
            {
                return Ok(facts.clone());
            }
        }
        Err(format!(
            "the window {title:?} has no control named {wanted:?}"
        ))
    }

    /// Sends a client message to the root window of the screen.
    ///
    /// WHY to the root: the EWMH says that the request of a change of
    /// state goes to the root window of the screen, and the window
    /// manager listens to it with the masks of the substructure.
    fn send_a_client_message(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        message_type: c_ulong,
        data: [c_long; 5],
    ) -> Result<(), String> {
        if message_type == 0 {
            return Err("the X server has no atom for that message".to_string());
        }
        let mut event = XClientMessageEvent {
            kind: CLIENT_MESSAGE,
            serial: 0,
            send_event: 1,
            display,
            window,
            message_type,
            format: 32,
            data,
        };
        ffi::XSendEvent(
            display,
            root,
            0,
            SUBSTRUCTURE_MASK,
            (&mut event as *mut XClientMessageEvent).cast::<c_void>(),
        );
        ffi::XFlush(display);
        Ok(())
    }

    /// Asks the window manager to put a state in the window, or to take
    /// it away.
    ///
    /// WHY a client message: the `_NET_WM_STATE` is of the window
    /// manager, and the EWMH says that the client asks for the change
    /// with a message to the root window of the screen.
    fn change_the_state(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        state: c_ulong,
        add: bool,
    ) -> Result<(), String> {
        let message_type = Self::the_atom(display, "_NET_WM_STATE");
        // The data: the action (0 = take away, 1 = put), the atom of
        // the state, the source (1 = the application) and two empty
        // places.
        Self::send_a_client_message(
            display,
            root,
            window,
            message_type,
            [if add { 1 } else { 0 }, state as c_long, 1, 0, 0],
        )
    }

    /// Minimizes the window, or restores it, by the message of the ICCCM.
    ///
    /// WHY the ICCCM and not the EWMH: the `_NET_WM_STATE_HIDDEN` is a
    /// state that the window manager puts when it minimizes a window, and
    /// the request of the minimization is the message `WM_CHANGE_STATE`
    /// of the ICCCM, with the state `IconicState`.
    fn change_the_iconic_state(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        iconic: bool,
    ) -> Result<(), String> {
        let message_type = Self::the_atom(display, "WM_CHANGE_STATE");
        Self::send_a_client_message(
            display,
            root,
            window,
            message_type,
            [if iconic { ICONIC_STATE } else { NORMAL_STATE }, 0, 0, 0, 0],
        )
    }

    /// Applies the plan of a change of style on the server of the X11.
    fn apply_style_actions(
        &mut self,
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        actions: &[StyleAction],
    ) -> Result<(), String> {
        let atoms = TheAtoms::of(display);
        for action in actions {
            match *action {
                StyleAction::Map(true) => {
                    ffi::XMapWindow(display, window);
                }
                StyleAction::Map(false) => {
                    ffi::XUnmapWindow(display, window);
                }
                StyleAction::Above(above) => {
                    Self::change_the_state(display, root, window, atoms.net_wm_state_above, above)?;
                }
                StyleAction::Maximized(maximized) => {
                    Self::change_the_state(
                        display,
                        root,
                        window,
                        atoms.net_wm_state_maximized_vert,
                        maximized,
                    )?;
                    Self::change_the_state(
                        display,
                        root,
                        window,
                        atoms.net_wm_state_maximized_horz,
                        maximized,
                    )?;
                }
                StyleAction::Minimized(minimized) => {
                    Self::change_the_iconic_state(display, root, window, minimized)?;
                }
                StyleAction::Layered(layered) => {
                    if layered {
                        // The opacity of a window that lets nothing
                        // through: the `0xFFFFFFFF` of the EWMH.
                        let value: c_ulong = 0xffff_ffff;
                        ffi::XChangeProperty(
                            display,
                            window,
                            atoms.net_wm_window_opacity,
                            XA_CARDINAL,
                            32,
                            0,
                            (&value as *const c_ulong).cast::<c_uchar>(),
                            1,
                        );
                    } else {
                        // The window without opacity is a window
                        // without the property: there is no value that
                        // means "this window is not transparent".
                        ffi::XDeleteProperty(display, window, atoms.net_wm_window_opacity);
                    }
                }
                StyleAction::ClickThrough(on) => {
                    // XShape `ShapeInput = 2`, `ShapeSet = 0`: empty rect list makes the
                    // window click-through (`WS_EX_TRANSPARENT`); `None` mask restores input.
                    unsafe {
                        unsafe extern "C" {
                            fn dlopen(f: *const c_char, flags: c_int) -> *mut c_void;
                            fn dlsym(h: *mut c_void, s: *const c_char) -> *mut c_void;
                            fn dlclose(h: *mut c_void) -> c_int;
                        }
                        let lib = dlopen(c"libXext.so.6".as_ptr(), 1);
                        if !lib.is_null() {
                            if on {
                                let sym = dlsym(lib, c"XShapeCombineRectangles".as_ptr());
                                if !sym.is_null() {
                                    let f: unsafe extern "C" fn(
                                        *mut c_void, c_ulong, c_int, c_int, c_int,
                                        *const c_void, c_int, c_int, c_int,
                                    ) = std::mem::transmute(sym);
                                    f(display, window, 2, 0, 0, std::ptr::null(), 0, 0, 0);
                                }
                            } else {
                                let sym = dlsym(lib, c"XShapeCombineMask".as_ptr());
                                if !sym.is_null() {
                                    let f: unsafe extern "C" fn(
                                        *mut c_void, c_ulong, c_int, c_int, c_int, c_ulong, c_int,
                                    ) = std::mem::transmute(sym);
                                    f(display, window, 2, 0, 0, 0, 0);
                                }
                            }
                            dlclose(lib);
                        }
                    }
                }
            }
        }
        ffi::XFlush(display);
        Ok(())
    }
}

impl Windows for X11Desktop {}
impl WindowsRead for X11Desktop {
    fn window_capabilities(&mut self) -> Vec<String> {
        // The names are the ones of `WinGetCapability`, and the list is the
        // part of them that this desktop carries.
        //
        // WHY the list is its own and not the one of the lab: the server of
        // X11 has the state of a window, and the lab box does not. The list
        // of the lab is the one of a session with no windows.
        vec![
            "AlwaysOnTopGet".to_string(),
            "AlwaysOnTopSet".to_string(),
            "WindowEnabledGet".to_string(),
            "ControlEnabledGet".to_string(),
            "WindowList".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ]
    }
    fn window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        let facts = self.the_facts_of_the_windows()?;
        Ok(facts
            .iter()
            .find(|fact| fact.id as i64 == window.id)
            .map(|fact| fact.visible))
    }
    fn carries_the_gui(&mut self) -> bool {
        self.lab.carries_the_gui()
    }
    fn gui_combo_items(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_combo_items(number)
    }
    fn gui_combo_choice(&mut self, number: u64) -> Result<(i64, String), String> {
        self.lab.gui_combo_choice(number)
    }
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        self.lab.gui_control_items(number)
    }
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_control_choice(number)
    }
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        self.lab.gui_control_choices(number)
    }
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        client: bool,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        self.lab.gui_window_geometry(handle, client)
    }
    fn gui_margin(&mut self, handle: u64, x: Option<i64>, y: Option<i64>) -> Result<(), String> {
        self.lab.gui_margin(handle, x, y)
    }
    fn gui_combo_find(&mut self, number: u64, text: &str) -> Result<i64, String> {
        self.lab.gui_combo_find(number, text)
    }
    fn gui_status_text(&mut self) -> Result<String, String> {
        self.lab.gui_status_text()
    }
    fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_list_count(number)
    }
    fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
        self.lab.gui_list_column_count(number)
    }
    fn gui_list_insert_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<i64> {
        self.lab.gui_list_insert_col(number, col, options, title)
    }
    fn gui_list_modify_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<bool> {
        self.lab.gui_list_modify_col(number, col, options, title)
    }
    fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
        self.lab.gui_list_delete_col(number, col)
    }
    fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
        self.lab.gui_list_delete(number, row)
    }
    fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.lab.gui_list_text(number, row, col)
    }
    fn gui_list_content(&mut self, number: u64, selected: bool) -> Result<String, String> {
        self.lab.gui_list_content(number, selected)
    }
    fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
        self.lab.gui_list_next(number, start)
    }
    fn gui_tree_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_tree_count(number)
    }
    fn gui_tree_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.lab.gui_tree_text(number, item)
    }
    fn gui_tree_relation(&mut self, number: u64, item: i64, relation: &str) -> Result<i64, String> {
        self.lab.gui_tree_relation(number, item, relation)
    }
    fn gui_tree_selection(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_tree_selection(number)
    }
    fn gui_control_pos(&mut self, number: u64) -> Result<(i64, i64, i64, i64), String> {
        self.lab.gui_control_pos(number)
    }
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        self.lab.gui_caret()
    }
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        self.lab.gui_number_named(classnn)
    }
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_classnn(number)
    }
    fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_handle(number)
    }
    fn gui_focused(&mut self) -> Result<String, String> {
        self.lab.gui_focused()
    }
    fn gui_selection(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_selection(number)
    }
    fn gui_cursor(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_cursor(number)
    }
    fn gui_line_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_line_count(number)
    }
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        self.lab.v1_gui_windows()
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        self.lab.v1_gui_is_open(name)
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        self.lab.v1_gui_number_of(name)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_caption(window, number)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        self.lab.v1_gui_number_named(window, name)
    }
    fn v1_gui_handle(&mut self, window: &str, number: u64) -> Result<i64, String> {
        self.lab.v1_gui_handle(window, number)
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        self.lab.v1_gui_window_handle(window)
    }
    fn v1_gui_focused(&mut self, window: &str) -> Result<String, String> {
        self.lab.v1_gui_focused(window)
    }
    fn v1_gui_control_pos(
        &mut self,
        window: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        self.lab.v1_gui_control_pos(window, number)
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_classnn(window, number)
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_control_name(window, number)
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        self.lab.v1_gui_name_of_handle(handle)
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        self.lab.v1_gui_submit(window)
    }
    fn v1_lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        self.lab.v1_lv_count(number, mode)
    }
    fn v1_lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        self.lab.v1_lv_next(number, start, mode)
    }
    fn v1_lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.lab.v1_lv_text(number, row, col)
    }
    fn v1_lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_lv_firstvisible(number)
    }
    fn v1_tv_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_tv_count(number)
    }
    fn v1_tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.lab.v1_tv_text(number, item)
    }
    fn v1_tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        self.lab.v1_tv_get(number, item, attribute)
    }
    fn v1_tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        self.lab.v1_tv_child(number, parent)
    }
    fn v1_tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.lab.v1_tv_parent(number, item)
    }
    fn v1_tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        self.lab.v1_tv_next(number, item, mode)
    }
    fn v1_tv_selection(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_tv_selection(number)
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        self.lab.menu_handle(menu)
    }
    fn menu_count(&mut self, menu: u64) -> Result<i64, String> {
        self.lab.menu_count(menu)
    }
    fn menu_is_enabled(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        self.lab.menu_is_enabled(menu, name)
    }
    fn menu_is_checked(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        self.lab.menu_is_checked(menu, name)
    }
    fn the_origin_of_the_menu(
        &mut self,
        origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        self.lab.the_origin_of_the_menu(origin)
    }
    fn gui_font_handle(&mut self, handle: u64) -> Result<i64, String> {
        self.lab.gui_font_handle(handle)
    }
    fn gui_is_open(&mut self) -> bool {
        self.lab.gui_is_open()
    }
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        self.lab.gui_events()
    }
    fn active_window(
        &mut self,
        _include_text: bool,
    ) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(active) = ffi::active_window(display, root) else {
            return Ok(None);
        };
        let atoms = TheAtoms::of(display);
        Ok(Some(Self::the_window_of_the_listing(
            display, &atoms, active, active,
        )))
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(id) = ffi::active_window(display, root) else {
            return Ok(None);
        };
        Ok(ffi::fetch_name(display, id))
    }
    /// The texts of the controls of a window of another program: the tree
    /// of the accessibility of the session, which the tree of the box
    /// reads.
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        self.lab.window_text(id)
    }
    /// The controls of a window of another program: the tree of the
    /// accessibility of the session, which the tree of the box reads.
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        self.lab.window_controls(id, handles)
    }
    /// The text of a control of a window: the tree of the accessibility of
    /// the session, which the tree of the box reads.
    fn control_text(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlAnswer, String> {
        self.lab.control_text(control, title)
    }
    /// Whether a control of a window is visible: the states of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_visible(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        self.lab.control_visible(control, title)
    }
    /// Whether a control of a window is enabled: the states of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_enabled(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        self.lab.control_enabled(control, title)
    }
    /// The process of a window: the tree of the accessibility of the session
    /// knows the process of every application, and the tree of the box
    /// reads it.
    fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
        self.lab.window_pid(title)
    }
    /// The windows of the session, in the order the X server lists them.
    ///
    /// WHY the client list of the root window: the EWMH says that the window
    /// manager of the session publishes there the windows that it manages, and
    /// a client is a window of the top level -- the one that a script names.
    /// The children of the root are the answer when the manager publishes no
    /// list.
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        self.the_windows_of_the_session()
    }
    /// The windows of the X11 session are the ones of the box, and the flag
    /// of the hidden windows is refused there.
    fn windows_including_hidden(
        &mut self,
        hidden: bool,
    ) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        self.lab.windows_including_hidden(hidden)
    }

    /// The windows whose title matches, in the order the desktop lists them.
    ///
    /// The empty title matches every window: the listing asks about every
    /// window of the session, and not about the one that the script found
    /// last -- the runtime resolves that one before it asks the desktop.
    ///
    /// WHY the mode of the question: the mode is the way the title of a window
    /// is matched with the text that is wanted, and it is the setting of the
    /// script -- the runtime hands it with the question.
    fn matching_windows(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        let mut matched = Vec::new();
        for window in self.the_windows_of_the_session()? {
            if title.is_empty() || title_matches(&window.title, title, mode)? {
                matched.push(ahk::desktop::WindowRef {
                    id: window.id.to_string(),
                    class: window.class.clone(),
                });
            }
        }
        Ok(matched)
    }
    fn window_active(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(WindowAnswer::Unknown(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            ));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(id) = ffi::active_window(display, root) else {
            return Ok(WindowAnswer::Unknown(
                "the window manager publishes no _NET_ACTIVE_WINDOW; the active window is unknown"
                    .to_string(),
            ));
        };
        let Some(name) = ffi::fetch_name(display, id) else {
            return Ok(WindowAnswer::Unknown(format!(
                "the active X11 window {id} has no WM_NAME"
            )));
        };
        Ok(if title_matches(&name, title, mode)? {
            WindowAnswer::Active
        } else {
            WindowAnswer::NotActive
        })
    }
    fn window_exists(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(WindowAnswer::Unknown(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            ));
        }
        let display = self.connection()?;
        let (titles, active) = self.the_top_level_windows()?;
        let mut found = false;
        let mut is_active = false;
        for window in titles {
            let Some(name) = ffi::fetch_name(display, window) else {
                continue;
            };
            if title_matches(&name, title, mode)? {
                found = true;
                if window == active {
                    is_active = true;
                    break;
                }
            }
        }
        if !found {
            Ok(WindowAnswer::Absent)
        } else if is_active {
            Ok(WindowAnswer::Active)
        } else {
            Ok(WindowAnswer::NotActive)
        }
    }
    /// The style of a window, or its extended style.
    ///
    /// WHY the bits of Windows: the v2 writes and reads the bits of
    /// Windows, and the tree maps the attributes of the X11 over them.
    /// The table of the mapping is in the documentation of
    /// [`style_bits`].
    fn window_style(&mut self, title: &str, extended: bool) -> Result<i64, String> {
        let facts = self.the_facts_of_the_window(title)?;
        Ok(style_bits(&facts, extended))
    }
    /// The colour that the window lets through.
    ///
    /// WHY the empty text: the X11 does not have the colour key of a
    /// window of Windows -- the transparency of a window of the X11 is
    /// the alpha of the `_NET_WM_WINDOW_OPACITY`, and it reaches the
    /// whole window. The answer is the same one that the v2 gives for a
    /// window that is not "layered".
    fn window_trans_color(&mut self, title: &str) -> Result<String, String> {
        let facts = self.the_facts_of_the_window(title)?;
        Ok(trans_colour(&facts))
    }
    /// The style of a control of a window, or its extended style.
    ///
    /// WHY the control is looked for by the number or by the class: the
    /// X11 does not have the named control of a window -- a control is a
    /// window of its own, inside the window -- and the v2 takes the name
    /// of a control, its number or its class.
    fn control_style(&mut self, control: &str, title: &str, extended: bool) -> Result<i64, String> {
        let facts = self.the_facts_of_the_control(control, title)?;
        Ok(style_bits(&facts, extended))
    }
    /// The window of the script: the X11 does not have one.
    ///
    /// WHY the refusal: the window of the script is the hidden window
    /// that has the messages of the session, and the X11 does not have a
    /// window like that. The tree only makes one window for the
    /// clipboard of the session, and it is not the window of the
    /// script.
    fn script_window(&mut self) -> Result<i64, String> {
        let display = self.connection()?;
        let window = self.the_clipboard_window(display)?;
        Ok(window as i64)
    }
    fn always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        // The `_NET_WM_STATE_ABOVE` the walk already reads.
        let facts = self.the_facts_of_the_windows()?;
        Ok(facts
            .iter()
            .find(|fact| fact.id as i64 == window.id)
            .map(|fact| fact.above))
    }
    fn window_exe(&mut self, id: i64) -> String {
        // The `_NET_WM_PID` of the window, then the executable of that
        // process out of /proc: the name of the file, without the folder.
        let Ok(facts) = self.the_facts_of_the_windows() else {
            return String::new();
        };
        let Some(fact) = facts.iter().find(|fact| fact.id as i64 == id) else {
            return String::new();
        };
        if fact.pid <= 0 {
            return String::new();
        }
        std::fs::read_link(format!("/proc/{}/exe", fact.pid))
            .ok()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    }
    fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
        self.lab.window_focused_control(window_hwnd)
    }
    fn the_window_under_the_pointer(&mut self, mode: i64) -> Result<(i64, i64), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_ret: c_ulong = 0;
        let mut child_ret: c_ulong = 0;
        let mut rx: c_int = 0;
        let mut ry: c_int = 0;
        let mut wx: c_int = 0;
        let mut wy: c_int = 0;
        let mut mask: c_uint = 0;
        let ok = ffi::XQueryPointer(
            display,
            root,
            &mut root_ret,
            &mut child_ret,
            &mut rx,
            &mut ry,
            &mut wx,
            &mut wy,
            &mut mask,
        );
        if ok == 0 || child_ret == 0 {
            return Ok((0, 0));
        }
        let mut sub_ret: c_ulong = 0;
        if (mode & 2) != 0 {
            let mut r2: c_ulong = 0;
            let mut c2: c_ulong = 0;
            let _ = ffi::XQueryPointer(
                display,
                child_ret,
                &mut r2,
                &mut c2,
                &mut rx,
                &mut ry,
                &mut wx,
                &mut wy,
                &mut mask,
            );
            sub_ret = c2;
        }
        Ok((child_ret as i64, sub_ret as i64))
    }
    fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
        if id <= 0 {
            return None;
        }
        if let Ok(windows) = self.the_windows_of_the_session()
            && let Some(found) = windows.into_iter().find(|window| window.id == id) {
                return Some(found);
            }
        let display = self.connection().ok()?;
        let root = ffi::XDefaultRootWindow(display);
        let window = id as c_ulong;
        // Confirm the XID is a live window before inspecting its properties.
        ffi::window_attributes(display, window)?;
        let atoms = TheAtoms::of(display);
        let active = ffi::active_window(display, root).unwrap_or(0);
        Some(Self::the_window_of_the_listing(display, &atoms, window, active))
    }
    fn window_parent(&mut self, id: i64) -> Result<Option<i64>, String> {
        if id <= 0 {
            return Ok(None);
        }
        let display = self.connection()?;
        Ok(ffi::the_parent_of(display, id as c_ulong).map(|parent| parent as i64))
    }
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        let Some(number) = the_number_of_a_control(id) else {
            return Ok(None);
        };
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Ok(None);
        }
        let opacity = ffi::property_u32(
            display,
            the_window_id(number),
            atoms.net_wm_window_opacity,
        );
        Ok(opacity.map(opacity_to_alpha))
    }
    fn window_geometry(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.the_windows_of_the_session()?;
        let mut target = None;
        for window in &windows {
            if x11_window_matches(window, title, mode, &[])? {
                target = Some(window.id);
                break;
            }
        }
        let Some(id) = target else {
            return Ok(None);
        };
        let display = self.connection()?;
        let (x, y, width, height) = Self::the_geometry_of(display, id as c_ulong);
        Ok(Some(ahk::desktop::WindowGeometry {
            x,
            y,
            width,
            height,
        }))
    }
    fn window_min_max(&mut self, title: &str, mode: TitleMatch) -> Result<Option<i64>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.the_windows_of_the_session()?;
        let mut target = None;
        for window in &windows {
            if x11_window_matches(window, title, mode, &[])? {
                target = Some(window.id);
                break;
            }
        }
        let Some(id) = target else {
            return Ok(None);
        };
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let facts = self.the_facts_of_a_window(display, root, &atoms, id as c_ulong, root);
        Ok(Some(window_min_max_state(&facts)))
    }
    fn window_wait(
        &mut self,
        title: &str,
        mode: TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
        excludes: &[String],
    ) -> Result<Option<String>, String> {
        let start = std::time::Instant::now();
        let deadline = std::time::Duration::from_millis(timeout_ms);
        loop {
            let windows = self.the_windows_of_the_session()?;
            let mut first_match: Option<i64> = None;
            let mut active_match: Option<i64> = None;
            for window in &windows {
                if x11_window_matches(window, title, mode, excludes)? {
                    if first_match.is_none() {
                        first_match = Some(window.id);
                    }
                    if window.active && active_match.is_none() {
                        active_match = Some(window.id);
                    }
                }
            }
            match what {
                ahk::desktop::WaitFor::Present => {
                    if let Some(id) = first_match {
                        return Ok(Some(id.to_string()));
                    }
                }
                ahk::desktop::WaitFor::Active => {
                    if let Some(id) = active_match {
                        return Ok(Some(id.to_string()));
                    }
                }
                ahk::desktop::WaitFor::NotActive => {
                    if active_match.is_none() {
                        return Ok(Some(String::new()));
                    }
                }
                ahk::desktop::WaitFor::Close => {
                    if first_match.is_none() {
                        return Ok(Some(String::new()));
                    }
                }
            }
            if start.elapsed() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    fn control_hwnds_of(&mut self, window: i64) -> Result<Vec<i64>, String> {
        if window <= 0 {
            return Ok(Vec::new());
        }
        let display = self.connection()?;
        let mut found = Vec::new();
        let mut level = vec![window as c_ulong];
        for _ in 0..THE_DEPTH_OF_THE_TREE {
            let mut next = Vec::new();
            for parent in level {
                for child in ffi::query_tree(display, parent) {
                    found.push(the_number_of_a_window(child) as i64);
                    if found.len() >= THE_MANY_WINDOWS {
                        return Ok(found);
                    }
                    next.push(child);
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        Ok(found)
    }
    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let facts = self.the_facts_of_the_windows()?;
        let Some(target) = facts.iter().find(|f| f.id == control as u64) else {
            return Err(format!("no X11 control has the handle {control}"));
        };
        fn label(fact: &WindowFacts) -> &str {
            if !fact.class.is_empty() {
                fact.class.as_str()
            } else if !fact.instance.is_empty() {
                fact.instance.as_str()
            } else {
                "Window"
            }
        }
        let wanted_class = label(target);
        let mut ordinal = 0usize;
        for fact in &facts {
            if fact.parent == target.parent && label(fact).eq_ignore_ascii_case(wanted_class) {
                ordinal += 1;
                if fact.id == target.id {
                    break;
                }
            }
        }
        Ok(format!("{wanted_class}{}", ordinal.max(1)))
    }
    fn control_style_of_hwnd(&mut self, control: i64, extended: bool) -> Result<i64, String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let facts = self.the_facts_of_the_windows()?;
        if let Some(target) = facts.iter().find(|f| f.id == control as u64) {
            return Ok(style_bits(target, extended));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let window = control as c_ulong;
        if ffi::window_attributes(display, window).is_none() {
            return Err(format!("no X11 control has the handle {control}"));
        }
        let fact = self.the_facts_of_a_window(display, root, &atoms, window, 0);
        Ok(style_bits(&fact, extended))
    }
    fn control_get_items(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<Vec<String>>, String> {
        self.lab.control_get_items(control, title)
    }
    fn control_get_choice(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<String>, String> {
        self.lab.control_get_choice(control, title)
    }
    fn the_window_at(&mut self, x: i64, y: i64) -> Result<Option<i64>, String> {
        // The viewable window that contains the point; the walk goes from
        // the root down, so the last one that contains it is the topmost.
        let facts = self.the_facts_of_the_windows()?;
        let mut found = None;
        for fact in &facts {
            if fact.visible
                && x >= fact.x
                && x < fact.x + fact.width
                && y >= fact.y
                && y < fact.y + fact.height
            {
                found = Some(fact.id as i64);
            }
        }
        Ok(found)
    }
    fn window_set_transparent(&mut self, id: &str, alpha: i64) -> Result<(), String> {
        if id == "1" && self.lab.window_set_transparent(id, alpha).is_ok() {
            return Ok(());
        }
        let Some(number) = the_number_of_a_control(id) else {
            return Err("Target window not found.".to_string());
        };
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Err("the X server has no _NET_WM_WINDOW_OPACITY atom".to_string());
        }
        let target = the_window_id(number);
        if ffi::window_attributes(display, target).is_none() {
            return Err("Target window not found.".to_string());
        }
        if alpha < 0 {
            ffi::XDeleteProperty(display, target, atoms.net_wm_window_opacity);
        } else {
            let value = alpha_to_opacity(alpha);
            ffi::XChangeProperty(
                display,
                target,
                atoms.net_wm_window_opacity,
                XA_CARDINAL,
                32,
                0,
                (&value as *const c_ulong).cast::<c_uchar>(),
                1,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn window_control_pos(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() && control_hwnd > 0 {
            return self.lab.window_control_pos(window_hwnd, control_hwnd);
        }
        if control_hwnd == 0 {
            return Err("no X11 control handle was given".to_string());
        }
        let facts = self.the_facts_of_the_windows()?;
        if let (Some(ctrl), Some(win)) = (
            facts.iter().find(|f| f.id == control_hwnd),
            facts.iter().find(|f| f.id == window_hwnd),
        ) {
            return Ok((
                ctrl.x - win.x,
                ctrl.y - win.y,
                ctrl.width,
                ctrl.height,
            ));
        }
        let display = self.connection()?;
        let control = control_hwnd as c_ulong;
        if ffi::window_attributes(display, control).is_none() {
            return Err(format!("no X11 control has the handle {control_hwnd}"));
        }
        Ok(Self::the_geometry_of(display, control))
    }
    fn control_checked_hwnd(&mut self, control_hwnd: u64) -> Result<i64, String> {
        self.lab.control_checked_hwnd(control_hwnd)
    }
    fn control_choice_hwnd(&mut self, control_hwnd: u64) -> Result<(i64, String), String> {
        self.lab.control_choice_hwnd(control_hwnd)
    }
    fn control_find_string_hwnd(
        &mut self,
        control_hwnd: u64,
        needle: &str,
    ) -> Result<i64, String> {
        self.lab.control_find_string_hwnd(control_hwnd, needle)
    }
}
impl WindowsChange for X11Desktop {
    /// The windows of the X11 session are the ones of the box, whose class
    /// the tree does not name.
    fn set_the_class_of_the_windows(
        &mut self,
        main: Option<&str>,
        gui: Option<&str>,
    ) -> Result<(), String> {
        self.lab.set_the_class_of_the_windows(main, gui)
    }

    fn send_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<i64, String> {
        self.post_a_message(window, message, wparam, lparam)?;
        Ok(0)
    }
    fn post_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        // Translate standard Win32 window messages to native EWMH / ICCCM / X11 actions
        // before falling back to a raw X11 ClientMessage.
        if window > 1 && window != 0xFFFF {
            let xwin = the_window_id(window as u64);
            match message {
                0x0010 => {
                    // WM_CLOSE -> _NET_CLOSE_WINDOW
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let close = Self::the_atom(display, "_NET_CLOSE_WINDOW");
                    if close != 0 {
                        return Self::send_a_client_message(display, root, xwin, close, [0, 1, 0, 0, 0]);
                    }
                }
                0x0006 => {
                    // WM_ACTIVATE -> _NET_ACTIVE_WINDOW
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let active = Self::the_atom(display, "_NET_ACTIVE_WINDOW");
                    if active != 0 {
                        return Self::send_a_client_message(display, root, xwin, active, [1, 0, 0, 0, 0]);
                    }
                }
                0x0112 => {
                    // WM_SYSCOMMAND
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let atoms = TheAtoms::of(display);
                    match wparam & 0xFFF0 {
                        0xF020 => return Self::change_the_iconic_state(display, root, xwin, true),
                        0xF030 => {
                            Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_vert, true)?;
                            return Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_horz, true);
                        }
                        0xF120 => {
                            Self::change_the_iconic_state(display, root, xwin, false)?;
                            Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_vert, false)?;
                            return Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_horz, false);
                        }
                        0xF060 => {
                            let close = Self::the_atom(display, "_NET_CLOSE_WINDOW");
                            if close != 0 {
                                return Self::send_a_client_message(display, root, xwin, close, [0, 1, 0, 0, 0]);
                            }
                        }
                        _ => {}
                    }
                }
                0x0102 => {
                    // WM_CHAR
                    if let Some(ch) = char::from_u32(wparam as u32) {
                        let display = self.connection()?;
                        let root = ffi::XDefaultRootWindow(display);
                        let active = Self::the_atom(display, "_NET_ACTIVE_WINDOW");
                        if active != 0 {
                            let _ = Self::send_a_client_message(display, root, xwin, active, [1, 0, 0, 0, 0]);
                        }
                        ahk::desktop::Keyboard::type_text(self, &ch.to_string())?;
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        #[cfg(target_os = "linux")]
        if (message >= 0x0400 || message == 0x004A)
            && crate::wayland::bridge::ScriptMailbox::send_to(
                if window == 0xFFFF { None } else { Some(window as u32) },
                message,
                wparam,
                lparam,
            )
        {
            return Ok(());
        }
        self.the_client_message(window, message, wparam, lparam)?;
        Ok(())
    }
    fn watch_a_message(&mut self, _number: i64) -> Result<(), String> {
        // The events of the display are read by wait_for_event; there is
        // no per-number filter on the X server.
        Ok(())
    }
    /// The window of the script is drawn by the helper of the box, over a
    /// pipe, and the helper is a toolkit of the session: it speaks to the X
    /// server the way it speaks to the compositor, and the pipe does not know
    /// which. So the `Gui` of the v2 is the one of the box, and these are its
    /// one-liners -- not one line of Xlib is among them.
    fn gui_use(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_use(handle)
    }
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        self.lab.gui_open(title)
    }
    fn gui_add(&mut self, handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.lab.gui_add(handle, kind, text)
    }
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        name: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.lab
            .gui_add_with_options(handle, kind, name, text, style, place)
    }
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        self.lab.gui_combo_add(number, text)
    }
    fn gui_combo_select(
        &mut self,
        number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.lab.gui_combo_select(number, wanted, by_text)
    }
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        self.lab.gui_control_select(number, index)
    }
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        self.lab.gui_combo_delete(number, index)
    }
    fn gui_combo_dropdown(&mut self, number: u64, show: bool) -> Result<(), String> {
        self.lab.gui_combo_dropdown(number, show)
    }
    fn gui_list_add(&mut self, number: u64, cells: &[String]) -> Result<i64, String> {
        self.lab.gui_list_add(number, cells)
    }
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab.gui_list_add_with_options(number, options, cells)
    }
    fn gui_list_modify(&mut self, number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        self.lab.gui_list_modify(number, row, cells)
    }
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab
            .gui_list_modify_with_options(number, row, options, cells)
    }
    fn gui_tree_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.lab.gui_tree_add(number, text, parent, options)
    }
    fn gui_tree_modify(&mut self, number: u64, item: i64, options: &str) -> Result<i64, String> {
        self.lab.gui_tree_modify(number, item, options)
    }
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<i64, String> {
        self.lab.gui_tree_modify_text(number, item, options, text)
    }
    fn gui_tree_delete(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.lab.gui_tree_delete(number, item)
    }
    fn gui_second_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_second_value(number, setting)
    }
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        self.lab.gui_menu_bar(json)
    }
    fn gui_show(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_show(handle)
    }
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
        self.lab
            .gui_window_is_shown(handle, x, y, width, height, hide, mode, centered)
    }
    fn gui_font(&mut self, handle: u64, options: &str, name: &str) -> Result<(), String> {
        self.lab.gui_font(handle, options, name)
    }
    fn gui_control_font(
        &mut self,
        handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.lab.gui_control_font(handle, number, options, name)
    }
    fn gui_back_color(&mut self, handle: u64, color: &str) -> Result<(), String> {
        self.lab.gui_back_color(handle, color)
    }
    fn dbg_gui_snapshot(&mut self) -> Vec<ahk::desktop::DebugGuiWindowInfo> {
        self.lab.dbg_gui_snapshot()
    }
    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        self.lab.dbg_gui_set_visible(hwnd, show)
    }
    fn gui_destroy(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_destroy(handle)
    }
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_value(number, setting)
    }
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        self.lab.gui_flag(number, name, setting)
    }
    fn gui_control_state(&mut self, classnn: &str, what: &str, on: bool) -> Result<(), String> {
        self.lab.gui_control_state(classnn, what, on)
    }
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        self.lab.gui_visibility(classnn, on)
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.lab.gui_option(name, on)
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        self.lab.gui_hide()
    }
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        self.lab.gui_focus(number)
    }
    fn gui_size(&mut self, number: u64, width: i64, height: i64) -> Result<(), String> {
        self.lab.gui_size(number, width, height)
    }
    fn gui_title(&mut self, handle: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_title(handle, setting)
    }
    fn gui_place(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), String> {
        self.lab.gui_place(x, y, width, height)
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        self.lab.v1_gui_open(name, title)
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.lab.v1_gui_add(window, kind, variable, text, style)
    }
    fn v1_gui_place(
        &mut self,
        window: &str,
        number: u64,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(), String> {
        self.lab.v1_gui_place(window, number, place)
    }
    fn v1_gui_window_place(
        &mut self,
        window: &str,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        centered_x: bool,
        centered_y: bool,
    ) -> Result<(), String> {
        self.lab
            .v1_gui_window_place(window, x, y, width, height, centered_x, centered_y)
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        self.lab.v1_gui_value(window, number, setting)
    }
    fn v1_gui_flag(
        &mut self,
        window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        self.lab.v1_gui_flag(window, number, what, setting)
    }
    fn v1_gui_visible(&mut self, window: &str, number: u64, on: bool) -> Result<(), String> {
        self.lab.v1_gui_visible(window, number, on)
    }
    fn v1_gui_focus(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.lab.v1_gui_focus(window, number)
    }
    fn v1_gui_show(&mut self, window: &str, title: &str) -> Result<(), String> {
        self.lab.v1_gui_show(window, title)
    }
    fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
        self.lab.v1_gui_show_without_activating(window, title)
    }
    fn v1_gui_auto_size(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_auto_size(window)
    }
    fn v1_gui_hide(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_hide(window)
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_destroy(window)
    }
    fn v1_gui_title(&mut self, window: &str, setting: Option<&str>) -> Result<String, String> {
        self.lab.v1_gui_title(window, setting)
    }
    fn v1_gui_option(
        &mut self,
        window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_option(window, name, value, on)
    }
    fn v1_gui_style(
        &mut self,
        window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_style(window, extended, style, on)
    }
    fn v1_gui_owner(
        &mut self,
        window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_owner(window, owner, parent)
    }
    fn v1_gui_choose(
        &mut self,
        window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.lab.v1_gui_choose(window, number, value, by_text)
    }
    fn v1_gui_tab(&mut self, window: &str, tab: i64) -> Result<(), String> {
        self.lab.v1_gui_tab(window, tab)
    }
    fn v1_gui_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.lab.v1_gui_color(window, color)
    }
    fn v1_gui_control_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.lab.v1_gui_control_color(window, color)
    }
    fn v1_gui_margin(&mut self, window: &str, x: i64, y: i64) -> Result<(), String> {
        self.lab.v1_gui_margin(window, x, y)
    }
    fn v1_gui_font(&mut self, window: &str, options: &str, name: &str) -> Result<(), String> {
        self.lab.v1_gui_font(window, options, name)
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.lab.v1_gui_control_font(window, number)
    }
    fn v1_gui_menu_bar(
        &mut self,
        window: &str,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.lab.v1_gui_menu_bar(window, name, json, menu)
    }
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.lab.v1_gui_menu_bar_is_updated(name, json, menu)
    }
    fn v1_gui_use_window(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_use_window(window)
    }
    fn v1_lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        self.lab.v1_lv_add(number, options, cells)
    }
    fn v1_lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        self.lab.v1_lv_delete(number, row)
    }
    fn v1_lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        self.lab.v1_lv_modify(number, row, options, cells)
    }
    fn v1_lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        self.lab.v1_lv_modifycol(number, col, options, title)
    }
    fn v1_lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        self.lab.v1_lv_setimagelist(number, list, large)
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        self.lab.v1_sb_set_text(window, number, text, part, style)
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        self.lab.v1_sb_set_parts(window, number, widths)
    }
    fn v1_il_create(&mut self, initial: i32, grow: i32, large: bool) -> Result<i64, String> {
        self.lab.v1_il_create(initial, grow, large)
    }
    fn v1_il_add(&mut self, list: i64, source: &str, icon_number: i64) -> Result<i64, String> {
        self.lab.v1_il_add(list, source, icon_number)
    }
    fn v1_il_destroy(&mut self, list: i64) -> Result<bool, String> {
        self.lab.v1_il_destroy(list)
    }
    fn v1_tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.lab.v1_tv_add(number, text, parent, options)
    }
    fn v1_tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        self.lab.v1_tv_delete(number, item)
    }
    fn v1_tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        self.lab.v1_tv_modify(number, item, options, text)
    }
    fn menu_create(&mut self) -> Result<u64, String> {
        self.lab.menu_create()
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.lab.menu_add(menu, name, callback)
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.lab.menu_update(menu, name, callback)
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        self.lab.menu_delete(menu, name)
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_delete_the_menu(menu)
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_delete_all(menu)
    }
    fn menu_insert(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        above: &str,
    ) -> Result<(), String> {
        self.lab.menu_insert(menu, name, callback, above)
    }
    fn menu_set_submenu(
        &mut self,
        menu: u64,
        item: &str,
        submenu: u64,
    ) -> Result<(), String> {
        self.lab.menu_set_submenu(menu, item, submenu)
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        self.lab.menu_set_icon(menu, item, icon, number)
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        self.lab.the_menu_of_the_tray_of_the_script(menu)
    }
    fn menu_show_at(&mut self, menu: u64, x: i32, y: i32) -> Result<Option<String>, String> {
        self.lab.menu_show_at(menu, x, y)
    }
    fn menu_rename(&mut self, menu: u64, name: &str, new: &str) -> Result<(), String> {
        self.lab.menu_rename(menu, name, new)
    }
    fn menu_enable(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        self.lab.menu_enable(menu, name, on)
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        self.lab.menu_check(menu, name, on)
    }
    fn menu_set_default(&mut self, menu: u64, name: &str) -> Result<(), String> {
        self.lab.menu_set_default(menu, name)
    }
    fn menu_set_color(&mut self, menu: u64, color: &str, single: bool) -> Result<(), String> {
        self.lab.menu_set_color(menu, color, single)
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        self.lab.menu_show(menu)
    }
    fn menu_show_wait(&mut self, menu: u64, wait: bool) -> Result<Option<String>, String> {
        self.lab.menu_show_wait(menu, wait)
    }
    fn gui_set_cue(&mut self, handle: u64, control: &str, cue: &str) -> Result<(), String> {
        self.lab.gui_set_cue(handle, control, cue)
    }
    fn gui_on_message(
        &mut self,
        handle: u64,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        self.lab.gui_on_message(handle, message, callback, on)
    }
    fn gui_control_on_message(
        &mut self,
        control: &str,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        self.lab
            .gui_control_on_message(control, message, callback, on)
    }
    fn menu_attach(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_attach(menu)
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_release(menu)
    }
    fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_SHOWING_DESKTOP");
        Self::send_a_client_message(
            display,
            root,
            root,
            atom,
            [if undo { 0 } else { 1 }, 0, 0, 0, 0],
        )
    }
    /// Bring a window of the session to the front: the action of the
    /// window in the tree of the accessibility.
    fn activate_window(&mut self, window: &ahk::desktop::WindowInfo) -> Result<(), String> {
        self.lab.activate_window(window)
    }
    /// Write a text into a control of a window: the editable text of the
    /// tree of the accessibility of the session, which the tree of the box
    /// reads.
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_set_text(control, title, text)
    }
    /// Click a control of a window: the actions of the tree of the
    /// accessibility of the session, which the tree of the box reads.
    fn control_click(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_click(control, title)
    }
    /// Put the focus on a control of a window: the component of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_focus(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_focus(control, title)
    }
    /// Type a text into a control of a window.
    ///
    /// WHY two capabilities: the focus goes on the control through the tree
    /// of the accessibility of the box, and the keys go through the keyboard
    /// of this backend -- XTEST, which honours the focus of the X server.
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        match self.lab.control_focus(control, title)? {
            ahk::desktop::ControlEdit::Done => {}
            other => return Ok(other),
        }
        Keyboard::type_text(self, text)?;
        Ok(ahk::desktop::ControlEdit::Done)
    }
    /// Writes the style of a window, or its extended style.
    ///
    /// The `style` is the new ABSOLUTE style: the one that computes the
    /// `+`, the `-` and the `^` over the style that was there is the
    /// runtime.
    ///
    /// What the X11 expresses is applied -- the map of the window, the
    /// `ABOVE` state, the maximized state, the opacity -- and what the
    /// X11 does not express is refused with the reason.
    fn window_set_style(&mut self, title: &str, style: i64, extended: bool) -> Result<(), String> {
        let facts = self.the_facts_of_the_window(title)?;
        let actions = plan_style_change(&facts, style, extended)?;
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        self.apply_style_actions(display, root, the_window_id(facts.id), &actions)
    }
    /// Writes the colour that the window lets through.
    ///
    /// WHY the refusal: the X11 does not have the colour key of a window
    /// of Windows. What the X11 writes is the opacity of the window, and
    /// it is the `WS_EX_LAYERED` of the extended style.
    fn window_set_trans_color(&mut self, title: &str, color: &str) -> Result<(), String> {
        if self.lab.window_set_trans_color(title, color).is_ok() {
            return Ok(());
        }
        // The window is looked for first: a window that does not exist
        // has its own refusal, and not the one of the colour key.
        let _ = self.the_facts_of_the_window(title)?;
        let _ = color;
        Err(
            "the X11 server has no colour key for a window: the transparency of a window here \
             is the alpha of _NET_WM_WINDOW_OPACITY, and it reaches the whole window -- there \
             is no colour that is not drawn. The bit WS_EX_LAYERED of the extended style is \
             the one that the X11 answers, and it is the opacity that it writes."
                .to_string(),
        )
    }
    /// Writes the style of a control of a window, or its extended
    /// style.
    fn control_set_style(
        &mut self,
        control: &str,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        let facts = self.the_facts_of_the_control(control, title)?;
        let actions = plan_style_change(&facts, style, extended)?;
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        self.apply_style_actions(display, root, the_window_id(facts.id), &actions)
    }
    fn set_always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        // A `_NET_WM_STATE` client message to the root: add or remove the
        // `_NET_WM_STATE_ABOVE` state, the way the EWMH says.
        #[repr(C)]
        struct ClientMessage {
            type_: c_int,
            serial: c_ulong,
            send_event: c_int,
            display: *mut c_void,
            window: c_ulong,
            message_type: c_ulong,
            format: c_int,
            l: [c_long; 5],
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let state = Self::the_atom(display, "_NET_WM_STATE");
        let above = Self::the_atom(display, "_NET_WM_STATE_ABOVE");
        if state == 0 || above == 0 {
            return Err("the window manager publishes no _NET_WM_STATE".to_string());
        }
        let mut event = ClientMessage {
            type_: 33, // ClientMessage
            serial: 0,
            send_event: 1,
            display,
            window: window.id as c_ulong,
            message_type: state,
            format: 32,
            l: [if on { 1 } else { 0 }, above as c_long, 0, 1, 0],
        };
        // SubstructureNotify | SubstructureRedirect.
        let mask: c_long = (1 << 19) | (1 << 20);
        ffi::XSendEvent(display, root, 0, mask, (&mut event as *mut ClientMessage).cast());
        ffi::XFlush(display);
        Ok(())
    }
    fn control_set_style_of_hwnd(
        &mut self,
        control: i64,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let facts = self.the_facts_of_the_windows()?;
        let target = if let Some(found) = facts.iter().find(|f| f.id == control as u64) {
            found.clone()
        } else {
            let atoms = TheAtoms::of(display);
            let window = control as c_ulong;
            if ffi::window_attributes(display, window).is_none() {
                return Err(format!("no X11 control has the handle {control}"));
            }
            self.the_facts_of_a_window(display, root, &atoms, window, 0)
        };
        let actions = plan_style_change(&target, style, extended)?;
        self.apply_style_actions(display, root, the_window_id(target.id), &actions)
    }
    fn move_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_MOVERESIZE_WINDOW");
        // EWMH flags: source indication = 1 (normal application) in bits 12..15,
        // plus bits 8..11 for x, y, width, height.
        let mut flags: c_long = (1 << 12) | (1 << 8) | (1 << 9);
        if width > 0 {
            flags |= 1 << 10;
        }
        if height > 0 {
            flags |= 1 << 11;
        }
        Self::send_a_client_message(
            display,
            root,
            window.id as c_ulong,
            atom,
            [
                flags,
                x as c_long,
                y as c_long,
                width.max(0) as c_long,
                height.max(0) as c_long,
            ],
        )
    }
    fn set_window_alpha(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        alpha: i64,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Err("the X server has no _NET_WM_WINDOW_OPACITY atom".to_string());
        }
        let target = window.id as c_ulong;
        if alpha < 0 {
            ffi::XDeleteProperty(display, target, atoms.net_wm_window_opacity);
        } else {
            let value = alpha_to_opacity(alpha);
            ffi::XChangeProperty(
                display,
                target,
                atoms.net_wm_window_opacity,
                XA_CARDINAL,
                32,
                0,
                (&value as *const c_ulong).cast::<c_uchar>(),
                1,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn set_window_title(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        title: &str,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let target = window.id as c_ulong;
        let bytes = title.as_bytes();
        let net_wm_name = Self::the_atom(display, "_NET_WM_NAME");
        let utf8_string = Self::the_atom(display, "UTF8_STRING");
        if net_wm_name != 0 && utf8_string != 0 {
            ffi::XChangeProperty(
                display,
                target,
                net_wm_name,
                utf8_string,
                8,
                0,
                bytes.as_ptr(),
                bytes.len() as c_int,
            );
        }
        let wm_name = Self::the_atom(display, "WM_NAME");
        if wm_name != 0 {
            ffi::XChangeProperty(
                display,
                target,
                wm_name,
                XA_STRING,
                8,
                0,
                bytes.as_ptr(),
                bytes.len() as c_int,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    /// The region of a window: the shape that it lets through.
    ///
    /// The SHAPE extension of the X server carries it: a rectangle for the
    /// rectangle, and the rows of pixels that it holds for the rounded
    /// rectangle, the ellipse and the polygon.
    ///
    /// Measured on the box (pod158c, the X server of the session, Xwayland
    /// on the display `:0`): the extension is there and it is version 1.1,
    /// a rectangle given to it is read back at the same place by
    /// `XShapeQueryExtents`, and the rows of an ellipse of eighty by
    /// thirty pixels are read back as the twenty-five rectangles of that
    /// ellipse.
    ///
    /// WHY the shape is read back: a change that did not happen is never
    /// reported as a change that did, and the only witness of the region
    /// is the server itself.
    fn set_window_region(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        region: &ahk::desktop::WindowRegion,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let target = window.id as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err("the X server has no such window.".to_string());
        }
        // The extension has to be asked for on THIS display before any of
        // its calls: libXext keeps the major opcode of the extension per
        // display, and it is this query that fills it in.
        let mut event_base: c_int = 0;
        let mut error_base: c_int = 0;
        if ffi::XShapeQueryExtension(display, &mut event_base, &mut error_base) == 0 {
            return Err(
                "the X server of this display has no SHAPE extension: the region of a window \
                 cannot be given to it."
                    .to_string(),
            );
        }
        let (_, _, window_width, window_height) = Self::the_geometry_of(display, target);
        // The box that the shape is expected to have, in the coordinates of
        // the window.
        let mut expected = match region.kind {
            ahk::desktop::WindowRegionKind::None => None,
            _ => match the_box_of_a_region_in_the_window(region, window_width, window_height) {
                Some(box_of_the_region) => Some(box_of_the_region),
                None => {
                    return Err(
                        "the region of the window is outside of it: the X server has no shape \
                         for it."
                            .to_string(),
                    )
                }
            },
        };
        match region.kind {
            ahk::desktop::WindowRegionKind::None => {
                // The region of the window itself: the shape is taken away.
                // Measured on the box: a mask of no pixmap leaves the
                // window with no shape, and the extents are those of the
                // whole window again.
                ffi::XShapeCombineMask(display, target, SHAPE_BOUNDING, 0, 0, 0, SHAPE_SET);
            }
            ahk::desktop::WindowRegionKind::Rectangle => {
                let box_of = expected.unwrap_or(TheBox {
                    left: 0,
                    top: 0,
                    width: 0,
                    height: 0,
                });
                let mut rectangle = XRectangle {
                    x: box_of.left as c_short,
                    y: box_of.top as c_short,
                    width: box_of.width as c_ushort,
                    height: box_of.height as c_ushort,
                };
                ffi::XShapeCombineRectangles(
                    display,
                    target,
                    SHAPE_BOUNDING,
                    0,
                    0,
                    &mut rectangle,
                    1,
                    SHAPE_SET,
                    UNSORTED,
                );
            }
            _ => {
                let Some(shape) = the_shape_of_a_region(region, window_width, window_height) else {
                    return Err(
                        "the X server did not make the rows of the region of the window.".to_string(),
                    );
                };
                let mut rectangles = shape.rectangles;
                ffi::XShapeCombineRectangles(
                    display,
                    target,
                    SHAPE_BOUNDING,
                    0,
                    0,
                    rectangles.as_mut_ptr(),
                    rectangles.len() as c_int,
                    SHAPE_SET,
                    UNSORTED,
                );
                // The shape that the server will read back is the box of
                // the pixels that the rows hold.
                expected = Some(shape.held);
            }
        }
        ffi::XFlush(display);
        // The read-back: the shape that the server holds is the witness of
        // the change, and a change that did not happen is never reported
        // as a change that did.
        let Some(shape) = ffi::the_shape_of_the_server(display, target) else {
            return Err("the X server did not answer with the shape of the window.".to_string());
        };
        let Some(box_of) = expected else {
            // The region of the window itself: the shape was taken away.
            if shape.shaped {
                return Err(
                    "the X server did not take the region of the window away.".to_string(),
                );
            }
            return Ok(());
        };
        if !shape.shaped
            || shape.x != box_of.left
            || shape.y != box_of.top
            || shape.width != box_of.width
            || shape.height != box_of.height
        {
            return Err(format!(
                "the X server did not give the region to the window: it holds the shape {}",
                shape.answer()
            ));
        }
        Ok(())
    }
    /// Whether a window takes the input of the machine.
    ///
    /// The X11 has no such state of a window, and the refusal says why.
    ///
    /// Measured on the box (pod158c, the X server of the session): the
    /// record that the server keeps of a window (`XGetWindowAttributes`)
    /// has no field for an enabled or a disabled window, and the core
    /// protocol of the X server (`Xproto.h` of the box) has no request
    /// for one -- the requests that take the input away are the grabs
    /// (`XGrabPointer`, `XGrabKeyboard`), which are of the DISPLAY and
    /// belong to the client that made them, and the window that is
    /// unmapped, which is the hidden window of v2 and not a disabled one.
    fn set_window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if window.id == 1 && self.lab.gui_is_open() {
            return self.lab.gui_option("disabled", !on);
        }
        let display = self.connection()?;
        // ICCCM WM_HINTS (atom 35): 9 CARD32 words, word 0 = flags (InputHint = 1),
        // word 1 = input (1 = accepts input, 0 = disabled).
        const XA_WM_HINTS: c_ulong = 35;
        const INPUT_HINT: c_ulong = 1;
        let mut hints: [c_ulong; 9] = [0; 9];
        hints[0] = INPUT_HINT;
        hints[1] = if on { 1 } else { 0 };
        ffi::XChangeProperty(
            display,
            window.id as c_ulong,
            XA_WM_HINTS,
            XA_WM_HINTS,
            32,
            0, // PropModeReplace
            hints.as_ptr() as *const c_uchar,
            hints.len() as c_int,
        );
        ffi::XFlush(display);
        Ok(())
    }
    fn set_window_state(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        state: &str,
    ) -> Result<bool, String> {
        self.lab.set_window_state(window, state)
    }
    fn control_choose_index(
        &mut self,
        control: &str,
        title: &str,
        index: i64,
    ) -> Result<bool, String> {
        self.lab.control_choose_index(control, title, index)
    }
    fn control_command_hwnd(
        &mut self,
        control_hwnd: u64,
        sub_command: &str,
        value: &str,
    ) -> Result<(), String> {
        self.lab
            .control_command_hwnd(control_hwnd, sub_command, value)
    }
    fn control_move_hwnd(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
        x: Option<i64>,
        y: Option<i64>,
        w: Option<i64>,
        h: Option<i64>,
    ) -> Result<(), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() {
            return self
                .lab
                .control_move_hwnd(window_hwnd, control_hwnd, x, y, w, h);
        }
        if control_hwnd == 0 {
            return Err("no X11 control handle was given".to_string());
        }
        let display = self.connection()?;
        let target = control_hwnd as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err(format!("no X11 control has the handle {control_hwnd}"));
        }
        let mut flags: c_long = 1 << 12;
        if x.is_some() {
            flags |= 1 << 8;
        }
        if y.is_some() {
            flags |= 1 << 9;
        }
        if w.is_some() {
            flags |= 1 << 10;
        }
        if h.is_some() {
            flags |= 1 << 11;
        }
        if flags == (1 << 12) {
            return Ok(());
        }
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_MOVERESIZE_WINDOW");
        Self::send_a_client_message(
            display,
            root,
            target,
            atom,
            [
                flags,
                x.unwrap_or(0) as c_long,
                y.unwrap_or(0) as c_long,
                w.unwrap_or(0).max(0) as c_long,
                h.unwrap_or(0).max(0) as c_long,
            ],
        )
    }
    fn control_click_pos(
        &mut self,
        window_hwnd: u64,
        x: i64,
        y: i64,
        button: &str,
        count: u32,
    ) -> Result<(), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() {
            return self.lab.control_click_pos(window_hwnd, x, y, button, count);
        }
        if window_hwnd == 0 {
            return Err("no X11 window handle was given".to_string());
        }
        let display = self.connection()?;
        let target = window_hwnd as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err(format!("no X11 window has the handle {window_hwnd}"));
        }
        let (wx, wy) = if let Some(fact) = self
            .the_facts_of_the_windows()?
            .into_iter()
            .find(|f| f.id == window_hwnd)
        {
            (fact.x, fact.y)
        } else {
            let (gx, gy, _, _) = Self::the_geometry_of(display, target);
            (gx, gy)
        };
        Pointer::click(self, wx + x, wy + y, button, count.max(1)).map(|_| ())
    }
    fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
        self.lab.control_send_text_hwnd(control_hwnd, text)
    }
    fn control_post_key_hwnd(
        &mut self,
        control_hwnd: u64,
        vk: u16,
        down: bool,
        up: bool,
    ) -> Result<(), String> {
        self.lab
            .control_post_key_hwnd(control_hwnd, vk, down, up)
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        self.lab.launch_window_spy()
    }
    fn gui_flash(&mut self, handle: u64, blink: bool) -> Result<(), String> {
        if handle > 1 {
            let display = self.connection()?;
            let root = ffi::XDefaultRootWindow(display);
            let state = Self::the_atom(display, "_NET_WM_STATE");
            let demands = Self::the_atom(display, "_NET_WM_STATE_DEMANDS_ATTENTION");
            if state != 0 && demands != 0 {
                return Self::send_a_client_message(
                    display,
                    root,
                    handle as c_ulong,
                    state,
                    [if blink { 1 } else { 0 }, demands as c_long, 0, 1, 0],
                );
            }
        }
        self.lab.gui_flash(handle, blink)
    }
    fn window_menu_select(&mut self, window_hwnd: u64, items: &[String]) -> Result<(), String> {
        self.lab.window_menu_select(window_hwnd, items)
    }
}

// The remaining faces of a `Desktop`. An X11 desktop is a keyboard, a
// pointer, a screen and its windows; the process, file, clipboard and
// timer faces are the box's own, and the trait's defaults say honestly
// what this desktop cannot answer rather than pretending it can. `run` is
// the one method a `Desktop` must have, and it runs on the box itself —
// a script that says `Run` means the machine, not the X server.
impl Processes for X11Desktop {
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        self.lab.the_current_process_id()
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        self.lab.the_process_start_ticks(pid)
    }

    fn start_script_endpoint(&mut self, script_full_path: &str) -> Result<(), String> {
        self.lab.start_script_endpoint(script_full_path)
    }

    fn stop_script_endpoint(&mut self) {
        self.lab.stop_script_endpoint();
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ahk::desktop::ScriptPeer>, String> {
        self.lab.the_running_scripts()
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ahk::desktop::ScriptPeer>, String> {
        self.lab.the_script_peer(pid)
    }

    fn begin_script_request(
        &mut self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        self.lab.begin_script_request(pid, expected_ticks, frame, timeout_ms)
    }

    fn poll_script_request(&mut self, handle: u64) -> ahk::desktop::ScriptRequestState {
        self.lab.poll_script_request(handle)
    }

    fn cancel_script_request(&mut self, handle: u64) {
        self.lab.cancel_script_request(handle);
    }

    fn take_script_messages(&mut self) -> Vec<ahk::desktop::ScriptMessage> {
        self.lab.take_script_messages()
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        self.lab.reply_script_message(id, frame);
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        self.lab.take_script_exit_requests()
    }

    fn set_run_as(&mut self, user: &str, password: &str, domain: &str) -> Result<(), String> {
        self.lab.set_run_as(user, password, domain)
    }

    fn run(&mut self, command: &str, window: &str) -> Result<(i32, String, String), String> {
        self.lab.run(command, window)
    }

    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        self.lab.run_with_pid(command, window)
    }

    // The processes of the machine are the same ones whatever the display
    // server is: the reading is the `/proc` one of `crate::process`, and the
    // shape of the answers is the one of the binary, measured.

    fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::exist(which)
    }

    fn process_name(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::name(which)
    }

    fn process_path(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::path(which)
    }

    fn process_parent(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::parent(which)
    }

    fn process_close(&mut self, which: &str) -> Result<u32, String> {
        crate::process::close(which)
    }

    fn process_wait(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait(which, timeout)
    }

    fn process_wait_close(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait_close(which, timeout)
    }

    fn process_set_priority(
        &mut self,
        priority: &str,
        which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        crate::process::set_priority(priority, which)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box runs them.
    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        self.lab.env_get(name)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box runs them.
    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        self.lab.env_set(name, value)
    }

    /// The environment of the machine is the same one whatever the display
    /// server is.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        self.lab.env_all()
    }

    /// The table of the messages of the kernel is the same one whatever the
    /// display server is.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        self.lab.the_message_of_the_system(code)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box starts them.
    fn launch(&mut self, command: &str, working_dir: &str) -> Result<u32, String> {
        self.lab.launch(command, working_dir)
    }

    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<u32, String> {
        self.lab.launch_shown(command, working_dir, options)
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_and_wait_shown(command, working_dir, options)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box waits for them.
    fn run_and_wait(
        &mut self,
        command: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_and_wait(command, working_dir)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box stops them.
    fn kill_a_process(&mut self, pid: u32) -> Result<(), String> {
        self.lab.kill_a_process(pid)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box reads their state.
    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        self.lab.the_state_of_a_process(pid)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box keeps the handle of a process.
    fn open_process(&mut self, pid: u32) -> Result<Option<i64>, String> {
        self.lab.open_process(pid)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box reads the state through the handle.
    fn the_state_of_a_process_handle(
        &mut self,
        handle: i64,
    ) -> Result<ahk::desktop::ProcessState, String> {
        self.lab.the_state_of_a_process_handle(handle)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box releases the handle.
    fn close_process(&mut self, handle: i64) -> Result<(), String> {
        self.lab.close_process(handle)
    }

    /// The command line of a process is the same one whatever the display
    /// server is.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        self.lab.process_command_line(pid)
    }

    /// The working directory of a process is the same one whatever the
    /// display server is.
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        self.lab.process_working_dir(pid)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box runs them.
    fn run_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_with_stdin(program, arguments, standard_input, working_dir)
    }

    /// The processes of the machine are the same ones whatever the display
    /// server is: the tree of the box starts them.
    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        self.lab.launch_with_stdin(program, arguments, standard_input, working_dir)
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        self.lab.run_binary(image, arguments, hide, host_exe)
    }
}
impl Files for X11Desktop {
    fn recycle(&mut self, pattern: &str) -> Result<(), String> {
        crate::trash::recycle(pattern)
    }
    fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
        crate::trash::empty()
    }
    /// The resources of an executable file are the ones of Windows: the box
    /// refuses them with its reason, and it is not about X11 at all.
    fn resource_exists(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<bool, String> {
        self.lab.resource_exists(path, name, kind, language)
    }
    fn resource_read(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<ahk::desktop::TheResourceOfAFile, String> {
        self.lab.resource_read(path, name, kind, language)
    }
    fn resource_write(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: u16,
        data: Option<&[u8]>,
    ) -> Result<bool, String> {
        self.lab.resource_write(path, name, kind, language, data)
    }
    fn resource_discard(&mut self, path: &str) -> Result<bool, String> {
        self.lab.resource_discard(path)
    }
    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn canonical_path(&mut self, path: &str) -> Result<String, String> {
        self.lab.canonical_path(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        self.lab.short_path_of(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        self.lab.open_file(path, mode)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        self.lab.read_file_at(handle, pos, count)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn write_file_at(&mut self, handle: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
        self.lab.write_file_at(handle, pos, bytes)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        self.lab.file_size(handle)
    }

    fn set_file_length(&mut self, handle: i64, size: i64) -> Result<(), String> {
        self.lab.set_file_length(handle, size)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        self.lab.close_file(handle)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        self.lab.delete_file(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        self.lab.create_dir(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        self.lab.dir_delete(path, recurse)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        self.lab.set_working_directory(directory)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn working_directory(&mut self) -> Result<String, String> {
        self.lab.working_directory()
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn initial_working_directory(&mut self) -> Result<String, String> {
        self.lab.initial_working_directory()
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.lab.list_files(folder, pattern, mode)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        self.lab.read_file(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.lab.read_the_bytes_of_a_file(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn write_file(&mut self, path: &str, text: &str) -> Result<String, String> {
        self.lab.write_file(path, text)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn append_file(&mut self, path: &str, bytes: &[u8], mark: &[u8]) -> Result<String, String> {
        self.lab.append_file(path, bytes, mark)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.copy_file(from, to, overwrite)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.move_file(from, to, overwrite)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn copy_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.copy_dir(from, to, overwrite)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn move_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.move_dir(from, to, overwrite)
    }

    fn move_dir_of_the_v1(
        &mut self,
        from: &str,
        to: &str,
        overwrite_mode: u8,
    ) -> Result<String, String> {
        self.lab.move_dir_of_the_v1(from, to, overwrite_mode)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.lab.attributes_of_the_pattern(pattern, mode)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        self.lab.file_attributes(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        self.lab.the_size_of_a_file(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn set_file_attributes(&mut self, path: &str, attributes: &[String]) -> Result<String, String> {
        self.lab.set_file_attributes(path, attributes)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn file_times(&mut self, path: &str) -> Result<(i64, i64, i64), String> {
        self.lab.file_times(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn set_file_times(
        &mut self,
        path: &str,
        created: Option<i64>,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<String, String> {
        self.lab.set_file_times(path, created, modified, accessed)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn ini_read(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        self.lab.ini_read(path, section, key, default)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn ini_write(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<String, String> {
        self.lab.ini_write(path, section, key, value)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn ini_write_in(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
        encoding: &str,
        ending: &str,
    ) -> Result<String, String> {
        self.lab.ini_write_in(path, section, key, value, encoding, ending)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn ini_delete(&mut self, path: &str, section: &str, key: &str) -> Result<String, String> {
        self.lab.ini_delete(path, section, key)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn create_shortcut(
        &mut self,
        target: &str,
        shortcut: &str,
        working_directory: &str,
        arguments: &str,
        description: &str,
        icon: &str,
        shortcut_key: &str,
        icon_number: i64,
        run_state: i64,
    ) -> Result<(), String> {
        self.lab.create_shortcut(
            target,
            shortcut,
            working_directory,
            arguments,
            description,
            icon,
            shortcut_key,
            icon_number,
            run_state,
        )
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn full_path(&mut self, path: &str) -> Result<String, String> {
        self.lab.full_path(path)
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn create_temp_file(&mut self) -> Result<String, String> {
        self.lab.create_temp_file()
    }

    /// The files of the machine: the file system of the box, which is
    /// not about X11 at all.
    fn read_shortcut(
        &mut self,
        shortcut: &str,
    ) -> Result<(String, String, String, String, String, String, String), String> {
        self.lab.read_shortcut(shortcut)
    }

    /// The trash of the machine: the one of the user of the box, which is
    /// not about X11 at all.
    fn empty_the_trash(&mut self) -> Result<(), String> {
        self.lab.empty_the_trash()
    }

    fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
        self.lab.edit_with_the_default_editor(path)
    }

    /// The trash of the machine: the one of the user of the box, which is
    /// not about X11 at all.
    fn recycle_a_file(&mut self, path: &str) -> Result<(), String> {
        self.lab.recycle_a_file(path)
    }

    /// The program that opens a file of the machine: the one of the desktop
    /// of the session, which is not about X11 at all.
    fn open_with_the_default_program(&mut self, path: &str) -> Result<(), String> {
        self.lab.open_with_the_default_program(path)
    }
}
impl X11Desktop {
    /// The atom of a name of the X server.
    fn the_client_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        #[repr(C)]
        struct ClientMessage {
            type_: c_int,
            serial: c_ulong,
            send_event: c_int,
            display: *mut c_void,
            window: c_ulong,
            message_type: c_ulong,
            format: c_int,
            l: [c_long; 5],
        }
        let display = self.connection()?;
        let mut event = ClientMessage {
            type_: 33,
            serial: 0,
            send_event: 1,
            display,
            window: window as c_ulong,
            message_type: message as c_ulong,
            format: 32,
            l: [wparam as c_long, lparam as c_long, 0, 0, 0],
        };
        let mask: c_long = (1 << 19) | (1 << 20);
        ffi::XSendEvent(
            display,
            window as c_ulong,
            0,
            mask,
            (&mut event as *mut ClientMessage).cast(),
        );
        ffi::XFlush(display);
        Ok(())
    }

    fn atom_cache() -> &'static std::sync::Mutex<std::collections::HashMap<(usize, String), c_ulong>> {
        static CACHE: std::sync::OnceLock<
            std::sync::Mutex<std::collections::HashMap<(usize, String), c_ulong>>,
        > = std::sync::OnceLock::new();
        CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
    }

    fn invalidate_atoms(display: *mut c_void) {
        let key = display as usize;
        if let Ok(mut guard) = Self::atom_cache().lock() {
            guard.retain(|(d, _), _| *d != key);
        }
    }

    fn the_atom(display: *mut c_void, name: &str) -> c_ulong {
        let dkey = display as usize;
        if let Ok(guard) = Self::atom_cache().lock()
            && let Some(&atom) = guard.get(&(dkey, name.to_string()))
        {
            return atom;
        }
        let atom = if name.len() < 64 {
            let mut buf = [0u8; 64];
            buf[..name.len()].copy_from_slice(name.as_bytes());
            ffi::XInternAtom(display, buf.as_ptr().cast::<c_char>(), 0)
        } else {
            let mut bytes = name.as_bytes().to_vec();
            bytes.push(0);
            ffi::XInternAtom(display, bytes.as_ptr().cast::<c_char>(), 0)
        };
        if atom != 0
            && let Ok(mut guard) = Self::atom_cache().lock()
        {
            guard.insert((dkey, name.to_string()), atom);
        }
        atom
    }

    /// The window of the script that owns the clipboard of the session.
    ///
    /// WHY a window of its own: the owner of a selection is a WINDOW, and
    /// the root window of the screen is not one.
    fn the_clipboard_window(&mut self, display: *mut c_void) -> Result<c_ulong, String> {
        if self.clipboard_window != 0 {
            return Ok(self.clipboard_window);
        }
        let root = ffi::XDefaultRootWindow(display);
        let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0);
        if window == 0 {
            return Err("the X server did not give a window to the script".to_string());
        }
        // The window is shown: the X server accepts the ownership of a
        // selection only from a VIEWABLE window, and it refuses an
        // unmapped one with a `BadWindow` -- the clipboard would then have
        // no owner at all, and every read of it would answer nothing.
        ffi::XMapWindow(display, window);
        ffi::XFlush(display);
        self.clipboard_window = window;
        Ok(window)
    }

    /// Answer a request of the clipboard, with the text the script owns.
    ///
    /// WHY the answer is sent and not left to the server: the owner of a
    /// selection is the client itself, and the client is this tree.
    fn serve_the_selection(&mut self, display: *mut c_void, request: &XSelectionRequestEvent) {
        let Some(text) = self.clipboard_text.clone() else {
            return;
        };
        let utf8 = Self::the_atom(display, "UTF8_STRING");
        let targets = Self::the_atom(display, "TARGETS");
        let mut property = if request.property == 0 {
            request.target
        } else {
            request.property
        };
        if request.target == utf8 {
            let bytes = text.as_bytes();
            ffi::XChangeProperty(
                display,
                request.requestor,
                property,
                utf8,
                8,
                0,
                bytes.as_ptr().cast::<c_uchar>(),
                bytes.len() as c_int,
            );
        } else if request.target == targets {
            let mut list = [targets, utf8];
            ffi::XChangeProperty(
                display,
                request.requestor,
                property,
                4,
                32,
                0,
                list.as_mut_ptr().cast::<c_uchar>(),
                list.len() as c_int,
            );
        } else {
            // A target the script does not carry: the property is None,
            // and that is how an owner says "no".
            property = 0;
        }
        let notify = XSelectionEvent {
            kind: SELECTION_NOTIFY,
            serial: 0,
            send_event: 1,
            display,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property,
            time: request.time,
        };
        let mut raw = [0u64; EVENT_WORDS];
        unsafe {
            std::ptr::copy_nonoverlapping(
                (&notify as *const XSelectionEvent).cast::<u8>(),
                raw.as_mut_ptr().cast::<u8>(),
                std::mem::size_of::<XSelectionEvent>(),
            );
        }
        ffi::XSendEvent(
            display,
            request.requestor,
            0,
            0,
            raw.as_mut_ptr().cast::<c_void>(),
        );
        ffi::XFlush(display);
    }

    /// The text of a property of the window of the script.
    fn the_text_of_the_property(
        &self,
        display: *mut c_void,
        window: c_ulong,
        property: c_ulong,
    ) -> String {
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let got = ffi::XGetWindowProperty(
            display,
            window,
            property,
            0,
            1_048_575,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        if got != 0 || data.is_null() {
            return String::new();
        }
        let length = match actual_format {
            8 => items as usize,
            16 => items as usize * 2,
            32 => items as usize * 4,
            _ => 0,
        };
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        let text = String::from_utf8_lossy(bytes).into_owned();
        ffi::XFree(data.cast::<c_void>());
        text
    }

    /// The text of the clipboard of the session.
    fn read_the_clipboard(&mut self, display: *mut c_void) -> Result<String, String> {
        let window = self.the_clipboard_window(display)?;
        let clipboard = Self::the_atom(display, "CLIPBOARD");
        let utf8 = Self::the_atom(display, "UTF8_STRING");
        let property = Self::the_atom(display, "AHK_CLIPBOARD");
        // Nobody owns the clipboard: there is nothing to read, and that
        // is not a failure.
        if ffi::XGetSelectionOwner(display, clipboard) == 0 {
            return Ok(String::new());
        }
        ffi::XConvertSelection(display, clipboard, utf8, property, window, CURRENT_TIME);
        ffi::XFlush(display);
        // The owner answers with an EVENT, and the event arrives in the
        // queue of the connection: the wait is bounded, because a client
        // that never answers must not take the run with it.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        loop {
            while ffi::XPending(display) > 0 {
                let mut event = [0u64; EVENT_WORDS];
                ffi::XNextEvent(display, event.as_mut_ptr().cast::<c_void>());
                let kind = event[0] as c_int;
                if kind == SELECTION_REQUEST {
                    // Another client asks for the clipboard: the script
                    // owns it, and the script answers.
                    let request = unsafe { &*(event.as_ptr().cast::<XSelectionRequestEvent>()) };
                    self.serve_the_selection(display, request);
                    continue;
                }
                if kind == SELECTION_NOTIFY {
                    let notify = unsafe { &*(event.as_ptr().cast::<XSelectionEvent>()) };
                    if notify.property == 0 {
                        // The owner refused the request.
                        return Ok(String::new());
                    }
                    return Ok(self.the_text_of_the_property(display, window, notify.property));
                }
                // The event is another one: a key of a hotkey of the
                // script is one of them, and the queue of the hotkeys
                // takes it even while the clipboard is read.
                self.take_the_key_event(&event);
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("the owner of the clipboard did not answer in time".to_string())
    }
}
impl Clipboard for X11Desktop {
    /// The bytes of the memory of the process at an address.
    ///
    /// WHY the reason of the X11: the memory of the process is read
    /// through `/proc/self/mem`, and a FreeBSD has no `/proc` unless the
    /// procfs is mounted -- the reason of the box says that the machine
    /// has no `/proc` and not only that the read did not happen.
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        match self.lab.read_memory(address, size) {
            Ok(bytes) => Ok(bytes),
            Err(reason) => {
                if std::path::Path::new("/proc/self/mem").exists() {
                    return Err(reason);
                }
                Err(format!(
                    "the memory of the process is read through /proc/self/mem, and this machine \
                     has no /proc: {reason}"
                ))
            }
        }
    }
    /// The text of the clipboard of the session.
    ///
    /// WHY the protocol of the selections: the clipboard of an X11
    /// session is a SELECTION, and it is asked of the window that owns
    /// it. The tree of the box uses `wl-paste`, and that speaks
    /// Wayland.
    fn clipboard_read(&mut self) -> Result<String, String> {
        let display = self.connection()?;
        self.read_the_clipboard(display)
    }

    /// Put a text in the clipboard of the session.
    ///
    /// WHY the script owns it: the owner of a selection is a WINDOW, and
    /// the script needs a window of its own to be one. The text is
    /// answered when another client asks for it.
    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        let display = self.connection()?;
        let window = self.the_clipboard_window(display)?;
        let clipboard = Self::the_atom(display, "CLIPBOARD");
        self.clipboard_text = Some(text.to_string());
        let owned = ffi::XSetSelectionOwner(display, clipboard, window, CURRENT_TIME);
        ffi::XFlush(display);
        if owned == 0 {
            return Err("the X server did not accept the ownership of the clipboard".to_string());
        }
        Ok(format!("the clipboard of the session holds {text:?}"))
    }

    /// The whole clipboard of the session, in bytes.
    ///
    /// The clipboard of a Linux session carries text targets, and the
    /// "all formats" of the v2 is the bytes of that text: the tree of the
    /// box reads the clipboard the way the session holds it.
    fn clipboard_read_all(&mut self) -> Result<Vec<u8>, String> {
        self.lab.clipboard_read_all()
    }

    /// Put the bytes of every format back on the clipboard.
    fn clipboard_write_all(&mut self, data: &[u8]) -> Result<(), String> {
        self.lab.clipboard_write_all(data)
    }
}
impl Timers for X11Desktop {
    fn takes_over_timers(&mut self) -> bool {
        false
    }
}
impl Hotkeys for X11Desktop {
    /// The wait of an event of the keyboard.
    ///
    /// WHY the events are read here: the hotkeys that the X11 grabs are
    /// events of the display, and the events that are waiting are read
    /// before the wait begins.
    fn wait_for_event(&mut self, timeout: u64) -> Result<bool, String> {
        let display = self.connection()?;
        let start = std::time::Instant::now();
        loop {
            if ffi::XPending(display) > 0 {
                self.read_the_events(display);
                return Ok(true);
            }
            if !self.fired.is_empty() {
                return Ok(true);
            }
            if start.elapsed().as_millis() as u64 >= timeout {
                return Ok(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    /// The hotkeys of the script: the watcher of the keyboard of the
    /// machine answers for them, and the X11 takes the keys of them on a
    /// box that has no keyboard of its own to watch.
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.register_hotkey(name);
        }
        self.register_the_x11_hotkey(name)
    }
    fn register_hotkey_ex(&mut self, name: &str, _force_hook: bool) -> Result<String, String> {
        self.register_hotkey(name)
    }
    fn install_keybd_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = self.input_hook_installed();
        if install {
            if !kb {
                let _ = self.input_hook_install(true, mouse);
            }
        } else if mouse {
            let _ = self.input_hook_uninstall();
            let _ = self.input_hook_install(false, true);
        } else if kb {
            let _ = self.input_hook_uninstall();
        }
        Ok(())
    }
    fn install_mouse_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = self.input_hook_installed();
        if install {
            if !mouse {
                let _ = self.input_hook_install(kb, true);
            }
        } else if kb {
            let _ = self.input_hook_uninstall();
            let _ = self.input_hook_install(true, false);
        } else if mouse {
            let _ = self.input_hook_uninstall();
        }
        Ok(())
    }
    fn prior_key(&self) -> Option<String> {
        crate::hotkeys::prior_key()
    }
    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.unregister_hotkey(name);
        }
        self.unregister_the_x11_hotkey(name)
    }
    /// The hotkeys that are registered: the ones of the watcher of the
    /// keyboard of the machine, and the ones that the X11 took when the
    /// box has no keyboard to watch.
    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.hotkeys();
        }
        let mut names: Vec<String> = self
            .hotkeys
            .iter()
            .map(|hotkey| hotkey.name.clone())
            .collect();
        names.extend(self.hook_state.hook_hotkeys.list());
        names.extend(self.hook_state.hotstrings.list());
        Ok(names)
    }
    /// The hotkey that was pressed since the last question.
    ///
    /// WHY the queue of the X11 comes first: the hotkeys of a box that
    /// has no keyboard to watch are the events of the display, and the
    /// watcher of the keyboard of the machine has nothing to say about
    /// them.
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        if let Ok(display) = self.connection() {
            self.read_the_events(display);
        }
        if let Some(name) = self.fired.pop_front() {
            return Ok(Some(name));
        }
        if !self.the_box_watches_its_own_keyboard() {
            // The keyboard of the box cannot be watched, and the queue of
            // the X11 is the whole of the answer.
            return Ok(None);
        }
        self.lab.fired_hotkey()
    }
}
impl Native for X11Desktop {
    fn prepare_native_call(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        self.lab.prepare_native_call(call)
    }

    fn prepare_native_call_at(
        &mut self,
        address: u64,
        call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        self.lab.prepare_native_call_at(address, call)
    }

    /// The call of a library: the raven answers for the libraries of
    /// Windows, and the machine answers for the ones of the machine.
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab.call_native(call)
    }

    /// A call to an address of the machine: the trampoline of the crate
    /// calls the place itself.
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab.call_native_at(address, call)
    }

    /// Preload a library: the loader of the crate loads it.
    fn load_library(&mut self, name: &str) -> Result<(), String> {
        self.lab.load_library(name)
    }

    /// The box does not tell whether a library that is in the process
    /// carries a function; the `DynaCall` keeps the answer of the first
    /// call.
    fn the_function_of_a_library_is_found(
        &mut self,
        library: &str,
        function: &str,
    ) -> Result<bool, String> {
        self.lab
            .the_function_of_a_library_is_found(library, function)
    }

    fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
        self.lab.the_bytes_of_the_memory(address, length)
    }

    fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
        self.lab.the_memory_is_written(address, bytes)
    }

    /// `CallbackCreate`: the address of a trampoline of the pool of the
    /// runtime.
    fn create_callback(
        &mut self,
        func: &ahk::runtime::Value,
        param_count: usize,
    ) -> Result<u64, String> {
        self.lab.create_callback(func, param_count)
    }

    fn free_callback(&mut self, address: u64) {
        self.lab.free_callback(address);
    }

    /// The machine code of the AHK_H is not placed on this session: the
    /// box refuses it with its reason.
    fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        self.lab.the_code_is_placed(bytes)
    }
}
impl Com for X11Desktop {
    fn com_object_of_the_name(&mut self, name: &str) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_name(name)
    }
    fn com_object_of_the_class(
        &mut self,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_class(class, interface)
    }
    fn com_object_of_the_running(&mut self, class: &str) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_running(class)
    }
    fn com_object_of_the_dll(
        &mut self,
        module: u64,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_dll(module, class, interface)
    }
    fn com_object_is_queried(
        &mut self,
        object: &ahk::desktop::ComObject,
        interface: &str,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_is_queried(object, interface)
    }
    fn com_type_of_the_object(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: &str,
    ) -> Result<String, String> {
        self.lab.com_type_of_the_object(object, what)
    }
    fn com_member(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        self.lab.com_member(object, what, name, arguments)
    }
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_value_is_made(kind, value)
    }
    fn com_pointer_is_counted(&mut self, pointer: u64) -> Result<u64, String> {
        self.lab.com_pointer_is_counted(pointer)
    }
    fn com_pointer_is_released(&mut self, pointer: u64) -> Result<u64, String> {
        self.lab.com_pointer_is_released(pointer)
    }
    fn com_default_is_written(
        &mut self,
        object: &ahk::desktop::ComObject,
        value: ahk::desktop::ComValue,
    ) -> Result<(), String> {
        self.lab.com_default_is_written(object, value)
    }
    fn com_object_is_connected(
        &mut self,
        object: &ahk::desktop::ComObject,
        prefix: &str,
    ) -> Result<(), String> {
        self.lab.com_object_is_connected(object, prefix)
    }
    fn prepare_com_events_pump(&mut self, wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        self.lab.prepare_com_events_pump(wait_ms)
    }
    fn drain_com_events(&mut self) -> Vec<ahk::desktop::ComEvent> {
        self.lab.drain_com_events()
    }
    fn com_events_are_taken(&mut self, wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        self.lab.com_events_are_taken(wait_ms)
    }
    fn com_enum_items(
        &mut self,
        object: &ahk::desktop::ComObject,
    ) -> Result<Option<Vec<(ahk::desktop::ComAnswer, i64)>>, String> {
        self.lab.com_enum_items(object)
    }
    /// The call of a method of the object, by its place in the table: the
    /// table of an object of the bus is the list of the methods of its
    /// interface, and the tree of the box asks the bus for it.
    fn com_method_is_called(
        &mut self,
        object: &ahk::desktop::ComObject,
        index: usize,
        arguments: &mut [ahk::dll::NativeArg],
        returns: ahk::dll::NativeType,
        failure_is_an_error: bool,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab
            .com_method_is_called(object, index, arguments, returns, failure_is_an_error)
    }
}
impl Sound for X11Desktop {
    fn sound_control(
        &mut self,
        component: &str,
        control: &str,
        device: &str,
    ) -> Result<ahk::desktop::SoundControl, ahk::desktop::SoundFailure> {
        self.lab.sound_control(component, control, device)
    }
    fn sound_control_is_set(
        &mut self,
        component: &str,
        control: &str,
        value: f64,
        device: &str,
    ) -> Result<(), ahk::desktop::SoundFailure> {
        self.lab.sound_control_is_set(component, control, value, device)
    }
    fn sound_interface_of_the_device(&mut self, device: &str, interface: &str) -> Result<u64, String> {
        self.lab.sound_interface_of_the_device(device, interface)
    }
    /// The sound of the machine: `pactl` answers for the devices.
    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        self.lab.sound_play(path)
    }
    /// The tone of the machine: the speaker of the box, which is not about
    /// X11 at all.
    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        self.lab.sound_beep(frequency, duration_ms)
    }
    /// The sound of the machine: `pactl` answers for the devices.
    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        self.lab.sound_device_named(device)
    }
    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        self.lab.sound_device_names()
    }
    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        self.lab.sound_volume(device, component)
    }
    fn sound_set_volume(&mut self, device: &str, component: &str, volume: f64) -> Result<(), String> {
        self.lab.sound_set_volume(device, component, volume)
    }
    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        self.lab.sound_muted(device, component)
    }
    fn sound_set_muted(&mut self, device: &str, component: &str, muted: bool) -> Result<(), String> {
        self.lab.sound_set_muted(device, component, muted)
    }
}
/// The factory of the desktop of a worker on X11: the display opens
/// lazily, so the worker makes it on its own thread.
fn an_x11_desktop() -> Box<dyn ahk::desktop::Desktop> {
    Box::new(X11Desktop::new())
}

impl Machine for X11Desktop {
    fn shutdown(&mut self, flags: i64) -> Result<(), String> {
        self.lab.shutdown(flags)
    }

    fn create_worker_thread(
        &mut self,
        source: &str,
        dialect: &str,
        function: &str,
        args: Vec<ahk::desktop::ThreadValue>,
        globals: Vec<(String, ahk::desktop::ThreadValue)>,
        shared: Option<ahk::desktop::SharedGlobals>,
    ) -> Result<u64, String> {
        crate::workers::create(an_x11_desktop, source, dialect, function, args, globals, shared)
    }

    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: std::sync::Arc<ahk::h::threads::live::TheThread>,
        script: ahk::h::threads::live::TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        crate::threads::start(an_x11_desktop, thread, script, dialect)
    }

    fn worker_thread_state(&mut self, id: u64) -> Result<ahk::desktop::WorkerState, String> {
        crate::workers::state(id)
    }

    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        crate::workers::list()
    }

    fn drive_space(&mut self, path: &str) -> Result<Option<ahk::desktop::DriveSpace>, String> {
        crate::desktop::LabDesktop::new().drive_space(path)
    }
    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_label(path)
    }
    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_serial(path)
    }
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        crate::desktop::LabDesktop::new().drive_list()
    }
    fn drive_status_cd(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_status_cd(path)
    }
    fn drive_eject(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_eject(path)
    }
    fn drive_lock(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_lock(path)
    }
    fn drive_unlock(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_unlock(path)
    }
    fn drive_retract(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_retract(path)
    }
    fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_set_label(path, label)
    }
    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        // The debugger of the machine is the standard error of the process,
        // and the report of the runner is the standard output.
        eprintln!("{text}");
        Ok(())
    }
    fn drive(&mut self, path: &str) -> Result<Option<ahk::desktop::Drive>, String> {
        crate::drives::drive(path)
    }
    /// The kind of the drive of a path: the tree of the box reads the
    /// table of the mounted volumes, and it is not about X11 at all.
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_type(path)
    }
    /// The state of the drive of a path: the tree of the box reads the
    /// table of the mounted volumes, and it is not about X11 at all.
    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_status(path)
    }
    /// The icon of a file of the machine: the tree of the box reads the
    /// pictures it knows, and it is not about X11 at all.
    fn icon_of_a_file(&mut self, path: &str, number: i64) -> Result<(), String> {
        self.lab.icon_of_a_file(path, number)
    }
    /// The code of the last error of the machine: the tree of the box reads
    /// the `errno` of the thread, and it is not about X11 at all.
    fn last_error(&mut self) -> Result<i64, String> {
        self.lab.last_error()
    }
    /// The error of the machine is told: the tree of the box writes the
    /// `errno` of the thread, and it is not about X11 at all.
    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        self.lab.set_last_error(code)
    }
    /// The text that the machine says about the code of an error: the tree
    /// of the box knows it, and it is not about X11 at all.
    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        self.lab.the_text_of_an_error(code)
    }
    /// The items of a key of the registry: the tree of the box reads the
    /// store of the user, and it is not about X11 at all.
    fn registry_enumerate(
        &mut self,
        key: &str,
        mode: &str,
        quiet: bool,
    ) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
        self.lab.registry_enumerate(key, mode, quiet)
    }
    /// The number of the thread of the script: the tree of the box asks
    /// the kernel of the machine, and it is not about X11 at all.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        self.lab.the_current_thread_id()
    }
    /// The number of the thread that started the process: the tree of the
    /// box asks the kernel of the machine, and it is not about X11 at all.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        self.lab.the_main_thread_id()
    }
    /// The handle of the module of the executable that runs the script:
    /// the box refuses it with its reason, and it is not about X11 at all.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        self.lab.the_handle_of_the_module()
    }
    /// The cipher of the `CryptAES`: the box refuses it with its reason, and
    /// it is not about X11 at all.
    fn crypt_aes(
        &mut self,
        data: &mut Vec<u8>,
        password: &str,
        encrypt: bool,
        algorithm: u32,
    ) -> Result<Option<u32>, String> {
        self.lab.crypt_aes(data, password, encrypt, algorithm)
    }
    /// The module of the memory of the fork is a PE of Windows: the box
    /// refuses it with its reason, and it is not about X11 at all.
    fn memory_load_library(&mut self, _image: &[u8]) -> Result<i64, String> {
        self.lab.memory_load_library(_image)
    }
    /// The exports of a module of the memory are the exports of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_get_proc_address(
        &mut self,
        module: i64,
        name: &str,
        ordinal: Option<u16>,
    ) -> Result<i64, String> {
        self.lab.memory_get_proc_address(module, name, ordinal)
    }
    /// The release of a module of the memory is the release of a PE of
    /// Windows: the box refuses it with its reason, and it is not about X11
    /// at all.
    fn memory_free_library(&mut self, module: i64) -> Result<(), String> {
        self.lab.memory_free_library(module)
    }
    /// The resources of a module of the memory are the resources of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_find_resource(
        &mut self,
        module: i64,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<i64, String> {
        self.lab.memory_find_resource(module, name, kind, language)
    }
    /// The measure of a resource of a module of the memory is the measure of
    /// a resource of a PE of Windows: the box refuses it with its reason,
    /// and it is not about X11 at all.
    fn memory_size_of_resource(&mut self, module: i64, resource: i64) -> Result<u32, String> {
        self.lab.memory_size_of_resource(module, resource)
    }
    /// The reading of a resource of a module of the memory is the reading of
    /// a resource of a PE of Windows: the box refuses it with its reason,
    /// and it is not about X11 at all.
    fn memory_load_resource(&mut self, module: i64, resource: i64) -> Result<i64, String> {
        self.lab.memory_load_resource(module, resource)
    }
    /// The strings of a module of the memory are the strings of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_load_string(
        &mut self,
        module: i64,
        id: u32,
        language: Option<u16>,
    ) -> Result<String, String> {
        self.lab.memory_load_string(module, id, language)
    }
    /// The icon of the script in the tray: the tree of the box shows it,
    /// and it is not about X11 at all.
    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        self.lab.tray_of_the_script_is_shown()
    }
    fn tray_exit_was_asked(&mut self) -> bool {
        self.lab.tray_exit_was_asked()
    }
    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        self.lab.tray_of_the_script_is_removed()
    }
    fn main_window_set_icon(&mut self, name: &str, number: i64) -> Result<(), String> {
        self.lab.main_window_set_icon(name, number)
    }
    /// The name of the user of the machine.
    fn user_name(&mut self) -> Result<String, String> {
        self.lab.user_name()
    }
    /// The name of the machine.
    fn computer_name(&mut self) -> Result<String, String> {
        self.lab.computer_name()
    }
    /// The shell of the user.
    fn shell(&mut self) -> Result<String, String> {
        self.lab.shell()
    }
    /// The folders of the machine.
    fn folders(&mut self) -> Result<ahk::desktop::Folders, String> {
        self.lab.folders()
    }
    /// The version of the system of the machine.
    fn os_version(&mut self) -> Result<String, String> {
        self.lab.os_version()
    }
    /// The language of the machine.
    fn language(&mut self) -> Result<String, String> {
        self.lab.language()
    }
    /// The system UI language identifier of the machine.
    fn system_language_id(&mut self) -> Result<u16, String> {
        self.lab.system_language_id()
    }
    /// Whether the machine is an administrator one.
    fn is_admin(&mut self) -> Result<bool, String> {
        self.lab.is_admin()
    }
    /// The times the machine has been idle.
    fn idle_times(&mut self) -> Result<ahk::desktop::Idle, String> {
        self.lab.idle_times()
    }
    /// The path of the program that runs the script.
    fn executable(&mut self) -> Result<String, String> {
        self.lab.executable()
    }
    /// The icon of the script in the tray of the session.
    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        self.lab.tray_set_icon(name)
    }
    /// The directory of the programs of the user.
    fn program_files(&mut self) -> Result<String, String> {
        self.lab.program_files()
    }
    /// The directory of the Windows of the machine.
    fn windows_directory(&mut self) -> Result<String, String> {
        self.lab.windows_directory()
    }
    /// The registry of the machine: the store of the box.
    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        self.lab.registry_create_key(key)
    }
    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        self.lab.registry_delete_key(key)
    }
    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        self.lab.registry_delete(key, name)
    }
    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        self.lab.registry_write(key, name, kind, value)
    }
    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        self.lab.registry_value(key, name)
    }
}
impl Dialogs for X11Desktop {
    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        self.lab.msg_box(text, title, options)
    }
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.lab.msg_box_with_the_timeout(text, title, options, timeout)
    }
    /// A notification of the session: the box answers with
    /// `notify-send`, and the failure is the reason of the desktop.
    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        self.lab.notify(title, text)
    }
    /// The question of the user: `zenity` opens it on the display
    /// of the session.
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &ahk::desktop::InputOptions,
        default: &str,
    ) -> Result<ahk::desktop::InputAnswer, String> {
        self.lab.input_box(prompt, title, options, default)
    }
    /// The choice of a file.
    fn file_select(
        &mut self,
        options: &ahk::desktop::FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<ahk::desktop::FileAnswer, String> {
        self.lab.file_select(options, root, title, filter)
    }
    /// The choice of a folder.
    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        self.lab.dir_select(starting, options, prompt)
    }
}
impl Network for X11Desktop {
    fn send_mail(&mut self, message: &ahk::desktop::MailMessage) -> Result<(), String> {
        self.lab.send_mail(message)
    }
    /// The download is the machine's, and the machine is the box.
    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        self.lab.download(url, file)
    }

    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        crate::network::ip_addresses()
    }
}
impl Pictures for X11Desktop {
    /// The picture of a file: the `png` crate reads it, and it is
    /// not about X11 at all.
    fn load_picture(
        &mut self,
        filename: &str,
        options: &ahk::desktop::PictureOptions,
    ) -> Result<Option<u32>, String> {
        self.lab.load_picture(filename, options)
    }
    /// The look for a picture on the screen: the capture is the
    /// X11 one (`XGetImage`), and the matching is the one of the box.
    fn image_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        image: &ahk::desktop::Image,
        options: &ahk::desktop::ImageOptions,
    ) -> Result<ahk::desktop::ImageSearch, String> {
        let picture = match crate::pictures::the_picture_of(&self.lab, image) {
            Ok(picture) => picture,
            Err(answer) => return Ok(answer),
        };
        let picture = crate::pictures::resized(picture, options.width, options.height);
        let (left, top, width, height) = crate::pictures::the_region(x1, y1, x2, y2);
        if width == 0 || height == 0 {
            return Ok(ahk::desktop::ImageSearch::NotFound);
        }
        let pixels = self.image_rgb(left, top, width as i64, height as i64)?;
        let screen = crate::pictures::Picture {
            pixels,
            width,
            height,
        };
        Ok(
            match crate::pictures::search_in(&picture, &screen, options) {
                Some((x, y)) => ahk::desktop::ImageSearch::Found(x + left, y + top),
                None => ahk::desktop::ImageSearch::NotFound,
            },
        )
    }
}
/// Compute screen DPI from Xlib pixel width and physical millimeter width,
/// defaulting to 96 DPI when physical dimensions are unavailable or implausible.
fn dpi_from_screen_dimensions(width_px: i32, width_mm: i32) -> i64 {
    if width_px <= 0 || width_mm <= 0 {
        return 96;
    }
    let raw = (width_px as f64 * 25.4 / width_mm as f64).round() as i64;
    if (48..=384).contains(&raw) {
        raw
    } else {
        96
    }
}

impl Desktop for X11Desktop {}
#[cfg(test)]
mod tests {
    use super::*;

    /// The codes of the core errors of the X protocol are fixed by the
    /// X11 headers, and the tree must name every one of them: the name
    /// is what a script reads, and "code 8" says nothing.
    #[test]
    fn the_core_errors_of_the_x_protocol_are_named() {
        assert_eq!(the_name_of_the_x_error(8), Some("BadMatch"));
        assert_eq!(the_name_of_the_x_error(3), Some("BadWindow"));
        assert_eq!(the_name_of_the_x_error(1), Some("BadRequest"));
        assert_eq!(the_name_of_the_x_error(17), Some("BadImplementation"));
        // A code the protocol does not carry has no name, and the reason
        // says the number instead of inventing one.
        assert_eq!(the_name_of_the_x_error(200), None);
    }

    /// The names of AutoHotkey map to the X11 spelling that
    /// `XStringToKeysym` accepts, and the single-character names keep their
    /// case.
    ///
    /// Measured on the binary of the v2.0.33: `GetKeyState("F13")` and
    /// `GetKeyState("F24")` are names that it accepts, and `F25` is one
    /// that it refuses.
    #[test]
    fn key_names_map_to_x11_keysyms() {
        let cases = [
            ("Enter", "Return"),
            ("Escape", "Escape"),
            ("Tab", "Tab"),
            ("Backspace", "BackSpace"),
            ("Space", "space"),
            ("Up", "Up"),
            ("Down", "Down"),
            ("Left", "Left"),
            ("Right", "Right"),
            ("Home", "Home"),
            ("End", "End"),
            ("PgUp", "Prior"),
            ("PgDn", "Next"),
            ("Delete", "Delete"),
            ("Insert", "Insert"),
            ("CapsLock", "Caps_Lock"),
            ("NumLock", "Num_Lock"),
            ("ScrollLock", "Scroll_Lock"),
            ("PrintScreen", "Print"),
            ("Pause", "Pause"),
            ("Numpad5", "KP_5"),
            ("NumpadAdd", "KP_Add"),
            ("NumpadEnter", "KP_Enter"),
            ("F1", "F1"),
            ("F12", "F12"),
            ("F13", "F13"),
            ("F24", "F24"),
            ("a", "a"),
            ("A", "A"),
            ("Z", "Z"),
            ("0", "0"),
            ("9", "9"),
            (">", "greater"),
            ("?", "question"),
        ];
        assert!(cases.len() >= 12);
        for (name, expected) in cases {
            assert_eq!(keysym_of(name), Some(expected), "{name}");
        }
        assert_eq!(keysym_of("NoSuchKey"), None);
    }

    /// Every key that the runtime names has a keysym of X11.
    ///
    /// WHY: the tree knows the keys of AutoHotkey and XTEST wants a
    /// keycode for each of them; a key without a keysym is a key that this
    /// backend cannot press. Measured on the box before the change:
    /// `Send "{F13 down}"` was refused with "unknown X11 key name".
    #[test]
    fn every_key_of_the_runtime_has_a_keysym() {
        for (name, code) in ahk::keys::EVDEV {
            // The codes of the mouse buttons are not keys of a keyboard.
            if name.starts_with("BTN_") {
                continue;
            }
            assert!(keysym_of_the_code(*code).is_some(), "{name}");
        }
        for (alias, _) in ahk::keys::KEY_ALIASES {
            // The wheel is not a key of the keyboard, and the buttons of the
            // pointer are not keys either.
            if alias.starts_with("lbutton")
                || alias.starts_with("rbutton")
                || alias.starts_with("mbutton")
                || alias.starts_with("xbutton")
            {
                continue;
            }
            assert!(keysym_of(alias).is_some(), "{alias}");
        }
    }

    /// Capitals and shifted punctuation need Shift; plain ones do not.
    #[test]
    fn shifted_characters_are_detected() {
        for character in ['A', 'Z', '>', '<', '?', '!', '"', ':', '_', '~', '{', '|'] {
            assert!(is_shifted_character(character), "{character}");
        }
        for character in ['a', 'z', '0', '9', ' ', '-', '.', '/', '\n', '\t'] {
            assert!(!is_shifted_character(character), "{character}");
        }
        assert_eq!(character_stroke('>'), Some(("greater", true)));
        assert_eq!(character_stroke('A'), Some(("A", true)));
        assert_eq!(character_stroke('a'), Some(("a", false)));
        assert_eq!(character_stroke('ç'), None);
    }

    /// The four modifiers the runtime hands over have left/right keysyms.
    #[test]
    fn modifiers_have_keysyms() {
        assert_eq!(modifier_keysym("ctrl"), Some("Control_L"));
        assert_eq!(modifier_keysym("RCtrl"), Some("Control_R"));
        assert_eq!(modifier_keysym("shift"), Some("Shift_L"));
        assert_eq!(modifier_keysym("alt"), Some("Alt_L"));
        assert_eq!(modifier_keysym("super"), Some("Super_L"));
        assert_eq!(modifier_keysym("nope"), None);
    }

    /// Every symbol name is a NUL-terminated C string and none is repeated.
    /// Pure data: this never calls `dlopen`.
    #[test]
    fn symbol_table_is_well_formed() {
        assert_eq!(ffi::SYMBOLS.len(), ffi::SYMBOL_COUNT);
        assert_eq!(ffi::LIBRARIES.len(), ffi::SYMBOL_COUNT);
        for name in ffi::SYMBOLS {
            assert_eq!(name.last(), Some(&0), "a symbol name must end in NUL");
            assert!(!name[..name.len() - 1].contains(&0), "no interior NUL");
        }
        for (i, name) in ffi::SYMBOLS.iter().enumerate() {
            for (j, other) in ffi::SYMBOLS.iter().enumerate().skip(i + 1) {
                assert_ne!(name, other, "duplicate symbol at {i} and {j}");
            }
        }
        // The two macros are NOT symbols and must not appear in the table.
        for forbidden in [b"XDestroyImage\0".as_slice(), b"XGetPixel\0".as_slice()] {
            assert!(!ffi::SYMBOLS.contains(&forbidden));
        }
        // Only the three `XTestFake*` calls are of libXtst; the calls of
        // the extensions are of their own library, and every other one is
        // of libX11. The table says which is which.
        let of_xtst: Vec<&[u8]> = ffi::SYMBOLS
            .iter()
            .zip(ffi::LIBRARIES.iter())
            .filter(|(_, library)| **library == ffi::Lib::Xtst)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(of_xtst.len(), 3);
        for name in of_xtst {
            assert!(
                name.starts_with(b"XTestFake"),
                "only the XTest calls are of libXtst: {name:?}"
            );
        }
        // The calls of the SHAPE extension are of libXext, and they are the
        // only ones: the library is the one that carries the region of a
        // window, and it is optional.
        let of_xext: Vec<&[u8]> = ffi::SYMBOLS
            .iter()
            .zip(ffi::LIBRARIES.iter())
            .filter(|(_, library)| **library == ffi::Lib::Xext)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(of_xext.len(), 4);
        for name in of_xext {
            assert!(
                name.starts_with(b"XShape"),
                "only the SHAPE calls are of libXext: {name:?}"
            );
        }
    }

    /// The calls that the hotkeys and the monitors need are in the table,
    /// and the ones of the RandR extension are of their own library.
    ///
    /// WHY: the table is the whole of the FFI, and a call that is not in
    /// it is a call that the backend cannot make.
    #[test]
    fn the_symbols_of_the_hotkeys_and_of_the_monitors_are_in_the_table() {
        for name in [
            b"XGrabKey\0".as_slice(),
            b"XUngrabKey\0".as_slice(),
            b"XSelectInput\0".as_slice(),
            b"XGetAtomName\0".as_slice(),
            b"XRRGetScreenResourcesCurrent\0".as_slice(),
            b"XRRGetScreenResources\0".as_slice(),
            b"XRRGetMonitorInfo\0".as_slice(),
            b"XRRFreeMonitorInfo\0".as_slice(),
            b"XRRFreeScreenResources\0".as_slice(),
            b"XRRGetOutputPrimary\0".as_slice(),
            b"XRRGetMonitors\0".as_slice(),
            b"XRRFreeMonitors\0".as_slice(),
            b"XDefaultScreen\0".as_slice(),
            b"XDisplayWidth\0".as_slice(),
            b"XDisplayWidthMM\0".as_slice(),
            b"XGetKeyboardControl\0".as_slice(),
        ] {
            assert!(ffi::SYMBOLS.contains(&name), "the symbol is in the table: {name:?}");
        }
        assert_eq!(dpi_from_screen_dimensions(1920, 508), 96);
        assert_eq!(dpi_from_screen_dimensions(3840, 508), 192);
        assert_eq!(dpi_from_screen_dimensions(1920, 0), 96);
        assert_eq!(dpi_from_screen_dimensions(0, 508), 96);
        // The calls of the RandR extension are the only ones of
        // libXrandr, and the library is optional: a machine without it
        // loses the monitors and nothing else.
        let of_randr: Vec<&[u8]> = ffi::SYMBOLS
            .iter()
            .zip(ffi::LIBRARIES.iter())
            .filter(|(_, library)| **library == ffi::Lib::RandR)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(of_randr.len(), 8);
        for name in of_randr {
            assert!(
                name.starts_with(b"XRR"),
                "only the RandR calls are of libXrandr: {name:?}"
            );
        }
    }

    /// Every modifier of the runtime has its bits in the X11.
    ///
    /// WHY: the grab of a hotkey is one key with one set of modifiers, and
    /// the bits of the grab are the ones of the header of the X11.
    #[test]
    fn the_mask_of_every_modifier_of_the_runtime_is_the_mask_of_the_x11() {
        assert_eq!(the_mask_of_the_modifier("ctrl"), 0x0004);
        assert_eq!(the_mask_of_the_modifier("alt"), 0x0008);
        assert_eq!(the_mask_of_the_modifier("shift"), 0x0001);
        assert_eq!(the_mask_of_the_modifier("win"), 0x0040);
        // The right-hand variants ask for a bit that the keyboard has to
        // be set with: `Mod3` and `Mod5` are the pair that this tree uses.
        assert_eq!(the_mask_of_the_modifier("rctrl"), 0x0004 | 0x0020);
        assert_eq!(the_mask_of_the_modifier("ralt"), 0x0008 | 0x0080);
        assert_eq!(the_mask_of_the_modifier("rshift"), 0x0001 | 0x0020);
        assert_eq!(the_mask_of_the_modifier("rwin"), 0x0040 | 0x0080);
        // A modifier that the runtime does not name has no bit.
        assert_eq!(the_mask_of_the_modifier("hyper"), 0);
    }

    /// The key of a hotkey and the bits of its modifiers come from the
    /// spelling that the script wrote.
    #[test]
    fn the_key_and_the_mask_of_a_hotkey_are_read_from_its_name() {
        let spec = ahk::hotkeys::parse("^!a", true).expect("the hotkey");
        assert_eq!(spec.code, 30);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0008);
        let spec = ahk::hotkeys::parse("^+a", true).expect("the hotkey");
        assert_eq!(spec.code, 30);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0001);
        let spec = ahk::hotkeys::parse("#a", true).expect("the hotkey");
        assert_eq!(spec.code, 30);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0040);
        // A hotkey without modifiers is the key alone.
        let spec = ahk::hotkeys::parse("a", true).expect("the hotkey");
        assert_eq!(spec.code, 30);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0);
        // The right-hand variants of the runtime are the ones with an `r`,
        // and the spelling of them puts the `>` after the mark.
        let spec = ahk::hotkeys::parse("^>a", true).expect("the hotkey");
        assert_eq!(spec.modifiers, vec!["rctrl".to_string()]);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0020);
        let spec = ahk::hotkeys::parse("<^a", true).expect("the hotkey");
        assert_eq!(spec.modifiers, vec!["ctrl".to_string()]);
        assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004);
    }

    /// The reason of a hotkey that the X11 cannot carry names the cause.
    ///
    /// WHY: a grab of the X11 is one key with its modifiers, and a script
    /// that is told why knows what to change.
    #[test]
    fn the_reason_of_a_hotkey_that_the_x11_cannot_carry_names_the_cause() {
        // A hotstring is a text that fires when it is typed, and the X11
        // grabs keys.
        assert_eq!(
            ahk::hotkeys::hotstring_text(":btw:").as_deref(),
            Some("btw"),
            "the text of the hotstring"
        );
        // A wildcard fires for any combination of the modifiers.
        let spec = ahk::hotkeys::parse("*a", true).expect("the hotkey");
        let reason = the_reason_the_x11_cannot_carry("*a", &spec).expect("the reason");
        assert!(reason.contains("wildcard"), "{reason}");
        // A combination is two keys at once.
        let spec = ahk::hotkeys::parse("a & b", true).expect("the hotkey");
        let reason = the_reason_the_x11_cannot_carry("a & b", &spec).expect("the reason");
        assert!(reason.contains("combination of two keys"), "{reason}");
        // A modifier that is held on its own has no key of its own.
        let spec = ahk::hotkeys::parse("&", true).expect("the hotkey");
        let reason = the_reason_the_x11_cannot_carry("&", &spec).expect("the reason");
        assert!(reason.contains("no key to grab"), "{reason}");
        // A hotkey that the X11 carries has no reason.
        let spec = ahk::hotkeys::parse("^a", true).expect("the hotkey");
        assert!(the_reason_the_x11_cannot_carry("^a", &spec).is_none());
    }

    /// The state of an event carries the lock of the caps and the buttons
    /// of the pointer, and a grab of the keyboard does not care of them.
    #[test]
    fn the_state_of_an_event_leaves_the_lock_and_the_buttons_out() {
        assert_eq!(the_state_of_the_event(0x0004), 0x0004);
        assert_eq!(the_state_of_the_event(0x0004 | 0x0002), 0x0004);
        assert_eq!(the_state_of_the_event(0x0004 | 0x0100), 0x0004);
        assert_eq!(the_state_of_the_event(0x0004 | 0x0001), 0x0004 | 0x0001);
    }

    /// The scale of a monitor of the server is the density of the screen.
    #[test]
    fn the_scale_of_a_monitor_is_the_density_of_the_screen() {
        let monitor = XrrMonitorInfo {
            name: 0,
            primary: 1,
            automatic: 0,
            noutput: 1,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            mwidth: 508,
            mheight: 285,
        };
        assert_eq!(the_scale_of_the_monitor(&monitor), 96);
        // A server that does not know the size of the monitor answers the
        // ordinary one.
        let unknown = XrrMonitorInfo {
            mwidth: 0,
            ..monitor
        };
        assert_eq!(the_scale_of_the_monitor(&unknown), 96);
    }

    /// The table of the mapping: each bit of Windows is read of the
    /// attribute of the X11 that the table says, and a window with none of
    /// them answers zero.
    #[test]
    fn the_style_bits_are_the_ones_of_windows() {
        use ahk::window_style::{
            WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_MAXIMIZE, WS_MINIMIZE, WS_POPUP, WS_VISIBLE,
        };
        // The numbers are the ones of Windows, and not the ones of the X11.
        assert_eq!(WS_VISIBLE, 0x1000_0000);
        assert_eq!(WS_CHILD, 0x4000_0000);
        assert_eq!(WS_POPUP, 0x8000_0000);
        assert_eq!(WS_MINIMIZE, 0x2000_0000);
        assert_eq!(WS_MAXIMIZE, 0x0100_0000);
        assert_eq!(WS_EX_TOPMOST, 0x0000_0008);
        assert_eq!(WS_EX_LAYERED, 0x0008_0000);
        // A window with none of the bits answers zero: the extended style
        // of a window of the top of the screen is zero, and the normal
        // style of it has always the `WS_POPUP` -- a window of the X11
        // that stands on its own is a popup, and one that is inside of
        // another window is a child.
        let empty = WindowFacts::default();
        assert_eq!(style_bits(&empty, true), 0);
        assert_eq!(style_bits(&empty, false), i64::from(WS_POPUP));
        // A window of the top of the screen is visible and is a popup.
        let window = WindowFacts {
            visible: true,
            ..WindowFacts::default()
        };
        assert_eq!(style_bits(&window, false), i64::from(WS_VISIBLE | WS_POPUP));
        // A window inside another one is a child, and not a popup.
        let child = WindowFacts {
            visible: true,
            has_parent: true,
            ..WindowFacts::default()
        };
        assert_eq!(style_bits(&child, false), i64::from(WS_VISIBLE | WS_CHILD));
        // A window override-redirect is a popup even inside another one.
        let menu = WindowFacts {
            has_parent: true,
            override_redirect: true,
            ..WindowFacts::default()
        };
        assert_eq!(style_bits(&menu, false), i64::from(WS_CHILD | WS_POPUP));
        // The states and the opacity are of the half that the question asks.
        let states = WindowFacts {
            hidden: true,
            maximized: true,
            above: true,
            opacity: Some(0x8000_0000),
            ..WindowFacts::default()
        };
        assert_eq!(
            style_bits(&states, false),
            i64::from(WS_POPUP | WS_MINIMIZE | WS_MAXIMIZE)
        );
        assert_eq!(
            style_bits(&states, true),
            i64::from(WS_EX_TOPMOST | WS_EX_LAYERED)
        );
        // The `WS_EX_TRANSPARENT` is never put: the X11 does not express it.
        assert_eq!(style_bits(&states, true) & 0x0000_0020, 0);
    }

    /// The plan of a change of style: what the X11 expresses is applied,
    /// and what it does not express is refused with the reason.
    #[test]
    fn the_plan_of_a_style_change_says_what_the_x11_expresses() {
        use ahk::window_style::{
            WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZE, WS_MINIMIZE,
            WS_POPUP, WS_VISIBLE,
        };
        let window = WindowFacts {
            visible: true,
            ..WindowFacts::default()
        };
        // The style that is already there: nothing to do.
        let same = i64::from(WS_VISIBLE | WS_POPUP);
        assert_eq!(plan_style_change(&window, same, false), Ok(Vec::new()));
        // A style that takes the visibility away takes the window off the
        // screen.
        assert_eq!(
            plan_style_change(&window, i64::from(WS_POPUP), false),
            Ok(vec![StyleAction::Map(false)])
        );
        // Putting the window above the others.
        assert_eq!(
            plan_style_change(&window, i64::from(WS_EX_TOPMOST), true),
            Ok(vec![StyleAction::Above(true)])
        );
        let above = WindowFacts {
            visible: true,
            above: true,
            ..WindowFacts::default()
        };
        assert_eq!(
            plan_style_change(&above, 0, true),
            Ok(vec![StyleAction::Above(false)])
        );
        // The opacity of a window.
        assert_eq!(
            plan_style_change(&window, i64::from(WS_EX_LAYERED), true),
            Ok(vec![StyleAction::Layered(true)])
        );
        let layered = WindowFacts {
            visible: true,
            opacity: Some(0xffff_ffff),
            ..WindowFacts::default()
        };
        assert_eq!(
            plan_style_change(&layered, 0, true),
            Ok(vec![StyleAction::Layered(false)])
        );
        // The maximized and the minimized. The style keeps the `WS_POPUP`
        // and the `WS_VISIBLE` of the window that is there: a style that
        // says a window of the top of the screen is not a popup is
        // refused below.
        assert_eq!(
            plan_style_change(
                &window,
                i64::from(WS_VISIBLE | WS_POPUP | WS_MAXIMIZE),
                false
            ),
            Ok(vec![StyleAction::Maximized(true)])
        );
        assert_eq!(
            plan_style_change(
                &window,
                i64::from(WS_VISIBLE | WS_POPUP | WS_MINIMIZE),
                false
            ),
            Ok(vec![StyleAction::Minimized(true)])
        );
        // The mother of a window: the X11 does not express it, and the
        // refusal says which bit is the one.
        let refusal = plan_style_change(&window, i64::from(WS_CHILD), false);
        assert!(refusal.is_err());
        assert!(refusal.unwrap_err().contains("WS_CHILD"));
        // A style that takes the `WS_POPUP` away from a window of the top
        // of the screen is refused too: the X11 cannot move a window from
        // the top of the screen into another window.
        let refusal = plan_style_change(&window, i64::from(WS_VISIBLE), false);
        assert!(refusal.is_err());
        assert!(refusal.unwrap_err().contains("WS_POPUP"));
        // `WS_EX_TRANSPARENT` maps to XShape `ShapeInput` click-through.
        assert_eq!(
            plan_style_change(&window, i64::from(WS_EX_TRANSPARENT), true),
            Ok(vec![StyleAction::ClickThrough(true)])
        );
    }

    /// A window of the X11 has no colour key: the transparency of it is
    /// the alpha of the whole window, and the answer is the empty text.
    #[test]
    fn the_trans_colour_of_a_window_is_the_empty_text() {
        assert_eq!(trans_colour(&WindowFacts::default()), "");
        let window = WindowFacts {
            visible: true,
            opacity: Some(0x8000_0000),
            ..WindowFacts::default()
        };
        assert_eq!(trans_colour(&window), "");
    }

    /// A control of a window of the X11 is a window of its own: its
    /// number is the one of the window, and its class is the one of the
    /// `WM_CLASS`.
    #[test]
    fn the_number_of_a_control_is_read() {
        assert_eq!(the_number_of_a_control("12345"), Some(12345));
        assert_eq!(the_number_of_a_control("0x1F"), Some(31));
        assert_eq!(the_number_of_a_control("Button"), None);
        assert_eq!(the_number_of_a_control(""), None);
        assert_eq!(the_number_of_a_control("12px"), None);
    }

    #[test]
    fn x11_opacity_minmax_and_window_matching() {
        assert_eq!(opacity_to_alpha(0), 0);
        assert_eq!(opacity_to_alpha(u32::MAX), 255);
        assert_eq!(opacity_to_alpha(0x8000_0000), 128);
        assert_eq!(alpha_to_opacity(0), 0);
        assert_eq!(alpha_to_opacity(255), u32::MAX as c_ulong);
        assert_eq!(opacity_to_alpha(alpha_to_opacity(128) as u32), 128);

        let mut facts = WindowFacts {
            visible: true,
            ..WindowFacts::default()
        };
        assert_eq!(window_min_max_state(&facts), 0);
        facts.maximized = true;
        assert_eq!(window_min_max_state(&facts), 1);
        facts.maximized = false;
        facts.hidden = true;
        assert_eq!(window_min_max_state(&facts), -1);

        let w = ahk::desktop::WindowInfo {
            id: 42,
            title: "Probe Window".to_string(),
            class: "zenity".to_string(),
            active: true,
            exe: String::new(),
            pid: 100,
            text: String::new(),
        };
        assert!(x11_window_matches(&w, "Probe", TitleMatch::Contains, &[]).unwrap());
        assert!(!x11_window_matches(&w, "Probe", TitleMatch::Contains, &["Window".into()]).unwrap());
        assert!(x11_window_matches(&w, "A", TitleMatch::Contains, &[]).unwrap());
        assert!(!x11_window_matches(&w, "", TitleMatch::Contains, &[]).unwrap());
    }

    /// The X11 backend against a real server: the window of the test is a
    /// window of 1 pixel, and it dies with the connection.
    ///
    /// WHY skipped by default: the machine that runs the tests does not
    /// always have a screen of the X11, and a test that needs one is
    /// skipped.
    #[test]
    #[ignore = "needs a live X11 server"]
    fn the_x11_server_answers_the_style_of_a_window() {
        use ahk::window_style::{WS_EX_LAYERED, WS_VISIBLE};
        let Ok(mut desktop) = X11Desktop::open() else {
            // The machine does not have a screen of the X11: there is
            // nothing to measure.
            return;
        };
        let display = desktop.display;
        let root = ffi::XDefaultRootWindow(display);
        let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0);
        assert_ne!(window, 0, "the X server did not give a window to the test");
        ffi::XMapWindow(display, window);
        ffi::XFlush(display);
        // The window manager can take a little while: the XWayland
        // asks the compositor of the Wayland before it shows the window,
        // and the map of the window only reaches the server of the X11
        // after that answer.
        std::thread::sleep(std::time::Duration::from_millis(500));

        let facts_of_the_window = |desktop: &mut X11Desktop| {
            let facts = desktop
                .the_facts_of_the_windows()
                .expect("the windows of the session");
            facts
                .into_iter()
                .find(|facts| facts.id == the_number_of_a_window(window))
                .expect("the window of the test is in the tree")
        };

        // The window is on the screen: the `WS_VISIBLE` is in its
        // style.
        //
        // The `WS_CHILD` and the `WS_POPUP` are not checked here: the
        // window manager can reparent the window -- the XWayland puts
        // the window of the client inside a frame -- and the mother of a
        // window of the X11 is what says which of the two bits it has.
        let facts = facts_of_the_window(&mut desktop);
        assert!(
            style_bits(&facts, false) & i64::from(WS_VISIBLE) != 0,
            "the window of the test is on the screen"
        );
        assert_eq!(style_bits(&facts, true), 0, "it has no extended style");

        // A opacidade: o `WS_EX_LAYERED` aparece, e some com ela.
        let actions = plan_style_change(&facts, i64::from(WS_EX_LAYERED), true)
            .expect("the plan of the opacity");
        desktop
            .apply_style_actions(display, root, window, &actions)
            .expect("the window takes an opacity");
        let facts = facts_of_the_window(&mut desktop);
        assert_eq!(
            style_bits(&facts, true),
            i64::from(WS_EX_LAYERED),
            "the window of the test has an opacity"
        );
        let actions = plan_style_change(&facts, 0, true).expect("the plan of taking it away");
        desktop
            .apply_style_actions(display, root, window, &actions)
            .expect("the window takes the opacity away");
        let facts = facts_of_the_window(&mut desktop);
        assert_eq!(
            style_bits(&facts, true),
            0,
            "the window of the test has no opacity any more"
        );

        // The window leaves the screen: `WS_VISIBLE` goes away with it.
        let without_the_visibility = style_bits(&facts, false) & !i64::from(WS_VISIBLE);
        let actions = plan_style_change(&facts, without_the_visibility, false)
            .expect("the plan of taking the window off the screen");
        desktop
            .apply_style_actions(display, root, window, &actions)
            .expect("the window goes off the screen");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let facts = facts_of_the_window(&mut desktop);
        assert!(
            style_bits(&facts, false) & i64::from(WS_VISIBLE) == 0,
            "the window of the test is not on the screen any more"
        );

        ffi::XFlush(display);
    }

    /// The documented LP64 XImage offsets are the ones Xlib's header uses.
    #[test]
    fn ximage_pixel_layout_is_sane() {
        let layout = ximage_pixel_layout();
        assert_eq!(layout.width, 0);
        assert_eq!(layout.height, 4);
        assert_eq!(layout.data, 16);
        assert!(layout.depth < layout.bytes_per_line);
        assert!(layout.bytes_per_line < layout.bpp);
        assert!(layout.bpp < layout.red_mask);
        assert!(layout.red_mask < layout.green_mask);
        assert!(layout.green_mask < layout.blue_mask);
        // The exact numbers are LP64's; a 64-bit Windows pointer is LLP64.
        #[cfg(all(
            target_pointer_width = "64",
            any(target_os = "linux", target_os = "freebsd")
        ))]
        {
            assert_eq!(layout.depth, 40);
            assert_eq!(layout.bytes_per_line, 44);
            assert_eq!(layout.bpp, 48);
            assert_eq!(layout.red_mask, 56);
            assert_eq!(layout.blue_mask, 72);
        }
    }

    /// Mouse buttons and colours are parsed without a display.
    #[test]
    fn button_names_and_colours_are_pure() {
        assert_eq!(button_number("Left"), Some(1));
        assert_eq!(button_number("RButton"), Some(3));
        assert_eq!(button_number("wheel"), None);
        assert_eq!(parse_colour("#ff8000").unwrap(), [255, 128, 0]);
        assert_eq!(parse_colour("abc").unwrap(), [170, 187, 204]);
        assert!(parse_colour("nope").is_err());
    }

    /// A lazy desktop answers an honest error rather than panicking when the
    /// libraries or the display are absent, and the state of the keys is
    /// either an answer or a reason -- never a lie.
    ///
    /// WHY: the state of the keys needs the display, and a machine that
    /// has a server answers the question. The test says which of the two
    /// happened, and it says that the answer is not empty.
    #[test]
    fn a_desktop_can_be_built_without_a_display() {
        let mut desktop = X11Desktop::new();
        assert!(desktop.display.is_null());
        assert!(desktop.failure.is_none());
        // The keys that the desktop holds are released when it goes away,
        // and there are none before the first press.
        assert!(desktop.held.is_empty());
        match desktop.keys_down() {
            Ok(names) => assert!(names.iter().all(|name| !name.is_empty())),
            Err(reason) => assert!(!reason.is_empty(), "the reason says why"),
        }
    }

    /// A region of the shape of the v2, out of the text that the script
    /// wrote.
    fn the_region(kind: ahk::desktop::WindowRegionKind) -> ahk::desktop::WindowRegion {
        ahk::desktop::WindowRegion {
            kind,
            points: Vec::new(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            radius_x: 0,
            radius_y: 0,
            winding: false,
        }
    }

    /// The rows of a shape are the rows of pixels that it holds, and the
    /// server draws them.
    ///
    /// Measured on the box (pod158c): a mask of thirty-two by thirty-two
    /// pixels given to the extension lands at `0,0 32x32` in the shape that
    /// `XShapeQueryExtents` reads back.
    #[test]
    fn the_rows_of_a_shape_are_the_pixels_that_it_holds() {
        let (rectangles, held) = the_rectangles_of_a_shape(64, 64, |x, y| x < 32 && y < 32);
        // The rows that hold the same run of pixels are one rectangle.
        assert_eq!(rectangles.len(), 1);
        assert_eq!(rectangles[0].x, 0);
        assert_eq!(rectangles[0].y, 0);
        assert_eq!(rectangles[0].width, 32);
        assert_eq!(rectangles[0].height, 32);
        // The box of the pixels that the shape holds is what the server
        // reads back.
        assert_eq!(
            held,
            Some(TheBox {
                left: 0,
                top: 0,
                width: 32,
                height: 32
            })
        );
        // A shape with no pixel inside it holds nothing.
        let (rectangles, held) = the_rectangles_of_a_shape(8, 8, |_, _| false);
        assert!(rectangles.is_empty());
        assert_eq!(held, None);
        // Two runs on the same row are two rectangles.
        let (rectangles, _) =
            the_rectangles_of_a_shape(10, 1, |x, _| x < 3 || (5..7).contains(&x));
        assert_eq!(rectangles.len(), 2);
        assert_eq!(rectangles[0].x, 0);
        assert_eq!(rectangles[0].width, 3);
        assert_eq!(rectangles[1].x, 5);
        assert_eq!(rectangles[1].width, 2);
    }

    /// The ellipse of a region holds its middle and not its corners.
    #[test]
    fn the_ellipse_of_a_region_holds_its_middle() {
        let box_of = TheBox {
            left: 0,
            top: 0,
            width: 100,
            height: 100,
        };
        assert!(the_ellipse_holds(50, 50, &box_of));
        assert!(the_ellipse_holds(0, 50, &box_of));
        assert!(!the_ellipse_holds(0, 0, &box_of));
        assert!(!the_ellipse_holds(99, 99, &box_of));
        // A box with no size holds nothing.
        let empty = TheBox {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        };
        assert!(!the_ellipse_holds(0, 0, &empty));
    }

    /// The rectangle with rounded corners leaves the corners out and keeps
    /// the middle of the edges.
    #[test]
    fn the_rounded_rectangle_of_a_region_leaves_its_corners_out() {
        let box_of = TheBox {
            left: 0,
            top: 0,
            width: 100,
            height: 100,
        };
        assert!(the_rounded_rectangle_holds(50, 0, &box_of, 20, 20));
        assert!(the_rounded_rectangle_holds(0, 50, &box_of, 20, 20));
        assert!(!the_rounded_rectangle_holds(0, 0, &box_of, 20, 20));
        assert!(!the_rounded_rectangle_holds(99, 99, &box_of, 20, 20));
        // Without a corner it is a rectangle.
        assert!(the_rounded_rectangle_holds(0, 0, &box_of, 0, 0));
    }

    /// The polygon of a region holds what is inside of it, and the winding
    /// rule and the rule of the alternate areas tell the two apart.
    #[test]
    fn the_polygon_of_a_region_holds_what_is_inside_of_it() {
        let square = vec![(0, 0), (10, 0), (10, 10), (0, 10)];
        assert!(the_polygon_holds(5, 5, &square, false));
        assert!(the_polygon_holds(5, 5, &square, true));
        assert!(!the_polygon_holds(15, 5, &square, false));
        assert!(!the_polygon_holds(-1, 5, &square, false));
        // Two squares with the same winding: the place where they meet is
        // out of the region with the rule of the alternate areas and in it
        // with the winding rule.
        let two_squares = vec![
            (0, 0),
            (10, 0),
            (10, 10),
            (0, 10),
            (5, 5),
            (15, 5),
            (15, 15),
            (5, 15),
        ];
        assert!(!the_polygon_holds(7, 7, &two_squares, false));
        assert!(the_polygon_holds(7, 7, &two_squares, true));
        // A square with a square in it, wound the other way: the middle is
        // out of the region with the two rules alike.
        let with_a_hole = vec![
            (0, 0),
            (10, 0),
            (10, 10),
            (0, 10),
            (3, 3),
            (3, 7),
            (7, 7),
            (7, 3),
        ];
        assert!(!the_polygon_holds(5, 5, &with_a_hole, false));
        assert!(!the_polygon_holds(5, 5, &with_a_hole, true));
    }

    /// The box of a region is the place and the size of the shape, and the
    /// window cuts it.
    #[test]
    fn the_box_of_a_region_is_cut_by_the_window() {
        let mut region = the_region(ahk::desktop::WindowRegionKind::Rectangle);
        region.x = 10;
        region.y = 20;
        region.width = 100;
        region.height = 60;
        assert_eq!(
            the_box_of_a_region(&region),
            Some(TheBox {
                left: 10,
                top: 20,
                width: 100,
                height: 60
            })
        );
        assert_eq!(
            the_box_of_a_region_in_the_window(&region, 200, 120),
            Some(TheBox {
                left: 10,
                top: 20,
                width: 100,
                height: 60
            })
        );
        // A region that hangs out of the window is cut by it.
        assert_eq!(
            the_box_of_a_region_in_the_window(&region, 60, 120),
            Some(TheBox {
                left: 10,
                top: 20,
                width: 50,
                height: 60
            })
        );
        // A region that is outside of the window has no shape.
        assert_eq!(the_box_of_a_region_in_the_window(&region, 5, 5), None);
        // The polygon carries its own box.
        let mut polygon = the_region(ahk::desktop::WindowRegionKind::Polygon);
        polygon.points = vec![(5, 5), (25, 5), (25, 15)];
        assert_eq!(
            the_box_of_a_region(&polygon),
            Some(TheBox {
                left: 5,
                top: 5,
                width: 20,
                height: 10
            })
        );
    }

    /// The shape of a region is the rows of pixels that it holds, and the
    /// rectangle is not one of them: the extension takes it as a
    /// rectangle.
    #[test]
    fn the_shape_of_a_region_is_the_rows_of_its_pixels() {
        let mut region = the_region(ahk::desktop::WindowRegionKind::Ellipse);
        region.width = 64;
        region.height = 64;
        let shape = the_shape_of_a_region(&region, 200, 120).expect("the ellipse");
        // The rows of the ellipse: the middle of it is wide and the top of
        // it is narrow.
        assert!(shape.rectangles.len() > 1);
        let first = shape.rectangles[0];
        let middle = shape.rectangles[shape.rectangles.len() / 2];
        assert!(middle.width > first.width);
        // The box of the pixels that the shape holds is what the server
        // reads back.
        assert_eq!(
            shape.held,
            TheBox {
                left: 0,
                top: 0,
                width: 64,
                height: 64
            }
        );
        // A shape that is flat does not reach the sides of the box that
        // was asked for, and the box of its pixels is smaller.
        let mut flat = the_region(ahk::desktop::WindowRegionKind::Ellipse);
        flat.width = 100;
        flat.height = 2;
        let shape = the_shape_of_a_region(&flat, 200, 120).expect("the flat ellipse");
        assert!(shape.held.width < 100);
        assert_eq!(shape.held.height, 2);
        // The rectangle has no rows: the extension takes it as a rectangle.
        let rectangle = the_region(ahk::desktop::WindowRegionKind::Rectangle);
        assert!(the_shape_of_a_region(&rectangle, 200, 120).is_none());
    }

    /// The X server gives the region to a window, and the shape it holds is
    /// the one that was asked for.
    ///
    /// WHY skipped by default: the machine that runs the tests does not
    /// always have a screen of the X11, and a test that needs one is
    /// skipped.
    #[test]
    #[ignore = "needs a live X11 server"]
    fn the_x11_server_gives_the_region_to_a_window() {
        let Ok(mut desktop) = X11Desktop::open() else {
            return;
        };
        let display = desktop.display;
        let root = ffi::XDefaultRootWindow(display);
        let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 200, 120, 0, 0, 0);
        assert_ne!(window, 0, "the X server did not give a window to the test");
        ffi::XMapWindow(display, window);
        ffi::XFlush(display);
        std::thread::sleep(std::time::Duration::from_millis(500));

        let info = ahk::desktop::WindowInfo {
            id: window as i64,
            title: "The window of the test".to_string(),
            ..Default::default()
        };

        // The rectangle: the server holds it at the place that was asked
        // for.
        let mut region = the_region(ahk::desktop::WindowRegionKind::Rectangle);
        region.x = 10;
        region.y = 20;
        region.width = 100;
        region.height = 60;
        desktop
            .set_window_region(&info, &region)
            .expect("the window takes the region");
        let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
        assert!(shape.shaped);
        assert_eq!((shape.x, shape.y, shape.width, shape.height), (10, 20, 100, 60));

        // The region of the window itself: the shape is taken away.
        let none = the_region(ahk::desktop::WindowRegionKind::None);
        desktop
            .set_window_region(&info, &none)
            .expect("the window takes the region away");
        let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
        assert!(!shape.shaped, "the window has no shape of its own any more");

        // The ellipse: the server holds the box of it.
        let mut ellipse = the_region(ahk::desktop::WindowRegionKind::Ellipse);
        ellipse.width = 80;
        ellipse.height = 80;
        desktop
            .set_window_region(&info, &ellipse)
            .expect("the window takes the ellipse");
        let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
        assert!(shape.shaped);
        assert_eq!((shape.x, shape.y, shape.width, shape.height), (0, 0, 80, 80));

        // An ellipse that is flat: the server holds the box of the pixels
        // that are inside it, and that box is smaller than the one that
        // was asked for. The change happened, and the tree says so.
        let mut flat = the_region(ahk::desktop::WindowRegionKind::Ellipse);
        flat.width = 100;
        flat.height = 2;
        desktop
            .set_window_region(&info, &flat)
            .expect("the window takes the flat ellipse");
        let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
        assert!(shape.shaped);
        assert_eq!(shape.height, 2);
        assert!(
            shape.width < 100,
            "the flat ellipse does not reach the sides of the box: {}",
            shape.answer()
        );

        // ICCCM WM_HINTS InputHint lets X11 disable and re-enable input on a window.
        desktop
            .set_window_enabled(&info, false)
            .expect("the X server sets WM_HINTS InputHint=0");
        desktop
            .set_window_enabled(&info, true)
            .expect("the X server sets WM_HINTS InputHint=1");

        ffi::XFlush(display);
    }

    #[test]
    fn x11_xi2_and_grab_symbols_are_in_the_table() {
        for name in [
            b"XQueryExtension\0".as_slice(),
            b"XGetEventData\0".as_slice(),
            b"XFreeEventData\0".as_slice(),
            b"XGrabKeyboard\0".as_slice(),
            b"XUngrabKeyboard\0".as_slice(),
            b"XGetInputFocus\0".as_slice(),
            b"XIQueryVersion\0".as_slice(),
            b"XISelectEvents\0".as_slice(),
        ] {
            assert!(ffi::SYMBOLS.contains(&name), "missing X11 symbol: {name:?}");
        }
        let of_xi: Vec<&[u8]> = ffi::SYMBOLS
            .iter()
            .zip(ffi::LIBRARIES.iter())
            .filter(|(_, library)| **library == ffi::Lib::Xi)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(of_xi.len(), 2);
        for name in of_xi {
            assert!(name.starts_with(b"XI"), "only XI2 calls live in libXi: {name:?}");
        }
    }

    #[test]
    fn x11_hook_state_drives_hotstrings_hook_hotkeys_inputhook_and_selective_capture() {
        let mut state = X11HookState {
            hook_keyboard: true,
            hook_mouse: true,
            ..Default::default()
        };
        assert!(state.hotstrings.register(":btw:"));
        assert!(state.hotstrings.register(":C:BTW:"));
        state.hook_hotkeys.register("*F1").unwrap();
        state.hook_hotkeys.register("~^c").unwrap();
        state.hook_hotkeys.register("CapsLock & j").unwrap();
        state.hook_hotkeys.register(">^k").unwrap();

        // Hotstring `:btw:` with BackSpace correction ("bx<BS>tw")
        assert_eq!(state.feed_key("b", 56, true, Some('b')).0, Vec::<String>::new());
        state.feed_key("b", 56, false, None);
        assert_eq!(state.feed_key("x", 53, true, Some('x')).0, Vec::<String>::new());
        state.feed_key("x", 53, false, None);
        state.feed_key("BackSpace", 22, true, None);
        state.feed_key("BackSpace", 22, false, None);
        assert_eq!(state.feed_key("t", 28, true, Some('t')).0, Vec::<String>::new());
        state.feed_key("t", 28, false, None);
        // The `w` that completes the `btw` fires nothing: a hotstring
        // without the option `*` waits for an ending character, and a letter
        // is not one. Measured on the binary of v2.0.33
        // (`scripts/hook-probes/hs-end.ahk`, the probe of the case
        // `a_hotstring_fires_when_the_text_is_typed` of
        // `crates/ahk-box/src/hotkeys.rs`), and measured again on the state
        // of this hook: the `w` answers `[]` and the space answers the
        // abbreviation with the ending character.
        assert_eq!(state.feed_key("w", 25, true, Some('w')).0, Vec::<String>::new());
        state.feed_key("w", 25, false, None);
        assert_eq!(
            state.feed_key("space", 65, true, Some(' ')).0,
            vec!["btw ".to_string()]
        );
        state.feed_key("space", 65, false, None);

        // Hook hotkey `*F1` with Shift held -> fires and suppresses
        state.feed_key("Shift_L", 50, true, None);
        let (fired, suppress) = state.feed_key("F1", 67, true, None);
        assert_eq!(fired, vec!["*F1".to_string()]);
        assert!(suppress);
        state.feed_key("F1", 67, false, None);
        state.feed_key("Shift_L", 50, false, None);

        // Hook hotkey `~^c` passthrough -> fires and does NOT suppress
        state.feed_key("Control_L", 37, true, None);
        let (fired, suppress) = state.feed_key("c", 54, true, Some('c'));
        assert_eq!(fired, vec!["~^c".to_string()]);
        assert!(!suppress);
        state.feed_key("c", 54, false, None);
        state.feed_key("Control_L", 37, false, None);

        // Side-specific `>^k` matches Control_R only
        state.feed_key("Control_L", 37, true, None);
        assert!(state.feed_key("k", 45, true, Some('k')).0.is_empty());
        state.feed_key("k", 45, false, None);
        state.feed_key("Control_L", 37, false, None);
        state.feed_key("Control_R", 105, true, None);
        let (fired, suppress) = state.feed_key("k", 45, true, Some('k'));
        assert_eq!(fired, vec![">^k".to_string()]);
        assert!(suppress);
        state.feed_key("k", 45, false, None);
        state.feed_key("Control_R", 105, false, None);

        // Custom two-key combo `CapsLock & j`
        state.feed_key("Caps_Lock", 66, true, None);
        let (fired, suppress) = state.feed_key("j", 44, true, Some('j'));
        assert_eq!(fired, vec!["CapsLock & j".to_string()]);
        assert!(suppress);
        state.feed_key("j", 44, false, None);
        state.feed_key("Caps_Lock", 66, false, None);

        // Selective capture: VisibleText=false suppresses printable 'a', passes Escape
        state.capture.update(false, true, "");
        assert!(state.feed_key("a", 38, true, Some('a')).1);
        assert!(state.feed_key("a", 38, false, None).1);
        assert!(!state.feed_key("Escape", 9, true, None).1);
        assert!(!state.feed_key("Escape", 9, false, None).1);

        // Mouse button + wheel events into InputHook queue
        state.hook_events.clear();
        state.feed_button(1, true);
        state.feed_button(4, true);
        state.feed_button(4, false); // wheel release ignored
        assert_eq!(state.hook_events.len(), 2);
        assert_eq!(state.hook_events[0].key_name, "LButton");
        assert_eq!(state.hook_events[1].key_name, "WheelUp");
    }

    #[test]
    fn decodes_x11_pointer_button_mask() {
        assert!(X11Desktop::pointer_buttons_from_mask(0).is_empty());
        assert_eq!(
            X11Desktop::pointer_buttons_from_mask(1 << 8),
            vec!["LButton".to_string()]
        );
        assert_eq!(
            X11Desktop::pointer_buttons_from_mask((1 << 8) | (1 << 9) | (1 << 10)),
            vec![
                "LButton".to_string(),
                "MButton".to_string(),
                "RButton".to_string()
            ]
        );
    }
}
