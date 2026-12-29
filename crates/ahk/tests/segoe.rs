//! End-to-end tests for SKAN's `SegoeStr()` v0.16 / v0.16a scripts and forum
//! examples (`autohotkey.com/r?t=139120`), exercising nested closure capture of
//! declared locals, `Gui.SetFont`, `Gui.AddText`, `Gui.Show("AutoSize")`,
//! `DriveGetList("FIXED")`, and `Format`.

use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, DriveSpace, Files, Hotkeys, Keyboard, Machine, Native,
    Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange,
    WindowsRead,
};
use ahk::parse;
use ahk::runtime::{Report, Runtime};

#[derive(Debug, Default)]
struct SegoeDesktop {
    title: String,
    fonts: Vec<(String, String)>,
    control_fonts: Vec<(u64, String, String)>,
    controls: Vec<(String, String)>,
    shown: bool,
    dll_calls: Vec<String>,
}

impl Desktop for SegoeDesktop {}
impl Pictures for SegoeDesktop {}
impl Network for SegoeDesktop {}
impl Sound for SegoeDesktop {}
impl Dialogs for SegoeDesktop {}
impl Files for SegoeDesktop {}
impl Clipboard for SegoeDesktop {}
impl Timers for SegoeDesktop {}
impl Hotkeys for SegoeDesktop {}
impl Com for SegoeDesktop {}
impl Keyboard for SegoeDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for SegoeDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Screen for SegoeDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".to_string())
    }
}
impl Processes for SegoeDesktop {
    fn run(&mut self, _command: &str, _working_dir: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Windows for SegoeDesktop {}

impl WindowsRead for SegoeDesktop {
    fn carries_the_gui(&mut self) -> bool {
        true
    }
    fn gui_is_open(&mut self) -> bool {
        !self.title.is_empty()
    }
}

impl WindowsChange for SegoeDesktop {
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        self.title = title.to_string();
        Ok(1)
    }
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_font(&mut self, _handle: u64, options: &str, name: &str) -> Result<(), String> {
        self.fonts.push((options.to_string(), name.to_string()));
        Ok(())
    }
    fn gui_control_font(
        &mut self,
        _handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.control_fonts
            .push((number, options.to_string(), name.to_string()));
        Ok(())
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.controls.push((kind.to_string(), text.to_string()));
        let id = self.controls.len() as u64;
        Ok((id, format!("{kind}{id}")))
    }
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        self.shown = true;
        Ok(())
    }
    fn gui_place(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        _width: Option<i64>,
        _height: Option<i64>,
    ) -> Result<(), String> {
        Ok(())
    }
    fn gui_option(&mut self, _name: &str, _on: bool) -> Result<(), String> {
        Ok(())
    }
}

impl Machine for SegoeDesktop {
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        Ok(vec!["C:".to_string(), "D:".to_string(), "E:".to_string()])
    }
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        Ok(match path {
            "C:" | "D:" => Some("Fixed".to_string()),
            "E:" => Some("CDROM".to_string()),
            _ => None,
        })
    }
    fn drive_space(&mut self, path: &str) -> Result<Option<DriveSpace>, String> {
        let Some(kind) = self.drive_type(path)? else {
            return Ok(None);
        };
        Ok(Some(DriveSpace {
            free: 1000,
            capacity: 2000,
            filesystem: "NTFS".to_string(),
            kind,
        }))
    }
    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        Ok(match path {
            "C:" => Some("System".to_string()),
            "D:" => Some("Data".to_string()),
            _ => None,
        })
    }
    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        Ok(match path {
            "C:" => Some("305419896".to_string()),  // 0x12345678
            "D:" => Some("2882400001".to_string()), // 0xABCDEF01
            _ => None,
        })
    }
}

impl Native for SegoeDesktop {
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.dll_calls.push(call.function.clone());
        let value = if call.function.eq_ignore_ascii_case("CreateFont") {
            0x1000
        } else {
            1
        };
        Ok(ahk::dll::NativeResult {
            kind: call.returns,
            value: ahk::dll::NativeValue::Integer(value),
        })
    }
}

