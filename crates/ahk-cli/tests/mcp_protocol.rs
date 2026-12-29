// SPDX-License-Identifier: AGPL-3.0-only
//! The protocol of the MCP server: the errors of the JSON-RPC, the schemas
//! of the tools, and the answers of the tools.
//!
//! WHY the cases are here and not in the module: the server is the
//! contract of a client, and a client that hangs on a malformed line or
//! that is refused a call it made is a client that cannot work. Every
//! case here is a thing a client does.

use ahk_cli::json::{self, Read};
use ahk_cli::mcp;

/// The answer of the server to a line.
fn the_answer(line: &str) -> String {
    mcp::handle_line(line).expect("the request has an answer")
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

/// The call of a tool, with the arguments of it.
fn the_call(name: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments}}}}}"#
    )
}

/// The text of the answer of a tool: the JSON of it, as the model reads
/// it.
///
/// WHY the dialect is not in the call: a script that names its dialect in
/// its `#Requires` is parsed in it, and a call that named one would hide
/// the dialect of the script.
fn the_text_of_the_tool(source: &str, name: &str, extra: &str) -> String {
    let request = the_call(
        name,
        &format!(r#"{{"source":{}{extra}}}"#, the_json_string(source)),
    );
    let answer = the_answer(&request);
    let read = json::read(&answer).expect("the answer is JSON");
    let content = read.get("result").and_then(|r| r.get("content")).expect("the content");
    let first = content.array().first().expect("the content of the tool");
    first
        .field_text("text")
        .expect("the text of the tool")
        .to_string()
}

/// The answer of a tool, read as JSON.
fn the_json_of_the_tool(source: &str, name: &str, extra: &str) -> Read {
    let text = the_text_of_the_tool(source, name, extra);
    json::read(&text).expect("the text of the tool is JSON")
}

/// The list of the tools of the server.
fn the_tools() -> Read {
    let answer = the_answer(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
    let read = json::read(&answer).expect("the answer is JSON");
    read.get("result").expect("the result").clone()
}

/// The tool of the list with the name of it.
fn the_tool(name: &str) -> Read {
    let tools = the_tools();
    let list = tools.get("tools").expect("the tools").array().to_vec();
    list.into_iter()
        .find(|tool| tool.field_text("name") == Some(name))
        .unwrap_or_else(|| panic!("the tool {name} is not in the list"))
}

/// A line that is not JSON is a parse error: the client that waits for an
/// answer that never comes is a client that hangs.
#[test]
fn a_line_that_is_not_json_is_a_parse_error() {
    let answer = the_answer("{not json");
    assert!(answer.contains("\"code\":-32700"), "the answer is {answer}");
    assert!(
        answer.contains("\"message\":\"Parse error\""),
        "the answer is {answer}"
    );
}

/// A line of JSON that is not an object is not a request.
#[test]
fn a_line_that_is_not_an_object_is_an_invalid_request() {
    let answer = the_answer("[1,2,3]");
    assert!(answer.contains("\"code\":-32600"), "the answer is {answer}");
}

/// A line that holds a request and something else after it is not a
/// request: the whole line has to be one request.
#[test]
fn a_line_with_something_else_after_the_request_is_a_parse_error() {
    let answer = the_answer(r#"{"jsonrpc":"2.0","id":1,"method":"ping"} and then some"#);
    assert!(answer.contains("\"code\":-32700"), "the answer is {answer}");
}

/// A request without a method is not a request.
#[test]
fn a_request_without_a_method_is_an_invalid_request() {
    let answer = the_answer(r#"{"jsonrpc":"2.0","id":1}"#);
    assert!(answer.contains("\"code\":-32600"), "the answer is {answer}");
}

/// A notification has no answer: a notification is a message, and a
/// message is not answered.
#[test]
fn a_notification_gets_no_answer() {
    assert!(mcp::handle_line(r#"{"jsonrpc":"2.0","method":"ping"}"#).is_none());
}

/// A method nobody implements is a method not found.
#[test]
fn an_unknown_method_is_a_method_not_found() {
    let answer = the_answer(r#"{"jsonrpc":"2.0","id":1,"method":"no/such/method"}"#);
    assert!(answer.contains("\"code\":-32601"), "the answer is {answer}");
}

/// A call without the name of a tool is a call with parameters nobody can
/// use.
#[test]
fn a_call_without_a_name_is_invalid_params() {
    let answer = the_answer(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#);
    assert!(answer.contains("\"code\":-32602"), "the answer is {answer}");
}

/// A tool nobody implements is the error of the tool and not of the
/// protocol: the request was well formed, and the answer says which tool
/// is missing.
#[test]
fn an_unknown_tool_is_the_error_of_the_tool() {
    let answer = the_answer(&the_call("nosuchtool", "{}"));
    assert!(answer.contains("\"isError\":true"), "the answer is {answer}");
    assert!(answer.contains("nosuchtool"), "the answer is {answer}");
}

/// A dialect the tree does not speak is a refusal: a client that asked
/// for one and got the v2 would not know that it got the v2.
#[test]
fn an_unknown_dialect_is_invalid_params() {
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"check","arguments":{"source":"x := 1","dialect":"v3"}}}"#;
    let answer = the_answer(request);
    assert!(answer.contains("\"code\":-32602"), "the answer is {answer}");
    assert!(answer.contains("v2.1"), "the answer is {answer}");
}

/// A call that wants a script and does not bring one is a call with
/// parameters nobody can use.
#[test]
fn a_call_without_a_script_is_invalid_params() {
    let answer = the_answer(&the_call("check", "{}"));
    assert!(answer.contains("\"code\":-32602"), "the answer is {answer}");
}

/// The empty source is a script that does nothing, and it is not a call
/// without a script.
#[test]
fn the_empty_source_is_a_script() {
    let answer = the_answer(&the_call("check", r#"{"source":""}"#));
    assert!(!answer.contains("-32602"), "the answer is {answer}");
    let text = the_text_of_the_tool("", "check", "");
    let read = json::read(&text).expect("the text of the tool is JSON");
    assert_eq!(read.get("ok").and_then(Read::as_bool), Some(true));
}

/// The schema of each tool is its own: the `surface` wants no source, and
/// a client that validates the arguments against a schema that asks for
/// one refuses the call.
#[test]
fn the_schema_of_the_surface_asks_for_no_source() {
    let tool = the_tool("surface");
    let schema = tool.get("inputSchema").expect("the schema");
    let properties = schema.get("properties").expect("the properties");
    assert!(
        properties.get("source").is_none(),
        "the surface asks for a source: {properties:?}"
    );
    assert!(
        schema.get("anyOf").is_none(),
        "the surface asks for a script: {schema:?}"
    );
    assert!(
        properties.get("name").is_some(),
        "the surface does not name a name: {properties:?}"
    );
}

/// The `check` does not run the script, and the flag of the dialogs is
/// not its argument.
#[test]
fn the_schema_of_the_check_offers_no_flag_of_the_dialogs() {
    let tool = the_tool("check");
    let schema = tool.get("inputSchema").expect("the schema");
    let properties = schema.get("properties").expect("the properties");
    assert!(
        properties.get("auto_ok").is_none(),
        "the check offers the flag of the dialogs: {properties:?}"
    );
    assert!(
        properties.get("timeout").is_none(),
        "the check offers the timeout of a run: {properties:?}"
    );
}

/// The `run` takes no budget and no flag of the dialogs: the posture of
/// the machine is the server's, and a call that could turn the dialogs off
/// could put a modal box on the desktop and leave a run waiting for a
/// click. It asks for the source, and it has one shape of call.
#[test]
fn the_schema_of_the_run_offers_neither_the_timeout_nor_the_flag() {
    let tool = the_tool("run");
    let schema = tool.get("inputSchema").expect("the schema");
    let properties = schema.get("properties").expect("the properties");
    for argument in ["timeout", "auto_ok"] {
        assert!(
            properties.get(argument).is_none(),
            "the run offers {argument}: {properties:?}"
        );
    }
    assert!(
        schema.get("oneOf").is_none(),
        "the run has two shapes of call: {schema:?}"
    );
    assert!(
        schema.get("anyOf").is_none(),
        "the run asks for a path as well: {schema:?}"
    );
    let required = schema.get("required").expect("the required").array();
    assert_eq!(required.first().and_then(Read::as_str), Some("source"));
    assert!(
        properties.get("args").is_some(),
        "the run does not offer the arguments of the script: {properties:?}"
    );
    // The `path` is offered: it names the place of the script, and the
    // text of the script is still the `source`.
    assert!(
        properties.get("path").is_some(),
        "the run does not offer the path: {properties:?}"
    );
}

/// The arguments of the script reach the script as `A_Args`.
#[test]
fn the_arguments_of_a_call_reach_the_script() {
    let answer = the_json_of_the_tool(
        "FileAppend(\"n=\" A_Args.Length \" first=\" A_Args[1], \"*\")",
        "run",
        r#","args":["one","two"]"#,
    );
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(true));
    assert_eq!(
        answer
            .get("output")
            .and_then(|output| output.array().first())
            .and_then(Read::as_str),
        Some("n=2 first=one")
    );
}

/// A parameter that was taken away is refused whatever the call carries
/// beside it, and the refusal comes before the script is read -- a script
/// that does not load is refused the same way.
#[test]
fn a_parameter_that_was_taken_away_is_refused() {
    for extra in [
        r#","auto_ok":true"#,
        r#","timeout":5"#,
        r#","args":["one"],"auto_ok":true"#,
        r#","args":[],"timeout":0"#,
    ] {
        let request = the_call("run", &format!(r#"{{"source":"x := (1 +"{extra}}}"#));
        let answer = the_answer(&request);
        assert!(
            answer.contains("\"code\":-32602"),
            "the call was not refused: {request} -> {answer}"
        );
        assert!(
            answer.contains("the server does not take"),
            "the refusal does not say why: {request} -> {answer}"
        );
    }
}

/// The `args` of a call are an array of strings: anything else is refused,
/// and it is not read as "the script has no arguments".
#[test]
fn args_that_are_not_an_array_of_strings_are_refused() {
    for args in [r#""one""#, "[1]", r#"["one",null]"#, "{}"] {
        let answer = the_answer(&the_call(
            "run",
            &format!(r#"{{"source":"x := 1","args":{args}}}"#),
        ));
        assert!(
            answer.contains("\"code\":-32602"),
            "the args {args} were not refused: {answer}"
        );
        assert!(
            answer.contains("an array of strings"),
            "the refusal does not say why: {answer}"
        );
    }
}

/// The `v1` takes the arguments of the script, and it has no automatic
/// parameter of its own.
#[test]
fn the_v1_takes_the_arguments_of_the_script() {
    let tool = the_tool("v1");
    let schema = tool.get("inputSchema").expect("the schema");
    let args = schema
        .get("properties")
        .and_then(|properties| properties.get("args"))
        .expect("the args of the v1");
    assert_eq!(args.field_text("type"), Some("array"));
    assert!(
        schema.get("oneOf").is_none(),
        "the v1 has two shapes of call: {schema:?}"
    );
}

/// Every tool says that its answer is an object of the tree.
#[test]
fn every_tool_says_that_its_answer_is_an_object() {
    for name in ["check", "run", "surface", "v1", "diff"] {
        let tool = the_tool(name);
        assert!(
            tool.get("outputSchema").is_some(),
            "the tool {name} does not say what its answer is"
        );
    }
}

/// The version of the client is echoed when the server speaks it.
#[test]
fn initialize_echoes_a_version_the_server_speaks() {
    let answer = the_answer(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
    );
    assert!(
        answer.contains("\"protocolVersion\":\"2025-03-26\""),
        "the answer is {answer}"
    );
}

/// A version the server does not speak gets the version of the server.
#[test]
fn initialize_answers_with_its_own_version_for_one_it_does_not_speak() {
    let answer = the_answer(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
    );
    assert!(
        answer.contains("\"protocolVersion\":\"2025-06-18\""),
        "the answer is {answer}"
    );
}

/// The answer of a tool is the text of it and the same answer as data.
#[test]
fn the_answer_of_a_tool_carries_the_structured_content() {
    let answer = the_answer(&the_call("check", r#"{"source":"x := 1"}"#));
    assert!(
        answer.contains("\"structuredContent\":"),
        "the answer is {answer}"
    );
    assert!(answer.contains("\"isError\":false"), "the answer is {answer}");
}

/// The answer of a check says which dialect parsed the script: the same
/// source is a script of the v1 and a script of the v2, and the client
/// has to know which one it got.
#[test]
fn the_answer_of_a_check_names_the_dialect() {
    let answer = the_json_of_the_tool("x := 1", "check", "");
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(true));
    assert_eq!(answer.field_text("dialect"), Some("v2"));
}

/// The script that names its dialect is parsed in it.
#[test]
fn the_check_of_a_script_that_names_its_dialect_says_it() {
    let answer = the_json_of_the_tool("#Requires AutoHotkey v1.1\nx := 1", "check", "");
    assert_eq!(answer.field_text("dialect"), Some("v1"));
}

/// The answer of a run says which dialect ran the script.
#[test]
fn the_answer_of_a_run_names_the_dialect() {
    let answer = the_json_of_the_tool("x := 1", "run", "");
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(true));
    assert_eq!(answer.field_text("dialect"), Some("v2"));
}

/// The answer of a check that fails says where the script fails.
#[test]
fn the_check_of_a_script_that_does_not_load_says_where() {
    let answer = the_json_of_the_tool("x := (1 +", "check", "");
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(false));
    assert!(answer.field_text("error").is_some(), "{answer:?}");
    assert!(answer.get("line").and_then(Read::as_i64).is_some(), "{answer:?}");
    assert!(answer.get("column").and_then(Read::as_i64).is_some(), "{answer:?}");
}

/// The surface says what the tree does with one name of it.
#[test]
fn the_surface_of_a_name_says_the_state_of_it() {
    let answer = the_json_of_the_tool("", "surface", r#","name":"StrLen""#);
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(true));
    assert_eq!(answer.field_text("name"), Some("StrLen"));
    assert_eq!(answer.field_text("state"), Some("value"));
}

/// The surface of a name that is not there says so.
#[test]
fn the_surface_of_a_name_that_is_not_there_says_so() {
    let answer = the_json_of_the_tool("", "surface", r#","name":"NoSuchName""#);
    assert_eq!(answer.get("ok").and_then(Read::as_bool), Some(false));
    assert!(answer.field_text("error").is_some(), "{answer:?}");
}

/// The summary of the surface is the count of the names of the dialect.
#[test]
fn the_surface_says_how_many_names_the_dialect_has() {
    let answer = the_json_of_the_tool("", "surface", "");
    assert!(answer.get("total").and_then(Read::as_i64).unwrap_or(0) > 100);
    assert_eq!(answer.field_text("dialect"), Some("v2"));
}

/// A call that brings a path and no source is refused: the `path` names
/// the place of a script, and the text of the script is still the
/// `source` -- the server reads no file for a client, so a call cannot
/// make it read one.
#[test]
fn a_call_that_brings_a_path_without_a_source_is_refused() {
    let dir = std::env::temp_dir().join(format!("ahk-mcp-path-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the directory of the test");
    let script = dir.join("script.ahk");
    std::fs::write(&script, "x := 1\n").expect("the script of the test");
    for name in ["check", "run", "v1", "diff"] {
        let request = the_call(
            name,
            &format!(r#"{{"path":{}}}"#, the_json_string(&script.to_string_lossy())),
        );
        let answer = the_answer(&request);
        assert!(
            answer.contains("\"code\":-32602"),
            "the {name} read the file of the call: {request} -> {answer}"
        );
        assert!(
            answer.contains("the call wants a script"),
            "the refusal does not name the path: {request} -> {answer}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tree and the v1 answer about the same script: the v1 side of the
/// diff is the script with the includes of it in place, and not the
/// source as it was sent.
#[test]
fn the_diff_gives_the_two_answers_side_by_side() {
    let answer = the_json_of_the_tool("BoxEx(_this, params*)", "diff", "");
    assert!(answer.get("tree").is_some(), "{answer:?}");
    assert!(answer.get("v1").is_some(), "{answer:?}");
    let tree = answer.get("tree").expect("the tree");
    assert_eq!(tree.field_text("dialect"), Some("v2"));
}

/// The budget of a run is the one of the server: a run that ends inside
/// it answers, and a call cannot name a budget of its own.
#[test]
fn a_run_that_ends_inside_the_budget_of_the_server_answers() {
    let answer = the_json_of_the_tool("Sleep(200)\nx := 1", "run", "");
    assert_eq!(
        answer.get("ok").and_then(Read::as_bool),
        Some(true),
        "the run of the script did not finish: {answer:?}"
    );
}
