// SPDX-License-Identifier: AGPL-3.0-only
//! Gate tests for 3-Lite security hardening in `ahk-cli`:
//! - Elastic RAM parser & host-headroom resolver
//! - Sensitive environment variable filtering
//! - Bounded JSON-RPC line reader
//! - `#Include` directory confinement / denial
//! - `--serve` loopback guard & token-file handling

use std::io::Cursor;
use std::path::PathBuf;

use ahk_cli::{includes, mcp, sandbox, serve};

#[test]
fn elastic_memory_limit_parses_and_resolves() {
    assert_eq!(
        sandbox::parse_memory_limit_spec("auto").unwrap(),
        sandbox::MemoryLimitSpec::Auto
    );
    assert_eq!(
        sandbox::parse_memory_limit_spec("unlimited").unwrap(),
        sandbox::MemoryLimitSpec::Unlimited
    );
    assert_eq!(
        sandbox::parse_memory_limit_spec("75%").unwrap(),
        sandbox::MemoryLimitSpec::Percent(75)
    );
    assert_eq!(
        sandbox::parse_memory_limit_spec("4G").unwrap(),
        sandbox::MemoryLimitSpec::Bytes(4 * 1024 * 1024 * 1024)
    );
    assert!(sandbox::parse_memory_limit_spec("0%").is_err());
    assert!(sandbox::parse_memory_limit_spec("99%").is_err());
    assert!(sandbox::parse_memory_limit_spec("not-a-size").is_err());

    let auto_bytes = sandbox::resolve_elastic_memory_limit_bytes("auto");
    assert!(auto_bytes.is_some_and(|b| b >= 64 * 1024 * 1024));
    assert_eq!(sandbox::resolve_elastic_memory_limit_bytes("unlimited"), None);
    assert_eq!(
        sandbox::resolve_elastic_memory_limit_bytes("2G"),
        Some(2 * 1024 * 1024 * 1024)
    );
}

#[test]
fn sensitive_env_names_are_filtered() {
    assert!(sandbox::is_sensitive_env_name("AHK_MCP_TOKEN"));
    assert!(sandbox::is_sensitive_env_name("ahk_mcp_token"));
    assert!(sandbox::is_sensitive_env_name("OPENAI_API_KEY"));
    assert!(sandbox::is_sensitive_env_name("AWS_SECRET_ACCESS_KEY"));
    assert!(sandbox::is_sensitive_env_name("MY_CUSTOM_SECRET"));
    assert!(sandbox::is_sensitive_env_name("GITHUB_TOKEN"));

    assert!(!sandbox::is_sensitive_env_name("PATH"));
    assert!(!sandbox::is_sensitive_env_name("TEMP"));
    assert!(!sandbox::is_sensitive_env_name("USERPROFILE"));
    assert!(!sandbox::is_sensitive_env_name("AHK_MCP_DIALOGS"));
}

#[test]
fn read_line_bounded_rejects_oversized_frames() {
    let mut r = Cursor::new(b"{\"ok\":true}\n".to_vec());
    let mut out = String::new();
    assert!(sandbox::read_line_bounded(&mut r, 1024, &mut out).unwrap());
    assert_eq!(out, "{\"ok\":true}");
    assert!(!sandbox::read_line_bounded(&mut r, 1024, &mut out).unwrap());

    let big = "a".repeat(256) + "\n";
    let mut r_big = Cursor::new(big.into_bytes());
    let err = sandbox::read_line_bounded(&mut r_big, 64, &mut out).unwrap_err();
    assert!(err.contains("maximum frame size"), "{err}");
}

#[test]
fn include_policy_blocks_escape_and_allows_inside_root() {
    let base = std::env::temp_dir().join(format!("ahk-inc-3lite-{}", std::process::id()));
    let root = base.join("proj");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&root).unwrap();
    let inside = root.join("helper.ahk");
    let outside = base.join("secret.ahk");
    std::fs::write(&inside, "x := 42\n").unwrap();
    std::fs::write(&outside, "secret := 99\n").unwrap();

    // Allowed inside root
    let ok_res = includes::with_include_policy(
        includes::IncludePolicy::ConfineTo(root.clone()),
        || includes::read_script_file(&inside),
    );
    assert!(ok_res.is_ok(), "{ok_res:?}");

    // Blocked outside root (e.g. ..\secret.ahk)
    let esc_path = root.join("..").join("secret.ahk");
    let esc_res = includes::with_include_policy(
        includes::IncludePolicy::ConfineTo(root.clone()),
        || includes::read_script_file(&esc_path),
    );
    assert!(
        esc_res.as_ref().is_err_and(|e| e.contains("escapes allowed root")),
        "{esc_res:?}"
    );

    // DenyAll blocks even inside root
    let deny_res = includes::with_include_policy(includes::IncludePolicy::DenyAll, || {
        includes::read_script_file(&inside)
    });
    assert!(
        deny_res.as_ref().is_err_and(|e| e.contains("AHK_MCP_NO_INCLUDE")),
        "{deny_res:?}"
    );

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn serve_refuses_non_loopback_without_opt_in() {
    let res = serve::serve_with_the_token("0.0.0.0:7739", Some("tok123".to_string()));
    assert!(
        res.as_ref().is_err_and(|e| e.contains("AHK_MCP_ALLOW_REMOTE")),
        "{res:?}"
    );
}

#[test]
fn mcp_check_respects_default_include_confinement() {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let parent_secret = cwd.join("..").join("Cargo.toml");
    let req = format!(
        r##"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"check","arguments":{{"source":"#Include {}"}}}}}}"##,
        parent_secret.to_string_lossy().replace('\\', "\\\\")
    );
    let ans = mcp::handle_line(&req).unwrap();
    assert!(
        ans.contains("escapes allowed root") || ans.contains("cannot be opened"),
        "unexpected answer: {ans}"
    );
}
