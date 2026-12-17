//! Round 5 vanilla parity regression tests:
//! - R5-1: `OnMessage` multi-handler chains (`MaxThreads` `-1` prepend, `0` remove
//!   specific callback leaving others intact, `""` / unset continues chain, integer
//!   return including `0` stops chain) in both v2 and v1 (object callbacks)
//! - R5-2: `Tab.UseTab(...)` & `Tab.UseTab()` do NOT clobber the active selected tab
//!   (`.Value`, `.Text`, `Gui.Submit`)
//! - R5-3: `ListBox` with `Multi` returns `""` when nothing selected and `Array` of
//!   strings (`.Text` / `Submit`) or 1-based ints (`.Value` / `Submit AltSubmit`)
//! - R5-4: `Hotkey("InvalidKey", ...)` throws `ValueError: Invalid key name.`

use std::collections::BTreeMap;
use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, ThePlaceOfTheV1, TheStyleOfTheV1, Timers,
    Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};

#[derive(Default)]
struct GuiMsgDesktop {
    next_win: u64,
    next_ctrl: u64,
    items: BTreeMap<u64, Vec<String>>,
    multi: BTreeMap<u64, bool>,
    choices: BTreeMap<u64, Vec<i64>>,
    events: Vec<String>,
}

impl Desktop for GuiMsgDesktop {}
impl Pictures for GuiMsgDesktop {}
impl Dialogs for GuiMsgDesktop {}
impl Files for GuiMsgDesktop {}
impl Clipboard for GuiMsgDesktop {}
impl Timers for GuiMsgDesktop {}
impl Hotkeys for GuiMsgDesktop {
    fn register_hotkey(&mut self, _name: &str) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Sound for GuiMsgDesktop {}
impl Native for GuiMsgDesktop {}
impl Network for GuiMsgDesktop {}
impl Com for GuiMsgDesktop {}
impl Machine for GuiMsgDesktop {}
impl Keyboard for GuiMsgDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for GuiMsgDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for GuiMsgDesktop {
    fn run(&mut self, _target: &str, _args: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for GuiMsgDesktop {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _p: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}

impl WindowsRead for GuiMsgDesktop {
    fn carries_the_gui(&mut self) -> bool {
        true
    }
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        Ok(self.items.get(&number).cloned().unwrap_or_default())
    }
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        Ok(self
            .choices
            .get(&number)
            .and_then(|v| v.first().copied())
            .unwrap_or(0))
    }
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        Ok(self.choices.get(&number).cloned().unwrap_or_default())
    }
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        Ok(std::mem::take(&mut self.events))
    }
}

impl WindowsChange for GuiMsgDesktop {
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        self.next_win += 1;
        Ok(self.next_win)
    }
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_add_with_options(
        &mut self,
        _handle: u64,
        kind: &str,
        _name: &str,
        text: &str,
        style: TheStyleOfTheV1,
        _place: ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.next_ctrl += 1;
        let id = self.next_ctrl;
        let lower = kind.to_ascii_lowercase();
        let items: Vec<String> = if text.is_empty() {
            Vec::new()
        } else {
            text.split('|').map(|s| s.to_string()).collect()
        };
        let is_multi = lower == "listbox" && (style.add & (0x0008 | 0x0800)) != 0;
        self.multi.insert(id, is_multi);
        if matches!(lower.as_str(), "tab" | "tab2" | "tab3") && !items.is_empty() {
            let pick = style.choose.unwrap_or(1);
            if pick > 0 {
                self.choices.insert(id, vec![pick]);
            }
        } else if let Some(pick) = style.choose
            && pick > 0
        {
            self.choices.insert(id, vec![pick]);
        }
        self.items.insert(id, items);
        Ok((id, format!("{kind}{id}")))
    }
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        let is_multi = self.multi.get(&number).copied().unwrap_or(false);
        if is_multi {
            let list = self.choices.entry(number).or_default();
            if index <= 0 {
                list.clear();
            } else if !list.contains(&index) {
                list.push(index);
                list.sort();
            }
        } else if index <= 0 {
            self.choices.remove(&number);
        } else {
            self.choices.insert(number, vec![index]);
        }
        Ok(())
    }
    fn watch_a_message(&mut self, number: i64) -> Result<(), String> {
        if number == 0x5559 {
            // Trigger delivery of 0x5556 (21846) on sentinel watch.
            self.events.push("message:21846:1:2:100".to_string());
        }
        Ok(())
    }
}

impl Windows for GuiMsgDesktop {}

fn run_with(d: &'static dyn Dialect, source: &str) -> (Report, GuiMsgDesktop) {
    let mut desktop = GuiMsgDesktop::default();
    let parsed = ahk::parse_with(source, d).expect("parse");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d)
        .run(&parsed);
    (report, desktop)
}

