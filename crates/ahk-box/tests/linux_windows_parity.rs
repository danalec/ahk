#![cfg(target_os = "linux")]
//! End-to-end Linux (`LabDesktop` & `X11Desktop`) parity tests mirroring all
//! Windows fixes from Rounds 4–8 plus Linux trait delegations.

use std::fs;
use std::time::Duration;

use ahk::desktop::{Com, Files, Hotkeys, Keyboard, Machine, Native, Processes, WindowsChange, WindowsRead};
use ahk::dialect;
use ahk::runtime::Runtime;
use ahk_box::desktop::LabDesktop;
use ahk_box::x11::X11Desktop;

use ahk::dialogs::{TheGuiRender, set_the_gui_is_headless, set_the_state_of_gui_render, the_state_of_gui_render};

struct HeadlessGuard {
    prev: TheGuiRender,
}

impl HeadlessGuard {
    fn enable() -> Self {
        let prev = the_state_of_gui_render();
        set_the_gui_is_headless(true);
        Self { prev }
    }
}

impl Drop for HeadlessGuard {
    fn drop(&mut self) {
        set_the_state_of_gui_render(self.prev);
    }
}

#[test]
fn linux_v1_file_move_dir_modes_0_1_2() {
    let root = std::env::temp_dir().join(format!("ahk-lin-movedir-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();

    // Setup for mode 0 (error), mode 1 (nest inside target), mode 2 (merge & overwrite).
    let s0 = root.join("s0");
    let d0 = root.join("d0");
    fs::create_dir_all(&s0).unwrap();
    fs::create_dir_all(&d0).unwrap();
    fs::write(s0.join("a.txt"), b"s0").unwrap();
    fs::write(d0.join("existing.txt"), b"d0").unwrap();

    let s1 = root.join("s1");
    let d1 = root.join("d1");
    fs::create_dir_all(&s1).unwrap();
    fs::create_dir_all(&d1).unwrap();
    fs::write(s1.join("m1.txt"), b"m1").unwrap();
    fs::write(d1.join("k1.txt"), b"k1").unwrap();

    let s2 = root.join("s2");
    let d2 = root.join("d2");
    fs::create_dir_all(&s2).unwrap();
    fs::create_dir_all(&d2).unwrap();
    fs::write(s2.join("shared.txt"), b"new").unwrap();
    fs::write(s2.join("only_src.txt"), b"src").unwrap();
    fs::write(d2.join("shared.txt"), b"old").unwrap();
    fs::write(d2.join("only_dst.txt"), b"dst").unwrap();

    let script = format!(
        r#"
FileMoveDir, {s0}, {d0}, 0
e0 := ErrorLevel
FileMoveDir, {s1}, {d1}, 1
e1 := ErrorLevel
FileMoveDir, {s2}, {d2}, 2
e2 := ErrorLevel
FileAppend, %e0%|%e1%|%e2%`n, *
"#,
        s0 = s0.display(),
        d0 = d0.display(),
        s1 = s1.display(),
        d1 = d1.display(),
        s2 = s2.display(),
        d2 = d2.display(),
    );
    let d_v1 = dialect::v1();
    let parsed = ahk::parse_with(&script, d_v1).expect("parse v1");
    let mut desktop = LabDesktop::new();
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d_v1)
        .run(&parsed);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.console.trim(), "1|0|0");
    assert!(s0.exists());
    assert!(!s1.exists());
    assert!(d1.join("s1").join("m1.txt").exists());
    assert!(!s2.exists());
    assert_eq!(fs::read_to_string(d2.join("shared.txt")).unwrap(), "new");
    assert!(d2.join("only_src.txt").exists());
    assert!(d2.join("only_dst.txt").exists());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn linux_file_length_and_date_format() {
    let root = std::env::temp_dir().join(format!("ahk-lin-filelen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let path = root.join("len.bin");
    fs::write(&path, b"abcdef").unwrap();

    let script = format!(
        r#"
f := FileOpen("{p}", "rw")
f.Length := 10
len1 := f.Length
f.Length := 3
len2 := f.Length
f.Close()
sd := FormatTime("20260405093000", "ShortDate")
tm := FormatTime("20260405093000", "Time")
FileAppend(len1 "|" len2 "|" sd "|" tm "`n", "*")
"#,
        p = path.display()
    );
    let d2 = dialect::v2();
    let parsed = ahk::parse_with(&script, d2).expect("parse v2");
    let mut desktop = LabDesktop::new();
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d2)
        .run(&parsed);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.console.trim(), "10|3|4/5/2026|9:30 AM");
    assert_eq!(fs::read(&path).unwrap(), b"abc");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn linux_callback_free_and_com_dictionary_enum() {
    let d2 = dialect::v2();
    let parsed = ahk::parse_with(
        r#"
fn := (*) => 1
Loop 80 {
    addr := CallbackCreate(fn, , 0)
    if !addr
        throw Error("CallbackCreate failed at " A_Index)
    CallbackFree(addr)
}
dict := ComObject("Scripting.Dictionary")
dict["alpha"] := 10
dict["beta"] := 20
keys := ""
for k in dict
    keys .= (keys ? "," : "") k
FileAppend(keys "`n", "*")
"#,
        d2,
    )
    .expect("parse v2");
    let mut desktop = LabDesktop::new();
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d2)
        .run(&parsed);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.console.trim(), "alpha,beta");
}

