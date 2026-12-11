//! The raven: the Windows of a box that has none.
//!
//! The `DllCall` of v2 calls a function of a library. On the box the
//! library is a `.so`, and the call is made by the trampoline of
//! `native.rs`. When the library is one of Windows, the box has no
//! Windows of its own -- and the **raven** is the one that answers: a
//! program that emulates a Windows process on Linux.
//!
//! The raven runs a guest program, the **helper**, and the helper does
//! the call inside the Windows of the raven: it loads the library and
//! calls the function. The tree talks to the helper over its standard
//! input, one line per call, and the lines are tab separated, with
//! every value in hexadecimal.
//!
//! The helper is the other half of the protocol: it is
//! `crates/ahk-box/helper/helper.c`, and the two halves were proved
//! together on the box.
//!
//! There are two helpers: one of the sixty-four bits and one of the
//! thirty-two. The raven runs a guest of the width of the program it is
//! given, and a library of thirty-two bits is only called by a guest of
//! thirty-two bits. The guest of the sixty-four bits is asked first,
//! and the guest of the thirty-two bits is asked when the first does
//! not have the library.
//!
//! Two things the box says out loud:
//!
//! * The stderr of the raven goes nowhere. The reason of a failure
//!   comes back in the protocol, and a pipe that nobody reads fills up
//!   and stops the raven.
//! * The raven is started with the first library of Windows that is
//!   asked for, and it lives until the desktop is dropped: a program of
//!   its own is not cheap to start.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use ahk::dll::{
    NativeArg, NativeCall, NativeFailure, NativeFailureKind, NativeResult, NativeType, NativeValue,
};

/// The life of the guest, in milliseconds.
///
/// The helper lives as long as the script needs it, and the raven ends
/// a guest that runs for longer than this.
const TIMEOUT_MS: &str = "86400000";

/// The time the process is given to end by itself, in tenths of a second.
const FAREWELL: u32 = 20;

// -- the paths ----------------------------------------------------------------

/// The paths of the raven and of the guests that it runs.
#[derive(Debug)]
pub struct Paths {
    /// The program of the raven.
    pub program: PathBuf,
    /// The guest of the sixty-four bits.
    pub helper: PathBuf,
    /// The guest of the thirty-two bits, when the box has one.
    pub helper32: Option<PathBuf>,
}

impl Paths {
    /// The paths of the box, read out of the environment.
    ///
    /// `AHK_RAVEN` is the program of the raven and `AHK_RAVEN_HELPER`
    /// is the guest of the sixty-four bits. `AHK_RAVEN_HELPER32` is the
    /// guest of the thirty-two bits, and the box may not have one: the
    /// libraries of thirty-two bits are then not called. A box that has
    /// not the raven and the guest of the sixty-four bits has no raven.
    pub fn from_environment() -> Option<Paths> {
        Some(Paths {
            program: read("AHK_RAVEN")?,
            helper: read("AHK_RAVEN_HELPER")?,
            helper32: read("AHK_RAVEN_HELPER32"),
        })
    }

    /// Discover the Windows guest runner: explicit `AHK_RAVEN` first (raven
    /// or wine), falling back automatically to `wine` on `PATH` when `helper.exe`
    /// is present beside the binary, in the workspace, or in `~/.local/share/ahk`.
    pub fn discover() -> Option<Paths> {
        if let Some(paths) = Self::from_environment() {
            return Some(paths);
        }
        let helper = read("AHK_RAVEN_HELPER").or_else(|| find_helper("helper.exe"))?;
        let helper32 = read("AHK_RAVEN_HELPER32").or_else(|| {
            helper
                .parent()
                .map(|dir| dir.join("helper32.exe"))
                .filter(|p| p.is_file())
        });
        let program = read("AHK_RAVEN").or_else(find_wine)?;
        Some(Paths {
            program,
            helper,
            helper32,
        })
    }
}

/// Whether `program` should be launched with Wine's command-line interface
/// rather than raven's `--run-process` flags.
pub fn is_wine_program(program: &Path) -> bool {
    if std::env::var("AHK_RAVEN_BACKEND")
        .ok()
        .is_some_and(|v| v.eq_ignore_ascii_case("wine"))
    {
        return true;
    }
    program
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| stem.eq_ignore_ascii_case("wine") || stem.eq_ignore_ascii_case("wine64"))
}

fn find_helper(filename: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent() {
            for candidate in [dir.join("helper").join(filename), dir.join(filename)] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("helper")
        .join(filename);
    if manifest.is_file() {
        return Some(manifest);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home)
            .join(".local/share/ahk")
            .join(filename);
        if local.is_file() {
            return Some(local);
        }
    }
    None
}

