//! The runner: a script on stdin, a report on stdout.
//!
//! This is the binary that runs on the lab box. The MCP hands it a script
//! over stdin -- in memory, never a file -- and reads the report back.
//!
//! ```sh
//! echo 'FileAppend "hello", "*"' | ahk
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

use ahk_cli::{compile, includes, load, report, run};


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

/// Parse `#SingleInstance Force|Ignore|Off` from script source, ignoring `;` line
fn strip_trailing_comment(line: &str) -> &str {
    for (idx, byte) in line.bytes().enumerate() {
        if byte == b';'
            && idx > 0
            && line.as_bytes()[idx - 1].is_ascii_whitespace()
        {
            return &line[..idx];
        }
    }
    line
}

/// Inspect the script source for a `#SingleInstance Force|Ignore|Off` directive.
///
/// Respects both space and comma separator forms (`#SingleInstance, Force`),
/// strips trailing `;` comments safely across UTF-8 characters, and ignores
/// `;` comments, `/* ... */` block comments, and `(...)` continuation sections.
#[cfg_attr(not(unix), allow(dead_code))]
fn single_instance_mode(source: &str) -> Option<&'static str> {
    let mut mode: Option<&'static str> = None;
    let mut in_block_comment = false;
    let mut in_continuation = false;
    for raw_line in source.lines() {
        let mut line = raw_line;
        if in_block_comment {
            if let Some(end) = line.find("*/") {
                in_block_comment = false;
                line = &line[end + 2..];
            } else {
                continue;
            }
        }
        let trimmed_start = line.trim_start();
        if in_continuation {
            if trimmed_start.starts_with(')') {
                in_continuation = false;
            }
            continue;
        }
        if let Some(after_open) = trimmed_start.strip_prefix("/*") {
            if let Some(end) = after_open.find("*/") {
                line = &after_open[end + 2..];
            } else {
                in_block_comment = true;
                continue;
            }
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        let code_no_comment = strip_trailing_comment(trimmed).trim_end();
        if trimmed.starts_with('(') || code_no_comment.ends_with('(') {
            in_continuation = true;
            continue;
        }
        if !code_no_comment
            .as_bytes()
            .get(..15)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"#singleinstance"))
        {
            continue;
        }
        let rest = code_no_comment[15..]
            .trim_start()
            .trim_start_matches(',')
            .trim_start();
        let arg = rest
            .split(|c: char| c.is_whitespace())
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
fn instance_lock_file(script: &std::path::Path) -> PathBuf {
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
        .join(format!("{hash:016x}.lock"))
}

#[cfg(unix)]
struct InstanceGuard {
    _file: std::fs::File,
}

#[cfg(unix)]
fn write_pid_to_lock(file: &mut std::fs::File, pid: u32) {
    use std::io::{Seek as _, SeekFrom, Write as _};
    let _ = file.set_len(0);
    let _ = file.seek(SeekFrom::Start(0));
    let _ = writeln!(file, "{pid}");
    let _ = file.flush();
}

#[cfg(unix)]
fn process_is_ahk(pid: i32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(self_exe) = std::fs::read_link("/proc/self/exe") else {
            return false;
        };
        let Ok(other_exe) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
            return false;
        };
        self_exe == other_exe
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        true
    }
}

