//! The endpoint of the `Script` messaging of the `ks` dialect.
//!
//! KeySharp v0.0.0.19 lets a script send a message to another running
//! script: each one listens on a local socket named by its PID in a
//! per-user folder, and a connection carries one request and its reply,
//! each a length-prefixed frame (`ahk::script_message` is the codec).
//! This module is the machine's side of it: the listener, the serving of
//! the requests, the discovery of the peers, and the client exchanges.
//!
//! The transport is the local socket of the platform: a Unix-domain
//! socket on the Unix hosts, and a named pipe on Windows, whose DACL
//! grants the current user alone the access -- the same-user boundary
//! KeySharp keeps with the credentials of the peer. The folder is the
//! user's own: a Unix folder that is not private is refused, the way
//! KeySharp refuses one.
//!
//! The identity of a script is its PID with the start ticks of its
//! process: a request carries the ticks it means, and a PID another
//! process reuses is never the target. The ticks are the machine's own
//! counter -- the raw start time of the kernel on Linux, the creation
//! time of the process on Windows -- compared only with themselves.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ahk::desktop::{ScriptMessage, ScriptPeer, ScriptRequestState};
use ahk::script_message as codec;

/// The gap of the accept loop and of the polling reads.
const THE_GAP: Duration = Duration::from_millis(5);
/// The wait of one query of discovery: a live script answers Info at once.
const THE_QUERY_TIMEOUT: Duration = Duration::from_millis(1000);
/// The wait of the frame of a request: a client that sends nothing is
/// dropped after it.
const THE_FRAME_TIMEOUT: Duration = Duration::from_secs(10);

/// The endpoint of one run: the listener and the state it serves.
pub struct Endpoint {
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    listener: Option<std::thread::JoinHandle<()>>,
    pid: u32,
}

impl std::fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Endpoint").field("pid", &self.pid).finish()
    }
}

/// The identity this endpoint answers with.
struct Identity {
    full_path: String,
    ticks: i64,
}

/// A message waiting for the callbacks of the script.
struct Pending {
    id: u64,
    binary: bool,
    payload: Vec<u8>,
    sender_pid: u32,
    sender_ticks: i64,
    sender_path: String,
}

/// The state of one client request, shared with the thread that runs it.
struct RequestSlot {
    state: Mutex<ScriptRequestState>,
    cancel: AtomicBool,
}

struct Shared {
    identity: Mutex<Identity>,
    incoming: Mutex<VecDeque<Pending>>,
    /// The reply channels of the messages waiting for an answer, by the
    /// number of the message: the serving thread waits on its own
    /// receiver, and the answer of the script finds it here.
    replies: Mutex<std::collections::HashMap<u64, mpsc::Sender<Vec<u8>>>>,
    exits: Mutex<Vec<u8>>,
    requests: Mutex<std::collections::HashMap<u64, Arc<RequestSlot>>>,
    next_id: AtomicU64,
}

