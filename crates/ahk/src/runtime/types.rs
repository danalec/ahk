use super::*;

/// A statement failed.
#[derive(Debug)]
pub struct RuntimeError {
    pub message: String,
    pub line: u32,
}

impl core::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "{} (line {})", self.message, self.line)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for RuntimeError {}

/// The script ran for longer than the caller allowed.
#[derive(Debug)]
pub struct Timeout {
    pub seconds: f64,
}

impl core::fmt::Display for Timeout {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "the script ran for more than {}s", self.seconds)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Timeout {}

/// A message of the machine that the runtime holds while it waits for it.
///
/// The four numbers are the number of the message, of its wParam, of its
/// lParam and of the window that it came to.
pub(super) type TheMessage = (
    i64,
    i64,
    i64,
    i64,
    String,
    String,
    Vec<(Value, Vec<Value>)>,
);

/// The clock the runtime measures itself with, and waits on.
///
/// The crate does no I/O of its own, and a clock is I/O in the same way a
/// desktop is: it belongs to the machine the script runs on, not to the
/// language. A hosted platform uses [`SystemClock`]; a target with no
/// `std` at all supplies its own.
pub trait Clock {
    /// The milliseconds since an arbitrary origin. It never goes backwards.
    fn now_ms(&self) -> u64;

    /// The milliseconds since the machine was started, when the platform
    /// knows them.
    ///
    /// The `A_TickCount` of the script is this one and not the clock of
    /// the run: read in the CHM of the v1.1.37.02 (`Variables.htm`), it is
    /// "the number of milliseconds since the computer was started". A run
    /// of a script of the v1 compares it with a static that the script
    /// set at load, and the clock of the run makes that difference zero.
    fn since_the_machine_started(&self) -> Option<u64> {
        None
    }

    /// Wait for the given number of milliseconds.
    fn sleep_ms(&mut self, millis: u64);

    /// The date and the time of the machine, when it knows them.
    ///
    /// The clock of a run counts from an arbitrary origin, and it does not
    /// know the date. A host that knows the date says so here; a host that
    /// does not leaves it at nothing, and the names of the date answer with
    /// the reason.
    fn wall_clock(&self) -> Option<crate::date::WallClock> {
        None
    }
}

/// The clock of a hosted platform: the monotonic clock, and the system sleep.
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    pub(super) started: std::time::Instant,
}

#[cfg(feature = "std")]
impl SystemClock {
    /// A clock that starts counting now.
    pub fn new() -> Self {
        Self {
            started: std::time::Instant::now(),
        }
    }
}

#[cfg(feature = "std")]
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "std")]
impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// The milliseconds since the machine was started: the `GetTickCount`
    /// of the machine, and the clock of the run on a platform that does not
    /// have it.
    ///
    /// The `GetTickCount` of the machine is the one of Windows 95, and the
    /// `GetTickCount64` is the one of Windows Vista: the floor of the
    /// Windows XP of this tree does not have the second one, and the
    /// binaries of the XP must not ask the machine for it.
    ///
    /// The number of the milliseconds is the number of the v1 as well: the
    /// `A_TickCount` of the v1 is the `GetTickCount` of the machine, and
    /// it wraps after forty-nine days.
    #[cfg(windows)]
    fn since_the_machine_started(&self) -> Option<u64> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetTickCount() -> u32;
        }
        // SAFETY: the call has no argument and no failure.
        Some(unsafe { GetTickCount() } as u64)
    }

    /// The milliseconds since the machine was started: the `GetTickCount64`
    /// of the machine, and the clock of the run on a platform that does not
    /// have it.
    #[cfg(not(windows))]
    fn since_the_machine_started(&self) -> Option<u64> {
        None
    }

    fn sleep_ms(&mut self, millis: u64) {
        std::thread::sleep(Duration::from_millis(millis));
    }

    fn wall_clock(&self) -> Option<crate::date::WallClock> {
        crate::date::system_wall_clock()
    }
}

/// Where the runtime gets the time from.
pub(super) enum ClockSource<'a> {
    /// A clock the caller owns.
    Borrowed(&'a mut dyn Clock),
    /// The clock of the host.
    #[cfg(feature = "std")]
    System(SystemClock),
}

impl ClockSource<'_> {
    pub(super) fn now_ms(&self) -> u64 {
        match self {
            ClockSource::Borrowed(clock) => clock.now_ms(),
            #[cfg(feature = "std")]
            ClockSource::System(clock) => clock.now_ms(),
        }
    }

    pub(super) fn since_the_machine_started(&self) -> Option<u64> {
        match self {
            ClockSource::Borrowed(clock) => clock.since_the_machine_started(),
            #[cfg(feature = "std")]
            ClockSource::System(clock) => clock.since_the_machine_started(),
        }
    }

    pub(super) fn sleep_ms(&mut self, millis: u64) {
        match self {
            ClockSource::Borrowed(clock) => clock.sleep_ms(millis),
            #[cfg(feature = "std")]
            ClockSource::System(clock) => clock.sleep_ms(millis),
        }
    }

    pub(super) fn wall_clock(&self) -> Option<crate::date::WallClock> {
        match self {
            ClockSource::Borrowed(clock) => clock.wall_clock(),
            #[cfg(feature = "std")]
            ClockSource::System(clock) => clock.wall_clock(),
        }
    }
}

/// What one statement did, stored compactly during execution so hot loops do
/// not heap-allocate `op` strings for every statement.
#[derive(Debug, Clone)]
pub(super) struct RecordedStep {
    pub(super) line: u32,
    pub(super) op: alloc::borrow::Cow<'static, str>,
    pub(super) detail: String,
    pub(super) ok: bool,
    pub(super) elapsed_ms: u64,
}

impl RecordedStep {
    pub(super) fn into_step(self) -> Step {
        Step {
            line: self.line,
            op: self.op.into_owned(),
            detail: self.detail,
            ok: self.ok,
            elapsed_ms: self.elapsed_ms,
        }
    }
}

/// What one statement did.
#[derive(Debug, Clone)]
pub struct Step {
    pub line: u32,
    pub op: String,
    pub detail: String,
    pub ok: bool,
    pub elapsed_ms: u64,
}

/// One box that answered itself, and what it would have shown.
///
/// The `MsgBox` of a run whose dialogs answer themselves opens no window,
/// and the report carries what the box would have shown, so that a client
/// measures the box without a mouse. The `options` are the `uType` of the
/// box of the machine -- the set of the buttons in the four lowest bits,
/// the icon in the four after them and the default button in the two after
/// those.
#[derive(Debug, Clone)]
pub struct TheBox {
    /// The line of the `MsgBox`.
    pub line: u32,
    /// The `uType` of the box.
    pub options: i64,
    /// The names of the buttons of the set.
    pub buttons: Vec<String>,
    /// The icon of the options.
    pub icon: i64,
    /// The default button of the options.
    pub default: i64,
    /// The seconds the box waits for a person, when it has a time.
    pub timeout: Option<f64>,
    /// The button that the box answered.
    pub answer: String,
    /// The title of the box.
    pub title: String,
    /// The text of the box.
    pub text: String,
}

/// The whole run: the steps, the output, and whether it finished.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub ok: bool,
    pub steps: Vec<Step>,
    /// The steps that took longer than the threshold, the slowest first.
    pub slow: Vec<Step>,
    pub output: Vec<String>,
    /// The text that the script wrote to the console of the machine.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the console of the
    /// official is a text, and the writes of it are appended to that
    /// text. The `output` of the report is the list of the writes and of
    /// the texts of the dialogs, and this is the text of the console.
    pub console: String,
    /// The text that the script wrote to standard error (`**`).
    pub stderr_console: String,
    /// The warnings of the script.
    pub warnings: Vec<crate::warnings::Warning>,
    pub notes: Vec<String>,
    pub error: Option<String>,
    pub error_line: Option<u32>,
    /// The stack of the failure: the file and the line of every frame, the
    /// way the `Stack` of an error of the v2 names them. `None` when the run
    /// did not fail.
    pub error_stack: Option<String>,
    pub exit_code: Option<i32>,
    /// Whether the script asked to run again.
    ///
    /// The `Reload` of v2.0.33 asks the runner to start the script again,
    /// and the runner is the one that owns the process.
    pub reload: bool,
    pub elapsed_ms: u64,
    pub variables: BTreeMap<String, Value>,
    /// The boxes that answered themselves, in the order they came, with
    /// what each of them would have shown.
    pub dialogs: Vec<TheBox>,
    /// The threads of the AHK_H the script made, in the order it made them
    /// (the decision D4): the report of a run with threads is the report of
    /// the main thread plus this array.
    pub threads: Vec<crate::report::TheThreadOfTheReport>,
    /// Per-run structured execution trace captured when `with_structured_trace` is enabled.
    pub structured_trace: Option<crate::trace::StructuredTrace>,
    /// Per-run execution & call-graph profiler captured when `with_structured_trace` is enabled.
    pub structured_profile: Option<crate::trace::StructuredProfile>,
}

/// The way a script left a block.
pub(crate) enum Flow {
    /// The `break` of a loop, with the level of the loop it leaves.
    ///
    /// Measured on the binary of v2.0.19: `break 2` leaves
    /// the two loops it is inside, and every loop that the flow crosses
    /// takes one level away from it. A plain `break` is the level one.
    Break(u32),
    /// The `continue` of a loop, with the level of the loop it continues.
    Continue(u32),
    Return(Option<Value>),
    Exit(i32),
    /// The `Reload` of v2.0.33: the script asked to run again.
    ///
    /// Measured on the binary of v2.0.33: the old instance
    /// ends, and the new one runs the same script again with the same
    /// arguments. A script that comes from the standard input has no file
    /// to run again, and the v2 does nothing then. The runner of this tree
    /// is the one that starts the new instance: the runtime marks the ask,
    /// the end of the statements carries it out, and the report tells it to
    /// the runner.
    Reload,
    /// The jump of a `Goto`: the name of the label, as the script wrote
    /// it, and the line of the jump.
    ///
    /// The name is the text of the parameter, and not its value: v2 reads
    /// the name of a label as it stands, and the quotes of a text are part
    /// of it.
    Goto {
        name: String,
        line: u32,
        /// Whether the name came from an expression (`goto(name)`) and the
        /// label is resolved when the jump runs.
        computed: bool,
    },
}

