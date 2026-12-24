//! Linux/macOS/FreeBSD desktop backend for `ahk`: uinput keyboard & pointer,
//! Wayland/compositor IPC window & monitor management, XWayland/AT-SPI bridges,
//! GTK3 helper GUI IPC, and Linux/Unix filesystem/process/dialog primitives.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(target_os = "linux")]
use std::time::Instant;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahk::desktop::{
    FileAnswer, FileOptions, Folders, Idle, InputAnswer, InputOptions, Processes, TheOriginOfTheMenu,
    WindowAnswer, WindowsRead,
};
#[cfg(target_os = "linux")]
use ahk::dll::{Convention, NativeArg, NativeType, NativeValue};
use ahk::dll::{NativeCall, NativeFailure, NativeResult};
use ahk::keys::{MODIFIERS, resolve_name};

use crate::keyboard::{ENUMERATION_WAIT, Keyboard, KeyboardError};
use crate::native::Libraries;
#[cfg_attr(target_os = "macos", allow(unused_imports))]
use crate::pointer::{PRESS_SETTLE, Pointer, PointerError};


mod com;
mod dialogs;
mod helpers;
mod input;
mod linux_session;
mod machine;
mod processes;
mod sound;
mod windows_change;
mod windows_read;
#[cfg(test)]
mod tests;

pub use dialogs::{the_buttons_of_the_box, the_default_button_of_the_box, the_icon_style_of_the_box};
pub(crate) use dialogs::walk_the_folder;
pub use linux_session::{modifier_names, wayland_session};
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(crate) use linux_session::{THE_X_SERVER_HAS_NO_NAME, the_shape_of_the_cursor};
pub(crate) use linux_session::name_matches;
pub(crate) use machine::unix_system_metric;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use processes::the_main_thread_id;

#[allow(unused_imports)]
use com::*;
#[allow(unused_imports)]
use dialogs::*;
#[allow(unused_imports)]
use helpers::*;
#[allow(unused_imports)]
use linux_session::*;
#[allow(unused_imports)]
use machine::*;
#[allow(unused_imports)]
use processes::*;
#[allow(unused_imports)]
use sound::*;

/// A primitive could not be carried out.
#[derive(Debug)]
pub enum BoxError {
    Failed(String),
    Keyboard(KeyboardError),
    Pointer(PointerError),
}

impl std::fmt::Display for BoxError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoxError::Failed(reason) => write!(formatter, "{reason}"),
            BoxError::Keyboard(reason) => write!(formatter, "the keyboard: {reason}"),
            BoxError::Pointer(reason) => write!(formatter, "the pointer: {reason}"),
        }
    }
}

impl std::error::Error for BoxError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            BoxError::Failed(_) => None,
            BoxError::Keyboard(reason) => Some(reason),
            BoxError::Pointer(reason) => Some(reason),
        }
    }
}

impl From<KeyboardError> for BoxError {
    fn from(reason: KeyboardError) -> BoxError {
        BoxError::Keyboard(reason)
    }
}

impl From<PointerError> for BoxError {
    fn from(reason: PointerError) -> BoxError {
        BoxError::Pointer(reason)
    }
}

/// The lab box, as the runtime sees it.
/// A menu of the script: the items it holds, in the order they were added.
///
/// The box keeps the state of a menu here and draws it through the helper
/// of the window (`menu-bar`); the check mark and the sensitivity of an
/// item are the ones `Check`/`Enable` of the runtime set.
#[derive(Default)]
struct LabMenu {
    id: u64,
    items: Vec<LabMenuItem>,
    default: String,
    color: String,
    color_single: bool,
}

fn find_lab_menu_item(items: &[LabMenuItem], selector: &str) -> Option<usize> {
    if let Some(digits) = selector.strip_suffix('&')
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        return digits
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .filter(|&idx| idx < items.len());
    }
    items
        .iter()
        .position(|item| item.name.eq_ignore_ascii_case(selector))
}

#[derive(Clone)]
struct LabMenuItem {
    name: String,
    callback: String,
    enabled: bool,
    checked: bool,
    submenu: Option<u64>,
    icon: Option<(String, i64)>,
}

/// A D-Bus object of the session: a bus name, an object path and an
/// interface. The handle the tree carries is the place of the object in
/// this list, plus one. D-Bus is the object model of the Linux session.
#[derive(Clone)]
struct DBusObject {
    bus: String,
    path: String,
    interface: String,
}

/// An application of a Mac: the object model of the session of macOS.
///
/// The object of the COM of a Mac is an application, and its members are
/// the properties and the methods of it, which are asked with AppleScript.
#[derive(Clone)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct MacObject {
    /// The name of the application: "Finder", "Safari" and the like.
    application: String,
    /// Optional AppleScript sub-target set via `ComObjQuery` (e.g. `"front window"`).
    target: Option<String>,
}

/// A control of a window of the session, and the handle that names it.
///
/// The bus of the accessibility has no handle of its own -- a node of the
/// tree is named by its bus name and its object path -- so the handle of a
/// control is a number of the runtime, and the runtime keeps the node of
/// every handle it gives.
#[derive(Clone)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
struct TheControl {
    /// The handle of the control: a number of the runtime.
    handle: i64,
    /// The node of the control.
    node: crate::atspi::Node,
    /// The node of the parent of it: the number of the class of a control
    /// is the number of it among the controls of the same class of its
    /// parent.
    parent: crate::atspi::Node,
}

/// A control of the window of another program, and the handle that names it.
///
/// The Accessibility of a Mac has no handle of its own, so the handle of a
/// control is a number of the runtime, and the runtime keeps the window and
/// the place of the control in it: that is what names it again.
#[derive(Clone)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct TheMacControl {
    handle: i64,
    /// The process that made the window of the control.
    pid: i64,
    /// The title of the window of the control.
    title: String,
    /// The place of the control in the tree of the window.
    index: usize,
}

/// A value of the COM that the tree made.
///
/// The value of the COM is a (signature, value) pair: the signature is
/// the one of the bus, and the value is the text of it. The kind of it is
/// the `VARTYPE` that it was made of.
#[derive(Clone)]
struct MadeValue {
    /// The kind of the value: the `VARTYPE` that it was made of.
    kind: i64,
    /// The signature of the value: the one of the bus.
    signature: String,
    /// The text of the value.
    value: String,
    /// The handle of the thing that the value was made of: the object of
    /// the bus, when the value is of the kind of an object.
    made_of: u64,
}

/// A `busctl --user monitor` child watching D-Bus signals for a connected object.
struct ComMonitor {
    object: u64,
    child: std::process::Child,
}

impl Drop for ComMonitor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What the tree keeps of the COM: an object of the bus, or a value that
/// the tree made.
///
/// The handle of either is the place of it in this list, plus one: the
/// tree has one list of the COM, and the objects of the bus and the
/// values that it made are in it.
#[derive(Clone)]
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
enum ComThing {
    /// An object of the bus.
    Object(DBusObject),
    /// A value that the tree made.
    Value(MadeValue),
    /// A native Linux COM shim (`Scripting.Dictionary`, `WScript.Shell`,
    /// `Scripting.FileSystemObject`, `WinHttp.WinHttpRequest`, `ADODB.Stream`).
    Shim(crate::com_shims::ComShim),
    /// An application of a Mac: the object model of the session of macOS.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Mac(MacObject),
    /// An object of a `ProgID` that only exists on Windows, made by the
    /// guest (the raven or Wine): the id of it inside the guest.
    #[cfg(target_os = "linux")]
    Guest(GuestObject),
}

/// An object of the COM of the guest of the box.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug)]
pub(crate) struct GuestObject {
    /// The id of the object inside the guest.
    pub(crate) id: u32,
    /// The `ProgID` it was made of.
    pub(crate) progid: String,
}

/// The pair that the bridge of the guest carries for a value of the script.
#[cfg(target_os = "linux")]
fn the_pair_of_a_value(value: &ahk::desktop::ComValue) -> Result<(String, String), String> {
    match value {
        ahk::desktop::ComValue::Number(number) => {
            if number.fract() == 0.0 && number.abs() < 2_147_483_648.0 {
                Ok(("int".to_string(), format!("{}", *number as i64)))
            } else {
                Ok(("dbl".to_string(), crate::raven::hex_of_double(*number)))
            }
        }
        ahk::desktop::ComValue::Text(text) => {
            Ok(("str".to_string(), crate::raven::hex_of_text(text)))
        }
        ahk::desktop::ComValue::Pointer(_) => Err(
            "the bridge of the guest does not carry an object as an argument of a call"
                .to_string(),
        ),
    }
}

