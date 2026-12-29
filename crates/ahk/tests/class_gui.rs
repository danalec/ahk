//! The classes of the windows, against a fake desktop.
//!
//! A window is a Windows window, and this desktop is a Wayland session
//! without one. So what a script gets here is the object and the reason:
//! the object is made, and every name of it says why it cannot work.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::parse;
use ahk::runtime::{Report, Runtime, Value};
use std::collections::BTreeMap;
use std::time::Duration;

/// A desktop that records what it was asked to do.
///
/// The classes of the windows ask it nothing: a window is a Windows
/// window, and this desktop is a Wayland session without one. The fake is
/// here because `Desktop` is the sum of the twelve capabilities, and the
/// runtime wants all of them.
#[derive(Debug, Default)]
struct Fake;

/// Run a script, and give the report back.
fn run(source: &str) -> Report {
    let mut desktop = Fake;
    let statements = parse(source).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements)
}

/// The class of the object a variable holds.
fn class_of(report: &Report, name: &str) -> String {
    let Some(Value::Object(object)) = report.variables.get(name) else {
        panic!("{name} holds no object");
    };
    object.borrow().class.clone()
}

/// The message the report carries.
fn error_of(report: &Report) -> String {
    report.error.clone().unwrap_or_default()
}

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {}

impl Clipboard for Fake {}

impl Timers for Fake {}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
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
        Ok(String::new())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Windows for Fake {}
impl WindowsRead for Fake {
}
impl WindowsChange for Fake {
}

impl Native for Fake {}
impl Com for Fake {}

