//! The handles of the AHK_H: what the pointer names of the fork answer in
//! this tree.
//!
//! The fork answers the address of a structure of its own with `GetVar`,
//! `FindFunc`, `FindLabel`, `A_ScriptStruct` and `A_GlobalStruct`, and its
//! pages read those structures with `Struct` over the layouts of its C++
//! classes (`_AHKVar`, `_AHKFunc`, `_AHKLabel`). This tree has none of
//! those structures, and the decision D2 of the plan says what it answers
//! instead: **a handle is an object of the class `Handle` that names a
//! variable, a function or a label of the script**, and the names that
//! consume a handle -- `Alias`, and the exports of the phase H5 -- ask the
//! object for what it names. No address is answered: a `Struct` over a
//! handle is told the reason ([`the_reason_of_a_struct`]).
//!
//! The handle is opaque: the two properties that hold what it names begin
//! with a character a script cannot write in a key, the way the hidden
//! properties of an instance of the `Struct` do. The page says that
//! `FindFunc` and `FindLabel` answer 0 when they find nothing, and the tree
//! answers 0 too.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec;

use crate::runtime::{Reference, Value};

/// The class of a handle, the key the tree keeps it under.
pub(crate) const THE_CLASS: &str = "handle";

/// What the handle names: a variable, a function or a label of the script,
/// the script that runs, or the globals of it.
const THE_KIND: &str = "\u{1}handle kind";

/// The variable the handle is of (a reference), or the name of what it is of.
const THE_OF: &str = "\u{1}handle of";

const A_VARIABLE: &str = "variable";
const A_FUNCTION: &str = "function";
const A_LABEL: &str = "label";
const THE_SCRIPT: &str = "script";
const THE_GLOBALS: &str = "globals";
/// A variable, a function or a label of a thread the script made.
const OF_A_THREAD: &str = "of a thread";

/// What a handle names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TheNamed {
    /// A variable of the script, by the reference that reads and writes it.
    Variable(Reference),
    /// A function of the script, by its name as the page was given it.
    Function(String),
    /// A label of the script, by its name.
    Label(String),
    /// The script that runs: `A_ScriptStruct`.
    Script,
    /// The globals of the script: `A_GlobalStruct`.
    Globals,
    /// A variable, a function or a label of a thread the script made: the
    /// name it has in that thread, and the number that names the thread.
    OfAThread {
        what: String,
        name: String,
        number: i64,
    },
}

/// The handle of a variable of the script.
pub(crate) fn of_a_variable(reference: Reference) -> Value {
    of(A_VARIABLE, Value::Reference(Box::new(reference)))
}

/// The handle of a function of the script.
pub(crate) fn of_a_function(name: &str) -> Value {
    of(A_FUNCTION, Value::Text(name.into()))
}

/// The handle of a label of the script.
pub(crate) fn of_a_label(name: &str) -> Value {
    of(A_LABEL, Value::Text(name.into()))
}

/// The handle of the script that runs: `A_ScriptStruct`.
pub(crate) fn of_the_script() -> Value {
    of(THE_SCRIPT, Value::Int(1))
}

/// The handle of the globals of the script: `A_GlobalStruct`.
pub(crate) fn of_the_globals() -> Value {
    of(THE_GLOBALS, Value::Int(1))
}

/// The handle of a variable, of a function or of a label of a thread the
/// script made: the exports of a thread answer one of these where the fork
/// answers the address of the variable, of the function or of the label of
/// the thread.
#[cfg(feature = "std")]
pub(crate) fn of_a_thread(what: &str, name: &str, number: i64) -> Value {
    of(
        OF_A_THREAD,
        Value::List(vec![
            Value::Text(what.into()),
            Value::Text(name.into()),
            Value::Int(number),
        ]),
    )
}

fn of(kind: &str, named: Value) -> Value {
    crate::classes::object_with(
        THE_CLASS,
        vec![(THE_KIND, Value::Text(kind.into())), (THE_OF, named)],
    )
}

