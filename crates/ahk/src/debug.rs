// SPDX-License-Identifier: AGPL-3.0-only
//! Native clean-room DBGp client for interactive script debugging (`--debug=host:port` / `/Debug=host:port`).
//!
//! Speaks DBGp packet framing (`<decimal_length>\0<xml>\0` outbound, `<command>\0` inbound)
//! compatible with `ahk-mcp-injector`'s `DbgpServer` and standard AutoHotkey DBGp IDEs.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpStream;

/// Stack frame descriptor returned by [`DebugHost::dbg_stack`].
#[derive(Clone, Debug)]
pub struct DebugFrameInfo {
    pub level: i32,
    pub filename: String,
    pub line: u32,
    pub func_where: String,
}

/// Property descriptor returned by [`DebugHost::dbg_context`] and [`DebugHost::dbg_property_get`].
#[derive(Clone, Debug)]
pub struct DebugPropertyInfo {
    pub name: String,
    pub fullname: String,
    pub kind: &'static str,
    pub classname: String,
    pub value: String,
}

/// Action returned when leaving a debugger pause loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugAction {
    Continue,
    Stop,
}

/// Interface implemented by `Runtime` so `DbgpClient` can inspect and mutate
/// frames, locals, and globals while paused.
pub trait DebugHost {
    fn dbg_script_file(&self) -> String;
    fn dbg_stack(&self) -> Vec<DebugFrameInfo>;
    fn dbg_context(&self, context_id: i32, depth: usize) -> Vec<DebugPropertyInfo>;
    fn dbg_property_get(&self, name: &str, context_id: i32, depth: usize)
    -> Option<DebugPropertyInfo>;
    fn dbg_property_set(&mut self, name: &str, context_id: i32, depth: usize, kind: &str, value: &str) -> bool;
    fn dbg_gui_snapshot(&mut self) -> Vec<crate::desktop::DebugGuiWindowInfo> {
        Vec::new()
    }
    fn dbg_gui_set_visible(&mut self, _hwnd: Option<u64>, _show: bool) -> Vec<u64> {
        Vec::new()
    }
    fn dbg_gui_configure(&mut self, render_gui: Option<bool>, suppress_dialogs: Option<bool>) -> (bool, bool) {
        if let Some(rg) = render_gui {
            crate::dialogs::set_the_gui_is_headless(!rg);
        }
        if let Some(sd) = suppress_dialogs {
            crate::dialogs::set_the_dialogs_answer_themselves(sd);
        }
        (
            !crate::dialogs::the_gui_is_headless(),
            crate::dialogs::the_dialogs_answer_themselves(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepMode {
    PausedOnEntry,
    Run,
    StepInto,
    StepOver { target_depth: usize },
    StepOut { target_depth: usize },
}

#[derive(Clone, Debug)]
struct DebugBreakpoint {
    id: u32,
    kind: String, // "line" | "exception"
    file_norm: String,
    file_raw: String,
    line: u32,
    enabled: bool,
    temporary: bool,
}

/// Clean-room TCP DBGp client owned by `Runtime` when `--debug` / `/Debug` is active.
#[derive(Debug)]
pub struct DbgpClient {
    stream: TcpStream,
    file_uri: String,
    read_buf: Vec<u8>,
    pending_cmds: VecDeque<String>,
    step_mode: StepMode,
    pending_cont_tx: Option<(String, String)>,
    next_bp_id: u32,
    breakpoints: Vec<DebugBreakpoint>,
    detached: bool,
    stopped: bool,
    async_break_requested: bool,
}

impl DbgpClient {
    /// Connects to `addr` (`host:port`, default `127.0.0.1:9000`) and sends `<init>`.
    pub fn connect(addr: &str, script_path: &str) -> Result<Self, String> {
        let endpoint = normalize_endpoint(addr);
        let stream = TcpStream::connect(&endpoint)
            .map_err(|e| format!("DBGp connect to {endpoint} failed: {e}"))?;
        let _ = stream.set_nodelay(true);

        let file_uri = encode_file_uri(script_path);
        let mut client = Self {
            stream,
            file_uri: file_uri.clone(),
            read_buf: Vec::with_capacity(4096),
            pending_cmds: VecDeque::new(),
            step_mode: StepMode::PausedOnEntry,
            pending_cont_tx: None,
            next_bp_id: 1,
            breakpoints: Vec::new(),
            detached: false,
            stopped: false,
            async_break_requested: false,
        };

        let init_xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <init appid=\"AutoHotkey\" idekey=\"\" session=\"1\" thread=\"1\" \
             parent=\"\" language=\"AutoHotkey\" protocol_version=\"1.0\" fileuri=\"{}\"/>",
            xml_escape(&file_uri)
        );
        client.send_packet(&init_xml)?;
        Ok(client)
    }

    pub fn is_detached(&self) -> bool {
        self.detached
    }

    pub fn has_exception_breakpoint(&self) -> bool {
        !self.detached
            && self
                .breakpoints
                .iter()
                .any(|bp| bp.enabled && bp.kind == "exception")
    }

    /// Returns `Some(reason)` if execution must pause before running `line` at `depth`.
    pub fn should_pause(&mut self, file_path: &str, line: u32, depth: usize) -> Option<&'static str> {
        if self.detached {
            return None;
        }
        if self.stopped {
            return Some("stop");
        }
        self.poll_nonblocking_break();
        if self.stopped {
            return Some("stop");
        }
        if self.async_break_requested {
            self.async_break_requested = false;
            return Some("ok");
        }
        match self.step_mode {
            StepMode::PausedOnEntry => return Some("ok"),
            StepMode::StepInto => return Some("ok"),
            StepMode::StepOver { target_depth } if depth <= target_depth => return Some("ok"),
            StepMode::StepOut { target_depth } if depth < target_depth => return Some("ok"),
            _ => {}
        }
        let norm = normalize_file_for_match(file_path);
        let mut hit = false;
        let mut remove_ids = Vec::new();
        for bp in &self.breakpoints {
            if !bp.enabled || bp.kind != "line" || bp.line != line {
                continue;
            }
            if bp.file_norm.is_empty() || norm.is_empty() || bp.file_norm == norm {
                hit = true;
                if bp.temporary {
                    remove_ids.push(bp.id);
                }
                break;
            }
        }
        if !remove_ids.is_empty() {
            self.breakpoints.retain(|bp| !remove_ids.contains(&bp.id));
        }
        if hit {
            Some("ok")
        } else {
            None
        }
    }

    /// Enters blocking DBGp command loop until a continuation (`run`/`step_*`/`detach`) or `stop`.
    pub fn pause_and_serve(
        &mut self,
        host: &mut dyn DebugHost,
        depth: usize,
        reason: &str,
    ) -> DebugAction {
        if self.stopped {
            return DebugAction::Stop;
        }
        if self.detached {
            return DebugAction::Continue;
        }

        // Complete the outstanding continuation command that led to this pause.
        if let Some((cont_cmd, cont_tx)) = self.pending_cont_tx.take() {
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <response command=\"{}\" transaction_id=\"{}\" status=\"break\" reason=\"{}\"/>",
                xml_escape(&cont_cmd),
                xml_escape(&cont_tx),
                xml_escape(reason)
            );
            if self.send_packet(&xml).is_err() {
                self.detached = true;
                return DebugAction::Continue;
            }
        }

        loop {
            let cmd_line = match self.read_command_blocking() {
                Ok(c) => c,
                Err(_) => {
                    self.detached = true;
                    return DebugAction::Continue;
                }
            };
            if let Some(action) = self.handle_command(host, depth, &cmd_line) {
                return action;
            }
        }
    }

    /// Called once when the script finishes or aborts so the IDE observes `"stopped"`.
    pub fn notify_stopped(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        if let Some((cont_cmd, cont_tx)) = self.pending_cont_tx.take() {
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                 <response command=\"{}\" transaction_id=\"{}\" status=\"stopped\" reason=\"ok\"/>",
                xml_escape(&cont_cmd),
                xml_escape(&cont_tx)
            );
            let _ = self.send_packet(&xml);
        }
    }

