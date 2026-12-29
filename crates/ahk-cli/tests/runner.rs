//! The runner: a script on stdin, a report on stdout.
//!
//! These are the cases of the archived Python runner, ported, and the two
//! the archive does not have: the exit codes of the process, and the pid
//! file that makes a runaway script stoppable from outside.
//!
//! The runner is what runs on the lab box. Here the box is a fake: the
//! `Msg` statement is the only one that needs nothing.
//!
//! The script may come from a file as well: the path of the file is the
//! one argument that is not a flag.
//!
//! The `--surface` flag is the other way round: the report is the table
//! of the names of v2, and there is no script.

mod json_doc;

use json_doc::{Json, field_text};

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The runner, as it was built.
const RUNNER: &str = env!("CARGO_BIN_EXE_ahk");

/// The surface of v2.0.19, as the table of it.
const SURFACE: &str = include_str!("../../ahk/reference/ahk-v2.0.34.surface.tsv");

/// Run a script and answer with the exit code and the report.
///
/// The box of the machine is answered with OK without a person: the flag
/// `--auto-ok` of the runner makes the box answer by itself, and **no
/// dialog appears on the machine of the person that runs the tests**. The
/// tests that want the real box ask for it by name.
fn run(source: &str) -> (i32, Json) {
    run_with_args(source, &["--auto-ok"])
}

/// Run a script with the flags that the caller names, and answer with the
/// exit code and the report.
fn run_with_args(source: &str, args: &[&str]) -> (i32, Json) {
    let mut cmd = Command::new(RUNNER);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(not(windows))]
    cmd.env("AHK_MSGBOX_OK", "1");
    let mut child = cmd
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    child
        .stdin
        .take()
        .expect("the runner reads a script")
        .write_all(source.as_bytes())
        .expect("the script goes in");
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    let report = Json::parse(text.trim());
    (output.status.code().unwrap_or(-1), report)
}

