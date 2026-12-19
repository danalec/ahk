//! The processes of the machine.
//!
//! A process of Windows is a program that the machine runs: the runner
//! of the tree starts it and waits for it, and the answer is its number
//! of exit, with what it wrote in the two outputs.
//!
//! The family of the processes is read with the snapshot of the
//! toolhelp of the kernel: `CreateToolhelp32Snapshot` is the reader of
//! the table of the processes, and it is of Windows 2000.

use std::process::Command;

use ahk::desktop::ProcessState;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessId, INFINITE, OpenProcess, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, PROCESS_VM_READ, SetPriorityClass, TerminateProcess, WaitForSingleObject,
};

use super::dyn_api;

use super::sys::Wide;

/// Stored `RunAs(User, Password, Domain)` credentials for subsequent `Run` / `RunWait` calls.
static RUN_AS_CREDS: std::sync::Mutex<Option<(String, String, String)>> =
    std::sync::Mutex::new(None);

/// Configure or clear (`user.is_empty()`) `RunAs` credentials for Windows process launches.
pub fn set_run_as(user: &str, password: &str, domain: &str) -> Result<(), String> {
    let mut guard = RUN_AS_CREDS
        .lock()
        .map_err(|_| "RunAs credential store poisoned".to_string())?;
    if user.is_empty() {
        *guard = None;
    } else {
        *guard = Some((user.to_string(), password.to_string(), domain.to_string()));
    }
    Ok(())
}

fn current_run_as() -> Option<(String, String, String)> {
    RUN_AS_CREDS.lock().ok().and_then(|g| g.clone())
}

/// Launch `cmd.exe /c <command>` under `RunAs` credentials via dynamically
/// resolved `advapi32.dll!CreateProcessWithLogonW` (`LOGON_WITH_PROFILE = 1`).
fn run_with_logon(
    user: &str,
    password: &str,
    domain: &str,
    command: &str,
    working_dir: Option<&str>,
    wait: bool,
) -> Result<(u32, i32), String> {
    use windows_sys::Win32::System::Threading::{PROCESS_INFORMATION, STARTUPINFOW};
    const LOGON_WITH_PROFILE: u32 = 1;
    type CreateProcessWithLogonWFn = unsafe extern "system" fn(
        *const u16,
        *const u16,
        *const u16,
        u32,
        *const u16,
        *mut u16,
        u32,
        *const core::ffi::c_void,
        *const u16,
        *const STARTUPINFOW,
        *mut PROCESS_INFORMATION,
    ) -> i32;
    static FN: std::sync::OnceLock<Option<CreateProcessWithLogonWFn>> = std::sync::OnceLock::new();
    let f = *FN.get_or_init(|| {
        super::sys::the_symbol_of("advapi32.dll", "CreateProcessWithLogonW").map(|p| unsafe {
            core::mem::transmute::<*const core::ffi::c_void, CreateProcessWithLogonWFn>(p)
        })
    });
    let Some(func) = f else {
        return Err("advapi32.dll!CreateProcessWithLogonW is not available on this host".to_string());
    };
    let w_user = Wide::of(user);
    let w_pass = Wide::of(password);
    let w_domain = if domain.is_empty() {
        None
    } else {
        Some(Wide::of(domain))
    };
    let mut w_cmd = Wide::of(&format!("cmd.exe /c {command}"));
    let w_dir = working_dir
        .filter(|d| !d.is_empty())
        .map(Wide::of);
    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        func(
            w_user.as_ptr(),
            w_domain.as_ref().map_or(std::ptr::null(), Wide::as_ptr),
            w_pass.as_ptr(),
            LOGON_WITH_PROFILE,
            std::ptr::null(),
            w_cmd.as_mut_ptr(),
            0,
            std::ptr::null(),
            w_dir.as_ref().map_or(std::ptr::null(), Wide::as_ptr),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(super::sys::the_last_error());
    }
    let pid = pi.dwProcessId;
    let mut exit_code: u32 = 0;
    if wait {
        unsafe {
            WaitForSingleObject(pi.hProcess, INFINITE);
            GetExitCodeProcess(pi.hProcess, &mut exit_code);
        }
    }
    unsafe {
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    Ok((pid, exit_code as i32))
}

/// The processes of the machine, and what is known of each of them.
///
/// The table is the one of the toolhelp: every process of the machine
/// is a row of it, and the row carries the name, the number and the
/// number of the parent.
fn the_processes() -> Vec<PROCESSENTRY32W> {
    let mut found: Vec<PROCESSENTRY32W> = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE {
            return found;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                found.push(entry);
                entry = std::mem::zeroed();
                entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    found
}

/// The handle of the snapshot that does not exist.
const INVALID_HANDLE: HANDLE = -1isize as HANDLE;

/// The name of a process, as the machine spells it.
fn the_name_of(entry: &PROCESSENTRY32W) -> String {
    let name: Vec<u16> = entry
        .szExeFile
        .iter()
        .copied()
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&name)
}

/// The row of a process, when the machine has it.
///
/// The name is the exact name of the executable, without the case:
/// measured on the binary of the v2.0.33, the `ProcessGetName("python.exe")`
/// finds the process and the `ProcessGetName("python")` finds none -- and
/// the `ProcessGetName("PYTHON.EXE")` finds the same process.
///
/// The number is the number of the process: the `ProcessGetName(1234)` is
/// the name of the process that has that number.
fn the_entry_of(which: &str) -> Option<PROCESSENTRY32W> {
    let wanted = which.trim();
    if let Ok(number) = wanted.parse::<u32>() {
        return the_processes()
            .into_iter()
            .find(|entry| entry.th32ProcessID == number);
    }
    let wanted = wanted.to_lowercase();
    the_processes().into_iter().find(|entry| {
        the_name_of(entry).to_lowercase() == wanted
    })
}

/// The number of the process that runs the script.
fn the_number_of_the_script() -> u32 {
    std::process::id()
}

/// Whether a process of the machine is running.
///
/// The name that is not there is the name of the process of the script.
pub fn process_exist(which: Option<&str>) -> Result<u32, String> {
    match which {
        Some(name) => match the_entry_of(name) {
            Some(entry) => Ok(entry.th32ProcessID),
            None => Ok(0),
        },
        None => Ok(the_number_of_the_script()),
    }
}

/// The name of a process.
pub fn process_name(which: Option<&str>) -> Result<Option<String>, String> {
    match which {
        Some(name) => Ok(the_entry_of(name).map(|entry| the_name_of(&entry))),
        None => Ok(Some("ahk.exe".to_string())),
    }
}

/// The path of the program of a process.
///
/// The process is named by its name, e.g. "notepad.exe". The path
/// that is asked for a process that is not there is `None`, and not a
/// failure.
pub fn process_path(which: Option<&str>) -> Result<Option<String>, String> {
    let pid = match which {
        Some(name) => match the_entry_of(name) {
            Some(entry) => entry.th32ProcessID,
            None => return Ok(None),
        },
        // The process of the script itself.
        None => the_number_of_the_script(),
    };
    the_path_of(pid)
}
/// The path of the program of the process of a number.
///
/// The number is the pid of the process, and the path is the one of the
/// executable of it. The path of a process that the machine does not
/// open is `None`.
pub fn the_path_of_the_process(pid: u32) -> Option<String> {
    the_path_of(pid).unwrap_or(None)
}

/// The path of the program of a process, with the machine's own reader.
///
/// Measured on the binary of the v2.0.33 (source `lib/process.cpp:188-199`
/// of it): the official opens the process with the
/// `PROCESS_QUERY_LIMITED_INFORMATION` and reads the image of it, and the
/// path of the program is the path of the letter.
///
/// Measured on the binary of the v2.0.33: the
/// `QueryFullProcessImageNameW` of the kernel32 answers the path of the
/// program directly, and it is of Windows Vista: the tree resolves it at
/// the run, the way the `DwmGetWindowAttribute` is resolved, and the
/// machine of the floor of the tree -- Windows XP SP3 -- answers the path
/// with the `GetModuleFileNameExW` of the psapi.
fn the_path_of(pid: u32) -> Result<Option<String>, String> {
    unsafe {
        let mut buffer = [0u16; 32768];
        let answer = match the_call_of_the_image_of_the_process() {
            Some(call) => {
                // The access of the official.
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if process.is_null() {
                    return Ok(None);
                }
                // The size of the buffer is a pointer: the call writes the
                // size of the path in it.
                let mut size = buffer.len() as u32;
                let answer = call(process, 0, buffer.as_mut_ptr(), &mut size);
                CloseHandle(process);
                answer
            }
            None => {
                // The machine of the floor of the tree: the psapi answers
                // the path, and it wants the memory of the process.
                let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
                if process.is_null() {
                    return Ok(None);
                }
                let answer = windows_sys::Win32::System::ProcessStatus::GetModuleFileNameExW(
                    process,
                    std::ptr::null_mut(),
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                );
                CloseHandle(process);
                answer as i32
            }
        };
        if answer == 0 {
            return Ok(None);
        }
        let end = buffer
            .iter()
            .position(|letter| *letter == 0)
            .unwrap_or(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..end])))
    }
}

