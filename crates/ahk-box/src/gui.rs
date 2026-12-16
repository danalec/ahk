//! The window of a script, drawn by the helper, over a pipe.
//!
//! The language crate does no I/O and holds no toolkit, so a window of the
//! runtime is drawn by a program of its own -- `helper/ahk-gui.py` -- and this
//! is the pipe to it. One line of JSON in, one line of JSON out:
//!
//! ```text
//! in   {"op": "window", "title": "ahk-gui-probe"}
//! out  {"ok": true}
//! in   {"op": "add", "kind": "Edit", "text": "the field"}
//! out  {"ok": true, "id": 1, "classnn": "Edit1"}
//! in   {"op": "title"}
//! out  {"ok": true, "title": "ahk-gui-probe"}
//! in   {"op": "title", "set": "renamed"}
//! out  {"ok": true, "title": "renamed"}
//! in   {"op": "destroy"}
//! out  {"ok": true}
//! ```
//!
//! # Why a helper and not a binding
//!
//! The tree already reaches the desktop by running the tools of the box --
//! `grim`, `zenity`, `busctl`, `df` -- and a toolkit is the same kind of thing. A
//! binding would put GTK inside the runner and a `Gtk.main` loop inside a runtime
//! that deliberately has neither, and would commit the tree to GTK for good. The
//! helper keeps the language crate free of both, and it is one file.
//!
//! # The path of the helper is the caller's
//!
//! `open` takes it, so that this module does not guess where a file of the tree
//! is at run time. The convention of the tree is `helper/` beside the sources
//! (the raven's helper is there too), and the caller that knows its own layout
//! is the one that should say.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Debug, Clone)]
struct HeadlessControl {
    id: u64,
    kind: String,
    classnn: String,
    value: String,
    second_value: String,
    checked: i64,
    enabled: bool,
    visible: bool,
    items: Vec<String>,
    selected: i64,
}

#[derive(Debug)]
struct HeadlessGui {
    title: String,
    next_id: u64,
    tip_no: i64,
    controls: Vec<HeadlessControl>,
    opacity: Option<i64>,
    focused_classnn: String,
}

impl HeadlessGui {
    fn new() -> Self {
        Self {
            title: String::new(),
            next_id: 1,
            tip_no: 0,
            controls: Vec::new(),
            opacity: None,
            focused_classnn: String::new(),
        }
    }

    fn json_quote(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        ahk::json::write_text(&mut out, s);
        out
    }

    fn class_prefix(kind: &str) -> &str {
        match kind.to_ascii_lowercase().as_str() {
            "edit" | "hotkey" => "Edit",
            "text" | "link" | "pic" | "picture" => "Static",
            "button" | "checkbox" | "radio" | "groupbox" => "Button",
            "combobox" | "dropdownlist" | "ddl" => "ComboBox",
            "listbox" => "ListBox",
            "listview" => "SysListView32",
            "treeview" => "SysTreeView32",
            "tab" | "tab2" | "tab3" => "SysTabControl32",
            "updown" => "msctls_updown32",
            "progress" => "msctls_progress32",
            "slider" => "msctls_trackbar32",
            "datetime" => "SysDateTimePick32",
            "monthcal" => "SysMonthCal32",
            "statusbar" => "msctls_statusbar32",
            _ => kind,
        }
    }

    fn control_mut(&mut self, id: u64) -> Option<&mut HeadlessControl> {
        self.controls.iter_mut().find(|c| c.id == id)
    }

    fn control(&self, id: u64) -> Option<&HeadlessControl> {
        self.controls.iter().find(|c| c.id == id)
    }

