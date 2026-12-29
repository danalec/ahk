//! The controls of the windows of the script, against the machine itself.
//!
//! A control of the v1 is a window of the machine, and the class of it is
//! the class of that window. The cases of this file are the classes of
//! the controls, and every one of them was measured on the binary of the
//! v1.1.37.02: the probe is in `gui-kinds.ahk`, and the classes of the
//! controls that it makes are read from the machine.

#![cfg(windows)]

use ahk_box::windows::gui;
use windows_sys::Win32::Graphics::Gdi::{
    GetObjectW, LF_FACESIZE, LOGFONTW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_GETFONT};

/// The name and the height of the font of a control.
///
/// The font of a control is asked to the machine, and the machine answers
/// the handle of it; the name and the height are read out of it.
fn the_font_of(control: &ahk_box::windows::gui::TheControl) -> (String, i32) {
    let font = unsafe { SendMessageW(control.handle, WM_GETFONT, 0, 0) };
    assert_ne!(font, 0, "the control has no font");
    let mut logfont: LOGFONTW = unsafe { std::mem::zeroed() };
    let read = unsafe {
        GetObjectW(
            font as windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
            std::mem::size_of::<LOGFONTW>() as i32,
            &mut logfont as *mut LOGFONTW as *mut core::ffi::c_void,
        )
    };
    assert_ne!(read, 0, "the font is not read");
    let name = String::from_utf16_lossy(
        &logfont.lfFaceName[..logfont
            .lfFaceName
            .iter()
            .position(|letter| *letter == 0)
            .unwrap_or(LF_FACESIZE as usize)],
    );
    (name, logfont.lfHeight)
}


/// The class of a control of the kind that is named.
///
/// The window of the script is made, the control is added to it, and the
/// class of the control is read from the machine.
fn the_class_of(kind: &str, text: &str) -> String {
    gui::the_common_controls_are_taken();
    let mut window = gui::open_of_the_v1("the probe of the classes").expect("the window is made");
    let (number, _) = gui::add(&mut window, kind, text).expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    gui::the_class_of(control)
}

#[test]
fn the_link_of_the_v1_is_a_control_of_the_class_syslink() {
    // Measured on the binary of v1.1.37.02: the `Gui, Add, Link` makes a
    // control of the class "SysLink" -- the class of the window of the
    // comctl32, and not the name of the library of it. The tree asked for
    // "SysLink32", and the machine has no class of that name: the control
    // was not made, and the script died on it.
    assert_eq!(
        the_class_of("link", "<a href=\"https://example.com/\">a link</a>"),
        "SysLink"
    );
}

#[test]
fn the_font_of_a_control_follows_the_options_of_the_gui_font() {
    // Measured on the binary of v1.1.37.02: the `Gui, Font` builds the
    // font out of its options -- the name is the one of the second
    // parameter of the command, and the size and the weight that the
    // options do not name are the ones of the window -- and the name and
    // the size that the command does not name are the ones of the default
    // font of the machine.
    gui::the_common_controls_are_taken();
    let mut window = gui::open_of_the_v1("the probe of the fonts").expect("the window is made");

    // the control of a window that has no `Gui, Font`: the default font
    let (number, _) = gui::add(&mut window, "text", "one").expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    assert_eq!(the_font_of(control), ("MS Shell Dlg".to_string(), -11));

    // the `Gui, Font` with no options: the default font again
    gui::the_font_is_reset(&mut window);
    let (number, _) = gui::add(&mut window, "text", "two").expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    assert_eq!(the_font_of(control), ("MS Shell Dlg".to_string(), -11));

    // the `Gui, Font, Bold`: the default font with the weight of it
    let font = gui::the_font_of_the_v1_from(None, "Bold", "");
    gui::the_font_is_written(&mut window, font.expect("the font of the options"));
    let (number, _) = gui::add(&mut window, "text", "three").expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    assert_eq!(the_font_of(control), ("MS Shell Dlg".to_string(), -11));

    // the `Gui, Font, s19`: the default name with the size of the options
    let font = gui::the_font_of_the_v1_from(None, "s19", "");
    gui::the_font_is_written(&mut window, font.expect("the font of the options"));
    let (number, _) = gui::add(&mut window, "text", "four").expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    assert_eq!(the_font_of(control), ("MS Shell Dlg".to_string(), -25));

    // the `Gui, Font, s19 Bold, Arial`: the name of the second parameter
    let font = gui::the_font_of_the_v1_from(None, "s19 Bold, Arial", "Arial");
    gui::the_font_is_written(&mut window, font.expect("the font of the options"));
    let (number, _) = gui::add(&mut window, "text", "five").expect("the control is made");
    let control = gui::the_control(&window, number).expect("the control is there");
    assert_eq!(the_font_of(control), ("Arial".to_string(), -25));
}