/// What the body of a loop did, as the loop that ran it reads it.
///
/// A `break N` or a `continue N` leaves the loops it names, and the loop
/// that catches the flow is the one that the level names: every loop takes
/// one level away and passes the rest on. Measured on the binary of
/// v2.0.19.
pub(crate) enum TheFlowOfALoop {
    /// The body ran to its end, or an inner loop took the flow.
    Next,
    /// This loop ends.
    Break,
    /// The next turn of this loop begins.
    Continue,
    /// The flow is not this loop's: it goes on out of the loop.
    Out(RuntimeFailure),
}

/// What the body of a loop did, with one level taken away by the loop that
/// reads it.
///
/// Measured on the binary of v2.0.19: the loop of the level
/// catches the flow, and the loops that the flow crosses hand the next
/// level on.
pub(super) fn the_flow_of_a_loop_body(outcome: Result<(), RuntimeFailure>) -> TheFlowOfALoop {
    match outcome {
        Ok(()) => TheFlowOfALoop::Next,
        Err(RuntimeFailure::Flow(Flow::Break(level))) if level <= 1 => TheFlowOfALoop::Break,
        Err(RuntimeFailure::Flow(Flow::Continue(level))) if level <= 1 => TheFlowOfALoop::Continue,
        Err(RuntimeFailure::Flow(Flow::Break(level))) => {
            TheFlowOfALoop::Out(RuntimeFailure::Flow(Flow::Break(level - 1)))
        }
        Err(RuntimeFailure::Flow(Flow::Continue(level))) => {
            TheFlowOfALoop::Out(RuntimeFailure::Flow(Flow::Continue(level - 1)))
        }
        Err(other) => TheFlowOfALoop::Out(other),
    }
}

/// What the functions of the error said about a failure.
///
/// The answers are the ones of v2: 0 lets the failure go on, 1 hides it,
/// and -1 hides it and lets the thread continue.
pub(super) enum TheError {
    /// The failure goes on: it is the error of the run.
    Goes,
    /// The failure is hidden, and the thread ends.
    Hidden,
    /// The failure is hidden, and the thread continues.
    Continues,
}

/// A function the script defined.
#[derive(Clone)]
pub(super) struct Function {
    /// The name of the function, as the script wrote it.
    pub(super) name: Text,
    /// Unique static-storage key (same as `name` for top-level functions,
    /// disambiguated with enclosing parent key + line for nested functions).
    pub(super) static_key: Text,
    /// The parameters it takes.
    pub(crate) parameters: Vec<Parameter>,
    /// Lowercased parameter names, precomputed once.
    pub(super) param_keys: Vec<Text>,
    /// Whether `param_keys` has no duplicate names.
    pub(super) distinct_params: bool,
    /// Lowercased parameter name set, shared into every call `Frame`.
    pub(super) param_names: Rc<BTreeSet<String>>,
    pub(super) body: Vec<Node>,
    /// The declarations of the function, shared into every call.
    pub(super) declarations: Rc<Declarations>,
    /// Label names in `body`, precomputed once.
    pub(super) labels: Rc<Vec<String>>,
    /// The names that the body of the function holds in its table of
    /// variables, for the write of a name that the script builds.
    pub(super) names_of_the_body: Rc<BTreeSet<String>>,
    /// Whether `body` begins with a bare `local` (force-local mode).
    pub(super) force_local: bool,
    /// Whether `body` contains any nested `FunctionDef`s.
    pub(super) has_nested_functions: bool,
    /// Whether the body has a `return` with a value. In the v2.1 mode a
    /// function that can return a value returns the absent one when it
    /// reaches its closing brace; one that never does returns the blank.
    pub(super) has_explicit_return: bool,
    pub(super) required_params: usize,
    pub(super) is_variadic: bool,
    pub(super) has_by_ref: bool,
    pub(super) has_optional: bool,
    pub(super) has_numget_param: bool,
    /// The scopes the function closes over.
    ///
    /// A function that is written inside another one sees the variables of
    /// the one around it, and it writes them there too.
    pub(super) closure: Vec<ScopeTable>,
    /// The names of the frames the function was written inside, outermost
    /// first: a nested function sees the statics of the functions around
    /// it, and the statics live under the name of the frame, not in the
    /// scope of the call.
    pub(super) closure_frames: Option<Rc<[Text]>>,
    /// The `Declarations` of each enclosing lexical scope in `closure`,
    /// outermost first, so a nested function can write into an enclosing
    /// function's declared or implicit local even before it has been assigned.
    pub(super) closure_declarations: Vec<Rc<Declarations>>,
    /// Whether the function is a macro of the AHK_H: the `macro ` prefix,
    /// whose body runs in the scope of the caller.
    pub(super) is_macro: bool,
    /// Lazily compiled `#![no_std]` integer-register bytecode for pure recursive functions.
    pub(super) fast_int_fn: RefCell<Option<Option<Rc<IntFnProgram>>>>,
}

impl Function {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        name: impl Into<Text>,
        parameters: Vec<Parameter>,
        body: Vec<Node>,
        declarations: Declarations,
        closure: Vec<ScopeTable>,
        closure_frames: Option<Rc<[Text]>>,
        closure_declarations: Vec<Rc<Declarations>>,
        is_macro: bool,
    ) -> Rc<Self> {
        let param_keys: Vec<Text> = parameters
            .iter()
            .map(|p| the_lower_text(&p.name))
            .collect();
        let distinct_params =
            (0..param_keys.len()).all(|i| !param_keys[..i].contains(&param_keys[i]));
        let param_names = Rc::new(the_names_of_the_parameters(&parameters));
        let declarations = Rc::new(declarations);
        let labels = Rc::new(the_labels_of(&body));
        let force_local = the_body_is_in_the_force_local_mode(&body);
        let names_of_the_body = Rc::new(the_names_of_the_body_of_the_v1(&body));
        let has_nested_functions = body_has_nested_functions(&body);
        let has_explicit_return = body_has_an_explicit_return(&body);
        let required_params = parameters.iter().filter(|p| p.is_required()).count();
        let is_variadic = parameters.iter().any(|p| p.variadic);
        let has_by_ref = parameters.iter().any(|p| p.by_ref);
        let has_optional = parameters.iter().any(|p| p.optional);
        let has_numget_param = parameters
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case("numget"));
        let name: Text = name.into();
        let static_key = name.clone();
        Rc::new(Self {
            name,
            static_key,
            names_of_the_body,
            parameters,
            param_keys,
            distinct_params,
            param_names,
            body,
            declarations,
            labels,
            force_local,
            has_nested_functions,
            has_explicit_return,
            required_params,
            is_variadic,
            has_by_ref,
            has_optional,
            has_numget_param,
            closure,
            closure_frames,
            closure_declarations,
            is_macro,
            fast_int_fn: RefCell::new(None),
        })
    }
}

/// The loader of modules at run time: it answers the name and the source
/// of the module file the runner found for a name, or `None` when no file
/// answers it. The language crate does no I/O: the runner installs this.
pub type ModuleLoader =
    alloc::boxed::Box<dyn FnMut(&str) -> Result<Option<(String, String)>, String>>;

/// A task of the `Script` messaging of the ks dialect: the work of a
/// `Post` or an `Exit`, which settles while the script pumps its events.
///
/// The `Task` of KeySharp is a .NET task given a face a script can use;
/// this tree keeps no async runtime, so the task is the state of one
/// exchange, advanced by the pump of the script and read by the object
/// the script holds.
pub(crate) struct ScriptTask {
    /// The number that names the task in this run.
    pub id: u64,
    /// The work the task carries.
    pub kind: ScriptTaskKind,
    /// 0 while pending, 1 when succeeded, 2 when failed.
    pub status: u8,
    /// The value the task produced, when it succeeded.
    pub result: Value,
    /// The message of the failure, when it failed.
    pub error: String,
    /// The object of the class `Task` the script reads, when it has read
    /// one: the same task answers the same object.
    pub object: Option<Value>,
}

/// The work a script task carries.
pub(crate) enum ScriptTaskKind {
    /// A message sent with `Post`: the reply settles the task.
    Exchange { handle: u64 },
    /// An exit requested with `Exit`: the request is acknowledged first,
    /// and the end of the original process settles the task. The process
    /// handle, when the machine gave one, is the reliable signal of the
    /// end: the code of the exit is set early in the termination, but the
    /// process object is signaled only when the process is wholly gone.
    Exit {
        handle: u64,
        pid: u32,
        ticks: i64,
        acknowledged: bool,
        process_handle: Option<i64>,
    },
}

