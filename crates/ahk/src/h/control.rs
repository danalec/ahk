//! The control object of the AHK_H (the phase H5): `AhkExported()` and
//! `AhkThread()` answer an object whose members are the exports of the
//! executable, and this module is the table of the members that were
//! **measured** on the binaries of the fork.
//!
//! **The names of H5 are not functions of a script** -- measured on the two
//! binaries (`ahk-headless\bin\h-v1\AutoHotkey.exe` and
//! `...\h-v2\AutoHotkey.exe`, 2026-12-05, always with `--headless`): the
//! v1-H refuses `AhkExported`, `AhkThread`, `ahkReady`, `ahkFunction`,
//! `NewThread`, `ThreadObj`, `CriticalSection`, `ObjShare`, `CreateScript`
//! and `DynaRun` with "Call to nonexistent function." at the load, and the
//! v2-H reads each of them as a variable that has no value. In the fork they
//! are library scripts and exports of the module, which the library reaches
//! with `DynaCall(A_AhkPath "\ahkFunction", ...)`.
//!
//! So the tree answers the exports as **members of the control object**
//! alone, and the surface says of the rows of those names that they are
//! exported by the binary and are not functions of a script
//! ([`THE_REASON_OF_AN_EXPORT`]). `AhkExported()` is the one name the tree
//! answers as a call: it is the library script of the fork that hands over
//! the object, and the object is the one of the thread the script runs on.
//!
//! **The members that were measured** (through `AhkExported()` on the v1-H;
//! the engine is [`crate::h::threads`]):
//!
//! - `ahkFunction(name, params...)` -- the answer of the function as text;
//!   a function that is not there answers the empty text, a parameter that
//!   was not given is an empty text, an empty text that was given is a
//!   parameter, and a function of eleven parameters is not called (the
//!   empty text, and "Too few parameters passed to function." in the thread
//!   of the target -- the object of the main thread has no place for that
//!   reason, and the tree answers the empty text alone);
//! - `ahkPostFunction(name, params...)` -- answers **the empty text**: the
//!   wrapper of `AhkExported` reads the answer of the export as a text,
//!   where the wrapper of `AhkThread` reads it as a number;
//! - `ahkgetvar(name, getvar, ...)` -- the text of the variable, the empty
//!   text for a variable that has no value, for a name that is not the name
//!   of a variable and for the pointer of a built-in variable; with `getvar`
//!   the handle of the variable, which is what the tree answers where the
//!   fork answers an address (the decision D2);
//! - `ahkassign(name, value)` -- 0 for a name that is not the name of a
//!   variable (`1abc`) and -1 for a built-in variable;
//! - `ahkLabel(name, nowait, ...)` -- 1 when the label is there: it runs at
//!   once with `0` and it does not run with `1`; 0 for a label that is not
//!   there;
//! - `ahkFindFunc(name)` and `ahkFindLabel(name)` -- the handle of the
//!   function or of the label, and 0 for a name that is not there;
//! - `addScript(code, wait)` -- the handle of the first line of the code,
//!   and 0 when the code does not compile;
//! - `ahkExec(code)` -- 1 when the code compiled and ran, 0 when it did
//!   not;
//! - `ahkPause(asked)` -- `0` and the empty text answer 0; `1` and `On`
//!   suspend the thread of the script, which never answers, so the answer
//!   of a pause is not measured and the tree answers whether the script is
//!   paused;
//! - `ahkExecuteLine(line, mode, wait, ...)` -- the handle of the next
//!   line; the shape of the parameters of the export is not measured, and
//!   the tree reads the first three.
//!
//! **The members that were not measured are absent**, and the reason of
//! each one is written here:
//!
//! - `ahkReady` -- measured to be **absent** from the object of
//!   `AhkExported()`: the binary answers that the object has no such member;
//! - `addFile` -- measured to be a member of the object of `AhkExported()`,
//!   and what it answers was not measured;
//! - `ahkdll`, `ahktextdll`, `ahkReload`, `ahkTerminate`, `ahkisunicode`
//!   and the typed calls `_ahkFunction` and `_ahkPostFunction` (the first
//!   hangs the process) -- not measured;
//! - `ThreadObj`, `ObjShare` and the `CriticalSection` family -- not
//!   measured there, and not names this phase answers. **Measured on the two
//!   releases** (2026-12-06, `scripts/h5-critical-probes`), `CriticalSection`
//!   is a function of a script in both of them -- the library is loaded when
//!   the name is called -- and the tree carries it in `crate::h::critical`.
//!
//! **The object of a thread the script made** (`AhkThread` under the h1 and
//! `NewThread` under the h2) is the same object with the members the
//! releases carry -- the twenty and `hThread` of the v1-H, the fourteen,
//! `ahkterminate` and `ThreadID` of the v2-H -- and every member answers
//! what the fork answers where it was measured and refuses with the reason
//! where it was not. The members of the object of a thread whose answer was
//! not measured are in [`THE_MEMBERS_OF_A_THREAD_THAT_WERE_NOT_MEASURED`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::h::handles;
use crate::h::threads;
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