/// Enforce `#SingleInstance Force` / `Ignore` for file-based scripts on Unix
/// using advisory `flock` locking so stale PID files can never kill unrelated processes.
#[cfg(unix)]
fn enforce_single_instance(
    script: Option<&std::path::Path>,
    source: &str,
) -> Result<Option<InstanceGuard>, ()> {
    use std::os::unix::io::AsRawFd;
    let Some(script) = script else {
        return Ok(None);
    };
    let Some(mode) = single_instance_mode(source) else {
        return Ok(None);
    };
    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let path = instance_lock_file(script);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
    {
        Ok(f) => f,
        Err(_) => return Ok(None),
    };
    let me = std::process::id();
    if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
        if mode == "ignore" {
            return Err(());
        }
        if mode == "force" {
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(other) = text.trim().parse::<i32>()
                && other > 0
                && other as u32 != me
                && process_is_ahk(other)
            {
                unsafe {
                    kill(other, 15); // SIGTERM
                }
            }
            for _ in 0..30 {
                if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
                    write_pid_to_lock(&mut file, me);
                    return Ok(Some(InstanceGuard { _file: file }));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    write_pid_to_lock(&mut file, me);
    Ok(Some(InstanceGuard { _file: file }))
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
    let compiled = compile::the_compiled_payload();
    // Internal helper hatch: when a compiled setup binary launches itself with
    // `AHK_INTERNAL_EXTRACT_RUNNER=1 --extract-runner <dst>`, extract an
    // uncompiled clean runner binary to `<dst>` and exit before running script.
    if compiled.is_some()
        && std::env::var_os("AHK_INTERNAL_EXTRACT_RUNNER").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        && let Some(dst) = extract_runner_target_from_env()
    {
        return match compile::extract_clean_runner(None, Path::new(&dst)) {
            Ok(_) => std::process::ExitCode::from(0),
            Err(compile::TheFailure(reason)) => {
                eprintln!("{reason}");
                std::process::ExitCode::from(1)
            }
        };
    }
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
    if let Err(err) = validate_flags(flags) {
        eprintln!("{err}");
        return std::process::ExitCode::from(2);
    }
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
    let compiled_dialect = compiled
        .as_ref()
        .and_then(|c| c.dialect.as_deref())
        .and_then(dialect_from_name);
    let asked = the_dialect(flags).or(compiled_dialect);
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
    let trace_cfg = the_trace_config(flags);
    let is_error_stdout = flags.iter().any(|arg| {
        let lower = arg.to_ascii_lowercase();
        lower == "/errorstdout" || lower.starts_with("/errorstdout=")
    });
    //
    // The address is named in the two ways a command line names one:
    // `--serve=7740` and `--serve 7740`. The second is the next argument,
    // and it is taken only when it is an address or a port -- otherwise it
    // is another flag of the runner and the default port is the one.
    the_environment_of_the_run(flags, is_debugging);
    if let Some(code) = the_flag_the_runner_answers(flags, asked, &arguments) {
        return code;
    }
    let script_args = arguments.script_args.clone();
    let (script, is_file) =
        match the_script_of_the_run(flags, &arguments, compiled.as_ref(), has_console) {
            Ok(script) => script,
            Err(code) => return code,
        };
    let source =
        match the_source_of_the_script(script.as_deref(), compiled.as_ref(), is_error_stdout) {
            Ok(source) => source,
            Err(code) => return code,
        };
    // A script run from a file lives until it ends or is stopped, the way
    // the original AutoHotkey runs it: no budget of time unless one is asked
    // for. A script on stdin keeps the bounded default of the runner.
    let timeout = the_timeout(flags)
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
    let load_res = if let Some(payload) = compiled.as_ref() {
        ahk::modules::clear();
        for (mod_name, _) in &payload.modules {
            ahk::modules::register(mod_name);
        }
        ahk::parse_with(&source, dialect)
            .map(|statements| load::TheLoad {
                source: source.clone(),
                dialect,
                modules: payload
                    .modules
                    .iter()
                    .map(|(name, mod_src)| ahk_cli::modules::Module {
                        name: name.clone(),
                        source: mod_src.clone(),
                        path: script.clone().unwrap_or_default(),
                    })
                    .collect(),
                base: base.to_path_buf(),
                script_path: script.clone(),
                line_files: Vec::new(),
                line_origins: Vec::new(),
                statements,
            })
            .map_err(|error| load::Refusal {
                message: error.message,
                line: error.line,
                column: error.column,
            })
    } else {
        load::the_load(&source, base, script.as_deref(), asked)
    };
    let load = match load_res {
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
    let module_base = load.base;

    // The `--check`: the script is loaded and it does not run. The
    // refusal of the load is the one of the run -- the report and the
    // exit code are the ones of a script that did not parse -- and the
    // answer of the success is the one of the check of the MCP server.
    if flags.iter().any(|argument| {
        argument == "--check"
            || argument.eq_ignore_ascii_case("/Validate")
            || argument.eq_ignore_ascii_case("/v")
    }) {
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
    let is_compiled = compiled.is_some();
    let outcome = run::the_run(move |desktop| {
        let mut runtime = Runtime::new(desktop.as_desktop(), Duration::from_secs_f64(timeout))
            .with_stack_budget(run::STACK_BUDGET)
            .with_source(&source)
            .with_dialect(dialect)
            .with_compiled(is_compiled)
            .with_line_files(line_files)
            .with_line_origins(line_origins);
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
        runtime = runtime.with_module_loader(load::the_module_loader(&module_base, dialect));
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
        if let Some(ref cfg) = trace_cfg {
            runtime = runtime.with_structured_trace_options(cfg.cap, cfg.head, cfg.filter);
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
        if let Some(ref cfg) = trace_cfg
            && let Some(ref path) = cfg.output_path
            && let Some(ref tr) = report.structured_trace
        {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            let trace_json = report::the_trace_json(tr);
            if let Err(err) = std::fs::write(path, trace_json) {
                eprintln!("could not write trace to {}: {err}", path.display());
            }
        }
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
        if let Err(reason) = the_script_runs_again(path, &arguments, is_compiled) {
            eprintln!("the script did not run again: {reason}");
            return std::process::ExitCode::from(2);
        }
    }
    the_report_of_the_run(
        &payload,
        ok,
        exit_code,
        is_file,
        has_console,
        is_debugging,
        is_error_stdout,
    )
}

/// The environment of the run: the dialogs that answer themselves and
/// the windows that are made in the memory of the machine.
///
/// The flags are the ones of the runner and not of the script: an
/// argument that the caller gives to the script never turns the dialogs
/// of the machine into answers of the runner.
fn the_environment_of_the_run(flags: &[String], is_debugging: bool) {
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
}

/// The flags that the runner answers itself, before any script is read:
/// the server, the file association, the bridge of the desktop, the
/// extraction of a clean runner, the compilation and the spy.
///
/// The answer is the code of the process when the flag was answered, and
/// nothing when no flag of this phase was given.
fn the_flag_the_runner_answers(
    flags: &[String],
    asked: Option<&'static dyn dialect::Dialect>,
    arguments: &TheArguments,
) -> Option<std::process::ExitCode> {
    //
    // The address is named in the two ways a command line names one:
    // `--serve=7740` and `--serve 7740`. The second is the next argument,
    // and it is taken only when it is an address or a port -- otherwise it
    // is another flag of the runner and the default port is the one.
    if let Some(position) = flags.iter().position(|argument| argument == "--serve") {
        let rest = flags.get(position + 1).map(|value| value.as_str());
        let address = ahk_cli::serve::the_address(the_address_of(rest));
        if let Err(reason) = ahk_cli::serve::serve(&address) {
            eprintln!("the server did not start: {reason}");
            return Some(std::process::ExitCode::from(1));
        }
        return Some(std::process::ExitCode::from(0));
    }
    if let Some(argument) = flags
        .iter()
        .find_map(|argument| argument.strip_prefix("--serve=").map(|rest| rest.to_string()))
    {
        let address = ahk_cli::serve::the_address(Some(argument.as_str()).filter(|a| !a.is_empty()));
        if let Err(reason) = ahk_cli::serve::serve(&address) {
            eprintln!("the server did not start: {reason}");
            return Some(std::process::ExitCode::from(1));
        }
        return Some(std::process::ExitCode::from(0));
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
        return Some(the_association(register));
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
                    return Some(std::process::ExitCode::from(0));
                }
                Err(reason) => {
                    eprintln!("could not install GNOME Shell bridge extension: {reason}");
                    return Some(std::process::ExitCode::from(1));
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            eprintln!("--install-gnome-bridge is only supported on Linux");
            return Some(std::process::ExitCode::from(1));
        }
    }
    // Extract clean uncompiled runner executable to `PATH`.
    if let Some(dst) = the_flag_value(flags, "--extract-runner", "--extract-runner=") {
        return Some(match compile::extract_clean_runner(None, Path::new(dst)) {
            Ok(written) => {
                println!("{}", written.display());
                std::process::ExitCode::from(0)
            }
            Err(compile::TheFailure(reason)) => {
                eprintln!("{reason}");
                std::process::ExitCode::from(1)
            }
        });
    }
    // The compilation: the script is written into an executable that
    // carries it, and the executable is the runner with the script at the
    // end of it.
    if flags.iter().any(|argument| argument == "--compile") {
        return Some(the_compilation(asked, flags, arguments));
    }
    // The window spy: native GUI with UIA on Windows, or console/once modes.
    if flags.iter().any(|argument| argument == "--spy") {
        return Some(ahk_cli::spy::spy_with_flags(flags));
    }
    None
}

/// The file of the script and whether there is one: the `--dash` of the
/// tree, the file of the caller, and the executable of a compiled script
/// that carries its own source.
fn the_script_of_the_run(
    flags: &[String],
    arguments: &TheArguments,
    compiled: Option<&compile::CompiledPayload>,
    has_console: bool,
) -> Result<(Option<std::path::PathBuf>, bool), std::process::ExitCode> {
    let ask_dash = flags.iter().any(|argument| argument == "--dash");
    let double_click_dash = compiled.is_none()
        && arguments.script.is_none()
        && flags.is_empty()
        && !has_console;
    let dash_script = if ask_dash {
        match find_ux_dash() {
            Some(path) => Some(path),
            None => {
                eprintln!("tools/bar.ahk not found beside {}", std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "ahk".into()));
                return Err(std::process::ExitCode::from(1));
            }
        }
    } else if double_click_dash {
        find_ux_dash()
    } else {
        None
    };
    let script_raw = dash_script.or_else(|| arguments.script.clone());
    let script = script_raw.map(|path| the_full_path(&path));

    // Compiled executables derive `A_ScriptFullPath` / `A_ScriptDir` from the
    // running executable path rather than a build-machine source path.
    let script = if compiled.is_some() {
        std::env::current_exe().ok().or(script)
    } else {
        script
    };
    let is_file = script.is_some();
    Ok((script, is_file))
}

/// The source of the script: the one the executable carries, the one of
/// the file, or the one of the standard input.
fn the_source_of_the_script(
    script: Option<&std::path::Path>,
    compiled: Option<&compile::CompiledPayload>,
    is_error_stdout: bool,
) -> Result<String, std::process::ExitCode> {
    let source = match compiled.as_ref() {
        Some(payload) => payload.source.clone(),
        None => match script {
            Some(path) => match includes::read_script_file(path) {
                Ok(source) => source,
                Err(error) => {
                    // A file that cannot be read is a failure of the load,
                    // and it is reported as one.
                    if is_error_stdout {
                        println!("Error opening script file {}: {error}", path.display());
                    } else {
                        let error =
                            format!("the script \"{}\" cannot be read: {error}", path.display());
                        let report = report::the_failure_of_the_load(&error, 0, 0);
                        println!("{report}");
                    }
                    return Err(std::process::ExitCode::from(2));
                }
            },
            None => {
                let mut source = String::new();
                if let Err(error) = std::io::stdin().read_to_string(&mut source) {
                    eprintln!("cannot read the script: {error}");
                    return Err(std::process::ExitCode::from(2));
                }
                source
            }
        },
    };
    Ok(source)
}

/// The report of the run: the payload of it, the dialog of a script that
/// has no console, and the code of the process.
///
/// The exit code goes out through the return, and not through
/// `process::exit`: that one leaves without running the destructors, and
/// the guard that removes the pid file is a destructor.
fn the_report_of_the_run(
    payload: &str,
    ok: bool,
    exit_code: Option<i32>,
    is_file: bool,
    has_console: bool,
    is_debugging: bool,
    is_error_stdout: bool,
) -> std::process::ExitCode {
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
        let msg = the_error_of_payload(payload).unwrap_or_else(|| "the script failed".to_string());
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

tanukijson::derive_json! {
    struct ErrorPayload<'a> {
        error: Option<std::borrow::Cow<'a, str>>,
        error_line: Option<i64>,
        error_stack: Option<std::borrow::Cow<'a, str>>,
    }
}

fn the_error_of_payload(payload: &str) -> Option<String> {
    let parsed: ErrorPayload<'_> = tanukijson::codec::from_str(payload).ok()?;
    let mut msg = parsed.error.filter(|s| !s.is_empty())?.into_owned();
    // The dialog names the line and the file of the failure, and the stack
    // of it: the person who double-clicked the script sees where it stopped,
    // not only the message. The stack already carries the file and the line
    // of every frame, the way the `Stack` of an error of the v2 does.
    if let Some(line) = parsed.error_line.filter(|&n| n > 0) {
        msg.push_str("\nLine: ");
        msg.push_str(&line.to_string());
    }
    if let Some(stack) = parsed.error_stack.filter(|s| !s.is_empty()) {
        msg.push_str("\n\n");
        msg.push_str(&stack);
    }
    Some(msg)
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
        let _ = reg(&["delete", "HKCU\\Software\\Classes\\ahk_auto_file\\shell\\open\\command", "/f"]);
        let _ = reg(&["delete", "HKCU\\Software\\Classes\\AutoHotkeyScript\\shell\\open\\command", "/f"]);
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
/// includes, libraries, and modules of the script are resolved before it is
/// written: the executable carries the whole script and preserves its dialect.
fn the_compilation(
    asked: Option<&'static dyn Dialect>,
    flags: &[String],
    arguments: &TheArguments,
) -> std::process::ExitCode {
    let script_raw = arguments.script.clone();
    let Some(script_raw) = script_raw else {
        eprintln!("the compilation needs the script to compile");
        return std::process::ExitCode::from(2);
    };
    let path = the_full_path(&script_raw);
    let source = match includes::read_script_file(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("the script {} cannot be read: {error}", path.display());
            return std::process::ExitCode::from(2);
        }
    };
    let base = path.parent().unwrap_or(Path::new("."));
    let loaded = match load::the_load(&source, base, Some(&path), asked) {
        Ok(loaded) => loaded,
        Err(refusal) => {
            eprintln!(
                "the compilation of line {} is refused: {}",
                refusal.line, refusal.message
            );
            return std::process::ExitCode::from(2);
        }
    };
    let dialect_tag = loaded.dialect.the_name_to_parse_again();
    let mod_pairs: Vec<(String, String)> = loaded
        .modules
        .iter()
        .map(|m| (m.name.clone(), m.source.clone()))
        .collect();
    let out_path = the_out_path(flags);
    match compile::compile(
        &path.to_string_lossy(),
        &loaded.source,
        Some(dialect_tag),
        &mod_pairs,
        out_path.as_deref(),
    ) {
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

fn the_out_path(flags: &[String]) -> Option<PathBuf> {
    flags.iter().enumerate().find_map(|(idx, arg)| {
        if let Some(rest) = arg.strip_prefix("--out=").or_else(|| arg.strip_prefix("-o=")) {
            let trimmed = rest.trim();
            return (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
        }
        if (arg == "--out" || arg == "-o")
            && let Some(val) = flags.get(idx + 1)
        {
            return Some(PathBuf::from(val));
        }
        None
    })
}

fn dialect_from_name(name: &str) -> Option<&'static dyn Dialect> {
    match name.to_ascii_lowercase().as_str() {
        "v1" => Some(dialect::v1()),
        "h1" => Some(dialect::h1()),
        "h2" => Some(dialect::h2()),
        "v2.1" | "v2_1" => Some(dialect::v2_1()),
        "ks" => Some(dialect::ks()),
        "ks20" | "ks_20" | "ks2.0" => Some(dialect::ks_20()),
        "au3" | "autoit" => Some(dialect::au3()),
        "v2" => Some(dialect::v2()),
        _ => None,
    }
}

fn is_slash_switch(arg: &str) -> bool {
    let lower = arg.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "/execute"
            | "/debug"
            | "/errorstdout"
            | "/restart"
            | "/r"
            | "/force"
            | "/f"
            | "/validate"
            | "/v"
    ) || lower.starts_with("/debug=")
        || lower.starts_with("/errorstdout=")
        || lower
            .strip_prefix("/cp")
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

fn looks_like_endpoint(arg: &str) -> bool {
    let lower = arg.to_ascii_lowercase();
    if lower.ends_with(".ahk")
        || lower.ends_with(".ah2")
        || lower.ends_with(".ahk2")
        || lower.ends_with(".au3")
    {
        return false;
    }
    let bytes = arg.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
    {
        return false;
    }
    arg.contains(':') || arg.parse::<u16>().is_ok()
}

fn the_timeout(flags: &[String]) -> Option<f64> {
    flags.iter().enumerate().find_map(|(idx, arg)| {
        let raw = if let Some(v) = arg.strip_prefix("--timeout=") {
            Some(v)
        } else if arg == "--timeout" {
            flags.get(idx + 1).map(String::as_str)
        } else {
            None
        }?;
        raw.parse::<f64>()
            .ok()
            .filter(|secs| secs.is_finite() && *secs >= 0.0)
            .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
            .map(|d| d.as_secs_f64())
    })
}

fn validate_flags(flags: &[String]) -> Result<(), String> {
    let mut skip_value = false;
    for (idx, flag) in flags.iter().enumerate() {
        if skip_value {
            skip_value = false;
            continue;
        }
        let lower = flag.to_ascii_lowercase();
        if matches!(
            flag.as_str(),
            "--dialect"
                | "--timeout"
                | "--out"
                | "-o"
                | "--theme"
                | "--view"
                | "--extract-runner"
                | "--trace-cap"
                | "--trace-head"
                | "--trace-filter"
        ) {
            let Some(val) = flags.get(idx + 1) else {
                return Err(format!("flag `{flag}` requires a value"));
            };
            if flag == "--timeout" {
                validate_timeout_value(val)?;
            } else if flag == "--trace-cap" || flag == "--trace-head" {
                validate_usize_value(flag, val)?;
            } else if flag == "--trace-filter" {
                ahk::trace::TraceFilter::parse(val)?;
            }
            skip_value = true;
            continue;
        }
        if matches!(lower.as_str(), "--serve" | "--mcp-config" | "--debug" | "/debug") {
            if let Some(next) = flags.get(idx + 1)
                && !next.starts_with('-')
                && !is_slash_switch(next)
            {
                skip_value = true;
            }
            continue;
        }
        if let Some(raw) = flag.strip_prefix("--timeout=") {
            validate_timeout_value(raw)?;
            continue;
        }
        if let Some(raw) = flag.strip_prefix("--trace-cap=") {
            validate_usize_value("--trace-cap", raw)?;
            continue;
        }
        if let Some(raw) = flag.strip_prefix("--trace-head=") {
            validate_usize_value("--trace-head", raw)?;
            continue;
        }
        if let Some(raw) = flag.strip_prefix("--trace-filter=") {
            ahk::trace::TraceFilter::parse(raw)?;
            continue;
        }
        if flag.starts_with("--dialect=")
            || flag.starts_with("--out=")
            || flag.starts_with("-o=")
            || flag.starts_with("--extract-runner=")
            || flag.starts_with("--theme=")
            || flag.starts_with("--view=")
            || flag.starts_with("--serve=")
            || flag.starts_with("--mcp-config=")
            || flag.starts_with("--trace=")
            || lower.starts_with("--debug=")
            || is_slash_switch(flag)
            || flag == "-"
        {
            continue;
        }
        let known = matches!(
            flag.as_str(),
            "-h" | "--help"
                | "-V"
                | "--version"
                | "--wait"
                | "--check"
                | "--associate"
                | "--unassociate"
                | "--install-gnome-bridge"
                | "--compile"
                | "--dash"
                | "--spy"
                | "--gui"
                | "--text"
                | "--console"
                | "--cli"
                | "--once"
                | "--events"
                | "--event-log"
                | "--smoke"
                | "--enable-atspi"
                | "--auto-ok"
                | "--headless-gui"
                | "--render-gui"
                | "--headless"
                | "--trace"
                | "--mcp"
                | "--surface"
                | "--json"
                | "--behavior"
                | "--behaviour"
        );
        if !known {
            return Err(format!("unknown runner flag: {flag}"));
        }
    }
    Ok(())
}

fn validate_timeout_value(raw: &str) -> Result<(), String> {
    let ok = raw
        .parse::<f64>()
        .ok()
        .filter(|secs| secs.is_finite() && *secs >= 0.0)
        .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
        .is_some();
    if ok {
        Ok(())
    } else {
        Err(format!("invalid --timeout value: `{raw}`"))
    }
}

fn validate_usize_value(flag: &str, raw: &str) -> Result<(), String> {
    raw.parse::<usize>()
        .map(|_| ())
        .map_err(|_| format!("invalid {flag} value: `{raw}`"))
}

struct TraceCliConfig {
    output_path: Option<PathBuf>,
    cap: usize,
    head: usize,
    filter: ahk::trace::TraceFilter,
}

fn the_trace_config(flags: &[String]) -> Option<TraceCliConfig> {
    const DEFAULT_CAP: usize = 65_536;
    let mut enabled = false;
    let mut output_path = None;
    let mut cap = None;
    let mut head = None;
    let mut filter = ahk::trace::TraceFilter::ALL;
    for (idx, flag) in flags.iter().enumerate() {
        if flag == "--trace" {
            enabled = true;
        } else if let Some(path) = flag.strip_prefix("--trace=") {
            enabled = true;
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                output_path = Some(the_full_path(Path::new(trimmed)));
            }
        } else if let Some(raw) = flag.strip_prefix("--trace-cap=") {
            enabled = true;
            cap = raw.parse::<usize>().ok();
        } else if flag == "--trace-cap" {
            enabled = true;
            cap = flags.get(idx + 1).and_then(|v| v.parse::<usize>().ok());
        } else if let Some(raw) = flag.strip_prefix("--trace-head=") {
            enabled = true;
            head = raw.parse::<usize>().ok();
        } else if flag == "--trace-head" {
            enabled = true;
            head = flags.get(idx + 1).and_then(|v| v.parse::<usize>().ok());
        } else if let Some(raw) = flag.strip_prefix("--trace-filter=") {
            enabled = true;
            if let Ok(parsed) = ahk::trace::TraceFilter::parse(raw) {
                filter = parsed;
            }
        } else if flag == "--trace-filter" {
            enabled = true;
            if let Some(raw) = flags.get(idx + 1)
                && let Ok(parsed) = ahk::trace::TraceFilter::parse(raw)
            {
                filter = parsed;
            }
        }
    }
    if !enabled {
        return None;
    }
    let cap = cap.unwrap_or(DEFAULT_CAP);
    let head = head.unwrap_or(cap / 4);
    Some(TraceCliConfig {
        output_path,
        cap,
        head,
        filter,
    })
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
/// The first positional argument (or `*` / `-` stdin marker) starts the script
/// slice, and every trailing argument belongs to `script_args`. `--` ends runner
/// flags so filenames beginning with `-` can be executed cleanly.
fn the_arguments_of(argv: impl Iterator<Item = String>) -> TheArguments {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ExpectValue {
        None,
        Required,
        OptionalEndpoint,
        OptionalWord,
    }
    let mut flags = Vec::new();
    let mut script = None;
    let mut ended_script_slot = false;
    let mut end_of_flags = false;
    let mut script_args = Vec::new();
    let mut expect = ExpectValue::None;
    for argument in argv {
        if ended_script_slot {
            script_args.push(argument);
            continue;
        }
        match expect {
            ExpectValue::Required => {
                flags.push(argument);
                expect = ExpectValue::None;
                continue;
            }
            ExpectValue::OptionalWord if !argument.starts_with('-') && !is_slash_switch(&argument) => {
                flags.push(argument);
                expect = ExpectValue::None;
                continue;
            }
            ExpectValue::OptionalEndpoint
                if !argument.starts_with('-')
                    && !is_slash_switch(&argument)
                    && looks_like_endpoint(&argument) =>
            {
                flags.push(argument);
                expect = ExpectValue::None;
                continue;
            }
            _ => {
                expect = ExpectValue::None;
            }
        }
        if !end_of_flags && argument == "--" {
            end_of_flags = true;
            continue;
        }
        if !end_of_flags && (argument == "*" || argument == "-") {
            ended_script_slot = true;
            continue;
        }
        if !end_of_flags && argument == "--dash" {
            flags.push(argument);
            ended_script_slot = true;
            continue;
        }
        if !end_of_flags && (argument.starts_with('-') || is_slash_switch(&argument)) {
            expect = match argument.as_str() {
                "--dialect"
                | "--timeout"
                | "--out"
                | "-o"
                | "--theme"
                | "--view"
                | "--extract-runner"
                | "--trace-cap"
                | "--trace-head"
                | "--trace-filter" => ExpectValue::Required,
                "--serve" => ExpectValue::OptionalEndpoint,
                "--mcp-config" => ExpectValue::OptionalWord,
                arg if arg.eq_ignore_ascii_case("--debug") || arg.eq_ignore_ascii_case("/debug") => {
                    ExpectValue::OptionalEndpoint
                }
                _ => ExpectValue::None,
            };
            flags.push(argument);
        } else {
            script = Some(PathBuf::from(argument));
            ended_script_slot = true;
        }
    }
    TheArguments {
        flags,
        script,
        script_args,
    }
}

fn the_debug_addr(flags: &[String]) -> Option<String> {
    for (idx, arg) in flags.iter().enumerate() {
        let lower = arg.to_ascii_lowercase();
        if lower == "--debug" || lower == "/debug" {
            let next = flags
                .get(idx + 1)
                .filter(|v| !v.starts_with('-') && looks_like_endpoint(v))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some(next.unwrap_or_else(|| "127.0.0.1:9000".to_string()));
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
    text.push_str("  --dialect=au3    speak the AutoIt v3 dialect (alias: autoit; auto for .au3)\n");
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
    text.push_str("  -o, --out=PATH   output executable path for --compile\n");
    text.push_str("  --extract-runner=PATH\n");
    text.push_str("                   write an uncompiled copy of the runner binary to PATH\n");
    text.push_str("  --dash [args...] launch the installed ahk Toolbar (`tools/bar.ahk`), forwarding trailing args\n");
    text.push_str("  * / --           read script from stdin (*) or end runner flags (--)\n");
    text.push_str("  --spy            launch built-in Window Spy (`tools/spy.ahk` on Windows; GUI when available, else text; --gui / --text / --once [--json] / --theme=<name> / --events / --enable-atspi)\n");
    text.push_str("  --debug[=addr]   connect to a DBGp IDE/server on host:port (default 127.0.0.1:9000; alias /Debug[=addr])\n");
    text.push_str("  --trace[=PATH]   capture structured trace + diagnostics summary (and optionally write trace JSON to PATH)\n");
    text.push_str("  --trace-cap=N    max trace events retained (default 65536; implies --trace)\n");
    text.push_str("  --trace-head=N   startup events pinned before tail ring rotation (default cap/4; implies --trace)\n");
    text.push_str("  --trace-filter=SPEC\n");
    text.push_str("                   event mask: all, line, call, dll, timer, gui, throw, err, -line (implies --trace)\n");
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
    let asked = flags.iter().enumerate().find_map(|(idx, argument)| {
        if let Some(value) = argument.strip_prefix("--dialect=") {
            return Some(value.to_lowercase());
        }
        if argument == "--dialect" {
            return flags.get(idx + 1).map(|v| v.to_lowercase());
        }
        None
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
        Some("au3") | Some("autoit") => Some(dialect::au3()),
        Some("v2") => Some(dialect::v2()),
        // No dialect was asked for: the script itself may name one, and the
        // caller decides after reading it.
        None => None,
        Some(other) => {
            eprintln!(
                "the dialect {other} is not one this tree speaks: the tree speaks v1, v2, v2.1, ks, ks20, h1, h2 and au3."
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
    let stdout = std::io::stdout();
    let mut out = tanukijson::JsonIoWriter::new(stdout.lock());
    let _ = out.begin_object();
    let _ = out.write_step(|w| {
        w.field_str("dialect", summary.dialect)
            .field_i64("total", summary.total as i64)
            .field_i64("values", summary.values as i64)
            .field_i64("refusals", summary.refusals as i64)
            .field_i64("pending", summary.pending as i64)
            .field_i64("exported", summary.exported as i64)
            .field_i64("not_a_name", summary.not_a_name as i64);
    });
    let _ = out.key("entries");
    let _ = out.begin_array();
    for entry in &entries {
        let _ = out.write_step(|w| {
            w.object(|w| {
                w.field_str("name", entry.name)
                    .field_str("kind", entry.kind.as_str())
                    .field_str(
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
                    w.field_str("class", entry.class);
                }
                if let surface::State::Refusal(reason)
                | surface::State::Exported(reason)
                | surface::State::NotAName(reason)
                | surface::State::Pending(reason) = entry.state
                {
                    w.field_str("reason", reason);
                }
                if behaviour
                    && let Some(answer) = ahk::behavior::behaviour_of(dialect, &entry.full_name())
                {
                    w.field_str("behavior", &answer);
                }
            });
        });
    }
    let _ = out.end_array();
    let _ = out.end_object();
    let _ = out.finish_line();
    let _ = out.flush();
}

/// Removes the pid file when the run ends, however it ends.
struct PidGuard;

impl Drop for PidGuard {
    fn drop(&mut self) {
        clear_pid_file();
    }
}

fn the_flag_value<'a>(flags: &'a [String], space_flag: &str, eq_prefix: &str) -> Option<&'a str> {
    flags.iter().enumerate().find_map(|(idx, arg)| {
        arg.strip_prefix(eq_prefix).or_else(|| {
            if arg == space_flag {
                flags.get(idx + 1).map(String::as_str)
            } else {
                None
            }
        })
    })
}

fn extract_runner_target_from_env() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for (idx, arg) in args.iter().enumerate() {
        if let Some(dst) = arg.strip_prefix("--extract-runner=") {
            return (!dst.is_empty()).then(|| dst.to_string());
        }
        if arg == "--extract-runner" {
            return args.get(idx + 1).filter(|s| !s.is_empty()).cloned();
        }
    }
    None
}

fn find_ux_dash() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    for rel in ["tools/bar.ahk", "TOOLS/bar.ahk", "ux/dash.ahk", "UX/dash.ahk"] {
        let candidate = dir.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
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

    #[test]
    fn single_instance_mode_handles_comma_and_non_ascii_lines_and_ignores_comments() {
        assert_eq!(
            single_instance_mode("msg := \"ééé\"\n#SingleInstance, Force ; comment\n"),
            Some("force")
        );
        assert_eq!(single_instance_mode("áááééé\n"), None);
        assert_eq!(
            single_instance_mode("/*\n#SingleInstance Force\n*/\n; #SingleInstance Force\n"),
            None
        );
        assert_eq!(
            single_instance_mode("s := (\n#SingleInstance Force\n)\n"),
            None
        );
        assert_eq!(
            single_instance_mode("s := \"\n(\n#SingleInstance Force\n)\n\""),
            None
        );
        assert_eq!(
            single_instance_mode("; (\n#SingleInstance Force\n"),
            Some("force")
        );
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

    #[test]
    fn standard_ahk_flags_stdin_star_double_dash_and_validation() {
        let star = the_cut(&["/ErrorStdOut", "*", "arg1", "--wait"]);
        assert_eq!(star.flags, ["/ErrorStdOut"]);
        assert_eq!(star.script, None);
        assert_eq!(star.script_args, ["arg1", "--wait"]);
        assert!(validate_flags(&star.flags).is_ok());

        let dash_file = the_cut(&["--", "-weird.ahk", "x"]);
        assert!(dash_file.flags.is_empty());
        assert_eq!(dash_file.script, Some(PathBuf::from("-weird.ahk")));
        assert_eq!(dash_file.script_args, ["x"]);

        let spaced = the_cut(&["--dialect", "v1", "--timeout", "5", "--theme", "dark", "--spy"]);
        assert_eq!(
            spaced.flags,
            ["--dialect", "v1", "--timeout", "5", "--theme", "dark", "--spy"]
        );
        assert_eq!(spaced.script, None);
        assert!(validate_flags(&spaced.flags).is_ok());
        assert_eq!(the_timeout(&spaced.flags), Some(5.0));

        let slash = the_cut(&["/restart", "/force", "/Validate", "app.ahk"]);
        assert_eq!(slash.flags, ["/restart", "/force", "/Validate"]);
        assert_eq!(slash.script, Some(PathBuf::from("app.ahk")));
        assert!(validate_flags(&slash.flags).is_ok());

        assert!(validate_flags(&["--dialcet=v1".to_string()]).is_err());
        assert!(validate_flags(&["--timeout=bogus".to_string()]).is_err());

        let payload = r#"{"ok":false,"output":"\"error\":\"fake\"","error":"real error"}"#;
        assert_eq!(the_error_of_payload(payload).as_deref(), Some("real error"));
        let full_err = r#"{"extra":{"nested":[1,2]},"error":"bad \"quote\"","error_line":42,"error_stack":"at foo\nbar","tail":true}"#;
        assert_eq!(
            the_error_of_payload(full_err).as_deref(),
            Some("bad \"quote\"\nLine: 42\n\nat foo\nbar")
        );
        assert_eq!(the_error_of_payload(r#"{"error":""}"#), None);
        assert_eq!(the_error_of_payload("not json"), None);

        let dash_cut = the_cut(&["--dash", "/Status", "--silent"]);
        assert_eq!(dash_cut.flags, ["--dash"]);
        assert_eq!(dash_cut.script, None);
        assert_eq!(dash_cut.script_args, ["/Status", "--silent"]);
        assert!(validate_flags(&dash_cut.flags).is_ok());

        let extract_cut = the_cut(&["--extract-runner", "out/ahk.exe"]);
        assert_eq!(extract_cut.flags, ["--extract-runner", "out/ahk.exe"]);
        assert_eq!(extract_cut.script, None);
        assert!(validate_flags(&extract_cut.flags).is_ok());
        assert!(validate_flags(&["--extract-runner".to_string()]).is_err());

        let trace_plain = the_cut(&["--trace", "app.ahk", "--trace-cap=1"]);
        assert_eq!(trace_plain.flags, ["--trace"]);
        assert_eq!(trace_plain.script, Some(PathBuf::from("app.ahk")));
        assert_eq!(trace_plain.script_args, ["--trace-cap=1"]);
        assert!(validate_flags(&trace_plain.flags).is_ok());
        let cfg = the_trace_config(&trace_plain.flags).expect("trace enabled");
        assert_eq!(cfg.output_path, None);
        assert_eq!(cfg.cap, 65_536);
        assert_eq!(cfg.head, 16_384);

        let trace_full = the_cut(&[
            "--trace=out/trace.json",
            "--trace-cap",
            "1000",
            "--trace-head=200",
            "--trace-filter=dll,timer,gui,throw,err",
            "app.ahk",
        ]);
        assert!(validate_flags(&trace_full.flags).is_ok());
        let cfg = the_trace_config(&trace_full.flags).expect("trace enabled");
        assert_eq!(cfg.output_path, Some(the_full_path(Path::new("out/trace.json"))));
        assert_eq!(cfg.cap, 1000);
        assert_eq!(cfg.head, 200);
        assert!(!cfg.filter.contains(ahk::trace::TraceFilter::LINE));
        assert!(cfg.filter.contains(ahk::trace::TraceFilter::DLL));
        assert!(cfg.filter.contains(ahk::trace::TraceFilter::TIMER));
        assert!(cfg.filter.contains(ahk::trace::TraceFilter::GUI));
        assert!(cfg.filter.contains(ahk::trace::TraceFilter::THROW));
        assert!(cfg.filter.contains(ahk::trace::TraceFilter::ERR));
        let neg_filter = ahk::trace::TraceFilter::parse("-line").expect("negation filter");
        assert!(!neg_filter.contains(ahk::trace::TraceFilter::LINE));
        assert!(neg_filter.contains(ahk::trace::TraceFilter::DLL));
        assert!(validate_flags(&["--trace-filter=nope".to_string()]).is_err());
        assert!(validate_flags(&["--trace-cap=abc".to_string()]).is_err());

        assert!(looks_like_endpoint("9000"));
        assert!(looks_like_endpoint("127.0.0.1:9000"));
        assert!(looks_like_endpoint("[::1]:9000"));
        assert!(!looks_like_endpoint("C:\\scripts\\APP.AHK"));
        assert!(!looks_like_endpoint("C:/scripts/app.ah2"));
        assert!(!looks_like_endpoint("foo.AHK"));
    }
}