#[test]
fn the_kinds_of_the_controls_of_the_v1_have_the_classes_of_them() {
    // Measured on the binary of v1.1.37.02: the probe makes one control
    // of every kind, and the class of each one of them is read from the
    // machine.
    for (kind, text, class) in [
        ("button", "a button", "Button"),
        ("checkbox", "a check box", "Button"),
        ("radio", "a radio", "Button"),
        ("groupbox", "a group", "Button"),
        ("text", "a text", "Static"),
        ("edit", "an edit", "Edit"),
        ("listbox", "", "ListBox"),
        ("combobox", "", "ComboBox"),
        ("ddl", "", "ComboBox"),
        ("progress", "", "msctls_progress32"),
        ("slider", "", "msctls_trackbar32"),
        ("updown", "", "msctls_updown32"),
        ("datetime", "", "SysDateTimePick32"),
        ("monthcal", "", "SysMonthCal32"),
        ("hotkey", "", "msctls_hotkey32"),
        ("tab", "one|two", "SysTabControl32"),
        ("statusbar", "", "msctls_statusbar32"),
        ("treeview", "", "SysTreeView32"),
        ("listview", "", "SysListView32"),
    ] {
        assert_eq!(the_class_of(kind, text), class, "the class of the {kind}");
    }
}

#[test]
fn the_v1_status_bar_sets_parts_and_text_on_windows() {
    use ahk::desktop::{TheStyleOfTheV1, WindowsChange, WindowsRead};
    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    desktop.v1_gui_open("sb_win", "sb").expect("open");
    let (number, _) = desktop
        .v1_gui_add(
            "sb_win",
            "statusbar",
            "",
            "Initial",
            TheStyleOfTheV1::default(),
        )
        .expect("add statusbar");
    let hwnd = desktop.v1_gui_handle("sb_win", number).expect("handle");
    assert_eq!(
        desktop
            .v1_sb_set_parts("sb_win", number, &[100, 200])
            .expect("set parts"),
        hwnd
    );
    assert!(
        desktop
            .v1_sb_set_text("sb_win", number, "Part 1", 1, 0)
            .expect("part 1")
    );
    assert!(
        desktop
            .v1_sb_set_text("sb_win", number, "Part 2", 2, 0)
            .expect("part 2")
    );
    assert!(
        desktop
            .v1_sb_set_text("sb_win", number, "Part 3", 3, 1)
            .expect("part 3")
    );
    assert_eq!(
        desktop
            .v1_sb_set_parts("sb_win", number, &[])
            .expect("reset parts"),
        hwnd
    );
    desktop.v1_gui_destroy("sb_win").expect("destroy");
}

