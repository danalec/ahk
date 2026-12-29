//! Regression tests for Round 2 vanilla parity fixes across AutoHotkey
//! v1.1.37.02, v2.0.33, and v2.1-alpha.40:
//! - Load-time rejection `"Jumps cannot exit a FINALLY block."` for `return`,
//!   `break`, `continue`, and `goto` exiting a `finally` block (while allowing
//!   local loop `break`/`continue` and local `goto` labels inside `finally`)
//! - v1 left-associative exponentiation (`2 ** 3 ** 2 = 64`) vs v2 right-associative (`512`)
//! - v2.1 `??=` short-circuiting RHS evaluation when variable already holds a value
//! - v1 `==` / `!==` numeric comparison on two non-quoted-literal numeric variables
//! - v1 `SetFormat, IntegerFast` lazy formatting vs `SetFormat, Integer` eager formatting

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

#[derive(Debug, Default)]
struct Fake;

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
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}
impl Windows for Fake {}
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
impl Com for Fake {}
impl Native for Fake {}

fn run_with(d: &'static dyn Dialect, source: &str) -> Report {
    let nodes = ahk::parse_with(source, d).expect("parse");
    let mut fake = Fake;
    Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(d)
        .run(&nodes)
}

#[test]
fn finally_rejects_exiting_jumps_across_all_dialects() {
    for d in [dialect::v1(), dialect::v2(), dialect::v2_1()] {
        let err_ret = ahk::parse_with("F() {\n try {\n  x := 1\n } finally {\n  return 2\n }\n}\n", d)
            .expect_err("return exiting finally must fail");
        assert_eq!(err_ret.message, "Jumps cannot exit a FINALLY block.");

        let err_brk = ahk::parse_with("Loop 2 {\n try {\n  x := 1\n } finally {\n  break\n }\n}\n", d)
            .expect_err("break exiting finally must fail");
        assert_eq!(err_brk.message, "Jumps cannot exit a FINALLY block.");

        let err_cnt = ahk::parse_with("Loop 2 {\n try {\n  x := 1\n } finally {\n  continue\n }\n}\n", d)
            .expect_err("continue exiting finally must fail");
        assert_eq!(err_cnt.message, "Jumps cannot exit a FINALLY block.");

        let err_goto = ahk::parse_with("try {\n x := 1\n} finally {\n goto done\n}\ndone:\n", d)
            .expect_err("goto exiting finally must fail");
        assert_eq!(err_goto.message, "Jumps cannot exit a FINALLY block.");
    }

    // Local loop break inside finally and local goto inside finally MUST succeed.
    let ok_src = r#"
F() {
    try {
        FileAppend("try`n", "*")
        return "ok"
    } finally {
        Loop 3 {
            if A_Index = 2
                break
            FileAppend("L" . A_Index . "`n", "*")
        }
        goto fin_end
        FileAppend("skip`n", "*")
        fin_end:
        FileAppend("fin_end`n", "*")
    }
}
FileAppend("F=" . F() . "`n", "*")
"#;
    let report = run_with(dialect::v2(), ok_src);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "try\nL1\nfin_end\nF=ok\n");
}

#[test]
fn power_associativity_is_left_in_v1_and_right_in_v2() {
    let r1 = run_with(dialect::v1(), "FileAppend, % (2 ** 3 ** 2), *\n");
    assert!(r1.ok, "error: {:?}", r1.error);
    assert_eq!(r1.console, "64");

    let r2 = run_with(dialect::v2(), "FileAppend(2 ** 3 ** 2, \"*\")\n");
    assert!(r2.ok, "error: {:?}", r2.error);
    assert_eq!(r2.console, "512");
}

#[test]
fn v2_1_coalesce_assign_short_circuits_rhs() {
    let source = r#"
#Requires AutoHotkey v2.1-alpha.40
calls := 0
NextVal() {
    global calls
    calls += 1
    return 77
}
v := unset
v ??= NextVal()
v ??= NextVal()
r := (v ??= NextVal())
FileAppend(v . "|" . r . "|" . calls . "`n", "*")
"#;
    let report = run_with(dialect::v2_1(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "77|77|1\n");
}

#[test]
fn v1_strict_equal_compares_numeric_variables_numerically() {
    let source = r#"
a := "01"
b := "1"
c := "abc"
d := "ABC"
FileAppend, % (a = b) . "|" . (a == b) . "|" . ("01" == "1") . "|" . (c = d) . "|" . (c == d) . "`n", *
"#;
    let report = run_with(dialect::v1(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "1|1|0|1|0\n");
}

#[test]
fn v1_setformat_integerfast_vs_integer_slow() {
    let source = r#"
SetFormat, Integer, H
slow := 255 + 0
SetFormat, Integer, D

SetFormat, IntegerFast, H
fast := 255 + 0
SetFormat, IntegerFast, D

FileAppend, % slow . "|" . fast . "`n", *
"#;
    let report = run_with(dialect::v1(), source);
    assert!(report.ok, "error: {:?}", report.error);
    assert_eq!(report.console, "0xFF|255\n");
}
