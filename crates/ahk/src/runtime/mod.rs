//! Script runtime executing parsed AST nodes against a [`Desktop`] backend.
//!
//! No I/O happens directly here: the host supplies a `Desktop` (`ahk-box` or a test fake).
//! When a desktop lacks a window API (e.g. Wayland without a compositor bridge),
//! `WinActive`/`WinExist` return `unknown` rather than guessing `false`.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::time::Duration;

use core::cell::RefCell;

use crate::ast::{
    AccessBody, AccessDef, AssignOp, BinaryOp, Declarations, DeclareKind, DynamicPiece, LegacyForm,
    LiteralValue, LoopKind, MemberName, MethodDef, Node, ObjectItem, Parameter, PropertyDef,
    UnaryOp,
};
use crate::hotkeys::Condition;

pub use crate::desktop::{Desktop, Files, WindowAnswer};

/// Built-in loop variables pre-initialized before the first loop (v2.0.19).
const THE_LOOP_VARIABLES: &[&str] = &[
    "index",
    "loopfield",
    "loopreadline",
    "loopfilename",
    "loopfileext",
    "loopfilepath",
    "loopfilefullpath",
    "loopfiledir",
    // Empty outside `Loop Files` (v2.0.33 / v2.1-alpha.39).
    "loopfileshortname",
    "loopfileshortpath",
    "loopregname",
    "loopregtype",
    "loopregkey",
    "loopregtimemodified",
    "loopfileattrib",
    "loopfilesize",
    "loopfilesizekb",
    "loopfilesizemb",
    "loopfiletimeaccessed",
    "loopfiletimecreated",
    "loopfiletimemodified",
];

/// `Loop Files` variables saved/restored per loop in v2 (`A_LoopFileLongPath` is v1-only).
const THE_VARIABLES_OF_A_LOOP_OF_THE_FILES: &[&str] = &[
    "A_LoopFileFullPath",
    "A_LoopFileName",
    "A_LoopFileExt",
    "A_LoopFileDir",
    "A_LoopFilePath",
    "A_LoopFileShortName",
    "A_LoopFileShortPath",
    "A_LoopFileSize",
    "A_LoopFileSizeKB",
    "A_LoopFileSizeMB",
    "A_LoopFileTimeCreated",
    "A_LoopFileTimeModified",
    "A_LoopFileTimeAccessed",
    "A_LoopFileAttrib",
];

/// `Loop Files` variables saved/restored per loop in v1 (adds `A_LoopFileLongPath`, v1.1.37.02).
const THE_VARIABLES_OF_A_LOOP_OF_THE_FILES_OF_THE_V1: &[&str] = &[
    "A_LoopFileFullPath",
    "A_LoopFileLongPath",
    "A_LoopFileName",
    "A_LoopFileExt",
    "A_LoopFileDir",
    "A_LoopFilePath",
    "A_LoopFileShortName",
    "A_LoopFileShortPath",
    "A_LoopFileSize",
    "A_LoopFileSizeKB",
    "A_LoopFileSizeMB",
    "A_LoopFileTimeCreated",
    "A_LoopFileTimeModified",
    "A_LoopFileTimeAccessed",
    "A_LoopFileAttrib",
];

/// `Loop Reg` variables in v2 (`A_LoopRegSubKey` is v1-only; v2.0.33 / v2.1-alpha.39).
const THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY: &[&str] = &[
    "A_LoopRegName",
    "A_LoopRegType",
    "A_LoopRegKey",
    "A_LoopRegTimeModified",
];

const THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY_OF_THE_V1: &[&str] = &[
    "A_LoopRegName",
    "A_LoopRegType",
    "A_LoopRegKey",
    "A_LoopRegSubKey",
    "A_LoopRegTimeModified",
];

const THE_VARIABLE_OF_A_LOOP_THAT_PARSES: &[&str] = &["A_LoopField"];
const THE_VARIABLE_OF_A_LOOP_THAT_READS: &[&str] = &["A_LoopReadLine"];

/// Internal unnameable variable holding the current element while expanding a spread arg.
const SPREAD_VARIABLE: &str = "\u{0}spread";

/// Poll slice (ms) between timer checks during waits.
const THE_GAP_OF_A_WAIT: u64 = 5;

