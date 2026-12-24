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
use alloc::format;
use alloc::string::String;
#[cfg(feature = "std")]
use alloc::string::ToString;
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

/// Bitmask selecting which structured trace event kinds to retain in `events`.
///
/// Diagnostics counters (`DiagnosticsSummary`) and line/call profiling are still
/// updated for every event even when filtered out of the raw `events` stream, so
/// `--trace-filter=dll,timer,gui,throw,err` keeps trace payloads small on large
/// scripts without losing summary visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceFilter(u32);

impl TraceFilter {
    pub const NONE: Self = Self(0);
    pub const LINE: Self = Self(1 << 0);
    pub const CALL: Self = Self(1 << 1);
    pub const DLL: Self = Self(1 << 2);
    pub const TIMER: Self = Self(1 << 3);
    pub const GUI: Self = Self(1 << 4);
    pub const THROW: Self = Self(1 << 5);
    pub const ERR: Self = Self(1 << 6);
    pub const NOTE: Self = Self(1 << 7);
    pub const ALL: Self = Self(0xFF);

    #[inline]
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Parse a comma-separated filter spec (e.g. `"dll,timer,gui,throw,err"`, `"all,-line"`, or `"-line"`).
    pub fn parse(spec: &str) -> Result<Self, String> {
        let trimmed = spec.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
            return Ok(Self::ALL);
        }
        if trimmed.eq_ignore_ascii_case("none") {
            return Ok(Self::NONE);
        }
        let mut mask = Self::NONE;
        let mut initialized = false;
        for raw in trimmed.split(',') {
            let token = raw.trim().to_ascii_lowercase();
            if token.is_empty() {
                continue;
            }
            let (negate, name) = if let Some(rest) = token.strip_prefix('-') {
                (true, rest)
            } else {
                (false, token.as_str())
            };
            if !initialized {
                mask = if negate { Self::ALL } else { Self::NONE };
                initialized = true;
            }
            let bit = match name {
                "all" => Self::ALL,
                "line" | "lines" => Self::LINE,
                "call" | "calls" => Self::CALL,
                "dll" | "dllcall" | "win32" => Self::DLL,
                "timer" | "timers" => Self::TIMER,
                "gui" | "window" | "windows" => Self::GUI,
                "throw" | "throws" | "exception" => Self::THROW,
                "err" | "error" | "errorlevel" => Self::ERR,
                "note" | "notes" => Self::NOTE,
                other => {
                    return Err(format!(
                        "unknown --trace-filter token `{other}` (expected any of: all, line, call, dll, timer, gui, throw, err, note; prefix with `-` to exclude)"
                    ));
                }
            };
            if negate {
                mask = Self(mask.0 & !bit.0);
            } else {
                mask = mask.union(bit);
            }
        }
        Ok(mask)
    }
}

impl Default for TraceFilter {
    fn default() -> Self {
        Self::ALL
    }
}

/// Aggregated failed `DllCall` diagnostic entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedDllCall {
    pub file_index: u32,
    pub line: u32,
    pub api: String,
    pub last_error: u32,
    pub error: String,
    pub count: u64,
}

/// Aggregated timer lifecycle diagnostic entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerStat {
    pub name: String,
    pub scheduled: u64,
    pub fired: u64,
    pub deleted: u64,
    pub last_period: i64,
}

/// Aggregated thrown exception diagnostic entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThrowStat {
    pub file_index: u32,
    pub line: u32,
    pub message: String,
    pub count: u64,
}

/// Compact bug-hunt diagnostics summary attached to `StructuredTrace`.
///
/// Computed across the entire run (including events dropped from the ring buffer
/// or excluded by `TraceFilter`) so triage scripts can pinpoint failed `DllCall`s,
/// un-fired timers, missing GUIs, throws, and `ErrorLevel` transitions immediately.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiagnosticsSummary {
    pub dll_calls_total: u64,
    pub dll_calls_failed: u64,
    pub failed_dll_calls: Vec<FailedDllCall>,
    pub timers_scheduled: u64,
    pub timers_fired: u64,
    pub timers_deleted: u64,
    pub timers: Vec<TimerStat>,
    pub guis_created: u64,
    pub guis_shown: u64,
    pub guis_destroyed: u64,
    pub throws_total: u64,
    pub throws: Vec<ThrowStat>,
    pub error_level_nonzero: u64,
}