/// A timer the script set.
///
/// The timer names a function of the script, and it runs between the
/// statements, not in a thread of its own.
pub(super) struct Timer {
    /// The timers the script set, with the facts of each one.
    ///
    /// The name of the function it runs, the milliseconds between two runs,
    /// and when it ran the last time.
    /// The name of the function the timer runs.
    pub(super) name: String,
    /// The function of the script that the timer runs, when the
    /// script gave one that has no name.
    ///
    /// A function of the script that is bound to arguments has no
    /// name, and the timer of it is the function itself.
    ///
    /// Measured on the binary of v1.1.37.02: the
    /// `SetTimer, % fn, -5` of a script of the v1, where `fn` is
    /// a function that is bound to arguments, runs the function after
    /// five milliseconds, and the tree never ran it: the timer of the
    /// tree is kept by the name of the function, and a function that
    /// is bound to arguments has no name.
    pub(super) function: Option<Value>,
    /// The milliseconds between two runs.
    pub(super) period: u64,
    /// Whether the timer runs once and is gone.
    ///
    /// Read in the CHM of the v1.1.37.02 (`SetTimer.htm`) and measured on
    /// the binary of v1.1.37.02: the `SetTimer, Label, -150`
    /// of the v1 runs the subroutine once, after a hundred and fifty
    /// milliseconds, and the timer of it is over.
    pub(super) once: bool,
    /// When it ran the last time.
    pub(super) last: u64,
    /// When the callback last started, and `None` before the first run.
    ///
    /// The `Elapsed` of the `Timer` of KeySharp v0.0.0.19 reads this one:
    /// the milliseconds since the callback last started, unavailable
    /// before its first execution. The `last` above is the moment of the
    /// schedule -- it is written at the registration and after the
    /// callback ends -- so it cannot answer that question.
    pub(super) last_start: Option<u64>,
    /// The order of the timer among the others.
    ///
    /// The priority of the v2 is the order of the timers: the smallest
    /// first, and the one with the same number in the order in which it
    /// was created.
    pub(super) priority: i64,
    /// True while this timer's own callback is executing, preventing recursive
    /// self-reentrancy until the active timer call returns.
    pub(super) running: bool,
    /// The object of the class `Timer` the script reads, when it has read
    /// one: the same timer answers the same object, and the facts of the
    /// timer are written into it when they change.
    pub(super) object: Option<Value>,
}

/// A function of the script that the runtime calls.
///
/// It is the callback of the exit or of the error. The name is the one the
/// script wrote, and the line is the line of the statement that registered
/// it: a function that fails says where it was asked for.
#[derive(Clone)]
pub(crate) struct Callback {
    /// The name of the function the script registered.
    pub name: String,
    /// The callable value registered by v2 scripts, if any.
    pub target: Option<Value>,
    /// The line of the statement that registered it.
    pub line: u32,
}

impl Callback {
    /// Whether two callback registrations target the same callable or name.
    pub(crate) fn matches(&self, other: &Self) -> bool {
        match (&self.target, &other.target) {
            (Some(Value::Object(a)), Some(Value::Object(b))) => {
                if SharedCell::ptr_eq(a, b) {
                    return true;
                }
                let a_bound = a.borrow();
                let b_bound = b.borrow();
                if a_bound.value_of(BOUND).is_some()
                    || b_bound.value_of(BOUND).is_some()
                    || a_bound.value_of(CLOSURE).is_some()
                    || b_bound.value_of(CLOSURE).is_some()
                {
                    return false;
                }
                !self.name.is_empty() && self.name.eq_ignore_ascii_case(&other.name)
            }
            (None, None) => self.name.eq_ignore_ascii_case(&other.name),
            (Some(_), None) | (None, Some(_)) => {
                !self.name.is_empty() && self.name.eq_ignore_ascii_case(&other.name)
            }
            _ => false,
        }
    }
}

/// A frame of a call that runs.
///
/// The frame is the name of the function or of the method, and the line of
/// the statement that runs in it. The stack of an error of v2 names both.
#[derive(Debug, Clone)]
pub(super) struct Frame {
    pub(super) name: Text,
    pub(super) static_key: Text,
    pub(super) line: u32,
    /// The frames the function that runs was written inside: their statics
    /// are visible to it, the way a closure sees the variables around it.
    pub(super) closed_frames: Option<Rc<[Text]>>,
    /// How many enclosing lexical scopes on `self.scopes` this frame closes
    /// over (`0` for top-level functions and methods).
    pub(super) closure_depth: usize,
    /// The place of the scope of the call itself in `scopes`, when the frame
    /// has one: a function and a method do, and the frame that initialises
    /// the statics of the body of a class does not.
    ///
    /// The place stays the same for as long as the frame lives -- the frames
    /// below it cannot return before it does -- and that is what a reference
    /// that is kept after a call needs (`the_kept_scope_of`).
    pub(super) own_scope: Option<usize>,
    /// The `Declarations` of the enclosing lexical scopes, outermost first.
    pub(super) closed_declarations: Vec<Rc<Declarations>>,
    /// The names that the function that runs takes as parameters.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: a
    /// parameter is the variable of the function and not the variable of
    /// the script, and it wins over a super-global of the script -- the
    /// `f(gv) { gv := 42 }` writes the parameter and not the global.
    pub(super) parameters: Rc<BTreeSet<String>>,
    /// The names that the body of the function that runs holds in its table
    /// of variables: the names it reads and the names it writes, anywhere in
    /// the body.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1 decides where
    /// a name that the script builds is written with this table -- a name
    /// that the function names anywhere is a variable of the function, and a
    /// name that it does not name is a variable of the script.
    pub(super) names_of_the_body: Rc<BTreeSet<String>>,
    /// Whether the function that runs is in the force-local mode.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// mode is the bare `local` of the first line of the body, and a
    /// super-global of the script is not reachable in it.
    pub(super) force_local: bool,
    /// True while evaluating default parameter expressions for this call:
    /// variable lookup runs in this frame's scope/closure/declarations, while
    /// `A_ThisFunc` still reports the caller's frame (measured on v2.0.33 and
    /// v2.1-alpha.40).
    pub(super) binding_parameters: bool,
}

/// A label of the script whose subroutine runs.
///
/// The `What` of an `Exception` of the v1 that the call does not give one is
/// the name of the thing that runs where the object is made, and the name of
/// a subroutine of a label is the name of the label.
#[derive(Debug, Clone)]
pub(super) struct TheLabelThatRuns {
    /// The name of the label, the way the `Gosub` resolved it.
    pub(super) name: String,
    /// How many frames there were when the subroutine began: a frame that was
    /// pushed after that belongs to the subroutine.
    pub(super) frames: usize,
    /// Whether the subroutine runs in a thread of its own -- the timer and the
    /// hotkey of the v1 -- so that the frames that were there when it began
    /// are the frames of the thread it interrupted, and not its own.
    pub(super) a_thread_of_its_own: bool,
}

/// The state of the one thread of the run.
///
/// The tree runs one script in one thread, and this is the state of it: what
/// the `Thread` of v2.0.33 writes.
///
/// Measured on the binary of v2.0.33: `Thread "Priority", 5`
/// is accepted, `Thread "NoTimers", 0` is accepted, and `Thread "Bogus"`
/// refuses with the name of the function. The priority of a thread orders
/// the timers of the script, and the window of the interruption keeps the
/// thread from being interrupted for so long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadState {
    /// The priority of the thread: the lower the number, the earlier the
    /// timers of the thread run.
    pub priority: i64,
    /// How long the thread may not be interrupted, in milliseconds.
    ///
    /// The v1: the window of the current thread -- the `Thread, Interrupt,
    /// 400` of the v1 keeps the timers and the hotkeys of the script from
    /// running for 400 milliseconds.
    ///
    /// The v2: the window of the threads that start later -- the `Thread
    /// "Interrupt", 400` of the v2 keeps the thread that starts later from
    /// being interrupted for 400 milliseconds, and not the thread that sets
    /// the window. Measured on the binary of v2.0.33 (the headless build):
    /// the timer that interrupts a running thread interrupts it fifteen
    /// milliseconds after it started, with 0, 400 and 2000 as the duration
    /// of the window -- the duration does not change the interruption.
    pub uninterruptible_ms: i64,
    /// How many lines the thread may run without being interrupted.
    ///
    /// The window of the interruption, the lines of it: the thread that
    /// starts later becomes interruptible when the milliseconds of the
    /// window have passed or the lines of it have run.
    pub uninterruptible_lines: i64,
    /// Whether the timers of the script may run.
    pub allow_timers: bool,
    /// The criticality of the thread: the number that `A_IsCritical` answers.
    ///
    /// Measured on the binary of v2.0.33 (the headless build):
    /// - `Critical()` answers the criticality that was there and leaves
    ///   sixteen in it -- the thread is critical;
    /// - `Critical(x)` answers the criticality that was there and leaves the
    ///   number of `x` in it: `Critical(true)` leaves one and
    ///   `Critical(false)` leaves zero;
    /// - `A_IsCritical` answers the number that is there: sixteen while the
    ///   thread is critical and zero when it is not.
    pub critical: i64,
}

impl Default for ThreadState {
    /// The state of a thread that nobody touched.
    ///
    /// The timers of the script run, and the thread is not interrupted:
    /// the v2 is the same way -- the `Thread "NoTimers", 1` is what takes
    /// the timers away.
    fn default() -> Self {
        Self {
            priority: 0,
            uninterruptible_ms: 0,
            uninterruptible_lines: 0,
            allow_timers: true,
            critical: 0,
        }
    }
}

/// A frame of a thread of the run.
///
/// WHY: the official of the v2.0.33 has one frame per thread: the state
/// of the thread that runs and the depth of its calls belong to it, and
/// the frame of the thread that was interrupted comes back when it
/// resumes.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ThreadFrame {
    /// The state of the thread: the priority, the window of the
    /// interruption, the timers and the criticality.
    pub(super) state: ThreadState,
    /// The depth of the calls of the thread that was interrupted: it is
    /// the depth that comes back when the thread of this frame ends.
    pub(super) depth: usize,
}



/// The format of the whole numbers, the way the dialect formats them.
///
/// Measured on the binary of v1.1.37.02: the format is "D"
/// when the script begins, and the `SetFormat` turns it into "H" or "h".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IntegerFormat {
    /// The base ten: 255.
    Decimal,
    /// The base sixteen with the prefix: 0xFF.
    Hexadecimal,
    /// The base sixteen with the prefix and the lower case digits: 0xff.
    HexadecimalLower,
}