impl Shared {
    fn new(full_path: &str, ticks: i64) -> Self {
        Shared {
            identity: Mutex::new(Identity {
                full_path: full_path.to_string(),
                ticks,
            }),
            incoming: Mutex::new(VecDeque::new()),
            replies: Mutex::new(std::collections::HashMap::new()),
            exits: Mutex::new(Vec::new()),
            requests: Mutex::new(std::collections::HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }

    fn lock<'a, T>(held: &'a Mutex<T>) -> std::sync::MutexGuard<'a, T> {
        held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

// -- the folder and the identity --------------------------------------------

/// The folder that holds the socket of every running script of this user.
fn the_folder() -> Result<std::path::PathBuf, String> {
    #[cfg(windows)]
    {
        // Windows XP does not set `LOCALAPPDATA`; fall back to `APPDATA` / `TEMP`.
        let local = std::env::var("LOCALAPPDATA")
            .or_else(|_| std::env::var("APPDATA"))
            .or_else(|_| std::env::var("TEMP"))
            .map_err(|_| "the machine has no LOCALAPPDATA of the user".to_string())?;
        Ok(std::path::Path::new(&local).join("ahk").join("Scripts"))
    }
    #[cfg(not(windows))]
    {
        let base = match std::env::var("XDG_RUNTIME_DIR") {
            Ok(dir) if !dir.is_empty() => std::path::PathBuf::from(dir),
            _ => {
                let home = std::env::var("HOME")
                    .map_err(|_| "the machine has no home of the user".to_string())?;
                std::path::Path::new(&home).join(".cache")
            }
        };
        Ok(base.join("ahk-scripts"))
    }
}

/// Make the folder private to this user, and say whether it is.
///
/// KeySharp refuses a folder another user can write: the socket of a
/// script would be reachable by a peer that is not its own. On Windows
/// the folder is in the profile of the user, which other ordinary users
/// cannot write; on the Unix hosts the mode and the owner are checked.
fn ensure_the_folder(folder: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("the folder of the scripts cannot be made: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let meta = std::fs::metadata(folder)
            .map_err(|error| format!("the folder of the scripts cannot be read: {error}"))?;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            // Try to make it private; a folder of another owner cannot be.
            let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
            let meta = std::fs::metadata(folder)
                .map_err(|error| format!("the folder of the scripts cannot be read: {error}"))?;
            if meta.permissions().mode() & 0o077 != 0 {
                return Err("the folder of the scripts is not private to this user".to_string());
            }
        }
        let uid = unsafe { geteuid() };
        if meta.uid() != uid {
            return Err("the folder of the scripts is another user's".to_string());
        }
    }
    Ok(())
}

#[cfg(unix)]
unsafe extern "C" {
    fn geteuid() -> u32;
}

#[cfg(any(
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
unsafe extern "C" {
    fn getpeereid(fd: i32, euid: *mut u32, egid: *mut u32) -> i32;
}

/// Check that the Unix-domain peer on `fd` belongs to the current effective user.
#[cfg(unix)]
fn peer_is_current_user(fd: i32) -> bool {
    let uid = unsafe { geteuid() };
    #[cfg(any(
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ))]
    {
        let mut euid: u32 = 0;
        let mut egid: u32 = 0;
        let ok = unsafe { getpeereid(fd, &mut euid, &mut egid) };
        ok == 0 && euid == uid
    }
    #[cfg(target_os = "linux")]
    {
        // Linux glibc has no `getpeereid`; use `SO_PEERCRED` (`SOL_SOCKET = 1`, `SO_PEERCRED = 17`).
        #[repr(C)]
        struct UCred {
            pid: i32,
            uid: u32,
            gid: u32,
        }
        const SOL_SOCKET: i32 = 1;
        const SO_PEERCRED: i32 = 17;
        unsafe extern "C" {
            fn getsockopt(
                sockfd: i32,
                level: i32,
                optname: i32,
                optval: *mut std::ffi::c_void,
                optlen: *mut u32,
            ) -> i32;
        }
        let mut cred = UCred { pid: 0, uid: 0, gid: 0 };
        let mut len = std::mem::size_of::<UCred>() as u32;
        let ok = unsafe {
            getsockopt(
                fd,
                SOL_SOCKET,
                SO_PEERCRED,
                (&raw mut cred).cast::<std::ffi::c_void>(),
                &raw mut len,
            )
        };
        ok == 0 && len as usize == std::mem::size_of::<UCred>() && cred.uid == uid
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    )))]
    {
        let _ = (fd, uid);
        true
    }
}

/// The PID of this process.
pub fn the_current_pid() -> u32 {
    std::process::id()
}

/// The start ticks of a process: the identity that pins the original one.
pub fn the_start_ticks(pid: u32) -> Result<i64, String> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .map_err(|_| format!("the machine does not know the process {pid}"))?;
        // The fields after the command name, which may hold spaces and
        // parentheses: the last ')' ends it. The start time is the 22nd
        // field of the whole, the 20th after the name.
        let rest = stat
            .rsplit(')')
            .next()
            .ok_or_else(|| format!("the stat of the process {pid} is not whole"))?;
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let ticks = fields
            .get(19)
            .ok_or_else(|| format!("the stat of the process {pid} is too short"))?
            .parse::<i64>()
            .map_err(|_| format!("the start time of the process {pid} is not a number"))?;
        Ok(ticks)
    }
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_int, c_void};
        let mut info: crate::macos::ffi::ProcBsdInfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<crate::macos::ffi::ProcBsdInfo>() as c_int;
        let written = unsafe {
            crate::macos::ffi::proc_pidinfo(
                pid as c_int,
                crate::macos::ffi::PROC_PIDTBSDINFO,
                0,
                (&raw mut info).cast::<c_void>(),
                size,
            )
        };
        if written < size {
            return Err(format!("the machine does not know the process {pid}"));
        }
        let ticks = (info.pbi_start_tvsec as i64)
            .saturating_mul(1_000_000)
            .saturating_add(info.pbi_start_tvusec as i64);
        if ticks <= 0 {
            return Err(format!("the machine cannot say when the process {pid} started"));
        }
        Ok(ticks)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        unsafe {
            // Try Vista+ `PROCESS_QUERY_LIMITED_INFORMATION` first; fall back to
            // `PROCESS_QUERY_INFORMATION` on Windows XP where `0x1000` is rejected.
            let mut process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                process = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
            }
            if process.is_null() {
                return Err(format!("the machine does not know the process {pid}"));
            }
            let mut creation: FILETIME = std::mem::zeroed();
            let mut exit: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            let ok = crate::windows::dyn_api::get_process_times(
                process,
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            );
            CloseHandle(process);
            if ok == 0 {
                return Err(format!("the machine cannot say when the process {pid} started"));
            }
            Ok(((creation.dwHighDateTime as i64) << 32) | creation.dwLowDateTime as i64)
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = pid;
        Err("this platform cannot say when a process started".to_string())
    }
}

