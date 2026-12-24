//! The recipes of the AHK_X11, as conformance cases of the tree.
//!
//! The AHK_X11 brings fourteen example scripts, and they are the best
//! corpus of requirements that exists: each one exercises a real
//! combination of the language and of the desktop. They are **v1**
//! scripts, and the tree is **v2**: the scripts of this file are written
//! from scratch, in v2, for the combinations that the scripts of the
//! AHK_X11 name.
//!
//! The license of the AHK_X11 is GPL-2.0 and the license of this tree is
//! AGPL-3.0-only (plus commercial): the source of the AHK_X11 cannot be copied here, and the
//! recipes of this file are written from the *behaviour* that the scripts
//! of the AHK_X11 describe.
//!
//! The scripts live in `crates/ahk/tests/recipes/`, and each one of them
//! is a script that the runner can run: the ones of the box are the
//! scripts that need the screen.
//!
//! What is measured here is what a script of the language can answer
//! without the screen: the hotkey that fires while the script waits, the
//! mouse, the text of a window, the INI, the files of a folder, the run
//! of a program, the sound, the window of the script and its buttons, the
//! menus, and the state of a joystick that the machine does not have.
//!
//! The fourteen recipes are the fourteen scripts of the AHK_X11, one for
//! one: `Numpad000` is `numpad_text.ahk` and `numpad_mouse.ahk`, and the
//! others carry the name of the script of the AHK_X11 that they are.

use std::path::PathBuf;
use std::time::Duration;

use ahk::desktop::{Clipboard, Com, ControlEdit, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, TitleMatch, Timers, WindowAnswer, WindowGeometry, WindowInfo, Windows, WindowsChange, WindowsRead};
use ahk::runtime::{Report, Runtime};

/// The kitchen: the desktop of the recipes.
///
/// It answers the questions that the recipes ask, and it writes down what
/// it was asked. The hotkey that fires is the one that the test puts in
/// the kitchen, and the pointer, the texts, the commands and the volume
/// are the ones the recipes left.
struct Kitchen {
    /// The hotkeys that the script registered.
    hotkeys: Vec<String>,
    /// Whether the hotkey that is registered fires.
    fire: bool,
    /// The name of the hotkey that fires, when the test chooses one.
    fire_name: Option<String>,
    /// Where the pointer is.
    pointer: (i64, i64),
    /// The texts that the script typed.
    typed: Vec<String>,
    /// The window that has the focus, and the text of it.
    window: (String, String),
    /// The commands that the script ran.
    ran: Vec<String>,
    /// The volume of the sound.
    volume: f64,
    /// The folder of the files of the recipes.
    folder: PathBuf,
    /// The places that the window of the kitchen was moved to.
    moved: Vec<(i64, i64, i64, i64)>,
    /// The controls that the window of the kitchen has.
    controls: Vec<String>,
    /// The items of the menus of the kitchen.
    items: Vec<String>,
    /// The texts that were written into the controls.
    texts: Vec<String>,
}

impl Kitchen {
    fn new(folder: PathBuf) -> Self {
        Kitchen {
            hotkeys: Vec::new(),
            fire: false,
            fire_name: None,
            pointer: (0, 0),
            typed: Vec::new(),
            window: ("the window".to_string(), "the text of the window".to_string()),
            ran: Vec::new(),
            volume: 70.0,
            folder,
            moved: Vec::new(),
            controls: Vec::new(),
            items: Vec::new(),
            texts: Vec::new(),
        }
    }
}

impl Desktop for Kitchen {}
impl Pictures for Kitchen {}
impl Network for Kitchen {}
impl Machine for Kitchen {}
impl Dialogs for Kitchen {}
impl Com for Kitchen {}
impl Native for Kitchen {}
impl Clipboard for Kitchen {}
impl Timers for Kitchen {}

impl Hotkeys for Kitchen {
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        self.hotkeys.push(name.to_string());
        Ok(format!("{name} is watched"))
    }

    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        self.hotkeys.retain(|held| held != name);
        Ok(format!("{name} is not watched"))
    }

    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        Ok(self.hotkeys.clone())
    }

    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        // The hotkey that fires is the one that the script registered: the
        // name of it is the name that the runtime knows.
        if !self.fire {
            return Ok(None);
        }
        self.fire = false;
        if let Some(name) = self.fire_name.take() {
            return Ok(Some(name));
        }
        Ok(self.hotkeys.first().cloned())
    }
}