/// A script in a file imports a module in another file, and the function
/// of the module is called by its qualified name.
#[test]
fn an_imported_module_supplies_its_functions() {
    let directory = std::env::temp_dir().join(format!("ahk-modules-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&directory);
    std::fs::write(
        directory.join("Math.ahk"),
        "#Module Math\nAnswer := 42\nDouble(n) {\n    return n * 2\n}\n",
    )
    .expect("the module file is written");
    let script = directory.join("main.ahk");
    std::fs::write(
        &script,
        "#Import Math\nMsgBox Math.Double(21) \"|\" Math.Answer \"|\" Type(&Math.Answer)\n",
    )
    .expect("the script is written");

    let child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg("--dialect=v2.1")
        .arg("--timeout=5")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    let report = Json::parse(text.trim());
    assert!(report.boolean("ok"), "{text}");
    assert!(
        text.contains("\"output\":[\"42|42|VarRef\"]"),
        "the report is {text}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// A quoted import takes a file path and binds the module under the name
/// after the colon, even when the file declares another name with `#Module`.
#[test]
fn an_import_of_a_file_binds_the_module_after_the_colon() {
    let directory = std::env::temp_dir().join(format!("ahk-modules-file-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&directory);
    std::fs::write(
        directory.join("helpers.ahk"),
        "#Module Other\nDouble(n) {\n    return n * 2\n}\n",
    )
    .expect("the module file is written");
    let script = directory.join("main.ahk");
    std::fs::write(
        &script,
        "#Import \"helpers.ahk:mod\"\nMsgBox mod.Double(21)\n",
    )
    .expect("the script is written");

    let child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg("--dialect=v2.1")
        .arg("--timeout=5")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    assert!(Json::parse(text.trim()).boolean("ok"), "{text}");
    assert!(text.contains("\"output\":[\"42\"]"), "the report is {text}");
    let _ = std::fs::remove_dir_all(&directory);
}

/// An import of a file with a path, and the list of the names that the
/// import binds, finds the file.
///
/// The path is between quotes and the list follows it: the quote that closes
/// the path is not a part of the name of the file, and the list of the
/// names is not a part of the path either.
#[test]
fn an_import_of_a_file_with_a_path_and_a_list_of_names_finds_the_file() {
    let directory = std::env::temp_dir().join(format!("ahk-modules-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let library = directory.join("lib");
    std::fs::create_dir_all(&library).expect("the folder of the library is made");
    std::fs::write(
        library.join("ToolTipOptions.ahk"),
        "#Module ToolTipOptions\nTip() {\n    return 7\n}\n",
    )
    .expect("the module file is written");
    let script = directory.join("main.ahk");
    std::fs::write(
        &script,
        "#Import \"lib/ToolTipOptions.ahk\" { ToolTipOptions }\nMsgBox ToolTipOptions.Tip()\n",
    )
    .expect("the script is written");

    let child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg("--dialect=v2.1")
        .arg("--timeout=5")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    assert!(Json::parse(text.trim()).boolean("ok"), "{text}");
    assert!(text.contains("\"output\":[\"7\"]"), "the report is {text}");
    let _ = std::fs::remove_dir_all(&directory);
}

/// Close the message boxes of a child of the tests, while it runs.
///
/// The `MsgBox` of the runner is the real box of the machine: it waits
/// for a person, and a test has no person. A thread of the test watches
/// the windows of the child (and only the ones of the child: the tests
/// run side by side, and the box of one is not the box of another) and
/// presses the **OK** of the boxes of the class of the dialog, as a person
/// would press it. The answer of the box is the answer of the button that
/// was pressed, and the report carries the text that was said.
///
/// WHY the OK and not the close of the window: the close of the window is
/// the answer of the cancel, and a script that asks the answer of a box
/// must get the answer of the button that the test pressed.
#[cfg(windows)]
fn the_dialogs_are_closed(pid: u32) -> impl FnOnce() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        use windows_sys::Win32::Foundation::{HWND, LPARAM};
        use windows_sys::core::BOOL;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetDlgItem, GetWindowThreadProcessId, PostMessageW,
            WM_CLOSE,
        };
        /// The number of the button that is the OK of a box of the machine.
        const THE_OK_BUTTON: i32 = 1;
        /// The message that is a click on a button.
        const A_CLICK: u32 = 0x00F5;
        unsafe extern "system" fn visit(window: HWND, lparam: LPARAM) -> BOOL {
            let pid = unsafe { *(lparam as *const u32) };
            let mut owner = 0u32;
            unsafe { GetWindowThreadProcessId(window, &mut owner) };
            if owner == pid {
                let mut class = [0u16; 16];
                let read = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
                let name = String::from_utf16_lossy(&class[..read as usize]);
                if name == "#32770" {
                    // The OK of the box is pressed. A box with no OK has no
                    // button to press, and the close of the window is the
                    // answer of the cancel.
                    let button = unsafe { GetDlgItem(window, THE_OK_BUTTON) };
                    if button.is_null() {
                        unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
                    } else {
                        unsafe { PostMessageW(button, A_CLICK, 0, 0) };
                    }
                }
            }
            1
        }
        while !flag.load(Ordering::Relaxed) {
            unsafe { EnumWindows(Some(visit), &pid as *const u32 as LPARAM) };
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    move || stop.store(true, Ordering::Relaxed)
}

/// On a machine that is not Windows the box of the lab writes to the
/// report and waits for no one: there is nothing to close.
#[cfg(not(windows))]
fn the_dialogs_are_closed(_pid: u32) -> impl FnOnce() {
    || {}
}

/// A script names the dialect it needs, and it runs in it.
///
/// Measured on the binaries of both dialects: the `#Requires` directive names
/// the version of the interpreter that the script needs, and the version
/// names the dialect -- the `v1.1` is the v1 and the `v2.0` is the v2. The
/// `FileAppend` of the v1 is a command and the one of the v2 is a call, so
/// the script below only runs in the dialect it asks for.
///
/// The quotes of the text of the `FileAppend` of the v1 stay in it: measured
/// on the binary of the v1.1.37.02, the command writes the text as it was
/// written.
#[test]
fn a_script_that_names_its_dialect_runs_in_it() {
    let (code, report) = run("#Requires AutoHotkey v1.1\nFileAppend, \"the v1 ran\", *\n");
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("\"the v1 ran\"")
    );
}

/// A script that names nothing keeps the dialect of the tree.
///
/// The `FileAppend` of the v2 is a call, and the one of the v1 is a command:
/// the script below is refused in the v1 and runs in the v2.
#[test]
fn a_script_that_names_no_dialect_runs_in_the_v2() {
    let (code, report) = run("FileAppend(\"the v2 ran\", \"*\")\n");
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("the v2 ran")
    );
}

/// The version of the v2.1 names the v2.1, and the mechanisms of it are
/// carried.
///
/// The `??=` is a mechanism of the v2.1, and the v2.0 refuses it at the load
/// with "Syntax error.".
#[test]
fn a_script_that_names_the_v2_1_runs_in_it() {
    let (code, report) = run("#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\n");
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
}

/// Real-world `#Requires` forms for v2.1 -- build specifiers, version ranges,
/// inline/block comments, UTF-8 BOM, multiple `#Requires` lines, and the
/// `#Requires v2.1` shorthand -- all auto-select the v2.1 dialect without
/// `--dialect=v2.1`.
///
/// The release of the v2.1 is not one of the forms that meets: the
/// interpreter of this tree is the alpha, and a pre-release sorts below the
/// release of the same numbers. Measured on v2.1-alpha.40, `#Requires
/// AutoHotkey v2.1` is refused with "This script requires AutoHotkey v2.1.
/// Current interpreter: AutoHotkey v2.1-alpha.40 64-bit", and the forms
/// below that name a pre-release run.
///
/// Two forms this test used to accept are refused, measured on the same
/// binary on 2026-12-20: `AutoHotkey v2.1-alpha.16 Unicode` (the v2 family
/// reads no encoding specifier, where the v1 family does) and the comma
/// after the name (`#Requires, AutoHotkey ...`, which the v2 family reads as
/// a name of a directive it does not know). Both are pinned as refusals
/// below.
#[test]
fn v2_1_requires_variants_auto_select_the_v2_1_dialect() {
    let mut cases = vec![
        "#Requires AutoHotkey >=2.1-alpha.14 <2.2\nz := unset\nz ??= 5\nMsgBox z\n",
        "#Requires AutoHotkey v2.1-alpha.16 64-bit\nz := unset\nz ??= 5\nMsgBox z\n",
        "#Requires AutoHotkey v2.1-alpha.16 ; needs v2.1\nz := unset\nz ??= 5\nMsgBox z\n",
        "\u{feff}#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\nMsgBox z\n",
        "/*\n#Requires AutoHotkey v2.0\n*/\n#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\nMsgBox z\n",
        "#Requires AutoHotkey v2.0\n#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\nMsgBox z\n",
        "#Requires v2.1\nz := unset\nz ??= 5\nMsgBox z\n",
    ];
    if usize::BITS == 64 {
        cases.push("#Requires AutoHotkey v2.1-alpha.18 64-bit\nz := unset\nz ??= 5\nMsgBox z\n");
        cases.push("#Requires AutoHotkey 64-bit v2.1-alpha.18\nz := unset\nz ??= 5\nMsgBox z\n");
        cases.push("#Requires AutoHotkey 64-bit\n#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\nMsgBox z\n");
    }
    for script in cases {
        let (code, report) = run(script);
        assert_eq!(code, 0, "failed for script:\n{script}\nerror: {:?}", report.get("error"));
        assert!(report.boolean("ok"), "failed for script:\n{script}\nerror: {:?}", report.get("error"));
        assert_eq!(report.array("output")[0].as_str(), Some("5"), "{script}");
    }

    // The encoding specifier is a word of the v1 family only: measured on
    // v2.1-alpha.40, which refuses it, and on v1.1.37.02, which runs it.
    let (code, report) = run("#Requires AutoHotkey v2.1-alpha.16 Unicode\nz := unset\nz ??= 5\nMsgBox z\n");
    assert_eq!(code, 2, "error: {:?}", report.get("error"));
    assert_eq!(
        report.text("error"),
        "This script requires AutoHotkey v2.1-alpha.16 Unicode.\n\nCurrent interpreter: AutoHotkey v2.1-alpha.40 64-bit",
        "the refusal does not name the requirement the way v2.1-alpha.40 names it"
    );

    // The comma after the name is a part of the name of the directive for the
    // v2 family: measured on v2.1-alpha.40, which refuses the line as no
    // action, and on v1.1.37.02, which runs it.
    let (code, report) = run("#Requires, AutoHotkey v2.1-alpha.16\nz := unset\nz ??= 5\nMsgBox z\n");
    assert_eq!(code, 2, "error: {:?}", report.get("error"));
    assert_eq!(
        report.text("error"),
        "This line does not contain a recognized action.\n     Specifically: #Requires, AutoHotkey v2.1-alpha.16",
        "the refusal does not name the line the way v2.1-alpha.40 names it"
    );

    // The release of the v2.1 refuses the alpha of this tree, and the refusal
    // is the one the official speaks: measured on v2.1-alpha.40, the script
    // "`#Requires AutoHotkey v2.1`" ends with code 2 and this text.
    let (code, report) = run("#Requires AutoHotkey v2.1\nz := unset\nz ??= 5\nMsgBox z\n");
    assert_eq!(code, 2, "error: {:?}", report.get("error"));
    assert!(!report.boolean("ok"));
    assert_eq!(
        report.text("error"),
        "This script requires AutoHotkey v2.1.\n\nCurrent interpreter: AutoHotkey v2.1-alpha.40 64-bit",
        "the refusal does not name the requirement the way v2.1-alpha.40 names it"
    );

    // Explicit `--dialect=v2` still overrules `#Requires v2.1` and refuses it.
    let (code, report) = run_with_args("#Requires v2.1\nMsgBox \"ok\"\n", &["--dialect=v2"]);
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert!(report.text("error").contains("This script requires v2.1."));
}

/// A script that includes a v2.0 library before its own `#Requires AutoHotkey
/// v2.1-alpha.16` still auto-selects the v2.1 dialect and keeps v2.1 mode.
#[test]
fn an_included_v2_0_requirement_before_main_v2_1_still_selects_v2_1() {
    let directory = a_test_directory("include-v20-before-v21");
    let included = directory.join("lib.ahk");
    std::fs::write(&included, "#Requires AutoHotkey v2.0\nLibVal() => 1\n")
        .expect("writes included file");
    let script = format!(
        "#Include \"{}\"\n#Requires AutoHotkey v2.1-alpha.16\nz := unset\nz ??= LibVal() + 4\nMsgBox z\n",
        included.display()
    );
    let (code, report) = run(&script);
    assert_eq!(code, 0, "error: {:?}", report.get("error"));
    assert!(report.boolean("ok"), "error: {:?}", report.get("error"));
    assert_eq!(report.array("output")[0].as_str(), Some("5"));
    let _ = std::fs::remove_dir_all(&directory);
}

/// The capabilities of the windows of the session are the names that
/// `WinGetCapability` knows, and the desktop of the machine answers the ones
/// it carries.
///
/// WHY the test is on Windows: the answer comes from the desktop, and the
/// desktop of a machine without a session of windows carries less of them.
/// The names are the ones of the `ks` dialect, the dialect that has the
/// `WinGetCapability` of KeySharp.
#[test]
#[cfg(windows)]
fn the_capabilities_of_the_windows_are_the_names_that_the_ks_dialect_knows() {
    let (code, report) = run(concat!(
        "#Requires ks\n",
        "FileAppend WinGetCapability(\"WindowList\") \" \" WinGetCapability(\"AlwaysOnTopGet\"), \"*\"\n",
    ));
    assert_eq!(code, 0, "error: {:?}", report.get("error"));
    assert!(report.boolean("ok"), "error: {:?}", report.get("error"));
    assert_eq!(report.array("output")[0].as_str(), Some("1 1"));
}

/// The box of the machine is answered by the OK of the test, and not by the
/// close of the window.
///
/// WHY the answer matters: the close of a box is the answer of the cancel,
/// and a script that asks the answer of a box must get the answer of the
/// button that was pressed.
#[test]
#[cfg(windows)]
fn the_message_box_of_the_machine_is_answered_by_its_ok() {
    let (code, report) = run_with_args(
        "answer := MsgBox(\"the box\")\nFileAppend answer, \"*\"\n",
        &[],
    );
    assert_eq!(code, 0, "error: {:?}", report.get("error"));
    assert!(report.boolean("ok"), "error: {:?}", report.get("error"));
    // The text of the box is the first thing of the report, and the answer
    // of the box is the last.
    let output = report.array("output");
    assert_eq!(output.last().and_then(|value| value.as_str()), Some("OK"));
}

#[test]
fn a_script_answers_with_a_report() {
    let (code, report) = run("MsgBox \"hello from the box\"\n");
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("hello from the box")
    );
}

#[test]
fn a_script_that_does_not_parse_answers_with_the_line() {
    let (code, report) = run("MsgBox \"unterminated\n");
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert_eq!(report.number("error_line"), 1);
    assert!(report.get("column").is_number());
}

#[test]
fn a_failing_script_answers_with_a_non_zero_exit() {
    let (code, report) = run("x := 1 / 0\n");
    assert_eq!(code, 1);
    assert!(!report.boolean("ok"));
    assert_eq!(report.text("error"), "Divide by zero.");
    assert_eq!(report.number("error_line"), 1);
}

/// The `--check` loads the script and does not run it.
#[test]
fn the_check_loads_the_script_and_does_not_run_it() {
    let (code, report) = run_with_args("MsgBox \"hello\"\n", &["--check"]);
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    // The script did not run: there is no output of it.
    assert!(report.array("output").is_empty());
}

/// The `--check` of a script that does not load is the refusal of the load.
#[test]
fn the_check_of_a_script_that_does_not_load_is_the_refusal_of_the_load() {
    let (code, report) = run_with_args("MsgBox \"unterminated\n", &["--check"]);
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert_eq!(report.number("error_line"), 1);
}

#[test]
fn the_report_carries_the_fields_the_client_reads() {
    let (_code, report) = run("MsgBox \"hello\"\n");
    let fields: Vec<&str> = report.names();
    for field in [
        "ok",
        "steps",
        "output",
        "notes",
        "error",
        "error_line",
        "exit_code",
        "elapsed_ms",
        "variables",
    ] {
        assert!(fields.contains(&field), "the report has no {field}");
    }
}

#[test]
fn the_exit_app_code_is_the_code_of_the_process() {
    // Measured on the binary of v1.1.37.02: the `ExitApp, 3` leaves the
    // code three, and the process ends with it. Measured on the binary of
    // v2.0.33: the `ExitApp(3)` does the same.
    let (code, report) = run("ExitApp 3\n");
    assert_eq!(code, 3);
    assert_eq!(report.number("exit_code"), 3);
}

#[test]
fn the_pid_file_is_written_while_the_script_runs_and_removed_after() {
    // The file is how a script that types forever is stopped from outside,
    // so it has to be there while the script runs and gone when it ends.
    let cache = std::env::temp_dir().join(format!("ahk-runner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).expect("the cache directory");
    let pid_file = cache.join("ahk").join("run.pid");

    let mut child = Command::new(RUNNER)
        .arg("--auto-ok")
        .env("XDG_CACHE_HOME", &cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    child
        .stdin
        .take()
        .expect("the runner reads a script")
        // The script sleeps long enough that the file is seen while it runs
        // even when the machine is loaded: a suite that runs every test
        // binary at once took more than the two seconds the budget allowed.
        .write_all(b"Sleep 10000\n")
        .expect("the script goes in");

    // The file is looked for while the runner is alive, with a budget that
    // is longer than a loaded machine needs; a runner that ends before the
    // file is seen stops the wait instead of spending the whole budget.
    let mut written = None;
    let mut ended = false;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if let Ok(text) = std::fs::read_to_string(&pid_file) {
            written = Some(text);
            break;
        }
        if child.try_wait().expect("the runner is asked").is_some() {
            ended = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = written.unwrap_or_else(|| {
        panic!(
            "the pid file is written while the script runs{}",
            if ended {
                ": the runner ended before the file was seen"
            } else {
                ""
            }
        )
    });
    assert_eq!(text.trim(), child.id().to_string());

    let output = child.wait_with_output().expect("the runner finishes");
    assert!(output.status.success());
    assert!(
        !pid_file.exists(),
        "the pid file is removed when the script ends"
    );
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn the_pid_file_does_not_land_in_the_working_directory() {
    // A host with no cache directory of its own must not have the runner
    // write the file into the directory the caller happened to be in.
    let cache = std::env::temp_dir().join(format!("ahk-runner-nohome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).expect("the cache directory");
    // a run of an older build may have left one here; the case is about
    // what this run does, so it starts from a clean directory
    let _ = std::fs::remove_dir_all(".cache");

    let mut child = Command::new(RUNNER)
        .arg("--auto-ok")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .env("TMPDIR", &cache)
        .env("TMP", &cache)
        .env("TEMP", &cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    child
        .stdin
        .take()
        .expect("the runner reads a script")
        .write_all(b"MsgBox \"x\"\n")
        .expect("the script goes in");
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    assert!(output.status.success());

    assert!(
        !std::path::Path::new(".cache").exists(),
        "the pid file landed in the working directory"
    );
    let _ = std::fs::remove_dir_all(&cache);
}

/// Ask the runner for the surface of v2, with no script on stdin.
///
/// The stdin of the runner is a pipe that is never written to and never
/// closed: a runner that waits for a script waits for ever, and the case
/// is that the flag answers before the read.
fn surface() -> (i32, String) {
    let mut child = Command::new(RUNNER)
        .arg("--surface")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let _script = child.stdin.take().expect("the runner reads a script");
    let stdout = child.stdout.take().expect("the runner writes the surface");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let mut stdout = stdout;
        let _ = stdout.read_to_string(&mut text);
        let _ = sender.send(text);
    });
    let text = match receiver.recv_timeout(Duration::from_secs(30)) {
        Ok(text) => text,
        Err(_) => {
            let _ = child.kill();
            panic!("the runner did not answer the flag without a script on stdin");
        }
    };
    let status = child.wait().expect("the runner finishes");
    (status.code().unwrap_or(-1), text)
}

/// Ask the runner for the surface of the dialect, as JSON.
///
/// The JSON is for the CI, and it carries the numbers of the summary and
/// the state of every name.
fn surface_json(dialect: &str) -> (i32, Json) {
    let mut child = Command::new(RUNNER)
        .arg("--surface")
        .arg("--json")
        .arg(format!("--dialect={dialect}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let _script = child.stdin.take().expect("the runner reads a script");
    let stdout = child.stdout.take().expect("the runner writes the surface");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let mut stdout = stdout;
        let _ = stdout.read_to_string(&mut text);
        let _ = sender.send(text);
    });
    let text = match receiver.recv_timeout(Duration::from_secs(30)) {
        Ok(text) => text,
        Err(_) => {
            let _ = child.kill();
            panic!("the runner did not answer the flag without a script on stdin");
        }
    };
    let status = child.wait().expect("the runner finishes");
    let report = Json::parse(text.trim());
    (status.code().unwrap_or(-1), report)
}

#[test]
fn the_surface_flag_answers_with_json() {
    let (code, report) = surface_json("v2");
    assert_eq!(code, 0);
    assert_eq!(report.text("dialect"), "v2");
    assert_eq!(report.number("total"), 843);
    assert_eq!(report.number("values"), 843);
    assert_eq!(report.number("refusals"), 0);
    assert_eq!(report.number("pending"), 0);

    let entries = report.array("entries");
    assert_eq!(entries.len(), 843);
    // A name that the tree answers is a value, and the surface of the v2
    // has no refusal left: the last names of the block of fifteen -- the
    // styles of a window, `Edit`, `Reload`, `Thread`, `A_Cursor` and
    // `A_ScriptHwnd` -- were carried, each one answered by
    // the desktop of the machine or by the runtime of the tree.
    let abs = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "Abs")
        .expect("the name is in the report");
    assert_eq!(field_text(abs, "kind"), "function");
    assert_eq!(field_text(abs, "state"), "value");
    // The name that refuses is one of the two the runtime cannot do yet:
    // `Reload` is the script that runs once, and `Thread` is the thread the
    // runtime does not start. The style names were carried,
    // when the backends answered the style of a window: the X11 maps its
    // attributes onto the bits, and Windows reads them. The last two names
    // of the block of fifteen -- `Reload` and `Thread` -- were carried the
    // same day: the runner starts the script again, and the command writes
    // the state of the thread. The surface has no refusal left, so the
    // check is that the two names answer.
    let windows = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "ControlGetStyle")
        .expect("the name is in the report");
    assert_eq!(field_text(windows, "state"), "value");
    let reload = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "Reload")
        .expect("the name is in the report");
    assert_eq!(field_text(reload, "state"), "value");
    let thread = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "Thread")
        .expect("the name is in the report");
    assert_eq!(field_text(thread, "state"), "value");
}

#[test]
fn the_surface_flag_answers_with_the_json_of_the_v1() {
    let (code, report) = surface_json("v1");
    assert_eq!(code, 0);
    assert_eq!(report.text("dialect"), "v1");
    assert_eq!(report.number("total"), 474);
    // The names that the v1 has and the v2 does not are carried, and none of
    // them is pending: the surface of the v1 is complete.
    //
    // The count moved, when the names that were the example of
    // the blanket reason of the names of Windows were carried: the machine
    // says where its system is, and the raven is a Windows of its own for the
    // box. `A_WinDir`, `A_ProgramFiles`, `A_IconFile`, `A_IconNumber` and
    // `A_ScreenDPI` answer a value where they refused.
    // The count moved, twice: the names that the table of the
    // v1 refused were carried, and then the fifteen names that only the v1
    // has landed with it -- the `Gui`, the `Menu`, the `Progress`, the
    // `Control`, the `Drive`, the `ComObjCreate` and the rest -- and the
    // two variables that the machine does not have (`A_OSType` and
    // `A_IPAddress1`) are answered by the machine.
    // The count moved, when the names that the script of the
    // a script of the v1 uses were carried: the commands of the comparison
    // (`IfEqual`, `IfExist`, `IfGreater`, `IfGreaterOrEqual`, `IfLess`,
    // `IfLessOrEqual` and `IfNotEqual`), the functions of the COM
    // (`ComObject` and `Exception`) and the ones of the keys (`GetKeyName`,
    // `GetKeySC` and `GetKeyVK`).
    // The count moved, when the four commands that the table of the surface
    // of the v1 did not carry landed with it: the `ControlSendRaw`, the
    // `SetCapsLockState`, the `SetNumLockState` and the
    // `WinMinimizeAllUndo`.
    // The count moved, when the `SplashTextOff` landed with it: it is a
    // command of the v1 that the table of the surface did not carry.
    // The count moved, when the seven names that the table of the surface of
    // the v1 did not carry landed with it: the `ComObj`, the
    // `ComObjMissing`, the `ComObjParameter`, the `ObjRawGet`, the
    // `OnClipboardChange`, the `SB_SetParts` and the `SB_SetText`.
    // The count moved, when the `SendRaw` command landed in the v1 surface.
    // The count moved, when the `WinWaitNotActive` landed with it: it is a
    // command of the v1 that the table of the surface did not carry.
    assert_eq!(report.number("values"), 474);
    assert_eq!(report.number("refusals"), 0);
    assert_eq!(report.number("pending"), 0);
    let entries = report.array("entries");
    let is_set = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "IsSet")
        .expect("the name is in the report");
    assert_eq!(field_text(is_set, "state"), "value");
    // The `AutoTrim` is carried: the command turns the trim of the text of a
    // legacy assignment on and off.
    let auto_trim = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "AutoTrim")
        .expect("the name is in the report");
    assert_eq!(field_text(auto_trim, "state"), "value");
    // The `SetFormat` is carried: the command turns the format of the
    // numbers of the v1.
    let set_format = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "SetFormat")
        .expect("the name is in the report");
    assert_eq!(field_text(set_format, "state"), "value");
    // The `StringCaseSense` is carried: the command turns the sense of the
    // case of the comparisons on and off.
    let string_case_sense = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "StringCaseSense")
        .expect("the name is in the report");
    assert_eq!(field_text(string_case_sense, "state"), "value");
    // The `Transform` is carried: the command answers the math of the v1.
    let transform = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "Transform")
        .expect("the name is in the report");
    assert_eq!(field_text(transform, "state"), "value");
    // The `VarSetCapacity` is carried: the function empties the variable of
    // the caller.
    let var_set_capacity = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "VarSetCapacity")
        .expect("the name is in the report");
    assert_eq!(field_text(var_set_capacity, "state"), "value");
    // The `IfInString` is carried: the command of the v1 that has a body runs
    // its action when the text of the needle is in the variable.
    let if_in_string = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "IfInString")
        .expect("the name is in the report");
    assert_eq!(field_text(if_in_string, "state"), "value");
    // The `IfNotInString` is carried: it is the other side of the
    // `IfInString`.
    let if_not_in_string = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "IfNotInString")
        .expect("the name is in the report");
    assert_eq!(field_text(if_not_in_string, "state"), "value");
    // The `IfMsgBox` is carried: the command holds when the person pressed
    // the button that is named.
    let if_msg_box = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "IfMsgBox")
        .expect("the name is in the report");
    assert_eq!(field_text(if_msg_box, "state"), "value");
    // The `Else` is carried: it is the action of the other side of the `if`
    // that comes before it.
    let else_of_the_v1 = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "Else")
        .expect("the name is in the report");
    assert_eq!(field_text(else_of_the_v1, "state"), "value");
    // The `SetBatchLines` is carried: it is the command that turns the lines
    // of the script on and off, and the v1 wants a number and not a flag.
    let set_batch_lines = entries
        .iter()
        .find(|entry| field_text(entry, "name") == "SetBatchLines")
        .expect("the name is in the report");
    assert_eq!(field_text(set_batch_lines, "state"), "value");
    // No name of the v1 is pending.
    assert!(
        entries
            .iter()
            .all(|entry| field_text(entry, "state") != "pending"),
        "the surface of the v1 has a name that is pending"
    );
}