/// The kind of a value that is an object that knows dispatch.
const THE_DISPATCH: i64 = 9;
/// The kind of a value that is an object that does not know dispatch.
const THE_UNKNOWN: i64 = 13;
/// The kind of a value that is a wide text.
const THE_BSTR: i64 = 8;
/// The kind of a value that is a number of four bytes.
const THE_I4: i64 = 3;
/// The kind of a value that is a number of eight bytes with a point.
const THE_R8: i64 = 5;
/// The kind of a value that is a yes or a no.
const THE_BOOL: i64 = 11;
/// The kind of a value that is a number of eight bytes.
const THE_I8: i64 = 20;
/// The handle that the first control of the session takes.
///
/// The handles of the controls of the session start above the numbers of
/// the windows of the listing, so that the handle of a control is never
/// the number of a window: the windows of the listing are numbered from
/// one.
const THE_FIRST_HANDLE_OF_A_CONTROL: i64 = 0x1000;

pub struct LabDesktop {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    keyboard: Option<Keyboard>,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pointer: Option<Pointer>,
    /// The window of the script, when the session has one.
    ///
    /// It is made by the helper of the window and lives as long as
    /// the desktop does.
    gui: Option<crate::gui::TheWindow>,
    /// The icon of the script, as the script spelled it.
    ///
    /// WHY it is kept: the box of a message is drawn by the helper of the
    /// window, and the icon of the box is the icon of the script.
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
    icon_of_the_script: Option<String>,
    /// The multi-window v1 GUI, ListView, TreeView, ImageList and StatusBar state.
    v1_gui: crate::v1_gui::V1GuiState,
    /// The menus of the script, and the id the next one takes.
    menus: Vec<LabMenu>,
    next_menu: u64,
    /// The id of the menu attached to the tray icon of the script.
    tray_menu: Option<u64>,
    /// The objects of the bus and the values of the COM that the tree
    /// made (the object model of the box).
    ///
    /// The handle of either is the place of it in this list, plus one.
    com_things: Vec<ComThing>,
    /// Reference counts parallel to `com_things` (`ObjAddRef` / `ObjRelease`).
    com_refs: Vec<u64>,
    /// Active D-Bus signal monitors created by `ComObjConnect`.
    com_monitors: Vec<ComMonitor>,
    /// Queued D-Bus signal events drained by `com_events_are_taken`.
    com_events: std::sync::Arc<std::sync::Mutex<Vec<ahk::desktop::ComEvent>>>,
    screen: Option<(i64, i64)>,
    notes: Vec<String>,
    /// The files that are open. A handle is the place of the file in
    /// this list, and a closed file is a hole in it.
    pub(crate) files: Vec<Option<std::fs::File>>,
    /// The directory where the run started.
    ///
    /// It is read when the desktop is made, and it is kept: a script that
    /// changes the working directory does not change this one.
    pub(crate) initial_working_dir: Option<String>,
    /// The pictures that are loaded. The number that identifies one is
    /// the place of the picture in this list.
    pub(crate) pictures: Vec<crate::pictures::Picture>,
    /// The libraries that are loaded. A library is loaded once and
    /// kept: a script that calls the same library twice does not load
    /// it twice.
    libraries: Libraries,
    /// The raven, when a library of Windows has been asked for. The
    /// raven is a process of its own, and it is started with the first
    /// call and lives until the desktop is dropped.
    ///
    /// The raven has two guests: one of the sixty-four bits and one of
    /// the thirty-two, and the second is only started when the library
    /// is not in the folder of the first.
    ///
    /// It is only here on the box: on Windows the machine is the
    /// Windows, and there is no raven to ask.
    #[cfg(target_os = "linux")]
    raven: Option<crate::raven::Guests>,
    /// Windows DLLs preloaded via `#DllLoad` on Linux so bare `DllCall`
    /// names can resolve exported functions from them.
    #[cfg(target_os = "linux")]
    preloaded_windows_dlls: Vec<String>,
    /// The program of the tray of the session, and the pipes of it.
    ///
    /// It is started with the first icon of the script and lives as long as
    /// the desktop does. The answers of the helper are read on a thread of
    /// their own, so that the wait for one of them is bounded: a helper that
    /// stops answering is a failure with a reason, and not a hang.
    #[cfg(target_os = "linux")]
    tray: Option<(
        std::process::Child,
        std::process::ChildStdin,
        std::sync::mpsc::Receiver<String>,
    )>,
    /// The client of the compositor, when the session is Wayland. It is
    /// opened with the first question about the windows and kept: the
    /// connection to the compositor is worth keeping.
    #[cfg(target_os = "linux")]
    wayland: Option<crate::wayland::Client>,
    /// The machine of the Mac: the source of its events, the keys the script
    /// holds down and the displays it has. It is opened with the first
    /// question about the keyboard, the pointer or the screen, and dropped
    /// with the desktop, letting go of everything the script held.
    #[cfg(target_os = "macos")]
    mac: Option<crate::macos::desktop::TheMachine>,
    /// The hotkeys of the script on a Mac: the registrations of Carbon and
    /// the queue of the events. It is made with the first hotkey of the
    /// script and dropped with the desktop, taking every hotkey away from
    /// the system.
    #[cfg(target_os = "macos")]
    mac_hotkeys: Option<crate::macos::hotkeys::TheHotkeys>,
    /// The controls of the windows of the session that the runtime has
    /// named, and the handle of each of them.
    ///
    /// The bus of the accessibility has no handle of its own: the node of a
    /// control is what names it, and the runtime keeps the node of every
    /// handle it gives.
    atspi_controls: Vec<TheControl>,
    /// The controls of the windows of another program that the runtime has
    /// named, and the handle of each of them.
    ///
    /// The Accessibility of a Mac has no handle of its own: the handle of a
    /// control is a number of the runtime, and the runtime keeps the
    /// window and the place of the control in it, so that the control can
    /// be found again.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    mac_controls: Vec<TheMacControl>,
    /// The handle that the next control of the session takes.
    ///
    /// The handles of the controls start above the numbers of the windows
    /// of the listing, so that the handle of a control is never the number
    /// of a window.
    next_control_handle: i64,
    /// The program that draws tooltips, which is NOT the window of a `Gui`.
    ///
    /// `ToolTip` of v2 works with no window of the script at all, so the helper
    /// that draws it is a process of its own. Keeping it apart from `gui` is what
    /// lets a script show a tooltip and then make a `Gui` without being told
    /// that a window is already there.
    tooltip: Option<crate::gui::TheWindow>,
    /// Optional pointer confinement rectangle `(left, top, right, bottom)` for `ClipCursor`.
    cursor_clip: Option<(i64, i64, i64, i64)>,
    /// Script-owned window flags kept in sync with the GTK helper.
    gui_always_on_top: bool,
    gui_enabled: bool,
    gui_caption: bool,
    gui_resize: bool,
    gui_trans_color: String,
    /// v2.1 `Gui` `+DPIResize` state, cue texts per control ClassNN, and
    /// registered window/control `OnMessage` handlers.
    gui_dpi_resize: bool,
    gui_cues: Vec<(String, String)>,
    gui_message_handlers: Vec<(String, i64, String)>,
    /// Live Linux `InputHook` state (`/dev/input/eventN` evdev reader).
    #[cfg(not(target_os = "macos"))]
    input_hook: crate::hotkeys::LinuxInputHook,
    /// Exclusive Linux `evdev` blocker for `BlockInput("On")` / `BlockInput("Off")`.
    #[cfg(not(target_os = "macos"))]
    input_blocker: crate::hotkeys::LinuxInputBlocker,
    /// Live macOS `InputHook` state (`CGEventTap`).
    #[cfg(target_os = "macos")]
    mac_input_hook: crate::macos::hotkeys::MacInputHook,
    /// Stored `RunAs(User, Password, Domain)` credentials for Unix `sudo`/`su`.
    run_as_creds: Option<(String, String)>,
    /// Message numbers registered via `OnMessage` and queued posted messages.
    watched_messages: Vec<i64>,
    message_queue: Vec<(i64, i64, i64)>,
    /// The endpoint of the `Script` messaging of the ks dialect, when the
    /// run listens: the socket of this script in the folder of the user.
    script_endpoint: Option<crate::script_endpoint::Endpoint>,
    /// Set when the Linux StatusNotifier tray helper emits `"tray-exit"`.
    tray_exit_asked: bool,
    /// Persistent `AlwaysOn`/`AlwaysOff` lock state overrides (`SetCapsLockState`/`SetNumLockState`/`SetScrollLockState`).
    lock_always: std::collections::BTreeMap<String, bool>,
}

