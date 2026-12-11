//! `CriticalSection` of the AHK_H: the critical section of the machine that
//! the names of the table of `WinApi` -- `EnterCriticalSection`,
//! `LeaveCriticalSection` and `TryEnterCriticalSection` -- enter and leave,
//! across the threads of the tree.
//!
//! **Measured on the two releases** (2026-12-06, through
//! `scripts/h5-threads-probes/launcher.py`; the probes are in
//! `scripts/h5-critical-probes` and every run answered `violations=0`):
//!
//! - both releases answer the name as a function of a script without
//!   `#Include` -- the library is loaded when the name is called -- and the
//!   name is not in the table of the functions of the script
//!   (`IsFunc("CriticalSection")` is 0 on the v1-H, and the read of the v2-H
//!   answers "Variable not found.");
//! - `CriticalSection()` answers the address of a critical section of the
//!   machine, and two calls answer two addresses;
//! - the empty text makes a section, the way no argument does;
//! - `CriticalSection(cs)` deletes the section: the v1-H answers `0` -- the
//!   comma of the library is a separator of statements in the v1, so the
//!   answer is the one of `DeleteCriticalSection` -- and the v2-H answers
//!   `cs` itself;
//! - `CriticalSection({})` answers `0` on the v1-H, and the library of the
//!   v2-H fails with `This value of type "Object" has no property named
//!   "1".`: it reads the property `1` of its own object;
//! - a number that is no critical section of the library **hangs the
//!   v1-H** -- the probe wrote no line after the version and the process was
//!   killed at the timeout -- and the v2-H answers the number and then
//!   throws "An exception was thrown."; a text that is not a number answers
//!   the same two ways;
//! - a call with two arguments is refused at the load by the v1-H (the probe
//!   wrote no line at all and the process stayed with its dialog) and the
//!   v2-H answers "Too many parameters passed to function.";
//! - the process of the v2-H does not end when two sections were made and
//!   were not deleted, where the process of the v1-H ends;
//! - the turn-taking probe of the page -- the main thread and one thread
//!   take the section five times each -- answers `turns=10 overlaps=0` on
//!   both releases.
//!
//! **What the tree answers:** the address of a critical section of the
//! machine, which the names of the table of `WinApi` enter and leave; `0`
//! under the h1 and the number itself under the h2 for a section the tree
//! made; `0` under the h1 for an object, which deletes every section of the
//! tree, and the failure the v2-H answers for an object under the h2. The
//! tree refuses what the releases hang or die on: a number that is no
//! section of the tree and a text that is no number.
//!
//! The block of a section is never given back: a section that was deleted
//! keeps its memory, so that a number the script kept can never be the
//! address of memory that was freed.

#[cfg(feature = "std")]
use alloc::format;
use alloc::string::ToString;
#[cfg(feature = "std")]
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The hidden property of a critical object: the number that names its
/// record.
#[cfg(feature = "std")]
pub(crate) const THE_CRITICAL: &str = "\u{1}ahk h critical object";

/// What a critical object stands for: the object every access of it goes to,
/// and the address of the critical section of the machine that the accesses
/// are made in.
///
/// The record lives on the record of the thread that runs the script, so that
/// the threads the script makes reach it as well: nothing of it is a static
/// of the process.
#[cfg(feature = "std")]
#[derive(Clone)]
pub struct TheCriticalObject {
    /// The object the critical object wraps.
    pub object: Value,
    /// The address of the critical section of the machine.
    pub section: i64,
}

/// The reason of a first parameter that is not an object: the v1-H hangs on
/// it and the v2-H answers `Parameter #1 invalid.`.
#[cfg(feature = "std")]
const THE_REASON_OF_A_FIRST_PARAMETER_THAT_IS_NO_OBJECT: &str = "measured on the two releases: a first parameter that is no object hangs the v1-H -- the probe wrote no line after the version and the process was killed at the timeout -- and the v2-H answers \"Parameter #1 invalid.\" (measured for a text); the tree refuses it with this reason and asks the machine for nothing";

/// The reason of the two numbers of a critical object that is no critical
/// object of the tree.
#[cfg(feature = "std")]
const THE_REASON_OF_NUMBERS_THAT_NAME_NOTHING: &str = "measured on the two releases: `CriticalObject(p1, p2)` makes the object again out of the two numbers that `CriticalObject(obj, 1)` and `CriticalObject(obj, 2)` answered, and a number that names no object of the fork was not measured -- a first parameter that is no object hangs the v1-H; the tree refuses the numbers with this reason";