    fn handle(&mut self, command: &str) -> String {
        let Ok(parsed) = ahk::json::read(command) else {
            return "{\"ok\": false, \"error\": \"invalid command JSON\"}".to_string();
        };
        let op = parsed.field_text("op").unwrap_or("");
        let id_arg = parsed.get("id").and_then(ahk::json::Read::as_i64).unwrap_or(0) as u64;
        match op {
            "window" => {
                self.title = parsed.field_text("title").unwrap_or("").to_string();
                self.controls.clear();
                self.next_id = 1;
                self.focused_classnn.clear();
                "{\"ok\": true}".to_string()
            }
            "add" => {
                let kind = parsed.field_text("kind").unwrap_or("Static");
                let text = parsed.field_text("text").unwrap_or("").to_string();
                let prefix = Self::class_prefix(kind);
                let count = self
                    .controls
                    .iter()
                    .filter(|c| Self::class_prefix(&c.kind).eq_ignore_ascii_case(prefix))
                    .count()
                    + 1;
                let classnn = format!("{prefix}{count}");
                let id = self.next_id;
                self.next_id += 1;
                if self.focused_classnn.is_empty() {
                    self.focused_classnn = classnn.clone();
                }
                let mut items = Vec::new();
                if matches!(
                    kind.to_ascii_lowercase().as_str(),
                    "combobox" | "dropdownlist" | "ddl" | "listbox" | "tab" | "tab2" | "tab3"
                ) && !text.is_empty()
                {
                    items = text.split('|').map(str::to_string).collect();
                }
                self.controls.push(HeadlessControl {
                    id,
                    kind: kind.to_string(),
                    classnn: classnn.clone(),
                    value: text,
                    second_value: String::new(),
                    checked: 0,
                    enabled: true,
                    visible: true,
                    items,
                    selected: 0,
                });
                format!(
                    "{{\"ok\": true, \"id\": {}, \"classnn\": {}}}",
                    id,
                    Self::json_quote(&classnn)
                )
            }
            "title" => {
                if let Some(new_title) = parsed.field_text("set") {
                    self.title = new_title.to_string();
                }
                format!(
                    "{{\"ok\": true, \"title\": {}}}",
                    Self::json_quote(&self.title)
                )
            }
            "value" => {
                let setting = parsed.field_text("text").map(str::to_string);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if let Some(v) = setting {
                        ctrl.value = v;
                    }
                    format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&ctrl.value)
                    )
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "second-value" => {
                let setting = parsed.field_text("text").map(str::to_string);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if let Some(v) = setting {
                        ctrl.second_value = v;
                    }
                    format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&ctrl.second_value)
                    )
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "tooltip" => {
                self.tip_no += 1;
                format!("{{\"ok\": true, \"value\": {}}}", self.tip_no)
            }
            "scale" => "{\"ok\": true, \"value\": 1}".to_string(),
            "controls" => {
                let joined = self
                    .controls
                    .iter()
                    .map(|c| c.classnn.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
            }
            "all-text" => {
                let joined = self
                    .controls
                    .iter()
                    .map(|c| c.value.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
            }
            "opacity" => {
                if let Some(on) = parsed.get("on").and_then(ahk::json::Read::as_i64) {
                    self.opacity = Some(on);
                }
                match self.opacity {
                    Some(v) => format!("{{\"ok\": true, \"value\": {v}}}"),
                    None => "{\"ok\": true, \"value\": null}".to_string(),
                }
            }
            "flag" | "checked" => {
                let on = parsed.get("on").and_then(ahk::json::Read::as_bool);
                let val_set = parsed.get("value").and_then(ahk::json::Read::as_i64);
                let name = parsed.field_text("name").unwrap_or("");
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if name.eq_ignore_ascii_case("enabled") || name.eq_ignore_ascii_case("disabled") {
                        if let Some(b) = on {
                            ctrl.enabled = if name.eq_ignore_ascii_case("disabled") {
                                !b
                            } else {
                                b
                            };
                        }
                        let v = if name.eq_ignore_ascii_case("disabled") {
                            i64::from(!ctrl.enabled)
                        } else {
                            i64::from(ctrl.enabled)
                        };
                        return format!("{{\"ok\": true, \"value\": {v}}}");
                    }
                    if name.eq_ignore_ascii_case("visible") {
                        if let Some(b) = on {
                            ctrl.visible = b;
                        }
                        return format!("{{\"ok\": true, \"value\": {}}}", i64::from(ctrl.visible));
                    }
                    if let Some(b) = on {
                        ctrl.checked = i64::from(b);
                    } else if let Some(v) = val_set {
                        ctrl.checked = v;
                    }
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.checked)
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-add" => {
                let text = parsed.field_text("text").unwrap_or("").to_string();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.items.push(text);
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-items" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let joined = ctrl.items.join("\n");
                    format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
                } else {
                    "{\"ok\": true, \"value\": \"\"}".to_string()
                }
            }
            "control-items" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let list = ctrl
                        .items
                        .iter()
                        .map(|s| Self::json_quote(s))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{{\"ok\": true, \"items\": [{list}]}}")
                } else {
                    "{\"ok\": true, \"items\": []}".to_string()
                }
            }
            "combo-choice" | "control-choice" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let text = if ctrl.selected > 0 {
                        ctrl.items
                            .get((ctrl.selected - 1) as usize)
                            .map(String::as_str)
                            .unwrap_or("")
                    } else {
                        ""
                    };
                    format!(
                        "{{\"ok\": true, \"index\": {}, \"text\": {}}}",
                        ctrl.selected,
                        Self::json_quote(text)
                    )
                } else {
                    "{\"ok\": true, \"index\": 0, \"text\": \"\"}".to_string()
                }
            }
            "combo-select" => {
                let wanted = parsed.field_text("wanted").unwrap_or("");
                let by_text = parsed
                    .get("by_text")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let idx = if by_text {
                        ctrl.items
                            .iter()
                            .position(|s| s.eq_ignore_ascii_case(wanted))
                            .map(|p| (p + 1) as i64)
                            .unwrap_or(0)
                    } else {
                        wanted.parse::<i64>().unwrap_or(0)
                    };
                    ctrl.selected = idx;
                    if idx > 0
                        && let Some(item) = ctrl.items.get((idx - 1) as usize)
                    {
                        ctrl.value = item.clone();
                    }
                    format!("{{\"ok\": true, \"value\": {idx}}}")
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "control-select" => {
                let index = parsed.get("index").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.selected = index;
                    if index > 0
                        && let Some(item) = ctrl.items.get((index - 1) as usize)
                    {
                        ctrl.value = item.clone();
                    }
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-delete" => {
                let wanted = parsed.field_text("wanted").unwrap_or("");
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if let Ok(n) = wanted.parse::<usize>()
                        && n >= 1
                        && n <= ctrl.items.len()
                    {
                        ctrl.items.remove(n - 1);
                    }
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-find" => {
                let text = parsed.field_text("text").unwrap_or("");
                if let Some(ctrl) = self.control(id_arg) {
                    let pos = ctrl
                        .items
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(text))
                        .map(|p| (p + 1) as i64)
                        .unwrap_or(0);
                    format!("{{\"ok\": true, \"value\": {pos}}}")
                } else {
                    "{\"ok\": true, \"value\": 0}".to_string()
                }
            }
            "resolve" => {
                let classnn = parsed.field_text("classnn").unwrap_or("");
                if let Some(ctrl) = self
                    .controls
                    .iter()
                    .find(|c| c.classnn.eq_ignore_ascii_case(classnn))
                {
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.id)
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "classnn" => {
                if let Some(ctrl) = self.control(id_arg) {
                    format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&ctrl.classnn)
                    )
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "focused" => format!(
                "{{\"ok\": true, \"value\": {}}}",
                Self::json_quote(&self.focused_classnn)
            ),
            "focus" => {
                if let Some(ctrl) = self.control(id_arg) {
                    self.focused_classnn = ctrl.classnn.clone();
                }
                "{\"ok\": true}".to_string()
            }
            "paste" => {
                let text = parsed.field_text("text").unwrap_or("").to_string();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.value = text;
                }
                "{\"ok\": true}".to_string()
            }
            "lines" => {
                let count = self
                    .control(id_arg)
                    .map(|c| c.value.lines().count().max(1) as i64)
                    .unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {count}}}")
            }
            "destroy" => {
                self.controls.clear();
                self.title.clear();
                self.focused_classnn.clear();
                "{\"ok\": true}".to_string()
            }
            _ => "{\"ok\": true}".to_string(),
        }
    }
}

