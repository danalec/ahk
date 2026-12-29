// SPDX-License-Identifier: AGPL-3.0-only
//! The run tool of the MCP: the dialogs of the machine answer themselves.
//!
//! The client of the MCP is a program, and nobody is in front of the machine
//! to click the box of a `MsgBox`. The run tool answers the dialogs, and the
//! text of the box still goes to the report, so the client reads what the
//! script showed.

use ahk_cli::mcp;

/// The text of the tool of a `tools/call`.
///
/// The `extra` is what the caller adds to the arguments of the tool, after
/// the source and the dialect.
fn the_text_of_the_tool(source: &str, name: &str, extra: &str) -> String {
    let request = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{{"source":{},"dialect":"v2"{extra}}}}}}}"#,
        the_json_string(source)
    );
    let answer = mcp::handle_line(&request).expect("the request has an answer");
    // The answer of the tool is the text of the content of it, and the
    // text is a JSON string of its own.
    let Some(start) = answer.find(r#""text":""#) else {
        return answer;
    };
    let rest = &answer[start + 8..];
    let mut out = String::new();
    let mut escaped = false;
    for c in rest.chars() {
        if escaped {
            out.push(c);
            escaped = false;
            continue;
        }
        match c {
            '\\' => {
                out.push(c);
                escaped = true;
            }
            '"' => break,
            c => out.push(c),
        }
    }
    out.replace("\\\"", "\"").replace("\\\\", "\\")
}

/// A string of JSON, with the quotes and the bars of it.
fn the_json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The dialog of a script answers itself, and the text of it goes to the
/// report.
#[test]
fn the_dialog_of_a_run_of_the_mcp_answers_itself() {
    let text = the_text_of_the_tool("MsgBox \"hello\"\n", "run", "");
    assert!(
        text.contains("hello"),
        "the text of the box is not in the report: {text}"
    );
    assert!(
        text.contains("\"ok\":true"),
        "the run did not finish: {text}"
    );
}

/// The client of the MCP may not ask for the real box: the posture of the
/// machine is the server's, the schema of the tools names no flag, and a
/// call that sends one is refused before the script is read.
///
/// WHY the window is not opened here: a case that asked for the real box
/// would put a dialog on the screen of the person that runs the suite, and
/// the suite does that on every push.
#[test]
fn the_client_of_the_mcp_may_not_ask_for_the_real_box() {
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let answer = mcp::handle_line(request).expect("the request has an answer");
    assert!(
        !answer.contains("auto_ok"),
        "the schema of the tools names the flag of the dialogs: {answer}"
    );
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"run","arguments":{"source":"MsgBox \"hi\"","dialect":"v2","auto_ok":false}}}"#;
    let answer = mcp::handle_line(request).expect("the request has an answer");
    assert!(
        answer.contains("\"code\":-32602"),
        "the call that asks for the real box was not refused: {answer}"
    );
}
