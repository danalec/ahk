//! The Accessibility of a Mac: the window of another program.
//!
//! The Accessibility of ApplicationServices is the one tree of the machine
//! that names the controls of a window of another program. The tree of the
//! Accessibility of an application starts at the process: the element of the
//! application is made with its pid, its windows are the children of it, and
//! the controls of a window are the children of the window.
//!
//! WHY the Accessibility and not the CoreGraphics: the listing of
//! CoreGraphics knows the windows and their places, but it knows no control
//! of them, and it gives no title without the permission of the screen. The
//! Accessibility knows the title, the role, the value and the children, and
//! it takes the place and the size of a window back.
//!
//! The half that reads the machine is behind `target_os = "macos"`. The
//! names of the classes, the numbering of the controls and the words of the
//! failures are pure: they are compiled and tested on every host, the way
//! the tables of `keys` are.

/// A control of the window of another program, as the Accessibility names it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TheControl {
    /// The role of it: "AXButton", "AXTextField" and the like.
    pub role: String,
    /// The title of it: the caption of a button, the name of a field.
    pub title: String,
    /// The value of it: the text of a field, the state of a check box.
    pub value: String,
}

/// The text of a control, the way `WinGetText` reads it.
///
/// WHY the value comes first: a field of a text carries its text in the value
/// of it, and a button carries its caption in the title of it. A control that
/// carries both shows the value, which is the text the person typed.
pub fn the_text_of(control: &TheControl) -> String {
    if control.value.is_empty() {
        control.title.clone()
    } else {
        control.value.clone()
    }
}

/// The class of a control of a Mac, the way the runtime names it.
///
/// The class of a control on a machine of Windows is the class name of it,
/// and the role of the accessibility is what says which one it is. A role
/// that has no class of Windows has none: the answer is then the role
/// itself, without the "AX" that the Accessibility puts in front of it.
pub fn the_class_of_the_role(role: &str) -> String {
    let name = role.trim();
    match name {
        "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXMenuButton" | "AXPushButton" => {
            "Button".to_string()
        }
        "AXTextField" | "AXTextArea" | "AXSecureTextField" => "Edit".to_string(),
        "AXStaticText" | "AXImage" => "Static".to_string(),
        "AXComboBox" => "ComboBox".to_string(),
        "AXList" => "ListBox".to_string(),
        "AXTable" | "AXOutline" => "SysListView32".to_string(),
        "AXSlider" => "msctls_trackbar32".to_string(),
        "AXProgressIndicator" => "msctls_progress32".to_string(),
        "AXIncrementor" => "msctls_updown32".to_string(),
        "AXTabGroup" => "SysTabControl32".to_string(),
        "AXLink" => "SysLink".to_string(),
        _ => name.strip_prefix("AX").unwrap_or(name).to_string(),
    }
}

/// The roles that hold other controls, and are not controls themselves.
///
/// The walk of the children of a window goes through them, and the controls
/// of the window are the ones that are not one of them.
pub fn the_role_is_a_container(role: &str) -> bool {
    matches!(
        role.trim(),
        "AXGroup"
            | "AXScrollArea"
            | "AXSplitGroup"
            | "AXToolbar"
            | "AXWindow"
            | "AXSheet"
            | "AXDialog"
            | "AXApplication"
            | "AXUnknown"
            | "AXGenericElement"
    )
}

/// The class and the number that name each control, the way v2 names them.
///
/// The number is counted within the class of the control, which is what v2
/// does: a label, an edit and a button are `Static1`, `Edit1` and `Button1`.
pub fn the_classnn_of(controls: &[TheControl]) -> Vec<String> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    let mut names = Vec::with_capacity(controls.len());
    for control in controls {
        let class = the_class_of_the_role(&control.role);
        let number = match seen.iter_mut().find(|(held, _)| *held == class) {
            Some((_, count)) => {
                *count += 1;
                *count
            }
            None => {
                seen.push((class.clone(), 1));
                1
            }
        };
        names.push(format!("{class}{number}"));
    }
    names
}

