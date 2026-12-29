//! The proxy of the decision D6 of the plan of the AHK_H: the object that
//! `ThreadObj` answers, the `A_ParentThread` of a thread, and the object
//! `ObjShare` answers for the number of a marshalled object.
//!
//! **What the fork answers was measured on the two releases** (2026-12-06,
//! through `scripts/h5-threads-probes/launcher.py`; the probes are in
//! `scripts/d6-proxy-probes`, and every run answered `violations=0`). The
//! answers of the v2-H:
//!
//! - `ThreadObj(script, cmdLine, title)` answers a **ComObject**, and the
//!   object lives in the **thread**: the property syntax reads and writes
//!   the globals of the thread, `thread.A_AhkVersion` answers the version
//!   of the thread, and a name the thread does not have -- a global of the
//!   caller included -- is refused with `Variable not found.`;
//! - `.Call(func, params...)` calls a function of the thread and refuses a
//!   function that is not there with `Variable not found.`;
//! - `.PostCall` is **refused at the run** with `Parameter #1 of SetTimer
//!   requires an object, but received a String.` -- the library of the fork
//!   passes a text to `SetTimer`, and nothing is posted;
//! - `.FuncPtr(name)` and `.LabelPtr(name)` answer a **number** and **0**
//!   for a name that is not there, and the number is not callable;
//! - `.Exec(code)` answers the **empty text** and the code ran in the
//!   thread; `.AddScript(code, execute)` answers a **number** and the code
//!   ran; `.ExitApp()` answers the **empty text** and ends the **thread**,
//!   while the caller goes on;
//! - `ThreadObj(object)` answers 1 when the object is the proxy of a thread
//!   and 0 for any other object;
//! - `A_ParentThread` exists in a thread alone, and it is the proxy of an
//!   object of the **caller**: it reads the globals of the caller, calls
//!   the functions of the caller, and writes the globals of the caller --
//!   the caller then reads what the thread wrote;
//! - `ObjShare(object)` answers an **Integer** and `ObjShare(that number)`
//!   answers a **ComObject**: through it a property of the object is read
//!   and written and a method of it is called, and a property that is not
//!   there is refused with `This value of type "ComObject" has no property
//!   named "..."`. A value that is neither an object nor the number of a
//!   marshalled object answers a message box, which blocks the script.
//!
//! **What the tree answers instead of a `ComObject`.** The tree has no COM
//! object to marshal an object of another thread with, and the decision D6
//! of the plan is the proxy everywhere: an object of the tree that names a
//! thread and, for `ObjShare`, an object of that thread, and that carries
//! every ask over the queue of the record of the thread. The answers that
//! do not depend on COM are the fork's; the ones that do are not carried:
//! the type of the answer is an object of the tree and not `ComObject`, the
//! refusal of a concatenation is the one of an object, and the keys of the
//! proxy are not enumerable (the fork's `for k, v in t` fails with
//! `(0x80020009) Exception occurred.`).
//!
//! The tree writes no line before the script of the thread, where the fork
//! prepends three lines of its own -- so a script that begins with a
//! directive loads in a thread of the tree, and the fork answers the empty
//! text for it. The tree answers the empty text as well when the script of
//! the thread does not load, which is the answer of the fork.

#[cfg(feature = "std")]
use alloc::collections::BTreeMap;
#[cfg(feature = "std")]
use alloc::format;
#[cfg(feature = "std")]
use alloc::string::{String, ToString};
#[cfg(feature = "std")]
use alloc::sync::Arc;
#[cfg(feature = "std")]
use alloc::vec;
#[cfg(feature = "std")]
use alloc::vec::Vec;

#[cfg(feature = "std")]
use crate::runtime::{Route, RuntimeFailure};
use crate::runtime::{Runtime, RuntimeError, Value};

/// The hidden property of a proxy: the number that names what it stands
/// for.
#[cfg(feature = "std")]
pub(crate) const THE_PROXY: &str = "\u{1}ahk h proxy";

/// The hidden property of a proxy: what it stands for.
#[cfg(feature = "std")]
pub(crate) const THE_KIND: &str = "\u{1}ahk h proxy kind";