impl Default for LabDesktop {
    fn default() -> Self {
        Self::new()
    }
}

impl LabDesktop {
    /// The title of the window of an identifier.
    fn the_title_of_the_window(&mut self, id: &str) -> Result<Option<String>, String> {
        let windows = ahk::desktop::WindowsRead::windows(self)?;
        Ok(windows
            .iter()
            .find(|window| window.id.to_string() == id)
            .map(|window| window.title.clone()))
    }

    /// The window of an identifier, with the process that made it.
    ///
    /// WHY the whole window and not only its title: the process of a window
    /// is what the Accessibility of a Mac asks for, and the listing is
    /// where the process of a window is.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn the_window_of_the_id(&mut self, id: &str) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        let windows = ahk::desktop::WindowsRead::windows(self)?;
        Ok(windows
            .iter()
            .find(|window| window.id.to_string() == id)
            .cloned())
    }

    /// The handle of a control of the session, and the node it names.
    ///
    /// The handle of a control that the runtime has already named is the
    /// one it had: the node of a control is what names it, and the node of
    /// a control that is not there yet takes a new handle.
    fn the_handle_of_the_control(
        &mut self,
        parent: crate::atspi::Node,
        node: crate::atspi::Node,
    ) -> i64 {
        if let Some(found) = self.atspi_controls.iter().find(|known| known.node == node) {
            return found.handle;
        }
        let handle = self.next_control_handle;
        self.next_control_handle += 1;
        self.atspi_controls.push(TheControl { handle, node, parent });
        handle
    }

    // ---- the_x_ids_in
    /// The ids of a window list of the X server.
    ///
    /// Measured on the VM of the matrix: `xprop -root
    /// _NET_CLIENT_LIST` answers `_NET_CLIENT_LIST(WINDOW): window id #
    /// 0xa0000c, 0x80000c, 0xc0000c`, and `_NET_ACTIVE_WINDOW` answers one
    /// id -- or `window id # 0x0` when no window of the server has the
    /// focus, and the zero is not a window. The ids are the ones of the X
    /// server, and they are the ids the tree answers for the windows of an
    /// X11 session: they are stable while the window lives, which a place
    /// in the stacking order is not.
    ///
    /// WHY the attribute: the windows of a Mac come from the listing of
    /// CoreGraphics, and the ids of the X server are not read there.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_x_ids_in(text: &str) -> Vec<i64> {
        let Some((_, after)) = text.split_once('#') else {
            return Vec::new();
        };
        after
            .split(',')
            .filter_map(|id| {
                let id = id.trim().trim_start_matches("0x");
                i64::from_str_radix(id, 16).ok().filter(|id| *id != 0)
            })
            .collect()
    }

    // ---- x11_windows
    /// The windows of an X11 session: the client list of the X server, the
    /// title of each window and the one that has the focus.
    ///
    /// WHY the attribute: the windows of a Mac come from the listing of
    /// CoreGraphics, and the client list of the X server is not read there.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn x11_windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let Some(display) = x_display() else {
            return Err(no_window_list_reason());
        };
        let listing = self.run(
            &format!("DISPLAY={display} xprop -root _NET_CLIENT_LIST 2>/dev/null || true"),
            "",
        )?;
        let ids = Self::the_x_ids_in(&listing.1);
        let active = self.run(
            &format!("DISPLAY={display} xprop -root _NET_ACTIVE_WINDOW 2>/dev/null || true"),
            "",
        )?;
        let active_id = Self::the_x_ids_in(&active.1).first().copied().unwrap_or(0);
        let mut windows = Vec::new();
        for id in ids {
            let output = self.run(
                &format!(
                    "DISPLAY={display} xprop -id {id} _NET_WM_NAME WM_NAME 2>/dev/null || true"
                ),
                "",
            )?;
            let title = output
                .1
                .lines()
                .filter_map(|line| line.split_once(" = "))
                .map(|(_, value)| value.trim().trim_matches('"').to_string())
                .find(|value| !value.is_empty())
                .unwrap_or_default();
            windows.push(ahk::desktop::WindowInfo {
                id,
                title,
                class: String::new(),
                active: id == active_id,
                exe: String::new(),
                pid: 0,
                text: String::new(),
            });
        }
        Ok(windows)
    }

    // ---- gui_title_is

    /// The long name of the device that the mixer chose for a kind.
    ///
    /// The mixer publishes the name of every device and a description that
    /// is longer; the description is the one that v2 would answer for the
    /// device of Windows.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_description_of(&mut self, kind: &str, which: &str) -> Result<String, String> {
        let chosen = self.pactl(&[which])?.trim().to_string();
        if chosen.is_empty() {
            return Ok(String::new());
        }
        let listing = self.pactl(&["list", kind])?;
        // The mixer lists the name of a device and its description, and the
        // description comes after the name: the answer is the description of
        // the device whose name is the one that was chosen.
        let mut matched = false;
        for line in listing.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            match key.trim() {
                "Name" => matched = value.trim() == chosen,
                "Description" if matched => {
                    return Ok(value.trim().to_string());
                }
                _ => {}
            }
        }
        Ok(chosen)
    }
    /// Whether the title names the window the script made.
    fn gui_title_is(&mut self, title: &str) -> bool {
        if title.is_empty() {
            return true;
        }
        let command = "{\"op\": \"title\"}".to_string();
        match self.the_gui_says(&command) {
            Ok(said) => the_text_in(&said, "\"title\": ")
                .map(|t| t.eq_ignore_ascii_case(title))
                .unwrap_or(false),
            Err(_) => false,
        }
    }

    /// The handle of a control of the window of another program.
    ///
    /// The handle of a control that the runtime has already named is the
    /// one it had: the window and the place of the control in it are what
    /// names it, and a control that is not there yet takes a new handle.
    #[cfg(target_os = "macos")]
    fn the_handle_of_the_mac_control(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        index: usize,
    ) -> i64 {
        if let Some(found) = self.mac_controls.iter().find(|known| {
            known.pid == window.pid && known.title == window.title && known.index == index
        }) {
            return found.handle;
        }
        let handle = THE_FIRST_HANDLE_OF_A_CONTROL + self.mac_controls.len() as i64;
        self.mac_controls.push(TheMacControl {
            handle,
            pid: window.pid,
            title: window.title.clone(),
            index,
        });
        handle
    }

    // ---- own_control_text
    /// The text of a control of the script's own window.
    fn own_control_text(&mut self, control: &str) -> Result<ahk::desktop::ControlAnswer, String> {
        let number = match self.own_control_number(control) {
            Ok(number) => number,
            Err(_) => return Ok(ahk::desktop::ControlAnswer::NoSuchControl),
        };
        let said = self.the_gui_says(&format!("{{\"op\": \"value\", \"id\": {}}}", number))?;
        Ok(ahk::desktop::ControlAnswer::Found(
            the_text_in(&said, "\"value\": ").unwrap_or_default(),
        ))
    }

    // ---- own_control_send_text
    /// Put text into a control of the script's own window, at its cursor.
    fn own_control_send_text(
        &mut self,
        control: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        let number = match self.own_control_number(control) {
            Ok(number) => number,
            Err(_) => return Ok(ahk::desktop::ControlEdit::NoSuchControl),
        };
        let command = format!(
            "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        );
        match self.the_gui_says(&command) {
            Ok(_) => Ok(ahk::desktop::ControlEdit::Done),
            Err(reason) if reason.contains("is not an edit") => {
                Ok(ahk::desktop::ControlEdit::NoSuchControl)
            }
            Err(reason) => Err(reason),
        }
    }

    // ---- own_control_number
    /// The number of a control of the script's own window, from its `ClassNN`.
    fn own_control_number(&mut self, control: &str) -> Result<i64, String> {
        let command = format!("{{\"op\": \"resolve\", \"classnn\": {}}}", quoted(control));
        let said = self.the_gui_says(&command)?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the window of the script has no control named {control}"))
    }

    /// A desktop that has not yet opened anything.
    pub fn new() -> Self {
        // The number of the thread that started the process is read here,
        // on the thread that makes the desktop, so that a worker of the run
        // cannot be the first one to ask for it.
        #[cfg(target_os = "linux")]
        let _ = the_main_thread_id();
        Self {
            tooltip: None,
            keyboard: None,
            pointer: None,
            gui: None,
        icon_of_the_script: None,
            v1_gui: crate::v1_gui::V1GuiState::new(),
            menus: Vec::new(),
            next_menu: 1,
            tray_menu: None,
            com_things: Vec::new(),
            com_refs: Vec::new(),
            com_monitors: Vec::new(),
            com_events: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            screen: None,
            notes: Vec::new(),
            files: Vec::new(),
            pictures: Vec::new(),
            initial_working_dir: std::env::current_dir()
                .ok()
                .map(|path| path.to_string_lossy().to_string()),
            libraries: Libraries::new(),
            #[cfg(target_os = "linux")]
            raven: None,
            #[cfg(target_os = "linux")]
            preloaded_windows_dlls: Vec::new(),
            #[cfg(target_os = "linux")]
            tray: None,
            #[cfg(target_os = "linux")]
            wayland: None,
            #[cfg(target_os = "macos")]
            mac: None,
            #[cfg(target_os = "macos")]
            mac_hotkeys: None,
            atspi_controls: Vec::new(),
            mac_controls: Vec::new(),
            next_control_handle: THE_FIRST_HANDLE_OF_A_CONTROL,
            cursor_clip: None,
            gui_always_on_top: false,
            gui_enabled: true,
            gui_caption: true,
            gui_resize: false,
            gui_trans_color: String::new(),
            gui_dpi_resize: false,
            gui_cues: Vec::new(),
            gui_message_handlers: Vec::new(),
            #[cfg(not(target_os = "macos"))]
            input_hook: crate::hotkeys::LinuxInputHook::new(),
            #[cfg(not(target_os = "macos"))]
            input_blocker: crate::hotkeys::LinuxInputBlocker::new(),
            #[cfg(target_os = "macos")]
            mac_input_hook: crate::macos::hotkeys::MacInputHook::new(),
            run_as_creds: None,
            watched_messages: Vec::new(),
            message_queue: Vec::new(),
            script_endpoint: None,
            tray_exit_asked: false,
            lock_always: std::collections::BTreeMap::new(),
        }
    }

    /// The machine of the Mac, opened with the first question about its
    /// events or its displays.
    #[cfg(target_os = "macos")]
    fn mac(&mut self) -> Result<&mut crate::macos::desktop::TheMachine, String> {
        if self.mac.is_none() {
            self.mac = Some(crate::macos::desktop::TheMachine::new()?);
        }
        Ok(self.mac.as_mut().expect("the machine of the Mac is there"))
    }

    /// The hotkeys of the Mac, made with the first one the script registers.
    #[cfg(target_os = "macos")]
    fn mac_hotkeys(&mut self) -> Result<&mut crate::macos::hotkeys::TheHotkeys, String> {
        if self.mac_hotkeys.is_none() {
            self.mac_hotkeys = Some(crate::macos::hotkeys::TheHotkeys::new()?);
        }
        Ok(self.mac_hotkeys.as_mut().expect("the hotkeys of the Mac are there"))
    }

    /// Clamp pointer coordinates to `cursor_clip` when `ClipCursor` is active.
    fn clamp_pointer(&self, x: i64, y: i64) -> (i64, i64) {
        if let Some((left, top, right, bottom)) = self.cursor_clip {
            let max_x = right.max(left);
            let max_y = bottom.max(top);
            (x.clamp(left, max_x), y.clamp(top, max_y))
        } else {
            (x, y)
        }
    }

    /// Clamp a place of the pointer, when there is one.
    ///
    /// WHY the rectangle is applied on a Mac too: `ClipCursor` confines the
    /// pointer, and a host that answers "done" and lets the pointer walk
    /// out of the rectangle is lying.
    ///
    /// WHY the attribute: the places of the other hosts are clamped one by
    /// one, and this one is the place of the Mac.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn clamp_the_place(&self, x: Option<i64>, y: Option<i64>) -> (Option<i64>, Option<i64>) {
        match (x, y) {
            (Some(x), Some(y)) => {
                let (x, y) = self.clamp_pointer(x, y);
                (Some(x), Some(y))
            }
            other => other,
        }
    }

    /// Whether `window` refers to the script's own GTK GUI window.
    fn is_own_gui_window(&mut self, window: &ahk::desktop::WindowInfo) -> bool {
        if self.gui.is_none() {
            return false;
        }
        if window.id == 1 {
            return true;
        }
        if let Ok(own_title) = ahk::desktop::WindowsChange::gui_title(self, 1, None)
            && !own_title.is_empty() && own_title == window.title {
                return true;
            }
        false
    }

    /// Whether a WinTitle specification refers to the script's own GTK GUI window.
    fn title_names_own_gui(&mut self, title: &str) -> bool {
        if self.gui.is_none() {
            return false;
        }
        let trimmed = title.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("ahk_id 1") {
            return true;
        }
        if let Ok(own_title) = ahk::desktop::WindowsChange::gui_title(self, 1, None)
            && !own_title.is_empty() && own_title.starts_with(trimmed) {
                return true;
            }
        false
    }

    /// The notes so far: the places where the box was not what the script
    /// assumed.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The menu of the script with this id, mutably.
    fn the_menu_mut(&mut self, id: u64) -> Result<&mut LabMenu, String> {
        self.menus
            .iter_mut()
            .find(|menu| menu.id == id)
            .ok_or_else(|| format!("the menu {id} is not there"))
    }

    /// The uinput keyboard, opened on first use.
    ///
    /// The device is created once and kept open: closing the fd destroys
    /// it, and the compositor needs a moment to enumerate a new one.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn keyboard(&mut self) -> Result<&mut Keyboard, BoxError> {
        if self.keyboard.is_none() {
            let codes = announced_codes();
            let keyboard = Keyboard::open(codes)?;
            std::thread::sleep(ENUMERATION_WAIT);
            self.notes
                .push("opened a uinput keyboard for the keys".to_string());
            self.keyboard = Some(keyboard);
        }
        Ok(self.keyboard.as_mut().expect("just opened"))
    }

    /// The absolute pointer, opened on first use.
    ///
    /// The screen size is needed before the device is created, because the
    /// absolute axes are told the range they cover.
    ///
    /// The wait after the creation is the same one the keyboard has: the
    /// compositor enumerates a new device through udev, and a click that
    /// arrives before the enumeration is a click that lands nowhere.
    /// Measured on the lab box: the click is delivered once the device is
    /// in the seat, and lost before that.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn pointer(&mut self) -> Result<&mut Pointer, BoxError> {
        if self.pointer.is_none() {
            let (width, height) = self.screen_size()?;
            let pointer = Pointer::open(width, height)?;
            std::thread::sleep(ENUMERATION_WAIT);
            self.notes.push(format!(
                "opened an absolute pointer for the mouse ({width}x{height})"
            ));
            self.pointer = Some(pointer);
        }
        Ok(self.pointer.as_mut().expect("just opened"))
    }

    /// The size of the screen.
    ///
    /// It is read from a full-screen capture: the compositor draws the
    /// frame, and the frame knows how big it is. It is measured once and
    /// kept.
    ///
    /// WHY the Mac is not read from the capture: the capture of a Mac is
    /// in pixels and the monitors of a Mac are in points, and a Retina
    /// Mac has twice the pixels of the points it draws. The size of the
    /// screen of a Mac comes from CoreGraphics, the same place as the
    /// monitors, so the two agree.
    pub fn screen_size(&mut self) -> Result<(i64, i64), BoxError> {
        if let Some(size) = self.screen {
            return Ok(size);
        }
        #[cfg(target_os = "macos")]
        {
            let size = crate::macos::screen::screen_size()
                .map_err(BoxError::Failed)?;
            self.screen = Some(size);
            Ok(size)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let path = PathBuf::from(format!("/tmp/ahk-size-{}.png", millis()));
            linux_capture_screen(&path, None).map_err(BoxError::Failed)?;
            let size = image_size(&path)
                .ok_or_else(|| BoxError::Failed("the capture has no size".into()))?;
            let _ = std::fs::remove_file(&path);
            self.screen = Some(size);
            Ok(size)
        }
    }

    /// Pin the graphical session's environment, and say what it found.
    ///
    /// Over SSH the display variables are empty, and `grim` refuses to run
    /// without them ("failed to create display"). The Wayland socket is
    /// listed in the runtime directory of the user, and the directory is
    /// `/run/user/<uid>`, so both can be found without asking anybody.
    pub fn ensure_session_env(&mut self) {
        let has_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        if has_wayland {
            return;
        }
        let session_is_x11 = std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.trim().eq_ignore_ascii_case("x11"))
            .unwrap_or(false);
        let has_x11_display = std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        // X11 sessions do not run a Wayland compositor socket; avoid polluting
        // every run report with "no wayland socket in /run/user/<uid>".
        if session_is_x11 {
            return;
        }
        let Some(uid) = uid() else {
            if !has_x11_display {
                self.notes.push(
                    "no uid on this platform; the session environment is unknown".to_string(),
                );
            }
            return;
        };
        let runtime_dir = match std::env::var("XDG_RUNTIME_DIR") {
            Ok(dir) if !dir.trim().is_empty() => dir,
            _ => {
                let dir = format!("/run/user/{uid}");
                unsafe { std::env::set_var("XDG_RUNTIME_DIR", &dir) };
                dir
            }
        };
        let Ok(entries) = std::fs::read_dir(&runtime_dir) else {
            if !has_x11_display {
                self.notes.push(format!("cannot list {runtime_dir}"));
            }
            return;
        };
        let mut found = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("wayland-") && !name.ends_with(".lock") {
                unsafe { std::env::set_var("WAYLAND_DISPLAY", &name) };
                self.notes.push(format!(
                    "WAYLAND_DISPLAY={name} (XDG_RUNTIME_DIR={runtime_dir})"
                ));
                found = true;
                break;
            }
        }
        if !found && !has_x11_display {
            self.notes
                .push(format!("no wayland socket in {runtime_dir}"));
        }
    }

    /// Build the JSON payload shared by the macOS/GTK modal message dialog helpers.
    fn the_message_command(
        &self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> String {
        let icon = self.icon_of_the_script.clone().unwrap_or_default();
        let buttons = the_buttons_of_the_box(options);
        let style = the_icon_style_of_the_box(options);
        let timeout_field = match timeout {
            Some(seconds) if seconds > 0.0 => format!(", \"timeout\": {seconds}"),
            _ => String::new(),
        };
        format!(
            "{{\"op\": \"message\", \"text\": {}, \"title\": {}, \"buttons\": [{}], \"default\": {}, \"icon\": {}, \"style\": {}{}}}",
            quoted(text),
            quoted(title),
            buttons
                .iter()
                .map(|name| quoted(name))
                .collect::<Vec<String>>()
                .join(", "),
            quoted(the_default_button_of_the_box(options)),
            quoted(&icon),
            quoted(style),
            timeout_field,
        )
    }

    /// Open `self.gui` if needed and execute a blocking modal `MsgBox` helper command.
    fn msg_box_via_gui_helper(&mut self, command: &str) -> Result<String, String> {
        if self.gui.is_none() {
            let window = if ahk::dialogs::the_gui_is_headless() {
                crate::gui::TheWindow::open_headless()
            } else {
                let helper = the_helper_of_the_window()?;
                crate::gui::TheWindow::open(&helper)?
            };
            self.gui = Some(window);
        }
        let answer = match self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?
            .send_blocking(command)
        {
            Ok(answer) => answer,
            Err(error) => {
                // Drop broken helper transport (for example missing `python3-gi`)
                // so future GUI or dialog operations do not reuse a dead pipe.
                self.gui = None;
                return Err(error);
            }
        };
        if !answer.contains("\"ok\": true") {
            return Err(format!("the box of the machine refused: {answer}"));
        }
        the_text_in(&answer, "\"button\": ").ok_or_else(|| {
            format!("the box of the machine answered in a shape the tree cannot read: {answer}")
        })
    }

    /// The call of a function of a library of Windows.
    ///
    /// The raven is the Windows of this box: it is a program that
    /// emulates one, and it runs the helper that does the call. It
    /// starts with the first call and lives until the desktop is
    /// dropped, because a program of its own is not cheap to start.
    #[cfg(target_os = "linux")]
    fn ensure_raven(&mut self) -> Result<&mut crate::raven::Guests, NativeFailure> {
        if self.raven.is_none() {
            let paths = crate::raven::Paths::discover().ok_or_else(|| {
                NativeFailure::invalid(
                    "this box has no raven: the libraries of Windows cannot be called.",
                )
            })?;
            self.raven = Some(crate::raven::Guests::new(paths));
        }
        Ok(self.raven.as_mut().expect("just made"))
    }

    #[cfg(target_os = "linux")]
    fn windows(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        // The APIs the box answers by itself never reach the guest: their
        // answer is a fact of the Linux machine, or a computation.
        if let Some(answer) = crate::windows_api::the_call_is_answered(call) {
            return answer;
        }
        if crate::windows_api::the_call_is_a_table_of_handles(call) {
            return self.the_handles_are_answered(call);
        }
        self.the_guest_answers(call)
    }

    /// The call of a function of a library of Windows by the guest of the
    /// box (the raven, or Wine).
    #[cfg(target_os = "linux")]
    fn the_guest_answers(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        let guests = self.ensure_raven()?;
        let answer = guests.call(call);
        if answer.is_ok()
            && let Some(code) = guests.last_error() {
                crate::errors::set_last_error(i64::from(code));
            }
        // The notes of the guests: the raven that was started, and the
        // one of the thirty-two bits.
        for note in guests.take_notes() {
            self.notes.push(note);
        }
        answer
    }

    /// The two tables of handles of `NtQuerySystemInformation`, answered
    /// with the table of the guest.
    ///
    /// The guest answers the length it needs as zero when the buffer is too
    /// small, and a script that grows its buffer by that length never
    /// leaves its loop (measured with the two scripts of the corpus of the
    /// box). The box asks the guest for the table with a block of its own,
    /// and answers the caller the length the table has: the buffer is too
    /// small and gets the length, or the table goes into it.
    #[cfg(target_os = "linux")]
    fn the_handles_are_answered(
        &mut self,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        // The block the box asks the guest for a table of handles with: it is
        // made once and it grows when the table of the guest is bigger than
        // it. A block for every question would be a quarter of a megabyte
        // for every turn of the loop of a script.
        thread_local! {
            static THE_ROOM_OF_THE_HANDLES: std::cell::RefCell<
                Option<ahk::runtime::SharedCell<Vec<u8>>>,
            > = const { std::cell::RefCell::new(None) };
        }
        let class = match &call.arguments[0].value {
            NativeValue::Integer(number) => *number,
            _ => 0,
        };
        let address = match &call.arguments[1].value {
            NativeValue::Integer(address) => *address,
            _ => 0,
        };
        let length = match &call.arguments[2].value {
            NativeValue::Integer(length) => (*length).max(0) as usize,
            _ => 0,
        };
        // The block of the question to the guest grows until the guest
        // answers a table: the guest answers the length it needs as zero
        // when its block is too small, so the length cannot be what grows
        // the block. A guest that never answers a table for this class is a
        // failure with the reason, and not a length of zero that would keep
        // a script in its loop.
        let mut room = 256 * 1024usize;
        let (need, table) = loop {
            let place = THE_ROOM_OF_THE_HANDLES.with(|held| {
                let mut held = held.borrow_mut();
                let bytes = held
                    .get_or_insert_with(|| ahk::runtime::SharedCell::new(vec![0u8; room]));
                if bytes.borrow().len() < room {
                    *bytes = ahk::runtime::SharedCell::new(vec![0u8; room]);
                }
                ahk::memory::the_address_of_a_buffer(&ahk::Value::Unset, bytes)
            });
            let mut question = NativeCall {
                library: call.library.clone(),
                function: call.function.clone(),
                convention: call.convention,
                returns: call.returns,
                arguments: vec![
                    NativeArg {
                        kind: NativeType::Int,
                        address: false,
                        value: NativeValue::Integer(class),
                    },
                    NativeArg {
                        kind: NativeType::Ptr,
                        address: false,
                        value: NativeValue::Integer(place),
                    },
                    NativeArg {
                        kind: NativeType::UInt,
                        address: false,
                        value: NativeValue::Integer(room as i64),
                    },
                    NativeArg {
                        kind: NativeType::UInt,
                        address: true,
                        value: NativeValue::Integer(0),
                    },
                    NativeArg {
                        kind: NativeType::UInt,
                        address: false,
                        value: NativeValue::Integer(0),
                    },
                ],
            };
            let answer = self.the_guest_answers(&mut question)?;
            let status = match answer.value {
                NativeValue::Integer(number) => number as u32,
                _ => u32::MAX,
            };
            if status == crate::windows_api::STATUS_SUCCESS {
                let need = match &question.arguments[3].value {
                    NativeValue::Bytes(bytes) if bytes.len() >= 4 => {
                        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
                    }
                    NativeValue::Integer(number) => (*number).max(0) as usize,
                    _ => 0,
                };
                let table = ahk::memory::snapshot_mirror_slice(place).unwrap_or_default();
                break (need.min(table.len()), table);
            }
            if room >= 8 * 1024 * 1024 {
                return Err(NativeFailure::invalid(&format!(
                    "the guest has no table of handles for the class {class}: it answered the status {status:#x}"
                )));
            }
            room *= 2;
        };
        // The table fits, or the buffer is too small and the length it needs
        // is the one of the table. A table of no handle is a table: the
        // caller gets the success, and not a length of zero.
        let status = if length >= need {
            crate::windows_api::the_table_is_written(address, &table[..need]);
            crate::windows_api::STATUS_SUCCESS
        } else {
            crate::windows_api::STATUS_INFO_LENGTH_MISMATCH
        };
        crate::windows_api::the_length_is_written(&mut call.arguments[3], need as i64);
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(status as i64),
        })
    }

    #[cfg(target_os = "linux")]
    fn windows_load(&mut self, name: &str) -> Result<(), String> {
        // A library the box answers by itself does not need a guest: the
        // calls it carries are answered here, and a call it does not carry
        // goes to the guest, which loads the library when it needs it.
        if crate::windows_api::the_library_is_carried(name) {
            if !self
                .preloaded_windows_dlls
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(name))
            {
                self.preloaded_windows_dlls.push(name.to_string());
            }
            return Ok(());
        }
        let guests = self.ensure_raven().map_err(|f| f.reason)?;
        let answer = guests.load_library(name).map_err(|f| f.reason);
        for note in guests.take_notes() {
            self.notes.push(note);
        }
        if answer.is_ok()
            && !self
                .preloaded_windows_dlls
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(name))
        {
            self.preloaded_windows_dlls.push(name.to_string());
        }
        answer
    }

    /// Send one command to the program that draws the windows of the script, and
    /// refuse when it says it did not do the thing.
    fn the_gui_says(&mut self, command: &str) -> Result<String, String> {
        let window = self
            .gui
            .as_mut()
            .ok_or("there is no window of the script")?;
        let answer = window.send(command)?;
        if !answer.contains("\"ok\": true") {
            return Err(format!("the window of the script refused: {answer}"));
        }
        Ok(answer)
    }

    /// A path of the Windows of the raven.
    ///
    /// The raven has a file system of its own, and the paths of it are
    /// the ones that its Windows says -- "C:\Windows" for the directory of
    /// the system, and "C:\Program Files" for the programs of the user.
    /// The block of the path is given to the callee and comes back with
    /// what the callee wrote in it.
    #[cfg(target_os = "linux")]
    fn a_path_of_the_windows(
        &mut self,
        library: &str,
        function: &str,
        arguments: Vec<NativeArg>,
        block: usize,
    ) -> Result<String, String> {
        let mut call = NativeCall {
            library: library.to_string(),
            function: function.to_string(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments,
        };
        self.windows(&mut call).map_err(|failure| failure.reason)?;
        // The block of the argument is the path that came back.
        let text = match &call.arguments[block].value {
            NativeValue::Bytes(bytes) => {
                let end = bytes
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(bytes.len());
                String::from_utf8_lossy(&bytes[..end]).into_owned()
            }
            _ => String::new(),
        };
        if text.is_empty() {
            return Err(format!("the raven said no path for {function}."));
        }
        Ok(text)
    }

    /// The directory of the Windows of the raven.
    #[cfg(target_os = "linux")]
    fn windows_directory(&mut self) -> Result<String, String> {
        self.a_path_of_the_windows(
            "kernel32",
            "GetWindowsDirectoryA",
            vec![
                NativeArg {
                    kind: NativeType::AStr,
                    address: true,
                    value: NativeValue::Bytes(vec![0u8; 260]),
                },
                NativeArg {
                    kind: NativeType::Int,
                    address: false,
                    value: NativeValue::Integer(260),
                },
            ],
            0,
        )
    }

    /// The directory of the programs of the user, in the Windows of the raven.    ///
    /// The shell of the Windows of the raven does not answer with the path
    /// of the folder of the programs (measured on the box:
    /// `SHGetFolderPathA` leaves the block empty), and the environment of
    /// the emulated system does: the program of the environment answers
    /// with the path of the folder of the programs.
    #[cfg(target_os = "linux")]
    fn program_files(&mut self) -> Result<String, String> {
        self.a_path_of_the_windows(
            "kernel32",
            "GetEnvironmentVariableA",
            vec![
                NativeArg {
                    kind: NativeType::AStr,
                    address: false,
                    value: NativeValue::Bytes(b"ProgramFiles\0".to_vec()),
                },
                NativeArg {
                    kind: NativeType::AStr,
                    address: true,
                    value: NativeValue::Bytes(vec![0u8; 260]),
                },
                NativeArg {
                    kind: NativeType::Int,
                    address: false,
                    value: NativeValue::Integer(260),
                },
            ],
            1,
        )
    }

    /// The icon of the script, in the tray of the session.
    ///
    /// The compositor of the box carries a watcher of the
    /// StatusNotifierItem, and the helper of the tray registers an item in
    /// it. The item lives as long as the helper does, and the helper lives
    /// as long as the desktop does.
    ///
    /// The answer of the helper is read and understood: the answer of the
    /// start is the answer of an item that the watcher holds, and a helper
    /// that did not register is a failure with the reason of the helper.
    #[cfg(target_os = "linux")]
    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        if self.tray.is_none() {
            let program = the_helper_of_the_tray()?;
            let mut child = Command::new("python3")
                .arg(&program)
                .env("AHK_EVENTS_FILE", the_events_of_the_window())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|error| format!("the tray of the session did not start: {error}"))?;
            let input = child.stdin.take().ok_or("the tray takes no input")?;
            let output = child.stdout.take().ok_or("the tray has no output")?;
            self.tray = Some((child, input, the_answers_of_the_tray(output)));
            let answer = self.the_answer_of_the_tray()?;
            the_tray_took(&answer)?;
        }
        let command = format!("{{\"op\": \"icon\", \"name\": {}}}\n", quoted(name));
        {
            let Some((_, input, _)) = self.tray.as_mut() else {
                return Err("the tray of the session is not there".to_string());
            };
            input.write_all(command.as_bytes()).map_err(|error| {
                format!("the tray of the session did not take the icon: {error}")
            })?;
            input.flush().map_err(|error| {
                format!("the tray of the session did not take the icon: {error}")
            })?;
        }
        let answer = self.the_answer_of_the_tray()?;
        the_tray_took(&answer)
    }

    /// The answer of the helper of the tray, read with a bound.
    ///
    /// The wait is bounded: the helper of the tray is a program of the
    /// machine, and a program that stops answering is a failure with a
    /// reason and not a hang of the runtime.
    #[cfg(target_os = "linux")]
    fn the_answer_of_the_tray(&mut self) -> Result<String, String> {
        let Some((_, _, answers)) = self.tray.as_mut() else {
            return Err("the tray of the session is not there".to_string());
        };
        let answer = answers
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| "the tray of the session stopped answering".to_string())?;
        if answer.is_empty() {
            return Err("the tray of the session ended before it answered".to_string());
        }
        Ok(answer)
    }

    /// The persistent icon of the script in the tray of the session.
    ///
    /// The helper of the tray registers the item of the script, and the
    /// menu of it carries Exit. The click on Exit is written to the file
    /// of the events, where the run reads it.
    #[cfg(target_os = "linux")]
    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        self.tray_set_icon("application-x-executable")
    }

    /// The icon of the tray of the script is taken away: the helper is
    /// told to quit, and the item of it leaves the watcher.
    #[cfg(target_os = "linux")]
    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        if let Some((_, input, _)) = self.tray.as_mut() {
            let _ = input.write_all(b"{\"op\": \"quit\"}\n");
            let _ = input.flush();
        }
        Ok(())
    }
}