/// Complete per-run structured trace snapshot attached to `Report`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructuredTrace {
    pub files: Vec<String>,
    pub events: Vec<StructuredTraceEvent>,
    pub head_kept: usize,
    pub dropped: u64,
    pub total_events: u64,
    pub diagnostics: DiagnosticsSummary,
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
    head_capacity: usize,
    tail_capacity: usize,
    filter: TraceFilter,
    files: Vec<String>,
    file_indices: BTreeMap<String, u32>,
    head_events: Vec<StructuredTraceEvent>,
    events: Vec<StructuredTraceEvent>,
    head: usize,
    seq: u64,
    dropped: u64,
    last_line: Option<(u32, u32, std::time::Instant)>,
    line_stats: BTreeMap<(u32, u32), (u64, f64)>,
    call_stack: Vec<(u32, String, u32, u16, std::time::Instant)>,
    call_stats: BTreeMap<(u32, u32, String), (u64, f64, u16)>,
    dll_calls_total: u64,
    dll_calls_failed: u64,
    failed_dll_map: BTreeMap<(u32, u32, String, u32, String), u64>,
    timers_scheduled: u64,
    timers_fired: u64,
    timers_deleted: u64,
    timer_map: BTreeMap<String, (u64, u64, u64, i64)>,
    guis_created: u64,
    guis_shown: u64,
    guis_destroyed: u64,
    throws_total: u64,
    throw_map: BTreeMap<(u32, u32, String), u64>,
    error_level_nonzero: u64,
}

#[cfg(feature = "std")]
impl TraceRecorder {
    pub fn new(capacity: usize) -> Self {
        Self::with_options(capacity, 0, TraceFilter::ALL)
    }

    pub fn with_options(capacity: usize, head_capacity: usize, filter: TraceFilter) -> Self {
        let cap = if capacity == 0 {
            DEFAULT_TRACE_CAPACITY
        } else {
            capacity.clamp(1, MAX_TRACE_CAPACITY)
        };
        let head_cap = head_capacity.min(cap);
        let tail_cap = cap.saturating_sub(head_cap);
        Self {
            start: std::time::Instant::now(),
            head_capacity: head_cap,
            tail_capacity: tail_cap,
            filter,
            files: Vec::new(),
            file_indices: BTreeMap::new(),
            head_events: Vec::with_capacity(head_cap.min(2048)),
            events: Vec::with_capacity(tail_cap.min(4096)),
            head: 0,
            seq: 0,
            dropped: 0,
            last_line: None,
            line_stats: BTreeMap::new(),
            call_stack: Vec::new(),
            call_stats: BTreeMap::new(),
            dll_calls_total: 0,
            dll_calls_failed: 0,
            failed_dll_map: BTreeMap::new(),
            timers_scheduled: 0,
            timers_fired: 0,
            timers_deleted: 0,
            timer_map: BTreeMap::new(),
            guis_created: 0,
            guis_shown: 0,
            guis_destroyed: 0,
            throws_total: 0,
            throw_map: BTreeMap::new(),
            error_level_nonzero: 0,
        }
    }

    /// Intern a source file path and return its stable `file_index`.
    pub fn file_index_of(&mut self, path: &str) -> u32 {
        if let Some(&idx) = self.file_indices.get(path) {
            return idx;
        }
        let idx = self.files.len() as u32;
        self.files.push(path.to_string());
        self.file_indices.insert(path.to_string(), idx);
        idx
    }

    #[inline]
    fn elapsed_us_at(&self, t: std::time::Instant) -> f64 {
        t.saturating_duration_since(self.start).as_secs_f64() * 1_000_000.0
    }

    fn push_event(&mut self, mut ev: StructuredTraceEvent) {
        self.seq += 1;
        ev.seq = self.seq;
        if self.head_events.len() < self.head_capacity {
            self.head_events.push(ev);
        } else if self.tail_capacity == 0 {
            self.dropped += 1;
        } else if self.events.len() < self.tail_capacity {
            self.events.push(ev);
        } else {
            self.events[self.head] = ev;
            self.head = (self.head + 1) % self.tail_capacity;
            self.dropped += 1;
        }
    }

    pub fn record_line(&mut self, line: u32, depth: u16) {
        self.record_line_in_file(0, line, depth);
    }

    pub fn record_line_in_file(&mut self, file_index: u32, line: u32, depth: u16) {
        let now = std::time::Instant::now();
        if let Some((prev_file, prev_line, prev_t)) = self.last_line {
            let dt_us = now.saturating_duration_since(prev_t).as_secs_f64() * 1_000_000.0;
            self.line_stats
                .entry((prev_file, prev_line))
                .or_insert((0, 0.0))
                .1 += dt_us;
        }
        self.line_stats
            .entry((file_index, line))
            .or_insert((0, 0.0))
            .0 += 1;
        self.last_line = Some((file_index, line, now));
        if !self.filter.contains(TraceFilter::LINE) {
            return;
        }
        let ts_us = self.elapsed_us_at(now);
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "line",
            line,
            file_index,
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
        self.record_call_enter_in_file(0, name, entry_line, depth);
    }

