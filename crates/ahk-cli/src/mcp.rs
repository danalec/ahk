// SPDX-License-Identifier: AGPL-3.0-only
//! The MCP server: a Model Context Protocol server for debugging AHK
//! development, over JSON-RPC 2.0 on stdio (one JSON object per line),
//! the same framing as the rgx MCP. It exposes the tree's own answers so
//! a client (an editor, an agent) can read the errors of a script without
//! a shell:
//!
//! * `check`  — parse a script and report the load error (line/column/message).
//! * `run`    — run a script and report the whole report (output/steps/error).
//! * `surface`— the summary of the names of a dialect, and the state of one
//!   name of it.
//! * `v1`     — what the binary of the AutoHotkey v1 says about a script.
//! * `diff`   — the answer of the tree and the answer of the v1, side by side.
//!
//! The request is read with the tanukijson on-demand parser; the
//! answer is written with the tree's own JSON writer, so a client reads
//! the same report the runner writes.
//!
//! WHY the server answers what the runner answers: the load of a script
//! lives in `ahk_cli::load`, and the MCP loads a script with the same
//! code as the runner -- the same includes, the same modules, the same
//! libraries and the same dialect. A script that the runner runs is a
//! script that the MCP runs.
//!
//! **The posture of the machine is the server's, and never the call's.**
//! A script is sent as `source`, and nothing else: the server does not
//! read a file of the machine for a client, and it does not take the
//! flag of the dialogs or the budget of a run from a call. A client that
//! could turn the dialogs off could put a modal box on the desktop of
//! the machine and leave a run waiting for a click; a client that could
//! name the budget could hold the server. The two are read once, from
//! the environment of the server (`AHK_MCP_DIALOGS` and
//! `AHK_MCP_TIMEOUT`), and a call that carries one of the three
//! parameters that were taken away is refused.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use ahk::dialect::{self, Dialect};
use ahk::json::Object;
use ahk::runtime::Runtime;
use ahk::surface;
use crate::includes::{self, IncludePolicy};
use crate::load;
use crate::report;
use crate::run;
use crate::sandbox;
use tanukijson::{JsonWriter, KeyChoker, LazyOndemand, ParserScratch};

thread_local! {
    static MCP_SCRATCH: RefCell<ParserScratch> = RefCell::new(ParserScratch::with_capacity(4096));
}

fn take_mcp_scratch() -> ParserScratch {
    MCP_SCRATCH.with(|cell| core::mem::take(&mut *cell.borrow_mut()))
}

fn restore_mcp_scratch(scratch: ParserScratch) {
    MCP_SCRATCH.with(|cell| {
        *cell.borrow_mut() = scratch;
    });
}

fn root_choker() -> &'static KeyChoker {
    static CHOKER: OnceLock<KeyChoker> = OnceLock::new();
    CHOKER.get_or_init(|| KeyChoker::new(&["method", "id", "params"]))
}

fn params_choker() -> &'static KeyChoker {
    static CHOKER: OnceLock<KeyChoker> = OnceLock::new();
    CHOKER.get_or_init(|| KeyChoker::new(&["name", "protocolVersion", "uri", "arguments"]))
}

/// The protocol version this server speaks when the client asks for one it
/// does not have.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// The protocol versions this server answers to.
///
/// The client names the version it wants, and the server answers with the
/// same one when it is in this list and with its own otherwise: the spec
/// asks for the server's version when it cannot honour the request, and
/// a server that answered with a version the client never asked for
/// would be claiming to speak something it does not.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// JSON-RPC: the request was not valid JSON.
const PARSE_ERROR: i32 = -32700;

/// JSON-RPC: the request was valid JSON but not a valid request object.
const INVALID_REQUEST: i32 = -32600;

/// JSON-RPC: the method is not one this server implements.
const METHOD_NOT_FOUND: i32 = -32601;

/// JSON-RPC: the method's parameters were not acceptable.
const INVALID_PARAMS: i32 = -32602;

/// The seconds a run may take when the environment of the server names no
/// budget of its own.
const DEFAULT_TIMEOUT: u64 = 10;

/// Default inline output ceiling (16 KiB) before spilling to `ArtifactStore`.
pub const DEFAULT_MAX_INLINE_BYTES: usize = 16_384;

/// Hard cap (256 KiB) even when `inline: true` is passed by a client.
pub const MAX_HARD_INLINE_BYTES: usize = 256 * 1024;

/// Default LRU capacity (32 MiB) for spilled MCP artifacts in memory.
pub const DEFAULT_MAX_ARTIFACT_BYTES: usize = 32 * 1024 * 1024;

/// Line truncation limit for artifact previews and `artifact_query` slice/search.
pub const DEFAULT_MAX_LINE_CHARS: usize = 512;

const GUIDE_RESOURCE_URI: &str = "ahk://guide/optimal-usage";
const POLICY_RESOURCE_URI: &str = "ahk://security/policy";

/// Serve the MCP on stdio until the input ends.
pub fn serve() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = std::io::BufReader::new(stdin.lock());
    let mut out = stdout.lock();
    let max_bytes = sandbox::max_line_bytes_of_env();
    let mut line = Vec::new();
    loop {
        match sandbox::read_line_bytes_bounded(&mut reader, max_bytes, &mut line) {
            Ok(false) => break,
            Ok(true) => {}
            Err(reason) => {
                if reason.contains("maximum frame size") || reason.contains("UTF-8") {
                    let _ = writeln!(out, "{}", error("null", INVALID_REQUEST, &reason));
                    let _ = out.flush();
                    continue;
                }
                break;
            }
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        if let Some(answer) = handle_line_bytes(&line) {
            let _ = writeln!(out, "{answer}");
            let _ = out.flush();
        }
    }
}

/// One request, one answer (notifications get no answer).
///
/// WHY it is public: the server on a socket (`serve.rs`) speaks the very
/// same protocol, and it answers a line with this function. The protocol
/// of the two is the protocol of one implementation, and a copy of it
/// would drift.
pub fn handle_line(line: &str) -> Option<String> {
    handle_line_bytes(line.as_bytes())
}

/// Byte-slice entrypoint using tanukijson 0.8.0 fused SIMD Stage-1 UTF-8 validation.
pub fn handle_line_bytes(line: &[u8]) -> Option<String> {
    let mut scratch = take_mcp_scratch();
    let mut od = match LazyOndemand::from_bytes_scratch(line, &mut scratch) {
        Ok(od) => od,
        // A line that is not JSON is a parse error, and the client is told
        // so: a client that waits for an answer that never comes is a
        // client that hangs.
        Err(err) => {
            restore_mcp_scratch(scratch);
            if err.message.contains("UTF-8") {
                return Some(error("null", INVALID_REQUEST, "invalid UTF-8 line"));
            }
            return Some(error("null", PARSE_ERROR, "Parse error"));
        }
    };
    let root = match od.root() {
        Ok(root) => root,
        Err(_) => {
            od.into_scratch(&mut scratch);
            restore_mcp_scratch(scratch);
            return Some(error("null", PARSE_ERROR, "Parse error"));
        }
    };
    if line.trim_ascii_start().first() != Some(&b'{') {
        let valid = root.skip().and_then(|_| od.finish()).is_ok();
        od.into_scratch(&mut scratch);
        restore_mcp_scratch(scratch);
        return if valid {
            Some(error("null", INVALID_REQUEST, "Invalid request"))
        } else {
            Some(error("null", PARSE_ERROR, "Parse error"))
        };
    }
    let mut method = String::new();
    let mut id = String::from("null");
    let mut has_id = false;
    let mut name = String::new();
    // The source of the script: `None` when the client did not send it, and
    // `Some` when it did. The empty text is a script that is there and does
    // nothing, and it is not the same as a script that was not sent at all.
    let mut source: Option<String> = None;
    let mut dialect_name = String::new();
    // The parameters that were taken away from a call: the file of the
    // script, the flag of the dialogs and the budget of the run. A call
    // that carries one of them is refused, and the refusal names it: a
    // client that were answered with a run that is not the one it asked
    // for would not know that it got one.
    let mut taken_away: Vec<&'static str> = Vec::new();
    // The path of the file the script lives in, when the call carries one:
    // the text of the script is the `source`, and the path names the place
    // of it for the includes and the `A_LineFile`.
    let mut script_path_arg: Option<String> = None;
    // The arguments of the script (`A_Args`): what the caller gives to the
    // script, and never to the server. `None` when the call carries none,
    // and `Some` when it does -- a call that carries `args` at all is the
    // caller's run, and the automatic parameters are not applied to it.
    let mut script_args: Option<Vec<String>> = None;
    // Whether the `args` of the call were an array of strings.
    let mut the_args_are_strings = true;
    // The name of the surface that the client asks about.
    let mut surface_name = String::new();
    // Optional per-run structured trace & capacity.
    let mut trace = false;
    let mut trace_capacity: Option<usize> = None;
    // Inline spill bypass, `artifact_query` arguments, `resources/read` URI,
    // and `prompts/get` string arguments.
    let mut inline = false;
    let mut artifact_id: Option<String> = None;
    let mut artifact_mode: Option<String> = None;
    let mut artifact_query: Option<String> = None;
    let mut artifact_regex = false;
    let mut artifact_case_insensitive = false;
    let mut artifact_offset: Option<usize> = None;
    let mut artifact_limit: Option<usize> = None;
    let mut resource_uri = String::new();
    let mut prompt_args: Vec<(String, String)> = Vec::new();
    // The protocol version the client speaks.
    let mut protocol_version = String::new();
    let read = root.object_entries_choked(root_choker(), |slot, _key, value| {
        match slot {
            0 => {
                if let Ok(Some(s)) = value.as_str() {
                    method = s.into_owned();
                }
            }
            1 => {
                if let Ok(raw) = value.raw() {
                    id = raw.to_string();
                    has_id = true;
                }
            }
            2 => {
                let _ = value.object_entries_choked(params_choker(), |pslot, _pkey, pvalue| {
                    match pslot {
                        0 => {
                            if let Ok(Some(s)) = pvalue.as_str() {
                                name = s.into_owned();
                            }
                        }
                        1 => {
                            if let Ok(Some(s)) = pvalue.as_str() {
                                protocol_version = s.into_owned();
                            }
                        }
                        2 => {
                            if let Ok(Some(s)) = pvalue.as_str() {
                                resource_uri = s.into_owned();
                            }
                        }
                        3 => {
                            let _ = pvalue.object_entries(|key, value| {
                                match key.as_ref() {
                                "source" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("source".to_string(), owned.clone()));
                                        }
                                        source = Some(owned);
                                    }
                                }
                                // The parameters that were taken away are
                                // recorded whatever they hold, so that a
                                // call that sends one is refused and never
                                // answered with a run that ignores it.
                                // The `path` is no longer one of them: the
                                // text of a script is still the `source`,
                                // and the `path` only names the place of
                                // it, for the includes and the
                                // `A_LineFile`.
                                "path" => {
                                    if let Ok(Some(p)) = value.as_str() {
                                        script_path_arg = Some(p.into_owned());
                                    }
                                }
                                "auto_ok" => taken_away.push("auto_ok"),
                                "timeout" => taken_away.push("timeout"),
                                "dialect" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("dialect".to_string(), owned.clone()));
                                        }
                                        dialect_name = owned;
                                    }
                                }
                                "args" => {
                                    // The arguments of the script are an array of
                                    // strings, and nothing else: a call that sends
                                    // something else is refused below, and it is
                                    // not read as "the script has no arguments".
                                    let mut wrong = false;
                                    let mut texts = Vec::new();
                                    let read = value.array_items(|_, item| {
                                        match item.as_str() {
                                            Ok(Some(text)) => texts.push(text.into_owned()),
                                            _ => wrong = true,
                                        }
                                        Ok(true)
                                    });
                                    if read.is_err() || wrong {
                                        the_args_are_strings = false;
                                    } else {
                                        script_args = Some(texts);
                                    }
                                }
                                "name" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("name".to_string(), owned.clone()));
                                        }
                                        surface_name = owned;
                                    }
                                }
                                "trace" => {
                                    if let Ok(Some(b)) = value.as_bool() {
                                        trace = b;
                                    }
                                }
                                "trace_capacity" => {
                                    if let Ok(Some(n)) = value.as_u64()
                                        && n > 0
                                    {
                                        trace_capacity = Some(n as usize);
                                    }
                                }
                                "inline" => {
                                    if let Ok(Some(b)) = value.as_bool() {
                                        inline = b;
                                    }
                                }
                                "id" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("id".to_string(), owned.clone()));
                                        }
                                        artifact_id = Some(owned);
                                    }
                                }
                                "mode" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("mode".to_string(), owned.clone()));
                                        }
                                        artifact_mode = Some(owned);
                                    }
                                }
                                "query" => {
                                    if let Ok(Some(s)) = value.as_str() {
                                        let owned = s.into_owned();
                                        if method.is_empty() || method == "prompts/get" {
                                            prompt_args.push(("query".to_string(), owned.clone()));
                                        }
                                        artifact_query = Some(owned);
                                    }
                                }
                                "regex" => {
                                    if let Ok(Some(b)) = value.as_bool() {
                                        artifact_regex = b;
                                    }
                                }
                                "case_insensitive" => {
                                    if let Ok(Some(b)) = value.as_bool() {
                                        artifact_case_insensitive = b;
                                    }
                                }
                                "offset" => {
                                    if let Ok(Some(n)) = value.as_u64() {
                                        artifact_offset = Some(n as usize);
                                    }
                                }
                                "limit" => {
                                    if let Ok(Some(n)) = value.as_u64() {
                                        artifact_limit = Some(n as usize);
                                    }
                                }
                                other => {
                                    if (method.is_empty() || method == "prompts/get")
                                        && let Ok(Some(s)) = value.as_str()
                                    {
                                        prompt_args.push((other.to_string(), s.into_owned()));
                                    }
                                }
                                }
                                Ok(true)
                            });
                        }
                        _ => {}
                    }
                    Ok(true)
                });
            }
            _ => {}
        }
        Ok(true)
    });
    let finished = od.finish();
    od.into_scratch(&mut scratch);
    restore_mcp_scratch(scratch);
    if read.is_err() || finished.is_err() {
        // Malformed JSON object or trailing bytes after JSON root.
        return Some(error("null", PARSE_ERROR, "Parse error"));
    }
    if !has_id {
        return None; // a notification
    }
    if method.is_empty() {
        return Some(error(&id, INVALID_REQUEST, "Invalid request"));
    }
    let body = match method.as_str() {
        "initialize" => initialize_result(&protocol_version),
        "ping" => Object::new(4).finish(),
        "tools/list" => tools_json(),
        "prompts/list" => prompts_json(),
        "prompts/get" => {
            if name.trim().is_empty() {
                return Some(error(&id, INVALID_PARAMS, "prompts/get requires 'name'"));
            }
            match prompt_get_json(&name, &prompt_args) {
                Ok(body) => body,
                Err(reason) => return Some(error(&id, INVALID_PARAMS, &reason)),
            }
        }
        "resources/list" => resources_json(),
        "resources/read" => {
            if resource_uri.trim().is_empty() {
                return Some(error(&id, INVALID_PARAMS, "resources/read requires 'uri'"));
            }
            match resource_read_json(&resource_uri) {
                Ok(body) => body,
                Err(reason) => return Some(error(&id, INVALID_PARAMS, &reason)),
            }
        }
        "tools/call" => {
            if name.is_empty() {
                return Some(error(&id, INVALID_PARAMS, "Invalid params"));
            }
            // A parameter that was taken away is refused before anything
            // is read or run: the answer is the refusal, and never a run
            // that was made with a posture the client did not ask for.
            if !taken_away.is_empty() {
                return Some(error(
                    &id,
                    INVALID_PARAMS,
                    &the_reason_of_the_taken_away(&taken_away),
                ));
            }
            // The dialect the client named: a dialect this tree does not
            // speak is a refusal, and not a default -- a client that asked
            // for a dialect and got the v2 would not know that it got
            // the v2.
            let asked = match the_dialect(&dialect_name) {
                Ok(dialect) => dialect,
                Err(reason) => return Some(error(&id, INVALID_PARAMS, &reason)),
            };
            if !the_args_are_strings {
                return Some(error(
                    &id,
                    INVALID_PARAMS,
                    "the `args` of a call are an array of strings: the arguments of the script",
                ));
            }
            let request = TheRequest {
                source,
                path: script_path_arg,
                asked,
                surface_name,
                args: script_args,
                trace,
                trace_capacity,
                inline,
                artifact_id,
                artifact_mode,
                artifact_query,
                artifact_regex,
                artifact_case_insensitive,
                artifact_offset,
                artifact_limit,
            };
            match tool_call(&name, &request) {
                Ok((answer, is_error)) => the_tool_result(&answer, is_error),
                Err(TheRefusal::TheParameters(reason)) => {
                    return Some(error(&id, INVALID_PARAMS, &reason));
                }
                Err(TheRefusal::TheServer(reason)) => {
                    the_tool_result(&the_failure_of_the_server(&reason), true)
                }
            }
        }
        _ => return Some(error(&id, METHOD_NOT_FOUND, "Method not found")),
    };
    Some(result(&id, &body))
}