/// The names of the phase H5 that neither binary of the fork answers as a
/// function of a script: the library scripts of the fork and the exports of
/// its module. `AhkExported` and `AhkThread` are not among them -- the
/// release of the v1-H answers both as functions of a script, the library
/// being in the resources of the executable (measured) -- and the tree
/// answers them as the calls that hand over the objects. `NewThread` is in
/// the list because the release of the v2-H reads it as a variable that has
/// no value; the tree answers the name itself, the way it answers
/// `AhkExported`.
pub(crate) const THE_NAMES_THAT_ARE_NOT_FUNCTIONS_OF_A_SCRIPT: &[&str] = &[
    "newthread",
    "threadobj",
    "ahkfunction",
    "ahkpostfunction",
    "ahkexec",
    "addscript",
    "addfile",
    "ahkassign",
    "ahkgetvar",
    "ahklabel",
    "ahkpause",
    "ahkready",
    "ahkterminate",
    "ahkreload",
    "ahkdll",
    "ahktextdll",
    "ahkexecuteline",
    "ahkfindfunc",
    "ahkfindlabel",
    "ahkisunicode",
    "objshare",
];

/// Whether the name is one that the binaries do not answer as a function of
/// a script.
pub(crate) fn is_not_a_function_of_a_script(name: &str) -> bool {
    let wanted = name.to_lowercase();
    THE_NAMES_THAT_ARE_NOT_FUNCTIONS_OF_A_SCRIPT.contains(&wanted.as_str())
}

/// What the surface says of a row of the contract whose name is one of
/// those: the tree carries the name as a member of the control object and
/// refuses the direct call of it, the way the v1-H refuses it at the load.
pub(crate) const THE_REASON_OF_AN_EXPORT: &str = "exported by the binary, not a function of a script: neither binary of the fork answers the direct call of this name (the v1-H refuses it at the load with \"Call to nonexistent function.\", and the v2-H reads it as a variable that has no value), and the tree answers only what the control object of `AhkExported()` answers";

/// The members of the control object whose answer was not measured.
const THE_MEMBERS_THAT_WERE_NOT_MEASURED: &[&str] = &[
    "addfile",
    "ahkdll",
    "ahktextdll",
    "ahkreload",
    "ahkterminate",
    "ahkisunicode",
    "_ahkfunction",
    "_ahkpostfunction",
];

/// The reason of a member whose answer was not measured.
fn the_reason_of_a_member_that_was_not_measured(name: &str) -> String {
    format!(
        "the member {name} of the control object of the AHK_H was not measured on the binaries of the fork: it is not carried until it is"
    )
}

/// The reason of an object that controls a thread the script made, on a
/// target without the std of the tree: no thread can be started there.
#[cfg(not(feature = "std"))]
fn the_reason_of_an_object_of_a_thread() -> String {
    String::from("the threads of `AhkThread` and of `NewThread` need the std of the tree: no object of a thread is made on this target")
}

/// The members the object of a thread of the v1-H carries.
///
/// **Measured on the release of the v1-H** (`probe-h1-thread`, through
/// `AhkThread`): the twenty below and `hThread`, which is a handle and not
/// the id of the thread of the machine.
#[cfg(feature = "std")]
pub(crate) const THE_MEMBERS_OF_A_THREAD_OF_THE_H1: &[&str] = &[
    "_ahkFunction",
    "_ahkPostFunction",
    "addFile",
    "addScript",
    "ahkassign",
    "ahkdll",
    "ahkExec",
    "ahkExecuteLine",
    "ahkFindFunc",
    "ahkFindLabel",
    "ahkFunction",
    "ahkgetvar",
    "ahkIsUnicode",
    "ahkLabel",
    "ahkPause",
    "ahkPostFunction",
    "ahkReady",
    "ahkReload",
    "ahkTerminate",
    "ahktextdll",
];

