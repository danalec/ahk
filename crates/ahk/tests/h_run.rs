//! Phase E0 (`docs/design/ahk2exe-design.md`): `ResDllCreate`, `BinRun`, and `DynaRun`
//! under both `h1` and `h2` gates, verifying:
//! - surface membership (`h1` and `h2` only; never leaked to `v1`, `v2`,
//!   `v2.1`, `ks`, or `ks20`),
//! - `ResDllCreate(Path)` writing a valid 1024-byte PE32+ resource-only DLL,
//!   returning `1` on success and `0` on empty path or I/O failure,
//! - `BinRun(pData [, Params, ScriptParams, Hide, ExeToUse])` accepting a
//!   file path string under **both** `h1` and `h2`, a `Buffer` object, and a
//!   script memory address, forwarding parsed arguments/flags to `run_binary`,
//! - `DynaRun(Script [, Name, Params, Exe])` launching via `launch_with_stdin`
//!   with `--dialect=h1` / `--dialect=h2` for the default runner and custom
//!   `Exe` + quoted `Params` when supplied.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::h::pe_write;
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

static TURN: Mutex<()> = Mutex::new(());

const NAMES: [&str; 3] = ["ResDllCreate", "BinRun", "DynaRun"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct BinaryCall {
    image: Vec<u8>,
    arguments: Vec<String>,
    hide: bool,
    host_exe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StdinLaunch {
    program: String,
    arguments: Vec<String>,
    stdin: String,
    working_dir: String,
}

#[derive(Default)]
struct RecordingDesktop {
    written: Vec<(String, Vec<u8>)>,
    readable: BTreeMap<String, Vec<u8>>,
    fail_open: bool,
    binary_calls: Vec<BinaryCall>,
    stdin_launches: Vec<StdinLaunch>,
    next_pid: u32,
    refuse_launch: bool,
}

impl RecordingDesktop {
    fn new() -> Self {
        Self {
            next_pid: 4100,
            ..Self::default()
        }
    }
}

impl Desktop for RecordingDesktop {}
impl Pictures for RecordingDesktop {}
impl Sound for RecordingDesktop {}
impl Network for RecordingDesktop {}
impl Clipboard for RecordingDesktop {}
impl Hotkeys for RecordingDesktop {}
impl Com for RecordingDesktop {}
impl Native for RecordingDesktop {}
impl Timers for RecordingDesktop {}
impl Windows for RecordingDesktop {}
impl WindowsRead for RecordingDesktop {}
impl WindowsChange for RecordingDesktop {}

impl Machine for RecordingDesktop {
    fn executable(&mut self) -> Result<String, String> {
        Ok("/usr/local/bin/ahk".to_string())
    }
}

impl Keyboard for RecordingDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for RecordingDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Screen for RecordingDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _w: i64,
        _h: i64,
        _name: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Dialogs for RecordingDesktop {
    fn msg_box_with_the_timeout(
        &mut self,
        _text: &str,
        _title: &str,
        _options: i64,
        _timeout: Option<f64>,
    ) -> Result<String, String> {
        Ok("OK".to_string())
    }
}

impl Files for RecordingDesktop {
    fn open_file(&mut self, path: &str, _mode: &str) -> Result<i64, String> {
        if self.fail_open {
            return Err(format!("cannot open {path}"));
        }
        self.written.push((path.to_string(), Vec::new()));
        Ok(self.written.len() as i64)
    }

    fn write_file_at(&mut self, handle: i64, _pos: i64, bytes: &[u8]) -> Result<usize, String> {
        let index = (handle as usize)
            .checked_sub(1)
            .ok_or_else(|| "invalid file handle".to_string())?;
        let (_, buf) = self
            .written
            .get_mut(index)
            .ok_or_else(|| format!("unknown handle {handle}"))?;
        buf.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Ok(())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.readable
            .get(path)
            .cloned()
            .ok_or_else(|| format!("file not found: {path}"))
    }
}

impl Processes for RecordingDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }

    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        if self.refuse_launch {
            return Err("this desktop cannot launch a program".to_string());
        }
        self.stdin_launches.push(StdinLaunch {
            program: program.to_string(),
            arguments: arguments.to_vec(),
            stdin: standard_input.to_string(),
            working_dir: working_dir.to_string(),
        });
        let pid = self.next_pid;
        self.next_pid += 1;
        Ok(pid)
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        if self.refuse_launch {
            return Err("this desktop cannot run an in-memory binary image".to_string());
        }
        self.binary_calls.push(BinaryCall {
            image: image.to_vec(),
            arguments: arguments.to_vec(),
            hide,
            host_exe: host_exe.map(str::to_string),
        });
        let pid = self.next_pid;
        self.next_pid += 1;
        Ok(pid)
    }
}