/// The answer of a successful call.
fn result(id: &str, body: &str) -> String {
    JsonWriter::build(|w| {
        w.object(|w| {
            w.field_str("jsonrpc", "2.0")
                .field_raw("id", id)
                .field_raw("result", body);
        });
    })
}

/// The answer of a call that the server refuses.
fn error(id: &str, code: i32, message: &str) -> String {
    JsonWriter::build(|w| {
        w.object(|w| {
            w.field_str("jsonrpc", "2.0")
                .field_raw("id", id)
                .field_object("error", |w| {
                    w.field_i64("code", code as i64).field_str("message", message);
                });
        });
    })
}

/// Why a call that carries a parameter that was taken away is refused.
///
/// The three parameters were the file of the script, the flag of the
/// dialogs and the budget of the run. The refusal names them, so that a
/// client that was written against the old schema reads what to do
/// instead of hanging on an answer that never comes.
fn the_reason_of_the_taken_away(names: &[&str]) -> String {
    format!(
        "the server does not take {}: a script is sent as `source`, and the dialogs and the budget of a run are the posture of the server (AHK_MCP_DIALOGS and AHK_MCP_TIMEOUT)",
        names.join(", ")
    )
}

/// The answer of a tool: the text of it, the same answer as data, and
/// whether it is the error of the tool.
///
/// WHY the answer is twice: the text is what the model reads, and the
/// structured content is what the client reads -- an editor that shows
/// the line of a refusal does not have to read the text and parse it.
fn the_tool_result(answer: &str, is_error: bool) -> String {
    JsonWriter::build(|w| {
        w.object(|w| {
            w.field_array("content", |w| {
                w.object(|w| {
                    w.field_str("type", "text").field_str("text", answer);
                });
            });
            if answer.starts_with('{') {
                w.field_raw("structuredContent", answer);
            }
            w.field_bool("isError", is_error);
        });
    })
}

/// The `initialize` result.
///
/// The version of the client is echoed when this server speaks it, and the
/// version of the server is sent otherwise.
fn initialize_result(requested: &str) -> String {
    let version = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        PROTOCOL_VERSION
    };
    JsonWriter::build(|w| {
        w.object(|w| {
            w.field_str("protocolVersion", version)
                .field_raw("capabilities", r#"{"tools":{},"prompts":{},"resources":{}}"#)
                .field_object("serverInfo", |w| {
                    w.field_str("name", "ahk")
                        .field_str("version", env!("CARGO_PKG_VERSION"));
                })
                .field_str(
                    "instructions",
                    "Optimal AutoHotkey MCP workflow:\n\
                     1. Syntax/load check first: call `check(source, dialect?)` to validate syntax and `#Requires` before executing.\n\
                     2. Verify dialect APIs: call `surface(dialect?, name?)` to inspect built-ins and methods (e.g. `Array.Push`, `StrLen`) without guessing.\n\
                     3. Execute & trace: call `run(source, dialect?, args?, trace?, trace_capacity?)` for structured steps/output/variables (set `trace: true` only when diagnosing line/call/DllCall hotspots).\n\
                     4. Compare dialects: call `diff(source, dialect?, args?)` or `v1(source, args?)` to diff against official reference runtimes.\n\
                     5. Spilled outputs (`art-XXXX`): responses exceeding the inline budget spill automatically into `ArtifactStore` — inspect surgically with `artifact_query(id, mode='list'|'stats'|'slice'|'search')` instead of re-running with `inline: true`.\n\
                     6. Security 3-Lite boundaries: scripts arrive strictly via `source` (`path`, `auto_ok`, `timeout` are refused); dialogs, timeouts, `#Include` confinement, and RAM limits come from server posture. Read `ahk://guide/optimal-usage` and `ahk://security/policy` for full playbooks and live limits.",
                );
        });
    })
}

/// One argument of a tool.
struct TheArgument {
    /// The name of the argument.
    name: &'static str,
    /// The kind of it: `string`, `boolean`, `number` or `array`.
    kind: &'static str,
    /// What it is for.
    description: &'static str,
    /// The kind of the items, when the argument is an array, and empty
    /// when it is not one.
    items: &'static str,
}

/// The source of the script.
const SOURCE: TheArgument = TheArgument {
    name: "source",
    kind: "string",
    description: "the AHK source of the script: the only way a call brings a script",
    items: "",
};

/// The path of the file the script lives in: the text of the script is
/// still the `source`, and the path names the place of it, so the includes
/// resolve beside the file and `A_LineFile` answers the path.
const PATH: TheArgument = TheArgument {
    name: "path",
    kind: "string",
    description: "the path of the file the script lives in: the includes resolve beside it and A_LineFile answers it",
    items: "",
};

/// The dialect of the script.
const DIALECT: TheArgument = TheArgument {
    name: "dialect",
    kind: "string",
    description: "v1 | v2 | v2.1 | ks | ks20 | h1 | h2 | au3 (autoit; auto for .au3; otherwise #Requires or v2)",
    items: "",
};

/// The arguments of the script.
const ARGS: TheArgument = TheArgument {
    name: "args",
    kind: "array",
    description: "the arguments of the script (A_Args)",
    items: "string",
};

/// The name of the surface.
const THE_NAME: TheArgument = TheArgument {
    name: "name",
    kind: "string",
    description: "the name of the surface: `Array.Push` for a method, `StrLen` for a function",
    items: "",
};

const TRACE: TheArgument = TheArgument {
    name: "trace",
    kind: "boolean",
    description: "record structured line, call-edge, throw, and DllCall events plus profiler hotspots",
    items: "",
};

const TRACE_CAPACITY: TheArgument = TheArgument {
    name: "trace_capacity",
    kind: "number",
    description: "maximum trace events kept per run (default 65536)",
    items: "",
};

const INLINE: TheArgument = TheArgument {
    name: "inline",
    kind: "boolean",
    description: "bypass artifact spilling up to 256 KiB when true (default false)",
    items: "",
};

const ARTIFACT_ID: TheArgument = TheArgument {
    name: "id",
    kind: "string",
    description: "artifact ID such as 'art-0001' (omit when mode='list')",
    items: "",
};

const ARTIFACT_MODE: TheArgument = TheArgument {
    name: "mode",
    kind: "string",
    description: "inspection mode: 'list', 'stats' (default with id), 'slice', or 'search'",
    items: "",
};

const ARTIFACT_QUERY: TheArgument = TheArgument {
    name: "query",
    kind: "string",
    description: "substring or regex pattern when mode='search'",
    items: "",
};

const ARTIFACT_REGEX: TheArgument = TheArgument {
    name: "regex",
    kind: "boolean",
    description: "treat query as an AHK regex when mode='search' (default false)",
    items: "",
};

const ARTIFACT_CASE_INSENSITIVE: TheArgument = TheArgument {
    name: "case_insensitive",
    kind: "boolean",
    description: "case-insensitive matching when mode='search' (default false)",
    items: "",
};

const ARTIFACT_OFFSET: TheArgument = TheArgument {
    name: "offset",
    kind: "integer",
    description: "0-based line offset for mode='slice' (default 0)",
    items: "",
};

const ARTIFACT_LIMIT: TheArgument = TheArgument {
    name: "limit",
    kind: "integer",
    description: "maximum lines to return for mode='slice' (default 50, max 200)",
    items: "",
};

/// One tool of the server.
struct TheTool {
    /// The name of it.
    name: &'static str,
    /// What it does.
    description: &'static str,
    /// The arguments every call of it takes.
    arguments: &'static [TheArgument],
    /// Whether the tool wants a script: `source` is required then, and
    /// the schema says so.
    wants_a_script: bool,
}

