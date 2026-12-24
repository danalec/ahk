//! `Processes` implementation, Unix `RunAs`, shutdown planning, and exit codes.

use super::*;

impl ahk::desktop::Processes for LabDesktop {
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        Ok(crate::script_endpoint::the_current_pid())
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        crate::script_endpoint::the_start_ticks(pid)
    }

    fn start_script_endpoint(&mut self, script_full_path: &str) -> Result<(), String> {
        crate::script_endpoint::start(&mut self.script_endpoint, script_full_path)
    }

    fn stop_script_endpoint(&mut self) {
        crate::script_endpoint::stop(&mut self.script_endpoint);
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ahk::desktop::ScriptPeer>, String> {
        crate::script_endpoint::running_scripts()
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ahk::desktop::ScriptPeer>, String> {
        Ok(crate::script_endpoint::query_peer(pid))
    }

    fn begin_script_request(
        &mut self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        crate::script_endpoint::begin(&self.script_endpoint, pid, expected_ticks, frame, timeout_ms)
    }

    fn poll_script_request(&mut self, handle: u64) -> ahk::desktop::ScriptRequestState {
        crate::script_endpoint::poll(&self.script_endpoint, handle)
    }

    fn cancel_script_request(&mut self, handle: u64) {
        crate::script_endpoint::cancel(&self.script_endpoint, handle);
    }

    fn take_script_messages(&mut self) -> Vec<ahk::desktop::ScriptMessage> {
        crate::script_endpoint::messages(&self.script_endpoint)
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        crate::script_endpoint::reply(&self.script_endpoint, id, frame);
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        crate::script_endpoint::exits(&self.script_endpoint)
    }

    fn set_run_as(&mut self, user: &str, password: &str, _domain: &str) -> Result<(), String> {
        let trimmed = user.trim();
        if trimmed.is_empty() {
            self.run_as_creds = None;
        } else {
            self.run_as_creds = Some((trimmed.to_string(), password.to_string()));
        }
        Ok(())
    }

    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // warning of the environment is given when the variable is there, and
        // the name that the environment does not have is a name that has no
        // value.
        Ok(std::env::var(name).ok())
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        // The name of a variable of the environment may not be empty, and it
        // may not carry the equal sign: the machine refuses both of them,
        // and it refuses them with a panic when the name is given to it as
        // it is.
        if name.is_empty() {
            return Err("the name of a variable of the environment may not be empty".to_string());
        }
        if name.contains('=') {
            return Err(
                "the name of a variable of the environment may not carry the equal sign"
                    .to_string(),
            );
        }
        // The environment of the runner is its own: the box has one
        // session and one user, and a script that sets a variable of it
        // changes it for the rest of the run. The script runs on one
        // thread, so nothing else is reading the environment while it
        // happens. The name may not carry an '=' nor a null: the set_var
        // of the std panics on them.
        if name.is_empty() || name.contains('=') || name.contains('\0') || value.contains('\0') {
            return Err("Failed".to_string());
        }
        unsafe { std::env::set_var(name, value) };
        Ok(value.to_string())
    }

    /// Every variable of the environment: the `GetEnv` of the AHK_H.
    ///
    /// The value that is not a text of the Unicode is read with the loss:
    /// the reading of the environment may not stop a run.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Ok(std::env::vars_os()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
            .collect())
    }

    /// The text of a message of the system, by the number of it.
    ///
    /// The box has no table of messages of the Windows: the number is the
    /// one of the kernel, and `strerror` of the std reads the table of the
    /// machine, which is the one the C library carries.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        let text = std::io::Error::from_raw_os_error(code as i32).to_string();
        Ok(text)
    }

    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let (_pid, code, stdout, stderr) =
                run_unix_as_user(&user, &password, command, None, true)?;
            return Ok((code, stdout, stderr));
        }
        let output = Command::new("sh")
            .arg("-c")
            .arg(command)
            .output()
            .map_err(|error| error.to_string())?;
        Ok((
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }

    fn launch(&mut self, command: &str, working_dir: &str) -> Result<u32, String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let dir = (!working_dir.is_empty()).then_some(working_dir);
            let (pid, _, _, _) = run_unix_as_user(&user, &password, command, dir, false)?;
            return Ok(pid);
        }
        // The `Run` of the v1 does not wait for the program: it starts it and
        // goes on. The child is left to the machine: dropping the handle does
        // not kill it, and the script may end before the program does.
        let child = the_program(command, working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        Ok(child.id())
    }

    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<u32, String> {
        self.launch(command, working_dir)
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        _options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.run_and_wait(command, working_dir)
    }

    fn run_and_wait(
        &mut self,
        command: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        if let Some((user, password)) = self.run_as_creds.clone() {
            let dir = (!working_dir.is_empty()).then_some(working_dir);
            return run_unix_as_user(&user, &password, command, dir, true);
        }
        let child = the_program(command, working_dir)
            .spawn()
            .map_err(|error| error.to_string())?;
        let pid = child.id();
        let output = child
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        Ok((
            pid,
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }

    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        let (pid, code, stdout, stderr) = self.run_and_wait(command, window)?;
        Ok((code, stdout, stderr, pid))
    }

    fn kill_a_process(&mut self, pid: u32) -> Result<(), String> {
        // The signal of the machine: SIGTERM to the pid, the way `close` does.
        match crate::process::close(&pid.to_string())? {
            0 => Err(format!("the process {pid} is not there")),
            _ => Ok(()),
        }
    }

    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        // `/proc/<pid>/stat`: no directory is a process that has exited; a
        // zombie ('Z') or dead ('X') state is exited too, and a zombie
        // carries the code of its exit in the field 52 while its parent
        // has not reaped it. A process that is not our child and that is
        // not a zombie has no code that `/proc` can answer.
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return Ok(Some(ahk::desktop::ProcessState {
                has_exited: true,
                exit_code: None,
                exit_time: None,
            }));
        };
        let state = stat
            .rfind(')')
            .and_then(|close| stat[close + 1..].split_whitespace().next())
            .unwrap_or("");
        let has_exited = matches!(state, "Z" | "X" | "x");
        Ok(Some(ahk::desktop::ProcessState {
            has_exited,
            exit_code: if has_exited {
                the_exit_code_of_the_stat(&stat)
            } else {
                None
            },
            // The kernel keeps no moment of the exit that the tree could
            // read back; the object of the script writes the moment it
            // saw the exit, which is the moment of the wait of KeySharp.
            exit_time: None,
        }))
    }

    fn open_process(&mut self, pid: u32) -> Result<Option<i64>, String> {
        // The kernel of a Unix has no handle of a process: the pid is the
        // handle, and the state of the process is read from `/proc` each
        // time. A pid that is not there is not a process to keep.
        if std::path::Path::new(&format!("/proc/{pid}")).exists() {
            return Ok(Some(pid as i64));
        }
        Ok(None)
    }

    fn the_state_of_a_process_handle(
        &mut self,
        handle: i64,
    ) -> Result<ahk::desktop::ProcessState, String> {
        match self.the_state_of_a_process(handle as u32)? {
            Some(state) => Ok(state),
            None => Err("the machine does not know that process.".to_string()),
        }
    }

    fn close_process(&mut self, _handle: i64) -> Result<(), String> {
        // There is no handle to release: the pid is the handle.
        Ok(())
    }

    /// The command line of a process: the arguments of `/proc/<pid>/cmdline`,    /// which the kernel separates with a zero byte.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        let Ok(bytes) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            return Ok(None);
        };
        let text: Vec<String> = bytes
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).to_string())
            .collect();
        Ok(Some(text.join(" ")))
    }

    /// The working directory of a process: the link `/proc/<pid>/cwd`.
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        match std::fs::read_link(format!("/proc/{pid}/cwd")) {
            Ok(path) => Ok(Some(path.to_string_lossy().to_string())),
            Err(_) => Ok(None),
        }
    }

    fn run_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        let mut child = the_program_with_stdin(program, arguments, working_dir)?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            let _ = sin.write_all(standard_input.as_bytes());
        }
        let pid = child.id();
        let out = child.wait_with_output().map_err(|error| error.to_string())?;
        Ok((
            pid,
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        ))
    }

    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        let mut child = the_program_with_stdin(program, arguments, working_dir)?;
        if let Some(mut sin) = child.stdin.take() {
            use std::io::Write;
            let _ = sin.write_all(standard_input.as_bytes());
        }
        Ok(child.id())
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        _hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        if image.is_empty() {
            return Err("BinRun: the binary image is empty.".to_string());
        }
        if image.starts_with(b"MZ") {
            return Err("this desktop cannot run a Windows PE image directly.".to_string());
        }
        let is_native_exec = image.starts_with(b"\x7fELF")
            || image.starts_with(b"#!")
            || image.starts_with(&[0xCF, 0xFA, 0xED, 0xFE])
            || image.starts_with(&[0xFE, 0xED, 0xFA, 0xCF]);
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ext = if is_native_exec { "bin" } else { "ahk" };
        let path = std::env::temp_dir().join(format!(
            "ahk-binrun-{}-{id}.{ext}",
            std::process::id()
        ));
        // Write and close before exec so Linux does not fail with ETXTBSY.
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&path)
                .map_err(|error| format!("BinRun: cannot stage image: {error}"))?;
            file.write_all(image)
                .map_err(|error| format!("BinRun: cannot write image: {error}"))?;
            file.sync_all()
                .map_err(|error| format!("BinRun: cannot flush image: {error}"))?;
        }
        #[cfg(unix)]
        if is_native_exec {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(&path, perms)
                .map_err(|error| format!("BinRun: cannot make image executable: {error}"))?;
        }
        let mut cmd = if !is_native_exec && let Some(program) = host_exe {
            let mut c = Command::new(program);
            c.arg(&path).args(arguments);
            c
        } else {
            let mut c = Command::new(&path);
            c.args(arguments);
            c
        };
        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                let _ = std::fs::remove_file(&path);
                format!("BinRun: failed to launch binary image: {error}")
            })?;
        Ok(child.id())
    }

    // -- the processes -----------------------------------------------------------
    //
    // The shape of each answer is the one of the binary of v2.0.19, measured
    //; the reading of `/proc` behind it is in `crate::process`.

    fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::exist(which)
    }

    fn process_name(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::name(which)
    }

    fn process_path(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::path(which)
    }

    fn process_parent(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::parent(which)
    }

    fn process_close(&mut self, which: &str) -> Result<u32, String> {
        crate::process::close(which)
    }

    fn process_wait(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait(which, timeout)
    }

    fn process_wait_close(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait_close(which, timeout)
    }

    fn process_set_priority(
        &mut self,
        priority: &str,
        which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        crate::process::set_priority(priority, which)
    }
}