fn run_on(
    desktop: &mut RecordingDesktop,
    script: &str,
    gate: &'static dyn dialect::Dialect,
) -> Report {
    let _turn = TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let statements = ahk::parse_with(script, gate).expect("the script parses");
    Runtime::new(desktop, Duration::from_secs(30))
        .with_dialect(gate)
        .run(&statements)
}

#[test]
fn three_names_are_values_only_under_h1_and_h2() {
    for gate in [dialect::h1(), dialect::h2()] {
        let entries = ahk::surface::entries_of(gate);
        for name in NAMES {
            let entry = entries
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("{name} missing from {}", gate.name()));
            assert!(
                matches!(entry.state, ahk::surface::State::Value),
                "{name} under {} should be Value, got {:?}",
                gate.name(),
                entry.state
            );
        }
    }
    for gate in [
        dialect::v1(),
        dialect::v2(),
        dialect::v2_1(),
        dialect::ks(),
        dialect::ks_20(),
    ] {
        let entries = ahk::surface::entries_of(gate);
        for name in NAMES {
            assert!(
                entries
                    .iter()
                    .all(|entry| !entry.name.eq_ignore_ascii_case(name)),
                "{name} leaked into plain dialect {}",
                gate.name()
            );
        }
    }
}

#[test]
fn resdllcreate_writes_valid_pe32_plus_dll_in_h1_and_h2() {
    for (gate, script) in [
        (
            dialect::h1(),
            "ok := ResDllCreate(\"out.dll\")\nFileAppend, %ok%, *\n",
        ),
        (
            dialect::h2(),
            "ok := ResDllCreate(\"out.dll\")\nFileAppend(ok, \"*\")\n",
        ),
    ] {
        let mut desktop = RecordingDesktop::new();
        let report = run_on(&mut desktop, script, gate);
        assert!(report.ok, "{}: {:?}", gate.name(), report.error);
        assert_eq!(report.output.concat(), "1");
        assert_eq!(desktop.written.len(), 1);
        let (path, bytes) = &desktop.written[0];
        assert_eq!(path, "out.dll");
        assert_eq!(bytes.len(), pe_write::MINIMAL_RESOURCE_DLL_SIZE);
        assert!(pe_write::is_valid_pe_header(bytes));
    }
}

#[test]
fn resdllcreate_returns_zero_on_empty_path_or_write_failure() {
    let mut desktop = RecordingDesktop::new();
    let report = run_on(
        &mut desktop,
        "ok := ResDllCreate(\"\")\nFileAppend(ok, \"*\")\n",
        dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "0");
    assert!(desktop.written.is_empty());

    let mut failing = RecordingDesktop::new();
    failing.fail_open = true;
    let report = run_on(
        &mut failing,
        "ok := ResDllCreate(\"blocked.dll\")\nFileAppend, %ok%, *\n",
        dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "0");
}

#[test]
fn binrun_accepts_file_path_in_both_h1_and_h2() {
    let payload = b"#!/bin/sh\nexit 0\n".to_vec();
    for (gate, script) in [
        (
            dialect::h1(),
            "pid := BinRun(\"tool.bin\", \"--flag \"\"two words\"\"\", \"extra\", 1, \"/bin/sh\")\nFileAppend, %pid%, *\n",
        ),
        (
            dialect::h2(),
            "pid := BinRun(\"tool.bin\", '--flag \"two words\"', \"extra\", 1, \"/bin/sh\")\nFileAppend(pid, \"*\")\n",
        ),
    ] {
        let mut desktop = RecordingDesktop::new();
        desktop.readable.insert("tool.bin".to_string(), payload.clone());
        let report = run_on(&mut desktop, script, gate);
        assert!(report.ok, "{}: {:?}", gate.name(), report.error);
        assert_eq!(report.output.concat(), "4100");
        assert_eq!(
            desktop.binary_calls,
            vec![BinaryCall {
                image: payload.clone(),
                arguments: vec![
                    "--flag".to_string(),
                    "two words".to_string(),
                    "extra".to_string(),
                ],
                hide: true,
                host_exe: Some("/bin/sh".to_string()),
            }]
        );
    }
}