    fn poll_nonblocking_break(&mut self) {
        const MAX_DBGP_FRAME_BYTES: usize = 4 * 1024 * 1024;
        if self.stream.set_nonblocking(true).is_ok() {
            let mut tmp = [0u8; 1024];
            match self.stream.read(&mut tmp) {
                Ok(0) => {
                    self.detached = true;
                }
                Ok(n) => {
                    if self.read_buf.len() + n > MAX_DBGP_FRAME_BYTES {
                        self.read_buf.clear();
                        self.detached = true;
                    } else {
                        self.read_buf.extend_from_slice(&tmp[..n]);
                    }
                }
                Err(_) => {}
            }
            let _ = self.stream.set_nonblocking(false);
        }
        // Check if a queued `break` command is sitting in `read_buf`.
        while let Some(pos) = self.read_buf.iter().position(|&b| b == 0) {
            let line = String::from_utf8_lossy(&self.read_buf[..pos]).into_owned();
            self.read_buf.drain(..=pos);
            let (cmd, flags, _data) = parse_dbgp_command(&line);
            let tx = flag_val(&flags, "-i").unwrap_or("0");
            if cmd == "break" {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"break\" transaction_id=\"{}\" status=\"break\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                self.async_break_requested = true;
                break;
            } else if cmd == "stop" {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"stop\" transaction_id=\"{}\" status=\"stopped\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                self.stopped = true;
                self.async_break_requested = true;
                break;
            } else if !line.trim().is_empty() {
                self.pending_cmds.push_back(line);
            }
        }
    }

