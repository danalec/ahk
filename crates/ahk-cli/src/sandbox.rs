// SPDX-License-Identifier: AGPL-3.0-only
//! 3-Lite security primitives for `ahk`:
//! - Elastic RAM limit parsing & host headroom resolution (`GlobalMemoryStatusEx` / `/proc/meminfo`)
//! - Environment secret filtering (`is_sensitive_env_name`)
//! - Bounded JSON-RPC line reader (`read_line_bounded`)
//! - Optional isolated subprocess `run` (`AHK_MCP_ISOLATE=1`) with sanitized env,
//!   isolated Win32 desktop, and elastic Job Object containment.

use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

use tanukijson::{JsonWriter, ParserScratch, TokenOndemand};

thread_local! {
    static SANDBOX_SCRATCH: RefCell<ParserScratch> = RefCell::new(ParserScratch::new());
}

/// Default maximum JSON-RPC line length (16 MiB).
pub const DEFAULT_MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Default active process cap inside an isolated Job Object.
pub const DEFAULT_ACTIVE_PROCESS_LIMIT: u32 = 32;

/// Parsed memory limit specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryLimitSpec {
    Auto,
    Unlimited,
    Percent(u64),
    Bytes(u64),
}

pub fn parse_memory_limit_spec(spec: &str) -> Result<MemoryLimitSpec, String> {
    let low = spec.trim().to_ascii_lowercase();
    if low.is_empty() || low == "auto" {
        return Ok(MemoryLimitSpec::Auto);
    }
    if low == "unlimited" || low == "none" || low == "off" || low == "0" {
        return Ok(MemoryLimitSpec::Unlimited);
    }
    if let Some(pct_str) = low.strip_suffix('%') {
        let pct = pct_str
            .parse::<u64>()
            .map_err(|_| format!("invalid percentage memory limit '{spec}'"))?;
        if !(1..=95).contains(&pct) {
            return Err(format!(
                "invalid percentage memory limit '{spec}' (expected 1%..95%)"
            ));
        }
        return Ok(MemoryLimitSpec::Percent(pct));
    }

    let (num_str, mult): (&str, u64) = if let Some(s) = low.strip_suffix("gb") {
        (s, 1024 * 1024 * 1024)
    } else if let Some(s) = low.strip_suffix("mb") {
        (s, 1024 * 1024)
    } else if let Some(s) = low.strip_suffix("kb") {
        (s, 1024)
    } else if let Some(s) = low.strip_suffix('g') {
        (s, 1024 * 1024 * 1024)
    } else if let Some(s) = low.strip_suffix('m') {
        (s, 1024 * 1024)
    } else if let Some(s) = low.strip_suffix('k') {
        (s, 1024)
    } else if let Some(s) = low.strip_suffix('b') {
        (s, 1)
    } else {
        (low.as_str(), 1)
    };

    let val = num_str
        .parse::<u64>()
        .map_err(|_| format!("invalid memory limit '{spec}'"))?;
    if val == 0 {
        return Err(format!("invalid memory limit '{spec}'"));
    }
    let bytes = val
        .checked_mul(mult)
        .ok_or_else(|| format!("memory limit overflows u64: '{spec}'"))?;
    Ok(MemoryLimitSpec::Bytes(bytes))
}

#[cfg(windows)]
fn kernel32_proc(name: &core::ffi::CStr) -> Option<*mut std::ffi::c_void> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const u8) -> *mut std::ffi::c_void;
        fn GetProcAddress(
            module: *mut std::ffi::c_void,
            name: *const u8,
        ) -> *mut std::ffi::c_void;
    }
    let hmod = unsafe { GetModuleHandleA(c"kernel32.dll".as_ptr().cast()) };
    if hmod.is_null() {
        return None;
    }
    let proc = unsafe { GetProcAddress(hmod, name.as_ptr().cast()) };
    if proc.is_null() { None } else { Some(proc) }
}

#[cfg(windows)]
fn host_memory_bytes() -> (u64, u64) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    if let Some(proc) = kernel32_proc(c"GlobalMemoryStatusEx") {
        let global_memory_status_ex: unsafe extern "system" fn(*mut MemoryStatusEx) -> i32 =
            unsafe { std::mem::transmute(proc) };
        let mut ms = MemoryStatusEx {
            dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };
        if unsafe { global_memory_status_ex(&mut ms) } != 0 && ms.ull_total_phys > 0 {
            return (ms.ull_avail_phys, ms.ull_total_phys);
        }
    }
    (4 * 1024 * 1024 * 1024, 8 * 1024 * 1024 * 1024)
}

