//! X11/XTEST/Xext/XRandR/XI2 runtime `dlopen` FFI tables and shared XWayland core helpers.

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

// Shared lightweight libX11 core + optional Xext/Xfixes helpers for XWayland and Session bridges.
pub(crate) mod xlib {
    use super::*;
    use std::ffi::{CString, c_ushort};
    use std::sync::OnceLock;

    pub(crate) const PROP_MODE_REPLACE: c_int = 0;
    pub(crate) const XA_CARDINAL: c_ulong = 6;
    pub(crate) const XA_STRING: c_ulong = 31;
    pub(crate) const XA_ATOM: c_ulong = 4;

    struct CoreFns {
        open_display: unsafe extern "C" fn(*const c_char) -> *mut c_void,
        close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
        default_root_window: unsafe extern "C" fn(*mut c_void) -> c_ulong,
        intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
        change_property: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_ulong,
            c_ulong,
            c_int,
            c_int,
            *const c_uchar,
            c_int,
        ) -> c_int,
        get_window_property: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_ulong,
            c_long,
            c_long,
            c_int,
            c_ulong,
            *mut c_ulong,
            *mut c_int,
            *mut c_ulong,
            *mut c_ulong,
            *mut *mut c_uchar,
        ) -> c_int,
        free: unsafe extern "C" fn(*mut c_void) -> c_int,
        flush: unsafe extern "C" fn(*mut c_void) -> c_int,
        query_pointer: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            *mut c_ulong,
            *mut c_ulong,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_int,
            *mut c_uint,
        ) -> c_int,
        send_event: unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int,
    }

    unsafe impl Send for CoreFns {}
    unsafe impl Sync for CoreFns {}

    fn core() -> Option<&'static CoreFns> {
        static CORE: OnceLock<Option<CoreFns>> = OnceLock::new();
        CORE.get_or_init(|| unsafe {
            let x11 = dlopen(LIBX11.as_ptr().cast(), RTLD_LAZY);
            if x11.is_null() {
                return None;
            }
            macro_rules! sym {
                ($n:literal, $t:ty) => {{
                    let p = dlsym(x11, concat!($n, "\0").as_ptr().cast());
                    if p.is_null() {
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, $t>(p)
                }};
            }
            Some(CoreFns {
                open_display: sym!("XOpenDisplay", unsafe extern "C" fn(*const c_char) -> *mut c_void),
                close_display: sym!("XCloseDisplay", unsafe extern "C" fn(*mut c_void) -> c_int),
                default_root_window: sym!("XDefaultRootWindow", unsafe extern "C" fn(*mut c_void) -> c_ulong),
                intern_atom: sym!("XInternAtom", unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong),
                change_property: sym!(
                    "XChangeProperty",
                    unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, c_ulong, c_int, c_int, *const c_uchar, c_int) -> c_int
                ),
                get_window_property: sym!(
                    "XGetWindowProperty",
                    unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, c_long, c_long, c_int, c_ulong, *mut c_ulong, *mut c_int, *mut c_ulong, *mut c_ulong, *mut *mut c_uchar) -> c_int
                ),
                free: sym!("XFree", unsafe extern "C" fn(*mut c_void) -> c_int),
                flush: sym!("XFlush", unsafe extern "C" fn(*mut c_void) -> c_int),
                query_pointer: sym!(
                    "XQueryPointer",
                    unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, *mut c_ulong, *mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_uint) -> c_int
                ),
                send_event: sym!(
                    "XSendEvent",
                    unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int
                ),
            })
        })
        .as_ref()
    }

    pub(crate) struct XDisplay {
        fns: &'static CoreFns,
        dpy: *mut c_void,
    }

    impl Drop for XDisplay {
        fn drop(&mut self) {
            if !self.dpy.is_null() {
                unsafe { (self.fns.close_display)(self.dpy) };
            }
        }
    }

    impl XDisplay {
        pub(crate) fn open() -> Result<Self, String> {
            let fns = core().ok_or_else(|| "libX11.so.6 is not available".to_string())?;
            let dpy = unsafe { (fns.open_display)(std::ptr::null()) };
            if dpy.is_null() {
                return Err("could not open X11 display".to_string());
            }
            Ok(Self { fns, dpy })
        }

        pub(crate) fn raw(&self) -> *mut c_void {
            self.dpy
        }

        pub(crate) fn default_root_window(&self) -> c_ulong {
            unsafe { (self.fns.default_root_window)(self.dpy) }
        }

        pub(crate) fn atom(&self, name: &str) -> c_ulong {
            let Ok(c) = CString::new(name) else {
                return 0;
            };
            unsafe { (self.fns.intern_atom)(self.dpy, c.as_ptr(), 0) }
        }

        pub(crate) fn flush(&self) {
            unsafe { (self.fns.flush)(self.dpy) };
        }

        pub(crate) fn free(&self, ptr: *mut c_void) {
            if !ptr.is_null() {
                unsafe { (self.fns.free)(ptr) };
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub(crate) fn change_property(
            &self,
            window: c_ulong,
            property: c_ulong,
            kind: c_ulong,
            format: c_int,
            mode: c_int,
            data: *const c_uchar,
            nelements: c_int,
        ) -> c_int {
            unsafe { (self.fns.change_property)(self.dpy, window, property, kind, format, mode, data, nelements) }
        }

        #[allow(clippy::too_many_arguments)]
        pub(crate) unsafe fn get_window_property(
            &self,
            window: c_ulong,
            property: c_ulong,
            long_offset: c_long,
            long_length: c_long,
            delete: c_int,
            req_type: c_ulong,
            actual_type: *mut c_ulong,
            actual_format: *mut c_int,
            nitems: *mut c_ulong,
            bytes_after: *mut c_ulong,
            prop: *mut *mut c_uchar,
        ) -> c_int {
            unsafe {
                (self.fns.get_window_property)(
                    self.dpy,
                    window,
                    property,
                    long_offset,
                    long_length,
                    delete,
                    req_type,
                    actual_type,
                    actual_format,
                    nitems,
                    bytes_after,
                    prop,
                )
            }
        }

        pub(crate) fn query_root_pointer(&self) -> Option<(i64, i64)> {
            let root = self.default_root_window();
            let (mut rr, mut cr) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy) = (0, 0, 0, 0);
            let mut mask = 0;
            let ok = unsafe {
                (self.fns.query_pointer)(
                    self.dpy, root, &mut rr, &mut cr, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask,
                )
            };
            (ok != 0).then(|| (i64::from(rx), i64::from(ry)))
        }

        pub(crate) fn send_client_message(
            &self,
            target: c_ulong,
            event_mask: c_long,
            window: c_ulong,
            message_type: c_ulong,
            data: [c_long; 5],
        ) -> c_int {
            #[repr(C)]
            struct XClientMessagePad {
                kind: c_int,
                serial: c_ulong,
                send_event: c_int,
                display: *mut c_void,
                window: c_ulong,
                message_type: c_ulong,
                format: c_int,
                data: [c_long; 5],
                _pad: [c_long; 16],
            }
            let mut ev = XClientMessagePad {
                kind: 33, // ClientMessage
                serial: 0,
                send_event: 1,
                display: self.dpy,
                window,
                message_type,
                format: 32,
                data,
                _pad: [0; 16],
            };
            let ok = unsafe {
                (self.fns.send_event)(self.dpy, target, 0, event_mask, (&mut ev as *mut XClientMessagePad).cast())
            };
            self.flush();
            ok
        }
    }

    pub(crate) struct ShapeFns {
        pub(crate) combine_rects: unsafe extern "C" fn(
            *mut c_void,
            c_ulong,
            c_int,
            c_int,
            c_int,
            *const XRectangle,
            c_int,
            c_int,
            c_int,
        ),
        pub(crate) combine_mask:
            unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_int, c_ulong, c_int),
    }

    unsafe impl Send for ShapeFns {}
    unsafe impl Sync for ShapeFns {}

    pub(crate) fn shape_fns() -> Option<&'static ShapeFns> {
        static SHAPE: OnceLock<Option<ShapeFns>> = OnceLock::new();
        SHAPE
            .get_or_init(|| unsafe {
                let xext = dlopen(LIBXEXT.as_ptr().cast(), RTLD_LAZY);
                if xext.is_null() {
                    return None;
                }
                let rects = dlsym(xext, c"XShapeCombineRectangles".as_ptr());
                let mask = dlsym(xext, c"XShapeCombineMask".as_ptr());
                if rects.is_null() || mask.is_null() {
                    return None;
                }
                Some(ShapeFns {
                    combine_rects: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(
                            *mut c_void,
                            c_ulong,
                            c_int,
                            c_int,
                            c_int,
                            *const XRectangle,
                            c_int,
                            c_int,
                            c_int,
                        ),
                    >(rects),
                    combine_mask: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(
                            *mut c_void,
                            c_ulong,
                            c_int,
                            c_int,
                            c_int,
                            c_ulong,
                            c_int,
                        ),
                    >(mask),
                })
            })
            .as_ref()
    }

    pub(crate) fn xfixes_cursor_name_on(display: *mut c_void) -> Result<String, String> {
        #[repr(C)]
        struct XFixesCursorImage {
            x: i16,
            y: i16,
            width: c_ushort,
            height: c_ushort,
            xhot: c_ushort,
            yhot: c_ushort,
            cursor_serial: c_ulong,
            pixels: *mut c_ulong,
            atom: c_ulong,
            name: *const c_char,
        }
        type GetCursorImgFn = unsafe extern "C" fn(*mut c_void) -> *mut XFixesCursorImage;
        struct XFixesFn(GetCursorImgFn);
        unsafe impl Send for XFixesFn {}
        unsafe impl Sync for XFixesFn {}
        static XFIXES: OnceLock<Option<XFixesFn>> = OnceLock::new();
        let get_img = XFIXES
            .get_or_init(|| unsafe {
                let mut h = dlopen(c"libXfixes.so.3".as_ptr(), RTLD_LAZY);
                if h.is_null() {
                    h = dlopen(c"libXfixes.so.6".as_ptr(), RTLD_LAZY);
                }
                if h.is_null() {
                    return None;
                }
                let sym = dlsym(h, c"XFixesGetCursorImage".as_ptr());
                if sym.is_null() {
                    return None;
                }
                Some(XFixesFn(std::mem::transmute::<*mut c_void, GetCursorImgFn>(sym)))
            })
            .as_ref()
            .ok_or_else(|| "this desktop cannot read the cursor (no XFixes)".to_string())?;

        let img = unsafe { (get_img.0)(display) };
        if img.is_null() {
            return Err("the cursor image is not readable".to_string());
        }
        let raw_name = unsafe {
            if (*img).name.is_null() {
                String::new()
            } else {
                CStr::from_ptr((*img).name).to_string_lossy().into_owned()
            }
        };
        if let Some(fns) = core() {
            unsafe { (fns.free)(img.cast()) };
        }
        Ok(raw_name)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn xfixes_cursor_name() -> Result<Option<String>, String> {
        let dpy = XDisplay::open().map_err(|_| "the X server of the session could not be opened".to_string())?;
        xfixes_cursor_name_on(dpy.raw()).map(Some)
    }
}