    fn handle_command(
        &mut self,
        host: &mut dyn DebugHost,
        depth: usize,
        raw: &str,
    ) -> Option<DebugAction> {
        let (cmd, flags, data) = parse_dbgp_command(raw);
        let tx = flag_val(&flags, "-i").unwrap_or("0");
        match cmd.as_str() {
            "feature_set" => {
                let fname = flag_val(&flags, "-n").unwrap_or("");
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"feature_set\" transaction_id=\"{}\" feature=\"{}\" success=\"1\"/>",
                    xml_escape(tx),
                    xml_escape(fname)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "feature_get" => {
                let fname = flag_val(&flags, "-n").unwrap_or("");
                let (supported, val) = match fname {
                    "supports_async" | "max_depth" => ("1", "1"),
                    "max_children" => ("1", "64"),
                    "encoding" => ("1", "utf-8"),
                    _ => ("0", ""),
                };
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"feature_get\" transaction_id=\"{}\" feature_name=\"{}\" supported=\"{supported}\">{val}</response>",
                    xml_escape(tx),
                    xml_escape(fname)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "status" => {
                let status = if self.stopped { "stopped" } else { "break" };
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"status\" transaction_id=\"{}\" status=\"{status}\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "stack_depth" => {
                let frame_depth = host.dbg_stack().len();
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"stack_depth\" transaction_id=\"{}\" depth=\"{frame_depth}\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "context_names" => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"context_names\" transaction_id=\"{}\">\
                     <context name=\"Local\" id=\"0\"/><context name=\"Global\" id=\"1\"/></response>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "stdout" | "stderr" => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"{}\" transaction_id=\"{}\" success=\"1\"/>",
                    xml_escape(&cmd),
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "run" => {
                self.step_mode = StepMode::Run;
                self.pending_cont_tx = Some((cmd, tx.to_string()));
                Some(DebugAction::Continue)
            }
            "step_into" => {
                self.step_mode = StepMode::StepInto;
                self.pending_cont_tx = Some((cmd, tx.to_string()));
                Some(DebugAction::Continue)
            }
            "step_over" => {
                self.step_mode = StepMode::StepOver {
                    target_depth: depth,
                };
                self.pending_cont_tx = Some((cmd, tx.to_string()));
                Some(DebugAction::Continue)
            }
            "step_out" => {
                self.step_mode = StepMode::StepOut {
                    target_depth: depth,
                };
                self.pending_cont_tx = Some((cmd, tx.to_string()));
                Some(DebugAction::Continue)
            }
            "break" => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"break\" transaction_id=\"{}\" status=\"break\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "stop" => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"stop\" transaction_id=\"{}\" status=\"stopped\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                self.stopped = true;
                Some(DebugAction::Stop)
            }
            "detach" => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"detach\" transaction_id=\"{}\" status=\"stopped\" reason=\"ok\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                self.detached = true;
                Some(DebugAction::Continue)
            }
            "breakpoint_set" => {
                let kind = flag_val(&flags, "-t").unwrap_or("line").to_string();
                let state = flag_val(&flags, "-s").unwrap_or("enabled");
                let enabled = state != "disabled";
                let temporary = flag_val(&flags, "-r").unwrap_or("0") == "1";
                let line = flag_val(&flags, "-n")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                let file_raw = flag_val(&flags, "-f")
                    .map(decode_file_uri)
                    .unwrap_or_else(|| host.dbg_script_file());
                let file_norm = normalize_file_for_match(&file_raw);
                let id = self.next_bp_id;
                self.next_bp_id += 1;
                self.breakpoints.push(DebugBreakpoint {
                    id,
                    kind,
                    file_norm,
                    file_raw,
                    line,
                    enabled,
                    temporary,
                });
                let st_str = if enabled { "enabled" } else { "disabled" };
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"breakpoint_set\" transaction_id=\"{}\" id=\"{id}\" state=\"{st_str}\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "breakpoint_remove" => {
                let id = flag_val(&flags, "-d")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                self.breakpoints.retain(|bp| bp.id != id);
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"breakpoint_remove\" transaction_id=\"{}\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "breakpoint_update" => {
                let id = flag_val(&flags, "-d")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                let state = flag_val(&flags, "-s");
                let line = flag_val(&flags, "-n").and_then(|s| s.parse::<u32>().ok());
                for bp in &mut self.breakpoints {
                    if bp.id == id {
                        if let Some(st) = state {
                            bp.enabled = st != "disabled";
                        }
                        if let Some(ln) = line
                            && ln > 0
                        {
                            bp.line = ln;
                        }
                    }
                }
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"breakpoint_update\" transaction_id=\"{}\"/>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "breakpoint_list" => {
                let mut body = String::new();
                for bp in &self.breakpoints {
                    let st = if bp.enabled { "enabled" } else { "disabled" };
                    let furi = if bp.file_raw.is_empty() {
                        self.file_uri.clone()
                    } else {
                        encode_file_uri(&bp.file_raw)
                    };
                    body.push_str(&format!(
                        "<breakpoint id=\"{}\" type=\"{}\" state=\"{st}\" filename=\"{}\" lineno=\"{}\"/>",
                        bp.id,
                        xml_escape(&bp.kind),
                        xml_escape(&furi),
                        bp.line
                    ));
                }
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"breakpoint_list\" transaction_id=\"{}\">{body}</response>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "stack_get" => {
                let frames = host.dbg_stack();
                let mut body = String::new();
                for f in frames {
                    let furi = encode_file_uri(&f.filename);
                    body.push_str(&format!(
                        "<stack level=\"{}\" type=\"file\" filename=\"{}\" lineno=\"{}\" where=\"{}\"/>",
                        f.level,
                        xml_escape(&furi),
                        f.line,
                        xml_escape(&f.func_where)
                    ));
                }
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"stack_get\" transaction_id=\"{}\">{body}</response>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "context_get" => {
                let ctx = flag_val(&flags, "-c")
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                let fdepth = flag_val(&flags, "-d")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let props = host.dbg_context(ctx, fdepth);
                let mut body = String::new();
                for p in props {
                    body.push_str(&render_property_xml(&p));
                }
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"context_get\" context=\"{ctx}\" transaction_id=\"{}\">{body}</response>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            "property_get" => {
                let name = flag_val(&flags, "-n").unwrap_or("");
                let ctx = flag_val(&flags, "-c")
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                let fdepth = flag_val(&flags, "-d")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let xml = match host.dbg_property_get(name, ctx, fdepth) {
                    Some(prop) => format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                         <response command=\"property_get\" transaction_id=\"{}\">{}</response>",
                        xml_escape(tx),
                        render_property_xml(&prop)
                    ),
                    None => format!(
                        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                         <response command=\"property_get\" transaction_id=\"{}\">\
                         <error code=\"300\"><message>can not get property</message></error></response>",
                        xml_escape(tx)
                    ),
                };
                let _ = self.send_packet(&xml);
                None
            }
            "property_set" => {
                let name = flag_val(&flags, "-n").unwrap_or("");
                let ctx = flag_val(&flags, "-c")
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                let fdepth = flag_val(&flags, "-d")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let kind = flag_val(&flags, "-t").unwrap_or("string");
                let decoded = base64_decode(data.unwrap_or(""));
                let ok = host.dbg_property_set(name, ctx, fdepth, kind, &decoded);
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"property_set\" transaction_id=\"{}\" success=\"{}\"/>",
                    xml_escape(tx),
                    if ok { "1" } else { "0" }
                );
                let _ = self.send_packet(&xml);
                None
            }
            "ahk_gui" => {
                let action = flag_val(&flags, "-a")
                    .unwrap_or("list")
                    .to_ascii_lowercase();
                let target_hwnd = flag_val(&flags, "-h").and_then(parse_hwnd_arg);
                let render_gui_opt = flag_val(&flags, "-r").and_then(parse_bool_flag);
                let suppress_opt = flag_val(&flags, "-d").and_then(parse_bool_flag);

                let mut updated: Vec<u64> = Vec::new();
                match action.as_str() {
                    "show" => {
                        updated = host.dbg_gui_set_visible(target_hwnd, true);
                    }
                    "hide" => {
                        updated = host.dbg_gui_set_visible(target_hwnd, false);
                    }
                    "configure" => {
                        let _ = host.dbg_gui_configure(render_gui_opt, suppress_opt);
                    }
                    _ => {}
                }
                let (render_gui, suppress_dialogs) = host.dbg_gui_configure(None, None);
                let include_controls = action == "inspect";
                let mut windows = host.dbg_gui_snapshot();
                if action == "inspect"
                    && let Some(target) = target_hwnd
                {
                    windows.retain(|w| w.hwnd == target);
                }
                let payload = build_gui_json(
                    &action,
                    render_gui,
                    suppress_dialogs,
                    &windows,
                    include_controls,
                    &updated,
                );
                let b64 = base64_encode(payload.as_bytes());
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"ahk_gui\" transaction_id=\"{}\" success=\"1\" encoding=\"base64\">{b64}</response>",
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
            other => {
                let xml = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
                     <response command=\"{}\" transaction_id=\"{}\" success=\"0\">\
                     <error code=\"4\"><message>unimplemented command</message></error></response>",
                    xml_escape(other),
                    xml_escape(tx)
                );
                let _ = self.send_packet(&xml);
                None
            }
        }
    }

    fn send_packet(&mut self, xml: &str) -> Result<(), String> {
        let header = format!("{}\0", xml.len());
        self.stream
            .write_all(header.as_bytes())
            .map_err(|e| format!("DBGp write failed: {e}"))?;
        self.stream
            .write_all(xml.as_bytes())
            .map_err(|e| format!("DBGp write failed: {e}"))?;
        self.stream
            .write_all(b"\0")
            .map_err(|e| format!("DBGp write failed: {e}"))?;
        self.stream
            .flush()
            .map_err(|e| format!("DBGp flush failed: {e}"))
    }

    fn read_command_blocking(&mut self) -> Result<String, String> {
        const MAX_DBGP_FRAME_BYTES: usize = 4 * 1024 * 1024;
        if let Some(cmd) = self.pending_cmds.pop_front() {
            return Ok(cmd);
        }
        loop {
            if let Some(pos) = self.read_buf.iter().position(|&b| b == 0) {
                let line = String::from_utf8_lossy(&self.read_buf[..pos]).into_owned();
                self.read_buf.drain(..=pos);
                return Ok(line);
            }
            let mut tmp = [0u8; 4096];
            let n = match self.stream.read(&mut tmp) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("DBGp read error: {e}")),
            };
            if n == 0 {
                return Err("DBGp socket closed".to_string());
            }
            if self.read_buf.len() + n > MAX_DBGP_FRAME_BYTES {
                self.read_buf.clear();
                self.detached = true;
                return Err("DBGp command exceeds maximum size".to_string());
            }
            self.read_buf.extend_from_slice(&tmp[..n]);
        }
    }
}

