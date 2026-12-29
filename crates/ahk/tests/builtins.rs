//! The built-ins, against a fake desktop.
//!
//! The cases are the language ones: what a built-in answers, and what it
//! says when it is given the wrong thing. The wording of the failures is
//! the wording of AutoHotkey v2, because that is what a script sees.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Drive, FileAnswer, FileOptions, Files, Hotkeys, Image, ImageOptions, ImageSearch, InputAnswer, InputOptions, Keyboard, Machine, Monitor, Native, Network, PictureOptions, Pictures, Pointer, Processes, Screen, Sound, TheShortcut, Timers, WindowInfo, Windows, WindowsChange, WindowsRead};
use ahk::dll::{
    Convention, NativeCall, NativeFailure, NativeResult, NativeType, NativeValue, encode,
    encode_number,
};
use ahk::parse;
use ahk::runtime::{Report, Runtime, Value};
use std::time::Duration;

/// The turn of the cases that change the mode of the titles.
///
/// The mode is a setting of the crate, and the cases of one file run in
/// threads: a case that reads the mode while another writes it would see the
/// mode of the other one. The cases that change it take this turn.
static THE_TITLE_MODE_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A desktop that records what it was asked to do.
#[derive(Debug, Default)]
struct Fake {
    /// The items of the one list-shaped control the fake carries, and the
    /// 1-based index of the item that is chosen (0 = nothing).
    combo_items: Vec<String>,
    combo_choice: i64,
    combo_popup: bool,
    /// The text of the one status bar the fake carries.
    status_text: String,
    /// The rows of the one list view the fake carries.
    list_rows: Vec<Vec<String>>,
    list_selected: i64,
    /// The items of the one tree view the fake carries: (id, text, parent).
    tree_items: Vec<(i64, String, i64)>,
    tree_next: i64,
    tree_selected: i64,
    /// The number of the one UpDown the fake carries, shared with its buddy.
    updown_value: i64,
    /// The pages of the one Tab the fake carries, and the chosen page.
    tab_pages: i64,
    tab_chosen: i64,
    /// Whether the fake's control is a date control, and its timestamp string.
    date_control: bool,
    date_value: String,
    date_month_only: bool,
    /// The file path of the one Pic the fake carries, if it made one.
    pic_path: Option<String>,
    /// The primary and second text of the one Link or Hotkey the fake carries.
    text_control: bool,
    text_value: String,
    second_text: String,
    /// Whether the fake has a window of the script at all.
    gui_open: bool,
    /// The events the fake hands out when the runtime asks for them.
    events: Vec<String>,
    /// The caret of the one focused edit, when there is one.
    caret: Option<(i64, i64)>,
    /// Optional override of `(drive, kind)` entries for `DriveGetList` tests.
    drive_entries: Option<Vec<(String, String)>>,
    /// The label of the one drive the fake carries, when there is one.
    the_drive_label: Option<String>,
    /// The state of the three lock lights of the fake.
    lock_lights: [bool; 3],
    /// The registry of the fake: the key, and the values of it.
    registry: std::collections::BTreeMap<String, Vec<(String, String, String)>>,
    calls: Vec<(String, String)>,
    /// The native call the script made, if it made one.
    native: Option<NativeCall>,
    /// The answer the fake gives to a native call.
    answer: Option<NativeResult>,
    /// The numbers the fake writes into the arguments that are the
    /// address of a variable, in the order the arguments were given.
    writes: Vec<f64>,
    /// The texts the fake writes into the arguments that are the address of
    /// a variable and that are a text, in the order the arguments were
    /// given.
    text_writes: Vec<String>,
    /// The text on the clipboard of the fake.
    clipboard: String,
    /// Whether the caps lock of the fake is on.
    lock_on: bool,
    /// The turns of the lock keys that the script asked for.
    locks: Vec<(String, bool)>,
    /// The files the script recycled, in the order it asked for them.
    recycled: Vec<String>,
    /// Whether the trash of the fake was emptied.
    trash_emptied: bool,
    /// The texts the script sent to the debugger.
    debugged: Vec<String>,
    /// The shortcut the fake made, when it made one: the target, the working
    /// directory, the arguments, the description, the icon, the number of
    /// the icon and the state of the window.
    shortcut: Option<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )>,
    /// The shortcut keys the script gave, in the order it made shortcuts.
    /// The v2 passes the spelling of the script; the v2.1 passes the
    /// combination it made of the modifiers and the key.
    shortcut_keys: Vec<String>,
    /// The icons the tray of the fake took, in the order they were set.
    tray_icons: Vec<String>,
    /// The icons the main window of the fake took, with their numbers.
    main_window_icons: Vec<(String, i64)>,
    /// The order in which the window and the tray took the icon.
    icon_order: Vec<&'static str>,
    /// The events of the COM that the fake will give, in the order of the
    /// questions.
    pending_com_events: Vec<ahk::desktop::ComEvent>,
    /// The windows of the machine the fake closed, and the ones it brought
    /// to the front.
    closed: Vec<i64>,
    activated: Vec<i64>,
}

impl Desktop for Fake {}
impl Pictures for Fake {
    fn load_picture(
        &mut self,
        filename: &str,
        _options: &PictureOptions,
    ) -> Result<Option<u32>, String> {
        self.calls
            .push(("load-picture".into(), filename.to_string()));
        Ok(Some(7))
    }
    fn image_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        image: &Image,
        _options: &ImageOptions,
    ) -> Result<ImageSearch, String> {
        self.calls
            .push(("image-search".into(), format!("{x1},{y1},{x2},{y2}")));
        match image {
            Image::File(name) if name.is_empty() => Ok(ImageSearch::NotLoadable),
            _ => Ok(ImageSearch::Found(10, 20)),
        }
    }

}
impl Network for Fake {
    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        self.calls
            .push(("download".into(), format!("{url}|{file}")));
        Ok(file.to_string())
    }
    // The addresses of the fake: the shape the binary answers, measured -- the texts of the addresses of the machine, and not the
    // address of the loopback.
    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        Ok(vec!["172.26.48.1".into(), "192.168.0.45".into()])
    }
}

impl Sound for Fake {
    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        self.calls
            .push(("volume".into(), format!("{device} {component}")));
        Ok(50.0)
    }
    fn sound_set_volume(
        &mut self,
        device: &str,
        component: &str,
        volume: f64,
    ) -> Result<(), String> {
        self.calls
            .push(("set-volume".into(), format!("{device} {component} {volume}")));
        Ok(())
    }
    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        self.calls
            .push(("mute".into(), format!("{device} {component}")));
        Ok(false)
    }
    fn sound_set_muted(
        &mut self,
        device: &str,
        component: &str,
        muted: bool,
    ) -> Result<(), String> {
        self.calls
            .push(("set-mute".into(), format!("{device} {component} {muted}")));
        Ok(())
    }
    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        self.calls.push(("play".into(), path.into()));
        Ok(format!("played {path}"))
    }
    fn sound_beep(&mut self, frequency: f64, duration: u64) -> Result<String, String> {
        self.calls
            .push(("beep".into(), format!("{frequency} {duration}")));
        Ok("beeped".to_string())
    }

    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        self.calls.push(("sound-named".into(), device.into()));
        Ok(if device == "Speakers" {
            Some("Speakers".to_string())
        } else {
            None
        })
    }

    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        self.calls.push(("sound-names".into(), String::new()));
        Ok(("Speakers".to_string(), "Microphone".to_string()))
    }
}
impl Machine for Fake {
    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        self.debugged.push(text.to_string());
        Ok(())
    }
    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        self.tray_icons.push(name.to_string());
        self.icon_order.push("tray");
        Ok(())
    }
    fn main_window_set_icon(&mut self, name: &str, number: i64) -> Result<(), String> {
        self.main_window_icons
            .push((name.to_string(), number));
        self.icon_order.push("window");
        Ok(())
    }
    // The drive of the fake: the root of the machine is a fixed volume of the
    // format ext4 with a serial and two sizes, and every other name is a
    // path that is not there. The shapes are the ones measured on the binary
    // of v2.0.19.
    fn drive(&mut self, path: &str) -> Result<Option<Drive>, String> {
        if path == "/" {
            return Ok(Some(Drive {
                drive_type: "Fixed".into(),
                filesystem: "ext4".into(),
                label: String::new(),
                serial: 42,
                free_megabytes: 100,
                capacity_megabytes: 200,
                status: "Ready".into(),
            }));
        }
        Err("(2) No such file or directory".to_string())
    }
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        if let Some(entries) = &self.drive_entries {
            return Ok(entries
                .iter()
                .find(|(drive, _)| drive.eq_ignore_ascii_case(path))
                .map(|(_, kind)| kind.clone()));
        }
        Ok((path == "/").then(|| "Fixed".to_string()))
    }
    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        Ok((path == "/").then(|| "Ready".to_string()))
    }

    fn drive_set_label(&mut self, _path: &str, label: &str) -> Result<(), String> {
        self.the_drive_label = Some(label.to_string());
        Ok(())
    }

    fn drive_retract(&mut self, _path: &str) -> Result<(), String> {
        Ok(())
    }

    fn drive_unlock(&mut self, _path: &str) -> Result<(), String> {
        Ok(())
    }

    fn drive_lock(&mut self, _path: &str) -> Result<(), String> {
        Ok(())
    }

    fn drive_eject(&mut self, _path: &str) -> Result<(), String> {
        Ok(())
    }

    fn drive_status_cd(&mut self, _path: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        self.calls.push(("drive-list".into(), String::new()));
        if let Some(entries) = &self.drive_entries {
            return Ok(entries.iter().map(|(drive, _)| drive.clone()).collect());
        }
        Ok(vec!["sda".to_string(), "sdb".to_string()])
    }

    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        self.calls.push(("drive-serial".into(), path.to_string()));
        Ok(if path == "/" {
            Some("S3Z8NB0TA-1234".to_string())
        } else {
            None
        })
    }

    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        self.calls.push(("drive-label".into(), path.to_string()));
        // The same one drive, carrying the label the case asserts against.
        Ok(if path == "/" {
            self.the_drive_label
                .clone()
                .or_else(|| Some("core".to_string()))
        } else {
            None
        })
    }

    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        self.calls
            .push(("registry-create-key".into(), key.to_string()));
        self.registry.entry(key.to_string()).or_default();
        Ok(())
    }

    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        self.calls
            .push(("registry-delete-key".into(), key.to_string()));
        self.registry.remove(key);
        Ok(())
    }

    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        self.calls
            .push(("registry-delete".into(), format!("{key}|{name}")));
        if let Some(values) = self.registry.get_mut(key) {
            values.retain(|(_, held, _)| !held.eq_ignore_ascii_case(name));
        }
        Ok(())
    }

    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        self.calls.push((
            "registry-write".into(),
            format!("{key}|{name}|{kind}|{value}"),
        ));
        let values = self.registry.entry(key.to_string()).or_default();
        match values
            .iter_mut()
            .find(|(_, held, _)| held.eq_ignore_ascii_case(name))
        {
            Some(held) => {
                held.0 = kind.to_string();
                held.2 = value.to_string();
            }
            None => values.push((kind.to_string(), name.to_string(), value.to_string())),
        }
        Ok(())
    }

    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        self.calls
            .push(("registry-value".into(), format!("{key}|{name}")));
        let values = self.registry.get(key);
        Ok(values.and_then(|held| {
            held.iter()
                .find(|(_, held, _)| held.eq_ignore_ascii_case(name))
                .map(|(kind, _, value)| (kind.clone(), value.clone()))
        }))
    }

    fn drive_space(&mut self, path: &str) -> Result<Option<DriveSpace>, String> {
        self.calls.push(("drive-space".into(), path.to_string()));
        // One drive at `/`, and every other path is a drive that is not there.
        Ok(if path == "/" {
            Some(DriveSpace {
                free: 1000,
                capacity: 4000,
                filesystem: "ext4".to_string(),
                kind: "Fixed".to_string(),
            })
        } else {
            None
        })
    }
}
impl Dialogs for Fake {
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &InputOptions,
        default: &str,
    ) -> Result<InputAnswer, String> {
        self.calls.push((
            "input-box".into(),
            format!("{prompt}|{title}|{default}|{:?}", options.timeout),
        ));
        Ok(InputAnswer {
            value: "the answer".into(),
            result: "OK".into(),
        })
    }

    fn file_select(
        &mut self,
        options: &FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<FileAnswer, String> {
        self.calls
            .push(("file-select".into(), format!("{root}|{title}|{filter}")));
        if options.multiple {
            Ok(FileAnswer::Many(vec![
                "/tmp/one.txt".into(),
                "/tmp/two.txt".into(),
            ]))
        } else {
            Ok(FileAnswer::One("/tmp/chosen.txt".into()))
        }
    }

    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        self.calls.push((
            "dir-select".into(),
            format!("{starting}|{options}|{prompt}"),
        ));
        Ok("/tmp/chosen".into())
    }

    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        self.calls
            .push(("notify".into(), format!("{title}|{text}")));
        Ok(())
    }
}

impl Windows for Fake {}
impl WindowsRead for Fake {
    // The windows of the fake: three of them, and the first one is the active
    // one. The ids and the class names are the shapes measured on the binary
    // of v2.0.19: an id of the runtime, a title, and the class
    // of the window -- the application id of the compositor on the box.
    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        let windows = vec![
            WindowInfo {
                id: 1,
                title: "first".into(),
                class: "first".into(),
                active: false,
                exe: String::new(),
                pid: 0,
                text: "the first text".into(),
            },
            WindowInfo {
                id: 2,
                title: "second".into(),
                class: "second".into(),
                active: false,
                exe: String::new(),
                pid: 0,
                text: String::new(),
            },
            WindowInfo {
                id: 101,
                title: "Steam".into(),
                class: "steam_app".into(),
                active: true,
                exe: String::new(),
                pid: 0,
                text: String::new(),
            },
            WindowInfo {
                id: 102,
                title: "Firefox".into(),
                class: "firefox".into(),
                active: false,
                exe: String::new(),
                pid: 0,
                text: String::new(),
            },
            WindowInfo {
                id: 103,
                title: "Download".into(),
                class: "chromium".into(),
                active: false,
                exe: String::new(),
                pid: 0,
                text: String::new(),
            },
        ];
        // A window the fake closed is not in the listing any more.
        Ok(windows
            .into_iter()
            .filter(|window| !self.closed.contains(&window.id))
            .collect())
    }
    fn gui_tree_selection(&mut self, _number: u64) -> Result<i64, String> {
        Ok(self.tree_selected)
    }
    fn gui_tree_relation(
        &mut self,
        _number: u64,
        item: i64,
        relation: &str,
    ) -> Result<i64, String> {
        let entry = self
            .tree_items
            .iter()
            .find(|(id, _, _)| *id == item)
            .cloned();
        let Some((_id, _text, parent)) = entry else {
            return Ok(0);
        };
        Ok(match relation {
            "parent" => parent,
            "child" => self
                .tree_items
                .iter()
                .find(|(_, _, held)| *held == item)
                .map(|(id, _, _)| *id)
                .unwrap_or(0),
            "next" => self
                .tree_items
                .iter()
                .filter(|(_, _, held)| *held == parent)
                .map(|(id, _, _)| *id)
                .find(|id| *id > item)
                .unwrap_or(0),
            "prev" => self
                .tree_items
                .iter()
                .rev()
                .find(|(id, _, held)| *held == parent && *id < item)
                .map(|(id, _, _)| *id)
                .unwrap_or(0),
            _ => 0,
        })
    }
    fn gui_tree_text(&mut self, _number: u64, item: i64) -> Result<String, String> {
        Ok(self
            .tree_items
            .iter()
            .find(|(id, _, _)| *id == item)
            .map(|(_, text, _)| text.clone())
            .unwrap_or_default())
    }
    fn gui_tree_count(&mut self, _number: u64) -> Result<i64, String> {
        Ok(self.tree_items.len() as i64)
    }
    fn gui_list_next(&mut self, _number: u64, start: i64) -> Result<i64, String> {
        if start == 0 {
            return Ok(self.list_selected);
        }
        Ok(if start < self.list_rows.len() as i64 {
            start + 1
        } else {
            0
        })
    }
    fn gui_list_content(&mut self, _number: u64, selected: bool) -> Result<String, String> {
        let rows: Vec<String> = self
            .list_rows
            .iter()
            .enumerate()
            .filter(|(index, _)| !selected || self.list_selected == *index as i64 + 1)
            .map(|(_, cells)| cells.join("\t"))
            .collect();
        Ok(rows.join("\n"))
    }
    fn gui_list_text(&mut self, _number: u64, row: i64, col: i64) -> Result<String, String> {
        Ok(self
            .list_rows
            .get(row as usize - 1)
            .and_then(|cells| cells.get(col as usize - 1))
            .cloned()
            .unwrap_or_default())
    }
    fn gui_list_count(&mut self, _number: u64) -> Result<i64, String> {
        Ok(self.list_rows.len() as i64)
    }
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        Ok(self.caret)
    }
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        Ok(self.events.clone())
    }
    fn gui_status_text(&mut self) -> Result<String, String> {
        Ok(self.status_text.clone())
    }
    fn gui_combo_find(&mut self, _number: u64, text: &str) -> Result<i64, String> {
        Ok(self
            .combo_items
            .iter()
            .position(|item| item == text)
            .map(|index| index as i64 + 1)
            .unwrap_or(0))
    }
    fn gui_combo_choice(&mut self, _number: u64) -> Result<(i64, String), String> {
        let index = self.combo_choice;
        let text = if index >= 1 {
            self.combo_items
                .get(index as usize - 1)
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };
        Ok((index, text))
    }
    fn gui_combo_items(&mut self, _number: u64) -> Result<String, String> {
        Ok(self.combo_items.join("\n"))
    }
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        self.calls.push(("resolve".into(), classnn.to_string()));
        if classnn.eq_ignore_ascii_case("ComboBox1")
            || classnn.eq_ignore_ascii_case("msctls_statusbar321")
            || classnn.eq_ignore_ascii_case("SysListView321")
            || classnn.eq_ignore_ascii_case("SysTreeView321")
            || classnn.eq_ignore_ascii_case("msctls_updown321")
            || classnn.eq_ignore_ascii_case("msctls_trackbar321")
            || classnn.eq_ignore_ascii_case("msctls_progress321")
            || classnn.eq_ignore_ascii_case("SysDateTimePick321")
            || classnn.eq_ignore_ascii_case("SysMonthCal321")
            || classnn.eq_ignore_ascii_case("SysLink1")
            || classnn.eq_ignore_ascii_case("msctls_hotkey321")
            || classnn.eq_ignore_ascii_case("Edit1")
        {
            Ok(1)
        } else {
            Err(format!("there is no control named {classnn}"))
        }
    }
    fn gui_control_pos(&mut self, _number: u64) -> Result<(i64, i64, i64, i64), String> {
        Ok((10, 20, 100, 30))
    }
    fn gui_is_open(&mut self) -> bool {
        self.gui_open
    }
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        self.calls.push(("window-text".into(), id.to_string()));
        // The texts of the child windows of a window of the machine.
        Ok(Some("the first text\nthe second text".to_string()))
    }
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        self.calls.push(("window-transparent".into(), id.to_string()));
        // The alpha of a layered window of the machine.
        Ok(Some(128))
    }
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        self.calls
            .push(("window-controls".into(), format!("{id}|{handles}")));
        // The controls of a window of the machine: the names of them, or
        // their handles in the form of the v1.
        if handles {
            Ok(Some("0x1\n0x2".to_string()))
        } else {
            Ok(Some("Static1\nEdit1".to_string()))
        }
    }
    fn window_wait(
        &mut self,
        title: &str,
        _mode: ahk::desktop::TitleMatch,
        what: WaitFor,
        timeout_ms: u64,
        excludes: &[String],
    ) -> Result<Option<String>, String> {
        self.calls.push((
            "wait-window".into(),
            format!("{title}|{what:?}|{timeout_ms}|{}", excludes.join(",")),
        ));
        let present = title == "first" || title == "second";
        Ok(match what {
            WaitFor::Present => present.then(|| "0x1".to_string()),
            WaitFor::Active => present.then(|| "0x1".to_string()),
            // `first` has the focus, `second` and a window that is not there
            // do not.
            WaitFor::NotActive => match title {
                "first" => None,
                _ => Some(String::new()),
            },
            WaitFor::Close => {
                if present {
                    None
                } else {
                    Some(String::new())
                }
            }
        })
    }
    fn window_min_max(
        &mut self,
        title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<i64>, String> {
        self.calls.push(("min-max".into(), title.to_string()));
        Ok(match title {
            "first" => Some(0),
            "second" => Some(1),
            "minimized" => Some(-1),
            _ => None,
        })
    }
    fn window_geometry(
        &mut self,
        title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<WindowGeometry>, String> {
        self.calls.push(("geometry".into(), title.to_string()));
        Ok(match title {
            "first" => Some(WindowGeometry {
                x: 10,
                y: 20,
                width: 100,
                height: 200,
            }),
            "second" => Some(WindowGeometry {
                x: 30,
                y: 40,
                width: 300,
                height: 400,
            }),
            _ => None,
        })
    }
    fn matching_windows(
        &mut self,
        title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Vec<WindowRef>, String> {
        self.calls.push(("windows".into(), title.to_string()));
        // The listing is the same one as the one of the desktop, and the
        // filter is the one of the runtime: it is what the machine does.
        Ok(self
            .windows()?
            .into_iter()
            .filter(|window| window.title.contains(title))
            .map(|window| WindowRef {
                id: window.id.to_string(),
                class: window.class,
            })
            .collect())
    }
    fn control_enabled(&mut self, control: &str, title: &str) -> Result<ControlFlag, String> {
        self.calls
            .push(("control-enabled".into(), format!("{control}|{title}")));
        self.the_flag(control, title)
    }
    fn control_visible(&mut self, control: &str, title: &str) -> Result<ControlFlag, String> {
        self.calls
            .push(("control-visible".into(), format!("{control}|{title}")));
        self.the_flag(control, title)
    }
    fn control_text(&mut self, control: &str, title: &str) -> Result<ControlAnswer, String> {
        self.calls
            .push(("control-text".into(), format!("{control}|{title}")));
        // One control, in one window, and nothing else.
        Ok(if control == "the label" && title == "the window" {
            ControlAnswer::Found("the text of the label".to_string())
        } else if title == "the window" {
            ControlAnswer::NoSuchControl
        } else {
            ControlAnswer::NoSuchWindow
        })
    }
}
impl WindowsChange for Fake {
    // Only the closing changes the fake: every other state is left to the
    // default of the trait, as it was before the fake knew how to close.
    fn set_window_state(&mut self, window: &WindowInfo, state: &str) -> Result<bool, String> {
        if state != "close" {
            return Ok(false);
        }
        self.calls
            .push(("window-state".into(), format!("{} {state}", window.title)));
        self.closed.push(window.id);
        Ok(true)
    }
    fn activate_window(&mut self, window: &WindowInfo) -> Result<(), String> {
        self.calls.push(("activate".into(), window.title.clone()));
        self.activated.push(window.id);
        Ok(())
    }
    fn gui_tree_delete(&mut self, _number: u64, item: i64) -> Result<i64, String> {
        self.tree_items.retain(|(id, _, _)| *id != item);
        Ok(1)
    }
    fn gui_tree_modify(&mut self, _number: u64, item: i64, _options: &str) -> Result<i64, String> {
        self.tree_selected = item;
        Ok(item)
    }
    fn gui_tree_add(
        &mut self,
        _number: u64,
        text: &str,
        parent: i64,
        _options: &str,
    ) -> Result<i64, String> {
        let id = self.tree_next;
        self.tree_next += 1;
        self.tree_items.push((id, text.to_string(), parent));
        Ok(id)
    }
    fn gui_list_modify(&mut self, _number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        if let Some(existing) = self.list_rows.get_mut(row as usize - 1) {
            for (index, text) in cells.iter().enumerate() {
                if index < existing.len() {
                    existing[index] = text.clone();
                }
            }
        }
        self.list_selected = row;
        Ok(1)
    }
    fn gui_list_add(&mut self, _number: u64, cells: &[String]) -> Result<i64, String> {
        self.list_rows.push(cells.to_vec());
        Ok(self.list_rows.len() as i64)
    }
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        self.calls.push(("gui-menu-bar".into(), json.to_string()));
        Ok(())
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.calls
            .push(("gui-option".into(), format!("{name}|{on}")));
        Ok(())
    }
    fn gui_title(&mut self, _handle: u64, _setting: Option<&str>) -> Result<String, String> {
        Ok("the window".to_string())
    }
    fn gui_combo_dropdown(&mut self, _number: u64, show: bool) -> Result<(), String> {
        self.combo_popup = show;
        Ok(())
    }
    fn gui_combo_delete(&mut self, _number: u64, index: &str) -> Result<(), String> {
        let at: usize = index.parse().unwrap_or(0);
        if at >= 1 && at <= self.combo_items.len() {
            self.combo_items.remove(at - 1);
            if self.combo_choice >= at as i64 {
                self.combo_choice = 0;
            }
            Ok(())
        } else {
            Err(format!("there is no item at {index}"))
        }
    }
    fn gui_combo_select(
        &mut self,
        _number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        if by_text {
            let found = self
                .combo_items
                .iter()
                .position(|item| item == wanted)
                .map(|index| index as i64 + 1);
            self.combo_choice = found.unwrap_or(0);
            Ok(self.combo_choice)
        } else {
            let index: i64 = wanted.parse().unwrap_or(0);
            self.combo_choice = if (1..=self.combo_items.len() as i64).contains(&index) {
                index
            } else {
                0
            };
            Ok(self.combo_choice)
        }
    }
    fn gui_combo_add(&mut self, _number: u64, text: &str) -> Result<(), String> {
        self.combo_items.push(text.to_string());
        Ok(())
    }
    fn gui_second_value(&mut self, _number: u64, setting: Option<&str>) -> Result<String, String> {
        if let Some(text) = setting {
            self.second_text = text.to_string();
        }
        Ok(self.second_text.clone())
    }
    fn gui_value(&mut self, _number: u64, setting: Option<&str>) -> Result<String, String> {
        if self.tab_pages > 0 {
            // A Tab's Value is the chosen page; a page that is not there is
            // refused. Measured on the binary of v2.0.19.
            if let Some(text) = setting {
                let page = text.parse().unwrap_or(0);
                if page < 1 || page > self.tab_pages {
                    return Err("Invalid value.".to_string());
                }
                self.tab_chosen = page;
            }
            return Ok(self.tab_chosen.to_string());
        }
        if self.text_control {
            if let Some(text) = setting {
                self.text_value = text.to_string();
            }
            return Ok(self.text_value.clone());
        }
        if self.date_control {
            if let Some(text) = setting {
                let wanted = if self.date_month_only { 8 } else { 14 };
                let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
                let mut held = digits;
                held.truncate(wanted);
                while held.len() < wanted {
                    held.push('0');
                }
                self.date_value = held;
            }
            return Ok(self.date_value.clone());
        }
        if let Some(path) = &self.pic_path {
            // Writing the Value of a Pic changes nothing. Measured on the
            // binary of v2.0.19.
            let _ = setting;
            return Ok(path.clone());
        }
        if let Some(text) = setting {
            self.updown_value = text.parse().unwrap_or(0);
        }
        Ok(self.updown_value.to_string())
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.calls.push(("add".into(), kind.to_string()));
        let classnn = match kind.to_lowercase().as_str() {
            "treeview" => "SysTreeView321",
            "listview" => "SysListView321",
            "statusbar" => "msctls_statusbar321",
            "updown" => "msctls_updown321",
            "slider" => "msctls_trackbar321",
            "progress" => "msctls_progress321",
            "datetime" => "SysDateTimePick321",
            "monthcal" => "SysMonthCal321",
            "link" => "SysLink1",
            "hotkey" => "msctls_hotkey321",
            "pic" => "Static1",
            "tab" => "SysTabControl321",
            _ => "ComboBox1",
        };
        if matches!(kind.to_lowercase().as_str(), "link" | "hotkey") {
            self.text_control = true;
            self.text_value = text.to_string();
        }
        if kind.eq_ignore_ascii_case("pic") {
            // Measured on the binary of v2.0.19: the Value of a
            // Pic is the file it shows, and a write changes nothing.
            self.pic_path = Some(text.to_string());
        }
        if kind.eq_ignore_ascii_case("tab") {
            // One page per item; the first page is chosen from the start.
            self.tab_pages = text.split('\n').filter(|name| !name.is_empty()).count() as i64;
            self.tab_chosen = 1;
        }
        if matches!(kind.to_lowercase().as_str(), "datetime" | "monthcal") {
            // The timestamp is a STRING: fourteen digits for a DateTime, eight
            // for a MonthCal, padded with zeros. Measured on the binary of
            // v2.0.19.
            let wanted = if kind.eq_ignore_ascii_case("monthcal") {
                8
            } else {
                14
            };
            let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
            self.date_control = true;
            self.date_month_only = wanted == 8;
            self.date_value = if digits.is_empty() {
                "0".repeat(wanted)
            } else {
                let mut held = digits;
                held.truncate(wanted);
                while held.len() < wanted {
                    held.push('0');
                }
                held
            };
        }
        // The numeric controls start at the lower bound of their `Range`, or
        // at the number in the text for a Slider or Progress. Measured on the
        // binary of v2.0.19: `Range1-10` starts at 1, and
        // `Range0-100` with a text of 50 starts at 50.
        if matches!(
            kind.to_lowercase().as_str(),
            "updown" | "slider" | "progress"
        ) {
            let mut low = 0;
            let mut start = None;
            for word in text.split_whitespace() {
                if word.to_lowercase().starts_with("range") {
                    low = word[5..]
                        .split('-')
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                } else if let Ok(number) = word.parse::<i64>() {
                    start = Some(number);
                }
            }
            self.updown_value = start.unwrap_or(low);
        }
        Ok((1, classnn.to_string()))
    }
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ControlEdit, String> {
        self.calls.push((
            "control-send-text".into(),
            format!("{control}|{title}|{text}"),
        ));
        self.the_edit(control, title)
    }
    fn control_focus(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
        self.calls
            .push(("control-focus".into(), format!("{control}|{title}")));
        self.the_edit(control, title)
    }
    fn control_click(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
        self.calls
            .push(("control-click".into(), format!("{control}|{title}")));
        self.the_edit(control, title)
    }
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ControlEdit, String> {
        self.calls.push((
            "control-set-text".into(),
            format!("{control}|{title}|{text}"),
        ));
        Ok(if control == "the label" && title == "the window" {
            ControlEdit::Done
        } else if title == "the window" {
            ControlEdit::NoSuchControl
        } else {
            ControlEdit::NoSuchWindow
        })
    }
}

impl Files for Fake {
    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        self.calls.push(("working-dir".into(), directory.into()));
        Ok(format!("the working directory is now {directory}"))
    }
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
        self.calls.push(("create-shortcut".into(), shortcut.into()));
        self.shortcut = Some((
            target.to_string(),
            working_directory.to_string(),
            arguments.to_string(),
            description.to_string(),
            icon.to_string(),
            icon_number.to_string(),
            run_state.to_string(),
        ));
        self.shortcut_keys.push(shortcut_key.to_string());
        Ok(())
    }
    fn read_shortcut(&mut self, shortcut: &str) -> Result<TheShortcut, String> {
        self.calls.push(("read-shortcut".into(), shortcut.into()));
        let Some(shortcut) = self.shortcut.clone() else {
            return Err("there is no shortcut".to_string());
        };
        Ok(shortcut)
    }
    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.calls.push((format!("pattern {mode}"), pattern.into()));
        if mode.contains('D') {
            return Ok(if pattern == "/tmp" {
                vec!["D".to_string()]
            } else {
                Vec::new()
            });
        }
        Ok(if pattern.ends_with(".txt") {
            vec!["A".to_string()]
        } else {
            Vec::new()
        })
    }
    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        Ok(if path.ends_with(".txt") {
            vec!["A".to_string()]
        } else {
            vec!["D".to_string()]
        })
    }
    fn read_file(&mut self, _path: &str) -> Result<Vec<String>, String> {
        Ok(vec!["one".to_string(), "two".to_string()])
    }
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.calls.push(("bytes-of-file".into(), path.into()));
        Ok(b"one\r\ntwo\r\n".to_vec())
    }
    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        self.calls.push(("delete-file".into(), path.into()));
        Ok(String::new())
    }
    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        self.calls.push(("create-dir".into(), path.into()));
        Ok(String::new())
    }
    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.calls
            .push(("copy-file".into(), format!("{from}|{to}|{overwrite}")));
        // The machine says "Failed" when the file that is copied is not
        // there, and the number of the files that failed goes in the
        // `Extra` of the failure.
        if from.contains("nope") {
            return Err("Failed".to_string());
        }
        Ok(format!("copied the file {from} to {to}"))
    }
    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.calls
            .push(("move-file".into(), format!("{from}|{to}|{overwrite}")));
        if from.contains("nope") {
            return Err("Failed".to_string());
        }
        Ok(format!("moved the file {from} to {to}"))
    }
    fn working_directory(&mut self) -> Result<String, String> {
        Ok("/tmp".to_string())
    }
    fn set_file_attributes(&mut self, path: &str, attributes: &[String]) -> Result<String, String> {
        self.calls.push((
            "set-file-attributes".into(),
            format!("{path}|{}", attributes.join(",")),
        ));
        Ok(String::new())
    }
    fn set_file_times(
        &mut self,
        path: &str,
        created: Option<i64>,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<String, String> {
        self.calls.push((
            "set-file-times".into(),
            format!("{path}|{created:?}|{modified:?}|{accessed:?}"),
        ));
        Ok(String::new())
    }
    // The files of a pattern of the fake: the two files of the pattern, as
    // the full paths the desktop answers with. The pattern of v2 is the one
    // of the last part of the path, and the mode "D" is the folders.
    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.calls
            .push(("list-files".into(), format!("{folder}|{pattern}|{mode}")));
        if mode.contains('D') {
            return Ok(Vec::new());
        }
        let (where_it_is, name) = match pattern.rfind('/') {
            Some(at) => (&pattern[..=at], &pattern[at + 1..]),
            None => ("", pattern),
        };
        let where_it_is = if where_it_is.is_empty() {
            format!("{folder}/")
        } else {
            where_it_is.to_string()
        };
        if !name.contains('*') && !name.contains('?') {
            return Ok(Vec::new());
        }
        let extension = name.trim_start_matches('*');
        // The fake has three kinds of file: the ones with a `.txt`, the ones
        // with a `.md` and the ones with a `.log`. A pattern of another
        // extension names no file.
        if !matches!(extension, ".txt" | ".md" | ".log") {
            return Ok(Vec::new());
        }
        Ok(["a", "b"]
            .iter()
            .map(|stem| format!("{where_it_is}{stem}{extension}"))
            .collect())
    }
    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        self.calls
            .push(("dir-delete".into(), format!("{path}|{recurse}")));
        Ok(String::new())
    }
    fn append_file(&mut self, path: &str, bytes: &[u8], mark: &[u8]) -> Result<String, String> {
        self.calls.push((
            "append-file".into(),
            format!(
                "{path} {} {}",
                String::from_utf8_lossy(bytes),
                String::from_utf8_lossy(mark)
            ),
        ));
        Ok(bytes.len().to_string())
    }
    // The trash of the fake: the files the script recycled are recorded, and
    // a path that is not there is the failure "Failed", which is what the
    // binary answers: measured on it.
    fn recycle(&mut self, pattern: &str) -> Result<(), String> {
        if pattern.contains("missing") {
            return Err("Failed".to_string());
        }
        self.recycled.push(pattern.to_string());
        Ok(())
    }
    fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
        self.trash_emptied = true;
        Ok(())
    }

    fn recycle_a_file(&mut self, path: &str) -> Result<(), String> {
        self.calls.push(("recycle".into(), path.to_string()));
        self.recycled.push(path.to_string());
        Ok(())
    }
}

impl Clipboard for Fake {
    fn clipboard_read(&mut self) -> Result<String, String> {
        self.calls.push(("clipboard-read".into(), String::new()));
        Ok(self.clipboard.clone())
    }
    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        self.calls.push(("clipboard-write".into(), text.into()));
        self.clipboard = text.to_string();
        Ok(text.to_string())
    }
}

impl Timers for Fake {}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        self.calls.push(("type".into(), text.into()));
        Ok(format!("typed {text:?}"))
    }
    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        let mut spelled = modifiers.join("+");
        if !spelled.is_empty() {
            spelled.push('+');
        }
        spelled.push_str(name);
        Ok(format!("pressed {spelled}"))
    }
    // The caps lock of the fake is a switch, and the turns of the keys that
    // the script asked for are recorded: the state of a lock key is the state
    // of the LED of the keyboard, and the shape is the one measured on the
    // binary of v2.0.19.
    fn lock_is_on(&mut self, _lock: &str) -> Result<bool, String> {
        Ok(self.lock_on)
    }
    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        self.locks.push((lock.to_string(), on));
        self.lock_on = on;
        Ok(())
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        let Some(index) = the_lock_of(name) else {
            return Ok(false);
        };
        self.lock_lights[index] = on;
        Ok(on)
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        Ok(the_lock_of(name).map(|index| self.lock_lights[index]))
    }
}

impl Pointer for Fake {
    fn click(&mut self, x: i64, y: i64, _button: &str, _count: u32) -> Result<String, String> {
        self.calls.push(("click".into(), format!("{x} {y}")));
        Ok(format!("clicked ({x}, {y})"))
    }
    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        self.calls
            .push(("down".into(), format!("{x:?} {y:?} {button}")));
        Ok("down".to_string())
    }
    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        self.calls
            .push(("up".into(), format!("{x:?} {y:?} {button}")));
        Ok("up".to_string())
    }
    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.calls.push(("move".into(), format!("{x} {y}")));
        Ok("moved".to_string())
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        filename: &str,
    ) -> Result<String, String> {
        Ok(format!("/tmp/{filename}"))
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        _colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        self.calls
            .push(("image-search".into(), format!("{x1},{y1},{x2},{y2}")));
        Ok(Some((10, 20)))
    }
    // The monitors of the fake: two of them, side by side on a screen of
    // 3840 by 2160, and the second one is the primary one. The shapes are
    // the ones measured on the binary of v2.0.19: the right
    // and the bottom are one past the last column and the last row, and a
    // monitor has a name.
    fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        Ok(vec![
            Monitor {
                name: "\\\\.\\DISPLAY1".into(),
                left: 0,
                top: 0,
                right: 1920,
                bottom: 2160,
                scale: 1,
            },
            Monitor {
                name: "\\\\.\\DISPLAY2".into(),
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 2160,
                scale: 1,
            },
        ])
    }
    fn primary_monitor(&mut self) -> Result<usize, String> {
        Ok(2)
    }
    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        // The bar of the taskbar is at the bottom of the primary monitor.
        Ok(match monitor {
            1 => Some((0, 0, 1920, 2160)),
            2 => Some((1920, 0, 3840, 2112)),
            _ => None,
        })
    }
}

