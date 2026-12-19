//! The report of a run, written as the JSON the notes of the runner promise.
//!
//! The fields are the ones of the report, in the order a reader expects
//! them, and the values of the script are written the way their kinds spell
//! them: a whole number as a number, a text as a text, a list as an array,
//! and an object as the class it is and the properties it holds.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::runtime::{Property, Report, Step, TheBox, Value};
use crate::warnings::Warning;

use crate::json::{Object, ObjectWriter};

/// One thread the script made, as the decision D4 asks the report to carry
/// it: the number that names it, the title it was given, whether it still
/// runs, what it wrote and why it stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TheThreadOfTheReport {
    /// The number that names the thread: the main thread is 0 and is not in
    /// the array; the threads the script made count from 1.
    pub id: i64,
    /// The title the thread was given, and the default title when none was
    /// given.
    pub title: String,
    /// Whether the thread still runs when the run ends.
    pub alive: bool,
    /// What that thread wrote to its output, in order.
    pub output: Vec<String>,
    /// The message of the failure that stopped that thread, and nothing
    /// when it did not fail.
    pub error: Option<String>,
}

/// The threads of the last run that ended, in the order the script made
/// them.
///
/// The report of a run carries its own `threads` array
/// ([`crate::runtime::Report::threads`]), which is what the runner writes;
/// this is the same array for the last run that ended, for a caller that
/// has no report in its hand.
pub fn the_threads_of_the_run() -> Vec<TheThreadOfTheReport> {
    #[cfg(feature = "std")]
    {
        THE_THREADS_OF_THE_LAST_RUN
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }
    #[cfg(not(feature = "std"))]
    {
        Vec::new()
    }
}

/// The threads of the last run that ended.
#[cfg(feature = "std")]
static THE_THREADS_OF_THE_LAST_RUN: std::sync::Mutex<Vec<TheThreadOfTheReport>> =
    std::sync::Mutex::new(Vec::new());

/// Say what the threads of the run that ended were.
#[cfg(feature = "std")]
pub(crate) fn the_run_ended_with(threads: &[TheThreadOfTheReport]) {
    *THE_THREADS_OF_THE_LAST_RUN
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = threads.to_vec();
}

/// The report of a run that finished, or of one that failed.
pub fn the_report(report: &Report, notes: &[String]) -> String {
    the_report_with_extra(report, notes, |_| {})
}

/// The report of a run, with the fields of the caller at the end of it.
///
/// WHY it is here: the MCP tells the client which dialect ran the script,
/// and the report is the shape the runner writes. The fields of the
/// caller go at the end, and the report of the runner -- which asks for
/// none -- is the one it has always been.
pub fn the_report_with_extra(
    report: &Report,
    notes: &[String],
    extra: impl FnOnce(&mut Object),
) -> String {
    let mut object = Object::new(1024);
    object.boolean("ok", report.ok);
    object.field("steps", |out| the_steps(out, &report.steps));
    object.field("slow", |out| the_steps(out, &report.slow));
    object.texts("output", &report.output);
    object.text("console", &report.console);
    object.field("warnings", |out| the_warnings(out, &report.warnings));
    object.texts("notes", notes);
    match &report.error {
        Some(error) => object.text("error", error),
        None => object.nothing("error"),
    };
    object.optional_number("error_line", report.error_line.map(i64::from));
    match &report.error_stack {
        Some(stack) => object.text("error_stack", stack),
        None => object.nothing("error_stack"),
    };
    object.optional_number("exit_code", report.exit_code.map(i64::from));
    object.number("elapsed_ms", report.elapsed_ms as i64);
    object.field("variables", |out| the_variables(out, &report.variables));
    // The boxes that answered themselves are the last field of the report
    // of the runner: a client that read the fields before it finds them
    // where it left off.
    object.field("dialogs", |out| the_dialogs(out, &report.dialogs));
    // The report of a run with threads is the report of the main thread plus
    // a `threads` array (the decision D4): the fields above are the ones of
    // the thread the script runs on, and the array carries what the threads
    // it made did.
    object.field("threads", |out| the_threads(out, &report.threads));
    if let Some(tr) = &report.structured_trace {
        object.field("trace", |out| the_structured_trace(out, tr));
    }
    if let Some(pr) = &report.structured_profile {
        object.field("profile", |out| the_structured_profile(out, pr));
    }
    extra(&mut object);
    object.finish()
}