#[test]
fn the_v1_gui_control_font_updates_existing_control_font_on_windows() {
    use ahk::desktop::{TheStyleOfTheV1, WindowsChange, WindowsRead};
    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    desktop.v1_gui_open("font_win", "font").expect("open");
    let (number, _) = desktop
        .v1_gui_add("font_win", "button", "MyBtn", "Hello", TheStyleOfTheV1::default())
        .expect("add button");
    let hwnd = desktop.v1_gui_handle("font_win", number).expect("handle");
    let before = unsafe { SendMessageW(hwnd as *mut core::ffi::c_void, WM_GETFONT, 0, 0) };
    desktop
        .v1_gui_font("font_win", "s18", "Courier New")
        .expect("set gui font");
    desktop
        .v1_gui_control_font("font_win", number)
        .expect("apply gui control font");
    let after = unsafe { SendMessageW(hwnd as *mut core::ffi::c_void, WM_GETFONT, 0, 0) };
    assert_ne!(before, 0);
    assert_ne!(after, 0);
    assert_ne!(before, after, "GuiControl, Font must update WM_GETFONT");
    desktop.v1_gui_destroy("font_win").expect("destroy");
}

/// The cue banner a control carries, read back with the message of the
/// machine (`EM_GETCUEBANNER` = `ECM_FIRST + 2` and `CB_GETCUEBANNER` =
/// `CBM_FIRST + 4`): the pointer is in `wParam` and the length in `lParam`.
fn the_cue_of(handle: *mut core::ffi::c_void, get_message: u32) -> String {
    let mut letters = [0u16; 256];
    let answer = unsafe {
        SendMessageW(
            handle,
            get_message,
            letters.as_mut_ptr() as usize,
            letters.len() as isize,
        )
    };
    assert_ne!(answer, 0, "the machine answers the cue of the control");
    let end = letters.iter().position(|letter| *letter == 0).unwrap_or(256);
    String::from_utf16_lossy(&letters[..end])
}

#[test]
fn gui_set_cue_writes_the_banner_of_an_edit_and_of_a_combo_box() {
    use ahk::desktop::{WindowsChange, WindowsRead};

    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    let window = desktop
        .gui_open("the probe of the cue")
        .expect("the window is made");
    let (edit, edit_classnn) = desktop.gui_add(window, "Edit", "").expect("the edit is added");
    let (combo, _) = desktop
        .gui_add(window, "ComboBox", "one|two")
        .expect("the combo is added");
    desktop
        .gui_add(window, "Button", "a button")
        .expect("the button is added");

    desktop
        .gui_set_cue(window, &edit_classnn, "the hint of the edit")
        .expect("the cue of the edit is set");
    desktop
        .gui_set_cue(window, "ComboBox1", "the hint of the combo")
        .expect("the cue of the combo is set");

    let edit_handle =
        desktop.gui_handle(edit).expect("the handle of the edit") as *mut core::ffi::c_void;
    let combo_handle =
        desktop.gui_handle(combo).expect("the handle of the combo") as *mut core::ffi::c_void;
    assert_eq!(the_cue_of(edit_handle, 0x1502), "the hint of the edit");
    assert_eq!(the_cue_of(combo_handle, 0x1704), "the hint of the combo");

    // A name that the registry does not know, and a control with no cue
    // banner, are refused and not quietly accepted.
    assert!(desktop.gui_set_cue(window, "Edit9", "nothing").is_err());
    assert!(desktop.gui_set_cue(window, "Button1", "nothing").is_err());
    desktop.gui_destroy(window).expect("the window is closed");
}

