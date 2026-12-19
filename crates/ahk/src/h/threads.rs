//! The threads of the AHK_H (the phase H5): the object that controls a
//! thread of a script, the calls that cross from one thread to the other,
//! and the two scripts of a new process.
//!
//! **What the fork answers** was read in the sources of its releases on
//! 2026-12-05 -- `source/resources/reslib/*.ahk` (the library that the
//! executable carries) and `source/exports.cpp` (the exports). The facts
//! marked **measured** below were read on the two binaries
//! (`ahk-headless\bin\h-v1\AutoHotkey.exe` and `...\h-v2\AutoHotkey.exe`,
//! 2026-12-05) through the library of the fork itself; every other
//! statement of this module is a claim of the source or of a page and is
//! not measured.
//!
//! **The names of H5 are library scripts, and the two releases reach them
//! differently.** Measured on the releases (the headless builds carry no
//! resource library, which is why an earlier note said that no binary
//! knows them): the release of the v1-H answers `AhkThread` and
//! `AhkExported` as functions of the script -- the library is in the
//! resources of the executable -- and refuses `NewThread` and `ThreadObj`
//! at the load with "Call to nonexistent function."; the release of the
//! v2-H answers `AhkThread`, `AhkExported` and `CriticalSection` as
//! variables that have no value, and `NewThread`, `ThreadObj` and
//! `ObjShare` as functions of the script -- the release loads the library
//! when the name is called, and no `#Include` is needed (measured). In the
//! fork they are **library scripts** (`Compiler\Lib\AhkExported.ahk`,
//! `Compiler\Lib\AhkThread.ahk`, `Compiler\v2\lib\NewThread.ahk`,
//! `Compiler\v2\lib\ThreadObj.ahk`) and **exports of the module**
//! (`ahkFunction`, `ahkPostFunction`, `ahkgetvar`, ...), which the library
//! reaches with `DynaCall(A_AhkPath "\ahkFunction", ...)`. The tree has
//! neither the resources nor the files, and it answers the names itself:
//! what it answers is the answer of the fork through that library.
//!
//! Where a page of its help and the source disagree, the source is followed
//! and the page is named here: `ahkPostFunction` answers 0 when the call was
//! posted and -1 when it was not (the pages write 1 and 0), and `AhkThread`
//! takes four parameters (the page writes five) -- the second is confirmed
//! by `ahkthread(s="",p="",IsFile:=0,dll:="")` of the library.
//!
//! **Measured on the v1-H**, through `AhkExported()` (the exports applied
//! to the thread the script runs on):
//!
//! - `ahkFunction("f","1","2")` on `f(a, b)` answers `1|2`; a function that
//!   is not there answers the empty text; a parameter that was not given is
//!   an empty text (`ahkFunction("k","1")` on `k(a, b, c)` answers `1//`);
//!   an empty text that was given is a parameter (`"1","","3"` answers
//!   `1//3`); and a function of eleven parameters is not called -- the
//!   answer is the empty text and the thread reports "Too few parameters
//!   passed to function.";
//! - `ahkPostFunction("f","1","2")` answers the **empty text**, because the
//!   wrapper of `AhkExported` reads the answer of the export as a text
//!   (`s==sssssssssss`), where the wrapper of `AhkThread` reads it as a
//!   number (`i==sssssssssss`); the answer of the export itself was not
//!   measured, and a post of a function that is not there hangs the
//!   process;
//! - `ahkgetvar("A_AhkVersion",0,0)` answers `1.1.37.02`, a variable that
//!   has no value answers the empty text, a name that is not the name of a
//!   variable answers the empty text, `ahkgetvar(name,1,0)` answers an
//!   address of the fork, and `ahkgetvar("A_AhkVersion",1,0)` -- the
//!   pointer of a built-in variable -- answers the empty text;
//! - `ahkassign("myvar","hello")` answers 0, `ahkassign("1abc","x")`
//!   answers 0, and `ahkassign("A_AhkVersion","x")` answers -1;
//! - `ahkLabel("mylabel",0,0)` runs the label at once and answers 1, and
//!   `ahkLabel("mylabel",1,0)` answers 1 and does not run it;
//!   `ahkLabel("nolabel",0,0)` answers 0;
//! - `ahkFindFunc("f")` and `ahkFindLabel("mylabel")` answer an address,
//!   and a name that is not there answers 0;
//! - `addScript("global zz := 5",1)` answers an address and the script
//!   reads `zz` as 5; `ahkExec("global yy := 7")` answers 1 and the script
//!   reads `yy` as 7;
//! - `ahkPause("0")` and `ahkPause("")` answer 0, and `ahkPause("1")` and
//!   `ahkPause("On")` **suspend the thread of the script**, which never
//!   answers: the process hangs. The answer of a pause is therefore not
//!   measured;
//! - `ahkExecuteLine(0,0,0,0,0)` answers an address; the parameters of the
//!   export are not measured (the first is a pointer of a line, which the
//!   `addScript` and the `ahkExecuteLine` answer, and a number there hangs
//!   the process);
//! - the object of `AhkExported()` carries `addScript`, `addFile` and
//!   `ahkExec`, and it has no `ahkReady`.
//!
//! **Measured on the two releases of the fork** (2026-12-06, through the
//! launcher of `scripts/h5-threads-probes`, which runs the binary on a
//! desktop that is not the interactive one; the releases are the binaries
//! that carry the module of the threads in a resource of the executable,
//! which the headless builds do not):
//!
//! - **the names**: the release of the v1-H answers `AhkThread` and
//!   `AhkExported` as functions of the script (the library is in the
//!   resources of the executable) and refuses `NewThread` and `ThreadObj`
//!   at the load with "Call to nonexistent function."; the release of the
//!   v2-H reads `AhkThread`, `AhkExported` and `CriticalSection` as
//!   variables that were never assigned, and answers `NewThread`,
//!   `ThreadObj` and `ObjShare` as functions of the script -- the library
//!   is loaded when the name is called, so no `#Include` is needed;
//! - **the shape of the parameters**: the library of the v1-H declares four
//!   (`s, p, IsFile, dll`), and the v1 refuses at the load a call with more
//!   arguments than the function declares, so the five of the page
//!   (`ScriptOrFile, Params, Title, ScriptIsFile, DllToUse`) are refused;
//!   with the title in the place of `IsFile` the library takes the branch
//!   of the file and the module fails to load -- and the caller of the fork
//!   **hangs** there (measured again: the probe never returns, so what
//!   `hThread` and `ahkReady` answer in that case is not measured). The tree
//!   takes the same branch and refuses with the reason instead of hanging.
//!   `NewThread` of the v2-H is
//!   `NewThread(script, params, title, wait, library)`, and the `Params` of
//!   both become the arguments of the thread (`%1%..%n%` and `%0%` in the
//!   v1, `A_Args` in the v2);
//! - **the id and the title**: the object of the v1-H carries `hThread`,
//!   which is a handle and not the id of the thread of the machine, and the
//!   exports of the v1-H take no id of a thread (every call goes to the
//!   thread of the module of the object); the object of the v2-H carries
//!   `ThreadID`, the id of the thread of the machine, and the window of the
//!   thread is titled `<title> AutoHotkey v2.0-beta.1 - <ThreadID>`; a
//!   thread of the v1-H has the title of the script that hosts it, and a
//!   thread of a file of the v1-H reports the name of that file;
//! - **what the thread answers**: a global of the thread (`ahkgetvar zz`),
//!   a function of it (`ahkFunction f "1" "2"` answers `1|2`) and a label
//!   of it (`ahkLabel` answers 1 and runs it); in the v2-H the built-in
//!   variables answer the empty text through `ahkgetvar` (`A_ThreadID`,
//!   `A_MainThreadID`, `A_ScriptName`, `A_ScriptHwnd`), and `ahkassign`
//!   into a thread hangs the caller;
//! - **the handshake of the wait**: with the default `Wait` of the v2-H the
//!   library puts one line (`SetEvent(<handle>)`) before the script of the
//!   thread and waits for it without an end, so the call answers when the
//!   thread ran that line -- and a script that begins with a directive
//!   does not load in the thread (the directive is no longer at the top),
//!   which leaves the caller waiting for ever. `ThreadObj` puts three lines
//!   before the script and answers the object the thread shares: in the
//!   thread `A_ParentThread` is that object, a `ComObject`;
//! - **the end and the errors**: a thread that ended answers `ahkReady` 0
//!   and `ahkgetvar` the empty text; a thread whose script does not load
//!   answers the id 0 (the export waited one second for it), and the
//!   exports of an object whose thread never started throw an access
//!   violation in the caller; `ahkterminate` of the v2-H answers 1, and so
//!   does `NewThread(id, "")` for a thread that is not there;
//! - **two threads**: one call of `AhkThread` loads one module and one call
//!   of `NewThread` makes one `Script`, and a global of one thread is not
//!   seen by the other in either gate. `A_ThreadID` is the id of the thread
//!   the script runs on and `A_MainThreadID` the id of the thread that
//!   loaded the script, and the v1-H has neither.
//!
//! **Not measured**: `ahkdll` and `ahktextdll` as calls of a script,
//! `ahkReload`, the typed calls `_ahkFunction` and `_ahkPostFunction` (the
//! first hangs the process), and the `CriticalSection` family.
//!
//! The fork has two kinds of calls:
//!
//! - **the direct ones**, on the thread of the caller: `ahkReady`,
//!   `ahkPause`, `ahkFindFunc`, `ahkFindLabel`, `ahkgetvar` and
//!   `ahkassign`. The v2-H switches the pointer of the thread-local
//!   storage of the caller to the one of the target and reads the script of
//!   the target, and it suspends the thread of the target around a
//!   variable. In this tree every thread keeps a **record** the threads
//!   share ([`live::TheThread`]): its flags, the names of its functions
//!   and of its labels, and its globals behind a lock -- the lock is what
//!   the `SuspendThread` of the fork is for.
//! - **the sent ones**: `ahkFunction`, `ahkPostFunction`, `ahkLabel`,
//!   `ahkExecuteLine` and the execution of `addScript`, `addFile` and
//!   `ahkExec`. The fork sends a message to the window of the target thread
//!   and the target runs it as a thread of its own when it is
//!   interruptible; `SendMessage` waits for the answer and `PostMessage`
//!   does not. In this tree the ask goes to the inbox of the record, and
//!   the target serves it at its points of interruption, where it runs the
//!   callbacks that were posted to it.
//!
//! A thread runs a whole script on a real thread of the machine with a
//! runtime and a desktop of its own, and the settings of a script are the
//! thread's own (`settings.rs`).
//!
//! The pointers of the fork are the handles of the tree (the decision D2):
//! `ahkFindFunc` answers a handle that names a function, `ahkgetvar` with
//! `getVar` answers a handle that names a variable, and the "pointer of a
//! line" of `addScript` and `ahkExecuteLine` answers a handle that names a
//! line of the script.