/// The members the object of a thread of the v2-H carries.
///
/// **Measured on the release of the v2-H** (`probe-h2-newthread`, through
/// `NewThread`): the fourteen below, `ahkterminate` -- a bound function --
/// and `ThreadID`, the id of the thread of the machine.
#[cfg(feature = "std")]
pub(crate) const THE_MEMBERS_OF_A_THREAD_OF_THE_H2: &[&str] = &[
    "_ahkFunction",
    "_ahkPostFunction",
    "addScript",
    "ahkassign",
    "ahkExec",
    "ahkExecuteLine",
    "ahkFindFunc",
    "ahkFindLabel",
    "ahkFunction",
    "ahkgetvar",
    "ahkLabel",
    "ahkPause",
    "ahkPostFunction",
    "ahkReady",
];

/// The members of the object of a thread whose answer was not measured on
/// the binaries of the fork: the tree refuses them with the reason.
#[cfg(feature = "std")]
const THE_MEMBERS_OF_A_THREAD_THAT_WERE_NOT_MEASURED: &[&str] = &[
    "addfile",
    "ahkdll",
    "ahktextdll",
    "ahkreload",
    "_ahkfunction",
    "_ahkpostfunction",
    // The answer of the export itself was not measured, and a post of a
    // function that is not there hangs the process of the fork.
    "ahkpostfunction",
];

/// The object that controls a thread the script made.
///
/// The members are the ones the release of the gate carries, and each of
/// them is a property of the object: the fork holds them as objects of a
/// `DynaCall` (and `ahkterminate` as a bound function), and the tree has no
/// native definition of an export to make one of them, so it answers them
/// as the methods of this object.
#[cfg(feature = "std")]
pub(crate) fn the_object_of_a_thread(
    thread: &std::sync::Arc<crate::h::threads::live::TheThread>,
    the_v1: bool,
) -> Value {
    let members: &[&str] = if the_v1 {
        THE_MEMBERS_OF_A_THREAD_OF_THE_H1
    } else {
        THE_MEMBERS_OF_A_THREAD_OF_THE_H2
    };
    let mut properties: Vec<(&'static str, Value)> = vec![
        (threads::THE_TARGET, Value::Int(thread.number as i64)),
        (threads::THE_KIND, Value::Int(threads::A_THREAD)),
    ];
    for member in members {
        properties.push((*member, crate::classes::object("object")));
    }
    if the_v1 {
        // Measured: the object of a call that starts no thread has no
        // `hThread`; the object of a thread whose module failed to load
        // answers the empty text for it; the object of a thread that runs
        // answers a handle.
        if !thread.no_thread {
            let handle = if thread.started.load(std::sync::atomic::Ordering::Relaxed) {
                Value::Int(thread.the_handle())
            } else {
                Value::Text(String::new().into())
            };
            properties.push(("hThread", handle));
        }
    } else {
        properties.push(("ahkterminate", crate::classes::object("object")));
        // Measured: a thread whose script does not load answers the id 0.
        properties.push((
            "ThreadID",
            Value::Int(thread.id_of_the_machine.load(std::sync::atomic::Ordering::Relaxed)),
        ));
    }
    crate::classes::object_with("object", properties)
}

/// The reason of a call on an object whose thread is not there any more.
#[cfg(feature = "std")]
fn the_reason_of_a_thread_that_is_not_there(number: i64) -> String {
    format!(
        "there is no thread with the number {number} in this run: the object was made by a call of a run that ended"
    )
}

/// The reason of a call on an object whose thread never started.
#[cfg(feature = "std")]
fn the_reason_of_a_thread_that_never_started(method: &str) -> String {
    format!(
        "the thread of this object never started, and what the fork answers for {method} on such an object was not measured: the exports of an object whose thread never started throw an access violation in the caller, and the tree refuses them with this reason"
    )
}

/// The reason of a call on an object whose thread ended.
#[cfg(feature = "std")]
fn the_reason_of_a_thread_that_ended(method: &str) -> String {
    format!(
        "the thread of this object ended, and what the fork answers for {method} on a thread that ended was not measured -- the fork answers ahkReady 0 and an empty ahkgetvar, which the tree answers as well"
    )
}

