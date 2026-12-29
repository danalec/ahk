//! The `Gui` class, and the parts of a window.
//!
//! `Gui` is a window; `Gui.Control`, `Gui.ListView`, `Gui.Menu` and
//! `Gui.StatusBar` are the parts of one. The script calls the menu
//! `Menu`, and the binary calls it `Gui.Menu`: they are one table.
//!
//! All of them are shaped for Windows. A window is a Windows window, and
//! this desktop is a Wayland session without one, so the objects are made
//! -- a script may hold them -- and every name of them answers with the
//! reason it cannot work here. A name that is not in the table is not a
//! method of the class, and the runtime says so.
use alloc::format;
use alloc::string::{String, ToString};
// The macro and the type of the vector: a build without the standard
// library has no `vec!` in the prelude.
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{
    CaseMethod, Detail, Runtime, RuntimeError, RuntimeFailure, TypeName, Value,
};

/// The names of the `Gui` class, with the thing each one does.
///
/// The names are the ones the binary gives the class, read out of the
/// surface table of v2.0.19.
const GUI: &[(&str, &str)] = &[
    ("__enum", "enumerate the windows"),
    ("__new", "make the window"),
    ("add", "add a control to the window"),
    ("addactivex", "add an ActiveX control to the window"),
    ("addbutton", "add a button to the window"),
    ("addcheckbox", "add a check box to the window"),
    ("addcombobox", "add a combo box to the window"),
    ("addcustom", "add a custom control to the window"),
    ("adddatetime", "add a date and time control to the window"),
    ("addddl", "add a drop-down list to the window"),
    ("adddropdownlist", "add a drop-down list to the window"),
    ("addedit", "add an edit control to the window"),
    ("addgroupbox", "add a group box to the window"),
    ("addhotkey", "add a hotkey control to the window"),
    ("addlink", "add a link to the window"),
    ("addlistbox", "add a list box to the window"),
    ("addlistview", "add a list view to the window"),
    ("addmonthcal", "add a month calendar to the window"),
    ("addpic", "add a picture to the window"),
    ("addpicture", "add a picture to the window"),
    ("addprogress", "add a progress bar to the window"),
    ("addradio", "add a radio button to the window"),
    ("addslider", "add a slider to the window"),
    ("addstatusbar", "add a status bar to the window"),
    ("addtab", "add a tab control to the window"),
    ("addtab2", "add a tab control to the window"),
    ("addtab3", "add a tab control to the window"),
    ("addtext", "add text to the window"),
    ("addtreeview", "add a tree view to the window"),
    ("addupdown", "add an up-down control to the window"),
    ("destroy", "destroy the window"),
    ("flash", "flash the window"),
    (
        "getclientpos",
        "read where the client area of the window is",
    ),
    ("getpos", "read where the window is"),
    ("hide", "hide the window"),
    ("maximize", "maximize the window"),
    ("minimize", "minimize the window"),
    ("move", "move the window"),
    ("onevent", "give the window an event handler"),
    ("onmessage", "give the window a message handler"),
    ("opt", "change the options of the window"),
    ("restore", "restore the window"),
    ("setfont", "set the font of the window"),
    ("show", "show the window"),
    ("submit", "submit the controls of the window"),
    ("__item", "give the control with that name"),
    ("hwnd", "give the handle of the window"),
    ("title", "read or set the title of the window"),
    ("name", "read or set the name of the window"),
    (
        "focusedctrl",
        "read which control of the window has the focus",
    ),
    ("backcolor", "read or set the back colour of the window"),
    ("marginx", "read or set the left margin of the window"),
    ("marginy", "read or set the top margin of the window"),
    ("menubar", "read or set the menu bar of the window"),
    ("fonthandle", "read the handle of the font of the window"),
];

/// The names of the `Gui.Control` class that are methods.
///
/// Measured on the binary of v2.0.33: the class of a
/// control owns nine methods, and the `Add`, the `Choose` and the
/// `Delete` are not among them -- they are the names of the class of a
/// list of items, the `Gui.List`, and the classes of a list box, of a
/// combo box, of a drop-down list and of a tab derive from it.
const CONTROL_METHODS: &[(&str, &str)] = &[
    ("Focus", "give the control the focus"),
    ("GetPos", "read where the control is"),
    ("Move", "move the control"),
    ("OnCommand", "give the control a command handler"),
    ("OnEvent", "give the control an event handler"),
    // The v2.1 adds the handler of a message of the control, the way the
    // window has one (`source/script_gui.cpp:616` of the alpha).
    ("OnMessage", "give the control a message handler"),
    ("OnNotify", "give the control a notify handler"),
    ("Opt", "change the options of the control"),
    ("Redraw", "redraw the control"),
    ("SetFont", "set the font of the control"),
];

/// The names of the `Gui.Control` class that are properties.
///
/// Measured on the binary of v2.0.33: the class of a
/// control owns ten properties, and they are the ones of every control.
const CONTROL_PROPERTIES: &[(&str, &str)] = &[
    ("ClassNN", "read the class and the number of the control"),
    ("Enabled", "read or set whether the control is enabled"),
    ("Focused", "read whether the control has the focus"),
    ("Gui", "read the window the control is in"),
    ("Hwnd", "give the handle of the control"),
    ("Name", "read or set the name of the control"),
    ("Text", "read or set the text of the control"),
    ("Type", "read the type of the control"),
    ("Value", "read or set the value of the control"),
    ("Visible", "read or set whether the control is visible"),
];

/// The names of the `Gui.List` class, with the thing each one does.
///
/// Measured on the binary of v2.0.33: the class of a list
/// of items owns three names, and the `Gui.ListBox`, the `Gui.ComboBox`,
/// the `Gui.DDL` and the `Gui.Tab` derive from it.
const LIST: &[(&str, &str)] = &[
    ("Add", "add an item to the list"),
    ("Choose", "choose an item of the list"),
    ("Delete", "delete an item of the list"),
];

/// The names of the `Gui.ListView` class, with the thing each one does.
///
/// Measured on the binary of v2.0.33: the class of a list
/// view owns eleven names, and the `Get`, the `GetChild`, the
/// `GetParent`, the `GetPrev` and the `GetSelection` are not among them
/// -- they are the names of the class of a tree, the `Gui.TreeView`.
const LISTVIEW: &[(&str, &str)] = &[
    ("Add", "add a row to the list"),
    ("Delete", "delete a row from the list"),
    ("DeleteCol", "delete a column of the list"),
    ("GetCount", "count the rows of the list"),
    ("GetNext", "read the row after a row of the list"),
    ("GetText", "read the text of a row of the list"),
    ("Insert", "insert a row into the list"),
    ("InsertCol", "insert a column into the list"),
    ("Modify", "change a row of the list"),
    ("ModifyCol", "change a column of the list"),
    ("SetImageList", "give the list an image list"),
];

/// The names of the `Gui.TreeView` class, with the thing each one does.
///
/// Measured on the binary of v2.0.33: the class of a tree
/// owns twelve names, and the `SetIcon`, the `SetParts` and the `SetText`
/// are not among them -- the binary has no such methods.
const TREEVIEW: &[(&str, &str)] = &[
    ("Add", "add an item to the tree"),
    ("Delete", "delete an item of the tree"),
    ("Get", "read an item of the tree"),
    ("GetChild", "read the child of an item of the tree"),
    ("GetCount", "count the items of the tree"),
    ("GetNext", "read the item after an item of the tree"),
    ("GetParent", "read the item above an item of the tree"),
    ("GetPrev", "read the item before an item of the tree"),
    ("GetSelection", "read the selected item of the tree"),
    ("GetText", "read the text of an item of the tree"),
    ("Modify", "change an item of the tree"),
    ("SetImageList", "give the tree an image list"),
];

/// The names of the `Gui.StatusBar` class, with the thing each one does.
///
/// Measured on the binary of v2.0.33: the class of a
/// status bar owns three names, and they are the ones of the text of it,
/// of the parts of it and of the icon of it.
const STATUSBAR: &[(&str, &str)] = &[
    ("SetIcon", "set the icon of the bar"),
    ("SetParts", "set the parts of the bar"),
    ("SetText", "set the text of a part of the bar"),
];

/// The names of the `Gui.Menu` class, with the thing each one does.
///
/// The script calls this class `Menu`, and the registry hands the module
/// the two names.
const MENU: &[(&str, &str)] = &[
    ("add", "add an item to the menu bar"),
    ("addstandard", "add the standard items to the menu bar"),
    ("check", "check an item of the menu bar"),
    (
        "clickcount",
        "read or set how many clicks an item of the menu bar takes",
    ),
    (
        "default",
        "read or set which item of the menu bar is the default",
    ),
    ("delete", "delete an item of the menu bar"),
    ("disable", "disable an item of the menu bar"),
    ("enable", "enable an item of the menu bar"),
    ("handle", "give the handle of the menu bar"),
    ("insert", "insert an item into the menu bar"),
    ("rename", "rename an item of the menu bar"),
    ("setcolor", "set the colour of an item of the menu bar"),
    ("seticon", "set the icon of an item of the menu bar"),
    ("show", "show the menu bar"),
    ("togglecheck", "toggle the check of an item of the menu bar"),
    (
        "toggleenable",
        "toggle whether an item of the menu bar is enabled",
    ),
    ("uncheck", "uncheck an item of the menu bar"),
];

/// A class of the windows: the name the registry hands us, the name the
/// script calls it, the names it has, and why it cannot work here.
struct Windows {
    /// The name the registry hands the module.
    class: &'static str,
    /// The name the script calls it.
    name: &'static str,
    /// The names the binary gives it, with the thing each one does.
    surface: &'static [(&'static str, &'static str)],
    /// Why it cannot work here.
    reason: &'static str,
}

/// The classes of the windows.
///
/// The reason is the same for all of them, and it is the reason of the
/// whole family: a window is a Windows window, and the desktop that
/// makes no window does not make one.
///
/// The reason of a *desktop that makes windows* is another one, and the
/// refusal says it: the tree does not carry that part of the window yet.
///
/// The `Gui.Menu` is not a class of the dialect: the binaries refuse the
/// name, and the tree carries the methods of the class of the menu bar
/// in the table of the class.
const CLASSES: &[Windows] = &[
    Windows {
        class: "gui",
        name: "Gui",
        surface: GUI,
        reason: "a window is a Windows window, and this desktop does not make one",
    },
    Windows {
        class: "menu",
        name: "Menu",
        surface: MENU,
        reason: "a menu is the menu bar of a Windows window, and this desktop does not make one",
    },
    Windows {
        class: "menubar",
        name: "MenuBar",
        surface: MENU,
        reason: "a menu is the menu bar of a Windows window, and this desktop does not make one",
    },
    Windows {
        class: "gui.menu",
        name: "Menu",
        surface: MENU,
        reason: "a menu is the menu bar of a Windows window, and this desktop does not make one",
    },
];

/// A class of the controls of a window.
///
/// The class of a control is a nested class of the class `Gui`, and the
/// binary carries twenty-five of them as values: `Type(Gui.Control)`
/// answers "Class" on the binary of the v2.0.19 and on the binary of the
/// v2.0.33, alike.
///
/// The base of each one and the names it owns are the ones of the binary,
/// and they were read out of it with the instrument beside
/// this table (`scripts/probe-gui-classes.py`).
pub(crate) struct Nested {
    /// The name the registry hands the module.
    pub(crate) class: &'static str,
    /// The name the script calls it.
    pub(crate) name: &'static str,
    /// The class it derives from.
    pub(crate) base: &'static str,
    /// The names the class owns that are methods.
    pub(crate) methods: &'static [(&'static str, &'static str)],
    /// The names the class owns that are properties.
    pub(crate) properties: &'static [(&'static str, &'static str)],
    /// Why it cannot work here.
    pub(crate) reason: &'static str,
}

/// The nested classes of the class `Gui`.
///
/// The reason is the reason of the whole family: a control is a control
/// of a Windows window, and this desktop is a Wayland session without
/// one.
const NESTED: &[Nested] = &[
    Nested {
        class: "gui.control",
        name: "Gui.Control",
        base: "object",
        methods: CONTROL_METHODS,
        properties: CONTROL_PROPERTIES,
        reason: "a control is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.list",
        name: "Gui.List",
        base: "gui.control",
        methods: LIST,
        properties: &[],
        reason: "a list of items is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.listbox",
        name: "Gui.ListBox",
        base: "gui.list",
        methods: &[],
        properties: &[],
        reason: "a list box is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.combobox",
        name: "Gui.ComboBox",
        base: "gui.list",
        // The v2.1 adds the cue banner of a combo box, as the alpha source
        // registers it on the class of the combo box
        // (`source/script_gui.cpp:699`).
        methods: &[("SetCue", "set the cue of the control")],
        properties: &[],
        reason: "a combo box is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.ddl",
        name: "Gui.DDL",
        base: "gui.list",
        methods: &[],
        properties: &[],
        reason: "a drop-down list is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.tab",
        name: "Gui.Tab",
        base: "gui.list",
        methods: &[("UseTab", "use the tab of the window the control is in")],
        properties: &[],
        reason: "a tab is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.listview",
        name: "Gui.ListView",
        base: "gui.control",
        methods: LISTVIEW,
        properties: &[],
        reason: "a list view is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.treeview",
        name: "Gui.TreeView",
        base: "gui.control",
        methods: TREEVIEW,
        properties: &[],
        reason: "a tree view is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.statusbar",
        name: "Gui.StatusBar",
        base: "gui.control",
        methods: STATUSBAR,
        properties: &[],
        reason: "a status bar is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.datetime",
        name: "Gui.DateTime",
        base: "gui.control",
        methods: &[("SetFormat", "set the format of the control")],
        properties: &[],
        reason: "a date and time is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.activex",
        name: "Gui.ActiveX",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "an ActiveX is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.button",
        name: "Gui.Button",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a button is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.checkbox",
        name: "Gui.CheckBox",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a check box is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.custom",
        name: "Gui.Custom",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a custom control is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.edit",
        name: "Gui.Edit",
        base: "gui.control",
        // The v2.1 adds the cue banner of an edit, as the alpha source
        // registers it on the class of the edit
        // (`source/script_gui.cpp:653`).
        methods: &[("SetCue", "set the cue of the control")],
        properties: &[],
        reason: "an edit is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.groupbox",
        name: "Gui.GroupBox",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a group box is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.hotkey",
        name: "Gui.Hotkey",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a hotkey is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.link",
        name: "Gui.Link",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a link is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.monthcal",
        name: "Gui.MonthCal",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a month calendar is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.pic",
        name: "Gui.Pic",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a picture is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.progress",
        name: "Gui.Progress",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a progress bar is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.radio",
        name: "Gui.Radio",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a radio button is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.slider",
        name: "Gui.Slider",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a slider is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.text",
        name: "Gui.Text",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "a text is a control of a Windows window, and this desktop is a Wayland session without one",
    },
    Nested {
        class: "gui.updown",
        name: "Gui.UpDown",
        base: "gui.control",
        methods: &[],
        properties: &[],
        reason: "an up-down is a control of a Windows window, and this desktop is a Wayland session without one",
    },
];

/// The names of the nested classes, in lower case.
///
/// The table of the names of the classes of the runtime is built with them:
/// the question "is this name a class of the runtime?" is asked in every
/// call of a built-in.
///
/// WHY the configuration: the table is a hash set of the standard library,
/// and a runtime that has none does not build it.
#[cfg(feature = "std")]
pub(crate) fn the_names_of_the_nested() -> impl Iterator<Item = &'static str> {
    NESTED.iter().map(|entry| entry.class)
}

/// The nested class of that name, when the name is one of them.
///
/// The name is the one the registry hands the module: `gui.control`.
pub(crate) fn the_nested(class: &str) -> Option<&'static Nested> {
    // The name is read without a copy of it: the question is asked for every
    // call of a built-in.
    NESTED
        .iter()
        .find(|entry| entry.class.eq_ignore_ascii_case(class))
}

/// The name of a nested class, the way v2 spells it.
///
/// The name has the class in front: `Gui.Control`, and not
/// `Gui.control`.
pub(crate) fn the_spelling_of(class: &str) -> Option<&'static str> {
    the_nested(class).map(|entry| entry.name)
}

/// The nested class of that name, when the name is the one that follows
/// the `Gui`.
///
/// The name of a nested class is a member of the class `Gui`, and the
/// member is the name of the class without the `Gui` in front: the
/// `Control` is the `Gui.Control`.
pub(crate) fn the_nested_of_the_window(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    NESTED
        .iter()
        .find(|entry| {
            entry
                .name
                .strip_prefix("Gui.")
                .map(|rest| rest.to_lowercase() == name)
                .unwrap_or(false)
        })
        .map(|entry| entry.class)
}

/// The nested classes, the way the script spells them.
///
/// The name of a nested class is a member of the class `Gui`, and a
/// script reads it as a class.
pub(crate) fn the_nested_names() -> Vec<&'static str> {
    NESTED.iter().map(|entry| entry.name).collect()
}

/// The names of a class of the windows.
///
/// The names are the ones the binary gives the class, and they are the
/// whole surface of it: a name that is not in them is not a method of
/// the class.
pub(crate) fn names(class: &str) -> Vec<&'static str> {
    let class = class.to_lowercase();
    if let Some(entry) = CLASSES.iter().find(|entry| entry.class == class) {
        return entry
            .surface
            .iter()
            .map(|(name, _)| *name)
            .collect();
    }
    if let Some(entry) = the_nested(&class) {
        return entry
            .methods
            .iter()
            .chain(entry.properties.iter())
            .map(|(name, _)| *name)
            .collect();
    }
    Vec::new()
}

