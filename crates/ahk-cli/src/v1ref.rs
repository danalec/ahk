// SPDX-License-Identifier: AGPL-3.0-only
//! The reference of the v1: the binary of the AutoHotkey v1 and what it
//! says about a script.
//!
//! The tree answers a script one way and the v1 another; the difference
//! is the bug to find. The tools of this module run the same script under
//! the two and give the two answers side by side, so a client reads the
//! difference without a shell and without the window of the v1.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tanukijson::JsonWriter;

const MAX_REF_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
static TEMP_SCRIPT_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempScriptGuard(PathBuf);

impl Drop for TempScriptGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn read_pipe_bounded<R: Read>(mut reader: R) -> String {
    let mut bytes = Vec::new();
    let _ = reader
        .by_ref()
        .take(MAX_REF_OUTPUT_BYTES as u64)
        .read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The binary of the v1 that is the reference of the tree.
///
/// The path is read from `AHK_V1` when it is there, and this is the
/// place of the install of the v1.1.37.02 on a machine of Windows.
const THE_V1: &str = "C:\\Program Files\\AutoHotkey\\v1.1.37.02\\AutoHotkeyU64.exe";

/// The seconds the v1 may take before the answer is taken as hung.
///
/// This is the wall of the server, and it is an automatic parameter as
/// much as the budget of the run of the tree is: a call that gives the
/// script arguments of its own is the caller's run, and the caller gets no
/// wall (the binary of the v1 is waited for until it ends).
pub const THE_SECONDS: u64 = 10;

/// The path of the binary of the v1.
pub fn the_path_of_the_v1() -> String {
    std::env::var("AHK_V1").unwrap_or_else(|_| THE_V1.to_string())
}

/// Optional path to `ahk-mcp-hub.exe` for isolated desktop reference runs (`AHK_REFERENCE_MCP`).
pub fn the_reference_mcp() -> Option<String> {
    std::env::var("AHK_REFERENCE_MCP")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// What the v1 (or external reference MCP hub) said about a script.
#[derive(Debug, Default)]
pub struct TheAnswer {
    /// The text that the reference wrote out.
    pub output: String,
    /// The code of the end of the reference, and `None` when it did not end.
    pub code: Option<i32>,
    /// Whether the reference was still running when the time was over.
    pub hung: bool,
    /// The reason the reference could not be run at all.
    pub failure: Option<String>,
    /// Pre-parsed errors returned from `ahk-mcp-hub.exe` (used when `AHK_REFERENCE_MCP` is set).
    pub errors: Vec<String>,
}

impl TheAnswer {
    /// The lines of the answer, with the line of the script in them.
    ///
    /// The v1 writes the errors like this:
    ///
    /// ```text
    /// probe.ahk (12) : ==> Message
    /// ```
    ///
    /// The script is written with the directive of the v1 in front, and
    /// the line of the error is one more than the line of the script.
    pub fn the_errors(&self) -> Vec<String> {
        if !self.errors.is_empty() {
            return self.errors.clone();
        }
        self.output
            .lines()
            .filter(|line| line.contains("==>"))
            .map(the_line_of_the_script)
            .collect()
    }
}

/// Take one line of the v1 and give it back with the line of the script.
///
/// The directive of the v1 is a line of its own in front of the script,
/// and the line of the error is one more than the line of the script.
fn the_line_of_the_script(line: &str) -> String {
    let Some(mark) = line.find(" : ==> ") else {
        return line.to_string();
    };
    let (head, tail) = line.split_at(mark);
    let Some(open) = head.rfind('(') else {
        return line.to_string();
    };
    let Some(close) = head[open..].find(')') else {
        return line.to_string();
    };
    let close = open + close;
    let digits = &head[open + 1..close];
    let Ok(number) = digits.trim().parse::<u64>() else {
        return line.to_string();
    };
    if number == 0 {
        return line.to_string();
    }
    format!("{}({}){}", &head[..open], number - 1, &head[close + 1..])
        + tail
}

/// The file of the script, and the RAII guard that removes it.
fn the_file_of_the_script(source: &str) -> std::io::Result<TempScriptGuard> {
    let dir = std::env::temp_dir().join(format!("ahk-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let seq = TEMP_SCRIPT_SEQ.fetch_add(1, Ordering::Relaxed);
    let file = dir.join(format!("probe-{seq}.ahk"));
    // The errors of the run go to the output and not to a dialog of the
    // machine: the dialog waits for a mouse that nobody moves. The
    // directive is the one of the v1 (`Set +ErrorStdOut` is of the v2).
    std::fs::write(&file, format!("#ErrorStdOut\n{source}"))?;
    Ok(TempScriptGuard(file))
}

/// Run the source under the binary of the v1 and answer with what it
/// said.
///
/// The arguments are the arguments of the script (`A_Args` of the v1, and
/// `%1%`, `%2%`…): the reference is asked about the same run the tree is
/// asked about, and a script that reads its arguments reads them on both
/// sides.
///
/// `the_seconds` is the wall of the run, and `None` is a run with no wall:
/// the binary is waited for until it ends, its pipes are drained while it
/// runs, and a binary that never ends takes the call with it (the caller's
/// run).
pub fn the_run_of_the_v1(source: &str, args: &[String], the_seconds: Option<u64>) -> TheAnswer {
    let path = the_path_of_the_v1();
    if !Path::new(&path).exists() {
        return TheAnswer {
            failure: Some(format!(
                "the binary of the v1 is not there: {path} (the path comes from AHK_V1)"
            )),
            ..TheAnswer::default()
        };
    }
    let file_guard = match the_file_of_the_script(source) {
        Ok(file) => file,
        Err(e) => {
            return TheAnswer {
                failure: Some(format!("the script was not written: {e}")),
                ..TheAnswer::default()
            }
        }
    };
    let mut child = match Command::new(&path)
        .arg("/ErrorStdOut")
        .arg(&file_guard.0)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            return TheAnswer {
                failure: Some(format!("the v1 did not start: {e}")),
                ..TheAnswer::default()
            }
        }
    };
    let out_rx = child.stdout.take().map(|out| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_pipe_bounded(out));
        });
        rx
    });
    let err_rx = child.stderr.take().map(|err| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_pipe_bounded(err));
        });
        rx
    });
    let Some(the_seconds) = the_seconds else {
        return match child.wait() {
            Ok(status) => {
                let mut output = out_rx.and_then(|rx| rx.recv().ok()).unwrap_or_default();
                let errors = err_rx.and_then(|rx| rx.recv().ok()).unwrap_or_default();
                if !errors.is_empty() {
                    output.push_str(&errors);
                }
                TheAnswer {
                    output,
                    code: status.code(),
                    hung: false,
                    failure: None,
                    errors: Vec::new(),
                }
            }
            Err(e) => TheAnswer {
                failure: Some(format!("the v1 was not waited for: {e}")),
                ..TheAnswer::default()
            },
        };
    };
    let deadline = Instant::now() + Duration::from_secs(the_seconds);
    let mut code = None;
    let mut hung = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    hung = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return TheAnswer {
                    failure: Some(format!("the v1 was not waited for: {e}")),
                    ..TheAnswer::default()
                };
            }
        }
    }
    let drain_wait = if hung {
        Duration::from_millis(250)
    } else {
        Duration::from_secs(5)
    };
    let mut output = out_rx
        .and_then(|rx| rx.recv_timeout(drain_wait).ok())
        .unwrap_or_default();
    let errors = err_rx
        .and_then(|rx| rx.recv_timeout(drain_wait).ok())
        .unwrap_or_default();
    if !errors.is_empty() {
        output.push_str(&errors);
    }
    TheAnswer {
        output,
        code,
        hung,
        failure: None,
        errors: Vec::new(),
    }
}

