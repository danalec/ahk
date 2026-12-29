//! The `Error` class, and the classes of v2 that derive from it.
//!
//! v2 throws an object of this class when something goes wrong, and the
//! script catches it. The object carries the message of the error, the
//! name of the thing that raised it -- `What` --, the detail that goes
//! with it -- `Extra` --, the file and the line of the script, and the
//! stack of the calls.
//!
//! The tree does not keep the stack: the script of the runner has no
//! file, and the stack of v2 names the file of every frame.
//!
//! The classes of the errors are a tree of their own. A property that is
//! not there is an `UnsetError`, a `MemberError` and a `PropertyError`
//! at the same time, and an index that is out of range is a `ValueError`
//! and an `IndexError`.
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::runtime::{Object, Runtime, RuntimeFailure, Value, put};
use crate::runtime::SharedCell;

/// The classes of the errors of v2: the name in lower case, the name as
/// v2 spells it, and the class each one derives from.
///
/// The list is the one of the documentation of v2, and the tree of the
/// classes is the one that the binary has.
pub(crate) const CLASSES: [(&str, &str, &str); 14] = [
    ("error", "Error", ""),
    ("memoryerror", "MemoryError", "error"),
    ("oserror", "OSError", "error"),
    ("targeterror", "TargetError", "error"),
    ("timeouterror", "TimeoutError", "error"),
    ("typeerror", "TypeError", "error"),
    ("unseterror", "UnsetError", "error"),
    ("membererror", "MemberError", "unseterror"),
    ("propertyerror", "PropertyError", "membererror"),
    ("methoderror", "MethodError", "membererror"),
    ("unsetitemerror", "UnsetItemError", "unseterror"),
    ("valueerror", "ValueError", "error"),
    ("indexerror", "IndexError", "valueerror"),
    ("zerodivisionerror", "ZeroDivisionError", "error"),
];

/// The name of a class of the errors, the way v2 spells it.
///
/// `None` means that the name is not one of the classes of the errors.
pub(crate) fn the_spelling_of(class: &str) -> Option<String> {
    let class = class.to_lowercase();
    CLASSES
        .iter()
        .find(|(name, _, _)| *name == class)
        .map(|(_, spelled, _)| spelled.to_string())
}

/// The class an error class derives from.
///
/// `None` means that the class is not one of the errors, or that it is
/// the root of the tree.
pub(crate) fn the_base_of(class: &str) -> Option<&'static str> {
    let class = class.to_lowercase();
    CLASSES
        .iter()
        .find(|(name, _, _)| *name == class)
        .map(|(_, _, base)| *base)
        .filter(|base| !base.is_empty())
}

/// The code of the error of the machine that a message carries.
///
/// The message of the machine is the code of the system and what it says:
/// "(2) The system cannot find the file specified." -- and the code of it
/// is the number that the `OSError` of the v2 carries as its `Number`.
pub(crate) fn the_number_of_the_error(message: &str) -> Option<i64> {
    let rest = message.strip_prefix('(')?;
    let end = rest.find(')')?;
    rest[..end].trim().parse::<i64>().ok()
}

