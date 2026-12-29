//! The `Script` class of the KeySharp dialect, the messaging of v0.0.0.19.
//!
//! A running script, bound to its original process: never a later process
//! that reuses its PID. The objects come from `Script.Running` and from
//! `RunScript` -- the `ScriptProcess` is one too -- and a script does not
//! construct one. The discovery and the messages go through the endpoint
//! of the machine: the socket of each script in the folder of the user.
//!
//! Measured on the source of KeySharp v0.0.0.19
//! (`Keysharp.Core/Builtins/KeysharpScript.cs` and
//! `Internals/Scripting/ScriptEndpoint.cs`).

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};
use crate::script_message as codec;

/// The key the PID of the original process is under.
const THE_PID: &str = "\u{1}script pid";
/// The key the start ticks of the original process are under.
const THE_TICKS: &str = "\u{1}script ticks";
/// The key the full path, once read, is under.
const THE_PATH: &str = "\u{1}script path";

/// The names of the members of a `Script`.
pub(crate) fn names() -> Vec<&'static str> {
    vec![
        "pid",
        "name",
        "fullpath",
        "isexited",
        "send",
        "post",
        "exit",
        "running",
        "onmessage",
        "callbacks",
    ]
}

/// The object of a running script: the identity of its original process.
pub(crate) fn the_script_object(pid: u32, ticks: i64, full_path: &str) -> Value {
    let object = crate::classes::object_with(
        "script",
        vec![
            (THE_PID, Value::Int(pid as i64)),
            (THE_TICKS, Value::Int(ticks)),
        ],
    );
    if !full_path.is_empty()
        && let Value::Object(cell) = &object
    {
        cell.borrow_mut()
            .put(THE_PATH, Value::Text(full_path.to_string().into()));
    }
    object
}

/// Pin the identity of the original process on an object: the PID and
/// the start ticks the machine answers now.
///
/// The `ScriptProcess` of a `RunScript` is a `Script` too: it carries the
/// same identity, so the messaging reads the same original process. A
/// machine that cannot say the ticks leaves them zero, and the members
/// that ask the identity refuse or answer that the process ended.
pub(crate) fn pin_identity(this: &Value, pid: u32, rt: &mut Runtime) {
    let ticks = rt.desktop().the_process_start_ticks(pid).unwrap_or(0);
    if let Value::Object(cell) = this {
        cell.borrow_mut().put(THE_PID, Value::Int(pid as i64));
        cell.borrow_mut().put(THE_TICKS, Value::Int(ticks));
    }
}

/// The identity of the original process of an object.
fn the_identity(this: &Value, line: u32) -> Result<(u32, i64), RuntimeFailure> {
    let Value::Object(object) = this else {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "the value is not a Script.".to_string(),
            line,
        }));
    };
    let object = object.borrow();
    let pid = match object.value_of(THE_PID) {
        Some(Value::Int(pid)) => pid as u32,
        _ => 0,
    };
    let ticks = match object.value_of(THE_TICKS) {
        Some(Value::Int(ticks)) => ticks,
        _ => 0,
    };
    Ok((pid, ticks))
}

/// Whether the value is the class itself, and not one script.
fn is_the_class(this: &Value) -> bool {
    match this {
        Value::Object(object) => object
            .borrow()
            .value_of(crate::runtime::CLASS_NAME)
            .is_some(),
        _ => false,
    }
}

/// The construction is refused: the objects come from `Script.Running`
/// and `RunScript`, not a constructor.
pub(crate) fn construct(
    _class: &str,
    _arguments: &[Value],
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    Some(Err(RuntimeFailure::Error(RuntimeError {
        message: "Script objects come from Script.Running and RunScript, not a constructor."
            .to_string(),
        line,
    })))
}