/// The proxy of the thread that `ThreadObj` made: the property syntax is
/// the globals of that thread.
#[cfg(feature = "std")]
pub(crate) const A_THREAD: i64 = 1;

/// The proxy of the thread that made this one: `A_ParentThread`.
#[cfg(feature = "std")]
pub(crate) const A_PARENT: i64 = 2;

/// The proxy of an object of a thread: the answer of `ObjShare` for the
/// number of a marshalled object.
#[cfg(feature = "std")]
pub(crate) const A_SHARED: i64 = 3;

/// The reason of a name that the script of the thread does not have: the
/// reason the fork gives inside the exception of the COM call.
#[cfg(feature = "std")]
const THE_NAME_IS_NOT_THERE: &str = "Variable not found.";

/// What a number of the tree names: a thread, an object a thread shares, or
/// a function or a label of a thread.
///
/// The record itself is kept, and not the number of it: the records of the
/// main threads of the tests of a process all have the number 0.
#[cfg(feature = "std")]
#[derive(Clone)]
enum TheNamed {
    /// A thread: the proxy of `ThreadObj` and of `A_ParentThread`.
    Thread(Arc<crate::h::threads::live::TheThread>),
    /// An object of that thread, at that place of its table.
    Shared {
        thread: Arc<crate::h::threads::live::TheThread>,
        place: u64,
    },
    /// A function or a label of that thread.
    Pointer {
        thread: Arc<crate::h::threads::live::TheThread>,
        what: &'static str,
        name: String,
    },
}

/// The numbers the tree answered, and what each one names.
#[cfg(feature = "std")]
static THE_NAMED: std::sync::LazyLock<std::sync::Mutex<BTreeMap<i64, TheNamed>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(BTreeMap::new()));

/// The number of the next token.
#[cfg(feature = "std")]
static THE_NEXT_TOKEN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);

/// The token of a name, and the place it takes in the table.
#[cfg(feature = "std")]
fn the_token_of(named: TheNamed) -> i64 {
    let token = THE_NEXT_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    THE_NAMED
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(token, named);
    token
}

/// What a token names; nothing when the number names nothing.
#[cfg(feature = "std")]
fn the_named_of(token: i64) -> Option<TheNamed> {
    THE_NAMED
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&token)
        .cloned()
}

#[cfg(feature = "std")]
static ANY_PROXY_CREATED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether any thread/ObjShare proxy has been created in this process.
#[cfg(feature = "std")]
#[inline]
pub(crate) fn any_created() -> bool {
    ANY_PROXY_CREATED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The proxy of a kind and a token.
#[cfg(feature = "std")]
pub(crate) fn the_proxy(kind: i64, token: i64) -> Value {
    ANY_PROXY_CREATED.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::classes::object_with(
        "object",
        vec![(THE_PROXY, Value::Int(token)), (THE_KIND, Value::Int(kind))],
    )
}

/// The kind and the token of a proxy; nothing when the value is not one.
#[cfg(feature = "std")]
pub(crate) fn the_kind_and_token(value: &Value) -> Option<(i64, i64)> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.class != "object" {
        return None;
    }
    let kind = match object.value_of(THE_KIND) {
        Some(Value::Int(kind)) => kind,
        _ => return None,
    };
    match object.value_of(THE_PROXY) {
        Some(Value::Int(token)) => Some((kind, token)),
        _ => None,
    }
}

/// Whether the value is a proxy of the decision D6.
#[cfg(feature = "std")]
pub(crate) fn is_a_proxy(value: &Value) -> bool {
    the_kind_and_token(value).is_some()
}

/// The failure of a reason.
#[cfg(feature = "std")]
fn the_failure(reason: String, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: reason,
        line,
    })
}

/// The reason of a thread that did not answer in time.
#[cfg(feature = "std")]
fn the_reason_of_no_answer(what: &str) -> String {
    format!(
        "the thread of this proxy did not answer the {what} of the caller in time: the tree waits for the answer of a thread for a bounded time, and never for ever as the fork does"
    )
}

