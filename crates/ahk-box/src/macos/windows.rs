//! The windows of a Mac: the listing of CoreGraphics, and the focus of the
//! Accessibility.
//!
//! WHY CoreGraphics and not the Accessibility for the listing:
//! `CGWindowListCopyWindowInfo` is the one call that answers every on-screen
//! window of every process in one walk. The tree declares the calls by hand
//! in [`super::ffi`], the way `x11.rs` declares `dlopen`, and adds only the
//! check of the type of a dictionary that the reading of the list needs.
//!
//! The list carries the number, the process, the owner and the bounds of a
//! window. It carries the title only when the person allowed this process to
//! record the screen: `kCGWindowName` is empty without that permission, and
//! an empty title here is a fact of the machine and not a failure of the
//! listing. The class of the runtime is filled with the owner, and the
//! executable and the text stay empty -- neither is a field of the list.
//!
//! The half that reads the machine is behind `target_os = "macos"`. The
//! facts, their parsing, the geometry and the comparison of titles are pure:
//! they are compiled and tested on every host, the way the tables of `keys`
//! are.

use ahk::desktop::{TitleMatch, WindowGeometry, WindowInfo};

/// The rectangle CoreGraphics gives for `kCGWindowBounds`, as four doubles.
///
/// The bounds are in the points of the global display, and the origin is the
/// corner at the top left -- not the center.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rectangle {
    /// `X`: the left of the window.
    pub x: f64,
    /// `Y`: the top of the window.
    pub y: f64,
    /// `Width`: how wide the window is.
    pub width: f64,
    /// `Height`: how tall the window is.
    pub height: f64,
}

/// One window as CoreGraphics describes it, before the tree gives it the
/// shape the runtime asks for.
///
/// WHY this struct is here: the reading of the CF objects and the making of
/// a [`WindowInfo`] are two jobs. The second one is pure, so the suite can
/// check the parsing of a window on every host without a window server.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowFacts {
    /// `kCGWindowNumber`: the number the window server gives the window.
    pub number: i64,
    /// `kCGWindowOwnerPID`: the process that owns the window.
    pub pid: i64,
    /// `kCGWindowOwnerName`: the name of that process.
    pub owner: String,
    /// `kCGWindowName`: the title, empty without Screen Recording permission.
    pub title: String,
    /// `kCGWindowBounds`, when the window server gave bounds.
    pub bounds: Option<Rectangle>,
}

/// The largest whole number a double can be rounded into without leaving
/// the range of `i64`: 2^63. `i64::MAX as f64` is this same value, and a
/// comparison against it would let a value one step too far through.
const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0;

/// A double from the machine, refused when it is not a number this tree can
/// use as a whole coordinate.
///
/// WHY a refusal and not a zero: a NaN or an infinity in `kCGWindowBounds`
/// would put the window at the origin of the screen, and a script would
/// click in the wrong place.
fn finite(value: f64, field: &str) -> Result<f64, String> {
    if !value.is_finite() || value < -I64_LIMIT || value >= I64_LIMIT {
        return Err(format!(
            "the value of {field} of a window is {value}, and it is not a finite coordinate of \
             the screen."
        ));
    }
    Ok(value)
}

/// A double from the machine as a whole number, rounded to the nearest point.
///
/// WHY round and not truncate: the bounds carry doubles, and a window whose
/// left edge is at x = 10.7 is described by the point 11, the point a script
/// gets when it asks for the place of that window.
fn integral(value: f64, field: &str) -> Result<i64, String> {
    Ok(finite(value, field)?.round() as i64)
}

/// The geometry of a window from the bounds the machine gave.
///
/// An absent rectangle is refused here with the reason: a window that is
/// there but has no bounds must not answer a geometry of zeros.
pub fn the_geometry_of(bounds: Option<&Rectangle>, id: i64) -> Result<WindowGeometry, String> {
    let rectangle = bounds.ok_or_else(|| {
        format!(
            "the window {id} has no kCGWindowBounds, so its place on the screen is not known."
        )
    })?;
    Ok(WindowGeometry {
        x: integral(rectangle.x, "X of kCGWindowBounds")?,
        y: integral(rectangle.y, "Y of kCGWindowBounds")?,
        width: integral(rectangle.width, "Width of kCGWindowBounds")?,
        height: integral(rectangle.height, "Height of kCGWindowBounds")?,
    })
}

