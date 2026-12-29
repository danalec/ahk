//! AutoIt v3.3.18.0 dialect integration, parity, and isolation tests (AU0–AU9).
//! Every parity expectation is measured live against official AutoIt3_x64.exe 3.3.18.0.

use ahk::au3::lexer;
use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, DialectId};
use ahk::runtime::{Report, Runtime};
use ahk::surface;
use std::time::Duration;

#[derive(Default)]
struct Au3TestDesktop;
impl Clipboard for Au3TestDesktop {}
impl Com for Au3TestDesktop {}
impl Desktop for Au3TestDesktop {}
impl Dialogs for Au3TestDesktop {}
impl Files for Au3TestDesktop {}
impl Hotkeys for Au3TestDesktop {}
impl Keyboard for Au3TestDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for Au3TestDesktop {}
impl Network for Au3TestDesktop {}
impl Native for Au3TestDesktop {}
impl Pictures for Au3TestDesktop {}
impl Pointer for Au3TestDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for Au3TestDesktop {
    fn run(&mut self, _cmd: &str, _dir: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for Au3TestDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _w: i64,
        _h: i64,
        _path: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("0x000000".to_string())
    }
}
impl Sound for Au3TestDesktop {}
impl Timers for Au3TestDesktop {}
impl Windows for Au3TestDesktop {}
impl WindowsRead for Au3TestDesktop {}
impl WindowsChange for Au3TestDesktop {}

fn run_au3(script: &str) -> Report {
    let stmts = ahk::parse_with(script, dialect::au3()).expect("au3 script parses");
    let mut desktop = Au3TestDesktop;
    Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::au3())
        .run(&stmts)
}

#[test]
fn au3_surface_reports_all_555_measured_entries_implemented() {
    let entries = surface::entries_of(dialect::au3());
    let summary = surface::summary_of(&entries, dialect::au3());
    assert_eq!(summary.dialect, "au3");
    assert_eq!(summary.total, 555);
    assert_eq!(summary.values, 555);
    assert_eq!(summary.pending, 0);
    assert_eq!(summary.refusals, 0);
    assert_eq!(dialect::au3().id(), DialectId::Au3);
    assert!(dialect::au3().id().is_au3());
    assert!(!dialect::au3().id().is_v1_family());
    assert!(!dialect::au3().id().is_v2_family());
}

#[test]
fn au3_precedence_coercion_and_types_match_autoit_3_3_18_0() {
    // AutoIt 3.3.18.0: ^ is left-assoc, unary binds tighter than ^, And/Or equal precedence,
    // "0" is truthy, 0 = "" is True, 0 == "" is False, <=8 hex digits wrap as signed Int32.
    let r = run_au3(
        r#"
        ConsoleWrite((2 ^ 3 ^ 2) & "|" & (-2 ^ 2) & "|" & (Not 2 ^ 3) & "|" & (-Not 0) & "|")
        ConsoleWrite((True Or False And False) & "|" & (Not "0") & "|" & (0 = "") & "|" & (0 == "") & "|")
        ConsoleWrite(0x80000000 & "|" & VarGetType(0x80000000) & "|" & 0x100000000 & "|" & VarGetType(0x100000000))
        "#,
    );
    assert!(r.ok, "au3 error: {:?}", r.error);
    assert_eq!(
        r.output.concat(),
        "64|4|0|-1|False|False|True|False|-2147483648|Int32|4294967296|Int64"
    );
}

#[test]
fn au3_byref_array_elements_enum_const_regex_and_binary_match_autoit_3_3_18_0() {
    // AutoIt 3.3.18.0: ByRef accepts array elements; Enum vars are Const;
    // StringRegExp flag 3 returns full matches when no capture groups;
    // BinaryToString decodes "0x..." hex strings.
    let r = run_au3(
        r#"
        Enum Step *2 $E1 = 1, $E2, $E3
        Func Fill(ByRef $slot, $v)
            $slot = $v
        EndFunc
        Local $arr[3] = [0, 0, 0]
        Fill($arr[1], 77)
        Local $m = StringRegExp("abc123def456", "\d+", 3)
        ConsoleWrite($E1 & "," & $E2 & "," & $E3 & "|" & $arr[1] & "|" & $m[0] & "," & $m[1] & "|" & BinaryToString("0x4869"))
        "#,
    );
    assert!(r.ok, "au3 error: {:?}", r.error);
    assert_eq!(r.output.concat(), "1,2,4|77|123,456|Hi");

    // Reassigning an Enum constant errors (AutoIt 3.3.18.0).
    let r_const = run_au3("Enum $C1 = 5\n$C1 = 9\n");
    assert!(!r_const.ok);
}