/// The tools of the server.
///
/// WHY the schema of each tool is its own: a client that validates the
/// arguments of a call against the schema refuses a call of `surface` that
/// carries no `source` when the schema says that the `source` is
/// required -- and the `surface` does not want a source at all.
///
/// WHY one shape for every call: the posture of the machine is the
/// server's, so a call has nothing to choose and there is nothing to
/// keep out of the offer of a call that gives the script arguments of
/// its own.
const THE_TOOLS: &[TheTool] = &[
    TheTool {
        name: "check",
        description: "Parse an AHK script and report the load error (line, column, message), or ok.",
        arguments: &[SOURCE, PATH, DIALECT],
        wants_a_script: true,
    },
    TheTool {
        name: "symbols",
        description: "Parse an AHK script and return its scope-aware symbols (functions, classes, methods, properties, fields, accessors, hotkeys, labels) with name, kind, line, container, scope and static flags. Walked from the real AST, not line regexes.",
        arguments: &[SOURCE, PATH, DIALECT],
        wants_a_script: true,
    },
    TheTool {
        name: "run",
        description: "Run an AHK script and report the whole report: output, steps, error. Oversized outputs spill to ArtifactStore (`art-XXXX`).",
        arguments: &[SOURCE, PATH, DIALECT, ARGS, TRACE, TRACE_CAPACITY, INLINE],
        wants_a_script: true,
    },
    TheTool {
        name: "surface",
        description: "The summary of the names of a dialect, and the state of one name of it.",
        arguments: &[DIALECT, THE_NAME, INLINE],
        wants_a_script: false,
    },
    TheTool {
        name: "v1",
        description: "Run the script under the binary of the AutoHotkey v1 (the reference of the tree) and report what it said: the output, the errors and the code of the end.",
        arguments: &[SOURCE, PATH, ARGS, INLINE],
        wants_a_script: true,
    },
    TheTool {
        name: "diff",
        description: "Run the script under the tree and under the binary of the AutoHotkey v1 and report the two answers side by side: the error of each one.",
        arguments: &[SOURCE, PATH, DIALECT, ARGS, INLINE],
        wants_a_script: true,
    },
    TheTool {
        name: "artifact_query",
        description: "Inspect a large MCP output spilled as `art-XXXX`: list stored artifacts (`mode=\"list\"`), view byte/line stats (`mode=\"stats\"`), page lines (`mode=\"slice\"`), or search inside an artifact (`mode=\"search\"`).",
        arguments: &[
            ARTIFACT_ID,
            ARTIFACT_MODE,
            ARTIFACT_QUERY,
            ARTIFACT_REGEX,
            ARTIFACT_CASE_INSENSITIVE,
            ARTIFACT_OFFSET,
            ARTIFACT_LIMIT,
        ],
        wants_a_script: false,
    },
];

/// Stream the JSON Schema object for one tool directly into `JsonWriter`.
fn write_schema_of(w: &mut JsonWriter<'_>, tool: &TheTool) {
    w.object(|w| {
        w.field_str("type", "object").field_object("properties", |w| {
            for argument in tool.arguments {
                w.key(argument.name).object(|w| {
                    w.field_str("type", argument.kind);
                    if !argument.items.is_empty() {
                        w.field_object("items", |w| {
                            w.field_str("type", argument.items);
                        });
                    }
                    w.field_str("description", argument.description);
                });
            }
        });
        if tool.wants_a_script {
            // The source is required, and the schema says so: a client that
            // validates the arguments of the call knows that a script is
            // coming, and that nothing else brings one.
            w.field_raw("required", r#"["source"]"#);
        }
    });
}

#[cfg(test)]
fn the_schema_of(tool: &TheTool) -> String {
    JsonWriter::build(|w| write_schema_of(w, tool))
}

/// The list of the tools of the server.
fn tools_json() -> String {
    JsonWriter::build(|w| {
        w.object(|w| {
            w.field_array("tools", |w| {
                for tool in THE_TOOLS {
                    w.object(|w| {
                        w.field_str("name", tool.name)
                            .field_str("description", tool.description)
                            .key("inputSchema");
                        write_schema_of(w, tool);
                        // The answer of every tool is an object of the tree.
                        w.field_raw("outputSchema", r#"{"type":"object"}"#);
                    });
                }
            });
        });
    })
}

/// The request of a tool, with the arguments of it.
#[derive(Default)]
struct TheRequest {
    /// The source of the script, when the client sent one.
    source: Option<String>,
    /// The path of the file the script lives in, when the client sent one.
    /// The text of the script is still the `source`: the path only names
    /// the place of it, so the includes resolve beside the file and
    /// `A_LineFile` answers the path.
    path: Option<String>,
    /// The dialect the client named, and `None` when it named none.
    asked: Option<&'static dyn Dialect>,
    /// The name of the surface the client asks about.
    surface_name: String,
    /// The arguments of the script (`A_Args`): what the caller gives to the
    /// script, and never to the server. `None` when the call carries none.
    args: Option<Vec<String>>,
    /// Whether structured in-memory tracing and profiling is enabled for `run`.
    trace: bool,
    /// Optional ring buffer capacity override when `trace` is true.
    trace_capacity: Option<usize>,
    /// Bypass `ArtifactStore` spilling up to `MAX_HARD_INLINE_BYTES`.
    inline: bool,
    /// Target artifact ID for `artifact_query`.
    artifact_id: Option<String>,
    /// Inspection mode for `artifact_query` (`list`, `stats`, `slice`, `search`).
    artifact_mode: Option<String>,
    /// Pattern for `artifact_query` with `mode="search"`.
    artifact_query: Option<String>,
    /// Use `ahk::regex::Regex` in `artifact_query` `mode="search"`.
    artifact_regex: bool,
    /// Case-insensitive matching in `artifact_query` `mode="search"`.
    artifact_case_insensitive: bool,
    /// 0-based starting line for `artifact_query` `mode="slice"`.
    artifact_offset: Option<usize>,
    /// Max lines to return for `artifact_query` `mode="slice"`.
    artifact_limit: Option<usize>,
}

impl TheRequest {
    /// The arguments of the script, as the run takes them.
    fn the_args(&self) -> Vec<String> {
        self.args.clone().unwrap_or_default()
    }
}

/// The posture of the server: whether the dialogs of the machine answer
/// themselves.
///
/// The posture is the server's and not the call's. A client that could
/// turn the dialogs off could put a modal box on the desktop of the
/// machine and leave a run waiting for a click; the flag is read once,
/// when the server first needs it, and never again -- a script that runs
/// inside the server can change its own environment (`EnvSet`), and a
/// posture that were read during a run would be the posture of the script.
///
/// `wait` asks for the real dialogs. Anything else, and a variable that is
/// not there, keeps the dialogs answering themselves: a value that is not
/// understood must never open a window on the desktop.
fn the_posture_of(value: Option<&str>) -> bool {
    !value
        .map(str::trim)
        .is_some_and(|value| value.eq_ignore_ascii_case("wait"))
}

/// The posture of the server, read once.
fn the_dialogs_of_the_server() -> bool {
    static THE_POSTURE: OnceLock<bool> = OnceLock::new();
    *THE_POSTURE.get_or_init(|| the_posture_of(std::env::var("AHK_MCP_DIALOGS").ok().as_deref()))
}

/// The budget of a run, in seconds: the server's, and not the call's.
///
/// A budget of zero is a run that has none, the way the `--timeout=0` of
/// the runner is. A value that is not a number is the budget of the server,
/// the same way a posture that is not understood keeps the dialogs
/// answering themselves.
fn the_seconds_of(value: Option<&str>) -> u64 {
    value
        .map(str::trim)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_TIMEOUT)
}

fn env_is_truthy(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| {
        let t = v.trim();
        t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
    })
}

/// The policy of the includes for one call.
///
/// The default of the server confines the includes to the working
/// directory. A call that names the file of the script (`path`) widens
/// the root to the directory of that file: the caller pointed at the
/// file, and the includes of a script live beside it. A policy the
/// operator named in the environment (`AHK_MCP_NO_INCLUDE`,
/// `AHK_MCP_ALLOW_ANY_INCLUDE`, `AHK_MCP_INCLUDE_ROOT`) is never widened
/// by a call.
fn the_include_policy_for_request(request: &TheRequest) -> IncludePolicy {
    let policy = the_include_policy_of_the_server();
    if matches!(policy, IncludePolicy::ConfineTo(_))
        && let Some(path) = &request.path
        && let Some(parent) = PathBuf::from(path).parent()
    {
        return IncludePolicy::ConfineTo(parent.to_path_buf());
    }
    policy
}

fn the_include_policy_of_the_server() -> IncludePolicy {
    static THE_INC_POLICY: OnceLock<IncludePolicy> = OnceLock::new();
    THE_INC_POLICY
        .get_or_init(|| {
            if env_is_truthy("AHK_MCP_NO_INCLUDE") {
                return IncludePolicy::DenyAll;
            }
            if env_is_truthy("AHK_MCP_ALLOW_ANY_INCLUDE") {
                return IncludePolicy::AllowAll;
            }
            if let Ok(root) = std::env::var("AHK_MCP_INCLUDE_ROOT")
                && !root.trim().is_empty()
            {
                return IncludePolicy::ConfineTo(PathBuf::from(root.trim()));
            }
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            IncludePolicy::ConfineTo(cwd)
        })
        .clone()
}

fn the_isolation_of_the_server() -> bool {
    static THE_ISOLATE: OnceLock<bool> = OnceLock::new();
    *THE_ISOLATE.get_or_init(|| env_is_truthy("AHK_MCP_ISOLATE"))
}

fn the_memory_limit_of_the_server() -> &'static str {
    static THE_MEM: OnceLock<String> = OnceLock::new();
    THE_MEM.get_or_init(|| {
        std::env::var("AHK_MCP_MEM_LIMIT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "auto".to_string())
    })
}

/// The budget of a run, read once.
fn the_seconds_of_the_server() -> u64 {
    static THE_SECONDS: OnceLock<u64> = OnceLock::new();
    *THE_SECONDS.get_or_init(|| the_seconds_of(std::env::var("AHK_MCP_TIMEOUT").ok().as_deref()))
}

/// What went wrong with a call of a tool.
enum TheRefusal {
    /// The arguments of the call were not acceptable.
    TheParameters(String),
    /// The server could not do the work of the call.
    TheServer(String),
}

/// The dialect the client named.
///
/// WHY a refusal and not a default: a client that asks for a dialect this
/// tree does not speak would get the v2 and would not know that it got
/// the v2 -- and the answer about the wrong dialect is worse than no
/// answer at all.
fn the_dialect(name: &str) -> Result<Option<&'static dyn Dialect>, String> {
    let name = name.trim();
    if name.is_empty() {
        // No dialect was named: the script may name one in its
        // `#Requires`.
        return Ok(None);
    }
    let dialect = match name.to_lowercase().as_str() {
        "v1" => dialect::v1(),
        "v2" | "v2.0" => dialect::v2(),
        "v2.1" | "v2_1" => dialect::v2_1(),
        "ks" => dialect::ks(),
        "ks20" | "ks2.0" => dialect::ks_20(),
        // The two gates of the AHK_H: the v1 and the v2 with the
        // additions of the fork.
        "h1" => dialect::h1(),
        "h2" => dialect::h2(),
        "au3" | "autoit" => dialect::au3(),
        other => {
            return Err(format!(
                "the dialect {other} is not one this tree speaks: the tree speaks v1, v2, v2.1, ks, ks20, h1, h2 and au3."
            ));
        }
    };
    Ok(Some(dialect))
}

