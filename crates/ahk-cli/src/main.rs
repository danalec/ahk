//! The runner: a script on stdin, a report on stdout.
//!
//! This is the binary that runs on the lab box. The MCP hands it a script
//! over stdin -- in memory, never a file -- and reads the report back.
//!
//! ```sh
//! echo 'Msg "hello"' | ahk
//! ```
//!
//! A script may come from a file instead: the path of the file is the one
//! argument that is not a flag, and the file is read instead of the
//! standard input.
//!
//! ```sh
//! ahk script.ahk
//! ```
//!
//! The runtime then knows the file of the script, and the `Edit` and the
//! `Reload` of v2.0.33 have a file to work with. The includes of the
//! script are resolved against the directory of the file, and the path of
//! the file is a full path, so that `A_ScriptFullPath` is one.
//!
//! The exit code is 0 when the script finished, 1 when it failed, and 2
//! when it did not parse; the report is on stdout either way.
//!
//! The `--surface` flag is the other way round: it prints the table of
//! the names of v2 with the state of each one, and it does not read a
//! script.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ahk_cli::{compile, includes, json, load, report, run};


use ahk::dialect::{self, Dialect};
use ahk::runtime::Runtime;
use ahk::surface;

/// Where the runtime says it is running.
///
/// A script that types forever has to be stoppable from outside, and the
/// only thing that can stop it is the process. The pid file is how the
/// `ahk_stop` tool finds it -- and how a human finds it, with `cat`.
///
/// `XDG_CACHE_HOME` is the first choice, then the cache directory of the
/// home directory. A host with neither -- a Windows one that nobody
/// configured -- gets the temporary directory, and never the working
/// directory: the file has to be where the stop looks for it, and the
/// working directory changes from one call to the next.
fn pid_file() -> PathBuf {
    let base = match std::env::var_os("XDG_CACHE_HOME") {
        Some(base) => PathBuf::from(base),
        None => match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            Some(home) => PathBuf::from(home).join(".cache"),
            None => std::env::temp_dir(),
        },
    };
    base.join("ahk").join("run.pid")
}

fn write_pid_file() {
    let path = pid_file();
    let contents = format!("{}\n", std::process::id());
    match std::fs::write(&path, &contents) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, contents);
        }
        Err(_) => {}
    }
}

fn clear_pid_file() {
    let path = pid_file();
    if let Ok(text) = std::fs::read_to_string(&path)
        && text.trim().parse::<u32>().ok() == Some(std::process::id())
    {
        let _ = std::fs::remove_file(&path);
    }
}

/// Parse `#SingleInstance Force|Ignore|Off` from the script source.
#[cfg(unix)]
fn single_instance_mode(source: &str) -> Option<&'static str> {
    let mut mode: Option<&'static str> = None;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if !trimmed
            .as_bytes()
            .get(..15)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"#singleinstance"))
        {
            continue;
        }
        let rest = trimmed[15..]
            .trim_start()
            .trim_start_matches(',')
            .trim_start();
        let arg = rest
            .split(|c: char| c.is_whitespace() || c == ';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        mode = match arg.as_str() {
            "force" => Some("force"),
            "ignore" => Some("ignore"),
            "off" => None,
            _ => mode,
        };
    }
    mode
}

/// Per-script lock file path for `#SingleInstance` on Unix.
#[cfg(unix)]
fn instance_pid_file(script: &std::path::Path) -> PathBuf {
    let canonical = std::fs::canonicalize(script).unwrap_or_else(|_| script.to_path_buf());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in canonical.to_string_lossy().as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    pid_file()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("/tmp"))
        .join("instances")
        .join(format!("{hash:016x}.pid"))
}

#[cfg(unix)]
struct InstanceGuard {
    path: PathBuf,
    pid: u32,
}

#[cfg(unix)]
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if let Ok(text) = std::fs::read_to_string(&self.path)
            && text.trim().parse::<u32>().ok() == Some(self.pid) {
                let _ = std::fs::remove_file(&self.path);
            }
    }
}