/// The reason of a section that is not the one of the object.
#[cfg(feature = "std")]
const THE_REASON_OF_A_SECTION_OF_ANOTHER_OBJECT: &str = "measured on the two releases: `CriticalObject(p1, p2)` makes the object again out of the two numbers of one critical object, and a second number that is not the section of the first one was not measured; the tree refuses the two numbers with this reason";

/// The reason of a second parameter on an object that is no critical object.
#[cfg(feature = "std")]
const THE_REASON_OF_A_MODE_OF_A_PLAIN_OBJECT: &str = "measured on the two releases: `CriticalObject(obj, 1)` on an object that is no critical object answers 0 on the v1-H and an integer that is no address of an object on the v2-H (30118294961324108), which the tree does not carry; the tree refuses the call with this reason";

/// The reason of a shape that was not measured on the releases.
#[cfg(feature = "std")]
const THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED: &str = "measured on the two releases: this shape of `CriticalObject` was not measured -- the two releases answer an object for no argument, an object for a first parameter that is an object, the two numbers for the modes 1 and 2 of a critical object, an object for the mode 3 of a critical object and for the two numbers of a critical object -- and the tree refuses every other shape with this reason";

/// The reason of a critical object whose record is not there any more.
#[cfg(feature = "std")]
const THE_REASON_OF_A_RECORD_THAT_IS_NOT_THERE: &str = "the record of this critical object is not there any more: the run that made it ended, and the number it answered names nothing";

/// The reason of a number that is no section of the tree, and of a text that
/// is no number.
#[cfg(feature = "std")]
const THE_REASON_OF_A_FOREIGN_SECTION: &str = "measured on the two releases: the v1-H hangs on a number that is no critical section of its library and on a text that is no number -- the probe wrote no line after the version and the process was killed at the timeout -- and the v2-H answers the value and then throws \"An exception was thrown.\"; the tree refuses it and asks the machine for nothing";

/// The failure the library of the v2-H answers for an object: it reads the
/// property `1` of its own object, which the object of a script does not
/// have. An object that carries a property `1` was not measured.
#[cfg(feature = "std")]
const THE_FAILURE_OF_AN_OBJECT_OF_THE_H2: &str =
    "This value of type \"Object\" has no property named \"1\".";

/// The reason of a target without the std of the tree: a critical section is
/// made by a call of the machine.
#[cfg(not(feature = "std"))]
const THE_REASON_WITHOUT_THE_STD: &str = "the critical sections of `CriticalSection` are made by a call of the machine, and a target without the std of the tree makes no call of the machine";

/// `CriticalSection(cs := 0)`.
pub(crate) fn critical_section(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    #[cfg(feature = "std")]
    {
        the_call_with_the_std(rt, values, line)
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = (rt, values);
        Err(RuntimeError {
            message: THE_REASON_WITHOUT_THE_STD.to_string(),
            line,
        })
    }
}

/// The block of a `CRITICAL_SECTION` of the machine: forty bytes on a
/// machine of sixty-four bits and twenty-four on one of thirty-two.
#[cfg(all(feature = "std", target_pointer_width = "64"))]
type TheBlock = [u64; 5];

/// The block of a `CRITICAL_SECTION` of a machine that is not of sixty-four
/// bits.
#[cfg(all(feature = "std", not(target_pointer_width = "64")))]
type TheBlock = [u32; 6];

/// The call of the name under the std of the tree.
#[cfg(feature = "std")]
fn the_call_with_the_std(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    let the_v1 = rt.dialect().is_the_v1();
    // The v1 hands the variable of the caller over: a name that is written
    // bare is a reference, and the value is the one it holds.
    let given = match values.first() {
        Some(Value::Reference(reference)) => rt.read_reference(reference),
        other => other.cloned(),
    };
    let Some(given) = given else {
        return make_one(rt, line);
    };
    match &given {
        Value::Unset | Value::Skipped => make_one(rt, line),
        Value::Object(_) => {
            // Measured: the v1-H deletes the sections of the library and
            // answers 0, and the library of the v2-H fails on the property
            // `1` of its own object.
            if !the_v1 {
                return Err(RuntimeError {
                    message: THE_FAILURE_OF_AN_OBJECT_OF_THE_H2.to_string(),
                    line,
                });
            }
            delete_every_one(rt, line)?;
            Ok(Value::Int(0))
        }
        other => match other.to_number_strict() {
            // A number that is no address of a section makes one, the way
            // the default of the library does.
            Ok(number) if number as i64 == 0 => make_one(rt, line),
            Ok(number) => {
                let address = number as i64;
                if !rt.h_critical_sections.borrow().contains(&address) {
                    return Err(RuntimeError {
                        message: THE_REASON_OF_A_FOREIGN_SECTION.to_string(),
                        line,
                    });
                }
                delete_one(rt, address, line)?;
                Ok(Value::Int(if the_v1 { 0 } else { address }))
            }
            // The empty text makes one; any other text is no number.
            Err(_) => {
                if other.to_text().is_empty() {
                    make_one(rt, line)
                } else {
                    Err(RuntimeError {
                        message: THE_REASON_OF_A_FOREIGN_SECTION.to_string(),
                        line,
                    })
                }
            }
        },
    }
}