/// The name of a dialect, the way the client names it.
fn the_name_of(dialect: &'static dyn Dialect) -> &'static str {
    dialect.the_name_to_parse_again()
}

/// The turn of the server: one script at a time.
///
/// WHY: the modules of a script live in a registry of the process, and
/// the tree runs one script at a time. Two calls that run at the same
/// time would see the modules of each other.
fn the_turn_of_the_server() -> MutexGuard<'static, ()> {
    static THE_TURN: OnceLock<Mutex<()>> = OnceLock::new();
    THE_TURN
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn max_inline_bytes_of_env() -> usize {
    static MAX_INLINE: OnceLock<usize> = OnceLock::new();
    *MAX_INLINE.get_or_init(|| {
        std::env::var("AHK_MCP_MAX_INLINE_BYTES")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .map(|n| n.clamp(1024, MAX_HARD_INLINE_BYTES))
            .unwrap_or(DEFAULT_MAX_INLINE_BYTES)
    })
}

fn max_artifact_bytes_of_env() -> usize {
    static MAX_ARTIFACT: OnceLock<usize> = OnceLock::new();
    *MAX_ARTIFACT.get_or_init(|| {
        std::env::var("AHK_MCP_MAX_ARTIFACT_BYTES")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .map(|n| n.clamp(65_536, 256 * 1024 * 1024))
            .unwrap_or(DEFAULT_MAX_ARTIFACT_BYTES)
    })
}

fn spill_disabled_of_env() -> bool {
    static NO_SPILL: OnceLock<bool> = OnceLock::new();
    *NO_SPILL.get_or_init(|| env_is_truthy("AHK_MCP_NO_SPILL"))
}

struct ArtifactEntry {
    id: String,
    tool: String,
    content: String,
    line_count: usize,
    line_offsets: Vec<usize>,
}

const ARTIFACT_NIL: u32 = u32::MAX;

struct ArtifactNode {
    entry: ArtifactEntry,
    prev: u32,
    next: u32,
}

struct ArtifactStore {
    next_id: u64,
    nodes: Vec<Option<ArtifactNode>>,
    free: Vec<u32>,
    index: HashMap<String, u32>,
    head: u32,
    tail: u32,
    len: usize,
    total_bytes: usize,
    max_total_bytes: usize,
}

impl ArtifactStore {
    fn new(max_total_bytes: usize) -> Self {
        Self {
            next_id: 1,
            nodes: Vec::new(),
            free: Vec::new(),
            index: HashMap::new(),
            head: ARTIFACT_NIL,
            tail: ARTIFACT_NIL,
            len: 0,
            total_bytes: 0,
            max_total_bytes,
        }
    }

    fn unlink(&mut self, slot: u32) {
        let (prev, next) = {
            let node = self.nodes[slot as usize].as_ref().expect("live slot");
            (node.prev, node.next)
        };
        if prev != ARTIFACT_NIL {
            self.nodes[prev as usize].as_mut().expect("prev").next = next;
        } else {
            self.head = next;
        }
        if next != ARTIFACT_NIL {
            self.nodes[next as usize].as_mut().expect("next").prev = prev;
        } else {
            self.tail = prev;
        }
        let node = self.nodes[slot as usize].as_mut().expect("live slot");
        node.prev = ARTIFACT_NIL;
        node.next = ARTIFACT_NIL;
    }

    fn link_tail(&mut self, slot: u32) {
        let old_tail = self.tail;
        {
            let node = self.nodes[slot as usize].as_mut().expect("live slot");
            node.prev = old_tail;
            node.next = ARTIFACT_NIL;
        }
        if old_tail != ARTIFACT_NIL {
            self.nodes[old_tail as usize].as_mut().expect("tail").next = slot;
        } else {
            self.head = slot;
        }
        self.tail = slot;
    }

    fn pop_front(&mut self) -> Option<ArtifactEntry> {
        let slot = self.head;
        if slot == ARTIFACT_NIL {
            return None;
        }
        self.unlink(slot);
        let node = self.nodes[slot as usize].take()?;
        self.index.remove(&node.entry.id);
        self.free.push(slot);
        self.len -= 1;
        Some(node.entry)
    }

    fn insert(&mut self, tool: &str, content: String) -> (String, usize) {
        let id = format!("art-{:04}", self.next_id);
        self.next_id += 1;
        let line_offsets = if content.is_empty() {
            Vec::new()
        } else {
            let mut offsets = vec![0usize];
            for (i, b) in content.bytes().enumerate() {
                if b == b'\n' && i + 1 < content.len() {
                    offsets.push(i + 1);
                }
            }
            offsets
        };
        let line_count = line_offsets.len();
        let bytes = content.len();
        self.total_bytes += bytes;
        let node = ArtifactNode {
            entry: ArtifactEntry {
                id: id.clone(),
                tool: tool.to_string(),
                content,
                line_count,
                line_offsets,
            },
            prev: ARTIFACT_NIL,
            next: ARTIFACT_NIL,
        };
        let slot = if let Some(reused) = self.free.pop() {
            self.nodes[reused as usize] = Some(node);
            reused
        } else {
            let idx = self.nodes.len() as u32;
            self.nodes.push(Some(node));
            idx
        };
        self.index.insert(id.clone(), slot);
        self.link_tail(slot);
        self.len += 1;
        while self.total_bytes > self.max_total_bytes && self.len > 1 {
            if let Some(old) = self.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(old.content.len());
            }
        }
        (id, line_count)
    }

    fn get_mut(&mut self, id: &str) -> Option<&ArtifactEntry> {
        let slot = *self.index.get(id)?;
        if slot != self.tail {
            self.unlink(slot);
            self.link_tail(slot);
        }
        self.nodes[slot as usize].as_ref().map(|n| &n.entry)
    }

    fn len(&self) -> usize {
        self.len
    }

    fn iter(&self) -> ArtifactIter<'_> {
        ArtifactIter {
            store: self,
            cur: self.head,
        }
    }
}

struct ArtifactIter<'a> {
    store: &'a ArtifactStore,
    cur: u32,
}

impl<'a> Iterator for ArtifactIter<'a> {
    type Item = &'a ArtifactEntry;

    fn next(&mut self) -> Option<Self::Item> {
        if self.cur == ARTIFACT_NIL {
            return None;
        }
        let node = self.store.nodes[self.cur as usize].as_ref()?;
        self.cur = node.next;
        Some(&node.entry)
    }
}

fn artifact_store() -> &'static Mutex<ArtifactStore> {
    static ARTIFACT_STORE: OnceLock<Mutex<ArtifactStore>> = OnceLock::new();
    ARTIFACT_STORE.get_or_init(|| Mutex::new(ArtifactStore::new(max_artifact_bytes_of_env())))
}

fn truncate_chars(s: &str, max_chars: usize) -> std::borrow::Cow<'_, str> {
    if s.len() <= max_chars {
        return std::borrow::Cow::Borrowed(s);
    }
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => std::borrow::Cow::Owned(format!("{}...", &s[..idx])),
        None => std::borrow::Cow::Borrowed(s),
    }
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return true;
    }
    if hb.len() < nb.len() {
        return false;
    }
    let first = nb[0].to_ascii_lowercase();
    for i in 0..=(hb.len() - nb.len()) {
        if hb[i].to_ascii_lowercase() == first && hb[i..i + nb.len()].eq_ignore_ascii_case(nb) {
            return true;
        }
    }
    false
}

/// Format compact single-line JSON with 2-space indentation while preserving string literals verbatim.
fn pretty_format_json(compact: &str) -> String {
    let bytes = compact.as_bytes();
    let mut out = String::with_capacity(compact.len() + compact.len() / 8);
    let mut indent = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            let start = i;
            while i < bytes.len() {
                let c = bytes[i];
                if escaped {
                    escaped = false;
                    i += 1;
                } else if c == b'\\' {
                    escaped = true;
                    i += 1;
                } else if c == b'"' {
                    in_str = false;
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push_str(&compact[start..i]);
            continue;
        }
        match b {
            b'"' => {
                in_str = true;
                out.push('"');
                i += 1;
            }
            b'{' | b'[' => {
                let close = if b == b'{' { b'}' } else { b']' };
                if bytes.get(i + 1) == Some(&close) {
                    out.push(b as char);
                    out.push(close as char);
                    i += 2;
                    continue;
                }
                out.push(b as char);
                indent += 1;
                out.push('\n');
                for _ in 0..indent {
                    out.push_str("  ");
                }
                i += 1;
            }
            b'}' | b']' => {
                indent = indent.saturating_sub(1);
                out.push('\n');
                for _ in 0..indent {
                    out.push_str("  ");
                }
                out.push(b as char);
                i += 1;
            }
            b',' => {
                out.push(',');
                out.push('\n');
                for _ in 0..indent {
                    out.push_str("  ");
                }
                i += 1;
            }
            b':' => {
                out.push_str(": ");
                i += 1;
            }
            c if c.is_ascii_whitespace() => {
                i += 1;
            }
            _ => {
                let start = i;
                while i < bytes.len() {
                    let c = bytes[i];
                    if matches!(c, b'"' | b'{' | b'[' | b'}' | b']' | b',' | b':')
                        || c.is_ascii_whitespace()
                    {
                        break;
                    }
                    i += 1;
                }
                out.push_str(&compact[start..i]);
            }
        }
    }
    out
}

fn maybe_spill(tool: &str, answer: String, inline: bool) -> String {
    if spill_disabled_of_env() {
        return answer;
    }
    let max_inline = max_inline_bytes_of_env();
    if answer.len() <= max_inline {
        return answer;
    }
    if inline && answer.len() <= MAX_HARD_INLINE_BYTES {
        return answer;
    }
    let raw_bytes = answer.len();
    const MAX_PRETTY_BYTES: usize = 2 * 1024 * 1024;
    let stored = if answer.len() <= MAX_PRETTY_BYTES
        && (answer.starts_with('{') || answer.starts_with('['))
    {
        pretty_format_json(&answer)
    } else {
        answer
    };
    let total_bytes = stored.len();
    let preview = stored
        .lines()
        .take(12)
        .map(|l| truncate_chars(l, DEFAULT_MAX_LINE_CHARS))
        .collect::<Vec<_>>()
        .join("\n");
    let (id, total_lines) = {
        let mut store = artifact_store()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        store.insert(tool, stored)
    };
    let hint = if inline {
        format!(
            "Inline response exceeded hard cap of {MAX_HARD_INLINE_BYTES} bytes (raw: {raw_bytes} bytes). Call artifact_query(id='{id}', mode='search'|'slice'|'stats') to inspect."
        )
    } else {
        format!(
            "Output exceeded {max_inline} bytes (raw: {raw_bytes} bytes). Call artifact_query(id='{id}', mode='search'|'slice'|'stats') to inspect."
        )
    };
    let mut o = Object::new(512);
    o.boolean("spilled", true);
    o.text("artifactId", &id);
    o.text("tool", tool);
    o.number("totalBytes", total_bytes as i64);
    o.number("rawBytes", raw_bytes as i64);
    o.number("totalLines", total_lines as i64);
    o.text("preview", &preview);
    o.text("hint", &hint);
    if inline {
        o.boolean("inlineCapped", true);
    }
    o.finish()
}

/// The call of a tool, and the answer of it.
fn tool_call(name: &str, request: &TheRequest) -> Result<(String, bool), TheRefusal> {
    if name == "artifact_query" {
        return the_artifact_query(request);
    }
    // The turn of the server is taken for the whole call: the load of a
    // script and the run of it are one thing.
    let _turn = the_turn_of_the_server();
    let (answer, is_error) = match name {
        "check" => (the_check(request)?, false),
        "symbols" => (the_symbols_tool(request)?, false),
        "run" => (the_run_of_the_script(request)?, false),
        "surface" => (the_surface(request)?, false),
        "v1" => (the_answer_of_the_v1(request)?, false),
        "diff" => (the_answer_of_the_diff(request)?, false),
        // An unknown tool is a tool error and not a protocol error: the
        // request itself was well formed, and the answer says which tool
        // nobody implements.
        other => {
            let mut o = Object::new(128);
            o.boolean("ok", false);
            o.text(
                "error",
                &format!("the tool {other} is not one this server implements"),
            );
            return Ok((o.finish(), true));
        }
    };
    drop(_turn);
    Ok((maybe_spill(name, answer, request.inline), is_error))
}