/// The full path of the script of an object, read once from its endpoint.
///
/// The `Name` and the `FullPath` of KeySharp ask the script itself: a
/// child of `RunScript` has none until its auto-execute section starts
/// and opens its socket. A script that ended, or that cannot be reached,
/// answers the empty text.
fn the_path_of(this: &Value, rt: &mut Runtime, line: u32) -> Result<String, RuntimeFailure> {
    let (pid, ticks) = the_identity(this, line)?;
    if let Value::Object(object) = this
        && let Some(Value::Text(path)) = object.borrow().value_of(THE_PATH)
    {
        return Ok(path.to_string());
    }
    // The original process must still be the one of the PID.
    let alive = match rt.desktop().the_process_start_ticks(pid) {
        Ok(now) => now == ticks && ticks > 0,
        Err(_) => false,
    };
    if !alive {
        return Ok(String::new());
    }
    let peer = rt
        .desktop()
        .the_script_peer(pid)
        .map_err(|reason| RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        }))?;
    let Some(peer) = peer else {
        return Ok(String::new());
    };
    if peer.start_ticks != ticks {
        return Ok(String::new());
    }
    if let Value::Object(object) = this {
        object
            .borrow_mut()
            .put(THE_PATH, Value::Text(peer.full_path.clone().into()));
    }
    Ok(peer.full_path)
}

/// A member of a `Script`, as a property read.
pub(crate) fn property(
    class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // The chain of the extension classes asks every module: the guard
    // keeps this one to its own class (the class value and the instances
    // both carry the class `script`).
    if !class.eq_ignore_ascii_case("script") {
        return None;
    }
    let lowered = name.to_lowercase();
    if is_the_class(this) {
        // The static members belong to the class itself.
        return match lowered.as_str() {
            "running" => Some(the_running(rt, line)),
            "callbacks" => {
                let items = rt.the_script_message_callbacks();
                Some(crate::classes::array::construct(&items, rt, line))
            }
            _ => None,
        };
    }
    let answer = match lowered.as_str() {
        "pid" => {
            let (pid, _) = match the_identity(this, line) {
                Ok(identity) => identity,
                Err(failure) => return Some(Err(failure)),
            };
            Value::Int(pid as i64)
        }
        "isexited" => {
            let (pid, ticks) = match the_identity(this, line) {
                Ok(identity) => identity,
                Err(failure) => return Some(Err(failure)),
            };
            // The original process ended when its PID no longer carries
            // its start ticks -- including when the machine no longer
            // knows the process at all.
            let exited = match rt.desktop().the_process_start_ticks(pid) {
                Ok(now) => now != ticks || ticks <= 0,
                Err(_) => true,
            };
            Value::Int(if exited { 1 } else { 0 })
        }
        "fullpath" => match the_path_of(this, rt, line) {
            Ok(path) => Value::Text(path.into()),
            Err(failure) => return Some(Err(failure)),
        },
        "name" => match the_path_of(this, rt, line) {
            Ok(path) => {
                let leaf = path
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or_default()
                    .to_string();
                Value::Text(leaf.into())
            }
            Err(failure) => return Some(Err(failure)),
        },
        _ => return None,
    };
    Some(Ok(answer))
}

/// The snapshot of the running scripts, oldest first, including this one.
fn the_running(rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let peers = rt
        .desktop()
        .the_running_scripts()
        .map_err(|reason| RuntimeFailure::Error(RuntimeError {
            message: reason,
            line,
        }))?;
    let items: Vec<Value> = peers
        .iter()
        .map(|peer| the_script_object(peer.pid, peer.start_ticks, &peer.full_path))
        .collect();
    crate::classes::array::construct(&items, rt, line)
}

/// The frame of a message: the bytes of a Buffer, or the text of any
/// other value, the way KeySharp encodes it.
fn the_frame_of(
    data: &Value,
    ticks: i64,
    rt: &Runtime,
    line: u32,
) -> Result<Vec<u8>, RuntimeFailure> {
    let (binary, payload) = if let Some(bytes) = crate::classes::buffer::the_bytes_of(data) {
        (true, bytes)
    } else {
        let text = data.to_text();
        (false, text.as_bytes().to_vec())
    };
    if payload.len() > codec::MAX_PAYLOAD {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: alloc::format!(
                "A message can hold at most {} bytes.",
                codec::MAX_PAYLOAD
            ),
            line,
        }));
    }
    Ok(codec::message_request(
        binary,
        &payload,
        ticks,
        rt.the_own_script_pid(),
        rt.the_own_script_ticks(),
        &rt.the_own_script_path(),
    ))
}