/// The call that answers the path of the program of a process.
///
/// The `QueryFullProcessImageNameW` is of Windows Vista, and the floor of
/// the tree -- Windows XP SP3 -- does not have it: the call is resolved at
/// the run, the way the `DwmGetWindowAttribute` is resolved.
fn the_call_of_the_image_of_the_process(
) -> Option<unsafe extern "system" fn(HANDLE, u32, *mut u16, *mut u32) -> i32> {
    type TheCall = unsafe extern "system" fn(HANDLE, u32, *mut u16, *mut u32) -> i32;
    // The call is resolved once and kept: the machine does not change.
    static CALL: std::sync::OnceLock<Option<TheCall>> = std::sync::OnceLock::new();
    *CALL.get_or_init(|| {
        // The kernel32 is always there.
        let library: Vec<u16> = "kernel32.dll".encode_utf16().chain(Some(0)).collect();
        let library = unsafe { GetModuleHandleW(library.as_ptr()) };
        if library.is_null() {
            return None;
        }
        let mut symbol = Vec::new();
        symbol.extend_from_slice(b"QueryFullProcessImageNameW\0");
        let address = unsafe { GetProcAddress(library, symbol.as_ptr()) };
        address.map(|address| unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TheCall>(address)
        })
    })
}

/// The number of the parent of a process.
pub fn process_parent(which: Option<&str>) -> Result<u32, String> {
    let Some(entry) = which.and_then(the_entry_of) else {
        return Ok(0);
    };
    Ok(entry.th32ParentProcessID)
}

/// The process of the machine is closed.
pub fn process_close(which: &str) -> Result<u32, String> {
    let Some(entry) = the_entry_of(which) else {
        return Ok(0);
    };
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, 0, entry.th32ProcessID);
        if process.is_null() {
            return Ok(0);
        }
        let answer = TerminateProcess(process, 0);
        CloseHandle(process);
        if answer == 0 {
            return Err("the machine did not close the process.".to_string());
        }
    }
    Ok(entry.th32ProcessID)
}

