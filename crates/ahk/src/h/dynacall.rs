//! The `DynaCall` object of the AHK_H: the function of a library held in
//! a value, with its types and its defaults.
//!
//! `DynaCall("kernel32\\Sleep", "ui", 100)` answers an object that is
//! called with the arguments of the call -- `TrueSleep(1000)` -- and that
//! is called too by a name it is read with: `Msg.NewText` is
//! `Msg("NewText")`, `Msg["NewText"]` is `Msg("NewText")` as well, and
//! `Msg.Str("NewTitle")` is the call whose answer is a `Str` -- the name of
//! a method is the type of the answer of the call, the way the fork reads
//! the first parameter of a call. `base` and `__Class` are the properties
//! of every object, and a call that wants them for an argument writes them
//! in brackets.
//!
//! The object keeps its definition in hidden properties: it is a value
//! like every value, it is copied and held without the runtime, and
//! `native.rs` reads it back at every call. The types are kept as
//! `DllCall` spells them (`UInt*`), so that there is one spelling of a
//! type in the tree.
//!
//! The class of the object is `"\u{1}dynacall"`: the name of the class is
//! the name of the function that makes the object, and a class a dialect
//! carries by the name `DynaCall` would turn the call of the built-in
//! into a construction. `Type()` spells it `DynaCall` (the tree's
//! reading: no binary of the fork was at hand to ask).

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::h::native::{TheDefinition, TheNative, TheType};
use crate::runtime::{Runtime, RuntimeFailure, Value};

pub(crate) const THE_CLASS: &str = "\u{1}dynacall";
const THE_TARGET: &str = "\u{1}native target";
const THE_TYPES: &str = "\u{1}native types";
const THE_ANSWER: &str = "\u{1}native answer";
const THE_CDECL: &str = "\u{1}native cdecl";
const THE_ORDER: &str = "\u{1}native order";
const THE_DEFAULTS: &str = "\u{1}native defaults";

#[cfg(feature = "std")]
static ANY_DYNACALL_CREATED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Whether any `DynaCall` / `MCodeH` callable object has been created.
#[inline]
pub(crate) fn any_created() -> bool {
    #[cfg(feature = "std")]
    return ANY_DYNACALL_CREATED.load(core::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "std"))]
    true
}

/// The object of a native function.
pub(crate) fn make(native: &TheNative) -> Value {
    #[cfg(feature = "std")]
    ANY_DYNACALL_CREATED.store(true, core::sync::atomic::Ordering::Relaxed);
    let types = native
        .definition
        .parameters
        .iter()
        .map(|parameter| Value::Text(parameter.the_name().into()))
        .collect::<Vec<_>>();
    let order = native
        .definition
        .order
        .iter()
        .map(|place| Value::Int(*place as i64))
        .collect();
    crate::classes::object_with(
        THE_CLASS,
        vec![
            (THE_TARGET, native.target.clone()),
            (THE_TYPES, Value::List(types)),
            (
                THE_ANSWER,
                Value::Text(
                    crate::h::native::the_name_of_the_type(native.definition.returns).to_string().into(),
                ),
            ),
            (THE_CDECL, Value::Int(native.definition.cdecl as i64)),
            (THE_ORDER, Value::List(order)),
            (THE_DEFAULTS, Value::List(native.defaults.clone())),
        ],
    )
}