/// The report of a script that did not load.
///
/// The payload is reduced on purpose: a script that does not parse has no
/// run, so it has no `elapsed_ms`, no `exit_code` and no variable.
pub fn the_failure_of_the_load(error: &str, line: u32, column: u32) -> String {
    the_failure_of_the_load_with_extra(error, line, column, |_| {})
}

/// The report of a script that did not load, with the fields of the caller
/// at the end of it.
///
/// WHY it is here: the same reason as the report of the run -- the MCP
/// names the dialect of the script that did not load.
pub fn the_failure_of_the_load_with_extra(
    error: &str,
    line: u32,
    column: u32,
    extra: impl FnOnce(&mut Object),
) -> String {
    let mut object = Object::new(256);
    object.boolean("ok", false);
    object.text("error", error);
    object.number("error_line", i64::from(line));
    object.number("column", i64::from(column));
    // The three lists are empty, and they are written out: a report always
    // carries them, whatever the run did.
    object.field("steps", |out| out.push_str("[]"));
    object.field("output", |out| out.push_str("[]"));
    object.field("console", |out| out.push_str("\"\""));
    object.field("notes", |out| out.push_str("[]"));
    extra(&mut object);
    object.finish()
}

/// The answer of a script that loaded and that did not run.
///
/// The `--check` of the runner asks the question of the load and nothing
/// else: the script is read, the includes are resolved and the script is
/// parsed, and the script never runs. The shape is the shape of the
/// refusal of the load -- the same fields, and the lists empty -- so that
/// a reader of the reports of the runner has one shape to read.
pub fn the_success_of_the_check() -> String {
    let mut object = Object::new(256);
    object.boolean("ok", true);
    object.number("error_line", 0);
    object.number("column", 0);
    // The three lists are empty, and they are written out: a report always
    // carries them, whatever the run did.
    object.field("steps", |out| out.push_str("[]"));
    object.field("output", |out| out.push_str("[]"));
    object.field("console", |out| out.push_str("\"\""));
    object.field("notes", |out| out.push_str("[]"));
    object.finish()
}

/// The steps of the run.
fn the_steps(out: &mut String, steps: &[Step]) {
    out.push('[');
    for (index, step) in steps.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let mut object = ObjectWriter::new(out);
        object.number("line", i64::from(step.line));
        object.text("op", &step.op);
        object.text("detail", &step.detail);
        object.boolean("ok", step.ok);
        object.number("elapsed_ms", step.elapsed_ms as i64);
        object.finish();
    }
    out.push(']');
}

/// The boxes that answered themselves, with what each of them would have
/// shown.
fn the_dialogs(out: &mut String, dialogs: &[TheBox]) {
    out.push('[');
    for (index, dialog) in dialogs.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let mut object = ObjectWriter::new(out);
        object.number("line", i64::from(dialog.line));
        object.number("options", dialog.options);
        object.field("buttons", |out| {
            out.push('[');
            for (index, button) in dialog.buttons.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                crate::json::write_text(out, button);
            }
            out.push(']');
        });
        object.number("icon", dialog.icon);
        object.number("default", dialog.default);
        match dialog.timeout {
            // A time that is not a number has no spelling in the format.
            Some(seconds) if seconds.is_finite() => {
                object.field("timeout", |out| {
                    let _ = write!(out, "{seconds}");
                });
            }
            _ => {
                object.nothing("timeout");
            }
        }
        object.text("answer", &dialog.answer);
        object.text("title", &dialog.title);
        object.text("text", &dialog.text);
        object.finish();
    }
    out.push(']');
}