/// The program that the `Run` of the v1 starts.
///
/// The command goes through the shell of the machine, the way the `Run` of
/// the tree does: the target of the v1 is a program and its arguments, and
/// the shell is what separates them. The working directory is the one of the
/// second parameter of the command, and it is the working directory of the
/// script when the parameter is empty.
pub(super) fn the_program(command: &str, working_dir: &str) -> Command {
    let mut program = Command::new("sh");
    program.arg("-c").arg(command);
    if !working_dir.is_empty() {
        program.current_dir(working_dir);
    }
    program
}

/// A program with its arguments and a piped standard input, for the `Run`
/// that feeds a text to the child.
pub(super) fn the_program_with_stdin(
    program: &str,
    arguments: &[String],
    working_dir: &str,
) -> Result<std::process::Child, String> {
    let mut cmd = Command::new(program);
    cmd.args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !working_dir.is_empty() {
        cmd.current_dir(working_dir);
    }
    cmd.spawn().map_err(|error| error.to_string())
}

/// The filesystem of the longest mount point that a path is under.
///
/// The table of the mounts of the machine is the one of the platform: the
/// `/proc/self/mounts` of a Linux, the call of the kernel of a Mac and the
/// `mount` of a FreeBSD.
pub(super) fn the_filesystem_of(path: &str) -> Option<String> {
    crate::drives::the_filesystem_of(path)
}