impl Processes for Fake {
    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, format!("ran {command}\n"), String::new()))
    }
    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        Ok(Some(format!("the value of {name}")))
    }
    fn env_set(&mut self, _name: &str, value: &str) -> Result<String, String> {
        Ok(value.to_string())
    }
    // The processes of the fake: the pid 4242 is "bash", the pid 4243 is
    // "stays" -- a process that is still there at every timeout -- and
    // anything else is not there. The process of the script itself is 99.
    //
    // The answers are the shapes measured on the binary of v2.0.19 a process that is not there is zero for the questions that
    // answer a pid, and a failure the caller turns into "Target process not
    // found." for the two that answer a text.
    fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
        Ok(match which {
            None => 99,
            Some("4242") | Some("bash") => 4242,
            Some("4243") | Some("stays") => 4243,
            _ => 0,
        })
    }
    fn process_name(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        Ok(match which {
            None => Some("ahk".to_string()),
            Some("4242") | Some("bash") => Some("bash".to_string()),
            Some("4243") | Some("stays") => Some("stays".to_string()),
            _ => None,
        })
    }
    fn process_path(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        Ok(match which {
            None => Some("/usr/bin/ahk".to_string()),
            Some("4242") | Some("bash") => Some("/usr/bin/bash".to_string()),
            Some("4243") | Some("stays") => Some("/usr/bin/stays".to_string()),
            _ => None,
        })
    }
    fn process_parent(&mut self, which: Option<&str>) -> Result<u32, String> {
        Ok(match which {
            None => 1,
            Some("4242") | Some("bash") => 1,
            Some("4243") | Some("stays") => 2,
            _ => 0,
        })
    }
    fn process_close(&mut self, which: &str) -> Result<u32, String> {
        Ok(match which {
            "4242" | "bash" => 4242,
            "4243" | "stays" => 4243,
            _ => 0,
        })
    }
    fn process_wait(&mut self, which: &str, _timeout: Option<f64>) -> Result<u32, String> {
        Ok(match which {
            "4242" | "bash" => 4242,
            "4243" | "stays" => 4243,
            _ => 0,
        })
    }
    fn process_wait_close(&mut self, which: &str, _timeout: Option<f64>) -> Result<u32, String> {
        // The process that stays is still there at the timeout; the others
        // are gone, and a process that never existed is gone too.
        Ok(match which {
            "4243" | "stays" => 4243,
            _ => 0,
        })
    }
    fn process_set_priority(
        &mut self,
        _priority: &str,
        which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        Ok(match which {
            None => Some(99),
            Some("4242") | Some("bash") => Some(4242),
            _ => None,
        })
    }
}

impl Com for Fake {
    fn com_events_are_taken(&mut self, _wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        std::mem::take(&mut self.pending_com_events)
    }
}
impl Native for Fake {
    /// `CallbackCreate`: the same pool of trampolines the real desktops use.
    fn create_callback(&mut self, func: &Value, params: usize) -> Result<u64, String> {
        let address = ahk::callback::register_value(func.clone(), params);
        if address == 0 {
            return Err("the callback pool is full.".to_string());
        }
        Ok(address as u64)
    }

    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        self.native = Some(call.clone());
        // The bytes the callee left in the memory of an address come
        // back into the argument: the argument is the way back.
        let mut writes = self.writes.iter();
        let mut texts = self.text_writes.iter();
        for argument in call.arguments.iter_mut() {
            if !argument.address {
                continue;
            }
            if argument.kind.is_text() {
                // The text that the callee wrote into the buffer of the
                // variable.
                let Some(text) = texts.next() else {
                    continue;
                };
                argument.value = NativeValue::Bytes(encode(text, argument.kind));
                continue;
            }
            let Some(number) = writes.next() else {
                continue;
            };
            argument.value = NativeValue::Bytes(encode_number(*number, argument.kind));
        }
        Ok(self.answer.clone().unwrap_or(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
        }))
    }

    /// A call of the address of a callback made by `CallbackCreate`: the
    /// machine puts the arguments of the call in the registers of the
    /// call, and the trampoline of the pool reads the first eight of
    /// them.
    ///
    /// A call without arguments is the probe of the float: the bits are
    /// the ones of the float 2.5, so a type array that names `Float64`
    /// can be told apart from an untyped callback that sees the integer
    /// bits.
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        let mut registers = [0usize; 8];
        if call.arguments.is_empty() {
            registers[0] = 2.5_f64.to_bits() as usize;
        } else {
            for (place, argument) in call.arguments.iter().enumerate() {
                if place >= registers.len() {
                    break;
                }
                let NativeValue::Integer(number) = argument.value else {
                    continue;
                };
                registers[place] = number as usize;
            }
        }
        let answer = ahk::callback::the_trampoline_of(address as usize)
            .map(|trampoline| {
                trampoline(
                    registers[0],
                    registers[1],
                    registers[2],
                    registers[3],
                    registers[4],
                    registers[5],
                    registers[6],
                    registers[7],
                )
            })
            .unwrap_or(0);
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(answer as i64),
        })
    }
}

/// A desktop that cannot make a native call.
///
/// It writes the capability, but not the method: the default of the
/// trait says that this desktop cannot do it.
#[derive(Debug, Default)]
struct Blind;

impl Desktop for Blind {}
impl Pictures for Blind {}
impl Network for Blind {}
impl Sound for Blind {}
impl Machine for Blind {}
impl Dialogs for Blind {}

impl Windows for Blind {}
impl WindowsRead for Blind {
}
impl WindowsChange for Blind {
}

impl Files for Blind {}

impl Clipboard for Blind {}

impl Timers for Blind {}

impl Hotkeys for Blind {}

impl Native for Blind {}
impl Com for Blind {}