#[cfg(not(windows))]
fn host_memory_bytes() -> (u64, u64) {
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        let mut total_kb: u64 = 0;
        let mut avail_kb: u64 = 0;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    total_kb = tok.parse().unwrap_or(0);
                }
            } else if let Some(rest) = line.strip_prefix("MemAvailable:")
                && let Some(tok) = rest.split_whitespace().next()
            {
                avail_kb = tok.parse().unwrap_or(0);
            }
        }
        if total_kb > 0 {
            let total = total_kb * 1024;
            let avail = if avail_kb > 0 { avail_kb * 1024 } else { total / 2 };
            return (avail, total);
        }
    }
    (4 * 1024 * 1024 * 1024, 8 * 1024 * 1024 * 1024)
}

/// Resolves an elastic memory limit against current available/total physical RAM.
/// Returns `None` when unlimited.
pub fn resolve_elastic_memory_limit_bytes(spec: &str) -> Option<u64> {
    let parsed = parse_memory_limit_spec(spec).unwrap_or(MemoryLimitSpec::Auto);
    let (avail_phys, total_phys) = host_memory_bytes();
    const MIN_SAFE: u64 = 64 * 1024 * 1024;
    const FLOOR_BYTES: u64 = 2 * 1024 * 1024 * 1024;
    const HEADROOM_BYTES: u64 = 4 * 1024 * 1024 * 1024;

    match parsed {
        MemoryLimitSpec::Unlimited => None,
        MemoryLimitSpec::Percent(pct) => {
            let bytes = ((total_phys as f64) * (pct as f64 / 100.0)) as u64;
            Some(bytes.max(MIN_SAFE))
        }
        MemoryLimitSpec::Bytes(b) => Some(b.max(MIN_SAFE)),
        MemoryLimitSpec::Auto => {
            let mut avail_cap = ((avail_phys as f64) * 0.70) as u64;
            if total_phys >= 8 * 1024 * 1024 * 1024 && avail_phys > HEADROOM_BYTES {
                avail_cap = avail_cap.min(avail_phys - HEADROOM_BYTES);
            }
            let floor = FLOOR_BYTES.min(total_phys / 2).max(MIN_SAFE.min(total_phys));
            let max_cap = (((total_phys as f64) * 0.80) as u64).max(floor);
            Some(avail_cap.clamp(floor, max_cap))
        }
    }
}

/// Returns true if an environment variable name looks like a secret/token/API key.
pub fn is_sensitive_env_name(name: &str) -> bool {
    let u = name.to_ascii_uppercase();
    if u.is_empty() {
        return false;
    }
    if matches!(
        u.as_str(),
        "AHK_MCP_TOKEN"
            | "AHK_MCP_TOKEN_FILE"
            | "AHK_MCP_RUST_TOKEN"
            | "GITHUB_TOKEN"
            | "GH_TOKEN"
            | "NPM_TOKEN"
            | "CARGO_REGISTRY_TOKEN"
            | "HF_TOKEN"
            | "DATABASE_URL"
    ) {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "AWS_",
        "AZURE_",
        "GCP_",
        "GOOGLE_API",
        "OPENAI_",
        "ANTHROPIC_",
        "GEMINI_",
        "STRIPE_",
    ];
    if PREFIXES.iter().any(|p| u.starts_with(p)) {
        return true;
    }
    const SUFFIXES: &[&str] = &[
        "_TOKEN",
        "_TOKEN_FILE",
        "_SECRET",
        "_API_KEY",
        "_ACCESS_KEY",
        "_PRIVATE_KEY",
        "_PASSWORD",
        "_PASSWD",
    ];
    SUFFIXES.iter().any(|s| u.ends_with(s))
}

pub fn max_line_bytes_of_env() -> usize {
    std::env::var("AHK_MCP_MAX_LINE_BYTES")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n >= 4096)
        .unwrap_or(DEFAULT_MAX_LINE_BYTES)
}