    pub fn record_call_enter_in_file(
        &mut self,
        file_index: u32,
        name: &str,
        entry_line: u32,
        depth: u16,
    ) {
        let now = std::time::Instant::now();
        let ts_us = self.elapsed_us_at(now);
        let key = (file_index, entry_line, name.to_string());
        let stat = self.call_stats.entry(key).or_insert((0, 0.0, 0));
        stat.0 += 1;
        if depth > stat.2 {
            stat.2 = depth;
        }
        if self.call_stack.len() < 256 {
            self.call_stack
                .push((file_index, name.to_string(), entry_line, depth, now));
        }
        if !self.filter.contains(TraceFilter::CALL) {
            return;
        }
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "call_enter",
            line: entry_line,
            file_index,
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
        while let Some((_, _, _, frame_depth, _)) = self.call_stack.last() {
            if *frame_depth <= new_depth {
                break;
            }
            let (file_index, name, entry_line, _, enter_t) =
                self.call_stack.pop().expect("non-empty");
            let inc_us = now.saturating_duration_since(enter_t).as_secs_f64() * 1_000_000.0;
            self.call_stats
                .entry((file_index, entry_line, name.clone()))
                .or_insert((0, 0.0, 0))
                .1 += inc_us;
            if !self.filter.contains(TraceFilter::CALL) {
                continue;
            }
            self.push_event(StructuredTraceEvent {
                seq: 0,
                kind: "call_leave",
                line: entry_line,
                file_index,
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
        self.record_throw_in_file(0, line, depth, text);
    }

    pub fn record_throw_in_file(&mut self, file_index: u32, line: u32, depth: u16, text: &str) {
        self.throws_total += 1;
        if self.throw_map.len() < 256 || self.throw_map.contains_key(&(file_index, line, text.to_string())) {
            *self
                .throw_map
                .entry((file_index, line, text.to_string()))
                .or_insert(0) += 1;
        }
        if !self.filter.contains(TraceFilter::THROW) {
            return;
        }
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "throw",
            line,
            file_index,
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
        self.record_win32_outcome(0, line, depth, api, args, ret, true, last_error, duration_us, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_win32_outcome(
        &mut self,
        file_index: u32,
        line: u32,
        depth: u16,
        api: &str,
        args: &str,
        ret: &str,
        ok: bool,
        last_error: u32,
        duration_us: f64,
        error_msg: Option<&str>,
    ) {
        self.dll_calls_total += 1;
        if !ok {
            self.dll_calls_failed += 1;
            let err_text = error_msg.unwrap_or("DllCall failed").to_string();
            let key = (file_index, line, api.to_string(), last_error, err_text);
            if self.failed_dll_map.len() < 256 || self.failed_dll_map.contains_key(&key) {
                *self.failed_dll_map.entry(key).or_insert(0) += 1;
            }
        }
        if !self.filter.contains(TraceFilter::DLL) {
            return;
        }
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "win32",
            line,
            file_index,
            depth,
            ts_us,
            api: Some(api.to_string()),
            args: Some(args.to_string()),
            ret: Some(ret.to_string()),
            last_error: Some(last_error),
            duration_us: Some(duration_us),
            text: error_msg.map(ToString::to_string),
        });
    }

    pub fn record_timer(
        &mut self,
        file_index: u32,
        line: u32,
        depth: u16,
        action: &str,
        name: &str,
        period: i64,
    ) {
        let entry = self
            .timer_map
            .entry(name.to_string())
            .or_insert((0, 0, 0, period));
        match action {
            "schedule" => {
                self.timers_scheduled += 1;
                entry.0 += 1;
                entry.3 = period;
            }
            "fire" => {
                self.timers_fired += 1;
                entry.1 += 1;
                entry.3 = period;
            }
            "delete" => {
                self.timers_deleted += 1;
                entry.2 += 1;
            }
            _ => {}
        }
        if !self.filter.contains(TraceFilter::TIMER) {
            return;
        }
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "timer",
            line,
            file_index,
            depth,
            ts_us,
            api: Some(name.to_string()),
            args: Some(format!("{action} period={period}")),
            ret: None,
            last_error: None,
            duration_us: None,
            text: None,
        });
    }

    pub fn record_gui(
        &mut self,
        file_index: u32,
        line: u32,
        depth: u16,
        action: &str,
        name: &str,
        detail: &str,
    ) {
        match action {
            "create" => self.guis_created += 1,
            "show" => self.guis_shown += 1,
            "destroy" => self.guis_destroyed += 1,
            _ => {}
        }
        if !self.filter.contains(TraceFilter::GUI) {
            return;
        }
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        let text = if detail.is_empty() {
            action.to_string()
        } else {
            format!("{action}: {detail}")
        };
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "gui",
            line,
            file_index,
            depth,
            ts_us,
            api: Some(name.to_string()),
            args: None,
            ret: None,
            last_error: None,
            duration_us: None,
            text: Some(text),
        });
    }

    pub fn record_error_level(
        &mut self,
        file_index: u32,
        line: u32,
        depth: u16,
        value: &str,
    ) {
        self.error_level_nonzero += 1;
        if !self.filter.contains(TraceFilter::ERR) {
            return;
        }
        let ts_us = self.elapsed_us_at(std::time::Instant::now());
        self.push_event(StructuredTraceEvent {
            seq: 0,
            kind: "error_level",
            line,
            file_index,
            depth,
            ts_us,
            api: None,
            args: None,
            ret: None,
            last_error: None,
            duration_us: None,
            text: Some(value.to_string()),
        });
    }

    pub fn finish(mut self) -> (StructuredTrace, StructuredProfile) {
        let now = std::time::Instant::now();
        if let Some((prev_file, prev_line, prev_t)) = self.last_line.take() {
            let dt_us = now.saturating_duration_since(prev_t).as_secs_f64() * 1_000_000.0;
            self.line_stats
                .entry((prev_file, prev_line))
                .or_insert((0, 0.0))
                .1 += dt_us;
        }
        while let Some((file_index, name, entry_line, _, enter_t)) = self.call_stack.pop() {
            let inc_us = now.saturating_duration_since(enter_t).as_secs_f64() * 1_000_000.0;
            self.call_stats
                .entry((file_index, entry_line, name))
                .or_insert((0, 0.0, 0))
                .1 += inc_us;
        }
        if self.head > 0 && self.head < self.events.len() {
            self.events.rotate_left(self.head);
        }
        let head_kept = self.head_events.len();
        let events = if self.head_events.is_empty() {
            self.events
        } else {
            let mut combined = self.head_events;
            combined.extend(self.events);
            combined
        };
        let mut total_line_executions = 0u64;
        let mut total_measured_us = 0.0f64;
        let mut hotspots = Vec::with_capacity(self.line_stats.len());
        for ((file_index, line), (hits, exclusive_us)) in self.line_stats {
            total_line_executions += hits;
            total_measured_us += exclusive_us;
            hotspots.push(LineHotspot {
                file_index,
                line,
                hits,
                exclusive_us,
            });
        }
        hotspots.sort_by(|a, b| {
            b.exclusive_us
                .total_cmp(&a.exclusive_us)
                .then_with(|| b.hits.cmp(&a.hits))
                .then_with(|| a.file_index.cmp(&b.file_index))
                .then_with(|| a.line.cmp(&b.line))
        });
        let mut call_hotspots = Vec::with_capacity(self.call_stats.len());
        for ((file_index, entry_line, name), (calls, inclusive_us, max_depth)) in self.call_stats {
            call_hotspots.push(CallHotspot {
                file_index,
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
                .then_with(|| a.file_index.cmp(&b.file_index))
                .then_with(|| a.entry_line.cmp(&b.entry_line))
        });
        let mut failed_dll_calls: Vec<FailedDllCall> = self
            .failed_dll_map
            .into_iter()
            .map(
                |((file_index, line, api, last_error, error), count)| FailedDllCall {
                    file_index,
                    line,
                    api,
                    last_error,
                    error,
                    count,
                },
            )
            .collect();
        failed_dll_calls.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.api.cmp(&b.api))
                .then_with(|| a.line.cmp(&b.line))
        });
        failed_dll_calls.truncate(64);
        let mut timers: Vec<TimerStat> = self
            .timer_map
            .into_iter()
            .map(|(name, (scheduled, fired, deleted, last_period))| TimerStat {
                name,
                scheduled,
                fired,
                deleted,
                last_period,
            })
            .collect();
        timers.sort_by(|a, b| {
            b.scheduled
                .cmp(&a.scheduled)
                .then_with(|| b.fired.cmp(&a.fired))
                .then_with(|| a.name.cmp(&b.name))
        });
        timers.truncate(64);
        let mut throw_heap: crate::bpath_prim::Heap4<ThrowStat> =
            crate::bpath_prim::Heap4::with_capacity(self.throw_map.len().min(32));
        for ((file_index, line, message), count) in self.throw_map {
            let key = (count.min(u64::from(u32::MAX)) << 32) | u64::from(!line);
            throw_heap.push_top_k(
                32,
                key,
                ThrowStat {
                    file_index,
                    line,
                    message,
                    count,
                },
            );
        }
        let mut throws = throw_heap.into_values();
        throws.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.file_index.cmp(&b.file_index))
                .then_with(|| a.message.cmp(&b.message))
        });
        let diagnostics = DiagnosticsSummary {
            dll_calls_total: self.dll_calls_total,
            dll_calls_failed: self.dll_calls_failed,
            failed_dll_calls,
            timers_scheduled: self.timers_scheduled,
            timers_fired: self.timers_fired,
            timers_deleted: self.timers_deleted,
            timers,
            guis_created: self.guis_created,
            guis_shown: self.guis_shown,
            guis_destroyed: self.guis_destroyed,
            throws_total: self.throws_total,
            throws,
            error_level_nonzero: self.error_level_nonzero,
        };
        let unique_lines_executed = hotspots.len() as u64;
        let trace = StructuredTrace {
            files: self.files,
            events,
            head_kept,
            dropped: self.dropped,
            total_events: self.seq,
            diagnostics,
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

    #[test]
    fn trace_recorder_head_tail_filter_and_diagnostics_work_together() {
        let filter = TraceFilter::parse("dll,timer,gui,throw,err").expect("valid filter");
        let mut rec = TraceRecorder::with_options(5, 2, filter);
        let f0 = rec.file_index_of("main.ahk");
        let f1 = rec.file_index_of("lib/util.ahk");
        assert_eq!(f0, 0);
        assert_eq!(f1, 1);

        // Lines are filtered out of raw events, but still counted in profile.
        rec.record_line_in_file(f0, 1, 1);
        rec.record_line_in_file(f1, 10, 1);
        // First two accepted events are pinned in head_events:
        rec.record_gui(f0, 2, 1, "create", "PVwin", "Main");
        rec.record_timer(f0, 3, 1, "schedule", "InitTimer", -50);
        // Subsequent events go into the 3-slot tail ring buffer:
        rec.record_win32_outcome(f1, 11, 2, "gdiplus\\GdipFoo", "1, 2", "", false, 87, 3.0, Some("missing export"));
        rec.record_win32_outcome(f1, 11, 2, "gdiplus\\GdipFoo", "1, 2", "", false, 87, 2.5, Some("missing export"));
        rec.record_timer(f0, 3, 1, "fire", "InitTimer", -50);
        rec.record_error_level(f1, 12, 2, "-4");
        rec.record_throw_in_file(f1, 13, 2, "boom");

        let (trace, profile) = rec.finish();
        assert_eq!(trace.files, vec!["main.ahk", "lib/util.ahk"]);
        assert_eq!(trace.head_kept, 2);
        assert_eq!(trace.total_events, 7);
        assert_eq!(trace.dropped, 2);
        assert_eq!(trace.events.len(), 5);
        // Startup head events [1, 2] are preserved alongside tail [5, 6, 7]!
        let seqs: Vec<u64> = trace.events.iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![1, 2, 5, 6, 7]);
        assert_eq!(trace.events[0].kind, "gui");
        assert_eq!(trace.events[1].kind, "timer");
        assert_eq!(trace.events[3].kind, "error_level");
        assert_eq!(trace.events[4].kind, "throw");

        assert_eq!(trace.diagnostics.dll_calls_total, 2);
        assert_eq!(trace.diagnostics.dll_calls_failed, 2);
        assert_eq!(trace.diagnostics.failed_dll_calls.len(), 1);
        assert_eq!(trace.diagnostics.failed_dll_calls[0].count, 2);
        assert_eq!(trace.diagnostics.failed_dll_calls[0].api, "gdiplus\\GdipFoo");
        assert_eq!(trace.diagnostics.timers_scheduled, 1);
        assert_eq!(trace.diagnostics.timers_fired, 1);
        assert_eq!(trace.diagnostics.guis_created, 1);
        assert_eq!(trace.diagnostics.error_level_nonzero, 1);
        assert_eq!(trace.diagnostics.throws_total, 1);
        assert_eq!(profile.total_line_executions, 2);
    }
}