/// The reason of a thread that is not there any more.
#[cfg(feature = "std")]
fn the_reason_of_a_thread_that_is_not_there() -> String {
    "the thread of this proxy is not there any more: it ended, and the fork answers that the callee disappeared".to_string()
}

/// Whether the record is the one of the thread the caller runs on: the
/// proxy of an object of the caller answers at once, where an ask would wait
/// for an answer that only the caller can give.
#[cfg(feature = "std")]
fn is_the_own_record(
    rt: &mut Runtime<'_>,
    thread: &Arc<crate::h::threads::live::TheThread>,
) -> bool {
    rt.the_record_of_this_thread()
        .is_some_and(|own| Arc::ptr_eq(&own, thread))
}
/// The record a proxy of a thread stands for.
#[cfg(feature = "std")]
fn the_record_of(kind: i64, token: i64) -> Option<Arc<crate::h::threads::live::TheThread>> {
    if kind != A_THREAD && kind != A_PARENT {
        return None;
    }
    match the_named_of(token) {
        Some(TheNamed::Thread(thread)) => Some(thread),
        _ => None,
    }
}

/// The record and the place of the object a proxy of `ObjShare` stands for.
#[cfg(feature = "std")]
fn the_shared_of(
    token: i64,
) -> Option<(Arc<crate::h::threads::live::TheThread>, u64)> {
    match the_named_of(token) {
        Some(TheNamed::Shared { thread, place }) => Some((thread, place)),
        _ => None,
    }
}

/// Ask a thread and wait for its answer, for at most the time the tree
/// waits for an ask; nothing when the thread is not there to answer.
///
/// The caller does not serve its own asks while it waits: an ask that goes
/// both ways at once is refused by the one that is not answered in time,
/// and nothing ever waits for ever.
#[cfg(feature = "std")]
fn ask(
    thread: &Arc<crate::h::threads::live::TheThread>,
    make: impl FnOnce(std::sync::mpsc::Sender<Result<Value, String>>) -> crate::h::threads::live::TheAsk,
) -> Option<Result<Value, String>> {
    use crate::h::threads::live;
    if !thread.it_runs() {
        return None;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    thread.ask(make(sender));
    receiver
        .recv_timeout(std::time::Duration::from_millis(
            live::THE_WAIT_OF_AN_ASK,
        ))
        .ok()
}

/// The answer of an ask of a thread; the reason when the thread did not
/// answer in time.
#[cfg(feature = "std")]
fn the_answer_of_an_ask(
    what: &str,
    answer: Option<Result<Value, String>>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    match answer {
        Some(Ok(value)) => Ok(value),
        Some(Err(reason)) => Err(the_failure(reason, line)),
        None => Err(the_failure(the_reason_of_no_answer(what), line)),
    }
}

// ---- the names of the proxy ------------------------------------------------

/// The variable `A_ParentThread` of a thread: the proxy of the thread that
/// made this one. Nothing for any other name, and nothing on the main
/// thread, where the fork answers `Variable not found.`.
#[cfg(feature = "std")]
pub(crate) fn the_variable_of_a_thread(
    name: &str,
    rt: &mut Runtime<'_>,
) -> Option<Result<Value, RuntimeError>> {
    if !name.eq_ignore_ascii_case("A_ParentThread") || !rt.is_a_thread_of_the_ahk_h() {
        return None;
    }
    let thread = rt.the_record_of_this_thread()?;
    let parent = thread
        .parent
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()?;
    let token = the_token_of(TheNamed::Thread(parent));
    Some(Ok(the_proxy(A_PARENT, token)))
}

/// `ObjShare(value)`: the number of a marshalled object for an object, and
/// the proxy of that object for the number.
///
/// **Measured**: an object answers an Integer and the number answers a
/// ComObject; a value that is neither answers a message box that blocks the
/// script, and the tree refuses it with the reason.
#[cfg(feature = "std")]
pub(crate) fn obj_share(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Unset);
    if let Value::Object(_) = &value {
        let thread = rt.the_h_thread();
        let place = thread
            .next_shared
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        thread
            .shared
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(place, value.clone());
        let token = the_token_of(TheNamed::Shared {
            thread: thread.clone(),
            place,
        });
        return Ok(Value::Int(token));
    }
    let token = value.to_number().map(|number| number as i64);
    match token.and_then(the_named_of) {
        Some(TheNamed::Shared { .. }) => Ok(the_proxy(A_SHARED, token.unwrap_or(0))),
        Some(TheNamed::Pointer { thread, what, name }) => Err(RuntimeError {
            message: format!(
                "ObjShare of the number that names the {what} {name} of the thread {} was not measured on the v2-H: the tree refuses it with this reason",
                thread.number
            ),
            line,
        }),
        Some(TheNamed::Thread(_)) => Err(RuntimeError {
            message: "ObjShare of the number that names a thread of the tree was not measured on the v2-H: the tree refuses it with this reason".to_string(),
            line,
        }),
        None => Err(RuntimeError {
            message: "ObjShare of the v2-H answers the message box \"ObjShare: LResult Object could not be created\" for a value that is neither an object nor the number of a marshalled object, and the script waits for it: the tree refuses the value with this reason".to_string(),
            line,
        }),
    }
}