impl IntegerFormat {
    /// The name of the format, the way the `A_FormatInteger` says it.
    pub fn name(&self) -> &'static str {
        match self {
            IntegerFormat::Decimal => "D",
            IntegerFormat::Hexadecimal => "H",
            IntegerFormat::HexadecimalLower => "h",
        }
    }

    /// The text of a whole number in this format.
    ///
    /// Measured on the binary of v1.1.37.02: the sign is in
    /// front of the prefix: the -255 is "-0xFF".
    pub fn the_text_of(&self, number: i64) -> String {
        match self {
            IntegerFormat::Decimal => number.to_string(),
            IntegerFormat::Hexadecimal => the_hexadecimal_text_of(number, true),
            IntegerFormat::HexadecimalLower => the_hexadecimal_text_of(number, false),
        }
    }
}

/// The text of a whole number in the base of sixteen.
///
/// Measured on the binary of v1.1.37.02: the sign is in
/// front of the prefix, and not in front of the digits: the -255 is
/// "-0xFF".
pub(super) fn the_hexadecimal_text_of(number: i64, upper: bool) -> String {
    let sign = if number < 0 { "-" } else { "" };
    let digits = number.unsigned_abs();
    if upper {
        format!("{sign}0x{digits:X}")
    } else {
        format!("{sign}0x{digits:x}")
    }
}

/// The format of the floats, the way the dialect formats them.
///
/// Measured on the binary of v1.1.37.02: the format is "0.6"
/// when the script begins, and it is the width of the text, the number of
/// the decimals and the scientific notation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FloatFormat {
    /// The width of the text: the number is padded to it.
    pub width: u32,
    /// The text is padded with zeroes and not with spaces.
    pub zeroes: bool,
    /// The text is justified to the left and not to the right.
    pub left: bool,
    /// The number of the decimals of the text.
    pub decimals: u32,
    /// The text is in the scientific notation.
    pub scientific: bool,
    /// The exponent is in upper case.
    pub upper: bool,
}

impl FloatFormat {
    /// The format of the v1 when the script begins: "0.6".
    pub const DEFAULT: FloatFormat = FloatFormat {
        width: 0,
        zeroes: false,
        left: false,
        decimals: 6,
        scientific: false,
        upper: false,
    };

    /// The text of a float in this format.
    ///
    /// The number is rounded to the decimals of the format, and the text is
    /// padded to the width of it.
    pub fn the_text_of(&self, number: f64) -> String {
        // Measured on the binary of v1.1.37.02: the infinity
        // of the v1 is the text of the C library: "1.#INF00" and "-1.#INF00".
        if number.is_infinite() {
            return if number < 0.0 {
                "-1.#INF00".to_string()
            } else {
                "1.#INF00".to_string()
            };
        }
        let decimals = self.decimals as usize;
        let text = if self.scientific {
            let formatted = format!("{:.*e}", decimals, number);
            // The exponent of the v1 has a sign and three digits: `1.0e+003`.
            let (mantissa, exponent) = match formatted.split_once('e') {
                Some((mantissa, exponent)) => (mantissa.to_string(), exponent.to_string()),
                None => (formatted.clone(), String::new()),
            };
            let exponent = match exponent.strip_prefix('-') {
                Some(rest) => format!("-{}", the_digits_of_the_exponent(rest)),
                None => format!("+{}", the_digits_of_the_exponent(&exponent)),
            };
            format!("{mantissa}e{exponent}")
        } else {
            the_text_of_the_number(number, decimals)
        };
        let width = self.width as usize;
        if text.chars().count() >= width {
            return text;
        }
        let padding = width - text.chars().count();
        if self.zeroes {
            // The zeroes go before the number, and the sign keeps its place.
            let (sign, rest) = match text.strip_prefix('-') {
                Some(rest) => ("-", rest),
                None => ("", text.as_str()),
            };
            let mut padded = String::from(sign);
            padded.push_str(&"0".repeat(padding));
            padded.push_str(rest);
            padded
        } else if self.left {
            let mut padded = text;
            padded.push_str(&" ".repeat(padding));
            padded
        } else {
            let mut padded = " ".repeat(padding);
            padded.push_str(&text);
            padded
        }
    }
}

/// The sense of the case, the way the dialect compares the letters.
///
/// Measured on the binary of v1.1.37.02: the sense is "Off"
/// when the script begins, and the `StringCaseSense` turns it into "On" or
/// into "Locale".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CaseSense {
    /// The letters A-Z are the same as their lower case, and the others are
    /// not.
    Off,
    /// The letters are taken as they are.
    On,
    /// The letters follow the rules of the locale of the machine.
    Locale,
}

impl CaseSense {
    /// The name of the sense, the way the `A_StringCaseSense` says it.
    pub fn name(&self) -> &'static str {
        match self {
            CaseSense::Off => "Off",
            CaseSense::On => "On",
            CaseSense::Locale => "Locale",
        }
    }

    /// The method that compares two texts.
    ///
    /// Measured on the binary of v1.1.37.02: the sense that is
    /// On takes the letters as they are, and the sense that is Off treats the
    /// letters A-Z as their lower case and the others as they are.
    pub fn the_method(&self) -> CaseMethod {
        match self {
            CaseSense::Off => CaseMethod::Ascii,
            CaseSense::On => CaseMethod::Exact,
            CaseSense::Locale => CaseMethod::Locale,
        }
    }

    /// The method that the equal sign of the v1 uses.
    ///
    /// Measured on the binary of v1.1.37.02: the equal sign is
    /// always without regard to the case, and the method of the locale is the
    /// one it uses when the sense is On: `"ä" = "Ä"` is true when the sense
    /// is On, and it is false when the sense is Off.
    pub fn the_method_of_the_equal_sign(&self) -> CaseMethod {
        match self {
            CaseSense::Off => CaseMethod::Ascii,
            CaseSense::On | CaseSense::Locale => CaseMethod::Locale,
        }
    }
}

/// The method that compares the letters of two texts.
///
/// The method of the locale is the one of the machine, and the tree does
/// not ask the machine for it: it folds the letters of the Unicode, which
/// is the method of the locale of every machine that is written in the
/// Latin alphabet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CaseMethod {
    Ascii,
    Exact,
    Locale,
}

/// Whether two texts are the same, with the method of the case.
pub(crate) fn the_same_text(left: &str, right: &str, method: CaseMethod) -> bool {
    match method {
        CaseMethod::Ascii => left.eq_ignore_ascii_case(right),
        CaseMethod::Exact => left == right,
        CaseMethod::Locale => left.to_lowercase() == right.to_lowercase(),
    }
}

/// Whether two numbers are the same number.
///
/// The whole numbers are compared as whole numbers: the machine cannot
/// hold every one of them exactly as a float, and the numbers that it
/// rounds are not the same number.
pub(crate) fn the_same_number(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(one), Value::Int(other)) => one == other,
        _ => left.to_number() == right.to_number(),
    }
}

/// Whether the text of the needle is in the text of the haystack, with the
/// method of the case.
///
/// Measured on the binary of v1.1.37.02: the `IfInString` of
/// the v1 finds the text of the needle in the variable, and the sense of the
/// case says whether the letters of them are the same.
pub(crate) fn the_text_contains(haystack: &str, needle: &str, method: CaseMethod) -> bool {
    match method {
        CaseMethod::Ascii => haystack
            .to_ascii_lowercase()
            .contains(&needle.to_ascii_lowercase()),
        CaseMethod::Exact => haystack.contains(needle),
        CaseMethod::Locale => haystack.to_lowercase().contains(&needle.to_lowercase()),
    }
}

/// How two texts stand to each other, with the method of the case.
///
/// Measured on the binary of v1.1.37.02: the texts of the v1
/// are compared letter by letter, and the method of the case says whether
/// the letters of them are the same: `"a" < "B"` is true when the sense is
/// Off, and it is false when the sense is On.
pub(crate) fn the_order_of_the_texts(
    left: &str,
    right: &str,
    method: CaseMethod,
) -> core::cmp::Ordering {
    match method {
        CaseMethod::Ascii => {
            let left = left.to_ascii_lowercase();
            let right = right.to_ascii_lowercase();
            left.cmp(&right)
        }
        CaseMethod::Exact => left.cmp(right),
        CaseMethod::Locale => left.to_lowercase().cmp(&right.to_lowercase()),
    }
}

/// The digits of the exponent of the scientific notation: three at least.
pub(super) fn the_digits_of_the_exponent(digits: &str) -> String {
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        "000".to_string()
    } else if digits.len() < 3 {
        format!("0{digits:0>2}")
    } else {
        digits.to_string()
    }
}

/// The text of a number, with the decimals of the format.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// writes the number with seventeen digits, and it rounds that number to
/// the decimals of the format -- a half goes away from the zero. The text of
/// the C library writes the digits that the double holds, and the two tell
/// each other apart in the numbers that are big: `Exp(65)` is
/// "16948892444103338000000000000.000000" and not
/// "16948892444103337803358666752.000000".
pub(super) fn the_text_of_the_number(number: f64, decimals: usize) -> String {
    // Measured on the binary of v1.1.37.02: the zero that is the negative
    // zero of the computation keeps its sign -- the `0.0 * -1` is
    // "-0.000000" -- the way the C library prints it.
    let negative = number.is_sign_negative();
    // The seventeen digits of the double, and the place of the point.
    let exact = format!("{:.16e}", number.abs());
    let (mantissa, exponent) = match exact.split_once('e') {
        Some((mantissa, exponent)) => (mantissa, exponent),
        None => (exact.as_str(), "0"),
    };
    let digits: String = mantissa
        .chars()
        .filter(|character| character.is_ascii_digit())
        .collect();
    let exponent: i32 = exponent.parse().unwrap_or(0);
    // The number is the digits with the point after `exponent + 1` of them.
    let point = exponent + 1;
    let mut whole = String::new();
    let mut fraction = String::new();
    if point <= 0 {
        whole.push('0');
        for _ in 0..-point {
            fraction.push('0');
        }
        fraction.push_str(&digits);
    } else {
        let point = point as usize;
        if point >= digits.len() {
            whole.push_str(&digits);
            for _ in 0..point - digits.len() {
                whole.push('0');
            }
        } else {
            whole.push_str(&digits[..point]);
            fraction.push_str(&digits[point..]);
        }
    }
    // The rounding: a half goes away from the zero.
    if fraction.len() > decimals {
        if fraction.as_bytes()[decimals] >= b'5' {
            let mut index = decimals;
            let mut carries = true;
            while carries && index > 0 {
                index -= 1;
                let digit = fraction.as_bytes()[index] - b'0';
                if digit == 9 {
                    fraction.replace_range(index..index + 1, "0");
                } else {
                    fraction.replace_range(index..index + 1, &format!("{}", digit + 1));
                    carries = false;
                }
            }
            if carries {
                // The rounding passed the point, and the whole number grows.
                let mut index = whole.len();
                let mut carries = true;
                while carries && index > 0 {
                    index -= 1;
                    let digit = whole.as_bytes()[index] - b'0';
                    if digit == 9 {
                        whole.replace_range(index..index + 1, "0");
                    } else {
                        whole.replace_range(index..index + 1, &format!("{}", digit + 1));
                        carries = false;
                    }
                }
                if carries {
                    whole.insert(0, '1');
                }
            }
        }
        fraction.truncate(decimals);
    } else {
        for _ in fraction.len()..decimals {
            fraction.push('0');
        }
    }
    let mut text = String::new();
    if negative {
        text.push('-');
    }
    text.push_str(&whole);
    if decimals > 0 {
        text.push('.');
        text.push_str(&fraction);
    }
    text
}