/// Reads one newline-terminated frame of raw bytes (excluding trailing `\r\n` / `\n`)
/// into reusable `out`, bounded by `max_bytes`.
/// Returns `Ok(false)` at clean EOF, `Ok(true)` on success, or `Err` on size/IO error.
pub fn read_line_bytes_bounded<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
    out: &mut Vec<u8>,
) -> Result<bool, String> {
    out.clear();
    loop {
        let avail = match reader.fill_buf() {
            Ok(slice) => slice,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        if avail.is_empty() {
            if out.is_empty() {
                return Ok(false);
            }
            break;
        }
        if let Some(pos) = avail.iter().position(|&b| b == b'\n') {
            if out.len() + pos + 1 > max_bytes {
                reader.consume(pos + 1);
                return Err(format!("line exceeds maximum frame size ({max_bytes} bytes)"));
            }
            out.extend_from_slice(&avail[..pos]);
            reader.consume(pos + 1);
            break;
        }
        if out.len() + avail.len() > max_bytes {
            let take = avail.len();
            reader.consume(take);
            // Drain the remainder of the oversized line so subsequent reads stay aligned.
            while let Ok(chunk) = reader.fill_buf() {
                if chunk.is_empty() {
                    break;
                }
                if let Some(nl) = chunk.iter().position(|&b| b == b'\n') {
                    reader.consume(nl + 1);
                    break;
                }
                let n = chunk.len();
                reader.consume(n);
            }
            return Err(format!("line exceeds maximum frame size ({max_bytes} bytes)"));
        }
        out.extend_from_slice(avail);
        let len = avail.len();
        reader.consume(len);
    }
    if out.last() == Some(&b'\r') {
        out.pop();
    }
    Ok(true)
}

/// Reads one newline-terminated UTF-8 line from `reader`, bounded by `max_bytes`.
/// Returns `Ok(false)` at clean EOF, `Ok(true)` on success, or `Err` on size/UTF-8/IO error.
pub fn read_line_bounded<R: BufRead>(
    reader: &mut R,
    max_bytes: usize,
    out: &mut String,
) -> Result<bool, String> {
    out.clear();
    let mut buf: Vec<u8> = Vec::new();
    if !read_line_bytes_bounded(reader, max_bytes, &mut buf)? {
        return Ok(false);
    }
    let validated = tanukijson::validate_utf8_str(&buf).map_err(|e| format!("invalid UTF-8 line: {e}"))?;
    out.push_str(validated);
    Ok(true)
}

#[cfg(windows)]
mod win_iso {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: i32 = 9;
    const JOB_OBJECT_BASIC_UI_RESTRICTIONS_CLASS: i32 = 4;
    const JOB_OBJECT_LIMIT_ACTIVE_PROCESS: u32 = 0x0000_0008;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    const JOB_OBJECT_LIMIT_JOB_MEMORY: u32 = 0x0000_0200;

    const JOB_OBJECT_UILIMIT_DESKTOP: u32 = 0x0000_0040;
    const JOB_OBJECT_UILIMIT_DISPLAYSETTINGS: u32 = 0x0000_0010;
    const JOB_OBJECT_UILIMIT_EXITWINDOWS: u32 = 0x0000_0080;
    const JOB_OBJECT_UILIMIT_GLOBALATOMS: u32 = 0x0000_0020;
    const JOB_OBJECT_UILIMIT_READCLIPBOARD: u32 = 0x0000_0002;
    const JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS: u32 = 0x0000_0008;
    const JOB_OBJECT_UILIMIT_WRITECLIPBOARD: u32 = 0x0000_0004;

    #[repr(C)]
    #[derive(Default)]
    struct JobBasicLimitInfo {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_op_count: u64,
        write_op_count: u64,
        other_op_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobExtendedLimitInfo {
        basic_limit_information: JobBasicLimitInfo,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[repr(C)]
    struct JobBasicUiRestrictions {
        ui_restrictions_class: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CloseHandle(h: *mut c_void) -> i32;
    }

    pub struct ScopedJob(*mut c_void);
    impl ScopedJob {
        pub fn create(mem_bytes: Option<u64>, max_procs: u32) -> Option<Self> {
            let create_proc = super::kernel32_proc(c"CreateJobObjectW")?;
            let set_info_proc = super::kernel32_proc(c"SetInformationJobObject")?;
            let create_job_object_w: unsafe extern "system" fn(*const c_void, *const u16) -> *mut c_void =
                unsafe { std::mem::transmute(create_proc) };
            let set_information_job_object: unsafe extern "system" fn(
                *mut c_void,
                i32,
                *const c_void,
                u32,
            ) -> i32 = unsafe { std::mem::transmute(set_info_proc) };

            let h = unsafe { create_job_object_w(std::ptr::null(), std::ptr::null()) };
            if h.is_null() {
                return None;
            }
            let mut info = JobExtendedLimitInfo::default();
            info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if max_procs > 0 {
                info.basic_limit_information.limit_flags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
                info.basic_limit_information.active_process_limit = max_procs;
            }
            if let Some(bytes) = mem_bytes {
                let clamped = bytes.min(usize::MAX as u64) as usize;
                info.basic_limit_information.limit_flags |= JOB_OBJECT_LIMIT_JOB_MEMORY;
                info.job_memory_limit = clamped;
            }
            let ok = unsafe {
                set_information_job_object(
                    h,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    (&raw const info).cast(),
                    std::mem::size_of::<JobExtendedLimitInfo>() as u32,
                )
            };
            if ok == 0 {
                unsafe { CloseHandle(h) };
                return None;
            }
            let ui = JobBasicUiRestrictions {
                ui_restrictions_class: JOB_OBJECT_UILIMIT_DESKTOP
                    | JOB_OBJECT_UILIMIT_READCLIPBOARD
                    | JOB_OBJECT_UILIMIT_WRITECLIPBOARD
                    | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                    | JOB_OBJECT_UILIMIT_EXITWINDOWS
                    | JOB_OBJECT_UILIMIT_GLOBALATOMS
                    | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS,
            };
            let _ = unsafe {
                set_information_job_object(
                    h,
                    JOB_OBJECT_BASIC_UI_RESTRICTIONS_CLASS,
                    (&raw const ui).cast(),
                    std::mem::size_of::<JobBasicUiRestrictions>() as u32,
                )
            };
            Some(Self(h))
        }

        pub fn assign(&self, child: &std::process::Child) -> bool {
            let Some(assign_proc) = super::kernel32_proc(c"AssignProcessToJobObject") else {
                return false;
            };
            let assign_process_to_job_object: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 =
                unsafe { std::mem::transmute(assign_proc) };
            unsafe { assign_process_to_job_object(self.0, child.as_raw_handle()) != 0 }
        }
    }
    impl Drop for ScopedJob {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CloseHandle(self.0) };
            }
        }
    }
}