/// The class of a failure, the way v2 names it.
///
/// v2 has a class for every kind of failure: a property that is not
/// there is a `PropertyError`, a value of the wrong type is a
/// `TypeError`, an item that has no value is an `UnsetItemError`, and
/// so on. The tree decides the class by the message of the failure,
/// because the message of v2 says what the failure is. A failure that
/// the table below does not know is of the class `Error`.
pub(crate) fn the_class_of(message: &str) -> &'static str {
    if message == "Out of memory." {
        return "MemoryError";
    }
    if message == "Divide by zero." {
        return "ZeroDivisionError";
    }
    // The message of the machine is the code of the system and what it
    // says: "(2) The system cannot find the file specified."
    // COM HRESULT errors begin with "(0x..." and carry class `Error`.
    if message.starts_with('(') && !message.starts_with("(0x") {
        return "OSError";
    }
    if message == "(0x80004001) Not implemented" {
        return "OSError";
    }
    // Measured on the binary of v2.0.19: a process of the
    // process family that is not there is a failure of the class
    // `TargetError` -- `ProcessGetName(999999)` answers it -- and the family
    // asks the desktop for the process, so the message is the one the
    // built-in gives.
    if message == "Target process not found." {
        return "TargetError";
    }
    // Measured on the binary of v2.0.19: a window of the window
    // family that is not there is a failure of the class `TargetError` too --
    // `WinGetID("zzz-nothing")` answers "Target window not found." with the
    // title in the `Extra`.
    if message == "Target window not found."
        || message == "Device not found"
        || message == "Component not found"
        || message == "Nonexistent menu item."
    {
        return "TargetError";
    }
    if message.contains("has no property named") {
        return "PropertyError";
    }
    if message.contains("has no method named") {
        return "MethodError";
    }
    if message == "Item has no value." || message == "The specified control does not exist." {
        return "UnsetItemError";
    }
    // Measured on the binary of v2.0.19: a variable that has
    // no value is an `UnsetError`.
    if message.contains("has not been assigned a value.") {
        return "UnsetError";
    }
    // Measured on the binary of v2.1-alpha.39: the value of a call that
    // answered `unset` is read by nothing but `IsSet` and the `??`, and
    // every other use of it is the `UnsetError` "No value was returned.".
    if message == "No value was returned." {
        return "UnsetError";
    }
    if message == "Invalid index." || message.starts_with("Invalid search start index of ") {
        return "IndexError";
    }
    if message == "Invalid value."
        || message == "Invalid Length."
        || message == "Invalid arg type."
        || message == "Invalid return type."
        || message == "Invalid callout"
        || message == "Invalid key name."
        || message == "Invalid control type."
        || message.contains("percentage between -100 and 100")
        || message.ends_with(" must not be omitted in this case.")
        || message.ends_with(" is invalid.")
    {
        return "ValueError";
    }
    // Measured on the binary of v2.1-alpha.39: the callback that a `HotIf`
    // or a `Hotkey` refuses is a value that is not valid, and the failure
    // is of the class `ValueError` -- `HotIf(F)` for a function `F` that
    // takes no parameter and `Hotkey("F1", F)` for one that takes two.
    if message == "Invalid callback function." {
        return "ValueError";
    }
    // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the parameter
    // of a `HotIf` that is not a condition is a value that is not valid --
    // `HotIf(1)` and `HotIf("F1")` are both refused with the class
    // `ValueError`.
    if message.starts_with("Parameter #1 must match an existing #HotIf expression.") {
        return "ValueError";
    }
    // Measured on the binary of v2.0.33: the `StrGet` of a text is refused
    // with "Parameter #1 invalid.", and the failure is of the class
    // `ValueError`.
    if message.starts_with("Parameter #") && message.ends_with("invalid.") {
        return "ValueError";
    }
    // Measured on the binary of v2.0.33: the call of a class
    // that v2 does not make is refused with "Invalid base." -- the `File`,
    // the `Func`, the `BoundFunc`, the `Closure`, the `RegExMatchInfo` and
    // the classes of the controls of a window -- and the failure is of the
    // class `ValueError`.
    if message == "Invalid base." {
        return "ValueError";
    }
    if message == "Invalid parameter(s)."
        || message == "the bytes do not fit in the buffer."
        || message == "the offset of a buffer may not be negative."
        || message == "the offset of a number cannot be negative."
        || message == "the offset of an address may not be negative."
    {
        return "ValueError";
    }
    // Measured on the binary of v2.0.33: the `GroupAdd` whose name is
    // blank is refused with "Blank group name.", and the failure is of the
    // class `ValueError`.
    if message == "Blank group name." {
        return "ValueError";
    }
    // A parameter that may not be left out in this case is a value that
    // is not valid.
    if message.ends_with(" must not be omitted in this case.") {
        return "ValueError";
    }
    // The options of a dialog that v2 does not know are a value that
    // is not valid.
    if message == "Invalid option." {
        return "ValueError";
    }
    // Measured on the binary of v2.0.19: the dynamic
    // assignment that wants a global declaration is of the class `Error`,
    // and not of the class of the values that are of the wrong type.
    if message == "This dynamic assignment requires a \"global\" declaration." {
        return "Error";
    }
    if message.starts_with("Expected a ")
        || message.starts_with("Expected an ")
        || message.contains(" requires ")
        || message == "Value not enumerable."
        || message == "Type mismatch."
    {
        return "TypeError";
    }
    // The messaging of the `Script` of KeySharp v0.0.0.19: a `Send` that
    // outwaits its timeout is a `TimeoutError`, and a target whose
    // original process ended is a `TargetError` -- the words of the
    // `Script.Send` and the `Task` of its source.
    if message.contains("did not answer within") {
        return "TimeoutError";
    }
    if message.contains("is not running or exited before it answered") {
        return "TargetError";
    }
    "Error"
}

