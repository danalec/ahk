// SPDX-License-Identifier: AGPL-3.0-only
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::Mutex;

static ENV_TURN: Mutex<()> = Mutex::new(());

fn ahk_exe() -> &'static str {
    env!("CARGO_BIN_EXE_ahk")
}

#[test]
fn gui_render_state_and_env_transitions() {
    use ahk::dialogs::{
        set_the_gui_is_headless, set_the_state_of_gui_render, the_gui_is_headless,
        the_state_of_gui_render, TheGuiRender,
    };

    let _turn = ENV_TURN.lock().unwrap_or_else(|p| p.into_inner());
    let prev_state = the_state_of_gui_render();
    let prev_env = std::env::var_os("AHK_HEADLESS_GUI");

    unsafe {
        std::env::remove_var("AHK_HEADLESS_GUI");
    }
    set_the_state_of_gui_render(TheGuiRender::Unsaid);
    assert!(!the_gui_is_headless());

    unsafe {
        std::env::set_var("AHK_HEADLESS_GUI", "1");
    }
    assert!(the_gui_is_headless());

    set_the_gui_is_headless(false);
    assert_eq!(the_state_of_gui_render(), TheGuiRender::Render);
    assert!(!the_gui_is_headless());

    set_the_gui_is_headless(true);
    assert_eq!(the_state_of_gui_render(), TheGuiRender::MemoryOnly);
    assert!(the_gui_is_headless());

    set_the_state_of_gui_render(prev_state);
    unsafe {
        if let Some(v) = prev_env {
            std::env::set_var("AHK_HEADLESS_GUI", v);
        } else {
            std::env::remove_var("AHK_HEADLESS_GUI");
        }
    }
}

#[test]
fn headless_gui_flag_keeps_gui_in_memory_and_reads_controls() {
    let tmp = std::env::temp_dir().join(format!("ahk-headless-gui-{}.ahk", std::process::id()));
    let script = concat!(
        "g := Gui(, \"Headless Title\")\n",
        "e := g.Add(\"Edit\", \"w200\", \"mem-value\")\n",
        "g.Show(\"w300 h200\")\n",
        "ToolTip(\"silent-tip\")\n",
        "MsgBox(\"silent-msg\")\n",
        "FileAppend(\"val=\" e.Value, \"*\")\n",
        "ExitApp()\n",
    );
    std::fs::write(&tmp, script).unwrap();

    let out = Command::new(ahk_exe())
        .args(["--headless-gui", "--auto-ok", "--timeout=5"])
        .arg(&tmp)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&tmp);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("val=mem-value"), "stdout={stdout}");
    assert!(stdout.contains("silent-msg"), "stdout={stdout}");
}

#[test]
fn debug_error_with_no_console_does_not_popup() {
    let tmp = std::env::temp_dir().join(format!("ahk-debug-nopop-{}.ahk", std::process::id()));
    std::fs::write(&tmp, "x := 1 / 0\n").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.set_read_timeout(Some(std::time::Duration::from_secs(5)));
        let mut r = BufReader::new(sock.try_clone().unwrap());
        let mut len_buf = Vec::new();
        let mut xml_buf = Vec::new();
        // Read initial `<len>\0<init xml>\0`
        if r.read_until(0, &mut len_buf).unwrap_or(0) > 0 {
            let _ = r.read_until(0, &mut xml_buf);
        }
        // Tell DBGp client to run past entry pause.
        let _ = sock.write_all(b"run -i 1\0");
        let _ = sock.flush();
        // Drain any remaining packets until process exits.
        for _ in 0..8 {
            xml_buf.clear();
            if r.read_until(0, &mut xml_buf).unwrap_or(0) == 0 {
                break;
            }
        }
    });

    let mut cmd = Command::new(ahk_exe());
    cmd.arg(format!("--debug=127.0.0.1:{port}")).arg(&tmp);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().unwrap();
    let _ = srv.join();
    let _ = std::fs::remove_file(&tmp);

    assert!(!out.status.success());
}

#[test]
fn mcp_run_keeps_gui_and_tooltip_in_memory() {
    let mut child = Command::new(ahk_exe())
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    writeln!(
        stdin,
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{\"protocolVersion\":\"2025-03-26\"}}}}"
    )
    .unwrap();
    let script = "g := Gui(, \"McpHidden\")\ne := g.Add(\"Edit\", , \"in-ram\")\ng.Show()\nToolTip(\"hidden-tip\")\nMsgBox(\"hidden-box\")\nFileAppend(\"ok=\" e.Value, \"*\")\n";
    let call = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"run\",\"arguments\":{{\"source\":{}}}}}}}",
        serde_json_escape(script)
    );
    writeln!(stdin, "{call}").unwrap();
    drop(stdin);

    let mut line1 = String::new();
    let mut line2 = String::new();
    reader.read_line(&mut line1).unwrap();
    reader.read_line(&mut line2).unwrap();
    let status = child.wait().unwrap();
    assert!(status.success());
    assert!(line2.contains("ok=in-ram"), "reply={line2}");
    assert!(line2.contains("hidden-box"), "reply={line2}");
}

fn serde_json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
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