/// `ObjShare` without the std of the tree: there is no thread to share an
/// object with.
#[cfg(not(feature = "std"))]
pub(crate) fn obj_share(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
) -> Result<Value, RuntimeError> {
    Err(crate::h::threads::the_threads_need_the_std())
}

/// `ThreadObj(script, cmdLine, title)`: the same thread as `NewThread`,
/// with the property syntax of the fork.
///
/// **Measured**: the answer is the proxy of an object of the thread, and
/// the empty text when the script of the thread does not load; a call whose
/// first parameter is an object answers 1 when the object is the proxy of a
/// thread and 0 for any other object.
#[cfg(feature = "std")]
pub(crate) fn thread_obj(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
) -> Result<Value, RuntimeError> {
    use crate::h::threads::live::{TheScript, start_a_thread};
    let first = values.first().cloned().unwrap_or(Value::Unset);
    if let Value::Object(_) = &first {
        return Ok(Value::Int(i64::from(the_proxy_is_of_a_thread(&first))));
    }
    let asked = crate::h::the_text_of_the_argument_of_a_thread(values, 0);
    let text = if asked.is_empty() {
        "Persistent".to_string()
    } else {
        asked
    };
    let given = crate::h::the_text_of_the_argument_of_a_thread(values, 2);
    let title = if given.is_empty() {
        crate::h::threads::A_DEFAULT_TITLE.to_string()
    } else {
        given
    };
    let script = TheScript {
        text,
        is_file: false,
        args: crate::h::threads::the_parameters_of_a_command_line(
            &crate::h::the_text_of_the_argument_of_a_thread(values, 1),
        ),
        title,
    };
    let record = start_a_thread(rt, script, true);
    // Measured: a thread whose script does not load answers the empty text
    // -- the fork waits a second for the event of the thread and answers
    // what it has, which is nothing.
    let loaded = record.failure.lock().unwrap_or_else(|error| error.into_inner()).is_none()
        && record.started.load(std::sync::atomic::Ordering::Relaxed);
    if !loaded {
        return Ok(Value::Text(String::new().into()));
    }
    let token = the_token_of(TheNamed::Thread(record.clone()));
    Ok(the_proxy(A_THREAD, token))
}

/// `ThreadObj` without the std of the tree: there is no thread to start.
#[cfg(not(feature = "std"))]
pub(crate) fn thread_obj(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
) -> Result<Value, RuntimeError> {
    Err(crate::h::threads::the_threads_need_the_std())
}

/// Whether the value is the proxy of a thread that runs: the branch of
/// `ThreadObj` whose first parameter is an object.
#[cfg(feature = "std")]
fn the_proxy_is_of_a_thread(value: &Value) -> bool {
    let Some((kind, token)) = the_kind_and_token(value) else {
        return false;
    };
    if kind == A_SHARED {
        return false;
    }
    the_record_of(kind, token).is_some_and(|thread| thread.it_runs())
}