/// Run the source via `AHK_REFERENCE_MCP` (`ahk-mcp-hub.exe`) when set, falling
/// back to direct `the_run_of_the_v1` otherwise.
pub fn the_run_of_the_reference(
    dialect: &str,
    source: &str,
    args: &[String],
    the_seconds: Option<u64>,
) -> TheAnswer {
    let Some(hub_path) = the_reference_mcp() else {
        return the_run_of_the_v1(source, args, the_seconds);
    };
    if !Path::new(&hub_path).exists() {
        return TheAnswer {
            failure: Some(format!(
                "the reference MCP hub is not there: {hub_path} (from AHK_REFERENCE_MCP)"
            )),
            ..TheAnswer::default()
        };
    }

    let interpreter = match dialect.to_ascii_lowercase().as_str() {
        "v1" => "v1",
        "v2" | "v2.0" => "v2",
        "v2.1" | "v2_1" => "v2.1",
        "h1" => "h-v1",
        "h2" => "h-v2",
        _ => "v1",
    };

    let mut child = match Command::new(&hub_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return TheAnswer {
                failure: Some(format!("the reference MCP hub did not start: {e}")),
                ..TheAnswer::default()
            };
        }
    };

    let mut req_buf = Vec::with_capacity(512 + source.len());
    {
        let mut w = JsonWriter::new(&mut req_buf);
        w.object(|w| {
            w.field_str("jsonrpc", "2.0")
                .field_i64("id", 1)
                .field_str("method", "initialize")
                .field_object("params", |w| {
                    w.field_str("protocolVersion", "2025-03-26")
                        .field_object("capabilities", |_| {})
                        .field_object("clientInfo", |w| {
                            w.field_str("name", "ahk")
                                .field_str("version", env!("CARGO_PKG_VERSION"));
                        });
                });
        })
        .finish_line()
        .object(|w| {
            w.field_str("jsonrpc", "2.0")
                .field_i64("id", 2)
                .field_str("method", "tools/call")
                .field_object("params", |w| {
                    w.field_str("name", "run").field_object("arguments", |w| {
                        w.field_str("source", source)
                            .field_str("interpreter", interpreter);
                        if !args.is_empty() {
                            w.field_array("args", |w| {
                                for a in args {
                                    w.value_str(a);
                                }
                            });
                        }
                        if let Some(secs) = the_seconds {
                            w.field_i64("timeout_ms", (secs.max(1) * 1000) as i64);
                        }
                    });
                });
        })
        .finish_line();
    }

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&req_buf);
        let _ = stdin.flush();
    }

    let timeout = Duration::from_secs(the_seconds.unwrap_or(60).saturating_add(5));
    enum HubReply {
        Payload(String),
        RpcError(String),
        Eof,
    }
    let mut response_json: Option<String> = None;
    if let Some(stdout) = child.stdout.take() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut scratch = tanukijson::ParserScratch::with_capacity(4096);
            let mut kbuf = Vec::with_capacity(32);
            let mut vbuf = Vec::with_capacity(512);
            let max_bytes = crate::sandbox::max_line_bytes_of_env();
            let mut reader = BufReader::new(stdout);
            let mut line = Vec::new();
            while let Ok(true) =
                crate::sandbox::read_line_bytes_bounded(&mut reader, max_bytes, &mut line)
            {
                let trimmed = line.trim_ascii();
                if trimmed.is_empty() {
                    continue;
                }
                let mut row_id: Option<i64> = None;
                let mut payload_text: Option<String> = None;
                let mut err_text: Option<String> = None;
                let ok =
                    tanukijson::TokenOndemand::with_bytes_scratch(trimmed, &mut scratch, |od| {
                        let root = od.root()?;
                    if root.peek_byte()? != b'{' {
                        return Ok(());
                    }
                    let mut obj = root.object()?;
                    while let Some((key, val)) = obj.next_field_in(&mut kbuf)? {
                        match key {
                            "id" => {
                                if let Some(n) = val.as_i64()? {
                                    row_id = Some(n);
                                }
                            }
                            "result" if payload_text.is_none() && val.peek_byte()? == b'{' => {
                                let mut res_obj = val.object()?;
                                if let Some(cv) = res_obj.try_find_field("content")? {
                                    if cv.peek_byte()? == b'[' {
                                        let mut arr = cv.array()?;
                                        while let Some(item) = arr.next_value()? {
                                            if item.peek_byte()? == b'{' {
                                                let mut item_obj = item.object()?;
                                                if let Some(tv) = item_obj.try_find_field("text")?
                                                    && let Some(s) = tv.as_str_in(&mut vbuf)?
                                                {
                                                    payload_text = Some(s.to_owned());
                                                    break;
                                                }
                                            } else {
                                                item.skip();
                                            }
                                        }
                                    } else {
                                        cv.skip();
                                    }
                                }
                            }
                            "error" if err_text.is_none() && val.peek_byte()? == b'{' => {
                                let mut err_obj = val.object()?;
                                if let Some(mv) = err_obj.try_find_field("message")?
                                    && let Some(s) = mv.as_str_in(&mut vbuf)?
                                {
                                    err_text = Some(s.to_owned());
                                }
                            }
                            _ => val.skip(),
                        }
                        if row_id.is_some() && (payload_text.is_some() || err_text.is_some()) {
                            break;
                        }
                    }
                    obj.abandon();
                    Ok(())
                });
                if ok.is_err() {
                    continue;
                }
                if row_id == Some(2) {
                    if let Some(text) = payload_text {
                        let _ = tx.send(HubReply::Payload(text));
                    } else if let Some(err_msg) = err_text {
                        let _ = tx.send(HubReply::RpcError(err_msg));
                    }
                    return;
                }
            }
            let _ = tx.send(HubReply::Eof);
        });
        match rx.recv_timeout(timeout) {
            Ok(HubReply::Payload(text)) => response_json = Some(text),
            Ok(HubReply::RpcError(msg)) => {
                let _ = child.kill();
                let _ = child.wait();
                return TheAnswer {
                    failure: Some(msg),
                    ..TheAnswer::default()
                };
            }
            Ok(HubReply::Eof) => {}
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return TheAnswer {
                    hung: true,
                    failure: Some(format!(
                        "reference MCP hub timed out after {}s",
                        timeout.as_secs()
                    )),
                    ..TheAnswer::default()
                };
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();

    let Some(payload) = response_json else {
        return TheAnswer {
            failure: Some("the reference MCP hub did not return a run reply".to_string()),
            ..TheAnswer::default()
        };
    };
    parse_hub_payload(&payload)
}

