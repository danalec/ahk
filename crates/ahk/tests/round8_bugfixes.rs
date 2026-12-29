//! Round 8 regression and cross-dialect isolation tests.
//!
//! Official oracle baselines:
//! - AutoHotkey v1.1.37.02 (`AutoHotkeyU64.exe`)
//! - AutoHotkey v2.0.33 / v2.0.34 (`AutoHotkey64.exe`)
//! - AutoHotkey v2.1-alpha.40 (`AutoHotkey64.exe`)
//! - AutoHotkey_H v1 (`1.1.37.02-H`)

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use ahk_testkit::{StatefulTestDesktop, run_in, run_with_desktop};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Default)]
struct FakeFilesDesktop {
    disk: BTreeMap<String, Vec<u8>>,
    open: BTreeMap<i64, String>,
    next: i64,
}

impl FakeFilesDesktop {
    fn with_file(path: &str, text: &str) -> Self {
        let mut disk = BTreeMap::new();
        disk.insert(path.to_string(), text.as_bytes().to_vec());
        Self {
            disk,
            open: BTreeMap::new(),
            next: 1,
        }
    }
}

impl Desktop for FakeFilesDesktop {}
impl Pictures for FakeFilesDesktop {}
impl Network for FakeFilesDesktop {}
impl Sound for FakeFilesDesktop {}
impl Machine for FakeFilesDesktop {}
impl Dialogs for FakeFilesDesktop {}
impl Clipboard for FakeFilesDesktop {}
impl Timers for FakeFilesDesktop {}
impl Hotkeys for FakeFilesDesktop {}
impl Windows for FakeFilesDesktop {}
impl WindowsRead for FakeFilesDesktop {}
impl WindowsChange for FakeFilesDesktop {}
impl Keyboard for FakeFilesDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for FakeFilesDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Screen for FakeFilesDesktop {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}
impl Processes for FakeFilesDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Native for FakeFilesDesktop {}
impl Com for FakeFilesDesktop {}
impl Files for FakeFilesDesktop {
    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        let access = match ahk::files::the_mode_of_a_file(mode) {
            Some(ahk::files::TheModeOfAFile::ByPath { access, .. }) => access,
            _ => return Err(format!("unknown mode {mode:?}")),
        };
        match access {
            "r" if !self.disk.contains_key(path) => {
                return Err("(2) The system cannot find the file specified.".into());
            }
            "w" => {
                self.disk.insert(path.to_string(), Vec::new());
            }
            "a" | "rw" => {
                self.disk.entry(path.to_string()).or_default();
            }
            "r" => {}
            other => return Err(format!("unknown access {other:?}")),
        }
        let h = self.next;
        self.next += 1;
        self.open.insert(h, path.to_string());
        Ok(h)
    }

    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        let path = self.open.get(&handle).cloned().ok_or("not open")?;
        let bytes = self.disk.get(&path).cloned().unwrap_or_default();
        let start = pos.max(0) as usize;
        if start >= bytes.len() {
            return Ok(Vec::new());
        }
        let end = start.saturating_add(count.max(0) as usize).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        let path = self.open.get(&handle).cloned().ok_or("not open")?;
        Ok(self.disk.get(&path).map(|f| f.len() as i64).unwrap_or(0))
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        self.open.remove(&handle);
        Ok(())
    }
}

fn run(script: &str, d: &'static dyn Dialect) -> Report {
    run_in(script, d).expect("script should parse").0
}

#[test]
fn r8_1_crash_oom_overflow_and_callback_cap_guards() {
    // Track 1: debug overflow on i64::MIN string coercion, bounded File.Read/RawRead/Seek,
    // ClipboardAll(address, size), ComObjArray OOM, and v1 RegisterCallback param cap.
    assert_eq!(ahk::callback::register_with_event_info("MyFn", 9, None), 0);

    let file_script = r#"
        f := FileOpen("sample.txt", "r", "UTF-8-RAW")
        s := f.Read(10000000000)
        f.Seek(0, 0)
        b := Buffer(5, 0)
        n := f.RawRead(b, 10000000000)
        f.Seek(1, 0)
        sk := f.Seek(9223372036854775807, 1)
        MsgBox(s "|" n "|" sk)
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let mut desktop = FakeFilesDesktop::with_file("sample.txt", "hello");
        let parsed = ahk::parse_with(file_script, d).expect("file script parses");
        let r = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_dialect(d)
            .run(&parsed);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(r.output, ["hello|5|0"]);
    }

    let oom_and_min = r#"
        out := Format("{:d}", "-9223372036854775808")
        out .= "|" Integer("-9223372036854775808")
        out .= "|" Type(-9223372036854775808) ":" (-9223372036854775808)
        out .= "|" 0x10000000000000001
        try {
            ClipboardAll(1, 1000000000000)
            out .= "|cb=OK"
        } catch Error as e {
            out .= "|cb=" Type(e)
        }
        try {
            ComObjArray(3, 1000000000)
            out .= "|com=OK"
        } catch Error as e {
            out .= "|com=" Type(e)
        }
        FileAppend(out, "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(oom_and_min, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(
            r.output,
            ["-9223372036854775808|-9223372036854775808|Integer:-9223372036854775808|1|cb=MemoryError|com=MemoryError"]
        );
    }
}