#[test]
fn linux_v2_gui_full_parity_listview_radio_check3_listbox_multi_treeview() {
    let _guard = HeadlessGuard::enable();
    let d2 = dialect::v2();
    let parsed = ahk::parse_with(
        r#"
g := Gui("", "LinuxParity")
g.BackColor := "112233"
g.MarginX := 12
g.MarginY := 8

lv := g.AddListView("w300 h200", ["Name", "Age"])
lv.Add("", "Alice", "30")
lv.Add("Select", "Bob", "25")
lv.Add("", "Carol", "40")
cntAll := lv.GetCount()
cntSel := lv.GetCount("S")
cntCol := lv.GetCount("Col")
hdrBefore := lv.GetText(0, 1) ":" lv.GetText(0, 2)
lv.ModifyCol(2, "", "Years")
hdrAfter := lv.GetText(0, 2)
col3 := lv.InsertCol(3, "", "City")
delCol := lv.DeleteCol(3)
delRow := lv.Delete(1)

g.AddRadio("vRad Group", "Opt1")
g.AddRadio("Checked", "Opt2")
g.AddRadio("", "Opt3")

cb := g.AddCheckBox("vChk Check3", "TriLabel")
cb.Value := -1
cbValMid := cb.Value
cbText := cb.Text

lb := g.AddListBox("vLb Multi", ["Alpha", "Beta", "Gamma"])
lb.Choose(1)
lb.Choose(3)
lbVals := lb.Value
lbChoiceStr := lbVals[1] "," lbVals[2]

tv := g.AddTreeView()
rootId := tv.Add("InitialRoot")
tv.Modify(rootId, "", "RenamedRoot")
tvText := tv.GetText(rootId)

ed := g.AddEdit("vEd", "hello")
ed.SetFont("s12 bold", "Sans")
g.Show("w420 h320")
g.GetPos(&gx, &gy, &gw, &gh)
saved := g.Submit(false)

res := cntAll "|" cntSel "|" cntCol "|" hdrBefore "|" hdrAfter "|" col3 "|" delCol "|" delRow
res .= "|" saved.Rad "|" saved.Chk "|" cbValMid "|" cbText "|" lbChoiceStr "|" tvText "|" gw "x" gh
g.Destroy()
FileAppend(res "`n", "*")
"#,
        d2,
    )
    .expect("parse v2");

    let mut desktop = LabDesktop::new();
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d2)
        .run(&parsed);
    assert!(report.ok, "{:?}", report.error);
    // Measured on official AutoHotkey v2.0.33.0 via ahk-mcp:
    // `ListView.DeleteCol` and `ListView.Delete` return empty string `""`.
    assert_eq!(
        report.console.trim(),
        "3|1|2|Name:Age|Years|3|||2|-1|-1|TriLabel|1,3|RenamedRoot|420x320"
    );
}