// -- the transport -----------------------------------------------------------

#[cfg(unix)]
mod transport {
    use super::*;
    use std::os::unix::net::{UnixListener, UnixStream};

    pub fn socket_path(pid: u32) -> Result<std::path::PathBuf, String> {
        Ok(the_folder()?.join(pid.to_string()))
    }

    pub struct Listener {
        inner: UnixListener,
        path: std::path::PathBuf,
    }

    pub fn listen(pid: u32) -> Result<Listener, String> {
        let folder = the_folder()?;
        ensure_the_folder(&folder)?;
        let path = folder.join(pid.to_string());
        // A socket left by an earlier process with this PID.
        let _ = std::fs::remove_file(&path);
        let inner = UnixListener::bind(&path)
            .map_err(|error| format!("the socket of the script cannot be made: {error}"))?;
        inner
            .set_nonblocking(true)
            .map_err(|error| format!("the socket of the script cannot listen: {error}"))?;
        Ok(Listener { inner, path })
    }

    impl Listener {
        /// Wait for one connection, watching the stop flag.
        pub fn accept(&self, stop: &AtomicBool) -> Option<Connection> {
            loop {
                if stop.load(Ordering::Acquire) {
                    return None;
                }
                match self.inner.accept() {
                    Ok((stream, _)) => {
                        // Only a peer of this user: the credentials of the
                        // socket say who connected.
                        use std::os::unix::io::AsRawFd;
                        if !peer_is_current_user(stream.as_raw_fd()) {
                            continue;
                        }
                        let _ = stream.set_nonblocking(false);
                        return Some(Connection { stream });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(THE_GAP);
                    }
                    Err(_) => return None,
                }
            }
        }

        pub fn remove(&self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    pub struct Connection {
        stream: UnixStream,
    }

    pub fn connect(pid: u32) -> Result<Connection, String> {
        let path = socket_path(pid)?;
        let stream = UnixStream::connect(&path)
            .map_err(|error| format!("the script of the PID {pid} is not reachable: {error}"))?;
        Ok(Connection { stream })
    }

    impl Connection {
        pub fn read_frame(&mut self, timeout: Duration) -> Result<Vec<u8>, String> {
            self.stream
                .set_read_timeout(Some(timeout))
                .map_err(|error| format!("the socket cannot wait: {error}"))?;
            let mut header = [0u8; 4];
            read_exact(&mut self.stream, &mut header)?;
            let length = i32::from_le_bytes(header) as usize;
            if length > codec::MAX_PAYLOAD + (1 << 17) {
                return Err("the frame is too large".to_string());
            }
            let mut body = vec![0u8; length];
            read_exact(&mut self.stream, &mut body)?;
            Ok(body)
        }

        pub fn write_frame(&mut self, body: &[u8]) -> Result<(), String> {
            let frame = codec::frame(body);
            use std::io::Write;
            self.stream
                .write_all(&frame)
                .map_err(|error| format!("the socket cannot write: {error}"))
        }
    }

    fn read_exact(stream: &mut UnixStream, buf: &mut [u8]) -> Result<(), String> {
        use std::io::Read;
        stream
            .read_exact(buf)
            .map_err(|error| format!("the socket cannot read: {error}"))
    }
}

#[cfg(windows)]
mod transport {
    use super::*;
    use std::sync::atomic::AtomicPtr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::{
        AddAccessAllowedAce, GetTokenInformation, InitializeAcl, InitializeSecurityDescriptor,
        SetSecurityDescriptorDacl, TokenUser, ACL, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
        TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PeekNamedPipe,
        SetNamedPipeHandleState, PIPE_NOWAIT, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
        PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// The error codes of the pipes the accept and the reads tell apart.
    const ERROR_PIPE_CONNECTED: u32 = 535;
    const ERROR_PIPE_LISTENING: u32 = 536;
    const ERROR_PIPE_BUSY: u32 = 231;
    const ERROR_NO_DATA: u32 = 232;

    /// The name of the pipe of a PID.
    fn pipe_name(pid: u32) -> Vec<u16> {
        let name = format!("\\\\.\\pipe\\ahk-script-{pid}");
        name.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The record file of a PID in the folder: the discovery enumerates
    /// the folder, and the pipe itself is named by the PID.
    pub fn socket_path(pid: u32) -> Result<std::path::PathBuf, String> {
        Ok(the_folder()?.join(pid.to_string()))
    }

    /// The security attributes that grant the current user alone the
    /// access to the pipe: another user's connect is refused by the
    /// machine, and a lower integrity cannot write to a medium one.
    ///
    /// The two buffers are returned with the attributes: the descriptor
    /// and the ACL must live while the pipe is made.
    fn the_security_of_the_user() -> Result<(SECURITY_ATTRIBUTES, Vec<u8>, Vec<u8>), String> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return Err("the token of the user cannot be opened".to_string());
            }
            let mut needed: u32 = 0;
            GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut needed);
            let mut buffer = vec![0u8; needed as usize];
            let ok = GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr() as *mut _,
                needed,
                &mut needed,
            );
            CloseHandle(token);
            if ok == 0 {
                return Err("the user of the token cannot be read".to_string());
            }
            let user = &*(buffer.as_ptr() as *const TOKEN_USER);
            let sid = user.User.Sid;