/// The codes the device announces.
///
/// The list is the one the real keyboard of this box announces -- the
/// `AT Translated Set 2 keyboard`, read out of
/// `/proc/bus/input/devices`: 112 codes, from `KEY_ESC` to
/// `KEY_MENU`.
///
/// The list matters more than it looks. A device that announces codes a
/// real keyboard does not have -- the whole range up to 255 was tried --
/// makes libinput build a keymap it cannot use: the key events arrive,
/// libinput reports them with the key code `-1`, and a client that gets
/// a key with no code cannot use it. The keys arrive at the compositor
/// and stop there. With the real keyboard's list, the same events carry
/// a key code.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn announced_codes() -> Vec<u16> {
    vec![
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48,
        49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 70, 71, 72,
        73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 89, 90, 91, 92, 93, 94, 95, 96,
        97, 98, 99, 100, 101, 102, 108, 109, 119, 120, 121, 122, 123, 124, 125, 126, 127, 130,
    ]
}

/// The uid of this process, when the platform has one.
fn uid() -> Option<u32> {
    #[cfg(unix)]
    {
        Some(crate::sys::getuid())
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Quote a value for the shell.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
fn shell_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '$' => out.push_str("\\$"),
            '`' => out.push_str("\\`"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// The pause between two readings of the table of the processes.
///
/// The table is read twenty times a second: a change is seen quickly, and the
/// loop costs the machine almost nothing while it waits.
#[cfg(target_os = "linux")]
fn pause_before_the_next_look() {
    std::thread::sleep(Duration::from_millis(20));
}

impl ahk::desktop::Desktop for LabDesktop {}

/// The command that reads the clipboard of an X11 session.
///
/// `xclip` is the one that is usually there, and `xsel` is the other.
/// Neither of them is on the box, and the reason is said when the
/// clipboard of an X11 session is asked.
#[cfg_attr(target_os = "macos", allow(dead_code))]
const X11_CLIPBOARD_READ: &str = "if command -v xclip > /dev/null 2>&1; then xclip -selection clipboard -out; elif command -v xsel > /dev/null 2>&1; then xsel --clipboard --output; else echo 'neither xclip nor xsel is installed on this machine' >&2; exit 127; fi";

/// The command that puts a text on the clipboard of an X11 session.
#[cfg_attr(target_os = "macos", allow(dead_code))]
const X11_CLIPBOARD_WRITE: &str = "if command -v xclip > /dev/null 2>&1; then xclip -selection clipboard; elif command -v xsel > /dev/null 2>&1; then xsel --clipboard --input; else echo 'neither xclip nor xsel is installed on this machine' >&2; exit 127; fi";

impl ahk::desktop::Clipboard for LabDesktop {
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        let wanted = size.max(0) as usize;
        if wanted == 0 {
            return Ok(Vec::new());
        }
        // If a Windows guest (raven/Wine) is running, check its address space
        // first for pointers allocated by Win32 calls (e.g. DnsQuery_W,
        // NetGroupEnum, UuidToStringW, GetAddrInfoW).
        #[cfg(target_os = "linux")]
        if let Some(guests) = self.raven.as_mut()
            && let Some(bytes) = guests.read_memory(address as u64, wanted) {
                return Ok(bytes);
            }
        // The memory of the process itself: the way the bytes of the
        // clipboard of the process are read on this box. The module of the
        // memory is the one that knows the way of each machine: `/proc`
        // on Linux, the Mach calls on macOS, the pages of the process on
        // Windows.
        crate::native::memory::read(address as u64, wanted)
            .ok_or_else(|| "the memory at the address was not read.".to_string())
    }
    fn clipboard_read(&mut self) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            self.macos_clipboard_read()
        }
        #[cfg(not(target_os = "macos"))]
        {
            // The session of the box is Wayland, and the compositor holds the
            // clipboard.
            if wayland_session() {
                self.wayland_clipboard_read()
            } else {
                self.x11_clipboard_read()
            }
        }
    }

    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            self.macos_clipboard_write(text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            if wayland_session() {
                self.wayland_clipboard_write(text)
            } else {
                self.x11_clipboard_write(text)
            }
        }
    }

    fn clipboard_read_all(&mut self) -> Result<Vec<u8>, String> {
        // The clipboard of a Linux session carries text targets; the "all
        // formats" dump is the bytes of that text (the serialized CF_* dump
        // is a Windows thing).
        Ok(self.clipboard_read()?.into_bytes())
    }

    fn clipboard_write_all(&mut self, data: &[u8]) -> Result<(), String> {
        let text = String::from_utf8_lossy(data);
        self.clipboard_write(&text)?;
        Ok(())
    }
}