#[test]
fn a_gui_is_made() {
    // Measured on the binary of v2.0.19: the name of a class
    // is a name of the script, and the variable may not have it: the case
    // of the name does not count.
    let report = run("window := Gui()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(class_of(&report, "window"), "gui");
}

#[test]
fn a_gui_that_shows_itself_says_why_it_cannot() {
    let report = run("window := Gui()\nwindow.Show()");
    assert!(!report.ok);
    assert_eq!(
        error_of(&report),
        "Gui cannot show the window: a window is a Windows window, and this desktop does not make one."
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_menu_is_made() {
    let report = run("bar := Menu()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(class_of(&report, "bar"), "menu");
}

#[test]
fn a_menu_that_adds_an_item_says_why_it_cannot() {
    let report = run("bar := Menu()\nbar.Add(\"File\")");
    assert!(!report.ok);
    let error = error_of(&report);
    assert!(
        error.contains("Menu cannot add an item to the menu bar"),
        "{error}"
    );
    assert!(error.contains("this desktop does not make one"), "{error}");
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_property_of_a_gui_says_why_it_cannot() {
    let report = run("window := Gui()\ntitle := window.Title");
    assert!(!report.ok);
    let error = error_of(&report);
    assert!(
        error.contains("Gui cannot read or set the title of the window"),
        "{error}"
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_property_of_a_gui_that_is_written_says_why_it_cannot() {
    let report = run("window := Gui()\nwindow.Title := \"the window\"");
    assert!(!report.ok);
    let error = error_of(&report);
    assert!(
        error.contains("Gui cannot read or set the title of the window"),
        "{error}"
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_name_that_is_not_in_the_table_is_not_a_method() {
    let report = run("window := Gui()\nwindow.Focus()");
    assert!(!report.ok);
    assert_eq!(
        error_of(&report),
        "This value of type \"Gui\" has no method named \"Focus\"."
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_name_that_is_not_in_the_table_is_not_a_property() {
    let report = run("window := Gui()\nvalue := window.Nonsense");
    assert!(!report.ok);
    assert_eq!(
        error_of(&report),
        "This value of type \"Gui\" has no property named \"Nonsense\"."
    );
}

#[test]
fn the_events_of_a_gui_are_an_object() {
    // Measured on the binary of v2.0.19: the third argument
    // of the constructor is the object that receives the events, and v2
    // checks it before the options.
    let report = run(
        "try {\n    x := Gui(0, \"the title\", 5)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Parameter #4 of Gui.Prototype.__New requires an Object, but received an Integer. | Gui.Prototype.__New | 5"
        ]
    );
}

#[test]
fn the_options_of_a_gui_are_read() {
    // Measured on the binary of v2.0.19: the options are the
    // words of the text, and the name of one is written in full and it does
    // not know the case.
    for options in [
        "AlwaysOnTop",
        "Border",
        "Caption",
        "Disabled",
        "DPIScale",
        "E",
        "LastFound",
        "MaximizeBox",
        "MinimizeBox",
        "MinSize",
        "MaxSize",
        "OwnDialogs",
        "Resize",
        "SysMenu",
        "Theme",
        "ToolWindow",
        "+Resize",
        "-Caption",
        "E0",
        "MinSize100x200",
        "0",
        "12",
        "0x10",
        "caption",
        "+Resize -Caption",
        "+Resize  -Caption",
    ] {
        let report = run(&format!("window := Gui(\"{options}\")"));
        assert!(report.ok, "{options}: {:?}", report.error);
    }
}

#[test]
fn an_option_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.19: the word that is
    // refused is the word without its sign.
    for (options, name) in [
        ("Nonsense", "Nonsense"),
        ("+Nonsense", "Nonsense"),
        ("-Nonsense", "Nonsense"),
        ("W", "W"),
        ("Always", "Always"),
        ("Ex", "Ex"),
        ("12x34", "12x34"),
    ] {
        let report = run(&format!(
            "try {{\n    window := Gui(\"{options}\")\n}} catch Any as e {{\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}}"
        ));
        assert!(report.ok, "{options}: {:?}", report.error);
        assert_eq!(
            report.output,
            vec![format!("Invalid option. | Gui.Prototype.__New | {name}")],
            "{options}"
        );
    }
}

#[test]
fn the_owner_of_a_window_says_why_it_cannot() {
    // Measured on the binary of v2.0.33: a bare `Owner` carries no owner and
    // the window is made; an owner or a parent that names a window of the
    // machine is resolved, and the one that is not a window is "Invalid or
    // nonexistent owner or parent window."
    let report = run("window := Gui(\"Owner\")");
    assert!(report.ok, "{:?}", report.error);
    for option in ["Parent", "Owner123"] {
        let report = run(&format!("window := Gui(\"{option}\")"));
        assert!(!report.ok, "{option}");
        let error = error_of(&report);
        assert!(
            error.contains("Invalid or nonexistent owner or parent window."),
            "{error}"
        );
    }
}

#[test]
fn the_options_of_a_gui_are_a_text() {
    let report = run(
        "try {\n    x := Gui(1.5)\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Invalid option. | Gui.Prototype.__New | 1.5"]
    );
}

// -- the classes of the controls of a window ---------------------------------

/// The classes of the controls of a window.
///
/// Measured on the binary of v2.0.33: the class of a
/// control is a nested class of the class `Gui`, and a script reads each
/// one of them as a class: `Type(Gui.Control)` answers "Class" on the
/// binary of the v2.0.19 and on the binary of the v2.0.33, alike.
///
/// The classes are the twenty-five of them, and the `Gui.Menu` is not one
/// of them: the binaries refuse the name too.
const THE_CLASSES_OF_THE_CONTROLS: [&str; 25] = [
    "Gui.ActiveX",
    "Gui.Button",
    "Gui.CheckBox",
    "Gui.ComboBox",
    "Gui.Control",
    "Gui.Custom",
    "Gui.DDL",
    "Gui.DateTime",
    "Gui.Edit",
    "Gui.GroupBox",
    "Gui.Hotkey",
    "Gui.Link",
    "Gui.List",
    "Gui.ListBox",
    "Gui.ListView",
    "Gui.MonthCal",
    "Gui.Pic",
    "Gui.Progress",
    "Gui.Radio",
    "Gui.Slider",
    "Gui.StatusBar",
    "Gui.Tab",
    "Gui.Text",
    "Gui.TreeView",
    "Gui.UpDown",
];

#[test]
fn the_class_of_a_control_is_a_class() {
    for name in THE_CLASSES_OF_THE_CONTROLS {
        let report = run(&format!("MsgBox Type({name})"));
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(report.output, vec!["Class"], "{name}");
    }
}

#[test]
fn the_class_of_a_control_is_a_member_of_the_class_of_the_window() {
    for name in THE_CLASSES_OF_THE_CONTROLS {
        let member = name.strip_prefix("Gui.").unwrap_or(name);
        let report = run(&format!("MsgBox Gui.HasProp(\"{member}\")"));
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(report.output, vec!["1"], "{name}");
    }
}

#[test]
fn the_class_value_of_the_window_owns_the_classes_of_the_controls() {
    let report = run("for p in Gui.OwnProps()\n    MsgBox p");
    assert!(report.ok, "{:?}", report.error);
    for name in THE_CLASSES_OF_THE_CONTROLS {
        let member = name.strip_prefix("Gui.").unwrap_or(name);
        assert!(
            report.output.iter().any(|line| line == member),
            "{member} is not an own property of the class of the window"
        );
    }
}

#[test]
fn the_prototype_of_a_class_of_a_control_owns_its_members() {
    // Measured on the binary of v2.0.33: the class of a
    // control owns nineteen names, and the `Add`, the `Choose` and the
    // `Delete` are not among them -- they are the names of the class of a
    // list of items, the `Gui.List`.
    let report = run("for p in Gui.Control.Prototype.OwnProps()\n    MsgBox p");
    assert!(report.ok, "{:?}", report.error);
    for name in [
        "ClassNN",
        "Enabled",
        "Focus",
        "Focused",
        "GetPos",
        "Gui",
        "Hwnd",
        "Move",
        "Name",
        "OnCommand",
        "OnEvent",
        "OnNotify",
        "Opt",
        "Redraw",
        "SetFont",
        "Text",
        "Type",
        "Value",
        "Visible",
    ] {
        assert!(
            report.output.iter().any(|line| line == name),
            "{name} is not an own property of the prototype"
        );
    }
    for name in ["Add", "Choose", "Delete"] {
        assert!(
            !report.output.iter().any(|line| line == name),
            "{name} is not a member of the class of a control"
        );
    }
}

#[test]
fn a_class_of_a_control_derives_from_its_base() {
    // Measured on the binary of v2.0.33: the `Gui.ListBox`,
    // the `Gui.ComboBox`, the `Gui.DDL` and the `Gui.Tab` derive from the
    // `Gui.List`, and the `Gui.List` and the rest derive from the
    // `Gui.Control`.
    for (name, base) in [
        ("Gui.Control", "Object"),
        ("Gui.List", "Gui.Control"),
        ("Gui.ListBox", "Gui.List"),
        ("Gui.ComboBox", "Gui.List"),
        ("Gui.DDL", "Gui.List"),
        ("Gui.Tab", "Gui.List"),
        ("Gui.ListView", "Gui.Control"),
        ("Gui.TreeView", "Gui.Control"),
        ("Gui.StatusBar", "Gui.Control"),
        ("Gui.DateTime", "Gui.Control"),
        ("Gui.Button", "Gui.Control"),
    ] {
        let report = run(&format!(
            "MsgBox ObjGetBase({name}.Prototype).__Class"
        ));
        assert!(report.ok, "{name}: {:?}", report.error);
        assert_eq!(report.output, vec![base], "{name}");
    }
}

#[test]
fn a_class_of_a_control_inherits_the_members_of_its_base() {
    // Measured on the binary of v2.0.33: the prototype of a
    // class owns the members of it and the ones of its base.
    let report = run(
        "MsgBox Gui.ListBox.Prototype.HasMethod(\"Focus\") \" \" \
         Gui.ListBox.Prototype.HasProp(\"ClassNN\") \" \" \
         Gui.List.Prototype.HasMethod(\"Choose\") \" \" \
         Gui.Control.Prototype.HasMethod(\"Add\")",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 1 1 0"]);
}

#[test]
fn the_call_of_a_class_of_a_control_is_refused() {
    // Measured on the binary of v2.0.33: the call of a
    // class that v2 does not make is refused with "Invalid base.", the way
    // the call of the `File` and of the `Func` is refused.
    let report = run(
        "try {\n    Gui.Control()\n} catch Any as e {\n    MsgBox e.Message \" | \" Type(e)\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Invalid base. | ValueError"]);
}

#[test]
fn a_class_of_a_control_is_not_a_class_that_a_script_makes() {
    // Measured on the binary of v2.0.33: the classes of the
    // controls of a window are classes of the runtime, and a script may
    // name one of them as the base of a class of its own.
    let report = run("class A extends Gui.Control {\n}\nMsgBox Type(A)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Class"]);
}

/// A desktop that makes the windows of the script.
///
/// The classes of the windows ask it the parts of them that the tree
/// does not carry, and the refusal says that the tree is the one that
/// does not carry them.
#[derive(Debug)]
struct WithWindows {
    /// The text the one control of the fake carries.
    value: String,
    /// The number of the last control that was made.
    controls: u64,
    /// The items of each list-shaped control, by the number of it.
    items: BTreeMap<u64, Vec<String>>,
    /// The item that is chosen in each list-shaped control.
    choice: BTreeMap<u64, i64>,
    /// Counter of created menus and list of released menu IDs.
    next_menu_id: u64,
    released_menus: Vec<u64>,
}

impl Default for WithWindows {
    fn default() -> Self {
        Self {
            value: "Press".to_string(),
            controls: 0,
            items: BTreeMap::new(),
            choice: BTreeMap::new(),
            next_menu_id: 0,
            released_menus: Vec::new(),
        }
    }
}

impl Desktop for WithWindows {}
impl Pictures for WithWindows {}
impl Network for WithWindows {}
impl Sound for WithWindows {}
impl Machine for WithWindows {}
impl Dialogs for WithWindows {}
impl Files for WithWindows {
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        match path {
            "notes.txt" => Ok(b"first line\nsecond line\n".to_vec()),
            _ => Err(format!("no file named {path}")),
        }
    }
}
impl Clipboard for WithWindows {}
impl Timers for WithWindows {}
impl Hotkeys for WithWindows {}
impl Native for WithWindows {}
impl Com for WithWindows {}

impl Keyboard for WithWindows {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for WithWindows {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Screen for WithWindows {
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

impl Processes for WithWindows {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Windows for WithWindows {}
impl WindowsRead for WithWindows {
    fn carries_the_gui(&mut self) -> bool {
        true
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        Ok(menu as i64)
    }
    fn menu_is_checked(&mut self, _menu: u64, _name: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn menu_is_enabled(&mut self, _menu: u64, _name: &str) -> Result<bool, String> {
        Ok(true)
    }
    fn gui_is_open(&mut self) -> bool {
        true
    }
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        Ok(self.items.get(&number).cloned().unwrap_or_default())
    }
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        Ok(self.choice.get(&number).copied().unwrap_or(0))
    }
    fn gui_control_pos(&mut self, _number: u64) -> Result<(i64, i64, i64, i64), String> {
        Ok((10, 20, 300, 400))
    }
    fn gui_focused(&mut self) -> Result<String, String> {
        Ok("Edit1".to_string())
    }
    fn window_geometry(
        &mut self,
        _title: &str,
        _mode: ahk::desktop::TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        Ok(Some(ahk::desktop::WindowGeometry {
            x: 50,
            y: 60,
            width: 800,
            height: 600,
        }))
    }
}
impl WindowsChange for WithWindows {
    fn menu_create(&mut self) -> Result<u64, String> {
        self.next_menu_id += 1;
        Ok(self.next_menu_id)
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        self.released_menus.push(menu);
        Ok(())
    }
    fn menu_attach(&mut self, _menu: u64) -> Result<(), String> {
        Ok(())
    }
    fn menu_set_submenu(&mut self, _menu: u64, _name: &str, _submenu: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn menu_add(&mut self, _menu: u64, _name: &str, _callback: &str) -> Result<(), String> {
        Ok(())
    }
    fn menu_show(&mut self, _menu: u64) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn menu_check(&mut self, _menu: u64, _name: &str, _on: bool) -> Result<(), String> {
        Ok(())
    }
    fn menu_enable(&mut self, _menu: u64, _name: &str, _on: bool) -> Result<(), String> {
        Ok(())
    }
    /// The window of the script: the fake has one, and every `Gui()` of the
    /// cases is that one. The handle is the number of the window, which the
    /// cases never read.
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        Ok(1)
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.controls += 1;
        let number = self.controls;
        if matches!(
            kind.to_lowercase().as_str(),
            "listbox" | "combobox" | "ddl" | "tab" | "tab2" | "tab3"
        ) {
            let items: Vec<String> = text.split('|').map(|item| item.to_string()).collect();
            self.items.insert(number, items);
        }
        Ok((number, format!("{kind}{number}")))
    }
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        self.choice.insert(number, index);
        Ok(())
    }
    fn gui_value(&mut self, _number: u64, setting: Option<&str>) -> Result<String, String> {
        if let Some(text) = setting {
            self.value = text.to_string();
        }
        Ok(self.value.clone())
    }
    fn gui_focus(&mut self, _number: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_size(&mut self, _number: u64, _width: i64, _height: i64) -> Result<(), String> {
        Ok(())
    }
    fn gui_place(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
    ) -> Result<(), String> {
        Ok(())
    }
    fn gui_option(&mut self, _name: &str, _on: bool) -> Result<(), String> {
        Ok(())
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        self.items.entry(number).or_default().push(text.to_string());
        Ok(())
    }
    fn gui_combo_select(&mut self, _number: u64, _wanted: &str, _by_text: bool) -> Result<i64, String> {
        Ok(1)
    }
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        if let Some(items) = self.items.get_mut(&number) {
            if let Ok(pos) = index.parse::<usize>()
                && pos >= 1
                && pos <= items.len()
            {
                items.remove(pos - 1);
            } else if index.is_empty() {
                items.clear();
            }
        }
        Ok(())
    }
}

/// Run a script against the desktop that makes the windows.
fn run_with_windows(source: &str) -> Report {
    let mut desktop = WithWindows::default();
    let statements = parse(source).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements)
}

/// The same, speaking the dialect the caller names.
fn run_in_with_windows(source: &str, dialect: &'static dyn ahk::dialect::Dialect) -> Report {
    let mut desktop = WithWindows::default();
    let statements = ahk::parse_with(source, dialect).expect("parses");
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

#[test]
fn the_v2_1_chooses_a_list_item_and_a_tab_with_ascii_only_case() {
    // The alpha.8: `Text`, `Choose` and `UseTab` compare without regard to
    // the case of ASCII only. "Ä" and "ä" are different items in the v2.1,
    // and the same item in the v2, where the locale folds them.
    let script = concat!(
        "g := Gui()\n",
        "l := g.Add(\"ListBox\", , [\"Ä\", \"ä\", \"one\"])\n",
        "l.Text := \"ä\"\n",
        "a := l.Text\n",
        "l.Choose(\"ä\", true)\n",
        "b := l.Text\n",
        "l.Choose(\"one\")\n",
        "c := l.Text\n",
        "t := g.Add(\"Tab3\", , [\"TabÄ\", \"Tabä\"])\n",
        "t.Choose(\"Tabä\", true)\n",
        "d := t.Text\n",
        "t.Choose(\"Tab\")\n",
        "e := t.Text\n",
        "t.UseTab(\"Tabä\", true)\n",
        "t.UseTab()\n",
        "FileAppend(a \"|\" b \"|\" c \"|\" d \"|\" e \"|\" t.Text, \"*\")\n",
    );
    let report = run_in_with_windows(script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ä|ä|one|Tabä|TabÄ|TabÄ"]);

    let report = run_with_windows(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Ä|Ä|one|TabÄ|TabÄ|TabÄ"]);
}

#[test]
fn the_v2_1_registers_a_message_handler_and_a_cue_on_a_control() {
    // Measured on the notes of v2.1-alpha: `OnMessage` gives the window or
    // the control a message handler, `SetCue` gives an Edit or a ComboBox
    // control a hint, and `FontHandle` answers the font of the window. The
    // desktop of the test makes a window but has no message pump, so the
    // handlers are accepted and the other answers are nought.
    let report = run_in_with_windows(
        concat!(
            "g := Gui()\n",
            "e := g.Add(\"Edit\")\n",
            "c := g.Add(\"ComboBox\")\n",
            "r := g.OnMessage(0x10, (*) => 1)\n",
            "s := e.OnMessage(0x10, (*) => 1)\n",
            "t := c.OnMessage(0x10, (*) => 1)\n",
            "u := e.SetCue(\"hint\")\n",
            "v := c.SetCue(\"combo hint\")\n",
            "FileAppend(r \",\" s \",\" t \",\" u \",\" v \",\" g.FontHandle, \"*\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec![",,,0,0,0"]);

    // The v2 has none of these members.
    for source in [
        "g := Gui()\nr := g.OnMessage(0x10, (*) => 1)\n",
        "g := Gui()\ne := g.Add(\"Edit\")\nr := e.OnMessage(0x10, (*) => 1)\n",
        "g := Gui()\ne := g.Add(\"Edit\")\nr := e.SetCue(\"hint\")\n",
    ] {
        let report = run_with_windows(source);
        assert!(!report.ok, "{source}");
    }

    // The cue belongs to the Edit and to the ComboBox: neither the window
    // nor a button carries it in the v2.1.
    for source in [
        "g := Gui()\ne := g.Add(\"Edit\")\nr := g.SetCue(\"Edit1\", \"hint\")\n",
        "g := Gui()\nb := g.Add(\"Button\")\nr := b.SetCue(\"hint\")\n",
    ] {
        let report = run_in_with_windows(source, ahk::dialect::v2_1());
        assert!(!report.ok, "{source}");
    }
}

#[test]
fn the_v2_1_reads_the_filename_option_of_an_edit_control() {
    // The v2.1 names a file in the options of an Edit control; the tree
    // reads it through the desktop and puts the text in the control, where
    // `Value` answers it. The fake carries one file with two lines.
    for option in ["Filename(notes.txt)", "Filename=notes.txt", "filename(notes.txt) vNotes"] {
        let source = format!(
            "g := Gui()\ne := g.Add(\"Edit\", \"{option}\")\nFileAppend(e.Value, \"*\")\n"
        );
        let report = run_in_with_windows(&source, ahk::dialect::v2_1());
        assert!(report.ok, "{option}: {:?}", report.error);
        assert_eq!(report.output, vec!["first line\nsecond line\n"], "{option}");
    }

    // The v2 leaves the options of a control alone: the file is not read
    // and the value the desktop carries is the one it had before.
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "e := g.Add(\"Edit\", \"Filename(notes.txt)\")\n",
        "FileAppend(e.Value, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Press"]);
}

#[test]
fn the_v2_1_accepts_the_rtl_and_wait_options_of_a_menu() {
    // Measured on the notes of v2.1-alpha: an item may be written from
    // right to left, and `Show` may wait for the menu to close; omitting the
    // callback in `Menu.Add("Item", , "RTL")` raises ValueError on official v2.1.
    let report = run_in_with_windows(
        concat!(
            "m := Menu()\n",
            "m.Add(\"Item\", (*) => 0, \"RTL\")\n",
            "FileAppend(m.Show(\"Wait\"), \"*\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_v2_1_toggles_answer_the_new_state_of_a_menu_item() {
    // Measured on the notes of v2.1-alpha: `ToggleCheck` and `ToggleEnable`
    // answer the state they set. The desktop of the test starts each item
    // unchecked and enabled, so the two toggles answer zero and one.
    let report = run_in_with_windows(
        concat!(
            "m := Menu()\n",
            "m.Add(\"Item\", (*) => 0)\n",
            "FileAppend(m.ToggleCheck(\"Item\") \",\" m.ToggleEnable(\"Item\"), \"*\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1,0"]);
}

/// The name of a control is the name of the script.
///
/// Measured on the binary of v2.0.33: the `Name` of a control that was
/// just made is the empty text, and the write of it renames the control.
#[test]
fn the_name_of_a_control_is_the_name_of_the_script() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "ctrl := g.Add(\"Button\", , \"Press\")\n",
        "before := ctrl.Name\n",
        "ctrl.Name := \"MyButton\"\n",
        "FileAppend(before \"|\" ctrl.Name, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["|MyButton".to_string()]);
}

/// The refusal of a part of the window that the tree does not carry says
/// that the tree is the one that does not carry it.
///
/// The desktop that makes the windows of the script is asked for the
/// parts of them that the tree does not carry, and the reason names the
/// tree and not the host.
#[test]
fn the_refusal_of_a_part_of_the_window_that_is_not_carried_says_so() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "g.Flash()\n",
    ));
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    assert!(
        error.contains("this tree does not carry that part of the window yet"),
        "{error}"
    );
}

#[test]
fn gui_margins_name_hwnd_setfont_and_onevent_work_when_desktop_carries_gui() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "d := g.MarginX \"|\" g.MarginY \"|\" g.Name\n",
        "g.MarginX := 0\n",
        "g.MarginY := 15\n",
        "g.Name := \"MainWin\"\n",
        "g.SetFont(\"s9\", \"Segoe UI\")\n",
        "g.OnEvent(\"Close\", (*) => 0)\n",
        "btn := g.AddButton(\"w100\", \"OK\")\n",
        "btn.OnEvent(\"Click\", (*) => 0)\n",
        "btn.SetFont(\"s10\")\n",
        "FileAppend(d \"|\" g.MarginX \"|\" g.MarginY \"|\" g.Name \"|\" (g.Hwnd > 0) \"|\" (btn.Gui = g), \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10|6||0|15|MainWin|1|1".to_string()]);
}

#[test]
fn gui_onevent_rejects_unknown_event_names() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "g.OnEvent(\"NotARealEvent\", (*) => 0)\n",
    ));
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    // Measured on the headless v2.0.33 (`scripts/ask-the-official.py`, run
    // on the script of this case): "Parameter #1 of Gui.Prototype.OnEvent
    // is invalid." -- and not the "Unknown event." that this case said
    // before the measurement.
    assert!(
        error.contains("Parameter #1 of Gui.Prototype.OnEvent is invalid."),
        "{error}"
    );
}

/// Measured on AutoHotkey v2.0.33 and v2.1-alpha.40:
/// - Control `.Type` spells `"ComboBox"`, `"ListBox"`, `"Tab2"`, `"Tab3"`.
/// - `g["NoSuchCtrl"]` throws `UnsetItemError: The specified control does not exist.`.
/// - Duplicate `vName` throws `Error: A control with this name already exists.`.
/// - `Menu.*` on nonexistent items throws `TargetError: Nonexistent menu item.`.
/// - `g.AddEdit() is Gui.Control` and `g.AddListBox() is Gui.List` are both 1.
#[test]
fn gui_control_types_is_inheritance_duplicate_name_missing_item_and_menu_target_error() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "e := g.AddEdit(\"vE\", \"hi\")\n",
        "cb := g.AddComboBox(\"vCB\", [\"One\", \"Two\"])\n",
        "lb := g.AddListBox(\"vLB\", [\"A\", \"B\"])\n",
        "t2 := g.AddTab2(, [\"X\"])\n",
        "t3 := g.AddTab3(, [\"Y\"])\n",
        "out := cb.Type \":\" lb.Type \":\" t2.Type \":\" t3.Type \":\" (e is Gui.Control) \":\" (lb is Gui.List)\n",
        "try g.AddEdit(\"vE\", \"dup\")\n",
        "catch as err\n",
        "    out .= \"|DUP:\" Type(err)\n",
        "try _ := g[\"NoSuchCtrl\"]\n",
        "catch as err\n",
        "    out .= \"|IDX:\" Type(err)\n",
        "m := Menu()\n",
        "m.Add(\"A\", (*) => 1)\n",
        "try m.Check(\"Missing\")\n",
        "catch as err\n",
        "    out .= \"|CHK:\" Type(err)\n",
        "try m.Rename(\"Missing\", \"B\")\n",
        "catch as err\n",
        "    out .= \"|REN:\" Type(err)\n",
        "try m.Delete(\"Missing\")\n",
        "catch as err\n",
        "    out .= \"|DEL:\" Type(err)\n",
        "FileAppend(out, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["ComboBox:ListBox:Tab2:Tab3:1:1|DUP:Error|IDX:UnsetItemError|CHK:TargetError|REN:TargetError|DEL:TargetError".to_string()]
    );
}