fn find_wine() -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in ["wine", "wine64"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// The reason of a library that is not there.
///
/// It is the message of v2.0.19, and the raven says it in the two
/// guests: the library of thirty-two bits is not in the folder of the
/// guest of the sixty-four bits.
const NOT_THERE: &str = "Failed to load DLL.";

/// The reason of a function that is not in the library.
///
/// It is the message of v2.0.19, and the guest says it when the library is
/// there and the function is not.
const NO_FUNCTION: &str = "Call to nonexistent function.";

/// The path of a variable of the environment.
///
/// A variable that is empty is a variable that is not there: the box
/// sets it, and it sets it whole.
fn read(name: &str) -> Option<PathBuf> {
    let value = std::env::var_os(name)?;
    if value.is_empty() {
        return None;
    }
    Some(PathBuf::from(value))
}

// -- the transport ------------------------------------------------------------

/// Where the request of a call goes, and where the answer comes from.
///
/// The pipes of the guest are the real thing; the cases of the tree use
/// a transport of their own, so that the way the two guests are asked
/// can be proved without a raven.
trait Transport: std::fmt::Debug {
    /// The answer of the guest to a request of the protocol.
    fn ask(&mut self, request: &str) -> Result<String, String>;
    /// The guest is told that there is nothing more to come.
    fn close(&mut self) {}
}

/// The pipes of a guest: the input it reads and the output it writes.
#[derive(Debug)]
struct Pipes {
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

/// How many lines the guest may write before the answer of a request.
///
/// Measured on the box: the `NetGroupGetUsers` of the corpus made a line
/// `WineDbg attached to pid 03c0` arrive on the channel of the answers of
/// the guest, and the transport took it for the answer of the request. A
/// guest that crashes writes the dump of the crash -- 117 lines, measured
/// with the `NetGroupAdd` of the box -- and then it ends.
const THE_LINES_BEFORE_THE_ANSWER: usize = 1024;

/// The line of the answer of the guest, out of what it writes.
///
/// An answer is a line that starts with `ok` and a tab, or with `error` and
/// a tab. The lines that are not answers -- the ones of the debugger of
/// Wine, and the lines of the dump of a crash -- are read on from, and the
/// first of them that is not a line of the debugger is the reason of the
/// call when no answer comes: the guest that crashes writes its dump and
/// ends, and the call is refused with the reason of the crash and with the
/// end of the guest. A guest that answers after a line that is not an
/// answer wrote a line that is not an answer: that line is the answer of the
/// call, and it is not swallowed.
fn the_answer_of_the_lines<R: BufRead>(output: &mut R) -> Result<String, String> {
    let mut reason: Option<String> = None;
    for _ in 0..THE_LINES_BEFORE_THE_ANSWER {
        let mut reply = String::new();
        let read = output
            .read_line(&mut reply)
            .map_err(|error| format!("the guest did not answer: {error}"))?;
        if read == 0 {
            return Err(match reason {
                Some(reason) => format!("the guest ended: {reason}"),
                None => "the guest ended".to_string(),
            });
        }
        let reply = reply.trim_end_matches(['\n', '\r']).to_string();
        if reply.starts_with("ok\t") || reply.starts_with("error\t") {
            return Ok(reason.unwrap_or(reply));
        }
        if reason.is_none() && !reply.starts_with("WineDbg ") {
            reason = Some(reply);
        }
    }
    Err(match reason {
        Some(reason) => format!("the guest wrote no answer: {reason}"),
        None => "the guest wrote no line that is an answer".to_string(),
    })
}

impl Transport for Pipes {
    fn ask(&mut self, request: &str) -> Result<String, String> {
        let input = self
            .input
            .as_mut()
            .ok_or_else(|| "the raven is not running.".to_string())?;
        input
            .write_all(request.as_bytes())
            .map_err(|error| format!("the raven did not take the request: {error}"))?;
        input
            .flush()
            .map_err(|error| format!("the raven did not take the request: {error}"))?;
        the_answer_of_the_lines(&mut self.output)
    }

    fn close(&mut self) {
        // The end of the input is what ends the guest.
        drop(self.input.take());
    }
}

// -- the raven ----------------------------------------------------------------

/// The raven that runs, and the library of Windows it serves.
///
/// The raven is a process of its own: it runs the helper, and the
/// helper does the calls. It is started with the first library of
/// Windows that is asked for, and it lives until the desktop is
/// dropped.
#[derive(Debug)]
pub struct Raven {
    /// The pipes of the guest.
    transport: Box<dyn Transport>,
    /// The process of the raven, when the guest has one.
    process: Option<Child>,
}

impl Raven {
    /// The raven, started with the guest it runs.
    ///
    /// The guest is given the longest life the raven allows (a day),
    /// and the pipes of the host: the guest reads the requests from the
    /// input and writes the answers to the output.
    pub fn start(program: &Path, guest: &Path) -> Result<Raven, String> {
        let mut cmd = Command::new(program);
        if is_wine_program(program) {
            cmd.arg(guest).env("WINEDEBUG", "-all");
        } else {
            cmd.arg("--run-process")
                .arg("--execution=native")
                .arg(format!("--timeout-ms={TIMEOUT_MS}"))
                .arg("--stdio=inherit")
                .arg(guest);
        }
        let mut process = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // The stderr of the guest goes nowhere: the reason of a
            // failure comes back in the protocol, and a pipe that
            // nobody reads fills up and stops the guest.
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("the raven did not start: {error}"))?;
        let input = process
            .stdin
            .take()
            .ok_or_else(|| "the raven has no input.".to_string())?;
        let output = process
            .stdout
            .take()
            .ok_or_else(|| "the raven has no output.".to_string())?;
        Ok(Raven {
            transport: Box::new(Pipes {
                input: Some(input),
                output: BufReader::new(output),
            }),
            process: Some(process),
        })
    }

    /// The call of a function of a library of Windows.
    ///
    /// The request goes to the helper, and the answer comes back. Both explicit
    /// `*` arguments and `Ptr`/`UPtr` arguments pointing into a live AHK
    /// `Buffer` are marshaled in and copied back out automatically.
    pub fn call(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        let (mut line, mirrored) = request_with_buffers(call);
        line.push('\n');
        let reply = self.transport.ask(&line).map_err(the_failure)?;
        answer_with_buffers(call, &reply, &mirrored)
    }

    /// Preload a Windows DLL inside the guest (`@load`).
    pub fn load_library(&mut self, name: &str) -> Result<(), NativeFailure> {
        let reply = self
            .transport
            .ask(&format!("@load\t{name}\n"))
            .map_err(the_failure)?;
        let mut fields = reply.split('\t');
        match fields.next().unwrap_or("") {
            "ok" => Ok(()),
            "error" => Err(the_failure_of_the_reason(
                fields.next().unwrap_or(NOT_THERE),
            )),
            _ => Err(NativeFailure::invalid(&format!(
                "the answer is not one the tree knows: {reply}"
            ))),
        }
    }

    /// Read `len` bytes from a guest memory address (`@read`).
    pub fn read_memory(&mut self, address: u64, len: usize) -> Option<Vec<u8>> {
        if address == 0 || len == 0 {
            return None;
        }
        let reply = self
            .transport
            .ask(&format!("@read\t{address:016x}\t{len}\n"))
            .ok()?;
        let mut fields = reply.split('\t');
        if fields.next()? != "ok" {
            return None;
        }
        unhex(fields.next()?).ok()
    }

    /// Write bytes into a guest memory address (`@write`).
    pub fn write_memory(&mut self, address: u64, bytes: &[u8]) -> bool {
        if address == 0 || bytes.is_empty() {
            return false;
        }
        let reply = self
            .transport
            .ask(&format!("@write\t{address:016x}\t{}\n", hex(bytes)))
            .ok();
        reply.is_some_and(|r| r.starts_with("ok\t"))
    }

    /// Read the Win32 `GetLastError()` saved right after the most recent call.
    pub fn last_error(&mut self) -> Option<u32> {
        let reply = self.transport.ask("@lasterror\n").ok()?;
        let mut fields = reply.split('\t');
        if fields.next()? != "ok" {
            return None;
        }
        number(fields.next()?).ok().map(|n| n as u32)
    }

    /// The object of a `ProgID` -- or of a class identifier -- that only
    /// exists on Windows, made by the guest.
    ///
    /// The answer is the id of the object inside the guest. The COM of the
    /// guest is the one of the machine it runs on: a `ProgID` the Wine of the
    /// box does not register is refused with the reason of the machine. The
    /// interface is the one the script names, when it names one.
    pub fn com_create(&mut self, progid: &str, interface: Option<&str>) -> Result<u32, String> {
        let mut line = format!("@com_create\t{}", hex(progid.as_bytes()));
        if let Some(interface) = interface {
            line.push('\t');
            line.push_str(&hex(interface.as_bytes()));
        }
        line.push('\n');
        let reply = self.transport.ask(&line).map_err(|reason| reason.to_string())?;
        let mut fields = reply.split('\t');
        match fields.next().unwrap_or("") {
            "ok" => fields
                .next()
                .and_then(|id| id.parse::<u32>().ok())
                .ok_or_else(|| "the guest answered no id of an object".to_string()),
            "error" => Err(the_reason_of_the_guest(
                fields.next().unwrap_or("the guest refused"),
            )),
            other => Err(format!("the answer is not one the tree knows: {other}")),
        }
    }

    /// A method of an object of the guest, by its place in the table of the
    /// object.
    ///
    /// The object is the first argument of the call, the way it is on the
    /// machine of Windows: the line names it with the id it has inside the
    /// guest, and the arguments of the line are the ones after it. The
    /// arguments come back into the call, the way the ones of a call of a
    /// function do.
    pub fn com_method(
        &mut self,
        id: u32,
        index: usize,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        let arguments: Vec<NativeArg> = call.arguments.iter().skip(1).cloned().collect();
        let (mut line, mirrored) = request_with_buffers_of(
            &arguments,
            call.returns,
            &format!("@com_method\t{id}\t{index}"),
        );
        line.push('\n');
        let reply = self.transport.ask(&line).map_err(the_failure)?;
        let mut inner = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: call.convention,
            returns: call.returns,
            arguments,
        };
        let answer = answer_with_buffers(&mut inner, &reply, &mirrored)?;
        for (place, argument) in call.arguments.iter_mut().skip(1).zip(inner.arguments) {
            *place = argument;
        }
        Ok(answer)
    }

    /// The place of an object of the guest, by the pointer that a method of
    /// the guest answered.
    pub fn com_slot(&mut self, pointer: u64) -> Result<u32, String> {
        let reply = self
            .transport
            .ask(&format!("@com_slot\t{pointer:016x}\n"))
            .map_err(|reason| reason.to_string())?;
        let mut fields = reply.split('\t');
        match fields.next().unwrap_or("") {
            "ok" => fields
                .next()
                .and_then(|id| id.parse::<u32>().ok())
                .ok_or_else(|| "the guest answered no place of an object".to_string()),
            "error" => Err(the_reason_of_the_guest(
                fields.next().unwrap_or("the guest refused"),
            )),
            other => Err(format!("the answer is not one the tree knows: {other}")),
        }
    }

    /// A member of an object of the guest, by its name: the kind and the
    /// value that the guest answered.
    ///
    /// `what` is `get`, `put` or `call`, and the arguments are the `(kind,
    /// value)` pairs the bridge carries. Every member carries them: the
    /// member by default (`obj[key]`) is a read with an argument, and the
    /// write of it (`obj[key] := value`) is a write with two.
    pub fn com_member(
        &mut self,
        id: u32,
        what: &str,
        name: &str,
        arguments: &[(String, String)],
    ) -> Result<(String, String), String> {
        // Every member carries its arguments, and the count of them: a read
        // of a member by default (`obj[key]`) and a write of a member by
        // default (`obj[key] := value`) are members with arguments too. The
        // write of a single value keeps the shape it had before the count, so
        // that a guest of an earlier build still takes it.
        let mut line = if what == "put" && arguments.len() == 1 {
            format!("@com_put\t{id}\t{}", hex(name.as_bytes()))
        } else {
            format!(
                "@com_{what}\t{id}\t{}\t{}",
                hex(name.as_bytes()),
                arguments.len()
            )
        };
        for (kind, value) in arguments {
            line.push('\t');
            line.push_str(kind);
            line.push('\t');
            line.push_str(value);
        }
        line.push('\n');
        let reply = self.transport.ask(&line).map_err(|reason| reason.to_string())?;
        let mut fields = reply.split('\t');
        match fields.next().unwrap_or("") {
            "ok" => {
                if what == "put" {
                    return Ok(("empty".to_string(), String::new()));
                }
                Ok((
                    fields.next().unwrap_or("empty").to_string(),
                    fields.next().unwrap_or("").to_string(),
                ))
            }
            "error" => Err(the_reason_of_the_guest(
                fields.next().unwrap_or("the guest refused"),
            )),
            other => Err(format!("the answer is not one the tree knows: {other}")),
        }
    }

    /// The object of the guest is let go of.
    pub fn com_release(&mut self, id: u32) {
        let _ = self.transport.ask(&format!("@com_release\t{id}\n"));
    }

    /// What the machine of the guest says about the source of the events of
    /// an object: the kind (`notype`, `none`, `machine` or `source`) and the
    /// value (the number of the machine, or the sixteen bytes of the number
    /// of the source).
    ///
    /// The question is the read of a name that starts with the byte 1, so
    /// that a guest of an earlier build answers the number of the machine
    /// for an unknown name: the caller reads that as "the guest does not
    /// know the question" and the transport never waits for a line that
    /// does not come.
    pub fn com_source(&mut self, id: u32) -> Result<(String, String), String> {
        let reply = self
            .transport
            .ask(&format!("@com_get\t{id}\t{}\t0\n", hex(b"\x01source")))
            .map_err(|reason| reason.to_string())?;
        let mut fields = reply.split('\t');
        match fields.next().unwrap_or("") {
            "ok" => Ok((
                fields.next().unwrap_or("").to_string(),
                fields.next().unwrap_or("").to_string(),
            )),
            "error" => Err(the_reason_of_the_guest(
                fields.next().unwrap_or("the guest refused"),
            )),
            other => Err(format!("the answer is not one the tree knows: {other}")),
        }
    }

    /// The raven stops: the guest is told by the end of its input,
    /// and the process is ended.
    pub fn stop(&mut self) {
        // The guest ends when its input ends.
        self.transport.close();
        // The process gets a moment to end by itself: the guest reads
        // the end of the input and leaves.
        let Some(mut process) = self.process.take() else {
            return;
        };
        for _ in 0..FAREWELL {
            if process.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // And it is ended when it is still there.
        let _ = process.kill();
        let _ = process.wait();
    }
}

impl Drop for Raven {
    fn drop(&mut self) {
        self.stop();
    }
}

// -- the guests ---------------------------------------------------------------

/// The two guests of the raven.
///
/// The guest of the sixty-four bits is asked first: it is the one that
/// has the libraries of most of the programs. The guest of the
/// thirty-two bits is asked when the first does not have the library:
/// the libraries of thirty-two bits live in the folder of the guest of
/// thirty-two bits, and the raven says the same in the two.
#[derive(Debug)]
pub struct Guests {
    paths: Paths,
    wide: Option<Raven>,
    narrow: Option<Raven>,
    notes: Vec<String>,
}

impl Guests {
    /// The guests of a box, with the paths of the programs.
    pub fn new(paths: Paths) -> Guests {
        Guests {
            paths,
            wide: None,
            narrow: None,
            notes: Vec::new(),
        }
    }

    /// The call of a function of a library of Windows.
    ///
    /// The guest of the sixty-four bits is asked first, and the guest of
    /// the thirty-two bits is asked when the first does not have the
    /// library. A function that is not in the library is not looked for
    /// in the other guest: the library was there, and the function was
    /// not.
    pub fn call(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        let failure = {
            let wide = self.wide().map_err(the_failure)?;
            match wide.call(call) {
                Ok(answer) => return Ok(answer),
                Err(failure) => failure,
            }
        };
        if failure.kind != NativeFailureKind::NoLibrary {
            return Err(failure);
        }
        // The library is not in the folder of the guest of the sixty-four
        // bits: the guest of the thirty-two bits may have it.
        match self.narrow().map_err(the_failure)? {
            Some(narrow) => narrow.call(call),
            None => Err(failure),
        }
    }

    /// Preload a Windows DLL inside the guest (`#DllLoad`).
    pub fn load_library(&mut self, name: &str) -> Result<(), NativeFailure> {
        let failure = {
            let wide = self.wide().map_err(the_failure)?;
            match wide.load_library(name) {
                Ok(()) => return Ok(()),
                Err(failure) => failure,
            }
        };
        if failure.kind != NativeFailureKind::NoLibrary {
            return Err(failure);
        }
        match self.narrow().map_err(the_failure)? {
            Some(narrow) => narrow.load_library(name),
            None => Err(failure),
        }
    }

    /// Read memory from the active guest process (64-bit first, then 32-bit if running).
    pub fn read_memory(&mut self, address: u64, len: usize) -> Option<Vec<u8>> {
        if let Some(wide) = self.wide.as_mut()
            && let Some(bytes) = wide.read_memory(address, len) {
                return Some(bytes);
            }
        if let Some(narrow) = self.narrow.as_mut()
            && let Some(bytes) = narrow.read_memory(address, len) {
                return Some(bytes);
            }
        None
    }

    /// Write memory into the active guest process.
    pub fn write_memory(&mut self, address: u64, bytes: &[u8]) -> bool {
        if let Some(wide) = self.wide.as_mut()
            && wide.write_memory(address, bytes) {
                return true;
            }
        if let Some(narrow) = self.narrow.as_mut()
            && narrow.write_memory(address, bytes) {
                return true;
            }
        false
    }

    /// Read the Win32 `GetLastError()` saved by the active guest after the last call.
    pub fn last_error(&mut self) -> Option<u32> {
        if let Some(wide) = self.wide.as_mut()
            && let Some(code) = wide.last_error() {
                return Some(code);
            }
        if let Some(narrow) = self.narrow.as_mut()
            && let Some(code) = narrow.last_error() {
                return Some(code);
            }
        None
    }

    /// The notes of the guests: the places where the box was not what
    /// the script assumed.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// The object of a `ProgID` -- or of a class identifier -- that only
    /// exists on Windows, made by the guest of the sixty-four bits: the
    /// answer is the id of it inside the guest. A box that has no guest has
    /// no COM of Windows.
    pub fn com_create(&mut self, progid: &str, interface: Option<&str>) -> Result<u32, String> {
        let wide = self.wide().map_err(|reason| reason.to_string())?;
        wide.com_create(progid, interface)
    }

    /// A method of an object of the guest, by its place in the table.
    pub fn com_method(
        &mut self,
        id: u32,
        index: usize,
        call: &mut NativeCall,
    ) -> Result<NativeResult, NativeFailure> {
        let wide = self.wide().map_err(the_failure)?;
        wide.com_method(id, index, call)
    }

    /// The place of an object of the guest, by the pointer that a method of
    /// the guest answered.
    pub fn com_slot(&mut self, pointer: u64) -> Result<u32, String> {
        let wide = self.wide().map_err(|reason| reason.to_string())?;
        wide.com_slot(pointer)
    }

    /// A member of an object of the guest, by its name.
    pub fn com_member(
        &mut self,
        id: u32,
        what: &str,
        name: &str,
        arguments: &[(String, String)],
    ) -> Result<(String, String), String> {
        let wide = self.wide().map_err(|reason| reason.to_string())?;
        wide.com_member(id, what, name, arguments)
    }

    /// The object of the guest is let go of.
    pub fn com_release(&mut self, id: u32) {
        if let Some(wide) = self.wide.as_mut() {
            wide.com_release(id);
        }
    }

    /// What the machine of the guest says about the source of the events of
    /// an object.
    pub fn com_source(&mut self, id: u32) -> Result<(String, String), String> {
        let wide = self.wide().map_err(|reason| reason.to_string())?;
        wide.com_source(id)
    }

    /// The guest of the sixty-four bits, started when it is not there.
    fn wide(&mut self) -> Result<&mut Raven, String> {
        if self.wide.is_none() {
            let raven = Raven::start(&self.paths.program, &self.paths.helper)?;
            self.wide = Some(raven);
            self.notes
                .push("started a raven for the libraries of Windows".to_string());
        }
        Ok(self.wide.as_mut().expect("just started"))
    }

    /// The guest of the thirty-two bits, when the box has one.
    ///
    /// It starts when the library of the sixty-four bits is not there,
    /// and not before: a program of its own is not cheap to start.
    fn narrow(&mut self) -> Result<Option<&mut Raven>, String> {
        let guest = match &self.paths.helper32 {
            Some(guest) => guest.clone(),
            None => return Ok(None),
        };
        if self.narrow.is_none() {
            let raven = Raven::start(&self.paths.program, &guest)?;
            self.narrow = Some(raven);
            self.notes.push(
                "started a raven of thirty-two bits for the libraries of thirty-two bits"
                    .to_string(),
            );
        }
        Ok(self.narrow.as_mut())
    }
}

// -- the protocol -------------------------------------------------------------

/// Whether the library is one of Windows, and not one of this machine.
///
/// A library of the machine is a path of this machine, or a name that
/// carries ".so" in it. Everything else is a library of Windows.
pub fn is_windows(library: &str) -> bool {
    // A library that is not named is the program itself, and the
    // program is the one of this machine.
    if library.is_empty() {
        return false;
    }
    // A path of this machine is a path of this machine: the slash is
    // the one of the machine. The backslash is the one of Windows, and
    // a path that carries it is a path of the Windows of the raven.
    if library.contains('/') {
        return false;
    }
    !library.contains(".so")
}

/// The request of a call, as the line the helper reads.
///
/// The line carries the library, the function, the type of the answer,
/// the number of the arguments, and then the type and the value of
/// every argument.
pub fn request(call: &NativeCall) -> String {
    let mut line = String::new();
    line.push_str(&call.library);
    line.push('\t');
    line.push_str(&call.function);
    line.push('\t');
    line.push_str(type_name(call.returns));
    line.push('\t');
    // The number of the arguments is in decimal: the helper reads it
    // as a number and not as digits.
    line.push_str(&call.arguments.len().to_string());
    for argument in &call.arguments {
        line.push('\t');
        line.push_str(type_name(argument.kind));
        // A star at the end of the type says that the argument is the
        // address of a value.
        if argument.address {
            line.push('*');
        }
        line.push('\t');
        line.push_str(&value_of(argument));
    }
    line
}

/// Build a wire request, marshaling any `Ptr`/`UPtr` argument that points into
/// a live AHK `Buffer` as a bidirectional `buf*` byte block.
fn request_with_buffers(call: &NativeCall) -> (String, Vec<(usize, i64)>) {
    request_with_buffers_of(
        &call.arguments,
        call.returns,
        &format!("{}\t{}", call.library, call.function),
    )
}

/// The request of a call whose head is given: the head is the library and the
/// function of a call, or the object and the place of a method.
fn request_with_buffers_of(
    arguments: &[NativeArg],
    returns: NativeType,
    head: &str,
) -> (String, Vec<(usize, i64)>) {
    let mut line = String::new();
    let mut mirrored = Vec::new();
    line.push_str(head);
    line.push('\t');
    line.push_str(type_name(returns));
    line.push('\t');
    line.push_str(&arguments.len().to_string());
    for (idx, argument) in arguments.iter().enumerate() {
        line.push('\t');
        if !argument.address && matches!(argument.kind, NativeType::Ptr | NativeType::UPtr)
            && let NativeValue::Integer(addr) = argument.value
                && let Some(bytes) = ahk::memory::snapshot_mirror_slice(addr) {
                    line.push_str("buf*\t");
                    line.push_str(&hex(&bytes));
                    mirrored.push((idx, addr));
                    continue;
                }
        line.push_str(type_name(argument.kind));
        if argument.address {
            line.push('*');
        }
        line.push('\t');
        line.push_str(&value_of(argument));
    }
    (line, mirrored)
}

/// The answer of the helper, read into the result of the call.
///
/// The blocks that come back go into the arguments that are the address
/// of a value, as `NativeValue::Bytes`, the way the direct path of the
/// box leaves them.
pub fn answer(call: &mut NativeCall, line: &str) -> Result<NativeResult, NativeFailure> {
    answer_with_buffers(call, line, &[])
}

fn answer_with_buffers(
    call: &mut NativeCall,
    line: &str,
    mirrored: &[(usize, i64)],
) -> Result<NativeResult, NativeFailure> {
    let mut fields: Vec<&str> = line.split('\t').collect();
    if fields.last() == Some(&"") {
        fields.pop();
    }
    let kind = fields.first().copied().unwrap_or("");
    if kind == "error" {
        let reason = fields
            .get(1)
            .copied()
            .unwrap_or("the raven did not say why.");
        return Err(the_failure_of_the_reason(reason));
    }
    if kind != "ok" {
        return Err(NativeFailure::invalid(&format!(
            "the answer is not one the tree knows: {line}"
        )));
    }
    let digits = fields
        .get(1)
        .copied()
        .ok_or_else(|| NativeFailure::invalid("the answer has no value."))?;
    let returns = call.returns;
    let mut blocks = fields.get(2..).unwrap_or_default().iter();
    for (idx, argument) in call.arguments.iter_mut().enumerate() {
        if argument.address {
            let block = blocks.next().ok_or_else(|| {
                NativeFailure::invalid("the answer has fewer blocks than the call asked for.")
            })?;
            argument.value = NativeValue::Bytes(unhex(block).map_err(the_failure)?);
        } else if let Some(&(_, addr)) = mirrored.iter().find(|&&(i, _)| i == idx) {
            let block = blocks.next().ok_or_else(|| {
                NativeFailure::invalid("the answer has fewer blocks than the call asked for.")
            })?;
            let decoded = unhex(block).map_err(the_failure)?;
            ahk::memory::write_back_mirror_slice(addr, &decoded);
        }
    }
    let value = if returns.is_text() {
        NativeValue::Bytes(unhex(digits).map_err(the_failure)?)
    } else if returns.is_float() {
        NativeValue::Float(ahk::dll::decode_number(
            &number(digits).map_err(the_failure)?.to_le_bytes(),
            returns,
        ))
    } else {
        NativeValue::Integer(integer_answer(
            number(digits).map_err(the_failure)?,
            returns,
        ))
    };
    Ok(NativeResult {
        kind: returns,
        value,
    })
}

/// The failure of the raven itself.
///
/// The raven is not the machine of the call: a failure of it is a failure of
/// the call that is not valid.
fn the_failure(reason: String) -> NativeFailure {
    NativeFailure::invalid(&reason)
}

/// The failure that the reason of the guest says.
///
/// The guest answers with the messages of v2.0.19: "Failed to load DLL."
/// and "Call to nonexistent function.". The kind is what the v1 turns into
/// the code that it writes in the `ErrorLevel`.
fn the_failure_of_the_reason(reason: &str) -> NativeFailure {
    match reason {
        NOT_THERE => NativeFailure::no_library(reason),
        NO_FUNCTION => NativeFailure::no_function(reason),
        _ => NativeFailure::invalid(reason),
    }
}

/// The name of a type, as the helper spells it.
fn type_name(kind: NativeType) -> &'static str {
    match kind {
        NativeType::Int => "int",
        NativeType::Int64 => "int64",
        NativeType::Short => "short",
        NativeType::Char => "char",
        NativeType::UChar => "uchar",
        NativeType::UShort => "ushort",
        NativeType::UInt => "uint",
        NativeType::UInt64 => "uint64",
        NativeType::Float => "float",
        NativeType::Double => "double",
        NativeType::Ptr => "ptr",
        NativeType::UPtr => "uptr",
        NativeType::Str => "str",
        NativeType::WStr => "wstr",
        NativeType::AStr => "astr",
        // The status of the machine is a signed number of four bytes, and
        // the text of the COM is a text of two bytes a character: the
        // helper knows them as the types they are.
        NativeType::HResult => "int",
        NativeType::BStr => "wstr",
        NativeType::Struct(_) => "int64",
    }
}