/// The reason of a call on an object that started no thread.
#[cfg(feature = "std")]
fn the_reason_of_no_thread(method: &str) -> String {
    format!(
        "the call that made this object started no thread -- its first parameter is a number -- and what the fork answers for {method} on the exports of a module that runs nothing was not measured: the tree answers ahkReady 0 and an empty ahkgetvar, and refuses this call"
    )
}

/// The reason of a call the thread did not answer in time.
#[cfg(feature = "std")]
fn the_reason_of_no_answer(method: &str) -> String {
    format!(
        "the thread of this object did not answer the {method} of the caller in time: the tree waits for the answer of a thread for a bounded time, and never for ever as the fork does"
    )
}

/// `ahkgetvar` of a thread: the text of the variable of the thread, and the
/// handle of the variable when the pointer is asked for.
#[cfg(feature = "std")]
fn the_getvar_of_a_thread(
    thread: &std::sync::Arc<crate::h::threads::live::TheThread>,
    arguments: &[Value],
    the_v1: bool,
) -> Value {
    let name = the_text(arguments, 0);
    let get_var = the_number(arguments, 1) != 0;
    if !threads::is_a_name_of_a_variable(&name) {
        return Value::Text(String::new().into());
    }
    if get_var {
        // Measured: the pointer of a built-in variable answers the empty
        // text, and the pointer of any other variable answers an address.
        if crate::variables::is_built_in(&name) {
            return Value::Text(String::new().into());
        }
        return handles::of_a_thread("variable", &name, thread.number as i64);
    }
    // The globals of the thread, and its built-in variables the way the fork
    // of each gate answers them: the v1-H reads them and the v2-H answers the
    // empty text (measured on both releases).
    crate::h::threads::live::read_a_global(thread, &name, the_v1)
}

/// `ahkassign` of a thread: 0 for a name that is not the name of a variable
/// (`1abc` too) and -1 for a built-in variable.
///
/// **Measured**: the v1-H answers 0 and -1; the v2-H hangs the caller on a
/// live thread, and the tree answers the way the v1-H does.
#[cfg(feature = "std")]
fn the_assign_of_a_thread(
    thread: &std::sync::Arc<crate::h::threads::live::TheThread>,
    arguments: &[Value],
) -> Value {
    let name = arguments.first().cloned().unwrap_or(Value::Unset);
    let written = arguments.get(1).cloned().unwrap_or(Value::Unset);
    if let Some(handles::TheNamed::OfAThread {
        what,
        name,
        number,
    }) = handles::the_named_of(&name)
    {
        if what != "variable" {
            return Value::Int(-1);
        }
        let Some(other) = crate::h::threads::live::the_thread_of(number) else {
            return Value::Int(-1);
        };
        if !other.it_runs() {
            return Value::Int(-1);
        }
        return Value::Int(crate::h::threads::live::write_a_global(&other, &name, &written));
    }
    let text = name.to_text();
    let answer = threads::the_answer_of_an_assign(&text);
    if answer == 0 && threads::is_a_name_of_a_variable(&text) {
        crate::h::threads::live::write_a_global(thread, &text, &written);
    }
    Value::Int(answer)
}

/// The answer of an ask of a thread; the reason when the thread did not
/// answer in time.
#[cfg(feature = "std")]
fn the_answer_of_an_ask(
    method: &str,
    answer: Option<Result<Value, String>>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    match answer {
        Some(Ok(value)) => Ok(value),
        Some(Err(reason)) => Err(the_failure(reason, line)),
        None => Err(the_failure(the_reason_of_no_answer(method), line)),
    }
}

