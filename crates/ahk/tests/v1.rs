//! The legacy dialect, against a fake desktop.
//!
//! The v1 has a grammar of its own and a table of its own, and these
//! cases are about what the dialect means: the command whose parameters
//! are texts, the equal sign that assigns, and the command that writes
//! into a variable of the script.
//!
//! The cases were measured on the binary of AutoHotkey v1.1.37.02 and the probes are in `egm-review/probe_v1_semantics.py`,
//! in `egm-review/probe_v1_semantics2.py` and in
//! `egm-review/probe_v1_semantics3.py`.

use ahk::desktop::{ThePlaceOfTheV1, TheStyleOfTheV1, Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, TheOriginOfTheMenu, Timers, Windows, WindowsChange, WindowsRead};
use ahk::dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeValue, encode, encode_number};
use ahk::runtime::{Report, Runtime, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

/// The turn of the tests: the settings of the script live in a static, and
/// the runtime writes the defaults of its dialect when it is made. Two cases
/// that run a script cannot run at the same time, or the one that reads a
/// setting reads the one that the other wrote.
static THE_TURN: Mutex<()> = Mutex::new(());

/// The text that the machine writes into the buffer of a variable.
const THE_TEXT: &str = "the text of the machine";

/// A message box the fake was asked for: the text, the title, the options and
/// the time the box waits for the person.
type TheBoxOfTheFake = (String, String, i64, Option<f64>);

/// A desktop that does nothing: the cases of the dialect do not need the
/// machine, and the methods that a capability does not have answer that
/// they do not have it.
struct Fake {
    /// What is on the clipboard of the fake.
    clipboard: String,
    /// What the machine was asked, in the order of the questions.
    calls: RefCell<Vec<String>>,
    /// The mode that the machine was asked for, when it lists the files.
    modes: RefCell<Vec<String>>,
    /// The hotkeys that the fake fires, in the order of the questions.
    fired: RefCell<Vec<String>>,
    /// The window of the script, when the cases make one.
    gui: RefCell<Option<TheWindow>>,
    /// The windows of the v1, by the name that the script gave them.
    ///
    /// The v1 names its windows, and the name is what the `Gui, Name:`
    /// and the `GuiControl, Name:` use to find them. The window that has
    /// no name is the one of the thread.
    guis: RefCell<BTreeMap<String, TheWindowOfTheV1>>,
    /// The number of the menus that the machine has made.
    ///
    /// The machine gives a number to every menu that it makes, and the
    /// number of a menu is the one that the `MenuGetHandle` answers.
    menus: RefCell<u64>,
    /// The number of the menu that the bar of the window of the script is.
    ///
    /// The machine of Windows does not destroy a menu that a window uses as
    /// its bar ("As a precaution, don't allow a menu to be destroyed if a
    /// window is using it as its menu bar", the source of the v1,
    /// `script_menu.cpp:1340-1345`), and the fake does the same.
    bar: RefCell<u64>,
    /// The item that the user chooses when the machine shows a menu.
    ///
    /// The answer of the machine is the callback of the item that was
    /// chosen, and the tree runs it.
    chosen: RefCell<Option<String>>,
    /// The windows of the machine, in the order that they are listed.
    ///
    /// The cases of the window family name a window of another program,
    /// and the fake has the ones that they need.
    windows: Vec<ahk::desktop::WindowInfo>,
    /// The message boxes the script asked for: the text, the title, the
    /// options and the time the box waits for the person.
    boxes: RefCell<Vec<TheBoxOfTheFake>>,
    /// The name of the button that the fake presses.
    the_button: String,
}

/// A window of the v1 of the fake.
///
/// The controls of it are the ones that the script put in it, and each one
/// has the class of the machine, the text of it and the name of the
/// variable that it is bound to.
#[derive(Default)]
struct TheWindowOfTheV1 {
    /// Whether the window is open.
    open: bool,
    /// The controls of it, in the order that they were made.
    controls: Vec<TheControlOfTheFake>,
}

/// A control of a window of the v1 of the fake.
#[derive(Default)]
struct TheControlOfTheFake {
    /// The class of the control, the name of the machine.
    classnn: String,
    /// The text that the control carries.
    text: String,
    /// The name of the variable that the control is bound to.
    name: String,
}

/// The window of the script of the fake.
///
/// The v1 has one window of the script at a time, and the fake has one
/// too: the controls of it are the ones that the script put in it, and
/// the name of each one is the name that the machine gives it.
#[derive(Default)]
struct TheWindow {
    /// Whether the window is open.
    open: bool,
    /// The controls of it: the name of each one and its text.
    controls: Vec<(String, String)>,
}

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Sound for Fake {}
impl Dialogs for Fake {
    /// The box of a message: the fake says what it was asked -- the text,
    /// the title, the options and the time the box waits -- and it presses
    /// the button that the case names.
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.boxes.borrow_mut().push((
            text.to_string(),
            title.to_string(),
            options,
            timeout,
        ));
        Ok(self.the_button.clone())
    }
}
impl Machine for Fake {
    fn os_version(&mut self) -> Result<String, String> {
        Ok("10.0.26100".to_string())
    }
}
impl Network for Fake {
    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        Ok(vec!["172.29.16.1".to_string(), "172.21.16.1".to_string()])
    }
}
impl Clipboard for Fake {
    fn clipboard_read(&mut self) -> Result<String, String> {
        // The cases of the `ClipWait` put nothing on the clipboard, and the
        // one that waits for the data puts something there.
        Ok(self.clipboard.clone())
    }
    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        self.clipboard = text.to_string();
        Ok(self.clipboard.clone())
    }
}
impl Files for Fake {
    fn ini_read(
        &mut self,
        _path: &str,
        _section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the reader of an
        // ini file reads the three ways of it: the value of a key, the whole
        // content of a section, or the names of the sections. The key that is
        // not there is the failure of the reader, and the default of the
        // script is the answer when the script gives one.
        if key.is_empty() {
            return Ok(String::new());
        }
        if default.is_empty() {
            return Err("The requested key, section or file was not found.".into());
        }
        Ok(default.to_string())
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        // The cases that read a file write one that is there.
        let text = std::fs::read_to_string(path).map_err(|reason| format!("{reason}"))?;
        Ok(text.lines().map(|line| line.to_string()).collect())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|reason| format!("{reason}"))
    }

    fn append_file(&mut self, path: &str, bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("append_file {path} {}", String::from_utf8_lossy(bytes)));
        Ok(String::new())
    }

    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        self.calls.borrow_mut().push(format!("delete_file {path}"));
        // The name that is not there is the one that the cases use for the
        // command that fails.
        if path.contains("nothere") {
            return Err("the file is not there".into());
        }
        Ok(String::new())
    }

    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("copy_file {from} {to} {overwrite}"));
        if from.contains("nothere") {
            return Err("the file is not there".into());
        }
        Ok(String::new())
    }

    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("move_file {from} {to} {overwrite}"));
        if from.contains("nothere") {
            return Err("the file is not there".into());
        }
        Ok(String::new())
    }

    fn list_files(
        &mut self,
        _folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.calls
            .borrow_mut()
            .push(format!("list_files {pattern}"));
        self.modes.borrow_mut().push(mode.to_string());
        // The folder whose name says it cannot be read is the one of the
        // cases that ask for an unreadable folder.
        if pattern.contains("unreadable") {
            return Err("the folder cannot be read".into());
        }
        // The mode that asks for the folders gives none: the fake has none,
        // and the name of a file is not a folder.
        if mode.contains('D') {
            return Ok(Vec::new());
        }
        // The pattern with the wildcard is the one of the cases that want
        // many files, and the one with the "bin" is the one whose file cannot
        // be copied. The pattern that is not there matches nothing.
        if pattern.contains("nothere") {
            return Ok(Vec::new());
        }
        if pattern.contains("*") {
            if pattern.contains("bin") {
                return Ok(vec!["C:\\work\\nothere.bin".to_string()]);
            }
            return Ok(vec![
                "C:\\work\\a.txt".to_string(),
                "C:\\work\\b.txt".to_string(),
            ]);
        }
        // The pattern without a wildcard is the name of a file, and the
        // machine gives the file that has that name. The name of the file
        // that is not there matches nothing.
        let name = pattern.rsplit(['\\', '/']).next().unwrap_or(pattern);
        if name == "a.txt" || name == "b.txt" {
            return Ok(vec![format!("C:\\work\\{name}")]);
        }
        Ok(Vec::new())
    }

    fn working_directory(&mut self) -> Result<String, String> {
        Ok("C:\\work".to_string())
    }

    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.calls
            .borrow_mut()
            .push(format!("attributes_of_the_pattern {pattern} {mode}"));
        // The fake has one folder, and it is the one of the working
        // directory. The mode that asks for the folders is the one that
        // carries the "D".
        if pattern.contains("work") && mode.contains('D') {
            return Ok(vec!["D".to_string()]);
        }
        Ok(Vec::new())
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        self.calls
            .borrow_mut()
            .push(format!("the_size_of_a_file {path}"));
        // The files of the fake have five bytes.
        Ok(5)
    }

    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        self.calls
            .borrow_mut()
            .push(format!("file_attributes {path}"));
        // The name that is not there is the one that the cases use for the
        // command that fails.
        if path.contains("nothere") {
            return Err("the file is not there".into());
        }
        // The attributes of the file of the fake: the hidden one has three
        // of them, in the order of the desktop and not in the order of the v1.
        if path.contains("hidden") {
            return Ok(vec!["R".to_string(), "H".to_string(), "A".to_string()]);
        }
        Ok(vec!["A".to_string()])
    }

    fn open_file(&mut self, path: &str, _mode: &str) -> Result<i64, String> {
        self.calls.borrow_mut().push(format!("open_file {path}"));
        // The name that is not there is the one that the cases use for the
        // command that fails. The reason carries the code of the machine,
        // the way the desktop of Windows spells it.
        if path.contains("nothere") {
            return Err("(2) The system cannot find the file specified.".into());
        }
        Ok(1)
    }

    fn file_size(&mut self, _handle: i64) -> Result<i64, String> {
        // The files of the fake have five bytes.
        Ok(5)
    }

    fn read_file_at(
        &mut self,
        _handle: i64,
        pos: i64,
        count: i64,
    ) -> Result<Vec<u8>, String> {
        // The file of the fake is "abcde".
        let content = b"abcde";
        let start = (pos.max(0) as usize).min(content.len());
        let end = (start + count.max(0) as usize).min(content.len());
        Ok(content[start..end].to_vec())
    }

    fn write_file_at(
        &mut self,
        _handle: i64,
        _pos: i64,
        bytes: &[u8],
    ) -> Result<usize, String> {
        self.calls
            .borrow_mut()
            .push(format!("write_file_at {bytes:02x?}"));
        Ok(bytes.len())
    }

    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Ok(())
    }

    fn file_times(&mut self, path: &str) -> Result<(i64, i64, i64), String> {
        self.calls.borrow_mut().push(format!("file_times {path}"));
        if path.contains("nothere") {
            return Err("the file is not there".into());
        }
        // The first of January of 2020, in the UTC.
        Ok((0, 1_577_836_800_000, 0))
    }
}
impl Hotkeys for Fake {
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        // The hotkey of the v1 is registered with the desktop, and the
        // desktop is told the name of it.
        self.calls.borrow_mut().push(format!("register {name}"));
        Ok(format!("the hotkey {name} is registered"))
    }
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        let mut fired = self.fired.borrow_mut();
        if fired.is_empty() {
            return Ok(None);
        }
        Ok(Some(fired.remove(0)))
    }
}
impl Com for Fake {
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        let pointer = match value {
            ahk::desktop::ComValue::Number(n) => (n as i64) as u64,
            ahk::desktop::ComValue::Pointer(p) => p,
            ahk::desktop::ComValue::Text(s) => s.len() as u64,
        };
        Ok(ahk::desktop::ComObject { pointer, kind })
    }
}
impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        // The names that are not there are the ones that the cases use for
        // the two failures of the machine: the library that is not there and
        // the function that is not in it. The call that works answers with
        // seven.
        if call.library.contains("nolibrary") {
            return Err(NativeFailure::no_library("Failed to load DLL."));
        }
        if call.function.contains("nofunction") {
            return Err(NativeFailure::no_function("Call to nonexistent function."));
        }
        // The machine writes into the memory of an address: the bytes that
        // the callee leaves there come back into the variable of the script.
        for argument in call.arguments.iter_mut() {
            if !argument.address {
                continue;
            }
            if argument.kind.is_text() {
                // The text that the callee writes into the buffer of the
                // variable.
                argument.value = NativeValue::Bytes(encode(THE_TEXT, argument.kind));
                continue;
            }
            argument.value = NativeValue::Bytes(encode_number(42.0, argument.kind));
        }
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(7),
        })
    }
}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {
    fn the_origin_of_the_menu(
        &mut self,
        origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        // The fake has one window in front of it, at the place (100, 200),
        // and the client area of it is at the place (108, 200): the border
        // of the window of the fake is eight pixels wide.
        match origin {
            TheOriginOfTheMenu::Screen => Ok((0, 0)),
            TheOriginOfTheMenu::Window => Ok((100, 200)),
            TheOriginOfTheMenu::Client => Ok((108, 200)),
        }
    }
    fn the_window_under_the_pointer(&mut self, _mode: i64) -> Result<(i64, i64), String> {
        // The fake has one window under the pointer, and no control in it.
        Ok((1, 0))
    }
    fn gui_is_open(&mut self) -> bool {
        self.gui.borrow().as_ref().map(|window| window.open).unwrap_or(false)
    }
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        let gui = self.gui.borrow();
        let Some(window) = gui.as_ref() else {
            return Err("there is no window of the script".to_string());
        };
        for (index, (name, _)) in window.controls.iter().enumerate() {
            if name.eq_ignore_ascii_case(classnn) {
                return Ok(index as i64 + 1);
            }
        }
        Err(format!("there is no control named {classnn}"))
    }
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        let gui = self.gui.borrow();
        let Some(window) = gui.as_ref() else {
            return Err("there is no window of the script".to_string());
        };
        window
            .controls
            .get(number.max(1) as usize - 1)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }
    fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
        Ok(1000 + number as i64)
    }
    fn gui_focused(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
    fn gui_control_pos(&mut self, _number: u64) -> Result<(i64, i64, i64, i64), String> {
        Ok((10, 20, 30, 40))
    }
    // -- the windows of the v1 ----------------------------------------------------
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        Ok(self.guis.borrow().keys().cloned().collect())
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        Ok(self
            .guis
            .borrow()
            .get(name)
            .map(|window| window.open)
            .unwrap_or(false))
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        let guis = self.guis.borrow();
        let names: Vec<&String> = guis.keys().collect();
        let place = names
            .iter()
            .position(|other| other.as_str() == name)
            .unwrap_or(0);
        Ok(place as i64 + 1)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        for (index, control) in window.controls.iter().enumerate() {
            if !control.name.is_empty() && control.name.eq_ignore_ascii_case(name) {
                return Ok(index as i64 + 1);
            }
        }
        for (index, control) in window.controls.iter().enumerate() {
            if control.classnn.eq_ignore_ascii_case(name) {
                return Ok(index as i64 + 1);
            }
        }
        Err(format!("there is no control named {name}"))
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        window
            .controls
            .get(number.max(1) as usize - 1)
            .map(|control| control.classnn.clone())
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        window
            .controls
            .get(number.max(1) as usize - 1)
            .map(|control| control.name.clone())
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }
    fn v1_gui_handle(&mut self, _window: &str, number: u64) -> Result<i64, String> {
        Ok(1000 + number as i64)
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        Ok(2000 + window.len() as i64)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = window.controls.get(number.max(1) as usize - 1) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(control.text.clone())
    }
    fn v1_gui_focused(&mut self, _window: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn v1_gui_control_pos(
        &mut self,
        _window: &str,
        _number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        Ok((10, 20, 30, 40))
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        let guis = self.guis.borrow();
        for name in guis.keys() {
            if 2000 + name.len() as i64 == handle {
                return Ok(name.clone());
            }
        }
        Err(format!("there is no window with the handle {handle}"))
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        Ok(window
            .controls
            .iter()
            .filter(|control| !control.name.is_empty())
            .map(|control| (control.name.clone(), control.text.clone()))
            .collect())
    }
    // -- the windows of the machine -------------------------------------------------
    /// The windows of the machine, in the order that they are listed.
    ///
    /// The cases of the window family name a window of another program, and
    /// the fake has the ones that they need.
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        Ok(self.windows.clone())
    }
    /// The text of a window of another program.
    ///
    /// The text of a window of the machine is the text of the controls of
    /// it, and the fake carries it in the window itself.
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        Ok(self
            .windows
            .iter()
            .find(|window| window.id.to_string() == id)
            .map(|window| window.text.clone()))
    }
}
impl WindowsChange for Fake {
    // The machine of the fake has menus: it makes one when the script asks
    // for it, and it shows it as a popup. The user of the fake chooses
    // nothing, so the show answers that no item was chosen.
    fn menu_create(&mut self) -> Result<u64, String> {
        let mut number = self.menus.borrow_mut();
        *number += 1;
        self.calls
            .borrow_mut()
            .push(format!("menu_create {number}"));
        Ok(*number)
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        // The v1: the machine does not destroy a menu that a window uses as
        // its bar, and the answer of the machine is the reason.
        //
        // Measured on the binary of the v1.1.37.02: the `Menu, MyBar,
        // Delete` of the bar of the window of the script leaves the bar
        // alone, the `ErrorLevel` stays at zero, and the script goes on.
        if *self.bar.borrow() == menu {
            return Err("a window of the script is using the menu as its menu bar.".to_string());
        }
        Ok(())
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_set_icon {menu} {item} {icon} {number}"));
        Ok(())
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("the_menu_of_the_tray {menu}"));
        Ok(())
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push("launch_window_spy".to_string());
        Ok(())
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_update {menu} {name} {callback}"));
        Ok(())
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_add {menu} {name} {callback}"));
        Ok(())
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_delete {menu} {name}"));
        Ok(())
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("menu_delete_all {menu}"));
        Ok(())
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_check {menu} {name} {on}"));
        Ok(())
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        self.calls.borrow_mut().push(format!("menu_show {menu}"));
        Ok(self.chosen.borrow().clone())
    }
    fn menu_show_at(&mut self, menu: u64, x: i32, y: i32) -> Result<Option<String>, String> {
        self.calls
            .borrow_mut()
            .push(format!("menu_show_at {menu} {x} {y}"));
        Ok(self.chosen.borrow().clone())
    }
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        self.calls.borrow_mut().push(format!("gui_open {title}"));
        let mut gui = self.gui.borrow_mut();
        let window = gui.get_or_insert_with(TheWindow::default);
        if window.open {
            return Err(
                "this desktop makes one window at a time, and a window of the script is \
                 already there."
                    .to_string(),
            );
        }
        window.open = true;
        Ok(1)
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_add {kind} {text}"));
        let mut gui = self.gui.borrow_mut();
        let window = gui
            .get_or_insert_with(TheWindow::default);
        let number = window.controls.len() as u64 + 1;
        let classnn = format!("{kind}{number}");
        window.controls.push((classnn.clone(), text.to_string()));
        Ok((number, classnn))
    }
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_show".to_string());
        Ok(())
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_hide".to_string());
        Ok(())
    }
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_destroy".to_string());
        if let Some(window) = self.gui.borrow_mut().as_mut() {
            window.open = false;
        }
        Ok(())
    }
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_value {number} {}", setting.unwrap_or("")));
        let gui = self.gui.borrow();
        let Some(window) = gui.as_ref() else {
            return Err("there is no window of the script".to_string());
        };
        let Some((_, text)) = window.controls.get(number.max(1) as usize - 1) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(text.clone())
    }
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_flag {number} {name} {}", setting.is_some()));
        Ok(1)
    }
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_visibility {classnn} {on}"));
        Ok(())
    }
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_focus {number}"));
        Ok(())
    }
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_menu_bar {json}"));
        Ok(())
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_option {name} {on}"));
        Ok(())
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(if name.is_empty() {
                format!("gui_open {title}")
            } else {
                format!("gui_open {name} {title}")
            });
        let mut guis = self.guis.borrow_mut();
        let window = guis.entry(name.to_string()).or_default();
        window.open = true;
        Ok(name.to_string())
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        _style: TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_add {kind} {text}"));
        let mut guis = self.guis.borrow_mut();
        let window = guis.entry(window.to_string()).or_default();
        let number = window.controls.len() as u64 + 1;
        let classnn = format!("{kind}{number}");
        window
            .controls
            .push(TheControlOfTheFake {
                classnn: classnn.clone(),
                text: text.to_string(),
                name: variable.to_string(),
            });
        Ok((number, classnn))
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        self.calls
            .borrow_mut()
            .push(format!("sb_text {window}#{number} p{part} s{style} {text}"));
        Ok(true)
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        self.calls
            .borrow_mut()
            .push(format!("sb_parts {window}#{number} {widths:?}"));
        Ok(100 + number as i64)
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_control_font {window}#{number}"));
        Ok(())
    }
    fn v1_gui_place(
        &mut self,
        _window: &str,
        _number: u64,
        _place: ThePlaceOfTheV1,
    ) -> Result<(), String> {
        Ok(())
    }
    fn v1_gui_window_place(
        &mut self,
        _window: &str,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
        _centered_x: bool,
        _centered_y: bool,
    ) -> Result<(), String> {
        Ok(())
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_value {number} {}", setting.unwrap_or("")));
        let guis = self.guis.borrow();
        let Some(window) = guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = window.controls.get(number.max(1) as usize - 1) else {
            return Err(format!("there is no control with the number {number}"));
        };
        match setting {
            Some(text) => {
                Ok(text.to_string())
            }
            None => Ok(control.text.clone()),
        }
    }
    fn v1_gui_flag(
        &mut self,
        _window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_flag {number} {what} {}", setting.is_some()));
        Ok(1)
    }
    fn v1_gui_visible(&mut self, _window: &str, number: u64, on: bool) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_visibility {number} {on}"));
        Ok(())
    }
    fn v1_gui_focus(&mut self, _window: &str, number: u64) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_focus {number}"));
        Ok(())
    }
    fn v1_gui_show(&mut self, _window: &str, _title: &str) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_show".to_string());
        Ok(())
    }
    fn v1_gui_hide(&mut self, _window: &str) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_hide".to_string());
        Ok(())
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        self.calls.borrow_mut().push("gui_destroy".to_string());
        if let Some(window) = self.guis.borrow_mut().get_mut(window) {
            window.open = false;
        }
        Ok(())
    }
    fn v1_gui_title(&mut self, _window: &str, setting: Option<&str>) -> Result<String, String> {
        Ok(setting.unwrap_or_default().to_string())
    }
    fn v1_gui_option(
        &mut self,
        _window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push(format!(
            "gui_option {name} {on} {}",
            value.unwrap_or_default()
        ));
        Ok(())
    }
    fn v1_gui_style(
        &mut self,
        _window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_style {extended} {style} {on}"));
        Ok(())
    }
    fn v1_gui_owner(
        &mut self,
        _window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_owner {} {parent}", owner.unwrap_or_default()));
        Ok(())
    }
    fn v1_gui_choose(
        &mut self,
        _window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_choose {number} {value} {by_text}"));
        Ok(1)
    }
    fn v1_gui_tab(&mut self, _window: &str, tab: i64) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_tab {tab}"));
        Ok(())
    }
    fn v1_gui_use_window(&mut self, _window: &str) -> Result<(), String> {
        Ok(())
    }
    fn v1_gui_color(&mut self, _window: &str, color: &str) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_color {color}"));
        Ok(())
    }
    fn v1_gui_margin(&mut self, _window: &str, x: i64, y: i64) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_margin {x} {y}"));
        Ok(())
    }
    fn v1_gui_font(
        &mut self,
        _window: &str,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("gui_font {options} {name}"));
        Ok(())
    }
    fn v1_gui_menu_bar(
        &mut self,
        _window: &str,
        _name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.calls.borrow_mut().push(format!("gui_menu_bar {json}"));
        *self.bar.borrow_mut() = menu;
        Ok(())
    }
}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        self.calls.borrow_mut().push(format!("key_is_down {name}"));
        // The fake has the `Shift` down, and every other key up.
        Ok(name.eq_ignore_ascii_case("shift"))
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        // The fake has the pointer at a place of its own.
        Ok((120, 340))
    }
}

impl Processes for Fake {
    /// The environment of the case has one variable, and it is the one that
    /// the cases of the warning do use.
    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        if name == "AHK_TEST_ENV" {
            return Ok(Some("the value of the environment".to_string()));
        }
        Ok(None)
    }

    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        // The name that is not there is the one that the cases use for the
        // command that fails, and the program that runs answers with seven.
        if command.contains("nothere") {
            return Err("this fake has no processes".into());
        }
        Ok((7, String::new(), String::new()))
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        // The machine refuses the name of a variable of the environment that
        // carries the equal sign, and it refuses it with a panic when the
        // name is given to it as it is.
        if name.contains('=') {
            return Err(
                "the name of a variable of the environment may not carry the equal sign".into(),
            );
        }
        Ok(value.to_string())
    }

    fn launch(&mut self, command: &str, _working_dir: &str) -> Result<u32, String> {
        // The `Run` of the v1 starts the program and goes on, and the pid of
        // the process is what the fake answers with.
        if command.contains("nothere") {
            return Err("this fake has no processes".into());
        }
        Ok(4242)
    }

    fn run_and_wait(
        &mut self,
        command: &str,
        _working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        if command.contains("nothere") {
            return Err("this fake has no processes".into());
        }
        Ok((4242, 7, String::new(), String::new()))
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    /// The read of a pixel is the all-ones sentinel of a read the machine
    /// refused (`CLR_INVALID`), the way the isolated desktop of `ahk-mcp`
    /// answers `GetPixel`; the `Slow` mode copies the screen and the fake
    /// has no screen.
    fn the_pixel_read(&mut self, _x: i64, _y: i64) -> Result<ahk::desktop::PixelRead, String> {
        Ok(ahk::desktop::PixelRead::Sentinel)
    }

    fn the_pixel_of_a_capture(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        Ok(vec![ahk::desktop::Monitor {
            name: "\\\\.\\DISPLAY1".into(),
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
            scale: 96,
        }])
    }
}

/// Run a script of the v1 and answer with the report.
fn run(script: &str) -> Report {
    run_with_the_clipboard(script, "")
}

/// Run a script of the v1 with the windows of the machine, and answer with
/// the report.
///
/// The windows are the ones of another program: the fake has no window of
/// the script, and the cases of the window family name a window of the
/// machine.
fn run_with_windows(script: &str, windows: Vec<ahk::desktop::WindowInfo>) -> Report {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows,
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// A window of the machine, for the cases of the window family.
fn a_window_of_the_machine(id: i64, title: &str, text: &str) -> ahk::desktop::WindowInfo {
    ahk::desktop::WindowInfo {
        id,
        title: title.to_string(),
        class: "AClass".to_string(),
        active: false,
        exe: "notepad.exe".to_string(),
        pid: 9001,
        text: text.to_string(),
    }
}

/// Run a script of the v1 with something on the clipboard, and answer with
/// the report.
fn run_with_the_clipboard(script: &str, clipboard: &str) -> Report {
    // The settings of the script live in a static: the case holds the turn
    // while it runs, so that no other case writes them under its feet.
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: clipboard.to_string(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements)
}

/// Run a script of the v1 with the button that the fake presses, and answer
/// with the report and with the boxes the script asked for.
///
/// The cases of the `MsgBox` need to know what the box was asked -- the text,
/// the title, the options and the time it waits for the person -- and which
/// button the person pressed.
fn run_with_the_button(script: &str, button: &str) -> (Report, Vec<TheBoxOfTheFake>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: button.to_string(),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let boxes = desktop.boxes.into_inner();
    (report, boxes)
}

/// Run a script of the v1 and answer with the report and with what the
/// machine was asked.
///
/// The cases that want to know what the machine was asked -- the ones of the
/// patterns of the files -- need the questions of the fake.
fn run_and_the_calls(script: &str) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let calls = desktop.calls.into_inner();
    (report, calls)
}

/// Run a script of the v1 and answer with the report and with the mode that
/// the machine was asked for.
///
/// The cases of the loop of the files need to know the mode of the machine:
/// the mode of the v1 is a number, and the tree gives it to the machine as
/// the letters of the v2.
fn run_and_the_modes(script: &str) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let modes = desktop.modes.into_inner();
    (report, modes)
}

/// The number that the answer of the command holds.
///
/// The cases of the arithmetic of the date write the answer between brackets,
/// so that the empty one is seen.
fn the_number_of_the_answer(report: &Report) -> i64 {
    report
        .output
        .first()
        .expect("the answer of the command")
        .trim_matches(|letter| letter == '[' || letter == ']')
        .parse()
        .expect("a number")
}

/// Run a script of the v1 and answer with the report and with what the
/// machine was asked, and fire the hotkeys that are given.
///
/// The cases of the hotkey of the v1 need the fake to say which hotkey was
/// pressed: the body of the hotkey runs when the key comes.
fn run_and_the_calls_with_the_fired(script: &str, fired: &[&str]) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(fired.iter().map(|name| name.to_string()).collect()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let calls = desktop.calls.into_inner();
    (report, calls)
}

/// The refusal of the load of a script of the v1.
///
/// Measured on the binary of v1.1.37.02: the value of a
/// parameter of a command of the v1 is checked when the script loads, and
/// the script does not run at all.
fn the_refusal_of_the_load(script: &str) -> String {
    let error =
        ahk::parse_with(script, dialect::v1()).expect_err("the script of the v1 is refused");
    error.message
}

/// The command of the v1 writes the text that it was given.
///
/// Measured on the binary of v1.1.37.02: `FileAppend,
/// hello, *` writes `hello`.
#[test]
fn the_command_of_the_v1_writes_the_text_that_it_was_given() {
    let report = run("FileAppend, hello, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["hello".to_string()]);
}

/// The quotes of the text of a command are part of the text.
///
/// Measured on the binary of v1.1.37.02: `FileAppend,
/// "hello", *` writes `"hello"`.
#[test]
fn the_quotes_of_the_text_of_a_command_are_part_of_the_text() {
    let report = run("FileAppend, \"hello\", *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["\"hello\"".to_string()]);
}

/// The escape of the text of a command is translated.
///
/// Measured on the binary of v1.1.37.02: `FileAppend, "A`nB", *`
/// writes the quotes of the text and a linefeed between the `A` and the
/// `B`: the backtick and the `n` are a linefeed.
#[test]
fn the_escape_of_the_text_of_a_command_is_translated() {
    let report = run("FileAppend, \"A`nB\", *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["\"A\nB\"".to_string()]);
}

/// The `Hotkey` of the v1 takes the name of a label, and the label may
/// be written after the command.
///
/// Measured on the binary of v1.1.37.02: the name is resolved when the
/// hotkey fires, and the contents of the label run then.
#[test]
fn the_hotkey_of_the_v1_runs_the_label_that_comes_after_the_command() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "Hotkey, ^!a, MyLabel\nx := 0\nMyLabel:\nx := 1\nreturn",
        &["^!a"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `UseErrorLevel` of the `Hotkey` command of the v1 is an option of
/// the command and not one of the hotkey, and its codes are the literal
/// texts "0", "5", and so on, which the `SetFormat` does not touch.
///
/// Measured on the binary of v1.1.37.02: `Hotkey, #!F11, SomeLabel,
/// UseErrorLevel` registers the hotkey and leaves `ErrorLevel` at "0",
/// and `Hotkey, #!F10, Off, UseErrorLevel` leaves "5"; under `SetFormat,
/// Integer, H` they are still "0" and "5" and not "0x0" and "0x5".
#[test]
fn the_hotkey_of_the_v1_with_use_error_level_is_registered_and_answers_a_text() {
    let (report, calls) = run_and_the_calls(
        "SetFormat, Integer, H\nHotkey, #!F11, SomeLabel, UseErrorLevel\nSetFormat, Integer, D\nx := ErrorLevel\nExitApp\nSomeLabel:\nreturn",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.iter().any(|call| call == "register #!F11"),
        "{calls:?}"
    );
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run(
        "SetFormat, Integer, H\nHotkey, #!F10, Off, UseErrorLevel\nSetFormat, Integer, D\nx := ErrorLevel",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
}

/// The `while` of the v1 has no limit of turns.
///
/// Measured on the binary of v1.1.37.02: the v1 has no limit of turns,
/// and the `while` of five thousand turns is a script of the v1.
#[test]
fn the_while_of_the_v1_runs_as_many_turns_as_the_script_asks_for() {
    let report = run("count := 0\nwhile count < 5000\n{\ncount := count + 1\n}\nFileAppend, %count%, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5000".to_string()]);
}

/// The `for` of the v1 walks the keys of an array, and it has no limit
/// of turns.
///
/// Measured on the binary of v1.1.37.02: the v1 has no limit of turns,
/// and an array of a thousand names is a script of the v1.
#[test]
fn the_for_of_the_v1_walks_every_key_of_the_array() {
    let report = run(
        "a := []\nLoop 5000\n{\n a.Push(1)\n}\ncount := 0\nfor i in a\n{\n count := count + 1\n}\nFileAppend, %count%, *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5000".to_string()]);
}

/// The `A_IsCritical` of the v1 says whether the thread is critical.
///
/// Measured on the binary of v1.1.37.02: the number is sixteen when the
/// thread is critical and zero when it is not.
#[test]
fn the_is_critical_of_the_v1_says_whether_the_thread_is_critical() {
    let report = run("a := A_IsCritical\nCritical, on\nb := A_IsCritical\nCritical, off\nc := A_IsCritical\nFileAppend, %a% %b% %c%, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0 16 0".to_string()]);
}

/// The `Critical` of the v1 survives the return of a function.
///
/// Measured on the binary of v1.1.37.02: the critical state belongs to
/// the thread, and the thread is the one that runs the function.
#[test]
fn the_critical_of_the_v1_survives_the_return_of_a_function() {
    let report = run(
        "f() {\nCritical, on\nreturn A_IsCritical\n}\na := A_IsCritical\nb := f()\nc := A_IsCritical\nFileAppend, %a% %b% %c%, *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0 16 16".to_string()]);
}

/// The timer of the v1 waits for the thread that is critical.
///
/// Measured on the binary of v1.1.37.02: the thread that is critical is
/// not interrupted, and the timer runs when it is not critical any more.
#[test]
fn the_timer_of_the_v1_waits_for_the_thread_that_is_critical() {
    let report = run(
        "ticks := 0\nSetTimer, tick, 50\nCritical, on\nSleep, 300\nduring := ticks\nCritical, off\nSleep, 300\nafter := ticks\nFileAppend, %during% %after%, *\n\ntick:\nticks := ticks + 1\nreturn",
    );
    assert!(report.ok, "{:?}", report.error);
    let answer = report.output[0].split(' ').collect::<Vec<_>>();
    assert_eq!(answer[0], "0", "{:?}", report.output);
    assert_ne!(answer[1], "0", "{:?}", report.output);
}

/// The equal sign of the v1 assigns.
///
/// Measured on the binary of v1.1.37.02: `x = 5` leaves `x`
/// at 5.
#[test]
fn the_equal_sign_of_the_v1_assigns() {
    let report = run("x = 5");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
}

/// The substitution of a parameter is the variable of the script.
///
/// Measured on the binary of v1.1.37.02: `FileAppend, %x%,
/// *` writes the value of `x`.
#[test]
fn the_substitution_of_a_parameter_is_the_variable_of_the_script() {
    let report = run("x := 5\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The second parameter of `StringLen` is the name of a variable.
///
/// Measured on the binary of v1.1.37.02: `StringLen, n,
/// hello` is five when `hello` is a variable of the script, and zero when
/// it is not.
#[test]
fn the_second_parameter_of_the_string_length_is_the_name_of_a_variable() {
    let report = run("hello := \"world\"\nStringLen, n, hello");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("5".into())));

    let report = run("StringLen, n, hello");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("0".into())));
}

/// The name of a command that the dialect does not have is a line that
/// holds no action.
///
/// Measured on the binary of v1.1.37.02: the line is
/// refused at the load, and it names the line.
#[test]
fn the_name_of_a_command_that_the_dialect_does_not_have_is_refused_at_the_load() {
    let error =
        ahk::parse_with("NoSuchCommand, 1", dialect::v1()).expect_err("the line holds no action");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: NoSuchCommand, 1"
    );
}

/// The `OnExit` of the v1 names a label, and the label that is not there
/// is refused at the load.
///
/// Measured on the binary of v1.1.37.02: the `OnExit, NoSuchLabel` is
/// refused with "Target label does not exist." when the script loads, and
/// the `OnExit, MyFunc` of a script that has the function `MyFunc` and not
/// the label is refused the same way: the `OnExit` names a label and not a
/// function.
#[test]
fn the_on_exit_of_the_v1_names_a_label() {
    assert_eq!(
        the_refusal_of_the_load("OnExit, NoSuchLabel"),
        "Target label does not exist."
    );
    assert_eq!(
        the_refusal_of_the_load("MyFunc() {\n}\nOnExit, MyFunc"),
        "Target label does not exist."
    );
    // The label that is there is accepted.
    assert!(ahk::parse_with("MyLabel:\nOnExit, MyLabel", dialect::v1()).is_ok());
}

/// The `OnExit` of the v1 is also a function, and the function wants the
/// callback and the mode.
///
/// Measured on the binary of v1.1.37.02: the `OnExit()` without a
/// parameter is refused when the script loads, with "Too few parameters
/// passed to function. / Specifically: OnExit()", and the `OnExit({}, 1, 2)`
/// is refused with "Too many parameters passed to function. / Specifically:
/// OnExit({}, 1, 2)".
#[test]
fn the_on_exit_of_the_v1_is_also_a_function() {
    assert_eq!(
        the_refusal_of_the_load("OnExit()"),
        "Too few parameters passed to function.\n     Specifically: OnExit()"
    );
    assert_eq!(
        the_refusal_of_the_load("OnExit({}, 1, 2)"),
        "Too many parameters passed to function.\n     Specifically: OnExit({}, 1, 2)"
    );
}

/// The callback of the `OnExit` of the v1 is a text with the name of a
/// function of the script, or an object.
///
/// Measured on the binary of v1.1.37.02: the `OnExit("Bye")` of a script
/// that has the label `Bye` is refused with "Parameter #1 invalid.", and so
/// are the `OnExit("text")` and the `OnExit(5)`. The name of a function is
/// accepted, and so is an object.
#[test]
fn the_on_exit_of_the_v1_wants_the_callback() {
    let report = run("OnExit(\"text\")");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."));

    let report = run("OnExit(5)");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."));

    // The name of a function of the script is the callback.
    let report = run("OnExit(\"Handler\")\nHandler(Reason, Code) {\n}");
    assert!(report.ok, "{:?}", report.error);

    // An object is the callback.
    let report = run("OnExit({})");
    assert!(report.ok, "{:?}", report.error);
}

/// The second parameter of the `OnExit` of the v1 is the mode: the 1 adds
/// the callback, the 0 takes it away, and the -1 adds it once.
///
/// Measured on the binary of v1.1.37.02: the `OnExit({}, 5)` is refused
/// with "Parameter #2 invalid.". A mode that is not a number is the 0, and
/// a mode that has a point is cut to a whole number: the `OnExit({}, 1.5)`
/// is accepted.
#[test]
fn the_mode_of_the_on_exit_of_the_v1_is_the_mode_of_the_v2() {
    let report = run("OnExit({}, 5)");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Parameter #2 invalid."));

    for script in ["OnExit({}, 1)", "OnExit({}, 0)", "OnExit({}, -1)"] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
    }

    // A mode that is not a number is the 0, and a mode with a point is cut
    // to a whole number.
    for script in ["OnExit({}, \"x\")", "OnExit({}, 1.5)"] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
    }
}

/// The answer of the `OnExit` of the v1 is the empty text.
///
/// Measured on the binary of v1.1.37.02: the `OnExit({})` answers the
/// empty text.
#[test]
fn the_answer_of_the_on_exit_of_the_v1_is_the_empty_text() {
    let report = run("x := OnExit({})");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

/// The `OnError` of the v1 wants the same callback as the `OnExit`, and it
/// refuses the same way.
///
/// Measured on the binary of v1.1.37.02: the `OnError("NoSuchHandler")` is
/// refused with "Parameter #1 invalid.", and so is the `OnError("text")`.
/// The name of a function of the script is accepted, and so is an object.
#[test]
fn the_on_error_of_the_v1_wants_the_callback() {
    for script in ["OnError(\"NoSuchHandler\")", "OnError(\"text\")"] {
        let report = run(script);
        assert!(!report.ok, "{script}");
        assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."));
    }

    let report = run("OnError(\"Handler\")\nHandler(Err) {\n}");
    assert!(report.ok, "{:?}", report.error);

    let report = run("OnError({})");
    assert!(report.ok, "{:?}", report.error);

    // The mode of the `OnError` is the mode of the `OnExit`.
    let report = run("OnError({}, 5)");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Parameter #2 invalid."));
}

/// The `OnClipboardChange` of the v1 wants the same callback as the
/// `OnExit`, and it refuses the same way.
///
/// Measured on the binary of v1.1.37.02: the
/// `OnClipboardChange("NoSuchHandler")` is refused with "Parameter #1
/// invalid.", and so is the `OnClipboardChange("text")`. An object is
/// accepted.
#[test]
fn the_on_clipboard_change_of_the_v1_wants_the_callback() {
    for script in [
        "OnClipboardChange(\"NoSuchHandler\")",
        "OnClipboardChange(\"text\")",
    ] {
        let report = run(script);
        assert!(!report.ok, "{script}");
        assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."));
    }

    let report = run("OnClipboardChange({})");
    assert!(report.ok, "{:?}", report.error);
}

/// The `OnClipboardChange` of the v1 calls its function with 1 when the
/// script writes the clipboard, and the removal (mode 0) stops the calls.
///
/// The tree has no watcher of another program's clipboard: the change it
/// sees is the write of the script itself, the same one the v2
/// `OnClipboardChange` sees.
#[test]
fn the_on_clipboard_change_of_the_v1_is_called_on_the_write_of_the_clipboard() {
    let report = run(
        "calls := 0\n\
         OnClipboardChange(\"Handler\")\n\
         Clipboard := \"hi\"\n\
         OnClipboardChange(\"Handler\", 0)\n\
         Clipboard := \"bye\"\n\
         Handler(type) {\n\
         global calls\n\
         calls := calls * 10 + type\n\
         }",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("calls"), Some(&Value::Text("1".into())));
}

/// `StringSplit` of the v1 fills the pseudo-array `<name>0` (the count) and
/// `<name>1..N` (the parts), and leaves `<name>` itself alone.
///
/// Measured on the binary of v1.1.37.02: `a-b-c` split at `-` is the count
/// 3 and the parts `a`, `b`, `c`; the delimiters that are blank make every
/// character a part; `a--b-` keeps the empty parts; the OmitChars are cut
/// from both ends of every part; an empty text has the count 0.
#[test]
fn the_string_split_of_the_v1_fills_the_pseudo_array() {
    let report = run(
        "a := \"a-b-c\"\n\
         StringSplit, p, a, -\n\
         b := \"a--b-\"\n\
         StringSplit, q, b, -\n\
         c := \"a b\"\n\
         StringSplit, r, c\n\
         d := \"a-b-c\"\n\
         StringSplit, s, d, -, b\n\
         e := \"\"\n\
         StringSplit, t, e, -\n\
         keep := \"old\"\n\
         StringSplit, keep, a, -\n",
    );
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| report.variables.get(name).map(|value| value.to_text());
    assert_eq!(value("p0").as_deref(), Some("3"));
    assert_eq!(value("p1").as_deref(), Some("a"));
    assert_eq!(value("p2").as_deref(), Some("b"));
    assert_eq!(value("p3").as_deref(), Some("c"));
    assert_eq!(value("q0").as_deref(), Some("4"));
    assert_eq!(value("q1").as_deref(), Some("a"));
    assert_eq!(value("q2").as_deref(), Some(""));
    assert_eq!(value("q3").as_deref(), Some("b"));
    assert_eq!(value("q4").as_deref(), Some(""));
    assert_eq!(value("r0").as_deref(), Some("3"));
    assert_eq!(value("r1").as_deref(), Some("a"));
    assert_eq!(value("r2").as_deref(), Some(" "));
    assert_eq!(value("r3").as_deref(), Some("b"));
    assert_eq!(value("s0").as_deref(), Some("3"));
    assert_eq!(value("s1").as_deref(), Some("a"));
    assert_eq!(value("s2").as_deref(), Some(""));
    assert_eq!(value("s3").as_deref(), Some("c"));
    assert_eq!(value("t0").as_deref(), Some("0"));
    assert_eq!(value("keep").as_deref(), Some("old"));
}

/// `StringMid` of the v1: the start counts from one (a start less than one
/// is the first character), the L mode takes the length characters that end
/// at the start, and a length that is left out takes the text to the end.
///
/// Measured on the binary of v1.1.37.02 on `abcdef`: `2, 3` is `bcd`;
/// `2, 3, L` is `ab`; `2` is `bcdef`; `0, 3` is `abc`; `2, 0` is empty;
/// `3, 99` is `cdef`; `4, , L` is `abcd`; `7, 2, L` is `f`; `2, -1` is
/// empty; `7, 2` is empty.
#[test]
fn the_string_mid_of_the_v1_takes_the_part_the_way_the_binary_does() {
    let report = run(
        "s := \"abcdef\"\n\
         StringMid, o1, s, 2, 3\n\
         StringMid, o2, s, 2, 3, L\n\
         StringMid, o3, s, 2\n\
         StringMid, o4, s, 0, 3\n\
         StringMid, o5, s, 2, 0\n\
         StringMid, o6, s, 3, 99\n\
         StringMid, o7, s, 4, , L\n\
         StringMid, o8, s, 7, 2, L\n\
         StringMid, o9, s, 2, -1\n\
         StringMid, o10, s, 7, 2\n",
    );
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| report.variables.get(name).map(|value| value.to_text());
    assert_eq!(value("o1").as_deref(), Some("bcd"));
    assert_eq!(value("o2").as_deref(), Some("ab"));
    assert_eq!(value("o3").as_deref(), Some("bcdef"));
    assert_eq!(value("o4").as_deref(), Some("abc"));
    assert_eq!(value("o5").as_deref(), Some(""));
    assert_eq!(value("o6").as_deref(), Some("cdef"));
    assert_eq!(value("o7").as_deref(), Some("abcd"));
    assert_eq!(value("o8").as_deref(), Some("f"));
    assert_eq!(value("o9").as_deref(), Some(""));
    assert_eq!(value("o10").as_deref(), Some(""));
}

/// `StringUpper` and `StringLower` of the v1 with the letter T: the title
/// case, the same for the two of them.
///
/// Measured on the binary of v1.1.37.02: `hello world` in the title case
/// is `Hello World`; a third parameter that is not the "T" is ignored
/// (`HELLO WORLD`); a word begins after a whitespace, and a "-" or an
/// apostrophe does not begin one (`Hello World-foo's Bar_baz`); a digit
/// before the first letter does not take it away (`A1b 2C 3D`); the case
/// is the ASCII one (`école Über`).
#[test]
fn the_string_upper_and_lower_of_the_v1_with_the_t_are_the_title_case() {
    let report = run(
        "s := \"hello world\"\n\
         StringUpper, o1, s, T\n\
         StringLower, o2, s, T\n\
         StringUpper, o3, s, x\n\
         s4 := \"hello WORLD-foo's bar_baz\"\n\
         StringUpper, o4, s4, T\n\
         s5 := \"a1b 2c 3d\"\n\
         StringUpper, o5, s5, T\n\
         s6 := \"école ÜBER\"\n\
         StringUpper, o6, s6, T\n\
         s7 := \"a.b.c\"\n\
         StringUpper, o7, s7, T\n",
    );
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| report.variables.get(name).map(|value| value.to_text());
    assert_eq!(value("o1").as_deref(), Some("Hello World"));
    assert_eq!(value("o2").as_deref(), Some("Hello World"));
    assert_eq!(value("o3").as_deref(), Some("HELLO WORLD"));
    assert_eq!(value("o4").as_deref(), Some("Hello World-foo's Bar_baz"));
    assert_eq!(value("o5").as_deref(), Some("A1b 2C 3D"));
    assert_eq!(value("o6").as_deref(), Some("École Über"));
    assert_eq!(value("o7").as_deref(), Some("A.b.c"));
}

/// The `FileOpen` of the v1 does not fail when the file cannot be opened:
/// it answers zero.
///
/// Measured on the binary of v1.1.37.02: the `FileOpen("new.txt", "q")` of
/// a mode that is not one of them answers zero, and so does the
/// `FileOpen("missing.txt", "r")` of a file that is not there. The answer
/// of a file that is opened is the file.
#[test]
fn the_file_open_of_the_v1_answers_zero_when_the_file_is_not_there() {
    let report = run("x := FileOpen(\"notes.txt\", \"w\")");
    assert!(report.ok, "{:?}", report.error);
    assert!(matches!(report.variables.get("x"), Some(Value::Object(_))));

    // The mode that is not one of them.
    let report = run("x := FileOpen(\"notes.txt\", \"q\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The file that is not there.
    let report = run("x := FileOpen(\"nothere.txt\", \"r\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The mode of the `FileOpen` of the v1 is the access mode and the flags of
/// the v1, and the encoding of it is the number of the code page.
///
/// Measured on the binary of v1.1.37.02: the `FileOpen("new.txt", "w-r")`
/// of a mode with the flag of the sharing opens the file, and the
/// `FileOpen("new.txt", "w?")` of a flag that is not one of them answers
/// zero. The `FileOpen("new.txt", "w", 65001)` of the code page of the
/// UTF-8 opens the file.
#[test]
fn the_mode_and_the_encoding_of_the_file_open_of_the_v1() {
    for script in [
        "x := FileOpen(\"notes.txt\", \"w-r\")",
        "x := FileOpen(\"notes.txt\", \"w`n\")",
        "x := FileOpen(\"notes.txt\", \"r\", 65001)",
        "x := FileOpen(\"notes.txt\", \"r\", 1200)",
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert!(
            matches!(report.variables.get("x"), Some(Value::Object(_))),
            "{script}: {:?}",
            report.variables.get("x")
        );
    }

    // The flag that is not one of them.
    let report = run("x := FileOpen(\"notes.txt\", \"w?\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The `SetTimer` of the v1 without a parameter names no timer, and the
/// v1 refuses it.
///
/// Measured on the binary of v1.1.37.02: the `SetTimer` without a
/// parameter is refused with "Parameter #1 must not be blank in this
/// case.". The tree read the parameter without looking, and the script
/// died with a panic.
#[test]
fn the_set_timer_of_the_v1_without_a_parameter_is_refused() {
    let report = run("SetTimer");
    assert!(!report.ok, "{:?}", report.error);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 must not be blank in this case.")
    );
}

/// The `Hotstring` of the v1 wants the definition of a hotstring, and the
/// options of one only when the call has one parameter.
///
/// Measured on the binary of v1.1.37.02: the `Hotstring("a")` of a text
/// that is not the definition of a hotstring answers the empty text, and
/// the `Hotstring("a", "b")` is refused with "Parameter #1 invalid.". The
/// `Hotstring(":x")` of a name that begins with a colon is refused the
/// same way: the name that begins with a colon is always the definition
/// of a hotstring.
#[test]
fn the_hotstring_of_the_v1_wants_the_definition_of_a_hotstring() {
    // The options of the hotstring: one parameter and no colon.
    let report = run("x := Hotstring(\"a\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    for script in [
        "x := Hotstring(\"a\", \"b\")",
        "x := Hotstring(\"a\", \"b\", \"c\")",
        "x := Hotstring(\":x\")",
        "x := Hotstring(\":x\", \"y\")",
    ] {
        let report = run(script);
        assert!(!report.ok, "{script}");
        assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."), "{script}");
    }
}

/// The division by zero of the v1 is a blank result.
///
/// Measured on the binary of v1.1.37.02: `1/0` is blank,
/// and it is not a failure.
#[test]
fn the_division_by_zero_of_the_v1_is_a_blank_result() {
    let report = run("x := 1/0");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

/// The sum of a text and a number is a concatenation.
///
/// Measured on the binary of v1.1.37.02: `"5" + 1` is
/// `51`, and the sum of two numbers is a number.
#[test]
fn the_sum_of_a_text_and_a_number_is_a_concatenation() {
    let report = run("x := \"5\" + 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("51".into())));

    let report = run("x := 5 + 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("6".into())));
}

/// A variable of the v1 that has no value is blank.
///
/// Measured on the binary of v1.1.37.02: the variable is
/// blank, and it is not a failure.
#[test]
fn a_variable_of_the_v1_that_has_no_value_is_blank() {
    let report = run("x := nosuchvariable");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

/// The substitution of a parameter is the variable of the script, and the
/// environment is what is left.
///
/// Measured on the binary of v1.1.37.02: the variable of
/// the script comes first, and the directive `#NoEnv` turns the lookup of
/// the environment off.
#[test]
fn the_substitution_of_a_parameter_is_the_variable_of_the_script_and_then_the_environment() {
    let report = run("x := 5\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);

    // The environment is what is left when the script has no variable of
    // that name.
    let report = run("FileAppend, %AHK_A_VARIABLE_THAT_IS_NOT_THERE%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec![String::new()]);

    // The directive turns the lookup of the environment off, and the
    // variable of the script is still there.
    let report = run("#NoEnv\nx := 5\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The count of the loop of the v1 comes after a comma.
///
/// Measured on the binary of v1.1.37.02: `Loop, 3` is a
/// loop of three turns.
#[test]
fn the_count_of_the_loop_of_the_v1_comes_after_a_comma() {
    let report = run("Loop, 3\n    FileAppend, [turn], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec![
            "[turn]".to_string(),
            "[turn]".to_string(),
            "[turn]".to_string()
        ]
    );
}

/// The body of a construct of the v1 is one statement.
///
/// Measured on the binary of v1.1.37.02: the `if` takes the
/// statement that comes after it, and not a block.
#[test]
fn the_body_of_a_construct_of_the_v1_is_one_statement() {
    let report = run("if (1)\n    FileAppend, yes, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["yes".to_string()]);

    let report = run("if (0)\n    FileAppend, no, *\nelse\n    FileAppend, else, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["else".to_string()]);
}

/// The built-in variables of the v1 answer with the value that the binary
/// answers.
///
/// Measured on the binary of v1.1.37.02: `A_AutoTrim` is
/// `On`, `A_FormatFloat` is `0.6`, `A_DefaultGui` is `1` and `A_IsUnicode`
/// is `1`.
#[test]
fn the_built_in_variables_of_the_v1_answer_with_the_value_that_the_binary_answers() {
    let report = run("x := A_AutoTrim");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));

    let report = run("x := A_FormatFloat");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0.6".into())));

    let report = run("x := A_FormatInteger");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("D".into())));

    let report = run("x := A_DefaultGui");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("x := A_IsUnicode");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The two variables of the v1 that are about the machine are answered by
/// the machine.
///
/// Measured on the binary of v1.1.37.02: the `A_OSType` is
/// `WIN32_NT`, and the `A_IPAddress1` is the address of the first adapter
/// of the machine. The tree asks the machine for both of them, and it
/// answers with what the machine says.
#[test]
fn the_variables_of_the_v1_that_are_about_the_machine_are_answered_by_the_machine() {
    // The type of the operating system: the machine of the tree is one of
    // Windows, and the name of it is the one the v1 gives.
    let report = run("x := A_OSType");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("WIN32_NT".into()))
    );

    // The address of the first adapter of the machine: the text of it is
    // the address, and it is not empty.
    let report = run("x := A_IPAddress1");
    assert!(report.ok, "{:?}", report.error);
    let address = report.variables.get("x").cloned().unwrap_or(Value::Text("".into()));
    match address {
        Value::Text(text) => {
            assert!(!text.is_empty(), "the address of the machine is empty");
            assert!(
                text.split('.').count() == 4,
                "the address of the machine is not one: {text}"
            );
        }
        other => panic!("the address of the machine is not a text: {other:?}"),
    }
}

/// The write of a built-in variable of the v1 is refused at the load.
///
/// Measured on the binary of v1.1.37.02: the write of
/// `A_AhkPath` is refused with "Not allowed as an output variable.", and the
/// refusal is at the load: the script does not run. The reason is the same
/// for every operator.
#[test]
fn the_write_of_a_built_in_variable_of_the_v1_is_refused_at_the_load() {
    for script in [
        "A_AhkPath := 5",
        "A_AhkPath += 5",
        "A_AhkPath -= 5",
        "A_AhkPath *= 5",
        "A_AhkPath /= 5",
    ] {
        let error = ahk::parse_with(script, dialect::v1()).expect_err("the write is refused");
        assert_eq!(
            error.message,
            "Not allowed as an output variable.\n     Specifically: A_AhkPath"
        );
    }
}

/// The refusal names the variable as the script spelled it.
///
/// Measured on the binary of v1.1.37.02: the write of
/// `a_ahkpath` is refused with the name that the script wrote.
#[test]
fn the_refusal_of_the_v1_names_the_variable_as_the_script_spelled_it() {
    let error = ahk::parse_with("a_ahkpath := 5", dialect::v1()).expect_err("the write is refused");
    assert_eq!(
        error.message,
        "Not allowed as an output variable.\n     Specifically: a_ahkpath"
    );
}

/// Every built-in variable of the v1 is read-only.
///
/// Measured on the binary of v1.1.37.02: the names that the v2
/// lets a script write are refused as well -- the `A_Index` and the
/// `A_ListLines` -- and so are the names that the v1 has and the v2 does not
/// -- the `A_AutoTrim` -- and the ones that the v1 spells without the prefix
/// -- the `ComSpec`.
#[test]
fn every_built_in_variable_of_the_v1_is_read_only() {
    for name in [
        "A_Index",
        "A_ListLines",
        "A_WorkingDir",
        "A_ScriptName",
        "A_EventInfo",
        "A_LastError",
        "A_IconTip",
        "A_RegView",
        "A_CoordModePixel",
        "A_AutoTrim",
        "A_Gui",
        "A_OSType",
        "A_IsUnicode",
        "A_FormatInteger",
        "A_ThisLabel",
        "A_IPAddress1",
        "ComSpec",
        "ProgramFiles",
    ] {
        let script = format!("{name} := 5");
        let error = ahk::parse_with(&script, dialect::v1()).expect_err("the write is refused");
        assert_eq!(
            error.message,
            format!("Not allowed as an output variable.\n     Specifically: {name}")
        );
    }
}

/// The clipboard, the last error of the run and the arguments of the script
/// are the built-in variables that the v1 lets a script write.
///
/// Measured on the binary of v1.1.37.02: the write of the
/// `ErrorLevel` and the write of the `A_Args` are kept.
#[test]
fn the_names_that_the_v1_lets_a_script_write_are_kept() {
    let report = run("A_Args := \"written\"\nx := A_Args");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("written".into()))
    );

    let report = run("ErrorLevel := 5\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
}

/// The concat on a built-in variable of the v1 is accepted, and the built-in
/// keeps the value that it had.
///
/// Measured on the binary of v1.1.37.02: the write
/// `A_AutoTrim .= "y"` is not a failure, and the `A_AutoTrim` is still `On`.
#[test]
fn the_concat_on_a_built_in_variable_of_the_v1_is_accepted() {
    let report = run("A_AutoTrim .= \"y\"\nx := A_AutoTrim");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));
}

/// The concat on a setting of the v1 is accepted, and the setting keeps the
/// value that it had.
///
/// Measured on the binary of v1.1.37.02: the write
/// `A_TitleMatchMode .= "y"` is not a failure, and the setting is the mode
/// that it was.
#[test]
fn the_concat_on_a_setting_of_the_v1_is_accepted() {
    let report = run("x := A_TitleMatchMode\nA_TitleMatchMode .= \"y\"\ny := A_TitleMatchMode");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), report.variables.get("y"));
}

/// The increment of a built-in variable of the v1 is refused at the load.
///
/// Measured on the binary of v1.1.37.02: the increment of the
/// `A_AhkPath` is refused with the reason of the write.
#[test]
fn the_increment_of_a_built_in_variable_of_the_v1_is_refused_at_the_load() {
    for script in ["A_AhkPath++", "A_AhkPath--", "A_Index++"] {
        let error = ahk::parse_with(script, dialect::v1()).expect_err("the increment is refused");
        assert_eq!(
            error.message,
            format!(
                "Not allowed as an output variable.\n     Specifically: {}",
                script.trim_end_matches(['+', '-'])
            )
        );
    }
}

/// The space does not separate the operator of the increment from the name.
///
/// Measured on the binary of v1.1.37.02: the `x ++` is the
/// increment of the `x`, and the `x --` is the decrement of it. The v2 is the
/// other way round: the space tells the operator of the increment apart from
/// the call.
#[test]
fn the_space_does_not_separate_the_increment_of_the_v1() {
    let report = run("x := 5\nx ++");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("6".into())));

    let report = run("x := 5\nx --");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("4".into())));
}

/// The rest of the line after the increment is evaluated, and its value is
/// thrown away.
///
/// Measured on the binary of v1.1.37.02: the `x ++ 5` is the
/// increment of the `x`, and the `5` is the list of the v1.
#[test]
fn the_rest_of_the_line_after_the_increment_of_the_v1_is_thrown_away() {
    let report = run("x := 5\nx ++ 5");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("6".into())));

    let report = run("x := 5\nx -- 5");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("4".into())));
}

/// The increment of a built-in variable of the v1 is only refused when the
/// line is the increment alone.
///
/// Measured on the binary of v1.1.37.02: the `A_AhkPath++ 5`
/// is accepted, and the increment of a built-in variable answers the empty
/// text and changes nothing.
#[test]
fn the_increment_of_a_built_in_variable_of_the_v1_is_refused_only_alone() {
    let report = run("A_AhkPath++ 5");
    assert!(report.ok);

    let report = run("y := A_AutoTrim++\nx := A_AutoTrim");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));
}

/// The `SetBatchLines` of the v1 turns the number of the lines that the script
/// runs at once.
///
/// Measured on the binary of v1.1.37.02: the number is "10ms"
/// when the script begins, and the command turns it into the number that was
/// written -- the "007" is seven, and the hex is a whole number as well.
#[test]
fn the_set_batch_lines_of_the_v1_turns_the_number_of_the_lines() {
    let report = run("x := A_NumBatchLines");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("10ms".into())));

    let report = run("SetBatchLines, 20\nx := A_NumBatchLines");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("20".into())));

    let report = run("SetBatchLines, 007\nx := A_NumBatchLines");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("7".into())));

    let report = run("SetBatchLines, 0x10\nx := A_NumBatchLines");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("16".into())));
}

/// The zero of the batch lines of the v1 is the default, and it is ten.
///
/// Measured on the binary of v1.1.37.02: the `SetBatchLines, 0`
/// leaves the number at ten.
#[test]
fn the_zero_of_the_batch_lines_of_the_v1_is_ten() {
    let report = run("SetBatchLines, 0\nx := A_NumBatchLines");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("10".into())));
}

/// The value of the batch lines of the v1 that is not a whole number is
/// refused.
///
/// Measured on the binary of v1.1.37.02: the refusal is
/// "Parameter #1 invalid." and the value that failed is in the message. The
/// refusal is at the load: the script does not run.
#[test]
fn the_value_of_the_batch_lines_that_is_not_a_number_is_refused() {
    for value in ["off", "abc", "1+1", "20.5"] {
        assert_eq!(
            the_refusal_of_the_load(&format!("SetBatchLines, {value}")),
            format!("Parameter #1 invalid.\n     Specifically: {value}")
        );
    }
}

/// The command of the v1 that takes one parameter takes the text that is left
/// of the line with it.
///
/// Measured on the binary of v1.1.37.02: the `AutoTrim, On,
/// extra` is the "On, extra", and it is refused because it is not "On". The
/// refusal is at the load.
#[test]
fn the_extra_text_of_the_line_goes_into_the_parameter_of_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("AutoTrim, On, extra"),
        "Parameter #1 invalid.\n     Specifically: On, extra"
    );
}

/// The directive of the v1 that the runtime already is is accepted, and the
/// one that asks for a thing the runtime does not have is refused with the
/// reason.
///
/// Measured on the binary of v1.1.37.02: the `#Persistent`
/// is the case that the runner already is.
///
/// Measured on the binary of v1.1.37.02: the `#MaxMem` is
/// accepted at the load with any argument -- the bare `#MaxMem` and the
/// `#MaxMem zzz` too -- and the runtime does not keep a limit of memory
/// per variable.
#[test]
fn the_directive_of_the_v1_is_answered_with_the_reason_of_the_thing_it_asks_for() {
    let report = run("#Persistent\nFileAppend, ok, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ok".to_string()]);

    let report = run("#MaxMem\nFileAppend, ok, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok".to_string()]);

    let report = run("#MaxMem zzz\nFileAppend, ok, *");
    assert!(report.ok, "{:?}", report.error);
}

/// The `IsSet` of the v1 asks for the name of the variable and not for its
/// value.
///
/// Measured on the binary of v1.1.37.02: `IsSet(y)` asks
/// whether the variable `y` has a value, and not whether the value of `y`
/// is the name of a variable, and a built-in variable has a value.
#[test]
fn the_is_set_of_the_v1_asks_for_the_name_of_the_variable() {
    let report = run("x := 5\nn := IsSet(x)");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("1".into())));

    let report = run("n := IsSet(NoSuchVariable)");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("0".into())));

    let report = run("n := IsSet(A_AutoTrim)");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("1".into())));

    // The name of the variable and not its value.
    let report = run("y := \"nosuchname\"\nn := IsSet(y)");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("1".into())));
}

/// The `IsFunc` of the v1 asks for the value, and answers 1 for a function
/// of the script, 2 for a built-in and 0 for anything else.
///
/// Measured on the binary of v1.1.37.02.
#[test]
fn the_is_func_of_the_v1_answers_with_the_kind_of_the_name() {
    let report = run("f() {\n    return 1\n}\nn := IsFunc(\"f\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("1".into())));

    let report = run("n := IsFunc(\"StrLen\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("2".into())));

    // A built-in of the v1 that the v2 does not have is a built-in too.
    let report = run("n := IsFunc(\"IsSet\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("2".into())));

    let report = run("x := 5\nn := IsFunc(\"x\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("0".into())));
}

/// The object of the v1 has no class.
///
/// Measured on the binary of v1.1.37.02: the `__Class` of the
/// object of the v1 is empty, and the literal `{}` is the same object.
#[test]
fn the_object_of_the_v1_has_no_class() {
    let report = run("o := Object()\nx := o.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    let report = run("o := {}\nx := o.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // A property that is written on it is a property of it.
    let report = run("o := Object()\no.x := 5\ny := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));
}

/// The `Func` of the v1 hands the function of the script over as a value.
///
/// Measured on the binary of v1.1.37.02: the value carries
/// the name of the function and the number of its parameters, and the call
/// of it is the call of the function.
#[test]
fn the_func_of_the_v1_hands_the_function_over_as_a_value() {
    let report = run(
        "f(a, b) {\n    return a + b\n}\nfn := Func(\"f\")\nn := fn.Name\nlo := fn.MinParams\nhi := fn.MaxParams",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("f".into())));
    assert_eq!(report.variables.get("lo"), Some(&Value::Text("2".into())));
    assert_eq!(report.variables.get("hi"), Some(&Value::Text("2".into())));

    let report = run("f(a) {\n    return a * 2\n}\nfn := Func(\"f\")\nr := fn.Call(3)");
    assert!(report.ok);
    assert_eq!(report.variables.get("r"), Some(&Value::Text("6".into())));
}

/// The `FileReadLine` of the v1 reads the n-th line of a file.
///
/// Measured on the binary of v1.1.37.02: the command wants
/// three parameters, and the answer is the line itself.
#[test]
fn the_file_read_line_of_the_v1_reads_the_line_of_the_file() {
    let path = std::env::temp_dir().join("ahk-v1-file-read-line.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let file = path.to_string_lossy();

    let read = |request: &str| -> Report {
        run(&format!(
            "FileReadLine, text, {file}, {request}\nel := ErrorLevel\nx := text"
        ))
    };

    let report = read("1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("one".into())));
    assert_eq!(report.variables.get("el"), Some(&Value::Text("0".into())));

    let report = read("2");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("two".into())));
    assert_eq!(report.variables.get("el"), Some(&Value::Text("0".into())));

    // A line that the file does not have, or a number less than one, is
    // empty and is the failure of the command: the ErrorLevel is one.
    for request in ["9", "0", "-1", "abc", "2abc"] {
        let report = read(request);
        assert!(report.ok, "{request}: {:?}", report.error);
        assert_eq!(
            report.variables.get("x"),
            Some(&Value::Text("".into())),
            "{request}"
        );
        assert_eq!(
            report.variables.get("el"),
            Some(&Value::Text("1".into())),
            "{request}"
        );
    }

    // The line number is the number of the v1: the hex is a number.
    let report = read("0x2");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("two".into())));
    assert_eq!(report.variables.get("el"), Some(&Value::Text("0".into())));
}

/// The right side of the legacy assignment of the v1 is a text.
///
/// Measured on the binary of v1.1.37.02: `x = 5 + 3` leaves
/// `x` at "5 + 3", `x = "abc"` leaves it at `"abc"` with the quotes that
/// were written, and `x = (5+3)` leaves it at "(5+3)".
#[test]
fn the_right_side_of_the_legacy_assignment_of_the_v1_is_a_text() {
    let report = run("x = 5 + 3");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("5 + 3".into()))
    );

    let report = run("x = \"abc\"");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("\"abc\"".into()))
    );

    let report = run("x = (5+3)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("(5+3)".into()))
    );
}

/// The text of the legacy assignment of the v1 is a whole number when it is
/// one in base ten.
///
/// Measured on the binary of v1.1.37.02: `x = 5` leaves `x`
/// at the number 5, and `x = 5.5` leaves it at the text "5.5", and `x =
/// 0x10` leaves it at the text "0x10".
#[test]
fn the_text_of_the_legacy_assignment_of_the_v1_is_a_whole_number() {
    let report = run("x = 5");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    let report = run("x = 5.5");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5.5".into())));

    let report = run("x = 0x10");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0x10".into())));
}

/// The text of the legacy assignment of the v1 is trimmed, and the `AutoTrim`
/// trims the text that comes from a substitution.
///
/// Measured on the binary of v1.1.37.02: `x =    hello`
/// leaves `x` at "hello", and `x = %z%` leaves `x` at the value of `z`
/// without the spaces that come before it and the spaces that come after it
/// when the `AutoTrim` is On.
#[test]
fn the_text_of_the_legacy_assignment_of_the_v1_is_trimmed() {
    let report = run("x =    hello");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("hello".into()))
    );

    let report = run("z := \"  pad  \"\nx = %z%");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("pad".into())));

    // The `AutoTrim` off leaves the spaces of the value that comes from the
    // substitution.
    let report = run("AutoTrim, Off\nz := \"  pad  \"\nx = %z%");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("  pad  ".into()))
    );
}

/// The `AutoTrim` of the v1 turns the trim of the legacy assignments on and
/// off, and the `A_AutoTrim` says which one is in force.
///
/// Measured on the binary of v1.1.37.02: the `A_AutoTrim` is
/// "On" when the script begins, and it is "Off" after the command.
#[test]
fn the_auto_trim_of_the_v1_turns_the_trim_on_and_off() {
    let report = run("x := A_AutoTrim");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));

    let report = run("AutoTrim, Off\nx := A_AutoTrim");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("Off".into())));

    // The value that the command does not know is refused, and the refusal
    // is at the load.
    assert_eq!(
        the_refusal_of_the_load("AutoTrim, Maybe"),
        "Parameter #1 invalid.\n     Specifically: Maybe"
    );
}

/// The parameters of a command of the v1 are not trimmed by the `AutoTrim`.
///
/// Measured on the binary of v1.1.37.02: the value that comes
/// from a substitution keeps its spaces in the parameter of a command.
#[test]
fn the_parameters_of_a_command_of_the_v1_are_not_trimmed_by_the_auto_trim() {
    let report = run("z := \"  pad  \"\nFileAppend, [%z%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[  pad  ]".to_string()]);
}

/// The text of a command of the v1 keeps the spaces of the script.
///
/// Measured on the binary of v1.1.37.02: `FileAppend, [  pad
/// ], *` writes `[  pad  ]`.
#[test]
fn the_text_of_a_command_of_the_v1_keeps_the_spaces_of_the_script() {
    let report = run("FileAppend, [  pad  ], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[  pad  ]".to_string()]);
}

/// The substitution of a parameter of the v1 finds the built-in variables.
///
/// Measured on the binary of v1.1.37.02: `%A_AutoTrim%` is
/// "On".
#[test]
fn the_substitution_of_a_parameter_of_the_v1_finds_the_built_in_variables() {
    let report = run("FileAppend, %A_AutoTrim%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["On".to_string()]);
}

/// The equal sign of the v1 does not write a member of an object.
///
/// Measured on the binary of v1.1.37.02: the line holds no
/// action, and it is refused at the load.
#[test]
fn the_equal_sign_of_the_v1_does_not_write_a_member_of_an_object() {
    let error = ahk::parse_with("o := Object()\no.a = 5", dialect::v1())
        .expect_err("the line holds no action");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: o.a = 5"
    );
}

/// The arguments that follow the name of `ObjBindMethod` are bound: they
/// come before the arguments of the call.
///
/// Measured on the binary of the v1-H: `ObjBindMethod(o, "m", 1, 2)`
/// followed by `c.Call(3)` calls `m(1, 2, 3)`, which answers `6`. The
/// binary answers `6` for `%c%(3)` as well, and the tree does not carry
/// the call of a value that is a function through the percent signs: it
/// builds a name and asks for a text or a reference there.
#[test]
fn the_arguments_of_obj_bind_method_of_the_v1_are_bound() {
    let report = run(concat!(
        "class C {\n",
        "    m(a, b, c) {\n",
        "        return a + b + c\n",
        "    }\n",
        "}\n",
        "o := new C\n",
        "c := ObjBindMethod(o, \"m\", 1, 2)\n",
        "FileAppend, % c.Call(3), *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6".to_string()]);
}

/// The parenthesis that is not spaced after a value in the v1 is the
/// implicit concatenation of the text of the value with the first argument,
/// and every argument is read.
///
/// Measured on the binary of v1.1.37.02: `StrLen("abc")(5)` is `"35"`,
/// `StrLen("abc")("x", "y")` is `"3x"` with the second argument read,
/// `(5)(1)` is `"51"`, `(StrLen("abc"))(5)` is `"35"`, and the parenthesis
/// with no argument makes the whole expression the operand that is not
/// there -- `"a" StrLen("abc")() "b"` is the empty text, and so is the one
/// whose argument is the operand that is not there.
#[test]
fn the_parenthesis_after_a_value_of_the_v1_is_the_concatenation_with_the_first_argument() {
    let report = run(concat!(
        "a := StrLen(\"abc\")(5)\n",
        "b := StrLen(\"abc\")(\"x\", \"y\")\n",
        "c := (5)(1)\n",
        "d := (StrLen(\"abc\"))(5)\n",
        "x := 0\n",
        "e := StrLen(\"abc\")(5, x := 7)\n",
        "f := \"a\" StrLen(\"abc\")() \"b\"\n",
        "g := \"a\" StrLen(\"abc\")(1 +) \"b\"\n",
        "FileAppend, % a \" \" b \" \" c \" \" d \" \" e \" \" x \" [\" f \"] [\" g \"]\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["35 3x 51 35 35 7 [] []".to_string()]);
}

/// The parenthesis after an index in the v1 is the call of a method whose
/// name is the key -- `x[y](prms)` -- and `x[](prms)` is the call of a
/// method whose name is the empty text. A key that is not the only one, a
/// literal of an array and a literal of an object are refused at the load
/// with `Unsupported method call syntax.`
///
/// Measured on the binary of v1.1.37.02: `x := [1, 2](3)` is refused with
/// the text from the bracket to the end of the expression; the tree names
/// the text to the end of the line.
///
/// Measured on the binary of v1.1.37.02: the `__Call` of the v1 takes the
/// name and then every argument of the call flat -- a `__Call(name, params*)`
/// answers two parameters for `o.Foo(6, 7)` and one for `o[""](6)`, and a
/// `__Call(name, params)` that reads `params[1]` answers the empty text. The
/// test wrote the parameters as an array, which the binary does not do.
#[test]
fn the_parenthesis_after_an_index_of_the_v1_is_the_call_of_the_method_of_the_key() {
    let report = run(concat!(
        "class C {\n",
        "    Int(a, b) {\n",
        "        return \"Int \" a \" \" b\n",
        "    }\n",
        "    __Call(name, params*) {\n",
        "        return \"call \" name \" \" params[1]\n",
        "    }\n",
        "}\n",
        "o := new C\n",
        "k := \"Int\"\n",
        "a := o[k](6, 7)\n",
        "b := o[\"Int\"](6, 7)\n",
        "c := o[\"\"](6)\n",
        "FileAppend, % a \"|\" b \"|\" c, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Int 6 7|Int 6 7|call  6".to_string()]);
    assert_eq!(
        the_refusal_of_the_load("x := [1, 2](3)\n"),
        "Unsupported method call syntax.\n     Specifically: [1, 2](3)"
    );
    assert_eq!(
        the_refusal_of_the_load("o := {}\nx := o[1, 2](3)\n"),
        "Unsupported method call syntax.\n     Specifically: [1, 2](3)"
    );
    assert_eq!(
        the_refusal_of_the_load("x := {a: 1}(2)\n"),
        "Unsupported method call syntax.\n     Specifically: {a: 1}(2)"
    );
}

/// The text that the refusal of a method call whose name is not a key alone
/// names: from the bracket that opens the name to the end of the expression.
///
/// Measured on the binary of v1.1.37.02 through the probe launcher: the text
/// runs past the bracket that closes the name and past the brackets that
/// enclose it, through the items of a list and through the operators that
/// follow it; it ends at the end of the line when no bracket is open, and it
/// ends before a comment. The source of the text is the source of the script:
/// the spaces and the tabs are the ones that were written, a line break and
/// the comment of a line are a space, and a text keeps its quote and carries
/// the escapes made.
#[test]
fn the_refusal_of_a_method_call_of_the_v1_names_the_text_to_the_end_of_the_expression() {
    let cases: &[(&str, &str)] = &[
        // The expression that follows the call.
        ("x := [1, 2](3) + 1\n", "[1, 2](3) + 1"),
        ("x := [1, 2](3) \"`n`\"\n", "[1, 2](3) \"\n\""),
        ("x := [1, 2](3) ? 1 : 2\n", "[1, 2](3) ? 1 : 2"),
        ("x := [1, 2](3)(4)\n", "[1, 2](3)(4)"),
        ("x := [1, 2](3)[4]\n", "[1, 2](3)[4]"),
        ("o := {}\nx := [1, 2](3).y\n", "[1, 2](3).y"),
        ("x := [1, 2](3), y := 2\n", "[1, 2](3), y := 2"),
        // The brackets that enclose the call.
        ("x := ([1, 2](3))\n", "[1, 2](3))"),
        ("x := 1 + ([1, 2](3)) * 2\n", "[1, 2](3)) * 2"),
        ("x := o[[1, 2](3)]\n", "[1, 2](3)]"),
        ("x := {a: [1, 2](3), b: 2}\n", "[1, 2](3), b: 2}"),
        (
            "f(a) {\n    return a\n}\ng(a) {\n    return a\n}\nx := f(g([1, 2](3)))\n",
            "[1, 2](3)))",
        ),
        (
            "g(a, b) {\n    return 1\n}\ng([1, 2](3), \"b\")\n",
            "[1, 2](3), \"b\")",
        ),
        // The end of the expression.
        ("x := [1, 2](3) ; trailing\n", "[1, 2](3)"),
        ("x := [1, 2](3)\ny := 2\n", "[1, 2](3)"),
        ("x := [1, 2](3) + 1   \n", "[1, 2](3) + 1"),
        // The expression that is written in more than one line.
        ("x := ([1, 2](3)\n    + 1)\n", "[1, 2](3) + 1)"),
        ("x := ([1, 2](3) ; c\n    + 1)\n", "[1, 2](3) + 1)"),
        (
            "x := ([1, 2](3)\n; a whole comment line\n    + 1)\n",
            "[1, 2](3) + 1)",
        ),
        // The source of the text.
        ("x := [1,   2](3)   +   1\n", "[1,   2](3)   +   1"),
        ("x := [1, 2](3)\t+\t1\n", "[1, 2](3)\t+\t1"),
        ("x := [1, 2](3) \"a\"  \"b\"\n", "[1, 2](3) \"a\"  \"b\""),
        ("x := [1, 2](3) \"a\"\"b\"\n", "[1, 2](3) \"a\"\"b\""),
        ("x := [1, 2](3) \"a``b\"\n", "[1, 2](3) \"a`b\""),
        ("x := [1, 2](3) \"`t\"\n", "[1, 2](3) \"\t\""),
        ("x := [1, 2](3) + 1.50\n", "[1, 2](3) + 1.50"),
        (
            "a := 1\nb := 2\nx := [1, 2](3) %a%%b%\n",
            "[1, 2](3) %a%%b%",
        ),
        // The three shapes.
        ("o := {}\nx := o[1, 2](3) + 1\n", "[1, 2](3) + 1"),
        ("o := {}\nx := (o[1, 2](3)\n    + 1)\n", "[1, 2](3) + 1)"),
        ("o := {}\nx := o[1, 2](3)\ny := 2\n", "[1, 2](3)"),
        ("x := {a: 1}(2) + 1\n", "{a: 1}(2) + 1"),
        ("x := {a:   1}(2)   +   1\n", "{a:   1}(2)   +   1"),
        ("x := {a: {b: 1}(2), c: 2}\n", "{b: 1}(2), c: 2}"),
        // The statement of a function.
        (
            "f() {\n    return [1, 2](3) + 1\n}\n",
            "[1, 2](3) + 1",
        ),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Unsupported method call syntax.\n     Specifically: {text}"),
            "the script {script:?}"
        );
    }
}

/// The format of the numbers of the v1 is the one of the `SetFormat`.
///
/// Measured on the binary of v1.1.37.02: the whole number is
/// in the base of the format, and the float is rounded to the decimals of it.
#[test]
fn the_format_of_the_numbers_of_the_v1_is_the_one_of_the_set_format() {
    // The whole number in base sixteen, with the prefix.
    let report = run("SetFormat, Integer, H\nx := 255");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0xFF".into())));
    let report = run("SetFormat, Integer, H\nx := 255\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0xFF".to_string()]);

    // The float is rounded to the decimals of the format.
    let report = run("x := 1/3\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0.333333".to_string()]);
    let report = run("SetFormat, Float, 0.2\nx := 1/3\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0.33".to_string()]);

    // The float that is written keeps the text that was written.
    let report = run("x := 1.5\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.5".to_string()]);
}

/// The format of a number is kept by the variable when the number goes
/// into it.
///
/// Measured on the binary of v1.1.37.02: the write of the variable turns
/// the number into its text with the `SetFormat` of that moment, and a
/// later `SetFormat` does not touch the text. The arithmetic, the legacy
/// assignment, the increment, the output of a command and the argument
/// of a function keep the text of their moment; the property of an
/// object formats the number on the read.
#[test]
fn the_text_of_a_number_is_kept_by_the_variable_when_the_number_goes_into_it() {
    let report = run(concat!(
        "p := 2 + 3\n",
        "i := 1 / 3\n",
        "SetFormat, Float, 0.2\n",
        "g := 3.14159 + 0\n",
        "SetFormat, Float, 0.4\n",
        "h := 3.14159 + 0\n",
        "SetFormat, Float, 0.6\n",
        "SetFormat, Integer, H\n",
        "a := 255 + 0\n",
        "b := 2 + 3\n",
        "c := 1\n",
        "c += 1\n",
        "d := 1\n",
        "d++\n",
        "e := \"0x10\"\n",
        "e += 1\n",
        "Legacy = 255\n",
        "hello := \"world\"\n",
        "StringLen, n, hello\n",
        "o := {}\n",
        "o.p := 255 + 0\n",
        "r := fn(2 + 3)\n",
        "FileAppend, % p . \" \" . i . \" \" . g . \" \" . h . \" \" . a . \" \" . b . \" \" . c . \" \" . d . \" \" . e . \" \" . Legacy . \" \" . n . \" \" . r . \" \" . o.p, *\n",
        "fn(n) {\n",
        "    SetFormat, Integer, D\n",
        "    return n\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["5 0.333333 3.14 3.1416 0xFF 0x5 0x2 0x2 0x11 0xFF 0x5 0x5 255".to_string()]
    );
}

/// The `ErrorLevel` that a command writes as a number follows the
/// `SetFormat` of the moment of the write, and the flag of a command is
/// the literal text that the format does not touch.
///
/// Measured on the binary of v1.1.37.02: the `StringReplace` with
/// `UseErrorLevel` under "H" leaves "0x3" after the format goes back to
/// "D", and the failure of the `FileRead` and of the `FileDelete` leaves
/// "1" and not "0x1".
#[test]
fn the_error_level_that_is_a_number_follows_the_set_format_and_the_flag_does_not() {
    let missing = std::env::temp_dir().join(format!(
        "ahk-v1-no-such-file-el-test-{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&missing);
    let script = format!(
        "SetFormat, Integer, H\n\
         s := \"banana\"\n\
         StringReplace, out, s, a, X, All UseErrorLevel\n\
         SetFormat, Integer, D\n\
         n := ErrorLevel\n\
         SetFormat, Integer, H\n\
         FileRead, q, {p}\n\
         SetFormat, Integer, D\n\
         f := ErrorLevel\n\
         FileAppend, % n . \" \" . f, *\n",
        p = missing.display()
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0x3 1".to_string()]);
}

/// The plain built-in variables of the v1 keep the text they answer and do
/// not follow the `SetFormat`; the numbers that are numbers do follow it.
///
/// Measured on the binary of v1.1.37.02 under `SetFormat, Integer, H`:
/// `A_PtrSize` is "8", `A_IsUnicode` "1", `A_KeyDelay` "10",
/// `A_TitleMatchMode` "1", `A_IsCritical` "0" until `Critical` makes it
/// "0x10", `A_IconHidden` "0", `A_HotkeyInterval` empty,
/// `A_TimeSincePriorHotkey` "-1", the initial `ErrorLevel` "0"; the
/// `A_EventInfo` is "0x0".
#[test]
fn the_plain_built_in_variables_of_the_v1_do_not_follow_the_set_format() {
    let report = run(concat!(
        "SetFormat, Integer, H\n",
        "p := A_PtrSize\n",
        "u := A_IsUnicode\n",
        "kd := A_KeyDelay\n",
        "tm := A_TitleMatchMode\n",
        "c0 := A_IsCritical\n",
        "sus := A_IsSuspended\n",
        "hid := A_IconHidden\n",
        "hki := A_HotkeyInterval\n",
        "tsp := A_TimeSincePriorHotkey\n",
        "err := ErrorLevel\n",
        "ev := A_EventInfo\n",
        "Critical, On\n",
        "c1 := A_IsCritical\n",
        "SetFormat, Integer, D\n",
        "FileAppend, % p . \"|\" . u . \"|\" . kd . \"|\" . tm . \"|\" . c0 . \"|\" . sus . \"|\" . hid . \"|\" . hki . \"|\" . tsp . \"|\" . err . \"|\" . ev . \"|\" . c1, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    let expected = format!(
        "{}|1|10|1|0|0|0||-1|0|0x0|0x10",
        core::mem::size_of::<usize>()
    );
    assert_eq!(report.output, vec![expected]);
}

/// The text of a number in the argument of a built-in follows the
/// `SetFormat` of the moment of the call.
///
/// Measured on the binary of v1.1.37.02: under `SetFormat, Integer, H`,
/// `StrLen(255 + 0)` counts the "0xFF" (four) and `SubStr(255 + 0, 1, 2)`
/// is "0x"; under `SetFormat, Float, 0.2`, `StrLen(1 / 3)` is four ("0.33")
/// and `InStr(1 / 3, "33")` is three; under the default 0.6,
/// `StrLen(1 / 3)` is eight.
#[test]
fn the_text_of_the_argument_of_a_built_in_follows_the_set_format() {
    let report = run(concat!(
        "SetFormat, Integer, H\n",
        "a := StrLen(255 + 0)\n",
        "b := SubStr(255 + 0, 1, 2)\n",
        "SetFormat, Float, 0.2\n",
        "c := StrLen(1 / 3)\n",
        "d := SubStr(1 / 3, 1, 4)\n",
        "e := InStr(1 / 3, \"33\")\n",
        "SetFormat, Float, 0.6\n",
        "SetFormat, Integer, D\n",
        "g := StrLen(1 / 3)\n",
        "h := SubStr(1 / 3, 1, 5)\n",
        "FileAppend, % a . \"|\" . b . \"|\" . c . \"|\" . d . \"|\" . e . \"|\" . g . \"|\" . h, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["0x4|0x|0x4|0.33|0x3|8|0.333".to_string()]
    );
}

/// The percent sign and the space in front of the parameter of a command
/// force an expression even where the command reads a variable there, and
/// the command reads the text of the value and not a variable of that name.
///
/// Measured on the binary of v1.1.37.02: with `s := "abc"` and `t := "s"`,
/// `StringLen, n1, % s` is 3 and `StringLen, n2, % t` is 1 (the "s" is not
/// dereferenced again); under `SetFormat, Integer, H`, `StringLen, n3,
/// % 255 + 0` counts the "0xFF" ("0x4") and `StringLeft, l3, % 255 + 0, 3`
/// is "0xF".
#[test]
fn the_percent_and_the_space_of_a_variable_parameter_is_an_expression() {
    let report = run(concat!(
        "s := \"abc\"\n",
        "t := \"s\"\n",
        "SetFormat, Integer, H\n",
        "StringLen, n3, % 255 + 0\n",
        "StringLeft, l3, % 255 + 0, 3\n",
        "SetFormat, Integer, D\n",
        "StringLen, n1, % s\n",
        "StringLen, n2, % t\n",
        "StringLen, n4, % \"xyz\"\n",
        "StringLeft, l1, s, 2\n",
        "StringLeft, l2, % s, 2\n",
        "name := \"s\"\n",
        "StringLen, np, %name%\n",
        "StringUpper, up, %name%\n",
        "abc := \"hello\"\n",
        "prefix := \"dyn\"\n",
        "i := 1\n",
        "StringLen, %prefix%%i%, abc\n",
        "FileAppend, % n1 . \"|\" . n2 . \"|\" . n3 . \"|\" . n4 . \"|\" . l1 . \"|\" . l2 . \"|\" . l3 . \"|\" . np . \"|\" . up . \"|\" . dyn1, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["3|1|0x4|3|ab|ab|0xF|3|ABC|5".to_string()]
    );
}

/// The timestamp of `FormatTime` of the v1 reads the digits at the start of
/// the text and ignores what follows, and an invalid field leaves that part
/// empty instead of failing.
///
/// Measured on the binary of v1.1.37.02: `0x10` is `00:00:00` with no date
/// (empty with "yyyy-MM-dd"); `2020010100000` and `20200101000000abc` are
/// `2020-01-01 00:00:00`, `2020010100005` is `2020-01-01 00:00:05`,
/// `20200101005` is `2020-01-01 00:05:00`; `20201301000000` is
/// `00:00:00` and `20200101999999` is `2020-01-01 `.
#[test]
fn the_timestamp_of_the_format_time_of_the_v1_reads_the_digits_at_the_start() {
    let report = run(concat!(
        "FormatTime, a, 0x10, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, b, 2020010100000, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, c, 20200101000000abc, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, d, 2020010100005, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, e, 20200101005, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, f, 20201301000000, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, g, 20200101999999, yyyy-MM-dd HH:mm:ss\n",
        "FormatTime, h, 0x10, yyyy-MM-dd\n",
        "FileAppend, % \"a=[\" . a . \"] b=[\" . b . \"] c=[\" . c . \"] d=[\" . d . \"] e=[\" . e . \"] f=[\" . f . \"] g=[\" . g . \"] h=[\" . h . \"]\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a=[00:00:00] b=[2020-01-01 00:00:00] c=[2020-01-01 00:00:00] d=[2020-01-01 00:00:05] e=[2020-01-01 00:05:00] f=[00:00:00] g=[2020-01-01 ] h=[]".to_string()]
    );
}

/// The formats of the v1 say which one is in force.
///
/// Measured on the binary of v1.1.37.02: the `A_FormatFloat`
/// is "0.6" and the `A_FormatInteger` is "D" when the script begins.
#[test]
fn the_formats_of_the_v1_say_which_one_is_in_force() {
    let report = run("x := A_FormatFloat\ny := A_FormatInteger");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0.6".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("D".into())));

    let report = run(
        "SetFormat, Float, 0.2\nSetFormat, Integer, H\nx := A_FormatFloat\ny := A_FormatInteger",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0.2".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("H".into())));
}

/// The format that the `SetFormat` does not know is refused.
///
/// Measured on the binary of v1.1.37.02: the value is refused
/// with "Parameter #2 invalid." and the value in the `Extra`. The refusal is
/// at the load.
#[test]
fn the_format_that_the_set_format_does_not_know_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("SetFormat, Integer, X"),
        "Parameter #2 invalid.\n     Specifically: X"
    );
}

/// The parameter of a command of the v1 is a text, and a number may be
/// followed by a name there.
///
/// Measured on the binary of v1.1.37.02: `FileAppend, 2px, *`
/// writes `2px`.
#[test]
fn the_parameter_of_a_command_of_the_v1_may_be_a_number_and_a_name() {
    let report = run("FileAppend, 2px, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["2px".to_string()]);
}

/// The value of a variable of the v1 is a number when it can be one.
///
/// Measured on the binary of v1.1.37.02: `x + 1` is 6 when
/// `x` holds the text "5", and "0x10" is 16, and " 5 " is 5.
#[test]
fn the_value_of_a_variable_of_the_v1_is_a_number_when_it_can_be_one() {
    let report = run("x := \"5\"\ny := x + 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"0x10\"\ny := x + 0");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("16".into())));

    let report = run("x := \" 5 \"\ny := x + 0");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));

    // A text that is not a number is not a number at all: "1e3" is not one.
    let report = run("x := \"1e3\"\ny := x + 0");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// A value that is not a number makes the operation of the v1 blank.
///
/// Measured on the binary of v1.1.37.02: `x - 1` is blank
/// when `x` holds the text "abc", and it is not a failure.
#[test]
fn a_value_that_is_not_a_number_makes_the_operation_of_the_v1_blank() {
    let report = run("x := \"abc\"\ny := x - 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("x := \"abc\"\ny := x * 2");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// The sum of a number and of a text that is written is blank in the v1.
///
/// Measured on the binary of v1.1.37.02: `5 + "1"` is blank,
/// and the sum of two texts that are written is a concatenation.
#[test]
fn the_sum_of_a_number_and_of_a_text_that_is_written_is_blank_in_the_v1() {
    let report = run("x := 5 + \"1\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    let report = run("x := \"5\" + \"1\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("51".into())));
}

/// The comparison of the v1 is a number when both sides are numbers, and a
/// text otherwise.
///
/// Measured on the binary of v1.1.37.02: "abc" > 1 is true,
/// and "abc" < 1 is false.
#[test]
fn the_comparison_of_the_v1_is_a_text_when_a_side_is_not_a_number() {
    let report = run("x := \"abc\" > 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("x := \"abc\" < 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The text that is written is a string: "10" < "3" is true.
    let report = run("x := \"10\" < 3");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The value of a variable is a number: 10 < 3 is false.
    let report = run("z := \"10\"\nx := z < 3");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The sense of the case of the v1 is Off when the script begins, and the
/// command turns it into On or into Locale.
///
/// Measured on the binary of v1.1.37.02: `A_StringCaseSense`
/// is "Off" when the script begins, and it is "On", "Off" or "Locale"
/// after the command. The numbers one and zero are the two first.
#[test]
fn the_sense_of_the_case_of_the_v1_is_off_when_the_script_begins() {
    let report = run("x := A_StringCaseSense");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("Off".into())));

    let report = run("StringCaseSense, On\nx := A_StringCaseSense");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));

    let report = run("StringCaseSense, Locale\nx := A_StringCaseSense");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("Locale".into()))
    );

    let report = run("StringCaseSense, 1\nx := A_StringCaseSense");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("On".into())));

    let report = run("StringCaseSense, 0\nx := A_StringCaseSense");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("Off".into())));
}

/// The value that the `StringCaseSense` does not know is refused.
///
/// Measured on the binary of v1.1.37.02: the refusal is
/// "Parameter #1 invalid." and the value is in the `Extra`. The refusal is
/// at the load.
#[test]
fn the_value_that_the_string_case_sense_does_not_know_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("StringCaseSense, Maybe"),
        "Parameter #1 invalid.\n     Specifically: Maybe"
    );
}

/// The comparison of two texts follows the sense of the case.
///
/// Measured on the binary of v1.1.37.02: "ABC" < "abc" is
/// false when the sense is Off, and it is true when the sense is On.
#[test]
fn the_comparison_of_two_texts_follows_the_sense_of_the_case() {
    let report = run("x := (\"ABC\" < \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("StringCaseSense, On\nx := (\"ABC\" < \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("StringCaseSense, On\nx := (\"ABC\" > \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The equal sign of the v1 is always without regard to the case, and the
/// two equals are always with it.
///
/// Measured on the binary of v1.1.37.02: "ABC" = "abc" is true
/// with the sense Off and with the sense On, and "ABC" == "abc" is false
/// with the two of them.
#[test]
fn the_equal_sign_of_the_v1_is_always_without_regard_to_the_case() {
    for sense in ["Off", "On", "Locale"] {
        let report = run(&format!(
            "StringCaseSense, {sense}\nx := (\"ABC\" = \"abc\")"
        ));
        assert!(report.ok);
        assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

        let report = run(&format!(
            "StringCaseSense, {sense}\nx := (\"ABC\" == \"abc\")"
        ));
        assert!(report.ok);
        assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
    }
}

/// The not equal sign of the v1 follows the sense of the case.
///
/// Measured on the binary of v1.1.37.02: "ABC" != "abc" is
/// false when the sense is Off, and it is true when the sense is On.
#[test]
fn the_not_equal_sign_of_the_v1_follows_the_sense_of_the_case() {
    let report = run("x := (\"ABC\" != \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("StringCaseSense, On\nx := (\"ABC\" != \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The sense of the locale folds the letters of the Unicode, and the sense
/// that is Off folds only the letters of the English.
///
/// Measured on the binary of v1.1.37.02: "ä" = "Ä" is false
/// when the sense is Off, and it is true when the sense is On or when it is
/// the sense of the locale.
#[test]
fn the_sense_of_the_locale_folds_the_letters_of_the_unicode() {
    let report = run("x := (\"ä\" = \"Ä\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("StringCaseSense, On\nx := (\"ä\" = \"Ä\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("StringCaseSense, Locale\nx := (\"ä\" = \"Ä\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `Transform` of the v1 answers the math of the v1.
///
/// Measured on the binary of v1.1.37.02: the answer goes
/// into the variable of the caller, and it is the number that the
/// sub-command asks for: the `Mod` of 7 and 3 is 1, and the `Sqrt` of 9 is
/// "3.000000".
#[test]
fn the_transform_of_the_v1_answers_the_math_of_the_v1() {
    let report = run("Transform, out, Mod, 7, 3");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("1".into())));

    let report = run("Transform, out, Sqrt, 9");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("3.000000".into())));

    let report = run("Transform, out, Ceil, 1.2");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("2".into())));

    let report = run("Transform, out, Pow, 2, 10");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("1024".into())));

    // The bits of the v1: the `BitNot` is of thirty-two bits and the rest
    // is of sixty-four.
    let report = run("Transform, out, BitNot, 0");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("4294967295".into())));

    let report = run("Transform, out, BitShiftLeft, 1, 40");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("1099511627776".into()))
    );
}

/// The `Asc` of the `Transform` of the v1 sees the text as it is, and the
/// numbers see it without the quotes.
///
/// Measured on the binary of v1.1.37.02: `Asc, "a"` is 34,
/// and `Ceil, "1.2"` is 2.
#[test]
fn the_asc_of_the_transform_of_the_v1_sees_the_text_as_it_is() {
    let report = run("Transform, out, Asc, \"a\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("34".into())));

    let report = run("Transform, out, Ceil, \"1.2\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("2".into())));
}

/// The absolute value of the `Transform` of the v1 is the text of the
/// number, and the sign of the minus is not a part of it.
///
/// Measured on the binary of v1.1.37.02: `Abs, "-5.50"` is
/// "5.50", and `Abs, "  -5 "` is "5 ".
#[test]
fn the_absolute_value_of_the_transform_of_the_v1_is_the_text_of_the_number() {
    let report = run("Transform, out, Abs, \"-5.50\"");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("5.50".into()))
    );

    let report = run("Transform, out, Abs, \"  -5 \"");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("5 ".into())));
}

/// The sub-command that the `Transform` of the v1 does not know is refused.
///
/// Measured on the binary of v1.1.37.02: the refusal is
/// "Parameter #2 invalid." and the sub-command is in the `Extra`. The refusal
/// is at the load.
#[test]
fn the_sub_command_that_the_transform_of_the_v1_does_not_know_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("Transform, out, Hex, 255"),
        "Parameter #2 invalid.\n     Specifically: Hex"
    );
}

/// The `HTML` of the `Transform` of the v1 converts ASCII special characters,
/// Latin-1 and named Unicode entities, and numbered entities according to the
/// flags.
///
/// Measured on the binary of v1.1.37.02 on 2026-11-28: flags default to 1
/// (named entities), 0 converts only ASCII specials (`"`, `&`, `\n`, `<`, `>`),
/// 2 uses numbered entities (`&#NNN;`) for all characters `>= 0x80`, and 3 (or
/// `0x3`) combines named entities with numbered fallback.
#[test]
fn the_html_of_the_transform_of_the_v1_converts_entities_and_flags() {
    let script = concat!(
        "s := \"a<b&c>d\"\"e`nf\" . Chr(0xA0) . Chr(0xE9) . Chr(0x20AC) . Chr(0x201A) . Chr(0x4E2D) . Chr(0x80)\n",
        "Transform, r_def, HTML, %s%\n",
        "Transform, r0, HTML, %s%, 0\n",
        "Transform, r1, HTML, %s%, 1\n",
        "Transform, r2, HTML, %s%, 2\n",
        "Transform, r3, HTML, %s%, 3\n",
        "Transform, rhex, HTML, %s%, 0x3\n",
        "Transform, r_empty, HTML,\n",
    );
    let report = run(script);
    assert!(report.ok, "unexpected failure: {:?}", report.error);
    assert_eq!(
        report.variables.get("r_def"),
        Some(&Value::Text(
            "a&lt;b&amp;c&gt;d&quot;e<br>\nf&nbsp;&eacute;&euro;&sbquo;\u{4E2D}\u{0080}".into()
        ))
    );
    assert_eq!(
        report.variables.get("r1"),
        report.variables.get("r_def")
    );
    assert_eq!(
        report.variables.get("r0"),
        Some(&Value::Text(
            "a&lt;b&amp;c&gt;d&quot;e<br>\nf\u{00A0}\u{00E9}\u{20AC}\u{201A}\u{4E2D}\u{0080}".into()
        ))
    );
    assert_eq!(
        report.variables.get("r2"),
        Some(&Value::Text(
            "a&lt;b&amp;c&gt;d&quot;e<br>\nf&#160;&#233;&#8364;&#8218;&#20013;&#128;".into()
        ))
    );
    assert_eq!(
        report.variables.get("r3"),
        Some(&Value::Text(
            "a&lt;b&amp;c&gt;d&quot;e<br>\nf&nbsp;&eacute;&euro;&sbquo;&#20013;&#128;".into()
        ))
    );
    assert_eq!(report.variables.get("rhex"), report.variables.get("r3"));
    assert_eq!(
        report.variables.get("r_empty"),
        Some(&Value::Text("".into()))
    );
}

/// The `O)` mode of `RegExMatch` in v1 populates `m.Mark` from `(*MARK:NAME)`
/// and `(*:NAME)`, matching AutoHotkey v1.1.37.02 (measured 2026-11-28).
#[test]
fn the_v1_regex_match_object_carries_mark() {
    let report = run(concat!(
        "RegExMatch(\"foo\", \"O)(*MARK:M1)foo\", m1)\n",
        "a := m1.Mark\n",
        "RegExMatch(\"bar\", \"O)(*:M2)bar\", m2)\n",
        "b := m2.Mark\n",
    ));
    assert!(report.ok, "unexpected failure: {:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("M1".into())));
    assert_eq!(report.variables.get("b"), Some(&Value::Text("M2".into())));
}

/// `ComObjMissing`, `ComObjParameter`, and `ComObj` produce `ComValue` objects
/// matching AutoHotkey v1.1.37.02 (measured 2026-11-28).
#[test]
fn the_v1_com_obj_missing_parameter_and_alias_produce_com_values() {
    let source = concat!(
        "m := ComObjMissing()\n",
        "m_obj := IsObject(m)\n",
        "m_type := ComObjType(m)\n",
        "m_val := ComObjValue(m)\n",
        "m_flags := ComObjFlags(m)\n",
        "m_str := \"\" . m\n",
        "p := ComObjParameter(3, 42)\n",
        "p_obj := IsObject(p)\n",
        "p_type := ComObjType(p)\n",
        "p_val := ComObjValue(p)\n",
        "p_flags := ComObjFlags(p)\n",
        "p2 := ComObjParameter(3, -5, 1)\n",
        "p2_val := ComObjValue(p2)\n",
        "p2_flags := ComObjFlags(p2)\n",
        "c := ComObj(3, 99)\n",
        "c_type := ComObjType(c)\n",
        "c_val := ComObjValue(c)\n",
    );
    let report = run(source);
    assert!(report.ok, "unexpected failure: {:?}", report.error);
    assert_eq!(report.variables.get("m_obj"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("m_type"), Some(&Value::Text("10".into())));
    assert_eq!(
        report.variables.get("m_val"),
        Some(&Value::Text("-2147352572".into()))
    );
    assert_eq!(report.variables.get("m_flags"), Some(&Value::Text("0".into())));
    assert_eq!(
        report.variables.get("m_str"),
        Some(&Value::Text("".into()))
    );
    assert_eq!(report.variables.get("p_obj"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("p_type"), Some(&Value::Text("3".into())));
    assert_eq!(report.variables.get("p_val"), Some(&Value::Text("42".into())));
    assert_eq!(report.variables.get("p_flags"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("p2_val"), Some(&Value::Text("-5".into())));
    assert_eq!(report.variables.get("p2_flags"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("c_type"), Some(&Value::Text("3".into())));
    assert_eq!(report.variables.get("c_val"), Some(&Value::Text("99".into())));
}

/// `SB_SetText` and `SB_SetParts` operate on the v1 GUI status bar, matching
/// AutoHotkey v1.1.37.02 (measured 2026-11-28): returning 0 before a status
/// bar exists or after `Gui, Destroy`, returning the control handle from
/// `SB_SetParts` and 1 from `SB_SetText` once added.
#[test]
fn the_v1_status_bar_functions_wire_to_the_gui_status_bar() {
    let source = concat!(
        "r0 := SB_SetText(\"no bar\")\n",
        "p0 := SB_SetParts(100, 200)\n",
        "Gui, Add, StatusBar, , Initial\n",
        "p1 := SB_SetParts(100, 200)\n",
        "t1 := SB_SetText(\"Part 1\")\n",
        "t2 := SB_SetText(\"Part 2\", 2)\n",
        "t3 := SB_SetText(\"Part 3\", 3, 1)\n",
        "t_oob := SB_SetText(\"Bad\", 0)\n",
        "p_reset := SB_SetParts()\n",
        "Gui, Destroy\n",
        "after_destroy := SB_SetText(\"gone\")\n",
    );
    let (report, calls) = run_and_the_calls(source);
    assert!(report.ok, "unexpected failure: {:?}", report.error);
    assert_eq!(report.variables.get("r0"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("p0"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("p1"), Some(&Value::Text("101".into())));
    assert_eq!(report.variables.get("t1"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("t2"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("t3"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("t_oob"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("p_reset"), Some(&Value::Text("101".into())));
    assert_eq!(report.variables.get("after_destroy"), Some(&Value::Text("0".into())));
    assert!(calls.iter().any(|c| c == "sb_parts #1 [100, 200]"));
    assert!(calls.iter().any(|c| c == "sb_text #1 p1 s0 Part 1"));
    assert!(calls.iter().any(|c| c == "sb_text #1 p2 s0 Part 2"));
    assert!(calls.iter().any(|c| c == "sb_text #1 p3 s1 Part 3"));
    assert!(calls.iter().any(|c| c == "sb_parts #1 []"));
}

/// `GuiControl, Font, ControlID` applies the window's current font to an
/// existing control (measured on AutoHotkey v1.1.37.02 on 2026-11-28).
#[test]
fn the_v1_gui_control_font_applies_window_font_to_control() {
    let source = concat!(
        "Gui, Add, Button, vMyBtn, Hello\n",
        "Gui, Font, s18, Courier New\n",
        "GuiControl, Font, MyBtn\n",
    );
    let (report, calls) = run_and_the_calls(source);
    assert!(report.ok, "unexpected failure: {:?}", report.error);
    assert!(calls.iter().any(|c| c == "gui_font s18 Courier New"));
    assert!(calls.iter().any(|c| c == "gui_control_font #1"));
}

/// The `VarSetCapacity` of the v1 empties the variable of the caller.
///
/// Measured on the binary of v1.1.37.02: the function answers
/// the number of bytes that were asked for, and the variable is emptied. A
/// target that is not a variable is answered with zero.
#[test]
fn the_var_set_capacity_of_the_v1_empties_the_variable_of_the_caller() {
    let report = run("y := \"hello\"\nx := VarSetCapacity(y, 100)");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("100".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // A target that is not a variable is answered with zero.
    let report = run("x := VarSetCapacity(\"hello\", 100)");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The capacity that a variable holds is the capacity that is asked for.
    let report = run("size := 100\ny := \"hello\"\nx := VarSetCapacity(y, size)");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("100".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// The command of the v1 that has a body runs its action when the condition
/// holds.
///
/// Measured on the binary of v1.1.37.02: the `IfInString` holds
/// when the text of the needle is in the variable, and its action is the
/// statement of the next line, the block that comes after it, or the command
/// that is on the same line.
#[test]
fn the_command_of_the_v1_that_has_a_body_runs_its_action_when_the_condition_holds() {
    // The action is the statement of the next line.
    let report = run("x := \"ABC\"\nIfInString, x, b\nFileAppend, [yes], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);

    // The action is the block that comes after it.
    let report = run("x := \"ABC\"\nIfInString, x, b\n{\nFileAppend, [yes], *\n}");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);

    // The action is the command that is on the same line.
    let report = run("x := \"ABC\"\nIfInString, x, b, FileAppend, [yes], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);

    // The action does not run when the text of the needle is not there.
    let report = run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The `IfNotInString` of the v1 is the other side of the `IfInString`.
///
/// Measured on the binary of v1.1.37.02: the action runs when
/// the text of the needle is not in the variable.
#[test]
fn the_if_not_in_string_of_the_v1_is_the_other_side() {
    let report = run("x := \"ABC\"\nIfNotInString, x, z\nFileAppend, [yes], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);

    let report = run("x := \"ABC\"\nIfNotInString, x, b\nFileAppend, [yes], *");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The `IfMsgBox` of the v1 holds when the person pressed the button that is
/// named, and no box was shown before it.
///
/// Measured on the binary of v1.1.37.02: the action does not
/// run, and the script goes on.
#[test]
fn the_if_msg_box_of_the_v1_does_not_hold() {
    let report = run("IfMsgBox, OK\nFileAppend, [yes], *\nFileAppend, [after], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[after]".to_string()]);
}

/// The `IfMsgBox` of the v1 holds for the button of the last box, and a box
/// that closed by itself because its time ran out is the "Timeout".
///
/// Measured on the binary of v1.1.37.02: after a box that closed by itself
/// the `IfMsgBox Timeout` holds and the `IfMsgBox OK` does not; the case of
/// the letters does not matter, and the spaces around the name are not a part
/// of it.
#[test]
fn the_if_msg_box_of_the_v1_holds_for_the_button_of_the_last_box() {
    // The box closed by itself: the Timeout holds, and the OK does not.
    let (report, _) = run_with_the_button(
        "MsgBox, 0, T, hi, 1\n\
         IfMsgBox Timeout\n    FileAppend, [timeout], *\n\
         IfMsgBox timeout\n    FileAppend, [lower], *\n\
         IfMsgBox OK\n    FileAppend, [ok], *",
        "Timeout",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "hi".to_string(),
            "[timeout]".to_string(),
            "[lower]".to_string(),
        ]
    );

    // The person pressed OK: the OK holds -- the spaces around the name are
    // not a part of it -- and the Timeout does not.
    let (report, _) = run_with_the_button(
        "MsgBox, 0, T, hi\n\
         IfMsgBox OK\n    FileAppend, [ok], *\n\
         IfMsgBox,  OK \n    FileAppend, [spaced], *\n\
         IfMsgBox Timeout\n    FileAppend, [timeout], *",
        "OK",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "hi".to_string(),
            "[ok]".to_string(),
            "[spaced]".to_string(),
        ]
    );
}

/// The `IfMsgBox` of the v1 with a name that is not a button: the name is the
/// number zero, and so is a box that was never shown, so the condition holds
/// when no box was shown and does not hold after one.
///
/// Measured on the binary of v1.1.37.02: `x := "zzz"` and `IfMsgBox, %x%`
/// holds when the script showed no box, and does not hold after a box that
/// answered OK.
#[test]
fn the_if_msg_box_of_the_v1_holds_for_a_name_that_is_not_a_button_without_a_box() {
    let (report, _) = run_with_the_button(
        "x := \"zzz\"\nIfMsgBox, %x%\n    FileAppend, [alone], *",
        "OK",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[alone]".to_string()]);

    let (report, _) = run_with_the_button(
        "x := \"zzz\"\nMsgBox, 0, T, hi\nIfMsgBox, %x%\n    FileAppend, [after], *",
        "OK",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hi".to_string()]);
}

/// The fourth parameter of the `MsgBox` of the v1 is the time the box waits
/// for the person, and the box is asked for it.
///
/// Measured on the binary of v1.1.37.02: `MsgBox, 0, T, hello, 1` closes by
/// itself after a second, and the `IfMsgBox Timeout` then holds.
#[test]
fn the_fourth_parameter_of_the_msg_box_of_the_v1_is_the_timeout() {
    let (report, boxes) = run_with_the_button("MsgBox, 0, T, hello, 1", "Timeout");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].0, "hello");
    assert_eq!(boxes[0].1, "T");
    assert_eq!(boxes[0].3, Some(1.0));
}

/// The time of the box of the v1 is read the way the v1 reads it.
///
/// Measured on the binary of v1.1.37.02: the number is read the way `ATOF`
/// reads it -- a hexadecimal number is a whole number and the number at the
/// front of a text is the number -- a time longer than 2147483 seconds is
/// that number, a negative time is a tenth of a second, and a time shorter
/// than a millisecond is no timer at all.
#[test]
fn the_timeout_of_the_msg_box_of_the_v1_is_read_the_way_the_v1_reads_it() {
    let cases = [
        ("MsgBox, 0, T, hello, 1", Some(1.0)),
        ("MsgBox, 0, T, hello, 0.5", Some(0.5)),
        ("MsgBox, 0, T, hello, 2.5", Some(2.5)),
        ("MsgBox, 0, T, hello,  1 ", Some(1.0)),
        ("MsgBox, 0, T, hello, +1", Some(1.0)),
        ("MsgBox, 0, T, hello, .5", Some(0.5)),
        ("MsgBox, 0, T, hello, 1.", Some(1.0)),
        ("MsgBox, 0, T, hello, 0x10", Some(16.0)),
        // The machine arms a timer of whole milliseconds.
        ("MsgBox, 0, T, hello, 0.0001", None),
        // The longest time the machine can wait.
        ("MsgBox, 0, T, hello, 99999999", Some(2147483.0)),
        // A time that is negative is a tenth of a second.
        ("t := -1\nMsgBox, 0, T, hello, %t%", Some(0.1)),
        // The text of a variable is read the way `ATOF` reads it.
        ("t := \"1.5\"\nMsgBox, 0, T, hello, %t%", Some(1.5)),
        ("t := \"1 2\"\nMsgBox, 0, T, hello, %t%", Some(1.0)),
        ("t := \"0x10\"\nMsgBox, 0, T, hello, %t%", Some(16.0)),
        ("t := \"5e-1\"\nMsgBox, 0, T, hello, %t%", Some(0.5)),
        ("t := \" 2 \"\nMsgBox, 0, T, hello, %t%", Some(2.0)),
        ("t := \"abc\"\nMsgBox, 0, T, hello, %t%", None),
        ("t := \"\"\nMsgBox, 0, T, hello, %t%", None),
        ("t := 0\nMsgBox, 0, T, hello, %t%", None),
    ];
    for (script, expected) in cases {
        let (report, boxes) = run_with_the_button(script, "OK");
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(boxes.len(), 1, "{script}");
        assert_eq!(boxes[0].3, expected, "{script}");
    }
}

/// The fourth parameter of the `MsgBox` of the v1 is the timeout only when
/// the v1 reads it as one: a deref that is followed by nothing but a number
/// is the timeout, and anything else after the deref is a part of the text.
///
/// Measured on the binary of v1.1.37.02: `%t%`, `%t% `, `%t% 1`, `%t%+1`,
/// `%t% 0x10`, `%t% .5` and `%t% 1.5` are the timeout, and `%t% s`,
/// `%t%%t%`, `%t% 1 abc`, `%t% 1 2`, `%t% -1`, `%t% 1e3`, `1%t%` and
/// `x %t%` are a part of the text.
#[test]
fn the_fourth_parameter_of_the_msg_box_of_the_v1_is_the_timeout_only_when_the_v1_reads_it_as_one()
{
    let cases = [
        ("t := 1\nMsgBox, 0, T, hello, %t%", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% ", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t%   ", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% 1", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t%+1", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% 0x10", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% .5", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% 1.5", "hello", Some(1.0)),
        ("t := 1\nMsgBox, 0, T, hello, %t% s", "hello, 1 s", None),
        ("t := 1\nMsgBox, 0, T, hello, %t% abc", "hello, 1 abc", None),
        ("t := 1\nMsgBox, 0, T, hello, %t%%t%", "hello, 11", None),
        ("t := 1\nMsgBox, 0, T, hello, %t% %t%", "hello, 1 1", None),
        (
            "t := 1\nMsgBox, 0, T, hello, %t% 1 abc",
            "hello, 1 1 abc",
            None,
        ),
        ("t := 1\nMsgBox, 0, T, hello, %t% -1", "hello, 1 -1", None),
        ("t := 1\nMsgBox, 0, T, hello, %t% 1e3", "hello, 1 1e3", None),
        ("t := 1\nMsgBox, 0, T, hello, %t% 1 2", "hello, 1 1 2", None),
        ("t := 1\nMsgBox, 0, T, hello, 1%t%", "hello, 11", None),
        ("t := 1\nMsgBox, 0, T, hello, x %t%", "hello, x 1", None),
    ];
    for (script, text, timeout) in cases {
        let (report, boxes) = run_with_the_button(script, "OK");
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(boxes.len(), 1, "{script}");
        assert_eq!(boxes[0].0, text, "{script}");
        assert_eq!(boxes[0].3, timeout, "{script}");
    }
}

/// The line that begins with a bracket that closes nothing holds no action.
///
/// Measured on the binary of v1.1.37.02: the line is refused at the load with
/// "This line does not contain a recognized action." and the line itself,
/// without its comment and without the whitespace around it. A bracket that is
/// not the first token of its line is the "Unexpected" of the v1.
#[test]
fn the_line_that_begins_with_a_closing_bracket_of_the_v1_holds_no_action() {
    let cases = [
        (")", ")"),
        ("]", "]"),
        (") x", ") x"),
        ("),", "),"),
        ("))", "))"),
        (") + 1", ") + 1"),
        (") x := 1", ") x := 1"),
        ("] x", "] x"),
        ("    )", ")"),
        (")   ", ")"),
        (") ; the comment", ")"),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script:?}"
        );
    }
    // The bracket that is not the first token of its line.
    assert_eq!(the_refusal_of_the_load("x := )"), "Unexpected \")\"");
}

/// The list that the end of the line does not close: the line that comes is a
/// line of its own.
///
/// Measured on the binary of v1.1.37.02: the line that comes after a line
/// whose bracket is not closed is a line of its own, unless it begins with a
/// continuation line of the v1. The line that holds no action is refused, and
/// the bracket that no line closes is the "Missing" of the v1 when the lines
/// that come are actions.
#[test]
fn the_list_that_the_end_of_the_line_does_not_close_of_the_v1_is_a_line_of_its_own() {
    // The line that comes holds no action: it is the one that is refused.
    assert_eq!(
        the_refusal_of_the_load("x := (1,\n2)"),
        "This line does not contain a recognized action.\n     Specifically: 2)"
    );
    assert_eq!(
        the_refusal_of_the_load("x := (1,\nabc"),
        "This line does not contain a recognized action.\n     Specifically: abc"
    );
    assert_eq!(
        the_refusal_of_the_load("x := [1,\n2]"),
        "This line does not contain a recognized action.\n     Specifically: 2]"
    );
    // The line that comes is an action: the bracket is the one that is not
    // closed.
    assert_eq!(
        the_refusal_of_the_load("x := (1, 2\nFileAppend, a, *"),
        "Missing \")\""
    );
    assert_eq!(
        the_refusal_of_the_load("x := [1, 2\nFileAppend, a, *"),
        "Missing \"]\""
    );
    // The line that comes is a continuation line of the v1: the list goes on.
    let report = run("x := (1\n+ 2)\nFileAppend, %x%, *");
    assert!(report.ok, "{:?}", report.error);
}

/// The line that holds no action is reported even when a line before it has a
/// bracket that is not closed.
///
/// Measured on the binary of v1.1.37.02: the `x := (1` of one line and the `)`
/// of the next is refused with the `)`, and the `x := (1`, an action and the
/// `)` is refused with the `)` too. The call of a name that is not a function
/// is not the refusal either.
#[test]
fn the_line_that_holds_no_action_of_the_v1_is_reported_after_a_bracket_that_is_not_closed() {
    assert_eq!(
        the_refusal_of_the_load("x := (1\n)"),
        "This line does not contain a recognized action.\n     Specifically: )"
    );
    assert_eq!(
        the_refusal_of_the_load("x := (1\nFileAppend, a, *\n)"),
        "This line does not contain a recognized action.\n     Specifically: )"
    );
    assert_eq!(
        the_refusal_of_the_load("f(\n(\na\n)\n)"),
        "This line does not contain a recognized action.\n     Specifically: )"
    );
    // The section inside a bracket that is not closed: the line that closes
    // nothing after it is the refusal.
    assert_eq!(
        the_refusal_of_the_load("x := [\n(\n1\n)\n]"),
        "This line does not contain a recognized action.\n     Specifically: ]"
    );
}

/// The name of a command of the v1 ends at the first delimiter that is not
/// escaped.
///
/// Measured on the binary of v1.1.37.02: the escape that comes right after the
/// name of a command is a part of the name -- the `` FileAppend`, hi, * `` is
/// the name `` FileAppend`, ``, and the `` FileAppend` , hi `` is the name
/// `` FileAppend`  `` -- and the line holds no action; the comma that follows
/// the name of the `FileAppend, a`, b, *` is not escaped, so the command
/// writes `a, b`.
#[test]
fn the_escape_after_the_name_of_a_command_of_the_v1_is_a_part_of_the_name() {
    let cases = [
        ("FileAppend`, hi, *", "FileAppend`, hi, *"),
        ("FileAppend`,hi, *", "FileAppend`,hi, *"),
        ("MsgBox`, hi", "MsgBox`, hi"),
        ("FileAppend` , hi, *", "FileAppend` , hi, *"),
        ("FileAppend`, a`, b, *", "FileAppend`, a`, b, *"),
        ("FileAppend`, hi", "FileAppend`, hi"),
        ("FileAppend`,", "FileAppend`,"),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script:?}"
        );
    }
    // The comma that follows the name is not escaped: the command runs.
    let report = run("FileAppend, a`, b, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a, b".to_string()]);
}

/// The section that comes right after the name of a command is a part of the
/// name.
///
/// Measured on the binary of v1.1.37.02: the section is appended to the line
/// above it with no separator, so the name of the command takes the content of
/// the section -- the `FileAppend` and the section `(,` / `hi` / `)` is the
/// name `FileAppendhi`, and the `FileAppend` and the section `( LTrim Join` /
/// `, hi` / `)` is the name `` FileAppend`, hi `` -- and the line holds no
/// action. The refusal names the line and the lines that continue it.
#[test]
fn the_section_after_the_name_of_a_command_of_the_v1_is_a_part_of_the_name() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend\n(,\nhi\n)\n, *"),
        "This line does not contain a recognized action.\n     Specifically: FileAppendhi, *"
    );
    assert_eq!(
        the_refusal_of_the_load("FileAppend\n( LTrim Join\n, hi\n)\n, *"),
        "This line does not contain a recognized action.\n     Specifically: FileAppend`, hi, *"
    );
    // A section with no content leaves the name alone, and the command runs.
    let report = run("FileAppend\n(,\n)\n, *");
    assert!(report.ok, "{:?}", report.error);
}

/// The refusal of a line that holds no action names the line and the lines
/// that continue it.
///
/// Measured on the binary of v1.1.37.02: the `zzz` and the `, yyy` are the
/// "zzz, yyy", the `zzz` and the `+ yyy` are the "zzz + yyy", the `zzz` and
/// the `, yyy` and the `, www` are the "zzz, yyy, www", and the `zzz` and an
/// action are the "zzz". A continuation line that begins with the delimiter is
/// joined without a space, and the whitespace at its start is not a part of
/// the text.
#[test]
fn the_refusal_of_a_line_that_holds_no_action_of_the_v1_names_the_lines_that_continue_it() {
    let cases = [
        ("zzz\n, yyy", "zzz, yyy"),
        ("zzz\n+ yyy", "zzz + yyy"),
        ("zzz\n, yyy\n, www", "zzz, yyy, www"),
        ("zzz\nFileAppend, a, *", "zzz"),
        ("zzz yyy\n, www", "zzz yyy, www"),
        ("zzz\n  , yyy", "zzz, yyy"),
        (")\n, yyy", "), yyy"),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This line does not contain a recognized action.\n     Specifically: {text}"),
            "{script:?}"
        );
    }
}

/// The v2 reads the list in more than one line, and the bracket that closes
/// nothing is the "Unexpected" of the v2.
#[test]
fn the_v2_reads_the_list_in_more_than_one_line_and_keeps_the_unexpected_bracket() {
    assert!(ahk::parse_with("x := (1,\n2)", dialect::v2()).is_ok());
    let error = ahk::parse_with("x := )", dialect::v2()).expect_err("the bracket closes nothing");
    assert!(
        error.message.starts_with("Unexpected \")\""),
        "{}",
        error.message
    );
}

/// The `else` of the v1 is the action of the other side of the `if` that
/// comes before it.
///
/// Measured on the binary of v1.1.37.02: the `else` follows the
/// action of the `if`, and it may be a block, the statement of the next line
/// or the command that is on the same line.
#[test]
fn the_else_of_the_v1_is_the_action_of_the_other_side() {
    // The else is a block.
    let report = run(
        "x := \"ABC\"\nIfInString, x, z\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["[no]".to_string()]);

    // The else is the statement of the next line.
    let report =
        run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse\nFileAppend, [no], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[no]".to_string()]);

    // The else is the command that is on the same line.
    let report =
        run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse FileAppend, [no], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[no]".to_string()]);

    // The action of the `if` runs when the condition holds.
    let report =
        run("x := \"ABC\"\nIfInString, x, b\nFileAppend, [yes], *\nelse\nFileAppend, [no], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);
}

/// The action of the `else` of the v1 may be on the same line.
///
/// Measured on the binary of v1.1.37.02: the action is the
/// command that is on the same line, and it may be an assignment too. The
/// `else` that is at the end of the script has no action.
#[test]
fn the_action_of_the_else_of_the_v1_may_be_on_the_same_line() {
    // The action is the command that is on the same line.
    let report =
        run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse FileAppend, [no], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[no]".to_string()]);

    // The action is the assignment that is on the same line.
    let report = run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse y = 5");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));

    // The `else` that is at the end of the script has no action.
    let report = run("x := \"ABC\"\nIfInString, x, z\nFileAppend, [yes], *\nelse");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The `else` of the v1 that has no `if` before it is refused at the load.
///
/// Measured on the binary of v1.1.37.02: the refusal is "ELSE
/// with no matching IF", and the `else` that carries a parameter names the
/// parameter of it.
#[test]
fn the_else_of_the_v1_that_has_no_if_before_it_is_refused_at_the_load() {
    let error = ahk::parse_with("else", dialect::v1()).expect_err("the else has no if");
    assert_eq!(error.message, "ELSE with no matching IF");

    let error =
        ahk::parse_with("else, something", dialect::v1()).expect_err("the else takes no parameter");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: something"
    );
}

/// The number of the parameters of a command of the v1 is checked at the load.
///
/// Measured on the binary of v1.1.37.02: the refusal is the one
/// of the v1, and it names the command and the parameters that were written.
#[test]
fn the_number_of_the_parameters_of_a_command_of_the_v1_is_checked_at_the_load() {
    let error = ahk::parse_with("IfInString, x", dialect::v1())
        .expect_err("the command wants two parameters");
    assert_eq!(
        error.message,
        "\"IfInString\" requires at least 2 parameters.\n     Specifically: IfInString, x"
    );

    let error =
        ahk::parse_with("IfMsgBox", dialect::v1()).expect_err("the command wants one parameter");
    assert_eq!(
        error.message,
        "\"IfMsgBox\" requires at least 1 parameter.\n     Specifically: IfMsgBox"
    );

    // The comma at the end of the line does not open a parameter.
    let error =
        ahk::parse_with("Send,", dialect::v1()).expect_err("the command wants one parameter");
    assert_eq!(
        error.message,
        "\"Send\" requires at least 1 parameter.\n     Specifically: Send,"
    );
}

/// The parameter of a command of the v1 that wants the name of a variable may
/// not be blank.
///
/// Measured on the binary of v1.1.37.02: the refusal is the one
/// of the v1, and it names the parameter that is blank.
#[test]
fn the_parameter_of_a_command_of_the_v1_that_wants_a_name_may_not_be_blank() {
    let error = ahk::parse_with("IfInString, , b", dialect::v1())
        .expect_err("the variable of the search has no name");
    assert_eq!(
        error.message,
        "\"IfInString\" requires that parameter #1 be non-blank.\n     Specifically: IfInString,"
    );
}

/// The needle of the `IfInString` of the v1 that is written as nothing is a
/// refusal of the load, and the one that becomes empty at the run is a text
/// that is in every text.
///
/// Measured on the binary of v1.1.37.02: the needle that is
/// written as nothing does not count, and the load refuses the command. The
/// needle that is the substitution of a name that has no value is empty at the
/// run, and the command holds.
#[test]
fn the_needle_of_the_search_of_the_v1_that_is_empty_is_a_refusal_of_the_load() {
    let error = ahk::parse_with("x := \"ABC\"\nIfInString, x,", dialect::v1())
        .expect_err("the needle is not there");
    assert_eq!(
        error.message,
        "\"IfInString\" requires at least 2 parameters.\n     Specifically: IfInString, x"
    );

    // The needle that becomes empty at the run is in every text.
    let report = run("x := \"ABC\"\nIfInString, x, %nothing%\nFileAppend, [yes], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[yes]".to_string()]);
}

/// The place of the `StringGetPos` of the v1 counts from zero.
///
/// Measured on the binary of v1.1.37.02: the place of the text
/// is the number of the characters that come before it, and it is minus one
/// when the text is not there. The occurrence is the one that the caller
/// wants: "L2" is the second from the left and "R1" is the first from the
/// right. The offset is the number of characters that the search skips over.
#[test]
fn the_place_of_the_string_get_pos_of_the_v1_counts_from_zero() {
    // The place of the text.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, nan");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("2".into())));

    // The text that is not there.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, zzz");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("-1".into())));

    // The second occurrence from the left.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, a, L2");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("3".into())));

    // The first occurrence from the right.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, a, R1");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("5".into())));

    // The offset skips the characters of the left.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, a, , 2");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("3".into())));

    // The sense of the case says whether the letters are the same.
    let report = run("StringCaseSense, On\ntext := \"banana\"\nStringGetPos, pos, text, NAN");
    assert!(report.ok);
    assert_eq!(report.variables.get("pos"), Some(&Value::Text("-1".into())));
}

/// The occurrence of the `StringGetPos` of the v1 that is not one is refused.
///
/// Measured on the binary of v1.1.37.02: the refusal is the
/// one of the v1, and it names the occurrence that was written. The refusal is
/// at the load.
#[test]
fn the_occurrence_of_the_string_get_pos_of_the_v1_that_is_not_one_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("text := \"banana\"\nStringGetPos, pos, text, a, 0"),
        "Parameter #4 invalid.\n     Specifically: 0"
    );
}

/// The `StringReplace` of the v1 replaces the first occurrence of the text.
///
/// Measured on the binary of v1.1.37.02: the first occurrence
/// is the one that is replaced, and the parameter that says "all" replaces
/// every one of them. The sense of the case says whether the letters of the
/// text and of the search are the same.
#[test]
fn the_string_replace_of_the_v1_replaces_the_first_occurrence_of_the_text() {
    // The first occurrence.
    let report = run("out := \"banana\"\nStringReplace, out, out, a, b");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("bbnana".into()))
    );

    // Every occurrence.
    let report = run("out := \"banana\"\nStringReplace, out, out, a, b, All");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("bbnbnb".into()))
    );

    // The text that is put in the place may be nothing.
    let report = run("out := \"banana\"\nStringReplace, out, out, a");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("bnana".into()))
    );

    // The sense of the case says whether the letters are the same.
    let report = run("StringCaseSense, On\nout := \"banana\"\nStringReplace, out, out, A, b");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("banana".into()))
    );

    let report = run("out := \"banana\"\nStringReplace, out, out, A, b");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("bbnana".into()))
    );
}

/// The parameter of the `StringReplace` of the v1 that says "all" says it
/// with a letter.
///
/// Measured on the binary of v1.1.37.02: the parameter says
/// "all" when it has the letter "a" -- in any case -- or the digit "1" in
/// it, and when it begins with "useerrorlevel" -- in any case. The parameter
/// that says nothing replaces the first occurrence and no other.
#[test]
fn the_parameter_of_the_string_replace_of_the_v1_that_says_all_is_a_letter() {
    for (parameter, answer) in [
        ("All", "bbnbnb"),
        ("A", "bbnbnb"),
        ("1", "bbnbnb"),
        ("UseErrorLevel", "bbnbnb"),
        ("0", "bbnana"),
        ("2", "bbnana"),
        ("yes", "bbnana"),
    ] {
        let report = run(&format!(
            "out := \"banana\"\nStringReplace, out, out, a, b, {parameter}"
        ));
        assert!(report.ok, "{parameter}");
        assert_eq!(
            report.variables.get("out"),
            Some(&Value::Text(answer.to_string().into())),
            "{parameter}"
        );
    }
}

/// The `StrReplace` of the v1 writes the number of the replacements into the
/// variable of the caller.
///
/// Measured on the binary of v1.1.37.02: the fourth parameter
/// is the variable that receives the number of the replacements, and it is a
/// variable and not a name of one -- a text, a number or an expression has
/// nowhere to go and the number is written nowhere. The fifth parameter is
/// the number of the replacements that the caller allows, and the limit that
/// is zero replaces none of them. The variable of a function is the one of
/// the function, and the word `global` is what makes it the one of the
/// script.
#[test]
fn the_str_replace_of_the_v1_writes_the_number_of_the_replacements() {
    // Every occurrence of the text is replaced when the limit is not there.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\")");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("XX".into()))
    );

    // The number of the replacements goes into the variable of the caller.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\", count)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("XX".into()))
    );
    assert_eq!(report.variables.get("count"), Some(&Value::Text("2".into())));

    // The needle that is not there replaces nothing.
    let report = run("x := StrReplace(\"abcabc\", \"zzz\", \"X\", count)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("abcabc".into()))
    );
    assert_eq!(report.variables.get("count"), Some(&Value::Text("0".into())));

    // The limit says how many of them are replaced.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\", count, 1)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("Xabc".into()))
    );
    assert_eq!(report.variables.get("count"), Some(&Value::Text("1".into())));

    // The limit that is zero replaces none of them.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\", count, 0)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("abcabc".into()))
    );
    assert_eq!(report.variables.get("count"), Some(&Value::Text("0".into())));

    // The fourth parameter that is not a variable has nowhere to go.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\", 1 + 1)");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("XX".into()))
    );

    // The sense of the case says whether the letters are the same.
    let report = run("StringCaseSense, On\nx := StrReplace(\"ABCabc\", \"abc\", \"X\")");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("ABCX".into()))
    );

    let report = run("x := StrReplace(\"ABCabc\", \"abc\", \"X\")");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("XX".into()))
    );

    // The variable of a function is the one of the function.
    let report = run("f() {\n    x := StrReplace(\"abcabc\", \"abc\", \"X\", count)\n}\nf()");
    assert!(report.ok);
    assert_eq!(report.variables.get("count"), None);

    // The word `global` is what makes it the one of the script.
    let report = run(
        "f() {\n    global count\n    x := StrReplace(\"abcabc\", \"abc\", \"X\", count)\n}\nf()",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("count"), Some(&Value::Text("2".into())));
}

/// The refusal of a command of the v1 names the first parameter of it.
///
/// Measured on the binary of v1.1.37.02: the text that the
/// refusal names is the text of the command, from the name of it to the end
/// of the first parameter -- and the first one and no other, whatever the
/// refusal is about. The command that has no parameter names the name and the
/// comma that comes after it, and the first parameter that is blank adds
/// nothing to the text.
#[test]
fn the_refusal_of_a_command_of_the_v1_names_the_first_parameter() {
    // The command that has too few parameters.
    let error = ahk::parse_with("StringReplace, out, a", dialect::v1())
        .expect_err("the command wants three parameters");
    assert_eq!(
        error.message,
        "\"StringReplace\" requires at least 3 parameters.\n     Specifically: StringReplace, out"
    );

    // The parameter that is blank.
    let error = ahk::parse_with("StringReplace, out, , b", dialect::v1())
        .expect_err("the text of the command is blank");
    assert_eq!(
        error.message,
        "\"StringReplace\" requires that parameter #2 be non-blank.\n     Specifically: StringReplace, out"
    );

    // The first parameter that is blank adds nothing to the text.
    let error = ahk::parse_with("StringReplace, , a", dialect::v1())
        .expect_err("the command wants three parameters");
    assert_eq!(
        error.message,
        "\"StringReplace\" requires at least 3 parameters.\n     Specifically: StringReplace,"
    );

    // The command that has no parameter names the comma that comes after it.
    let error =
        ahk::parse_with("IfMsgBox", dialect::v1()).expect_err("the command wants one parameter");
    assert_eq!(
        error.message,
        "\"IfMsgBox\" requires at least 1 parameter.\n     Specifically: IfMsgBox"
    );
}

/// The call of a function of the v1 is refused at the load.
///
/// Measured on the binary of v1.1.37.02: the number of the
/// arguments that is wrong is refused at the load, and the refusal names the
/// call as it was written -- the spaces of the script are in it. The name
/// that is not a function is refused at the load too: a command of the v1 is
/// not a function, and a name that the script does not define is not one
/// either.
#[test]
fn the_call_of_a_function_of_the_v1_is_refused_at_the_load() {
    // The built-in that has too few arguments.
    let error = ahk::parse_with("x := InStr(\"ABCabc\")", dialect::v1())
        .expect_err("the function wants two arguments");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: InStr(\"ABCabc\")"
    );

    // The built-in that has too many arguments.
    let error = ahk::parse_with("x := InStr(\"a\", \"b\", 1, 1, 1, 1)", dialect::v1())
        .expect_err("the function wants five arguments");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: InStr(\"a\", \"b\", 1, 1, 1, 1)"
    );

    // The spaces of the script are in the text that is named.
    let error = ahk::parse_with("x := InStr( \"ABCabc\" )", dialect::v1())
        .expect_err("the function wants two arguments");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: InStr( \"ABCabc\" )"
    );

    // The name that is not there.
    let error =
        ahk::parse_with("x := Nonsense(1)", dialect::v1()).expect_err("the name is not a function");
    assert_eq!(
        error.message,
        "Call to nonexistent function.\n     Specifically: Nonsense(1)"
    );

    // The command of the v1 is not a function.
    let error = ahk::parse_with("x := FileAppend(\"hello\", \"*\")", dialect::v1())
        .expect_err("the command is not a function");
    assert_eq!(
        error.message,
        "Call to nonexistent function.\n     Specifically: FileAppend(\"hello\", \"*\")"
    );

    // The function of the script with too few arguments.
    let error = ahk::parse_with("f(a, b) {\n}\nx := f(1)", dialect::v1())
        .expect_err("the function wants two arguments");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: f(1)"
    );

    // The function of the script with too many arguments.
    let error = ahk::parse_with("f(a) {\n}\nx := f(1, 2)", dialect::v1())
        .expect_err("the function wants one argument");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: f(1, 2)"
    );

    // The comma at the end of the list of the arguments is a parameter of the
    // v1.
    //
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1
    // refuses the `f(1,)` with "Too many parameters passed to function." when
    // f takes one parameter, and the name of it is the call. The v2 accepts the
    // comma at the end of the list.
    assert_eq!(
        the_refusal_of_the_load("f(a) {\n}\nx := f(1,)"),
        "Too many parameters passed to function.\n     Specifically: f(1,)"
    );

    // The parameter that has a default may be left out.
    let error = ahk::parse_with("f(a, b := 1) {\n}\nx := f()", dialect::v1())
        .expect_err("the function wants one argument");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: f()"
    );

    // The name of a function of the script may be defined after the call.
    let error = ahk::parse_with("x := f(1)\nf(a, b) {\n}", dialect::v1())
        .expect_err("the function wants two arguments");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: f(1)"
    );
}

/// The parameter that is not there is refused with "Blank parameter".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the `g(,)` and the `g(, 1)` with "Blank parameter", and it names
/// the call as it was written. The `g(1,)` is refused with "Too many
/// parameters passed to function." when g takes one parameter, and the name
/// that is not a function is refused with "Call to nonexistent function."
/// before the blank.
#[test]
fn the_blank_parameter_of_a_call_of_the_v1_is_refused() {
    // The parameter that is not there and that is the last one of the list.
    assert_eq!(
        the_refusal_of_the_load("g(x) {\n}\nx := g(,)"),
        "Blank parameter\n     Specifically: g(,)"
    );
    // The parameter that is not there and that is in the middle of the list.
    assert_eq!(
        the_refusal_of_the_load("g(x) {\n}\nx := g(, 1)"),
        "Blank parameter\n     Specifically: g(, 1)"
    );
    // The comma at the end of the list is a parameter, and the list is full.
    assert_eq!(
        the_refusal_of_the_load("g(x) {\n}\nx := g(1,)"),
        "Too many parameters passed to function.\n     Specifically: g(1,)"
    );
    // The built-in.
    assert_eq!(
        the_refusal_of_the_load("x := Abs(,)"),
        "Blank parameter\n     Specifically: Abs(,)"
    );
    assert_eq!(
        the_refusal_of_the_load("x := Abs(1,)"),
        "Too many parameters passed to function.\n     Specifically: Abs(1,)"
    );
    assert_eq!(
        the_refusal_of_the_load("x := Abs(, 1)"),
        "Blank parameter\n     Specifically: Abs(, 1)"
    );
    // The function that takes the rest of the arguments: the comma at the
    // end of the list is a parameter, and the list is not full.
    assert_eq!(
        the_refusal_of_the_load("g(x, rest*) {\n}\nx := g(1,)"),
        "Blank parameter\n     Specifically: g(1,)"
    );
    // The name that is not a function is refused before the blank.
    assert_eq!(
        the_refusal_of_the_load("x := zzz(,)"),
        "Call to nonexistent function.\n     Specifically: zzz(,)"
    );
}

/// The list of the arguments of a method of the v1 that ends with a blank is
/// refused at the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the `o.Say(1,)` with "Blank parameter", and the name of it is the
/// text of the call, from the dot. The number of the arguments of a method is
/// not checked at the load: the `o.Say(1, 2)` is accepted, and the method
/// that takes one argument runs with the one that is given.
#[test]
fn the_blank_parameter_of_a_method_of_the_v1_is_refused() {
    let script = "class C {\n    Say(a) {\n        return \"hi\"\n    }\n}\no := new C\n";
    assert_eq!(
        the_refusal_of_the_load(&format!("{script}x := o.Say(1,)")),
        "Blank parameter\n     Specifically: .Say(1,)"
    );
    assert_eq!(
        the_refusal_of_the_load(&format!("{script}x := o.Say(,)")),
        "Blank parameter\n     Specifically: .Say(,)"
    );
    // The number of the arguments of a method is not checked at the load.
    let report = run(&format!("{script}x := o.Say(1, 2)\nFileAppend, %x%, *"));
    assert!(report.ok);
    assert_eq!(report.output, vec!["hi".to_string()]);
}

/// A function of the v1 is not a command.
///
/// Measured on the binary of v1.1.37.02: the command that is
/// written with the name of a function is a line that holds no action, and
/// the load refuses it with the text of the line.
#[test]
fn a_function_of_the_v1_is_not_a_command() {
    let error = ahk::parse_with("StrLen \"abc\"", dialect::v1())
        .expect_err("the function is not a command");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: StrLen \"abc\""
    );

    let error =
        ahk::parse_with("InStr \"abc\"", dialect::v1()).expect_err("the function is not a command");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: InStr \"abc\""
    );

    // The function of the script is not a command either.
    let error = ahk::parse_with("f(a) {\n}\nf \"abc\"", dialect::v1())
        .expect_err("the function is not a command");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: f \"abc\""
    );
}

/// The `ErrorLevel` of the v1 is the global variable of the script.
///
/// Measured on the binary of v1.1.37.02: it is zero when the
/// script begins, and a script may write it -- with any value, and with the
/// operators of the v1. The `StringGetPos` writes zero when it finds the
/// text and one when it does not, and the `StringReplace` writes the number
/// of the replacements when the parameter says "useerrorlevel" and zero when
/// it does not. The write of a function is a local one, and the machine
/// writes the global.
#[test]
fn the_error_level_of_the_v1_is_the_global_variable_of_the_script() {
    // The value that the name has when nothing wrote it.
    let report = run("x := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The name has a value, and the v1 says so.
    let report = run("x := IsSet(ErrorLevel)");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // A script may write it.
    let report = run("ErrorLevel := 5\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    // The operators of it are the ones of the v1.
    let report = run("ErrorLevel := 5\nErrorLevel += 3\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("8".into())));

    let report = run("ErrorLevel := 5\nErrorLevel -= 3\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // The value that is written is kept as it is.
    let report = run("ErrorLevel := \"abc\"\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("abc".into()))
    );

    // Measured on AutoHotkey v1.1.37.02: `ErrorLevel` is a built-in global
    // variable accessible inside functions without `global`; writing it inside
    // a function updates the script's single global `ErrorLevel`.
    let report =
        run("f() {\n    ErrorLevel := 5\n    return ErrorLevel\n}\nx := f()\ny := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));

    // The `StringGetPos` writes it.
    let report = run("text := \"banana\"\nStringGetPos, pos, text, nan\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("text := \"banana\"\nStringGetPos, pos, text, zzz\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The `StringReplace` writes the number of the replacements when the
    // parameter says "useerrorlevel", and zero when it does not.
    let report =
        run("text := \"banana\"\nStringReplace, out, text, a, b, UseErrorLevel\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("3".into())));

    let report = run("text := \"banana\"\nStringReplace, out, text, a, b, All\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The `StrReplace` does not write it.
    let report = run("x := StrReplace(\"abcabc\", \"abc\", \"X\")\ny := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("0".into())));
}

/// The file commands of the v1 write the `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend` is
/// one when there was a problem and zero otherwise, and the `FileCopy`, the
/// `FileDelete`, the `FileMove`, the `FileRead` and the `FileSetTime` are
/// the number of the files that failed.
#[test]
fn the_file_commands_of_the_v1_write_the_error_level() {
    // The command that works writes zero.
    let report = run("ErrorLevel := 5\nFileAppend, hello, *\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("ErrorLevel := 5\nFileCopy, a, b\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("ErrorLevel := 5\nFileDelete, a\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("ErrorLevel := 5\nFileMove, a, b\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The file that is not there is a failure of the command: the
    // `ErrorLevel` is one, and the command goes on.
    let report = run("ErrorLevel := 5\nFileDelete, nothere.txt\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The commands of the files of the v1 go on when the machine cannot do the
/// thing.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the file
/// that is not there is not a failure of the script: the `ErrorLevel` is one,
/// the script goes on, and the variable of the caller is empty.
#[test]
fn the_commands_of_the_files_of_the_v1_go_on_when_the_machine_cannot() {
    for command in ["FileGetSize", "FileGetTime", "FileGetAttrib", "FileRead"] {
        let script =
            format!("out := \"before\"\n{command}, out, nothere.txt\nx := ErrorLevel\ny := out");
        let report = run(&script);
        assert!(report.ok, "{}: {:?}", command, report.error);
        assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())), "{command}");
        assert_eq!(
            report.variables.get("y"),
            Some(&Value::Text("".into())),
            "{command}"
        );
    }
}

/// The size of a file of the v1 has the units of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the units
/// are the bytes -- the "B" and the nothing --, the kilobytes -- the "K" --
/// and the megabytes -- the "M". The size is rounded down.
#[test]
fn the_size_of_a_file_of_the_v1_has_the_units_of_the_v1() {
    for (unit, size) in [("", 5), ("B", 5), ("K", 0), ("M", 0)] {
        let script = format!("FileGetSize, out, a.txt, {unit}\nx := out");
        let report = run(&script);
        assert!(report.ok, "{}: {:?}", unit, report.error);
        assert_eq!(
            report.variables.get("x"),
            Some(&Value::Text(size.to_string().into())),
            "{unit}"
        );
    }

    // The unit that the v1 does not know is refused when the script loads.
    assert_eq!(
        the_refusal_of_the_load("FileGetSize, out, a.txt, X\n"),
        "Parameter #3 invalid.\n     Specifically: X"
    );
}

/// The name of the file of the commands of the files of the v1 may be left
/// out.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the file
/// of the loop that runs is the one that is used, and there is no file at all
/// outside of a loop: the `ErrorLevel` is one and the script goes on.
#[test]
fn the_name_of_the_file_of_the_commands_of_the_v1_may_be_left_out() {
    let report = run("FileGetSize, out\nx := ErrorLevel\ny := out");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The file of the loop that runs is the one that is used.
    let report = run("Loop, *.txt\n{\n  FileGetSize, out\n  x := out\n}\nz := x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("z"), Some(&Value::Text("5".into())));

    // The `FileSetTime` of the v1 takes the name of the file too, and it may
    // be left out as well.
    let report = run("FileSetTime, 20260101000000\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The source of the file commands of the v1 may be a pattern.
///
/// Measured on the binary of v1.1.37.02: the `FileCopy`, the
/// `FileMove` and the `FileDelete` take a pattern, and they do the thing to
/// every file that matches it -- the copy and the move into the folder of
/// the destination, with the name of the file. The `ErrorLevel` is the
/// number of the files that failed, and the v1 goes on.
#[test]
fn the_file_commands_of_the_v1_take_a_pattern() {
    // The copy of a pattern puts every file that matches it into the folder
    // of the destination.
    let (report, calls) = run_and_the_calls("FileCopy, *.txt, folder");
    assert!(report.ok);
    assert_eq!(
        calls,
        vec![
            "list_files *.txt",
            "copy_file C:\\work\\a.txt folder/a.txt false",
            "copy_file C:\\work\\b.txt folder/b.txt false",
        ]
    );
    assert_eq!(
        report.variables.get("errorlevel"),
        Some(&Value::Text("0".into()))
    );

    // The move of a pattern does the same, and the folder of the
    // destination may end with the separator already.
    let (report, calls) = run_and_the_calls("FileMove, *.txt, folder\\");
    assert!(report.ok);
    assert_eq!(
        calls,
        vec![
            "list_files *.txt",
            "move_file C:\\work\\a.txt folder\\a.txt false",
            "move_file C:\\work\\b.txt folder\\b.txt false",
        ]
    );

    // The delete of a pattern takes every file that matches it away.
    let (report, calls) = run_and_the_calls("FileDelete, *.txt");
    assert!(report.ok);
    assert_eq!(
        calls,
        vec![
            "list_files *.txt",
            "delete_file C:\\work\\a.txt",
            "delete_file C:\\work\\b.txt",
        ]
    );

    // The file that cannot be copied is counted, and the v1 goes on.
    let (report, calls) = run_and_the_calls("FileCopy, *.bin, folder\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(
        calls,
        vec![
            "list_files *.bin",
            "copy_file C:\\work\\nothere.bin folder/nothere.bin false"
        ]
    );
    assert_eq!(
        report.variables.get("errorlevel"),
        Some(&Value::Text("1".into()))
    );

    // The pattern that matches nothing is not a failure.
    let (report, calls) = run_and_the_calls("FileDelete, nothere*.txt\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(calls, vec!["list_files nothere*.txt"]);
    assert_eq!(
        report.variables.get("errorlevel"),
        Some(&Value::Text("0".into()))
    );
}

/// The source of the file commands whose folder cannot be read is not a
/// failure: the `ErrorLevel` is the number zero and the script goes on,
/// inside a `try` as well.
///
/// Measured on the binary of v1.1.37.02: `FileCopy`, `FileMove` and
/// `FileDelete` of a pattern under `SetFormat, Integer, H` leave "0x0".
#[test]
fn the_source_of_a_file_command_whose_folder_cannot_be_read_leaves_the_error_level_at_zero() {
    for command in [
        "FileCopy, unreadable\\a.txt, out",
        "FileMove, unreadable\\a.txt, out",
        "FileDelete, unreadable\\*.txt",
    ] {
        let script = format!(
            "SetFormat, Integer, H\n{command}\nSetFormat, Integer, D\nFileAppend, %ErrorLevel%, *"
        );
        let report = run(&script);
        assert!(report.ok, "{command}: {:?}", report.error);
        assert_eq!(report.output, vec!["0x0".to_string()], "{command}");
    }

    // Inside a `try` the commands do not throw.
    let report = run(
        "try {\n\
           FileCopy, unreadable\\a.txt, out\n\
           FileMove, unreadable\\a.txt, out\n\
           FileDelete, unreadable\\*.txt\n\
           FileAppend, ok, *\n\
         } catch e {\n\
           FileAppend, caught, *\n\
         }",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok".to_string()]);
}

/// The name of a function is not a value of the v1.
///
/// Measured on the binary of v1.1.37.02: `x := StrLen` is a
/// blank text, and so is the name of a function of the script and the name
/// of a command. The `Func` is the way that the v1 has a function as a
/// value.
#[test]
fn the_name_of_a_function_is_not_a_value_of_the_v1() {
    let report = run("x := StrLen");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    let report = run("f() {\n    return 1\n}\nx := f");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // A command of the v1 is not a value either.
    let report = run("x := MsgBox");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The name that is followed by a text is a concatenation, and the name
    // contributes nothing to it.
    let report = run("x := StrLen \"abc\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("abc".into())));
}

/// The `IsFunc` of the v1 takes a value and not a name.
///
/// Measured on the binary of v1.1.37.02: the value of the name
/// of a function is a blank text, and so `IsFunc(StrLen)` is zero. A command
/// of the v1 is not a function, and a reference to a function is a function.
#[test]
fn the_is_func_of_the_v1_takes_a_value() {
    let report = run("n := IsFunc(StrLen)");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("0".into())));

    // A command of the v1 is not a function.
    let report = run("n := IsFunc(\"MsgBox\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("0".into())));

    // The name that is a command and a function at the same time is a
    // function.
    let report = run("n := IsFunc(\"GetKeyState\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("2".into())));

    // A reference to a function is a function.
    let report = run("n := IsFunc(Func(\"StrLen\"))");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("2".into())));

    let report = run("f() {\n    return 1\n}\nn := IsFunc(Func(\"f\"))");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("1".into())));
}

/// The `Func` of the v1 is the reference to the function.
///
/// Measured on the binary of v1.1.37.02: the reference of a
/// built-in carries the name of it and the number of its parameters, and the
/// most parameters of a built-in that takes any number of them is ten
/// thousand. The name of a command is not a function, and the name of
/// nothing is the number zero.
#[test]
fn the_func_of_the_v1_is_the_reference_to_the_function() {
    let report = run("fn := Func(\"StrLen\")\nx := fn.Name");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("StrLen".into()))
    );

    let report = run("fn := Func(\"StrLen\")\nx := fn.IsBuiltIn");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("fn := Func(\"StrLen\")\nx := fn.MinParams");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("fn := Func(\"StrLen\")\nx := fn.MaxParams");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The built-in that takes any number of arguments.
    let report = run("fn := Func(\"Format\")\nx := fn.MaxParams");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("10000".into())));

    // The function of the script.
    let report = run("f(a, b) {\n}\nfn := Func(\"f\")\nx := fn.Name");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("f".into())));

    let report = run("f(a, b) {\n}\nfn := Func(\"f\")\nx := fn.IsBuiltIn");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("f(a, b) {\n}\nfn := Func(\"f\")\nx := fn.MinParams");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // The call of the reference.
    let report = run("fn := Func(\"StrLen\")\nx := fn.Call(\"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("3".into())));

    // The name of a command is not a function.
    let report = run("x := Func(\"MsgBox\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The name of nothing is the number zero.
    let report = run("x := Func(\"nothing\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The name that is a command and a function at the same time is a
    // function.
    let report = run("fn := Func(\"GetKeyState\")\nx := fn.IsBuiltIn");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("fn := Func(\"GetKeyState\")\nx := fn.MinParams");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `ClipWait` of the v1 writes the `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` is
/// one when the wait expires and zero when the clipboard has data -- the
/// other way round from the answer of the v2.
#[test]
fn the_clip_wait_of_the_v1_writes_the_error_level() {
    // The clipboard has nothing: the wait expires.
    let report = run("ErrorLevel := 5\nClipWait, 0.05\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The clipboard has data: the wait is over at once.
    let report = run_with_the_clipboard(
        "ErrorLevel := 5\nClipWait, 0.05\nx := ErrorLevel",
        "the data of the clipboard",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The `Run` of the v1 writes the `ErrorLevel` when the options say it.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` is
/// not touched, unless the options say "useerrorlevel": then it is zero when
/// the program starts, and the word "ERROR" when it does not. The option
/// says it when the word is in it, in any case, and wherever it is in it.
#[test]
fn the_run_of_the_v1_writes_the_error_level() {
    // The program starts: the `ErrorLevel` is zero.
    let report = run("ErrorLevel := 5\nRun, program.exe, , UseErrorLevel\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The word of the option is in the options in any case.
    let report = run("ErrorLevel := 5\nRun, program.exe, , xUseErrorLevel\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // Without the option the `ErrorLevel` is not touched.
    let report = run("ErrorLevel := 5\nRun, program.exe\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    // The program does not start: the `ErrorLevel` is the word that says it,
    // and the script goes on -- measured on the binary of v1.1.37.02, the
    // `Run` with "useerrorlevel" that could not start the program does not
    // throw and does not stop the script.
    let report = run("ErrorLevel := 5\nRun, nothere.exe, , UseErrorLevel\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("ERROR".into())));
}

/// The `RunWait` of the v1 writes the code of the program in the
/// `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the `RunWait` is a
/// command of the v1, and the code of the program that ran is the
/// `ErrorLevel`, and the word "ERROR" is the one of a program that did not
/// start.
#[test]
fn the_run_wait_of_the_v1_writes_the_error_level() {
    let report = run("ErrorLevel := 5\nRunWait, program.exe\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("7".into())));

    let report = run("ErrorLevel := 5\nRunWait, nothere.exe, , UseErrorLevel\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("ERROR".into())));
}

/// The `Run` of the v1 does not wait for the program, and the pid of the
/// process goes into the variable of the caller.
///
/// Measured on the binary of v1.1.37.02: the `Run` starts the
/// program and goes on -- the script ends while the program runs -- and the
/// pid of the process goes into the fourth parameter of the command. The
/// program that does not start is the same failure of the `RunWait`.
#[test]
fn the_run_of_the_v1_writes_the_pid() {
    let report = run("Run, program.exe, , , pid\nx := pid");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("4242".into())));

    // The `ErrorLevel` is not touched: the `Run` does not wait, and it has no
    // code to write.
    let report = run("ErrorLevel := 5\nRun, program.exe\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    // The program that does not start stops the script, with the message that
    // the v1 gives: the action and the params between angle brackets, and the
    // reason of the machine after "Specifically:".
    let report = run("Run, nothere.exe, , , pid");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Failed attempt to launch program or document:\nAction: <nothere.exe>\nParams: <>\n     Specifically: this fake has no processes")
    );
}

/// The `RunWait` of the v1 waits for the program, and the pid of the process
/// goes into the variable of the caller.
///
/// Measured on the binary of v1.1.37.02: the `RunWait` waits
/// for the program and writes the pid of it into the fourth parameter of the
/// command.
#[test]
fn the_run_wait_of_the_v1_writes_the_pid() {
    let report = run("RunWait, program.exe, , , pid\nx := pid");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("4242".into())));
    assert_eq!(
        report.variables.get("errorlevel"),
        Some(&Value::Text("7".into()))
    );
}

/// The `DllCall` of the v1 writes the code of the failure in the
/// `ErrorLevel`.
///
/// Measured on the binary of v1.1.37.02: the `ErrorLevel` is
/// zero when the call works, and the code of the failure when it does not --
/// the minus two when the call itself is not valid, the minus three when the
/// library is not there and the minus four when the function is not in it.
///
/// Measured on the binary of v1.1.37.02 (the probe of the measurement):
/// the v1 goes on when the call fails: the answer of the call is the empty
/// text, the `ErrorLevel` is the code of the failure, and the script does
/// not stop.
#[test]
fn the_dll_call_of_the_v1_writes_the_code_of_the_failure() {
    // The call that works leaves the `ErrorLevel` at zero.
    let report = run("x := DllCall(\"kernel32\\Sleep\", \"Int\", 1)\ny := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("7".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("0".into())));

    // The library that is not there is the minus three, and the script goes
    // on.
    let report = run("x := DllCall(\"nolibrary\\Sleep\", \"Int\", 1)\ny := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("-3".into())));

    // The function that is not in the library is the minus four, and the
    // script goes on.
    let report = run("x := DllCall(\"kernel32\\nofunction\", \"Int\", 1)\ny := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("-4".into())));

    // The call that is not valid is the minus two, and the script goes on.
    let report = run("x := DllCall(\"kernel32\\Sleep\", \"NoSuchType\", 1)\ny := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("-2".into())));
}

/// The native call that takes the address of a variable writes into the
/// variable of the caller, when the variable is a `ByRef` parameter.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("user32\GetWindowThreadProcessId", "UPtr", hwnd, "UInt*", w)` of
/// a `f(ByRef w)` writes into the variable of the caller -- the width of the
/// caller is the pid of the process after the call. The parameter that is not
/// `ByRef` keeps the write in the copy of it, and the variable of the caller
/// keeps the value that it had.
#[test]
fn the_native_call_writes_into_the_variable_of_the_caller_of_a_by_ref_parameter() {
    // The parameter is an alias of the variable of the caller.
    let report = run(
        "Inner(ByRef w) {\n   w := 0\n   DllCall(\"f\", \"Int64*\", w)\n}\n\
         Outer(ByRef Width) {\n   Inner(Width)\n}\n\
         Width := 0\nOuter(Width)\nafter := Width",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("42".to_string())
    );

    // The parameter is a copy: the write stays in the copy.
    let report = run(
        "InnerCopy(w) {\n   w := 0\n   DllCall(\"f\", \"Int64*\", w)\n}\n\
         OuterCopy(ByRef Width) {\n   InnerCopy(Width)\n}\n\
         Width := 0\nOuterCopy(Width)\nafter := Width",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("0".to_string())
    );
}

/// The native call that takes a variable of a text writes into it.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", CurrencyStr, "Int", Size)` of a script
/// leaves the currency in `CurrencyStr`, and the buffer of the variable is
/// the one that the machine writes into.
#[test]
fn the_native_call_writes_into_the_variable_of_a_text() {
    let report = run(
        "VarSetCapacity(CurrencyStr, 100)\n\
         DllCall(\"f\", \"Str\", CurrencyStr)\n\
         after := CurrencyStr",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("the text of the machine".to_string())
    );
}

/// The target of a native call of the v1 may be a variable.
///
/// Measured on the binary of the v1.1.37.02: the `DllCall(fn, "Str",
/// "Test")` of a script whose `fn` holds the name of the function answers
/// the answer of the call, and the tree refused it with "Expected a String
/// but got a VarRef.".
#[test]
fn the_target_of_a_native_call_of_the_v1_may_be_a_variable() {
    let report = run("fn := \"f\"\nr := DllCall(fn, \"Str\", \"Test\")\nafter := r");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("7".to_string())
    );
}

/// The base of an instance is the class of it, and the statics of the
/// classes of the chain are statics of the class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `This.Base.X` of a
/// method of a class that extends another is the `Static X` of the class
/// that it extends, and the `This.X` of it is the same. The `Static Y` of
/// the class itself is read the same way.
#[test]
fn the_base_of_an_instance_is_the_class_of_it() {
    let report = run(
        "Class A {\n  Static X := \"A-static\"\n}\n\
         Class B extends A {\n  Static Y := \"B-static\"\n  __New() {\n    \
         global after\n    a := This.Base.X\n    b := This.Base.Y\n    c := This.X\n    \
         d := This.Y\n    after := a \"|\" b \"|\" c \"|\" d\n  }\n}\n\
         instance := new B",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("A-static|B-static|A-static|B-static".to_string())
    );
}

/// The native call that takes a variable with content goes on.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("kernel32\lstrlenA", "Str", s)` of a script whose `s` holds
/// "hello" answers one -- the length of the ANSI text of the buffer of the
/// variable -- and the call is not refused. The variable that has content
/// of its own is not the one that needs a `VarSetCapacity`.
#[test]
fn the_native_call_that_takes_a_variable_with_content_goes_on() {
    let report = run("s := \"hello\"\nDllCall(\"f\", \"Str\", s)\nafter := s");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("the t".to_string())
    );
}

/// The native call that writes into a variable of a text needs a buffer of
/// its own.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", CurrencyStr, "Int", Size)` of a script whose
/// `CurrencyStr` had no `VarSetCapacity` before it is a critical error:
/// "This DllCall requires a prior VarSetCapacity.".
#[test]
fn the_native_call_that_writes_into_a_variable_needs_a_capacity() {
    let report = run("DllCall(\"f\", \"Str\", CurrencyStr)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This DllCall requires a prior VarSetCapacity.")
    );
}

/// The native call that writes into a variable goes, even when the text
/// does not fit in the room of the variable.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", CurrencyStr, "Int", Size)` of a script whose
/// `VarSetCapacity(CurrencyStr, 10)` came before it goes. The v2 refuses a
/// text that is not terminated inside the buffer of the variable with
/// "String not null-terminated.", and the v1 does not refuse it.
#[test]
fn the_native_call_that_writes_into_a_variable_goes_with_a_small_room() {
    let report = run(
        "VarSetCapacity(CurrencyStr, 10)\nDllCall(\"f\", \"Str\", CurrencyStr)\nafter := CurrencyStr",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.notes.is_empty(), "{:?}", report.notes);
    // The length of the variable is the room of its buffer, and the text is
    // the text that fits in the room: the room is of ten bytes, and the text
    // of the v1 is of two bytes a character.
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("the t".to_string())
    );
}

/// The `VarSetCapacity` of the v1 fills the buffer of the variable, and the
/// variable holds the text of it.
///
/// Measured on the binary of v1.1.37.02: the `VarSetCapacity(x, 10, 65)` of
/// a script leaves a variable of five characters -- the capacity is in bytes
/// and the text of the v1 is of two bytes a character -- and the
/// `VarSetCapacity(x, 10)` leaves a variable of no character.
#[test]
fn the_var_set_capacity_of_the_v1_fills_the_variable() {
    let report = run("VarSetCapacity(x, 10, 65)\ny := StrLen(x)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));
    let report = run("VarSetCapacity(x, 10)\ny := StrLen(x)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("0".into())));
}

/// A capacity of the v1 that is negative and is not minus one is a failure
/// of the machine.
///
/// Measured on the binary of v1.1.37.02: the `VarSetCapacity(x, -5)` of a
/// script is a runtime error: "Out of memory.".
#[test]
fn a_negative_capacity_that_is_not_minus_one_is_a_failure() {
    let report = run("VarSetCapacity(x, -5)");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Out of memory."));
}

/// A capacity of the v1 that is minus one frees the buffer, and the answer
/// of it is zero.
///
/// Measured on the binary of v1.1.37.02: the `VarSetCapacity(x, -1)` of a
/// script answers zero and does not fail.
#[test]
fn a_capacity_of_minus_one_frees_the_buffer() {
    let report = run("a := VarSetCapacity(x, -1)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("0".into())));
}

/// The native call that writes into a variable of the v1 keeps the length
/// of it.
///
/// Measured on the binary of v1.1.37.02: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", x, "Int", 10)` of a script whose `x` had a
/// room of six characters leaves a variable of six characters, and the text
/// in it is the text that fits in the room.
#[test]
fn the_native_call_that_writes_into_a_variable_keeps_the_length() {
    let report = run(
        "VarSetCapacity(x, 12, 65)\nDllCall(\"f\", \"Str\", x)\ny := StrLen(x)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
    assert_eq!(
        report.variables.get("x").map(|value| value.to_text()),
        Some("the te".to_string())
    );
}

/// The chain of the aliases ends at the variable that the script named.
///
/// Measured on the binary of v1.1.37.02: the
/// `Gdip_GetImageDimension(pBitmap, ByRef w, ByRef h)` of a script of the v1
/// Viewer is called by a `Gdip_GetImageDimensions(pBitmap, ByRef Width, ByRef
/// Height)`, which is called by a `trGdip_GetImageDimensions(pBitmap, ByRef W,
/// ByRef H)`: the value of the `w` is the value of the variable of the caller
/// of the three, and the native call writes into it.
#[test]
fn the_chain_of_the_aliases_ends_at_the_variable_of_the_caller() {
    let report = run(
        "Third(ByRef w) {\n   w := 0\n   DllCall(\"f\", \"Int64*\", w)\n}\n\
         Second(ByRef Width) {\n   Third(Width)\n}\n\
         First(ByRef W) {\n   Second(W)\n}\n\
         Width := 0\nFirst(Width)\nafter := Width",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("42".to_string())
    );
}

/// The address of a variable of the v1 belongs to that variable, and to
/// nothing else.
///
/// The `&var` of the v1 is the address of the memory of the variable: two
/// variables have two addresses, even when they hold the same text, and
/// the machine that writes into the memory of one of them leaves the
/// other with what it had.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `&a` and the `&b`
/// of two variables that hold the same text are two addresses -- the
/// `same := (&a == &b)` of the script answers zero. The tree gave the two
/// variables the address of the text that they held, and the text is the
/// memory of every variable that holds it.
///
/// The case is of a function: the variable of the scope of a function is
/// the one that the item is about.
#[test]
fn the_address_of_a_variable_of_the_v1_belongs_to_that_variable() {
    let report = run(
        "theLocal() {\n   global out\n   a := \"hello\"\n   b := \"hello\"\n\
         same := (&a == &b)\n   out := same\n}\n\
         theLocal()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("0".to_string())
    );
}

/// The address of a variable of the script belongs to it as well.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `&a` and the `&b`
/// of two variables of the scope of the script that hold the same text are
/// two addresses, and the answer of the `same := (&a == &b)` is zero.
#[test]
fn the_address_of_a_variable_of_the_script_belongs_to_that_variable() {
    let report = run("a := \"hello\"\nb := \"hello\"\nsame := (&a == &b)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("same").map(|value| value.to_text()),
        Some("0".to_string())
    );
}

/// A member that a value does not have is a blank text of the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// refuse a member that is not there, and the answer is a blank text -- the
/// property of an object that does not have it, and the property of a value
/// that is not an object.
#[test]
fn a_member_that_is_not_there_is_a_blank_text_of_the_v1() {
    let report = run("o := {}\ny := o.nothing");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("o := {}\ny := o.nothing()");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // A value that is not an object.
    let report = run("x := 5\ny := x.nothing");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("x := 5\ny := x.nothing()");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The item of an object.
    let report = run("o := {}\ny := o[\"a\"]");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The property that is there is still there.
    let report = run("o := {a: 1}\ny := o.a");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("1".into())));
}

/// The text of an object of the v1 is the empty text.
///
/// Measured on the binary of v1.1.37.02: `Object()` is a
/// blank text, and the concatenation of an object and of "a" is "a".
#[test]
fn the_text_of_an_object_of_the_v1_is_the_empty_text() {
    let report = run("x := Object() . \"a\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("a".into())));

    let report = run("x := \"a\" . Object()");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("a".into())));

    // The object of the `Func` is an object too.
    let report = run("x := Func(\"StrLen\") . \"a\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("a".into())));

    // The sum of an object and of a number is blank.
    let report = run("x := Object() + 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // A built-in that wants a text takes the empty text of the object.
    let report = run("x := StrLen(Object())");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("x := InStr(Object(), \"a\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The `global` of a built-in variable is refused by the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 refuses it at
/// the load -- "Built-in variables must not be declared.\n     Specifically:
/// ErrorLevel" -- and the v2 allows it: the global names the built-in
/// variable of the dialect and not a variable of the script.
#[test]
fn the_global_of_a_built_in_variable_is_refused_by_the_v1() {
    // Every built-in variable of the v1 is refused, and the refusal names
    // it. Three of the variables of the v1 have a name that the v1 spells
    // without the prefix -- the `Clipboard`, the `ComSpec` and the
    // `ProgramFiles` -- and the `ErrorLevel` has no prefix at all.
    for name in [
        "ErrorLevel",
        "A_Clipboard",
        "Clipboard",
        "A_ComSpec",
        "ComSpec",
        "A_ProgramFiles",
        "ProgramFiles",
        "A_Cursor",
        "A_ScriptDir",
    ] {
        let error = ahk::parse_with(&format!("global {name}\nx := 1"), dialect::v1())
            .expect_err("the built-in variable may not be declared");
        assert_eq!(
            error.message,
            format!("Built-in variables must not be declared.\n     Specifically: {name}")
        );
    }

    // A name that the v1 spells without the prefix and that is not one of
    // those four is a variable of the script: the v1 reads it through the
    // environment, and the environment of the machine has no `Cursor` of
    // its own.
    for name in ["Cursor", "Temp", "Desktop", "AhkPath"] {
        let report = run(&format!("global {name}\nx := 1"));
        assert!(report.ok, "the v1 accepts the global of {name}");
    }

    // The `A_Args` is a variable of the script: the interpreter creates it
    // at the load, and the v1 does not refuse it.
    let report = run("global A_Args\nx := 1");
    assert!(report.ok);

    // The names that the v1 does not have as variables are not refused
    // either: the five of them are directives of the v1 and the
    // `A_TrayMenu` is a variable of the v2.
    for name in [
        "A_AllowMainWindow",
        "A_HotkeyInterval",
        "A_HotkeyModifierTimeout",
        "A_MaxHotkeysPerInterval",
        "A_MenuMaskKey",
        "A_TrayMenu",
    ] {
        let report = run(&format!("global {name}\nx := 1"));
        assert!(report.ok, "the v1 accepts the global of {name}");
    }

    // The global of a variable of the script is fine.
    let report = run("global x\nx := 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The global of a built-in function is fine too: the name is not a
    // variable.
    let report = run("global StrLen\nx := 1");
    assert!(report.ok);
}

/// The `new` of the v1 makes an instance of a class of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `new` makes an instance, the `__Init` of the class runs before the
/// `__New`, and the arguments of the `new` are the ones of the `__New`.
#[test]
fn the_new_of_the_v1_makes_an_instance() {
    // The `__Init` of the script runs, and the `this` of it is the instance.
    let report =
        run("class C {\n    __Init() {\n        this.x := 1\n    }\n}\no := new C\nx := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The `__New` of the script runs too.
    let report =
        run("class C {\n    __New() {\n        this.x := 2\n    }\n}\no := new C\nx := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // The arguments of the `new` are the ones of the `__New`.
    let report =
        run("class C {\n    __New(a) {\n        this.x := a\n    }\n}\no := new C(5)\nx := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    // The `__Init` takes no arguments: the `new` gives its arguments to the
    // `__New` and to nothing else.
    let report =
        run("class C {\n    __Init(a) {\n        this.x := a\n    }\n}\no := new C(5)\nx := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The instance variables of the class are assigned when the instance is
    // made.
    let report = run("class C {\n    x := 5\n}\no := new C\nx := o.x");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    // The new of a class that is not there is the empty text, and the v1
    // does not fail.
    let report = run("o := new Nothing\nx := o");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The word `new` is not reserved: it is a variable of the script when no
    // name follows it.
    let report = run("new := 5\nx := new");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
}

/// The `new` of the v1 takes the path of the class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// of the class may be followed by the name of the class that it holds: the
/// `new C.D` is an instance of D, and the `new o.D` is an instance of the
/// class that the instance holds, and the `new this.D` is an instance of the
/// class that the instance of the method holds.
#[test]
fn the_new_of_the_v1_takes_the_path_of_the_class() {
    // The `new C.D` is an instance of the class that C holds.
    let report =
        run("class C {\n    class D {\n    }\n}\no := new C.D\nx := o.__Class\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["C.D".to_string()]);

    // The `new o.D` is an instance of the class that the instance holds.
    let report = run(
        "class C {\n    class D {\n    }\n}\no := new C\np := new o.D\nx := p.__Class\nFileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["C.D".to_string()]);

    // The `new this.D` is an instance of the class that the instance of the
    // method holds.
    let report = run(
        "class C {\n    class D {\n    }\n    M() {\n        return new this.D\n    }\n}\no := new C\np := o.M()\nx := p.__Class\nFileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["C.D".to_string()]);

    // The path may be longer than one name.
    let report = run(
        "class C {\n    class D {\n        class E {\n        }\n    }\n}\no := new C.D.E\nx := o.__Class\nFileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["C.D.E".to_string()]);

    // The methods and the properties of the class that is held are there.
    let report = run(
        "class C {\n    class D {\n        M() {\n            return 7\n        }\n        x := 5\n    }\n}\no := new C.D\ny := o.M()\nz := o.x\nFileAppend, %y% %z%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["7 5".to_string()]);

    // The class that is not there is the empty text, and the v1 does not
    // fail.
    let report = run("class C {\n}\no := new C.D\nx := o");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The name that is not there is the empty text too.
    let report = run("o := new Nothing.D\nx := o");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The class without a name inside a class is read, and the class that
    // holds it does not own it.
    let report = run("class C {\n    class {\n    }\n}\no := new C\nx := o");
    assert!(report.ok);
    assert!(report.variables.contains_key("x"));

    // The class that a class holds is a member of the instance of it too.
    let report = run(
        "class C {\n    class D {\n    }\n}\no := new C\nx := o.D\ny := x.__Class\nFileAppend, %y%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["C.D".to_string()]);

    // The class of the v1 has no `Call`, and the call of it makes nothing.
    let report = run("class C {\n}\no := C.Call()\nx := o");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // The call of the class that a class holds makes nothing too.
    let report = run("class C {\n    class D {\n    }\n}\no := C.D()\nx := o");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

/// The class of an instance of the v1 is the name of the class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `__Class` of the v1 is a property of an object, and a value that is not
/// an object has none.
#[test]
fn the_class_of_the_instance_of_the_v1_is_the_name_of_the_class() {
    let report = run("class C {\n}\no := new C\nx := o.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("C".into())));

    // The class of a class that extends another is the name of it.
    let report = run("class C {\n}\nclass D extends C {\n}\no := new D\nx := o.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("D".into())));

    // The class of the class is the name of it too.
    let report = run("class C {\n}\nx := C.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("C".into())));

    // A value that is not an object has no class: the answer is the empty
    // text.
    let report = run("x := 5\ny := x.__Class");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// The method of the class object of the v1 runs, and the `this` of it is
/// the class object.
///
/// Measured on the binary of AutoHotkey v1.1.37.02. The v2
/// refuses it: "This value of type \"Class\" has no method named \"Say\".".
#[test]
fn the_method_of_the_class_object_of_the_v1_runs() {
    let report = run("class C {\n    Say() {\n        return \"hi\"\n    }\n}\nx := C.Say()");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("hi".into())));

    // The `this` of the method is the class object.
    let report = run("class C {\n    Say() {\n        return this.__Class\n    }\n}\nx := C.Say()");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("C".into())));
}

/// The call of a method of the v1 does not check the number of the
/// arguments.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// method runs only when the call gives a value to every parameter that has
/// no default, and the answer of a call that does not run is the empty text.
#[test]
fn the_call_of_a_method_of_the_v1_does_not_check_the_arity() {
    // The method does not run when a parameter has no value.
    let report =
        run("class C {\n    Say(a) {\n        return \"hi\"\n    }\n}\no := new C\nx := o.Say()");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));

    // A parameter that has a default is fine.
    let report = run(
        "class C {\n    Say(a = 5) {\n        return \"hi\"\n    }\n}\no := new C\nx := o.Say()",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("hi".into())));

    // The arguments that the method does not want are ignored.
    let report = run(
        "class C {\n    Say() {\n        return \"hi\"\n    }\n}\no := new C\nx := o.Say(1, 2)",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("hi".into())));
}

/// The `base` of the v1 is the base of the class where the method was
/// defined.
///
/// Measured on the binary of AutoHotkey v1.1.37.02.
#[test]
fn the_base_of_the_v1_is_the_base_of_the_class() {
    let report = run(
        "class C {\n    Say() {\n        return \"hi\"\n    }\n}\nclass D extends C {\n    Say() {\n        return base.Say()\n    }\n}\no := new D\nx := o.Say()",
    );
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("hi".into())));
}

/// The math functions of the v1 take the text that holds a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: a text
/// that does not hold a number is the number zero for most of the functions
/// -- and the empty text for the `Abs`, the `Max`, the `Min` and the `Mod`.
/// The answer keeps the kind of the number, and the number that is outside
/// of the domain of the function is the empty text.
#[test]
fn the_math_functions_of_the_v1_take_the_text_that_holds_a_number() {
    // The answer keeps the kind of the number.
    let report = run("y := Abs(5)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("5".into())));

    let report = run("y := Abs(-2.5)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("2.500000".into())));
    assert_eq!(report.output, vec!["2.500000".to_string()]);

    // A text that does not hold a number is the empty text for the `Abs`.
    let report = run("y := Abs(\"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // It is the number zero for the others.
    let report = run("y := Ceil(\"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("0".into())));

    let report = run("y := Exp(\"abc\")\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.000000".to_string()]);

    // The whole numbers go up and down.
    let report = run("y := Ceil(2.5)");
    assert_eq!(report.variables.get("y"), Some(&Value::Text("3".into())));

    let report = run("y := Floor(2.5)");
    assert_eq!(report.variables.get("y"), Some(&Value::Text("2".into())));

    // A half is rounded away from the zero.
    let report = run("y := Round(5.5)");
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The digits of the second argument are the decimals of the answer.
    let report = run("y := Round(1.234, 2)");
    assert_eq!(report.variables.get("y"), Some(&Value::Text("1.23".into())));

    // The number that is outside of the domain is the empty text.
    let report = run("y := Ln(-2.5)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("y := Sqrt(-2.5)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("y := ASin(5)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The logarithm of the zero is the infinity of the C library.
    let report = run("y := Ln(0)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-1.#INF00".to_string()]);

    // The remainder of the division keeps the kind of the numbers.
    let report = run("y := Mod(5, 2)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("1".into())));

    let report = run("y := Mod(5.5, 2)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.500000".to_string()]);

    // The divisor of zero is the empty text.
    let report = run("y := Mod(5, 0)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The biggest and the smallest take any number of them.
    let report = run("y := Max(1, 9, 4)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("9".into())));

    let report = run("y := Min(1, 9, 4)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("1".into())));

    // A text that does not hold a number is the empty text for them too.
    let report = run("y := Max(5, \"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The number of the arguments is checked at the load.
    let error =
        ahk::parse_with("y := Abs()", dialect::v1()).expect_err("the function wants a number");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: Abs()"
    );
}

/// Every variable of the surface of the v1 is a variable that a script may
/// not declare as global.
///
/// The table of the surface is the list of the names of the v1, read out of
/// the binary, and every one of them is refused. The `A_Args` is the one
/// that is not: the interpreter creates it at the load, and it is a
/// variable of the script.
#[test]
fn every_variable_of_the_surface_of_the_v1_may_not_be_declared_global() {
    let surface = include_str!("../reference/ahk-v1.1.37.02.surface.tsv");
    let mut count = 0;
    for line in surface.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') || line.starts_with("kind") {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields[0] != "variable" {
            continue;
        }
        let name = fields[2];
        if name == "A_Args" {
            continue;
        }
        count += 1;
        let error = ahk::parse_with(&format!("global {name}\nx := 1"), dialect::v1())
            .expect_err("the built-in variable may not be declared");
        assert_eq!(
            error.message,
            format!("Built-in variables must not be declared.\n     Specifically: {name}"),
            "the v1 refuses the global of {name}"
        );
    }
    // The surface of the v1 carries 141 variables, and the `A_Args` is the
    // one that is not refused.
    assert_eq!(count, 140);
}

/// The math functions of the v1 read the number that the text starts with.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Ceil`,
/// the `Floor`, the `Round`, the `Exp`, the `Ln`, the `Log`, the `Sqrt`, the
/// `Sin`, the `Cos`, the `Tan`, the `ASin`, the `ACos` and the `ATan` want
/// the number that the text of the argument starts with -- "65abc" is 65 --
/// and the exponent does not need the point of the number: "1e3" is 1000.
#[test]
fn the_math_functions_of_the_v1_read_the_number_that_the_text_starts_with() {
    // The number that the text starts with is the number.
    let report = run("y := Ceil(\"65abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("65".into())));

    let report = run("y := Floor(\"007abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("7".into())));

    // The exponent of the number is part of it.
    let report = run("y := Ceil(\"1e3\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("1000".into())));

    let report = run("y := Log(\"1.5e2\")\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["2.176091".to_string()]);

    // The text that does not start with a number is the number zero.
    let report = run("y := Log(\"abc65\")\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-1.#INF00".to_string()]);

    // The hex of the v1 is a number.
    let report = run("y := Ceil(\"0x41\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("65".into())));
}

/// The `Abs`, the `Max`, the `Min` and the `Mod` of the v1 want a text that
/// is a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// of the argument has to be the number, and "65abc" is not a number at
/// all. The exponent needs the point of the number: "1.5e2" is 150 and
/// "1e2" is not a number.
#[test]
fn the_abs_and_the_max_of_the_v1_want_a_text_that_is_a_number() {
    // A text that is not a number is the empty text.
    let report = run("y := Abs(\"65abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("y := Max(\"65abc\", 1)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("y := Mod(\"65abc\", 2)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The exponent needs the point.
    let report = run("y := Abs(\"1.5e2\")\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["150.000000".to_string()]);

    let report = run("y := Abs(\"1e2\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// The `Chr` of the v1 takes the whole number that the text starts with.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the code is
/// the whole number that the text of the argument starts with, and it stops
/// at the point: "1e3" is one. A code that is zero, that is negative or
/// that is not a character is the empty text.
#[test]
fn the_chr_of_the_v1_takes_the_whole_number_that_the_text_starts_with() {
    // The text that holds a number is the number.
    let report = run("y := Chr(65)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("A".into())));

    let report = run("y := Chr(\"65\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("A".into())));

    // The number that the text starts with is the number.
    let report = run("y := Chr(\"65abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("A".into())));

    // The whole number stops at the point.
    let report = run("y := Chr(\"1e3\")");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("y"),
        Some(&Value::Text("\u{1}".into()))
    );

    // The hex of the v1 is a number.
    let report = run("y := Chr(\"0x41\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("A".into())));

    // A text that does not start with a number is the empty text.
    let report = run("y := Chr(\"abc\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The zero and the number that is negative are the empty text too.
    let report = run("y := Chr(0)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    let report = run("y := Chr(-1)");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

/// The text of a float of the v1 has seventeen digits.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// writes the number with seventeen digits and rounds that number to the
/// decimals of the format, and a half goes away from the zero.
#[test]
fn the_text_of_a_float_of_the_v1_has_seventeen_digits() {
    // The number of the v1 is a number of seventeen digits, and not the
    // number that the double holds.
    let report = run("y := Exp(65)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec!["16948892444103338000000000000.000000".to_string()]
    );

    // A half goes away from the zero, and not to the even number.
    let report = run("y := 0.125+0\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0.125000".to_string()]);

    let report = run("SetFormat, Float, 0.2\ny := 0.125+0\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0.13".to_string()]);

    // The exponent of the scientific notation has three digits.
    let report = run("SetFormat, Float, 0.6e\ny := Exp(30)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.068647e+013".to_string()]);
}

/// The whole number of the v1 that does not fit is the largest one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// keeps the whole numbers in sixty-four bits, and the number that is
/// written and does not fit is the largest of them.
#[test]
fn the_whole_number_of_the_v1_that_does_not_fit_is_the_largest_one() {
    let report = run("y := 100000000000000000000");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("y"),
        Some(&Value::Text("9223372036854775807".into()))
    );
}

/// The body of a class of the v1 has one set of names.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses a name that is declared twice in the body of a class, and it does
/// not care what the member is: a method and a variable with the same name
/// are a duplicate, and so are a static member and one that is not. The
/// refusal names the member that was written.
#[test]
fn the_body_of_a_class_of_the_v1_has_one_set_of_names() {
    // A method and a variable with the same name.
    let error = ahk::parse_with("class C\n{\n    x := 5\n    x() {\n    }\n}", dialect::v1())
        .expect_err("the name is declared twice");
    assert_eq!(
        error.message,
        "Duplicate declaration.\n     Specifically: x"
    );

    // A variable and a method with the same name.
    let error = ahk::parse_with("class C\n{\n    x() {\n    }\n    x := 5\n}", dialect::v1())
        .expect_err("the name is declared twice");
    assert_eq!(
        error.message,
        "Duplicate declaration.\n     Specifically: x"
    );

    // A static member and one that is not.
    let error = ahk::parse_with(
        "class C\n{\n    static x := 5\n    x() {\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the name is declared twice");
    assert_eq!(
        error.message,
        "Duplicate declaration.\n     Specifically: x"
    );

    // The case of the name does not count, and the name is the one that was
    // written.
    let error = ahk::parse_with("class C\n{\n    x := 5\n    X() {\n    }\n}", dialect::v1())
        .expect_err("the name is declared twice");
    assert_eq!(
        error.message,
        "Duplicate declaration.\n     Specifically: X"
    );

    // The `__Init` that has a property before it is refused, and the one
    // that has it after it is taken.
    let error = ahk::parse_with(
        "class C\n{\n    x := 5\n    __Init() {\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the init has a property");
    assert_eq!(
        error.message,
        "Duplicate declaration.\n     Specifically: __Init"
    );

    ahk::parse_with(
        "class C\n{\n    __Init() {\n    }\n    x := 5\n}",
        dialect::v1(),
    )
    .expect("the property that comes after the init is taken");
}

/// A class of the v1 that is declared twice is refused with its own words.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Duplicate class definition.\n     Specifically: C", and
/// the name is the one that was written.
#[test]
fn a_class_of_the_v1_that_is_declared_twice_is_refused_with_its_own_words() {
    let error = ahk::parse_with("class C\n{\n}\nclass C\n{\n}", dialect::v1())
        .expect_err("the class is declared twice");
    assert_eq!(
        error.message,
        "Duplicate class definition.\n     Specifically: C"
    );

    // The case of the name does not count.
    let error = ahk::parse_with("class C\n{\n}\nclass c\n{\n}", dialect::v1())
        .expect_err("the class is declared twice");
    assert_eq!(
        error.message,
        "Duplicate class definition.\n     Specifically: c"
    );

    // A class inside a class is refused the same way.
    let error = ahk::parse_with(
        "class C\n{\n    class D\n    {\n    }\n    class D\n    {\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the class is declared twice");
    assert_eq!(
        error.message,
        "Duplicate class definition.\n     Specifically: D"
    );
}

/// The parameter of the v1 that wants a number takes the number that the
/// text of it starts with.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not check the kind of the arguments -- the built-in of the v1 takes
/// the text that holds a number, and it does not fail -- and the number is
/// the one that the text starts with: `SubStr("abcdef", "2abc")` is "bcdef".
#[test]
fn the_parameter_of_the_v1_takes_the_number_that_the_text_starts_with() {
    let report = run("x := SubStr(\"abcdef\", \"2abc\")\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["bcdef".to_string()]);
}

/// The hex of the v1 is a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02:
/// `SubStr("abcdef", "0x2")` is "bcdef".
#[test]
fn the_hex_of_the_v1_is_a_number() {
    let report = run("x := SubStr(\"abcdef\", \"0x2\")\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["bcdef".to_string()]);
}

/// The place that is zero is the last character of the text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02:
/// `SubStr("abcdef", 0)` is "f".
#[test]
fn the_place_that_is_zero_is_the_last_character_of_the_text() {
    let report = run("x := SubStr(\"abcdef\", 0)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["f".to_string()]);
}

/// A place that is negative counts from the end of the text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02:
/// `SubStr("abcdef", -1)` is "ef" and `SubStr("abcdef", -2)` is "def": the v1
/// takes one character more than the v2 takes.
#[test]
fn a_place_that_is_negative_counts_from_the_end_of_the_text() {
    let report = run("x := SubStr(\"abcdef\", -1)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ef".to_string()]);

    let report = run("x := SubStr(\"abcdef\", -2)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["def".to_string()]);
}

/// The sense of the case of the v1 is the number that the text holds.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads the sense of the case as a number: "1" is the case that is sensitive
/// and "Off" is not, and the v2 refuses the text of it.
#[test]
fn the_sense_of_the_case_of_the_v1_is_the_number_that_the_text_holds() {
    let report = run("x := InStr(\"ABCdef\", \"cd\", \"1\")\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0".to_string()]);

    let report = run("x := InStr(\"ABCdef\", \"cd\", \"Off\")\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["3".to_string()]);
}

/// The needle that is empty is at the first character of the haystack.
///
/// Measured on the binary of AutoHotkey v1.1.37.02:
/// `InStr("abcdef", "")` is 1, and the v2 refuses it.
#[test]
fn the_needle_that_is_empty_is_at_the_first_character_of_the_haystack() {
    let report = run("x := InStr(\"abcdef\", \"\")\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The parameter of a command of the v1 that wants a number is an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Exit, 1+1` leaves the code at 2, and the documentation of the v1 says so:
/// "Numeric parameters accept a literal number or an expression".
#[test]
fn the_parameter_of_a_command_of_the_v1_that_wants_a_number_is_an_expression() {
    let report = run("Exit, 1+1");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(2));

    // The call of a function is an expression too.
    let report = run("Exit, StrLen(\"abcd\")");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(4));
}

/// The parameter of a command of the v1 reads the variable of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Random, x, n, n` leaves `x` at the value of `n`, and the `Exit, n` leaves
/// the code at it too.
#[test]
fn the_parameter_of_a_command_of_the_v1_reads_the_variable_of_the_script() {
    let report = run("n := 5\nRandom, x, n, n");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));

    let report = run("n := 5\nExit, n");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(5));
}

/// The parameter of a command of the v1 that is not an expression is zero.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Exit, 100abc` leaves the code at zero, and the `Exit, 1+` as well.
#[test]
fn the_parameter_of_a_command_of_the_v1_that_is_not_an_expression_is_zero() {
    let report = run("Exit, 1+");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(0));

    let report = run("Exit, 100abc");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(0));
}

/// The parameter of a command of the v1 that is a text is the number that the
/// text holds.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Exit, "3"` leaves the code at 3, and the `Exit, 0x10` leaves it at 16.
#[test]
fn the_parameter_of_a_command_of_the_v1_that_is_a_text_is_the_number_that_it_holds() {
    let report = run("Exit, \"3\"");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(3));

    let report = run("Exit, 0x10");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(16));
}

/// The `ExitApp` of the v1 is a command, and the code that the script
/// leaves is its parameter.
///
/// Measured on the binary of v1.1.37.02: the `ExitApp, 1` leaves the code
/// one, and the `ExitApp, 0x10` leaves the code sixteen.
#[test]
fn the_exit_app_of_the_v1_leaves_the_code_that_it_was_given() {
    let report = run("ExitApp, 1");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(1));

    let report = run("ExitApp, 0x10");
    assert!(report.ok);
    assert_eq!(report.exit_code, Some(16));
}

/// The class of the v1 has no static method.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Invalid class variable declaration.\n     Specifically:
/// __Init() {", and the text is the member, from the name to the brace that
/// opens the body.
#[test]
fn the_class_of_the_v1_has_no_static_method() {
    let error = ahk::parse_with("class C\n{\n    static __Init() {\n    }\n}", dialect::v1())
        .expect_err("the static method is refused");
    assert_eq!(
        error.message,
        "Invalid class variable declaration.\n     Specifically: __Init() {"
    );

    let error = ahk::parse_with(
        "class C\n{\n    static Say() {\n        return 1\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the static method is refused");
    assert_eq!(
        error.message,
        "Invalid class variable declaration.\n     Specifically: Say() {"
    );
}

/// The getter of the v1 that is on the same line as the name is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the getter
/// that is on the same line as the name is refused with "Not a valid method,
/// class or property definition.\n     Specifically: x { get => 1 }", and the
/// getter that is in a block with "Not a valid property
/// getter/setter.\n     Specifically: get => 1".
#[test]
fn the_getter_of_the_v1_that_is_on_the_same_line_as_the_name_is_refused() {
    let error = ahk::parse_with("class C\n{\n    x { get => 1 }\n}", dialect::v1())
        .expect_err("the getter is refused");
    assert_eq!(
        error.message,
        "Not a valid method, class or property definition.\n     Specifically: x { get => 1 }"
    );

    let error = ahk::parse_with(
        "class C\n{\n    x {\n        get => 1\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the getter is refused");
    assert_eq!(
        error.message,
        "Not a valid property getter/setter.\n     Specifically: get => 1"
    );
}

/// The name of a class of the v1 is the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the name of a class as the name of a variable: `C := 5` is accepted,
/// and the value of the name is the one that was written. The v2 refuses it
/// with "This Class cannot be used as an output variable.".
#[test]
fn the_name_of_a_class_of_the_v1_is_the_name_of_a_variable() {
    let report = run("class C\n{\n}\nC := 5\nFileAppend, %C%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);

    // The name of a class of the machine is a variable as well.
    let report = run("Abs := 5\nFileAppend, %Abs%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The call of a built-in of the v1 goes to the built-in.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// of a built-in is the name of a variable, and the call still goes to the
/// built-in: `Abs := 5` and then `Abs(3)` answers 3.
#[test]
fn the_call_of_a_built_in_of_the_v1_goes_to_the_built_in() {
    let report = run("Abs := 5\nx := Abs(3)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["3".to_string()]);
}

/// A class and a function of the v1 may carry the same name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the two, in either order: the call goes to the function and the
/// `new` goes to the class. The v2 refuses the second one with "This
/// function declaration conflicts with an existing Class.".
#[test]
fn a_class_and_a_function_of_the_v1_may_carry_the_same_name() {
    let report = run(
        "class C\n{\n    Say() {\n        return \"said\"\n    }\n}\nC() {\n    return 1\n}\n\
         x := C()\no := new C\ny := o.Say()\nFileAppend, %x% %y%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["1 said".to_string()]);

    // The function may come first.
    let report = run("C() {\n    return 1\n}\nclass C\n{\n}\nx := C()\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The function that is declared twice has the words of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Duplicate function definition.\n     Specifically: C()",
/// and the name is written the way the script spelled it and with the
/// parenthesis of the call.
#[test]
fn the_function_that_is_declared_twice_has_the_words_of_the_v1() {
    let error = ahk::parse_with(
        "C() {\n    return 1\n}\nC() {\n    return 2\n}",
        dialect::v1(),
    )
    .expect_err("the function is refused");
    assert_eq!(
        error.message,
        "Duplicate function definition.\n     Specifically: C()"
    );

    let error = ahk::parse_with(
        "Foo() {\n    return 1\n}\nfoo() {\n    return 2\n}",
        dialect::v1(),
    )
    .expect_err("the function is refused");
    assert_eq!(
        error.message,
        "Duplicate function definition.\n     Specifically: foo()"
    );
}

/// The `new` of the v1 reads the variable of the name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the class
/// of the v1 is a variable: `new v` makes an instance of the class that `v`
/// holds, and a name that holds another value makes nothing, and the v1 does
/// not fail.
#[test]
fn the_new_of_the_v1_reads_the_variable_of_the_name() {
    let report = run(
        "class C\n{\n    Say() {\n        return \"said\"\n    }\n}\nv := C\no := new v\n\
         x := o.Say()\nFileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["said".to_string()]);

    // The name that holds another value makes nothing, and the v1 does not
    // fail.
    let report = run("class C\n{\n}\nC := 5\no := new C\nFileAppend, [%o%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The `new` of the v1 is a statement of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: `new C`
/// makes an instance of the class and throws it away, and the v1 does not
/// fail when the name holds something else.
#[test]
fn the_new_of_the_v1_is_a_statement_of_its_own() {
    let report = run("class C\n{\n}\nnew C\nFileAppend, ok, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ok".to_string()]);

    let report = run("new Nope\nFileAppend, ok, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ok".to_string()]);
}

/// The name of a class of the v1 may be a word of the language.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the name of a class as it is written: the `class if` is a class, and
/// the `new if` makes an instance of it. The v2 refuses the name with "The
/// following reserved word must not be used as a class name.".
#[test]
fn the_name_of_a_class_of_the_v1_may_be_a_word_of_the_language() {
    let report = run(
        "class if\n{\n    Say() {\n        return \"said\"\n    }\n}\no := new if\nx := o.Say()\n\
         FileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["said".to_string()]);
}

/// The brace that opens a class of the v1 names the class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// names the text that comes after the word "class": the `class C { }` is a
/// "Missing \"{\"\n     Specifically: C { }", and the `class C` is a
/// "Missing \"{\"\n     Specifically: C". The v2 names the whole of the line.
#[test]
fn the_brace_that_opens_a_class_of_the_v1_names_the_class() {
    let error = ahk::parse_with("class C { }", dialect::v1())
        .expect_err("the brace of the class is refused");
    assert_eq!(error.message, "Missing \"{\"\n     Specifically: C { }");

    let error =
        ahk::parse_with("class C", dialect::v1()).expect_err("the brace of the class is refused");
    assert_eq!(error.message, "Missing \"{\"\n     Specifically: C");
}

/// The class of the v1 that is not closed names the class.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Missing \"}\"\n     Specifically: C", and the name of the
/// class is in it even when the file ends inside a method of it.
#[test]
fn the_class_of_the_v1_that_is_not_closed_names_the_class() {
    let error = ahk::parse_with("class C\n{\n", dialect::v1())
        .expect_err("the brace that closes the class is refused");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: C");

    let error = ahk::parse_with("class C\n{\n    Say() {\n", dialect::v1())
        .expect_err("the brace that closes the class is refused");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: C");
}

/// The word "class" alone holds no action of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: class", and the word is a variable when it is assigned.
#[test]
fn the_word_class_alone_holds_no_action_of_the_v1() {
    let error = ahk::parse_with("class", dialect::v1()).expect_err("the word alone is refused");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: class"
    );

    // The word is a variable when it is assigned.
    let report = run("class := 5\nFileAppend, %class%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The base of a class of the v1 is a class of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 has
/// no class types, and a base that is not a class of the script is refused
/// with "Unknown class.\n     Specifically: Object". The v2 takes the base of
/// a class type of the runtime.
#[test]
fn the_base_of_a_class_of_the_v1_is_a_class_of_the_script() {
    let error = ahk::parse_with("class C extends Object\n{\n}", dialect::v1())
        .expect_err("the base is refused");
    assert_eq!(error.message, "Unknown class.\n     Specifically: Object");

    // The base that is a class of the script is taken.
    let report = run("class A\n{\n}\nclass B extends A\n{\n}\nFileAppend, ok, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ok".to_string()]);
}

/// The function of the v1 does not see the scope of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: every
/// function of the v1 has its own scope: the name of the script is not
/// visible in the function, and only the `global` declaration makes it
/// visible. The v2 reads the scope of the script when the name is only read.
#[test]
fn the_function_of_the_v1_does_not_see_the_scope_of_the_script() {
    // The name of the script is not visible in the function.
    let report = run("x := 1\nf() {\n    return x\n}\nr := f()\nFileAppend, [%r%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The name that the function declares global is visible.
    let report =
        run("x := 1\nf() {\n    global x\n    return x\n}\nr := f()\nFileAppend, [%r%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    // The write of the function is its own, and the scope of the script is
    // not touched.
    let report = run("x := 1\nf() {\n    x := 2\n}\nf()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The function of the v1 does not share the scopes around the call.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// an outer call is not visible in the function that it calls, and the write
/// of it is in the scope of the function that runs.
#[test]
fn the_function_of_the_v1_does_not_share_the_scopes_around_the_call() {
    let report = run(
        "x := 5\ng() {\n    return x\n}\nf() {\n    local x := 1\n    return g()\n}\nr := f()\n\
         FileAppend, [%r%], *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The name of the v1 may begin with a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads a name that begins with a number: the "1C" is a name, the "class 1C"
/// is a class, the "1F()" is a function and the "f(1a)" is a function with a
/// parameter that is named "1a". The v2 refuses the script at the load.
#[test]
fn the_name_of_the_v1_may_begin_with_a_number() {
    // The class whose name begins with a number.
    let report = run(
        "class 1C\n{\n    Say() {\n        return \"said\"\n    }\n}\no := new 1C\nx := o.Say()\n\
         FileAppend, %x%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["said".to_string()]);

    // The function whose name begins with a number.
    let report = run("1F() {\n    return 1\n}\nx := 1F()\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);

    // The variable whose name begins with a number.
    let report = run("1C := 5\nFileAppend, %1C%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);

    // The name that is not assigned is the empty text.
    let report = run("x := 1C\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The parameter whose name begins with a number.
    let report = run("f(1a) {\n    return 1\n}\nx := f(1)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The exponent of the v1 needs a decimal point.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// scientific notation of the v1 needs a decimal point: the "1.0e4" is the
/// number 10000, and the "1e2" is a name. The v2 reads the "1e2" as the
/// number 100.
#[test]
fn the_exponent_of_the_v1_needs_a_point() {
    // The exponent without a point is a name, and the name that is not
    // assigned is the empty text.
    let report = run("x := 1e2\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The name that carries the exponent may be assigned.
    let report = run("1e2 := 5\nx := 1e2\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The exponent with a point is a number.
    let report = run("x := 1.5e2\ny := x + 0\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["150.000000".to_string()]);
}

/// The number of the v1 keeps the text that was written.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// number of the v1 is a "pure number": it keeps the text that was
/// written -- the "0x10" is "0x10", and the "00123" is "00123", and the
/// "1.50" is "1.50" -- and that text is what the value answers when it is
/// read as a text. The value of it is the number that the text holds, and
/// the operations that want a number ask the text for it.
#[test]
fn the_number_of_the_v1_keeps_the_text_that_was_written() {
    // The hex keeps the text.
    let report = run("x := 0x10");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0x10".into())));

    // The zeros in front of the number keep the text.
    let report = run("x := 00123");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("00123".into()))
    );

    // The float keeps the text, and so does the exponent.
    let report = run("x := 1.50");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1.50".into())));
    let report = run("x := 1.5e2");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("1.5e2".into()))
    );

    // The text of it is the text that was written: the length of the "0x10"
    // is four, and the concatenation of it is the text.
    let report = run("x := 0x10\ny := StrLen(x)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["4".to_string()]);
    let report = run("x := 0x10\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0x10]".to_string()]);

    // The arithmetic asks the text for the number: the "0x10" is the
    // number 16.
    let report = run("x := 0x10\ny := x + 1\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["17".to_string()]);

    // The comparison is a number when both sides are numbers, and a text
    // otherwise: the "0x10" is the number 16, and the "0x10" that is
    // written between quotes is a text that is not a number.
    let report = run("x := 0x10\ny := (x = 16)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    let report = run("x := 0x10\ny := (x = \"16\")\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0".to_string()]);

    // The number of the v1 that is passed to a function keeps the text.
    let report = run("y := StrLen(0x10)\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["4".to_string()]);
}

/// The number of the v1 that does not fit is the one that fits.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// whole number of base ten that does not fit in the machine is the
/// largest one that fits -- the "100000000000000000000" is
/// "9223372036854775807", and the "-100000000000000000000" is
/// "-9223372036854775808". The hex and the float keep the text that was
/// written, and the value of the hex that does not fit is the largest
/// whole number that fits.
#[test]
fn the_number_of_the_v1_that_does_not_fit_is_the_one_that_fits() {
    let report = run("x := 100000000000000000000");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("9223372036854775807".into()))
    );
    let report = run("x := -100000000000000000000");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("-9223372036854775808".into()))
    );

    // The hex keeps the text, and its value is the largest one that fits.
    let report = run("x := 0xFFFFFFFFFFFFFFFF");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("0xFFFFFFFFFFFFFFFF".into()))
    );
    let report = run("x := 0xFFFFFFFFFFFFFFFF\ny := x + 0\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["9223372036854775807".to_string()]);

    // The float that is too big keeps the text, and its value is the
    // infinity of the machine.
    let report = run("x := 1.5e400");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("1.5e400".into()))
    );
}

/// The sign of the number of the v1 is part of the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// plus of the v1 changes nothing -- the "+0x10" is "0x10" -- and the
/// minus gives the text of the number that it negates -- the "-00123" is
/// "-123", and the "-0x10" is "-16" -- while the float keeps the text that
/// was written, with the sign in front of it: the "-1.50" is "-1.50". The
/// sign of a number that is in a group is an operation of its own: the
/// "-(1.50)" is the number that the group holds, negated.
#[test]
fn the_sign_of_the_number_of_the_v1_is_part_of_the_number() {
    let report = run("x := +0x10");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0x10".into())));
    let report = run("x := +00123");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("00123".into()))
    );
    let report = run("x := -00123");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("-123".into())));
    let report = run("x := -0x10");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("-16".into())));
    let report = run("x := -1.50");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("-1.50".into()))
    );

    // The group keeps the sign out of the number.
    let report = run("x := -(1.50)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-1.500000".to_string()]);

    // The plus of a variable changes nothing either.
    let report = run("x := 00123\ny := +x\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["00123".to_string()]);
}

/// The whole number of the v1 wraps the way the machine does.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the sum
/// of the 9223372036854775807 and the one is -9223372036854775808, and
/// the product of it and the two is -2.
#[test]
fn the_whole_number_of_the_v1_wraps_the_way_the_machine_does() {
    let report = run("x := 9223372036854775807\ny := x + 1\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-9223372036854775808".to_string()]);
    let report = run("x := 9223372036854775807\ny := x * 2\nFileAppend, %y%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-2".to_string()]);
    let report = run("x := 9223372036854775807\nx++\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-9223372036854775808".to_string()]);
}

/// The operators that write a variable of the v1 read the number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// values are numbers when they can be one -- the "5" is 5, and the
/// "0x10" is 16 -- and the text that is not a number is the number zero:
/// the `x += 1` of the "abc" is 1. The whole numbers stay whole numbers,
/// and the division of two whole numbers is a whole number: the `x /= 2`
/// of the 5 is 2.
#[test]
fn the_operators_that_write_a_variable_of_the_v1_read_the_number() {
    let report = run("x := 5\nx += 1\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["6".to_string()]);
    let report = run("x := 0x10\nx += 1\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["17".to_string()]);
    let report = run("x := \"abc\"\nx += 1\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    let report = run("x := 5\nx /= 2\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["2".to_string()]);
    let report = run("x := 5.0\nx /= 2\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["2.500000".to_string()]);
}

/// The format of the v1 writes the number and not the pure number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// whole number that is written without the zeros in front of it is a
/// number -- the `255` is the number 255, and the format of the integers
/// writes it -- and the number with the zeros in front of it, the hex and
/// the float are pure numbers: they keep the text that was written. The
/// sign of the minus is a number of its own: the v1 computes it, and the
/// format writes it.
#[test]
fn the_format_of_the_v1_writes_the_number_and_not_the_pure_number() {
    let report = run("SetFormat, Integer, H\nx := 255\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0xFF".to_string()]);

    // The sign of the minus is in front of the prefix.
    let report = run("SetFormat, Integer, H\nx := -255\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["-0xFF".to_string()]);

    // The pure numbers keep the text that was written.
    let report = run("SetFormat, Integer, H\nx := 00123\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["00123".to_string()]);
    let report = run("SetFormat, Integer, D\nx := 0x10\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0x10".to_string()]);
    let report = run("SetFormat, Float, 0.3\nx := 1.50\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.50".to_string()]);

    // The number that is computed follows the format.
    let report = run("SetFormat, Float, 0.3\nx := 1.50 + 0\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1.500".to_string()]);
}

/// The parameter that the v1 does not want is refused at the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// checks the parameter of its commands when the script loads, and the
/// complaint of the v1 is "Parameter #N invalid." with the text that the
/// script wrote. The text is the text of the parameter, and not its value.
#[test]
fn the_parameter_that_the_v1_does_not_want_is_refused_at_the_load() {
    let cases = [
        ("SetTitleMatchMode, abc", 1, "abc"),
        ("SetTitleMatchMode, 1+1", 1, "1+1"),
        ("SetStoreCapsLockMode, abc", 1, "abc"),
        ("SendMode, abc", 1, "abc"),
        ("DetectHiddenText, abc", 1, "abc"),
        ("DetectHiddenWindows, abc", 1, "abc"),
        ("FileEncoding, abc", 1, "abc"),
        ("SetRegView, abc", 1, "abc"),
        ("AutoTrim, abc", 1, "abc"),
        ("StringCaseSense, abc", 1, "abc"),
        ("SetBatchLines, abc", 1, "abc"),
        ("SetFormat, abc, H", 1, "abc"),
        ("SetFormat, Integer, abc", 2, "abc"),
        ("Transform, out, Hex, 255", 2, "Hex"),
        ("StringGetPos, pos, text, a, 0", 4, "0"),
        ("FileGetTime, out, file, D", 3, "D"),
        ("FileGetSize, out, file, G", 3, "G"),
        ("FileSetAttrib, abc, file", 1, "abc"),
    ];
    for (script, number, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Parameter #{number} invalid.\n     Specifically: {text}"),
            "the script is {script}"
        );
    }
}

/// The command that the v1 does not check takes what it is given.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `SetControlDelay`, the `SetWinDelay`, the `SetMouseDelay`, the
/// `SetKeyDelay` and the `CoordMode` do not refuse the value that they do
/// not know: the "abc" is zero, and the mode that is not the "Play" is the
/// mode of the input.
#[test]
fn the_command_that_the_v1_does_not_check_takes_what_it_is_given() {
    for script in [
        "SetControlDelay, abc",
        "SetControlDelay, -5",
        "SetControlDelay, 20abc",
        "SetWinDelay, abc",
        "SetKeyDelay, 10, abc",
        "SetKeyDelay, 10, Play",
        "CoordMode, abc",
        "CoordMode, Mouse, abc",
        "CoordMode, Mouse, Screen",
        "FileEncoding, ",
    ] {
        let report = run(script);
        assert!(report.ok, "the script is {script}: {:?}", report.error);
    }

    // The delay and the speed of the pointer are the machine's: the fake
    // has no pointer, and the refusal is the one of the machine and not the
    // one of the parameter.
    for script in ["SetMouseDelay, 10, abc", "SetDefaultMouseSpeed, abc"] {
        let report = run(script);
        assert!(!report.ok, "the script is {script}");
        assert!(
            report
                .error
                .as_deref()
                .unwrap_or("")
                .starts_with("this desktop cannot change"),
            "the script is {script}: {:?}",
            report.error
        );
    }
}

/// The `CoordMode` of the v1 with a mode that it does not know sets every
/// mode to the "Event".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode
/// that the v1 does not know is the "Event", and it is the mode of every
/// target: the mouse, the pixel, the caret, the menu and the tooltip. The
/// target that the v1 does not know changes nothing.
#[test]
fn the_coord_mode_of_the_v1_that_is_not_one_sets_every_mode_to_the_event() {
    let report = run("CoordMode, Mouse, abc\nx := A_CoordModePixel\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["Event".to_string()]);

    // The target that the v1 does not know changes nothing.
    let report =
        run("CoordMode, Mouse, Screen\nCoordMode, abc\nx := A_CoordModeMouse\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["Screen".to_string()]);
}

/// The settings of the v1 begin with the values of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode
/// of the coordinates is the "Window", the method of the sending is the
/// "Event", the mode of the matching of the titles is the 1, the encoding
/// of the files is the empty text and the key that closes a menu is the
/// empty text. The flags are the "On" and the "Off", and not the number one
/// and zero that the v2 answers.
#[test]
fn the_settings_of_the_v1_begin_with_the_values_of_the_v1() {
    let report = run(
        "x := A_CoordModeMouse\ny := A_SendMode\nz := A_TitleMatchMode\nFileAppend, %x% %y% %z%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["Window Event 1".to_string()]);

    let report = run("x := A_FileEncoding\ny := A_MenuMaskKey\nFileAppend, [%x%][%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[][]".to_string()]);

    let report = run(
        "x := A_StoreCapsLockMode\ny := A_DetectHiddenWindows\nz := A_DetectHiddenText\nFileAppend, %x% %y% %z%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["On Off On".to_string()]);
}

/// The flag of the v1 follows the command that turns it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the flag
/// is the "On" and the "Off", and the command that sets it is the one that
/// the v1 has.
#[test]
fn the_flag_of_the_v1_follows_the_command_that_turns_it() {
    let report = run(
        "SetStoreCapsLockMode, Off\nDetectHiddenWindows, On\nDetectHiddenText, Off\nx := A_StoreCapsLockMode\ny := A_DetectHiddenWindows\nz := A_DetectHiddenText\nFileAppend, %x% %y% %z%, *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["Off On Off".to_string()]);
}

/// The encoding of the files of the v1 is the name of the encoding.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the code
/// page of the machine is the empty text, and the name of the encoding is
/// the name after the command that sets it.
#[test]
fn the_encoding_of_the_files_of_the_v1_is_the_name_of_the_encoding() {
    let report = run("FileEncoding, UTF-8\nx := A_FileEncoding\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["UTF-8".to_string()]);

    let report =
        run("FileEncoding, UTF-8\nFileEncoding, CP0\nx := A_FileEncoding\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);
}

/// The number of the parameters of a command of the v1 is the number of the
/// binary.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command of the `GetKeyState` wants two parameters -- the key and the mode
/// -- and the complaint of the v1 names them. The `EnvSub` wants two, and the
/// complaint that names the command comes first. The `ControlSend` and the
/// `GuiControl` want two, and the `WinMenuSelectItem` wants three, and the
/// complaint of the v1 names the parameter that is missing: "Parameter #N
/// required". The name of the `SetStoreCapsLockMode` is the one that the
/// binary writes, and it is not the name of the surface: "SetStoreCapslockMode".
#[test]
fn the_number_of_the_parameters_of_a_command_of_the_v1_is_the_number_of_the_binary() {
    let cases = [
        (
            "GetKeyState",
            "\"GetKeyState\" requires at least 2 parameters.\n     Specifically: GetKeyState",
        ),
        (
            "GetKeyState, a",
            "\"GetKeyState\" requires at least 2 parameters.\n     Specifically: GetKeyState, a",
        ),
        (
            "EnvSub",
            "\"EnvSub\" requires at least 1 parameter.\n     Specifically: EnvSub",
        ),
        ("EnvSub, a", "Parameter #2 required"),
        ("ControlSend", "Parameter #2 required"),
        ("ControlSend, a", "Parameter #2 required"),
        // Measured on the binary of v1.1.37.02: the `ControlSendRaw` is
        // refused like the `ControlSend` -- the two are the same case in
        // the source of the v1 (source/script.cpp:6564-6568).
        ("ControlSendRaw", "Parameter #2 required"),
        ("ControlSendRaw, a", "Parameter #2 required"),
        ("GuiControl", "Parameter #2 required"),
        ("GuiControl, a", "Parameter #2 required"),
        ("WinMenuSelectItem", "Parameter #3 required"),
        ("WinMenuSelectItem, a", "Parameter #3 required"),
        ("WinMenuSelectItem, a, b", "Parameter #3 required"),
        (
            "SetStoreCapsLockMode",
            "\"SetStoreCapslockMode\" requires at least 1 parameter.\n     Specifically: SetStoreCapsLockMode",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }
}

/// The refusal of a command names the line of the command.
///
/// Measured on the binary of v1.1.37.02: the `GetKeyState` of the
/// fourth line of a script is refused with "(4)", and the tree named the
/// line of the next one: the parser is already in it when it refuses the
/// command.
#[test]
fn the_refusal_of_a_command_names_the_line_of_the_command() {
    let cases = [
        "GetKeyState",
        "ControlSendRaw",
        "ControlGetText, , x",
        "SetTitleMatchMode, 5",
        "FileAppend, a%b, *",
        "Else",
    ];
    for script in cases {
        let error =
            ahk::parse_with(&format!("x := 1\ny := 2\n{script}\n"), dialect::v1())
                .expect_err("the script of the v1 is refused");
        assert_eq!(error.line, 3, "the script is {script}");
    }
}

/// The definition of a function of the v1 needs the brace at the end of the
/// line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// definition of the v1 is the line `f(a) {` and the line `f(a)` with the
/// brace on the line that comes next, and when there is anything else after
/// the parenthesis that closes the list, the line is a call. The `f(a) 1` is
/// refused with "Call to nonexistent function.\n     Specifically: f(a) 1".
#[test]
fn the_definition_of_a_function_of_the_v1_needs_the_brace_at_the_end_of_the_line() {
    // The line that has something else after the list of the parameters is
    // a call.
    assert_eq!(
        the_refusal_of_the_load("f(a)"),
        "Call to nonexistent function.\n     Specifically: f(a)"
    );
    assert_eq!(
        the_refusal_of_the_load("f(a) 1"),
        "Call to nonexistent function.\n     Specifically: f(a) 1"
    );
    assert_eq!(
        the_refusal_of_the_load("f(a), 1"),
        "Call to nonexistent function.\n     Specifically: f(a), 1"
    );
    assert_eq!(
        the_refusal_of_the_load("f(a) \"x\""),
        "Call to nonexistent function.\n     Specifically: f(a) \"x\""
    );

    // The definition is the line that has the brace at the end of it, and
    // the line whose brace is on the line that comes next.
    let report = run("f(a) {\n    return a\n}\nx := f(1)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    let report = run("f(a)\n{\n    return a\n}\nx := f(1)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The brace that follows a value is refused at once in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the brace at once, and it does not look for the brace that closes
/// the literal of an object: the `x := 1 {` is refused with "Unexpected
/// "{"", and not with "Missing "}"".
#[test]
fn the_brace_that_follows_a_value_is_refused_at_once_in_the_v1() {
    assert_eq!(the_refusal_of_the_load("x := 1 {"), "Unexpected \"{\"");
    assert_eq!(the_refusal_of_the_load("x := \"a\" {"), "Unexpected \"{\"");

    // The literal of an object is a literal of the v1 too, when it begins
    // the expression. The point of a member is not a part of the name of a
    // variable: measured on the binary of v1.1.37.02, the
    // `FileAppend, [%x.a%], *` is refused at the load with "The following
    // variable name contains an illegal character: \"x.a\"", and the
    // script does not run.
    assert_eq!(
        the_refusal_of_the_load("x := {a: 1}\nFileAppend, [%x.a%], *"),
        "The following variable name contains an illegal character:\n\"x.a\""
    );
}

/// The call of the v1 whose parenthesis that closes it is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not need the parenthesis that closes the call of a name that is not
/// a function, and the call is refused at the load with "Call to nonexistent
/// function.". The call of a name that is a function needs it, and the
/// failure is "Missing ")"".
#[test]
fn the_call_of_the_v1_without_the_parenthesis_that_closes_it() {
    // The name that is not a function: the call is refused at the load.
    assert_eq!(
        the_refusal_of_the_load("x := abc(c"),
        "Call to nonexistent function.\n     Specifically: abc(c"
    );
    assert_eq!(
        the_refusal_of_the_load("x := abc(c, d"),
        "Call to nonexistent function.\n     Specifically: abc(c, d"
    );
    assert_eq!(
        the_refusal_of_the_load("x := abc("),
        "Call to nonexistent function.\n     Specifically: abc("
    );

    // The name that is a function of the script: the parenthesis is needed.
    assert_eq!(
        the_refusal_of_the_load("f(a) {\n    return a\n}\nx := f(1"),
        "Missing \")\""
    );

    // The name of a built-in: the parenthesis is needed too.
    assert_eq!(the_refusal_of_the_load("x := Abs(1"), "Missing \")\"");

    // The error of a line that comes later is the one that is reported.
    assert_eq!(
        the_refusal_of_the_load("x := abc(c\nthis is not valid"),
        "This line does not contain a recognized action.\n     Specifically: this is not valid"
    );
}

/// The refusal of a call of the v1 names the rest of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// that the refusal names is the rest of the line, from the name of the
/// call, and not only the call: the `x := abc(c) + 1` is refused with "Call
/// to nonexistent function.\n     Specifically: abc(c) + 1". The same is
/// true of the complaint of the number of the arguments that is wrong.
#[test]
fn the_refusal_of_a_call_of_the_v1_names_the_rest_of_the_line() {
    // The name that is not a function.
    assert_eq!(
        the_refusal_of_the_load("x := abc(c) + 1"),
        "Call to nonexistent function.\n     Specifically: abc(c) + 1"
    );
    assert_eq!(
        the_refusal_of_the_load("abc(c).d"),
        "Call to nonexistent function.\n     Specifically: abc(c).d"
    );
    assert_eq!(
        the_refusal_of_the_load("abc(c), 2"),
        "Call to nonexistent function.\n     Specifically: abc(c), 2"
    );

    // The number of the arguments that is wrong.
    assert_eq!(
        the_refusal_of_the_load("x := Abs() + 1"),
        "Too few parameters passed to function.\n     Specifically: Abs() + 1"
    );
    assert_eq!(
        the_refusal_of_the_load("x := Abs(1, 2) + 1"),
        "Too many parameters passed to function.\n     Specifically: Abs(1, 2) + 1"
    );
}

/// The call of a name that is not a function is refused at the load, and a
/// call that is a statement is a call.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `MyFunc()` is a statement, and it is refused at the load with "Call to
/// nonexistent function." and the text of the call is named. The call of a
/// built-in is a call too, and the answer of it is thrown away.
#[test]
fn the_call_of_a_name_that_is_not_a_function_is_refused_at_the_load() {
    let cases = [
        (
            "MyFunc()",
            "Call to nonexistent function.\n     Specifically: MyFunc()",
        ),
        (
            "MyFunc(1, 2)",
            "Call to nonexistent function.\n     Specifically: MyFunc(1, 2)",
        ),
        (
            "x := MyFunc()",
            "Call to nonexistent function.\n     Specifically: MyFunc()",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }

    // The call of a built-in is a call, and the answer of it is thrown away.
    let report = run("StrLen(\"abc\")");
    assert!(report.ok, "{:?}", report.error);
}

/// The arithmetic of the v1 is on a variable of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `EnvAdd`, the `EnvSub`, the `EnvMult` and the `EnvDiv` of the v1 are the
/// arithmetic of the v1 on a variable of the script -- the `EnvAdd, x, 3`
/// with `x` at five leaves `x` at eight -- and not the arithmetic of a
/// variable of the environment. The number that is not there is a zero, and
/// the command writes the result into the variable.
///
/// The two whole numbers give a whole number, and the division of them is
/// rounded towards the zero: the `EnvDiv, x, 3` with `x` at five leaves `x`
/// at one, and the `EnvDiv, x, 2` with `x` at five and a half leaves `x` at
/// two and three quarters.
#[test]
fn the_arithmetic_of_the_v1_is_on_a_variable_of_the_script() {
    let cases = [
        ("x := 5\nEnvAdd, x, 3", "[8]"),
        ("x := 5\nEnvSub, x, 3", "[2]"),
        ("x := 5\nEnvMult, x, 3", "[15]"),
        ("x := 5\nEnvDiv, x, 3", "[1]"),
        ("x := 5\nEnvDiv, x, 2", "[2]"),
        ("x := 5.5\nEnvAdd, x, 1", "[6.500000]"),
        ("x := 5.5\nEnvMult, x, 2", "[11.000000]"),
        ("x := 5.5\nEnvDiv, x, 2", "[2.750000]"),
        ("x := 5\nEnvAdd, x, 0.5", "[5.500000]"),
        ("x := 5\nEnvAdd, x, 1+2", "[8]"),
        ("x := 5\ny := 3\nEnvAdd, x, y", "[8]"),
        ("x := 0x10\nEnvAdd, x, 1", "[17]"),
        ("x := \"5\"\nEnvAdd, x, 1", "[6]"),
        ("x := \"abc\"\nEnvAdd, x, 1", "[1]"),
        ("x := 5\nEnvAdd, x, abc", "[5]"),
        ("x := 5\nEnvAdd, x, -3", "[2]"),
    ];
    for (script, answer) in cases {
        let report = run(&format!("{script}\nFileAppend, [%x%], *"));
        assert!(report.ok, "the script is {script}: {:?}", report.error);
        assert_eq!(
            report.output,
            vec![answer.to_string()],
            "the script is {script}"
        );
    }

    // The variable that is not there is a zero, and the command writes it.
    let report = run("EnvAdd, NOTHEREVAR, 3\nFileAppend, [%NOTHEREVAR%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[3]".to_string()]);

    // The division by zero is refused when the script loads.
    let error =
        ahk::parse_with("x := 5\nEnvDiv, x, 0", dialect::v1()).expect_err("the divisor is a zero");
    assert_eq!(error.message, "Divide by zero\n     Specifically: 0");

    // The divisor that the v1 does not know at the load is not a zero, and
    // the variable is blank when the script runs.
    let report = run("x := 5\nEnvDiv, x, abc\nFileAppend, [%x%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The unit that the v1 does not know is refused when the script loads.
    let error = ahk::parse_with("x := 5\nEnvAdd, x, 1, Furlongs", dialect::v1())
        .expect_err("the unit is not one of the v1");
    assert_eq!(
        error.message,
        "Parameter #3 invalid.\n     Specifically: Furlongs"
    );
}

/// The arithmetic of the date of the v1 is the date of the machine.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// parameter of the `EnvAdd` and of the `EnvSub` is the unit of the time, and
/// the command is the arithmetic of the date of the machine. The `EnvAdd`
/// adds the amount to the date of the machine and answers with the date --
/// the text of the `YYYYMMDDHH24MISS` -- and the `EnvSub` takes the date of
/// the second parameter and answers with the number of the units that are
/// between it and the date of the machine.
///
/// The amount that is not a number leaves the variable empty, and the date
/// that is not a date leaves it empty too: the text that is empty is zero,
/// and the text that is not empty and is not a date is nothing.
#[test]
fn the_arithmetic_of_the_date_of_the_v1_is_the_date_of_the_machine() {
    // The addition of the seconds is the date of the machine, and it is
    // written the way the v1 writes a date.
    let report = run("EnvAdd, out, 0, S\nFileAppend, [%out%], *");
    assert!(report.ok, "{:?}", report.error);
    let text = report
        .output
        .first()
        .expect("the answer of the command")
        .clone();
    let date = text
        .trim_matches(|letter| letter == '[' || letter == ']')
        .to_string();
    assert_eq!(
        date.len(),
        14,
        "the date of the v1 has fourteen digits: {date}"
    );
    assert!(date.chars().all(|letter| letter.is_ascii_digit()), "{date}");

    // The unit of the time is the unit of the amount: the hour of the
    // addition of the seconds is the addition of the hour. The date that is
    // in the future is subtracted from the machine, and the answer is
    // negative.
    let report = run("EnvAdd, out, 3600, S\nEnvSub, diff, %out%, S\nFileAppend, [%diff%], *");
    assert!(report.ok, "{:?}", report.error);
    let difference = the_number_of_the_answer(&report);
    assert!(
        (-3601..=-3599).contains(&difference),
        "the difference is {difference}"
    );

    // The subtraction of a date is the number of the units that are between
    // the date and the machine.
    let report = run("EnvSub, out, 20200101120000, S\nFileAppend, [%out%], *");
    assert!(report.ok, "{:?}", report.error);
    let answer = the_number_of_the_answer(&report);
    let clock = ahk::date::system_wall_clock().expect("the machine knows the date");
    let noon = ahk::date::DateTime {
        year: 2020,
        month: 1,
        day: 1,
        hour: 12,
        minute: 0,
        second: 0,
        millisecond: 0,
        weekday: ahk::date::day_of_week(2020, 1, 1),
        yday: ahk::date::day_of_year(2020, 1, 1),
    };
    let expected =
        (ahk::date::to_unix_millis(&clock.local) - ahk::date::to_unix_millis(&noon)) / 1000;
    assert!(
        (answer - expected).abs() <= 2,
        "the answer is {answer} and the machine says {expected}"
    );

    // The amount that is not a number leaves the variable empty.
    for script in [
        "EnvAdd, out, abc, S\nFileAppend, [%out%], *",
        "EnvAdd, out, 5abc, S\nFileAppend, [%out%], *",
        "EnvAdd, out, \"abc\", S\nFileAppend, [%out%], *",
    ] {
        let report = run(script);
        assert!(report.ok, "the script is {script}: {:?}", report.error);
        assert_eq!(
            report.output,
            vec!["[]".to_string()],
            "the script is {script}"
        );
    }

    // The text that is empty is zero, and the text that is not empty and is
    // not a date is nothing.
    let report = run("EnvSub, out, nothere, S\nFileAppend, [%out%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[0]".to_string()]);

    let report = run("EnvSub, out, \"abc\", S\nFileAppend, [%out%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The date that the machine does not read leaves the variable empty: the
    // machine reads the years from 1601 to 30827.
    let report = run("EnvAdd, out, 1000000000000, S\nFileAppend, [%out%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The date that is a number and is not a date is refused when the script
    // loads.
    let error =
        ahk::parse_with("EnvSub, out, 3, S", dialect::v1()).expect_err("the date is not one");
    assert_eq!(error.message, "Parameter #2 invalid.\n     Specifically: 3");
}

/// The `MouseMove` of the v1 takes the place and the speed.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `MouseMove` of the v1 takes three parameters -- the place, the place of
/// the y, and the speed of the move -- and the fourth one is refused when it
/// is not blank. The place may not be blank, and the speed may not be
/// negative.
#[test]
fn the_parameters_of_the_mouse_move_of_the_v1_are_the_place_and_the_speed() {
    for script in [
        "MouseMove, 10, 20",
        "MouseMove, 10, 20, 100",
        "MouseMove, 10, 20, 100, ",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }

    // The place that is blank.
    let error = ahk::parse_with("MouseMove, , 20", dialect::v1()).expect_err("the place is blank");
    assert_eq!(
        error.message,
        "\"MouseMove\" requires that parameter #1 be non-blank.\n     Specifically: MouseMove,"
    );

    // The speed that is negative.
    let error =
        ahk::parse_with("MouseMove, 10, 20, -1", dialect::v1()).expect_err("the speed is negative");
    assert_eq!(
        error.message,
        "Parameter #3 invalid.\n     Specifically: -1"
    );

    // The fourth parameter.
    let error = ahk::parse_with("MouseMove, 10, 20, 100, 1", dialect::v1())
        .expect_err("the fourth parameter is not one of the v1");
    assert_eq!(error.message, "Parameter #4 invalid.\n     Specifically: 1");

    // The speed is carried and not used: the machine of the tree moves
    // the pointer at once, the way the v2.0.33 moves it in its
    // `SendInput` mode -- the speed is ignored there
    // (`source/keyboard_mouse.cpp`, `MouseMove`). The move of the fake
    // is refused after the speed, because the fake has no pointer.
    let report = run("MouseMove, 10, 20, 100");
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop cannot move the pointer")
    );

    let report = run("MouseMove, 10, 20, 0");
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop cannot move the pointer")
    );
}

/// The environment of the v1 writes the `ErrorLevel`, and the name of the
/// variable of the environment may not be blank.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `ErrorLevel` of the v1 is one when there was a problem and zero
/// otherwise, and the v1 goes on: the name of the variable of the
/// environment may not carry the equal sign, the machine refuses it, and the
/// reason of it is a note. The name that is blank is refused when the
/// script loads, and the `EnvUpdate` has nothing to do: the tree shares the
/// environment of the process with the script.
#[test]
fn the_environment_of_the_v1_writes_the_error_level() {
    // The name that the machine takes.
    let report = run("EnvSet, MYVARIABLEOFTHETEST, 3\nFileAppend, [%ErrorLevel%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[0]".to_string()]);

    // The name that the machine refuses: the `ErrorLevel` is one, and the
    // v1 goes on.
    let report = run("EnvSet, A=B, 1\nFileAppend, [%ErrorLevel%][after], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1][after]".to_string()]);

    // The name that is blank is refused when the script loads.
    let error = ahk::parse_with("EnvSet, , 1", dialect::v1()).expect_err("the name is blank");
    assert_eq!(
        error.message,
        "\"EnvSet\" requires that parameter #1 be non-blank.\n     Specifically: EnvSet,"
    );

    // The `EnvUpdate` resets ErrorLevel to 0.
    let report = run("ErrorLevel := 1\nEnvUpdate\nFileAppend, [after:%ErrorLevel%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[after:0]".to_string()]);
}

/// The last parameter of a command of the v1 takes the rest of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `FileGetSize, out, name, K, extra` complains about the third parameter
/// with the text "K, extra", and not with the text "K". The `else` names the
/// rest of the line too: the `Else, a, b` names "a, b".
#[test]
fn the_last_parameter_of_a_command_of_the_v1_takes_the_rest_of_the_line() {
    let cases = [
        (
            "FileGetSize, out, name, K, extra",
            "Parameter #3 invalid.\n     Specifically: K, extra",
        ),
        (
            "FileGetTime, out, name, M, extra",
            "Parameter #3 invalid.\n     Specifically: M, extra",
        ),
        (
            "EnvAdd, x, 1, a, a",
            "Parameter #3 invalid.\n     Specifically: a, a",
        ),
        (
            "EnvSub, x, 1, a, a",
            "Parameter #3 invalid.\n     Specifically: a, a",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }

    // The `else` names the rest of the line.
    let error = ahk::parse_with("Else, a, b", dialect::v1()).expect_err("the else has no if");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: a, b"
    );
}

/// The unit of the size and the time of a file of the v1 is optional.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the unit
/// is not there and the command goes on, and the time of the creation is one
/// that the v1 knows. The last access of the documentation is not a time
/// that this build knows.
#[test]
fn the_unit_of_the_size_and_the_time_of_a_file_of_the_v1_is_optional() {
    for script in [
        "FileGetSize, out, name",
        "FileGetSize, out, name, K",
        "FileGetSize, out, name, M",
        "FileGetTime, out, name",
        "FileGetTime, out, name, M",
        "FileGetTime, out, name, A",
        "FileGetTime, out, name, C",
        "FileGetTime, out, name, c",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }

    // The last access is not a time that this build knows.
    let error = ahk::parse_with("FileGetTime, out, name, T", dialect::v1())
        .expect_err("the last access is not a time");
    assert_eq!(error.message, "Parameter #3 invalid.\n     Specifically: T");
}

/// The text of the last parameter of a command of the v1 is the source of
/// the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text is the text
/// that the script wrote, from the parameter to the end of the line, and not
/// the parameters put together again: the `AutoTrim, On,extra` names
/// "On,extra" and not "On, extra".
#[test]
fn the_text_of_the_last_parameter_of_a_command_of_the_v1_is_the_source_of_the_line() {
    let cases = [
        (
            "AutoTrim, On,extra",
            "Parameter #1 invalid.\n     Specifically: On,extra",
        ),
        (
            "AutoTrim,  On ,  extra ",
            "Parameter #1 invalid.\n     Specifically: On ,  extra",
        ),
        (
            "FileGetSize, out, name, K , extra",
            "Parameter #3 invalid.\n     Specifically: K , extra",
        ),
        (
            "SetFormat, Integer, X,extra",
            "Parameter #2 invalid.\n     Specifically: X,extra",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }
}

/// The unit of the time of the v1 is the first letter of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the "Sec", the "SX"
/// and the "S, extra" are all the seconds, and the "Furlongs" and the "4"
/// are not a unit at all.
#[test]
fn the_unit_of_the_time_of_the_v1_is_the_first_letter_of_it() {
    for script in [
        "EnvAdd, x, 3, S",
        "EnvAdd, x, 3, s",
        "EnvAdd, x, 3, Sec",
        "EnvAdd, x, 3, SX",
        "EnvAdd, x, 3, S, extra",
        "EnvAdd, x, 3, MS",
        "EnvMult, x, 3, S",
        "EnvSub, x, 20200101120000, S",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }

    for (script, refusal) in [
        (
            "EnvAdd, x, 3, Furlongs",
            "Parameter #3 invalid.\n     Specifically: Furlongs",
        ),
        (
            "EnvAdd, x, 3, 4",
            "Parameter #3 invalid.\n     Specifically: 4",
        ),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }
}

/// The action of the command that has a body is a command that is named.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text that comes
/// after the parameters of the command is the action when it begins with the
/// name of a command, and the last parameter of the command takes the rest
/// of the line when it does not.
#[test]
fn the_action_of_the_command_that_has_a_body_is_a_command_that_is_named() {
    // The action is the command that is named.
    let report = run("x := \"ABC\"\nIfInString, x, b, FileAppend, [yes], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[yes]".to_string()]);

    // The text that is not a command is the last parameter of the command,
    // and the command looks for it and runs nothing.
    let report = run("x := \"ABC\"\nIfInString, x, b, 1, FileAppend, [yes], *");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());

    let report = run("x := \"ABC\"\nIfInString, x, b, Nope, [yes], *");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());

    // The other side of it is the same.
    let report = run("x := \"ABC\"\nIfNotInString, x, z, FileAppend, [yes], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[yes]".to_string()]);
}

/// The name of a variable of the script is checked when the script loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of a variable
/// may not carry a character that is not a letter, a digit, the underscore,
/// the "#", the "$" or the "@", and the complaint of the v1 is "The
/// following variable name contains an illegal character." with the name
/// after it. The percent sign opens the name of another variable: the one
/// that is not closed is refused, and the one that is empty is refused too.
#[test]
fn the_name_of_a_variable_of_the_v1_is_checked_when_the_script_loads() {
    let cases = [
        (
            "StringLen, out, a b",
            "The following variable name contains an illegal character:\n\"a b\"",
        ),
        (
            "StringLen, out, a.b",
            "The following variable name contains an illegal character:\n\"a.b\"",
        ),
        (
            "StringLen, out, a-b",
            "The following variable name contains an illegal character:\n\"a-b\"",
        ),
        (
            "StringLen, out, a,b",
            "The following variable name contains an illegal character:\n\"a,b\"",
        ),
        (
            "StringLen, out, a b, c",
            "The following variable name contains an illegal character:\n\"a b, c\"",
        ),
        (
            "StringLen, a b, c",
            "The following variable name contains an illegal character:\n\"a b\"",
        ),
        (
            "StringMid, out, a b, 1",
            "The following variable name contains an illegal character:\n\"a b\"",
        ),
        (
            "Sort, a b",
            "The following variable name contains an illegal character:\n\"a b\"",
        ),
        (
            "StringLen, out, a%b",
            "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b",
        ),
        (
            "StringLen, out, %a",
            "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %a",
        ),
        (
            "StringLen, out, %%",
            "Empty variable reference (%%).\n     Specifically: %%",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }

    // The names that the v1 knows.
    for script in [
        "StringLen, out, a",
        "StringLen, out, a1",
        "StringLen, out, _a",
        "StringLen, out, a_b",
        "StringLen, out, 2a",
        "StringLen, out, a#b",
        "StringLen, out, a%b%c",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }

    // The parameter that is a text is not the name of a variable, and it is
    // not checked.
    for script in [
        "EnvSet, a b, value",
        "StringReplace, out, a, b c, d",
        "FileGetSize, out, a b",
        "Sleep, a b",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The value of the parameter of a command of the v1 is checked when the
/// script loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the button of the
/// `IfMsgBox` is one of the names of the buttons, the fifth parameter of the
/// `StringMid` is the letter "L", the second parameter of the `GroupActivate`
/// is the letter "R", the third parameter of the `FileMoveDir` is the number
/// zero, one or two, and the `KeyHistory` takes no parameter at all.
#[test]
fn the_value_of_the_parameter_of_a_command_of_the_v1_is_checked_at_the_load() {
    let cases = [
        (
            "IfMsgBox, zzz",
            "Parameter #1 invalid.\n     Specifically: zzz",
        ),
        ("IfMsgBox, 1", "Parameter #1 invalid.\n     Specifically: 1"),
        (
            "IfMsgBox, OK, extra",
            "Parameter #1 invalid.\n     Specifically: OK, extra",
        ),
        (
            "x := \"abc\"\nStringMid, out, x, 1, 2, A",
            "Parameter #5 invalid.\n     Specifically: A",
        ),
        (
            "x := \"abc\"\nStringMid, out, x, 1, 2, L, extra",
            "Parameter #5 invalid.\n     Specifically: L, extra",
        ),
        (
            "GroupActivate, group, S",
            "Parameter #2 invalid.\n     Specifically: S",
        ),
        (
            "GroupClose, group, S",
            "Parameter #2 invalid.\n     Specifically: S",
        ),
        (
            "GroupDeactivate, group, S",
            "Parameter #2 invalid.\n     Specifically: S",
        ),
        (
            "FileMoveDir, a, b, 3",
            "Parameter #3 invalid.\n     Specifically: 3",
        ),
        (
            "FileMoveDir, a, b, -1",
            "Parameter #3 invalid.\n     Specifically: -1",
        ),
        (
            "KeyHistory, zzz",
            "Parameter #1 invalid.\n     Specifically: zzz",
        ),
    ];
    for (script, refusal) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            refusal,
            "the script is {script}"
        );
    }

    // The values that the v1 knows.
    for script in [
        "IfMsgBox, OK",
        "IfMsgBox, ok",
        "IfMsgBox, Yes",
        "IfMsgBox, No",
        "IfMsgBox, Cancel",
        "IfMsgBox, Abort",
        "IfMsgBox, Ignore",
        "IfMsgBox, Retry",
        "IfMsgBox, Continue",
        "IfMsgBox, TryAgain",
        "IfMsgBox, Timeout",
        "x := \"abc\"\nStringMid, out, x, 1, 2, L",
        "x := \"abc\"\nStringMid, out, x, 1, 2, l",
        "GroupActivate, group, R",
        "GroupActivate, group, r",
        "GroupActivate, group",
        "GroupClose, group, R",
        "GroupDeactivate, group, R",
        "FileMoveDir, a, b, 0",
        "FileMoveDir, a, b, 1",
        "FileMoveDir, a, b, 2",
        "FileMoveDir, a, b",
        "KeyHistory",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The `MouseClickDrag` of the v1 wants the place of the end of the drag.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the fourth and the
/// fifth parameters have to be there, and the complaint of the v1 names the
/// two of them together: "Parameter #4 and 5 required.".
#[test]
fn the_drag_of_the_mouse_of_the_v1_wants_the_place_of_the_end() {
    for script in ["MouseClickDrag", "MouseClickDrag, Left"] {
        let refusal = the_refusal_of_the_load(script);
        assert!(
            refusal.ends_with("Parameter #4 and 5 required.")
                || refusal.starts_with("\"MouseClickDrag\" requires at least 1 parameter."),
            "the refusal is {refusal}"
        );
    }

    assert_eq!(
        the_refusal_of_the_load("MouseClickDrag, Left"),
        "Parameter #4 and 5 required."
    );
    assert_eq!(
        the_refusal_of_the_load("MouseClickDrag, Left, 0, 0, 10"),
        "Parameter #4 and 5 required."
    );
    assert!(
        ahk::parse_with("MouseClickDrag, Left, 0, 0, 10, 10", dialect::v1()).is_ok(),
        "the drag of the mouse wants five parameters"
    );
}

/// The name of a variable of the v1 may carry the "#", the "$" and the "@".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of a variable
/// of the v1 may carry them, and the lexer of the tree read them as letters
/// of the name. The v2 does not read them.
#[test]
fn the_name_of_a_variable_of_the_v1_may_carry_the_marks() {
    for name in ["a#b", "a$b", "a@b"] {
        let report = run(&format!("{name} := 5"));
        assert!(report.ok, "{:?}", report.error);
        // The number of the v1 keeps the text that was written.
        assert_eq!(report.variables.get(name), Some(&Value::Text("5".into())));
    }
}

/// The sub-command that the v1 does not know is refused when the script
/// loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command whose parameter names a sub-command refuses the sub-command that
/// the v1 does not know: "Parameter #N invalid." with the text of the
/// parameter after it, on a line of its own.
#[test]
fn the_sub_command_that_the_v1_does_not_know_is_refused() {
    for (script, place) in [
        ("Control, zzz", 1),
        ("ControlGet, out, zzz", 2),
        ("Drive, zzz", 1),
        ("DriveGet, out, zzz", 2),
        ("Gui, zzz", 1),
        ("GuiControl, zzz, Edit1", 1),
        ("GuiControlGet, out, zzz", 2),
        ("Menu, Tray, zzz", 2),
        ("Menu, MyMenu, zzz", 2),
        ("SysGet, out, zzz", 2),
        ("WinGet, out, zzz", 2),
        ("WinSet, zzz", 1),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Parameter #{place} invalid.\n     Specifically: zzz"),
            "the script is {script}"
        );
    }
    // The name of the window is not a sub-command, and the complaint of the
    // v1 names the whole text.
    assert_eq!(
        the_refusal_of_the_load("Gui, MyGui:zzz"),
        "Parameter #1 invalid.\n     Specifically: MyGui:zzz"
    );
    assert_eq!(
        the_refusal_of_the_load("GuiControlGet, out, MyGui:zzz"),
        "Parameter #2 invalid.\n     Specifically: MyGui:zzz"
    );
}

/// The sub-command that the v1 knows has rules of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// parameter that the sub-command does not take has to be blank, the
/// parameter that it needs may not be blank, and the parameter that it does
/// not take and the ones after it have to be left out.
#[test]
fn the_sub_command_that_the_v1_knows_has_rules_of_its_own() {
    // The parameter that the sub-command does not take has to be blank.
    assert_eq!(
        the_refusal_of_the_load("Control, Enable, Edit1"),
        "Parameter #2 must be blank in this case.\n     Specifically: Edit1"
    );
    assert_eq!(
        the_refusal_of_the_load("ControlGet, out, Checked, Edit1"),
        "Parameter #3 must be blank in this case.\n     Specifically: Edit1"
    );
    assert_eq!(
        the_refusal_of_the_load("GuiControlGet, out, Focus, Edit1"),
        "Parameter #3 must be blank in this case.\n     Specifically: Edit1"
    );
    // The `WinSet` does not name the text of the parameter.
    assert_eq!(
        the_refusal_of_the_load("WinSet, Bottom, On, Untitled"),
        "Parameter #2 must be blank in this case."
    );
    // The parameter that the sub-command needs may not be blank.
    assert_eq!(
        the_refusal_of_the_load("Control, Add, , Edit1"),
        "Parameter #2 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("ControlGet, out, FindString, , Edit1"),
        "Parameter #3 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("Menu, Tray, Check"),
        "Parameter #3 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("GuiControl, Move, Edit1"),
        "Parameter #3 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("Drive, Lock"),
        "Parameter #2 must not be blank in this case."
    );
    // The parameter and the ones after it have to be left out.
    assert_eq!(
        the_refusal_of_the_load("Menu, Tray, NoDefault, Item1"),
        "Parameter #3 and beyond should be omitted in this case.\n     Specifically: Item1"
    );
    assert_eq!(
        the_refusal_of_the_load("Gui, +Resize, Title"),
        "Parameter #2 and beyond should be omitted in this case.\n     Specifically: Title"
    );
}

/// The sub-command that the v1 knows is accepted when the script loads.
#[test]
fn the_sub_command_that_the_v1_knows_is_accepted() {
    for script in [
        "Control, Enable, , Edit1",
        "Control, TabLeft, , Edit1",
        "ControlGet, out, Checked, , Edit1",
        "ControlGet, out, List, Edit1",
        "Drive, Eject",
        "DriveGet, out, List",
        "Gui, +Resize",
        "Gui, MyGui:Show",
        "GuiControl, +g, MyEdit",
        "GuiControl, MyGui:Show, MyButton",
        "GuiControlGet, out, Pos, Edit1",
        "Menu, Tray, Default, Item1",
        "SysGet, out, MonitorCount",
        "WinGet, out, ID",
        "WinSet, AlwaysOnTop, On, Untitled",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The `Process` of the v1 knows the sub-commands of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// sub-command is the "Exist", the "Close", the "Priority", the "Wait" or
/// the "WaitClose". The v1 checks the number of the parameters before it
/// names the sub-command that it does not know.
#[test]
fn the_process_of_the_v1_knows_its_sub_commands() {
    assert_eq!(
        the_refusal_of_the_load("Process, zzz"),
        "Parameter #2 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("Process, zzz, name"),
        "Parameter #1 invalid.\n     Specifically: zzz"
    );
    assert_eq!(
        the_refusal_of_the_load("Process, Close"),
        "Parameter #2 must not be blank in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("Process, Priority"),
        "Parameter #3 invalid."
    );
    assert_eq!(
        the_refusal_of_the_load("Process, Priority, name, zzz"),
        "Parameter #3 invalid.\n     Specifically: zzz"
    );
    for script in [
        "Process, Exist",
        "Process, Exist, name",
        "Process, Close, name",
        "Process, Priority, name, High",
        "Process, Priority, name, Normal, extra",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The sound of the v1 knows the component and the control of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// second parameter is the component of the sound -- the "Master" or the
/// "Microphone" -- and the third is the control of it -- the "Volume", the
/// "Mute", the "Bass", the "Treble" or the "Pan".
#[test]
fn the_sound_of_the_v1_knows_its_component() {
    assert_eq!(
        the_refusal_of_the_load("SoundGet, out, zzz"),
        "Parameter #2 invalid.\n     Specifically: zzz"
    );
    assert_eq!(
        the_refusal_of_the_load("SoundGet, out, Master, zzz"),
        "Parameter #3 invalid.\n     Specifically: zzz"
    );
    assert_eq!(
        the_refusal_of_the_load("SoundSet, 50, zzz"),
        "Parameter #2 invalid.\n     Specifically: zzz"
    );
    for script in [
        "SoundGet, out, Master, Volume",
        "SoundGet, out, Microphone, Mute",
        "SoundSet, 50, Master, Volume",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The key of the registry of the v1 begins with a root of the registry.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the key
/// of the `RegRead`, of the `RegWrite` and of the `RegDelete` has to begin
/// with one of the roots of the registry, and the case of the letters does
/// not matter.
#[test]
fn the_key_of_the_registry_of_the_v1_begins_with_a_root() {
    assert_eq!(
        the_refusal_of_the_load("RegRead, out, a"),
        "Parameter #2 invalid.\n     Specifically: a"
    );
    assert_eq!(
        the_refusal_of_the_load("RegDelete, a\\Software, value"),
        "Parameter #1 invalid.\n     Specifically: a\\Software"
    );
    assert_eq!(
        the_refusal_of_the_load("RegWrite, out, HKCU\\Software, value, data"),
        "Parameter #1 invalid.\n     Specifically: out"
    );
    assert_eq!(
        the_refusal_of_the_load("RegWrite, REG_SZ, a\\Software, value, data"),
        "Parameter #2 invalid.\n     Specifically: a\\Software"
    );
    for script in [
        "RegRead, out, HKCU\\Software",
        "RegRead, out, hkcu\\Software",
        "RegRead, out, HKEY_LOCAL_MACHINE\\Software",
        "RegDelete, HKCU\\Software, value",
        "RegWrite, REG_SZ, HKCU\\Software, value, data",
        "RegWrite, REG_DWORD, HKCU\\Software, value, 5",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The search of the v1 wants the place of the picture.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the third
/// through the seventh parameters may not be blank, and the complaint of the
/// v1 names the whole range: "Parameters 3 through 7 must not be blank.".
#[test]
fn the_search_of_the_v1_wants_the_place_of_the_picture() {
    for script in [
        "ImageSearch, x, y, 0, 0, 100, 100",
        "PixelSearch, x, y, 0, 0, 100, 100",
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "Parameters 3 through 7 must not be blank.",
            "the script is {script}"
        );
    }
    assert!(
        ahk::parse_with("ImageSearch, x, y, 0, 0, 100, 100, file.png", dialect::v1()).is_ok(),
        "the search wants the picture"
    );
}

/// The command of the v1 that waits for a window wants one of them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `WinWait` and the `WinActivateBottom` want at least one of their window
/// parameters, and the complaint of the v1 is "Requires at least one of its
/// window parameters.".
#[test]
fn the_command_of_the_v1_that_waits_for_a_window_wants_one_of_them() {
    for script in ["WinWait", "WinActivateBottom"] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "Requires at least one of its window parameters.",
            "the script is {script}"
        );
    }
    for script in ["WinWait, title", "WinActivateBottom, title"] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The drag of the mouse of the v1 wants the button of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the first
/// parameter of the `MouseClickDrag` is the button -- the "Left", the
/// "Right" or the "Middle" -- and the letter that names it is the one that
/// the v1 takes.
#[test]
fn the_drag_of_the_mouse_of_the_v1_wants_the_button() {
    assert_eq!(
        the_refusal_of_the_load("MouseClickDrag, zzz, 0, 0, 10, 10"),
        "Parameter #1 invalid.\n     Specifically: zzz"
    );
    for script in [
        "MouseClickDrag, Left, 0, 0, 10, 10",
        "MouseClickDrag, left, 0, 0, 10, 10",
        "MouseClickDrag, R, 0, 0, 10, 10",
        "MouseClickDrag, M, 0, 0, 10, 10",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The `KeyHistory` of the v1 takes no parameter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `KeyHistory` takes no parameter, and the one that is there is refused
/// with the text of the first one of them.
#[test]
fn the_key_history_of_the_v1_takes_no_parameter() {
    assert_eq!(
        the_refusal_of_the_load("KeyHistory, a"),
        "Parameter #1 invalid.\n     Specifically: a"
    );
    assert_eq!(
        the_refusal_of_the_load("KeyHistory, a, a"),
        "Parameter #1 invalid.\n     Specifically: a"
    );
}

/// The label that a command of the v1 names is refused when the script
/// loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `GroupAdd` names a label in its fourth parameter -- the label of the
/// subroutine that the group runs when it has no window -- the `Hotkey` in
/// its second -- the action of the key -- and the `SetTimer` in its first --
/// the body of the timer. The label that is not there is refused with
/// "Target label does not exist.", and it names no text.
#[test]
fn the_label_that_a_command_of_the_v1_names_is_refused_at_the_load() {
    for script in [
        "GroupAdd, g, t, x, NoSuchLabel",
        "Hotkey, ^!a, NoSuchLabel",
        "SetTimer, NoSuchLabel, 1000",
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "Target label does not exist.",
            "the script is {script}"
        );
    }
}

/// The label that a command of the v1 names may be written anywhere.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// of a label does not know its case, and the label may be written before
/// the command or after it, and inside a function as well: the label of a
/// function is the label of the script.
#[test]
fn the_label_that_a_command_of_the_v1_names_may_be_written_anywhere() {
    for script in [
        "GroupAdd, g, t, x, MyLabel\nMyLabel:",
        "GroupAdd, g, t, x, mylabel\nMyLabel:",
        "GroupAdd, g, t, x, MYLABEL\nMyLabel:",
        "MyLabel:\nGroupAdd, g, t, x, MyLabel",
        "GroupAdd, g, t, x, MyLabel\nf() {\nMyLabel:\n}",
        "f() {\nGroupAdd, g, t, x, MyLabel\n}\nMyLabel:",
        "GroupAdd, g, t, x, MyLabel\nif 1 {\nMyLabel:\n}",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The text that names no label is not refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// that is empty names no label, and the percent sign is the substitution of
/// the v1: the label that comes out of it is not checked at the load.
#[test]
fn the_text_that_names_no_label_is_not_refused() {
    for script in [
        "GroupAdd, g, t, x",
        "GroupAdd, g, t, x,",
        "GroupAdd, g, t, x, %v%",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The name of a function of the script is the action of a hotkey and the
/// body of a timer.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Hotkey` and the `SetTimer` accept the name of a function of the script,
/// and the `GroupAdd` refuses it: it names a label and nothing else. The
/// function with arguments is not accepted, and the name of a built-in is
/// not either.
#[test]
fn the_name_of_a_function_of_the_script_is_the_action_of_a_hotkey() {
    for script in [
        "Hotkey, ^!a, MyFunc\nMyFunc() {\nreturn 1\n}",
        "SetTimer, MyFunc, 1000\nMyFunc() {\nreturn 1\n}",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("GroupAdd, g, t, x, MyFunc\nMyFunc() {\nreturn 1\n}"),
        "Target label does not exist."
    );
    assert_eq!(
        the_refusal_of_the_load("Hotkey, ^!a, MyFunc(1)\nMyFunc(x) {\nreturn x\n}"),
        "Target label does not exist."
    );
    assert_eq!(
        the_refusal_of_the_load("Hotkey, ^!a, MsgBox"),
        "Target label does not exist."
    );
}

/// The refusal of the label comes after the other refusals of the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the label
/// that is written twice and the call of a name that is not a function are
/// refused before the label that is not there.
#[test]
fn the_refusal_of_the_label_comes_after_the_other_refusals_of_the_load() {
    assert_eq!(
        the_refusal_of_the_load("GroupAdd, g, t, x, NoSuchLabel\nNoSuchFunction()"),
        "Call to nonexistent function.\n     Specifically: NoSuchFunction()"
    );
    assert_eq!(
        the_refusal_of_the_load("GroupAdd, g, t, x, NoSuchLabel\na:\na:"),
        "Duplicate label.\n     Specifically: a"
    );
}

/// The goto of the v1 names a label, and the label that is not there is
/// refused when the script loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the label
/// that the goto names and that is not there is refused with "Target label
/// does not exist.", and the label is named after it. The name of a label
/// does not know its case, and the percent sign is the substitution of the
/// v1: the label that comes out of it is not checked at the load.
#[test]
fn the_goto_of_the_v1_names_a_label_that_may_not_be_there() {
    assert_eq!(
        the_refusal_of_the_load("goto NoSuchLabel"),
        "Target label does not exist.\n     Specifically: NoSuchLabel"
    );
    for script in [
        "goto MyLabel\nMyLabel:",
        "goto mylabel\nMyLabel:",
        "goto %v%",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The jump of the v1 may not enter a block that does not enclose it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the label
/// of a block that does not enclose the jump is refused with "A Goto/Gosub
/// must not jump into a block that doesn't enclose it.", and the label of a
/// function is refused with the same complaint. The jump of a block to a
/// label of the top level is accepted, and the jump of a block to a label of
/// the same block too.
#[test]
fn the_jump_of_the_v1_may_not_enter_a_block_that_does_not_enclose_it() {
    for script in [
        "goto MyLabel\nif (1) {\nMyLabel:\n}",
        "goto MyLabel\ng() {\nMyLabel:\n}",
        "f() {\ngoto MyLabel\n}\nif (1) {\nMyLabel:\n}",
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "A Goto/Gosub must not jump into a block that doesn't enclose it.",
            "the script is {script}"
        );
    }
    for script in [
        "if (1) {\ngoto MyLabel\n}\nMyLabel:",
        "if (1) {\ngoto MyLabel\nMyLabel:\n}",
    ] {
        assert!(
            ahk::parse_with(script, dialect::v1()).is_ok(),
            "the script is {script}"
        );
    }
}

/// The jump of the v1 may not leave the function that it is in.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the jump
/// of a function to a label of the top level of the script is refused with
/// "Cannot jump from inside a function to outside.", and the jump of a
/// function to a label of the same function is accepted.
#[test]
fn the_jump_of_the_v1_may_not_leave_the_function_that_it_is_in() {
    assert_eq!(
        the_refusal_of_the_load("f() {\ngoto MyLabel\n}\nMyLabel:"),
        "Cannot jump from inside a function to outside."
    );
    assert!(ahk::parse_with("f() {\ngoto MyLabel\nMyLabel:\n}", dialect::v1()).is_ok());
}

/// The refusal of the goto comes after the other refusals of the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the call
/// of a name that is not a function is refused before the goto whose label
/// is not there.
#[test]
fn the_refusal_of_the_goto_comes_after_the_other_refusals_of_the_load() {
    assert_eq!(
        the_refusal_of_the_load("goto NoSuchLabel\nNoSuchFunction()"),
        "Call to nonexistent function.\n     Specifically: NoSuchFunction()"
    );
}

/// The command of the `GetKeyState` of the v1 writes the letter D or U.
///
/// Measured on the binary of v1.1.37.02: the command stores
/// the letter D or U in the variable of the caller, and the function
/// answers one or zero.
#[test]
fn the_command_of_the_get_key_state_of_the_v1_writes_the_letter_d_or_u() {
    let report = run("GetKeyState, a, Shift");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("D".into())));

    let report = run("GetKeyState, a, a");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("U".into())));
}

/// The `KeyWait` of the v1 waits for the key to come up, or to go down.
///
/// Measured on the binary of v1.1.37.02: the wait is for the key to be
/// released -- the "D" of the second parameter waits for it to go down
/// -- and the "T" of it is the timeout in seconds. The `ErrorLevel` is
/// one when the wait ran out, and zero when the key changed its state.
#[test]
fn the_key_wait_of_the_v1_waits_for_the_key_to_come_up() {
    // The key that is not down: the wait ends at once.
    let report = run("KeyWait, a\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The key that is down and the "D": the wait ends at once.
    let report = run("KeyWait, Shift, D\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The key that is down and no "D": the wait goes on until the
    // timeout, and the `ErrorLevel` is one.
    let report = run("KeyWait, Shift, T0.05\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The name of the key of the `KeyWait` of the v1 is checked when the
/// script loads.
#[test]
fn the_key_wait_of_the_v1_wants_the_name_of_a_key() {
    assert_eq!(
        the_refusal_of_the_load("KeyWait, notasakey"),
        "Parameter #1 invalid.\n     Specifically: notasakey"
    );
}

/// The failure of a command of the v1 is the `ErrorLevel` and not the
/// end of the script.
///
/// Measured on the binary of v1.1.37.02: the `SplashTextOff` with no
/// splash does nothing at all and the `ErrorLevel` stays at zero, and
/// the `URLDownloadToFile` and the `WinMenuSelectItem` of a thing that
/// is not there go on with the `ErrorLevel` of one.
#[test]
fn the_failure_of_a_command_of_the_v1_is_the_error_level_and_not_a_stop() {
    let report = run("SplashTextOff\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    let report = run("URLDownloadToFile, a, b\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("WinMenuSelectItem, Nowindow, Item1, Item2\nx := ErrorLevel");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The handle of a window is a hexadecimal text in the v1.
///
/// Measured on the binary of v1.1.37.02: the `Gui, +hwndH` writes the
/// handle of the window as a hexadecimal text with the "0x" in front of
/// it (source/var.cpp of v1.1.37.02, `Var::AssignHWND`), and the
/// `MouseGetPos` writes the window and the control the same way.
#[test]
fn the_handle_of_a_window_of_the_v1_is_a_hexadecimal_text() {
    let report = run("Gui, +hwndH\nx := H");
    assert!(report.ok, "{:?}", report.error);
    let handle = report.variables.get("h").expect("the handle of the window");
    let text = handle.to_text();
    assert!(text.starts_with("0x"), "the handle is {text}");
    // The handle is a number as well: the v1 reads the "0x" of it.
    let number = text.trim_start_matches("0x");
    assert!(
        i64::from_str_radix(number, 16).is_ok(),
        "the handle is {text}"
    );

    // The window under the pointer is written the same way.
    let report = run("MouseGetPos, x, y, w, c");
    assert!(report.ok, "{:?}", report.error);
    let window = report.variables.get("w").expect("the window under the pointer");
    if !window.to_text().is_empty() {
        assert!(
            window.to_text().starts_with("0x"),
            "the window under the pointer is {}",
            window.to_text()
        );
    }
}

/// The function of the `GetKeyState` of the v1 answers one or zero.
///
/// Measured on the binary of v1.1.37.02: the function is the
/// other form of the same name, and it answers the state of the key.
#[test]
fn the_function_of_the_get_key_state_of_the_v1_answers_one_or_zero() {
    let report = run("x := GetKeyState(\"Shift\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    let report = run("x := GetKeyState(\"a\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The command of the v1 takes the parameters that it does not need.
///
/// Measured on the binary of v1.1.37.02: the v1 ignores the
/// parameters that a command does not need, and the `GetKeyState` with
/// four parameters is accepted.
#[test]
fn the_command_of_the_get_key_state_of_the_v1_takes_the_parameters_that_it_does_not_need() {
    let report = run("GetKeyState, a, Shift, P, extra");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("D".into())));
}

/// The name of the key is checked when the script loads.
///
/// Measured on the binary of v1.1.37.02: the name that is
/// not a key is refused with "Parameter #2 invalid." and it names the text
/// that the script wrote.
#[test]
fn the_name_of_the_key_is_checked_when_the_script_loads() {
    assert_eq!(
        the_refusal_of_the_load("GetKeyState, a, zzz"),
        "Parameter #2 invalid.\n     Specifically: zzz"
    );
}

/// The names that are the keys of the v1 are accepted.
///
/// Measured on the binary of v1.1.37.02: the name of a
/// button of the mouse, the name of a function key, the name of a virtual
/// key and the name of a button of a controller are keys of the v1, and
/// the `Win` is not one of them.
#[test]
fn the_names_that_are_the_keys_of_the_v1_are_accepted() {
    for name in ["LButton", "F13", "vkFF", "Joy1", "sc01e", "2Joy1", "a"] {
        assert!(
            ahk::parse_with(&format!("GetKeyState, a, {name}"), dialect::v1()).is_ok(),
            "the name {name} is not a key"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("GetKeyState, a, Win"),
        "Parameter #2 invalid.\n     Specifically: Win"
    );
}

/// The name of the key that is a substitution is not checked.
///
/// Measured on the binary of v1.1.37.02: the name of the key
/// that comes out of the substitution is not known when the script loads.
#[test]
fn the_name_of_the_key_that_is_a_substitution_is_not_checked() {
    let report = run("x := \"Shift\"\nGetKeyState, a, %x%");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("D".into())));
}

/// The function of the `GetKeyState` of the v1 answers an empty text when
/// the name is not a key.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// fail for a name that it does not know, and it answers an empty text.
#[test]
fn the_function_of_the_get_key_state_of_the_v1_answers_an_empty_text_for_a_name_that_is_not_a_key()
{
    let report = run("x := GetKeyState(\"zzz\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

/// The function of the `GetKeyState` of the v1 takes one or two parameters.
///
/// Measured on the binary of v1.1.37.02: the call of the
/// function is refused when the script loads, and the refusal names the
/// call as it was written.
#[test]
fn the_function_of_the_get_key_state_of_the_v1_takes_one_or_two_parameters() {
    assert_eq!(
        the_refusal_of_the_load("x := GetKeyState()"),
        "Too few parameters passed to function.\n     Specifically: GetKeyState()"
    );
    assert_eq!(
        the_refusal_of_the_load("x := GetKeyState(\"Shift\", \"P\", \"T\")"),
        "Too many parameters passed to function.\n     Specifically: GetKeyState(\"Shift\", \"P\", \"T\")"
    );
}

/// The hotkey of the v1 is a line of its own, and the desktop watches it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// writes a hotkey in a line of its own, and the hotkey is registered when
/// the script loads.
#[test]
fn the_hotkey_of_the_v1_is_registered_with_the_desktop() {
    let (report, calls) = run_and_the_calls("^!a::x := 1");
    assert!(report.ok);
    assert_eq!(calls, vec!["register ^!a".to_string()]);
}

/// The name of the hotkey that is not the name of a key is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that is not a key is refused when the script loads, and the refusal
/// names the line of it.
#[test]
fn the_name_of_the_hotkey_that_is_not_a_key_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("^!zzz::x := 1"),
        "Invalid hotkey.\n     Specifically: ^!zzz::x := 1"
    );
}

/// The names that the v1 takes are the names of the keys.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// is a set of prefixes -- the `$` of the hook, the `~` of the tilde and the
/// `*` of the wildcard -- a set of modifiers and the name of a key, and the
/// word "up" may follow the name of the key.
#[test]
fn the_names_that_the_v1_takes_are_the_names_of_the_keys() {
    for name in [
        "^!a",
        "a",
        "5",
        "$^!a",
        "~^!a",
        "*a",
        "<^!a",
        "^!a up",
        "^!LButton",
        "^!Browser_Back",
        "RCtrl & RShift",
    ] {
        let script = format!("{name}::x := 1");
        let (report, calls) = run_and_the_calls(&script);
        assert!(report.ok, "{name}");
        assert_eq!(calls, vec![format!("register {name}")], "{name}");
    }
}

/// The names that the v1 does not take are refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that has a space in it is not a name, and the wildcard is only at the
/// beginning of it.
#[test]
fn the_names_that_the_v1_does_not_take_are_refused() {
    for name in [
        "^!zzz",
        "a b",
        "a*b",
        "a$",
        "a~",
        "^!a b",
        "a & b & c",
        "^a & b",
        "^!Browser Back",
    ] {
        let script = format!("{name}::x := 1");
        assert_eq!(
            the_refusal_of_the_load(&script),
            format!("Invalid hotkey.\n     Specifically: {name}::x := 1"),
            "{name}"
        );
    }
}

/// The hotkey that is declared twice is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `$`
/// and the `~` do not make the hotkey another one, and the case of the name
/// does not either. The refusal names the hotkey as the script spelled it.
#[test]
fn the_hotkey_that_is_declared_twice_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("^!a::x := 1\n^!a::y := 2"),
        "Duplicate hotkey.\n     Specifically: ^!a"
    );
    assert_eq!(
        the_refusal_of_the_load("^!a::x := 1\n^!A::y := 2"),
        "Duplicate hotkey.\n     Specifically: ^!A"
    );
    assert_eq!(
        the_refusal_of_the_load("^!a::x := 1\n$^!a::y := 2"),
        "Duplicate hotkey.\n     Specifically: $^!a"
    );
}

/// The constructs of the v1 are refused in the action of a hotkey.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `if`, the `while`, the `loop` and the `for` are refused in the action of
/// a hotkey that is written in one line, and the refusal names the line.
#[test]
fn the_constructs_of_the_v1_are_refused_in_the_action_of_a_hotkey() {
    assert_eq!(
        the_refusal_of_the_load("^!a::if (1) x := 1"),
        "Invalid single-line hotkey/hotstring.\n     Specifically: ^!a::if (1) x := 1"
    );
    assert_eq!(
        the_refusal_of_the_load("^!a::while 1 x := 1"),
        "Invalid single-line hotkey/hotstring.\n     Specifically: ^!a::while 1 x := 1"
    );
    assert_eq!(
        the_refusal_of_the_load("^!a::ifwinactive, ahk x := 1"),
        "Invalid single-line hotkey/hotstring.\n     Specifically: ^!a::ifwinactive, ahk x := 1"
    );
}

/// The body of the hotkey runs when the hotkey fires.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the body
/// of a hotkey runs with the scope of the script, and the `return` of it
/// ends the thread of the hotkey and not the script.
#[test]
fn the_body_of_the_hotkey_of_the_v1_runs_when_the_hotkey_fires() {
    let (report, _) = run_and_the_calls_with_the_fired("^!a::\nx := 1\nreturn", &["^!a"]);
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `#If` of the v1 gates the hotkey: the condition is the one in
/// effect when the hotkey is written, and the body runs only when it holds.
///
/// The condition here is the call of a function of the script: it answers
/// zero, so the hotkey that fires does not run its body.
#[test]
fn the_hotkey_of_the_v1_under_if_does_not_run_when_the_condition_is_false() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "FalseFunc() {\nreturn 0\n}\n#If FalseFunc()\n^!a::\nx := 1\nreturn",
        &["^!a"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(!report.variables.contains_key("x"));
}

/// The `#If` of the v1 with a condition that holds: the body runs.
#[test]
fn the_hotkey_of_the_v1_under_if_runs_when_the_condition_is_true() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "TrueFunc() {\nreturn 1\n}\n#If TrueFunc()\n^!a::\nx := 1\nreturn",
        &["^!a"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `#If` of the v1 that is cleared: the hotkey after it has no
/// condition and runs when it fires.
#[test]
fn the_hotkey_of_the_v1_after_the_if_is_cleared_has_no_condition() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "FalseFunc() {\nreturn 0\n}\n#If FalseFunc()\n^!a::\nx := 1\nreturn\n#If\n^!b::\ny := 2\nreturn",
        &["^!b"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("2".into())));
}

/// The `#If` of the v1 with an expression that is true: the body runs.
#[test]
fn the_hotkey_of_the_v1_under_if_expression_runs_when_true() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "#If 2 > 1\n^!a::\nx := 1\nreturn",
        &["^!a"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `#If` of the v1 with an expression that is false: the body does not
/// run.
#[test]
fn the_hotkey_of_the_v1_under_if_expression_does_not_run_when_false() {
    let (report, _) = run_and_the_calls_with_the_fired(
        "#If 1 > 2\n^!a::\nx := 1\nreturn",
        &["^!a"],
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(!report.variables.contains_key("x"));
}

/// The `RegisterCallback` answers the address of a trampoline of the pool:
/// a number that is not zero. The call of the address runs the function of
/// the script (measured on the machine with the EnumWindows of the user32).
#[test]
fn the_register_callback_answers_an_address() {
    let report = run("cb := RegisterCallback(\"MyFunc\")\nMyFunc(a, b) {\n return 1\n}");
    assert!(report.ok, "{:?}", report.error);
    match report.variables.get("cb") {
        Some(Value::Int(address)) => assert!(*address != 0),
        Some(Value::Text(address)) => {
            assert!(address.as_str().parse::<i64>().unwrap_or(0) != 0)
        }
        other => panic!("the address of the callback: {other:?}"),
    }
}

/// The fourth parameter of the `RegisterCallback` of the v1 (the
/// `EventInfo`) is kept by the pool of the callbacks, and the registry
/// answers the value of the `A_EventInfo` when the address of the callback
/// runs the function. Measured on the binary of AutoHotkey v1.1.37.02:
/// `RegisterCallback("MyFunc", "", 0, 42)` and the `DllCall` of the
/// address answer the `A_EventInfo` 42 inside `MyFunc`.
#[test]
fn the_register_callback_keeps_the_event_info() {
    let report =
        run("cb := RegisterCallback(\"MyFunc\", \"\", 0, 42)\nMyFunc() {\n return 1\n}");
    assert!(report.ok, "{:?}", report.error);
    match report.variables.get("cb") {
        Some(Value::Int(address)) => assert!(*address != 0),
        Some(Value::Text(address)) => {
            assert!(address.as_str().parse::<i64>().unwrap_or(0) != 0)
        }
        other => panic!("the address of the callback: {other:?}"),
    }
    // The callbacks that carry a `Func` object are made with the
    // `create_callback` of the desktop, so the value of the `A_EventInfo`
    // of them is recorded in the registry afterwards.
    let address = ahk::callback::register_with_event_info("qpv_event_probe", 0, Some(42));
    assert!(address != 0, "the pool of the callbacks has no place");
    assert!(ahk::callback::record_event_info(address, Some(7)));
}

/// The `Thread, Interrupt` of the v1 gates the interruptions: a window of
/// a million lines is not reached by a short loop, so the timer does not
/// run while the loop runs.
#[test]
fn the_interrupt_of_the_thread_gates_the_timers() {
    let report = run(
        "count := 0
SetTimer, TickFn, 1
Thread, Interrupt, 0, 1000000
Loop, 5 {
 x := A_Index
}

TickFn() {
 global count
 count := count + 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("count"), Some(&Value::Text("0".into())));
}

/// The code that comes after the hotkey does not run.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// section of the script that runs ends at the first hotkey of the v1.
#[test]
fn the_code_that_comes_after_the_hotkey_does_not_run() {
    let (report, _) = run_and_the_calls("^!a::\nx := 1\nreturn\ny := 2");
    assert!(report.ok);
    assert!(!report.variables.contains_key("x"));
    assert!(!report.variables.contains_key("y"));
}

/// The hotstring of the v1 that has no second pair of colons is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the line
/// of a hotstring that has no second pair of colons is not a hotstring, and
/// the v1 refuses it with "Invalid hotkey." and the line of it.
#[test]
fn the_hotstring_of_the_v1_that_has_no_second_pair_of_colons_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("::x := 1"),
        "Invalid hotkey.\n     Specifically: ::x := 1"
    );
}

/// The tail of the `if` of the v1 is parsed and is not run.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if`
/// of the v1 takes the text that the condition does not reach -- the
/// parameters of the command -- and it does not run it: the `if (1)
/// FileDelete, marker.txt` leaves the file where it is. The body of the
/// `if` is the line that comes next.
#[test]
fn the_tail_of_the_if_of_the_v1_is_parsed_and_is_not_run() {
    // The command of the tail did not run, and the body of the `if` ran.
    let (report, calls) = run_and_the_calls("if (1), FileDelete, nothere\ny = 6");
    assert!(report.ok);
    assert!(calls.is_empty());
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The body of the `if` does not run when the condition is false.
    let (report, calls) = run_and_the_calls("if (0), FileDelete, nothere\ny = 6");
    assert!(report.ok);
    assert!(calls.is_empty());
    assert!(!report.variables.contains_key("y"));
}

/// The legacy form of the `if` of the v1 takes a tail.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `if 1, FileDelete, nothere` runs nothing, and the body of the `if` is
/// the line that comes next.
#[test]
fn the_legacy_form_of_the_if_of_the_v1_takes_a_tail() {
    let (report, calls) = run_and_the_calls("if 1, FileDelete, nothere\ny = 6");
    assert!(report.ok);
    assert!(calls.is_empty());
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The tail of the `if` of the v1 that ends with an operator takes the line
/// that comes with it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if
/// (1), FileAppend, A, *` takes the line that comes with it, the way an
/// expression of the v1 continues, and the line that comes is not a
/// statement of its own: the body of the `if` is the line after it.
#[test]
fn the_tail_of_the_if_of_the_v1_that_ends_with_an_operator_takes_the_line_that_comes() {
    // The star of the `FileAppend` is an operator, and the line that comes
    // is a part of the tail.
    let report = run("if (1), FileAppend, tail, *\nFileAppend, taken, *\ny = 6");
    assert!(report.ok);
    assert!(report.output.is_empty());
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The tail of the `if` of the v1 does not take the line of the `else`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `else`
/// is the other side of the `if` and not a part of the tail, and the `if`
/// that has no body under it is refused with "ELSE with no matching IF".
#[test]
fn the_tail_of_the_if_of_the_v1_does_not_take_the_line_of_the_else() {
    let error = ahk::parse_with(
        "if (1) FileAppend, tail, *\nelse FileAppend, other, *",
        dialect::v1(),
    )
    .expect_err("the else has no if");
    assert_eq!(error.message, "ELSE with no matching IF");
}

/// The `else` of the v1 takes no parameter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// that comes right after the `else` is the body of it -- the `else
/// FileAppend, hello, *` runs the command and not a parameter -- and the
/// `else` that has no `if` before it is refused at the load.
#[test]
fn the_else_of_the_v1_takes_no_parameter() {
    let error = ahk::parse_with("else FileAppend, hello, *", dialect::v1())
        .expect_err("the else has no if");
    assert_eq!(error.message, "ELSE with no matching IF");
}

/// The legacy `if` of the v1 compares a variable with the text of the rest
/// of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// = 1 + 1` compares the value of `x` with the text "1 + 1", and the
/// condition is false. The text of the right side is not an expression.
#[test]
fn the_legacy_if_of_the_v1_compares_a_variable_with_the_text_of_the_line() {
    // The number and the number are the same value.
    let report = run("x = 1\nif x = 1\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The text of the right side is not an expression: the "1 + 1" is a text
    // and not the number two.
    let report = run("x = 1\nif x = 1 + 1\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The quotes of the text are a part of it.
    let report = run("x = 1\nif x = \"1\"\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The text of the legacy assignment is a text, and the comparison of it
    // is a comparison of texts.
    let report = run("x = abc\nif x = abc\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The legacy `if` of the v1 has no brace on the line of the condition.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// legacy `if` has no One True Brace: the brace that comes after the
/// condition on its line is a part of the text of the condition, the block is
/// not opened, and the brace that closes it is unexpected.
#[test]
fn the_legacy_if_of_the_v1_has_no_brace_on_the_line_of_the_condition() {
    assert_eq!(
        the_refusal_of_the_load("if x = 1 {\ny = 6\n}"),
        "Unexpected \"}\""
    );
}

/// The legacy `if` of the v1 takes the block on the line that comes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the block
/// that comes on the line that comes is the body of the legacy `if`, and the
/// body runs when the comparison holds.
#[test]
fn the_legacy_if_of_the_v1_takes_the_block_on_the_line_that_comes() {
    let report = run("x = 1\nif x = 1\n{\ny = 6\n}");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The legacy `if` of the v1 takes a number as the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the names
/// of the v1 may begin with a number, and the number that comes first in the
/// legacy `if` is the name of a variable: the `if 1 = 1` compares the
/// variable "1" with the text "1", and the variable "1" has no value, and
/// the condition is false.
#[test]
fn the_legacy_if_of_the_v1_takes_a_number_as_the_name_of_a_variable() {
    // The variable "1" has no value, and the empty text is not the text "1".
    let report = run("if 1 = 1\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The empty text is less than the text "0", and the condition is true.
    let report = run("if 1 < 0\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The variable "00" has no value either.
    let report = run("if 00 = 00\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The number with the letters of the hex is a name, and the line is the
    // legacy form: the variable "0x0" has no value.
    let report = run("if 0x0 = 0x0\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The number with a point is not a name, and the line is the form of the
    // expression: the comparison is true.
    let report = run("if 1.0 = 1.0\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The legacy form has no brace: the block is not opened, and the brace
    // that closes it is unexpected.
    assert_eq!(
        the_refusal_of_the_load("if 1 = 1 {\ny = 6\n}"),
        "Unexpected \"}\""
    );
}

/// The variable of the v1 that is named "0" holds the text "0".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// variable that is named "0" holds the text "0" when it has no value, and
/// the `if 0 = 0` is true because of it. The zero is not less than itself.
#[test]
fn the_variable_of_the_v1_that_is_named_zero_holds_the_text_zero() {
    let report = run("if 0 = 0\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("if 0 < 0\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The number of the right side is the number: the "00" is the zero.
    let report = run("if 0 = 00\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The forms of the legacy `if` of the v1 take a number as the name of a
/// variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if 0
/// between -1 and 1` is true, because the variable "0" holds the text "0",
/// and the `if 1 in 1` is false, because the variable "1" has no value.
#[test]
fn the_forms_of_the_legacy_if_of_the_v1_take_a_number_as_the_name() {
    let report = run("if 0 between -1 and 1\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("if 1 in 1\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The substitution of the v1 reads the variable that is named "0".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `%0%`
/// of a command is the variable "0", and it holds the text "0" when it has
/// no value.
#[test]
fn the_substitution_of_the_v1_reads_the_variable_that_is_named_zero() {
    let report = run("FileAppend, %0%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0".to_string()]);
}

/// The equal sign of the legacy `if` of the v1 ignores the case.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// = abc` is true when the value of `x` is "ABC", and the `if x != abc` is
/// false.
#[test]
fn the_equal_sign_of_the_legacy_if_of_the_v1_ignores_the_case() {
    let report = run("x := \"ABC\"\nif x = abc\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"ABC\"\nif x != abc\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The double equal of the legacy `if` of the v1 is the equal sign and the
/// text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the legacy
/// `if` reads the operator from the source, and the `==` is not one of the
/// operators of it: the `=` is the operator, and the second equal sign is a
/// part of the text. The `if x == 1` compares the value of `x` with the
/// text "= 1", and the condition is false.
#[test]
fn the_double_equal_of_the_legacy_if_of_the_v1_is_the_equal_sign_and_the_text() {
    let report = run("x = 1\nif x == 1\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The different operator of the v1 is the not equal of the v2.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// knows the `<>`, which is the `!=` of the v2, and the v2 does not know it:
/// the `x <> 1` of the v2 is refused with a missing operand.
#[test]
fn the_different_operator_of_the_v1_is_the_not_equal_of_the_v2() {
    let report = run("x = 1\nif x <> 2\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let error = ahk::parse_with("y := x <> 1", dialect::v2())
        .expect_err("the v2 does not know the different operator");
    assert_eq!(error.message, "Missing operand.\n     Specifically: <> 1");
}

/// The text of the legacy `if` of the v1 goes through the substitution.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// = %y%` compares the value of `x` with the value of `y`.
#[test]
fn the_text_of_the_legacy_if_of_the_v1_goes_through_the_substitution() {
    let report = run("y = 1\nx = 1\nif x = %y%\nz = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("z"), Some(&Value::Text("6".into())));
}

/// The v2 refuses the text that follows the condition of the `if`.
///
/// Measured on the binary of v2.0.19: the body of the `if` of
/// the v2 is on the line that comes, and the text that is on the line of
/// the condition is refused with "Unexpected \"If\"".
#[test]
fn the_v2_refuses_the_text_that_follows_the_condition_of_the_if() {
    let error = ahk::parse_with("if (1) FileAppend, hello, *", dialect::v2())
        .expect_err("the v2 refuses the text that follows the condition");
    assert_eq!(error.message, "Unexpected \"If\"");
}
/// The `in` of the legacy `if` of the v1 asks whether the value of the
/// variable is one of the items of the list.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// in a, b` asks whether the value of `x` is "a" or " b" -- the spaces around
/// the commas are a part of the item -- and the comparison is always a
/// comparison of texts: the number 1 is the text "1", and it is not the item
/// "11.0".
#[test]
fn the_in_of_the_legacy_if_of_the_v1_asks_whether_the_value_is_in_the_list() {
    let report = run("x = 1\nif x in 1, 2\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The space that comes after the comma is a part of the item, and the
    // value "2" is not the item " 2".
    let report = run("x = 2\nif x in 1, 2\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // Without the space, the item is "2".
    let report = run("x = 2\nif x in 1,2\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The `contains` of the legacy `if` of the v1 asks whether the text of the
/// value has the text of the item in it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// contains a, b` asks whether the text of `x` has "a" or " b" in it, and
/// the text of the value is the text of the number when the value is one.
#[test]
fn the_contains_of_the_legacy_if_of_the_v1_asks_whether_the_text_has_the_item() {
    let report = run("x := \"abc\"\nif x contains b, c\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"abc\"\nif x contains z\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The text of the number 12345 has the text "234" in it.
    let report = run("x = 12345\nif x contains 234\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The `between` of the legacy `if` of the v1 asks whether the value of the
/// variable is between the two bounds.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the bounds
/// are in the range, and the comparison is a comparison of numbers when the
/// value and the two bounds are numbers, and a comparison of texts otherwise.
#[test]
fn the_between_of_the_legacy_if_of_the_v1_asks_whether_the_value_is_in_the_range() {
    let report = run("x = 2\nif x between 1 and 3\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The bounds are in the range.
    let report = run("x = 1\nif x between 1 and 3\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The bounds that are the other way round hold nothing.
    let report = run("x = 2\nif x between 3 and 1\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The texts are compared as texts.
    let report = run("x := \"b\"\nif x between a and c\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The `not` of the forms of the legacy `if` of the v1 turns the answer
/// around.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// not in a, b` is the `if x in a, b` with the other answer, and the same is
/// true of the `contains` and of the `between`.
#[test]
fn the_not_of_the_forms_of_the_legacy_if_of_the_v1_turns_the_answer_around() {
    let report = run("x = 1\nif x not in a, b\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"abc\"\nif x not contains z\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x = 1\nif x not between 2 and 3\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The list of the legacy `if` of the v1 keeps the commas that are two in a
/// row.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: two commas
/// in a row are one comma in the item, and the item goes on: the `if x in
/// a,,b` asks whether the value of `x` is "a,b". Three commas in a row are
/// one comma in the item and one that separates the items.
#[test]
fn the_list_of_the_legacy_if_of_the_v1_keeps_the_commas_that_are_two_in_a_row() {
    let report = run("x := \"a,b\"\nif x in a,,b\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"a,\"\nif x in a,,,b\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("x := \"a,,\"\nif x in a,,,b\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The texts of the forms of the legacy `if` of the v1 go through the
/// substitution.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// in %y%` asks whether the value of `x` is the value of `y`, and the bound
/// of the `between` is a text and not the name of a variable.
#[test]
fn the_texts_of_the_forms_of_the_legacy_if_of_the_v1_go_through_the_substitution() {
    let report = run("x = 2\ny = 2\nif x in %y%\nz = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("z"), Some(&Value::Text("6".into())));

    // The bound is the text "y" and not the value of the variable `y`.
    let report = run("x = 1\ny = 1\nif x between y and 2\nz = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("z"));
}

/// The forms of the legacy `if` of the v1 follow the sense of the case.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the sense
/// of the case says whether the letters of the texts are the same, and the
/// `in`, the `contains` and the `between` follow it.
#[test]
fn the_forms_of_the_legacy_if_of_the_v1_follow_the_sense_of_the_case() {
    let report = run("x := \"ABC\"\nif x in abc\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("StringCaseSense, On\nx := \"ABC\"\nif x in abc\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The equal sign of the legacy `if` of the v1 follows the sense of the case.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the equal
/// sign of the legacy `if` is the comparison of the sense of the case, and not
/// the one of the equal sign of an expression: the `if x = abc` is false when
/// the sense of the case is On and the value of `x` is "ABC".
#[test]
fn the_equal_sign_of_the_legacy_if_of_the_v1_follows_the_sense_of_the_case() {
    let report = run("x := \"ABC\"\nif x = abc\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    let report = run("StringCaseSense, On\nx := \"ABC\"\nif x = abc\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The list of the legacy `if` of the v1 is refused at the load when it is
/// not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if x
/// in` is refused with "\"in\" requires at least 2 parameters.", and the
/// line that follows names the line of the condition up to the word.
#[test]
fn the_list_of_the_legacy_if_of_the_v1_is_refused_at_the_load_when_it_is_not_there() {
    let error =
        ahk::parse_with("if x in", dialect::v1()).expect_err("the list of the in is not there");
    assert_eq!(
        error.message,
        "\"in\" requires at least 2 parameters.\n     Specifically: if x"
    );

    let error = ahk::parse_with("if x contains", dialect::v1())
        .expect_err("the list of the contains is not there");
    assert_eq!(
        error.message,
        "\"contains\" requires at least 2 parameters.\n     Specifically: if x"
    );

    let error = ahk::parse_with("if x not in", dialect::v1())
        .expect_err("the list of the not in is not there");
    assert_eq!(
        error.message,
        "\"not in\" requires at least 2 parameters.\n     Specifically: if x"
    );
}

/// The `between` of the legacy `if` of the v1 is refused at the load when
/// the word `and` is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// complaint is "BETWEEN requires the word AND.", and the line that follows
/// is the line of the condition with the word of the form replaced by a comma
/// and the bound at the end of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the word
/// of the form is replaced by a comma and by the spaces that keep the length
/// of the line, and the bound that is not there is padded too: the "if x
/// between" is refused with the six spaces that the word of the form takes.
#[test]
fn the_between_of_the_legacy_if_of_the_v1_is_refused_at_the_load_without_the_word_and() {
    let error =
        ahk::parse_with("if x between 1", dialect::v1()).expect_err("the word and is not there");
    assert_eq!(
        error.message,
        "BETWEEN requires the word AND.\n     Specifically: if x ,       1"
    );

    let error =
        ahk::parse_with("if x between", dialect::v1()).expect_err("the word and is not there");
    assert_eq!(
        error.message,
        "BETWEEN requires the word AND.\n     Specifically: if x ,      "
    );
}

/// The tail of the `if` of the v1 that takes the line leaves the `if`
/// without a body.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the tail
/// that ends with an operator takes the line that comes with it, and the `if`
/// has no body then: the statement that comes after the tail is a statement
/// of its own, and it runs whether the condition is true or false.
#[test]
fn the_tail_of_the_if_of_the_v1_that_takes_the_line_leaves_the_if_without_a_body() {
    // The statement that comes after the tail runs with the condition true.
    let report = run("if (1) FileAppend, tail, *\nFileAppend, taken, *\nFileAppend, after, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["after".to_string()]);

    // And it runs with the condition false too.
    let report = run("if (0) FileAppend, tail, *\nFileAppend, taken, *\nFileAppend, after, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["after".to_string()]);
}

/// The condition of the `if` of the v1 is evaluated when the tail takes
/// the line that comes with it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// condition is evaluated even when the `if` has no body, and the statement
/// that comes after the tail sees the effect of it.
#[test]
fn the_condition_of_the_if_of_the_v1_is_evaluated_when_the_tail_takes_the_line() {
    let report =
        run("x := 0\nif (x := 1) FileAppend, tail, *\nFileAppend, taken, *\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The `else` that comes right after the tail of the `if` of the v1 is
/// the other side of the `if`, and its body runs always.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the body
/// of the `else` runs whether the condition is true or false, and the tree
/// puts it in the two sides of the `if` so that it runs in both of them.
#[test]
fn the_else_after_the_tail_of_the_if_of_the_v1_is_the_other_side_and_runs_always() {
    // The body of the `else` runs with the condition true.
    let report = run("if (1) FileAppend, tail, *\nFileAppend, taken, *\nelse FileAppend, other, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["other".to_string()]);

    // And it runs with the condition false too.
    let report = run("if (0) FileAppend, tail, *\nFileAppend, taken, *\nelse FileAppend, other, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["other".to_string()]);
}

/// The `else` that comes after the tail of the `if` of the v1 is refused
/// when a statement comes between them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `else`
/// belongs to the `if` that is right above it, and the statement that comes
/// between the tail and the `else` leaves the `else` with no `if`.
#[test]
fn the_else_after_the_tail_of_the_if_of_the_v1_is_refused_when_a_line_comes_between() {
    let error = ahk::parse_with(
        "if (1) FileAppend, tail, *\nFileAppend, taken, *\nFileAppend, between, *\nelse FileAppend, other, *",
        dialect::v1(),
    )
    .expect_err("the else has no if");
    assert_eq!(error.message, "ELSE with no matching IF");
}

/// The text of a condition of the v1 is a number when the v1 reads it as
/// one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// of a condition is a number when the syntax of the v1 accepts it, and the
/// condition is false when that number is zero: the "00" is false, and the
/// "0.0" is false. The exponent of the v1 needs the point of the number,
/// and the "0e1" is a text and not a number.
#[test]
fn the_text_of_a_condition_of_the_v1_is_a_number_when_the_v1_reads_it_as_one() {
    // The zeros in front of the number are a part of it.
    let report = run("if (\"00\")\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The point of the number is a part of it.
    let report = run("if (\"0.0\")\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The hex of the v1 is a number.
    let report = run("if (\"0x0\")\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The exponent of the v1 needs the point of the number, and the "0e1" is a text.
    let report = run("if (\"0e1\")\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The text that is not a number is true.
    let report = run("if (\"a\")\ny = 6");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));

    // The empty text is false.
    let report = run("if (\"\")\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    // The concatenation of two zeros is the text "00", and it is a number of zero.
    let report = run("if (0) 0\ny = 6");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));
}

/// The `!` of the v1 sees the text that was written as a string and the
/// value of a variable as a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// that was written between quotes is a string, and a string is true when
/// it is not empty: the `!("00")` is zero. The value of a variable is a
/// number when it can be one, and the `!x` with `x` holding "00" is one.
#[test]
fn the_not_of_the_v1_sees_the_text_that_was_written_as_a_string() {
    // The text that was written is a string, and it is true.
    let report = run("x := !(\"00\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The empty text is false.
    let report = run("x := !(\"\")");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The value of a variable is a number, and the zero is false.
    let report = run("y := \"00\"\nx := !y");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The value of a variable that is not a number is true.
    let report = run("y := \"a\"\nx := !y");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The `&&` and the `||` of the v1 answer one and zero.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `&&`
/// and the `||` of the v1 answer one and zero, and not the operand: the
/// `"a" && "b"` is 1. The v2 answers the operand.
#[test]
fn the_and_and_the_or_of_the_v1_answer_one_and_zero() {
    // The text that was written is a string.
    let report = run("x := \"a\" && \"b\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));

    // The value of a variable is a number.
    let report = run("y := \"00\"\nx := y && y");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));

    // The `||` of a zero and of a letter.
    let report = run("x := 0 || \"a\"");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `if` and the `while` may come inside the line of the condition of an
/// `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `if (0) if (1) x := 1` is accepted, and the construct that comes inside
/// the line has no body of its own: its condition is a part of the
/// condition that holds it, and the line that comes after is the body of the
/// `if` that holds it.
#[test]
fn the_control_flow_may_come_inside_the_condition_of_the_if_of_the_v1() {
    // The assignment that comes after the `if` is not a body of it: it is
    // evaluated whether the condition of it is true or false.
    let report = run("x := 99\nif (0) if (1) x := 1\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    // And it is evaluated when the condition of it is false.
    let report = run("x := 99\nif (0) if (0) x := 1\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    // The `while` comes inside the line the same way.
    let report = run("x := 99\nif (0) while (0) x := 1\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The `if` that comes inside the line of the condition of the v1 has no
/// body of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the line
/// that comes next is the body of the `if` that holds it, and the condition
/// of the whole is the truth of the text of the line: the `if (0) if (1)` is
/// true, and the `if (0) if (0)` is false.
#[test]
fn the_if_that_comes_inside_the_line_of_the_condition_has_no_body_of_its_own() {
    // The condition of the `if` that comes inside the line is true, and the
    // line that comes next runs.
    let report = run("if (0) if (1)\nFileAppend, [body], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[body]".to_string()]);

    // And it is false, and the line that comes next does not run.
    let report = run("if (0) if (0)\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The number that opens a statement of the v1 is the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `0 := 9` writes the variable "0", and the `0 = 9` writes it too. The
/// number is a name only where the statement may write: the `x := 0 + 3` is
/// the sum of two numbers, and the variable "0" keeps the value it had.
#[test]
fn the_number_that_opens_a_statement_of_the_v1_is_the_name_of_a_variable() {
    // The assignment writes the variable that the number names, and the
    // value is the pure number: the text that was written.
    let report = run("0 := 9");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("9".into())));

    // The equal sign of the v1 writes it too, and it reads the value as a
    // number.
    let report = run("0 = 9");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("9".into())));

    // Inside an expression the number is a number.
    let report = run("0 := 4\nx := 0 + 3");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("3".into())));
    assert_eq!(report.variables.get("0"), Some(&Value::Text("4".into())));
}

/// The increment of the v1 moves the variable that the number names.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `0++`
/// is the increment of the variable "0", and the `++0` is the increment of it
/// too. The space does not tell the operator apart: the `0 ++` is the
/// increment as well.
#[test]
fn the_increment_of_the_v1_moves_the_variable_that_the_number_names() {
    // The increment that comes after the name.
    let report = run("0 := 1\n0++");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("2".into())));

    // The decrement that comes after the name.
    let report = run("0 := 1\n0--");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("0".into())));

    // The space does not tell the operator apart.
    let report = run("0 := 1\n0 ++");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("2".into())));

    // The increment that comes before the name.
    let report = run("0 := 1\n++0");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("2".into())));

    // And the decrement that comes before it.
    let report = run("0 := 1\n--0");
    assert!(report.ok);
    assert_eq!(report.variables.get("0"), Some(&Value::Text("0".into())));
}

/// The increment of the v1 reads the value that is there as a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `a++`
/// of a variable that has no value is one, and the `a++` of the "abc" is one
/// too: the text that is not a number is the number zero, the way the
/// operators that write a variable read it.
#[test]
fn the_increment_of_the_v1_reads_the_value_that_is_there_as_a_number() {
    // The variable that has no value is the number zero.
    let report = run("a++");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("1".into())));

    // And the text that is not a number is the number zero as well.
    let report = run("a := \"abc\"\na++");
    assert!(report.ok);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("1".into())));
}

/// A statement that is only the name that begins with a number holds no
/// action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `0`
/// alone is a line that holds no action, and the line is named with it.
#[test]
fn the_statement_of_a_name_that_begins_with_a_number_holds_no_action() {
    assert_eq!(
        the_refusal_of_the_load("0"),
        "This line does not contain a recognized action.\n     Specifically: 0"
    );
}

/// The items that come after the comma of the line of the condition of the
/// `if` of the v1 are evaluated.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `if (0) x := 1, y := 3` writes the variable "y", and it writes it
/// whether the condition is true or false. The value of the items does not
/// count for the truth of the condition: the `if (0) x := 0, y := 3` does
/// not run the body of the `if`.
#[test]
fn the_items_that_come_after_the_comma_of_the_condition_of_the_v1_are_evaluated() {
    // The item is evaluated, and the body of the `if` runs: the truth of the
    // condition is the truth of the text of the line, "01".
    let report = run("if (0) x := 1, y := 3\nFileAppend, [body], *\nFileAppend, [%x% %y%], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec!["[body]".to_string(), "[1 3]".to_string()]
    );

    // The value of the item does not count for the truth: the text of the
    // condition is "00", and the body of the `if` does not run.
    let report = run("if (0) x := 0, y := 3\nFileAppend, [body], *\nFileAppend, [%x% %y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0 3]".to_string()]);

    // The call of an item runs.
    let report = run("if (0) x := 1, x := StrLen(\"abc\")\nFileAppend, [body], *");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("3".into())));

    // And the increment of an item runs too.
    let report = run("if (0) x := 1, x++\nFileAppend, [body], *");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // Every item runs, in the order of them.
    let report = run("if (0) x := 1, y := 3, z := 4\nFileAppend, [body], *");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("3".into())));
    assert_eq!(report.variables.get("z"), Some(&Value::Text("4".into())));
}

/// The command of the v1 is not run by the items of the tail of the `if`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if
/// (0) x := 1, FileDelete, nothere` asks the machine nothing. The name of
/// the command is a variable when it is read as an expression, and the
/// variable has no value.
#[test]
fn the_command_of_the_v1_is_not_run_by_the_items_of_the_tail_of_the_if() {
    let (report, calls) = run_and_the_calls("if (0) x := 1, FileDelete, nothere\ny = 6");
    assert!(report.ok);
    assert!(calls.is_empty());
    assert_eq!(report.variables.get("y"), Some(&Value::Text("6".into())));
}

/// The item of the tail of the `if` of the v1 takes the line that comes with
/// it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if
/// (0) x := 1, y := 3` with a `+ 4` under it writes the variable "y" with
/// the value 7: the expression of the v1 continues on the line that comes.
#[test]
fn the_item_of_the_tail_of_the_if_of_the_v1_takes_the_line_that_comes() {
    let report = run("if (0) x := 1, y := 3\n+ 4\nFileAppend, [body], *");
    assert!(report.ok);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("7".into())));
}

/// The message of the bracket of the v1 is the name of it alone.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "Missing \")\"" and the line of the script is not under it, and the
/// bracket that closes nothing is an "Unexpected \")\"" with nothing under it
/// either.
#[test]
fn the_message_of_the_bracket_of_the_v1_is_the_name_of_it_alone() {
    // The parenthesis that is not closed.
    assert_eq!(the_refusal_of_the_load("x := (1"), "Missing \")\"");

    // The parenthesis of the condition that is not closed.
    assert_eq!(the_refusal_of_the_load("if (1"), "Missing \")\"");

    // The bracket that closes nothing.
    assert_eq!(the_refusal_of_the_load("x := )"), "Unexpected \")\"");

    // And the brace.
    assert_eq!(the_refusal_of_the_load("x := }"), "Unexpected \"}\"");
}

/// The message of the text that is not closed is the text that was read.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "Missing close-quote" and names the text that was read -- the
/// `"abc` -- and not the line of the script.
#[test]
fn the_message_of_the_text_that_is_not_closed_is_the_text_that_was_read() {
    assert_eq!(
        the_refusal_of_the_load("x := \"abc"),
        "Missing close-quote\n     Specifically: \"abc"
    );
}

/// The construct of the v1 may have no body.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if
/// (1)` that is the last line of the script is a script that loads, and the
/// `while (0)` that is the last line of it is a script that loads too.
#[test]
fn the_construct_of_the_v1_may_have_no_body() {
    // The `if` that has no body.
    let report = run("if (1)");
    assert!(report.ok);

    // The `while` that has no body.
    let report = run("while (0)");
    assert!(report.ok);

    // The `else` that has no body.
    let report = run("if (0)\nFileAppend, [body], *\nelse");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // And the `else` that has no body, when the condition is true.
    let report = run("if (1)\nFileAppend, [body], *\nelse");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[body]".to_string()]);
}

/// The assignment of the v1 that has no value writes the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `y :=`
/// writes the empty text, and the line that comes is a statement of its own:
/// the `y :=` with a `3 + 4` under it is a line that holds no action.
#[test]
fn the_assignment_of_the_v1_that_has_no_value_writes_the_empty_text() {
    // The assignment that has no value, and the line that comes is a
    // statement of its own.
    let report = run("y :=\nFileAppend, [body], *\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[body]".to_string(), "[]".to_string()]);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));

    // The line that comes holds no action, and the v1 refuses it.
    assert_eq!(
        the_refusal_of_the_load("y :=\n3 + 4"),
        "This line does not contain a recognized action.\n     Specifically: 3 + 4"
    );
}

/// The count of the `Loop` of the v1 is a number and not an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the count
/// of the `Loop` of the v1 is the text that the script wrote, and the loop is
/// skipped when the text is not a number.
#[test]
fn the_count_of_the_loop_of_the_v1_is_a_number() {
    // The number is the count.
    let report = run("x := 0\nloop 3 {\nFileAppend, [x], *\nx++\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec![
            "[x]".to_string(),
            "[x]".to_string(),
            "[x]".to_string(),
            "[3]".to_string()
        ]
    );

    // The variable is not a number, and the loop is a loop of files whose
    // pattern is the text "n": no file has that name, and the loop has no
    // turn.
    let report = run("n := 3\nx := 0\nloop n {\nFileAppend, [x], *\nx++\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0]".to_string()]);

    // The hex is a number.
    let report = run("x := 0\nloop 0x3 {\nFileAppend, [x], *\nx++\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec![
            "[x]".to_string(),
            "[x]".to_string(),
            "[x]".to_string(),
            "[3]".to_string()
        ]
    );

    // The variable of the script is the count.
    let report =
        run("n := 3\nx := 0\nloop %n% {\nFileAppend, [x], *\nx++\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec![
            "[x]".to_string(),
            "[x]".to_string(),
            "[x]".to_string(),
            "[3]".to_string()
        ]
    );
}

/// The words of the v1 may be the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the words
/// of the v1 are not reserved: the `while := 5` writes the variable "while",
/// and the `x := while` reads it.
#[test]
fn the_words_of_the_v1_may_be_the_name_of_a_variable() {
    // The word that writes a variable.
    let report = run("while := 5\nFileAppend, [%while%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The word that is read.
    let report = run("while := 5\nx := while\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The `else` writes a variable too.
    let report = run("else := 5\nFileAppend, [%else%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The `is` is a name of the v1 and not an operator.
    let report = run("is := 5\nx := is\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The values are not the name of a variable.
    assert_eq!(
        the_refusal_of_the_load("true := 5"),
        "Not allowed as an output variable.\n     Specifically: true"
    );
}

/// The values of the v1 may be side by side.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not ask for the space that tells two values apart: the `x := "a"5`
/// is the text `a5`, and the `x := 5 3` is the text `53`.
#[test]
fn the_values_of_the_v1_may_be_side_by_side() {
    // The text and the number side by side.
    let report = run("x := \"a\"5\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[a5]".to_string()]);

    // The two numbers side by side.
    let report = run("x := 5 3\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[53]".to_string()]);
}

/// The quote of the v1 escapes itself.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `"a""b"` is the text `a"b`.
#[test]
fn the_quote_of_the_v1_escapes_itself() {
    let report = run("x := \"a\"\"b\"\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[a\"b]".to_string()]);
}

/// The name of the v1 may not carry a quote.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// of a variable of the v1 may not carry a quote, and the complaint of the
/// v1 names the name: "The following variable name contains an illegal
/// character:". The name is the symbol that comes with the word.
#[test]
fn the_name_of_the_v1_may_not_carry_a_quote() {
    // The name of a variable that is read.
    assert_eq!(
        the_refusal_of_the_load("x := a\"b\""),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );

    // The target of an assignment.
    assert_eq!(
        the_refusal_of_the_load("a\"b\" := 5"),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );

    // The number that is the name of a variable.
    assert_eq!(
        the_refusal_of_the_load("x := 5\"a\""),
        "The following variable name contains an illegal character:\n\"5\"a\"\""
    );

    // The symbol is the one that comes with the word.
    assert_eq!(
        the_refusal_of_the_load("x := a\"b\"x"),
        "The following variable name contains an illegal character:\n\"a\"b\"x\""
    );

    // The name of a command of the v1 is a text, and the v1 does not refuse
    // it.
    let report = run("FileAppend, a\"b\", *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["a\"b\"".to_string()]);

    // And the name of a function is not a variable.
    assert_eq!(
        the_refusal_of_the_load("a\"b\"(1)"),
        "Call to nonexistent function.\n     Specifically: a\"b\"(1)"
    );
}

/// The line that comes with the tail of the `if` of the v1 is an action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if
/// (0) x := 1, FileAppend, A, *` with a `B` under it is a "This line does
/// not contain a recognized action. Specifically: B".
#[test]
fn the_line_that_comes_with_the_tail_of_the_if_of_the_v1_is_an_action() {
    // The line that holds no action.
    assert_eq!(
        the_refusal_of_the_load("if (0) x := 1, FileAppend, A, *\nB"),
        "This line does not contain a recognized action.\n     Specifically: B"
    );

    // The line that holds an expression.
    assert_eq!(
        the_refusal_of_the_load("if (0) x := 1, FileAppend, A, *\n3 + 4"),
        "This line does not contain a recognized action.\n     Specifically: 3 + 4"
    );

    // And the line that holds an action is a part of the tail: the body of
    // the `if` does not run.
    let report =
        run("if (0) x := 1, FileAppend, A, *\nFileAppend, [body], *\nFileAppend, [mark], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[mark]".to_string()]);
}

/// The character that is illegal in an expression of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "The leftmost character above is illegal in an expression." and
/// names the symbol that begins at the character -- the `;c` of the
/// `x := 1;c`. The v2 says "Illegal character in expression." and names the
/// rest of the expression.
#[test]
fn the_illegal_character_of_the_v1_names_the_symbol() {
    // The semicolon that is glued to the token that comes before it.
    assert_eq!(
        the_refusal_of_the_load("x := 1;c"),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );

    // The symbol ends at the space.
    assert_eq!(
        the_refusal_of_the_load("x := 1; y := 2"),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;"
    );

    // And at the punctuation.
    assert_eq!(
        the_refusal_of_the_load("x := 1;(c)"),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;"
    );
    assert_eq!(
        the_refusal_of_the_load("x := 1;c,d"),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );

    // The point and the semicolon are a part of the symbol.
    assert_eq!(
        the_refusal_of_the_load("x := 1;c."),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c."
    );
    assert_eq!(
        the_refusal_of_the_load("x := 1;c;"),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c;"
    );
}

/// The single quote is not a text in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// single quote begins a symbol, and the symbol is refused where an
/// expression wants an operand -- the `x := 'abc'` is refused with "The
/// leftmost character above is illegal in an expression.". The v2 reads the
/// text between the single quotes.
#[test]
fn the_single_quote_is_not_a_text_in_the_v1() {
    // The value of an expression.
    assert_eq!(
        the_refusal_of_the_load("x := 'abc'"),
        "The leftmost character above is illegal in an expression.\n     Specifically: 'abc'"
    );

    // The symbol ends at the space.
    assert_eq!(
        the_refusal_of_the_load("x := 'a b'"),
        "The leftmost character above is illegal in an expression.\n     Specifically: 'a"
    );

    // The name of a call is not a variable, but the character that begins it
    // is illegal in an expression.
    assert_eq!(
        the_refusal_of_the_load("'abc'(1)"),
        "The leftmost character above is illegal in an expression.\n     Specifically: 'abc'"
    );

    // The target of an assignment is a name, and the name carries the quote.
    assert_eq!(
        the_refusal_of_the_load("'abc' := 5"),
        "The following variable name contains an illegal character:\n\"'abc'\""
    );

    // The statement that holds the symbol alone is a line that holds no
    // action.
    assert_eq!(
        the_refusal_of_the_load("'abc'"),
        "This line does not contain a recognized action.\n     Specifically: 'abc'"
    );

    // The name of a command of the v1 is a text, and the v1 does not refuse
    // it.
    let report = run("FileAppend, 'abc', *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["'abc'".to_string()]);
}

/// The `for` of the v1 walks the keys of an array.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `for`
/// of the v1 gives the key to the first name that is not empty -- the `for
/// i in [10,20]` gives 1 and 2 to the `i` -- and it walks nothing when the
/// source is not an array: the `for i in 5` has no turn and it does not
/// fail.
#[test]
fn the_for_of_the_v1_walks_the_keys_of_an_array() {
    // The one name.
    let report = run("for i in [10,20]\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string(), "[2]".to_string()]);

    // The key and the value.
    let report = run("for k, v in [10,20]\nFileAppend, [%k%=%v%], *");
    assert!(report.ok);
    assert_eq!(
        report.output,
        vec!["[1=10]".to_string(), "[2=20]".to_string()]
    );

    // The second name alone gets the key.
    let report = run("for , v in [10,20]\nFileAppend, [%v%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string(), "[2]".to_string()]);

    // The source that is not an array is no turn, and it does not fail.
    let report = run("for i in 5\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The rest of the line after the source is dropped.
    let report = run("for i in 1,2,3\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The `for` of the v1 names the word that is missing.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "This \"For\" is missing its \"in\".".
#[test]
fn the_for_of_the_v1_names_the_word_that_is_missing() {
    assert_eq!(
        the_refusal_of_the_load("for i [1,2]"),
        "This \"For\" is missing its \"in\".\n     Specifically: for i [1,2]"
    );
    assert_eq!(
        the_refusal_of_the_load("for in [1,2]"),
        "This \"For\" is missing its \"in\".\n     Specifically: for in [1,2]"
    );
}

/// The escape of the v1 is the backtick, and the character that follows it is
/// what it stands for.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `a of
/// the v1 is a bell, and the `s is the letter itself: the v1 has no `s. The
/// escape of a text is expanded, and the escape of the parameter of a command
/// is expanded too.
#[test]
fn the_escape_of_the_v1_is_expanded() {
    // The `a of the v1 is a bell.
    let report = run("x := \"a`ab\"\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[a\u{7}b]".to_string()]);

    // The `s of the v1 is the letter itself.
    let report = run("x := \"a`sb\"\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[asb]".to_string()]);

    // The parameter of a command is a text, and the escape is expanded there
    // too.
    let report = run("FileAppend, a`sb, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["asb".to_string()]);

    // The escape that carries a comma is a literal: the parameter is one.
    let report = run("FileAppend, a`,b, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["a,b".to_string()]);

    // The escape that carries an operator is the operator that comes after
    // the name.
    let report = run("x := 1`+2\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);
}

/// The name of the v1 may carry the escape, and the escape is expanded before
/// the name is looked at.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `a`c`
/// is the name "ac", and the `x := a`b` is the name "a<backspace>", which is
/// not a legal name of a variable.
#[test]
fn the_name_of_the_v1_may_carry_the_escape() {
    // The name that the escape made.
    let report = run("a`c := 5\nx := a`c\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);

    // The name that carries an illegal character is refused where the name
    // is a variable.
    assert_eq!(
        the_refusal_of_the_load("x := a`b"),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );

    // The target of an assignment is a variable.
    assert_eq!(
        the_refusal_of_the_load("a`b := 5"),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );

    // The number of the v1 may be the name of a variable, and it may carry
    // the escape.
    assert_eq!(
        the_refusal_of_the_load("x := 5`b"),
        "The following variable name contains an illegal character:\n\"5\u{8}\""
    );

    // The escape that carries nothing is dropped: the name is the name that
    // comes before it.
    let report = run("x := a`");
    assert!(report.ok);

    // The name that begins with the escape is the name that the escape made.
    assert_eq!(
        the_refusal_of_the_load("x := `b"),
        "The following variable name contains an illegal character:\n\"\u{8}\""
    );
}

/// The backtick that the escape carries is an illegal character in an
/// expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `x :=
/// a``b` is refused with the symbol that begins at the backtick that the
/// escape carries, and the target of an assignment is a name: the `a``b := 5`
/// is refused with the name that the escape made.
#[test]
fn the_backtick_that_the_escape_carries_is_illegal_in_an_expression() {
    // The symbol that begins at the backtick that the escape carries.
    assert_eq!(
        the_refusal_of_the_load("x := a``b"),
        "The leftmost character above is illegal in an expression.\n     Specifically: `b"
    );

    // The member of the name is a part of the symbol.
    assert_eq!(
        the_refusal_of_the_load("x := a``b.c"),
        "The leftmost character above is illegal in an expression.\n     Specifically: `b.c"
    );

    // The target of an assignment is a name, and the complaint of the v1
    // names it.
    assert_eq!(
        the_refusal_of_the_load("a``b := 5"),
        "The following variable name contains an illegal character:\n\"a`b\""
    );

    // The statement that holds the name alone is a line that holds no
    // action, and the source of it is the text that the script wrote.
    assert_eq!(
        the_refusal_of_the_load("a``b"),
        "This line does not contain a recognized action.\n     Specifically: a``b"
    );
}

/// The escape of the v1 does not protect the quote of a text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `x :=
/// "a`"b"` is the text "a" and the name `b"`, which is not a legal name of a
/// variable.
#[test]
fn the_escape_of_the_v1_does_not_protect_the_quote_of_a_text() {
    // The text ends at the quote that the escape carries, and the backtick
    // is not a part of it.
    let report = run("x := \"a`\"\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[a]".to_string()]);

    // The name that comes after the text carries the quote, and the v1
    // refuses it.
    assert_eq!(
        the_refusal_of_the_load("x := \"a`\"b\""),
        "The following variable name contains an illegal character:\n\"b\"\""
    );
}

/// The `if` of the v1 has no name of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if`
/// alone is refused with '"" requires at least 1 parameter. Specifically: if',
/// and the name of it is empty. The other words that want a parameter name
/// themselves: the `until` alone is refused with '"Until" requires at least 1
/// parameter. Specifically: until'.
#[test]
fn the_if_of_the_v1_has_no_name_of_its_own() {
    assert_eq!(
        the_refusal_of_the_load("if"),
        "\"\" requires at least 1 parameter.\n     Specifically: if"
    );
    assert_eq!(
        the_refusal_of_the_load("until"),
        "\"Until\" requires at least 1 parameter.\n     Specifically: until"
    );
}

/// The `until` of the v1 is the condition of the loop.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `until`
/// is the statement that comes right after the body of a loop, and it is the
/// condition that ends it: the body runs, and the condition is read after
/// every turn of it.
#[test]
fn the_until_of_the_v1_is_the_condition_of_the_loop() {
    // The condition is read after every turn, and the loop ends when it is
    // true.
    let report = run("i := 0\nLoop 3\ni := i + 1\nUntil i == 2\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    // The condition that is never true lets the loop run to the end.
    let report = run("i := 0\nLoop 3\ni := i + 1\nUntil 0\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);

    // The loop without a count goes on until the condition is true.
    let report = run("i := 0\nLoop\ni := i + 1\nUntil i == 2\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    // The body that is a block is followed by the condition too.
    let report = run("i := 0\nLoop 3 {\ni := i + 1\n}\nUntil i == 2\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}

/// The `until` of the v1 that no loop takes is refused at the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `until`
/// that no loop takes is refused with "UNTIL with no matching LOOP", and the
/// refusal is made when the load is over: the error of a line that comes
/// later is the one that is reported.
#[test]
fn the_until_of_the_v1_that_no_loop_takes_is_refused() {
    // The `until` that is not after the body of a loop.
    assert_eq!(
        the_refusal_of_the_load("Until 1"),
        "UNTIL with no matching LOOP"
    );

    // The `until` that is the body of the loop is not after it.
    assert_eq!(
        the_refusal_of_the_load("Loop 3\nUntil 1"),
        "UNTIL with no matching LOOP"
    );

    // The `until` that is inside a block is not after the body either.
    assert_eq!(
        the_refusal_of_the_load("Loop 3 {\nUntil 1\n}"),
        "UNTIL with no matching LOOP"
    );

    // The `until` that comes after another statement is not the condition of
    // the loop.
    assert_eq!(
        the_refusal_of_the_load("Loop 3\ni := 1\nx := 2\nUntil 1"),
        "UNTIL with no matching LOOP"
    );

    // The refusal waits for the end of the load: the error of the line that
    // comes later is the one that is reported.
    assert_eq!(
        the_refusal_of_the_load("Until 1\nthis is not valid"),
        "This line does not contain a recognized action.\n     Specifically: this is not valid"
    );
}

/// The `until` of the v1 may be the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `until := 2` writes the variable "until", and it is not the condition of
/// the loop that comes before it.
#[test]
fn the_until_of_the_v1_may_be_the_name_of_a_variable() {
    let report = run("i := 0\nLoop 3\ni := i + 1\nuntil := 2\nFileAppend, [%i%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);
}

/// The call of a name that is not a function takes the rest of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads the rest of the line as text when the name of the call is not a
/// function, and the refusal of the call is the only one of the line: the
/// `MyFunc() { return 2 }` is refused with "Call to nonexistent function.
/// Specifically: MyFunc() { return 2 }", and the brace of it is not refused.
#[test]
fn the_call_of_a_name_that_is_not_a_function_takes_the_rest_of_the_line() {
    assert_eq!(
        the_refusal_of_the_load("MyFunc() { return 2 }"),
        "Call to nonexistent function.\n     Specifically: MyFunc() { return 2 }"
    );

    // The definition whose body is on the same line is a call.
    assert_eq!(
        the_refusal_of_the_load("f(a) { return a }"),
        "Call to nonexistent function.\n     Specifically: f(a) { return a }"
    );

    // The brace that opens a block is not a part of the text that the
    // refusal names, and the definition that has no body is a call.
    assert_eq!(
        the_refusal_of_the_load("zzz(1) {"),
        "Call to nonexistent function.\n     Specifically: zzz(1)"
    );

    // The definition that has a body is a definition.
    let report = run("zzz(1) {\n}");
    assert!(report.ok);

    // The brace of an expression is a part of the text.
    assert_eq!(
        the_refusal_of_the_load("x := abc(c) {"),
        "Call to nonexistent function.\n     Specifically: abc(c) {"
    );

    // The name of a command of the v1 is not a function.
    assert_eq!(
        the_refusal_of_the_load("FileAppend(\"hello\", \"*\")"),
        "Call to nonexistent function.\n     Specifically: FileAppend(\"hello\", \"*\")"
    );
}

/// The name of a parameter of the v1 may begin with a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `f(1)
/// {` is a definition, and the parameter of it is the variable "1": the
/// `f(7)` writes 7 in it.
#[test]
fn the_name_of_a_parameter_of_the_v1_may_begin_with_a_number() {
    let report = run("f(1) {\n    FileAppend, %1%, *\n}\nf(7)");
    assert!(report.ok);
    assert_eq!(report.output, vec!["7".to_string()]);
}

/// The v1 knows the name of a function that the script defines further down.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `f(1) { return 2 }` is refused with "Unexpected "{" when f is a function
/// of the script, and the `MyFunc() { return 2 }` is refused with "Call to
/// nonexistent function." when it is not. The name of the function is known
/// before the lines of the script are read.
#[test]
fn the_v1_knows_the_name_of_a_function_that_is_defined_further_down() {
    assert_eq!(
        the_refusal_of_the_load("f(1) { return 2 }\nf(a) {\n    return a\n}"),
        "Unexpected \"{\""
    );
}

/// The brace that opens the body of a construct of the v1 names the brace.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `if 1
/// { return 2 }` and the `while 0 { return 2 }` are refused with
/// "Unexpected "{". The v2 names the construct that opens the body.
#[test]
fn the_brace_that_opens_the_body_of_a_construct_of_the_v1_names_the_brace() {
    assert_eq!(
        the_refusal_of_the_load("if 1 { return 2 }"),
        "Unexpected \"{\""
    );
    assert_eq!(
        the_refusal_of_the_load("while 0 { return 2 }"),
        "Unexpected \"{\""
    );
}

/// The failure of the condition of the v1 is not reported.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not report the failure of the condition of an `if` or of a `while`:
/// the `if := 5`, the `if 1 := 5`, the `if 1/0` and the `if x.y` are
/// accepted, the condition is false, and the body of the construct does not
/// run. The failure of a bracket that is not closed is reported: the `if (x`
/// is refused with "Missing ")"".
#[test]
fn the_failure_of_the_condition_of_the_v1_is_not_reported() {
    // The condition that is an assignment that cannot be made.
    let report = run("if := 5\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    let report = run("if 1 := 5\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The condition that fails at the run.
    let report = run("if 1/0\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    let report = run("if x.y\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The while of the v1.
    let report = run("while 1/0\nFileAppend, [body], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The bracket that is not closed is reported.
    assert_eq!(the_refusal_of_the_load("if (x"), "Missing \")\"");
    assert_eq!(the_refusal_of_the_load("if [1"), "Missing \"]\"");
}

/// The write of a property of a value that is not an object is dropped in the
/// v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 does
/// not refuse it: the `a.b := 5` is accepted when the `a` has no value, when
/// the `a` is a text and when the `a` is a number, and the write is dropped.
/// The write of a member of an object is kept.
///
/// The v2 refuses the write with "This value of type "String" has no property
/// named "b"."
#[test]
fn the_write_of_a_property_of_a_value_that_is_not_an_object_is_dropped_in_the_v1() {
    // The value that has no value.
    let report = run("a.b := 5\nFileAppend, %a%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The text.
    let report = run("a := \"text\"\na.b := 5\nFileAppend, %a%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["text".to_string()]);

    // The number.
    let report = run("a := 5\na.b := 6\nFileAppend, %a%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);

    // The member of a member.
    let report = run("a.b.c := 5\nFileAppend, ok, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["ok".to_string()]);

    // The write of a member of an object is kept.
    let report = run("a := {}\na.b := 5\nx := a.b\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The operand that is not there is the empty text in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not refuse the expression whose operand is not there: the `x := 1 +`
/// and the `x := not` are accepted, and the value of the expression is the
/// empty text. The operand that is not there poisons the operation that
/// holds it: the `not (1 +)` is the empty text, and not the one that the
/// `not` of the empty text answers.
///
/// The `&&` and the `||` are the exception: when the left side decides, the
/// answer is one or zero.
#[test]
fn the_operand_that_is_not_there_is_the_empty_text_in_the_v1() {
    // The sum that has no operand.
    let report = run("x := 1 +\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The not that has no operand.
    let report = run("x := not\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The and that has no operand.
    let report = run("x := 1 and\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The or that has no operand, and the left side that decides.
    let report = run("x := 1 or\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);

    // The and whose left side decides.
    let report = run("x := 0 and\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0".to_string()]);

    // The operand that is not there poisons the operation that holds it.
    let report = run("x := not (1 +)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The bracket that closes the value is the operand that is not there.
    let report = run("x := (1 +)\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);

    // The bracket that closes nothing is refused.
    assert_eq!(the_refusal_of_the_load("x := )"), "Unexpected \")\"");
}

/// The word that is an operator takes the value of the right side in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the word
/// that begins the expression has no left operand, and it takes the value of
/// the right one: the `x := and 2` is one, and the `x := or 2` is one. The
/// word alone is the operand that is not there, and the value of the
/// expression is the empty text.
#[test]
fn the_word_that_is_an_operator_takes_the_value_of_the_right_side_in_the_v1() {
    let report = run("x := and 2\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);

    let report = run("x := or 0\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["0".to_string()]);

    // The word alone is the empty text.
    let report = run("x := and\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["".to_string()]);
}

/// The line that begins with the operator holds no action in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.",
/// and it names the whole line: the `not` names the "not", and the `not 1`
/// names the "not 1".
#[test]
fn the_line_that_begins_with_the_operator_holds_no_action_in_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("not"),
        "This line does not contain a recognized action.\n     Specifically: not"
    );
    assert_eq!(
        the_refusal_of_the_load("and 2"),
        "This line does not contain a recognized action.\n     Specifically: and 2"
    );
    assert_eq!(
        the_refusal_of_the_load("or"),
        "This line does not contain a recognized action.\n     Specifically: or"
    );
}

/// The line that ends with an operator does not continue in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// merges the line that BEGINS with an operator with the one before it, and
/// not the other way round: the `x := 1 +` and the `2` that comes after it
/// are two lines, and the `2` is refused with "This line does not contain a
/// recognized action.". The comma does not continue the line either.
#[test]
fn the_line_that_ends_with_an_operator_does_not_continue_in_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("x := 1 +\n2"),
        "This line does not contain a recognized action.\n     Specifically: 2"
    );
    assert_eq!(
        the_refusal_of_the_load("x := 1,\n2"),
        "This line does not contain a recognized action.\n     Specifically: 2"
    );

    // The line that begins with an operator is merged with the one before it.
    let report = run("x := 1\n+ 2\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["3".to_string()]);
}

/// The call that takes the operand that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the call
/// that takes the operand that is not there is the operand that is not there:
/// the `StrLen(1 +)` is the empty text, and not the zero that the `StrLen` of
/// the empty text answers. The argument that is in the second place and the
/// one that is in the middle of the list are the same, and the call of a
/// function of the script and the call of a method are the same.
#[test]
fn the_call_that_takes_the_operand_that_is_not_there_is_the_empty_text_in_the_v1() {
    // The built-in that takes it.
    let report = run("x := StrLen(1 +)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The built-in that takes it in the second place.
    let report = run("x := SubStr(\"abc\", 1 +)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The built-in that takes it in the middle of the list.
    let report = run("x := SubStr(\"abc\", 1 +, 1)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The function of the script that takes it.
    let report = run("f(a) {\n  return a\n}\nx := f(1 +)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // The method of a class of the script that takes it.
    let report = run(
        "class C {\n  Method(a) {\n    return a\n  }\n}\no := new C\nx := o.Method(1 +)\nFileAppend, [%x%], *",
    );
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The member of the operand that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// property and the item of the value that holds the operand that is not
/// there are the operand that is not there: the `f(1 +).y` is the empty text,
/// and so is the `f(1 +)[1]`.
#[test]
fn the_member_of_the_operand_that_is_not_there_is_the_empty_text_in_the_v1() {
    let report = run("f(a) {\n  return a\n}\nx := f(1 +).y\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    let report = run("f(a) {\n  return a\n}\nx := f(1 +)[1]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The function that returns the operand that is not there returns the empty
/// text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the value
/// of the function that returns the operand that is not there is the empty
/// text, and the variable that holds it has a value: the `IsSet(x)` is one.
#[test]
fn the_function_that_returns_the_operand_that_is_not_there_returns_the_empty_text_in_the_v1() {
    let report = run("f() {\n  return 1 +\n}\nx := f()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    let report = run("f() {\n  return 1 +\n}\nx := f()\ny := IsSet(x)\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The property that takes the operand that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the value
/// of the property that takes the operand that is not there is the empty
/// text, and the `not` of it is the one that the `not` of the empty text
/// answers. The sum of it is the empty text too.
#[test]
fn the_property_that_takes_the_operand_that_is_not_there_is_the_empty_text_in_the_v1() {
    let report = run("o := {}\no.x := 1 +\ny := o.x\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    let report = run("o := {}\no.x := 1 +\ny := not o.x\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    let report = run("o := {}\no.x := 1 +\ny := o.x + 1\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The literal that holds the operand that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the literal
/// of an array and the literal of an object that hold the operand that is not
/// there are the operand that is not there: the `a := [1 +]` is not an
/// object, and the `IsObject(a)` is zero. The item of it is the empty text,
/// and so is the item that is not there.
#[test]
fn the_literal_that_holds_the_operand_that_is_not_there_is_the_empty_text_in_the_v1() {
    let report = run("a := [1 +]\ny := IsObject(a)\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0]".to_string()]);

    let report = run("a := [1 +]\nx := a[1]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    let report = run("a := [1 +]\nx := a[2]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);

    let report = run("o := {x: 1 +}\ny := IsObject(o)\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0]".to_string()]);
}

/// The condition that holds the operand that is not there is false.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// condition that holds the operand that is not there is false, and the body
/// of the construct does not run. The `or` whose left side decides is the
/// same.
#[test]
fn the_condition_that_holds_the_operand_that_is_not_there_is_false_in_the_v1() {
    let report = run("if 1 +\ny := 1\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    let report = run("while 1 +\ny := 1\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    let report = run("if 0 or\ny := 1\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert!(!report.variables.contains_key("y"));

    let report = run("if 1 or\ny := 1\nFileAppend, [%y%], *");
    assert!(report.ok);
    assert!(report.variables.contains_key("y"));
}

/// The return of the v1 that carries a name that is not legal is refused
/// with the name.
///
/// Measured on the binary of v1.1.37.02: the v1 reads the
/// parameter of the return before it refuses the return, and so the name
/// that is not legal is the first refusal: the `return a"b` is refused with
/// "The following variable name contains an illegal character: "a"b"".
#[test]
fn the_return_of_the_v1_that_carries_a_name_that_is_not_legal_is_refused_with_the_name() {
    assert_eq!(
        the_refusal_of_the_load("return a\"b"),
        "The following variable name contains an illegal character:\n\"a\"b\""
    );
}

/// The return of the v1 that carries a value outside a function is refused.
///
/// Measured on the binary of v1.1.37.02: the v1 has the rule
/// of the blank parameter: the `return hello`, the `return 5` and the
/// `return a b` are refused with "Return's parameter should be blank except
/// inside a function.". The refusal is at the load.
#[test]
fn the_return_of_the_v1_that_carries_a_value_outside_a_function_is_refused() {
    for script in ["return hello", "return 5", "return a b"] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "Return's parameter should be blank except inside a function."
        );
    }
}

/// The return of the v1 alone is accepted.
///
/// Measured on the binary of v1.1.37.02: the `return` alone
/// is a script that loads, and it ends at once. The return of a function
/// carries a value, and the function returns it.
#[test]
fn the_return_of_the_v1_alone_is_accepted() {
    let report = run("return");
    assert!(report.ok);
    assert!(report.output.is_empty());

    let report = run("f() {\nreturn 5\n}\nx := f()");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("5".into())));
}

/// The object literal of the v1 that has no property names the key.
///
/// Measured on the binary of v1.1.37.02: the v1 refuses the
/// `a := {1 +}` with "Missing "key:" in object literal.", and the v2 says
/// "Missing "propertyname:" in object literal.". The refusal is at the load.
#[test]
fn the_object_literal_of_the_v1_that_has_no_property_names_the_key() {
    assert_eq!(
        the_refusal_of_the_load("a := {1 +}"),
        "Missing \"key:\" in object literal."
    );
}

/// The object literal of the v1 that has a property is accepted.
///
/// Measured on the binary of v1.1.37.02: the `a := {b: 1}` is
/// a script that loads, and the `a := {}` is one too.
#[test]
fn the_object_literal_of_the_v1_that_has_a_property_is_accepted() {
    let report = run("a := {b: 1}");
    assert!(report.ok);
    assert!(report.output.is_empty());

    let report = run("a := {}");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The loop of the v1 that has no body ends the script.
///
/// Measured on the binary of v1.1.37.02: the v1 takes the body
/// of a loop from the statement that comes next, and the script that has
/// none ends at the loop: the `loop` that is the last line of the script
/// ends the script at once, and the tree does not go on until the guard rail
/// says "the script ran more than 20000 statements".
#[test]
fn the_loop_of_the_v1_that_has_no_body_ends_the_script() {
    let report = run("loop");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The loop of the v1 that has a count and no body goes on the number of
/// times.
///
/// Measured on the binary of v1.1.37.02: the `loop 3` that is
/// the last line of the script goes on three times, and the script ends
/// after them.
#[test]
fn the_loop_of_the_v1_that_has_a_count_and_no_body_goes_on_the_number_of_times() {
    let report = run("loop 3");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The while of the v1 that has no body ends the script.
///
/// Measured on the binary of v1.1.37.02: the `while 1` that is
/// the last line of the script ends the script at once, and the tree stops
/// it with the guard rail of the turns.
#[test]
fn the_while_of_the_v1_that_has_no_body_ends_the_script() {
    let report = run("while 1");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The loop of the v1 that has a body goes on.
///
/// Measured on the binary of v1.1.37.02: the `loop 3` with the
/// body that counts goes on three times, and the value of the counter is
/// three.
#[test]
fn the_loop_of_the_v1_that_has_a_body_goes_on() {
    let report = run("n := 0\nloop 3\nn := n + 1");
    assert!(report.ok);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("3".into())));
}

/// The brace that opens the body of the loop of the v1 is the one that is at
/// the end of the line.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `loop {`
/// opens the body of the loop and the loop goes on until a break, and the
/// `loop 3 {` opens it with three turns.
#[test]
fn the_brace_of_the_body_of_the_loop_of_the_v1_is_the_one_at_the_end_of_the_line() {
    // The loop without a count goes on until the break.
    let report = run("x := 0\nloop {\nx := x + 1\nbreak\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    // The count of the loop is the text that is before the brace.
    let report = run("x := 0\nloop 3 {\nx := x + 1\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);

    // The command of the v1 takes the count after a comma.
    let report = run("x := 0\nLoop, 3 {\nx := x + 1\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);

    // The command without a count goes on until the break.
    let report = run("x := 0\nLoop, {\nx := x + 1\nbreak\n}\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The text that follows the brace of the loop of the v1 is the text of the
/// count.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the brace
/// that opens the body of the loop of the v1 is the one that is at the end of
/// the line, and the text that follows it on the line is the text of the
/// count: the `loop { break }` is a loop of files whose pattern is the text
/// "{ break }", and it has no turn.
#[test]
fn the_text_that_follows_the_brace_of_the_loop_of_the_v1_is_the_text_of_the_count() {
    // The pattern is the text "{ break }", and no file has that name: the
    // loop has no turn, and the body of it is the line that comes next.
    let report = run("x := 0\nloop { break }\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The count is the text "3 { break }", and it is not a number.
    let report = run("x := 0\nloop 3 { break }\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert!(report.output.is_empty());

    // The command of the v1 takes the count after a comma.
    let report = run("x := 0\nLoop, 3 { break }\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert!(report.output.is_empty());
}

/// The condition of the while of the v1 comes after a comma.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `While, n < 2` is the while of the v1, and the body of it is the line that
/// comes next or the block that the brace opens. The condition that is not
/// there is refused at the load.
#[test]
fn the_condition_of_the_while_of_the_v1_comes_after_a_comma() {
    // The body of the while is the line that comes next.
    let report = run("n := 0\nWhile, n < 2\nn := n + 1\nFileAppend, [%n%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    // The brace of the line opens the body of the while.
    let report = run("n := 0\nWhile, n < 2 {\nn := n + 1\n}\nFileAppend, [%n%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    // The condition that is not there is refused at the load.
    assert_eq!(
        the_refusal_of_the_load("While,"),
        "\"While\" requires at least 1 parameter.\n     Specifically: While,"
    );

    // The brace that is not at the end of the line is refused at the load.
    assert_eq!(
        the_refusal_of_the_load("While, n < 2 { n := n + 1 }"),
        "Unexpected \"{\""
    );
}

/// The word "true" alone holds no action of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: true", and the line that begins with the word is the one
/// that is named.
#[test]
fn the_true_alone_holds_no_action_of_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("true"),
        "This line does not contain a recognized action.\n     Specifically: true"
    );

    // The line that has more names the whole line.
    assert_eq!(
        the_refusal_of_the_load("true + 1"),
        "This line does not contain a recognized action.\n     Specifically: true + 1"
    );

    // The comment is not a part of the line that is named.
    assert_eq!(
        the_refusal_of_the_load("true ; a comment"),
        "This line does not contain a recognized action.\n     Specifically: true"
    );

    // The word is a value when it is on the right side of an assignment.
    let report = run("x := true\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The word "false" alone holds no action of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: false", and the line that begins with the word is the one
/// that is named.
#[test]
fn the_false_alone_holds_no_action_of_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("false"),
        "This line does not contain a recognized action.\n     Specifically: false"
    );

    // The line that has more names the whole line.
    assert_eq!(
        the_refusal_of_the_load("false + 1"),
        "This line does not contain a recognized action.\n     Specifically: false + 1"
    );

    // The word is a value when it is on the right side of an assignment.
    let report = run("x := false\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0]".to_string()]);
}

/// The word "global" alone holds no action of the v1 at the top level of the
/// script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: global". The `global` alone is the mode of a function, and
/// the script is not a function.
#[test]
fn the_global_alone_holds_no_action_of_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("global"),
        "This line does not contain a recognized action.\n     Specifically: global"
    );

    // The `global` with a name is a declaration of the script, and it is
    // accepted.
    ahk::parse_with("global x", dialect::v1()).expect("the declaration of the script");
}

/// The words "local" and "static" alone hold no action of the v1 at the top
/// level of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: local" and with the "static". The `local` and the `static`
/// are declarations of a function, and the script is not a function.
#[test]
fn the_local_and_the_static_alone_hold_no_action_of_the_v1() {
    assert_eq!(
        the_refusal_of_the_load("local"),
        "This line does not contain a recognized action.\n     Specifically: local"
    );
    assert_eq!(
        the_refusal_of_the_load("static"),
        "This line does not contain a recognized action.\n     Specifically: static"
    );
}

/// The declaration of the v1 that is outside a function holds no action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: local x", and the declaration that is named is the whole
/// declaration: the "local x := 1" is named the "local x := 1".
#[test]
fn the_declaration_of_the_v1_that_is_outside_a_function_holds_no_action() {
    assert_eq!(
        the_refusal_of_the_load("local x"),
        "This line does not contain a recognized action.\n     Specifically: local x"
    );
    assert_eq!(
        the_refusal_of_the_load("static x"),
        "This line does not contain a recognized action.\n     Specifically: static x"
    );
    assert_eq!(
        the_refusal_of_the_load("local x := 1"),
        "This line does not contain a recognized action.\n     Specifically: local x := 1"
    );
    assert_eq!(
        the_refusal_of_the_load("static x := 1"),
        "This line does not contain a recognized action.\n     Specifically: static x := 1"
    );
}

/// The declaration that has no name of the v1 is the first statement of the
/// body of the function.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `local`
/// alone and the `static` alone are accepted when they are the first
/// statement of the body of the function, and they declare nothing. The
/// `global` alone is the mode of the function, and it is accepted the same
/// way.
#[test]
fn the_declaration_with_no_name_of_the_v1_is_the_first_statement_of_the_function() {
    ahk::parse_with("f() {\n    local\n}", dialect::v1())
        .expect("the declaration with no name is the first statement");
    ahk::parse_with("f() {\n    static\n}", dialect::v1())
        .expect("the declaration with no name is the first statement");
    ahk::parse_with("f() {\n    global\n}", dialect::v1()).expect("the mode of the function");
}

/// The declaration that has no name of the v1 that is not the first statement
/// of the body of the function holds no action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the line with "This line does not contain a recognized action.\n
/// Specifically: local", and the declaration that is named is the one that
/// has no name.
#[test]
fn the_declaration_with_no_name_that_is_not_the_first_statement_holds_no_action() {
    assert_eq!(
        the_refusal_of_the_load("f() {\n    x := 1\n    local\n}"),
        "This line does not contain a recognized action.\n     Specifically: local"
    );
    assert_eq!(
        the_refusal_of_the_load("f() {\n    x := 1\n    static\n}"),
        "This line does not contain a recognized action.\n     Specifically: static"
    );
    assert_eq!(
        the_refusal_of_the_load("f() {\n    x := 1\n    global\n}"),
        "This line does not contain a recognized action.\n     Specifically: global"
    );
    // The declaration that has a name is not the first statement, and the
    // one that has no name comes after it: it is refused the same way.
    assert_eq!(
        the_refusal_of_the_load("f() {\n    local x\n    local\n}"),
        "This line does not contain a recognized action.\n     Specifically: local"
    );
}

// The new cases of the tail of a call whose name is a function of the script.
// They are for crates/ahk/tests/v1.rs, and they use the helpers that are
// there: `run(...)` and `the_refusal_of_the_load(...)`.
//
// Measured on the binary of AutoHotkey v1.1.37.02. The probes
// are in egm-review/probe_v1_call_tail.py, egm-review/probe_v1_call_tail2.py,
// egm-review/probe_v1_call_tail3.py, egm-review/probe_v1_call_tail4.py and
// egm-review/probe_v1_call_tail5.py.

/// The tail of a call of the v1 whose name is a function is text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads the tail of a statement as a list of items, and an item that is not
/// an expression is a text: it is the parameter of a command, and the v1 does
/// not run it and does not refuse it. The `f(1) FileAppend, [tail], *` runs
/// the call and nothing else, and the load does not fail.
#[test]
fn the_tail_of_a_call_of_the_v1_whose_name_is_a_function_is_text() {
    // The command of the tail does not run, and the call does.
    let report = run("f(a) {\n    FileAppend, [f], *\n    return a\n}\nf(1) FileAppend, [tail], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[f]".to_string()]);

    // The name of the command is a variable when the tail is read as an
    // expression, and the variable has no value.
    let report = run("f(a) {\n    FileAppend, [f], *\n    return a\n}\nf(1) FileAppend, [tail]");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[f]".to_string()]);

    // The function that takes no argument is a function as well.
    let report = run("g() {\n    FileAppend, [g], *\n}\ng() tail");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[g]".to_string()]);

    // The name of a function that the script defines further down is known
    // when the line is read.
    let report =
        run("f(1) tail\nFileAppend, [end], *\nf(a) {\n    FileAppend, [f], *\n    return a\n}");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[f]".to_string(), "[end]".to_string()]);

    // The built-in is a function as well, and the tail of it is text.
    let report = run("StrLen(\"a\") FileAppend, [tail], *\nFileAppend, [end], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[end]".to_string()]);
}

/// The items of the tail of a call of the v1 that are expressions run.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the items
/// of the tail are expressions, and they are evaluated: the `f(1) x := 2`
/// writes the variable "x", and the `f(1) x := 2, y := 3` writes the two.
/// The text that is not an expression is not run, and the load does not fail.
#[test]
fn the_items_of_the_tail_of_a_call_of_the_v1_that_are_expressions_run() {
    // The assignment of the tail writes the variable.
    let report = run("f(a) {\n    return a\n}\nf(1) x := 2");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // The two assignments of the tail write the two variables.
    let report = run("f(a) {\n    return a\n}\nf(1) x := 2, y := 3");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("3".into())));

    // The text that comes after the assignment does not fail the load.
    let report = run("f(a) {\n    return a\n}\nf(1) x := 2, *");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("2".into())));

    // The call of the tail runs as well.
    let report = run("f(a) {\n    FileAppend, [f], *\n    return a\n}\nf(1) f(2)");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[f]".to_string(), "[f]".to_string()]);
}

/// The tail of a call of the v1 whose name is not a function is named.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads the rest of the line as text when the name of the call is not a
/// function, and the refusal of the call is the only one of the line: the
/// name of the refusal is the whole of the tail.
#[test]
fn the_tail_of_a_call_of_the_v1_whose_name_is_not_a_function_is_named() {
    assert_eq!(
        the_refusal_of_the_load("nosuch(1) FileAppend, [tail], *"),
        "Call to nonexistent function.\n     Specifically: nosuch(1) FileAppend, [tail], *"
    );
}

/// The list of a statement of the v1 holds the text that is not an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the rule is
/// the one of the tail of the call, and it holds the list that follows an
/// assignment as well: the `x := 1, FileAppend, [tail], *` writes the "x" and
/// writes nothing else, and the load does not fail.
#[test]
fn the_list_of_a_statement_of_the_v1_holds_the_text_that_is_not_an_expression() {
    // The assignment of the statement runs, and the command of the list does
    // not.
    let report = run("x := 1, FileAppend, [tail], *\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);

    // The text of the list is not an expression, and the load does not fail.
    let report = run("x := 1, *\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The v2 refuses the tail of a call that is not a list.
///
/// Measured on the binary of v2.0.19: the v2 reads the tail of
/// a statement as the list of v1, and the item of the list that is not an
/// expression is a "Syntax error.".
#[test]
fn the_v2_refuses_the_tail_of_a_call_that_is_not_a_list() {
    let error = ahk::parse_with("f(1) FileAppend, [tail], *", dialect::v2())
        .expect_err("the v2 refuses the item of the list that is not there");
    assert_eq!(error.message, "Syntax error.\n     Specifically: *");
}

/// The name that the script builds and that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not refuse the name that is not there: it creates the variable of
/// that name and reads it, and the answer is the empty text. The `a := 1`
/// and the `x := %a%` read the variable "1", and the `x` is the empty text.
#[test]
fn the_name_that_the_script_builds_and_that_is_not_there_is_the_empty_text_in_the_v1() {
    let report = run("a := 1\nx := %a%\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The name that the script builds and that is there is read.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// of the value of the variable is the name of the variable that the
/// expression reads: the `a := 1` and the `1 := 99` and the `x := %a%` read
/// the variable "1", and the `x` is ninety-nine.
#[test]
fn the_name_that_the_script_builds_and_that_is_there_is_read_in_the_v1() {
    let report = run("a := 1\n1 := 99\nx := %a%\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[99]".to_string()]);
}

/// The name of an unset variable that the script builds is blank and refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 (`76a2e1d3`): when
/// `ZZNUM` has no value in the script or the environment, `x := %ZZNUM%`
/// builds a blank dynamic name and ends the thread with "This dynamic
/// variable is blank.".
#[test]
fn the_name_of_the_environment_that_the_script_builds_is_the_empty_text_in_the_v1() {
    let report = run("x := %ZZNUM%\nFileAppend, [%x%], *");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This dynamic variable is blank. If this variable was not intended to be dynamic, remove the % symbols from it."
        )
    );
}

/// The write of a name that the script builds creates the variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// creates the variable of the name that the script builds and writes it:
/// the `a := 1` and the `%a% := 7` write the variable "1", and the load
/// does not fail.
#[test]
fn the_write_of_a_name_that_the_script_builds_creates_the_variable_in_the_v1() {
    let report = run("a := 1\n%a% := 7\nFileAppend, [done], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[done]".to_string()]);
}

/// The write of a name that the script builds inside a function is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the write of a name that the script builds inside a function, and
/// it refuses it whatever the variable of that name is: the dialogue of the
/// v1 says "This dynamic variable is blank. If this variable was not
/// intended to be dynamic, remove the % symbols from it.".
#[test]
fn the_write_of_a_name_that_the_script_builds_inside_a_function_is_refused_in_the_v1() {
    let report = run("a := 1\nf() {\n  %a% := 7\n}\nf()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This dynamic variable is blank. If this variable was not intended to be dynamic, remove the % symbols from it."
        )
    );
}

/// The statement that begins with a member whose name is a symbol holds no
/// action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// statement that begins with a member whose name is not a name holds no
/// action: the `a.'b' := 5` is refused with "This line does not contain a
/// recognized action." and the whole line is named.
#[test]
fn the_statement_that_begins_with_a_member_whose_name_is_a_symbol_holds_no_action_in_the_v1() {
    let error = the_refusal_of_the_load("a := 1\na.'b' := 5");
    assert_eq!(
        error,
        "This line does not contain a recognized action.\n     Specifically: a.'b' := 5"
    );
}

/// The member whose name is a symbol is an illegal character in an
/// expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `x := a.'b'` is refused with "The leftmost character above is illegal in
/// an expression." and the symbol is named.
#[test]
fn the_member_whose_name_is_a_symbol_is_an_illegal_character_in_an_expression_in_the_v1() {
    let error = the_refusal_of_the_load("a := 1\nx := a.'b'");
    assert_eq!(
        error,
        "The leftmost character above is illegal in an expression.\n     Specifically: 'b'"
    );
}

/// The name of a property of the literal of an object of the v1 is the text
/// that is written until the colon.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// of a property of the v1 is the text that is written until the colon, and
/// the quotes of a text are not part of it: the `a := {"b": 1}` has the
/// property "b", and the `a.b` is one. The `{1.5: 1}` has the property
/// "1.5", the `{1: 1}` has the property "1", and the `{: 1}` has the property
/// of no name. The name of a property that is an expression is the text of
/// it: the `{1 + 1: 1}` is accepted.
#[test]
fn the_name_of_a_property_of_the_v1_is_the_text_that_is_written_until_the_colon() {
    let report = run("a := {\"b\": 1}\nx := a.b\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The name of a property of the literal of an object of the v1 may be a
/// number with a point.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a := {1.5: 1}` is accepted, and the name of the property is "1.5".
#[test]
fn the_name_of_a_property_of_the_v1_may_be_a_number_with_a_point() {
    let report = run("a := {1.5: 1}\nFileAppend, [done], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[done]".to_string()]);
}

/// The name of a property of the literal of an object of the v1 may be of no
/// name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a := {: 1}` is accepted, and the object of it has no property: the key
/// of the property is not there.
#[test]
fn the_name_of_a_property_of_the_v1_may_be_of_no_name() {
    let report = run("a := {: 1}\nFileAppend, [done], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[done]".to_string()]);
}

/// The literal of an object of the v1 is a list of parameters, and the number
/// of them has to be even.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// literal is a list of parameters: the key of a property and its value are
/// two, and a parameter that is in blank is one. The `a := {, 1}` and the
/// `a := {, "b"}` are accepted, and the `a := {, b: 1}`, the
/// `a := {, 1, 2}`, the `a := {b: 1, , c: 2}`, the `a := {b: 1, c}` and the
/// `a := {1, 2}` are refused with "Missing "key:" in object literal.".
#[test]
fn the_literal_of_an_object_of_the_v1_is_a_list_of_parameters() {
    let report = run("a := {, 1}");
    assert!(report.ok);
    let report = run("a := {, \"b\"}");
    assert!(report.ok);
    assert_eq!(
        the_refusal_of_the_load("a := {, b: 1}"),
        "Missing \"key:\" in object literal."
    );
    assert_eq!(
        the_refusal_of_the_load("a := {, 1, 2}"),
        "Missing \"key:\" in object literal."
    );
    assert_eq!(
        the_refusal_of_the_load("a := {b: 1, , c: 2}"),
        "Missing \"key:\" in object literal."
    );
    assert_eq!(
        the_refusal_of_the_load("a := {b: 1, c}"),
        "Missing \"key:\" in object literal."
    );
    assert_eq!(
        the_refusal_of_the_load("a := {1, 2}"),
        "Missing \"key:\" in object literal."
    );
}

/// The key of a property of the literal of an object of the v1 is the value
/// of the expression that is written until the colon.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the key as a value and not as the text of it: the `{1 + 1: 1}` has
/// the property "2", and the `{a.b: 1}` has the property of the value of
/// `a.b`. A key that is a single name is the name itself: the `{b: 1}` has
/// the property "b", whatever the value of the variable `b` is.
#[test]
fn the_key_of_a_property_of_the_literal_of_the_v1_is_the_value_of_the_expression() {
    // The name of the key is the name, and not the value of the variable.
    let report = run("b := \"xx\"\na := {b: 1}\nx := a[\"b\"]\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    // The value of the expression.
    let report = run("a := {1 + 1: 1}\nx := a[2]\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    // The value of the member.
    let report = run("a := {b: 1}\na := {a.b: 1}\nx := a[1]\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    // The value of the concatenation.
    let report = run("b := \"xx\"\na := {\"b\" b: 1}\nx := a[\"bxx\"]\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    // The name in parentheses is an expression, and not a name.
    let report = run("b := \"xx\"\na := {(b): 1}\nx := a[\"xx\"]\nFileAppend, %x%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The blank at the end of the literal of an object of the v1 is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the `a := {b: 1,}` with "Blank parameter", and it names the
/// whole literal. The `a := {,}`, the `a := {b: 1,,}` and the
/// `a := {b: 1, c: 2,}` are refused the same way. The v2 accepts the comma
/// at the end of the literal.
#[test]
fn the_blank_at_the_end_of_the_literal_of_the_v1_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("a := {b: 1,}"),
        "Blank parameter\n     Specifically: {b: 1,}"
    );
    assert_eq!(
        the_refusal_of_the_load("a := {,}"),
        "Blank parameter\n     Specifically: {,}"
    );
    assert_eq!(
        the_refusal_of_the_load("a := {b: 1,,}"),
        "Blank parameter\n     Specifically: {b: 1,,}"
    );
    assert_eq!(
        the_refusal_of_the_load("a := {b: 1, c: 2,}"),
        "Blank parameter\n     Specifically: {b: 1, c: 2,}"
    );
}

/// The value of the literal of an object of the v1 that has no name is
/// evaluated, and it is dropped.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a := {, f()}` calls f, and the object of it has no property: the `a[""]`
/// is the empty text.
#[test]
fn the_value_of_the_literal_of_the_v1_that_has_no_name_is_evaluated_and_dropped() {
    let report =
        run("n := 0\nf() {\nglobal n\nn := n + 1\nreturn 0\n}\na := {, f()}\nFileAppend, %n%, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["1".to_string()]);
    let report = run("a := {, 1}\nx := a[\"\"]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The name of a property that the script builds is refused in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the `a := {%x%: 1}` with "Quote marks are required around this
/// key." and it names the text that is written from the percent sign on.
#[test]
fn the_name_of_a_property_that_the_script_builds_is_refused_in_the_v1() {
    let error = the_refusal_of_the_load("x := \"b\"\na := {%x%: 1}");
    assert_eq!(
        error,
        "Quote marks are required around this key.\n     Specifically: %x%: 1}"
    );
}

/// The literal of an object of the v1 that is not closed names no text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "Missing "}"" and it names no text. The v2 names the statement with
/// it.
#[test]
fn the_literal_of_an_object_of_the_v1_that_is_not_closed_names_no_text() {
    let error = the_refusal_of_the_load("a := {b: 1");
    assert_eq!(error, "Missing \"}\"");
}

/// The item of an object of the v1 is the property of that name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a["b"]` reads the property "b" of the object of the v1, and the
/// `a["B"]` reads it too. The v2 asks the `__Item` of the object, and a
/// plain object of it has no such thing.
#[test]
fn the_item_of_an_object_of_the_v1_is_the_property_of_that_name() {
    let report = run("a := {b: 1}\nx := a[\"b\"]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The item of an object of the v1 does not know the case of the name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a["B"]` reads the property "b", the way `a.B` reads it.
#[test]
fn the_item_of_an_object_of_the_v1_does_not_know_the_case_of_the_name() {
    let report = run("a := {b: 1}\nx := a[\"B\"]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The write of the item of an object of the v1 writes the property.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a["b"] := 5` writes the property "b" of the object, and the `a["c"] := 5`
/// writes the property "c", which was not there.
#[test]
fn the_write_of_the_item_of_an_object_of_the_v1_writes_the_property() {
    let report = run("a := {b: 1}\na[\"b\"] := 5\na[\"c\"] := 6\nx := a.b \nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);
}

/// The item of a value that is not an object is the empty text in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a["b"]` of a number is the empty text, and the v1 does not refuse it.
#[test]
fn the_item_of_a_value_that_is_not_an_object_is_the_empty_text_in_the_v1() {
    let report = run("a := 1\nx := a[\"b\"]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The write of the item of a value that is not an object is dropped in the
/// v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a["b"] := 5` of a number is accepted, and the value of the `a` is the
/// one that it had.
#[test]
fn the_write_of_the_item_of_a_value_that_is_not_an_object_is_dropped_in_the_v1() {
    let report = run("a := 1\na[\"b\"] := 5\nx := a\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The compound write of a variable that has no value makes the variable in
/// the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `zz += 2` of a variable that has no value is the two, and the `zz -= 2`
/// is the minus two. The v2 refuses with "This global variable has not been
/// assigned a value.".
#[test]
fn the_compound_write_of_a_variable_that_has_no_value_makes_the_variable_in_the_v1() {
    let report = run("zz += 2\nyy := zz\nFileAppend, [%yy%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}

/// The compound write of a variable that has no value makes the variable in
/// the v1, and the value is the one of the operation.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `zz -= 2` of a variable that has no value is the minus two, and the
/// `zz *= 2` is the zero.
#[test]
fn the_compound_write_of_a_variable_that_has_no_value_makes_the_variable_in_the_v1_again() {
    let report = run("zz -= 2\nyy := zz\nFileAppend, [%yy%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[-2]".to_string()]);
}

/// The compound write of a local that has no value makes the local in the
/// v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `zz += 2` inside a function is the two, and the local of it is made.
#[test]
fn the_compound_write_of_a_local_that_has_no_value_makes_the_local_in_the_v1() {
    let report = run("f() {\n  zz += 2\n  return zz\n}\nyy := f()\nFileAppend, [%yy%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}

/// The item of an array of the v1 that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not refuse the item of an array that is not there: the `a[5]` of
/// an array of two is the empty text. The v2 refuses with "Invalid
/// index.".
#[test]
fn the_item_of_an_array_of_the_v1_that_is_not_there_is_the_empty_text() {
    let report = run("a := [1, 2]\nx := a[5]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The item of an array of the v1 with an index that is not positive is the
/// empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not count from the end: the `a[-1]` of an array of two is the
/// empty text, and the `a[0]` is the empty text too.
#[test]
fn the_item_of_an_array_of_the_v1_with_an_index_that_is_not_positive_is_the_empty_text() {
    let report = run("a := [1, 2]\nx := a[-1]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The write of an item of an array of the v1 makes the array grow.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not refuse the write of an item that is not there: the `a[5] := 7`
/// of an array of two is the seven, and the places that are not there are
/// holes.
#[test]
fn the_write_of_an_item_of_an_array_of_the_v1_makes_the_array_grow() {
    let report = run("a := [1, 2]\na[5] := 7\nx := a[5]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[7]".to_string()]);
}

/// The item of an array of the v1 with a key that is not a number is the
/// property of that name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// takes the item of an array with a key that is not a number for the
/// property of that name: the `a["b"]` reads the property "b", and the
/// `a["b"] := 9` writes it. The places of the array are the ones of a
/// number.
#[test]
fn the_item_of_an_array_of_the_v1_with_a_key_that_is_not_a_number_is_the_property() {
    let report = run("a := [1, 2]\na[\"b\"] := 9\nx := a[\"b\"]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[9]".to_string()]);
}

/// The compound write of a property of the v1 that is not a number does not
/// happen.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not write the property when the value that is there is not a
/// number: the `a.b += 2` of the "abc" leaves the property as it was.
#[test]
fn the_compound_write_of_a_property_of_the_v1_that_is_not_a_number_does_not_happen() {
    let report = run("a := {b: \"abc\"}\na.b += 2\nx := a.b\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[abc]".to_string()]);
}

/// The compound write of a property of the v1 that is a number happens.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.b += 2` of the "5" is the seven.
#[test]
fn the_compound_write_of_a_property_of_the_v1_that_is_a_number_happens() {
    let report = run("a := {b: \"5\"}\na.b += 2\nx := a.b\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[7]".to_string()]);
}

/// The compound write of a place of an array of the v1 that is not there
/// does not happen.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// does not write the place when the value that is there is not a number:
/// the `a[5] += 2` of an array of two leaves the place as it was.
#[test]
fn the_compound_write_of_a_place_of_an_array_of_the_v1_that_is_not_there_does_not_happen() {
    let report = run("a := [1, 2]\na[5] += 2\nx := a[5]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The compound write of a variable of the v1 that is not a number happens.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// variable is not one of the things that the v1 does not write: the
/// `zz += 2` of the "abc" is the two.
#[test]
fn the_compound_write_of_a_variable_of_the_v1_that_is_not_a_number_happens() {
    let report = run("zz := \"abc\"\nzz += 2\nx := zz\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}

/// The object of the v1 has no method of the base object of the v2.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.HasOwnProp("b")` is ignored and the answer is the empty text, and the
/// `a.HasProp("b")` is the same. The v2 answers 1.
#[test]
fn the_object_of_the_v1_has_no_method_of_the_base_object_of_the_v2() {
    let report = run("a := {b: 1}\nx := a.HasOwnProp(\"b\")\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The array of the v1 has no method of the base object of the v2 either.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.HasOwnProp(1)` is ignored and the answer is the empty text. The v2
/// answers zero.
#[test]
fn the_array_of_the_v1_has_no_method_of_the_base_object_of_the_v2_either() {
    let report = run("a := [1, 2]\nx := a.HasOwnProp(1)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The count of an object of the v1 is the number of its members.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Count()` is the number of the members of the object: the property "b"
/// of the `{b: 1}` is one, and the `{b: 1, c: 2}` is two.
#[test]
fn the_count_of_an_object_of_the_v1_is_the_number_of_its_members() {
    let report = run("a := {b: 1, c: 2}\nx := a.Count()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[2]".to_string()]);
}

/// The count of an array of the v1 is the number of its members.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Count()` of the `[1, 2]` is two, and the `[1, 2]` with the property
/// "b" is three. The places that are not there are not members.
#[test]
fn the_count_of_an_array_of_the_v1_is_the_number_of_its_members() {
    let report = run("a := [1, 2]\na[\"b\"] := 9\nx := a.Count()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[3]".to_string()]);
}

/// The length of an object of the v1 is the number of its items.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Length()` is the number of the items of the object: the `{b: 1}` is
/// zero, and the `[1, 2]` is two. The places that are not there are places.
#[test]
fn the_length_of_an_object_of_the_v1_is_the_number_of_its_items() {
    let report = run("a := {b: 1}\nx := a.Length()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[0]".to_string()]);
}

/// The length of an array of the v1 is the number of its places.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Length()` of the `[1, 2]` is two, and the `[1, 2]` with the fifth one
/// written is five: the places that are not there are places.
#[test]
fn the_length_of_an_array_of_the_v1_is_the_number_of_its_places() {
    let report = run("a := [1, 2]\na[5] := 7\nx := a.Length()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[5]".to_string()]);
}

/// The array of the v1 has no length and no capacity of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Length` is the empty text, and the `a.Capacity` is the empty text
/// too. The v1 counts the array with the `a.Length()` and the `a.Count()`.
#[test]
fn the_array_of_the_v1_has_no_length_and_no_capacity_of_its_own() {
    let report = run("a := [1, 2]\nx := a.Length\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The Insert of an array of the v1 takes the index and the value.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Insert(1, 9)` puts the nine at the first place, and the array has
/// three members after that. A value on its own goes to the end: the
/// `a.Insert(9)` puts the nine at the end.
#[test]
fn the_insert_of_an_array_of_the_v1_takes_the_index_and_the_value() {
    let report = run("a := [1, 2]\na.Insert(1, 9)\nx := a[1]\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[9]".to_string()]);
}

/// The Remove of an array of the v1 takes the index, and without one it
/// takes the last away.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Remove(1)` takes the first one away and answers it, and the
/// `a.Remove()` takes the last one away.
#[test]
fn the_remove_of_an_array_of_the_v1_takes_the_index() {
    let report = run("a := [1, 2]\nx := a.Remove(1)\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The Remove of an array of the v1 without an index takes the last one
/// away.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `a.Remove()` answers the last one, and the array has one member after
/// that.
#[test]
fn the_remove_of_an_array_of_the_v1_without_an_index_takes_the_last_one_away() {
    let report = run("a := [1, 2]\na.Remove()\nx := a.Count()\nFileAppend, [%x%], *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["[1]".to_string()]);
}

/// The brace that closes a block of the v1 names the brace and nothing else.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// says "Unexpected "}"" and the line of the script is not under it. The v2
/// names the line of the script under the same refusal.
#[test]
fn the_brace_that_closes_a_block_of_the_v1_names_the_brace_alone() {
    // The brace that follows a statement.
    assert_eq!(
        the_refusal_of_the_load("x := 1\ny := 2 }"),
        "Unexpected \"}\""
    );

    // The brace that closes the block of an `if` on the line of the body.
    assert_eq!(
        the_refusal_of_the_load("if (1) {\n    y := 2 }"),
        "Unexpected \"}\""
    );

    // The brace that closes the body of a function.
    assert_eq!(
        the_refusal_of_the_load("f() {\n    return 1 }"),
        "Unexpected \"}\""
    );

    // The brace that closes nothing, after a block that is closed.
    assert_eq!(
        the_refusal_of_the_load("x := 1\nif (1) {\n    y := 2\n}\n}"),
        "Unexpected \"}\""
    );
}

/// The brace that closes nothing in the v1 names the brace alone.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the brace
/// that is alone on its line is an "Unexpected "}"" with nothing under it, in
/// the v1 and in the v2.
#[test]
fn the_brace_that_closes_nothing_in_the_v1_names_the_brace_alone() {
    assert_eq!(the_refusal_of_the_load("}"), "Unexpected \"}\"");
    assert_eq!(the_refusal_of_the_load("x := 1\n}"), "Unexpected \"}\"");
}

/// The comma inside a text separates the parameters of a command of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 cuts
/// the text of a parameter at the commas, and the quotes do not hold the comma
/// back: the `FileAppend, "a,b", *` has three parameters -- `"a`, `b"` and
/// `*` -- and the third one is the encoding of the file, and the v1 refuses
/// it with "Parameter #3 invalid." and the text "*".
#[test]
fn the_comma_inside_a_text_of_a_command_of_the_v1_separates_the_parameters() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend, \"a,b\", *"),
        "Parameter #3 invalid.\n     Specifically: *"
    );

    // The comma of the last text of the command.
    assert_eq!(
        the_refusal_of_the_load("FileAppend, x, \"a,b\""),
        "Parameter #3 invalid.\n     Specifically: b\""
    );
}

/// The comma inside a group separates the parameters of a command of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the group
/// of parentheses does not hold the comma back either: the `FileAppend,
/// (a, b), *` has three parameters, and the v1 refuses it with "Parameter #3
/// invalid." and the text "*". The last parameter of the command takes the
/// rest of the line: the `FileAppend, (a, b), c, *` complains about the
/// third parameter with the text "c, *".
#[test]
fn the_comma_inside_a_group_of_a_command_of_the_v1_separates_the_parameters() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend, (a, b), *"),
        "Parameter #3 invalid.\n     Specifically: *"
    );
    assert_eq!(
        the_refusal_of_the_load("FileAppend, (a, b), c, *"),
        "Parameter #3 invalid.\n     Specifically: c, *"
    );
}

/// The escape holds the comma back in the text of a parameter of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `FileAppend, a`, b, *` is the text "a, b" and not two parameters.
#[test]
fn the_escaped_comma_of_a_parameter_of_the_v1_is_not_a_separator() {
    let report = run("FileAppend, a`, b, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["a, b".to_string()]);
}

/// The parameter of a command of the v1 that wants a number is an expression,
/// and the comma that is inside a text does not separate it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Sleep, 100+50` waits for a hundred and fifty milliseconds, and the
/// `Sleep, "1,2"` is the text "1,2" and not two parameters.
#[test]
fn the_comma_inside_a_text_of_a_parameter_that_wants_a_number_does_not_separate_it() {
    let report = run("Sleep, 100+50");
    assert!(report.ok);
    // The wait is in the steps of the report.
    assert!(report.steps.iter().any(|step| step.detail == "150"));
}

/// The third parameter of the `FileAppend` of the v1 is the encoding of the
/// file.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// encoding is checked when the script loads, and the text that is not one
/// is refused with "Parameter #3 invalid.".
#[test]
fn the_third_parameter_of_the_file_append_of_the_v1_is_the_encoding() {
    assert_eq!(
        the_refusal_of_the_load("FileAppend, a, b, extra"),
        "Parameter #3 invalid.\n     Specifically: extra"
    );
    // The encoding that the v1 knows is not refused.
    let report = run("FileAppend, a, b, UTF-8");
    assert!(report.ok);
}

/// The quote that is not closed in the line of a command of the v1 is not an
/// error.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 has
/// no texts in the line of a command, and the quote that is not closed there
/// is not an error: the `FileAppend, "abc, *` writes the text `"abc`. The
/// right side of the legacy assignment is a text too, and the quote that is
/// not closed there is not an error either.
#[test]
fn the_quote_that_is_not_closed_in_the_line_of_a_command_of_the_v1_is_not_an_error() {
    let report = run("FileAppend, \"abc, *");
    assert!(report.ok);
    assert_eq!(report.output, vec!["\"abc".to_string()]);

    let report = run("x = \"abc");
    assert!(report.ok);
    assert_eq!(
        report.variables.get("x").map(|value| value.to_text()),
        Some("\"abc".to_string())
    );
}

/// The text whose quote is not closed is refused when it is read as an
/// expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `x := "abc` is refused with "Missing close-quote" and the text that was
/// read.
#[test]
fn the_text_whose_quote_is_not_closed_is_refused_in_an_expression() {
    assert_eq!(
        the_refusal_of_the_load("x := \"abc"),
        "Missing close-quote\n     Specifically: \"abc"
    );
}

/// The loop of the v1 is a loop of files when the text of it is not a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Loop`
/// of the v1 is a loop of a number of turns when the text of its first
/// parameter is a number, and it is a loop of the files that match the
/// pattern when it is not. With more than one parameter, the v1 reads the
/// first one always as the pattern: the `Loop, 3, *.txt` is a loop of the
/// files that match the "3", and it has no turn.
#[test]
fn the_loop_of_the_v1_is_a_loop_of_files_when_the_text_is_not_a_number() {
    // The number is the count of the turns, and the machine is not asked.
    let (report, calls) = run_and_the_calls("Loop, 3\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[x]".to_string(), "[x]".to_string(), "[x]".to_string()]
    );
    assert!(calls.is_empty());

    // The text is the pattern of the files.
    let (report, calls) = run_and_the_calls("Loop, *.txt\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        calls,
        vec![
            "list_files *.txt".to_string(),
            "the_size_of_a_file C:\\work\\a.txt".to_string(),
            "file_attributes C:\\work\\a.txt".to_string(),
            "file_times C:\\work\\a.txt".to_string(),
            "the_size_of_a_file C:\\work\\b.txt".to_string(),
            "file_attributes C:\\work\\b.txt".to_string(),
            "file_times C:\\work\\b.txt".to_string(),
        ]
    );

    // The count with a second parameter is a pattern.
    let (report, calls) = run_and_the_calls("Loop, 3, 2\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["list_files 3".to_string()]);
    assert!(report.output.is_empty());
}

/// The size of the file and its attributes are given to the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the size of
/// the file is the number of the bytes of it, the kilobytes and the megabytes
/// are the parts of it, and the attributes of it are the letters of them.
#[test]
fn the_loop_of_the_files_of_the_v1_gives_the_size_and_the_attributes() {
    let report = run(concat!(
        "Loop, *.txt\n",
        "{\n",
        "  FileAppend, [%A_LoopFileSize%|%A_LoopFileSizeKB%|%A_LoopFileSizeMB%|%A_LoopFileAttrib%], *\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[5|0|0|A]".to_string(), "[5|0|0|A]".to_string()]
    );
}

/// The loop of the registry of the v1 is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the first
/// parameter of the `Loop` of the v1 is a loop of the registry when it begins
/// with one of the roots of it, and the tree carries none of them.
#[test]
fn the_loop_of_the_registry_of_the_v1_is_refused() {
    // Measured on the binary of v1.1.37.02: the `Loop, Reg`
    // of the v1 reads the registry, and the loop of a key is a loop of the
    // script -- the tree carries it, and the registry of this box has the
    // key or it does not. The loop is read, and the load is not refused.
    assert!(ahk::parse_with(
        "Loop, Reg, HKLM\\Software\n{\n}\n",
        dialect::v1()
    )
    .is_ok());

    // The name of a kind alone is a pattern of the files: the loop has no
    // turn, because no file has that name.
    let report = run("Loop, Read\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());
}

/// The loop of the registry of a key that is not there is a loop with no
/// turn: the v1 does not fail.
///
/// Measured on the binary of AutoHotkey v1.1.37.02
/// (`source/script.cpp`, the `PerformLoopReg`): the `RegOpenKeyEx` that
/// does not answer `ERROR_SUCCESS` makes the v1 return `OK` -- the loop
/// does not run, and the script goes on. The same is true of the
/// `RegQueryInfoKey` that follows, and of the items that the enumeration
/// cannot read.
///
/// The tree refused, and the refusal ended the run: a panel of the
/// About enumerates the registry of the class
/// of a COM object, and the class is not registered on that machine --
/// the run died with it, and the `OnExit` of the script closed the
/// process with it.
#[test]
fn the_loop_of_a_key_of_the_registry_that_is_not_there_is_not_a_failure() {
    let report = run(concat!(
        "count := 0\n",
        "Loop, Reg, HKCU\\Software\\NoSuchKeyOfTheProbe, KV\n",
        "{\n",
        "  count += 1\n",
        "}\n",
        "FileAppend, %count%, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0".to_string()]);
}

/// The loop of the files of the v1 gives the variables of the file to the
/// script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the file keeps its extension, the extension is the one of it without the
/// point, the folder of the file is the one that is relative to the folder
/// the script runs in, and the path of the file is the one that is relative
/// to it as well. The `A_LoopFileFullPath` of the v1 is that path, and not the
/// long one: the name of the v1 is a mistake that the v1 keeps.
#[test]
fn the_loop_of_the_files_of_the_v1_gives_the_variables_of_the_file() {
    let report = run(concat!(
        "Loop, *.txt\n",
        "{\n",
        "  FileAppend, [%A_LoopFileName%|%A_LoopFileExt%|%A_LoopFileDir%|%A_LoopFilePath%|%A_LoopFileFullPath%|%A_Index%], *\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "[a.txt|txt||a.txt|a.txt|1]".to_string(),
            "[b.txt|txt||b.txt|b.txt|2]".to_string(),
        ]
    );

    // The long path is the path of the file that the machine gave.
    let report = run("Loop, *.txt\n{\n  FileAppend, [%A_LoopFileLongPath%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "[C:\\work\\a.txt]".to_string(),
            "[C:\\work\\b.txt]".to_string()
        ]
    );
}

/// A desktop that knows the short names of the files of the fake.
///
/// The short names of the files are a thing of the desktop: one that knows
/// them answers the short path of a path, and this one answers it the way
/// the machine of Windows does -- every component of the path is the 8.3
/// name of it, and a component that already fits an 8.3 name stays as it is.
#[derive(Debug, Default)]
struct TheShortNames {
    /// The paths the desktop was asked the short path of, in order.
    asked: RefCell<Vec<String>>,
}

impl Desktop for TheShortNames {}
impl Pictures for TheShortNames {}
impl Network for TheShortNames {}
impl Sound for TheShortNames {}
impl Machine for TheShortNames {}
impl Dialogs for TheShortNames {}
impl Clipboard for TheShortNames {}
impl Timers for TheShortNames {}
impl Hotkeys for TheShortNames {}
impl Windows for TheShortNames {}
impl WindowsRead for TheShortNames {}
impl WindowsChange for TheShortNames {}
impl Native for TheShortNames {}
impl Com for TheShortNames {}

impl Keyboard for TheShortNames {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Pointer for TheShortNames {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}

impl Screen for TheShortNames {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no pixel".into())
    }
}

impl Processes for TheShortNames {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}

impl Files for TheShortNames {
    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(vec![
            "C:\\work\\a long name of a file.txt".to_string(),
            "C:\\work\\another long one.txt".to_string(),
        ])
    }

    fn working_directory(&mut self) -> Result<String, String> {
        Ok("C:\\work".to_string())
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        self.asked.borrow_mut().push(path.to_string());
        Ok(path
            .split('\\')
            .map(the_short_name_of_a_component)
            .collect::<Vec<String>>()
            .join("\\"))
    }
}

/// The short name of one component of a path, the way the machine of Windows
/// writes it: the first six letters of the name without its spaces, a "~1"
/// and the extension in capitals. A name that already fits an 8.3 name stays
/// as it is.
fn the_short_name_of_a_component(component: &str) -> String {
    if component.is_empty() {
        return component.to_string();
    }
    let (stem, extension) = match component.rfind('.') {
        Some(at) if at > 0 => (&component[..at], &component[at + 1..]),
        _ => (component, ""),
    };
    if stem.len() <= 8 && extension.len() <= 3 && !stem.contains(' ') && !extension.contains(' ') {
        return component.to_string();
    }
    let letters: String = stem
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let mut answer = format!("{letters}~1");
    if !extension.is_empty() {
        answer.push('.');
        answer.push_str(&extension.to_uppercase());
    }
    answer
}

/// Run a script of the v1 against the desktop that knows the short names of
/// the files, and answer with the report and with the paths the desktop was
/// asked the short path of.
fn run_with_the_short_names(script: &str) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = TheShortNames::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let asked = desktop.asked.into_inner();
    (report, asked)
}

/// The short names of the files of the v1 are the short name of the file and
/// the short form of the path of the turn.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `A_LoopFileShortName` is the name that Windows gives to a file that has a
/// short one -- the "LONGNA~1.TXT" of a file that is called "long name.txt" --
/// and the `A_LoopFileShortPath` is the short form of the path of the turn,
/// which is relative to the folder the script runs in. The tree asks the
/// desktop for the short path of the file, and it does not make up a name for
/// it; a desktop that cannot say the short path of a path refuses the read of
/// the two names in a turn with the reason.
#[test]
fn the_short_names_of_the_files_of_the_v1_are_the_short_name_and_the_short_path() {
    let (report, asked) = run_with_the_short_names(concat!(
        "out := \"\"\n",
        "Loop, *.txt\n",
        "{\n",
        "  out .= A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend, %out%, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "ALONGN~1.TXT|ALONGN~1.TXT\nANOTHE~1.TXT|ANOTHE~1.TXT\n"
    );
    assert_eq!(
        asked,
        vec![
            "C:\\work\\a long name of a file.txt".to_string(),
            "C:\\work\\another long one.txt".to_string(),
        ]
    );

    // The name has no value before the loop runs, and the tree does not fail
    // for that: the v1 answers a blank text.
    let report = run("FileAppend, [%A_LoopFileShortName%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);

    // A desktop that cannot say the short path of a path -- the short names
    // of the files are not a thing it can make, and the fake of this file has none
    // -- refuses the read of the two names in a turn with the reason, and the
    // tree does not make up a name for the file.
    let report = run("Loop, *.txt\n{\n  FileAppend, [%A_LoopFileShortName%], *\n}");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "this desktop cannot tell the short names of the files: it cannot tell the short path of a path."
        )
    );
    assert_eq!(report.error_line, Some(3));
}

/// The mode of the loop of the files of the v1 is a number.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode is
/// the zero for the files, the one for the files and the folders, and the two
/// for the folders alone. A text that is not a number is the mode of the
/// files, and a number that is not one of the three is refused when the
/// script loads.
#[test]
fn the_mode_of_the_loop_of_the_files_of_the_v1_is_a_number() {
    // The mode that is not there is the mode of the files.
    let (report, modes) = run_and_the_modes("Loop, *.txt\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);

    // The zero is the mode of the files.
    let (report, modes) = run_and_the_modes("Loop, *.txt, 0\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);

    // The one is the mode of the files and of the folders.
    let (report, modes) = run_and_the_modes("Loop, *.txt, 1\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["A".to_string()]);

    // The two is the mode of the folders.
    let (report, modes) = run_and_the_modes("Loop, *.txt, 2\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["D".to_string()]);

    // The text that is not a number is the mode of the files.
    let (report, modes) = run_and_the_modes("Loop, *.txt, R\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);

    // The number that is not one of the three is refused when the script
    // loads.
    assert_eq!(
        the_refusal_of_the_load("Loop, *.txt, 5\n{\n}\n"),
        "Parameter #2 invalid.\n     Specifically: 5"
    );
}

/// The flag of the recursion of the loop of the files of the v1 is a zero or a
/// one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the flag
/// that is a one asks for the folders of the files, and the flag that is
/// anything else is refused when the script loads. The flag walks into the
/// folders when the mode is the files, and it does nothing when the mode is
/// the folders or the two of them.
#[test]
fn the_flag_of_the_recursion_of_the_loop_of_the_files_of_the_v1_is_a_zero_or_a_one() {
    // The flag that walks into the folders.
    let (report, modes) = run_and_the_modes("Loop, *.txt, , 1\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["R".to_string()]);

    // The flag that does not.
    let (report, modes) = run_and_the_modes("Loop, *.txt, , 0\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);

    // The flag that is not there.
    let (report, modes) = run_and_the_modes("Loop, *.txt, ,\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);

    // The flag does nothing when the mode is the folders.
    let (report, modes) = run_and_the_modes("Loop, *.txt, 2, 1\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["D".to_string()]);

    // The text that is not a zero or a one is refused when the script loads.
    assert_eq!(
        the_refusal_of_the_load("Loop, *.txt, , 2\n{\n}\n"),
        "Parameter #3 invalid.\n     Specifically: 2"
    );

    // The parameter that comes after the flag is read, and it does nothing.
    let (report, modes) = run_and_the_modes("Loop, *.txt, , , 1\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(modes, vec!["".to_string()]);
}

/// The read loop of the v1 reads the file and gives its lines.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Loop, Read, file` gives the line of the file in `A_LoopReadLine` and the
/// number of it in `A_Index`.
#[test]
fn the_read_loop_of_the_v1_reads_the_file_and_gives_its_lines() {
    let path = std::env::temp_dir().join("ahk-v1-read-loop.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();

    let script = format!(
        "Loop, Read, {}\n{{\n  FileAppend, [%A_LoopReadLine%], *\n  FileAppend, [%A_Index%], *\n}}",
        path.to_string_lossy()
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "[one]".to_string(),
            "[1]".to_string(),
            "[two]".to_string(),
            "[2]".to_string()
        ]
    );
}

/// The file that is not there is not a failure of the read loop of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Loop, Read, file` of a file that is not there has no turn, and the script
/// goes on.
#[test]
fn the_read_loop_of_the_v1_that_has_no_file_has_no_turn() {
    let report = run("Loop, Read, zzz.txt\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());
}

/// The name of the kind of the loop of the v1 needs another parameter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Loop,
/// Read` alone is a loop of the files that match the pattern "Read", and the
/// `Loop Read, file` is the loop that reads the file.
#[test]
fn the_kind_of_the_loop_of_the_v1_needs_another_parameter() {
    let (report, calls) = run_and_the_calls("Loop, Read\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["list_files Read".to_string()]);

    let (report, calls) = run_and_the_calls("Loop, Parse\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["list_files Parse".to_string()]);
}

/// The parse loop of the v1 separates the text of the variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Loop, Parse, name, delimiters` gives the field in `A_LoopField` and its
/// number in `A_Index`.
#[test]
fn the_parse_loop_of_the_v1_separates_the_text_of_the_variable() {
    let report = run(
        "x := \"a|b|c\"\nLoop, Parse, x, \"|\"\n{\n  FileAppend, [%A_LoopField%], *\n  FileAppend, [%A_Index%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "[a]".to_string(),
            "[1]".to_string(),
            "[b]".to_string(),
            "[2]".to_string(),
            "[c]".to_string(),
            "[3]".to_string(),
        ]
    );
}

/// The delimiter of the parse loop of the v1 may carry an escape.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of a
/// parameter of a command of the v1 is the text of the script, and the
/// escape that it carries is a part of it: the `Loop, Parse, x, `n`
/// separates the text at the linefeed, and not at every character of it.
#[test]
fn the_delimiter_of_the_parse_loop_of_the_v1_may_carry_an_escape() {
    let report = run(
        "x := \"a`nb\"\nLoop, Parse, x, `n\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);
}

/// The delimiters of the parse loop of the v1 may be an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the parameters of a
/// command of the v1 are texts, and the percent sign and a space in front
/// of one of them force it to be an expression: the `Loop, Parse, x, % d`
/// separates the text at the value of the variable `d`.
#[test]
fn the_delimiters_of_the_parse_loop_of_the_v1_may_be_an_expression() {
    let report = run(
        "d := \"|\"\nx := \"a|b\"\nLoop, Parse, x, % d\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);
}

/// A parameter ByRef of the v1 that receives a static of the caller reads
/// it, and the write of the parameter writes it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the static belongs to
/// the function that declares it, and the parameter that is written
/// `ByRef` is an alias of it.
#[test]
fn the_byref_parameter_of_the_v1_receives_the_static_of_the_caller() {
    let report = run(
        "F(ByRef x) {\n  FileAppend, [%x%], *\n  x := \"changed\"\n}\n\
         G() {\n  Static y\n  y := \"the value\"\n  F(y)\n  FileAppend, [%y%], *\n}\nG()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[the value]".to_string(), "[changed]".to_string()]
    );
}

/// The parse loop of the v1 takes the name of the variable, and not its
/// value.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// variable that has no value is a blank text, and the loop has no turn.
#[test]
fn the_parse_loop_of_the_v1_takes_the_name_of_the_variable() {
    let report = run("Loop, Parse, zzz, \"|\"\n{\n  FileAppend, [x], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());
}

/// The delimiters of the parse loop of the v1 are cut at the commas.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// delimiters that are not there make every character of the text a field of
/// its own, and the comma that is inside the quotes is a cut: the `Loop,
/// Parse, x, "a,b"` has the delimiters `"a` and not the text `a,b`.
#[test]
fn the_delimiters_of_the_parse_loop_of_the_v1_are_cut_at_the_commas() {
    // The delimiters that are not there make every character a field.
    let report = run("x := \"a,b\"\nLoop, Parse, x\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[a]".to_string(), "[,]".to_string(), "[b]".to_string()]
    );

    // The comma that is inside the quotes is a cut, and the quotes are part
    // of the text.
    let report =
        run("x := \"a|b|c\"\nLoop, Parse, x, \"a,b\"\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string(), "[|b|c]".to_string()]);
}

/// The name of the variable of the parse loop of the v1 is checked when the
/// script loads.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that carries a character that is not a letter, a digit or the underscore
/// is refused, and the complaint of the v1 is its own.
#[test]
fn the_name_of_the_variable_of_the_parse_loop_of_the_v1_is_checked_at_the_load() {
    assert_eq!(
        the_refusal_of_the_load("Loop, Parse, \"x\", \"|\"\n{\n}\n"),
        "The following variable name contains an illegal character:\n\"\"x\"\""
    );
}

/// The parameter of the v1 that is written with a percent sign and a space
/// in front of it is an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `FileAppend, % "hello", *` writes "hello", and the `FileAppend, % n, *`
/// writes the number of the variable.
#[test]
fn the_parameter_of_the_v1_with_a_percent_sign_and_a_space_is_an_expression() {
    let report = run("FileAppend, % \"hello\", *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello".to_string()]);

    let report = run("n := 5\nFileAppend, % n, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The parse loop of the v1 takes the expression of the text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Loop, Parse, % "a|b|c", "|"` separates the text of the expression.
#[test]
fn the_parse_loop_of_the_v1_takes_the_expression_of_the_text() {
    let report = run("Loop, Parse, % \"a|b|c\", \"|\"\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[a]".to_string(), "[b]".to_string(), "[c]".to_string()]
    );
}

/// The characters that are left out of the fields of the parse loop of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the fourth
/// parameter holds the characters that are left out of the ends of each
/// field, and without the delimiters they are not seen at all.
#[test]
fn the_parse_loop_of_the_v1_leaves_out_the_characters_of_the_fourth_parameter() {
    let report = run(
        "x := \" a | b \"\nLoop, Parse, x, \"|\", \" \"\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);

    let report =
        run("x := \"a b\"\nLoop, Parse, x, , \" \"\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);
}

/// The parse loop of the v1 parses the comma separated values.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the word
/// "CSV" asks for the comma separated value format, and the case of it and
/// the spaces around it do not matter. The field that begins with a quote is
/// a field that is quoted: the comma that is inside it is a literal, and the
/// two quotes that are together are one quote. The characters that are left
/// out are stripped from the ends of the fields, as in the delimited format.
#[test]
fn the_parse_loop_of_the_v1_parses_the_comma_separated_values() {
    let report = run("x := \"a,b\"\nLoop, Parse, x, CSV\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);

    // The word in small letters asks for the same format.
    let report = run("x := \"a,b\"\nLoop, Parse, x, csv\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a]".to_string(), "[b]".to_string()]);

    // The field that is quoted holds the comma that is inside it.
    let report = run(
        "x := Chr(34) \"a,b\" Chr(34) \",c\"\nLoop, Parse, x, CSV\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a,b]".to_string(), "[c]".to_string()]);

    // The two quotes that are together are one quote.
    let report = run(
        "x := Chr(34) \"a\" Chr(34) Chr(34) \"b\" Chr(34) \",c\"\nLoop, Parse, x, CSV\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[a\"b]".to_string(), "[c]".to_string()]);

    // The characters that are left out are stripped from the ends of the
    // fields, as in the delimited format.
    let report =
        run("x := \" a , b \"\nLoop, Parse, x, CSV, \" \"\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[a]".to_string(), "[b]".to_string()]
    );
}

/// The parse loop of the v1 takes the value of the variable as the name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the manual
/// of the v1 says that the name of the variable is not to be written between
/// percent signs, unless the contents of the variable are to be used as the
/// name: the `Loop, Parse, %x%, "|"` separates the text of the variable that
/// the value of `x` names.
#[test]
fn the_parse_loop_of_the_v1_takes_the_value_of_the_variable_as_the_name() {
    let report = run(
        "x := \"y\"\ny := \"a|b|c\"\nLoop, Parse, %x%, \"|\"\n{\n  FileAppend, [%A_LoopField%], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[a]".to_string(), "[b]".to_string(), "[c]".to_string()]
    );
}

/// The parse loop of the v1 does not fail when the name is not a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// looks for the name, does not find it, and the loop has no turn.
#[test]
fn the_parse_loop_of_the_v1_does_not_fail_when_the_name_is_not_a_variable() {
    let report =
        run("x := \"a|b|c\"\nLoop, Parse, %x%, \"|\"\n{\n  FileAppend, [%A_LoopField%], *\n}");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());
}

/// The percent sign of an expression of the v1 opens the name of a variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that the percent sign opens has to close with another percent sign, and
/// the complaint of the v1 is "This parameter contains a variable name
/// missing its ending percent sign.". The text that it names is the operand
/// of the name -- the text that goes from its first character to the first
/// character that ends it -- and not the rest of the line: the `x := 10 % 3`
/// is refused with the operand "%" and the `x := 10%3` is refused with the
/// operand "10%3". The space is what ends the operand, and the point is a
/// part of it: the `x := a%c.b` is refused with the operand "a%c.b".
#[test]
fn the_percent_sign_of_an_expression_of_the_v1_opens_the_name_of_a_variable() {
    let cases = [
        ("x := a%b", "a%b"),
        ("x := a%", "a%"),
        ("x := %a", "%a"),
        ("x := %3", "%3"),
        ("x := 10%3", "10%3"),
        ("x := 10 % 3", "%"),
        ("x := 10 %", "%"),
        ("x := 10 %3", "%3"),
        ("x := 10 + a%b", "a%b"),
        ("x := 10 + 10%3", "10%3"),
        ("x := (a)%b", "%b"),
        ("x := \"a\"%b", "%b"),
        ("x := %a%%b", "%a%%b"),
        ("x := a%c.b", "a%c.b"),
        ("x := a%b.c", "a%b.c"),
    ];
    for (script, run) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!(
                "This parameter contains a variable name missing its ending percent sign.\n     Specifically: {run}"
            ),
            "the script is {script}"
        );
    }
}

/// The reference that is empty is refused by the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name
/// that the percent sign opens and that has nothing in it is refused with
/// "Empty variable reference (%%).", and the text that it names is the
/// operand of the name.
#[test]
fn the_reference_that_is_empty_is_refused_by_the_v1() {
    for (script, run) in [("x := %%", "%%"), ("x := a%%b", "a%%b")] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Empty variable reference (%%).\n     Specifically: {run}"),
            "the script is {script}"
        );
    }
}

/// The name that the script builds may not carry a point.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `x := a.b%c` is refused with "Ambiguous or invalid use of \".\"" and the
/// text that it names is the operand from its first point to its end. The v1
/// refuses the point before it refuses anything else of the name: the
/// `x := a.b% c` is refused with the point and not with the percent sign, and
/// the `x := a."b"%c` is refused with the point and not with the text of the
/// member.
#[test]
fn the_point_of_the_name_that_the_script_builds_is_refused_by_the_v1() {
    let cases = [
        ("x := a.b%c", ".b%c"),
        ("x := a.b%c%", ".b%c%"),
        ("x := a.b%c + 1", ".b%c"),
        ("x := a.b.c%c", ".b.c%c"),
        ("x := \"a\".b%c", ".b%c"),
        ("x := 1.5%c", ".5%c"),
        ("x := 0.0%c", ".0%c"),
        ("x := a.%b%", ".%b%"),
        ("x := a.b%c%d", ".b%c%d"),
        ("x := %a.b%", ".b%"),
        ("x := %a.b%c", ".b%c"),
        ("x := a.b% c", ".b%"),
        ("x := a.b%%c", ".b%%c"),
        ("x := a.if%c", ".if%c"),
        ("x := .5%c", ".5%c"),
        ("x := a.b%", ".b%"),
        ("x := a.%", ".%"),
        ("x := a.b%c.5", ".b%c.5"),
        ("x := a.5%c", ".5%c"),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Ambiguous or invalid use of \".\"\n     Specifically: {text}"),
            "the script is {script}"
        );
    }
}

/// The name of a member of the v1 may not be a text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `x := a."b"` is refused with "This character is not allowed here." and the
/// rest of the line, from the quote: the `x := a."b" + 1` names `"b" + 1`.
#[test]
fn the_text_of_the_name_of_a_member_is_refused_by_the_v1() {
    let cases = [
        ("x := a.\"b\"", "\"b\""),
        ("x := a.\"b\" + 1", "\"b\" + 1"),
        ("x := a.\"b\".c", "\"b\".c"),
        ("x := a.\"b\"c", "\"b\"c"),
        ("x := {a: 1}.\"a\"", "\"a\""),
        ("x := a.\"\"", "\"\""),
        ("x := a.\"b\"()", "\"b\"()"),
        ("x := a.\"b\" := 1", "\"b\" := 1"),
    ];
    for (script, text) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("This character is not allowed here.\n     Specifically: {text}"),
            "the script is {script}"
        );
    }
}

/// The percent sign that closes a name of the v1 is in the operand of the one
/// that opens it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the space
/// and the operator end the operand, and the name that the percent sign opens
/// is closed by a percent sign of the same operand: the `x := %a % b` is
/// refused with the operand "%a", and the `x := %a+b%` with "%a".
#[test]
fn the_percent_sign_that_closes_a_name_of_the_v1_is_in_the_operand() {
    let cases = [
        ("x := %a % b", "%a"),
        ("x := %a+b%", "%a"),
        ("x := a%b %c", "a%b"),
        ("x := a%b+c%", "a%b"),
        ("x := %a%b%", "%a%b%"),
    ];
    for (script, operand) in cases {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!(
                "This parameter contains a variable name missing its ending percent sign.\n     Specifically: {operand}"
            ),
            "the script is {script}"
        );
    }
}

/// The reference of a name in an expression of the v1 reads the variable that
/// it names.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the value
/// of the reference is the value of the variable whose name is the value of
/// the variable that the reference names: the `a := "b"` and the `x := %a%`
/// give the value of the variable "b", and the `a := 1` and the `x := %a%`
/// give an empty value, because there is no variable whose name is "1".
#[test]
fn the_reference_of_a_name_in_an_expression_of_the_v1_reads_the_variable_that_it_names() {
    let report = run("b := 7\na := \"b\"\nx := %a%\nFileAppend, [%x%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[7]".to_string()]);

    let report = run("a := 1\nx := %a%\nFileAppend, [%x%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The line of the statement and the name of the function that runs.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `A_LineNumber` is the line of the statement that runs, and the
/// `A_ThisFunc` is the name of the function that runs. The tree answered an
/// empty text for the two.
#[test]
fn the_line_of_the_statement_and_the_name_of_the_function_that_runs() {
    let report = run("x := 1\nFileAppend, [%A_LineNumber%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    let report = run("f() {\n  FileAppend, [%A_ThisFunc%], *\n}\nf()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[f]".to_string()]);

    let report = run("f() {\n  FileAppend, [%A_LineNumber%], *\n}\nf()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[2]".to_string()]);

    // Outside a function the name is empty.
    let report = run("FileAppend, [%A_ThisFunc%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The variables that the runtime owns are values in the substitution of the
/// v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `%A_Index%` is "0" outside a loop, and the other variables that the
/// runtime owns are an empty text.
#[test]
fn the_variables_that_the_runtime_owns_are_values_in_the_substitution_of_the_v1() {
    let report = run("FileAppend, [%A_Index%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[0]".to_string()]);

    let report = run("FileAppend, [%A_LoopField%], *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]".to_string()]);
}

/// The names of the tail of a list of the v1 are checked.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// reads the tail of a list as symbols, and the name of each one of them is
/// checked: the `x := 1, a"b"` is refused at the load with "The following
/// variable name contains an illegal character:" and the name of it, and so
/// is the `x := 1, "a"b"` with the name "b"".
///
/// The name of a function is not the name of a variable, and the v1 does not
/// refuse it: the `x := 1, a"b"(2)` is refused with "Call to nonexistent
/// function.".
#[test]
fn the_names_of_the_tail_of_a_list_of_the_v1_are_checked() {
    for (script, name) in [
        ("x := 1, a\"b\"", "a\"b\""),
        ("x := 1, 5\"a\"", "5\"a\""),
        ("x := 1, \"a\"b\"", "b\""),
        ("x := 1, FileAppend, a\"b\", *", "a\"b\""),
        ("x := \"\"a,b\"\",c\"", "b\"\""),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("The following variable name contains an illegal character:\n\"{name}\""),
            "the script is {script}"
        );
    }

    // The name of a function is not the name of a variable.
    assert_eq!(
        the_refusal_of_the_load("x := 1, a\"b\"(2)"),
        "Call to nonexistent function.\n     Specifically: a\"b\"(2)"
    );
}

/// The `ObjBindMethod` of the v1 binds a method of an object.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 makes
/// the binding too, and it does not check the name of the method. The third
/// parameter is not a failure either.
#[test]
fn the_obj_bind_method_of_the_v1_binds_the_method() {
    let report = run("t := {v: 42}\nf := ObjBindMethod(t, \"Method\")");
    assert!(report.ok, "{:?}", report.error);

    // The name of the method is not checked.
    let report = run("t := {v: 42}\nf := ObjBindMethod(t, \"Nope\")");
    assert!(report.ok, "{:?}", report.error);

    // The third parameter is not a failure.
    let report = run("t := {v: 42}\nf := ObjBindMethod(t, \"Method\", 1)");
    assert!(report.ok, "{:?}", report.error);
}

/// The number of the parameters of the `ObjBindMethod` of the v1 is checked at
/// the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the call
/// with one parameter is refused with "Too few parameters passed to function."
/// and the text of the call.
#[test]
fn the_obj_bind_method_of_the_v1_wants_two_parameters() {
    assert_eq!(
        the_refusal_of_the_load("t := {v: 42}\nf := ObjBindMethod(t)"),
        "Too few parameters passed to function.\n     Specifically: ObjBindMethod(t)"
    );
}

/// The call of the name that holds the binding is refused by the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 does
/// not know that the name is a function, and the call is refused at the load.
#[test]
fn the_call_of_the_binding_of_the_v1_is_refused() {
    assert_eq!(
        the_refusal_of_the_load("t := {v: 42}\nf := ObjBindMethod(t, \"Method\")\nf(8)"),
        "Call to nonexistent function.\n     Specifically: f(8)"
    );
}

/// The `Loop Files` of the v1 is the `Loop` whose first parameter is the word
/// "Files": the pattern of the files is the second parameter and the mode is
/// the third one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Loop Files, *.txt` walks over the files that match the pattern, and the
/// tree did not carry the form at all: the pattern was the word "Files" and
/// the mode was the pattern.
#[test]
fn the_loop_files_of_the_v1_takes_the_pattern_of_the_files() {
    let (report, calls) =
        run_and_the_calls("Loop Files, *.txt\n{\n  FileAppend, [%A_LoopFileName%], *\n}\n");
    assert!(report.ok, "{:?}", report.error);
    // The machine is asked for the size, the attributes and the times of every
    // file of the loop, after the one of the listing.
    assert_eq!(calls.first().map(String::as_str), Some("list_files *.txt"));
    assert_eq!(
        report.output,
        vec!["[a.txt]".to_string(), "[b.txt]".to_string()]
    );
}

/// The mode of the `Loop Files` of the v1 is a set of letters, and the letter
/// that is not one of them is refused when the loop runs.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the "R"
/// walks into the folders, the "D" and the "K" give the folders, the "F" and
/// the "V" give the files, and the spaces and the tabs between them are
/// ignored. The "A" is not one of them.
#[test]
fn the_mode_of_the_loop_files_of_the_v1_is_a_set_of_letters() {
    // The mode that asks for the folders gives none: the machine of the case
    // has none.
    let (report, calls) = run_and_the_calls("Loop Files, *.txt, D\n{\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls.first().map(String::as_str), Some("list_files *.txt"));
    assert!(report.output.is_empty());

    // The letter that is not one of them is refused when the loop runs.
    let report = run("Loop Files, *.txt, A\n{\n}\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #3 invalid.\n     Specifically: A")
    );
}

/// The `#Warn` of the v1 is carried, and the warnings are off when the
/// script does not say.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 has
/// a `#Warn` of its own, with the types "UseUnsetLocal", "UseUnsetGlobal",
/// "UseEnv", "LocalSameAsGlobal", "ClassOverwrite" and "All", and the modes
/// "MsgBox", "StdOut", "OutputDebug" and "Off". The warnings of the v1 are
/// off when the script does not say.
#[test]
fn the_warn_of_the_v1_is_carried_and_the_warnings_are_off_by_default() {
    let report = run("#Warn UseUnsetGlobal\nx := nope\n");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

/// The variable that is read and never written is warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// of the warning names the kind of the variable -- "nope  (a global
/// variable)" -- and the script goes on.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the value
/// of an assignment is materialized twice by the v1, and the warning is
/// given once for each materialization -- so the warning is **two**.
#[test]
fn the_variable_that_is_read_and_never_written_is_warned_about_in_the_v1() {
    let report = run("#Warn UseUnsetGlobal, StdOut\nx := nope\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(report.warnings[0].line, 2);
    assert_eq!(
        report.warnings[0].message,
        "This variable has not been assigned a value.\n     Specifically: nope  (a global variable)"
    );
    assert_eq!(
        report.output,
        vec![
            "(2) : ==> Warning: This variable has not been assigned a value.\n     Specifically: nope  (a global variable)".to_string(),
            "(2) : ==> Warning: This variable has not been assigned a value.\n     Specifically: nope  (a global variable)".to_string(),
        ]
    );
}

/// The local variable that is read and never written is warned about, and the
/// local that has the name of a global says so.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of
/// the warning of a local that has the name of a global one says it -- "x  (a
/// local variable with same name as a global)".
#[test]
fn the_local_variable_that_is_read_and_never_written_is_warned_about_in_the_v1() {
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // value of an assignment is materialized twice, and the warning is given
    // once for each materialization -- so the warning is **two**.
    let report = run("#Warn UseUnsetLocal, StdOut\nf() {\n  y := nope\n}\nf()\n");
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This variable has not been assigned a value.\n     Specifically: nope  (a local variable)"
    );
    let report = run("#Warn UseUnsetLocal, StdOut\nx := 1\nf() {\n  y := x\n}\nf()\n");
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(
        report.warnings[0].message,
        "This variable has not been assigned a value.\n     Specifically: x  (a local variable with same name as a global)"
    );
}

/// The environment variable that is accessed is warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of
/// it says that an environment variable is being accessed, and it names it.
#[test]
fn the_environment_variable_that_is_accessed_is_warned_about_in_the_v1() {
    let report = run("#Warn UseEnv, StdOut\nFileAppend, %AHK_TEST_ENV%, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        report.warnings[0].message,
        "An environment variable is being accessed; see #NoEnv.\n     Specifically: AHK_TEST_ENV"
    );
}

/// The environment variable that is not there is not warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the warning
/// of the environment is given when the variable is there, and the name that the
/// environment does not have is a name that has no value.
#[test]
fn the_environment_variable_that_is_not_there_is_not_warned_about_in_the_v1() {
    let report = run("#Warn UseEnv, StdOut\nFileAppend, %AHK_TEST_NO_ENV%, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The name that the environment does not have is a name that has no value.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name that
/// is not a variable of the script and not of the environment is warned about
/// as a variable that has no value.
#[test]
fn the_name_that_is_not_in_the_environment_is_warned_about_in_the_v1() {
    let report = run("#Warn UseUnsetGlobal, StdOut\nFileAppend, %AHK_TEST_NO_ENV%, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 2);
    assert_eq!(
        report.warnings[0].message,
        "This variable has not been assigned a value.\n     Specifically: AHK_TEST_NO_ENV  (a global variable)"
    );
}

/// The local variable that has the name of a global one is warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of
/// the warning names the variable and the function of it -- "x  (in function
/// f)" -- and the line of it is the line that opens the body of the function.
#[test]
fn the_local_that_has_the_name_of_a_global_is_warned_about_in_the_v1() {
    let report = run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  x := 2\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function f)"
    );
}

/// The local of a method that has the name of a global one is warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the method is "A.m" -- the class and the method -- and the line of the
/// warning is the line that opens the body of the method.
#[test]
fn the_local_of_a_method_that_has_the_name_of_a_global_is_warned_about_in_the_v1() {
    let report =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nclass A {\n  m() {\n    x := 2\n  }\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 4);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function A.m)"
    );
}

/// The local that is only read is a local of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the scope of
/// a function of the v1 is its own, and the name that it only reads is a local
/// of it: the `f() { y := x }` has a local "x" when the script has a global
/// "x". The line of the warning is the line that opens the body.
#[test]
fn the_local_that_is_only_read_is_warned_about_in_the_v1() {
    let report = run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  y := x\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function f)"
    );
}

/// The name that a text of the v1 reads is a local of the function too.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// a variable of the v1 is between two percent signs, and the text of a
/// command that reads it is a local of the function that holds the command.
#[test]
fn the_local_that_is_read_by_a_text_is_warned_about_in_the_v1() {
    let report =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  FileAppend, %x%, *\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function f)"
    );
}

/// The body of a function may be on a line of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 names
/// the line that opens the body of the function, and not the line of the name
/// of it.
#[test]
fn the_line_of_the_warning_of_a_local_is_the_line_that_opens_the_body_in_the_v1() {
    let report = run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf()\n{\n  x := 2\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 4);
}

/// The class that a variable overwrites is warned about.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text of
/// it is "Class may be overwritten." and the name of the class, and the line
/// of it is the line of the write that overwrites it.
#[test]
fn the_class_that_is_overwritten_is_warned_about_in_the_v1() {
    let report = run("#Warn ClassOverwrite, StdOut\nclass A {\n}\nA := 5\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 4);
    assert_eq!(
        report.warnings[0].message,
        "Class may be overwritten.\n     Specifically: A"
    );
    // The class that is overwritten inside a function is warned about too.
    let report = run("#Warn ClassOverwrite, StdOut\nclass A {\n}\nf() {\n  A := 5\n}\nf()\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 5);
}

/// The line that never runs is warned about in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 has
/// the type "Unreachable" of the `#Warn`, and the text of the warning is the
/// one of the v2 -- "This line will never execute, due to Return preceding
/// it." -- at the line that comes right after the statement that leaves the
/// level. The "All" of the v1 carries the type too.
#[test]
fn the_line_that_never_runs_is_warned_about_in_the_v1() {
    let report = run("#Warn Unreachable, StdOut\nreturn\nx := 1\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This line will never execute, due to Return preceding it."
    );
    assert_eq!(
        report.output,
        vec![
            "(3) : ==> Warning: This line will never execute, due to Return preceding it."
                .to_string()
        ]
    );
    // The "All" of the v1 carries the type too.
    let report = run("#Warn All, StdOut\nreturn\nx := 1\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    // The type of the v2 that the v1 does not have is refused.
    let error =
        ahk::parse_with("#Warn VarUnset, StdOut", dialect::v1()).expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn VarUnset"
    );
}

/// The class of the v1 has the property with a getter.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the getter
/// that is in a block of commands answers the value of the property.
#[test]
fn the_class_of_the_v1_has_the_property_with_a_getter() {
    let report = run(
        "class C\n{\n    p {\n        get {\n            return 1\n        }\n    }\n}\ninst := new C\nx := inst.p\nFileAppend, %x%, *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The setter of the v1 writes the value that is given to it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the body of
/// the setter is a scope, and the name "value" is the value that is written.
#[test]
fn the_setter_of_the_v1_writes_the_value_that_is_given_to_it() {
    let report = run(
        "class C\n{\n    p {\n        set {\n            this.stored := value\n        }\n    }\n}\ninst := new C\ninst.p := 7\nx := inst.stored\nFileAppend, %x%, *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7".to_string()]);
}

/// The body of the getter of the v1 is a scope of its own.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `local`
/// of the body of the getter is a local of it, and the global is not seen:
/// the getter answers the local that has no value.
#[test]
fn the_body_of_the_getter_of_the_v1_is_a_scope_of_its_own() {
    let report = run(
        "class C\n{\n    p {\n        get {\n            local n := 5\n            return n\n        }\n    }\n}\ninst := new C\nx := inst.p\nFileAppend, %x%, *",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5".to_string()]);
}

/// The expression after the arrow is not of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Not a valid property getter/setter.\n     Specifically: get
/// => 1".
#[test]
fn the_expression_after_the_arrow_is_not_of_the_v1() {
    let error = ahk::parse_with(
        "class C\n{\n    p {\n        get => 1\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the arrow is refused");
    assert_eq!(
        error.message,
        "Not a valid property getter/setter.\n     Specifically: get => 1"
    );
    assert_eq!(error.line, 4);
}

/// The body of the getter that is on the line of the member is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Not a valid property getter/setter.\n     Specifically: get
/// { return 1 }".
#[test]
fn the_body_of_the_getter_of_the_v1_that_is_on_the_line_of_the_member_is_refused() {
    let error = ahk::parse_with(
        "class C\n{\n    p {\n        get { return 1 }\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the body is refused");
    assert_eq!(
        error.message,
        "Not a valid property getter/setter.\n     Specifically: get { return 1 }"
    );
    assert_eq!(error.line, 4);
}

/// The static member of the property is refused.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 has no
/// static member, and it refuses it with "Invalid class variable
/// declaration.\n     Specifically: p {".
#[test]
fn the_static_member_of_the_property_of_the_v1_is_refused() {
    let error = ahk::parse_with(
        "class C\n{\n    static p {\n        get {\n            return 1\n        }\n    }\n}",
        dialect::v1(),
    )
    .expect_err("the static property is refused");
    assert_eq!(
        error.message,
        "Invalid class variable declaration.\n     Specifically: p {"
    );
    assert_eq!(error.line, 3);
}

/// The member that has no body is a method of the property.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses it with "Missing "{".\n     Specifically: p.get()".
#[test]
fn the_member_of_the_property_of_the_v1_that_has_no_body_is_a_method() {
    let error = ahk::parse_with("class C\n{\n    p {\n        get\n    }\n}", dialect::v1())
        .expect_err("the member without a body is refused");
    assert_eq!(error.message, "Missing \"{\"\n     Specifically: p.get()");
    assert_eq!(error.line, 4);
}

/// The parameters that the v1 leaves out are not a refusal of the load.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// control of the `ControlGetPos` may be left out, and the name of the file
/// of the `FileSetAttrib` may be left out: the window that was found last is
/// the one that is asked, and the file of the loop that runs is the one that
/// is changed.
#[test]
fn the_parameters_that_the_v1_leaves_out_are_not_a_refusal_of_the_load() {
    for script in ["ControlGetPos", "FileSetAttrib, +H"] {
        let statements =
            ahk::parse_with(script, dialect::v1()).expect("the script of the v1 is not refused");
        assert!(!statements.is_empty());
    }
}

/// The file of the `FileSetAttrib` that is not there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command that cannot be done is not a failure of the script: the
/// `ErrorLevel` is zero and the script goes on. The twenty combinations of
/// five forms of the name and four forms of the command answer zero.
#[test]
fn the_file_of_the_file_set_attrib_that_is_not_there_is_not_a_failure() {
    let report = run("FileSetAttrib, +H, nothere.txt\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The mode of the `GroupClose` is the "A" or the "R".
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode
/// may be left out, and the text that is there and is not the "A" nor the
/// "R" is refused at the load.
#[test]
fn the_mode_of_the_group_close_is_the_a_or_the_r() {
    for script in ["GroupClose, a", "GroupClose, a, A", "GroupClose, a, R"] {
        let statements =
            ahk::parse_with(script, dialect::v1()).expect("the script of the v1 is not refused");
        assert!(!statements.is_empty());
    }
    let error = the_refusal_of_the_load("GroupClose, a, b");
    assert_eq!(
        error,
        "Parameter #2 invalid.\n     Specifically: b"
    );
}

/// The first parameter of the `Thread` is an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the text
/// of a parameter that is not written with the percent signs is a literal
/// that the v1 refuses at the load.
#[test]
fn the_first_parameter_of_the_thread_is_an_expression() {
    let error = the_refusal_of_the_load("Thread, 5");
    assert_eq!(
        error,
        "Parameter #1 invalid.\n     Specifically: 5"
    );
    let statements = ahk::parse_with("Thread, %5%", dialect::v1())
        .expect("the script of the v1 is not refused");
    assert!(!statements.is_empty());
}

/// The folder of the `FileCreateDir` that is there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// folder that is already there is not a failure of the script: the
/// `ErrorLevel` is zero and the script goes on.
#[test]
fn the_folder_of_the_file_create_dir_that_is_there_is_not_a_failure() {
    let report = run("FileCreateDir, C:\\work\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The folder of the `SetWorkingDir` that is not there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command that cannot be done is not a failure of the script: the
/// `ErrorLevel` is one and the script goes on.
#[test]
fn the_folder_of_the_set_working_dir_that_is_not_there_is_not_a_failure() {
    let report = run("SetWorkingDir, no_such_folder\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The window of the `WinGetTitle` that is not there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// variable of the caller is empty, the `ErrorLevel` keeps the value it had,
/// and the script goes on.
#[test]
fn the_window_of_the_win_get_title_that_is_not_there_is_not_a_failure() {
    let report = run("WinGetTitle, out, no_such_window\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The title of a window that is named with the quotes is not found.
///
/// The title of a window is a legacy text in the v1: the quotes that
/// surround it are a part of it, and the official v1 looks for a window
/// whose title begins with them. Measured on the binary of the
/// v1.1.37.02 (`scripts/v1-probes/probe-winquote.ahk`): the
/// `WinGetTitle, out, "Untitled - Notepad"` answers the empty text, and the
/// `WinGetTitle, out, Untitled - Notepad` answers "Untitled - Notepad". The
/// tree used to strip the quotes -- the one deliberate divergence of the
/// v1 -- and it reads the title the way the official does now.
#[test]
fn the_title_of_a_window_that_is_named_with_the_quotes_is_empty() {
    let report = run_with_windows(
        "WinGetTitle, out, \"the window of the machine\"\n",
        vec![a_window_of_the_machine(
            0x421812,
            "the window of the machine",
            "the text of the window",
        )],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("".into()))
    );
}

/// The text of a window of another program that is named with the quotes
/// of the v1 is not found either: the quotes are a part of the title.
#[test]
fn the_text_of_a_window_that_is_named_with_the_quotes_is_empty() {
    let report = run_with_windows(
        "WinGetText, out, \"the window of the machine\"\n",
        vec![a_window_of_the_machine(
            0x421812,
            "the window of the machine",
            "the text of the window",
        )],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("".into()))
    );
}

/// A window whose title has the quotes in it is found when the title is
/// written the way it is -- with the quotes. Measured on the binary of the
/// v1.1.37.02 (`scripts/v1-probes/probe-winquote.ahk`, line 21).
#[test]
fn a_title_that_carries_the_quotes_is_found_with_them() {
    let report = run_with_windows(
        "WinGetTitle, out, \"the window of the machine\"\n",
        vec![a_window_of_the_machine(
            0x421812,
            "\"the window of the machine\"",
            "the text of the window",
        )],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("\"the window of the machine\"".into()))
    );
}

/// The title of a window that is named without the quotes is the title of
/// it.
///
/// This is the way that the v1 writes a title, and the way that the
/// official v1 reads it: measured on the binary of the v1.1.37.02, the
/// `WinGetTitle, out, Untitled - Notepad` answers "Untitled - Notepad".
#[test]
fn the_title_of_a_window_that_is_named_without_the_quotes_is_the_title_of_it() {
    let report = run_with_windows(
        "WinGetTitle, out, the window of the machine\n",
        vec![a_window_of_the_machine(
            0x421812,
            "the window of the machine",
            "the text of the window",
        )],
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("the window of the machine".into()))
    );
}

/// The file of the `FileInstall` that is not there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command that cannot be done is not a failure of the script: the
/// `ErrorLevel` is one and the script goes on.
#[test]
fn the_file_of_the_file_install_that_is_not_there_is_not_a_failure() {
    let report = run("FileInstall, nothere.bin, C:\\work\\there.bin\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The file of the `IniRead` that is not there is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the output variable
/// holds `ERROR` when the key is not there, and the command is not a
/// failure of the script: the `ErrorLevel` keeps the value it had.
#[test]
fn the_file_of_the_ini_read_that_is_not_there_is_not_a_failure() {
    let report = run("IniRead, out, no_such_file.ini, section, key\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("ERROR".into())));
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The section of the `IniRead` that is not there is the empty text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `IniRead` of a
/// section that is not there, without a key, answers the empty text, and
/// not "ERROR": the command is not a failure of the script.
#[test]
fn the_section_of_the_ini_read_that_is_not_there_is_the_empty_text() {
    let report = run("IniRead, out, no_such_file.ini, section\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("x"), Some(&Value::Text("0".into())));
}

/// The line that calls a function whose name the script builds is an action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `%s_Callback%(wParam)`
/// calls the function whose name the script builds, and the line is not
/// refused with "This line does not contain a recognized action.".
#[test]
fn the_line_that_calls_a_function_whose_name_the_script_builds_is_an_action() {
    let report = run(
        "F(wParam) {\n   return 0\n}\ns_Callback := \"F\"\n%s_Callback%(1)\nx := 1",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The file of the `IniWrite` that cannot be written is not a failure.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// command that cannot be done is not a failure of the script: the
/// `ErrorLevel` is one and the script goes on.
#[test]
fn the_file_of_the_ini_write_that_cannot_be_written_is_not_a_failure() {
    let report = run("IniWrite, value, no_such_folder\\file.ini, section, key\nx := ErrorLevel");
    assert!(report.ok);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `FileAppend` of the v1 writes the linefeeds of the text as CR+LF unless
/// the text already contains CR+LF (measured on AutoHotkey v1.1.37.02).
#[test]
fn the_file_append_of_the_v1_writes_the_linefeeds_as_a_carriage_return_and_a_linefeed() {
    let (report, calls) = run_and_the_calls(
        "text := \"one`ntwo\"\nFileAppend, %text%, the-file.txt",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        calls,
        vec!["append_file the-file.txt one\r\ntwo".to_string()]
    );

    let (report2, calls2) = run_and_the_calls(
        "text := \"one`ntwo`r`nthree\"\nFileAppend, %text%, the-file.txt",
    );
    assert!(report2.ok, "{:?}", report2.error);
    assert_eq!(
        calls2,
        vec!["append_file the-file.txt one\ntwo\r\nthree".to_string()]
    );
}

// -- the window of the script --------------------------------------------------------

/// The `Gui, Add` of the v1 makes the window of the script and puts the
/// control in it.
///
/// The v1 has one window of the script at a time, and the `Gui, Add` makes
/// it when there is none. The kind of the control is the name that the
/// machine knows: the "Button" of the v1 is the "button" of the machine.
#[test]
fn the_gui_add_of_the_v1_makes_the_window_of_the_script_and_puts_the_control_in_it() {
    // The v1: `Gui, Add, Type, Options, Text`. The options are the third
    // parameter and the text is the fourth: measured in the CHM of
    // v1.1.37.02, "Gui , Add, ControlType , Options, Text".
    let (report, calls) = run_and_the_calls("Gui, Add, Button, , Hello");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["gui_open ", "gui_add button Hello"]);
}

#[test]
fn v1_gui_add_without_text_leaves_control_empty() {
    // The options of the `Gui, Add` are not the text of the control: the
    // v1 reads the text of the fourth parameter, and the third is the
    // one of the options.
    let (report, calls) = run_and_the_calls("Gui, Add, Button, Hello");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["gui_open ", "gui_add button "]);
}

/// The `Gui, Show` of the v1 shows the window that is there: it does not
/// make a second one.
#[test]
fn the_gui_show_of_the_v1_shows_the_window_that_is_there() {
    let (report, calls) = run_and_the_calls("Gui, Add, Button, , Hello\nGui, Show");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        calls,
        vec!["gui_open ", "gui_add button Hello", "gui_open ", "gui_show"]
    );
}

/// The `Gui, New` of the v1 takes the place of the window that is there.
#[test]
fn the_gui_new_of_the_v1_takes_the_place_of_the_window_that_is_there() {
    let (report, calls) = run_and_the_calls("Gui, Add, Button, , Hello\nGui, New");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        calls,
        vec![
            "gui_open ",
            "gui_add button Hello",
            "gui_destroy",
            "gui_open "
        ]
    );
}

/// The `Gui, +Resize` of the v1 asks the machine for the option of the
/// window.
#[test]
fn the_gui_option_of_the_v1_asks_the_machine_for_the_option_of_the_window() {
    let (report, calls) = run_and_the_calls("Gui, Add, Button, , Hello\nGui, +Resize");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"gui_option resize true ".to_string()),
        "{calls:?}"
    );
}

/// The `Gui` of the v1 writes nothing: the first parameter of it is the
/// sub-command and not the variable that receives the answer.
///
/// The command that took the first parameter for a variable was refused
/// with "Parameter #1 of Gui requires a VarRef, but received a String.".
#[test]
fn the_gui_of_the_v1_writes_nothing_into_the_sub_command() {
    let report = run("Gui, Add, Button, , Hello");
    assert!(report.ok, "{:?}", report.error);
}

/// The `GuiControl` of the v1 writes the text of the control.
#[test]
fn the_gui_control_of_the_v1_writes_the_text_of_the_control() {
    let (report, calls) = run_and_the_calls("Gui, Add, Edit, Hello\nGuiControl, Text, Edit1, Bye");
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.contains(&"gui_value 1 Bye".to_string()), "{calls:?}");
}

/// The `GuiControlGet` of the v1 writes the text of the control into the
/// variable of the caller.
#[test]
fn the_gui_control_get_of_the_v1_writes_the_text_of_the_control_into_the_variable_of_the_caller() {
    let report = run("Gui, Add, Edit, , Hello\nGuiControlGet, out, , Edit1");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("Hello".into())));
}

/// The `GuiControlGet` of the v1 with the "Name" answers the name of the
/// variable of the control.
///
/// The CHM of the v1.1.37.02 says of the sub-command: "Retrieves the name
/// of the control's associated variable. If it doesn't have one,
/// OutputVar is made blank." The control that the case makes has no
/// variable of its own, and the answer is the empty text.
#[test]
fn the_gui_control_get_with_the_name_answers_the_name_of_the_control() {
    let report = run("Gui, Add, Edit, Hello\nGuiControlGet, out, Name, Edit1");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("".into())));
}

/// The `GuiControlGet` of the v1 with the "Name" answers the name of the
/// variable of the control when the control has one.
#[test]
fn the_gui_control_get_with_the_name_answers_the_variable_of_the_control() {
    let report = run("Gui, Add, Edit, vMyEdit\nGuiControlGet, out, Name, MyEdit");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("MyEdit".into())));
}

/// The `Gui, Menu` of the v1 puts the items of the menu of the script on
/// the bar of the window.
#[test]
fn the_gui_menu_of_the_v1_puts_the_items_of_the_menu_of_the_script_on_the_window() {
    let (report, calls) = run_and_the_calls(
        "MyFunc() {\n}\nMenu, MyMenu, Add, Item, MyFunc\nGui, Menu, MyMenu",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"gui_menu_bar [[\"Item\",false,true,\"MyFunc\"]]".to_string()),
        "{calls:?}"
    );
}

/// An item of the menu of the script whose callback begins with a colon
/// opens the menu that is behind the colon, and the bar of the window
/// carries the items of that menu.
///
/// The v1: "To have MenuItemName become a submenu -- which is a menu item
/// that opens a new menu when selected -- specify for LabelOrSubmenu a
/// colon followed by the MenuName of an existing custom menu" (the CHM of
/// the v1.1.37.02, `Menu.htm`).
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, PVbar, Add, &File, :PVfile` of a script of the v1 opens the
/// menu `PVfile` when the item is chosen, and the bar of the window has
/// five items that are five popups.
#[test]
fn the_item_of_the_menu_that_opens_a_menu_carries_the_items_of_it() {
    let (report, calls) = run_and_the_calls(
        "MyFunc() {\n}\nMenu, PVfile, Add, Item, MyFunc\nMenu, PVbar, Add, &File, :PVfile\nGui, Menu, PVbar",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(
            &"gui_menu_bar [[\"&File\",false,true,\"\",[[\"Item\",false,true,\"MyFunc\"]]]]"
                .to_string()
        ),
        "{calls:?}"
    );
}

/// An item of the menu of the script whose callback begins with a colon
/// is not a callback: choosing it runs the menu that it opens.
#[test]
fn the_item_of_the_menu_that_opens_a_menu_has_no_callback() {
    let (report, calls) = run_and_the_calls(
        "MyFunc() {\n}\nMenu, PVfile, Add, Item, MyFunc\nMenu, PVbar, Add, &File, :PVfile\nGui, Menu, PVbar",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        !calls.contains(&"gui_menu_bar [[\"&File\",false,true,\":PVfile\"]]".to_string()),
        "{calls:?}"
    );
}

/// A change in a menu that a bar opens is a change in the bar: the bar of
/// the window shows the items of the submenu.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, PVfile, Add, Item` of a script of the v1 is in the bar of
/// the window of the program, under the item `&File`.
#[test]
fn a_change_in_a_menu_that_the_bar_opens_rewrites_the_bar() {
    let (report, calls) = run_and_the_calls(
        "MyFunc() {\n}\nMyFunc2() {\n}\nMenu, PVfile, Add, Item, MyFunc\nMenu, PVbar, Add, &File, :PVfile\nMenu, PVfile, Add, Item2, MyFunc2\nGui, Menu, PVbar",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(
            &"gui_menu_bar [[\"&File\",false,true,\"\",[[\"Item\",false,true,\"MyFunc\"],[\"Item2\",false,true,\"MyFunc2\"]]]]"
                .to_string()
        ),
        "{calls:?}"
    );
}

/// The sub-command of the `Gui` that the v1 does not know is refused when
/// the script is loaded.
///
/// Measured on the binary of v1.1.37.02: the `Gui, PVx:
/// NoSuchThing` is refused with "Parameter #1 invalid." and the script
/// does not run at all.
#[test]
fn the_gui_sub_command_that_the_v1_does_not_know_is_refused_when_the_script_is_loaded() {
    let refusal = the_refusal_of_the_load("Gui, NoSuchThing");
    assert!(refusal.contains("Parameter #1 invalid."), "{refusal}");
    assert!(refusal.contains("NoSuchThing"), "{refusal}");
}

/// The `Menu` of the v1 makes a menu that has the name that the script gave
/// it, and the `MenuGetHandle` and the `MenuGetName` are the two ways of
/// asking about it.
#[test]
fn the_menu_of_the_v1_makes_a_menu_that_has_the_name_that_the_script_gave_it() {
    let report = run(
        "Item:\nMenu, MyMenu, Add, Item\nh := MenuGetHandle(\"MyMenu\")\nn := MenuGetName(h)",
    );
    assert!(report.ok, "{:?}", report.error);
    let handle: i64 = match report.variables.get("h") {
        Some(Value::Int(handle)) => *handle,
        Some(Value::Text(handle)) => handle.as_str().parse().unwrap_or(0),
        _ => panic!("the handle of the menu is not a number"),
    };
    assert!(handle > 0);
    assert_eq!(report.variables.get("n"), Some(&Value::Text("MyMenu".into())));
}

/// The `Menu, MyBar, Delete` of the bar of the window of the script is not
/// a failure of the script: the bar stays and the script goes on.
///
/// Measured on the binary of the v1.1.37.02: the `Menu, MyBar, Delete` of
/// the bar of the window of the script leaves the bar alone, the
/// `ErrorLevel` stays at zero, and the script goes on -- the statements
/// after it run.
#[test]
fn the_delete_of_the_bar_of_the_window_leaves_the_script_alive() {
    let report = run(
        "Item:\nMenu, MyBar, Add, Item, Item\ne1 := ErrorLevel\nGui, Menu, MyBar\n\
         e2 := ErrorLevel\nMenu, MyBar, Delete\ne3 := ErrorLevel\nx := 1",
    );
    assert!(report.ok, "{:?}", report.error);
    // The `ErrorLevel` is zero before the delete and after it: the machine
    // refuses to destroy the menu, and the refusal is not a failure of the
    // script.
    assert_eq!(report.variables.get("e1"), Some(&Value::Text("0".into())), "e1");
    assert_eq!(report.variables.get("e2"), Some(&Value::Text("0".into())), "e2");
    assert_eq!(report.variables.get("e3"), Some(&Value::Text("0".into())), "e3");
    // The statement after the delete ran: the script went on.
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

/// The `Menu` of the v1 refuses the item that is not there, and the script
/// stops there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Delete, NotThere` of a script of the v1 is refused with
/// "Nonexistent menu item. Specifically: NotThere", and the script stops
/// there. The AHK-H (the runtime that the QPV asks for) says the same.
#[test]
fn the_menu_of_the_v1_refuses_the_item_that_is_not_there_and_the_script_stops() {    let report = run(
        "Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Delete, NotThere\nx := 1",
    );
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Nonexistent menu item.\n     Specifically: NotThere")
    );
    // The script stopped at the line of the refusal.
    assert_eq!(report.variables.get("x"), None);
}

/// The `Menu` of the v1 renames the item that the third parameter names,
/// and the item keeps its place in the menu.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Rename, First, Other` of a script of the v1 renames the
/// item `First` into `Other`, and the item keeps its place in the menu.
/// The CHM of the v1.1.37.02 says that the new name comes first, and the
/// binary is the one that counts.
#[test]
fn the_menu_of_the_v1_renames_the_item_that_the_third_parameter_names() {
    let (report, calls) = run_and_the_calls(
        "First:\nSecond:\nMenu, MyMenu, Add, First\nMenu, MyMenu, Add, Second\nMenu, MyMenu, Rename, First, Other\nGui, Menu, MyMenu",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(
            &"gui_menu_bar [[\"Other\",false,true,\"First\"],[\"Second\",false,true,\"Second\"]]"
                .to_string()
        ),
        "{calls:?}"
    );
}

/// The `Menu` of the v1 refuses the `Insert` of an item that the menu does
/// not have.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Insert, Second, Label` of a script of the v1 is refused
/// with "Nonexistent menu item. Specifically: Second", and the script
/// stops there.
#[test]
fn the_menu_of_the_v1_refuses_the_insert_of_an_item_that_is_not_there() {
    let report = run(
        "First:\nLabel:\nMenu, MyMenu, Add, First\nMenu, MyMenu, Insert, Second, Label",
    );
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Nonexistent menu item.\n     Specifically: Second")
    );
}

/// The `Menu` of the v1 puts the item of the callback above the item that
/// the third parameter names.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Insert, First, Label` of a script of the v1 puts the
/// item `Label` above the item `First` -- the name of the item that it
/// puts there is the name of the callback, and not the name of the item.
/// The CHM of the v1.1.37.02 says that the item of the third parameter
/// goes above the last item of the menu, and the binary is the one that
/// counts.
#[test]
fn the_menu_of_the_v1_inserts_the_item_of_the_callback_above_the_item_that_is_named() {
    let (report, calls) = run_and_the_calls(
        "First:\nSecond:\nLabel:\nMenu, MyMenu, Add, First\nMenu, MyMenu, Add, Second\nMenu, MyMenu, Insert, First, Label\nGui, Menu, MyMenu",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(
            &"gui_menu_bar [[\"Label\",false,true,\"Label\"],[\"First\",false,true,\"First\"],[\"Second\",false,true,\"Second\"]]"
                .to_string()
        ),
        "{calls:?}"
    );
}

/// The `Menu` of the v1 refuses the delete of the tray.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray,
/// Delete` of a script of the v1 is refused with "Tray menu must not be
/// deleted.", and the script stops there. The AHK-H (the runtime that the
/// QPV asks for) says the same.
#[test]
fn the_menu_of_the_v1_refuses_the_delete_of_the_tray() {
    let report = run("Menu, Tray, Delete");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(report.error.as_deref(), Some("Tray menu must not be deleted."));
}

/// The `Menu` of the v1 accepts the icon of the tray without a file, and the
/// tip of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Icon`
/// without a file is accepted and the icon of the tray goes away, and the
/// `Menu, Tray, Tip, text` is accepted.
#[test]
fn the_menu_of_the_v1_accepts_the_icon_of_the_tray_without_a_file() {
    let report = run("Menu, Tray, Icon");
    assert!(report.ok, "{:?}", report.error);

    let report = run("Menu, Tray, Tip, the text");
    assert!(report.ok, "{:?}", report.error);
}

/// The `Menu` of the v1 refuses the icon of the tray that cannot be loaded,
/// with the path of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Icon`
/// of a file that is not there is refused with "Can't load icon." and the
/// path of the file after it.
#[test]
fn the_menu_of_the_v1_refuses_the_icon_of_the_tray_that_cannot_be_loaded() {
    let report = run("Menu, Tray, Icon, C:\\does-not-exist\\fake.ico");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Can't load icon.\n     Specifically: C:\\does-not-exist\\fake.ico")
    );
}

/// The desktop of the stub of a module: the `canonical_path` of a bare
/// name answers the path of the working directory of it, the way the
/// `GetFullPathNameW` of the machine does, and the reader of the icons
/// takes an icon only from the path of the file of the module.
struct TheModuleIconStub;

impl Desktop for TheModuleIconStub {}
impl Pictures for TheModuleIconStub {}
impl Windows for TheModuleIconStub {}
impl WindowsRead for TheModuleIconStub {}
impl WindowsChange for TheModuleIconStub {}
impl Screen for TheModuleIconStub {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Err("this stub has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this stub has no screen".into())
    }
}
impl Pointer for TheModuleIconStub {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Keyboard for TheModuleIconStub {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Network for TheModuleIconStub {}
impl Sound for TheModuleIconStub {}
impl Dialogs for TheModuleIconStub {}
impl Com for TheModuleIconStub {}
impl Native for TheModuleIconStub {}
impl Hotkeys for TheModuleIconStub {}
impl Timers for TheModuleIconStub {}
impl Clipboard for TheModuleIconStub {}
impl Processes for TheModuleIconStub {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Machine for TheModuleIconStub {
    fn the_path_of_a_module(&mut self, name: &str) -> Result<String, String> {
        if name.eq_ignore_ascii_case("shell32.dll") {
            Ok("C:\\WINDOWS\\System32\\SHELL32.dll".to_string())
        } else {
            Err(format!("the module of the machine is not there: {name}"))
        }
    }

    fn icon_of_a_file(&mut self, path: &str, _number: i64) -> Result<(), String> {
        if path == "C:\\WINDOWS\\System32\\SHELL32.dll" {
            Ok(())
        } else {
            Err(format!("the file has no icon: {path}"))
        }
    }
}
impl Files for TheModuleIconStub {
    fn canonical_path(&mut self, path: &str) -> Result<String, String> {
        Ok(format!("C:\\the-place-of-the-script\\{path}"))
    }
}

/// The `Menu, Tray, Icon` of the v1 takes the icon of a bare module name,
/// and `A_IconFile` answers the path of the file of the module.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 (2026-12-20, ahk-mcp
/// isolated desktop): `Menu, Tray, Icon, shell32.dll, 4` loads the icon of
/// the system DLL and `A_IconFile` answers
/// `C:\WINDOWS\System32\SHELL32.dll`, while the path of the working
/// directory of the bare name holds no DLL.
#[test]
fn the_menu_of_the_v1_takes_the_icon_of_a_bare_module_name() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(
        "Menu, Tray, Icon, shell32.dll, 4\nFileAppend, % A_IconFile \":\" A_IconNumber, *",
        dialect::v1(),
    )
    .expect("the script of the v1 parses");
    let mut desktop = TheModuleIconStub;
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["C:\\WINDOWS\\System32\\SHELL32.dll:4"]);
}

/// The `Menu` of the v1 refuses the item of the tray that is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Check,
/// NotThere` of a script of the v1 is refused with "Nonexistent menu item.
/// Specifically: NotThere", and the script stops there.
#[test]
fn the_menu_of_the_v1_refuses_the_item_of_the_tray_that_is_not_there() {
    let report = run("Menu, Tray, Check, NotThere");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Nonexistent menu item.\n     Specifically: NotThere")
    );
}

/// The `Menu` of the v1 adds the item to the menu of the tray, and the menu
/// of the tray is the menu that the name "Tray" names.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Add,
/// Item, Cb` of a script of the v1 adds the item to the menu of the tray,
/// and the `MenuGetHandle("Tray")` answers the handle of it.
#[test]
fn the_menu_of_the_v1_adds_the_item_to_the_menu_of_the_tray() {
    let report = run("Cb:\nMenu, Tray, Add, Item, Cb\nh := MenuGetHandle(\"Tray\")");
    assert!(report.ok, "{:?}", report.error);
    let handle: i64 = match report.variables.get("h") {
        Some(Value::Int(handle)) => *handle,
        Some(Value::Text(handle)) => handle.as_str().parse().unwrap_or(0),
        _ => panic!("the handle of the menu is not a number"),
    };
    assert!(handle > 0);
}

/// The `Menu` of the v1 refuses the callback of an item of the tray that
/// names neither a label nor a function of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Add,
/// Item` of a script of the v1 is refused with "Target label does not
/// exist. Specifically: Item", and the script stops there.
#[test]
fn the_menu_of_the_v1_refuses_the_callback_of_an_item_of_the_tray_that_is_not_there() {
    let report = run("Menu, Tray, Add, Item");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Target label does not exist.\n     Specifically: Item")
    );
}

/// The `Menu` of the v1 accepts the default of the tray without an item.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray,
/// Default` of a script of the v1 is accepted, and it is the default of the
/// whole tray.
#[test]
fn the_menu_of_the_v1_accepts_the_default_of_the_tray_without_an_item() {
    let report = run("Menu, Tray, Default");
    assert!(report.ok, "{:?}", report.error);
}

/// Run a script of the v1 and answer with the report and with what the
/// machine was asked, and with the item that the user chooses when the
/// machine shows a menu.
fn run_and_the_calls_with_the_chosen(script: &str, chosen: &str) -> (Report, Vec<String>) {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(Some(chosen.to_string())),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(dialect::v1())
        .run(&statements);
    let calls = desktop.calls.into_inner();
    (report, calls)
}

/// The menu of the tray of the v1 has the standard items, and the items of
/// the script go after them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and on the AHK-H (the
/// runtime that the QPV asks for): the menu of the tray of a script has ten
/// items -- the "&Open", the "&Help", a separator, the "&Window Spy", the
/// "&Reload This Script", the "&Edit This Script", a separator, the
/// "&Suspend Hotkeys", the "&Pause Script" and the "E&xit".
///
/// The source of the v1 says the same (`script_menu.cpp:1280-1308` of
/// v1.1.37.02): the standard items are the ones of `AppendStandardItems`,
/// and they go before the items of the script.
#[test]
fn the_menu_of_the_tray_of_the_v1_has_the_standard_items() {
    let (report, calls) = run_and_the_calls("Item:\nMenu, Tray, Add, Item");
    assert!(report.ok, "{:?}", report.error);
    let items: Vec<String> = calls
        .iter()
        .filter(|call| {
            call.starts_with("menu_update") || call.starts_with("menu_add")
        })
        .cloned()
        .collect();
    assert_eq!(
        items,
        vec![
            "menu_add 1 &Open \u{1}Open".to_string(),
            "menu_add 1 &Help \u{1}Help".to_string(),
            "menu_add 1  \u{1}".to_string(),
            "menu_add 1 &Window Spy \u{1}WindowSpy".to_string(),
            "menu_add 1 &Reload This Script \u{1}Reload".to_string(),
            "menu_add 1 &Edit This Script \u{1}Edit".to_string(),
            "menu_add 1  \u{1}".to_string(),
            "menu_add 1 &Suspend Hotkeys \u{1}Suspend".to_string(),
            "menu_add 1 &Pause Script \u{1}Pause".to_string(),
            "menu_add 1 E&xit \u{1}Exit".to_string(),
            // The item of the script goes after the standard ones.
            "menu_add 1 Item Item".to_string(),
        ]
    );
}

/// The `Menu, Tray, NoStandard` of the v1 takes the standard items away, and
/// the `Menu, Tray, Standard` puts them back.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray,
/// NoStandard` of a script of the v1 takes the ten standard items away from
/// the menu of the tray, and the `Menu, Tray, Standard` puts them back at
/// the bottom of it.
#[test]
fn the_menu_of_the_tray_of_the_v1_takes_the_standard_items_away_and_puts_them_back() {
    let (report, calls) = run_and_the_calls("Menu, Tray, NoStandard");
    assert!(report.ok, "{:?}", report.error);
    let gone: Vec<String> = calls
        .iter()
        .filter(|call| call.starts_with("menu_delete"))
        .cloned()
        .collect();
    assert_eq!(gone.len(), 10, "{gone:?}");
    assert!(gone.contains(&"menu_delete 1 &Open".to_string()), "{gone:?}");

    let (report, calls) = run_and_the_calls("Menu, Tray, NoStandard\nMenu, Tray, Standard");
    assert!(report.ok, "{:?}", report.error);
    let back: Vec<String> = calls
        .iter()
        .filter(|call| {
            call.starts_with("menu_update") || call.starts_with("menu_add")
        })
        .cloned()
        .collect();
    // The ten items go in when the menu is made, and the ten go back in
    // when the script asks for them.
    assert_eq!(back.len(), 20, "{back:?}");
    assert!(back.contains(&"menu_add 1 &Open \u{1}Open".to_string()), "{back:?}");
}

/// The `Menu, Tray, DeleteAll` of the v1 takes the items of the script away
/// and the standard items stay.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray,
/// DeleteAll` of a script of the v1 takes the items that the script put in
/// the menu of the tray away, and the standard items stay.
#[test]
fn the_delete_all_of_the_menu_of_the_tray_of_the_v1_keeps_the_standard_items() {
    let (report, calls) =
        run_and_the_calls("Item:\nMenu, Tray, Add, Item\nMenu, Tray, DeleteAll");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_delete 1 Item".to_string()),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|call| call.starts_with("menu_delete_all")),
        "{calls:?}"
    );
}

/// The item of the menu of the tray that suspends the hotkeys suspends them
/// when the user chooses it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the "&Suspend Hotkeys"
/// of the menu of the tray suspends the hotkeys of the script, and the
/// `A_IsSuspended` answers "On" after it.
#[test]
fn the_suspend_of_the_menu_of_the_tray_of_the_v1_suspends_the_hotkeys() {
    let (report, calls) =
        run_and_the_calls_with_the_chosen("Menu, Tray, Show\nx := A_IsSuspended", "\u{1}Suspend");
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.contains(&"menu_show 1".to_string()), "{calls:?}");
    assert_eq!(report.variables.get("x"), Some(&Value::Text("1".into())));
}

#[test]
fn the_window_spy_of_the_menu_of_the_tray_of_the_v1_launches_window_spy() {
    let (report, calls) =
        run_and_the_calls_with_the_chosen("Menu, Tray, Show", "\u{1}WindowSpy");
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.contains(&"menu_show 1".to_string()), "{calls:?}");
    assert!(
        calls.contains(&"launch_window_spy".to_string()),
        "{calls:?}"
    );
}

/// The `Menu, MyMenu, Standard` of the v1 makes the menu and puts the ten
/// standard items in it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and on the AHK-H (the
/// runtime that the QPV asks for): the `Menu, MyMenu, Standard` of a script
/// makes the menu "MyMenu" with the ten standard items -- the "&Open", the
/// "&Help", a separator, the "&Window Spy", the "&Reload This Script", the
/// "&Edit This Script", a separator, the "&Suspend Hotkeys", the "&Pause
/// Script" and the "E&xit".
#[test]
fn the_standard_items_of_the_v1_go_into_the_menu_that_the_script_names() {
    let (report, calls) = run_and_the_calls("Menu, MyMenu, Standard");
    assert!(report.ok, "{:?}", report.error);
    let items: Vec<String> = calls
        .iter()
        .filter(|call| {
            call.starts_with("menu_update") || call.starts_with("menu_add")
        })
        .cloned()
        .collect();
    assert_eq!(items.len(), 10, "{items:?}");
    assert!(
        items.contains(&"menu_add 1 &Open \u{1}Open".to_string()),
        "{items:?}"
    );
    assert!(
        items.contains(&"menu_add 1 E&xit \u{1}Exit".to_string()),
        "{items:?}"
    );
}

/// The `Menu, MyMenu, Standard` of the v1 puts the standard items at the end
/// of the menu, and the item that the script put in it before stays in front
/// of them.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and on the AHK-H: the
/// `Menu, MyMenu, Add, Item` and the `Menu, MyMenu, Standard` of a script
/// leave the menu with the item in front and the ten standard items after
/// it.
#[test]
fn the_standard_items_of_the_v1_go_to_the_end_of_the_menu() {
    let (report, calls) =
        run_and_the_calls("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Standard");
    assert!(report.ok, "{:?}", report.error);
    let items: Vec<String> = calls
        .iter()
        .filter(|call| {
            call.starts_with("menu_update") || call.starts_with("menu_add")
        })
        .cloned()
        .collect();
    assert_eq!(items.len(), 11, "{items:?}");
    assert_eq!(items[0], "menu_add 1 Item Item");
}

/// The `Menu, MyMenu, NoStandard` of the v1 takes the standard items away and
/// leaves the menu.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and on the AHK-H: the
/// `Menu, MyMenu, Standard` and the `Menu, MyMenu, NoStandard` of a script
/// leave the menu with no items, and the menu is still there.
#[test]
fn the_no_standard_of_the_v1_takes_the_standard_items_away() {
    let (report, calls) = run_and_the_calls("Menu, MyMenu, Standard\nMenu, MyMenu, NoStandard");
    assert!(report.ok, "{:?}", report.error);
    let gone: Vec<String> = calls
        .iter()
        .filter(|call| call.starts_with("menu_delete"))
        .cloned()
        .collect();
    assert_eq!(gone.len(), 10, "{gone:?}");

    // The menu is still there.
    let report = run("Menu, MyMenu, Standard\nMenu, MyMenu, NoStandard\nh := MenuGetHandle(\"MyMenu\")");
    assert!(report.ok, "{:?}", report.error);
    let handle: i64 = match report.variables.get("h") {
        Some(Value::Int(handle)) => *handle,
        Some(Value::Text(handle)) => handle.as_str().parse().unwrap_or(0),
        _ => panic!("the handle of the menu is not a number"),
    };
    assert!(handle > 0);
}

/// The `Menu, MyMenu, NoStandard` of the v1 refuses a menu that is not
/// there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, NoStandard` of a script that has no menu "MyMenu" is
/// refused at the run with "Menu does not exist." and the name of the menu
/// after it, and the menu is not made.
#[test]
fn the_no_standard_of_the_v1_refuses_a_menu_that_is_not_there() {
    let (report, calls) = run_and_the_calls("Menu, MyMenu, NoStandard");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Menu does not exist.\n     Specifically: MyMenu")
    );
    assert!(
        !calls.iter().any(|call| call.starts_with("menu_create")),
        "{calls:?}"
    );
}

/// The commands of the tray are refused in a menu that has a name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Tip, the text`, the `Menu, MyMenu, Click, 1`, the `Menu,
/// MyMenu, MainWindow` and the `Menu, MyMenu, NoMainWindow` are refused with
/// "Supported only for the tray menu" and the name of the menu after it.
///
/// The refusal is at the load: the script does not run at all. The refusal
/// of the tray comes before the complaint of the parameters that follow the
/// sub-command, and the `Menu, MyMenu, MainWindow, extra` is refused the
/// same way, and not with "Parameter #3 and beyond should be omitted in this
/// case.".
#[test]
fn the_commands_of_the_tray_are_refused_in_a_menu_that_has_a_name() {
    for script in [
        "Menu, MyMenu, Tip, the text",
        "Menu, MyMenu, Click, 1",
        "Menu, MyMenu, MainWindow",
        "Menu, MyMenu, NoMainWindow",
        "Menu, MyMenu, MainWindow, extra",
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            "Supported only for the tray menu\n     Specifically: MyMenu",
            "the script is {script}"
        );
    }
}

/// The commands of a menu with a name are refused when the menu is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, NoStandard`, the `Menu, MyMenu, Color, 0x123456` and the
/// `Menu, MyMenu, NoIcon, Item` of a script that has no menu "MyMenu" are
/// refused at the run with "Menu does not exist." and the name of the menu
/// after it.
#[test]
fn the_commands_of_a_menu_with_a_name_are_refused_when_the_menu_is_not_there() {
    for script in [
        "Menu, MyMenu, NoStandard",
        "Menu, MyMenu, Color, 0x123456",
        "Menu, MyMenu, NoIcon, Item",
    ] {
        let report = run(script);
        assert!(!report.ok, "the line was accepted: {script}");
        assert_eq!(
            report.error.as_deref(),
            Some("Menu does not exist.\n     Specifically: MyMenu"),
            "{script}"
        );
    }
}

/// The colour of a menu that is there is accepted.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Color, 0x123456` of a script that has the menu "MyMenu" is
/// accepted. The tree does not carry the colour of a menu, and it ignores
/// the command the way it ignores the colour of the tray.
#[test]
fn the_colour_of_a_menu_that_is_there_is_accepted() {
    let report = run("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Color, 0x123456");
    assert!(report.ok, "{:?}", report.error);
}

/// The `NoIcon` of an item of a menu wants the name of the item.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, NoIcon` of a menu that is there is refused at the run with
/// "Parameter #3 must not be blank in this case." when the item is not
/// named, and the `Menu, MyMenu, NoIcon, NotThere` of a menu that is there
/// is refused with "Nonexistent menu item." and the name of the item after
/// it.
#[test]
fn the_no_icon_of_the_v1_wants_the_name_of_the_item() {
    let report = run("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, NoIcon");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #3 must not be blank in this case.")
    );
    let report = run("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, NoIcon, NotThere");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Nonexistent menu item.\n     Specifically: NotThere")
    );
}

/// The `NoIcon` of an item takes the image of it away.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, NoIcon, Item` of a menu that has the item is accepted, and
/// the image of the item goes away.
#[test]
fn the_no_icon_of_the_v1_takes_the_image_of_the_item_away() {
    let (report, calls) = run_and_the_calls("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, NoIcon, Item");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_set_icon 1 Item  1".to_string()),
        "{calls:?}"
    );
}

/// The standard items of the v1 are not addressable by their name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-28 and on the
/// AHK-H (the runtime that the QPV asks for), which say the same: the
/// `Menu, MyMenu, Delete, &Open`, the `Menu, MyMenu, Check, &Open`, the
/// `Menu, MyMenu, Rename, &Open, Other` and the `Menu, MyMenu, Enable,
/// &Open` of a script that has the standard items are refused at the run
/// with "Nonexistent menu item." and the name of the item after it, and the
/// `Menu, MyMenu, Add, &Open, Cb` is accepted and adds an item of its own.
#[test]
fn the_standard_items_of_the_v1_are_not_addressable_by_their_name() {
    for script in [
        "Menu, MyMenu, Standard\nMenu, MyMenu, Delete, &Open",
        "Menu, MyMenu, Standard\nMenu, MyMenu, Check, &Open",
        "Menu, MyMenu, Standard\nMenu, MyMenu, Rename, &Open, Other",
        "Menu, MyMenu, Standard\nMenu, MyMenu, Enable, &Open",
    ] {
        let report = run(script);
        assert!(!report.ok, "the line was accepted: {script}");
        assert_eq!(
            report.error.as_deref(),
            Some("Nonexistent menu item.\n     Specifically: &Open"),
            "{script}"
        );
    }
    // The `Add` of an item of the name of a standard item adds an item of
    // its own: the menu has eleven items.
    let (report, calls) =
        run_and_the_calls("Cb:\nMenu, MyMenu, Standard\nMenu, MyMenu, Add, &Open, Cb");
    assert!(report.ok, "{:?}", report.error);
    let items: Vec<String> = calls
        .iter()
        .filter(|call| {
            call.starts_with("menu_update") || call.starts_with("menu_add")
        })
        .cloned()
        .collect();
    assert_eq!(items.len(), 11, "{items:?}");
    assert!(items.contains(&"menu_add 1 &Open Cb".to_string()), "{items:?}");
}

/// The menu of the tray of the script is the one that the icon of the tray
/// opens.
///
/// The v1: the icon of the tray of the script opens the menu of the tray of
/// the script, and the item that the user chooses runs its callback.
#[test]
fn the_menu_of_the_tray_of_the_script_is_the_one_that_the_icon_of_the_tray_opens() {
    let (report, calls) = run_and_the_calls("Menu, Tray, Show");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"the_menu_of_the_tray 1".to_string()),
        "{calls:?}"
    );
}

/// The `Menu` of the v1 shows the menu of the tray and waits for the user,
/// and the tree shows it to the machine too.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `Menu, Tray, Show`
/// of a script of the v1 shows the menu of the tray -- the window of the menu
/// is the one of the class "#32768" -- and the script waits for the choice of
/// the user. The `Menu, Tray, Show, X, Y` shows the menu of the tray at the
/// place that the script gave, and waits the same way.
#[test]
fn the_menu_of_the_v1_shows_the_menu_of_the_tray_and_the_tree_shows_it_too() {
    let (report, calls) = run_and_the_calls("Menu, Tray, Show");
    assert!(report.ok, "{:?}", report.error);
    assert!(calls.contains(&"menu_show 1".to_string()), "{calls:?}");

    // The place that the script gave is the place of the menu, added to the
    // place of the window that is in front.
    let (report, calls) = run_and_the_calls("Menu, Tray, Show, 10, 20");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_show_at 1 110 220".to_string()),
        "{calls:?}"
    );
}

/// The place of the menu is the place of the window that is in front, added
/// to the place that the script gave.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Show, 10, 10` of a script of the v1 shows the menu at the
/// place (10, 10) of the window that was in front of the machine -- the
/// window was at (484, 141) and the menu appeared at (494, 151).
#[test]
fn the_menu_of_the_v1_is_shown_at_the_place_of_the_window_that_is_in_front() {
    let (report, calls) =
        run_and_the_calls("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Show, 10, 20");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_show_at 1 110 220".to_string()),
        "{calls:?}"
    );
}

/// The `CoordMode, Menu, Screen` of the v1 makes the place of the menu the
/// place of the screen.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `CoordMode, Menu, Screen` and the `Menu, MyMenu, Show, 10, 10` of a
/// script of the v1 show the menu at the place (10, 10) of the screen.
#[test]
fn the_menu_of_the_v1_is_shown_at_the_place_of_the_screen_when_the_coord_mode_says_it() {
    let (report, calls) = run_and_the_calls(
        "Item:\nCoordMode, Menu, Screen\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Show, 10, 20",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_show_at 1 10 20".to_string()),
        "{calls:?}"
    );
}

/// The `CoordMode, Menu, Client` of the v1 makes the place of the menu the
/// place of the client area of the window that is in front.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `CoordMode, Menu, Client` and the `Menu, MyMenu, Show, 10, 20` of a
/// script of the v1 show the menu at the place of the client area of the
/// window that was in front of the machine.
#[test]
fn the_menu_of_the_v1_is_shown_at_the_place_of_the_client_area_when_the_coord_mode_says_it() {
    let (report, calls) = run_and_the_calls(
        "Item:\nCoordMode, Menu, Client\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Show, 10, 20",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"menu_show_at 1 118 220".to_string()),
        "{calls:?}"
    );
}

/// The coordinate that the script does not give is the place of the mouse.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Show, 10` of a script of the v1 shows the menu at the
/// place (10) of the window that was in front of the machine and at the
/// place of the mouse.
#[test]
fn the_menu_of_the_v1_keeps_the_place_of_the_mouse_for_the_coordinate_that_is_not_given() {
    let (report, calls) =
        run_and_the_calls("Item:\nMenu, MyMenu, Add, Item\nMenu, MyMenu, Show, 10");
    assert!(report.ok, "{:?}", report.error);
    // The fake has the pointer at the place (120, 340).
    assert!(
        calls.contains(&"menu_show_at 1 110 340".to_string()),
        "{calls:?}"
    );
}

/// The `Menu` of the v1 refuses the callback of an item that names neither
/// a label nor a function of the script.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Add, &Item, NoSuchThing` of a script of the v1 is refused
/// with "Target label does not exist. Specifically: NoSuchThing", and the
/// script stops there. The AHK-H (the runtime that the QPV asks for) says
/// the same.
#[test]
fn the_menu_of_the_v1_refuses_the_callback_that_names_nothing() {
    let report = run("Menu, MyMenu, Add, &Item, NoSuchThing");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Target label does not exist.\n     Specifically: NoSuchThing")
    );
}

/// The `Menu` of the v1 refuses the item that has no callback when the
/// script has no label with the name of the item.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Add, &Item` of a script that has no label `Item` is
/// refused with "Target label does not exist. Specifically: &Item" -- the
/// name of the item as the script wrote it, the "&" of the accelerator
/// included. The label `Item` is enough for the same line to be accepted.
#[test]
fn the_menu_of_the_v1_refuses_the_item_without_a_callback_when_the_label_is_not_there() {
    let report = run("Menu, MyMenu, Add, &Item");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Target label does not exist.\n     Specifically: &Item")
    );

    // The label of the item is the target when the script gives no callback.
    let report = run("Item:\nMenu, MyMenu, Add, &Item");
    assert!(report.ok, "{:?}", report.error);
}

/// The `Menu` of the v1 refuses the item that opens a menu that the script
/// has not made.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Add, &Item, :Sub` of a script that has no menu `Sub` is
/// refused with "Submenu does not exist. Specifically: Sub", and the
/// script stops there. The order matters: the menu has to be made before
/// the item that opens it.
#[test]
fn the_menu_of_the_v1_refuses_the_submenu_that_is_not_there() {
    let report = run("Menu, MyMenu, Add, &Item, :Sub");
    assert!(!report.ok, "the line was accepted");
    assert_eq!(
        report.error.as_deref(),
        Some("Submenu does not exist.\n     Specifically: Sub")
    );

    // The menu that is made before the item that opens it is accepted.
    let report = run("Cb:\nMenu, Sub, Add, &Other, Cb\nMenu, MyMenu, Add, &Item, :Sub");
    assert!(report.ok, "{:?}", report.error);
}

/// The `Menu` of the v1 accepts the callback that is a function of the
/// script, and the one that is a label of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Menu, MyMenu, Add, &Item, MyFunc` of a script that has the function
/// `MyFunc` is accepted, and the label of the script is accepted too.
#[test]
fn the_menu_of_the_v1_accepts_the_callback_that_is_a_function_or_a_label() {
    let report = run("MyFunc() {\n}\nMenu, MyMenu, Add, &Item, MyFunc");
    assert!(report.ok, "{:?}", report.error);

    let report = run("Cb:\nMenu, MyMenu, Add, &Item, Cb");
    assert!(report.ok, "{:?}", report.error);

    // The label of a function is a label of the script too.
    let report = run("F() {\nCb:\nreturn\n}\nMenu, MyMenu, Add, &Item, Cb");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn v1_regex_match_supports_ahk_options_pseudo_array_and_omitted_output_var() {
    let report = run(
        "p1 := RegExMatch(\"Check\", \"i)(disable|check)\")\n\
         p2 := RegExMatch(\"abc123\", \"i)([a-z]+)(\\d+)\", m)\n\
         p3 := RegExMatch(\"abc123\", \"i)(\\d+)\", , 1)\n\
         p4 := RegExMatch(\"abc123\", \"i)(\\d+)\", 0)\n\
         r1 := RegExReplace(\"FooBAR\", \"i)bar\", \"baz\", , 1)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("p1"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("p2"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("m"), Some(&Value::Text("abc123".into())));
    assert_eq!(report.variables.get("m1"), Some(&Value::Text("abc".into())));
    assert_eq!(report.variables.get("m2"), Some(&Value::Text("123".into())));
    assert_eq!(report.variables.get("p3"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("p4"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("r1"), Some(&Value::Text("Foobaz".into())));
}

#[test]
fn v1_menu_separators_are_not_collapsed_and_use_error_level_is_accepted() {
    let (report, calls) = run_and_the_calls(
        "F() {\n}\nS() {\n}\nT() {\n}\n\
         Menu, M, UseErrorLevel\n\
         Menu, M, Add, First, F\n\
         Menu, M, Add\n\
         Menu, M, Add, Second, S\n\
         Menu, M, Add\n\
         Menu, M, Add, Third, T\n\
         Gui, Menu, M",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(
            &"gui_menu_bar [[\"First\",false,true,\"F\"],[\"\",false,true],[\"Second\",false,true,\"S\"],[\"\",false,true],[\"Third\",false,true,\"T\"]]"
                .to_string()
        ),
        "{calls:?}"
    );
}

#[test]
fn v1_global_free_releases_registered_callback_without_native_call() {
    let report = run(
        "Fn(a, b) {\n\
         \treturn a + b\n\
         }\n\
         cb := RegisterCallback(\"Fn\", \"F\")\n\
         res := DllCall(\"GlobalFree\", \"UPtr\", cb)\n\
         cb2 := RegisterCallback(\"Fn\", \"F\")\n\
         res2 := DllCall(\"kernel32\\GlobalFree\", \"Ptr\", cb2)\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_ne!(report.variables.get("cb"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("res"), Some(&Value::Text("0".into())));
    assert_eq!(report.variables.get("res2"), Some(&Value::Text("0".into())));
}

#[test]
fn v1_a_args_is_super_global_array_and_populated_from_with_args() {
    let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let source = "ReadArgs() {\n\
                  \treturn A_Args.Count() . \":\" . A_Args[1] . \":\" . A_Args[2]\n\
                  }\n\
                  out := ReadArgs()\n\
                  len := A_Args.Length()\n";
    let statements = ahk::parse_with(source, dialect::v1()).expect("parses");
    let mut desktop = Fake {
        clipboard: String::new(),
        calls: RefCell::new(Vec::new()),
        modes: RefCell::new(Vec::new()),
        fired: RefCell::new(Vec::new()),
        gui: RefCell::new(None),
        guis: RefCell::new(BTreeMap::new()),
        menus: RefCell::new(0),
        bar: RefCell::new(0),
        chosen: RefCell::new(None),
        windows: Vec::new(),
        boxes: RefCell::new(Vec::new()),
        the_button: "OK".to_string(),
    };
    let rt = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .with_args(vec!["first.png".into(), "second.png".into()]);
    let report = rt.run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("2:first.png:second.png".into()))
    );
    assert_eq!(report.variables.get("len"), Some(&Value::Text("2".into())));
    assert_eq!(report.variables.get("0"), Some(&Value::Text("2".into())));
    assert_eq!(
        report.variables.get("1"),
        Some(&Value::Text("first.png".into()))
    );
}

#[test]
fn v1_multi_dimensional_index_assignment_auto_vivifies_nested_objects() {
    let report = run(
        "list := []\n\
         list[1, 1] := \"C:\\img\\a.png\"\n\
         list[1, 2] := 42\n\
         list[2, 1, \"name\"] := \"nested\"\n\
         list[1, 2] += 8\n\
         a := list[1, 1]\n\
         b := list[1, 2]\n\
         c := list[2, 1, \"name\"]\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("a"),
        Some(&Value::Text("C:\\img\\a.png".into()))
    );
    assert_eq!(report.variables.get("b"), Some(&Value::Text("50".into())));
    assert_eq!(
        report.variables.get("c"),
        Some(&Value::Text("nested".into()))
    );
}

#[test]
fn v1_instr_supports_zero_and_negative_starting_pos() {
    let report = run(
        "s := \"a\\b\\c\"\n\
         r1 := InStr(s, \"\\\", 0, 0)\n\
         r2 := InStr(s, \"\\\", 0, -1)\n\
         r3 := InStr(s, \"\\\", 0, 0, 2)\n\
         r4 := InStr(\"a.b.c\", \".\", 0, -1)\n\
         r5 := InStr(\"abc.\", \".\", 0, 0)\n\
         r6 := InStr(\"abc.\", \".\", 0, -1)\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("r1"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("r2"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("r3"), Some(&Value::Text("2".into())));
    assert_eq!(report.variables.get("r4"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("r5"), Some(&Value::Text("4".into())));
    assert_eq!(report.variables.get("r6"), Some(&Value::Text("0".into())));
}

#[test]
fn v1_address_of_allows_v2_class_and_builtin_names_and_floor_div_zero_is_blank() {
    let report = run(
        "VarSetCapacity(Buffer, 16, 0)\n\
         a := &Buffer\n\
         b := &ErrorLevel\n\
         c := 5 // 0\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(matches!(
        report.variables.get("a"),
        Some(Value::Text(n)) if n.as_str().parse::<i64>().unwrap_or(0) != 0
    ));
    assert!(matches!(
        report.variables.get("b"),
        Some(Value::Text(n)) if n.as_str().parse::<i64>().unwrap_or(0) != 0
    ));
    assert_eq!(report.variables.get("c"), Some(&Value::Text("".into())));
}

/// Measured on the binary of v1.1.37.02: an escaped percent sign in a legacy
/// command parameter is a literal character and does not open a variable name.
#[test]
fn the_escaped_percent_sign_of_the_v1_is_a_literal() {
    let script = "MsgBox `%\nMsgBox `% becoming `\"\n";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "the escaped percent sign in a command parameter must load"
    );
}

/// Measured on the binary of v1.1.37.02: a percent sign followed by a space
/// or tab at the start of an expression parameter forces the expression and is
/// omitted (`var2 := % var1 "bar"`, `Global var3 := % var2 " test"`). Inside
/// an expression or with nothing after it, the percent sign opens a variable
/// reference instead.
#[test]
fn the_percent_space_at_the_start_of_an_expression_of_the_v1_forces_the_expression() {
    let report = run(
        "var1 = foo\n\
         var2 := % var1 \"bar\"\n\
         Global var3 := % var2 \" test\"\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("var2"),
        Some(&Value::Text("foobar".into()))
    );
    assert_eq!(
        report.variables.get("var3"),
        Some(&Value::Text("foobar test".into()))
    );
    for bad in ["x := 10 + % a", "x := (% a)", "x := % % a", "x := % "] {
        assert_eq!(
            the_refusal_of_the_load(bad),
            "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %",
            "the script is {bad}"
        );
    }
}

/// Measured on the binary of v1.1.37.02: when a legacy command has a
/// continuation section followed by more parameters (`), 4`), verbatim
/// parameter slicing must read from the merged line rather than the shorter
/// physical opening line.
#[test]
fn the_command_of_the_v1_with_a_continuation_section_keeps_the_trailing_parameters() {
    let script = "\
title := \"greeting\"
var1 = hello
var2 := \"goodbye\"
var3 = `n`tstay away
MsgBox, 1, % title,
(
%var1% World!
%var2% for now!
sorry, could not... %var3%
), 4
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "continuation section with trailing parameter must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// Measured on the binary of v1.1.37.02: a same-line action of a command with
/// a body (`IfEqual, var, val, MsgBox % "..."`) separates its command name
/// from its first parameter before checking percent signs, while still
/// refusing unclosed percent signs in the action's own parameters.
#[test]
fn the_same_line_action_of_a_legacy_if_splits_command_name_and_forced_expression() {
    let script = "\
var = val

IfEqual, var, val, MsgBox,
(
    1p simple
)

IfEqual, var, val, MsgBox % \"
(
    1p forced
)\"

IfEqual, var, val, MsgBox, 1, title,
(
    4p simple only text
)

IfEqual, var, val, MsgBox, 1, title, % \"
(
    4p forced only text
)\"

IfEqual, var, val, MsgBox, 1, title,
(
    4p simple with timeout
), 4

IfEqual, var, val, MsgBox, 1, title, % \"
(
    4p forced with timeout
)\", 4
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "msgbox_cont-sect-mix must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
    assert_eq!(
        the_refusal_of_the_load("var = val\nIfEqual, var, val, MsgBox, a%b\n"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert_eq!(
        the_refusal_of_the_load("var = val\nIfEqual, var, val, MsgBox a%b\n"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
}

/// Measured on the binary of v1.1.37.02: `Switch` and `Case` accept the
/// optional command comma before their arguments (`Switch, num {`, `Case, 0:`).
#[test]
fn the_switch_and_case_of_the_v1_accept_a_comma() {
    let report = run(
        "num := 2\n\
         out := \"\"\n\
         Switch, num {\n\
             Case 0: out := \"A\"\n\
             Case, 2: out := \"C\"\n\
             Default: out := \"F\"\n\
         }\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("out"), Some(&Value::Text("C".into())));
}

/// Measured on the binary of v1.1.37.02: an assignment with no right-hand
/// value before a comma in a multi-statement line loads (`var := , eVar := 1`,
/// `, eVar5 := , eVar6 := 2`).
#[test]
fn the_empty_assignment_before_a_comma_in_the_v1_loads() {
    let script = "\
lVar1 = legStr, comma does not allow chained leg assign
lVar2 = ...leg assign must be on its own line
var:= , eVar:= eVar0:=\"000\", eVar1 := 001, eVar2  := 2 , eVar3 := \"test3\", eVar4 := eVar2 . eVar1
, eVar5:=, eVar6 := eVar3 . eVar4, eVar7 := \"\" . eVar0 . eVar6, eVar8 := lVar1 . \"`n`n\" . eVar7 . \"`n`n\" . lVar2
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "empty assignment before comma must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// Measured on the binary of v1.1.37.02: a bare `local` as the first
/// statement of a function may be immediately followed by a bare `static`
/// (force-local + assume-static mode), while `static` followed by `local`,
/// `local` followed by another statement and `static`, or `global` followed
/// by `static` are refused.
#[test]
fn the_bare_static_after_the_bare_local_of_the_v1_loads() {
    let ok = "ForceLocalAndAssumeStatic() {\n\tlocal\n\tstatic\n\tglobal g1 := 1\n}\n";
    assert!(
        ahk::parse_with(ok, ahk::dialect::v1()).is_ok(),
        "local + static must load: {:?}",
        ahk::parse_with(ok, ahk::dialect::v1()).err()
    );
    for (bad, word) in [
        ("f() {\n\tstatic\n\tlocal\n}\n", "local"),
        ("f() {\n\tlocal\n\tx := 1\n\tstatic\n}\n", "static"),
        ("f() {\n\tglobal\n\tstatic\n}\n", "static"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(bad),
            format!("This line does not contain a recognized action.\n     Specifically: {word}"),
            "script: {bad}"
        );
    }
}

/// Measured on the binary of v1.1.37.02: once `#EscapeChar` changes the
/// escape character away from the backtick, a backtick in a legacy command
/// parameter is a literal character (`#EscapeChar =`, `#Delimiter -`, `MsgBox- `-`).
#[test]
fn the_backtick_after_escape_char_change_of_the_v1_is_a_literal() {
    let script = "#EscapeChar =\n#Delimiter -\nMsgBox- `-\n";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "#EscapeChar = with backtick must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// Measured on the binary of v1.1.37.02: `catch{}`, `catch {}`, `finally {}`,
/// and `else {}` with nothing after the closing brace are accepted as empty
/// blocks in the v1.
#[test]
fn the_empty_braces_of_catch_finally_and_else_of_the_v1_load() {
    let script = "\
x:=1
try{
\tFileRead, a, f.txt
}catch{}
y:=2

try {
\tFileRead, b, g.txt
} catch {}  ; nothing to do on error
z:=3

try {
\tx := 1
} finally {}

if (1) {
} else {}
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "empty braces of catch/finally/else must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// Measured on the binary of v1.1.37.02: a file loop pattern such as
/// `Loop, C:\*.*` is read as one verbatim parameter rather than stopping at
/// the colon after the drive letter.
#[test]
fn the_file_loop_pattern_with_a_drive_colon_of_the_v1_loads() {
    let script = "\
FileList := \"\"
Loop, C:\\*.*
    FileList .= A_LoopFileName \"`n\"
Sort, FileList, R
Loop, parse, FileList, `n
{
    if (A_LoopField = \"\")
        continue
}
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "Loop, C:\\*.* must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// Measured on the binary of v1.1.37.02: a v1 class property may be written
/// with empty brackets (`MyMethod1[] { Get { ... } }`), whereas v2 refuses it.
#[test]
fn the_property_with_empty_brackets_of_a_v1_class_loads_and_runs() {
    let report = run(
        "class MyClass {\n\
           MyMethod1[] {\n\
             Get {\n\
               return \"Method 1\"\n\
             }\n\
           }\n\
         }\n\
         out := (new MyClass).MyMethod1\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("Method 1".into()))
    );
}

/// Measured on the binary of v1.1.37.02: `fn.("Legacy Call")` invokes a
/// function object directly (legacy v1 call syntax), while v2 refuses `.("a")`.
#[test]
fn the_dot_call_of_a_function_object_of_the_v1_calls_it() {
    let report = run(
        "mFunc(msg) {\n\
           return \"got:\" msg\n\
         }\n\
         fn := Func(\"mFunc\")\n\
         a := fn.Call(\"Call\")\n\
         b := fn.(\"Legacy Call\")\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("a"),
        Some(&Value::Text("got:Call".into()))
    );
    assert_eq!(
        report.variables.get("b"),
        Some(&Value::Text("got:Legacy Call".into()))
    );
}

/// Measured on the binary of v1.1.37.02 (and upstream source/script.cpp):
/// `(::Run Notepad`, `[::`, and `{::` are hotkeys, not continuation sections.
#[test]
fn the_paren_and_bracket_hotkeys_of_the_v1_load() {
    let script = "\
[::   ; now allowed
Run Notepad
return

(::Run Notepad ; now allowed

^!s::
Send Sincerely,{enter}John Smith
return

NumpadEnd::
Numpad1::
MsgBox, This hotkey is launched regardless of whether NumLock is on.
return

{::   ; now allowed
msgbox added hotkey support for more keys
";
    assert!(
        ahk::parse_with(script, ahk::dialect::v1()).is_ok(),
        "Hotkeys_ex6 must load: {:?}",
        ahk::parse_with(script, ahk::dialect::v1()).err()
    );
}

/// The line of the v1 that is a name that the script builds holds no
/// action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `%A%` alone is
/// refused at the load with "This line does not contain a recognized action."
/// and the text that is named is the line of the script: the `%A%`.
///
/// The v2 has no expression that is a statement of its own, and a name that
/// the script builds is a name and not a value: the `%A%` alone is a
/// statement of its own there, and it may be written to.
#[test]
fn the_line_of_the_v1_that_is_a_name_that_the_script_builds_holds_no_action() {
    assert_eq!(
        the_refusal_of_the_load("A := \"x\"\n%A%"),
        "This line does not contain a recognized action.\n     Specifically: %A%"
    );
    // The text that is named is the line of the script, and the spaces of it
    // are not a part of it.
    assert_eq!(
        the_refusal_of_the_load("A := \"x\"\n  %A%  "),
        "This line does not contain a recognized action.\n     Specifically: %A%"
    );
    // The v2 reads the name and throws the value away.
    assert!(ahk::parse("A := \"x\"\n%A%").is_ok());
}

/// The line of the v1 that begins with a comma continues the assignment of
/// the line before it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the line that begins
/// with a comma continues the statement of the line before it, and the text
/// of the two is one: the `SystemCursors = 32512IDC_ARROW,` and the
/// `,32516IDC_UPARROW,` that comes on the next line are one assignment, and
/// the value of it is the text of the two.
#[test]
fn the_line_of_the_v1_that_begins_with_a_comma_continues_the_assignment() {
    let report = run(
        "SystemCursors = 32512IDC_ARROW,32513IDC_IBEAM\n\
         \x20  ,32516IDC_UPARROW,32640IDC_SIZE\n\
         FileAppend, %SystemCursors%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["32512IDC_ARROW,32513IDC_IBEAM,32516IDC_UPARROW,32640IDC_SIZE".to_string()]
    );
}

/// The section of the v1 is the text of the line, and the hash of it is a
/// character of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `x =` and a section
/// whose lines begin with a hash is a script that loads, and the value of it
/// is the text of the section -- the hash is not the hash of a directive.
#[test]
fn the_section_of_the_v1_is_a_text_even_when_its_lines_begin_with_a_hash() {
    let report = run(
        "x =\n\
         (\n\
         ####\n\
         ##..##..##..##..#..#\n\
         )\n\
         FileAppend, %x%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["####\n##..##..##..##..#..#".to_string()]
    );
}

/// The call of the v1 that carries a continuation section is named with the
/// text of the section.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the call that carries a
/// continuation section is named with the text of the section -- the
/// `MyFunction("` and the text that the section holds -- and the text of the
/// section is the text of the lines of it.
#[test]
fn the_call_of_the_v1_that_carries_a_section_is_named_with_the_text_of_it() {
    assert_eq!(
        the_refusal_of_the_load("MsgBox % MyFunction(\"\n(\necho hello\n)\")"),
        "Call to nonexistent function.\n     Specifically: MyFunction(\"echo hello\")"
    );
    // The section of many lines is named with all of them.
    assert_eq!(
        the_refusal_of_the_load(
            "MsgBox % MyFunction(\"\n(\necho one,\necho two\n)\")"
        ),
        "Call to nonexistent function.\n     Specifically: MyFunction(\"echo one,\necho two\")"
    );
}

/// Measured on the binary of v1.1.37.02: legacy `=` assignments accept
/// dynamic variable targets such as `v%a%=abc`, `%a%%b%=Hi`, and `%a%%c%=`.
#[test]
fn the_legacy_assignment_to_a_dynamic_name_of_the_v1_writes_the_variable() {
    let report = run(
        "var1=\n\
         var2=something\n\
         vvar=\n\
         a := \"var\"\n\
         b := \"1\"\n\
         c := \"2\"\n\
         %a%%b%=Hi\n\
         %a%%c%=\n\
         v%a%=abc\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("var1"), Some(&Value::Text("Hi".into())));
    assert_eq!(report.variables.get("var2"), Some(&Value::Text("".into())));
    assert_eq!(
        report.variables.get("vvar"),
        Some(&Value::Text("abc".into()))
    );
}

/// Measured on the binary of v1.1.37.02: `if var is %mytype%` resolves the
/// type name at runtime when it carries a variable reference, while an unknown
/// literal type (`if var is bogus`) is still refused at load time.
#[test]
fn the_legacy_if_is_of_the_v1_accepts_a_dynamic_type_name() {
    let report = run(
        "var = 3.1415\n\
         mytype = float\n\
         hit := 0\n\
         if var is %mytype%\n\
             hit := 1\n\
         miss := 0\n\
         if var is not %mytype%\n\
             miss := 1\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("hit"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("miss"), Some(&Value::Text("0".into())));
    assert_eq!(
        the_refusal_of_the_load("var = 3.1415\nif var is bogus\n  x := 1\n"),
        "Parameter #2 invalid.\n     Specifically: bogus"
    );
}

/// Measured on the binary of v1.1.37.02 (`v1.1.37.02:source/script.h`
/// `PROCESS_PRIORITY_LETTERS = "LBNAHR"`): `Process, Priority` accepts the
/// single-letter abbreviations (`L`, `B`, `N`, `A`, `H`, `R`) as well as the
/// full level names including `Realtime`.
#[test]
fn the_process_priority_of_the_v1_accepts_single_letter_and_realtime_levels() {
    for ok in [
        "Process, Priority, , L",
        "Process, Priority, , B",
        "Process, Priority, , N",
        "Process, Priority, , A",
        "Process, Priority, , H",
        "Process, Priority, , R",
        "Process, Priority, , Realtime",
    ] {
        assert!(
            ahk::parse_with(ok, dialect::v1()).is_ok(),
            "must load: {ok}"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("Process, Priority, , Idle"),
        "Parameter #3 invalid.\n     Specifically: Idle"
    );
}

/// Measured on the binary of v1.1.37.02 (`v1.1.37.02:source/globaldata.cpp`):
/// `SendRaw` is a command of the v1 requiring at least 1 parameter, sending
/// raw text without interpreting key syntax.
#[test]
fn the_send_raw_command_of_the_v1_loads_and_requires_a_parameter() {
    for ok in [
        "SendRaw, =",
        "sendraw, `;",
        "sendraw, 123",
        "sendraw, % \"456\"",
        "SendRaw, a, b",
    ] {
        assert!(
            ahk::parse_with(ok, dialect::v1()).is_ok(),
            "must load: {ok}"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("SendRaw"),
        "\"SendRaw\" requires at least 1 parameter.\n     Specifically: SendRaw"
    );
}

/// Measured on the binary of v1.1.37.02 (`v1.1.37.02:source/script.cpp`
/// lines 7631-7663): a non-hotkey label without an intervening executable
/// statement may not point to a function definition, even across stacked
/// hotkeys, stacked hotstrings, directives, or classes.
#[test]
fn a_label_of_the_v1_must_not_point_to_a_function() {
    for (bad, expected_label) in [
        ("A:\nF() {\n}\n", "A"),
        ("A:\nB:\nC:\n^q::\nHKfunc1() {\n}\n", "C"),
        ("^q::\nA:\nF() {\n}\n", "A"),
        ("A:\n::btw::\nF() {\n}\n", "A"),
        ("A:\nclass C {\n}\nF() {\n}\n", "A"),
        ("A:\n#IfWinActive\nF() {\n}\n", "A"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(bad),
            format!("A label must not point to a function.\n     Specifically: {expected_label}"),
            "script: {bad}"
        );
    }
    for ok in [
        "^q::\nF() {\n}\n",
        "::btw::\nF() {\n}\n",
        "A:\nx := 1\nF() {\n}\n",
        "A:\n^q::MsgBox 1\nF() {\n}\n",
        "A:\n::btw::by the way\nF() {\n}\n",
        "A:\nclass C {\n}\n",
    ] {
        assert!(
            ahk::parse_with(ok, dialect::v1()).is_ok(),
            "must load: {ok}"
        );
    }
}

/// Measured on the binary of v1.1.37.02 (`v1.1.37.02:source/script.cpp`
/// `ACT_HOTKEY`): `Hotkey, IfWinActive, WinTitle` (and `If`, `IfWinExist`,
/// `IfWinNotActive`, `IfWinNotExist`, or a dynamic first parameter) takes a
/// window title or expression as parameter #2 rather than a target label.
#[test]
fn the_hotkey_context_subcommands_of_the_v1_do_not_require_a_target_label() {
    for ok in [
        "Hotkey, IfWinActive, PingPong",
        "Hotkey, IfWinExist, Notepad",
        "Hotkey, IfWinNotActive, Calculator",
        "Hotkey, IfWinNotExist, Paint",
        "Hotkey, If",
        "Hotkey, %sub%, NotALabel",
    ] {
        assert!(
            ahk::parse_with(ok, dialect::v1()).is_ok(),
            "must load: {ok}"
        );
    }
    assert_eq!(
        the_refusal_of_the_load("Hotkey, ^a, MissingLabel"),
        "Target label does not exist."
    );
}

#[test]
fn v1_win_exist_win_get_title_and_win_get_text_share_the_same_listing_and_ids() {
    let report = run_with_windows(
        "\
id := WinExist(\"the probe window\")
WinGetTitle, t_last
WinGetText, x_last
WinGetTitle, t_id, ahk_id %id%
WinGetText, x_id, ahk_id %id%
WinGetTitle, t_title, the probe window
WinGetText, x_title, the probe window
",
        vec![a_window_of_the_machine(
            77,
            "the probe window",
            "hello control\nOK",
        )],
    );
    assert!(report.ok, "{:?}", report.error);
    let get = |name: &str| report.variables.get(name).map(|v| v.to_text());
    assert_eq!(get("id").as_deref(), Some("0x4d"));
    assert_eq!(get("t_last").as_deref(), Some("the probe window"));
    assert_eq!(get("x_last").as_deref(), Some("hello control\nOK"));
    assert_eq!(get("t_id").as_deref(), Some("the probe window"));
    assert_eq!(get("x_id").as_deref(), Some("hello control\nOK"));
    assert_eq!(get("t_title").as_deref(), Some("the probe window"));
    assert_eq!(get("x_title").as_deref(), Some("hello control\nOK"));
}

/// The section is appended to the line above it without a space.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the merge of the section): the `zzz` and a section whose
/// lines are `o`, `x % A`, `_UserN` and `ame` with `LTrim Join` are the line
/// `zzzox % A_UserName`, and the binary refuses it naming that line.
#[test]
fn the_section_is_appended_to_the_line_without_a_space() {
    let refusal = the_refusal_of_the_load("zzz\n( LTrim Join\no\nx % A\n_UserN\name\n)\n");
    assert_eq!(
        refusal,
        "This line does not contain a recognized action.\n     Specifically: zzzox % A_UserName"
    );
}

/// The commas of the lines of a section are literals.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend` and a section whose
/// line is `a, b` write `a, b` -- the comma does not separate the parameters.
#[test]
fn the_commas_of_a_section_are_literals() {
    let report = run("FileAppend,\n( LTrim Join\na, b\n)\n, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a, b".to_string()]);
    // The option `,` keeps the delimiters: the line is `zzza, b`.
    let refusal = the_refusal_of_the_load("zzz\n( ,\na, b\n)\n");
    assert_eq!(
        refusal,
        "This line does not contain a recognized action.\n     Specifically: zzza, b"
    );
    // Without the option the comma is escaped, and the line is `zzza`, b`.
    let refusal = the_refusal_of_the_load("zzz\n( LTrim Join\na, b\n)\n");
    assert_eq!(
        refusal,
        "This line does not contain a recognized action.\n     Specifically: zzza`, b"
    );
}

/// The option `%` escapes the percent signs of the lines of a section.
///
/// Measured on the binary of v1.1.37.02: the `MsgBox` and a section whose line
/// is `a%b%` with the option `%` shows `a%b%`.
#[test]
fn the_option_of_the_percent_sign_of_a_section_escapes_them() {
    let refusal = the_refusal_of_the_load("zzz\n( %\na%b%\n)\n");
    assert_eq!(
        refusal,
        "This line does not contain a recognized action.\n     Specifically: zzza`%b`%"
    );
}

/// The v1 does not take the indentation of the first line of a section away.
///
/// Measured on the binary of v1.1.37.02: the `zzz` and a section whose lines
/// are indented and that carries no option are the line `zzz    one` and the
/// line `    two`.
#[test]
fn the_section_keeps_the_indentation_of_its_lines() {
    let refusal = the_refusal_of_the_load("zzz\n(\n    one\n    two\n)\n");
    assert_eq!(
        refusal,
        "This line does not contain a recognized action.\n     Specifically: zzz    one\n    two"
    );
}

/// A section may close the text that it is in.
///
/// Measured on the binary of v1.1.37.02: the `x := "a` and a section whose
/// line is `b"` make the text `ab`.
#[test]
fn a_section_may_close_the_text_that_it_is_in() {
    let report = run("x := \"a\n( LTrim Join\nb\"\n)\nFileAppend, %x%, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ab".to_string()]);
}

/// The line that begins with an operator continues the line of the command,
/// and a space is written before it.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, `CONTINUATION_LINE_SYMBOLS` and the switch of the first
/// character of the line): the starters are `< > = / | ^ , : . + - * & ! ? ~`
/// and the words `and` and `or`, and the `,` is the only one that takes no
/// space before it.
#[test]
fn a_line_that_begins_with_an_operator_continues_the_command() {
    for starter in [
        ".", "!", "?", "+", "-", "*", "/", "//", "&", "&&", "|", "||", "^", "=", "==", "!=", "<",
        ">", "<=", ">=", "<<", ">>", ":", "~",
    ] {
        let report = run(&format!("FileAppend, A\n{starter} B\n, *\n"));
        assert!(report.ok, "{starter}: {:?}", report.error);
        assert_eq!(
            report.output,
            vec![format!("A {starter} B")],
            "the starter {starter}"
        );
    }
}

/// The line that begins with a comma continues the line of the command
/// without a space, and its comma separates the parameters.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, A` and `, B` and
/// `, C` are three parameters, and the third one is refused.
#[test]
fn a_line_that_begins_with_a_comma_continues_the_command() {
    let refusal = the_refusal_of_the_load("FileAppend, A\n, B\n, C\n");
    assert_eq!(refusal, "Parameter #3 invalid.\n     Specifically: C");
}

/// The blank lines and the lines that carry only a comment between the two
/// are not a part of the line that continues.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, A`, a blank line, a
/// comment and the `. B` write `A . B`.
#[test]
fn the_blank_lines_and_the_comments_between_two_lines_are_skipped() {
    let report = run("FileAppend, A\n\n; a comment\n. B\n, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["A . B".to_string()]);
}

/// The lines that do not continue are statements of their own.
///
/// Measured on the binary of v1.1.37.02: the `\` and the `@` and the `#` and
/// the `[` and the `{` and the `)` are not starters, and the line that begins
/// with one of them is refused as a line that holds no action.
#[test]
fn the_lines_that_do_not_continue_are_statements_of_their_own() {
    for starter in ["\\", "@", "#", "[", "{"] {
        let refusal = the_refusal_of_the_load(&format!("FileAppend, A\n{starter} B\n"));
        assert!(
            refusal.starts_with("This line does not contain a recognized action."),
            "the starter {starter}: {refusal}"
        );
    }
}

/// The value of a list in parentheses is the first of its items.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script_expression.cpp`, the `SYM_COMMA` of the evaluation of the postfix
/// array): the comma discards the operand that was popped and keeps the
/// leftmost one.
#[test]
fn the_value_of_a_list_is_the_first_item() {
    for (script, answer) in [
        ("x := (1, 2)\nFileAppend, %x%, *\n", "1"),
        ("x := (1, 2, 3)\nFileAppend, %x%, *\n", "1"),
        ("x := (1, 2) + 10\nFileAppend, %x%, *\n", "11"),
        ("x := 1, 2\nFileAppend, %x%, *\n", "1"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![answer.to_string()], "{script}");
    }
}

/// An item that comes after the first of a list may be an assignment.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the conversion of the infix array): after a comma that
/// separates statements, a `VAR =` becomes a `VAR :=`; the first item is never
/// converted.
#[test]
fn an_item_after_the_first_of_a_list_is_an_assignment() {
    let report = run("x := (a = 1, b = 2, c = b + 1)\nFileAppend, % a \"|\" b \"|\" c \"|\" x, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["|2|3|0".to_string()]);
    // The first item of a list is a comparison.
    let report = run("x := (b = 2)\nFileAppend, % b \"|\" x, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["|0".to_string()]);
    // The scan cascades to the right: `c = d = 2` writes both.
    let report = run("x := (b = 1, c = d = 2)\nFileAppend, % c \"|\" d \"|\" x, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2|2|0".to_string()]);
}

/// A property and a built-in variable are not assigned by an item of a list.
///
/// Measured on the binary of v1.1.37.02: the `o.p = 2` of a list leaves `o.p`
/// at 1, and the `A_ScriptDir = 2` of a list is a comparison that is not
/// refused.
#[test]
fn a_property_and_a_built_in_variable_are_not_assigned() {
    let report = run("o := {p: 1}\nx := (b = 1, o.p = 2)\nFileAppend, % o.p \"|\" x, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|0".to_string()]);
    // The built-in variable is read by the comparison, and the fake of these
    // tests has no directory to answer: the parse is the one that is pinned
    // here, in the test of the parser.
    let statements = ahk::parse_with("x := (b = 1, A_ScriptDir = 2)", dialect::v1())
        .expect("the script of the v1 parses");
    let ahk::ast::Node::Assign { value, .. } = &statements[0] else {
        panic!("an assignment");
    };
    let ahk::ast::Node::Group { items, .. } = &**value else {
        panic!("a group");
    };
    assert!(
        matches!(items[1], ahk::ast::Node::Binary { .. }),
        "the second item is a comparison: {:?}",
        items[1]
    );
}

/// The comma that an escape carries is a comma in an expression, and a
/// literal in the text of a parameter of a command.
///
/// Measured on the binary of v1.1.37.02: the `(1`, 2)` is 1, the `f(1`, 2)`
/// passes two arguments and the `{a: 1`, b: 2}` is an object of two
/// properties; the `FileAppend, a`,b, *` writes `a,b`.
#[test]
fn the_comma_that_an_escape_carries_is_a_comma_in_an_expression() {
    let report = run("x := (1`, 2)\nFileAppend, % \"[\" x \"]\", *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1]".to_string()]);
    let report = run("o := {a: 1`, b: 2}\nFileAppend, % \"[\" o.a \"][\" o.b \"]\", *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1][2]".to_string()]);
    let report = run("f(1`, 2)\nf(a, b) {\n    FileAppend, % \"[\" a \"][\" b \"]\", *\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[1][2]".to_string()]);
    let report = run("FileAppend, a`, b, *\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a, b".to_string()]);
}

/// A pure JSON text in a section is an object: the commas that the v1 escapes
/// in the lines of the section are the commas of the object.
///
/// Measured on the binary of v1.1.37.02: the item of the list of
/// `autohotkey-oofs` answers `value` for the key and `item2` for the second
/// item of the list.
#[test]
fn a_json_text_in_a_section_is_an_object() {
    let report = run(concat!(
        "obj :=\n",
        "( LTrim Join\n",
        "{\n",
        "    \"key\": \"value\",\n",
        "    \"list\": [\n",
        "        \"item1\",\n",
        "        \"item2\"\n",
        "    ]\n",
        "}\n",
        ")\n",
        "FileAppend, % obj.key \"|\" obj.list[2], *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["value|item2".to_string()]);
}

/// The `MsgBox` of the v1 takes the modes of its parameters.
///
/// Measured on the binary of v1.1.37.02 and read in the source of the v1
/// (`script.cpp`, the handling of the `MsgBox`): with one delimiter or less,
/// or with a first parameter that is not a pure number, every comma of the
/// first parameter is literal; with three parameters the parameters are the
/// options, the title and the text; with four whose fourth is neither blank
/// nor a number nor a variable reference, the parameters from the fourth on
/// are a part of the third.
#[test]
fn the_msgbox_of_the_v1_takes_the_modes_of_its_parameters() {
    for (script, text) in [
        ("MsgBox, A\n", "A"),
        ("MsgBox, A, B\n", "A, B"),
        ("MsgBox, A, B, C\n", "A, B, C"),
        ("MsgBox, 1, A, B\n", "B"),
        ("MsgBox, 1, A, B, C\n", "B, C"),
        ("MsgBox, 1, A, B, C, D\n", "B, C, D"),
        ("MsgBox, 1, A, B, 2\n", "B"),
        ("MsgBox, 1, A, B, 2.5\n", "B"),
        ("MsgBox, 1, A, B, %x%\n", "B"),
        ("MsgBox, 1, A, % \"B, C\", 2\n", "B, C"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![text.to_string()], "{script}");
    }
}

/// The text of a parameter of a command of the v1 is read with the escape
/// character of its line.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \`, the
/// `FileAppend, a\b, *` writes `a` and a backspace, the `` FileAppend, a`b, * ``
/// writes the backtick, the `FileAppend, a\\b, *` writes `a\b` and the
/// `FileAppend, a\%b, *` writes `a%b`.
#[test]
fn the_text_of_a_parameter_is_read_with_the_escape_char_of_the_line() {
    for (script, text) in [
        ("#EscapeChar \\\nFileAppend, a\\b, *", "a\u{8}"),
        ("#EscapeChar \\\nFileAppend, a`b, *", "a`b"),
        ("#EscapeChar \\\nFileAppend, a\\\\b, *", "a\\b"),
        ("#EscapeChar \\\nFileAppend, a\\%b, *", "a%b"),
        ("#EscapeChar \\\nFileAppend, 1\\2, *", "12"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![text.to_string()], "{script}");
    }
}

/// The comma that the escape of the line carries does not separate the
/// parameters of a command of the v1.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the
/// `FileAppend, a\, b, *` writes "a, b", and the comma is a part of the text.
#[test]
fn the_comma_that_the_escape_of_the_line_carries_does_not_separate() {
    let report = run("#EscapeChar \\\nFileAppend, a\\, b, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a, b".to_string()]);
}

/// The lines of a section are read with the escape character of the line that
/// the section joins.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \`, the body
/// `a\b` of a section without an option writes `a` and a backspace, the body
/// `` a`b `` writes the backtick, the body `a\b` of a section that carries the
/// option `` ` `` writes `a\b` -- the option doubles the escape of the line --
/// and the option `\` is not the option that doubles it.
#[test]
fn the_lines_of_a_section_are_read_with_the_escape_char_of_the_line() {
    for (script, text) in [
        ("#EscapeChar \\\nFileAppend,\n(\na\\b\n)\n, *", "a\u{8}"),
        ("#EscapeChar \\\nFileAppend,\n(\na`b\n)\n, *", "a`b"),
        ("#EscapeChar \\\nFileAppend,\n( `\na\\b\n)\n, *", "a\\b"),
        ("#EscapeChar \\\nFileAppend,\n( \\\na\\b\n)\n, *", "a\u{8}"),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![text.to_string()], "{script}");
    }
}

/// Every line of the body of a section is read with the escape character of
/// the line.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the body of
/// three lines `a\b`, `c\d` and `e\f` writes `a` and a backspace, a linefeed,
/// `cd`, a linefeed, `e` and a formfeed: the escape that carries a character
/// that is not an escape of the v1 is the character itself.
#[test]
fn every_line_of_the_body_of_a_section_is_read_with_the_escape_char() {
    let report = run("#EscapeChar \\\nFileAppend,\n(\na\\b\nc\\d\ne\\f\n)\n, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\u{8}\ncd\ne\u{c}".to_string()]);
}

/// The string of the option `Join` is read with the escape character of the
/// line, and the option that doubles the escape does not protect it.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the
/// `( Join\t` joins with a tab, and so does the `( ` Join\t`.
#[test]
fn the_string_of_the_option_join_is_read_with_the_escape_char_of_the_line() {
    for script in [
        "#EscapeChar \\\nFileAppend,\n( Join\\t\na\nb\n)\n, *",
        "#EscapeChar \\\nFileAppend,\n( ` Join\\t\na\nb\n)\n, *",
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec!["a\tb".to_string()], "{script}");
    }
}

/// The value of a legacy assignment is read with the escape character of its
/// line.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the `x = a\b`
/// leaves `x` at `a` and a backspace.
#[test]
fn the_value_of_a_legacy_assignment_is_read_with_the_escape_char_of_the_line() {
    let report = run("#EscapeChar \\\nx = a\\b\nFileAppend, %x%, *");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\u{8}".to_string()]);
}

/// The delimiter of the `Loop, Parse` is read with the escape character of
/// its line.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the
/// `Loop, Parse, x, \t` separates the text `a\tb` at the tab, and the loop
/// runs twice.
#[test]
fn the_delimiter_of_the_loop_parse_is_read_with_the_escape_char_of_the_line() {
    let report = run(
        "#EscapeChar \\\nx = a\\tb\nLoop, Parse, x, \\t\n{\nFileAppend, [item], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["[item]".to_string(), "[item]".to_string()]
    );
}

/// The refusal of a parameter of a command names the text of the parameter
/// with its escapes read.
///
/// Measured on the binary of v1.1.37.02: the `FileAppend, a, *, x`y` names
/// "xy", and with a `#EscapeChar \` the `FileAppend, a, *, x\y` names "xy"
/// too, `x\\y` names "x\y", `` x`y `` names the backtick and `x\%y` names
/// "x%y".
#[test]
fn the_refusal_of_a_parameter_names_the_text_with_its_escapes_read() {
    for (script, text) in [
        ("#EscapeChar \\\nFileAppend, a, *, x\\y", "xy"),
        ("FileAppend, a, *, x`y", "xy"),
        ("#EscapeChar \\\nFileAppend, a, *, x\\\\y", "x\\y"),
        ("#EscapeChar \\\nFileAppend, a, *, x`y", "x`y"),
        ("#EscapeChar \\\nFileAppend, a, *, x\\%y", "x%y"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Parameter #3 invalid.\n     Specifically: {text}"),
            "{script}"
        );
    }
}

/// The percent sign that the escape of the line carries is a literal one.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \` the
/// `FileAppend, a\%b%c, *` is refused with the text "a%b%c" -- the percent
/// sign that the escape carries does not open the name of a variable, and the
/// one that comes after it opens a name that is not closed -- and the
/// `StringLen, out, a\%b` is refused with the name "a%b".
#[test]
fn the_percent_sign_that_the_escape_of_the_line_carries_is_a_literal() {
    assert_eq!(
        the_refusal_of_the_load("#EscapeChar \\\nFileAppend, a\\%b%c, *"),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b%c"
    );
    assert_eq!(
        the_refusal_of_the_load("#EscapeChar \\\nStringLen, out, a\\%b"),
        "The following variable name contains an illegal character:\n\"a%b\""
    );
}

/// The `throw` of the v1 without a value is a new exception.
///
/// Measured on the binary of v1.1.37.02: the `What` is "Throw", the `Message`
/// is "An exception was thrown.", the `Extra` is empty, the `Line` is the line
/// of the `throw` and the `File` is the file of the script -- in the
/// auto-execute section, in a function that catches it, in a function whose
/// caller catches it, and in a function whose caller's function catches it. The
/// v2 throws again what a catch took, and the tree did that in the v1.
#[test]
fn the_throw_of_the_v1_without_a_value_is_a_new_exception() {
    for (script, answer) in [
        (
            "try\n{\nthrow\n}\ncatch e\n{\nFileAppend, % e.What \"|\" e.Message \"|\" e.Extra \"|\" e.Line, *\n}",
            "Throw|An exception was thrown.||3",
        ),
        (
            "f()\n{\ntry\n{\nthrow\n}\ncatch e\n{\nFileAppend, % e.What \"|\" e.Message \"|\" e.Extra \"|\" e.Line, *\n}\nreturn\n}\nf()",
            "Throw|An exception was thrown.||5",
        ),
        (
            "f()\n{\nthrow\n}\ntry\n{\nf()\n}\ncatch e\n{\nFileAppend, % e.What \"|\" e.Message \"|\" e.Extra \"|\" e.Line, *\n}",
            "Throw|An exception was thrown.||3",
        ),
        (
            "f()\n{\nthrow\n}\ng()\n{\ntry\n{\nf()\n}\ncatch e\n{\nFileAppend, % e.What \"|\" e.Message \"|\" e.Extra \"|\" e.Line, *\n}\nreturn\n}\ng()",
            "Throw|An exception was thrown.||3",
        ),
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec![answer.to_string()], "{script}");
    }
}

/// The v1 does not put the name of the function in the `What` of a value that
/// is thrown.
///
/// Measured on the binary of v1.1.37.02: the `What` of an error of the v1 is
/// the name of the command or of the function that failed -- the `FileAppend`,
/// the `RegExMatch`, the `DllCall`, the `FileOpen`, the `SoundPlay`, the
/// `FileRead`, the `Drive`, the `Throw` -- and a value that carries none keeps
/// none. The v2 names the thing that threw.
#[test]
fn the_v1_does_not_name_the_function_in_the_what_of_a_throw() {
    let report = run(
        "f()\n{\ntry\n{\nthrow \"boom\"\n}\ncatch e\n{\ntry\n{\nthrow e\n}\ncatch e2\n{\nFileAppend, % e2.What \"|\" e2.Message, *\n}\n}\nreturn\n}\nf()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["|".to_string()]);
}

/// The texts of the legacy `if` are read with the escape character of their
/// line.
///
/// Measured on the binary of v1.1.37.02: with a `#EscapeChar \`, the
/// `if x = a\%b` compares the value with "a%b", the `if x contains a\%b` asks
/// whether it holds "a%b", the `if x in a\%b` asks whether it is "a%b" and the
/// `if x between 1\2 and 20` asks whether it is between "12" and "20". The
/// list of the `in` and of the `contains` is cut at every comma, whatever the
/// escape carries: the `if x in a\,b` is the two items "a\" and "b".
#[test]
fn the_texts_of_the_legacy_if_are_read_with_the_escape_char_of_the_line() {
    for script in [
        "#EscapeChar \\\nx := \"a%b\"\nif x = a\\%b\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
        "#EscapeChar \\\nx := \"a%b\"\nif x contains a\\%b\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
        "#EscapeChar \\\nx := \"a%b\"\nif x in a\\%b\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
        "#EscapeChar \\\nx := 12\nif x between 1\\2 and 20\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
    ] {
        let report = run(script);
        assert!(report.ok, "{script}: {:?}", report.error);
        assert_eq!(report.output, vec!["[yes]".to_string()], "{script}");
    }
    let report = run(
        "#EscapeChar \\\nx := \"b\"\nif x in a\\,b\n{\nFileAppend, [yes], *\n}\nelse\n{\nFileAppend, [no], *\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[yes]".to_string()]);
}

/// The refusal of a section that is not closed names the text that the merge
/// makes.
///
/// Measured on the binary of v1.1.37.02: the v1 names the line above without
/// its comment and the lines of the section the way it reads them -- the
/// commas are escaped with the escape character of the line, the trailing
/// whitespace goes away unless the option `RTrim0` keeps it, the leading one
/// goes away with `LTrim`, the comments go away with `Comments` and the lines
/// are joined with the string of the option `Join`.
#[test]
fn the_refusal_of_a_section_that_is_not_closed_names_the_text_of_the_merge() {
    for (script, text) in [
        ("FileAppend,\n(\na, b", "FileAppend,a`, b"),
        ("FileAppend,\n( ,\na, b", "FileAppend,a, b"),
        ("FileAppend,\n( %\na%b", "FileAppend,a`%b"),
        ("#EscapeChar \\\nFileAppend,\n(\na, b", "FileAppend,a\\, b"),
        ("FileAppend,\n( LTrim Join\na, b\nc", "FileAppend,a`, bc"),
        ("FileAppend,\n(\na\nb, c", "FileAppend,a\nb`, c"),
        ("FileAppend,\n(\na`, b", "FileAppend,a``, b"),
        ("FileAppend,\n(\na  ", "FileAppend,a"),
        ("FileAppend,\n( LTrim\n   a\n   b", "FileAppend,a\nb"),
        ("FileAppend,\n( Comments\na ; c\nb", "FileAppend,a\nb"),
        ("FileAppend, a, b\n(\nhi", "FileAppend, a, bhi"),
        ("FileAppend, a ; c\n(\nhi", "FileAppend, ahi"),
        ("x := \"text\n(\na, b", "x := \"texta`, b"),
        ("#NoEnv\n(\na, b", "#NoEnva`, b"),
    ] {
        assert_eq!(
            the_refusal_of_the_load(script),
            format!("Missing \")\"\n     Specifically: {text}"),
            "{script}"
        );
    }
}

#[test]
fn the_file_read_of_the_v1_honors_inline_star_t_option() {
    let path = std::env::temp_dir().join("ahk-v1-file-read-star-t.txt");
    std::fs::write(&path, b"one\r\ntwo\r\n").unwrap();
    let script = format!("FileRead, out, % \" *t {}\"\n", path.to_string_lossy());
    let report = run(&script);
    assert!(report.ok);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("one\ntwo\n".into()))
    );
}

#[test]
fn v1_stacked_and_fallthrough_labels_execute_to_return() {
    let report = run(
        "a := 0\n\
         Gosub LabelA\n\
         xA := x\n\
         x := 0\n\
         Gosub LabelB\n\
         Gosub Label1\n\
         FileAppend, %xA%|%x%|%a%, *\n\
         ExitApp\n\
         LabelA:\n\
         LabelB:\n\
             x := 42\n\
             Return\n\
         Label1:\n\
             a += 1\n\
         Label2:\n\
             a += 10\n\
             Return\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42|42|11".to_string()]);
}

#[test]
fn v1_dynamic_nonexistent_call_and_numget_null_return_blank() {
    let report = run(
        "fn1 := \"\"\n\
         r1 := %fn1%(1)\n\
         fn2 := \"NoSuchFuncXYZ\"\n\
         r2 := %fn2%(1)\n\
         r3 := NumGet(0, 0, \"UInt\")\n\
         r4 := NumGet(\"\", 0, \"UInt\")\n\
         FileAppend, [%r1%]|[%r2%]|[%r3%]|[%r4%], *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]|[]|[]|[]".to_string()]);
}

#[test]
fn v1_gui_add_multibyte_utf8_options_do_not_panic() {
    let (report, calls) = run_and_the_calls(
        "Gui, Add, Text, abcédef abcdéf abcdeéf abcdefé vÁbçdéf gÁbçdéf +abcdeéf -abcdefé, Hello",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(calls, vec!["gui_open ", "gui_add text Hello"]);
}

#[test]
fn v1_loop_files_forced_expression_and_missing_dir() {
    let report = run(
        "dir := \"C:\\\\work\"\n\
         seen := \"\"\n\
         Loop, Files, % dir \"\\\\*.txt\", F\n\
             seen .= A_LoopFileName \"|\"\n\
         missing := \"C:\\\\no_such_folder_xyz\"\n\
         bad := 0\n\
         Loop, Files, % missing \"\\\\*\", DF\n\
             bad++\n\
         FileAppend, %seen%bad=%bad%, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a.txt|b.txt|bad=0".to_string()]);
}

#[test]
fn v1_static_var_capacity_and_address_persist_across_call_depths() {
    let report = run(
        "f() {\n\
             static buf, init := NumPut(VarSetCapacity(buf, 80, 0), buf, \"uint\")\n\
             return VarSetCapacity(buf) \"|\" &buf \"|\" NumGet(buf, 0, \"uint\")\n\
         }\n\
         g() {\n\
             return f()\n\
         }\n\
         h() {\n\
             static buf, init := NumPut(42, buf, (VarSetCapacity(buf, 128, 0) & 0), \"uint\")\n\
             return VarSetCapacity(buf) \"|\" &buf \"|\" NumGet(buf, 0, \"uint\")\n\
         }\n\
         a := f()\n\
         b := g()\n\
         c := h()\n\
         pa := StrSplit(a, \"|\")\n\
         pb := StrSplit(b, \"|\")\n\
         pc := StrSplit(c, \"|\")\n\
         same_ptr := (pa[2] == pb[2]) ? 1 : 0\n\
         distinct_h := (pa[2] != pc[2]) ? 1 : 0\n\
         FileAppend, % pa[1] \"|\" pa[3] \"|\" pb[1] \"|\" pb[3] \"|\" pc[1] \"|\" pc[3] \"|\" same_ptr \"|\" distinct_h, *\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["80|80|80|80|128|42|1|1".to_string()]);
}

#[test]
fn v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys() {
    let report = run(
        "m := {\"1\": \"str\", 1: \"int\"}\n\
         m_str := m[\"1\"]\n\
         m_int := m[1]\n\
         m_cnt := m.Count()\n\
         m_hk1 := m.HasKey(1)\n\
         m_hks := m.HasKey(\"1\")\n\
         m_loop := \"\"\n\
         for k, v in m\n\
             m_loop .= k \":\" v \";\"\n\
         d_int := m.Delete(1)\n\
         m_after := m.Count() \"|\" m.HasKey(1) \"|\" m.HasKey(\"1\")\n\
         o := {a: 1, b: 2}\n\
         del_o := o.Delete(\"a\")\n\
         o2 := {x: 10, y: 20}\n\
         rem_o := o2.Remove(\"x\")\n\
         cl := o2.Clone()\n\
         cl.y := 99\n\
         o3 := {}\n\
         o3.SetCapacity(10)\n\
         o3.SetCapacity(\"buf\", 32)\n\
         cap_ok := (o3.GetCapacity() == 10) \"|\" (o3.GetCapacity(\"buf\") == 32) \"|\" (o3.GetAddress(\"buf\") != 0)\n\
         arr := [10, 20, 30, 40]\n\
         arr_del := arr.Delete(2, 3)\n\
         arr_state := arr_del \"|\" arr.Count() \"|\" arr.HasKey(1) \"|\" arr.HasKey(2) \"|\" arr.HasKey(3) \"|\" arr.HasKey(4)\n\
         fn := Func(\"MyLen\")\n\
         bf := fn.Bind(\"hello\")\n\
         inst := new V1B(100)\n\
         bm := ObjBindMethod(inst, \"Add\", 23)\n\
         dyn := %fn%(\"abc\") \"|\" %bf%() \"|\" %bm%()\n\
         FileAppend, % m_int \"|\" m_str \"|\" m_cnt \"|\" m_hk1 \"|\" m_hks \"|\" m_loop \"||\" d_int \"|\" m_after \"||\" del_o \"|\" o.Count() \"|\" rem_o \"|\" o2.Count() \"|\" o2.y \"|\" cl.y \"||\" cap_ok \"||\" arr_state \"||\" dyn, *\n\
         MyLen(s) {\n\
             return StrLen(s)\n\
         }\n\
         class V1B {\n\
             __New(v) {\n\
                 this._v := v\n\
             }\n\
             Add(n) {\n\
                 return this._v + n\n\
             }\n\
         }\n",
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.output,
        vec!["int|str|2|1|1|1:int;1:str;||int|1|0|1||1|1|10|1|20|99||1|1|1||2|2|1|0|0|1||3|5|123".to_string()]
    );
}

#[test]
fn v1_arity_and_builtin_variable_parity() {
    let report = run(
        r#"
SetBatchLines, -1
sb := Func("SB_SetParts").MaxParams
ca := Func("ComObjArray").MaxParams
obm := Func("ObjBindMethod").MaxParams
bl := A_BatchLines
ic := "[" . A_IsCompiled . "]"
inum := "[" . A_IconNumber . "]"
itip := "[" . A_IconTip . "]"
tsh := A_TimeSinceThisHotkey
tph := A_TimeSincePriorHotkey
cs := ComSpec
pf := ProgramFiles
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    let vars = report.variables;
    assert_eq!(vars.get("sb"), Some(&Value::Text("255".into())));
    assert_eq!(vars.get("ca"), Some(&Value::Text("9".into())));
    assert_eq!(vars.get("obm"), Some(&Value::Text("10001".into())));
    assert_eq!(vars.get("bl"), Some(&Value::Text("-1".into())));
    assert_eq!(vars.get("ic"), Some(&Value::Text("[]".into())));
    assert_eq!(vars.get("inum"), Some(&Value::Text("[]".into())));
    assert_eq!(vars.get("itip"), Some(&Value::Text("[]".into())));
    assert_eq!(vars.get("tsh"), Some(&Value::Text("-1".into())));
    assert_eq!(vars.get("tph"), Some(&Value::Text("-1".into())));
    assert!(matches!(vars.get("cs"), Some(Value::Text(_))));
    assert!(matches!(vars.get("pf"), Some(Value::Text(_))));
}

#[test]
fn v1_float_string_replace_and_obj_bind_method_callable_property() {
    let report = run(
        r#"
x := Abs(-3.5)
y := Sqrt(4)
StringReplace, abs_s, x, ., _, All
StringReplace, sqrt_s, y, ., _, All
o := {v: 10, m: Func("_TestBindTarget")}
fn := ObjBindMethod(o, "m", 5)
bound_res := fn.Call()
_TestBindTarget(self, x) {
    return self.v + x
}
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("abs_s"), Some(&Value::Text("3_500000".into())));
    assert_eq!(report.variables.get("sqrt_s"), Some(&Value::Text("2_000000".into())));
    assert_eq!(report.variables.get("bound_res"), Some(&Value::Text("15".into())));
}

#[test]
fn v1_wave1_track1_directives_and_script_fixes() {
    // 1. Directives: non-numeric #ClipboardTimeout, #MaxThreads, #MaxThreadsPerHotkey, #MaxThreadsBuffer
    //    and out-of-range #InputLevel / bad #MenuMaskKey vs valid ones.
    let report = run(concat!(
        "#ClipboardTimeout abc\n",
        "#MaxThreads abc\n",
        "#MaxThreadsPerHotkey abc\n",
        "#MaxThreadsBuffer Bogus\n",
        "#InputLevel abc\n",
        "#MenuMaskKey Esc\n",
        "#CommentFlag, //\n",
        "x := 10 // comment with flag\n",
        "FileAppend, %x%|%A_MenuMaskKey%, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10|".to_string()]);

    // Out-of-range #InputLevel & invalid #MenuMaskKey fail at load
    let bad_level = run("#InputLevel 101\nFileAppend, x, *\n");
    assert!(!bad_level.ok);
    let bad_mask = run("#MenuMaskKey BogusKey999\nFileAppend, x, *\n");
    assert!(!bad_mask.ok);

    // 2. #NoEnv off falls back to env in expressions (like %VAR%)
    let r_env = run("x := AHK_TEST_ENV\nFileAppend, [%x%], *");
    assert!(r_env.ok, "{:?}", r_env.error);
    assert_eq!(r_env.output, vec!["[the value of the environment]".to_string()]);

    let r_no = run("#NoEnv\nx := AHK_TEST_ENV\nFileAppend, [%x%], *");
    assert!(r_no.ok, "{:?}", r_no.error);
    assert_eq!(r_no.output, vec!["[]".to_string()]);

    // 3. IsSet rejects literal/property, accepts var & %var%
    let r_bad_isset = run("FileAppend, % IsSet(123), *");
    assert!(!r_bad_isset.ok);
    let r_bad_prop = run("o := {k: 1}\nFileAppend, % IsSet(o.k), *");
    assert!(!r_bad_prop.ok);

    // 4. Critical numeric interval, Pause/Suspend v1 words + Permit, Thread NoTimers
    let report = run(concat!(
        "Critical, 50\n",
        "c50 := A_IsCritical\n",
        "Critical, Off\n",
        "c0 := A_IsCritical\n",
        "Pause, On\n",
        "p1 := A_IsPaused\n",
        "Pause, Off\n",
        "p0 := A_IsPaused\n",
        "Suspend, On\n",
        "s1 := A_IsSuspended\n",
        "Suspend, Permit\n",
        "sp := A_IsSuspended\n",
        "Suspend, Off\n",
        "s0 := A_IsSuspended\n",
        "Thread, NoTimers\n",
        "nt1 := ErrorLevel\n",
        "Thread, NoTimers, false\n",
        "nt2 := ErrorLevel\n",
        "Gosub, MySub\n",
        "FileAppend, % c50 \"|\" c0 \"|\" p1 \"|\" p0 \"|\" s1 \"|\" sp \"|\" s0 \"|\" nt1 \"|\" nt2 \"|\" lbl \"|\" A_ThisLabel, *\n",
        "return\n",
        "MySub:\n",
        "lbl := A_ThisLabel\n",
        "return\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["50|0|1|0|1|1|0|0|0|MySub|".to_string()]);
}

#[test]
fn v1_wave1_track2_files_ini_reg_com_fixes() {
    // 1. FileOpen invalid mode throws inside try, returns 0 outside;
    //    FileAppend skips LF->CRLF translation when string already contains CRLF;
    //    FileInstall reads overwrite flag at index 2.
    {
        let _guard = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
        let mut desktop = Fake {
            clipboard: String::new(),
            calls: RefCell::new(Vec::new()),
            modes: RefCell::new(Vec::new()),
            fired: RefCell::new(Vec::new()),
            gui: RefCell::new(None),
            guis: RefCell::new(BTreeMap::new()),
            menus: RefCell::new(0),
            bar: RefCell::new(0),
            chosen: RefCell::new(None),
            windows: Vec::new(),
            boxes: RefCell::new(Vec::new()),
            the_button: "OK".to_string(),
        };
        let script = concat!(
            "try {\n",
            "    f := FileOpen(\"x.txt\", \"q\")\n",
            "    out := \"none\"\n",
            "} catch e {\n",
            "    out := e.What \":\" e.Message\n",
            "}\n",
            "f2 := FileOpen(\"x.txt\", \"q\")\n",
            "FileAppend, % \"a`r`nb`nc\", out.txt\n",
            "FileInstall, a.txt, dst.bin, 1\n",
            "FileCopy, *.txt, *.bak\n",
            "FileMove, a.txt, C:\\work\n",
            "FileAppend, % out \"|\" f2, *\n",
        );
        let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(dialect::v1())
            .run(&stmts);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output,
            vec!["FileOpen:Parameter #2 invalid.|0".to_string()]
        );
        let calls = desktop.calls.borrow();
        assert!(
            calls.iter().any(|c| c == "append_file out.txt a\r\nb\nc"),
            "calls={calls:?}"
        );
        assert!(
            calls.iter().any(|c| c == "copy_file a.txt dst.bin true"),
            "calls={calls:?}"
        );
        assert!(
            calls.iter().any(|c| c == "copy_file C:\\work\\a.txt a.bak false"),
            "calls={calls:?}"
        );
        assert!(
            calls.iter().any(|c| c == "move_file C:\\work\\a.txt C:\\work\\a.txt false"),
            "calls={calls:?}"
        );
    }

    // 2. ComObject / ComObjError / ComObjConnect("", "") / RegRead/Write/Delete legacy split
    let report = run(concat!(
        "c0 := ComObject()\n",
        "c1 := ComObject(0)\n",
        "ComObjError(0)\n",
        "ba := ComObjActive(\"NoSuch.App\")\n",
        "bg := ComObjGet(\"NoSuch.Moniker\")\n",
        "bc := ComObjCreate(\"NoSuch.Class\")\n",
        "bo := ComObject(\"NoSuch.ProgId\")\n",
        "FileAppend, % IsObject(c0) \":\" IsObject(c1) \":\" ComObjType(c1) \":[\" ba \"][\" bg \"][\" bc \"][\" bo \"]\", *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1:1:9:[][][][]".to_string()]);

    // ComObjError(1) throws on ComObjActive / ComObject("ProgId") / ComObjCreate / ComObjGet
    let report = run(concat!(
        "errCount := 0\n",
        "try ComObjActive(\"NoSuch.App\")\n",
        "catch\n",
        "    errCount += 1\n",
        "try ComObjGet(\"NoSuch.Moniker\")\n",
        "catch\n",
        "    errCount += 1\n",
        "try ComObjCreate(\"NoSuch.Class\")\n",
        "catch\n",
        "    errCount += 1\n",
        "try ComObject(\"NoSuch.ProgId\")\n",
        "catch\n",
        "    errCount += 1\n",
        "FileAppend, %errCount%, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4".to_string()]);

    // Legacy 4/5-arg RegRead / RegWrite / 3-arg RegDelete + FileSelectFile/Folder blank options
    let report = run(concat!(
        "FileSelectFolder, fsf_out, , , Pick\n",
        "fsf_el := ErrorLevel\n",
        "FileSelectFile, ffile_out, M3, , Pick, *.txt\n",
        "ffile_el := ErrorLevel\n",
        "FileAppend, % fsf_el \"|\" ffile_el, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1".to_string()]);
}

#[test]
fn v1_wave2_track3_input_sound_and_machine_fixes() {
    use ahk::desktop::{DriveSpace, Image, ImageOptions, ImageSearch, SoundControl};

    let bad_sl = the_refusal_of_the_load("SendLevel, 101");
    assert_eq!(bad_sl, "Parameter #1 invalid.\n     Specifically: 101");

    let report = run(concat!(
        "ErrorLevel := 5\n",
        "BlockInput, SendAndMouse\n",
        "b_el := ErrorLevel\n",
        "ErrorLevel := 5\n",
        "KeyHistory\n",
        "k_el := ErrorLevel\n",
        "ErrorLevel := 5\n",
        "ListHotkeys\n",
        "l_el := ErrorLevel\n",
        "ErrorLevel := 5\n",
        "OutputDebug, hi\n",
        "o_el := ErrorLevel\n",
        "ErrorLevel := 5\n",
        "RunAs\n",
        "r_el := ErrorLevel\n",
        "xl := 101\n",
        "SendLevel, %xl%\n",
        "sl := A_SendLevel\n",
        "SendMode, InputThenPlay\n",
        "sm := A_SendMode\n",
        "ih := InputHook(\"Z V L5\")\n",
        "her := ih.EndReason\n",
        "old_ec := Hotstring(\"EndChars\", \"abc\")\n",
        "cur_ec := Hotstring(\"EndChars\")\n",
        "mr := Hotstring(\"MouseReset\")\n",
        "Hotkey, IfWinActive, ZZZ_NO_SUCH\n",
        "hk1 := ErrorLevel\n",
        "Hotkey, ^!F24, Off, UseErrorLevel\n",
        "hk2 := ErrorLevel\n",
        "ClipWait, 0.01, 1\n",
        "cw := ErrorLevel\n",
        "FileAppend, % b_el k_el l_el o_el r_el \"|\" sl \"|\" sm \"|\" her \"|\" cur_ec \"|\" mr \"|\" hk1 \"|\" hk2 \"|\" cw, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["55555|0|InputThenPlay|Stopped|abc|1|0|5|1".to_string()]
    );

    #[derive(Default)]
    struct Wave2Fake {
        log: Vec<String>,
        clipboard: String,
        vol: f64,
        muted: bool,
    }
    impl Desktop for Wave2Fake {}
    impl Clipboard for Wave2Fake {
        fn clipboard_read(&mut self) -> Result<String, String> {
            Ok(self.clipboard.clone())
        }
        fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
            self.clipboard = text.to_string();
            Ok(self.clipboard.clone())
        }
    }
    impl Timers for Wave2Fake {}
    impl Dialogs for Wave2Fake {}
    impl Windows for Wave2Fake {}
    impl WindowsRead for Wave2Fake {}
    impl WindowsChange for Wave2Fake {}
    impl Hotkeys for Wave2Fake {
        fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
            self.log.push(format!("reg_hk:{name}"));
            Ok(String::new())
        }
        fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
            self.log.push(format!("unreg_hk:{name}"));
            Ok(String::new())
        }
        fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
            Ok(None)
        }
    }
    impl Native for Wave2Fake {}
    impl Com for Wave2Fake {}
    impl Files for Wave2Fake {}
    impl Machine for Wave2Fake {
        fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
            Ok(if path.starts_with('C') || path.starts_with('D') { Some("OS".into()) } else { None })
        }
        fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
            self.log.push(format!("label:{path}:{label}"));
            Ok(())
        }
        fn drive_retract(&mut self, path: &str) -> Result<(), String> {
            self.log.push(format!("retract:{path}"));
            Ok(())
        }
        fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
            Ok(if path.starts_with('C') {
                Some("Ready".into())
            } else {
                None
            })
        }
        fn drive_space(&mut self, path: &str) -> Result<Option<DriveSpace>, String> {
            Ok(if path.starts_with('C') {
                Some(DriveSpace {
                    free: 10,
                    capacity: 20,
                    filesystem: "NTFS".into(),
                    kind: "Fixed".into(),
                })
            } else {
                None
            })
        }
    }
    impl Network for Wave2Fake {}
    impl Keyboard for Wave2Fake {
        fn type_text(&mut self, text: &str) -> Result<String, String> {
            self.log.push(format!("type_text:{text}"));
            Ok(String::new())
        }
        fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
            self.log.push(format!("press_key:{}:{name}", modifiers.join("")));
            Ok(String::new())
        }
    }
    impl Pointer for Wave2Fake {
        fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
            self.log.push(format!("click:{button}:{x}:{y}:{count}"));
            Ok(String::new())
        }
        fn mouse_down(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
            self.log.push(format!("down:{button}:{x:?}:{y:?}"));
            Ok(String::new())
        }
        fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
            self.log.push(format!("up:{button}:{x:?}:{y:?}"));
            Ok(String::new())
        }
        fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
            self.log.push(format!("move:{x}:{y}"));
            Ok(String::new())
        }
        fn mouse_position(&mut self) -> Result<(i64, i64), String> {
            Ok((100, 200))
        }
    }
    impl Sound for Wave2Fake {
        fn sound_control(&mut self, _component: &str, control: &str, _device: &str) -> Result<SoundControl, ahk::desktop::SoundFailure> {
            if control.eq_ignore_ascii_case("mute") {
                Ok(SoundControl::Switch(self.muted))
            } else {
                Ok(SoundControl::Volume(self.vol))
            }
        }
        fn sound_control_is_set(&mut self, _component: &str, control: &str, setting: f64, _device: &str) -> Result<(), ahk::desktop::SoundFailure> {
            if control.eq_ignore_ascii_case("mute") {
                self.muted = setting != 0.0;
                self.log.push(format!("mute:{}", self.muted));
            } else {
                self.vol = setting;
                self.log.push(format!("vol:{setting}"));
            }
            Ok(())
        }
    }
    impl Processes for Wave2Fake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
        fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
            Ok(if which.is_none() { 4242 } else { 0 })
        }
    }
    impl Screen for Wave2Fake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#112233".into())
        }
        fn pixel_search(&mut self, _x1: i64, _y1: i64, _x2: i64, _y2: i64, color: &str) -> Result<Option<(i64, i64)>, String> {
            self.log.push(format!("psearch:{color}"));
            Ok(if color == "#563412" { Some((7, 8)) } else { None })
        }
    }
    impl Pictures for Wave2Fake {
        fn image_search(&mut self, _x1: i64, _y1: i64, _x2: i64, _y2: i64, _img: &Image, _opt: &ImageOptions) -> Result<ImageSearch, String> {
            Ok(ImageSearch::NotLoadable)
        }
    }

    let _guard = THE_TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut desktop = Wave2Fake { vol: 50.0, ..Default::default() };
    let script = concat!(
        "SendMode, Play\n",
        "y := \"secret\"\n",
        "SendEvent, {Raw}+a\n",
        "SendInput, +b\n",
        "SendRaw, `%y`%\n",
        "Hotstring(\"::zzw2\", \"hello\")\n",
        "Hotstring(\"::zzw2\", , \"Off\")\n",
        "Click, 10, 20\n",
        "MouseClick, Left, 10, 20, , , D\n",
        "MouseClick, Left, 5, 5, 0, , , R\n",
        "MouseClickDrag, X1, 1, 2, 3, 4, 0, R\n",
        "SoundSet, +10\n",
        "SoundSet, +, Master, Mute\n",
        "SoundSetWaveVolume, -15\n",
        "Drive, Label, C:, MyLbl\n",
        "Drive, Eject, D:, 1\n",
        "DriveGet, st1, Status, C:\n",
        "DriveGet, st2, Status, Q:\n",
        "DriveSpaceFree, spbad, Q:\n",
        "spe := ErrorLevel\n",
        "Process, Exist\n",
        "pe := ErrorLevel\n",
        "PixelGetColor, pg1, 0, 0\n",
        "PixelGetColor, pg2, 0, 0, RGB\n",
        "ImageSearch, ix, iy, 0, 0, 1, 1, no_such.png\n",
        "ie := ErrorLevel\n",
        "PixelSearch, px, py, 0, 0, 1, 1, 0x123456\n",
        "pse := ErrorLevel\n",
        "Clipboard := \"hello\"\n",
        "ClipWait, 0.1, 1\n",
        "cw1 := ErrorLevel\n",
        "Clipboard := \"\"\n",
        "ClipWait, 0.01, 1\n",
        "cw2 := ErrorLevel\n",
        "FileAppend, % st1 \"|\" st2 \"|\" spe \"|\" pe \"|\" pg1 \"|\" pg2 \"|\" ie \"|\" px \":\" py \":\" pse \"|\" cw1 \":\" cw2, *\n",
    );
    let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Ready|Invalid|1|4242|0x332211|0x112233|2|7:8:0|0:1".to_string()]
    );
    assert!(desktop.log.contains(&"type_text:+a".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"press_key:shift:b".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"type_text:%y%".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"click:left:10:20:1".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"down:left:Some(10):Some(20)".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"move:105:205".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"down:x1:Some(101):Some(202)".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"vol:60".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"mute:true".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"vol:45".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"label:C::MyLbl".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"retract:D:".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"psearch:#563412".to_string()), "{:?}", desktop.log);
}

#[test]
fn pixel_get_color_prints_the_sentinel_of_a_refused_read_the_way_the_official_prints_it() {
    // Measured on the isolated desktop of `ahk-mcp` against the v1.1.37.02,
    // where the `GetPixel` of the desktop answers `CLR_INVALID`
    // (`0xFFFFFFFF`): the default and `Alt` modes hand the dword whole to
    // `_stprintf(buf, _T("0x%06X"), color)` and print `0xFFFFFFFF` with
    // `ErrorLevel` zero; the `RGB` mode formats `bgr_to_rgb(color)`, which
    // keeps three bytes, and prints `0xFFFFFF` with `ErrorLevel` zero; the
    // `Slow` mode copies the pixel through the `PixelSearch` of the v1 and
    // answers the blank text with `ErrorLevel` one when the copy fails.
    let report = run(concat!(
        "PixelGetColor, c, 100, 100\n",
        "el1 := ErrorLevel\n",
        "PixelGetColor, cr, 100, 100, RGB\n",
        "el2 := ErrorLevel\n",
        "PixelGetColor, ca, 100, 100, Alt\n",
        "el3 := ErrorLevel\n",
        "PixelGetColor, cs, 100, 100, Slow\n",
        "el4 := ErrorLevel\n",
        "FileAppend, % \"c=\" c \" el1=\" el1 \" cr=\" cr \" el2=\" el2 \" ca=\" ca \" el3=\" el3 \" cs=\" cs \" el4=\" el4, *\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "c=0xFFFFFFFF el1=0 cr=0xFFFFFF el2=0 ca=0xFFFFFFFF el3=0 cs= el4=1"
    );
}

#[test]
fn v1_wave3a_track5_gui_menus_and_dialogs_fixes() {
    use ahk::desktop::{InputAnswer, InputOptions, WindowInfo};

    #[derive(Default)]
    struct Wave3AFake {
        log: Vec<String>,
        input_result: &'static str,
        status_text: String,
    }
    impl Desktop for Wave3AFake {}
    impl Clipboard for Wave3AFake {}
    impl Timers for Wave3AFake {}
    impl Dialogs for Wave3AFake {
        fn msg_box_with_the_timeout(
            &mut self,
            text: &str,
            title: &str,
            options: i64,
            timeout: Option<f64>,
        ) -> Result<String, String> {
            self.log.push(format!("msgbox:{options}:{title}:{text}:{timeout:?}"));
            Ok("OK".to_string())
        }
        fn input_box(
            &mut self,
            prompt: &str,
            title: &str,
            options: &InputOptions,
            default: &str,
        ) -> Result<InputAnswer, String> {
            self.log.push(format!(
                "inputbox:{title}:{prompt}:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{default}",
                options.password,
                options.width,
                options.height,
                options.x,
                options.y,
                options.timeout
            ));
            let res = if self.input_result.is_empty() { "OK" } else { self.input_result };
            Ok(InputAnswer {
                value: format!("typed:{default}"),
                result: res.to_string(),
            })
        }
        fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
            self.log.push(format!("notify:{title}:{text}"));
            Ok(())
        }
    }
    impl Windows for Wave3AFake {}
    impl WindowsRead for Wave3AFake {
        fn v1_gui_number_named(&mut self, _window: &str, name: &str) -> Result<i64, String> {
            if name == "GoodCtrl" {
                Ok(1)
            } else {
                Err("missing control".to_string())
            }
        }
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            Ok(vec![WindowInfo {
                id: 777,
                title: "MySBWin".into(),
                class: "AutoHotkeyGUI".into(),
                ..Default::default()
            }])
        }
        fn window_status_bar_text(&mut self, hwnd: u64, part: i64) -> Result<String, String> {
            self.log.push(format!("sb:{hwnd}:{part}"));
            Ok(self.status_text.clone())
        }
    }
    impl WindowsChange for Wave3AFake {
        fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
            self.log.push(format!("v1_open:{name}:{title}"));
            Ok(name.to_string())
        }
        fn v1_gui_add(
            &mut self,
            window: &str,
            kind: &str,
            _var: &str,
            text: &str,
            _style: TheStyleOfTheV1,
        ) -> Result<(u64, String), String> {
            self.log.push(format!("v1_add:{window}:{kind}:{text}"));
            Ok((1, "Edit1".to_string()))
        }
        fn v1_gui_value(
            &mut self,
            window: &str,
            number: u64,
            setting: Option<&str>,
        ) -> Result<String, String> {
            self.log.push(format!("v1_val:{window}:{number}:{setting:?}"));
            Ok(setting.unwrap_or("").to_string())
        }
        fn v1_gui_window_place(
            &mut self,
            window: &str,
            _x: Option<i64>,
            _y: Option<i64>,
            width: Option<i64>,
            height: Option<i64>,
            _cx: bool,
            _cy: bool,
        ) -> Result<(), String> {
            self.log.push(format!("v1_place:{window}:{width:?}:{height:?}"));
            Ok(())
        }
        fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
            self.log.push(format!("v1_show_na:{window}:{title}"));
            Ok(())
        }
        fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
            self.log.push(format!("v1_destroy:{window}"));
            Ok(())
        }
    }
    impl Hotkeys for Wave3AFake {}
    impl Native for Wave3AFake {}
    impl Com for Wave3AFake {}
    impl Files for Wave3AFake {
        fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
            self.log.push(format!("edit_file:{path}"));
            Ok(())
        }
    }
    impl Machine for Wave3AFake {}
    impl Network for Wave3AFake {}
    impl Keyboard for Wave3AFake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for Wave3AFake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
        fn mouse_position(&mut self) -> Result<(i64, i64), String> {
            Ok((321, 654))
        }
    }
    impl Processes for Wave3AFake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Screen for Wave3AFake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
        fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
            self.log.push(format!("tooltip:{text}:{x}:{y}"));
            Ok(1)
        }
    }
    impl Sound for Wave3AFake {}
    impl Pictures for Wave3AFake {}

    let _guard = THE_TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut desktop = Wave3AFake {
        input_result: "Timeout",
        status_text: "UpdatedSB".into(),
        ..Default::default()
    };
    let script = concat!(
        "ErrorLevel := 55\n",
        "GuiControl, Text, GoodCtrl, ok\n",
        "g_ok := ErrorLevel\n",
        "GuiControl, Text, NoSuchCtrl, x\n",
        "g_err := ErrorLevel\n",
        "Menu, M1, Add, I1, Lbl\n",
        "Menu, M2, Add, I2, Lbl\n",
        "ErrorLevel := 77\n",
        "Menu, M1, UseErrorLevel\n",
        "m_uel := ErrorLevel\n",
        "Menu, M1, Check, NoSuchItem\n",
        "m1 := ErrorLevel\n",
        "Menu, M1, Check, I1\n",
        "m2 := ErrorLevel\n",
        "Menu, M2, Check, NoSuch2\n",
        "m3 := ErrorLevel\n",
        "Menu, M1, UseErrorLevel, Off\n",
        "m_off := ErrorLevel\n",
        "MsgBox\n",
        "MsgBox, 4, T\n",
        "MsgBox, A, B\n",
        "InputBox, ib, MyTitle, MyPrompt, HIDE, 200, 150, 10, 20, , 0.5, DefVal\n",
        "ib_el := ErrorLevel\n",
        "ErrorLevel := 88\n",
        "ToolTip, HelloTip\n",
        "tt_el := ErrorLevel\n",
        "TrayTip, MyTT, MyBody, 5, 1\n",
        "tr_el := ErrorLevel\n",
        "Edit\n",
        "ed_el := ErrorLevel\n",
        "ll0 := A_ListLines\n",
        "ListLines, Off\n",
        "ll1 := A_ListLines\n",
        "ll_el := ErrorLevel\n",
        "ListLines, bogus\n",
        "ll2 := A_ListLines\n",
        "ListLines, 1\n",
        "ll3 := A_ListLines\n",
        "StatusBarGetText, sb1, 1, MySBWin\n",
        "sb1_el := ErrorLevel\n",
        "StatusBarGetText, sb2, 1, MissingSBWin\n",
        "sb2_el := ErrorLevel\n",
        "StatusBarWait, UpdatedSB, 0.01, , MySBWin\n",
        "sbw0 := ErrorLevel\n",
        "StatusBarWait, NotThere, 0.01, 1, MySBWin\n",
        "sbw1 := ErrorLevel\n",
        "StatusBarWait, needle, 0.01, , MissingSBWin\n",
        "sbw2 := ErrorLevel\n",
        "SplashTextOn, 220, 110, MySpT, MySpB\n",
        "SplashTextOff\n",
        "Progress, 50, SubT, MainT, MyProgT\n",
        "Progress, Off\n",
        "FileAppend, % g_ok \"|\" g_err \"|\" m_uel \":\" m1 \":\" m2 \":\" m3 \":\" m_off \"|\" ib \":\" ib_el \"|\" tt_el \":\" tr_el \":\" ed_el \"|\" ll0 \":\" ll1 \":\" ll2 \":\" ll3 \":\" ll_el \"|\" sb1 \"(\" sb1_el \"):\" sb2 \"(\" sb2_el \")|\" sbw0 \":\" sbw1 \":\" sbw2, *\n",
        "ExitApp\n",
        "Lbl:\n",
        "return\n",
    );
    let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .with_script_path("C:\\temp\\sample.ahk")
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Press OK to continue.".to_string(),
            "".to_string(),
            "A, B".to_string(),
            "0|1|77:1:0:1:0|typed:DefVal:2|88:88:88|1:0:0:1:88|UpdatedSB(0):(1)|0:1:2".to_string(),
        ]
    );
    assert!(desktop.log.contains(&"msgbox:0::Press OK to continue.:None".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"msgbox:4:T::None".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"msgbox:0::A, B:None".to_string()), "{:?}", desktop.log);
    assert!(
        desktop.log.contains(&"inputbox:MyTitle:MyPrompt:true:Some(200):Some(150):Some(10):Some(20):Some(0.5):DefVal".to_string()),
        "{:?}", desktop.log
    );
    assert!(desktop.log.contains(&"tooltip:HelloTip:321:654".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"notify:MyTT:MyBody".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"edit_file:C:\\temp\\sample.ahk".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"v1_place:__ahk_v1_splash__:Some(220):Some(110)".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"v1_destroy:__ahk_v1_splash__".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"v1_open:__ahk_v1_progress__:MyProgT".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"v1_destroy:__ahk_v1_progress__".to_string()), "{:?}", desktop.log);
}

#[test]
fn v1_wave3b1_track4_window_commands_fixes() {
    use ahk::desktop::{TitleMatch, WindowGeometry, WindowInfo};

    #[derive(Default)]
    struct Wave3B1Fake {
        log: Vec<String>,
        windows_list: Vec<WindowInfo>,
    }
    impl Desktop for Wave3B1Fake {}
    impl Clipboard for Wave3B1Fake {}
    impl Timers for Wave3B1Fake {}
    impl Dialogs for Wave3B1Fake {}
    impl Windows for Wave3B1Fake {}
    impl WindowsRead for Wave3B1Fake {
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            Ok(self.windows_list.clone())
        }
        fn window_geometry(&mut self, id: &str, _mode: TitleMatch) -> Result<Option<WindowGeometry>, String> {
            self.log.push(format!("geom:{id}"));
            Ok(Some(WindowGeometry { x: 10, y: 20, width: 300, height: 200 }))
        }
        fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
            self.log.push(format!("get_trans:{id}"));
            Ok(Some(200))
        }
        fn window_style(&mut self, id: &str, extended: bool) -> Result<i64, String> {
            self.log.push(format!("get_style:{id}:{extended}"));
            Ok(if extended { 0x100 } else { 0x84CA0000u32 as i64 })
        }
    }
    impl WindowsChange for Wave3B1Fake {
        fn set_window_state(&mut self, window: &WindowInfo, state: &str) -> Result<bool, String> {
            self.log.push(format!("state:{}:{state}", window.id));
            if state == "close" || state == "kill" {
                self.windows_list.retain(|w| w.id != window.id);
            }
            Ok(true)
        }
        fn move_window(&mut self, window: &WindowInfo, x: i64, y: i64, w: i64, h: i64) -> Result<(), String> {
            self.log.push(format!("move:{}:{x}:{y}:{w}:{h}", window.id));
            Ok(())
        }
        fn set_window_alpha(&mut self, window: &WindowInfo, alpha: i64) -> Result<(), String> {
            self.log.push(format!("alpha:{}:{alpha}", window.id));
            Ok(())
        }
        fn activate_window(&mut self, window: &WindowInfo) -> Result<(), String> {
            self.log.push(format!("activate:{}", window.id));
            Ok(())
        }
        fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
            self.log.push(format!("minall:{undo}"));
            Ok(())
        }
        fn window_menu_select(&mut self, hwnd: u64, items: &[String]) -> Result<(), String> {
            self.log.push(format!("menusel:{hwnd}:{}", items.join(">")));
            if items.first().map(|s| s.as_str()) == Some("Missing") {
                Err("not found".into())
            } else {
                Ok(())
            }
        }
    }
    impl Hotkeys for Wave3B1Fake {}
    impl Native for Wave3B1Fake {}
    impl Com for Wave3B1Fake {}
    impl Files for Wave3B1Fake {}
    impl Machine for Wave3B1Fake {}
    impl Network for Wave3B1Fake {}
    impl Keyboard for Wave3B1Fake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> { Ok(String::new()) }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> { Ok(String::new()) }
    }
    impl Pointer for Wave3B1Fake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> { Ok(String::new()) }
    }
    impl Processes for Wave3B1Fake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> { Ok((0, String::new(), String::new())) }
    }
    impl Screen for Wave3B1Fake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> { Ok(String::new()) }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> { Ok("#000000".into()) }
    }
    impl Sound for Wave3B1Fake {}
    impl Pictures for Wave3B1Fake {}

    let _guard = THE_TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut desktop = Wave3B1Fake {
        windows_list: vec![
            WindowInfo {
                id: 101,
                title: "PairWin".into(),
                class: "AutoHotkeyGUI".into(),
                active: true,
                text: "toptext".into(),
                ..Default::default()
            },
            WindowInfo {
                id: 202,
                title: "PairWin".into(),
                class: "AutoHotkeyGUI".into(),
                active: false,
                text: "bottext".into(),
                ..Default::default()
            },
            WindowInfo {
                id: 303,
                title: "ExcludedWin".into(),
                class: "AutoHotkeyGUI".into(),
                active: false,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let script = concat!(
        "wa0 := WinActive(\"__no_win__\")\n",
        "wa1 := WinActive(\"PairWin\")\n",
        "wa2 := WinActive()\n",
        "wa3 := WinActive(\"A\")\n",
        "ErrorLevel := 99\n",
        "WinActivateBottom, PairWin\n",
        "WinActivate\n",
        "WinGet, st, Style\n",
        "WinGet, exs, ExStyle\n",
        "WinGet, tr, Transparent\n",
        "WinGet, st_ex, Style, ExcludedWin, , ExcludedWin\n",
        "WinHide\n",
        "WinShow\n",
        "WinMinimize\n",
        "WinMaximize\n",
        "WinRestore\n",
        "WinMove, 80, 90\n",
        "WinMove, , , 85, 95\n",
        "WinSet, Top\n",
        "WinSet, Bottom\n",
        "WinSet, Redraw\n",
        "WinSet, Transparent, 180\n",
        "el_win := ErrorLevel\n",
        "WinMenuSelectItem, , , File, Open\n",
        "el_m1 := ErrorLevel\n",
        "WinMenuSelectItem, , , Missing\n",
        "el_m2 := ErrorLevel\n",
        "ErrorLevel := 99\n",
        "WinMinimizeAll\n",
        "WinMinimizeAllUndo\n",
        "WinClose, ahk_id 202, , 0.05\n",
        "WinKill, ahk_id 303, , 0.05\n",
        "el_end := ErrorLevel\n",
        "FileAppend, % wa0 \"|\" wa1 \"|\" wa2 \"|\" wa3 \"|\" st \"|\" exs \"|\" tr \"|[\" st_ex \"]|\" el_win \":\" el_m1 \":\" el_m2 \":\" el_end, *\n",
    );
    let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["0x0|0x65|0x65|0x65|0x84CA0000|0x00000100|200|[]|99:0:1:99".to_string()]
    );
    assert!(desktop.log.contains(&"activate:202".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:hide".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:show".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:minimize".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:maximize".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:restore".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"move:202:80:90:300:200".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"move:202:85:95:300:200".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:top".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:bottom".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:redraw".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"alpha:202:180".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"menusel:202:File>Open".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"minall:false".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"minall:true".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:202:close".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"state:303:kill".to_string()), "{:?}", desktop.log);
}

#[test]
fn v1_wave3b2_track4_controls_and_messages_fixes() {
    use ahk::desktop::{ControlAnswer, ControlEdit, WindowInfo};

    #[derive(Default)]
    struct Wave3B2Fake {
        log: Vec<String>,
        edit_text: String,
    }
    impl Desktop for Wave3B2Fake {}
    impl Clipboard for Wave3B2Fake {}
    impl Timers for Wave3B2Fake {}
    impl Dialogs for Wave3B2Fake {}
    impl Windows for Wave3B2Fake {}
    impl WindowsRead for Wave3B2Fake {
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            Ok(vec![WindowInfo {
                id: 500,
                title: "CtrlWin".into(),
                class: "AutoHotkeyGUI".into(),
                ..Default::default()
            }])
        }
        fn resolve_control_hwnd(
            &mut self,
            _window_hwnd: u64,
            control: &str,
        ) -> Result<Option<u64>, String> {
            Ok(match control {
                "Edit1" => Some(501),
                "Button1" => Some(502),
                "ComboBox1" => Some(503),
                _ => None,
            })
        }
        fn control_text(&mut self, control: &str, title: &str) -> Result<ControlAnswer, String> {
            self.log.push(format!("cget_text:{control}:{title}"));
            if title == "ahk_id 500" && control == "Edit1" {
                Ok(ControlAnswer::Found(self.edit_text.clone()))
            } else {
                Ok(ControlAnswer::NoSuchControl)
            }
        }
        fn window_control_pos(
            &mut self,
            window_hwnd: u64,
            control_hwnd: u64,
        ) -> Result<(i64, i64, i64, i64), String> {
            self.log.push(format!("cpos:{window_hwnd}:{control_hwnd}"));
            Ok((15, 25, 110, 28))
        }
        fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
            self.log.push(format!("cfocus_get:{window_hwnd}"));
            Ok(Some("Edit1".to_string()))
        }
    }
    impl WindowsChange for Wave3B2Fake {
        fn control_set_text(
            &mut self,
            control: &str,
            title: &str,
            text: &str,
        ) -> Result<ControlEdit, String> {
            self.log.push(format!("cset_text:{control}:{title}:{text}"));
            if title == "ahk_id 500" && control == "Edit1" {
                self.edit_text = text.to_string();
                Ok(ControlEdit::Done)
            } else {
                Ok(ControlEdit::NoSuchControl)
            }
        }
        fn control_click(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
            self.log.push(format!("cclick:{control}:{title}"));
            Ok(ControlEdit::Done)
        }
        fn control_focus(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
            self.log.push(format!("cfocus:{control}:{title}"));
            Ok(if control == "Edit1" {
                ControlEdit::Done
            } else {
                ControlEdit::NoSuchControl
            })
        }
        fn control_command_hwnd(
            &mut self,
            control_hwnd: u64,
            sub_command: &str,
            value: &str,
        ) -> Result<(), String> {
            self.log.push(format!("ctrl:{control_hwnd}:{sub_command}:{value}"));
            Ok(())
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
            self.log.push(format!("cmove:{window_hwnd}:{control_hwnd}:{x:?}:{y:?}:{w:?}:{h:?}"));
            Ok(())
        }
        fn control_click_pos(
            &mut self,
            window_hwnd: u64,
            x: i64,
            y: i64,
            button: &str,
            count: u32,
        ) -> Result<(), String> {
            self.log.push(format!("cclick_pos:{window_hwnd}:{x}:{y}:{button}:{count}"));
            Ok(())
        }
        fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
            self.log.push(format!("csend_txt:{control_hwnd}:{text}"));
            if control_hwnd == 501 {
                self.edit_text.push_str(text);
            }
            Ok(())
        }
        fn control_post_key_hwnd(
            &mut self,
            control_hwnd: u64,
            vk: u16,
            down: bool,
            up: bool,
        ) -> Result<(), String> {
            self.log.push(format!("csend_key:{control_hwnd}:{vk:#x}:{down}:{up}"));
            Ok(())
        }
        fn post_a_message(
            &mut self,
            window: i64,
            message: i64,
            wparam: i64,
            lparam: i64,
        ) -> Result<(), String> {
            self.log.push(format!("post:{window}:{message:#x}:{wparam}:{lparam}"));
            Ok(())
        }
        fn send_a_message(
            &mut self,
            window: i64,
            message: i64,
            wparam: i64,
            lparam: i64,
        ) -> Result<i64, String> {
            self.log.push(format!("send:{window}:{message:#x}:{wparam}:{lparam}"));
            Ok(42)
        }
    }
    impl Hotkeys for Wave3B2Fake {}
    impl Native for Wave3B2Fake {}
    impl Com for Wave3B2Fake {}
    impl Files for Wave3B2Fake {}
    impl Machine for Wave3B2Fake {}
    impl Network for Wave3B2Fake {}
    impl Keyboard for Wave3B2Fake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> { Ok(String::new()) }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> { Ok(String::new()) }
    }
    impl Pointer for Wave3B2Fake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> { Ok(String::new()) }
    }
    impl Processes for Wave3B2Fake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> { Ok((0, String::new(), String::new())) }
    }
    impl Screen for Wave3B2Fake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> { Ok(String::new()) }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> { Ok("#000000".into()) }
    }
    impl Sound for Wave3B2Fake {}
    impl Pictures for Wave3B2Fake {}

    let _guard = THE_TURN.lock().unwrap_or_else(|p| p.into_inner());
    let mut desktop = Wave3B2Fake {
        edit_text: "Init".into(),
        ..Default::default()
    };
    let script = concat!(
        "WinExist(\"CtrlWin\")\n",
        "Control, Enable, , Edit1\n",
        "el_c_ok := ErrorLevel\n",
        "Control, Choose, 2, ComboBox1\n",
        "Control, Add, Four, ComboBox1\n",
        "Control, EditPaste, ZZZ, Edit1\n",
        "Control, Enable, , NoSuch99\n",
        "el_c_bad := ErrorLevel\n",
        "ControlClick, x15 y15, , , , , NA\n",
        "el_cc := ErrorLevel\n",
        "ControlFocus, Edit1\n",
        "el_cf := ErrorLevel\n",
        "ControlGetFocus, gf\n",
        "ControlGetPos, px, py, pw, ph, Edit1\n",
        "ControlGetText, gt1, Edit1\n",
        "ControlMove, Edit1, 15, 25, 110, 28\n",
        "el_cm := ErrorLevel\n",
        "ControlSend, Edit1, {Space}^a{BS}c\n",
        "el_cs := ErrorLevel\n",
        "ControlSendRaw, Edit1, {Enter}\n",
        "el_csr := ErrorLevel\n",
        "ControlGetText, gt2, Edit1\n",
        "ControlSetText, Edit1, Replaced\n",
        "ControlGetText, gt3, Edit1\n",
        "PostMessage, 0x100, 1, 2, Edit1\n",
        "el_pm := ErrorLevel\n",
        "SendMessage, 0x000E, 0, 0, Edit1\n",
        "el_sm := ErrorLevel\n",
        "SendMessage, 0x000E, 0, 0, Edit1, NoSuchWin\n",
        "el_sm_fail := ErrorLevel\n",
        "FileAppend, % el_c_ok \":\" el_c_bad \"|\" el_cc \":\" el_cf \":\" gf \"|\" px \":\" py \":\" pw \":\" ph \"|\" gt1 \"|\" el_cm \":\" el_cs \":\" el_csr \"|\" gt2 \"|\" gt3 \"|\" el_pm \":\" el_sm \":\" el_sm_fail, *\n",
    );
    let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect::v1())
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["0:1|0:0:Edit1|15:25:110:28|Init|0:0:0|Init c{Enter}|Replaced|0:42:FAIL".to_string()]
    );
    assert!(desktop.log.contains(&"ctrl:501:enable:".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"ctrl:503:choose:2".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"ctrl:503:add:Four".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"ctrl:501:editpaste:ZZZ".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"cclick_pos:500:15:15:Left:1".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"cmove:500:501:Some(15):Some(25):Some(110):Some(28)".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"csend_key:501:0x11:true:false".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"csend_key:501:0x41:true:true".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"csend_key:501:0x8:true:true".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"post:501:0x100:1:2".to_string()), "{:?}", desktop.log);
    assert!(desktop.log.contains(&"send:501:0xe:0:0".to_string()), "{:?}", desktop.log);
}

#[test]
fn qpv_wave1_menu_args_critical_deferral_and_empty_ro_str_dllcall() {
    #[derive(Default)]
    struct Wave1Fake {
        queued: std::cell::RefCell<Vec<Vec<String>>>,
        menu_items: std::cell::RefCell<Vec<(u64, usize, String, String)>>,
    }
    impl Clipboard for Wave1Fake {}
    impl Com for Wave1Fake {}
    impl Dialogs for Wave1Fake {}
    impl Files for Wave1Fake {}
    impl Hotkeys for Wave1Fake {}
    impl Keyboard for Wave1Fake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Machine for Wave1Fake {}
    impl Network for Wave1Fake {}
    impl Pictures for Wave1Fake {}
    impl Pointer for Wave1Fake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Processes for Wave1Fake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Screen for Wave1Fake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Sound for Wave1Fake {}
    impl Timers for Wave1Fake {}
    impl Windows for Wave1Fake {}
    impl Native for Wave1Fake {
        fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
            if call.function == "writes_str" {
                for argument in call.arguments.iter_mut() {
                    if argument.address && argument.kind.is_text() {
                        argument.value = NativeValue::Bytes(encode("written", argument.kind));
                    }
                }
            }
            Ok(NativeResult {
                kind: call.returns,
                value: NativeValue::Integer(1),
            })
        }
    }
    impl WindowsRead for Wave1Fake {
        fn gui_events(&mut self) -> Result<Vec<String>, String> {
            let mut q = self.queued.borrow_mut();
            if q.is_empty() {
                Ok(Vec::new())
            } else {
                Ok(q.remove(0))
            }
        }
    }
    impl WindowsChange for Wave1Fake {
        fn menu_create(&mut self) -> Result<u64, String> {
            Ok(1)
        }
        fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
            let mut items = self.menu_items.borrow_mut();
            let pos = items.len() + 1;
            items.push((menu, pos, name.to_string(), callback.to_string()));
            Ok(())
        }
        fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
            self.queued
                .borrow_mut()
                .push(vec!["v1menu:AfterRecent\x1f&2. second\x1f2\x1f1".to_string()]);
            let item = self.menu_items.borrow().first().cloned();
            Ok(item.map(|(_, pos, label, cb)| format!("{cb}\x1f{label}\x1f{pos}\x1f{menu}")))
        }
    }
    impl Desktop for Wave1Fake {}

    // 1. Read-only empty `"Str"` variable in v1 DllCall succeeds cleanly.
    let mut ro_fake = Wave1Fake::default();
    let ro_stmts = ahk::parse_with(
        "emptyVar := \"\"\nr := DllCall(\"qpvmain.dll\\thumbsPoolSubmit\", \"Str\", emptyVar, \"Int\")\n",
        dialect::v1(),
    )
    .expect("parses");
    let ro_report = Runtime::new(&mut ro_fake, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&ro_stmts);
    assert!(ro_report.ok, "{:?}", ro_report.error);

    // 2. Writing into unallocated empty `"Str"` still fails with VarSetCapacity error.
    let mut wr_fake = Wave1Fake::default();
    let wr_stmts = ahk::parse_with(
        "DllCall(\"f\\writes_str\", \"Str\", OutBuf)\n",
        dialect::v1(),
    )
    .expect("parses");
    let wr_report = Runtime::new(&mut wr_fake, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&wr_stmts);
    assert!(!wr_report.ok);
    assert_eq!(
        wr_report.error.as_deref(),
        Some("This DllCall requires a prior VarSetCapacity.")
    );

    // 3. Menu callback receives (ItemName, ItemPos, MenuName) and sets A_ThisMenu*,
    //    and `Critical, on` in an event handler defers queued events without leaking to root.
    let mut menu_fake = Wave1Fake::default();
    let menu_script = concat!(
        "log := \"\"\n",
        "Menu, PVopenF, Add, &1. C:\\a.png, OpenRecentEntry\n",
        "Menu, PVopenF, Add, &2. second, AfterRecent\n",
        "Menu, PVopenF, Show\n",
        "Sleep, 1\n",
        "Critical, on\n",
        "ExitApp\n",
        "OpenRecentEntry(menuItem, modus:=0) {\n",
        "    global log\n",
        "    Critical, on\n",
        "    log .= menuItem \"|\" modus \"|\" A_ThisMenu \":\" A_ThisMenuItem \":\" A_ThisMenuItemPos \";\"\n",
        "    Sleep, 1\n",
        "    log .= \"done;\"\n",
        "}\n",
        "AfterRecent(item, pos, menuName) {\n",
        "    global log\n",
        "    log .= item \"@\" pos \"@\" menuName\n",
        "}\n",
    );
    let menu_stmts = ahk::parse_with(menu_script, dialect::v1()).expect("parses");
    let menu_report = Runtime::new(&mut menu_fake, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&menu_stmts);
    assert!(menu_report.ok, "{:?}", menu_report.error);
    let log = menu_report.variables.get("log").map(|v| v.to_text());
    assert_eq!(
        log.as_deref(),
        Some("&1. C:\\a.png|1|PVopenF:&1. C:\\a.png:1;done;&2. second@2@PVopenF")
    );
    assert!(
        menu_report
            .variables
            .get("a_thismenu")
            .map(|v| v.to_text())
            .unwrap_or_default()
            .is_empty(),
        "A_ThisMenu must not leak after menu thread exits"
    );
}

#[test]
fn qpv_wave2_perf_menu_delete_all_bounded_mem_and_regex_suffix() {
    use core::cell::RefCell;

    #[derive(Default)]
    struct Wave2Fake {
        delete_calls: RefCell<Vec<String>>,
        delete_all_calls: RefCell<Vec<u64>>,
        menu_bar_updates: RefCell<Vec<(String, bool)>>,
        dll_calls: RefCell<Vec<(String, String)>>,
    }

    impl Clipboard for Wave2Fake {}
    impl Com for Wave2Fake {}
    impl Dialogs for Wave2Fake {}
    impl Files for Wave2Fake {}
    impl Hotkeys for Wave2Fake {}
    impl Keyboard for Wave2Fake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Machine for Wave2Fake {}
    impl Network for Wave2Fake {}
    impl Pictures for Wave2Fake {}
    impl Pointer for Wave2Fake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Processes for Wave2Fake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Screen for Wave2Fake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Sound for Wave2Fake {}
    impl Timers for Wave2Fake {}
    impl Windows for Wave2Fake {}
    impl Native for Wave2Fake {
        fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
            self.dll_calls
                .borrow_mut()
                .push((call.library.clone(), call.function.clone()));
            Ok(NativeResult {
                kind: call.returns,
                value: NativeValue::Integer(1),
            })
        }
    }
    impl WindowsRead for Wave2Fake {}
    impl WindowsChange for Wave2Fake {
        fn menu_create(&mut self) -> Result<u64, String> {
            Ok(1)
        }
        fn menu_add(&mut self, _menu: u64, _name: &str, _callback: &str) -> Result<(), String> {
            Ok(())
        }
        fn menu_delete(&mut self, _menu: u64, name: &str) -> Result<(), String> {
            self.delete_calls.borrow_mut().push(name.to_string());
            Ok(())
        }
        fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
            self.delete_all_calls.borrow_mut().push(menu);
            Ok(())
        }
        fn v1_gui_uses_menu_bar(&self, name: &str) -> bool {
            name.eq_ignore_ascii_case("UsedBar")
        }
        fn v1_gui_menu_bar_is_updated(
            &mut self,
            name: &str,
            _json: &str,
            _menu: u64,
        ) -> Result<(), String> {
            self.menu_bar_updates
                .borrow_mut()
                .push((name.to_string(), false));
            Ok(())
        }
        fn v1_gui_submenu_bar_is_updated(
            &mut self,
            name: &str,
            _json: &str,
            _menu: u64,
        ) -> Result<(), String> {
            self.menu_bar_updates
                .borrow_mut()
                .push((name.to_string(), true));
            Ok(())
        }
    }
    impl Desktop for Wave2Fake {}

    // 1. `Menu, M, DeleteAll` uses bulk `menu_delete_all` on custom menus without standard items,
    //    `Tray` still deletes custom items while keeping standard items, and visual-only changes
    //    like `Check` only update the target menu bar (when attached) without cascading.
    let mut fake = Wave2Fake::default();
    let script = concat!(
        "Menu, UsedBar, Add, ItemA, Handler\n",
        "Menu, Sub, Add, S1, Handler\n",
        "Menu, Sub, Add, S2, Handler\n",
        "Menu, UsedBar, Add, SubMenu, :Sub\n",
        "Menu, Unused, Add, U1, Handler\n",
        "Menu, Unused, Check, U1\n",
        "Menu, Sub, DeleteAll\n",
        "Menu, Tray, Add, CustomTray, Handler\n",
        "Menu, Tray, DeleteAll\n",
        // 2. Large VarSetCapacity buffer StrPut/NumPut/NumGet/StrGet + integer pointer DllCall on empty var
        "VarSetCapacity(buf, 65536, 0)\n",
        "StrPut(\"hello-qpv\", &buf + 32, \"UTF-16\")\n",
        "NumPut(0x12345678, buf, 128, \"UInt\")\n",
        "gotStr := StrGet(&buf + 32, \"UTF-16\")\n",
        "gotStrLen := StrGet(&buf + 32, 5, \"UTF-16\")\n",
        "gotNum := NumGet(buf, 128, \"UInt\")\n",
        "DllCall(\"fake\\noop\", \"Ptr\", &buf)\n",
        // 3. QPV-style $-anchored extension regex
        "p := \"i)(.*\\.(DNG|JPG|JPEG|PNG|WEBP|GIF|BMP|TIF|TIFF))$\"\n",
        "r1 := RegExMatch(\"C:\\photos\\img_01.webp\", p, m1)\n",
        "r2 := RegExMatch(\"C:\\photos\\img_01.webp`r`n\", p, m2)\n",
        "r3 := RegExMatch(\"C:\\photos\\notes.txt\", p, m3)\n",
        "r4 := RegExMatch(\"C:\\photos\\jpg_without_dot\", p, m4)\n",
        "r5 := RegExMatch(\"C:\\photos\\img_01.webp`n\", p, m5)\n",
        "ExitApp\n",
        "Handler:\n",
        "return\n",
    );
    let stmts = ahk::parse_with(script, dialect::v1()).expect("parses");
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);

    assert_eq!(fake.delete_all_calls.borrow().as_slice(), &[1]);
    assert_eq!(fake.delete_calls.borrow().as_slice(), &["CustomTray"]);
    assert!(
        !fake
            .menu_bar_updates
            .borrow()
            .iter()
            .any(|(n, _)| n.eq_ignore_ascii_case("Unused")),
        "unattached menu must not trigger GUI menu bar updates"
    );

    assert_eq!(
        report.variables.get("gotstr").map(|v| v.to_text()),
        Some("hello-qpv".to_string())
    );
    assert_eq!(
        report.variables.get("gotstrlen").map(|v| v.to_text()),
        Some("hello".to_string())
    );
    assert_eq!(
        report.variables.get("gotnum").map(|v| v.to_text()),
        Some(0x12345678u32.to_string())
    );
    assert_eq!(report.variables.get("buf").map(|v| v.to_text()), Some(String::new()));

    assert_eq!(report.variables.get("r1").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(
        report.variables.get("m11").map(|v| v.to_text()),
        Some("C:\\photos\\img_01.webp".to_string())
    );
    assert_eq!(report.variables.get("m12").map(|v| v.to_text()), Some("webp".to_string()));
    assert_eq!(report.variables.get("r2").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("r3").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("r4").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("r5").map(|v| v.to_text()), Some("0".to_string()));
}

#[test]
fn v1_legacy_if_same_line_control_flow_is_case_insensitive() {
    let script = concat!(
        "f(guiName) {\n",
        "    IfEqual, guiName, PVwin, Return 0\n",
        "    out := \"\"\n",
        "    Loop, 4 {\n",
        "        IfEqual, A_Index, 2, Continue\n",
        "        IfEqual, A_Index, 4, Break\n",
        "        out .= A_Index\n",
        "    }\n",
        "    IfEqual, out, 13, Goto, Done\n",
        "    return \"bad\"\n",
        "Done:\n",
        "    return out\n",
        "}\n",
        "r1 := f(\"PVwin\")\n",
        "r2 := f(\"Other\")\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("r1").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("r2").map(|v| v.to_text()), Some("13".to_string()));
}

#[test]
fn v1_loop_files_prefix_boundary_and_deduplicated_timezone_note() {
    struct PrefixFake;
    impl ahk::desktop::Keyboard for PrefixFake {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl ahk::desktop::Pointer for PrefixFake {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl ahk::desktop::Screen for PrefixFake {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl ahk::desktop::WindowsRead for PrefixFake {}
    impl ahk::desktop::WindowsChange for PrefixFake {}
    impl ahk::desktop::Windows for PrefixFake {}
    impl ahk::desktop::Processes for PrefixFake {
        fn run(&mut self, _cmd: &str, _win: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl ahk::desktop::Files for PrefixFake {
        fn working_directory(&mut self) -> Result<String, String> {
            Ok("C:\\work\\ahk".to_string())
        }
        fn list_files(
            &mut self,
            _folder: &str,
            _pattern: &str,
            _mode: &str,
        ) -> Result<Vec<String>, String> {
            Ok(vec![
                "C:\\work\\ahk-scripts\\one.png".to_string(),
                "C:\\work\\ahk-scripts\\two.png".to_string(),
                "C:\\work\\ahk\\same.png".to_string(),
            ])
        }
        fn file_times(&mut self, _path: &str) -> Result<(i64, i64, i64), String> {
            Ok((1_700_000_000_000, 1_700_000_000_000, 1_700_000_000_000))
        }
    }
    impl ahk::desktop::Clipboard for PrefixFake {}
    impl ahk::desktop::Timers for PrefixFake {}
    impl ahk::desktop::Hotkeys for PrefixFake {}
    impl ahk::desktop::Native for PrefixFake {}
    impl ahk::desktop::Com for PrefixFake {}
    impl ahk::desktop::Sound for PrefixFake {}
    impl ahk::desktop::Machine for PrefixFake {}
    impl ahk::desktop::Dialogs for PrefixFake {}
    impl ahk::desktop::Network for PrefixFake {}
    impl ahk::desktop::Pictures for PrefixFake {}
    impl ahk::desktop::Desktop for PrefixFake {}

    struct NoTzClock;
    impl ahk::runtime::Clock for NoTzClock {
        fn now_ms(&self) -> u64 {
            0
        }
        fn sleep_ms(&mut self, _millis: u64) {}
    }

    let abs_script = concat!(
        "seen := \"\"\n",
        "Loop, Files, C:\\work\\ahk-scripts\\*.png\n",
        "    seen .= A_LoopFileFullPath \"|\"\n",
    );
    let stmts = ahk::parse_with(abs_script, dialect::v1()).expect("parses");
    let mut fake = PrefixFake;
    let mut clock = NoTzClock;
    let report = Runtime::with_clock(&mut fake, &mut clock, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("seen").map(|v| v.to_text()),
        Some(
            "C:\\work\\ahk-scripts\\one.png|C:\\work\\ahk-scripts\\two.png|C:\\work\\ahk\\same.png|"
                .to_string()
        )
    );
    let tz_notes = report
        .notes
        .iter()
        .filter(|n| n.contains("timezone"))
        .count();
    assert_eq!(tz_notes, 1, "timezone note must appear once, got {:?}", report.notes);

    // Even with a relative pattern, `ahk` must not strip from sibling `ahk-scripts`.
    let rel_script = concat!(
        "seen := \"\"\n",
        "Loop, Files, *.png\n",
        "    seen .= A_LoopFileFullPath \"|\"\n",
    );
    let stmts_rel = ahk::parse_with(rel_script, dialect::v1()).expect("parses");
    let mut fake_rel = PrefixFake;
    let mut clock_rel = NoTzClock;
    let report_rel = Runtime::with_clock(&mut fake_rel, &mut clock_rel, Duration::from_secs(5))
        .with_dialect(dialect::v1())
        .run(&stmts_rel);
    assert!(report_rel.ok, "{:?}", report_rel.error);
    assert_eq!(
        report_rel.variables.get("seen").map(|v| v.to_text()),
        Some(
            "C:\\work\\ahk-scripts\\one.png|C:\\work\\ahk-scripts\\two.png|same.png|"
                .to_string()
        )
    );
}

#[test]
fn v1_numget_and_strget_interior_reads_match_zero_alloc_path() {
    let script = concat!(
        "VarSetCapacity(buf, 64, 0)\n",
        "NumPut(0x1122334455667788, buf, 8, \"Int64\")\n",
        "StrPut(\"QPV\", &buf + 16, \"UTF-16\")\n",
        "a := NumGet(&buf + 8, 0, \"Int64\")\n",
        "b := NumGet(buf, 12, \"UInt\")\n",
        "c := NumGet(&buf + 62, 0, \"UInt\")\n",
        "s := StrGet(&buf + 16, 3, \"UTF-16\")\n",
        "z := StrGet(&buf + 16, \"UTF-16\")\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("a").map(|v| v.to_text()),
        Some(0x1122334455667788i64.to_string())
    );
    assert_eq!(
        report.variables.get("b").map(|v| v.to_text()),
        Some(0x11223344u32.to_string())
    );
    assert_eq!(report.variables.get("c").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("s").map(|v| v.to_text()), Some("QPV".to_string()));
    assert_eq!(report.variables.get("z").map(|v| v.to_text()), Some("QPV".to_string()));
}

#[test]
fn v1_object_int_vs_string_keys_match_oracle() {
    let script = concat!(
        "o := {79: \"INT79\", \"79\": \"STR79\", 0: \"INT0\", \"079\": \"STR079\", -5: \"INTM5\", 16: \"INT16\"}\n",
        "k1 := \"79\"\n",
        "k2 := \"079\"\n",
        "k3 := \"-5\"\n",
        "k4 := \"0x10\"\n",
        "k5 := \" 79 \"\n",
        "k6 := Format(\"{1:x}\", 0x79)\n",
        "k7 := \"0\"\n",
        "k8 := \"\" . 79\n",
        "o2 := {\"79\": \"only_str\"}\n",
        "oS := {}\n",
        "oS[k1] := \"via_var79\"\n",
        "oS[\"79\"] := \"via_lit79\"\n",
        "r_k1 := o[k1]\n",
        "r_k2 := o[k2]\n",
        "r_k3 := o[k3]\n",
        "r_k4 := o[k4]\n",
        "r_k5 := o[k5]\n",
        "r_k6 := o[k6]\n",
        "r_k7 := o[k7]\n",
        "r_k8 := o[k8]\n",
        "r_lit := o[\"79\"]\n",
        "r_cat := o[\"\" . 79]\n",
        "r_fn := o[Format(\"{1:x}\", 0x79)]\n",
        "r_o2 := o2[79]\n",
        "r_has_k6 := o.HasKey(k6)\n",
        "r_has_lit := o.HasKey(\"79\")\n",
        "r_has_cat := o.HasKey(\"\" . 79)\n",
        "r_s_int := oS[79]\n",
        "r_s_lit := oS[\"79\"]\n",
        "r_s_cnt := oS.Count()\n",
        "r_del := o.Delete(k6)\n",
        "r_after_del := o[79]\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    let get = |k: &str| report.variables.get(k).map(|v| v.to_text());
    assert_eq!(get("r_k1"), Some("INT79".to_string()));
    assert_eq!(get("r_k2"), Some("INT79".to_string()));
    assert_eq!(get("r_k3"), Some("INTM5".to_string()));
    assert_eq!(get("r_k4"), Some("INT16".to_string()));
    assert_eq!(get("r_k5"), Some("INT79".to_string()));
    assert_eq!(get("r_k6"), Some("INT79".to_string()));
    assert_eq!(get("r_k7"), Some("INT0".to_string()));
    assert_eq!(get("r_k8"), Some("INT79".to_string()));
    assert_eq!(get("r_lit"), Some("STR79".to_string()));
    assert_eq!(get("r_cat"), Some("STR79".to_string()));
    assert_eq!(get("r_fn"), Some("INT79".to_string()));
    assert_eq!(get("r_o2"), Some("".to_string()));
    assert_eq!(get("r_has_k6"), Some("1".to_string()));
    assert_eq!(get("r_has_lit"), Some("1".to_string()));
    assert_eq!(get("r_has_cat"), Some("1".to_string()));
    assert_eq!(get("r_s_int"), Some("via_var79".to_string()));
    assert_eq!(get("r_s_lit"), Some("via_lit79".to_string()));
    assert_eq!(get("r_s_cnt"), Some("2".to_string()));
    assert_eq!(get("r_del"), Some("INT79".to_string()));
    assert_eq!(get("r_after_del"), Some("".to_string()));
}

#[test]
fn v1_gui_new_applies_options_title_and_regread_throws_inside_try() {
    let (report, calls) = run_and_the_calls(
        "Gui, NamedG:New, +HwndhNamed +Resize, CustomTitle\n\
         Gui, NamedG:Add, ListView, vMyLV, A|B\n\
         Gui, NamedG:Show, Hide\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        calls.contains(&"gui_open NamedG CustomTitle".to_string()),
        "{calls:?}"
    );
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("gui_option resize true")),
        "{calls:?}"
    );
    let h_named = report
        .variables
        .get("hnamed")
        .map(|v| v.to_text())
        .unwrap_or_default();
    assert!(
        h_named.starts_with("0x") && h_named != "0x0",
        "expected +HwndhNamed populated, got {h_named:?}"
    );

    let reg_script = concat!(
        "k := \"HKCU\\\\Software\\\\AHK_UnitTest_Missing_RegKey\"\n",
        "RegRead, out1, %k%, V\n",
        "el_outside := ErrorLevel\n",
        "caught := \"\"\n",
        "try {\n",
        "    RegRead, out2, %k%, V\n",
        "    caught := \"no\"\n",
        "} catch e {\n",
        "    caught := e.What . \":\" . e.Message\n",
        "}\n",
    );
    let reg_report = run(reg_script);
    assert!(reg_report.ok, "{:?}", reg_report.error);
    assert_eq!(
        reg_report.variables.get("el_outside").map(|v| v.to_text()),
        Some("1".to_string())
    );
    assert_eq!(
        reg_report.variables.get("caught").map(|v| v.to_text()),
        Some("RegRead:1".to_string())
    );
}

#[test]
fn v1_drive_get_fs_alias_and_format_non_numeric_coercion() {
    let script = concat!(
        "DriveGet, fs, Fs, C:\n",
        "fmt := Format(\"{2}-{1}-{:04X}|{4:.2f}\", \"A\", \"B\", 255, \"X\")\n",
        "list1 := \"10,2,30,2\"\n",
        "Sort, list1, N U D,\n",
        "list2 := \"10,2,30,2\"\n",
        "Sort, list2, N D, U\n",
        "dt := \"20250115120000\"\n",
        "EnvAdd, dt, 5, Days\n",
        "diffDt := dt\n",
        "EnvSub, diffDt, 20250115120000, Hours\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("fmt").map(|v| v.to_text()),
        Some("B-A-0000|0.00".to_string())
    );
    assert_eq!(
        report.variables.get("list1").map(|v| v.to_text()),
        Some("2,10,30".to_string())
    );
    assert_eq!(
        report.variables.get("list2").map(|v| v.to_text()),
        Some("2,10,30".to_string())
    );
    assert_eq!(
        report.variables.get("diffdt").map(|v| v.to_text()),
        Some("120".to_string())
    );
}

#[test]
fn v1_string_get_pos_occurrence_search_and_error_level() {
    let script = concat!(
        "s := \"aXbXcXaXbXcX\"\n",
        "StringGetPos, p0, s, X\n",
        "StringGetPos, p1, s, X, L\n",
        "StringGetPos, p2, s, X, R\n",
        "StringGetPos, p3, s, X, L2\n",
        "StringGetPos, p4, s, X, R2\n",
        "StringGetPos, p5, s, X, L, 3.9\n",
        "StringGetPos, p6, s, X, R, 2\n",
        "o := \"2\"\n",
        "StringGetPos, r0, s, X, %o%\n",
        "o := \"R \"\n",
        "StringGetPos, r1, s, X, %o%\n",
        "o := \"R2x\"\n",
        "StringGetPos, r2, s, X, %o%\n",
        "f := \"FFFF\"\n",
        "StringGetPos, l2, f, FF, L2\n",
        "StringGetPos, l3, f, FF, L3\n",
        "StringGetPos, rl2, f, FF, R2\n",
        "StringGetPos, rl3, f, FF, R3\n",
        "ev := \"\"\n",
        "StringGetPos, e1, s, %ev%, R\n",
        "StringGetPos, e2, s, %ev%, L0\n",
        "el1 := ErrorLevel\n",
        "StringGetPos, e3, f, FF, L2\n",
        "el2 := ErrorLevel\n",
        "em := \"a\" . Chr(0x1F600) . \"b\"\n",
        "StringGetPos, em1, em, b\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| {
        report
            .variables
            .get(name)
            .map(|value| value.to_text())
            .unwrap_or_default()
    };
    assert_eq!(value("p0"), "1");
    assert_eq!(value("p1"), "1");
    assert_eq!(value("p2"), "11");
    assert_eq!(value("p3"), "3");
    assert_eq!(value("p4"), "9");
    assert_eq!(value("p5"), "3");
    assert_eq!(value("p6"), "9");
    assert_eq!(value("r0"), "1");
    assert_eq!(value("r1"), "-1");
    assert_eq!(value("r2"), "9");
    assert_eq!(value("l2"), "2");
    assert_eq!(value("l3"), "-1");
    assert_eq!(value("rl2"), "0");
    assert_eq!(value("rl3"), "-1");
    assert_eq!(value("e1"), "0");
    assert_eq!(value("e2"), "-1");
    assert_eq!(value("el1"), "1");
    assert_eq!(value("e3"), "2");
    assert_eq!(value("el2"), "0");
    assert_eq!(value("em1"), "3");
}

#[test]
fn v1_command_numbers_and_transform_mod_follow_the_v1() {
    let script = concat!(
        "s := \"abcdef\"\n",
        "v := SubStr(s, \"1.5e1\")\n",
        "i := InStr(\"abcabc\", \"a\", \"0\", \"1.5e1\")\n",
        "p1 := StrSplit(s, \"\", \"\", \"1.5e1\").Length()\n",
        "p2 := StrSplit(s, \"\", \"\", \"2.9\").Length()\n",
        "n := \"1.5e1\"\n",
        "StringLeft, l1, s, %n%\n",
        "n := \"2.9\"\n",
        "StringLeft, l2, s, %n%\n",
        "n := \"0x2\"\n",
        "StringLeft, l3, s, %n%\n",
        "Transform, m1, Mod, 5.5, 2\n",
        "Transform, m2, Mod, 10, 3\n",
        "Transform, m3, Mod, -5, 2.5\n",
        "Transform, m4, Mod, 10.0, 3\n",
        "Transform, m5, Mod, abc, 2.5\n",
        "Transform, m6, Mod, abc, 2\n",
        "Transform, m7, Mod, 5, 2.5\n",
        "z := 0.0 * -1\n",
        "SetFormat, Float, 0.2\n",
        "Transform, m8, Mod, 5.5, 2\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| {
        report
            .variables
            .get(name)
            .map(|value| value.to_text())
            .unwrap_or_default()
    };
    assert_eq!(value("v"), "abcdef");
    assert_eq!(value("i"), "1");
    assert_eq!(value("p1"), "1");
    assert_eq!(value("p2"), "2");
    assert_eq!(value("l1"), "a");
    assert_eq!(value("l2"), "ab");
    assert_eq!(value("l3"), "ab");
    assert_eq!(value("m1"), "1.500000");
    assert_eq!(value("m2"), "1");
    assert_eq!(value("m3"), "-0.000000");
    assert_eq!(value("m4"), "1.000000");
    assert_eq!(value("m5"), "0.000000");
    assert_eq!(value("m6"), "0");
    assert_eq!(value("m7"), "0.000000");
    assert_eq!(value("z"), "-0.000000");
    assert_eq!(value("m8"), "1.50");
}

#[test]
fn v1_transform_expressions_and_arguments_follow_the_source() {
    let script = concat!(
        "A := \"XYZ\"\n",
        "sh := 2\n",
        "x := 6\n",
        "neg := -2\n",
        "Transform, r1, Asc, A\n",
        "Transform, r2, Asc, \"A\"\n",
        "Transform, r3, Chr, 65+1\n",
        "Transform, r4, Abs, A\n",
        "Transform, r5, Abs, -5.50\n",
        "Transform, r6, Abs, \"  -5 \"\n",
        "Transform, r7, Mod, x, 4\n",
        "Transform, r8, Pow, 2, sh\n",
        "Transform, r9, Pow, 2+1, 2\n",
        "Transform, r10, Pow, neg, 3\n",
        "Transform, r11, Pow, 0, neg\n",
        "Transform, r12, Mod, 5, % 1+1\n",
        "Transform, r13, Round, 5, 1\n",
        "Transform, r14, Round, 2.55, 1\n",
        "Transform, r15, Mod, 5, \"1e1\"\n",
        "Transform, r16, Sqrt, \"4\"\n",
        "Transform, r17, BitNot, 0x100000000\n",
        "Transform, r18, BitShiftLeft, 1, 40\n",
        "Transform, r19, Mod, 5, Mod(10, 3)\n",
        "Transform, r20, Pow, Mod(10, 3), 2\n",
        "sub := \"Bogus\"\n",
        "Transform, r21, %sub%, 1\n",
        "x := \"5abc\"\n",
        "Transform, r22, Sqrt, %x%\n",
        "x := 3\n",
        "Transform, r23, Mod, 5, x - 3\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| {
        report
            .variables
            .get(name)
            .map(|value| value.to_text())
            .unwrap_or_default()
    };
    assert_eq!(value("r1"), "65");
    assert_eq!(value("r2"), "34");
    assert_eq!(value("r3"), "B");
    assert_eq!(value("r4"), "XYZ");
    assert_eq!(value("r5"), "5.50");
    assert_eq!(value("r6"), "5 ");
    assert_eq!(value("r7"), "2");
    assert_eq!(value("r8"), "4");
    assert_eq!(value("r9"), "9");
    assert_eq!(value("r10"), "-8");
    assert_eq!(value("r11"), "");
    assert_eq!(value("r12"), "1");
    assert_eq!(value("r13"), "5");
    assert_eq!(value("r14"), "2.600000");
    assert_eq!(value("r15"), "5");
    assert_eq!(value("r16"), "2.000000");
    assert_eq!(value("r17"), "-4294967297");
    assert_eq!(value("r18"), "1099511627776");
    assert_eq!(value("r19"), "0");
    assert_eq!(value("r20"), "1");
    assert_eq!(value("r21"), "");
    assert_eq!(value("r22"), "2.236068");
    assert_eq!(value("r23"), "");
}

#[test]
fn v1_transform_load_refusals_follow_the_source() {
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Mod, 5, 0"),
        "Divide by zero\n     Specifically: 0"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Mod, 5, % 0"),
        "Divide by zero\n     Specifically: 0"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Mod, 5, .0"),
        "Divide by zero\n     Specifically: .0"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Mod, 5, 0x0"),
        "Divide by zero\n     Specifically: 0x0"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Pow, -2, 3"),
        "Parameter #3 must be a positive integer in this case.\n     Specifically: -2"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Sqrt, -4"),
        "Parameter #3 must be a positive integer in this case.\n     Specifically: -4"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, BitShiftLeft, 1.5e1, 1"),
        "Parameter #3 must be an integer in this case.\n     Specifically: 1.5e1"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Chr, 300"),
        "Parameter #3 invalid.\n     Specifically: 300"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Chr, -1"),
        "Parameter #3 invalid.\n     Specifically: -1"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Chr, 1.5"),
        "Parameter #3 must be an integer in this case.\n     Specifically: 1.5"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Asc, A, B"),
        "Parameter #4 must be blank in this case.\n     Specifically: B"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Sqrt, 4, 1"),
        "Parameter #4 must be blank in this case.\n     Specifically: 1"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, Html, <a>, abc"),
        "Parameter #4 must be blank or an integer in this case.\n     Specifically: abc"
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, BitAnd, 5"),
        "Parameter #4 must be an integer in this case."
    );
    assert_eq!(
        the_refusal_of_the_load("Transform, o, BitAnd, 5, 1.5"),
        "Parameter #4 must be an integer in this case.\n     Specifically: 1.5"
    );
    for loading in [
        "Transform, o, Mod, 5, 1-1",
        "Transform, o, Mod, 5, \"0\"",
        "Transform, o, Mod, 5, abc",
        "Transform, o, Mod, 5, 1e1",
        "Transform, o, Mod, 1e1, 3",
        "Transform, o, Mod, 5abc, 3",
        "Transform, o, Pow, 0, -1",
        "Transform, o, BitAnd, 5, x",
    ] {
        assert!(
            ahk::parse_with(loading, dialect::v1()).is_ok(),
            "expected to load: {loading}"
        );
    }
}

#[test]
fn v1_instr_occurrence_right_and_zero_follow_the_v1() {
    let script = concat!(
        "out := InStr(\"aaaa\", \"aa\", 1, 0, 2) . \"|\" . InStr(\"aaaa\", \"aa\", 1, 0, 3)\n",
        "out .= \"|\" . InStr(\"aaaa\", \"aa\", 1, -1, 2) . \"|\" . InStr(\"aaaa\", \"aa\", 1, 1, \"2abc\")\n",
        "out .= \"|\" . InStr(\"abcabc\", \"a\", 1, 1, 0) . \"|\" . InStr(\"abcabc\", \"a\", 1, 1, -1)\n",
        "e := \"\"\n",
        "out .= \"|\" . InStr(\"abc\", e, 1, 0, 2) . \"|\" . InStr(\"abc\", e, 1, 1, 0)\n",
        "out .= \"|\" . InStr(\"abc\", e, 1, -1, 1) . \"|\" . InStr(\"abc\", e, 1, 2, 1)\n",
        "out .= \"|\" . InStr(\"abc\", e, 1, 5, 1) . \"|\" . InStr(\"abc\", e, 1, -4, 1)\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("1|0|0|3|0|0|4|0|3|2|0|0".to_string())
    );
}

#[test]
fn v1_empty_needle_replace_and_negative_left_count_follow_the_v1() {
    let script = concat!(
        "e := \"\"\n",
        "s := \"abcabc\"\n",
        "r := StrReplace(s, e, \"Y\", n)\n",
        "StringReplace, c, s, %e%, Z, All\n",
        "StringLeft, l1, s, -1\n",
        "StringLeft, l2, s, 2\n",
        "StringRight, r2, s, -1\n",
        "out := r . \"|\" . n . \"|\" . c . \"|\" . l1 . \"|\" . l2 . \"|\" . r2\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("abcabc|0|abcabc||ab|".to_string())
    );
}

#[test]
fn v1_splitpath_cuts_dotfiles_urls_and_shares_like_the_v1() {
    let script = concat!(
        "bs := Chr(92)\n",
        "colon := Chr(58)\n",
        "p1 := \".bashrc\"\n",
        "SplitPath, p1, a1, b1, c1, d1, e1\n",
        "p2 := \"file.\"\n",
        "SplitPath, p2, a2, b2, c2, d2, e2\n",
        "p3 := \"C\" . colon . \"Some File.txt\"\n",
        "SplitPath, p3, a3, b3, c3, d3, e3\n",
        "p4 := \"http://domain.com/dir/file.txt\"\n",
        "SplitPath, p4, a4, b4, c4, d4, e4\n",
        "p5 := \"http://domain.com/\"\n",
        "SplitPath, p5, a5, b5, c5, d5, e5\n",
        "p6 := \"  C\" . colon . bs . \"x\" . bs . \"y.txt\"\n",
        "SplitPath, p6, a6, b6, c6, d6, e6\n",
        "p7 := \"..\"\n",
        "SplitPath, p7, a7, b7, c7, d7, e7\n",
        "out := a1 \",\" b1 \",\" c1 \",\" d1 \",\" e1\n",
        "out .= \"|\" . a2 \",\" c2 \",\" d2\n",
        "out .= \"|\" . a3 \",\" b3 \",\" c3 \",\" d3 \",\" e3\n",
        "out .= \"|\" . a4 \",\" b4 \",\" c4 \",\" d4 \",\" e4\n",
        "out .= \"|\" . a5 \",\" b5 \",\" c5 \",\" d5 \",\" e5\n",
        "out .= \"|\" . a6 \",\" b6 \",\" c6 \",\" d6 \",\" e6\n",
        "out .= \"|\" . a7 \",\" b7 \",\" c7 \",\" d7 \",\" e7\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    let expected = ".bashrc,,bashrc,,|file.,,file|Some File.txt,C@,txt,Some File,C@|file.txt,http://domain.com/dir,txt,file,http://domain.com|,http://domain.com,,,http://domain.com|y.txt,  C@~x,txt,y,C@|..,,,.,".replace('@', ":").replace('~', "\\");
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some(expected)
    );
}

#[test]
fn v1_env_arithmetic_keeps_the_fraction_and_the_types_of_the_v1() {
    let script = concat!(
        "m := 5\n",
        "EnvMult, m, 2.5\n",
        "a := 5\n",
        "EnvMult, a, 2\n",
        "b := 5.5\n",
        "EnvMult, b, 2\n",
        "c := 5\n",
        "EnvMult, c, \"2.5\"\n",
        "d := 7\n",
        "EnvDiv, d, 2\n",
        "e := 7\n",
        "EnvDiv, e, 2.5\n",
        "f := 5.5\n",
        "EnvDiv, f, 2.5\n",
        "g := 5\n",
        "EnvMult, g, 0.5\n",
        "h := 5\n",
        "EnvMult, h, \"2abc\"\n",
        "i := 5\n",
        "EnvMult, i, \"2.5abc\"\n",
        "j := 5\n",
        "EnvMult, j, \"1e1\"\n",
        "k := 5\n",
        "EnvMult, k, \"1.5e1\"\n",
        "l := 5\n",
        "EnvAdd, l, \"2.5abc\"\n",
        "r := \"5.5\"\n",
        "s := 2\n",
        "EnvMult, r, s\n",
        "u := 5\n",
        "EnvMult, u, \"0x10\"\n",
        "out := m \"|\" a \"|\" b \"|\" c \"|\" d \"|\" e \"|\" f \"|\" g \"|\" h \"|\" i \"|\" j \"|\" k \"|\" l \"|\" r \"|\" u\n",
    );
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some(
            "12.500000|10|11.000000|12.500000|3|2.800000|2.200000|2.500000|10|12.500000|5|75.000000|7.500000|11.000000|80"
                .to_string()
        )
    );
}

#[test]
fn v1_envdiv_load_refusal_follows_the_source() {
    assert_eq!(
        the_refusal_of_the_load("EnvDiv, x, 0"),
        "Divide by zero\n     Specifically: 0"
    );
    assert_eq!(
        the_refusal_of_the_load("EnvDiv, x, 0.0"),
        "Divide by zero\n     Specifically: 0.0"
    );
    assert_eq!(
        the_refusal_of_the_load("EnvDiv, x, 0x0"),
        "Divide by zero\n     Specifically: 0x0"
    );
    assert_eq!(
        the_refusal_of_the_load("EnvDiv, x, % 0"),
        "Divide by zero\n     Specifically: 0"
    );
    for loading in [
        "EnvDiv, x, 0abc",
        "EnvDiv, x, 1-1",
        "EnvDiv, x, \"0\"",
        "EnvDiv, x, abc",
        "EnvDiv, x, % 0abc",
    ] {
        assert!(
            ahk::parse_with(loading, dialect::v1()).is_ok(),
            "expected to load: {loading}"
        );
    }
}

#[test]
fn v1_sort_options_qsort_and_unique_follow_the_v1() {
    let script = [
        "out := \"\"",
        "Record(label, text, el) {",
        "    global out",
        "    StringReplace, shown, text, `n, |, All",
        "    StringReplace, shown, shown, `r, <CR>, All",
        "    out := out . label . \"=[\" . shown . \"];EL=\" . el . \"`n\"",
        "}",
        "v = b`na`nC",
        "ErrorLevel = 55",
        "Sort, v",
        "Record(\"default\", v, ErrorLevel)",
        "v = b|a|C|B|A",
        "ErrorLevel = 55",
        "Sort, v, D|",
        "Record(\"ci\", v, ErrorLevel)",
        "v = b|a|C|B|A",
        "ErrorLevel = 55",
        "Sort, v, D|C",
        "Record(\"case\", v, ErrorLevel)",
        "v = b|a|C|B|A",
        "ErrorLevel = 55",
        "Sort, v, D|R",
        "Record(\"reverse\", v, ErrorLevel)",
        "v = b|a|C|B|A",
        "ErrorLevel = 55",
        "Sort, v, D|RC",
        "Record(\"reverse_case\", v, ErrorLevel)",
        "v = b|a|C|B|A",
        "ErrorLevel = 55",
        "Sort, v, D|CL",
        "Record(\"locale\", v, ErrorLevel)",
        "v = 10|2|1|20|3",
        "ErrorLevel = 55",
        "Sort, v, D|N",
        "Record(\"numeric\", v, ErrorLevel)",
        "v = 10|2|1|20|3",
        "ErrorLevel = 55",
        "Sort, v, D|NR",
        "Record(\"numeric_reverse\", v, ErrorLevel)",
        "v = a10|b2|c1|d20",
        "ErrorLevel = 55",
        "Sort, v, D|P2N",
        "Record(\"column_numeric\", v, ErrorLevel)",
        "v = a10|b2|c1|d20",
        "ErrorLevel = 55",
        "Sort, v, D|P3",
        "Record(\"column_text\", v, ErrorLevel)",
        "v = dir\\b.txt|other\\a.txt|z\\c.txt",
        "ErrorLevel = 55",
        "Sort, v, D|\\",
        "Record(\"naked\", v, ErrorLevel)",
        "v = b|a|b|a|b",
        "ErrorLevel = 55",
        "Sort, v, D|U",
        "Record(\"unique\", v, ErrorLevel)",
        "v = a|b|c",
        "ErrorLevel = 55",
        "Sort, v, D|U",
        "Record(\"unique_none\", v, ErrorLevel)",
        "v = a",
        "ErrorLevel = 55",
        "Sort, v, D|U",
        "Record(\"unique_one\", v, ErrorLevel)",
        "v =",
        "ErrorLevel = 55",
        "Sort, v, D|U",
        "Record(\"unique_empty\", v, ErrorLevel)",
        "v = b|a",
        "ErrorLevel = 55",
        "Sort, v, D|U",
        "Record(\"unique_after_other\", v, ErrorLevel)",
        "v = b`na`n",
        "ErrorLevel = 55",
        "Sort, v",
        "Record(\"trailing\", v, ErrorLevel)",
        "v = b`na`n",
        "ErrorLevel = 55",
        "Sort, v, Z",
        "Record(\"z_option\", v, ErrorLevel)",
        "v = B`r`nA`r`nB`r`nA",
        "ErrorLevel = 55",
        "Sort, v, U",
        "Record(\"crlf_unique\", v, ErrorLevel)",
        "v = 5x`n3a`n5y`n3b`n5z`n3c`n5w`n3d`n5v`n3e`n5u`n3f",
        "ErrorLevel = 55",
        "Sort, v, N",
        "Record(\"qsort_n\", v, ErrorLevel)",
        "v = 5x`n3a`n5y`n3b`n5z`n3c`n5w`n3d`n5v`n3e`n5u`n3f",
        "ErrorLevel = 55",
        "Sort, v, NR",
        "Record(\"qsort_nr\", v, ErrorLevel)",
        "v = x1|y1|b2|a2|x1",
        "ErrorLevel = 55",
        "Sort, v, D|P2U",
        "Record(\"column_unique\", v, ErrorLevel)",
        "v = dir\\b.txt|other\\b.txt|z\\a.txt",
        "ErrorLevel = 55",
        "Sort, v, D|\\U",
        "Record(\"naked_unique\", v, ErrorLevel)",
        "v = 1.5|1.50|1e0|2|2.0|3",
        "ErrorLevel = 55",
        "Sort, v, D|NU",
        "Record(\"numeric_unique\", v, ErrorLevel)",
        "v = 1.5|1.50|1e0|2|2.0|3",
        "ErrorLevel = 55",
        "Sort, v, D|NUP2",
        "Record(\"numeric_column_unique\", v, ErrorLevel)",
        "v = b3|a1|c2",
        "ErrorLevel = 55",
        "Sort, v, D|P0",
        "Record(\"p0\", v, ErrorLevel)",
        "v = b3|a1|c2",
        "ErrorLevel = 55",
        "Sort, v, D|P-1",
        "Record(\"pminus1\", v, ErrorLevel)",
        "v = a|b|c",
        "ErrorLevel = 55",
        "Sort, v, D|P2",
        "Record(\"p_short\", v, ErrorLevel)",
        "v = b2|a1|b1|a2",
        "ErrorLevel = 55",
        "Sort, v, D|P2U",
        "Record(\"p_unique_rule\", v, ErrorLevel)",
        "v =",
        "ErrorLevel = 55",
        "Sort, v",
        "Record(\"empty_no_u\", v, ErrorLevel)",
        "v = `na`n`n",
        "ErrorLevel = 55",
        "Sort, v, Z",
        "Record(\"blanks\", v, ErrorLevel)",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    let expected = [
        "default=[a|b|C];EL=55",
        "ci=[a|A|B|b|C];EL=55",
        "case=[A|B|C|a|b];EL=55",
        "reverse=[C|B|b|A|a];EL=55",
        "reverse_case=[b|a|C|B|A];EL=55",
        "locale=[a|A|B|b|C];EL=55",
        "numeric=[1|2|3|10|20];EL=55",
        "numeric_reverse=[20|10|3|2|1];EL=55",
        "column_numeric=[c1|b2|a10|d20];EL=55",
        "column_text=[b2|c1|d20|a10];EL=55",
        "naked=[other\\a.txt|dir\\b.txt|z\\c.txt];EL=55",
        "unique=[a|b];EL=3",
        "unique_none=[a|b|c];EL=0",
        "unique_one=[a];EL=0",
        "unique_empty=[];EL=0",
        "unique_after_other=[a|b];EL=0",
        "trailing=[a|b|];EL=55",
        "z_option=[|a|b];EL=55",
        "crlf_unique=[A<CR>|B];EL=2",
        "qsort_n=[3f|3a|3d|3b|3c|3e|5y|5v|5w|5z|5u|5x];EL=55",
        "qsort_nr=[5x|5u|5y|5v|5z|5w|3d|3b|3e|3a|3f|3c];EL=55",
        "column_unique=[y1|x1|a2|b2];EL=1",
        "naked_unique=[z\\a.txt|other\\b.txt|dir\\b.txt];EL=0",
        "numeric_unique=[1e0|1.50|2.0|3];EL=2",
        "numeric_column_unique=[2.0|1e0|2|3|1.50|1.5];EL=0",
        "p0=[a1|b3|c2];EL=55",
        "pminus1=[a1|b3|c2];EL=55",
        "p_short=[b|c|a];EL=55",
        "p_unique_rule=[a1|b1|a2|b2];EL=0",
        "empty_no_u=[];EL=55",
        "blanks=[|||a];EL=55",
    ]
    .join("\n");
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some(expected + "\n")
    );
}

#[test]
fn v1_sort_callback_random_and_the_random_command_follow_the_v1() {
    let script = [
        "out := \"\"",
        "CmpCase(a, b) {",
        "    if (a < b)",
        "        return -1",
        "    if (a > b)",
        "        return 1",
        "    return 0",
        "}",
        "CmpLength(a, b) {",
        "    return StrLen(a) - StrLen(b)",
        "}",
        "CmpOffset(a, b, off) {",
        "    global SeenOffsets",
        "    SeenOffsets = %SeenOffsets%[%off%]",
        "    return StrLen(a) - StrLen(b)",
        "}",
        "CmpEmpty(a, b) {",
        "    return \"\"",
        "}",
        "CmpText(a, b) {",
        "    if (a < b)",
        "        return \"1\"",
        "    if (a > b)",
        "        return \"-1\"",
        "    return \"0\"",
        "}",
        "CmpFloat(a, b) {",
        "    if (a < b)",
        "        return 0.9",
        "    if (a > b)",
        "        return -0.9",
        "    return 0.0",
        "}",
        "OneParam(a) {",
        "    return 0",
        "}",
        "FourParams(a, b, c, d) {",
        "    return 0",
        "}",
        "ByRefFirst(ByRef a, b) {",
        "    return 0",
        "}",
        "ByRefSecond(a, ByRef b) {",
        "    return 0",
        "}",
        "Record(label, text, el) {",
        "    global out",
        "    global SeenOffsets",
        "    StringReplace, shown, text, `n, |, All",
        "    StringReplace, shown, shown, `r, <CR>, All",
        "    out := out . label . \"=[\" . shown . \"];EL=\" . el . \";Off=\" . SeenOffsets . \"`n\"",
        "    SeenOffsets =",
        "}",
        "v = b|a|c|d",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpCase",
        "Record(\"udf\", v, ErrorLevel)",
        "v = long|aa|b|cccc|dd",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpLength",
        "Record(\"udf_length\", v, ErrorLevel)",
        "v = long|aa|b|cccc|dd",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpOffset",
        "Record(\"udf_offset\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F NoSuch",
        "Record(\"udf_missing\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F StrLen",
        "Record(\"udf_builtin\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F OneParam",
        "Record(\"udf_bad1\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F FourParams",
        "Record(\"udf_bad4\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F ByRefFirst",
        "Record(\"udf_byref1\", v, ErrorLevel)",
        "v = b|a|c",
        "ErrorLevel = 55",
        "Sort, v, D|F ByRefSecond",
        "Record(\"udf_byref2\", v, ErrorLevel)",
        "v = b|a|b|a",
        "ErrorLevel = 55",
        "Sort, v, D|U F NoSuch",
        "Record(\"unique_then_badf\", v, ErrorLevel)",
        "v = b|a|b|a",
        "ErrorLevel = 55",
        "Sort, v, D|F NoSuch U",
        "Record(\"badf_then_unique\", v, ErrorLevel)",
        "v = b|a|x|a",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpLength U",
        "Record(\"udf_unique\", v, ErrorLevel)",
        "v = b|a|c|d",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpEmpty",
        "Record(\"udf_empty\", v, ErrorLevel)",
        "v = b|a|c|d",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpText",
        "Record(\"udf_text\", v, ErrorLevel)",
        "v = b|a|c|d",
        "ErrorLevel = 55",
        "Sort, v, D|F CmpFloat",
        "Record(\"udf_float\", v, ErrorLevel)",
        "v = c|a|b|d|e|c|a|b|d|e|x|y",
        "Random, , 12345",
        "ErrorLevel = 55",
        "Sort, v, D|Random",
        "Record(\"random_seed\", v, ErrorLevel)",
        "v = c|a|b|d|e|c|a|b|d|e|x|y",
        "Random, , 12345",
        "ErrorLevel = 55",
        "Sort, v, D|Random F CmpCase",
        "Record(\"random_vs_udf\", v, ErrorLevel)",
        "v = c|a|b|d|e|c|a|b|d|e|x|y",
        "ErrorLevel = 55",
        "Random, , 12345",
        "ErrorLevel = 55",
        "Sort, v, D|Random U",
        "Record(\"random_unique\", v, ErrorLevel)",
        "Random, , 12345",
        "Random, a, 0, 1000000",
        "Random, b, 0, 1000000",
        "Random, c, 0, 1000000",
        "Random, y, 0.0, 1.0",
        "Random, z, -100, -50",
        "Random, , 12345",
        "Random, f, % 0.0, % 1.0",
        "Random, , 12345",
        "v0 := 0.0",
        "v1 := 1.0",
        "Random, g, %v0%, %v1%",
        "out := out . \"random=\" . a . \"|\" . b . \"|\" . c . \"|\" . y . \"|\" . z . \"|\" . f . \"|\" . g . \"`n\"",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    let expected = [
        "udf=[a|b|c|d];EL=55;Off=",
        "udf_length=[b|aa|dd|cccc|long];EL=55;Off=",
        "udf_offset=[b|aa|dd|cccc|long];EL=55;Off=[-5][-8][-10][-15][10][7][5][10][7][3]",
        "udf_missing=[b|a|c];EL=55;Off=",
        "udf_builtin=[b|a|c];EL=55;Off=",
        "udf_bad1=[b|a|c];EL=55;Off=",
        "udf_bad4=[b|a|c];EL=55;Off=",
        "udf_byref1=[b|a|c];EL=55;Off=",
        "udf_byref2=[b|a|c];EL=55;Off=",
        "unique_then_badf=[b|a|b|a];EL=0;Off=",
        "badf_then_unique=[b|a|b|a];EL=55;Off=",
        "udf_unique=[a|x|a|b];EL=0;Off=",
        "udf_empty=[a|c|d|b];EL=55;Off=",
        "udf_text=[d|c|b|a];EL=55;Off=",
        "udf_float=[a|c|d|b];EL=55;Off=",
        "random_seed=[c|d|e|a|b|e|d|x|b|a|c|y];EL=55;Off=",
        "random_vs_udf=[a|a|b|b|c|c|d|d|e|e|x|y];EL=55;Off=",
        "random_unique=[c|d|e|a|b|e|d|x|b|a|c|y];EL=0;Off=",
        "random=666698|181558|821327|0.130707|-97|0.929616|0.929616",
    ]
    .join("\n");
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some(expected + "\n")
    );
}

#[test]
fn v1_auto_trim_trims_spaces_and_tabs_only() {
    let script = [
        "sp := Chr(32) . Chr(32) . Chr(9)",
        "out := \"\"",
        "AutoTrim, Off",
        "e = %sp%w%sp%",
        "StringLen, le, e",
        "StringReplace, es, e, %A_Tab%, <T>, All",
        "StringReplace, es, es, %A_Space%, <S>, All",
        "out .= \"le=\" . le . \" e=[\" . es . \"]`n\"",
        "f = %sp%w%sp%",
        "AutoTrim, On",
        "g = %sp%w%sp%",
        "StringLen, lg, g",
        "StringReplace, gs, g, %A_Tab%, <T>, All",
        "StringReplace, gs, gs, %A_Space%, <S>, All",
        "out .= \"lg=\" . lg . \" g=[\" . gs . \"]`n\"",
        "h = x%sp%",
        "StringLen, lh, h",
        "out .= \"lh=\" . lh . \"`n\"",
        "AutoTrim, Off",
        "i = x%sp%",
        "StringLen, li, i",
        "out .= \"li=\" . li . \"`n\"",
        "j = b`na`n%sp%z",
        "StringLen, lj, j",
        "out .= \"lj=\" . lj . \"`n\"",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("le=7 e=[<S><S><T>w<S><S><T>]\nlg=1 g=[w]\nlh=1\nli=4\nlj=8\n".to_string())
    );
}

#[test]
fn v1_string_replace_error_level_and_title_case_follow_the_source() {
    let script = [
        "StringCaseSense, Off",
        "r := \"aXbXcX\"",
        "out := \"\"",
        "ErrorLevel = 55",
        "StringReplace, a1, r, X, Y",
        "out .= a1 . \";\" . ErrorLevel . \"|\"",
        "ErrorLevel = 55",
        "StringReplace, a2, r, q, Y, All",
        "out .= a2 . \";\" . ErrorLevel . \"|\"",
        "ErrorLevel = 55",
        "StringReplace, a3, r, X, Y, UseErrorLevel",
        "out .= a3 . \";\" . ErrorLevel . \"|\"",
        "ErrorLevel = 55",
        "StringReplace, a4, r, q, Y, UseErrorLevel",
        "out .= a4 . \";\" . ErrorLevel . \"|\"",
        "StringCaseSense, On",
        "ErrorLevel = 55",
        "StringReplace, a5, r, x, Y, All",
        "out .= a5 . \";\" . ErrorLevel . \"|\"",
        "StringCaseSense, Off",
        "s := Chr(233) . \"x\" . Chr(201) . \"Y\"",
        "StringUpper, u1, s, T",
        "StringLower, u2, s, T",
        "out .= Asc(u1) . \",\" . Asc(SubStr(u1,2,1)) . \",\" . Asc(SubStr(u1,3,1)) . \",\" . Asc(SubStr(u1,4,1)) . \"|\"",
        "out .= Asc(u2) . \",\" . Asc(SubStr(u2,2,1)) . \",\" . Asc(SubStr(u2,3,1)) . \",\" . Asc(SubStr(u2,4,1))",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("aYbXcX;0|aXbXcX;1|aYbYcY;3|aXbXcX;0|aXbXcX;1|201,120,233,121|201,120,233,121".to_string())
    );
}

#[test]
fn v1_if_is_types_follow_the_source() {
    let script = [
        "r := \"\"",
        "s := \"1.5e2\"",
        "if s is float",
        "    r .= \"F\"",
        "if s is number",
        "    r .= \"N\"",
        "if s is integer",
        "    r .= \"I\"",
        "e := Chr(233)",
        "if e is alpha",
        "    r .= \"A\"",
        "if e is not alpha",
        "    r .= \"-\"",
        "StringCaseSense, Locale",
        "if e is alpha",
        "    r .= \"L\"",
        "if e is lower",
        "    r .= \"l\"",
        "StringCaseSense, Off",
        "if \"5.\" is float",
        "    r .= \"P\"",
        "if \" 5 \" is integer",
        "    r .= \"S\"",
        "if \"5 6\" is number",
        "    r .= \"X\"",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("r").map(|value| value.to_text()),
        Some("FN-LlPSX".to_string())
    );
}

#[test]
fn v1_object_methods_wrappers_isfunc_and_identity_follow_the_source() {
    let script = [
        "F0() {",
        "    return 1",
        "}",
        "F1(a) {",
        "    return a",
        "}",
        "F2(a, b := 2) {",
        "    return a",
        "}",
        "F3(a, b, c) {",
        "    return a",
        "}",
        "V(a, rest*) {",
        "    return a",
        "}",
        "out := \"\"",
        "o := Object()",
        "o[\"a\"] := 1",
        "out .= \"ins=\" o.Insert(\"x\", \"y\") \"|\" o.x \"|\" o.Count() \"|\" o.GetCapacity() \"|\"",
        "c := o.Clone()",
        "out .= \"cc=\" c.GetCapacity() \"|\" (c = o) \"|\"",
        "n := Object()",
        "n[10] := \"ten\"",
        "n[20] := \"twenty\"",
        "n.InsertAt(15, \"fifteen\")",
        "out .= \"n=\" n.MinIndex() \"|\" n.MaxIndex() \"|\" n.Length() \"|\" n.Count() \"|\" n[15] \"|\" n[21] \"|\" n[31] \"|\"",
        "out .= \"rm=\" n.RemoveAt(20) \"|\" n.MaxIndex() \"|\" n.HasKey(20) \"|\" n.HasKey(21) \"|\"",
        "p := Object()",
        "out .= \"push=\" p.Push(\"a\", \"b\") \"|\" p.MaxIndex() \"|\" p.Pop() \"|\" p.MaxIndex() \"|\"",
        "arr := [10, 20, 30]",
        "out .= \"arr=\" arr.Push(40, 50) \"|\" arr.GetCapacity() \"|\" arr.Insert(5, 99) \"|\" arr.MaxIndex() \"|\"",
        "out .= \"wrap=\" ObjHasKey(o, \"x\") \"|\" ObjGetCapacity(o) \"|\"",
        "out .= \"isf=\" IsFunc(Func(\"F0\")) \"|\" IsFunc(\"F0\") \"|\" IsFunc(\"F1\") \"|\" IsFunc(\"F2\") \"|\" IsFunc(\"F3\") \"|\" IsFunc(\"V\") \"|\" IsFunc(\"StrLen\") \"|\" IsFunc(\"MsgBox\") \"|\"",
        "a := Object()",
        "b := Object()",
        "same := a",
        "out .= \"id=\" (a = a) \"|\" (a = b) \"|\" (a = same) \"|\" (a != b) \"|\" (a = \"\") \"|\"",
    ]
    .join("\n");
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("ins=1|y|2|4|cc=2|0|n=10|21|21|3|fifteen|twenty||rm=|20|1|0|push=2|2|b|1|arr=5|5|1|6|wrap=1|4|isf=1|1|2|2|4|2|2|0|id=1|0|1|1|0|".to_string())
    );
}

#[test]
fn v1_regex_runtime_follows_the_output_variables_errorlevel_modes_replacements_and_options() {
    // Measured on the binary of v1.1.37.02: the probe scripts/v1-probes/probe-regex.ahk
    // answers every line below, and scripts/v1-probes.ps1 probe-regex holds the
    // tree to the same answer.
    let report = run(
        r###"out := ""

; The default output variable and the subpattern variables.
m := "oldm", m1 := "oldm1", m2 := "oldm2"
p := RegExMatch("abc123def", "(\d+)([a-z]*)", m)
out .= "default=" p "|" m "|" m1 "|" m2 "`n"
x := "oldx", x1 := "oldx1", xnum := "oldnum"
p := RegExMatch("abc123def", "(?<num>\d+)", x)
out .= "named=" p "|" x "|" x1 "|" xnum "`n"
x := "oldx", x1 := "oldx1", xnum := "oldnum"
p := RegExMatch("abc", "(zz)(?<num>\d+)", x)
out .= "nomatch=" p "|" x "|[" x1 "]|[" x2 "]|[" xnum "]`n"

; The compile errors and the ErrorLevel.
x := "oldx", x1 := "oldx1", ErrorLevel := 55
p := RegExMatch("abc", "(", x)
out .= "compile=" p "|" x "|" x1 "|" ErrorLevel "|" StrLen(p) "`n"
ErrorLevel := 55
p := RegExMatch("abc", "b")
out .= "el_match=" p "|" ErrorLevel "`n"
ErrorLevel := 55
p := RegExMatch("abc", "zz")
out .= "el_nomatch=" p "|" ErrorLevel "`n"
ErrorLevel := 55
try {
    r := RegExMatch("abc", "(", x)
    out .= "try_match=notthrown`n"
} catch e {
    out .= "try_match=caught|" e.What "|" e.Message "|" e.Extra "|" ErrorLevel "`n"
}
cnt := "oldcnt", ErrorLevel := 55
r := RegExReplace("abc", "(", "X", cnt)
out .= "repl_compile=" r "|" StrLen(r) "|" cnt "|" ErrorLevel "`n"
cnt := "oldcnt", ErrorLevel := 55
try {
    r := RegExReplace("abc", "(", "X", cnt)
    out .= "try_replace=notthrown`n"
} catch e {
    out .= "try_replace=caught|" e.What "|" e.Message "|" ErrorLevel "|" cnt "`n"
}

; The `P)` mode.
pp := "", ppPos1 := "", ppLen1 := "", ppPos2 := "", ppLen2 := ""
p := RegExMatch("abc123def", "P)(\d+)([a-z]*)", pp)
out .= "p_mode=" p "|" pp "|" ppPos1 "|" ppLen1 "|" ppPos2 "|" ppLen2 "`n"
pp := "", pp1 := "old1", ppnum := "oldnum", ppPos1 := "oldPos1"
p := RegExMatch("abc123def", "P)(?<num>\d+)", pp)
out .= "p_named=" p "|" pp "|" pp1 "|" ppnum "|" ppPos1 "|" ppPosnum "|" ppLennum "`n"
pp := "oldpp", ppPos1 := "oldpos", ppLen1 := "oldlen"
p := RegExMatch("abc", "P)(zz)(\d+)", pp)
out .= "p_nomatch=" p "|" pp "|" ppPos1 "|" ppLen1 "`n"
pp := "", ppPos1 := "old", ppLen1 := "old"
p := RegExMatch("abc123def", "P)(\d+)", pp, 5)
out .= "p_start=" p "|" pp "|" ppPos1 "|" ppLen1 "`n"
pp := "", pp1 := "old1", ppPos1 := "oldPos1", ErrorLevel := 55
p := RegExMatch("abc", "P)" . Chr(0xD83D) . "(a)", pp)
out .= "p_high_surrogate=" p "|" pp "|" ppPos1 "|" ppLen1 "|" ErrorLevel "`n"

; The `O)` mode.
om := ""
p := RegExMatch("abc123def", "O)(\d+)([a-z]*)", om)
out .= "o_mode=" p "|" IsObject(om) "|" om.Value() "|" om.Value(1) "|" om.Value(2) "|" om.Pos "|" om.Len "|" om.Pos(1) "|" om.Len(1) "|" om.Count() "|" om[0] "|" om.__Class "`n"
p := RegExMatch("abc123def", "O)(?<num>\d+)", on)
out .= "o_named=" p "|" IsObject(on) "|" on.Value("num") "|" on.Name(1) "|" on.Value(1) "|" on.Pos("num") "|" on["num"] "`n"
on := "old"
p := RegExMatch("abc", "O)(zz)", on)
out .= "o_nomatch=" p "|" IsObject(on) "|" on "|" ErrorLevel "`n"
on := "old", ErrorLevel := 55
p := RegExMatch("abc", "O)(", on)
out .= "o_compile=" p "|" IsObject(on) "|" on "|" ErrorLevel "`n"
om := ""
p := RegExMatch("abc", "O)(x)?(a)", om)
out .= "o_optional=" p "|" om.Count() "|[" om.Value(1) "]|" om.Pos(1) "|" om.Len(1) "|" om.Value(2) "|" om.Pos(2) "`n"
om := ""
p := RegExMatch("abc", "O)(?<n>b)", om)
out .= "o_members=" IsObject(om.base) "|" om.base "|" IsObject(om.prototype) "|" om.HasKey("__Class") "`n"

; The duplicate names of the `J)` option.
j := "", jn := "oldn", j1 := "old1"
p := RegExMatch("a", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_a=" p "|" j "|" jn "|" j1 "`n"
j := "", jn := "oldn", j1 := "old1"
p := RegExMatch("b", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_b=" p "|" j "|" jn "|" j1 "`n"
j := "", jn := "oldn"
p := RegExMatch("x", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_none=" p "|" j "|[" jn "]`n"
pp := "", ppPosn := "oldp", ppLenn := "oldl"
p := RegExMatch("a", "PJ)(?<n>a)|(?<n>b)", pp)
out .= "j_p_a=" p "|" pp "|" ppPosn "|" ppLenn "`n"
pp := "", ppPosn := "oldp", ppLenn := "oldl"
p := RegExMatch("b", "PJ)(?<n>a)|(?<n>b)", pp)
out .= "j_p_b=" p "|" pp "|" ppPosn "|" ppLenn "`n"

; The replacements.
r := RegExReplace("ab", "(a)", "\1")
out .= "repl_backslash=" r "`n"
r := RegExReplace("ab", "(a)", "\\1")
out .= "repl_two_backslash=" r "`n"
r := RegExReplace("abcdefghijklmnop", "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)(l)(m)(n)(o)", "$15")
out .= "repl_digit=" r "`n"
r := RegExReplace("abc", "(a)(b)", "$0|$2$1|${1}|${1.0}|${1.5}|${01}|$01|$$|$")
out .= "repl_refs=" r "`n"
r := RegExReplace("hello world", "(\w+) (\w+)", "$U1 $L2 $T1$T2")
out .= "repl_case=" r "`n"
r := RegExReplace("abc", "(a)", "[${99}][$x][${}][${abc]")
out .= "repl_bad=" r "`n"
r := RegExReplace("abc", "(a)", "$U$")
out .= "repl_u_dollar=" r "`n"
r := RegExReplace("abc", "(a)", "${1e3}")
out .= "repl_exp=" r "`n"
r := RegExReplace("abc", "(a)", "${0x5}")
out .= "repl_hex=" r "`n"
r := RegExReplace("abc", "(a)", "${ 1 }")
out .= "repl_space=" r "`n"
r := RegExReplace("abc", "(a)", "$U{zz}")
out .= "repl_missing_name=" r "`n"
r := RegExReplace("abc", "(a)", "${123456789012345678901234567890123}")
out .= "repl_long=" r "`n"
ErrorLevel := 55, cnt := "old"
r := RegExReplace("abc", "z", "X", cnt)
out .= "repl_nomatch=" r "|" cnt "|" ErrorLevel "`n"

; The replacements of an empty match.
r := RegExReplace("ABC", "Z*|A", "x")
out .= "repl_empty_alt=" r "`n"
r := RegExReplace("xy", "x?", "z")
out .= "repl_empty_greedy=" r "`n"
r := RegExReplace("abc", "x*", "-", c1, 2)
out .= "repl_empty_limit=" r "|" c1 "`n"
r := RegExReplace("aa", "a*?", "X")
out .= "repl_empty_lazy=" r "`n"
r := RegExReplace("ab", "(a)?", "X")
out .= "repl_empty_opt=" r "`n"

; The newline options and the invalid option letter.
r1 := RegExReplace("a`nb", "m)^b", "X")
r2 := RegExReplace("a`r`nb", "m)^b", "X")
r3 := RegExReplace("a`nb", "m`n)^b", "X")
r4 := RegExReplace("a`r`nb", "m`r`n)^b", "X")
r5 := RegExReplace("a`rb", "m`r)^b", "X")
r6 := RegExReplace("a`r`nb", "m`a)^b", "X")
r7 := RegExReplace("a`nb", "`nm)^b", "X")
out .= "newline=" (r1 = "a`nb") "|" (r2 = "a`r`nX") "|" (r3 = "a`nX") "|" (r4 = "a`r`nX") "|" (r5 = "a`rX") "|" (r6 = "a`r`nX") "|" (r7 = "a`nX") "`n"
ErrorLevel := 0
p := RegExMatch("ABC", "-i)abc")
out .= "option_dash=" p "|" ErrorLevel "`n"
ErrorLevel := 0
p := RegExMatch("abc", "i)abc")
out .= "option_i=" p "|" ErrorLevel "`n"

; The StartingPos below zero and the StartingPos of zero.
x := "", ErrorLevel := 0
p := RegExMatch("abc", "b", x, -1)
out .= "start_match_neg=" p "|" x "`n"
p := RegExMatch("abc", "c", x, 0)
out .= "start_match_zero=" p "|" x "`n"
r := RegExReplace("a1b2c3", "\d", "X", c2, -1, 5)
out .= "start_replace=" r "|" c2 "`n"
r := RegExReplace("abc", "", "X", c3, -1, 5)
out .= "start_replace_end=" r "|" c3 "`n"

; A high surrogate that no low surrogate follows is an atom that never
; matches, and the alternatives around it still match.
hs := Chr(0xD83D)
out .= "high_surrogate_alt=" RegExMatch("abc", hs . "|a") "`n"
out .= "high_surrogate_repl=" RegExReplace("abc", "(" . hs . ")|(a)", "X") "`n"
FileAppend, %out%, *
"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"default=4|123def|123|def
named=4|123|oldx1|123
nomatch=0||[]|[]|[]
compile=|oldx|oldx1|Compile error 14 at offset 1: missing )|0
el_match=2|0
el_nomatch=0|0
try_match=caught|RegExMatch|Compile error 14 at offset 1: missing )||55
repl_compile=|0|oldcnt|Compile error 14 at offset 1: missing )
try_replace=caught|RegExReplace|Compile error 14 at offset 1: missing )|55|oldcnt
p_mode=4|6|4|3|7|3
p_named=4|3|old1|oldnum|oldPos1|4|3
p_nomatch=0|0|0|0
p_start=5|2|5|2
p_high_surrogate=0|0|0|0|0
o_mode=4|1|123def|123|def|4|6|4|3|2|123def|
o_named=4|1|123|num|123|4|123
o_nomatch=0|0||0
o_compile=|0|old|Compile error 14 at offset 1: missing )
o_optional=1|2|[]|0|0|a|1
o_members=0||0|
j_text_a=1|a|a|old1
j_text_b=1|b|b|old1
j_text_none=0||[]
j_p_a=1|1|1|1
j_p_b=1|1|1|1
repl_backslash=\1b
repl_two_backslash=\\1b
repl_digit=a5p
repl_refs=ab|ba|a|a|a|a|ab1|$|$c
repl_case=HELLO world HelloWorld
repl_bad=[][$x][${}][${abc]bc
repl_u_dollar=U$bc
repl_exp=bc
repl_hex=abc
repl_space=abc
repl_missing_name=bc
repl_long=}bc
repl_nomatch=abc|0|0
repl_empty_alt=xxxBxCx
repl_empty_greedy=zzyz
repl_empty_limit=-a-bc|2
repl_empty_lazy=XXXXX
repl_empty_opt=XXbX
newline=1|1|1|1|1|1|1
option_dash=|Compile error 22 at offset 2: unmatched parentheses
option_i=1|0
start_match_neg=2|b
start_match_zero=3|c
start_replace=a1b2cX|1
start_replace_end=abcX|1
high_surrogate_alt=1
high_surrogate_repl=Xbc
"###;
    assert_eq!(report.output.concat(), expected);
}

#[test]
fn v1_math_and_loop_count_follow_the_source_of_the_numbers() {
    // Measured on the binary of v1.1.37.02: the probe scripts/v1-probes/probe-math.ahk
    // answers every line below, and scripts/v1-probes.ps1 probe-math holds the
    // tree to the same answer.
    let report = run(
        r###"out := ""

; The count of the Loop and the hex of IS_HEX.
c := 0
Loop, 0x
    c += 1
out .= "loop_0x=" c "|"
c := 0
Loop, 0xZZ
    c += 1
out .= "loop_0xzz=" c "|"
c := 0
Loop, 0x3
    c += 1
out .= "loop_hex=" c "|"
c := 0
Loop, +3
    c += 1
out .= "loop_plus=" c "|"
c := 0
Loop, 2.7
    c += 1
out .= "loop_float=" c "|"
c := 0
Loop, 1+1
    c += 1
out .= "loop_expr=" c "|"
c := 0
Loop, -1
    c += 1
out .= "loop_neg=" c "`n"

; The ATOF of the math functions.
out .= "big=" Sqrt("99999999999999999999") "|" Sqrt("-99999999999999999999") "|" Sqrt("123456789012345678901234567890") "|" Sqrt("1e400") "`n"
out .= "hex=" Sqrt("0xFFFFFFFFFFFFFFFF") "|" Sqrt("-0x0") "|" Sqrt("  -0x10  ") "|" Sqrt("0x1z") "`n"
out .= "negzero=" Sqrt("-0") "|" Sin("-0") "|" Cos("-0") "|" Tan("-0") "|" Atan("-0") "|" ASin("-0") "|" ACos("-0") "`n"
out .= "negzero2=" Exp("-0") "|" Ln("-0") "|" Log("-0") "|" Sqrt("-0000000000000000000") "|" Sqrt("-0.0") "`n"
out .= "parse=" Sqrt("1e") "|" Sqrt("1.") "|" Sqrt(".5") "|" Sqrt("+4") "|" Sqrt(" 0x10 ") "|" Sqrt("0x") "`n"

; Round and its digits.
out .= "round=" Round(2.5) "|" Round(-2.5) "|" Round(1.2345) "|" Round(1.2345, 3) "|" Round(-1.2345, 3) "`n"
out .= "round_digits=" Round(1.23456, "1e2") "|" Round(1.23456, "2abc") "|" Round(1.23456, "1.9") "|" Round("-0", 2) "|" Round(1234, -2) "`n"
out .= "round_neg=" Round(-1.5, 0) "|" Round(1.5, 1) "|" Round("abc", 2) "|" Round(1.5, "-1") "|" Round(1.5, "-0") "|" Round(1234.567, "-2") "`n"

; Max and Min: the tie of a whole number and a float.
out .= "maxmin=" Max(1, 1.0) "|" Min(1, 1.0) "|" Max(2, 1.0) "|" Max(1, 2.0) "|" Min(1, 2.0) "|" Min(2, 1.0) "|" Max("1", "1.0") "`n"
out .= "maxmin2=" Max("1e2", 2) "|" Min("1e2", 2) "|" Max("5abc", 2) "|" Max(" 5 ", 2) "|" Max(9223372036854775807, 9.223372036854776e18) "`n"
out .= "maxmin3=" Max("-0", 0.0) "|" Min("-0", 0.0) "|" Max("0x10", 8) "`n"

; Mod and Abs.
out .= "mod=" Mod(5, 2) "|" Mod(-5, 2) "|" Mod(5, -2) "|" Mod(5.5, 2) "|" Mod(5, 0) "|" Mod("5abc", 2) "`n"
out .= "mod2=" Mod(-0.0, 2.0) "|" Mod("-0", 2) "|" Mod("0x10", "0x3") "|" Mod(9223372036854775807, 2) "|" Mod("1e2", 3) "`n"
out .= "abs=" Abs(-5) "|" Abs(-5.5) "|" Abs(" -0x10 ") "|" Abs("5abc") "|" Abs("-0") "|" Abs("-0.0") "|" Abs("-9223372036854775808") "`n"

; The domain and the whole numbers of the other functions.
out .= "log=" Log(100) "|" Ln(1) "|" Log(0) "|" Log(-1) "|" Exp(1000) "|" ASin(2) "|" ACos(-2) "|" Atan(1) "`n"
out .= "ceil=" Ceil(1.2) "|" Floor(1.8) "|" Ceil(-1.2) "|" Floor(-1.8) "|" Ceil("1.5abc") "|" Floor("abc") "`n"
FileAppend, %out%, *
"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"loop_0x=0|loop_0xzz=0|loop_hex=3|loop_plus=3|loop_float=0|loop_expr=0|loop_neg=0
big=10000000000.000000||351364182882014.440000|1.#INF00
hex=3037000499.976050|0.000000||1.000000
negzero=-0.000000|-0.000000|1.000000|-0.000000|-0.000000|-0.000000|1.570796
negzero2=1.000000|-1.#INF00|-1.#INF00|-0.000000|-0.000000
parse=1.000000|1.000000|0.707107|2.000000|4.000000|0.000000
round=3|-3|1|1.235|-1.235
round_digits=1.2|1.23|1.2|0.00|1200
round_neg=-2|1.5|0.00|0|2|1200
maxmin=1.000000|1.000000|2|2.000000|1|1.000000|1.000000
maxmin2=|||5|9223372036854775800.000000
maxmin3=0.000000|0.000000|16
mod=1|-1|1|1.500000||
mod2=-0.000000|0|1|1|
abs=5|5.500000|16||0|0.000000|-9223372036854775808
log=2.000000|0.000000|-1.#INF00||1.#INF00|||0.785398
ceil=2|1|-1|-2|2|0
"###;
    assert_eq!(report.output.concat(), expected);
}

#[test]
fn v1_key_names_and_codes_follow_the_source_tables() {
    // Measured on the binary of v1.1.37.02: the probe scripts/v1-probes/probe-keys.ahk
    // answers every line below, and scripts/v1-probes.ps1 probe-keys holds the
    // tree to the same answer.
    let report = run(
        r###"out := ""
names := ["a", "A", "1", "Space", "Return", "Enter", "Esc", "Escape", "BS", "Backspace", "Del", "Delete", "Ins", "Insert", "Ctrl", "Control", "LControl", "LCtrl", "LWin", "RWin", "Win", "PrtSc", "PrintScreen", "NumpadIns", "NumpadEnter", "Joy1", "Joy32", "2Joy1", "17Joy1", "JoyX", "JoyName", "vk41", "VK41", "vk0x41", "vkFF", "vk100", "vk00", "sc01E", "SC01e", "sc0x01E", "sc001", "sc000", "sc056", "sc055", "sc11E", "sc11F", "scF01", "scF02", "-", "=", "[", "]", ";", Chr(39), Chr(96), Chr(92), ",", ".", "/", " ", "?", "!", "@", "Tab", "CapsLock", "NumLock", "Numlock", "ScrollLock", "F1", "F24", "F25", "LButton", "RButton", "WheelUp", "WheelDown", "WheelLeft", "WheelRight", "AppsKey", "CtrlBreak", "Pause", "Break", "Help", "Sleep", "Launch_Media", "Media_Play_Pause", "vk0D", "vk2E", "vk2D", "vk21", "vk24", "vk2C", "vk0", "vk", "vk-1", "vk 41", "VK41SC01E", "vk41sc01e", "vk41sc01eZZ", "vk41zz", "sc153", "sc152", "sc147", "sc14F", "sc11C", "sc1FF", "scFF", "sc-1", "sc", "SC 01E", "sc0x1E", "SC01E", "sc01ezz", " a "]
for i, n in names {
    out .= i "=" n "|" GetKeyName(n) "|" GetKeyVK(n) "|" GetKeySC(n) "`n"
}
out .= "newline=" GetKeyName(Chr(10)) "|" GetKeyVK(Chr(10)) "|" GetKeySC(Chr(10)) "`n"
FileAppend, %out%, *
"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"1=a|a|65|30
2=A|a|65|30
3=1|1|49|2
4=Space|Space|32|57
5=Return|Enter|13|28
6=Enter|Enter|13|28
7=Esc|Escape|27|1
8=Escape|Escape|27|1
9=BS|Backspace|8|14
10=Backspace|Backspace|8|14
11=Del|Delete|46|339
12=Delete|Delete|46|339
13=Ins|Insert|45|338
14=Insert|Insert|45|338
15=Ctrl|Control|17|29
16=Control|Control|17|29
17=LControl|LControl|162|29
18=LCtrl|LControl|162|29
19=LWin|LWin|91|347
20=RWin|RWin|92|348
21=Win||0|0
22=PrtSc||0|0
23=PrintScreen|PrintScreen|44|311
24=NumpadIns|NumpadIns|45|82
25=NumpadEnter|NumpadEnter|13|284
26=Joy1||0|0
27=Joy32||0|0
28=2Joy1||0|0
29=17Joy1||0|0
30=JoyX||0|0
31=JoyName||0|0
32=vk41|a|65|30
33=VK41|a|65|30
34=vk0x41|a|65|30
35=vkFF|'|255|0
36=vk100||0|0
37=vk00||0|0
38=sc01E|a|65|30
39=SC01e|a|65|30
40=sc0x01E|a|65|30
41=sc001|Escape|27|1
42=sc000||0|0
43=sc056|\|226|86
44=sc055||0|85
45=sc11E|a|65|286
46=sc11F|s|83|287
47=scF01|Escape|27|3841
48=scF02|1|49|3842
49=-|-|189|12
50==|=|187|13
51=[|[|219|26
52=]|]|221|27
53=;|;|186|39
54='|'|222|40
55=`|`|192|41
56=\|\|220|43
57=,|,|188|51
58=.|.|190|52
59=/|/|191|53
60= |Space|32|57
61=?|/|191|53
62=!|1|49|2
63=@|2|50|3
64=Tab|Tab|9|15
65=CapsLock|CapsLock|20|58
66=NumLock|Numlock|144|325
67=Numlock|Numlock|144|325
68=ScrollLock|ScrollLock|145|70
69=F1|F1|112|59
70=F24|F24|135|118
71=F25||0|0
72=LButton|LButton|1|0
73=RButton|RButton|2|0
74=WheelUp|WheelUp|159|0
75=WheelDown|WheelDown|158|0
76=WheelLeft|WheelLeft|156|0
77=WheelRight|WheelRight|157|0
78=AppsKey|AppsKey|93|349
79=CtrlBreak|CtrlBreak|3|326
80=Pause|Pause|19|69
81=Break|Pause|19|69
82=Help|Help|47|99
83=Sleep|Sleep|95|95
84=Launch_Media|Launch_Media|181|365
85=Media_Play_Pause|Media_Play_Pause|179|290
86=vk0D|Enter|13|28
87=vk2E|NumpadDel|46|83
88=vk2D|NumpadIns|45|82
89=vk21|NumpadPgUp|33|73
90=vk24|NumpadHome|36|71
91=vk2C|PrintScreen|44|311
92=vk0||0|0
93=vk||0|0
94=vk-1|'|255|0
95=vk 41|a|65|30
96=VK41SC01E|a|65|30
97=vk41sc01e|a|65|30
98=vk41sc01eZZ||0|0
99=vk41zz||0|0
100=sc153|Delete|46|339
101=sc152|Insert|45|338
102=sc147|Home|36|327
103=sc14F|End|35|335
104=sc11C|NumpadEnter|13|284
105=sc1FF||0|511
106=scFF||0|255
107=sc-1||0|65535
108=sc||0|0
109=SC 01E|a|65|30
110=sc0x1E|a|65|30
111=SC01E|a|65|30
112=sc01ezz||0|0
113= a ||0|0
newline=Enter|13|28
"###;
    let actual = report.output.concat();
    let vkff = if cfg!(target_os = "windows") && actual.contains("35=vkFF||255|0\n") {
        ""
    } else {
        "'"
    };
    let expected = expected
        .replace("35=vkFF|'|255|0", &format!("35=vkFF|{vkff}|255|0"))
        .replace("94=vk-1|'|255|0", &format!("94=vk-1|{vkff}|255|0"));
    assert_eq!(actual, expected);
}

/// The capacity of the memory of a variable of the v1 follows the
/// allocation of the source.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-varsetcapacity.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-varsetcapacity holds the tree to the
/// same answer.
#[test]
fn v1_varsetcapacity_follows_the_allocation_of_the_source() {
    let report = run(
        r###"out := ""

y := "hello"
x := VarSetCapacity(y, 100)
out .= "set_text_100=" x "|" StrLen(y) "`n"

buf := "hello world"
a := VarSetCapacity(buf, -1)
b := VarSetCapacity(buf, 0)
c := VarSetCapacity(buf)
out .= "hello_world=" a "|" b "|" c "|" StrLen(buf) "`n"

x1 := "a"
x3 := "abc"
x4 := "abcd"
x7 := "abcdefg"
x8 := "abcdefgh"
x64 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
x65 := x64 "a"
out .= "classes=" VarSetCapacity(x1) "|" VarSetCapacity(x3) "|" VarSetCapacity(x4) "|" VarSetCapacity(x7) "|" VarSetCapacity(x8) "|" VarSetCapacity(x64) "|" VarSetCapacity(x65) "`n"

empty := ""
assigned_empty := ""
out .= "empty=" VarSetCapacity(empty) "|" VarSetCapacity(assigned_empty) "`n"
fresh_cap := VarSetCapacity(fresh)
out .= "fresh=" fresh_cap "`n"

q := ""
VarSetCapacity(q, 10)
c1 := VarSetCapacity(q)
VarSetCapacity(q, 10)
c2 := VarSetCapacity(q)
VarSetCapacity(q, 8)
c3 := VarSetCapacity(q)
VarSetCapacity(q, 100)
c4 := VarSetCapacity(q)
VarSetCapacity(q, 0)
c5 := VarSetCapacity(q)
out .= "set_round=" c1 "|" c2 "|" c3 "|" c4 "|" c5 "`n"

p := ""
VarSetCapacity(p, 101, 65)
cp := VarSetCapacity(p)
lp := StrLen(p)
op := Asc(SubStr(p, 1, 1))
VarSetCapacity(p, 8, 66)
cs := VarSetCapacity(p)
ls := StrLen(p)
VarSetCapacity(p, 0, 66)
cz := VarSetCapacity(p)
lz := StrLen(p)
out .= "set_odd=" cp "|" lp "|" op "|" cs "|" ls "|" cz "|" lz "`n"

k1 := ""
VarSetCapacity(k1, 125)
b125 := VarSetCapacity(k1)
k2 := ""
VarSetCapacity(k2, 126)
b126 := VarSetCapacity(k2)
k3 := ""
VarSetCapacity(k3, 127)
b127 := VarSetCapacity(k3)
k4 := ""
VarSetCapacity(k4, 128)
b128 := VarSetCapacity(k4)
k5 := ""
VarSetCapacity(k5, 129)
b129 := VarSetCapacity(k5)
k6 := ""
VarSetCapacity(k6, 1)
b1 := VarSetCapacity(k6)
k7 := ""
VarSetCapacity(k7, 7)
b7 := VarSetCapacity(k7)
out .= "bounds=" b125 "|" b126 "|" b127 "|" b128 "|" b129 "|" b1 "|" b7 "`n"

m := ""
VarSetCapacity(m, 200)
VarSetCapacity(m, 0)
cm1 := VarSetCapacity(m)
VarSetCapacity(m, 10)
cm2 := VarSetCapacity(m)
VarSetCapacity(m, 0)
cm3 := VarSetCapacity(m)
out .= "malloc_track=" cm1 "|" cm2 "|" cm3 "`n"
VarSetCapacity(m, 200)
VarSetCapacity(m, 0)
m := "abc"
out .= "malloc_reassign=" VarSetCapacity(m) "`n"

q2 := ""
VarSetCapacity(q2, 200)
VarSetCapacity(q2, 10)
cq := VarSetCapacity(q2)
VarSetCapacity(q2, 0)
cq0 := VarSetCapacity(q2)
out .= "no_shrink=" cq "|" cq0 "`n"

t63 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
t64 := t63 "a"
out .= "text_caps=" VarSetCapacity(t63) "|" VarSetCapacity(t64) "`n"
t63 := ""
t64 := ""
out .= "text_empty_caps=" VarSetCapacity(t63) "|" VarSetCapacity(t64) "`n"
t64 := "abc"
out .= "text_reassign_cap=" VarSetCapacity(t64) "`n"
t63 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
t63 := "bb"
out .= "text_shrink_cap=" VarSetCapacity(t63) "`n"

big := ""
VarSetCapacity(big, 5000)
cb := VarSetCapacity(big)
big := "abc"
cb2 := VarSetCapacity(big)
lb := StrLen(big)
big := ""
out .= "big=" cb "|" cb2 "|" lb "|" VarSetCapacity(big) "`n"
n := ""
VarSetCapacity(n, 1000)
n := "abc"
cn := VarSetCapacity(n)
n := ""
out .= "keep_small=" cn "|" VarSetCapacity(n) "`n"

f := ""
VarSetCapacity(f, 100)
f0 := VarSetCapacity(f)
f := "abc"
f1 := VarSetCapacity(f)
VarSetCapacity(f, , 66)
f2 := VarSetCapacity(f)
l2 := StrLen(f)
g := ""
VarSetCapacity(g, , 66)
out .= "fill_missing=" f0 "|" f1 "|" f2 "|" l2 "|" VarSetCapacity(g) "|" StrLen(g) "`n"

VarSetCapacity(h, 10, 257)
VarSetCapacity(i, 10, -1)
VarSetCapacity(j, 10, "A")
out .= "fills=" VarSetCapacity(h) "|" StrLen(h) "|" Asc(SubStr(h, 1, 1)) "|" VarSetCapacity(i) "|" StrLen(i) "|" Asc(SubStr(i, 1, 1)) "|" VarSetCapacity(j) "|" StrLen(j) "`n"
VarSetCapacity(f1c, 1, 65)
out .= "fill_one=" VarSetCapacity(f1c) "|" StrLen(f1c) "`n"

z := ""
VarSetCapacity(z, 100)
VarSetCapacity(z, 97, 66)
r2 := VarSetCapacity(z, -2)
out .= "neg2=" r2 "|" StrLen(z) "|" z "|" VarSetCapacity(z) "`n"
z2 := ""
VarSetCapacity(z2, 100)
r3 := VarSetCapacity(z2, -3)
out .= "neg3=" r3 "|" StrLen(z2) "|" VarSetCapacity(z2) "`n"
a1 := "hello"
r1 := VarSetCapacity(a1, -1)
out .= "neg1=" r1 "|" VarSetCapacity(a1) "|" StrLen(a1) "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"set_text_100=100|0
hello_world=22|126|126|0
classes=6|6|14|14|126|518|518
empty=0|0
fresh=0
set_round=10|10|10|100|100
set_odd=102|51|16705|102|51|102|0
bounds=126|126|128|128|130|6|8
malloc_track=0|10|0
malloc_reassign=30
no_shrink=200|0
text_caps=126|518
text_empty_caps=126|518
text_reassign_cap=518
text_shrink_cap=126
big=5000|5000|3|0
keep_small=1000|1000
fill_missing=100|100|100|50|0|0
fills=10|5|257|10|5|65535|10|0
fill_one=6|3
neg2=100|0||100
neg3=100|0|100
neg1=10|14|5
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The Round of the v1 formats the special values of the double the way
/// the MSVC runtime formats them.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-round-special.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-round-special holds the tree to the
/// same answer.
#[test]
fn v1_round_special_values_follow_the_msvc_printf_format() {
    let report = run(
        r###"out := ""

out .= "inf=" Round("1e400", 1) "|" Round("1e400", 2) "|" Round("1e400", 3) "|" Round("1e400", 4) "|" Round("1e400", 5) "`n"
out .= "neginf=" Round("-1e400", 1) "|" Round("-1e400", 2) "|" Round("-1e400", 3) "|" Round("-1e400", 4) "|" Round("-1e400", 5) "`n"
out .= "r308=" Round(1.5, 308) "`n"
out .= "r309=" Round(1.5, 309) "`n"
out .= "r310=" Round(1.5, 310) "`n"
out .= "r320=" Round(1.2345, 320) "`n"
out .= "r400=" Round(1.5, 400) "`n"
out .= "rneg=" Round(-1.5, 400) "`n"
out .= "rbig=" Round(123456, 320) "`n"
out .= "rzero=" Round(0, 320) "`n"
out .= "ovf308=" Round(10, 308) "`n"
out .= "ovf308b=" Round(2, 308) "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"inf=1.$|1.#J|1.#IO|1.#INF|1.#INF0
neginf=-1.$|-1.#J|-1.#IO|-1.#INF|-1.#INF0
r308=1.50000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
r309=-1.#IND00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
r310=-1.#IND000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
r320=-1.#IND0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
r400=-1.#IND000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
rneg=-1.#IND000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
rbig=-1.#IND0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
rzero=-1.#IND0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
ovf308=1.#INF0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
ovf308b=1.#INF0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The & of the v1 takes the address of a variable whose name is built
/// with percent signs.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-address-dynamic.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-address-dynamic holds the tree to the
/// same answer.
#[test]
fn v1_address_of_a_dynamic_variable_follows_the_name_pieces() {
    let report = run(
        r###"out := ""

i := 1
b1 := "hello"
VarSetCapacity(b1, 16, 0)
q := &b%i%
out .= "nonzero=" (q != 0) "`n"
NumPut(0x41, &b%i%, 0, "UChar")
out .= "num=" NumGet(&b%i%, 0, "UChar") "|" NumGet(&b1, 0, "UChar") "`n"
out .= "str=" StrGet(&b1, "UTF-16") "`n"
vn := "b1"
NumPut(0x42, &%vn%, 1, "UChar")
out .= "dyn2=" NumGet(&b1, 1, "UChar") "`n"
i := 2
b2 := "x"
VarSetCapacity(b2, 16, 0)
NumPut(0x43, &b%i%, 0, "UChar")
out .= "i2=" NumGet(&b2, 0, "UChar") "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"nonzero=1
num=65|65
str=A
dyn2=66
i2=67
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The bitwise operators of the v1 follow the numbers, the strings and the
/// shifts of the source.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-bitwise.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-bitwise holds the tree to the same answer.
#[test]
fn v1_bitwise_operators_follow_the_numbers_and_the_strings() {
    let report = run(
        r###"out := ""

out .= "and=" (0xFF & 0x0F) "|" (-1 & 0xFF) "|" (5.5 & 3) "|" ("5abc" & 3) "|" ("0x10" & 7) "|" (9223372036854775807 & -1) "|" (4294967296 & 4294967295) "`n"
out .= "or=" (1 | 2) "|" (-1 | 0) "|" (5.5 | 2) "|" ("5abc" | 2) "|" ("0x10" | 1) "|" (4294967296 | 1) "`n"
out .= "xor=" (5 ^ 3) "|" (-1 ^ -1) "|" (5.5 ^ 3) "|" ("5abc" ^ 2) "|" (4294967296 ^ 4294967296) "`n"
out .= "not=" (~0) "|" (~-1) "|" (~5.5) "|" (~"5abc") "|" (~0x100000000) "|" (~-0x100000000) "`n"
out .= "shl=" (1 << 3) "|" (-1 << 1) "|" (1 << 64) "|" (1 << -1) "|" (5.5 << 1) "|" ("5abc" << 1) "|" (4294967296 << 1) "`n"
out .= "shr=" (8 >> 2) "|" (-1 >> 1) "|" (-8 >> 1) "|" (8 >> 64) "|" (8 >> -1) "|" (5.5 >> 1) "|" ("5abc" >> 1) "|" (4294967296 >> 1) "`n"

s := "5abc"
s2 := "5"
n := 5
out .= "vars=" (s & 3) "|" (s2 & 3) "|" (n & s2) "|" (s | 2) "`n"
out .= "joined=" ("5abc" & 3) "|" (("5abc") & 3) "|" ("5" & 3) "|" (("5") & 3) "`n"
x1 := &3
x2 := &"abc"
out .= "addr=[" x1 "][" x2 "]`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"and=15|255|1|5abc|0x10|9223372036854775807|0
or=3|-1|7|||4294967297
xor=6|0|6||0
not=4294967295|0|4294967290||-4294967297|4294967295
shl=8|-2|1|-9223372036854775808|10||8589934592
shr=2|-1|-4|8|0|2||2147483648
vars=|1|5|
joined=5abc||5|
addr=[][]
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The arithmetic of the v1 with a text literal and the dereference of a
/// low address follow the source.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-literal-group.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-literal-group holds the tree to the
/// same answer.
#[test]
fn v1_literal_arithmetic_and_low_dereference_follow_the_source() {
    let report = run(
        r###"out := ""

a := "5" + 1
b := ("5") + 1
c := "5" - 1
d := ("5") - 1
e := "5" * 2
f := ("5") * 2
g := "5" & 3
h := ("5") & 3
i := "5abc" & 3
j := ("5abc") & 3
out .= "lit=[" a "][" b "][" c "][" d "][" e "][" f "][" g "][" h "][" i "][" j "]`n"

s := "5"
n := 5
out .= "var=" (s + 1) "|" (s * 2) "|" (s - 1) "|" (s & 3) "|" (n + 1) "|" (n + "5") "`n"

m := *2
o := *0
p := *("abc")
r := *(2+2)
out .= "deref=" m "|" o "|" p "|" r "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"lit=[51][][5-1][][50][][5][][5abc][]
var=6|10|4|1|6|
deref=0|0||0
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The arithmetic operators of the v1 follow the texts, the floats, the
/// division by zero and the power of the source.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-arith-ops.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-arith-ops holds the tree to the same
/// answer.
#[test]
fn v1_arithmetic_operators_follow_the_source() {
    let report = run(
        r###"out := ""

s := "5"
t := "abc"
n := 5
f := 5.5
out .= "add=" (s+1) "|" (t+1) "|" (1+t) "|" (n+"3") "|" (f+1) "|" ("5"+"3") "`n"
out .= "sub=" (s-1) "|" (t-1) "|" (1-t) "|" (f-1) "|" ("5"-"3") "`n"
out .= "mul=" (s*2) "|" (t*2) "|" (2*t) "|" (f*2) "|" ("5"*"3") "`n"
out .= "div=" (s/2) "|" (t/2) "|" (2/t) "|" (f/2) "|" (5/2) "|" (4/2) "|" (5/0) "|" (f/0) "`n"
out .= "intdiv=" (s//2) "|" (t//2) "|" (2//t) "|" (f//2) "|" (5//2) "|" (5//0) "`n"
out .= "pow=" (s**2) "|" (t**2) "|" (2**t) "|" (f**2) "|" (2**3) "|" (2**-1) "|" ((-2)**3) "|" (0**0) "|" (0**-1) "`n"
out .= "pow2=" ((-2)**0.5) "|" ((-2)**(1/3)) "|" ((-2)**-1) "|" (0**-2) "|" ((-2)**3) "|" ((-2)**2) "|" ((-2)**-2) "|" (4**0.5) "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"add=6||||6.500000|53
sub=4|||4.500000|5
mul=10|||11.000000|5
div=2.500000|||2.750000|2.500000|2.000000||
intdiv=2|||2.000000|2|
pow=25|||30.250000|8|0.500000|-8|1|
pow2=||-0.500000||-8|4|0.250000|2.000000
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The increment and the decrement of the v1 follow the pure number of
/// the target and the six digits of the float.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-incdec.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-incdec holds the tree to the same answer.
#[test]
fn v1_increment_and_decrement_follow_the_source() {
    let report = run(
        r###"out := ""

t := "abc"
c := t++
out .= "t1=[" c "][" t "]`n"
t := "5abc"
c := t++
out .= "t2=[" c "][" t "]`n"
t := " 5 "
c := t++
out .= "t3=[" c "][" t "]`n"
t := ""
c := t++
out .= "t4=[" c "][" t "]`n"
c := t--
out .= "t4d=[" c "][" t "]`n"
f := 5.5
e := f++
out .= "f1=[" e "][" f "]`n"
g := f--
out .= "f2=[" g "][" f "]`n"
h := ++f
out .= "f3=[" h "][" f "]`n"
s := "5"
a := s++
out .= "s1=[" a "][" s "]`n"
b := s--
out .= "s2=[" b "][" s "]`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"t1=[][]
t2=[][]
t3=[5][6]
t4=[][]
t4d=[][]
f1=[5.500000][6.500000]
f2=[6.500000][5.500000]
f3=[6.500000][6.500000]
s1=[5][6]
s2=[6][5]
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The increment as a statement and the compound writes of the v1 follow
/// the loose number of the command and the pure number of the expression.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-incdec-statement.ahk answers every line below,
/// and scripts/v1-probes.ps1 probe-incdec-statement holds the tree to the
/// same answer.
#[test]
fn v1_increment_statement_and_compound_writes_follow_the_source() {
    let report = run(
        r###"out := ""

a := "abc"
a++
out .= "a=[" a "]`n"
b := "abc"
c := b++
out .= "b=[" b "] c=[" c "]`n"
d := "abc"
++d
out .= "d=[" d "]`n"
e := "abc"
f := ++e
out .= "e=[" e "] f=[" f "]`n"
g := ""
g++
out .= "g=[" g "]`n"
h := "5abc"
h++
out .= "h=[" h "]`n"

p := "0x10abc"
p += 1
q := "1e2abc"
q += 1
r := "-5abc"
r += 1
s := "  5abc"
s += 1
t := "5abc"
t *= 2
u := "5abc"
u -= 1
v := "5abc"
v //= 2
w := "5abc"
w &= 3
x := "5.5abc"
x += 1
out .= "cmp=[" p "][" q "][" r "][" s "][" t "][" u "][" v "][" w "][" x "]`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"a=[1]
b=[] c=[]
d=[1]
e=[] f=[]
g=[1]
h=[6]
cmp=[68285][2][-4][6][10][4][][][6.500000]
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The floor division of the v1 divides the whole numbers toward zero and
/// takes the floor of the quotient of the floats.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-floor-div.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-floor-div holds the tree to the same
/// answer.
#[test]
fn v1_floor_division_follows_the_source() {
    let report = run(
        r###"out := "fd=" (-5//2) "|" (5//-2) "|" (-5//-2) "|" (5.5//2) "|" (-5.5//2) "|" (5//2.5) "|" (0//2) "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"fd=-2|-2|2|2.000000|-3.000000|2.000000|0
"###;
    assert_eq!(report.output.concat(), expected);
}
/// NumGet and NumPut of the v1 answer the empty text for a low address and
/// for an access past the byte capacity of the variable.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-num-bounds.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-num-bounds holds the tree to the same
/// answer.
#[test]
fn v1_numget_and_numput_bounds_follow_the_source() {
    let report = run(
        r###"out := ""

b := ""
VarSetCapacity(b, 16, 0)
NumPut(0x41, b, 0, "UChar")
NumPut(0x42, b, 15, "UChar")
out .= "get=" NumGet(b, 0, "UChar") "|" NumGet(b, 15, "UChar") "|" NumGet(b, 16, "UChar") "|" NumGet(b, 17, "UChar") "|" NumGet(b, 18, "UChar") "`n"
out .= "wide=" NumGet(b, 14, "UShort") "|" NumGet(b, 15, "UShort") "|" NumGet(b, 17, "UShort") "|" (NumGet(b, 14, "UInt") = 0) "|" NumGet(b, 15, "UInt") "`n"
out .= "put16=" (NumPut(0x43, b, 16, "UChar") != 0) "|" NumGet(b, 16, "UChar") "`n"
out .= "put18=[" NumPut(0x44, b, 18, "UChar") "]|" NumGet(b, 18, "UChar") "`n"
out .= "low=([" NumGet(0) "][" NumGet(0, 0, "Int") "][" NumGet(65535, 0, "UChar") "][" NumPut(1, 0, "Int") "])`n"
out .= "raw=" NumGet(b, 100, "Int") "`n"

FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"get=65|66|0|0|
wide=16896|66||0|
put16=1|67
put18=[]|
low=([][][][])
raw=
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The date arithmetic of EnvAdd and EnvSub answers like the v1.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-env-date.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-env-date holds the tree to the same answer.
#[test]
fn v1_env_date_arithmetic_follows_the_source() {
    let report = run(
        r###"out := ""
zero := "0"
blank := ""

; EnvAdd amount text with a fixed base
x := "20200101120000"
arg := "abc"
EnvAdd, x, %arg%, S
out .= "add_abc=" x "`n"
x := "20200101120000"
arg := "5abc"
EnvAdd, x, %arg%, S
out .= "add_5abc=" x "`n"
x := "20200101120000"
arg := " 5 "
EnvAdd, x, %arg%, S
out .= "add_space5=" x "`n"
x := "20200101120000"
arg := "2.5"
EnvAdd, x, %arg%, S
out .= "add_2p5=" x "`n"
x := "20200101120000"
arg := "1e2"
EnvAdd, x, %arg%, S
out .= "add_1e2=" x "`n"
x := "20200101120000"
arg := "1.5e1"
EnvAdd, x, %arg%, S
out .= "add_1p5e1=" x "`n"
x := "20200101120000"
arg := "0x10"
EnvAdd, x, %arg%, S
out .= "add_0x10=" x "`n"
x := "20200101120000"
EnvAdd, x, %blank%, S
out .= "add_blank=" x "`n"
x := "20200101120000"
arg := "-1.5"
EnvAdd, x, %arg%, S
out .= "add_neg1p5=" x "`n"
x := "20200101120000"
arg := "5"
EnvAdd, x, %arg%, M
out .= "add_5m=" x "`n"
x := "20200101120000"
arg := "1.2.3"
EnvAdd, x, %arg%, S
out .= "add_1p2p3=" x "`n"
x := "20200101120000"
arg := "3600"
unit := " S"
EnvAdd, x, %arg%, %unit%
out .= "add_unit_space=" x "`n"
x := "20200101120000"
arg := "3600"
unit := "s"
EnvAdd, x, %arg%, %unit%
out .= "add_unit_lower=" x "`n"

; EnvAdd base date text (amount zero)
bases := ["20200101", "20200101120000", "20200101 120000", "20200101abc", " 20200101", "202001011", "20200101125960", "5", "abc", "20201301", "20200230", "20200101120000.5", "20200101240000", "2020", "20200101`t120000", "20200101x120000", "2020-01-01"]
for i, b in bases
{
  x := b
  EnvAdd, x, %zero%, S
  out .= "base[" b "]=" x "`n"
}
x := "   "
EnvAdd, x, %zero%, S
out .= "base_spaces_blank=" (x = "") ":" (StrLen(x)) "`n"
x := ""
EnvAdd, x, %zero%, S
out .= "base_blank_len14=" (StrLen(x) = 14) "`n"

; EnvSub fixed dates
x := "20200102000000"
arg := "20200101000000"
EnvSub, x, %arg%, D
out .= "sub_fixed=" x "`n"
x := "20200101120000"
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_sec=" x "`n"

; EnvSub with blank second parameter
x := "20200101000000"
arg := ""
EnvSub, x, %arg%, D
out .= "sub_blank_arg_past=" (x != 0) ":" (x < 0) "`n"
x := "20990101000000"
arg := ""
EnvSub, x, %arg%, D
out .= "sub_blank_arg_future=" (x != 0) ":" (x > 0) "`n"
x := ""
arg := ""
EnvSub, x, %arg%, D
out .= "sub_both_blank=" x "`n"

; EnvSub date text variations
x := "20200101120000"
arg := "20200101 120000"
EnvSub, x, %arg%, S
out .= "sub_space_arg=" x "`n"
x := "20200101120000"
arg := "20200101x120000"
EnvSub, x, %arg%, S
out .= "sub_x_arg=" x "`n"
x := "20200101120000"
arg := "2020-01-01"
EnvSub, x, %arg%, S
out .= "sub_dash_arg=" x "`n"
x := "20200101120000"
arg := " 20200101"
EnvSub, x, %arg%, S
out .= "sub_lead_space_arg=" x "`n"
x := "20200101120000"
arg := "abc"
EnvSub, x, %arg%, S
out .= "sub_abc_arg=" x "`n"
x := "20200101120000"
arg := "20200101abc"
EnvSub, x, %arg%, S
out .= "sub_suffix_arg=" x "`n"
x := "   "
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_space_base_blank=" (x = "") ":" (StrLen(x)) "`n"
x := "abc"
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_abc_base=" x "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"add_abc=20200101120000
add_5abc=20200101120005
add_space5=20200101120005
add_2p5=20200101120002
add_1e2=20200101120140
add_1p5e1=20200101120015
add_0x10=20200101120016
add_blank=20200101120000
add_neg1p5=20200101115959
add_5m=20200101120500
add_1p2p3=20200101120000
add_unit_space=20200101123600
add_unit_lower=20200101130000
base[20200101]=20200101000000
base[20200101120000]=20200101120000
base[20200101 120000]=20200101012000
base[20200101abc]=20200101000000
base[ 20200101]=
base[202001011]=20200101010000
base[20200101125960]=
base[5]=
base[abc]=
base[20201301]=
base[20200230]=
base[20200101120000.5]=20200101120000
base[20200101240000]=
base[2020]=20200101000000
base[20200101	120000]=20200101012000
base[20200101x120000]=20200101002000
base[2020-01-01]=
base_spaces_blank=1:0
base_blank_len14=1
sub_fixed=1
sub_sec=43200
sub_blank_arg_past=1:1
sub_blank_arg_future=1:1
sub_both_blank=0
sub_space_arg=38400
sub_x_arg=42000
sub_dash_arg=
sub_lead_space_arg=
sub_abc_arg=
sub_suffix_arg=43200
sub_space_base_blank=1:0
sub_abc_base=
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The literal date of EnvSub that is a pure number is checked when the
/// script loads, and the text that is not a pure number is not.
///
/// Measured on the binary of v1.1.37.02: the probe lines of
/// probe-env-date cover the runtime; the binary refuses the literals below
/// with "Parameter #2 invalid." when they are not dates, and lets the ones
/// that are names or expressions through until the run.
#[test]
fn v1_env_sub_refuses_a_literal_date_that_is_not_one() {
    for value in [
        "3",
        "999",
        "20201301",
        "00000000",
        "15991231",
        "-1",
        "+1",
        "5.5",
        "3.5",
        "1.5",
        "0x10",
        "2020.5",
        "-20200101",
        "+20200101",
        "1.5e2",
        "5.",
        ".5",
        "1.0e2",
    ] {
        let source = format!("EnvSub, out, {value}, S");
        let error = ahk::parse_with(&source, dialect::v1()).expect_err("the date is not one");
        assert_eq!(
            error.message,
            format!("Parameter #2 invalid.\n     Specifically: {value}"),
            "the value is {value}"
        );
    }
    for value in [
        "20200101.5",
        "20200101235959.5",
        "1601",
        "16010101",
        "1e2",
        "0xZZ",
        "1.0e2x",
        "1.5e",
        "0x10.5",
        "1+1",
        "(20200101)",
        "\"abc\"",
    ] {
        let source = format!("EnvSub, out, {value}, S");
        assert!(
            ahk::parse_with(&source, dialect::v1()).is_ok(),
            "the value is {value}"
        );
    }
}/// The parse loop of the v1 strips the omitted characters from the CSV
/// fields and keeps every delimiter, quote and comma as the binary does.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-loop-parse.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-loop-parse holds the tree to the same answer.
#[test]
fn v1_loop_parse_csv_and_omitted_characters_follow_the_source() {
    let report = run(
        r###"out := ""
q := Chr(34)

; CSV with omitted characters
r := ""
x := "_a_,_b_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit=" r "`n"

r := ""
x := "_a_b_,c_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_inside=" r "`n"

r := ""
x := q "_a_" q ",_b_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_quoted=" r "`n"

r := ""
x := " a , b "
sp := " "
Loop, Parse, x, CSV, %sp%
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_space=" r "`n"

; CSV quotes and commas
r := ""
x := q "a" q q "b" q ",c"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quotes=" r "`n"

r := ""
x := q "a" q "x,b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_after_quote=" r "`n"

r := ""
x := "a,"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_trailing_comma=" r "`n"

r := ""
x := ","
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_only_comma=" r "`n"

r := ""
x := ""
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_empty=" r "`n"

r := ""
x := q "a" q ","
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_trailing_comma=" r "`n"

r := ""
x := q "a" q " , b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quote_spaces=" r "`n"

r := ""
x := q "a" q q q ",b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_pairs=" r "`n"

r := ""
x := q "a,b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_unclosed=" r "`n"

; Plain delimited format with omitted characters
r := ""
x := "__a__|___|__"
Loop, Parse, x, |, _
{
  r .= "[" A_LoopField "]"
}
out .= "delim_omit=" r "`n"

r := ""
x := "___"
Loop, Parse, x, |, _
{
  r .= "[" A_LoopField "]"
}
out .= "delim_only_omit=" r "`n"

; No delimiters: every character is a field, less the omitted ones
r := ""
x := "a_b_c"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit=" r "`n"

r := ""
x := "___"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit_all=" r "`n"

r := ""
x := "ab_"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit_end=" r "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"csv_omit=[a][b]
csv_omit_inside=[a_b][c]
csv_omit_quoted=[a][b]
csv_omit_space=[a][b]
csv_quotes=[a"b][c]
csv_after_quote=[a][b]
csv_trailing_comma=[a][]
csv_only_comma=[][]
csv_empty=
csv_quoted_trailing_comma=[a][]
csv_quote_spaces=[a][ b]
csv_quoted_pairs=[a"][b]
csv_quoted_unclosed=[a,b]
delim_omit=[a][][]
delim_only_omit=[]
no_delim_omit=[a][b][c]
no_delim_omit_all=
no_delim_omit_end=[a][b]
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The name of the float format of the v1 and the batch lines of the v1
/// follow the source: the point added when absent, the trailing "f" taken
/// off, and the "ms" mode keeps zero.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-builtin-state.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-builtin-state holds the tree to the same answer.
#[test]
fn v1_set_format_float_names_and_batch_lines_follow_the_source() {
    let report = run(
        r###"SetBatchLines, 0ms
a := A_BatchLines
SetBatchLines, abcms
b := A_BatchLines
SetBatchLines, 5msx
c := A_BatchLines
SetBatchLines, 10 MS
d := A_BatchLines
SetFormat, Float, 0
e := A_FormatFloat
SetFormat, Float, 0.
f := A_FormatFloat
SetFormat, Float, .3
g := A_FormatFloat
SetFormat, Float, 006.2
h := A_FormatFloat
SetFormat, Float, 0.6f
i := A_FormatFloat
SetFormat, Float, 0.6e
j := A_FormatFloat
SetFormat, Float, 0.6E
k := A_FormatFloat
out := a "|" b "|" c "|" d "|" e "|" f "|" g "|" h "|" i "|" j "|" k
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "0ms|0ms|5ms|10ms|0.|0.|.3|006.2|0.6|0.6e|0.6E"
    );
}/// The lengths and the encodings of StrGet and StrPut of the v1 follow the
/// source: -1 is the actual length, 0 and less than -1 answer empty, the
/// omitted length lets the encoding be the third parameter, and the
/// encoding may be the number of a code page.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-strgetput-args.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-strgetput-args holds the tree to the same answer.
#[test]
fn v1_strget_and_strput_lengths_and_encodings_follow_the_source() {
    let report = run(
        r###"out := ""
u := ""
VarSetCapacity(u, 16, 0)
StrPut("abc", &u, "UTF-16")
v := ""
VarSetCapacity(v, 16, 0)
StrPut("abc", &v, "UTF-8")

out .= "g_neg1_u=[" StrGet(&u, -1, "UTF-16") "]`n"
out .= "g_neg2_u=[" StrGet(&u, -2, "UTF-16") "]`n"
out .= "g_zero_u=[" StrGet(&u, 0, "UTF-16") "]`n"
out .= "g_omit_enc_num=[" StrGet(&v, , 65001) "]`n"
out .= "g_omit_enc_name=[" StrGet(&v, , "UTF-8") "]`n"
out .= "g_enc_num=[" StrGet(&v, 3, 65001) "]`n"
out .= "g_enc_num16=[" StrGet(&u, 2, 1200) "]`n"
out .= "g_neg1_v=[" StrGet(&v, -1, "UTF-8") "]`n"
out .= "g_neg2_v=[" StrGet(&v, -2, "UTF-8") "]`n"
out .= "g_low=[" StrGet(100, 3, "UTF-8") "]`n"

w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -1, "UTF-16")
out .= "p_neg1_u=" r "|" NumGet(&w, 0, "UInt") "|" NumGet(&w, 4, "UInt") "|" StrGet(&w, "UTF-16") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -1, "UTF-8")
out .= "p_neg1_v=" r "|" NumGet(&w, 0, "UInt") "|" StrGet(&w, "UTF-8") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -2, "UTF-16")
out .= "p_neg2_u=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -2, "UTF-8")
out .= "p_neg2_v=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, 0, "UTF-8")
out .= "p_zero=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut(Chr(0xE9), &w, , 65001)
out .= "p_enc_num65001=" r "|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, 4, 1200)
out .= "p_enc_num1200=" r "|" NumGet(&w, 0, "UInt") "|" NumGet(&w, 4, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, , 1200)
out .= "p_enc_num1200_omit=" r "|" NumGet(&w, 0, "UInt") "|" StrGet(&w, 1200) "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"g_neg1_u=[abc]
g_neg2_u=[]
g_zero_u=[]
g_omit_enc_num=[abc]
g_omit_enc_name=[abc]
g_enc_num=[abc]
g_enc_num16=[ab]
g_neg1_v=[abc]
g_neg2_v=[]
g_low=[]
p_neg1_u=4|6422625|99|abc
p_neg1_v=4|6513249|abc
p_neg2_u=[]|0
p_neg2_v=[]|0
p_zero=[]|0
p_enc_num65001=3|43459
p_enc_num1200=4|6422625|99
p_enc_num1200_omit=4|6422625|abc
"###;
    assert_eq!(report.output.concat(), expected);
}
/// The options of FileRead of the v1 follow the source: *m reads that
/// many bytes, the second space after *t starts the filename, an option
/// without the space fails with the last error 87, and *p65001 reads the
/// UTF-8 of the file.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileread-options.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-fileread-options holds the tree to the same answer.
#[test]
fn v1_file_read_options_follow_the_source() {
    let dir = std::env::temp_dir();
    let path = dir.join("ahk-v1-file-read-options-follow.txt");
    std::fs::write(&path, b"abcdef").unwrap();
    let path_text = path.to_string_lossy();
    let script = format!(
        "FileRead, m3, *m3 {path_text}\n\
         m := m3\n\
         FileRead, sp2, *t  {path_text}\n\
         sp2el := ErrorLevel\n\
         sp2v := sp2\n\
         FileRead, bad, *m3{path_text}\n\
         bade := ErrorLevel\n\
         badle := A_LastError\n"
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("m"), Some(&Value::Text("abc".into())));
    assert_eq!(report.variables.get("sp2v"), Some(&Value::Text("".into())));
    assert_eq!(
        report.variables.get("sp2el"),
        Some(&Value::Text("1".into()))
    );
    assert_eq!(
        report.variables.get("bade"),
        Some(&Value::Text("1".into()))
    );
    assert_eq!(
        report.variables.get("badle"),
        Some(&Value::Text("87".into()))
    );
    let utf8_path = dir.join("ahk-v1-file-read-options-utf8.txt");
    std::fs::write(&utf8_path, "a\u{4E2D}b".as_bytes()).unwrap();
    let script = format!(
        "FileRead, out, *p65001 {}\n",
        utf8_path.to_string_lossy()
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("a\u{4E2D}b".into()))
    );
}
/// The encoding of FileAppend of the v1 is the v1 encoding and not the
/// options of v2: a name that is not an encoding fails with the last error
/// 87, and the numbers of the code pages of the Unicode are UTF-8 and
/// UTF-16.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileappend-encoding.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-fileappend-encoding holds the tree to the same answer.
#[test]
fn v1_file_append_refuses_an_encoding_that_is_not_one() {
    for encoding in ["RAW", "m5"] {
        let report = run(&format!(
            "enc := \"{encoding}\"\nFileAppend, hello, out.txt, %enc%\nel := ErrorLevel\nle := A_LastError\n"
        ));
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.variables.get("el"),
            Some(&Value::Text("1".into())),
            "{encoding}"
        );
        assert_eq!(
            report.variables.get("le"),
            Some(&Value::Text("87".into())),
            "{encoding}"
        );
    }
    let report = run("FileAppend, hello, out.txt, CP65001\nel := ErrorLevel\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("el"), Some(&Value::Text("0".into())));
}/// The FileEncoding command and A_FileEncoding of the v1 follow the
/// source: the blank parameter is the code page of the machine, the code
/// pages 65001 and 1200 are UTF-8 and UTF-16, and the other code pages are
/// the text CP and the number.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileencoding.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-fileencoding holds the tree to the same answer.
#[test]
fn v1_file_encoding_command_and_variable_follow_the_source() {
    let report = run(
        r###"out := ""
FileEncoding, UTF-8
out .= "a=" A_FileEncoding "|"
FileEncoding,
out .= "b=" A_FileEncoding "|"
FileEncoding, CP65001
out .= "c=" A_FileEncoding "|"
FileEncoding, CP1200
out .= "d=" A_FileEncoding "|"
FileEncoding, CP437
out .= "e=" A_FileEncoding "|"
FileEncoding, CP1252
out .= "f=" A_FileEncoding "|"
FileEncoding, CP1250
out .= "g=" A_FileEncoding "|"
FileEncoding, CP0
out .= "h=" A_FileEncoding "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"a=UTF-8|b=|c=UTF-8|d=UTF-16|e=CP437|f=CP1252|g=CP1250|h=
"###;
    assert_eq!(report.output.concat(), expected);
}/// The mode of OnExit and OnError of the v1 is read with ATOI64 and cut
/// to 32 bits like ParamIndexToInt.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-onexit-modes.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-onexit-modes holds the tree to the same answer.
#[test]
fn v1_on_exit_mode_is_read_with_atoi64() {
    let report = run(
        r###"out := ""
Try {
  OnExit({}, "2abc")
  out .= "2abc=ok`n"
} Catch e {
  out .= "2abc=throw:" e.Message "`n"
}
Try {
  OnExit({}, "0x2")
  out .= "0x2=ok`n"
} Catch e {
  out .= "0x2=throw:" e.Message "`n"
}
Try {
  OnExit({}, "99999999999999999999")
  out .= "big=ok`n"
} Catch e {
  out .= "big=throw:" e.Message "`n"
}
Try {
  OnExit({}, " 1 ")
  out .= "space1=ok`n"
} Catch e {
  out .= "space1=throw:" e.Message "`n"
}
Try {
  OnExit({}, "1abc")
  out .= "1abc=ok`n"
} Catch e {
  out .= "1abc=throw:" e.Message "`n"
}
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"2abc=throw:Parameter #2 invalid.
0x2=throw:Parameter #2 invalid.
big=ok
space1=ok
1abc=ok
"###;
    assert_eq!(report.output.concat(), expected);
}

/// The `FileOpen` of the v1 follows the source of v1.1.37.02
/// (`TextIO.cpp`, `BIF_FileOpen`): an invalid mode or an invalid encoding
/// answers zero, sets the `A_LastError` to 87 and throws "Parameter #2
/// invalid." inside a `try`; the impossible file keeps the number of the
/// machine in the `A_LastError`; the encoding accepts the names of the
/// source and the numbers of the code pages; and the mode accepts the
/// numbers of the flags of `TextStream`.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileopen-v1.ahk answers every line below, and
/// scripts/v1-probes.ps1 probe-fileopen-v1 holds the tree to the same answer.
#[test]
fn v1_file_open_modes_encodings_and_last_error_follow_the_source() {
    let report = run(
        r###"out := ""
f := FileOpen("notes.txt", "q")
out .= "badmode=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
try {
    f := FileOpen("notes.txt", "q")
    out .= "badmode-try=`n"
} catch e {
    out .= "badmode-catch=" e.What ":" e.Message ":" e.Extra ":le=" A_LastError "`n"
}
f := FileOpen("notes.txt", "r", "NOPE")
out .= "badenc=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
try {
    f := FileOpen("notes.txt", "r", "NOPE")
    out .= "badenc-try=`n"
} catch e {
    out .= "badenc-catch=" e.What ":" e.Message ":" e.Extra ":le=" A_LastError "`n"
}
f := FileOpen("nothere.txt", "r")
out .= "missing=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
e1 := FileOpen("notes.txt", "r", "CP65001")
e2 := FileOpen("notes.txt", "r", "CP1200")
e3 := FileOpen("notes.txt", "r", "")
e4 := FileOpen("notes.txt", "r", "UTF-8-RAW")
e5 := FileOpen("notes.txt", "r", "CP437")
e6 := FileOpen("notes.txt", "r", 65001)
out .= "enc=" e1.Encoding "," e2.Encoding "," e3.Encoding "," e4.Encoding "," e5.Encoding "," e6.Encoding "`n"
m0 := IsObject(FileOpen("notes.txt", 0))
m1 := IsObject(FileOpen("notes.txt", 1))
m2 := IsObject(FileOpen("notes.txt", 2))
m3 := IsObject(FileOpen("notes.txt", 3))
out .= "modes=" m0 "," m1 "," m2 "," m3 "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"badmode=0:le=87
badmode-catch=FileOpen:Parameter #2 invalid.::le=87
badenc=0:le=87
badenc-catch=FileOpen:Parameter #2 invalid.::le=87
missing=0:le=2
enc=UTF-8,UTF-16,CP1252,UTF-8,CP437,UTF-8
modes=1,1,1,1
"###;
    assert_eq!(report.output.concat(), expected);
}

/// The methods and the properties of the `File` of the v1 follow the source
/// of v1.1.37.02 (`TextIO.cpp`, `FileObject`): the arguments are read with
/// `TokenToInt64`, the `Write` and the `WriteLine` answer the bytes after the
/// translation and the encoding (even when the file cannot take them), the
/// `Read` of the length -1 and of the length 0 answer the empty text without
/// moving the file, and the `Seek` answers one.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileobject-v1.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-fileobject-v1 holds the tree to the same answer.
#[test]
fn v1_file_methods_answers_and_arguments_follow_the_source() {
    let report = run(
        r###"out := ""
f := FileOpen("notes.txt", "r", "UTF-8-RAW")
w1 := f.Write("abc")
w2 := f.Write(Chr(0xE9))
wl := f.WriteLine("ab")
f.Close()
wc := f.Write("a")
out .= "w=" w1 "," w2 "," wl "," wc "`n"
f := FileOpen("notes.txt", "r")
r1 := f.Read(2)
p1 := f.Pos
r2 := f.Read("1abc")
rm := f.Read(-1)
r0 := f.Read(0)
f.Close()
out .= "r=[" r1 "][" r2 "][" rm "][" r0 "]:" p1 "`n"
f := FileOpen("notes.txt", "r")
s := f.Seek("1")
p2 := f.Pos
r3 := f.Read("1")
sb := f.Seek(-1, 2)
p3 := f.Pos
f.Close()
out .= "seek=" s "," p2 "," r3 "," sb "," p3 "`n"
f := FileOpen("notes.txt", "r")
ch := f.ReadChar()
f.Close()
out .= "ch=" ch "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"w=3,2,3,1
r=[ab][c][][]:2
seek=1,1,b,1,4
ch=97
"###;
    assert_eq!(report.output.concat(), expected);
}

/// The numeric reads and writes, the end of the file and the aliases of the
/// position of the `File` of the v1 follow the source of v1.1.37.02
/// (`TextIO.cpp`, `FileObject`): the numbers are read from a little endian
/// buffer padded with zeros, a read that reads nothing answers the empty
/// text and throws `FileObject:1` inside a `try`, the position is asked and
/// set by the same member (`Pos`, `Position`, `Seek`, `Tell`), and the
/// integer written is the 64-bit number of `TokenToInt64`.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-filemethods2.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-filemethods2 holds the tree to the same answer.
#[test]
fn v1_file_numeric_members_and_position_aliases_follow_the_source() {
    let report = run(
        r###"out := ""
f := FileOpen("notes.txt", "r")
u := f.ReadUInt64()
f.Seek(0)
p := f.ReadPtr()
f.Seek(0)
c := f.ReadChar()
f.Close()
out .= "num=" u "," p "," c "`n"
f := FileOpen("notes.txt", "r")
f.Seek(0, 2)
e1 := f.ReadInt()
e2 := f.ReadChar()
f.Close()
out .= "eof=[" e1 "][" e2 "]`n"
f := FileOpen("notes.txt", "r")
f.Seek(0, 2)
try {
    f.ReadInt()
    out .= "eof-try=no`n"
} catch e {
    out .= "eof-catch=" e.What ":" e.Message ":" e.Extra "`n"
}
f.Close()
f := FileOpen("notes.txt", "r")
t1 := f.Tell()
f.Seek(1)
t2 := f.Tell()
f.Position(2)
t3 := f.Pos
f.Tell(3)
t4 := f.Pos()
f.Close()
out .= "alias=" t1 "," t2 "," t3 "," t4 "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"num=435475931745,435475931745,97
eof=[][]
eof-catch=FileObject:1:
alias=0,1,2,3
"###;
    assert_eq!(report.output.concat(), expected);

    let (report, calls) = run_and_the_calls(
        r###"f := FileOpen("notes.txt", "w")
w := f.WriteInt64(0x1122334455667788)
u := f.WriteUInt64(0x0102030405060708)
f.Close()
FileAppend, % "w=" w "," u "`n", *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "w=8,8\n");
    assert!(
        calls.contains(&"write_file_at [88, 77, 66, 55, 44, 33, 22, 11]".to_string()),
        "{calls:?}"
    );
    assert!(
        calls.contains(&"write_file_at [08, 07, 06, 05, 04, 03, 02, 01]".to_string()),
        "{calls:?}"
    );
}

/// The attributes and the size of the files of the v1 follow the source of
/// v1.1.37.02: `FileGetAttrib` writes the letters in the order of
/// `FileAttribToStr` (R, A, S, H, N, D, O, C, T) and `FileGetSize` reads
/// the first character of the unit alone -- K and M divide, anything else
/// is the bytes.
///
/// Measured on the binary of v1.1.37.02: the probes
/// scripts/v1-probes/probe-fileattrs.ahk, probe-fileattrs2.ahk and
/// probe-fileattrs3.ahk answer every line, and scripts/v1-probes.ps1 holds
/// the tree to the same answer.
#[test]
fn v1_file_attributes_and_size_units_follow_the_source() {
    let report = run(
        r###"out := ""
sp := " K"
ku := "kb"
bad := "G"
FileGetSize, a, notes.txt
FileGetSize, b, notes.txt, %ku%
FileGetSize, c, notes.txt, %sp%
FileGetSize, d, notes.txt, %bad%
FileGetSize, e, notes.txt, M
FileGetAttrib, f, hidden.txt
out .= a "," b "," c "," d "," e ":" f "`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "5,0,5,5,0:RAH\n");
}

/// The which-time letter of the `FileGetTime` and the `FileSetTime` of the
/// v1 is the first character of the parameter alone, and a blank name of
/// the file sets the `A_LastError` to 87 (the source calls
/// `SetErrorsOrThrow(true, ERROR_INVALID_PARAMETER)`).
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileattrs4.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-fileattrs4 holds the tree to the same answer.
#[test]
fn v1_file_time_letter_and_blank_name_last_error_follow_the_source() {
    let report = run(
        r###"out := ""
sp := " C"
w1 := "creation"
FileGetTime, tc, notes.txt, %w1%
FileGetTime, tc2, notes.txt, C
w2 := "access"
FileGetTime, ta, notes.txt, %w2%
FileGetTime, ta2, notes.txt, A
w3 := "modified"
FileGetTime, tm, notes.txt, %w3%
FileGetTime, tm2, notes.txt, M
w4 := "X"
FileGetTime, tx, notes.txt, %w4%
FileGetTime, ts, notes.txt, %sp%
out .= "eq=" (tc = tc2) . (ta = ta2) . (tm = tm2) . (tx = tm) . (ts = tm) "`n"
FileGetTime, e1, , M
l1 := A_LastError
FileGetAttrib, e2, 
l2 := A_LastError
FileGetSize, e3, 
l3 := A_LastError
out .= "blank=" l1 "," l2 "," l3 ":[" e1 "][" e2 "][" e3 "]`n"
FileAppend, %out%, *"###,
    );
    assert!(report.ok, "{:?}", report.error);
    let expected = r###"eq=11111
blank=87,87,87:[][][]
"###;
    assert_eq!(report.output.concat(), expected);
}

/// The `FileGetVersion` of the v1 follows the source of v1.1.37.02
/// (`script_autoit.cpp`, `Line::FileGetVersion`): the file without a
/// version answers the empty text with `ErrorLevel` one and the error of
/// the machine (1812), the blank name answers with the last error 87, and
/// inside a `try` the command throws with `FileGetVersion` for the `What`
/// and `1` for the `Message`.
///
/// Measured on the binary of v1.1.37.02: the probe
/// scripts/v1-probes/probe-fileversion.ahk answers every line, and
/// scripts/v1-probes.ps1 probe-fileversion holds the tree to the same answer.
#[test]
fn v1_file_get_version_error_level_and_last_error_follow_the_source() {
    let path = std::env::temp_dir().join("ahk-v1-fileversion-follow.txt");
    std::fs::write(&path, b"hello").unwrap();
    let script = format!(
        "f := \"{}\"\n\
         FileGetVersion, v1, %f%\n\
         e1 := ErrorLevel\n\
         le1 := A_LastError\n\
         FileGetVersion, v2\n\
         e2 := ErrorLevel\n\
         le2 := A_LastError\n\
         try {{\n\
             FileGetVersion, v4, %f%\n\
             out := \"try=no\"\n\
         }} catch e {{\n\
             out := \"catch=\" e.What \":\" e.Message \":\" e.Extra\n\
         }}\n\
         FileAppend, % \"v1=[\" v1 \"]:\" e1 \":\" le1 \"`nblank=[\" v2 \"]:\" e2 \":\" le2 \"`n\" out \"`n\", *\n",
        path.to_string_lossy()
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    let expected = "v1=[]:1:1812\nblank=[]:1:87\ncatch=FileGetVersion:1:\n";
    assert_eq!(report.output.concat(), expected);

    // The output variable that is blank is refused by the load, measured on
    // the official of the v1.1.37.02: the answer of the run is never
    // reached, and the complaint is the one of the parameter that may not
    // be blank.
    let blank = format!(
        "f := \"{}\"\nFileGetVersion, ,\nExitApp\n",
        path.to_string_lossy()
    );
    let error = ahk::parse_with(&blank, dialect::v1()).expect_err(
        "the load did not refuse the output variable that is blank",
    );
    assert!(
        error
            .message
            .contains("\"FileGetVersion\" requires that parameter #1 be non-blank."),
        "the load refused with {:?}",
        error.message
    );
}

/// Measured on v1.1.37.02: `SysGet, m, Monitor, 1` inside a function writes
/// `mLeft`/`mTop`/`mRight`/`mBottom` into the function's local scope rather
/// than leaking them into globals.
#[test]
fn v1_sysget_monitor_inside_function_writes_local_scope() {
    let script = "\
        f() {\n\
            SysGet, m, Monitor, 1\n\
            return (mRight > 0) \"|\" (mBottom > 0)\n\
        }\n\
        res := f()\n\
        FileAppend, % res \"|\" (mRight = \"\"), *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "1|1|1");
}

/// Measured on v1.1.37.02: `Continue Outer` and `Break Outer` resolve the
/// enclosing loop label (including on single-line legacy `If` actions).
#[test]
fn v1_labeled_break_and_continue_target_outer_loop() {
    let script = "\
        out := \"\"\n\
        Outer:\n\
        Loop, 3 {\n\
            i := A_Index\n\
            Loop, 3 {\n\
                j := A_Index\n\
                if (i = 2 && j = 2)\n\
                    Continue Outer\n\
                if (i = 3 && j = 2)\n\
                    Break Outer\n\
                out .= i \".\" j \",\"\n\
            }\n\
        }\n\
        FileAppend, %out%, *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "1.1,1.2,1.3,2.1,3.1,");

    let single_line = "\
        out := \"\"\n\
        Outer:\n\
        Loop, 3 {\n\
            i := A_Index\n\
            Loop, 3 {\n\
                j := A_Index\n\
                IfEqual, j, 2, Continue Outer\n\
                out .= i \".\" j \",\"\n\
            }\n\
        }\n\
        FileAppend, %out%, *\n";
    let report = run(single_line);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "1.1,2.1,3.1,");
}

/// Measured on v1.1.37.02: `For v in arr` and `For v, t in arr` enumerate the
/// elements and COM `VARTYPE`s of a `ComObjArray` rather than internal state.
#[test]
fn v1_for_loop_enumerates_comobjarray_values_and_vartypes() {
    let script = "\
        arr := ComObjArray(12, 3)\n\
        arr[0] := \"x\"\n\
        arr[1] := 10\n\
        arr[2] := \"z\"\n\
        o1 := \"\", o2 := \"\"\n\
        for v in arr\n\
            o1 .= v \",\"\n\
        for v, t in arr\n\
            o2 .= v \":\" t \",\"\n\
        FileAppend, % o1 \"|\" o2, *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "x,10,z,|x:8,10:3,z:8,");
}

/// Measured on v1.1.37.02: `AutoTrim, On` trims legacy text in `SetEnv`
/// (`SetEnv, a, %x%`), but NEVER trims forced expressions (`SetEnv, a, % "  hi  "`
/// or `SetEnv, a, % x`).
#[test]
fn v1_setenv_autotrim_only_trims_legacy_text_not_forced_expressions() {
    let script = "\
        x := \"  hi  \"\n\
        AutoTrim, On\n\
        SetEnv, a1, %x%\n\
        SetEnv, a2, % \"  hi  \"\n\
        SetEnv, a3, % x\n\
        AutoTrim, Off\n\
        SetEnv, b1, %x%\n\
        SetEnv, b2, % \"  hi  \"\n\
        FileAppend, % \"[\" a1 \"][\" a2 \"][\" a3 \"][\" b1 \"][\" b2 \"]\", *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "[hi][  hi  ][  hi  ][  hi  ][  hi  ]"
    );
}

/// Measured on v1.1.37.02: `Return %var%` (bare single deref) returns the value
/// of `var` directly, whereas `Return (%var%)` and `Return %var% . ""` perform
/// a double dereference.
#[test]
fn v1_return_percent_var_is_single_deref_while_expressions_double_deref() {
    let script = "\
        global SG := 100\n\
        R1(n) {\n\
            return %n%\n\
        }\n\
        R2(n) {\n\
            return (%n%)\n\
        }\n\
        R3(n) {\n\
            return %n% . \"\"\n\
        }\n\
        FileAppend, % R1(\"SG\") \"|\" R2(\"SG\") \"|\" R3(\"SG\"), *\n";
    let report = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "SG|100|100");
}