/// Enforce `#SingleInstance Force` / `Ignore` for file-based scripts on Unix.
/// Returns `Ok(None)` when no enforcement applies, `Ok(Some(guard))` when this
/// process owns the lock, or `Err(())` when `#SingleInstance Ignore` asks this
/// process to exit immediately.
#[cfg(unix)]
fn enforce_single_instance(
    script: Option<&std::path::Path>,
    source: &str,
) -> Result<Option<InstanceGuard>, ()> {
    let Some(script) = script else {
        return Ok(None);
    };
    let Some(mode) = single_instance_mode(source) else {
        return Ok(None);
    };
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let path = instance_pid_file(script);
    let me = std::process::id();
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(other) = text.trim().parse::<i32>()
        && other > 0
        && other as u32 != me
        && unsafe { kill(other, 0) } == 0
    {
        if mode == "ignore" {
            return Err(());
        }
        if mode == "force" {
            unsafe {
                kill(other, 15); // SIGTERM
            }
            for _ in 0..30 {
                if unsafe { kill(other, 0) } != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, format!("{me}\n"));
    Ok(Some(InstanceGuard { path, pid: me }))
}

fn main() -> std::process::ExitCode {
    // A GUI-subsystem binary has no console of its own: when a terminal
    // launched it, attach to that console so the report is printed; when
    // the shell launched it (double-click / drag-drop), stay console-less.
    #[cfg(windows)]
    let has_console = the_parent_console();
    #[cfg(not(windows))]
    let has_console = true;
    // Check for an embedded compiled script before cutting runner flags so
    // `A_Args` keeps every argument passed to a compiled executable.
    let compiled = compile::the_compiled_script();
    let arguments = if compiled.is_some() {
        TheArguments {
            flags: Vec::new(),
            script: None,
            script_args: std::env::args().skip(1).collect(),
        }
    } else {
        the_arguments()
    };
    let flags = &arguments.flags;
    // The help is answered before anything else: a host that asks for it
    // wants the usage of the runner, and not a run.
    if flags
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{}", the_help());
        return std::process::ExitCode::from(0);
    }
    if flags
        .iter()
        .any(|argument| argument == "--version" || argument == "-V")
    {
        println!("ahk {}", env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::from(0);
    }
    // The dialect that the caller asked for, if it asked for one. A script
    // may name the dialect it needs, and the choice is made after the script
    // is read; the surface is answered without a script, and the v2 is the
    // dialect of the tree.
    let asked = the_dialect(flags);
    let dialect = asked.unwrap_or_else(dialect::v2);
    // The flag is answered before the script is read: the command is
    // about the tree, and it must not wait for a script that is not
    // coming.
    if flags.iter().any(|argument| argument == "--surface") {
        // The behaviour is the call of every name that has a probe: the
        // state says what a name is, and the probe says whether it works.
        let behaviour = flags
            .iter()
            .any(|argument| argument == "--behavior" || argument == "--behaviour");
        // The JSON is for the CI, and the text is for a human.
        if flags.iter().any(|argument| argument == "--json") {
            print_surface_json(dialect, behaviour);
        } else {
            print_surface(dialect, behaviour);
        }
        return std::process::ExitCode::from(0);
    }

    // Print ready-to-paste MCP client configuration snippets before starting a server or reading a script.
    if let Some(position) = flags.iter().position(|argument| argument == "--mcp-config") {
        let rest = flags.get(position + 1).map(|value| value.as_str());
        let client = rest
            .filter(|value| !value.starts_with('-'))
            .unwrap_or("all");
        let json_mode = flags.iter().any(|argument| argument == "--json");
        match ahk_cli::mcp::render_mcp_config(client, json_mode, None) {
            Ok(text) => {
                println!("{text}");
                return std::process::ExitCode::from(0);
            }
            Err(reason) => {
                eprintln!("{reason}");
                return std::process::ExitCode::from(2);
            }
        }
    }
    if let Some(client) = flags
        .iter()
        .find_map(|argument| argument.strip_prefix("--mcp-config="))
    {
        let client = if client.trim().is_empty() {
            "all"
        } else {
            client.trim()
        };
        let json_mode = flags.iter().any(|argument| argument == "--json");
        match ahk_cli::mcp::render_mcp_config(client, json_mode, None) {
            Ok(text) => {
                println!("{text}");
                return std::process::ExitCode::from(0);
            }
            Err(reason) => {
                eprintln!("{reason}");
                return std::process::ExitCode::from(2);
            }
        }
    }

    // The MCP server: a client debugs AHK development by reading the errors
    // of a script (check / run / surface) over JSON-RPC on stdio.
    if flags.iter().any(|argument| argument == "--mcp") {
        ahk_cli::mcp::serve();
        return std::process::ExitCode::from(0);
    }

    // The MCP server on a socket: the same protocol, and the tools of the
    // machine that serves them. It is how a client reaches a machine that
    // is not its own -- a Windows XP guest of the lab -- and asks that
    // machine to run a script against its own desktop.
    let debug_addr = the_debug_addr(flags);
    let is_debugging = debug_addr.is_some();
    let is_error_stdout = flags.iter().any(|arg| {
        let lower = arg.to_ascii_lowercase();
        lower == "/errorstdout" || lower.starts_with("/errorstdout=")
    });
    //
    // The address is named in the two ways a command line names one:
    // `--serve=7740` and `--serve 7740`. The second is the next argument,
    // and it is taken only when it is an address or a port -- otherwise it
    // is another flag of the runner and the default port is the one.
    // A headless run of a script that shows a message box: the dialog is
    // answered with OK without waiting for a person to click it. The probe
    // and the checks pass this flag so no run stalls on a dialog.
    //
    // The flag is one of the runner and not one of the script: an argument
    // that the caller gives to the script never turns the dialogs of the
    // machine into answers of the runner.
    if flags.iter().any(|argument| argument == "--auto-ok") {
        // Safe here: this is the startup of the process, before any thread
        // of the run reads the environment.
        unsafe { std::env::set_var("AHK_MSGBOX_OK", "1") };
    }
    let ask_render_gui = flags.iter().any(|argument| argument == "--render-gui");
    let ask_headless_gui = flags.iter().any(|argument| argument == "--headless-gui");
    if ask_render_gui {
        // Explicit render opt-out overrides inherited AHK_HEADLESS_GUI or debug default.
        unsafe { std::env::remove_var("AHK_HEADLESS_GUI") };
        ahk::dialogs::set_the_state_of_gui_render(ahk::dialogs::TheGuiRender::Render);
    } else if ask_headless_gui || is_debugging {
        unsafe { std::env::set_var("AHK_HEADLESS_GUI", "1") };
        ahk::dialogs::set_the_state_of_gui_render(ahk::dialogs::TheGuiRender::MemoryOnly);
    }
    if let Some(position) = flags.iter().position(|argument| argument == "--serve") {
        let rest = flags.get(position + 1).map(|value| value.as_str());
        let address = ahk_cli::serve::the_address(the_address_of(rest));
        if let Err(reason) = ahk_cli::serve::serve(&address) {
            eprintln!("the server did not start: {reason}");
            return std::process::ExitCode::from(1);
        }
        return std::process::ExitCode::from(0);
    }
    if let Some(argument) = flags
        .iter()
        .find_map(|argument| argument.strip_prefix("--serve=").map(|rest| rest.to_string()))
    {
        let address = ahk_cli::serve::the_address(Some(argument.as_str()).filter(|a| !a.is_empty()));
        if let Err(reason) = ahk_cli::serve::serve(&address) {
            eprintln!("the server did not start: {reason}");
            return std::process::ExitCode::from(1);
        }
        return std::process::ExitCode::from(0);
    }

    // The file association: `.ahk` opens with this runner, the way the
    // original AutoHotkey64.exe is the handler of the scripts. The open
    // verb runs the script resident (--wait) so hotkeys and GUI stay alive,
    // like the original. HKCU overrides the machine association (scoop).
    if flags
        .iter()
        .any(|argument| argument == "--associate" || argument == "--unassociate")
    {
        let register = flags.iter().any(|a| a == "--associate");
        return the_association(register);
    }
    if flags
        .iter()
        .any(|argument| argument == "--install-gnome-bridge")
    {
        #[cfg(target_os = "linux")]
        {
            match ahk_box::wayland::bridge::install_gnome_bridge() {
                Ok(dir) => {
                    println!(
                        "Installed GNOME Shell bridge extension to {}. Log out and back in (or restart GNOME Shell) to activate org.ahk.GnomeBridge.",
                        dir.display()
                    );
                    return std::process::ExitCode::from(0);
                }
                Err(reason) => {
                    eprintln!("could not install GNOME Shell bridge extension: {reason}");
                    return std::process::ExitCode::from(1);
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            eprintln!("--install-gnome-bridge is only supported on Linux");
            return std::process::ExitCode::from(1);
        }
    }
    // The compilation: the script is written into an executable that
    // carries it, and the executable is the runner with the script at the
    // end of it.
    if flags.iter().any(|argument| argument == "--compile") {
        return the_compilation(asked, &arguments);
    }
    // The window spy: native GUI with UIA on Windows, or console/once modes.
    if flags.iter().any(|argument| argument == "--spy") {
        return ahk_cli::spy::spy_with_flags(flags);
    }
    let script_raw = arguments.script.clone();
    let script_args = arguments.script_args.clone();
    let script = script_raw.map(|path| the_full_path(&path));

    // The compiled script: the runner that carries one runs it, and the
    // name of the file that it had is the name that the includes are
    // resolved against.
    let script = match compiled.as_ref() {
        Some((name, _)) => Some(PathBuf::from(name)),
        None => script,
    };
    let is_file = script.is_some();

    let source = match compiled.as_ref() {
        Some((_, source)) => source.clone(),
        None => match script.as_deref() {
            Some(path) => match includes::read_script_file(path) {
                Ok(source) => source,
                Err(error) => {
                    // A file that cannot be read is a failure of the load,
                    // and it is reported as one.
                    let error = format!("the script \"{path:?}\" cannot be read: {error}");
                    let report = report::the_failure_of_the_load(&error, 0, 0);
                    println!("{report}");
                    return std::process::ExitCode::from(2);
                }
            },
            None => {
                let mut source = String::new();
                if let Err(error) = std::io::stdin().read_to_string(&mut source) {
                    eprintln!("cannot read the script: {error}");
                    return std::process::ExitCode::from(2);
                }
                source
            }
        },
    };
    // A script run from a file lives until it ends or is stopped, the way
    // the original AutoHotkey runs it: no budget of time unless one is asked
    // for. A script on stdin keeps the bounded default of the runner.
    let timeout = flags
        .iter()
        .find_map(|argument| {
            argument.strip_prefix("--timeout=").and_then(|value| {
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|secs| secs.is_finite() && *secs >= 0.0)
                    .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
                    .map(|duration| duration.as_secs_f64())
            })
        })
        .unwrap_or(if is_file { 0.0 } else { 60.0 });
    // The wait is what the runner asks for: the run stays alive after the
    // statements of the script end, like a script that asks to live.
    let wait = flags.iter().any(|argument| argument == "--wait");

    // The includes are resolved here and not in the language: the
    // language crate does no I/O, and the runner is the one that has a
    // disk to read from. The base is the directory of the file of the
    // script, and the working directory when the script has no file.
    let base = script
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    // The load of the script: the includes, the modules, the libraries,
    // the dialect and the parse. The MCP loads a script with the same
    // code, so that the two answer the same question the same way.
    let load = match load::the_load(&source, base, script.as_deref(), asked) {
        Ok(load) => load,
        Err(refusal) => {
            // The refusal of the load is the refusal of the run, and it
            // carries the line of the directive that asked for it.
            if is_error_stdout {
                println!("Error at line {}: {}", refusal.line, refusal.message);
            } else {
                let report =
                    report::the_failure_of_the_load(&refusal.message, refusal.line, refusal.column);
                println!("{report}");
            }
            if is_file
                && !has_console
                && !is_debugging
                && !is_error_stdout
                && !ahk::dialogs::the_dialogs_answer_themselves()
                && !ahk::dialogs::the_gui_is_headless()
            {
                the_gui_error(&refusal.message);
            }
            return std::process::ExitCode::from(2);
        }
    };
    let source = load.source;
    let dialect = load.dialect;
    let modules = load.modules;
    let line_files = load.line_files;
    let line_origins = load.line_origins;
    let statements = load.statements;

    // The `--check`: the script is loaded and it does not run. The
    // refusal of the load is the one of the run -- the report and the
    // exit code are the ones of a script that did not parse -- and the
    // answer of the success is the one of the check of the MCP server.
    if flags.iter().any(|argument| argument == "--check") {
        println!("{}", report::the_success_of_the_check());
        return std::process::ExitCode::from(0);
    }

    // Enforce `#SingleInstance Force` / `Ignore` for file-based scripts on Unix.
    #[cfg(unix)]
    let instance_guard = match enforce_single_instance(script.as_deref(), &source) {
        Ok(guard) => guard,
        Err(()) => return std::process::ExitCode::from(0),
    };

    // From here on, the run can be stopped from outside: the pid file says
    // which process to kill.
    write_pid_file();
    let pid_guard = PidGuard;

    // The path of the file of the script goes down with the run: the
    // runtime knows the file, and the `Edit` and the `Reload` of
    // v2.0.33 have a file to work with.
    let script_path = script.map(|path| path.to_string_lossy().into_owned());
    // A copy of the path for the runner itself: the run of the script takes
    // the path with it, and the runner needs it again when the script asks
    // to run again.
    let the_file = script_path.clone();

    // The script runs on a thread with a stack of its own: the tree's
    // frames are heavier than the ones of v2, and the recursion rail has
    // to fit in the stack of the run. The report is written down there,
    // because a value of the runtime is not `Send` and cannot travel.
    let outcome = run::the_run(move |desktop| {
        let mut runtime = Runtime::new(desktop.as_desktop(), Duration::from_secs_f64(timeout))
            .with_stack_budget(run::STACK_BUDGET)
            .with_source(&source)
            .with_dialect(dialect)
            .with_line_files(line_files)
            .with_line_origins(line_origins);
        // The files the runner read are part of the run: the language
        // crate does no I/O, and the source of a module is handed to it
        // here instead of being read there.
        for module in &modules {
            runtime = runtime.with_module(&module.name, &module.source);
        }
        if wait {
            // The run is a resident one: it stays alive after the
            // statements of the script end.
            runtime = runtime.with_resident(true);
        }
        if timeout <= 0.0 {
            // The `--timeout=0` says that the script is a daemon: the
            // run has no budget of time, and its output is the file
            // of the pid and the stop that reads it.
            runtime = runtime.with_no_budget(true);
        }
        // The runtime knows the file of the script when the host gave
        // one, and the `Edit` and the `Reload` of v2.0.33 have a file
        // to work with.
        if let Some(path) = script_path.as_deref() {
            runtime = runtime.with_script_path(path);
            if !dialect.is_the_v1() {
                let script_file = std::path::Path::new(path);
                let parent = if let Some(dir) =
                    script_file.parent().filter(|p| !p.as_os_str().is_empty())
                {
                    Some(dir.to_path_buf())
                } else {
                    script_file.canonicalize().ok().and_then(|c| {
                        c.parent().map(|p| {
                            let s = p.to_string_lossy();
                            std::path::PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
                        })
                    })
                };
                if let Some(dir) = parent.filter(|p| !p.as_os_str().is_empty()) {
                    let _ = std::env::set_current_dir(dir);
                }
            }
        }
        if !script_args.is_empty() {
            runtime = runtime.with_args(script_args);
        }
        if let Some(ref addr) = debug_addr {
            let dbg_path = script_path.as_deref().unwrap_or("*");
            match ahk::debug::DbgpClient::connect(addr, dbg_path) {
                Ok(dbg) => runtime = runtime.with_debugger(dbg),
                Err(reason) => {
                    eprintln!("{reason}");
                    return (String::new(), String::new(), Some(reason), false, false, Some(2));
                }
            }
        }
        let report = runtime.run_and_stay_owned(statements);
        if is_debugging || is_error_stdout {
            use std::io::Write as _;
            if !report.console.is_empty() {
                print!("{}", report.console);
            }
            if !report.stderr_console.is_empty() {
                eprint!("{}", report.stderr_console);
            }
            if let Some(err) = &report.error {
                if is_error_stdout {
                    println!("{err}");
                } else {
                    eprintln!("{err}");
                }
            }
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().flush();
            drop(runtime);
        } else {
            drop(runtime);
        }
        let payload = if is_debugging || is_error_stdout {
            String::new()
        } else {
            let mut notes = report.notes.clone();
            notes.extend(desktop.notes());
            report::the_report(&report, &notes)
        };
        (
            payload,
            report.console,
            report.error,
            report.ok,
            report.reload,
            report.exit_code,
        )
    });
    let (payload, _dbg_console, _dbg_error, ok, reload, exit_code) = match outcome {
        Ok(answer) => answer,
        Err(reason) => {
            eprintln!("{reason}");
            return std::process::ExitCode::from(1);
        }
    };
    // The script asked to run again: release our single-instance / pid locks
    // first so the child sees a clean slate and won't race on `clear_pid_file`.
    if reload
        && let Some(path) = the_file.as_deref()
    {
        #[cfg(unix)]
        drop(instance_guard);
        drop(pid_guard);
        if let Err(reason) = the_script_runs_again(path, &arguments, compiled.is_some()) {
            eprintln!("the script did not run again: {reason}");
            return std::process::ExitCode::from(2);
        }
    }
    if !is_debugging && !is_error_stdout {
        println!("{payload}");
    }
    if !ok
        && is_file
        && !has_console
        && !is_debugging
        && !is_error_stdout
        && !ahk::dialogs::the_dialogs_answer_themselves()
        && !ahk::dialogs::the_gui_is_headless()
    {
        let msg = the_error_of_payload(&payload).unwrap_or_else(|| "the script failed".to_string());
        the_gui_error(&msg);
    }
    // The exit code goes out through the return, and not through
    // `process::exit`: that one leaves without running the destructors, and
    // the guard that removes the pid file is a destructor.
    //
    // The code that the script asked for is the code of the process:
    // measured on the binary of v1.1.37.02, the `ExitApp, 1` leaves the
    // code one and the process ends with it, and the same is the `ExitApp(1)`
    // of the v2.0.33.
    let code = exit_code.unwrap_or(if ok { 0 } else { 1 });
    std::process::ExitCode::from(code as u8)
}

/// The script runs again, in a process of its own.
///
/// The program is the runner itself -- the script of the tree is run by it
/// -- and the file of the script is the one argument: the run goes on with
/// the same file and the same arguments.
///
/// The command line of the new instance is the command line of this one:
/// the flags of the runner first, then the file of the script, then the
/// arguments of the script. A flag that the caller gave to the script stays
/// an argument of the script.
fn the_script_runs_again(
    script: &str,
    arguments: &TheArguments,
    is_compiled: bool,
) -> Result<(), String> {
    let program = std::env::current_exe()
        .map_err(|error| format!("the machine did not say what this program is: {error}"))?;
    let mut command = std::process::Command::new(program);
    command.args(&arguments.flags);
    if !is_compiled {
        command.arg(script);
    }
    command.args(&arguments.script_args);
    command
        .stdin(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("the machine did not start the script again: {error}"))
}

/// The file of the script, when the host gave one.
///
/// The runner reads the script from the standard input, and a host that
/// runs a file of its own names the file here: the path is the one
/// argument that is not a flag. A run with no such argument keeps the
/// behaviour of the runner that reads the standard input, and the runtime
/// has no file.
/// Attach to the console of the parent (the terminal that launched us),
/// and point the standard handles at it when they are not already set
/// (a redirection keeps its own handles). A GUI-subsystem binary otherwise
/// has no console, so a double-click or a drag-drop shows no terminal.
#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn AttachConsole(id: u32) -> i32;
        pub fn GetStdHandle(h: u32) -> *mut c_void;
        pub fn SetStdHandle(h: u32, v: *mut c_void) -> i32;
        pub fn CloseHandle(h: *mut c_void) -> i32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sec: *const c_void,
            disp: u32,
            flags: u32,
            tmpl: *mut c_void,
        ) -> *mut c_void;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        pub fn SHChangeNotify(event: i32, flags: u32, a: *const c_void, b: *const c_void);
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
}

/// Attach to the console of the parent (the terminal that launched us),
/// and point the standard handles at it when they are not already set
/// (a redirection keeps its own handles). A GUI-subsystem binary otherwise
/// has no console, so a double-click or a drag-drop shows no terminal.
#[cfg(windows)]
fn the_parent_console() -> bool {
    const ATTACH_PARENT: u32 = u32::MAX;
    const STD_IN: u32 = -10i32 as u32;
    const STD_OUT: u32 = -11i32 as u32;
    const STD_ERR: u32 = -12i32 as u32;
    unsafe {
        if ffi::AttachConsole(ATTACH_PARENT) == 0 {
            return false; // no parent console: double-click / drag-drop, stay silent
        }
        let invalid = -1isize as *mut std::ffi::c_void;
        let conout = wide("CONOUT$");
        let conin = wide("CONIN$");
        let out = ffi::CreateFileW(conout.as_ptr(), 0x4000_0000, 3, std::ptr::null(), 3, 0, std::ptr::null_mut());
        let inp = ffi::CreateFileW(conin.as_ptr(), 0x8000_0000, 3, std::ptr::null(), 3, 0, std::ptr::null_mut());
        let out_valid = !out.is_null() && out != invalid;
        let inp_valid = !inp.is_null() && inp != invalid;
        let mut used_out = false;
        let mut used_inp = false;
        let h = ffi::GetStdHandle(STD_OUT);
        if (h.is_null() || h == invalid) && out_valid {
            ffi::SetStdHandle(STD_OUT, out);
            used_out = true;
        }
        let h = ffi::GetStdHandle(STD_ERR);
        if (h.is_null() || h == invalid) && out_valid {
            ffi::SetStdHandle(STD_ERR, out);
            used_out = true;
        }
        let h = ffi::GetStdHandle(STD_IN);
        if (h.is_null() || h == invalid) && inp_valid {
            ffi::SetStdHandle(STD_IN, inp);
            used_inp = true;
        }
        if out_valid && !used_out {
            ffi::CloseHandle(out);
        }
        if inp_valid && !used_inp {
            ffi::CloseHandle(inp);
        }
    }
    true
}

/// In file mode with no console (double-click / drag-drop), a failure is
/// shown as a message box, the way the original AutoHotkey reports a script
/// that does not load or run.
#[cfg(windows)]
fn the_gui_error(message: &str) {
    unsafe {
        ffi::MessageBoxW(std::ptr::null_mut(), wide(message).as_ptr(), wide("ahk").as_ptr(), 0x10);
    }
}

/// A desktop that is not Windows has no message box of the machine to show
/// the failure with: the report on the standard output is the whole of it.
#[cfg(not(windows))]
fn the_gui_error(_message: &str) {}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The `error` field of a report payload, for the message box of a failed
/// run in file mode. A naive scan of the JSON string is enough for a dialog.
fn the_error_of_payload(payload: &str) -> Option<String> {
    let at = payload.find("\"error\":\"")? + "\"error\":\"".len();
    let rest = &payload[at..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => break,
            },
            other => out.push(other),
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

/// The next argument, when it is the address of the server and not another
/// flag of the runner.
///
/// WHY: `--serve 7740` names the port in the next argument, and
/// `--serve --timeout=1` does not name an address at all. An argument
/// that starts with `-` is a flag, and a flag is never an address.
fn the_address_of(next: Option<&str>) -> Option<&str> {
    let next = next?;
    if next.starts_with('-') {
        return None;
    }
    Some(next)
}

fn the_association(register: bool) -> std::process::ExitCode {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "ahk.exe".to_string());
        let reg = |args: &[&str]| -> bool {
            std::process::Command::new("reg")
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if register {
            let open = format!("\"{}\" \"%1\"", exe);
            let mut ok = reg(&["add", "HKCU\\Software\\Classes\\.ahk", "/ve", "/d", "ahk.Script", "/f"])
                && reg(&["add", "HKCU\\Software\\Classes\\ahk.Script", "/ve", "/d", "AutoHotkey Script (ahk rust)", "/f"])
                && reg(&["add", "HKCU\\Software\\Classes\\ahk.Script\\DefaultIcon", "/ve", "/d", &format!("{},0", exe), "/f"])
                && reg(&["add", "HKCU\\Software\\Classes\\ahk.Script\\shell\\open\\command", "/ve", "/d", &open, "/f"]);
            // The shell may still pick the progid the original installer left
            // (ahk_auto_file / AutoHotkeyScript); point their open command at
            // this runner too, so whichever it chooses runs the tree.
            for progid in ["ahk_auto_file", "AutoHotkeyScript"] {
                ok &= reg(&["add", &format!("HKCU\\Software\\Classes\\{}\\shell\\open\\command", progid), "/ve", "/d", &open, "/f"]);
            }
            if ok {
                // Windows 10/11 keeps a per-user override (UserChoice /
                // UserChoiceLatest) that wins over the classes default; drop
                // it so the .ahk default (ahk.Script) is the handler.
                let ux = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.ahk";
                reg(&["delete", &format!("{}\\UserChoice", ux), "/f"]);
                reg(&["delete", &format!("{}\\UserChoiceLatest", ux), "/f"]);
                // Tell the shell the association changed, so explorer picks
                // the new handler without a logoff.
                unsafe { ffi::SHChangeNotify(0x0800_0000, 0x1000, std::ptr::null(), std::ptr::null()); }
                println!("associated .ahk with {} (open runs resident)", exe);
                return std::process::ExitCode::from(0);
            }
            eprintln!("the association could not be written");
            return std::process::ExitCode::from(1);
        }
        let ok = reg(&["delete", "HKCU\\Software\\Classes\\.ahk", "/f"])
            & reg(&["delete", "HKCU\\Software\\Classes\\ahk.Script", "/f"]);
        println!(".ahk association removed (the machine's handler returns)");
        std::process::ExitCode::from(if ok { 0 } else { 1 })
    }
    #[cfg(not(windows))]
    {
        let _ = register;
        eprintln!("the .ahk file association is a thing of Windows");
        std::process::ExitCode::from(1)
    }
}

/// The compilation of a script into an executable.
///
/// The executable is the runner with the script of it at the end, and the
/// includes of the script are resolved before it is written: the
/// executable carries the whole script and needs nothing else.
fn the_compilation(asked: Option<&'static dyn Dialect>, arguments: &TheArguments) -> std::process::ExitCode {
    let script_raw = arguments.script.clone();
    let Some(script_raw) = script_raw else {
        eprintln!("the compilation needs the script to compile");
        return std::process::ExitCode::from(2);
    };
    let path = the_full_path(&script_raw);
    let source = match includes::read_script_file(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("the script {:?} cannot be read: {error}", path);
            return std::process::ExitCode::from(2);
        }
    };
    // The includes are resolved before the script is written: the
    // executable is the script and the runner, and it needs no other file.
    let base = path.parent().unwrap_or(Path::new("."));
    let dialect = asked
        .or_else(|| dialect::the_dialect_of_the_source(&source))
        .unwrap_or_else(dialect::v2);
    let source = match includes::resolve_includes(
        &source,
        base,
        Some(&path),
        &mut Vec::new(),
        dialect,
    ) {
        Ok(source) => source,
        Err(refusal) => {
            eprintln!(
                "the include of the line {} is refused: {}",
                refusal.line, refusal.message
            );
            return std::process::ExitCode::from(2);
        }
    };
    match compile::compile(&path.to_string_lossy(), &source) {
        Ok(target) => {
            println!("{}", target.display());
            std::process::ExitCode::from(0)
        }
        Err(failure) => {
            eprintln!("{}", failure.0);
            std::process::ExitCode::from(2)
        }
    }
}

