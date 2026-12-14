//! The trace of a run: one JSON object per line, in a file.
//!
//! `AHK_TRACE_JSONL` names the file of the trace. The runtime writes one
//! line per event -- a native call, a message of a window, a timer that
//! ran, a global that changed -- and it flushes every line, so that a run
//! that hangs still leaves a trace that can be read.
//!
//! The trace is off when the variable is not set: no file is made, no
//! line is written, and the run costs what it costs without it. The check
//! is one read of a flag, and the events ask for it before they gather
//! anything.
//!
//! The shape of the lines is a contract with the v1 that is measured
//! beside this tree: the same four kinds with the same fields, so that the
//! two traces are compared with a diff.
//!
//! ```text
//! {"kind":"dllcall","fn":"user32\\GetWindowRect","args":[1234],"result":null}
//! {"kind":"gui_message","hwnd":5678,"msg":71,"wparam":0,"lparam":0}
//! {"kind":"timer","name":"mytimer","period":-50}
//! {"kind":"var","name":"g","value":"42"}
//! ```
//!
//! The arguments of a native call are the ones the script gave: the
//! numbers as numbers, the texts as texts, and the name of the variable
//! when the script gave a reference to one.
//!
//! The globals are traced only when `AHK_TRACE_VARS` is set as well: the
//! trace of them costs a comparison of the value that changed, and a
//! change of a global is rare.

#[cfg(feature = "std")]
use alloc::collections::BTreeMap;
#[cfg(feature = "std")]
use alloc::string::ToString;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::json::Object;
use crate::runtime::Value;

/// Maximum per-run structured trace ring capacity allowed for `TraceRecorder`.
pub const DEFAULT_TRACE_CAPACITY: usize = 65_536;
pub const MAX_TRACE_CAPACITY: usize = 524_288;

/// One structured trace event captured during an instrumented run.
#[derive(Clone, Debug, PartialEq)]
pub struct StructuredTraceEvent {
    pub seq: u64,
    pub kind: &'static str,
    pub line: u32,
    pub file_index: u32,
    pub depth: u16,
    pub ts_us: f64,
    pub api: Option<String>,
    pub args: Option<String>,
    pub ret: Option<String>,
    pub last_error: Option<u32>,
    pub duration_us: Option<f64>,
    pub text: Option<String>,
}

/// Exclusive per-line hotspot summary in `StructuredProfile`.
#[derive(Clone, Debug, PartialEq)]
pub struct LineHotspot {
    pub file_index: u32,
    pub line: u32,
    pub hits: u64,
    pub exclusive_us: f64,
}

/// Inclusive per-function/method call hotspot summary in `StructuredProfile`.
#[derive(Clone, Debug, PartialEq)]
pub struct CallHotspot {
    pub file_index: u32,
    pub entry_line: u32,
    pub name: String,
    pub calls: u64,
    pub inclusive_us: f64,
    pub max_depth: u16,
}

/// Complete per-run structured trace snapshot attached to `Report`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructuredTrace {
    pub events: Vec<StructuredTraceEvent>,
    pub dropped: u64,
    pub total_events: u64,
}

/// Complete per-run QPC/monotonic profiler snapshot attached to `Report`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructuredProfile {
    pub total_line_executions: u64,
    pub total_measured_us: f64,
    pub unique_lines_executed: u64,
    pub hotspots: Vec<LineHotspot>,
    pub call_hotspots: Vec<CallHotspot>,
}

/// Per-run in-memory structured trace & call profiler (zero cost when off).
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct TraceRecorder {
    start: std::time::Instant,
    capacity: usize,
    events: Vec<StructuredTraceEvent>,
    head: usize,
    seq: u64,
    dropped: u64,
    last_line: Option<(u32, std::time::Instant)>,
    line_stats: BTreeMap<u32, (u64, f64)>,
    call_stack: Vec<(String, u32, u16, std::time::Instant)>,
    call_stats: BTreeMap<(u32, String), (u64, f64, u16)>,
}

#[cfg(feature = "std")]
impl TraceRecorder {
    pub fn new(capacity: usize) -> Self {
        let cap = if capacity == 0 {
            DEFAULT_TRACE_CAPACITY
        } else {
            capacity.clamp(1, MAX_TRACE_CAPACITY)
        };
        Self {
            start: std::time::Instant::now(),
            capacity: cap,
            events: Vec::with_capacity(cap.min(4096)),
            head: 0,
            seq: 0,
            dropped: 0,
            last_line: None,
            line_stats: BTreeMap::new(),
            call_stack: Vec::new(),
            call_stats: BTreeMap::new(),
        }
    }

    #[inline]
    fn elapsed_us_at(&self, t: std::time::Instant) -> f64 {
        t.saturating_duration_since(self.start).as_secs_f64() * 1_000_000.0
    }