impl LabDesktop {
    /// The text on the clipboard of a Mac.
    ///
    /// The clipboard of a Mac is the pasteboard of the machine, and the tool
    /// of the system reads it: `pbpaste` for the text. The pasteboard that
    /// no application owns is an empty clipboard, and not a failure.
    #[cfg(target_os = "macos")]
    fn macos_clipboard_read(&mut self) -> Result<String, String> {
        let output = Command::new("pbpaste")
            .output()
            .map_err(|error| format!("the clipboard of the machine could not be read: {error}"))?;
        if !output.status.success() {
            let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if reason.is_empty() {
                "the clipboard of the machine could not be read: pbpaste failed".to_string()
            } else {
                format!("the clipboard of the machine could not be read: {reason}")
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Put a text on the clipboard of a Mac.
    ///
    /// The tool of the system is `pbcopy`, and it reads the text on its
    /// standard input.
    #[cfg(target_os = "macos")]
    fn macos_clipboard_write(&mut self, text: &str) -> Result<String, String> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                format!("the clipboard of the machine could not be written: {error}")
            })?;
        let mut input = child
            .stdin
            .take()
            .ok_or("the tool of the clipboard takes no input")?;
        input
            .write_all(text.as_bytes())
            .map_err(|error| format!("the text did not go on the clipboard: {error}"))?;
        drop(input);
        let status = child.wait().map_err(|error| error.to_string())?;
        if !status.success() {
            let mut stderr = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = pipe.read_to_string(&mut stderr);
            }
            return Err(format!(
                "the text did not go on the clipboard: {}",
                stderr.trim()
            ));
        }
        Ok(format!("put {text:?} on the clipboard"))
    }

    #[cfg(not(target_os = "macos"))]
    fn wayland_clipboard_read(&mut self) -> Result<String, String> {
        let mut saw_not_found = false;
        let mut last_err = String::new();
        for args in [
            &["--no-newline", "--type", "text/plain;charset=utf-8"][..],
            &["--no-newline", "--type", "text/plain"][..],
            &["--no-newline"][..],
        ] {
            match Command::new("wl-paste").args(args).output() {
                Ok(output) if output.status.success() => {
                    return Ok(String::from_utf8_lossy(&output.stdout).to_string());
                }
                Ok(output) => {
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    if is_empty_wayland_clipboard_stderr(&stderr) {
                        return Ok(String::new());
                    }
                    last_err = stderr;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    saw_not_found = true;
                    break;
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        if saw_not_found && has_x11_display() {
            return self.x11_clipboard_read();
        }
        if saw_not_found {
            return Err("wl-paste is not installed on this machine".to_string());
        }
        Err(format!("wl-paste failed: {last_err}"))
    }

    #[cfg(not(target_os = "macos"))]
    fn wayland_clipboard_write(&mut self, text: &str) -> Result<String, String> {
        let mut cmd = Command::new("wl-copy");
        cmd.args(["--type", "text/plain;charset=utf-8"]);
        match pipe_text_to_clipboard(&mut cmd, text) {
            Ok(msg) => Ok(msg),
            Err((true, _)) if has_x11_display() => self.x11_clipboard_write(text),
            Err((_, reason)) => Err(reason),
        }
    }

    /// The text on the clipboard of an X11 session.
    ///
    /// An X11 selection that no application owns is an empty clipboard.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn x11_clipboard_read(&mut self) -> Result<String, String> {
        let output = Command::new("sh")
            .arg("-c")
            .arg(X11_CLIPBOARD_READ)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("not available") {
            return Ok(String::new());
        }
        Err(format!(
            "the clipboard of an X11 session cannot be read: {stderr}"
        ))
    }

    /// Put a text on the clipboard of an X11 session.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn x11_clipboard_write(&mut self, text: &str) -> Result<String, String> {
        self.copy_to_the_clipboard(X11_CLIPBOARD_WRITE, text)
    }

    /// Put a text on the clipboard with the tool of the session.
    ///
    /// The tool serves the clipboard in the background, and the process it
    /// leaves behind holds the channel of the caller: the output is
    /// detached from it, or the caller waits for the end of the output for
    /// ever. The text goes in on the input, and the tool stops when the
    /// input ends.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn copy_to_the_clipboard(&mut self, command: &str, text: &str) -> Result<String, String> {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        let mut input = child
            .stdin
            .take()
            .ok_or("the tool of the clipboard takes no input")?;
        // A tool that dies while the text goes in says why on its output,
        // and the status of it is the reason.
        let _ = input.write_all(text.as_bytes());
        drop(input);
        let status = child.wait().map_err(|error| error.to_string())?;
        if !status.success() {
            let mut stderr = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = pipe.read_to_string(&mut stderr);
            }
            return Err(format!(
                "the text did not go on the clipboard: {}",
                stderr.trim()
            ));
        }
        Ok(format!("put {text:?} on the clipboard"))
    }
}

