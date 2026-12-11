//! The data that macOS and FreeBSD share.
//!
//! WHY one file: the two machines have no procfs mounted by default, both
//! read the table of the processes out of `ps`, both put the family of a
//! `sockaddr` in the second byte and both fix `O_NONBLOCK` at `0x4`. The
//! first of those is here, and the other two are declared where they are
//! used (`network.rs` and `sys.rs`) with the two names written out.
//!
//! This is the **whole** of the sharing of the two desktops. Each desktop
//! has its own module -- [`crate::macos`] and [`crate::freebsd`] -- and
//! each one names what it takes from here. The desktops themselves share
//! nothing: a Mac drives CoreGraphics and the Accessibility, and a
//! FreeBSD drives the X11 of `crate::x11`.
//!
//! # How to separate them
//!
//! Nothing here crosses into the other half of the crate, and no other
//! half calls one of these functions by a name that hides the platform.
//! To give each machine its own copy, copy this file into `macos/` and
//! into `freebsd/`, change the `use crate::bsd` of each caller to the path
//! of its own copy, and delete this file. The change is one file and a
//! handful of `use` lines, because the declaration of the choice is not
//! in the code of the table: it is in the `cfg` of the caller.

// The parser of the table is pure: it is compiled on every host so that
// its test runs on every host, and it is dead code where no BSD reads a
// table.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "freebsd")),
    allow(dead_code)
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TheProcess {
    /// The number of the process.
    pub(crate) pid: u32,
    /// The number of the process that started it.
    pub(crate) parent: u32,
    /// The path of the executable, and the name of the process when the
    /// machine has no path to give.
    pub(crate) path: String,
}

#[cfg_attr(
    not(any(target_os = "macos", target_os = "freebsd")),
    allow(dead_code)
)]
impl TheProcess {
    /// The name of the executable: the file name of the path, and the whole
    /// text when the machine gave a name and not a path.
    pub(crate) fn the_name(&self) -> String {
        match self.path.rsplit_once('/') {
            Some((_, leaf)) if !leaf.is_empty() => leaf.to_string(),
            _ => self.path.clone(),
        }
    }
}

// The process that the signal of nought asks about.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

/// Whether a pid is a process that is there.
///
/// The signal of the number nought asks the kernel about the process and
/// sends nothing: the call answers zero for a process that is there, and
/// the error of the rights for the process of another user, which is a
/// process that is there too.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub(crate) fn the_process_is_there(pid: u32) -> bool {
    // `EPERM` is 1 on both of the machines, and the pid nought is every
    // process of the group of the script, and not a process.
    const EPERM: i32 = 1;
    if pid == 0 {
        return false;
    }
    unsafe {
        kill(pid as i32, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(EPERM)
    }
}

/// The table of the processes, read out of `ps`.
///
/// The columns are the pid, the pid of the parent, and the path of the
/// executable. `None` asks for every process; a list asks for those pids.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
fn the_table(pids: Option<&[u32]>) -> Result<Vec<TheProcess>, String> {
    let mut command = std::process::Command::new("ps");
    // `-ww`: the columns are as wide as the paths are long, and a path is
    // never cut at the edge of a terminal.
    //
    // WHY the form of a FreeBSD: the `ps` of a FreeBSD takes one keyword
    // per `-o`, and the list with commas is a header of a column for it.
    // Measured on the FreeBSD of the lab: `ps -ww -o pid=,ppid=,comm= -ax`
    // answers the header `,ppid=,comm=` and a column of pids, and the
    // table of the processes comes out empty -- and a desktop that has no
    // processes says so with the reason, and never answers zero for a
    // question it cannot ask.
    #[cfg(target_os = "freebsd")]
    command.arg("-ww").args(["-o", "pid=", "-o", "ppid=", "-o", "comm="]);
    #[cfg(not(target_os = "freebsd"))]
    command.arg("-ww").args(["-o", "pid=,ppid=,comm="]);
    match pids {
        None => {
            command.arg("-ax");
        }
        Some(pids) => {
            let pids = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            command.arg("-p").arg(pids);
        }
    }
    let output = command
        .output()
        .map_err(|error| format!("the table of the processes cannot be read: ps says {error}"))?;
    // `ps` answers one when none of the pids it was asked for is there, and
    // the table is empty then, and it is not a failure.
    if !output.status.success() && pids.is_none() {
        return Err(format!(
            "the table of the processes cannot be read: ps answered {}",
            output.status.code().unwrap_or(-1)
        ));
    }
    Ok(the_processes_in(&String::from_utf8_lossy(&output.stdout)))
}

/// The first process whose name is the text, without regard to the case.
///
/// WHY the table and not the name of every pid: the name is matched against
/// every process of the machine, and the table of `ps` is one call for all
/// of them; the name of every pid read on its own is a call per process.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub(crate) fn the_pid_of_a_name(name: &str) -> Option<u32> {
    let wanted = name.to_lowercase();
    let table = the_table(None).ok()?;
    table
        .iter()
        .find(|process| process.the_name().to_lowercase() == wanted)
        .map(|process| process.pid)
}

/// The name of the executable of a process.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub(crate) fn the_name_of(pid: u32) -> Option<String> {
    the_table(Some(&[pid])).ok()?.first().map(TheProcess::the_name)
}