/// Runs `run` inside a fresh isolated subprocess (`current_exe() --mcp`) with:
/// - sanitized environment (`is_sensitive_env_name` stripped, `AHK_MCP_ISOLATE=0`)
/// - on Windows: isolated Win32 desktop + Job Object with elastic RAM & UI restrictions.
///
/// Returns the JSON string payload of the inner `run` tool response.
fn isolated_timeout_secs() -> u64 {
    std::env::var("AHK_MCP_ISOLATE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|n| n.clamp(1, 3600))
        .unwrap_or(30)
}

pub fn run_isolated_subprocess(
    source: &str,
    path: Option<&str>,
    dialect: Option<&str>,
    args: &[String],
    trace: bool,
    trace_capacity: Option<usize>,
    mem_spec: &str,
) -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("cannot locate current ahk executable: {e}"))?;

    let mut cmd = Command::new(exe);
    cmd.arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    // Sanitized env block
    cmd.env_clear();
    for (k, v) in std::env::vars_os() {
        let ks = k.to_string_lossy();
        if !is_sensitive_env_name(&ks) {
            cmd.env(k, v);
        }
    }
    cmd.env("AHK_MCP_ISOLATE", "0");
    cmd.env("AHK_MCP_NO_SPILL", "1");

    #[cfg(windows)]
    let _job_guard = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
        win_iso::ScopedJob::create(
            resolve_elastic_memory_limit_bytes(mem_spec),
            DEFAULT_ACTIVE_PROCESS_LIMIT,
        )
    };
    #[cfg(target_os = "linux")]
    if let Some(mem_bytes) = resolve_elastic_memory_limit_bytes(mem_spec) {
        use std::os::unix::process::CommandExt;
        #[repr(C)]
        struct RLimit {
            rlim_cur: u64,
            rlim_max: u64,
        }
        const RLIMIT_AS: i32 = 9;
        unsafe extern "C" {
            fn getrlimit(resource: i32, rlim: *mut RLimit) -> i32;
            fn setrlimit(resource: i32, rlim: *const RLimit) -> i32;
        }
        // SAFETY: `pre_exec` calls async-signal-safe `getrlimit`/`setrlimit` only.
        unsafe {
            cmd.pre_exec(move || {
                let mut cur = RLimit {
                    rlim_cur: 0,
                    rlim_max: 0,
                };
                if getrlimit(RLIMIT_AS, &mut cur) == 0 {
                    let target = mem_bytes.max(512 * 1024 * 1024).min(cur.rlim_max);
                    let next = RLimit {
                        rlim_cur: target,
                        rlim_max: target.max(cur.rlim_max),
                    };
                    let _ = setrlimit(RLIMIT_AS, &next);
                }
                Ok(())
            });
        }
    }
    #[cfg(all(not(windows), not(target_os = "linux")))]
    let _ = mem_spec;

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed spawning isolated ahk subprocess: {e}"))?;

    #[cfg(windows)]
    if let Some(ref job) = _job_guard {
        let _ = job.assign(&child);
    }

    let call_req =
        build_isolated_call_request(source, path, dialect, args, trace, trace_capacity);

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&call_req);
        let _ = stdin.flush();
    }

    let max_bytes = max_line_bytes_of_env();
    let timeout = std::time::Duration::from_secs(isolated_timeout_secs());
    let read_res = if let Some(stdout) = child.stdout.take() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = std::io::BufReader::new(stdout);
            let mut line = Vec::new();
            let res = read_line_bytes_bounded(&mut reader, max_bytes, &mut line).map(|_| line);
            let _ = tx.send(res);
        });
        match rx.recv_timeout(timeout) {
            Ok(res) => res,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "isolated subprocess timed out after {}s",
                    timeout.as_secs()
                ));
            }
        }
    } else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("isolated subprocess closed stdout".to_string());
    };
    if read_res.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();

    let line = read_res?;
    if line.is_empty() {
        return Err("isolated subprocess produced empty response".to_string());
    }

    parse_isolated_rpc_reply_bytes(&line)
}