            let mut acl_buffer = vec![0u8; 512];
            let acl = acl_buffer.as_mut_ptr() as *mut ACL;
            if InitializeAcl(acl, acl_buffer.len() as u32, 2) == 0 {
                return Err("the ACL of the pipe cannot be made".to_string());
            }
            if AddAccessAllowedAce(acl, 2, GENERIC_ALL, sid) == 0 {
                return Err("the access of the user cannot be granted".to_string());
            }
            let mut sd_buffer = vec![0u8; 128];
            let sd = sd_buffer.as_mut_ptr() as *mut SECURITY_DESCRIPTOR;
            if InitializeSecurityDescriptor(sd as *mut _, 1) == 0 {
                return Err("the security descriptor cannot be made".to_string());
            }
            if SetSecurityDescriptorDacl(sd as *mut _, 1, acl, 0) == 0 {
                return Err("the DACL cannot be set".to_string());
            }
            let attributes = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd as *mut _,
                bInheritHandle: 0,
            };
            Ok((attributes, acl_buffer, sd_buffer))
        }
    }

    /// Make one instance of the pipe of a PID.
    fn make_instance(pid: u32) -> Result<HANDLE, String> {
        let (attributes, _acl, _sd) = the_security_of_the_user()?;
        let name = pipe_name(pid);
        let handle = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                &attributes,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err("the pipe of the script cannot be made".to_string());
        }
        Ok(handle)
    }

    pub struct Listener {
        /// The instance the accept loop serves with: it is handed to a
        /// connection on an accept, and a new one takes its place. The
        /// accept loop is the only writer; the stop reads it after the
        /// loop is over.
        handle: AtomicPtr<std::ffi::c_void>,
        pid: u32,
        record: std::path::PathBuf,
    }

    pub fn listen(pid: u32) -> Result<Listener, String> {
        let folder = the_folder()?;
        ensure_the_folder(&folder)?;
        let record = folder.join(pid.to_string());
        let ticks = the_start_ticks(pid).unwrap_or(0);
        let _ = std::fs::write(&record, ticks.to_string());
        let handle = make_instance(pid)?;
        Ok(Listener {
            handle: AtomicPtr::new(handle),
            pid,
            record,
        })
    }

    impl Listener {
        /// Wait for one connection, watching the stop flag.
        ///
        /// The pipe is set to the non-wait mode for the accept: the
        /// ConnectNamedPipe of a non-wait pipe answers at once, and the
        /// loop watches the stop flag between the tries.
        pub fn accept(&self, stop: &AtomicBool) -> Option<Connection> {
            loop {
                if stop.load(Ordering::Acquire) {
                    return None;
                }
                let handle = self.handle.load(Ordering::Acquire);
                unsafe {
                    let mode: u32 = PIPE_READMODE_BYTE | PIPE_NOWAIT;
                    SetNamedPipeHandleState(
                        handle,
                        &mode,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    );
                    let ok = ConnectNamedPipe(handle, std::ptr::null_mut());
                    let error = windows_sys::Win32::Foundation::GetLastError();
                    if ok != 0 || error == ERROR_PIPE_CONNECTED {
                        // A client is there: hand the instance to the
                        // connection and make another one for the next.
                        let next = match make_instance(self.pid) {
                            Ok(next) => next,
                            Err(_) => {
                                CloseHandle(handle);
                                return None;
                            }
                        };
                        self.handle.store(next, Ordering::Release);
                        return Some(Connection { handle });
                    }
                    if error == ERROR_PIPE_BUSY || error == ERROR_PIPE_LISTENING {
                        std::thread::sleep(THE_GAP);
                        continue;
                    }
                    // Another error: the pipe is broken.
                    return None;
                }
            }
        }

        pub fn remove(&self) {
            let handle = self.handle.load(Ordering::Acquire);
            unsafe {
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
            let _ = std::fs::remove_file(&self.record);
        }
    }

    pub struct Connection {
        handle: HANDLE,
    }

    // The handle is a pipe of the machine, moved to the thread that
    // serves it; the windows of the machine are not shared between the
    // threads at once.
    unsafe impl Send for Connection {}

    pub fn connect(pid: u32) -> Result<Connection, String> {
        let name = pipe_name(pid);
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!("the script of the PID {pid} is not reachable"));
        }
        Ok(Connection { handle })
    }

    impl Connection {
        pub fn read_frame(&mut self, timeout: Duration) -> Result<Vec<u8>, String> {
            let mut header = [0u8; 4];
            self.read_exact(&mut header, timeout)?;
            let length = i32::from_le_bytes(header) as usize;
            if length > codec::MAX_PAYLOAD + (1 << 17) {
                return Err("the frame is too large".to_string());
            }
            let mut body = vec![0u8; length];
            self.read_exact(&mut body, timeout)?;
            Ok(body)
        }

        pub fn write_frame(&mut self, body: &[u8]) -> Result<(), String> {
            let frame = codec::frame(body);
            let deadline = Instant::now() + THE_FRAME_TIMEOUT;
            let mut at = 0usize;
            while at < frame.len() {
                let mut written: u32 = 0;
                let ok = unsafe {
                    WriteFile(
                        self.handle,
                        frame[at..].as_ptr(),
                        (frame.len() - at) as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
                if ok != 0 && written > 0 {
                    at += written as usize;
                    continue;
                }
                let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
                if error == ERROR_NO_DATA && Instant::now() < deadline {
                    std::thread::sleep(THE_GAP);
                    continue;
                }
                return Err("the pipe cannot write".to_string());
            }
            Ok(())
        }

        fn read_exact(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), String> {
            // The read watches a deadline without changing the mode of the
            // handle: PeekNamedPipe says how many bytes are there, and the
            // ReadFile takes only what is there, so it never blocks. A
            // server that sends nothing does not hold the client for ever.
            let deadline = Instant::now() + timeout;
            let mut at = 0usize;
            while at < buf.len() {
                let mut available: u32 = 0;
                let peeked = unsafe {
                    PeekNamedPipe(
                        self.handle,
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                        &mut available,
                        std::ptr::null_mut(),
                    )
                };
                if peeked == 0 {
                    return Err("the pipe was closed".to_string());
                }
                if available == 0 {
                    if Instant::now() >= deadline {
                        return Err("the pipe did not answer in time".to_string());
                    }
                    std::thread::sleep(THE_GAP);
                    continue;
                }
                let want = (available as usize).min(buf.len() - at) as u32;
                let mut read: u32 = 0;
                let ok = unsafe {
                    ReadFile(
                        self.handle,
                        buf[at..].as_mut_ptr(),
                        want,
                        &mut read,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 {
                    return Err("the pipe cannot read".to_string());
                }
                at += read as usize;
            }
            Ok(())
        }
    }

    impl Drop for Connection {
        fn drop(&mut self) {
            // Close the handle alone: the DisconnectNamedPipe of a server
            // throws away the bytes the client has not read yet, and the
            // reply would be lost. With the handle closed, the client
            // reads what is in the buffer and then sees the pipe broken.
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod transport {
    use super::*;

    pub fn socket_path(_pid: u32) -> Result<std::path::PathBuf, String> {
        Err("this platform has no local socket of the scripts".to_string())
    }

    pub struct Listener;

    pub fn listen(_pid: u32) -> Result<Listener, String> {
        Err("this platform cannot listen for the messages of a script".to_string())
    }

    impl Listener {
        pub fn accept(&self, _stop: &AtomicBool) -> Option<Connection> {
            None
        }
        pub fn remove(&self) {}
    }

    pub struct Connection;

    pub fn connect(_pid: u32) -> Result<Connection, String> {
        Err("this platform cannot reach a script".to_string())
    }

    impl Connection {
        pub fn read_frame(&mut self, _timeout: Duration) -> Result<Vec<u8>, String> {
            Err("this platform has no local socket of the scripts".to_string())
        }
        pub fn write_frame(&mut self, _body: &[u8]) -> Result<(), String> {
            Err("this platform has no local socket of the scripts".to_string())
        }
    }
}

// -- the endpoint ------------------------------------------------------------

impl Endpoint {
    /// Start listening as this script.
    pub fn start(full_path: &str) -> Result<Endpoint, String> {
        let pid = the_current_pid();
        let ticks = the_start_ticks(pid)?;
        if ticks <= 0 {
            return Err("the machine cannot say when this process started".to_string());
        }
        let listener = transport::listen(pid)?;
        let shared = Arc::new(Shared::new(full_path, ticks));
        let stop = Arc::new(AtomicBool::new(false));
        let serving = Arc::clone(&shared);
        let stopping = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name("ahk-script-endpoint".to_string())
            .spawn(move || {
                while let Some(connection) = listener.accept(&stopping) {
                    let shared = Arc::clone(&serving);
                    let stop = Arc::clone(&stopping);
                    let _ = std::thread::Builder::new()
                        .name("ahk-script-peer".to_string())
                        .spawn(move || serve(connection, shared, stop));
                }
                listener.remove();
            })
            .map_err(|error| format!("the thread of the endpoint cannot start: {error}"))?;
        Ok(Endpoint {
            shared,
            stop,
            listener: Some(handle),
            pid,
        })
    }

    /// Stop listening and take the socket away.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Wake the accept loop with a connection of our own.
        if let Ok(path) = transport::socket_path(self.pid) {
            #[cfg(unix)]
            {
                let _ = std::os::unix::net::UnixStream::connect(&path);
            }
            #[cfg(windows)]
            {
                let _ = path;
                // The wake goes through the pipe name of the PID.
                let name = format!("\\\\.\\pipe\\ahk-script-{}", self.pid);
                let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
                    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING};
                    let handle = CreateFileW(
                        wide.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        0,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        0,
                        std::ptr::null_mut(),
                    );
                    if handle != INVALID_HANDLE_VALUE {
                        CloseHandle(handle);
                    }
                }
            }
        }
        if let Some(handle) = self.listener.take() {
            let _ = handle.join();
        }
        // The messages no script will answer: drop the reply channels, so
        // the serving threads close their connections.
        Shared::lock(&self.shared.incoming).clear();
        Shared::lock(&self.shared.replies).clear();
    }

    /// The messages waiting for the callbacks of the script.
    pub fn take_messages(&self) -> Vec<ScriptMessage> {
        let mut incoming = Shared::lock(&self.shared.incoming);
        incoming
            .drain(..)
            .map(|pending| ScriptMessage {
                id: pending.id,
                binary: pending.binary,
                payload: pending.payload,
                sender_pid: pending.sender_pid,
                sender_ticks: pending.sender_ticks,
                sender_path: pending.sender_path,
            })
            .collect()
    }

    /// Answer a message. The reply channel is kept by the serving thread
    /// until the answer is written; a message that is gone is dropped.
    pub fn reply(&self, id: u64, frame: Vec<u8>) {
        // The reply channels are kept apart from the queue: the serving
        // thread waits on its own receiver, and the answer finds it by
        // the number of the message.
        let sender = Shared::lock(&self.shared.replies).remove(&id);
        if let Some(sender) = sender {
            let _ = sender.send(frame);
        }
    }

    /// The reasons of the exit requests waiting for the script.
    pub fn take_exits(&self) -> Vec<u8> {
        std::mem::take(&mut *Shared::lock(&self.shared.exits))
    }

    /// Begin one request to another script.
    pub fn begin_request(
        &self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        if pid == 0 || expected_ticks <= 0 {
            return Err(format!("the script (PID {pid}) is not running"));
        }
        let handle = self.shared.next_id.fetch_add(1, Ordering::AcqRel);
        let slot = Arc::new(RequestSlot {
            state: Mutex::new(ScriptRequestState::Pending),
            cancel: AtomicBool::new(false),
        });
        Shared::lock(&self.shared.requests).insert(handle, Arc::clone(&slot));
        let _ = std::thread::Builder::new()
            .name("ahk-script-request".to_string())
            .spawn(move || {
                let outcome = exchange(pid, expected_ticks, &frame, timeout_ms, &slot.cancel);
                *Shared::lock(&slot.state) = outcome;
            })
            .map_err(|error| format!("the thread of the request cannot start: {error}"))?;
        Ok(handle)
    }

    /// The state of a request.
    pub fn poll_request(&self, handle: u64) -> ScriptRequestState {
        let slot = Shared::lock(&self.shared.requests).get(&handle).cloned();
        match slot {
            Some(slot) => Shared::lock(&slot.state).clone(),
            None => ScriptRequestState::Failed("the request is not one of this run".to_string()),
        }
    }

    /// Give up on a request.
    pub fn cancel_request(&self, handle: u64) {
        let slot = Shared::lock(&self.shared.requests).get(&handle).cloned();
        if let Some(slot) = slot {
            slot.cancel.store(true, Ordering::Release);
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Serve one connection: read the request, answer it, write the reply.
fn serve(mut connection: transport::Connection, shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    let request = match connection.read_frame(THE_FRAME_TIMEOUT) {
        Ok(request) => request,
        Err(_) => return,
    };
    if request.len() < 2 || request[0] != codec::VERSION {
        return;
    }
    let identity = Shared::lock(&shared.identity);
    let full_path = identity.full_path.clone();
    let ticks = identity.ticks;
    drop(identity);
    // A request that is not Info carries the identity of the process it
    // means: a PID another process reuses is never the target.
    if request[1] != codec::INFO {
        match codec::expected_ticks_of(&request) {
            Some(meant) if meant == ticks && ticks > 0 => {}
            _ => return,
        }
    }
    match request[1] {
        codec::INFO => {
            let reply = codec::info_reply(&full_path, ticks, &full_path);
            let _ = connection.write_frame(&reply);
        }
        codec::EXIT => {
            if request.len() == 15 {
                let reason = request[10];
                // The tree serves the Close of a Script.Exit; the answer
                // is the acceptance, and the script ends itself with the
                // reason when its pump takes it.
                if reason == codec::EXIT_REASON_CLOSE {
                    Shared::lock(&shared.exits).push(reason);
                    let _ = connection.write_frame(&[codec::ACCEPTED]);
                } else {
                    let _ = connection.write_frame(&[codec::EMPTY]);
                }
            }
        }
        codec::TEXT | codec::BINARY => {
            let Some(message) = codec::decode_message(&request) else {
                return;
            };
            let (sender, receiver) = mpsc::channel();
            let id = shared.next_id.fetch_add(1, Ordering::AcqRel);
            Shared::lock(&shared.replies).insert(id, sender);
            Shared::lock(&shared.incoming).push_back(Pending {
                id,
                binary: message.binary,
                payload: message.payload,
                sender_pid: message.sender_pid,
                sender_ticks: message.sender_ticks,
                sender_path: message.sender_path,
            });
            // The script answers when its pump runs; a run that ends
            // drops the channel, and the connection closes.
            let reply = loop {
                match receiver.recv_timeout(THE_GAP) {
                    Ok(reply) => break reply,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            };
            let _ = connection.write_frame(&reply);
        }
        _ => {}
    }
}

/// One client exchange, with the retry of the startup and the identity
/// check of KeySharp: a connection refused is tried again while the
/// original process lives, and the timeout is watched between the tries.
fn exchange(
    pid: u32,
    expected_ticks: i64,
    frame: &[u8],
    timeout_ms: u64,
    cancel: &AtomicBool,
) -> ScriptRequestState {
    let started = Instant::now();
    let mut delay = Duration::from_millis(10);
    loop {
        if cancel.load(Ordering::Acquire) {
            return ScriptRequestState::Failed("the request was given up".to_string());
        }
        match transport::connect(pid) {
            Ok(mut connection) => {
                if connection.write_frame(frame).is_err() {
                    return ScriptRequestState::TargetGone;
                }
                // A Post waits while the original process lives: the read
                // is given a long watch, and a receiver that ends breaks
                // the connection. A Send watches its own timeout.
                let left = if timeout_ms == 0 {
                    Duration::from_secs(3600)
                } else {
                    Duration::from_millis(timeout_ms)
                        .checked_sub(started.elapsed())
                        .unwrap_or(Duration::ZERO)
                };
                match connection.read_frame(left) {
                    Ok(reply) => return ScriptRequestState::Answered(reply),
                    Err(_) => {
                        if timeout_ms > 0 && started.elapsed() >= Duration::from_millis(timeout_ms) {
                            return ScriptRequestState::TimedOut;
                        }
                        return ScriptRequestState::TargetGone;
                    }
                }
            }
            Err(_) => {
                // The child has not bound its socket yet, or the process
                // is gone: the identity tells the two apart.
                match the_start_ticks(pid) {
                    Ok(ticks) if ticks == expected_ticks => {}
                    _ => return ScriptRequestState::TargetGone,
                }
                if timeout_ms > 0 && started.elapsed() >= Duration::from_millis(timeout_ms) {
                    return ScriptRequestState::TimedOut;
                }
                std::thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(100));
            }
        }
    }
}

// -- the answers of a desktop that keeps an endpoint -----------------------
//
// The three desktops of the box keep an `Option<Endpoint>` and answer the
// messaging of the `Processes` trait through these: the body is written
// once, and a desktop that has no endpoint refuses with the reason.

/// Start listening, once.
pub fn start(endpoint: &mut Option<Endpoint>, full_path: &str) -> Result<(), String> {
    if endpoint.is_none() {
        *endpoint = Some(Endpoint::start(full_path)?);
    }
    Ok(())
}

/// Stop listening and take the socket away.
pub fn stop(endpoint: &mut Option<Endpoint>) {
    if let Some(mut held) = endpoint.take() {
        held.stop();
    }
}

/// The messages waiting for the callbacks of the script.
pub fn messages(endpoint: &Option<Endpoint>) -> Vec<ScriptMessage> {
    match endpoint {
        Some(held) => held.take_messages(),
        None => Vec::new(),
    }
}

/// Answer a message.
pub fn reply(endpoint: &Option<Endpoint>, id: u64, frame: Vec<u8>) {
    if let Some(held) = endpoint {
        held.reply(id, frame);
    }
}

/// The reasons of the exit requests waiting for the script.
pub fn exits(endpoint: &Option<Endpoint>) -> Vec<u8> {
    match endpoint {
        Some(held) => held.take_exits(),
        None => Vec::new(),
    }
}

/// Begin one request to another script.
pub fn begin(
    endpoint: &Option<Endpoint>,
    pid: u32,
    expected_ticks: i64,
    frame: Vec<u8>,
    timeout_ms: u64,
) -> Result<u64, String> {
    match endpoint {
        Some(held) => held.begin_request(pid, expected_ticks, frame, timeout_ms),
        None => Err("this run is not listening for the messages of a script".to_string()),
    }
}

/// The state of a request.
pub fn poll(endpoint: &Option<Endpoint>, handle: u64) -> ScriptRequestState {
    match endpoint {
        Some(held) => held.poll_request(handle),
        None => ScriptRequestState::Failed("this run is not listening for the messages of a script".to_string()),
    }
}

/// Give up on a request.
pub fn cancel(endpoint: &Option<Endpoint>, handle: u64) {
    if let Some(held) = endpoint {
        held.cancel_request(handle);
    }
}

/// The scripts answering now, oldest first.
pub fn running_scripts() -> Result<Vec<ScriptPeer>, String> {
    let folder = the_folder()?;
    let entries = match std::fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(_) => return Ok(Vec::new()),
    };
    let mut peers = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|text| text.parse::<u32>().ok()) else {
            continue;
        };
        if pid == 0 {
            continue;
        }
        if let Some(peer) = query_peer(pid) {
            peers.push(peer);
        }
        // A record no script answers is left as it is: a peer the account
        // may not query is alive, not dead, and the tree does not take a
        // socket away on a question it was not allowed to ask. Each script
        // takes its own record away when it stops; a reused PID overwrites
        // the record of the one before it.
    }
    peers.sort_by_key(|peer| peer.start_ticks);
    Ok(peers)
}

/// The identity of the script answering at a PID.
pub fn query_peer(pid: u32) -> Option<ScriptPeer> {
    let mut connection = transport::connect(pid).ok()?;
    connection.write_frame(&codec::info_request()).ok()?;
    let reply = connection.read_frame(THE_QUERY_TIMEOUT).ok()?;
    let (full_path, ticks, script_path) = codec::decode_info(&reply)?;
    Some(ScriptPeer {
        pid,
        full_path,
        start_ticks: ticks,
        script_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The endpoint is named by the PID of the process: two tests of this
    /// process cannot listen at once, and the lock keeps them apart.
    static THE_ENDPOINT_OF_A_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn the_endpoint_of_a_test() -> std::sync::MutexGuard<'static, ()> {
        THE_ENDPOINT_OF_A_TEST
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn an_endpoint_answers_its_identity() {
        let _turn = the_endpoint_of_a_test();
        let mut endpoint = Endpoint::start("C:\\test.ahk").expect("starts");
        let pid = the_current_pid();
        let peer = query_peer(pid).expect("answers");
        assert_eq!(peer.pid, pid);
        assert_eq!(peer.full_path, "C:\\test.ahk");
        assert!(peer.start_ticks > 0);
        endpoint.stop();
    }

    #[test]
    fn the_running_scripts_include_this_one() {
        let _turn = the_endpoint_of_a_test();
        let mut endpoint = Endpoint::start("C:\\test.ahk").expect("starts");
        let peers = running_scripts().expect("lists");
        assert!(
            peers.iter().any(|peer| peer.pid == the_current_pid()),
            "the running scripts do not include this one: {peers:?}"
        );
        endpoint.stop();
    }
}