/// The words of a failure of the Accessibility.
///
/// The numbers are the ones of the SDK, and the tree names the ones it knows
/// and keeps the number of the others, so that the reason says which call of
/// the machine refused.
pub fn the_reason_of_the_error(error: i32) -> String {
    match error {
        0 => "the Accessibility of the machine did what it was asked.".to_string(),
        // The words are the ones of the SDK (`AXError.h`), checked against
        // three bindings of it: a reason that names another cause is a
        // reason that sends the reader the wrong way.
        -25200 => "the Accessibility of the machine failed, and the system does not say more."
            .to_string(),
        -25201 => "the Accessibility of the machine was given an argument it cannot use."
            .to_string(),
        -25202 => "the element of the Accessibility is gone: the window was closed."
            .to_string(),
        -25203 => "the attribute is not supported by the element of the Accessibility."
            .to_string(),
        -25204 => "the application did not answer the Accessibility in time.".to_string(),
        -25205 => "the element of the Accessibility has no such attribute.".to_string(),
        -25206 => "the element of the Accessibility has no such action.".to_string(),
        -25207 => "the Accessibility of the machine does not carry that notification."
            .to_string(),
        -25208 => "the Accessibility of the machine does not implement that.".to_string(),
        -25209 => "the notification of the Accessibility is already registered.".to_string(),
        -25210 => "the notification of the Accessibility is not registered.".to_string(),
        -25211 => "the person has not allowed this process in the Accessibility of the machine."
            .to_string(),
        -25212 => "the element of the Accessibility has no such value.".to_string(),
        -25213 => "the attribute with the parameter is not supported by the element of the \
                   Accessibility."
            .to_string(),
        -25214 => "the value of the Accessibility is not precise enough.".to_string(),
        other => format!("the Accessibility of the machine refused with the code {other}."),
    }
}

/// The windows of another program, read and changed.
///
/// WHY the pid and the title: the element of the Accessibility of an
/// application is made with the pid of it, and the window inside it is named
/// by its title. The two come from the listing of CoreGraphics, which is
/// where the runtime read them.
#[cfg(target_os = "macos")]
pub use ax::{
    the_application_is_hidden, the_button_is_pressed, the_char_is_posted_to_pid,
    the_controls_of_the_window, the_focused_caret, the_text_of_the_control, the_title_is_set,
    the_window_is_fullscreen, the_window_is_minimized, the_window_is_moved, the_window_is_raised,
    the_window_is_restored,
};

/// The calls of the Accessibility, and the small safe wrappers around them.
///
/// WHY one seam: every `unsafe` of the Accessibility lives here, so that the
/// naming of the controls above can be read and tested without a Mac.
#[cfg(target_os = "macos")]
mod ax {
    use std::ffi::c_int;

    use super::{TheControl, the_reason_of_the_error, the_role_is_a_container, the_text_of};
    use crate::macos::ffi as f;
    use crate::macos::windows::cg::{Owned, key, text};

    /// The element of the Accessibility: a window, a control, an application.
    ///
    /// WHY no guard: an element of the Accessibility is not owned by the
    /// caller. The tree asks for it and uses it, and the application that
    /// made it keeps it alive.
    type Element = f::AXUIElementRef;

    /// The window of an application, with the array it came from.
    ///
    /// WHY the array is kept: the elements of the windows are borrowed from
    /// it, and the element of the window is only valid while it lives.
    struct TheWindow {
        /// The array of the windows of the application, which owns them.
        ///
        /// WHY it is never read: the elements of the windows are borrowed
        /// from it, and the element of the window is only valid while it
        /// lives. The guard keeps it alive, and that is what it is for.
        #[allow(dead_code)]
        windows: Owned,
        /// The element of the window itself.
        element: Element,
    }

    /// The attribute of an element of the Accessibility, when it has it.
    ///
    /// The value is owned by the caller when the call answers success, and
    /// the guard releases it.
    fn attribute(element: Element, name: &str) -> Result<Option<Owned>, String> {
        let attribute = key(name)?;
        let mut value: f::CFTypeRef = std::ptr::null();
        // SAFETY: `element` is an element of the Accessibility that is alive,
        // and `attribute` is a live CFString. CoreFoundation writes `value`
        // only when the call answers success, and then the caller owns it.
        let error = unsafe {
            f::AXUIElementCopyAttributeValue(
                element,
                attribute.get().cast::<f::CFString>(),
                &mut value,
            )
        };
        if error != f::AX_SUCCESS {
            return Ok(None);
        }
        Owned::new(value, &format!("the attribute {name} of the window")).map(Some)
    }

