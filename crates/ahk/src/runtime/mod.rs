//! The runtime: it executes a parsed script against a desktop.
//!
//! A port of the runtime of the archived Python implementation. The script
//! is compiled in memory and executed statement by statement. Nothing is
//! written to disk: the source is gone when the turn is over.
//!
//! Every statement produces a record -- what it did, whether it worked,
//! how long it took -- because a script that drives a desktop has to be
//! able to say what it did, not just that it finished.
//!
//! The desktop is whatever implements [`Desktop`]. The real one lives on
//! the lab box (the `ahk-box` crate); the tests use a fake that records
//! the calls.
//!
//! ## The focus check
//!
//! A script that types into the wrong window is worse than a script that
//! fails, so the language carries the primitives that answer "is the right
//! thing in front of us?":
//!
//! * `MouseGetPos()` -- where the pointer is.
//! * `PixelGet(x, y)` -- the colour under it.
//! * `PixelSearch(x1, y1, x2, y2, colour)` -- where that colour is.
//!
//! These three work on any desktop, because they are read from the screen
//! itself. `WinActive(title)` and `WinExist(title)` are the window-level
//! questions, and they are answered by whatever the desktop can actually
//! ask: on a Wayland session with no window API, the answer is
//! *unknown*, and the runtime says so out loud rather than guessing
//! `false`. A script that cannot answer the question fails; it does not
//! quietly take the wrong branch.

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

/// The variables of the loops, the ones that the runtime writes where it
/// runs.
///
/// Measured on the binary of v2.0.19: they are there
/// before the first loop runs, and the index is zero and the others are
/// empty.
const THE_LOOP_VARIABLES: &[&str] = &[
    "index",
    "loopfield",
    "loopreadline",
    "loopfilename",
    "loopfileext",
    "loopfilepath",
    "loopfilefullpath",
    "loopfiledir",
    // Measured on the binaries of v2.0.33 and v2.1-alpha.39: outside a
    // `Loop Files` the read of the two short names of the files is the empty
    // text, before the first loop has run and after the last one. In a turn
    // of the loop the names are the short name and the short path of the
    // file, and a desktop that cannot say them refuses the read.
    "loopfileshortname",
    "loopfileshortpath",
    "loopregname",
    "loopregtype",
    "loopregkey",
    "loopregtimemodified",
    // Measured on the binaries of v2.0.33 and v2.1-alpha.39: a turn of a
    // `Loop Files` carries the size, the attributes and the three times of
    // the file, and outside a turn of one the read of them is the empty
    // text -- before the first loop has run and after the last one.
    "loopfileattrib",
    "loopfilesize",
    "loopfilesizekb",
    "loopfilesizemb",
    "loopfiletimeaccessed",
    "loopfiletimecreated",
    "loopfiletimemodified",
];

/// The variables of a turn of a loop of the files that the v2 carries.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: they are there in a
/// turn of the loop, and a loop gives them back the way they were when it
/// began once it has ended. The `A_LoopFileLongPath` is not one of them: the
/// v2 has no such variable, and the read of it is the failure of a variable
/// that has no value.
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

/// The variables of a turn of a loop of the files that the v1 carries: the
/// ones of the v2 and the long path.
///
/// Measured on the binary of v1.1.37.02: the `A_LoopFileLongPath` is a
/// variable of the v1, and a loop gives it back as well.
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

/// The variables of a turn of a loop of the registry that the v2 carries.
///
/// Measured on the binaries of v2.0.33 and v2.1-alpha.39: the
/// `A_LoopRegSubKey` is not one of them -- the v2 has no such variable, and
/// the read of it is the failure of a variable that has no value.
const THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY: &[&str] = &[
    "A_LoopRegName",
    "A_LoopRegType",
    "A_LoopRegKey",
    "A_LoopRegTimeModified",
];

/// The variables of a turn of a loop of the registry that the v1 carries: the
/// ones of the v2 and the sub key.
const THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY_OF_THE_V1: &[&str] = &[
    "A_LoopRegName",
    "A_LoopRegType",
    "A_LoopRegKey",
    "A_LoopRegSubKey",
    "A_LoopRegTimeModified",
];

/// The variable of a turn of a loop that parses.
const THE_VARIABLE_OF_A_LOOP_THAT_PARSES: &[&str] = &["A_LoopField"];

/// The variable of a turn of a loop that reads.
const THE_VARIABLE_OF_A_LOOP_THAT_READS: &[&str] = &["A_LoopReadLine"];

/// The name of the variable that a spread argument enumerates into.
///
/// The name carries the null character, and a name of a variable of a
/// script cannot: the enumeration of a spread is not one that the script
/// can read or write. Measured on the binary of v2.0.19: the
/// spread enumerates its value the way a `for` loop does.
const SPREAD_VARIABLE: &str = "\u{0}spread";

/// The gap between two looks at the timers of a script that waits.
///
/// The wait of the script is in pieces, and the timers are read as often
/// as the shortest of them: a script of the v1 has a timer of five
/// milliseconds.
const THE_GAP_OF_A_WAIT: u64 = 5;


