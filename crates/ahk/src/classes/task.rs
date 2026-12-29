//! The `Task` class of the KeySharp dialect, the face of the work of a
//! `Script.Post` and a `Script.Exit`.
//!
//! The `Task` of KeySharp is a .NET task given a face a script can use.
//! This tree keeps no async runtime: the task is the state of one
//! exchange, which the pump of the script advances while the script
//! waits, and the object the script holds reads that state.
//!
//! Measured on the source of KeySharp v0.0.0.19
//! (`Keysharp.Core/Builtins/KeysharpTask.cs`): `Status` is one of
//! "Pending", "Succeeded" and "Failed", `Result` is a snapshot that never
//! waits, and `Wait` pumps the events of the script while it waits.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

/// The key the number of the task is under.
const THE_ID: &str = "\u{1}task id";

/// The names of the members of a `Task`.
pub(crate) fn names() -> Vec<&'static str> {
    vec![
        "status",
        "ispending",
        "issucceeded",
        "isfailed",
        "result",
        "error",
        "wait",
    ]
}

/// The object of a task: the number that names it in this run.
pub(crate) fn the_task(id: u64) -> Value {
    crate::classes::object_with("task", vec![(THE_ID, Value::Int(id as i64))])
}

/// The number of the task a value holds, when it is a `Task` object.
/// The `Await` of the dialect reads it.
pub(crate) fn the_id_of(value: &Value) -> Option<u64> {
    let Value::Object(object) = value else {
        return None;
    };
    if object.borrow().class != "task" {
        return None;
    }
    match object.borrow().value_of(THE_ID) {
        Some(Value::Int(id)) => Some(id as u64),
        _ => None,
    }
}

/// The number of the task of an object.
fn the_id(this: &Value, line: u32) -> Result<u64, RuntimeFailure> {
    let Value::Object(object) = this else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "the value is not a Task.".to_string(),
            line,
        }));
    };
    match object.borrow().value_of(THE_ID) {
        Some(Value::Int(id)) => Ok(id as u64),
        _ => Err(RuntimeFailure::Error(RuntimeError {
            message: "the value is not a Task.".to_string(),
            line,
        })),
    }
}

/// A member of a `Task`, as a property read.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // The chain of the extension classes asks every module: the guard
    // keeps this one to its own class.
    if !class.eq_ignore_ascii_case("task") {
        return None;
    }
    let id = match the_id(this, line) {
        Ok(id) => id,
        Err(failure) => return Some(Err(failure)),
    };
    // The state is read live: the pump of the script advances the task.
    rt.advance_script_tasks();
    let (status, result, error) = rt.the_script_task_state(id).unwrap_or((2, Value::Unset, String::new()));
    let answer = match name.to_lowercase().as_str() {
        "status" => Value::Text(
            match status {
                1 => "Succeeded",
                2 => "Failed",
                _ => "Pending",
            }
            .to_string()
            .into(),
        ),
        "ispending" => Value::Int(if status == 0 { 1 } else { 0 }),
        "issucceeded" => Value::Int(if status == 1 { 1 } else { 0 }),
        "isfailed" => Value::Int(if status == 2 { 1 } else { 0 }),
        // A snapshot that never waits: the empty text while the task is
        // pending or failed, the way KeySharp reads DefaultObject.
        "result" => {
            if status == 1 {
                result
            } else {
                Value::Text("".into())
            }
        }
        // The failure as a catchable Error object, once the task failed.
        "error" => {
            if status == 2 {
                let class = crate::classes::error::the_class_of(&error);
                crate::classes::error::error_value_of(
                    class,
                    &error,
                    "",
                    "",
                    line,
                    &rt.the_own_script_path(),
                    "",
                    None,
                )
            } else {
                Value::Text("".into())
            }
        }
        _ => return None,
    };
    Some(Ok(answer))
}

/// A method of a `Task`, as a call.
pub(crate) fn call(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("task") {
        return None;
    }
    if !method.eq_ignore_ascii_case("wait") {
        return None;
    }
    let id = match the_id(this, line) {
        Ok(id) => id,
        Err(failure) => return Some(Err(failure)),
    };
    // The timeout defaults to waiting indefinitely; the budget of the
    // run bounds a run that has one.
    let timeout = match arguments.first() {
        None | Some(Value::Unset) => -1,
        Some(value) => match value.to_number_strict() {
            Ok(number) => number as i64,
            Err(_) => {
                return Some(Err(RuntimeFailure::Error(RuntimeError {
                    message: crate::runtime::wants_a_reference(1, "Wait", "a Number", value),
                    line,
                })));
            }
        },
    };
    Some(
        rt.wait_script_task(id, timeout, line)
            .map(|settled| Value::Int(if settled { 1 } else { 0 })),
    )
}