/// What the value names, when the value is a handle; nothing when it is not.
pub(crate) fn the_named_of(value: &Value) -> Option<TheNamed> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.class != THE_CLASS {
        return None;
    }
    let kind = object.value_of(THE_KIND)?.to_text();
    let named = object.value_of(THE_OF)?;
    Some(match kind.as_str() {
        A_VARIABLE => {
            let Value::Reference(reference) = named else {
                return None;
            };
            TheNamed::Variable(*reference)
        }
        A_FUNCTION => TheNamed::Function(named.to_text().to_string()),
        A_LABEL => TheNamed::Label(named.to_text().to_string()),
        THE_SCRIPT => TheNamed::Script,
        THE_GLOBALS => TheNamed::Globals,
        OF_A_THREAD => {
            let Value::List(items) = named else {
                return None;
            };
            let [what, name, number] = items.as_slice() else {
                return None;
            };
            TheNamed::OfAThread {
                what: what.to_text().to_string(),
                name: name.to_text().to_string(),
                number: number.to_number().unwrap_or(0.0) as i64,
            }
        }
        _ => return None,
    })
}

/// The sentence that says what the handle names.
pub(crate) fn the_sentence_of(named: &TheNamed) -> String {
    match named {
        TheNamed::Variable(reference) => {
            alloc::format!(
                "the handle names the variable {} of the script",
                reference.name
            )
        }
        TheNamed::Function(name) => {
            alloc::format!("the handle names the function {name} of the script")
        }
        TheNamed::Label(name) => {
            alloc::format!("the handle names the label {name} of the script")
        }
        TheNamed::Script => "the handle names the script that runs".to_string(),
        TheNamed::Globals => "the handle names the globals of the script".to_string(),
        TheNamed::OfAThread {
            what,
            name,
            number,
        } => {
            alloc::format!("the handle names the {what} {name} of the thread {number}")
        }
    }
}

/// Why a `Struct` is not laid over the value, when the value is a handle.
///
/// The examples of the pages of the fork read the members of `_AHKVar` out
/// of a `GetVar` pointer; the plan says that they are answered with the
/// reason and not with a crash, and this is the reason.
pub(crate) fn the_reason_of_a_struct(value: &Value) -> Option<String> {
    let named = the_named_of(value)?;
    Some(alloc::format!(
        "{}: it is a handle of this tree and not an address, and the layouts of the fork (_AHKVar, _AHKFunc, _AHKLabel) describe the memory of the fork, which this tree does not have",
        the_sentence_of(&named)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_names_what_it_was_made_of() {
        let reference = Reference {
            name: "var".to_string(),
            scope: crate::runtime::Scope::Global,
            alias: false,
            owner: None,
            scope_cell: None,
            prop_ref: None,
        };
        let handle = of_a_variable(reference.clone());
        assert_eq!(the_named_of(&handle), Some(TheNamed::Variable(reference)));
        assert_eq!(
            the_named_of(&of_a_function("MyFunc")),
            Some(TheNamed::Function("MyFunc".to_string()))
        );
        assert_eq!(
            the_named_of(&of_a_label("MyLabel")),
            Some(TheNamed::Label("MyLabel".to_string()))
        );
        assert_eq!(the_named_of(&of_the_script()), Some(TheNamed::Script));
        assert_eq!(the_named_of(&of_the_globals()), Some(TheNamed::Globals));
    }

    #[test]
    fn a_value_that_is_not_a_handle_names_nothing() {
        assert_eq!(the_named_of(&Value::Int(0)), None);
        assert_eq!(the_named_of(&Value::Text("var".into())), None);
        assert_eq!(the_named_of(&crate::classes::object("object")), None);
        assert_eq!(
            the_named_of(&crate::classes::buffer::of_bytes(alloc::vec![0; 4])),
            None
        );
    }

    #[test]
    fn the_reason_of_a_struct_is_given_for_a_handle_alone() {
        let handle = of_a_label("MyLabel");
        let reason = the_reason_of_a_struct(&handle).expect("the handle has a reason");
        assert!(reason.contains("the label MyLabel"), "{reason}");
        assert!(reason.contains("not an address"), "{reason}");
        assert_eq!(the_reason_of_a_struct(&Value::Int(0)), None);
    }
}