/// The members that the prototype of a class owns, and the ones that it
/// inherits from its base.
///
/// Measured on the binary of v2.0.33: the classes of the
/// controls are a tree -- the `Gui.ListBox`, the `Gui.ComboBox`, the
/// `Gui.DDL` and the `Gui.Tab` derive from the `Gui.List`, and the
/// `Gui.List` and the rest derive from the `Gui.Control` -- and the
/// prototype of a class owns the members of it and the ones of its base.
pub(crate) fn the_members_with_the_base(class: &str) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    let mut current = Some(class.to_lowercase());
    while let Some(class) = current {
        let Some(entry) = the_nested(&class) else {
            break;
        };
        for (name, _) in entry.methods.iter().chain(entry.properties.iter()) {
            if !names.iter().any(|other| other.eq_ignore_ascii_case(name)) {
                names.push(name);
            }
        }
        current = Some(entry.base.to_string());
    }
    names
}

/// The methods that the prototype of a class owns, and the ones that it
/// inherits from its base.
///
/// The properties of a class are not methods of it, and the members of
/// the base object are not among them: the runtime answers for those.
pub(crate) fn the_methods_with_the_base(class: &str) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    let mut current = Some(class.to_lowercase());
    while let Some(class) = current {
        let Some(entry) = the_nested(&class) else {
            break;
        };
        for (name, _) in entry.methods {
            if !names.iter().any(|other| other.eq_ignore_ascii_case(name)) {
                names.push(name);
            }
        }
        current = Some(entry.base.to_string());
    }
    names
}

/// The object a class of the windows makes.
///
/// The object is real: a script may hold it, and the report says that it
/// is there. What it cannot do is the thing that fails.
pub(crate) fn construct(
    class: &str,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    // A menu is made at once: always attach state, and allocate the desktop
    // handle when the desktop carries the GUI.
    if class.eq_ignore_ascii_case("menu")
        || class.eq_ignore_ascii_case("menubar")
        || class.eq_ignore_ascii_case("gui.menu")
    {
        let menu = crate::classes::object_with(class, alloc::vec![]);
        crate::classes::menu::attach_state(&menu, "", false);
        if rt.desktop().carries_the_gui() {
            rt.prune_dead_menus();
            let id = rt.desktop().menu_create().map_err(|reason| {
                RuntimeFailure::Error(RuntimeError {
                    message: reason,
                    line,
                })
            })?;
            super::object_set_slot(&menu, "menu id", Value::Int(id as i64));
        }
        rt.remember_a_menu(&menu);
        return Ok(menu);
    }
    // The third argument of v2 is the object that receives the events of
    // the window, and v2 checks it before the options.
    if let Some(events) = arguments.get(2)
        && !matches!(events, Value::Object(_)) {
            return Err(the_type_failure(
                4,
                "Gui.Prototype.__New",
                TypeName::Object,
                events,
                line,
            ));
        }
    // The options are a text, or the number of a window that already
    // exists. A number with a point is a text of options that v2 cannot
    // read.
    if let Some(options) = arguments.first() {
        match options {
            Value::Text(text) => {
                // The options are the dialect's, and the ones that v2 does
                // not know are refused with the reason of the dialect.
                the_options_are_read(
                    text,
                    rt,
                    None,
                    line,
                )?;
            }
            Value::Int(_) => {}
            Value::Float(_) => {
                return Err(the_failure_of_an_argument(
                    "Invalid option.".to_string(),
                    "Gui.Prototype.__New",
                    options,
                    line,
                ));
            }
            other => {
                return Err(the_type_failure(
                    2,
                    "Gui.Prototype.__New",
                    TypeName::String,
                    other,
                    line,
                ));
            }
        }
    }
    if class.eq_ignore_ascii_case("gui") && rt.desktop().carries_the_gui() {
        return the_window_is_made(arguments, rt, line);
    }
    Ok(crate::classes::object(class))
}

/// The words that the `Show` of the v2.0 knows.
///
/// Measured on the binary of v2.0.33 (`target/probes/win/g24.ahk`): the
/// `Show("w200 h100 Nothing")` and the `Show("w200 h100 xc yc")` are refused
/// with "Invalid option.", and the `w`, the `h`, the `x` and the `y` with a
/// number, the `Center`, the `xCenter`, the `yCenter`, the `AutoSize`, the
/// `Hide`, the `NoActivate`, the `NA`, the `Minimize`, the `Maximize` and the
/// `Restore` are taken.
fn the_show_options_are_known(options: &str, line: u32) -> Result<(), RuntimeFailure> {
    for word in options.split([' ', '\t']) {
        if word.is_empty() {
            continue;
        }
        let lower = word.to_ascii_lowercase();
        let place_or_size = matches!(lower.as_bytes().first(), Some(b'w' | b'h' | b'x' | b'y'))
            && lower[1..]
                .strip_prefix('-')
                .unwrap_or(&lower[1..])
                .parse::<i64>()
                .is_ok();
        let known = place_or_size
            || matches!(
                lower.as_str(),
                "center" | "xcenter" | "ycenter" | "autosize" | "hide" | "noactivate" | "na"
                    | "minimize" | "maximize" | "restore"
            );
        if !known {
            return Err(the_failure_of_an_argument(
                "Invalid option.".to_string(),
                "Gui.Prototype.Show",
                &Value::Text(word.to_string().into()),
                line,
            ));
        }
    }
    Ok(())
}

/// The `Gui()` makes the object and the window of it at once.
///
/// Measured on the binary of v2.0.33 (`target/probes/win/g20.ahk` and
/// `g22.ahk`): after the `Gui(, "title")` the `Hwnd` is the number of a
/// window of the machine that is not on the screen -- hidden, at 0,0 and of
/// 0x0, and the listing of the machine sees it only when the hidden windows
/// are detected -- and the `Title` answers the second parameter; a number in
/// its place is taken, and is the text of the title. The options of the
/// first parameter are the ones of the window from the start: the
/// `Gui("Resize")` -- with no sign -- gives it the thick frame.
fn the_window_is_made(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let fail = |reason: String| RuntimeFailure::Error(RuntimeError {
        message: reason,
        line,
    });
    let title = arguments
        .get(1)
        .map(|value| value.to_text())
        .unwrap_or_default();
    let object = crate::classes::object("gui");
    let handle = rt.desktop().gui_open(&title).map_err(fail)?;
    rt.record_gui_event(line, "create", &format!("hwnd:{handle}"), &title);
    super::object_set_slot(&object, "hwnd", Value::Int(handle as i64));
    if let Some(event_obj) = arguments.get(2) {
        super::object_set_slot(&object, "__event_obj", event_obj.clone());
    }
    // The window that was made is the one the family talks to until another
    // one is selected, and the object is remembered so that an event of the
    // window finds it.
    rt.desktop().gui_use(handle).map_err(fail)?;
    rt.remember_a_gui(&object);
    if let Some(Value::Text(options)) = arguments.first() {
        the_options_are_applied(options, rt, Some(handle as i64), line)?;
    }
    Ok(object)
}

fn parse_gui_handle_number(raw: &str) -> Option<i64> {
    let text = raw.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok().map(|v| v as i64)
    } else {
        text.parse::<i64>().ok()
    }
}

/// The options of a window -- the ones of the constructor and the ones of
/// the `Opt` -- are given to the desktop one word at a time, with the sign
/// the script wrote. The names are read first; a word the desktop does not
/// carry is not an error of the script.
fn the_options_are_applied(
    options: &str,
    rt: &mut Runtime,
    self_hwnd: Option<i64>,
    line: u32,
) -> Result<(), RuntimeFailure> {
    the_options_are_read(
        options,
        rt,
        self_hwnd,
        line,
    )?;
    for word in options.split([' ', '\t']) {
        if word.is_empty() {
            continue;
        }
        let (on, name) = if let Some(rest) = word.strip_prefix('-') {
            (false, rest)
        } else if let Some(rest) = word.strip_prefix('+') {
            (true, rest)
        } else {
            (true, word)
        };
        if the_number_is_one(name) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if on && let Some(val) = lower
            .strip_prefix("owner")
            .or_else(|| lower.strip_prefix("parent"))
            .filter(|v| !v.is_empty())
        {
            match rt.desktop().gui_option(name, true) {
                Ok(()) => {}
                Err(msg) if msg.contains("Invalid or nonexistent owner or parent window.") => {
                    return Err(the_failure_of_an_argument(
                        "Invalid or nonexistent owner or parent window.".to_string(),
                        "Gui.Prototype.__New",
                        &Value::Text(word.to_string().into()),
                        line,
                    ));
                }
                Err(_) => {
                    let valid = parse_gui_handle_number(val)
                        .is_some_and(|h| rt.has_gui_handle(h) && Some(h) != self_hwnd);
                    if !valid {
                        return Err(the_failure_of_an_argument(
                            "Invalid or nonexistent owner or parent window.".to_string(),
                            "Gui.Prototype.__New",
                            &Value::Text(word.to_string().into()),
                            line,
                        ));
                    }
                }
            }
            continue;
        }
        let _ = rt.desktop().gui_option(name, on);
    }
    Ok(())
}

/// The options that the constructor of the `Gui` takes.
///
/// Measured on the binary of v2.0.19: the options are the
/// styles of the window, and the name of one is written in full and it
/// does not know the case -- "Always" is not an option, and "caption" is.
const THE_OPTIONS: [&str; 18] = [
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
    "Owner",
    "Parent",
    "Resize",
    "SysMenu",
    "Theme",
    "ToolWindow",
];

/// The options that name a window of the machine.
///
/// The owner of a window and the parent of it are windows, and this
/// desktop has none: the construction is refused with the reason of the
/// machine.
const THE_OPTIONS_THAT_NAME_A_WINDOW: [&str; 2] = ["Owner", "Parent"];

/// The reading of the options of the `Gui`.
///
/// The options are the words of the text, and each one of them may carry
/// a sign -- `+Resize` adds the option and `-Resize` takes it away -- and
/// the name of one may carry its value: `MinSize100x200` is the `MinSize`
/// with the value of it.
///
/// Measured on the binary of v2.0.19. A word that is a
/// number is a value and not an option: `0` and `0x10` are taken, and
/// `12x34` is not. The name of the option that is refused is the word
/// without its sign, and the owner of a window and the parent of it are
/// refused with the reason of the machine.
fn the_options_are_read(
    options: &str,
    rt: &mut Runtime,
    self_hwnd: Option<i64>,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let v2_1 = rt.dialect().the_struct_keyword_is_known();
    let is_h = rt.dialect().is_the_h();
    let has_desktop_gui = rt.desktop().carries_the_gui();
    for word in options.split([' ', '\t']) {
        if word.is_empty() {
            continue;
        }
        let name = word.strip_prefix(['+', '-']).unwrap_or(word);
        if the_number_is_one(name) {
            continue;
        }
        let lower = name.to_lowercase();
        if v2_1 && lower == "dpiresize" {
            continue;
        }
        if is_h && matches!(lower.as_str(), "scroll" | "vscroll" | "hscroll") {
            continue;
        }
        let known = THE_OPTIONS.iter().find(|option| {
            let option = option.to_lowercase();
            lower.starts_with(&option) && the_value_is_one(&lower[option.len()..])
        });
        let Some(option) = known.copied() else {
            return Err(the_failure_of_an_argument(
                "Invalid option.".to_string(),
                "Gui.Prototype.__New",
                &Value::Text(name.to_string().into()),
                line,
            ));
        };
        if THE_OPTIONS_THAT_NAME_A_WINDOW.contains(&option) {
            // Measured on the binary of v2.0.33: a bare `Owner` carries no
            // owner and the window is made; a bare `Parent` or an invalid
            // owner/parent is rejected with
            // "Invalid or nonexistent owner or parent window."
            let value = &lower[option.len()..];
            if option.eq_ignore_ascii_case("Parent") && value.is_empty() {
                return Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "Invalid or nonexistent owner or parent window.".to_string(),
                        line,
                    },
                    Detail {
                        what: "Gui.Prototype.__New".to_string(),
                        extra: word.to_string(),
                    },
                ));
            }
            if !value.is_empty() && !has_desktop_gui {
                let valid = !word.starts_with('-')
                    && parse_gui_handle_number(value)
                        .is_some_and(|h| rt.has_gui_handle(h) && Some(h) != self_hwnd);
                if !valid {
                    return Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "Invalid or nonexistent owner or parent window.".to_string(),
                            line,
                        },
                        Detail {
                            what: "Gui.Prototype.__New".to_string(),
                            extra: word.to_string(),
                        },
                    ));
                }
            }
            continue;
        }
    }
    Ok(())
}

/// Whether the text is a number of v2: a decimal or a hexadecimal.
fn the_number_is_one(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()),
        None => text.chars().all(|c| c.is_ascii_digit()),
    }
}

/// Whether the text is the value of an option: nothing, a number, or two
/// numbers with an `x` between them.
fn the_value_is_one(text: &str) -> bool {
    if text.is_empty() || the_number_is_one(text) {
        return true;
    }
    match text.split_once('x') {
        Some((left, right)) => the_number_is_one(left) && the_number_is_one(right),
        None => false,
    }
}

/// The failure of an argument of the constructor that is of the wrong
/// type.
///
/// The number of the parameter of v2 counts the base of the class, and
/// the value that was given goes in the `Extra` of the error.
fn the_type_failure(
    number: usize,
    name: &str,
    wants: TypeName,
    value: &Value,
    line: u32,
) -> RuntimeFailure {
    let message = crate::runtime::requires(number, name, wants, value);
    the_failure_of_an_argument(message, name, value, line)
}

/// The failure of an argument of the constructor.
fn the_failure_of_an_argument(
    message: String,
    name: &str,
    value: &Value,
    line: u32,
) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError { message, line },
        Detail {
            what: name.to_string(),
            extra: value.to_text(),
        },
    )
}