/// The command line of the runner, cut in two at the path of the script.
///
/// The flags of the runner are the arguments that come **before** the path
/// of the script, and every argument that comes **after** it belongs to the
/// script: it is an `A_Args` of the run and it is never read as a flag of
/// the runner. A caller that runs `ahk probe.ahk --auto-ok` gives the script
/// an argument that is called `--auto-ok`, and the dialogs of the machine
/// keep waiting for a person.
struct TheArguments {
    /// The flags of the runner, in the order they were given.
    flags: Vec<String>,
    /// The path of the script, when the command line names one.
    script: Option<PathBuf>,
    /// The arguments of the script, in the order they were given.
    script_args: Vec<String>,
}

/// The command line of the process, cut in two.
fn the_arguments() -> TheArguments {
    the_arguments_of(std::env::args().skip(1))
}

/// The cut of a command line: the flags, the path of the script and the
/// arguments of the script.
///
/// The first argument that does not start with `-` is the path of the
/// script, and the cut is there: nothing after it is a flag of the runner.
/// The one exception is the address of `--serve`: the argument that follows
/// `--serve` and does not start with `-` is the address of the server, and
/// it is not a path of a script.
fn the_arguments_of(argv: impl Iterator<Item = String>) -> TheArguments {
    let mut flags = Vec::new();
    let mut script = None;
    let mut script_args = Vec::new();
    let mut takes_value = false;
    let mut in_spy = false;
    for argument in argv {
        if script.is_some() {
            script_args.push(argument);
            continue;
        }
        if takes_value && !argument.starts_with('-') {
            flags.push(argument);
            takes_value = false;
            continue;
        }
        if argument == "--spy" {
            in_spy = true;
        }
        takes_value = argument == "--serve"
            || argument == "--mcp-config"
            || (in_spy && argument.eq_ignore_ascii_case("--theme"));
        if argument.starts_with('-')
            || argument.eq_ignore_ascii_case("/Execute")
            || argument.eq_ignore_ascii_case("/Debug")
            || argument.to_ascii_lowercase().starts_with("/debug=")
            || argument.eq_ignore_ascii_case("/ErrorStdOut")
            || argument.to_ascii_lowercase().starts_with("/errorstdout=")
        {
            flags.push(argument);
        } else {
            script = Some(PathBuf::from(argument));
        }
    }
    TheArguments {
        flags,
        script,
        script_args,
    }
}