/// The threads of the run: one object per thread the script made, in the
/// order the threads were made. The main thread is not in the array.
fn the_threads(out: &mut String, threads: &[TheThreadOfTheReport]) {
    out.push('[');
    for (index, thread) in threads.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let mut object = ObjectWriter::new(out);
        object.number("id", thread.id);
        object.text("title", &thread.title);
        object.boolean("alive", thread.alive);
        object.texts("output", &thread.output);
        match &thread.error {
            Some(error) => {
                object.text("error", error);
            }
            None => {
                object.nothing("error");
            }
        }
        object.finish();
    }
    out.push(']');
}

/// The warnings of the script.
fn the_warnings(out: &mut String, warnings: &[Warning]) {
    out.push('[');
    for (index, warning) in warnings.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let mut object = ObjectWriter::new(out);
        object.number("line", i64::from(warning.line));
        object.text("message", &warning.message);
        object.finish();
    }
    out.push(']');
}

/// The variables the script left, in the order of their names.
fn the_variables(out: &mut String, variables: &BTreeMap<String, Value>) {
    out.push('{');
    for (index, (name, value)) in variables.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        crate::json::write_text(out, name);
        out.push(':');
        the_value(out, value);
    }
    out.push('}');
}

/// One value of the script.
fn the_value(out: &mut String, value: &Value) {
    let mut seen = Vec::new();
    the_value_with(out, value, &mut seen);
}

fn the_value_with(out: &mut String, value: &Value, seen: &mut Vec<usize>) {
    match value {
        Value::Int(number) => {
            let _ = write!(out, "{number}");
        }
        Value::Float(number) => {
            if number.is_finite() {
                let _ = write!(out, "{number}");
            } else {
                // The format has no spelling for an infinity or a NaN.
                out.push_str("null");
            }
        }
        Value::Text(text) => crate::json::write_text(out, text),
        // The absent value of the script has no text of its own, and the
        // report writes it as the empty text: a variable that has no value is
        // not a variable of the report at all, and a value that arrives here
        // is the absence that a call gave a parameter.
        Value::Unset | Value::Skipped => crate::json::write_text(out, ""),
        Value::List(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                the_value_with(out, value, seen);
            }
            out.push(']');
        }
        Value::Object(object) => {
            let guard = object.borrow();
            let addr = &*guard as *const crate::runtime::Object as usize;
            if seen.contains(&addr) || seen.len() >= 32 {
                let mut written = ObjectWriter::new(out);
                written.text("class", &guard.class);
                written.boolean("cycle", true);
                written.finish();
                return;
            }
            seen.push(addr);
            let mut written = ObjectWriter::new(out);
            written.text("class", &guard.class);
            written.field("properties", |out| {
                the_properties_with(out, &guard.properties, seen)
            });
            seen.pop();
            written.finish();
        }
        Value::Bytes(bytes) => {
            // The bytes of a buffer are the inside of it: the report names
            // them by their count, and not one by one.
            let bytes = bytes.borrow();
            let mut written = ObjectWriter::new(out);
            written.text("class", "Buffer");
            written.field("size", |out| {
                let _ = write!(out, "{}", bytes.len());
            });
            written.finish();
        }
        Value::MapData(data) => {
            let data = data.borrow();
            let mut written = ObjectWriter::new(out);
            written.text("class", "Map");
            written.field("count", |out| {
                let _ = write!(out, "{}", data.len());
            });
            written.finish();
        }
        Value::Reference(reference) => {
            let mut written = ObjectWriter::new(out);
            written.text("name", &reference.name);
            written.field("scope", |out| {
                out.push('"');
                let _ = write!(out, "{:?}", reference.scope);
                out.push('"');
            });
            written.boolean("alias", reference.alias);
            written.finish();
        }
    }
}

/// The properties of an object.
fn the_properties_with(
    out: &mut String,
    properties: &BTreeMap<String, Property>,
    seen: &mut Vec<usize>,
) {
    out.push('{');
    for (index, (name, property)) in properties.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        crate::json::write_text(out, name);
        out.push(':');
        let mut written = ObjectWriter::new(out);
        written.text("name", &property.name);
        written.field("value", |out| the_value_with(out, &property.value, seen));
        written.finish();
    }
    out.push('}');
}