/// A method of a class of the windows.
///
/// `None` means the method is not one of this class's: the runtime then
/// says the value has no such method.
pub(crate) fn call(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // Every method of a control speaks of the window that made it, and the
    // window is selected on the desktop before the method runs. A control
    // whose window was destroyed answers "The control is destroyed."
    // Measured on the binary of v2.0.33 (`target/probes/win/g22.ahk`).
    if class.to_lowercase().starts_with("gui.")
        && !class.eq_ignore_ascii_case("gui.menu")
        && rt.desktop().carries_the_gui()
        && let Err(failure) = the_window_of_a_control_is_used(this, rt, line) {
            return Some(Err(failure));
        }
    // The methods of a `Gui.ListView`: a row of cells, read and written.
    // Measured on the binary of v2.0.19. The number of the
    // control is the `Hwnd` property the object carries.
    if class.eq_ignore_ascii_case("gui.listview") {
        let number = super::the_number_of_a_control(this).unwrap_or(0);
        let words: Vec<String> = arguments.iter().map(|value| value.to_text()).collect();
        let fail = |reason: String| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        };
        let outcome = (|| -> Result<Option<Value>, RuntimeFailure> {
            let value = match method.to_lowercase().as_str() {
                // `Add(Options, Col1, Col2, ...)`: the options come first.
                "add" => rt
                    .desktop()
                    .gui_list_add_with_options(
                        number,
                        words.first().map(String::as_str).unwrap_or(""),
                        words.get(1..).unwrap_or(&[]),
                    )
                    .map(Value::Int)
                    .map_err(fail)?,
                "insert" => {
                    let Some(row) = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.Insert",
                        line,
                    )?
                    else {
                        return Err(fail(
                            "Parameter #2 of Gui.ListView.Prototype.Insert must not be omitted in this case."
                                .to_string(),
                        ));
                    };
                    if row < 1 {
                        return Err(fail(
                            "Parameter #1 of Gui.ListView.Prototype.Insert is invalid.".to_string(),
                        ));
                    }
                    rt.desktop()
                        .gui_list_insert(
                            number,
                            row,
                            words.get(1).map(String::as_str).unwrap_or(""),
                            words.get(2..).unwrap_or(&[]),
                        )
                        .map(Value::Int)
                        .map_err(fail)?
                }
                "getcount" => {
                    let mode = words.first().map(|w| w.to_lowercase()).unwrap_or_default();
                    if mode == "col" || mode == "column" || mode == "c" {
                        if let Some(count) = rt.desktop().gui_list_column_count(number) {
                            Value::Int(count)
                        } else {
                            let count = super::object_get_slot(this, "__lv_cols")
                                .and_then(|v| match v {
                                    Value::Int(n) => Some(n),
                                    _ => None,
                                })
                                .unwrap_or(0);
                            Value::Int(count)
                        }
                    } else if mode == "s" || mode == "selected" {
                        let mut count = 0i64;
                        let mut prev = 0i64;
                        for _ in 0..1_000_000 {
                            let next = rt.desktop().gui_list_next(number, prev).map_err(fail)?;
                            if next <= 0 || next <= prev {
                                break;
                            }
                            count += 1;
                            prev = next;
                        }
                        Value::Int(count)
                    } else {
                        rt.desktop().gui_list_count(number).map(Value::Int).map_err(fail)?
                    }
                }
                "insertcol" => {
                    let current = rt
                        .desktop()
                        .gui_list_column_count(number)
                        .unwrap_or_else(|| {
                            super::object_get_slot(this, "__lv_cols")
                                .and_then(|v| match v {
                                    Value::Int(n) => Some(n),
                                    _ => None,
                                })
                                .unwrap_or(0)
                        });
                    let requested = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.InsertCol",
                        line,
                    )?
                    .unwrap_or(current + 1);
                    let options = words.get(1).map(String::as_str).unwrap_or("");
                    let title = words.get(2).map(String::as_str);
                    let col = if let Some(inserted) =
                        rt.desktop()
                            .gui_list_insert_col(number, requested, options, title)
                    {
                        inserted
                    } else if requested < 1 || requested > current + 1 {
                        current + 1
                    } else {
                        requested
                    };
                    super::object_set_slot(this, "__lv_cols", Value::Int(current + 1));
                    Value::Int(col)
                }
                "modifycol" => {
                    let col = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.ModifyCol",
                        line,
                    )?
                    .unwrap_or(0);
                    let options = words.get(1).map(String::as_str).unwrap_or("");
                    let title = words.get(2).map(String::as_str);
                    let _ = rt.desktop().gui_list_modify_col(number, col, options, title);
                    Value::Text("".into())
                }
                "deletecol" => {
                    let Some(target) = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.DeleteCol",
                        line,
                    )?
                    else {
                        return Err(fail(
                            "Parameter #2 of Gui.ListView.Prototype.DeleteCol must not be omitted in this case."
                                .to_string(),
                        ));
                    };
                    if let Some(ok) = rt.desktop().gui_list_delete_col(number, target) {
                        if !ok {
                            return Err(fail("Failed".to_string()));
                        }
                        Value::Text("".into())
                    } else {
                        let current = super::object_get_slot(this, "__lv_cols")
                            .and_then(|v| match v {
                                Value::Int(n) => Some(n),
                                _ => None,
                            })
                            .unwrap_or(0);
                        if target >= 1 && target <= current {
                            super::object_set_slot(this, "__lv_cols", Value::Int(current - 1));
                            Value::Text("".into())
                        } else {
                            return Err(fail("Failed".to_string()));
                        }
                    }
                }
                "delete" => {
                    match strict_optional_int_arg(arguments, 0, "Gui.ListView.Prototype.Delete", line)? {
                        None => {
                            let _ = rt.desktop().gui_list_delete(number, 0);
                            Value::Text("".into())
                        }
                        Some(row) if row < 1 => {
                            return Err(fail(
                                "Parameter #1 of Gui.ListView.Prototype.Delete is invalid."
                                    .to_string(),
                            ));
                        }
                        Some(row) => {
                            let _ = rt.desktop().gui_list_delete(number, row);
                            Value::Text("".into())
                        }
                    }
                }
                "gettext" => {
                    let row = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.GetText",
                        line,
                    )?
                    .unwrap_or(0);
                    if row < 0 {
                        return Err(fail(
                            "Parameter #1 of Gui.ListView.Prototype.GetText is invalid."
                                .to_string(),
                        ));
                    }
                    let col = strict_optional_int_arg(
                        arguments,
                        1,
                        "Gui.ListView.Prototype.GetText",
                        line,
                    )?
                    .unwrap_or(1);
                    if col < 1 {
                        return Err(fail(
                            "Parameter #2 of Gui.ListView.Prototype.GetText is invalid."
                                .to_string(),
                        ));
                    }
                    if row == 0 {
                        let col_count = rt.desktop().gui_list_column_count(number).or_else(|| {
                            super::object_get_slot(this, "__lv_cols").and_then(|v| match v {
                                Value::Int(n) => Some(n),
                                _ => None,
                            })
                        });
                        if let Some(cols) = col_count
                            && col > cols
                        {
                            return Err(fail("Failed".to_string()));
                        }
                    } else if let Ok(rows) = rt.desktop().gui_list_count(number)
                        && row > rows
                    {
                        return Err(fail("Failed".to_string()));
                    }
                    rt.desktop()
                        .gui_list_text(number, row, col)
                        .map(Value::text)
                        .map_err(fail)?
                }
                "getcontent" => {
                    let selected = words
                        .first()
                        .map(|w| w.eq_ignore_ascii_case("selected"))
                        .unwrap_or(false);
                    rt.desktop()
                        .gui_list_content(number, selected)
                        .map(Value::text)
                        .map_err(fail)?
                }
                "modify" => {
                    let Some(row) = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.Modify",
                        line,
                    )?
                    else {
                        return Err(fail(
                            "Parameter #2 of Gui.ListView.Prototype.Modify must not be omitted in this case."
                                .to_string(),
                        ));
                    };
                    if row < 0 {
                        return Err(fail(
                            "Parameter #1 of Gui.ListView.Prototype.Modify is invalid."
                                .to_string(),
                        ));
                    }
                    rt.desktop()
                        .gui_list_modify_with_options(
                            number,
                            row,
                            words.get(1).map(String::as_str).unwrap_or(""),
                            words.get(2..).unwrap_or(&[]),
                        )
                        .map(|_| Value::Text("".into()))
                        .map_err(fail)?
                }
                "getnext" => {
                    let start = strict_optional_int_arg(
                        arguments,
                        0,
                        "Gui.ListView.Prototype.GetNext",
                        line,
                    )?
                    .unwrap_or(0);
                    let mode = arguments
                        .get(1)
                        .filter(|v| !matches!(v, Value::Unset | Value::Skipped))
                        .map(|v| v.to_text())
                        .unwrap_or_default();
                    let trimmed = mode.trim().to_ascii_lowercase();
                    if !matches!(trimmed.as_str(), "" | "c" | "checked" | "f" | "focused") {
                        return Err(fail(
                            "Parameter #2 of Gui.ListView.Prototype.GetNext is invalid.".to_string(),
                        ));
                    }
                    rt.desktop()
                        .gui_list_next_with_mode(number, start, &trimmed)
                        .map(Value::Int)
                        .map_err(fail)?
                }
                "setimagelist" => {
                    let list = arguments
                        .first()
                        .and_then(|v| v.to_number())
                        .map(|n| n as i64)
                        .unwrap_or(0);
                    let icon_type = arguments
                        .get(1)
                        .and_then(|v| v.to_number())
                        .map(|n| n as i64)
                        .unwrap_or(1);
                    // LVM_SETIMAGELIST = 0x1003; wParam: 0=LVSIL_NORMAL, 1=LVSIL_SMALL, 2=LVSIL_STATE
                    let hwnd = super::object_get_slot(this, "hwnd")
                        .and_then(|v| v.to_number())
                        .map(|n| n as i64)
                        .unwrap_or(0);
                    let prev = if hwnd != 0 {
                        rt.desktop()
                            .send_a_message(hwnd, 0x1003, icon_type, list)
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    super::object_set_slot(this, &format!("__lv_il_{icon_type}"), Value::Int(list));
                    Value::Int(prev)
                }
                _ => return Ok(None),
            };
            Ok(Some(value))
        })();
        match outcome {
            Ok(Some(value)) => return Some(Ok(value)),
            Err(err) => return Some(Err(err)),
            Ok(None) => {
                if rt.desktop().carries_the_gui()
                    && let Some(res) = the_control_method(class, method, this, arguments, rt, line)
                {
                    return Some(res);
                }
                return Some(Err(refused_in_dialect(
                    class,
                    method,
                    line,
                    rt.desktop().carries_the_gui(),
                    rt.dialect().the_struct_keyword_is_known(),
                )?));
            }
        }
    }
    // The methods of a `Gui.TreeView`: items with a parent, walked by ids.
    // Measured on the binary of v2.0.19. `SetText`, `SetIcon`,
    // `SetImageList` and `SetParts` are in the extracted table but the binary
    // has no such methods -- the table was read at the wrong place -- so they
    // keep the refusal below.
    if class.eq_ignore_ascii_case("gui.treeview") {
        let number = super::the_number_of_a_control(this).unwrap_or(0);
        let words: Vec<String> = arguments.iter().map(|value| value.to_text()).collect();
        let number_at =
            |index: usize| -> i64 { words.get(index).and_then(|w| w.parse().ok()).unwrap_or(0) };
        let item = number_at(0);
        let outcome: Result<Value, String> = match method.to_lowercase().as_str() {
            // `Add(Text, Parent, Options)`
            "add" => rt
                .desktop()
                .gui_tree_add(
                    number,
                    words.first().map(String::as_str).unwrap_or(""),
                    number_at(1),
                    words.get(2).map(String::as_str).unwrap_or(""),
                )
                .map(Value::Int),
            "get" => {
                let attr = words.get(1).map(String::as_str).unwrap_or("");
                if item <= 0 {
                    Ok(Value::Int(0))
                } else {
                    rt.desktop()
                        .gui_tree_get(number, item, attr)
                        .map(|matched| Value::Int(if matched { item } else { 0 }))
                }
            }
            "getcount" => rt.desktop().gui_tree_count(number).map(Value::Int),
            "gettext" => rt.desktop().gui_tree_text(number, item).map(Value::text),
            "getnext" => {
                let mode = words.get(1).map(String::as_str).unwrap_or("");
                rt.desktop()
                    .gui_tree_next(number, item, mode)
                    .map(Value::Int)
            }
            "getparent" | "getchild" | "getprev" => {
                let relation = &method.to_lowercase()[3..];
                rt.desktop()
                    .gui_tree_relation(number, item, relation)
                    .map(Value::Int)
            }
            "getselection" => rt.desktop().gui_tree_selection(number).map(Value::Int),
            "modify" => {
                let new_text = arguments
                    .get(2)
                    .filter(|v| !matches!(v, Value::Unset))
                    .map(|v| v.to_text());
                rt.desktop()
                    .gui_tree_modify_text(
                        number,
                        item,
                        words.get(1).map(String::as_str).unwrap_or(""),
                        new_text.as_deref(),
                    )
                    .map(Value::Int)
            }
            "delete" => rt.desktop().gui_tree_delete(number, item).map(Value::Int),
            "setimagelist" => {
                let list = arguments
                    .first()
                    .and_then(|v| v.to_number())
                    .map(|n| n as i64)
                    .unwrap_or(0);
                let icon_type = arguments
                    .get(1)
                    .and_then(|v| v.to_number())
                    .map(|n| n as i64)
                    .unwrap_or(0);
                // TVM_SETIMAGELIST = 0x1109; wParam: 0=TVSIL_NORMAL, 2=TVSIL_STATE
                let hwnd = super::object_get_slot(this, "hwnd")
                    .and_then(|v| v.to_number())
                    .map(|n| n as i64)
                    .unwrap_or(0);
                let prev = if hwnd != 0 {
                    rt.desktop()
                        .send_a_message(hwnd, 0x1109, icon_type, list)
                        .unwrap_or(0)
                } else {
                    0
                };
                super::object_set_slot(this, &format!("__tv_il_{icon_type}"), Value::Int(list));
                Ok(Value::Int(prev))
            }
            _ => {
                if rt.desktop().carries_the_gui()
                    && let Some(outcome) = the_control_method(class, method, this, arguments, rt, line)
                    {
                        return Some(outcome);
                    }
                return Some(Err(refused_in_dialect(
                    class,
                    method,
                    line,
                    rt.desktop().carries_the_gui(),
                    rt.dialect().the_struct_keyword_is_known(),
                )?));
            }
        };
        return Some(outcome.map_err(|reason| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        }));
    }
    // A desktop that makes the windows of the script carries the family:
    // the methods of the `Gui` go to it, and the ones it does not answer
    // keep the refusal below.
    if class.eq_ignore_ascii_case("gui") && rt.desktop().carries_the_gui() {
        // Every method of a `Gui` but the `Destroy` needs the window of it:
        // a `Gui` whose window was destroyed answers "Gui has no window."
        if !method.eq_ignore_ascii_case("destroy")
            && !method.eq_ignore_ascii_case("__new")
            && let Err(failure) = the_window_is_used(this, rt, line) {
                return Some(Err(failure));
            }
        if let Some(outcome) = the_gui_method(method, this, arguments, rt, line) {
            return Some(outcome);
        }
    }
    if (class.eq_ignore_ascii_case("menu")
        || class.eq_ignore_ascii_case("menubar")
        || class.eq_ignore_ascii_case("gui.menu"))
        && rt.desktop().carries_the_gui()
    {
        if matches!(
            method.to_lowercase().as_str(),
            "clickcount" | "default" | "handle"
        ) {
            return None;
        }
        if let Some(outcome) = the_menu_method(method, this, arguments, rt, line) {
            return Some(outcome);
        }
    }
    if class.eq_ignore_ascii_case("gui.statusbar") && rt.desktop().carries_the_gui() {
        let number = super::the_number_of_a_control(this).unwrap_or(0);
        let fail = |reason: String| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        };
        match method.to_lowercase().as_str() {
            "settext" => {
                let text = arguments.first().map(|v| v.to_text()).unwrap_or_default();
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let part = strict_optional_int_arg(
                        arguments,
                        1,
                        "Gui.StatusBar.Prototype.SetText",
                        line,
                    )?
                    .unwrap_or(1);
                    if !(1..=256).contains(&part) {
                        let msg = if part == 0 && arguments.get(2).is_none() {
                            "Parameter #3 of Gui.StatusBar.Prototype.SetText must not be omitted in this case."
                        } else {
                            "Parameter #3 of Gui.StatusBar.Prototype.SetText is invalid."
                        };
                        return Err(fail(msg.to_string()));
                    }
                    let style = strict_optional_int_arg(
                        arguments,
                        2,
                        "Gui.StatusBar.Prototype.SetText",
                        line,
                    )?
                    .unwrap_or(0);
                    let parts_count = super::object_get_slot(this, "__sb_parts")
                        .and_then(|v| match v {
                            Value::Int(n) => Some(n),
                            _ => None,
                        })
                        .unwrap_or(1);
                    if part != 256 && part > parts_count {
                        return Err(fail("Failed".to_string()));
                    }
                    rt.desktop()
                        .gui_status_text_part(number, &text, part, style)
                        .map_err(fail)?;
                    super::object_set_slot(
                        this,
                        &format!("__sb_text_{part}"),
                        Value::Text(text.into()),
                    );
                    Ok(Value::Text("".into()))
                })();
                return Some(outcome);
            }
            "setparts" => {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let mut widths = Vec::with_capacity(arguments.len());
                    for arg in arguments {
                        let Ok(num) = arg.to_number_strict() else {
                            return Err(the_type_failure(
                                1,
                                "Gui.StatusBar.Prototype.SetParts",
                                TypeName::Number,
                                arg,
                                line,
                            ));
                        };
                        widths.push(num as i32);
                    }
                    let count = if widths.is_empty() {
                        1
                    } else {
                        (widths.len() + 1).min(256) as i64
                    };
                    let desktop_hwnd = rt.desktop().gui_status_parts(number, &widths).map_err(fail)?;
                    super::object_set_slot(this, "__sb_parts", Value::Int(count));
                    Ok(super::object_get_slot(this, "hwnd").unwrap_or(Value::Int(desktop_hwnd)))
                })();
                return Some(outcome);
            }
            "seticon" => {
                let filename = arguments.first().map(|v| v.to_text()).unwrap_or_default();
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let icon_num = strict_optional_int_arg(
                        arguments,
                        1,
                        "Gui.StatusBar.Prototype.SetIcon",
                        line,
                    )?
                    .unwrap_or(1);
                    let part = strict_optional_int_arg(
                        arguments,
                        2,
                        "Gui.StatusBar.Prototype.SetIcon",
                        line,
                    )?
                    .unwrap_or(1);
                    if !(1..=256).contains(&part) {
                        return Err(fail(
                            "Parameter #3 of Gui.StatusBar.Prototype.SetIcon is invalid."
                                .to_string(),
                        ));
                    }
                    rt.desktop()
                        .gui_status_icon(number, &filename, icon_num, part)
                        .map(Value::Int)
                        .map_err(fail)
                })();
                return Some(outcome);
            }
            _ => {}
        }
    }
    if class.to_lowercase().starts_with("gui.")
        && !class.eq_ignore_ascii_case("gui.menu")
        && rt.desktop().carries_the_gui()
        && let Some(outcome) = the_control_method(class, method, this, arguments, rt, line) {
            return Some(outcome);
        }
    if rt.desktop().carries_the_gui() {
        let lower = method.to_lowercase();
        if class.eq_ignore_ascii_case("gui")
            && matches!(
                lower.as_str(),
                "hwnd"
                    | "title"
                    | "name"
                    | "focusedctrl"
                    | "backcolor"
                    | "marginx"
                    | "marginy"
                    | "menubar"
                    | "fonthandle"
            )
        {
            if rt.dialect().the_struct_keyword_is_known()
                && matches!(lower.as_str(), "backcolor" | "menubar")
                && super::object_get_slot(this, &lower).is_none()
            {
                let spelled = if lower == "backcolor" {
                    "BackColor"
                } else {
                    "MenuBar"
                };
                return Some(Err(RuntimeFailure::Detailed(
                    RuntimeError {
                        message: "No value was returned.".to_string(),
                        line,
                    },
                    Detail {
                        what: String::new(),
                        extra: spelled.to_string(),
                    },
                )));
            }
            return None;
        }
        if class.to_lowercase().starts_with("gui.")
            && !class.eq_ignore_ascii_case("gui.menu")
            && CONTROL_PROPERTIES
                .iter()
                .any(|(prop, _)| prop.eq_ignore_ascii_case(&lower))
        {
            return None;
        }
    }
    Some(Err(refused_in_dialect(
        class,
        method,
        line,
        rt.desktop().carries_the_gui(),
        rt.dialect().the_struct_keyword_is_known(),
    )?))
}

/// The number that names the menu of a `Menu` object.
fn the_menu_id(this: &Value) -> Option<u64> {
    if let Value::Object(object) = this
        && let Some(property) = object.borrow().properties.get("menu id")
            && let Value::Int(number) = property.value {
                return Some(number as u64);
            }
    None
}

fn the_menu_callback_name(value: Option<&Value>) -> String {
    match value {
        Some(Value::Object(object)) => {
            let borrowed = object.borrow();
            if borrowed.class == "menu" || borrowed.class == "menubar" || borrowed.class == "gui.menu" {
                String::new()
            } else {
                borrowed
                    .value_of("name")
                    .map(|v| v.to_text())
                    .unwrap_or_default()
            }
        }
        Some(value) => value.to_text(),
        None => String::new(),
    }
}

/// Validate the callback/submenu argument to `Menu.Add` or `Menu.Insert`.
fn validate_menu_target(
    owner: &str,
    param_omitted: usize,
    param_type: usize,
    is_separator: bool,
    target: Option<&Value>,
    rt: &mut Runtime,
    line: u32,
) -> Result<Option<Value>, RuntimeFailure> {
    let target = target.filter(|v| !matches!(v, Value::Unset | Value::Skipped));
    if is_separator {
        if let Some(val) = target {
            if !matches!(val, Value::Object(_)) {
                return Err(the_type_failure(param_type, owner, TypeName::Object, val, line));
            }
            return Err(the_failure_of_an_argument(
                "Invalid parameter(s).".to_string(),
                owner,
                val,
                line,
            ));
        }
        return Ok(None);
    }
    let Some(val) = target else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: format!("Parameter #{param_omitted} of {owner} must not be omitted in this case."),
            line,
        }));
    };
    let Value::Object(obj) = val else {
        return Err(the_type_failure(param_type, owner, TypeName::Object, val, line));
    };
    let class = obj.borrow().class.to_lowercase();
    if !matches!(class.as_str(), "menu" | "menubar" | "gui.menu")
        && !matches!(
            rt.base_method(val, "hasmethod", &[Value::Text("Call".into())], line),
            Some(Ok(Value::Int(1)))
        )
    {
        return Err(crate::classes::named(rt.no_method(val, "Call", line), owner));
    }
    Ok(Some(val.clone()))
}