/// A process of the machine is waited for to exist.
pub fn process_wait(which: &str, timeout: Option<f64>) -> Result<u32, String> {
    let deadline = timeout.map(|seconds| {
        let millis = (seconds.max(0.0) * 1000.0).min(u64::MAX as f64) as u64;
        std::time::Instant::now() + std::time::Duration::from_millis(millis)
    });
    loop {
        if let Some(entry) = the_entry_of(which) {
            return Ok(entry.th32ProcessID);
        }
        if let Some(end) = deadline
            && std::time::Instant::now() >= end
        {
            return Ok(0);
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

/// A process of the machine is waited for to close.
pub fn process_wait_close(which: &str, timeout: Option<f64>) -> Result<u32, String> {
    let Some(entry) = the_entry_of(which) else {
        return Ok(0);
    };
    let pid = entry.th32ProcessID;
    let waited = unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return Ok(0);
        }
        let millis = match timeout {
            Some(seconds) => (seconds.max(0.0) * 1000.0).min(u32::MAX as f64) as u32,
            None => INFINITE,
        };
        let answer = WaitForSingleObject(process, millis);
        CloseHandle(process);
        answer
    };
    if waited == WAIT_TIMEOUT {
        Ok(pid)
    } else {
        Ok(0)
    }
}

/// The priority of a process is set.
///
/// The priorities are the words of the v2: "Normal", "High", "Above
/// Normal", "Below Normal", "Idle" and "Realtime".
pub fn process_set_priority(priority: &str, which: Option<&str>) -> Result<Option<u32>, String> {
    let Some(entry) = which.and_then(the_entry_of) else {
        return Ok(None);
    };
    let class = match priority.trim().to_lowercase().as_str() {
        "normal" => 0x0000_0020,
        "high" => 0x0000_0080,
        "above normal" | "abovenormal" => 0x0000_8000,
        "below normal" | "belownormal" => 0x0000_4000,
        "idle" | "low" => 0x0000_0040,
        "realtime" => 0x0000_0100,
        other => {
            return Err(format!(
                "the machine has no priority named {other}: the priorities are Normal, High, Above Normal, Below Normal, Idle and Realtime."
            ));
        }
    };
    unsafe {
        let process = OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_SET_INFORMATION | PROCESS_VM_READ,
            0,
            entry.th32ProcessID,
        );
        if process.is_null() {
            return Ok(None);
        }
        let answer = SetPriorityClass(process, class);
        CloseHandle(process);
        if answer == 0 {
            return Err("the machine did not set the priority of the process.".to_string());
        }
    }
    Ok(Some(entry.th32ProcessID))
}

/// A process of the machine is killed.
pub fn kill_a_process(pid: u32) -> Result<(), String> {
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if process.is_null() {
            return Err(format!("there is no process with the number {pid}."));
        }
        let answer = TerminateProcess(process, 0);
        CloseHandle(process);
        if answer == 0 {
            return Err("the machine did not kill the process.".to_string());
        }
    }
    Ok(())
}

/// The state of a process: whether it has left, and with which code.
pub fn the_state_of_a_process(pid: u32) -> Result<Option<ProcessState>, String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if process.is_null() {
            // A pid that the machine does not know is a process that is
            // not there any more: it has left, and the code of its exit is
            // not kept by anything. A pid that the account may not open is
            // another thing, and the tree does not answer a state of a
            // process it was not allowed to ask about.
            if GetLastError() == ERROR_INVALID_PARAMETER {
                return Ok(Some(ProcessState {
                    has_exited: true,
                    exit_code: None,
                    exit_time: None,
                }));
            }
            return Ok(None);
        }
        let mut code = 0u32;
        let answer = GetExitCodeProcess(process, &mut code);
        // The code 259 is the one of a process that is running: the
        // machine says that the process has not left. The moment of the
        // exit is read through the handle and before it is released.
        let has_exited = answer != 0 && code != 259;
        let exit_time = if has_exited {
            the_moment_of_the_exit(process)
        } else {
            None
        };
        CloseHandle(process);
        if answer == 0 {
            return Ok(None);
        }
        Ok(Some(ProcessState {
            has_exited,
            exit_code: if has_exited { Some(code as i32) } else { None },
            exit_time,
        }))
    }
}

/// The handle of a process that the object of a script keeps.
///
/// The handle is opened for the state of the process and for the wait of
/// it, and it is closed when the object of the script has read the exit.
/// A process that the machine does not know, and one that the account of
/// the run may not open, answer nothing: the pid is still readable by
/// `the_state_of_a_process`, and that path names the reason.
pub fn open_process(pid: u32) -> Result<Option<i64>, String> {
    // Try Vista+ `PROCESS_QUERY_LIMITED_INFORMATION` first; fall back to
    // `PROCESS_QUERY_INFORMATION` on Windows XP SP3 where `0x1000` is rejected.
    unsafe {
        let mut handle = OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_INFORMATION, 0, pid);
        }
        if handle.is_null() {
            return Ok(None);
        }
        Ok(Some(handle as i64))
    }
}

/// The state of a process, read through the handle that `open_process`
/// answered.
///
/// The code of the exit and the moment of it are the two answers that the
/// pid alone cannot give once the process has left: the machine keeps
/// them on the object of the process, and the object lives while a handle
/// of it lives.
pub fn the_state_of_a_process_handle(handle: i64) -> Result<ProcessState, String> {
    let handle = handle as HANDLE;
    unsafe {
        match WaitForSingleObject(handle, 0) {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => {
                return Ok(ProcessState {
                    has_exited: false,
                    exit_code: None,
                    exit_time: None,
                });
            }
            _ => {
                return Err("the machine did not say the state of the process.".to_string());
            }
        }
        let mut code = 0u32;
        if GetExitCodeProcess(handle, &mut code) == 0 {
            return Err(
                "the machine did not say the code of the exit of the process.".to_string(),
            );
        }
        Ok(ProcessState {
            has_exited: true,
            exit_code: Some(code as i32),
            exit_time: the_moment_of_the_exit(handle),
        })
    }
}

