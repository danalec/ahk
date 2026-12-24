#![no_main]
use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::parser::parse_with;
use ahk::runtime::Runtime;
use core::time::Duration;
use libfuzzer_sys::fuzz_target;

#[derive(Default)]
struct FuzzDesktop;

impl Clipboard for FuzzDesktop {}
impl Com for FuzzDesktop {}
impl Desktop for FuzzDesktop {}
impl Dialogs for FuzzDesktop {}
impl Files for FuzzDesktop {}
impl Hotkeys for FuzzDesktop {}
impl Keyboard for FuzzDesktop {
    fn type_text(&mut self, _: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for FuzzDesktop {}
impl Network for FuzzDesktop {}
impl Native for FuzzDesktop {}
impl Pictures for FuzzDesktop {}
impl Pointer for FuzzDesktop {
    fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for FuzzDesktop {
    fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for FuzzDesktop {
    fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
        Ok("#000000".to_string())
    }
}
impl Sound for FuzzDesktop {}
impl Timers for FuzzDesktop {}
impl Windows for FuzzDesktop {}
impl WindowsChange for FuzzDesktop {}
impl WindowsRead for FuzzDesktop {}

fuzz_target!(|data: &[u8]| {
    if data.len() < 2 || data.len() > 1024 {
        return;
    }
    let Ok(src) = core::str::from_utf8(&data[1..]) else {
        return;
    };
    let d = match data[0] % 3 {
        0 => dialect::v2(),
        1 => dialect::v2_1(),
        _ => dialect::v1(),
    };
    let Ok(ast) = parse_with(src, d) else {
        return;
    };
    let mut d1 = FuzzDesktop;
    let r_fast = Runtime::new(&mut d1, Duration::from_millis(25))
        .with_dialect(d)
        .with_fast_loop_disabled(false)
        .run(&ast);
    if r_fast
        .error
        .as_deref()
        .is_some_and(|e| e.contains("timed out") || e.contains("timeout"))
    {
        return;
    }
    let mut d2 = FuzzDesktop;
    let r_slow = Runtime::new(&mut d2, Duration::from_millis(25))
        .with_dialect(d)
        .with_fast_loop_disabled(true)
        .run(&ast);
    if r_slow
        .error
        .as_deref()
        .is_some_and(|e| e.contains("timed out") || e.contains("timeout"))
    {
        return;
    }
    assert_eq!(r_fast.ok, r_slow.ok, "fast_loop vs AST ok mismatch on:\n{src}");
    assert_eq!(
        r_fast.output, r_slow.output,
        "fast_loop vs AST output mismatch on:\n{src}"
    );
});