// The names of the phase H5 are wired into the dialect: `AhkThread` and
// `NewThread` are built-ins of the two gates (in `crate::h`), the members of
// the control object and of the object of a thread are answered in
// `crate::h::control`, and the items below are the engine they call. The
// items the two gates do not call yet -- the ones of `ahkdll`, of
// `ahktextdll` and of `ahkReload`, whose answers were not measured -- are
// kept whole for the phase that carries them.
#![allow(dead_code)]

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::Node;
use crate::h::handles;
use crate::runtime::{Flow, Reference, Route, Runtime, RuntimeError, RuntimeFailure, Scope, Value};

/// The hidden property of an object that controls a thread: the number of
/// the thread, and 0 for the one the script runs on.
pub(crate) const THE_TARGET: &str = "\u{1}ahk h thread";

/// The hidden property that says whether the object controls a thread the
/// script made (1) or is the `AhkExported()` of the executable (0): the
/// second has no `ahkdll`, no `ahktextdll`, no `ahkReady`, no `ahkReload`,
/// no `ahkTerminate` and no `ahkIsUnicode`, and it has the two calls with
/// the parameters of any type.
pub(crate) const THE_KIND: &str = "\u{1}ahk h kind";

/// The object answers the exports of the executable (`AhkExported()`).
pub(crate) const THE_EXPORTED: i64 = 0;

/// The object controls a thread the script made (`AhkThread`, `NewThread`).
pub(crate) const A_THREAD: i64 = 1;

/// The script an empty thread runs: the page of `AhkThread`.
pub(crate) const AN_EMPTY_SCRIPT: &str = "#Persistent\n#NoTrayIcon\n";

/// The script an empty thread of the v2-H runs: the empty text.
///
/// WHY it is not the one of the v1: `#Persistent` is not a directive of
/// the v2-H (measured: the thread of a script that carries it answers
/// "This line does not contain a recognized action" at that line), and the
/// export `NewThread` takes the text `Persistent` when the script it is
/// given is empty -- a thread of the empty text answered the id 31624 on
/// the release. The library also puts a line before the script when the
/// `Wait` is not 0, so a script of the v2-H that begins with a directive
/// does not load in the thread at all.
pub(crate) const AN_EMPTY_SCRIPT_OF_THE_V2: &str = "";

/// The title a thread is given when none was given: the page of `NewThread`.
pub(crate) const A_DEFAULT_TITLE: &str = "AutoHotkey";

/// The number of the thread an object controls, when the object is a
/// control object; nothing when it is any other value.
pub(crate) fn the_target_of(value: &Value) -> Option<i64> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.class != "object" {
        return None;
    }
    match object.value_of(THE_TARGET) {
        Some(Value::Int(target)) => Some(target),
        _ => None,
    }
}

/// The kind of the control object: the exports of the executable (0) or a
/// thread (1). The kind is read out of the object, and it is 1 when the
/// object was made without it.
pub(crate) fn the_kind_of(value: &Value) -> i64 {
    let Value::Object(object) = value else {
        return 1;
    };
    match object.borrow().value_of(THE_KIND) {
        Some(Value::Int(kind)) => kind,
        _ => 1,
    }
}

/// The object that controls the thread of this number.
pub(crate) fn the_control_object(target: i64, kind: i64) -> Value {
    crate::classes::object_with(
        "object",
        vec![(THE_TARGET, Value::Int(target)), (THE_KIND, Value::Int(kind))],
    )
}

/// The text of an argument that is there; nothing when it is omitted.
pub(crate) fn the_optional_text(values: &[Value], index: usize) -> Option<String> {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(value) => Some(value.to_text()),
    }
}

/// The number of an argument that is there; nothing when it is omitted.
fn the_optional_number(values: &[Value], index: usize) -> Option<f64> {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(value) => value.to_number(),
    }
}

/// Whether the text is the name of a variable of a script.
pub(crate) fn is_a_name_of_a_variable(name: &str) -> bool {
    let mut letters = name.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_alphanumeric() || letter == '_')
}

/// The command line of a thread as its parameters: the words separated by
/// spaces, and a word in quotes keeps its spaces.
pub(crate) fn the_parameters_of_a_command_line(command_line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut open = false;
    for letter in command_line.chars() {
        match letter {
            '"' => {
                quoted = !quoted;
                open = true;
            }
            _ if quoted => {
                word.push(letter);
                open = true;
            }
            ' ' | '\t' if open => {
                words.push(core::mem::take(&mut word));
                open = false;
            }
            ' ' | '\t' => {}
            _ => {
                word.push(letter);
                open = true;
            }
        }
    }
    if open {
        words.push(word);
    }
    words
}

/// The answer of a function of the fork as text: a number is its digits,
/// a text is itself, and anything else is the empty text.
pub(crate) fn the_answer_as_text(value: &Value) -> String {
    match value {
        Value::Int(_) | Value::Float(_) | Value::Text(_) => value.to_text(),
        _ => String::new(),
    }
}

/// The reason of a name of the threads on a target that has no threads.
pub(crate) fn the_threads_need_the_std() -> RuntimeError {
    RuntimeError {
        message: "the threads of the AHK_H need the std of the tree".to_string(),
        line: 0,
    }
}

/// The reason of a call on a desktop that cannot start a thread.
fn the_thread_was_not_started(reason: String, line: u32) -> RuntimeError {
    RuntimeError { message: reason, line }
}

/// The message of a failure of the runtime, the way the report of a run
/// writes it.
pub(crate) fn the_reason_of(failure: &RuntimeFailure) -> String {
    match failure {
        RuntimeFailure::Error(error) | RuntimeFailure::Detailed(error, _)
        | RuntimeFailure::Fatal(error) => error.message.clone(),
        other => crate::runtime::the_message_of(other),
    }
}

// ---- what a runtime does on its own thread ---------------------------------