/// The moment the process left, written the way KeySharp writes a moment.
///
/// The moment is the one of the machine and not the one of the reading of
/// it: `GetProcessTimes` answers the moment of the exit of a process that
/// has left, and the answer does not move between two reads.
fn the_moment_of_the_exit(handle: HANDLE) -> Option<String> {
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    // SAFETY: the four moments are places of this frame and the handle is
    // a process of the machine.
    unsafe {
        if dyn_api::get_process_times(handle, &mut creation, &mut exit, &mut kernel, &mut user) == 0 {
            return None;
        }
    }
    let ticks = ((exit.dwHighDateTime as u64) << 32) | exit.dwLowDateTime as u64;
    if ticks == 0 {
        return None;
    }
    // The file time counts the 100-nanosecond units from the 1601, and the
    // clock of the tree the milliseconds from the 1970.
    let millis = (ticks / 10_000) as i64 - 11_644_473_600_000;
    Some(ahk::date::the_local_text_of(millis))
}

/// Release a handle that `open_process` answered.
pub fn close_process(handle: i64) -> Result<(), String> {
    // SAFETY: the handle is the one that `open_process` answered, and it is
    // closed once by the object that keeps it.
    unsafe {
        if CloseHandle(handle as HANDLE) == 0 {
            return Err("the machine did not close the handle of the process.".to_string());
        }
    }
    Ok(())
}

/// The command line of a process, and `None` when the machine has no such
/// process.
///
/// The kernel answers it through `NtQueryInformationProcess` with the class
/// `ProcessCommandLineInformation` (60): the answer is a `UNICODE_STRING`
/// followed by its characters, and the length of the buffer it wants is
/// asked first.
pub fn process_command_line(pid: u32) -> Result<Option<String>, String> {
    let Some(call) = the_nt_query_information_process() else {
        return Err("ntdll.dll!NtQueryInformationProcess is not available on this host".to_string());
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            // A pid that the machine does not know is a process that is
            // not there; a pid that the account may not open is another
            // thing, and the tree does not answer for a process it was not
            // allowed to ask about.
            if GetLastError() == ERROR_INVALID_PARAMETER {
                return Ok(None);
            }
            return Err(format!("the account of this run may not open the process {pid}."));
        }
        // The class of the command line, and a first buffer that is too
        // small: the kernel answers the length that it wants.
        const THE_CLASS: u32 = 60;
        let mut needed: u32 = 0;
        let mut buffer = vec![0u8; 512];
        let mut status = call(
            handle,
            THE_CLASS,
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
            buffer.len() as u32,
            &mut needed,
        );
        if (status == STATUS_INFO_LENGTH_MISMATCH || status == STATUS_BUFFER_TOO_SMALL)
            && needed as usize > buffer.len()
        {
            buffer.resize(needed as usize + 2, 0);
            status = call(
                handle,
                THE_CLASS,
                buffer.as_mut_ptr() as *mut core::ffi::c_void,
                buffer.len() as u32,
                &mut needed,
            );
        }
        CloseHandle(handle);
        if status < 0 {
            return Err("the machine did not say the command line of the process.".to_string());
        }
        let length = u16::from_le_bytes([buffer[0], buffer[1]]) as usize;
        let pointer_size = core::mem::size_of::<usize>();
        let pointer_at = if pointer_size == 8 { 8 } else { 4 };
        let pointer = usize::from_le_bytes(
            buffer[pointer_at..pointer_at + pointer_size]
                .try_into()
                .unwrap_or([0; core::mem::size_of::<usize>()]),
        );
        let base = buffer.as_ptr() as usize;
        let Some(offset) = pointer.checked_sub(base) else {
            return Err("the machine did not write the command line in range.".to_string());
        };
        if offset.saturating_add(length) > buffer.len() {
            return Err("the machine did not write the command line whole.".to_string());
        }
        let (pairs, _) = buffer[offset..offset + length].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok(Some(String::from_utf16_lossy(&units)))
    }
}

/// The working directory of a process.
///
/// The kernel does not answer it with a class of its own: it lives in the
/// parameters of the process, which the tree does not read. The name says
/// why, and the box reads `/proc/<pid>/cwd`.
pub fn process_working_dir(_pid: u32) -> Result<Option<String>, String> {
    Err("this desktop cannot read the working directory of a process".to_string())
}

/// The status of the kernel for a buffer that is too small.
const STATUS_INFO_LENGTH_MISMATCH: i32 = -1073741820; // 0xC0000004
const STATUS_BUFFER_TOO_SMALL: i32 = -1073741789; // 0xC0000023

/// `NtQueryInformationProcess` of `ntdll.dll`, resolved once.
fn the_nt_query_information_process(
) -> Option<unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32> {
    static FN: std::sync::OnceLock<
        Option<unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32>,
    > = std::sync::OnceLock::new();
    *FN.get_or_init(|| {
        super::sys::the_symbol_of("ntdll.dll", "NtQueryInformationProcess").map(|address| unsafe {
            core::mem::transmute::<
                *const core::ffi::c_void,
                unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32,
            >(address)
        })
    })
}