    fn push_event(&mut self, mut ev: StructuredTraceEvent) {
        self.seq += 1;
        ev.seq = self.seq;
        if self.events.len() < self.capacity {
            self.events.push(ev);
        } else {
            self.events[self.head] = ev;
            self.head = (self.head + 1) % self.capacity;
            self.dropped += 1;
        }
    }

    pub fn record_line(&mut self, line: u32, depth: u16) {
        let now = std::time::Instant::now();
        if let Some((prev_line, prev_t)) = self.last_line {
            let dt_us = now.saturating_duration_since(prev_t).as_secs_f64() * 1_000_000.0;
            self.line_stats.entry(prev_line).or_insert((0, 0.0)).1 += dt_us;
        }
        self.line_stats.entry(line).or_insert((0, 0.0)).0 += 1;
        self.last_line = Some((line, now));
        let ts_us = self.elapsed_us_at(now);
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "line",
            line,
            file_index: 0,
            depth,
            ts_us,
            api: None,
            args: None,
            ret: None,
            last_error: None,
            duration_us: None,
            text: None,
        });
    }

    pub fn record_call_enter(&mut self, name: &str, entry_line: u32, depth: u16) {
        let now = std::time::Instant::now();
        let ts_us = self.elapsed_us_at(now);
        let key = (entry_line, name.to_string());
        let stat = self.call_stats.entry(key).or_insert((0, 0.0, 0));
        stat.0 += 1;
        if depth > stat.2 {
            stat.2 = depth;
        }
        if self.call_stack.len() < 256 {
            self.call_stack
                .push((name.to_string(), entry_line, depth, now));
        }
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "call_enter",
            line: entry_line,
            file_index: 0,
            depth,
            ts_us,
            api: None,
            args: None,
            ret: None,
            last_error: None,
            duration_us: None,
            text: Some(name.to_string()),
        });
    }

    pub fn record_call_leave(&mut self, new_depth: u16) {
        let now = std::time::Instant::now();
        let ts_us = self.elapsed_us_at(now);
        while let Some((_, _, frame_depth, _)) = self.call_stack.last() {
            if *frame_depth <= new_depth {
                break;
            }
            let (name, entry_line, _, enter_t) = self.call_stack.pop().expect("non-empty");
            let inc_us = now.saturating_duration_since(enter_t).as_secs_f64() * 1_000_000.0;
            self.call_stats
                .entry((entry_line, name.clone()))
                .or_insert((0, 0.0, 0))
                .1 += inc_us;
            self.push_event(StructuredTraceEvent {
                seq: 0,
                kind: "call_leave",
                line: entry_line,
                file_index: 0,
                depth: new_depth,
                ts_us,
                api: None,
                args: None,
                ret: None,
                last_error: None,
                duration_us: None,
                text: Some(name),
            });
        }
    }

    pub fn record_throw(&mut self, line: u32, depth: u16, text: &str) {
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "throw",
            line,
            file_index: 0,
            depth,
            ts_us,
            api: None,
            args: None,
            ret: None,
            last_error: None,
            duration_us: None,
            text: Some(text.to_string()),
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_win32(
        &mut self,
        line: u32,
        depth: u16,
        api: &str,
        args: &str,
        ret: &str,
        last_error: u32,
        duration_us: f64,
    ) {
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "win32",
            line,
            file_index: 0,
            depth,
            ts_us,
            api: Some(api.to_string()),
            args: Some(args.to_string()),
            ret: Some(ret.to_string()),
            last_error: Some(last_error),
            duration_us: Some(duration_us),
            text: None,
        });
    }

    pub fn finish(mut self) -> (StructuredTrace, StructuredProfile) {
        let now = std::time::Instant::now();
        if let Some((prev_line, prev_t)) = self.last_line.take() {
            let dt_us = now.saturating_duration_since(prev_t).as_secs_f64() * 1_000_000.0;
            self.line_stats.entry(prev_line).or_insert((0, 0.0)).1 += dt_us;
        }
        while let Some((name, entry_line, _, enter_t)) = self.call_stack.pop() {
            let inc_us = now.saturating_duration_since(enter_t).as_secs_f64() * 1_000_000.0;
            self.call_stats
                .entry((entry_line, name))
                .or_insert((0, 0.0, 0))
                .1 += inc_us;
        }
        if self.head > 0 && self.head < self.events.len() {
            self.events.rotate_left(self.head);
        }
        let mut total_line_executions = 0u64;
        let mut total_measured_us = 0.0f64;
        let mut hotspots = Vec::with_capacity(self.line_stats.len());
        for (line, (hits, exclusive_us)) in self.line_stats {
            total_line_executions += hits;
            total_measured_us += exclusive_us;
            hotspots.push(LineHotspot {
                file_index: 0,
                line,
                hits,
                exclusive_us,
            });
        }
        hotspots.sort_by(|a, b| {
            b.exclusive_us
                .total_cmp(&a.exclusive_us)
                .then_with(|| b.hits.cmp(&a.hits))
                .then_with(|| a.line.cmp(&b.line))
        });
        let mut call_hotspots = Vec::with_capacity(self.call_stats.len());
        for ((entry_line, name), (calls, inclusive_us, max_depth)) in self.call_stats {
            call_hotspots.push(CallHotspot {
                file_index: 0,
                entry_line,
                name,
                calls,
                inclusive_us,
                max_depth,
            });
        }
        call_hotspots.sort_by(|a, b| {
            b.inclusive_us
                .total_cmp(&a.inclusive_us)
                .then_with(|| b.calls.cmp(&a.calls))
                .then_with(|| a.entry_line.cmp(&b.entry_line))
        });
        let unique_lines_executed = hotspots.len() as u64;
        let trace = StructuredTrace {
            events: self.events,
            dropped: self.dropped,
            total_events: self.seq,
        };
        let profile = StructuredProfile {
            total_line_executions,
            total_measured_us,
            unique_lines_executed,
            hotspots,
            call_hotspots,
        };
        (trace, profile)
    }
}