/// The methods of the `Menu` that a desktop which makes windows carries.
///
/// `None` means the method is not one of them: the caller keeps the
/// refusal of the family.
fn the_menu_method(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let id = the_menu_id(this)?;
    crate::classes::menu::ensure_state(this);
    let lower = method.to_lowercase();
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    let text_at = |index: usize| {
        arguments
            .get(index)
            .filter(|v| !matches!(v, Value::Unset | Value::Skipped))
            .map(|v| v.to_text())
            .unwrap_or_default()
    };
    match lower.as_str() {
        "add" => {
            let name = text_at(0);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let target = validate_menu_target(
                    "Menu.Prototype.Add",
                    2,
                    3,
                    name.is_empty(),
                    arguments.get(1),
                    rt,
                    line,
                )?;
                let cb_name = the_menu_callback_name(target.as_ref());
                let (was_update, pos) =
                    crate::classes::menu::add_item(this, &name, target.as_ref(), line)?;
                let rtl = arguments
                    .get(2)
                    .map(|value| value.to_text().to_uppercase().contains("RTL"))
                    .unwrap_or(false);
                if was_update {
                    let _ = rt
                        .desktop()
                        .menu_update(id, &format!("{}&", pos + 1), &cb_name);
                } else if rtl && rt.dialect().the_struct_keyword_is_known() {
                    rt.desktop()
                        .menu_add_rtl(id, &name, &cb_name, true)
                        .map_err(fail)?;
                } else {
                    rt.desktop().menu_add(id, &name, &cb_name).map_err(fail)?;
                }
                if let Some(sub_id) = target.as_ref().and_then(the_menu_id) {
                    let _ = rt
                        .desktop()
                        .menu_set_submenu(id, &format!("{}&", pos + 1), sub_id);
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "insert" => {
            let above = text_at(0);
            let name = text_at(1);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let target = validate_menu_target(
                    "Menu.Prototype.Insert",
                    3,
                    4,
                    name.is_empty(),
                    arguments.get(2),
                    rt,
                    line,
                )?;
                let cb_name = the_menu_callback_name(target.as_ref());
                let pos = crate::classes::menu::insert_item(
                    this,
                    &above,
                    &name,
                    target.as_ref(),
                    line,
                )?;
                let desktop_above = if above.is_empty() {
                    String::new()
                } else {
                    format!("{}&", pos + 1)
                };
                let _ = rt
                    .desktop()
                    .menu_insert(id, &name, &cb_name, &desktop_above);
                if let Some(sub_id) = target.as_ref().and_then(the_menu_id) {
                    let _ = rt
                        .desktop()
                        .menu_set_submenu(id, &format!("{}&", pos + 1), sub_id);
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "addstandard" => {
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                if crate::classes::menu::add_standard(this, line)? {
                    for (name, callback) in crate::classes::menu::V2_STANDARD_ITEMS {
                        let _ = rt.desktop().menu_add(id, name, callback);
                    }
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "delete" => {
            let selector = text_at(0);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                if arguments.is_empty() || selector.is_empty() {
                    crate::classes::menu::delete_all(this, line)?;
                    let _ = rt.desktop().menu_delete_all(id);
                } else {
                    let pos = crate::classes::menu::delete_item(this, &selector, line)?;
                    let _ = rt.desktop().menu_delete(id, &format!("{}&", pos + 1));
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "rename" => {
            let selector = text_at(0);
            let new_name = text_at(1);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let pos = crate::classes::menu::rename_item(this, &selector, &new_name, line)?;
                let _ = rt
                    .desktop()
                    .menu_rename(id, &format!("{}&", pos + 1), &new_name);
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "enable" | "disable" => {
            let selector = text_at(0);
            let on = lower == "enable";
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let pos = crate::classes::menu::set_enabled(this, &selector, on, line)?;
                let _ = rt.desktop().menu_enable(id, &format!("{}&", pos + 1), on);
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "check" | "uncheck" => {
            let selector = text_at(0);
            let on = lower == "check";
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let pos = crate::classes::menu::set_checked(this, &selector, on, line)?;
                let _ = rt.desktop().menu_check(id, &format!("{}&", pos + 1), on);
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "togglecheck" => {
            let selector = text_at(0);
            let answer_with_state = rt.dialect().the_struct_keyword_is_known();
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let (pos, checked) = crate::classes::menu::toggle_checked(this, &selector, line)?;
                let _ = rt
                    .desktop()
                    .menu_check(id, &format!("{}&", pos + 1), checked);
                Ok(if answer_with_state {
                    Value::Int(checked as i64)
                } else {
                    Value::Text("".into())
                })
            })();
            Some(outcome)
        }
        "toggleenable" => {
            let selector = text_at(0);
            let answer_with_state = rt.dialect().the_struct_keyword_is_known();
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let (pos, enabled) = crate::classes::menu::toggle_enabled(this, &selector, line)?;
                let _ = rt
                    .desktop()
                    .menu_enable(id, &format!("{}&", pos + 1), enabled);
                Ok(if answer_with_state {
                    Value::Int(enabled as i64)
                } else {
                    Value::Text("".into())
                })
            })();
            Some(outcome)
        }
        "setcolor" => {
            let color = text_at(0);
            let single = arguments
                .get(1)
                .map(|v| v.to_number().unwrap_or(0.0) != 0.0)
                .unwrap_or(false);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                crate::classes::menu::set_color(this, &color, single, line)?;
                let _ = rt.desktop().menu_set_color(id, &color, single);
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "seticon" => {
            let selector = text_at(0);
            let file = text_at(1);
            let icon_num = arguments
                .get(2)
                .and_then(|v| v.to_number())
                .map(|n| n as i64)
                .unwrap_or(1);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let (pos, _) = crate::classes::menu::resolve_item(this, &selector, line)?;
                let _ = rt
                    .desktop()
                    .menu_set_icon(id, &format!("{}&", pos + 1), &file, icon_num);
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "show" => {
            let wait = arguments
                .iter()
                .any(|value| value.to_text().to_uppercase().contains("WAIT"));
            let coords = match (
                arguments.first().and_then(|v| v.to_number()),
                arguments.get(1).and_then(|v| v.to_number()),
            ) {
                (Some(x), Some(y)) => Some((x as i32, y as i32)),
                _ => None,
            };
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let callback = if let Some((x, y)) = coords {
                    rt.desktop().menu_show_at(id, x, y).map_err(fail)?
                } else if rt.dialect().the_struct_keyword_is_known() {
                    rt.desktop().menu_show_wait(id, wait).map_err(fail)?
                } else {
                    rt.desktop().menu_show(id).map_err(fail)?
                };
                if let Some(name) = callback
                    && !name.is_empty()
                {
                    if let Some((target, pos)) =
                        crate::classes::menu::the_callback_of(this, &name, line)
                        && matches!(target, Value::Object(_))
                    {
                        let cb_args = [
                            Value::Text(name.clone().into()),
                            Value::Int(pos),
                            this.clone(),
                        ];
                        if let Some(res) =
                            crate::classes::func::call_the_value(&target, &cb_args, rt, line)
                        {
                            res?;
                        } else {
                            rt.call_named(&name, &[], line, crate::runtime::Route::Written)?;
                        }
                    } else {
                        rt.call_named(&name, &[], line, crate::runtime::Route::Written)?;
                    }
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        _ => None,
    }
}

/// The kind of control that an `Add` name spells, and its class.
///
/// The `AddText` is the `Text`, the `AddButton` is the `Button`, and so
/// on; the class is the nested class of the control that the language
/// gives it.
fn the_kind_of_an_add(method: &str) -> Option<(&'static str, &'static str)> {
    let answer = match method {
        "addtext" => ("Text", "gui.text"),
        "addbutton" => ("Button", "gui.button"),
        "addcheckbox" => ("CheckBox", "gui.checkbox"),
        "addradio" => ("Radio", "gui.radio"),
        "addgroupbox" => ("GroupBox", "gui.groupbox"),
        "addedit" => ("Edit", "gui.edit"),
        "addlistbox" => ("ListBox", "gui.listbox"),
        "addcombobox" => ("ComboBox", "gui.combobox"),
        "addddl" | "adddropdownlist" => ("DropDownList", "gui.ddl"),
        "addlistview" => ("ListView", "gui.listview"),
        "addtreeview" => ("TreeView", "gui.treeview"),
        "addstatusbar" => ("StatusBar", "gui.statusbar"),
        "adddatetime" => ("DateTime", "gui.datetime"),
        "addmonthcal" => ("MonthCal", "gui.monthcal"),
        "addhotkey" => ("Hotkey", "gui.hotkey"),
        "addlink" => ("Link", "gui.link"),
        "addtab" => ("Tab", "gui.tab"),
        "addtab2" => ("Tab2", "gui.tab"),
        "addtab3" => ("Tab3", "gui.tab"),
        "addpic" | "addpicture" => ("Pic", "gui.pic"),
        "addprogress" => ("Progress", "gui.progress"),
        "addslider" => ("Slider", "gui.slider"),
        "addupdown" => ("UpDown", "gui.updown"),
        "addactivex" => ("ActiveX", "gui.activex"),
        "addcustom" => ("Custom", "gui.custom"),
        _ => return None,
    };
    Some(answer)
}

/// The file an Edit control reads when its options carry `Filename`.
///
/// The v2.1 names the file in the options of the control: `Filename(path)`
/// keeps a path with spaces in it, and `Filename=path` is the short form.
/// The name is not case-sensitive, the way the other options are not. A
/// removed option (`-Filename`) and one without a path say nothing.
fn the_filename_of_an_edit(options: &str) -> Option<String> {
    for word in options.split([' ', '\t']) {
        let bare = word.strip_prefix('+').unwrap_or(word);
        let lower = bare.to_ascii_lowercase();
        let Some(tail) = lower.strip_prefix("filename") else {
            continue;
        };
        let path = if let Some(inside) = tail.strip_prefix('(') {
            let Some((name, close)) = inside.split_once(')') else {
                continue;
            };
            if !close.is_empty() {
                continue;
            }
            name
        } else {
            let Some(name) = tail.strip_prefix('=') else {
                continue;
            };
            name
        };
        if path.is_empty() {
            return None;
        }
        // `filename` is ASCII, so the byte offsets of the lower-case form
        // are the offsets of the word the script wrote. Both spellings put
        // one character -- `(` or `=` -- between the name and the path.
        let from = bare.len() - tail.len() + 1;
        return Some(bare[from..from + path.len()].to_string());
    }
    None
}

/// The class of the control that a kind names.
fn the_class_of_a_kind(kind: &str) -> &'static str {
    match kind.to_lowercase().as_str() {
        "text" => "gui.text",
        "button" => "gui.button",
        "checkbox" => "gui.checkbox",
        "radio" => "gui.radio",
        "groupbox" => "gui.groupbox",
        "edit" => "gui.edit",
        "listbox" => "gui.listbox",
        "combobox" => "gui.combobox",
        "ddl" | "dropdownlist" => "gui.ddl",
        "listview" => "gui.listview",
        "treeview" => "gui.treeview",
        "statusbar" => "gui.statusbar",
        "datetime" => "gui.datetime",
        "monthcal" => "gui.monthcal",
        "hotkey" => "gui.hotkey",
        "link" => "gui.link",
        "tab" | "tab2" | "tab3" => "gui.tab",
        "pic" | "picture" => "gui.pic",
        "progress" => "gui.progress",
        "slider" => "gui.slider",
        "updown" => "gui.updown",
        "activex" => "gui.activex",
        "custom" => "gui.custom",
        _ => "gui.control",
    }
}

/// The handle of the window of a `Gui` object.
///
/// It is `None` when the window was destroyed: measured on the binary of
/// v2.0.33 (`target/probes/win/g20.ahk` and `g22.ahk`), after the
/// `Destroy()` the members that need the window answer "Gui has no
/// window." -- the `Hwnd`, the `Title`, the `Show`, the `Add` and the
/// `OnEvent` -- and a `Destroy()` on it again is not an error.
fn the_handle_of_a_gui(this: &Value) -> Option<u64> {
    super::object_get_slot(this, "hwnd").and_then(|v| match v {
        Value::Int(n) if n > 0 => Some(n as u64),
        _ => None,
    })
}

/// The failure of a member of a `Gui` whose window is gone.
fn the_window_is_gone(line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: "Gui has no window.".to_string(),
        line,
    })
}

/// The window of a `Gui` object, selected on the desktop for the calls that
/// follow.
///
/// Every `Gui()` is a window of its own and the object keeps the handle of
/// it; the desktop talks to the window that was selected last, so a member
/// of an object selects the window of the object before it asks anything.
fn the_window_is_used(this: &Value, rt: &mut Runtime, line: u32) -> Result<u64, RuntimeFailure> {
    let handle = the_handle_of_a_gui(this).ok_or_else(|| the_window_is_gone(line))?;
    rt.desktop().gui_use(handle).map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    })?;
    Ok(handle)
}

/// The window of the `Gui` that made a control, selected on the desktop.
///
/// A control whose window was destroyed answers "The control is destroyed."
/// -- measured on the binary of v2.0.33 for the read of the `Value` and for
/// the `Gui` of it, while the `Name` is still answered.
fn the_window_of_a_control_is_used(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<u64, RuntimeFailure> {
    let gone = || {
        RuntimeFailure::Error(RuntimeError {
            message: "The control is destroyed.".to_string(),
            line,
        })
    };
    let Some(gui) = gui_of_control(rt, this) else {
        return Err(gone());
    };
    let handle = the_handle_of_a_gui(&gui).ok_or_else(gone)?;
    rt.desktop().gui_use(handle).map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    })?;
    Ok(handle)
}

/// The name of the type of a control the way the v2 answers it in `Type`.
///
/// Measured on the binary of v2.0.33: the control made as `DropDownList`
/// answers `DDL` in `Type`. The other names are the ones of the page of
/// the `Gui.Control` of the v2.
fn the_type_of_a_kind(kind: &str) -> String {
    match kind.to_lowercase().as_str() {
        "ddl" | "dropdownlist" => "DDL".to_string(),
        "pic" | "picture" => "Pic".to_string(),
        "tab" => "Tab".to_string(),
        "tab2" => "Tab2".to_string(),
        "tab3" => "Tab3".to_string(),
        "combobox" => "ComboBox".to_string(),
        "listbox" => "ListBox".to_string(),
        "checkbox" => "CheckBox".to_string(),
        "groupbox" => "GroupBox".to_string(),
        "listview" => "ListView".to_string(),
        "treeview" => "TreeView".to_string(),
        "statusbar" => "StatusBar".to_string(),
        "monthcal" => "MonthCal".to_string(),
        "datetime" => "DateTime".to_string(),
        "updown" => "UpDown".to_string(),
        "activex" => "ActiveX".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

/// Valid event names for `Gui.OnEvent`.
const GUI_EVENTS: &[&str] = &["close", "contextmenu", "dropfiles", "escape", "size"];

/// Valid event names for `Gui.Control.OnEvent`.
const CONTROL_EVENTS: &[&str] = &[
    "change",
    "click",
    "doubleclick",
    "colclick",
    "contextmenu",
    "focus",
    "losefocus",
    "itemcheck",
    "itemedit",
    "itemexpand",
    "itemfocus",
    "itemselect",
];

/// Register or unregister an event handler on a `Gui` or `Gui.Control` object.
///
/// The callbacks of an event are kept in the order of the registration, and
/// the first one that **answers a value** is the last one to run. Measured
/// on the binary of v2.0.33 (`target/probes/win/g22.ahk` and `g23.ahk`):
/// three callbacks of a `Close` run in that order; a callback that answers
/// `0`, `0.0` or `1` stops the ones after it, and one that answers the
/// empty text or nothing leaves them to run; a callback taken away with the
/// `0` does not run; and a name that is not an event is refused with
/// "Parameter #1 of Gui.Prototype.OnEvent is invalid.".
fn too_few_parameters_error(owner: &str, line: u32) -> RuntimeFailure {
    RuntimeFailure::Detailed(
        RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        },
        Detail {
            what: String::new(),
            extra: owner.to_string(),
        },
    )
}

fn required_event_params(class_lower: &str, owner: &str, event: &str) -> i64 {
    if owner == "Gui.Prototype.OnEvent" {
        return match event {
            "size" => 4,
            "dropfiles" => 5,
            "contextmenu" => 6,
            _ => 1,
        };
    }
    match event {
        "contextmenu" => 5,
        "click" if class_lower == "gui.link" => 3,
        "itemcheck" | "itemexpand" | "itemselect" => 3,
        _ => 2,
    }
}

fn validate_gui_callback(
    owner: &str,
    callback: &Value,
    required_params: i64,
    event_obj: Option<&Value>,
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let invalid_callback = || {
        the_failure_of_an_argument(
            "Invalid callback function.".to_string(),
            owner,
            &Value::Text("".into()),
            line,
        )
    };
    if let Value::Object(obj) = callback {
        let class = obj.borrow().class.to_lowercase();
        if class == "boundfunc" {
            if let Some((min, max, is_variadic)) =
                crate::hotkeys::boundfunc_remaining_arity(&obj.borrow())
            {
                let req = required_params as f64;
                if req < min || (!is_variadic && req > max) {
                    return Err(invalid_callback());
                }
            }
            return Ok(());
        }
        if matches!(class.as_str(), "func" | "closure") {
            if matches!(
                rt.base_method(
                    callback,
                    "hasmethod",
                    &[Value::Text("Call".into()), Value::Int(required_params)],
                    line,
                ),
                Some(Ok(Value::Int(0)))
            ) {
                return Err(invalid_callback());
            }
            return Ok(());
        }
        if !matches!(
            rt.base_method(callback, "hasmethod", &[Value::Text("Call".into())], line),
            Some(Ok(Value::Int(1)))
        ) {
            return Err(crate::classes::named(
                rt.no_method(callback, "Call", line),
                owner,
            ));
        }
        if matches!(
            rt.base_method(
                callback,
                "hasmethod",
                &[Value::Text("Call".into()), Value::Int(required_params)],
                line,
            ),
            Some(Ok(Value::Int(0)))
        ) {
            return Err(invalid_callback());
        }
        return Ok(());
    }
    if matches!(event_obj, Some(Value::Object(_))) {
        return Ok(());
    }
    Err(the_failure_of_an_argument(
        format!("Parameter #2 of {owner} is invalid."),
        owner,
        callback,
        line,
    ))
}

enum MessageTarget<'a> {
    Window(u64),
    Control(&'a str),
}

fn register_message_handler(
    owner: &str,
    target: MessageTarget<'_>,
    event_obj: Option<Value>,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    if arguments.len() < 2 {
        return Err(too_few_parameters_error(owner, line));
    }
    let message = match arguments[0].to_number_strict() {
        Ok(number) => number as i64,
        Err(_) => {
            return Err(the_type_failure(2, owner, TypeName::Number, &arguments[0], line));
        }
    };
    validate_gui_callback(owner, &arguments[1], 4, event_obj.as_ref(), rt, line)?;
    let callback = arguments[1].to_text();
    let on = arguments
        .get(2)
        .is_none_or(|value| rt.the_value_is_true(value));
    let outcome = match target {
        MessageTarget::Window(handle) => rt.desktop().gui_on_message(handle, message, &callback, on),
        MessageTarget::Control(control) => {
            rt.desktop()
                .gui_control_on_message(control, message, &callback, on)
        }
    };
    outcome.map_err(|reason| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    })?;
    Ok(Value::Text("".into()))
}

fn strict_optional_int_arg(
    arguments: &[Value],
    index: usize,
    owner: &str,
    line: u32,
) -> Result<Option<i64>, RuntimeFailure> {
    match arguments.get(index) {
        None | Some(Value::Unset | Value::Skipped) => Ok(None),
        Some(other) => match other.to_number_strict() {
            Ok(number) => Ok(Some(number as i64)),
            Err(_) => Err(the_type_failure(index + 2, owner, TypeName::Number, other, line)),
        },
    }
}

fn register_event_handler(
    class_lower: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let (owner, valid_events, event_obj) = if class_lower == "gui" {
        (
            "Gui.Prototype.OnEvent",
            GUI_EVENTS,
            super::object_get_slot(this, "__event_obj").filter(|v| !matches!(v, Value::Unset)),
        )
    } else {
        (
            "Gui.Control.Prototype.OnEvent",
            CONTROL_EVENTS,
            gui_of_control(rt, this)
                .and_then(|g| super::object_get_slot(&g, "__event_obj"))
                .filter(|v| !matches!(v, Value::Unset)),
        )
    };
    if arguments.len() < 2 {
        return Err(too_few_parameters_error(owner, line));
    }
    let event = arguments[0].to_text();
    let lower = event.to_lowercase();
    if !valid_events.iter().any(|known| *known == lower) {
        return Err(the_failure_of_an_argument(
            format!("Parameter #1 of {owner} is invalid."),
            owner,
            &Value::Text(event.into()),
            line,
        ));
    }
    let callback = &arguments[1];
    let required = required_event_params(class_lower, owner, &lower);
    validate_gui_callback(owner, callback, required, event_obj.as_ref(), rt, line)?;
    let add_remove = arguments
        .get(2)
        .and_then(|v| v.to_number())
        .map(|n| n as i64)
        .unwrap_or(1);
    let mut callbacks = the_callbacks_of(this, &lower);
    if add_remove < 0 {
        callbacks.retain(|held| !the_same_callback(held, callback));
    } else if add_remove == 0 {
        if let Some(at) = callbacks
            .iter()
            .position(|held| the_same_callback(held, callback))
        {
            callbacks.remove(at);
        }
    } else if !callbacks
        .iter()
        .any(|held| the_same_callback(held, callback))
    {
        callbacks.push(callback.clone());
    }
    let slot = format!("__event_{lower}");
    if callbacks.is_empty() {
        super::object_set_slot(this, &slot, Value::Text("".into()));
    } else {
        super::object_set_slot(this, &slot, crate::classes::array::of_items(callbacks));
    }
    Ok(Value::Text("".into()))
}

/// Whether two values are the same callback: the same object, or the same
/// name.
fn the_same_callback(first: &Value, second: &Value) -> bool {
    match (first, second) {
        (Value::Object(a), Value::Object(b)) => crate::runtime::SharedCell::ptr_eq(a, b),
        _ => first.to_text() == second.to_text(),
    }
}

/// The callbacks of an event of a `Gui` or of a control of one, in the order
/// of the registration.
pub(crate) fn the_callbacks_of(this: &Value, event: &str) -> Vec<Value> {
    let Some(held) = super::object_get_slot(this, &format!("__event_{event}")) else {
        return Vec::new();
    };
    let Value::Object(_) = &held else {
        return Vec::new();
    };
    let callbacks = crate::classes::array::the_items(&held);
    if callbacks.is_empty() {
        // A single callback is not an array.
        vec![held]
    } else {
        callbacks
    }
}

/// Whether the class of a control shows its items in `Text` and `Value`.
///
/// The list box, the drop-down list and the tab show the item that is
/// chosen; the combo box has an edit field, and its `Text` is the text of
/// that field.
fn the_control_shows_its_items(class: &str) -> bool {
    matches!(
        class.to_lowercase().as_str(),
        "gui.listbox" | "gui.ddl" | "gui.tab"
    )
}

/// The case method of the names of the items of a control.
///
/// The alpha.8 makes the v2.1 fold only ASCII; the v2 folds the locale.
fn the_item_case_method(rt: &Runtime) -> CaseMethod {
    if rt.dialect().the_struct_keyword_is_known() {
        CaseMethod::Ascii
    } else {
        CaseMethod::Locale
    }
}

/// Whether `text` starts with `wanted` under the case method.
fn the_text_starts_with(text: &str, wanted: &str, method: CaseMethod) -> bool {
    match method {
        CaseMethod::Ascii => text
            .to_ascii_lowercase()
            .starts_with(&wanted.to_ascii_lowercase()),
        CaseMethod::Exact => text.starts_with(wanted),
        CaseMethod::Locale => text.to_lowercase().starts_with(&wanted.to_lowercase()),
    }
}

/// The number of the item of a control that a value names, counted from
/// one.
///
/// A number names the place; a text names the first item that starts with
/// it, or the exact item when `exact` is set. The empty text is the number
/// zero, which takes the choice away, and `None` means that no item
/// answers the value.
fn the_number_of_an_item(
    items: &[String],
    value: &Value,
    exact: bool,
    rt: &Runtime,
) -> Option<i64> {
    if let Value::Int(number) = value {
        if *number < 0 || (*number as usize) > items.len() {
            return None;
        }
        return Some(*number);
    }
    if !matches!(value, Value::Text(_)) {
        return None;
    }
    let wanted = value.to_text();
    if wanted.is_empty() {
        return Some(0);
    }
    let method = the_item_case_method(rt);
    items
        .iter()
        .position(|item| {
            if exact {
                crate::runtime::the_same_text(item, &wanted, method)
            } else {
                the_text_starts_with(item, &wanted, method)
            }
        })
        .map(|place| place as i64 + 1)
}

/// Whether a control class derives from `Gui.List` (`ListBox`, `ComboBox`, `DDL`, `Tab`).
fn is_list_control_class(class: &str) -> bool {
    matches!(
        class.to_lowercase().as_str(),
        "gui.list" | "gui.listbox" | "gui.combobox" | "gui.ddl" | "gui.tab"
    )
}

/// Optional integer parameter from a method argument list.
fn optional_int_arg(arguments: &[Value], index: usize) -> Option<i64> {
    match arguments.get(index) {
        None | Some(Value::Unset) => None,
        Some(Value::Int(n)) => Some(*n),
        Some(Value::Float(n)) => Some(*n as i64),
        Some(Value::Text(t)) if t.trim().is_empty() => None,
        Some(other) => other.to_number().map(|n| n as i64),
    }
}

/// The methods of a `Gui.Control` (and `Gui.List`) that a desktop which makes windows carries.
fn the_control_method(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let lower = method.to_lowercase();
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    if is_list_control_class(class) {
        let number = super::the_number_of_a_control(this).unwrap_or(0);
        match lower.as_str() {
            "add" => {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let invalid = |got: &Value| {
                        the_failure_of_an_argument(
                            format!(
                                "Parameter #1 of Gui.List.Prototype.Add requires an Array, but received {}.",
                                crate::runtime::the_kind_of(got)
                            ),
                            "Gui.List.Prototype.Add",
                            got,
                            line,
                        )
                    };
                    let arg = arguments.first().ok_or_else(|| invalid(&Value::Unset))?;
                    let Value::Object(obj) = arg else {
                        return Err(invalid(arg));
                    };
                    if !matches!(obj.borrow().class.to_ascii_lowercase().as_str(), "array" | "uarray") {
                        return Err(invalid(arg));
                    }
                    for item in super::array::the_items(arg) {
                        rt.desktop()
                            .gui_combo_add(number, &item.to_text())
                            .map_err(fail)?;
                    }
                    Ok(Value::Text("".into()))
                })();
                return Some(outcome);
            }
            "delete" => {
                let idx = arguments
                    .first()
                    .filter(|v| !matches!(v, Value::Unset))
                    .map(|v| v.to_text())
                    .unwrap_or_default();
                return Some(
                    rt.desktop()
                        .gui_combo_delete(number, &idx)
                        .map(|_| Value::Text("".into()))
                        .map_err(fail),
                );
            }
            _ => {}
        }
    }
    match lower.as_str() {
        "onevent" => Some(register_event_handler(
            &class.to_lowercase(),
            this,
            arguments,
            rt,
            line,
        )),
        // The item of a list-shaped control is chosen by its number or by
        // its text (`source/script_gui.cpp:1404` of the alpha).
        "choose" => {
            if !matches!(
                class.to_lowercase().as_str(),
                "gui.listbox" | "gui.combobox" | "gui.ddl" | "gui.tab"
            ) {
                return None;
            }
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let number = super::the_number_of_a_control(this).ok_or_else(|| {
                    fail("the control is not a control of a window of the script".to_string())
                })?;
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                let Some(value) = arguments
                    .first()
                    .filter(|v| !matches!(v, Value::Unset | Value::Skipped))
                else {
                    return Err(fail(
                        "Parameter #2 of Gui.List.Prototype.Choose must not be omitted in this case."
                            .to_string(),
                    ));
                };
                let exact = arguments
                    .get(1)
                    .map(|value| rt.the_value_is_true(value))
                    .unwrap_or(false);
                let Some(index) = the_number_of_an_item(&items, value, exact, rt) else {
                    // Measured on AutoHotkey v2.0.33: `Choose` with no matching
                    // item raises `ValueError: Parameter #1 invalid.`.
                    return Err(fail("Parameter #1 invalid.".to_string()));
                };
                if index < 0 {
                    return Err(fail("Parameter #1 invalid.".to_string()));
                }
                rt.desktop()
                    .gui_control_select(number, index)
                    .map_err(fail)?;
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        // The tab of a tab control is used by its number or by its name
        // (`source/script_gui.cpp:989`).
        // Measured on v2.0.33: `Tab.UseTab(...)` selects which tab page
        // subsequent `Gui.Add` calls target (or 0 / omitted = outside the tab);
        // it does NOT change the tab control's currently displayed/selected tab
        // (`Tab.Choose(...)` does that).
        "usetab" => {
            if !class.eq_ignore_ascii_case("gui.tab") {
                return None;
            }
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let number = super::the_number_of_a_control(this).ok_or_else(|| {
                    fail("the control is not a control of a window of the script".to_string())
                })?;
                let value = arguments.first().cloned().unwrap_or(Value::Unset);
                let is_clear = matches!(value, Value::Unset)
                    || matches!(&value, Value::Int(0))
                    || matches!(&value, Value::Text(s) if s.is_empty());
                if is_clear {
                    super::object_set_slot(this, "__use_tab", Value::Int(0));
                    return Ok(Value::Text("".into()));
                }
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                let exact = arguments
                    .get(1)
                    .map(|value| rt.the_value_is_true(value))
                    .unwrap_or(false);
                let Some(index) = the_number_of_an_item(&items, &value, exact, rt) else {
                    return Err(fail("no tab of the control answers the value".to_string()));
                };
                if index < 0 {
                    return Err(fail("the number of the tab is not in the control".to_string()));
                }
                super::object_set_slot(this, "__use_tab", Value::Int(index));
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        // The v2.1 gives the control a handler of a message of its window,
        // as the alpha source registers one on the class of the control
        // (`source/script_gui.cpp:616`).
        "onmessage" => {
            if !rt.dialect().the_struct_keyword_is_known() {
                return None;
            }
            let event_obj = gui_of_control(rt, this)
                .and_then(|g| super::object_get_slot(&g, "__event_obj"))
                .filter(|v| !matches!(v, Value::Unset));
            let control = super::object_get_slot(this, "classnn")
                .map(|value| value.to_text())
                .unwrap_or_default();
            Some(register_message_handler(
                "Gui.Control.Prototype.OnMessage",
                MessageTarget::Control(&control),
                event_obj,
                arguments,
                rt,
                line,
            ))
        }
        // The cue banner belongs to the class of an edit and to the class
        // of a combo box, and to no other control
        // (`source/script_gui.cpp:653` and `:699` of the alpha).
        "setcue" => {
            if !rt.dialect().the_struct_keyword_is_known() {
                return None;
            }
            if !class.eq_ignore_ascii_case("gui.edit") && !class.eq_ignore_ascii_case("gui.combobox")
            {
                return None;
            }
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let cue = arguments
                    .first()
                    .map(|value| value.to_text().to_string())
                    .unwrap_or_default();
                let control = super::object_get_slot(this, "classnn")
                    .map(|value| value.to_text())
                    .unwrap_or_default();
                let handle = the_window_of_a_control_is_used(this, rt, line)?;
                rt.desktop()
                    .gui_set_cue(handle, &control, &cue)
                    .map_err(fail)?;
                Ok(Value::Int(0))
            })();
            Some(outcome)
        }
        "oncommand" | "onnotify" => {
            let code = arguments
                .first()
                .and_then(|v| v.to_number())
                .map(|n| n as i64)
                .unwrap_or(0);
            let Some(callback) = arguments.get(1) else {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: format!("Too few parameters passed to Gui.Control.Prototype.{method}."),
                    line,
                })));
            };
            let add_remove = arguments
                .get(2)
                .and_then(|v| v.to_number())
                .map(|n| n as i64)
                .unwrap_or(1);
            let slot = format!("__{}_{}", lower, code);
            if add_remove == 0 {
                super::object_set_slot(this, &slot, Value::Text("".into()));
            } else {
                super::object_set_slot(this, &slot, callback.clone());
            }
            Some(Ok(Value::Text("".into())))
        }
        "setfont" => {
            let options = arguments.first().map(|v| v.to_text()).unwrap_or_default();
            let font_name = arguments.get(1).map(|v| v.to_text()).unwrap_or_default();
            super::object_set_slot(this, "__font_options", Value::Text(options.clone().into()));
            super::object_set_slot(this, "__font_name", Value::Text(font_name.clone().into()));
            if rt.desktop().carries_the_gui()
                && let Some(number) = super::the_number_of_a_control(this)
                && number > 0
            {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let handle = the_window_of_a_control_is_used(this, rt, line)?;
                    rt.desktop()
                        .gui_control_font(handle, number, &options, &font_name)
                        .map_err(fail)?;
                    Ok(Value::Text("".into()))
                })();
                return Some(outcome);
            }
            Some(Ok(Value::Text("".into())))
        }
        "focus" => {
            let number = super::the_number_of_a_control(this).unwrap_or(0);
            Some(
                rt.desktop()
                    .gui_focus(number)
                    .map(|_| Value::Text("".into()))
                    .map_err(fail),
            )
        }
        "getpos" => {
            let number = super::the_number_of_a_control(this).unwrap_or(0);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                for index in 0..4 {
                    if let Some(value) = arguments.get(index) {
                        if matches!(value, Value::Unset | Value::Reference(_))
                            || matches!(value, Value::Text(t) if t.is_empty())
                        {
                            continue;
                        }
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: crate::runtime::wants_a_reference(
                                index + 1,
                                "Gui.Control.Prototype.GetPos",
                                "a VarRef",
                                value,
                            ),
                            line,
                        }));
                    }
                }
                let (x, y, w, h) = rt.desktop().gui_control_pos(number).map_err(fail)?;
                for (index, val) in [x, y, w, h].iter().enumerate() {
                    if let Some(r @ Value::Reference(_)) = arguments.get(index) {
                        rt.write_reference(r, Value::Int(*val));
                    }
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "move" => {
            let number = super::the_number_of_a_control(this).unwrap_or(0);
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let x = optional_int_arg(arguments, 0);
                let y = optional_int_arg(arguments, 1);
                let w = optional_int_arg(arguments, 2);
                let h = optional_int_arg(arguments, 3);
                let ctrl_hwnd = super::object_get_slot(this, "hwnd")
                    .and_then(|v| v.to_number())
                    .map(|n| n as u64)
                    .unwrap_or(0);
                let win_hwnd = gui_of_control(rt, this)
                    .and_then(|g| super::object_get_slot(&g, "hwnd"))
                    .and_then(|v| v.to_number())
                    .map(|n| n as u64)
                    .unwrap_or(0);
                if ctrl_hwnd != 0
                    && rt
                        .desktop()
                        .control_move_hwnd(win_hwnd, ctrl_hwnd, x, y, w, h)
                        .is_ok()
                {
                    return Ok(Value::Text("".into()));
                }
                if w.is_some() || h.is_some() {
                    let (_, _, cur_w, cur_h) =
                        rt.desktop().gui_control_pos(number).unwrap_or((0, 0, 0, 0));
                    rt.desktop()
                        .gui_size(number, w.unwrap_or(cur_w), h.unwrap_or(cur_h))
                        .map_err(fail)?;
                }
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "opt" => {
            let options = arguments.first().map(|v| v.to_text()).unwrap_or_default();
            super::object_set_slot(this, "__ctrl_options", Value::Text(options.clone().into()));
            for word in options.split_whitespace() {
                if word.eq_ignore_ascii_case("altsubmit")
                    || word.eq_ignore_ascii_case("+altsubmit")
                {
                    super::object_set_slot(this, "__alt_submit", Value::Int(1));
                } else if word.eq_ignore_ascii_case("-altsubmit") {
                    super::object_set_slot(this, "__alt_submit", Value::Int(0));
                } else if class.eq_ignore_ascii_case("gui.listbox")
                    && (word.eq_ignore_ascii_case("multi")
                        || word.eq_ignore_ascii_case("+multi")
                        || word == "+8"
                        || word == "8")
                {
                    super::object_set_slot(this, "__multi", Value::Int(1));
                } else if class.eq_ignore_ascii_case("gui.listbox")
                    && (word.eq_ignore_ascii_case("-multi") || word == "-8")
                {
                    super::object_set_slot(this, "__multi", Value::Int(0));
                }
            }
            Some(Ok(Value::Text("".into())))
        }
        "redraw" => Some(Ok(Value::Text("".into()))),
        _ => None,
    }
}