/// The failure of the runtime, as the failure of a built-in.
///
/// A built-in answers with a message and a line, and not with the flow
/// of the script: a timeout or a return is not a thing a built-in can
/// hand back.
pub(crate) fn as_error(failure: RuntimeFailure, line: u32) -> RuntimeError {
    match failure {
        RuntimeFailure::Error(error) => error,
        RuntimeFailure::Detailed(error, _) => error,
        _ => RuntimeError {
            message: "the runtime cannot answer that.".into(),
            line,
        },
    }
}

/// The failure of a handler of an event, as the failure of the pump.
///
/// A `return` in a handler ends the handler and not the run that asked
/// for it: the handler runs in the stack of the statement that pumped
/// the machine, and a `return` that came out of it would unwind that
/// statement -- and with it the function that was running.
pub(crate) fn the_failure_of_a_handler(
    failure: RuntimeFailure,
    line: u32,
) -> Option<RuntimeError> {
    match failure {
        RuntimeFailure::Flow(Flow::Return(_) | Flow::Exit(_) | Flow::Reload) => None,
        other => Some(as_error(other, line)),
    }
}

/// The fields of a text that is separated the way a CSV file is.
///
/// Measured on the binary of v2.0.19: the separator is the
/// comma; a field that begins with a quote runs to the closing quote, and a
/// pair of quotes inside it is one quote; the text between the closing quote
/// and the comma is dropped; a quote that is not the first character of a
/// field is the quote itself; a quote that is never closed takes the rest of
/// the text; the newline is not a separator; a comma at the end of the text
/// is the empty field after it, and a text that is empty has no field at all.
pub(super) fn the_fields_of_a_csv(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let characters: Vec<char> = text.chars().collect();
    let mut fields = Vec::new();
    let mut index = 0;
    loop {
        let mut field = String::new();
        if characters.get(index) == Some(&'"') {
            index += 1;
            loop {
                match characters.get(index) {
                    None => break,
                    Some('"') => {
                        if characters.get(index + 1) == Some(&'"') {
                            field.push('"');
                            index += 2;
                        } else {
                            index += 1;
                            break;
                        }
                    }
                    Some(character) => {
                        field.push(*character);
                        index += 1;
                    }
                }
            }
            while let Some(character) = characters.get(index) {
                if *character == ',' {
                    break;
                }
                index += 1;
            }
        } else {
            while let Some(character) = characters.get(index) {
                if *character == ',' {
                    break;
                }
                field.push(*character);
                index += 1;
            }
        }
        fields.push(field);
        if characters.get(index) == Some(&',') {
            index += 1;
            if index >= characters.len() {
                fields.push(String::new());
                break;
            }
            continue;
        }
        break;
    }
    fields
}

/// The pieces of a text, cut at every character of the delimiters.
///
/// The pieces keep the order they had, and an empty piece is a piece:
/// the text "a,,b" has three.
pub(crate) fn split_on_any(text: &str, delimiters: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if delimiters.contains(character) {
            pieces.push(core::mem::take(&mut current));
            continue;
        }
        current.push(character);
    }
    pieces.push(current);
    pieces
}

/// Whether two values are equal, the way a script expects.
///
/// A number that came out of an addition is compared with a number that
/// was written down: `2` and `2.0` are the same number, even though one
/// of them is a whole number and the other is not.
pub(super) fn values_equal(left: &Value, right: &Value, case_sensitive: bool) -> bool {
    values_equal_with(
        left,
        right,
        if case_sensitive {
            CaseMethod::Exact
        } else {
            CaseMethod::Ascii
        },
    )
}

/// Whether two values are equal, with the method of the case.
///
/// The numbers are the same number, and the texts are the same text with
/// the method that the caller asks for.
pub(super) fn values_equal_with(left: &Value, right: &Value, method: CaseMethod) -> bool {
    // An object is the same object and nothing else.
    //
    // Measured on the binary of v2.0.19: two maps that hold
    // the same entries are not the same map, an instance is not the class
    // of it, and an object is never equal to a value that is not an
    // object -- not even to a text that carries the name of its class.
    //
    // This is a rule of v2: the v1 dialect compares the objects by what
    // they hold, and it bypasses this place.
    if let (Value::Object(one), Value::Object(other)) = (left, right) {
        return SharedCell::ptr_eq(one, other);
    }
    if matches!(left, Value::Object(_)) || matches!(right, Value::Object(_)) {
        return false;
    }

    // Measured on the binary of v2.0.19: two texts are compared
    // as texts -- the "10" and the "10.0" are not the same text -- and a text
    // is compared with a number as a number when the text holds one, the hex
    // of the `0x` prefix included: `513 = "0x201"` and `"0x10" = 16` are one.
    // A text that holds no number is compared with the text of the number:
    // `"" = 0` and `"abc" = 0` are zero.
    match (left, right) {
        (Value::Text(one), Value::Text(other)) => {
            return the_same_text(one, other, method);
        }
        (Value::Text(text), Value::Int(number)) | (Value::Int(number), Value::Text(text)) => {
            let trimmed = text.trim();
            if let Ok(whole) = trimmed.parse::<i128>() {
                return whole == *number as i128;
            }
            if let Some(digits) = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return match u128::from_str_radix(digits, 16) {
                    Ok(mag) => *number >= 0 && mag == *number as u128,
                    Err(_) => false,
                };
            }
            return match the_number_of_a_text(text) {
                Some(number_of_the_text) => number_of_the_text == *number as f64,
                None => the_same_text(text, &number.to_string(), method),
            };
        }
        (Value::Text(text), Value::Float(number)) | (Value::Float(number), Value::Text(text)) => {
            return match the_number_of_a_text(text) {
                Some(number_of_the_text) => number_of_the_text == *number,
                None => the_same_text(text, &Value::Float(*number).to_text(), method),
            };
        }
        _ => {}
    }
    if let (Some(a), Some(b)) = (left.to_number(), right.to_number()) {
        return a == b;
    }
    the_same_text(&left.to_text(), &right.to_text(), method)
}

/// Whether the failure is the one of a member that is not there at all.
///
/// The read of a property that has no value is a failure of a different kind,
/// and `IsSet` does not answer it: measured on the test suite of KeySharp (the
/// corpus script `op-null-assign.ahk`), `IsSet(holder.Present.Missing)` answers
/// zero and `IsSet(holder?.Prop)` is an `UnsetError`.
pub(super) fn the_member_is_missing(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
            if matches!(
                crate::classes::error::the_class_of(&error.message),
                "PropertyError" | "MethodError" | "UnsetItemError"
            )
    )
}

/// Whether the failure is the one of an item that holds no value.
pub(super) fn the_item_has_no_value(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
            if crate::classes::error::the_class_of(&error.message) == "UnsetItemError"
    )
}

/// Whether the failure is the one of a member that is not there.
///
/// Measured on the test suite of KeySharp (the corpus script
/// `op-null-assign.ahk`) and on the notes of v2.1-alpha: `IsSet` of a member
/// that is not there asks whether it has a value and answers zero -- the
/// member of an object that does not have it, the member of the absent value,
/// and the item that is not there are all of them a "no" -- while a failure of
/// the expression that holds the member is the failure.
pub(super) fn the_member_is_not_there(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
            if matches!(
                crate::classes::error::the_class_of(&error.message),
                "PropertyError" | "UnsetError" | "UnsetItemError" | "MemberError"
            )
                // The value of a call that answered no value is not a member
                // that is not there: the mark of the chain tolerates the one
                // access it follows, and a call that answers no value inside
                // the function it follows is the failure.
                && !the_failure_is_the_value_that_was_not_returned(failure)
    )
}

/// Whether the failure is the one of a call whose answer was read when the
/// call answered no value.
///
/// Measured on the binary of v2.1-alpha.39: this failure is the failure of
/// the read, and no mechanism of the absent value tolerates it. `IsSet(G())`
/// and `G() ?? 1` are the `UnsetError` "No value was returned." for a
/// function `G` that answers the value of `F()`; only the answer of the call
/// that the mechanism reads itself is the one it tolerates.
pub(crate) fn the_failure_is_the_value_that_was_not_returned(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
            if error.message == "No value was returned."
    )
}

/// Whether the failure is the one of a name that has no value.
///
/// The class of the failure is the one of the dialect: the read of a variable
/// that has not been assigned a value is an `UnsetError`, and the two
/// mechanisms of the v2.1 that ask about the absent value are about exactly
/// that failure.
pub(crate) fn the_failure_is_an_unset_variable(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
            if crate::classes::error::the_class_of(&error.message) == "UnsetError"
                // The value of a call that answered no value is not the
                // absent value of a name: the mechanisms that tolerate the
                // latter do not tolerate the former.
                && !the_failure_is_the_value_that_was_not_returned(failure)
    )
}