pub struct Runtime<'a> {
    desktop: *mut (dyn Desktop + 'a),
    _desktop: core::marker::PhantomData<&'a mut (dyn Desktop + 'a)>,
    clock: ClockSource<'a>,
    dialect: &'static dyn crate::dialect::Dialect,
    /// Preloaded `(name, source)` modules supplied by the host.
    modules: Vec<(String, String)>,
    /// The path of the file of each preloaded module, by the name the
    /// script imported it under (`A_LineFile` of the statements of the
    /// module answers it, measured on v2.1-alpha.40).
    module_paths: BTreeMap<String, String>,
    /// The spans of the file of each module, by the lowercase name of the
    /// module: the lines of the statements of a module are the lines of
    /// its own file, so `A_LineFile` reads them against the file of the
    /// module and not against the file of the script.
    module_line_files: BTreeMap<String, Vec<(u32, u32, String)>>,
    /// The file of the module that defines a class, by the lowercase name
    /// of the class: a method of the class answers the file of the module
    /// for `A_LineFile`, wherever the script calls it from.
    module_class_files: BTreeMap<String, String>,
    /// The source of the file of each module, by the path of the file: the
    /// source of the line that a frame of a module names, which the source
    /// of the script cannot answer.
    module_sources: BTreeMap<String, String>,
    /// The variables a module declares, by their qualified name.
    module_variables: BTreeMap<String, Value>,
    /// The statements at the top of a module file, kept until the first
    /// reference to a name of the module runs them.
    /// The source of the script that is running, for `A_LineNumber` and
    /// `#Include` file spans (`A_LineFile`).
    line_files: Vec<(u32, u32, String)>,
    /// Sorted, compressed `(flat_start, flat_end, orig_start, path)` origin map
    /// translating flattened line numbers back to original `(file, line)` for DBGp.
    line_origins: Vec<(u32, u32, u32, String)>,
    module_nodes: BTreeMap<String, Vec<Node>>,
    module_executed: BTreeSet<String>,
    module_aliases: BTreeMap<String, String>,
    exported_names: BTreeMap<String, Vec<String>>,
    /// Currently executing module name (targets `Export` bindings).
    the_module_being_executed: Option<String>,
    /// Module objects keyed by lowercase name (shared with `A_Modules` in KeySharp).
    module_objects: BTreeMap<String, Value>,
    /// Optional host hook for KeySharp v0.0.0.19 `Module.Import`.
    module_loader: Option<ModuleLoader>,
    /// v2.0 compatibility mode toggled by `#Requires AutoHotkey` in v2.1.
    back_compat_mode: bool,
    disable_fast_loop: bool,
    /// Allows consuming a blank/unset call return (e.g. `IsSet`, `??`, discarded statement)
    /// without raising `UnsetError` (v2.1-alpha.39). Consumed by the immediate child node so
    /// nested calls like `IsSet(G(F()))` still reject `F()`.
    the_no_value_is_tolerated: bool,
    /// Tracks implicit/bare blank return so v2.1 fat-arrow closures propagate unset cleanly.
    last_call_was_blank_return: bool,
    /// Tracks `the_dialect_unset()` origin so v2.1 compat mode coerces to `""` on read.
    last_call_was_compat_unset: bool,
    /// Lines of `#Requires` originating from `#Include` files (skipped in v2.1 mode check).
    included_requirement_lines: BTreeSet<u32>,
    /// `#NoEnv` in v1 disables OS environment lookup for bare percent-refs.
    no_env: bool,
    /// Win32 SEH code (e.g. `0xc0000005`) from the last faulting native/COM call (v2.0.33).
    the_fault: Option<u32>,
    /// Button result of the last v1 `MsgBox` for `IfMsgBox` (v1.1.37.02).
    pub(crate) the_button_of_the_last_msg_box: Option<String>,
    /// Self-answered dialogs recorded in `Report::dialogs`.
    pub(crate) the_boxes_that_answered_themselves: Vec<TheBox>,
    warnings: Vec<crate::warnings::Warning>,
    /// Last unset-read warning, replayed where v1 materializes an operand twice (v1.1.37.02).
    the_warning_of_the_unset_read: Option<(u32, String, crate::warnings::WarningMode)>,
    modes: crate::warnings::TheModes,
    auto_trim: bool,
    integer_format: IntegerFormat,
    integer_format_fast: bool,
    float_format: FloatFormat,
    float_format_fast: bool,
    float_format_name: alloc::string::String,
    case_sense: CaseSense,
    batch_lines: alloc::string::String,
    timeout: Duration,
    variables: BTreeMap<String, Value>,
    /// Names explicitly set to `unset` (shown by v2.1 `ListVars`).
    unset_variable_names: BTreeSet<String>,
    the_blank_of_the_line: TheBlankOfTheLine,
    /// Whether the most recently evaluated node produced a v1 quoted-string or concat (`SYM_STRING`).
    last_eval_was_v1_string: bool,
    /// Per-call sparse argument hole mask so v1 `Func.Call` distinguishes holes from `""`.
    the_holes_of_the_arguments: Vec<bool>,
    /// Active v1 subroutine labels (innermost last) for `Exception.What`.
    the_labels_that_run: Vec<TheLabelThatRuns>,
    pub(crate) hotstring_end_chars: String,
    pub(crate) hotstring_mouse_reset: bool,
    /// Shared primitive/array global table across worker threads.
    #[cfg(feature = "std")]
    shared_globals: Option<crate::desktop::SharedGlobals>,
    /// What the names of the AHK_H posted to this thread and that waits for
    /// a point of interruption: the calls of `ahkPostFunction`, the lines
    /// of an `addScript` or of an `ahkExecuteLine` that does not wait, and
    /// the labels of an `ahkLabel` that does not wait.
    pub(crate) h_posted: RefCell<crate::h::threads::ThePosted>,
    /// Whether this run is a thread of the AHK_H that another script made:
    /// it has no icon of the tray of its own, and its record is not the one
    /// of the main thread.
    a_thread_of_the_ahk_h: bool,
    #[cfg(feature = "std")]
    h_thread: Option<std::sync::Arc<crate::h::threads::live::TheThread>>,
    the_threads_of_the_report: Vec<crate::report::TheThreadOfTheReport>,
    /// Tracked `Gui` objects for dispatching events from `Sleep`/pumps.
    guis: Vec<Value>,
    /// Menus created by `Menu()`, `MenuBar()`, or `A_TrayMenu` for `MenuFromHandle`.
    menus: Vec<Value>,
    /// Stable object -> integer identity map for `ObjPtr` / `ObjFromPtr`.
    pointers: Vec<(Value, i64)>,
    /// Secondary index mapping `SharedCell::identity()` -> slot in `pointers` for O(log N) `ObjPtr`.
    pointer_index: BTreeMap<usize, usize>,
    /// Live `Buffer.Ptr` -> `Buffer` map for `StrGet` / `StrPut` address lookup.
    buffer_addresses: BTreeMap<i64, Value>,
    pub(crate) h_structs: RefCell<crate::h::struct_object::TheState>,
    pub(crate) h_zips: RefCell<crate::h::archive::TheZips>,
    #[cfg_attr(not(feature = "std"), allow(dead_code))]
    pub(crate) h_critical_sections: RefCell<Vec<i64>>,
    /// Cached AHK_H `Struct` buffer mirrors keyed by `SharedCell::identity()`.
    #[allow(clippy::type_complexity)]
    variable_buffers: RefCell<BTreeMap<usize, (SharedCell<Vec<u8>>, Value)>>,
    groups: Vec<crate::desktop::WindowGroup>,
    /// Last group traversed by `GroupActivate` (resets visited list when switching groups, v1.1.37.02).
    the_last_group_used: Option<String>,
    last_window: Option<String>,
    last_window_of_the_v1: Option<String>,
    last_error: i64,
    default_listview_of_the_v1: Option<(String, u64)>,
    default_window_of_the_v1: String,
    default_treeview_of_the_v1: Option<(String, u64)>,
    default_statusbar_of_the_v1: Option<(String, u64)>,
    clipboard_watcher: Option<String>,
    menus_of_the_v1: Vec<crate::v1::menus::TheMenu>,
    /// Pending v1 menu callback executed between statements (new thread semantics).
    the_callback_of_a_menu_that_is_waiting: Option<String>,
    message_handlers: BTreeMap<i64, Vec<Value>>,
    /// The value that answers for a property or an item that an object does
    /// not have, for the whole script: the `#DefineDefaultObjectValue` of
    /// the AHK_H.
    default_of_an_object: Option<Value>,
    /// The same, for the arrays: the `#DefineDefaultArrayValue`.
    default_of_an_array: Option<Value>,
    /// The same, for the maps: the `#DefineDefaultMapValue`.
    default_of_a_map: Option<Value>,
    /// The way the keys of the maps that follow are compared: the
    /// `#MapCaseSense` of the AHK_H.
    case_sense_of_the_maps: Option<crate::classes::map::CaseSense>,
    target_window_error: bool,
    target_control_error: bool,
    use_std_lib: bool,
    /// Function names already probed in PE `LIB` resources (lowercase).
    tried_resource_libs: BTreeSet<String>,
    /// Active AHK_H macro parameter overlays (innermost last).
    macro_overlays: Vec<ScopeTable>,
    /// Active AHK_H macro frames `(depth, declarations)` for global-vs-caller reads.
    macro_reads: Vec<(usize, Rc<Declarations>)>,
    macro_reads_of_the_caller: Vec<(usize, String)>,
    message_handlers_of_a_window: BTreeMap<(i64, i64), Vec<Value>>,
    legacy_message_handlers: BTreeMap<i64, String>,
    /// `IL_Create` image lists `(handle, image_ids)`.
    image_lists: Vec<(i64, Vec<i64>)>,
    image_list_addresses: i64,
    icon_of_the_script: Option<(String, i64)>,
    /// Reused scratch buffer for `NumPut` type/value pairs.
    pub(crate) scratch_numbers: Vec<(crate::dll::NativeType, Value)>,
    /// `(gui_handle, gui_object, control_object)` kept outside property tables to avoid JSON cycles.
    pub(crate) gui_controls: Vec<(u64, Value, Value)>,
    splash_of_the_script: Option<u64>,
    pub(crate) menu_use_error_level: bool,
    tray_menu: Option<Value>,
    initial_working_dir: Option<String>,
    scopes: Vec<ScopeTable>,
    scope_pool: Vec<ScopeTable>,
    /// True once any class or object defines `__Delete`, avoiding ref-count
    /// destructor checks on hot paths for scripts without destructors.
    has_destructors: bool,
    /// Pointer addresses of objects currently executing `__Delete` to prevent
    /// re-entrant destruction loops.
    deleting_objects: Vec<usize>,
    /// Whether the most recently completed function/method executed an explicit
    /// `return <expr>` (needed by v1 meta-function chain propagation).
    last_call_returned_value: bool,
    /// Return value from the most recent v1 `__Set` meta-function call when it
    /// returned explicitly, overriding the assigned value of `(o.k := v)`.
    v1_set_return: Option<Value>,
    /// Current scope label lists (innermost last) for case-insensitive `IsLabel`.
    label_scopes: Vec<Rc<Vec<String>>>,
    script_labels_cache: RefCell<Option<BTreeSet<String>>>,
    /// True inside a v1 hotkey body so `return` exits the hotkey thread instead of the script.
    in_the_body_of_a_hotkey: bool,
    /// Re-entrancy guard for the event pump between statements.
    in_the_pump: bool,
    /// Ensures v1 hotkey labels resolve in script scope rather than the interrupted function.
    a_hotkey_is_being_dispatched: bool,
    /// Blocks interruptions while `Critical` is active.
    critical: bool,
    /// Events deferred while `critical` is set.
    the_events_that_wait: Vec<String>,
    /// Deferred jump requested from inside the pump (applied by the statement loop).
    the_jump_the_pump_asked_for: Option<RuntimeFailure>,
    declarations: Vec<Rc<Declarations>>,
    /// Top-level `global` declarations visible in functions unless shadowed (v1.1.37.02).
    super_globals: BTreeSet<String>,
    /// Excludes super-globals when resolving dynamic `%name%` / `pPen%4%` names (v1.1.37.02).
    the_name_is_built: bool,
    /// Statement verb reported in `Exception.What` for AHK_H `DynaCall` errors (`script.cpp:18640`).
    the_action_of_the_line: &'static str,
    /// Marks a `DynaCall` invalid-method error so v1 condition evaluation propagates it.
    the_refusal_of_a_native_name: bool,
    /// Per-function static variable storage (shared across recursive frames, v2.0.19).
    statics: BTreeMap<Text, BTreeMap<String, Value>>,
    /// Static declarations whose initializer has already executed (run once on first reach, v2.0.19).
    statics_run: BTreeMap<Text, BTreeSet<String>>,
    /// Compiled regex cache keyed by `(pattern, legacy_mode)`.
    regexes: RefCell<Vec<(String, bool, Rc<crate::regex::Regex>)>>,
    callout_extra: Option<String>,
    /// Defining class stack for resolving `super`.
    current_classes: Vec<Text>,
    frames: Vec<Frame>,
    /// Active `Loop Read` target files (innermost last) for bare `FileAppend`.
    loop_output_files: Vec<String>,
    /// Set during `Loop Files` so short-name variables error if unsupported by the desktop.
    the_short_names_of_the_files_are_refused: bool,
    source: Vec<String>,
    script_path: Option<String>,
    is_compiled: bool,
    /// Command-line args (`A_Args`, or v1 `%0%`/`%1%`...).
    script_args: Vec<String>,
    /// Per-thread state stack (bottom = main thread; restored on interrupt exit, v2.0.33).
    thread_frames: Vec<ThreadFrame>,
    interrupt_last_ms: u64,
    interrupt_lines: u64,
    the_window_of_the_interruption_is_open: bool,
    /// Global interrupt window for newly spawned v2 threads (default 17ms / 1000 lines, `script.cpp:344`).
    the_window_of_the_interruption_ms: i64,
    the_window_of_the_interruption_lines: i64,
    current_line: Option<u32>,
    /// Cached `A_Index` avoiding `BTreeMap` lookups on hot loops.
    current_a_index: Option<Value>,
    /// Disables the direct fast `NumGet` path when shadowed by user code.
    numget_shadowed: bool,
    /// Enables AHK_H `Alias` indirection only after an alias is created.
    an_alias_was_made: bool,
    com_events_connected: bool,
    timeout_check_due: bool,
    /// Cached `AHK_SLOW` diagnostic threshold (0 when unset).
    slow_threshold: u64,
    auto_execute_line: u32,
    functions: BTreeMap<String, Rc<Function>>,
    closures: usize,
    classes: BTreeMap<String, Class>,
    /// Canonical singleton class objects for the run.
    class_values: RefCell<BTreeMap<String, Value>>,
    /// Canonical singleton `Func` objects so custom properties persist across lookups.
    func_values: RefCell<BTreeMap<String, Value>>,
    initialised: RefCell<BTreeSet<String>>,
    /// Ring buffer retaining the most recent trace steps.
    steps: Vec<RecordedStep>,
    steps_head: usize,
    slow_steps: Vec<Step>,
    details_formatted: usize,
    output: Vec<String>,
    /// The text that the script wrote to the console of the machine.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the console of the
    /// official is a text, and the report of the tree is a list of lines:
    /// the lines of the console are the lines of that text.
    console: String,
    stderr_console: String,
    notes: Vec<String>,
    started_ms: u64,
    steps_taken: usize,
    /// The calls that are running right now.
    depth: usize,
    /// Where the stack was when the runtime was made.
    stack_base: usize,
    /// How much stack the run may use.
    stack_budget: usize,
    /// The timers the script set.
    timers: Vec<Timer>,
    /// Stack of currently executing timer identities `(name, function)` for `SetTimer(, 0)`.
    active_timers: Vec<(String, Option<Value>)>,
    /// The callbacks the script posted to the thread.
    ///
    /// The `Post` of a thread puts a callback here, and the runtime runs
    /// it between the statements of the script, the way it runs the
    /// timers. The `Send` runs the callback at once and does not use the
    /// queue.
    posted_callbacks: Vec<Callback>,
    /// The statements of the script, kept so a callback of the v1 that
    /// names a label can run the body of it.
    the_statements_of_the_script: Rc<Vec<Node>>,
    /// The hotkeys the script set.
    ///
    /// The runtime owns the function that a hotkey runs; the desktop owns
    /// the watching of the keyboard, and says which hotkey was pressed.
    hotkeys: Vec<crate::hotkeys::Hotkey>,
    /// The code the script asked to stop with.
    exit_requested: Option<i32>,
    /// The functions to call when the script ends.
    ///
    /// The script asks for them with `OnExit`, and the runtime calls them
    /// when the script ends, whatever the reason the script ended.
    exit_callbacks: Vec<Callback>,
    /// The reason of the exit another script requested with `Script.Exit`.
    ///
    /// The `Close` of KeySharp: the exit functions of the script read it
    /// as the reason, the way they read the reason of any other end.
    the_exit_reason_of_the_request: Option<String>,
    /// The callbacks of the `Script.OnMessage` of the ks dialect, in the
    /// order they answer a message: the first nonempty reply wins.
    script_message_callbacks: Vec<Callback>,
    /// The tasks of the `Script.Post` and the `Script.Exit` of the ks
    /// dialect: the work that settles while the script pumps its events.
    script_tasks: Vec<ScriptTask>,
    /// The number the next script task takes.
    next_script_task: u64,
    /// The identity of this run for the messaging of the scripts: the PID
    /// and the start ticks of the process, and the full path of the script.
    own_script_pid: u32,
    own_script_ticks: i64,
    /// The functions to call when a failure is not caught.
    ///
    /// The script asks for them with `OnError`.
    error_callbacks: Vec<Callback>,
    /// Whether the body of a `try` is running.
    ///
    /// While it runs, the functions of the error are not called: the catch
    /// of the script takes the failure first, and the functions of the
    /// error are called only when no catch took it.
    try_active: usize,
    /// Whether the functions of the error hid a failure.
    ///
    /// A failure that was hidden is not the error of the run: the script
    /// asked for it to be hidden, and it is.
    failure_hidden: bool,
    /// Whether `ask_the_error_callbacks` has already been notified for the
    /// currently unwinding unhandled failure, preventing outer `run_block`
    /// frames from firing `OnError` once per stack frame.
    error_callbacks_notified: bool,
    /// The stack of the first failure that stopped the run, captured while
    /// the frames are still on it: the file and the line of every frame, the
    /// way the `Stack` of an error of the v2 names them. The dialog of a
    /// failure shows it, so the person sees where the script stopped.
    the_error_stack: Option<String>,
    /// The value that the catch of the running `try` took.
    ///
    /// `throw` without a value throws it again, the way v2 does.
    caught_value: Option<Value>,
    /// The capacities of the strings of the variables of the script.
    ///
    /// Measured on the binary of v2.0.19: a variable keeps
    /// the capacity that `VarSetStrCapacity` gave it, the number is the
    /// characters the buffer holds besides the terminator, and the key of
    /// the variable is the scope of it and its name.
    string_capacities: BTreeMap<VariableMemoryKey, i64>,
    /// The variables of the v1 whose memory came from the heap.
    ///
    /// Measured on the binary of v1.1.37.02: once a variable is allocated
    /// with `malloc` -- a `VarSetCapacity` past the 128 bytes of the
    /// SimpleHeap, or a text assignment past sixty-three characters -- the
    /// binary never returns it to the SimpleHeap. The `VarSetCapacity(v, 0)`
    /// of such a variable frees a small capacity too, and a later
    /// `VarSetCapacity(v, 10)` followed by the `0` frees it again; the
    /// assignment that follows the free takes the margins of the heap
    /// (the capacity of `"abc"` is 30 and not 6).
    heap_allocated_variables: BTreeSet<VariableMemoryKey>,
    /// The objects that `MCodeH` made, by the code they were made for.
    ///
    /// The fork keeps one object for one code
    /// (`source/resources/reslib/MCodeH.ahk`): a call with a code it has
    /// already placed answers the object that was made first, whatever the
    /// definition and the defaults of the call.
    the_objects_of_the_mcode: BTreeMap<String, Value>,
    /// The texts whose address a script asked for with `StrPtr`.
    ///
    /// The strings of a script live in the machine of Rust and have no
    /// address of their own: the runtime keeps one for them, the same text
    /// answering the same address, so that `StrPtr` and `StrGet` agree and
    /// two reads of the same text answer one pointer.
    string_memory: RefCell<Vec<String>>,
    /// The machine memory of the texts whose address was asked for: a
    /// block of UTF-16 with a zero at the end, in the same place as the
    /// text it carries. The block is the address `StrPtr` answers, and
    /// the machine reads and writes the letters of the text in it.
    string_buffers: RefCell<Vec<Option<Box<[u16]>>>>,
    /// The memory of the variables whose capacity the v1 asked for: the
    /// `VarSetCapacity(var, n)` allocates n real bytes, and the `&var`,
    /// the `NumPut` and the `NumGet` read and write them. The block is
    /// kept alive here so its address stays valid, the way the binary
    /// keeps the memory of a variable.
    variable_memory: TheMemoryOfTheVariables,
    /// The memory of the variables whose address the script took, and that
    /// have no capacity of their own.
    ///
    /// The v1 gives every variable a memory of its own: the `&var` of the
    /// v1 names the memory of that variable, and not the text that it
    /// holds. Two variables with the same text have two addresses, and the
    /// machine that writes into the memory of one of them does not write
    /// into the other.
    ///
    /// The block is kept alive here so its address stays valid, the way
    /// the binary keeps the memory of a variable.
    owned_memory: TheMemoryOfTheVariables,
    /// The values of the built-in functions, kept as one object each: a
    /// built-in is a single function of the runtime, so a `DefineProp`
    /// over it (the rewrite of its `Call`, as a script themes the MsgBox)
    /// is seen by every later reference of the name, and not lost with a
    /// fresh copy.
    builtin_values: RefCell<BTreeMap<String, Value>>,
    /// The seed a call of RandomSeed left, mixed into the entropy of a
    /// call of Random.
    random_seed: u64,
    /// Stateful PRNG state so `RandomSeed(Seed)` produces reproducible sequences.
    random_state: u32,
    /// The generator of the random numbers of the v1, the Mersenne Twister
    /// of `mt19937ar-cok.cpp`: the `Random` command seeds it and the `Sort`
    /// reads it for its `Random` option.
    v1_random: crate::v1::random::TheRandomOfTheV1,
    /// Whether the desktop said it cannot watch the keyboard: the hotkeys of
    /// the v2 are then a note of the run, and the script goes on.
    hotkeys_are_not_watched: bool,
    /// How many native callbacks are running now.
    ///
    /// A callback of the machine runs the runtime again, and the run of
    /// the callback is inside the run that called it: the runtime is
    /// already pumping the messages of the machine, and the pump of the
    /// callback is the same pump. Measured on the binary of v1.1.37.02 the hook of the messages of a script of the v1
    /// (`SetWindowsHookEx` with the procedure of the script) runs again
    /// for every message of the machine, and the run of the callback does
    /// not pump the messages again -- the callback of the v1 answers the
    /// message and goes back to the machine.
    callbacks_running: u32,
    /// The condition of the hotkeys that follow, set by `#HotIf`: the
    /// directive is read at the load, and every hotkey that comes after it
    /// carries it until another `#HotIf` replaces it.
    hotif_condition: Option<crate::hotkeys::Condition>,
    /// The labels of the `finally` blocks that are running, innermost last:
    /// a jump that leaves one of them is refused. Measured on the binary of
    /// v2.0.19: "Jumps cannot exit a FINALLY block.".
    finally_labels: Vec<Vec<String>>,
    /// Whether the hotkeys of the script are suspended.
    ///
    /// Measured on the binary of v2.0.19: `Suspend 1` makes
    /// `A_IsSuspended` answer 1 and stops every hotkey of the script from
    /// firing, except the ones that `#SuspendExempt` covered.
    suspended: bool,
    /// Whether the script is paused, the way `Pause` sets it.
    ///
    /// The runner has no keyboard and no hotkey thread: the state is kept
    /// so that `A_IsPaused` and the hotkey table say what the command asked
    /// for. The binary's `A_IsPaused` is the pause of the *previous* thread
    /// (`g[-1].IsPaused`), which is 0 in the auto-execute section -- see the
    /// value in `variables.rs` for the difference.
    paused: bool,
    /// Whether the script asked to stay alive after its statements end.
    ///
    /// The `Persistent` of v2.0.33 is the ask: the answer of the binary is
    /// the zero, but the ask is the thing that keeps a run alive, and a
    /// script that asked for it does not end with its statements.
    persistent: bool,
    /// Whether the run is a resident one.
    ///
    /// A resident run is a run that may go on after the statements of the
    /// script end: the caller asked for it (`--wait` of the runner), and
    /// the rails of the tree stop stopping it.
    resident: bool,
    /// Whether the run has no budget of time.
    ///
    /// The `--timeout=0` of the runner says "this script is a daemon": the
    /// run has no budget, and the way out of it is the pid file and the
    /// stop that reads it.
    no_budget: bool,
    /// Whether the line of every statement goes to stderr as it runs.
    ///
    /// The trace of a run that hangs: the statement that never returns is
    /// the last line that the trace names. `AHK_TRACE` turns it on, and it
    /// costs nothing when it is off.
    #[cfg(feature = "std")]
    trace: bool,
    /// Whether the desktop already said that it cannot wait for an event.
    ///
    /// The reason is said once, in a note: a run that waits a thousand
    /// times does not say it a thousand times.
    the_desktop_cannot_wait: bool,
    /// Quoted-text flags for COM arguments in `v1` so unquoted numeric literals
    /// (`wb.Worksheets(1)`) marshal as COM numbers while quoted `"1"` stays `VT_BSTR`.
    pub(crate) com_quoted_args: Vec<bool>,
    /// Whether the hotkeys that are defined now are exempt from `Suspend`.
    ///
    /// `#SuspendExempt` sets it, and `#SuspendExempt False` clears it, for the
    /// definitions that follow the directive in the source.
    suspend_exempt: bool,
    /// The exemption of each hotkey of the table, in the order of the table.
    hotkey_is_exempt: Vec<bool>,
    /// The enabled flag of each hotkey before `Suspend` turned it off.
    hotkey_was_enabled: Vec<bool>,
    /// Whether the script asked to run again.
    ///
    /// The `Reload` of v2.0.33 marks the ask; the end of the statements
    /// carries it out, and the report tells it to the runner, which starts
    /// the script again with the same arguments.
    reload_requested: bool,
    /// The value that a built-in threw, waiting for the caller to take
    /// it.
    thrown_value: Option<Value>,
    /// The one thread of the run, made the first time a script asks
    /// for it.
    thread: Option<Value>,
    /// Optional per-run in-memory trace & profiler recorder.
    #[cfg(feature = "std")]
    trace_recorder: Option<crate::trace::TraceRecorder>,
    /// Optional DBGp client when `--debug` / `/Debug` is attached.
    #[cfg(feature = "std")]
    debugger: Option<crate::debug::DbgpClient>,
}


