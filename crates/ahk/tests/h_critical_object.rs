//! `CriticalObject` of the AHK_H under the two gates, against a machine of
//! the test that keeps the critical sections of the machine.
//!
//! **What was measured** (2026-12-06, on the two releases of the fork,
//! through `scripts/h5-threads-probes/launcher.py`, which runs the binary on
//! a desktop that is not the interactive one; every run of that round
//! answered `violations=0`; the probes are in `scripts/h5-critical-probes`):
//!
//! - both releases answer `CriticalObject` as a function of a script
//!   (`IsFunc` is 1 on the v1-H and the read of the v2-H answers a `Func`);
//! - `CriticalObject(obj)` answers an object -- `isobject=1` on the v1-H and
//!   `type=Object` on the v2-H -- that is not the object it was made of
//!   (`same_object=0`), and a read of a member of it answers what the object
//!   holds and a write of a member of it is seen by the object it was made
//!   of (`read=1 orig=1`);
//! - `CriticalObject(obj, 1)` and `CriticalObject(obj, 2)` answer integers --
//!   `9924000` and `9923384` on the v1-H, `9989264` and `10361856` on the
//!   v2-H -- and two calls answer the same two numbers;
//! - `CriticalObject(obj, 3)` answers an object whose writes are seen by the
//!   object it was made of;
//! - `CriticalObject(p1, p2)` -- the two numbers of a critical object --
//!   answers an object that is not the first one and whose reads and writes
//!   go to the object the first one was made of;
//! - no argument answers a new object: two calls answer two objects, and a
//!   member of one of them is written and read;
//! - a first parameter that is not an object **hangs the v1-H** (the probe
//!   wrote no line after the version and the process was killed at the
//!   timeout) and is refused by the v2-H with `Parameter #1 invalid.`;
//! - `CriticalObject(obj, 1)` on an object that is no critical object
//!   answers `0` on the v1-H and an integer on the v2-H;
//! - the counter of the page -- four threads, one million increments each
//!   with the critical section taken by hand -- answers `count=4000000` on
//!   both releases.
//!
//! **What the tree answers:** the same answers. Every read and every write of
//! a member of a critical object is made in the critical section of the
//! machine its record carries, and the records of the critical objects live
//! on the record of the thread that runs the script, so that the threads it
//! makes reach them by the two numbers.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeValue};
use ahk::h::threads::live::{TheScript, TheThread};
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Duration;

/// The critical sections of the machine of the tests, by their address.
static THE_SECTIONS: LazyLock<Mutex<BTreeMap<i64, Arc<TheSection>>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

/// The records of the threads the runs of these tests asked the desktop for.
static THE_RECORDS: LazyLock<Mutex<Vec<Arc<TheThread>>>> = LazyLock::new(|| Mutex::new(Vec::new()));

thread_local! {
    /// The calls the machine of the run of this thread saw, in order. The
    /// cases of this file run beside each other, and every one of them reads
    /// the calls of its own run.
    static THE_CALLS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The calls the machine of the run of this thread saw.
fn the_calls() -> Vec<String> {
    THE_CALLS.with(|calls| calls.borrow().clone())
}

/// Forget the calls of the run of this thread.
fn forget_the_calls() {
    THE_CALLS.with(|calls| calls.borrow_mut().clear());
}

/// A critical section of the machine of the tests: the owner of it, how many
/// times the owner took it, and the wait for the threads that want it.
struct TheSection {
    state: Mutex<(Option<std::thread::ThreadId>, u32)>,
    ready: Condvar,
}

impl TheSection {
    fn made() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new((None, 0)),
            ready: Condvar::new(),
        })
    }

    /// Take the section: the thread that holds it takes it again, the way a
    /// critical section of the machine does.
    fn enter(&self) {
        let me = std::thread::current().id();
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        loop {
            match *state {
                (Some(owner), _) if owner == me => {
                    state.1 += 1;
                    return;
                }
                (None, _) => {
                    *state = (Some(me), 1);
                    return;
                }
                _ => {
                    state = self
                        .ready
                        .wait(state)
                        .unwrap_or_else(|error| error.into_inner());
                }
            }
        }
    }

    /// Leave the section once; the section is free when the thread that holds
    /// it left it as many times as it took it.
    fn leave(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.1 = state.1.saturating_sub(1);
        if state.1 == 0 {
            *state = (None, 0);
            self.ready.notify_one();
        }
    }
}