fn the_debug_addr(flags: &[String]) -> Option<String> {
    for arg in flags {
        let lower = arg.to_ascii_lowercase();
        if lower == "--debug" || lower == "/debug" {
            return Some("127.0.0.1:9000".to_string());
        }
        if lower.starts_with("--debug=") {
            let rest = &arg[8..];
            return Some(if rest.trim().is_empty() {
                "127.0.0.1:9000".to_string()
            } else {
                rest.trim().to_string()
            });
        }
        if lower.starts_with("/debug=") {
            let rest = &arg[7..];
            return Some(if rest.trim().is_empty() {
                "127.0.0.1:9000".to_string()
            } else {
                rest.trim().to_string()
            });
        }
    }
    None
}

/// The path of the script as a full path.
///
/// An absolute path is kept as it is, and a relative one is joined with
/// the working directory: `A_ScriptFullPath` is a full path, and the
/// `Edit` and the `Reload` of v2.0.33 need one. The working directory
/// that cannot be read leaves the path as it is, and the run fails on the
/// file that is not there.
///
/// The path has the separator of the Windows, and not the one of the
/// shell that launched the runner: the host of the runner may write the
/// path with the slash, and the names of the script are the ones that
/// the v1 writes.
///
/// Measured on the binary of v1.1.37.02: the script of
/// the path "C:/Users/some/some.ahk" has the `A_ScriptFullPath` of
/// "C:\\Users\\some\\some.ahk", the `A_ScriptDir` of
/// "C:\\Users\\<user>" and the `A_ScriptName` of "some.ahk".
fn the_full_path(path: &Path) -> PathBuf {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(directory) => directory.join(path),
            Err(_) => path.to_path_buf(),
        }
    };
    #[cfg(windows)]
    let path = PathBuf::from(path.to_string_lossy().replace('/', "\\"));
    path
}