impl ahk::desktop::Timers for LabDesktop {
    fn takes_over_timers(&mut self) -> bool {
        false
    }
}

impl ahk::desktop::Hotkeys for LabDesktop {
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        // On a Mac the system watches the keys for a combination, and the
        // tree asks Carbon for it; on the box the keyboard is a device.
        #[cfg(target_os = "macos")]
        {
            self.mac_hotkeys()?.register(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::register(name)
        }
    }
    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_hotkeys()?.unregister(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::unregister(name)
        }
    }
    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_hotkeys()?.list()
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::list()
        }
    }
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_hotkeys()?.fired()
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::fired()
        }
    }
    fn register_hotkey_ex(&mut self, name: &str, _force_hook: bool) -> Result<String, String> {
        self.register_hotkey(name)
    }
    fn install_keybd_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = ahk::desktop::Keyboard::input_hook_installed(self);
        if install {
            if !kb {
                let _ = ahk::desktop::Keyboard::input_hook_install(self, true, mouse);
            }
        } else if mouse {
            let _ = ahk::desktop::Keyboard::input_hook_uninstall(self);
            let _ = ahk::desktop::Keyboard::input_hook_install(self, false, true);
        } else if kb {
            let _ = ahk::desktop::Keyboard::input_hook_uninstall(self);
        }
        Ok(())
    }
    fn install_mouse_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = ahk::desktop::Keyboard::input_hook_installed(self);
        if install {
            if !mouse {
                let _ = ahk::desktop::Keyboard::input_hook_install(self, kb, true);
            }
        } else if kb {
            let _ = ahk::desktop::Keyboard::input_hook_uninstall(self);
            let _ = ahk::desktop::Keyboard::input_hook_install(self, true, false);
        } else if mouse {
            let _ = ahk::desktop::Keyboard::input_hook_uninstall(self);
        }
        Ok(())
    }
    fn prior_key(&self) -> Option<String> {
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::prior_key()
        }
        #[cfg(target_os = "macos")]
        {
            None
        }
    }
    /// The wait of an event of the keyboard: the device of the keyboard is
    /// watched with the kernel, and the wait is bounded by the timeout of
    /// the caller.
    fn wait_for_event(&mut self, timeout: u64) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_hotkeys()?.wait_for_event(timeout)
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::hotkeys::an_event_is_waited(timeout)
        }
    }
}