/// Record a newly added control on the runtime's `Gui <-> Control` table
/// (kept outside object property tables to avoid reference cycles during JSON serialization).
fn track_control_on_gui(rt: &mut Runtime, handle: u64, gui: &Value, control: &Value) {
    rt.gui_controls
        .push((handle, gui.clone(), control.clone()));
}

/// Controls tracked on a `Gui` object.
fn controls_of_gui(rt: &Runtime, gui: &Value) -> Vec<Value> {
    rt.gui_controls
        .iter()
        .filter(|(_, g, _)| match (g, gui) {
            (Value::Object(a), Value::Object(b)) => crate::runtime::SharedCell::ptr_eq(a, b),
            _ => false,
        })
        .map(|(_, _, c)| c.clone())
        .collect()
}

/// Parent `Gui` object of a tracked control.
fn gui_of_control(rt: &Runtime, control: &Value) -> Option<Value> {
    rt.gui_controls
        .iter()
        .find(|(_, _, c)| match (c, control) {
            (Value::Object(a), Value::Object(b)) => crate::runtime::SharedCell::ptr_eq(a, b),
            _ => false,
        })
        .map(|(_, g, _)| g.clone())
}

/// Format the third parameter of `Gui.Add` / second of `Gui.Add*` (converting
/// Array item lists for list/tab controls into `|`-delimited strings).
fn the_text_of_add_control(kind: &str, value: Option<&Value>) -> String {
    let Some(val) = value else {
        return String::new();
    };
    if matches!(val, Value::Object(o) if o.borrow().class == "array") {
        let lower = kind.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "listbox" | "ddl" | "dropdownlist" | "combobox" | "tab" | "tab2" | "tab3"
        ) {
            return crate::classes::array::the_items(val)
                .iter()
                .map(|v| v.to_text())
                .collect::<Vec<_>>()
                .join("|");
        }
        if lower == "listview" {
            return String::new();
        }
    }
    val.to_text()
}