/// The internal message of a built name whose marked piece has no value.
///
/// The access that follows such a name is skipped, and the default property
/// of the object is never asked for a name that the script could not build
/// (alpha.34, `a.%b?% ?? c`). The message never reaches a script: every read
/// and write that can carry a marked piece turns it into the absent value.
pub(super) const THE_SKIPPED_DYNAMIC_NAME: &str = "\u{0}the dynamic name has no value";

/// Whether the failure says that a piece of a built name carried no value.
pub(super) fn the_failure_skips_the_dynamic_name(failure: &RuntimeFailure) -> bool {
    matches!(
        failure,
        RuntimeFailure::Error(error) if error.message == THE_SKIPPED_DYNAMIC_NAME
    )
}

/// The message of a failure, the way the report carries it.
pub(crate) fn the_message_of(failure: &RuntimeFailure) -> String {
    match failure {
        RuntimeFailure::Error(error) => error.message.clone(),
        RuntimeFailure::Detailed(error, _) => error.message.clone(),
        RuntimeFailure::Fatal(error) => error.message.clone(),
        RuntimeFailure::Thrown(value, _) => thrown_message(value),
        RuntimeFailure::Timeout(timeout) => timeout.to_string(),
        RuntimeFailure::Flow(_) => "the script left a block in the middle of it.".to_string(),
    }
}

/// The number of a property of an object, when it has one.
pub(super) fn number_of(properties: &BTreeMap<String, Property>, name: &str) -> i64 {
    properties
        .get(name)
        .map(|property| property.value.to_number().unwrap_or(0.0) as i64)
        .unwrap_or(0)
}

/// The key of a static declaration: the line it is on and the name it
/// declares.
///
/// The value of a static declaration runs once, and the key is what tells
/// the tree that it ran.
pub(super) fn the_key_of_a_declaration(line: u32, name: &str) -> String {
    format!("{}:{}", line, the_key_of(name))
}

/// The key of a variable, as the tree keeps it.
///
/// The dialect does not know the case of the names: `x` and `X` are the
/// same variable. The names of the functions were in lower case already;
/// the variables are like them now.
///
/// A name that is already lower case is borrowed and not copied: the
/// read and the write of a variable are the hot path of a loop, and a
/// name like `x` does not pay for a copy of itself on every turn.
pub(super) fn the_key_of(name: &str) -> String {
    name.to_lowercase()
}

/// The key of a variable, borrowed when it is already lower case.
///
/// The read and the write of a variable are the hot path of a loop: a
/// name like `x` is its own key, and it is borrowed and not copied. A
/// name that carries a capital is lowered into a key of its own.
/// A lower-cased lookup key that avoids heap allocation for ASCII identifiers
/// up to 64 bytes (which covers virtually every variable and built-in name).
pub(crate) enum LowerKey<'a> {
    Borrowed(&'a str),
    Inline { buf: [u8; 64], len: u8 },
    Owned(String),
}

impl LowerKey<'_> {
    #[inline]
    pub(super) fn into_owned(self) -> String {
        match self {
            LowerKey::Borrowed(s) => s.to_string(),
            LowerKey::Inline { buf, len } => {
                // SAFETY: all bytes copied from an ASCII `&str` and lowercased as ASCII.
                unsafe { core::str::from_utf8_unchecked(&buf[..len as usize]) }.to_string()
            }
            LowerKey::Owned(s) => s,
        }
    }
}

impl core::ops::Deref for LowerKey<'_> {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        match self {
            LowerKey::Borrowed(s) => s,
            LowerKey::Inline { buf, len } => {
                // SAFETY: all bytes copied from an ASCII `&str` and lowercased as ASCII.
                unsafe { core::str::from_utf8_unchecked(&buf[..*len as usize]) }
            }
            LowerKey::Owned(s) => s.as_str(),
        }
    }
}

#[inline]
pub(crate) fn the_borrowed_key(name: &str) -> LowerKey<'_> {
    if name.is_ascii() {
        let bytes = name.as_bytes();
        if !bytes.iter().any(|byte| byte.is_ascii_uppercase()) {
            return LowerKey::Borrowed(name);
        }
        if bytes.len() <= 64 {
            let mut buf = [0u8; 64];
            for (dst, &src) in buf.iter_mut().zip(bytes) {
                *dst = src.to_ascii_lowercase();
            }
            return LowerKey::Inline {
                buf,
                len: bytes.len() as u8,
            };
        }
    }
    LowerKey::Owned(name.to_lowercase())
}

/// The period of a timer, as the trace of it says it.
///
/// The period of a timer in the trace.
///
/// The trace is a contract with the v1: the v1 writes the period of the
/// timer as it is, and the sign of it says nothing there -- the timer
/// that runs once has a period of its own, and a flag of its own.
///
/// Measured on the v1 that is built for the trace: the
/// `WriteTimer` of the v1 writes the period of the timer (`timer.mPeriod`)
/// and the sign of it is never negative.
pub(super) fn the_period_in_the_trace(period: u64, once: bool) -> i64 {
    let _ = once;
    period.min(i64::MAX as u64) as i64
}

/// The configured period of a timer, the way the `Period` of the `Timer`
/// of KeySharp v0.0.0.19 reads it: positive to repeat, negative to run
/// once.
pub(super) fn the_configured_period(period: u64, once: bool) -> i64 {
    let period = period.min(i64::MAX as u64) as i64;
    if once {
        -period
    } else {
        period
    }
}

/// Whether the runtime owns the variable of this name.
///
/// The built-in variables that the runtime writes where it runs -- the
/// line of the statement, the index of the loop -- are not variables of
/// the script, and they change on every statement: the trace of the
/// globals does not carry them.
///
/// The name of the table of the globals is the lower case of the name of
/// the script, and the built-in variables are the ones that begin with
pub(super) fn the_runtime_owns_the_variable(name: &str) -> bool {
    match name.strip_prefix("a_") {
        Some(rest) => crate::variables::THE_RUNTIME_OWNS.contains(&rest),
        None => false,
    }
}

/// Whether the run of the script failed.
///
/// The run that ended with a jump -- a `break`, a `continue` or a
/// `return` -- did not fail: the script ended the way it asked. Every
/// other ending is a failure, and a run that failed does not stay alive.
pub(super) fn the_run_failed(outcome: &Result<(), RuntimeFailure>) -> bool {
    match outcome {
        Ok(()) => false,
        Err(RuntimeFailure::Flow(Flow::Break(_)))
        | Err(RuntimeFailure::Flow(Flow::Continue(_)))
        | Err(RuntimeFailure::Flow(Flow::Return(_))) => false,
        Err(_) => true,
    }
}

/// The message of a value that was thrown and that nobody caught.
///
/// A text is the message of the exception, the way v2 shows it, and
/// anything else is the message of an exception without a name.
pub(super) fn thrown_message(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("Unhandled exception.\n     Specifically: {text}"),
        // Measured on the binary of v2.0.19: the dialog of an
        // uncaught error shows the message of the error -- `throw
        // Error("boom")` shows "boom" -- and the report of the runner carries
        // the same text, so a tool that reads it learns what the script threw
        // instead of a generic line.
        Value::Object(object) => {
            let borrowed = object.borrow();
            if (crate::classes::error::is_a_class(&borrowed.class)
                || crate::classes::error::is_a_ks_class(&borrowed.class))
                && let Some(Value::Text(message)) = borrowed.value_of("message")
                    && !message.is_empty() {
                        return message.into_string();
                    }
            "Unhandled exception.".to_string()
        }
        _ => "Unhandled exception.".to_string(),
    }
}

/// The place of the label in a block, when the block holds it.
///
/// The names of the labels do not know their case, the way the names of the
/// variables do not.
pub(super) fn the_place_of_the_label(statements: &[Node], name: &str) -> Option<usize> {
    statements.iter().position(|statement| match statement {
        Node::Label { name: label, .. } => label.eq_ignore_ascii_case(name),
        _ => false,
    })
}

/// Collect the statements of a v1 subroutine starting at `place`, allowing
/// stacked/fallthrough labels until top-level `Return`.
pub(super) fn the_body_of_a_label(statements: &[Node], place: usize) -> Vec<Node> {
    let mut body = Vec::new();
    for statement in statements.iter().skip(place + 1) {
        if matches!(statement, Node::Label { .. }) {
            continue;
        }
        if matches!(statement, Node::Return { .. }) {
            body.push(statement.clone());
            break;
        }
        body.push(statement.clone());
    }
    body
}