/// The number of the parameters a call of `ahkFunction` carries: the ten
/// of the export of the fork.
pub(crate) const THE_PARAMETERS_OF_A_CALL: usize = 10;

/// The parameters a call of `ahkFunction` makes out of the ones it was
/// given, and nothing when the function requires more than the ten the
/// fork carries.
///
/// **Measured on the binary of the v1-H** (through the library of the fork,
/// `Compiler\Lib\AhkExported.ahk`): a parameter that was not given is an
/// empty text -- `ahkFunction("k","1")` on `k(a, b, c)` answered `1//` --
/// and an empty text that was given is a parameter like any other --
/// `ahkFunction("k","1","","3")` answered `1//3`. A function of eleven
/// parameters is not called: `ahkFunction("m","1")` on
/// `m(a1 .. a11)` answered the empty text, and the thread of the target
/// reported "Too few parameters passed to function. / Specifically: m".
pub(crate) fn the_parameters_of_a_call(
    values: Vec<Value>,
    required: usize,
) -> Option<Vec<Value>> {
    if required > THE_PARAMETERS_OF_A_CALL {
        return None;
    }
    let mut values = values;
    values.truncate(THE_PARAMETERS_OF_A_CALL);
    while values.len() < required {
        values.push(Value::Text(String::new().into()));
    }
    Some(values)
}

/// Call a function of the script and answer what it answered, as text
/// (`ahkFunction`); the parameters of any type when `typed` (`_ahkFunction`).
///
/// The fork answers the empty text when the function is not found and when
/// the function fails; the failure is shown in the thread of the target, and
/// here it is the reason of the `Err`. A function that requires more than
/// the ten parameters of the export is not called, and its reason is the
/// one the fork reports.
pub(crate) fn call_a_function(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
    typed: bool,
) -> Result<String, String> {
    let Some(required) = rt.the_required_parameters_of(name) else {
        return Err(String::new());
    };
    let values: Vec<Value> = values
        .iter()
        .map(|value| {
            if typed {
                value.clone()
            } else {
                Value::Text(value.to_text().into())
            }
        })
        .collect();
    let Some(values) = the_parameters_of_a_call(values, required) else {
        return Err(format!(
            "Too few parameters passed to function.\n     Specifically: {name}"
        ));
    };
    match rt.call_named(name, &values, 0, Route::Written) {
        Ok(answer) => Ok(the_answer_as_text(&answer)),
        Err(RuntimeFailure::Flow(Flow::Return(answer))) => {
            Ok(the_answer_as_text(&answer.unwrap_or(Value::Unset)))
        }
        Err(failure) => Err(the_reason_of(&failure)),
    }
}

/// Whether the statement is a line that runs when it is reached: a
/// definition and a label are not.
fn line_runs(line: &Node) -> bool {
    !matches!(
        line,
        Node::FunctionDef(..) | Node::Label { .. }
    )
}

/// Run lines of the script as a thread of their own, until a `return` or
/// the end (`until` is the first line that does not run), or the first one
/// alone (`one`). A `return` ends the lines and is not a failure.
pub(crate) fn run_lines(
    rt: &mut Runtime<'_>,
    lines: &[Node],
    until: Option<usize>,
    one: bool,
) -> Result<(), RuntimeFailure> {
    let priority = rt.the_thread_state().priority;
    rt.a_thread_starts(priority);
    let mut outcome = Ok(());
    for (index, line) in lines.iter().enumerate() {
        if until.is_some_and(|end| index >= end) {
            break;
        }
        if !line_runs(line) {
            continue;
        }
        match rt.execute(line) {
            Ok(()) => {}
            Err(RuntimeFailure::Flow(Flow::Return(_))) => break,
            Err(failure) => {
                outcome = Err(failure);
                break;
            }
        }
        if one {
            break;
        }
    }
    rt.a_thread_ends();
    outcome
}

/// Add code to the script that runs and answer the handle of its first
/// line, and 0 when the code does not compile (`addScript`, `addFile`).
///
/// `wait` is the `WaitExecute` of the fork: 0 adds the code and does not
/// run it, 1 runs it and waits for it, and any other number posts it.
pub(crate) fn add_code(rt: &mut Runtime<'_>, code: &str, wait: i64) -> i64 {
    let lines = match crate::parser::parse_with(code, rt.dialect()) {
        Ok(lines) => lines,
        Err(_) => return 0,
    };
    let first = rt.the_code_is_added(&lines);
    let last = rt.the_count_of_the_lines();
    match wait {
        0 => {}
        1 => {
            let _ = run_lines(rt, &rt.the_lines()[first..last], None, false);
        }
        _ => rt.the_lines_are_posted(first, last, false),
    }
    (first + 1) as i64
}

/// Execute the script from a line (`ahkExecuteLine`), and answer the handle
/// of the next line; 0 when there is no such line.
///
/// The mode of the fork: 0 does not execute and answers the next line, 1
/// runs until a `return`, and 3 runs the first line alone. `wait` makes the
/// call wait for the end; without it the lines are posted.
pub(crate) fn execute_a_line(rt: &mut Runtime<'_>, line: i64, mode: i64, wait: i64) -> i64 {
    let count = rt.the_count_of_the_lines();
    let index = if line <= 0 { 0 } else { line as usize - 1 };
    if index >= count {
        return 0;
    }
    if line <= 0 {
        return 1;
    }
    if mode != 0 {
        if wait != 0 {
            let _ = run_lines(rt, &rt.the_lines()[index..count], None, mode == 3);
        } else {
            rt.the_lines_are_posted(index, count, mode == 3);
        }
    }
    if index + 1 < count { (index + 2) as i64 } else { 0 }
}

/// Run a label of the script as the body of a hotkey (`ahkLabel`), now or
/// posted; 1 when the label is there and 0 when it is not.
pub(crate) fn run_a_label(rt: &mut Runtime<'_>, name: &str, nowait: bool) -> i64 {
    if !rt.has_label(name) {
        return 0;
    }
    if nowait {
        rt.the_label_is_posted(name.to_string());
    } else {
        let _ = rt.run_the_label(name);
    }
    1
}

/// Read a variable of the script (`ahkgetvar`): the empty text when the
/// name is not the name of a variable, when the variable has no value, and
/// when `get_var` is asked for a built-in variable; with `get_var` the
/// handle of the variable, the way `GetVar` answers it.
pub(crate) fn read_a_variable(rt: &mut Runtime<'_>, name: &str, get_var: bool) -> Value {
    if !is_a_name_of_a_variable(name) {
        return Value::Text(String::new().into());
    }
    if get_var {
        if crate::variables::is_built_in(name) {
            return Value::Text(String::new().into());
        }
        return the_handle_of_a_variable(rt, name);
    }
    if crate::variables::is_built_in(name) {
        // Measured on the binary of the v1-H: `ahkgetvar("A_AhkVersion",0,0)`
        // answers the version of the thread -- a built-in variable is read
        // like any other, and only its pointer is refused.
        return match crate::variables::lookup(name, rt) {
            Some(Ok(value)) => Value::Text(the_answer_as_text(&value).into()),
            _ => Value::Text(String::new().into()),
        };
    }
    match rt.lookup(name) {
        None | Some(Value::Unset) => Value::Text(String::new().into()),
        Some(value) => Value::Text(the_answer_as_text(&value).into()),
    }
}

/// The handle of a global variable of a script: the handle names the
/// variable, and it is not an address.
fn the_handle_of_a_variable(rt: &Runtime<'_>, name: &str) -> Value {
    let reference = rt.the_reference_of_a_variable(name);
    let scope = rt.the_kept_scope_of(&reference).unwrap_or(Scope::Global);
    handles::of_a_variable(Reference {
        scope,
        owner: None,
        scope_cell: rt.scope_cell_of(scope),
        ..reference
    })
}

/// The answer of `ahkassign` for a name: -1 when the name is a built-in
/// variable, which is read-only, and 0 for any other name.
///
/// **Measured on the binary of the v1-H**: `ahkassign("A_AhkVersion","x")`
/// answered -1 (4294967295 through the wrapper of the library, which reads
/// the answer as an unsigned number), and `ahkassign("1abc","x")` -- a name
/// that is not the name of a variable -- answered 0. Whether the fork
/// wrote the second one is not measured.
pub(crate) fn the_answer_of_an_assign(name: &str) -> i64 {
    if crate::variables::is_built_in(name) {
        -1
    } else {
        0
    }
}