#[derive(Debug)]
enum Transport {
    Process {
        program: Child,
        input: ChildStdin,
        lines: std::sync::mpsc::Receiver<String>,
    },
    Headless(HeadlessGui),
}

/// The pipe to the program that draws the window (or an in-memory headless state).
#[derive(Debug)]
pub struct TheWindow {
    transport: Transport,
}

/// Read the answers of the helper on a thread of their own.
///
/// The thread owns the reader, so the wait for an answer becomes a receive with a
/// timeout instead of a read that cannot be given up on.
fn the_lines_of(output: ChildStdout) -> std::sync::mpsc::Receiver<String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(output);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if sender.send(line.trim_end().to_string()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    receiver
}

/// Candidate Python 3 interpreter names tried in order when launching GUI helpers.
///
/// Linux and macOS normally provide `python3`, while FreeBSD packages often
/// install versioned binaries such as `python3.12` without a `python3` symlink.
const PYTHON_CANDIDATES: &[&str] = &[
    "python3",
    "python3.13",
    "python3.12",
    "python3.11",
    "python3.10",
    "python3.9",
];

/// Spawn a Python 3 helper script, falling back to versioned `python3.X`
/// binaries when `python3` is not in `PATH` (common on FreeBSD).
pub(crate) fn spawn_python_helper(helper: &Path) -> Result<Child, String> {
    let mut last_error = None;
    for candidate in PYTHON_CANDIDATES {
        match Command::new(candidate)
            .arg(helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => return Ok(child),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                last_error = Some(error);
            }
            Err(error) => {
                return Err(format!(
                    "the window helper could not be started with `{candidate}`: {error}"
                ));
            }
        }
    }
    let detail = last_error
        .map(|error| error.to_string())
        .unwrap_or_else(|| "not found".to_string());
    Err(format!(
        "the window helper could not be started: none of `python3` or versioned `python3.X` \
         interpreters were found in PATH: {detail}"
    ))
}