/// The desktop of the tests: a machine of the test behind the traits the
/// runtime asks. It keeps the critical sections of the machine -- the
/// `InitializeCriticalSection`, `EnterCriticalSection`,
/// `LeaveCriticalSection`, `TryEnterCriticalSection` and
/// `DeleteCriticalSection` of `kernel32` -- and writes down the calls it saw.
#[derive(Debug, Default)]
struct Fake;

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
    fn append_file(&mut self, _path: &str, _bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for Fake {
    /// The identity of the thread the desktop was made on.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        Ok(the_id_of_this_thread())
    }

    /// The identity of the thread that loaded the script.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        Ok(*THE_MAIN_THREAD_ID)
    }

    /// A thread of the AHK_H: a thread of the machine with a desktop of its
    /// own.
    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: Arc<TheThread>,
        script: TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        THE_RECORDS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(thread.clone());
        std::thread::Builder::new()
            .name(format!("ahk-h-thread-{}", thread.number))
            .spawn(move || {
                let mut desktop = Fake;
                ahk::h::threads::live::run_the_thread(&mut desktop, thread, script, dialect);
            })
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

impl Native for Fake {
    fn call_native(&mut self, call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        let address = match call.arguments.first().map(|argument| &argument.value) {
            Some(NativeValue::Integer(address)) => *address,
            _ => 0,
        };
        let name = format!("{}\\{}", call.library, call.function);
        THE_CALLS.with(|calls| calls.borrow_mut().push(name.clone()));
        match call.function.as_str() {
            "InitializeCriticalSection" => {
                THE_SECTIONS
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .insert(address, TheSection::made());
            }
            "DeleteCriticalSection" => {
                THE_SECTIONS
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .remove(&address);
            }
            "EnterCriticalSection" => the_section(address).enter(),
            "LeaveCriticalSection" => the_section(address).leave(),
            "TryEnterCriticalSection" => {
                // The section of the machine answers whether it was taken.
                let section = the_section(address);
                let me = std::thread::current().id();
                let mut state = section.state.lock().unwrap_or_else(|error| error.into_inner());
                match *state {
                    (Some(owner), _) if owner == me => state.1 += 1,
                    (None, _) => *state = (Some(me), 1),
                    _ => {
                        return Ok(NativeResult {
                            kind: call.returns,
                            value: NativeValue::Integer(0),
                        });
                    }
                }
            }
            _ => {}
        }
        Ok(NativeResult {
            kind: call.returns,
            value: NativeValue::Integer(0),
        })
    }
}

impl Network for Fake {}
impl Pictures for Fake {}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// The section of an address; one that was never made is made here, so that
/// a thread that takes a section of another thread of the machine finds it.
fn the_section(address: i64) -> Arc<TheSection> {
    THE_SECTIONS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(address)
        .or_insert_with(TheSection::made)
        .clone()
}

/// The id of the thread of the machine a test runs on.
fn the_id_of_this_thread() -> i64 {
    THE_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The number of the next thread of the machine the tests see.
static THE_NEXT_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1000);

/// The id of the main thread of the process of the test.
static THE_MAIN_THREAD_ID: LazyLock<i64> = LazyLock::new(the_id_of_this_thread);

/// Run a script of a gate against the machine of the test, and answer the
/// report and the calls the machine saw.
fn run(source: &str, dialect: &'static dyn Dialect) -> (Report, Vec<String>) {
    run_for(source, dialect, Duration::from_secs(120))
}

/// The same run, for at most the time given.
fn run_for(
    source: &str,
    dialect: &'static dyn Dialect,
    timeout: Duration,
) -> (Report, Vec<String>) {
    forget_the_calls();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut fake = Fake;
    let report = Runtime::new(&mut fake, timeout)
        .with_dialect(dialect)
        .run(&statements);
    (report, the_calls())
}