impl ahk::desktop::Native for LabDesktop {
    fn prepare_native_call(
        &mut self,
        call: &mut NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut NativeCall) -> Result<NativeResult, NativeFailure>>, NativeFailure>> {
        #[cfg(target_os = "linux")]
        if call.library.is_empty()
            && let Some(answer) = crate::windows_api::the_call_is_answered(call)
        {
            return Some(Ok(Box::new(move |_| answer)));
        }
        #[cfg(target_os = "linux")]
        if crate::raven::is_windows(&call.library) {
            return None;
        }
        match crate::native::prepare_call(&mut self.libraries, call) {
            Ok(runner) => Some(Ok(runner)),
            #[cfg(target_os = "linux")]
            Err(ref failure)
                if call.library.is_empty()
                    && failure.kind == ahk::dll::NativeFailureKind::NoFunction
                    && (self.raven.is_some() || crate::raven::Paths::discover().is_some()) =>
            {
                None
            }
            Err(err) => Some(Err(err)),
        }
    }

    fn prepare_native_call_at(
        &mut self,
        address: u64,
        _call: &mut NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut NativeCall) -> Result<NativeResult, NativeFailure>>, NativeFailure>> {
        Some(Ok(Box::new(move |call| crate::native::call_at(address, call))))
    }

    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        // A name without a library is a function of the libraries of Windows
        // that the machine of Windows searches. The APIs the box carries
        // answer before the name is resolved, so that a box without a guest
        // answers them too.
        #[cfg(target_os = "linux")]
        if call.library.is_empty()
            && let Some(answer) = crate::windows_api::the_call_is_answered(call)
        {
            return answer;
        }
        // A library of this machine is called here, and a library of
        // Windows is called by the raven (or Wine): the box has no Windows of
        // its own, and the guest is the Windows of the box.
        #[cfg(target_os = "linux")]
        if crate::raven::is_windows(&call.library) {
            return self.windows(call);
        }
        let outcome = crate::native::call(&mut self.libraries, call);
        // Bare Win32 function names (`DllCall("GetNumberFormatW", ...)`) have
        // `library == ""`. In AHK v2, standard Win32 libraries (user32,
        // kernel32, comctl32, gdi32) are searched automatically when a symbol
        // is not found in the host process.
        #[cfg(target_os = "linux")]
        if let Err(ref failure) = outcome
            && call.library.is_empty()
                && failure.kind == ahk::dll::NativeFailureKind::NoFunction
                && (self.raven.is_some() || crate::raven::Paths::discover().is_some())
            {
                let mut candidates: Vec<String> = self.preloaded_windows_dlls.clone();
                for standard in ["user32", "kernel32", "comctl32", "gdi32"] {
                    if !candidates
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(standard))
                    {
                        candidates.push(standard.to_string());
                    }
                }
                for candidate in candidates {
                    call.library = candidate;
                    match self.windows(call) {
                        Ok(answer) => {
                            call.library.clear();
                            return Ok(answer);
                        }
                        Err(err)
                            if matches!(
                                err.kind,
                                ahk::dll::NativeFailureKind::NoFunction
                                    | ahk::dll::NativeFailureKind::NoLibrary
                            ) => {}
                        Err(err) => {
                            call.library.clear();
                            return Err(err);
                        }
                    }
                }
                call.library.clear();
            }
        outcome
    }

    /// A call to an address of the machine: the trampoline of the crate
    /// calls the place itself, and it is the same one on every platform
    /// that has it.
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        crate::native::call_at(address, call)
    }

    /// Preload a library (`#DllLoad`): native Linux libraries go through
    /// `dlopen`, while Windows DLL names are preloaded in the raven/Wine guest.
    fn load_library(&mut self, name: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if crate::raven::is_windows(name) {
            return self.windows_load(name);
        }
        self.libraries
            .preload(name)
            .map_err(|failure| failure.reason)
    }

    /// The box does not tell whether a library that is in the process
    /// carries a function: the libraries of Windows are in the guest of the
    /// raven, and the modules of this machine are asked for a symbol only
    /// when they are loaded. The `DynaCall` keeps the answer of the first
    /// call.
    fn the_function_of_a_library_is_found(
        &mut self,
        _library: &str,
        _function: &str,
    ) -> Result<bool, String> {
        Err("the box cannot tell whether a library that is in the process carries a function."
            .to_string())
    }

    fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
        // The guest of the raven is read before the memory of the process:
        // the address of a call of the guest is in the space of the guest.
        #[cfg(target_os = "linux")]
        if let Some(guests) = self.raven.as_mut()
            && let Some(bytes) = guests.read_memory(address, length) {
                return Some(bytes);
            }
        crate::native::memory::read(address, length)
    }

    fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        // The guest of the raven is written before the memory of the process.
        #[cfg(target_os = "linux")]
        if let Some(guests) = self.raven.as_mut()
            && guests.write_memory(address, bytes) {
                return true;
            }
        crate::native::memory::write(address, bytes)
    }

    /// `CallbackCreate`: the address of a trampoline of the pool of the
    /// runtime, and the pool is the same one on every platform.
    fn create_callback(
        &mut self,
        func: &ahk::runtime::Value,
        param_count: usize,
    ) -> Result<u64, String> {
        // A callback of more parameters than the trampoline carries is not
        // a callback of the machine.
        if param_count > ahk::builtins::THE_PARAMETERS_OF_A_CALLBACK {
            return Err(format!(
                "A callback takes 0 to {} parameters.",
                ahk::builtins::THE_PARAMETERS_OF_A_CALLBACK
            ));
        }
        let address = ahk::callback::register_value(func.clone(), param_count);
        if address == 0 {
            return Err("the callback pool is full.".to_string());
        }
        Ok(address as u64)
    }

    fn free_callback(&mut self, address: u64) {
        ahk::callback::free(address as usize);
    }

    /// The machine code of the AHK_H is not placed: the code the pages of
    /// the fork carry is the code of the processor of Windows, with the
    /// conventions of its calls, and the guest of the raven has no memory
    /// a script could fill.
    fn the_code_is_placed(&mut self, _bytes: &[u8]) -> Result<u64, String> {
        Err("the machine code of the AHK_H is the code of Windows".to_string())
    }
}

