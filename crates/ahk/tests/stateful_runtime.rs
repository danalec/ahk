//! Deterministic stateful integration tests using `ahk-testkit`
//! (`StatefulTestDesktop` + `ManualClock`) across `v1` and `v2`.

use ahk::dialect;
use ahk_testkit::{StatefulTestDesktop, TestWindow, run_in, run_with_desktop};

#[test]
fn deterministic_settimer_fires_repeatedly_during_sleep_with_manual_clock() {
    let v2_src = r#"
count := 0
Tick() {
    global count
    count += 1
}
SetTimer(Tick, 100)
Sleep(550)
SetTimer(Tick, 0)
FileAppend(String(count), "*")
"#;
    let (v2_report, _) = run_in(v2_src, dialect::v2()).expect("v2 loads");
    assert!(v2_report.ok, "{:?}", v2_report.error);
    let n: i64 = v2_report
        .output
        .concat()
        .trim()
        .parse()
        .expect("numeric count");
    assert!(n >= 5, "expected at least 5 timer ticks in 550ms, got {n}");

    let v1_src = r#"
count := 0
SetTimer, Tick, 100
Sleep, 550
SetTimer, Tick, Off
FileAppend, % count, *
ExitApp
Tick:
count += 1
return
"#;
    let (v1_report, _) = run_in(v1_src, dialect::v1()).expect("v1 loads");
    assert!(v1_report.ok, "{:?}", v1_report.error);
    let n1: i64 = v1_report
        .output
        .concat()
        .trim()
        .parse()
        .expect("numeric count");
    assert!(
        n1 >= 5,
        "expected at least 5 v1 timer ticks in 550ms, got {n1}"
    );
}

#[test]
fn virtual_filesystem_roundtrip_across_v1_and_v2() {
    let v2_src = r#"
FileAppend("hello`n", "notes.txt")
FileAppend("world", "notes.txt")
attrs := FileExist("notes.txt")
txt := FileRead("notes.txt")
FileDelete("notes.txt")
after := FileExist("notes.txt")
FileAppend(attrs . "|" . txt . "|" . after, "*")
"#;
    let (r2, d2) = run_in(v2_src, dialect::v2()).expect("v2 loads");
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(r2.output.concat(), "A|hello\nworld|");
    assert!(d2.files.is_empty());

    let v1_src = r#"
FileAppend, alpha, data.txt
FileAppend, -beta, data.txt
attrs := FileExist("data.txt")
FileRead, txt, data.txt
FileDelete, data.txt
after := FileExist("data.txt")
FileAppend, % attrs "|" txt "|" after, *
"#;
    let (r1, d1) = run_in(v1_src, dialect::v1()).expect("v1 loads");
    assert!(r1.ok, "{:?}", r1.error);
    assert_eq!(r1.output.concat(), "A|alpha-beta|");
    assert!(d1.files.is_empty());
}

#[test]
fn window_tree_controls_and_pointer_state_behave_deterministically() {
    let mut desktop = StatefulTestDesktop::default()
        .with_window(
            TestWindow::new(101, "Editor - Untitled", "Notepad")
                .with_control("Edit1", "initial text", 201),
        )
        .with_window(
            TestWindow::new(102, "Calculator", "CalcFrame")
                .with_control("Static1", "42", 202),
        );
    desktop.pointer_window = Some((101, 201));

    let v2_src = r#"
w1 := WinActive("Editor")
WinActivate("Calculator")
w2 := WinActive("Calculator")
txt := ControlGetText("Edit1", "Editor")
MouseMove(250, 350)
MouseGetPos(&mx, &my, &mwin, &mctl)
FileAppend(w1 . "|" . w2 . "|" . txt . "|" . mx . "," . my . "|" . mwin . "|" . mctl, "*")
"#;
    let r2 = run_with_desktop(v2_src, dialect::v2(), &mut desktop).expect("v2 loads");
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(
        r2.output.concat(),
        "101|102|initial text|250,350|101|Edit1"
    );

    let v1_src = r#"
WinActivate, ahk_id 101
ControlGetText, ctxt, Static1, ahk_id 102
MouseMove, 40, 80
MouseGetPos, mx, my, mwin, mctl
FileAppend, % WinActive("Editor") "|" ctxt "|" mx "," my "|" mwin "|" mctl, *
"#;
    let r1 = run_with_desktop(v1_src, dialect::v1(), &mut desktop).expect("v1 loads");
    assert!(r1.ok, "{:?}", r1.error);
    assert_eq!(r1.output.concat(), "0x65|42|40,80|0x65|Edit1");
}

#[test]
fn clipboard_and_keyboard_input_are_captured_in_stateful_desktop() {
    let v2_src = r#"
A_Clipboard := "copied-v2"
SendText("abc")
Click(10, 20, "Right", 2)
FileAppend(A_Clipboard, "*")
"#;
    let (r2, d2) = run_in(v2_src, dialect::v2()).expect("v2 loads");
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(r2.output.concat(), "copied-v2");
    assert_eq!(d2.typed_text, vec!["abc"]);
    assert_eq!(d2.clicks, vec![(10, 20, "right".to_string(), 2)]);
}