/// The names of the surface: the rows of the table, without the comments
/// and without the line of column names.
fn names_of_the_surface() -> usize {
    SURFACE
        .lines()
        .filter(|line| {
            !line.trim().is_empty() && !line.starts_with('#') && !line.starts_with("kind\t")
        })
        .count()
}

#[test]
fn the_surface_flag_answers_without_a_script() {
    let (code, text) = surface();
    assert_eq!(code, 0);
    assert!(
        !text.trim_start().starts_with('{'),
        "the flag answered with a report of a script and not with the surface"
    );
    assert!(
        text.contains("Abs function value"),
        "the surface is not in the report"
    );
}

#[test]
fn the_surface_has_a_line_for_every_name_of_v2() {
    let (_code, text) = surface();
    let lines: Vec<&str> = text.lines().collect();
    let names = names_of_the_surface();
    // The last line is the summary; the ones before it are the names.
    assert_eq!(
        lines.len(),
        names + 1,
        "the surface has {names} names and the report has {} lines",
        lines.len()
    );
    assert!(
        lines[lines.len() - 1].contains("the surface of v2 has"),
        "the report has no summary: {:?}",
        lines[lines.len() - 1]
    );
}

#[test]
fn a_name_that_the_tree_carries_is_reported_as_a_value() {
    let (_code, text) = surface();
    assert!(
        text.lines().any(|line| line == "Abs function value"),
        "the name that the tree answers is not reported as a value"
    );
    // A name that the tree refuses is reported with the reason of the
    // refusal, and the reason is the one of the tree.
    let line = text
        .lines()
        .find(|line| line.starts_with("ControlSendText command "))
        .expect("the name is in the report");
    match ahk::builtins::refusal_of("ControlSendText") {
        Some(reason) => assert_eq!(line, format!("ControlSendText command refusal: {reason}")),
        None => assert_eq!(line, "ControlSendText command value"),
    }
}