/// Finds a v1 subroutine label at top level or nested inside compound blocks
/// (`try`/`if`/`switch`/`while`/`loop`/`for`) without crossing into unrelated
/// function definitions.
///
/// Measured on AutoHotkey v1.1.37.02: `Gosub, SubA` inside a `try { ... SubA: ... }`
/// block resolves and executes `SubA` until `return`.
pub(super) fn the_body_of_a_label_in(statements: &[Node], name: &str) -> Option<Vec<Node>> {
    if let Some(place) = the_place_of_the_label(statements, name) {
        return Some(the_body_of_a_label(statements, place));
    }
    for statement in statements {
        let found = match statement {
            Node::Try(node) => the_body_of_a_label_in(&node.body, name)
                .or_else(|| {
                    node.catches
                        .iter()
                        .find_map(|c| the_body_of_a_label_in(&c.body, name))
                })
                .or_else(|| the_body_of_a_label_in(&node.otherwise, name))
                .or_else(|| the_body_of_a_label_in(&node.finally, name)),
            Node::If {
                branches,
                otherwise,
                ..
            } => branches
                .iter()
                .find_map(|b| the_body_of_a_label_in(&b.body, name))
                .or_else(|| the_body_of_a_label_in(otherwise, name)),
            Node::Switch { cases, .. } => cases
                .iter()
                .find_map(|c| the_body_of_a_label_in(&c.body, name)),
            Node::While(node) => the_body_of_a_label_in(&node.body, name).or_else(|| {
                node.otherwise
                    .as_deref()
                    .and_then(|s| the_body_of_a_label_in(s, name))
            }),
            Node::Loop(node) => the_body_of_a_label_in(&node.body, name).or_else(|| {
                node.otherwise
                    .as_deref()
                    .and_then(|s| the_body_of_a_label_in(s, name))
            }),
            Node::For(node) => the_body_of_a_label_in(&node.body, name).or_else(|| {
                node.otherwise
                    .as_deref()
                    .and_then(|s| the_body_of_a_label_in(s, name))
            }),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The name of the window of the script, from the name of the label of the
/// event.
///
/// The label of the event of the v1 is the name of the window and the
/// `GuiSize` of it. The window of the script without a name is the window
/// number one, and the label of it is the `GuiSize` of it.
///
/// Measured on the binary of v1.1.37.02: the `A_Gui` of the label
/// `PVwinGuiSize` of the window `PVwin` is `PVwin`, and the `A_Gui` of the
/// label `GuiSize` of the window of the script without a name is `1`.
pub(super) fn the_name_of_the_gui(label: &str) -> String {
    const THE_SUFFIX: &str = "GuiSize";
    if label.len() > THE_SUFFIX.len()
        && label[label.len() - THE_SUFFIX.len()..].eq_ignore_ascii_case(THE_SUFFIX)
    {
        return label[..label.len() - THE_SUFFIX.len()].to_string();
    }
    "1".to_string()
}

/// The built-in variables of the event of the window of the script.
///
/// The v1 gives them to the thread that the event launches, and a function
/// of the script reads them there: the scope of a function of the v1 is its
/// own, and the built-in variables of the event are the ones that the
/// machine owns.
///
/// Measured on the binary of v1.1.37.02: the function `PVwinGuiSize` of a
/// window that is resized reads `A_GuiWidth` and `A_GuiHeight` with the
/// size of the client area of the window, and `A_Gui` with the name of it.
pub(super) const THE_BUILT_INS_OF_THE_EVENT: &[&str] = &[
    "a_guiwidth",
    "a_guiheight",
    "a_gui",
    "a_guicontrol",
    "a_guievent",
    "a_guicontrolevent",
    "a_guix",
    "a_guiy",
    "a_thismenu",
    "a_thismenuitem",
    "a_thismenuitempos",
    "a_eventinfo",
];

/// The labels of a scope, the way the script wrote them.
///
/// The labels of a function are the ones of its body, and the body of a
/// function that is written inside another one belongs to the function it
/// is written in.
pub(super) fn the_labels_of(body: &[Node]) -> Vec<String> {
    let mut labels = Vec::new();
    collect_the_labels(body, &mut labels);
    labels
}

pub(super) fn copy_u16_window(block: &[u16], at: usize, end: usize, dst: &mut [u8]) -> usize {
    if at >= end || dst.is_empty() {
        return 0;
    }
    let mut written = 0usize;
    let mut byte_pos = at;
    while byte_pos < end && written < dst.len() {
        let unit = block[byte_pos / 2].to_le_bytes();
        dst[written] = unit[byte_pos & 1];
        written += 1;
        byte_pos += 1;
    }
    written
}

pub(super) fn slice_u16_window(block: &[u16], at: usize, end: usize) -> Vec<u8> {
    if at >= end {
        return Vec::new();
    }
    let first_unit = at / 2;
    let last_unit = end.div_ceil(2).min(block.len());
    let mut bytes = Vec::with_capacity((last_unit - first_unit) * 2);
    for unit in &block[first_unit..last_unit] {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let skip = at - first_unit * 2;
    let take = (end - at).min(bytes.len().saturating_sub(skip));
    bytes[skip..skip + take].to_vec()
}

pub(super) fn cstr_prefix_len(slice: &[u8], unit_size: usize, max_bytes: usize) -> usize {
    let limit = max_bytes.min(slice.len());
    match unit_size {
        0 | 1 => slice[..limit]
            .iter()
            .position(|&b| b == 0)
            .map(|p| (p + 1).min(limit))
            .unwrap_or(limit),
        2 => {
            let mut i = 0;
            while i + 1 < limit {
                if slice[i] == 0 && slice[i + 1] == 0 {
                    return i + 2;
                }
                i += 2;
            }
            limit
        }
        4 => {
            let mut i = 0;
            while i + 3 < limit {
                if slice[i..i + 4] == [0, 0, 0, 0] {
                    return i + 4;
                }
                i += 4;
            }
            limit
        }
        _ => limit,
    }
}

/// The labels of the script, the ones of the functions too.
///
/// The scope of a label of the v1 is the scope it is written in, and a
/// label that is written inside a function is not in the scope of the
/// script. The callback of an item of a menu is a label of the script, and
/// the v1 accepts a label that is written inside a function.
pub(super) fn the_labels_of_the_script(body: &[Node]) -> Vec<String> {
    let mut labels = the_labels_of(body);
    for statement in body {
        match statement {
            Node::FunctionDef(fd) => labels.extend(the_labels_of(&fd.body)),
            Node::ClassDef(cd) => {
                for method in &cd.methods {
                    labels.extend(the_labels_of(&method.body));
                }
            }
            _ => {}
        }
    }
    labels
}

/// The names that the parameters of a function take.
///
/// The names of the v1 do not know their case.
pub(super) fn the_names_of_the_parameters(parameters: &[Parameter]) -> BTreeSet<String> {
    parameters
        .iter()
        .map(|parameter| parameter.name.to_lowercase())
        .collect()
}

/// Whether the body of a function is in the force-local mode.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode
/// is the bare `local` of the first line of the body, and a super-global of
/// the script is not reachable in it -- the `f() { local  gv := 42 }`
/// leaves the global of `gv` at its value.
pub(super) fn the_body_is_in_the_force_local_mode(body: &[Node]) -> bool {
    matches!(
        body.first(),
        Some(Node::Declare {
            scope: DeclareKind::Local,
            names,
            ..
        }) if names.is_empty()
    )
}

/// The names that the `global` declarations outside of any function
/// declare.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Global gv := 1` of the top level of a script declares `gv` for every
/// function of the script, and the `gv := 42` of a function writes that
/// global. A name that the top level of the script only *writes* -- the
/// `gv := 1` without the declaration -- is not one of them: the function
/// that writes it writes a local of its own.
///
/// The walk does not go into the body of a function, of a method or of a
/// hotkey: a `global` declaration there is the declaration of that
/// function and not the declaration of the script.
pub(super) fn the_super_globals_of_the_script(statements: &[Node]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    the_super_globals_of_a_level(statements, &mut names);
    names
}

/// The names that the `global` declarations of a level of the script
/// declare.
pub(super) fn the_super_globals_of_a_level(statements: &[Node], names: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            Node::Declare {
                scope: DeclareKind::Global,
                names: declared,
                ..
            } => {
                for declared in declared {
                    names.insert(declared.name.to_lowercase());
                }
            }
            Node::Block { body, .. } => the_super_globals_of_a_level(body, names),
            Node::LegacyIf(li) => {
                the_super_globals_of_a_level(&li.body, names);
                the_super_globals_of_a_level(&li.otherwise, names);
            }
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    the_super_globals_of_a_level(&branch.body, names);
                }
                the_super_globals_of_a_level(otherwise, names);
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    the_super_globals_of_a_level(&case.body, names);
                }
            }
            Node::While(w) => {
                the_super_globals_of_a_level(&w.body, names);
                if let Some(otherwise) = &w.otherwise {
                    the_super_globals_of_a_level(otherwise, names);
                }
            }
            Node::Loop(l) => {
                the_super_globals_of_a_level(&l.body, names);
                if let Some(otherwise) = &l.otherwise {
                    the_super_globals_of_a_level(otherwise, names);
                }
            }
            Node::For(f) => {
                the_super_globals_of_a_level(&f.body, names);
                if let Some(otherwise) = &f.otherwise {
                    the_super_globals_of_a_level(otherwise, names);
                }
            }
            Node::Try(t) => {
                the_super_globals_of_a_level(&t.body, names);
                for catch in &t.catches {
                    the_super_globals_of_a_level(&catch.body, names);
                }
                the_super_globals_of_a_level(&t.otherwise, names);
                the_super_globals_of_a_level(&t.finally, names);
            }
            _ => {}
        }
    }
}

/// The labels of the blocks of a body.
pub(super) fn collect_the_labels(body: &[Node], labels: &mut Vec<String>) {
    for statement in body {
        match statement {
            Node::Label { name, .. } => labels.push(name.clone()),
            // The body of a hotkey of the v1 is of the scope that carries
            // it: the hotkey is not a block, and a jump may leave it.
            Node::HotkeyDefinition { body, .. } => collect_the_labels(body, labels),
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                for branch in branches {
                    collect_the_labels(&branch.body, labels);
                }
                collect_the_labels(otherwise, labels);
            }
            Node::Switch { cases, .. } => {
                for case in cases {
                    collect_the_labels(&case.body, labels);
                }
            }
            Node::Block { body, .. } => collect_the_labels(body, labels),
            Node::While(w) => collect_the_labels(&w.body, labels),
            Node::Loop(l) => collect_the_labels(&l.body, labels),
            Node::For(f) => collect_the_labels(&f.body, labels),
            Node::LegacyIf(li) => {
                collect_the_labels(&li.body, labels);
                collect_the_labels(&li.otherwise, labels);
            }
            Node::Try(t) => {
                collect_the_labels(&t.body, labels);
                for catch in &t.catches {
                    collect_the_labels(&catch.body, labels);
                }
                collect_the_labels(&t.otherwise, labels);
                collect_the_labels(&t.finally, labels);
            }
            _ => {}
        }
    }
}