/// Write a variable of the script (`ahkassign`): 0 when it was written and
/// -1 when the name is a built-in variable, which is read-only. The name
/// may be the handle `ahkgetvar` answered.
///
/// The name of the export is a text: a value of any other kind is its text.
pub(crate) fn write_a_variable(rt: &mut Runtime<'_>, name: &Value, written: &Value) -> i64 {
    if let Some(handles::TheNamed::Variable(reference)) = handles::the_named_of(name) {
        rt.write_reference(&Value::Reference(Box::new(reference)), written.clone());
        return 0;
    }
    let text = name.to_text();
    let answer = the_answer_of_an_assign(&text);
    if answer == 0 {
        rt.set_global(&text, written.clone());
    }
    answer
}

/// The pause the fork asks for.
///
/// Read in the source of the releases (`exports.cpp`, `ahkPause`): the v1-H
/// takes 1, "1" and "On" as pause, any other text as unpause, and the empty
/// text as a question only; the v2-H pauses when the script is not paused
/// and 1, "1" or "On" is asked, and unpauses in every other case when the
/// script is paused -- so "On" twice unpauses.
pub(crate) fn the_pause_asked(asked: &str, paused: bool, the_v1: bool) -> Option<bool> {
    let on = asked == "1" || asked.eq_ignore_ascii_case("on");
    if the_v1 {
        if asked.is_empty() {
            None
        } else {
            Some(on)
        }
    } else if !paused {
        on.then_some(true)
    } else {
        Some(false)
    }
}

/// Change the pause of the script the way `ahkPause` does, and answer
/// whether it is paused.
pub(crate) fn pause_the_script(rt: &mut Runtime<'_>, asked: &str, the_v1: bool) -> i64 {
    let paused = rt.is_paused();
    if let Some(wanted) = the_pause_asked(asked, paused, the_v1)
        && wanted != paused
    {
        rt.set_paused(wanted);
    }
    i64::from(rt.is_paused())
}

/// Post the call of a function (`ahkPostFunction`): 0 when it was posted
/// and -1 when there is no such function or the parameters are too few.
pub(crate) fn post_a_function(rt: &mut Runtime<'_>, name: &str, values: &[Value]) -> i64 {
    let Some(required) = rt.the_required_parameters_of(name) else {
        return -1;
    };
    if values.len() < required {
        return -1;
    }
    rt.the_call_is_posted(name.to_string(), values.to_vec());
    0
}

/// What was posted to a thread and waits for a point of interruption.
#[derive(Debug, Default)]
pub(crate) struct ThePosted {
    /// The calls of `ahkPostFunction`.
    pub calls: Vec<(String, Vec<Value>)>,
    /// The lines of an `addScript` or of an `ahkExecuteLine` that do not
    /// wait: the first line, the first one that does not run, and whether
    /// the first one runs alone.
    pub lines: Vec<(usize, usize, bool)>,
    /// The labels of an `ahkLabel` that does not wait.
    pub labels: Vec<String>,
}

/// The reason of a library for a thread: the thread runs in the process of
/// the script, and there is no AutoHotkey.dll to load.
pub(crate) fn the_reason_of_a_library() -> &'static str {
    "the thread of this tree runs in the process of the script: there is no AutoHotkey.dll to load, and the library is not a parameter here"
}

/// Run what was posted to the thread: each one is a thread of its own.
pub(crate) fn run_what_was_posted(rt: &mut Runtime<'_>) -> Result<(), RuntimeFailure> {
    let posted = core::mem::take(&mut *rt.h_posted.borrow_mut());
    let mut outcome = Ok(());
    for (name, values) in posted.calls {
        let priority = rt.the_thread_state().priority;
        rt.a_thread_starts(priority);
        let answer = rt.call_named(&name, &values, 0, Route::Written);
        rt.a_thread_ends();
        outcome = answer.map(|_| ());
        if outcome.is_err() {
            break;
        }
    }
    if outcome.is_ok() {
        let lines = rt.the_lines();
        for (first, last, one) in posted.lines {
            if let Err(failure) = run_lines(rt, &lines[first.min(lines.len())..last.min(lines.len())], None, one)
                && !matches!(failure, RuntimeFailure::Flow(Flow::Return(_)))
            {
                outcome = Err(failure);
                break;
            }
        }
    }
    if outcome.is_ok() {
        for name in posted.labels {
            if let Err(failure) = rt.run_the_label(&name) {
                outcome = Err(failure);
                break;
            }
        }
    }
    outcome
}

#[cfg(feature = "std")]
pub mod live {
    //! The threads of the AHK_H on the threads of the machine.
    use super::*;
    use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
    use alloc::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
    use std::sync::{Condvar, Mutex, RwLock};

    use crate::desktop::SharedGlobals;

    /// A script a thread runs.
    #[derive(Debug, Clone)]
    pub struct TheScript {
        /// The text of the script, or the path of the file when
        /// `is_file` is set.
        pub text: String,
        pub is_file: bool,
        pub args: Vec<String>,
        pub title: String,
    }