fn push_finite_f64(out: &mut String, v: f64) {
    if v.is_finite() {
        let _ = write!(out, "{v:.3}");
    } else {
        out.push('0');
    }
}

/// Serialize a standalone [`crate::trace::StructuredTrace`] as JSON (used by `--trace=PATH`).
pub fn the_trace_json(tr: &crate::trace::StructuredTrace) -> String {
    let mut out = String::with_capacity(1024);
    the_structured_trace(&mut out, tr);
    out
}

fn the_structured_trace(out: &mut String, tr: &crate::trace::StructuredTrace) {
    let mut obj = ObjectWriter::new(out);
    obj.texts("files", &tr.files);
    obj.field("events", |s| {
        s.push('[');
        for (idx, ev) in tr.events.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut e = ObjectWriter::new(s);
            e.number("seq", ev.seq as i64);
            e.text("kind", ev.kind);
            e.number("line", i64::from(ev.line));
            e.number("fileIndex", i64::from(ev.file_index));
            e.number("depth", i64::from(ev.depth));
            e.field("tsUs", |o| push_finite_f64(o, ev.ts_us));
            if let Some(api) = &ev.api {
                e.text("api", api);
            }
            if let Some(args) = &ev.args {
                e.text("args", args);
            }
            if let Some(ret) = &ev.ret {
                e.text("ret", ret);
            }
            if let Some(le) = ev.last_error {
                e.number("lastError", i64::from(le));
            }
            if let Some(du) = ev.duration_us {
                e.field("durationUs", |o| push_finite_f64(o, du));
            }
            if let Some(txt) = &ev.text {
                e.text("text", txt);
            }
            e.finish();
        }
        s.push(']');
    });
    obj.number("headKept", tr.head_kept as i64);
    obj.number("dropped", tr.dropped as i64);
    obj.number("totalEvents", tr.total_events as i64);
    obj.field("diagnostics", |s| {
        the_diagnostics_summary(s, &tr.diagnostics);
    });
    obj.finish();
}

fn the_diagnostics_summary(out: &mut String, d: &crate::trace::DiagnosticsSummary) {
    let mut obj = ObjectWriter::new(out);
    obj.number("dllCallsTotal", d.dll_calls_total as i64);
    obj.number("dllCallsFailed", d.dll_calls_failed as i64);
    obj.field("failedDllCalls", |s| {
        s.push('[');
        for (idx, item) in d.failed_dll_calls.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut e = ObjectWriter::new(s);
            e.number("fileIndex", i64::from(item.file_index));
            e.number("line", i64::from(item.line));
            e.text("api", &item.api);
            e.number("lastError", i64::from(item.last_error));
            e.text("error", &item.error);
            e.number("count", item.count as i64);
            e.finish();
        }
        s.push(']');
    });
    obj.number("timersScheduled", d.timers_scheduled as i64);
    obj.number("timersFired", d.timers_fired as i64);
    obj.number("timersDeleted", d.timers_deleted as i64);
    obj.field("timers", |s| {
        s.push('[');
        for (idx, t) in d.timers.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut e = ObjectWriter::new(s);
            e.text("name", &t.name);
            e.number("scheduled", t.scheduled as i64);
            e.number("fired", t.fired as i64);
            e.number("deleted", t.deleted as i64);
            e.number("lastPeriod", t.last_period);
            e.finish();
        }
        s.push(']');
    });
    obj.number("guisCreated", d.guis_created as i64);
    obj.number("guisShown", d.guis_shown as i64);
    obj.number("guisDestroyed", d.guis_destroyed as i64);
    obj.number("throwsTotal", d.throws_total as i64);
    obj.field("throws", |s| {
        s.push('[');
        for (idx, t) in d.throws.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut e = ObjectWriter::new(s);
            e.number("fileIndex", i64::from(t.file_index));
            e.number("line", i64::from(t.line));
            e.text("message", &t.message);
            e.number("count", t.count as i64);
            e.finish();
        }
        s.push(']');
    });
    obj.number("errorLevelNonZero", d.error_level_nonzero as i64);
    obj.finish();
}

