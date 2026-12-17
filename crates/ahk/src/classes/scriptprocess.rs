//! The `ScriptProcess` class of the KeySharp dialect.
//!
//! KeySharp makes a process of the script an object: the members of it
//! say whether the process has exited, the code it exited with, the
//! moment it exited, and the streams of it, and `Kill` kills it at once.
//!
//! The state of the process is asked of the machine, and the machine that
//! cannot say is refused with the reason: the tree does not answer a
//! state it does not know.
//!
//! The object keeps the handle of the process for the life of the object,
//! because two of the answers are not readable through the pid alone once
//! the process has left: the code of the exit and the moment of it are
//! properties of the process object of the machine, and that object lives
//! while a handle of it lives. The handle is released the moment the
//! object has read the exit; a process that is gone before the object was
//! made has neither, and the answers are the ones the pid can give.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::desktop::ProcessState;
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

/// The key the pid of the process is under.
const THE_PID: &str = "\u{1}scriptprocess pid";

/// The key the handle of the process is under.
const THE_HANDLE: &str = "\u{1}scriptprocess handle";

/// The key the code of the exit, as the object read it, is under.
const THE_CODE: &str = "\u{1}scriptprocess code";

/// The key the moment of the exit, as the object read it, is under.
const THE_MOMENT: &str = "\u{1}scriptprocess moment";

/// The key that says that the object has read the exit of its process.
const THE_EXITED: &str = "\u{1}scriptprocess exited";

/// The names of the members of a `ScriptProcess`.
pub(crate) fn names() -> Vec<&'static str> {
    vec![
        "hasexited",
        "isexited",
        "exitcode",
        "exittime",
        "kill",
        "stdout",
        "stderr",
        "stdin",
        // The members of the Script class it inherits, the messaging of
        // KeySharp v0.0.0.19.
        "pid",
        "name",
        "fullpath",
        "send",
        "post",
        "exit",
    ]
}

/// The object a `ScriptProcess` makes: the process of that pid.
pub(crate) fn construct(
    _class: &str,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let Some(first) = arguments.first() else {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        })));
    };
    let pid = match first {
        Value::Int(number) => *number as u32,
        other => {
            return Some(Err(RuntimeFailure::Error(RuntimeError {
                message: crate::runtime::requires(
                    1,
                    "ScriptProcess",
                    crate::runtime::TypeName::Number,
                    other,
                ),
                line,
            })));
        }
    };
    let Value::Object(object) = crate::classes::object("scriptprocess") else {
        return None;
    };
    object.borrow_mut().put(THE_PID, Value::Int(pid as i64));
    // The handle is what keeps the code of the exit and the moment of it
    // readable after the process has left. A machine that has no handle
    // of a process answers none, and the answers come from the pid.
    if let Ok(Some(handle)) = rt.desktop().open_process(pid) {
        object.borrow_mut().put(THE_HANDLE, Value::Int(handle));
    }
    // The ScriptProcess is a Script too: the identity of the original
    // process is pinned now, before the wrapper is published, the way
    // KeySharp captures it.
    let value = Value::Object(object);
    crate::classes::script::pin_identity(&value, pid, rt);
    Some(Ok(value))
}

/// The pid of the process of an object, and the diagnosis when it is not
/// there.
fn the_pid(this: &Value, line: u32) -> Result<u32, RuntimeFailure> {
    let Value::Object(object) = this else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "the value is not an object.".to_string(),
            line,
        }));
    };
    let pid = match object.borrow().value_of(THE_PID) {
        Some(Value::Int(pid)) => Some(pid as u32),
        _ => None,
    };
    match pid {
        Some(pid) => Ok(pid),
        None => {
            // The diagnosis: what the object is and what it carries.
            let object = object.borrow();
            Err(RuntimeFailure::Error(RuntimeError {
                message: format!(
                    "the object of the class {} carries {} properties and no pid",
                    object.class,
                    object.properties.len()
                ),
                line,
            }))
        }
    }
}

/// The handle that the object keeps, when it keeps one.
fn the_handle(this: &Value) -> Option<i64> {
    let Value::Object(object) = this else {
        return None;
    };
    match object.borrow().value_of(THE_HANDLE) {
        Some(Value::Int(handle)) => Some(handle),
        _ => None,
    }
}

/// The code of the exit and the moment of it, as the object read them.
fn the_remembered(this: &Value) -> (Option<i32>, Option<String>) {
    let Value::Object(object) = this else {
        return (None, None);
    };
    let object = object.borrow();
    let code = match object.value_of(THE_CODE) {
        Some(Value::Int(code)) => Some(code as i32),
        _ => None,
    };
    let moment = match object.value_of(THE_MOMENT) {
        Some(Value::Text(text)) => Some(text.to_string()),
        _ => None,
    };
    (code, moment)
}

/// Write a fact of the process on the object that keeps it.
fn remember(this: &Value, key: &str, value: Value) {
    if let Value::Object(object) = this {
        object.borrow_mut().put(key, value);
    }
}

/// Whether the object has already read the exit of its process.
fn the_exit_was_read(this: &Value) -> bool {
    let Value::Object(object) = this else {
        return false;
    };
    object.borrow().value_of(THE_EXITED).is_some()
}