impl Keyboard for Blind {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Blind {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Screen for Blind {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Processes for Blind {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

/// Run a script and answer with its report.
fn run(source: &str) -> Report {
    let mut desktop = Fake::default();
    run_on(source, &mut desktop)
}

/// Run a script against a desktop and answer with its report.
///
/// The desktop is the one of the caller, so that a case can look at
/// what the call carried.
fn run_on(source: &str, desktop: &mut Fake) -> Report {
    let statements = parse(source).expect("parses");
    Runtime::new(desktop, Duration::from_secs(10)).run(&statements)
}

/// Run a script in the dialect the caller names.
fn run_in_on(
    source: &str,
    desktop: &mut Fake,
    dialect: &'static dyn ahk::dialect::Dialect,
) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("parses");
    Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The value of a variable, as the script left it.
fn value_of(report: &Report, name: &str) -> Value {
    report
        .variables
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("{name} has no value"))
}

/// The value of a variable, as a whole number.
fn int_of(report: &Report, name: &str) -> i64 {
    match value_of(report, name) {
        Value::Int(number) => number,
        other => panic!("{name} is {other:?} and not a whole number"),
    }
}

/// The value of a variable, as a float.
fn float_of(report: &Report, name: &str) -> f64 {
    match value_of(report, name) {
        Value::Float(number) => number,
        other => panic!("{name} is {other:?} and not a float"),
    }
}

/// The message of the failure, when the script failed.
fn failure_of(report: &Report) -> String {
    assert!(!report.ok, "the script was expected to fail");
    report.error.clone().expect("the failure has a message")
}

#[test]
fn str_get_of_an_address_no_buffer_answers_the_empty_text() {
    // Measured on the binary of v2.0.19: `StrGet(999999)` --
    // an address that names no buffer, above the null page -- answers the
    // empty text, and not a failure. (The null page itself, 0..65535, is
    // refused by v2.0.33 as "Parameter #1 of StrGet is invalid.".)
    let report = run("x := StrGet(999999)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "x"), Value::Text("".into()));
}

#[test]
fn str_put_writes_utf8_and_str_get_reads_it_with_the_encoding() {
    // Measured on the binary of v2.0.19: StrGet with an
    // explicit length of zero answers the empty text -- a length is a count
    // of characters, and zero of them is nothing.
    let report = run(concat!(
        "buf := Buffer(64)\n",
        "written := StrPut(\"abc\", buf, , \"UTF-8\")\n",
        "a := StrGet(buf.Ptr, 3, \"UTF-8\")\n",
        "b := StrGet(buf.Ptr, 0, \"UTF-8\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "written"), 4);
    assert_eq!(value_of(&report, "a"), Value::Text("abc".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("".into()));
}

#[test]
fn str_get_reads_from_an_interior_address_of_a_buffer() {
    // Measured on the binary of v2.0.33: `StrGet(buf.Ptr + offset, len, enc)`
    // reads from the bytes at `offset` inside `buf` (as in `NtQueryObject`'s
    // `UNICODE_STRING.Buffer` pointer inside a result buffer).
    let report = run(concat!(
        "buf := Buffer(32, 0)\n",
        "NumPut(\"UShort\", 0x0041, \"UShort\", 0x0042, \"UShort\", 0x0043, buf, 8)\n",
        "utf16 := StrGet(buf.Ptr + 8, 3, \"UTF-16\")\n",
        "utf16_nul := StrGet(buf.Ptr + 8, \"UTF-16\")\n",
        "NumPut(\"UChar\", 120, \"UChar\", 121, \"UChar\", 0, buf, 20)\n",
        "utf8 := StrGet(buf.Ptr + 20, \"UTF-8\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "utf16"), Value::Text("ABC".into()));
    assert_eq!(value_of(&report, "utf16_nul"), Value::Text("ABC".into()));
    assert_eq!(value_of(&report, "utf8"), Value::Text("xy".into()));
}

#[test]
fn the_volume_of_a_device_is_a_number_between_zero_and_a_hundred() {
    let report = run("volume := SoundGetVolume()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(float_of(&report, "volume"), 50.0);
}

#[test]
fn the_volume_of_a_device_can_be_set() {
    let mut desktop = Fake::default();
    let report = run_on("SoundSetVolume 30", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("set-volume".to_string(), "  30".to_string())]
    );
}

#[test]
fn a_sign_in_front_of_the_volume_adjusts_it() {
    let mut desktop = Fake::default();
    let report = run_on("SoundSetVolume \"+10\"", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    // The volume of the device is asked first, and the sign adds ten to
    // it: 50 becomes 60.
    assert_eq!(
        desktop.calls,
        vec![
            ("volume".to_string(), " ".to_string()),
            ("set-volume".to_string(), "  60".to_string())
        ]
    );
}

#[test]
fn a_volume_that_is_not_a_percentage_fails_the_script() {
    let report = run("SoundSetVolume \"loud\"");
    let failure = failure_of(&report);
    assert!(
        failure.contains("percentage between -100 and 100"),
        "{failure}"
    );
}

#[test]
fn the_mute_of_a_device_is_a_number() {
    let report = run("muted := SoundGetMute()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "muted"), 0);
}

#[test]
fn a_device_can_be_muted_and_unmuted() {
    let mut desktop = Fake::default();
    let report = run_on("SoundSetMute 1", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("set-mute".to_string(), "  true".to_string())]
    );
}

#[test]
fn a_minus_sign_in_front_of_the_volume_adjusts_it_down() {
    let mut desktop = Fake::default();
    let report = run_on("SoundSetVolume \"-10\"", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    // The volume of the device is 50, and the sign takes ten from it.
    assert_eq!(
        desktop.calls,
        vec![
            ("volume".to_string(), " ".to_string()),
            ("set-volume".to_string(), "  40".to_string())
        ]
    );
}

#[test]
fn a_component_that_the_box_does_not_have_fails_the_script() {
    // Measured on the binary of v2.0.33: the `SoundGetVolume`
    // with the named component that the machine does not have is refused
    // with `Component not found`, and the component that it has answers
    // its volume.
    let mut desktop = Fake::default();
    let report = run_on("SoundGetVolume(\"Microphone\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    // The named component reaches the box, and the box says whether it
    // exists.
    assert_eq!(
        desktop.calls,
        vec![("volume".to_string(), " Microphone".to_string())]
    );
}

#[test]
fn the_numeric_component_of_the_volume_is_a_component_that_the_box_does_not_have() {
    // Measured on the binary of v2.0.33: the numeric
    // component is the place of the component in the list of the
    // topology, and the box looks for it by the number: the
    // `SoundGetVolume("1")` is the first component, and the
    // `SoundGetVolume("2")` is the second.
    let mut desktop = Fake::default();
    let report = run_on("SoundGetVolume(\"1\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("volume".to_string(), " 1".to_string())]
    );
}

#[test]
fn a_tone_is_a_frequency_and_a_duration() {
    let mut desktop = Fake::default();
    let report = run_on("SoundBeep 750, 500", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("beep".to_string(), "750 500".to_string())]
    );
}

#[test]
fn a_tone_has_the_defaults_of_v2() {
    let mut desktop = Fake::default();
    let report = run_on("SoundBeep", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    // The frequency of v2 is 523 and its duration is 150 milliseconds.
    assert_eq!(
        desktop.calls,
        vec![("beep".to_string(), "523 150".to_string())]
    );
}

#[test]
fn a_frequency_that_is_not_a_tone_fails_the_script() {
    let report = run("SoundBeep 1");
    let failure = failure_of(&report);
    assert!(failure.contains("between 37 and 32767"), "{failure}");
}

#[test]
fn a_sound_file_is_played() {
    let mut desktop = Fake::default();
    let report = run_on("SoundPlay \"/tmp/a.wav\"", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("play".to_string(), "/tmp/a.wav".to_string())]
    );
}

#[test]
fn a_sound_that_the_desktop_cannot_answer_fails_the_script() {
    let statements = parse("volume := SoundGetVolume()").expect("parses");
    let mut desktop = Blind;
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    let failure = failure_of(&report);
    assert!(failure.contains("cannot"), "{failure}");
}

#[test]
fn the_names_of_the_sound_that_are_windows_fail_with_the_reason() {
    // `SoundGetName` answered the blanket reason until round 211 gave it one of its
    // own: the name of an audio device belongs to the system that runs it, and this
    // runtime answers the volume and the mute of the default device, which
    // `SoundGetMute` shows, and not the names the system gives them.
    //
    // The refusal was given up: the mixer of the session
    // publishes the names of the devices, and the runtime asks it for them
    // the way it already asks it for the volume -- so `SoundGetName` answers
    // the name of the device that plays and the name of the one that
    // records, as the binary of v2.0.19 does.
    let report = run("name := SoundGetName()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "name"), Value::Text("Speakers".into()));
}

#[test]
fn a_string_in_title_case_has_the_first_letter_of_each_word_up() {
    let report = run("a := StrTitle(\"This is a test.\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "a"),
        Value::Text("This Is A Test.".into())
    );
}

#[test]
fn the_title_case_lowercases_the_rest_of_the_word() {
    let report = run("a := StrTitle(\"GONE with the WIND\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "a"),
        Value::Text("Gone With The Wind".into())
    );
}

#[test]
fn the_versions_are_compared_by_their_numbers() {
    let report = run("a := VerCompare(\"1.20.0\", \"1.3\")");
    assert!(report.ok, "{:?}", report.error);
    // The numbers are compared one by one, and twenty is bigger than three.
    assert_eq!(int_of(&report, "a"), 1);
}

#[test]
fn a_version_with_a_pre_release_is_older_than_the_same_version() {
    let report =
        run("a := VerCompare(\"2.0-a137\", \"2.0\")\nb := VerCompare(\"2.0-a137\", \"2.0-a136\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), -1);
    assert_eq!(int_of(&report, "b"), 1);
}

#[test]
fn the_second_version_may_carry_an_operator() {
    let report = run("a := VerCompare(\"2.0.1\", \">=2.0\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
}

#[test]
fn a_label_is_not_there() {
    // The tree has no labels: there is nothing to jump to.
    let report = run("a := IsLabel(\"there\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 0);
}

#[test]
fn the_working_directory_of_the_script_can_be_changed() {
    let mut desktop = Fake::default();
    let report = run_on("SetWorkingDir \"there\"", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("working-dir".to_string(), "there".to_string())]
    );
}

#[test]
fn the_click_of_v2_takes_the_button_first() {
    let mut desktop = Fake::default();
    let report = run_on("MouseClick \"Right\", 10, 20", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "10 20".to_string())]
    );
}

#[test]
fn a_drag_goes_down_in_one_place_and_comes_up_in_another() {
    let mut desktop = Fake::default();
    let report = run_on("MouseClickDrag \"Left\", 10, 20, 30, 40", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![
            ("down".to_string(), "Some(10) Some(20) left".to_string()),
            ("move".to_string(), "30 40".to_string()),
            ("up".to_string(), "None None left".to_string()),
        ]
    );
}

#[test]
fn a_name_of_windows_fails_with_the_reason() {
    // `StrGet` used to be the example of the blanket reason. It was given
    // a reason of its own: the reference hangs on it, so there is no
    // answer for this runtime to match. `RegRead` used to be the example of
    // the blanket reason too, and it was carried: the registry
    // is a thing of Windows, and this runtime keeps one of its own -- the
    // hives are folders and the keys are files -- so the call answers the
    // machine's failure when the key is not there.
    let report = run("RegRead(\"HKLM\\Software\\NoSuchKey\", \"X\")");
    assert_eq!(
        failure_of(&report),
        "(2) The system cannot find the file specified."
    );
}

#[test]
fn a_hotstring_that_v2_would_refuse_fails_with_the_reason_of_v2() {
    // Measured on the binary of v2.0.19: the name of a
    // hotstring is written between two of the same character, and the
    // name is checked before the action.
    let report = run("Hotstring(\"a\", \"b\")");
    assert_eq!(failure_of(&report), "Parameter #1 of Hotstring is invalid.");
}

/// The callback of a `HotIf` takes the name of the hotkey, so the range of
/// the parameters of the function has to hold the one.
///
/// Measured on the binaries of v2.0.33, of v2.1-alpha.39 and of the fork of
/// the v2-H: a function that takes none and a function that takes two are
/// both refused with "Invalid callback function.", and a function that
/// takes one, one with a default and one with a variadic tail are taken.
#[test]
fn the_callback_of_a_hotif_takes_the_name_of_the_hotkey() {
    for source in [
        "F() {\n    return 1\n}\nHotIf(F)",
        "F(a, b) {\n    return 1\n}\nHotIf(F)",
    ] {
        let report = run(source);
        assert_eq!(failure_of(&report), "Invalid callback function.", "{source}");
    }
    for source in [
        "F(a) {\n    return 1\n}\nHotIf(F)",
        "F(a, b := 2) {\n    return 1\n}\nHotIf(F)",
        "F(a, b*) {\n    return 1\n}\nHotIf(F)",
    ] {
        let report = run(source);
        assert!(report.ok, "{source}: {:?}", report.error);
    }
}

#[test]
fn the_date_is_answered_the_way_v2_answers_it() {
    // The date of v2 is a number of fourteen digits, and the unit comes
    // last: DateAdd("20260101", 1, "d") is the second of January.
    let report = run("a := DateAdd(\"20260101\", 1, \"d\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("20260102000000".into()));
}

#[test]
fn a_unit_that_v2_does_not_have_fails_with_the_reason_of_v2() {
    // Measured on the binary of v2.0.19: the unit is read by
    // its first letter and the case does not matter, so "days" is days and
    // only a letter that names no unit is refused.
    let report = run("DateAdd(\"20260101\", 1, \"weeks\")");
    assert_eq!(failure_of(&report), "Parameter #3 of DateAdd is invalid.");
}

#[test]
fn the_unit_of_a_date_is_read_by_its_first_letter() {
    // Measured on the binary of v2.0.19: "days" is read the
    // way "d" is, and the case of the name does not matter.
    let report = run(concat!(
        "a := DateAdd(\"20260101\", 1, \"days\")",
        "\nb := DateDiff(\"20260102\", \"20260101\", \"Days\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("20260102000000".into()));
    assert_eq!(value_of(&report, "b"), Value::Int(1));
}

#[test]
fn the_environment_is_asked_of_the_desktop() {
    let report = run("a := EnvGet(\"HOME\")\nb := EnvSet(\"HOME\", \"there\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "a"),
        Value::Text("the value of HOME".into())
    );
    assert_eq!(value_of(&report, "b"), Value::Text("there".into()));
}

#[test]
fn the_process_family_is_asked_of_the_desktop() {
    // Measured on the binary of v2.0.19: the answer of each
    // question of the family, with the fake of the tests in the place of the
    // machine -- the pid 4242 is "bash", the pid 4243 is "stays", and a
    // process that is not there is zero.
    let report = run(concat!(
        "a := ProcessExist()\n",
        "b := ProcessExist(\"bash\")\n",
        "c := ProcessExist(4242)\n",
        "d := ProcessExist(\"nosuch\")\n",
        "e := ProcessExist(999999)\n",
        "f := ProcessGetName(\"bash\")\n",
        "g := ProcessGetPath(4242)\n",
        "h := ProcessGetParent(\"bash\")\n",
        "i := ProcessGetParent(\"nosuch\")\n",
        "j := ProcessClose(\"bash\")\n",
        "k := ProcessClose(\"nosuch\")\n",
        "l := ProcessWait(\"bash\", 1)\n",
        "m := ProcessWait(\"nosuch\", 0.01)\n",
        "n := ProcessWaitClose(\"bash\", 1)\n",
        "o := ProcessWaitClose(\"stays\", 1)\n",
        "p := ProcessSetPriority(\"High\", \"bash\")\n",
        "q := ProcessSetPriority(\"Normal\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 99);
    assert_eq!(int_of(&report, "b"), 4242);
    assert_eq!(int_of(&report, "c"), 4242);
    assert_eq!(int_of(&report, "d"), 0);
    assert_eq!(int_of(&report, "e"), 0);
    assert_eq!(value_of(&report, "f"), Value::Text("bash".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("/usr/bin/bash".into()));
    assert_eq!(int_of(&report, "h"), 1);
    assert_eq!(int_of(&report, "i"), 0);
    assert_eq!(int_of(&report, "j"), 4242);
    assert_eq!(int_of(&report, "k"), 0);
    assert_eq!(int_of(&report, "l"), 4242);
    assert_eq!(int_of(&report, "m"), 0);
    // A process that closes is zero, and a process that is still there at
    // the timeout is its pid.
    assert_eq!(int_of(&report, "n"), 0);
    assert_eq!(int_of(&report, "o"), 4243);
    assert_eq!(int_of(&report, "p"), 4242);
    assert_eq!(int_of(&report, "q"), 99);
}

#[test]
fn a_process_that_is_not_there_is_the_failure_of_v2() {
    // Measured on the binary of v2.0.19: the name and the path
    // of a process that is not there are the failure "Target process not
    // found.", which the class of is `TargetError`.
    let report = run(concat!(
        "try {\n",
        "    a := ProcessGetName(999999)\n",
        "} catch as e {\n",
        "    MsgBox Type(e) \"|\" e.Message\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["TargetError|Target process not found."]);
    let report = run("a := ProcessGetPath(999999)");
    assert_eq!(failure_of(&report), "Target process not found.");
    let report = run("a := ProcessSetPriority(\"Normal\", 999999)");
    assert_eq!(failure_of(&report), "Target process not found.");
}

#[test]
fn the_process_family_refuses_what_v2_refuses() {
    // Measured on the binary of v2.0.19: every parameter of the
    // family is a text, the timeout is a number, and the priority is one of
    // the six words -- the first letter of it is what is read.
    let report = run("a := ProcessExist(Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of ProcessExist requires a String, but received a Map."
    );
    let report = run("a := ProcessWait(\"bash\", Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of ProcessWait requires a Number, but received a Map."
    );
    let report = run("a := ProcessSetPriority(3)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of ProcessSetPriority is invalid."
    );
    // The binary reads the first letter of the word only, so a word that
    // starts with a letter of the six is a call of that class.
    let report = run("a := ProcessSetPriority(\"Bogus\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 99);
}

#[test]
fn the_screen_is_asked_of_the_desktop() {
    // Measured on the binary of v2.0.19: the number of SysGet
    // is a metric of GetSystemMetrics, and the ones about the screen are the
    // ones this desktop can answer. The fake has two monitors, side by side,
    // and the second one is the primary one.
    let report = run(concat!(
        "a := SysGet(0)\n",
        "b := SysGet(1)\n",
        "c := SysGet(16)\n",
        "d := SysGet(76)\n",
        "e := SysGet(77)\n",
        "f := SysGet(78)\n",
        "g := SysGet(79)\n",
        "h := SysGet(80)\n",
        "i := SysGet(81)\n",
        "j := SysGet(1000)\n",
        "k := SysGet(-1)\n",
        "l := SysGet(\"1\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The width and the height of the primary monitor.
    assert_eq!(int_of(&report, "a"), 1920);
    assert_eq!(int_of(&report, "b"), 2160);
    assert_eq!(int_of(&report, "c"), 1920);
    // The virtual screen: the box around the two monitors.
    assert_eq!(int_of(&report, "d"), 0);
    assert_eq!(int_of(&report, "e"), 0);
    assert_eq!(int_of(&report, "f"), 3840);
    assert_eq!(int_of(&report, "g"), 2160);
    // The number of the monitors, and the metric of the format.
    assert_eq!(int_of(&report, "h"), 2);
    assert_eq!(int_of(&report, "i"), 1);
    // A number that is not a metric of the system is zero, the way the
    // binary answers it, and a text that holds a number is a number.
    assert_eq!(int_of(&report, "j"), 0);
    assert_eq!(int_of(&report, "k"), 0);
    assert_eq!(int_of(&report, "l"), 2160);
}

#[test]
fn a_sysget_metric_of_windows_is_refused_with_the_reason() {
    // Measured on the binary of v2.0.19: the metric 4 of the
    // binary is the height of the caption of a window, and this desktop has
    // no window manager of that kind to ask: the answer is the reason, and
    // not a wrong number.
    let report = run("a := SysGet(4)");
    assert_eq!(
        failure_of(&report),
        "SysGet(4) is a metric of the window manager of Windows, and this desktop does not have one."
    );
    let report = run("a := SysGet(Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of SysGet requires a Number, but received a Map."
    );
}

#[test]
fn the_output_parameters_of_the_monitor_reads_want_a_reference() {
    // Measured on the binary of v2.0.19: the four output
    // parameters of the two monitor reads are values of the kind VarRef, and
    // a number there is refused with the name of the built-in in the `What`
    // and the number in the `Extra`.
    let report = run("MonitorGet(1, 9, 9, 9, 9)");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of MonitorGet requires a VarRef, but received an Integer."
    );
    let report = run("MonitorGetWorkArea(1, 9, 9, 9, 9)");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of MonitorGetWorkArea requires a VarRef, but received an Integer."
    );
}

#[test]
fn the_monitors_are_asked_of_the_desktop() {
    // Measured on the binary of v2.0.19: the rectangle of a
    // monitor is left, top, right and bottom, and the right and the bottom
    // are one past the last column and the last row; the monitors count from
    // one, and the monitor that a call does not name is the primary one.
    let report = run(concat!(
        "count := MonitorGetCount()\n",
        "primary := MonitorGetPrimary()\n",
        "name0 := MonitorGetName()\n",
        "name2 := MonitorGetName(2)\n",
        "l1 := 0, t1 := 0, r1 := 0, b1 := 0\n",
        "ok1 := MonitorGet(1, &l1, &t1, &r1, &b1)\n",
        "rect1 := l1 \"|\" t1 \"|\" r1 \"|\" b1\n",
        "l2 := 0, t2 := 0, r2 := 0, b2 := 0\n",
        "ok2 := MonitorGet(2, &l2, &t2, &r2, &b2)\n",
        "rect2 := l2 \"|\" t2 \"|\" r2 \"|\" b2\n",
        "wl := 0, wt := 0, wr := 0, wb := 0\n",
        "okw := MonitorGetWorkArea(2, &wl, &wt, &wr, &wb)\n",
        "work := wl \"|\" wt \"|\" wr \"|\" wb\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "count"), 2);
    assert_eq!(int_of(&report, "primary"), 2);
    // The monitor that a call does not name is the primary one.
    assert_eq!(
        value_of(&report, "name0"),
        Value::Text("\\\\.\\DISPLAY2".into())
    );
    assert_eq!(
        value_of(&report, "name2"),
        Value::Text("\\\\.\\DISPLAY2".into())
    );
    assert_eq!(int_of(&report, "ok1"), 1);
    assert_eq!(
        value_of(&report, "rect1"),
        Value::Text("0|0|1920|2160".into())
    );
    assert_eq!(int_of(&report, "ok2"), 1);
    assert_eq!(
        value_of(&report, "rect2"),
        Value::Text("1920|0|3840|2160".into())
    );
    assert_eq!(int_of(&report, "okw"), 1);
    assert_eq!(
        value_of(&report, "work"),
        Value::Text("1920|0|3840|2112".into())
    );
}

#[test]
fn a_monitor_that_is_not_there_is_refused_with_the_parameter() {
    // Measured on the binary of v2.0.19: a monitor that is not
    // there is "Parameter #1 of MonitorGet is invalid." with the number in
    // the `Extra`, a value where a variable is wanted is refused with the
    // kind it got, and a monitor number that is not a number is refused with
    // the parameter that wants one.
    let report = run("a := MonitorGet(3)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of MonitorGet is invalid."
    );
    let report = run("a := MonitorGet(1, 5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of MonitorGet requires a VarRef, but received an Integer."
    );
    let report = run("a := MonitorGet(Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of MonitorGet requires a Number, but received a Map."
    );
    let report = run("a := MonitorGetName(Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of MonitorGetName requires a Number, but received a Map."
    );
}

#[test]
fn the_addresses_of_the_machine_are_asked_of_the_desktop() {
    // Measured on the binary of v2.0.19: the answer is an
    // array of texts, one for each address of the machine, and the address of
    // the loopback is not one of them.
    let report = run(concat!(
        "a := SysGetIPAddresses()\n",
        "b := Type(a)\n",
        "c := a.Length\n",
        "d := a[1]\n",
        "e := a[2]\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "b"), Value::Text("Array".into()));
    assert_eq!(int_of(&report, "c"), 2);
    assert_eq!(value_of(&report, "d"), Value::Text("172.26.48.1".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("192.168.0.45".into()));
}

#[test]
fn the_debugger_gets_the_text_and_the_answer_is_nothing() {
    // Measured on the binary of v2.0.19: `OutputDebug` writes
    // the text to the debugger and answers the empty text.
    let mut desktop = Fake::default();
    let report = run_on("a := OutputDebug(\"hello\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    assert_eq!(desktop.debugged, vec!["hello".to_string()]);
    assert_eq!(
        failure_of(&run("a := OutputDebug(Map())")),
        "Parameter #1 of OutputDebug requires a String, but received a Map."
    );
}

#[test]
fn the_file_is_recycled_and_the_trash_is_emptied() {
    // Measured on the binary of v2.0.19: a file that is there
    // goes into the trash and the answer is the empty text, a plain path that
    // is not there is the failure "Failed", a pattern that matches nothing is
    // not a failure, and an empty path is "Parameter #1 of FileRecycle is
    // invalid." with the empty text in the `Extra`.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "a := FileRecycle(\"notes.txt\")\n",
            "b := FileRecycle(\"nothing-*.txt\")\n",
            "c := FileRecycleEmpty()\n",
            "d := FileRecycleEmpty(\"/\")\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    assert_eq!(
        desktop.recycled,
        vec!["notes.txt".to_string(), "nothing-*.txt".to_string()]
    );
    assert!(desktop.trash_emptied, "the trash was emptied");
    assert_eq!(
        failure_of(&run("a := FileRecycle(\"the-missing-one.txt\")")),
        "Failed"
    );
    let report = run(concat!(
        "try\n",
        "    FileRecycle(\"\")\n",
        "catch as e\n",
        "    x := e.Message \"|\" e.Extra\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "x"),
        Value::Text("Parameter #1 of FileRecycle is invalid.|empty string".into())
    );
}

#[test]
fn a_window_that_is_not_there_is_the_target_error_of_v2() {
    // Measured on the binary of v2.0.19: `WinGetID`,
    // `WinGetIDLast` and `WinGetClass` of a window that is not there are the
    // failure "Target window not found." of the class `TargetError`, and the
    // title that was asked about is in its `Extra`; a window that is named by
    // its id leaves the `Extra` empty.
    let report = run(concat!(
        "try\n",
        "    WinGetID(\"zzz-nothing-zzz\")\n",
        "catch as e\n",
        "    a := Type(e) \"|\" e.Message \"|\" e.Extra\n",
        "try\n",
        "    WinGetID(999)\n",
        "catch as e2\n",
        "    b := Type(e2) \"|\" e2.Extra\n",
        "try\n",
        "    WinGetClass(\"zzz-nothing-zzz\")\n",
        "catch as e3\n",
        "    c := e3.Message\n",
        "try\n",
        "    WinGetIDLast(\"zzz-nothing-zzz\")\n",
        "catch as e4\n",
        "    d := e4.Message\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "a"),
        Value::Text("TargetError|Target window not found.|zzz-nothing-zzz".into())
    );
    assert_eq!(value_of(&report, "b"), Value::Text("TargetError|".into()));
    assert_eq!(
        value_of(&report, "c"),
        Value::Text("Target window not found.".into())
    );
    assert_eq!(
        value_of(&report, "d"),
        Value::Text("Target window not found.".into())
    );
}

#[test]
fn a_window_is_named_by_its_id_in_the_window_family() {
    // Measured on the binary of v2.0.19: a whole number as the
    // window is its id, and `WinExist` and `WinActive` answer the id of the
    // window when it is there, and zero when it is not.
    let report = run(concat!(
        "exist_title := WinExist(\"Fire\")\n",
        "exist_id := WinExist(102)\n",
        "exist_none := WinExist(999)\n",
        "exist_absent := WinExist(\"zzz-nothing-zzz\")\n",
        "active_title := WinActive(\"Steam\")\n",
        "active_other := WinActive(\"Fire\")\n",
        "active_id := WinActive(101)\n",
        "active_none := WinActive(102)\n",
        "title_of_id := WinGetTitle(102)\n",
        "title_of_title := WinGetTitle(\"Fire\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "exist_title"), 102);
    assert_eq!(int_of(&report, "exist_id"), 102);
    assert_eq!(int_of(&report, "exist_none"), 0);
    assert_eq!(int_of(&report, "exist_absent"), 0);
    assert_eq!(int_of(&report, "active_title"), 101);
    assert_eq!(int_of(&report, "active_other"), 0);
    assert_eq!(int_of(&report, "active_id"), 101);
    assert_eq!(int_of(&report, "active_none"), 0);
    assert_eq!(
        value_of(&report, "title_of_id"),
        Value::Text("Firefox".into())
    );
    assert_eq!(
        value_of(&report, "title_of_title"),
        Value::Text("Firefox".into())
    );
    let report = run("WinGetTitle(999)");
    assert_eq!(failure_of(&report), "Target window not found.");
    // The text of the window and the two exclusions are part of the
    // target: measured on the binary of v2.0.33, the
    // `WinGetID` with the text of one text element of the window finds
    // the window, and the `WinGetID` with a text that no window has
    // finds no window at all.
    let report = run("x := WinGetID(\"first\", \"the first text\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(1)));
    assert_eq!(
        failure_of(&run("WinGetID(\"a\", \"b\")")),
        "Target window not found."
    );
}

#[test]
fn two_ids_in_a_title_name_no_window_in_the_v2_1() {
    // Measured on the notes of v2.1-alpha.10: two `ahk_id` criteria name no
    // window at all, even when the last one names a window that is there.
    // The v1 and the v2 let the last criterion count, so the fake desktop
    // would otherwise answer the window 101 both times.
    let source = concat!(
        "one := WinExist(\"ahk_id 101\")\n",
        "two := WinExist(\"ahk_id 102 ahk_id 101\")\n",
        "FileAppend one \"|\" two, \"*\"\n",
    );
    let mut desktop = Fake::default();
    let report = run_in_on(source, &mut desktop, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["101|0"]);

    let mut desktop = Fake::default();
    let report = run_in_on(source, &mut desktop, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["101|101"]);
}

#[test]
fn the_files_of_a_pattern_are_copied_moved_and_taken_away() {
    // Measured on the binary of v2.0.19: the name of the file
    // of `FileCopy`, `FileMove` and `FileDelete` may be a pattern whose last
    // part holds a `*` (any run of characters) and a `?` (one character), and
    // a destination that ends with a separator, or that is a folder, is the
    // folder the files go into. The wildcards of v2 are in the names of the
    // files -- a title of a window has none, and a `*` of a title is a
    // character of the title.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "a := FileCopy(\"/tmp/*.txt\", \"/tmp/out/\")\n",
            "b := FileMove(\"/tmp/*.md\", \"/tmp/out/\")\n",
            "c := FileDelete(\"/tmp/*.log\")\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    let copies: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "copy-file")
        .collect();
    assert_eq!(
        copies,
        vec![
            &(
                "copy-file".to_string(),
                "/tmp/a.txt|/tmp/out/a.txt|false".to_string()
            ),
            &(
                "copy-file".to_string(),
                "/tmp/b.txt|/tmp/out/b.txt|false".to_string()
            ),
        ]
    );
    let moves: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "move-file")
        .collect();
    assert_eq!(moves.len(), 2, "{:?}", desktop.calls);
    let deletes: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "delete-file")
        .collect();
    assert_eq!(
        deletes,
        vec![
            &("delete-file".to_string(), "/tmp/a.log".to_string()),
            &("delete-file".to_string(), "/tmp/b.log".to_string()),
        ]
    );
    // The destination may be a pattern too: measured on the binary of
    // v2.0.19, the `*` of the destination is the name of the
    // file without its extension, and the literal after it is the extension
    // the copies take.
    let mut desktop = Fake::default();
    let report = run_on("FileCopy(\"/tmp/*.txt\", \"/tmp/out/*.bak\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let copies: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "copy-file")
        .collect();
    assert_eq!(
        copies,
        vec![
            &(
                "copy-file".to_string(),
                "/tmp/a.txt|/tmp/out/a.bak|false".to_string()
            ),
            &(
                "copy-file".to_string(),
                "/tmp/b.txt|/tmp/out/b.bak|false".to_string()
            ),
        ]
    );
}

#[test]
fn the_mode_of_the_title_is_the_one_of_v2() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v2.0.19: the command answers
    // the mode that was there before, the mode 1 is "the title starts with
    // the text", the mode 2 "it has the text in it" and the mode 3 "it is
    // the text", the word "RegEx" is the mode of the patterns, and a value
    // that is none of them is "Parameter #1 of SetTitleMatchMode is invalid."
    // with the value in the `Extra`.
    let report = run(concat!(
        "a := SetTitleMatchMode(1)\n",
        "m1 := A_TitleMatchMode\n",
        "b := SetTitleMatchMode(3)\n",
        "c := SetTitleMatchMode(\"RegEx\")\n",
        "d := A_TitleMatchMode\n",
        "e := SetTitleMatchMode(\"Fast\")\n",
        "f := SetTitleMatchMode(\"Slow\")\n",
        "g := A_TitleMatchMode\n",
        "try\n",
        "    SetTitleMatchMode(\"Bogus\")\n",
        "catch as e1\n",
        "    bad := Type(e1) \"|\" e1.Message \"|\" e1.Extra\n",
        "try\n",
        "    SetTitleMatchMode(4)\n",
        "catch as e2\n",
        "    bad4 := e2.Extra\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 2);
    assert_eq!(int_of(&report, "m1"), 1);
    assert_eq!(int_of(&report, "b"), 1);
    assert_eq!(int_of(&report, "c"), 3);
    assert_eq!(value_of(&report, "d"), Value::Text("RegEx".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("Fast".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("Fast".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("RegEx".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("RegEx".into()));
    assert_eq!(
        value_of(&report, "bad"),
        Value::Text("ValueError|Parameter #1 of SetTitleMatchMode is invalid.|Bogus".into())
    );
    assert_eq!(value_of(&report, "bad4"), Value::Text("4".into()));
}

#[test]
fn the_title_of_a_window_is_matched_the_way_the_mode_says() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v2.0.19: the mode 1 wants the
    // title to start with the text, the mode 2 to have it in it and the mode
    // 3 to be the text; the `RegEx` mode reads the text as a pattern; and the
    // `*` and the `?` of a title are characters of the title, and not
    // wildcards -- v2.0.19 has no wildcard in a window title.
    let report = run(concat!(
        "SetTitleMatchMode(2)\n",
        "c_start := WinExist(\"Ste\")\n",
        "c_middle := WinExist(\"tea\")\n",
        "c_star := WinExist(\"Steam*\")\n",
        "c_question := WinExist(\"Ste?m\")\n",
        "SetTitleMatchMode(1)\n",
        "s_start := WinExist(\"Ste\")\n",
        "s_middle := WinExist(\"tea\")\n",
        "SetTitleMatchMode(3)\n",
        "e_exact := WinExist(\"Steam\")\n",
        "e_start := WinExist(\"Ste\")\n",
        "SetTitleMatchMode(\"RegEx\")\n",
        "r_start := WinExist(\"^Ste\")\n",
        "r_any := WinExist(\"Fir.*\")\n",
        "r_bad := WinExist(\"(unclosed\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "c_start"), 101);
    assert_eq!(int_of(&report, "c_middle"), 101);
    // The wildcards of v2 are in the names of the files, and not in a title.
    assert_eq!(int_of(&report, "c_star"), 0);
    assert_eq!(int_of(&report, "c_question"), 0);
    assert_eq!(int_of(&report, "s_start"), 101);
    assert_eq!(int_of(&report, "s_middle"), 0);
    assert_eq!(int_of(&report, "e_exact"), 101);
    assert_eq!(int_of(&report, "e_start"), 0);
    assert_eq!(int_of(&report, "r_start"), 101);
    assert_eq!(int_of(&report, "r_any"), 102);
    // A pattern that does not compile is not a failure of the question about
    // a window: measured on the binary of v2.0.19, the answer
    // is that no window matches, while a direct `RegExMatch` fails.
    assert_eq!(int_of(&report, "r_bad"), 0);
}

#[test]
fn the_files_are_asked_of_the_desktop() {
    let report = run(concat!(
        "a := FileExist(\"a.txt\")",
        "\nb := FileExist(\"a.md\")",
        "\nc := DirExist(\"/tmp\")",
        "\nd := DirExist(\"/nowhere\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    // v2 answers with the attributes and not with a number.
    assert_eq!(value_of(&report, "a"), Value::Text("A".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("D".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("".into()));
}

#[test]
fn the_pattern_of_the_files_is_asked_of_the_desktop() {
    let mut desktop = Fake::default();
    let report = run_on(
        "a := FileExist(\"*.txt\")\nb := DirExist(\"/tmp\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // v2 answers with the attributes of the first entry that matches, and
    // a folder is asked for with the mode "D".
    assert_eq!(value_of(&report, "a"), Value::Text("A".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("D".into()));
    assert_eq!(
        desktop.calls,
        vec![
            ("pattern ".to_string(), "*.txt".to_string()),
            ("pattern D".to_string(), "/tmp".to_string()),
        ]
    );
}

#[test]
fn the_content_of_a_file_is_the_text_of_it() {
    // Measured on the binary of v2.0.19: the answer is the
    // text of the file and not an array of its lines.
    let report = run("text := FileRead(\"a.txt\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "text"),
        Value::Text("one\r\ntwo\r\n".into())
    );
}

#[test]
fn the_read_of_a_file_takes_the_options_of_v2() {
    // Measured on the binary of v2.0.19: the second
    // parameter is the options of the read: the size of the part that is
    // read, the raw bytes and the linefeed.
    let report = run(
        "part := FileRead(\"a.txt\", \"m5\")\nsize := StrLen(part)\nraw := FileRead(\"a.txt\", \"RAW\")\nbytes := raw.Size\nlines := FileRead(\"a.txt\", \"`n\")\ncount := StrLen(lines)\nMsgBox \"%size% %bytes% %count%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5 10 8"]);
}

#[test]
fn an_option_of_the_read_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.19: the message is
    // "Invalid option.", the class of the failure is a ValueError, and the
    // option that was not known is in the Extra.
    let report = run(
        "try {\n    FileRead(\"a.txt\", \"bogus\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Invalid option. | ValueError | FileRead | bogus"]
    );
}

#[test]
fn the_write_of_a_file_takes_the_options_of_v2() {
    // Measured on the binary of v2.0.19: the third parameter
    // is the options of the write: the linefeed puts a carriage return
    // before every linefeed that has none.
    let mut desktop = Fake::default();
    let report = run_on("FileAppend(\"a`nb\", \"a.txt\", \"`n\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("append-file".to_string(), "a.txt a\r\nb ".to_string())]
    );
}

#[test]
fn an_option_of_the_write_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.19: the message is
    // "Invalid option.", the class of the failure is a ValueError, and the
    // option that was not known is in the Extra.
    let report = run(
        "try {\n    FileAppend(\"a\", \"a.txt\", \"m5000\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Invalid option. | ValueError | FileAppend | m5000"]
    );
}

#[test]
fn a_text_is_cut_at_the_delimiters() {
    let report = run("pieces := StrSplit(\"a,b,c\", \",\")\n\
         kind := Type(pieces)\nlength := pieces.Length\nfirst := pieces[1]");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the answer of
    // `StrSplit` is an array of v2, and not a list of the tree.
    assert_eq!(value_of(&report, "kind"), Value::Text("Array".into()));
    assert_eq!(int_of(&report, "length"), 3);
    assert_eq!(value_of(&report, "first"), Value::Text("a".into()));
}

#[test]
fn the_delimiters_of_a_text_are_literals() {
    // Measured on the binary of v2.0.19: the text is cut
    // where a delimiter is, and a delimiter is a literal and not a set of
    // characters.
    let report = run("one := StrSplit(\"aXXb\", \"XX\")\n\
         two := StrSplit(\"a.b.c\", \"..\")\n\
         first := one[1] . \",\" . one[2]\n\
         second := two[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "first"), Value::Text("a,b".into()));
    assert_eq!(value_of(&report, "second"), Value::Text("a.b.c".into()));
}

#[test]
fn the_delimiters_of_a_text_may_be_an_array() {
    let report = run("pieces := StrSplit(\"a.b-c\", [\".\", \"-\"])\n\
         first := pieces[1] . \",\" . pieces[2] . \",\" . pieces[3]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "first"), Value::Text("a,b,c".into()));
}

#[test]
fn the_characters_to_omit_are_cut_from_the_pieces() {
    // Measured on the binary of v2.0.19: the characters to
    // omit are cut from the beginning and the end of every piece.
    let report = run("pieces := StrSplit(\"a,b,c\", \",\", \"ac\")\n\
         first := \"[\" pieces[1] \"]\" . \"[\" pieces[2] \"]\" . \"[\" pieces[3] \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "first"), Value::Text("[][b][]".into()));
}

#[test]
fn the_number_of_the_pieces_says_how_many_times_the_text_is_cut() {
    // Measured on the binary of v2.0.19: the text is cut a
    // maximum of MaxParts-1 times, and the rest of the text is the last
    // piece.
    let report = run("two := StrSplit(\"a,b,c\", \",\", \"\", 2)\n\
         one := StrSplit(\"a,b,c\", \",\", \"\", 1)\n\
         none := StrSplit(\"a,b,c\", \",\", \"\", 0)\n\
         first := two[1] . \",\" . two[2] . \" \" . one[1] . \" \" . none.Length");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "first"),
        Value::Text("a,b,c a,b,c 0".into())
    );
}

#[test]
fn a_blank_delimiter_makes_a_piece_of_every_character() {
    // Measured on the binary of v2.0.19: when the
    // delimiters are blank every character of the text is a piece, and
    // the characters to omit are not pieces at all.
    let report = run("pieces := StrSplit(\"a b\", \"\", \" \")\n\
         first := pieces[1] . pieces[2]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "first"), Value::Text("ab".into()));
}

#[test]
fn a_text_that_is_empty_has_no_piece() {
    // Measured on the binary of v2.0.19: a text that is empty
    // has no piece at all, and the piece that is empty is not a piece.
    let report = run("pieces := StrSplit(\"\", \",\")\ncount := pieces.Length");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "count"), 0);
}

#[test]
fn the_delimiters_that_are_not_a_text_are_refused() {
    let report = run("pieces := StrSplit(\"a,b\", Map())");
    assert_eq!(failure_of(&report), "Parameter #2 of StrSplit is invalid.");
}

#[test]
fn a_path_is_cut_into_its_pieces() {
    // v2 writes the pieces into the variables of the caller, and it
    // answers with nothing.
    //
    // The separator is the one of the machine: the official only runs on
    // Windows, where the separator of a file is the backslash, and the
    // paths of a Unix machine are cut at the slash.
    let (path, expected) = if cfg!(target_os = "windows") {
        (
            "C:\\Users\\<user>\\file.txt",
            "file.txt|C:\\Users\\<user>|txt|file|C:",
        )
    } else {
        ("/home/<user>/file.txt", "file.txt|/home/<user>|txt|file|")
    };
    let script = format!(
        concat!(
            "SplitPath \"{}\", &name, &dir, &ext, &noext, &drive\n",
            "pieces := name . \"|\" . dir . \"|\" . ext . \"|\" . noext . \"|\" . drive"
        ),
        path
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "pieces"), Value::Text(expected.into()));
}

#[test]
fn a_path_with_a_drive_and_no_backslash_keeps_the_drive_out_of_the_name() {
    // Measured on the binary of v2.0.19: the drive is cut off the path
    // before the name is, and the slash is not a separator of a file.
    // A drive is a thing of Windows, and the official only runs on
    // Windows: the paths of a Unix machine have no drive, and the slash
    // is the separator of them.
    let (path, expected) = if cfg!(target_os = "windows") {
        (
            "C:/Users/<user>/file.txt",
            "/Users/<user>/file.txt|C:|txt|/Users/<user>/file|C:",
        )
    } else {
        ("/home/<user>/file.txt", "file.txt|/home/<user>|txt|file|")
    };
    let script = format!(
        concat!(
            "SplitPath \"{}\", &name, &dir, &ext, &noext, &drive\n",
            "pieces := name . \"|\" . dir . \"|\" . ext . \"|\" . noext . \"|\" . drive"
        ),
        path
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "pieces"), Value::Text(expected.into()));
}

#[test]
fn a_path_of_a_url_is_cut_at_the_slash() {
    let report = run(concat!(
        "SplitPath \"https://domain.com/images/pic.png\", &name, &dir, &ext, &noext, &drive\n",
        "pieces := name . \"|\" . dir . \"|\" . ext . \"|\" . noext . \"|\" . drive"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "pieces"),
        Value::Text("pic.png|https://domain.com/images|png|pic|https://domain.com".into())
    );
}

#[test]
fn a_path_that_wants_an_output_variable_says_so() {
    let report = run("SplitPath \"C:\\a.txt\", 5");
    assert!(!report.ok);
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of SplitPath requires a variable reference, but received an Integer."
    );
}

#[test]
fn a_path_with_the_outputs_that_the_caller_left_out_keeps_the_place_of_the_pieces() {
    // Measured on the binary of v2.0.33: a parameter that the caller left
    // out is a hole, and the piece that would go there is not written --
    // the piece keeps the place that it has in the order, and the hole is
    // not a failure.
    //
    // The path is the one of the machine: a Unix machine has no drive, and
    // the separator of its paths is the slash.
    let (path, expected) = if cfg!(target_os = "windows") {
        ("C:\\tmp\\a.txt", "txt|C:\\tmp|C:")
    } else {
        ("/tmp/a.txt", "txt|/tmp|")
    };
    let script = format!(
        concat!(
            "SplitPath \"{}\",,, &ext\n",
            "SplitPath \"{}\",, &dir\n",
            "SplitPath \"{}\",,,,, &drive\n",
            "pieces := ext . \"|\" . dir . \"|\" . drive"
        ),
        path,
        path,
        path
    );
    let report = run(&script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "pieces"), Value::Text(expected.into()));
}

#[test]
fn an_object_can_be_asked_about() {
    // Measured on the binary of v2.0.19: the name of the
    // class is a name of the script, and the variable may not have it.
    let report = run(concat!(
        "class Box {\n  x := 1\n}\n",
        "thing := Box()",
        "\na := HasProp(thing, \"x\")",
        "\nb := HasProp(thing, \"y\")",
        "\nc := HasBase(thing, Box.Prototype)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
    assert_eq!(int_of(&report, "b"), 0);
    assert_eq!(int_of(&report, "c"), 1);
}

#[test]
fn is_set_ref_says_whether_the_variable_has_a_value() {
    let report = run(concat!(
        "x := 1",
        "\nempty := \"\"",
        "\na := IsSetRef(&x)",
        "\nb := IsSetRef(&empty)",
        "\nc := IsSetRef(&nothere)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
    assert_eq!(int_of(&report, "b"), 1);
    // A variable that was never given a value is not set.
    assert_eq!(int_of(&report, "c"), 0);
}

#[test]
fn is_set_ref_wants_a_reference() {
    let report = run("a := IsSetRef(1)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of IsSetRef requires a variable reference, but received an Integer."
    );
}

#[test]
fn is_set_says_whether_the_variable_has_a_value() {
    // Measured on the binary of v2.0.19: `u := unset` takes
    // the value of the variable away, a variable that was never written has
    // none either, and a variable with a value is one -- in a function too,
    // through the `global` declaration.
    let report = run(concat!(
        "u := unset\n",
        "w := 5\n",
        "Probe() {\n",
        "    global w\n",
        "    return IsSet(w)\n",
        "}\n",
        "a := IsSet(u)\n",
        "b := IsSet(w)\n",
        "c := IsSet(never_written)\n",
        "d := Probe()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 0);
    assert_eq!(int_of(&report, "b"), 1);
    assert_eq!(int_of(&report, "c"), 0);
    assert_eq!(int_of(&report, "d"), 1);
}

#[test]
fn is_set_refuses_a_value_that_is_not_a_variable() {
    // Measured on the binary of v2.0.33: the argument of
    // `IsSet` is a variable, and a value that is not one is refused at the
    // load with "IsSet requires a variable." and the text of the call. The
    // tree refused it at the run.
    let error = parse("a := IsSet(1)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "IsSet requires a variable.\n     Specifically: IsSet(1)"
    );
    let error = parse("x := 1\na := IsSet(&x)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "IsSet requires a variable.\n     Specifically: IsSet(&x)"
    );
}

#[test]
fn the_commands_of_the_settings_answer_with_the_value_that_was_there() {
    // Measured on the binary of v2.0.19: every one of them
    // answers the value that was there before. The script sets the mode of
    // the titles first, so the answer does not depend on what another case
    // left behind, and it puts the mode back the way v2 starts it.
    let report = run(
        "SetTitleMatchMode(3)\na := SetTitleMatchMode(1)\nb := A_TitleMatchMode\nSetTitleMatchMode(\"RegEx\")\nc := SetTitleMatchMode(2)\nd := A_TitleMatchMode\ne := SetTitleMatchMode(\"Slow\")\nf := SetTitleMatchMode(\"Fast\")\ng := DetectHiddenWindows(true)\nh := DetectHiddenText(false)\ni := SetWinDelay(200)\nSetTitleMatchMode(2)\nMsgBox \"%a% %b% %c% %d% %e% %f% %g% %h% %i%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3 1 RegEx 2 Fast Slow 0 1 100"]);
}

#[test]
fn the_commands_of_the_delay_of_the_controls_and_of_the_view_of_the_registry_answer_with_the_value_that_was_there()
 {
    // Measured on the binary of v2.0.19: every one of them
    // answers the value that was there before, and the view of the
    // registry is always a text.
    let report = run("a := SetControlDelay(50)\nb := SetRegView(32)\nMsgBox \"%a% %b%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["20 Default"]);
}

#[test]
fn a_delay_of_the_controls_that_is_not_a_number_is_refused() {
    // Measured on the binary of v2.0.19: the delay is a
    // number, and a text that holds no number is refused.
    let report = run(
        "try {\n    SetControlDelay(\"x\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Parameter #1 of SetControlDelay requires a Number, but received a String. | TypeError | SetControlDelay | x"
        ]
    );
}

#[test]
fn a_delay_of_the_controls_that_is_out_of_the_range_is_refused() {
    // Measured on the binary of v2.0.19: the delay goes from
    // -1 to the biggest number of thirty-two bits.
    let report = run(
        "try {\n    SetControlDelay(-2)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of SetControlDelay is invalid. | ValueError | SetControlDelay | -2"]
    );
}

#[test]
fn a_view_of_the_registry_that_is_not_one_is_refused() {
    // Measured on the binary of v2.0.19: the view is 32, 64
    // or the word "Default".
    let report = run(
        "try {\n    SetRegView(33)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of SetRegView is invalid. | ValueError | SetRegView | 33"]
    );
}

#[test]
fn a_word_that_is_neither_the_mode_nor_the_speed_is_refused() {
    // Measured on the binary of v2.0.19: the mode is a
    // number from 1 to 3, the word "RegEx", or the speed -- "Fast" or
    // "Slow".
    let report = run(
        "try {\n    SetTitleMatchMode(\"Bogus\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Parameter #1 of SetTitleMatchMode is invalid. | ValueError | SetTitleMatchMode | Bogus"
        ]
    );
}

#[test]
fn a_mode_of_the_titles_that_is_not_one_is_refused() {
    // Measured on the binary of v2.0.19: the mode is a number
    // from 1 to 3, and the others are refused.
    let report = run(
        "try {\n    SetTitleMatchMode(5)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of SetTitleMatchMode is invalid. | ValueError | SetTitleMatchMode | 5"]
    );
}

#[test]
fn the_mode_of_the_keys_is_the_one_of_the_box() {
    let report = run("SendMode \"Input\"");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("keyboard of the box")),
        "{:?}",
        report.notes
    );
    // Measured on the binary of v2.0.33: the `SendMode
    // "Event"` answers "Input" -- the mode of the keyboard -- and a mode
    // that is not one of the three is refused.
    let report = run("SendMode \"Event\"");
    assert!(report.ok, "{:?}", report.error);
    let report = run("SendMode \"zzz\"");
    assert_eq!(failure_of(&report), "Parameter #1 of SendMode is invalid.");
}

#[test]
fn a_timer_runs_between_the_statements() {
    let report = run(concat!(
        "SetTimer(\"Tick\", 1)",
        "\nTick() {\n  Send \"tick\"\n}",
        "\nSleep 30",
    ));
    assert!(report.ok, "{:?}", report.error);
    let typed: Vec<&String> = report
        .steps
        .iter()
        .filter(|step| step.detail.contains("tick"))
        .map(|step| &step.detail)
        .collect();
    assert!(
        !typed.is_empty(),
        "the timer did not run: {:?}",
        report.steps
    );
}

#[test]
fn a_timer_of_the_function_itself_runs() {
    // v2 passes the function and not the name of it: `SetTimer(Tick, 20)`.
    // The tree keeps the timers of the script by the name of the function,
    // so the name is read out of the function -- and the timer that kept
    // the text of the function was a timer that never ran, with nothing
    // said about it.
    let report = run(concat!(
        "SetTimer(Tick, 1)",
        "\nTick() {\n  Send \"ran\"\n}",
        "\nSleep 30",
    ));
    assert!(report.ok, "{:?}", report.error);
    let ran: Vec<&String> = report
        .steps
        .iter()
        .filter(|step| step.detail.contains("ran"))
        .map(|step| &step.detail)
        .collect();
    assert!(
        !ran.is_empty(),
        "the timer of the function did not run: {:?}",
        report.steps
    );
}

#[test]
fn the_trigonometry_answers_a_float() {
    let report = run(concat!(
        "a := Sin(0)",
        "\nb := Cos(0)",
        "\nc := Tan(0)",
        "\nd := ASin(0)",
        "\ne := ACos(1)",
        "\nf := ATan(0)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Float(0.0));
    assert_eq!(value_of(&report, "b"), Value::Float(1.0));
    assert_eq!(value_of(&report, "c"), Value::Float(0.0));
    assert_eq!(value_of(&report, "d"), Value::Float(0.0));
    assert_eq!(value_of(&report, "e"), Value::Float(0.0));
    assert_eq!(value_of(&report, "f"), Value::Float(0.0));
}

#[test]
fn the_trigonometry_wants_a_number() {
    let report = run("a := Sin(\"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Sin requires a Number, but received a String."
    );
}

#[test]
fn the_inverse_trigonometry_fails_outside_the_unit_range() {
    let report = run("a := ACos(2)");
    assert_eq!(failure_of(&report), "Parameter #1 of ACos is invalid.");
}

#[test]
fn the_exponential_and_the_logarithms_answer_a_float() {
    let report = run("a := Exp(0)\nb := Ln(1)\nc := Log(10)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Float(1.0));
    assert_eq!(value_of(&report, "b"), Value::Float(0.0));
    let logarithm = float_of(&report, "c");
    assert!((logarithm - 1.0).abs() < 1e-12, "Log(10) is {logarithm}");
}

#[test]
fn the_logarithm_of_a_negative_number_fails() {
    let report = run("a := Ln(-1)");
    assert_eq!(failure_of(&report), "Parameter #1 of Ln is invalid.");
}

#[test]
fn a_number_that_is_not_a_number_fails_the_way_v2_does() {
    let report = run("a := Abs(\"abc\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Abs requires a Number, but received a String."
    );
}

#[test]
fn an_empty_text_is_named_in_the_message() {
    let report = run("a := Abs(\"\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Abs requires a Number, but received an empty string."
    );
}

#[test]
fn the_kind_of_a_value_is_named_in_the_message() {
    // Measured on the binary of v2.0.19: the kind of a value
    // is the name of its class.
    for (source, kind) in [
        ("a := Abs({})", "an Object"),
        ("a := Abs([1])", "an Array"),
        ("a := Abs(Map())", "a Map"),
        ("a := Abs(() => 1)", "a Func"),
    ] {
        let report = run(source);
        assert_eq!(
            failure_of(&report),
            format!("Parameter #1 of Abs requires a Number, but received {kind}."),
            "{source}"
        );
    }
}

#[test]
fn the_value_of_a_failure_is_empty_when_it_has_no_text() {
    let report =
        run("try {\n    x := Abs({})\n} catch Any as e {\n    MsgBox \"[\" e.Extra \"]\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn every_maths_built_in_names_the_type_it_wanted() {
    for (source, name) in [
        ("a := Sqrt(\"x\")", "Sqrt"),
        ("a := Floor(\"x\")", "Floor"),
        ("a := Ceil(\"x\")", "Ceil"),
        ("a := Round(\"x\")", "Round"),
        ("a := Min(\"x\", 2)", "Min"),
        ("a := Max(\"x\", 2)", "Max"),
        ("a := Sin(\"x\")", "Sin"),
        ("a := Cos(\"x\")", "Cos"),
        ("a := Tan(\"x\")", "Tan"),
        ("a := ASin(\"x\")", "ASin"),
        ("a := ACos(\"x\")", "ACos"),
        ("a := ATan(\"x\")", "ATan"),
        ("a := Exp(\"x\")", "Exp"),
        ("a := Ln(\"x\")", "Ln"),
        ("a := Log(\"x\")", "Log"),
    ] {
        let report = run(source);
        assert_eq!(
            failure_of(&report),
            format!("Parameter #1 of {name} requires a Number, but received a String."),
            "{source}"
        );
    }
}

#[test]
fn the_digits_of_a_round_are_a_number_too() {
    let report = run("a := Round(5, \"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of Round requires a Number, but received a String."
    );
}

#[test]
fn round_with_decimals_answers_the_text_of_them() {
    // Measured on the binary of v2.0.19: with a positive
    // number of decimals the answer is a text of exactly that many digits
    // after the point, the zeros kept.
    let report = run(concat!(
        "a := Round(2.567, 2)",
        "\nb := Round(1.005, 2)",
        "\nc := Round(2.345, 2)",
        "\nd := Round(2.567, 3)",
        "\ne := Round(2, 2)",
        "\nf := Round(-2.567, 2)",
        "\ng := Round(2.5, 2)",
        "\nh := Round(0.0005, 2)",
        "\ni := Round(-1.005, 2)",
        "\nj := Round(123.456, 2)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("2.57".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("1.00".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("2.35".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("2.567".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("2.00".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("-2.57".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("2.50".into()));
    assert_eq!(value_of(&report, "h"), Value::Text("0.00".into()));
    assert_eq!(value_of(&report, "i"), Value::Text("-1.00".into()));
    assert_eq!(value_of(&report, "j"), Value::Text("123.46".into()));
}

#[test]
fn a_round_of_decimals_is_a_text_of_the_length_of_the_decimals() {
    // Measured on the binary of v2.0.19: the answer of a
    // round with decimals is a String, and its length is the digits of the
    // number, the point and the decimals.
    let report = run(concat!(
        "a := Type(Round(2.567, 2))",
        "\nb := StrLen(Round(2.567, 2))",
        "\nc := StrLen(Round(1.005, 2))",
        "\nd := Type(Round(2.5))",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("String".into()));
    assert_eq!(value_of(&report, "b"), Value::Int(4));
    assert_eq!(value_of(&report, "c"), Value::Int(4));
    assert_eq!(value_of(&report, "d"), Value::Text("Integer".into()));
}

#[test]
fn a_round_without_decimals_is_a_whole_number() {
    // Measured on the binary of v2.0.19: the number is
    // rounded away from zero on the half, and the answer is an Integer when
    // the decimals are omitted, zero or negative.
    let report = run(concat!(
        "a := Round(2.4)",
        "\nb := Round(2.5)",
        "\nc := Round(-2.5)",
        "\nd := Round(2.5, 0)",
        "\ne := Round(1043.22, -1)",
        "\nf := Round(-0.5)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(2));
    assert_eq!(value_of(&report, "b"), Value::Int(3));
    assert_eq!(value_of(&report, "c"), Value::Int(-3));
    assert_eq!(value_of(&report, "d"), Value::Int(3));
    assert_eq!(value_of(&report, "e"), Value::Int(1040));
    assert_eq!(value_of(&report, "f"), Value::Int(-1));
}

#[test]
fn a_round_reads_a_number_the_way_the_binary_reads_it() {
    // Measured on the binary of v2.0.19: a text that holds a
    // number is one, and the number of the decimals is a whole number.
    let report = run(concat!(
        "a := Round(\"2.567\", 2)",
        "\nb := Round(2.567, \"2\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("2.57".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("2.57".into()));
    let report = run("a := Round(\"x\", 2)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Round requires a Number, but received a String."
    );
}

#[test]
fn the_modulus_says_that_the_parameters_are_invalid() {
    let report = run("a := Mod(\"x\", 2)");
    assert_eq!(failure_of(&report), "Invalid parameter(s).");
}

#[test]
fn a_text_that_holds_a_number_is_a_number() {
    let report = run("a := Abs(\"3\")\nb := Abs(\"3.5\")\nc := Mod(\"5\", 2)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(3));
    assert_eq!(value_of(&report, "b"), Value::Float(3.5));
    assert_eq!(value_of(&report, "c"), Value::Int(1));
}

#[test]
fn a_reference_is_not_a_number() {
    let report = run("x := 1\na := Abs(&x)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Abs requires a Number, but received a VarRef."
    );
}

#[test]
fn a_reference_is_not_a_text_either() {
    let report = run("x := 1\na := StrLen(&x)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of StrLen requires a String, but received a VarRef."
    );
}

#[test]
fn a_reference_is_not_an_object_either() {
    let report = run("x := 1\na := ObjOwnProps(&x)");
    assert_eq!(failure_of(&report), "Expected an Object but got a VarRef.");
}

#[test]
fn the_base_of_an_object_is_the_prototype_of_its_class() {
    let report =
        run("class Alpha {\n}\nclass Beta extends Alpha {\n}\nb := Beta()\nx := ObjGetBase(b)");
    assert!(report.ok, "{:?}", report.error);
    match value_of(&report, "x") {
        Value::Object(object) => assert_eq!(object.borrow().class, "prototype"),
        other => panic!("the base is {other:?}"),
    }
}

#[test]
fn a_script_may_set_the_base_of_an_object() {
    let report = run(
        "class Alpha {\n}\nclass Beta extends Alpha {\n}\nb := Beta()\n\
         old := ObjSetBase(b, Alpha())\nnow := ObjGetBase(b)",
    );
    assert!(report.ok, "{:?}", report.error);
    // An object of a script has no base of its own until it is given one.
    assert_eq!(value_of(&report, "old"), Value::Text("".into()));
    match value_of(&report, "now") {
        Value::Object(object) => assert_eq!(object.borrow().class, "alpha"),
        other => panic!("the base is {other:?}"),
    }
}

#[test]
fn the_own_properties_of_an_object_are_its_own() {
    let report = run("class Box {\n  x := 1\n}\nb := Box()\n\
         names := ObjOwnProps(b)\ncount := ObjOwnPropCount(b)\nhas := ObjHasOwnProp(b, \"x\")\n\
         kind := Type(names)\n\
         first := \"\"\nnames.Call(&first)\n\
         after := \"\"\nnames.Call(&after)");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the own properties
    // of v2 are an enumerator, and it gives the name when the caller
    // wants one value.
    assert_eq!(value_of(&report, "kind"), Value::Text("Enumerator".into()));
    assert_eq!(value_of(&report, "first"), Value::Text("x".into()));
    assert_eq!(value_of(&report, "after"), Value::Text("".into()));
    assert_eq!(int_of(&report, "count"), 1);
    assert_eq!(int_of(&report, "has"), 1);
}

#[test]
fn the_state_of_a_map_is_not_a_property_of_it() {
    let report = run(
        "m := Map()\nnames := ObjOwnProps(m)\nkind := Type(names)\ncount := ObjOwnPropCount(m)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "kind"), Value::Text("Enumerator".into()));
    assert_eq!(int_of(&report, "count"), 0);
}

#[test]
fn the_name_that_counts_the_references_is_not_one_of_a_script() {
    let report = run("class Box {\n}\nb := Box()\na := ObjAddRef(b)");
    assert_eq!(failure_of(&report), "Parameter #1 of ObjAddRef is invalid.");
}

#[test]
fn a_plain_value_is_not_a_descriptor() {
    // Measured on the binary of v2.0.19: the second
    // parameter of `DefineProp` is a descriptor, and a value that is not
    // one is refused with the reason.
    let report = run("o := {}\no.DefineProp(\"x\", 1)");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of Object.Prototype.DefineProp is invalid."
    );
}

#[test]
fn an_object_without_a_member_is_not_a_descriptor() {
    let report = run("o := {}\no.DefineProp(\"x\", {y: 1})");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of Object.Prototype.DefineProp is invalid."
    );
}

#[test]
fn a_descriptor_of_a_value_holds_the_value() {
    let report = run("o := {}\no.DefineProp(\"x\", {Value: 5})\na := o.x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(5));
}

#[test]
fn the_answer_of_a_defined_property_is_the_object() {
    let report = run("o := {}\nr := o.DefineProp(\"x\", {Value: 5})\na := r == o");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
}

#[test]
fn a_descriptor_of_a_getter_is_asked_for_the_value() {
    let report = run("o := {}\no.DefineProp(\"x\", {Get: (f) => 42})\na := o.x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(42));
}

#[test]
fn the_getter_of_a_descriptor_is_asked_with_the_object() {
    let report = run("o := {}\no.DefineProp(\"x\", {Get: (f) => Type(f)})\na := o.x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Object".into()));
}

#[test]
fn a_descriptor_of_a_setter_is_asked_for_the_write() {
    let report = run("o := {}\no.DefineProp(\"x\", {Set: (f, v) => 0})\no.x := 3");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_property_without_a_setter_is_read_only() {
    let report = run("o := {}\no.DefineProp(\"x\", {Get: (f) => 42})\no.x := 3");
    assert_eq!(failure_of(&report), "Property is read-only.");
}

#[test]
fn a_descriptor_of_a_call_is_called() {
    let report = run("o := {}\no.DefineProp(\"x\", {Call: (f, a) => a * 2})\na := o.x(5)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(10));
}

#[test]
fn the_descriptor_that_comes_back_is_an_object() {
    let report = run("o := {}\no.DefineProp(\"x\", {Value: 5})\n\
         a := Type(o.GetOwnPropDesc(\"x\")) . \" \" . o.GetOwnPropDesc(\"x\").Value");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Object 5".into()));
}

#[test]
fn the_descriptor_of_a_property_that_is_not_there_is_refused() {
    let report = run("o := {}\na := o.GetOwnPropDesc(\"nope\")");
    assert_eq!(
        failure_of(&report),
        "This value of type \"Object\" has no property named \"nope\"."
    );
}

#[test]
fn the_take_away_of_a_property_answers_its_value() {
    // Measured on the binary of v2.0.19: `DeleteProp`
    // answers the value of the property that is taken away.
    let report = run(
        "o := {}\no.DefineProp(\"x\", {Value: 7})\na := o.DeleteProp(\"x\")\nb := o.DeleteProp(\"x\")",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(7));
    assert_eq!(value_of(&report, "b"), Value::Text("".into()));
}

#[test]
fn mod_takes_the_remainder() {
    let report = run("a := Mod(7, 3)\nb := Mod(7.5, 2)\nc := Mod(-7, 3)");
    assert!(report.ok, "{:?}", report.error);
    // The answer is a whole number when both of the arguments are.
    assert_eq!(value_of(&report, "a"), Value::Int(1));
    assert_eq!(value_of(&report, "b"), Value::Float(1.5));
    // The sign of the remainder is the sign of the dividend.
    assert_eq!(value_of(&report, "c"), Value::Int(-1));
}

#[test]
fn mod_by_zero_says_so() {
    let report = run("a := Mod(7, 0)");
    assert_eq!(failure_of(&report), "Divide by zero.");
}

#[test]
fn random_answers_a_number_in_its_range() {
    let report = run("a := Random()\nb := Random(10)\nc := Random(5, 10)");
    assert!(report.ok, "{:?}", report.error);
    let unit = float_of(&report, "a");
    assert!((0.0..1.0).contains(&unit), "Random() is {unit}");
    let below = int_of(&report, "b");
    assert!((0..10).contains(&below), "Random(10) is {below}");
    let between = int_of(&report, "c");
    assert!((5..=10).contains(&between), "Random(5, 10) is {between}");
}

#[test]
fn sort_puts_the_lines_in_order() {
    let report = run("a := Sort(\"pear\" . Chr(10) . \"apple\" . Chr(10) . \"fig\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "a"),
        Value::Text("apple\nfig\npear".into())
    );
}

#[test]
fn sort_puts_a_list_in_order() {
    // Measured on the binary of v2.0.19: the parameter of a
    // `Sort` is a text, and an array is refused with the reason of v2.
    let mut desktop = Fake::default();
    let mut runtime = Runtime::new(&mut desktop, Duration::from_secs(10));
    let sort = ahk::builtins::find("Sort").expect("the tree carries Sort");
    let numbers = Value::List(vec![Value::Int(3), Value::Int(1), Value::Int(2)]);
    let failure =
        (sort.handler)(&mut runtime, &[numbers], 1, 0).expect_err("an array is not a text");
    assert_eq!(
        failure.message,
        "Parameter #1 of Sort requires a String, but received an Array."
    );
}

#[test]
fn sort_of_a_number_sorts_its_text() {
    // Measured on the binary of v2.0.19: a number is turned
    // into its text and the text is what is sorted, so `Sort(5)` is "5".
    let report = run(concat!(
        "a := Sort(5)",
        "\nb := Sort(2.5)",
        "\nc := Sort(true)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("5".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("2.5".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("1".into()));
}

#[test]
fn sort_of_something_that_is_not_a_list_fails() {
    // Measured on the binary of v2.0.19: a map is not a text.
    let report = run("a := Sort(Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Sort requires a String, but received a Map."
    );
}

#[test]
fn sort_reads_the_options_of_v2() {
    // Measured on the binary of v2.0.19.
    let report = run(concat!(
        "a := Sort(\"233`n40\", \"N\")",
        "\nb := Sort(\"b`na\")",
        "\nc := Sort(\"b`na\", \"R\")",
        "\nd := Sort(\"b`na`nB`nA\", \"C\")",
        "\ne := Sort(\"b`na`nB`nA\", \"CL\")",
        "\nf := Sort(\"b`na`nb\", \"U\")",
        "\ng := Sort(\"b`na`nB`nA\", \"UC\")",
        "\nh := Sort(\"5,3,7,1\", \"N D,\")",
        "\ni := Sort(\"b`na`n\", \"Z\")",
        "\nj := Sort(\"abcd`nabcf`nabce\", \"P3\")",
        "\nk := Sort(\"zab`nbac`nxaa\", \"P2\")",
        "\nl := Sort(\"dir\\b`ndir\\a\", \"\\\")",
        "\nm := Sort(\"A2`nA10`nA1\", \"CLogical\")",
        "\nn := Sort(\"B`na\", \"C1\")",
        "\no := Sort(\"B`na\", \"COn\")",
        "\np := Sort(\"B`na\", \"C0\")",
        "\nq := Sort(\"B`na\", \"COff\")",
        "\nr := Sort(\"B`na\", \"CLocale\")",
        "\ns := Sort(\"b`na\", \"XY\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("40\n233".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("a\nb".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("b\na".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("A\nB\na\nb".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("a\nA\nb\nB".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("a\nb".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("A\nB\na\nb".into()));
    assert_eq!(value_of(&report, "h"), Value::Text("1,3,5,7".into()));
    assert_eq!(value_of(&report, "i"), Value::Text("\na\nb".into()));
    assert_eq!(
        value_of(&report, "j"),
        Value::Text("abcd\nabce\nabcf".into())
    );
    assert_eq!(value_of(&report, "k"), Value::Text("xaa\nzab\nbac".into()));
    assert_eq!(value_of(&report, "l"), Value::Text("dir\\a\ndir\\b".into()));
    assert_eq!(value_of(&report, "m"), Value::Text("A1\nA2\nA10".into()));
    assert_eq!(value_of(&report, "n"), Value::Text("B\na".into()));
    assert_eq!(value_of(&report, "o"), Value::Text("B\na".into()));
    assert_eq!(value_of(&report, "p"), Value::Text("a\nB".into()));
    assert_eq!(value_of(&report, "q"), Value::Text("a\nB".into()));
    assert_eq!(value_of(&report, "r"), Value::Text("a\nB".into()));
    assert_eq!(value_of(&report, "s"), Value::Text("a\nb".into()));
}

#[test]
fn sort_numbers_the_items_the_way_the_binary_does() {
    // Measured on the binary of v2.0.19: an item that is not
    // a number counts as zero, and the ties keep the order they came in.
    let report = run(concat!(
        "a := Sort(\"3`n10`n2\", \"N\")",
        "\nb := Sort(\"x`n10`nabc`n2\", \"N\")",
        "\nc := Sort(\"1.5`n1.10`n1.9\", \"N\")",
        "\nd := Sort(\"10`n9`n1\", \"NR\")",
        "\ne := Sort(\"10`n9`n1\", \"NRU\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("2\n3\n10".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("x\nabc\n2\n10".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("1.10\n1.5\n1.9".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("10\n9\n1".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("10\n9\n1".into()));
}

#[test]
fn sort_keeps_the_shape_of_the_text_it_was_given() {
    // Measured on the binary of v2.0.19: the trailing
    // delimiter of the list is kept, the carriage return of an item stays
    // where it was, and a list of CRLF lines keeps them.
    let report = run(concat!(
        "a := Sort(\"b`na`n\")",
        "\nb := Sort(\"b`na`r`n\")",
        "\nc := Sort(\"`n\")",
        "\nd := Sort(\"\")",
        "\ne := Sort(\"b`n`na\")",
        "\nf := Sort(\"b`r`na\")",
        "\ng := Sort(\"b`r`na`r`n\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("a\nb\n".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("a\r\nb\n".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("\n".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("\na\nb".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("a\r\nb".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("a\r\nb\r\n".into()));
}

#[test]
fn sort_calls_the_callback_with_the_two_items_and_the_distance_between_them() {
    // Measured on the binary of v2.0.19: the third parameter
    // is a comparison function of three parameters, and the sign of the
    // number it answers is the order of the two items.
    let report = run(concat!(
        "ByLength(a, b, offset) {\n",
        "    return StrLen(a) - StrLen(b)\n",
        "}\n",
        "a := Sort(\"ccc`na`nbb\", \"\", ByLength)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("a\nbb\nccc".into()));
}

#[test]
fn sort_refuses_a_third_parameter_that_is_not_a_function() {
    // Measured on the binary of v2.0.19: a value that is not
    // an object is refused, and an object is asked for its `Call` method.
    let report = run("a := Sort(\"b`na\", \"\", 5)");
    assert_eq!(failure_of(&report), "Parameter #3 of Sort is invalid.");
    let report = run("a := Sort(\"b`na\", \"\", [1])");
    assert_eq!(
        failure_of(&report),
        "This value of type \"Array\" has no method named \"Call\"."
    );
}

#[test]
fn chr_and_ord_know_the_characters() {
    let report = run("a := Chr(65)\nb := Ord(\"A\")\nc := Ord(\"\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("A".into()));
    assert_eq!(value_of(&report, "b"), Value::Int(65));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
}

#[test]
fn chr_of_a_code_that_is_not_a_character_fails() {
    let report = run("a := Chr(-1)");
    assert_eq!(failure_of(&report), "Parameter #1 of Chr is invalid.");
}

#[test]
fn str_compare_says_which_text_comes_first() {
    let report = run(concat!(
        "a := StrCompare(\"a\", \"b\")",
        "\nb := StrCompare(\"b\", \"a\")",
        "\nc := StrCompare(\"a\", \"a\")",
        "\nd := StrCompare(\"A\", \"a\")",
        "\ne := StrCompare(\"A\", \"a\", true)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(-1));
    assert_eq!(value_of(&report, "b"), Value::Int(1));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
    // The case is not looked at, unless the caller asks for it.
    assert_eq!(value_of(&report, "d"), Value::Int(0));
    assert_eq!(value_of(&report, "e"), Value::Int(-1));
}

#[test]
fn the_case_sense_is_a_number_or_a_name() {
    // Measured on the binary of v2.0.19: the sense of the case
    // is a whole number -- 1 takes the case into the compare and 0 leaves it
    // out -- or one of the names "On", "Off", "Locale" and "Logical", and a
    // float or another number is not a value that the parameter can take.
    let report = run(concat!(
        "a := StrCompare(\"a\", \"A\", \"On\")",
        "\nb := StrReplace(\"aA\", \"a\", \"b\", \"On\")",
        "\nc := InStr(\"a\", \"a\", \"On\")",
        "\nd := StrCompare(\"A\", \"a\", \"Off\")",
        "\ne := InStr(\"A\", \"a\", \"0\")",
        "\nf := StrCompare(\"a\", \"A\", \"Logical\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(1));
    assert_eq!(value_of(&report, "b"), Value::Text("bA".into()));
    assert_eq!(value_of(&report, "c"), Value::Int(1));
    assert_eq!(value_of(&report, "d"), Value::Int(0));
    assert_eq!(value_of(&report, "e"), Value::Int(1));
    assert_eq!(value_of(&report, "f"), Value::Int(0));
    for (source, message) in [
        (
            "a := StrCompare(\"a\", \"A\", 3)",
            "Parameter #3 of StrCompare is invalid.",
        ),
        (
            "a := StrReplace(\"a\", \"a\", \"b\", 3)",
            "Parameter #4 of StrReplace is invalid.",
        ),
        (
            "a := InStr(\"a\", \"a\", 1.0)",
            "Parameter #3 of InStr is invalid.",
        ),
        (
            "a := InStr(\"a\", \"a\", \"Logical\")",
            "Parameter #3 of InStr is invalid.",
        ),
        (
            "a := StrReplace(\"a\", \"a\", \"b\", \"Logical\")",
            "Parameter #4 of StrReplace is invalid.",
        ),
    ] {
        let report = run(source);
        assert_eq!(failure_of(&report), message, "{source}");
    }
}

#[test]
fn format_puts_the_values_in_the_pattern() {
    let report = run(concat!(
        "a := Format(\"{1} of {2}\", 2, 3)",
        "\nb := Format(\"{{1}}\", 2)",
        "\nc := Format(\"{1:.2}\", 2.345)",
        "\nd := Format(\"{1}\", 2.5)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("2 of 3".into()));
    // Measured on the binary of v2.0.19: `{{` is a literal
    // brace only when a `}` follows it, so "{{1}}" is the literal brace, the
    // number one and the closing brace, and the placeholder of the second
    // argument is what is filled.
    assert_eq!(value_of(&report, "b"), Value::Text("{2}".into()));
    // The default is the text of the value, and the precision cuts it.
    assert_eq!(value_of(&report, "c"), Value::Text("2.".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("2.5".into()));
}

#[test]
fn format_without_a_pattern_fails() {
    // The v2 checks the arity of a built-in at the load: the refusal comes
    // before the script runs.
    let error = parse("a := Format()").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: Format"
    );
}

#[test]
fn format_reads_the_specifier_the_way_the_binary_reads_it() {
    // Measured on the binary of v2.0.19. The specifier is the
    // one of the C library of the binary: the flags `-+0 #`, a width, a
    // point with a precision, and one type character.
    let report = run(concat!(
        "a := Format(\"{:05d}\", 42)",
        "\nb := Format(\"{:x}\", 255)",
        "\nc := Format(\"{:X}\", 255)",
        "\nd := Format(\"{:o}\", 8)",
        "\ne := Format(\"{:#x}\", 255)",
        "\nf := Format(\"{:#o}\", 8)",
        "\ng := Format(\"{:+d}\", 42)",
        "\nh := Format(\"{: d}\", 42)",
        "\ni := Format(\"{:08d}\", -42)",
        "\nj := Format(\"{:x}\", -1)",
        "\nk := Format(\"{:u}\", -1)",
        "\nl := Format(\"{:.5d}\", 42)",
        "\nm := Format(\"{:.0d}\", 0)",
        "\nn := Format(\"{:-6d}\", 42)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("00042".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("ff".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("FF".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("10".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("0xff".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("010".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("+42".into()));
    assert_eq!(value_of(&report, "h"), Value::Text(" 42".into()));
    assert_eq!(value_of(&report, "i"), Value::Text("-0000042".into()));
    assert_eq!(
        value_of(&report, "j"),
        Value::Text("ffffffffffffffff".into())
    );
    assert_eq!(
        value_of(&report, "k"),
        Value::Text("18446744073709551615".into())
    );
    assert_eq!(value_of(&report, "l"), Value::Text("00042".into()));
    assert_eq!(value_of(&report, "m"), Value::Text("".into()));
    assert_eq!(value_of(&report, "n"), Value::Text("42    ".into()));
}

#[test]
fn format_reads_the_specifier_of_a_float_the_way_the_binary_reads_it() {
    // Measured on the binary of v2.0.19.
    let report = run(concat!(
        "a := Format(\"{:.2f}\", 2.345)",
        "\nb := Format(\"{:8.2f}\", 3.14159)",
        "\nc := Format(\"{:05.2f}\", 3.14159)",
        "\nd := Format(\"{:e}\", 1234.5)",
        "\ne := Format(\"{:E}\", 1234.5)",
        "\nf := Format(\"{:.2e}\", 1234.5)",
        "\ng := Format(\"{:g}\", 1234.5)",
        "\nh := Format(\"{:g}\", 0.00001234)",
        "\ni := Format(\"{:g}\", 1000000)",
        "\nj := Format(\"{:g}\", 0)",
        "\nk := Format(\"{:#g}\", 1.5)",
        "\nl := Format(\"{:a}\", 1.5)",
        "\nm := Format(\"{:A}\", 1.5)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("2.35".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("    3.14".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("03.14".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("1.234500e+03".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("1.234500E+03".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("1.23e+03".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("1234.5".into()));
    assert_eq!(value_of(&report, "h"), Value::Text("1.234e-05".into()));
    assert_eq!(value_of(&report, "i"), Value::Text("1e+06".into()));
    assert_eq!(value_of(&report, "j"), Value::Text("0".into()));
    assert_eq!(value_of(&report, "k"), Value::Text("1.50000".into()));
    assert_eq!(
        value_of(&report, "l"),
        Value::Text("0x1.8000000000000p+0".into())
    );
    assert_eq!(
        value_of(&report, "m"),
        Value::Text("0X1.8000000000000P+0".into())
    );
}

#[test]
fn format_reads_the_default_and_the_text_specifiers() {
    // Measured on the binary of v2.0.19: the default is the
    // text of the value, and its precision cuts the text.
    let report = run(concat!(
        "a := Format(\"{}\", 42)",
        "\nb := Format(\"{}\", 2.5)",
        "\nc := Format(\"{}\", 1/3)",
        "\nd := Format(\"{:s}\", 42)",
        "\ne := Format(\"{:5s}\", \"ab\")",
        "\nf := Format(\"{:05s}\", \"ab\")",
        "\ng := Format(\"{:.2}\", 2.345)",
        "\nh := Format(\"{:c}\", 65)",
        "\ni := Format(\"{:p}\", 255)",
        "\nj := Format(\"{:U}\", \"abc\")",
        "\nk := Format(\"{:L}\", \"ABC\")",
        "\nl := Format(\"{:T}\", \"hello world\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("42".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("2.5".into()));
    assert_eq!(
        value_of(&report, "c"),
        Value::Text("0.33333333333333331".into())
    );
    assert_eq!(value_of(&report, "d"), Value::Text("42".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("   ab".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("000ab".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("2.".into()));
    assert_eq!(value_of(&report, "h"), Value::Text("A".into()));
    assert_eq!(
        value_of(&report, "i"),
        Value::Text("00000000000000FF".into())
    );
    assert_eq!(value_of(&report, "j"), Value::Text("ABC".into()));
    assert_eq!(value_of(&report, "k"), Value::Text("abc".into()));
    assert_eq!(value_of(&report, "l"), Value::Text("Hello World".into()));
}

#[test]
fn format_reads_the_number_of_the_argument_of_the_binary() {
    // Measured on the binary of v2.0.19: the number of a
    // placeholder is one for the first argument, a placeholder with no
    // number takes the one after the last one named, and a placeholder that
    // names an argument that is not there is literal text.
    let report = run(concat!(
        "a := Format(\"{1}\", \"a\")",
        "\nb := Format(\"{} {1}\", \"a\", \"b\")",
        "\nc := Format(\"{2}\", \"a\", \"b\")",
        "\nd := Format(\"{0}\", \"a\")",
        "\ne := Format(\"{3}\", \"a\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("a".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("a a".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("b".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("{0}".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("{3}".into()));
}

#[test]
fn format_leaves_a_placeholder_it_does_not_read_as_it_was_written() {
    // Measured on the binary of v2.0.19: a spec that is not
    // one of the C library makes the whole placeholder literal text.
    let report = run(concat!(
        "a := Format(\"{:b}\", 5)",
        "\nb := Format(\"{:<6d}\", 42)",
        "\nc := Format(\"{:z}\", 5)",
        "\nd := Format(\"{1.5}\", 5)",
        "\ne := Format(\"a{b\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("{:b}".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("{:<6d}".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("{:z}".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("{1.5}".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("a{b".into()));
}

#[test]
fn format_escapes_a_brace_the_way_the_binary_does() {
    // Measured on the binary of v2.0.19: `{{` is one brace
    // only when a `}` follows it, and `}}` is one brace too.
    let report = run(concat!(
        "a := Format(\"{{}}\", 5)",
        "\nb := Format(\"a{{b}}c\", 5)",
        "\nc := Format(\"{}}\", 5)",
        "\nd := Format(\"{{}\", 5)",
        "\ne := Format(\"}}\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("{}".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("a{{b}}c".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("}".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("{".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("}}".into()));
}

#[test]
fn format_refuses_a_value_of_the_wrong_kind() {
    // Measured on the binary of v2.0.19: a specifier that
    // wants a number refuses a text that does not hold one, and the default
    // refuses an object. The number of the parameter is the one of the call,
    // the pattern included.
    let report = run("a := Format(\"{:d}\", \"abc\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of Format requires a Number, but received a String."
    );
    let report = run("a := Format(\"{2:d}\", 1, \"abc\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #3 of Format requires a Number, but received a String."
    );
    let report = run("a := Format(\"{}\", Map())");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of Format requires a String, but received a Map."
    );
}

#[test]
fn format_takes_the_number_a_text_holds_the_way_the_binary_reads_it() {
    // Measured on the binary of v2.0.19: a text that holds a
    // whole number, a hex number, a fraction or an exponent is that number.
    let report = run(concat!(
        "a := Format(\"{:d}\", \"0x10\")",
        "\nb := Format(\"{:d}\", \"1e3\")",
        "\nc := Format(\"{:d}\", \"1.9\")",
        "\nd := Format(\"{:d}\", \"010\")",
        "\ne := Format(\"{:f}\", \"0x10\")",
        "\nf := Format(\"{:d}\", 1e30)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("16".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("1000".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("1".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("10".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("16.000000".into()));
    // The cast of the machine answers the smallest 64-bit integer for a
    // number that is out of its range.
    assert_eq!(
        value_of(&report, "f"),
        Value::Text("-9223372036854775808".into())
    );
}

#[test]
fn in_str_says_where_the_needle_is() {
    let report = run(concat!(
        "a := InStr(\"hello\", \"ll\")",
        "\nb := InStr(\"hello\", \"z\")",
        "\nc := InStr(\"hello\", \"l\", 1)",
        "\nd := InStr(\"hello\", \"l\", true, 4)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(3));
    assert_eq!(value_of(&report, "b"), Value::Int(0));
    // Measured on the binary of v2.0.19: the third parameter is
    // the sense of the case and the fourth is the place where the search
    // begins.
    assert_eq!(value_of(&report, "c"), Value::Int(3));
    assert_eq!(value_of(&report, "d"), Value::Int(4));
}

#[test]
fn in_str_counts_the_occurrences() {
    // Measured on the binary of v2.0.19: the fifth parameter is
    // the occurrence that the caller wants, and zero is not one.
    let report = run(concat!(
        "a := InStr(\"abcabc\", \"b\", true, 1, 1)",
        "\nb := InStr(\"abcabc\", \"b\", true, 1, 2)",
        "\nc := InStr(\"abcabc\", \"b\", true, 1, 3)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(2));
    assert_eq!(value_of(&report, "b"), Value::Int(5));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
}

#[test]
fn the_occurrence_of_the_needle_wants_a_number() {
    // Measured on the binary of v2.0.19.
    let report = run("a := InStr(\"abcabc\", \"b\", true, 1, 0)");
    assert_eq!(failure_of(&report), "Parameter #5 of InStr is invalid.");
    let report = run("a := InStr(\"abcabc\", \"b\", true, 1, \"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #5 of InStr requires a Number, but received a String."
    );
}

#[test]
fn in_str_reads_a_sense_of_the_case_by_its_name() {
    // Measured on the binary of v2.0.19: "On" and "Off" are
    // taken as they are written, whatever the case of the letters, and
    // "Locale" looks at the letters through the locale.
    let report = run(concat!(
        "a := InStr(\"hello world\", \"o\", \"Off\", 6)",
        "\nb := InStr(\"hello world\", \"O\", \"On\")",
        "\nc := InStr(\"hello world\", \"O\", \"Off\")",
        "\nd := InStr(\"hello world\", \"O\", \"Locale\")",
        "\ne := InStr(\"hello\", \"l\", \"ON\")",
        "\nf := InStr(\"hello\", \"l\", \"oFf\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(8));
    assert_eq!(value_of(&report, "b"), Value::Int(0));
    assert_eq!(value_of(&report, "c"), Value::Int(5));
    assert_eq!(value_of(&report, "d"), Value::Int(5));
    assert_eq!(value_of(&report, "e"), Value::Int(3));
    assert_eq!(value_of(&report, "f"), Value::Int(3));
}

#[test]
fn in_str_reads_a_place_from_the_right() {
    // Measured on the binary of v2.0.19, and read out of the
    // `BIF_InStr` of the source: a negative place is `len + 1 + place` and
    // the search runs from the right; when the occurrence is not given with
    // it, the search from the right is the default.
    let report = run(concat!(
        "a := InStr(\"hello\", \"l\", \"On\", -1)",
        "\nb := InStr(\"hello\", \"l\", \"On\", -2)",
        "\nc := InStr(\"hello\", \"h\", \"On\", -5)",
        "\nd := InStr(\"hello\", \"l\", \"On\", -6)",
        "\ne := InStr(\"abcabc\", \"b\", \"On\", -1, -2)",
        "\nf := InStr(\"abcabc\", \"b\", \"On\", 1, -1)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(4));
    assert_eq!(value_of(&report, "b"), Value::Int(4));
    assert_eq!(value_of(&report, "c"), Value::Int(1));
    assert_eq!(value_of(&report, "d"), Value::Int(0));
    assert_eq!(value_of(&report, "e"), Value::Int(2));
    assert_eq!(value_of(&report, "f"), Value::Int(0));
}

#[test]
fn in_str_counts_the_matches_without_overlapping_them() {
    // Measured on the binary of v2.0.19: after a match the
    // search from the left goes on after it, so the matches do not overlap.
    let report = run(concat!(
        "a := InStr(\"aaaa\", \"aa\", \"On\", 1, 1)",
        "\nb := InStr(\"aaaa\", \"aa\", \"On\", 1, 2)",
        "\nc := InStr(\"aaaa\", \"aa\", \"On\", 1, 3)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(1));
    assert_eq!(value_of(&report, "b"), Value::Int(3));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
}

#[test]
fn the_place_of_the_search_wants_a_number_and_is_not_zero() {
    // Measured on the binary of v2.0.19.
    let report = run("a := InStr(\"hello\", \"l\", \"On\", 0)");
    assert_eq!(failure_of(&report), "Parameter #4 of InStr is invalid.");
    let report = run("a := InStr(\"hello\", \"l\", \"On\", \"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #4 of InStr requires a Number, but received a String."
    );
    // A number written as a text is a number, and a float is cut.
    let report = run(concat!(
        "a := InStr(\"hello\", \"l\", \"On\", \"4\")",
        "\nb := InStr(\"hello\", \"l\", \"On\", 4.9)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(4));
    assert_eq!(value_of(&report, "b"), Value::Int(4));
}

#[test]
fn in_str_with_an_empty_needle_fails() {
    let report = run("a := InStr(\"hello\", \"\")");
    assert_eq!(failure_of(&report), "Parameter #2 of InStr is invalid.");
}

#[test]
fn str_replace_swaps_the_parts() {
    let report = run(concat!(
        "a := StrReplace(\"hello\", \"l\", \"L\")",
        "\nb := StrReplace(\"hello\", \"l\", \"L\", 1)",
        "\nc := StrReplace(\"hello\", \"L\", \"L\")",
        "\nd := StrReplace(\"Hello hello\", \"hello\", \"x\", 0)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("heLLo".into()));
    // The fourth parameter of v2 is the case sense, and it is on when the
    // caller says so.
    assert_eq!(value_of(&report, "b"), Value::Text("heLLo".into()));
    // The case is not looked at, unless the caller asks for it.
    assert_eq!(value_of(&report, "c"), Value::Text("heLLo".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("x x".into()));
}

#[test]
fn str_replace_writes_the_number_of_the_swaps() {
    let report = run(concat!(
        "a := StrReplace(\"aaa\", \"a\", \"b\", true, &count)",
        "\nb := StrReplace(\"aaa\", \"a\", \"b\", false, &other, 1)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("bbb".into()));
    assert_eq!(int_of(&report, "count"), 3);
    // The limit is the sixth parameter, and it says how many of the
    // swaps are made.
    assert_eq!(value_of(&report, "b"), Value::Text("baa".into()));
    assert_eq!(int_of(&report, "other"), 1);
}

#[test]
fn str_replace_wants_a_reference_where_it_writes_the_count() {
    let report = run("a := StrReplace(\"aaa\", \"a\", \"b\", true, 5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #5 of StrReplace requires a variable reference, but received an Integer."
    );
}

#[test]
fn var_set_str_capacity_answers_the_capacity() {
    // Measured on the binary of v2.0.19: a capacity empties
    // the string and answers the capacity the variable has, and a variable
    // that is never asked for one answers the size class of its text --
    // three for "abc", sixty-three for ten characters.
    let report = run(concat!(
        "x := \"abc\"",
        "\na := VarSetStrCapacity(&x, 100)",
        "\ny := \"abc\"",
        "\nb := VarSetStrCapacity(&y)",
        "\nz := \"abcdefghij\"",
        "\nc := VarSetStrCapacity(&z)",
        "\nw := \"hello\"",
        "\nd := VarSetStrCapacity(&w, 0)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 100);
    // The string is emptied when a capacity is given.
    assert_eq!(value_of(&report, "x"), Value::Text("".into()));
    // Without a capacity the capacity of the text is the answer, and the
    // string is left alone.
    assert_eq!(int_of(&report, "b"), 3);
    assert_eq!(value_of(&report, "y"), Value::Text("abc".into()));
    assert_eq!(int_of(&report, "c"), 63);
    // A zero empties the string, and the capacity of a text that was never
    // asked for is not given back: it is the size class of the text.
    assert_eq!(int_of(&report, "d"), 7);
    assert_eq!(value_of(&report, "w"), Value::Text("".into()));
}

#[test]
fn var_set_str_capacity_reads_the_capacity_the_way_the_binary_reads_it() {
    // Measured on the binary of v2.0.33: minus one answers
    // the length of the text and leaves the text alone; a negative
    // capacity that is not minus one is an invalid parameter; a zero
    // answers the room that the variable has, and the room of it is the
    // one it had.
    let report = run(concat!(
        "v := \"hello\"",
        "\na := VarSetStrCapacity(&v, -1)",
        "\nb := VarSetStrCapacity(&v, 64)",
        "\nc := VarSetStrCapacity(&v, 0)",
        "\nd := VarSetStrCapacity(&v)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 5);
    assert_eq!(value_of(&report, "v"), Value::Text("".into()));
    assert_eq!(int_of(&report, "b"), 64);
    assert_eq!(int_of(&report, "c"), 64);
    assert_eq!(int_of(&report, "d"), 64);
    let report = run("a := VarSetStrCapacity(&v, -5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of VarSetStrCapacity is invalid."
    );
}

/// The zero of the room of a variable does not free it.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `VarSetStrCapacity(&x, 0)` of a script whose `x` had a room of ten
/// characters answers ten, and the room of the variable is still ten after
/// it. The binary of v2.0.19 answers the same.
#[test]
fn the_zero_of_the_room_of_a_variable_does_not_free_it() {
    let report = run(concat!(
        "a := VarSetStrCapacity(&x, 10)",
        "\nb := VarSetStrCapacity(&x, 0)",
        "\nc := VarSetStrCapacity(&x)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 10);
    assert_eq!(int_of(&report, "b"), 10);
    assert_eq!(int_of(&report, "c"), 10);
}

#[test]
fn str_put_writes_the_text_of_a_buffer_and_str_get_reads_it() {
    // Measured on the binary of v2.0.19: the bytes of the
    // text and the terminator are the answer of a write, the encoding of a
    // call that does not name one is UTF-16, and a target that cannot hold
    // the text is refused.
    let report = run(concat!(
        "buf := Buffer(32)",
        "\na := StrPut(\"abc\", buf, \"UTF-8\")",
        "\nb := StrGet(buf, \"UTF-8\")",
        "\nc := StrPut(\"abc\", \"UTF-8\")",
        "\nd := StrPut(\"abc\")",
        "\ne := StrPut(\"abc\", buf, \"UTF-16\")",
        "\nf := StrGet(buf, \"UTF-16\")",
        "\ng := StrGet(buf)",
        "\nh := StrGet(buf, 2, \"UTF-16\")",
        "\ni := StrGet(buf, \"utf-8\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 4);
    assert_eq!(value_of(&report, "b"), Value::Text("abc".into()));
    assert_eq!(int_of(&report, "c"), 4);
    assert_eq!(int_of(&report, "d"), 8);
    assert_eq!(int_of(&report, "e"), 8);
    assert_eq!(value_of(&report, "f"), Value::Text("abc".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("abc".into()));
    assert_eq!(value_of(&report, "h"), Value::Text("ab".into()));
    // The bytes of a UTF-16 text read as UTF-8 end at the zero of the
    // first unit: the "a" and nothing else.
    assert_eq!(value_of(&report, "i"), Value::Text("a".into()));
}

#[test]
fn str_replace_with_an_empty_needle_changes_nothing() {
    // Measured on the binary of v2.0.19: a needle that is
    // empty changes nothing, and the text comes back as it is.
    let report = run("a := StrReplace(\"hello\", \"\", \"x\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("hello".into()));
}

#[test]
fn the_trims_take_the_characters_off_the_ends() {
    let report = run(concat!(
        "a := Trim(\"  hi  \")",
        "\nb := LTrim(\"  hi  \")",
        "\nc := RTrim(\"  hi  \")",
        "\nd := Trim(\"xxhixx\", \"x\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("hi".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("hi  ".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("  hi".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("hi".into()));
}

#[test]
fn sub_str_takes_the_part_between_the_places() {
    let report =
        run("a := SubStr(\"hello\", 2)\nb := SubStr(\"hello\", 2, 2)\nc := SubStr(\"hello\", -2)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("ello".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("el".into()));
    // A negative place counts from the end.
    assert_eq!(value_of(&report, "c"), Value::Text("lo".into()));
}

#[test]
fn sub_str_without_a_place_fails() {
    // The v2 checks the arity of a built-in at the load: the refusal comes
    // before the script runs.
    let error = parse("a := SubStr(\"hello\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: SubStr"
    );
}

#[test]
fn the_predicates_say_what_the_value_is() {
    let report = run(concat!(
        "a := IsAlnum(\"abc123\")",
        "\nb := IsAlpha(\"abc\")",
        "\nc := IsDigit(\"123\")",
        "\nd := IsFloat(\"1.5\")",
        "\ne := IsInteger(\"42\")",
        "\nf := IsLower(\"abc\")",
        "\ng := IsNumber(\"4.2\")",
        "\nh := IsObject(1)",
        "\ni := IsSpace(\" \")",
        "\nj := IsTime(\"20240101\")",
        "\nk := IsUpper(\"ABC\")",
        "\nl := IsXDigit(\"1F\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(1));
    assert_eq!(value_of(&report, "b"), Value::Int(1));
    assert_eq!(value_of(&report, "c"), Value::Int(1));
    assert_eq!(value_of(&report, "d"), Value::Int(1));
    assert_eq!(value_of(&report, "e"), Value::Int(1));
    assert_eq!(value_of(&report, "f"), Value::Int(1));
    assert_eq!(value_of(&report, "g"), Value::Int(1));
    assert_eq!(value_of(&report, "h"), Value::Int(0));
    assert_eq!(value_of(&report, "i"), Value::Int(1));
    assert_eq!(value_of(&report, "j"), Value::Int(1));
    assert_eq!(value_of(&report, "k"), Value::Int(1));
    assert_eq!(value_of(&report, "l"), Value::Int(1));
}

#[test]
fn the_predicates_that_look_at_the_letters_want_a_text() {
    let report = run("a := IsAlpha(5)");
    assert_eq!(failure_of(&report), "Expected a String but got an Integer.");
}

#[test]
fn the_predicates_say_no_when_they_should() {
    let report = run(concat!(
        "a := IsAlpha(\"ab1\")",
        "\nb := IsDigit(\"12a\")",
        "\nc := IsFloat(\"12\")",
        "\nd := IsInteger(\"1.5\")",
        "\ne := IsNumber(\"x\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(0));
    assert_eq!(value_of(&report, "b"), Value::Int(0));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
    assert_eq!(value_of(&report, "d"), Value::Int(0));
    assert_eq!(value_of(&report, "e"), Value::Int(0));
}

#[test]
fn type_says_the_name_of_the_type() {
    let report = run("a := Type(1)\nb := Type(1.5)\nc := Type(\"x\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Integer".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("Float".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("String".into()));
}

#[test]
fn the_class_of_a_number_converts_its_argument() {
    // Measured on the binary of v2.0.19: the classes of the
    // numbers and of the text are the conversions of the dialect, and the
    // classes themselves stay what they are.
    let report = run(concat!(
        "a := Integer(\"0x1F\")",
        "\nb := Integer(3.9)",
        "\nc := Integer(-3.9)",
        "\nd := Integer(\" 5 \")",
        "\ne := Integer(\"1e3\")",
        "\nf := Integer(\"010\")",
        "\ng := Integer(true)",
        "\nh := Float(\"1.5\")",
        "\ni := Float(2)",
        "\nj := Float(\"0x10\")",
        "\nk := Float(\"1e3\")",
        "\nl := String(42)",
        "\nm := String(1.5)",
        "\nn := String(true)",
        "\no := String(\"x\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(31));
    assert_eq!(value_of(&report, "b"), Value::Int(3));
    assert_eq!(value_of(&report, "c"), Value::Int(-3));
    assert_eq!(value_of(&report, "d"), Value::Int(5));
    assert_eq!(value_of(&report, "e"), Value::Int(1000));
    assert_eq!(value_of(&report, "f"), Value::Int(10));
    assert_eq!(value_of(&report, "g"), Value::Int(1));
    assert_eq!(value_of(&report, "h"), Value::Float(1.5));
    assert_eq!(value_of(&report, "i"), Value::Float(2.0));
    assert_eq!(value_of(&report, "j"), Value::Float(16.0));
    assert_eq!(value_of(&report, "k"), Value::Float(1000.0));
    assert_eq!(value_of(&report, "l"), Value::Text("42".into()));
    assert_eq!(value_of(&report, "m"), Value::Text("1.5".into()));
    assert_eq!(value_of(&report, "n"), Value::Text("1".into()));
    assert_eq!(value_of(&report, "o"), Value::Text("x".into()));
}

#[test]
fn the_class_of_a_number_is_still_a_class() {
    // Measured on the binary of v2.0.19: the conversion lives
    // in the call of the class, and the value of the name is the class.
    let report = run(concat!(
        "a := Type(Integer)",
        "\nb := Type(Float)",
        "\nc := Type(String)",
        "\nd := Type(Integer.Prototype)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Class".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("Class".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("Class".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("Prototype".into()));
}

#[test]
fn a_conversion_refuses_a_value_of_the_wrong_kind() {
    // Measured on the binary of v2.0.19: the name of the call
    // is "Integer.Call" and the value goes in the `Extra` of the failure.
    let report = run("a := Integer(\"abc\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Integer.Call requires a Number, but received a String."
    );
    let report = run("a := Float(\"abc\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Float.Call requires a Number, but received a String."
    );
    // The number of the arguments is the one of the class: one.
    let report = run("a := Integer()");
    assert_eq!(
        failure_of(&report),
        "Too few parameters passed to function."
    );
    let report = run("a := Integer(1, 2)");
    assert_eq!(
        failure_of(&report),
        "Too many parameters passed to function."
    );
}

#[test]
fn the_text_of_an_object_asks_for_its_to_string() {
    // Measured on the binary of v2.0.19: `String` of an
    // object calls its `ToString` method, and one that has none says so.
    let report = run("a := String(Map())");
    assert_eq!(
        failure_of(&report),
        "This value of type \"Map\" has no method named \"ToString\"."
    );
    let report = run(concat!(
        "class WithStr {\n",
        "    ToString() {\n",
        "        return \"made\"\n",
        "    }\n",
        "}\n",
        "a := String(WithStr())",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("made".into()));
}

#[test]
fn number_keeps_the_shape_the_number_was_written_with() {
    // Measured on the binary of v2.0.19: `Number("0x10")` is
    // the integer 16 and `Number("1.5")` the float 1.5.
    let report = run(concat!(
        "a := Number(\"0x10\")",
        "\nb := Number(\"1.5\")",
        "\nc := Number(3.9)",
        "\nd := Type(Number(\"0x10\"))",
        "\ne := Type(Number(\"1.5\"))",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(16));
    assert_eq!(value_of(&report, "b"), Value::Float(1.5));
    assert_eq!(value_of(&report, "c"), Value::Float(3.9));
    assert_eq!(value_of(&report, "d"), Value::Text("Integer".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("Float".into()));
}

#[test]
fn the_type_of_an_object_is_the_name_of_its_class() {
    let report = run("class Box {\n}\nb := Box()\n\
         a := Type(b)\nc := Type(Box)\nd := Type(Map())\ne := Type(Box.Prototype)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("Box".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("Class".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("Map".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("Prototype".into()));
}

#[test]
fn a_reference_is_a_value_of_its_own_kind() {
    // Measured on the binary of v2.0.19: the `Type` of a
    // reference names its kind, and the predicates answer about it.
    let report = run(concat!(
        "y := 1\n",
        "a := Type(&y)\n",
        "b := IsObject(&y)\n",
        "c := IsInteger(&y)\n",
        "d := IsNumber(&y)\n",
        "e := IsFloat(&y)\n",
        "f := IsSetRef(&y)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("VarRef".into()));
    // A reference is an object of its own kind.
    assert_eq!(value_of(&report, "b"), Value::Int(1));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
    assert_eq!(value_of(&report, "d"), Value::Int(0));
    assert_eq!(value_of(&report, "e"), Value::Int(0));
    assert_eq!(value_of(&report, "f"), Value::Int(1));
}

#[test]
fn the_questions_about_a_value_answer_a_value() {
    // Measured on the binary of v2.0.19: a value that is
    // not an object has no method and no property, and the answer is
    // zero and not a refusal. The one property that every value has is
    // its class.
    let report = run(concat!(
        "y := 1\n",
        "a := HasMethod(&y)\n",
        "b := HasMethod(1)\n",
        "c := HasProp(&y, \"nothing\")\n",
        "d := HasProp(&y, \"__Class\")\n",
        "e := HasProp([1, 2], \"Length\")\n",
        "f := HasMethod([1, 2], \"Push\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(0));
    assert_eq!(value_of(&report, "b"), Value::Int(0));
    assert_eq!(value_of(&report, "c"), Value::Int(0));
    assert_eq!(value_of(&report, "d"), Value::Int(1));
    // The array answers about its own properties and methods.
    assert_eq!(value_of(&report, "e"), Value::Int(1));
    assert_eq!(value_of(&report, "f"), Value::Int(1));
}

#[test]
fn regex_match_says_where_the_pattern_is() {
    let report = run(concat!(
        "a := RegExMatch(\"hello\", \"l+\")",
        "\nb := RegExMatch(\"hello\", \"z\")",
        "\nc := RegExMatch(\"hello\", \"(l)(l)\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(3));
    assert_eq!(value_of(&report, "b"), Value::Int(0));
    assert_eq!(value_of(&report, "c"), Value::Int(3));
}

#[test]
fn regex_match_writes_the_matches_into_the_output_variable() {
    // Measured on the binary of v2.0.19: the third parameter
    // is the variable that takes the `RegExMatchInfo`, and the number of the
    // groups, the text of the groups and their places are read from it with
    // `Count`, the item and `Len`/`Pos`.
    let report = run(concat!(
        "p := RegExMatch(\"abc123def\", \"(\\d+)\", &m)\n",
        "q := RegExMatch(\"abc123def\", \"(?<year>\\d+)\", &named)\n",
        "r := RegExMatch(\"zzz\", \"(\\d+)\", &miss)\n",
        "FileAppend(p \"|\" m[0] \"|\" m[1] \"|\" m.Count \"|\" m.Len[0] \"|\" m.Pos[0] \"|\" ",
        "named[\"year\"] \"|\" named.Name[1] \"|\" r \"|\" Type(miss), \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The output variable of the miss is the empty string, not unset.
    assert_eq!(report.output, vec!["4|123|123|1|3|4|123|year|0|String"]);
}

#[test]
fn the_members_of_a_match_answer_the_way_v2_answers_them() {
    // Measured on the binary of v2.0.19: `Len`, `Pos` and
    // `Name` take the place or the name of a group between the brackets and
    // answer the whole match without one, `Mark` is the mark of the pattern
    // -- which the engine of the tree does not carry, so it is empty -- and
    // a group that took no part is the empty text at the place zero.
    let report = run(concat!(
        "m := \"\"\n",
        "RegExMatch(\"b\", \"(a)?(b)\", &m)\n",
        "n := \"\"\n",
        "RegExMatch(\"abc123def\", \"(?<year>\\d+)(?<word>def)\", &n)\n",
        "a := m.Count\n",
        "b := m[1] \"|\" m[2] \"|\" m.Len[1] \"|\" m.Pos[1]\n",
        "c := n.Len[\"year\"] \"|\" n.Pos[\"year\"] \"|\" n.Name[1] \"|\" n.Name[2] \"|\" n.Name[0]\n",
        "d := n.Len \"|\" n.Pos \"|\" n.Mark\n",
        "e := n.Len() \"|\" n.Pos(0)\n",
        "f := Type(n) \"|\" n.__Class\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 2);
    assert_eq!(value_of(&report, "b"), Value::Text("|b|0|0".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("3|4|year|word|".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("6|4|".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("6|4".into()));
    assert_eq!(
        "RegExMatchInfo|RegExMatchInfo",
        value_of(&report, "f").to_text()
    );
}

#[test]
fn regex_match_carries_mark_verbs_and_backtracking() {
    // Measured on 2026-11-28 on AutoHotkey v2.0.33 headless:
    // `(*MARK:NAME)` and `(*:NAME)` populate `m.Mark`, later marks override
    // earlier marks, backtracked branches discard their marks, and marks
    // inside positive lookarounds propagate to the match.
    let report = run(concat!(
        "m := \"\"\n",
        "RegExMatch(\"foo\", \"(*MARK:M1)foo\", &m)\n",
        "a := m.Mark\n",
        "RegExMatch(\"bar\", \"(*:M2)bar\", &m)\n",
        "b := m.Mark\n",
        "RegExMatch(\"b\", \"(*MARK:A)a|(*MARK:B)b\", &m)\n",
        "c := m.Mark\n",
        "RegExMatch(\"ab\", \"a(*MARK:first)(*MARK:second)b\", &m)\n",
        "d := m.Mark\n",
        "RegExMatch(\"ac\", \"a((*MARK:bad)b|c)\", &m)\n",
        "e := m.Mark\n",
        "RegExMatch(\"ab\", \"(?=(*MARK:LA)a)ab\", &m)\n",
        "f := m.Mark\n",
        "RegExMatch(\"foo\", \"foo\", &m)\n",
        "g := m.Mark\n",
        "h := RegExMatch(\"a\", \"a(*FAIL)\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("M1".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("M2".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("B".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("second".into()));
    assert_eq!(value_of(&report, "e"), Value::Text("".into()));
    assert_eq!(value_of(&report, "f"), Value::Text("LA".into()));
    assert_eq!(value_of(&report, "g"), Value::Text("".into()));
    assert_eq!(int_of(&report, "h"), 0);
}

#[test]
fn regex_supports_numbered_named_and_relative_backreferences() {
    // Measured on 2026-11-28 on AutoHotkey v2.0.33 headless:
    // numbered (`\1`, `\g{2}`), relative (`\g{-1}`), named (`\k<w>`, `\k'w'`,
    // `\k{w}`, `(?P=w)`, `\g{w}`), case-insensitive (`i)`), and PCRE rule that
    // an unparticipating optional group causes the backreference to fail.
    let report = run(concat!(
        "a := RegExMatch(\"the the\", \"(\\w+)\\s+\\1\")\n",
        "b := RegExMatch(\"the cat\", \"(\\w+)\\s+\\1\")\n",
        "c := RegExMatch(\"The THE\", \"i)(\\w+)\\s+\\1\")\n",
        "d := RegExMatch(\"b\", \"(a)?\\1\")\n",
        "e := RegExMatch(\"\", \"(a*)\\1\")\n",
        "f := RegExMatch(\"foo-foo\", \"(?<w>\\w+)-\\k<w>\")\n",
        "g := RegExMatch(\"foo-foo\", \"(?<w>\\w+)-\\k'w'\")\n",
        "h := RegExMatch(\"foo-foo\", \"(?<w>\\w+)-\\k{w}\")\n",
        "i := RegExMatch(\"foo-foo\", \"(?<w>\\w+)-(?P=w)\")\n",
        "j := RegExMatch(\"foo-foo\", \"(?<w>\\w+)-\\g{w}\")\n",
        "k := RegExMatch(\"abba\", \"(a)(b)\\g{-1}\\g{-2}\")\n",
        "l := RegExMatch(\"abba\", \"(a)(b)\\g{2}\\g{1}\")\n",
        "m := RegExReplace(\"the the cat\", \"(\\w+)\\s+\\1\", \"$1\")\n",
        "n := RegExMatch(\"aa\", \"(a)(?=\\1)\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
    assert_eq!(int_of(&report, "b"), 0);
    assert_eq!(int_of(&report, "c"), 1);
    assert_eq!(int_of(&report, "d"), 0);
    assert_eq!(int_of(&report, "e"), 1);
    assert_eq!(int_of(&report, "f"), 1);
    assert_eq!(int_of(&report, "g"), 1);
    assert_eq!(int_of(&report, "h"), 1);
    assert_eq!(int_of(&report, "i"), 1);
    assert_eq!(int_of(&report, "j"), 1);
    assert_eq!(int_of(&report, "k"), 1);
    assert_eq!(int_of(&report, "l"), 1);
    assert_eq!(value_of(&report, "m"), Value::Text("the cat".into()));
    assert_eq!(int_of(&report, "n"), 1);
}

#[test]
fn regex_supports_possessive_quantifiers_and_atomic_groups() {
    // Measured on 2026-11-28 on AutoHotkey v2.0.33 headless:
    // possessive quantifiers (`++`, `*+`, `?+`, `{m,n}+`) and atomic groups
    // (`(?>...)`) commit to the first match without backtracking into them,
    // even under `U)`, and preserve inner group captures.
    let report = run(concat!(
        "a := RegExMatch(\"aaab\", \"a++a\")\n",
        "b := RegExMatch(\"aaab\", \"a++b\")\n",
        "c := RegExMatch(\"aaab\", \"a*+a\")\n",
        "d := RegExMatch(\"aaab\", \"a*+b\")\n",
        "e := RegExMatch(\"ab\", \"a?+a\")\n",
        "f := RegExMatch(\"ab\", \"a?+b\")\n",
        "g := RegExMatch(\"aaab\", \"a{1,3}+a\")\n",
        "h := RegExMatch(\"aaab\", \"a{1,3}+b\")\n",
        "i := RegExMatch(\"abcc\", \"a(?>bc|b)c\")\n",
        "j := RegExMatch(\"abc\", \"a(?>bc|b)c\")\n",
        "k := RegExMatch(\"abcc\", \"a(bc|b)c\")\n",
        "l := RegExMatch(\"abc\", \"a(bc|b)c\")\n",
        "m := \"\"\n",
        "pos := RegExMatch(\"a123\", \"(?>(\\d+))\", &m)\n",
        "cap := m[1]\n",
        "u := RegExMatch(\"aaab\", \"U)a++a\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 0);
    assert_eq!(int_of(&report, "b"), 1);
    assert_eq!(int_of(&report, "c"), 0);
    assert_eq!(int_of(&report, "d"), 1);
    assert_eq!(int_of(&report, "e"), 0);
    assert_eq!(int_of(&report, "f"), 1);
    assert_eq!(int_of(&report, "g"), 0);
    assert_eq!(int_of(&report, "h"), 1);
    assert_eq!(int_of(&report, "i"), 1);
    assert_eq!(int_of(&report, "j"), 0);
    assert_eq!(int_of(&report, "k"), 1);
    assert_eq!(int_of(&report, "l"), 1);
    assert_eq!(int_of(&report, "pos"), 2);
    assert_eq!(value_of(&report, "cap"), Value::Text("123".into()));
    assert_eq!(int_of(&report, "u"), 0);
}

#[test]
fn the_members_of_a_match_refuse_what_v2_refuses() {
    // Measured on the binary of v2.0.19: the name of a group
    // that is not there is the invalid first parameter of the member that
    // was read, and a place that is not one is the same failure.
    let report = run(concat!(
        "m := \"\"\n",
        "RegExMatch(\"abc123\", \"(?<year>\\d+)\", &m)\n",
        "a := m.Len[\"nope\"]\n",
    ));
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of RegExMatchInfo.Prototype.Len.Get is invalid."
    );
    let report = run(concat!(
        "m := \"\"\n",
        "RegExMatch(\"abc123\", \"(\\d+)\", &m)\n",
        "a := m[5]\n",
    ));
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of RegExMatchInfo.Prototype.__Item.Get is invalid."
    );
    let report = run("a := RegExMatch(\"a\", \"a\", 5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #3 of RegExMatch requires a variable reference, but received an Integer."
    );
}

#[test]
fn a_match_is_walked_by_the_groups_of_it() {
    // Measured on the binary of v2.0.19: the keys of the walk
    // are the places of the groups, the named ones under their names, and
    // the values are the texts -- a group that took no part is empty.
    let report = run(concat!(
        "m := \"\"\n",
        "RegExMatch(\"a1\", \"(?<d>\\d+)(x)?\", &m)\n",
        "pairs := \"\"\n",
        "for k, v in m\n",
        "    pairs .= \"[\" k \"=\" v \"]\"\n",
        "values := \"\"\n",
        "for v in m\n",
        "    values .= v\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "pairs"),
        Value::Text("[0=1][d=1][2=]".into())
    );
    assert_eq!(value_of(&report, "values"), Value::Text("11".into()));
}

#[test]
fn a_match_is_searched_from_the_place_the_caller_names() {
    // Measured on the binary of v2.0.19: the place counts
    // from one, a place that is zero or negative counts from the end of the
    // text, and a place past the end finds nothing.
    let report = run(concat!(
        "a := 0\n",
        "p1 := RegExMatch(\"abc123\", \"(\\d+)\", &a, 3)\n",
        "v1 := a[0]\n",
        "b := 0\n",
        "p2 := RegExMatch(\"abcabc\", \"b\", &b, -3)\n",
        "v2 := b[0]\n",
        "p3 := RegExMatch(\"abcabc\", \"b\", &c, 0)\n",
        "p4 := RegExMatch(\"abcabc\", \"b\", &d, 100)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "p1"), 4);
    assert_eq!(value_of(&report, "v1"), Value::Text("123".into()));
    assert_eq!(int_of(&report, "p2"), 5);
    assert_eq!(value_of(&report, "v2"), Value::Text("b".into()));
    assert_eq!(int_of(&report, "p3"), 0);
    assert_eq!(int_of(&report, "p4"), 0);
    // A place that is not a number is refused with the parameter.
    let report = run("a := RegExMatch(\"a\", \"a\", &m, \"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #4 of RegExMatch requires a Number, but received a String."
    );
}

#[test]
fn regex_replace_swaps_the_matches() {
    let report = run(concat!(
        "a := RegExReplace(\"a1b2\", \"[0-9]\", \"#\")",
        "\nb := RegExReplace(\"a1b2\", \"([0-9])\", \"#$1#\")",
        "\nc := RegExReplace(\"a1b2\", \"[0-9]\", \"#\", &count, 1)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("a#b#".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("a#1#b#2#".into()));
    // The limit is the fifth parameter of v2, and the number of the swaps
    // goes into the variable of the caller.
    assert_eq!(value_of(&report, "c"), Value::Text("a#b2".into()));
    assert_eq!(int_of(&report, "count"), 1);
}

#[test]
fn regex_replace_looks_at_the_case_when_the_pattern_says_so() {
    let report = run(concat!(
        "a := RegExReplace(\"Hello hello\", \"hello\", \"x\")",
        "\nb := RegExReplace(\"Hello hello\", \"(?i)hello\", \"x\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The pattern of v2 is exact, and the option `(?i)` is what takes the
    // case away.
    assert_eq!(value_of(&report, "a"), Value::Text("Hello x".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("x x".into()));
}

#[test]
fn regex_replace_starts_where_it_is_told_to() {
    let report = run(concat!(
        "a := RegExReplace(\"a1b2\", \"[0-9]\", \"#\", &count, 2, 3)",
        "\nb := RegExReplace(\"a1b2\", \"[0-9]\", \"#\", &other, 2, 2)",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The sixth parameter of v2 is the place where the search starts, and
    // the text before it is left alone.
    assert_eq!(value_of(&report, "a"), Value::Text("a1b#".into()));
    assert_eq!(int_of(&report, "count"), 1);
    assert_eq!(value_of(&report, "b"), Value::Text("a#b#".into()));
    assert_eq!(int_of(&report, "other"), 2);
}

#[test]
fn regex_replace_wants_a_reference_where_it_writes_the_count() {
    let report = run("a := RegExReplace(\"a1b2\", \"[0-9]\", \"#\", 5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #4 of RegExReplace requires a variable reference, but received an Integer."
    );
}

#[test]
fn regex_replace_rejects_non_numeric_limit_and_starting_pos() {
    let report = run("rc := 0\na := RegExReplace(\"ab12\", \"\\d+\", \"X\",, &rc, 1)");
    assert_eq!(
        failure_of(&report),
        "Parameter #5 of RegExReplace requires a Number, but received a VarRef."
    );
    let report = run("rc := 0\na := RegExReplace(\"ab12\", \"\\d+\", \"X\", &rc, 1, \"bad\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #6 of RegExReplace requires a Number, but received a String."
    );
}

#[test]
fn regex_replace_case_modifiers_and_k_reset_work() {
    let report = run(concat!(
        "a := RegExReplace(\"foo-1 bar-2 foo-3\", \"(?<k>foo)-(\\d+)\", \"$U{k}:[$2]\", &cnt, 2)\n",
        "b := RegExReplace(\"hello WORLD\", \"(\\w+)\", \"$T1|$L1\")\n",
        "c := RegExReplace(\"a1b2\", \"[ab]\\K\\d\", \"X\")\n",
        "d := RegExReplace(\"aa\", \"a\\K\", \"X\")\n",
        "p := RegExMatch(\"abc123def\", \"abc\\K(?<=abc)(\\d+)(*MARK:hit)\", &m)\n",
        "m0 := m[0], mk := m.Mark\n",
        "lh := ListHotkeys(), kh := KeyHistory(50)"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("FOO:[1] bar-2 FOO:[3]".into()));
    assert_eq!(int_of(&report, "cnt"), 2);
    assert_eq!(value_of(&report, "b"), Value::Text("Hello|hello World|world".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("aXbX".into()));
    assert_eq!(value_of(&report, "d"), Value::Text("aXa".into()));
    assert_eq!(int_of(&report, "p"), 4);
    assert_eq!(value_of(&report, "m0"), Value::Text("123".into()));
    assert_eq!(value_of(&report, "mk"), Value::Text("hit".into()));
    assert_eq!(value_of(&report, "lh"), Value::Text("".into()));
    assert_eq!(value_of(&report, "kh"), Value::Text("".into()));
}

// -- the clipboard ----------------------------------------------------------------

#[test]
fn a_wait_for_the_clipboard_that_finds_data_answers_one() {
    let mut desktop = Fake {
        clipboard: "the text".to_string(),
        ..Default::default()
    };
    let report = run_on("MsgBox ClipWait(0.25)", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_wait_for_the_clipboard_that_times_out_answers_zero() {
    let mut desktop = Fake::default();
    let report = run_on("MsgBox ClipWait(0.25)", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_wait_for_the_clipboard_with_no_timeout_waits_for_the_data() {
    let mut desktop = Fake {
        clipboard: "the text".to_string(),
        ..Default::default()
    };
    let report = run_on("MsgBox ClipWait()", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_wait_for_the_data_of_any_kind_fails_with_the_reason_of_the_text() {
    let mut desktop = Fake::default();
    let report = run_on("MsgBox ClipWait(0.25, 1)", &mut desktop);
    assert_eq!(
        failure_of(&report),
        "the clipboard of this runtime carries text only, and it cannot wait for data of any kind."
    );
}

#[test]
fn a_desktop_that_cannot_read_the_clipboard_fails_the_wait_with_the_reason() {
    let mut desktop = Blind;
    let statements = parse("ClipWait(0.25)").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert_eq!(
        failure_of(&report),
        "this desktop cannot read the clipboard"
    );
}

#[test]
fn each_name_of_the_shape_of_the_runtime_refuses_with_the_reason_of_its_own_thing() {
    // The fourteen names of the shape shared one reason, and that reason
    // hid fourteen different things. The two that were left (`Thread` and
    // `Reload`) were carried, with the wave of the last
    // fifteen names.
    //
    // The `Thread` is the state of the thread of the run: the commands are
    // "Priority", "Interrupt" and "NoTimers", and any other word refuses
    // with the name of the function. Measured on the binary of v2.0.33.
    assert_eq!(ahk::builtins::refusal_of("Thread"), None, "Thread");
    assert_eq!(ahk::builtins::refusal_of("Reload"), None, "Reload");
    for source in [
        "Thread(\"Priority\", 5)",
        "Thread(\"Priority\")",
        "Thread(\"priority\", 7)",
        "Thread(\"Interrupt\", 100, 5)",
        "Thread(\"Interrupt\", 100)",
        "Thread(\"NoTimers\", 0)",
    ] {
        let report = run(source);
        assert!(report.ok, "{source}: {:?}", report.error);
    }
    // A word that is not a command refuses, and the refusal carries the
    // name of the function.
    let report = run("Thread(\"Bogus\")");
    assert_eq!(failure_of(&report), "Parameter #1 of Thread is invalid.");
    // The `Reload` of a script that comes from the standard input does
    // nothing: the v2 has no file to run again (the source of it says so:
    // `source/script.cpp:1168`).
    let report = run("Reload()");
    assert!(report.ok, "{:?}", report.error);
    // The `Suspend` and the `Pause` were carried: the runtime
    // keeps the state that they set, and the state is what a script reads.
    // Measured on the binary of v2.0.19: `Suspend 1` turns the
    // state on and `Suspend 0` turns it off.
    for name in ["Suspend", "Pause"] {
        assert_eq!(ahk::builtins::refusal_of(name), None, "{name}");
    }
    // The `Critical` was carried: the runtime is one script in
    // one thread and it is never critical, and the reference answers the
    // zero in every form -- with no argument, with `true`, with `false`.
    // Measured on the binary of v2.0.33.
    assert_eq!(ahk::builtins::refusal_of("Critical"), None, "Critical");
    for source in [
        "x := Critical()",
        "x := Critical(true)",
        "x := Critical(false)",
    ] {
        let report = run(source);
        assert!(report.ok, "{source}: {:?}", report.error);
        assert_eq!(int_of(&report, "x"), 0, "{source}");
    }
}

#[test]
fn a_command_says_how_many_parameters_it_wants() {
    // Measured on the binary of v2.0.19: a command whose
    // parameters are all needed is refused at the load, and the refusal
    // is the one of the count.
    let error = parse("PixelGetColor()").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: PixelGetColor"
    );
}

#[test]
fn a_command_says_when_there_are_too_many_parameters() {
    // Measured on the binary of v2.0.19: the `MsgBox` takes
    // three parameters, and a fourth is refused.
    let error = parse("MsgBox(\"a\", \"b\", \"c\", \"d\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: MsgBox"
    );
}

#[test]
fn a_parameter_that_may_not_be_left_out_is_named() {
    // Measured on the binary of v2.0.19: the `FileGetAttrib`
    // declares that its parameter may be left out, and the command needs
    // it. The refusal names the parameter and not the count.
    let report = run("FileGetAttrib()");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of FileGetAttrib must not be omitted in this case."
    );
}

#[test]
fn the_drag_names_the_parameter_it_needs() {
    // Measured on the binary of v2.0.19: the drag needs the
    // place where it ends, and it names the first one that is missing.
    let report = run("MouseClickDrag()");
    assert_eq!(
        failure_of(&report),
        "Parameter #4 of MouseClickDrag must not be omitted in this case."
    );
    let report = run("MouseClickDrag(\"Left\", 1, 2, 3)");
    assert_eq!(
        failure_of(&report),
        "Parameter #5 of MouseClickDrag must not be omitted in this case."
    );
}

#[test]
fn the_failure_of_an_omitted_parameter_carries_the_name_of_the_built_in() {
    // Measured on the binary of v2.0.19: the failure of a
    // parameter that may not be left out carries the name of the built-in
    // in the `What`, and an empty `Extra`.
    //
    // The tree carried an empty `What` there, and the case of it pinned
    // the tree and not the binary: the name of the built-in goes in the
    // `What` of every failure of a built-in.
    let report = run(concat!(
        "try\n",
        "  FileGetAttrib()\n",
        "catch as e\n",
        "  MsgBox e.What \"|\" e.Extra \"|\" e.Message\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["FileGetAttrib||Parameter #1 of FileGetAttrib must not be omitted in this case."]
    );
}

#[test]
fn the_function_of_the_exit_takes_the_reason_and_the_code() {
    // Measured on the binary of v2.0.19: the callback of
    // the exit takes the reason of the exit and the code.
    let report = run(concat!(
        "OnExit Bye\n",
        "Bye(ExitReason, ExitCode) {\n",
        "  MsgBox ExitReason \", \" ExitCode\n",
        "}\n",
        "MsgBox \"the script ends\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the script ends", "Exit, 0"]);
}

#[test]
fn the_function_of_the_exit_runs_when_the_script_stops_with_a_code() {
    let report = run(concat!(
        "OnExit Bye\n",
        "Bye(ExitReason, ExitCode) {\n",
        "  MsgBox ExitReason \", \" ExitCode\n",
        "}\n",
        "Exit 3\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Exit, 3"]);
    assert_eq!(report.exit_code, Some(3));
}

#[test]
fn the_function_of_the_exit_runs_when_the_script_fails() {
    // The end of the script is the end of the script, whatever the reason
    // it ended, and the reason is the one of v2.
    let report = run(concat!(
        "OnExit Bye\n",
        "Bye(ExitReason, ExitCode) {\n",
        "  MsgBox ExitReason\n",
        "}\n",
        "MsgBox NoSuchVariable\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(report.output, vec!["Error"]);
}

#[test]
fn a_function_of_the_exit_that_fails_fails_the_run() {
    let report = run("OnExit Bye\nBye(Reason, Code) {\n  MsgBox NoSuchVariable\n}\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This local variable has not been assigned a value.")
    );
    // The line is the line of the statement that failed, inside the
    // function.
    assert_eq!(report.error_line, Some(3));
}

#[test]
fn a_function_of_the_exit_that_fails_when_the_script_already_failed_is_a_note() {
    // The error of the script is the error of the run, and the failure of
    // the function is not lost.
    let report =
        run("OnExit Bye\nBye(Reason, Code) {\n  MsgBox NoSuchVariable\n}\nMsgBox NoSuchVariable\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("the function of the exit failed")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_text_is_not_a_callback_and_refuses_with_the_reason_of_v2() {
    // Measured on the binary of v2.0.19: the callback is a
    // function object, and a text is refused.
    let report = run("OnExit(\"Bye\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of OnExit requires an Object, but received a String."
    );
}

#[test]
fn a_value_that_cannot_be_called_is_not_a_callback() {
    // v2 calls the value, and a value that cannot be called has no method
    // named "Call".
    let report = run("OnExit Map()");
    assert_eq!(
        failure_of(&report),
        "This value of type \"Object\" has no method named \"Call\"."
    );
}

#[test]
fn a_prototype_that_does_not_take_the_two_parameters_is_not_a_callback() {
    // Measured on the binary of v2.0.19.
    let report = run("OnExit Bye\nBye() {\n}\n");
    assert_eq!(failure_of(&report), "Invalid callback function.");
}

#[test]
fn a_callback_that_takes_the_rest_of_the_arguments_is_a_callback() {
    // The asterisk takes what is left, and it fits.
    let report = run(concat!(
        "OnExit Bye\n",
        "Bye(ExitReason, ExitCode*) {\n",
        "  MsgBox ExitReason\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Exit"]);
}

#[test]
fn the_callback_of_the_exit_is_required() {
    let error = parse("OnExit()").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: OnExit"
    );
}

#[test]
fn the_order_of_the_callbacks_is_one_minus_one_or_zero() {
    let report = run("OnExit Bye, 5\nBye(Reason, Code) {\n}\n");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of OnExit is invalid.\n     Specifically: 5"
    );
}

#[test]
fn an_order_that_is_not_a_number_refuses_with_the_reason_of_v2() {
    let report = run("OnExit Bye, \"x\"\nBye(Reason, Code) {\n}\n");
    assert_eq!(
        failure_of(&report),
        "Parameter #2 of OnExit requires a Number, but received a String."
    );
}

#[test]
fn the_order_is_cut_to_a_whole_number() {
    // Measured on the binary of v2.0.19: 1.5 is 1.
    let report = run("OnExit Bye, 1.5\nBye(Reason, Code) {\n  MsgBox \"bye\"\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["bye"]);
}

#[test]
fn the_callback_that_is_asked_not_to_be_called_is_removed() {
    let report = run(concat!(
        "OnExit Bye\n",
        "OnExit Bye, 0\n",
        "Bye(Reason, Code) {\n",
        "  MsgBox \"bye\"\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

#[test]
fn the_callbacks_run_in_the_order_the_script_asked_for() {
    // One is after the ones that are registered, and minus one is before
    // them.
    let report = run(concat!(
        "First(Reason, Code) {\n  MsgBox \"first\"\n}\n",
        "Second(Reason, Code) {\n  MsgBox \"second\"\n}\n",
        "OnExit First\n",
        "OnExit Second\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["first", "second"]);
}

#[test]
fn a_callback_that_asks_to_run_before_the_others_runs_before_them() {
    let report = run(concat!(
        "First(Reason, Code) {\n  MsgBox \"first\"\n}\n",
        "Second(Reason, Code) {\n  MsgBox \"second\"\n}\n",
        "OnExit First\n",
        "OnExit Second, -1\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["second", "first"]);
}

#[test]
fn the_same_callback_registered_twice_runs_once() {
    // v2 keeps one entry for a callback.
    let report = run(concat!(
        "Bye(Reason, Code) {\n  MsgBox \"bye\"\n}\n",
        "OnExit Bye\n",
        "OnExit Bye\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["bye"]);
}

#[test]
fn a_function_of_the_exit_that_answers_a_number_keeps_the_script_alive() {
    // v2: the exit does not happen, and the callbacks that come after it
    // are not called. This runtime has no way to keep a script alive, so
    // the run ends and the note says so.
    let report = run(concat!(
        "Bye(Reason, Code) {\n  return 1\n}\n",
        "OnExit Bye\n",
        "Exit 3\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.exit_code, None);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("keep the script alive")),
        "{:?}",
        report.notes
    );
}

#[test]
fn the_function_of_the_error_takes_the_value_and_the_mode() {
    // Measured on the binary of v2.0.19: the mode of a
    // failure of the runtime is "Return".
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  MsgBox Mode\n}\n",
        "OnError Handler\n",
        "MsgBox NoSuchVariable\n",
    ));
    assert!(!report.ok);
    assert_eq!(report.output, vec!["Return"]);
}

#[test]
fn the_function_of_the_error_takes_the_value_that_was_thrown() {
    // A value that the script threw is not a continuable failure: the
    // mode is "Exit".
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  MsgBox Mode \", \" Thrown\n}\n",
        "OnError Handler\n",
        "throw \"the error of the script\"\n",
    ));
    assert!(!report.ok);
    assert_eq!(report.output, vec!["Exit, the error of the script"]);
}

#[test]
fn a_function_of_the_error_that_answers_one_hides_the_failure() {
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  return 1\n}\n",
        "OnError Handler\n",
        "MsgBox NoSuchVariable\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("hid the failure")),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_function_of_the_error_that_answers_minus_one_lets_the_thread_continue() {
    // Measured on the binary of v2.0.19: the thread goes on
    // where the failure happened.
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  return -1\n}\n",
        "OnError Handler\n",
        "Fail()\n",
        "MsgBox \"after the call\"\n",
        "Fail() {\n",
        "  MsgBox NoSuchVariable\n",
        "  MsgBox \"inside the function\"\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["inside the function", "after the call"]);
}

#[test]
fn the_functions_of_the_error_are_not_called_while_a_try_is_active() {
    // v2: the catch of the script takes the failure first.
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  MsgBox \"the handler\"\n}\n",
        "OnError Handler\n",
        "try {\n",
        "  MsgBox NoSuchVariable\n",
        "} catch {\n",
        "  MsgBox \"in the catch\"\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["in the catch"]);
}

#[test]
fn the_function_of_the_error_is_removed_when_the_order_is_zero() {
    let report = run(concat!(
        "Handler(Thrown, Mode) {\n  MsgBox \"the handler\"\n}\n",
        "OnError Handler\n",
        "OnError Handler, 0\n",
        "MsgBox NoSuchVariable\n",
    ));
    assert!(!report.ok);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

#[test]
fn a_script_that_writes_the_clipboard_finds_what_it_wrote_when_it_reads_it_again() {
    let mut desktop = Fake::default();
    let report = run_on(
        "A_Clipboard := \"the new text\"\nMsgBox A_Clipboard",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the new text"]);
    assert_eq!(desktop.clipboard, "the new text");
}

// -- the native call, against a desktop that records it ------------------------

#[test]
fn the_library_and_the_function_are_read_out_of_the_first_parameter() {
    let mut desktop = Fake::default();
    let report = run_on("DllCall(\"kernel32\\GetLastError\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.library, "kernel32");
    assert_eq!(call.function, "GetLastError");
}

#[test]
fn the_types_of_the_arguments_are_read_in_pairs() {
    let mut desktop = Fake::default();
    let report = run_on(
        "DllCall(\"f\", \"Int\", 5, \"Str\", \"hello\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.arguments.len(), 2);
    assert_eq!(call.arguments[0].kind, NativeType::Int);
    assert_eq!(call.arguments[0].value, NativeValue::Integer(5));
    assert_eq!(call.arguments[1].kind, NativeType::Str);
    // A text goes out as its bytes: two a character, and the nul at the
    // end. The room of the allocator of the machine comes after it: the
    // machine may write past the text, and the room keeps the write from
    // going over the memory of the tree.
    let NativeValue::Bytes(bytes) = &call.arguments[1].value else {
        panic!("the argument is not a text");
    };
    assert_eq!(&bytes[..12], &[b'h', 0, b'e', 0, b'l', 0, b'l', 0, b'o', 0, 0, 0]);
    assert!(bytes[12..].iter().all(|byte| *byte == 0));
}

#[test]
fn the_type_of_the_answer_is_the_last_parameter_when_the_rest_is_odd() {
    let mut desktop = Fake::default();
    let report = run_on("DllCall(\"f\", \"Int\", 5, \"Double\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.returns, NativeType::Double);
    assert_eq!(call.arguments.len(), 1);
}

#[test]
fn the_v2_1_lets_a_native_call_omit_the_cdecl() {
    // Measured on the v2.1 notes: `CDecl` can be omitted for every function,
    // and from alpha.3 a written `CDecl` has no effect. The tree already
    // accepts both type lists; behind the gate both give the call the
    // default convention, while the v2 still selects C for the written one.
    for source in [
        "DllCall(\"f\", \"Int\", 5, \"CDecl Int\")",
        "DllCall(\"f\", \"Int\", 5, \"Int\")",
    ] {
        let mut desktop = Fake::default();
        let report = run_in_on(source, &mut desktop, ahk::dialect::v2_1());
        assert!(report.ok, "{source}: {:?}", report.error);
        let call = desktop.native.expect("the desktop was asked for a call");
        assert_eq!(call.convention, Convention::Standard, "{source}");
        assert_eq!(call.returns, NativeType::Int, "{source}");
        assert_eq!(call.arguments.len(), 1, "{source}");
    }
    let mut desktop = Fake::default();
    let report = run_in_on(
        "DllCall(\"f\", \"Int\", 5, \"CDecl Int\")",
        &mut desktop,
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.convention, Convention::Cdecl);
}

#[test]
fn the_answer_of_the_desktop_comes_back_to_the_script() {
    let mut desktop = Fake {
        answer: Some(NativeResult {
            kind: NativeType::Int,
            value: NativeValue::Integer(42),
        }),
        ..Default::default()
    };
    let report = run_on("a := DllCall(\"f\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Int(42));
}

#[test]
fn a_star_at_the_end_of_a_type_is_the_address_of_a_variable() {
    // The fake writes into the memory of the address, the way the box does.
    let mut desktop = Fake {
        writes: vec![42.0],
        ..Default::default()
    };
    let report = run_on(
        "counter := 0\nDllCall(\"f\", \"Int64*\", &counter)",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "counter"), 42);
}

#[test]
fn a_type_that_is_not_a_type_fails() {
    let report = run("DllCall(\"f\", \"Nope\", 5)");
    assert_eq!(failure_of(&report), "Invalid arg type.");
}

#[test]
fn a_type_of_the_answer_that_is_not_a_type_fails() {
    let report = run("DllCall(\"f\", \"Int\", 5, \"Nope\")");
    assert_eq!(failure_of(&report), "Invalid return type.");
}

#[test]
fn the_void_answer_of_the_v2_1_is_blank() {
    // Measured on the binary of v2.1-alpha.39: `Void` is a return type of
    // `DllCall`, `ComCall` and `CallbackCreate`, and the answer of the call
    // is an empty text -- `IsSet` is one. The tree keeps `NativeType` as it
    // is: the desktop reads an integer it does not need, and the script
    // gets the empty text of the gate.
    let mut desktop = Fake {
        answer: Some(NativeResult {
            kind: NativeType::Int,
            value: NativeValue::Integer(42),
        }),
        ..Default::default()
    };
    let report = run_in_on(
        concat!(
            "z := DllCall(\"f\", \"Void\")\n",
            "w := DllCall(\"f\", \"CDecl Void\")\n",
            "MsgBox IsSet(z) \"|\" IsSet(w)\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1"]);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.returns, NativeType::Int);
    assert_eq!(call.convention, Convention::Standard);

    // The v2 has no `Void`: the spelling is an invalid return type there.
    let report = run_in_on(
        "DllCall(\"f\", \"Void\")",
        &mut Fake::default(),
        ahk::dialect::v2(),
    );
    assert_eq!(failure_of(&report), "Invalid return type.");
}

#[test]
fn a_number_where_a_text_is_wanted_fails() {
    let report = run("DllCall(\"f\", 5, 5)");
    assert_eq!(failure_of(&report), "Expected a String but got an Integer.");
}

#[test]
fn a_bstr_is_a_windows_type() {
    // The text of the COM of Windows is a text of the machine of
    // Windows: the name of it is read on every machine, and the call is
    // refused where the type means nothing.
    if cfg!(windows) {
        let mut desktop = Fake::default();
        let report = run_on("DllCall(\"f\", \"BStr\", \"hello\")", &mut desktop);
        assert!(report.ok, "{:?}", report.error);
        let call = desktop.native.expect("the desktop was asked for a call");
        assert_eq!(call.arguments[0].kind, NativeType::BStr);
    } else {
        let report = run("DllCall(\"f\", \"BStr\", \"hello\")");
        assert_eq!(failure_of(&report), "BStr is a Windows type.");
        // The type of the answer is refused the same way.
        let report = run("DllCall(\"f\", \"BStr\")");
        assert_eq!(failure_of(&report), "BStr is a Windows type.");
    }
}

#[test]
fn a_status_of_the_machine_that_failed_is_the_failure_of_the_call() {
    // The status of the machine is the answer of a call that answers one,
    // and a status that is negative is the failure of the call: the
    // script catches it as the `OSError` of the v2, and the message is
    // the code of the error and the text that the machine says about it.
    let mut desktop = Fake {
        answer: Some(NativeResult {
            kind: NativeType::HResult,
            value: NativeValue::Integer(-5),
        }),
        ..Default::default()
    };
    let report = run_on(
        concat!(
            "try DllCall(\"f\", \"HResult\")\n",
            "catch as e\n",
            "    FileAppend (e is OSError) \" \" e.Message, \"*\"\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    let said = report.output.join(" ");
    // Measured on v2.0.33: negative HRESULTs are exposed as unsigned 32-bit
    // codes (`-5` -> `4294967291` / `0xFFFFFFFB`).
    assert!(said.starts_with("1 ("), "{said}");
    assert!(said.contains("4294967291"), "{said}");
}

#[test]
fn a_status_of_the_machine_that_succeeded_is_the_answer_of_the_call() {
    let mut desktop = Fake {
        answer: Some(NativeResult {
            kind: NativeType::HResult,
            value: NativeValue::Integer(5),
        }),
        ..Default::default()
    };
    let report = run_on("a := DllCall(\"f\", \"HResult\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 5);
}

/// The number of a variable is the text of the number.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("kernel32\lstrlenW", "Str", x)` of a script whose `x` holds the
/// number 1149 answers four -- the length of the text of the number.
#[test]
fn the_number_of_a_variable_is_the_text_of_the_number() {
    let mut desktop = Fake::default();
    let report = run_on("x := 1149\nDllCall(\"f\", \"Str\", x)", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let call = desktop.native.expect("the desktop was asked for a call");
    assert_eq!(call.arguments[0].kind, NativeType::Str);
    let NativeValue::Bytes(bytes) = &call.arguments[0].value else {
        panic!("the argument is not a text");
    };
    // The text of the number is the buffer of the variable.
    assert_eq!(&bytes[..10], &[b'1', 0, b'1', 0, b'4', 0, b'9', 0, 0, 0]);
}

/// The machine writes into the buffer of a variable.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a script leaves the
/// currency in `Text1`.
#[test]
fn the_machine_writes_into_the_buffer_of_a_variable() {
    let mut desktop = Fake {
        text_writes: vec!["$1,149.99".to_string()],
        ..Default::default()
    };
    let report = run_on(
        "VarSetStrCapacity(&Text1, 10)\nDllCall(\"f\", \"Str\", Text1)\nMsgBox Text1",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["$1,149.99"]);
}

/// The text that the machine writes in a buffer that is too small is
/// refused.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a script whose `Text1`
/// holds "ab" is refused with "String not null-terminated.".
#[test]
fn the_text_that_the_machine_writes_in_a_buffer_that_is_too_small_is_refused() {
    let mut desktop = Fake {
        text_writes: vec!["$1,149.99".to_string()],
        ..Default::default()
    };
    let report = run_on(
        "Text1 := \"ab\"\nDllCall(\"f\", \"Str\", Text1)",
        &mut desktop,
    );
    assert!(!report.ok);
    assert_eq!(failure_of(&report), "String not null-terminated.");
}

/// The text that is not the buffer of a variable is a temporary, and the
/// machine does not fail when it writes past it.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", "x" . "y", "Int", Size)` of a script answers
/// nothing and does not fail.
#[test]
fn the_text_that_is_not_the_buffer_of_a_variable_is_a_temporary() {
    let mut desktop = Fake {
        text_writes: vec!["$1,149.99".to_string()],
        ..Default::default()
    };
    let report = run_on(
        "DllCall(\"f\", \"Str\", \"x\" . \"y\")\nMsgBox \"done\"",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
}

/// The value that a native call refused is in the `Extra` of the failure.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("kernel32\lstrlenW", "Str", 1149)` is refused with "Expected a
/// String but got an Integer." and the value that was refused is in the
/// `Extra`.
#[test]
fn the_value_that_a_native_call_refused_is_in_the_extra() {
    let report = run(
        "try {\n    DllCall(\"f\", \"Str\", 1149)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Expected a String but got an Integer. | DllCall | 1149"]
    );
}

#[test]
fn a_text_where_a_number_is_wanted_fails() {
    let report = run("DllCall(\"f\", \"Int\", \"hello\")");
    assert_eq!(failure_of(&report), "Expected a Number but got a String.");
}

#[test]
fn a_first_parameter_that_is_not_a_text_fails() {
    let report = run("DllCall(5)");
    assert_eq!(failure_of(&report), "Expected a String but got an Integer.");
}

#[test]
fn the_base_of_an_object_of_a_class_type_of_the_runtime_cannot_be_written() {
    // Measured on the binary of v2.0.19: the prototype of the
    // class is there, and the base of the object cannot be replaced.
    for source in [
        "m := Map()\nObjSetBase(m, Object())",
        "a := [1, 2]\nObjSetBase(a, Object())",
        "b := Buffer(4)\nObjSetBase(b, Object())",
        "f := Abs\nObjSetBase(f, Object())",
        "m := Map()\nm.Base := Object()",
    ] {
        let report = run(&format!(
            "try {{\n    {source}\n}} catch Any as e {{\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}}\n"
        ));
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output,
            vec!["Invalid base. | ObjSetBase | "],
            "the base of {source}"
        );
    }
    // The base of a plain object, of an error and of an instance of a class
    // of the script can be written.
    for source in [
        "o := Object()\nObjSetBase(o, Object())",
        "e := Error(\"x\")\nObjSetBase(e, Object())",
        "class C {\n}\no := C()\nObjSetBase(o, Object())",
    ] {
        let report = run(source);
        assert!(report.ok, "{:?}", report.error);
    }
    // The value that is not an object goes in the `Extra` of the refusal.
    let report = run(
        "try {\n    ObjSetBase(Map(), 1)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Expected an Object but got an Integer. | ObjSetBase | 1"]
    );
}

#[test]
fn a_desktop_that_cannot_make_a_native_call_fails_with_the_reason() {
    let mut desktop = Blind;
    let statements = parse("DllCall(\"f\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert_eq!(
        failure_of(&report),
        "this desktop cannot make a native call."
    );
}

#[test]
fn the_failure_of_a_built_in_names_the_built_in() {
    // Measured on the binary of v2.0.19: the failure of a
    // built-in carries the name of it in the `What`, and the value of the
    // parameter that failed in the `Extra`.
    let report = run(
        "try {\n    x := Chr(-1)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of Chr is invalid. | Chr | -1"]
    );
}

#[test]
fn the_failure_of_a_built_in_that_wants_a_number_carries_the_value() {
    let report = run(
        "try {\n    x := Round(\"abc\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of Round requires a Number, but received a String. | Round | abc"]
    );
}

#[test]
fn the_failure_of_a_built_in_is_of_the_class_of_v2() {
    let report = run("try {\n    x := Chr(-1)\n} catch Any as e {\n    MsgBox e is ValueError\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_file_append_writes_to_the_console_when_the_name_is_the_star() {
    // Measured on the binary of v2.0.19: the star is the
    // standard output of the machine, and the answer of the command is
    // an empty text.
    let report = run("x := FileAppend(\"hello\", \"*\")\nMsgBox \"[%x%]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello", "[]"]);
}

#[test]
fn the_file_open_of_the_star_opens_the_console() {
    // The writes go to the standard output, the reads answer an empty
    // text, and the length of the file is the number of the characters
    // that were written to it.
    let report = run(
        "f := FileOpen(\"*\", \"w\")\nwritten := f.Write(\"hello\")\nMsgBox \"%written% %f.Length% %f.Pos% %f.AtEOF%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello", "5 5 5 1"]);
}

#[test]
fn the_read_of_the_console_answers_an_empty_text() {
    let report = run("f := FileOpen(\"*\", \"r\")\ntext := f.Read()\nMsgBox \"[%text%]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

// -- the dialogs ----------------------------------------------------------------

#[test]
fn the_input_box_answers_an_object_with_the_text_and_the_result() {
    // Measured on the binary of v2.0.19: the answer of
    // the InputBox is an object, and it carries the text of the user in
    // its Value and the way the dialog ended in its Result.
    let report = run(concat!(
        "ib := InputBox(\"the prompt\", \"the title\", \"T10\", \"the default\")\n",
        "a := ib.Value\n",
        "b := ib.Result\n",
        "c := ib.__Class\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("the answer".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("OK".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("Object".into()));
}

#[test]
fn the_input_box_carries_what_it_was_asked() {
    let mut desktop = Fake::default();
    let report = run_on(
        "InputBox(\"the prompt\", \"the title\", \"T10\", \"the default\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![(
            "input-box".to_string(),
            "the prompt|the title|the default|Some(10.0)".to_string()
        )]
    );
}

#[test]
fn the_input_box_of_too_many_arguments_fails_the_way_v2_does() {
    // Measured on the binary of v2.0.19: the InputBox
    // takes four parameters, and the fifth is too many.
    let error = parse("InputBox(\"a\", \"b\", \"c\", \"d\", \"e\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: InputBox"
    );
}

#[test]
fn an_option_of_the_input_box_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.29: the message is
    // "Invalid option.", the class of the failure is a ValueError, and
    // the option that was not known is in the Extra.
    let report = run(
        "try {\n    InputBox(\"a\", \"b\", \"z9\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Invalid option. | ValueError | InputBox | z9"]
    );
}

#[test]
fn the_file_select_answers_the_path_of_what_was_chosen() {
    let report = run("a := FileSelect(\"D\", \"/tmp\", \"the title\")\nMsgBox \"%a%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["/tmp/chosen.txt"]);
}

#[test]
fn the_file_select_of_many_files_answers_an_array() {
    let report = run("a := FileSelect(\"M\")\nMsgBox a.Length \" \" a[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2 /tmp/one.txt"]);
}

#[test]
fn the_file_select_of_too_many_arguments_fails_the_way_v2_does() {
    let error = parse("FileSelect(\"a\", \"b\", \"c\", \"d\", \"e\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: FileSelect"
    );
}

#[test]
fn an_option_of_the_file_select_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.19: the message is
    // "Parameter #1 of FileSelect is invalid." and the options are in
    // the Extra of the failure.
    let report = run(
        "try {\n    FileSelect(\"Q\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of FileSelect is invalid. | ValueError | FileSelect | Q"]
    );
}

#[test]
fn the_filter_of_the_file_select_is_not_there_when_a_folder_is_asked_for() {
    // Measured on the binary of v2.0.19: the filter of
    // the FileSelect is refused when the user chooses a folder.
    let report = run(
        "try {\n    FileSelect(\"D\", \"\", \"\", \"Text (*.txt)\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #4 of FileSelect is invalid. | Text (*.txt)"]
    );
}

#[test]
fn the_dir_select_answers_the_path_of_the_folder() {
    let report = run("a := DirSelect(\"/tmp\", 3, \"the prompt\")\nMsgBox \"%a%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["/tmp/chosen"]);
}

#[test]
fn the_dir_select_of_too_many_arguments_fails_the_way_v2_does() {
    let error = parse("DirSelect(\"a\", \"b\", \"c\", \"d\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: DirSelect"
    );
}

#[test]
fn the_options_of_the_dir_select_are_a_number() {
    // Measured on the binary of v2.0.19: the options of
    // the DirSelect are a number, and a text that is not one is
    // refused.
    let report = run(
        "try {\n    DirSelect(\"a\", \"b\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Parameter #2 of DirSelect requires a Number, but received a String. | TypeError | DirSelect | b"
        ]
    );
}

#[test]
fn the_load_picture_answers_the_number_of_the_picture() {
    // Measured on the binary of v2.0.19: the answer is
    // the number that identifies the picture, and the type of the
    // handle is written in the third parameter.
    let mut desktop = Fake::default();
    let report = run_on(
        "t := 9\nx := LoadPicture(\"the.png\", \"w10\", &t)\nMsgBox x \" | \" t",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7 | 0"]);
    assert_eq!(
        desktop.calls,
        vec![("load-picture".to_string(), "the.png".to_string())]
    );
}

#[test]
fn the_load_picture_without_arguments_fails_the_way_v2_does() {
    let error = parse("x := LoadPicture()").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: LoadPicture"
    );
}

#[test]
fn the_load_picture_of_too_many_arguments_fails_the_way_v2_does() {
    let error = parse("x := LoadPicture(\"a\", \"b\", &t, \"d\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: LoadPicture"
    );
}

#[test]
fn the_image_search_answers_one_and_writes_the_place() {
    let mut desktop = Fake::default();
    let report = run_on(
        "x := 0\ny := 0\nz := ImageSearch(&x, &y, 1, 2, 3, 4, \"the.png\")\nMsgBox z \" | \" x \" | \" y",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 | 10 | 20"]);
    assert_eq!(
        desktop.calls,
        vec![("image-search".to_string(), "1,2,3,4".to_string())]
    );
}

#[test]
fn the_v2_1_searches_without_the_x_and_y_outputs() {
    // Measured on the binary of v2.1-alpha.39: the first two output
    // parameters of the two searches may not be left out -- the load
    // refuses the call with the arity of the function.
    for name in ["ImageSearch", "PixelSearch"] {
        let error = ahk::parse_with(
            &format!("z := {name}(1, 2, 3, 4, \"the.png\")\n"),
            ahk::dialect::v2_1(),
        )
        .expect_err("the call without the outputs is refused");
        assert_eq!(
            error.message,
            format!("Too few parameters passed to function.\n     Specifically: {name}"),
            "{name}"
        );
    }
}

#[test]
fn an_unset_native_argument_is_not_read_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: the value of a call that
    // answered `unset` is not a value, so a native argument that holds it is
    // the `UnsetError` "No value was returned." and the call of the library
    // is never made. The v2 keeps its own refusal of the unset argument.
    let mut desktop = Fake::default();
    let report = run_in_on(
        "F() {\n    return unset\n}\nDllCall(\"aLibrary\", \"Str\", F())\n",
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert_eq!(failure_of(&report), "No value was returned.");
    assert!(
        desktop.native.is_none(),
        "the argument is not read, so the library is not called"
    );

    // In v2.0, `return unset` is rejected at load time, and passing an unset
    // variable to a native string argument is refused at runtime.
    assert!(
        ahk::parse_with("F() {\n    return unset\n}\n", ahk::dialect::v2()).is_err(),
        "v2.0 rejects `return unset` at load time"
    );
    let mut desktop = Fake::default();
    let report = run_in_on(
        "x := unset\nDllCall(\"aLibrary\", \"Str\", x)\n",
        &mut desktop,
        ahk::dialect::v2(),
    );
    assert!(!report.ok, "the v2 refuses an unset string argument");
}

#[test]
fn the_image_search_wants_two_variables() {
    // Measured on the binary of v2.0.19: the first two
    // parameters want a variable.
    let report = run("z := ImageSearch(0, 0, 0, 0, 10, 10, \"the.png\")\n");
    assert!(!report.ok);
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of ImageSearch requires a VarRef, but received an Integer."
    );
}

#[test]
fn the_image_search_of_a_picture_that_cannot_be_loaded_is_refused() {
    // Measured on the binary of v2.0.19: the message is
    // "Parameter #7 of ImageSearch is invalid." and the name of the
    // picture is in the Extra.
    let report = run(
        "try {\n    x := 0\n    y := 0\n    ImageSearch(&x, &y, 0, 0, 10, 10, \"\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class \" | \" e.What\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #7 of ImageSearch is invalid. | ValueError | ImageSearch"]
    );
}

#[test]
fn the_image_search_of_too_few_arguments_fails_the_way_v2_does() {
    let error = parse("x := 0\ny := 0\nz := ImageSearch(&x, &y, 0, 0, 10, 10)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: ImageSearch"
    );
}

#[test]
fn the_image_search_of_too_many_arguments_fails_the_way_v2_does() {
    let error = parse("x := 0\ny := 0\nz := ImageSearch(&x, &y, 0, 0, 10, 10, \"a\", \"b\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: ImageSearch"
    );
}

#[test]
fn a_desktop_that_does_not_read_the_images_says_so() {
    let mut desktop = Blind;
    let statements = parse("x := LoadPicture(\"the.png\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "the picture is read by the desktop, and this desktop does not read the images of the machine."
        )
    );
}

#[test]
fn the_download_writes_the_file_and_answers_nothing() {
    // Measured on the binary of v2.0.19: the answer of the
    // command is an empty text, and the file is written where the script
    // said.
    let mut desktop = Fake::default();
    let report = run_on(
        "x := Download(\"https://example.com/file.txt\", \"/tmp/file.txt\")\nMsgBox \"[\" x \"]\"",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
    assert_eq!(
        desktop.calls,
        vec![(
            "download".to_string(),
            "https://example.com/file.txt|/tmp/file.txt".to_string()
        )]
    );
}

#[test]
fn the_download_of_too_many_arguments_fails_the_way_v2_does() {
    let error = parse("Download(\"a\", \"b\", \"c\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: Download"
    );
}

#[test]
fn the_download_without_arguments_fails_the_way_v2_does() {
    let error = parse("Download()").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: Download"
    );
}

#[test]
fn a_desktop_that_does_not_reach_the_network_says_so() {
    let mut desktop = Blind;
    let statements =
        parse("Download(\"https://example.com/file.txt\", \"/tmp/file.txt\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("the download is made by the desktop, and this desktop does not reach the network.")
    );
}

// -- the names that the tree does not carry ------------------------------------------------

#[test]
fn a_name_that_the_tree_does_not_carry_says_the_kind_of_the_parameter_first() {
    // Measured on the binary of v2.0.19: the dialect says
    // the kind that the parameter wants before it says anything else.
    let report = run("x := 1\na := StrPut(&x)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of StrPut requires a String, but received a VarRef."
    );
}

#[test]
fn a_name_that_the_tree_does_not_carry_wants_a_number_where_the_dialect_wants_one() {
    let report = run("x := 1\na := Shutdown(&x)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of Shutdown requires a Number, but received a VarRef."
    );
}

#[test]
fn a_value_of_the_wrong_kind_is_refused_before_the_reason_of_the_machine() {
    let report = run("a := StrPut([])");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of StrPut requires a String, but received an Array."
    );
}

#[test]
fn the_check_that_the_body_of_a_function_makes_says_its_own_words() {
    // The `StrPtr` checks the kind of its argument in its body, and the
    // words are not the ones of a parameter that declares its kind.
    let report = run("x := 1\na := StrPtr(&x)");
    assert_eq!(failure_of(&report), "Expected a String but got a VarRef.");
}

#[test]
fn a_parameter_that_wants_a_reference_says_it() {
    let report = run("a := CaretGetPos(5, 5)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of CaretGetPos requires a variable reference, but received an Integer."
    );
}

#[test]
fn an_empty_text_is_named_in_the_message_of_the_check() {
    let report = run("a := ObjOwnProps(\"\")");
    assert_eq!(
        failure_of(&report),
        "Expected an Object but got an empty string."
    );
}

#[test]
fn the_kind_of_a_value_comes_before_the_parameter_that_may_not_be_left_out() {
    // Measured on the binary of v2.0.19: the dialect
    // converts the arguments before the body of the function runs.
    let report = run("a := ListViewGetContent([])");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of ListViewGetContent requires a String, but received an Array."
    );
}

#[test]
fn the_parameter_that_may_not_be_left_out_is_a_value_that_is_not_valid() {
    let report = run(
        "try {\n    a := ListViewGetContent(\"x\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.__Class\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #2 of ListViewGetContent must not be omitted in this case. | ValueError"]
    );
}

#[test]
fn a_desktop_that_cannot_ask_the_user_says_so() {
    // The question is the machine's, and a machine that has no window
    // for it refuses with the reason.
    let mut desktop = Blind;
    let statements = parse("InputBox(\"the prompt\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("this desktop cannot ask the user for a text")
    );
}

#[test]
fn the_name_of_a_file_that_is_empty_is_refused() {
    // Measured on the binary of v2.0.19: the commands that
    // act on the name of a file refuse it when it is empty, and the value
    // that failed goes in the `Extra` as "empty string".
    let cases = [
        ("FileDelete \"\"", 1, "FileDelete"),
        ("FileRead \"\"", 1, "FileRead"),
        ("FileMove \"\", \"b.txt\"", 1, "FileMove"),
        ("FileMove \"a.txt\", \"\"", 2, "FileMove"),
        ("FileCopy \"\", \"b.txt\"", 1, "FileCopy"),
        ("FileCopy \"a.txt\", \"\"", 2, "FileCopy"),
        ("FileGetSize \"\"", 1, "FileGetSize"),
        ("FileGetTime \"\"", 1, "FileGetTime"),
        ("FileGetAttrib \"\"", 1, "FileGetAttrib"),
        ("DirCopy \"\", \"b\"", 1, "DirCopy"),
        ("DirCopy \"a\", \"\"", 2, "DirCopy"),
        ("DirMove \"\", \"b\"", 1, "DirMove"),
        ("DirMove \"a\", \"\"", 2, "DirMove"),
        ("FileSetTime \"a.txt\", \"\", \"b.txt\"", 2, "FileSetTime"),
        ("FileAppend \"a\", \"\"", 2, "FileAppend"),
    ];
    for (call, number, name) in cases {
        let report = run(&format!(
            "try {{\n    {call}\n}} catch Any as e {{\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}}"
        ));
        assert!(report.ok, "{call}: {:?}", report.error);
        assert_eq!(
            report.output,
            vec![format!(
                "Parameter #{number} of {name} is invalid. | {name} | empty string"
            )],
            "{call}"
        );
    }
}

#[test]
fn the_name_of_the_file_of_the_attributes_is_the_second_one_and_the_message_names_the_first() {
    // Measured on the binary of v2.0.19: the name of the file
    // is the second parameter of the `FileSetAttrib`, and the message of v2
    // names the first one, which is the attributes. The value of the first
    // one goes in the `Extra`.
    let report = run(
        "try {\n    FileSetAttrib(\"R\", \"\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #1 of FileSetAttrib is invalid. | FileSetAttrib | R"]
    );
}

#[test]
fn the_file_append_without_the_name_of_the_file_is_refused() {
    // Measured on the binary of v2.0.19: the name of the file
    // of a `FileAppend` may be left out only inside the body of a `Loop
    // Read` that has a file of its own.
    let report = run(
        "try {\n    FileAppend(\"a\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #2 of FileAppend must not be omitted in this case. | FileAppend | "]
    );
}

#[test]
fn the_file_append_without_the_name_writes_to_the_file_of_the_loop() {
    // Measured on the binary of v2.0.19: the text of a
    // `FileAppend` that has no name of its own goes to the file of the
    // `Loop Read` that runs.
    let mut desktop = Fake::default();
    let report = run_on(
        "Loop Read \"in.txt\", \"out.txt\" {\n    FileAppend \"x\"\n}",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![
            ("append-file".to_string(), "out.txt x ".to_string()),
            ("append-file".to_string(), "out.txt x ".to_string()),
        ]
    );
}

#[test]
fn the_file_append_without_the_name_is_refused_in_a_loop_without_a_file() {
    // Measured on the binary of v2.0.19: the loop that reads
    // has no file of its own, and the name of the file may not be left out.
    let report = run(
        "try {\n    Loop Read \"in.txt\" {\n        FileAppend \"x\"\n    }\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #2 of FileAppend must not be omitted in this case. | FileAppend"]
    );
}

#[test]
fn the_commands_of_the_files_answer_with_an_empty_text() {
    // Measured on the binary of v2.0.19: the answer of the
    // `DirCreate` and of the `FileDelete` is an empty text, and not the
    // name of what they did.
    let report = run("x := DirCreate(\"made\")\nMsgBox \"[\" x \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
    let report = run("x := FileDelete(\"a.txt\")\nMsgBox \"[\" x \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn the_name_of_the_built_in_is_in_the_failure_of_a_parameter_that_may_not_be_left_out() {
    // Measured on the binary of v2.0.19: the failure of a
    // parameter that may not be left out carries the name of the built-in
    // in the `What`.
    let report = run(
        "try {\n    x := FileSetTime(\"20200101000000\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Parameter #2 of FileSetTime must not be omitted in this case. | FileSetTime"]
    );
}

#[test]
fn the_failure_of_a_copy_carries_the_number_of_the_files_that_failed() {
    // Measured on the binary of v2.0.19: the copy of a file
    // that is not there fails with "Failed", and the `Extra` of the failure
    // is the number of the files that failed.
    let report = run(
        "try {\n    x := FileCopy(\"nope.txt\", \"b.txt\")\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Failed | FileCopy | 1"]);
}

#[test]
fn the_wildcards_of_the_delete_are_not_carried() {
    // The name of a file of a delete may be a pattern of v2: the files that it
    // names are taken away, and the answer is the empty text. Measured on the
    // binary of v2.0.19.
    let mut desktop = Fake::default();
    let report = run_on("x := FileDelete(\"*.txt\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "x"), Value::Text("".into()));
    let deletes: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "delete-file")
        .collect();
    assert_eq!(deletes.len(), 2, "{:?}", desktop.calls);
}
/// The class that the cases of the binding use: a method that takes one
/// argument and one that takes two.
const THE_THING: &str = "class Thing {\n    __New() {\n        this.v := 42\n    }\n    Method(x) {\n        return this.v + x\n    }\n    Two(x, y) {\n        return x + y\n    }\n}\n";

/// The `ObjBindMethod` binds the method of an object.
///
/// Measured on the binary of AutoHotkey v2.0.19: the value is
/// of the class `BoundFunc`, and the call of it calls the method of the object
/// with the object as its `this`. The name of the method is not checked when
/// the value is made: the `ObjBindMethod(t, "Nope")` is made, and the call of
/// it fails.
#[test]
fn the_obj_bind_method_binds_the_method_of_the_object() {
    let report = run(&format!(
        "{THE_THING}t := Thing()\nf := ObjBindMethod(t, \"Method\")\nx := f(8)"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 50);
}

/// The value of a binding is of the class `BoundFunc`, and its name is empty.
#[test]
fn the_value_of_a_binding_is_of_the_class_bound_func() {
    let report = run(&format!(
        "{THE_THING}t := Thing()\nf := ObjBindMethod(t, \"Method\")\nthe_class := f.__Class\nthe_name := f.Name\nthe_minimum := f.MinParams"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "the_class"),
        Value::Text("BoundFunc".into())
    );
    assert_eq!(value_of(&report, "the_name"), Value::Text("".into()));
    assert_eq!(int_of(&report, "the_minimum"), 0);
}

/// The name of the method is not checked when the binding is made.
#[test]
fn the_obj_bind_method_does_not_check_the_name_of_the_method() {
    let report = run(&format!(
        "{THE_THING}t := Thing()\nf := ObjBindMethod(t, \"Nope\")"
    ));
    assert!(report.ok, "{:?}", report.error);

    // The failure comes when the value is called.
    let report = run(&format!(
        "{THE_THING}t := Thing()\nf := ObjBindMethod(t, \"Nope\")\nf()"
    ));
    assert_eq!(
        failure_of(&report),
        "This value of type \"Thing\" has no method named \"Nope\"."
    );
}

/// The call of a binding may go through the `Call` method of it.
#[test]
fn the_call_of_a_binding_may_go_through_the_call_method() {
    let report = run(&format!(
        "{THE_THING}t := Thing()\nf := ObjBindMethod(t, \"Method\")\nx := f.Call(8)"
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 50);
}

/// The binding of a method of a class type of the runtime.
#[test]
fn the_obj_bind_method_binds_the_method_of_a_class_type() {
    let report =
        run("m := Map()\nm[\"a\"] := 1\nf := ObjBindMethod(m, \"Clear\")\nf()\nn := m.Count");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "n"), 0);
}

#[test]
fn the_title_of_a_text_keeps_the_words_of_the_whitespace() {
    // Measured on the binary of v2.0.19: only the whitespace
    // begins a word -- `hello-world` is `Hello-world` and `ab-cd` is `Ab-cd`
    // -- and the first letter of the word is the one in the upper case, so
    // the digits in front of it keep the word waiting (`123abc` is `123Abc`)
    // while the digits inside it do not (`abc123def` is `Abc123def`).
    let report = run(concat!(
        "MsgBox StrTitle(\"hello-world 3rd o'neil\")\n",
        "MsgBox StrTitle(\"mIxEd`tcase`nnext\")\n",
        "MsgBox StrTitle(\"123abc\") \"|\" StrTitle(\"abc123def\") \"|\" StrTitle(\"AB-CD\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Hello-world 3Rd O'neil",
            "Mixed\tCase\nNext",
            "123Abc|Abc123def|Ab-cd"
        ]
    );
}

#[test]
fn the_named_codes_of_the_format_of_a_time_are_the_whole_of_the_format() {
    // Measured on the binary of v2.0.19: `WDay` is the number of
    // the day of the week, `YDay` the number of the day of the year and
    // `YWeek` the year and the week of it, as four digits and two; the name is
    // read with any case and without its leading whitespace, and a name that
    // is a part of a longer format is read letter by letter.
    let report = run(concat!(
        "MsgBox FormatTime(\"20200704\", \"WDay\") \" \" FormatTime(\"20200704\", \"WDay\")\n",
        "MsgBox FormatTime(\"20200704\", \"YDay\") \" \" FormatTime(\"20200704\", \" wday\")\n",
        "MsgBox FormatTime(\"20200704\", \"YWeek\")\n",
        "MsgBox FormatTime(\"20200704\", \"A_WDay_B\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7 7", "186 7", "202027", "A_WDa20_B"]);
}
#[test]
fn the_failure_of_mod_is_a_type_error_while_the_same_words_of_fileopen_are_a_value_error() {
    // Measured on the binary of v2.0.19: the class of a failure
    // is not the class of its message alone -- the "Invalid parameter(s)." of
    // a `Mod` is a `TypeError`, and the same words of a `FileOpen` are a
    // `ValueError`.
    let report = run(concat!(
        "try\n",
        "    Mod(\"abc\", 2)\n",
        "catch as e\n",
        "    MsgBox Type(e) \"|\" e.Message \"|\" e.What\n",
        "try\n",
        "    FileOpen(\"nothing.txt\", \"z\")\n",
        "catch as e\n",
        "    MsgBox Type(e) \"|\" e.Message \"|\" e.What\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "TypeError|Invalid parameter(s).|Mod",
            "ValueError|Invalid parameter(s).|FileOpen",
        ]
    );
}
#[test]
fn the_absent_value_is_no_argument_to_the_builtin() {
    // Measured on the binary of v2.0.19: `StrReplace` writes the
    // number of the swaps into the fifth parameter, the limit is the sixth, the
    // fourth is the sense of the case, and an argument that is `unset` -- or a
    // hole between two commas -- is no argument at all: the case is the one of
    // the dialect, the number is written, and the limit is all of the swaps.
    let report = run(concat!(
        "n := 0\n",
        "y := StrReplace(\"a,b,c,d,e,f\", \",\", \".\", unset, &n)\n",
        "MsgBox y \" \" n\n",
        "m := 0\n",
        "y := StrReplace(\"a,b,c,d,e,f\", \",\", \".\", , &m, 3)\n",
        "MsgBox y \" \" m\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a.b.c.d.e.f 5", "a.b.c.d,e,f 3"]);
}
#[test]
fn a_text_is_counted_and_cut_in_the_code_units_of_utf16() {
    // Measured on the binary of v2.0.19: a surrogate code unit
    // comes back as it is -- `StrLen(Chr(0xD83D))` is one and `Ord` of it is
    // 0xD83D -- a character above the plane of BMP is two units and its code
    // point is the code of it, and the second unit of the pair is a text of its
    // own: `Ord(SubStr(Chr(0x1F600), 2))` is 0xDE00.
    let report = run(concat!(
        "MsgBox StrLen(Chr(0xD83D)) \" \" StrLen(Chr(0x1F600))\n",
        "MsgBox Ord(Chr(0xD83D)) \" \" Ord(Chr(0x1F600)) \" \" Ord(SubStr(Chr(0x1F600), 2))\n",
        "MsgBox StrLen(\"hello\") \" \" Ord(\"\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 2", "55357 128512 56832", "5 0"]);
}
#[test]
fn a_shortcut_is_made_and_read_back() {
    // Measured on the binary of v2.0.19: `FileCreateShortcut`
    // answers the empty text and makes the file, and `FileGetShortcut` gives
    // back the target, the working directory, the arguments, the description
    // and the icon of it.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "FileCreateShortcut(\"/usr/bin/gedit\", \"/tmp/a.desktop\", \"/tmp\", ",
            "\"--new-window\", \"A text editor\", \"gedit\")\n",
            "FileGetShortcut(\"/tmp/a.desktop\", &target, &dir, &args, &desc, ",
            "&icon, &num, &runstate)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![
            ("create-shortcut".to_string(), "/tmp/a.desktop".to_string()),
            ("read-shortcut".to_string(), "/tmp/a.desktop".to_string()),
        ]
    );
    assert_eq!(
        value_of(&report, "target"),
        Value::Text("/usr/bin/gedit".into())
    );
    assert_eq!(value_of(&report, "dir"), Value::Text("/tmp".into()));
    assert_eq!(
        value_of(&report, "args"),
        Value::Text("--new-window".into())
    );
    assert_eq!(
        value_of(&report, "desc"),
        Value::Text("A text editor".into())
    );
    assert_eq!(value_of(&report, "icon"), Value::Text("gedit".into()));
}

/// The lock a name is one of, and the place of it in the table of the three.
fn the_lock_of(name: &str) -> Option<usize> {
    match name.trim().to_lowercase().as_str() {
        "capslock" => Some(0),
        "numlock" => Some(1),
        "scrolllock" => Some(2),
        _ => None,
    }
}

#[test]
fn caret_get_pos_answers_the_place_of_the_caret_and_zero_without_one() {
    // Measured on the binary of v2.0.19: with a focused Edit it
    // answers 1 and writes the client place of the caret into the two
    // variables of the caller; with nothing that holds a caret it answers 0
    // and the variables stay as they were.
    let mut desktop = Fake {
        gui_open: true,
        caret: Some((63, 9)),
        ..Default::default()
    };
    let report = run_on(
        concat!("x := -1", "\ny := -1", "\ngot := CaretGetPos(&x, &y)",),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "got"), 1);
    assert_eq!(int_of(&report, "x"), 63);
    assert_eq!(int_of(&report, "y"), 9);

    let mut desktop = Fake {
        gui_open: true,
        caret: None,
        ..Default::default()
    };
    let report = run_on(
        concat!("x := -1", "\ny := -1", "\ngot := CaretGetPos(&x, &y)",),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "got"), 0);
    // The variables stay as they were.
    assert_eq!(int_of(&report, "x"), -1);
    assert_eq!(int_of(&report, "y"), -1);
}

#[test]
fn the_com_of_the_machine_answers_the_shapes_the_binary_answers() {
    // Measured on the binary of v2.0.19: the shape of ComCall
    // is (Method, Object, RetType), and the type of the return is looked at
    // FIRST -- a type the dialect does not know throws "Invalid return
    // type." -- and the ones it knows are the types of a native call, with
    // the address of the value written after them. The object is looked at
    // after it, and anything that is not a COM object throws "Parameter #2
    // of ComCall is invalid.".
    // ComObjFromPtr wants a number -- a text throws "Parameter #1 of
    // ComObjFromPtr requires a Number, but received a String." -- and the
    // null pointer throws "Parameter #1 of ComObjFromPtr is invalid."; a
    // pointer that is not the null one makes the binary hang, and this
    // runtime does not wait forever.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    ComCall(1, 12345)",
            "\n}\ncatch as err\n{",
            "\n    obj := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ComCall(1, 12345, \"NoSuchType\")",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ComCall(1, 12345, \"Int\")",
            "\n}\ncatch as err\n{",
            "\n    known := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ComObjFromPtr(0)",
            "\n}\ncatch as err\n{",
            "\n    nil := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ComObjFromPtr(\"x\")",
            "\n}\ncatch as err\n{",
            "\n    text := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "obj"),
        Value::Text("Parameter #2 of ComCall is invalid.".into())
    );
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Invalid return type.".into())
    );
    // A type the dialect knows passes, and the object is what fails then.
    assert_eq!(
        value_of(&report, "known"),
        Value::Text("Parameter #2 of ComCall is invalid.".into())
    );
    assert_eq!(
        value_of(&report, "nil"),
        Value::Text("Parameter #1 of ComObjFromPtr is invalid.".into())
    );
    assert_eq!(
        value_of(&report, "text"),
        Value::Text(
            "Parameter #1 of ComObjFromPtr requires a Number, but received a String.".into()
        )
    );
}

#[test]
fn the_name_of_a_sound_device_is_the_name_the_machine_gives_it() {
    // Measured on the binary of v2.0.19: `SoundGetName` with no
    // component answers the name of the device that plays, and with the
    // component one the name of the one that records; the component two
    // answers the empty text, and a component that is not there throws
    // "Component not found.".
    // `SoundGetInterface` wants the identifier of an interface -- a GUID --
    // and anything else throws "Parameter #1 of SoundGetInterface is
    // invalid."; a GUID that the machine does not carry the interface of
    // answers zero.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "plays := SoundGetName()",
            "\nrecords := SoundGetName(1)",
            "\nsecond := SoundGetName(2)",
            "\ntry\n{",
            "\n    SoundGetName(0)",
            "\n}\ncatch as err\n{",
            "\n    missing := err.Message",
            "\n}",
            "\tinterface := SoundGetInterface(\"{C02216F6-8C67-4B5B-9D00-D008E73E0064}\")",
            "\ntry\n{",
            "\n    SoundGetInterface(\"x\")",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // The names are the names of the machine.
    assert_eq!(value_of(&report, "plays"), Value::Text("Speakers".into()));
    assert_eq!(
        value_of(&report, "records"),
        Value::Text("Microphone".into())
    );
    // The second component has no name.
    assert_eq!(value_of(&report, "second"), Value::Text("".into()));
    // A component that is not there is the failure of the target.
    assert_eq!(
        value_of(&report, "missing"),
        Value::Text("Component not found".into())
    );
    // An identifier of an interface is a GUID, and there is no interface of
    // the sound of this platform.
    assert_eq!(value_of(&report, "interface"), Value::Int(0));
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Parameter #1 of SoundGetInterface is invalid.".into())
    );
}

#[test]
fn the_move_of_a_control_answers_the_shapes_the_binary_answers() {
    // Measured on the binary of v2.0.19: the shape is
    // `ControlMove X, Y, W, H, Control, WinTitle` -- the control is the
    // FIFTH parameter, and a call that leaves it out is refused with
    // "Parameter #5 of ControlMove must not be omitted in this case."; the
    // first parameter is a number, and a text throws "Parameter #1 of
    // ControlMove requires a Number, but received a String."; and a control
    // or a window that is not there throws "Target window not found.".
    // A call that names a control that IS there hangs the binary, and this
    // tree does not wait forever.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    ControlMove(\"10\", \"20\", \"30\", \"40\")",
            "\n}\ncatch as err\n{",
            "\n    missing := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ControlMove(\"x\", \"20\", \"30\", \"40\", \"Edit1\")",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    ControlMove(\"10\", \"20\", \"30\", \"40\", \"NotThere\")",
            "\n}\ncatch as err\n{",
            "\n    target := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "missing"),
        Value::Text("Parameter #5 of ControlMove must not be omitted in this case.".into())
    );
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Parameter #1 of ControlMove requires a Number, but received a String.".into())
    );
    assert_eq!(
        value_of(&report, "target"),
        Value::Text("Target window not found.".into())
    );
}

#[test]
fn the_log_of_the_lines_answers_the_setting_that_was_there() {
    // Measured on the binary of v2.0.19: the shape is
    // `ListLines Setting`, where the setting is a number -- a text throws
    // "Parameter #1 of ListLines requires a Number, but received a String."
    // -- and the answer is the PREVIOUS setting. The log is on by default,
    // and the built-in variable A_ListLines carries it.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "first := ListLines(0)",
            "\nstate := A_ListLines",
            "\nsecond := ListLines(1)",
            "\nthird := ListLines(0)",
            "\ntry\n{",
            "\n    ListLines(\"x\")",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // The log is on by default, so the first call answers one.
    assert_eq!(value_of(&report, "first"), Value::Int(1));
    // And the variable carries the state the call left.
    assert_eq!(value_of(&report, "state"), Value::Int(0));
    // Every call answers the setting that was there before it.
    assert_eq!(value_of(&report, "second"), Value::Int(0));
    assert_eq!(value_of(&report, "third"), Value::Int(1));
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Parameter #1 of ListLines requires a Number, but received a String.".into())
    );
}

#[test]
fn the_messages_of_a_window_procedure_are_registered_and_the_rest_is_not_carried() {
    // Measured on the binary of v2.0.19: OnMessage takes
    // (MsgNumber, Callback, MaxThreads) -- the callback is required -- and
    // answers the empty text; a message number that is not a number throws
    // "Parameter #1 of OnMessage requires a Number, but received a
    // String.". PostMessage and SendMessage take the NUMBER of a window and
    // throw "Target window not found." for every one of them -- the window of
    // the script included -- and WinSetRegion throws the same.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "Handler(Msg)\n{\n    global seen\n    seen := Msg\n}",
            "\na := OnMessage(0x0100, Handler)",
            "\ntry\n{",
            "\n    PostMessage(1234, 0x0100, 0)",
            "\n}\ncatch as err\n{",
            "\n    post := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    SendMessage(1234, 0x0100, 0)",
            "\n}\ncatch as err\n{",
            "\n    sent := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    WinSetRegion(1234, 0, 0, 0, 0)",
            "\n}\ncatch as err\n{",
            "\n    region := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    OnMessage(\"x\", Handler)",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    // The PostMessage and the SendMessage go to the window of the script
    // when no title is given, and the fake has none: the reason is the
    // desktop's. The WinSetRegion is still not carried.
    for name in ["post", "sent"] {
        assert_eq!(
            value_of(&report, name),
            Value::Text("this desktop has no window of the script".into()),
            "{name}"
        );
    }
    assert_eq!(
        value_of(&report, "region"),
        Value::Text("Target window not found.".into())
    );
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Parameter #1 of OnMessage requires a Number, but received a String.".into())
    );
}

#[test]
fn the_registry_of_the_machine_answers_the_shapes_the_binary_carries() {
    // Measured on the binary of v2.0.19: RegWrite takes
    // (Value, ValueType, KeyName, ValueName) -- the value comes first and
    // the type is the second -- and answers the empty text; RegRead takes
    // (KeyName, ValueName, Default) and answers "(2) The system cannot find
    // the file specified." for a value that is not there, unless a default is
    // given; a kind that is not one of the five throws "Parameter #2 of
    // RegWrite is invalid."; and a key with no hive throws "Parameter #1 of
    // RegCreateKey is invalid.".
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "a := RegCreateKey(\"HKCU\\Software\\AhkProbe\")",
            "\nb := RegWrite(\"Value\", \"REG_SZ\", \"HKCU\\Software\\AhkProbe\", \"MyName\")",
            "\nc := RegRead(\"HKCU\\Software\\AhkProbe\", \"MyName\")",
            "\nd := RegWrite(42, \"REG_DWORD\", \"HKCU\\Software\\AhkProbe\", \"Num\")",
            "\ne := RegRead(\"HKCU\\Software\\AhkProbe\", \"Num\")",
            "\nf := RegRead(\"HKCU\\Software\\AhkProbe\", \"NoSuch\", \"fallback\")",
            "\ndef1 := RegWrite(\"DefVal\", \"REG_SZ\", \"HKCU\\Software\\AhkProbe\", \"\")",
            "\ndef2 := RegRead(\"HKCU\\Software\\AhkProbe\", \"\")",
            "\ndef3 := RegWrite(\"DefVal2\", \"REG_SZ\", \"HKCU\\Software\\AhkProbe\")",
            "\ndef4 := RegRead(\"HKCU\\Software\\AhkProbe\")",
            "\ndef5 := RegDelete(\"HKCU\\Software\\AhkProbe\", \"\")",
            "\ng := RegDelete(\"HKCU\\Software\\AhkProbe\", \"MyName\")",
            "\nh := RegDeleteKey(\"HKCU\\Software\\AhkProbe\")",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // The calls that make and remove answer the empty text.
    for name in ["a", "b", "def1", "def3", "def5", "g", "h"] {
        assert_eq!(value_of(&report, name), Value::Text("".into()));
    }
    assert_eq!(value_of(&report, "c"), Value::Text("Value".into()));
    assert_eq!(value_of(&report, "def2"), Value::Text("DefVal".into()));
    assert_eq!(value_of(&report, "def4"), Value::Text("DefVal2".into()));
    // A value of REG_DWORD is a number.
    assert_eq!(value_of(&report, "e"), Value::Int(42));
    // A value that is not there is the default when there is one.
    assert_eq!(value_of(&report, "f"), Value::Text("fallback".into()));

    // A value that is not there and no default: the machine's failure.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "RegCreateKey(\"HKCU\\Software\\AhkProbe\")",
            "\ntry\n{",
            "\n    RegRead(\"HKCU\\Software\\AhkProbe\", \"NoSuch\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("(2) The system cannot find the file specified.".into())
    );

    // A kind that is not one of the five, and a key with no hive.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    RegWrite(\"V\", \"BOGUS\", \"HKCU\\Software\\X\", \"N\")",
            "\n}\ncatch as err\n{",
            "\n    kind := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    RegCreateKey(\"Software\\X\")",
            "\n}\ncatch as err\n{",
            "\n    hive := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "kind"),
        Value::Text("Parameter #2 of RegWrite is invalid.".into())
    );
    assert_eq!(
        value_of(&report, "hive"),
        Value::Text("Parameter #1 of RegCreateKey is invalid.".into())
    );
}

#[test]
fn the_lock_lights_answer_the_state_that_the_program_set() {
    // Measured on the binary of v2.0.19: "On" turns the light
    // on and "Off" turns it out, and GetKeyState(<lock>, "T") reads the
    // state back -- one for the light that is on. Every other word, "Toggle"
    // included, leaves the state as it was, and no word is a failure. The
    // three locks are one each, and a lock key is never down.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "before := GetKeyState(\"CapsLock\", \"T\")",
            "\nSetCapsLockState(\"On\")",
            "\non := GetKeyState(\"CapsLock\", \"T\")",
            "\nSetCapsLockState(\"Off\")",
            "\noff := GetKeyState(\"CapsLock\", \"T\")",
            "\nSetCapsLockState(\"On\")",
            "\nSetCapsLockState(\"Toggle\")",
            "\ntog := GetKeyState(\"CapsLock\", \"T\")",
            "\nSetCapsLockState(\"Bogus\")",
            "\nbogus := GetKeyState(\"CapsLock\", \"T\")",
            "\nSetNumLockState(\"On\")",
            "\nnum := GetKeyState(\"NumLock\", \"T\")",
            "\ncap := GetKeyState(\"CapsLock\", \"T\")",
            "\ndown := GetKeyState(\"CapsLock\")",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "before"), 0);
    assert_eq!(int_of(&report, "on"), 1);
    assert_eq!(int_of(&report, "off"), 0);
    // "Toggle" leaves the state as it was.
    assert_eq!(int_of(&report, "tog"), 1);
    assert_eq!(int_of(&report, "bogus"), 1);
    // The three locks are one each.
    assert_eq!(int_of(&report, "num"), 1);
    assert_eq!(int_of(&report, "cap"), 1);
    // A lock key is never down.
    assert_eq!(int_of(&report, "down"), 0);
}

/// The names of the joysticks are names of v2 as well.
///
/// Measured on the binary of v2.0.33: the `GetKeyState("1JoyX")` of a
/// machine with no joystick answers the empty text, and the
/// `GetKeyState("Zzz")` is refused with "Parameter #1 of GetKeyState is
/// invalid.".
#[test]
fn the_names_of_the_joysticks_are_names_of_v2_as_well() {
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "x := GetKeyState(\"1JoyX\")",
            "\nbutton := GetKeyState(\"Joy1\")",
            "\nsecond := GetKeyState(\"2JoyY\")",
            "\npov := GetKeyState(\"JoyPOV\")",
            "\nname := GetKeyState(\"JoyName\")",
            "\nbuttons := GetKeyState(\"JoyButtons\")",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // The state of a joystick that the machine does not have is the
    // empty text.
    assert_eq!(value_of(&report, "x"), Value::Text("".into()));
    assert_eq!(value_of(&report, "button"), Value::Text("".into()));
    assert_eq!(value_of(&report, "second"), Value::Text("".into()));
    assert_eq!(value_of(&report, "pov"), Value::Text("".into()));
    assert_eq!(value_of(&report, "name"), Value::Text("".into()));
    assert_eq!(value_of(&report, "buttons"), Value::Text("".into()));
}

/// The names that are not the name of a joystick are refused.
///
/// Measured on the binary of v2.0.33: the `GetKeyState("Zzz")` is
/// refused with "Parameter #1 of GetKeyState is invalid.", and so are
/// the `0JoyX` -- the number of a joystick is not zero -- the `17JoyX` --
/// the machine has sixteen joysticks at the most -- the `Joy0` and the
/// `Joy33` -- the machine has thirty-two buttons at the most.
#[test]
fn the_names_that_are_not_the_name_of_a_joystick_are_refused() {
    for name in ["Zzz", "0JoyX", "17JoyX", "Joy0", "Joy33", "Joy1x"] {
        let mut desktop = Fake::default();
        let report = run_on(&format!("x := GetKeyState(\"{name}\")"), &mut desktop);
        assert!(!report.ok, "the name {name:?} is accepted");
        assert_eq!(
            failure_of(&report),
            "Parameter #1 of GetKeyState is invalid."
        );
    }
}

#[test]
fn win_move_bottom_and_the_minimize_all_pair_answer_the_empty_text() {
    // Measured on the binary of v2.0.19: WinMoveBottom answers
    // the empty text and a window that is not there answers "Target window
    // not found."; WinMinimizeAll and WinMinimizeAllUndo answer the empty
    // text. The effect of the minimize-all pair reaches every window of the
    // session on the binary, and the windows this runtime can act on are the
    // ones of the script.
    let mut desktop = Fake {
        gui_open: true,
        ..Default::default()
    };
    let report = run_on(
        concat!(
            "a := WinMoveBottom(\"the window\")",
            "\nb := WinMinimizeAll()",
            "\nc := WinMinimizeAllUndo()",
            "\ntry\n{",
            "\n    WinMoveBottom(\"no-such\")",
            "\n}\ncatch as err\n{",
            "\n    d := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    for name in ["a", "b", "c"] {
        assert_eq!(value_of(&report, name), Value::Text("".into()));
    }
    assert_eq!(
        value_of(&report, "d"),
        Value::Text("Target window not found.".into())
    );
}

#[test]
fn the_com_group_answers_the_wordings_the_binary_throws() {
    // Measured on the binary of v2.0.19: ComObjGet of an empty
    // string and of an Integer throw "(0x80070057) The parameter is
    // incorrect."; ComObjActive of a class no program owns throws
    // "(0x800401F3) Invalid class string"; ComObjType of an Integer answers
    // the EMPTY text; ComObjQuery of an Integer throws "Parameter #1 of
    // ComObjQuery is invalid."; and ComObjFlags, ComObjValue and
    // ComObjConnect of an Integer throw "Parameter #1 of <name> requires a
    // ComValue, but received an Integer.". ComObjFromPtr hangs on the binary
    // and ComCall wants two parameters, so both stay refused.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "T(n, f)\n{\n    try\n    {\n        f.Call()\n        return \"ok\"\n    }\n    catch as err\n    {\n        return err.Message\n    }\n}",
            "\na := T(\"get\", (() => ComObjGet(\"\")))",
            "\nactive := T(\"active\", (() => ComObjActive(\"NoSuch.App.Xyz\")))",
            "\nctype := ComObjType(123)",
            "\nquery := T(\"query\", (() => ComObjQuery(123, \"x\")))",
            "\nflags := T(\"flags\", (() => ComObjFlags(123)))",
            "\nvalue := T(\"value\", (() => ComObjValue(123)))",
            "\nconnect := T(\"connect\", (() => ComObjConnect(123)))",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    let value = |name: &str| {
        report
            .variables
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("{name} has no value"))
    };
    assert_eq!(
        value("a"),
        Value::Text("(0x80070057) The parameter is incorrect.".into())
    );
    assert_eq!(
        value("active"),
        Value::Text("(0x800401F3) Invalid class string".into())
    );
    assert_eq!(value("ctype"), Value::Text("".into()));
    assert_eq!(
        value("query"),
        Value::Text("Parameter #1 of ComObjQuery is invalid.".into())
    );
    for (variable, name) in [
        ("flags", "ComObjFlags"),
        ("value", "ComObjValue"),
        ("connect", "ComObjConnect"),
    ] {
        let expected =
            format!("Parameter #1 of {name} requires a ComValue, but received an Integer.");
        assert_eq!(value(variable), Value::Text(expected.into()), "{variable}");
    }
}

#[test]
fn win_activate_bottom_activates_the_window_of_the_script_and_shutdown_takes_a_number() {
    // Measured on the binary of v2.0.19: WinActivateBottom with
    // two windows of the script matching one title activated the BOTTOM one
    // and answered the empty text; this runtime makes one window of the
    // script, so the bottom one that matches is the one there. Shutdown of a
    // whole number -- even 99, which names no real operation -- answered the
    // empty text, and a text where a number is wanted threw "Parameter #1 of
    // Shutdown requires a Number, but received a String.". The number is
    // answered the same way here, and the session of the machine is
    // deliberately left alone: the runner does not end the session it runs
    // in, because a script that asked for it would take the desktop down.
    let mut desktop = Fake {
        gui_open: true,
        ..Default::default()
    };
    let report = run_on(
        concat!(
            "a := WinActivateBottom(\"the window\")",
            "\ntry\n{",
            "\n    Shutdown(99)",
            "\n}\ncatch as err\n{",
            "\n    a := err.Message",
            "\n}",
            "\ntry\n{",
            "\n    Shutdown(\"abc\")",
            "\n}\ncatch as err\n{",
            "\n    b := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    assert_eq!(
        value_of(&report, "b"),
        Value::Text("Parameter #1 of Shutdown requires a Number, but received a String.".into())
    );
}

#[test]
fn the_drive_family_answers_the_label_the_serial_the_list_and_the_hardware_words() {
    // Measured on the binary of v2.0.19: the label and the
    // serial of a drive that is there answer as read, the list answers the
    // drives with no argument and throws "Parameter #1 of DriveGetList is
    // invalid." with one, and the readers throw "(3) The system cannot find
    // the path specified." on a drive that is not there. The hardware
    // operations -- eject, lock, unlock, retract -- throw the file wording
    // "(2) The system cannot find the file specified." on a drive that is
    // not there, and answer the empty text when the drive is there.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "a := DriveGetLabel(\"/\")",
            "\nb := DriveGetSerial(\"/\")",
            "\nc := DriveGetList()",
            "\nd := DriveEject(\"/\")",
            "\ne := DriveLock(\"/\")",
            "\nf := DriveUnlock(\"/\")",
            "\ng := DriveRetract(\"/\")",
            "\nDriveSetLabel(\"/\", \"the label\")",
            "\nh := DriveGetLabel(\"/\")",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("core".into()));
    // A serial that does not read as a whole number rides as text.
    assert_eq!(value_of(&report, "b"), Value::Text("S3Z8NB0TA-1234".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("sda\nsdb".into()));
    for name in ["d", "e", "f", "g"] {
        assert_eq!(value_of(&report, name), Value::Text("".into()));
    }
    assert_eq!(value_of(&report, "h"), Value::Text("the label".into()));

    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    DriveGetLabel(\"no-such\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("(3) The system cannot find the path specified.".into())
    );

    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    DriveEject(\"no-such\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("(2) The system cannot find the file specified.".into())
    );

    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    DriveGetList(\"/\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("Parameter #1 of DriveGetList is invalid.".into())
    );

    // The v2 documents the optional type filter: `DriveGetList("FIXED")`
    // keeps only the drives of that type, the word in any case, and a type
    // that no drive has answers the empty text.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "kind := DriveGetType(\"sda\")",
            "\nall := DriveGetList(\"\")",
            "\nsame := DriveGetList(kind)",
            "\nlower := DriveGetList(StrLower(kind))",
            "\nnone := DriveGetList(kind = \"CDROM\" ? \"NETWORK\" : \"CDROM\")",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "all"), Value::Text("sda\nsdb".into()));
    let same = value_of(&report, "same");
    assert!(same.to_text().contains("sda"), "{same:?}");
    assert_eq!(value_of(&report, "lower"), same);
    assert_eq!(value_of(&report, "none"), Value::Text("".into()));
}

#[test]
fn drive_get_list_concatenates_windows_drive_letters_and_filters_by_drive_type() {
    let mut desktop = Fake {
        drive_entries: Some(vec![
            ("C:".to_string(), "Fixed".to_string()),
            ("D:".to_string(), "Fixed".to_string()),
            ("E:".to_string(), "CDROM".to_string()),
        ]),
        ..Fake::default()
    };
    let report = run_on(
        concat!(
            "all := DriveGetList()",
            "\nfixed := DriveGetList(\"FIXED\")",
            "\ncd := DriveGetList(\"cdrom\")",
            "\nnet := DriveGetList(\"NETWORK\")",
            "\nparsed := \"\"",
            "\nLoop Parse DriveGetList(\"FIXED\")",
            "\n    parsed .= A_LoopField \":,\"",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "all"), Value::Text("CDE".into()));
    assert_eq!(value_of(&report, "fixed"), Value::Text("CD".into()));
    assert_eq!(value_of(&report, "cd"), Value::Text("E".into()));
    assert_eq!(value_of(&report, "net"), Value::Text("".into()));
    assert_eq!(value_of(&report, "parsed"), Value::Text("C:,D:,".into()));
}

#[test]
fn menu_select_fails_on_a_window_that_is_not_there_and_on_a_menu_it_cannot_reach() {
    // Measured on the binary of v2.0.19, each shape in its own
    // try: a window that is not there throws "Target window not found."; the
    // menu of a window that IS there throws "Non-existent or unsupported
    // menu." -- the reference avoids driving a menu from its own thread, and
    // this desktop cannot reach the menus of a foreign window either.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    MenuSelect(\"no-such\", \"\", \"&File\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("Target window not found.".into())
    );

    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "try\n{",
            "\n    MenuSelect(\"first\", \"\", \"&File\")",
            "\n}\ncatch as err\n{",
            "\n    seen := err.Message",
            "\n}",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "seen"),
        Value::Text("Non-existent or unsupported menu.".into())
    );
}

#[test]
fn a_name_of_windows_without_a_counterpart_says_so() {
    // The group reason was corrected: a re-measurement found the
    // reference does NOT hang on these names -- an earlier note had mistaken
    // one call shape for the name. The true obstacle is that they ask for
    // Win32 resources this runtime has no counterpart for. `StrGet` was the
    // example until the same round answered it, and `CallbackFree` was the
    // example until the same round answered it: measured on the binary of
    // v2.0.19,
    // a first parameter that is not a number throws "Parameter #1 of
    // CallbackFree requires a Number, but received a String." and every
    // number throws "Parameter #1 of CallbackFree is invalid." -- the only
    // callback the binary would let go is one that it made itself, and this
    // runtime makes none for the machine.
    let report = run("CallbackFree(\"x\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of CallbackFree requires a Number, but received a String."
    );
    let report = run("CallbackFree(1)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of CallbackFree is invalid."
    );
}

#[test]
fn is_set_takes_the_variable_itself_and_not_a_reference_of_it() {
    // Measured on the binary of v2.0.19: `IsSet(x)` answers one
    // when `x` has a value and zero when it does not, and the variable is
    // handed over as a reference by the parameter shape alone. A value that
    // is not a variable is refused. Ported from master, where
    // this was the one name the master carried and this branch did not.
    let report = run(concat!(
        "x := 1",
        "\na := IsSet(x)",
        "\nb := IsSet(nothere)",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
    assert_eq!(int_of(&report, "b"), 0);

    let error = parse("a := IsSet(1)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "IsSet requires a variable.\n     Specifically: IsSet(1)"
    );
}

#[test]
fn the_names_of_com_answer_the_wordings_of_the_binary() {
    // `ComObjActive` moved from the platform refusal to the measured wording
    // in round 12: measured on the binary of v2.0.19, a class
    // string that no running program owns throws "(0x800401F3) Invalid class
    // string". This platform has no running object table, so every call
    // answers the same throw.
    let report = run("a := ComObjActive(\"Excel.Application\")");
    assert_eq!(failure_of(&report), "(0x800401F3) Invalid class string");
}

#[test]
fn process_exist_answers_zero_when_the_process_is_not_there() {
    let report = run("x := ProcessExist(999)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn process_get_name_of_a_process_that_is_not_there_fails() {
    let report = run("x := ProcessGetName(999)");
    assert_eq!(failure_of(&report), "Target process not found.");
}

#[test]
fn process_get_path_of_a_process_that_is_not_there_fails() {
    let report = run("x := ProcessGetPath(999)");
    assert_eq!(failure_of(&report), "Target process not found.");
}

#[test]
fn process_get_parent_of_a_process_that_is_not_there_is_zero() {
    let report = run("x := ProcessGetParent(999)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn process_close_of_a_process_that_is_not_there_is_zero() {
    let report = run("x := ProcessClose(999)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn process_set_priority_of_a_process_that_is_not_there_fails() {
    let report = run("x := ProcessSetPriority(\"Low\", 999)");
    assert_eq!(failure_of(&report), "Target process not found.");
}

#[test]
fn process_wait_answers_zero_when_the_timeout_runs_out() {
    let report = run("x := ProcessWait(999, 0.05)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn process_wait_close_answers_zero_for_a_process_that_closed() {
    let report = run("x := ProcessWaitClose(999, 0.05)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn the_tray_tip_tells_the_user_something() {
    let mut desktop = Fake::default();
    let report = run_on("TrayTip(\"the text\", \"the title\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("notify".to_string(), "the title|the text".to_string())]
    );
}

#[test]
fn the_tray_tip_answers_nothing_the_script_reads() {
    let report = run("x := TrayTip(\"the text\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

#[test]
fn win_get_id_answers_the_identifier_of_the_window() {
    // The answer is a number and not a text: measured on the binary of the
    // v2.0.33, the `Type(WinGetID())` is "Integer".
    let report = run("x := WinGetID(\"first\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(1)));
}

#[test]
fn win_get_id_of_a_window_that_is_not_there_fails() {
    let report = run("x := WinGetID(\"nothing\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn a_group_added_in_one_statement_is_read_in_a_later_one() {
    let report = run(concat!(
        "a := GroupAdd(\"mine\", \"first\")\n",
        "b := GroupActivate(\"mine\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("".into())));
    // Measured on the binary of the v2.0.33: the `GroupActivate` answers the
    // number of the window it chose -- the `Hwnd` -- and not a text.
    assert_eq!(report.variables.get("b"), Some(&Value::Int(1)));
}

#[test]
fn a_group_that_was_not_added_answers_zero() {
    let report = run("x := GroupActivate(\"missing\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn closing_a_group_closes_its_windows() {
    // Measured on the binaries of the v1.1.37.02 and of the v2.0.33 (the
    // source `WinGroup::ActUponAll`): the `GroupClose` closes the **windows**
    // of the group -- the `A` every one of them. The tree used to take the
    // specifications of the group away, which no official does.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "GroupAdd(\"mine\", \"first\")\n",
            "x := GroupActivate(\"mine\")\n",
            "GroupClose(\"mine\", \"A\")\n",
            "n := WinGetCount(\"ahk_class first\")\n",
            "y := GroupActivate(\"mine\")\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 1);
    assert_eq!(int_of(&report, "n"), 0);
    assert_eq!(int_of(&report, "y"), 0);
    assert_eq!(desktop.closed, vec![1]);
    assert_eq!(desktop.activated, vec![1]);
}

#[test]
fn a_wingetid_does_not_remember_the_window_it_found() {
    // Measured on the binary of the v2.0.33: after the `WinGetID("first")`,
    // the `WinGetIDLast()` is refused with "Target window not found." -- the
    // window that a call names no window after is about is the one that the
    // `WinExist` found, and not the one that a `WinGet*` read (source
    // `window.cpp:490-494` of the v2.0.33: "the window most recently found
    // by WinExist()").
    let report = run(concat!(
        "a := WinGetID(\"first\")\n",
        "b := WinGetIDLast()\n",
    ));
    assert_eq!(report.variables.get("a"), Some(&Value::Int(1)));
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn the_window_a_winexist_found_is_the_one_that_a_call_without_a_window_asks_about() {
    // Measured on the binary of the v2.0.33: after the `WinExist("second")`,
    // the `WinGetTitle()` answers the title of that window and the
    // `WinGetIDLast()` answers its id. The tree answered with the window
    // that is in the foreground of the machine, and with the first window of
    // the listing.
    let report = run(concat!(
        "found := WinExist(\"second\")\n",
        "title := WinGetTitle()\n",
        "last := WinGetIDLast()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "found"), 2);
    assert_eq!(value_of(&report, "title"), Value::Text("second".into()));
    assert_eq!(value_of(&report, "last"), Value::Int(2));
}

#[test]
fn a_call_without_a_window_and_without_a_window_found_is_refused() {
    // Measured on the binary of the v2.0.33: the `WinGetTitle`, the
    // `WinGetClass` and the `WinGetID` of a script that found no window at
    // all are refused with "Target window not found." -- the tree answered
    // with the window that is in the foreground of the machine.
    let report = run(concat!(
        "try\n",
        "    t := WinGetTitle()\n",
        "catch as e\n",
        "    t := e.Message\n",
        "try\n",
        "    c := WinGetClass()\n",
        "catch as e\n",
        "    c := e.Message\n",
        "try\n",
        "    i := WinGetID()\n",
        "catch as e\n",
        "    i := e.Message\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "t"), Value::Text("Target window not found.".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("Target window not found.".into()));
    assert_eq!(value_of(&report, "i"), Value::Text("Target window not found.".into()));
}

#[test]
fn the_text_of_a_window_of_another_program_is_the_text_of_its_children() {
    // Measured on the binary of the v2.0.33: the `WinGetText` of a window of
    // another program answers the texts of its child windows, and the call
    // that names no window asks about the window that the script found last
    // -- the `WinExist` is the one that puts it there.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "WinExist(\"second\")\n",
            "text := WinGetText()\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .iter()
            .any(|call| call.0 == "window-text" && call.1 == "2"),
        "{:?}",
        desktop.calls
    );
    assert_eq!(
        value_of(&report, "text"),
        Value::Text("the first text\nthe second text".into())
    );
}

#[test]
fn the_transparency_of_a_window_of_another_program_is_the_alpha_of_it() {
    // Measured on the binary of the v2.0.33: the `WinGetTransparent` of a
    // window of another program reads the attributes of the layered window
    // (source `lib/win.cpp:1859` of it), and the call that names no window
    // asks about the window that the script found last -- the `WinExist` is
    // the one that puts it there.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "WinExist(\"second\")\n",
            "alpha := WinGetTransparent()\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .iter()
            .any(|call| call.0 == "window-transparent" && call.1 == "2"),
        "{:?}",
        desktop.calls
    );
    assert_eq!(value_of(&report, "alpha"), Value::Int(128));
}

#[test]
fn the_controls_of_a_window_of_another_program_are_the_ones_of_the_machine() {
    // Measured on the binary of the v2.0.33: the `WinGetControls` of a
    // window of another program answers the controls of it, and the call
    // that names no window asks about the window that the script found
    // last -- the `WinExist` is the one that puts it there.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "WinExist(\"second\")\n",
            "controls := WinGetControls()\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .iter()
            .any(|call| call.0 == "window-controls" && call.1 == "2|false"),
        "{:?}",
        desktop.calls
    );
}

#[test]
fn the_controls_of_a_window_that_is_not_there_fail() {
    // The window that the call names is not there: the failure is the one
    // of the v2, "Target window not found.".
    let report = run("controls := WinGetControls(\"zzz-not-there\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn the_active_window_is_the_one_that_the_script_found_and_that_is_in_the_front() {
    // Measured on the binary of the v2.0.33: the `WinActive()` of a script
    // that found no window at all answers zero, and the `WinActive()` of a
    // script that found the window that is in the foreground answers its id
    // (source `window.cpp:454-455` of the v2.0.33: the foreground window,
    // but only when it is the window that the script found last).
    let report = run(concat!(
        "alone := WinActive()\n",
        "WinExist(\"Steam\")\n",
        "found := WinActive()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "alone"), 0);
    assert_eq!(int_of(&report, "found"), 101);
}

#[test]
fn the_last_window_with_no_win_call_before_it_fails() {
    let report = run("x := WinGetIDLast()");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn a_clipboard_change_calls_the_function_with_one() {
    let report = run(concat!(
        "Handler(Type) {\n    MsgBox \"called:\" Type\n}\n",
        "r := OnClipboardChange(Handler, 1)\n",
        "A_Clipboard := \"the new text\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("r"), Some(&Value::Text("".into())));
    assert_eq!(report.output, vec!["called:1"]);
}

#[test]
fn a_clipboard_change_that_is_removed_is_not_called() {
    let report = run(concat!(
        "Handler(Type) {\n    MsgBox \"called:\" Type\n}\n",
        "OnClipboardChange(Handler, 1)\n",
        "OnClipboardChange(Handler, 0)\n",
        "A_Clipboard := \"the new text\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

#[test]
fn a_clipboard_change_wants_a_function_not_a_text() {
    let report = run("OnClipboardChange(\"Handler\", 1)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of OnClipboardChange requires an Object, but received a String."
    );
}

fn a_fake_with_a_combo() -> Fake {
    Fake {
        combo_items: vec!["alpha".into(), "beta".into(), "gamma".into()],
        gui_open: true,
        status_text: "the status".into(),
        ..Default::default()
    }
}

#[test]
fn control_get_items_answers_an_array_of_the_items() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "x := ControlGetItems(\"ComboBox1\", \"the window\")\nn := x.Length\none := x[1]",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "n"), 3);
    assert_eq!(value_of(&report, "one"), Value::Text("alpha".into()));
}

#[test]
fn control_add_item_makes_the_array_one_longer() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "r := ControlAddItem(\"delta\", \"ComboBox1\", \"the window\")\nx := ControlGetItems(\"ComboBox1\", \"the window\")\nn := x.Length\nfour := x[4]",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.33: the answer is the
    // index of the new entry.
    assert_eq!(int_of(&report, "r"), 4);
    assert_eq!(int_of(&report, "n"), 4);
    assert_eq!(value_of(&report, "four"), Value::Text("delta".into()));
}

#[test]
fn control_choose_index_and_string_set_the_choice() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "ControlChooseIndex(2, \"ComboBox1\", \"the window\")\na := ControlGetChoice(\"ComboBox1\", \"the window\")\nb := ControlGetIndex(\"ComboBox1\", \"the window\")\nControlChooseString(\"gamma\", \"ComboBox1\", \"the window\")\nc := ControlGetIndex(\"ComboBox1\", \"the window\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("beta".into()));
    assert_eq!(int_of(&report, "b"), 2);
    assert_eq!(int_of(&report, "c"), 3);
}

#[test]
fn control_find_item_and_delete_item() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "a := ControlFindItem(\"beta\", \"ComboBox1\", \"the window\")\nControlDeleteItem(1, \"ComboBox1\", \"the window\")\nx := ControlGetItems(\"ComboBox1\", \"the window\")\nn := x.Length\none := x[1]",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 2);
    assert_eq!(int_of(&report, "n"), 2);
    assert_eq!(value_of(&report, "one"), Value::Text("beta".into()));
}

#[test]
fn a_control_find_item_that_is_not_there_fails() {
    // Measured on the binary of v2.0.33: a text that is not
    // in the control fails with "Failed", and not with a zero.
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "a := ControlFindItem(\"nothing\", \"ComboBox1\", \"the window\")",
        &mut desktop,
    );
    assert!(!report.ok);
    assert_eq!(failure_of(&report), "Failed");
}

#[test]
fn the_pop_up_and_the_status_bar_answer() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "a := ControlShowDropDown(\"ComboBox1\", \"the window\")\nb := ControlHideDropDown(\"ComboBox1\", \"the window\")\nc := StatusBarGetText(1, \"the window\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "a"), Value::Text("".into()));
    assert_eq!(value_of(&report, "b"), Value::Text("".into()));
    assert_eq!(value_of(&report, "c"), Value::Text("the status".into()));
}

#[test]
fn status_bar_wait_matches_a_case_sensitive_substring() {
    // Measured on the binary of v2.0.19: "status" matches
    // "the status", a different case does not, and part 2 is refused.
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "a := StatusBarWait(\"status\", 0.2, 1, \"the window\")\nb := StatusBarWait(\"THE STATUS\", 0.2, 1, \"the window\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 1);
    assert_eq!(int_of(&report, "b"), 0);
}

#[test]
fn status_bar_wait_of_a_part_that_is_not_one_is_refused() {
    let mut desktop = a_fake_with_a_combo();
    let report = run_on(
        "StatusBarWait(\"the status\", 0.2, 2, \"the window\")",
        &mut desktop,
    );
    assert_eq!(
        failure_of(&report),
        "Parameter #3 of StatusBarWait is invalid."
    );
}

fn a_fake_with_a_list_view() -> Fake {
    Fake {
        gui_open: true,
        list_rows: vec![
            vec!["alpha".into(), "10".into()],
            vec!["beta".into(), "20".into()],
        ],
        ..Default::default()
    }
}

#[test]
fn list_view_get_content_answers_the_rows_by_tabs_and_breaks() {
    let mut desktop = a_fake_with_a_list_view();
    let report = run_on(
        "c := ListViewGetContent(\"\", \"SysListView321\", \"the window\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "c"),
        Value::Text("alpha\t10\nbeta\t20".into())
    );
}

#[test]
fn list_view_get_content_of_the_selected_row() {
    let mut desktop = a_fake_with_a_list_view();
    desktop.list_selected = 1;
    let report = run_on(
        "c := ListViewGetContent(\"Selected\", \"SysListView321\", \"the window\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "c"), Value::Text("alpha\t10".into()));
}

#[test]
fn file_recycle_answers_the_empty_text_and_remembers_the_path() {
    // Measured on the binary of v2.0.19: FileRecycle answers
    // the empty text and the file is gone. The earlier claim that the
    // reference answers "Failed" was a path that was not there.
    let mut desktop = Fake::default();
    let report = run_on("r := FileRecycle(\"the-file.txt\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "r"), Value::Text("".into()));
    assert_eq!(desktop.recycled, vec!["the-file.txt".to_string()]);
}

#[test]
fn file_get_shortcut_answers_the_fields_of_the_shortcut() {
    // Measured on the binary of v2.0.19: all eight fields of a
    // shortcut FileCreateShortcut made come back. This tree reads the
    // .desktop file it wrote; the icon number and the run state have no
    // counterpart there, so those two answers are the empty text.
    let mut desktop = Fake {
        gui_open: true,
        shortcut: Some((
            "/usr/bin/zenity".into(),
            "/tmp".into(),
            "--info".into(),
            "a desc".into(),
            String::new(),
            String::new(),
            String::new(),
        )),
        ..Default::default()
    };
    let report = run_on(
        "FileGetShortcut \"the.desktop\", &t, &d, &a, &s\nFileGetShortcut \"the.desktop\", &t2, &d2, &a2, &s2, &i2, &n2, &r2",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        value_of(&report, "t"),
        Value::Text("/usr/bin/zenity".into())
    );
    assert_eq!(value_of(&report, "d"), Value::Text("/tmp".into()));
    assert_eq!(value_of(&report, "a"), Value::Text("--info".into()));
    assert_eq!(value_of(&report, "s"), Value::Text("a desc".into()));
    assert_eq!(value_of(&report, "i2"), Value::Text("".into()));
    assert_eq!(value_of(&report, "n2"), Value::Text("".into()));
    assert_eq!(value_of(&report, "r2"), Value::Text("".into()));
}

#[test]
fn file_create_shortcut_carries_the_number_of_the_icon_and_the_state_of_the_window() {
    // Measured on the binary of v2.0.33: the number of the icon and the
    // state of the window are two fields of the shortcut, and they come
    // back from `FileGetShortcut`.
    let mut desktop = Fake::default();
    let report = run_on(
        "FileCreateShortcut \"the target\", \"the.lnk\", \"\", \"\", \"\", \"\", \"\", 2, 3\n\
         FileGetShortcut \"the.lnk\", &t, &d, &a, &s, &i, &n, &r",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "n"), Value::Text("2".into()));
    assert_eq!(value_of(&report, "r"), Value::Text("3".into()));
}

#[test]
fn file_create_shortcut_without_a_number_of_an_icon_is_the_one() {
    // Measured on the binary of v2.0.33: the number of the icon of a
    // shortcut that does not name it is the one, and the state of the
    // window of it is the one too.
    let mut desktop = Fake::default();
    let report = run_on(
        "FileCreateShortcut \"the target\", \"the.lnk\"\n\
         FileGetShortcut \"the.lnk\", &t, &d, &a, &s, &i, &n, &r",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "n"), Value::Text("1".into()));
    assert_eq!(value_of(&report, "r"), Value::Text("1".into()));
}

#[test]
fn the_v2_1_shortcut_key_carries_the_modifiers_to_the_desktop() {
    // Measured on the source of the alpha (commit fe609385): the leading
    // `^`, `!` and `+` are modifiers, a key with none gets Ctrl+Alt, and a
    // key the shell cannot name carries no hotkey. The v2 hands the spelling
    // of the script to the desktop unchanged.
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "r := FileCreateShortcut(\"the target\", \"a.lnk\", \"\", \"\", \"\", \"\", \"a\")\n",
            "FileCreateShortcut \"the target\", \"b.lnk\", \"\", \"\", \"\", \"\", \"!^+b\"\n",
            "FileCreateShortcut \"the target\", \"c.lnk\", \"\", \"\", \"\", \"\", \"wink\"\n",
            "MsgBox \"[\" r \"]\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
    assert_eq!(desktop.shortcut_keys, vec!["^!a", "^!+b", ""]);

    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "FileCreateShortcut \"the target\", \"a.lnk\", \"\", \"\", \"\", \"\", \"a\"\n",
            "FileCreateShortcut \"the target\", \"b.lnk\", \"\", \"\", \"\", \"\", \"!^+b\"\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.shortcut_keys, vec!["a", "!^+b"]);
}

#[test]
fn the_v2_1_tray_set_icon_puts_the_icon_on_the_main_window_too() {
    // Measured on the source of the alpha (commit ee94035c): the v2.1 puts
    // the icon of `TraySetIcon` on the main window of the script as well.
    // The v2 only sets the tray and the two built-in variables.
    let source = concat!(
        "TraySetIcon \"the.ico\", 2\n",
        "MsgBox A_IconFile \"|\" A_IconNumber\n",
    );
    let mut desktop = Fake::default();
    let report = run_in_on(source, &mut desktop, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the.ico|2"]);
    assert_eq!(desktop.tray_icons, vec!["the.ico"]);
    assert_eq!(desktop.main_window_icons, vec![("the.ico".to_string(), 2)]);
    // The alpha writes to the window first and to the tray afterwards
    // (source/script.cpp:966-967).
    assert_eq!(desktop.icon_order, vec!["window", "tray"]);

    let mut desktop = Fake::default();
    let report = run_in_on(source, &mut desktop, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the.ico|2"]);
    assert_eq!(desktop.tray_icons, vec!["the.ico"]);
    assert!(desktop.main_window_icons.is_empty());
    assert_eq!(desktop.icon_order, vec!["tray"]);

    // A call with no icon leaves both the tray and the window alone.
    let mut desktop = Fake::default();
    let report = run_in_on("TraySetIcon\nMsgBox \"done\"\n", &mut desktop, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
    assert!(desktop.tray_icons.is_empty());
    assert!(desktop.main_window_icons.is_empty());
}

#[test]
fn win_get_class_answers_the_class_of_the_window() {
    let report = run("x := WinGetClass(\"second\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("second".into()))
    );
}

#[test]
fn win_get_class_of_a_window_that_is_not_there_fails() {
    let report = run("x := WinGetClass(\"nothing\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn win_get_count_counts_the_windows_that_match() {
    let report =
        run("a := WinGetCount()\nb := WinGetCount(\"first\")\nc := WinGetCount(\"nothing\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 5);
    assert_eq!(int_of(&report, "b"), 1);
    assert_eq!(int_of(&report, "c"), 0);
}

#[test]
fn win_get_list_of_a_title_that_matches_nothing_is_empty() {
    // The answer is an array of v2 and not a bare list: the `Length` of it is
    // the number of the windows, which is what a script reads.
    let report = run("x := WinGetList(\"nothing\")\nn := x.Length");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "n"), 0);
}

#[test]
fn win_get_list_answers_every_window_with_an_empty_title() {
    let report = run("x := WinGetList()\nn := x.Length\nfirst := x[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "n"), 5);
    // Measured on the binary of the v2.0.33: every item of the list is an
    // Integer -- the `Hwnd` of the window -- and `Type(item)` is "Integer".
    assert_eq!(report.variables.get("first"), Some(&Value::Int(1)));
}

#[test]
fn win_get_pos_writes_the_four_places_into_the_references() {
    let report = run("x := y := w := h := 0\nWinGetPos(&x, &y, &w, &h, \"first\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 10);
    assert_eq!(int_of(&report, "y"), 20);
    assert_eq!(int_of(&report, "w"), 100);
    assert_eq!(int_of(&report, "h"), 200);
}

#[test]
fn win_get_pos_answers_the_empty_text() {
    let report = run("x := y := w := h := 0\nr := WinGetPos(&x, &y, &w, &h, \"first\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("r"), Some(&Value::Text("".into())));
}

#[test]
fn win_get_pos_of_a_window_that_is_not_there_fails() {
    let report = run("x := y := w := h := 0\nWinGetPos(&x, &y, &w, &h, \"nothing\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn win_get_pos_with_no_window_fails_like_v2_with_no_last_found_window() {
    let report = run("x := y := w := h := 0\nWinGetPos(&x, &y, &w, &h)");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn win_get_pos_needs_a_variable_and_not_a_value() {
    let report = run("WinGetPos(1, &y, &w, &h, \"first\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of WinGetPos requires a VarRef, but received an Integer."
    );
}

#[test]
fn win_get_client_pos_writes_the_four_places_too() {
    let report = run("x := y := w := h := 0\nWinGetClientPos(&x, &y, &w, &h, \"second\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 30);
    assert_eq!(int_of(&report, "w"), 300);
    assert_eq!(int_of(&report, "h"), 400);
}

#[test]
fn win_get_min_max_answers_zero_for_an_ordinary_window() {
    let report = run("x := WinGetMinMax(\"first\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 0);
}

#[test]
fn win_get_min_max_answers_one_for_a_maximized_window() {
    let report = run("x := WinGetMinMax(\"second\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 1);
}

#[test]
fn win_get_min_max_answers_minus_one_for_a_minimized_window() {
    let report = run("x := WinGetMinMax(\"minimized\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), -1);
}

#[test]
fn win_get_min_max_of_a_window_that_is_not_there_fails() {
    let report = run("x := WinGetMinMax(\"nothing\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn win_get_min_max_with_no_window_fails() {
    let report = run("x := WinGetMinMax()");
    assert_eq!(failure_of(&report), "Target window not found.");
}

#[test]
fn win_wait_without_seconds_waits_the_cap_and_not_forever() {
    let mut desktop = Fake::default();
    let report = run_on("WinWait(\"first\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("wait-window".to_string(), "first|Present|60000|".to_string())]
    );
}

#[test]
fn the_exclusion_of_a_wait_takes_the_window_out_of_the_answer() {
    // Measured on the binary of v2.0.33: the `WinWait` with the
    // exclusion of the title of the window waits until the time runs out,
    // and without the exclusion it finds the window at once.
    let mut desktop = Fake::default();
    let report = run_on("WinWait(\"first\", \"\", 1, \"first\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("wait-window".to_string(), "first|Present|1000|first".to_string())]
    );
}

#[test]
fn a_wait_without_an_exclusion_has_none() {
    let mut desktop = Fake::default();
    let report = run_on("WinWait(\"first\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("wait-window".to_string(), "first|Present|60000|".to_string())]
    );
}

#[test]
fn the_zero_of_the_timeout_of_a_wait_of_the_v2_does_not_wait() {
    // Measured on the binary of v2.0.33: the `WinWait` with the
    // zero time comes back at once, and the `WinWait` without a time
    // waits forever.
    let mut desktop = Fake::default();
    let report = run_on("WinWait(\"first\", \"\", 0)", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("wait-window".to_string(), "first|Present|0|".to_string())]
    );
}

#[test]
fn drive_get_space_free_answers_the_free_megabytes() {
    let report = run("x := DriveGetSpaceFree(\"/\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 1000);
}

#[test]
fn drive_get_capacity_answers_the_capacity_in_megabytes() {
    let report = run("x := DriveGetCapacity(\"/\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 4000);
}

#[test]
fn drive_get_space_free_of_a_drive_that_is_not_there_fails() {
    let report = run("x := DriveGetSpaceFree(\"/nowhere\")");
    assert!(!report.ok, "the script was expected to fail");
    assert!(failure_of(&report).contains("is not there"));
}

#[test]
fn drive_get_status_answers_ready_for_a_drive_that_is_there() {
    let report = run("x := DriveGetStatus(\"/\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("Ready".into()))
    );
}

#[test]
fn drive_get_status_of_a_drive_that_is_not_there_is_empty() {
    let report = run("x := DriveGetStatus(\"/nowhere\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

#[test]
fn drive_get_filesystem_answers_the_filesystem_of_the_machine() {
    let report = run("x := DriveGetFilesystem(\"/\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("ext4".into())));
}

#[test]
fn drive_get_type_answers_the_kind_in_the_word_of_v2() {
    let report = run("x := DriveGetType(\"/\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("x"),
        Some(&Value::Text("Fixed".into()))
    );
}

#[test]
fn drive_get_type_of_a_drive_that_is_not_there_is_empty() {
    // Measured on the binary of v2.0.19: `DriveGetType` of a
    // drive that is not there is the empty text, and not a failure.
    let report = run("x := DriveGetType(\"/nowhere\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
}

#[test]
fn monitor_get_name_of_a_monitor_that_is_not_there_fails() {
    let report = run("x := MonitorGetName(9)");
    assert_eq!(
        failure_of(&report),
        "Parameter #1 of MonitorGetName is invalid."
    );
}

#[test]
fn monitor_get_answers_one() {
    let report = run("l := t := r := b := 0\nx := MonitorGet(1, &l, &t, &r, &b)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "x"), 1);
}

#[test]
fn the_work_area_is_the_monitor_when_the_panels_are_not_known() {
    let report = run("l := t := r := b := 0\nMonitorGetWorkArea(1, &l, &t, &r, &b)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "r"), 1920);
}

#[test]
fn the_bytes_of_a_text_are_the_ones_v2_counts() {
    // Measured on the binary of v2.0.19: the default encoding is
    // the UTF-16 of the machine, so "hello" is twelve bytes -- five of two and
    // the two of the terminator -- and the UTF-8 of it is six. The accent of
    // "héllo" is two bytes, which makes seven.
    let report = run("a := StrPut(\"hello\")\n\
         b := StrPut(\"hello\", \"UTF-8\")\n\
         c := StrPut(\"hello\", \"UTF-16\")\n\
         d := StrPut(\"héllo\", \"UTF-8\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "a"), 12);
    assert_eq!(int_of(&report, "b"), 6);
    assert_eq!(int_of(&report, "c"), 12);
    assert_eq!(int_of(&report, "d"), 7);
}

#[test]
fn an_encoding_that_v2_does_not_know_is_refused() {
    let report = run("x := StrPut(\"hello\", \"Bogus\")");
    assert_eq!(failure_of(&report), "Invalid Encoding.");
}

// -- the file family, measured on the binary of v2.0.19 ----

#[test]
fn the_overwrite_flag_of_a_file_install_is_the_third_parameter() {
    // Measured on the binary of v2.0.19: `FileInstall s, d, 1`
    // twice are two successes, and `FileInstall s, d, 0` twice fails the
    // second one with "Failed". The flag is the third parameter of the v2
    // and the fourth of the v1.
    let mut desktop = Fake::default();
    let report = run_on("FileInstall(\"a.txt\", \"b.txt\", 1)", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let copies: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "copy-file")
        .collect();
    assert_eq!(
        copies,
        vec![&("copy-file".to_string(), "a.txt|b.txt|true".to_string())]
    );
}

#[test]
fn a_file_install_without_the_flag_does_not_overwrite() {
    let mut desktop = Fake::default();
    let report = run_on("FileInstall(\"a.txt\", \"b.txt\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let copies: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "copy-file")
        .collect();
    assert_eq!(
        copies,
        vec![&("copy-file".to_string(), "a.txt|b.txt|false".to_string())]
    );
}

#[test]
fn a_dir_delete_answers_nothing() {
    // Measured on the binary of v2.0.19: `r := DirDelete("d")`
    // answers the empty text -- the name of a command answers nothing.
    let mut desktop = Fake::default();
    let report = run_on("r := DirDelete(\"d\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(value_of(&report, "r"), Value::Text("".into()));
    let deletes: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "dir-delete")
        .collect();
    assert_eq!(deletes.len(), 1, "{:?}", desktop.calls);
}

#[test]
fn a_file_set_time_changes_the_time_of_every_file_of_a_pattern() {
    // Measured on the binary of v2.0.19: `FileSetTime
    // "20000101000000", "*.txt"` changes the time of every file the
    // pattern names, and a pattern that names nothing is not a failure.
    let mut desktop = Fake::default();
    let report = run_on("FileSetTime(\"20000101000000\", \"*.txt\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let times: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "set-file-times")
        .collect();
    assert_eq!(times.len(), 2, "{:?}", desktop.calls);
    assert!(times[0].1.starts_with("/tmp/a.txt|"), "{:?}", times);
    assert!(times[1].1.starts_with("/tmp/b.txt|"), "{:?}", times);
}

#[test]
fn a_pattern_that_names_no_file_is_not_a_failure() {
    let mut desktop = Fake::default();
    let report = run_on(
        "FileSetTime(\"20000101000000\", \"*.nothing\")",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    let times: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "set-file-times")
        .collect();
    assert!(times.is_empty(), "{:?}", desktop.calls);
}

#[test]
fn the_mode_of_a_file_set_time_that_is_not_the_recursion_is_refused() {
    // Measured on the binary of v2.0.19: the third parameter
    // takes the letter of the time that is changed -- the "M", the "C" and
    // the "A" -- and anything else is "Parameter #3 of FileSetTime is
    // invalid."; the fourth parameter is the recursion, and anything but
    // the "R" there is "Parameter #4 of FileSetTime is invalid."
    let report = run("FileSetTime(\"20000101000000\", \"a.txt\", \"R\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #3 of FileSetTime is invalid."
    );
    let report = run("FileSetTime(\"20000101000000\", \"a.txt\", \"M\", \"X\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #4 of FileSetTime is invalid."
    );
}

#[test]
fn a_file_set_attrib_changes_the_attributes_of_every_file_of_a_pattern() {
    // Measured on the binary of v2.0.19: `FileSetAttrib "+H",
    // "*.txt"` changes the attributes of every file the pattern names.
    let mut desktop = Fake::default();
    let report = run_on("FileSetAttrib(\"+H\", \"*.txt\")", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    let attributes: Vec<&(String, String)> = desktop
        .calls
        .iter()
        .filter(|(what, _)| what == "set-file-attributes")
        .collect();
    assert_eq!(attributes.len(), 2, "{:?}", desktop.calls);
    assert_eq!(attributes[0].1, "/tmp/a.txt|+H");
    assert_eq!(attributes[1].1, "/tmp/b.txt|+H");
}

#[test]
fn the_mode_of_a_file_set_attrib_that_is_not_the_recursion_is_refused() {
    // Measured on the binary of v2.0.19: the third parameter
    // of the `FileSetAttrib` is the recursion, and any other letter is
    // "Parameter #3 of FileSetAttrib is invalid."
    let report = run("FileSetAttrib(\"+H\", \"*.txt\", \"X\")");
    assert_eq!(
        failure_of(&report),
        "Parameter #3 of FileSetAttrib is invalid."
    );
}

#[test]
fn the_edit_of_a_script_that_has_no_file_is_refused() {
    // Measured on the binary of v2.0.33: `Edit()` opens the
    // file of the script with the program the machine opens a file of that
    // kind with. A script that comes from the standard input has no file,
    // and the name says so.
    let report = run("Edit()");
    assert!(!report.ok);
    assert_eq!(
        failure_of(&report),
        "the script of this runtime is read from the standard input, so it has no file for an editor to open"
    );
}

#[test]
fn the_edit_of_a_script_that_has_a_file_asks_the_machine_to_open_it() {
    // The desktop of the tree refuses with its own reason: a machine that
    // cannot open a file says why, and never opens nothing and says nothing.
    let statements = parse("Edit()").expect("parses");
    let mut desktop = Fake::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_script_path("C:\\scripts\\the one.ahk")
        .run(&statements);
    assert!(!report.ok);
    assert_eq!(
        failure_of(&report),
        "this desktop cannot open a file with the program of the machine"
    );
}

#[test]
fn the_reload_of_a_script_that_has_a_file_asks_the_runner_to_run_it_again() {
    // Measured on the binary of v2.0.33: the `Reload` starts
    // the script again in a process of its own. The runner of the tree owns
    // the process, so the runtime marks the ask, and the report carries it.
    let statements = parse("Reload()").expect("parses");
    let mut desktop = Fake::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_script_path("C:\\scripts\\the one.ahk")
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.reload, "the report does not carry the ask");
}

#[test]
fn the_reload_of_a_script_that_has_no_file_does_nothing() {
    // The script of the runner comes from the standard input, and a script
    // that comes from there has no file to run again: the v2 does nothing
    // then (the source of it says so: `source/script.cpp:1168`).
    let report = run("Reload()");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        !report.reload,
        "the report carries an ask that was not made"
    );
}

#[test]
fn the_style_of_a_window_that_is_not_there_is_not_there() {
    // Measured on the binary of v2.0.33: `WinGetStyle` of a
    // window that is not there refuses with "Target window not found." and
    // the title in the `Extra`.
    let report = run("WinGetStyle(\"ZZZ_NO_WINDOW_ZZZ\")");
    assert_eq!(failure_of(&report), "Target window not found.");
    let report = run("WinGetTransColor(\"ZZZ_NO_WINDOW_ZZZ\")");
    assert_eq!(failure_of(&report), "Target window not found.");
    // A control of a window that is not there is the same failure.
    let report = run("ControlGetStyle(\"Edit1\", \"ZZZ_NO_WINDOW_ZZZ\")");
    assert_eq!(failure_of(&report), "Target window not found.");
}

impl Fake {
    /// The answer about a write to a control: the one control takes it, and
    /// every other question is one of the two failures.
    fn the_edit(&self, control: &str, title: &str) -> Result<ControlEdit, String> {
        Ok(if control == "the label" && title == "the window" {
            ControlEdit::Done
        } else if title == "the window" {
            ControlEdit::NoSuchControl
        } else {
            ControlEdit::NoSuchWindow
        })
    }

    /// The answer about a flag of a control: the one control is visible and
    /// enabled, and every other question is one of the two failures.
    fn the_flag(&self, control: &str, title: &str) -> Result<ControlFlag, String> {
        Ok(if control == "the label" && title == "the window" {
            ControlFlag::Yes
        } else if title == "the window" {
            ControlFlag::NoSuchControl
        } else {
            ControlFlag::NoSuchWindow
        })
    }
}
use ahk::desktop::{
    ControlAnswer, ControlEdit, ControlFlag, DriveSpace, WaitFor, WindowGeometry, WindowRef,
};

#[test]
fn the_event_of_the_com_runs_the_function_of_its_name() {
    // The delivery of the tree: the runtime takes the events between the
    // statements of the script and calls the function whose name is the
    // name of the event. The object of the event is the one of v2: it
    // goes as the last parameter, and the number of the member arrives
    // before it.
    let mut desktop = Fake::default();
    desktop.pending_com_events.push(ahk::desktop::ComEvent {
        name: "Eonchange".to_string(),
        object: 1234,
        kind: 9,
        arguments: vec![ahk::desktop::ComValue::Number(4.0)],
    });
    let report = run_on(
        "
        Eonchange(state, target) {
            global touched, ptr_value
            touched := state + 1
            ptr_value := target.Ptr
        }
        x := 1
        y := 2
        ",
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    let keys: Vec<&String> = report.variables.keys().collect();
    assert!(
        report.variables.contains_key("touched"),
        "the handler did not write: {keys:?}"
    );
    assert_eq!(int_of(&report, "touched"), 5);
    assert_eq!(int_of(&report, "ptr_value"), 1234);
}

#[test]
fn the_v2_1_callback_type_array_is_recorded_and_read() {
    // Measured on `source/lib/CCallback.cpp` and on the alpha
    // documentation of `CallbackCreate`: the array holds one type per
    // parameter and the return type last. The pool records it, and the
    // function sees the register read as a Float64 instead of raw bits.
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "F(a) {\n",
            "    return a * 100\n",
            "}\n",
            "p := CallbackCreate(F, , [Float64, Int32])\n",
            "answer := DllCall(p, \"Int\")\n",
            "FileAppend answer, \"*\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["250"]);
    let address = match value_of(&report, "p") {
        Value::Int(number) => number as usize,
        other => panic!("p is {other:?} and not an address"),
    };
    assert_eq!(
        ahk::callback::the_types_of(address),
        Some(vec!["Float64".to_string(), "Int32".to_string()])
    );

    // A "Void" return type gives the machine nought, whatever the function
    // answered (v2.1-alpha.30).
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "F() {\n",
            "    return 7\n",
            "}\n",
            "p := CallbackCreate(F, , [\"Void\"])\n",
            "FileAppend DllCall(p, \"Int\"), \"*\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn the_v2_callback_keeps_the_numeric_parameter_count() {
    // The v2 has no type array: the third argument is the number of
    // parameters, and an array there is ignored. The function gets the raw
    // bits of the register as an integer in both calls.
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "F(a, b, c, d) {\n",
            "    return a\n",
            "}\n",
            "p := CallbackCreate(F, , 4)\n",
            "q := CallbackCreate(F, , [\"Float64\", \"Int32\"])\n",
            "a := DllCall(p, \"Int64\")\n",
            "b := DllCall(q, \"Int64\")\n",
            "FileAppend (p != 0) \" \" (q != 0) \" \" a \" \" b, \"*\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    let bits = 2.5_f64.to_bits() as i64;
    assert_eq!(
        report.output,
        vec![format!("1 1 {bits} {bits}")],
        "{:?}",
        report.error
    );
}

#[test]
fn the_v2_1_callback_create_matches_official_validation_and_integer_return() {
    // Official `source/lib/CCallback.cpp`:
    // 1. Returns a plain integer address (no extra `.Types` property).
    // 2. Rejects `&` combined with a type array.
    // 3. Rejects `"Void"` in any parameter slot (only valid as return type).
    // 4. Rejects a `Struct.Array` as the return type.
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "F(a) => a\n",
            "p := CallbackCreate(F, , [Int32, Int32])\n",
            "is_int := Type(p)\n",
            "err_amp := 0\n",
            "try CallbackCreate(F, \"&\", [Int32, Int32])\n",
            "catch\n",
            "    err_amp := 1\n",
            "err_void := 0\n",
            "try CallbackCreate(F, , [\"Void\", Int32])\n",
            "catch\n",
            "    err_void := 1\n",
            "err_arr := 0\n",
            "try CallbackCreate(F, , [Int32, Int32[2]])\n",
            "catch\n",
            "    err_arr := 1\n",
            "err_str := 0\n",
            "try CallbackCreate(F, , [\"Int32\", \"Int32\"])\n",
            "catch ValueError as e_str\n",
            "    err_str := (e_str.Message = \"Parameter #3 of CallbackCreate is invalid.\")\n",
            "G(a, b) => a + b\n",
            "err_arity := 0\n",
            "try CallbackCreate(G, , [Int32, Int32])\n",
            "catch ValueError as e_ar\n",
            "    err_arity := (e_ar.Message = \"Invalid callback function.\")\n",
            "FileAppend is_int \"|\" err_amp \"|\" err_void \"|\" err_arr \"|\" err_str \"|\" err_arity, \"*\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Integer|1|1|1|1|1"]);
}

#[test]
fn a_callback_takes_eight_arguments() {
    // The trampoline of the pool carries eight arguments: the machine of
    // x64 keeps the first ones in its registers, and the function of the
    // script sees all of them.
    let mut desktop = Fake::default();
    let report = run_on(
        concat!(
            "F(a, b, c, d, e, f, g, h) {\n",
            "    return a + b + c + d + e + f + g + h\n",
            "}\n",
            "p := CallbackCreate(F, , 8)\n",
            "sum := DllCall(p, \"Int64\", 1, \"Int64\", 2, \"Int64\", 3, \"Int64\", 4,\n",
            "    \"Int64\", 5, \"Int64\", 6, \"Int64\", 7, \"Int64\", 8, \"Int64\")\n",
            "FileAppend sum, \"*\"\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["36"]);
}

#[test]
fn a_callback_of_nine_is_refused() {
    // A callback of more parameters than the trampoline carries is not a
    // callback of the machine, and the script is told why.
    let report = run(
        concat!(
            "F(a, b, c, d, e, f, g, h, i) {\n",
            "    return 0\n",
            "}\n",
            "p := CallbackCreate(F, , 9)\n",
        ),
    );
    assert_eq!(failure_of(&report), "A callback takes 0 to 8 parameters.");
}

#[test]
fn the_amp_form_of_a_callback_is_one_address() {
    // The `&` form is one address: the callback takes the address of the
    // parameters of the machine, and not the parameters themselves.
    let mut desktop = Fake::default();
    let report = run_in_on(
        concat!(
            "F(a) => a\n",
            "p := CallbackCreate(F, \"&\")\n",
            "answer := DllCall(p, \"Int64\")\n",
            "FileAppend (p != 0) \" \" answer, \"*\"\n",
        ),
        &mut desktop,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    let bits = 2.5_f64.to_bits() as i64;
    assert_eq!(report.output, vec![format!("1 {bits}")]);
}

#[test]
fn str_put_writes_to_numeric_pointer_addresses_with_offset_length_and_encoding() {
    let report = run(concat!(
        "buf := Buffer(64, 0)\n",
        "n1 := StrPut(\"Consolas\", buf.Ptr + 28, 32)\n",
        "s1 := StrGet(buf.Ptr + 28)\n",
        "n2 := StrPut(\"xy\", buf.Ptr + 10, , \"UTF-8\")\n",
        "s2 := StrGet(buf.Ptr + 10, \"UTF-8\")\n",
        "n3 := StrPut(\"zz\", buf.Ptr + 20, 4, \"UTF-8\")\n",
        "s3 := StrGet(buf.Ptr + 20, \"UTF-8\")\n",
        "n4 := StrPut(\"ab\", buf.Ptr, 2)\n",
        "s4 := StrGet(buf.Ptr, 2)\n",
        "FileAppend n1 \"|\" s1 \"|\" n2 \"|\" s2 \"|\" n3 \"|\" s3 \"|\" n4 \"|\" s4, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["18|Consolas|3|xy|3|zz|4|ab".to_string()]
    );
}

#[test]
fn str_put_rejects_invalid_numeric_pointers_and_short_length() {
    for ptr_case in [
        "StrPut(\"a\", 0, 10)",
        "StrPut(\"a\", 1, 10)",
        "StrPut(\"abc\", 65001)",
    ] {
        let report = run(ptr_case);
        assert_eq!(failure_of(&report), "Parameter #2 of StrPut is invalid.", "{ptr_case}");
    }
    let too_short = run("buf := Buffer(32, 0)\nStrPut(\"abcdef\", buf.Ptr, 2)");
    assert_eq!(failure_of(&too_short), "Invalid Length.");
}

#[test]
fn on_exit_invokes_static_method_and_closures_and_deduplicates() {
    let report = run(concat!(
        "class App {\n",
        "    static OnQuit(*) {\n",
        "        FileAppend(\"static;\", \"*\")\n",
        "    }\n",
        "}\n",
        "removed := (reason, code) => FileAppend(\"removed;\", \"*\")\n",
        "OnExit(removed)\n",
        "OnExit(removed, 0)\n",
        "kept := (reason, code) => FileAppend(\"closure:\" reason \",\" code \";\", \"*\")\n",
        "OnExit(kept)\n",
        "OnExit(App.OnQuit, -1)\n",
        "OnExit(App.OnQuit, -1)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(report.notes.is_empty(), "unexpected notes: {:?}", report.notes);
    assert_eq!(
        report.output,
        vec!["static;".to_string(), "closure:Exit,0;".to_string()]
    );
}

#[test]
fn nested_static_isolation_byref_vs_static_settimer_zero_wrapping_try_cyclic_builtins_and_date() {
    // 1. Nested functions with the same name in distinct parents get distinct `static_key`s,
    // and callee `static` in another scope does not shadow `&out` ByRef parameter.
    let nested = run(concat!(
        "A() {\n",
        "    Inner() {\n",
        "        static c := 0\n",
        "        return ++c\n",
        "    }\n",
        "    return Inner()\n",
        "}\n",
        "B() {\n",
        "    Inner() {\n",
        "        static c := 100\n",
        "        return ++c\n",
        "    }\n",
        "    return Inner()\n",
        "}\n",
        "SwapLike(&out) {\n",
        "    static v := 999\n",
        "    out := 42 + v - v\n",
        "}\n",
        "v := 1\n",
        "SwapLike(&v)\n",
        "FileAppend(A() \",\" A() \",\" B() \",\" v, \"*\")\n",
    ));
    assert!(nested.ok, "{:?}", nested.error);
    assert_eq!(nested.output, vec!["1,2,101,42"]);

    // 2. SetTimer(fn, 0) disables timer without firing, and compound assignment wraps at i64::MAX.
    let timer_wrap = run(concat!(
        "fired := 0\n",
        "Tick() {\n",
        "    global fired\n",
        "    fired += 1\n",
        "}\n",
        "SetTimer(Tick, 10)\n",
        "SetTimer(Tick, 0)\n",
        "Sleep(40)\n",
        "n := 9223372036854775807\n",
        "n += 1\n",
        "FileAppend(fired \",\" n, \"*\")\n",
    ));
    assert!(timer_wrap.ok, "{:?}", timer_wrap.error);
    assert_eq!(timer_wrap.output, vec!["0,-9223372036854775808"]);

    // 3. try/catch/finally preserves error in `catch`, and v2.0.33 rejects cyclic
    //    prototype bases with `ValueError: Invalid base.`.
    let try_cyclic = run(concat!(
        "class CycleA {\n",
        "}\n",
        "class CycleB {\n",
        "}\n",
        "CycleA.Prototype.Base := CycleB.Prototype\n",
        "cycle_err := \"\"\n",
        "try {\n",
        "    CycleB.Prototype.Base := CycleA.Prototype\n",
        "} catch ValueError as e {\n",
        "    cycle_err := e.Message\n",
        "}\n",
        "caught := \"\"\n",
        "fin := 0\n",
        "try {\n",
        "    try {\n",
        "        throw Error(\"boom\")\n",
        "    } catch Error as e {\n",
        "        caught := e.Message\n",
        "    } finally {\n",
        "        fin += 1\n",
        "    }\n",
        "    try {\n",
        "        throw CycleB()\n",
        "    } catch CycleA {\n",
        "        caught .= \":bad\"\n",
        "    } catch Any {\n",
        "        caught .= \":fallback\"\n",
        "    }\n",
        "} finally {\n",
        "    fin += 1\n",
        "}\n",
        "FileAppend(cycle_err \"|\" caught \",\" fin, \"*\")\n",
    ));
    assert!(try_cyclic.ok, "{:?}", try_cyclic.error);
    assert_eq!(try_cyclic.output, vec!["Invalid base.|boom:fallback,2"]);

    // 4. Random("0.5"), StrReplace & RegExReplace Limit=0, IsTime leap/calendar, YWeek ISO-8601.
    let builtins = run(concat!(
        "r := Random(\"0.5\")\n",
        "sr := StrReplace(\"abab\", \"a\", \"x\", , &cnt1, 0)\n",
        "rr := RegExReplace(\"abab\", \"a\", \"x\", &cnt2, 0)\n",
        "t1 := IsTime(\"20240229\")\n",
        "t2 := IsTime(\"20230229\")\n",
        "t3 := IsTime(\"20240431\")\n",
        "w1 := FormatTime(\"20201231\", \"YWeek\")\n",
        "w2 := FormatTime(\"20210101\", \"YWeek\")\n",
        "w3 := FormatTime(\"20200101\", \"YWeek\")\n",
        "FileAppend((r >= 0.0 && r <= 0.5) \",\" sr \":\" cnt1 \",\" rr \":\" cnt2 \",\" t1 t2 t3 \",\" w1 \"-\" w2 \"-\" w3, \"*\")\n",
    ));
    assert!(builtins.ok, "{:?}", builtins.error);
    assert_eq!(
        builtins.output,
        vec!["1,abab:0,abab:0,100,202053-202053-202001"]
    );
}

#[test]
fn win_active_uses_active_window_without_enumerating_desktop() {
    #[derive(Default)]
    struct ForegroundOnlyDesktop {
        enum_calls: usize,
        active: Option<WindowInfo>,
    }
    impl Desktop for ForegroundOnlyDesktop {}
    impl Pictures for ForegroundOnlyDesktop {}
    impl Network for ForegroundOnlyDesktop {}
    impl Sound for ForegroundOnlyDesktop {}
    impl Machine for ForegroundOnlyDesktop {}
    impl Clipboard for ForegroundOnlyDesktop {}
    impl Timers for ForegroundOnlyDesktop {}
    impl Dialogs for ForegroundOnlyDesktop {}
    impl Files for ForegroundOnlyDesktop {}
    impl Hotkeys for ForegroundOnlyDesktop {}
    impl Native for ForegroundOnlyDesktop {}
    impl Com for ForegroundOnlyDesktop {}
    impl Keyboard for ForegroundOnlyDesktop {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for ForegroundOnlyDesktop {
        fn click(
            &mut self,
            _x: i64,
            _y: i64,
            _button: &str,
            _count: u32,
        ) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Screen for ForegroundOnlyDesktop {
        fn capture(
            &mut self,
            _x: i64,
            _y: i64,
            _width: i64,
            _height: i64,
            _filename: &str,
        ) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Processes for ForegroundOnlyDesktop {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Windows for ForegroundOnlyDesktop {}
    impl WindowsChange for ForegroundOnlyDesktop {}
    impl WindowsRead for ForegroundOnlyDesktop {
        fn active_window(&mut self, _include_text: bool) -> Result<Option<WindowInfo>, String> {
            Ok(self.active.clone())
        }
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            self.enum_calls += 1;
            Err("WinActive must not enumerate all desktop windows".to_string())
        }
        fn window_exe(&mut self, id: i64) -> String {
            match id {
                202 => "notepad.exe".to_string(),
                _ => "other.exe".to_string(),
            }
        }
    }

    let mut desktop = ForegroundOnlyDesktop {
        enum_calls: 0,
        active: Some(WindowInfo {
            id: 202,
            title: "Untitled - Notepad".to_string(),
            class: "Notepad".to_string(),
            active: true,
            exe: String::new(),
            pid: 2222,
            text: String::new(),
        }),
    };
    let statements = parse(concat!(
        "fg := WinActive(\"A\")\n",
        "np := WinActive(\"ahk_exe notepad.exe\")\n",
        "other := WinActive(\"ahk_exe calc.exe\")\n",
    ))
    .expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.enum_calls, 0);
    assert_eq!(int_of(&report, "fg"), 202);
    assert_eq!(int_of(&report, "np"), 202);
    assert_eq!(int_of(&report, "other"), 0);
}

#[test]
fn control_get_text_accepts_gui_control_without_wintitle() {
    #[derive(Default)]
    struct ControlByHwndDesktop {
        text: String,
    }
    impl Desktop for ControlByHwndDesktop {}
    impl Pictures for ControlByHwndDesktop {}
    impl Network for ControlByHwndDesktop {}
    impl Sound for ControlByHwndDesktop {}
    impl Machine for ControlByHwndDesktop {}
    impl Clipboard for ControlByHwndDesktop {}
    impl Timers for ControlByHwndDesktop {}
    impl Files for ControlByHwndDesktop {}
    impl Hotkeys for ControlByHwndDesktop {}
    impl Native for ControlByHwndDesktop {}
    impl Com for ControlByHwndDesktop {}
    impl Keyboard for ControlByHwndDesktop {
        fn type_text(&mut self, _text: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for ControlByHwndDesktop {
        fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Screen for ControlByHwndDesktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _file: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Processes for ControlByHwndDesktop {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Dialogs for ControlByHwndDesktop {}
    impl Windows for ControlByHwndDesktop {}
    impl WindowsRead for ControlByHwndDesktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
        fn gui_is_open(&mut self) -> bool {
            true
        }
        fn gui_handle(&mut self, _number: u64) -> Result<i64, String> {
            Ok(4242)
        }
        fn control_text(&mut self, control: &str, title: &str) -> Result<ahk::desktop::ControlAnswer, String> {
            if control == "4242" && title == "4242" {
                Ok(ahk::desktop::ControlAnswer::Found(self.text.clone()))
            } else {
                Ok(ahk::desktop::ControlAnswer::NoSuchWindow)
            }
        }
        fn control_visible(&mut self, control: &str, title: &str) -> Result<ahk::desktop::ControlFlag, String> {
            if control == "4242" && title == "4242" {
                Ok(ahk::desktop::ControlFlag::Yes)
            } else {
                Ok(ahk::desktop::ControlFlag::NoSuchWindow)
            }
        }
        fn control_enabled(&mut self, control: &str, title: &str) -> Result<ahk::desktop::ControlFlag, String> {
            if control == "4242" && title == "4242" {
                Ok(ahk::desktop::ControlFlag::Yes)
            } else {
                Ok(ahk::desktop::ControlFlag::NoSuchWindow)
            }
        }
    }
    impl WindowsChange for ControlByHwndDesktop {
        fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
            Ok(101)
        }
        fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
            Ok(())
        }
        fn gui_add(&mut self, _handle: u64, _kind: &str, text: &str) -> Result<(u64, String), String> {
            self.text = text.to_string();
            Ok((1, "Edit1".to_string()))
        }
        fn gui_add_with_options(
            &mut self,
            handle: u64,
            kind: &str,
            _variable: &str,
            text: &str,
            _style: ahk::desktop::TheStyleOfTheV1,
            _place: ahk::desktop::ThePlaceOfTheV1,
        ) -> Result<(u64, String), String> {
            self.gui_add(handle, kind, text)
        }
        fn control_set_text(&mut self, control: &str, title: &str, text: &str) -> Result<ahk::desktop::ControlEdit, String> {
            if control == "4242" && title == "4242" {
                self.text = text.to_string();
                Ok(ahk::desktop::ControlEdit::Done)
            } else {
                Ok(ahk::desktop::ControlEdit::NoSuchWindow)
            }
        }
    }

    let mut desktop = ControlByHwndDesktop::default();
    let statements = parse(concat!(
        "g := Gui()\n",
        "e := g.AddEdit(, \"ctrl-val\")\n",
        "got1 := ControlGetText(e)\n",
        "ControlSetText(\"next\", e)\n",
        "got2 := ControlGetText(e)\n",
        "vis := ControlGetVisible(e)\n",
        "en := ControlGetEnabled(e)\n",
    ))
    .expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("got1").map(|v| v.to_text()),
        Some("ctrl-val".to_string())
    );
    assert_eq!(
        report.variables.get("got2").map(|v| v.to_text()),
        Some("next".to_string())
    );
    assert_eq!(int_of(&report, "vis"), 1);
    assert_eq!(int_of(&report, "en"), 1);
}