#[test]
fn linux_gui_snapshot_and_x11_delegations_smoke() {
    let _guard = HeadlessGuard::enable();
    let mut lab = LabDesktop::new();
    let hwnd = lab.gui_open("SnapTitle").expect("gui_open");
    assert!(lab.gui_is_open());
    lab.gui_show(hwnd).expect("gui_show");
    let snap = lab.dbg_gui_snapshot();
    assert_eq!(snap.len(), 1);
    assert_eq!(snap[0].title, "SnapTitle");
    assert!(snap[0].visible);
    assert_eq!(lab.dbg_gui_set_visible(Some(hwnd), false), vec![hwnd]);
    let snap2 = lab.dbg_gui_snapshot();
    assert!(!snap2[0].visible);
    lab.gui_destroy(hwnd).expect("gui_destroy");
    assert!(!lab.gui_is_open());

    // Exercise X11Desktop trait forwarders (without requiring an X11 display server)
    let mut x11 = X11Desktop::new();
    assert!(!WindowsRead::gui_is_open(&mut x11));
    assert_eq!(WindowsRead::gui_events(&mut x11).unwrap(), Vec::<String>::new());
    assert!(!Machine::tray_exit_was_asked(&mut x11));
    assert!(Processes::run_with_pid(&mut x11, "echo x11_ok", "").is_ok());
    assert!(Keyboard::joystick_state(&mut x11, &ahk::keys::TheJoystick::Axes { joystick: 15 }).is_ok());
    assert!(Hotkeys::install_keybd_hook(&mut x11, false, false).is_ok());
    assert!(Hotkeys::install_mouse_hook(&mut x11, false, false).is_ok());
    let _ = Hotkeys::prior_key(&x11);
    let _ = Com::com_enum_items(&mut x11, &ahk::desktop::ComObject { pointer: 0, kind: 9 });
    Native::free_callback(&mut x11, 0);
    assert!(Files::move_dir_of_the_v1(&mut x11, "/nonexistent_a", "/nonexistent_b", 0).is_err());
    assert!(WindowsChange::menu_release(&mut x11, 999_999).is_ok());
    assert!(Machine::tray_of_the_script_is_removed(&mut x11).is_ok());

    // Exercise set_lock_always & v1_gui_control_color on LabDesktop and X11Desktop
    assert!(Keyboard::set_lock_always(&mut lab, "CapsLock", Some(false)).is_ok());
    assert!(Keyboard::set_lock_always(&mut lab, "CapsLock", None).is_ok());
    assert!(Keyboard::set_lock_always(&mut x11, "CapsLock", Some(false)).is_ok());
    assert!(Keyboard::set_lock_always(&mut x11, "CapsLock", None).is_ok());

    let d1 = dialect::v1();
    let parsed_v1 = ahk::parse_with(
        r#"
Gui, Color, 112233, 445566
Gui, Add, Text,, ColorTest
Gui, Show, w200 h100 Hide
Gui, Destroy
"#,
        d1,
    )
    .expect("parse v1");
    let rep_v1 = Runtime::new(&mut lab, Duration::from_secs(5))
        .with_dialect(d1)
        .run(&parsed_v1);
    assert!(rep_v1.ok, "{:?}", rep_v1.error);

    WindowsChange::v1_gui_open(&mut x11, "1", "C").expect("v1_gui_open");
    assert!(WindowsChange::v1_gui_control_color(&mut x11, "1", "AABBCC").is_ok());
    assert!(WindowsChange::v1_gui_control_color(&mut x11, "1", "").is_ok());
    WindowsChange::v1_gui_destroy(&mut x11, "1").expect("v1_gui_destroy");
}