impl Drop for DbgpClient {
    fn drop(&mut self) {
        self.notify_stopped();
        let _ = self.stream.flush();
        let _ = self.stream.shutdown(std::net::Shutdown::Write);
    }
}

fn normalize_endpoint(addr: &str) -> String {
    let trimmed = addr.trim();
    if trimmed.is_empty() {
        return "127.0.0.1:9000".to_string();
    }
    if trimmed.parse::<std::net::SocketAddr>().is_ok() {
        return trimmed.to_string();
    }
    if let Ok(ip) = trimmed.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V6(v6) => format!("[{v6}]:9000"),
            std::net::IpAddr::V4(v4) => format!("{v4}:9000"),
        };
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        return format!("{trimmed}:9000");
    }
    if let Some((host, port)) = trimmed.rsplit_once(':') {
        let h = if host.is_empty() { "127.0.0.1" } else { host };
        let p = if port.is_empty() { "9000" } else { port };
        format!("{h}:{p}")
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("127.0.0.1:{trimmed}")
    } else {
        format!("{trimmed}:9000")
    }
}

fn render_property_xml(p: &DebugPropertyInfo) -> String {
    let b64 = base64_encode(p.value.as_bytes());
    format!(
        "<property name=\"{}\" fullname=\"{}\" type=\"{}\" facet=\"\" classname=\"{}\" encoding=\"base64\">{b64}</property>",
        xml_escape(&p.name),
        xml_escape(&p.fullname),
        xml_escape(p.kind),
        xml_escape(&p.classname)
    )
}