/// The value of an argument, as the hexadecimal digits of its bits.
///
/// A number is the bits of the whole number, and the type says how
/// many of them go on the wire: eight for a float of four bytes, and
/// sixteen for everything else. A text is the digits of its bytes, and
/// the bytes carry the nul at the end.
fn value_of(argument: &NativeArg) -> String {
    match &argument.value {
        NativeValue::Bytes(bytes) => hex(bytes),
        NativeValue::Integer(number) => match argument.kind {
            NativeType::Float => format!("{:08x}", (*number as f32).to_bits()),
            _ => format!("{:016x}", *number as u64),
        },
        NativeValue::Float(number) => match argument.kind {
            NativeType::Float => format!("{:08x}", (*number as f32).to_bits()),
            NativeType::Double => format!("{:016x}", number.to_bits()),
            _ => format!("{:016x}", *number as i64 as u64),
        },
    }
}

/// The bytes, as the hexadecimal digits of them.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(digit(byte >> 4));
        out.push(digit(byte & 15));
    }
    out
}

/// The bytes of the hexadecimal digits.
fn unhex(text: &str) -> Result<Vec<u8>, String> {
    if !text.len().is_multiple_of(2) {
        return Err(format!(
            "the answer has digits that are not a whole number of bytes: {text}"
        ));
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().chunks(2) {
        bytes.push(digit_of(pair[0])? << 4 | digit_of(pair[1])?);
    }
    Ok(bytes)
}

/// The hexadecimal digit of four bits.
fn digit(bits: u8) -> char {
    char::from_digit(bits as u32, 16).expect("four bits are a digit")
}

/// The value of a hexadecimal digit.
fn digit_of(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(format!(
            "the answer has a digit that is not one: {}",
            byte as char
        )),
    }
}