/// The members of the object of a thread the script made.
#[cfg(feature = "std")]
fn the_call_of_a_thread(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    use crate::h::threads::live;
    let method = method.to_lowercase();
    let target = threads::the_target_of(this)?;
    let Some(thread) = live::the_thread_of(target) else {
        return Some(Err(the_failure(
            the_reason_of_a_thread_that_is_not_there(target),
            line,
        )));
    };
    let the_v1 = rt.dialect().is_the_v1();
    if THE_MEMBERS_OF_A_THREAD_THAT_WERE_NOT_MEASURED.contains(&method.as_str()) {
        return Some(Err(the_failure(
            the_reason_of_a_member_that_was_not_measured(&method),
            line,
        )));
    }
    // A call that starts no thread answers the exports of a module that
    // runs nothing: no `hThread`, `ahkReady` 0 and an empty `ahkgetvar`.
    if thread.no_thread {
        return Some(match method.as_str() {
            "ahkready" => Ok(Value::Int(0)),
            "ahkgetvar" => Ok(Value::Text(String::new().into())),
            _ => Err(the_failure(the_reason_of_no_thread(&method), line)),
        });
    }
    // A thread that never started: the fork throws an access violation in
    // the caller, and the tree refuses with the reason.
    if !thread.started.load(std::sync::atomic::Ordering::Relaxed) {
        return Some(match method.as_str() {
            // Measured on the v1-H: `hThread` and `ahkReady` answer the
            // empty text when the module failed to load.
            "ahkready" if the_v1 => Ok(Value::Text(String::new().into())),
            // Measured on the v2-H: `ahkterminate` answers 1.
            "ahkterminate" if !the_v1 => Ok(Value::Int(1)),
            _ => Err(the_failure(
                the_reason_of_a_thread_that_never_started(&method),
                line,
            )),
        });
    }
    // A thread that ended: `ahkReady` 0 and an empty `ahkgetvar`.
    if !thread.alive.load(std::sync::atomic::Ordering::Relaxed) {
        return Some(match method.as_str() {
            "ahkready" => Ok(Value::Int(0)),
            "ahkgetvar" => Ok(Value::Text(String::new().into())),
            _ => Err(the_failure(the_reason_of_a_thread_that_ended(&method), line)),
        });
    }
    let answer = match method.as_str() {
        "ahkready" => Value::Int(1),
        // Measured: `ahkTerminate(0)` of the v1-H answers 0 and then
        // `ahkReady` is 0; `ahkterminate` of the v2-H answers 1.
        "ahkterminate" => {
            thread.ask_it_to_stop();
            Value::Int(if the_v1 { 0 } else { 1 })
        }
        // Measured on the v1-H: `ahkIsUnicode()` of a thread answers 1.
        "ahkisunicode" => Value::Int(1),
        "ahkgetvar" => the_getvar_of_a_thread(&thread, arguments, the_v1),
        "ahkassign" => the_assign_of_a_thread(&thread, arguments),
        "ahkfindfunc" => {
            let name = the_text(arguments, 0);
            if thread.the_required_parameters(&name).is_some() {
                handles::of_a_thread("function", &name, thread.number as i64)
            } else {
                Value::Int(0)
            }
        }
        "ahkfindlabel" => {
            let name = the_text(arguments, 0);
            if thread.has_label(&name) {
                handles::of_a_thread("label", &name, thread.number as i64)
            } else {
                Value::Int(0)
            }
        }
        "ahklabel" => {
            let name = the_text(arguments, 0);
            let nowait = the_number(arguments, 1) != 0;
            if !thread.has_label(&name) {
                Value::Int(0)
            } else if nowait {
                // Measured: `ahkLabel("mylabel",1,0)` answers 1 and does not
                // run the label.
                Value::Int(1)
            } else {
                return Some(the_answer_of_an_ask(
                    &method,
                    live::run_a_label_of_a_thread(&thread, &name, false),
                    line,
                ));
            }
        }
        "ahkfunction" => {
            let name = the_text(arguments, 0);
            let values: Vec<Value> = arguments.iter().skip(1).cloned().collect();
            return Some(match live::call_a_function_of_a_thread(&thread, &name, values, false) {
                Some(Ok(value)) => Ok(value),
                // Measured: a function that is not there answers the empty
                // text, and so does a function that failed.
                Some(Err(_)) => Ok(Value::Text(String::new().into())),
                None => Err(the_failure(the_reason_of_no_answer(&method), line)),
            });
        }
        "ahkexec" => {
            let code = the_text(arguments, 0);
            return Some(the_answer_of_an_ask(
                &method,
                live::exec_in_a_thread(&thread, &code),
                line,
            ));
        }
        "addscript" => {
            let code = the_text(arguments, 0);
            let wait = the_number(arguments, 1);
            return Some(the_answer_of_an_ask(
                &method,
                live::add_script_to_a_thread(&thread, &code, wait),
                line,
            ));
        }
        "ahkexecuteline" => {
            return Some(the_answer_of_an_ask(
                &method,
                live::execute_a_line_of_a_thread(
                    &thread,
                    the_number(arguments, 0),
                    the_number(arguments, 1),
                    the_number(arguments, 2),
                ),
                line,
            ));
        }
        "ahkpause" => {
            // The fork suspends the thread of the script, which never
            // answers; the tree pauses the thread of the record and answers
            // whether it is paused.
            let asked = the_text(arguments, 0);
            let paused = thread.paused.load(std::sync::atomic::Ordering::Relaxed);
            if let Some(wanted) = threads::the_pause_asked(&asked, paused, the_v1)
                && wanted != paused
            {
                thread.paused.store(wanted, std::sync::atomic::Ordering::Relaxed);
            }
            Value::Int(i64::from(
                thread.paused.load(std::sync::atomic::Ordering::Relaxed),
            ))
        }
        _ => return None,
    };
    Some(Ok(answer))
}