/// A method of a `Script`, as a call.
pub(crate) fn call(
    class: &str,
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !class.eq_ignore_ascii_case("script") {
        return None;
    }
    let lowered = method.to_lowercase();
    if is_the_class(this) {
        return match lowered.as_str() {
            "onmessage" => Some(on_message(arguments, rt, line)),
            _ => None,
        };
    }
    match lowered.as_str() {
        "send" => Some(send(this, arguments, rt, line)),
        "post" => Some(post(this, arguments, rt, line)),
        "exit" => Some(exit(this, rt, line)),
        _ => None,
    }
}

/// `Script.OnMessage(Callback [, AddRemove])`: the callback that answers
/// a message, the order of the registration, and the removal of it.
fn on_message(arguments: &[Value], rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let callback = rt
        .the_callback(arguments.first(), "Script.OnMessage", line)
        .map_err(RuntimeFailure::Error)?;
    let order = match arguments.get(1) {
        None | Some(Value::Unset) => 1,
        Some(value) => value.to_number_strict().map_err(|_| {
            RuntimeFailure::Error(RuntimeError {
                message: crate::runtime::wants_a_reference(
                    2,
                    "Script.OnMessage",
                    "a Number",
                    value,
                ),
                line,
            })
        })? as i32,
    };
    if !matches!(order, -1..=1) {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: alloc::format!(
                "{}\n     Specifically: {}",
                crate::runtime::invalid_parameter(2, "Script.OnMessage"),
                arguments.get(1).map(|value| value.to_text()).unwrap_or_default()
            ),
            line,
        }));
    }
    rt.set_script_message_callback(callback, order);
    Ok(Value::Int(1))
}

/// `s.Send(Data [, Timeout])`: send and wait for the reply, serving the
/// events of the script meanwhile. The timeout defaults to 5000 ms.
fn send(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let (pid, ticks) = the_identity(this, line)?;
    let data = arguments.first().cloned().unwrap_or(Value::Unset);
    let timeout = match arguments.get(1) {
        None | Some(Value::Unset) => 5000,
        Some(value) => value.to_number_strict().map_err(|_| {
            RuntimeFailure::Error(RuntimeError {
                message: crate::runtime::wants_a_reference(2, "Send", "a Number", value),
                line,
            })
        })? as i64,
    };
    let frame = the_frame_of(&data, ticks, rt, line)?;
    let timeout_ms = timeout.max(0) as u64;
    let id = rt
        .begin_script_exchange(pid, ticks, frame, timeout_ms, line)
        .map_err(RuntimeFailure::Error)?;
    let settled = rt.wait_script_task(id, timeout, line)?;
    let (status, result, error) = rt
        .the_script_task_state(id)
        .unwrap_or((2, Value::Unset, String::new()));
    if status == 1 {
        return Ok(result);
    }
    if status == 2 {
        // The failure of the exchange: the target ended, or the exchange
        // itself failed. The words of KeySharp name the PID.
        let message = if error.contains("is not running or exited before it answered") {
            alloc::format!("The script (PID {pid}) is not running or exited before it answered.")
        } else {
            error
        };
        return Err(RuntimeFailure::Error(RuntimeError { message, line }));
    }
    let _ = settled;
    Err(RuntimeFailure::Error(RuntimeError {
        message: alloc::format!("The script (PID {pid}) did not answer within {timeout} ms."),
        line,
    }))
}

/// `s.Post(Data)`: send without waiting, and answer the Task that carries
/// the reply.
fn post(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let (pid, ticks) = the_identity(this, line)?;
    let data = arguments.first().cloned().unwrap_or(Value::Unset);
    let frame = the_frame_of(&data, ticks, rt, line)?;
    let id = rt
        .begin_script_exchange(pid, ticks, frame, 0, line)
        .map_err(RuntimeFailure::Error)?;
    Ok(rt.the_script_task_object(id))
}

/// `s.Exit()`: ask the original process to exit through its socket, with
/// the reason Close its OnExit callbacks can refuse, and answer the Task
/// that settles when that process ends.
fn exit(this: &Value, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    let (pid, ticks) = the_identity(this, line)?;
    let id = rt
        .begin_script_exit_task(pid, ticks, line)
        .map_err(RuntimeFailure::Error)?;
    Ok(rt.the_script_task_object(id))
}