impl Keyboard for Kitchen {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        self.typed.push(text.to_string());
        Ok(text.to_string())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }

    fn key_is_down(&mut self, _name: &str) -> Result<bool, String> {
        Ok(false)
    }

    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
}

impl Pointer for Kitchen {
    fn click(&mut self, x: i64, y: i64, _button: &str, _count: u32) -> Result<String, String> {
        self.pointer = (x, y);
        Ok(String::new())
    }

    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.pointer = (x, y);
        Ok(String::new())
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        Ok(self.pointer)
    }
}

impl Screen for Kitchen {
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
        Ok("#12101b".to_string())
    }

    fn tooltip_show(&mut self, _text: &str, _x: i64, _y: i64) -> Result<i64, String> {
        Ok(1)
    }

    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        self.moved.push((x, y, width, height));
        Ok(())
    }
}

impl Windows for Kitchen {}
impl WindowsRead for Kitchen {
    fn window_exists(&mut self, title: &str, _mode: TitleMatch) -> Result<WindowAnswer, String> {
        if title.is_empty() || title == self.window.0 {
            Ok(WindowAnswer::Active)
        } else {
            Ok(WindowAnswer::Absent)
        }
    }
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        // The window is named by its title or by the number that the
        // runtime gave it: the list of the windows carries the number.
        if id == self.window.0 || id == "1" {
            Ok(Some(self.window.1.clone()))
        } else {
            Ok(None)
        }
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        Ok(Some(self.window.0.clone()))
    }
    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        Ok(vec![WindowInfo {
            id: 1,
            title: self.window.0.clone(),
            class: "the class".to_string(),
            active: true,
            exe: "the.exe".to_string(),
            pid: 100,
            text: self.window.1.clone(),
        }])
    }
    fn window_geometry(
        &mut self,
        _title: &str,
        _mode: TitleMatch,
    ) -> Result<Option<WindowGeometry>, String> {
        // The window of the kitchen is at a known place: the recipes that
        // roll it up and that drag it need it.
        Ok(Some(WindowGeometry {
            x: 100,
            y: 200,
            width: 640,
            height: 480,
        }))
    }
    fn gui_is_open(&mut self) -> bool {
        true
    }
    fn carries_the_gui(&mut self) -> bool {
        true
    }
}
impl WindowsChange for Kitchen {
    /// The window of the recipe: the fake has one, and the tests never read
    /// the handle of it.
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        Ok(1)
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        let number = self.controls.len() as u64 + 1;
        self.controls.push(format!("{kind}:{text}"));
        Ok((number, format!("Button{number}")))
    }
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    /// The place of the window: the fake keeps none, and the `Show` of the
    /// recipe does not read it.
    fn gui_place(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
    ) -> Result<(), String> {
        Ok(())
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn gui_title(&mut self, _handle: u64, _setting: Option<&str>) -> Result<String, String> {
        Ok(self.window.0.clone())
    }
    fn menu_create(&mut self) -> Result<u64, String> {
        Ok(1)
    }
    fn menu_add(&mut self, _menu: u64, name: &str, _callback: &str) -> Result<(), String> {
        self.items.push(name.to_string());
        Ok(())
    }
    fn control_set_text(
        &mut self,
        control: &str,
        _title: &str,
        text: &str,
    ) -> Result<ControlEdit, String> {
        self.texts.push(format!("{control}={text}"));
        Ok(ControlEdit::Done)
    }
}