// ---- the three accesses the runtime asks of -------------------------------

/// The read of a property of a proxy; nothing when the value is not one.
#[cfg(feature = "std")]
pub(crate) fn read(
    target: &Value,
    name: &str,
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let (kind, token) = the_kind_and_token(target)?;
    if kind == A_SHARED {
        let Some((thread, place)) = the_shared_of(token) else {
            return Some(Err(the_failure(the_reason_of_a_thread_that_is_not_there(), line)));
        };
        if is_the_own_record(rt, &thread) {
            return Some(
                serve_a_shared(rt, &thread, place, name, None, None)
                    .map_err(|reason| the_failure(reason, line)),
            );
        }
        let answer = ask(&thread, |reply| crate::h::threads::live::TheAsk::Shared {
            place,
            name: name.to_string(),
            write: None,
            values: None,
            reply: Some(reply),
        });
        return Some(the_answer_of_an_ask(name, answer, line));
    }
    let thread = the_record_of(kind, token)?;
    if is_the_own_record(rt, &thread) {
        return Some(
            read_a_global_of_the_script(rt, name).map_err(|reason| the_failure(reason, line)),
        );
    }
    let answer = ask(&thread, |reply| crate::h::threads::live::TheAsk::Global {
        name: name.to_string(),
        write: None,
        reply: Some(reply),
    });
    Some(match answer {
        Some(Ok(value)) => Ok(value),
        Some(Err(reason)) => Err(the_failure(reason, line)),
        None if !thread.it_runs() => {
            Err(the_failure(the_reason_of_a_thread_that_is_not_there(), line))
        }
        None => Err(the_failure(the_reason_of_no_answer(name), line)),
    })
}

/// The write of a property of a proxy; nothing when the value is not one.
#[cfg(feature = "std")]
pub(crate) fn write(
    target: &Value,
    name: &str,
    value: &Value,
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let (kind, token) = the_kind_and_token(target)?;
    let answer = if kind == A_SHARED {
        let Some((thread, place)) = the_shared_of(token) else {
            return Some(Err(the_failure(the_reason_of_a_thread_that_is_not_there(), line)));
        };
        if is_the_own_record(rt, &thread) {
            return Some(
                serve_a_shared(rt, &thread, place, name, Some(value), None)
                    .map(|_| ())
                    .map_err(|reason| the_failure(reason, line)),
            );
        }
        let cloned = value.clone();
        ask(&thread, |reply| crate::h::threads::live::TheAsk::Shared {
            place,
            name: name.to_string(),
            write: Some(cloned),
            values: None,
            reply: Some(reply),
        })
    } else {
        let thread = the_record_of(kind, token)?;
        if is_the_own_record(rt, &thread) {
            return Some(
                write_a_global_of_the_script(rt, name, value)
                    .map(|_| ())
                    .map_err(|reason| the_failure(reason, line)),
            );
        }
        let cloned = value.clone();
        ask(&thread, |reply| crate::h::threads::live::TheAsk::Global {
            name: name.to_string(),
            write: Some(cloned),
            reply: Some(reply),
        })
    };
    Some(match answer {
        Some(Ok(_)) => Ok(()),
        Some(Err(reason)) => Err(the_failure(reason, line)),
        None => Err(the_failure(the_reason_of_no_answer(name), line)),
    })
}