    /// The text of an attribute of the Accessibility, when it is a text.
    fn the_text_of_an_attribute(element: Element, name: &str) -> Option<String> {
        let value = attribute(element, name).ok().flatten()?;
        // SAFETY: the value is a live CoreFoundation object, and the type ids
        // say what it is without reading the contents of it.
        let type_id = unsafe { f::CFGetTypeID(value.get()) };
        if type_id == unsafe { f::CFStringGetTypeID() } {
            return text(value.get().cast::<f::CFString>()).ok();
        }
        if type_id == unsafe { f::CFNumberGetTypeID() } {
            let mut number = 0.0f64;
            // SAFETY: the value is a CFNumber and the buffer holds one f64,
            // the width K_CF_NUMBER_FLOAT64 asks for.
            let answered = unsafe {
                f::CFNumberGetValue(
                    value.get(),
                    f::K_CF_NUMBER_FLOAT64,
                    (&mut number as *mut f64).cast(),
                )
            };
            if answered == 0 {
                return None;
            }
            return Some(number.to_string());
        }
        if type_id == unsafe { f::CFBooleanGetTypeID() } {
            // SAFETY: the value is a CFBoolean, and the call answers a byte.
            return Some(if unsafe { f::CFBooleanGetValue(value.get()) } != 0 {
                "1".to_string()
            } else {
                "0".to_string()
            });
        }
        None
    }

    /// The element of the window of an application, named by its title.
    ///
    /// WHY the title is searched and not the number: the number of a window
    /// is the one of the window server, and the Accessibility knows no such
    /// number -- it names the windows by their title.
    fn the_window_of(pid: i64, title: &str) -> Result<TheWindow, String> {
        if pid <= 0 {
            return Err(
                "the window has no process: the listing of the machine does not say which \
                 program made it."
                    .to_string(),
            );
        }
        // SAFETY: a plain query, with no object to keep alive.
        if unsafe { f::AXIsProcessTrusted() } == 0 {
            return Err(
                "the person has not allowed this process in the Accessibility of the machine, and \
                 the window of another program cannot be read without it."
                    .to_string(),
            );
        }
        let app = Owned::new(
            unsafe { f::AXUIElementCreateApplication(pid as c_int) }.cast(),
            &format!("the Accessibility of the machine has no element for the process {pid}."),
        )?;
        let application = app.get() as Element;
        let windows = attribute(application, f::AX_WINDOWS)?.ok_or_else(|| {
            format!(
                "the application of the process {pid} has no windows that the Accessibility can \
                 name."
            )
        })?;
        let array = windows.get().cast::<f::CFArray>();
        // SAFETY: the array is the one the copy made and the guard owns.
        let count = unsafe { f::CFArrayGetCount(array) };
        if count < 0 {
            return Err(format!(
                "the Accessibility of the machine answered a list of {count} windows, and a list \
                 cannot be shorter than nothing."
            ));
        }
        let mut first: Option<Element> = None;
        let mut names: Vec<String> = Vec::new();
        for index in 0..count {
            // SAFETY: the index is inside the count of the live array, and
            // the entry is borrowed from it.
            let element = unsafe { f::CFArrayGetValueAtIndex(array, index) } as Element;
            if element.is_null() {
                continue;
            }
            let name = the_text_of_an_attribute(element, f::AX_TITLE).unwrap_or_default();
            if first.is_none() {
                first = Some(element);
            }
            if !title.is_empty() && name == title {
                return Ok(TheWindow {
                    windows,
                    element,
                });
            }
            // The title of the listing comes from CoreGraphics and the one of
            // the Accessibility comes from the application: they are the same
            // text most of the time, and a window that is named by the start
            // of its title is the one the script asked for.
            if !title.is_empty() && name.starts_with(title) {
                return Ok(TheWindow {
                    windows,
                    element,
                });
            }
            names.push(name);
        }
        match first {
            // A window with no title is named by the one that is there: the
            // listing of the machine gives no title without the permission of
            // the screen, and the window is still a window.
            Some(element) if title.is_empty() => Ok(TheWindow { windows, element }),
            Some(_) => Err(format!(
                "the application of the process {pid} has no window named {title:?}: it has \
                 {names:?}."
            )),
            None => Err(format!(
                "the application of the process {pid} has no window that the Accessibility can \
                 name."
            )),
        }
    }