/// Make a critical section of the machine, and answer its address.
#[cfg(feature = "std")]
fn make_one(rt: &mut Runtime<'_>, line: u32) -> Result<Value, RuntimeError> {
    // The block stays for the whole run: a section that was deleted keeps
    // its memory, so that a number the script kept is never the address of
    // memory that was freed.
    let block: &'static mut TheBlock = Box::leak(Box::new(TheBlock::default()));
    let address = block as *mut TheBlock as i64;
    call_the_machine(rt, "InitializeCriticalSection", address, line)?;
    rt.h_critical_sections.borrow_mut().push(address);
    Ok(Value::Int(address))
}

/// Delete one critical section of the tree.
#[cfg(feature = "std")]
fn delete_one(rt: &mut Runtime<'_>, address: i64, line: u32) -> Result<(), RuntimeError> {
    call_the_machine(rt, "DeleteCriticalSection", address, line)?;
    rt.h_critical_sections.borrow_mut().retain(|held| *held != address);
    Ok(())
}

/// Delete every critical section of the tree.
#[cfg(feature = "std")]
fn delete_every_one(rt: &mut Runtime<'_>, line: u32) -> Result<(), RuntimeError> {
    let every: Vec<i64> = rt.h_critical_sections.borrow().clone();
    for address in every {
        call_the_machine(rt, "DeleteCriticalSection", address, line)?;
    }
    rt.h_critical_sections.borrow_mut().clear();
    Ok(())
}

/// Ask the machine for the function of `kernel32` that makes or deletes a
/// critical section.
#[cfg(feature = "std")]
fn call_the_machine(
    rt: &mut Runtime<'_>,
    function: &str,
    address: i64,
    line: u32,
) -> Result<(), RuntimeError> {
    let values = [
        Value::Text(format!("kernel32\\{function}").into()),
        Value::Text("Ptr".into()),
        Value::Int(address),
        Value::Text("Int".into()),
    ];
    crate::builtins::dll_call(rt, &values, line, 0).map(|_| ())
}

// ---- `CriticalObject` -------------------------------------------------------