impl TheWindow {
    /// Start an in-memory headless window state without spawning a GUI helper process.
    pub fn open_headless() -> Self {
        Self {
            transport: Transport::Headless(HeadlessGui::new()),
        }
    }

    /// Start the helper (or in-memory headless state when `the_gui_is_headless()` is active).
    ///
    /// The helper is launched with `python3` (or a versioned `python3.X`
    /// fallback such as `python3.12` on FreeBSD).
    pub fn open(helper: &Path) -> Result<Self, String> {
        if ahk::dialogs::the_gui_is_headless() {
            return Ok(Self::open_headless());
        }
        let mut program = spawn_python_helper(helper)?;
        let input = program
            .stdin
            .take()
            .ok_or("the window helper took no input")?;
        let output = program
            .stdout
            .take()
            .ok_or("the window helper gave no output")?;
        Ok(Self {
            transport: Transport::Process {
                program,
                input,
                lines: the_lines_of(output),
            },
        })
    }

    /// Send one command and wait up to 5 seconds for the helper's JSON reply.
    pub fn send(&mut self, command: &str) -> Result<String, String> {
        match &mut self.transport {
            Transport::Headless(state) => Ok(state.handle(command)),
            Transport::Process { input, lines, .. } => {
                Self::write_pipe_command(input, command)?;
                let answer = lines
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|_| "the window helper stopped answering".to_string())?;
                if answer.is_empty() {
                    return Err("the window helper ended before it answered".to_string());
                }
                Ok(answer)
            }
        }
    }

    /// Send a modal command (such as macOS `MsgBox`) and wait until the user
    /// dismisses the dialog without enforcing the 5-second non-modal timeout.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn send_blocking(&mut self, command: &str) -> Result<String, String> {
        match &mut self.transport {
            Transport::Headless(state) => Ok(state.handle(command)),
            Transport::Process { input, lines, .. } => {
                Self::write_pipe_command(input, command)?;
                let answer = lines
                    .recv()
                    .map_err(|_| "the window helper ended before it answered".to_string())?;
                if answer.is_empty() {
                    return Err("the window helper ended before it answered".to_string());
                }
                Ok(answer)
            }
        }
    }

    fn write_pipe_command(input: &mut ChildStdin, command: &str) -> Result<(), String> {
        input
            .write_all(the_line(command).as_bytes())
            .map_err(|error| format!("the window helper took no command: {error}"))?;
        input
            .flush()
            .map_err(|error| format!("the window helper took no command: {error}"))
    }

    fn shutdown_transport(&mut self) {
        let transport = std::mem::replace(
            &mut self.transport,
            Transport::Headless(HeadlessGui::new()),
        );
        if let Transport::Process {
            mut program,
            input,
            lines,
        } = transport
        {
            drop(input);
            drop(lines);
            if matches!(program.try_wait(), Ok(None) | Err(_)) {
                let _ = program.kill();
            }
            let _ = program.wait();
        }
    }

    /// Take the window away, and let the helper go.
    pub fn close(mut self) -> Result<(), String> {
        // The input closing is what ends the helper's loop, and its window.
        let _ = self.send("{\"op\": \"quit\"}");
        self.shutdown_transport();
        Ok(())
    }
}