/// The methods of the `Gui` that a desktop which makes windows carries.
///
/// `None` means the method is not one of them: the caller keeps the
/// refusal of the family.
fn the_gui_method(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let lower = method.to_lowercase();
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    if lower == "__new" {
        return Some(the_new_gui(this, arguments, rt, line));
    }
    // The `Add` and the `AddText` and the rest: a control is made and the
    // object of it is answered.
    if lower == "add" || the_kind_of_an_add(&lower).is_some() {
        return Some(the_control_added_to_the_gui(
            &lower, this, arguments, rt, line, &fail,
        ));
    }
    match lower.as_str() {
        "show" => Some(the_shown_gui(this, arguments, rt, line, &fail)),
        "hide" => Some(the_hidden_gui(this, rt, line, &fail)),
        "minimize" | "maximize" | "restore" => {
            Some(the_mode_of_the_gui(&lower, this, rt, line, &fail))
        }
        "getpos" | "getclientpos" => Some(the_position_of_the_gui(
            &lower, this, arguments, rt, line, &fail,
        )),
        "flash" => {
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let handle = the_window_is_used(this, rt, line)?;
                let blink = arguments
                    .first()
                    .filter(|v| !matches!(v, Value::Unset))
                    .map(|v| rt.the_value_is_true(v))
                    .unwrap_or(true);
                rt.desktop().gui_flash(handle, blink).map_err(fail)?;
                Ok(Value::Text("".into()))
            })();
            Some(outcome)
        }
        "__enum" => {
            let pairs = controls_of_gui(rt, this)
                .into_iter()
                .map(|ctrl| {
                    let hwnd = super::object_get_slot(&ctrl, "hwnd").unwrap_or(Value::Int(0));
                    (hwnd, ctrl)
                })
                .collect();
            Some(Ok(crate::classes::enumerator::make(
                pairs,
                crate::classes::enumerator::Alone::TheValue,
            )))
        }
        "destroy" => Some(the_destroyed_gui(this, rt, line, &fail)),
        "opt" => Some(the_options_of_the_gui(this, arguments, rt, line)),
        "move" => Some(the_moved_gui(this, arguments, rt, line, &fail)),
        "submit" => Some(the_submitted_gui(this, arguments, rt, line, &fail)),
        "onevent" => Some(register_event_handler("gui", this, arguments, rt, line)),
        // The v2.1 registers a handler for a message of the window.
        "onmessage" => {
            if !rt.dialect().the_struct_keyword_is_known() {
                return None;
            }
            Some(the_message_of_the_gui(this, arguments, rt, line, &fail))
        }
        "setfont" => {
            let options = arguments.first().map(|v| v.to_text()).unwrap_or_default();
            let font_name = arguments.get(1).map(|v| v.to_text()).unwrap_or_default();
            super::object_set_slot(this, "__font_options", Value::Text(options.clone().into()));
            super::object_set_slot(this, "__font_name", Value::Text(font_name.clone().into()));
            if rt.desktop().carries_the_gui() {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let handle = the_window_is_used(this, rt, line)?;
                    rt.desktop()
                        .gui_font(handle, &options, &font_name)
                        .map_err(fail)?;
                    Ok(Value::Text("".into()))
                })();
                return Some(outcome);
            }
            Some(Ok(Value::Text("".into())))
        }
        _ => None,
    }
}

/// The `__new` of a `Gui`: the window is made, the properties of the
/// object it was made with are copied onto the one of the script, the
/// event object is kept, and the runtime remembers the window.
fn the_new_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let made = construct("gui", arguments, rt, line)?;
    if let (Value::Object(dst), Value::Object(src)) = (this, &made) {
        let mut dst_b = dst.borrow_mut();
        for (k, prop) in &src.borrow().properties {
            dst_b.properties.insert(k.clone(), prop.clone());
        }
    }
    if let Some(event_obj) = arguments.get(2) {
        super::object_set_slot(this, "__event_obj", event_obj.clone());
    }
    rt.remember_a_gui(this);
    Ok(this.clone())
}

/// The `Add` and the `AddText` and the rest: the control is made and
/// the object of it is answered.
/// 
/// The options are the ones of the `Gui, Add` of the v1, read by the
/// reader of the v1: the place and the size, the flags, the `v<Name>`
/// and the item that is chosen.
fn the_add_owner(lower: &str, kind_spelled: &str) -> String {
    match lower {
        "add" => "Gui.Prototype.Add".to_string(),
        "adddropdownlist" => "Gui.Prototype.AddDropDownList".to_string(),
        "addpicture" => "Gui.Prototype.AddPicture".to_string(),
        "addtab2" => "Gui.Prototype.AddTab2".to_string(),
        "addtab3" => "Gui.Prototype.AddTab3".to_string(),
        _ => format!("Gui.Prototype.Add{kind_spelled}"),
    }
}

fn the_control_added_to_the_gui(
    lower: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
    let (owner, kind, options, items_arg) = if lower == "add" {
        // `Add(ControlType, Options, Text)`.
        let kind = arguments.first().map(|v| v.to_text()).unwrap_or_default();
        let options = arguments.get(1).map(|v| v.to_text()).unwrap_or_default();
        ("Gui.Prototype.Add".to_string(), kind, options, arguments.get(2))
    } else {
        // `AddText(Options, Text)`.
        let (kind, _) = the_kind_of_an_add(lower).unwrap();
        let options = arguments.first().map(|v| v.to_text()).unwrap_or_default();
        (
            the_add_owner(lower, kind),
            kind.to_string(),
            options,
            arguments.get(1),
        )
    };
    let kind_lower = kind.to_ascii_lowercase();
    if matches!(
        kind_lower.as_str(),
        "listbox" | "ddl" | "dropdownlist" | "combobox" | "tab" | "tab2" | "tab3" | "listview"
    ) && let Some(val) = items_arg
        && !matches!(val, Value::Unset | Value::Skipped)
        && !matches!(val, Value::Object(o) if matches!(o.borrow().class.as_str(), "array" | "uarray"))
    {
        return Err(the_failure_of_an_argument(
            format!("Expected an Array but got {}.", crate::runtime::the_kind_of(val)),
            &owner,
            val,
            line,
        ));
    }
    let text = the_text_of_add_control(&kind, items_arg);
    let handle = the_window_is_used(this, rt, line)?;
    // The options are the ones of the `Gui, Add` of the v1, read by
    // the reader of the v1: the place and the size, the flags, the
    // `v<Name>` and the item that is chosen. Measured on the binary
    // of v2.0.33 (`target/probes/win/g20.ahk`): the `x`, the `y`,
    // the `w` and the `h` of the options are the place and the size
    // of the control, the `Checked` checks it, the `Disabled`
    // disables it and the `Hidden` hides it.
    let name = crate::core_ops::gui_options::gui_variable_option(&options);
    // Measured on AutoHotkey v2.0.33: adding a control with a `vName`
    // already assigned on the same Gui throws `Error: A control with
    // this name already exists.`.
    if !name.is_empty()
        && controls_of_gui(rt, this).iter().any(|ctrl| {
            super::the_property_of_a_control(ctrl, "name")
                .is_some_and(|existing| existing.eq_ignore_ascii_case(&name))
        })
    {
        return Err(fail("A control with this name already exists.".to_string()));
    }
    let kind_of_the_machine = crate::core_ops::gui_options::gui_control_kind(&kind);
    if kind_lower == "statusbar" && super::object_get_slot(this, "__has_statusbar").is_some() {
        return Err(fail("Too many status bars.".to_string()));
    }
    let style = crate::core_ops::gui_options::gui_add_style(
        &options,
        &kind_of_the_machine,
        &text,
    );
    let alt_submit = style.alt_submit;
    let is_multi_listbox = kind_of_the_machine == "listbox"
        && (style.add & (0x0008 | 0x0800)) != 0
        && (style.remove & (0x0008 | 0x0800)) == 0;
    let is_group_start = options
        .split_whitespace()
        .any(|w| w.eq_ignore_ascii_case("group") || w.eq_ignore_ascii_case("+group"));
    let place =
        crate::core_ops::gui_options::gui_add_placement(&options, &kind_of_the_machine);
    let dispatch_kind = if kind.eq_ignore_ascii_case("custom") {
        let Some(win32_class) = options.split_whitespace().find_map(|word| {
            (word.len() > 5 && word.get(..5).is_some_and(|h| h.eq_ignore_ascii_case("class")))
                .then(|| &word[5..])
        }) else {
            return Err(the_failure_of_an_argument(
                "A window class is required.".to_string(),
                &owner,
                &Value::Text("".into()),
                line,
            ));
        };
        format!("custom:{win32_class}")
    } else {
        kind.clone()
    };
    let (number, classnn) = rt
        .desktop()
        .gui_add_with_options(handle, &dispatch_kind, &name, &text, style, place)
        .map_err(|reason| {
            if reason.starts_with("the machine has no control of the kind ") {
                if kind.eq_ignore_ascii_case("activex") {
                    the_failure_of_an_argument(
                        "Can't create control.".to_string(),
                        &owner,
                        &Value::Text("".into()),
                        line,
                    )
                } else {
                    fail("Invalid control type.".to_string())
                }
            } else {
                fail(reason)
            }
        })?;
    // `AddListView(Options, ColumnsArray)`: insert each column title
    // from the array into the ListView control.
    if kind.eq_ignore_ascii_case("listview") {
        let col_arg = if lower == "add" {
            arguments.get(2)
        } else {
            arguments.get(1)
        };
        if let Some(col_val) = col_arg
            && matches!(col_val, Value::Object(o) if o.borrow().class == "array")
        {
            let items = crate::classes::array::the_items(col_val);
            for (idx, item) in items.iter().enumerate() {
                let title_text = item.to_text();
                let _ = rt.desktop().gui_list_insert_col(
                    number,
                    (idx + 1) as i64,
                    "",
                    Some(&title_text),
                );
            }
        }
    }
    // The `Hwnd` of a control is the handle of the machine --
    // measured on the binary of v2.0.33, the
    // `WinGetClass("ahk_id " ctrl.Hwnd)` answers the class of the
    // control -- and the number that names it inside its window is
    // kept apart. A desktop that gives a control no handle has the
    // number in both.
    let handle_of_the_control = rt
        .desktop()
        .gui_handle(number)
        .map(|handle| handle as u64)
        .ok()
        .filter(|handle| *handle > 0)
        .unwrap_or(number);
    let class = the_class_of_a_kind(&kind);
    let control = crate::classes::object_with(
        class,
        alloc::vec![
            ("hwnd", Value::Int(handle_of_the_control as i64)),
            ("__number", Value::Int(number as i64)),
            ("__alt_submit", Value::Int(i64::from(alt_submit))),
            ("__multi", Value::Int(i64::from(is_multi_listbox))),
            ("__group", Value::Int(i64::from(is_group_start))),
            ("classnn", Value::Text(classnn.into())),
            ("type", Value::Text(the_type_of_a_kind(&kind).into())),
            // The name of a control is the name of the script: it
            // is the `v<Name>` of the options.
            ("name", Value::Text(name.into())),
        ],
    );
    // The v2.1 reads a file named by the `Filename` option of an
    // Edit control and puts its text in the control, so that the
    // `Value` of it answers what the file carried. The v2 leaves
    // the options of a control alone.
    if rt.dialect().the_struct_keyword_is_known() && kind.eq_ignore_ascii_case("Edit") {
        let options = arguments
            .get(1)
            .map(|value| value.to_text())
            .unwrap_or_default();
        if let Some(path) = the_filename_of_an_edit(&options) {
            let text = crate::files::file_read(
                rt,
                &[Value::Text(path.clone().into())],
                line,
                0,
            )?;
            super::object_set_slot(&control, "filename", Value::Text(path.into()));
            rt.desktop()
                .gui_value(number, Some(&text.to_text()))
                .map_err(fail)?;
        }
    }
    track_control_on_gui(rt, handle, this, &control);
    if kind_lower == "statusbar" {
        super::object_set_slot(this, "__has_statusbar", Value::Int(1));
    }
    Ok(control)
}

/// The `Show` of a window: the place, the size, the hiding and the
/// mode are read from the options of the v1, and the event of the
/// window is recorded.
fn the_shown_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        let handle = the_window_is_used(this, rt, line)?;
        // Measured on the binary of v2.0.33: the `Show` of the v2.0
        // takes the options alone -- the `Show(, Title)` is refused
        // with "Too many parameters passed to function." -- and the
        // title is the second parameter in the alpha of the v2.1.
        let takes_the_title = rt.dialect().the_struct_keyword_is_known();
        let most = if takes_the_title { 2 } else { 1 };
        if arguments.len() > most {
            return Err(super::the_arity_failure(
                "gui",
                "show",
                "Too many parameters passed to function.",
                line,
            ));
        }
        let options = arguments
            .first()
            .filter(|value| !matches!(value, Value::Unset))
            .map(|value| value.to_text())
            .unwrap_or_default();
        // The options are the ones of the `Gui, Show` of the v1:
        // the place and the size, the hiding and the three modes.
        // Measured on the binary of v2.0.33
        // (`target/probes/win/g20.ahk`).
        let (x, y, width, height) =
            crate::core_ops::gui_options::gui_show_placement(&options);
        let centered = crate::core_ops::gui_options::gui_show_center(&options);
        the_show_options_are_known(&options, line)?;
        let (hide, mode) = match crate::core_ops::gui_options::gui_show_mode(&options) {
            crate::core_ops::gui_options::GuiShowMode::Hide => (true, ""),
            crate::core_ops::gui_options::GuiShowMode::Show => (false, ""),
            crate::core_ops::gui_options::GuiShowMode::ShowWithoutActivating => (false, "noactivate"),
            crate::core_ops::gui_options::GuiShowMode::Minimize => (false, "minimize"),
            crate::core_ops::gui_options::GuiShowMode::Maximize => (false, "maximize"),
            crate::core_ops::gui_options::GuiShowMode::Restore => (false, "restore"),
        };
        rt.desktop()
            .gui_window_is_shown(handle, x, y, width, height, hide, mode, centered)
            .map_err(fail)?;
        rt.record_gui_event(
            line,
            if hide { "hide" } else { "show" },
            &format!("hwnd:{handle}"),
            &options,
        );
        Ok(Value::Text("".into()))
}