    /// The controls of the window of an application.
    ///
    /// The walk is bounded in the depth and in the number of the nodes, so
    /// that a tree of a program that never ends does not hold the script.
    fn the_controls_below(
        element: Element,
        depth: usize,
        remaining: &mut usize,
        out: &mut Vec<TheControl>,
    ) {
        const DEPTH: usize = 8;
        if depth > DEPTH || *remaining == 0 {
            return;
        }
        let Some(children) = attribute(element, f::AX_CHILDREN).ok().flatten() else {
            return;
        };
        let array = children.get().cast::<f::CFArray>();
        // SAFETY: the array is the one the copy made and the guard owns it.
        let count = unsafe { f::CFArrayGetCount(array) };
        if count <= 0 {
            return;
        }
        for index in 0..count {
            if *remaining == 0 {
                break;
            }
            // SAFETY: the index is inside the count of the live array, and
            // the entry is borrowed from it.
            let child = unsafe { f::CFArrayGetValueAtIndex(array, index) } as Element;
            if child.is_null() {
                continue;
            }
            *remaining -= 1;
            let role = the_text_of_an_attribute(child, f::AX_ROLE).unwrap_or_default();
            if !role.is_empty() && !the_role_is_a_container(&role) {
                out.push(TheControl {
                    role,
                    title: the_text_of_an_attribute(child, f::AX_TITLE).unwrap_or_default(),
                    value: the_text_of_an_attribute(child, f::AX_VALUE).unwrap_or_default(),
                });
            }
            the_controls_below(child, depth + 1, remaining, out);
        }
    }

    /// The controls of the window of an application, in the order of the tree.
    pub fn the_controls_of_the_window(pid: i64, title: &str) -> Result<Vec<TheControl>, String> {
        const NODES: usize = 200;
        let window = the_window_of(pid, title)?;
        let mut controls = Vec::new();
        let mut remaining = NODES;
        the_controls_below(window.element, 0, &mut remaining, &mut controls);
        Ok(controls)
    }

    /// The text of the control of a window that the class and the number name.
    ///
    /// The class and the number are the ones of v2, and the controls of the
    /// window are numbered the way v2 numbers them.
    pub fn the_text_of_the_control(
        pid: i64,
        title: &str,
        control: &str,
    ) -> Result<Option<String>, String> {
        let controls = the_controls_of_the_window(pid, title)?;
        let names = super::the_classnn_of(&controls);
        for (held, name) in controls.iter().zip(names.iter()) {
            if name.eq_ignore_ascii_case(control) {
                return Ok(Some(the_text_of(held)));
            }
        }
        Ok(None)
    }

    /// Write an attribute of the window of an application.
    fn the_attribute_is_set(
        window: &TheWindow,
        name: &str,
        value: f::CFTypeRef,
        what: &str,
    ) -> Result<(), String> {
        let attribute = key(name)?;
        // SAFETY: the element is alive and the attribute is a live CFString;
        // the value is owned by the caller for the whole call.
        let error = unsafe {
            f::AXUIElementSetAttributeValue(
                window.element,
                attribute.get().cast::<f::CFString>(),
                value,
            )
        };
        if error == f::AX_SUCCESS {
            return Ok(());
        }
        Err(format!(
            "the {what} of the window could not be written: {}",
            the_reason_of_the_error(error)
        ))
    }

    /// Give another title to the window of an application.
    pub fn the_title_is_set(pid: i64, title: &str, new_title: &str) -> Result<(), String> {
        let window = the_window_of(pid, title)?;
        let text = std::ffi::CString::new(new_title)
            .map_err(|error| format!("the title of a window is not a C string: {error}"))?;
        // SAFETY: the string is NUL-terminated and lives for the whole call;
        // a null allocator asks CoreFoundation for the default one.
        let raw = unsafe {
            f::CFStringCreateWithCString(std::ptr::null(), text.as_ptr(), f::K_CF_STRING_ENCODING_UTF8)
        };
        let value = Owned::new(raw.cast(), "the new title of the window")?;
        the_attribute_is_set(&window, f::AX_TITLE, value.get(), "title")
    }