#[test]
fn binrun_accepts_buffer_in_h2_and_reports_file_error_for_missing_path() {
    let mut desktop = RecordingDesktop::new();
    let script = r#"
buf := Buffer(4)
NumPut("UChar", 0x7f, buf, 0)
NumPut("UChar", 0x45, buf, 1)
NumPut("UChar", 0x4c, buf, 2)
NumPut("UChar", 0x46, buf, 3)
pid := BinRun(buf, "--demo", "", 0)
FileAppend(pid, "*")
"#;
    let report = run_on(&mut desktop, script, dialect::h2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "4100");
    assert_eq!(desktop.binary_calls.len(), 1);
    assert_eq!(desktop.binary_calls[0].image, b"\x7fELF");
    assert!(!desktop.binary_calls[0].hide);

    // Missing file path under h1 reports file error (not a bogus type error).
    let mut missing = RecordingDesktop::new();
    let report = run_on(&mut missing, "pid := BinRun(\"missing.bin\")\n", dialect::h1());
    assert!(!report.ok);
    let err = report.error.unwrap_or_default();
    assert!(
        err.contains("file not found: missing.bin"),
        "expected file error under h1, got: {err}"
    );
}

#[test]
fn dynarun_passes_dialect_and_params_in_h1_and_h2() {
    let mut h1_desktop = RecordingDesktop::new();
    let report = run_on(
        &mut h1_desktop,
        "pid := DynaRun(\"x := 1\", \"pipe\", \"a \"\"b c\"\"\")\nFileAppend, %pid%, *\n",
        dialect::h1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "4100");
    assert_eq!(
        h1_desktop.stdin_launches,
        vec![StdinLaunch {
            program: "/usr/local/bin/ahk".to_string(),
            arguments: vec![
                "--dialect=h1".to_string(),
                "a".to_string(),
                "b c".to_string(),
            ],
            stdin: "x := 1".to_string(),
            working_dir: String::new(),
        }]
    );

    let mut h2_desktop = RecordingDesktop::new();
    let report = run_on(
        &mut h2_desktop,
        "pid := DynaRun(\"x := 2\", \"\", \"--arg\", \"/opt/custom-ahk\")\nFileAppend(pid, \"*\")\n",
        dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "4100");
    assert_eq!(
        h2_desktop.stdin_launches,
        vec![StdinLaunch {
            program: "/opt/custom-ahk".to_string(),
            arguments: vec!["--arg".to_string()],
            stdin: "x := 2".to_string(),
            working_dir: String::new(),
        }]
    );
}

#[test]
fn dynarun_returns_zero_on_empty_script_and_surfaces_launch_refusal() {
    let mut desktop = RecordingDesktop::new();
    let report = run_on(
        &mut desktop,
        "pid := DynaRun(\"\")\nFileAppend(pid, \"*\")\n",
        dialect::h2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "0");
    assert!(desktop.stdin_launches.is_empty());

    let mut refusing = RecordingDesktop::new();
    refusing.refuse_launch = true;
    let report = run_on(
        &mut refusing,
        "pid := DynaRun(\"MsgBox(1)\")\n",
        dialect::h2(),
    );
    assert!(!report.ok);
    let err = report.error.unwrap_or_default();
    assert!(
        err.contains("cannot launch a program"),
        "expected desktop refusal, got: {err}"
    );
}

#[test]
fn address_of_variable_holding_buffer_resolves_to_buffer_memory() {
    let mut desktop = RecordingDesktop::new();
    let script = r#"
buf := Buffer(4)
NumPut("UChar", 0x7f, buf, 0)
NumPut("UChar", 0x45, buf, 1)
NumPut("UChar", 0x4c, buf, 2)
NumPut("UChar", 0x46, buf, 3)
pid := BinRun(&buf)
FileAppend(pid, "*")
"#;
    let report = run_on(&mut desktop, script, dialect::h2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "4100");
    assert_eq!(desktop.binary_calls.len(), 1);
    assert_eq!(desktop.binary_calls[0].image, b"\x7fELF");
}

#[test]
fn dynacall_map_definition_reports_key_not_found_under_h2() {
    let mut desktop = RecordingDesktop::new();
    let script = r#"
try {
    DynaCall("kernel32\Sleep", Map())
} catch as e {
    FileAppend(e.Message "|" e.What "|" e.Extra, "*")
}
"#;
    let report = run_on(&mut desktop, script, dialect::h2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "Key not found.|Map.Prototype.__Item.Get|1"
    );
}