/// A failure of a member of the control object.
fn the_failure(reason: String, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: reason,
        line,
    })
}

/// The text of the argument at the place; the empty text when it is not
/// there.
fn the_text(arguments: &[Value], index: usize) -> String {
    threads::the_optional_text(arguments, index).unwrap_or_default()
}

/// The number of the argument at the place; 0 when it is not there.
fn the_number(arguments: &[Value], index: usize) -> i64 {
    match arguments.get(index) {
        None | Some(Value::Unset | Value::Skipped) => 0,
        Some(value) => value.to_number().map(|number| number as i64).unwrap_or(0),
    }
}

/// The parameters of a call whose first argument is the name of a function.
fn the_parameters_after_the_name(arguments: &[Value]) -> Vec<Value> {
    arguments.iter().skip(1).cloned().collect()
}

/// `ahkFunction`: the answer of the function as text, and the empty text
/// when it is not called.
///
/// Measured: the empty text is the answer of a function that is not there
/// and of a function of eleven parameters, which is not called; the reason
/// of the second one is shown in the thread of the target, and the object
/// of the main thread has no place for it.
fn the_call_of_a_function(rt: &mut Runtime<'_>, arguments: &[Value]) -> Value {
    let name = the_text(arguments, 0);
    let values = the_parameters_after_the_name(arguments);
    match threads::call_a_function(rt, &name, &values, false) {
        Ok(text) => Value::Text(text.into()),
        Err(_) => Value::Text(String::new().into()),
    }
}

/// `ahkPostFunction`: the call is posted, and the answer is the empty text.
///
/// Measured: through `AhkExported()` the answer is the empty text, because
/// the wrapper of the library reads the answer of the export as a text. A
/// post of a function that is not there hangs the process of the fork, and
/// the tree posts nothing in that case.
fn the_post_of_a_function(rt: &mut Runtime<'_>, arguments: &[Value]) -> Value {
    let name = the_text(arguments, 0);
    let values = the_parameters_after_the_name(arguments);
    let _ = threads::post_a_function(rt, &name, &values);
    Value::Text(String::new().into())
}

/// `ahkExec`: 1 when the code compiled and ran, 0 when it did not. The
/// code is kept with the script, the way the engine keeps it.
#[cfg(feature = "std")]
fn the_answer_of_an_exec(rt: &mut Runtime<'_>, code: &str) -> i64 {
    threads::live::exec(rt, code)
}

/// `ahkExec` without the std of the tree: the code is not run.
#[cfg(not(feature = "std"))]
fn the_answer_of_an_exec(_rt: &mut Runtime<'_>, _code: &str) -> i64 {
    0
}

