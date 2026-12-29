//! The threads of the v2: the criticality of the thread, the priority of
//! the thread against the priority of the timers, and the window of the
//! interruption.
//!
//! The cases were measured on the binary of AutoHotkey v2.0.33 -- the
//! headless build, the one that answers the errors as text -- with
//! `scripts/ask-the-official.py`. The script of each measurement is in
//! the comment of the case, and the answer of the official is in the
//! comment too.
//!
//! The desktop is a fake: these cases are about what the language says,
//! not about what the machine does. The clock is a fake as well: the
//! wait of the script is the only thing that makes the time go by, and
//! the cases of the timers do not wait for the machine.

use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
use ahk::parse;
use ahk::runtime::{Clock, Report, Runtime, Value};
use std::time::Duration;

/// A desktop that does nothing: the cases of the threads do not need the
/// machine, and the methods that a capability does not have answer that
/// they do not have it.
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Windows for Fake {}
impl WindowsRead for Fake {
}
impl WindowsChange for Fake {
}
impl Native for Fake {}
impl Com for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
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
        Ok(String::new())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

/// A clock that moves when the script waits.
///
/// The wait of the script is the only thing that makes the time go by,
/// and the cases of the timers do not wait for the machine.
struct TheClock {
    /// The milliseconds since the run began.
    now: u64,
}

impl Clock for TheClock {
    fn now_ms(&self) -> u64 {
        self.now
    }

    fn sleep_ms(&mut self, millis: u64) {
        self.now += millis;
    }
}

/// Run a script of the v2 and answer with the report.
fn run(source: &str) -> Report {
    let statements = parse(source).expect("parses");
    let mut desktop = Fake;
    let mut clock = TheClock { now: 0 };
    Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(60)).run(&statements)
}

/// Run a script of the v2 on the clock of the machine, and answer with the
/// report.
///
/// The cases that need a thread that is busy for a while need the time to
/// go by without a wait: the clock of the machine is the one that goes by.
fn run_on_the_clock_of_the_machine(source: &str) -> Report {
    let statements = parse(source).expect("parses");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(60)).run(&statements)
}

/// The value of a variable, as a whole number.
fn int_of(report: &Report, name: &str) -> i64 {
    match report.variables.get(name).cloned() {
        Some(Value::Int(number)) => number,
        other => panic!("{name} is {other:?} and not a whole number"),
    }
}

/// The value of a variable, as a text.
fn text_of(report: &Report, name: &str) -> String {
    match report.variables.get(name).cloned() {
        Some(Value::Text(text)) => text.to_string(),
        other => panic!("{name} is {other:?} and not a text"),
    }
}

