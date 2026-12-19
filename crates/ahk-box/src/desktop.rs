//! The lab box as a script target.
//!
//! A port of `src/ahk/box.py` from the archived Python implementation.
//!
//! Three primitives are not obvious, and all three were measured on the
//! lab box (COSMIC Wayland):
//!
//! * **Text** goes through the keyboard of our own, one key at a time,
//!   and the layout is the US one. A character the layout does not have
//!   fails the statement -- "the keyboard of this box has no key for
//!   it" -- rather than being typed as something else.
//! * **Keys** go through that same keyboard. `ydotool key` cannot be
//!   used: ydotool 1.x reads a key *name* as zero and does nothing, and
//!   a numeric code presses the key without ever releasing it, so the
//!   compositor's auto-repeat types the key forever.
//! * **Modifiers** do reach the client, as long as they go down before
//!   the key and come up after it: measured, ctrl+a
//!   selected the text of a GTK field and the next key replaced it. (The
//!   note that "a modifier never reaches the client" was measured with
//!   the `ydotool` device, whose `key 30:1` is ignored -- a property of
//!   that tool, not of the box.)
//!
//! ## The windows of the compositor
//!
//! The box is a Wayland session, and the compositor is the one that knows
//! the windows: `ext_foreign_toplevel_list_v1` lists them, and
//! `zcosmic_toplevel_info_v1` says which one has the focus. The client is
//! in `wayland.rs`, and the X11 path is kept for a session that is X11.
//!
//! The path that is not there any more is the one through D-Bus and X11:
//! the COSMIC services answer `Introspect` with nothing, and the X server
//! that runs beside it (the rootless Xwayland of gamescope) reports an
//! empty client list.
//!
//! What is answerable either way, and is what the focus check uses, is the
//! screen itself: the colour of a pixel, the place of a colour, and the
//! position of the pointer. Those three are read from the frame the
//! compositor draws, so they work for any window, Wayland or not.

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
    /// The handle of the control: a number of the runtime.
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
    /// WHY it is kept: the box of a message of a Mac is drawn by the
    /// helper of the window, and the icon of the box is the icon of the
    /// script.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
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
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return;
        }
        let Some(uid) = uid() else {
            self.notes
                .push("no uid on this platform; the session environment is unknown".to_string());
            return;
        };
        let runtime_dir = format!("/run/user/{uid}");
        unsafe { std::env::set_var("XDG_RUNTIME_DIR", &runtime_dir) };
        let Ok(entries) = std::fs::read_dir(&runtime_dir) else {
            self.notes.push(format!("cannot list {runtime_dir}"));
            return;
        };
        let mut found = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("wayland-") {
                unsafe { std::env::set_var("WAYLAND_DISPLAY", &name) };
                self.notes.push(format!(
                    "WAYLAND_DISPLAY={name} (XDG_RUNTIME_DIR={runtime_dir})"
                ));
                found = true;
                break;
            }
        }
        if !found {
            self.notes
                .push(format!("no wayland socket in {runtime_dir}"));
        }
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

    /// The text on the clipboard of a Wayland session.
    ///
    /// `wl-paste` answers the text, and it says "Nothing is copied" when
    /// the clipboard is empty. The type is given, or the tool waits for
    /// ever for a type to arrive.
    ///
    /// WHY the silence on a Mac: the clipboard of a Mac is the pasteboard
    /// of the machine, and it is read by another tool.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn wayland_clipboard_read(&mut self) -> Result<String, String> {
        let output = Command::new("sh")
            .arg("-c")
            .arg("wl-paste --no-newline --type text/plain")
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // The empty clipboard is a value, and not a failure.
        if stderr.contains("Nothing is copied") {
            return Ok(String::new());
        }
        Err(format!("wl-paste failed: {stderr}"))
    }

    /// Put a text on the clipboard of a Wayland session.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn wayland_clipboard_write(&mut self, text: &str) -> Result<String, String> {
        self.copy_to_the_clipboard("wl-copy --type text/plain", text)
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

impl ahk::desktop::Keyboard for LabDesktop {
    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.keyboard_layout_name()
        }
        #[cfg(not(target_os = "macos"))]
        {
            // `setxkbmap -query` works on both Linux X11/XWayland and FreeBSD X11
            // (when `x11/setxkbmap` is installed).
            match std::process::Command::new("setxkbmap").arg("-query").output() {
                Ok(output) if output.status.success() => {
                    let text = String::from_utf8_lossy(&output.stdout);
                    for line in text.lines() {
                        if let Some(rest) = line.strip_prefix("layout:") {
                            let first = rest.split(',').next().unwrap_or("").trim();
                            if !first.is_empty() {
                                return Ok(first.to_string());
                            }
                        }
                    }
                    Err("the keyboard layout of the session is not readable".to_string())
                }
                Ok(_) => Err("the keyboard layout of the session is not readable".to_string()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(
                    "reading the keyboard layout requires `setxkbmap`, which is not installed \
                     on this machine."
                        .to_string(),
                ),
                Err(error) => Err(error.to_string()),
            }
        }
    }

    /// The virtual key and the scan code of a key in a layout.
    ///
    /// The codes of a machine of Linux are the ones of the kernel, and they
    /// do not change with the layout: the layout changes the characters
    /// that the keys produce, and not the keys themselves. The tree
    /// answers the code of the key of its own table.
    fn key_in_layout(&mut self, vk: u32, name: &str, _layout: &str) -> Result<(u32, u32), String> {
        let code = if name.is_empty() {
            vk
        } else {
            resolve_name(name).map_err(|error| error.to_string())? as u32
        };
        Ok((code, code))
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        // On a Mac the lock is its own light: the Caps Lock is the one lock
        // the keyboard has.
        #[cfg(target_os = "macos")]
        {
            self.mac()?.lock_light(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The LED mask of `xset q`: bit 0 Caps, bit 1 Num, bit 2 Scroll.
        let Some(bit) = the_lock_bit(name) else {
            return Ok(None);
        };
        let Ok(output) = std::process::Command::new("xset").arg("q").output() else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("LED mask:") {
                let mask = u32::from_str_radix(rest.trim(), 16).unwrap_or(0);
                return Ok(Some(mask & (1 << bit) != 0));
            }
        }
        Ok(None)
        }
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.set_lock_light(name, on)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let key = match name.to_lowercase().as_str() {
            "capslock" | "caps" => "Caps_Lock",
            "numlock" | "num" => "Num_Lock",
            "scrolllock" | "scroll" => "Scroll_Lock",
            _ => return Err(format!("unknown lock light: {name:?}")),
        };
        let current = self.lock_light(name)?.unwrap_or(false);
        if current != on {
            let _ = std::process::Command::new("xdotool")
                .arg("key")
                .arg("--clearmodifiers")
                .arg(key)
                .output();
        }
        Ok(on)
        }
    }
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.type_text(text) }
        #[cfg(not(target_os = "macos"))]
        {
        if text.is_empty() {
            return Ok(String::new());
        }
        // The text goes through the keyboard of our own, one key at a
        // time. It used to go through `ydotool type`, which was measured
        // to be exact -- but the daemon behind it is not on this box any
        // more (`/usr/bin/ydotoald` is gone from the disk and the process
        // that was still running has died), and `ydotool type` without a
        // daemon writes into a socket nobody is listening on and reports
        // nothing. Our own keyboard is here, and it works.
        let mut typed = 0usize;
        let keymap = crate::keymap::ActiveKeymap::detect();
        for character in text.chars() {
            let stroke = match character {
                '\n' => Some((28, false)),
                '\t' => Some((15, false)),
                other => keymap
                    .char_to_key(other)
                    .or_else(|| ahk::keys::character_stroke(other)),
            };
            if let Some((code, shift)) = stroke {
                let modifiers: Vec<u16> = if shift { vec![42] } else { Vec::new() };
                self.keyboard()
                    .map_err(|error| error.to_string())?
                    .tap_with_modifiers(code, &modifiers)
                    .map_err(|error| error.to_string())?;
            } else {
                // Non-ASCII / Unicode character (e.g. accented letters, dead-key
                // glyphs, symbols, emojis): try `wtype` on Wayland or `xdotool`
                // on X11/XWayland, then fall back to ISO 14755 Ctrl+Shift+U via
                // the uinput keyboard.
                let ch_str = character.to_string();
                let mut sent = false;
                if wayland_session()
                    && let Ok(st) = std::process::Command::new("wtype")
                        .args(["--", &ch_str])
                        .status()
                    {
                        sent = st.success();
                    }
                if !sent && std::env::var_os("DISPLAY").is_some()
                    && let Ok(st) = std::process::Command::new("xdotool")
                        .args(["type", "--clearmodifiers", "--", &ch_str])
                        .status()
                    {
                        sent = st.success();
                    }
                if !sent {
                    self.keyboard()
                        .map_err(|error| error.to_string())?
                        .tap_unicode(character)
                        .map_err(|error| error.to_string())?;
                }
            }
            typed += 1;
        }
        Ok(format!(
            "typed {typed} characters through the uinput keyboard"
        ))
            }
    }
    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.press_key(name, modifiers) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        // The modifiers go down first and up last, around the key.
        //
        // They do arrive: measured on the lab box, with a
        // GTK client and a keyboard of our own, ctrl+a selected the text
        // of the field and the next key replaced it. (The note that
        // "a modifier never reaches the client" was measured with the
        // `ydotool` device, whose `key 30:1` is ignored -- a property
        // of that tool, not of the box.)
        let modifier_codes: Vec<u16> = modifiers
            .iter()
            .map(|modifier| resolve_name(modifier).map_err(|error| error.to_string()))
            .collect::<Result<Vec<u16>, String>>()?;
        if modifier_codes.is_empty() {
            self.keyboard()
                .map_err(|error| error.to_string())?
                .tap(code)
                .map_err(|error| error.to_string())?;
            return Ok(format!(
                "pressed {name} (code {code}) through the uinput keyboard"
            ));
        }
        self.keyboard()
            .map_err(|error| error.to_string())?
            .tap_with_modifiers(code, &modifier_codes)
            .map_err(|error| error.to_string())?;
        let names = modifiers.join("+");
        Ok(format!(
            "pressed {names}+{name} (code {code}) through the uinput keyboard"
        ))
            }
    }
    fn key_down(&mut self, name: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_down(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        let keyboard = self.keyboard().map_err(|error| error.to_string())?;
        keyboard.down(code).map_err(|error| error.to_string())?;
        // The device of the tree announces the keys of a real keyboard, and
        // the kernel refuses the codes that it does not announce: a key
        // that the box does not have is a key that the script holds, and
        // not one that the machine receives.
        if keyboard.announces(code) {
            Ok(format!("{name} is down (code {code})"))
        } else {
            Ok(format!(
                "{name} is down for the script (code {code}), and the keyboard of this box has \
                 no key for it: the machine does not receive it"
            ))
        }
            }
    }
    fn key_up(&mut self, name: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_up(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        self.keyboard()
            .map_err(|error| error.to_string())?
            .up(code)
            .map_err(|error| error.to_string())?;
        Ok(format!("{name} is up (code {code})"))
            }
    }
    /// Whether a key is down right now.
    ///
    /// The state of the system is the state of the physical keyboard AND
    /// the state of the keys that the tree itself holds down: the device of
    /// the tree is a device of its own, and the watcher of the box reads
    /// another one, so the key that the script injected is invisible to the
    /// watcher.
    ///
    /// Measured on the binary of the v2.0.33: `Send "{F13 down}"` and then
    /// `GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well.
    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_is_down(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        // The keys that the tree holds are known without the watcher, and
        // they are the first answer: the watcher may not be able to open
        // the device of the box, and the key that the script holds is down
        // either way.
        //
        // The keyboard is NOT opened here: asking a question must not
        // create a device of its own.
        if self
            .keyboard
            .as_ref()
            .map(|keyboard| keyboard.holds(code))
            .unwrap_or(false)
        {
            return Ok(true);
        }
        crate::hotkeys::key_is_down(name)
            }
    }

    /// The keys that are down right now.
    ///
    /// The names are the ones of the runtime: the modifiers are "ctrl",
    /// "shift", "alt" and "win", and the rest is the name of the key in
    /// lower case.
    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.keys_down() }
        #[cfg(not(target_os = "macos"))]
        {
        let mut down = crate::hotkeys::keys_down()?;
        // The keys that the tree itself holds are down as well.
        let held: Vec<u16> = self
            .keyboard
            .as_ref()
            .map(|keyboard| keyboard.held().to_vec())
            .unwrap_or_default();
        for code in held {
            let name = crate::hotkeys::name_of(code);
            if !down.contains(&name) {
                down.push(name);
            }
        }
        Ok(down)
            }
    }
    fn lock_is_on(&mut self, lock: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.lock_is_on(lock)
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::locks::is_on(lock)
        }
    }
    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.set_lock(lock, on)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The state of a lock key is the LED of the keyboard, and the key is
        // what turns it: measured on the box, the compositor
        // writes the LED when the key goes through it. The key is sent only
        // when the state is not the one that is wanted -- a keyboard that
        // sends the key it already is in would turn the state away from the
        // one that was asked for.
        let now = crate::locks::is_on(lock)?;
        if now == on {
            return Ok(());
        }
        self.press_key(lock, &[])?;
        // The compositor answers the key at the pace of its own frame, and
        // the LED is what says that it did: the wait is bounded, and a state
        // that did not arrive is the reason and not a silence.
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if crate::locks::is_on(lock)? == on {
                return Ok(());
            }
        }
        Err(format!(
            "the compositor did not change the state of the {lock}: the key was sent, and the LED \
             of the key is still the one it was."
        ))
        }
    }

    fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
        let key = lock.trim().to_ascii_lowercase();
        match mode {
            Some(on) => {
                self.lock_always.insert(key, on);
                let _ = self.set_lock(lock, on);
            }
            None => {
                self.lock_always.remove(&key);
            }
        }
        Ok(())
    }

    fn supports_input_hook(&mut self) -> bool {
        cfg!(any(target_os = "linux", target_os = "macos"))
    }

    fn input_hook_install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.install(keyboard, mouse)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.install(keyboard, mouse)
        }
    }

    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.uninstall();
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.uninstall();
            Ok(())
        }
    }

    fn input_hook_installed(&mut self) -> (bool, bool) {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.installed()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.installed()
        }
    }

    fn input_hook_poll(
        &mut self,
        timeout_ms: u64,
    ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.poll(timeout_ms)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.poll(timeout_ms)
        }
    }

    /// Configure per-key `InputHook` capture (`VisibleText` / `VisibleNonText` /
    /// `KeyOpt("S")`): `CGEventTap` on macOS and `evdev` `EVIOCGRAB` + `/dev/uinput`
    /// selective pass-through on Linux (works identically on both X11 and Wayland).
    fn input_hook_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook
                .set_capture(visible_text, visible_non_text, suppressed)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook
                .set_capture(visible_text, visible_non_text, suppressed)
        }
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
                ahk::desktop::PlayStep::Text(t) => ahk::desktop::Keyboard::type_text(self, t)?,
                ahk::desktop::PlayStep::Key { name, modifiers } => {
                    if duration > 0 {
                        for m in modifiers {
                            let _ = ahk::desktop::Keyboard::key_down(self, m);
                        }
                        let _ = ahk::desktop::Keyboard::key_down(self, name)?;
                        std::thread::sleep(std::time::Duration::from_millis(duration));
                        let _ = ahk::desktop::Keyboard::key_up(self, name)?;
                        for m in modifiers.iter().rev() {
                            let _ = ahk::desktop::Keyboard::key_up(self, m);
                        }
                        format!("played {name}")
                    } else {
                        ahk::desktop::Keyboard::press_key(self, name, modifiers)?
                    }
                }
                ahk::desktop::PlayStep::Down(name) => ahk::desktop::Keyboard::key_down(self, name)?,
                ahk::desktop::PlayStep::Up(name) => ahk::desktop::Keyboard::key_up(self, name)?,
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
        #[cfg(target_os = "macos")]
        {
            if std::env::var_os("AHK_DRY_RUN_BLOCK_INPUT").is_some() {
                return Ok(());
            }
            if on {
                self.mac_input_hook.install(true, true)?;
                self.mac_input_hook.set_capture(false, false, "{All}")
            } else {
                self.mac_input_hook.uninstall();
                Ok(())
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_blocker.set_blocked(on)
        }
    }
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.type_text(text)
    }
    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.key_is_down(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
            match crate::hotkeys::key_is_down(name) {
                Ok(down) => Ok(down),
                Err(_) => self.key_is_down(name),
            }
        }
    }
    fn joystick_state(&mut self, joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
        crate::keyboard::joystick_state(joystick)
    }
}

impl ahk::desktop::Pointer for LabDesktop {
    /// The wheel of the machine: the node of the pointer carries the two
    /// relative axes of it, and the compositor reads them the way it reads
    /// the ones of a mouse.
    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.mouse_wheel(x, y, direction, amount) }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            self.move_pointer(x, y)?;
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .wheel(direction, amount)
            .map_err(|error| error.to_string())?;
        Ok(String::new())
            }
    }

    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_pointer(x, y);
            self.mac()?.click(x, y, button, count)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let (x, y) = self.clamp_pointer(x, y);
        // The absolute pointer is the path that lands where it is aimed:
        // ydotool's device is relative, so its click lands wherever the
        // pointer happened to be.
        let size = self.pointer().map_err(|error| error.to_string())?.size();
        let count = count.max(1);
        for index in 0..count {
            self.pointer()
                .map_err(|error| error.to_string())?
                .click(x, y, button)
                .map_err(|error| error.to_string())?;
            if index + 1 < count {
                // The gap between the two clicks of a double click.
                std::thread::sleep(Duration::from_millis(60));
            }
        }
        let times = if count == 1 {
            String::new()
        } else {
            format!(" {count} times")
        };
        Ok(format!(
            "clicked ({x}, {y}){times} through the absolute pointer (screen {width}x{height})",
            width = size.0,
            height = size.1
        ))
            }
    }
    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_the_place(x, y);
            self.mac()?.mouse_down(x, y, button)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = self.clamp_pointer(x, y);
            self.pointer()
                .map_err(|error| error.to_string())?
                .move_to(x, y)
                .map_err(|error| error.to_string())?;
            std::thread::sleep(PRESS_SETTLE);
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .button_down(button)
            .map_err(|error| error.to_string())?;
        Ok(format!("the {button} button is down"))
            }
    }
    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_the_place(x, y);
            self.mac()?.mouse_up(x, y, button)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = self.clamp_pointer(x, y);
            self.pointer()
                .map_err(|error| error.to_string())?
                .move_to(x, y)
                .map_err(|error| error.to_string())?;
            std::thread::sleep(PRESS_SETTLE);
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .button_up(button)
            .map_err(|error| error.to_string())?;
        Ok(format!("the {button} button is up"))
            }
    }
    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_pointer(x, y);
            self.mac()?.move_pointer(x, y)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let (x, y) = self.clamp_pointer(x, y);
        self.pointer()
            .map_err(|error| error.to_string())?
            .move_to(x, y)
            .map_err(|error| error.to_string())?;
        Ok(format!("moved the pointer to ({x}, {y})"))
            }
    }
    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.mouse_position() }
        #[cfg(not(target_os = "macos"))]
        {
        // The pointer this runtime drives is an absolute device, so its
        // position can be read back from the kernel. The physical mouse on
        // this box is a relative device, so *its* position cannot be read
        // at all: the number below is the position of the pointer this
        // tool controls, which is the pointer the compositor is showing.
        let read = match self.pointer() {
            Ok(pointer) => pointer.position().map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        match read {
            Ok(position) => Ok(position),
            Err(error) => {
                // The kernel would not answer: the event node of the
                // device had not been opened up to the group yet. The
                // position the runtime put the pointer at is still the
                // truth about what it did, and the report says which of
                // the two this is.
                let last = self
                    .pointer()
                    .map(|pointer| pointer.last_position())
                    .unwrap_or((0, 0));
                self.notes.push(format!(
                    "the kernel did not say where the pointer is ({error}); this is the position \
                     the runtime put it at"
                ));
                Ok(last)
            }
        }
            }
    }
    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        // The speed of v2 is the number of steps of a movement, and the
        // pointer of the box moves in steps.
        //
        // WHY the setting is kept on a Mac and not refused: the official of
        // the v2.0.33 keeps the setting and answers, and the `SendInput`
        // that the tree sends with ignores it -- the way the own
        // `MouseMove` of the v2 says ("Mouse speed (aSpeed) is ignored
        // for SendInput/Play mode"), (`source/keyboard_mouse.cpp`). The
        // tree of every host keeps it and answers, and a Mac is no
        // different.
        crate::pointer::set_speed(speed);
        Ok(format!("the speed of the pointer is {speed}"))
    }
    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        // WHY the setting is kept on a Mac and not refused: the official
        // keeps it and the `DoMouseDelay()` of the same source does
        // nothing in the `SendInput` mode.
        crate::pointer::set_delay(delay);
        Ok(format!("the delay of the pointer is {delay}ms"))
    }

    /// The shape of the pointer.
    ///
    /// WHY the refusal: the compositor of a Wayland session draws the
    /// pointer, and it does not publish the shape that it is drawing: the
    /// shape is a thing that a client asks for with the protocol of the
    /// cursor shape, and the session has no way to ask which one is on the
    /// screen. The X11 reads it with XFixes, and the box has no XFixes.
    fn cursor_shape(&mut self) -> Result<String, String> {
        // WHY the reason is the one of the X server: the XFixes of the
        // session answers the name of the cursor, and a server that has no
        // name for it says so -- and the backend of the X11 says the same.
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_some() {
            return match linux_xfixes_cursor_shape() {
                Ok(Some(shape)) => Ok(shape),
                Ok(None) => Err(THE_X_SERVER_HAS_NO_NAME.to_string()),
                Err(reason) => Err(reason),
            };
        }
        #[cfg(target_os = "macos")]
        {
            crate::macos::desktop::cursor_shape()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err("the compositor of this session does not publish the shape of the pointer: the shape \
                 is a thing that a client asks for, and the session cannot say which one is drawn."
                .to_string())
        }
    }

    /// Confine the pointer to a rectangle of the screen.
    ///
    /// WHY the refusal: a session of Wayland has no protocol that confines
    /// the pointer: the compositor owns the pointer, and a client cannot
    /// take it away from the others. The X11 confines it with a grab.
    fn clip_cursor(&mut self, rect: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        self.cursor_clip = rect;
        Ok(())
    }
}

impl ahk::desktop::Screen for LabDesktop {
    fn system_metric(&mut self, metric: i32) -> Option<i64> {
        let (w, h) = self.screen_size().unwrap_or((1920, 1080));
        let dpi = self.screen_dpi().unwrap_or(96);
        let mons = self.monitors().map(|m| m.len() as i64).unwrap_or(1).max(1);
        unix_system_metric(metric, w, h, dpi, mons)
    }

    // ---- screen_dpi
    fn screen_dpi(&mut self) -> Result<i64, String> {
        // On a Mac the scale is the one of the main display: the 96 of an
        // ordinary screen with the density of it applied.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::screen_dpi()
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The scale is a question for the toolkit, which is the helper's, and it
        // needs no window: the session's scale is the monitor's.
        if self.gui.is_none() {
            if ahk::dialogs::the_gui_is_headless() {
                self.gui = Some(crate::gui::TheWindow::open_headless());
            } else {
                let helper = the_helper_of_the_window()?;
                self.gui = Some(crate::gui::TheWindow::open(&helper)?);
            }
        }
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let answer = window.send("{\"op\": \"scale\"}")?;
        let factor = the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the session gave no scale: {answer}"))?;
        // The toolkit answers the scale of the output as a factor -- one is the
        // ordinary one, two is the double-dense -- and v2 answers the dots per
        // inch, which is the 96 of the ordinary session with that factor put on
        // it.
        Ok(96 * factor)
        }
    }

    // ---- tooltip_show
    fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
        let command = format!(
            "{{\"op\": \"tooltip\", \"text\": {}, \"x\": {}, \"y\": {}}}",
            quoted(text),
            x,
            y
        );
        // A tooltip needs no window of the script, so it has a helper of its own
        // and is started the first time one is shown. Measured on the binary of
        // v2.0.19: showing one answers a number even with no Gui.
        if self.tooltip.is_none() {
            if ahk::dialogs::the_gui_is_headless() {
                self.tooltip = Some(crate::gui::TheWindow::open_headless());
            } else {
                let helper = the_helper_of_the_window()?;
                self.tooltip = Some(crate::gui::TheWindow::open(&helper)?);
            }
        }
        let window = self
            .tooltip
            .as_mut()
            .ok_or("the helper of the tooltip did not start")?;
        let said = window.send(&command)?;
        if !said.contains("\"ok\": true") {
            return Err(format!("the tooltip was not shown: {said}"));
        }
        the_number_in(&said, "\"value\": ").ok_or_else(|| "the tooltip gave no number".to_string())
    }

    // ---- window_move
    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
            x, y, width, height
        );
        self.the_gui_says(&command).map(|_| ())
    }

    // ---- gui_controls
    fn gui_controls(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"controls\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }

    // ---- gui_all_text
    fn gui_all_text(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"all-text\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }

    // ---- gui_opacity
    fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
        let command = match setting {
            Some(on) => format!("{{\"op\": \"opacity\", \"on\": {}}}", on),
            None => "{\"op\": \"opacity\"}".to_string(),
        };
        let answer = self.the_gui_says(&command)?;
        Ok(the_number_in(&answer, "\"value\": "))
    }

    // ---- gui_paste
    fn gui_paste(&mut self, number: u64, text: &str) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the text was not put into the control: {answer}"))
        }
    }

    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        // The capture of a Mac is the tool of the system, and it asks for
        // the permission of the recording of the screen first.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::capture(x, y, width, height, filename)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let name = if filename.is_empty() {
            format!("ahk-{}.png", millis())
        } else {
            filename.to_string()
        };
        let path = PathBuf::from(&name);
        #[cfg(target_os = "macos")]
        {
            // The tool of the system is `screencapture`, and the region is
            // the `-R` of it: the four numbers, and no space between them.
            // The `-x` is the silence: the capture of a screen has no sound.
            let region = format!("{x},{y},{width},{height}");
            let output = Command::new("screencapture")
                .arg("-x")
                .arg("-R")
                .arg(&region)
                .arg(&path)
                .output()
                .map_err(|error| format!("the screen could not be captured: {error}"))?;
            if !output.status.success() || !path.exists() {
                let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(if reason.is_empty() {
                    "the screen could not be captured: screencapture failed".to_string()
                } else {
                    format!("the screen could not be captured: {reason}")
                });
            }
            Ok(path.to_string_lossy().to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            linux_capture_screen(&path, Some((x, y, width, height)))?;
            Ok(path.to_string_lossy().to_string())
        }
        }
    }
    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        LabDesktop::screen_size(self).map_err(|error| error.to_string())
    }
    fn monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.monitors() }
        #[cfg(not(target_os = "macos"))]
        {
        // The box is a Wayland session, and its compositor publishes one
        // output for each monitor. Measured on the box: the
        // compositor of COSMIC published the output HDMI-A-1 at 0,0 with the
        // mode 1920x1080.
        #[cfg(target_os = "linux")]
        {
            self.ensure_session_env();
            self.wayland()?.monitors()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(
                "the monitors of this desktop are the outputs of a Wayland compositor, and this \
                 machine has none."
                    .to_string(),
            )
        }
            }
    }
    fn primary_monitor(&mut self) -> Result<usize, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.primary_monitor() }
        #[cfg(not(target_os = "macos"))]
        {
        // A Wayland compositor does not say which of its outputs is the
        // primary one. A desktop with one output has no choice, and the one
        // monitor of it is the primary one; a desktop with several says that
        // it does not know instead of guessing which one the panel is on.
        #[cfg(target_os = "linux")]
        {
            self.ensure_session_env();
            let monitors = self.wayland()?.monitors()?;
            match monitors.len() {
                0 => Err(
                    "the compositor published no monitor, so there is no primary one.".to_string(),
                ),
                1 => Ok(1),
                count => Err(format!(
                    "the compositor published {count} monitors, and it does not say which one is \
                     the primary one."
                )),
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(
                "the primary monitor of this desktop is one of the outputs of a Wayland \
                 compositor, and this machine has none."
                    .to_string(),
            )
        }
            }
    }
    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        // A point of a Mac is read out of a capture of that point alone.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::pixel(x, y)
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some(pic) = grim_capture_rgb((x, y, 1, 1))
                && pic.pixels.len() >= 3
            {
                return Ok(format!(
                    "#{:02x}{:02x}{:02x}",
                    pic.pixels[0], pic.pixels[1], pic.pixels[2]
                ));
            }
            let path = self.capture(x, y, 1, 1, &format!("ahk-pixel-{}.png", millis()))?;
            let colour = read_pixel(&path)?;
            let _ = std::fs::remove_file(&path);
            Ok(colour)
        }
    }
    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        // The search of a Mac reads the points of the region, and the first
        // of the colour is the one nearest the top left corner.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::pixel_search(x1, y1, x2, y2, colour)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let target = parse_colour(colour)?;
            let (left, top) = (x1.min(x2), y1.min(y2));
            let (right, bottom) = (x1.max(x2), y1.max(y2));
            let width = right - left + 1;
            let height = bottom - top + 1;
            if width <= 0 || height <= 0 {
                return Ok(None);
            }
            if let Some(pic) = grim_capture_rgb((left, top, width, height)) {
                let found = search_rgb_pixel(&pic.pixels, pic.width, target);
                return Ok(found.map(|(x, y)| (x + left, y + top)));
            }
            let path = self.capture(
                left,
                top,
                width,
                height,
                &format!("ahk-search-{}.png", millis()),
            )?;
            let found = search_pixel(&path, target);
            let _ = std::fs::remove_file(&path);
            Ok(found.map(|(x, y)| (x + left, y + top)))
        }
    }

    // ---- gui_checked
    fn gui_checked(&mut self, number: u64, setting: Option<bool>) -> Result<i64, String> {
        let command = match setting {
            Some(on) => format!(
                "{{\"op\": \"checked\", \"id\": {}, \"on\": {}}}",
                number,
                if on { "true" } else { "false" }
            ),
            None => format!("{{\"op\": \"checked\", \"id\": {}}}", number),
        };
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the check box of the script gave no tick: {answer}"))
    }

    /// The area of a monitor that panels do not take.
    ///
    /// Queries Hyprland (`hyprctl monitors -j` subtracting `reserved`), Sway
    /// (`swaymsg -t get_outputs`), or X11/XWayland `_NET_WORKAREA` when
    /// available; returns `Ok(None)` when the active compositor does not
    /// publish panel insets.
    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        #[cfg(target_os = "linux")]
        if let Some(area) = linux_monitor_work_area(monitor) {
            return Ok(Some(area));
        }
        let _ = monitor;
        self.notes.push(
            "the compositor of this session publishes the outputs and not the panels: the work \
             area of a monitor is not known."
                .to_string(),
        );
        Ok(None)
    }
}

impl ahk::desktop::Windows for LabDesktop {}
impl ahk::desktop::WindowsRead for LabDesktop {
    fn carries_the_gui(&mut self) -> bool {
        // The helper of the window draws the GUI of the script; when the
        // tools of the box are near, the surface of the GUI is carried.
        box_tools_are_near().is_ok()
    }
    fn window_capabilities(&mut self) -> Vec<String> {
        // The names are the ones of `WinGetCapability`, and the list is the
        // part of them that this desktop carries.
        //
        // WHY the list is not the same on every host: the Accessibility of
        // the session is the way a Linux reads the state of a control and
        // brings a window to the front, and the Accessibility of a Mac
        // brings a window to the front and presses the button that closes
        // it and the button that zooms it. The list of the X11 backend is
        // its own, and it is the list of the windows of a server.
        #[cfg(target_os = "linux")]
        let names = vec![
            "WindowList".to_string(),
            "AlwaysOnTopSet".to_string(),
            "ControlEnabledGet".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ];
        #[cfg(target_os = "macos")]
        let names = vec![
            "WindowList".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ];
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let names = vec!["WindowList".to_string()];
        names
    }
    fn window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        if self.is_own_gui_window(window) {
            return Ok(Some(self.gui_enabled));
        }
        Ok(None)
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        let _ = self.the_menu_mut(menu)?;
        Ok(menu as i64)
    }
    fn menu_count(&mut self, menu: u64) -> Result<i64, String> {
        Ok(self.the_menu_mut(menu)?.items.len() as i64)
    }
    fn menu_is_enabled(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let m = self.the_menu_mut(menu)?;
        let pos = find_lab_menu_item(&m.items, name)
            .ok_or_else(|| format!("the menu item {name:?} is not there"))?;
        Ok(m.items[pos].enabled)
    }
    fn menu_is_checked(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let m = self.the_menu_mut(menu)?;
        let pos = find_lab_menu_item(&m.items, name)
            .ok_or_else(|| format!("the menu item {name:?} is not there"))?;
        Ok(m.items[pos].checked)
    }
    fn the_origin_of_the_menu(
        &mut self,
        _origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        // The lab has no window in front of it: the origin of the
        // coordinates of the menu is the place zero, and the place of the
        // menu is the place of the screen.
        Ok((0, 0))
    }
    fn gui_font_handle(&mut self, handle: u64) -> Result<i64, String> {
        if handle == 0 {
            return Ok(0);
        }
        if self.gui.is_some() {
            if let Ok(answer) = self.the_gui_says("{\"op\": \"font-handle\"}")
                && let Some(found) = the_number_in(&answer, "\"handle\": ") {
                    return Ok(found);
                }
            return Ok(handle as i64);
        }
        Ok(0)
    }
    // ---- matching_windows
    fn matching_windows(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        #[cfg(target_os = "macos")]
        {
            let all = crate::macos::windows::the_windows()?;
            let mut matched = Vec::new();
            for window in all {
                if crate::macos::windows::window_matches(&window, title, mode, &[])? {
                    matched.push(ahk::desktop::WindowRef {
                        id: window.id.to_string(),
                        class: window.class.clone(),
                    });
                }
            }
            Ok(matched)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The compositor of a Wayland session is the one that knows the
        // windows, and the listing of them is the protocol it publishes. The
        // X server beside it is the rootless Xwayland of gamescope, and it
        // reports an empty client list, so there is nothing to read there.
        if wayland_session() {
            return self.wayland_matching(title, mode);
        }
        // The client list of the X server answers the matching too, since
        // the list is parsed: a group that activates on an X11 session looks
        // its titles up in the same list the listing family reads. Measured
        // on the VM of the matrix, where `GroupActivate` of a
        // group with the title of an xterm answers the id of the xterm.
        let windows = self.x11_windows()?;
        let mut matched = Vec::new();
        for window in &windows {
            if title.is_empty() || title_matches(&window.title, title, mode, window.active)? {
                matched.push(ahk::desktop::WindowRef {
                    id: window.id.to_string(),
                    class: window.class.clone(),
                });
            }
        }
        Ok(matched)
            }
    }
    // ---- window_geometry
    fn window_geometry(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        #[cfg(target_os = "macos")]
        {
            let all = crate::macos::windows::the_windows()?;
            let Some(window) = all.into_iter().find(|window| {
                crate::macos::windows::title_matches(&window.title, title, mode)
                    .unwrap_or(false)
            }) else {
                return Ok(None);
            };
            crate::macos::windows::the_window_geometry(window.id)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_geometry(title, mode);
        }
        // The place of a window of an X11 session is what `xwininfo` says of
        // it. Measured on the VM of the matrix: the absolute
        // upper-left corner and the size are the four numbers v2 answers,
        // and the window is the one of the client list -- the active one
        // when the question names nothing.
        let windows = self.x11_windows()?;
        let Some(id) = the_x_window_named(&windows, title, mode)? else {
            return Ok(None);
        };
        let Some(display) = x_display() else {
            return Err(no_window_list_reason());
        };
        let output = self.run(
            &format!("DISPLAY={display} xwininfo -id {id} 2>/dev/null || true"),
            "",
        )?;
        let mut x = None;
        let mut y = None;
        let mut width = None;
        let mut height = None;
        for line in output.1.lines() {
            let line = line.trim();
            let number = |prefix: &str| {
                line.strip_prefix(prefix)
                    .and_then(|rest| rest.trim().parse::<i64>().ok())
            };
            if let Some(value) = number("Absolute upper-left X:") {
                x = Some(value);
            }
            if let Some(value) = number("Absolute upper-left Y:") {
                y = Some(value);
            }
            if let Some(value) = number("Width:") {
                width = Some(value);
            }
            if let Some(value) = number("Height:") {
                height = Some(value);
            }
        }
        match (x, y, width, height) {
            (Some(x), Some(y), Some(width), Some(height)) => {
                Ok(Some(ahk::desktop::WindowGeometry {
                    x,
                    y,
                    width,
                    height,
                }))
            }
            // A window `xwininfo` does not know is a window whose place is
            // not known: the same answer a compositor gives when it does
            // not say the geometry.
            _ => Ok(None),
        }
            }
    }
    // ---- window_min_max
    fn window_min_max(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of a Mac publishes the state of the
            // minimize of a window (`AXMinimized`), and not the state of its
            // zoom: the green button of the title bar is a button, and the
            // tree does not know whether it was pressed. A window that is
            // not minimized is answered as neither.
            let all = crate::macos::windows::the_windows()?;
            let Some(window) = all.into_iter().find(|window| {
                crate::macos::windows::title_matches(&window.title, title, mode).unwrap_or(false)
            }) else {
                return Ok(None);
            };
            let minimized =
                crate::macos::accessibility::the_window_is_minimized(window.pid, &window.title)?;
            Ok(Some(if minimized { -1 } else { 0 }))
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_min_max(title, mode);
        }
        // The state of a window of an X11 session is what the properties of
        // the server say: `WM_STATE` says the iconic state, which is the
        // minimized one, and `_NET_WM_STATE` carries the two atoms of the
        // maximized state. Measured on the VM of the matrix.
        let windows = self.x11_windows()?;
        let Some(id) = the_x_window_named(&windows, title, mode)? else {
            return Ok(None);
        };
        let Some(display) = x_display() else {
            return Err(no_window_list_reason());
        };
        let output = self.run(
            &format!("DISPLAY={display} xprop -id {id} WM_STATE _NET_WM_STATE 2>/dev/null || true"),
            "",
        )?;
        let mut minimized = false;
        let mut maximized_vert = false;
        let mut maximized_horz = false;
        for line in output.1.lines() {
            let line = line.trim();
            if line == "Iconic State" {
                minimized = true;
            }
            if line.starts_with("_NET_WM_STATE(ATOM)") {
                maximized_vert = line.contains("_NET_WM_STATE_MAXIMIZED_VERT");
                maximized_horz = line.contains("_NET_WM_STATE_MAXIMIZED_HORZ");
            }
        }
        // A window that is both is answered as maximized, the way the
        // Wayland path answers it: the maximized window is the one the user
        // sees.
        if maximized_vert && maximized_horz {
            return Ok(Some(1));
        }
        if minimized {
            return Ok(Some(-1));
        }
        Ok(Some(0))
            }
    }
    // ---- window_wait
    fn window_wait(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
        _excludes: &[String],
    ) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The listing of CoreGraphics is the truth about the windows of
            // a Mac, and the wait is the listing read again and again.
            let deadline = std::time::Instant::now()
                + std::time::Duration::from_millis(timeout_ms);
            loop {
                let windows = crate::macos::windows::the_windows()?;
                if let Some(window) = windows.iter().find(|window| {
                    crate::macos::windows::title_matches(&window.title, title, mode).unwrap_or(false)
                }) {
                    let answer = match what {
                        ahk::desktop::WaitFor::Active => window.active.then(|| window.title.clone()),
                        ahk::desktop::WaitFor::NotActive => {
                            (!window.active).then(|| window.title.clone())
                        }
                        ahk::desktop::WaitFor::Present => Some(window.title.clone()),
                        ahk::desktop::WaitFor::Close => {
                            if windows.iter().any(|other| {
                                crate::macos::windows::title_matches(&other.title, title, mode)
                                    .unwrap_or(false)
                            }) {
                                None
                            } else {
                                Some(String::new())
                            }
                        }
                    };
                    if answer.is_some() {
                        return Ok(answer);
                    }
                }
                if std::time::Instant::now() >= deadline {
                    return Ok(None);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        if wayland_session() {
            return self.wayland_wait(title, mode, what, timeout_ms);
        }
        Err(
            "this desktop waits for the windows of a Wayland session, and this session is not \
             Wayland"
                .to_string(),
        )
            }
    }
    // ---- control_text
    fn control_text(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlAnswer, String> {
        // The window the script made is known to the helper by the class and
        // number of each control. A foreign window needs the accessibility bus;
        // the script's own window does not, and asking the bus about it would
        // invent a second route to something already in hand (round 216).
        if self.gui_is_open() && self.gui_title_is(title) {
            return self.own_control_text(control);
        }
        #[cfg(target_os = "macos")]
        {
            // The control of a window of another program is a child of the
            // window in the tree of the Accessibility of the machine, and the
            // name of it is the class and the number of it.
            let windows = crate::macos::windows::the_windows()?;
            let Some(window) = windows.iter().find(|window| window.title.contains(title)) else {
                return Ok(ahk::desktop::ControlAnswer::NoSuchWindow);
            };
            let found = crate::macos::accessibility::the_text_of_the_control(
                window.pid,
                &window.title,
                control,
            )?;
            match found {
                Some(text) => Ok(ahk::desktop::ControlAnswer::Found(text)),
                None => Ok(ahk::desktop::ControlAnswer::NoSuchControl),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        // `busctl` is the tool of the accessibility bus, and the bus is a thing
        // of a Linux session.
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let answer = crate::atspi::control_text(&address, title, control)?;
        if matches!(&answer, ahk::desktop::ControlAnswer::Found(text) if text.is_empty())
            && let Ok(Some(rich)) = crate::atspi::control_get_text(&address, title, control)
                && !rich.is_empty() {
                    return Ok(ahk::desktop::ControlAnswer::Found(rich));
                }
        Ok(answer)
        }
    }
    // ---- control_visible
    fn control_visible(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // Measured on the box from the header of the machine: the enum of the
        // states starts at zero, so `ATSPI_STATE_VISIBLE` is the bit 30.
        crate::atspi::control_flag(&address, title, control, 30)
    }
    // ---- control_enabled
    fn control_enabled(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // `ATSPI_STATE_ENABLED` is the bit 8.
        crate::atspi::control_flag(&address, title, control, 8)
    }
    fn control_get_items(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<Vec<String>>, String> {
        let Ok(address) = crate::atspi::address() else {
            return Ok(None);
        };
        crate::atspi::control_get_items(&address, title, control)
    }
    fn control_get_choice(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<String>, String> {
        let Ok(address) = crate::atspi::address() else {
            return Ok(None);
        };
        crate::atspi::control_get_choice(&address, title, control)
    }
    // ---- window_pid
    fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
        #[cfg(target_os = "macos")]
        {
            // The process of a window is in the listing of the machine, and
            // the listing is the one place of the session that knows it.
            let windows = crate::macos::windows::the_windows()?;
            for window in &windows {
                if window.title.contains(title) {
                    return Ok(Some(window.pid));
                }
            }
            Ok(None)
        }
        #[cfg(not(target_os = "macos"))]
        {
            box_tools_are_near()?;
            let address = crate::atspi::address()?;
            crate::atspi::app_pid(&address, title)
        }
    }
    // ---- window_text
    /// The texts of the controls of a window of another program: the text
    /// of each child of the window in the tree of the accessibility.
    ///
    /// The question names the window by its identifier, and the tree of
    /// the accessibility knows a window by its title: the listing of the
    /// session gives the title of each window.
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The controls of a window of another program are the children
            // of the window in the tree of the Accessibility of the machine.
            let Some(window) = self.the_window_of_the_id(id)? else {
                return Ok(None);
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                window.pid,
                &window.title,
            )?;
            let texts: Vec<String> = controls
                .iter()
                .map(crate::macos::accessibility::the_text_of)
                .filter(|text| !text.is_empty())
                .collect();
            Ok(Some(texts.join("\n")))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(title) = self.the_title_of_the_window(id)? else {
            return Ok(None);
        };
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Ok(None);
        };
        let nodes = crate::atspi::the_nodes_under(&address, &node);
        let mut texts: Vec<String> = Vec::new();
        for child in nodes {
            // A control that has no interface of a text is named with its
            // text: measured on the box, the label of a `zenity` dialog
            // answers an empty `Name` and the text of it through `Text`.
            let named = crate::atspi::name(&address, &child);
            let text = crate::atspi::text(&address, &child).unwrap_or(named);
            if !text.is_empty() {
                texts.push(text);
            }
        }
        Ok(Some(texts.join("\n")))
        }
    }
    // ---- window_controls
    /// The controls of a window of another program: the children of the
    /// window in the tree of the accessibility.
    ///
    /// The class of a control on a machine of Linux is its role -- "push
    /// button", "entry" -- and the tree does not invent the classes of
    /// Windows. The number of each class is the number of the control of
    /// it, the way the v1 numbers them.
    ///
    /// The handles are the numbers of the runtime, in the hexadecimal that
    /// the v2 writes them with, and they are the handles of the controls:
    /// the handle of a control is what `control_classnn_of` names, and that
    /// one answers the class of Windows of the control.
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            // The controls of a window of another program are the children
            // of the window in the tree of the Accessibility of the machine,
            // and the class of each of them is the role of it.
            let Some(window) = self.the_window_of_the_id(id)? else {
                return Ok(None);
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                window.pid,
                &window.title,
            )?;
            let names = crate::macos::accessibility::the_classnn_of(&controls);
            if handles {
                // The Accessibility has no handle of its own: the handle of
                // a control is a number of the runtime, and the runtime
                // keeps the window and the place of the control in it.
                let mut list = Vec::new();
                for index in 0..controls.len() {
                    let handle = self.the_handle_of_the_mac_control(&window, index);
                    list.push(format!("0x{handle:x}"));
                }
                return Ok(Some(list.join("\n")));
            }
            Ok(Some(names.join("\n")))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(title) = self.the_title_of_the_window(id)? else {
            return Ok(None);
        };
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Ok(None);
        };
        let controls = crate::atspi::the_controls_under(&address, &node);
        let mut list: Vec<String> = Vec::new();
        for (parent, child) in controls {
            if handles {
                list.push(format!("0x{:x}", self.the_handle_of_the_control(parent, child)));
                continue;
            }
            let role = crate::atspi::role_name(&address, &child);
            let number = list.iter().filter(|name| name.starts_with(&role)).count() + 1;
            list.push(format!("{role}{number}"));
        }
        Ok(Some(list.join("\n")))
        }
    }
    // ---- control_hwnds_of
    /// The handles of the controls of a window of another program: the
    /// nodes of the tree of the accessibility.
    ///
    /// The bus of the accessibility has no handle of its own, so the
    /// handle of a control is a number of the runtime, and the runtime
    /// keeps the node of every handle it gives: that is what
    /// `control_classnn_of` names.
    fn control_hwnds_of(&mut self, window: i64) -> Result<Vec<i64>, String> {
        let Some(title) = self.the_title_of_the_window(&window.to_string())? else {
            return Err(format!("no window of this session has the id {window}"));
        };
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let Some(node) = crate::atspi::window(&address, &title) else {
            return Err(format!(
                "the session of this box has no window named {title:?}, so it has no controls to \
                 name"
            ));
        };
        let mut handles = Vec::new();
        for (parent, child) in crate::atspi::the_controls_under(&address, &node) {
            handles.push(self.the_handle_of_the_control(parent, child));
        }
        Ok(handles)
    }
    // ---- control_classnn_of
    /// The class and the number that name a control given its handle.
    ///
    /// The class of a control on a machine of Windows is the class name of
    /// it, and the role of the accessibility is what says which one it is:
    /// a "push button" is a `Button` and an "entry" is an `Edit`. The
    /// number is the number of the control among the controls of the same
    /// class of its parent, the way the v1 numbers them: the first button
    /// is `Button1`.
    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            // The handle of a control names the window and the place of the
            // control in it, and the class of the control is the role of it.
            let Some(found) = self
                .mac_controls
                .iter()
                .find(|known| known.handle == control)
                .cloned()
            else {
                return Err(format!("no control of this session has the handle {control}"));
            };
            let controls = crate::macos::accessibility::the_controls_of_the_window(
                found.pid,
                &found.title,
            )?;
            let names = crate::macos::accessibility::the_classnn_of(&controls);
            names.get(found.index).cloned().ok_or_else(|| {
                format!(
                    "the control with the handle {control} is not in the window of the program \
                     any more."
                )
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
        let Some(found) = self
            .atspi_controls
            .iter()
            .find(|known| known.handle == control)
            .cloned()
        else {
            return Err(format!("no control of this session has the handle {control}"));
        };
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let class = crate::atspi::class_of(&address, &found.node);
        let number =
            crate::atspi::the_number_of_the_class(&address, &found.parent, &found.node, &class);
        Ok(format!("{class}{number}"))
        }
    }
    // ---- the_window_at
    /// The window at a point of the screen.
    ///
    /// The compositor of a Wayland session does not publish what is under
    /// the pointer, and the bus of the accessibility publishes the box of
    /// every window of the session: the window at the point is the one
    /// whose box holds it, and the box that holds the point and is the
    /// smallest of them is the one of the window that is under the
    /// pointer.
    ///
    /// The id of the answer is the id of the window in the listing of the
    /// session, and the listing names the windows by their titles.
    ///
    /// The answer is `None` when no window of the session has the point:
    /// that is an answer, and not a failure.
    fn the_window_at(&mut self, x: i64, y: i64) -> Result<Option<i64>, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        let Some((title, _node)) = crate::atspi::the_window_at(&address, x, y)? else {
            return Ok(None);
        };
        let windows = ahk::desktop::WindowsRead::windows(self)?;
        match windows.into_iter().find(|window| window.title == title) {
            Some(window) => Ok(Some(window.id)),
            None => Err(format!(
                "the window at that point is {title:?}, and the listing of this session has no \
                 window with that title"
            )),
        }
    }
    fn window_active(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        // The session of the box is Wayland, and the compositor is the one
        // that knows the windows. The X server beside it is the rootless
        // Xwayland of gamescope, and it sees nothing.
        if wayland_session() {
            return self.wayland_active(title, mode);
        }

        let Some(active) = self.active_window_title()? else {
            return Ok(WindowAnswer::Unknown(
                "no X11 window is active, and a native Wayland window that holds the focus is \
                 invisible to X11. Use PixelSearch or MouseGetPos with PixelGet to check the \
                 focus."
                    .to_string(),
            ));
        };
        if title_matches(&active, title, mode, true)? {
            return Ok(WindowAnswer::Active);
        }
        if wayland_session() {
            Ok(WindowAnswer::Unknown(format!(
                "the X11 server sees the active X11 window as {active:?}, but this session is \
                 Wayland: a native Wayland window can hold the focus without appearing in X11. \
                 Use PixelSearch or MouseGetPos with PixelGet to check the focus."
            )))
        } else {
            Ok(WindowAnswer::NotActive)
        }
    }
    fn window_exists(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        // The session of the box is Wayland, and the compositor is the one
        // that knows the windows.
        if wayland_session() {
            return self.wayland_exists(title, mode);
        }

        #[cfg(target_os = "macos")]
        {
            // The listing of the machine is the answer: a window that is in
            // it is there, and a window that is not in it is absent.
            if title.is_empty() {
                return Ok(empty_title());
            }
            let windows = crate::macos::windows::the_windows()?;
            for window in &windows {
                if crate::macos::windows::title_matches(&window.title, title, mode)? {
                    return Ok(if window.active {
                        WindowAnswer::Active
                    } else {
                        WindowAnswer::NotActive
                    });
                }
            }
            Ok(WindowAnswer::Absent)
        }

        #[cfg(not(target_os = "macos"))]
        {
        // A host that is not Linux has neither the compositor nor an X
        // server to ask, and it says that instead of running the X tools the
        // box has.
        if !cfg!(target_os = "linux") && x_display().is_none() {
            return Ok(WindowAnswer::Unknown(no_window_list_reason()));
        }

        // The client list of the X server is the listing of an X11 session.
        // Measured on the VM of the matrix: i3 answers the ids
        // of the windows of the session in `_NET_CLIENT_LIST`, and
        // `_NET_ACTIVE_WINDOW` says which one has the focus -- so a window
        // that is there is an answer, and a window that is not there is
        // absent, the same two answers the compositor gives.
        let windows = self.x11_windows()?;
        if title.is_empty() {
            return Ok(empty_title());
        }
        for window in &windows {
            if title_matches(&window.title, title, mode, window.active)? {
                return Ok(if window.active {
                    WindowAnswer::Active
                } else {
                    WindowAnswer::NotActive
                });
            }
        }
        Ok(WindowAnswer::Absent)
        }
    }
    /// The windows of the box, the hidden ones included when `hidden` is
    /// asked for: the listing of the compositor does not say which window
    /// the script does not see, so the flag is refused with the reason.
    fn windows_including_hidden(
        &mut self,
        hidden: bool,
    ) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        if hidden {
            return Err("this desktop cannot list the windows that are not seen".to_string());
        }
        // The inherent method of the same name takes a native call: the one
        // of the trait is asked for by its path.
        <Self as ahk::desktop::WindowsRead>::windows(self)
    }
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::windows::the_windows() }
        #[cfg(not(target_os = "macos"))]
        {
        // The windows of the box are the ones of the compositor: the session
        // is Wayland, and the X server beside it is the rootless Xwayland of
        // gamescope, which reports an empty client list.
        if wayland_session() {
            return self.wayland_windows();
        }
        // An X11 session lists its windows through the client list of the X
        // server, and the list is parsed: before that the
        // tree read the list and answered that it does not parse it, which
        // the VM of the matrix showed to be a gap and not a design.
        self.x11_windows()
            }
    }
    fn active_window(
        &mut self,
        _include_text: bool,
    ) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        #[cfg(target_os = "linux")]
        if wayland_session()
            && let Some(Ok(windows)) = crate::wayland::compositor::list_windows()
            && let Some(win) = windows.into_iter().find(|w| w.active)
        {
            return Ok(Some(win));
        }
        Ok(ahk::desktop::WindowsRead::windows(self)?
            .into_iter()
            .find(|window| window.active))
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::windows::the_active_window_title() }
        #[cfg(not(target_os = "macos"))]
        {
        // The session of the box is Wayland, and the compositor is the one
        // that knows which window has the focus.
        if wayland_session() {
            return self.wayland_active_title();
        }

        let display = x_display();
        let Some(display) = display else {
            return Err(no_window_list_reason());
        };
        let command =
            format!("DISPLAY={display} xprop -root _NET_ACTIVE_WINDOW 2>/dev/null || true");
        let output = self.run(&command, "")?;
        let text = output.1.trim().to_string();
        if text.is_empty() {
            return Ok(None);
        }
        let Some(id) = text
            .rsplit('#')
            .next()
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            return Ok(None);
        };
        if id == "0x0" {
            return Ok(None);
        }
        let command =
            format!("DISPLAY={display} xprop -id {id} _NET_WM_NAME WM_NAME 2>/dev/null || true");
        let output = self.run(&command, "")?;
        for line in output.1.lines() {
            if let Some((_, value)) = line.split_once(" = ") {
                let value = value.trim().trim_matches('"');
                if !value.is_empty() {
                    return Ok(Some(value.to_string()));
                }
            }
        }
        Ok(None)
            }
    }
    // ---- gui_is_open
    fn gui_is_open(&mut self) -> bool {
        self.gui.is_some()
    }
    // ---- gui_combo_items
    fn gui_combo_items(&mut self, number: u64) -> Result<String, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"combo-items\", \"id\": {}}}", number))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_combo_choice
    fn gui_combo_choice(&mut self, number: u64) -> Result<(i64, String), String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"combo-choice\", \"id\": {}}}", number))?;
        let index = the_number_in(&said, "\"index\": ").unwrap_or(0);
        let text = the_text_in(&said, "\"text\": ").unwrap_or_default();
        Ok((index, text))
    }
    // ---- gui_control_items
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-items\", \"id\": {}}}", number))?;
        Ok(the_items_of_the_answer(&said))
    }
    // ---- gui_control_choice
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-choice\", \"id\": {}}}", number))?;
        Ok(the_number_in(&said, "\"index\": ").unwrap_or(0))
    }
    // ---- gui_control_choices
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-choices\", \"id\": {}}}", number))?;
        let Ok(parsed) = ahk::json::read(&said) else {
            return Ok(Vec::new());
        };
        let Some(arr) = parsed.get("indices").map(ahk::json::Read::array) else {
            return Ok(Vec::new());
        };
        Ok(arr.iter().filter_map(ahk::json::Read::as_i64).collect())
    }
    // ---- gui_window_geometry
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        _client: bool,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if handle == 1 && self.gui.is_some() {
            let said = self.the_gui_says("{\"op\": \"geometry\"}")?;
            let Ok(parsed) = ahk::json::read(&said) else {
                return Ok(None);
            };
            let Some(arr) = parsed.get("value").map(ahk::json::Read::array) else {
                return Ok(None);
            };
            if arr.len() >= 4 {
                return Ok(Some(ahk::desktop::WindowGeometry {
                    x: arr[0].as_i64().unwrap_or(0),
                    y: arr[1].as_i64().unwrap_or(0),
                    width: arr[2].as_i64().unwrap_or(0),
                    height: arr[3].as_i64().unwrap_or(0),
                }));
            }
        }
        self.window_geometry(&format!("ahk_id {handle}"), ahk::desktop::TitleMatch::Starts)
    }
    // ---- gui_margin
    fn gui_margin(
        &mut self,
        _handle: u64,
        x: Option<i64>,
        y: Option<i64>,
    ) -> Result<(), String> {
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"margin\", \"x\": {}, \"y\": {}}}",
            opt(x),
            opt(y)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the margin of the window was not set: {said}"))
        }
    }
    // ---- gui_combo_find
    fn gui_combo_find(&mut self, number: u64, text: &str) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-find\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the item was not found: {said}"))
    }
    // ---- gui_status_text
    fn gui_status_text(&mut self) -> Result<String, String> {
        let said = self.the_gui_says("{\"op\": \"status-text\"}")?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_count
    fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"list-count\", \"id\": {}}}", number))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the rows were not counted: {said}"))
    }
    fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
        let said = self
            .the_gui_says(&format!("{{\"op\": \"list-col-count\", \"id\": {}}}", number))
            .ok()?;
        the_number_in(&said, "\"value\": ")
    }
    fn gui_list_insert_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<i64> {
        let title_json = match title {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-insert-col\", \"id\": {}, \"col\": {}, \"options\": {}, \"title\": {}}}",
                number,
                col,
                quoted(options),
                title_json
            ))
            .ok()?;
        the_number_in(&said, "\"value\": ")
    }
    fn gui_list_modify_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<bool> {
        let title_json = match title {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-modify-col\", \"id\": {}, \"col\": {}, \"options\": {}, \"title\": {}}}",
                number,
                col,
                quoted(options),
                title_json
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-delete-col\", \"id\": {}, \"col\": {}}}",
                number, col
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
        let said = self
            .the_gui_says(&format!(
                "{{\"op\": \"list-delete\", \"id\": {}, \"row\": {}}}",
                number, row
            ))
            .ok()?;
        Some(the_number_in(&said, "\"value\": ").unwrap_or(0) != 0)
    }
    // ---- gui_list_text
    fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-text\", \"id\": {}, \"row\": {}, \"col\": {}}}",
            number, row, col
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_content
    fn gui_list_content(&mut self, number: u64, selected: bool) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-content\", \"id\": {}, \"selected\": {}}}",
            number, selected
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_list_next
    fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-next\", \"id\": {}, \"start\": {}}}",
            number, start
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the next row was not read: {said}"))
    }
    // ---- gui_tree_count
    fn gui_tree_count(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"tree-count\", \"id\": {}}}", number))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the items were not counted: {said}"))
    }
    // ---- gui_tree_text
    fn gui_tree_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-text\", \"id\": {}, \"item\": {}}}",
            number, item
        ))?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_tree_relation
    fn gui_tree_relation(&mut self, number: u64, item: i64, relation: &str) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-relation\", \"id\": {}, \"item\": {}, \"relation\": {}}}",
            number,
            item,
            quoted(relation)
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the tree was not walked: {said}"))
    }
    // ---- gui_tree_selection
    fn gui_tree_selection(&mut self, number: u64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-selection\", \"id\": {}}}",
            number
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the selection was not read: {said}"))
    }
    // ---- gui_control_pos
    fn gui_control_pos(&mut self, number: u64) -> Result<(i64, i64, i64, i64), String> {
        let said =
            self.the_gui_says(&format!("{{\"op\": \"control-pos\", \"id\": {}}}", number))?;
        let get = |name: &str| {
            the_number_in(&said, name)
                .ok_or_else(|| format!("the place of the control was not read: {said}"))
        };
        Ok((
            get("\"x\": ")?,
            get("\"y\": ")?,
            get("\"w\": ")?,
            get("\"h\": ")?,
        ))
    }
    // ---- gui_caret
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        let said = self.the_gui_says("{\"op\": \"caret\"}")?;
        // "value": null is no caret; "value": [x, y] is the place of it.
        if said.contains("\"value\": null") {
            return Ok(None);
        }
        let get = |name: &str| {
            the_number_in(&said, name)
                .ok_or_else(|| format!("the place of the caret was not read: {said}"))
        };
        Ok(Some((get("\"x\": ")?, get("\"y\": ")?)))
    }
    // ---- gui_number_named
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        let command = format!("{{\"op\": \"resolve\", \"classnn\": {}}}", quoted(classnn));
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the window of the script has no control named {classnn}"))
    }
    // ---- gui_classnn
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        let command = format!("{{\"op\": \"classnn\", \"id\": {number}}}");
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the window of the script has no control with the number {number}"))
    }
    // ---- gui_handle
    fn gui_handle(&mut self, _number: u64) -> Result<i64, String> {
        // The window of the script is drawn by the toolkit of the session,
        // and it has no handle of the machine: the number that names a
        // control of it is the number of this helper.
        Err("the window of the script is drawn by the toolkit, and it has no handle of the machine.".to_string())
    }
    // ---- gui_focused
    fn gui_focused(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"focused\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_selection
    fn gui_selection(&mut self, number: u64) -> Result<String, String> {
        let command = format!("{{\"op\": \"selection\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no selection: {answer}"))
    }
    // ---- gui_cursor
    fn gui_cursor(&mut self, number: u64) -> Result<i64, String> {
        let command = format!("{{\"op\": \"cursor\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no cursor: {answer}"))
    }
    // ---- gui_line_count
    fn gui_line_count(&mut self, number: u64) -> Result<i64, String> {
        let command = format!("{{\"op\": \"lines\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no line count: {answer}"))
    }
    // ---- gui_events
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        // The file the helper was told to write to. Its name is derived from the
        // process, so that two runners on one machine do not read each other's
        // events, and nothing has to be kept: both ends compute it.
        let path = the_events_of_the_window();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            // No file is no events, and that is the common case.
            Err(_) => return Ok(Vec::new()),
        };
        // Taken and cleared: what was read is not read again.
        let _ = std::fs::write(&path, "");
        let events: Vec<String> = text
            .lines()
            .map(str::to_string)
            .filter(|line| !line.is_empty())
            .collect();
        if events.iter().any(|ev| ev == "tray-exit") {
            self.tray_exit_asked = true;
        }
        Ok(events)
    }
    fn window_exe(&mut self, id: i64) -> String {
        let Some(window) = ahk::desktop::WindowsRead::window_by_id(self, id) else {
            return String::new();
        };
        if !window.exe.is_empty() {
            return window.exe;
        }
        #[cfg(target_os = "linux")]
        if window.pid > 0
            && let Ok(path) = std::fs::read_link(format!("/proc/{}/exe", window.pid))
            && let Some(name) = path.file_name()
        {
            return name.to_string_lossy().into_owned();
        }
        String::new()
    }
    fn the_window_under_the_pointer(&mut self, _mode: i64) -> Result<(i64, i64), String> {
        #[cfg(target_os = "linux")]
        if wayland_session()
            && let Ok((x, y)) = ahk::desktop::Pointer::mouse_position(self)
            && let Some(win) = crate::wayland::compositor::window_at_point(x, y)
        {
            return Ok((win.id, 0));
        }
        Ok((0, 0))
    }
    fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
        if window_hwnd == 1 && self.gui.is_some() {
            let focused = ahk::desktop::WindowsRead::gui_focused(self)?;
            if !focused.is_empty() {
                return Ok(Some(focused));
            }
        }
        Ok(None)
    }
    fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
        ahk::desktop::WindowsRead::windows(self)
            .ok()?
            .into_iter()
            .find(|window| window.id == id)
    }
    fn window_parent(&mut self, _id: i64) -> Result<Option<i64>, String> {
        // The machine does not say: the session of the box is Wayland, and
        // the protocol of the compositor has no question about the parent of
        // a surface; the X11 path of this backend reads the client list of
        // the server and not the tree of the windows. The answer is the
        // empty one of the trait, and a criterion `ahk_parent` names no
        // window on the box.
        Ok(None)
    }
    // -- the windows, list views, tree views, image lists and status bars of the v1 --
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        Ok(self.v1_gui.windows_list())
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        Ok(self.v1_gui.is_open(name))
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        self.v1_gui.number_of(name)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.caption(window, number)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        self.v1_gui.number_named(window, name)
    }
    fn v1_gui_handle(&mut self, window: &str, number: u64) -> Result<i64, String> {
        self.v1_gui.control_handle(window, number)
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        self.v1_gui.window_handle(window)
    }
    fn v1_gui_focused(&mut self, window: &str) -> Result<String, String> {
        self.v1_gui.focused(window)
    }
    fn v1_gui_control_pos(
        &mut self,
        window: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        self.v1_gui.control_pos(window, number)
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.classnn(window, number)
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.v1_gui.control_name(window, number)
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        self.v1_gui.name_of_handle(handle)
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        self.v1_gui.submit(window)
    }
    fn v1_lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        self.v1_gui.lv_count(number, mode)
    }
    fn v1_lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        self.v1_gui.lv_next(number, start, mode)
    }
    fn v1_lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.v1_gui.lv_text(number, row, col)
    }
    fn v1_lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.lv_firstvisible(number)
    }
    fn v1_tv_count(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.tv_count(number)
    }
    fn v1_tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.v1_gui.tv_text(number, item)
    }
    fn v1_tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        self.v1_gui.tv_get(number, item, attribute)
    }
    fn v1_tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        self.v1_gui.tv_child(number, parent)
    }
    fn v1_tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.v1_gui.tv_parent(number, item)
    }
    fn v1_tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        self.v1_gui.tv_next(number, item, mode)
    }
    fn v1_tv_selection(&mut self, number: u64) -> Result<i64, String> {
        self.v1_gui.tv_selection(number)
    }
    // ---- the styles of the windows and of the controls
    //
    // WHY the refusals: the style of a window is the number of the bits of
    // a window of Windows, and the machine that keeps them is the X11
    // server: the compositor of a Wayland session draws the windows of the
    // other programs itself, and the bus of the accessibility carries the
    // role of a node and not the style of it. The X11 backend reads the
    // bits from the server and writes them back.
    fn control_style(
        &mut self,
        control: &str,
        title: &str,
        extended: bool,
    ) -> Result<i64, String> {
        if self.title_names_own_gui(title) {
            let number = self.own_control_number(control)?;
            return self.control_style_of_hwnd(number, extended);
        }
        Err("the style of a control is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the bus of the accessibility of this session carries the role \
             of a node and not the style of it."
            .to_string())
    }
    fn control_style_of_hwnd(&mut self, control: i64, extended: bool) -> Result<i64, String> {
        if self.gui.is_some() && control > 0 {
            if extended {
                return Ok(0);
            }
            let visible = ahk::desktop::WindowsChange::gui_flag(self, control as u64, "visible", None)?;
            let enabled = ahk::desktop::WindowsChange::gui_flag(self, control as u64, "enabled", None)?;
            let mut bits: i64 = 0x4000_0000; // WS_CHILD
            if visible != 0 {
                bits |= 0x1000_0000; // WS_VISIBLE
            }
            if enabled == 0 {
                bits |= 0x0800_0000; // WS_DISABLED
            }
            return Ok(bits);
        }
        Err("the style of a control is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the bus of the accessibility of this session carries the role \
             of a node and not the style of it."
            .to_string())
    }
    fn window_style(&mut self, title: &str, extended: bool) -> Result<i64, String> {
        if self.title_names_own_gui(title) {
            if extended {
                let mut ex: i64 = 0;
                if self.gui_always_on_top {
                    ex |= 0x0000_0008; // WS_EX_TOPMOST
                }
                if !self.gui_trans_color.is_empty()
                    || ahk::desktop::Screen::gui_opacity(self, None)
                        .ok()
                        .flatten()
                        .is_some()
                {
                    ex |= 0x0008_0000; // WS_EX_LAYERED
                }
                return Ok(ex);
            }
            let mut bits: i64 = 0x1000_0000; // WS_VISIBLE
            if !self.gui_enabled {
                bits |= 0x0800_0000; // WS_DISABLED
            }
            if self.gui_caption {
                bits |= 0x00C0_0000; // WS_CAPTION
            }
            if self.gui_resize {
                bits |= 0x0004_0000; // WS_THICKFRAME
            }
            return Ok(bits);
        }
        Err("the style of a window is the number of the bits of a window of Windows: the X11 \
             server keeps them, and the protocols of this session carry the title, the identifier \
             and the state of a window and not the style of it."
            .to_string())
    }
    // ---- the transparency of a window
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        if self.gui.is_some() && id == "1"
            && let Ok(Some(alpha)) = ahk::desktop::Screen::gui_opacity(self, None) {
                return Ok(Some(alpha));
            }
        self.notes.push(
            "the compositor of this session does not publish the alpha of a window of another \
             program: the transparency of it is not known."
                .to_string(),
        );
        Ok(None)
    }
    fn window_trans_color(&mut self, title: &str) -> Result<String, String> {
        if self.title_names_own_gui(title) {
            return Ok(self.gui_trans_color.clone());
        }
        Err("the colour that a window lets through is a thing of Windows: here the transparency \
             of a window is its alpha, and the compositor of this session does not publish the \
             alpha of a window of another program."
            .to_string())
    }
    // ---- the window of the script
    fn script_window(&mut self) -> Result<i64, String> {
        Ok(1)
    }
    // ---- the state of a window
    fn window_set_transparent(&mut self, id: &str, alpha: i64) -> Result<(), String> {
        if self.gui.is_some() && id == "1" {
            ahk::desktop::Screen::gui_opacity(self, Some(alpha))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            Err("the Accessibility of the machine has no attribute for the alpha of a \
                 window of another program, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session does not publish the alpha of a window of another \
             program, and a client cannot change it: the X11 writes the `_NET_WM_WINDOW_OPACITY` \
             of the window."
            .to_string())
    }
    fn window_control_pos(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        if self.gui.is_some() && window_hwnd == 1 && control_hwnd > 0 {
            return ahk::desktop::WindowsRead::gui_control_pos(self, control_hwnd);
        }
        Err(
            "the bus of the accessibility names external controls by ClassNN or text, not by a \
             Win32 control handle: use X11 or the script's own Gui window."
                .to_string(),
        )
    }
    fn control_checked_hwnd(&mut self, control_hwnd: u64) -> Result<i64, String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return ahk::desktop::Screen::gui_checked(self, control_hwnd, None);
        }
        Err(
            "the bus of the accessibility does not expose a Win32 HWND check state on this \
             session."
                .to_string(),
        )
    }
    fn control_choice_hwnd(&mut self, control_hwnd: u64) -> Result<(i64, String), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let idx = ahk::desktop::WindowsRead::gui_control_choice(self, control_hwnd)?;
            let text = ahk::desktop::WindowsRead::gui_control_items(self, control_hwnd)
                .ok()
                .and_then(|items| {
                    idx.checked_sub(1)
                        .and_then(|pos| usize::try_from(pos).ok())
                        .and_then(|pos| items.get(pos).cloned())
                })
                .unwrap_or_default();
            return Ok((idx, text));
        }
        Err(
            "the bus of the accessibility does not expose a Win32 HWND selection on this session."
                .to_string(),
        )
    }
    fn control_find_string_hwnd(
        &mut self,
        control_hwnd: u64,
        needle: &str,
    ) -> Result<i64, String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return ahk::desktop::WindowsRead::gui_combo_find(self, control_hwnd, needle);
        }
        Err(
            "the bus of the accessibility does not search external control items by Win32 HWND \
             on this session."
                .to_string(),
        )
    }
    fn always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        if self.is_own_gui_window(window) {
            return Ok(Some(self.gui_always_on_top));
        }
        self.notes.push(
            "the compositor of this session does not publish the state of a window above the \
             others: it is not known."
                .to_string(),
        );
        Ok(None)
    }
}
impl ahk::desktop::WindowsChange for LabDesktop {
    /// The `#WindowClassMain` and the `#WindowClassGui` of the AHK_H: the
    /// windows of the box are made by the helper of the session, and the
    /// tree does not name their class.
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Err("this desktop does not name the class of the windows of the script".to_string())
    }

    fn menu_create(&mut self) -> Result<u64, String> {
        let id = self.next_menu;
        self.next_menu += 1;
        self.menus.push(LabMenu {
            id,
            items: Vec::new(),
            default: String::new(),
            color: String::new(),
            color_single: false,
        });
        Ok(id)
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.the_menu_mut(menu)?.items.push(LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        });
        Ok(())
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if !name.is_empty()
            && let Some(pos) = find_lab_menu_item(&m.items, name)
        {
            m.items[pos].callback = callback.to_string();
            m.items[pos].submenu = None;
            return Ok(());
        }
        m.items.push(LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        });
        Ok(())
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, name) else {
            return Err("Nonexistent menu item.".to_string());
        };
        m.items.remove(pos);
        Ok(())
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        let Some(pos) = self.menus.iter().position(|m| m.id == menu) else {
            return Err(format!("the menu {menu} is not there"));
        };
        self.menus.remove(pos);
        // Remove any menu items in other menus that used this menu as a submenu.
        for other in &mut self.menus {
            other.items.retain(|item| item.submenu != Some(menu));
        }
        if self.tray_menu == Some(menu) {
            self.tray_menu = None;
        }
        Ok(())
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        let _ = self.menu_delete_the_menu(menu);
        Ok(())
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.items.clear();
        m.default.clear();
        Ok(())
    }
    fn menu_insert(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        above: &str,
    ) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let item = LabMenuItem {
            name: name.to_string(),
            callback: callback.to_string(),
            enabled: true,
            checked: false,
            submenu: None,
            icon: None,
        };
        if above.is_empty() {
            m.items.push(item);
            return Ok(());
        }
        let Some(pos) = find_lab_menu_item(&m.items, above) else {
            return Err("Nonexistent menu item.".to_string());
        };
        m.items.insert(pos, item);
        Ok(())
    }
    fn menu_set_submenu(
        &mut self,
        menu: u64,
        item: &str,
        submenu: u64,
    ) -> Result<(), String> {
        if !self.menus.iter().any(|m| m.id == submenu) {
            return Err(format!("the menu {submenu} is not there"));
        }
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, item) else {
            return Err(format!("the menu item {item:?} is not there"));
        };
        m.items[pos].submenu = Some(submenu);
        Ok(())
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        let Some(pos) = find_lab_menu_item(&m.items, item) else {
            return Err(format!("the menu item {item:?} is not there"));
        };
        if icon.trim().is_empty() {
            m.items[pos].icon = None;
        } else {
            m.items[pos].icon = Some((icon.to_string(), number));
        }
        Ok(())
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        let _ = self.the_menu_mut(menu)?;
        self.tray_menu = Some(menu);
        Ok(())
    }
    fn menu_show_at(&mut self, menu: u64, _x: i32, _y: i32) -> Result<Option<String>, String> {
        let _ = self.the_menu_mut(menu)?;
        if self.gui.is_some() {
            self.menu_attach(menu)?;
            if let Ok(events) = ahk::desktop::WindowsRead::gui_events(self) {
                for event in events {
                    if let Some(cb) = event.strip_prefix("menu:")
                        && !cb.is_empty() {
                            return Ok(Some(cb.to_string()));
                        }
                }
            }
        }
        Ok(None)
    }
    fn menu_rename(&mut self, menu: u64, name: &str, new: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].name = new.to_string();
        }
        Ok(())
    }
    fn menu_enable(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].enabled = on;
        }
        Ok(())
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        if let Some(pos) = find_lab_menu_item(&m.items, name) {
            m.items[pos].checked = on;
        }
        Ok(())
    }
    fn menu_set_default(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.default = name.to_string();
        Ok(())
    }
    fn menu_set_color(&mut self, menu: u64, color: &str, single: bool) -> Result<(), String> {
        let m = self.the_menu_mut(menu)?;
        m.color = color.to_string();
        m.color_single = single;
        Ok(())
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        self.menu_attach(menu)?;
        if let Ok(events) = ahk::desktop::WindowsRead::gui_events(self) {
            for event in events {
                if let Some(cb) = event.strip_prefix("menu:")
                    && !cb.is_empty() {
                        return Ok(Some(cb.to_string()));
                    }
            }
        }
        Ok(None)
    }
    fn menu_show_wait(&mut self, menu: u64, wait: bool) -> Result<Option<String>, String> {
        if wait {
            return self.menu_show(menu);
        }
        // v2.1 modeless menu: popup without blocking the script thread.
        let items = self
            .the_menu_mut(menu)?
            .items
            .iter()
            .map(|item| {
                format!(
                    "[{},{},{},{}]",
                    quoted(&item.name),
                    item.checked,
                    item.enabled,
                    quoted(&item.callback)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        if self.gui.is_some() {
            let command = format!("{{\"op\": \"menu-popup\", \"items\": [{items}], \"wait\": false}}");
            let _ = self.the_gui_says(&command);
        }
        Ok(None)
    }
    fn gui_set_cue(&mut self, _handle: u64, control: &str, cue: &str) -> Result<(), String> {
        let key = control.to_lowercase();
        if let Some(entry) = self.gui_cues.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = cue.to_string();
        } else {
            self.gui_cues.push((key, cue.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"set-cue\", \"control\": {}, \"text\": {}}}",
                quoted(control),
                quoted(cue)
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn gui_on_message(
        &mut self,
        handle: u64,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let target = format!("gui:{handle}");
        self.gui_message_handlers
            .retain(|(t, m, _)| !(t == &target && *m == message));
        if on && !callback.is_empty() {
            self.gui_message_handlers
                .push((target.clone(), message, callback.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"on-message\", \"target\": {}, \"message\": {}, \"callback\": {}, \"on\": {}}}",
                quoted(&target),
                message,
                quoted(callback),
                if on { "true" } else { "false" }
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn gui_control_on_message(
        &mut self,
        control: &str,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let target = control.to_lowercase();
        self.gui_message_handlers
            .retain(|(t, m, _)| !(t == &target && *m == message));
        if on && !callback.is_empty() {
            self.gui_message_handlers
                .push((target.clone(), message, callback.to_string()));
        }
        if self.gui.is_some() {
            let command = format!(
                "{{\"op\": \"on-message\", \"target\": {}, \"message\": {}, \"callback\": {}, \"on\": {}}}",
                quoted(&target),
                message,
                quoted(callback),
                if on { "true" } else { "false" }
            );
            let _ = self.the_gui_says(&command);
        }
        Ok(())
    }
    fn menu_attach(&mut self, menu: u64) -> Result<(), String> {
        let items = self
            .the_menu_mut(menu)?
            .items
            .iter()
            .map(|item| {
                format!(
                    "[{},{},{},{}]",
                    quoted(&item.name),
                    item.checked,
                    item.enabled,
                    quoted(&item.callback)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        self.gui_menu_bar(&format!("[{items}]"))
    }
    // ---- control_set_text
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_set_text(&address, title, control, text)
    }
    // ---- control_click
    fn control_click(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_click(&address, title, control)
    }
    // ---- control_focus
    fn control_focus(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        crate::atspi::control_focus(&address, title, control)
    }
    fn control_choose_index(
        &mut self,
        control: &str,
        title: &str,
        index: i64,
    ) -> Result<bool, String> {
        if index <= 0 {
            return Ok(false);
        }
        let Ok(address) = crate::atspi::address() else {
            return Ok(false);
        };
        match crate::atspi::control_select_child(&address, title, control, (index - 1) as i32)? {
            ahk::desktop::ControlEdit::Done => Ok(true),
            _ => Ok(false),
        }
    }
    // ---- control_send_text
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        if self.gui_is_open() && self.gui_title_is(title) {
            return self.own_control_send_text(control, text);
        }
        box_tools_are_near()?;
        let address = crate::atspi::address()?;
        // The focus first, through the accessibility layer, and then the keys
        // through the keyboard of our own: the two capabilities together.
        match crate::atspi::control_focus(&address, title, control)? {
            ahk::desktop::ControlEdit::Done => {}
            other => return Ok(other),
        }
        ahk::desktop::Keyboard::type_text(self, text)?;
        Ok(ahk::desktop::ControlEdit::Done)
    }
    // ---- activate_window
    /// Bring a window of the session to the front: first try Wayland
    /// compositor IPC (Hyprland, Sway, KDE KWin), then fall back to AT-SPI2.
    fn activate_window(&mut self, window: &ahk::desktop::WindowInfo) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if let Some(outcome) = crate::wayland::compositor::activate_window(window) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine brings a window to the front
            // with the action of raising it.
            crate::macos::accessibility::the_window_is_raised(window.pid, &window.title)
        }
        #[cfg(not(target_os = "macos"))]
        {
            box_tools_are_near()?;
            let address = crate::atspi::address()?;
            crate::atspi::activate(&address, &window.title)
        }
    }
    // ---- gui_open
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        if !ahk::dialogs::the_gui_is_headless() {
            box_tools_are_near()?;
        }
        // One window at a time. The helper replaces the window it holds when it
        // is told to make another, so a second one would silently take the place
        // of the first -- and a script that made two `Gui`s would find one
        // window with no word about it. It fails with the reason instead, which
        // is the rule of this tree; a window that was taken away frees the place
        // again, so `Destroy` and then a new `Gui` works.
        if self.gui.is_some() {
            return Err(
                "this desktop makes one window at a time, and a window of the script is \
                 already there."
                    .to_string(),
            );
        }
        if ahk::dialogs::the_gui_is_headless() {
            self.gui = Some(crate::gui::TheWindow::open_headless());
        } else {
            let helper = the_helper_of_the_window()?;
            self.gui = Some(crate::gui::TheWindow::open(&helper)?);
        }
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let answer = window.send(&format!(
            "{{\"op\": \"window\", \"title\": {}}}",
            quoted(title)
        ))?;
        if !answer.contains("\"ok\": true") {
            return Err(format!("the window of the script was not made: {answer}"));
        }
        // The events of that window go where `gui_events` will look for them.
        let watch = format!(
            "{{\"op\": \"watch\", \"path\": {}}}",
            quoted(&the_events_of_the_window().to_string_lossy())
        );
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let _ = window.send(&watch);
        Ok(1)
    }
    // ---- gui_use
    fn gui_use(&mut self, handle: u64) -> Result<(), String> {
        if handle == 1 && self.gui.is_some() {
            Ok(())
        } else {
            Err("there is no window of the script".to_string())
        }
    }
    // ---- gui_add
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        let window = self
            .gui
            .as_mut()
            .ok_or("there is no window of the script")?;
        let answer = window.send(&format!(
            "{{\"op\": \"add\", \"kind\": {}, \"text\": {}}}",
            quoted(kind),
            quoted(text)
        ))?;
        let id = the_number_in(&answer, "\"id\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        let classnn = the_text_in(&answer, "\"classnn\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        Ok((id as u64, classnn))
    }
    // ---- gui_add_with_options
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        name: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.gui_use(handle)?;
        let multi = kind.eq_ignore_ascii_case("listbox")
            && (style.add & (0x0008 | 0x0800)) != 0
            && (style.remove & (0x0008 | 0x0800)) == 0;
        let check3 = kind.eq_ignore_ascii_case("checkbox")
            && ((style.add & 0x0006) == 0x0006 || (style.add & 0x0005) == 0x0005);
        let group = (style.add & 0x0002_0000) != 0;
        let disabled = (style.add & 0x0800_0000) != 0;
        let hidden = (style.remove & 0x1000_0000) != 0;
        let readonly = kind.eq_ignore_ascii_case("edit") && (style.add & 0x0800) != 0;
        let password = kind.eq_ignore_ascii_case("edit") && (style.add & 0x0020) != 0;
        let checked_json = match style.checked {
            Some(2) if kind.eq_ignore_ascii_case("checkbox") => "-1".to_string(),
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let choose_json = match style.choose {
            Some(c) => c.to_string(),
            None => "null".to_string(),
        };
        let w_json = match place.width {
            Some(ahk::desktop::TheSize::Absolute(w)) => w.to_string(),
            _ => "null".to_string(),
        };
        let h_json = match place.height {
            Some(ahk::desktop::TheSize::Absolute(h)) => h.to_string(),
            _ => "null".to_string(),
        };
        // `classes/gui.rs` follows `gui_add_with_options("ListView", ...)` with
        // explicit `gui_list_insert_col` calls for each column in the array.
        let send_text = if kind.eq_ignore_ascii_case("listview") {
            ""
        } else {
            text
        };
        let answer = self.the_gui_says(&format!(
            "{{\"op\": \"add\", \"kind\": {}, \"text\": {}, \"name\": {}, \
             \"from_options\": true, \"multi\": {}, \"check3\": {}, \"group\": {}, \
             \"disabled\": {}, \"hidden\": {}, \"readonly\": {}, \"password\": {}, \
             \"checked\": {}, \"choose\": {}, \"w\": {}, \"h\": {}}}",
            quoted(kind),
            quoted(send_text),
            quoted(name),
            multi,
            check3,
            group,
            disabled,
            hidden,
            readonly,
            password,
            checked_json,
            choose_json,
            w_json,
            h_json
        ))?;
        let id = the_number_in(&answer, "\"id\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        let classnn = the_text_in(&answer, "\"classnn\": ")
            .ok_or_else(|| format!("the control was not added: {answer}"))?;
        Ok((id as u64, classnn))
    }
    // ---- gui_combo_add
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-add\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not added: {said}"))
        }
    }
    // ---- gui_combo_select
    fn gui_combo_select(
        &mut self,
        number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-select\", \"id\": {}, \"wanted\": {}, \"by_text\": {}}}",
            number,
            quoted(wanted),
            by_text
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not chosen: {said}"))
    }
    // ---- gui_control_select
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"control-select\", \"id\": {}, \"index\": {}}}",
            number, index
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not chosen: {said}"))
        }
    }

    // ---- gui_combo_delete
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-delete\", \"id\": {}, \"wanted\": {}}}",
            number,
            quoted(index)
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the item was not removed: {said}"))
        }
    }
    // ---- gui_combo_dropdown
    fn gui_combo_dropdown(&mut self, number: u64, show: bool) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"combo-dropdown\", \"id\": {}, \"show\": {}}}",
            number, show
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the pop-up was not changed: {said}"))
        }
    }
    // ---- gui_list_add
    fn gui_list_add(&mut self, number: u64, cells: &[String]) -> Result<i64, String> {
        self.gui_list_add_with_options(number, "", cells)
    }
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-add\", \"id\": {}, \"options\": {}, \"cells\": [{}]}}",
            number,
            quoted(options),
            list
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the row was not added: {said}"))
    }
    // ---- gui_list_modify
    fn gui_list_modify(&mut self, number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-modify\", \"id\": {}, \"row\": {}, \"cells\": [{}]}}",
            number, row, list
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the row was not changed: {said}"))
    }
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let list = cells
            .iter()
            .map(|cell| quoted(cell))
            .collect::<Vec<_>>()
            .join(", ");
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"list-modify\", \"id\": {}, \"row\": {}, \"options\": {}, \"cells\": [{}]}}",
            number,
            row,
            quoted(options),
            list
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the row was not changed: {said}"))
    }
    // ---- gui_tree_add
    fn gui_tree_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-add\", \"id\": {}, \"text\": {}, \"parent\": {}, \"options\": {}}}",
            number,
            quoted(text),
            parent,
            quoted(options)
        ))?;
        the_number_in(&said, "\"value\": ").ok_or_else(|| format!("the item was not added: {said}"))
    }
    // ---- gui_tree_modify
    fn gui_tree_modify(&mut self, number: u64, item: i64, options: &str) -> Result<i64, String> {
        self.gui_tree_modify_text(number, item, options, None)
    }
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<i64, String> {
        let text_json = match text {
            Some(t) => quoted(t),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-modify\", \"id\": {}, \"item\": {}, \"options\": {}, \"text\": {}}}",
            number,
            item,
            quoted(options),
            text_json
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not changed: {said}"))
    }
    // ---- gui_tree_delete
    fn gui_tree_delete(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"tree-delete\", \"id\": {}, \"item\": {}}}",
            number, item
        ))?;
        the_number_in(&said, "\"value\": ")
            .ok_or_else(|| format!("the item was not deleted: {said}"))
    }
    // ---- gui_second_value
    fn gui_second_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(text) => format!(
                "{{\"op\": \"second-value\", \"id\": {}, \"text\": {}}}",
                number,
                quoted(text)
            ),
            None => format!("{{\"op\": \"second-value\", \"id\": {}}}", number),
        };
        let said = self.the_gui_says(&command)?;
        Ok(the_text_in(&said, "\"value\": ").unwrap_or_default())
    }
    // ---- gui_menu_bar
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!("{{\"op\": \"menu-bar\", \"items\": {}}}", json))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the menu bar was not shown: {said}"))
        }
    }
    // ---- gui_show
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        self.the_gui_says("{\"op\": \"show\"}").map(|_| ())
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
        self.gui_use(handle)?;
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"show-opts\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}, \"hide\": {}, \"mode\": {}, \"centered\": [{}, {}]}}",
            opt(x),
            opt(y),
            opt(width),
            opt(height),
            hide,
            quoted(mode),
            centered.0,
            centered.1
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not shown: {said}"))
        }
    }
    // ---- gui_font
    fn gui_font(&mut self, _handle: u64, options: &str, name: &str) -> Result<(), String> {
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"font\", \"options\": {}, \"name\": {}}}",
            quoted(options),
            quoted(name),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the font of the window was not set: {said}"))
        }
    }
    fn gui_control_font(
        &mut self,
        handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.gui_use(handle)?;
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"control-font\", \"id\": {}, \"options\": {}, \"name\": {}}}",
            number,
            quoted(options),
            quoted(name),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the font of the control was not set: {said}"))
        }
    }
    fn gui_back_color(&mut self, handle: u64, color: &str) -> Result<(), String> {
        self.gui_use(handle)?;
        let said = self.the_gui_says(&format!(
            "{{\"op\": \"back-color\", \"color\": {}}}",
            quoted(color),
        ))?;
        if said.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the background colour of the window was not set: {said}"))
        }
    }
    fn dbg_gui_snapshot(&mut self) -> Vec<ahk::desktop::DebugGuiWindowInfo> {
        if self.gui.is_none() {
            return Vec::new();
        }
        let Ok(said) = self.the_gui_says("{\"op\": \"snapshot\"}") else {
            return Vec::new();
        };
        let Ok(parsed) = ahk::json::read(&said) else {
            return Vec::new();
        };
        let title = parsed.field_text("title").unwrap_or("").to_string();
        let visible = parsed
            .get("visible")
            .and_then(ahk::json::Read::as_bool)
            .unwrap_or(false);
        let rect_arr = parsed
            .get("rect")
            .map(ahk::json::Read::array)
            .unwrap_or(&[]);
        let rect = (
            rect_arr.first().and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(1).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(2).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
            rect_arr.get(3).and_then(ahk::json::Read::as_i64).unwrap_or(0) as i32,
        );
        let controls = parsed
            .get("controls")
            .map(ahk::json::Read::array)
            .unwrap_or(&[])
            .iter()
            .map(|c| ahk::desktop::DebugGuiControlInfo {
                hwnd: c.get("id").and_then(ahk::json::Read::as_i64).unwrap_or(0) as u64,
                kind: c.field_text("kind").unwrap_or("").to_string(),
                class_name: c.field_text("classnn").unwrap_or("").to_string(),
                name: c.field_text("classnn").unwrap_or("").to_string(),
                text: c.field_text("text").unwrap_or("").to_string(),
            })
            .collect();
        vec![ahk::desktop::DebugGuiWindowInfo {
            hwnd: 1,
            name: String::new(),
            title,
            class_name: "AutoHotkeyGUI".to_string(),
            visible,
            shown_in_memory: false,
            rect,
            controls,
        }]
    }
    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        if self.gui.is_none() || hwnd.is_some_and(|h| h != 1) {
            return Vec::new();
        }
        let ok = if show {
            self.gui_show(1).is_ok()
        } else {
            self.gui_hide().is_ok()
        };
        if ok { vec![1] } else { Vec::new() }
    }
    // ---- gui_destroy
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        self.the_gui_says("{\"op\": \"destroy\"}").map(|_| ())?;
        // The helper goes with the window: it has nothing left to hold, and
        // letting it go frees the one place a window of the script can have.
        self.gui = None;
        Ok(())
    }
    // ---- gui_value
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(text) => format!(
                "{{\"op\": \"value\", \"id\": {}, \"text\": {}}}",
                number,
                quoted(text)
            ),
            None => format!("{{\"op\": \"value\", \"id\": {}}}", number),
        };
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no value: {answer}"))
    }
    // ---- gui_flag
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        let command = match setting {
            Some(on) => format!(
                "{{\"op\": \"flag\", \"id\": {}, \"name\": {}, \"on\": {}}}",
                number,
                quoted(name),
                if on { "true" } else { "false" }
            ),
            None => format!(
                "{{\"op\": \"flag\", \"id\": {}, \"name\": {}}}",
                number,
                quoted(name)
            ),
        };
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the control of the script gave no flag: {answer}"))
    }
    // ---- gui_control_state
    fn gui_control_state(&mut self, classnn: &str, what: &str, on: bool) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"state\", \"classnn\": {}, \"what\": {}, \"on\": {}}}",
            quoted(classnn),
            quoted(what),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the state of the control was not set: {answer}"))
        }
    }
    // ---- gui_visibility
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"visibility\", \"classnn\": {}, \"on\": {}}}",
            quoted(classnn),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the control was not shown or hidden: {answer}"))
        }
    }
    // ---- gui_option
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        if name.eq_ignore_ascii_case("dpiresize") {
            self.gui_dpi_resize = on;
        }
        let command = format!(
            "{{\"op\": \"option\", \"name\": {}, \"on\": {}}}",
            quoted(name),
            if on { "true" } else { "false" }
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!(
                "the option {name} of the window was not set: {answer}"
            ))
        }
    }
    // ---- gui_hide
    fn gui_hide(&mut self) -> Result<(), String> {
        let answer = self.the_gui_says("{\"op\": \"hide\"}")?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not hidden: {answer}"))
        }
    }
    // ---- gui_focus
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        let command = format!("{{\"op\": \"focus\", \"id\": {}}}", number);
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the focus did not move to the control: {answer}"))
        }
    }
    // ---- gui_size
    fn gui_size(&mut self, number: u64, width: i64, height: i64) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"size\", \"id\": {}, \"w\": {}, \"h\": {}}}",
            number, width, height
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the control of the script was not sized: {answer}"))
        }
    }
    // ---- gui_title
    fn gui_title(&mut self, _handle: u64, setting: Option<&str>) -> Result<String, String> {
        let command = match setting {
            Some(title) => format!("{{\"op\": \"title\", \"set\": {}}}", quoted(title)),
            None => "{\"op\": \"title\"}".to_string(),
        };
        let answer = self.the_gui_says(&command)?;
        the_text_in(&answer, "\"title\": ")
            .ok_or_else(|| format!("the window of the script gave no title: {answer}"))
    }
    // ---- gui_place
    fn gui_place(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), String> {
        let opt = |v: Option<i64>| match v {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let command = format!(
            "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
            opt(x),
            opt(y),
            opt(width),
            opt(height)
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the window of the script was not placed: {answer}"))
        }
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        self.v1_gui.open(name, title)
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.v1_gui.add(window, kind, variable, text, style)
    }
    fn v1_gui_place(
        &mut self,
        window: &str,
        number: u64,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(), String> {
        self.v1_gui.place(window, number, place)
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
        let screen = self.screen;
        self.v1_gui
            .window_place(window, x, y, width, height, centered_x, centered_y, screen)
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        self.v1_gui.value(window, number, setting)
    }
    fn v1_gui_flag(
        &mut self,
        window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        self.v1_gui.flag(window, number, what, setting)
    }
    fn v1_gui_visible(&mut self, window: &str, number: u64, on: bool) -> Result<(), String> {
        self.v1_gui.set_visible(window, number, on)
    }
    fn v1_gui_focus(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.v1_gui.focus(window, number)
    }
    fn v1_gui_show(&mut self, window: &str, title: &str) -> Result<(), String> {
        let helper = the_helper_of_the_window().ok();
        self.v1_gui.show(window, title, true, helper.as_deref())
    }
    fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
        let helper = the_helper_of_the_window().ok();
        self.v1_gui.show(window, title, false, helper.as_deref())
    }
    fn v1_gui_auto_size(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.auto_size(window)
    }
    fn v1_gui_hide(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.hide(window)
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.destroy(window)
    }
    fn v1_gui_title(&mut self, window: &str, setting: Option<&str>) -> Result<String, String> {
        self.v1_gui.title(window, setting)
    }
    fn v1_gui_option(
        &mut self,
        window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        self.v1_gui.option(window, name, value, on)
    }
    fn v1_gui_style(
        &mut self,
        window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        self.v1_gui.style(window, extended, style, on)
    }
    fn v1_gui_owner(
        &mut self,
        window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        self.v1_gui.owner(window, owner, parent)
    }
    fn v1_gui_choose(
        &mut self,
        window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.v1_gui.choose(window, number, value, by_text)
    }
    fn v1_gui_tab(&mut self, window: &str, tab: i64) -> Result<(), String> {
        self.v1_gui.tab(window, tab)
    }
    fn v1_gui_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.v1_gui.color(window, color)
    }
    fn v1_gui_control_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.v1_gui.control_color(window, color)
    }
    fn v1_gui_margin(&mut self, window: &str, x: i64, y: i64) -> Result<(), String> {
        self.v1_gui.margin(window, x, y)
    }
    fn v1_gui_font(&mut self, window: &str, options: &str, name: &str) -> Result<(), String> {
        self.v1_gui.font(window, options, name)
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.v1_gui.control_font(window, number)
    }
    fn v1_gui_menu_bar(
        &mut self,
        window: &str,
        name: &str,
        json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        self.v1_gui.menu_bar(window, name, json)
    }
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        _menu: u64,
    ) -> Result<(), String> {
        self.v1_gui.menu_bar_updated(name, json)
    }
    fn v1_gui_use_window(&mut self, window: &str) -> Result<(), String> {
        self.v1_gui.use_window(window);
        Ok(())
    }
    fn v1_lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        self.v1_gui.lv_add(number, options, cells)
    }
    fn v1_lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        self.v1_gui.lv_delete(number, row)
    }
    fn v1_lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        self.v1_gui.lv_modify(number, row, options, cells)
    }
    fn v1_lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        self.v1_gui.lv_modifycol(number, col, options, title)
    }
    fn v1_lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        self.v1_gui.lv_setimagelist(number, list, large)
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        self.v1_gui.sb_set_text(window, number, text, part, style)
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        self.v1_gui.sb_set_parts(window, number, widths)
    }
    fn v1_il_create(&mut self, initial: i32, grow: i32, large: bool) -> Result<i64, String> {
        Ok(self.v1_gui.il_create(initial, grow, large))
    }
    fn v1_il_add(&mut self, list: i64, source: &str, icon_number: i64) -> Result<i64, String> {
        Ok(self.v1_gui.il_add(list, source, icon_number))
    }
    fn v1_il_destroy(&mut self, list: i64) -> Result<bool, String> {
        Ok(self.v1_gui.il_destroy(list))
    }
    fn v1_tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.v1_gui.tv_add(number, text, parent, options)
    }
    fn v1_tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        self.v1_gui.tv_delete(number, item)
    }
    fn v1_tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        self.v1_gui.tv_modify(number, item, options, text)
    }
    fn control_set_style(
        &mut self,
        control: &str,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            let number = self.own_control_number(control)?;
            return self.control_set_style_of_hwnd(number, style, extended);
        }
        Err("the style of a control is the number of the bits of a window of Windows, and the \
             compositor of this session draws the controls of the other programs itself: the bus \
             of the accessibility reads the role of a node and does not write the style of it."
            .to_string())
    }
    fn control_set_style_of_hwnd(
        &mut self,
        control: i64,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.gui.is_some() && control > 0 {
            if !extended {
                let visible = (style & 0x1000_0000) != 0;
                let disabled = (style & 0x0800_0000) != 0;
                ahk::desktop::WindowsChange::gui_flag(self, control as u64, "visible", Some(visible))?;
                ahk::desktop::WindowsChange::gui_flag(self, control as u64, "enabled", Some(!disabled))?;
            }
            return Ok(());
        }
        Err("the style of a control is the number of the bits of a window of Windows, and the \
             compositor of this session draws the controls of the other programs itself: the bus \
             of the accessibility reads the role of a node and does not write the style of it."
            .to_string())
    }
    fn window_set_style(
        &mut self,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            if extended {
                let topmost = (style & 0x0000_0008) != 0;
                self.gui_always_on_top = topmost;
                let _ = ahk::desktop::WindowsChange::gui_option(self, "alwaysontop", topmost);
            } else {
                let caption = (style & 0x00C0_0000) == 0x00C0_0000;
                let resize = (style & 0x0004_0000) != 0;
                let disabled = (style & 0x0800_0000) != 0;
                self.gui_caption = caption;
                self.gui_resize = resize;
                self.gui_enabled = !disabled;
                let _ = ahk::desktop::WindowsChange::gui_option(self, "caption", caption);
                let _ = ahk::desktop::WindowsChange::gui_option(self, "resize", resize);
                let _ = ahk::desktop::WindowsChange::gui_option(self, "disabled", disabled);
            }
            return Ok(());
        }
        Err("the style of a window is the number of the bits of a window of Windows, and the \
             compositor of this session draws the windows of the other programs itself: no client \
             can change the frame of a window that is not its own."
            .to_string())
    }
    fn window_set_trans_color(&mut self, title: &str, color: &str) -> Result<(), String> {
        if self.title_names_own_gui(title) {
            self.gui_trans_color = if color.eq_ignore_ascii_case("off") {
                String::new()
            } else {
                color.to_string()
            };
            return Ok(());
        }
        Err("the colour key of a window is a thing of Windows: the X11 writes the alpha of the \
             window, and the compositor of this session draws the windows of the other programs \
             itself."
            .to_string())
    }
    fn set_window_alpha(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        alpha: i64,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::Screen::gui_opacity(self, Some(alpha))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for the
            // alpha of a window: it publishes the alpha of the windows of
            // the program that made them, and not of the others.
            Err("the Accessibility of the machine has no attribute for the alpha of a \
                 window of another program, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session does not publish the alpha of a window of another \
             program, and a client cannot change it: the X11 writes the `_NET_WM_WINDOW_OPACITY` \
             of the window."
            .to_string())
    }
    // ---- the messages of the machine
    fn watch_a_message(&mut self, number: i64) -> Result<(), String> {
        if !self.watched_messages.contains(&number) {
            self.watched_messages.push(number);
        }
        Ok(())
    }
    fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        if x_display().is_some() {
            let state = if undo { "off" } else { "on" };
            let _ = std::process::Command::new("wmctrl")
                .args(["-k", state])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
        let _ = undo;
        Ok(())
    }
    fn post_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        if window == 1 || window == 0xFFFF {
            self.message_queue.push((message, wparam, lparam));
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_some() && window > 1 {
            return linux_x11_send_client_message(window, message, wparam, lparam);
        }
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::{MacWin32Action, macos_win32_message_action};
            let action = macos_win32_message_action(message, wparam).ok_or_else(|| {
                format!(
                    "macOS has no Win32 message queue for message {message:#x} on foreign window {window}"
                )
            })?;
            if action == MacWin32Action::Custom {
                self.message_queue.push((message, wparam, lparam));
                return Ok(());
            }
            let target = crate::macos::windows::the_windows()?
                .into_iter()
                .find(|w| w.id == window)
                .ok_or_else(|| format!("target macOS window {window} was not found"))?;
            match action {
                MacWin32Action::Close => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_CLOSE_BUTTON,
                ),
                MacWin32Action::Quit => {
                    let _ = Command::new("kill")
                        .args(["-TERM", &target.pid.to_string()])
                        .status();
                    Ok(())
                }
                MacWin32Action::Minimize => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_MINIMIZE_BUTTON,
                ),
                MacWin32Action::Maximize => crate::macos::accessibility::the_button_is_pressed(
                    target.pid,
                    &target.title,
                    crate::macos::ffi::AX_ZOOM_BUTTON,
                ),
                MacWin32Action::Restore => {
                    crate::macos::accessibility::the_window_is_restored(target.pid, &target.title)
                }
                MacWin32Action::Activate => {
                    crate::macos::accessibility::the_window_is_raised(target.pid, &target.title)
                }
                MacWin32Action::Char(ch) => {
                    crate::macos::accessibility::the_char_is_posted_to_pid(target.pid, ch)
                }
                MacWin32Action::Custom => Ok(()),
            }
        }
        #[cfg(not(target_os = "macos"))]
        Err("this session of Wayland has no message of a window: the messages of Windows are the \
             ones of the X11 server (the client message), and the bus of the accessibility carries \
             the events of the session and not the messages of a window."
            .to_string())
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
    // ---- the place of a window
    fn move_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            return ahk::desktop::WindowsChange::gui_place(
                self,
                Some(x),
                Some(y),
                Some(width),
                Some(height),
            );
        }
        #[cfg(target_os = "linux")]
        if let Some(outcome) = linux_compositor_move_window(window, x, y, width, height) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine writes the place and the size
            // of the window of another program.
            crate::macos::accessibility::the_window_is_moved(
                window.pid,
                &window.title,
                x,
                y,
                width,
                height,
            )
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session owns the geometry of the windows, and a client cannot \
             move the window of another program."
            .to_string())
    }
    fn set_window_title(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        title: &str,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::WindowsChange::gui_title(self, 1, Some(title))?;
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine writes the title of a window
            // of another program.
            crate::macos::accessibility::the_title_is_set(window.pid, &window.title, title)
        }
        #[cfg(not(target_os = "macos"))]
        Err("the bus of the accessibility reads the title of a window and does not write it: the \
             protocols of the compositor carry the title of a window, and none of them writes it."
            .to_string())
    }
    fn set_window_region(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        // WHY the name with the underscore: the region is refused on every
        // host of the lab, and the name of the parameter says that the
        // shape of a window is not carried here.
        _region: &ahk::desktop::WindowRegion,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            // The helper of the window draws the window of the script, and
            // it has no shape of its own: the shape of a window is the
            // shape of the frame, and the frame of a window of the script
            // is the one of the helper. The tree refuses with that reason
            // instead of storing a shape that nobody would draw.
            return Err("the program that draws the windows of the script cannot give a shape to \
                        one: the shape of a window is the shape of its frame, and the frame of a \
                        window of the script is drawn by the helper"
                .to_string());
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for the
            // shape of a window: a window of a program is drawn by that
            // program.
            Err("the Accessibility of the machine has no attribute for the shape of a \
                 window of another program, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the shape of a window is the region of the X11 server (the extension SHAPE), and the \
             compositor of this session draws the windows of the other programs themselves: a \
             client cannot give a shape to the window of another program."
            .to_string())
    }
    fn set_always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            self.gui_always_on_top = on;
            return ahk::desktop::WindowsChange::gui_option(self, "alwaysontop", on);
        }
        #[cfg(target_os = "linux")]
        if let Some(outcome) = linux_compositor_pin_window(window, on) {
            return outcome;
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine has no attribute for a window
            // above the others: the state of it is not published and not
            // written.
            Err("the Accessibility of the machine has no state for a window above the \
                 others, and no way to write it."
                .to_string())
        }
        #[cfg(not(target_os = "macos"))]
        Err("the compositor of this session does not publish the state of a window above the \
             others, and a client cannot change it: the protocols of the session carry the title, \
             the identifier and the active state of a window."
            .to_string())
    }
    fn set_window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if self.is_own_gui_window(window) {
            self.gui_enabled = on;
            return ahk::desktop::WindowsChange::gui_option(self, "disabled", !on);
        }
        Err("this session of Wayland has no disabled window: the compositor owns the keyboard and \
             the pointer, and a client cannot take them away from the window of another program."
            .to_string())
    }
    fn set_window_state(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        state: &str,
    ) -> Result<bool, String> {
        if self.is_own_gui_window(window) {
            ahk::desktop::WindowsChange::gui_option(self, state, true)?;
            return Ok(true);
        }
        #[cfg(target_os = "linux")]
        {
            if state.eq_ignore_ascii_case("activate") {
                if let Some(outcome) = crate::wayland::compositor::activate_window(window) {
                    outcome?;
                    return Ok(true);
                }
            } else if let Some(outcome) =
                crate::wayland::compositor::set_window_state(window, state)
            {
                outcome?;
                return Ok(true);
            }
        }
        #[cfg(target_os = "macos")]
        {
            // The Accessibility of the machine closes a window with the
            // button of the title bar, and zooms it with the other one. A
            // state that it cannot do is not handled, and the caller keeps
            // its own way of doing it.
            //
            // WHY the button of the minimize and not the one of the zoom:
            // the yellow button of the title bar minimizes the window into
            // the Dock (`kAXMinimizeButtonAttribute`) and the green one
            // adjusts its size (`kAXZoomButtonAttribute`). A `WinMinimize`
            // that zooms the window is the opposite of the command.
            let wanted = state.to_ascii_lowercase();
            let outcome = match wanted.as_str() {
                "close" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_CLOSE_BUTTON,
                )),
                "minimize" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_MINIMIZE_BUTTON,
                )),
                "maximize" => Some(crate::macos::accessibility::the_button_is_pressed(
                    window.pid,
                    &window.title,
                    crate::macos::ffi::AX_ZOOM_BUTTON,
                )),
                "restore" => Some(crate::macos::accessibility::the_window_is_restored(
                    window.pid,
                    &window.title,
                )),
                "hide" => Some(crate::macos::accessibility::the_application_is_hidden(
                    window.pid,
                    true,
                )),
                "show" => Some(crate::macos::accessibility::the_application_is_hidden(
                    window.pid,
                    false,
                )),
                "activate" => Some(crate::macos::accessibility::the_window_is_raised(
                    window.pid,
                    &window.title,
                )),
                _ => None,
            };
            match outcome {
                Some(outcome) => {
                    outcome?;
                    Ok(true)
                }
                None => Ok(false),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (window, state);
            Ok(false)
        }
    }
    fn control_command_hwnd(
        &mut self,
        control_hwnd: u64,
        sub_command: &str,
        value: &str,
    ) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            return match sub_command {
                "enable" => {
                    ahk::desktop::WindowsChange::gui_flag(self, control_hwnd, "enabled", Some(true))
                        .map(|_| ())
                }
                "disable" => ahk::desktop::WindowsChange::gui_flag(
                    self,
                    control_hwnd,
                    "enabled",
                    Some(false),
                )
                .map(|_| ()),
                "show" => {
                    ahk::desktop::WindowsChange::gui_flag(self, control_hwnd, "visible", Some(true))
                        .map(|_| ())
                }
                "hide" => ahk::desktop::WindowsChange::gui_flag(
                    self,
                    control_hwnd,
                    "visible",
                    Some(false),
                )
                .map(|_| ()),
                "check" => {
                    ahk::desktop::Screen::gui_checked(self, control_hwnd, Some(true)).map(|_| ())
                }
                "uncheck" => {
                    ahk::desktop::Screen::gui_checked(self, control_hwnd, Some(false)).map(|_| ())
                }
                "add" => ahk::desktop::WindowsChange::gui_combo_add(self, control_hwnd, value),
                "delete" => {
                    ahk::desktop::WindowsChange::gui_combo_delete(self, control_hwnd, value)
                }
                "choose" => {
                    let idx = value
                        .trim()
                        .parse::<i64>()
                        .map_err(|_| "invalid item index.".to_string())?;
                    if idx <= 0 {
                        return Err("invalid item index.".to_string());
                    }
                    ahk::desktop::WindowsChange::gui_control_select(self, control_hwnd, idx)
                }
                "choosestring" => {
                    let idx = ahk::desktop::WindowsChange::gui_combo_select(
                        self,
                        control_hwnd,
                        value,
                        true,
                    )?;
                    if idx <= 0 {
                        return Err("item text not found.".to_string());
                    }
                    Ok(())
                }
                "editpaste" => {
                    let command = format!(
                        "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
                        control_hwnd,
                        quoted(value)
                    );
                    self.the_gui_says(&command).map(|_| ())
                }
                "tableft" | "tabright" => {
                    let step = value.trim().parse::<i64>().unwrap_or(1).max(1);
                    let cur = ahk::desktop::WindowsRead::gui_control_choice(self, control_hwnd)?
                        .max(1);
                    let total =
                        ahk::desktop::WindowsRead::gui_control_items(self, control_hwnd)?.len()
                            as i64;
                    if total <= 0 {
                        return Err("tab control has no tabs.".to_string());
                    }
                    let next = if sub_command == "tableft" {
                        (cur - step).clamp(1, total)
                    } else {
                        (cur + step).clamp(1, total)
                    };
                    ahk::desktop::WindowsChange::gui_control_select(self, control_hwnd, next)
                }
                "showdropdown" => {
                    ahk::desktop::WindowsChange::gui_combo_dropdown(self, control_hwnd, true)
                }
                "hidedropdown" => {
                    ahk::desktop::WindowsChange::gui_combo_dropdown(self, control_hwnd, false)
                }
                _ => Err(format!("unknown Control sub-command: {sub_command}")),
            };
        }
        Err(
            "the bus of the accessibility does not deliver Win32 Control sub-commands by HWND \
             to external windows on this session."
                .to_string(),
        )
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
        if self.gui.is_some() && window_hwnd == 1 && control_hwnd > 0 {
            let (cx, cy, cw, ch) =
                ahk::desktop::WindowsRead::gui_control_pos(self, control_hwnd)?;
            if w.is_some() || h.is_some() {
                ahk::desktop::WindowsChange::gui_size(
                    self,
                    control_hwnd,
                    w.unwrap_or(cw),
                    h.unwrap_or(ch),
                )?;
            }
            let x_changed = x.is_some_and(|nx| nx != cx);
            let y_changed = y.is_some_and(|ny| ny != cy);
            if x_changed || y_changed {
                return Err(
                    "the GTK box layout of the script GUI helper places controls automatically \
                     and only honours width/height changes."
                        .to_string(),
                );
            }
            return Ok(());
        }
        Err(
            "the compositor and accessibility bus of this session cannot move external controls \
             by Win32 HWND."
                .to_string(),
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
        let origin = if window_hwnd == 1 && self.gui.is_some() {
            let answer = self.the_gui_says("{\"op\": \"geometry\"}")?;
            let parsed = ahk::json::read(&answer)
                .map_err(|err| format!("failed to parse script GUI geometry: {err:?}"))?;
            let Some(value) = parsed.get("value") else {
                return Err(
                    "the script GUI helper is running without window geometry on this session."
                        .to_string(),
                );
            };
            let arr = value.array();
            if arr.len() < 2 {
                return Err(
                    "the script GUI helper is running without window geometry on this session."
                        .to_string(),
                );
            }
            let wx = arr[0].as_i64().unwrap_or(0);
            let wy = arr[1].as_i64().unwrap_or(0);
            Some((wx, wy))
        } else {
            let target = ahk::desktop::WindowsRead::window_geometry(
                self,
                &format!("ahk_id {window_hwnd}"),
                ahk::desktop::TitleMatch::Starts,
            )?;
            target.map(|geom| (geom.x, geom.y))
        };
        let Some((wx, wy)) = origin else {
            return Err(format!(
                "the compositor of this session does not publish screen geometry for window {window_hwnd}."
            ));
        };
        ahk::desktop::Pointer::click(self, wx + x, wy + y, button, count.max(1)).map(|_| ())
    }
    fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let command = format!(
                "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
                control_hwnd,
                quoted(text)
            );
            return self.the_gui_says(&command).map(|_| ());
        }
        Err(
            "the bus of the accessibility does not accept text by Win32 control HWND on external \
             windows."
                .to_string(),
        )
    }
    fn control_post_key_hwnd(
        &mut self,
        control_hwnd: u64,
        vk: u16,
        _down: bool,
        _up: bool,
    ) -> Result<(), String> {
        if self.gui.is_some() && control_hwnd > 0 {
            let _ = ahk::desktop::WindowsChange::gui_focus(self, control_hwnd);
        }
        Err(format!(
            "this desktop has no Win32 PostMessage key queue for control handle {control_hwnd} \
             (vk {vk:#x})."
        ))
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map_err(|err| format!("failed to locate ahk executable for Window Spy: {err}"))?;
        Command::new(&exe)
            .arg("--spy")
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("failed to launch Window Spy: {err}"))
    }
    fn gui_flash(&mut self, handle: u64, _blink: bool) -> Result<(), String> {
        if self.gui.is_some() && (handle == 0 || handle == 1) {
            return Err(
                "the Wayland GUI helper has no taskbar attention flash protocol; use X11 for \
                 _NET_WM_STATE_DEMANDS_ATTENTION."
                    .to_string(),
            );
        }
        Err("this session has no script Gui window handle to flash.".to_string())
    }
    fn window_menu_select(&mut self, window_hwnd: u64, items: &[String]) -> Result<(), String> {
        if items.is_empty() {
            return Err("MenuSelect requires at least one menu item.".to_string());
        }
        Err(format!(
            "this session does not expose a Win32 menu bar (HMENU) on external window \
             {window_hwnd}."
        ))
    }
}

/// The name of the shape of the cursor, with the name of the dialect.
///
/// The names of the X server are the ones of the font of the cursor, and
/// the names of the dialect are the ones of the Windows: the "left_ptr" of
/// the X server is the "Arrow" of the dialect, and the "xterm" is the
/// "IBeam" of it.
///
/// Measured on the binary of v2.0.19: the `A_Cursor` answers the name of
/// the shape -- "IBeam" for the shape of a field of text.
///
/// WHY it is here and not in the module of the X11: the table is text, and
/// the suite reads it on every host.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd")),
    allow(dead_code)
)]
pub(crate) fn the_shape_of_the_cursor(name: &str) -> Option<&'static str> {
    match name {
        // The server has no name for the cursor of the pointer, and the
        // shape of it is not a thing that the tree can name.
        "" => None,
        "left_ptr" | "default" | "arrow" => Some("Arrow"),
        "xterm" | "text" | "ibeam" => Some("IBeam"),
        "watch" | "wait" => Some("Wait"),
        "left_ptr_watch" | "progress" => Some("AppStarting"),
        "crosshair" | "cross" => Some("Cross"),
        "hand2" | "pointer" | "hand" => Some("Hand"),
        "not-allowed" | "crossed_circle" => Some("No"),
        "fleur" | "move" | "all-scroll" => Some("SizeAll"),
        "sb_v_double_arrow" | "ns-resize" => Some("SizeNS"),
        "sb_h_double_arrow" | "ew-resize" => Some("SizeWE"),
        "top_left_corner" | "nwse-resize" => Some("SizeNWSE"),
        "top_right_corner" | "nesw-resize" => Some("SizeNESW"),
        "question_arrow" | "help" => Some("Help"),
        _ => Some("Unknown"),
    }
}

/// The reason of a server that has no name for the cursor of the pointer.
///
/// WHY it is here and not in the two places: the backend of the X11 and the
/// one of the box say the same thing, and a reason that is written twice is
/// a reason that drifts.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd")),
    allow(dead_code)
)]
pub(crate) const THE_X_SERVER_HAS_NO_NAME: &str = "the X server has no name for the cursor of the pointer: the shape of it is a thing that the server draws.";

/// Query the current X11/XWayland cursor name via `libXfixes.so.3` when `DISPLAY` is set.
#[cfg(target_os = "linux")]
fn linux_xfixes_cursor_shape() -> Result<Option<String>, String> {
    use std::ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_ushort, c_void};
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
    struct XFixesFns {
        open: extern "C" fn(*const c_char) -> *mut c_void,
        close: extern "C" fn(*mut c_void) -> c_int,
        xfree: extern "C" fn(*mut c_void) -> c_int,
        get_img: extern "C" fn(*mut c_void) -> *mut XFixesCursorImage,
    }
    unsafe impl Send for XFixesFns {}
    unsafe impl Sync for XFixesFns {}
    static FNS: std::sync::OnceLock<Option<XFixesFns>> = std::sync::OnceLock::new();
    let fns = FNS.get_or_init(|| unsafe {
        unsafe extern "C" {
            fn dlopen(f: *const c_char, flags: c_int) -> *mut c_void;
            fn dlsym(h: *mut c_void, s: *const c_char) -> *mut c_void;
        }
        let x11 = dlopen(c"libX11.so.6".as_ptr(), 1);
        let xfixes = dlopen(c"libXfixes.so.3".as_ptr(), 1);
        let xfixes = if xfixes.is_null() {
            dlopen(c"libXfixes.so.6".as_ptr(), 1)
        } else {
            xfixes
        };
        if x11.is_null() || xfixes.is_null() {
            return None;
        }
        let open_sym = dlsym(x11, c"XOpenDisplay".as_ptr());
        let close_sym = dlsym(x11, c"XCloseDisplay".as_ptr());
        let free_sym = dlsym(x11, c"XFree".as_ptr());
        let img_sym = dlsym(xfixes, c"XFixesGetCursorImage".as_ptr());
        if open_sym.is_null() || close_sym.is_null() || free_sym.is_null() || img_sym.is_null() {
            return None;
        }
        Some(XFixesFns {
            open: std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char) -> *mut c_void>(
                open_sym,
            ),
            close: std::mem::transmute::<*mut c_void, extern "C" fn(*mut c_void) -> c_int>(
                close_sym,
            ),
            xfree: std::mem::transmute::<*mut c_void, extern "C" fn(*mut c_void) -> c_int>(
                free_sym,
            ),
            get_img: std::mem::transmute::<
                *mut c_void,
                extern "C" fn(*mut c_void) -> *mut XFixesCursorImage,
            >(img_sym),
        })
    });
    let Some(fns) = fns.as_ref() else {
        return Err("this desktop cannot read the cursor (no XFixes)".to_string());
    };
    unsafe {
        let _ = (0 as c_long, 0 as c_uint);
        let display = (fns.open)(std::ptr::null());
        if display.is_null() {
            return Err("the X server of the session could not be opened".to_string());
        }
        let img = (fns.get_img)(display);
        if img.is_null() {
            (fns.close)(display);
            return Err("the cursor image is not readable".to_string());
        }
        let raw_name = if (*img).name.is_null() {
            String::new()
        } else {
            CStr::from_ptr((*img).name).to_string_lossy().into_owned()
        };
        (fns.xfree)(img.cast());
        (fns.close)(display);
        Ok(the_shape_of_the_cursor(&raw_name).map(|shape| shape.to_string()))
    }
}

/// Read the usable monitor work area from Hyprland, Sway, or X11/XWayland `_NET_WORKAREA`.
#[cfg(target_os = "linux")]
fn linux_monitor_work_area(monitor: usize) -> Option<(i64, i64, i64, i64)> {
    // 1. Hyprland (`hyprctl monitors -j`): x, y, width, height, reserved: [L, T, R, B]
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        && let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut rects = Vec::new();
                for block in text.split("\"id\":") {
                    let Some(x) = the_number_in(block, "\"x\": ") else {
                        continue;
                    };
                    let Some(y) = the_number_in(block, "\"y\": ") else {
                        continue;
                    };
                    let Some(w) = the_number_in(block, "\"width\": ") else {
                        continue;
                    };
                    let Some(h) = the_number_in(block, "\"height\": ") else {
                        continue;
                    };
                    let (mut rl, mut rt, mut rr, mut rb) = (0i64, 0i64, 0i64, 0i64);
                    if let Some(pos) = block.find("\"reserved\": [") {
                        let tail = &block[pos + 13..];
                        if let Some(end) = tail.find(']') {
                            let nums: Vec<i64> = tail[..end]
                                .split(',')
                                .filter_map(|s| s.trim().parse::<i64>().ok())
                                .collect();
                            if nums.len() == 4 {
                                rl = nums[0];
                                rt = nums[1];
                                rr = nums[2];
                                rb = nums[3];
                            }
                        }
                    }
                    rects.push((x + rl, y + rt, x + w - rr, y + h - rb));
                }
                if let Some(&area) = rects.get(monitor.saturating_sub(1)) {
                    return Some(area);
                }
            }
    // 2. X11 / XWayland `_NET_WORKAREA` via `xprop`
    if std::env::var_os("DISPLAY").is_some()
        && let Ok(out) = Command::new("xprop")
            .args(["-root", "-notype", "_NET_WORKAREA"])
            .output()
            && out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some((_, rhs)) = text.split_once('=') {
                    let nums: Vec<i64> = rhs
                        .split(',')
                        .filter_map(|s| s.trim().parse::<i64>().ok())
                        .collect();
                    let base = monitor.saturating_sub(1) * 4;
                    if base + 3 < nums.len() {
                        let (x, y, w, h) = (nums[base], nums[base + 1], nums[base + 2], nums[base + 3]);
                        return Some((x, y, x + w, y + h));
                    } else if nums.len() >= 4 {
                        return Some((nums[0], nums[1], nums[0] + nums[2], nums[1] + nums[3]));
                    }
                }
            }
    None
}

/// Capture the Linux screen (or a region) trying `grim` (wlroots/Hyprland/Sway/COSMIC),
/// then `spectacle` (KDE Plasma), `gnome-screenshot` (GNOME), `xdg-desktop-portal`
/// Screenshot D-Bus, and `import` (ImageMagick X11/XWayland). When a full-screen
/// backend is used with a requested region, the PNG is cropped in-process.
#[cfg(not(target_os = "macos"))]
fn linux_capture_screen(
    path: &std::path::Path,
    region: Option<(i64, i64, i64, i64)>,
) -> Result<(), String> {
    let dest = path.to_string_lossy().to_string();
    // 1. `grim` (wlroots, Hyprland, Sway, COSMIC) — supports native `-g` region crop.
    let mut grim = Command::new("grim");
    if let Some((x, y, w, h)) = region {
        grim.arg("-g").arg(format!("{x},{y} {w}x{h}"));
    }
    grim.arg(&dest);
    if let Ok(out) = grim.output()
        && out.status.success() && path.exists() {
            return Ok(());
        }

    // 2. KDE Plasma `spectacle -b -n -f -o <path>` (headless background fullscreen).
    if let Ok(out) = Command::new("spectacle")
        .args(["-b", "-n", "-f", "-o", &dest])
        .output()
        && out.status.success() && path.exists() {
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 3. GNOME `gnome-screenshot -f <path>`.
    if let Ok(out) = Command::new("gnome-screenshot")
        .args(["-f", &dest])
        .output()
        && out.status.success() && path.exists() {
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 4. Universal `xdg-desktop-portal` Screenshot (`org.freedesktop.portal.Screenshot`).
    if let Ok(portal_path) = capture_via_xdg_portal()
        && std::fs::copy(&portal_path, path).is_ok() {
            let _ = std::fs::remove_file(&portal_path);
            if let Some(r) = region {
                crop_png_in_place(path, r)?;
            }
            return Ok(());
        }

    // 5. X11/XWayland ImageMagick `import -window root`.
    if std::env::var_os("DISPLAY").is_some() {
        let mut import = Command::new("import");
        import.args(["-window", "root"]);
        if let Some((x, y, w, h)) = region {
            import.args(["-crop", &format!("{w}x{h}+{x}+{y}")]);
        }
        import.arg(&dest);
        if let Ok(out) = import.output()
            && out.status.success() && path.exists() {
                return Ok(());
            }
    }

    Err("no Linux screenshot tool succeeded (tried grim, spectacle, gnome-screenshot, xdg-desktop-portal, import)".to_string())
}

#[cfg(not(target_os = "macos"))]
fn capture_via_xdg_portal() -> Result<PathBuf, String> {
    let token = format!("ahk_shot_{}", millis());
    let out = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Screenshot.Screenshot",
            "",
            &format!("{{'handle_token': <'{token}'>, 'interactive': <false>}}"),
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    // Portal writes `file:///...` in its Response signal; extract URI if echoed directly.
    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Some(pos) = stdout.find("file://") {
        let rest = &stdout[pos + 7..];
        let end = rest.find(['\'', '"', ' ', ')']).unwrap_or(rest.len());
        let p = PathBuf::from(&rest[..end]);
        if p.exists() {
            return Ok(p);
        }
    }
    Err("xdg-desktop-portal did not return a local screenshot URI synchronously".to_string())
}

#[cfg(not(target_os = "macos"))]
fn crop_png_in_place(path: &std::path::Path, (x, y, w, h): (i64, i64, i64, i64)) -> Result<(), String> {
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let image = crate::picture::png::read(&bytes)?;
    let img_w = image.width as i64;
    let img_h = image.height as i64;
    let x0 = x.clamp(0, img_w) as usize;
    let y0 = y.clamp(0, img_h) as usize;
    let cw = (w.min(img_w - x0 as i64).max(1)) as usize;
    let ch = (h.min(img_h - y0 as i64).max(1)) as usize;
    let mut rgb = Vec::with_capacity(cw * ch * 3);
    for row in 0..ch {
        for col in 0..cw {
            let (r, g, b) = image.colour_at(x0 + col, y0 + row).unwrap_or((0, 0, 0));
            rgb.push(r);
            rgb.push(g);
            rgb.push(b);
        }
    }
    let encoded = crate::picture::png::write_rgb(cw, ch, &rgb)?;
    std::fs::write(path, encoded).map_err(|e| e.to_string())
}

/// Move/resize an external window on Hyprland or Sway when their IPC is active.
#[cfg(target_os = "linux")]
fn linux_compositor_move_window(
    window: &ahk::desktop::WindowInfo,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
) -> Option<Result<(), String>> {
    crate::wayland::compositor::move_window(window, x, y, width, height)
}

/// Pin/unpin an external window (always-on-top) on Hyprland, Sway, or KWin.
#[cfg(target_os = "linux")]
fn linux_compositor_pin_window(
    window: &ahk::desktop::WindowInfo,
    on: bool,
) -> Option<Result<(), String>> {
    crate::wayland::compositor::pin_window(window, on)
}

/// Send an X11 `ClientMessage` to an XWayland/X11 window when `DISPLAY` is set.
#[cfg(target_os = "linux")]
fn linux_x11_send_client_message(
    window: i64,
    message: i64,
    wparam: i64,
    lparam: i64,
) -> Result<(), String> {
    use std::ffi::{c_char, c_int, c_long, c_ulong, c_void};
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct XClientMessageEvent {
        kind: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        message_type: c_ulong,
        format: c_int,
        data: [c_long; 5],
    }
    #[repr(C)]
    union XEventPad {
        msg: XClientMessageEvent,
        pad: [c_long; 24],
    }
    unsafe {
        use std::sync::OnceLock;
        unsafe extern "C" {
            fn dlopen(f: *const c_char, flags: c_int) -> *mut c_void;
            fn dlsym(h: *mut c_void, s: *const c_char) -> *mut c_void;
        }
        static X11: OnceLock<usize> = OnceLock::new();
        let x11 = *X11.get_or_init(|| dlopen(c"libX11.so.6".as_ptr(), 1) as usize) as *mut c_void;
        if x11.is_null() {
            return Err("libX11.so.6 is not available".to_string());
        }
        let open_sym = dlsym(x11, c"XOpenDisplay".as_ptr());
        let close_sym = dlsym(x11, c"XCloseDisplay".as_ptr());
        let atom_sym = dlsym(x11, c"XInternAtom".as_ptr());
        let send_sym = dlsym(x11, c"XSendEvent".as_ptr());
        let flush_sym = dlsym(x11, c"XFlush".as_ptr());
        if open_sym.is_null()
            || close_sym.is_null()
            || atom_sym.is_null()
            || send_sym.is_null()
            || flush_sym.is_null()
        {
            return Err("X11 symbols are unavailable".to_string());
        }
        let open: extern "C" fn(*const c_char) -> *mut c_void = std::mem::transmute(open_sym);
        let close: extern "C" fn(*mut c_void) -> c_int = std::mem::transmute(close_sym);
        let intern: extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong =
            std::mem::transmute(atom_sym);
        let send: extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int =
            std::mem::transmute(send_sym);
        let flush: extern "C" fn(*mut c_void) -> c_int = std::mem::transmute(flush_sym);
        let display = open(std::ptr::null());
        if display.is_null() {
            return Err("could not open X11 display".to_string());
        }
        let atom = intern(display, c"AHK_MESSAGE".as_ptr(), 0);
        let mut ev = XEventPad { pad: [0; 24] };
        ev.msg = XClientMessageEvent {
            kind: 33, // ClientMessage
            serial: 0,
            send_event: 1,
            display,
            window: window as c_ulong,
            message_type: atom,
            format: 32,
            data: [message as c_long, wparam as c_long, lparam as c_long, 0, 0],
        };
        let ok = send(
            display,
            window as c_ulong,
            0,
            0,
            (&mut ev as *mut XEventPad).cast(),
        );
        flush(display);
        close(display);
        if ok == 0 {
            Err("XSendEvent refused the client message".to_string())
        } else {
            Ok(())
        }
    }
}

impl ahk::desktop::Com for LabDesktop {
    // The object model of this session is D-Bus. A name is a bus name, a
    // member is a property or a method of an interface, and the calls go
    // through `busctl`. The object the script holds is a DBusObject.
    fn com_object_of_the_name(&mut self, name: &str) -> Result<ahk::desktop::ComObject, String> {
        if let Some(shim) = crate::com_shims::ComShim::from_prog_id(name) {
            self.com_things.push(ComThing::Shim(shim));
            self.com_refs.push(1);
            return Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The object model of a session of macOS is the one of
            // AppleScript: an object is an application, and its members are
            // asked of it with a `tell application "X" to ...`.
            self.com_things.push(ComThing::Mac(MacObject {
                application: name.to_string(),
                target: None,
            }));
            self.com_refs.push(1);
            Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            // A name of a service of the bus is a name the bus has; a
            // `ProgID` of Windows is not, and the guest of the box makes
            // the object of it. The bus is asked first whether it knows
            // the name, and the guest answers only for the names it does
            // not have. A guest that refuses leaves the reason of the bus.
            #[cfg(target_os = "linux")]
            let paths = the_paths_of_the_bus(name);
            #[cfg(target_os = "linux")]
            if paths.is_none()
                && let Ok(Some(object)) = self.the_object_of_the_guest(name, None)
            {
                return Ok(object);
            }
            #[cfg(target_os = "linux")]
            return self.the_object_of_the_bus(name, "", paths);
            #[cfg(not(target_os = "linux"))]
            self.the_object_of_the_bus(name, "", None)
        }
    }

    fn com_object_of_the_class(
        &mut self,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        if let Some(shim) = crate::com_shims::ComShim::from_prog_id(class) {
            self.com_things.push(ComThing::Shim(shim));
            self.com_refs.push(1);
            return Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The class of an application of a Mac is its name, and an optional
            // interface string names an AppleScript sub-target (e.g. `"front window"`).
            self.com_things.push(ComThing::Mac(MacObject {
                application: class.to_string(),
                target: interface
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string),
            }));
            self.com_refs.push(1);
            Ok(ahk::desktop::ComObject {
                pointer: the_handle_of(self.com_things.len() - 1),
                kind: THE_DISPATCH,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            // A name of a service of the bus is a name the bus has; a
            // `ProgID` of Windows is not, and the guest of the box makes
            // the object of it. The bus is asked first whether it knows
            // the name, and the guest answers only for the names it does
            // not have. A guest that refuses leaves the reason of the bus.
            #[cfg(target_os = "linux")]
            let paths = the_paths_of_the_bus(class);
            #[cfg(target_os = "linux")]
            if paths.is_none()
                && let Ok(Some(object)) = self.the_object_of_the_guest(class, interface)
            {
                return Ok(object);
            }
            #[cfg(target_os = "linux")]
            return self.the_object_of_the_bus(class, interface.unwrap_or(""), paths);
            #[cfg(not(target_os = "linux"))]
            self.the_object_of_the_bus(class, interface.unwrap_or(""), None)
        }
    }

    fn com_object_of_the_running(&mut self, class: &str) -> Result<ahk::desktop::ComObject, String> {
        self.com_object_of_the_name(class)
    }

    fn com_object_of_the_dll(
        &mut self,
        _module: u64,
        _class: &str,
        _interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        // The door of a dll that serves the COM is the one of a file of
        // the PE format, and this desktop loads no library of the machine.
        Err("the dll that serves a class of the COM is a thing of Windows: this desktop loads no library, and no dll of it has a class to give".to_string())
    }

    fn com_object_is_queried(
        &mut self,
        object: &ahk::desktop::ComObject,
        interface: &str,
    ) -> Result<ahk::desktop::ComObject, String> {
        if let Some(place) = self.the_place_of_the_object(object) {
            match &mut self.com_things[place] {
                ComThing::Object(proxy) => {
                    proxy.interface = interface.to_string();
                }
                #[cfg(target_os = "macos")]
                ComThing::Mac(mac) => {
                    mac.target = (!interface.trim().is_empty()).then(|| interface.trim().to_string());
                }
                _ => {}
            }
        }
        Ok(*object)
    }

    fn com_type_of_the_object(
        &mut self,
        object: &ahk::desktop::ComObject,
        _what: &str,
    ) -> Result<String, String> {
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Shim(shim)) = self.com_things.get(place)
        {
            return Ok(shim.type_name().to_string());
        }
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place)
        {
            return Ok(guest.progid.clone());
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(place) = self.the_place_of_the_object(object)
                && let Some(ComThing::Mac(mac)) = self.com_things.get(place)
            {
                return Ok(mac.application.clone());
            }
            Err("the object is not there".to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.the_proxy_of(object)
                .map(|proxy| proxy.bus.clone())
                .ok_or_else(|| "the object is not there".to_string())
        }
    }

    fn com_member(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let what = match what {
                ahk::desktop::MemberWhat::Get => "get",
                ahk::desktop::MemberWhat::Set => "put",
                ahk::desktop::MemberWhat::Call => "call",
            };
            let mut pairs = Vec::with_capacity(arguments.len());
            for argument in arguments {
                pairs.push(self.the_pair_of_the_guest_value(argument)?);
            }
            let (kind, value) = self
                .ensure_raven()
                .map_err(|failure| format!("{failure:?}"))?
                .com_member(guest.id, what, name, &pairs)?;
            return match kind.as_str() {
                "str" => Ok(ahk::desktop::ComAnswer::Text(crate::raven::text_of_hex(
                    &value,
                )?)),
                "int" => value
                    .parse::<f64>()
                    .map(ahk::desktop::ComAnswer::Number)
                    .map_err(|_| format!("the answer has a number that is not one: {value}")),
                "dbl" => crate::raven::double_of_hex(&value).map(ahk::desktop::ComAnswer::Number),
                "bool" => Ok(ahk::desktop::ComAnswer::Number(if value == "1" {
                    1.0
                } else {
                    0.0
                })),
                "obj" | "unk" => {
                    let id = value
                        .parse::<u32>()
                        .map_err(|_| format!("the answer has an id that is not one: {value}"))?;
                    self.com_things.push(ComThing::Guest(GuestObject {
                        id,
                        progid: guest.progid.clone(),
                    }));
                    self.com_refs.push(1);
                    Ok(ahk::desktop::ComAnswer::Object {
                        pointer: the_handle_of(self.com_things.len() - 1),
                        kind: the_kind_of_the_object_of_the_guest(&kind),
                    })
                }
                "empty" => Ok(ahk::desktop::ComAnswer::Empty),
                "arr" => self.decode_guest_array(&value, &guest.progid),
                // A kind the bridge does not read answers the number zero,
                // the way the desktop of Windows answers the kinds it does
                // not read.
                _ => Ok(ahk::desktop::ComAnswer::Number(0.0)),
            };
        }
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Shim(_)))
        {
            let outcome = match self.com_things.get_mut(place) {
                Some(ComThing::Shim(shim)) => shim.invoke(what, name, arguments)?,
                _ => unreachable!(),
            };
            return Ok(match outcome {
                crate::com_shims::ShimOutcome::Answer(answer) => answer,
                crate::com_shims::ShimOutcome::Spawn(child) => {
                    self.com_things.push(ComThing::Shim(child));
                    self.com_refs.push(1);
                    ahk::desktop::ComAnswer::Object {
                        pointer: the_handle_of(self.com_things.len() - 1),
                        kind: THE_DISPATCH,
                    }
                }
            });
        }
        #[cfg(target_os = "macos")]
        {
            // The member of an application of a Mac is a line of AppleScript,
            // the way the member of the bus of Linux is a call of `busctl`.
            let place = self
                .the_place_of_the_object(object)
                .ok_or_else(|| "the object is not there".to_string())?;
            let Some(ComThing::Mac(mac)) = self.com_things.get(place) else {
                return Err("the object is not there".to_string());
            };
            let script = crate::macos::applescript::the_script_of_the_member_targeted(
                &mac.application,
                mac.target.as_deref(),
                what,
                name,
                arguments,
            );
            let answer = crate::macos::applescript::the_script_is_run(&script)?;
            if matches!(what, ahk::desktop::MemberWhat::Set) {
                return Ok(ahk::desktop::ComAnswer::Empty);
            }
            Ok(crate::macos::applescript::the_answer_of_the_script(&answer))
        }
        #[cfg(not(target_os = "macos"))]
        {
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| "the object is not there".to_string())?;
        let iface = if proxy.interface.is_empty() {
            proxy.bus.clone()
        } else {
            proxy.interface.clone()
        };
        let mut cmd = std::process::Command::new("busctl");
        cmd.arg("--user");
        // The names of the properties of the bus are written with their
        // case, and the name that the tree knows is in lower case: the
        // tree asks the bus for the properties of the interface and reads
        // the one that the script asks for.
        let spelled = match what {
            ahk::desktop::MemberWhat::Get | ahk::desktop::MemberWhat::Set => {
                the_name_of_the_property(&proxy.bus, &proxy.path, &iface, name)
                    .unwrap_or_else(|| name.to_string())
            }
            ahk::desktop::MemberWhat::Call => name.to_string(),
        };
        match what {
            ahk::desktop::MemberWhat::Get => {
                cmd.args(["get-property", &proxy.bus, &proxy.path, &iface, &spelled]);
            }
            ahk::desktop::MemberWhat::Set => {
                let (sig, val) = self.the_bus_value_of(arguments.first());
                cmd.args([
                    "set-property",
                    &proxy.bus,
                    &proxy.path,
                    &iface,
                    &spelled,
                    &sig,
                    &val,
                ]);
            }
            ahk::desktop::MemberWhat::Call => {
                cmd.args(["call", &proxy.bus, &proxy.path, &iface, name]);
                let mut sig = String::new();
                let mut vals = Vec::new();
                for arg in arguments {
                    let (s, v) = self.the_bus_value_of(Some(arg));
                    sig.push_str(&s);
                    vals.push(v);
                }
                cmd.arg(&sig);
                cmd.args(&vals);
            }
        }
        match cmd.output() {
            Ok(output) => {
                if !output.status.success() {
                    return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
                }
                if matches!(what, ahk::desktop::MemberWhat::Set) {
                    return Ok(ahk::desktop::ComAnswer::Empty);
                }
                Ok(the_bus_answer(&String::from_utf8_lossy(&output.stdout)))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Fallback for FreeBSD and non-systemd Linux: invoke `dbus-send`
                // on the session bus directly.
                self.dbus_send_member(&proxy.bus, &proxy.path, &iface, what, &spelled, arguments)
            }
            Err(error) => Err(error.to_string()),
        }
        }
    }

    /// A value of the COM is made.
    ///
    /// The machine of Windows has a `VARIANT` to write the value in, and
    /// the number of the value is the address of that memory. A machine
    /// of Linux has no such memory: the tree makes the value and keeps
    /// it, and the handle of it is the place of it in the list of the
    /// desktop, plus one.
    ///
    /// The shape of the answer is the one of the machine of Windows: the
    /// kind of it is the kind that the value was made of, and the number
    /// of it is the handle of the value.
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        // A value of the kind of an object is the pointer of an object of
        // the session: the tree keeps the value, and the object that it
        // names is the one that the value is.
        let made_of = if the_kind_is_of_an_object(kind) {
            match value {
                ahk::desktop::ComValue::Pointer(pointer) => pointer,
                _ => 0,
            }
        } else {
            0
        };
        let (signature, text) = self.the_pair_of_the_value(kind, &value);
        self.com_things.push(ComThing::Value(MadeValue {
            kind,
            signature,
            value: text,
            made_of,
        }));
        self.com_refs.push(1);
        Ok(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind,
        })
    }

    fn com_pointer_is_counted(&mut self, pointer: u64) -> Result<u64, String> {
        let place = the_place_of(pointer).ok_or_else(|| "the pointer is zero".to_string())?;
        let refs = self
            .com_refs
            .get_mut(place)
            .ok_or_else(|| format!("there is no object with the pointer {pointer}"))?;
        if *refs == 0 {
            return Err(format!("the object {pointer} has already been released"));
        }
        *refs += 1;
        Ok(*refs)
    }

    fn com_pointer_is_released(&mut self, pointer: u64) -> Result<u64, String> {
        let place = the_place_of(pointer).ok_or_else(|| "the pointer is zero".to_string())?;
        // The object of the guest is let go of inside the guest when its last
        // reference goes.
        #[cfg(target_os = "linux")]
        if let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
            && self.com_refs.get(place).is_some_and(|refs| *refs <= 1)
            && let Ok(raven) = self.ensure_raven()
        {
            raven.com_release(guest.id);
        }
        let refs = self
            .com_refs
            .get_mut(place)
            .ok_or_else(|| format!("there is no object with the pointer {pointer}"))?;
        *refs = refs.saturating_sub(1);
        if *refs == 0 {
            self.com_monitors.retain(|m| m.object != pointer);
        }
        Ok(*refs)
    }

    fn com_default_is_written(
        &mut self,
        object: &ahk::desktop::ComObject,
        value: ahk::desktop::ComValue,
    ) -> Result<(), String> {
        let place = the_place_of(object.pointer).ok_or_else(|| "the object is not there".to_string())?;
        match self.com_things.get(place).cloned() {
            Some(ComThing::Value(mut made)) => {
                let (sig, text) = self.the_pair_of_the_value(made.kind, &value);
                made.signature = sig;
                made.value = text;
                self.com_things[place] = ComThing::Value(made);
                Ok(())
            }
            Some(ComThing::Object(_)) | Some(ComThing::Shim(_)) | Some(ComThing::Mac(_)) => {
                ahk::desktop::Com::com_member(
                    self,
                    object,
                    ahk::desktop::MemberWhat::Set,
                    "Value",
                    &[value],
                )?;
                Ok(())
            }
            #[cfg(target_os = "linux")]
            Some(ComThing::Guest(_)) => {
                // The member by default is `DISPID_VALUE`, and the bridge
                // reaches it with the empty name: the desktop of Windows
                // invokes the number `0` with `DISPATCH_PROPERTYPUT`.
                ahk::desktop::Com::com_member(
                    self,
                    object,
                    ahk::desktop::MemberWhat::Set,
                    "",
                    &[value],
                )?;
                Ok(())
            }
            None => Err("the object is not there".to_string()),
        }
    }

    fn com_object_is_connected(
        &mut self,
        object: &ahk::desktop::ComObject,
        prefix: &str,
    ) -> Result<(), String> {
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Mac(_)))
        {
            self.com_monitors.retain(|m| m.object != object.pointer);
            let _ = prefix;
            return Ok(());
        }
        // An object that the shim made carries no container of connection
        // points, and the machine refuses it the way it refuses an object
        // of the COM that has none: measured on the binary of v2.0.33, the
        // `Scripting.Dictionary`, the `WScript.Shell`, the
        // `Scripting.FileSystemObject`, the `WinHttp.WinHttpRequest.5.1` and
        // the `ADODB.Stream` all answer "(0x80004002) No such interface
        // supported". The shim used to answer that the connection was made.
        if let Some(place) = self.the_place_of_the_object(object)
            && matches!(self.com_things.get(place), Some(ComThing::Shim(_)))
        {
            // 0x80004002 -- E_NOINTERFACE.
            return Err(crate::com_reason::the_message_of(-2147467262));
        }
        // The events of an object of the guest: the guest is asked what the
        // machine says about the source of the events of the object. An
        // object whose type names no source by default is refused the way
        // the v2.0.33 refuses such an object on Windows -- `E_NOINTERFACE`,
        // measured on the `WinHttp.WinHttpRequest.5.1` -- a refusal of the
        // machine is the refusal of the machine, and an object that names a
        // source is refused by the bridge, which does not carry the events.
        // A guest of an earlier build answers the number of the machine for
        // the question, and the bridge says what it said before.
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let asked = self
                .ensure_raven()
                .map_err(|failure| format!("{failure:?}"))?
                .com_source(guest.id);
            let sentence =
                "the bridge of the guest does not carry the events of an object".to_string();
            return match asked {
                Ok((kind, value)) => match kind.as_str() {
                    "none" => Err(crate::com_reason::the_message_of(-2147467262)),
                    "machine" => {
                        let number = value.trim().trim_start_matches("0x").trim_start_matches("0X");
                        let number = u32::from_str_radix(number, 16).unwrap_or(0x8000_4002) as i32;
                        Err(crate::com_reason::the_message_of(number))
                    }
                    _ => Err(sentence),
                },
                Err(_) => Err(sentence),
            };
        }
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| "the object is not there".to_string())?;
        // Always detach any previous monitor for this object first.
        self.com_monitors.retain(|m| m.object != object.pointer);
        if prefix.is_empty() {
            return Ok(());
        }
        let mut match_rule = format!("type='signal',sender='{}'", proxy.bus);
        if !proxy.path.is_empty() && proxy.path != "/" {
            match_rule.push_str(&format!(",path='{}'", proxy.path));
        }
        if !proxy.interface.is_empty() {
            match_rule.push_str(&format!(",interface='{}'", proxy.interface));
        }
        let mut child = match Command::new("busctl")
            .args(["--user", "monitor", "--match", &match_rule])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Command::new("dbus-monitor")
                .args(["--session", &match_rule])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| format!("the D-Bus signal monitor could not start: {err}"))?,
            Err(error) => {
                return Err(format!("the D-Bus signal monitor could not start: {error}"));
            }
        };
        if let Some(stdout) = child.stdout.take() {
            let events = std::sync::Arc::clone(&self.com_events);
            let prefix = prefix.to_string();
            let handle = object.pointer;
            let kind = object.kind;
            std::thread::spawn(move || {
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(member) = parse_busctl_signal_member(&line)
                        .or_else(|| parse_dbus_monitor_signal_member(&line))
                        && let Ok(mut queue) = events.lock() {
                            queue.push(ahk::desktop::ComEvent {
                                name: format!("{prefix}{member}"),
                                object: handle,
                                kind,
                                arguments: Vec::new(),
                            });
                        }
                }
            });
        }
        self.com_monitors.push(ComMonitor {
            object: object.pointer,
            child,
        });
        Ok(())
    }

    fn com_enum_items(
        &mut self,
        object: &ahk::desktop::ComObject,
    ) -> Result<Option<Vec<(ahk::desktop::ComAnswer, i64)>>, String> {
        let Some(place) = self.the_place_of_the_object(object) else {
            return Ok(None);
        };
        match self.com_things.get(place) {
            Some(ComThing::Shim(shim)) => Ok(shim.enum_items()),
            _ => Ok(None),
        }
    }

    /// The call of a method of the object, by its place in the table.
    ///
    /// The table of an object of the bus is the list of the methods of its
    /// interface, in the order the interface declares them: the
    /// introspection of the bus is that list, and the place of the method
    /// is the place of it in that list.
    ///
    /// The object is the first argument of the call, the way it is on the
    /// machine of Windows: the receiver of the call is the object of the
    /// bus, and the object is not one of the arguments of the method.
    ///
    /// The bus has no memory of the script: an argument that is the
    /// address of a value cannot be written into, and the call says so
    /// instead of answering with a value that is not the one of the
    /// callee.
    ///
    /// The bus has no `HRESULT` either: the failure of a call is the error
    /// of the bus, and the flag of the machine of Windows has nothing to
    /// do here.
    fn com_method_is_called(
        &mut self,
        object: &ahk::desktop::ComObject,
        index: usize,
        arguments: &mut [ahk::dll::NativeArg],
        returns: ahk::dll::NativeType,
        _failure_is_an_error: bool,
    ) -> Result<NativeResult, ahk::dll::NativeFailure> {
        // A method of an object of the guest: the object is the first
        // argument of the call, and the place of the method is its place in
        // the table of the object. A pointer that comes back is an object of
        // the guest: the box keeps it, and the script gets the handle of the
        // place of the desktop.
        #[cfg(target_os = "linux")]
        if let Some(place) = self.the_place_of_the_object(object)
            && let Some(ComThing::Guest(guest)) = self.com_things.get(place).cloned()
        {
            let mut call = NativeCall {
                library: String::new(),
                function: String::new(),
                convention: Convention::Standard,
                returns,
                arguments: arguments.to_vec(),
            };
            let answer = self
                .ensure_raven()
                .map_err(|failure| ahk::dll::NativeFailure::invalid(&failure.reason))?
                .com_method(guest.id, index, &mut call)?;
            for argument in call.arguments.iter_mut().skip(1) {
                if !argument.address
                    || !matches!(argument.kind, NativeType::Ptr | NativeType::UPtr)
                {
                    continue;
                }
                let NativeValue::Bytes(bytes) = &argument.value else {
                    continue;
                };
                if bytes.len() < 8 {
                    continue;
                }
                let mut eight = [0u8; 8];
                eight.copy_from_slice(&bytes[..8]);
                let pointer = u64::from_le_bytes(eight);
                if pointer == 0 {
                    continue;
                }
                let Ok(id) = self
                    .ensure_raven()
                    .map_err(|failure| ahk::dll::NativeFailure::invalid(&failure.reason))?
                    .com_slot(pointer)
                else {
                    continue;
                };
                self.com_things.push(ComThing::Guest(GuestObject {
                    id,
                    progid: guest.progid.clone(),
                }));
                self.com_refs.push(1);
                let handle = the_handle_of(self.com_things.len() - 1);
                argument.value = NativeValue::Bytes(handle.to_le_bytes().to_vec());
            }
            arguments.clone_from_slice(&call.arguments);
            return Ok(answer);
        }
        let proxy = self
            .the_proxy_of(object)
            .ok_or_else(|| ahk::dll::NativeFailure::invalid("the object is not there"))?;
        let interface = if proxy.interface.is_empty() {
            proxy.bus.clone()
        } else {
            proxy.interface.clone()
        };
        let table = the_table_of_the_object(&proxy.bus, &proxy.path, &interface);
        let Some(method) = table.get(index) else {
            return Err(ahk::dll::NativeFailure::invalid(&format!(
                "the object has no method at the place {index}: its table has {} methods.",
                table.len()
            )));
        };
        // The signature and the values of the arguments: the object is the
        // first one, and the bus calls the method on the object.
        let mut signature = String::new();
        let mut values: Vec<String> = Vec::new();
        for argument in arguments.iter().skip(1) {
            if argument.address {
                return Err(ahk::dll::NativeFailure::invalid(
                    "the bus has no memory of the script to write the answer into.",
                ));
            }
            let (letter, value) = self.the_bus_value_of_a_native(argument);
            signature.push_str(&letter);
            values.push(value);
        }
        let mut cmd = std::process::Command::new("busctl");
        cmd.args([
            "--user",
            "call",
            &proxy.bus,
            &proxy.path,
            &interface,
            method.as_str(),
        ]);
        // The signature goes with the arguments: the bus refuses a call
        // that carries an empty signature.
        if !signature.is_empty() {
            cmd.arg(&signature);
            cmd.args(&values);
        }
        // The answer of the bus, in the type that the script asked for.
        let answer = match cmd.output() {
            Ok(output) => {
                if !output.status.success() {
                    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Err(ahk::dll::NativeFailure::invalid(&reason));
                }
                the_bus_answer(&String::from_utf8_lossy(&output.stdout))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut dcmd = std::process::Command::new("dbus-send");
                dcmd.args([
                    "--session",
                    "--print-reply",
                    &format!("--dest={}", proxy.bus),
                    &proxy.path,
                    &format!("{interface}.{method}"),
                ]);
                for (letter, value) in signature.chars().zip(values.iter()) {
                    dcmd.arg(dbus_send_typed_arg(letter, value));
                }
                let output = dcmd
                    .output()
                    .map_err(|err| ahk::dll::NativeFailure::invalid(&err.to_string()))?;
                if !output.status.success() {
                    let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Err(ahk::dll::NativeFailure::invalid(&reason));
                }
                parse_dbus_send_answer(&String::from_utf8_lossy(&output.stdout))
            }
            Err(error) => return Err(ahk::dll::NativeFailure::invalid(&error.to_string())),
        };
        let value = match answer {
            ahk::desktop::ComAnswer::Number(number) => {
                if returns.is_float() {
                    ahk::dll::NativeValue::Float(number)
                } else {
                    ahk::dll::NativeValue::Integer(number as i64)
                }
            }
            ahk::desktop::ComAnswer::Text(text) => {
                ahk::dll::NativeValue::Bytes(ahk::dll::encode(&text, returns))
            }
            ahk::desktop::ComAnswer::Object { .. }
            | ahk::desktop::ComAnswer::Array { .. }
            | ahk::desktop::ComAnswer::Empty => ahk::dll::NativeValue::Integer(0),
        };
        Ok(NativeResult { kind: returns, value })
    }

    fn prepare_com_events_pump(&mut self, wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        let com_events = self.com_events.clone();
        Some(Box::new(move || {
            if wait_ms > 0 {
                let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
                while std::time::Instant::now() < deadline {
                    if let Ok(queue) = com_events.lock()
                        && !queue.is_empty()
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }))
    }

    fn drain_com_events(&mut self) -> Vec<ahk::desktop::ComEvent> {
        self.com_events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }

    fn com_events_are_taken(&mut self, wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        if wait_ms > 0 {
            let deadline = std::time::Instant::now() + Duration::from_millis(wait_ms);
            while std::time::Instant::now() < deadline {
                if let Ok(queue) = self.com_events.lock()
                    && !queue.is_empty() {
                        break;
                    }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        self.com_events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

/// Extract the signal `Member=...` name from a `busctl monitor` header line.
fn parse_busctl_signal_member(line: &str) -> Option<&str> {
    if !line.contains("Type=signal") {
        return None;
    }
    let (_, after) = line.split_once("Member=")?;
    let member = after.split_whitespace().next()?.trim_matches(';');
    if member.is_empty() {
        None
    } else {
        Some(member)
    }
}

/// Extract the signal `member=...` name from a `dbus-monitor --session` line.
fn parse_dbus_monitor_signal_member(line: &str) -> Option<&str> {
    if !line.trim_start().starts_with("signal ") {
        return None;
    }
    let (_, after) = line.split_once("member=")?;
    let member = after.split_whitespace().next()?.trim_matches(';');
    (!member.is_empty()).then_some(member)
}

/// Format a D-Bus signature + value pair as a `dbus-send` typed argument.
fn dbus_send_typed_arg(sig_letter: char, value: &str) -> String {
    match sig_letter {
        'b' => format!("boolean:{value}"),
        'i' => format!("int32:{value}"),
        'u' => format!("uint32:{value}"),
        'x' => format!("int64:{value}"),
        't' => format!("uint64:{value}"),
        'd' => format!("double:{value}"),
        'o' => format!("objpath:{value}"),
        _ => format!("string:{value}"),
    }
}

/// Parse the value printed by `dbus-send --session --print-reply` into a `ComAnswer`.
fn parse_dbus_send_answer(text: &str) -> ahk::desktop::ComAnswer {
    for raw_line in text.lines().skip(1) {
        let mut line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("variant") {
            line = rest.trim();
        }
        if let Some(rest) = line.strip_prefix("string ") {
            let unquoted = rest.trim().trim_matches('"');
            return ahk::desktop::ComAnswer::Text(unquoted.to_string());
        }
        if let Some(rest) = line.strip_prefix("object path ") {
            let path = rest.trim().trim_matches('"');
            return ahk::desktop::ComAnswer::Text(path.to_string());
        }
        if let Some(rest) = line.strip_prefix("boolean ") {
            return ahk::desktop::ComAnswer::Number(if rest.trim() == "true" { 1.0 } else { 0.0 });
        }
        for prefix in [
            "int16 ", "uint16 ", "int32 ", "uint32 ", "int64 ", "uint64 ", "byte ", "double ",
        ] {
            if let Some(rest) = line.strip_prefix(prefix)
                && let Ok(n) = rest.trim().parse::<f64>() {
                    return ahk::desktop::ComAnswer::Number(n);
                }
        }
    }
    ahk::desktop::ComAnswer::Empty
}

/// Parse `<method name="..."/>` or `<property name="..."/>` names belonging to
/// a specific `<interface name="..."/>` from D-Bus XML introspection output.
fn parse_dbus_xml_interface_members(xml: &str, interface: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let iface_marker = format!("name=\"{interface}\"");
    let mut in_iface = false;
    let tag_prefix = format!("<{tag} ");
    for raw in xml.lines() {
        let line = raw.trim();
        if line.starts_with("<interface ") {
            in_iface = line.contains(&iface_marker);
            continue;
        }
        if line.starts_with("</interface>") {
            in_iface = false;
            continue;
        }
        if in_iface && line.starts_with(&tag_prefix)
            && let Some(start) = line.find("name=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find('"') {
                    out.push(rest[..end].to_string());
                }
            }
    }
    out
}

/// Query D-Bus XML introspection via `dbus-send --session --print-reply`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn dbus_send_introspect_xml(bus: &str, path: &str) -> Option<String> {
    let output = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            &format!("--dest={bus}"),
            path,
            "org.freedesktop.DBus.Introspectable.Introspect",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first_quote = text.find('"')?;
    let last_quote = text.rfind('"')?;
    if last_quote <= first_quote {
        return None;
    }
    Some(text[first_quote + 1..last_quote].replace("\\\"", "\""))
}

impl LabDesktop {
    /// Invoke a D-Bus property Get/Set or method Call using `dbus-send` on hosts
    /// without systemd `busctl` (FreeBSD and non-systemd Linux).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn dbus_send_member(
        &self,
        bus: &str,
        path: &str,
        iface: &str,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        let mut cmd = std::process::Command::new("dbus-send");
        cmd.args([
            "--session",
            "--print-reply",
            &format!("--dest={bus}"),
            path,
        ]);
        match what {
            ahk::desktop::MemberWhat::Get => {
                cmd.args([
                    "org.freedesktop.DBus.Properties.Get",
                    &format!("string:{iface}"),
                    &format!("string:{name}"),
                ]);
            }
            ahk::desktop::MemberWhat::Set => {
                let (sig, val) = self.the_bus_value_of(arguments.first());
                let letter = sig.chars().next().unwrap_or('s');
                cmd.args([
                    "org.freedesktop.DBus.Properties.Set",
                    &format!("string:{iface}"),
                    &format!("string:{name}"),
                    &format!("variant:{}", dbus_send_typed_arg(letter, &val)),
                ]);
            }
            ahk::desktop::MemberWhat::Call => {
                cmd.arg(format!("{iface}.{name}"));
                for arg in arguments {
                    let (sig, val) = self.the_bus_value_of(Some(arg));
                    let letter = sig.chars().next().unwrap_or('s');
                    cmd.arg(dbus_send_typed_arg(letter, &val));
                }
            }
        }
        let output = cmd.output().map_err(|error| {
            format!("neither `busctl` nor `dbus-send` is available for session D-Bus: {error}")
        })?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        if matches!(what, ahk::desktop::MemberWhat::Set) {
            return Ok(ahk::desktop::ComAnswer::Empty);
        }
        Ok(parse_dbus_send_answer(&String::from_utf8_lossy(&output.stdout)))
    }

    /// The object of the bus that the name of a service is.
    ///
    /// Uses `busctl` on systemd Linux and falls back seamlessly to `dbus-send`
    /// on FreeBSD and non-systemd Linux desktops. The paths of the service
    /// are the ones the caller already asked the bus for, when it did.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_object_of_the_bus(
        &mut self,
        name: &str,
        interface: &str,
        paths: Option<Vec<String>>,
    ) -> Result<ahk::desktop::ComObject, String> {
        if !name.contains('.') {
            return Err("(0x800401F3) Invalid class string".to_string());
        }
        let wanted = if interface.is_empty() { name } else { interface };
        let path = match &paths {
            Some(paths) => the_path_of_the_paths(name, wanted, paths),
            None => the_path_of_the_service(name, wanted),
        };
        self.com_things.push(ComThing::Object(DBusObject {
            bus: name.to_string(),
            path,
            interface: interface.to_string(),
        }));
        self.com_refs.push(1);
        Ok(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind: THE_DISPATCH,
        })
    }

    /// The object of a `ProgID` -- or of a class identifier -- that only
    /// exists on Windows, made by the guest of the box (the raven or Wine).
    ///
    /// The answer is `None` when the box has no guest: the caller keeps the
    /// reason of the bus, which is the one the machine gave.
    #[cfg(target_os = "linux")]
    fn the_object_of_the_guest(
        &mut self,
        progid: &str,
        interface: Option<&str>,
    ) -> Result<Option<ahk::desktop::ComObject>, String> {
        if crate::raven::Paths::discover().is_none() {
            return Ok(None);
        }
        let id = self
            .ensure_raven()
            .map_err(|failure| format!("{failure:?}"))?
            .com_create(progid, interface)?;
        self.com_things.push(ComThing::Guest(GuestObject {
            id,
            progid: progid.to_string(),
        }));
        self.com_refs.push(1);
        Ok(Some(ahk::desktop::ComObject {
            pointer: the_handle_of(self.com_things.len() - 1),
            kind: THE_DISPATCH,
        }))
    }

    /// The pair that the bridge of the guest carries for an argument of the
    /// script.
    ///
    /// An object that the guest made travels as the id it has inside the
    /// guest, and the guest hands it to the callee as a `VT_DISPATCH`. An
    /// object of the bus or of the shims is not one the guest holds, and the
    /// bridge does not carry it.
    #[cfg(target_os = "linux")]
    fn the_pair_of_the_guest_value(
        &self,
        value: &ahk::desktop::ComValue,
    ) -> Result<(String, String), String> {
        let ahk::desktop::ComValue::Pointer(pointer) = value else {
            return the_pair_of_a_value(value);
        };
        let object = ahk::desktop::ComObject {
            pointer: *pointer,
            kind: THE_DISPATCH,
        };
        let holds = self
            .the_place_of_the_object(&object)
            .and_then(|place| self.com_things.get(place));
        match holds {
            Some(ComThing::Guest(guest)) => Ok(("obj".to_string(), guest.id.to_string())),
            _ => Err("the bridge of the guest does not carry an object it does not hold".to_string()),
        }
    }

    /// Decode a serialized `SAFEARRAY` reply from `helper.exe` (`<vt>;<lb>:<cnt>,...;<tag>:<val>,...`).
    #[cfg(target_os = "linux")]
    fn decode_guest_array(
        &mut self,
        payload: &str,
        progid: &str,
    ) -> Result<ahk::desktop::ComAnswer, String> {
        let mut sections = payload.splitn(3, ';');
        let kind_str = sections.next().unwrap_or("");
        let dims_str = sections.next().unwrap_or("");
        let items_str = sections.next().unwrap_or("");
        let kind = kind_str
            .parse::<i64>()
            .map_err(|_| format!("the array answer has a kind that is not one: {kind_str}"))?;
        let mut dims = Vec::new();
        if !dims_str.is_empty() {
            for part in dims_str.split(',') {
                let mut pair = part.splitn(2, ':');
                let lb = pair
                    .next()
                    .unwrap_or("0")
                    .parse::<i64>()
                    .map_err(|_| format!("invalid array lbound: {part}"))?;
                let count = pair
                    .next()
                    .unwrap_or("0")
                    .parse::<usize>()
                    .map_err(|_| format!("invalid array count: {part}"))?;
                dims.push((lb, count));
            }
        }
        let mut items = Vec::new();
        if !items_str.is_empty() {
            for entry in items_str.split(',') {
                let mut parts = entry.splitn(2, ':');
                let tag = parts.next().unwrap_or("");
                let val = parts.next().unwrap_or("");
                let answer = match tag {
                    "s" => ahk::desktop::ComAnswer::Text(crate::raven::text_of_hex(val)?),
                    "i" => ahk::desktop::ComAnswer::Number(
                        val.parse::<f64>()
                            .map_err(|_| format!("invalid array integer: {val}"))?,
                    ),
                    "d" => ahk::desktop::ComAnswer::Number(crate::raven::double_of_hex(val)?),
                    "b" => ahk::desktop::ComAnswer::Number(if val == "1" { 1.0 } else { 0.0 }),
                    "o" | "u" => {
                        let id = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid array object id: {val}"))?;
                        self.com_things.push(ComThing::Guest(GuestObject {
                            id,
                            progid: progid.to_string(),
                        }));
                        self.com_refs.push(1);
                        ahk::desktop::ComAnswer::Object {
                            pointer: the_handle_of(self.com_things.len() - 1),
                            kind: if tag == "u" { THE_UNKNOWN } else { THE_DISPATCH },
                        }
                    }
                    "e" => ahk::desktop::ComAnswer::Empty,
                    _ => ahk::desktop::ComAnswer::Number(0.0),
                };
                items.push(answer);
            }
        }
        Ok(ahk::desktop::ComAnswer::Array {
            kind,
            pointer: 0,
            dims,
            items,
        })
    }

    /// The place in the list of the desktop of the object of the bus that
    /// a handle names.    ///
    /// The handle of a thing is the place of it in the list, plus one. A
    /// handle of a value that the tree made names the object of the bus
    /// that the value was made of.
    fn the_place_of_the_object(&self, object: &ahk::desktop::ComObject) -> Option<usize> {
        let mut handle = object.pointer;
        for _ in 0..self.com_things.len() {
            let place = the_place_of(handle)?;
            match self.com_things.get(place)? {
                ComThing::Object(_) | ComThing::Shim(_) | ComThing::Mac(_) => return Some(place),
                #[cfg(target_os = "linux")]
                ComThing::Guest(_) => return Some(place),
                ComThing::Value(value) => {
                    if !the_kind_is_of_an_object(value.kind) {
                        return None;
                    }
                    handle = value.made_of;
                }
            }
        }
        None
    }

    /// The object of the bus that a handle names.
    fn the_proxy_of(&self, object: &ahk::desktop::ComObject) -> Option<DBusObject> {
        let place = self.the_place_of_the_object(object)?;
        match self.com_things.get(place)? {
            ComThing::Object(proxy) => Some(proxy.clone()),
            ComThing::Value(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The path of the object of the bus that a handle names.
    fn the_path_of_the_handle(&self, handle: u64) -> Option<String> {
        let object = ahk::desktop::ComObject {
            pointer: handle,
            kind: THE_DISPATCH,
        };
        let place = self.the_place_of_the_object(&object)?;
        match self.com_things.get(place)? {
            ComThing::Object(proxy) => Some(proxy.path.clone()),
            ComThing::Value(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The value that the tree made that a handle names.
    fn the_made_value(&self, handle: u64) -> Option<&MadeValue> {
        let place = the_place_of(handle)?;
        match self.com_things.get(place)? {
            ComThing::Value(value) => Some(value),
            ComThing::Object(_) | ComThing::Shim(_) | ComThing::Mac(_) => None,
            #[cfg(target_os = "linux")]
            ComThing::Guest(_) => None,
        }
    }

    /// The (signature, value) pair of a value of the COM.
    ///
    /// The signature is the one of the bus, and the value is the text of
    /// it. The kind decides the shape of the value, the way it does on
    /// the machine of Windows: a text is a `BSTR`, and the numbers are
    /// the numbers of their kind. A value of the kind of an object is
    /// the path of the object of the bus that it names.
    fn the_pair_of_the_value(
        &self,
        kind: i64,
        value: &ahk::desktop::ComValue,
    ) -> (String, String) {
        match (kind, value) {
            (THE_BSTR, ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
            (THE_I4, ahk::desktop::ComValue::Number(number)) => {
                ("i".to_string(), (*number as i32).to_string())
            }
            (THE_R8, ahk::desktop::ComValue::Number(number)) => {
                ("d".to_string(), number.to_string())
            }
            (THE_BOOL, ahk::desktop::ComValue::Number(number)) => {
                ("b".to_string(), (number != &0.0).to_string())
            }
            (THE_I8, ahk::desktop::ComValue::Number(number)) => {
                ("x".to_string(), (*number as i64).to_string())
            }
            (_, ahk::desktop::ComValue::Pointer(pointer)) => (
                "o".to_string(),
                self.the_path_of_the_handle(*pointer).unwrap_or_default(),
            ),
            (_, ahk::desktop::ComValue::Number(number)) => ("d".to_string(), number.to_string()),
            (_, ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
        }
    }

    /// The signature and the text of a value that goes into a call of the
    /// bus.
    ///
    /// A value that the tree made is the pair that it keeps, and a
    /// pointer that names an object of the bus is the path of that
    /// object. A number is a double of the bus, and a text is a text.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_bus_value_of(
        &self,
        value: Option<&ahk::desktop::ComValue>,
    ) -> (String, String) {
        match value {
            Some(ahk::desktop::ComValue::Number(number)) => ("d".to_string(), number.to_string()),
            Some(ahk::desktop::ComValue::Text(text)) => ("s".to_string(), text.clone()),
            Some(ahk::desktop::ComValue::Pointer(pointer)) => {
                // The pointer is the handle of a value that the tree
                // made, or the one of an object of the bus.
                if let Some(made) = self.the_made_value(*pointer) {
                    return (made.signature.clone(), made.value.clone());
                }
                match self.the_path_of_the_handle(*pointer) {
                    Some(path) => ("o".to_string(), path),
                    None => ("s".to_string(), String::new()),
                }
            }
            None => ("s".to_string(), String::new()),
        }
    }

    /// The signature and the text of an argument of a call of the bus.
    ///
    /// The type of the argument decides the letter of the signature: a
    /// text is a text of the bus, a number is a number of it, and a
    /// pointer is the path of the object of the bus that it names.
    fn the_bus_value_of_a_native(
        &self,
        argument: &ahk::dll::NativeArg,
    ) -> (String, String) {
        match argument.kind {
            ahk::dll::NativeType::Str
            | ahk::dll::NativeType::WStr
            | ahk::dll::NativeType::AStr => {
                let text = match &argument.value {
                    ahk::dll::NativeValue::Bytes(bytes) => {
                        // The text of a native call is wide, and the tree
                        // knows the width of it.
                        ahk::dll::decode(bytes, argument.kind)
                    }
                    _ => String::new(),
                };
                ("s".to_string(), text)
            }
            ahk::dll::NativeType::Float | ahk::dll::NativeType::Double => {
                let number = match argument.value {
                    ahk::dll::NativeValue::Float(number) => number,
                    ahk::dll::NativeValue::Integer(number) => number as f64,
                    _ => 0.0,
                };
                ("d".to_string(), number.to_string())
            }
            ahk::dll::NativeType::Ptr | ahk::dll::NativeType::UPtr => {
                let pointer = match argument.value {
                    ahk::dll::NativeValue::Integer(number) => number as u64,
                    _ => 0,
                };
                // A pointer is the handle of a value that the tree made, or
                // the one of an object of the bus.
                if let Some(made) = self.the_made_value(pointer) {
                    return (made.signature.clone(), made.value.clone());
                }
                match self.the_path_of_the_handle(pointer) {
                    Some(path) => ("o".to_string(), path),
                    None => ("t".to_string(), pointer.to_string()),
                }
            }
            _ => {
                let number = match argument.value {
                    ahk::dll::NativeValue::Integer(number) => number,
                    ahk::dll::NativeValue::Float(number) => number as i64,
                    _ => 0,
                };
                ("x".to_string(), number.to_string())
            }
        }
    }
}

/// The first handle of a thing of the bus.
///
/// The v2 refuses a COM pointer that is under 65536 -- measured on the
/// binary of v2.0.19: the `ComCall` of a number that small throws
/// "Parameter #2 of ComCall is invalid." -- and the objects of the bus
/// are not pointers of a machine: they are handles of the tree. The
/// handles start where a pointer of a machine starts, so that the rules
/// of the dialect about a COM pointer hold for them.
const THE_FIRST_HANDLE: u64 = 0x1_0000;

/// The handle of the thing that is at a place of the list of the desktop.
fn the_handle_of(place: usize) -> u64 {
    THE_FIRST_HANDLE + place as u64 + 1
}

/// The place of the list of the desktop that a handle names.
fn the_place_of(handle: u64) -> Option<usize> {
    Some(handle.checked_sub(THE_FIRST_HANDLE)?.checked_sub(1)? as usize)
}

/// The kind of an object that the guest answered.
///
/// `obj` is an object that knows dispatch and `unk` is one that does not
/// know it: the kind is the one the machine of Windows answers for the
/// object. No object of the box answers `unk` -- measured with a sweep of
/// the members of the nine classes the guest registers -- so the rule is
/// pinned by the case of this function. The bridge that calls it is the one
/// of Linux; a host that is not Linux compiles the function for its case.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn the_kind_of_the_object_of_the_guest(answer: &str) -> i64 {
    match answer {
        "unk" => THE_UNKNOWN,
        _ => THE_DISPATCH,
    }
}

/// The path of the object of a service of the bus.
///
/// The bus lists the objects of a service with `busctl --user tree`, and
/// the members of one object with the `Introspectable` of it. The path
/// of the object is the path of the object of the service that carries
/// the interface that the script means; and the first object of the
/// service when the script does not mean one, or when none of them
/// carries it.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
fn the_path_of_the_service(bus: &str, interface: &str) -> String {
    the_path_of_the_paths(bus, interface, &the_paths_of_the_service(bus))
}

/// The path of the object of a service of the bus among the paths of it.
///
/// The path is the path of the object of the service that carries the
/// interface that the script means; and the first object of the service
/// when the script does not mean one, or when none of them carries it.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
fn the_path_of_the_paths(bus: &str, interface: &str, paths: &[String]) -> String {
    let Some(first) = paths.first() else {
        // The bus says that the service has only the root object.
        return "/".to_string();
    };
    if paths.len() == 1 {
        return first.clone();
    }
    for path in paths {
        if the_object_carries(bus, path, interface) {
            return path.clone();
        }
    }
    first.clone()
}

/// The paths of the objects of a service of the bus.
///
/// The bus prints them as a tree of the paths of the service, and the
/// path is the last word of the line.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_paths_of_the_service(bus: &str) -> Vec<String> {
    // Fallback via `dbus-send` XML introspection (FreeBSD & non-systemd Linux).
    the_paths_of_the_bus(bus).unwrap_or_else(|| {
        let default_path = format!("/{}", bus.replace('.', "/"));
        vec![default_path, "/".to_string()]
    })
}

/// The paths of the objects of a service of the bus, when the bus knows
/// the name of the service.
///
/// The answer is `None` when the bus does not know the name: a `ProgID`
/// of Windows is not a name of the bus, and the guest of the box is the
/// one that makes the object of it. A host without `busctl` asks the
/// introspection of `dbus-send` whether the bus knows the name.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_paths_of_the_bus(bus: &str) -> Option<Vec<String>> {
    if let Ok(output) = Command::new("busctl").args(["--user", "tree", bus]).output() {
        if !output.status.success() {
            return None;
        }
        return Some(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let word = line.split_whitespace().last()?;
                    let path = if word.starts_with('/') {
                        word
                    } else {
                        let start = word.rfind('/')?;
                        &word[start..]
                    };
                    let clean = path.chars().all(|letter| {
                        letter.is_ascii_alphanumeric() || letter == '_' || letter == '/'
                    });
                    clean.then(|| path.to_string())
                })
                .collect(),
        );
    }
    let default_path = format!("/{}", bus.replace('.', "/"));
    dbus_send_introspect_xml(bus, &default_path).map(|_| vec![default_path, "/".to_string()])
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_object_carries(bus: &str, path: &str, interface: &str) -> bool {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| !line.trim().is_empty() && !line.starts_with("NAME"));
        }
    if let Some(xml) = dbus_send_introspect_xml(bus, path) {
        return xml.contains(&format!("name=\"{interface}\""));
    }
    false
}

/// Whether a kind of a value is the kind of an object.
///
/// The kinds of an object are the `DISPATCH` and the `UNKNOWN`: the value
/// of them is the pointer of an object, and the members of that object
/// are read through it.
fn the_kind_is_of_an_object(kind: i64) -> bool {
    let base = kind & 0x0FFF;
    base == THE_DISPATCH || base == THE_UNKNOWN
}

/// The table of an object of the bus: the methods of its interface, in the
/// order the interface declares them.
fn the_table_of_the_object(bus: &str, path: &str, interface: &str) -> Vec<String> {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split_whitespace();
                    let member = words.next()?.strip_prefix('.')?;
                    if words.next() != Some("method") {
                        return None;
                    }
                    Some(member.to_string())
                })
                .collect();
        }
    if let Some(xml) = dbus_send_introspect_xml(bus, path) {
        return parse_dbus_xml_interface_members(&xml, interface, "method");
    }
    Vec::new()
}

/// The name of a property of an interface of the bus (case-insensitive lookup).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_name_of_the_property(
    bus: &str,
    path: &str,
    interface: &str,
    name: &str,
) -> Option<String> {
    if let Ok(output) = Command::new("busctl")
        .args(["--user", "introspect", bus, path, interface])
        .output()
        && output.status.success() {
            return String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| {
                    let mut words = line.split_whitespace();
                    let member = words.next()?.strip_prefix('.')?;
                    if words.next() != Some("property") {
                        return None;
                    }
                    member
                        .eq_ignore_ascii_case(name)
                        .then(|| member.to_string())
                })
                .next();
        }
    let xml = dbus_send_introspect_xml(bus, path)?;
    parse_dbus_xml_interface_members(&xml, interface, "property")
        .into_iter()
        .find(|m| m.eq_ignore_ascii_case(name))
}

/// The answer of `busctl`: a signature letter and the value after it.
fn the_bus_answer(text: &str) -> ahk::desktop::ComAnswer {
    let text = text.trim();
    let Some((sig, rest)) = text.split_once(' ') else {
        return ahk::desktop::ComAnswer::Text(text.to_string());
    };
    let rest = rest.trim();
    match sig.chars().next() {
        Some('s') | Some('o') | Some('g') => {
            ahk::desktop::ComAnswer::Text(rest.trim_matches('"').to_string())
        }
        Some('b') => ahk::desktop::ComAnswer::Number(if rest.starts_with("true") { 1.0 } else { 0.0 }),
        Some('u') | Some('i') | Some('x') | Some('t') | Some('n') | Some('q') | Some('d') => {
            ahk::desktop::ComAnswer::Number(rest.parse().unwrap_or(0.0))
        }
        _ => ahk::desktop::ComAnswer::Text(rest.to_string()),
    }
}

/// The part of the sound of the mixer that a component names.
///
/// The mixer of the box has a sink -- what plays -- and a source -- what
/// records. The master of the device is the sink, and the microphone is
/// the source.
///
/// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
/// AppleScript, and the mixer of PulseAudio is not there.
#[cfg_attr(target_os = "macos", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThePart {
    /// The sink of the mixer: the master of the device.
    TheSink,
    /// The source of the mixer: the microphone.
    TheSource,
}

/// The part of the sound that the component of the v1 names.
///
/// The v1 treats the "Master" and the "Speakers" as the master of the
/// device, and the "Microphone" is the part that records. The "Wave" is
/// the component that the machine has and that has no control at all:
/// measured on the binary of v1.1.37.02, the `SoundGet, out, Wave, Volume`
/// answers the empty text and the `ErrorLevel` is "Component Doesn't
/// Support This Control Type".
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_part_of_the_v1(component: &str) -> Result<ThePart, ahk::desktop::SoundFailure> {    let wanted = component.trim().to_ascii_lowercase();
    // The name of a component may carry the number of the instance after
    // a colon: the "Microphone:2" is the second microphone.
    let wanted = wanted.split(':').next().unwrap_or_default();
    match wanted {
        "" | "master" | "speakers" => Ok(ThePart::TheSink),
        "microphone" => Ok(ThePart::TheSource),
        "wave" => Err(ahk::desktop::SoundFailure::NoControl),
        _ => Err(ahk::desktop::SoundFailure::NoComponent),
    }
}

/// The part of the sound that the component of the v2 names.
///
/// The component of the v2 is the master of the device -- the empty text
/// -- or the "Microphone". Every other name is a component that the mixer
/// of the machine does not have, and the v2 refuses it with the phrase of
/// its own: the `SoundGetVolume("Master")` of the binary of v2.0.33
/// refuses with "Component not found".
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_part_of_the_v2(component: &str) -> Result<ThePart, String> {
    let wanted = component.trim().to_ascii_lowercase();
    let wanted = wanted.split(':').next().unwrap_or_default();
    match wanted {
        "" => Ok(ThePart::TheSink),
        "microphone" => Ok(ThePart::TheSource),
        _ => Err("Component not found".to_string()),
    }
}

/// The number of the device of the mixer, when the text is one.
///
/// The v1 names the device of the sound by its number -- its place in the
/// list of every device of the machine -- and the tree of the box writes
/// it with a `#` in front, so that a number is not confused with the name
/// of a device. The two are the same place, and the count begins at one.
///
/// WHY the number wins over the name: a device of the mixer whose name is
/// a number is read as the number of it, and the Windows reads it the
/// same way.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
fn the_number_of_the_device(device: &str) -> Option<&str> {
    let text = device.strip_prefix('#').unwrap_or(device);
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    Some(text)
}

/// Whether the control that the name asks for is the mute.
///
/// The control of the v1 is the "Volume" or the "Mute", and the empty text
/// is the volume: measured on the binary of v1.1.37.02, the
/// `SoundGet, out` without a component and without a control answers the
/// volume of the master, and the `SoundGet, out, , Mute` answers the mute
/// of the master.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_mute_is_asked(control: &str) -> Result<bool, ahk::desktop::SoundFailure> {
    let control = control.trim().to_ascii_lowercase();
    if matches!(control.as_str(), "" | "volume" | "vol") {
        return Ok(false);
    }
    if control == "mute" {
        return Ok(true);
    }
    Err(ahk::desktop::SoundFailure::NoControl)
}

impl ahk::desktop::Sound for LabDesktop {
    fn sound_control(
        &mut self,
        component: &str,
        control: &str,
        device: &str,
    ) -> Result<ahk::desktop::SoundControl, ahk::desktop::SoundFailure> {
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::TheSoundControl;
            // The names of the v1 ask for a control of a component: the
            // master is the output of the machine and the microphone is
            // its input.
            let wanted = crate::macos::tools::the_sound_control(component, control)?;
            let input = matches!(
                wanted,
                TheSoundControl::Volume { input: true } | TheSoundControl::Mute { input: true }
            );
            crate::macos::sound::the_mixer_of_the_device(device, input)
                .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
            match wanted {
                TheSoundControl::Volume { .. } => {
                    crate::macos::sound::the_v1_volume_of_device(device, input)
                        .map(ahk::desktop::SoundControl::Volume)
                        .map_err(|_| ahk::desktop::SoundFailure::NoSetting)
                }
                TheSoundControl::Mute { .. } => {
                    crate::macos::sound::the_v1_mute_of_device(device, input)
                        .map(ahk::desktop::SoundControl::Switch)
                        .map_err(|_| ahk::desktop::SoundFailure::NoSetting)
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The names of the v1 ask for a control of a component: the master
        // is the sink of the mixer and the microphone is its source.
        let part = the_part_of_the_v1(component)?;
        let is_the_mute = the_mute_is_asked(control)?;
        // The device of the system is the default sink or the default
        // source, and the mixer of a device that the machine does not have
        // cannot be opened.
        let name = self
            .the_device_of_the_mixer(part, device)
            .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
        if is_the_mute {
            Ok(ahk::desktop::SoundControl::Switch(
                self.the_mute_of_the_mixer(part, &name)
                    .map_err(|_| ahk::desktop::SoundFailure::NoSetting)?,
            ))
        } else {
            Ok(ahk::desktop::SoundControl::Volume(
                self.the_volume_of_the_mixer(part, &name)
                    .map_err(|_| ahk::desktop::SoundFailure::NoSetting)?,
            ))
        }
        }
    }

    fn sound_control_is_set(
        &mut self,
        component: &str,
        control: &str,
        value: f64,
        device: &str,
    ) -> Result<(), ahk::desktop::SoundFailure> {
        #[cfg(target_os = "macos")]
        {
            use crate::macos::tools::TheSoundControl;
            let wanted = crate::macos::tools::the_sound_control(component, control)?;
            let input = matches!(
                wanted,
                TheSoundControl::Volume { input: true } | TheSoundControl::Mute { input: true }
            );
            crate::macos::sound::the_mixer_of_the_device(device, input)
                .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
            match wanted {
                TheSoundControl::Volume { .. } => {
                    crate::macos::sound::the_v1_volume_of_device_is_set(device, input, value)
                        .map_err(|_| ahk::desktop::SoundFailure::NoChange)
                }
                TheSoundControl::Mute { .. } => {
                    crate::macos::sound::the_v1_mute_of_device_is_set(device, input, value != 0.0)
                        .map_err(|_| ahk::desktop::SoundFailure::NoChange)
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v1(component)?;
        let is_the_mute = the_mute_is_asked(control)?;
        let name = self
            .the_device_of_the_mixer(part, device)
            .map_err(|_| ahk::desktop::SoundFailure::NoMixer)?;
        if is_the_mute {
            self.the_mute_of_the_mixer_is_set(part, &name, value != 0.0)
                .map_err(|_| ahk::desktop::SoundFailure::NoChange)
        } else {
            self.the_volume_of_the_mixer_is_set(part, &name, value)
                .map_err(|_| ahk::desktop::SoundFailure::NoChange)
        }
        }
    }

    fn sound_interface_of_the_device(
        &mut self,
        _device: &str,
        _interface: &str,
    ) -> Result<u64, String> {
        Ok(0)
    }
    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        { crate::macos::sound::the_device_named(device).map(Some) }
        #[cfg(not(target_os = "macos"))]
        {
        for kind in ["sinks", "sources"] {
            let listing = self.pactl(&["list", kind])?;
            // The description of a device comes after its name.
            let mut matched = false;
            for line in listing.lines() {
                let Some((key, value)) = line.split_once(':') else {
                    continue;
                };
                match key.trim() {
                    "Name" => matched = value.trim() == device,
                    "Description" if matched => {
                        return Ok(Some(value.trim().to_string()));
                    }
                    _ => {}
                }
            }
        }
        Ok(None)
            }
    }

    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        #[cfg(target_os = "macos")]
        { crate::macos::sound::the_device_names() }
        #[cfg(not(target_os = "macos"))]
        {
        // The mixer of the session knows the device that plays and the one
        // that records, and the name it publishes for them is the long one
        // -- "Radeon High Definition Audio Controller Digital Stereo (HDMI)"
        // -- the way v2 names the device of Windows.
        let plays = self.the_description_of("sinks", "get-default-sink")?;
        let records = self.the_description_of("sources", "get-default-source")?;
        Ok((plays, records))
            }
    }
    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_volume_of_the_device(device, component)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The component of the v2 is the master of the device -- the empty
        // text -- or the microphone, and every other name is a component
        // that the mixer of the machine does not have.
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_volume_of_the_mixer(part, &name)
            }
    }

    fn sound_set_volume(
        &mut self,
        device: &str,
        component: &str,
        volume: f64,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_volume_of_the_device_is_set(device, component, volume)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_volume_of_the_mixer_is_set(part, &name, volume)
            }
    }

    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_mute_of_the_device(device, component)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_mute_of_the_mixer(part, &name)
            }
    }

    fn sound_set_muted(
        &mut self,
        device: &str,
        component: &str,
        muted: bool,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::sound::the_mute_of_the_device_is_set(device, component, muted)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let part = the_part_of_the_v2(component)?;
        let name = self.the_device_of_the_mixer(part, device)?;
        self.the_mute_of_the_mixer_is_set(part, &name, muted)
            }
    }

    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            // The tool of the system is `afplay`, and it plays the file of
            // the sound and waits for the end of it.
            let output = Command::new("afplay")
                .arg(path)
                .output()
                .map_err(|error| format!("the mixer could not play {path:?}: {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "the mixer could not play {path:?}: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Ok(format!("played {path:?}"))
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "freebsd")]
            {
                // Try installed audio players on FreeBSD (`paplay`, `pw-play`, `play`, `aplay`).
                for player in ["paplay", "pw-play", "play", "aplay"] {
                    match Command::new(player).arg(path).output() {
                        Ok(output) if output.status.success() => {
                            return Ok(format!("played {path:?}"));
                        }
                        Ok(output) => {
                            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                            if !err.is_empty() {
                                return Err(format!("the mixer could not play {path:?}: {err}"));
                            }
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(error) => return Err(error.to_string()),
                    }
                }
                Err(
                    "playing audio files on FreeBSD requires `paplay`, `pw-play`, `play` (sox), \
                     or `aplay`, none of which were found in PATH."
                        .to_string(),
                )
            }
            #[cfg(not(target_os = "freebsd"))]
            {
                let command = format!("paplay {}", shell_quote(path));
                let output = Command::new("sh")
                    .arg("-c")
                    .arg(&command)
                    .output()
                    .map_err(|error| error.to_string())?;
                if !output.status.success() {
                    return Err(format!(
                        "the mixer could not play {path:?}: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                Ok(format!("played {path:?}"))
            }
        }
    }

    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        // The tone of v2 comes out of the speaker of the machine. The box
        // has no speaker of its own: the tone is written as a sound file
        // and the mixer of the session plays it.
        #[cfg(target_os = "macos")]
        let path = format!(
            "{}/ahk-tone-{}.wav",
            std::env::temp_dir().to_string_lossy(),
            millis()
        );
        #[cfg(not(target_os = "macos"))]
        let path = format!("/tmp/ahk-tone-{}.wav", millis());
        std::fs::write(&path, tone(frequency, duration_ms)).map_err(|error| error.to_string())?;
        let played = self.sound_play(&path);
        let _ = std::fs::remove_file(&path);
        played.map(|played| format!("{played}, a tone of {frequency} hertz"))
    }
}

impl ahk::desktop::Processes for LabDesktop {
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        Ok(crate::script_endpoint::the_current_pid())
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        crate::script_endpoint::the_start_ticks(pid)
    }

    fn start_script_endpoint(&mut self, script_full_path: &str) -> Result<(), String> {
        crate::script_endpoint::start(&mut self.script_endpoint, script_full_path)
    }

    fn stop_script_endpoint(&mut self) {
        crate::script_endpoint::stop(&mut self.script_endpoint);
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ahk::desktop::ScriptPeer>, String> {
        crate::script_endpoint::running_scripts()
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ahk::desktop::ScriptPeer>, String> {
        Ok(crate::script_endpoint::query_peer(pid))
    }

    fn begin_script_request(
        &mut self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        crate::script_endpoint::begin(&self.script_endpoint, pid, expected_ticks, frame, timeout_ms)
    }

    fn poll_script_request(&mut self, handle: u64) -> ahk::desktop::ScriptRequestState {
        crate::script_endpoint::poll(&self.script_endpoint, handle)
    }

    fn cancel_script_request(&mut self, handle: u64) {
        crate::script_endpoint::cancel(&self.script_endpoint, handle);
    }

    fn take_script_messages(&mut self) -> Vec<ahk::desktop::ScriptMessage> {
        crate::script_endpoint::messages(&self.script_endpoint)
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        crate::script_endpoint::reply(&self.script_endpoint, id, frame);
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        crate::script_endpoint::exits(&self.script_endpoint)
    }

    fn set_run_as(&mut self, user: &str, password: &str, _domain: &str) -> Result<(), String> {
        let trimmed = user.trim();
        if trimmed.is_empty() {
            self.run_as_creds = None;
        } else {
            self.run_as_creds = Some((trimmed.to_string(), password.to_string()));
        }
        Ok(())
    }

    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // warning of the environment is given when the variable is there, and
        // the name that the environment does not have is a name that has no
        // value.
        Ok(std::env::var(name).ok())
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        // The name of a variable of the environment may not be empty, and it
        // may not carry the equal sign: the machine refuses both of them,
        // and it refuses them with a panic when the name is given to it as
        // it is.
        if name.is_empty() {
            return Err("the name of a variable of the environment may not be empty".to_string());
        }
        if name.contains('=') {
            return Err(
                "the name of a variable of the environment may not carry the equal sign"
                    .to_string(),
            );
        }
        // The environment of the runner is its own: the box has one
        // session and one user, and a script that sets a variable of it
        // changes it for the rest of the run. The script runs on one
        // thread, so nothing else is reading the environment while it
        // happens. The name may not carry an '=' nor a null: the set_var
        // of the std panics on them.
        if name.is_empty() || name.contains('=') || name.contains('\0') || value.contains('\0') {
            return Err("Failed".to_string());
        }
        unsafe { std::env::set_var(name, value) };
        Ok(value.to_string())
    }

    /// Every variable of the environment: the `GetEnv` of the AHK_H.
    ///
    /// The value that is not a text of the Unicode is read with the loss:
    /// the reading of the environment may not stop a run.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Ok(std::env::vars_os()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
            .collect())
    }

    /// The text of a message of the system, by the number of it.
    ///
    /// The box has no table of messages of the Windows: the number is the
    /// one of the kernel, and `strerror` of the std reads the table of the
    /// machine, which is the one the C library carries.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        let text = std::io::Error::from_raw_os_error(code as i32).to_string();
        Ok(text)
    }

    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let (_pid, code, stdout, stderr) =
                run_unix_as_user(&user, &password, command, None, true)?;
            return Ok((code, stdout, stderr));
        }
        let output = Command::new("sh")
            .arg("-c")
            .arg(command)
            .output()
            .map_err(|error| error.to_string())?;
        Ok((
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }

    fn launch(&mut self, command: &str, working_dir: &str) -> Result<u32, String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let dir = (!working_dir.is_empty()).then_some(working_dir);
            let (pid, _, _, _) = run_unix_as_user(&user, &password, command, dir, false)?;
            return Ok(pid);
        }
        // The `Run` of the v1 does not wait for the program: it starts it and
        // goes on. The child is left to the machine: dropping the handle does
        // not kill it, and the script may end before the program does.
        let child = the_program(command, working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(child.id())
    }

    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        self.launch(command, working_dir)
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.run_and_wait(command, working_dir)
    }

    fn run_and_wait(
        &mut self,
        command: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let dir = (!working_dir.is_empty()).then_some(working_dir);
            return run_unix_as_user(&user, &password, command, dir, true);
        }
        let child = the_program(command, working_dir)
            .spawn()
            .map_err(|error| error.to_string())?;
        let pid = child.id();
        let output = child
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        Ok((
            pid,
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }

    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        let (pid, code, stdout, stderr) = self.run_and_wait(command, window)?;
        Ok((code, stdout, stderr, pid))
    }

    fn kill_a_process(&mut self, pid: u32) -> Result<(), String> {
        // The signal of the machine: SIGTERM to the pid, the way `close` does.
        match crate::process::close(&pid.to_string())? {
            0 => Err(format!("the process {pid} is not there")),
            _ => Ok(()),
        }
    }

    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        // `/proc/<pid>/stat`: no directory is a process that has exited; a
        // zombie ('Z') or dead ('X') state is exited too, and a zombie
        // carries the code of its exit in the field 52 while its parent
        // has not reaped it. A process that is not our child and that is
        // not a zombie has no code that `/proc` can answer.
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return Ok(Some(ahk::desktop::ProcessState {
                has_exited: true,
                exit_code: None,
                exit_time: None,
            }));
        };
        let state = stat
            .rfind(')')
            .and_then(|close| stat[close + 1..].split_whitespace().next())
            .unwrap_or("");
        let has_exited = matches!(state, "Z" | "X" | "x");
        Ok(Some(ahk::desktop::ProcessState {
            has_exited,
            exit_code: if has_exited {
                the_exit_code_of_the_stat(&stat)
            } else {
                None
            },
            // The kernel keeps no moment of the exit that the tree could
            // read back; the object of the script writes the moment it
            // saw the exit, which is the moment of the wait of KeySharp.
            exit_time: None,
        }))
    }

    fn open_process(&mut self, pid: u32) -> Result<Option<i64>, String> {
        // The kernel of a Unix has no handle of a process: the pid is the
        // handle, and the state of the process is read from `/proc` each
        // time. A pid that is not there is not a process to keep.
        if std::path::Path::new(&format!("/proc/{pid}")).exists() {
            return Ok(Some(pid as i64));
        }
        Ok(None)
    }

    fn the_state_of_a_process_handle(
        &mut self,
        handle: i64,
    ) -> Result<ahk::desktop::ProcessState, String> {
        match self.the_state_of_a_process(handle as u32)? {
            Some(state) => Ok(state),
            None => Err("the machine does not know that process.".to_string()),
        }
    }

    fn close_process(&mut self, _handle: i64) -> Result<(), String> {
        // There is no handle to release: the pid is the handle.
        Ok(())
    }

    /// The command line of a process: the arguments of `/proc/<pid>/cmdline`,    /// which the kernel separates with a zero byte.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        let Ok(bytes) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            return Ok(None);
        };
        let text: Vec<String> = bytes
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).to_string())
            .collect();
        Ok(Some(text.join(" ")))
    }

    /// The working directory of a process: the link `/proc/<pid>/cwd`.
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        match std::fs::read_link(format!("/proc/{pid}/cwd")) {
            Ok(path) => Ok(Some(path.to_string_lossy().to_string())),
            Err(_) => Ok(None),
        }
    }

    fn run_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        let mut child = the_program_with_stdin(program, arguments, working_dir)?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            let _ = sin.write_all(standard_input.as_bytes());
        }
        let pid = child.id();
        let out = child.wait_with_output().map_err(|error| error.to_string())?;
        Ok((
            pid,
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        ))
    }

    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        let mut child = the_program_with_stdin(program, arguments, working_dir)?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            let _ = sin.write_all(standard_input.as_bytes());
        }
        Ok(child.id())
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        _hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        if image.is_empty() {
            return Err("BinRun: the binary image is empty.".to_string());
        }
        if image.starts_with(b"MZ") {
            return Err("this desktop cannot run a Windows PE image directly.".to_string());
        }
        let is_native_exec = image.starts_with(b"\x7fELF")
            || image.starts_with(b"#!")
            || image.starts_with(&[0xCF, 0xFA, 0xED, 0xFE])
            || image.starts_with(&[0xFE, 0xED, 0xFA, 0xCF]);
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ext = if is_native_exec { "bin" } else { "ahk" };
        let path = std::env::temp_dir().join(format!(
            "ahk-binrun-{}-{id}.{ext}",
            std::process::id()
        ));
        // Write and close before exec so Linux does not fail with ETXTBSY.
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&path)
                .map_err(|error| format!("BinRun: cannot stage image: {error}"))?;
            file.write_all(image)
                .map_err(|error| format!("BinRun: cannot write image: {error}"))?;
            file.sync_all()
                .map_err(|error| format!("BinRun: cannot flush image: {error}"))?;
        }
        #[cfg(unix)]
        if is_native_exec {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(&path, perms)
                .map_err(|error| format!("BinRun: cannot make image executable: {error}"))?;
        }
        let mut cmd = if !is_native_exec && let Some(program) = host_exe {
            let mut c = Command::new(program);
            c.arg(&path).args(arguments);
            c
        } else {
            let mut c = Command::new(&path);
            c.args(arguments);
            c
        };
        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                let _ = std::fs::remove_file(&path);
                format!("BinRun: failed to launch binary image: {error}")
            })?;
        Ok(child.id())
    }

    // -- the processes -----------------------------------------------------------
    //
    // The shape of each answer is the one of the binary of v2.0.19, measured
    //; the reading of `/proc` behind it is in `crate::process`.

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
}

/// The program that the `Run` of the v1 starts.
///
/// The command goes through the shell of the machine, the way the `Run` of
/// the tree does: the target of the v1 is a program and its arguments, and
/// the shell is what separates them. The working directory is the one of the
/// second parameter of the command, and it is the working directory of the
/// script when the parameter is empty.
fn the_program(command: &str, working_dir: &str) -> Command {
    let mut program = Command::new("sh");
    program.arg("-c").arg(command);
    if !working_dir.is_empty() {
        program.current_dir(working_dir);
    }
    program
}

/// A program with its arguments and a piped standard input, for the `Run`
/// that feeds a text to the child.
fn the_program_with_stdin(
    program: &str,
    arguments: &[String],
    working_dir: &str,
) -> Result<std::process::Child, String> {
    let mut cmd = Command::new(program);
    cmd.args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !working_dir.is_empty() {
        cmd.current_dir(working_dir);
    }
    cmd.spawn().map_err(|error| error.to_string())
}

/// The filesystem of the longest mount point that a path is under.
///
/// The table of the mounts of the machine is the one of the platform: the
/// `/proc/self/mounts` of a Linux, the call of the kernel of a Mac and the
/// `mount` of a FreeBSD.
fn the_filesystem_of(path: &str) -> Option<String> {
    crate::drives::the_filesystem_of(path)
}

/// The device node that a path is on, from the first column of `df`.
///
/// A filesystem without a device behind it -- `overlay`, a `tmpfs` -- is not
/// a drive a script can hold, and the answer is none.
fn the_device_of(path: &str) -> Option<String> {
    let output = Command::new("df").arg("-P").arg(path).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let source = text.lines().nth(1)?.split_whitespace().next()?.to_string();
    if source == "overlay" || source.starts_with("tmpfs") {
        return None;
    }
    Some(source)
}

/// The kind of a drive, in the word of v2, from the filesystem of it.
///
/// The words are the ones of v2. The mapping is the honest one for a Linux
/// box: a network filesystem is a `Network` drive, an image of a disc is a
/// `CDROM`, a memory filesystem is a `RAMDisk`, and everything else on the
/// machine is `Fixed`.
fn the_kind_of(filesystem: &str) -> String {
    match filesystem {
        "nfs" | "nfs4" | "cifs" | "smb3" | "sshfs" | "9p" | "afs" => "Network",
        "iso9660" | "udf" => "CDROM",
        "tmpfs" | "ramfs" | "devtmpfs" => "RAMDisk",
        _ => "Fixed",
    }
    .to_string()
}

/// The factory of the desktop of a worker on the lab: a desktop of its
/// own, enough for a function that is a pure computation.
fn a_lab_desktop() -> Box<dyn ahk::desktop::Desktop> {
    Box::new(LabDesktop::default())
}

/// The icon of the box of a message of a Mac.
///
/// WHY a function of its own: the icon that the script gives to the tray
/// is the icon of the box of a message, and the session of a Mac has no
/// tray -- the tray of the box is a thing of the session of the box. The
/// rule is read by the suite on every host, and not only on the one CI
/// job that is a Mac.
///
/// WHY the empty name is no icon: the `Menu, Tray, NoIcon` of the v1 takes
/// the icon away, and a box with no icon is the box of the system.
#[cfg(any(target_os = "macos", test))]
fn the_icon_of_the_message_box(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    Some(name.to_string())
}

/// The number of the thread that started the process.
///
/// The kernel's thread id is `gettid` of the C library on Linux, and the
/// number is read once -- on the thread that made the desktop -- and kept:
/// a worker that asks later reads the number of the thread the process
/// started on, which is the `A_MainThreadID` of the fork.
#[cfg(target_os = "linux")]
static THE_MAIN_THREAD: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

/// The number of the thread that started the process.
#[cfg(target_os = "linux")]
pub(crate) fn the_main_thread_id() -> Result<i64, String> {
    Ok(*THE_MAIN_THREAD.get_or_init(|| {
        unsafe extern "C" {
            fn gettid() -> i32;
        }
        unsafe { gettid() as i64 }
    }))
}

impl ahk::desktop::Machine for LabDesktop {
    fn shutdown(&mut self, flags: i64) -> Result<(), String> {
        if std::env::var_os("AHK_DRY_RUN_SHUTDOWN").is_some() {
            return Ok(());
        }
        let user = std::env::var("USER").unwrap_or_default();
        let candidates = unix_shutdown_plan(flags, std::env::consts::OS, &user);
        let mut last_error = String::new();
        for (prog, args) in candidates {
            match Command::new(prog).args(&args).output() {
                Ok(out) if out.status.success() => return Ok(()),
                Ok(out) => {
                    last_error = format!(
                        "{prog} failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                }
                Err(error) => {
                    last_error = format!("{prog}: {error}");
                }
            }
        }
        Err(if last_error.is_empty() {
            "Shutdown failed on this host".to_string()
        } else {
            last_error
        })
    }

    /// Put the icon of the script on the window of the script, and keep it
    /// for the box of a message.
    ///
    /// WHY the name is kept: the box of a message of a Mac is drawn by the
    /// helper of the window, and the icon of the box is the icon of the
    /// script. The icon of the script of the v2 is the one that the tray
    /// shows, and the box of a message of a Mac shows it too.
    fn main_window_set_icon(&mut self, _name: &str, _number: i64) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.icon_of_the_script = Some(_name.to_string());
        }
        Ok(())
    }
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        // The kernel's thread id: gettid of the C library on Linux.
        #[cfg(target_os = "linux")]
        {
            unsafe extern "C" {
                fn gettid() -> i32;
            }
            Ok(unsafe { gettid() } as i64)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("this desktop cannot say the thread it runs on".to_string())
        }
    }
    /// The number of the thread that started the process: the kernel's
    /// thread id of the first thread of the process, read once when the
    /// desktop was made.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        #[cfg(target_os = "linux")]
        {
            the_main_thread_id()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("this desktop cannot say the thread that started it".to_string())
        }
    }
    /// The handle of the module of the executable that runs the script is a
    /// handle of Windows: the machine of the box loads no module, and the
    /// `A_ModuleHandle` of the fork has no answer here.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        Err("this desktop has no module whose handle it can say".to_string())
    }
    /// The cipher of the `CryptAES` of the fork is the CryptoAPI of Windows:
    /// the box has no such provider, and it is not about the desktop at all.
    fn crypt_aes(
        &mut self,
        _data: &mut Vec<u8>,
        _password: &str,
        _encrypt: bool,
        _algorithm: u32,
    ) -> Result<Option<u32>, String> {
        Err("this desktop has no AES of the machine to cipher with".to_string())
    }
    /// The module of the memory of the fork is a PE of Windows: the box has
    /// no loader of modules, and it is not about the desktop at all.
    fn memory_load_library(&mut self, _image: &[u8]) -> Result<i64, String> {
        Err("this desktop cannot load a module into the memory of the machine".to_string())
    }
    /// The exports of a module of the memory are the exports of a PE of
    /// Windows: the box has no such module.
    fn memory_get_proc_address(
        &mut self,
        _module: i64,
        _name: &str,
        _ordinal: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the exports of a module in memory".to_string())
    }
    /// The release of a module of the memory is the release of a PE of
    /// Windows: the box has no such module.
    fn memory_free_library(&mut self, _module: i64) -> Result<(), String> {
        Err("this desktop cannot release a module of the memory of the machine".to_string())
    }
    /// The resources of a module of the memory are the resources of a PE of
    /// Windows: the box has no such module.
    fn memory_find_resource(
        &mut self,
        _module: i64,
        _name: &ahk::desktop::TheNameOfAResource,
        _kind: &ahk::desktop::TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }
    /// The measure of a resource of a module of the memory is the measure of
    /// a resource of a PE of Windows: the box has no such module.
    fn memory_size_of_resource(&mut self, _module: i64, _resource: i64) -> Result<u32, String> {
        Err("this desktop cannot measure the resources of a module in memory".to_string())
    }
    /// The reading of a resource of a module of the memory is the reading of
    /// a resource of a PE of Windows: the box has no such module.
    fn memory_load_resource(&mut self, _module: i64, _resource: i64) -> Result<i64, String> {
        Err("this desktop cannot read the resources of a module in memory".to_string())
    }
    /// The strings of a module of the memory are the strings of a PE of
    /// Windows: the box has no such module.
    fn memory_load_string(
        &mut self,
        _module: i64,
        _id: u32,
        _language: Option<u16>,
    ) -> Result<String, String> {
        Err("this desktop cannot read the strings of a module in memory".to_string())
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
        crate::workers::create(a_lab_desktop, source, dialect, function, args, globals, shared)
    }

    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: std::sync::Arc<ahk::h::threads::live::TheThread>,
        script: ahk::h::threads::live::TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        crate::threads::start(a_lab_desktop, thread, script, dialect)
    }

    fn worker_thread_state(&mut self, id: u64) -> Result<ahk::desktop::WorkerState, String> {
        crate::workers::state(id)
    }

    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        crate::workers::list()
    }

    fn tray_set_icon(&mut self, _name: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_set_icon(_name)
        }
        #[cfg(not(target_os = "linux"))]
        {
            // WHY the icon is kept on a Mac: the session of a Mac has no
            // tray, and the icon that the script gives to the tray is the
            // icon of the box of a message -- the box of a Mac is drawn by
            // the helper of the window, and the icon of the box is the icon
            // of the script. The tray still refuses, and the reason says
            // why.
            #[cfg(target_os = "macos")]
            {
                self.icon_of_the_script = the_icon_of_the_message_box(_name);
            }
            Err("the tray of the session is a thing of the session of the box.".to_string())
        }
    }

    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_of_the_script_is_shown()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err("the tray of the session is a thing of the session of the box.".to_string())
        }
    }

    fn tray_exit_was_asked(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if !self.tray_exit_asked
            && let Ok(text) = std::fs::read_to_string(the_events_of_the_window())
            && text.lines().any(|line| line.trim() == "tray-exit")
        {
            self.tray_exit_asked = true;
        }
        self.tray_exit_asked
    }

    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            self.tray_of_the_script_is_removed()
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(())
        }
    }

    fn windows_directory(&mut self) -> Result<String, String> {
        #[cfg(target_os = "linux")]
        {
            self.windows_directory()
        }
        #[cfg(target_os = "macos")]
        {
            // A Mac has no directory of a Windows, and the root of the
            // machine is what it answers for the one.
            Ok("/".to_string())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            // The machine is a Windows of its own, and it says where its
            // system is.
            std::env::var("SystemRoot").map_err(|error| error.to_string())
        }
    }
    fn program_files(&mut self) -> Result<String, String> {
        #[cfg(target_os = "linux")]
        {
            self.program_files()
        }
        #[cfg(target_os = "macos")]
        {
            // The programs of a Mac are the applications of it, and they
            // are all in the same folder.
            Ok("/Applications".to_string())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            // The machine is a Windows of its own, and it says where the
            // programs of the user are.
            std::env::var("ProgramFiles").map_err(|error| error.to_string())
        }
    }

    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        crate::registry::create_key(key)
    }

    /// The items of a key of the store, for the `Loop, Reg` of the v1.
    fn registry_enumerate(
        &mut self,
        key: &str,
        mode: &str,
        quiet: bool,
    ) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
        crate::registry::enumerate(key, mode, quiet)
    }

    /// The code of the last error of the machine.
    ///
    /// The error of a machine of Linux is the `errno` of the thread, and
    /// the tree reads the place where the C library keeps it.
    fn last_error(&mut self) -> Result<i64, String> {
        Ok(crate::errors::last_error())
    }

    /// The error of the machine is told, and it is the one that the next
    /// call of the script sees.
    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        crate::errors::set_last_error(code);
        Ok(())
    }

    /// The text that the machine says about the code of an error.
    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        Ok(crate::errors::the_text_of(code))
    }

    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        crate::registry::delete_key(key)
    }

    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        crate::registry::delete(key, name)
    }

    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        crate::registry::write(key, name, kind, value)
    }

    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        crate::registry::value_of(key, name)
    }
    fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("diskutil")
                .args(["rename", &target, label])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let fs = the_filesystem_of(path).unwrap_or_default();
            let output = match fs.as_str() {
                "ufs" => Command::new("tunefs").args(["-L", label, &device]).output(),
                "msdosfs" | "vfat" | "fat" => Command::new("mlabel")
                    .args(["-i", &device, &format!("::{label}")])
                    .output(),
                _ => Command::new("glabel").args(["label", label, &device]).output(),
            }
            .map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Err(format!("the drive of {path} is not there")),
            };
            // The tool that writes a label is the filesystem's: ext* carries
            // e2label, the FAT family carries mlabel, and ntfs carries ntfslabel.
            let filesystem = the_filesystem_of(path).unwrap_or_default();
            let mut command = match filesystem.as_str() {
                fs if fs.starts_with("ext") => {
                    let mut command = Command::new("e2label");
                    command.arg(&device).arg(label);
                    command
                }
                "vfat" | "msdos" | "fat" => {
                    let mut command = Command::new("mlabel");
                    command.arg("-i").arg(&device).arg(format!("::{label}"));
                    command
                }
                "ntfs" => {
                    let mut command = Command::new("ntfslabel");
                    command.arg(&device).arg(label);
                    command
                }
                other => {
                    return Err(format!(
                        "the filesystem {other} of {path} has no label tool on this box"
                    ));
                }
            };
            let output = command.output().map_err(|error| error.to_string())?;
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "the label of {path} was not written: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ))
            }
        }
    }
    fn drive_retract(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.drive_eject(path)
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let mut cmd = Command::new("cdcontrol");
            if device.starts_with("/dev/") {
                cmd.args(["-f", &device]);
            }
            let output = cmd.arg("close").output().map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not retracted: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["power-off", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not spun down: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_unlock(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let apfs = Command::new("diskutil")
                .args(["apfs", "unlockVolume", &target])
                .output();
            if let Ok(out) = apfs
                && out.status.success()
            {
                return Ok(());
            }
            let output = Command::new("diskutil")
                .args(["mount", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not unlocked: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            // FreeBSD `<sys/cdio.h>`: `CDIOCALLOW = _IO('c', 27) = 0x2000_631b`.
            use std::os::unix::io::AsRawFd;
            const CDIOCALLOW: u64 = 0x2000_631b;
            let device = the_device_of(path).unwrap_or_else(|| {
                if path.starts_with("/dev/") {
                    path.to_string()
                } else {
                    "/dev/cd0".to_string()
                }
            });
            let file = std::fs::OpenOptions::new()
                .read(true)
                .open(&device)
                .map_err(|error| format!("the drive {device} could not be opened: {error}"))?;
            let rc = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), CDIOCALLOW, 0) };
            if rc == 0 {
                return Ok(());
            }
            Err(format!(
                "the drive {device} was not unlocked: {}",
                std::io::Error::last_os_error()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["unlock", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not unlocked: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_lock(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let apfs = Command::new("diskutil")
                .args(["apfs", "lockVolume", &target])
                .output();
            if let Ok(out) = apfs
                && out.status.success()
            {
                return Ok(());
            }
            let output = Command::new("diskutil")
                .args(["unmount", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not locked: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            // FreeBSD `<sys/cdio.h>`: `CDIOCPREVENT = _IO('c', 26) = 0x2000_631a`.
            use std::os::unix::io::AsRawFd;
            const CDIOCPREVENT: u64 = 0x2000_631a;
            let device = the_device_of(path).unwrap_or_else(|| {
                if path.starts_with("/dev/") {
                    path.to_string()
                } else {
                    "/dev/cd0".to_string()
                }
            });
            let file = std::fs::OpenOptions::new()
                .read(true)
                .open(&device)
                .map_err(|error| format!("the drive {device} could not be opened: {error}"))?;
            let rc = unsafe { crate::sys::ioctl_number(file.as_raw_fd(), CDIOCPREVENT, 0) };
            if rc == 0 {
                return Ok(());
            }
            Err(format!(
                "the drive {device} was not locked: {}",
                std::io::Error::last_os_error()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("udisksctl")
                .args(["lock", "-b", &device])
                .output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not locked: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_eject(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let target = the_device_of(path).unwrap_or_else(|| path.to_string());
            let output = Command::new("diskutil")
                .args(["eject", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not ejected: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = the_device_of(path).unwrap_or_else(|| path.to_string());
            let mut cmd = Command::new("cdcontrol");
            if device.starts_with("/dev/") {
                cmd.args(["-f", &device]);
            }
            let output = cmd.arg("eject").output().map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(());
            }
            Err(format!(
                "the drive of {path} was not ejected: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let output = Command::new("eject").arg(path).output();
            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(format!(
                    "the drive of {path} was not ejected: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(error) => Err(error.to_string()),
            }
        }
    }
    fn drive_status_cd(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(None);
            }
            let text = String::from_utf8_lossy(&output.stdout);
            if crate::macos::tools::diskutil_field(&text, "Optical Media Type").is_some() {
                return Ok(Some("stopped".to_string()));
            }
            Ok(None)
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            if !device.starts_with("/dev/cd") {
                return Ok(None);
            }
            let output = Command::new("cdcontrol")
                .args(["-f", &device, "status"])
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                return Ok(Some("stopped".to_string()));
            }
            Ok(Some("not ready".to_string()))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => return Ok(None),
            };
            let output = Command::new("lsblk")
                .args(["-no", "TYPE", &device])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(None);
            }
            let kind = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if kind != "rom" {
                return Ok(None);
            }
            Ok(Some("not ready".to_string()))
        }
    }
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let output = Command::new("diskutil")
                .arg("list")
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(crate::macos::tools::diskutil_list_disks(
                &String::from_utf8_lossy(&output.stdout),
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let output = Command::new("sysctl")
                .args(["-n", "kern.disks"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(freebsd_sysctl_disks(&String::from_utf8_lossy(&output.stdout)))
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            // `-d` asks about the drives alone and not their partitions, and `-e 7`
            // leaves the loop and ram devices out: the drives of the machine are
            // the ones a script can hold and unmount.
            let output = Command::new("lsblk")
                .args(["-dno", "NAME", "-e", "7"])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err("the machine did not list its drives".to_string());
            }
            Ok(String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_string)
                .filter(|name| !name.is_empty())
                .collect())
        }
    }
    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                });
            }
            let text = String::from_utf8_lossy(&output.stdout);
            let serial = crate::macos::tools::diskutil_field(&text, "Volume UUID")
                .or_else(|| crate::macos::tools::diskutil_field(&text, "Disk / Partition UUID"))
                .unwrap_or_default();
            Ok(Some(serial))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let disk = freebsd_base_disk(&device);
            let mut cmd = Command::new("geom");
            cmd.args(["disk", "list"]);
            if !disk.is_empty() {
                cmd.arg(&disk);
            }
            let output = cmd.output().map_err(|error| error.to_string())?;
            if output.status.success()
                && let Some(ident) =
                    freebsd_geom_disk_ident(&String::from_utf8_lossy(&output.stdout))
            {
                return Ok(Some(ident));
            }
            Ok(if std::path::Path::new(path).exists() {
                Some(String::new())
            } else {
                None
            })
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            // The serial lives on the DISK, and a path usually names a partition
            // of it: walk up to the parent device when the partition says none.
            let mut device = device;
            for _ in 0..2 {
                let output = Command::new("lsblk")
                    .args(["-no", "SERIAL", &device])
                    .output()
                    .map_err(|error| error.to_string())?;
                if output.status.success() {
                    let serial = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if !serial.is_empty() {
                        return Ok(Some(serial));
                    }
                } else if std::path::Path::new(path).exists() {
                    return Ok(Some(String::new()));
                }
                let parent = Command::new("lsblk")
                    .args(["-no", "PKNAME", &device])
                    .output()
                    .map_err(|error| error.to_string())?;
                if !parent.status.success() {
                    break;
                }
                let name = String::from_utf8_lossy(&parent.stdout).trim().to_string();
                if name.is_empty() {
                    break;
                }
                device = format!("/dev/{name}");
            }
            Ok(None)
        }
    }
    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "macos")]
        {
            let target = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("diskutil")
                .args(["info", &target])
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                });
            }
            let text = String::from_utf8_lossy(&output.stdout);
            Ok(Some(
                crate::macos::tools::diskutil_field(&text, "Volume Name").unwrap_or_default(),
            ))
        }
        #[cfg(target_os = "freebsd")]
        {
            let device = match the_device_of(path) {
                Some(device) => device,
                None => {
                    return Ok(if std::path::Path::new(path).exists() {
                        Some(String::new())
                    } else {
                        None
                    });
                }
            };
            let output = Command::new("glabel")
                .arg("status")
                .output()
                .map_err(|error| error.to_string())?;
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                return Ok(Some(
                    freebsd_glabel_for_device(&text, &device).unwrap_or_default(),
                ));
            }
            Ok(if std::path::Path::new(path).exists() {
                Some(String::new())
            } else {
                None
            })
        }
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        {
            the_tools_of_the_drives()?;
            match the_device_of(path) {
                Some(device) => {
                    let output = Command::new("lsblk")
                        .args(["-no", "LABEL", &device])
                        .output()
                        .map_err(|error| error.to_string())?;
                    if !output.status.success() {
                        return Ok(if std::path::Path::new(path).exists() {
                            Some(String::new())
                        } else {
                            None
                        });
                    }
                    Ok(Some(
                        String::from_utf8_lossy(&output.stdout).trim().to_string(),
                    ))
                }
                None => Ok(if std::path::Path::new(path).exists() {
                    Some(String::new())
                } else {
                    None
                }),
            }
        }
    }
    fn drive_space(&mut self, path: &str) -> Result<Option<ahk::desktop::DriveSpace>, String> {
        // WHY the gate is not on every machine: the space of a drive is read
        // with the `df` of the machine -- a program of every Unix -- and the
        // type of the filesystem comes from the table of the volumes, which
        // the kernel of a Mac and the `mount` of a FreeBSD publish. The
        // label, the serial and the ejection of a drive need the tools of a
        // Linux, and they refuse with that reason.
        #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
        the_tools_of_the_drives()?;
        // The drive of a path is the filesystem that the path is on, and `df`
        // is the tool that says it. `-P` is the POSIX form, which is one line
        // per drive and a fixed order of the columns, and `-k` counts the
        // blocks in a thousand bytes, which is the unit the answer is in.
        let output = Command::new("df")
            .arg("-Pk")
            .arg(path)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            // A path whose drive cannot be read is a drive that is not there:
            // the command that asked decides what that means, because v2 does
            // not answer the same thing for every one of them.
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let fields: Vec<&str> = text
            .lines()
            .nth(1)
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        if fields.len() < 4 {
            return Err(format!("the machine did not describe the drive of {path}"));
        }
        let blocks: i64 = fields[1].parse().unwrap_or(0);
        let available: i64 = fields[3].parse().unwrap_or(0);
        let filesystem = the_filesystem_of(path).unwrap_or_default();
        let kind = if filesystem.is_empty() {
            String::new()
        } else {
            the_kind_of(&filesystem)
        };
        Ok(Some(ahk::desktop::DriveSpace {
            free: available / 1024,
            capacity: blocks / 1024,
            filesystem,
            kind,
        }))
    }
    fn executable(&mut self) -> Result<String, String> {
        crate::machine::executable()
    }
    fn user_name(&mut self) -> Result<String, String> {
        crate::machine::user_name()
    }
    fn computer_name(&mut self) -> Result<String, String> {
        crate::machine::computer_name()
    }
    fn shell(&mut self) -> Result<String, String> {
        crate::machine::shell()
    }
    fn folders(&mut self) -> Result<Folders, String> {
        crate::machine::folders()
    }
    fn os_version(&mut self) -> Result<String, String> {
        crate::machine::os_version()
    }
    fn language(&mut self) -> Result<String, String> {
        crate::machine::language()
    }
    fn system_language_id(&mut self) -> Result<u16, String> {
        crate::machine::system_language_id()
    }
    fn is_admin(&mut self) -> Result<bool, String> {
        crate::machine::is_admin()
    }
    fn idle_times(&mut self) -> Result<Idle, String> {
        // The Mac keeps the time of the last event of every kind, and the
        // box keeps none.
        #[cfg(target_os = "macos")]
        {
            Ok(self.mac()?.idle_times())
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::machine::idle_times()
        }
    }
    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        // The debugger of the machine is the standard error of the process:
        // the report of the runner is the standard output, and it is not
        // touched.
        eprintln!("{text}");
        Ok(())
    }
    fn drive(&mut self, path: &str) -> Result<Option<ahk::desktop::Drive>, String> {
        crate::drives::drive(path)
    }
    /// The kind of the drive that a path is on.
    ///
    /// The kinds are the words of the v2 -- "Fixed", "Removable",
    /// "Network", "CDROM" and "Unknown" -- and the table of the mounted
    /// volumes of the machine says which one each of them is.
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::drives::drive_type(path)
    }
    /// The icon of a file of the machine.
    ///
    /// The icon of a file is the picture of it, and the tree reads the
    /// pictures it knows (the PNG and the ICO). A file that is not one of
    /// them has no icon that the tree can read, and the answer is the
    /// reason of the machine.
    ///
    /// The number is the place of the icon in the file: the tree reads the
    /// first picture of the file, and the icon of the file is the one.
    fn icon_of_a_file(&mut self, path: &str, _number: i64) -> Result<(), String> {
        crate::pictures::read(path).map(|_| ())
    }

    /// The state of the drive that a path is on.
    ///
    /// The state of the v2 is "Ready" or "NotReady", and the mount of the
    /// volume says which one it is.
    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::drives::drive_status(path)
    }
}

/// The dialogs of the box.
///
/// The box has zenity, and zenity is the window of the session: it
/// opens the dialog on the display of the user and waits for the
/// answer. The exit code of zenity says how the dialog ended: 0 is
/// the OK button, 1 is the Cancel button and 5 is the timeout.
///
/// Measured on the box: zenity 4.2.2 answers the entry
/// with the text of the user, and it exits with 5 when the timeout of
/// the options goes by.
impl ahk::desktop::Network for LabDesktop {
    fn send_mail(&mut self, message: &ahk::desktop::MailMessage) -> Result<(), String> {
        // The mail transfer agent of the box: `sendmail -t` reads the
        // recipients from the headers of the message.
        let mut text = String::new();
        if !message.from.is_empty() {
            text.push_str(&format!("From: {}\n", message.from));
        }
        text.push_str(&format!("To: {}\n", message.to.join(", ")));
        if !message.cc.is_empty() {
            text.push_str(&format!("Cc: {}\n", message.cc.join(", ")));
        }
        if !message.bcc.is_empty() {
            text.push_str(&format!("Bcc: {}\n", message.bcc.join(", ")));
        }
        text.push_str(&format!("Subject: {}\n\n", message.subject));
        text.push_str(&message.body);
        let mut child = std::process::Command::new("sendmail")
            .arg("-t")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            sin.write_all(text.as_bytes())
                .map_err(|error| error.to_string())?;
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the mail transfer agent refused the message".to_string())
        }
    }
    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        crate::network::download(url, file)
    }

    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        crate::network::ip_addresses()
    }
}

impl ahk::desktop::Dialogs for LabDesktop {
    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::dialogs::notify(title, text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            // `notify-send` is standard on Linux desktops and available via
            // `devel/libnotify` on FreeBSD desktops.
            #[cfg(not(target_os = "freebsd"))]
            box_tools_are_near()?;
            let mut command = Command::new("notify-send");
            if !title.is_empty() {
                command.arg(format!("--app-name={title}"));
            }
            if !text.is_empty() {
                command.arg(text);
            }
            let output = command.output().map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    "desktop notifications require `notify-send` (`libnotify`), which is not \
                     installed on this machine."
                        .to_string()
                } else {
                    error.to_string()
                }
            })?;
            if !output.status.success() {
                let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(if reason.is_empty() {
                    "the notification could not be shown: notify-send failed".to_string()
                } else {
                    format!("the notification could not be shown: {reason}")
                });
            }
            Ok(())
        }
    }
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &InputOptions,
        default: &str,
    ) -> Result<InputAnswer, String> {
        #[cfg(target_os = "macos")]
        {
            let (value, result) = crate::macos::dialogs::input_box(
                prompt,
                title,
                default,
                options.password,
                options.timeout,
            )?;
            Ok(InputAnswer {
                value,
                result: result.to_string(),
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> = vec!["--entry".to_string()];
            if !prompt.is_empty() {
                args.push(format!("--text={prompt}"));
            }
            if !title.is_empty() {
                args.push(format!("--title={title}"));
            }
            if !default.is_empty() {
                args.push(format!("--entry-text={default}"));
            }
            if options.password {
                args.push("--password".to_string());
            }
            if let Some(timeout) = options.timeout {
                args.push(format!("--timeout={timeout}"));
            }
            let (text, code) = zenity(&args)?;
            Ok(InputAnswer {
                value: match code {
                    0 => text,
                    _ => String::new(),
                },
                result: the_result_of_the_dialog(code).to_string(),
            })
        }
    }

    /// The box of a message, and the name of the button that was pressed.
    ///
    /// The names of the buttons are the ones of v2: "OK", "Cancel", "Yes"
    /// and "No" are the same words on the two machines.
    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            // Headless test harnesses (including macOS CI) set `AHK_MSGBOX_OK`
            // so modal message boxes return immediately without blocking on a
            // graphical session.
            //
            // The question is the getter of the tree and not the variable of
            // the environment: the answer of the host for one run (the
            // `auto_ok` of the MCP, and the `Wait` of a run that the caller
            // drives with arguments of its own) is stronger than the force
            // of the process, the way it is on Windows.
            if ahk::dialogs::the_dialogs_answer_themselves() {
                return Ok("OK".to_string());
            }
            // Prefer the PyObjC `NSAlert` helper so the dialog carries the
            // script icon and v2 option icon styles; fall back to AppleScript
            // `osascript` if PyObjC or the helper is unavailable.
            let icon = self.icon_of_the_script.clone().unwrap_or_default();
            if self.gui.is_none() {
                if ahk::dialogs::the_gui_is_headless() {
                    self.gui = Some(crate::gui::TheWindow::open_headless());
                } else {
                    match the_helper_of_the_window().and_then(|h| crate::gui::TheWindow::open(&h)) {
                        Ok(window) => self.gui = Some(window),
                        Err(_) => return crate::macos::dialogs::msg_box(text, title, options),
                    }
                }
            }
            let buttons = crate::macos::tools::the_buttons_of_the_box(options);
            let style = crate::macos::tools::the_icon_style_of_the_box(options);
            let command = format!(
                "{{\"op\": \"message\", \"text\": {}, \"title\": {}, \"buttons\": [{}], \"default\": {}, \"icon\": {}, \"style\": {}}}",
                quoted(text),
                quoted(title),
                buttons
                    .iter()
                    .map(|name| quoted(name))
                    .collect::<Vec<String>>()
                    .join(", "),
                quoted(crate::macos::tools::the_default_button_of_the_box(options)),
                quoted(&icon),
                quoted(style),
            );
            let window = self
                .gui
                .as_mut()
                .ok_or("the helper of the window did not start")?;
            let answer = match window.send_blocking(&command) {
                Ok(answer) => answer,
                Err(_) => return crate::macos::dialogs::msg_box(text, title, options),
            };
            if !answer.contains("\"ok\": true") {
                return Err(format!("the box of the machine refused: {answer}"));
            }
            the_text_in(&answer, "\"button\": ").ok_or_else(|| {
                format!("the box of the machine answered in a shape the tree cannot read: {answer}")
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            // A desktop with no window answers OK without showing anything,
            // and that is what the box of the lab has always done.
            let _ = (text, title, options);
            Ok("OK".to_string())
        }
    }

    /// The box of a message that closes itself when its time runs out.
    ///
    /// A Mac has the `giving up after` of the `display dialog` of the
    /// system, and the answer of a box that gave up is the "Timeout". The
    /// helper of the window of a Mac has no time to give up in, so the box
    /// with a time is the script of the system.
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            if ahk::dialogs::the_dialogs_answer_themselves() {
                return Ok("OK".to_string());
            }
            match timeout {
                Some(seconds) => {
                    crate::macos::dialogs::msg_box_with_the_timeout(text, title, options, seconds)
                }
                None => self.msg_box(text, title, options),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            // A desktop with no window answers at once, so it has no time
            // to wait: the answer is the one of the box without a time.
            let _ = timeout;
            self.msg_box(text, title, options)
        }
    }

    fn file_select(
        &mut self,
        options: &FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<FileAnswer, String> {
        #[cfg(target_os = "macos")]
        {
            // The prompt of the picker of the system is the title of the
            // question, and the root of it when the title is empty.
            let prompt = if title.is_empty() { root } else { title };
            // The save mode of the picker of a Mac is the `choose file name`
            // of the system: it answers with the place that was named, and
            // the script asks for the POSIX path of it.
            if options.save {
                let (path, result) = crate::macos::dialogs::choose_a_name(prompt, root)?;
                if result != "OK" {
                    return Ok(FileAnswer::One(String::new()));
                }
                return Ok(FileAnswer::One(path));
            }
            // The filter of v2 is the spelling of the tree, and the picker
            // of the system takes the extensions of it: the guide of the
            // automation of a Mac says that the types may be written as
            // the extensions without the leading period.
            let types = crate::macos::tools::the_types_of_the_filter(filter);
            let (paths, result) = crate::macos::dialogs::choose_a_file(
                prompt,
                options.directory,
                options.multiple,
                &types,
                crate::macos::dialogs::the_starting_place(root),
            )?;
            if result != "OK" {
                return Ok(FileAnswer::One(String::new()));
            }
            if options.multiple {
                Ok(FileAnswer::Many(paths))
            } else {
                Ok(FileAnswer::One(paths.first().cloned().unwrap_or_default()))
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> = vec!["--file-selection".to_string()];
            if options.directory {
                args.push("--directory".to_string());
            }
            if options.multiple {
                args.push("--multiple".to_string());
                // The separator of zenity is a bar, and the paths of the
                // files are read one by one.
                args.push("--separator=\n".to_string());
            }
            if options.save {
                args.push("--save".to_string());
            }
            if !root.is_empty() {
                args.push(format!("--filename={root}"));
            }
            if !title.is_empty() {
                args.push(format!("--title={title}"));
            }
            if let Some(filter) = the_filter_of_zenity(filter) {
                args.push(format!("--file-filter={filter}"));
            }
            let (text, code) = zenity(&args)?;
            match code {
                0 => {
                    if options.multiple {
                        // Zenity writes one path per line.
                        let paths = text.lines().map(|line| line.to_string()).collect();
                        Ok(FileAnswer::Many(paths))
                    } else {
                        Ok(FileAnswer::One(text))
                    }
                }
                _ => Ok(FileAnswer::One(String::new())),
            }
        }
    }

    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            if crate::macos::dialogs::the_chooser_of_the_folders_uses_save_name(options) {
                let (path, result) = crate::macos::dialogs::choose_a_name(prompt, starting)?;
                if result != "OK" {
                    return Ok(String::new());
                }
                return Ok(path);
            }
            let (paths, result) = crate::macos::dialogs::choose_a_file(
                prompt,
                true,
                false,
                &[],
                crate::macos::dialogs::the_starting_place(starting),
            )?;
            if result != "OK" {
                return Ok(String::new());
            }
            Ok(paths.first().cloned().unwrap_or_default())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut args: Vec<String> =
                vec!["--file-selection".to_string(), "--directory".to_string()];
            // The options of v2: 1 is the button that makes a new folder and
            // 2 is the field where the name is written. The save mode of
            // zenity has both of them, and it is the only one that has: the
            // "--create" of the older versions of zenity is not there, and
            // it is not there with a folder either.
            if options & 3 != 0 {
                args.push("--save".to_string());
            }
            if !starting.is_empty() {
                args.push(format!("--filename={starting}"));
            }
            if !prompt.is_empty() {
                args.push(format!("--title={prompt}"));
            }
            let (text, code) = zenity(&args)?;
            match code {
                0 => Ok(text),
                _ => Ok(String::new()),
            }
        }
    }
}

/// The dialog of zenity, and how it ended.
///
/// The text of the answer is what zenity wrote on its standard output,
/// and the code is what it exited with.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn zenity(args: &[String]) -> Result<(String, i32), String> {
    let output = Command::new("zenity")
        .args(args)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                // WHY the reason of a FreeBSD names the machine: the
                // `zenity` is a program of a Linux desktop, and a FreeBSD
                // has none of them -- the reason says the machine and not
                // a program that is not there.
                if cfg!(target_os = "freebsd") {
                    return "the dialog of a FreeBSD is the `zenity` of a Linux desktop, and a \
                            FreeBSD has none of them."
                        .to_string();
                }
                "zenity is not on this machine, and the box has no other dialog".to_string()
            } else {
                format!("the dialog of the box did not open: {error}")
            }
        })?;
    let code = output.status.code().unwrap_or(-1);
    if !(0..=5).contains(&code) {
        // The dialog failed: zenity says why on its error output.
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!("the dialog of the box failed: {}", reason.trim()));
    }
    let text = String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_string();
    Ok((text, code))
}

/// How a dialog of the box ended.
///
/// The words are the ones of v2: "OK", "Cancel" and "Timeout".
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_result_of_the_dialog(code: i32) -> &'static str {
    match code {
        0 => "OK",
        5 => "Timeout",
        _ => "Cancel",
    }
}

/// The filter of v2, in the spelling of zenity.
///
/// v2 writes the name of the filter and its patterns in one string,
/// between parentheses: "Documents (*.txt; *.doc)". Zenity wants the
/// name and the patterns apart: "Documents | *.txt *.doc".
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_filter_of_zenity(filter: &str) -> Option<String> {
    let filter = filter.trim();
    if filter.is_empty() {
        return None;
    }
    let open = filter.find('(');
    let close = filter.rfind(')');
    let (name, patterns) = match (open, close) {
        (Some(open), Some(close)) if close > open => (
            filter[..open].trim(),
            filter[open + 1..close]
                .split(';')
                .map(|pattern| pattern.trim())
                .filter(|pattern| !pattern.is_empty())
                .collect::<Vec<_>>(),
        ),
        _ => (filter, Vec::new()),
    };
    if patterns.is_empty() {
        return Some(format!("{name} | *"));
    }
    Some(format!("{name} | {}", patterns.join(" ")))
}

/// The files of a folder that match a pattern.
///
/// The mode is v2's: "R" walks into the subfolders as well, and "D"
/// gives the directories instead of the files. The "A" gives the files and
/// the directories together, and it is the mode of the v1 that has the
/// number one.
///
/// Measured on the binary of v2.0.19 and on the binary of
/// AutoHotkey v1.1.37.02: the files of a folder come first,
/// and the walk into the folders of it comes after them.
pub(crate) fn walk_the_folder(
    folder: &Path,
    pattern: &str,
    mode: &str,
    files: &mut Vec<String>,
) -> Result<(), String> {
    let mut entries: Vec<(String, bool, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(folder)
        .map_err(|error| format!("the folder {folder:?} cannot be read: {error}"))?
    {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let is_file = path.is_file();
        entries.push((name, is_file, path));
    }
    // The order of a directory is not the order of its name, and a script
    // that loops over the files wants the same order every time.
    //
    // Measured on the binary of v2.0.19: the files of a folder
    // of NTFS come in the order of the name with the case taken away, and the
    // tree sorts them the same way.
    entries.sort_by(|one, other| {
        one.0
            .to_uppercase()
            .cmp(&other.0.to_uppercase())
            .then_with(|| one.0.cmp(&other.0))
    });
    // The mode is a set of letters: the "F" and the "V" give the files, the
    // "D" and the "K" give the folders, and the "A" gives the two of them --
    // it is the way that the tree asks for the two of them. The mode that
    // asks for neither of them gives the files.
    //
    // Measured on the binary of AutoHotkey v2.0.19: the "FD"
    // gives the files and the folders, and the "K" gives the folders like the
    // "D".
    let wants_the_files = mode.contains('F')
        || mode.contains('V')
        || mode.contains('A')
        || !(mode.contains('D') || mode.contains('K'));
    let wants_the_folders = mode.contains('D') || mode.contains('K') || mode.contains('A');
    for (name, is_file, path) in &entries {
        // The directories are not files: a loop over the files of a
        // folder does not walk into them, unless the mode asks for the
        // directories instead, or for the two of them.
        let wanted = if *is_file {
            wants_the_files
        } else {
            wants_the_folders
        };
        if wanted && name_matches(pattern, name) {
            files.push(path.to_string_lossy().to_string());
        }
    }
    // The walk into the folders of the folder comes after the files of it.
    if mode.contains('R') {
        for (_, _is_file, path) in entries.iter().filter(|(_, is_file, _)| !*is_file) {
            let _ = walk_the_folder(path, pattern, mode, files);
        }
    }
    Ok(())
}

/// The X display to ask, when there is one.
///
/// The session is Wayland, and the X server beside it is the rootless
/// Xwayland of gamescope, whose socket is `/tmp/.X11-unix/X0`.
impl LabDesktop {
    /// The sound device that the script asks about.
    ///
    /// The device of the system is the default device of the mixer, a
    /// number is the device of that number, and a name is the device of
    /// that name.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sink(&mut self, device: &str) -> Result<String, String> {
        if device.is_empty() {
            return Ok("@DEFAULT_SINK@".to_string());
        }
        let sinks = self.sinks()?;
        if let Some(number) = the_number_of_the_device(device) {
            let index: usize = number
                .parse()
                .map_err(|_| format!("the sound device {device:?} is not a number"))?;
            return sinks.get(index.saturating_sub(1)).cloned().ok_or_else(|| {
                format!(
                    "the mixer has {} devices, and there is no #{index}",
                    sinks.len()
                )
            });
        }
        if sinks.iter().any(|sink| sink == device) {
            return Ok(device.to_string());
        }
        Err(format!(
            "the mixer has no sound device named {device:?}: it has {}",
            sinks.join(", ")
        ))
    }

    /// The sound devices of the mixer, in the order of the mixer.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sinks(&mut self) -> Result<Vec<String>, String> {
        let output = self.pactl(&["list", "sinks", "short"])?;
        Ok(output
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let _index = parts.next()?;
                parts.next().map(|name| name.to_string())
            })
            .collect())
    }

    /// The sound source that the script asks about.
    ///
    /// The source of the system is the default source of the mixer, a
    /// number is the source of that number, and a name is the source of
    /// that name.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn source(&mut self, device: &str) -> Result<String, String> {
        if device.is_empty() {
            return Ok("@DEFAULT_SOURCE@".to_string());
        }
        let sources = self.sources()?;
        if let Some(number) = the_number_of_the_device(device) {
            let index: usize = number
                .parse()
                .map_err(|_| format!("the sound source {device:?} is not a number"))?;
            return sources.get(index.saturating_sub(1)).cloned().ok_or_else(|| {
                format!(
                    "the mixer has {} sources, and there is no #{index}",
                    sources.len()
                )
            });
        }
        if sources.iter().any(|source| source == device) {
            return Ok(device.to_string());
        }
        Err(format!(
            "the mixer has no sound source named {device:?}: it has {}",
            sources.join(", ")
        ))
    }

    /// The sound sources of the mixer, in the order of the mixer.
    ///
    /// WHY the silence on a Mac: the sound of a Mac is CoreAudio and
    /// AppleScript, and the mixer of PulseAudio is not there.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn sources(&mut self) -> Result<Vec<String>, String> {
        let output = self.pactl(&["list", "sources", "short"])?;
        Ok(output
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let _index = parts.next()?;
                parts.next().map(|name| name.to_string())
            })
            .collect())
    }

    /// The device of the mixer that the script asks about.
    ///
    /// The sink is what plays and the source is what records, and the
    /// device of the system is the default one of them.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_device_of_the_mixer(
        &mut self,
        part: ThePart,
        device: &str,
    ) -> Result<String, String> {
        #[cfg(target_os = "freebsd")]
        {
            let _ = part;
            let trimmed = device.trim();
            if trimmed.is_empty() || trimmed == "0" || trimmed == "1" {
                return Ok("/dev/mixer".to_string());
            }
            if let Ok(n) = trimmed.parse::<u32>() {
                return Ok(format!("/dev/mixer{}", n.saturating_sub(1)));
            }
            Ok(trimmed.to_string())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            match part {
                ThePart::TheSink => self.sink(device),
                ThePart::TheSource => self.source(device),
            }
        }
    }

    /// The volume of the sink or of the source of the mixer.
    ///
    /// The mixer answers with a line like
    /// "Volume: front-left: 64881 /  99% / -0.26 dB,  front-right: ...".
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_volume_of_the_mixer(&mut self, part: ThePart, name: &str) -> Result<f64, String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let output = freebsd_mixer_run(name, &["-o", &format!("{control}.volume")])?;
            freebsd_mixer_volume(&output).ok_or_else(|| {
                format!("the FreeBSD mixer volume is not readable: {:?}", output.trim())
            })
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "get-sink-volume",
                ThePart::TheSource => "get-source-volume",
            };
            let output = self.pactl(&[command, name])?;
            let head = output.split('%').next().unwrap_or_default();
            let percent = head.rsplit('/').next().unwrap_or_default().trim();
            percent
                .parse()
                .map_err(|_| format!("the volume of {name} is not a number: {:?}", output.trim()))
        }
    }

    /// Whether the sink or the source of the mixer is muted.
    ///
    /// The mixer answers with "Mute: yes" or with "Mute: no".
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_mute_of_the_mixer(&mut self, part: ThePart, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let output = freebsd_mixer_run(name, &["-o", &format!("{control}.mute")])?;
            freebsd_mixer_muted(&output).ok_or_else(|| {
                format!("the FreeBSD mixer mute state is not readable: {:?}", output.trim())
            })
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "get-sink-mute",
                ThePart::TheSource => "get-source-mute",
            };
            let output = self.pactl(&[command, name])?;
            Ok(output.split_whitespace().last() == Some("yes"))
        }
    }

    /// Write the volume of the sink or of the source of the mixer.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_volume_of_the_mixer_is_set(
        &mut self,
        part: ThePart,
        name: &str,
        volume: f64,
    ) -> Result<(), String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let frac = (volume.clamp(0.0, 100.0) / 100.0).clamp(0.0, 1.0);
            freebsd_mixer_run(name, &[&format!("{control}={frac:.2}")])?;
            Ok(())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "set-sink-volume",
                ThePart::TheSource => "set-source-volume",
            };
            let volume = volume.clamp(0.0, 100.0);
            self.pactl(&[command, name, &format!("{volume:.0}%")])?;
            Ok(())
        }
    }

    /// Mute the sink or the source of the mixer, or unmute it.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn the_mute_of_the_mixer_is_set(
        &mut self,
        part: ThePart,
        name: &str,
        muted: bool,
    ) -> Result<(), String> {
        #[cfg(target_os = "freebsd")]
        {
            let control = match part {
                ThePart::TheSink => "vol",
                ThePart::TheSource => "mic",
            };
            let val = if muted { "1" } else { "0" };
            freebsd_mixer_run(name, &[&format!("{control}.mute={val}")])?;
            Ok(())
        }
        #[cfg(not(target_os = "freebsd"))]
        {
            let command = match part {
                ThePart::TheSink => "set-sink-mute",
                ThePart::TheSource => "set-source-mute",
            };
            self.pactl(&[command, name, if muted { "yes" } else { "no" }])?;
            Ok(())
        }
    }

    /// Ask the PulseAudio mixer of the session.
    #[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
    fn pactl(&mut self, args: &[&str]) -> Result<String, String> {
        let command = format!("pactl {}", args.join(" "));
        let output = Command::new("sh")
            .arg("-c")
            .arg(&command)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "the mixer refused: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Run FreeBSD's native `/usr/sbin/mixer` command on `device` (or default mixer).
#[cfg(target_os = "freebsd")]
fn freebsd_mixer_run(device: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("mixer");
    if device.starts_with("/dev/mixer") && device != "/dev/mixer" {
        cmd.args(["-f", device]);
    }
    cmd.args(args);
    let output = cmd
        .output()
        .map_err(|error| format!("the FreeBSD mixer failed to run: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "the FreeBSD mixer refused: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Parse volume percentage (0..=100) from FreeBSD `mixer(8)` output.
///
/// Supports both FreeBSD 14+ (`vol.volume=0.75:0.75`) and legacy FreeBSD 13
/// (`Mixer vol      is currently set to  75:75`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_mixer_volume(output: &str) -> Option<f64> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((_, rhs)) = trimmed.split_once('=') {
            let first = rhs.split(':').next()?.trim();
            let v: f64 = first.parse().ok()?;
            return Some(if v <= 1.0 { (v * 100.0).round() } else { v });
        }
        if let Some((_, rhs)) = trimmed.rsplit_once(" to ") {
            let first = rhs.split(':').next()?.trim();
            return first.parse::<f64>().ok();
        }
    }
    None
}

/// Parse mute flag from FreeBSD `mixer(8)` `-o <dev>.mute` output
/// (`vol.mute=1`, `vol.mute=0`, `vol.mute=on`, `vol.mute=off`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_mixer_muted(output: &str) -> Option<bool> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((_, rhs)) = trimmed.split_once('=') {
            match rhs.trim().to_ascii_lowercase().as_str() {
                "1" | "on" | "yes" | "true" => return Some(true),
                "0" | "off" | "no" | "false" => return Some(false),
                _ => {}
            }
        }
    }
    None
}

/// Parse whitespace-separated disk names from FreeBSD `sysctl -n kern.disks`.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_sysctl_disks(output: &str) -> Vec<String> {
    output
        .split_whitespace()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// Extract the base FreeBSD disk name from a device node (e.g. `"/dev/vtbd0p3"` -> `"vtbd0"`,
/// `"/dev/nda0p2"` -> `"nda0"`).
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_base_disk(device: &str) -> String {
    let leaf = device.strip_prefix("/dev/").unwrap_or(device);
    if let Some((base, rest)) = leaf.split_once('p')
        && !base.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return base.to_string();
    }
    if let Some((base, rest)) = leaf.split_once('s')
        && !base.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
    {
        return base.to_string();
    }
    leaf.to_string()
}

/// Match a FreeBSD `glabel status` line for a device node and return its label.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_glabel_for_device(output: &str, device: &str) -> Option<String> {
    let wanted = device.strip_prefix("/dev/").unwrap_or(device);
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[2] == wanted {
            let label = cols[0].rsplit('/').next().unwrap_or(cols[0]);
            if !label.is_empty() {
                return Some(label.to_string());
            }
        }
    }
    None
}

/// Extract the `ident:` (serial number) field from FreeBSD `geom disk list` output.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
fn freebsd_geom_disk_ident(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("ident:") {
            let val = rest.trim();
            if !val.is_empty() && val != "(null)" {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// A tone, as a sound file.
///
/// The tone is one sine, and it starts and ends with a little silence,
/// so that it does not click.
fn tone(frequency: f64, duration_ms: u64) -> Vec<u8> {
    const RATE: u32 = 44100;
    let samples = (RATE as u64 * duration_ms / 1000).max(1);
    let mut data = Vec::with_capacity(samples as usize * 2);
    for index in 0..samples {
        let time = index as f64 / RATE as f64;
        let position = index as f64 / samples as f64;
        let fade = (position * 20.0).min(1.0) * ((1.0 - position) * 20.0).min(1.0);
        let value = (2.0 * std::f64::consts::PI * frequency * time).sin() * fade * 0.3;
        data.extend_from_slice(&((value * i16::MAX as f64) as i16).to_le_bytes());
    }
    // The header of a wave file: the riff, the wave, the format and the
    // data, with their sizes.
    let mut out = Vec::with_capacity(data.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// The display of the X server of the session, when there is one.
///
/// WHY the attribute: a Mac has no X server, and the windows of it come
/// from the listing of CoreGraphics.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn x_display() -> Option<String> {
    if let Ok(display) = std::env::var("DISPLAY")
        && !display.is_empty() {
            return Some(display);
        }
    for number in 0..8 {
        if Path::new(&format!("/tmp/.X11-unix/X{number}")).exists() {
            return Some(format!(":{number}"));
        }
    }
    None
}

/// Whether the session is Wayland.
///
/// WHY it is public: the X11 backend needs it to know who owns the physical
/// keyboard -- the compositor of a Wayland session does, and the X server
/// only sees the keys that reach its own clients.
pub fn wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// The reason the windows of the session cannot be listed.
///
/// The window list is a thing of the Linux box: the compositor of a Wayland
/// session publishes it, and X11 is the other path. A host that is not Linux
/// has neither, and it says so instead of describing a session it is not in.
///
/// WHY the attribute: a Mac lists its windows with CoreGraphics, and this
/// reason is not the one of a Mac.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn no_window_list_reason() -> String {
    if cfg!(target_os = "linux") {
        return "there is no X server on this box to ask: the session is Wayland, and the \
                compositor exposes no window list to D-Bus."
            .to_string();
    }
    "the windows of the desktop are a thing of the Linux box: this host has neither the \
     compositor of a Wayland session nor an X server to ask."
        .to_string()
}

/// The client of the compositor, opened when it is first needed.
///
/// The connection is kept: the compositor is asked again with every
/// question, and the answers arrive on the same connection.
#[cfg(target_os = "linux")]
impl LabDesktop {
    // ---- wayland_matching
    /// The windows whose title matches, by Wayland.
    ///
    /// The listing carries the identifier of a window and its application id,
    /// and those are the id and the class that the `WinGet*` commands read.
    #[cfg(target_os = "linux")]
    fn wayland_matching(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        let windows = self.wayland()?.windows_with_ids()?;
        let mut matched = Vec::new();
        for (id, window) in &windows {
            // The empty title is every window: measured on the binary of
            // v2.0.19, `WinGetList()` answered the whole list.
            if !title.is_empty() && !title_matches(&window.title, title, mode, window.active)? {
                continue;
            }
            matched.push(ahk::desktop::WindowRef {
                id: id.to_string(),
                class: window.app_id.clone(),
            });
        }
        Ok(matched)
    }

    // ---- wayland_geometry
    /// Where the window is and how big it is, by Wayland.
    ///
    /// The geometry is the event of the version 2 of the COSMIC protocol, and
    /// the client asks for that version or a later one. A window whose
    /// geometry the compositor did not send is a failure with the reason: a
    /// place that is not known is not a window at the origin.
    #[cfg(target_os = "linux")]
    fn wayland_geometry(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.wayland()?.windows()?;
        for window in &windows {
            if !title_matches(&window.title, title, mode, window.active)? {
                continue;
            }
            let Some(geometry) = window.geometry else {
                return Err(
                    "the compositor did not say where this window is, so its place is \
                            not known"
                        .to_string(),
                );
            };
            return Ok(Some(ahk::desktop::WindowGeometry {
                x: i64::from(geometry.x),
                y: i64::from(geometry.y),
                width: i64::from(geometry.width),
                height: i64::from(geometry.height),
            }));
        }
        Ok(None)
    }

    // ---- wayland_min_max
    #[cfg(target_os = "linux")]
    fn wayland_min_max(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.wayland()?.windows()?;
        for window in &windows {
            if !title_matches(&window.title, title, mode, window.active)? {
                continue;
            }
            // A window that is both is answered as maximized: the maximized
            // window is the one the user sees, and the minimized state of it
            // is not what the screen shows.
            if window.maximized {
                return Ok(Some(1));
            }
            if window.minimized {
                return Ok(Some(-1));
            }
            return Ok(Some(0));
        }
        Ok(None)
    }

    // ---- wayland_wait
    /// Wait for a condition about a window, by Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_wait(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
    ) -> Result<Option<String>, String> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            if let Some(answer) = self.the_window_condition(title, mode, what)? {
                return Ok(Some(answer));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            pause_before_the_next_look();
        }
    }

    // ---- the_window_condition
    /// Whether the condition that a wait is about holds now.
    ///
    /// `Some` is the condition met, and the answer of the conditions about the
    /// absence of a window is the empty text, because there is no window to
    /// identify.
    #[cfg(target_os = "linux")]
    fn the_window_condition(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
        what: ahk::desktop::WaitFor,
    ) -> Result<Option<String>, String> {
        use ahk::desktop::WaitFor;
        // The empty title is no window at all: the runtime asks the desktop
        // by the title of the window that the script found last, and an
        // empty title means that that window has no title.
        if title.is_empty() {
            return Ok(match what {
                WaitFor::NotActive | WaitFor::Close => Some(String::new()),
                WaitFor::Present | WaitFor::Active => None,
            });
        }
        let windows = self.wayland()?.windows()?;
        let mut found = None;
        for window in &windows {
            if title_matches(&window.title, title, mode, window.active)? {
                found = Some(window.clone());
                break;
            }
        }
        Ok(match what {
            WaitFor::Present => found.map(|window| window.identifier.unwrap_or_default()),
            WaitFor::Active => found
                .filter(|window| window.active)
                .map(|window| window.identifier.unwrap_or_default()),
            WaitFor::NotActive => match found {
                Some(window) if window.active => None,
                _ => Some(String::new()),
            },
            WaitFor::Close => match found {
                Some(_) => None,
                None => Some(String::new()),
            },
        })
    }

    /// The client of the compositor.
    fn wayland(&mut self) -> Result<&mut crate::wayland::Client, String> {
        if self.wayland.is_none() {
            self.wayland = Some(crate::wayland::Client::open()?);
        }
        Ok(self.wayland.as_mut().expect("the client was just opened"))
    }

    /// The title of the window that has the focus, by Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_active_title(&mut self) -> Result<Option<String>, String> {
        let active = self.wayland()?.active()?;
        Ok(active.map(|window| window.title))
    }

    /// Whether the window with this title is the active one, by Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_active(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        // The focus is asked before the title is looked at: a compositor
        // that does not say which window has the focus says that, and not
        // that the title of the question is empty. Measured on the VM of
        // the matrix: `WinActive()` with no title on sway
        // answered the reason of the empty title, which is true but is
        // not the reason the question has no answer.
        let active = self.wayland()?.active()?;
        if title.is_empty() {
            return Ok(empty_title());
        }
        let Some(window) = active else {
            return Ok(WindowAnswer::Absent);
        };
        if title_matches(&window.title, title, mode, window.active)? {
            return Ok(WindowAnswer::Active);
        }
        Ok(WindowAnswer::NotActive)
    }

    /// Whether a window with this title exists, by Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_exists(
        &mut self,
        title: &str,
        mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(empty_title());
        }
        let windows = self.wayland()?.windows()?;
        for window in &windows {
            if title_matches(&window.title, title, mode, window.active)? {
                return Ok(if window.active {
                    WindowAnswer::Active
                } else {
                    WindowAnswer::NotActive
                });
            }
        }
        Ok(WindowAnswer::Absent)
    }

    /// The windows of the session, with the ids this runtime gives them, by
    /// Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        match self.wayland().and_then(|client| client.windows_with_ids()) {
            Ok(windows) => {
                // The protocol of the toplevel gives no process: the pid of
                // a window of another program is what the compositor knows,
                // and the listing of its own IPC is the one that carries it.
                let known = crate::wayland::compositor::list_windows()
                    .and_then(|result| result.ok())
                    .unwrap_or_default();
                Ok(windows
                    .into_iter()
                    .map(|(id, window)| {
                        // The pid is asked before the title and the class
                        // are moved into the answer: the lookup reads them.
                        let pid = the_pid_of_the_window(&known, &window.app_id, &window.title);
                        ahk::desktop::WindowInfo {
                            id,
                            title: window.title,
                            class: window.app_id,
                            active: window.active,
                            exe: String::new(),
                            pid,
                            text: String::new(),
                        }
                    })
                    .collect())
            }
            Err(err) => {
                // Fallback for Wayland compositors without `ext-foreign-toplevel-list-v1`
                // (Hyprland `hyprctl -j clients`, Sway `swaymsg -t get_tree`).
                if let Some(result) = crate::wayland::compositor::list_windows() {
                    return result;
                }
                Err(err)
            }
        }
    }
}

/// The process of a window of a Wayland session, from the listing of the
/// compositor.
///
/// WHY the listing of the compositor: the protocol of the toplevel gives
/// no process, and the IPC of the compositor does. The window is the one
/// whose application and whose title are the same, and the application
/// alone is the second answer: a program that has two windows with the
/// same title is rare, and the pid of the wrong one is worse than none.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn the_pid_of_the_window(
    known: &[ahk::desktop::WindowInfo],
    app_id: &str,
    title: &str,
) -> i64 {
    let mut by_application = 0;
    let mut by_title = 0;
    for window in known {
        if window.pid <= 0 {
            continue;
        }
        let same_application = !app_id.is_empty() && window.class == app_id;
        let same_title = !title.is_empty() && window.title == title;
        if same_application && same_title {
            return window.pid;
        }
        if same_application && by_application == 0 {
            by_application = window.pid;
        }
        if same_title && by_title == 0 {
            by_title = window.pid;
        }
    }
    if by_application != 0 {
        by_application
    } else {
        by_title
    }
}

/// The windows of a Wayland session, on a platform that has no Wayland.
///
/// The protocols of the compositor are Linux ones, and the client of the
/// compositor is a Unix program. The questions therefore fail with the
/// reason, and the box says that it is not Linux.
#[cfg(not(target_os = "linux"))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
impl LabDesktop {
    // ---- wayland_matching
    /// The windows whose title matches, on a platform that has no Wayland.
    fn wayland_matching(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        Err(not_linux())
    }

    // ---- wayland_geometry
    /// Where the window is, on a platform that has no Wayland.
    fn wayland_geometry(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        Err(not_linux())
    }

    // ---- wayland_min_max
    /// Whether the window is maximized, on a platform that has no Wayland.
    fn wayland_min_max(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        Err(not_linux())
    }

    // ---- wayland_wait
    /// Wait for a window, on a platform that has no Wayland.
    fn wayland_wait(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
        _what: ahk::desktop::WaitFor,
        _timeout_ms: u64,
    ) -> Result<Option<String>, String> {
        Err(not_linux())
    }

    // ---- wayland_monitors
    /// The monitors, on a platform that has no Wayland.
    #[cfg(target_os = "linux")]
    fn wayland_monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        Err(not_linux())
    }

    /// The title of the window that has the focus, by Wayland.
    fn wayland_active_title(&mut self) -> Result<Option<String>, String> {
        Err(not_linux())
    }

    /// Whether the window with this title is the active one, by Wayland.
    fn wayland_active(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        Err(not_linux())
    }

    /// Whether a window with this title exists, by Wayland.
    fn wayland_exists(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<WindowAnswer, String> {
        Err(not_linux())
    }

    /// The windows of the session, with the ids this runtime gives them.
    fn wayland_windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        Err(not_linux())
    }
}

/// The reason this platform cannot answer.
#[cfg(not(target_os = "linux"))]
fn not_linux() -> String {
    "the windows of a Wayland session are asked of the compositor, and the protocols of this \
     crate are for Linux"
        .to_string()
}

/// The answer to a question about a window with no title.
///
/// The runtime asks the desktop by the title of the window that the script
/// found last, and an empty title means that that window has no title.
fn empty_title() -> WindowAnswer {
    WindowAnswer::Unknown(
        "the title is empty: the runtime asks the desktop by the title of the window that the \
         script found last, and that window has no title."
            .to_string(),
    )
}

/// The window of an X11 session that a question names: the active one when
/// the question names nothing, and the first one whose title matches when
/// it names a title. The id it answers is the id of the X server, which the
/// client list carries.
///
/// WHY the attribute: the windows of a Mac come from the listing of
/// CoreGraphics, and the id of the X server is not read there.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_x_window_named(
    windows: &[ahk::desktop::WindowInfo],
    title: &str,
    mode: ahk::desktop::TitleMatch,
) -> Result<Option<i64>, String> {
    for window in windows {
        let matches = if title.is_empty() {
            window.active
        } else {
            title_matches(&window.title, title, mode, window.active)?
        };
        if matches {
            return Ok(Some(window.id));
        }
    }
    Ok(None)
}

/// Whether a title matches the one asked for.
///
/// The mode is the setting of the script, and the rule is the one of the
/// dialect: the crate of the language says which title matches, and the box
/// gives the titles of the machine.
fn title_matches(
    title: &str,
    wanted: &str,
    mode: ahk::desktop::TitleMatch,
    active: bool,
) -> Result<bool, String> {
    if wanted.is_empty() {
        return Ok(false);
    }
    // The title `A` alone is the window that has the focus: the v1 and the
    // v2 ask for it that way, and the rule is the macro of the v1 (source
    // `window.h:30-31` of v1.1.37.02).
    if wanted == "A" || wanted == "a" {
        return Ok(active);
    }
    mode.matches(title, wanted)
}

/// Parse a colour: `#rrggbb`, `#rgb`, or `rrggbb`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn parse_colour(colour: &str) -> Result<[u8; 3], String> {
    let text = colour
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x");
    if !text.is_ascii() {
        return Err(format!("{colour:?} is not a colour: write it as #rrggbb"));
    }
    let parse = |part: &str| -> Result<u8, String> {
        u8::from_str_radix(part, 16).map_err(|error| error.to_string())
    };
    match text.len() {
        6 => {
            let red = parse(&text[0..2])?;
            let green = parse(&text[2..4])?;
            let blue = parse(&text[4..6])?;
            Ok([red, green, blue])
        }
        3 => {
            let expand = |part: &str| -> Result<u8, String> {
                let value = parse(part)?;
                Ok(value * 17)
            };
            Ok([
                expand(&text[0..1])?,
                expand(&text[1..2])?,
                expand(&text[2..3])?,
            ])
        }
        _ => Err(format!("{colour:?} is not a colour: write it as #rrggbb")),
    }
}

/// The milliseconds since the epoch, for the scratch file names.
fn millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// The size of an image, read from its header.
///
/// WHY the gate: the size of the screen of a Mac comes from CoreGraphics,
/// and the capture is not read for it. The function is the one of the
/// hosts that read the size of the screen out of a capture.
#[cfg(not(target_os = "macos"))]
fn image_size(path: &Path) -> Option<(i64, i64)> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[1..4] != b"PNG" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as i64;
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as i64;
    Some((width, height))
}

/// Read the colour of the first pixel of a PNG, as `#rrggbb`.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn read_pixel(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(Path::new(path)).map_err(|error| error.to_string())?;
    let image = crate::picture::read(&bytes)?;
    let (red, green, blue) = image
        .colour_at(0, 0)
        .ok_or_else(|| "the capture is empty".to_string())?;
    Ok(format!("#{red:02x}{green:02x}{blue:02x}"))
}

#[cfg(not(target_os = "macos"))]
fn parse_ppm_p6(bytes: &[u8]) -> Option<crate::pictures::Picture> {
    if !bytes.starts_with(b"P6") {
        return None;
    }
    let mut pos = 2usize;
    let mut next_token = || -> Option<usize> {
        while pos < bytes.len() {
            let b = bytes[pos];
            if b.is_ascii_whitespace() {
                pos += 1;
            } else if b == b'#' {
                while pos < bytes.len() && bytes[pos] != b'\n' {
                    pos += 1;
                }
            } else {
                break;
            }
        }
        let start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if start == pos {
            return None;
        }
        std::str::from_utf8(&bytes[start..pos]).ok()?.parse().ok()
    };
    let width = next_token()?;
    let height = next_token()?;
    let maxval = next_token()?;
    if maxval != 255 || !bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
        return None;
    }
    pos += 1;
    let needed = width.checked_mul(height)?.checked_mul(3)?;
    let data = bytes.get(pos..pos.checked_add(needed)?)?;
    Some(crate::pictures::Picture {
        pixels: data.to_vec(),
        width,
        height,
    })
}

/// Capture a region via `grim -t ppm -` directly in memory without touching disk.
#[cfg(not(target_os = "macos"))]
fn grim_capture_rgb(region: (i64, i64, i64, i64)) -> Option<crate::pictures::Picture> {
    let (x, y, w, h) = region;
    let out = Command::new("grim")
        .args(["-t", "ppm", "-g", &format!("{x},{y} {w}x{h}"), "-"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ppm_p6(&out.stdout)
}

#[cfg(not(target_os = "macos"))]
fn search_rgb_pixel(pixels: &[u8], width: usize, target: [u8; 3]) -> Option<(i64, i64)> {
    if width == 0 {
        return None;
    }
    for (idx, chunk) in pixels.as_chunks::<3>().0.iter().enumerate() {
        if *chunk == target {
            return Some(((idx % width) as i64, (idx / width) as i64));
        }
    }
    None
}

/// Find a colour in an image; the position is relative to the image.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn search_pixel(path: &str, target: [u8; 3]) -> Option<(i64, i64)> {
    let bytes = std::fs::read(Path::new(path)).ok()?;
    let image = crate::picture::read(&bytes).ok()?;
    let (want_red, want_green, want_blue) = (target[0], target[1], target[2]);
    for y in 0..image.height {
        for x in 0..image.width {
            let (red, green, blue) = image.colour_at(x, y)?;
            if red == want_red && green == want_green && blue == want_blue {
                return Some((x as i64, y as i64));
            }
        }
    }
    None
}

/// The modifier names, for the report.
pub fn modifier_names() -> Vec<String> {
    MODIFIERS
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect()
}

/// Whether a name matches a pattern with the stars and the question
/// marks of a shell glob.
///
/// The pattern of a `Loop Files` is a glob: `*` is any number of
/// characters and `?` is one. The matcher is the same in every
/// language, so it is written out here.
pub(crate) fn name_matches(pattern: &str, name: &str) -> bool {
    // Measured on the binary of v2.0.19: the case of the
    // pattern and the case of the name do not count: the machine of v2 is
    // one that does not tell them apart.
    let pattern: Vec<char> = pattern
        .chars()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let name: Vec<char> = name
        .chars()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let mut table = vec![vec![false; name.len() + 1]; pattern.len() + 1];
    table[0][0] = true;
    for p in 1..=pattern.len() {
        if pattern[p - 1] == '*' {
            table[p][0] = table[p - 1][0];
        }
    }
    for p in 1..=pattern.len() {
        for n in 1..=name.len() {
            table[p][n] = match pattern[p - 1] {
                '*' => table[p - 1][n] || table[p][n - 1],
                '?' => table[p - 1][n - 1],
                letter => letter == name[n - 1] && table[p - 1][n - 1],
            };
        }
    }
    table[pattern.len()][name.len()]
}

// ---- the_helper_of_the_window
/// Where the program that draws the windows of the script is.
///
/// Two places, in the order that works for a binary that has been moved and for
/// one that has not:
///
/// 1. **beside the binary**, under `helper/` -- which is where a copy of the
///    runner carries it, and the convention the raven's helper follows;
/// 2. **under the crate** as it was compiled, which is right when the runner is
///    built where the sources are (the box builds its own), and is a build path
///    baked into the binary when it is not.
///
/// The first that exists wins. The answer when neither is there names both, so a
/// failure says where it looked rather than that something is missing.
///
/// WHY the name depends on the machine: the helper of the box is written with
/// GTK and the helper of a Mac is written with pyobjc, and the two speak the
/// same protocol over the same pipe.
fn the_helper_of_the_window() -> Result<std::path::PathBuf, String> {
    let name = if cfg!(target_os = "macos") {
        "ahk-gui-mac.py"
    } else {
        "ahk-gui.py"
    };
    let mut tried: Vec<String> = Vec::new();
    if let Ok(program) = std::env::current_exe() {
        for candidate in [std::fs::canonicalize(&program).ok(), Some(program)]
            .into_iter()
            .flatten()
        {
            if let Some(folder) = candidate.parent() {
                let beside = folder.join("helper").join(name);
                if beside.is_file() {
                    return Ok(beside);
                }
                let display = beside.to_string_lossy().into_owned();
                if !tried.contains(&display) {
                    tried.push(display);
                }
            }
        }
    }
    let under = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("helper")
        .join(name);
    if under.is_file() {
        return Ok(under);
    }
    tried.push(under.to_string_lossy().into_owned());
    Err(format!(
        "the program that draws the windows of the script is not where it was looked for: {}",
        tried.join(", ")
    ))
}

// ---- the_events_of_the_window
/// of letting the shell answer "not found": a failure that names a missing
/// program of another platform tells the script nothing it can act on.
/// Where the events of the windows of the script are written.
///
/// Derived from the process, so two runners on one machine do not read each
/// other's events, and nothing has to be kept: the helper and the reader both
/// compute the same name.
fn the_events_of_the_window() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ahk-gui-events-{}", std::process::id()))
}

// ---- quoted
/// A text as the JSON string of it, with the characters that JSON needs.
fn quoted(text: &str) -> String {    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(letter),
        }
    }
    out.push('"');
    out
}

// ---- the_number_in
/// The number after a name in an answer of the helper.
fn the_number_in(answer: &str, name: &str) -> Option<i64> {
    let rest = answer.split_once(name)?.1;
    let digits: String = rest
        .chars()
        .take_while(|letter| letter.is_ascii_digit() || *letter == '-')
        .collect();
    digits.parse().ok()
}

// ---- the_items_of_the_answer
/// The items of a list-shaped control, from the answer of the helper.
///
/// The helper answers the items joined by a line break and the count of
/// them. The count is what says how many there are: an item of the empty
/// text is still an item, and a control that is not list-shaped has none.
fn the_items_of_the_answer(answer: &str) -> Vec<String> {
    let count = the_number_in(answer, "\"count\": ").unwrap_or(0);
    if count <= 0 {
        return Vec::new();
    }
    let text = the_text_in(answer, "\"value\": ").unwrap_or_default();
    text.split('\n').map(|item| item.to_string()).collect()
}

// ---- the_text_in
/// The text after a name in an answer of the helper.
fn the_text_in(answer: &str, name: &str) -> Option<String> {
    let rest = answer.split_once(name)?.1.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut letters = rest.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => return Some(out),
            '\\' => {
                if let Some(next) = letters.next() {
                    out.push(match next {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        other => other,
                    });
                }
            }
            other => out.push(other),
        }
    }
    None
}

// ---- box_tools_are_near
/// Whether the tools of the box are there.
///
/// WHY the check is not a stub: the desktop says that it carries the GUI
/// and the script believes it. The program that draws the windows of the
/// script is the tool, and the answer of the check names the places
/// where it was looked for when it is not there.
/// The tools of the box that read and write the drives.
///
/// WHY the refusal on a Mac and on a FreeBSD: the label, the serial and the
/// ejection of a drive are read with the `lsblk`, the `eject` and the
/// `udisksctl` of a Linux, and neither of them has those tools. The reason
/// names the machine and not a program that is not there.
///
/// WHY the space of a drive is not here: it is read with the `df` of the
/// machine -- a program of every Unix -- and the type of the filesystem
/// comes from the table of the volumes, which the kernel of a Mac and the
/// `mount` of a FreeBSD publish.
#[cfg_attr(any(target_os = "macos", target_os = "freebsd"), allow(dead_code))]
fn the_tools_of_the_drives() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Err("the label, the serial and the ejection of a drive of a Mac are read with the `lsblk`, the `eject` and the `udisksctl` of a Linux, and a Mac has none of them."
            .to_string())
    }
    #[cfg(target_os = "freebsd")]
    {
        Err("the label, the serial and the ejection of a drive of a FreeBSD are read with the `lsblk`, the `eject` and the `udisksctl` of a Linux, and a FreeBSD has none of them."
            .to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
    {
        box_tools_are_near()
    }
}

fn box_tools_are_near() -> Result<(), String> {
    the_helper_of_the_window().map(|_| ())
}

/// The LED bit of a lock light: 0 Caps, 1 Num, 2 Scroll (the X default).
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn the_lock_bit(name: &str) -> Option<u32> {
    match name.to_lowercase().as_str() {
        "capslock" | "caps" => Some(0),
        "numlock" | "num" => Some(1),
        "scrolllock" | "scroll" => Some(2),
        _ => None,
    }
}

/// The answers of the helper of the tray, read on a thread of their own.
///
/// The thread owns the reader, so the wait for an answer is a receive with
/// a timeout instead of a read that cannot be given up on.
#[cfg(target_os = "linux")]
fn the_answers_of_the_tray(output: std::process::ChildStdout) -> std::sync::mpsc::Receiver<String> {
    use std::io::BufRead;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(output);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if sender.send(line.trim_end().to_string()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    receiver
}

/// Whether the helper of the tray took what it was asked.
///
/// The answer of the helper is JSON: `{"ok": true}` when it took it, and
/// `{"ok": false, "error": "..."}` when it did not. The reason of the
/// helper is carried as it is: a tray of a session that has no watcher of
/// the StatusNotifierItem says so.
#[cfg(target_os = "linux")]
fn the_tray_took(answer: &str) -> Result<(), String> {
    if answer.contains("\"ok\": true") {
        return Ok(());
    }
    Err(format!("the tray of the session refused: {answer}"))
}

/// Where the program that puts the icon of the script in the tray is.
///
/// The two places of the helper of the window, in the same order: beside
/// the binary, and under the crate as it was compiled.
#[cfg(target_os = "linux")]
fn the_helper_of_the_tray() -> Result<std::path::PathBuf, String> {
    let mut tried: Vec<String> = Vec::new();
    if let Ok(program) = std::env::current_exe()
        && let Some(folder) = program.parent() {
            let beside = folder.join("helper/ahk-tray.py");
            if beside.is_file() {
                return Ok(beside);
            }
            tried.push(beside.to_string_lossy().into_owned());
        }
    let under = Path::new(env!("CARGO_MANIFEST_DIR")).join("helper/ahk-tray.py");
    if under.is_file() {
        return Ok(under);
    }
    tried.push(under.to_string_lossy().into_owned());
    Err(format!(
        "the program that puts the icon of the script in the tray is not where it was looked for: {}",
        tried.join(", ")
    ))
}

/// Compute Win32 `GetSystemMetrics` (`0..=102`) values for Unix desktops
/// (Linux X11/Wayland, macOS, FreeBSD) using live screen dimensions, DPI scale,
/// and monitor count.
pub(crate) fn unix_system_metric(
    metric: i32,
    width: i64,
    height: i64,
    dpi: i64,
    monitors: i64,
) -> Option<i64> {
    let scale = |base_96: i64| -> i64 { ((base_96 as f64) * (dpi.max(48) as f64) / 96.0).round() as i64 };
    let val = match metric {
        0 => width,                                 // SM_CXSCREEN
        1 => height,                                // SM_CYSCREEN
        2 => scale(17),                             // SM_CXVSCROLL
        3 => scale(17),                             // SM_CYHSCROLL
        4 => scale(23),                             // SM_CYCAPTION
        5 => scale(1),                              // SM_CXBORDER
        6 => scale(1),                              // SM_CYBORDER
        7 | 8 => scale(3),                          // SM_CXFIXEDFRAME / SM_CYFIXEDFRAME
        9 => scale(17),                             // SM_CYVTHUMB
        10 => scale(17),                            // SM_CXHTHUMB
        11 | 12 => scale(32),                       // SM_CXICON / SM_CYICON
        13 | 14 => scale(32),                       // SM_CXCURSOR / SM_CYCURSOR
        15 => scale(20),                            // SM_CYMENU
        16 => width,                                // SM_CXFULLSCREEN
        17 => (height - scale(23)).max(0),          // SM_CYFULLSCREEN
        18 => 0,                                    // SM_CYKANJIWINDOW
        19 => 1,                                    // SM_MOUSEPRESENT
        20 => scale(17),                            // SM_CYVSCROLL
        21 => scale(17),                            // SM_CXHSCROLL
        22 => 0,                                    // SM_DEBUG
        23 => 0,                                    // SM_SWAPBUTTON
        28 => scale(136),                           // SM_CXMIN
        29 => scale(39),                            // SM_CYMIN
        30 => scale(36),                            // SM_CXSIZE
        31 => scale(22),                            // SM_CYSIZE
        32 | 33 => scale(4),                        // SM_CXSIZEFRAME / SM_CYSIZEFRAME
        34 => scale(136),                           // SM_CXMINTRACK
        35 => scale(39),                            // SM_CYMINTRACK
        36 | 37 => scale(4),                        // SM_CXDOUBLECLK / SM_CYDOUBLECLK
        38 | 39 => scale(75),                       // SM_CXICONSPACING / SM_CYICONSPACING
        40 => 0,                                    // SM_MENUDROPALIGNMENT
        41 => 0,                                    // SM_PENWINDOWS
        42 => 1,                                    // SM_DBCSENABLED (UTF-8)
        43 => 3,                                    // SM_CMOUSEBUTTONS
        44 => 0,                                    // SM_SECURE
        45 | 46 => scale(2),                        // SM_CXEDGE / SM_CYEDGE
        47 => scale(160),                           // SM_CXMINSPACING
        48 => scale(24),                            // SM_CYMINSPACING
        49 | 50 => scale(16),                       // SM_CXSMICON / SM_CYSMICON
        51 => scale(22),                            // SM_CYSMCAPTION
        52 | 53 => scale(22),                       // SM_CXSMSIZE / SM_CYSMSIZE
        54 | 55 => scale(19),                       // SM_CXMENUSIZE / SM_CYMENUSIZE
        56 => 8,                                    // SM_ARRANGE
        57 => scale(154),                           // SM_CXMINIMIZED
        58 => scale(24),                            // SM_CYMINIMIZED
        59 => width + scale(20),                    // SM_CXMAXTRACK
        60 => height + scale(20),                   // SM_CYMAXTRACK
        61 => width,                                // SM_CXMAXIMIZED
        62 => height,                               // SM_CYMAXIMIZED
        63 => 3,                                    // SM_NETWORK (network present)
        67 => 0,                                    // SM_CLEANBOOT (normal boot)
        68 | 69 => scale(4),                        // SM_CXDRAG / SM_CYDRAG
        70 => 0,                                    // SM_SHOWSOUNDS
        71 | 72 => scale(15),                       // SM_CXMENUCHECK / SM_CYMENUCHECK
        73 => 0,                                    // SM_SLOWMACHINE
        74 => 0,                                    // SM_MIDEASTENABLED
        75 => 1,                                    // SM_MOUSEWHEELPRESENT
        76 | 77 => 0,                               // SM_XVIRTUALSCREEN / SM_YVIRTUALSCREEN
        78 => width,                                // SM_CXVIRTUALSCREEN
        79 => height,                               // SM_CYVIRTUALSCREEN
        80 => monitors.max(1),                      // SM_CMONITORS
        81 => 1,                                    // SM_SAMEDISPLAYFORMAT
        82 => 1,                                    // SM_IMMENABLED
        83 | 84 => scale(1),                        // SM_CXFOCUSBORDER / SM_CYFOCUSBORDER
        86..=89 => 0,                               // Tablet/MediaCenter/Starter/ServerR2
        91 => 1,                                    // SM_MOUSEHORIZONTALWHEELPRESENT
        92 => scale(4),                             // SM_CXPADDEDBORDER
        93..=102 => 0,                              // Digitizer/Touch/Remote/etc.
        _ => return None,
    };
    Some(val)
}

/// Build `sudo` arguments for Unix `RunAs(User, Password, Domain)` execution.
fn build_unix_run_as_args(user: &str, has_password: bool, command: &str) -> Vec<String> {
    let mut args = Vec::new();
    if has_password {
        args.push("-S".to_string());
    } else {
        args.push("-n".to_string());
    }
    args.push("-u".to_string());
    args.push(user.to_string());
    args.push("--".to_string());
    args.push("sh".to_string());
    args.push("-c".to_string());
    args.push(command.to_string());
    args
}

/// Execute `command` under another Unix user account (`sudo -S`/`-n -u <user>`).
fn run_unix_as_user(
    user: &str,
    password: &str,
    command: &str,
    working_dir: Option<&str>,
    wait: bool,
) -> Result<(u32, i32, String, String), String> {
    use std::io::Write;
    let has_password = !password.is_empty();
    let args = build_unix_run_as_args(user, has_password, command);
    let mut cmd = Command::new("sudo");
    cmd.args(&args);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }
    if has_password {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    if wait {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    let mut child = cmd
        .spawn()
        .map_err(|error| format!("RunAs via sudo failed to start: {error}"))?;
    if has_password
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = writeln!(stdin, "{password}");
    }
    let pid = child.id();
    if !wait {
        return Ok((pid, 0, String::new(), String::new()));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok((
        pid,
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// Map official AHK `Shutdown(Flags)` bitmask to native Unix shutdown/reboot/logoff
/// command candidates for Linux, macOS, and FreeBSD.
fn unix_shutdown_plan(flags: i64, os: &str, user: &str) -> Vec<(&'static str, Vec<String>)> {
    let reboot = (flags & 2) != 0;
    let power_or_shut = (flags & (1 | 8)) != 0;
    let force = (flags & (4 | 16)) != 0;
    match os {
        "macos" => {
            if reboot {
                if force {
                    vec![("shutdown", vec!["-r".into(), "now".into()])]
                } else {
                    vec![
                        (
                            "osascript",
                            vec!["-e".into(), "tell application \"System Events\" to restart".into()],
                        ),
                        ("shutdown", vec!["-r".into(), "now".into()]),
                    ]
                }
            } else if power_or_shut {
                if force {
                    vec![("shutdown", vec!["-h".into(), "now".into()])]
                } else {
                    vec![
                        (
                            "osascript",
                            vec![
                                "-e".into(),
                                "tell application \"System Events\" to shut down".into(),
                            ],
                        ),
                        ("shutdown", vec!["-h".into(), "now".into()]),
                    ]
                }
            } else {
                vec![(
                    "osascript",
                    vec!["-e".into(), "tell application \"System Events\" to log out".into()],
                )]
            }
        }
        "freebsd" => {
            if reboot {
                vec![("shutdown", vec!["-r".into(), "now".into()])]
            } else if power_or_shut {
                vec![("shutdown", vec!["-p".into(), "now".into()])]
            } else if !user.is_empty() {
                vec![("pkill", vec!["-TERM".into(), "-u".into(), user.into()])]
            } else {
                vec![("kill", vec!["-TERM".into(), "-1".into()])]
            }
        }
        _ => {
            // Linux (systemd + non-systemd fallback)
            if reboot {
                let mut sc = vec!["reboot".to_string()];
                if force {
                    sc.push("-i".to_string());
                }
                vec![("systemctl", sc), ("shutdown", vec!["-r".into(), "now".into()])]
            } else if power_or_shut {
                let mut sc = vec!["poweroff".to_string()];
                if force {
                    sc.push("-i".to_string());
                }
                vec![("systemctl", sc), ("shutdown", vec!["-h".into(), "now".into()])]
            } else if !user.is_empty() {
                vec![
                    ("loginctl", vec!["terminate-user".into(), user.into()]),
                    ("pkill", vec!["-TERM".into(), "-u".into(), user.into()]),
                ]
            } else {
                vec![("kill", vec!["-TERM".into(), "-1".into()])]
            }
        }
    }
}

/// The code of the exit that the field 52 of `/proc/<pid>/stat` carries.
///
/// The fields of the file are counted from the first, and the name of the
/// program is the second and it may hold spaces and parentheses: the
/// counting starts after the last parenthesis of it, where the state of
/// the process is the third field. A process that has not left answers
/// the code of the last child that the kernel reaped for it, which is not
/// the code of its own exit, and the caller decides by the state.
fn the_exit_code_of_the_stat(stat: &str) -> Option<i32> {
    let after = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = after.split_whitespace().collect();
    let status: i32 = fields.get(52 - 3)?.parse().ok()?;
    Some(the_exit_code_of(status))
}

/// The code a process left with, out of the wait status of the kernel.
///
/// Measured on the CachyOS box, on the tree of this round: the `exit 7` of
/// a process answers **1792** in the field 52 of `/proc/<pid>/stat`, which
/// is `7 << 8` -- the field is the wait status and not the code. A normal
/// exit is the code in the high byte; a process that a signal killed has
/// the signal in the low bits, and its code is `128 + the signal`, which
/// is what the shell of the box reports.
fn the_exit_code_of(status: i32) -> i32 {
    let signal = status & 0x7F;
    if signal != 0 {
        128 + signal
    } else {
        (status >> 8) & 0xFF
    }
}

#[cfg(test)]
mod tests {
    use super::{
        LabDesktop, name_matches, the_exit_code_of_the_stat, the_icon_of_the_message_box,
        the_items_of_the_answer, the_kind_of_the_object_of_the_guest, the_pid_of_the_window,
        title_matches,
    };
    use ahk::desktop::TitleMatch;

    /// The field 52 of `/proc/<pid>/stat` is the code of the exit of a
    /// process that has left, and it is read the way the kernel writes it:
    /// the name of the program may hold spaces and parentheses, and the
    /// fields after it are counted from the state.
    #[test]
    fn the_code_of_the_exit_of_a_zombie_is_the_field_52_of_the_stat() {
        // The field is the wait status: the `exit 7` of the box answered
        // 1792 there, which is `7 << 8`.
        let mut fields = vec!["S".to_string()];
        for field in 4..=51 {
            fields.push(field.to_string());
        }
        fields.push((7 << 8).to_string());
        let stat = format!("1234 (a program (x86)) {}\n", fields.join(" "));
        assert_eq!(the_exit_code_of_the_stat(&stat), Some(7));
        // A process that a signal killed carries the signal in the low
        // bits, and its code is the one of the shell: 128 and the signal.
        let mut fields = vec!["S".to_string()];
        for _ in 4..=51 {
            fields.push("0".to_string());
        }
        fields.push("9".to_string());
        let killed = format!("1234 (a program) {}\n", fields.join(" "));
        assert_eq!(the_exit_code_of_the_stat(&killed), Some(137));
        // A process that has not left carries the zero of the field, and
        // the caller decides by the state of the process whether it means
        // anything.
        let running = format!("1234 (init) {}\n", {
            let mut fields = vec!["S".to_string()];
            for _ in 4..=52 {
                fields.push("0".to_string());
            }
            fields.join(" ")
        });
        assert_eq!(the_exit_code_of_the_stat(&running), Some(0));
        // A stat that stops before the field has no code.
        assert_eq!(the_exit_code_of_the_stat("1234 (init) S 0 0 0"), None);
        assert_eq!(the_exit_code_of_the_stat("not a stat"), None);
    }

    #[test]
    fn the_kind_of_an_object_of_the_guest_is_the_one_of_the_machine() {
        // `unk` is an object that does not know dispatch: the kind is 13,
        // the one the machine of Windows answers for it. No object of the
        // box answers it -- measured with a sweep of the members of the nine
        // classes the guest registers -- so the rule is pinned here.
        assert_eq!(the_kind_of_the_object_of_the_guest("obj"), 9);
        assert_eq!(the_kind_of_the_object_of_the_guest("unk"), 13);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn guest_array_wire_format_decodes_1d_and_2d_variants() {
        let mut desktop = LabDesktop::new();
        let one_d = desktop
            .decode_guest_array("8204;0:3;s:6f6e65,i:42,b:1", "Scripting.Dictionary")
            .expect("decodes 1D array");
        assert_eq!(
            one_d,
            ahk::desktop::ComAnswer::Array {
                kind: 0x200C,
                pointer: 0,
                dims: vec![(0, 3)],
                items: vec![
                    ahk::desktop::ComAnswer::Text("one".into()),
                    ahk::desktop::ComAnswer::Number(42.0),
                    ahk::desktop::ComAnswer::Number(1.0),
                ],
            }
        );

        let empty = desktop
            .decode_guest_array("8204;0:0;", "Scripting.Dictionary")
            .expect("decodes empty array");
        assert_eq!(
            empty,
            ahk::desktop::ComAnswer::Array {
                kind: 0x200C,
                pointer: 0,
                dims: vec![(0, 0)],
                items: Vec::new(),
            }
        );

        let two_d = desktop
            .decode_guest_array("8195;0:2,0:2;i:1,i:2,i:3,i:4", "Test.Array")
            .expect("decodes 2D array");
        assert_eq!(
            two_d,
            ahk::desktop::ComAnswer::Array {
                kind: 0x2003,
                pointer: 0,
                dims: vec![(0, 2), (0, 2)],
                items: vec![
                    ahk::desktop::ComAnswer::Number(1.0),
                    ahk::desktop::ComAnswer::Number(2.0),
                    ahk::desktop::ComAnswer::Number(3.0),
                    ahk::desktop::ComAnswer::Number(4.0),
                ],
            }
        );
    }

    /// The icon that the script gives to the tray is the icon of the box
    /// of a message, and the box with no icon is the box of the system.
    #[test]
    fn the_icon_of_the_tray_is_the_icon_of_the_box_of_a_message() {
        assert_eq!(
            the_icon_of_the_message_box("/usr/share/ahk/ahk.ico"),
            Some("/usr/share/ahk/ahk.ico".to_string())
        );
        // The `Menu, Tray, NoIcon` of the v1 takes the icon away.
        assert_eq!(the_icon_of_the_message_box(""), None);
    }

    /// The process of a window of a Wayland session comes from the listing
    /// of the compositor: the window is the one whose application and whose
    /// title are the same.
    #[test]
    fn the_pid_of_a_window_comes_from_the_listing_of_the_compositor() {
        let known = vec![
            ahk::desktop::WindowInfo {
                id: 1,
                title: "A terminal".to_string(),
                class: "kitty".to_string(),
                active: true,
                exe: String::new(),
                pid: 4321,
                text: String::new(),
            },
            ahk::desktop::WindowInfo {
                id: 2,
                title: "An editor".to_string(),
                class: "code".to_string(),
                active: false,
                exe: String::new(),
                pid: 1234,
                text: String::new(),
            },
        ];
        // The application and the title name the same window: that is the
        // first answer.
        assert_eq!(the_pid_of_the_window(&known, "code", "An editor"), 1234);
        // The application alone is the second answer.
        assert_eq!(the_pid_of_the_window(&known, "code", "other"), 1234);
        // The title alone is the last one.
        assert_eq!(the_pid_of_the_window(&known, "other", "An editor"), 1234);
        // A window that the listing does not know has no process.
        assert_eq!(the_pid_of_the_window(&known, "other", "other"), 0);
        assert_eq!(the_pid_of_the_window(&[], "code", "An editor"), 0);
    }
    /// The items of a list-shaped control come from the helper joined by a
    /// line break, and the count of them says how many there are.
    #[test]
    fn the_items_of_a_control_are_read_from_the_answer() {
        let said = "{\"ok\": true, \"value\": \"alpha\\nbeta\\ngamma\", \"count\": 3}";
        assert_eq!(
            the_items_of_the_answer(said),
            vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()]
        );
    }

    /// A control that is not list-shaped has no items, and the answer of
    /// the helper says so with the count.
    #[test]
    fn a_control_that_is_not_list_shaped_has_no_items() {
        let said = "{\"ok\": true, \"value\": \"\", \"count\": 0}";
        assert!(the_items_of_the_answer(said).is_empty());
    }

    /// An item of the empty text is still an item: the count is what says
    /// that there is one, and the text of it is empty.
    #[test]
    fn an_item_of_the_empty_text_is_still_an_item() {
        let said = "{\"ok\": true, \"value\": \"\", \"count\": 1}";
        assert_eq!(the_items_of_the_answer(said), vec![String::new()]);
        let said = "{\"ok\": true, \"value\": \"alpha\\n\\ngamma\", \"count\": 3}";
        assert_eq!(
            the_items_of_the_answer(said),
            vec!["alpha".to_string(), String::new(), "gamma".to_string()]
        );
    }

    /// The mode of v2 is the default one, 2: the title of the window has
    /// to contain the text that was asked for.
    #[test]
    fn a_title_contains_the_text_that_was_asked_for() {
        let mode = TitleMatch::Contains;
        assert!(title_matches("<host>/Login - Chromium", "Login", mode, false).expect("it matches"));
        assert!(
            title_matches("<host>/Login - Chromium", "<host>/Login - Chromium", mode, false)
                .expect("it matches")
        );
    }

    /// The case matters, the way it matters in v2: the window titles and
    /// the text are case-sensitive.
    #[test]
    fn the_case_of_the_title_matters() {
        let mode = TitleMatch::Contains;
        assert!(title_matches("<host>/Login - Chromium", "Chromium", mode, false).expect("it matches"));
        assert!(
            !title_matches("<host>/Login - Chromium", "chromium", mode, false).expect("it does not match")
        );
    }

    /// The case of the pattern and the case of the name do not count: the
    /// machine of v2 is one that does not tell them apart.
    /// Measured on the binary of v2.0.19.
    #[test]
    fn the_case_of_the_pattern_does_not_count() {
        assert!(name_matches("*.TXT", "b.txt"));
        assert!(name_matches("*.txt", "b.TXT"));
        assert!(name_matches("A*", "a.txt"));
    }

    /// A title that is not there is not there, and a text that is empty
    /// is not a text that every title contains.
    #[test]
    fn a_title_that_is_not_there_is_not_there() {
        let mode = TitleMatch::Contains;
        assert!(
            !title_matches("<host>/Login - Chromium", "Firefox", mode, false).expect("it does not match")
        );
        assert!(!title_matches("<host>/Login - Chromium", "", mode, false).expect("it does not match"));
    }

    #[test]
    fn lab_menus_support_update_insert_submenus_icons_tray_and_delete() {
        use ahk::desktop::{WindowsChange, WindowsRead};
        let mut desktop = LabDesktop::new();
        let main = desktop.menu_create().unwrap();
        let sub = desktop.menu_create().unwrap();

        desktop.menu_add(main, "Open", "OnOpen").unwrap();
        desktop.menu_update(main, "Open", "OnOpen2").unwrap();
        desktop.menu_update(main, "Save", "OnSave").unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 2);

        desktop.menu_insert(main, "New", "OnNew", "Open").unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 3);
        assert!(desktop.menu_insert(main, "X", "OnX", "Missing").is_err());

        desktop.menu_add(sub, "Recent", "OnRecent").unwrap();
        desktop.menu_set_submenu(main, "Open", sub).unwrap();
        desktop.menu_set_icon(main, "Save", "save.png", 1).unwrap();
        desktop.menu_set_icon(main, "Save", "", 0).unwrap();
        desktop.the_menu_of_the_tray_of_the_script(main).unwrap();
        assert_eq!(desktop.menu_show_at(main, 10, 20).unwrap(), None);

        // Deleting a submenu also removes the parent item pointing to it.
        desktop.menu_delete_the_menu(sub).unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 2);

        desktop.menu_delete_all(main).unwrap();
        assert_eq!(desktop.menu_count(main).unwrap(), 0);
        desktop.menu_delete_the_menu(main).unwrap();
        assert!(desktop.menu_count(main).is_err());
    }

    #[test]
    fn lab_com_refcounting_default_write_and_signal_parsing() {
        use super::parse_busctl_signal_member;
        use ahk::desktop::{Com, ComValue};

        let mut desktop = LabDesktop::new();
        let val = desktop
            .com_value_is_made(8, ComValue::Text("hello".to_string()))
            .unwrap();
        assert_eq!(desktop.com_pointer_is_counted(val.pointer).unwrap(), 2);
        assert_eq!(desktop.com_pointer_is_released(val.pointer).unwrap(), 1);
        desktop
            .com_default_is_written(&val, ComValue::Text("updated".to_string()))
            .unwrap();
        assert_eq!(
            desktop.the_made_value(val.pointer).unwrap().value,
            "updated"
        );
        assert_eq!(desktop.com_pointer_is_released(val.pointer).unwrap(), 0);
        assert!(desktop.com_pointer_is_counted(val.pointer).is_err());

        assert_eq!(
            parse_busctl_signal_member(
                "‣ Type=signal  Endian=l  Flags=1  Version=1 Cookie=42\n  Member=PropertiesChanged"
            ),
            Some("PropertiesChanged")
        );
        assert_eq!(
            parse_busctl_signal_member("‣ Type=method_call Member=Get"),
            None
        );

        use super::{
            dbus_send_typed_arg, parse_dbus_monitor_signal_member, parse_dbus_send_answer,
            parse_dbus_xml_interface_members,
        };
        assert_eq!(
            parse_dbus_monitor_signal_member(
                "signal time=1700000.0 sender=:1.42 -> destination=(null) serial=9 path=/org/example; interface=org.example.App; member=Changed"
            ),
            Some("Changed")
        );
        assert_eq!(
            parse_dbus_monitor_signal_member("method call sender=:1.42 member=Get"),
            None
        );
        assert_eq!(dbus_send_typed_arg('i', "42"), "int32:42");
        assert_eq!(dbus_send_typed_arg('s', "hello"), "string:hello");
        assert_eq!(
            parse_dbus_send_answer("method return time=1.0 sender=:1.1\n   variant       string \"ok\"\n"),
            ahk::desktop::ComAnswer::Text("ok".to_string())
        );
        assert_eq!(
            parse_dbus_send_answer("method return time=1.0 sender=:1.1\n   int32 42\n"),
            ahk::desktop::ComAnswer::Number(42.0)
        );
        let xml = "\
<node>
  <interface name=\"org.example.Player\">
    <method name=\"Play\"/>
    <method name=\"Pause\"/>
    <property name=\"Volume\" type=\"d\" access=\"readwrite\"/>
  </interface>
</node>";
        assert_eq!(
            parse_dbus_xml_interface_members(xml, "org.example.Player", "method"),
            vec!["Play", "Pause"]
        );
        assert_eq!(
            parse_dbus_xml_interface_members(xml, "org.example.Player", "property"),
            vec!["Volume"]
        );
    }

    #[test]
    fn lab_clip_cursor_script_window_and_messages() {
        use ahk::desktop::{Pointer, WindowsChange, WindowsRead};

        let mut desktop = LabDesktop::new();
        assert_eq!(desktop.clamp_pointer(500, 500), (500, 500));
        desktop.clip_cursor(Some((10, 20, 100, 200))).unwrap();
        assert_eq!(desktop.clamp_pointer(5, 500), (10, 200));
        assert_eq!(desktop.clamp_pointer(50, 80), (50, 80));
        desktop.clip_cursor(None).unwrap();
        assert_eq!(desktop.clamp_pointer(5, 500), (5, 500));

        let hwnd = desktop.script_window().unwrap();
        assert_eq!(hwnd, 1);
        desktop.watch_a_message(0x0401).unwrap();
        desktop.post_a_message(hwnd, 0x0401, 7, 9).unwrap();
        assert_eq!(desktop.send_a_message(hwnd, 0x0401, 1, 2).unwrap(), 0);
        assert_eq!(desktop.message_queue.len(), 2);
    }

    #[test]
    fn lab_v2_1_modeless_menu_cue_font_and_message_handlers() {
        use ahk::desktop::{WindowsChange, WindowsRead};

        let mut desktop = LabDesktop::new();
        let menu = desktop.menu_create().unwrap();
        desktop.menu_add(menu, "Open", "OnOpen").unwrap();
        // Modeless `menu_show_wait(menu, false)` returns immediately without blocking.
        assert_eq!(desktop.menu_show_wait(menu, false).unwrap(), None);

        desktop.gui_set_cue(1, "Edit1", "Type here...").unwrap();
        assert_eq!(
            desktop.gui_cues,
            vec![("edit1".to_string(), "Type here...".to_string())]
        );
        assert_eq!(desktop.gui_font_handle(0).unwrap(), 0);

        desktop.gui_on_message(1, 0x0005, "OnSize", true).unwrap();
        desktop
            .gui_control_on_message("Edit1", 0x0100, "OnKeyDown", true)
            .unwrap();
        assert_eq!(desktop.gui_message_handlers.len(), 2);
        desktop.gui_on_message(1, 0x0005, "OnSize", false).unwrap();
        assert_eq!(desktop.gui_message_handlers.len(), 1);
    }

    #[test]
    fn lab_com_shims_and_inputhook_run_end_to_end_from_ahk_scripts() {
        use ahk::Runtime;
        use std::time::Duration;

        // The InputHook of the script takes the keyboard of the machine.
        let _held = crate::hotkeys::the_keyboard_is_taken();
        let tmp = std::env::temp_dir().join(format!("ahk-lab-fso-{}.txt", std::process::id()));
        let tmp_str = tmp.to_string_lossy().replace('\\', "/");
        let mut source = format!(
            concat!(
                "d := ComObject(\"Scripting.Dictionary\")\n",
                "d.Add(\"alpha\", 10)\n",
                "d[\"beta\"] := \"hello\"\n",
                "FileAppend \"d_alpha=\" d[\"alpha\"] \"`n\", \"*\"\n",
                "FileAppend \"d_beta=\" d.Item(\"beta\") \"`n\", \"*\"\n",
                "FileAppend \"d_count=\" d.Count \"`n\", \"*\"\n",
                "FileAppend \"d_exists=\" d.Exists(\"alpha\") \"`n\", \"*\"\n",
                "ks := d.Keys()\n",
                "its := d.Items()\n",
                "FileAppend \"d_keys_type=\" Type(ks) \",\" ComObjType(ks) \",\" ks.MinIndex() \",\" ks.MaxIndex() \",\" ks[0] \",\" ks[1] \"`n\", \"*\"\n",
                "FileAppend \"d_items=\" its[0] \",\" its[1] \"`n\", \"*\"\n",
                "d.Remove(\"alpha\")\n",
                "FileAppend \"d_after=\" d.Count \"`n\", \"*\"\n",
                "\n",
                "sh := ComObject(\"WScript.Shell\")\n",
                "FileAppend \"exec_out=\" sh.Exec(\"printf 'linux-ok'\").StdOut.ReadAll() \"`n\", \"*\"\n",
                "\n",
                "fso := ComObject(\"Scripting.FileSystemObject\")\n",
                "f := fso.CreateTextFile(\"{tmp}\", true)\n",
                "f.WriteLine(\"line-one\")\n",
                "f.Close()\n",
                "FileAppend \"f_exists=\" fso.FileExists(\"{tmp}\") \"`n\", \"*\"\n",
                "r := fso.OpenTextFile(\"{tmp}\", 1)\n",
                "FileAppend \"f_content=\" r.ReadAll(), \"*\"\n",
                "r.Close()\n",
                "fso.DeleteFile(\"{tmp}\")\n",
                "FileAppend \"f_deleted=\" fso.FileExists(\"{tmp}\") \"`n\", \"*\"\n",
                "\n",
                "st := ComObject(\"ADODB.Stream\")\n",
                "st.Type := 2\n",
                "st.Charset := \"UTF-8\"\n",
                "st.Open()\n",
                "st.WriteText(\"stream-data\")\n",
                "st.Position := 0\n",
                "FileAppend \"st_text=\" st.ReadText() \"`n\", \"*\"\n",
                "st.Close()\n",
            ),
            tmp = tmp_str
        );
        if cfg!(target_os = "linux") {
            source.push_str(concat!(
                "\n",
                "ih := InputHook(\"L3 H\")\n",
                "ih.Start()\n",
                "FileAppend \"hook_active=\" A_KeybdHookInstalled \"`n\", \"*\"\n",
                "FileAppend \"in_prog=\" ih.InProgress \"`n\", \"*\"\n",
                "ih.Stop()\n",
                "FileAppend \"hook_after=\" A_KeybdHookInstalled \"`n\", \"*\"\n",
                "FileAppend \"end_reason=\" ih.EndReason \"`n\", \"*\"\n",
            ));
        }

        let statements = ahk::parse_with(&source, ahk::dialect::v2_1()).expect("parses");
        let mut desktop = LabDesktop::new();
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2_1())
            .with_source(&source)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);

        let mut expected = vec![
            "d_alpha=10",
            "d_beta=hello",
            "d_count=2",
            // The v2 answers 1 for a true: measured on the binary of
            // v2.0.33, `dict.Exists("one")` is `1`. The shim carried the
            // `-1` of `VARIANT_TRUE` of the machine until the read of
            // `VT_BOOL` was corrected.
            "d_exists=1",
            "d_keys_type=ComObjArray,8204,0,1,alpha,beta",
            "d_items=10,hello",
            "d_after=1",
            "exec_out=linux-ok",
            "f_exists=-1",
            "f_content=line-one",
            "f_deleted=0",
            "st_text=stream-data",
        ];
        if cfg!(target_os = "linux") {
            expected.extend([
                "hook_active=1",
                "in_prog=1",
                "hook_after=0",
                "end_reason=Stopped",
            ]);
        }
        let lines: Vec<&str> = report.console.lines().collect();
        assert_eq!(lines, expected);
    }

    #[test]
    fn lab_v1_and_v2_com_shims_and_inputhook_end_to_end() {
        use ahk::Runtime;
        use std::time::Duration;

        // The InputHook of the scripts takes the keyboard of the machine.
        let _held = crate::hotkeys::the_keyboard_is_taken();
        // 1. AutoHotkey v1: ComObjCreate / ComObj + Scripting.Dictionary + WScript.Shell + FSO + ADODB.Stream + InputHook
        let tmp = std::env::temp_dir().join(format!("ahk-lab-v1-fso-{}.txt", std::process::id()));
        let tmp_str = tmp.to_string_lossy().replace('\\', "/");
        let mut v1_source = format!(
            concat!(
                "d := ComObjCreate(\"Scripting.Dictionary\")\n",
                "d.Add(\"alpha\", 10)\n",
                "d[\"beta\"] := \"v1-val\"\n",
                "FileAppend, % \"d=\" d[\"alpha\"] \",\" d.Item(\"beta\") \",\" d.Count \"`n\", *\n",
                "sh := ComObj(\"WScript.Shell\")\n",
                "FileAppend, % \"sh=\" sh.Exec(\"printf 'v1-shell'\").StdOut.ReadAll() \"`n\", *\n",
                "fso := ComObjCreate(\"Scripting.FileSystemObject\")\n",
                "f := fso.CreateTextFile(\"{tmp}\", true)\n",
                "f.WriteLine(\"v1-file\")\n",
                "f.Close()\n",
                "r := fso.OpenTextFile(\"{tmp}\", 1)\n",
                "FileAppend, % \"fso=\" r.ReadAll(), *\n",
                "r.Close()\n",
                "fso.DeleteFile(\"{tmp}\")\n",
                "st := ComObjCreate(\"ADODB.Stream\")\n",
                "st.Type := 2\n",
                "st.Charset := \"UTF-8\"\n",
                "st.Open()\n",
                "st.WriteText(\"v1-stream\")\n",
                "st.Position := 0\n",
                "FileAppend, % \"st=\" st.ReadText() \"`n\", *\n",
                "st.Close()\n",
            ),
            tmp = tmp_str
        );
        if cfg!(target_os = "linux") {
            v1_source.push_str(concat!(
                "ih := InputHook(\"L3\")\n",
                "ih.Start()\n",
                "FileAppend, % \"hk=\" ih.InProgress \"`n\", *\n",
                "ih.Stop()\n",
                "FileAppend, % \"hk_after=\" ih.InProgress \",\" ih.EndReason \"`n\", *\n",
            ));
        }
        let v1_stmts = ahk::parse_with(&v1_source, ahk::dialect::v1()).expect("v1 parses");
        let mut desktop = LabDesktop::new();
        let v1_report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v1())
            .with_source(&v1_source)
            .run(&v1_stmts);
        assert!(v1_report.ok, "{:?}", v1_report.error);
        let mut v1_expected = vec![
            "d=10,v1-val,2",
            "sh=v1-shell",
            "fso=v1-file",
            "st=v1-stream",
        ];
        if cfg!(target_os = "linux") {
            v1_expected.extend(["hk=1", "hk_after=0,Stopped"]);
        }
        assert_eq!(v1_report.console.lines().collect::<Vec<_>>(), v1_expected);

        // 2. AutoHotkey v2.0: ComObject shims + InputHook
        let mut v2_source = String::from(concat!(
            "d := ComObject(\"Scripting.Dictionary\")\n",
            "d[\"k\"] := \"v2-val\"\n",
            "FileAppend \"d=\" d[\"k\"] \"`n\", \"*\"\n",
            "sh := ComObject(\"WScript.Shell\")\n",
            "FileAppend \"sh=\" sh.Exec(\"printf 'v2-shell'\").StdOut.ReadAll() \"`n\", \"*\"\n",
        ));
        if cfg!(target_os = "linux") {
            v2_source.push_str(concat!(
                "ih := InputHook(\"L3\")\n",
                "ih.Start()\n",
                "FileAppend \"hk=\" ih.InProgress \"`n\", \"*\"\n",
                "ih.Stop()\n",
                "FileAppend \"hk_after=\" ih.InProgress \",\" ih.EndReason \"`n\", \"*\"\n",
            ));
        }
        let v2_stmts = ahk::parse_with(&v2_source, ahk::dialect::v2()).expect("v2 parses");
        let mut desktop2 = LabDesktop::new();
        let v2_report = Runtime::new(&mut desktop2, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2())
            .with_source(&v2_source)
            .run(&v2_stmts);
        assert!(v2_report.ok, "{:?}", v2_report.error);
        let mut v2_expected = vec!["d=v2-val", "sh=v2-shell"];
        if cfg!(target_os = "linux") {
            v2_expected.extend(["hk=1", "hk_after=0,Stopped"]);
        }
        assert_eq!(v2_report.console.lines().collect::<Vec<_>>(), v2_expected);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn lab_linux_dllcall_sigsegv_try_catch_and_a_last_error() {
        use ahk::Runtime;
        use std::time::Duration;

        let source = concat!(
            "caught := \"\"\n",
            "try {\n",
            "    DllCall(\"libc.so.6\\strlen\", \"Ptr\", 1, \"CDecl UPtr\")\n",
            "} catch as e {\n",
            "    caught := e.Message\n",
            "}\n",
            "FileAppend \"caught=\" caught \"`n\", \"*\"\n",
            "A_LastError := 0\n",
            "fd := DllCall(\"libc.so.6\\open\", \"AStr\", \"/no-such-ahk-file-xyz\", \"Int\", 0, \"CDecl Int\")\n",
            "FileAppend \"fd=\" fd \",err=\" A_LastError \"`n\", \"*\"\n",
        );
        let stmts = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
        let mut desktop = LabDesktop::new();
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(ahk::dialect::v2_1())
            .with_source(source)
            .run(&stmts);
        assert!(report.ok, "{:?}", report.error);
        let lines: Vec<&str> = report.console.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("An exception was thrown."), "got {:?}", lines[0]);
        assert_eq!(lines[1], "fd=-1,err=2");
    }

    /// The names of the v1 ask for the part of the mixer and for the
    /// control: the master is the sink, the microphone is the source, and
    /// the wave is the component that has no control at all.
    #[test]
    fn the_names_of_the_v1_ask_for_the_part_of_the_mixer() {
        use super::{ThePart, the_mute_is_asked, the_part_of_the_v1};
        use ahk::desktop::SoundFailure;
        assert_eq!(the_part_of_the_v1(""), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Master"), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Speakers"), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v1("Microphone"), Ok(ThePart::TheSource));
        assert_eq!(the_part_of_the_v1("microphone:2"), Ok(ThePart::TheSource));
        // The wave is the component that the machine has and that has no
        // control at all.
        assert_eq!(the_part_of_the_v1("Wave"), Err(SoundFailure::NoControl));
        // A component that the mixer of the machine does not have.
        assert_eq!(the_part_of_the_v1("CD"), Err(SoundFailure::NoComponent));
        // The control of the v1 is the volume or the mute, and the empty
        // text is the volume: the `SoundGet, out` without a component and
        // without a control answers the volume of the master.
        assert_eq!(the_mute_is_asked(""), Ok(false));
        assert_eq!(the_mute_is_asked("Volume"), Ok(false));
        assert_eq!(the_mute_is_asked("vol"), Ok(false));
        assert_eq!(the_mute_is_asked("Mute"), Ok(true));
        assert_eq!(the_mute_is_asked("Balance"), Err(SoundFailure::NoControl));
    }

    /// The component of the v2 is the master of the device or the
    /// microphone, and every other name is a component that the mixer of
    /// the machine does not have.
    #[test]
    fn the_component_of_the_v2_is_the_master_or_the_microphone() {
        use super::{ThePart, the_part_of_the_v2};
        assert_eq!(the_part_of_the_v2(""), Ok(ThePart::TheSink));
        assert_eq!(the_part_of_the_v2("Microphone"), Ok(ThePart::TheSource));
        assert_eq!(
            the_part_of_the_v2("Master"),
            Err("Component not found".to_string())
        );
    }

    /// The device of the sound is named by its number or by its name, and
    /// the tree of the box writes the number with a `#` in front.
    #[test]
    fn the_device_of_the_sound_is_a_number_or_a_name() {
        use super::the_number_of_the_device;
        assert_eq!(the_number_of_the_device("2"), Some("2"));
        assert_eq!(the_number_of_the_device("#2"), Some("2"));
        assert_eq!(the_number_of_the_device("#"), None);
        assert_eq!(the_number_of_the_device(""), None);
        assert_eq!(the_number_of_the_device("alsa_output.pci-0000"), None);
        assert_eq!(the_number_of_the_device("#2a"), None);
    }

    /// The name of the X server is the name of the font of the cursor, and
    /// the dialect names the shape the way the Windows does.
    #[test]
    fn the_shape_of_the_cursor_is_the_name_of_the_dialect() {
        use super::the_shape_of_the_cursor;
        assert_eq!(the_shape_of_the_cursor("left_ptr"), Some("Arrow"));
        assert_eq!(the_shape_of_the_cursor("default"), Some("Arrow"));
        assert_eq!(the_shape_of_the_cursor("xterm"), Some("IBeam"));
        assert_eq!(the_shape_of_the_cursor("watch"), Some("Wait"));
        assert_eq!(the_shape_of_the_cursor("hand2"), Some("Hand"));
        assert_eq!(the_shape_of_the_cursor("fleur"), Some("SizeAll"));
        // A name that the server gives and that the dialect does not know
        // is the "Unknown" of the dialect.
        assert_eq!(the_shape_of_the_cursor("a-cursor-of-the-server"), Some("Unknown"));
        // The server has no name for the cursor: the shape of it is not a
        // thing that the tree can name.
        assert_eq!(the_shape_of_the_cursor(""), None);
    }

    /// FreeBSD `mixer(8)` volume and mute parsers handle FreeBSD 14+ and legacy formats.
    #[test]
    fn freebsd_mixer_parsers_read_volume_and_mute() {
        use super::{freebsd_mixer_muted, freebsd_mixer_volume};
        assert_eq!(freebsd_mixer_volume("vol.volume=0.75:0.75\n"), Some(75.0));
        assert_eq!(freebsd_mixer_volume("mic.volume=0.50:0.50"), Some(50.0));
        assert_eq!(
            freebsd_mixer_volume("Mixer vol      is currently set to  80:80"),
            Some(80.0)
        );
        assert_eq!(freebsd_mixer_volume(""), None);
        assert_eq!(freebsd_mixer_muted("vol.mute=1\n"), Some(true));
        assert_eq!(freebsd_mixer_muted("vol.mute=0\n"), Some(false));
        assert_eq!(freebsd_mixer_muted("mic.mute=on"), Some(true));
        assert_eq!(freebsd_mixer_muted("mic.mute=off"), Some(false));
        assert_eq!(freebsd_mixer_muted(""), None);
    }

    /// FreeBSD `sysctl`/`glabel`/`geom` drive parsers extract disks, labels, and serials.
    #[test]
    fn freebsd_drive_parsers_extract_disks_labels_and_serials() {
        use super::{
            freebsd_base_disk, freebsd_geom_disk_ident, freebsd_glabel_for_device,
            freebsd_sysctl_disks,
        };
        assert_eq!(freebsd_sysctl_disks("vtbd0 cd0 nda0\n"), vec!["vtbd0", "cd0", "nda0"]);
        assert_eq!(freebsd_base_disk("/dev/vtbd0p3"), "vtbd0");
        assert_eq!(freebsd_base_disk("/dev/ada0s1a"), "ada0");
        assert_eq!(freebsd_base_disk("/dev/cd0"), "cd0");

        let glabel = "\
                  Name  Status  Components\n\
         gpt/rootfs      N/A  vtbd0p3\n\
         gpt/efiboot0    N/A  vtbd0p1\n";
        assert_eq!(
            freebsd_glabel_for_device(glabel, "/dev/vtbd0p3").as_deref(),
            Some("rootfs")
        );
        assert_eq!(freebsd_glabel_for_device(glabel, "/dev/vtbd0p9"), None);

        let geom = "\
Geom name: vtbd0\n\
Providers:\n\
1. Name: vtbd0\n\
   Mediasize: 21474836480 (20G)\n\
   ident: BHYVE-1234-ABCD\n";
        assert_eq!(
            freebsd_geom_disk_ident(geom).as_deref(),
            Some("BHYVE-1234-ABCD")
        );
    }

    #[test]
    fn unix_sysget_runas_shutdown_and_block_input_helpers() {
        use super::{build_unix_run_as_args, unix_shutdown_plan, unix_system_metric};

        // SysGet metrics scale cleanly with DPI and monitor dimensions.
        assert_eq!(unix_system_metric(0, 1920, 1080, 96, 2), Some(1920));
        assert_eq!(unix_system_metric(1, 1920, 1080, 96, 2), Some(1080));
        assert_eq!(unix_system_metric(4, 1920, 1080, 96, 2), Some(23)); // SM_CYCAPTION at 100%
        assert_eq!(unix_system_metric(4, 3840, 2160, 192, 2), Some(46)); // SM_CYCAPTION at 200%
        assert_eq!(unix_system_metric(19, 1920, 1080, 96, 1), Some(1)); // SM_MOUSEPRESENT
        assert_eq!(unix_system_metric(43, 1920, 1080, 96, 1), Some(3)); // SM_CMOUSEBUTTONS
        assert_eq!(unix_system_metric(80, 1920, 1080, 96, 3), Some(3)); // SM_CMONITORS
        assert_eq!(unix_system_metric(999, 1920, 1080, 96, 1), None);

        // RunAs builds sudo -S (with password) and sudo -n (without password).
        assert_eq!(
            build_unix_run_as_args("alice", true, "id"),
            vec!["-S", "-u", "alice", "--", "sh", "-c", "id"]
        );
        assert_eq!(
            build_unix_run_as_args("alice", false, "id"),
            vec!["-n", "-u", "alice", "--", "sh", "-c", "id"]
        );

        // Shutdown plans map flags across Linux, macOS, and FreeBSD.
        let linux_reboot = unix_shutdown_plan(2 | 4, "linux", "alice");
        assert_eq!(linux_reboot[0].0, "systemctl");
        assert_eq!(linux_reboot[0].1, vec!["reboot", "-i"]);
        let linux_poweroff = unix_shutdown_plan(9, "linux", "alice");
        assert_eq!(linux_poweroff[0].1, vec!["poweroff"]);
        let linux_logoff = unix_shutdown_plan(0, "linux", "alice");
        assert_eq!(linux_logoff[0].0, "loginctl");
        let mac_reboot = unix_shutdown_plan(2, "macos", "alice");
        assert_eq!(mac_reboot[0].0, "osascript");
        let bsd_poweroff = unix_shutdown_plan(8, "freebsd", "alice");
        assert_eq!(bsd_poweroff[0].1, vec!["-p", "now"]);

        // LinuxInputBlocker safely turns Off without touching hardware.
        let mut blocker = crate::hotkeys::LinuxInputBlocker::new();
        assert!(!blocker.is_active());
        blocker.set_blocked(false).unwrap();
        assert!(!blocker.is_active());
    }
}

/// The number of the thread that started the process, on Linux.
#[cfg(all(test, target_os = "linux"))]
mod the_tests_of_the_main_thread {
    use super::the_main_thread_id;

    /// The kernel's thread id of the thread that asks.
    fn the_thread_of_this_one() -> i64 {
        unsafe extern "C" {
            fn gettid() -> i32;
        }
        unsafe { gettid() as i64 }
    }

    /// The number of the thread that started the process is read once and
    /// kept: a worker that asks for it reads the same number, whatever
    /// thread read it first. The runner reads it on the thread that makes
    /// the desktop, which is the thread the process started on.
    #[test]
    fn the_number_of_the_main_thread_does_not_move_to_a_worker() {
        let here = the_main_thread_id().expect("the box says the thread that started it");
        let mine = the_thread_of_this_one();
        let (of_the_worker, the_worker) = std::thread::spawn(|| {
            (
                the_main_thread_id().expect("the box says the thread that started it"),
                the_thread_of_this_one(),
            )
        })
        .join()
        .expect("the worker ends");
        assert_eq!(here, of_the_worker);
        assert_ne!(mine, the_worker, "the worker reads the thread it runs on");
    }
}