fn tokenize_dbgp_head(head: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = head.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            if in_token {
                tokens.push(std::mem::take(&mut cur));
                in_token = false;
            }
            continue;
        }
        in_token = true;
        if c == '"' {
            while let Some(qc) = chars.next() {
                if qc == '\\'
                    && let Some(&next) = chars.peek()
                    && (next == '"' || next == '\\')
                {
                    cur.push(next);
                    chars.next();
                    continue;
                }
                if qc == '"' {
                    break;
                }
                cur.push(qc);
            }
        } else {
            cur.push(c);
        }
    }
    if in_token {
        tokens.push(cur);
    }
    tokens
}

fn parse_dbgp_command(line: &str) -> (String, Vec<(String, String)>, Option<&str>) {
    let (head, data) = match line.split_once(" -- ") {
        Some((h, d)) => (h.trim(), Some(d.trim())),
        None => (line.trim(), None),
    };
    let tokens = tokenize_dbgp_head(head);
    let mut parts = tokens.into_iter().peekable();
    let cmd = parts.next().unwrap_or_default();
    let mut flags = Vec::new();
    while let Some(tok) = parts.next() {
        if tok.starts_with('-') {
            let val = if parts
                .peek()
                .is_some_and(|next| !next.starts_with('-') || next.len() == 1)
            {
                parts.next().unwrap_or_default()
            } else {
                String::new()
            };
            flags.push((tok, val));
        }
    }
    (cmd, flags, data)
}

fn flag_val<'a>(flags: &'a [(String, String)], key: &str) -> Option<&'a str> {
    flags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn normalize_file_for_match(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

fn parse_hwnd_arg(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

fn parse_bool_flag(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn build_gui_json(
    action: &str,
    render_gui: bool,
    suppress_dialogs: bool,
    windows: &[crate::desktop::DebugGuiWindowInfo],
    include_controls: bool,
    updated: &[u64],
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\"ok\":true,\"action\":{},\"renderGui\":{render_gui},\"suppressDialogs\":{suppress_dialogs},\"windows\":[",
        json_escape(action)
    );
    for (wi, w) in windows.iter().enumerate() {
        if wi > 0 {
            out.push(',');
        }
        let hwnd_hex = format!("0x{:X}", w.hwnd);
        let _ = write!(
            out,
            "{{\"hwnd\":{},\"hwndInt\":{},\"name\":{},\"title\":{},\"class\":{},\"visible\":{},\"shownInMemory\":{},\"rect\":{{\"left\":{},\"top\":{},\"right\":{},\"bottom\":{}}}",
            json_escape(&hwnd_hex),
            w.hwnd,
            json_escape(&w.name),
            json_escape(&w.title),
            json_escape(&w.class_name),
            w.visible,
            w.shown_in_memory,
            w.rect.0,
            w.rect.1,
            w.rect.2,
            w.rect.3,
        );
        if include_controls {
            out.push_str(",\"controls\":[");
            for (ci, c) in w.controls.iter().enumerate() {
                if ci > 0 {
                    out.push(',');
                }
                let chwnd = format!("0x{:X}", c.hwnd);
                let _ = write!(
                    out,
                    "{{\"hwnd\":{},\"kind\":{},\"class\":{},\"name\":{},\"text\":{}}}",
                    json_escape(&chwnd),
                    json_escape(&c.kind),
                    json_escape(&c.class_name),
                    json_escape(&c.name),
                    json_escape(&c.text),
                );
            }
            out.push(']');
        }
        out.push('}');
    }
    out.push(']');
    if action == "show" || action == "hide" {
        let _ = write!(out, ",\"toggledCount\":{},\"updatedHwnds\":[", updated.len());
        for (ui, &h) in updated.iter().enumerate() {
            if ui > 0 {
                out.push(',');
            }
            let _ = write!(out, "\"0x{:X}\"", h);
        }
        out.push(']');
    }
    out.push('}');
    out
}

fn encode_file_uri(path: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    if path.starts_with("file://") {
        return path.to_string();
    }
    let trimmed = path.trim_start_matches(['/', '\\']);
    let mut out = String::from("file:///");
    for &b in trimmed.as_bytes() {
        if b == b'\\' {
            out.push('/');
        } else if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b':' | b'/') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0xF) as usize] as char);
        }
    }
    out
}