/// The call of a method of a proxy; nothing when the value is not one, or
/// when the method is not one of the proxy of a thread.
#[cfg(feature = "std")]
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let (kind, token) = the_kind_and_token(this)?;
    if kind == A_SHARED {
        let Some((thread, place)) = the_shared_of(token) else {
            return Some(Err(the_failure(the_reason_of_a_thread_that_is_not_there(), line)));
        };
        if is_the_own_record(rt, &thread) {
            return Some(
                serve_a_shared(rt, &thread, place, method, None, Some(arguments))
                    .map_err(|reason| the_failure(reason, line)),
            );
        }
        let answer = ask(&thread, |reply| crate::h::threads::live::TheAsk::Shared {
            place,
            name: method.to_string(),
            write: None,
            values: Some(arguments.to_vec()),
            reply: Some(reply),
        });
        return Some(the_answer_of_an_ask(method, answer, line));
    }
    let thread = the_record_of(kind, token)?;
    let name = method.to_lowercase();
    if is_the_own_record(rt, &thread) {
        // The thread of the caller answers at once: an ask of its own record
        // would wait for an answer that only it can give.
        return Some(match name.as_str() {
            "call" => {
                let function = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
                let values: Vec<Value> = arguments.iter().skip(1).cloned().collect();
                call_a_function_of_the_script(rt, &function, &values)
                    .map_err(|reason| the_failure(reason, line))
            }
            "exec" => {
                let code = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
                crate::h::threads::live::exec(rt, &code);
                Ok(Value::Text(String::new().into()))
            }
            "addscript" => {
                let code = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
                let wait = arguments
                    .get(1)
                    .and_then(|value| value.to_number())
                    .map(|number| number as i64)
                    .unwrap_or(0);
                Ok(Value::Int(crate::h::threads::add_code(rt, &code, wait)))
            }
            "exitapp" => Err(the_failure(
                "ExitApp of a proxy of the thread of the caller itself was not measured on the v2-H: the tree refuses it with this reason".to_string(),
                line,
            )),
            _ => return None,
        });
    }
    let answer = match name.as_str() {
        // Measured: the call of a function of the thread, and the refusal
        // of a function that is not there.
        "call" => {
            let function = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
            let values: Vec<Value> = arguments.iter().skip(1).cloned().collect();
            ask(&thread, |reply| crate::h::threads::live::TheAsk::CallValue {
                name: function.clone(),
                values,
                reply: Some(reply),
            })
        }
        // Measured: the library of the fork passes a text to `SetTimer`, and
        // the call is refused at the run -- nothing is posted.
        "postcall" => {
            return Some(Err(the_failure(
                "PostCall of the object of ThreadObj is refused at the run by the v2-H: the library passes a text to SetTimer, which answers \"Parameter #1 of SetTimer requires an object, but received a String.\", and nothing is posted; the tree refuses the call with this reason"
                    .to_string(),
                line,
            )));
        }
        // Measured: a number for a name that is there and 0 for a name that
        // is not; the number is not callable.
        "funcptr" | "labelptr" => {
            let what = if name == "funcptr" { "function" } else { "label" };
            let asked = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
            let there = if what == "function" {
                thread.the_required_parameters(&asked).is_some()
            } else {
                thread.has_label(&asked)
            };
            if !there {
                return Some(Ok(Value::Int(0)));
            }
            let token = the_token_of(TheNamed::Pointer {
                thread: thread.clone(),
                what,
                name: asked,
            });
            return Some(Ok(Value::Int(token)));
        }
        // Measured: the empty text, and the code ran in the thread.
        "exec" => {
            let code = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
            match ask(&thread, |reply| crate::h::threads::live::TheAsk::Exec {
                code,
                reply: Some(reply),
            }) {
                Some(Ok(_)) => return Some(Ok(Value::Text(String::new().into()))),
                Some(Err(reason)) => return Some(Err(the_failure(reason, line))),
                None => {
                    return Some(Err(the_failure(the_reason_of_no_answer(&name), line)));
                }
            }
        }
        // Measured: a number -- the handle of the first line of the code.
        "addscript" => {
            let code = crate::h::the_text_of_the_argument_of_a_thread(arguments, 0);
            let wait = arguments
                .get(1)
                .and_then(|value| value.to_number())
                .map(|number| number as i64)
                .unwrap_or(0);
            ask(&thread, |reply| crate::h::threads::live::TheAsk::AddScript {
                code,
                wait,
                reply: Some(reply),
            })
        }
        // Measured: the empty text, and the thread ends while the caller
        // goes on.
        "exitapp" => {
            thread.ask_it_to_stop();
            thread.wait_for_the_end(crate::h::threads::live::THE_WAIT_OF_AN_END);
            return Some(Ok(Value::Text(String::new().into())));
        }
        _ => return None,
    };
    Some(match answer {
        Some(Ok(value)) => Ok(value),
        Some(Err(reason)) => Err(the_failure(reason, line)),
        None => Err(the_failure(the_reason_of_no_answer(&name), line)),
    })
}

