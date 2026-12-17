// SPDX-License-Identifier: Apache-2.0
//! Tests for rgx 0.2.0-style AI-agent & MCP workflows in `ahk-cli`:
//! - `initialize` capabilities (`prompts`, `resources`, `tools`) & `instructions`
//! - `prompts/list` & `prompts/get`
//! - `resources/list` & `resources/read` (`ahk://guide/optimal-usage`, `ahk://security/policy`)
//! - `ArtifactStore` automatic spilling + `artifact_query` (`list`, `stats`, `slice`, `search`) + `inline: true`
//! - `--mcp-config` rendering & CLI integration

use std::process::Command;

use ahk::json::{self, Read};
use ahk_cli::mcp;

fn rpc(req: &str) -> Read {
    let ans = mcp::handle_line(req).expect("JSON-RPC response");
    json::read(&ans).expect("valid JSON-RPC response")
}

#[test]
fn initialize_advertises_prompts_resources_tools_and_optimal_instructions() {
    let parsed = rpc(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
    );
    let result = parsed.get("result").expect("result");
    let caps = result.get("capabilities").expect("capabilities");
    assert!(caps.get("tools").is_some(), "missing tools capability: {parsed:?}");
    assert!(caps.get("prompts").is_some(), "missing prompts capability: {parsed:?}");
    assert!(caps.get("resources").is_some(), "missing resources capability: {parsed:?}");

    let instructions = result
        .field_text("instructions")
        .expect("instructions text");
    assert!(instructions.contains("artifact_query"), "{instructions}");
    assert!(instructions.contains("ahk://guide/optimal-usage"), "{instructions}");
    assert!(instructions.contains("ahk://security/policy"), "{instructions}");
}

#[test]
fn tools_list_includes_artifact_query_and_inline_flag() {
    let parsed = rpc(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    let tools = parsed
        .get("result")
        .and_then(|r| r.get("tools"))
        .expect("tools")
        .array();
    assert_eq!(tools.len(), 7, "expected 7 MCP tools, got {}", tools.len());

    let names: Vec<&str> = tools.iter().filter_map(|t| t.field_text("name")).collect();
    for expected in ["check", "symbols", "run", "surface", "v1", "diff", "artifact_query"] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }

    for t in tools {
        let tname = t.field_text("name").unwrap_or("");
        assert!(
            t.get("outputSchema").is_some(),
            "tool {tname} missing outputSchema"
        );
        if matches!(tname, "run" | "surface" | "v1" | "diff") {
            let props = t
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .expect("properties");
            assert!(
                props.get("inline").is_some(),
                "tool {tname} missing inline property"
            );
        }
    }
}

#[test]
fn prompts_list_and_get_substitute_arguments_and_reject_unknown() {
    let listed = rpc(r#"{"jsonrpc":"2.0","id":10,"method":"prompts/list"}"#);
    let prompts = listed
        .get("result")
        .and_then(|r| r.get("prompts"))
        .expect("prompts")
        .array();
    let names: Vec<&str> = prompts.iter().filter_map(|p| p.field_text("name")).collect();
    assert_eq!(names, ["debug-script", "check-parity", "port-v1-to-v2"]);

    let debug_res = rpc(
        r#"{"jsonrpc":"2.0","id":11,"method":"prompts/get","params":{"name":"debug-script","arguments":{"symptom":"UnsetError in callback","dialect":"h2"}}}"#,
    );
    let debug_text = debug_res
        .get("result")
        .and_then(|r| r.get("messages"))
        .and_then(|m| m.array().first())
        .and_then(|m| m.get("content"))
        .and_then(|c| c.field_text("text"))
        .expect("debug-script message text");
    assert!(debug_text.contains("UnsetError in callback"), "{debug_text}");
    assert!(debug_text.contains("\"h2\""), "{debug_text}");
    assert!(debug_text.contains("artifact_query"), "{debug_text}");

    let parity_res = rpc(
        r#"{"jsonrpc":"2.0","id":12,"method":"prompts/get","params":{"name":"check-parity","arguments":{"feature":"StrSplit","dialect":"v2.1"}}}"#,
    );
    let parity_text = parity_res
        .get("result")
        .and_then(|r| r.get("messages"))
        .and_then(|m| m.array().first())
        .and_then(|m| m.get("content"))
        .and_then(|c| c.field_text("text"))
        .expect("check-parity text");
    assert!(parity_text.contains("StrSplit"), "{parity_text}");
    assert!(parity_text.contains("v2.1"), "{parity_text}");

    let port_res = rpc(
        r#"{"jsonrpc":"2.0","id":13,"method":"prompts/get","params":{"name":"port-v1-to-v2","arguments":{"goal":"convert GUI script","source":"Gui, Add, Text,, Hi"}}}"#,
    );
    let port_text = port_res
        .get("result")
        .and_then(|r| r.get("messages"))
        .and_then(|m| m.array().first())
        .and_then(|m| m.get("content"))
        .and_then(|c| c.field_text("text"))
        .expect("port-v1-to-v2 text");
    assert!(port_text.contains("convert GUI script"), "{port_text}");
    assert!(port_text.contains("Gui, Add, Text,, Hi"), "{port_text}");

    let bad = rpc(
        r#"{"jsonrpc":"2.0","id":14,"method":"prompts/get","params":{"name":"nonexistent"}}"#,
    );
    assert_eq!(
        bad.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Read::as_i64),
        Some(-32602)
    );

    let missing_name = rpc(r#"{"jsonrpc":"2.0","id":15,"method":"prompts/get","params":{}}"#);
    assert_eq!(
        missing_name
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Read::as_i64),
        Some(-32602)
    );
}