#[test]
fn r8_2_fast_loop_isset_shadowing_and_a_index_sync_v2_and_v21() {
    // Verified on v2.0.33.0 and v2.1-alpha.40.
    let script = r#"
        class C {
            val => A_Index + g
        }
        readIdx() => A_Index
        f(StrLen) {
            s := 0
            Loop 3
                s += StrLen("abc")
            return s
        }
        testIsSet() {
            arr := [10, , 30], out := ""
            for i, v in arr
                if (i = 2)
                    out .= IsSet(v)
            return out
        }
        obj := C(), g := 10, s := 0, si := 0
        Loop 3 {
            g += 1
            s += obj.val
            si += readIdx()
        }
        FileAppend(testIsSet() "|" f((x) => 100) "|" s "|" si, "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(script, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(r.output, ["0|300|42|6"]);
    }
}

#[test]
fn r8_3_switch_default_loop_until_leak_and_closure_varref_v2_and_v21() {
    // Verified on v2.0.33.0, v2.1-alpha.40, and v1.1.37.02 (for Switch Default:).
    let v2_script = r#"
        sw(x) {
            switch x {
            default:
                return "default"
            case 2:
                return "two"
            }
        }
        out := ""
        Loop Parse "a,b,c,d", "," {
            out .= A_LoopField
            if (A_LoopField = "b")
                continue
        } Until A_LoopField = "b"

        retEarly() {
            Loop Parse "a,b", ","
                return A_LoopField
        }
        leak := ""
        Loop Parse "x,y", "," {
            r := retEarly()
            leak .= A_Index ":" A_LoopField ":" r ";"
        }

        setIt(&r) => r := 77
        outer() {
            local x
            fn := () => setIt(&x)
            fn()
            return x
        }

        y := 0
        g := x => y += x
        imp := ""
        try {
            imp := g(3)
        } catch Error as e {
            imp := Type(e)
        }

        FileAppend(sw(2) "|" sw(9) "|" out "|" leak "|" outer() "|" imp, "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(v2_script, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(r.output, ["two|default|ab|1:x:a;2:y:a;|77|UnsetError"]);
    }

    let v21_script = r#"
        Msg := (!u?.prop) ?? "was_unset"
        FileAppend(Msg, "*")
    "#;
    let r21 = run(v21_script, dialect::v2_1());
    assert!(r21.ok, "{:?}", r21.error);
    assert_eq!(r21.output, ["was_unset"]);

    // Paired v1 non-regression + Switch Default: parity.
    let v1_script = r#"
        x := 2
        switch x {
        default:
            res := "default"
        case 2:
            res := "two"
        }
        FileAppend, %res%, *
    "#;
    let r1 = run(v1_script, dialect::v1());
    assert!(r1.ok, "{:?}", r1.error);
    assert_eq!(r1.output, ["two"]);
}