/// The native function an object holds.
pub(crate) fn of_the_object(value: &Value) -> Option<TheNative> {
    let Value::Object(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.class != THE_CLASS {
        return None;
    }
    let target = object.value_of(THE_TARGET)?;
    let Value::List(types) = object.value_of(THE_TYPES)? else {
        return None;
    };
    let mut parameters = Vec::with_capacity(types.len());
    for kind in &types {
        let (kind, output) = crate::dll::parse_type(&kind.to_text())?;
        parameters.push(TheType { kind, output });
    }
    let returns = crate::dll::parse_type(&object.value_of(THE_ANSWER)?.to_text())?.0;
    let cdecl = matches!(object.value_of(THE_CDECL)?, Value::Int(1));
    let Value::List(order) = object.value_of(THE_ORDER)? else {
        return None;
    };
    let order: Option<Vec<usize>> = order
        .iter()
        .map(|place| match place {
            Value::Int(native) => Some(*native as usize),
            _ => None,
        })
        .collect();
    let order = order?;
    let Value::List(defaults) = object.value_of(THE_DEFAULTS)? else {
        return None;
    };
    Some(TheNative {
        target,
        definition: TheDefinition { parameters, returns, cdecl, order },
        defaults,
    })
}

/// The call of the object with values that are read already: the
/// arguments in the order of the call.
pub(crate) fn called_with(
    this: &Value,
    values: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let native = of_the_object(this)?;
    Some(native.call(rt, values, line).map_err(RuntimeFailure::Error))
}

/// The value that a name takes in the place of a parameter of the call: the
/// number at the start of a text when the parameter is a number -- nought
/// when the text does not start with one -- and the name itself when the
/// parameter is a text.
///
/// Measured on the binaries of the releases, with `abs` of the C library
/// (`m := DynaCall("msvcrt\abs", "i")`): the name of a method and the key of
/// a property are read that way under the v2-H -- `m.6` is `abs(6)`, `m.Int`
/// is `abs(0)` and `m.6(7)` is `abs(6)`, the name being the first argument --
/// and the keys of an index are read that way under the v1-H alone --
/// `m["6"]` is `abs(6)` and `m["Int"]` is `abs(0)` there. Under the v2-H the
/// keys of an index are read like the arguments of a call: a text in the
/// place of a parameter that is a number is passed as the address of the
/// text (`m["6"]` is `abs(<the address>)` and `m("6")` is the same), which
/// the tree does not carry.
pub(crate) fn the_value_of_a_key(native: &TheNative, place: usize, key: &Value) -> Value {
    let Some(parameter) = native
        .definition
        .order
        .get(place)
        .and_then(|index| native.definition.parameters.get(*index))
    else {
        return key.clone();
    };
    if parameter.kind.is_text() {
        return key.clone();
    }
    match key {
        Value::Text(text) => crate::v1::the_number_at_the_start_of_a_text(text)
            .unwrap_or(Value::Int(0)),
        other => other.clone(),
    }
}

/// The value that the name of a method, or the key of a property, takes as
/// the first argument of the call.
pub(crate) fn the_value_of_a_name(method: &str, native: &TheNative) -> Value {
    the_value_of_a_key(native, 0, &Value::Text(method.to_string().into()))
}

/// The call of the object with the keys of one pair of brackets.
///
/// Measured on the binaries of the releases: the keys are the arguments of
/// one call, and a text key is the number at its start under the h1 alone --
/// the v1-H answers `abs(6)` for `m["6"]` and `abs(0)` for `m["Int"]`. Under
/// the h2 the v2-H passes the address of the text, as it does for an
/// argument of a call, and the keys go through the reading of an argument
/// here.
pub(crate) fn called_with_the_keys(
    this: &Value,
    keys: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let native = of_the_object(this)?;
    let the_h1 = rt.dialect().the_name_of_a_method_is_the_type_of_the_answer();
    let values: Vec<Value> = keys
        .iter()
        .enumerate()
        .map(|(place, key)| {
            if the_h1 {
                the_value_of_a_key(&native, place, key)
            } else {
                key.clone()
            }
        })
        .collect();
    Some(native.call(rt, &values, line).map_err(RuntimeFailure::Error))
}

/// The call of the object with the name of a property for the first argument.
pub(crate) fn called_with_the_name(
    this: &Value,
    name: &str,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let native = of_the_object(this)?;
    let value = the_value_of_a_name(name, &native);
    Some(native.call(rt, &[value], line).map_err(RuntimeFailure::Error))
}

/// The native function of the object with the name of a method read the way
/// the dialect reads it, and the value that the name gives to the call when
/// the dialect reads it as an argument of it.
///
/// **Under the h1 the name of the method is the type of the answer of the
/// call** and the arguments of the call are the rest: the v1-H reads the
/// first parameter of a call as the type of the answer when it is a text
/// that is not empty (`source/script2.cpp:13928-13939`), and the parameter
/// is no argument of the call whatever it is. Measured on the binary of the
/// v1-H, `f.Int(6, 7, 2)` is `MulDiv(6, 7, 2)`, `f[""](6, 7, 2)` is
/// `MulDiv(6, 7, 2)` as well -- the empty name gives no type -- and
/// `f.NewText(6, 7, 2)` is `Invalid return type.`, which is why the page
/// says that `base` and `__Class` are not asked for with a dot. **Under the
/// h2 there is no such slot**: measured on the binary of the v2-H,
/// `f.Int(6, 7, 2)` is the call with `Int` for the first argument
/// (`MulDiv(0, 6, 7)`), the way the property `f.Int` is the call with `Int`
/// for the first argument. The property and the item are not calls under
/// either gate, and they keep the name for the first argument.
///
/// `None` when the value is no object of a `DynaCall`.
pub(crate) fn the_native_of_a_method(
    method: &str,
    this: &Value,
    rt: &Runtime,
    line: u32,
) -> Option<Result<(TheNative, Option<Value>), RuntimeFailure>> {
    let mut native = of_the_object(this)?;
    if !rt.dialect().the_name_of_a_method_is_the_type_of_the_answer() {
        let value = the_value_of_a_name(method, &native);
        return Some(Ok((native, Some(value))));
    }
    if method.is_empty() {
        return Some(Ok((native, None)));
    }
    match crate::h::native::the_answer_of_the_first_argument(method) {
        Ok(kind) => native.definition.returns = kind,
        Err(crate::h::native::TheAnswerOfACall::NoType) => {
            // Measured on the binary of the v1-H: the exception that a `catch`
            // takes has `:=` for its `What`, "Invalid return type." for its
            // `Message` and an empty `Extra` -- in the auto-execute section and
            // in a function alike.
            return Some(Err(RuntimeFailure::Detailed(
                crate::runtime::RuntimeError {
                    message: "Invalid return type.".into(),
                    line,
                },
                crate::runtime::Detail {
                    what: ":=".into(),
                    extra: "".into(),
                },
            )));
        }
        Err(crate::h::native::TheAnswerOfACall::AnAddress) => {
            return Some(Err(RuntimeFailure::Error(crate::runtime::RuntimeError {
                message: "the answer of a call that is an address is not carried".into(),
                line,
            })));
        }
    }
    Some(Ok((native, None)))
}

/// A method of the object, with the values of the call read already.
pub(crate) fn the_call_of_a_method(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let (native, name) = match the_native_of_a_method(method, this, rt, line)? {
        Ok(read) => read,
        Err(failure) => return Some(Err(failure)),
    };
    let values = match name {
        None => arguments.to_vec(),
        Some(name) => {
            let mut values = Vec::with_capacity(arguments.len() + 1);
            values.push(name);
            values.extend_from_slice(arguments);
            values
        }
    };
    Some(native.call(rt, &values, line).map_err(RuntimeFailure::Error))
}

/// A method of the object that comes through `classes::call`.
///
/// **No measured path of the two gates reaches it**: a method call is
/// answered by the runtime before `classes::call` is asked
/// (`call_method_on` and `call_a_method_of_an_object` read the name of a
/// `DynaCall` the same way), `own_method` serves the enumerators alone, an
/// item is answered before `__Item` is asked, and the text of the object is
/// refused before a `tostring` is asked for. It reads the name the way the
/// two paths that are measured do.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    the_call_of_a_method(method, this, arguments, rt, line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dll::NativeType;

    #[test]
    fn an_object_gives_back_the_function_it_holds() {
        let definition = TheDefinition::of_the_text("ui=tssui").expect("it is read");
        let native = TheNative::of_the_call(
            Value::Text("user32\\MessageBox".into()),
            definition.with_the_order(&[2, 3]).expect("the order is read"),
            &[Value::Int(0), Value::Text("DefaultText".into())],
        )
        .expect("it is made");
        let object = make(&native);
        assert_eq!(object.type_name(), crate::runtime::TypeName::Object);
        let held = of_the_object(&object).expect("the object holds the function");
        assert_eq!(held, native);
        assert_eq!(held.definition.parameters[1], TheType { kind: NativeType::Str, output: false });
        assert_eq!(held.definition.returns, NativeType::UInt);
    }

    #[test]
    fn the_letters_of_an_output_come_back_as_one() {
        let native = TheNative::of_the_call(
            Value::Int(65536),
            TheDefinition::of_the_text("ui=ui*s").expect("it is read"),
            &[],
        )
        .expect("it is made");
        let object = make(&native);
        let held = of_the_object(&object).expect("the object holds the function");
        // The `*` of the fork belongs to the type that comes before it.
        assert_eq!(held.definition.parameters[0], TheType { kind: NativeType::UInt, output: true });
        assert_eq!(held.definition.parameters[1], TheType { kind: NativeType::Str, output: false });
        assert_eq!(held.target, Value::Int(65536));
        assert!(of_the_object(&Value::Int(1)).is_none());
    }
}