/// The built-in of this name, in the dialect that runs.
///
/// The name is matched the way AutoHotkey matches it: without regard
/// to the case.
/// O(1) built-in lookup cache keyed by the static dialect slice pointer.
#[cfg(feature = "std")]
pub(super) struct BuiltinIndex {
    pub(super) any: std::collections::HashMap<
        String,
        &'static crate::builtins::Builtin,
        crate::fast_hash::FastHasherBuilder,
    >,
    pub(super) by_kind: std::collections::HashMap<
        (String, u8),
        &'static crate::builtins::Builtin,
        crate::fast_hash::FastHasherBuilder,
    >,
}


pub(crate) enum RuntimeFailure {
    Error(RuntimeError),
    /// A failure with the detail that v2 carries in the error object.
    ///
    /// `What` names the thing that raised the failure, and `Extra` is
    /// the detail that goes with it.
    Detailed(RuntimeError, Detail),
    /// A failure that no catch takes.
    ///
    /// Measured on the binary of v2.0.19: the failure of a
    /// `Goto` that does not find its label ends the script, and a catch
    /// does not take it.
    Fatal(RuntimeError),
    /// A value that the script threw, and the line of the throw.
    ///
    /// Measured on the binary of v2.0.33: the report of a run that
    /// ends with a value that was thrown names the line of the
    /// `throw` that threw it.
    Thrown(Value, u32),
    Timeout(Timeout),
    Flow(Flow),
}

/// The name of the thing that raised a failure, and the detail that
/// goes with it.
///
/// v2 carries both in the error object: `What` names the thing that
/// raised the failure, and `Extra` is the detail.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Detail {
    /// The name of the thing that raised the failure.
    pub what: String,
    /// The detail of the failure.
    pub extra: String,
}

/// How a call found the function it calls.
///
/// v2 checks the number of the arguments in two places. A call that the
/// script writes is checked when the script loads, and the failure says
/// the name of the function: "Too few parameters passed to function.
/// \n     Specifically: Abs". A call that goes through a value is checked when
/// the call runs, and the failure is the one of the run: "Missing a
/// required parameter." for a function of the script, and "Too few
/// parameters passed to function." for a built-in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Route {
    /// The script wrote the call, and the name of the function is known
    /// when the script loads.
    Written,
    /// The call goes through a value, and the name of the function is
    /// not known when the script loads.
    ThroughValue,
    /// The call went through the `Call` method of a value of a function.
    ///
    /// v2 names that method in the `What` of the failure of the number
    /// of the arguments, and the call of the value itself does not.
    ThroughTheCall,
}

impl From<RuntimeError> for RuntimeFailure {
    fn from(error: RuntimeError) -> Self {
        RuntimeFailure::Error(error)
    }
}

impl From<Timeout> for RuntimeFailure {
    fn from(timeout: Timeout) -> Self {
        RuntimeFailure::Timeout(timeout)
    }
}

impl From<Flow> for RuntimeFailure {
    fn from(flow: Flow) -> Self {
        RuntimeFailure::Flow(flow)
    }
}

impl From<String> for RuntimeFailure {
    fn from(message: String) -> Self {
        RuntimeFailure::Error(RuntimeError { message, line: 0 })
    }
}
/// The variables of the loops, the ones that the runtime writes where it
/// runs.
///
/// Measured on the binary of v2.0.19: they are there
/// before the first loop runs, and the index is zero and the others are
/// empty.
///
/// The index that the `MinIndex()` and the `MaxIndex()` of the v1 answer.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: an array
/// that has no value at all -- and an object that is not an array -- answers
/// the empty text for the two of them.
/// The name of the field that holds the capacity of a plain object of the
/// v1: the space allocated for its fields.
pub(super) const THE_CAPACITY_OF_THE_V1_OBJECT: &str = "\u{1}v1_cap";

/// The name of a property of a plain object of the v1 under an integer key.
pub(super) fn the_v1_int_key_name(number: i64) -> String {
    format!("\u{2}int:{number}")
}

/// The name of a property of an object of the v1 under an object-identity key
/// (`SYM_OBJECT`, measured on AutoHotkey v1.1.37.02).
pub(super) fn the_v1_obj_key_name(ptr: i64) -> String {
    format!("\u{2}obj:{ptr}")
}

/// The integer that an argument of a method of the v1 holds, when it is a
/// pure integer (the `TokenIsPureNumeric(...) == PURE_INTEGER` of the v1).
pub(super) fn the_v1_argument_is_a_pure_integer(value: &Value) -> Option<i64> {
    match value {
        Value::Int(number) => Some(*number),
        Value::Text(text) => {
            let trimmed = text.trim();
            match crate::v1::the_number_of_a_text(trimmed) {
                Some(Value::Int(number)) => Some(number),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Puts a property of a plain object of the v1 under an integer key.
pub(crate) fn put_a_v1_int_field(object: &mut Object, key: i64, value: Value) {
    object.properties.insert(
        the_v1_int_key_name(key),
        Property {
            name: key.to_string(),
            value,
            enumerable: true,
            sequence: THE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
        },
    );
}

/// Puts a property of an object of the v1 under an object-identity key (`\u{2}obj:{ptr}`).
pub(crate) fn put_a_v1_obj_field(object: &mut Object, ptr: i64, value: Value) {
    let key = the_v1_obj_key_name(ptr);
    object.properties.insert(
        key.clone(),
        Property {
            name: key,
            value,
            enumerable: true,
            sequence: THE_WRITES.fetch_add(1, core::sync::atomic::Ordering::Relaxed),
        },
    );
}

/// The number of the fields of a plain object of the v1: the properties the
/// script gave it, and not the names that the runtime owns.
pub(super) fn the_count_of_the_v1_fields(object: &Object) -> i64 {
    object
        .properties
        .keys()
        .filter(|name| {
            let name = name.as_str();
            name != BASE
                && name != CLASS_NAME
                && name != "prototype"
                && name != "array state"
                && !name.starts_with('\u{1}')
        })
        .count() as i64
}

/// The capacity that the fields of a plain object of the v1 grow to, as
/// `Object::Expand` of `script_object.h` grows them: the first four, and
/// then twice the last one for every field over the capacity.
pub(super) fn the_growth_of_the_v1_capacity(count: i64) -> i64 {
    if count <= 0 {
        return 0;
    }
    let mut capacity = 4i64;
    while capacity < count {
        capacity *= 2;
    }
    capacity
}

/// Notes that a field was added to a plain object of the v1, and grows the
/// capacity when the object was full.
pub(super) fn note_the_insert_of_a_v1_field(object: &SharedCell<Object>, count_before: i64) {
    let mut borrowed = object.borrow_mut();
    let mut capacity = match borrowed.value_of(THE_CAPACITY_OF_THE_V1_OBJECT) {
        Some(value) => value.to_number().unwrap_or(0.0) as i64,
        None => the_growth_of_the_v1_capacity(count_before),
    };
    if count_before >= capacity {
        capacity = if capacity == 0 { 4 } else { capacity * 2 };
        put(
            &mut borrowed.properties,
            THE_CAPACITY_OF_THE_V1_OBJECT,
            Value::Int(capacity),
        );
    }
}

/// The capacity of the fields of a plain object of the v1.
pub(super) fn the_capacity_of_the_v1_fields(object: &Object) -> i64 {
    match object.value_of(THE_CAPACITY_OF_THE_V1_OBJECT) {
        Some(value) => value.to_number().unwrap_or(0.0) as i64,
        None => the_growth_of_the_v1_capacity(the_count_of_the_v1_fields(object)),
    }
}

/// Writes the capacity of the fields of a plain object of the v1.
pub(super) fn set_the_capacity_of_the_v1_fields(object: &SharedCell<Object>, capacity: i64) {
    put(
        &mut object.borrow_mut().properties,
        THE_CAPACITY_OF_THE_V1_OBJECT,
        Value::Int(capacity.max(0)),
    );
}

pub(super) fn the_index_of_the_v1(index: Option<i64>) -> Value {
    match index {
        Some(index) => Value::Int(index),
        None => Value::Text("".into()),
    }
}

/// The key of a `HasKey` of the v1, and the kind that it was written with.
///
/// The number of the v1 is its text, and the value that the parser gives
/// does not tell the number from the text: the literal of the argument
/// does.
pub(super) enum TheKeyOfTheV1 {
    /// A key that is a number: the index of an array, and the name of a
    /// numeric property of an object.
    Number(i64),
    /// A key that is an object pointer (`SYM_OBJECT`, measured on v1.1.37.02).
    Object(i64),
    /// A key that is a text: the name of a property.
    Text(String),
}

/// The index of a key of the v1, when the key is a number.
///
/// The tree reads the key of the `HasKey` as a text, and the text of a
/// number is the number of it: the key and the text of it are the same key
/// in the tree, and two keys in the v1.
pub(super) fn the_index_of_the_key_of_the_v1(key: &Value) -> Option<i64> {
    match key {
        Value::Int(number) => Some(*number),
        Value::Text(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// The number that a text begins with, when it begins with one.
///
/// The `Critical, 1` of the v1 is the same as the `Critical, On`, and
/// the `Critical, 0` is the same as the `Critical, Off`: the number
/// that the text begins with is the one that counts.
pub(super) fn the_leading_number_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    let mut end = 0;
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let start = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == start {
        return None;
    }
    text[..end].parse::<i64>().ok()
}

/// The first address of a list of images.
///
/// The addresses of the objects are minted from `0x10000`, the ones of the
/// texts from `0x2000_0000`, and the ones of the lists of images from here,
/// so that the three never name the same thing.
pub(super) const IMAGE_LIST_ADDRESS_BASE: i64 = 0x3000_0000;

#[cfg(feature = "std")]
pub(super) fn is_traceable_statement(statement: &Node) -> bool {
    !matches!(
        statement,
        Node::Empty { .. }
            | Node::FunctionDef(..)
            | Node::HotkeyDefinition { .. }
            | Node::Directive { .. }
            | Node::Label { .. }
    ) && statement.line() > 0
}