#[test]
fn r5_1_on_message_multi_handler_chain_order_and_specific_unregister() {
    let source = r#"
om := ""
F1(w, l, m, h) {
    global om
    om .= "F1;"
}
F2(w, l, m, h) {
    global om
    om .= "F2;"
    return ""
}
F3(w, l, m, h) {
    global om
    om .= "F3;"
    return 0
}
F4(w, l, m, h) {
    global om
    om .= "F4;"
    return 99
}
Pre(w, l, m, h) {
    global om
    om .= "Pre;"
}
Trigger(w, l, m, h) => 0

OnMessage(0x5556, F1)
OnMessage(0x5556, F2)
OnMessage(0x5556, F3)
OnMessage(0x5556, F4)
OnMessage(0x5556, Pre, -1)
; Trigger delivery of 0x5556 via sentinel watch; step runs pending events
OnMessage(0x5559, Trigger)
s1 := om

; Unregister ONLY F3 and Pre; F1, F2, F4 must remain intact!
OnMessage(0x5556, F3, 0)
OnMessage(0x5556, Pre, 0)
om := ""
OnMessage(0x5559, Trigger)
s2 := om
MsgBox s1 "|" s2
"#;
    let (report, _) = run_with(dialect::v2(), source);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Pre;F1;F2;F3;|F1;F2;F4;"]);

    // Also verify v1 object-callback OnMessage chains & specific unregister
    let v1_source = r#"
#NoEnv
om := ""
f1 := Func("V1F1")
f2 := Func("V1F2")
tr := Func("V1Tr")
OnMessage(0x5556, f1)
OnMessage(0x5556, f2)
OnMessage(0x5559, tr)
Sleep, 1
s1 := om
OnMessage(0x5556, f2, 0)
om := ""
OnMessage(0x5559, tr)
Sleep, 1
s2 := om
MsgBox % s1 "|" s2
ExitApp

V1F1(w, l, m, h) {
    global om
    om .= "1(" w "," l ");"
}
V1F2(w, l, m, h) {
    global om
    om .= "2(" w "," l ");"
    return 42
}
V1Tr(w, l, m, h) {
    return 0
}
"#;
    let (v1_report, _) = run_with(dialect::v1(), v1_source);
    assert!(v1_report.ok, "{:?}", v1_report.error);
    assert_eq!(v1_report.output, vec!["1(1,2);2(1,2);|1(1,2);"]);
}

#[test]
fn r5_2_tab_usetab_does_not_clobber_active_selection() {
    let (report, _) = run_with(
        dialect::v2(),
        r#"
g := Gui()
t := g.Add("Tab3", "vMyTab", ["Tab1", "Tab2", "Tab3"])
s0 := t.Value ":" t.Text
t.UseTab(2)
s1 := t.Value ":" t.Text
t.UseTab()
s2 := t.Value ":" t.Text
t.Choose(2)
s3 := t.Value ":" t.Text
t.UseTab()
saved := g.Submit(false)
s4 := t.Value ":" t.Text ":" saved.MyTab
g.Destroy()
MsgBox s0 "|" s1 "|" s2 "|" s3 "|" s4
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["1:Tab1|1:Tab1|1:Tab1|2:Tab2|2:Tab2:Tab2"]
    );
}

#[test]
fn r5_3_listbox_multi_returns_array_or_empty_string() {
    let (report, _) = run_with(
        dialect::v2(),
        r#"
g := Gui()
lb := g.Add("ListBox", "vLB1 Multi", ["A", "B", "C"])
lb.Choose(1)
lb.Choose(3)
lbAlt := g.Add("ListBox", "vLB2 Multi AltSubmit", ["A", "B", "C"])
lbAlt.Choose(2)
lbAlt.Choose(3)
lbEmpty := g.Add("ListBox", "vLB3 Multi", ["A", "B"])

s1 := Type(lb.Text) ":" lb.Text.Length ":" lb.Text[1] "," lb.Text[2]
s2 := Type(lb.Value) ":" lb.Value.Length ":" lb.Value[1] "," lb.Value[2]
s3 := Type(lbEmpty.Text) ":" lbEmpty.Text ":" Type(lbEmpty.Value) ":" lbEmpty.Value
saved := g.Submit(false)
s4 := Type(saved.LB1) ":" saved.LB1.Length ":" saved.LB1[1] "," saved.LB1[2]
s5 := Type(saved.LB2) ":" saved.LB2.Length ":" saved.LB2[1] "," saved.LB2[2]
s6 := Type(saved.LB3) ":" saved.LB3
g.Destroy()
MsgBox s1 "|" s2 "|" s3 "|" s4 "|" s5 "|" s6
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Array:2:A,C|Array:2:1,3|String::String:|Array:2:A,C|Array:2:2,3|String:"]
    );
}

#[test]
fn r5_4_hotkey_invalid_key_name_throws_value_error() {
    let (report, _) = run_with(
        dialect::v2(),
        r#"
try {
    Hotkey("NotARealKeyXYZ", (*) => 0)
    MsgBox "NOERR"
} catch Any as e {
    MsgBox Type(e) ":" e.Message
}
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ValueError:Invalid key name."]);
}