/// The device node that a path is on, from the first column of `df`.
///
/// A filesystem without a device behind it -- `overlay`, a `tmpfs` -- is not
/// a drive a script can hold, and the answer is none.
pub(super) fn the_device_of(path: &str) -> Option<String> {
    let output = Command::new("df").arg("-P").arg(path).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let source = text.lines().nth(1)?.split_whitespace().next()?.to_string();
    if source == "overlay" || source.starts_with("tmpfs") {
        return None;
    }
    Some(source)
}

/// The kind of a drive, in the word of v2, from the filesystem of it.
///
/// The words are the ones of v2. The mapping is the honest one for a Linux
/// box: a network filesystem is a `Network` drive, an image of a disc is a
/// `CDROM`, a memory filesystem is a `RAMDisk`, and everything else on the
/// machine is `Fixed`.
pub(super) fn the_kind_of(filesystem: &str) -> String {
    match filesystem {
        "nfs" | "nfs4" | "cifs" | "smb3" | "sshfs" | "9p" | "afs" => "Network",
        "iso9660" | "udf" => "CDROM",
        "tmpfs" | "ramfs" | "devtmpfs" => "RAMDisk",
        _ => "Fixed",
    }
    .to_string()
}

/// The factory of the desktop of a worker on the lab: a desktop of its
/// own, enough for a function that is a pure computation.
pub(super) fn a_lab_desktop() -> Box<dyn ahk::desktop::Desktop> {
    Box::new(LabDesktop::default())
}