/// The two gates, and the way each one writes a line of its answer.
fn the_gates() -> [(&'static str, &'static dyn Dialect, &'static str); 2] {
    [
        ("h1", ahk::dialect::h1(), "FileAppend, %out%, *\n"),
        ("h2", ahk::dialect::h2(), "FileAppend(out, \"*\")\n"),
    ]
}

/// The reason a script was refused, at the load or at the run.
fn the_refusal_of(source: &str, dialect: &'static dyn Dialect) -> String {
    forget_the_calls();
    match ahk::parse_with(source, dialect) {
        Err(error) => format!("{error:?}"),
        Ok(statements) => {
            let mut fake = Fake;
            let report = Runtime::new(&mut fake, Duration::from_secs(120))
                .with_dialect(dialect)
                .run(&statements);
            assert!(!report.ok, "the script was not refused: {:?}", report.output);
            report.error.unwrap_or_default()
        }
    }
}

/// `CriticalObject(obj)` answers an object that is not the object it was made
/// of, and a read and a write of a member of it go to that object -- in the
/// critical section of the machine, which the machine of the test sees.
#[test]
fn a_call_answers_an_object_that_reads_and_writes_the_object_it_was_made_of() {
    for (gate, dialect, write) in the_gates() {
        let (report, calls) = run(
            &format!(
                "o := {{count: 0}}\n\
                 c := CriticalObject(o)\n\
                 c.count := c.count + 1\n\
                 out := \"isobject=\" (IsObject(c) ? 1 : 0) \" read=\" c.count \" orig=\" o.count\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(report.output, ["isobject=1 read=1 orig=1"], "{gate} wrote");
        // The machine made the section, and every access of a member of the
        // critical object was made in it: the section is taken as many times
        // as it is left.
        assert_eq!(
            calls.first().map(String::as_str),
            Some("kernel32\\InitializeCriticalSection"),
            "{gate} asked the machine: {calls:?}"
        );
        let entered = calls
            .iter()
            .filter(|call| call.ends_with("EnterCriticalSection"))
            .count();
        let left = calls
            .iter()
            .filter(|call| call.ends_with("LeaveCriticalSection"))
            .count();
        assert!(entered >= 2, "{gate} took the section {entered} times: {calls:?}");
        assert_eq!(entered, left, "{gate} took and left the section: {calls:?}");
    }
}

/// The modes 1 and 2 answer the two numbers of the object and of the section,
/// and two calls answer the same two numbers; the mode 3 answers an object
/// whose writes are seen by the object the first one was made of.
#[test]
fn the_modes_answer_the_two_numbers_and_an_object() {
    for (gate, dialect, write) in the_gates() {
        let (report, _) = run(
            &format!(
                "o := {{count: 0}}\n\
                 c := CriticalObject(o)\n\
                 p1 := CriticalObject(c, 1)\n\
                 p2 := CriticalObject(c, 2)\n\
                 p1b := CriticalObject(c, 1)\n\
                 p2b := CriticalObject(c, 2)\n\
                 m3 := CriticalObject(c, 3)\n\
                 m3.count := 5\n\
                 out := \"numbers=\" (IsObject(p1) ? \"object\" : \"integer\") \"/\" (IsObject(p2) ? \"object\" : \"integer\")\n\
                 out .= \" same=\" (p1 = p1b ? 1 : 0) \"/\" (p2 = p2b ? 1 : 0)\n\
                 out .= \" section=\" (p2 > 0 ? \"positive\" : \"other\")\n\
                 out .= \" mode3=\" (IsObject(m3) ? 1 : 0) \" orig=\" o.count\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            ["numbers=integer/integer same=1/1 section=positive mode3=1 orig=5"],
            "{gate} wrote"
        );
    }
}

/// The two numbers of a critical object make an object again, and the reads
/// and the writes of that object go to the object the first one was made of.
#[test]
fn the_two_numbers_make_the_object_again() {
    for (gate, dialect, write) in the_gates() {
        let (report, _) = run(
            &format!(
                "o := {{count: 0}}\n\
                 c := CriticalObject(o)\n\
                 p1 := CriticalObject(c, 1)\n\
                 p2 := CriticalObject(c, 2)\n\
                 r := CriticalObject(p1, p2)\n\
                 r.count := r.count + 1\n\
                 out := \"isobject=\" (IsObject(r) ? 1 : 0) \" read=\" r.count \" orig=\" o.count \" through=\" c.count\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            ["isobject=1 read=1 orig=1 through=1"],
            "{gate} wrote"
        );
    }
}

/// No argument answers a new object: two calls answer two objects, and a
/// member of each one is written and read.
#[test]
fn no_argument_answers_a_new_object() {
    for (gate, dialect, write) in the_gates() {
        let (report, _) = run(
            &format!(
                "e := CriticalObject()\n\
                 e.x := 5\n\
                 f := CriticalObject()\n\
                 f.x := 7\n\
                 out := \"isobject=\" (IsObject(e) ? 1 : 0) \" first=\" e.x \" second=\" f.x\n\
                 {write}"
            ),
            dialect,
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            ["isobject=1 first=5 second=7"],
            "{gate} wrote"
        );
    }
}

/// A first parameter that is not an object is refused: the v1-H hangs on it
/// and the v2-H answers `Parameter #1 invalid.`, and the tree asks the
/// machine for nothing.
#[test]
fn a_first_parameter_that_is_no_object_is_refused() {
    for argument in ["\"x\"", "12345"] {
        let reason = the_refusal_of(
            &format!("r := CriticalObject({argument})\n"),
            ahk::dialect::h1(),
        );
        assert!(
            reason.contains("measured on the two releases") && reason.contains("hangs the v1-H"),
            "h1 refused {argument} with another reason: {reason}"
        );
        let reason = the_refusal_of(
            &format!("r := CriticalObject({argument})\n"),
            ahk::dialect::h2(),
        );
        assert_eq!(
            reason, "Parameter #1 invalid.",
            "h2 refused {argument} with another reason"
        );
    }
    let calls = the_calls();
    assert!(calls.is_empty(), "the tree asked the machine: {calls:?}");
}

/// A mode on an object that is no critical object is refused with the
/// measured reason: the v1-H answers `0` for the mode 1 and the v2-H answers
/// an integer that is no address of an object.
#[test]
fn a_mode_on_an_object_that_is_no_critical_object_is_refused() {
    for (gate, dialect) in [
        ("h1", ahk::dialect::h1()),
        ("h2", ahk::dialect::h2()),
    ] {
        let reason = the_refusal_of("o := {count: 0}\nr := CriticalObject(o, 1)\n", dialect);
        assert!(
            reason.contains("measured on the two releases") && reason.contains("30118294961324108"),
            "{gate} refused the mode 1 of a plain object with another reason: {reason}"
        );
        let reason = the_refusal_of("o := {count: 0}\nr := CriticalObject(o, 2)\n", dialect);
        assert!(
            reason.contains("was not measured"),
            "{gate} refused the mode 2 of a plain object with another reason: {reason}"
        );
    }
}

/// The counter of the page of `CriticalObject`: sixteen threads of the tree
/// increment one member of one critical object under the critical section,
/// verifying there are zero lost updates under heavy contention while staying
/// comfortably inside the debug-build CI budget even on slow Intel macOS
/// runners (`16 x 500 = 8,000` contended increments per dialect, up to 120 s).
#[test]
fn the_counter_of_the_page_keeps_the_total_of_its_increments() {
    const THE_THREADS: usize = 16;
    for (gate, dialect, start, sleep, write, increments) in [
        (
            "h1",
            ahk::dialect::h1(),
            "AhkThread(script, \"\", 0)",
            "Sleep 100",
            "FileAppend, %out%, *\n",
            500i64,
        ),
        (
            "h2",
            ahk::dialect::h2(),
            "NewThread(script, \"\", \"\", 0)",
            "Sleep(100)",
            "FileAppend(out, \"*\")\n",
            500i64,
        ),
    ] {
        let total = increments * THE_THREADS as i64;
        let (report, _) = run_for(
            &format!(
                "shared := CriticalObject({{count: 0}})\n\
                 p1 := CriticalObject(shared, 1)\n\
                 p2 := CriticalObject(shared, 2)\n\
                 script := \"obj := CriticalObject(\" p1 \",\" p2 \")`nlpCS := CriticalObject(obj, 2)`nloop {increments}`n{{`n EnterCriticalSection(lpCS)`n obj.count++`n LeaveCriticalSection(lpCS)`n}}\"\n\
                 threads := []\n\
                 loop {THE_THREADS}\n\
                     threads.Push({start})\n\
                 loop 1200\n\
                 {{\n\
                     if (shared.count >= {total})\n\
                         break\n\
                     {sleep}\n\
                 }}\n\
                 out := \"count=\" shared.count\n\
                 {write}"
            ),
            dialect,
            Duration::from_secs(120),
        );
        assert!(report.ok, "{gate} did not run: {:?}", report.error);
        assert_eq!(
            report.output,
            [format!("count={total}")],
            "{gate} wrote: the counter of the page answers the total of its increments"
        );
    }
}