/// The bits of a hexadecimal number.
fn number(text: &str) -> Result<u64, String> {
    u64::from_str_radix(text, 16)
        .map_err(|_| format!("the answer has a number that is not one: {text}"))
}

/// The text of the hexadecimal digits of a UTF-8 text: the way the COM bridge
/// of the guest answers a `str`.
pub fn text_of_hex(text: &str) -> Result<String, String> {
    String::from_utf8(unhex(text)?).map_err(|_| "the answer is not a UTF-8 text".to_string())
}

/// The double of the eight hexadecimal bytes of an IEEE 754 number: the way
/// the COM bridge of the guest answers a `dbl`.
pub fn double_of_hex(text: &str) -> Result<f64, String> {
    let bytes = unhex(text)?;
    let eight: [u8; 8] = bytes
        .try_into()
        .map_err(|_| "the answer is not the eight bytes of a double".to_string())?;
    Ok(f64::from_le_bytes(eight))
}

/// The eight hexadecimal bytes of a double, the way the COM bridge of the
/// guest reads a `dbl`.
pub fn hex_of_double(value: f64) -> String {
    hex(&value.to_le_bytes())
}

/// The hexadecimal digits of a text, the way the COM bridge of the guest
/// reads a `str`.
pub fn hex_of_text(text: &str) -> String {
    hex(text.as_bytes())
}