    /// An ask of another thread: what the target runs when it reaches a
    /// point of interruption, and where the answer goes (`None` when the
    /// ask was posted).
    pub enum TheAsk {
        Call {
            name: String,
            values: Vec<Value>,
            typed: bool,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        Exec {
            code: String,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        AddScript {
            code: String,
            wait: i64,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        ExecuteLine {
            line: i64,
            mode: i64,
            wait: i64,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        Label {
            name: String,
            nowait: bool,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        /// Read a variable of the target, the built-in ones included: the
        /// v1-H answers them through `ahkgetvar` of a thread, where the
        /// v2-H answers the empty text.
        GetVar {
            name: String,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        /// Read or write a global of the target through the proxy of the
        /// decision D6 (`ThreadObj`, `A_ParentThread`): the property syntax
        /// of the fork is the globals of the script of the target, and a
        /// name the target does not have is refused.
        Global {
            name: String,
            write: Option<Value>,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        /// Read a property of an object the target shares, write one, or
        /// call a method of it (`ObjShare`).
        Shared {
            place: u64,
            name: String,
            write: Option<Value>,
            values: Option<Vec<Value>>,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
        /// Call a function of the target and answer the value it answered
        /// (the `.Call` of the proxy of the decision D6): the reason of the
        /// fork when the function is not there.
        CallValue {
            name: String,
            values: Vec<Value>,
            reply: Option<std::sync::mpsc::Sender<Result<Value, String>>>,
        },
    }

    impl TheAsk {
        /// Where the answer goes.
        fn the_reply(&self) -> Option<&std::sync::mpsc::Sender<Result<Value, String>>> {
            match self {
                TheAsk::Call { reply, .. }
                | TheAsk::Exec { reply, .. }
                | TheAsk::AddScript { reply, .. }
                | TheAsk::ExecuteLine { reply, .. }
                | TheAsk::Label { reply, .. }
                | TheAsk::GetVar { reply, .. }
                | TheAsk::Global { reply, .. }
                | TheAsk::Shared { reply, .. }
                | TheAsk::CallValue { reply, .. } => reply.as_ref(),
            }
        }
    }

    /// What a thread of the AHK_H is to the other threads.
    pub struct TheThread {
        /// The number that names the thread: 0 is the one the script runs
        /// on, and the ones the script made count from 1.
        pub number: u64,
        /// The id of the main thread of the script, the way the machine
        /// numbers its threads.
        pub main_id: i64,
        /// The id of the thread of the machine, when its desktop says it.
        pub id_of_the_machine: AtomicI64,
        /// The script is loaded and no code is being added to it
        /// (`ahkReady`).
        pub ready: AtomicBool,
        /// The thread runs a script.
        pub alive: AtomicBool,
        /// Whether the script is paused (`ahkPause`).
        pub paused: AtomicBool,
        /// The thread was asked to stop (`ahkTerminate`).
        pub exit_asked: AtomicBool,
        /// The thread was asked to run its script again (`ahkReload`).
        pub reload_asked: AtomicBool,
        /// How many scripts the thread began: `ahkdll` and `ahktextdll`
        /// wait for the one they asked for, and not for the one before.
        pub generation: AtomicU64,
        /// The script the thread was given and did not start yet, and the
        /// one `ahkdll` or `ahktextdll` asked it to run instead.
        pub next_script: Mutex<Option<TheScript>>,
        /// The globals of the thread: the runtime mirrors every write of a
        /// global into it, and the other threads read it and write it
        /// behind the lock.
        pub globals: SharedGlobals,
        /// The functions of the script by their name in the lower case,
        /// with the number of the parameters each one requires; and its
        /// labels. They are published when the script loads and when code
        /// is added, so the direct asks answer at once.
        pub functions: RwLock<BTreeMap<String, usize>>,
        pub labels: RwLock<BTreeSet<String>>,
        /// The asks of the other threads.
        pub inbox: Mutex<VecDeque<TheAsk>>,
        /// The title of the thread, the one `NewThread` and `AhkThread`
        /// were given.
        pub title: Mutex<String>,
        /// Why the script of the thread did not load.
        pub failure: Mutex<Option<String>>,
        /// The thread began a script of its own: a thread that was asked
        /// for and never began is not one the exports answer.
        pub started: AtomicBool,
        /// No thread was started at all: the call of `AhkThread` whose first
        /// parameter is a number answers the exports of a module that runs
        /// nothing.
        pub no_thread: bool,
        /// What the thread wrote to its output, in order.
        pub output: Mutex<Vec<String>>,
        /// The message of the failure that stopped the thread.
        pub error: Mutex<Option<String>>,
        /// The record of the thread that made this one: the proxy of
        /// `A_ParentThread` stands for it.
        pub parent: Mutex<Option<Arc<Self>>>,
        /// The objects this thread shares with the other threads
        /// (`ObjShare`), by the place each one takes.
        pub shared: Mutex<BTreeMap<u64, Value>>,
        /// The place the next shared object takes.
        pub next_shared: AtomicU64,
        /// The critical objects of the run (`CriticalObject`), by the number
        /// that names each one: the record of the thread that runs the script
        /// holds them, so that the threads it makes reach them as well, and
        /// nothing of a run is a static of the process.
        pub critical_objects: Mutex<BTreeMap<i64, crate::h::critical::TheCriticalObject>>,
        /// The number of the next critical object.
        pub next_critical: AtomicI64,
        told: Condvar,
    }

    /// The threads the scripts of the process made, and the record of the
    /// script that runs on the main thread.
    static THE_THREADS: std::sync::LazyLock<Mutex<Vec<Arc<TheThread>>>> =
        std::sync::LazyLock::new(|| Mutex::new(Vec::new()));

    /// The number of the next thread.
    static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

    impl TheThread {
        /// The record of the main thread: the one the script runs on.
        pub fn the_main(globals: SharedGlobals, main_id: i64) -> Arc<Self> {
            let thread = Arc::new(Self::made(
                0,
                main_id,
                main_id,
                globals,
                String::new(),
                true,
                false,
            ));
            let mut threads = THE_THREADS.lock().unwrap_or_else(|error| error.into_inner());
            // The record of the main thread is one for the thread of the
            // machine that runs the script: a run that begins again on that
            // thread replaces the one before it, and asks the threads of
            // the run before it to stop. A run on another thread of the
            // machine keeps its own records.
            for other in threads
                .iter()
                .filter(|other| other.number != 0 && other.main_id == main_id)
            {
                other.exit_asked.store(true, Ordering::Relaxed);
            }
            threads.retain(|other| {
                other.main_id != main_id
                    || (Arc::strong_count(other) > 1 && other.alive.load(Ordering::Relaxed))
            });
            threads.retain(|other| other.number != 0 || other.main_id != main_id);
            threads.push(thread.clone());
            thread
        }

        /// The record of a thread the script makes.
        ///
        /// The thread has globals of its own: its table is new and empty,
        /// and the one of the thread that makes it is not shared with it.
        pub fn a_new_one(main: &Arc<Self>, title: String) -> Arc<Self> {
            Self::a_record(main, title, false)
        }

        /// The record of a call that starts no thread: the exports of a
        /// module that runs nothing, which is what `AhkThread` answers when
        /// its first parameter is a number.
        pub fn a_record_of_no_thread(main: &Arc<Self>) -> Arc<Self> {
            Self::a_record(main, String::new(), true)
        }

        fn a_record(main: &Arc<Self>, title: String, no_thread: bool) -> Arc<Self> {
            let number = NEXT_NUMBER.fetch_add(1, Ordering::Relaxed);
            let globals: SharedGlobals = std::sync::Arc::new(std::sync::Mutex::new(BTreeMap::new()));
            let thread = Arc::new(Self::made(
                number,
                main.main_id,
                0,
                globals,
                title,
                // A thread the script asked for is expected to run: the
                // record says so from the start, so that a call that waits
                // for it to begin waits for the start and not for an end
                // that is not there yet.
                !no_thread,
                no_thread,
            ));
            let mut threads = THE_THREADS.lock().unwrap_or_else(|error| error.into_inner());
            // The thread that made this one is the parent of it: the proxy
            // of `A_ParentThread` stands for the record of that thread.
            *thread
                .parent
                .lock()
                .unwrap_or_else(|error| error.into_inner()) = Some(main.clone());
            // The record of a thread stays for as long as the run that made
            // it: the object of a thread that ended answers `ahkReady` 0 and
            // an empty `ahkgetvar`, and the report of the run carries it.
            // The records of a run that ended are let go when the thread of
            // the machine that ran it begins again (`the_main`).
            threads.push(thread.clone());
            thread
        }

        fn made(
            number: u64,
            main_id: i64,
            id_of_the_machine: i64,
            globals: SharedGlobals,
            title: String,
            alive: bool,
            no_thread: bool,
        ) -> Self {
            // The record of the main thread runs already; the record of a
            // thread the script made begins to run when its script does.
            let started = number == 0;
            Self {
                number,
                main_id,
                id_of_the_machine: AtomicI64::new(id_of_the_machine),
                ready: AtomicBool::new(started),
                alive: AtomicBool::new(alive),
                paused: AtomicBool::new(false),
                exit_asked: AtomicBool::new(false),
                reload_asked: AtomicBool::new(false),
                generation: AtomicU64::new(0),
                next_script: Mutex::new(None),
                globals,
                functions: RwLock::new(BTreeMap::new()),
                labels: RwLock::new(BTreeSet::new()),
                inbox: Mutex::new(VecDeque::new()),
                title: Mutex::new(title),
                failure: Mutex::new(None),
                started: AtomicBool::new(started),
                no_thread,
                output: Mutex::new(Vec::new()),
                error: Mutex::new(None),
                parent: Mutex::new(None),
                shared: Mutex::new(BTreeMap::new()),
                next_shared: AtomicU64::new(1),
                critical_objects: Mutex::new(BTreeMap::new()),
                next_critical: AtomicI64::new(1),
                told: Condvar::new(),
            }
        }

        /// Say that a script of the thread began to run.
        pub fn it_started(&self) {
            self.generation.fetch_add(1, Ordering::Relaxed);
            self.started.store(true, Ordering::Relaxed);
            self.ready.store(true, Ordering::Relaxed);
            drop(self.inbox.lock().unwrap_or_else(|error| error.into_inner()));
            self.told.notify_all();
        }

        /// Wait until the thread answers the question, for at most the
        /// milliseconds given (`u64::MAX` is for ever); answer whether it
        /// did.
        pub fn wait_until(&self, millis: u64, answered: impl Fn(&Self) -> bool) -> bool {
            let lock = self.inbox.lock().unwrap_or_else(|error| error.into_inner());
            // The thread tells that it began, that it ended and that it
            // failed to load; a waiter wakes for each of them.
            let outcome = if millis == u64::MAX {
                self.told.wait_while(lock, |_| !answered(self)).is_ok()
            } else {
                self.told
                    .wait_timeout_while(
                        lock,
                        std::time::Duration::from_millis(millis),
                        |_| !answered(self),
                    )
                    .is_ok()
            };
            outcome && answered(self)
        }

        /// Wait for the script of the thread to begin, the way the `Wait`
        /// of `NewThread` does; answer whether it began. A thread that
        /// failed to load answers that it did not begin.
        ///
        /// **Measured on the release of the v2-H** (`probe-h2-wait-bounded`
        /// and `probe-h2-wait-forever`, `violations=0`): the library puts
        /// `SetEvent(<handle>)` before the script of the thread and waits for
        /// it, so the call answers when the thread ran that line -- a thread
        /// whose script loads answers in 16 ms, a thread whose script does
        /// not load answers the id 0 when a bounded wait ends (2000 ms for a
        /// wait of 1000 ms) and never began, and with the default wait the
        /// caller waits for ever. The fork never tells a caller that a
        /// thread which did not begin started.
        ///
        /// The wait ends when the thread began, when it failed to load and
        /// when it died; the answer is whether it began, which is what
        /// `started` says and which stays true for a thread whose script
        /// ended.
        pub fn wait_for_the_start(&self, millis: u64) -> bool {
            self.wait_until(millis, |thread| {
                thread.started.load(Ordering::Relaxed)
                    || thread.failure.lock().unwrap_or_else(|error| error.into_inner()).is_some()
                    || !thread.alive.load(Ordering::Relaxed)
            });
            self.started.load(Ordering::Relaxed)
        }

        /// Wait for the thread to end, for at most the milliseconds given;
        /// answer whether it ended.
        pub fn wait_for_the_end(&self, millis: u64) -> bool {
            self.wait_until(millis, |thread| !thread.alive.load(Ordering::Relaxed))
        }

        /// Put an ask in the inbox.
        pub fn ask(&self, ask: TheAsk) {
            self.inbox
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .push_back(ask);
        }

        /// The handle of the thread, the way the fork answers it after
        /// `ahkdll` and `ahktextdll`: not 0.
        pub fn the_handle(&self) -> i64 {
            (self.number as i64) | (1 << 40)
        }

        /// The number of the parameters a function of the script requires,
        /// when the script has it.
        pub fn the_required_parameters(&self, name: &str) -> Option<usize> {
            self.functions
                .read()
                .unwrap_or_else(|error| error.into_inner())
                .get(&name.to_lowercase())
                .copied()
        }

        /// Whether the script has the label.
        pub fn has_label(&self, name: &str) -> bool {
            self.labels
                .read()
                .unwrap_or_else(|error| error.into_inner())
                .contains(&name.to_lowercase())
        }

        /// The threads this one made that are still alive: the ones of the
        /// script whose main thread is the one of this record.
        pub fn the_threads_it_made(&self) -> Vec<Arc<TheThread>> {
            THE_THREADS
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .iter()
                .filter(|other| {
                    other.number != 0
                        && other.main_id == self.main_id
                        && other.alive.load(Ordering::Relaxed)
                })
                .cloned()
                .collect()
        }

        /// Ask the threads this one made to stop: the way the threads of a
        /// process end with it.
        pub fn stop_the_threads_it_made(&self) {
            let made: Vec<Arc<TheThread>> = THE_THREADS
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .iter()
                .filter(|other| other.number != 0 && other.main_id == self.main_id)
                .cloned()
                .collect();
            for other in made {
                other.exit_asked.store(true, Ordering::Relaxed);
                // The thread wakes at its next point of interruption.
                drop(other.inbox.lock().unwrap_or_else(|error| error.into_inner()));
                other.told.notify_all();
            }
        }

        /// The records of the threads this one made, in the order they were
        /// made: the ones that ended are in it as well as the ones that run.
        pub fn the_records_it_made(&self) -> Vec<Arc<TheThread>> {
            THE_THREADS
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .iter()
                .filter(|other| other.number != 0 && other.main_id == self.main_id)
                .cloned()
                .collect()
        }

        /// Wait for the threads this one made to end, for at most the
        /// milliseconds given for each of them.
        ///
        /// The tree never waits for ever: a thread that does not end is left
        /// to the end of the process, and the run goes on.
        pub fn wait_for_the_threads_it_made_to_end(&self, millis: u64) {
            for other in self.the_records_it_made() {
                if other.no_thread {
                    continue;
                }
                other.wait_for_the_end(millis);
            }
        }

        /// The threads this one made, the way the report of a run carries
        /// them (the decision D4): the number that names the thread, the
        /// title it was given, whether it still runs, what it wrote and why
        /// it stopped.
        pub fn the_threads_of_the_report(&self) -> Vec<crate::report::TheThreadOfTheReport> {
            self.the_records_it_made()
                .into_iter()
                .enumerate()
                .map(|(index, other)| crate::report::TheThreadOfTheReport {
                    // The threads the script made count from 1 in the run
                    // that made them.
                    id: index as i64 + 1,
                    title: other
                        .title
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .clone(),
                    alive: other.alive.load(Ordering::Relaxed),
                    output: other
                        .output
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .clone(),
                    error: other.the_error(),
                })
                .collect()
        }

        /// The threads this one made at the end of the run: whether each of
        /// them still ran when the run ended is read first, the threads are
        /// then asked to stop and waited for a bounded time, and what they
        /// wrote and why they stopped is read after that -- a thread writes
        /// its output to the report of its own run, which ends with it.
        pub fn the_threads_of_the_report_at_the_end(
            &self,
        ) -> Vec<crate::report::TheThreadOfTheReport> {
            let alive: Vec<bool> = self
                .the_records_it_made()
                .iter()
                .map(|other| other.alive.load(Ordering::Relaxed))
                .collect();
            self.stop_the_threads_it_made();
            self.wait_for_the_threads_it_made_to_end(THE_WAIT_OF_AN_END);
            let mut threads = self.the_threads_of_the_report();
            for (thread, alive) in threads.iter_mut().zip(alive) {
                thread.alive = alive;
            }
            threads
        }

        /// Why the thread stopped: the failure of its run, or the reason its
        /// script did not load.
        pub fn the_error(&self) -> Option<String> {
            if let Some(error) = self
                .error
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone()
            {
                return Some(error);
            }
            self.failure
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone()
        }

        /// Whether the thread began a script and still runs.
        pub fn it_runs(&self) -> bool {
            self.started.load(Ordering::Relaxed) && self.alive.load(Ordering::Relaxed)
        }

        /// Ask the thread to stop (`ahkTerminate`, `ahkterminate`): the
        /// thread ends at its next point of interruption.
        pub fn ask_it_to_stop(&self) {
            self.exit_asked.store(true, Ordering::Relaxed);
            drop(self.inbox.lock().unwrap_or_else(|error| error.into_inner()));
            self.told.notify_all();
        }
    }

    /// The milliseconds a call waits for the thread it asks to answer.
    ///
    /// The fork waits for the answer of the thread for ever (`SendMessage`),
    /// and the tree does not: an ask that is not answered in time is a
    /// thread that does not serve it, and the caller is told so.
    pub const THE_WAIT_OF_AN_ASK: u64 = 5_000;

    /// The milliseconds a call waits for a thread to begin.
    ///
    /// The `Wait` of `NewThread` waits for the thread without an end in the
    /// fork; the tree waits for the start of the record and goes on.
    pub const THE_WAIT_OF_A_START: u64 = 5_000;

    /// The milliseconds a run waits for each of the threads it made to end.
    pub const THE_WAIT_OF_AN_END: u64 = 2_000;

    /// Start a thread of the AHK_H from a script, in the process of the
    /// script: the record of the thread.
    ///
    /// The desktop of the caller starts the thread of the machine; a desktop
    /// that cannot leaves the record with the reason, and the object of the
    /// thread refuses its exports instead of crashing the way the fork does.
    pub fn start_a_thread(
        rt: &mut Runtime<'_>,
        script: TheScript,
        wait: bool,
    ) -> Arc<TheThread> {
        let main = rt.the_h_thread();
        let thread = TheThread::a_new_one(&main, script.title.clone());
        let dialect = rt.dialect().the_name_to_parse_again();
        if let Err(reason) = rt
            .desktop()
            .start_a_thread_of_the_ahk_h(thread.clone(), script, dialect)
        {
            // A desktop that cannot start a thread leaves the record with
            // the reason, and the object of the thread refuses its exports
            // instead of crashing the way the fork does.
            *thread.failure.lock().unwrap_or_else(|error| error.into_inner()) = Some(reason);
            thread.alive.store(false, Ordering::Relaxed);
        } else if wait {
            thread.wait_for_the_start(THE_WAIT_OF_A_START);
        }
        thread
    }

    /// Ask a thread to run something and wait for its answer, for at most
    /// [`THE_WAIT_OF_AN_ASK`] milliseconds; nothing when the thread is not
    /// there to answer.
    fn ask(
        thread: &Arc<TheThread>,
        make: impl FnOnce(std::sync::mpsc::Sender<Result<Value, String>>) -> TheAsk,
    ) -> Option<Result<Value, String>> {
        if !thread.it_runs() {
            return None;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        thread.ask(make(sender));
        receiver
            .recv_timeout(std::time::Duration::from_millis(THE_WAIT_OF_AN_ASK))
            .ok()
    }

    /// Ask a thread to call a function of its script.
    pub fn call_a_function_of_a_thread(
        thread: &Arc<TheThread>,
        name: &str,
        values: Vec<Value>,
        typed: bool,
    ) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::Call {
            name: name.to_string(),
            values,
            typed,
            reply: Some(reply),
        })
    }

    /// Ask a thread to execute code in its script (`ahkExec`).
    pub fn exec_in_a_thread(thread: &Arc<TheThread>, code: &str) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::Exec {
            code: code.to_string(),
            reply: Some(reply),
        })
    }

    /// Ask a thread to add code to its script (`addScript`, `addFile`).
    pub fn add_script_to_a_thread(
        thread: &Arc<TheThread>,
        code: &str,
        wait: i64,
    ) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::AddScript {
            code: code.to_string(),
            wait,
            reply: Some(reply),
        })
    }

    /// Ask a thread to execute its script from a line (`ahkExecuteLine`).
    pub fn execute_a_line_of_a_thread(
        thread: &Arc<TheThread>,
        line: i64,
        mode: i64,
        wait: i64,
    ) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::ExecuteLine {
            line,
            mode,
            wait,
            reply: Some(reply),
        })
    }