#[test]
fn au3_gui_message_loop_and_onevent_mode_and_tray() {
    // AutoIt 3.3.18.0: GUICreate / GUICtrlCreate* / GUICtrlRead / GUICtrlSetData /
    // GUICtrlSendToDummy / GUIGetMsg / GUIDelete / IsHWnd before and after delete.
    let r = run_au3(
        r#"
        Local $h = GUICreate("App", 320, 200)
        Local $alive = IsHWnd($h)
        Local $lbl = GUICtrlCreateLabel("Hello", 10, 10, 100, 20)
        Local $dum = GUICtrlCreateDummy()
        GUICtrlSetData($lbl, "World")
        Local $lbl_txt = GUICtrlRead($lbl)
        GUICtrlSendToDummy($dum, 99)
        Local $msg = GUIGetMsg()
        Local $dv = GUICtrlRead($dum)
        Local $del = GUIDelete($h)
        ConsoleWrite($alive & "|" & IsHWnd($h) & "|" & $lbl_txt & "|" & ($msg = $dum) & "|" & $dv & "|" & $del)
        "#,
    );
    assert!(r.ok, "au3 gui error: {:?}", r.error);
    assert_eq!(r.output.concat(), "1|0|World|True|99|1");

    // OnEvent mode dispatch via GUICtrlSetOnEvent + GUICtrlSendToDummy + GUIGetMsg
    let r2 = run_au3(
        r#"
        Opt("GUIOnEventMode", 1)
        Global $fired = 0
        Func OnDum()
            $fired = @GUI_CtrlId
        EndFunc
        Local $h = GUICreate("Evt", 200, 100)
        Local $dum = GUICtrlCreateDummy()
        GUICtrlSetOnEvent($dum, "OnDum")
        GUICtrlSendToDummy($dum)
        GUIGetMsg()
        ConsoleWrite(($fired = $dum))
        "#,
    );
    assert!(r2.ok, "au3 onevent error: {:?}", r2.error);
    assert_eq!(r2.output.concat(), "True");
}

#[test]
fn au3_dllstruct_and_loopback_tcp_roundtrip() {
    // AutoIt 3.3.18.0: DllStructCreate alignment, packing, char[], wchar[], GetSize/GetData/SetData.
    let r = run_au3(
        r#"
        Local $t = DllStructCreate("int a;short b;byte c;char text[8];double d")
        DllStructSetData($t, "a", 123456)
        DllStructSetData($t, "b", -42)
        DllStructSetData($t, "c", 200)
        DllStructSetData($t, "text", "Hello")
        DllStructSetData($t, "d", 3.5)
        ConsoleWrite(VarGetType($t) & "|" & DllStructGetSize($t) & "|" & DllStructGetData($t, "a") & "|" & DllStructGetData($t, "b") & "|" & DllStructGetData($t, "c") & "|" & DllStructGetData($t, "text") & "|" & DllStructGetData($t, "d"))
        "#,
    );
    assert!(r.ok, "au3 dllstruct error: {:?}", r.error);
    assert_eq!(r.output.concat(), "DLLStruct|24|123456|-42|200|Hello|3.5");

    // Loopback TCP listen/connect/accept/send/recv roundtrip.
    let r_tcp = run_au3(
        r#"
        TCPStartup()
        Local $srv = TCPListen("127.0.0.1", 0)
        Local $port = @extended
        Local $cli = TCPConnect("127.0.0.1", $port)
        Local $acc = -1
        For $i = 1 To 50
            $acc = TCPAccept($srv)
            If $acc > 0 Then ExitLoop
            Sleep(5)
        Next
        TCPSend($cli, "ping")
        Local $got = ""
        For $i = 1 To 50
            $got = TCPRecv($acc, 64)
            If $got <> "" Then ExitLoop
            Sleep(5)
        Next
        TCPCloseSocket($cli)
        TCPCloseSocket($acc)
        TCPCloseSocket($srv)
        TCPShutdown()
        ConsoleWrite(($srv > 0) & "|" & ($cli > 0) & "|" & ($acc > 0) & "|" & $got)
        "#,
    );
    assert!(r_tcp.ok, "au3 tcp error: {:?}", r_tcp.error);
    assert_eq!(r_tcp.output.concat(), "True|True|True|ping");
}

#[test]
fn au3_lexer_handles_all_official_include_files_when_present() {
    let candidates = [
        std::path::Path::new("/mnt/c/Program Files (x86)/AutoIt3/Include"),
        std::path::Path::new(r"C:\Program Files (x86)\AutoIt3\Include"),
    ];
    let Some(inc_dir) = candidates.into_iter().find(|p| p.is_dir()) else {
        return; // Official AutoIt3 not installed on this host
    };
    let mut count = 0usize;
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(inc_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("au3") {
            continue;
        }
        count += 1;
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        if let Err(err) = lexer::tokenize(&text) {
            failures.push(format!(
                "{}:{}:{}: {}",
                path.file_name().unwrap().to_string_lossy(),
                err.line,
                err.column,
                err.message
            ));
        }
    }
    assert!(count >= 100, "expected >= 100 official .au3 files, saw {count}");
    assert!(
        failures.is_empty(),
        "AU1 lexer failed on {} of {} official Include/*.au3 files:\n{}",
        failures.len(),
        count,
        failures.join("\n")
    );
}

#[test]
fn au3_parser_handles_all_official_include_files_when_present() {
    let candidates = [
        std::path::Path::new("/mnt/c/Program Files (x86)/AutoIt3/Include"),
        std::path::Path::new(r"C:\Program Files (x86)\AutoIt3\Include"),
    ];
    let Some(inc_dir) = candidates.into_iter().find(|p| p.is_dir()) else {
        return;
    };
    let mut count = 0usize;
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(inc_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("au3") {
            continue;
        }
        count += 1;
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        if let Err(err) = ahk::parse_with(&text, dialect::au3()) {
            failures.push(format!(
                "{}:{}:{}: {}",
                path.file_name().unwrap().to_string_lossy(),
                err.line,
                err.column,
                err.message
            ));
        }
    }
    assert!(count >= 100);
    assert!(
        failures.is_empty(),
        "AU2 parser failed on {} of {} official Include/*.au3 files:\n{}",
        failures.len(),
        count,
        failures.join("\n")
    );
}