#[test]
fn r8_4_utf16_instr_regexmatchinfo_strget_and_builtins_v2_and_v21() {
    // Verified on v2.0.33.0 and v2.1-alpha.40.
    let script = r#"
        s := "a😀b😀c"
        out := InStr(s, "b") "|" InStr(s, "c") "|" InStr(s, "😀",, 3) "|" InStr(s, "😀",, -1)
        p := RegExMatch(s, "(😀)(b)", &m)
        out .= "|" p ":" m.Pos ":" m.Len ":" m.Pos[1] ":" m.Len[1] ":" m.Pos[2] ":" m.Len[2] ":" m[1] ":" m[2]

        b := Buffer(10, 0)
        StrPut("hello", b, "UTF-8")
        out .= "|" StrGet(b, -3, "UTF-8")
        try {
            StrGet(Buffer(10), 65001)
            out .= "|oob=OK"
        } catch ValueError {
            out .= "|oob=ValueError"
        }

        b1 := Buffer(8), b2 := Buffer(8)
        NumPut("Ptr", b1.Ptr, b2.Ptr)
        out .= "|" (NumGet(b2, "Ptr") = b1.Ptr)

        out .= "|" Type(Max(9007199254740993, 9007199254740992)) ":" Max(9007199254740993, 9007199254740992)
        out .= "|" Type(Max(2.0, 1))
        out .= "|" IsFloat("1e5") "|" IsNumber("1e5") "|" IsAlnum("a", "Locale")
        try {
            Abs("inf")
            out .= "|inf=OK"
        } catch TypeError {
            out .= "|inf=TypeError"
        }
        try {
            IsAlnum("a", "Bad")
            out .= "|badmode=OK"
        } catch ValueError {
            out .= "|badmode=ValueError"
        }
        try {
            StrReplace("abc", "a", "x", , , "abc")
            out .= "|sr=OK"
        } catch TypeError {
            out .= "|sr=TypeError"
        }
        try {
            x := ("" ~= {})
            out .= "|rxobj=OK"
        } catch TypeError {
            out .= "|rxobj=TypeError"
        }
        FileAppend(out, "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(script, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(
            r.output,
            ["4|7|5|5|2:2:3:2:2:4:1:😀:b|hel|oob=ValueError|1|Integer:9007199254740993|Float|1|1|1|inf=TypeError|badmode=ValueError|sr=TypeError|rxobj=TypeError"]
        );
    }

    // Paired v1 non-regression: "" ~= {} coerces object to "" -> matches (1), and If "1e5" is float -> 0.
    let v1_script = r#"
        o := {}
        x := "1e5"
        f := 0
        if x is float
            f := 1
        FileAppend, % ("" ~= o) "|" f, *
    "#;
    let r1 = run(v1_script, dialect::v1());
    assert!(r1.ok, "{:?}", r1.error);
    assert_eq!(r1.output, ["1|0"]);
}

#[test]
fn r8_5_array_map_strsplit_and_varref_dyn_inc_v2_and_v21() {
    // Verified on v2.0.33.0 and v2.1-alpha.40.
    let script = r#"
        a := [1, 2]
        pr := Type(a.Push(3))
        a.InsertAt(1, 3, 4)
        ah := Array(1, , 3)

        class MyArr extends Array {
        }
        class MyMap extends Map {
        }
        Array.Prototype.Default := 88
        Map.Prototype.Default := 77
        m := Map()
        m.CaseSense := "0"
        cs0 := m.CaseSense
        m.CaseSense := "1"
        cs1 := m.CaseSense
        m.DefineProp("Foo", {Call: (*) => 123})

        ss_u16 := StrSplit("😀a", "").Length
        ss_tail := StrSplit("a-b-c", "", "-", 2)[2]
        ss_frac := StrSplit("a,b,c", ",", , 0.5).Length
        try {
            StrSplit("abc", [""])
            ss_empty := "OK"
        } catch ValueError {
            ss_empty := "ValueError"
        }

        inc(r) => %r%++
        outer() {
            lv := 10
            return inc(&lv) ":" lv
        }

        out := pr "|" a.Length ":" a.Capacity "|" ah.Has(1) ":" ah.Has(2) ":" ah.Has(3)
        out .= "|" Type(MyArr().Clone()) "|" Type(MyMap().Clone())
        out .= "|" ([1, , 3])[2] "|" Map()["missing"]
        out .= "|" cs0 ":" cs1 "|" m.HasMethod("Foo")
        out .= "|" ss_u16 "|" ss_tail "|" ss_frac "|" ss_empty "|" outer()
        FileAppend(out, "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(script, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(
            r.output,
            ["String|5:5|1:0:1|MyArr|MyMap|88|77|Off:On|1|3|b-c|0|ValueError|10:11"]
        );
    }
}