/// The icon of the box of a message of a Mac.
///
/// WHY a function of its own: the icon that the script gives to the tray
/// is the icon of the box of a message, and the session of a Mac has no
/// tray -- the tray of the box is a thing of the session of the box. The
/// rule is read by the suite on every host, and not only on the one CI
/// job that is a Mac.
///
/// WHY the empty name is no icon: the `Menu, Tray, NoIcon` of the v1 takes
/// the icon away, and a box with no icon is the box of the system.
#[cfg(any(target_os = "macos", test))]
pub(super) fn the_icon_of_the_message_box(name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    Some(name.to_string())
}

/// The number of the thread that started the process.
///
/// The kernel's thread id is `gettid` of the C library on Linux, and the
/// number is read once -- on the thread that made the desktop -- and kept:
/// a worker that asks later reads the number of the thread the process
/// started on, which is the `A_MainThreadID` of the fork.
#[cfg(target_os = "linux")]
static THE_MAIN_THREAD: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

/// The number of the thread that started the process.
#[cfg(target_os = "linux")]
pub(crate) fn the_main_thread_id() -> Result<i64, String> {
    Ok(*THE_MAIN_THREAD.get_or_init(|| {
        unsafe extern "C" {
            fn gettid() -> i32;
        }
        unsafe { gettid() as i64 }
    }))
}


/// Build `sudo` arguments for Unix `RunAs(User, Password, Domain)` execution.
pub(super) fn build_unix_run_as_args(user: &str, has_password: bool, command: &str) -> Vec<String> {
    let mut args = Vec::new();
    if has_password {
        args.push("-S".to_string());
    } else {
        args.push("-n".to_string());
    }
    args.push("-u".to_string());
    args.push(user.to_string());
    args.push("--".to_string());
    args.push("sh".to_string());
    args.push("-c".to_string());
    args.push(command.to_string());
    args
}