/// A program of the machine is run, and the script waits for it.
///
/// The command of the script is the command of the machine: the shell of
/// the session runs it, the way the shell of the box runs the command of
/// the v1 on a Linux machine.
///
/// The answer is the number of exit of the program, what it wrote in the
/// standard output and what it wrote in the standard error.
pub fn run(command: &str, _window: &str) -> Result<(i32, String, String), String> {
    if let Some((u, p, d)) = current_run_as() {
        let (_, code) = run_with_logon(&u, &p, &d, command, None, true)?;
        return Ok((code, String::new(), String::new()));
    }
    let output = Command::new("cmd")
        .arg("/c")
        .arg(command)
        .output()
        .map_err(|error| format!("the machine did not run the program: {error}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// Run a command, wait for it, and answer the pid of the process too.
pub fn run_with_pid(command: &str, _window: &str) -> Result<(i32, String, String, u32), String> {
    if let Some((u, p, d)) = current_run_as() {
        let (pid, code) = run_with_logon(&u, &p, &d, command, None, true)?;
        return Ok((code, String::new(), String::new(), pid));
    }
    let child = Command::new("cmd")
        .arg("/c")
        .arg(command)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("the machine did not run the program: {error}"))?;
    let pid = child.id();
    let output = child
        .wait_with_output()
        .map_err(|error| format!("the machine did not wait for the program: {error}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        pid,
    ))
}

/// A program of the machine is started, and the script goes on.
///
/// The `Run` of the v1 does not wait for the program: it starts it and
/// goes on. The child is left to the machine, and the script may end
/// before the program does.
pub fn launch(command: &str, working_dir: &str) -> Result<u32, String> {
    launch_shown(command, working_dir, "")
}

/// A program is started and not waited for: the answer is the pid of the
/// process of it.
///
/// Measured on the binary of v2.0.33:
/// the `Run` answers at once, and the pid is the one of the program -- a
/// script waits for that process with `ProcessWaitClose`. The program is
/// started by itself for that, and not through `cmd`: a target that names no
/// program of the machine is opened by the shell of the machine, and a target
/// that names nothing at all is a failure that starts nothing -- the tree
/// used to hand it to `cmd /c`, which started a console on the desktop of the
/// person and answered the pid of that console as if it were the program.
pub fn launch_shown(command: &str, working_dir: &str, options: &str) -> Result<u32, String> {
    if let Some((user, password, domain)) = current_run_as() {
        let dir = (!working_dir.is_empty()).then_some(working_dir);
        let (pid, _) = run_with_logon(&user, &password, &domain, command, dir, false)?;
        return Ok(pid);
    }
    match the_program_is_started(command, working_dir, options, false)? {
        TheStarted::Child(child) => {
            let id = child.id();
            // The handle of the process is let go of: the program is the machine's.
            drop(child);
            Ok(id)
        }
        TheStarted::ByTheShell { pid, handle } => {
            // The shell opened the document or the address: the pid of the
            // process it started is the answer, and the handle it answered is
            // closed here.
            if !handle.is_null() {
                // SAFETY: the handle is the one that `ShellExecuteExW` wrote.
                unsafe {
                    CloseHandle(handle);
                }
            }
            Ok(pid)
        }
    }
}

/// A program is started and waited for: the pid of it, the code of the
/// exit, and what it wrote in the two outputs.
///
/// A document or an address that the shell opened writes nothing into the
/// two outputs: the shell does not capture what a program writes.
pub fn run_and_wait_shown(
    command: &str,
    working_dir: &str,
    options: &str,
) -> Result<(u32, i32, String, String), String> {
    if let Some((user, password, domain)) = current_run_as() {
        let dir = (!working_dir.is_empty()).then_some(working_dir);
        let (pid, code) = run_with_logon(&user, &password, &domain, command, dir, true)?;
        return Ok((pid, code, String::new(), String::new()));
    }
    match the_program_is_started(command, working_dir, options, true)? {
        TheStarted::Child(child) => {
            let id = child.id();
            let output = child
                .wait_with_output()
                .map_err(|error| format!("the machine did not wait for the program: {error}"))?;
            Ok((
                id,
                output.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&output.stdout).to_string(),
                String::from_utf8_lossy(&output.stderr).to_string(),
            ))
        }
        TheStarted::ByTheShell { pid, handle } => {
            let mut code = 0u32;
            if !handle.is_null() {
                // SAFETY: the handle is the one that `ShellExecuteExW` wrote,
                // and it is closed once here.
                unsafe {
                    WaitForSingleObject(handle, INFINITE);
                    GetExitCodeProcess(handle, &mut code);
                    CloseHandle(handle);
                }
            }
            Ok((pid, code as i32, String::new(), String::new()))
        }
    }
}

/// The process that a target of a `Run` was started as.
enum TheStarted {
    /// A program that the tree started itself: the child of it.
    Child(std::process::Child),
    /// A document or an address that the shell of the machine opened: the pid
    /// of the process it started, and the handle of it when the shell
    /// answered one.
    ByTheShell { pid: u32, handle: HANDLE },
}

/// The program of the target is started, with the window the options ask
/// for.
///
/// The target of a `Run` is a program and the arguments of it. The program
/// is the text between quotes, or the longest beginning of the target, cut
/// at a space, that names a program of the machine: in the folder that is
/// named with it, or in the one of the work and the ones of the `PATH`,
/// with one of the extensions of the `PATHEXT`.
///
/// A target that names no program that way -- a document, an address -- is
/// the work of the shell of the machine, and a program that `CreateProcess`
/// refuses is handed to it as well. A target that names nothing at all is a
/// failure, and the tree says so without starting anything: measured on the
/// binaries of v2.0.33 and of v2.1-alpha.39, the `Run` of a target that is
/// not there throws "Failed attempt to launch program or document:" and
/// starts no console. The tree used to hand such a target to `cmd /c`, which
/// started a console on the desktop of the person, answered the pid of that
/// console as if it were the program and never said that the target was not
/// there.
fn the_program_is_started(
    command: &str,
    working_dir: &str,
    options: &str,
    capture: bool,
) -> Result<TheStarted, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    // A console that is not shown: the `Hide` of the options, for a program
    // of the console -- a program of the windows is asked the `SW_HIDE`.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SW_HIDE: u16 = 0;
    const SW_MAXIMIZE: u16 = 3;
    const SW_MINIMIZE: u16 = 6;
    let words: Vec<String> = options
        .to_ascii_uppercase()
        .split(|character: char| !character.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect();
    // The options of the window of the program: `Min`, `Max` and `Hide`.
    // `Command::show_window` is stable since 1.100, which is the floor of
    // the workspace (`rust-version` of the root `Cargo.toml`).
    let shown = |started: &mut Command| {
        if words.iter().any(|word| word == "MIN") {
            started.show_window(SW_MINIMIZE);
        }
        if words.iter().any(|word| word == "MAX") {
            started.show_window(SW_MAXIMIZE);
        }
        if words.iter().any(|word| word == "HIDE") {
            started.show_window(SW_HIDE);
            started.creation_flags(CREATE_NO_WINDOW);
        }
    };
    let Some((program, arguments)) = the_program_and_the_arguments(command) else {
        // No beginning of the target names a program of the machine: the
        // target is a document or an address, and the shell is the one that
        // opens it -- and the one that refuses what is neither.
        let (file, params) = the_action_and_the_params_of_a_target(command);
        return the_shell_opens(&file, &params, working_dir, &words, false);
    };
    let mut started = Command::new(&program);
    if !arguments.is_empty() {
        started.raw_arg(arguments.as_str());
    }
    if !working_dir.is_empty() {
        started.current_dir(working_dir);
    }
    started.stdin(Stdio::null());
    if capture {
        started.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        started.stdout(Stdio::null()).stderr(Stdio::null());
    }
    shown(&mut started);
    match started.spawn() {
        Ok(child) => Ok(TheStarted::Child(child)),
        // A file that is there and is not started by `CreateProcess` -- a
        // document, an address, a shortcut -- is opened by the shell.
        Err(_) => the_shell_opens(&program, &arguments, working_dir, &words, true),
    }
}

/// The shell of the machine opens a file of the machine, a document or an
/// address.
///
/// The shell is asked only for what it can open: a file that is there -- a
/// document, a shortcut, a program that `CreateProcess` refused -- or an
/// address. Measured on this host (the note of
/// `open_with_the_program_of_the_machine` of the files): the shell answers a
/// file that is not there with a dialog of its own, which waits for a hand
/// that a run with nobody in front of the machine does not have, so a target
/// that names nothing is refused before the shell is asked.
///
/// `SEE_MASK_FLAG_NO_UI` says the shell not to put up a window even when the
/// program of the kind of the file is the one that fails, and
/// `SEE_MASK_NOCLOSEPROCESS` asks for the handle of the process, which is the
/// pid of the answer of a `Run` and the wait of a `RunWait`.
///
/// The `known` says that the tree has already found a program of that name on
/// the machine: the shell looks for it in the `PATH` as well.
fn the_shell_opens(
    file: &str,
    params: &str,
    working_dir: &str,
    words: &[String],
    known: bool,
) -> Result<TheStarted, String> {
    use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    const SW_HIDE: i32 = 0;
    const SW_SHOWNORMAL: i32 = 1;
    const SW_MAXIMIZE: i32 = 3;
    const SW_MINIMIZE: i32 = 6;
    if !(known || the_file_is_there(file, working_dir) || the_target_is_an_address(file)) {
        return Err(the_reason_of_a_target_that_is_not_there(file, working_dir));
    }
    let verb = Wide::of("open");
    let w_file = Wide::of(file);
    let w_params = Wide::of(params);
    let w_dir = Wide::of(working_dir);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = w_file.as_ptr();
    if !params.is_empty() {
        info.lpParameters = w_params.as_ptr();
    }
    if !working_dir.is_empty() {
        info.lpDirectory = w_dir.as_ptr();
    }
    info.nShow = if words.iter().any(|word| word == "HIDE") {
        SW_HIDE
    } else if words.iter().any(|word| word == "MIN") {
        SW_MINIMIZE
    } else if words.iter().any(|word| word == "MAX") {
        SW_MAXIMIZE
    } else {
        SW_SHOWNORMAL
    };
    // SAFETY: the four wide strings live until the end of this scope, and
    // the structure is the one that the call reads and writes.
    let answer = unsafe { ShellExecuteExW(&mut info) };
    if answer == 0 {
        return Err(super::sys::the_last_error());
    }
    let handle = info.hProcess;
    let pid = if handle.is_null() {
        0
    } else {
        // SAFETY: the handle is the one that the shell wrote.
        unsafe { GetProcessId(handle) }
    };
    Ok(TheStarted::ByTheShell { pid, handle })
}

/// The place of the file of a target: the folder of the work when the target
/// names no folder of its own and the `Run` names one.
fn the_place_of(file: &str, working_dir: &str) -> std::path::PathBuf {
    let path = std::path::Path::new(file);
    if working_dir.is_empty() || path.is_absolute() {
        path.to_path_buf()
    } else {
        std::path::Path::new(working_dir).join(path)
    }
}

/// Whether the file of a target is on the machine.
fn the_file_is_there(file: &str, working_dir: &str) -> bool {
    std::fs::metadata(the_place_of(file, working_dir)).is_ok()
}

/// Whether a target is an address that the shell opens.
///
/// A scheme of two letters or more and a colon -- `http:`, `https:`,
/// `mailto:`, `ms-settings:` -- or a name of a site that begins with `www.`.
/// The letter of a drive is one letter, and `C:\no such dir\app.exe` is a
/// path and not an address.
fn the_target_is_an_address(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    if lower.starts_with("www.") {
        return true;
    }
    match lower.find(':') {
        Some(at) => {
            at >= 2
                && lower[..at].chars().all(|letter| {
                    letter.is_ascii_alphanumeric()
                        || letter == '+'
                        || letter == '-'
                        || letter == '.'
                })
        }
        None => false,
    }
}

/// The reason a target that names nothing is refused.
///
/// The reason is the one of the machine when the machine has one -- the
/// number and the text of the table of the system -- and the words of the
/// tree when it has not.
fn the_reason_of_a_target_that_is_not_there(file: &str, working_dir: &str) -> String {
    match std::fs::metadata(the_place_of(file, working_dir)) {
        Err(error) => match error.raw_os_error() {
            Some(code) => super::sys::the_message_of(code as u32),
            None => format!("the machine did not start the program: {error}"),
        },
        Ok(_) => format!("the machine did not start the program: {file}"),
    }
}

/// The action of a target of a `Run` and the params that follow it.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39 (the `Action` and
/// the `Params` of the message of a launch that failed): the target that
/// begins with a quote is the action up to the quote that closes it, and the
/// text after it is the params; the target that does not is the action up to
/// the end of the first word that holds a point; a target that holds no such
/// word is the action, and it has no params.
fn the_action_and_the_params_of_a_target(target: &str) -> (String, String) {
    let trimmed = target.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        return match rest.find('"') {
            Some(end) => (rest[..end].to_string(), rest[end + 1..].trim().to_string()),
            None => (rest.to_string(), String::new()),
        };
    }
    let mut end = trimmed.len();
    let mut at = 0usize;
    for word in trimmed.split(' ') {
        if word.contains('.') {
            end = at + word.len();
            break;
        }
        at += word.len() + 1;
    }
    (
        trimmed[..end].to_string(),
        trimmed[end..].trim().to_string(),
    )
}