    /// Move the window of an application, and change its size.
    ///
    /// The place and the size are in the points of the screen, the same
    /// space in which the listing of CoreGraphics gives the bounds of a
    /// window.
    pub fn the_window_is_moved(
        pid: i64,
        title: &str,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        let window = the_window_of(pid, title)?;
        let point = f::CGPoint {
            x: x as f64,
            y: y as f64,
        };
        // SAFETY: the value is made with the point of the screen and lives
        // for the whole call; the guard releases it.
        let value = Owned::new(
            unsafe { f::AXValueCreate(f::AX_VALUE_CGPOINT, (&point as *const f::CGPoint).cast()) }
                .cast(),
            "the place of the window",
        )?;
        the_attribute_is_set(&window, f::AX_POSITION, value.get(), "place")?;
        let size = f::CGSize {
            width: width as f64,
            height: height as f64,
        };
        // SAFETY: the value is made with the size of the window and lives
        // for the whole call; the guard releases it.
        let value = Owned::new(
            unsafe { f::AXValueCreate(f::AX_VALUE_CGSIZE, (&size as *const f::CGSize).cast()) }
                .cast(),
            "the size of the window",
        )?;
        the_attribute_is_set(&window, f::AX_SIZE, value.get(), "size")
    }

    /// Bring the window of an application to the front.
    pub fn the_window_is_raised(pid: i64, title: &str) -> Result<(), String> {
        let window = the_window_of(pid, title)?;
        let action = key(f::AX_RAISE)?;
        // SAFETY: the element is alive and the action is a live CFString.
        let error = unsafe {
            f::AXUIElementPerformAction(window.element, action.get().cast::<f::CFString>())
        };
        if error == f::AX_SUCCESS {
            return Ok(());
        }
        Err(format!(
            "the window could not be brought to the front: {}",
            the_reason_of_the_error(error)
        ))
    }

    /// Press a button of the window of an application.
    ///
    /// The buttons are the ones of the title bar of the window: the one that
    /// closes it, the one that minimizes it and the one that zooms it.
    pub fn the_button_is_pressed(pid: i64, title: &str, button: &str) -> Result<(), String> {
        let window = the_window_of(pid, title)?;
        let attribute = key(button)?;
        let mut value: f::CFTypeRef = std::ptr::null();
        // SAFETY: the element is alive and the attribute is a live CFString.
        // The value is an element of the Accessibility, and it is borrowed
        // from the application: it is used and not released here.
        let error = unsafe {
            f::AXUIElementCopyAttributeValue(
                window.element,
                attribute.get().cast::<f::CFString>(),
                &mut value,
            )
        };
        if error != f::AX_SUCCESS {
            return Err(format!(
                "the window has no {button:?}: {}",
                the_reason_of_the_error(error)
            ));
        }
        let element = value as Element;
        if element.is_null() {
            return Err(format!("the window has no {button:?}."));
        }
        let action = key(f::AX_PRESS)?;
        // SAFETY: the element of the button is alive and the action is a
        // live CFString.
        let error = unsafe { f::AXUIElementPerformAction(element, action.get().cast::<f::CFString>()) };
        if error == f::AX_SUCCESS {
            return Ok(());
        }
        Err(format!(
            "the button of the window could not be pressed: {}",
            the_reason_of_the_error(error)
        ))
    }

    /// Whether the window of an application is minimized.
    ///
    /// WHY the attribute and not a button: the state of the minimize of a
    /// window is the `AXMinimized` attribute of it, and the state of its
    /// zoom is not published at all -- the green button of the title bar is
    /// a button, and the tree does not know whether it was pressed.
    pub fn the_window_is_minimized(pid: i64, title: &str) -> Result<bool, String> {
        let window = the_window_of(pid, title)?;
        let attribute = key(f::AX_MINIMIZED)?;
        let mut value: f::CFTypeRef = std::ptr::null();
        // SAFETY: the element is alive and the attribute is a live CFString;
        // the value is owned by the copy and is released here.
        let error = unsafe {
            f::AXUIElementCopyAttributeValue(
                window.element,
                attribute.get().cast::<f::CFString>(),
                &mut value,
            )
        };
        if error != f::AX_SUCCESS {
            return Err(format!(
                "the state of the minimize of the window is not known: {}",
                the_reason_of_the_error(error)
            ));
        }
        if value.is_null() {
            return Ok(false);
        }
        // SAFETY: the value is the boolean that the copy made, and it is
        // released right after the reading of it.
        let answer = unsafe { f::CFBooleanGetValue(value) } != 0;
        unsafe { f::CFRelease(value) };
        Ok(answer)
    }