/// The listing of one window, with the fields the runtime knows.
///
/// `active_title` is the best answer the Accessibility gave; when it could
/// not answer, it is `None`, and this tree says that no window is known to
/// be active rather than guessing the first one of the list.
pub fn the_window_of(facts: &WindowFacts, active_title: Option<&str>) -> WindowInfo {
    let active = match active_title {
        Some(title) => !facts.title.is_empty() && title == facts.title,
        None => false,
    };
    WindowInfo {
        id: facts.number,
        title: facts.title.clone(),
        // The owner is the closest thing the list has to the class of a
        // window: the name of the process that made it.
        class: facts.owner.clone(),
        active,
        // CoreGraphics knows neither the file of the executable nor the text
        // of the controls; both are read only when a criterion asks for them.
        exe: String::new(),
        pid: facts.pid,
        text: String::new(),
    }
}

/// Whether the title of a window answers the text the script wants, with
/// the mode of `SetTitleMatchMode` of the runtime.
///
/// WHY the empty text matches nothing here: the listing treats it apart and
/// asks for every window. This helper answers the questions about one
/// window, the same way `x11.rs` does.
pub fn title_matches(title: &str, wanted: &str, mode: TitleMatch) -> Result<bool, String> {
    if wanted.is_empty() {
        return Ok(false);
    }
    mode.matches(title, wanted)
}