/// Whether a name is one of the classes of the errors.
pub(crate) fn is_a_class(class: &str) -> bool {
    // The name is read without a copy of it: the question is asked for every
    // call of a built-in.
    CLASSES
        .iter()
        .any(|(name, _, _)| name.eq_ignore_ascii_case(class))
}

/// The properties an error carries.
const PROPERTIES: [&str; 6] = ["message", "what", "extra", "file", "line", "stack"];

/// The methods an error has: the constructor, and the ones every object
/// has.
const METHODS: [&str; 11] = [
    "__new",
    "show",
    "ownprops",
    "hasownprop",
    "defineprop",
    "deleteprop",
    "getownpropdesc",
    "hasprop",
    "hasmethod",
    "getmethod",
    "hasbase",
];

/// The names an error answers: its properties and its methods.
pub(crate) fn names() -> Vec<&'static str> {
    PROPERTIES.iter().chain(METHODS.iter()).copied().collect()
}

/// The object an `Error` makes.
///
/// `Error(Message, What, Extra)`: the message is what the error says,
/// `What` names the thing that raised it, and `Extra` is the detail.
/// The class of the error is the one of the name that was called, and a
/// message that is not given is the name of the class.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39 and on the
/// binary of the v2-H: the `What` that the call does not give -- the
/// parameter that is not there, or the hole between two commas, which the
/// call hands over as the value that is not there -- is the name of the
/// thing that runs where the object is made, and a `What` that the call
/// gives is kept as it is, even when it is the empty text. The `throw` does
/// not name the object again.
pub(crate) fn construct(
    class: &str,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    // The `OSError` of the v2 is the error of the machine: the first
    // parameter of it is the code of the error and not the message of it,
    // and the message is the code and the text that the machine says about
    // it.
    let (message, number) = if class.eq_ignore_ascii_case("oserror") {
        the_message_of_the_os_error(arguments, rt)
    } else {
        (
            arguments
                .first()
                .map(|value| value.to_text())
                .unwrap_or_else(|| the_spelling_of(class).unwrap_or_default()),
            None,
        )
    };
    let what = match arguments.get(1) {
        None | Some(Value::Unset) => rt.the_name_of_the_maker_of_an_error_of_the_v2(),
        Some(value) => value.to_text(),
    };
    let extra = arguments
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    Ok(error_value_of(
        class,
        &message,
        &what,
        &extra,
        line,
        rt.script_path().unwrap_or(""),
        &rt.the_stack(),
        number,
    ))
}

/// The message of the `OSError` of the v2, and the code that it carries.
///
/// The first parameter of the class is the code of the error of the machine
/// and not the message of it, and the message is the code and the text
/// that the machine says about it.
///
/// Measured on the binary of v2.0.33: the `OSError()` that follows a
/// native call that failed answers "(87) The parameter is incorrect.", the
/// `OSError(0)` answers "(0) " -- the text of the code zero is not there
/// -- and the `OSError("the text")` answers "the text".
fn the_message_of_the_os_error(
    arguments: &[Value],
    rt: &mut Runtime,
) -> (String, Option<i64>) {
    let first = arguments.first();
    // A text is the message of the error, and not a code: the v2 reads the
    // parameter as a number only when it is one.
    if let Some(Value::Text(text)) = first {
        return (text.to_string(), None);
    }
    let code = match first {
        Some(value) => value.to_number().unwrap_or(0.0) as i64,
        // The error of the script is the one that its last native call
        // left: the v2 keeps it, and the tree keeps it too.
        None => rt.the_last_error(),
    };
    // The v2 never shows "Error: (0) The operation completed
    // successfully.".
    let text = if code == 0 {
        String::new()
    } else {
        rt.desktop().the_text_of_an_error(code).unwrap_or_default()
    };
    (format!("({code}) {text}"), Some(code))
}