/// The usage of the runner.
///
/// The runner has no man page, and the host that calls it is a program:
/// the usage is a few lines, and it says that the script may come from a
/// file.
fn the_help() -> String {
    let mut text = String::new();
    text.push_str("usage: ahk [flags] [script] [arguments of the script]\n");
    text.push('\n');
    text.push_str(
        "The script comes from the standard input, and the report goes to the\n\
         standard output. A path as the one argument that is not a flag names\n\
         the file of the script: the file is read instead of the standard\n\
         input, the includes are resolved against its directory, and the\n\
         runtime knows the file.\n",
    );
    text.push('\n');
    text.push_str(
        "The flags of the runner are the arguments before the path of the\n\
         script. Every argument after the path belongs to the script: it is\n\
         an A_Args of the run, and the runner never reads it as a flag of\n\
         its own -- `ahk probe.ahk --auto-ok` gives the script an argument\n\
         that is called --auto-ok, and no dialog of the machine answers by\n\
         itself.\n",
    );
    text.push('\n');
    text.push_str("flags:\n");
    text.push_str("  --dialect=v1     speak the v1 dialect instead of the v2\n");
    text.push_str("  --dialect=h1|h2  the v1 or the v2 with the additions of the AHK_H\n");
    text.push_str("                   (a script that names its dialect in #Requires\n");
    text.push_str("                   is spoken in it; the flag overrules the script)\n");
    text.push_str("  --timeout=N      stop the script after N seconds (60 by default,\n");
    text.push_str("                   and 0 means that the run has no budget of time)\n");
    text.push_str("  --wait           keep the run alive after the statements of the script end\n");
    text.push_str("  --check          load the script and do not run it: the answer is\n");
    text.push_str("                   the load, and the script never runs\n");
    text.push_str("  --associate      register .ahk to open with this runner (Windows)\n");
    text.push_str("  --unassociate    remove the .ahk association (Windows)\n");
    text.push_str("  --install-gnome-bridge\n");
    text.push_str("                   install the optional GNOME Shell Wayland D-Bus bridge (Linux)\n");
    text.push_str("  --compile        write an executable that carries the script: the\n");
    text.push_str("                   runner with the script at the end of it\n");
    text.push_str("  --spy            launch Apache-2.0 Window Spy with UIA (GUI when available, else text; --gui / --text / --once [--json] / --theme=auto|dark|light / --events)\n");
    text.push_str("  --debug[=addr]   connect to a DBGp IDE/server on host:port (default 127.0.0.1:9000; alias /Debug[=addr])\n");
    text.push_str("  --auto-ok        answer the dialog of the machine by itself: a\n");
    text.push_str("                   MsgBox answers OK and no window waits for a click\n");
    text.push_str("  --headless-gui   keep GUI windows and ToolTips in memory without rendering\n");
    text.push_str("                   (default under --debug unless --render-gui is passed)\n");
    text.push_str("  --render-gui     render GUI windows and ToolTips normally during --debug\n");
    text.push_str("  --mcp            serve a Model Context Protocol server on stdio (check/run/surface/v1/diff/artifact_query + prompts & resources)\n");
    text.push_str("                   the dialogs answer themselves unless AHK_MCP_DIALOGS=wait, and a run\n");
    text.push_str("                   has the seconds of AHK_MCP_TIMEOUT (ten by default)\n");
    text.push_str("  --mcp-config[=client]\n");
    text.push_str("                   print ready-to-paste MCP client configuration (claude|cursor|antigravity|vscode|codex|json|toml|all; add --json)\n");
    text.push_str("  --serve[=addr]   serve the same MCP on a socket (127.0.0.1:7739 by default);\n");
    text.push_str("                   every connection carries the token of AHK_MCP_TOKEN first, and a\n");
    text.push_str("                   server whose environment names no token does not listen\n");
    text.push_str("  --surface        print the names of the dialect and the state of each\n");
    text.push_str("  --surface --json the same table, as JSON\n");
    text.push_str("  --behavior       with --surface, say whether each name works\n");
    text.push_str("  -V, --version    print the version and exit\n");
    text.push_str("  --help           print this usage\n");
    text
}