/// Whether the trace of the run is asked for.
///
/// The variable is read once, and the answer does not change while the
/// run goes on: the check of every event is one read of a flag.
#[cfg(feature = "std")]
pub(crate) fn is_asked() -> bool {
    static THE_ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THE_ANSWER.get_or_init(|| std::env::var_os("AHK_TRACE_JSONL").is_some())
}

/// Whether the trace of the run is asked for.
///
/// The crate runs on a target that has no files, and a trace that has
/// nowhere to go is no trace.
#[cfg(not(feature = "std"))]
pub(crate) fn is_asked() -> bool {
    false
}

/// Whether the trace of the globals is asked for.
///
/// The globals are traced when the file of the trace is asked for and
/// when the variables are asked for as well: the trace of them costs a
/// comparison of the value that changed, and a change of a global is
/// rare.
#[cfg(feature = "std")]
pub(crate) fn the_vars_are_asked() -> bool {
    static THE_ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    is_asked() && *THE_ANSWER.get_or_init(|| std::env::var_os("AHK_TRACE_VARS").is_some())
}

/// Whether the trace of the globals is asked for.
#[cfg(not(feature = "std"))]
pub(crate) fn the_vars_are_asked() -> bool {
    false
}

/// The trace of a native call.
///
/// The target is the one the script wrote, the arguments are the ones it
/// gave -- the numbers as numbers and the texts as texts -- and the
/// answer is the number the call returned: a text is not a number, and a
/// call that failed has no answer at all.
pub(crate) fn dll_call(target: &str, args: &[Value], result: Option<&Value>) {
    if !is_asked() {
        return;
    }
    let mut object = Object::new(96);
    object.text("kind", "dllcall");
    object.text("fn", target);
    object.field("args", |out| {
        out.push('[');
        for (index, argument) in args.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            match argument {
                Value::Int(number) => {
                    let _ = write!(out, "{number}");
                }
                Value::Float(number) if number.is_finite() => {
                    let _ = write!(out, "{number}");
                }
                Value::Text(text) => crate::json::write_text(out, text),
                // A reference is the variable that the script named: the
                // name of it is the name the script wrote.
                Value::Reference(reference) => {
                    crate::json::write_text(out, &reference.name);
                }
                other => crate::json::write_text(out, &other.to_text()),
            }
        }
        out.push(']');
    });
    object.field("result", |out| match result {
        Some(Value::Int(number)) => {
            let _ = write!(out, "{number}");
        }
        Some(Value::Float(number)) if number.is_finite() => {
            let _ = write!(out, "{number}");
        }
        // A text is not a number, and a call that failed has no answer.
        _ => out.push_str("null"),
    });
    write(&object.finish());
}

/// The trace of a message of a window.
///
/// The message is the one that the runtime dispatches to the handler of
/// the script, and the handle is the one of the window that received it.
pub(crate) fn gui_message(hwnd: i64, msg: i64, wparam: i64, lparam: i64) {
    if !is_asked() {
        return;
    }
    let mut object = Object::new(96);
    object.text("kind", "gui_message");
    object.number("hwnd", hwnd);
    object.number("msg", msg);
    object.number("wparam", wparam);
    object.number("lparam", lparam);
    write(&object.finish());
}

/// The trace of a timer that ran.
///
/// The name is the name of the function of the script that the timer
/// runs, and the period is the milliseconds between two runs: a negative
/// period is a timer that runs once.
pub(crate) fn timer(name: &str, period: i64) {
    if !is_asked() {
        return;
    }
    let mut object = Object::new(64);
    object.text("kind", "timer");
    object.text("name", name);
    object.number("period", period);
    write(&object.finish());
}

