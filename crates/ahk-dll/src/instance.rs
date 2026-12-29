//! The instance of a script: what a host hands over, and what the exports of
//! the crate act on.
//!
//! # What an instance is
//!
//! An instance is a script -- a text or a file -- that runs on a thread of
//! the machine with a runtime and a desktop of its own, and a **record** the
//! other threads read and ask: the flags of the instance, the names of its
//! functions and of its labels, and its globals behind a lock. The record is
//! [`ahk::h::threads::live::TheThread`], the one the phase H5 made for the
//! threads a script starts; the exports of this crate are the C ABI over it.
//!
//! # The desktop of an instance
//!
//! The desktop of an instance is [`TheSealedDesktop`]: it reads the file of a
//! script, and it refuses every other call of the machine with the reason.
//! An instance therefore runs the language -- variables, functions, labels,
//! lines, the pause -- and a script that asks for a window, a key, a file
//! that is not its own or a process is told why it cannot have it. Nothing
//! of an instance ever appears on a desktop of the machine.
//!
//! # Nothing waits for ever
//!
//! An ask that goes to an instance waits for its answer for at most
//! [`ahk::h::threads::live::THE_WAIT_OF_AN_ASK`], and the start of an
//! instance for at most [`ahk::h::threads::live::THE_WAIT_OF_A_START`]. An
//! instance that does not reach a point of interruption -- a script in a
//! loop that never sleeps -- answers nothing, and the export that asked
//! answers what it answers when there is nothing, with the reason.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::h::threads::live::{
    THE_WAIT_OF_AN_ASK, THE_WAIT_OF_A_START, TheAsk, TheScript, TheThread,
};
use ahk::runtime::Value;

/// Why the desktop of an instance refuses a call of the machine.
pub const THE_REASON_OF_THE_SEALED_DESKTOP: &str = "the instance of this crate runs the language and reads the file of its script: the desktop of the host is not the lab box, and this call of the machine is refused";

/// The desktop of an instance: the file of the script, and nothing else of
/// the machine.
///
/// The refusals are the defaults of the traits of the desktop, which answer
/// the reason of a desktop that cannot; the members that have no default are
/// refused here. The one member that is not a refusal is the wait for an
/// event of the machine: the runtime asks it in the loop of a run that stays
/// alive, which is entered when the lines of the top level of the script have
/// run -- the instance says so, and the start of an instance waits for it.
pub struct TheSealedDesktop {
    /// Whether the run of the instance entered the loop that stays alive.
    stays_alive: Arc<AtomicBool>,
    startup_signal: Arc<(Mutex<bool>, std::sync::Condvar)>,
}

impl TheSealedDesktop {
    /// The desktop of an instance, with the flag that says the run stays
    /// alive.
    pub(crate) fn new(
        stays_alive: Arc<AtomicBool>,
        startup_signal: Arc<(Mutex<bool>, std::sync::Condvar)>,
    ) -> Self {
        Self {
            stays_alive,
            startup_signal,
        }
    }
}

impl Desktop for TheSealedDesktop {}
impl Clipboard for TheSealedDesktop {}
impl Com for TheSealedDesktop {}
impl Dialogs for TheSealedDesktop {}
impl Machine for TheSealedDesktop {}
impl Native for TheSealedDesktop {}
impl Network for TheSealedDesktop {}
impl Pictures for TheSealedDesktop {}
impl Sound for TheSealedDesktop {}
impl Timers for TheSealedDesktop {}
impl Windows for TheSealedDesktop {}
impl WindowsRead for TheSealedDesktop {}

impl Hotkeys for TheSealedDesktop {
    /// The wait of the machine: an instance has no event to wait for, and
    /// the runtime waits with its own clock. The question itself says that
    /// the lines of the top level of the script have run.
    fn wait_for_event(&mut self, _timeout: u64) -> Result<bool, String> {
        self.stays_alive.store(true, Ordering::Release);
        {
            let mut ready = self
                .startup_signal
                .0
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if !*ready {
                *ready = true;
                self.startup_signal.1.notify_all();
            }
        }
        Err("the desktop of an instance of this crate has no event to wait for".to_string())
    }
}

impl WindowsChange for TheSealedDesktop {
    /// The classes of the windows: an instance makes no window, and the
    /// classes of none are the ones of the tree.
    fn set_the_class_of_the_windows(
        &mut self,
        _main: Option<&str>,
        _gui: Option<&str>,
    ) -> Result<(), String> {
        Ok(())
    }
}