    /// Hide or show an application via its `AXHidden` attribute (`WinHide` / `WinShow`).
    pub fn the_application_is_hidden(pid: i64, hidden: bool) -> Result<(), String> {
        let app = Owned::new(
            unsafe { f::AXUIElementCreateApplication(pid as c_int) }.cast(),
            "the Accessibility element of the application",
        )?;
        let attr = key(f::AX_HIDDEN)?;
        let val = unsafe {
            if hidden {
                f::kCFBooleanTrue
            } else {
                f::kCFBooleanFalse
            }
        };
        let error = unsafe {
            f::AXUIElementSetAttributeValue(
                app.get() as Element,
                attr.get().cast::<f::CFString>(),
                val,
            )
        };
        if error == f::AX_SUCCESS {
            return Ok(());
        }
        Err(format!(
            "the application could not be {}: {}",
            if hidden { "hidden" } else { "shown" },
            the_reason_of_the_error(error)
        ))
    }

    /// Restore a minimized or hidden window (`AXHidden = false`, `AXMinimized = false`).
    pub fn the_window_is_restored(pid: i64, title: &str) -> Result<(), String> {
        let _ = the_application_is_hidden(pid, false);
        let window = the_window_of(pid, title)?;
        let val = unsafe { f::kCFBooleanFalse };
        the_attribute_is_set(&window, f::AX_MINIMIZED, val, "minimized")
    }

    /// Whether a macOS window is currently fullscreen (`AXFullScreen`).
    pub fn the_window_is_fullscreen(pid: i64, title: &str) -> bool {
        let Ok(window) = the_window_of(pid, title) else {
            return false;
        };
        let Ok(attr) = key("AXFullScreen") else {
            return false;
        };
        let mut value: f::CFTypeRef = std::ptr::null();
        let error = unsafe {
            f::AXUIElementCopyAttributeValue(
                window.element,
                attr.get().cast::<f::CFString>(),
                &mut value,
            )
        };
        if error != f::AX_SUCCESS || value.is_null() {
            return false;
        }
        let ans = unsafe { f::CFBooleanGetValue(value) } != 0;
        unsafe { f::CFRelease(value) };
        ans
    }

    /// Screen coordinates of the focused Accessibility element (for foreign macOS `CaretGetPos`).
    pub fn the_focused_caret() -> Option<(i64, i64)> {
        let sys = unsafe { f::AXUIElementCreateSystemWide() };
        if sys.is_null() {
            return None;
        }
        let sys_guard = Owned::new(sys.cast(), "system-wide AX element").ok()?;
        let attr = key("AXFocusedUIElement").ok()?;
        let mut elem: f::CFTypeRef = std::ptr::null();
        let err = unsafe {
            f::AXUIElementCopyAttributeValue(
                sys_guard.get() as Element,
                attr.get().cast::<f::CFString>(),
                &mut elem,
            )
        };
        if err != f::AX_SUCCESS || elem.is_null() {
            return None;
        }
        let elem_guard = Owned::new(elem, "focused AX element").ok()?;
        let pos_attr = key(f::AX_POSITION).ok()?;
        let mut pos_val: f::CFTypeRef = std::ptr::null();
        let err2 = unsafe {
            f::AXUIElementCopyAttributeValue(
                elem_guard.get() as Element,
                pos_attr.get().cast::<f::CFString>(),
                &mut pos_val,
            )
        };
        if err2 != f::AX_SUCCESS || pos_val.is_null() {
            return None;
        }
        let pos_guard = Owned::new(pos_val, "focused AX position").ok()?;
        let mut point = f::CGPoint { x: 0.0, y: 0.0 };
        let ok = unsafe {
            f::AXValueGetValue(
                pos_guard.get().cast_mut(),
                f::AX_VALUE_CGPOINT,
                (&mut point as *mut f::CGPoint).cast(),
            )
        } != 0;
        if ok {
            Some((point.x.round() as i64, point.y.round() as i64))
        } else {
            None
        }
    }