/// The program of a target of a `Run`, and the arguments that follow it:
/// nothing when no beginning of the target names a program of the machine.
fn the_program_and_the_arguments(target: &str) -> Option<(String, String)> {
    let target = target.trim();
    if let Some(rest) = target.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some((
            rest[..end].to_string(),
            rest[end + 1..].trim_start().to_string(),
        ));
    }
    let mut cut = target.len();
    loop {
        if !target[..cut].is_empty() && the_program_is_on_the_machine(&target[..cut]) {
            return Some((target[..cut].to_string(), target[cut..].trim_start().to_string()));
        }
        cut = target[..cut].rfind(' ')?;
    }
}

/// Whether a name is a program of the machine.
fn the_program_is_on_the_machine(name: &str) -> bool {
    use std::path::Path;
    let found = |file: &Path| file.is_file();
    // The name as it is, and with the extensions of the `PATHEXT` after it:
    // the ones of the machine, and the ones of a machine that does not say.
    let with_the_extensions = |folder: &Path, stem: &str| -> bool {
        if found(&folder.join(stem)) {
            return true;
        }
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
            .split(';')
            .filter(|extension| !extension.is_empty())
            .any(|extension| found(&folder.join(format!("{stem}{extension}"))))
    };
    let path = Path::new(name);
    let Some(stem) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if path.parent().is_some_and(|parent| !parent.as_os_str().is_empty()) {
        return with_the_extensions(path.parent().unwrap_or(Path::new("")), stem);
    }
    // No folder is named: the folder of the work and the ones of the `PATH`.
    if with_the_extensions(Path::new("."), stem) {
        return true;
    }
    if let Some(path_variable) = std::env::var_os("PATH") {
        for folder in std::env::split_paths(&path_variable) {
            if with_the_extensions(&folder, stem) {
                return true;
            }
        }
    }
    false
}