/// The dialect that the run speaks.
///
/// The v2 is the dialect of the tree, and it is the one of every run that
/// does not ask for another one. The `--dialect=v1` asks for the legacy
/// dialect of AutoHotkey, which is measured on the binary of v1.1.37.02.
fn the_dialect(flags: &[String]) -> Option<&'static dyn Dialect> {
    let asked = flags.iter().find_map(|argument| {
        argument
            .strip_prefix("--dialect=")
            .map(|value| value.to_lowercase())
    });
    match asked.as_deref() {
        Some("v1") => Some(dialect::v1()),
        // The v1 with the additions of the AHK_H, and the v2 with them:
        // the two gates of the fork, whose contract is `crates/ahk/src/h.rs`.
        Some("h1") => Some(dialect::h1()),
        Some("h2") => Some(dialect::h2()),
        // The mechanisms of v2.1 beside the v2.0.19: the names and the tables
        // are the ones of the v2, and the mechanisms that the v2.1 adds are the
        // ones that the gate turns on.
        Some("v2.1") | Some("v2_1") => Some(dialect::v2_1()),
        // The dialect of KeySharp: the v2.1 mechanisms and the extensions of
        // KeySharp beside them. The refusal names the dialects the tree
        // speaks, and this one is the third of them.
        Some("ks") => Some(dialect::ks()),
        // The KeySharp without the mechanisms of the v2.1: the two
        // switches of the dialect are orthogonal, and this is the fourth
        // combination of them.
        Some("ks20") | Some("ks2.0") => Some(dialect::ks_20()),
        Some("v2") => Some(dialect::v2()),
        // No dialect was asked for: the script itself may name one, and the
        // caller decides after reading it.
        None => None,
        Some(other) => {
            eprintln!(
                "the dialect {other} is not one this tree speaks: the tree speaks v1, v2, v2.1, ks, ks20, h1 and h2."
            );
            std::process::exit(2);
        }
    }
}