/// The members of the control object.
///
/// `None` means that the value is not a control object, or that the member
/// is not one of this object -- the runtime answers those.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let target = threads::the_target_of(this)?;
    if target != 0 || threads::the_kind_of(this) != threads::THE_EXPORTED {
        // The object of a thread the script made.
        #[cfg(feature = "std")]
        {
            return the_call_of_a_thread(method, this, arguments, rt, line);
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = (method, arguments, rt, line);
            return Some(Err(the_failure(the_reason_of_an_object_of_a_thread(), line)));
        }
    }
    let method = method.to_lowercase();
    if THE_MEMBERS_THAT_WERE_NOT_MEASURED.contains(&method.as_str()) {
        return Some(Err(the_failure(
            the_reason_of_a_member_that_was_not_measured(&method),
            line,
        )));
    }
    let answer = match method.as_str() {
        "ahkfunction" => the_call_of_a_function(rt, arguments),
        "ahkpostfunction" => the_post_of_a_function(rt, arguments),
        "ahkgetvar" => threads::read_a_variable(rt, &the_text(arguments, 0), the_number(arguments, 1) != 0),
        "ahkassign" => {
            let written = arguments.get(1).cloned().unwrap_or(Value::Unset);
            let answer = threads::write_a_variable(
                rt,
                arguments.first().unwrap_or(&Value::Unset),
                &written,
            );
            Value::Int(answer)
        }
        "ahklabel" => Value::Int(threads::run_a_label(
            rt,
            &the_text(arguments, 0),
            the_number(arguments, 1) != 0,
        )),
        "ahkfindfunc" => {
            let name = the_text(arguments, 0);
            if rt.the_required_parameters_of(&name).is_some() {
                handles::of_a_function(&name)
            } else {
                Value::Int(0)
            }
        }
        "ahkfindlabel" => {
            let name = the_text(arguments, 0);
            if rt.has_label(&name) {
                handles::of_a_label(&name)
            } else {
                Value::Int(0)
            }
        }
        "addscript" => Value::Int(threads::add_code(
            rt,
            &the_text(arguments, 0),
            the_number(arguments, 1),
        )),
        "ahkexec" => Value::Int(the_answer_of_an_exec(rt, &the_text(arguments, 0))),
        "ahkpause" => {
            let the_v1 = rt.dialect().is_the_v1();
            Value::Int(threads::pause_the_script(rt, &the_text(arguments, 0), the_v1))
        }
        "ahkexecuteline" => Value::Int(threads::execute_a_line(
            rt,
            the_number(arguments, 0),
            the_number(arguments, 1),
            the_number(arguments, 2),
        )),
        // `ahkReady` is not here on purpose: the object of `AhkExported()`
        // has no such member, and a call of it is the call of a member that
        // is not there.
        _ => return None,
    };
    Some(Ok(answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_that_are_not_functions_of_a_script_are_the_ones_of_the_contract() {
        for name in [
            "ahkFunction",
            "ahkPostFunction",
            "ahkgetvar",
            "ahkassign",
            "ahkLabel",
            "ahkPause",
            "ahkReady",
            "ahkExecuteLine",
            "ahkFindFunc",
            "ahkFindLabel",
            "addScript",
            "addFile",
            "ahkExec",
            "ahkdll",
            "ahktextdll",
            "ahkReload",
            "ahkTerminate",
            "ahkisunicode",
            "NewThread",
            "ThreadObj",
            "ObjShare",
        ] {
            assert!(
                is_not_a_function_of_a_script(name),
                "{name} is not a function of a script"
            );
        }
        // The tree answers this one as the call that hands over the object.
        assert!(!is_not_a_function_of_a_script("AhkExported"));
        // Measured on the release of the v1-H: `AhkThread` is a function of
        // a script there -- the library is in the resources of the
        // executable -- and the tree answers it as the call that makes a
        // thread.
        assert!(!is_not_a_function_of_a_script("AhkThread"));
        // Measured on the two releases: `CriticalSection` is a function of
        // a script in both of them -- the library is loaded when the name is
        // called -- and the tree carries it in `crate::h::critical`.
        assert!(!is_not_a_function_of_a_script("CriticalSection"));
        // Measured on the two releases: `CriticalObject` is a function of a
        // script in both of them, and the tree carries it in
        // `crate::h::critical`.
        assert!(!is_not_a_function_of_a_script("CriticalObject"));
        // Measured on the two releases: `CreateScript` is a function of a
        // script in both of them -- the library is loaded when the name is
        // called -- and the tree carries it in `crate::h::createscript`.
        assert!(!is_not_a_function_of_a_script("CreateScript"));
        // The names of the other phases are not exports of the binary.
        assert!(!is_not_a_function_of_a_script("DynaCall"));
        assert!(!is_not_a_function_of_a_script("WinApi"));
    }

    #[test]
    fn the_reason_of_an_export_says_what_was_measured() {
        assert!(THE_REASON_OF_AN_EXPORT.contains("exported by the binary"));
        assert!(THE_REASON_OF_AN_EXPORT.contains("not a function of a script"));
        assert!(THE_REASON_OF_AN_EXPORT.contains("Call to nonexistent function."));
    }

    #[test]
    fn a_member_that_was_not_measured_is_named_in_its_reason() {
        let reason = the_reason_of_a_member_that_was_not_measured("ahkdll");
        assert!(reason.contains("ahkdll"), "{reason}");
        assert!(reason.contains("was not measured"), "{reason}");
    }
}