fn the_artifact_query(request: &TheRequest) -> Result<(String, bool), TheRefusal> {
    let mode = match request.artifact_mode.as_deref() {
        Some(m) => m,
        None if request.artifact_id.is_some() => "stats",
        None => "list",
    };
    let mut store = artifact_store()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if mode == "list" {
        let mut o = Object::new(256);
        o.boolean("ok", true);
        o.text("mode", "list");
        o.number("count", store.len() as i64);
        o.number("totalBytes", store.total_bytes as i64);
        o.number("maxTotalBytes", store.max_total_bytes as i64);
        o.field("artifacts", |out| {
            out.push('[');
            for (idx, e) in store.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let mut item = Object::new(64);
                item.text("id", &e.id);
                item.text("tool", &e.tool);
                item.number("bytes", e.content.len() as i64);
                item.number("lines", e.line_count as i64);
                out.push_str(&item.finish());
            }
            out.push(']');
        });
        return Ok((o.finish(), false));
    }
    let id = request.artifact_id.as_deref().ok_or_else(|| {
        TheRefusal::TheParameters("artifact_query requires 'id' unless mode='list'".to_string())
    })?;
    let Some(entry) = store.get_mut(id) else {
        let mut o = Object::new(64);
        o.boolean("ok", false);
        o.text("error", &format!("unknown or evicted artifact: {id}"));
        return Ok((o.finish(), true));
    };
    match mode {
        "stats" => {
            let mut o = Object::new(6);
            o.boolean("ok", true);
            o.text("mode", "stats");
            o.text("artifactId", &entry.id);
            o.text("tool", &entry.tool);
            o.number("bytes", entry.content.len() as i64);
            o.number("lines", entry.line_count as i64);
            Ok((o.finish(), false))
        }
        "slice" => {
            let offset = request.artifact_offset.unwrap_or(0);
            let limit = request.artifact_limit.unwrap_or(50).clamp(1, 200);
            let lines: Vec<String> = if let Some(&start) = entry.line_offsets.get(offset) {
                entry.content[start..]
                    .lines()
                    .enumerate()
                    .take(limit)
                    .map(|(i, l)| {
                        format!(
                            "{}: {}",
                            offset + i + 1,
                            truncate_chars(l, DEFAULT_MAX_LINE_CHARS)
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let mut o = Object::new(512);
            o.boolean("ok", true);
            o.text("mode", "slice");
            o.text("artifactId", &entry.id);
            o.number("offset", offset as i64);
            o.number("limit", limit as i64);
            o.number("returned", lines.len() as i64);
            o.number("totalLines", entry.line_count as i64);
            o.texts("lines", &lines);
            Ok((o.finish(), false))
        }
        "search" => {
            let query = request.artifact_query.as_deref().ok_or_else(|| {
                TheRefusal::TheParameters(
                    "artifact_query mode='search' requires 'query'".to_string(),
                )
            })?;
            if query.is_empty() {
                return Err(TheRefusal::TheParameters(
                    "artifact_query 'query' must be non-empty".to_string(),
                ));
            }
            let regex = if request.artifact_regex {
                let pat = if request.artifact_case_insensitive {
                    format!("(?i){query}")
                } else {
                    query.to_string()
                };
                match ahk::regex::Regex::new(&pat) {
                    Ok(re) => Some(re),
                    Err(e) => {
                        let mut o = Object::new(64);
                        o.boolean("ok", false);
                        o.text("error", &format!("invalid regex query: {e}"));
                        return Ok((o.finish(), true));
                    }
                }
            } else {
                None
            };
            let mut hits: Vec<(usize, std::borrow::Cow<'_, str>)> = Vec::new();
            let mut truncated = false;
            for (idx, line) in entry.content.lines().enumerate() {
                let matched = match &regex {
                    Some(re) => re.find(line).map(|m| m.is_some()).unwrap_or(false),
                    None => {
                        if request.artifact_case_insensitive {
                            contains_ascii_ci(line, query)
                        } else {
                            line.contains(query)
                        }
                    }
                };
                if matched {
                    if hits.len() >= 100 {
                        truncated = true;
                        break;
                    }
                    hits.push((idx + 1, truncate_chars(line, DEFAULT_MAX_LINE_CHARS)));
                }
            }
            let mut o = Object::new(512);
            o.boolean("ok", true);
            o.text("mode", "search");
            o.text("artifactId", &entry.id);
            o.text("query", query);
            o.boolean("regex", request.artifact_regex);
            o.boolean("caseInsensitive", request.artifact_case_insensitive);
            o.number("matchCount", hits.len() as i64);
            o.boolean("truncated", truncated);
            o.field("matches", |out| {
                out.push('[');
                for (i, (line_no, text)) in hits.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    let mut m = Object::new(64);
                    m.number("line", *line_no as i64);
                    m.text("text", text);
                    out.push_str(&m.finish());
                }
                out.push(']');
            });
            Ok((o.finish(), false))
        }
        other => Err(TheRefusal::TheParameters(format!(
            "unknown artifact_query mode '{other}' (expected list, stats, slice, or search)"
        ))),
    }
}

const GUIDE_MARKDOWN: &str = r#"# ahk Optimal Usage Playbook (MCP & CLI)

## 1. Decision Tree (Pick the Lowest-Token Path)
1. **Verify syntax/dialect first**: call `check(source, dialect?)` — fast parse check that pinpoints `line`, `column`, and active dialect before spending execution cycles.
2. **Verify built-in or method availability**: call `surface(dialect?, name?)` (e.g. `name="Array.Push"` or `"StrLen"`) rather than trial-and-error execution.
3. **Run scripts with compact reports**: call `run(source, dialect?, args?)`; pass `trace: true` (and optional `trace_capacity`) only when diagnosing control flow, call hotspots, or Win32 `DllCall` return codes.
4. **Navigate spilled outputs (`art-XXXX`)**: when an output exceeds `maxInlineBytes` (16 KiB default), call `artifact_query(id, mode="search"|"slice"|"stats")` instead of repeating `run` with `inline: true`.
5. **Cross-runtime parity checks**: call `diff(source, dialect?, args?)` or `v1(source, args?)` to compare Rust `ahk` side-by-side against official upstream binaries (`AHK_V1` / `AHK_REFERENCE_MCP`).
6. **Generate client config on CLI**: run `ahk --mcp-config all` (or `claude`, `cursor`, `antigravity`, `vscode`, `codex`, `--json`).

## 2. Token-Efficient vs. Wasteful Patterns
- **Good**: `check(source)` -> `surface(name="StrSplit")` -> `run(source)`
- **Good**: `run(source, trace=true)` -> `artifact_query(id="art-0001", mode="search", query="dll")`
- **Bad**: running unparsed iterations with `trace: true` and `inline: true` on large loops
- **Bad**: guessing nonexistent v1 vs. v2 functions without calling `surface`

## 3. Dialect Quick Reference
- `v2` (default): AutoHotkey v2.0.34
- `v1`: AutoHotkey v1.1.37.02
- `v2.1`: AutoHotkey v2.1 alpha mechanisms (`Module`, `struct`, etc.)
- `ks` / `ks20`: KeySharp extensions (on v2.1 / v2.0)
- `h1` / `h2`: AutoHotkey_H v1 / v2 (`ahktextdll`, `CriticalSection`, etc.)

## 4. Security 3-Lite Boundaries
- Scripts are accepted strictly via `source` (`path`, `auto_ok`, `timeout` return JSON-RPC `-32602`).
- `#Include` resolution defaults to `ConfineTo(cwd)` (`AHK_MCP_NO_INCLUDE=1` denies all).
- Dialogs auto-answer in memory and GUIs run headless (`MemoryOnly`) unless the server host explicitly opts out.
- Read `ahk://security/policy` anytime for active runtime limits.
"#;

pub fn prompts_json() -> String {
    let mut o = Object::new(4);
    o.field("prompts", |out| {
        out.push('[');

        let mut p1 = Object::new(256);
        p1.text("name", "debug-script");
        p1.text(
            "description",
            "Structured 4-step workflow to diagnose a failing or unexpected AHK script cleanly.",
        );
        p1.field("arguments", |args| {
            args.push('[');
            let mut a1 = Object::new(64);
            a1.text("name", "symptom");
            a1.text("description", "Observed error message or unexpected behavior.");
            a1.boolean("required", true);
            args.push_str(&a1.finish());
            args.push(',');
            let mut a2 = Object::new(64);
            a2.text("name", "dialect");
            a2.text("description", "Target dialect: v1, v2, v2.1, ks, ks20, h1, or h2.");
            a2.boolean("required", false);
            args.push_str(&a2.finish());
            args.push(']');
        });
        out.push_str(&p1.finish());
        out.push(',');

        let mut p2 = Object::new(256);
        p2.text("name", "check-parity");
        p2.text(
            "description",
            "Compare Rust ahk runtime behavior against upstream AutoHotkey on a specific feature.",
        );
        p2.field("arguments", |args| {
            args.push('[');
            let mut a1 = Object::new(64);
            a1.text("name", "feature");
            a1.text("description", "Built-in function, class method, or syntax construct to test.");
            a1.boolean("required", true);
            args.push_str(&a1.finish());
            args.push(',');
            let mut a2 = Object::new(64);
            a2.text("name", "dialect");
            a2.text("description", "Dialect under test (default v2).");
            a2.boolean("required", false);
            args.push_str(&a2.finish());
            args.push(']');
        });
        out.push_str(&p2.finish());
        out.push(',');

        let mut p3 = Object::new(256);
        p3.text("name", "port-v1-to-v2");
        p3.text(
            "description",
            "Guided workflow to translate and verify an AutoHotkey v1 script onto v2.",
        );
        p3.field("arguments", |args| {
            args.push('[');
            let mut a1 = Object::new(64);
            a1.text("name", "goal");
            a1.text("description", "What the v1 script does or what to preserve during porting.");
            a1.boolean("required", true);
            args.push_str(&a1.finish());
            args.push(',');
            let mut a2 = Object::new(64);
            a2.text("name", "source");
            a2.text("description", "Optional original AutoHotkey v1 source snippet.");
            a2.boolean("required", false);
            args.push_str(&a2.finish());
            args.push(']');
        });
        out.push_str(&p3.finish());

        out.push(']');
    });
    o.finish()
}

fn prompt_get_json(name: &str, args: &[(String, String)]) -> Result<String, String> {
    let find_arg = |key: &str| -> Option<&str> {
        args.iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    };
    let (desc, text) = match name {
        "debug-script" => {
            let symptom = find_arg("symptom").unwrap_or("<symptom>");
            let dialect = find_arg("dialect").unwrap_or("v2");
            (
                "Four-step AHK script debugging workflow",
                format!(
                    "Diagnose \"{symptom}\" in dialect \"{dialect}\" using `ahk` MCP:\n\
                     1. Call `check(source=..., dialect=\"{dialect}\")` to catch parse or `#Requires` issues first.\n\
                     2. Call `surface(dialect=\"{dialect}\", name=...)` to verify any uncertain built-in functions or class methods.\n\
                     3. Call `run(source=..., dialect=\"{dialect}\", trace=true)` to inspect exact line/call/throw/DllCall events.\n\
                     4. If output spills into `art-XXXX`, inspect with `artifact_query(id, mode=\"search\"|\"slice\")` instead of re-running."
                ),
            )
        }
        "check-parity" => {
            let feature = find_arg("feature").unwrap_or("<feature>");
            let dialect = find_arg("dialect").unwrap_or("v2");
            (
                "Cross-runtime AutoHotkey parity workflow",
                format!(
                    "Verify parity for \"{feature}\" in dialect \"{dialect}\":\n\
                     1. Call `surface(dialect=\"{dialect}\", name=\"{feature}\")` to inspect implemented status and built-in probes.\n\
                     2. Run `diff(source=..., dialect=\"{dialect}\")` (or `v1(source=...)`) with a minimal reproducer.\n\
                     3. Inspect `ahk://guide/optimal-usage` and compare error messages, exit codes, and `structuredContent`."
                ),
            )
        }
        "port-v1-to-v2" => {
            let goal = find_arg("goal").unwrap_or("<goal>");
            let snippet = find_arg("source")
                .map(|s| format!("\n\nSource snippet:\n```ahk\n{s}\n```"))
                .unwrap_or_default();
            (
                "Guided AutoHotkey v1 to v2 migration workflow",
                format!(
                    "Port AutoHotkey v1 script to v2 (goal: {goal}):\n\
                     1. Baseline the original behavior with `check(source=..., dialect=\"v1\")` and `v1(source=...)`.\n\
                     2. Verify replacement v2 functions/classes via `surface(dialect=\"v2\", name=...)`.\n\
                     3. Validate the ported script using `check(source=..., dialect=\"v2\")` and `run(source=..., dialect=\"v2\")`.{snippet}"
                ),
            )
        }
        other => return Err(format!("unknown prompt: {other}")),
    };
    let mut o = Object::new(8);
    o.text("description", desc);
    o.field("messages", |msgs| {
        msgs.push('[');
        let mut m = Object::new(8);
        m.text("role", "user");
        m.field("content", |c| {
            let mut tc = Object::new(8);
            tc.text("type", "text");
            tc.text("text", &text);
            c.push_str(&tc.finish());
        });
        msgs.push_str(&m.finish());
        msgs.push(']');
    });
    Ok(o.finish())
}

pub fn resources_json() -> String {
    let mut o = Object::new(4);
    o.field("resources", |out| {
        out.push('[');
        let mut r1 = Object::new(128);
        r1.text("uri", GUIDE_RESOURCE_URI);
        r1.text("name", "optimal-usage-guide");
        r1.text(
            "description",
            "Compact decision tree, dialect table, and token-efficiency playbook for ahk MCP.",
        );
        r1.text("mimeType", "text/markdown");
        out.push_str(&r1.finish());
        out.push(',');
        let mut r2 = Object::new(128);
        r2.text("uri", POLICY_RESOURCE_URI);
        r2.text("name", "security-policy");
        r2.text(
            "description",
            "Active Security 3-Lite policy, include confinement, sandbox mode, and budget limits.",
        );
        r2.text("mimeType", "application/json");
        out.push_str(&r2.finish());
        out.push(']');
    });
    o.finish()
}

fn security_policy_json() -> String {
    let inc_policy = the_include_policy_of_the_server();
    let (inc_mode, inc_root) = match &inc_policy {
        IncludePolicy::AllowAll => ("allow_all", None),
        IncludePolicy::DenyAll => ("deny_all", None),
        IncludePolicy::ConfineTo(root) => ("confine_to", Some(root.to_string_lossy().into_owned())),
    };
    let mem_spec = the_memory_limit_of_the_server();
    let resolved_mem = sandbox::resolve_elastic_memory_limit_bytes(mem_spec).map(|n| n as i64);
    let mut o = Object::new(16);
    o.text("includePolicy", inc_mode);
    match inc_root {
        Some(ref root) => o.text("includeRoot", root),
        None => o.nothing("includeRoot"),
    };
    o.boolean("dialogsAutoAnswer", the_dialogs_of_the_server());
    o.boolean("headlessGui", the_gui_is_headless_of_the_server());
    o.number("timeoutSeconds", the_seconds_of_the_server() as i64);
    o.boolean("isolateSubprocess", the_isolation_of_the_server());
    o.text("memoryLimitSpec", mem_spec);
    o.optional_number("resolvedMemoryLimitBytes", resolved_mem);
    o.number("maxFrameBytes", sandbox::max_line_bytes_of_env() as i64);
    o.number("maxInlineBytes", max_inline_bytes_of_env() as i64);
    o.number("maxArtifactBytes", max_artifact_bytes_of_env() as i64);
    o.boolean("spillEnabled", !spill_disabled_of_env());
    o.boolean("scriptViaSourceOnly", false);
    o.texts(
        "refusedParameters",
        &["auto_ok".to_string(), "timeout".to_string()],
    );
    o.text(
        "scriptPathParameter",
        "path names the place of the script: the text is still `source`, and the includes resolve beside the file",
    );
    o.finish()
}

fn resource_read_json(uri: &str) -> Result<String, String> {
    let (mime, text) = match uri {
        GUIDE_RESOURCE_URI => ("text/markdown", GUIDE_MARKDOWN.to_string()),
        POLICY_RESOURCE_URI => ("application/json", security_policy_json()),
        other => return Err(format!("unknown resource: {other}")),
    };
    let mut o = Object::new(4);
    o.field("contents", |out| {
        out.push('[');
        let mut item = Object::new(8);
        item.text("uri", uri);
        item.text("mimeType", mime);
        item.text("text", &text);
        out.push_str(&item.finish());
        out.push(']');
    });
    Ok(o.finish())
}

fn mcp_binary_command(binary_override: Option<&str>) -> String {
    if let Some(custom) = binary_override {
        return custom.to_string();
    }
    let Ok(exe) = std::env::current_exe() else {
        return "ahk".to_string();
    };
    let resolved = std::fs::canonicalize(&exe).unwrap_or(exe);
    let s = resolved.to_string_lossy().replace('\\', "/");
    s.strip_prefix("//?/").unwrap_or(&s).to_string()
}

fn json_esc_str(s: &str) -> String {
    tanukijson::escape_json_string(s)
}

fn toml_esc_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Render ready-to-paste MCP client configuration snippets for `ahk --mcp`.
pub fn render_mcp_config(
    client: &str,
    json_mode: bool,
    binary_override: Option<&str>,
) -> Result<String, String> {
    let command = mcp_binary_command(binary_override);
    let cmd_json = json_esc_str(&command);
    let mcp_json = format!(
        "{{\n  \"mcpServers\": {{\n    \"ahk\": {{\n      \"command\": \"{cmd_json}\",\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
    );
    let vscode_json = format!(
        "{{\n  \"servers\": {{\n    \"ahk\": {{\n      \"type\": \"stdio\",\n      \"command\": \"{cmd_json}\",\n      \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
    );
    let codex_toml = format!(
        "[mcp_servers.ahk]\ncommand = \"{}\"\nargs = [\"--mcp\"]",
        toml_esc_str(&command)
    );
    let normalized = client.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "claude" | "cursor" | "antigravity" | "json" => Ok(mcp_json),
        "vscode" => Ok(vscode_json),
        "codex" | "toml" => {
            if json_mode {
                let mut o = Object::new(4);
                o.text("client", &normalized);
                o.text("format", "toml");
                o.text("toml", &codex_toml);
                Ok(o.finish())
            } else {
                Ok(codex_toml)
            }
        }
        "" | "all" => {
            if json_mode {
                let mcp_compact = format!(
                    "{{\"mcpServers\":{{\"ahk\":{{\"command\":\"{cmd_json}\",\"args\":[\"--mcp\"]}}}}}}"
                );
                let vscode_compact = format!(
                    "{{\"servers\":{{\"ahk\":{{\"type\":\"stdio\",\"command\":\"{cmd_json}\",\"args\":[\"--mcp\"]}}}}}}"
                );
                let mut o = Object::new(10);
                o.text("command", &command);
                o.texts("args", &["--mcp".to_string()]);
                o.field("claude", |s| s.push_str(&mcp_compact));
                o.field("cursor", |s| s.push_str(&mcp_compact));
                o.field("antigravity", |s| s.push_str(&mcp_compact));
                o.field("vscode", |s| s.push_str(&vscode_compact));
                o.field("codex", |s| {
                    let mut c = Object::new(4);
                    c.text("toml", &codex_toml);
                    s.push_str(&c.finish());
                });
                Ok(o.finish())
            } else {
                Ok(format!(
                    "# Claude Code / Claude Desktop (.mcp.json):\n{mcp_json}\n\n\
                     # Cursor (.cursor/mcp.json):\n{mcp_json}\n\n\
                     # Antigravity (~/.gemini/antigravity/mcp_config.json):\n{mcp_json}\n\n\
                     # VS Code (.vscode/mcp.json):\n{vscode_json}\n\n\
                     # Codex CLI (~/.codex/config.toml):\n{codex_toml}"
                ))
            }
        }
        other => Err(format!(
            "--mcp-config: unsupported client '{other}' (expected claude, cursor, antigravity, vscode, codex, json, toml, all)"
        )),
    }
}

/// The script of the call: the text of it, the directory its includes are
/// looked for in, and the file it comes from.
///
/// A call brings a script as `source` and nothing else: the server reads
/// no file of the machine for a client, so a call cannot make it read one
/// and cannot make it resolve the includes of a file it did not send. The
/// includes of the text are looked for in the working directory of the
/// server, and the script comes from no file.
fn the_script_of(request: &TheRequest) -> Result<(String, PathBuf, Option<PathBuf>), TheRefusal> {
    let Some(source) = &request.source else {
        return Err(TheRefusal::TheParameters(
            "the call wants a script: the source of it".to_string(),
        ));
    };
    // The `path` names the place of the script: the includes resolve beside
    // the file, and `A_LineFile` answers the path, the way a script that
    // comes from a file does. The text of the script is still the `source`.
    let (base, file) = match &request.path {
        Some(path) => {
            let path = PathBuf::from(path);
            let base = path
                .parent()
                .map(|parent| parent.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            (base, Some(path))
        }
        None => (
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            None,
        ),
    };
    Ok((source.clone(), base, file))
}

/// The answer of a call that the server could not do.
fn the_failure_of_the_server(reason: &str) -> String {
    let mut o = Object::new(4);
    o.boolean("ok", false);
    o.text("error", reason);
    o.finish()
}

/// The answer of the `check` tool: the load of the script, and the
/// refusal of it when it does not load.
fn the_check(request: &TheRequest) -> Result<String, TheRefusal> {
    let (source, base, file) = the_script_of(request)?;
    let dialect = request
        .asked
        .or_else(|| dialect::the_dialect_of_the_source(&source))
        .unwrap_or_else(dialect::v2);
    match includes::with_include_policy(the_include_policy_for_request(request), || {
        load::the_load(&source, &base, file.as_deref(), request.asked)
    }) {
        Ok(load) => {
            let mut o = Object::new(8);
            o.boolean("ok", true);
            o.text("dialect", the_name_of(load.dialect));
            Ok(o.finish())
        }
        Err(refusal) => {
            let mut o = Object::new(8);
            o.boolean("ok", false);
            o.text("error", &refusal.message);
            o.number("line", i64::from(refusal.line));
            o.number("column", i64::from(refusal.column));
            o.text("dialect", the_name_of(dialect));
            Ok(o.finish())
        }
    }
}

/// The answer of the `symbols` tool: the scope-aware symbols of the script,
/// walked from the real parser AST (functions, classes, methods, properties,
/// fields, accessors, hotkeys, labels), with container and static flags.
fn the_symbols_tool(request: &TheRequest) -> Result<String, TheRefusal> {
    let (source, base, file) = the_script_of(request)?;
    let dialect = request
        .asked
        .or_else(|| dialect::the_dialect_of_the_source(&source));
    match crate::symbols::the_symbols(&source, &base, file.as_deref(), dialect) {
        Ok(s) => Ok(s),
        Err(refusal) => {
            let mut o = Object::new(8);
            o.boolean("ok", false);
            o.text("error", &refusal.message);
            o.number("line", i64::from(refusal.line));
            o.number("column", i64::from(refusal.column));
            Ok(o.finish())
        }
    }
}

/// The answer of the `run` tool: the whole report of the runner, with the
/// dialect that ran the script.
fn the_run_of_the_script(request: &TheRequest) -> Result<String, TheRefusal> {
    if the_isolation_of_the_server() {
        let source = request.source.as_deref().ok_or_else(|| {
            TheRefusal::TheParameters("the call wants a script: the source of it".to_string())
        })?;
        let dialect_arg = request.asked.map(the_name_of);
        return sandbox::run_isolated_subprocess(
            source,
            request.path.as_deref(),
            dialect_arg,
            &request.the_args(),
            request.trace,
            request.trace_capacity,
            the_memory_limit_of_the_server(),
        )
        .map_err(TheRefusal::TheServer);
    }
    let (source, base, file) = the_script_of(request)?;
    let dialect = request
        .asked
        .or_else(|| dialect::the_dialect_of_the_source(&source))
        .unwrap_or_else(dialect::v2);
    let load = match includes::with_include_policy(the_include_policy_for_request(request), || {
        load::the_load(&source, &base, file.as_deref(), request.asked)
    }) {
        Ok(load) => load,
        Err(refusal) => {
            return Ok(report::the_failure_of_the_load_with_extra(
                &refusal.message,
                refusal.line,
                refusal.column,
                |o| {
                    o.text("dialect", the_name_of(dialect));
                },
            ));
        }
    };
    Ok(the_run_of_the_tree(load, request.the_args(), request.trace, request.trace_capacity)?.report)
}

/// What a run of a script gives back.
struct TheOutcome {
    /// The error of the run, and the line of it.
    error: Option<String>,
    error_line: Option<u32>,
    /// The whole report, as the runner writes it, with the dialect of the
    /// run at the end of it.
    report: String,
}

/// The run of a script: the report of it, and the error of it.
///
/// The run goes on a thread with a stack of its own, the way the run of
/// the runner goes: a script that recurses needs a stack that the
/// recursion rail fits in, and a script that overflows the stack of the
/// server would take the server with it.
///
/// WHY the report is written down there: a value of the runtime is not
/// `Send` and cannot travel, and the report of the runner is written by
/// the same writer.
fn the_run_of_the_tree(
    load: load::TheLoad,
    args: Vec<String>,
    trace: bool,
    trace_capacity: Option<usize>,
) -> Result<TheOutcome, TheRefusal> {
    let load::TheLoad {
        source,
        dialect,
        modules,
        base,
        script_path,
        line_files,
        line_origins,
        statements,
    } = load;
    let name = the_name_of(dialect);
    let outcome = run::the_run(move |desktop| {
        // The posture of the server: the dialogs of the machine answer
        // themselves unless the environment of the server asked for the
        // real ones, and the run has the budget of the server. A client
        // chooses neither, and the text of a box still goes to the report.
        let _dialogs = TheFlagOfTheDialogs::answer_themselves(the_dialogs_of_the_server());
        let _gui = TheFlagOfGuiRender::headless(the_gui_is_headless_of_the_server());
        let seconds = the_seconds_of_the_server();
        let mut runtime = Runtime::new(desktop.as_desktop(), Duration::from_secs(seconds))
            .with_stack_budget(run::STACK_BUDGET)
            .with_source(&source)
            .with_dialect(dialect)
            .with_line_files(line_files)
            .with_line_origins(line_origins);
        // The path of the file of the script, when the call carried one:
        // `A_LineFile` and the stack of an error answer it. A script that
        // comes without a path is the one on the standard input, and the
        // runtime answers the asterisk for it of its own.
        if let Some(path) = &script_path {
            runtime = runtime.with_script_path(&path.to_string_lossy());
        }
        if seconds == 0 {
            // The budget of zero says that the script is a daemon: the run
            // has no budget of time. The runner says the same with its
            // `--timeout=0`.
            runtime = runtime.with_no_budget(true);
        }
        // The files the runner read are part of the run: the language
        // crate does no I/O, and the source of a module is handed to it
        // here instead of being read there.
        for module in &modules {
            runtime = runtime
                .with_module(&module.name, &module.source)
                .with_module_file(&module.name, &module.path.to_string_lossy());
        }
        // The `Module.Import` of the ks dialect loads a module while the
        // script runs: the loader resolves the name against the directory
        // of the script, the way the load does.
        runtime = runtime.with_module_loader(load::the_module_loader(&base, dialect));
        // The arguments of the script are `A_Args` of the run, the way
        // they are for the command line of the runner.
        if !args.is_empty() {
            runtime = runtime.with_args(args);
        }
        if trace {
            runtime = runtime.with_structured_trace(trace_capacity.unwrap_or(0));
        }
        let report = runtime.run(&statements);
        let mut notes = report.notes.clone();
        notes.extend(desktop.notes());
        let payload = report::the_report_with_extra(&report, &notes, |o| {
            o.text("dialect", name);
        });
        TheOutcome {
            error: report.error.clone(),
            error_line: report.error_line,
            report: payload,
        }
    });
    outcome.map_err(TheRefusal::TheServer)
}

/// The guard of the flag of the dialogs: it puts the flag back the way it
/// was when the run ends, however it ends.
///
/// The guard holds the **state** and not the answer. The answer of a host
/// that said nothing is the force of the process (`AHK_MSGBOX_OK`, which
/// the `--auto-ok` of the runner sets), and a guard that put an answer
/// back would turn "not said" into "answer" -- the force of the process
/// then stops being read, and every run after the first one of the server
/// is under the answer of the first one.
struct TheFlagOfTheDialogs {
    /// The state of the flag as it was before the run.
    before: ahk::dialogs::TheDialogs,
}

impl TheFlagOfTheDialogs {
    /// The flag of the dialogs, set for the run.
    fn answer_themselves(auto_ok: bool) -> TheFlagOfTheDialogs {
        let before = ahk::dialogs::the_state_of_the_dialogs();
        ahk::dialogs::set_the_state_of_the_dialogs(if auto_ok {
            ahk::dialogs::TheDialogs::Answer
        } else {
            ahk::dialogs::TheDialogs::Wait
        });
        TheFlagOfTheDialogs { before }
    }
}

impl Drop for TheFlagOfTheDialogs {
    fn drop(&mut self) {
        ahk::dialogs::set_the_state_of_the_dialogs(self.before);
    }
}

fn the_gui_is_headless_of_the_server() -> bool {
    static HEADLESS: OnceLock<bool> = OnceLock::new();
    *HEADLESS.get_or_init(|| {
        !std::env::var("AHK_MCP_RENDER_GUI").is_ok_and(|v| {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true")
        })
    })
}

struct TheFlagOfGuiRender {
    before: ahk::dialogs::TheGuiRender,
}

impl TheFlagOfGuiRender {
    fn headless(memory_only: bool) -> TheFlagOfGuiRender {
        let before = ahk::dialogs::the_state_of_gui_render();
        ahk::dialogs::set_the_state_of_gui_render(if memory_only {
            ahk::dialogs::TheGuiRender::MemoryOnly
        } else {
            ahk::dialogs::TheGuiRender::Render
        });
        TheFlagOfGuiRender { before }
    }
}

impl Drop for TheFlagOfGuiRender {
    fn drop(&mut self) {
        ahk::dialogs::set_the_state_of_gui_render(self.before);
    }
}

/// The answer of the `surface` tool: the summary of the names of the
/// dialect, and the state of one name of it when the client names one.
///
/// WHY the name matters: the count of the surface says how much the tree
/// carries, and the name says whether *this* name is one of them -- the
/// question an agent asks when a script calls a function it does not know.
fn the_surface(request: &TheRequest) -> Result<String, TheRefusal> {
    let dialect = request.asked.unwrap_or_else(dialect::v2);
    let entries = surface::entries_of(dialect);
    if request.surface_name.trim().is_empty() {
        let summary = surface::summary_of(&entries, dialect);
        let mut o = Object::new(8);
        o.text("dialect", the_name_of(dialect));
        o.number("total", summary.total as i64);
        o.number("values", summary.values as i64);
        o.number("refusals", summary.refusals as i64);
        o.number("pending", summary.pending as i64);
        o.text("summary", &summary.text());
        Ok(o.finish())
    } else {
        Ok(the_state_of_the_name(
            &entries,
            dialect,
            request.surface_name.trim(),
        ))
    }
}

/// The state of one name of the surface.
///
/// The name is matched the way AutoHotkey matches a name -- without
/// regard to the case -- and a name that carries the class of a method in
/// front of it finds the method: `Array.Push` is the `Push` of the class
/// `Array`.
fn the_state_of_the_name(
    entries: &[surface::Entry],
    dialect: &'static dyn Dialect,
    wanted: &str,
) -> String {
    let exact: Vec<&surface::Entry> = entries
        .iter()
        .filter(|entry| entry.full_name().eq_ignore_ascii_case(wanted))
        .collect();
    let bare: Vec<&surface::Entry> = entries
        .iter()
        .filter(|entry| entry.name.eq_ignore_ascii_case(wanted))
        .collect();
    let found: Vec<&surface::Entry> = if exact.is_empty() { bare } else { exact };
    if found.is_empty() {
        let mut o = Object::new(8);
        o.boolean("ok", false);
        o.text("dialect", the_name_of(dialect));
        o.text("name", wanted);
        o.text(
            "error",
            &format!("the name {wanted} is not in the surface of the {}", the_name_of(dialect)),
        );
        return o.finish();
    }
    if found.len() > 1 {
        // The name is in more than one place: the answer names the places.
        let mut o = Object::new(8);
        o.boolean("ok", true);
        o.text("dialect", the_name_of(dialect));
        o.text("name", wanted);
        o.field("matches", |out| {
            out.push('[');
            for (index, entry) in found.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&the_entry_json(entry));
            }
            out.push(']');
        });
        return o.finish();
    }
    let entry = found[0];
    let mut o = Object::new(8);
    o.boolean("ok", true);
    o.text("dialect", the_name_of(dialect));
    o.text("name", &entry.full_name());
    o.text("kind", entry.kind.as_str());
    o.text(
        "state",
        match entry.state {
            surface::State::Value => "value",
            surface::State::Refusal(_) => "refusal",
            surface::State::Exported(_) => "exported",
            surface::State::NotAName(_) => "not_a_name",
            surface::State::Pending(_) => "pending",
        },
    );
    if let surface::State::Refusal(reason)
    | surface::State::Exported(reason)
    | surface::State::NotAName(reason)
    | surface::State::Pending(reason) = entry.state
    {
        o.text("reason", reason);
    }
    // The probe of the name: what the call of it gives, or the failure it
    // gives. The probe is of the v2, and the v1 has no probe of its own.
    if let Some(answer) = ahk::behavior::behaviour_of(dialect, &entry.full_name()) {
        o.text("behavior", &answer);
    }
    o.finish()
}

/// One name of the surface, as JSON.
fn the_entry_json(entry: &surface::Entry) -> String {
    let mut o = Object::new(128);
    o.text("name", &entry.full_name());
    o.text("kind", entry.kind.as_str());
    o.text(
        "state",
        match entry.state {
            surface::State::Value => "value",
            surface::State::Refusal(_) => "refusal",
            surface::State::Exported(_) => "exported",
            surface::State::NotAName(_) => "not_a_name",
            surface::State::Pending(_) => "pending",
        },
    );
    if let surface::State::Refusal(reason)
    | surface::State::Exported(reason)
    | surface::State::NotAName(reason)
    | surface::State::Pending(reason) = entry.state
    {
        o.text("reason", reason);
    }
    o.finish()
}

/// The answer of the `v1` tool: what the binary of the v1 said.
fn the_answer_of_the_v1(request: &TheRequest) -> Result<String, TheRefusal> {
    let (source, base, file) = the_script_of(request)?;
    // The v1 runs a copy of the script in a temporary directory, and the
    // includes of the file are not beside the copy: the tree resolves
    // them, and the v1 gets the same script the tree answered.
    let source = includes::with_include_policy(the_include_policy_for_request(request), || {
        load::the_source_with_the_includes_and_the_libraries(
            &source,
            &base,
            file.as_deref(),
            request.asked,
        )
    });
    let answer = crate::v1ref::the_run_of_the_reference(
        "v1",
        &source,
        &request.the_args(),
        Some(crate::v1ref::THE_SECONDS),
    );
    let mut o = Object::new(8);
    match answer.failure {
        Some(ref failure) => {
            o.boolean("ok", false);
            o.text("error", failure);
        }
        None => {
            o.boolean("ok", true);
            o.text("output", &answer.output);
            o.number("code", answer.code.unwrap_or(-1) as i64);
            o.boolean("hung", answer.hung);
            let errors = answer.the_errors();
            o.texts("errors", &errors);
        }
    }
    Ok(o.finish())
}

/// The answer of the `diff` tool: the answer of the tree and the answer of
/// the v1, side by side.
fn the_answer_of_the_diff(request: &TheRequest) -> Result<String, TheRefusal> {
    let (source, base, file) = the_script_of(request)?;
    let dialect = request
        .asked
        .or_else(|| dialect::the_dialect_of_the_source(&source))
        .unwrap_or_else(dialect::v2);
    let ref_dialect = if crate::v1ref::the_reference_mcp().is_some() {
        the_name_of(dialect)
    } else {
        "v1"
    };
    let load = match includes::with_include_policy(the_include_policy_for_request(request), || {
        load::the_load(&source, &base, file.as_deref(), request.asked)
    }) {
        Ok(load) => load,
        Err(refusal) => {
            // The tree refuses the load: the answer of the tree is the
            // refusal, and the v1 answers about the script as it was sent.
            let mut o = Object::new(8);
            let mut t = Object::new(8);
            t.text("error", &refusal.message);
            t.number("line", i64::from(refusal.line));
            t.text("dialect", the_name_of(dialect));
            o.field("tree", |s| s.push_str(&t.finish()));
            let answer = crate::v1ref::the_run_of_the_reference(
                ref_dialect,
                &source,
                &request.the_args(),
                Some(crate::v1ref::THE_SECONDS),
            );
            o.field("v1", |s| s.push_str(&the_answer_of_the_v1_side(&answer, ref_dialect)));
            return Ok(o.finish());
        }
    };
    // The answer of the tree: the run of the script.
    let outcome = the_run_of_the_tree(load, request.the_args(), false, None)?;
    let mut t = Object::new(8);
    t.text("error", &outcome.error.clone().unwrap_or_default());
    t.number("line", outcome.error_line.unwrap_or(0) as i64);
    t.text("dialect", the_name_of(dialect));
    let mut o = Object::new(8);
    o.field("tree", |s| s.push_str(&t.finish()));
    // The answer of the v1: the same script, with the includes of it and
    // the libraries of it in place of the lines that ask for them -- the
    // two sides answer about the same script, and a difference between
    // them is a difference of the two implementations and not of the
    // harness.
    let expanded = includes::with_include_policy(the_include_policy_for_request(request), || {
        load::the_source_with_the_includes_and_the_libraries(
            &source,
            &base,
            file.as_deref(),
            request.asked,
        )
    });
    let answer = crate::v1ref::the_run_of_the_reference(
        ref_dialect,
        &expanded,
        &request.the_args(),
        Some(crate::v1ref::THE_SECONDS),
    );
    o.field("v1", |s| s.push_str(&the_answer_of_the_v1_side(&answer, ref_dialect)));
    Ok(o.finish())
}

/// The answer of the v1, on one side of the diff.
fn the_answer_of_the_v1_side(answer: &crate::v1ref::TheAnswer, dialect: &str) -> String {
    let mut v = Object::new(8);
    v.text("dialect", dialect);
    match answer.failure {
        Some(ref failure) => {
            v.text("error", failure);
        }
        None => {
            v.text("error", &answer.the_errors().join(" | "));
            v.number("code", answer.code.unwrap_or(-1) as i64);
            v.boolean("hung", answer.hung);
        }
    }
    v.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turn of the cases that change the flag of the dialogs: one at a
    /// time, because the flag is of the process.
    static THE_TURN: Mutex<()> = Mutex::new(());

    /// The guard of the MCP puts the state of the flag back, and "not said"
    /// survives it.
    ///
    /// WHY the state and not the answer: the answer of a host that said
    /// nothing is the force of the process (`AHK_MSGBOX_OK`). A guard that
    /// put an answer back would leave the state at `Answer` after the run,
    /// the force of the process would stop being read, and the next run of
    /// the server would be under the answer of the one before it.
    #[test]
    fn the_state_of_the_dialogs_survives_the_guard_of_the_mcp() {
        use ahk::dialogs::{set_the_state_of_the_dialogs, the_state_of_the_dialogs, TheDialogs};

        let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
        let before = the_state_of_the_dialogs();
        set_the_state_of_the_dialogs(TheDialogs::Unsaid);

        {
            let _guard = TheFlagOfTheDialogs::answer_themselves(true);
            assert_eq!(the_state_of_the_dialogs(), TheDialogs::Answer);
        }
        // The negative control of the guard: a guard that held the answer
        // instead of the state leaves `Answer` here, and this line is the
        // one that fails.
        assert_eq!(the_state_of_the_dialogs(), TheDialogs::Unsaid);

        {
            let _guard = TheFlagOfTheDialogs::answer_themselves(false);
            assert_eq!(the_state_of_the_dialogs(), TheDialogs::Wait);
        }
        assert_eq!(the_state_of_the_dialogs(), TheDialogs::Unsaid);

        set_the_state_of_the_dialogs(before);
    }

    /// The guard puts a state that the host set itself back as it was.
    #[test]
    fn the_guard_of_the_mcp_puts_a_state_of_the_host_back() {
        use ahk::dialogs::{set_the_state_of_the_dialogs, the_state_of_the_dialogs, TheDialogs};

        let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
        let before = the_state_of_the_dialogs();

        set_the_state_of_the_dialogs(TheDialogs::Wait);
        {
            let _guard = TheFlagOfTheDialogs::answer_themselves(true);
            assert_eq!(the_state_of_the_dialogs(), TheDialogs::Answer);
        }
        assert_eq!(the_state_of_the_dialogs(), TheDialogs::Wait);

        set_the_state_of_the_dialogs(before);
    }

    /// The posture of the server is the one of its environment: `wait` asks
    /// for the real dialogs, and anything else -- a value that is not
    /// understood as well as a variable that is not there -- keeps the
    /// dialogs answering themselves. A value that is not understood must
    /// never open a window on the desktop.
    #[test]
    fn the_posture_of_the_server_is_the_one_of_the_environment() {
        assert!(the_posture_of(None));
        assert!(the_posture_of(Some("")));
        assert!(the_posture_of(Some("answer")));
        assert!(the_posture_of(Some("  answer  ")));
        assert!(!the_posture_of(Some("wait")));
        assert!(!the_posture_of(Some("WAIT")));
        assert!(!the_posture_of(Some(" wait ")));
        // The negative control: a value that is not understood is not a
        // window on the desktop.
        assert!(the_posture_of(Some("wiat")));
    }

    /// The budget of a run is the one of the environment of the server: a
    /// number of seconds, zero for a run that has none, and the budget of
    /// the server for a value that is not a number.
    #[test]
    fn the_budget_of_the_server_is_the_one_of_the_environment() {
        assert_eq!(the_seconds_of(None), DEFAULT_TIMEOUT);
        assert_eq!(the_seconds_of(Some("30")), 30);
        assert_eq!(the_seconds_of(Some(" 30 ")), 30);
        assert_eq!(the_seconds_of(Some("0")), 0);
        assert_eq!(the_seconds_of(Some("soon")), DEFAULT_TIMEOUT);
        assert_eq!(the_seconds_of(Some("-1")), DEFAULT_TIMEOUT);
    }

    /// A call that carries a parameter that was taken away is refused, and
    /// the refusal names it: a client that were answered with a run that is
    /// not the one it asked for would not know that it got one.
    #[test]
    fn a_call_that_carries_a_parameter_that_was_taken_away_is_refused() {
        for (name, arguments) in [
            ("run", r#"{"source":"x := 1","auto_ok":false}"#),
            ("run", r#"{"source":"x := 1","timeout":0}"#),
            ("check", r#"{"source":"x := 1","auto_ok":true}"#),
            // The value does not matter: the parameter is not one of the
            // server any more, whatever it holds.
            ("run", r#"{"source":"x := 1","auto_ok":"yes"}"#),
        ] {
            let request = format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments}}}}}"#
            );
            let answer = handle_line(&request).expect("the request has an answer");
            assert!(
                answer.contains("\"code\":-32602"),
                "the call was not refused: {request} -> {answer}"
            );
            assert!(
                answer.contains("the server does not take"),
                "the refusal does not say why: {request} -> {answer}"
            );
        }
        // The refusal names every parameter that was sent.
        let request = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"run","arguments":{"source":"x := 1","path":"a.ahk","auto_ok":false,"timeout":5}}}"#;
        let answer = handle_line(request).expect("the request has an answer");
        for name in ["auto_ok", "timeout"] {
            assert!(
                answer.contains(name),
                "the refusal does not name {name}: {answer}"
            );
        }
    }

    /// The schema of a tool offers no parameter that was taken away, and it
    /// has one shape: the posture of the machine is the server's, so a call
    /// has nothing to choose.
    #[test]
    fn the_schema_offers_no_parameter_that_was_taken_away() {
        for tool in THE_TOOLS {
            let schema = ahk::json::read(&the_schema_of(tool)).expect("the schema is JSON");
            let properties = schema.get("properties").expect("the properties");
            for argument in ["auto_ok", "timeout"] {
                assert!(
                    properties.get(argument).is_none(),
                    "the {} offers {argument}: {properties:?}",
                    tool.name
                );
            }
            // The `path` is one of the tools that carry a script: the place
            // of the file names itself there, and nowhere else.
            if tool.wants_a_script {
                assert!(
                    properties.get("path").is_some(),
                    "the {} does not offer path: {properties:?}",
                    tool.name
                );
            } else {
                assert!(
                    properties.get("path").is_none(),
                    "the {} offers path: {properties:?}",
                    tool.name
                );
            }
            assert!(
                schema.get("oneOf").is_none() && schema.get("anyOf").is_none(),
                "the {} has more than one shape: {schema:?}",
                tool.name
            );
            if tool.wants_a_script {
                let required = schema.get("required").expect("the required").array();
                assert_eq!(
                    required.first().and_then(ahk::json::Read::as_str),
                    Some("source"),
                    "the {} does not ask for a source",
                    tool.name
                );
                assert!(
                    properties.get("source").is_some(),
                    "the {} does not offer a source",
                    tool.name
                );
            }
        }
    }

    /// The arguments of a call are the arguments of the script, and a call
    /// that carries none gives the script none.
    #[test]
    fn the_arguments_of_a_call_are_the_arguments_of_the_script() {
        let without_args = TheRequest::default();
        assert!(without_args.the_args().is_empty());
        let with_args = TheRequest {
            args: Some(vec!["one".to_string()]),
            ..TheRequest::default()
        };
        assert_eq!(with_args.the_args(), ["one"]);
    }

    /// The `v1` takes the arguments of the script and has no automatic
    /// parameter of its own: it is one shape, and `args` is an argument of
    /// every call of it.
    #[test]
    fn the_v1_offers_the_arguments_of_the_script() {
        let tool = THE_TOOLS
            .iter()
            .find(|tool| tool.name == "v1")
            .expect("the v1 is in the list");
        let schema = ahk::json::read(&the_schema_of(tool)).expect("the schema is JSON");
        assert!(schema.get("oneOf").is_none(), "the v1 has two shapes");
        let args = schema
            .get("properties")
            .and_then(|properties| properties.get("args"))
            .expect("the args of the v1");
        assert_eq!(args.field_text("type"), Some("array"));
        assert_eq!(
            args.get("items").and_then(|items| items.field_text("type")),
            Some("string")
        );
    }

    #[test]
    fn mcp_run_supports_structured_trace_and_omits_when_disabled() {
        let _turn = THE_TURN.lock().unwrap_or_else(|poison| poison.into_inner());
        let src = "Add(a, b) {\n    return a + b\n}\nx := Add(2, 3)\n";
        let src_json = {
            let mut s = String::new();
            ahk::json::write_text(&mut s, src);
            s
        };

        let req_traced = format!(
            r#"{{"jsonrpc":"2.0","id":101,"method":"tools/call","params":{{"name":"run","arguments":{{"source":{src_json},"dialect":"v2","trace":true,"trace_capacity":128}}}}}}"#
        );
        let resp_traced = handle_line(&req_traced).expect("reply");
        let parsed = ahk::json::read(&resp_traced).expect("json");
        let sc = parsed.get("result").and_then(|r| r.get("structuredContent")).expect("structuredContent");
        assert!(sc.get("trace").is_some(), "expected trace in structuredContent: {resp_traced}");
        assert!(sc.get("profile").is_some(), "expected profile in structuredContent: {resp_traced}");
        let events = sc.get("trace").and_then(|t| t.get("events")).expect("events").array();
        assert!(events.iter().any(|e| e.field_text("kind") == Some("line")));
        assert!(events.iter().any(|e| e.field_text("kind") == Some("call_enter")));
        assert!(events.iter().any(|e| e.field_text("kind") == Some("call_leave")));

        let req_plain = format!(
            r#"{{"jsonrpc":"2.0","id":102,"method":"tools/call","params":{{"name":"run","arguments":{{"source":{src_json},"dialect":"v2"}}}}}}"#
        );
        let resp_plain = handle_line(&req_plain).expect("reply");
        let parsed_plain = ahk::json::read(&resp_plain).expect("json");
        let sc_plain = parsed_plain
            .get("result")
            .and_then(|r| r.get("structuredContent"))
            .expect("structuredContent");
        assert!(sc_plain.get("trace").is_none(), "trace should be omitted when disabled");
        assert!(sc_plain.get("profile").is_none(), "profile should be omitted when disabled");
    }

    #[test]
    fn artifact_store_intrusive_lru_promotes_evicts_and_reuses_slots() {
        let mut store = ArtifactStore::new(10);
        let (a1, _) = store.insert("t1", "12345".into());
        let (a2, _) = store.insert("t2", "67890".into());
        assert_eq!(store.len(), 2);
        // Touch a1 -> promotes a1 to MRU; a2 becomes LRU.
        assert_eq!(store.get_mut(&a1).map(|e| e.content.as_str()), Some("12345"));
        let ids: Vec<&str> = store.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec![a2.as_str(), a1.as_str()]);
        // Insert a3 -> evicts a2 cleanly into free list; inserting a4 reuses the freed slot.
        let (a3, _) = store.insert("t3", "abcde".into());
        assert!(store.get_mut(&a2).is_none());
        let ids: Vec<&str> = store.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec![a1.as_str(), a3.as_str()]);
        let arena_len = store.nodes.len();
        let (a4, _) = store.insert("t4", "fghij".into());
        assert!(store.get_mut(&a1).is_none());
        let ids: Vec<&str> = store.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec![a3.as_str(), a4.as_str()]);
        assert_eq!(store.nodes.len(), arena_len);
    }

    #[test]
    fn handle_line_bytes_rejects_invalid_utf8_and_parses_valid_utf8() {
        let bad = handle_line_bytes(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\xff}").unwrap();
        assert!(bad.contains("\"code\":-32600"), "{bad}");
        assert!(bad.contains("invalid UTF-8 line"), "{bad}");

        let ok = handle_line_bytes(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/list\"}").unwrap();
        assert_eq!(ok, handle_line(r#"{"jsonrpc":"2.0","id":7,"method":"tools/list"}"#).unwrap());
    }
}