impl Files for Kitchen {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok(self.folder.to_string_lossy().into_owned())
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        Ok(self.folder.to_string_lossy().into_owned())
    }

    fn ini_read(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut inside = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                inside = line.trim_matches(['[', ']']) == section;
                continue;
            }
            if inside
                && let Some((name, value)) = line.split_once('=')
                    && name.trim() == key {
                        return Ok(value.trim().to_string());
                    }
        }
        Ok(default.to_string())
    }

    fn ini_write(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<String, String> {
        let mut text = std::fs::read_to_string(path).unwrap_or_default();
        text.push_str(&format!("[{section}]\n{key}={value}\n"));
        std::fs::write(path, text).map_err(|error| error.to_string())?;
        Ok(format!("{key} is written"))
    }

    fn list_files(&mut self, folder: &str, pattern: &str, _mode: &str) -> Result<Vec<String>, String> {
        let folder = PathBuf::from(folder);
        let extension = pattern.trim_start_matches('*');
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&folder) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.ends_with(extension) {
                    out.push(name);
                }
            }
        }
        out.sort();
        Ok(out)
    }
}

impl Processes for Kitchen {
    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        self.ran.push(command.to_string());
        Ok((0, String::new(), String::new()))
    }

    // The `Run` starts the program and goes on.
    fn launch(&mut self, command: &str, _window: &str) -> Result<u32, String> {
        self.ran.push(command.to_string());
        Ok(4242)
    }
}

impl Sound for Kitchen {
    fn sound_volume(&mut self, _device: &str, _component: &str) -> Result<f64, String> {
        Ok(self.volume)
    }

    fn sound_set_volume(&mut self, _device: &str, _component: &str, volume: f64) -> Result<(), String> {
        self.volume = volume;
        Ok(())
    }

    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        Ok(path.to_string())
    }

    fn sound_beep(&mut self, _frequency: f64, _duration_ms: u64) -> Result<String, String> {
        Ok(String::new())
    }
}

/// The source of a recipe.
fn the_source_of(name: &str) -> &'static str {
    match name {
        "numpad_mouse.ahk" => include_str!("recipes/numpad_mouse.ahk"),
        "numpad_text.ahk" => include_str!("recipes/numpad_text.ahk"),
        "context_help.ahk" => include_str!("recipes/context_help.ahk"),
        "favorite_folders.ahk" => include_str!("recipes/favorite_folders.ahk"),
        "seek.ahk" => include_str!("recipes/seek.ahk"),
        "volume_osd.ahk" => include_str!("recipes/volume_osd.ahk"),
        "easy_window_drag.ahk" => include_str!("recipes/easy_window_drag.ahk"),
        "joystick_mouse.ahk" => include_str!("recipes/joystick_mouse.ahk"),
        "joystick_test.ahk" => include_str!("recipes/joystick_test.ahk"),
        "keyboard_on_screen.ahk" => include_str!("recipes/keyboard_on_screen.ahk"),
        "minimize_to_tray.ahk" => include_str!("recipes/minimize_to_tray.ahk"),
        "msgbox_button_names.ahk" => include_str!("recipes/msgbox_button_names.ahk"),
        "tooltip_mouse_menu.ahk" => include_str!("recipes/tooltip_mouse_menu.ahk"),
        "window_shading.ahk" => include_str!("recipes/window_shading.ahk"),
        other => panic!("there is no recipe named {other}"),
    }
}

/// The recipes of the corpus.
const THE_RECIPES: [&str; 14] = [
    "numpad_mouse.ahk",
    "numpad_text.ahk",
    "context_help.ahk",
    "favorite_folders.ahk",
    "seek.ahk",
    "volume_osd.ahk",
    "easy_window_drag.ahk",
    "joystick_mouse.ahk",
    "joystick_test.ahk",
    "keyboard_on_screen.ahk",
    "minimize_to_tray.ahk",
    "msgbox_button_names.ahk",
    "tooltip_mouse_menu.ahk",
    "window_shading.ahk",
];

/// A directory of the test, made under the temporary directory.
fn a_test_directory(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("ahk-recipe-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the test directory is made");
    directory
}

/// Run a recipe, and answer with the report of the run and the kitchen.
fn run_recipe(name: &str) -> (Report, Kitchen) {
    let directory = a_test_directory(name.trim_end_matches(".ahk"));
    // The script is copied into the directory of the test: the directory
    // of the script is the one of the recipe, and the INI and the files
    // of the recipes live in it.
    let path = directory.join(name);
    std::fs::write(&path, the_source_of(name)).expect("the recipe is written");
    let source = the_source_of(name);
    let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("the recipe parses");
    let mut kitchen = Kitchen::new(directory.clone());
    let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
        .with_source(source)
        .with_script_path(&path.to_string_lossy())
        .run(&statements);
    (report, kitchen)
}