#[test]
fn listview_columns_insert_modify_delete_and_count() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "lv := g.AddListView(\"w300 r5\")\n",
        "c1 := lv.InsertCol(1, , \"PID\")\n",
        "c2 := lv.InsertCol(2, , \"Name\")\n",
        "n1 := lv.GetCount(\"Col\")\n",
        "m := lv.ModifyCol(1, \"Auto\")\n",
        "d := lv.DeleteCol(2)\n",
        "n2 := lv.GetCount(\"Col\")\n",
        "FileAppend(c1 \"|\" c2 \"|\" n1 \"|\" m \"|\" d \"|\" n2, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|2|2|||1".to_string()]);
}

#[test]
fn control_get_pos_allows_omitted_output_refs() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "pic := g.AddPicture(\"w400 h400\")\n",
        "ControlGetPos(,, &w, &h, pic.Hwnd)\n",
        "FileAppend(w \"|\" h, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["300|400".to_string()]);
}

#[test]
fn gui_opt_move_submit_backcolor_focus_and_list_controls_work() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "g.Opt(\"+Resize -Caption\")\n",
        "g.BackColor := \"FFFFFF\"\n",
        "g.Move(10, 20, 400, 300)\n",
        "ed := g.AddEdit(\"vUserName w200\", \"Alice\")\n",
        "ed.Focus()\n",
        "ed.GetPos(&cx, &cy, &cw, &ch)\n",
        "ed.Move(,, 250, 30)\n",
        "ed.Opt(\"+ReadOnly\")\n",
        "ed.Redraw()\n",
        "lb := g.AddListBox(\"w100\")\n",
        "lb.Add([\"One\", \"Two\"])\n",
        "lb.Choose(1)\n",
        "lb.Delete(2)\n",
        "saved := g.Submit(false)\n",
        "FileAppend(g.BackColor \"|\" ed.Name \"|\" ed.Focused \"|\" (g.FocusedCtrl = ed) \"|\" cx \",\" cy \",\" cw \",\" ch \"|\" saved.UserName, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["FFFFFF|UserName|1|1|10,20,300,400|Press".to_string()]);
}