#[test]
fn resources_list_and_read_return_guide_and_live_security_policy() {
    let listed = rpc(r#"{"jsonrpc":"2.0","id":20,"method":"resources/list"}"#);
    let resources = listed
        .get("result")
        .and_then(|r| r.get("resources"))
        .expect("resources")
        .array();
    let uris: Vec<&str> = resources.iter().filter_map(|r| r.field_text("uri")).collect();
    assert_eq!(uris, ["ahk://guide/optimal-usage", "ahk://security/policy"]);

    let guide = rpc(
        r#"{"jsonrpc":"2.0","id":21,"method":"resources/read","params":{"uri":"ahk://guide/optimal-usage"}}"#,
    );
    let guide_text = guide
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.array().first())
        .and_then(|item| item.field_text("text"))
        .expect("guide markdown");
    assert!(guide_text.contains("Decision Tree"), "{guide_text}");
    assert!(guide_text.contains("artifact_query"), "{guide_text}");

    let policy = rpc(
        r#"{"jsonrpc":"2.0","id":22,"method":"resources/read","params":{"uri":"ahk://security/policy"}}"#,
    );
    let policy_text = policy
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.array().first())
        .and_then(|item| item.field_text("text"))
        .expect("policy json text");
    let policy_json = json::read(policy_text).expect("valid policy json");
    assert_eq!(
        policy_json.get("scriptViaSourceOnly").and_then(Read::as_bool),
        Some(true)
    );
    assert!(policy_json.field_text("includePolicy").is_some());
    assert!(
        policy_json
            .get("maxInlineBytes")
            .and_then(Read::as_i64)
            .unwrap_or(0)
            >= 1024
    );
    assert!(
        policy_json
            .get("maxArtifactBytes")
            .and_then(Read::as_i64)
            .unwrap_or(0)
            >= 65536
    );
    let refused = policy_json
        .get("refusedParameters")
        .expect("refusedParameters")
        .array();
    let refused_strs: Vec<&str> = refused.iter().filter_map(Read::as_str).collect();
    assert_eq!(refused_strs, ["path", "auto_ok", "timeout"]);

    let unknown = rpc(
        r#"{"jsonrpc":"2.0","id":23,"method":"resources/read","params":{"uri":"ahk://nope"}}"#,
    );
    assert_eq!(
        unknown
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Read::as_i64),
        Some(-32602)
    );
}