fn build_isolated_call_request(
    source: &str,
    path: Option<&str>,
    dialect: Option<&str>,
    args: &[String],
    trace: bool,
    trace_capacity: Option<usize>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + source.len());
    JsonWriter::new(&mut out)
        .object(|w| {
            w.field_str("jsonrpc", "2.0")
                .field_i64("id", 1)
                .field_str("method", "tools/call")
                .field_object("params", |w| {
                    w.field_str("name", "run").field_object("arguments", |w| {
                        w.field_str("source", source);
                        if let Some(p) = path
                            && !p.is_empty()
                        {
                            w.field_str("path", p);
                        }
                        if let Some(d) = dialect
                            && !d.is_empty()
                        {
                            w.field_str("dialect", d);
                        }
                        if !args.is_empty() {
                            w.field_array("args", |w| {
                                for a in args {
                                    w.value_str(a);
                                }
                            });
                        }
                        if trace {
                            w.field_bool("trace", true);
                            if let Some(cap) = trace_capacity {
                                w.field_i64("trace_capacity", cap as i64);
                            }
                        }
                    });
                });
        })
        .finish_line();
    out
}

#[cfg(test)]
fn parse_isolated_rpc_reply(line: &str) -> Result<String, String> {
    parse_isolated_rpc_reply_bytes(line.as_bytes())
}