// ---- what the thread that owns the object answers --------------------------

/// The read of a global of the script, the built-in variables of it
/// included; the reason of the fork when the name is not there.
#[cfg(feature = "std")]
pub(crate) fn read_a_global_of_the_script(rt: &mut Runtime<'_>, name: &str) -> Result<Value, String> {
    if crate::variables::is_built_in(name) {
        return match crate::variables::lookup(name, rt) {
            Some(Ok(value)) => Ok(value),
            _ => Err(THE_NAME_IS_NOT_THERE.to_string()),
        };
    }
    match rt.lookup(name) {
        None | Some(Value::Unset) => Err(THE_NAME_IS_NOT_THERE.to_string()),
        Some(value) => Ok(value),
    }
}

/// The write of a global of the script: the fork refuses the write of a
/// name the script does not have, and the tree does the same.
#[cfg(feature = "std")]
pub(crate) fn write_a_global_of_the_script(
    rt: &mut Runtime<'_>,
    name: &str,
    written: &Value,
) -> Result<Value, String> {
    if crate::variables::is_built_in(name) {
        return Err(format!(
            "{THE_NAME_IS_NOT_THERE} The write of a built-in variable through the proxy was not measured on the v2-H, and the tree refuses it"
        ));
    }
    if !crate::h::threads::is_a_name_of_a_variable(name) {
        return Err(THE_NAME_IS_NOT_THERE.to_string());
    }
    match rt.lookup(name) {
        None | Some(Value::Unset) => Err(THE_NAME_IS_NOT_THERE.to_string()),
        Some(_) => {
            rt.set_global(name, written.clone());
            Ok(Value::Text(String::new().into()))
        }
    }
}

/// The call of a function of the script by its name; the reason of the fork
/// when the function is not there.
#[cfg(feature = "std")]
pub(crate) fn call_a_function_of_the_script(
    rt: &mut Runtime<'_>,
    name: &str,
    values: &[Value],
) -> Result<Value, String> {
    if rt.the_required_parameters_of(name).is_none() {
        return Err(THE_NAME_IS_NOT_THERE.to_string());
    }
    match rt.call_named(name, values, 0, Route::Written) {
        Ok(answer) => Ok(answer),
        Err(failure) => Err(crate::h::threads::the_reason_of(&failure)),
    }
}

/// What the thread that owns a shared object answers: the read of a
/// property of it, the write of one, or the call of a method of it.
///
/// An object that comes out of it goes out as a proxy of its own, the way
/// the marshalling of the fork answers a proxy for an object: the caller
/// never holds an object of another thread.
#[cfg(feature = "std")]
pub(crate) fn serve_a_shared(
    rt: &mut Runtime<'_>,
    thread: &Arc<crate::h::threads::live::TheThread>,
    place: u64,
    name: &str,
    write: Option<&Value>,
    values: Option<&[Value]>,
) -> Result<Value, String> {
    let object = thread
        .shared
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&place)
        .cloned()
        .ok_or_else(|| {
            "the object this proxy stands for is not shared by the thread any more".to_string()
        })?;
    let answer = match (write, values) {
        (Some(written), _) => rt
            .write_property(&object, name, written.clone(), 0)
            .map(|()| Value::Text(String::new().into())),
        (None, Some(values)) => rt.call_a_method_of_an_object(&object, name, values, 0),
        (None, None) => rt.read_property(&object, name, 0),
    };
    let answer = answer.map_err(|failure| crate::h::threads::the_reason_of(&failure))?;
    if let Value::Object(_) = &answer {
        let next = thread
            .next_shared
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        thread
            .shared
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(next, answer.clone());
        let token = the_token_of(TheNamed::Shared {
            thread: thread.clone(),
            place: next,
        });
        return Ok(the_proxy(A_SHARED, token));
    }
    Ok(answer)
}