#[test]
fn large_run_spills_to_artifact_store_and_artifact_query_works_end_to_end() {
    let source = concat!(
        "Loop 450 {\n",
        "    if (A_Index == 237)\n",
        "        MsgBox(\"NEEDLE_ALPHA_MARKER_237\")\n",
        "    else\n",
        "        MsgBox(\"row_payload_value_\" A_Index)\n",
        "}\n"
    );
    let mut src_json = String::new();
    json::write_text(&mut src_json, source);

    let call_req = format!(
        r#"{{"jsonrpc":"2.0","id":30,"method":"tools/call","params":{{"name":"run","arguments":{{"source":{src_json},"dialect":"v2"}}}}}}"#
    );
    let resp = rpc(&call_req);
    let sc = resp
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .expect("structuredContent on spilled result");
    assert_eq!(
        sc.get("spilled").and_then(Read::as_bool),
        Some(true),
        "expected oversized run report to spill: {sc:?}"
    );
    let art_id = sc
        .field_text("artifactId")
        .expect("artifactId")
        .to_string();
    assert!(art_id.starts_with("art-"), "unexpected id: {art_id}");
    let total_lines = sc
        .get("totalLines")
        .and_then(Read::as_i64)
        .unwrap_or(0);
    assert!(total_lines > 10, "expected pretty-formatted lines, got {total_lines}");

    // mode="list"
    let list_res = rpc(
        r#"{"jsonrpc":"2.0","id":31,"method":"tools/call","params":{"name":"artifact_query","arguments":{"mode":"list"}}}"#,
    );
    let list_sc = list_res
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .expect("list structuredContent");
    assert_eq!(list_sc.get("ok").and_then(Read::as_bool), Some(true));
    assert_eq!(list_sc.field_text("mode"), Some("list"));
    let artifacts = list_sc.get("artifacts").expect("artifacts").array();
    assert!(
        artifacts.iter().any(|a| a.field_text("id") == Some(&art_id)),
        "artifact {art_id} missing from list: {artifacts:?}"
    );

    // mode="stats" (also default when id is supplied without mode)
    let stats_req = format!(
        r#"{{"jsonrpc":"2.0","id":32,"method":"tools/call","params":{{"name":"artifact_query","arguments":{{"id":"{art_id}"}}}}}}"#
    );
    let stats_res = rpc(&stats_req);
    let stats_sc = stats_res
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .expect("stats structuredContent");
    assert_eq!(stats_sc.field_text("mode"), Some("stats"));
    assert!(stats_sc.get("bytes").and_then(Read::as_i64).unwrap_or(0) > 16384);
    assert!(stats_sc.get("lines").and_then(Read::as_i64).unwrap_or(0) > 10);

    // mode="slice"
    let slice_req = format!(
        r#"{{"jsonrpc":"2.0","id":33,"method":"tools/call","params":{{"name":"artifact_query","arguments":{{"id":"{art_id}","mode":"slice","offset":0,"limit":10}}}}}}"#
    );
    let slice_res = rpc(&slice_req);
    let slice_sc = slice_res
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .expect("slice structuredContent");
    let lines = slice_sc.get("lines").expect("lines").array();
    assert_eq!(lines.len(), 10);
    assert!(lines[0].as_str().unwrap_or("").starts_with("1: "));
    assert!(lines[9].as_str().unwrap_or("").starts_with("10: "));

    // mode="search" (literal, case_insensitive, regex)
    for extra in [
        r#""query":"NEEDLE_ALPHA_MARKER_237""#,
        r#""query":"needle_alpha_marker_237","case_insensitive":true"#,
        r#""query":"NEEDLE_ALPHA_\\w+_237","regex":true"#,
    ] {
        let s_req = format!(
            r#"{{"jsonrpc":"2.0","id":34,"method":"tools/call","params":{{"name":"artifact_query","arguments":{{"id":"{art_id}","mode":"search",{extra}}}}}}}"#
        );
        let s_res = rpc(&s_req);
        let s_sc = s_res
            .get("result")
            .and_then(|r| r.get("structuredContent"))
            .expect("search structuredContent");
        assert!(
            s_sc.get("matchCount").and_then(Read::as_i64).unwrap_or(0) >= 1,
            "expected match for {extra}: {s_sc:?}"
        );
    }

    // Re-run with inline=true returns unspilled report directly
    let inline_req = format!(
        r#"{{"jsonrpc":"2.0","id":35,"method":"tools/call","params":{{"name":"run","arguments":{{"source":{src_json},"dialect":"v2","inline":true}}}}}}"#
    );
    let inline_res = rpc(&inline_req);
    let inline_sc = inline_res
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .expect("inline structuredContent");
    assert_eq!(inline_sc.get("ok").and_then(Read::as_bool), Some(true));
    assert!(inline_sc.get("spilled").is_none());

    // Error handling
    let unknown_id = rpc(
        r#"{"jsonrpc":"2.0","id":36,"method":"tools/call","params":{"name":"artifact_query","arguments":{"id":"art-999999","mode":"stats"}}}"#,
    );
    assert_eq!(
        unknown_id
            .get("result")
            .and_then(|r| r.get("isError"))
            .and_then(Read::as_bool),
        Some(true)
    );

    let invalid_mode = rpc(
        r#"{"jsonrpc":"2.0","id":37,"method":"tools/call","params":{"name":"artifact_query","arguments":{"id":"art-0001","mode":"bogus"}}}"#,
    );
    assert_eq!(
        invalid_mode
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Read::as_i64),
        Some(-32602)
    );

    let missing_query = rpc(
        r#"{"jsonrpc":"2.0","id":38,"method":"tools/call","params":{"name":"artifact_query","arguments":{"id":"art-0001","mode":"search"}}}"#,
    );
    assert_eq!(
        missing_query
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Read::as_i64),
        Some(-32602)
    );
}

