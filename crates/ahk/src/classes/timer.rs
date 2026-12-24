//! The `Timer` class of the KeySharp dialect, the shape of v0.0.0.19.
//!
//! KeySharp makes the timers of the script objects: `A_Timers` is the array
//! of them, and each one says the callable it runs (`Callback`), the
//! configured milliseconds (`Period`, negative when it runs once), the
//! `Priority` it launches with, the `RealThread` that owns it, the
//! milliseconds since the callback last started (`Elapsed`, unavailable
//! before the first execution), and whether it is enabled for a future
//! firing (`InProgress`) with the reason of its end (`EndReason`: empty
//! while enabled, `Stopped` or `Completed` otherwise).
//!
//! The object is made by the runtime, which holds the timers of the script;
//! a script does not make one. The same timer answers the same object: the
//! runtime writes the facts of the timer into the object when they change,
//! and a timer that is over keeps its object with the reason of its end.
//!
//! Measured on the source of KeySharp v0.0.0.19
//! (`Keysharp.Core/Builtins/Timers.cs` and
//! `Keysharp.Core/Internals/Threading/ScriptTimerManager.cs`): the snapshot
//! of `A_Timers` carries the active timers only, and `InProgress` is the
//! empty `EndReason`.

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeFailure, Value};

/// The key the callable of the timer is under.
const THE_CALLBACK: &str = "\u{1}timer callback";
/// The key the configured period is under.
const THE_PERIOD: &str = "\u{1}timer period";
/// The key the priority is under.
const THE_PRIORITY: &str = "\u{1}timer priority";
/// The key the moment the callback last started is under.
const THE_LAST_START: &str = "\u{1}timer last start";
/// The key the reason of the end is under.
const THE_END_REASON: &str = "\u{1}timer end reason";

/// The names of the members of a `Timer`.
pub(crate) fn names() -> Vec<&'static str> {
    vec![
        "callback",
        "period",
        "priority",
        "realthread",
        "elapsed",
        "inprogress",
        "endreason",
    ]
}

/// A new object of the class `Timer`, before the facts of a timer are
/// written into it.
pub(crate) fn the_timer() -> Value {
    crate::classes::object("timer")
}

/// Write the facts of a timer into its object.
///
/// The period is the configured one: positive to repeat, negative to run
/// once. The moment the callback last started is `None` before the first
/// execution. The reason of the end is empty while the timer is enabled.
pub(crate) fn sync(
    object: &Value,
    callback: &Value,
    period: i64,
    priority: i64,
    last_start: Option<u64>,
    end_reason: &str,
) {
    if let Value::Object(cell) = object {
        let mut object = cell.borrow_mut();
        object.put(THE_CALLBACK, callback.clone());
        object.put(THE_PERIOD, Value::Int(period));
        object.put(THE_PRIORITY, Value::Int(priority));
        object.put(
            THE_LAST_START,
            last_start.map(|moment| Value::Int(moment as i64)).unwrap_or(Value::Unset),
        );
        object.put(THE_END_REASON, Value::Text(end_reason.to_string().into()));
    }
}

/// A member of a `Timer`, as a property read.
pub(crate) fn property(
    _class: &str,
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    // The chain of the extension classes asks every module, and a
    // module that answers the members of another class takes them
    // with the unset value: the guard keeps the class its own.
    if !_class.eq_ignore_ascii_case("timer") {
        return None;
    }
    let Value::Object(object) = this else {
        return None;
    };
    let answer = match name.to_lowercase().as_str() {
        // The callable passed to SetTimer.
        "callback" => object.borrow().value_of(THE_CALLBACK).unwrap_or(Value::Unset),
        // The configured milliseconds: positive to repeat, negative to
        // run once.
        "period" => object.borrow().value_of(THE_PERIOD).unwrap_or(Value::Unset),
        // The priority used to launch the timer callback.
        "priority" => object.borrow().value_of(THE_PRIORITY).unwrap_or(Value::Unset),
        // The real thread that owns this timer: the one the script runs
        // on, which is the main one.
        "realthread" => crate::classes::realthread::the_main_thread(),
        // Milliseconds since the callback last started; unavailable
        // before its first execution. The read is live: the moment is
        // kept, and the clock of the run answers the difference.
        "elapsed" => match object.borrow().value_of(THE_LAST_START) {
            Some(Value::Int(start)) => Value::Int(rt.now_ms() as i64 - start),
            _ => Value::Unset,
        },
        // Whether the timer is enabled for a future firing: the empty
        // end reason.
        "inprogress" => {
            let reason = object
                .borrow()
                .value_of(THE_END_REASON)
                .map(|reason| reason.to_text())
                .unwrap_or_default();
            Value::Int(if reason.is_empty() { 1 } else { 0 })
        }
        // Empty while enabled; otherwise Stopped or Completed.
        "endreason" => object
            .borrow()
            .value_of(THE_END_REASON)
            .unwrap_or(Value::Text("".into())),
        _ => return None,
    };
    Some(Ok(answer))
}