/// The answer of the members once the exit was read: the object knows it,
/// and the machine that no longer knows the process cannot take it back.
fn the_answer_of_the_read_exit(name: &str, this: &Value) -> Value {
    let (code, moment) = the_remembered(this);
    match name {
        // `IsExited` is the spelling of KeySharp v0.0.0.19: the
        // `ScriptProcess` inherits it from the `Script` class, and it
        // answers the same fact as `HasExited`.
        "hasexited" | "isexited" => Value::Int(1),
        "exitcode" => match code {
            Some(code) => Value::Int(code as i64),
            None => Value::Unset,
        },
        "exittime" => match moment {
            Some(moment) => Value::Text(moment.into()),
            None => Value::Unset,
        },
        _ => Value::Unset,
    }
}

/// The state of the process, through the handle when the object keeps one
/// and through the pid when it does not.
fn the_state(
    rt: &mut Runtime,
    pid: u32,
    handle: Option<i64>,
) -> Result<Option<ProcessState>, String> {
    if let Some(handle) = handle {
        // A handle that the machine no longer knows falls back to the pid:
        // the reason of the handle is not the reason of the process.
        if let Ok(state) = rt.desktop().the_state_of_a_process_handle(handle) {
            return Ok(Some(state));
        }
    }
    rt.desktop().the_state_of_a_process(pid)
}

/// A member of a `ScriptProcess`, as a property read.
///
/// The facts are read live: the state of the process moves while the script
/// runs, the way it moves in KeySharp. The code of the exit and the moment
/// of it are read once and kept on the object: the machine gives them
/// once, and an answer that moved between two reads would not be the one
/// of the exit.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // The chain of the extension classes asks every module: the guard
    // keeps this one to its own class, so a `Script` reads its own
    // `IsExited` and not the one of the process.
    if !class.eq_ignore_ascii_case("scriptprocess") {
        return None;
    }
    let lowered = name.to_lowercase();
    match lowered.as_str() {
        "hasexited" | "isexited" | "exitcode" | "exittime" => {}
        // The members of the Script class: the messaging reads the same
        // identity of the original process. They are asked of the Script
        // module under its own class.
        "pid" | "name" | "fullpath" => {
            return crate::classes::script::property("script", name, this, rt, line);
        }
        _ => return None,
    }
    let pid = match the_pid(this, line) {
        Ok(pid) => pid,
        Err(failure) => return Some(Err(failure)),
    };
    // The exit is read once: from then on the object answers it, and the
    // machine is not asked again -- a pid that is gone answers no state at
    // all, and the facts that the object kept are still the facts of the
    // exit.
    if the_exit_was_read(this) {
        return Some(Ok(the_answer_of_the_read_exit(&lowered, this)));
    }
    let handle = the_handle(this);
    let state = match the_state(rt, pid, handle) {
        Ok(state) => state,
        Err(reason) => {
            return Some(Err(RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })));
        }
    };
    let Some(state) = state else {
        // The machine does not know the process, and it does not know
        // whether it has exited: the tree says so and does not answer zero.
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: "the desktop of this run does not know the state of that process.".to_string(),
            line,
        })));
    };
    if state.has_exited && !the_exit_was_read(this) {
        // The moment the machine gives is the moment of the exit; the one
        // of the wait is the answer of a kernel that keeps no moment, and
        // it is written the way KeySharp writes a moment.
        let moment = state
            .exit_time
            .clone()
            .or_else(|| rt.wall_clock().map(|clock| crate::date::the_number_text(&clock.local)));
        if let Some(moment) = moment {
            remember(this, THE_MOMENT, Value::Text(moment.into()));
        }
        if let Some(code) = state.exit_code {
            remember(this, THE_CODE, Value::Int(code as i64));
        }
        remember(this, THE_EXITED, Value::Int(1));
        // The handle has answered what only it could answer, and it is
        // released now: no object of the script holds the machine for the
        // life of the run.
        if let Some(handle) = handle {
            let _ = rt.desktop().close_process(handle);
            remember(this, THE_HANDLE, Value::Unset);
        }
    }
    let answer = if state.has_exited {
        the_answer_of_the_read_exit(&lowered, this)
    } else {
        match lowered.as_str() {
            "hasexited" | "isexited" => Value::Int(0),
            // The code of a process that has not exited is unset, the way
            // the v2.1 mode of KeySharp reads it, and so is the moment.
            "exitcode" | "exittime" => Value::Unset,
            _ => Value::Unset,
        }
    };
    Some(Ok(answer))
}

/// A member of a `ScriptProcess`, as a call.
///
/// The only method is `Kill`, and it kills the process at once.
pub(crate) fn call(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("scriptprocess") {
        return None;
    }
    // The messaging of the Script class it inherits, asked of the Script
    // module under its own class.
    if matches!(
        method.to_lowercase().as_str(),
        "send" | "post" | "exit"
    ) {
        return crate::classes::script::call("script", method, this, arguments, rt, line);
    }
    if !method.eq_ignore_ascii_case("kill") {
        return None;
    }
    let pid = match the_pid(this, line) {
        Ok(pid) => pid,
        Err(failure) => return Some(Err(failure)),
    };
    if let Err(reason) = rt.desktop().kill_a_process(pid) {
        return Some(Err(RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        })));
    }
    // The answer of a method that answers nothing is the empty text.
    Some(Ok(Value::Text("".into())))
}
