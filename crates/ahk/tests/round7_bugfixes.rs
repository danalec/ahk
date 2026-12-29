//! Round 7 regression and cross-dialect isolation tests.
//!
//! Official oracle baselines:
//! - AutoHotkey v1.1.37.02 (`AutoHotkeyU64.exe`)
//! - AutoHotkey v2.0.33 / v2.0.34 (`AutoHotkey64.exe`)
//! - AutoHotkey v2.1-alpha.40 (`AutoHotkey64.exe`)
//! - AutoHotkey_H v1 (`1.1.37.02-H`) & v2 (`2.0-H`)

use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, ComObject, ComValue, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine,
    Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange,
    WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};

#[derive(Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Sound for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Com for Fake {
    fn com_value_is_made(&mut self, kind: i64, value: ComValue) -> Result<ComObject, String> {
        let pointer = match value {
            ComValue::Number(n) => n as i64 as u64,
            ComValue::Pointer(p) => p,
            ComValue::Text(_) => 0,
        };
        Ok(ComObject { pointer, kind })
    }
}
impl Machine for Fake {}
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
impl Processes for Fake {
    fn run(&mut self, _target: &str, _args: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _p: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Windows for Fake {}

fn run_with(d: &'static dyn Dialect, source: &str) -> Report {
    let parsed = ahk::parse_with(source, d).expect("parse");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d)
        .run(&parsed)
}

#[test]
fn r7_1_regexreplace_single_digit_and_literal_backslash_v2_and_v1() {
    // Measured on AutoHotkey v2.0.33: RegExReplace("abc", "(b)", "$10|$1|${1}0|\1") -> "ab0|b|b0|\1c"
    // and with 10 groups, "$10|${10}|$U10|$U{10}" -> "a0|j|A0|J".
    let v2 = run_with(
        dialect::v2(),
        r#"
FileAppend RegExReplace("abc", "(b)", "$10|$1|${1}0|\1") "`n", "*"
FileAppend RegExReplace("abcdefghij", "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)", "$10|${10}|$U10|$U{10}"), "*"
"#,
    );
    assert!(v2.ok, "{:?}", v2.error);
    assert_eq!(v2.output.concat(), "ab0|b|b0|\\1c\na0|j|A0|J");

    // Paired v1 non-regression (AutoHotkey v1.1.37.02).
    let v1 = run_with(
        dialect::v1(),
        r#"
FileAppend % RegExReplace("abc", "(b)", "$10|$1|${1}0|\1"), *
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(v1.output.concat(), "ab0|b|b0|\\1c");
}

#[test]
fn r7_2_v1_class_meta_fallthrough_and_v2_non_regression() {
    // Measured on AutoHotkey v1.1.37.02:
    // Child.__Get -> Parent.__Get -> own prop/blank when no `return <expr>`;
    // Child.__Set -> Parent.__Set -> own store when no `return <expr>`;
    // Child.__Call -> Parent.__Call -> blank when no `return <expr>`.
    let v1 = run_with(
        dialect::v1(),
        r#"
class Parent {
    p := "from_p"
    __Get(k) {
        global log
        log .= "PG:" k ";"
        if (k = "phit")
            return "PVAL"
    }
    __Set(k, v) {
        global log
        log .= "PS:" k "=" v ";"
        if (k = "pblock")
            return "pb"
    }
    __Call(m, a*) {
        global log
        log .= "PC:" m ";"
        if (m = "pcall")
            return "PCVAL"
    }
}
class Child extends Parent {
    __Get(k) {
        global log
        log .= "CG:" k ";"
        if (k = "chit")
            return "CVAL"
    }
    __Set(k, v) {
        global log
        log .= "CS:" k "=" v ";"
        if (k = "cblock")
            return "cb"
    }
    __Call(m, a*) {
        global log
        log .= "CC:" m ";"
        if (m = "ccall")
            return "CCVAL"
    }
}
log := ""
c := new Child()
r1 := c.chit "|" c.phit "|" c.p "|" c.miss
c.cblock := 1
c.pblock := 2
c.ok := 3
r2 := c.ccall() "|" c.pcall() "|" c.cmiss()
FileAppend % log "||" r1 "||" ObjHasKey(c, "cblock") ObjHasKey(c, "pblock") ObjHasKey(c, "ok") c.ok "||" r2, *
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(
        v1.output.concat(),
        "CG:chit;CG:phit;PG:phit;CG:miss;PG:miss;CS:cblock=1;CS:pblock=2;PS:pblock=2;CS:ok=3;PS:ok=3;CC:ccall;CC:pcall;PC:pcall;CC:cmiss;PC:cmiss;||CVAL|PVAL|from_p|||0013||CCVAL|PCVAL|"
    );

    // Paired v2 non-regression (AutoHotkey v2.0.33): first __Set stops without storing property.
    let v2 = run_with(
        dialect::v2(),
        r#"
class Parent {
    __Set(n, p, v) => "parent"
}
class Child extends Parent {
    __Set(n, p, v) {
        global seen
        seen .= "C:" n "=" v ";"
    }
}
seen := ""
c := Child()
c.x := 10
FileAppend seen "|" c.HasOwnProp("x"), "*"
"#,
    );
    assert!(v2.ok, "{:?}", v2.error);
    assert_eq!(v2.output.concat(), "C:x=10;|0");
}

#[test]
fn r7_3_v1_compound_integer_div_zero_and_v2_non_regression() {
    // Measured on AutoHotkey v1.1.37.02: `y := 5; y //= 0` -> y == "".
    let v1 = run_with(
        dialect::v1(),
        r#"
#NoEnv
y := 5
y //= 0
FileAppend, [%y%], *
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(v1.output.concat(), "[]");

    // Paired v2 non-regression: `y //= 0` throws ZeroDivisionError.
    let v2 = run_with(
        dialect::v2(),
        r#"
y := 5
try {
    y //= 0
    FileAppend "noerr", "*"
} catch ZeroDivisionError {
    FileAppend "zero_err", "*"
}
"#,
    );
    assert!(v2.ok, "{:?}", v2.error);
    assert_eq!(v2.output.concat(), "zero_err");
}

#[test]
fn r7_4_v1_global_fast_loop_isolation_vs_v2() {
    // Measured on AutoHotkey v1.1.37.02: global Loop with `trace=false` must not leak v2 math errors.
    let v1 = run_with(
        dialect::v1(),
        r#"
#NoEnv
x := "abc"
n := 1
Loop 1 {
    a := -x
    b := x + 1
    c := n / 0
    d := n << 64
}
FileAppend, a=[%a%] b=[%b%] c=[%c%] d=[%d%], *
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(v1.output.concat(), "a=[] b=[] c=[] d=[1]");

    // Paired v2 non-regression: global Loop 1 still raises TypeError on `- "abc"`.
    let v2 = run_with(
        dialect::v2(),
        r#"
x := "abc"
loop 1 {
    a := -x
}
"#,
    );
    assert!(!v2.ok);
}

#[test]
fn r7_5_h2_objdump_map_and_h1_objload_int_keys() {
    // Measured on AHK_H v2-H: ObjDump(Map) + ObjLoad restores Map keys/values cleanly.
    let h2 = run_with(
        dialect::h2(),
        r#"
m := Map("k", 123, 7, "seven", 2.5, "flt")
b := ObjDump(m)
m2 := ObjLoad(b.Ptr)
m3 := ObjLoad(b)
FileAppend (Type(m2) = "Map") "|" m2["k"] "|" m2[7] "|" m2[2.5] "|" m3["k"], "*"
"#,
    );
    assert!(h2.ok, "{:?}", h2.error);
    assert_eq!(h2.output.concat(), "1|123|seven|flt|123");

    // Measured on AHK_H v1-H: ObjDump([1, "two", 3.5]) + ObjLoad restores Length()=3 and integer keys.
    let h1 = run_with(
        dialect::h1(),
        r#"
a := [1, "two", 3.5]
sz := ObjDump(a, buf)
a2 := ObjLoad(&buf)
FileAppend % (sz > 0) "|" a2.Length() "|" a2[1] "|" a2[2] "|" Round(a2[3], 1), *
"#,
    );
    assert!(h1.ok, "{:?}", h1.error);
    assert_eq!(h1.output.concat(), "1|3|1|two|3.5");
}

#[test]
fn r7_6_slow_step_multibyte_utf8_truncation_no_panic() {
    let source = format!(
        "f() {{\n    Sleep(120)\n    return \"{}ééééé\"\n}}\nx := f()\n",
        "a".repeat(235)
    );
    let parsed = ahk::parse_with(&source, dialect::v2()).expect("parse");
    let mut desktop = Fake;
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect::v2())
        .with_structured_trace(1024)
        .run(&parsed);
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn r7_7_struct_array_and_clipboardall_oom_and_comobjflags_min() {
    // v2.1 struct array mul overflow & oversized buffer fail gracefully with "Out of memory.".
    let v21 = run_with(
        dialect::v2_1(),
        r#"
out := ""
try {
    T := Int32[4611686018427387904]
    x := T()
    out .= "noerr1|"
} catch as e {
    out .= e.Message "|"
}
try {
    U := Int32[1000000000000]
    y := U()
    out .= "noerr2"
} catch as e {
    out .= e.Message
}
FileAppend out, "*"
"#,
    );
    assert!(v21.ok, "{:?}", v21.error);
    assert_eq!(v21.output.concat(), "Out of memory.|Out of memory.");

    // v2 ClipboardAll(Buffer(1), 1e12) fails cleanly with "Out of memory.".
    let v2_clip = run_with(
        dialect::v2(),
        r#"
b := Buffer(1)
try {
    c := ClipboardAll(b, 1000000000000)
    FileAppend "noerr", "*"
} catch as e {
    FileAppend e.Message, "*"
}
"#,
    );
    assert!(v2_clip.ok, "{:?}", v2_clip.error);
    assert_eq!(v2_clip.output.concat(), "Out of memory.");

    // Paired v1 & v2 ComObjFlags(c, i64::MIN) no negation overflow panic.
    let v2_flags = run_with(
        dialect::v2(),
        r#"
c := ComValue(3, 42)
ComObjFlags(c, -9223372036854775808)
FileAppend ComObjFlags(c), "*"
"#,
    );
    assert!(v2_flags.ok, "{:?}", v2_flags.error);
    let v1_flags = run_with(
        dialect::v1(),
        r#"
c := ComObj(3, 42)
ComObjFlags(c, -9223372036854775808)
FileAppend % ComObjFlags(c), *
"#,
    );
    assert!(v1_flags.ok, "{:?}", v1_flags.error);
}