fn run(source: &str) -> (Report, SegoeDesktop) {
    let mut desktop = SegoeDesktop::default();
    let statements = parse(source).expect("script parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_source(source)
        .run(&statements);
    (report, desktop)
}

const EXPECTED_DEMO_TEXT: &str = concat!(
    "Segoe UI Symbol\n",
    "0) Normal\n",
    "1) 𝙰𝚉𝚊𝚣𝟶𝟿 (Monospace)\n",
    "2) 𝖠𝖹𝖺𝗓𝟢𝟫 (Sans-Serif)\n",
    "3) 𝗔𝗭𝗮𝘇𝟬𝟵 (Sans-Serif Bold)\n",
    "4) 𝐀𝐙𝐚𝐳𝟎𝟗 (Bold)\n",
    "5) 𝐴𝑍 (Italic)\n",
    "6) 𝑨𝒁𝒂𝒛 (Bold Italic)\n",
    "7) 𝓐𝓩𝓪𝔃 (Bold Script)\n",
    "8) 𝘈𝘡𝘢𝘻 (Sans-Serif Italic)\n",
    "9) 𝘼𝙕𝙖𝙯 (Sans-Serif Bold Italic)\n",
    "a) 🄰🅉 (Squared Latin)\n",
    "A) 🅰🆉 (Negative Squared Latin)\n",
    "B) 🄐🄩⒜⒵ (Parenthesized Latin)\n",
    "c) ⒶⓏ (Circled Latin)\n",
    "C) 🅐🅩 (Negative Circled Latin)\n",
    "D) 𝕒𝕫𝟘𝟡 (Double-Struck)\n",
    "E) 😁😚😛😴 (AZaz Emoticons)\n",
    "F) 🇦🇿 (Regional Indicator Symbol)\n",
    "_) ₀₉ (Subscript)\n",
);

#[test]
fn segoe_str_v016_gui_demo_runs_cleanly_with_font_and_unicode_text() {
    let source = include_str!("segoe/segoe_str.ahk");
    let (report, desktop) = run(source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(desktop.title, "𝑺𝒆𝒈𝒐𝒆𝑺𝒕𝒓() 𝒅𝒆𝒎𝒐");
    assert_eq!(
        desktop.fonts,
        vec![("s16".to_string(), "Segoe UI Symbol".to_string())]
    );
    assert_eq!(desktop.controls.len(), 1);
    assert_eq!(desktop.controls[0].0, "Text");
    assert_eq!(desktop.controls[0].1, EXPECTED_DEMO_TEXT);
    assert!(desktop.shown, "MyGui.Show(\"AutoSize\") should show the GUI");
}

#[test]
fn segoe_str_v016a_gui_demo_runs_cleanly_with_trailing_delimiter() {
    let source = include_str!("segoe/segoe_str_v016a.ahk");
    let (report, desktop) = run(source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(desktop.title, "𝑺𝒆𝒈𝒐𝒆𝑺𝒕𝒓() 𝒅𝒆𝒎𝒐");
    assert_eq!(
        desktop.fonts,
        vec![("s16".to_string(), "Segoe UI Symbol".to_string())]
    );
    assert_eq!(desktop.controls.len(), 1);
    assert_eq!(desktop.controls[0].1, EXPECTED_DEMO_TEXT);
    assert!(desktop.shown);
}

#[test]
fn segoe_drives_example_lists_fixed_windows_drives_and_converts_to_monospace() {
    let lib = include_str!("segoe/SegoeStr.ahk");
    // Strip the `#Include` line because we inline the library directly in this crate test.
    let body: String = include_str!("segoe/segoe_drives.ahk")
        .lines()
        .filter(|line| !line.trim_start().starts_with("#Include"))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!("{lib}\n{body}\n");
    let (report, _desktop) = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output.len(), 1);
    let out = &report.output[0];
    assert!(out.contains("C: System      12345678\n"), "{out}");
    assert!(out.contains("D: Data        ABCDEF01\n"), "{out}");
    assert!(!out.contains("E:"), "CDROM drive should be filtered out: {out}");
    // Monospace Unicode output uses U+2007 figure space and Mathematical Monospace glyphs.
    assert!(out.contains("𝙲:\u{2007}𝚂𝚢𝚜𝚝𝚎𝚖"), "{out}");
    assert!(out.contains("𝟷𝟸𝟹𝟺𝟻𝟼𝟽𝟾"), "{out}");
    assert!(out.contains("𝙳:\u{2007}𝙳𝚊𝚝𝚊"), "{out}");
    assert!(out.contains("𝙰𝙱𝙲𝙳𝙴𝙵𝟶𝟷"), "{out}");
}

#[test]
fn segoe_msgbox_font_script_runs_with_dllcall_and_timers() {
    let lib = include_str!("segoe/SegoeStr.ahk");
    let body: String = include_str!("segoe/segoe_msgbox_font.ahk")
        .lines()
        .filter(|line| !line.trim_start().starts_with("#Include"))
        .collect::<Vec<_>>()
        .join("\n");
    let source = format!("{lib}\n{body}\n");
    let (report, desktop) = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output.len(), 2);
    assert_eq!(report.output[0], "🅰𝘂𝘁𝗼🅷𝗼𝘁🅺𝗲𝘆");
    assert!(report.output[1].starts_with("🅰𝘂𝘁𝗼🅷𝗼𝘁🅺𝗲𝘆\n"));
    assert!(desktop.dll_calls.iter().any(|c| c == "CreateFont"));
    assert!(desktop.dll_calls.iter().any(|c| c == "DeleteObject"));
}

#[test]
fn gui_control_set_font_forwards_to_desktop_backend() {
    let source = r#"
g := Gui()
g.SetFont("s9 Bold cD29922", "Segoe UI")
dot := g.Add("Text", "x10 y10 w14 h18 Background161B22", "o")
dot.SetFont("c3FB950")
"#;
    let (report, desktop) = run(source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        desktop.control_fonts,
        vec![(1, "c3FB950".to_string(), String::new())]
    );
}