/// `CriticalObject(obj := "", mode := 0)`.
///
/// **Measured on the two releases** (2026-12-06, through the launcher of
/// `scripts/h5-threads-probes`; the probes are in `scripts/h5-critical-probes`
/// and every run answered `violations=0`):
///
/// - both releases answer the name as a function of a script (`IsFunc` is 1
///   on the v1-H and the read of the v2-H answers a `Func`);
/// - `CriticalObject(obj)` answers an object -- `isobject=1` on the v1-H and
///   `type=Object` on the v2-H -- that is not the object it was made of
///   (`same_object=0`), and a read of a member of it answers what the object
///   holds and a write of a member of it is seen by the object it was made
///   of (`read=1 orig=1`);
/// - `CriticalObject(obj, 1)` and `CriticalObject(obj, 2)` answer **integers**
///   -- the reference of the object and the reference of the critical section
///   -- and two calls answer the same two numbers;
/// - `CriticalObject(obj, 3)` answers an object whose writes are seen by the
///   object it was made of;
/// - `CriticalObject(p1, p2)` -- the two numbers of a critical object --
///   answers an object that is not the first one (`rebuilt_same_as_c=0`) and
///   whose reads and writes go to the object the first one was made of;
/// - no argument answers a new object: two calls answer two objects, and a
///   member of one of them is written and read;
/// - a first parameter that is not an object **hangs the v1-H** and is refused
///   by the v2-H with `Parameter #1 invalid.`;
/// - `CriticalObject(obj, 1)` on an object that is no critical object answers
///   `0` on the v1-H and an integer on the v2-H;
/// - the counter of the page -- four threads, one million increments each
///   with the critical section taken by hand -- answers `count=4000000` on
///   both releases.
///
/// **What the tree answers:** the same answers. The record of a critical
/// object is on the record of the thread that runs the script, so that the
/// threads the script makes reach it by the two numbers; every read and every
/// write of a member of a critical object is made in the critical section of
/// the machine the record carries.
#[cfg(feature = "std")]
pub(crate) fn critical_object(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let the_v1 = rt.dialect().is_the_v1();
    // The v1 hands the variable of the caller over: a name that is written
    // bare is a reference, and the value is the one it holds.
    let given = match values.first() {
        Some(Value::Reference(reference)) => rt.read_reference(reference),
        other => other.cloned(),
    };
    let second = match values.get(1) {
        None | Some(Value::Unset) | Some(Value::Skipped) => None,
        Some(value) => Some(value.clone()),
    };
    let mode = second.as_ref().and_then(|value| value.to_number_strict().ok());
    if second.is_some() && mode.is_none() {
        return Err(RuntimeError {
            message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
            line,
        });
    }
    let mode = mode.map(|number| number as i64);
    match given {
        // No argument: an object of its own, that a member is written to and
        // read from.
        None | Some(Value::Unset) | Some(Value::Skipped) => {
            if mode.is_some() {
                return Err(RuntimeError {
                    message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
                    line,
                });
            }
            let object = crate::classes::object_with("object", Vec::new());
            make_a_critical_object(rt, object, line)
        }
        Some(Value::Object(_)) => {
            let token = the_token_of_a_critical_object(given.as_ref().unwrap_or(&Value::Unset));
            match (token, mode) {
                (Some(token), None) => {
                    // A critical object made of a critical object was not
                    // measured.
                    let _ = token;
                    Err(RuntimeError {
                        message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
                        line,
                    })
                }
                (Some(token), Some(1)) => Ok(Value::Int(token)),
                (Some(token), Some(2)) => match the_record_of(rt, token) {
                    Some(record) => Ok(Value::Int(record.section)),
                    None => Err(RuntimeError {
                        message: THE_REASON_OF_A_RECORD_THAT_IS_NOT_THERE.to_string(),
                        line,
                    }),
                },
                (Some(token), Some(3)) => Ok(the_critical_object(token)),
                (Some(_), Some(_)) => Err(RuntimeError {
                    message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
                    line,
                }),
                (None, None) => {
                    let object = given.clone().unwrap_or(Value::Unset);
                    make_a_critical_object(rt, object, line)
                }
                (None, Some(1)) => Err(RuntimeError {
                    message: THE_REASON_OF_A_MODE_OF_A_PLAIN_OBJECT.to_string(),
                    line,
                }),
                (None, Some(_)) => Err(RuntimeError {
                    message: THE_REASON_OF_A_SHAPE_THAT_WAS_NOT_MEASURED.to_string(),
                    line,
                }),
            }
        }
        // A first parameter that is not an object: the two numbers of a
        // critical object make it again, and anything else is refused.
        Some(other) => {
            let number = other.to_number_strict().ok().map(|number| number as i64);
            match (number, mode) {
                (Some(token), Some(section)) => {
                    let record = the_record_of(rt, token);
                    match record {
                        Some(record) if record.section == section => Ok(the_critical_object(token)),
                        Some(_) => Err(RuntimeError {
                            message: THE_REASON_OF_A_SECTION_OF_ANOTHER_OBJECT.to_string(),
                            line,
                        }),
                        None => Err(RuntimeError {
                            message: THE_REASON_OF_NUMBERS_THAT_NAME_NOTHING.to_string(),
                            line,
                        }),
                    }
                }
                _ => Err(RuntimeError {
                    message: if the_v1 {
                        THE_REASON_OF_A_FIRST_PARAMETER_THAT_IS_NO_OBJECT.to_string()
                    } else {
                        "Parameter #1 invalid.".to_string()
                    },
                    line,
                }),
            }
        }
    }
}

/// `CriticalObject` without the std of the tree: a critical section is made
/// by a call of the machine.
#[cfg(not(feature = "std"))]
pub(crate) fn critical_object(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Err(RuntimeError {
        message: THE_REASON_WITHOUT_THE_STD.to_string(),
        line,
    })
}