mod call;
mod eval_expr;
mod exec_stmt;
mod fast_int;
mod fast_loop;
mod indexing;
mod methods;
mod properties;
mod scheduler;
mod scope;
mod structs;
mod types;
mod value;

#[allow(unused_imports)]
pub(super) use call::*;
#[allow(unused_imports)]
pub(super) use eval_expr::*;
#[allow(unused_imports)]
pub(super) use exec_stmt::*;
#[allow(unused_imports)]
pub(super) use fast_int::*;
#[allow(unused_imports)]
pub(super) use fast_loop::*;
#[allow(unused_imports)]
pub(super) use indexing::*;
#[allow(unused_imports)]
pub(super) use methods::*;
#[allow(unused_imports)]
pub(super) use properties::*;
#[allow(unused_imports)]
pub(super) use structs::*;
#[allow(unused_imports)]
pub(super) use scheduler::*;
#[allow(unused_imports)]
pub(super) use scope::*;
#[allow(unused_imports)]
pub(super) use types::*;
#[allow(unused_imports)]
pub(super) use value::*;

#[allow(unused_imports)]
pub(crate) use eval_expr::*;
#[allow(unused_imports)]
pub(crate) use types::*;
#[allow(unused_imports)]
pub(crate) use value::*;

pub use fast_loop::{op_name, op_name_in, the_builtin_in};
pub use types::{
    CaseMethod, CaseSense, Clock, FloatFormat, IntegerFormat, ModuleLoader, Report, RuntimeError,
    Step, TheBox, ThreadState, Timeout,
};
#[cfg(feature = "std")]
pub use types::SystemClock;
pub use value::{
    CellGuard, CellGuardMut, Class, CompiledMethod, Object, Property, Reference, Scope, SharedCell,
    Text, TypeName, Value, WeakCell, accepts, enable_shared_cell_multithreading, expected_number,
    expected_the_class, expected_the_kind, expected_type, expects_a_kind, invalid_parameter,
    is_of_the_kind, refusal_of_directive, requires, the_kind_of, unassigned_parameter,
    wants_a_reference,
};
#[cfg(feature = "std")]
pub use value::{SharedGuard, SharedGuardMut};

#[cfg(all(test, feature = "std"))]
mod tests;