/// The object of an error, with the properties of it.
///
/// The error of the runtime is an object of the class of the failure,
/// and the object that the script throws is one too.
/// The object of an error, of the class it was made of.
#[allow(clippy::too_many_arguments)]
pub(crate) fn error_value_of(
    class: &str,
    message: &str,
    what: &str,
    extra: &str,
    line: u32,
    file: &str,
    stack: &str,
    number: Option<i64>,
) -> Value {
    let mut properties = BTreeMap::new();
    // Measured on the binary of v2.0.19: the own properties
    // of an error are the ones that v2 spells: "Extra", "File", "Line",
    // "Message", "Stack" and "What".
    put(&mut properties, "Message", Value::Text(message.to_string().into()));
    put(&mut properties, "What", Value::Text(what.to_string().into()));
    put(&mut properties, "Extra", Value::Text(extra.to_string().into()));
    // The file of the script, when the host gave one; the script that
    // comes on the standard input has no file of its own.
    put(&mut properties, "File", Value::Text(file.to_string().into()));
    put(&mut properties, "Line", Value::Int(line as i64));
    // Measured on the binary of v2.0.19: the stack names
    // every frame of the call that failed -- the file of it, the line,
    // the name of the frame and the source of the line -- and the last
    // line names the section that starts the script.
    put(&mut properties, "Stack", Value::Text(stack.to_string().into()));
    // The `OSError` of the v2 carries the code of the error of the machine
    // as a property of its own: measured on the binary of v2.0.33, the
    // `OSError(87)` has the `Number` at 87.
    if let Some(number) = number {
        put(&mut properties, "Number", Value::Int(number));
    }
    Value::Object(SharedCell::new(Object {
        class: class.to_lowercase(),
        properties,
    }))
}

/// A method of an `Error`.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    match method.to_lowercase().as_str() {
        "__new" => {
            let Value::Object(object) = this else {
                return Some(construct("error", arguments, rt, line));
            };
            let inst_class = object.borrow().class.clone();
            let chain = rt.class_chain(&inst_class);
            let error_base = chain
                .iter()
                .find(|c| {
                    the_spelling_of(c).is_some() || the_message_of_the_extension(c).is_some()
                })
                .cloned()
                .unwrap_or_else(|| "error".to_string());
            let (message, number) = if error_base.eq_ignore_ascii_case("oserror") {
                the_message_of_the_os_error(arguments, rt)
            } else {
                let default_msg = || {
                    the_message_of_the_extension(&error_base)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| the_spelling_of(&error_base).unwrap_or_default())
                };
                (
                    arguments
                        .first()
                        .filter(|v| !matches!(v, Value::Unset | Value::Skipped))
                        .map(|value| value.to_text())
                        .unwrap_or_else(default_msg),
                    None,
                )
            };
            let what = match arguments.get(1) {
                None | Some(Value::Unset | Value::Skipped) => {
                    rt.the_name_of_the_maker_of_an_error_of_the_v2()
                }
                Some(value) => value.to_text(),
            };
            let extra = arguments
                .get(2)
                .filter(|v| !matches!(v, Value::Unset | Value::Skipped))
                .map(|value| value.to_text())
                .unwrap_or_default();
            let file = rt.script_path().unwrap_or("").to_string();
            let stack = rt.the_stack();
            {
                let mut borrowed = object.borrow_mut();
                put(&mut borrowed.properties, "Message", Value::Text(message.into()));
                put(&mut borrowed.properties, "What", Value::Text(what.into()));
                put(&mut borrowed.properties, "Extra", Value::Text(extra.into()));
                put(&mut borrowed.properties, "File", Value::Text(file.into()));
                put(&mut borrowed.properties, "Line", Value::Int(line as i64));
                put(&mut borrowed.properties, "Stack", Value::Text(stack.into()));
                if let Some(number) = number {
                    put(&mut borrowed.properties, "Number", Value::Int(number));
                }
            }
            Some(Ok(Value::Text("".into())))
        }
        // `Error.Show` is a v2.1 method; gate on v2.1 dialect so v2/h2 keep rejecting it.
        "show" if rt.dialect().the_v2_1_mode_is_carried() => {
            let Value::Object(object) = this else {
                return None;
            };
            let borrowed = object.borrow();
            let text = ["message", "what", "extra"]
                .iter()
                .filter_map(|key| borrowed.value_of(key))
                .map(|value| value.to_text().to_string())
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            drop(borrowed);
            rt.push_output(text);
            Some(Ok(Value::Text("".into())))
        }
        _ => None,
    }
}