/// The object that stands for a critical object: an object of the script
/// that carries the number of its record.
#[cfg(feature = "std")]
fn the_critical_object(token: i64) -> Value {
    crate::classes::object_with("object", vec![(THE_CRITICAL, Value::Int(token))])
}

/// The number of the record of a critical object; nothing when the value is
/// not one.
#[cfg(feature = "std")]
pub(crate) fn the_token_of_a_critical_object(value: &Value) -> Option<i64> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.class != "object" {
        return None;
    }
    match object.value_of(THE_CRITICAL) {
        Some(Value::Int(token)) => Some(token),
        _ => None,
    }
}

/// The record of the thread that runs the script: the records of the
/// critical objects live on it, so that the threads the script makes reach
/// them as well.
#[cfg(feature = "std")]
fn the_root_of_the_run(
    rt: &mut Runtime<'_>,
) -> std::sync::Arc<crate::h::threads::live::TheThread> {
    let mut thread = rt.the_h_thread();
    loop {
        let parent = thread
            .parent
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        match parent {
            Some(parent) => thread = parent,
            None => return thread,
        }
    }
}

/// The record of a critical object of the run.
#[cfg(feature = "std")]
fn the_record_of(rt: &mut Runtime<'_>, token: i64) -> Option<TheCriticalObject> {
    let root = the_root_of_the_run(rt);
    root.critical_objects
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&token)
        .cloned()
}

/// Make a critical object of an object of the script: a section of the
/// machine, and a record on the thread that runs the script.
#[cfg(feature = "std")]
fn make_a_critical_object(
    rt: &mut Runtime<'_>,
    object: Value,
    line: u32,
) -> Result<Value, RuntimeError> {
    let section = make_one(rt, line)?;
    let section = section.to_number_strict().unwrap_or(0.0) as i64;
    let root = the_root_of_the_run(rt);
    let token = root
        .next_critical
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    root.critical_objects
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(token, TheCriticalObject { object, section });
    Ok(the_critical_object(token))
}

/// The read of a member of a critical object, in the critical section of its
/// record; nothing when the value is not a critical object.
#[cfg(feature = "std")]
pub(crate) fn read(
    target: &Value,
    name: &str,
    params: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, crate::runtime::RuntimeFailure>> {
    let token = the_token_of_a_critical_object(target)?;
    let Some(record) = the_record_of(rt, token) else {
        return Some(Err(the_failure_of_a_record_that_is_not_there(line)));
    };
    Some(in_the_section(rt, record.section, line, |rt| {
        rt.read_property_with(&record.object, name, params, line)
    }))
}

/// The write of a member of a critical object, in the critical section of its
/// record; nothing when the value is not a critical object.
#[cfg(feature = "std")]
pub(crate) fn write(
    target: &Value,
    name: &str,
    params: &[Value],
    value: &Value,
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<(), crate::runtime::RuntimeFailure>> {
    let token = the_token_of_a_critical_object(target)?;
    let Some(record) = the_record_of(rt, token) else {
        return Some(Err(the_failure_of_a_record_that_is_not_there(line)));
    };
    let value = value.clone();
    Some(in_the_section(rt, record.section, line, |rt| {
        rt.write_property_with(&record.object, name, params, value, line)
    }))
}

/// The failure of a critical object whose record is not there any more.
#[cfg(feature = "std")]
fn the_failure_of_a_record_that_is_not_there(line: u32) -> crate::runtime::RuntimeFailure {
    crate::runtime::RuntimeFailure::Error(RuntimeError {
        message: THE_REASON_OF_A_RECORD_THAT_IS_NOT_THERE.to_string(),
        line,
    })
}

/// Do what the access does while the critical section of the machine is
/// taken: the section is left whatever the access answers.
#[cfg(feature = "std")]
fn in_the_section<T>(
    rt: &mut Runtime<'_>,
    section: i64,
    line: u32,
    access: impl FnOnce(&mut Runtime<'_>) -> Result<T, crate::runtime::RuntimeFailure>,
) -> Result<T, crate::runtime::RuntimeFailure> {
    if let Err(error) = call_the_machine(rt, "EnterCriticalSection", section, line) {
        return Err(crate::runtime::RuntimeFailure::Error(error));
    }
    let answer = access(rt);
    let left = call_the_machine(rt, "LeaveCriticalSection", section, line);
    match (answer, left) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(failure), _) => Err(failure),
        (Ok(_), Err(error)) => Err(crate::runtime::RuntimeFailure::Error(error)),
    }
}