/// The trace of a global that changed.
///
/// The name is the name of the variable in the table of the globals --
/// the lower case of it, because that is the key the runtime keeps it
/// under -- and the value is the text of the value it holds.
pub(crate) fn variable(name: &str, value: &str) {
    if !the_vars_are_asked() {
        return;
    }
    let mut object = Object::new(64);
    object.text("kind", "var");
    object.text("name", name);
    object.text("value", value);
    write(&object.finish());
}

/// Write a line of the trace, and flush it.
///
/// The line is written whole and flushed, so that a run which hangs
/// still leaves a trace that can be read.
#[cfg(feature = "std")]
fn write(line: &str) {
    writer::write(line);
}

/// Write a line of the trace.
///
/// The crate runs on a target that has no files, and a trace that has
/// nowhere to go is no trace.
#[cfg(not(feature = "std"))]
fn write(_line: &str) {}

/// The file of the trace.
///
/// The file is opened by the first thread that writes a line, and it is
/// truncated then. The other threads open it to append to it, and the
/// lock keeps two lines from crossing each other.
#[cfg(feature = "std")]
mod writer {
    use std::cell::RefCell;
    use std::fs::{File, OpenOptions};
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    // The file of each thread: a thread opens its own and writes in it.
    thread_local! {
        static THE_FILE: RefCell<Option<File>> = const { RefCell::new(None) };
    }

    /// The lock that keeps two threads from writing at the same time.
    static THE_LOCK: Mutex<()> = Mutex::new(());

    /// Whether the file was truncated already.
    static THE_FILE_WAS_MADE: AtomicBool = AtomicBool::new(false);

    /// Whether the failure to open the file was said already.
    static THE_FAILURE_WAS_SAID: AtomicBool = AtomicBool::new(false);

    /// The path of the file of the trace.
    fn the_path() -> Option<&'static PathBuf> {
        static THE_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
        THE_PATH
            .get_or_init(|| std::env::var_os("AHK_TRACE_JSONL").map(PathBuf::from))
            .as_ref()
    }

    /// Write a line in the file of the trace, and flush it.
    pub(super) fn write(line: &str) {
        let Some(path) = the_path() else {
            return;
        };
        let Ok(_lock) = THE_LOCK.lock() else {
            return;
        };
        THE_FILE.with(|held| {
            let mut held = held.borrow_mut();
            if held.is_none() {
                let Some(file) = the_file_is_opened(path) else {
                    return;
                };
                *held = Some(file);
            }
            let Some(file) = held.as_mut() else {
                return;
            };
            let _ = file.write_all(line.as_bytes());
            let _ = file.write_all(b"\n");
            let _ = file.flush();
        });
    }

    /// The file of the trace, opened: the first one truncates it, and the
    /// others append to it.
    fn the_file_is_opened(path: &Path) -> Option<File> {
        let mut options = OpenOptions::new();
        options.write(true).create(true);
        if THE_FILE_WAS_MADE.swap(true, Ordering::SeqCst) {
            options.append(true);
        } else {
            options.truncate(true);
        }
        match options.open(path) {
            Ok(file) => Some(file),
            Err(error) => {
                if !THE_FAILURE_WAS_SAID.swap(true, Ordering::SeqCst) {
                    eprintln!("the trace of the run could not be written: {error}");
                }
                None
            }
        }
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn trace_recorder_captures_events_and_wraps_ring_cleanly() {
        let mut rec = TraceRecorder::new(4);
        rec.record_line(1, 1);
        rec.record_call_enter("Foo", 10, 2);
        rec.record_line(11, 2);
        rec.record_win32(12, 2, "kernel32\\GetTickCount", "", "123", 0, 5.5);
        rec.record_throw(13, 2, "boom");
        rec.record_call_leave(1);

        let (trace, profile) = rec.finish();
        assert_eq!(trace.total_events, 6);
        assert_eq!(trace.dropped, 2);
        assert_eq!(trace.events.len(), 4);
        // After rotate_left, surviving events must be strictly chronological.
        let seqs: Vec<u64> = trace.events.iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![3, 4, 5, 6]);
        assert_eq!(trace.events[1].kind, "win32");
        assert_eq!(trace.events[1].api.as_deref(), Some("kernel32\\GetTickCount"));
        assert_eq!(trace.events[2].kind, "throw");
        assert_eq!(trace.events[3].kind, "call_leave");

        assert_eq!(profile.total_line_executions, 2);
        assert_eq!(profile.unique_lines_executed, 2);
        assert_eq!(profile.call_hotspots.len(), 1);
        assert_eq!(profile.call_hotspots[0].name, "Foo");
        assert_eq!(profile.call_hotspots[0].calls, 1);
        assert_eq!(profile.call_hotspots[0].max_depth, 2);
    }
}