impl Drop for TheWindow {
    fn drop(&mut self) {
        if matches!(self.transport, Transport::Process { .. }) {
            let _ = self.send("{\"op\": \"quit\"}");
            self.shutdown_transport();
        }
    }
}

/// One command as the line of the pipe.
///
/// The command carries its own braces; this adds the line break that ends it,
/// and nothing else.
fn the_line(command: &str) -> String {
    format!("{command}\n")
}

#[cfg(test)]
mod tests {
    use super::{TheWindow, the_line};

    #[test]
    fn a_command_is_one_line_of_the_pipe() {
        assert_eq!(the_line("{\"op\": \"quit\"}"), "{\"op\": \"quit\"}\n");
    }

    #[test]
    fn the_line_is_the_command_and_one_break() {
        let line = the_line("{}");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
    }

    #[test]
    fn headless_window_round_trips_controls_and_closes_cleanly() {
        let mut window = TheWindow::open_headless();
        let res = window
            .send("{\"op\": \"window\", \"title\": \"Headless Probe\"}")
            .expect("window init");
        assert!(res.contains("\"ok\": true"));
        let added = window
            .send("{\"op\": \"add\", \"kind\": \"Edit\", \"text\": \"hello\"}")
            .expect("add edit");
        assert!(added.contains("\"classnn\": \"Edit1\""));
        let val = window
            .send("{\"op\": \"value\", \"id\": 1}")
            .expect("get value");
        assert!(val.contains("\"value\": \"hello\""));
        window.close().expect("close headless window");
    }

    /// The live half of the transport, and it is ignored by default.
    ///
    /// It needs three things this workstation does not have together: a
    /// graphical session for GTK, the helper of the tree, and the real
    /// `python3` with `gi`. The box has all three, and the run is:
    ///
    /// ```text
    /// AHK_GUI_HELPER=~/ahk/crates/ahk-box/helper/ahk-gui.py \
    ///     cargo test -p ahk-box -- --ignored
    /// ```
    #[test]
    #[ignore = "needs a graphical session and the helper; run it on the box"]
    fn the_helper_starts_and_answers() {
        let path =
            std::env::var("AHK_GUI_HELPER").expect("AHK_GUI_HELPER is the path of the helper");
        let mut window = TheWindow::open(std::path::Path::new(&path)).expect("the helper starts");
        let answer = window
            .send("{\"op\": \"window\", \"title\": \"ahk-transport-probe\"}")
            .expect("the helper answers");
        assert!(answer.contains("\"ok\": true"), "the helper said {answer}");
        window.close().expect("the helper goes");
    }
}