/// Execute `command` under another Unix user account (`sudo -S`/`-n -u <user>`).
pub(super) fn run_unix_as_user(
    user: &str,
    password: &str,
    command: &str,
    working_dir: Option<&str>,
    wait: bool,
) -> Result<(u32, i32, String, String), String> {
    use std::io::Write;
    let has_password = !password.is_empty();
    let args = build_unix_run_as_args(user, has_password, command);
    let mut cmd = Command::new("sudo");
    cmd.args(&args);
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }
    if has_password {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    if wait {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }
    let mut child = cmd
        .spawn()
        .map_err(|error| format!("RunAs via sudo failed to start: {error}"))?;
    if has_password
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = writeln!(stdin, "{password}");
    }
    let pid = child.id();
    if !wait {
        return Ok((pid, 0, String::new(), String::new()));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok((
        pid,
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// Map official AHK `Shutdown(Flags)` bitmask to native Unix shutdown/reboot/logoff
/// command candidates for Linux, macOS, and FreeBSD.
pub(super) fn unix_shutdown_plan(flags: i64, os: &str, user: &str) -> Vec<(&'static str, Vec<String>)> {
    let reboot = (flags & 2) != 0;
    let power_or_shut = (flags & (1 | 8)) != 0;
    let force = (flags & (4 | 16)) != 0;
    match os {
        "macos" => {
            if reboot {
                if force {
                    vec![("shutdown", vec!["-r".into(), "now".into()])]
                } else {
                    vec![
                        (
                            "osascript",
                            vec!["-e".into(), "tell application \"System Events\" to restart".into()],
                        ),
                        ("shutdown", vec!["-r".into(), "now".into()]),
                    ]
                }
            } else if power_or_shut {
                if force {
                    vec![("shutdown", vec!["-h".into(), "now".into()])]
                } else {
                    vec![
                        (
                            "osascript",
                            vec![
                                "-e".into(),
                                "tell application \"System Events\" to shut down".into(),
                            ],
                        ),
                        ("shutdown", vec!["-h".into(), "now".into()]),
                    ]
                }
            } else {
                vec![(
                    "osascript",
                    vec!["-e".into(), "tell application \"System Events\" to log out".into()],
                )]
            }
        }
        "freebsd" => {
            if reboot {
                vec![("shutdown", vec!["-r".into(), "now".into()])]
            } else if power_or_shut {
                vec![("shutdown", vec!["-p".into(), "now".into()])]
            } else if !user.is_empty() {
                vec![("pkill", vec!["-TERM".into(), "-u".into(), user.into()])]
            } else {
                vec![("kill", vec!["-TERM".into(), "-1".into()])]
            }
        }
        _ => {
            // Linux (systemd + non-systemd fallback)
            if reboot {
                let mut sc = vec!["reboot".to_string()];
                if force {
                    sc.push("-i".to_string());
                }
                vec![("systemctl", sc), ("shutdown", vec!["-r".into(), "now".into()])]
            } else if power_or_shut {
                let mut sc = vec!["poweroff".to_string()];
                if force {
                    sc.push("-i".to_string());
                }
                vec![("systemctl", sc), ("shutdown", vec!["-h".into(), "now".into()])]
            } else if !user.is_empty() {
                vec![
                    ("loginctl", vec!["terminate-user".into(), user.into()]),
                    ("pkill", vec!["-TERM".into(), "-u".into(), user.into()]),
                ]
            } else {
                vec![("kill", vec!["-TERM".into(), "-1".into()])]
            }
        }
    }
}

/// The code of the exit that the field 52 of `/proc/<pid>/stat` carries.
///
/// The fields of the file are counted from the first, and the name of the
/// program is the second and it may hold spaces and parentheses: the
/// counting starts after the last parenthesis of it, where the state of
/// the process is the third field. A process that has not left answers
/// the code of the last child that the kernel reaped for it, which is not
/// the code of its own exit, and the caller decides by the state.
pub(super) fn the_exit_code_of_the_stat(stat: &str) -> Option<i32> {
    let after = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = after.split_whitespace().collect();
    let status: i32 = fields.get(52 - 3)?.parse().ok()?;
    Some(the_exit_code_of(status))
}

/// The code a process left with, out of the wait status of the kernel.
///
/// Measured on the CachyOS box, on the tree of this round: the `exit 7` of
/// a process answers **1792** in the field 52 of `/proc/<pid>/stat`, which
/// is `7 << 8` -- the field is the wait status and not the code. A normal
/// exit is the code in the high byte; a process that a signal killed has
/// the signal in the low bits, and its code is `128 + the signal`, which
/// is what the shell of the box reports.
pub(super) fn the_exit_code_of(status: i32) -> i32 {
    let signal = status & 0x7F;
    if signal != 0 {
        128 + signal
    } else {
        (status >> 8) & 0xFF
    }
}


