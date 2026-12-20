#![cfg(windows)]
//! Round 6 real WindowsDesktop parity tests:
//! - R6-4: v2.1 `DllCall` passing >8-byte `Struct` directly mutates live struct memory
//! - R6-7: GUI `ListView.GetCount("S")` and `ListView.GetText(0, col)` headers
//! - R6-8: GUI `Radio` group `Submit` 1-based index and `Check3` `-1` indeterminate

use std::time::Duration;

use ahk::dialect;
use ahk::runtime::Runtime;
use ahk_box::windows::WindowsDesktop;

#[test]
fn r6_4_windows_desktop_struct_dllcall() {
    let mut desktop = WindowsDesktop::new();
    let d21 = dialect::v2_1();
    let p21 = ahk::parse_with(
        r#"
struct Pt {
    x : Int32
    y : Int32
}
struct Rect {
    tl : Pt
    br : Pt
    tag : UInt8
    pad_after : Int64
}
rc := Rect()
rc.tl.x := 1, rc.tl.y := 2, rc.br.x := 5, rc.br.y := 6
DllCall("user32\OffsetRect", Rect, rc, "Int", 10, "Int", 20)
FileAppend(rc.tl.x "," rc.tl.y "," rc.br.x "," rc.br.y "`n", "*")
"#,
        d21,
    )
    .expect("parse v2.1");
    let r21 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d21)
        .run(&p21);
    assert!(r21.ok, "{:?}", r21.error);
    assert_eq!(r21.console.trim(), "11,22,15,26");
}

#[test]
fn r6_7_r6_8_windows_desktop_gui_parity() {
    let mut desktop = WindowsDesktop::new();
    let d2 = dialect::v2();
    let p2 = ahk::parse_with(
        r#"
g := Gui()
lv := g.AddListView("w300 h200", ["Name", "Age"])
lv.Add("", "Alice", "30")
lv.Add("Select", "Bob", "25")
lv.Add("", "Carol", "40")
cntSel := lv.GetCount("S")
hdr := lv.GetText(0, 1) ":" lv.GetText(0, 2)

g.AddRadio("vRad Group", "Opt1")
g.AddRadio("Checked", "Opt2")
g.AddRadio("", "Opt3")
cb := g.AddCheckBox("vChk Check3", "Tri")
cb.Value := -1
saved := g.Submit(false)
res := cntSel "|" hdr "|" saved.Rad "|" saved.Chk "|" cb.Value
g.Destroy()
FileAppend(res "`n", "*")
"#,
        d2,
    )
    .expect("parse v2");
    let r2 = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d2)
        .run(&p2);
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(r2.console.trim(), "1|Name:Age|2|-1|-1");
}