/// The full path of the executable of a process.
///
/// WHY the call of the kernel and not the `ps`: the `comm` of the `ps` of
/// the BSDs is the name of the executable, and the contract asks for the
/// path of it.
///
/// WHY the machine of each one: a Mac has the `proc_pidpath` of the C
/// library, and a FreeBSD has the `exe` of its `/proc` -- the mount that
/// the host needs, the same one that the memory of the process needs.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub(crate) fn the_path_of(pid: u32) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        Ok(the_path_of_the_pid_of_a_mac(pid))
    }
    #[cfg(target_os = "freebsd")]
    {
        the_path_of_the_pid_of_a_freebsd(pid)
    }
}

/// The size of the buffer of the path of a program.
///
/// The `MAXPATHLEN` of the BSDs.
#[cfg(target_os = "macos")]
const THE_MAX_PATH: usize = 1024;

/// The path of the program of a process, out of the kernel of a Mac.
///
/// The kernel answers the path of the program of a process that it lets be
/// read, and it refuses the ones of the other users.
#[cfg(target_os = "macos")]
fn the_path_of_the_pid_of_a_mac(pid: u32) -> Option<String> {
    let mut buffer = [0u8; THE_MAX_PATH];
    let written = unsafe {
        crate::macos::ffi::proc_pidpath(
            pid as std::ffi::c_int,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
        )
    };
    if written <= 0 {
        return None;
    }
    let text = String::from_utf8_lossy(&buffer[..(written as usize).min(buffer.len())]);
    let text = text.trim_end_matches('\0').trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// The path of the program of a process, out of the `/proc` of a FreeBSD.
///
/// The link of the `exe` is the path of the file that the process runs,
/// the same way the link of a Linux is.
#[cfg(target_os = "freebsd")]
fn the_path_of_the_pid_of_a_freebsd(pid: u32) -> Result<Option<String>, String> {
    // WHY the check of the mount: the procfs of a FreeBSD is a mount that
    // the host needs, and a machine without it has no path for any process.
    // The answer of a process that is not there is not the answer of a
    // machine that has no `/proc`, and the script has to know the two.
    if !std::path::Path::new("/proc").is_dir() {
        return Err("the path of a program is read through the `/proc` of the machine, and this \
                    machine has no `/proc`."
            .to_string());
    }
    match std::fs::read_link(format!("/proc/{pid}/exe")) {
        Ok(path) => Ok(Some(path.to_string_lossy().into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // The process that was there a moment ago is gone: the answer
            // is the one of a process that is not there.
            Ok(None)
        }
        Err(error) => Err(the_message_of(&error)),
    }
}

/// The message of a failure of the machine, the way the tree says it: the
/// code of the system in front of what it says.
#[cfg(target_os = "freebsd")]
fn the_message_of(error: &std::io::Error) -> String {
    let text = error.to_string();
    let text = text.split(" (os error ").next().unwrap_or(&text);
    match error.raw_os_error() {
        Some(code) => format!("({code}) {text}"),
        None => text.to_string(),
    }
}

/// The pid of the parent of a process.
#[cfg(any(target_os = "macos", target_os = "freebsd"))]
pub(crate) fn the_parent_of(pid: u32) -> Option<u32> {
    the_table(Some(&[pid])).ok()?.first().map(|process| process.parent)
}

/// The processes in the text of `ps`: one per line, with the pid, the pid of
/// the parent, and the path -- and a line that is not of that shape is not a
/// process.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "freebsd")),
    allow(dead_code)
)]
pub(crate) fn the_processes_in(text: &str) -> Vec<TheProcess> {
    let mut processes = Vec::new();
    for line in text.lines() {
        let Some((pid, rest)) = line.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        let Some((parent, path)) = rest.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        let (Ok(pid), Ok(parent)) = (pid.parse::<u32>(), parent.parse::<u32>()) else {
            continue;
        };
        processes.push(TheProcess {
            pid,
            parent,
            path: path.trim().to_string(),
        });
    }
    processes
}

#[cfg(test)]
mod tests {
    use super::{TheProcess, the_processes_in};

    /// The table of `ps` is read line by line: the pid, the parent, and a
    /// path that keeps its spaces; a line of another shape is not a process.
    ///
    /// WHY the test runs on every host: the text is the one `ps` writes on a
    /// Mac and on a FreeBSD, and the reading of it is pinned where neither
    /// of them is.
    #[test]
    fn the_table_of_the_processes_is_read_out_of_the_text_of_ps() {
        let text = "    1     0 /sbin/launchd\n  456   123 /Applications/My App.app/Contents/MacOS/My App\n  \
                        789     1 (a name and not a path)\nnot a process\n  12 abc /bin/ls\n\n";
        let table = the_processes_in(text);
        assert_eq!(table.len(), 3, "{table:?}");
        assert_eq!(
            table[0],
            TheProcess {
                pid: 1,
                parent: 0,
                path: "/sbin/launchd".to_string()
            }
        );
        assert_eq!(table[1].pid, 456);
        assert_eq!(table[1].parent, 123);
        assert_eq!(table[1].path, "/Applications/My App.app/Contents/MacOS/My App");
        assert_eq!(table[2].parent, 1);
        // The name is the file name of the path, and the whole text when the
        // machine gave a name and not a path.
        assert_eq!(table[0].the_name(), "launchd");
        assert_eq!(table[1].the_name(), "My App");
        assert_eq!(table[2].the_name(), "(a name and not a path)");
    }
}