// -- #Include and #IncludeAgain ----------------------------------------------

/// A directory of the test, made under the temporary directory.
fn a_test_directory(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("ahk-runner-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the test directory is made");
    directory
}

#[test]
fn an_include_is_put_in_once() {
    let directory = a_test_directory("include-once");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "MsgBox \"included\"\n").expect("the included file is written");
    let script = format!(
        "#Include \"{}\"\n#Include \"{}\"\nMsgBox \"main\"\n",
        included.display(),
        included.display()
    );
    let (code, report) = run(&script);
    assert_eq!(code, 0);
    let output = report.array("output");
    assert_eq!(output.len(), 2, "the file is put in once");
    assert_eq!(output[0].as_str(), Some("included"));
    assert_eq!(output[1].as_str(), Some("main"));
    let _ = std::fs::remove_dir_all(&directory);
}

/// A `#Requires` in an included file does not set the mode of the main
/// module (v2.1-alpha.34). The function of the main module answers the
/// blank text of a function that reaches its closing brace, in the v2.1
/// mode as well (measured on the binary of v2.1-alpha.39), so the mode is
/// not what the answer shows; a top-level requirement answers the same.
#[test]
fn a_requirement_of_an_include_does_not_set_the_mode_of_the_script() {
    let directory = a_test_directory("include-requirement");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "#Requires AutoHotkey 2.0\nMsgBox \"included\"\n")
        .expect("the included file is written");
    let script = format!(
        "#Include \"{}\"\nG(x) {{\n    if x\n        return 5\n}}\nMsgBox Type(G(0))\n",
        included.display()
    );
    let (code, report) = run_with_args(&script, &["--dialect=v2.1"]);
    assert_eq!(code, 0, "{}", report.text("error"));
    let output = report.array("output");
    assert_eq!(output[0].as_str(), Some("included"));
    assert_eq!(output[1].as_str(), Some("String"));
    let _ = std::fs::remove_dir_all(&directory);
}