/// A program of the machine is run, and the script waits for it.
///
/// The answer is the number of the program, the number of its exit, what
/// it wrote in the standard output and what it wrote in the standard
/// error.
pub fn run_and_wait(
    command: &str,
    working_dir: &str,
) -> Result<(u32, i32, String, String), String> {
    if let Some((u, p, d)) = current_run_as() {
        let (pid, code) = run_with_logon(&u, &p, &d, command, Some(working_dir), true)?;
        return Ok((pid, code, String::new(), String::new()));
    }
    let output = Command::new("cmd")
        .arg("/c")
        .arg(command)
        .current_dir(working_dir)
        .output()
        .map_err(|error| format!("the machine did not run the program: {error}"))?;
    Ok((
        0,
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// A value of the environment of the session.
///
/// A name that the environment does not have is `None`, and the script
/// reads the difference.
pub fn env_get(name: &str) -> Result<Option<String>, String> {
    Ok(std::env::var(name).ok())
}

/// A value of the environment of the session is written.
pub fn env_set(name: &str, value: &str) -> Result<String, String> {
    // The name of the environment may not be empty nor carry an '=' or a
    // null, and the value may not carry a null: the set_var of the std
    // panics on them, and the v1 answers with the ErrorLevel of the
    // failure instead.
    if name.is_empty() || name.contains('=') || name.contains('\0') || value.contains('\0') {
        return Err("Failed".to_string());
    }
    // The environment of the session is read by the other threads of the
    // run, and the write is the one of the tree: it is not safe here.
    unsafe { std::env::set_var(name, value) };
    Ok(value.to_string())
}

/// The text of the machine, read as the tree reads it.
pub fn the_text_of(text: &str) -> String {
    Wide::of(text).to_text()
}

/// A program of the machine is run, and the script writes in it.
///
/// The answer is the number of the program, the number of its exit, what
/// it wrote in the standard output and what it wrote in the standard
/// error.
pub fn run_with_stdin(
    program: &str,
    arguments: &[String],
    standard_input: &str,
    working_dir: &str,
) -> Result<(u32, i32, String, String), String> {
    use std::io::Write;
    let mut child = Command::new(program)
        .args(arguments)
        .current_dir(working_dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("the machine did not run the program: {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(standard_input.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("the machine did not wait for the program: {error}"))?;
    Ok((
        0,
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

/// A program of the machine is started, and the script writes in it.
///
/// The program is left to the machine: the script goes on, and the input
/// of it is written and closed.
pub fn launch_with_stdin(
    program: &str,
    arguments: &[String],
    standard_input: &str,
    working_dir: &str,
) -> Result<u32, String> {
    use std::io::Write;
    let mut cmd = Command::new(program);
    cmd.args(arguments)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if !working_dir.is_empty() {
        cmd.current_dir(working_dir);
    }
    let mut child = cmd
        .spawn()
        .map_err(|error| format!("the machine did not start the program: {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(standard_input.as_bytes());
    }
    Ok(child.id())
}

/// Stage a Windows PE image in the temp directory and launch it, returning the
/// child process ID.
pub fn run_binary(
    image: &[u8],
    arguments: &[String],
    hide: bool,
    host_exe: Option<&str>,
) -> Result<u32, String> {
    if image.is_empty() {
        return Err("BinRun: the binary image is empty.".to_string());
    }
    let is_pe = image.starts_with(b"MZ");
    if !is_pe && host_exe.is_none() {
        return Err("BinRun: the image is not a Windows PE executable.".to_string());
    }
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ext = if is_pe { "exe" } else { "ahk" };
    let path = std::env::temp_dir().join(format!(
        "ahk-binrun-{}-{id}.{ext}",
        std::process::id()
    ));
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&path)
            .map_err(|error| format!("BinRun: cannot stage image: {error}"))?;
        file.write_all(image)
            .map_err(|error| format!("BinRun: cannot write image: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("BinRun: cannot flush image: {error}"))?;
    }
    let mut cmd = if is_pe {
        let mut c = Command::new(&path);
        c.args(arguments);
        c
    } else {
        let mut c = Command::new(host_exe.unwrap_or_default());
        c.arg(&path).args(arguments);
        c
    };
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if hide {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let child = cmd.spawn().map_err(|error| {
        let _ = std::fs::remove_file(&path);
        format!("BinRun: failed to launch image: {error}")
    })?;
    Ok(child.id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_has_the_process_of_the_test() {
        let number = process_exist(None).expect("the machine says the process of the script");
        assert_ne!(number, 0);
        assert!(process_exist(Some("there-is-no-such-process")).expect("the machine says") == 0);
    }

    #[test]
    fn the_name_of_a_process_is_the_name_of_it() {
        let name = process_name(Some("cmd")).expect("the machine says the name");
        // The machine may have no `cmd` running: the answer is then
        // nothing, and the test is about the shape of the answer.
        if let Some(name) = name {
            assert!(name.to_lowercase().contains("cmd"), "{name}");
        }
    }

    #[test]
    fn the_state_of_the_process_of_the_test_is_that_it_is_running() {
        let number = process_exist(None).expect("the machine says the process of the script");
        let state = the_state_of_a_process(number)
            .expect("the machine says the state of the process")
            .expect("the process is there");
        assert!(!state.has_exited);
    }

    #[test]
    fn the_environment_of_the_session_is_read_and_written() {
        let before = env_get("AHK_RS_TEST").expect("the machine reads the environment");
        assert!(before.is_none());
        let written =
            env_set("AHK_RS_TEST", "the text").expect("the machine writes the environment");
        assert_eq!(written, "the text");
        let read = env_get("AHK_RS_TEST").expect("the machine reads the environment");
        assert_eq!(read.as_deref(), Some("the text"));
    }

    /// The action and the params of a target of a `Run` are the ones that the
    /// binaries of the v2 name in the message of a launch that failed.
    ///
    /// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the target
    /// that begins with a quote is the action up to the quote that closes it;
    /// the target that does not is the action up to the end of the first word
    /// that holds a point; a target that holds no such word is the action, and
    /// it has no params.
    #[test]
    fn the_action_and_the_params_of_a_target_are_the_ones_of_the_binaries() {
        for (target, action, params) in [
            ("nothere arg1", "nothere arg1", ""),
            ("nothere", "nothere", ""),
            ("nothere.exe arg1", "nothere.exe", "arg1"),
            (
                "C:\\no such dir\\app.exe arg1",
                "C:\\no such dir\\app.exe",
                "arg1",
            ),
            (
                "\"C:\\no such dir\\app.exe\" arg1",
                "C:\\no such dir\\app.exe",
                "arg1",
            ),
            (
                "Z:\\no-such-program.exe arg1 arg2",
                "Z:\\no-such-program.exe",
                "arg1 arg2",
            ),
        ] {
            assert_eq!(
                the_action_and_the_params_of_a_target(target),
                (action.to_string(), params.to_string()),
                "{target}"
            );
        }
    }

    /// An address is a scheme of two letters or more and a colon, or a name
    /// of a site that begins with `www.`; the letter of a drive is a path and
    /// not an address.
    #[test]
    fn an_address_is_not_the_path_of_a_drive() {
        for address in [
            "http://example.com",
            "https://example.com/a",
            "mailto:someone@example.com",
            "ms-settings:",
            "www.example.com",
        ] {
            assert!(the_target_is_an_address(address), "{address}");
        }
        for path in [
            "C:\\no such dir\\app.exe",
            "Z:\\no-such-program.exe",
            "nothere",
            "no such dir:app.exe",
        ] {
            assert!(!the_target_is_an_address(path), "{path}");
        }
    }

    /// The place of the file of a target is the folder of the work when the
    /// target names no folder of its own and the `Run` names one.
    #[test]
    fn the_place_of_a_file_is_the_folder_of_the_work_when_the_target_names_none() {
        assert_eq!(the_place_of("a.txt", ""), std::path::PathBuf::from("a.txt"));
        assert_eq!(
            the_place_of("a.txt", "C:\\work"),
            std::path::PathBuf::from("C:\\work").join("a.txt")
        );
        assert_eq!(
            the_place_of("C:\\other\\a.txt", "C:\\work"),
            std::path::PathBuf::from("C:\\other\\a.txt")
        );
    }
}