/// The `Critical` of the v2 answers the criticality that was there, and
/// writes the new one.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// was := Critical()
/// crit := A_IsCritical
/// ```
///
/// The answer of the official is `was=0` and `crit=16`: the `Critical()`
/// answers the zero that was there and leaves sixteen in the thread -- the
/// thread is critical -- and the `A_IsCritical` answers sixteen.
#[test]
fn the_critical_of_the_v2_answers_the_criticality_that_was_there() {
    let report = run("was := Critical()\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(int_of(&report, "crit"), 16);
}

/// The `Critical(x)` of the v2 writes the number of `x` in the thread.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// was := Critical(true)
/// crit := A_IsCritical
/// ```
///
/// The answer of the official is `was=0` and `crit=1`: the `Critical(true)`
/// answers the zero that was there and leaves one in the thread, and the
/// `A_IsCritical` answers one. The same is measured with `false` (the
/// zero), with a number (the number itself) and with a text that holds no
/// number (the zero).
#[test]
fn the_critical_of_the_v2_writes_the_number_of_its_argument() {
    let report = run("was := Critical(true)\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(int_of(&report, "crit"), 1);

    let report = run("was := Critical(false)\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(int_of(&report, "crit"), 0);

    let report = run("was := Critical(5)\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(int_of(&report, "crit"), 5);

    let report = run("was := Critical(\"off\")\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(int_of(&report, "crit"), 0);
}

/// The second `Critical` of the v2 answers the criticality that the first
/// one wrote.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Critical()
/// was := Critical(true)
/// crit := A_IsCritical
/// ```
///
/// The answer of the official is `was=16` and `is=1`: the thread was
/// critical with the sixteen of the first call, and the second call
/// answers it.
#[test]
fn the_second_critical_of_the_v2_answers_the_one_that_was_there() {
    let report = run("Critical()\nwas := Critical(true)\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 16);
    assert_eq!(int_of(&report, "crit"), 1);

    let report = run("Critical(true)\nwas := Critical(false)\ncrit := A_IsCritical");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 1);
    assert_eq!(int_of(&report, "crit"), 0);
}

/// The timers of the script do not run while the thread is critical.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// SetTimer(TimerBody, 50)
/// Critical()
/// Sleep(300)
/// Critical(0)
/// Sleep(200)
/// ```
///
/// The answer of the official is that the first tick of the timer of
/// fifty milliseconds comes after the critical ends: the timer does not
/// run while the thread is critical.
#[test]
fn the_timers_do_not_run_while_the_thread_is_critical() {
    let report = run(
        "count := 0
SetTimer(Tick, 50)
Critical()
Sleep(300)
during := count
Critical(0)
Sleep(200)
after := count

Tick() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "during"), 0, "the timer ran while the thread was critical");
    assert!(
        int_of(&report, "after") > 0,
        "the timer did not run after the critical ended"
    );
}

/// The `Critical(true)` of the v2 stops the timers as well.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// SetTimer(TimerBody, 50)
/// Critical(true)
/// Sleep(300)
/// Critical(0)
/// Sleep(200)
/// ```
///
/// The answer of the official is that the first tick of the timer of
/// fifty milliseconds comes after the critical ends: the timer does not
/// run while the thread is critical, and the criticality of one is a
/// criticality like the sixteen of the `Critical()`.
#[test]
fn the_critical_of_one_stops_the_timers_as_well() {
    let report = run(
        "count := 0
SetTimer(Tick, 50)
Critical(true)
Sleep(300)
during := count
Critical(0)
Sleep(200)
after := count

Tick() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "during"), 0, "the timer ran while the thread was critical");
    assert!(
        int_of(&report, "after") > 0,
        "the timer did not run after the critical ended"
    );
}

/// A timer runs only if its priority is at least the priority of the
/// thread that would interrupt it.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Thread("Priority", 10)
/// SetTimer(Timer5, 50, 5)
/// SetTimer(Timer10, 50, 10)
/// Sleep(400)
/// ```
///
/// The answer of the official is that only the timer of priority ten runs:
/// the timer of priority five does not run at all, because the thread
/// that would interrupt it has the priority ten.
#[test]
fn a_timer_runs_only_if_its_priority_is_at_least_the_priority_of_the_thread() {
    let report = run(
        "count5 := 0
count10 := 0
Thread(\"Priority\", 10)
SetTimer(Tick5, 50, 5)
SetTimer(Tick10, 50, 10)
Sleep(400)

Tick5() {
    global count5
    count5 += 1
}
Tick10() {
    global count10
    count10 += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "count5"), 0, "the timer of priority five ran");
    assert!(
        int_of(&report, "count10") > 0,
        "the timer of priority ten did not run"
    );
}

/// A thread of a priority above the priority of every timer runs no timer
/// at all.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Thread("Priority", 20)
/// SetTimer(Timer5, 50, 5)
/// SetTimer(Timer10, 50, 10)
/// Sleep(400)
/// ```
///
/// The answer of the official is that no timer runs: the priority of the
/// thread is above the priority of the two timers.
#[test]
fn a_thread_of_a_priority_above_the_priority_of_the_timers_runs_no_timer() {
    let report = run(
        "count5 := 0
count10 := 0
Thread(\"Priority\", 20)
SetTimer(Tick5, 50, 5)
SetTimer(Tick10, 50, 10)
Sleep(400)

Tick5() {
    global count5
    count5 += 1
}
Tick10() {
    global count10
    count10 += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "count5"), 0, "the timer of priority five ran");
    assert_eq!(int_of(&report, "count10"), 0, "the timer of priority ten ran");
}

/// A thread of a priority below the priority of the timers runs them all.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Thread("Priority", 0)
/// SetTimer(Timer5, 50, 5)
/// SetTimer(Timer10, 50, 10)
/// Sleep(400)
/// ```
///
/// The answer of the official is that the two timers run, and that the one
/// of priority five runs before the one of priority ten: the smallest
/// number runs first.
#[test]
fn a_thread_of_a_priority_below_the_priority_of_the_timers_runs_them_all() {
    let report = run(
        "count5 := 0
count10 := 0
Thread(\"Priority\", 0)
SetTimer(Tick5, 50, 5)
SetTimer(Tick10, 50, 10)
Sleep(400)

Tick5() {
    global count5
    count5 += 1
}
Tick10() {
    global count10
    count10 += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(int_of(&report, "count5") > 0, "the timer of priority five did not run");
    assert!(int_of(&report, "count10") > 0, "the timer of priority ten did not run");
}

/// The window of the interruption is the window of the threads that start
/// later, and it does not stop the timers of the script.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Thread("Interrupt", 400)
/// SetTimer(TimerBody, 50)
/// Sleep(800)
/// ```
///
/// The answer of the official is that the timers run during the wait: the
/// ticks come every sixty milliseconds, with and without the window.
#[test]
fn the_window_of_the_interruption_does_not_stop_the_timers_of_a_wait() {
    let report = run(
        "count := 0
Thread(\"Interrupt\", 400)
SetTimer(Tick, 50)
Sleep(300)
after := count

Tick() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        int_of(&report, "after") > 0,
        "the timer did not run during the wait"
    );
}

/// The window of the interruption does not keep the timer of a thread that
/// is busy from interrupting it.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// Thread("Interrupt", 400)
/// SetTimer(TimerBody, 10)
/// Loop {
///     if (A_TickCount - t0 >= 100)
///         break
/// }
/// ```
///
/// The answer of the official is that the timer interrupts the thread that
/// is busy, with and without the window: the window is the window of the
/// threads that start later, and not the window of the thread that sets
/// it.
#[test]
fn the_window_of_the_interruption_does_not_keep_the_timer_of_a_busy_thread_back() {
    let report = run_on_the_clock_of_the_machine(
        "count := 0
t0 := A_TickCount
Thread(\"Interrupt\", 400)
SetTimer(Tick, 10)
Loop {
    if (A_TickCount - t0 >= 100)
        break
}
busy := count

Tick() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        int_of(&report, "busy") > 0,
        "the timer did not interrupt the thread that was busy"
    );
}

/// The window of the interruption of the v1 is the window of the current
/// thread, and it keeps the timers of the script back.
///
/// Measured on the binary of AutoHotkey v1.1.37.02, with the script of the
/// measurement being:
///
/// ```ahk
/// Thread, Interrupt, 0, 1000000
/// ```
///
/// The v1 is the other way round: the window of the interruption is the
/// window of the thread that sets it, and the timers of the script wait
/// for it. The tree keeps that, and the `Critical` of the v1 with it.
#[test]
fn the_window_of_the_interruption_of_the_v1_keeps_the_timers_back() {
    let statements = ahk::parse_with(
        "count := 0
Thread, Interrupt, 0, 1000000
SetTimer, TickFn, 1
Loop, 5 {
    x := A_Index
}

TickFn() {
    global count
    count := count + 1
}",
        ahk::dialect::v1(),
    )
    .expect("the script of the v1 parses");
    let mut desktop = Fake;
    let report = Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(ahk::dialect::v1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    // The v1 keeps the numbers of its variables as texts.
    assert_eq!(
        report.variables.get("count"),
        Some(&Value::Text("0".into())),
        "the timer ran inside the window"
    );
}

/// The criticality of the thread of a callback does not outlive it.
///
/// Measured on the binary of the v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// SetTimer(Callback, -50)
/// Sleep(300)
/// FileAppend("the criticality of the script: " A_IsCritical, "*")
///
/// Callback() {
///     Critical(true)
/// }
/// ```
///
/// The answer of the official is `the criticality of the script: 0`: the
/// callback made its own thread critical, and the script is not critical
/// when the callback ends.
#[test]
fn the_criticality_of_the_thread_of_a_callback_does_not_outlive_it() {
    let report = run(
        "was := 0
SetTimer(Tick, -50)
Sleep(300)
was := A_IsCritical

Tick() {
    global was
    Critical(true)
    was := A_IsCritical
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        int_of(&report, "was"),
        0,
        "the callback left the script critical"
    );
}

/// The timers of the script keep running after the callback that took them
/// away ends.
///
/// Measured on the binary of the v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// SetTimer(Callback, -50)
/// SetTimer(Tick, 150)
/// Sleep(500)
/// ```
///
/// The answer of the official is that the timer of the script runs: the
/// `Thread "NoTimers", 1` of the callback takes the timers of the thread
/// of the callback away, and not the timers of the script.
#[test]
fn the_timers_of_the_script_keep_running_after_a_callback_that_took_them_away() {
    let report = run(
        "count := 0
SetTimer(Take, -50)
SetTimer(Tick, 150)
Sleep(400)

Take() {
    Thread(\"NoTimers\", 1)
}
Tick() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        int_of(&report, "count") > 0,
        "the timer of the script did not run"
    );
}

/// The thread of a callback has the priority of the timer that started it,
/// and the timer that the callback creates waits for a thread that it may
/// interrupt.
///
/// Measured on the binary of the v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// Thread("Priority", 10)
/// SetTimer(Callback, -50, 15)
/// Sleep(400)
/// ```
///
/// The answer of the official is that the timer of priority twelve that
/// the callback creates does not run while the callback runs -- the thread
/// of the callback is at priority fifteen -- and that it runs after it: the
/// script is at priority ten, and twelve is at least ten.
#[test]
fn the_thread_of_a_callback_has_the_priority_of_the_timer_that_started_it() {
    let report = run(
        "counted := 0
inside := 0
Thread(\"Priority\", 10)
SetTimer(Callback, -50, 15)
Sleep(400)

Callback() {
    global counted, inside
    SetTimer(Second, 20, 12)
    Sleep(150)
    inside := counted
}
Second() {
    global counted
    counted += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        int_of(&report, "inside"),
        0,
        "the timer of the callback ran while the callback ran"
    );
    assert!(
        int_of(&report, "counted") > 0,
        "the timer of the callback did not run after it"
    );
}

/// The depth of the calls is the depth of the thread, and not the depth of
/// the run.
///
/// Measured on the binary of the v2.0.33 (the headless build), with the
/// script of the measurement being:
///
/// ```ahk
/// SetTimer(Callback, -50)
/// Sleep(100)
/// Deep(900)
///
/// Callback() {
///     Deep(900)
/// }
///
/// Deep(n) {
///     if (n > 0)
///         Deep(n - 1)
/// }
/// ```
///
/// The answer of the official is that the two recursions of nine hundred
/// end: the limit of the v2 is the stack of the thread, and not the stack
/// of the whole run.
///
/// The case is a probe and not a case of this file: a recursion deep
/// enough to reach the limit needs a stack that a debug build does not
/// have, and the run dies of the stack before the counter of the tree
/// says so. The probe is `scripts/thread-probes/probe-depth.ahk`, and the
/// runner of it is the release build.
#[test]
fn the_depth_of_a_callback_is_the_depth_of_its_own_thread() {
    // The thread of the callback starts at the depth of zero, and the
    // depth of the thread that it interrupted comes back when it ends.
    let report = run(
        "count := 0
SetTimer(Tick, -50)
Sleep(300)
count := 1

Tick() {
    global count
    Deep(5)
}
Deep(n) {
    if (n > 0)
        Deep(n - 1)
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "count"), 1, "the callback did not end");
}

/// The setting of the `Critical` of the v2 is read as a text.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// FileAppend("on=" Critical("On") " is=" A_IsCritical "`n", "*")
/// FileAppend("blank=" Critical("") " is=" A_IsCritical "`n", "*")
/// FileAppend("off=" Critical("Off") " is=" A_IsCritical "`n", "*")
/// ```
///
/// The answer of the official is that the "On" leaves the sixteen of the
/// criticality there, that the empty text leaves the sixteen there and
/// that the "Off" leaves the zero there. The probe of the measurement is
/// `p1-critical-official.ahk`, and its answer is `on=7 is=16`,
/// `blank=0 is=16` and `off=16 is=0`: the first number of each line is
/// the criticality that was there, and the second is the criticality that
/// the call leaves.
///
/// The rule is the one of the source of the official: the setting is read
/// as a text (`optl<StrArg> aSetting`, `source/script2.cpp:2578` of the
/// v2.0.33), and a setting that is not there or that is empty is the "On",
/// the word "On" -- whatever its case -- is the "On" too, and anything
/// else is the number that the text begins with.
#[test]
fn the_critical_of_the_v2_reads_its_setting_as_a_text() {
    for (setting, expected) in [
        ("\"On\"", 16),
        ("\"on\"", 16),
        ("\"ON\"", 16),
        ("\"\"", 16),
        ("\"Off\"", 0),
        ("\"off\"", 0),
        ("\"x\"", 0),
        ("\" \"", 0),
    ] {
        let report = run(&format!(
            "was := Critical({setting})\ncrit := A_IsCritical"
        ));
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            int_of(&report, "was"),
            0,
            "the setting {setting} did not answer the criticality that was there"
        );
        assert_eq!(
            int_of(&report, "crit"),
            expected,
            "the setting {setting} did not leave the criticality that the official leaves"
        );
    }
}

/// The criticality of the v2 is a whole number of thirty-two bits.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// FileAppend("neg=" Critical(-1) " is=" A_IsCritical "`n", "*")
/// FileAppend("next=" Critical(1.5) " is=" A_IsCritical "`n", "*")
/// ```
///
/// The answer of the official is `neg=5 is=4294967295` and `next=-1 is=1`:
/// the criticality of the official is a `DWORD` and the answer of the
/// `Critical` is a whole number of thirty-two bits (`int &aRetVal`), so
/// the minus one leaves the biggest whole number that fits there and the
/// call that comes after answers the minus one of it.
#[test]
fn the_critical_of_the_v2_keeps_a_whole_number_of_thirty_two_bits() {
    let report = run(
        "was := Critical(-1)
crit := A_IsCritical
after := Critical(1.5)
aftercrit := A_IsCritical",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(int_of(&report, "was"), 0);
    assert_eq!(
        int_of(&report, "crit"),
        4294967295,
        "the criticality is not the one that the official keeps"
    );
    assert_eq!(
        int_of(&report, "after"),
        -1,
        "the answer of the call that comes after is not the minus one of it"
    );
    assert_eq!(int_of(&report, "aftercrit"), 1);
}

/// The timers that are due run in the order in which they were made.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// SetTimer(() => Emit("tick15"), 50, 15)
/// SetTimer(() => Emit("tick10"), 50, 10)
/// SetTimer(() => Emit("tick5"), 50, 5)
/// Thread "Priority", 10
/// Sleep(300)
/// ```
///
/// The answer of the official is `tick15` and then `tick10`: the timer of
/// priority five does not run -- its priority is under the priority of
/// the thread -- and the two that run go in the order in which they were
/// made, and not in the order of their priority.
#[test]
fn the_timers_that_are_due_run_in_the_order_in_which_they_were_made() {
    let report = run(
        "order := \"\"
Thread(\"Priority\", 10)
SetTimer(Tick15, 50, 15)
SetTimer(Tick10, 50, 10)
SetTimer(Tick5, 50, 5)
Sleep(300)

Tick15() {
    global order
    order .= \"A\"
}
Tick10() {
    global order
    order .= \"B\"
}
Tick5() {
    global order
    order .= \"C\"
}",
    );
    assert!(report.ok, "{:?}", report.error);
    let order = text_of(&report, "order");
    assert!(
        order.starts_with("AB"),
        "the timers ran in the order {order} and not in the order in which they were made"
    );
    assert!(
        !order.contains('C'),
        "the timer of priority five ran: {order}"
    );
}

/// The window of the interruption has both of its parts, or it has none.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// SetTimer(Slow, 50)
/// SetTimer(() => Emit("fast"), 10)
/// Thread "Interrupt", 400
/// Sleep(600)
/// ```
///
/// The answer of the official is that the timer of ten milliseconds does
/// not run while the callback of the timer of fifty milliseconds runs: the
/// thread that starts later is uninterruptible while the window holds.
///
/// The rule of the window is the one of the source of the official: a
/// thread that starts later is uninterruptible when the milliseconds and
/// the lines of the window are both there
/// (`g_script.mUninterruptibleTime && g_script.mUninterruptedLineCountMax`,
/// `source/application.cpp:1924` of the v2.0.33), and the window that the
/// script begins with is the one of the official -- seventeen milliseconds
/// and a thousand lines (`source/script.cpp:344` of the v2.0.33).
#[test]
fn the_window_of_the_interruption_has_both_of_its_parts_or_it_has_none() {
    // The window with both of its parts: the thread that starts later is
    // uninterruptible, and the timers of the script wait for it.
    let report = run(
        "count := 0
inside := -1
Thread(\"Interrupt\", 400, 10)
SetTimer(Slow, -50)
SetTimer(Fast, 10)
Sleep(300)

Slow() {
    global count, inside
    before := count
    Sleep(200)
    inside := count - before
}
Fast() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        int_of(&report, "inside"),
        0,
        "the timer of the script ran inside the thread that started later"
    );

    // The window without them: the thread that starts later is
    // interruptible, and the timers of the script do not wait for it.
    let report = run(
        "count := 0
inside := -1
Thread(\"Interrupt\", 0, 0)
SetTimer(Slow, -50)
SetTimer(Fast, 10)
Sleep(300)

Slow() {
    global count, inside
    before := count
    Sleep(200)
    inside := count - before
}
Fast() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        int_of(&report, "inside") > 0,
        "the timer of the script did not run inside the thread that started later"
    );
}

/// The timers of the script run inside the thread that started later when
/// the window has passed.
///
/// Measured on the binary of AutoHotkey v2.0.33 (the headless build), with
/// the script of the measurement being:
///
/// ```ahk
/// SetTimer(Slow, 50)
/// Slow() {
///     SetTimer(Nested, 20)
///     Sleep(200)
/// }
/// ```
///
/// The answer of the official is that the nested timer runs while the
/// callback runs: the thread that starts later is uninterruptible for the
/// first seventeen milliseconds of the official
/// (`g->UninterruptibleDuration`, `source/application.cpp:1943` of the
/// v2.0.33), and the timer that becomes due after that preempts it.
#[test]
fn a_timer_that_becomes_due_inside_a_thread_that_started_later_runs_inside_it() {
    let report = run(
        "count := 0
inside := -1
SetTimer(Slow, -50)
Sleep(300)

Slow() {
    global count, inside
    before := count
    SetTimer(Nested, 20)
    Sleep(200)
    inside := count - before
}
Nested() {
    global count
    count += 1
}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(
        int_of(&report, "inside") > 0,
        "the timer that became due inside the thread that started later did not run inside it"
    );
}
