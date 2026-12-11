// SPDX-License-Identifier: Apache-2.0
//! The reference of the v1: the binary of the AutoHotkey v1 and what it
//! says about a script.
//!
//! The tree answers a script one way and the v1 another; the difference
//! is the bug to find. The tools of this module run the same script under
//! the two and give the two answers side by side, so a client reads the
//! difference without a shell and without the window of the v1.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ahk::json::Object;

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

/// The file of the script, and the directory of it.
fn the_file_of_the_script(source: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("ahk-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("probe.ahk");
    // The errors of the run go to the output and not to a dialog of the
    // machine: the dialog waits for a mouse that nobody moves. The
    // directive is the one of the v1 (`Set +ErrorStdOut` is of the v2).
    std::fs::write(&file, format!("#ErrorStdOut\n{source}"))?;
    Ok(file)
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
    let file = match the_file_of_the_script(source) {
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
        .arg(&file)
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
    // A run with no wall is the caller's run: the binary is waited for
    // until it ends, and its pipes are drained while it runs. A child that
    // writes more than the pipe holds blocks on the write and never ends,
    // and a run with no wall that read the pipes only after the end would
    // wait for a child that waits for it.
    let Some(the_seconds) = the_seconds else {
        return match child.wait_with_output() {
            Ok(answer) => {
                let mut output = String::from_utf8_lossy(&answer.stdout).into_owned();
                let errors = String::from_utf8_lossy(&answer.stderr);
                if !errors.is_empty() {
                    output.push_str(&errors);
                }
                TheAnswer {
                    output,
                    code: answer.status.code(),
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
    let out_thread = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = out.read_to_string(&mut buf);
            buf
        })
    });
    let err_thread = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = err.read_to_string(&mut buf);
            buf
        })
    });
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
                if let Some(t) = out_thread {
                    let _ = t.join();
                }
                if let Some(t) = err_thread {
                    let _ = t.join();
                }
                return TheAnswer {
                    failure: Some(format!("the v1 was not waited for: {e}")),
                    ..TheAnswer::default()
                };
            }
        }
    }
    let mut output = out_thread
        .and_then(|t| t.join().ok())
        .unwrap_or_default();
    let errors = err_thread
        .and_then(|t| t.join().ok())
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

    let mut req_args = Object::new(256);
    req_args.text("source", source);
    req_args.text("interpreter", interpreter);
    if !args.is_empty() {
        req_args.texts("args", args);
    }
    if let Some(secs) = the_seconds {
        req_args.number("timeout_ms", (secs.max(1) * 1000) as i64);
    }

    let req1 = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-03-26","capabilities":{{}},"clientInfo":{{"name":"ahk","version":"{}"}}}}}}"#,
        env!("CARGO_PKG_VERSION")
    );
    let mut call_params = Object::new(256);
    call_params.text("name", "run");
    call_params.field("arguments", |s| s.push_str(&req_args.finish()));
    let req2 = format!(
        r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{}}}"#,
        call_params.finish()
    );

    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{req1}");
        let _ = writeln!(stdin, "{req2}");
        let _ = stdin.flush();
    }

    let mut response_json: Option<String> = None;
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(parsed) = ahk::json::read(trimmed)
                && parsed.get("id").and_then(|v| v.as_i64()) == Some(2)
            {
                if let Some(text) = parsed
                    .get("result")
                    .and_then(|r| r.get("content"))
                    .and_then(|c| c.at(0))
                    .and_then(|item| item.field_text("text"))
                {
                    response_json = Some(text.to_string());
                } else if let Some(err_msg) = parsed
                    .get("error")
                    .and_then(|e| e.field_text("message"))
                {
                    let _ = child.wait();
                    return TheAnswer {
                        failure: Some(err_msg.to_string()),
                        ..TheAnswer::default()
                    };
                }
                break;
            }
        }
    }
    let _ = child.wait();

    let Some(payload) = response_json else {
        return TheAnswer {
            failure: Some("the reference MCP hub did not return a run reply".to_string()),
            ..TheAnswer::default()
        };
    };
    let Ok(doc) = ahk::json::read(&payload) else {
        return TheAnswer {
            failure: Some("invalid JSON from reference MCP hub".to_string()),
            ..TheAnswer::default()
        };
    };

    if doc.get("started").and_then(|v| v.as_bool()) == Some(false) {
        let msg = doc
            .field_text("error")
            .unwrap_or("reference MCP interpreter failed to start")
            .to_string();
        return TheAnswer {
            failure: Some(msg),
            ..TheAnswer::default()
        };
    }

    let output = doc.field_text("output").unwrap_or("").to_string();
    let code = doc
        .get("code")
        .or_else(|| doc.get("exitCode"))
        .and_then(|v| v.as_i64())
        .map(|n| n as i32);
    let hung = doc.get("hung").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut errors = Vec::new();
    if let Some(arr) = doc.get("errors") {
        for item in arr.array() {
            if let Some(s) = item.as_str()
                && !s.is_empty()
            {
                errors.push(s.to_string());
            }
        }
    }
    if errors.is_empty()
        && doc.get("ok").and_then(|v| v.as_bool()) == Some(false)
        && let Some(err) = doc.field_text("error")
        && !err.is_empty()
    {
        errors.push(err.to_string());
    }

    TheAnswer {
        output,
        code,
        hung,
        failure: None,
        errors,
    }
}