#[test]
fn gui_on_message_runs_the_handler_when_the_window_gets_the_message() {
    use ahk::desktop::WindowsChange;
    use ahk::runtime::Runtime;
    use std::time::Duration;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    const MESSAGE: i64 = 0x0400 + 21;
    let title = "the probe of the message of the gui";
    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    let window = desktop.gui_open(title).expect("the window is made");
    let name = ahk_box::windows::sys::Wide::of(title);
    let class = ahk_box::windows::sys::Wide::of("AutoHotkeyGUI");
    let hwnd = unsafe { FindWindowW(class.as_ptr(), name.as_ptr()) } as isize;
    assert_ne!(hwnd, 0, "the window of the script is found");

    desktop
        .gui_on_message(1, MESSAGE, "GuiMessageHandler", true)
        .expect("the handler is registered");

    // `DllCall` keeps the runtime for the machine, so the handler of the
    // message runs synchronously inside the call, the way it runs inside
    // the pump of the events of the window. A second message with no
    // handler must not call it again.
    let script = format!(
        "GuiMessageHandler(w, l, m, h) {{\n    FileAppend(\"ran:\" w \":\" m \":\" h, \"*\")\n}}\n\
         DllCall(\"user32\\SendMessageW\", \"Ptr\", {hwnd}, \"UInt\", {MESSAGE}, \"Ptr\", 7, \"Ptr\", 9, \"Ptr\")\n\
         DllCall(\"user32\\SendMessageW\", \"Ptr\", {hwnd}, \"UInt\", {}, \"Ptr\", 8, \"Ptr\", 9, \"Ptr\")\n",
        MESSAGE + 1
    );
    let statements = ahk::parse(&script).expect("the script parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec![format!("ran:7:{MESSAGE}:{hwnd}")]);

    // Taking the handler away stops the callback: the same message then
    // goes to the procedure of the window and writes nothing.
    desktop
        .gui_on_message(1, MESSAGE, "", false)
        .expect("the handler is taken away");
    let statements = ahk::parse(&script).expect("the script parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty(), "{:?}", report.output);

    desktop.gui_destroy(window).expect("the window is closed");
}

#[test]
fn the_items_of_a_list_box_and_of_a_tab_are_read_and_chosen() {
    // The alpha.8 reads the items of a list box and the names of a tab to
    // match the text of `Choose`, of `Text` and of `UseTab`. The machine
    // keeps both, and the two are read back and chosen here.
    let mut window = gui::open_of_the_v1("the probe").expect("the window is made");

    let (list, _) = gui::add(&mut window, "ListBox", "Ä|ä|one").expect("the list box is made");
    let items = gui::the_items_of_a_control(
        gui::the_control(&window, list).expect("the list box is there"),
    )
    .expect("the items are read");
    assert_eq!(items, vec!["Ä", "ä", "one"]);
    let control = gui::the_control(&window, list).expect("the list box is there");
    gui::the_item_of_a_control_is_selected(control, 2).expect("the second item is chosen");
    assert_eq!(
        gui::the_chosen_item_of_a_control(control).expect("the choice is read"),
        2
    );

    let (tab, _) = gui::add(&mut window, "Tab3", "TabÄ|Tabä").expect("the tab is made");
    let tabs = gui::the_items_of_a_control(
        gui::the_control(&window, tab).expect("the tab is there"),
    )
    .expect("the tabs are read");
    assert_eq!(tabs, vec!["TabÄ", "Tabä"]);
    let control = gui::the_control(&window, tab).expect("the tab is there");
    gui::the_item_of_a_control_is_selected(control, 2).expect("the second tab is chosen");
    assert_eq!(
        gui::the_chosen_item_of_a_control(control).expect("the choice is read"),
        2
    );
}

#[test]
fn listbox_item_modify_and_treeview_modify_options_work_on_windows() {
    use ahk::desktop::WindowsChange;

    let mut window = gui::open_of_the_v1("modify-probe").expect("window opens");
    let (list, _) = gui::add(&mut window, "ListBox", "alpha|beta|gamma").expect("listbox added");
    let control = gui::the_control(&window, list).expect("listbox control");
    gui::the_item_of_a_control_is_selected(control, 2).expect("select item 2");
    let updated = gui::the_item_of_a_list_is_written(control, 2, &["BETA".to_string()])
        .expect("modify item 2 in place");
    assert_eq!(updated, 2);
    assert_eq!(
        gui::the_items_of_a_control(control).expect("items read back"),
        vec!["alpha", "BETA", "gamma"]
    );
    assert_eq!(
        gui::the_chosen_item_of_a_control(control).expect("selection preserved"),
        2
    );

    let mut desktop = ahk_box::windows::WindowsDesktop::new();
    let gui_id = desktop.gui_open("tv-modify-probe").expect("gui opens");
    let (tv, _) = desktop.gui_add(gui_id, "TreeView", "").expect("tv added");
    let root = desktop
        .gui_tree_add(tv, "Root", 0, "")
        .expect("root item added");
    let child = desktop
        .gui_tree_add(tv, "Child", root, "")
        .expect("child item added");
    assert_eq!(
        desktop.gui_tree_modify(tv, root, "Expand Bold").expect("expand+bold"),
        root
    );
    assert_eq!(
        desktop.gui_tree_modify(tv, child, "Select Vis").expect("select+vis"),
        child
    );
    let _ = desktop.gui_destroy(gui_id);
}

#[test]
fn tab_zorder_sits_behind_siblings_and_updown_attaches_buddy() {
    use ahk::desktop::TheStyleOfTheV1;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GW_HWNDPREV, GetWindow, SendMessageW};

    let mut window = gui::open_of_the_v1("zprobe").expect("window opens");
    let (tab_num, _) = gui::add_named(
        &mut window,
        "Tab3",
        "One|Two",
        "",
        None,
        TheStyleOfTheV1::default(),
    )
    .expect("tab added");
    let (btn_num, _) = gui::add_named(
        &mut window,
        "Button",
        "Help",
        "",
        None,
        TheStyleOfTheV1::default(),
    )
    .expect("button added");
    let (edit_num, _) = gui::add_named(
        &mut window,
        "Edit",
        "23",
        "",
        None,
        TheStyleOfTheV1::default(),
    )
    .expect("edit added");
    let ud_style = TheStyleOfTheV1 {
        range: Some((10, 350)),
        ..Default::default()
    };
    let (ud_num, _) =
        gui::add_named(&mut window, "UpDown", "23", "", None, ud_style).expect("updown added");

    let tab_hwnd = gui::the_control(&window, tab_num).unwrap().handle;
    let btn_hwnd = gui::the_control(&window, btn_num).unwrap().handle;
    let edit_hwnd = gui::the_control(&window, edit_num).unwrap().handle;
    let ud_hwnd = gui::the_control(&window, ud_num).unwrap().handle;

    let prev = unsafe { GetWindow(tab_hwnd, GW_HWNDPREV) };
    assert!(
        !prev.is_null(),
        "Tab3 should sit behind page sibling controls in Z-order"
    );
    assert!(btn_hwnd != tab_hwnd);

    const UDM_GETBUDDY: u32 = 0x046A;
    const UDM_GETRANGE32: u32 = 0x0470;
    let buddy = unsafe { SendMessageW(ud_hwnd, UDM_GETBUDDY, 0, 0) }
        as windows_sys::Win32::Foundation::HWND;
    assert_eq!(buddy, edit_hwnd, "UpDown should auto-buddy onto preceding Edit");
    let mut lo: i32 = 0;
    let mut hi: i32 = 0;
    unsafe {
        SendMessageW(
            ud_hwnd,
            UDM_GETRANGE32,
            &mut lo as *mut i32 as usize,
            &mut hi as *mut i32 as isize,
        );
    }
    assert_eq!((lo, hi), (10, 350), "UpDown range should honor Range10-350");
    let ud_ctrl = gui::the_control(&window, ud_num).unwrap();
    assert_eq!(
        gui::the_text_of(ud_ctrl),
        "23",
        "the_text_of(UpDown) must read position via UDM_GETPOS32 (for v2 .Value / Gui.Submit)"
    );
    assert_eq!(
        gui::the_contents_of_the_v1(ud_ctrl),
        "23",
        "the_contents_of_the_v1(UpDown) must read position via UDM_GETPOS32"
    );
    gui::the_text_is_written(ud_ctrl, "47");
    assert_eq!(gui::the_text_of(ud_ctrl), "47");
    assert_eq!(gui::the_contents_of_the_v1(ud_ctrl), "47");
    gui::the_window_is_closed(&window);
}