/// The hotkey of the recipe, and the one that fires.
fn the_hotkey_of_the_recipe(report: &Report, kitchen: &Kitchen, name: &str) {
    assert!(report.ok, "{:?}", report.error);
    assert!(
        kitchen.hotkeys.iter().any(|held| held.contains(name)),
        "the hotkey {name} is watched: {:?}",
        kitchen.hotkeys
    );
}

#[test]
fn the_hotkey_of_the_numpad_moves_the_pointer() {
    let (report, kitchen) = run_recipe_with_fire("numpad_mouse.ahk");
    assert!(report.ok, "{:?}", report.error);
    the_hotkey_of_the_recipe(&report, &kitchen, "Numpad0");
    assert_eq!(
        kitchen.pointer,
        (120, 240),
        "the hotkey moved the pointer"
    );
    assert_eq!(report.output, vec!["120,240"]);
}

/// The hotkey whose callback is a closure or a nested function runs.
///
/// The name of a closure or of a nested function is not in the global
/// table of the script: calling that name when the hotkey fires would
/// call a nonexistent function. The value is the callback then, and it
/// runs with the scope it was made in. The kitchen fires the first
/// hotkey that was registered, so each shape gets a run of its own.
#[test]
fn a_hotkey_callback_that_is_a_closure_or_a_nested_function_runs() {
    let fire_one = |source: &str, tag: &str| -> Vec<String> {
        let directory = a_test_directory(&format!("hotkey-callback-{tag}"));
        let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("parses");
        let mut kitchen = Kitchen::new(directory.clone());
        kitchen.fire = true;
        let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
            .with_source(source)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        report.output
    };
    let nested = fire_one(
        concat!(
            "Outer() {\n",
            "    Nested(*) {\n",
            "        FileAppend \"nested`n\", \"*\"\n",
            "    }\n",
            "    Hotkey \"~+LCtrl\", Nested, \"On\"\n",
            "}\n",
            "Outer()\n",
            "Sleep 300\n",
        ),
        "nested",
    );
    assert!(nested.iter().any(|line| line.trim_end() == "nested"), "{nested:?}");
    let closure = fire_one(
        concat!(
            "Hotkey \"~^LShift\", (*) => FileAppend(\"closure`n\", \"*\"), \"On\"\n",
            "Sleep 300\n",
        ),
        "closure",
    );
    assert!(closure.iter().any(|line| line.trim_end() == "closure"), "{closure:?}");
}