/// The reason that the guest gave for a refusal.
///
/// A refusal of the COM is a number: the guest sends it in the hexadecimal
/// of the machine, and the tree turns it into the word that the desktop of
/// Windows turns it into, so that the script reads the same answer on the
/// two hosts. A refusal that is not a number is the word of the guest.
fn the_reason_of_the_guest(reason: &str) -> String {
    match reason
        .strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
    {
        Some(number) => crate::com_reason::the_message_of(number as i32),
        None => reason.to_string(),
    }
}

/// The answer of a function that answers a whole number.
///
/// The machine only defines the low bytes of the register for a narrow
/// answer: the rest of it is whatever the callee left there, and the
/// type says how to read it.
fn integer_answer(bits: u64, kind: NativeType) -> i64 {
    match kind {
        NativeType::Char => bits as u8 as i8 as i64,
        NativeType::UChar => bits as u8 as i64,
        NativeType::Short => bits as u16 as i16 as i64,
        NativeType::UShort => bits as u16 as i64,
        NativeType::Int => bits as u32 as i32 as i64,
        NativeType::UInt => bits as u32 as i64,
        _ => bits as i64,
    }
}

#[cfg(test)]
mod tests {
    //! The protocol, against the helper that reads it.
    //!
    //! The helper is the other half of the protocol: it is
    //! `crates/ahk-box/helper/helper.c`, and the two halves were proved
    //! together on the box. The cases here are the ones
    //! that say whether they agree: the line that goes out, and the
    //! line that comes back.