/// Print the surface of v2 and where every name of it stands here.
///
/// The report is a line for every name of the surface and a summary at
/// the end: the number is the point of the command, and it is what makes
/// "what is missing" a measurement and not an opinion.
fn print_surface(dialect: &'static dyn Dialect, behaviour: bool) {
    let entries = surface::entries_of(dialect);
    let mut out = String::new();
    for entry in &entries {
        out.push_str(&entry.line());
        if behaviour
            && let Some(answer) = ahk::behavior::behaviour_of(dialect, &entry.full_name())
        {
            out.push_str("\tbehaviour=");
            out.push_str(&answer);
        }
        out.push('\n');
    }
    out.push_str(&surface::summary_of(&entries, dialect).text());
    out.push('\n');
    print!("{out}");
}

/// Print the surface of the dialect as JSON.
///
/// The text of the surface is for a human, and the JSON is for the CI: the
/// numbers of the summary and the state of every name, with the reason of
/// the ones that are refused or that are pending.
///
/// The plan of the v1 dialect asks for this shape: "the JSON, for the CI,
/// is a piece of F5".
fn print_surface_json(dialect: &'static dyn Dialect, behaviour: bool) {
    let entries = surface::entries_of(dialect);
    let summary = surface::summary_of(&entries, dialect);
    let mut report = json::Object::new(64 * 1024);
    report.text("dialect", summary.dialect);
    report.number("total", summary.total as i64);
    report.number("values", summary.values as i64);
    report.number("refusals", summary.refusals as i64);
    report.number("pending", summary.pending as i64);
    report.number("exported", summary.exported as i64);
    report.number("not_a_name", summary.not_a_name as i64);
    report.field("entries", |out| {
        out.push('[');
        for (index, entry) in entries.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            let mut row = json::Object::new(96);
            row.text("name", entry.name);
            row.text("kind", entry.kind.as_str());
            row.text(
                "state",
                match entry.state {
                    surface::State::Value => "value",
                    surface::State::Refusal(_) => "refusal",
                    surface::State::Exported(_) => "exported",
                    surface::State::NotAName(_) => "not_a_name",
                    surface::State::Pending(_) => "pending",
                },
            );
            if !entry.class.is_empty() {
                row.text("class", entry.class);
            }
            if let surface::State::Refusal(reason)
            | surface::State::Exported(reason)
            | surface::State::NotAName(reason)
            | surface::State::Pending(reason) = entry.state
            {
                row.text("reason", reason);
            }
            if behaviour
                && let Some(answer) = ahk::behavior::behaviour_of(dialect, &entry.full_name())
            {
                row.text("behavior", &answer);
            }
            out.push_str(&row.finish());
        }
        out.push(']');
    });
    println!("{}", report.finish());
}