/// Executes a script.
///
/// The limits are the guard rails: a script that loops forever must not
/// take the box with it, and one that types a million characters must not
/// either. Both limits are reported when they are hit.
pub struct Runtime<'a> {
    desktop: *mut (dyn Desktop + 'a),
    _desktop: core::marker::PhantomData<&'a mut (dyn Desktop + 'a)>,
    clock: ClockSource<'a>,
    /// The dialect that the run speaks.
    ///
    /// The v2 is the dialect of the tree, and it is the one of every run
    /// that does not ask for another one. The v1 is behind the gate of the
    /// `--dialect=v1` of the runner, and it has a table of its own names
    /// and rules of its own.
    dialect: &'static dyn crate::dialect::Dialect,
    /// The modules the runner found on disk and gave to this run. The
    /// language crate does no I/O, and this is where the source of a module
    /// waits until the namespace of it is bound to the script.
    modules: Vec<(String, String)>,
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
    /// The modules whose top-level statements have run.
    module_executed: BTreeSet<String>,
    /// The aliases a script imports a module under, by the alias in lower
    /// case to the name of the module.
    module_aliases: BTreeMap<String, String>,
    /// The names a module passes on with `#Import Export`, by module name.
    exported_names: BTreeMap<String, Vec<String>>,
    /// The module whose top-level statements are running, when there is one.
    /// An `Export` import binds its names in that module's namespace.
    the_module_being_executed: Option<String>,
    /// The object of each module, by the name in lower case: the same
    /// module answers the same object, the way the module objects of
    /// KeySharp are the keys of `A_Modules`.
    module_objects: BTreeMap<String, Value>,
    /// The loader of modules at run time, when the runner gave one.
    ///
    /// The `Module.Import` of KeySharp v0.0.0.19 loads a module while the
    /// script runs. The language crate does no I/O: the runner installs
    /// this hook, and it answers the name and the source of the module
    /// file it found, or `None` when no file answers the name.
    module_loader: Option<ModuleLoader>,
    /// Whether the script runs in the v2.0 compatibility mode. The `#Requires
    /// AutoHotkey` of the v2.1 sets it from the version the script asks for.
    back_compat_mode: bool,
    /// Whether the value of a call that answered no value is tolerated by
    /// the node that reads it.
    ///
    /// Measured on the binary of v2.1-alpha.39: the value of a call that
    /// answered `unset` is read by `IsSet` -- which answers zero -- and by
    /// the `??`, which takes its right side; every other use of it is the
    /// `UnsetError` "No value was returned.". A statement that throws the
    /// value away reads nothing, so it tolerates it too.
    ///
    /// The flag is set by the one that tolerates and taken by the
    /// evaluation of the node it hands the value to, so an argument of that
    /// node is read without it: `IsSet(G(F()))` is the failure of the `F()`.
    the_no_value_is_tolerated: bool,
    /// Set when the most recent user/method call returned via implicit/bare blank
    /// return (`the_blank_return_of`), used so fat-arrow closures in v2.1 can
    /// propagate blank-unset without raising `UnsetError` immediately.
    last_call_was_blank_return: bool,
    /// Set when a dialect-level `the_dialect_unset()` produced `Value::Unset`,
    /// so v2.1 compat mode coerces it to `""` on value consumption while strict
    /// mode raises `UnsetError`.
    last_call_was_compat_unset: bool,
    /// The lines of `#Requires` directives that came from included files.
    ///
    /// The runner inlines includes before the parse, and writes the lines
    /// of the directives it took from them into a comment at the end of
    /// the source. The v2.1 says such a directive never sets the mode of
    /// the module that includes it (alpha.34), so the scan at load skips
    /// them. A host that gives a source with no includes has none here.
    included_requirement_lines: BTreeSet<u32>,
    /// Whether the environment is looked up.
    ///
    /// The directive `#NoEnv` of the v1 turns the lookup off, and the
    /// substitution of a parameter of the v1 is then the variable of the
    /// script alone.
    no_env: bool,
    /// The code of the exception of the machine of the last call that
    /// faulted.
    ///
    /// The v2 answers "An exception was thrown." and the code of the
    /// exception goes in the `Extra` of the failure. Measured on the binary
    /// of v2.0.33: the `ComCall` of a method that writes to an address that
    /// is not there is refused that way, and the `Extra` is "0xc0000005".
    the_fault: Option<u32>,
    /// The name of the button of the last message box of the v1.
    ///
    /// Measured on the binary of v1.1.37.02 and read in the source of the v1
    /// (`g->MsgBoxResult` of `defines.h:562` and `ConvertMsgBoxResult` of
    /// `script.h:1672`): the `IfMsgBox` of the v1 holds when the button that
    /// was pressed is the one that is named, a box that closed by itself
    /// because its time ran out is the "Timeout", and a name that is not a
    /// button is the number zero -- the same as a box that was never shown,
    /// so the two hold together.
    pub(crate) the_button_of_the_last_msg_box: Option<String>,
    /// The boxes that answered themselves, with what each of them would
    /// have shown: they go to the `dialogs` of the report.
    pub(crate) the_boxes_that_answered_themselves: Vec<TheBox>,
    /// The warnings of the script.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the
    /// warnings are computed before the script runs, and they go to the
    /// report.
    warnings: Vec<crate::warnings::Warning>,
    /// The warning of the last read of a variable that has no value.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// v1 materializes the empty content of a variable that has no value
    /// once for every time that it needs the content, and the value of an
    /// assignment, the value of an object and the value of a comparison are
    /// materialized twice. A variable that has no value is warned about once
    /// for each materialization, so the warning of the v1 is twice the
    /// warning of the tree in those three places.
    ///
    /// The warning is kept here so that the place that materializes the
    /// value twice can say it again, with the same words.
    the_warning_of_the_unset_read: Option<(u32, String, crate::warnings::WarningMode)>,
    /// The mode of each warning of the script.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19 and on the
    /// binary of AutoHotkey v1.1.37.02: the directives are read
    /// before the script runs, and the mode of each warning is the one of the
    /// last `#Warn` that names it.
    modes: crate::warnings::TheModes,
    /// Whether the text of a legacy assignment is trimmed.
    ///
    /// Measured on the binary of v1.1.37.02: the `AutoTrim`
    /// of the v1 is On when the script begins, and the command turns it off.
    /// The text of a legacy assignment is trimmed when it is On, and the
    /// command parameters of the v1 are not trimmed by it.
    auto_trim: bool,
    /// The format of the whole numbers, the way the dialect formats them.
    integer_format: IntegerFormat,
    integer_format_fast: bool,
    /// The format of the floats, the way the dialect formats them.
    float_format: FloatFormat,
    /// The name of the format of the floats, as the `A_FormatFloat` of the
    /// v1 says it: the text that the script wrote, with the point added when
    /// it had none and the letter "f" taken off the end.
    float_format_name: alloc::string::String,
    /// The sense of the case, the way the dialect compares the letters.
    ///
    /// Measured on the binary of v1.1.37.02: the sense is Off
    /// when the script begins, and the `StringCaseSense` turns it into On or
    /// into Locale.
    case_sense: CaseSense,
    /// The number of the lines that the script runs at once.
    ///
    /// Measured on the binary of v1.1.37.02: the number is
    /// "10ms" when the script begins, and the `SetBatchLines` turns it into
    /// the number that was written.
    batch_lines: alloc::string::String,
    timeout: Duration,
    variables: BTreeMap<String, Value>,
    /// The names that the script left without a value.
    ///
    /// A variable that is written `unset` is taken out of the table of
    /// variables, so `ListVars` of the v2.1 reads this list to show the name
    /// with `unset` where the v2 shows nothing at all.
    unset_variable_names: BTreeSet<String>,
    /// What the operand of the v1 that is not there did to the line that is
    /// running: the item of a list that is not there stops the line, and the
    /// list that holds nothing poisons the value that holds it. The line that
    /// comes after is a new one, and the flag starts again.
    the_blank_of_the_line: TheBlankOfTheLine,
    /// Whether the most recently evaluated node produced a v1 quoted-string or concat result (`SYM_STRING`).
    last_eval_was_v1_string: bool,
    /// The places of the arguments of the call of a method of a class of the
    /// runtime that are holes, for the call that is about to be made.
    ///
    /// The methods of the classes of the runtime take the values of the
    /// arguments, and a hole is the empty text among them: the `Call` of a
    /// `Func` of the v1 tells a hole from an argument that is the empty text
    /// by this, and takes it.
    the_holes_of_the_arguments: Vec<bool>,
    /// The labels of the script whose subroutine runs, the innermost last.
    ///
    /// The `What` of an `Exception` of the v1 that the call does not give one
    /// is the name of the thing that runs where the object is made: the
    /// innermost frame, and the label of the subroutine when no frame of a
    /// function runs.
    the_labels_that_run: Vec<TheLabelThatRuns>,
    pub(crate) hotstring_end_chars: String,
    pub(crate) hotstring_mouse_reset: bool,
    /// The globals the script shares with its worker threads, live.
    ///
    /// The main thread and the workers read and write the same table, so a
    /// write of one is seen by the others. Only the numbers, the text and
    /// the arrays cross: an object holds references that do not cross a
    /// thread, and it stays the local one.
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
    /// The record of the thread of the AHK_H this runtime runs on: the
    /// flags, the names and the globals the other threads read, and the
    /// asks they sent. The main thread has one when the script first asks
    /// for it (`AhkExported`, `AhkThread`, `NewThread`).
    #[cfg(feature = "std")]
    h_thread: Option<std::sync::Arc<crate::h::threads::live::TheThread>>,
    /// The threads of the AHK_H the script made, the way the report of the
    /// run carries them (the decision D4): they are read when the run of
    /// the main thread ends, before the threads are asked to stop.
    the_threads_of_the_report: Vec<crate::report::TheThreadOfTheReport>,
    /// The windows of the script, as the objects a `Gui` made.
    ///
    /// A `Gui` keeps its event handlers in its own property table, and the place
    /// that answers an event is a built-in -- `Sleep` -- which has the runtime
    /// and no reference to any object. This is the list that bridges the two:
    /// the object is put here when it is asked for something, and the drain walks
    /// it looking for a handler for the event that arrived.
    guis: Vec<Value>,
    /// Menus created by `Menu()`, `MenuBar()`, or `A_TrayMenu` for `MenuFromHandle`.
    menus: Vec<Value>,
    /// The objects that a script has asked the number of, with that number.
    ///
    /// `ObjPtr` answers the identity of an object and `ObjFromPtr` gives the object
    /// back, so the number has to be the SAME for the same object for the life of the
    /// run. Measured on the binary of v2.0.19: the pair round-trips.
    pointers: Vec<(Value, i64)>,
    /// The buffers a script has asked the address of, by that address.
    ///
    /// `Buffer.Ptr` answers a real address of the storage the runtime keeps.
    /// `StrGet` and `StrPut` are given that number back and need the buffer it
    /// names. Measured on the binary of v2.0.19: `StrPut(text,
    /// buf)` writes the bytes and `StrGet(buf.Ptr)` reads them again.
    buffer_addresses: Vec<(i64, Value)>,
    /// What the run keeps for the instances of the `Struct` of the AHK_H:
    /// the types they are of, and the blocks their pointers name.
    pub(crate) h_structs: RefCell<crate::h::struct_object::TheState>,
    /// What the run keeps for the archives of the AHK_H being made: the
    /// table of their handles and the level of the compression.
    pub(crate) h_zips: RefCell<crate::h::archive::TheZips>,
    /// The critical sections this run made and did not delete yet: the
    /// addresses the machine was asked to initialise. The table is the one of
    /// the run, so that a run that deletes every section of its own does not
    /// touch the sections of another run of the same process.
    #[cfg_attr(not(feature = "std"), allow(dead_code))]
    pub(crate) h_critical_sections: RefCell<Vec<i64>>,
    /// The buffers a `Struct` of the AHK_H was made of over the memory of a
    /// variable of the v1, by the block of that memory.
    ///
    /// The machine keeps the address of a buffer by its object, so a buffer
    /// is made once for a block: one made for every ask would be a new
    /// mirror every time.
    variable_buffers: RefCell<Vec<(SharedCell<Vec<u8>>, Value)>>,
    /// The window groups the script has named.
    ///
    /// `GroupAdd` puts a window specification into a set that outlives the
    /// statement; `ahk_group` in a WinTitle and `GroupActivate` read that
    /// set later. Measured on the binaries of v1.1.37.02 and of v2.0.19:
    /// Add, Deactivate and Close answer the empty text, and Activate
    /// answers a whole number.
    groups: Vec<crate::desktop::WindowGroup>,
    /// The window group the script walked last.
    ///
    /// The traversal of a group keeps the windows it visited, and the list
    /// starts over when the script comes to the group from another one
    /// (source `WinGroup.cpp` of the v1.1.37.02, `WinGroup::Update`: "Since
    /// it's a new group, reset the array to start fresh").
    the_last_group_used: Option<String>,
    /// The identifier of the window a `Win*` call last found.
    ///
    /// `WinGetIDLast` of v2 reads a piece of state that a `WinExist`,
    /// `WinActivate` or `WinGetID` sets as a side effect. Measured on the
    /// binary of v2.0.19: after `WinExist` finds a window,
    /// `WinGetIDLast()` answers the same number as `WinGetID()`.
    last_window: Option<String>,
    /// The identifier of the window the v1 last found.
    ///
    /// The v1 keeps the window that a command found, and the `WinGet`
    /// without a title asks about it. Measured on the binary of
    /// v1.1.37.02: the `WinWait` that finds a window and
    /// the `WinExist` that finds one put it here, and a `WinWait` that
    /// finds nothing does not take it away. The `WinGet` without a title
    /// answers it, and it is empty at the start of a script.
    last_window_of_the_v1: Option<String>,
    /// The code of the last error of the machine, as the script keeps it.
    ///
    /// The v2 keeps it, and the machine is told what it was before every
    /// native call: measured on the binary of v2.0.33, the `A_LastError` of
    /// a script that called nothing is 0, and the `OSError()` that follows
    /// a native call that failed answers the code of that call.
    last_error: i64,
    /// The control the `LV_*` of the v1 write to: the last list view that
    /// was added, or the one the `Gui, ListView` names.
    ///
    /// The name of the window is with it, because the v1 numbers the
    /// controls of each of its windows from one.
    default_listview_of_the_v1: Option<(String, u64)>,
    /// The window of the v1 that is the one of the thread.
    default_window_of_the_v1: String,
    /// The control the `TV_*` of the v1 write to.
    ///
    /// The name of the window is with it, because the v1 numbers the
    /// controls of each of its windows from one.
    default_treeview_of_the_v1: Option<(String, u64)>,
    /// The control the `SB_*` of the v1 write to: the status bar added to a
    /// v1 GUI window.
    default_statusbar_of_the_v1: Option<(String, u64)>,
    /// The name of the function `OnClipboardChange` registered, if any.
    ///
    /// Measured on the binary of v2.0.19: a registered function
    /// is called with 1 when the script itself writes `A_Clipboard`. This
    /// runtime has no watcher of another program's clipboard, but its own
    /// writes are a change it can see, so the callback is called for them.
    clipboard_watcher: Option<String>,
    /// The menus of the v1, by their names.
    ///
    /// The v1 has the `Menu` as a command, and a menu of it has a name:
    /// the `Menu, MyMenu, Add, Item` makes a menu that is called `MyMenu`.
    /// Each one of them has a number that names it, and that number is
    /// what the `MenuGetHandle` answers.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `MenuGetHandle` of a menu that is not there throws, and the
    /// `MenuGetName` of a number that names no menu throws too.
    menus_of_the_v1: Vec<crate::v1::menus::TheMenu>,
    /// The name of the function of the script that an item of a menu of
    /// the v1 runs, when the user chose it.
    ///
    /// The v1: "The label subroutine is run as a new thread when the user
    /// selects the menu item (similar to Gosub and hotkey subroutines)"
    /// (the CHM of the v1.1.37.02, `Menu.htm`).
    ///
    /// The tree puts the name here, and the function runs between the
    /// statements of the script, the way the timers and the hotkeys run:
    /// the thread of the `Menu, Show` goes on to the end of its
    /// statements before the new one begins.
    the_callback_of_a_menu_that_is_waiting: Option<String>,
    /// The handlers of the messages, by the number of the message.
    ///
    /// Measured on the binary of v2.0.19: `OnMessage` answers
    /// the empty text and registers the handler of a message. The messages
    /// are the ones of a window procedure, and a script is not one: the
    /// handler of the reference fires for the windows of other programs. The
    /// drain of the events answers a `message:<number>` event of the helper
    /// with the handler that is registered here. The handler is the VALUE
    /// of the function, and not its name: a handler nested in another
    /// function is a closure, and only its value can be called.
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
    /// Whether a command that finds no window throws: the
    /// `#TargetWindowError` of the AHK_H, which is on until the directive
    /// turns it off.
    target_window_error: bool,
    /// Whether a command that finds no control throws: the
    /// `#TargetControlError` of the AHK_H, which is on until the directive
    /// turns it off.
    target_control_error: bool,
    /// Whether `#UseStdLib` is active for AHK_H resource `LIB\*.AHK` auto-include.
    use_std_lib: bool,
    /// Function names already probed in executable PE `LIB` resources (lowercase).
    tried_resource_libs: BTreeSet<String>,
    /// The parameters of the macros that run, innermost last: a macro of the
    /// AHK_H has no scope of its own, and the overlay is asked before the
    /// scope of the caller.
    macro_overlays: Vec<ScopeTable>,
    /// The declarations of the macros that run, innermost last, with the
    /// depth of the frame of the macro: a read of a name inside an
    /// expression of a macro answers the global of the name rather than the
    /// variable of the caller, and the declarations say which names the
    /// macro writes and which it declares `local`. The depth is the frame
    /// of the macro, and a function that the macro calls reads its own
    /// variables: the rule is answered only at that depth.
    macro_reads: Vec<(usize, Rc<Declarations>)>,
    /// The names whose read is the variable of the caller while a macro
    /// runs, with the depth of the frame: the right side of an assignment
    /// to the name, and the value of a `return` that is the name alone.
    macro_reads_of_the_caller: Vec<(usize, String)>,
    /// The handler of a message for one window: the `OnMessage(Msg, HWND,
    /// Fn, MaxThreads)` of the v2-H of the fork, keyed by the pair.
    message_handlers_of_a_window: BTreeMap<(i64, i64), Vec<Value>>,
    /// The handler of a message that the script registered **by name**: the
    /// legacy monitor of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the v1 keeps at
    /// most one monitor by name for each number of message, and the name it
    /// keeps is the name of the function of the script -- not the spelling
    /// that the script wrote. `OnMessage(0x321, "myhandler")` registers
    /// `MyHandler`, and the query answers `MyHandler`.
    legacy_message_handlers: BTreeMap<i64, String>,
    /// The number of the addresses minted for the texts.
    /// The lists of images of the script, and the images of each one.
    ///
    /// Measured on the binary of v2.0.19: `IL_Create` answers
    /// the number that names the list, `IL_Add` answers the place of the
    /// image in it -- one for the first -- and `IL_Destroy` answers one when
    /// the list was there and zero when it was not.
    image_lists: Vec<(i64, Vec<i64>)>,
    /// The number of the lists of images that were made.
    image_list_addresses: i64,
    /// The icon of the script: the file of it and the number of the icon.
    ///
    /// Measured on the binary of v2.0.19: `TraySetIcon` puts
    /// the icon of the script, and the built-in variables carry it
    /// afterwards -- `A_IconFile` is the file and `A_IconNumber` the number
    /// of the icon in it.
    icon_of_the_script: Option<(String, i64)>,
    /// The types and the numbers of a write of a number.
    ///
    /// The `NumPut` of the v2 takes the types and the numbers in pairs,
    /// and the vector of the pairs is an allocation in every call of it.
    /// The vector lives in the runtime, and the capacity of it is kept
    /// from one call to the next.
    pub(crate) scratch_numbers: Vec<(crate::dll::NativeType, Value)>,
    /// Controls added to `Gui` instances: `(gui_handle, gui_object, control_object)`.
    /// Kept on `Runtime` rather than in object property tables so JSON report
    /// serialization never encounters a `Gui <-> Control` reference cycle.
    pub(crate) gui_controls: Vec<(u64, Value, Value)>,
    /// The splash of the script: the window that the `SplashTextOn` of
    /// the v1 made.
    ///
    /// Measured on the binary of v1.1.37.02: the `SplashTextOff` takes
    /// away the window of the `SplashTextOn`, and with no splash it does
    /// nothing at all -- the command is not a failure and the
    /// `ErrorLevel` stays at zero.
    splash_of_the_script: Option<u64>,
    pub(crate) menu_use_error_level: bool,
    /// The menu of the tray icon, made the first time a script asks for it.
    ///
    /// Measured on the binary of v2.0.19: `A_TrayMenu` answers
    /// a Menu object -- the SAME one for the life of the script -- whose
    /// `Default` is "&Open" before any item is added to it, and whose `Add`
    /// works like any menu's.
    tray_menu: Option<Value>,
    /// The directory where the run started.
    ///
    /// The runtime asks the desktop for it when it is made, and it keeps
    /// it: a script that changes the working directory does not change the
    /// one where the run began.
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
    /// The labels of the scope that runs.
    ///
    /// A label belongs to the scope it is written in: the scope of the
    /// script, or the scope of a function or of a method. `IsLabel` asks
    /// the scope that runs whether it holds the label, and the name of a
    /// label does not know its case.
    label_scopes: Vec<Rc<Vec<String>>>,
    /// Cached lowercased label names of `the_statements_of_the_script`,
    /// invalidated whenever `the_statements_of_the_script` changes.
    script_labels_cache: RefCell<Option<BTreeSet<String>>>,
    /// Whether the runtime is running the body of a hotkey of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// body of a hotkey is the code that comes after it, and the `return` of
    /// it ends the thread of the hotkey and not the script.
    in_the_body_of_a_hotkey: bool,
    /// Whether the machine is being pumped now.
    ///
    /// The pump answers the messages of the machine between the statements
    /// of the script, and the body of a timer, of a handler and of a hotkey
    /// asks for the pump again: the second ask is refused, or a timer that
    /// fires a timer would run for ever.
    in_the_pump: bool,
    /// Whether a hotkey is being dispatched now.
    ///
    /// The action of a hotkey of the v1 is the name of a label of the
    /// SCRIPT, and the label is looked up in the scope of the script and
    /// not in the scope of the function that was running when the hotkey
    /// was pressed.
    a_hotkey_is_being_dispatched: bool,
    /// Whether the thread of the run is critical.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the thread that
    /// is critical is not interrupted -- the hotkeys, the timers and the
    /// handlers of the messages wait for it to end.
    ///
    /// The `Critical` of the v1 is the command that sets it, and the
    /// `Critical, Off` lets the interruptions in again. The flag of the
    /// v2 is the `critical` of the thread state.
    critical: bool,
    /// The events of the machine that wait for the thread to end.
    ///
    /// The thread that is critical does not run the handlers of the
    /// messages, but the messages are taken: the windows of the script
    /// keep working. The handlers of the events that wait run as soon as
    /// the thread is not critical any more, and the events are not lost.
    the_events_that_wait: Vec<String>,
    /// The jump that the pump asked the script to make.
    ///
    /// The body of a hotkey of the v1 may jump to a label of the script,
    /// and the jump goes on at the label. The pump is between the
    /// statements, and it cannot make the jump itself: the jump waits
    /// here, and the loop of the statements takes it.
    the_jump_the_pump_asked_for: Option<RuntimeFailure>,
    /// The declarations of the functions that run.
    ///
    /// The frame of a function says where its names live: the ones it
    /// declares global live in the scope of the script, and the ones it
    /// declares local live in the scope of the function.
    declarations: Vec<Rc<Declarations>>,
    /// The names that the `global` declarations outside of any function
    /// declared.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: a name
    /// that a `global` declaration outside of any function declares is
    /// global in every function of the script -- the CHM of the v1.1.37.02
    /// (`Functions.htm`, "Global Variables") calls it a "super-global" --
    /// unless the function declares it local, takes it as a parameter, or
    /// is in the force-local mode.
    ///
    /// The name is the one the script wrote, in lower case: the names of
    /// the v1 do not know their case.
    super_globals: BTreeSet<String>,
    /// Whether the name that is being resolved is one that the script
    /// builds.
    ///
    /// The v1 gives the names that the script builds -- the `pPen%4%` and
    /// the `%name%` -- rules of their own, and the super-global of the
    /// script is not among them.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02:
    /// - the `pPen%4%` of a function reads the empty text when the `pPen4`
    ///   of the script is a super-global, and the write of it is the local
    ///   of the function;
    /// - the `%name%` of a function reads the global of the script and
    ///   writes it.
    ///
    /// The tree carries one rule for the two forms of the name that the
    /// script builds, and the flag keeps the super-global of the script
    /// out of the way of the two of them: the rule of each form is the
    /// work of another day.
    the_name_is_built: bool,
    /// The name of the action of the line that runs, the way the fork
    /// spells it in the `What` of an exception that has no `What` of its
    /// own.
    ///
    /// Measured on the binary of the v1-H: the refusal of a name of a method
    /// of a `DynaCall` that is no type of the answer is raised with
    /// `ScriptError`, and the exception takes the name of the action of the
    /// line (`source/script.cpp:18640-18647`): `:=` for the right side of an
    /// assignment, `+=`, `-=`, `*=` and `/=` for the operators that have a
    /// line of their own, `While` and `Return` for those two, and the empty
    /// text for a statement of its own, for a `.=`, for an assignment to a
    /// property or to an item and for the condition of an `if`.
    the_action_of_the_line: &'static str,
    /// Whether the failure that travels is the refusal of a name of a method
    /// of a `DynaCall` that is no type of the answer.
    ///
    /// The v1 does not report the failure of the condition of an `if` or of
    /// a `while`, and the fork raises this refusal out of the condition:
    /// measured on the binary of the v1-H, a `catch` takes it. The flag says
    /// that the failure of the condition is one that is reported.
    the_refusal_of_a_native_name: bool,
    /// The static variables of the functions that ran.
    ///
    /// A static variable belongs to the function that declares it, and it
    /// keeps its value between the calls: the table of the function is
    /// here, and not in the scope of the call.
    ///
    /// Measured on the binary of v2.0.19: the static of a
    /// function is the same one in every call of it, the static of a
    /// recursion is the same one in every turn of it, and two functions
    /// have two of them.
    statics: BTreeMap<Text, BTreeMap<String, Value>>,
    /// The static declarations that already ran their value.
    ///
    /// Measured on the binary of v2.0.19: the value of a
    /// static declaration runs the first time that declaration is reached,
    /// and a declaration that the function does not reach on the first call
    /// runs its value on the call that reaches it.
    statics_run: BTreeMap<Text, BTreeSet<String>>,
    /// The patterns of the regexes that were compiled, by the pattern.
    ///
    /// A script that walks a text with the same pattern compiles it again
    /// and again, and the compilation of a pattern is the whole cost of the
    /// call: the program of it is kept.
    regexes: RefCell<Vec<(String, bool, Rc<crate::regex::Regex>)>>,
    callout_extra: Option<String>,
    /// The classes of the methods that run.
    ///
    /// `super` asks the base of the class where the method was defined,
    /// and that class is the one the frame carries.
    current_classes: Vec<Text>,
    /// The frames of the calls that run.
    ///
    /// The frame is the name of the function or of the method that
    /// runs: v2 puts it in the `What` of an error that does not carry
    /// one. The frame carries the line of the statement that runs in it,
    /// and the stack of an error names it.
    frames: Vec<Frame>,
    /// The files of the file-reading loops that run.
    ///
    /// The name of the file of a `FileAppend` may be left out inside the
    /// body of a `Loop Read` that has a file of its own, and the text goes
    /// to that file. The last one of the list is the loop that runs.
    loop_output_files: Vec<String>,
    /// Whether the short names of the files are refused.
    ///
    /// Measured on the binaries of v1.1.37.02, v2.0.33 and v2.1-alpha.39: the
    /// `A_LoopFileShortName` is the name that Windows gives to a file that has
    /// a short one, and outside a turn of a loop of the files the two names are
    /// the empty text. A desktop that cannot say the short path of a path
    /// refuses the read of the two names of a turn: the script that reads one
    /// in a turn is told that, and the field is set while such a turn runs and
    /// only then.
    the_short_names_of_the_files_are_refused: bool,
    /// The lines of the script, when the host gave them.
    ///
    /// The stack of an error names the source of the line that failed,
    /// and the script of the runner has no file of its own.
    source: Vec<String>,
    /// The file of the script, when the host gave one.
    ///
    /// The runner of the tree reads the script from the standard input, and
    /// a script that comes from there has no file: the names of it are the
    /// asterisk, the way v2 says of the script that is typed in the console.
    /// A host that runs a file gives the path here, and the `Edit` and the
    /// `Reload` of v2.0.33 have a file to work with.
    script_path: Option<String>,
    /// True when executing an embedded compiled script (`A_IsCompiled = 1`).
    is_compiled: bool,
    /// Command-line parameters passed to the script (`A_Args`, and in v1
    /// legacy `%0%`, `%1%`, ...).
    script_args: Vec<String>,
    /// The stack of the states of the threads of the run.
    ///
    /// The tree runs one script in one thread, and the state of it is what
    /// the `Thread` of v2.0.33 writes: the priority of the thread, the
    /// window of the interruption, and whether the timers may run.
    ///
    /// WHY a stack: the official of the v2.0.33 has one frame per thread,
    /// and the state of the thread that runs belongs to it -- the state of
    /// the thread that was interrupted comes back when it resumes.
    /// Measured on the binary of the v2.0.33 (the headless build):
    /// a timer callback that makes itself critical does not leave the
    /// script critical (the `A_IsCritical` of the script answers zero
    /// after the callback), and a callback that takes the timers away does
    /// not take the timers of the script away.
    ///
    /// The last frame is the thread that runs, and the first one is the
    /// thread of the script.
    thread_frames: Vec<ThreadFrame>,
    /// The time the thread was last interruptible, and the lines it has
    /// run since. The `Thread, Interrupt` of the v1 sets the window of
    /// the interruption: the timers and the hotkeys run only when the
    /// milliseconds or the lines of the window have passed.
    ///
    /// The v2: the window of the interruption is the window of the
    /// threads that start later, and the clock of it starts when one of
    /// them starts.
    interrupt_last_ms: u64,
    interrupt_lines: u64,
    /// Whether the window of the interruption is open.
    ///
    /// The v2: the window opens when a thread that starts later starts,
    /// and it closes when that thread ends -- the tree runs it to its
    /// end, so no thread is ever interrupted.
    ///
    /// The v1: the window is the window of the current thread, and it
    /// opens at every pump.
    the_window_of_the_interruption_is_open: bool,
    /// The window of the interruption of the threads that start later: the
    /// milliseconds and the lines of it.
    ///
    /// WHY the window is of the whole script and not of a thread: the
    /// `Thread "Interrupt"` of the v2 writes two values that the whole
    /// script has (`g_script.mUninterruptibleTime` and
    /// `g_script.mUninterruptedLineCountMax`, `source/script2.cpp:2634` of
    /// the v2.0.33), and the threads that start later read them when they
    /// start (`InitNewThread`, `source/application.cpp:1924` of the
    /// v2.0.33). The thread that writes the window is not changed by it.
    ///
    /// The values that are there when the script begins are the ones of the
    /// official: seventeen milliseconds and a thousand lines
    /// (`source/script.cpp:344` of the v2.0.33).
    ///
    /// The v1 does not read them: the window of the v1 is the window of
    /// the current thread, and it is in the state of the thread.
    the_window_of_the_interruption_ms: i64,
    the_window_of_the_interruption_lines: i64,
    /// The line of the statement currently executing (`A_LineNumber`).
    current_line: Option<u32>,
    /// The current loop iteration index (`A_Index`), kept in a field so loop
    /// turns avoid two `BTreeMap` lookups in `self.variables`.
    current_a_index: Option<Value>,
    /// Whether any user function, class, or variable has been named `numget`,
    /// disabling the direct fast `NumGet` path.
    numget_shadowed: bool,
    /// Whether the `Alias` of the AHK_H made an alias in this run.
    ///
    /// A variable that is an alias holds the reference of another, and the
    /// reads and the writes of the scope of the script and of the statics
    /// follow it. No script of a plain dialect makes one, and the flag lets
    /// those paths stay as they were: the follow-through is asked for only
    /// after an alias was made.
    an_alias_was_made: bool,
    /// Whether `ComObjConnect` has connected a COM event sink in this run.
    com_events_connected: bool,
    /// Whether the next statement must check the timeout immediately (set
    /// after any statement that took at least 1 ms).
    timeout_check_due: bool,
    /// Cached `AHK_SLOW` diagnostic threshold (0 when unset).
    slow_threshold: u64,
    /// The line of the statement that runs in the section that starts the
    /// script.
    ///
    /// The section that starts the script is the last frame of the stack
    /// of v2, and it has no name.
    auto_execute_line: u32,
    functions: BTreeMap<String, Rc<Function>>,
    /// How many closures the runtime made.
    ///
    /// The name of a closure is empty, and the runtime keeps every one of
    /// them under a name of its own.
    closures: usize,
    classes: BTreeMap<String, Class>,
    /// The class values the runtime made.
    ///
    /// A class is one object for the whole run: the name of it, the class
    /// it extends and the prototype of it. Two names of the same class
    /// are the same object, and that is what tells a class from an
    /// instance of one.
    class_values: RefCell<BTreeMap<String, Value>>,
    /// One `Func` object per user-defined function for the lifetime of the run,
    /// so custom properties (`trace.Enabled := false`) and `DefineProp` persist
    /// across lookups of the function name.
    func_values: RefCell<BTreeMap<String, Value>>,
    /// The classes that are already initialised.
    ///
    /// A class of v2 is initialised when it is first used: its variables
    /// that belong to it are assigned then, and the `__New` that is static
    /// is the one that runs.
    initialised: RefCell<BTreeSet<String>>,
    /// The steps of the trace: the last ones, and not the first ones.
    ///
    /// A run that goes on for a long time -- a script of the v1 -- is
    /// interesting by its end, and the trace keeps what is at its end.
    steps: Vec<RecordedStep>,
    steps_head: usize,
    /// The steps that took longer than the threshold.
    ///
    /// They are the ones that say where the time of the run went, and
    /// they are kept apart: the trace of the last steps would drop them.
    slow_steps: Vec<Step>,
    /// The number of details that were formatted.
    ///
    /// The detail of a step is a text that the run builds, and a loop of a
    /// million turns does not pay for a million of them.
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