#[test]
fn render_mcp_config_and_cli_smoke_cover_all_clients() {
    for client in ["claude", "cursor", "antigravity", "json"] {
        let out = mcp::render_mcp_config(client, false, Some("/usr/local/bin/ahk")).unwrap();
        let parsed = json::read(&out).expect("valid mcpServers json");
        let server = parsed
            .get("mcpServers")
            .and_then(|m| m.get("ahk"))
            .expect("mcpServers.ahk");
        assert_eq!(server.field_text("command"), Some("/usr/local/bin/ahk"));
    }

    let vscode = mcp::render_mcp_config("vscode", false, Some("/usr/local/bin/ahk")).unwrap();
    let vscode_json = json::read(&vscode).expect("valid vscode json");
    assert_eq!(
        vscode_json
            .get("servers")
            .and_then(|s| s.get("ahk"))
            .and_then(|a| a.field_text("type")),
        Some("stdio")
    );

    let codex = mcp::render_mcp_config("codex", false, Some("/usr/local/bin/ahk")).unwrap();
    assert!(codex.contains("[mcp_servers.ahk]"), "{codex}");
    assert!(codex.contains("args = [\"--mcp\"]"), "{codex}");

    let codex_json_str =
        mcp::render_mcp_config("codex", true, Some("/usr/local/bin/ahk")).unwrap();
    let codex_json = json::read(&codex_json_str).expect("valid codex json wrapper");
    assert_eq!(codex_json.field_text("format"), Some("toml"));

    let all_text = mcp::render_mcp_config("all", false, Some("/usr/local/bin/ahk")).unwrap();
    assert!(all_text.contains("Claude Code"), "{all_text}");
    assert!(all_text.contains("Antigravity"), "{all_text}");
    assert!(all_text.contains("[mcp_servers.ahk]"), "{all_text}");

    let all_json_str = mcp::render_mcp_config("all", true, Some("/usr/local/bin/ahk")).unwrap();
    let all_json = json::read(&all_json_str).expect("valid all json");
    assert!(all_json.get("claude").is_some());
    assert!(all_json.get("vscode").is_some());
    assert!(all_json.get("codex").is_some());

    let bogus = mcp::render_mcp_config("bogus", false, Some("ahk")).unwrap_err();
    assert!(bogus.contains("unsupported client"), "{bogus}");

    // CLI binary smoke tests
    let bin = env!("CARGO_BIN_EXE_ahk");
    for (args, expected_code) in [
        (&["--mcp-config", "claude"][..], 0),
        (&["--mcp-config", "vscode"][..], 0),
        (&["--mcp-config", "codex"][..], 0),
        (&["--mcp-config", "all", "--json"][..], 0),
        (&["--mcp-config", "bogus"][..], 2),
    ] {
        let output = Command::new(bin).args(args).output().expect("run ahk binary");
        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        if expected_code == 0 {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if args.contains(&"codex") {
                assert!(stdout.contains("[mcp_servers.ahk]"), "{stdout}");
            } else {
                json::read(&stdout).expect("stdout must be valid JSON");
            }
        }
    }
}