/// A property of an `Error`.
///
/// The properties of an error live in the table of the object, and the
/// runtime reads them there.
pub(crate) fn property(
    _name: &str,
    _this: &Value,
    _rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    None
}

/// A property of an `Error` that is written.
///
/// The properties of an error live in the table of the object, and the
/// runtime writes them there.
pub(crate) fn set_property(
    _name: &str,
    _this: &Value,
    _value: Value,
    _rt: &mut Runtime,
    _line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    None
}

/// The classes of the errors that the `ks` dialect adds: the name in
/// lower case, the name as KeySharp spells it, the class each one derives
/// from, and the message it carries when the caller gives it none.
///
/// The `ArgumentError` is the error of a call that left out a parameter or
/// passed one that was unset, and the `UnsupportedError` is the error of
/// an operation the platform of the machine cannot do. They are of the
/// `ks` dialect alone: the v2.0.19 has neither of them.
pub(crate) const KS_CLASSES: [(&str, &str, &str, &str); 2] = [
    (
        "argumenterror",
        "ArgumentError",
        "error",
        "A required parameter was omitted or unset.",
    ),
    ("unsupportederror", "UnsupportedError", "oserror", ""),
];

/// Whether `class` is one of the KeySharp-specific error subclasses.
pub(crate) fn is_a_ks_class(class: &str) -> bool {
    KS_CLASSES
        .iter()
        .any(|(name, _, _, _)| name.eq_ignore_ascii_case(class))
}

/// The parent error class of a KeySharp-specific error subclass.
pub(crate) fn the_ks_base_of(class: &str) -> Option<&'static str> {
    KS_CLASSES
        .iter()
        .find(|(name, _, _, _)| name.eq_ignore_ascii_case(class))
        .map(|(_, _, base, _)| *base)
        .filter(|base| !base.is_empty())
}

/// The message a class of the errors of the `ks` dialect carries when the
/// caller gives it none.
pub(crate) fn the_message_of_the_extension(class: &str) -> Option<&'static str> {
    let class = class.to_lowercase();
    KS_CLASSES
        .iter()
        .find(|(name, _, _, _)| *name == class)
        .map(|(_, _, _, message)| *message)
}

/// The object of an error of the `ks` dialect.
///
/// The `What` that the call does not give is the name of the thing that runs
/// where the object is made, the way it is for the errors of v2: the two
/// classes are made the way the errors of v2 are, and the `throw` does not
/// name the object again.
pub(crate) fn construct_the_extension(
    class: &str,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let default = the_message_of_the_extension(class)?;
    let message = arguments
        .first()
        .map(|value| value.to_text())
        .unwrap_or_else(|| default.to_string());
    let what = match arguments.get(1) {
        None | Some(Value::Unset) => rt.the_name_of_the_maker_of_an_error_of_the_v2(),
        Some(value) => value.to_text(),
    };
    let extra = arguments
        .get(2)
        .map(|value| value.to_text())
        .unwrap_or_default();
    Some(Ok(error_value_of(
        &class.to_lowercase(),
        &message,
        &what,
        &extra,
        line,
        rt.script_path().unwrap_or(""),
        &rt.the_stack(),
        None,
    )))
}