    /// Ask a thread to run a label of its script (`ahkLabel`).
    pub fn run_a_label_of_a_thread(
        thread: &Arc<TheThread>,
        name: &str,
        nowait: bool,
    ) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::Label {
            name: name.to_string(),
            nowait,
            reply: Some(reply),
        })
    }

    /// Ask a thread for the value of one of its variables, the built-in
    /// ones included.
    pub fn read_a_variable_of_a_thread(
        thread: &Arc<TheThread>,
        name: &str,
    ) -> Option<Result<Value, String>> {
        ask(thread, |reply| TheAsk::GetVar {
            name: name.to_string(),
            reply: Some(reply),
        })
    }

    /// The threads the scripts of the process made that are still alive.
    pub fn the_live_threads() -> Vec<Arc<TheThread>> {
        THE_THREADS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .filter(|thread| thread.number != 0 && thread.alive.load(Ordering::Relaxed))
            .cloned()
            .collect()
    }

    /// A record by the number of its thread; nothing when there is none.
    pub fn the_thread_of(target: i64) -> Option<Arc<TheThread>> {
        THE_THREADS
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .find(|thread| thread.number as i64 == target)
            .cloned()
    }

    /// Run one ask in the runtime of the target, as a thread of its own,
    /// and send the answer.
    ///
    /// The record of the target is the one that serves the ask: the runtime
    /// has let its own record go while it serves.
    pub fn serve(rt: &mut Runtime<'_>, thread: &Arc<TheThread>, ask: TheAsk) {
        let answer: Result<Value, String> = match &ask {
            TheAsk::Call { name, values, typed, .. } => {
                call_a_function(rt, name, values, *typed).map(|text| Value::Text(text.into()))
            }
            TheAsk::Exec { code, .. } => Ok(Value::Int(exec(rt, code))),
            TheAsk::AddScript { code, wait, .. } => Ok(Value::Int(add_code(rt, code, *wait))),
            TheAsk::ExecuteLine { line, mode, wait, .. } => {
                Ok(Value::Int(execute_a_line(rt, *line, *mode, *wait)))
            }
            TheAsk::Label { name, nowait, .. } => Ok(Value::Int(run_a_label(rt, name, *nowait))),
            TheAsk::GetVar { name, .. } => Ok(read_a_variable(rt, name, false)),
            // The proxy of the decision D6: the globals of the script of the
            // target, and the objects it shares.
            TheAsk::Global { name, write, .. } => match write {
                Some(written) => crate::h::proxy::write_a_global_of_the_script(rt, name, written),
                None => crate::h::proxy::read_a_global_of_the_script(rt, name),
            },
            TheAsk::Shared { place, name, write, values, .. } => {
                crate::h::proxy::serve_a_shared(rt, thread, *place, name, write.as_ref(), values.as_deref())
            }
            TheAsk::CallValue { name, values, .. } => {
                crate::h::proxy::call_a_function_of_the_script(rt, name, values)
            }
        };
        if let Some(reply) = ask.the_reply() {
            let _ = reply.send(answer);
        }
    }

    /// Execute code in the script temporarily (`ahkExec`): 1 when the code
    /// compiled and ran, and 0 when it did not.
    pub fn exec(rt: &mut Runtime<'_>, code: &str) -> i64 {
        let lines = match crate::parser::parse_with(code, rt.dialect()) {
            Ok(lines) => lines,
            Err(_) => return 0,
        };
        // The functions of the code are collected, so that the code can
        // call them. The fork keeps them until the run ends and takes its
        // lines away after it; the tree keeps both for the script.
        let first = rt.the_code_is_added(&lines);
        let last = rt.the_count_of_the_lines();
        i64::from(run_lines(rt, &rt.the_lines()[first..last], None, false).is_ok())
    }

    /// Read a variable of the thread (`ahkgetvar` from another thread): a
    /// global out of its shared table, and a built-in variable the way the
    /// fork of the gate answers it.
    ///
    /// **Measured on the two releases** (`probe-h1-thread-vars` and
    /// `probe-h2-thread-vars`, both with `violations=0`): the v1-H reads the
    /// built-in variables of a thread -- `ahkgetvar("A_AhkVersion",0,0)`
    /// answered `1.1.37.02` -- and the v2-H answers the empty text for every
    /// one of them (`A_AhkVersion`, `A_ThreadID`, `A_MainThreadID`,
    /// `A_ScriptName`, `A_ScriptHwnd`). The pointer of a built-in variable
    /// is refused by both (`the_getvar_of_a_thread`), and a name that is not
    /// the name of a variable answers the empty text.
    pub fn read_a_global(thread: &Arc<TheThread>, name: &str, the_v1: bool) -> Value {
        if !is_a_name_of_a_variable(name) {
            return Value::Text(String::new().into());
        }
        if crate::variables::is_built_in(name) {
            if !the_v1 {
                return Value::Text(String::new().into());
            }
            // The v1-H reads the built-in variable of the thread, so the
            // thread is asked for it: a thread that is not there to answer
            // answers the empty text.
            return match read_a_variable_of_a_thread(thread, name) {
                Some(Ok(value)) => Value::Text(the_answer_as_text(&value).into()),
                _ => Value::Text(String::new().into()),
            };
        }
        let store = thread.globals.lock().unwrap_or_else(|error| error.into_inner());
        match store.get(&name.to_lowercase()) {
            None | Some(Value::Unset) => Value::Text(String::new().into()),
            Some(value) => Value::Text(the_answer_as_text(value).into()),
        }
    }

    /// Write a global of the thread in its shared table (`ahkassign` from
    /// another thread): 0 when it was written, and -1 when the name is a
    /// built-in variable, which is read-only.
    ///
    /// **Measured on the release of the v1-H** (`probe-h1-thread-vars`,
    /// `violations=0`): `ahkassign("1abc","x")` answered 0 -- a name that is
    /// not the name of a variable is not refused -- and
    /// `ahkassign("A_AhkVersion","x")` answered 4294967295, the -1 of the
    /// export read as an unsigned number by the wrapper of the library.
    ///
    /// The fork wrote the first one as well (the thread then read `1abc` as
    /// `x`); the tree answers the same 0 and does not write it, because it
    /// answers the empty text for the read of a name that is not the name of
    /// a variable (`the_getvar_of_a_thread`), and it writes nothing that it
    /// refuses to read.
    pub fn write_a_global(thread: &TheThread, name: &str, written: &Value) -> i64 {
        if crate::variables::is_built_in(name) {
            return -1;
        }
        if !is_a_name_of_a_variable(name) {
            return 0;
        }
        thread
            .globals
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(name.to_lowercase(), written.clone());
        0
    }

    /// Ask a thread to run a whole script instead of the one it runs, or to
    /// start the one it was prepared with (`ahkdll`, `ahktextdll`).
    pub fn the_next_script_is(thread: &TheThread, script: TheScript) {
        *thread.next_script.lock().unwrap_or_else(|error| error.into_inner()) = Some(script);
    }

    /// Run the scripts of a thread on the thread of the machine it was
    /// started on, until the script ends and nothing asks for another one.
    ///
    /// The desktop was made on this thread by the factory of the desktop of
    /// the script. The record says when the script began, and the runtime
    /// that runs it serves the inbox of the record at its points of
    /// interruption.
    pub fn run_the_thread(
        desktop: &mut dyn crate::runtime::Desktop,
        thread: Arc<TheThread>,
        first: TheScript,
        dialect_name: &'static str,
    ) {
        crate::runtime::enable_shared_cell_multithreading();
        thread.alive.store(true, Ordering::Relaxed);
        let dialect: &'static dyn crate::dialect::Dialect = match dialect_name {
            "h1" => crate::dialect::h1(),
            "h2" => crate::dialect::h2(),
            _ => crate::dialect::v2(),
        };
        let mut current = first;
        loop {
            thread.ready.store(false, Ordering::Relaxed);
            let text = if current.is_file {
                match desktop.read_file(&current.text) {
                    Ok(lines) => lines.join("\n"),
                    Err(reason) => {
                        *thread.failure.lock().unwrap_or_else(|error| error.into_inner()) =
                            Some(reason);
                        break;
                    }
                }
            } else {
                current.text.clone()
            };
            let statements = match crate::parser::parse_with(&text, dialect) {
                Ok(statements) => statements,
                Err(error) => {
                    *thread.failure.lock().unwrap_or_else(|error| error.into_inner()) =
                        Some(error.message);
                    break;
                }
            };
            // The id of the thread of the machine is kept from the moment its
            // script loaded: a thread whose script does not load answers the
            // id 0, the way the release of the v2-H answers it (measured), and
            // a thread that runs another script afterwards keeps the id it
            // has. The desktop is asked before the runtime takes it.
            if thread.id_of_the_machine.load(Ordering::Relaxed) == 0
                && let Ok(id) = desktop.the_current_thread_id()
            {
                thread.id_of_the_machine.store(id, Ordering::Relaxed);
            }
            let mut runtime = crate::runtime::Runtime::new(desktop, std::time::Duration::from_secs(3600))
                .with_no_budget(true)
                .with_dialect(dialect)
                .with_source(&text)
                .with_args(current.args.clone())
                .with_shared_globals(thread.globals.clone())
                .with_h_thread(thread.clone())
                .with_a_thread_of_the_ahk_h(true);
            if current.is_file {
                // A thread of a file reports the name of that file, the way
                // the v1-H does (measured: `A_ScriptName` of the thread is
                // the name of the file it runs).
                runtime = runtime.with_script_path(&current.text);
            }
            let report = runtime.run_as_a_thread_of_the_ahk_h(&statements);
            thread
                .output
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .extend(report.output.iter().cloned());
            if let Some(error) = report.error.clone() {
                *thread.error.lock().unwrap_or_else(|error| error.into_inner()) = Some(error);
            }
            let next = thread.next_script.lock().unwrap_or_else(|error| error.into_inner()).take();
            if let Some(next) = next {
                thread.exit_asked.store(false, Ordering::Relaxed);
                current = next;
                continue;
            }
            if thread.reload_asked.swap(false, Ordering::Relaxed) {
                thread.exit_asked.store(false, Ordering::Relaxed);
                continue;
            }
            break;
        }
        thread.ready.store(false, Ordering::Relaxed);
        thread.alive.store(false, Ordering::Relaxed);
        drop(thread.inbox.lock().unwrap_or_else(|error| error.into_inner()));
        thread.told.notify_all();
    }

    /// The asks of the other threads that a runtime whose thread it is
    /// serves: called at the points of interruption of the run.
    ///
    /// The flags of the record come first: a thread asked to stop, to run
    /// its script again, to run another script or to pause does it before
    /// any ask runs.
    pub fn the_asks_are_served(rt: &mut Runtime<'_>, thread: &Arc<TheThread>) {
        if thread.exit_asked.load(Ordering::Relaxed) {
            rt.exit_with(0);
            return;
        }
        if thread.next_script.lock().unwrap_or_else(|error| error.into_inner()).is_some() {
            rt.exit_with(0);
            return;
        }
        if thread.reload_asked.load(Ordering::Relaxed) {
            rt.ask_for_the_script_to_run_again();
            return;
        }
        if rt.is_paused() != thread.paused.load(Ordering::Relaxed) {
            rt.set_paused(thread.paused.load(Ordering::Relaxed));
        }
        let asks: Vec<TheAsk> = thread
            .inbox
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .drain(..)
            .collect();
        for ask in asks {
            let priority = rt.the_thread_state().priority;
            rt.a_thread_starts(priority);
            serve(rt, thread, ask);
            rt.a_thread_ends();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text value.
    fn text(value: &str) -> Value {
        Value::Text(value.into())
    }

    #[test]
    fn a_parameter_that_was_not_given_is_an_empty_text() {
        // Measured on the binary of the v1-H: `ahkFunction("k","1")` on
        // `k(a, b, c)` answered `1//`.
        let values = the_parameters_of_a_call(vec![text("1")], 3).expect("three parameters");
        assert_eq!(values, vec![text("1"), text(""), text("")]);
    }

    #[test]
    fn an_empty_text_that_was_given_is_a_parameter() {
        // Measured on the binary of the v1-H: `ahkFunction("k","1","","3")`
        // on `k(a, b, c)` answered `1//3` -- the empty text does not end the
        // parameters.
        let values =
            the_parameters_of_a_call(vec![text("1"), text(""), text("3")], 3).expect("three");
        assert_eq!(values, vec![text("1"), text(""), text("3")]);
    }

    #[test]
    fn a_function_of_more_than_ten_parameters_is_not_called() {
        // Measured on the binary of the v1-H: `ahkFunction("m","1")` on
        // `m(a1 .. a11)` answered the empty text, and the thread of the
        // target reported "Too few parameters passed to function."
        assert!(the_parameters_of_a_call(vec![text("1")], 11).is_none());
        assert!(the_parameters_of_a_call(vec![text("1")], 10).is_some());
    }

    #[test]
    fn a_call_carries_ten_parameters_at_most() {
        let given: Vec<Value> = (0..12).map(|index| text(&index.to_string())).collect();
        let values = the_parameters_of_a_call(given, 1).expect("one parameter");
        assert_eq!(values.len(), THE_PARAMETERS_OF_A_CALL);
    }

    #[test]
    fn a_built_in_variable_is_not_written() {
        // Measured on the binary of the v1-H: `ahkassign("A_AhkVersion","x")`
        // answered -1.
        assert_eq!(the_answer_of_an_assign("A_AhkVersion"), -1);
    }

    #[test]
    fn a_name_that_is_not_one_of_a_variable_is_written() {
        // Measured on the binary of the v1-H: `ahkassign("1abc","x")`
        // answered 0.
        assert_eq!(the_answer_of_an_assign("1abc"), 0);
        assert_eq!(the_answer_of_an_assign("myvar"), 0);
    }

    #[test]
    fn the_empty_script_of_the_v1_is_the_one_of_the_page_of_ahkthread() {
        // Measured on the release of the v1-H: `AhkThread("#Persistent`n
        // #NoTrayIcon")` started a thread that was ready and answered its
        // version and the handle of its window.
        assert_eq!(AN_EMPTY_SCRIPT, "#Persistent\n#NoTrayIcon\n");
    }

    #[test]
    fn the_empty_script_of_the_v2_is_the_empty_text() {
        // Measured on the release of the v2-H: a thread whose script
        // carries `#Persistent` does not load (the thread answers "This
        // line does not contain a recognized action" at that line), and a
        // thread of the empty text answers a real id -- the export takes
        // the text `Persistent` when the script it is given is empty.
        assert_eq!(AN_EMPTY_SCRIPT_OF_THE_V2, "");
        assert!(!AN_EMPTY_SCRIPT_OF_THE_V2.contains("#Persistent"));
        assert!(AN_EMPTY_SCRIPT.contains("#Persistent"));
    }

    #[test]
    fn a_thread_is_given_the_default_title_when_none_was_given() {
        // The default of the third parameter of the library of the v2-H
        // (`NewThread(s, p, t := "AutoHotkey", w, h)`). Measured: the
        // window of a thread of the v2-H is titled
        // `<title> AutoHotkey v2.0-beta.1 - <ThreadID>`.
        assert_eq!(A_DEFAULT_TITLE, "AutoHotkey");
    }
}