fn parse_isolated_rpc_reply_bytes(line: &[u8]) -> Result<String, String> {
    SANDBOX_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let mut kbuf = Vec::with_capacity(32);
        let mut vbuf = Vec::with_capacity(512);
        let mut rpc_err: Option<String> = None;
        let mut text_payload: Option<String> = None;
        let mut bad_root = false;

        TokenOndemand::with_bytes_scratch(line, &mut scratch, |od| {
            let root = od.root()?;
            if root.peek_byte()? != b'{' {
                bad_root = true;
                return Ok(());
            }
            let mut obj = root.object()?;
            while let Some((key, value)) = obj.next_field_in(&mut kbuf)? {
                match key {
                    "error" if rpc_err.is_none() && value.peek_byte()? == b'{' => {
                        let mut err_obj = value.object()?;
                        if let Some(mv) = err_obj.try_find_field("message")?
                            && let Some(msg) = mv.as_str_in(&mut vbuf)?
                        {
                            rpc_err = Some(msg.to_owned());
                        }
                    }
                    "result" if text_payload.is_none() && value.peek_byte()? == b'{' => {
                        let mut res_obj = value.object()?;
                        if let Some(cv) = res_obj.try_find_field("content")? {
                            if cv.peek_byte()? == b'[' {
                                let mut arr = cv.array()?;
                                while let Some(item) = arr.next_value()? {
                                    if item.peek_byte()? == b'{' {
                                        let mut item_obj = item.object()?;
                                        if let Some(tv) = item_obj.try_find_field("text")?
                                            && let Some(t) = tv.as_str_in(&mut vbuf)?
                                        {
                                            text_payload = Some(t.to_owned());
                                            break;
                                        }
                                    } else {
                                        item.skip();
                                    }
                                }
                            } else {
                                cv.skip();
                            }
                        }
                    }
                    _ => value.skip(),
                }
                if rpc_err.is_some() && text_payload.is_some() {
                    break;
                }
            }
            obj.abandon();
            Ok(())
        })
        .map_err(|_| "invalid JSON from isolated subprocess".to_string())?;

        if bad_root {
            return Err("invalid JSON root from isolated subprocess".to_string());
        }
        if let Some(err) = rpc_err {
            return Err(err);
        }
        text_payload.ok_or_else(|| "missing tool text payload from isolated subprocess".to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_env_names_include_token_file() {
        assert!(is_sensitive_env_name("AHK_MCP_TOKEN_FILE"));
        assert!(is_sensitive_env_name("CUSTOM_TOKEN_FILE"));
        assert!(!is_sensitive_env_name("PATH"));
    }

    #[test]
    fn read_line_bounded_drains_oversized_frame_before_next_line() {
        let mut cursor = std::io::BufReader::with_capacity(8, b"0123456789ABCDEF\nok\n".as_slice());
        let mut out = String::new();
        assert!(read_line_bounded(&mut cursor, 10, &mut out).is_err());
        out.clear();
        assert!(read_line_bounded(&mut cursor, 10, &mut out).expect("next line"));
        assert_eq!(out, "ok");
    }

    #[test]
    fn parse_isolated_rpc_reply_handles_content_errors_and_invalid_json() {
        let ok_line = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[null,42,{"type":"image"},{"type":"text","text":"line1\n\"ok\""}]}}"#;
        assert_eq!(
            parse_isolated_rpc_reply(ok_line).as_deref(),
            Ok("line1\n\"ok\"")
        );

        let err_line = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"boom\nfail"}}"#;
        assert_eq!(parse_isolated_rpc_reply(err_line), Err("boom\nfail".to_string()));

        assert_eq!(
            parse_isolated_rpc_reply(r#"{"jsonrpc":"2.0","result":{"content":[]}}"#),
            Err("missing tool text payload from isolated subprocess".to_string())
        );
        assert_eq!(
            parse_isolated_rpc_reply("[1,2,3]"),
            Err("invalid JSON root from isolated subprocess".to_string())
        );
        assert_eq!(
            parse_isolated_rpc_reply("{broken"),
            Err("invalid JSON from isolated subprocess".to_string())
        );
        assert!(parse_isolated_rpc_reply_bytes(b"{\"result\":\xff}").is_err());

        let req_bytes = build_isolated_call_request(
            "MsgBox \"hi\"",
            None,
            Some("v2"),
            &["arg1".to_string(), "arg\"2".to_string()],
            true,
            Some(64),
        );
        assert!(req_bytes.ends_with(b"\n"));
        let req_str = std::str::from_utf8(&req_bytes).expect("valid utf8");
        assert!(req_str.contains("\"method\":\"tools/call\""));
        assert!(req_str.contains("\"trace\":true"));
        assert!(req_str.contains("\"trace_capacity\":64"));

        let mut byte_reader = std::io::BufReader::new(b"{\"a\":1}\r\n{\"b\":2}\n".as_slice());
        let mut byte_buf = Vec::new();
        assert!(read_line_bytes_bounded(&mut byte_reader, 128, &mut byte_buf).unwrap());
        assert_eq!(byte_buf, b"{\"a\":1}");
        assert!(read_line_bytes_bounded(&mut byte_reader, 128, &mut byte_buf).unwrap());
        assert_eq!(byte_buf, b"{\"b\":2}");
        assert!(!read_line_bytes_bounded(&mut byte_reader, 128, &mut byte_buf).unwrap());
    }
}