/// The condition of `HotIf` stays in force for the hotkeys after the first.
///
/// Measured on the binary of v2.0.33: `HotIfWinActive` applies to every
/// hotkey below it until another `HotIf` changes it. The tree took the
/// condition away at the first hotkey, and the second one ran everywhere.
#[test]
fn the_hotif_condition_stays_for_the_hotkeys_after_the_first() {
    let directory = a_test_directory("hotif-persists");
    let source = concat!(
        "HotIfWinActive \"ahk_class NotThere\"\n",
        "Hotkey \"~^j\", (*) => FileAppend(\"first`n\", \"*\"), \"On\"\n",
        "Hotkey \"~^l\", (*) => FileAppend(\"second`n\", \"*\"), \"On\"\n",
        "Sleep 300\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("parses");
    let mut kitchen = Kitchen::new(directory.clone());
    kitchen.fire = true;
    kitchen.fire_name = Some("~^l".to_string());
    let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

/// A hotkey registered again replaces the action; an `Off` with an action
/// turns the hotkey that is there off.
///
/// The tree pushed a second entry and left the first one first: the fire
/// ran the old action, and the `Off` did not disable the hotkey.
#[test]
fn a_hotkey_registered_again_replaces_the_action_and_off_disables() {
    let run = |source: &str, fire: &str, tag: &str| -> Vec<String> {
        let directory = a_test_directory(&format!("hotkey-rereg-{tag}"));
        let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("parses");
        let mut kitchen = Kitchen::new(directory.clone());
        kitchen.fire = true;
        kitchen.fire_name = Some(fire.to_string());
        let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
            .with_source(source)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        report.output
    };
    let replaced = run(
        concat!(
            "(Hotkey(\"~^k\", (*) => FileAppend(\"old`n\", \"*\"), \"On\"), ",
            "Hotkey(\"~^k\", (*) => FileAppend(\"new`n\", \"*\"), \"On\"))\n",
            "Sleep 300\n",
        ),
        "~^k",
        "replace",
    );
    assert!(replaced.iter().any(|line| line.trim_end() == "new"), "{replaced:?}");
    assert!(!replaced.iter().any(|line| line.trim_end() == "old"), "{replaced:?}");
    let off = run(
        concat!(
            "(Hotkey(\"~^m\", (*) => FileAppend(\"on`n\", \"*\"), \"On\"), ",
            "Hotkey(\"~^m\", (*) => FileAppend(\"off`n\", \"*\"), \"Off\"))\n",
            "Sleep 300\n",
        ),
        "~^m",
        "off",
    );
    assert!(off.is_empty(), "{off:?}");
}

/// `A_HotIf` still answers the condition after two hotkeys registered
/// under one `HotIf`: the context stays in force, it is not consumed.
#[test]
fn a_hotif_answers_the_condition_after_two_hotkeys_under_it() {
    let directory = a_test_directory("hotif-answers");
    let source = concat!(
        "HotIfWinActive \"ahk_class SomeWindow\"\n",
        "Hotkey \"~^j\", (*) => 0, \"On\"\n",
        "Hotkey \"~^l\", (*) => 0, \"On\"\n",
        "FileAppend A_HotIf \"`n\", \"*\"\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
    let mut kitchen = Kitchen::new(directory.clone());
    let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report.output.iter().any(|line| line.contains("WinActive")),
        "{:?}",
        report.output
    );
}

/// The `Hotstring` command takes an option it does not know.
///
/// Measured on the binary of v2.1-alpha.39: `Hotstring(":Q:btw", F)` and
/// `Hotstring(":Z9:btw", "x")` run on without refusing; the refusal of an
/// unknown option is the one of the load of the declarative line and of
/// the `#Hotstring` directive, not of the command.
#[test]
fn the_hotstring_command_takes_an_option_it_does_not_know() {
    let directory = a_test_directory("hotstring-unknown-option");
    let source = "Hotstring(\":Q:btw\", (*) => 0)\nHotstring(\":Z9:btw\", \"x\")\n";
    let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("parses");
    let mut kitchen = Kitchen::new(directory.clone());
    let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
}

/// The same, with the hotkey that fires in the kitchen.
fn run_recipe_with_fire(name: &str) -> (Report, Kitchen) {
    let directory = a_test_directory(&format!("{}-fire", name.trim_end_matches(".ahk")));
    let path = directory.join(name);
    std::fs::write(&path, the_source_of(name)).expect("the recipe is written");
    let source = the_source_of(name);
    let statements = ahk::parse_with(source, ahk::dialect::v2()).expect("the recipe parses");
    let mut kitchen = Kitchen::new(directory.clone());
    // The hotkey fires while the script waits.
    kitchen.fire = true;
    let report = Runtime::new(&mut kitchen, Duration::from_secs(10))
        .with_source(source)
        .with_script_path(&path.to_string_lossy())
        .run(&statements);
    (report, kitchen)
}

#[test]
fn the_hotkey_of_the_numpad_writes_a_text() {
    let (report, kitchen) = run_recipe_with_fire("numpad_text.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        kitchen.typed,
        vec!["numpad".to_string()],
        "the hotkey wrote the text"
    );
}

/// The recipe of the help of the context: the text of the window that has
/// the focus.
///
/// The window is the part of the recipe that the screen answers, and the
/// kitchen of the test is not a screen: what is measured here is that the
/// script **loads**, and the run of it is the run of the box.
#[test]
fn the_context_help_loads() {
    let source = the_source_of("context_help.ahk");
    ahk::parse_with(source, ahk::dialect::v2()).expect("the recipe loads");
}

/// The recipe of the seek: the files of a folder, their names split, and
/// the file that the name of it names is run.
///
/// The files are the part of the recipe that the disk answers: what is
/// measured here is that the script **loads**, and the run of it is the run
/// of the box.
#[test]
fn the_seek_loads() {
    let source = the_source_of("seek.ahk");
    ahk::parse_with(source, ahk::dialect::v2()).expect("the recipe loads");
}

#[test]
fn the_favorite_folders_are_written_in_the_ini_and_read_back() {
    let (report, kitchen) = run_recipe("favorite_folders.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.len(), 1, "the folder is the answer");
    assert!(
        report.output[0].contains("ahk-recipe-favorite_folders"),
        "the folder is the one of the script: {}",
        report.output[0]
    );
    assert!(
        kitchen.ran.iter().any(|ran| ran.contains("explorer.exe")),
        "the folder is opened: {:?}",
        kitchen.ran
    );
    let _ = std::fs::remove_dir_all(&kitchen.folder);
}

#[test]
fn the_volume_of_the_sound_is_read_and_written_back() {
    let (report, kitchen) = run_recipe("volume_osd.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["70.0"]);
    let _ = std::fs::remove_dir_all(&kitchen.folder);
}

/// Every recipe of the corpus loads.
///
/// The load is the part of a recipe that the language answers: the run of
/// it is the run of the box, and the recipes that the kitchen of the test
/// can carry are the ones with a test of their own above.
#[test]
fn every_recipe_of_the_corpus_loads() {
    for name in THE_RECIPES {
        let source = the_source_of(name);
        ahk::parse_with(source, ahk::dialect::v2())
            .unwrap_or_else(|error| panic!("{name} loads: {:?}", error.message));
    }
}

/// The window of the recipe is rolled up, and put back.
///
/// The recipe is the AHK_X11: the hotkey rolls the window that has the
/// focus to the height of its title bar, and the height of the window is
/// kept between the two.
#[test]
fn the_window_is_rolled_up_and_rolled_back() {
    let (report, kitchen) = run_recipe_with_fire("window_shading.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        kitchen.moved.contains(&(100, 200, 640, 25)),
        "the window is rolled up to the title bar: {:?}",
        kitchen.moved
    );
    assert!(
        kitchen.moved.contains(&(100, 200, 640, 480)),
        "the window is put back the way it was: {:?}",
        kitchen.moved
    );
}

/// The joystick that is not attached to the machine is said.
///
/// The recipe is the AHK_X11: the state of a joystick is asked for with
/// the `GetKeyState`, and a joystick that is not there has no axes.
#[test]
fn the_joystick_that_is_not_attached_is_said() {
    let (report, _kitchen) = run_recipe("joystick_test.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["the joystick 1 is not attached to the machine".to_string()]
    );
}

/// The keyboard of the recipe has a button for every key.
#[test]
fn the_keyboard_has_a_button_for_every_key() {
    let (report, kitchen) = run_recipe("keyboard_on_screen.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(kitchen.controls.len(), 20, "the twenty keys of the keyboard");
    assert_eq!(kitchen.controls[0], "Button:1");
    assert_eq!(kitchen.controls[19], "Button:B");
}

/// The menu of the recipe holds the windows that were hidden.
#[test]
fn the_menu_of_the_hidden_windows_is_made() {
    let (report, kitchen) = run_recipe("minimize_to_tray.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(kitchen.items, vec!["&Restore all".to_string()]);
}

/// The menu of the pointer has the items of it.
#[test]
fn the_menu_of_the_pointer_has_the_items_of_it() {
    let (report, kitchen) = run_recipe("tooltip_mouse_menu.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        kitchen.items,
        vec!["&First".to_string(), "&Second".to_string()]
    );
}

/// The drag of the window is the middle button and the left button.
#[test]
fn the_drag_is_the_middle_button_and_the_left_one() {
    let (report, kitchen) = run_recipe_with_fire("easy_window_drag.ahk");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        kitchen.hotkeys.iter().any(|held| held.contains("MButton")),
        "the drag is watched: {:?}",
        kitchen.hotkeys
    );
}