/// Removes the pid file when the run ends, however it ends.
struct PidGuard;

impl Drop for PidGuard {
    fn drop(&mut self) {
        clear_pid_file();
    }
}

#[cfg(test)]
mod the_tests_of_the_arguments {
    use super::*;

    /// The cut of a command line given as the words of it.
    fn the_cut(words: &[&str]) -> TheArguments {
        the_arguments_of(words.iter().map(|word| word.to_string()))
    }

    /// A flag after the path of the script is an argument of the script:
    /// the `--auto-ok` of a script does not answer the dialogs of the
    /// machine, and the `--check` of a script does not stop the run.
    #[test]
    fn a_flag_after_the_path_of_the_script_is_an_argument_of_the_script() {
        let cut = the_cut(&["probe.ahk", "--auto-ok", "--check", "--timeout=1"]);
        assert!(cut.flags.is_empty(), "the flags are {:?}", cut.flags);
        assert_eq!(cut.script, Some(PathBuf::from("probe.ahk")));
        assert_eq!(cut.script_args, ["--auto-ok", "--check", "--timeout=1"]);
    }

    /// The flags before the path of the script are the flags of the runner,
    /// and the arguments after it are the arguments of the script.
    #[test]
    fn the_flags_before_the_path_are_the_flags_of_the_runner() {
        let cut = the_cut(&["--auto-ok", "--timeout=5", "probe.ahk", "one", "two"]);
        assert_eq!(cut.flags, ["--auto-ok", "--timeout=5"]);
        assert_eq!(cut.script, Some(PathBuf::from("probe.ahk")));
        assert_eq!(cut.script_args, ["one", "two"]);
    }

    /// A command line with no path is all flags: the script comes from the
    /// standard input.
    #[test]
    fn a_command_line_without_a_path_is_all_flags() {
        let cut = the_cut(&["--auto-ok", "--check"]);
        assert_eq!(cut.flags, ["--auto-ok", "--check"]);
        assert_eq!(cut.script, None);
        assert!(cut.script_args.is_empty());
    }

    /// The address that follows `--serve` is the address of the server and
    /// not the path of a script.
    #[test]
    fn the_address_of_the_serve_is_not_the_path_of_a_script() {
        let cut = the_cut(&["--serve", "7740"]);
        assert_eq!(cut.flags, ["--serve", "7740"]);
        assert_eq!(cut.script, None);
        let cut = the_cut(&["--serve", "--timeout=1"]);
        assert_eq!(cut.flags, ["--serve", "--timeout=1"]);
        assert_eq!(cut.script, None);
    }

    /// An argument of the script that is not a flag is an argument of the
    /// script as well, and a flag after it is one too.
    #[test]
    fn every_argument_after_the_path_belongs_to_the_script() {
        let cut = the_cut(&["probe.ahk", "one", "--wait", "two"]);
        assert!(cut.flags.is_empty());
        assert_eq!(cut.script_args, ["one", "--wait", "two"]);
    }

    #[test]
    fn spy_theme_value_stays_in_flags() {
        let cut = the_cut(&["--spy", "--theme", "dark"]);
        assert_eq!(cut.flags, ["--spy", "--theme", "dark"]);
        assert_eq!(cut.script, None);
    }

    #[cfg(unix)]
    #[test]
    fn single_instance_mode_handles_comma_and_non_ascii_lines() {
        assert_eq!(
            single_instance_mode("msg := \"ééé\"\n#SingleInstance, Force ; comment\n"),
            Some("force")
        );
        assert_eq!(single_instance_mode("áááééé\n"), None);
    }

    #[test]
    fn error_stdout_flag_is_parsed_before_script_path() {
        let cut = the_cut(&["/ErrorStdOut=UTF-8", "probe.ahk", "output"]);
        assert_eq!(cut.flags, ["/ErrorStdOut=UTF-8"]);
        assert_eq!(cut.script, Some(PathBuf::from("probe.ahk")));
        assert_eq!(cut.script_args, ["output"]);
    }

    #[test]
    fn mcp_config_flag_and_value_respect_script_boundary() {
        let cut = the_cut(&["--mcp-config", "claude"]);
        assert_eq!(cut.flags, ["--mcp-config", "claude"]);
        assert_eq!(cut.script, None);

        let cut = the_cut(&["--mcp-config=vscode"]);
        assert_eq!(cut.flags, ["--mcp-config=vscode"]);
        assert_eq!(cut.script, None);

        let cut = the_cut(&["--mcp-config", "--json"]);
        assert_eq!(cut.flags, ["--mcp-config", "--json"]);
        assert_eq!(cut.script, None);

        let cut = the_cut(&["probe.ahk", "--mcp-config", "claude"]);
        assert!(cut.flags.is_empty(), "the flags are {:?}", cut.flags);
        assert_eq!(cut.script, Some(PathBuf::from("probe.ahk")));
        assert_eq!(cut.script_args, ["--mcp-config", "claude"]);
    }

    #[test]
    fn version_flags_precede_script_and_leave_script_args_intact() {
        let long_cut = the_cut(&["--version"]);
        assert_eq!(long_cut.flags, ["--version"]);
        assert_eq!(long_cut.script, None);

        let short_cut = the_cut(&["-V"]);
        assert_eq!(short_cut.flags, ["-V"]);
        assert_eq!(short_cut.script, None);

        let script_cut = the_cut(&["probe.ahk", "--version", "-V"]);
        assert!(script_cut.flags.is_empty());
        assert_eq!(script_cut.script, Some(PathBuf::from("probe.ahk")));
        assert_eq!(script_cut.script_args, ["--version", "-V"]);
    }
}