impl Files for TheSealedDesktop {
    /// The lines of the file a script of an instance runs.
    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("the file {path} is not read: {error}"))?;
        Ok(text.lines().map(|line| line.to_string()).collect())
    }
}

impl Keyboard for TheSealedDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }
}

impl Pointer for TheSealedDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }
}

impl Processes for TheSealedDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }
}

impl Screen for TheSealedDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err(THE_REASON_OF_THE_SEALED_DESKTOP.to_string())
    }
}

/// The text of a value, the way the exports of the fork answer it: a number
/// is its digits, a text is itself, and anything else is the empty text.
pub fn the_text_of_a_value(value: &Value) -> String {
    match value {
        Value::Int(_) | Value::Float(_) | Value::Text(_) => value.to_text(),
        _ => String::new(),
    }
}

/// Default stack size (16 MiB) for embedded script threads, preventing 1 MiB
/// Windows default-stack aborts on moderate AHK recursion.
const DEFAULT_STACK_BYTES: usize = 16 * 1024 * 1024;
const MIN_STACK_BYTES: usize = 2 * 1024 * 1024;
const MAX_STACK_BYTES: usize = 128 * 1024 * 1024;
const MAX_REMEMBERED_LINES: usize = 65_536;

fn worker_stack_bytes() -> usize {
    std::env::var("AHK_DLL_STACK_BYTES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .map(|n| n.clamp(MIN_STACK_BYTES, MAX_STACK_BYTES))
        .unwrap_or(DEFAULT_STACK_BYTES)
}

/// An instance of a script: its record, the id that names it in the table of
/// the threads, the dialect it runs, and the handles of the lines the
/// exports answered.
pub struct AnInstance {
    id: u32,
    record: Arc<TheThread>,
    dialect: &'static str,
    title: String,
    lines: Mutex<BTreeSet<i64>>,
    stays_alive: Arc<AtomicBool>,
    join_handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl core::fmt::Debug for AnInstance {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("AnInstance")
            .field("id", &self.id)
            .field("dialect", &self.dialect)
            .field("title", &self.title)
            .field("runs", &self.it_runs())
            .field("ready", &self.is_ready())
            .finish()
    }
}

impl AnInstance {
    /// The instance of a record the table made.
    pub(crate) fn new(
        id: u32,
        record: Arc<TheThread>,
        dialect: &'static str,
        title: &str,
        stays_alive: Arc<AtomicBool>,
        join_handle: std::thread::JoinHandle<()>,
    ) -> Arc<Self> {
        Arc::new(Self {
            id,
            record,
            dialect,
            title: title.to_string(),
            lines: Mutex::new(BTreeSet::new()),
            stays_alive,
            join_handle: Mutex::new(Some(join_handle)),
        })
    }

    /// The record of the first instance of a process: the record of the
    /// thread of the process that loaded the library, which the id 0 names.
    pub(crate) fn the_first_record() -> Arc<TheThread> {
        let globals: ahk::desktop::SharedGlobals = Arc::new(Mutex::new(BTreeMap::new()));
        let record = TheThread::the_main(globals, 0);
        // The record of the main thread says that it runs before its script
        // does: the flags are put back, so that the wait for the start waits
        // for the script and not for the record.
        record.ready.store(false, Ordering::Relaxed);
        record.started.store(false, Ordering::Relaxed);
        record
    }

    /// The record of an instance the first one made.
    pub(crate) fn another_record(first: &Arc<TheThread>, title: &str) -> Arc<TheThread> {
        TheThread::a_new_one(first, title.to_string())
    }

    /// Run the script of a record on a thread of the machine, with a desktop
    /// of its own.
    pub(crate) fn run_the_script(
        record: Arc<TheThread>,
        script: TheScript,
        dialect: &'static str,
        stays_alive: Arc<AtomicBool>,
        startup_signal: Arc<(Mutex<bool>, std::sync::Condvar)>,
    ) -> Result<std::thread::JoinHandle<()>, String> {
        let number = record.number;
        ahk::runtime::enable_shared_cell_multithreading();
        std::thread::Builder::new()
            .name(format!("ahk-dll-instance-{number}"))
            .stack_size(worker_stack_bytes())
            .spawn(move || {
                let mut desktop = TheSealedDesktop::new(stays_alive, startup_signal.clone());
                ahk::h::threads::live::run_the_thread(&mut desktop, record, script, dialect);
                let mut ready = startup_signal
                    .0
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                *ready = true;
                startup_signal.1.notify_all();
            })
            .map_err(|error| format!("the machine did not start the thread of the instance: {error}"))
    }

    /// Wait for the script of a record to begin, and say why it did not.
    pub(crate) fn wait_for_the_script_to_start(record: &Arc<TheThread>) -> Result<(), String> {
        let began = record.wait_for_the_start(THE_WAIT_OF_A_START);
        let failure = record
            .failure
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        match (began, failure) {
            (_, Some(reason)) => Err(reason),
            (false, None) => Err(
                "the script of the instance did not begin in the time the tree waits for it"
                    .to_string(),
            ),
            (true, None) => Ok(()),
        }
    }

    /// Wait until the lines of the top level of the script have run -- the
    /// moment the exports of the fork act on, measured on the release of the
    /// v1-H: `ahkdll` answers and `ahkgetvar` reads the variable the script
    /// set at its top level.
    ///
    /// The instance says it when its runtime enters the loop that stays
    /// alive; a script that began and ended says it by not running any more.
    /// A script that is still in its top level when the time the tree waits
    /// is over is started all the same: its exports answer what they answer
    /// when there is nothing, with the reason, until it reaches a point of
    /// interruption.
    pub(crate) fn wait_until_the_top_level_ran(
        record: &Arc<TheThread>,
        stays_alive: &Arc<AtomicBool>,
        startup_signal: &Arc<(Mutex<bool>, std::sync::Condvar)>,
    ) {
        let deadline = std::time::Instant::now() + Duration::from_millis(THE_WAIT_OF_A_START);
        let mut ready = startup_signal
            .0
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        while !*ready && !stays_alive.load(Ordering::Acquire) && record.it_runs() {
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            let (guard, timeout) = startup_signal
                .1
                .wait_timeout(ready, deadline - now)
                .unwrap_or_else(|error| error.into_inner());
            ready = guard;
            if timeout.timed_out() {
                break;
            }
        }
    }

    /// Whether the lines of the top level of the script have run.
    pub fn the_top_level_ran(&self) -> bool {
        self.stays_alive.load(Ordering::Relaxed)
    }

    /// The record of the instance.
    pub(crate) fn the_record(&self) -> &Arc<TheThread> {
        &self.record
    }

    /// The id that names the instance in the table of the threads.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The handle of the thread of the instance, the way `ahkdll` and
    /// `ahktextdll` answer it: not 0.
    pub fn the_handle(&self) -> i64 {
        self.record.the_handle()
    }

    /// The name of the dialect the script of the instance runs.
    pub fn the_dialect(&self) -> &'static str {
        self.dialect
    }

    /// The title the instance was given.
    pub fn the_title(&self) -> String {
        self.title.clone()
    }

    /// Whether the instance began a script and still runs.
    pub fn it_runs(&self) -> bool {
        self.record.it_runs()
    }

    /// Whether the instance is ready to execute: its script is loaded, or it
    /// is loading one.
    pub fn is_ready(&self) -> bool {
        self.record.ready.load(Ordering::Relaxed) || self.record.alive.load(Ordering::Relaxed)
    }

    /// Whether the script is paused.
    pub fn is_paused(&self) -> bool {
        self.record.paused.load(Ordering::Relaxed)
    }

    /// Ask the instance to pause or to resume: the script does it at its
    /// next point of interruption.
    pub fn set_paused(&self, paused: bool) {
        self.record.paused.store(paused, Ordering::Relaxed);
    }

    /// Ask the instance to end: it ends at its next point of interruption.
    pub fn ask_it_to_stop(&self) {
        self.record.ask_it_to_stop();
    }

    /// Ask the instance to run its script again: it does at its next point
    /// of interruption.
    pub fn ask_for_the_script_to_run_again(&self) {
        self.record.reload_asked.store(true, Ordering::Relaxed);
    }

    /// Ask the instance not to run its script again: a `terminate` wins over
    /// a reload that was asked for and is not served yet. Without it the run
    /// that takes the reload clears the ask to stop, and the instance goes on
    /// living.
    pub fn ask_for_no_reload(&self) {
        self.record.reload_asked.store(false, Ordering::Relaxed);
    }

    /// Wait for the thread of the instance to end, for at most the
    /// milliseconds given; answer whether it ended.
    pub fn wait_for_the_end(&self, millis: u64) -> bool {
        let ended = self.record.wait_for_the_end(millis);
        if ended {
            self.join_if_finished();
        }
        ended
    }

    /// Reap the OS thread handle once the instance has stopped running.
    pub(crate) fn join_if_finished(&self) {
        if self.it_runs() {
            return;
        }
        if let Some(handle) = self
            .join_handle
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }

    /// Why the script of the instance did not load, or why its run stopped.
    pub fn the_error(&self) -> Option<String> {
        self.record.the_error()
    }

    /// The number of the parameters a function of the script requires, when
    /// the script has it.
    pub fn the_required_parameters_of(&self, name: &str) -> Option<usize> {
        self.record.the_required_parameters(name)
    }

    /// Whether the script has the label.
    pub fn has_label(&self, name: &str) -> bool {
        self.record.has_label(name)
    }

    /// Remember the handle of a line the exports answered, so that a later
    /// `ahkExecuteLine` knows it is a handle of this instance.
    pub fn remember_a_line(&self, handle: i64) {
        if handle > 0 {
            let mut lines = self
                .lines
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if lines.len() >= MAX_REMEMBERED_LINES && !lines.contains(&handle) {
                lines.pop_first();
            }
            lines.insert(handle);
        }
    }

    /// Whether the handle is one of a line this instance answered.
    pub fn a_line_was_answered(&self, handle: i64) -> bool {
        self.lines
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(&handle)
    }

    /// Ask the instance to run something and wait for its answer, for at
    /// most [`THE_WAIT_OF_AN_ASK`] milliseconds; nothing when the instance
    /// is not there to answer.
    fn ask(
        &self,
        make: impl FnOnce(Sender<Result<Value, String>>) -> TheAsk,
    ) -> Option<Result<Value, String>> {
        if !self.record.it_runs() {
            return None;
        }
        let (sender, receiver) = channel();
        self.record.ask(make(sender));
        receiver
            .recv_timeout(Duration::from_millis(THE_WAIT_OF_AN_ASK))
            .ok()
    }

    /// Ask the instance to call a function of its script and answer what it
    /// answered.
    pub fn call(&self, name: &str, values: Vec<Value>) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::Call {
            name: name.to_string(),
            values,
            typed: false,
            reply: Some(reply),
        })
    }

    /// Put the call of a function in the inbox of the instance: it runs at
    /// the next point of interruption and nothing waits for it. Answers
    /// whether the instance took it.
    pub fn post(&self, name: &str, values: Vec<Value>) -> bool {
        if !self.record.it_runs() {
            return false;
        }
        self.record.ask(TheAsk::Call {
            name: name.to_string(),
            values,
            typed: false,
            reply: None,
        });
        true
    }

    /// Ask the instance to execute code in its script.
    pub fn exec(&self, code: &str) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::Exec {
            code: code.to_string(),
            reply: Some(reply),
        })
    }

    /// Ask the instance to add code to its script.
    pub fn add_script(&self, code: &str, wait: i64) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::AddScript {
            code: code.to_string(),
            wait,
            reply: Some(reply),
        })
    }

    /// Ask the instance to execute its script from a line.
    pub fn execute_line(&self, line: i64, mode: i64, wait: i64) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::ExecuteLine {
            line,
            mode,
            wait,
            reply: Some(reply),
        })
    }

    /// Ask the instance to run a label of its script.
    pub fn label(&self, name: &str, nowait: bool) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::Label {
            name: name.to_string(),
            nowait,
            reply: Some(reply),
        })
    }

    /// Ask the instance for the value of one of its variables, the built-in
    /// ones included.
    pub fn get_var(&self, name: &str) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::GetVar {
            name: name.to_string(),
            reply: Some(reply),
        })
    }

    /// Ask the instance for a global of its script: the value when the
    /// script has it, and the reason of the fork when the name is not there.
    pub fn read_a_global_of_the_script(&self, name: &str) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::Global {
            name: name.to_string(),
            write: None,
            reply: Some(reply),
        })
    }

    /// Ask the instance to write a global of its script: the reason of the
    /// fork when the script does not have the name.
    pub fn write_a_global_of_the_script(
        &self,
        name: &str,
        value: &str,
    ) -> Option<Result<Value, String>> {
        self.ask(|reply| TheAsk::Global {
            name: name.to_string(),
            write: Some(Value::Text(value.to_string().into())),
            reply: Some(reply),
        })
    }
}