/// The option of an include is the `*i`, and only when a space or a tab
/// comes after it.
///
/// Measured on the binary of the v2.0.33: the `*i` alone is the name of a
/// file, and the refusal is `#Include file "*i" cannot be opened.`. The
/// `*` of the rest is the mark of a resource of a compiled script, and the
/// tree has no resource: the file of that name is not there either, and the
/// refusal is the one of the binary.
#[test]
fn the_option_of_an_include_is_the_star_i_and_nothing_else() {
    for (argument, name) in [
        ("*i", "*i"),
        ("*x", "*x"),
        ("*resource", "*resource"),
    ] {
        let (code, report) = run(&format!("#Include {argument}\n"));
        assert_eq!(code, 2, "{argument} is refused");
        assert_eq!(
            report.text("error"),
            format!("#Include file \"{name}\" cannot be opened."),
            "{argument} is the name of a file"
        );
    }
}

/// The `*i` with a space after it asks for the file to be skipped when it
/// is not there.
#[test]
fn the_star_i_with_a_space_skips_the_file_that_is_not_there() {
    let (code, report) = run("#Include *i \"a-file-that-is-not-there.ahk\"\nMsgBox \"main\"\n");
    assert_eq!(code, 0, "{:?}", report.text("error"));
    let output = report.array("output");
    assert_eq!(output.len(), 1);
    assert_eq!(output[0].as_str(), Some("main"));
}