#[test]
fn r8_6_v1_finalization_parity_and_dialect_isolation() {
    // Verified on v1.1.37.02 (`AutoHotkeyU64.exe`).
    let v1_script = r#"
        #NoTrayIcon
        x := 1
        y := x ?? 2
        f := a => a + 1
        g := (a, b) => a + b
        ss := StrSplit("a,b", []).Length()

        s := "aaaa"
        sr := StrReplace(s, "aa", "X", cnt)
        StringReplace, sr2, s, aa, X, All

        list := "foo,bar,baz", vx := "bar", vy := "hello bar world", r1 := 0, r2 := 0
        if vx in %list%
            r1 := 1
        if vy contains %list%
            r2 := 1

        class Meta {
            __Set(k, v) {
                if (k = "trap")
                    return "trapped:" v
            }
        }
        mo := new Meta()
        tret := (mo.trap := 7)

        for fk, fv in [10, 20] {
        }

        lp := ""
        src := "a,b,c,d"
        Loop, Parse, src, `,
        {
            lp .= A_LoopField
            if (A_LoopField = "b")
                continue
        } Until (A_LoopField = "b")

        early() {
            ps := "x,y,z"
            Loop, Parse, ps, `,
                if (A_Index = 2)
                    return A_LoopField
        }
        ai_out := ""
        Loop, 2
            ai_out .= A_Index ":" early() ";"

        arr := [10, 20], obj := {1: "one", a: "alpha"}
        rg := ObjRawGet(arr, 1) "|" ObjRawGet(obj, 1) "|" ObjRawGet(obj, "a")

        pad := " 20200101 "
        ist := 0
        if pad is time
            ist := 1

        o3 := {1: "a", 2: "b", 3: "c"}, rm1 := o3.Remove(1)
        o2 := {a: 1, b: 2, c: 3, d: 4}, dc := o2.Delete("b", "c")
        o4 := {1: "a", 2: "b"}, rm4 := o4.Remove()
        a1 := [10, 20], a1.Delete(1, 2)
        a2 := [10, 20], a2[-1] := "n"
        a3 := [10, 20], a3.InsertAt(0, "zero")
        a4 := [1, 4], a4.InsertAt(2, 2, 3), r4 := a4.RemoveAt(2)

        out := IsObject(f) ":" IsObject(g) ":" (y = "") "|" ss "|" sr ":" cnt "|" sr2
        out .= "|" r1 ":" r2 "|" tret "|" fk ":" fv "|" lp "|" ai_out "|" rg "|" ist
        out .= "|" rm1 ":" o3[1] "|" dc "|" rm4 ":" o4.Count()
        out .= "|" a1.Length() "|" a2.MinIndex() "|" a3[0] ":" a3[1] ":" a3.Length()
        out .= "|" a4.Length() ":" r4 ":" a4[2]
        FileAppend, %out%, *
    "#;
    let r = run(v1_script, dialect::v1());
    assert!(r.ok, "{:?}", r.error);
    assert_eq!(
        r.output,
        ["0:0:1|3|XX:2|XX|1:1|trapped:7|2:20|ab|1:y;2:y;|10|one|alpha|0|a:b|2|b:1|0|-1|zero::3|3:2:3"]
    );
}

#[test]
fn r8_7_h1_vs_v1_parity_fixes() {
    // Verified on official `h-v1` (`1.1.37.02-H`) and Rust `v1`.
    let mut desktop = StatefulTestDesktop::default();
    let script = r#"
        class Parent {
            __New() {
                this._arr := [[11, 12], [21, 22]]
            }
            Prop[] {
                get {
                    return {Hi: "ok"}
                }
            }
            Item[k] {
                get {
                    return this._arr[k]
                }
            }
            GetVal() {
                return "ok"
            }
        }
        class Sub extends Parent {
            Test() {
                return base.Item[2][1] ":" base.Prop.Hi ":" base.GetVal()
            }
        }
        sub := new Sub()
        sub.Item[2][1] := 99
        x := "a" . 1.5
        y := "b" . 0x10
        bx := ByRefObject
        Send, {1 3}{1 down}{1 up}
        FileAppend, % x "|" y "|" sub.Test() "|" sub.Item[2][1] "|" IsObject(bx), *
    "#;
    let rh1 = run_with_desktop(script, dialect::h1(), &mut desktop).expect("h1 parses");
    assert!(rh1.ok, "{:?}", rh1.error);
    assert_eq!(rh1.output, ["a1.5|b0x10|99:ok:ok|99|0"]);
    assert_eq!(
        desktop.pressed_keys.iter().filter(|k| k.0.as_str() == "1").count(),
        3
    );
    assert!(!desktop.keys_held.contains("1"));

    // Paired v2/v2.1 assertion for `super.Item[2][1]`.
    let v2_super = r#"
        class Parent {
            __New() {
                this._arr := [[11, 12], [21, 22]]
            }
            Item[k] => this._arr[k]
        }
        class Sub extends Parent {
            Test() => super.Item[2][1]
        }
        s := Sub()
        s.Item[2][1] := 99
        FileAppend(s.Test(), "*")
    "#;
    for d in [dialect::v2(), dialect::v2_1()] {
        let r = run(v2_super, d);
        assert!(r.ok, "{:?}", r.error);
        assert_eq!(r.output, ["99"]);
    }

    for bad in [
        "A_AhkDir := \"hack\"\n",
        "Null := 42\n",
        "f() {\n    global A_AhkDir\n}\n",
    ] {
        let parsed = ahk::parse_with(bad, dialect::h1());
        if let Ok(loaded) = parsed {
            let mut d = StatefulTestDesktop::default();
            let rep = ahk::runtime::Runtime::new(&mut d, std::time::Duration::from_secs(5))
                .with_dialect(dialect::h1())
                .run(&loaded);
            assert!(!rep.ok, "h1 must reject built-in write/global `{bad}`");
        }
    }
}