/// Whether a window answers a `WinTitle` question, with its exclusions.
///
/// "A" names the active window, the empty title names every window, and an
/// excluded title takes a window out of the answer. A pattern the engine of
/// the tree cannot read is a failure with the reason of the engine, never a
/// window that does not match.
pub fn window_matches(
    window: &WindowInfo,
    title: &str,
    mode: TitleMatch,
    excludes: &[String],
) -> Result<bool, String> {
    // WHY no short way out for the empty title: the empty title names
    // every window, and the answer of the official for a listing with an
    // empty title is every window of the desktop.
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

/// UTF-16 units from CoreFoundation as text.
///
/// WHY a pure helper: `CFStringGetCharacters` answers UTF-16, and a broken
/// surrogate pair is a reason to refuse the title, not a reason to hand a
/// replacement character to a script that matches titles exactly.
#[cfg(any(target_os = "macos", test))]
fn text_from_utf16(units: &[u16]) -> Result<String, String> {
    String::from_utf16(units)
        .map_err(|error| format!("the text of a window is not valid UTF-16: {error}"))
}

#[cfg(target_os = "macos")]
pub use cg::{
    get_window_alpha, get_window_level, set_window_alpha, set_window_level,
    the_active_window_title, the_window_geometry, the_windows,
};

/// The calls of the machine, and the small safe wrappers around them.
///
/// WHY one seam: every `unsafe` of the listing lives here, so the parsing
/// above can be read and tested without the frameworks of a Mac. Each block
/// below says what keeps the pointer alive and why the call is safe.
#[cfg(target_os = "macos")]
pub(crate) mod cg {
    use std::ffi::CString;

    use ahk::desktop::{WindowGeometry, WindowInfo};

    use super::{
        Rectangle, WindowFacts, finite, integral, text_from_utf16, the_geometry_of, the_window_of,
    };
    use crate::macos::ffi as f;

    /// The name of the file of the program of a process.
    ///
    /// WHY the name and not the path: the criterion of the executable of
    /// the machine compares the name of the file and not the path of it,
    /// and the kernel answers the path.
    ///
    /// WHY the empty text: the kernel does not let the path of a process
    /// of another user be read, and the tree does not guess the name of
    /// it.
    pub fn the_exe_of(pid: i64) -> String {
        if pid <= 0 || pid > i32::MAX as i64 {
            return String::new();
        }
        let mut buffer = vec![0u8; f::MAXPATHLEN];
        // SAFETY: the buffer is alive for the whole call, and the kernel
        // writes at most `MAXPATHLEN` bytes into it.
        let written = unsafe {
            f::proc_pidpath(
                pid as std::ffi::c_int,
                buffer.as_mut_ptr().cast::<std::ffi::c_void>(),
                buffer.len() as u32,
            )
        };
        if written <= 0 {
            return String::new();
        }
        let path = String::from_utf8_lossy(&buffer[..written as usize]);
        path.rsplit('/').next().unwrap_or_default().to_string()
    }

    // WHY this call is declared here and not in `ffi.rs`: that file declares
    // the getters of a dictionary but not the identity of the type. The
    // window entries and `kCGWindowBounds` are checked against it before
    // `CFDictionaryGetValue`, which expects a dictionary and would read a
    // foreign object as one if CoreGraphics ever answered another type.
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDictionaryGetTypeID() -> f::CFTypeID;
    }

    /// A CoreFoundation object this module owns, released exactly once.
    ///
    /// WHY a guard: the listing makes a string for every key of every
    /// window, and a hand-written `CFRelease` on every early return would
    /// miss one. The values read out of a dictionary are borrowed and are
    /// never put in this guard.
    pub(crate) struct Owned {
        /// The object, from a Create or Copy call.
        raw: f::CFTypeRef,
    }

    impl Owned {
        /// Take an object the machine made, or refuse with the reason.
        pub(crate) fn new(raw: f::CFTypeRef, what: &str) -> Result<Self, String> {
            if raw.is_null() {
                return Err(format!(
                    "the machine gave no {what}: CoreGraphics and CoreFoundation answer no object \
                     when the window server has nothing to say or the process has no right to \
                     the screen."
                ));
            }
            Ok(Self { raw })
        }

        /// The object, as the opaque pointer the calls take.
        pub(crate) fn get(&self) -> f::CFTypeRef {
            self.raw
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: `raw` came from a Create/Copy call, is owned by this
            // guard, and is released once when the guard goes away. It is
            // never used again after `drop`.
            unsafe { f::CFRelease(self.raw) };
        }
    }

    /// A key of a dictionary as a CoreFoundation string.
    pub(crate) fn key(name: &str) -> Result<Owned, String> {
        let text = CString::new(name)
            .map_err(|error| format!("the key {name:?} of a window is not a C string: {error}"))?;
        // SAFETY: `text` is NUL-terminated and lives for the whole call; a
        // null allocator asks CoreFoundation for the default one. The result
        // is owned and goes straight into a guard.
        let raw = unsafe {
            f::CFStringCreateWithCString(std::ptr::null(), text.as_ptr(), f::K_CF_STRING_ENCODING_UTF8)
        };
        Owned::new(raw.cast(), &format!("CoreFoundation string for the key {name}"))
    }

    /// The text of a CoreFoundation string.
    pub(crate) fn text(raw: f::CFStringRef) -> Result<String, String> {
        // SAFETY: `raw` is a CFString the caller read out of a live
        // dictionary or attribute, and it stays alive for this call.
        let length = unsafe { f::CFStringGetLength(raw) };
        if length < 0 {
            return Err(format!(
                "a window answered a string of {length} characters, and a string cannot be \
                 shorter than nothing."
            ));
        }
        let mut units = vec![0u16; length as usize];
        if length > 0 {
            // SAFETY: the range covers exactly the buffer, which has one
            // UTF-16 unit for each character CoreFoundation counted.
            unsafe {
                f::CFStringGetCharacters(
                    raw,
                    f::CFRange {
                        location: 0,
                        length,
                    },
                    units.as_mut_ptr(),
                );
            }
        }
        text_from_utf16(&units)
    }

    /// The string a dictionary holds for a key, or `None` when it has none.
    fn string_value(dict: f::CFDictionaryRef, name: &str) -> Result<Option<String>, String> {
        let key = key(name)?;
        // SAFETY: `dict` is a CFDictionary and `key` a CFString, both alive;
        // the value read out of it is borrowed and is not released here.
        let value = unsafe { f::CFDictionaryGetValue(dict, key.get()) };
        if value.is_null() {
            return Ok(None);
        }
        // SAFETY: `value` is a live CoreFoundation object; the type ids
        // answer what it is without reading its contents.
        if unsafe { f::CFGetTypeID(value) } != unsafe { f::CFStringGetTypeID() } {
            return Err(format!(
                "the value of {name} of a window is not a string of CoreFoundation, so its text \
                 cannot be read."
            ));
        }
        Ok(Some(text(value.cast::<f::CFString>())?))
    }

    /// The number a dictionary holds for a key, as a double.
    fn number_value(dict: f::CFDictionaryRef, name: &str) -> Result<Option<f64>, String> {
        let key = key(name)?;
        // SAFETY: `dict` is a CFDictionary and `key` a CFString, both alive;
        // the value read out of it is borrowed and is not released here.
        let value = unsafe { f::CFDictionaryGetValue(dict, key.get()) };
        if value.is_null() {
            return Ok(None);
        }
        // SAFETY: `value` is a live CoreFoundation object; `CFNumberGetValue`
        // needs a CFNumber, so the type is checked before the read.
        if unsafe { f::CFGetTypeID(value) } != unsafe { f::CFNumberGetTypeID() } {
            return Err(format!(
                "the value of {name} of a window is not a number of CoreFoundation, so it cannot \
                 be read."
            ));
        }
        let mut number = 0.0f64;
        // SAFETY: `value` is a CFNumber and the buffer holds one f64, the
        // width K_CF_NUMBER_FLOAT64 asks for.
        let answered = unsafe {
            f::CFNumberGetValue(
                value,
                f::K_CF_NUMBER_FLOAT64,
                (&mut number as *mut f64).cast(),
            )
        };
        if answered == 0 {
            return Err(format!(
                "CoreFoundation refused to read the number {name} of a window as a double."
            ));
        }
        Ok(Some(finite(number, name)?))
    }

    /// The object as a dictionary, refused when it is another kind of thing.
    fn dictionary_of(raw: f::CFTypeRef, what: &str) -> Result<f::CFDictionaryRef, String> {
        // SAFETY: `raw` is a live CoreFoundation object; asking its type id
        // does not read the contents of it.
        if unsafe { f::CFGetTypeID(raw) } != unsafe { CFDictionaryGetTypeID() } {
            return Err(format!(
                "{what} is not a dictionary of CoreFoundation, and its fields cannot be read."
            ));
        }
        Ok(raw.cast::<f::CFDictionary>())
    }

    /// The bounds of a window, as the four doubles of `kCGWindowBounds`.
    fn bounds_of(dict: f::CFDictionaryRef, id: i64) -> Result<Option<Rectangle>, String> {
        let name = key(f::WINDOW_BOUNDS)?;
        // SAFETY: `dict` and `name` are live; the value is borrowed.
        let raw = unsafe { f::CFDictionaryGetValue(dict, name.get()) };
        if raw.is_null() {
            return Ok(None);
        }
        let bounds = dictionary_of(raw, &format!("the bounds of the window {id}"))?;
        let x = number_value(bounds, "X")?.ok_or_else(|| {
            format!("the bounds of the window {id} have no X, so its place is not known.")
        })?;
        let y = number_value(bounds, "Y")?.ok_or_else(|| {
            format!("the bounds of the window {id} have no Y, so its place is not known.")
        })?;
        let width = number_value(bounds, "Width")?.ok_or_else(|| {
            format!("the bounds of the window {id} have no Width, so its size is not known.")
        })?;
        let height = number_value(bounds, "Height")?.ok_or_else(|| {
            format!("the bounds of the window {id} have no Height, so its size is not known.")
        })?;
        Ok(Some(Rectangle {
            x,
            y,
            width,
            height,
        }))
    }

    /// The facts of every on-screen window, in the order the server lists
    /// them, without the elements of the desktop itself.
    fn the_facts() -> Result<Vec<WindowFacts>, String> {
        // SAFETY: the two options are the constants of the SDK, and zero is
        // the relative window they ignore. The array is owned by the caller.
        let list = unsafe {
            f::CGWindowListCopyWindowInfo(
                f::WINDOWS_ON_SCREEN | f::WINDOWS_EXCLUDE_DESKTOP,
                0,
            )
        };
        let list = Owned::new(list.cast(), "the list of on-screen windows of CoreGraphics")?;
        let array = list.get().cast::<f::CFArray>();
        // SAFETY: `array` is the array the call just made and owns.
        let count = unsafe { f::CFArrayGetCount(array) };
        if count < 0 {
            return Err(format!(
                "CoreGraphics answered a list of {count} windows, and a list cannot be shorter \
                 than nothing."
            ));
        }
        let mut facts = Vec::with_capacity(count as usize);
        for index in 0..count {
            // SAFETY: `index` is inside the count of the live array, and the
            // entry is borrowed, not owned.
            let entry = unsafe { f::CFArrayGetValueAtIndex(array, index) };
            if entry.is_null() {
                return Err(format!(
                    "the entry {index} of the list of windows is absent, so that window cannot be \
                     described."
                ));
            }
            let dict = dictionary_of(entry, &format!("the entry {index} of the list of windows"))?;
            let number = number_value(dict, f::WINDOW_NUMBER)?.ok_or_else(|| {
                format!("the window at entry {index} has no kCGWindowNumber, so it has no id.")
            })?;
            let number = integral(number, f::WINDOW_NUMBER)?;
            let pid = number_value(dict, f::WINDOW_OWNER_PID)?.ok_or_else(|| {
                format!(
                    "the window {number} has no kCGWindowOwnerPID, so its process is not known."
                )
            })?;
            let pid = integral(pid, f::WINDOW_OWNER_PID)?;
            let owner = string_value(dict, f::WINDOW_OWNER_NAME)?.unwrap_or_default();
            // Screen Recording permission decides whether CoreGraphics
            // answers kCGWindowName. Without it the title is empty; the
            // window is still a window and stays in the list.
            let title = string_value(dict, f::WINDOW_NAME)?.unwrap_or_default();
            let bounds = bounds_of(dict, number)?;
            facts.push(WindowFacts {
                number,
                pid,
                owner,
                title,
                bounds,
            });
        }
        Ok(facts)
    }

    /// The attribute of an Accessibility element, when the element has it.
    fn attribute(element: f::AXUIElementRef, name: &str) -> Result<Option<Owned>, String> {
        let attribute = key(name)?;
        let mut value: f::CFTypeRef = std::ptr::null();
        // SAFETY: `element` is an AX element held alive by its guard, and
        // `attribute` is a live CFString. CoreFoundation writes `value` only
        // when the call answers success, and then the caller owns it.
        let error = unsafe {
            f::AXUIElementCopyAttributeValue(element, attribute.get().cast::<f::CFString>(), &mut value)
        };
        if error != f::AX_SUCCESS {
            return Ok(None);
        }
        Owned::new(value, &format!("the attribute {name} of the focused application"))
            .map(Some)
    }

    /// The title of the window that has the focus.
    ///
    /// WHY `Ok(None)` when the person did not allow the Accessibility: the
    /// call cannot know which window is in front, and answering the first
    /// window of the list would be a lie. The listing then reports no window
    /// as active rather than a wrong one.
    pub fn the_active_window_title() -> Result<Option<String>, String> {
        // SAFETY: a plain query, with no object to keep alive.
        if unsafe { f::AXIsProcessTrusted() } == 0 {
            return Ok(None);
        }
        // SAFETY: the call has no arguments; the system-wide element is
        // owned and goes into a guard.
        let system = Owned::new(
            unsafe { f::AXUIElementCreateSystemWide() } as f::CFTypeRef,
            "the system-wide element of the Accessibility",
        )?;
        let Some(application) = attribute(system.get() as f::AXUIElementRef, f::AX_FOCUSED_APPLICATION)?
        else {
            return Ok(None);
        };
        let app = application.get() as f::AXUIElementRef;
        let window = attribute(app, f::AX_FOCUSED_WINDOW)?;
        // A window without a title still has an application that names it;
        // when even that is absent, the focus cannot be named.
        let element = match &window {
            Some(window) => window.get() as f::AXUIElementRef,
            None => app,
        };
        let Some(title) = attribute(element, f::AX_TITLE)? else {
            return Ok(None);
        };
        // SAFETY: `title` is a live CoreFoundation object.
        if unsafe { f::CFGetTypeID(title.get()) } != unsafe { f::CFStringGetTypeID() } {
            return Err(
                "the title of the focused window is not a string of CoreFoundation, so it cannot \
                 be read."
                    .to_string(),
            );
        }
        let title = text(title.get().cast::<f::CFString>())?;
        Ok(if title.is_empty() { None } else { Some(title) })
    }

    /// The on-screen windows of the machine, as the runtime names them.
    ///
    /// WHY the focus is asked before the list: the CG list carries no focus,
    /// and the Accessibility is the one place that answers it. A process
    /// without that permission gets windows with `active` false, which says
    /// that the tree does not know the focus, not that there is none.
    pub fn the_windows() -> Result<Vec<WindowInfo>, String> {
        let active = the_active_window_title().unwrap_or(None);
        Ok(the_facts()?
            .iter()
            .map(|facts| {
                let mut window = the_window_of(facts, active.as_deref());
                // The listing carries the number of the process, and the
                // criterion of the executable compares the name of the
                // file of it: the kernel is the one that answers it.
                window.exe = the_exe_of(facts.pid);
                window
            })
            .collect())
    }

    /// Where a window with this number is, and how big it is.
    ///
    /// `None` is a number no on-screen window has. A window that is there
    /// but has no bounds is a failure with the reason, and never a geometry
    /// of zeros.
    pub fn the_window_geometry(id: i64) -> Result<Option<WindowGeometry>, String> {
        if id < 0 || id > u32::MAX as i64 {
            return Ok(None);
        }
        for facts in the_facts()? {
            if facts.number == id {
                return the_geometry_of(facts.bounds.as_ref(), id).map(Some);
            }
        }
        Ok(None)
    }

    // ---- CoreGraphics Services (CGS/SkyLight) runtime-resolved window alpha & level ----
    unsafe fn cgs_symbol(name: &std::ffi::CStr) -> Option<*mut std::ffi::c_void> {
        use std::sync::OnceLock;
        unsafe extern "C" {
            fn dlopen(path: *const std::ffi::c_char, mode: std::ffi::c_int) -> *mut std::ffi::c_void;
            fn dlsym(handle: *mut std::ffi::c_void, symbol: *const std::ffi::c_char) -> *mut std::ffi::c_void;
        }
        static CG: OnceLock<usize> = OnceLock::new();
        static SL: OnceLock<usize> = OnceLock::new();
        let cg = *CG.get_or_init(|| {
            unsafe {
                dlopen(
                    c"/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics".as_ptr(),
                    1,
                ) as usize
            }
        }) as *mut std::ffi::c_void;
        if !cg.is_null() {
            let sym = unsafe { dlsym(cg, name.as_ptr()) };
            if !sym.is_null() {
                return Some(sym);
            }
        }
        let sl = *SL.get_or_init(|| {
            unsafe {
                dlopen(
                    c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight".as_ptr(),
                    1,
                ) as usize
            }
        }) as *mut std::ffi::c_void;
        if !sl.is_null() {
            let sym = unsafe { dlsym(sl, name.as_ptr()) };
            if !sym.is_null() {
                return Some(sym);
            }
        }
        None
    }

    unsafe fn cgs_default_connection() -> Option<u32> {
        let sym = unsafe { cgs_symbol(c"CGSDefaultConnectionForThread") }
            .or_else(|| unsafe { cgs_symbol(c"SLSMainConnectionID") })?;
        let f: unsafe extern "C" fn() -> u32 = unsafe { std::mem::transmute(sym) };
        let conn = unsafe { f() };
        if conn != 0 { Some(conn) } else { None }
    }

    /// Set the alpha (0..=255) of a macOS window via `CGSSetWindowAlpha`.
    pub fn set_window_alpha(wid: i64, alpha: i64) -> Result<(), String> {
        if wid <= 0 || wid > u32::MAX as i64 {
            return Err("invalid macOS window id".to_string());
        }
        let frac = (alpha.clamp(0, 255) as f32) / 255.0;
        unsafe {
            let conn = cgs_default_connection()
                .ok_or_else(|| "CoreGraphics window server connection is unavailable".to_string())?;
            let sym = cgs_symbol(c"CGSSetWindowAlpha")
                .or_else(|| cgs_symbol(c"SLSSetWindowAlpha"))
                .ok_or_else(|| "CGSSetWindowAlpha is unavailable on this macOS version".to_string())?;
            let f: unsafe extern "C" fn(u32, u32, f32) -> i32 = std::mem::transmute(sym);
            let err = f(conn, wid as u32, frac);
            if err == 0 {
                Ok(())
            } else {
                Err(format!("CGSSetWindowAlpha refused window {wid} (code {err})"))
            }
        }
    }

    /// Read the alpha (0..=255) of a macOS window via `CGSGetWindowAlpha`.
    pub fn get_window_alpha(wid: i64) -> Option<i64> {
        if wid <= 0 || wid > u32::MAX as i64 {
            return None;
        }
        unsafe {
            let conn = cgs_default_connection()?;
            let sym = cgs_symbol(c"CGSGetWindowAlpha").or_else(|| cgs_symbol(c"SLSGetWindowAlpha"))?;
            let f: unsafe extern "C" fn(u32, u32, *mut f32) -> i32 = std::mem::transmute(sym);
            let mut val: f32 = 1.0;
            if f(conn, wid as u32, &mut val) == 0 {
                Some((val.clamp(0.0, 1.0) * 255.0).round() as i64)
            } else {
                None
            }
        }
    }

    /// Set a macOS window's level to floating (`topmost == true`, level 3) or normal (`0`).
    pub fn set_window_level(wid: i64, topmost: bool) -> Result<(), String> {
        if wid <= 0 || wid > u32::MAX as i64 {
            return Err("invalid macOS window id".to_string());
        }
        let level: i32 = if topmost { 3 } else { 0 };
        unsafe {
            let conn = cgs_default_connection()
                .ok_or_else(|| "CoreGraphics window server connection is unavailable".to_string())?;
            let sym = cgs_symbol(c"CGSSetWindowLevel")
                .or_else(|| cgs_symbol(c"SLSSetWindowLevel"))
                .ok_or_else(|| "CGSSetWindowLevel is unavailable on this macOS version".to_string())?;
            let f: unsafe extern "C" fn(u32, u32, i32) -> i32 = std::mem::transmute(sym);
            let err = f(conn, wid as u32, level);
            if err == 0 {
                Ok(())
            } else {
                Err(format!("CGSSetWindowLevel refused window {wid} (code {err})"))
            }
        }
    }

    /// Read a macOS window's CoreGraphics window level (`>= 3` means floating / topmost).
    pub fn get_window_level(wid: i64) -> Option<i32> {
        if wid <= 0 || wid > u32::MAX as i64 {
            return None;
        }
        unsafe {
            let conn = cgs_default_connection()?;
            let sym = cgs_symbol(c"CGSGetWindowLevel").or_else(|| cgs_symbol(c"SLSGetWindowLevel"))?;
            let f: unsafe extern "C" fn(u32, u32, *mut i32) -> i32 = std::mem::transmute(sym);
            let mut level: i32 = 0;
            if f(conn, wid as u32, &mut level) == 0 {
                Some(level)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window with every field, to keep the tests short.
    fn a_window() -> WindowFacts {
        WindowFacts {
            number: 42,
            pid: 1234,
            owner: "Terminal".to_string(),
            title: "A title".to_string(),
            bounds: Some(Rectangle {
                x: 10.4,
                y: -2.6,
                width: 800.5,
                height: 600.5,
            }),
        }
    }

    #[test]
    fn the_facts_become_a_window_of_the_runtime() {
        let window = the_window_of(&a_window(), Some("A title"));
        assert_eq!(window.id, 42);
        assert_eq!(window.pid, 1234);
        assert_eq!(window.class, "Terminal");
        assert_eq!(window.title, "A title");
        assert!(window.active);
        assert!(window.exe.is_empty());
        assert!(window.text.is_empty());
    }

    #[test]
    fn an_empty_title_is_not_a_failure() {
        let mut facts = a_window();
        facts.title.clear();
        let window = the_window_of(&facts, Some("A title"));
        assert_eq!(window.title, "");
        assert!(!window.active);
        assert_eq!(window.class, "Terminal");
    }

    #[test]
    fn no_answer_about_the_focus_makes_no_window_active() {
        let window = the_window_of(&a_window(), None);
        assert!(!window.active);
    }

    #[test]
    fn the_geometry_rounds_the_bounds() {
        let geometry = the_geometry_of(a_window().bounds.as_ref(), 42).unwrap();
        assert_eq!(geometry.x, 10);
        assert_eq!(geometry.y, -3);
        assert_eq!(geometry.width, 801);
        assert_eq!(geometry.height, 601);
    }

    #[test]
    fn a_window_without_bounds_refuses_the_geometry() {
        let error = the_geometry_of(None, 42).unwrap_err();
        assert!(error.contains("42"), "{error}");
        assert!(error.contains("kCGWindowBounds"), "{error}");
    }

    #[test]
    fn a_bad_coordinate_refuses_the_geometry() {
        let mut bad = a_window();
        bad.bounds = Some(Rectangle {
            x: f64::NAN,
            ..Rectangle::default()
        });
        let error = the_geometry_of(bad.bounds.as_ref(), 42).unwrap_err();
        assert!(error.contains("NaN"), "{error}");
        assert!(error.contains("X"), "{error}");
    }

    #[test]
    fn a_coordinate_out_of_range_refuses_the_geometry() {
        let mut bad = a_window();
        bad.bounds = Some(Rectangle {
            width: f64::INFINITY,
            ..Rectangle::default()
        });
        let error = the_geometry_of(bad.bounds.as_ref(), 42).unwrap_err();
        assert!(error.contains("inf"), "{error}");
        assert!(error.contains("Width"), "{error}");
    }

    #[test]
    fn the_title_modes_come_from_the_runtime() {
        let title = "Untitled — Terminal";
        assert!(title_matches(title, "Untitled", TitleMatch::Starts).unwrap());
        assert!(title_matches(title, "Terminal", TitleMatch::Contains).unwrap());
        assert!(title_matches(title, title, TitleMatch::Exact).unwrap());
        assert!(!title_matches(title, "terminal", TitleMatch::Exact).unwrap());
        assert!(title_matches(title, "i)terminal", TitleMatch::Pattern).unwrap());
        assert!(!title_matches(title, "", TitleMatch::Contains).unwrap());
    }

    #[test]
    fn a_bad_pattern_gives_the_reason_of_the_engine() {
        let error = title_matches("any", "(", TitleMatch::Pattern).unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn exclusions_take_the_window_out() {
        let window = the_window_of(&a_window(), Some("A title"));
        let excluded = vec!["A title".to_string()];
        assert!(window_matches(&window, "A title", TitleMatch::Exact, &[]).unwrap());
        assert!(!window_matches(&window, "A title", TitleMatch::Exact, &excluded).unwrap());
        assert!(window_matches(&window, "A", TitleMatch::Exact, &[]).unwrap());
        // The empty title names every window: the answer of the official
        // for a listing with an empty title is every window of the desktop.
        assert!(window_matches(&window, "", TitleMatch::Exact, &[]).unwrap());
        let other = vec!["another window".to_string()];
        assert!(window_matches(&window, "", TitleMatch::Exact, &other).unwrap());
    }

    #[test]
    fn utf16_is_decoded_without_replacing_bad_text() {
        assert_eq!(text_from_utf16(&[65, 66, 67]).unwrap(), "ABC");
        // The two words of an emoji outside the basic plane.
        assert_eq!(text_from_utf16(&[0xd83d, 0xde00]).unwrap(), "😀");
        assert!(text_from_utf16(&[0xd83d]).is_err());
    }
}