    use super::{
        Guests, Paths, Raven, Transport, answer, is_windows, request, the_answer_of_the_lines,
    };
    use ahk::dll::{Convention, NativeArg, NativeCall, NativeFailureKind, NativeType, NativeValue};
    use std::path::{Path, PathBuf};

    /// A call, with the library and the function of the cases.
    fn call(returns: NativeType, arguments: Vec<NativeArg>) -> NativeCall {
        NativeCall {
            library: "kernel32".to_string(),
            function: "GetTickCount".to_string(),
            convention: Convention::Standard,
            returns,
            arguments,
        }
    }

    /// A number, as an argument of a call.
    fn number(kind: NativeType, value: i64) -> NativeArg {
        NativeArg {
            kind,
            address: false,
            value: NativeValue::Integer(value),
        }
    }

    /// A text, as an argument of a call.
    fn text(kind: NativeType, value: &str) -> NativeArg {
        NativeArg {
            kind,
            address: false,
            value: NativeValue::Bytes(ahk::dll::encode(value, kind)),
        }
    }

    #[test]
    fn the_request_of_a_call_without_arguments_is_a_call() {
        let line = request(&call(NativeType::Int, Vec::new()));
        assert_eq!(line, "kernel32\tGetTickCount\tint\t0");
    }

    #[test]
    fn the_request_of_a_call_is_a_line() {
        // The guest reads the request until the end of the line: a
        // request that is not a line is a request it never answers.
        let mut guests = guests(&["ok\t000000000000002a\t"], &[]);
        let mut native = call(NativeType::Int, Vec::new());
        let answer = guests.call(&mut native).expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(42));
    }

    #[test]
    fn the_request_carries_the_bits_of_an_integer() {
        let line = request(&call(
            NativeType::Int64,
            vec![number(NativeType::Int64, 42)],
        ));
        assert_eq!(
            line,
            "kernel32\tGetTickCount\tint64\t1\tint64\t000000000000002a"
        );
    }

    #[test]
    fn the_request_carries_the_bytes_of_a_text() {
        let line = request(&call(NativeType::Int, vec![text(NativeType::AStr, "hi")]));
        assert_eq!(line, "kernel32\tGetTickCount\tint\t1\tastr\t686900");
    }

    #[test]
    fn the_request_of_the_address_of_a_value_carries_a_star() {
        let argument = NativeArg {
            kind: NativeType::Int64,
            address: true,
            value: NativeValue::Integer(42),
        };
        let line = request(&call(NativeType::Int, vec![argument]));
        assert_eq!(
            line,
            "kernel32\tGetTickCount\tint\t1\tint64*\t000000000000002a"
        );
    }

    #[test]
    fn the_request_of_a_float_carries_the_bits_of_the_four_bytes() {
        let argument = NativeArg {
            kind: NativeType::Float,
            address: false,
            value: NativeValue::Float(1.5),
        };
        let line = request(&call(NativeType::Float, vec![argument]));
        assert_eq!(line, "kernel32\tGetTickCount\tfloat\t1\tfloat\t3fc00000");
    }

    #[test]
    fn the_answer_of_an_integer_is_a_number() {
        let mut native = call(NativeType::Int, Vec::new());
        let answer = answer(&mut native, "ok\t000000000000002a\t").expect("the answer");
        assert_eq!(answer.kind, NativeType::Int);
        assert_eq!(answer.value, NativeValue::Integer(42));
    }

    #[test]
    fn the_answer_of_a_float_is_a_number() {
        // The helper writes the bits of the float register, and the low
        // half of them is the float of four bytes.
        let mut native = call(NativeType::Float, Vec::new());
        let answer = answer(&mut native, "ok\t000000003fc00000\t").expect("the answer");
        assert_eq!(answer.kind, NativeType::Float);
        assert_eq!(answer.value, NativeValue::Float(1.5));
    }

    #[test]
    fn the_answer_of_a_text_is_its_bytes() {
        let mut native = call(NativeType::AStr, Vec::new());
        let answer = answer(&mut native, "ok\t6f6b\t").expect("the answer");
        assert_eq!(answer.kind, NativeType::AStr);
        let NativeValue::Bytes(bytes) = answer.value else {
            panic!("the answer is the bytes of the text");
        };
        assert_eq!(ahk::dll::decode(&bytes, NativeType::AStr), "ok");
    }

    #[test]
    fn the_blocks_come_back_into_the_arguments_that_are_the_address_of_a_value() {
        let number = NativeArg {
            kind: NativeType::Int64,
            address: true,
            value: NativeValue::Integer(0),
        };
        let text = NativeArg {
            kind: NativeType::AStr,
            address: true,
            value: NativeValue::Bytes(ahk::dll::encode("0000000000", NativeType::AStr)),
        };
        let mut native = call(NativeType::Int, vec![number, text]);
        let answer = answer(
            &mut native,
            "ok\t0000000000000001\t2a00000000000000\t3432\t",
        )
        .expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(1));
        let NativeValue::Bytes(bytes) = &native.arguments[0].value else {
            panic!("the bytes come back");
        };
        assert_eq!(ahk::dll::decode_number(bytes, NativeType::Int64), 42.0);
        let NativeValue::Bytes(bytes) = &native.arguments[1].value else {
            panic!("the bytes come back");
        };
        assert_eq!(ahk::dll::decode(bytes, NativeType::AStr), "42");
    }

    /// A transport of the cases: it answers with the lines it holds,
    /// and it fails when it has none left.
    #[derive(Debug)]
    struct Fake {
        answers: Vec<String>,
        asked: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    }

    impl Fake {
        /// A transport that answers with these lines, one after the
        /// other.
        fn new(answers: &[&str]) -> Fake {
            Fake::recording(answers).0
        }

        /// A transport that answers with these lines and keeps the requests
        /// it was asked, so that a case can read the shape of them.
        fn recording(answers: &[&str]) -> (Fake, std::rc::Rc<std::cell::RefCell<Vec<String>>>) {
            let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            (
                Fake {
                    answers: answers.iter().map(|line| line.to_string()).collect(),
                    asked: asked.clone(),
                },
                asked,
            )
        }
    }

    impl Transport for Fake {
        fn ask(&mut self, request: &str) -> Result<String, String> {
            if !request.ends_with('\n') {
                return Err("the request is not a line.".to_string());
            }
            self.asked.borrow_mut().push(request.to_string());
            if self.answers.is_empty() {
                return Err("the guest was asked and it had nothing to say.".to_string());
            }
            Ok(self.answers.remove(0))
        }
    }

    /// The raven of a case of the COM, with the answers it gives and the
    /// requests it was asked.
    fn raven_of_the_com(answers: &[&str]) -> (Raven, std::rc::Rc<std::cell::RefCell<Vec<String>>>) {
        let (fake, asked) = Fake::recording(answers);
        (
            Raven {
                transport: Box::new(fake),
                process: None,
            },
            asked,
        )
    }

    #[test]
    fn the_question_of_the_source_of_the_events_is_a_read_of_a_reserved_name() {
        // The question is the read of a name that starts with the byte 1, so
        // that a guest of an earlier build answers the number of the machine
        // for an unknown name: the transport never waits for a line that does
        // not come, and the caller reads the failure as "the guest does not
        // know the question".
        let (mut raven, asked) = raven_of_the_com(&["ok\tnone\t\t", "error\t0x80020006\t"]);
        let answer = raven.com_source(7).expect("the answer of the guest");
        assert_eq!(answer, ("none".to_string(), String::new()));
        assert_eq!(asked.borrow()[0], "@com_get\t7\t01736f75726365\t0\n");
        // The guest of an earlier build answers the number of the machine.
        assert!(raven.com_source(7).is_err());
    }

    #[test]
    fn every_member_of_the_com_carries_the_count_of_its_arguments() {
        // The member by default (`obj[key]`) is a read with an argument, and
        // a call carries the pairs of its arguments: the count is what tells
        // the guest how many of them follow.
        let (mut raven, asked) = raven_of_the_com(&["ok\tint\t1\t", "ok\tempty\t\t"]);
        raven
            .com_member(3, "get", "", &[("str".to_string(), "6f6e65".to_string())])
            .expect("the answer of the read");
        raven
            .com_member(
                3,
                "call",
                "Add",
                &[
                    ("str".to_string(), "61".to_string()),
                    ("int".to_string(), "1".to_string()),
                ],
            )
            .expect("the answer of the call");
        let asked = asked.borrow();
        assert_eq!(asked[0], "@com_get\t3\t\t1\tstr\t6f6e65\n");
        assert_eq!(asked[1], "@com_call\t3\t416464\t2\tstr\t61\tint\t1\n");
    }

    #[test]
    fn the_write_of_a_single_value_keeps_the_shape_it_had_before_the_count() {
        // A guest of an earlier build reads the kind and the value of a
        // write in the fourth and the fifth field: the host keeps that shape
        // when there is one value, so that such a guest still takes it, and
        // carries the count when the write names the place of the value.
        let (mut raven, asked) =
            raven_of_the_com(&["ok\t0000000000000001\t", "ok\t0000000000000001\t"]);
        raven
            .com_member(5, "put", "async", &[("int".to_string(), "0".to_string())])
            .expect("the answer of the write");
        raven
            .com_member(
                5,
                "put",
                "",
                &[
                    ("str".to_string(), "6b".to_string()),
                    ("int".to_string(), "2".to_string()),
                ],
            )
            .expect("the answer of the write of the member by default");
        let asked = asked.borrow();
        assert_eq!(asked[0], "@com_put\t5\t6173796e63\tint\t0\n");
        assert_eq!(asked[1], "@com_put\t5\t\t2\tstr\t6b\tint\t2\n");
    }

    #[test]
    fn the_number_of_a_refusal_of_the_com_is_the_word_of_the_machine() {
        // The guest sends the number of the failure in the hexadecimal of
        // the machine, and the tree turns it into the word that the desktop
        // of Windows turns it into.
        let (mut raven, _) = raven_of_the_com(&["error\t0x0000000080020006\t"]);
        let reason = raven
            .com_member(1, "get", "NoSuchMember", &[])
            .expect_err("the member is not there");
        assert_eq!(
            reason,
            "the COM of the machine refused with the number -2147352570 (0x80020006)."
        );
        // A refusal that is not a number is the word of the guest.
        let (mut raven, _) = raven_of_the_com(&["error\tThe guest has no COM."]);
        let reason = raven
            .com_member(1, "get", "Title", &[])
            .expect_err("the guest has no COM");
        assert_eq!(reason, "The guest has no COM.");
    }

    #[test]
    fn a_line_of_the_debugger_of_wine_is_not_the_answer_of_the_request() {
        // Measured on the box: the `NetGroupGetUsers` of the corpus made a
        // line `WineDbg attached to pid 03c0` arrive on the channel of the
        // answers of the guest, and the transport took it for the answer.
        let mut output =
            std::io::Cursor::new("WineDbg attached to pid 03c0\nok\tint\t1\t\n".as_bytes());
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect("the answer"),
            "ok\tint\t1\t"
        );
        // A guest that ends with nothing but the debugger is refused with the
        // end: the line of the debugger is not the reason of the call.
        let mut output = std::io::Cursor::new("WineDbg attached to pid 03c0\n".as_bytes());
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect_err("the guest ended"),
            "the guest ended"
        );
        // A guest that crashes writes the dump of the crash and ends: the
        // call is refused with the reason of the crash and with the end, and
        // the lines of the dump are not answers (measured on the box: 117
        // lines, and the guest ends at the call after them).
        let mut output = std::io::Cursor::new(
            "Unhandled exception: unimplemented function netapi32.dll.NetGroupAdd\nRegister dump:\n rip:00006f4163cfec9c\n"
                .as_bytes(),
        );
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect_err("the guest ended"),
            "the guest ended: Unhandled exception: unimplemented function netapi32.dll.NetGroupAdd"
        );
        // A line that is not an answer and an answer after it: the guest is
        // alive, and that line is the answer of the call -- it is not
        // swallowed, and the answer that came after it is not left in the
        // channel to misplace the next call.
        let mut output = std::io::Cursor::new("something else\nok\tint\t1\t\n".as_bytes());
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect("the line"),
            "something else"
        );
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect_err("the channel is at its end"),
            "the guest ended"
        );
        // And the guest that writes no answer at all is refused with the
        // reason of its first line.
        let text = "a line that is not an answer\n".repeat(1100);
        let mut output = std::io::Cursor::new(text.as_bytes());
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect_err("no answer"),
            "the guest wrote no answer: a line that is not an answer"
        );
        // An error of the guest is an answer.
        let mut output = std::io::Cursor::new("error\tThe guest has no COM.\n".as_bytes());
        assert_eq!(
            the_answer_of_the_lines(&mut output).expect("the answer"),
            "error\tThe guest has no COM."
        );
    }

    /// The two guests of a case, with the answers they give.
    fn guests(wide: &[&str], narrow: &[&str]) -> Guests {
        Guests {
            paths: Paths {
                program: PathBuf::from("raven"),
                helper: PathBuf::from("helper.exe"),
                helper32: Some(PathBuf::from("helper32.exe")),
            },
            wide: Some(Raven {
                transport: Box::new(Fake::new(wide)),
                process: None,
            }),
            narrow: Some(Raven {
                transport: Box::new(Fake::new(narrow)),
                process: None,
            }),
            notes: Vec::new(),
        }
    }

    #[test]
    fn the_guest_of_the_sixty_four_bits_answers_when_it_has_the_library() {
        let mut guests = guests(&["ok\t000000000000002a\t"], &[]);
        let mut native = call(NativeType::Int, Vec::new());
        let answer = guests.call(&mut native).expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(42));
    }

    #[test]
    fn the_guest_of_the_thirty_two_bits_answers_when_the_library_is_not_there() {
        let mut guests = guests(&["error\tFailed to load DLL."], &["ok\t0000000000000078\t"]);
        let mut native = call(NativeType::Int, Vec::new());
        let answer = guests.call(&mut native).expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(120));
    }

    #[test]
    fn a_function_that_is_not_in_the_library_is_not_looked_for_in_the_other_guest() {
        let mut guests = guests(&["error\tCall to nonexistent function."], &[]);
        let mut native = call(NativeType::Int, Vec::new());
        let error = guests.call(&mut native).expect_err("it fails");
        assert_eq!(error.reason, "Call to nonexistent function.");
        assert_eq!(error.kind, NativeFailureKind::NoFunction);
    }

    #[test]
    fn a_box_without_the_guest_of_the_thirty_two_bits_says_that_the_library_is_not_there() {
        let mut guests = guests(&["error\tFailed to load DLL."], &[]);
        guests.paths.helper32 = None;
        guests.narrow = None;
        let mut native = call(NativeType::Int, Vec::new());
        let error = guests.call(&mut native).expect_err("it fails");
        assert_eq!(error.reason, "Failed to load DLL.");
        assert_eq!(error.kind, NativeFailureKind::NoLibrary);
    }

    #[test]
    fn the_answer_of_a_failure_is_the_reason_of_v2() {
        let mut native = call(NativeType::Int, Vec::new());
        let error = answer(&mut native, "error\tFailed to load DLL.").expect_err("it fails");
        assert_eq!(error.reason, "Failed to load DLL.");
        assert_eq!(error.kind, NativeFailureKind::NoLibrary);
        let error =
            answer(&mut native, "error\tCall to nonexistent function.").expect_err("it fails");
        assert_eq!(error.reason, "Call to nonexistent function.");
        assert_eq!(error.kind, NativeFailureKind::NoFunction);
        // A reason that the raven does not know is a failure of the call
        // itself.
        let error = answer(&mut native, "error\tsomething else.").expect_err("it fails");
        assert_eq!(error.kind, NativeFailureKind::Invalid);
    }

    #[test]
    fn a_library_of_windows_is_not_a_library_of_the_machine() {
        assert!(is_windows("kernel32"));
        assert!(is_windows("user32.dll"));
        // A path of Windows has the backslash of Windows, and the
        // raven is the one that knows it.
        assert!(is_windows("C:\\windows\\system32\\user32.dll"));
        assert!(!is_windows("libc.so.6"));
        assert!(!is_windows("/usr/lib/libc.so.6"));
        assert!(!is_windows("/usr/lib/libahk.a"));
        assert!(!is_windows(""));
    }

    #[test]
    fn the_paths_of_the_box_are_read_out_of_the_environment() {
        // The environment belongs to the process and to every thread of
        // it, so the two cases are here in one test and not in two.
        let program = std::env::var_os("AHK_RAVEN");
        let helper = std::env::var_os("AHK_RAVEN_HELPER");
        let helper32 = std::env::var_os("AHK_RAVEN_HELPER32");
        // The environment of the runner is its own: nothing else is
        // reading these three variables while this happens.
        unsafe {
            std::env::set_var("AHK_RAVEN", "/usr/bin/raven");
            std::env::set_var("AHK_RAVEN_HELPER", "/usr/lib/ahk/helper.exe");
            std::env::set_var("AHK_RAVEN_HELPER32", "/usr/lib/ahk/helper32.exe");
        }
        let paths = Paths::from_environment().expect("the box has a raven");
        assert_eq!(paths.program, PathBuf::from("/usr/bin/raven"));
        assert_eq!(paths.helper, PathBuf::from("/usr/lib/ahk/helper.exe"));
        assert_eq!(
            paths.helper32,
            Some(PathBuf::from("/usr/lib/ahk/helper32.exe"))
        );
        // A box that has not both has no raven.
        unsafe {
            std::env::remove_var("AHK_RAVEN_HELPER");
        }
        assert!(Paths::from_environment().is_none());
        // The guest of the thirty-two bits is not needed: a box that has
        // not it calls the libraries of the sixty-four bits and no more.
        unsafe {
            std::env::set_var("AHK_RAVEN_HELPER", "/usr/lib/ahk/helper.exe");
            std::env::remove_var("AHK_RAVEN_HELPER32");
        }
        let paths = Paths::from_environment().expect("the box has a raven");
        assert_eq!(paths.helper32, None);
        unsafe {
            match program {
                Some(value) => std::env::set_var("AHK_RAVEN", value),
                None => std::env::remove_var("AHK_RAVEN"),
            }
            match helper {
                Some(value) => std::env::set_var("AHK_RAVEN_HELPER", value),
                None => std::env::remove_var("AHK_RAVEN_HELPER"),
            }
            match helper32 {
                Some(value) => std::env::set_var("AHK_RAVEN_HELPER32", value),
                None => std::env::remove_var("AHK_RAVEN_HELPER32"),
            }
        }
    }

    #[test]
    fn a_raven_that_does_not_start_fails_with_the_reason() {
        let error = Raven::start(
            Path::new("/ahk/no-such-raven"),
            Path::new("/ahk/no-such-helper"),
        )
        .expect_err("it fails");
        assert!(error.contains("the raven did not start"), "{error}");
    }

    #[test]
    fn wine_program_detection_distinguishes_wine_from_raven() {
        assert!(super::is_wine_program(Path::new("wine")));
        assert!(super::is_wine_program(Path::new("/usr/bin/wine64")));
        assert!(super::is_wine_program(Path::new("/opt/wine-staging/bin/wine")));
        assert!(!super::is_wine_program(Path::new("raven")));
        assert!(!super::is_wine_program(Path::new("/usr/local/bin/raven")));
    }

    #[test]
    fn buffer_mirror_pointers_marshal_bidirectionally_as_buf_star() {
        let bytes = ahk::runtime::SharedCell::new(vec![0x11u8, 0x22, 0x33, 0x44]);
        let owner = ahk::runtime::Value::Int(0);
        let ptr = ahk::memory::the_address_of_a_buffer(&owner, &bytes);
        let mut native = call(
            NativeType::Int,
            vec![NativeArg {
                kind: NativeType::Ptr,
                address: false,
                value: NativeValue::Integer(ptr),
            }],
        );
        let mut g1 = guests(&["ok\t0000000000000001\taabbccdd"], &[]);
        let result = g1.call(&mut native).expect("buf* call succeeds");
        assert_eq!(result.value, NativeValue::Integer(1));
        assert_eq!(&*bytes.borrow(), &[0xaa, 0xbb, 0xcc, 0xdd]);
        // Also verify offset pointer inside the same buffer updates only the tail.
        let mut offset_call = call(
            NativeType::Int,
            vec![NativeArg {
                kind: NativeType::Ptr,
                address: false,
                value: NativeValue::Integer(ptr + 2),
            }],
        );
        let mut g2 = guests(&["ok\t0000000000000001\tffee"], &[]);
        g2.call(&mut offset_call).expect("offset buf* succeeds");
        assert_eq!(&*bytes.borrow(), &[0xaa, 0xbb, 0xff, 0xee]);
        ahk::memory::forget_all();
    }

    #[test]
    fn control_commands_load_library_read_memory_and_last_error() {
        let mut guests = guests(
            &[
                "ok\t00007ff000000000\t",
                "ok\t48656c6c6f",
                "ok\t000000000000007a",
            ],
            &[],
        );
        guests.load_library("ntdll.dll").expect("load succeeds");
        assert_eq!(
            guests.read_memory(0x1000, 5),
            Some(b"Hello".to_vec())
        );
        assert_eq!(guests.last_error(), Some(122));
    }
}