#[test]
fn gui_item_lookup_menubar_and_statusbar_work() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "ed := g.AddEdit(\"vSearchBox w200\", \"hi\")\n",
        "sb := g.AddStatusBar()\n",
        "sb.SetParts(100, 200)\n",
        "sb.SetText(\"Ready\", 1)\n",
        "g.MenuBar := \"MainMenu\"\n",
        "FileAppend((g[\"SearchBox\"] = ed) \"|\" (g[\"Edit1\"] = ed) \"|\" g.MenuBar, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1|MainMenu".to_string()]);
}

#[test]
fn gui_getpos_state_and_control_oncommand_onnotify_work() {
    let report = run_with_windows(concat!(
        "g := Gui()\n",
        "g.Minimize()\n",
        "g.Maximize()\n",
        "g.Restore()\n",
        "g.GetPos(&gx, &gy, &gw, &gh)\n",
        "g.GetClientPos(,, &cw, &ch)\n",
        "ed := g.AddEdit(\"w100\")\n",
        "ed.OnCommand(0x300, (*) => 0)\n",
        "ed.OnNotify(-2, (*) => 0)\n",
        "FileAppend(gx \",\" gy \",\" gw \",\" gh \"|\" cw \",\" ch, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["50,60,800,600|800,600".to_string()]);
}

#[test]
fn tray_menu_and_menu_insert_rename_delete_default_and_properties_work() {
    let report = run_with_windows(concat!(
        "out := Type(A_TrayMenu) \"|\" A_TrayMenu.Default \"|\" A_TrayMenu.ClickCount \"|\" (A_TrayMenu.Handle > 0) \"|\"\n",
        "A_TrayMenu.Insert(\"1&\", \"&About Tapkey\", (*) => 0)\n",
        "A_TrayMenu.Add(\"&Window Spy\", (*) => 0)\n",
        "A_TrayMenu.Add(\"&Edit Script\", (*) => 0)\n",
        "A_TrayMenu.Rename(\"&Edit Script\", \"&Edit Settings\")\n",
        "A_TrayMenu.Rename(\"&Open\", \"Autohotkey\")\n",
        "A_TrayMenu.Delete(\"&Help\")\n",
        "A_TrayMenu.Delete(\"3&\")\n",
        "A_TrayMenu.Insert(\"2&\")\n",
        "A_TrayMenu.Default := \"&Reload Script\"\n",
        "out .= A_TrayMenu.Default \"|\"\n",
        "m := Menu()\n",
        "mb := MenuBar()\n",
        "sub := Menu()\n",
        "sub.Add(\"SubItem\", (*) => 0)\n",
        "m.Add(\"First\", (*) => 0)\n",
        "m.Add(\"Parent\", sub)\n",
        "m.Insert(\"1&\", \"Zero\", (*) => 0)\n",
        "m.Insert(\"Parent\")\n",
        "m.Check(\"Zero\")\n",
        "m.Uncheck(\"Zero\")\n",
        "m.Disable(\"First\")\n",
        "m.Enable(\"First\")\n",
        "m.Rename(\"1&\", \"ZeroRenamed\")\n",
        "m.Default := \"ZeroRenamed\"\n",
        "m.ClickCount := 1\n",
        "m.SetColor(\"FFFFFF\", true)\n",
        "m.SetIcon(\"ZeroRenamed\", \"\")\n",
        "out .= Type(mb) \"|\" m.Default \"|\" m.ClickCount \"|\"\n",
        "m.Delete()\n",
        "m.AddStandard()\n",
        "m.Rename(\"&Open\", \"Opened\")\n",
        "try m.Insert(\"99&\", \"Missing\", (*) => 0)\n",
        "catch Error as e\n",
        "    out .= e.Message \"|\"\n",
        "try m.Delete(\"NoSuch\")\n",
        "catch Error as e\n",
        "    out .= e.Message \"|\"\n",
        "try m.Default := \"NoSuch\"\n",
        "catch Error as e\n",
        "    out .= e.Message\n",
        "FileAppend(out, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Menu|&Open|2|1|&Reload Script|MenuBar|ZeroRenamed|1|Nonexistent menu item.|Nonexistent menu item.|Nonexistent menu item.".to_string()]
    );
}

#[test]
fn gui_menubar_attaches_and_menu_v21_toggles_reflect_item_state() {
    let report = run_in_with_windows(
        concat!(
            "g := Gui()\n",
            "mb := MenuBar()\n",
            "sub := Menu()\n",
            "sub.Add(\"Exit\", (*) => 0)\n",
            "mb.Add(\"&File\", sub)\n",
            "g.MenuBar := mb\n",
            "c1 := sub.ToggleCheck(\"1&\")\n",
            "e1 := sub.ToggleEnable(\"Exit\")\n",
            "FileAppend((g.MenuBar = mb) \"|\" c1 \"|\" e1, \"*\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1|0".to_string()]);
}

#[test]
fn gui_destroy_does_not_keep_script_persistent_and_reclaims_dead_menus() {
    let mut desktop = WithWindows::default();
    let source = concat!(
        "Loop 12 {\n",
        "    g := Gui()\n",
        "    sub := Menu()\n",
        "    sub.Add(\"Sub\", (*) => 0)\n",
        "    m := Menu()\n",
        "    m.Add(\"Top\", sub)\n",
        "    g.MenuBar := MenuBar()\n",
        "    g.MenuBar.Add(\"File\", m)\n",
        "    g.Show(\"Hide\")\n",
        "    g.Destroy()\n",
        "}\n",
        "FileAppend(\"DONE\", \"*\")\n",
    );
    let statements = parse(source).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(2)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["DONE".to_string()]);
    assert!(
        report.elapsed_ms < 1000,
        "destroyed Gui with MenuBar must exit without timing out, elapsed_ms={}",
        report.elapsed_ms
    );
    assert!(
        desktop.released_menus.len() >= 30,
        "dead Menu/MenuBar handles should be reclaimed across iterations, got {:?}",
        desktop.released_menus
    );
}

#[test]
fn ddl_choose_and_value_out_of_range_raise_value_error() {
    let source = concat!(
        "g := Gui()\n",
        "ddl := g.Add(\"DropDownList\", , [\"a\", \"b\"])\n",
        "out := \"\"\n",
        "try ddl.Choose(\"nope\")\n",
        "catch ValueError as e\n",
        "    out .= \"C:\" Type(e) \":\" e.Message\n",
        "try ddl.Value := 99\n",
        "catch ValueError as e\n",
        "    out .= \"|V:\" Type(e) \":\" e.Message\n",
        "g.Destroy()\n",
        "m := Menu()\n",
        "try m.ClickCount := 5\n",
        "catch ValueError as e\n",
        "    out .= \"|M:\" Type(e) \":\" e.Message\n",
        "FileAppend(out, \"*\")\n",
    );
    // Measured on AutoHotkey v2.0.33 and verified against v2.1.
    for d in [ahk::dialect::v2(), ahk::dialect::v2_1()] {
        let report = run_in_with_windows(source, d);
        assert!(report.ok, "{}: {:?}", d.the_name_to_parse_again(), report.error);
        assert_eq!(
            report.output,
            vec!["C:ValueError:Parameter #1 invalid.|V:ValueError:Invalid value.|M:ValueError:Parameter #1 of Menu.Prototype.ClickCount.Set is invalid.".to_string()]
        );
    }
}

#[test]
fn wave_b_gui_list_menu_validation_and_margin_set_type_errors() {
    let source = concat!(
        "g := Gui()\n",
        "ddl := g.Add(\"DDL\", , [\"One\", \"Two\"])\n",
        "out := g.MarginX \"|\" g.MarginY \"|\"\n",
        "try ddl.Add(\"bad\")\n",
        "catch TypeError as e\n",
        "    out .= e.Message \"|\"\n",
        "try g.MarginY := \"bad\"\n",
        "catch TypeError as e\n",
        "    out .= e.Message \"|\"\n",
        "m := Menu()\n",
        "try m.ClickCount()\n",
        "catch MethodError as e\n",
        "    out .= e.Message \"|\"\n",
        "try m.Add(\"Only\")\n",
        "catch ValueError as e\n",
        "    out .= e.Message \"|\"\n",
        "try m.SetColor(\"Orange\")\n",
        "catch ValueError as e\n",
        "    out .= e.Message\n",
        "FileAppend(out, \"*\")\n",
    );
    for d in [ahk::dialect::v2(), ahk::dialect::v2_1()] {
        let report = run_in_with_windows(source, d);
        assert!(report.ok, "{}: {:?}", d.the_name_to_parse_again(), report.error);
        assert_eq!(
            report.output,
            vec![
                "10|6|Parameter #1 of Gui.List.Prototype.Add requires an Array, but received a String.|Parameter #2 of Gui.Prototype.MarginY.Set requires a Number, but received a String.|This value of type \"Menu\" has no method named \"ClickCount\".|Parameter #2 of Menu.Prototype.Add must not be omitted in this case.|Parameter #1 of Menu.Prototype.SetColor is invalid."
                    .to_string()
            ]
        );
    }
}