/// The `*i` inside the quotes asks for the file to be skipped too.
///
/// Measured on the binary of the v2.0.33: the `#Include "*i
/// a-file-that-is-not-there.ahk"` runs the script (the file is skipped),
/// and the option is looked for in the name of the file, which is what the
/// quotes hold.
#[test]
fn the_star_i_inside_the_quotes_skips_the_file_that_is_not_there() {
    let (code, report) = run("#Include \"*i a-file-that-is-not-there.ahk\"\nMsgBox \"main\"\n");
    assert_eq!(code, 0, "{:?}", report.text("error"));
    let output = report.array("output");
    assert_eq!(output.len(), 1);
    assert_eq!(output[0].as_str(), Some("main"));
}

/// The `*i` alone, inside the quotes or not, is the name of a file.
///
/// Measured on the binary of the v2.0.33: the `#Include "*i"` is refused
/// with `#Include file "*i" cannot be opened.` -- the option needs a name
/// after it.
#[test]
fn the_star_i_alone_inside_the_quotes_is_the_name_of_a_file() {
    let (code, report) = run("#Include \"*i\"\n");
    assert_eq!(code, 2);
    assert_eq!(
        report.text("error"),
        "#Include file \"*i\" cannot be opened."
    );
}

#[test]
fn an_include_again_is_put_in_every_time() {
    let directory = a_test_directory("include-again");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "MsgBox \"included\"\n").expect("the included file is written");
    let script = format!(
        "#IncludeAgain \"{}\"\n#IncludeAgain \"{}\"\nMsgBox \"main\"\n",
        included.display(),
        included.display()
    );
    let (code, report) = run(&script);
    assert_eq!(code, 0);
    let output = report.array("output");
    assert_eq!(
        output.len(),
        3,
        "the file is put in every time it is asked for"
    );
    assert_eq!(output[0].as_str(), Some("included"));
    assert_eq!(output[1].as_str(), Some("included"));
    assert_eq!(output[2].as_str(), Some("main"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_include_again_after_an_include_puts_the_file_in_again() {
    // Measured on the binary of v2.0.19: the `#IncludeAgain`
    // puts the file in even when the file is already in the tree.
    let directory = a_test_directory("include-again-after");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "MsgBox \"included\"\n").expect("the included file is written");
    let script = format!(
        "#Include \"{path}\"\n#IncludeAgain \"{path}\"\nMsgBox \"main\"\n",
        path = included.display()
    );
    let (code, report) = run(&script);
    assert_eq!(code, 0);
    assert_eq!(report.array("output").len(), 3);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_include_that_includes_itself_is_refused() {
    let directory = a_test_directory("include-itself");
    let file = directory.join("itself.ahk");
    std::fs::write(&file, format!("#IncludeAgain \"{}\"\n", file.display()))
        .expect("the file is written");
    let script = format!("#IncludeAgain \"{}\"\n", file.display());
    let (code, report) = run(&script);
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert!(
        report.text("error").contains("nest more than"),
        "{:?}",
        report.text("error")
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_include_again_without_a_path_is_refused() {
    // Measured on the binary of the v2.0.33: the directive with no parameter
    // is refused with "Parameter #1 required" (`ERR_PARAM1_REQUIRED`).
    let (code, report) = run("#IncludeAgain\n");
    assert_eq!(code, 2);
    assert!(report.text("error").contains("Parameter #1 required"));
}

/// An `#Include` that is inside a comment is not an include.
///
/// Measured on the binary of the v2.0.33: the script that has an
/// `#Include` inside a `/* ... */` block loads, and the directive of the
/// block is of no account.
#[test]
fn an_include_inside_a_comment_is_not_an_include() {
    let (code, report) = run("/*\n#Include <adash>\n*/\nFileAppend(\"the comment is not an include\", \"*\")\n");
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("the comment is not an include")
    );
}

/// A library that is not there is refused with the words of the official.
///
/// Measured on the binary of the v2.0.33: the script that asks for a
/// library that is not there is refused with "Script library not found."
/// and the line of the directive after it.
#[test]
fn a_library_that_is_not_there_is_refused_with_the_words_of_the_official() {
    let (code, report) = run("FileAppend(\"x\", \"*\")\n\n#Include <adash>\n");
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert_eq!(
        report.text("error"),
        "Script library not found.\n     Specifically: #Include <adash>"
    );
    assert_eq!(report.number("error_line"), 3);
}

/// A file that is not there is refused with the words of the official.
///
/// Measured on the binary of the v2.0.33: the file that cannot be opened is
/// refused with the path as the script wrote it, and the line of the
/// directive is the line of the refusal.
#[test]
fn a_file_that_is_not_there_is_refused_with_the_words_of_the_official() {
    let (code, report) = run("FileAppend(\"x\", \"*\")\n#Include \"nope.ahk\"\n");
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    assert_eq!(
        report.text("error"),
        "#Include file \"nope.ahk\" cannot be opened."
    );
    assert_eq!(report.number("error_line"), 2);
}

#[test]
fn the_report_of_the_capability_says_the_numbers_of_the_tree() {
    let (_, report) = surface_json("v2");
    let document = include_str!("../../../docs/v2-capability-report.md");
    for (number, what) in [
        (report.number("total"), "entries"),
        (report.number("values"), "answer with a value"),
        (report.number("refusals"), "are refused"),
    ] {
        let wanted = format!("**{number} {what}**");
        assert!(
            document.contains(&wanted),
            "the report of the capability does not say {wanted}"
        );
    }
}

// -- A script that comes from a file ------------------------------------------

/// Run the script of a file and answer with the exit code and the report.
///
/// The standard input is closed and empty: a runner that reads the script
/// from there answers with a report of nothing, and the case is that the
/// file is the script.
fn run_file(path: &std::path::Path) -> (i32, Json) {
    let child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg(path)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    (output.status.code().unwrap_or(-1), Json::parse(text.trim()))
}

#[test]
fn a_script_from_a_file_answers_with_a_report() {
    let directory = a_test_directory("script-from-a-file");
    let script = directory.join("main.ahk");
    std::fs::write(&script, "MsgBox \"hello from the file\"\n").expect("the file is written");
    let (code, report) = run_file(&script);
    assert_eq!(code, 0);
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("hello from the file")
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_file_that_cannot_be_read_is_a_failure_of_the_load() {
    let directory = a_test_directory("file-that-cannot-be-read");
    let script = directory.join("there-is-no-such-file.ahk");
    let (code, report) = run_file(&script);
    assert_eq!(code, 2);
    assert!(!report.boolean("ok"));
    let error = report.text("error");
    assert!(
        error.contains("cannot be read"),
        "the reason is not the one of a file that cannot be read: {error}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_includes_of_a_script_from_a_file_are_resolved_against_its_directory() {
    // The include names a file of the directory of the script, and the
    // runner runs in another directory: the include is found because the
    // base is the directory of the file of the script.
    let directory = a_test_directory("includes-of-a-file");
    let included = directory.join("included.ahk");
    std::fs::write(&included, "MsgBox \"included\"\n").expect("the included file is written");
    let script = directory.join("main.ahk");
    std::fs::write(&script, "#Include \"included.ahk\"\nMsgBox \"main\"\n")
        .expect("the file is written");
    let (code, report) = run_file(&script);
    assert_eq!(code, 0);
    let output = report.array("output");
    assert_eq!(output.len(), 2, "the include is not in the script");
    assert_eq!(output[0].as_str(), Some("included"));
    assert_eq!(output[1].as_str(), Some("main"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_relative_path_is_joined_with_the_working_directory() {
    let directory = a_test_directory("relative-path");
    let script = directory.join("main.ahk");
    std::fs::write(&script, "MsgBox \"hello from the file\"\n").expect("the file is written");
    let child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg("main.ahk")
        .current_dir(&directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    assert_eq!(output.status.code().unwrap_or(-1), 0);
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    let report = Json::parse(text.trim());
    assert!(report.boolean("ok"));
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("hello from the file")
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_run_without_a_path_still_reads_the_standard_input() {
    // The behaviour of the runner that reads the standard input is kept
    // as it was: the path of the script is optional.
    let (code, report) = run("MsgBox \"hello from the pipe\"\n");
    assert_eq!(code, 0);
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("hello from the pipe")
    );
}

#[test]
fn the_help_says_that_the_script_may_come_from_a_file() {
    let child = Command::new(RUNNER)
        .arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let output = child.wait_with_output().expect("the runner finishes");
    assert_eq!(output.status.code().unwrap_or(-1), 0);
    let text = String::from_utf8(output.stdout).expect("the help is utf-8");
    assert!(
        text.contains("file"),
        "the help does not say that the script may come from a file: {text}"
    );
}

#[cfg(unix)]
#[test]
fn single_instance_ignore_and_force_coordinate_running_scripts() {
    let directory = a_test_directory("single-instance");
    let wait_for_pid_file = |dir: &std::path::Path| {
        let inst_dir = dir.join("ahk").join("instances");
        for _ in 0..100 {
            if let Ok(entries) = std::fs::read_dir(&inst_dir)
                && entries.flatten().next().is_some() {
                    return;
                }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };

    // 1. `#SingleInstance Ignore`: second launch exits immediately with 0 and no output
    let ignore_script = directory.join("ignore.ahk");
    std::fs::write(
        &ignore_script,
        "#SingleInstance Ignore\nSleep 5000\nFileAppend \"first\", \"*\"\n",
    )
    .expect("write ignore script");
    let mut first = Command::new(RUNNER)
        .arg(&ignore_script)
        .env("XDG_CACHE_HOME", &directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn first");
    wait_for_pid_file(&directory);
    let second = Command::new(RUNNER)
        .arg(&ignore_script)
        .env("XDG_CACHE_HOME", &directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run second");
    assert_eq!(second.status.code(), Some(0));
    assert!(
        second.stdout.is_empty(),
        "ignored instance should exit quietly, got {:?}",
        String::from_utf8_lossy(&second.stdout)
    );
    let _ = first.kill();
    let _ = first.wait();

    // 2. `#SingleInstance Force`: second launch terminates the first and runs to completion
    let force_dir = a_test_directory("single-instance-force");
    let force_script = force_dir.join("force.ahk");
    std::fs::write(
        &force_script,
        "#SingleInstance Force\nSleep 5000\nFileAppend \"forced\", \"*\"\n",
    )
    .expect("write force script");
    let mut first2 = Command::new(RUNNER)
        .arg(&force_script)
        .env("XDG_CACHE_HOME", &force_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn first2");
    wait_for_pid_file(&force_dir);
    let mut second2 = Command::new(RUNNER)
        .arg(&force_script)
        .env("XDG_CACHE_HOME", &force_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn second2");
    let first2_status = first2.wait().expect("first2 exits");
    assert!(
        !first2_status.success(),
        "first2 should be terminated by Force"
    );
    let _ = second2.kill();
    let _ = second2.wait();
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&force_dir);
}

// -- The arguments of the script are not the flags of the runner -------------

/// Run the runner with the words of a command line, and answer with the exit
/// code and the report.
///
/// The force of the process (`AHK_MSGBOX_OK`) is taken away from the child,
/// so that a case can tell whether the runner set it.
fn run_the_command_line(words: &[&str]) -> (i32, Json, String) {
    let mut command = Command::new(RUNNER);
    command
        .args(words)
        .env_remove("AHK_MSGBOX_OK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = command.spawn().expect("the runner starts");
    let closer = the_dialogs_are_closed(child.id());
    let output = child.wait_with_output().expect("the runner finishes");
    closer();
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    let report = Json::parse(text.trim());
    (output.status.code().unwrap_or(-1), report, text)
}

/// A flag after the path of the script is an argument of the script: the
/// `--auto-ok` of a script does not answer the dialogs of the machine, and
/// the script gets it in `A_Args`.
///
/// WHY the case is here: the runner read every argument of the command line
/// as a flag of its own, so a caller that gave the script an argument that
/// is called `--auto-ok` turned the automatic answer of the dialogs on
/// without asking for it. The flag before the path is still the flag of the
/// runner (the negative control of the case).
#[test]
fn a_flag_after_the_path_of_the_script_is_an_argument_of_the_script() {
    let directory = a_test_directory("flag-after-the-path");
    let script = directory.join("main.ahk");
    std::fs::write(
        &script,
        "FileAppend(\"args=\" A_Args.Length \" first=\" (A_Args.Length ? A_Args[1] : \"-\") \" env=\" EnvGet(\"AHK_MSGBOX_OK\"), \"*\")\n",
    )
    .expect("the file is written");

    let (code, report, text) = run_the_command_line(&[script.to_str().unwrap(), "--auto-ok"]);
    assert_eq!(code, 0, "{text}");
    assert!(report.boolean("ok"), "{text}");
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("args=1 first=--auto-ok env="),
        "the flag of the script reached the runner: {text}"
    );

    // The negative control: the flag before the path is the flag of the
    // runner, and it does set the force of the process.
    let (code, report, text) = run_the_command_line(&["--auto-ok", script.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("args=0 first=- env=1"),
        "the flag before the path did not reach the runner: {text}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The `--check` after the path of the script does not stop the run: the
/// script runs, and the argument is its own.
#[test]
fn the_check_after_the_path_of_the_script_does_not_stop_the_run() {
    let directory = a_test_directory("check-after-the-path");
    let script = directory.join("main.ahk");
    std::fs::write(&script, "FileAppend(\"the script ran\", \"*\")\n")
        .expect("the file is written");

    let (code, report, text) = run_the_command_line(&[script.to_str().unwrap(), "--check"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("the script ran"),
        "the --check of the script stopped the run: {text}"
    );

    // The negative control: the flag before the path loads the script and
    // does not run it.
    let (code, report, text) = run_the_command_line(&["--check", script.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(
        report.array("output").is_empty(),
        "the --check before the path ran the script: {text}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// The `--timeout=` after the path of the script does not cut the run: the
/// script has no budget of time, and the argument is its own.
#[test]
fn the_timeout_after_the_path_of_the_script_does_not_cut_the_run() {
    let directory = a_test_directory("timeout-after-the-path");
    let script = directory.join("main.ahk");
    std::fs::write(&script, "Sleep(1500)\nFileAppend(\"done\", \"*\")\n")
        .expect("the file is written");

    let (code, report, text) = run_the_command_line(&[script.to_str().unwrap(), "--timeout=1"]);
    assert_eq!(code, 0, "{text}");
    assert!(report.boolean("ok"), "{text}");
    assert_eq!(
        report.array("output")[0].as_str(),
        Some("done"),
        "the --timeout of the script cut the run: {text}"
    );

    // The negative control: the flag before the path cuts the run.
    let (code, report, text) = run_the_command_line(&["--timeout=1", script.to_str().unwrap()]);
    assert_eq!(code, 1, "{text}");
    assert!(!report.boolean("ok"), "{text}");
    assert!(
        report.text("error").contains("1s"),
        "the --timeout before the path did not cut the run: {text}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn v2_file_defaults_working_dir_to_script_dir_while_keeping_initial_working_dir() {
    let root = a_test_directory("v2-working-dir");
    let launch_dir = root.join("launch");
    let script_dir = root.join("scripts");
    std::fs::create_dir_all(&launch_dir).expect("launch dir");
    std::fs::create_dir_all(&script_dir).expect("script dir");
    let script = script_dir.join("main.ahk");
    std::fs::write(
        &script,
        "#Requires AutoHotkey v2.0\nFileAppend A_WorkingDir \"|\" A_InitialWorkingDir \"|\" A_ScriptDir, \"*\"\n",
    )
    .expect("write v2 script");

    let output = Command::new(RUNNER)
        .current_dir(&launch_dir)
        .arg(&script)
        .env_remove("AHK_MSGBOX_OK")
        .stdin(Stdio::null())
        .output()
        .expect("run runner");
    assert!(
        output.status.success(),
        "runner failed: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report = Json::parse(String::from_utf8_lossy(&output.stdout).trim());
    let console = report.text("console");
    let parts: Vec<&str> = console.split('|').collect();
    assert_eq!(parts.len(), 3, "unexpected console output: {console}");
    let canon = |p: &str| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| std::path::PathBuf::from(p))
            .to_string_lossy()
            .to_lowercase()
    };
    assert_eq!(canon(parts[0]), canon(parts[2]), "A_WorkingDir must match A_ScriptDir");
    assert_eq!(
        canon(parts[1]),
        canon(launch_dir.to_str().unwrap()),
        "A_InitialWorkingDir must stay the caller launch directory"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn error_stdout_flag_writes_plain_errors_to_stdout() {
    let load_err = Command::new(RUNNER)
        .args(["/ErrorStdOut", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write as _;
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(b"if (1 {\n")
                .expect("write");
            child.wait_with_output()
        })
        .expect("run load error");
    assert!(!load_err.status.success());
    let stdout = String::from_utf8_lossy(&load_err.stdout);
    let stderr = String::from_utf8_lossy(&load_err.stderr);
    assert!(stdout.contains("Error at line 1:"), "stdout={stdout}");
    assert!(!stdout.starts_with('{'), "must be plain text, got {stdout}");
    assert!(stderr.trim().is_empty(), "stderr={stderr}");

    let runtime_err = Command::new(RUNNER)
        .args(["/ErrorStdOut", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write as _;
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(b"throw Error(\"boom\")\n")
                .expect("write");
            child.wait_with_output()
        })
        .expect("run runtime error");
    assert!(!runtime_err.status.success());
    let stdout = String::from_utf8_lossy(&runtime_err.stdout);
    let stderr = String::from_utf8_lossy(&runtime_err.stderr);
    assert!(stdout.contains("boom"), "stdout={stdout}");
    assert!(stderr.trim().is_empty(), "stderr={stderr}");
}

#[test]
fn version_flags_print_version_and_exit_immediately() {
    let expected = format!("ahk {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let output = Command::new(RUNNER)
            .arg(flag)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("run runner with version flag");
        assert!(
            output.status.success(),
            "{flag} failed with status {:?}",
            output.status
        );
        let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(stdout, expected, "unexpected stdout for {flag}");
        assert!(stderr.trim().is_empty(), "unexpected stderr for {flag}: {stderr}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_x11_session_emits_no_wayland_socket_note_for_msgbox_script() {
    let dir = std::env::temp_dir().join(format!("ahk-linux-x11-note-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let script = dir.join("test.ahk");
    std::fs::write(&script, "MsgBox \"hello world\"\nSleep 10\n").expect("write script");

    let output = Command::new(RUNNER)
        .args(["--auto-ok", script.to_string_lossy().as_ref()])
        .env_remove("WAYLAND_DISPLAY")
        .env("XDG_SESSION_TYPE", "x11")
        .env("DISPLAY", ":0")
        .env("XDG_RUNTIME_DIR", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run script under x11 env");

    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        output.status.success(),
        "runner failed: status={:?}, stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 report");
    let report = Json::parse(stdout.trim());
    assert!(report.boolean("ok"), "{stdout}");
    assert_eq!(report.array("output")[0].as_str(), Some("hello world"));
    assert!(
        !stdout.contains("no wayland socket"),
        "spurious wayland note in X11 report: {stdout}"
    );
}