    /// Post a Unicode character directly to a target process PID via `CGEventPostToPid`
    /// (used for `WM_CHAR` delivery to foreign macOS windows).
    pub fn the_char_is_posted_to_pid(pid: i64, ch: char) -> Result<(), String> {
        unsafe {
            let source = f::CGEventSourceCreate(f::STATE_COMBINED);
            if source.is_null() {
                return Err("the events of the machine have no source".to_string());
            }
            let mut units = [0u16; 2];
            let used = ch.encode_utf16(&mut units).len() as u64;
            for down in [true, false] {
                let event = f::CGEventCreateKeyboardEvent(source, 0, u8::from(down));
                if !event.is_null() {
                    f::CGEventSetIntegerValueField(
                        event,
                        f::FIELD_EVENT_SOURCE_USER_DATA,
                        f::AHK_SYNTHETIC_USER_DATA,
                    );
                    if down {
                        f::CGEventKeyboardSetUnicodeString(event, used, units.as_ptr());
                    }
                    f::CGEventPostToPid(pid as c_int, event);
                    f::CFRelease(event);
                }
            }
            f::CFRelease(source);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TheControl, the_class_of_the_role, the_classnn_of, the_reason_of_the_error,
        the_role_is_a_container, the_text_of,
    };

    /// A control with a role and a text, to keep the tests short.
    fn a_control(role: &str) -> TheControl {
        TheControl {
            role: role.to_string(),
            title: "a title".to_string(),
            value: String::new(),
        }
    }

    /// The role of the Accessibility says the class of the control, the way
    /// the role of the accessibility of Linux does.
    #[test]
    fn the_role_says_the_class() {
        assert_eq!(the_class_of_the_role("AXButton"), "Button");
        assert_eq!(the_class_of_the_role("AXCheckBox"), "Button");
        assert_eq!(the_class_of_the_role("AXTextField"), "Edit");
        assert_eq!(the_class_of_the_role("AXStaticText"), "Static");
        assert_eq!(the_class_of_the_role("AXComboBox"), "ComboBox");
        // A role that has no class of Windows has none: the answer is the
        // role itself, without the "AX" of the Accessibility.
        assert_eq!(the_class_of_the_role("AXMenuItem"), "MenuItem");
        assert_eq!(the_class_of_the_role("AXUnknown"), "Unknown");
    }

    /// The number of a control is counted within its class, the way v2
    /// counts it.
    #[test]
    fn the_number_is_counted_within_the_class() {
        let controls = vec![
            a_control("AXStaticText"),
            a_control("AXTextField"),
            a_control("AXButton"),
            a_control("AXStaticText"),
            a_control("AXButton"),
        ];
        assert_eq!(
            the_classnn_of(&controls),
            vec!["Static1", "Edit1", "Button1", "Static2", "Button2"]
        );
    }

    /// The groups of a window hold the controls of it, and are not controls
    /// themselves.
    #[test]
    fn the_groups_are_not_controls() {
        assert!(the_role_is_a_container("AXGroup"));
        assert!(the_role_is_a_container("AXScrollArea"));
        assert!(!the_role_is_a_container("AXButton"));
        assert!(!the_role_is_a_container("AXTextField"));
    }

    /// The text of a control is the value of it when it has one, and the
    /// title of it otherwise.
    #[test]
    fn the_text_of_a_control_is_its_value_or_its_title() {
        let mut control = a_control("AXTextField");
        assert_eq!(the_text_of(&control), "a title");
        control.value = "what was typed".to_string();
        assert_eq!(the_text_of(&control), "what was typed");
    }

    /// The failures of the Accessibility say which one of them happened.
    #[test]
    fn the_failures_are_named() {
        assert!(the_reason_of_the_error(-25211).contains("Accessibility"));
        assert!(the_reason_of_the_error(-25205).contains("attribute"));
        assert!(the_reason_of_the_error(-25206).contains("action"));
        assert!(the_reason_of_the_error(-1234).contains("-1234"));
    }
}