/// The `Hide` of a window.
fn the_hidden_gui(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        the_window_is_used(this, rt, line)?;
        rt.desktop().gui_hide().map_err(fail)?;
        Ok(Value::Text("".into()))
}

/// The `Minimize`, the `Maximize` and the `Restore` of a window.
fn the_mode_of_the_gui(
    lower: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        the_window_is_used(this, rt, line)?;
        rt.desktop().gui_option(lower, true).map_err(fail)?;
        Ok(Value::Text("".into()))
}

/// The `GetPos` and the `GetClientPos` of a window: the geometry is
/// written into the references the caller gave, in the order of the
/// original -- x, y, width, height.
fn the_position_of_the_gui(
    lower: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        let owner = if lower == "getpos" {
            "Gui.Prototype.GetPos"
        } else {
            "Gui.Prototype.GetClientPos"
        };
        for index in 0..4 {
            if let Some(value) = arguments.get(index) {
                if matches!(value, Value::Unset | Value::Reference(_))
                    || matches!(value, Value::Text(t) if t.is_empty())
                {
                    continue;
                }
                return Err(RuntimeFailure::Error(RuntimeError {
                    message: crate::runtime::wants_a_reference(
                        index + 1,
                        owner,
                        "a VarRef",
                        value,
                    ),
                    line,
                }));
            }
        }
        let handle = the_window_is_used(this, rt, line)?;
        let geom = rt
            .desktop()
            .gui_window_geometry(handle, lower == "getclientpos")
            .map_err(fail)?
            .ok_or_else(|| fail("Target window not found.".to_string()))?;
        for (index, val) in [geom.x, geom.y, geom.width, geom.height].iter().enumerate() {
            if let Some(r @ Value::Reference(_)) = arguments.get(index) {
                rt.write_reference(r, Value::Int(*val));
            }
        }
        Ok(Value::Text("".into()))
}

/// The `Destroy` of a window: the window is taken away and the object
/// forgets its handle, so the members that need a window answer that
/// there is none. A `Destroy()` on a window that is already gone does
/// nothing.
fn the_destroyed_gui(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        // The window is taken away and the object forgets its handle:
        // from here the members that need the window answer that
        // there is none. A `Destroy()` on a window that is already
        // gone does nothing.
        if let Some(handle) = the_handle_of_a_gui(this) {
            rt.desktop().gui_use(handle).map_err(fail)?;
            rt.desktop().gui_destroy(handle).map_err(fail)?;
            rt.record_gui_event(line, "destroy", &format!("hwnd:{handle}"), "");
            super::object_set_slot(this, "hwnd", Value::Int(0));
        }
        rt.forget_a_gui(this);
        super::object_set_slot(this, "menubar", Value::Text("".into()));
        rt.prune_dead_menus();
        Ok(Value::Text("".into()))
}

/// The `Opt` of a window: the options of the v1 are applied to it.
fn the_options_of_the_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let options = arguments.first().map(|v| v.to_text()).unwrap_or_default();
        the_window_is_used(this, rt, line)?;
        let self_hwnd = super::object_get_slot(this, "hwnd")
            .and_then(|v| v.to_number())
            .map(|n| n as i64);
        the_options_are_applied(&options, rt, self_hwnd, line)?;
        Ok(Value::Text("".into()))
}

/// The `Move` of a window: the place and the size of the v1.
fn the_moved_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
        the_window_is_used(this, rt, line)?;
        let owner = "Gui.Prototype.Move";
        let x = strict_optional_int_arg(arguments, 0, owner, line)?;
        let y = strict_optional_int_arg(arguments, 1, owner, line)?;
        let w = strict_optional_int_arg(arguments, 2, owner, line)?;
        let h = strict_optional_int_arg(arguments, 3, owner, line)?;
        rt.desktop().gui_place(x, y, w, h).map_err(fail)?;
        Ok(Value::Text("".into()))
}

/// The `Submit` of a window: every control that submits a value is
/// read into an object keyed by the name of the control, and the
/// window is hidden unless the caller asked it to stay.
fn the_submitted_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
    let hide = arguments
        .first()
        .filter(|v| !matches!(v, Value::Unset))
        .map(|v| v.truthy())
        .unwrap_or(true);
        the_window_is_used(this, rt, line)?;
        if hide {
            rt.desktop().gui_hide().map_err(fail)?;
        }
        let result = crate::classes::object("object");
        let controls = controls_of_gui(rt, this);
        for (idx, ctrl) in controls.iter().enumerate() {
            let ctrl_class = match ctrl {
                Value::Object(obj) => obj.borrow().class.clone(),
                _ => String::new(),
            };
            if !the_control_submits_a_value(&ctrl_class) {
                continue;
            }
            let name =
                super::the_property_of_a_control(ctrl, "name").unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            if ctrl_class.eq_ignore_ascii_case("gui.radio") {
                let mut group_end = idx + 1;
                let mut any_named_following = false;
                while group_end < controls.len() {
                    let next_class = match &controls[group_end] {
                        Value::Object(obj) => obj.borrow().class.clone(),
                        _ => String::new(),
                    };
                    if !next_class.eq_ignore_ascii_case("gui.radio") {
                        break;
                    }
                    let next_group = super::object_get_slot(&controls[group_end], "__group")
                        .and_then(|v| match v {
                            Value::Int(n) => Some(n),
                            _ => None,
                        })
                        .unwrap_or(0);
                    if next_group != 0 {
                        break;
                    }
                    let next_name = super::the_property_of_a_control(&controls[group_end], "name")
                        .unwrap_or_default();
                    if !next_name.is_empty() {
                        any_named_following = true;
                    }
                    group_end += 1;
                }
                if !any_named_following {
                    let mut chosen = 0i64;
                    for (offset, member) in controls[idx..group_end].iter().enumerate() {
                        if let Some(num) = super::the_number_of_a_control(member)
                            && rt.desktop().gui_checked(num, None) == Ok(1)
                        {
                            chosen = (offset + 1) as i64;
                            break;
                        }
                    }
                    super::object_set_slot(
                        &result,
                        &name.to_lowercase(),
                        Value::Int(chosen),
                    );
                    continue;
                }
            }
            if let Some(num) = super::the_number_of_a_control(ctrl)
                && let Ok(val) = read_control_submit_value(ctrl, &ctrl_class, num, rt, line)
            {
                super::object_set_slot(&result, &name.to_lowercase(), val);
            }
        }
        Ok(result)
}

/// The `OnMessage` of a window that the v2.1 has: a handler is
/// registered for one message of the window.
fn the_message_of_the_gui(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
    _fail: &dyn Fn(String) -> RuntimeFailure,
) -> Result<Value, RuntimeFailure> {
    let event_obj =
        super::object_get_slot(this, "__event_obj").filter(|v| !matches!(v, Value::Unset));
    let handle = the_window_is_used(this, rt, line)?;
    register_message_handler(
        "Gui.Prototype.OnMessage",
        MessageTarget::Window(handle),
        event_obj,
        arguments,
        rt,
        line,
    )
}

/// Indexing a `Gui` object (`myGui["Name"]`, `myGui["Edit1"]`, `myGui[hwnd]`).
pub(crate) fn item(
    key: &Value,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !rt.desktop().carries_the_gui() {
        return Some(Err(refused_in_dialect(
            "gui",
            "__item",
            line,
            false,
            rt.dialect().the_struct_keyword_is_known(),
        )?));
    }
    let strip_ampersand = |s: &str| -> String {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(ch) = chars.next() {
            if ch == '&' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else {
                out.push(ch);
            }
        }
        out
    };
    let wanted_num = match key {
        Value::Int(n) => Some(*n as u64),
        _ => None,
    };
    let wanted_text = key.to_text();
    let controls = controls_of_gui(rt, this);
    for ctrl in &controls {
        if let Some(n) = wanted_num {
            if super::the_number_of_a_control(ctrl) == Some(n) {
                return Some(Ok(ctrl.clone()));
            }
            if super::object_get_slot(ctrl, "hwnd")
                .and_then(|v| v.to_number())
                .map(|h| h as u64)
                == Some(n)
            {
                return Some(Ok(ctrl.clone()));
            }
        }
        let name = super::the_property_of_a_control(ctrl, "name").unwrap_or_default();
        if !name.is_empty() && name.eq_ignore_ascii_case(&wanted_text) {
            return Some(Ok(ctrl.clone()));
        }
        let classnn = super::the_property_of_a_control(ctrl, "classnn").unwrap_or_default();
        if !classnn.is_empty() && classnn.eq_ignore_ascii_case(&wanted_text) {
            return Some(Ok(ctrl.clone()));
        }
    }
    // Second pass: match by control text/caption (with `&` mnemonics stripped,
    // e.g. `this["OK"]` matching a Button whose text is `"&OK"`), per AHK v2 docs.
    if !wanted_text.is_empty() {
        for ctrl in &controls {
            if let Some(number) = super::the_number_of_a_control(ctrl)
                && let Ok(text) = rt.desktop().gui_value(number, None)
                && !text.is_empty()
                && (text.eq_ignore_ascii_case(&wanted_text)
                    || strip_ampersand(&text).eq_ignore_ascii_case(&wanted_text))
            {
                return Some(Ok(ctrl.clone()));
            }
        }
    }
    // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40: indexing a missing
    // control throws `UnsetItemError: The specified control does not exist.`.
    Some(Err(RuntimeFailure::Error(RuntimeError {
        message: "The specified control does not exist.".to_string(),
        line,
    })))
}

/// A property of a class of the windows.
///
/// `None` means the name is not a property of this class: the runtime
/// then looks in the property table of the object.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if class.eq_ignore_ascii_case("gui") && rt.desktop().carries_the_gui() {
        match name.to_lowercase().as_str() {
            "title" => {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let handle = the_window_is_used(this, rt, line)?;
                    rt.desktop()
                        .gui_title(handle, None)
                        .map(Value::text)
                        .map_err(|reason| {
                            RuntimeFailure::Error(RuntimeError {
                                message: reason,
                                line,
                            })
                        })
                })();
                return Some(outcome);
            }
            "marginx" => {
                return Some(Ok(super::object_get_slot(this, "marginx")
                    .unwrap_or(Value::Int(10))));
            }
            "marginy" => {
                return Some(Ok(super::object_get_slot(this, "marginy")
                    .unwrap_or(Value::Int(6))));
            }
            "name" => {
                return Some(Ok(super::object_get_slot(this, "name")
                    .unwrap_or_else(|| Value::Text("".into()))));
            }
            "hwnd" => {
                let outcome = the_window_is_used(this, rt, line)
                    .map(|h| Value::Int(h as i64))
                    .map_err(|failure| match failure {
                        RuntimeFailure::Error(err) => RuntimeFailure::Detailed(
                            err,
                            Detail {
                                what: "Gui.Prototype.Hwnd.Get".to_string(),
                                extra: String::new(),
                            },
                        ),
                        other => other,
                    });
                return Some(outcome);
            }
            "backcolor" | "menubar" => {
                let lower = name.to_lowercase();
                if let Some(held) = super::object_get_slot(this, &lower) {
                    return Some(Ok(held));
                }
                if rt.dialect().the_struct_keyword_is_known() {
                    let extra = if lower == "backcolor" {
                        ".BackColor"
                    } else {
                        ".MenuBar"
                    };
                    return Some(Err(RuntimeFailure::Detailed(
                        RuntimeError {
                            message: "No value was returned.".to_string(),
                            line,
                        },
                        Detail {
                            what: String::new(),
                            extra: extra.to_string(),
                        },
                    )));
                }
                return Some(Ok(Value::Text("".into())));
            }
            "focusedctrl" => {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    the_window_is_used(this, rt, line)?;
                    let focused = rt.desktop().gui_focused().unwrap_or_default();
                    if !focused.is_empty() {
                        for ctrl in controls_of_gui(rt, this) {
                            let classnn = super::the_property_of_a_control(&ctrl, "classnn")
                                .unwrap_or_default();
                            if classnn.eq_ignore_ascii_case(&focused) {
                                return Ok(ctrl);
                            }
                        }
                    }
                    Ok(Value::Int(0))
                })();
                return Some(outcome);
            }
            "fonthandle" => {
                if !rt.dialect().the_struct_keyword_is_known() {
                    return None;
                }
                let outcome = the_window_is_used(this, rt, line).and_then(|handle| {
                    rt.desktop()
                        .gui_font_handle(handle)
                        .map_err(|reason| RuntimeFailure::Error(RuntimeError {
                            message: reason,
                            line,
                        }))
                })
                .map(Value::Int);
                return Some(outcome);
            }
            _ => {}
        }
    }
    // The properties of a control: the text and the value are the content,
    // and the enabled and the visible are flags of zero and one.
    if let Some(outcome) = the_control_property(class, name, this, rt, line) {
        return Some(outcome);
    }
    // The properties of the menu: handle, count, default item, click count.
    if (class.eq_ignore_ascii_case("menu")
        || class.eq_ignore_ascii_case("menubar")
        || class.eq_ignore_ascii_case("gui.menu"))
        && rt.desktop().carries_the_gui()
        && let Some(id) = the_menu_id(this) {
            crate::classes::menu::ensure_state(this);
            let fail = |reason: String| {
                RuntimeFailure::Error(RuntimeError {
                    message: reason,
                    line,
                })
            };
            match name.to_lowercase().as_str() {
                "handle" => {
                    return Some(
                        rt.desktop().menu_handle(id).map(Value::Int).map_err(fail),
                    )
                }
                "count" => {
                    if let Ok(count) = rt.desktop().menu_count(id) {
                        return Some(Ok(Value::Int(count)));
                    }
                    if let Some(outcome) = crate::classes::menu::get_property(name, this, line) {
                        return Some(outcome);
                    }
                }
                "default" | "clickcount" => {
                    if let Some(outcome) = crate::classes::menu::get_property(name, this, line) {
                        return Some(outcome);
                    }
                }
                _ => {}
            }
        }
    Some(Err(refused_in_dialect(
        class,
        name,
        line,
        rt.desktop().carries_the_gui(),
        rt.dialect().the_struct_keyword_is_known(),
    )?))
}

/// Whether `Gui.Submit` includes a control of `class` in its result object.
fn the_control_submits_a_value(class: &str) -> bool {
    !matches!(
        class.to_ascii_lowercase().as_str(),
        "gui.text"
            | "gui.pic"
            | "gui.groupbox"
            | "gui.button"
            | "gui.link"
            | "gui.progress"
            | "gui.listview"
            | "gui.treeview"
            | "gui.statusbar"
            | "gui.activex"
            | "gui.custom"
    )
}

/// Whether `AltSubmit` is active on a `Gui.Control` object.
fn control_alt_submit(ctrl: &Value) -> bool {
    matches!(
        ctrl,
        Value::Object(obj)
            if matches!(
                obj.borrow().properties.get("__alt_submit").map(|p| &p.value),
                Some(Value::Int(n)) if *n != 0
            )
    )
}

fn control_is_multi_listbox(ctrl: &Value, class: &str) -> bool {
    if !class.eq_ignore_ascii_case("gui.listbox") {
        return false;
    }
    match ctrl {
        Value::Object(obj) => matches!(
            obj.borrow().properties.get("__multi").map(|p| &p.value),
            Some(Value::Int(1))
        ),
        _ => false,
    }
}

/// Read the value stored by `Gui.Submit` for `ctrl` of `class`.
///
/// `DropDownList`, `ListBox`, `ComboBox`, and `Tab` submit their selected item's
/// text by default and their 1-based selected index only when `AltSubmit` is set.
/// Multi-select `ListBox` returns `""` when nothing is selected, or an `Array` of
/// selected strings (default) / 1-based indices (`AltSubmit`).
fn read_control_submit_value(
    ctrl: &Value,
    class: &str,
    number: u64,
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    let alt_submit = control_alt_submit(ctrl);
    if control_is_multi_listbox(ctrl, class) {
        let choices = rt.desktop().gui_control_choices(number).map_err(fail)?;
        if choices.is_empty() {
            return Ok(Value::Text("".into()));
        }
        if alt_submit {
            let items: Vec<Value> = choices.into_iter().map(Value::Int).collect();
            return Ok(crate::classes::array::of_items(items));
        }
        let all_items = rt.desktop().gui_control_items(number).map_err(fail)?;
        let texts: Vec<Value> = choices
            .into_iter()
            .filter_map(|idx| all_items.get((idx - 1) as usize).cloned())
            .map(Value::text)
            .collect();
        return Ok(crate::classes::array::of_items(texts));
    }
    if the_control_shows_its_items(class) {
        if alt_submit {
            return rt
                .desktop()
                .gui_control_choice(number)
                .map(Value::Int)
                .map_err(fail);
        }
        let items = rt.desktop().gui_control_items(number).map_err(fail)?;
        let choice = rt.desktop().gui_control_choice(number).map_err(fail)?;
        let text = if choice > 0 {
            items
                .get((choice - 1) as usize)
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };
        return Ok(Value::text(text));
    }
    if class.eq_ignore_ascii_case("gui.combobox") {
        if alt_submit {
            let choice = rt.desktop().gui_control_choice(number).map_err(fail)?;
            if choice > 0 {
                return Ok(Value::Int(choice));
            }
        }
        return rt
            .desktop()
            .gui_value(number, None)
            .map(Value::text)
            .map_err(fail);
    }
    read_control_value(class, number, rt, line)
}

/// Read the `Value` property (and `Gui.Submit` slot) for a `Gui.Control` of `class`.
fn read_control_value(
    class: &str,
    number: u64,
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    let lower = class.to_ascii_lowercase();
    if matches!(lower.as_str(), "gui.checkbox" | "gui.radio") {
        return rt
            .desktop()
            .gui_checked(number, None)
            .map(Value::Int)
            .map_err(fail);
    }
    if the_control_shows_its_items(class) || lower == "gui.combobox" {
        return rt
            .desktop()
            .gui_control_choice(number)
            .map(Value::Int)
            .map_err(fail);
    }
    if matches!(lower.as_str(), "gui.slider" | "gui.updown") {
        let text = rt.desktop().gui_value(number, None).map_err(fail)?;
        return Ok(text
            .trim()
            .parse::<i64>()
            .map(Value::Int)
            .unwrap_or_else(|_| Value::text(text)));
    }
    rt.desktop()
        .gui_value(number, None)
        .map(Value::text)
        .map_err(fail)
}