fn decode_file_uri(uri: &str) -> String {
    let s = uri
        .strip_prefix("file:///")
        .or_else(|| uri.strip_prefix("file://"))
        .unwrap_or(uri);
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'/' {
            out.push(b'\\');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TBL[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < input.len() {
            TBL[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < input.len() {
            TBL[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

fn base64_decode(input: &str) -> String {
    let mut val = 0i32;
    let mut valb = -8i32;
    let mut out = Vec::new();
    for b in input.bytes() {
        if matches!(b, b'=' | b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        let d = match b {
            b'A'..=b'Z' => (b - b'A') as i32,
            b'a'..=b'z' => (b - b'a' + 26) as i32,
            b'0'..=b'9' => (b - b'0' + 52) as i32,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };
        val = (val << 6) + d;
        valb += 6;
        if valb >= 0 {
            out.push(((val >> valb) & 0xFF) as u8);
            valb -= 8;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    struct MockHost {
        script_file: String,
        x_val: String,
    }

    impl DebugHost for MockHost {
        fn dbg_script_file(&self) -> String {
            self.script_file.clone()
        }

        fn dbg_stack(&self) -> Vec<DebugFrameInfo> {
            vec![
                DebugFrameInfo {
                    level: 0,
                    filename: self.script_file.clone(),
                    line: 5,
                    func_where: "MyFunc()".to_string(),
                },
                DebugFrameInfo {
                    level: 1,
                    filename: self.script_file.clone(),
                    line: 10,
                    func_where: "Auto-execute thread".to_string(),
                },
            ]
        }

        fn dbg_context(&self, _context_id: i32, _depth: usize) -> Vec<DebugPropertyInfo> {
            vec![DebugPropertyInfo {
                name: "x".to_string(),
                fullname: "x".to_string(),
                kind: "string",
                classname: String::new(),
                value: self.x_val.clone(),
            }]
        }

        fn dbg_property_get(
            &self,
            name: &str,
            _context_id: i32,
            _depth: usize,
        ) -> Option<DebugPropertyInfo> {
            if name.eq_ignore_ascii_case("x") {
                Some(DebugPropertyInfo {
                    name: "x".to_string(),
                    fullname: "x".to_string(),
                    kind: "string",
                    classname: String::new(),
                    value: self.x_val.clone(),
                })
            } else {
                None
            }
        }

        fn dbg_property_set(
            &mut self,
            name: &str,
            _context_id: i32,
            _depth: usize,
            _kind: &str,
            value: &str,
        ) -> bool {
            if name.eq_ignore_ascii_case("x") {
                self.x_val = value.to_string();
                true
            } else {
                false
            }
        }
    }

    fn read_packet(stream: &mut TcpStream) -> String {
        let mut buf = Vec::new();
        let mut byte = [0u8; 1];
        while stream.read_exact(&mut byte).is_ok() {
            if byte[0] == 0 {
                break;
            }
            buf.push(byte[0]);
        }
        let len: usize = String::from_utf8_lossy(&buf).parse().expect("packet len");
        let mut xml = vec![0u8; len];
        stream.read_exact(&mut xml).expect("packet xml");
        stream.read_exact(&mut byte).expect("trailing nul");
        assert_eq!(byte[0], 0);
        String::from_utf8(xml).expect("utf8 xml")
    }

    fn send_cmd(stream: &mut TcpStream, cmd: &str) {
        stream.write_all(cmd.as_bytes()).expect("write cmd");
        stream.write_all(b"\0").expect("write nul");
        stream.flush().expect("flush cmd");
    }

    #[test]
    fn dbgp_session_breakpoints_step_vars_and_async_stop() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr").to_string();

        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let init = read_packet(&mut sock);
            assert!(init.contains("<init ") && init.contains("file:///tmp/main.ahk"));

            send_cmd(&mut sock, "breakpoint_set -i 1 -t line -f file:///tmp/main.ahk -n 5");
            let r1 = read_packet(&mut sock);
            assert!(r1.contains("command=\"breakpoint_set\"") && r1.contains("id=\"1\""));

            send_cmd(&mut sock, "breakpoint_list -i 2");
            let r2 = read_packet(&mut sock);
            assert!(r2.contains("lineno=\"5\""));

            send_cmd(&mut sock, "stack_get -i 3");
            let r3 = read_packet(&mut sock);
            assert!(r3.contains("where=\"MyFunc()\""));

            let encoded = base64_encode(b"updated");
            send_cmd(&mut sock, &format!("property_set -i 4 -n x -c 0 -d 0 -t string -- {encoded}"));
            let r4 = read_packet(&mut sock);
            assert!(r4.contains("success=\"1\""));

            send_cmd(&mut sock, "property_get -i 5 -n x -c 0 -d 0");
            let r5 = read_packet(&mut sock);
            assert!(r5.contains(&base64_encode(b"updated")));

            // Continue running; waits until breakpoint at /tmp/main.ahk:5 hits.
            send_cmd(&mut sock, "run -i 6");
            let r6 = read_packet(&mut sock);
            assert!(r6.contains("command=\"run\"") && r6.contains("status=\"break\""));
            send_cmd(&mut sock, "run -i 7");
            send_cmd(&mut sock, "stop -i 8");
            let r8 = read_packet(&mut sock);
            assert!(r8.contains("command=\"stop\"") && r8.contains("status=\"stopped\""));
        });

        let mut host = MockHost {
            script_file: "/tmp/main.ahk".to_string(),
            x_val: "initial".to_string(),
        };
        let mut client = DbgpClient::connect(&addr, "/tmp/main.ahk").expect("connect");

        // Initial entry pause: processes cmds 1..=5 then `run`.
        assert_eq!(
            client.should_pause("/tmp/main.ahk", 1, 0),
            Some("ok")
        );
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "ok"),
            DebugAction::Continue
        );
        assert_eq!(host.x_val, "updated");

        // Breakpoint is only on `/tmp/main.ahk:5`, so `/tmp/lib.ahk:5` must NOT pause.
        assert_eq!(client.should_pause("/tmp/lib.ahk", 5, 0), None);
        // Same line in `/tmp/main.ahk` triggers, then server sends `run -i 7` + async `stop -i 8`.
        assert_eq!(client.should_pause("/tmp/main.ahk", 5, 0), Some("ok"));
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "ok"),
            DebugAction::Continue
        );

        // Wait briefly so async `stop` arrives in `poll_nonblocking_break`.
        let mut stop_seen = None;
        for _ in 0..40 {
            thread::sleep(std::time::Duration::from_millis(10));
            if let Some(reason) = client.should_pause("/tmp/main.ahk", 6, 0) {
                stop_seen = Some(reason);
                break;
            }
        }
        assert_eq!(stop_seen, Some("stop"));
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "stop"),
            DebugAction::Stop
        );

        server.join().expect("server join");
    }

    #[test]
    fn poll_nonblocking_preserves_pipelined_commands() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr").to_string();

        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let _init = read_packet(&mut sock);
            // Pipeline a context_get followed by break before the client polls.
            send_cmd(&mut sock, "context_get -i 10 -c 0 -d 0");
            send_cmd(&mut sock, "break -i 11");
            let r_brk = read_packet(&mut sock);
            assert!(r_brk.contains("command=\"break\""));
            let r_ctx = read_packet(&mut sock);
            assert!(r_ctx.contains("command=\"context_get\""));
            send_cmd(&mut sock, "detach -i 12");
            let r_det = read_packet(&mut sock);
            assert!(r_det.contains("command=\"detach\""));
        });

        let mut host = MockHost {
            script_file: "C:\\work\\main.ahk".to_string(),
            x_val: "42".to_string(),
        };
        let mut client = DbgpClient::connect(&addr, "C:\\work\\main.ahk").expect("connect");
        client.step_mode = StepMode::Run;
        let mut reason = None;
        for _ in 0..40 {
            thread::sleep(std::time::Duration::from_millis(10));
            if let Some(r) = client.should_pause("C:\\work\\main.ahk", 2, 0) {
                reason = Some(r);
                break;
            }
        }
        assert_eq!(reason, Some("ok"));
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "ok"),
            DebugAction::Continue
        );
        assert!(client.is_detached());
        server.join().expect("server join");
    }

    #[test]
    fn dbgp_ahk_gui_list_inspect_show_hide_and_configure() {
        struct GuiHost {
            windows: Vec<crate::desktop::DebugGuiWindowInfo>,
            render_gui: bool,
            suppress_dialogs: bool,
        }
        impl DebugHost for GuiHost {
            fn dbg_script_file(&self) -> String {
                "C:\\work\\gui.ahk".to_string()
            }
            fn dbg_stack(&self) -> Vec<DebugFrameInfo> {
                Vec::new()
            }
            fn dbg_context(&self, _c: i32, _d: usize) -> Vec<DebugPropertyInfo> {
                Vec::new()
            }
            fn dbg_property_get(&self, _n: &str, _c: i32, _d: usize) -> Option<DebugPropertyInfo> {
                None
            }
            fn dbg_property_set(&mut self, _n: &str, _c: i32, _d: usize, _k: &str, _v: &str) -> bool {
                false
            }
            fn dbg_gui_snapshot(&mut self) -> Vec<crate::desktop::DebugGuiWindowInfo> {
                self.windows.clone()
            }
            fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
                let mut changed = Vec::new();
                for w in &mut self.windows {
                    if hwnd.is_none_or(|h| h == w.hwnd) {
                        w.visible = show;
                        w.shown_in_memory = true;
                        changed.push(w.hwnd);
                    }
                }
                changed
            }
            fn dbg_gui_configure(&mut self, rg: Option<bool>, sd: Option<bool>) -> (bool, bool) {
                if let Some(v) = rg {
                    self.render_gui = v;
                }
                if let Some(v) = sd {
                    self.suppress_dialogs = v;
                }
                (self.render_gui, self.suppress_dialogs)
            }
        }

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr").to_string();

        let extract_payload = |xml: &str| -> String {
            let gt = xml.find('>').and_then(|_| xml.rfind("encoding=\"base64\">")).expect("b64 tag");
            let start = gt + "encoding=\"base64\">".len();
            let end = xml[start..].find("</response>").expect("end tag") + start;
            base64_decode(&xml[start..end])
        };

        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let _init = read_packet(&mut sock);

            send_cmd(&mut sock, "ahk_gui -i 1 -a list");
            let r1 = extract_payload(&read_packet(&mut sock));
            assert!(r1.contains("\"visible\":false") && r1.contains("\"title\":\"DemoGUI\""));

            send_cmd(&mut sock, "ahk_gui -i 2 -a inspect -h 0x1234");
            let r2 = extract_payload(&read_packet(&mut sock));
            assert!(r2.contains("\"controls\":[") && r2.contains("\"text\":\"ClickMe\""));

            send_cmd(&mut sock, "ahk_gui -i 3 -a show -h 0x1234");
            let r3 = extract_payload(&read_packet(&mut sock));
            assert!(r3.contains("\"visible\":true") && r3.contains("\"toggledCount\":1"));

            send_cmd(&mut sock, "ahk_gui -i 4 -a hide -h 0x1234");
            let r4 = extract_payload(&read_packet(&mut sock));
            assert!(r4.contains("\"visible\":false"));

            send_cmd(&mut sock, "ahk_gui -i 5 -a configure -r 1 -d 0");
            let r5 = extract_payload(&read_packet(&mut sock));
            assert!(r5.contains("\"renderGui\":true") && r5.contains("\"suppressDialogs\":false"));

            send_cmd(&mut sock, "detach -i 6");
            let r6 = read_packet(&mut sock);
            assert!(r6.contains("command=\"detach\""));
        });

        let mut host = GuiHost {
            render_gui: false,
            suppress_dialogs: true,
            windows: vec![crate::desktop::DebugGuiWindowInfo {
                hwnd: 0x1234,
                name: "Main".to_string(),
                title: "DemoGUI".to_string(),
                class_name: "AutoHotkeyGUI".to_string(),
                visible: false,
                shown_in_memory: true,
                rect: (10, 20, 310, 220),
                controls: vec![crate::desktop::DebugGuiControlInfo {
                    hwnd: 0x5678,
                    kind: "Button".to_string(),
                    class_name: "Button".to_string(),
                    name: "BtnGo".to_string(),
                    text: "ClickMe".to_string(),
                }],
            }],
        };

        let mut client = DbgpClient::connect(&addr, "C:\\work\\gui.ahk").expect("connect");
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "ok"),
            DebugAction::Continue
        );
        server.join().expect("server join");
    }

    #[test]
    fn parse_dbgp_command_handles_quoted_paths_and_normalize_ipv6() {
        let (cmd, flags, _) = parse_dbgp_command(
            r#"breakpoint_set -i 7 -t line -f "file:///C:/My Scripts/app test.ahk" -n 42"#,
        );
        assert_eq!(cmd, "breakpoint_set");
        assert_eq!(flag_val(&flags, "-i"), Some("7"));
        assert_eq!(
            flag_val(&flags, "-f"),
            Some("file:///C:/My Scripts/app test.ahk")
        );
        assert_eq!(flag_val(&flags, "-n"), Some("42"));

        assert_eq!(normalize_endpoint("::1"), "[::1]:9000");
        assert_eq!(normalize_endpoint("[::1]"), "[::1]:9000");
        assert_eq!(normalize_endpoint("[::1]:9001"), "[::1]:9001");
    }

    #[test]
    fn dbgp_handles_status_stack_depth_context_names_and_feature_get() {
        struct SimpleHost;
        impl DebugHost for SimpleHost {
            fn dbg_script_file(&self) -> String {
                "app.ahk".to_string()
            }
            fn dbg_stack(&self) -> Vec<DebugFrameInfo> {
                vec![DebugFrameInfo {
                    level: 0,
                    filename: "app.ahk".to_string(),
                    line: 10,
                    func_where: "{main}".to_string(),
                }]
            }
            fn dbg_context(&self, _c: i32, _d: usize) -> Vec<DebugPropertyInfo> {
                Vec::new()
            }
            fn dbg_property_get(&self, _n: &str, _c: i32, _d: usize) -> Option<DebugPropertyInfo> {
                None
            }
            fn dbg_property_set(&mut self, _n: &str, _c: i32, _d: usize, _k: &str, _v: &str) -> bool {
                false
            }
        }

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut sock, _) = listener.accept().expect("accept");
            let _init = read_packet(&mut sock);
            send_cmd(&mut sock, "status -i 1");
            assert!(read_packet(&mut sock).contains("status=\"break\""));
            send_cmd(&mut sock, "stack_depth -i 2");
            assert!(read_packet(&mut sock).contains("depth=\"1\""));
            send_cmd(&mut sock, "context_names -i 3");
            let ctx = read_packet(&mut sock);
            assert!(ctx.contains("Local") && ctx.contains("Global"));
            send_cmd(&mut sock, "feature_get -i 4 -n supports_async");
            assert!(read_packet(&mut sock).contains("supported=\"1\""));
            send_cmd(&mut sock, "detach -i 5");
            let _ = read_packet(&mut sock);
        });
        let mut host = SimpleHost;
        let mut client = DbgpClient::connect(&addr, "app.ahk").expect("connect");
        assert_eq!(
            client.pause_and_serve(&mut host, 0, "ok"),
            DebugAction::Continue
        );
        server.join().unwrap();
    }
}