fn parse_hub_payload(payload: &str) -> TheAnswer {
    let mut scratch = tanukijson::ParserScratch::new();
    let mut kbuf = Vec::with_capacity(32);
    let mut vbuf = Vec::with_capacity(512);
    let mut started: Option<bool> = None;
    let mut ok_flag: Option<bool> = None;
    let mut error_msg: Option<String> = None;
    let mut output = String::new();
    let mut code_field: Option<i32> = None;
    let mut exit_code_field: Option<i32> = None;
    let mut hung = false;
    let mut errors = Vec::new();

    let parsed = tanukijson::TokenOndemand::with_scratch(payload, &mut scratch, |od| {
        let mut obj = od.root()?.object()?;
        while let Some((key, val)) = obj.next_field_in(&mut kbuf)? {
            match key {
                "started" => started = val.as_bool()?,
                "ok" => ok_flag = val.as_bool()?,
                "error" => {
                    if let Some(s) = val.as_str_in(&mut vbuf)? {
                        error_msg = Some(s.to_owned());
                    }
                }
                "output" => {
                    if let Some(s) = val.as_str_in(&mut vbuf)? {
                        output = s.to_owned();
                    }
                }
                "code" => {
                    if let Some(n) = val.as_i64()? {
                        code_field = Some(n as i32);
                    }
                }
                "exitCode" => {
                    if let Some(n) = val.as_i64()? {
                        exit_code_field = Some(n as i32);
                    }
                }
                "hung" => {
                    if let Some(b) = val.as_bool()? {
                        hung = b;
                    }
                }
                "errors" => {
                    if val.peek_byte()? == b'[' {
                        let mut arr = val.array()?;
                        while let Some(item) = arr.next_str_in(&mut vbuf)? {
                            if let Some(s) = item
                                && !s.is_empty()
                            {
                                errors.push(s.to_owned());
                            }
                        }
                    } else {
                        val.skip();
                    }
                }
                _ => val.skip(),
            }
        }
        drop(obj);
        od.finish()
    });
    if parsed.is_err() {
        return TheAnswer {
            failure: Some("invalid JSON from reference MCP hub".to_string()),
            ..TheAnswer::default()
        };
    }

    if started == Some(false) {
        let msg = error_msg
            .unwrap_or_else(|| "reference MCP interpreter failed to start".to_string());
        return TheAnswer {
            failure: Some(msg),
            ..TheAnswer::default()
        };
    }

    let code = code_field.or(exit_code_field);
    if errors.is_empty()
        && ok_flag == Some(false)
        && let Some(err) = error_msg
        && !err.is_empty()
    {
        errors.push(err);
    }

    TheAnswer {
        output,
        code,
        hung,
        failure: None,
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hub_payload_handles_arrays_escapes_and_fallbacks() {
        let payload = r#"{"output":"hello\n\"world\"","code":0,"exitCode":9,"hung":true,"errors":["first\nerr",123,null,"","second\"err"],"ignored":{"nested":[1,2]}}"#;
        let ans = parse_hub_payload(payload);
        assert_eq!(ans.failure, None);
        assert_eq!(ans.output, "hello\n\"world\"");
        assert_eq!(ans.code, Some(0));
        assert!(ans.hung);
        assert_eq!(ans.errors, vec!["first\nerr", "second\"err"]);

        let exit_only = parse_hub_payload(r#"{"exitCode":7,"output":"x"}"#);
        assert_eq!(exit_only.code, Some(7));
        assert_eq!(exit_only.output, "x");

        let not_started = parse_hub_payload(r#"{"started":false,"error":"launch failed"}"#);
        assert_eq!(not_started.failure.as_deref(), Some("launch failed"));

        let not_started_default = parse_hub_payload(r#"{"started":false}"#);
        assert_eq!(
            not_started_default.failure.as_deref(),
            Some("reference MCP interpreter failed to start")
        );

        let ok_false_fallback = parse_hub_payload(r#"{"ok":false,"error":"runtime err"}"#);
        assert_eq!(ok_false_fallback.errors, vec!["runtime err"]);

        let invalid = parse_hub_payload("[1, 2]");
        assert_eq!(invalid.failure.as_deref(), Some("invalid JSON from reference MCP hub"));

        let broken = parse_hub_payload("{bad");
        assert_eq!(broken.failure.as_deref(), Some("invalid JSON from reference MCP hub"));
    }
}