/// A property of a control that a desktop which makes windows carries.
///
/// `None` means the name is not one of them, or the desktop does not
/// make windows: the caller keeps the refusal of the family.
fn the_control_property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !rt.desktop().carries_the_gui() || !class.to_lowercase().starts_with("gui.") {
        return None;
    }
    let number = super::the_number_of_a_control(this)?;
    let lower = name.to_lowercase();
    // The `Name` is the one of the script and is answered after the window
    // is gone; every other property speaks of the control of the machine,
    // and the window of it is selected first.
    if lower != "name"
        && let Err(failure) = the_window_of_a_control_is_used(this, rt, line) {
            return Some(Err(failure));
        }
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    match lower.as_str() {
        // The item that is chosen is the text of a list box, of a
        // drop-down list and of a tab, and the number of it is the value.
        "text" if the_control_shows_its_items(class) => {
            let outcome = (|| -> Result<Value, RuntimeFailure> {
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                if control_is_multi_listbox(this, class) {
                    let choices = rt.desktop().gui_control_choices(number).map_err(fail)?;
                    if choices.is_empty() {
                        return Ok(Value::Text("".into()));
                    }
                    let texts: Vec<Value> = choices
                        .into_iter()
                        .filter_map(|idx| items.get((idx - 1) as usize).cloned())
                        .map(Value::text)
                        .collect();
                    return Ok(crate::classes::array::of_items(texts));
                }
                let choice = rt.desktop().gui_control_choice(number).map_err(fail)?;
                let text = if choice > 0 {
                    items
                        .get((choice - 1) as usize)
                        .cloned()
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                Ok(Value::text(text))
            })();
            Some(outcome)
        }
        "value" => {
            if control_is_multi_listbox(this, class) {
                let outcome = (|| -> Result<Value, RuntimeFailure> {
                    let choices = rt.desktop().gui_control_choices(number).map_err(fail)?;
                    if choices.is_empty() {
                        return Ok(Value::Text("".into()));
                    }
                    let items: Vec<Value> = choices.into_iter().map(Value::Int).collect();
                    Ok(crate::classes::array::of_items(items))
                })();
                Some(outcome)
            } else {
                Some(read_control_value(class, number, rt, line))
            }
        }
        "text" => Some(
            rt.desktop()
                .gui_value(number, None)
                .map(Value::text)
                .map_err(fail),
        ),
        // The name of a control is the name of the script: it is empty
        // when the control is made, and the write of it renames it.
        //
        // Measured on the binary of v2.0.33: the `Name` of a control that
        // was just made is the empty text, and the write of it renames
        // the control.
        "name" => Some(Ok(Value::text(
            super::the_property_of_a_control(this, "name").unwrap_or_default(),
        ))),
        "gui" => gui_of_control(rt, this).map(Ok),
        "focused" => {
            let classnn =
                super::the_property_of_a_control(this, "classnn").unwrap_or_default();
            let focused = rt.desktop().gui_focused().unwrap_or_default();
            let is_focused = !classnn.is_empty() && classnn.eq_ignore_ascii_case(&focused);
            Some(Ok(Value::Int(if is_focused { 1 } else { 0 })))
        }
        "enabled" | "visible" => Some(
            rt.desktop()
                .gui_flag(number, &lower, None)
                .map(Value::Int)
                .map_err(fail),
        ),
        _ => None,
    }
}

/// A property of a class of the windows that is written.
///
/// `None` means the class does not own the name: the runtime then
/// writes it in the property table of the object.
pub(crate) fn set_property(
    class: &str,
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if class.eq_ignore_ascii_case("gui") && rt.desktop().carries_the_gui() {
        match name.to_lowercase().as_str() {
            "title" => {
                let outcome = (|| -> Result<(), RuntimeFailure> {
                    let handle = the_window_is_used(this, rt, line)?;
                    let text = value.to_text();
                    rt.desktop()
                        .gui_title(handle, Some(&text))
                        .map(|_| ())
                        .map_err(|reason| {
                            RuntimeFailure::Error(RuntimeError {
                                message: reason,
                                line,
                            })
                        })
                })();
                return Some(outcome);
            }
            "marginx" | "marginy" => {
                let owner = if name.eq_ignore_ascii_case("marginx") {
                    "Gui.Prototype.MarginX.Set"
                } else {
                    "Gui.Prototype.MarginY.Set"
                };
                let Ok(num) = value.to_number_strict() else {
                    return Some(Err(the_type_failure(
                        2,
                        owner,
                        TypeName::Number,
                        &value,
                        line,
                    )));
                };
                let margin = num as i64;
                super::object_set_slot(this, &name.to_lowercase(), Value::Int(margin));
                if rt.desktop().carries_the_gui()
                    && let Some(handle) = the_handle_of_a_gui(this)
                {
                    if name.eq_ignore_ascii_case("marginx") {
                        let _ = rt.desktop().gui_margin(handle, Some(margin), None);
                    } else {
                        let _ = rt.desktop().gui_margin(handle, None, Some(margin));
                    }
                }
                return Some(Ok(()));
            }
            "name" => {
                let text = value.to_text();
                super::object_set_slot(this, "name", Value::Text(text.into()));
                return Some(Ok(()));
            }
            "backcolor" => {
                let text = value.to_text();
                super::object_set_slot(this, "backcolor", Value::Text(text.clone().into()));
                if rt.desktop().carries_the_gui() {
                    let outcome = (|| -> Result<Value, RuntimeFailure> {
                        let handle = the_window_is_used(this, rt, line)?;
                        rt.desktop()
                            .gui_back_color(handle, &text)
                            .map_err(|message| {
                                RuntimeFailure::Error(RuntimeError { message, line })
                            })?;
                        Ok(Value::Text("".into()))
                    })();
                    if let Err(err) = outcome {
                        return Some(Err(err));
                    }
                }
                return Some(Ok(()));
            }
            "menubar" => {
                super::object_set_slot(this, "menubar", value.clone());
                if rt.desktop().carries_the_gui()
                    && let Some(id) = the_menu_id(&value)
                {
                    let _ = rt.desktop().menu_attach(id);
                }
                return Some(Ok(()));
            }
            _ => {}
        }
    }
    if (class.eq_ignore_ascii_case("menu")
        || class.eq_ignore_ascii_case("menubar")
        || class.eq_ignore_ascii_case("gui.menu"))
        && rt.desktop().carries_the_gui()
        && let Some(id) = the_menu_id(this)
    {
        crate::classes::menu::ensure_state(this);
        if let Some(outcome) = crate::classes::menu::set_property(name, this, &value, rt, line) {
            if outcome.is_ok() && name.eq_ignore_ascii_case("default") {
                let default_name = crate::classes::menu::the_default_of(this).unwrap_or_default();
                let _ = rt.desktop().menu_set_default(id, &default_name);
            }
            return Some(outcome);
        }
    }
    if let Some(outcome) = the_control_set_property(class, name, this, &value, rt, line) {
        return Some(outcome);
    }
    Some(Err(refused_in_dialect(
        class,
        name,
        line,
        rt.desktop().carries_the_gui(),
        rt.dialect().the_struct_keyword_is_known(),
    )?))
}

/// A property of a control that is written, on a desktop that makes
/// windows.
fn the_control_set_property(
    class: &str,
    name: &str,
    this: &Value,
    value: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !rt.desktop().carries_the_gui() || !class.to_lowercase().starts_with("gui.") {
        return None;
    }
    let number = super::the_number_of_a_control(this)?;
    let lower = name.to_lowercase();
    if let Err(failure) = the_window_of_a_control_is_used(this, rt, line) {
        return Some(Err(failure));
    }
    let fail = |reason: String| {
        RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })
    };
    match lower.as_str() {
        // The text of a list box, of a drop-down list and of a tab chooses
        // the item of that name, and the value chooses by the number
        // (`source/script_gui.cpp:1753` of the alpha).
        "text" if the_control_shows_its_items(class) => {
            let outcome = (|| -> Result<(), RuntimeFailure> {
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                let wanted = Value::Text(value.to_text().into());
                let Some(index) = the_number_of_an_item(&items, &wanted, true, rt) else {
                    return Err(fail("no item of the control has that name".to_string()));
                };
                rt.desktop()
                    .gui_control_select(number, index)
                    .map_err(fail)
            })();
            Some(outcome)
        }
        "value" if the_control_shows_its_items(class) => {
            let outcome = (|| -> Result<(), RuntimeFailure> {
                let text = value.to_text();
                let Ok(index) = text.trim().parse::<i64>() else {
                    return Err(fail("Invalid value.".to_string()));
                };
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                if index < 0 || index as usize > items.len() {
                    // Measured on AutoHotkey v2.0.33: out-of-range `Value`
                    // raises `ValueError: Invalid value.`.
                    return Err(fail("Invalid value.".to_string()));
                }
                rt.desktop()
                    .gui_control_select(number, index)
                    .map_err(fail)
            })();
            Some(outcome)
        }
        "text" if class.eq_ignore_ascii_case("gui.combobox") => {
            let text = value.to_text();
            let hwnd = super::object_get_slot(this, "hwnd")
                .and_then(|v| v.to_number())
                .map(|n| n as u64)
                .unwrap_or(0);
            let outcome = (|| -> Result<(), RuntimeFailure> {
                let _ = rt.desktop().gui_control_select(number, 0);
                if hwnd > 0 {
                    let h = hwnd.to_string();
                    if let Ok(crate::desktop::ControlEdit::Done) =
                        rt.desktop().control_set_text(&h, &h, &text)
                    {
                        return Ok(());
                    }
                }
                rt.desktop()
                    .gui_value(number, Some(&text))
                    .map(|_| ())
                    .map_err(fail)
            })();
            Some(outcome)
        }
        "value" if class.eq_ignore_ascii_case("gui.combobox") => {
            let outcome = (|| -> Result<(), RuntimeFailure> {
                let index = value.to_number().unwrap_or(0.0) as i64;
                let items = rt.desktop().gui_control_items(number).map_err(fail)?;
                if index < 0 || index as usize > items.len() {
                    return Err(fail("Invalid value.".to_string()));
                }
                rt.desktop()
                    .gui_control_select(number, index)
                    .map_err(fail)
            })();
            Some(outcome)
        }
        "text" | "value" => {
            let text = value.to_text();
            Some(
                rt.desktop()
                    .gui_value(number, Some(&text))
                    .map(|_| ())
                    .map_err(fail),
            )
        }
        // The name of a control is the name of the script: the write of
        // it renames the control in the table of the object.
        //
        // Measured on the binary of v2.0.33: the `Name` of a control that
        // was just made is the empty text, and the write of it renames
        // the control.
        //
        // The machine does not know the name: the control of the machine
        // is found by the class of it and by its number, and the tree
        // keeps the name of the script in the table of the object.
        "name" => {
            let text = value.to_text();
            super::the_name_of_a_control_is_set(this, &text);
            Some(Ok(()))
        }
        "enabled" | "visible" => {
            let on = value.to_number().unwrap_or(0.0) != 0.0;
            Some(
                rt.desktop()
                    .gui_flag(number, &lower, Some(on))
                    .map(|_| ())
                    .map_err(fail),
            )
        }
        _ => None,
    }
}

/// The failure a class of the windows gives when it is asked for a name it
/// has.
///
/// `None` means the class has no such name: the runtime then says the
/// value has no such method.
///
/// The reason is the one of the host: a desktop that does not make
/// windows says that it does not make one, and a desktop that makes them
/// says that the tree does not carry that part of the window yet.
fn refused_in_dialect(
    class: &str,
    name: &str,
    line: u32,
    carries_the_gui: bool,
    v2_1: bool,
) -> Option<RuntimeFailure> {
    let class = class.to_lowercase();
    let lower = name.to_lowercase();
    if !v2_1 && matches!(lower.as_str(), "onmessage" | "setcue" | "fonthandle") {
        return None;
    }
    let what = if let Some(entry) = CLASSES.iter().find(|entry| entry.class == class) {
        entry
            .surface
            .iter()
            .find(|entry| entry.0.to_lowercase() == lower)
            .map(|entry| entry.1)
    } else {
        let entry = the_nested(&class)?;
        entry
            .methods
            .iter()
            .chain(entry.properties.iter())
            .find(|entry| entry.0.to_lowercase() == lower)
            .map(|entry| entry.1)
    }?;
    let (spelled, reason) = if let Some(entry) = CLASSES.iter().find(|entry| entry.class == class)
    {
        (entry.name, entry.reason)
    } else {
        let entry = the_nested(&class)?;
        (entry.name, entry.reason)
    };
    let reason = if carries_the_gui {
        "this tree does not carry that part of the window yet"
    } else {
        reason
    };
    Some(RuntimeFailure::Error(RuntimeError {
        message: format!("{} cannot {what}: {reason}.", spelled),
        line,
    }))
}

#[cfg(test)]
fn refused(
    class: &str,
    name: &str,
    line: u32,
    carries_the_gui: bool,
) -> Option<RuntimeFailure> {
    refused_in_dialect(class, name, line, carries_the_gui, true)
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{CLASSES, GUI, LIST, LISTVIEW, MENU, NESTED, STATUSBAR, TREEVIEW};

    /// The surface of v2.0.19, read out of the binary.
    const SURFACE: &str = include_str!("../../reference/ahk-v2.0.34.surface.tsv");

    /// The names the binary gives a class of the windows.
    fn names_of(class: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for line in SURFACE.lines() {
            let mut fields = line.trim_end().split('\t');
            let kind = fields.next().unwrap_or("");
            let owner = fields.next().unwrap_or("");
            let name = fields.next().unwrap_or("");
            if kind == "method" && owner.to_lowercase() == class {
                names.push(name.to_lowercase());
            }
        }
        names
    }

    /// Every name of the binary's table is carried, and nothing else is.
    ///
    /// The table is the whole surface of the class: a name that is not in
    /// it is not a method of the class.
    #[test]
    fn every_name_of_the_binary_is_carried() {
        for (class, table) in [
            ("gui", GUI),
            ("gui.list", LIST),
            ("gui.listview", LISTVIEW),
            ("gui.menu", MENU),
            ("gui.statusbar", STATUSBAR),
            ("gui.treeview", TREEVIEW),
        ] {
            let carried: Vec<String> = table
                .iter()
                .map(|(name, _)| name.to_lowercase())
                .collect();
            for name in names_of(class) {
                assert!(
                    carried.contains(&name),
                    "{class} does not carry {name}"
                );
            }
            for name in &carried {
                // The v2.1 adds these names to the class, and the v2.0.19
                // table the test reads is the one of the older binary.
                if ["onmessage", "fonthandle"].contains(&name.as_str()) {
                    continue;
                }
                let binary = names_of(class);
                assert!(
                    binary.iter().any(|entry| entry == name),
                    "{class} carries {name}, and the binary does not"
                );
            }
        }
    }

    /// Every name of the class of a control is carried, and nothing else.
    ///
    /// The class of a control is a nested class of the class `Gui`, and
    /// the table of each one of them was read out of the binary.
    #[test]
    fn every_name_of_a_class_of_a_control_is_carried() {
        for entry in NESTED {
            let carried: Vec<String> = entry
                .methods
                .iter()
                .chain(entry.properties.iter())
                .map(|(name, _)| name.to_lowercase())
                .collect();
            for name in names_of(entry.class) {
                assert!(
                    carried.contains(&name),
                    "{} does not carry {name}",
                    entry.name
                );
            }
            for name in &carried {
                // The v2.1 adds these names to the class of the control,
                // and the v2.0.33 table is the one of the older binary.
                if ["onmessage", "setcue"].contains(&name.as_str()) {
                    continue;
                }
                assert!(
                    names_of(entry.class).contains(name),
                    "{} carries {name}, and the binary does not",
                    entry.name
                );
            }
        }
    }

    /// The class of a control owns the names of its base as well.
    ///
    /// Measured on the binary of v2.0.33: the `Gui.ListBox`
    /// derives from the `Gui.List`, and the `Gui.List` from the
    /// `Gui.Control`, and the prototype of a class owns the members of it
    /// and the ones of its base.
    #[test]
    fn a_class_of_a_control_derives_from_its_base() {
        for entry in NESTED {
            let base = super::the_nested(entry.base);
            if entry.base == "object" {
                assert!(base.is_none(), "{} has no base class", entry.name);
                continue;
            }
            let base = base.unwrap_or_else(|| panic!("{} has no base", entry.name));
            assert_eq!(base.class, entry.base);
            let members = super::the_members_with_the_base(entry.class);
            for (name, _) in base.methods.iter().chain(base.properties.iter()) {
                assert!(
                    members.iter().any(|member| member == name),
                    "{} does not have {name} of its base",
                    entry.name
                );
            }
        }
    }

    /// The class the registry hands decides the table.
    ///
    /// `Focus` is a name of a control and not of a window, and the two
    /// tables have names in common besides.
    #[test]
    fn the_class_the_registry_hands_decides_the_table() {
        assert!(super::refused("gui.control", "focus", 1, true).is_some());
        assert!(super::refused("gui", "focus", 1, true).is_none());
        assert!(super::refused("gui", "show", 1, true).is_some());
        assert!(super::refused("menu", "add", 1, true).is_some());
        assert!(super::refused("gui.menu", "add", 1, true).is_some());
    }

    /// Every class of the windows says why it cannot work here.
    #[test]
    fn every_class_says_why_it_cannot_work_here() {
        for entry in CLASSES {
            assert!(!entry.surface.is_empty(), "{} has no names", entry.name);
            assert!(
                entry.reason.contains("this desktop does not make one"),
                "{} says no reason",
                entry.name
            );
        }
    }
}