fn the_structured_profile(out: &mut String, pr: &crate::trace::StructuredProfile) {
    let mut obj = ObjectWriter::new(out);
    obj.number("totalLineExecutions", pr.total_line_executions as i64);
    obj.field("totalMeasuredUs", |o| push_finite_f64(o, pr.total_measured_us));
    obj.number("uniqueLinesExecuted", pr.unique_lines_executed as i64);
    obj.field("hotspots", |s| {
        s.push('[');
        for (idx, hs) in pr.hotspots.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut h = ObjectWriter::new(s);
            h.number("fileIndex", i64::from(hs.file_index));
            h.number("line", i64::from(hs.line));
            h.number("hits", hs.hits as i64);
            h.field("exclusiveUs", |o| push_finite_f64(o, hs.exclusive_us));
            h.finish();
        }
        s.push(']');
    });
    obj.field("callHotspots", |s| {
        s.push('[');
        for (idx, ch) in pr.call_hotspots.iter().enumerate() {
            if idx > 0 {
                s.push(',');
            }
            let mut c = ObjectWriter::new(s);
            c.number("fileIndex", i64::from(ch.file_index));
            c.number("entryLine", i64::from(ch.entry_line));
            c.text("name", &ch.name);
            c.number("calls", ch.calls as i64);
            c.field("inclusiveUs", |o| push_finite_f64(o, ch.inclusive_us));
            c.number("maxDepth", i64::from(ch.max_depth));
            c.finish();
        }
        s.push(']');
    });
    obj.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    #[test]
    fn the_report_of_a_run_carries_the_threads_of_the_decision_d4() {
        // The decision D4: the report of a run with threads is the report of
        // the main thread plus a `threads` array, and the field is written
        // in every report -- an empty array for a run that made no thread,
        // so that a client reads one shape.
        let report = Report {
            ok: true,
            output: vec!["the main thread".to_string()],
            ..Report::default()
        };
        let json = the_report(&report, &[]);
        assert!(json.contains("\"threads\":[]"), "{json}");
        // The fields of the main thread are the ones they have always been.
        assert!(json.contains("\"output\":[\"the main thread\"]"), "{json}");
        assert!(json.contains("\"ok\":true"), "{json}");
    }

    #[test]
    fn the_threads_of_a_run_are_empty_while_no_script_can_make_one() {
        // No script of this tree can make a thread: `AhkThread` and the
        // threads it makes were not measured on the binaries of the fork.
        assert!(the_threads_of_the_run().is_empty());
    }

    #[test]
    fn a_thread_of_the_report_carries_the_five_fields_of_the_decision() {
        // The shape of one object of the array: id, title, alive, output and
        // error -- the steps, the variables and the notes of a thread are
        // not in it.
        let mut out = String::new();
        the_threads(
            &mut out,
            &[TheThreadOfTheReport {
                id: 1,
                title: "AutoHotkey".to_string(),
                alive: true,
                output: vec!["one".to_string(), "two".to_string()],
                error: None,
            }],
        );
        assert_eq!(
            out,
            "[{\"id\":1,\"title\":\"AutoHotkey\",\"alive\":true,\"output\":[\"one\",\"two\"],\"error\":null}]"
        );
        // A thread that failed carries the message of its failure.
        let mut out = String::new();
        the_threads(
            &mut out,
            &[TheThreadOfTheReport {
                id: 2,
                title: "the worker".to_string(),
                alive: false,
                output: Vec::new(),
                error: Some("the failure".to_string()),
            }],
        );
        assert_eq!(
            out,
            "[{\"id\":2,\"title\":\"the worker\",\"alive\":false,\"output\":[],\"error\":\"the failure\"}]"
        );
    }
}
