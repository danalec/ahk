//! The `RegExMatchInfo` class.
//!
//! The object that a `RegExMatch` writes into the variable of the caller:
//! the text the match was found in, the span and the name of every group,
//! and the mark of the pattern. It is made by the built-in and not by a
//! script -- v2 refuses the call of the class with "Invalid base." -- and
//! the script reads it by the place of a group, by the name of one, and by
//! the members `Count`, `Mark`, `Len`, `Pos` and `Name`.
//!
//! Measured on the binary of v2.0.19, with the source of it
//! read beside the measurements:
//!
//! - `Count` is the number of the groups, the whole match not counted, and
//!   `Mark` is the name of the most recent `(*MARK:...)` / `(*:...)` passed
//!   on the winning match path (or empty if none).
//! - `m[0]` is the whole match and `m[n]` the group n; a group that took no
//!   part in the match is the empty text, its `Len` is 0 and its `Pos` is
//!   0. `m["name"]` and `m.name` are the group of that name, and the name
//!   is matched without regard to the case.
//! - `Len`, `Pos` and `Name` are read with a place or a name between the
//!   brackets -- `m.Len[2]` -- and read without one they answer the whole
//!   match; `Name` needs the place, and without it the read is refused.
//! - A place or a name that is not one is refused with "Parameter #1 of
//!   `<member>` is invalid." and the value in the `Extra`; a property that
//!   is not there is asked of `__Get`, which refuses it in the same words.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::classes::enumerator;
use crate::runtime::{Object, Runtime, RuntimeError, RuntimeFailure, Value, put};
use crate::runtime::SharedCell;

/// The key the state of a match lives under.
///
/// The key has a space in it, so that a script cannot reach the inside of
/// the object by the name of a property.
const STATE: &str = "regexmatchinfo state";

/// The class of the object that carries the state of a match.
const STATE_CLASS: &str = "regexmatchinfo-state";

/// The names a match answers: its properties and its methods.
const NAMES: [&str; 8] = [
    "__enum", "__get", "__item", "count", "len", "mark", "name", "pos",
];

/// The names of the members that are answered by the object itself.
pub(crate) fn names() -> Vec<&'static str> {
    NAMES.to_vec()
}

/// The object a match makes.
///
/// The spans are the characters of the text, counting from zero, and the
/// state carries them so that the script can read a group without the text
/// of the match being searched again.
pub(crate) fn of(
    haystack: &str,
    regex: &crate::regex::Regex,
    found: &crate::regex::Match,
) -> Value {
    let groups = regex.group_count();
    let chars: Vec<char> = haystack.chars().collect();
    let mut spans: Vec<Value> = Vec::with_capacity(groups);
    let mut names: Vec<Value> = Vec::with_capacity(groups);
    let mut texts: Vec<Value> = Vec::with_capacity(groups);
    for group in 0..groups {
        match found.span_of(group) {
            Some((start, end)) => spans.push(Value::List(vec![
                Value::Int(crate::core_ops::parsing::the_units_before(haystack, start) as i64),
                Value::Int(crate::core_ops::parsing::the_units_between(haystack, start, end) as i64),
            ])),
            None => spans.push(Value::List(Vec::new())),
        }
        texts.push(Value::Text(
            found.group(group, &chars).unwrap_or_default().into(),
        ));
        names.push(Value::Text(regex.name_of(group).unwrap_or("").to_string().into()));
    }
    let mut state = Object {
        class: STATE_CLASS.to_string(),
        properties: BTreeMap::new(),
    };
    put(
        &mut state.properties,
        "text",
        Value::Text(haystack.to_string().into()),
    );
    put(&mut state.properties, "spans", Value::List(spans));
    put(&mut state.properties, "names", Value::List(names));
    put(&mut state.properties, "texts", Value::List(texts));
    put(
        &mut state.properties,
        "mark",
        Value::Text(found.mark().unwrap_or("").to_string().into()),
    );
    let mut table = BTreeMap::new();
    put(
        &mut table,
        STATE,
        Value::Object(SharedCell::new(state)),
    );
    Value::Object(SharedCell::new(Object {
        class: "regexmatchinfo".to_string(),
        properties: table,
    }))
}

/// The key the state of the match of the v1 lives under.
///
/// Measured on the binary of v1.1.37.02: the `for k, v in o` of the v1 over
/// the object of the `O)` mode has no turn at all, so the state of the object
/// is not a property of it, and the walk of the v1 leaves it out.
pub(crate) const THE_STATE_OF_THE_V1: &str = "regexmatchinfo v1 state";

/// The object that the `O)` mode of the v1 writes.
///
/// Measured on the binary of v1.1.37.02: the places and the lengths are the
/// ones of the code units of the text, the way the v1 counts them -- the `Len`
/// of `O)a.b` over `"a" . Chr(0xD83D) . Chr(0xDE00) . "b"` is four -- and a
/// group that took no part in the match is at the place zero and is of the
/// length zero.
pub(crate) fn of_the_v1(
    haystack: &str,
    regex: &crate::regex::Regex,
    found: &crate::regex::Match,
) -> Value {
    let groups = regex.group_count();
    let chars: Vec<char> = haystack.chars().collect();
    let mut spans: Vec<Value> = Vec::with_capacity(groups);
    let mut names: Vec<Value> = Vec::with_capacity(groups);
    let mut texts: Vec<Value> = Vec::with_capacity(groups);
    for group in 0..groups {
        match found.span_of(group) {
            Some((start, end)) => spans.push(Value::List(vec![
                Value::Int(crate::core_ops::parsing::the_units_before(haystack, start) as i64 + 1),
                Value::Int(crate::core_ops::parsing::the_units_between(haystack, start, end) as i64),
            ])),
            None => spans.push(Value::List(vec![Value::Int(0), Value::Int(0)])),
        }
        texts.push(Value::Text(
            found.group(group, &chars).unwrap_or_default().into(),
        ));
        names.push(Value::Text(
            regex.name_of(group).unwrap_or("").to_string().into(),
        ));
    }
    let mut state = Object {
        class: STATE_CLASS.to_string(),
        properties: BTreeMap::new(),
    };
    put(&mut state.properties, "spans", Value::List(spans));
    put(&mut state.properties, "names", Value::List(names));
    put(&mut state.properties, "texts", Value::List(texts));
    put(
        &mut state.properties,
        "mark",
        Value::Text(found.mark().unwrap_or("").to_string().into()),
    );
    let mut table = BTreeMap::new();
    put(
        &mut table,
        THE_STATE_OF_THE_V1,
        Value::Object(SharedCell::new(state)),
    );
    Value::Object(SharedCell::new(Object {
        class: "regexmatchinfo".to_string(),
        properties: table,
    }))
}

/// Whether the value is the object that the `O)` mode of the v1 writes.
fn is_of_the_v1(this: &Value) -> bool {
    match this {
        Value::Object(object) => object.borrow().value_of(THE_STATE_OF_THE_V1).is_some(),
        _ => false,
    }
}

/// The state of the object of the v1.
fn the_state_of_the_v1(this: &Value) -> Option<SharedCell<Object>> {
    let Value::Object(object) = this else {
        return None;
    };
    match object.borrow().value_of(THE_STATE_OF_THE_V1)? {
        Value::Object(state) => Some(state),
        _ => None,
    }
}

/// The list of the state of the v1 under a name.
fn the_list_of_the_v1(state: &Object, name: &str) -> Vec<Value> {
    match state.value_of(name) {
        Some(Value::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

/// The number of the groups of the object of the v1, the whole match not
/// counted.
fn the_count_of_the_v1(this: &Value) -> i64 {
    let Some(state) = the_state_of_the_v1(this) else {
        return 0;
    };
    let state = state.borrow();
    the_list_of_the_v1(&state, "spans").len().saturating_sub(1) as i64
}

/// The mark of the pattern, the way the object of the v1 answers it.
fn the_mark_of_the_v1(this: &Value) -> Value {
    let Some(state) = the_state_of_the_v1(this) else {
        return Value::Text("".into());
    };
    let state = state.borrow();
    state
        .value_of("mark")
        .unwrap_or_else(|| Value::Text("".into()))
}

/// The group of the object of the v1 that a place or a name asks for: the
/// place, the length, the name and the text of it.
///
/// Measured on the binary of v1.1.37.02: a number is a place -- the `o[1]`,
/// the `o[i]` of a variable that holds the number one and the `o[0 + 1]` are
/// the group one -- and the number is cut at the point, so `o[1.5]` is the
/// group one. Anything else is the name of a group, without regard to the
/// case, and a text is a name even when it holds a number: `o["1"]` and
/// `o.Pos["1"]` are a blank text. A place or a name that is not one of the
/// groups is not a group at all, and every member answers a blank text for it.
///
/// The v1 of the tree holds its numbers as texts, so a text that holds a
/// number is read as a place here: the `o["1"]` of the tree is the group one,
/// where v1.1.37.02 answers a blank text. The difference is the one of the
/// value of the v1 -- the tree has no kind that tells the number one from
/// the text "1" -- and not of the object.
fn the_group_of_the_v1(this: &Value, key: &Value) -> Option<(i64, i64, String, String)> {
    let state = the_state_of_the_v1(this)?;
    let state = state.borrow();
    let spans = the_list_of_the_v1(&state, "spans");
    let names = the_list_of_the_v1(&state, "names");
    let texts = the_list_of_the_v1(&state, "texts");
    let count = spans.len().saturating_sub(1) as i64;
    let place_of = |number: i64| -> Option<usize> {
        if number < 0 || number > count {
            None
        } else {
            Some(number as usize)
        }
    };
    let group = match key {
        Value::Int(number) => place_of(*number)?,
        Value::Float(number) => place_of(*number as i64)?,
        other => {
            let written = other.to_text();
            match crate::core_ops::parsing::the_number_of_a_text(&written) {
                Some(Value::Int(number)) => place_of(number)?,
                Some(Value::Float(number)) => place_of(number as i64)?,
                _ => {
                    if written.is_empty() {
                        return None;
                    }
                    let mut first: Option<usize> = None;
                    let mut matched: Option<usize> = None;
                    for candidate in 1..=count.max(0) as usize {
                        if names
                            .get(candidate)
                            .map(|value| value.to_text())
                            .unwrap_or_default()
                            .eq_ignore_ascii_case(&written)
                        {
                            if first.is_none() {
                                first = Some(candidate);
                            }
                            if let Some(Value::List(items)) = spans.get(candidate)
                                && items.first().and_then(|v| v.to_number()).unwrap_or(0.0) > 0.0
                            {
                                matched = Some(candidate);
                                break;
                            }
                        }
                    }
                    matched.or(first)?
                }
            }
        }
    };
    let (place, length) = match spans.get(group) {
        Some(Value::List(items)) if items.len() == 2 => (
            items[0].to_number().unwrap_or(0.0) as i64,
            items[1].to_number().unwrap_or(0.0) as i64,
        ),
        _ => (0, 0),
    };
    Some((
        place,
        length,
        names
            .get(group)
            .map(|value| value.to_text())
            .unwrap_or_default(),
        texts
            .get(group)
            .map(|value| value.to_text())
            .unwrap_or_default(),
    ))
}

/// The member of the object of the v1 for a place or a name.
fn the_member_of_the_v1(this: &Value, member: &str, key: &Value) -> Value {
    let Some((place, length, name, text)) = the_group_of_the_v1(this, key) else {
        // A place or a name that is not one of the groups is answered with a
        // blank text, and not with a refusal.
        return Value::Text("".into());
    };
    match member {
        "pos" => Value::Int(place),
        "len" => Value::Int(length),
        "name" => Value::Text(name.into()),
        _ => Value::Text(text.into()),
    }
}

/// The member of the object of the v1 that is read without a place.
///
/// Measured on the binary of v1.1.37.02: `Pos`, `Len`, `Value` and `Name`
/// answer the whole match -- and the name of the whole match is a blank text
/// -- `Count` answers the number of the groups, the whole match not counted,
/// and `Mark` answers the mark of the pattern. A name that is the name of a
/// group answers the text of that group, and a member that is not there is
/// not answered by the object: the v1 answers a blank text for it.
fn the_property_of_the_v1(name: &str, this: &Value) -> Option<Result<Value, RuntimeFailure>> {
    // Measured live on v1.1.37.02: a named capturing group shadows property
    // reads (`m.Mark` / `m["Mark"]`), while `m.Mark()` still returns the mark.
    if let Some((_, _, _, text)) = the_group_of_the_v1(this, &Value::Text(name.to_string().into()))
    {
        return Some(Ok(Value::Text(text.into())));
    }
    let lower = name.to_lowercase();
    match lower.as_str() {
        "pos" | "len" | "value" | "name" => Some(Ok(the_member_of_the_v1(
            this,
            &lower,
            &Value::Int(0),
        ))),
        "count" => Some(Ok(Value::Int(the_count_of_the_v1(this)))),
        "mark" => Some(Ok(the_mark_of_the_v1(this))),
        // Measured on the binary of v1.1.37.02: the object of the `O)` mode
        // has no base and no prototype, and both answer a blank text that is
        // not an object (`IsObject(om.base)` is zero).
        "base" | "prototype" => Some(Ok(Value::Text("".into()))),
        _ => None,
    }
}

/// The member of the object of the v1 that is read with a place between the
/// brackets.
///
/// Measured on the binary of v1.1.37.02: `Count` with a place and a member
/// that is not there are answered with a blank text.
fn the_property_with_params_of_the_v1(
    name: &str,
    params: &[Value],
    this: &Value,
) -> Option<Result<Value, RuntimeFailure>> {
    let lower = name.to_lowercase();
    let key = params.first().cloned().unwrap_or(Value::Int(0));
    let answer = match lower.as_str() {
        "pos" | "len" | "value" | "name" => the_member_of_the_v1(this, &lower, &key),
        _ => Value::Text("".into()),
    };
    Some(Ok(answer))
}

/// A method of the object of the v1.
///
/// Measured on the binary of v1.1.37.02: `Pos`, `Len`, `Value` and `Name` take
/// the place of a group, and without one they answer the whole match; `Count`
/// answers the number of the groups and a blank text when it is called with
/// an argument. A method that is not one of them is not answered by the
/// object: the v1 answers a blank text for it -- `MaxIndex()`, `Length()` and
/// `Foo()` are blank -- so the object answers the blank text itself, and the
/// names that the runtime owns are left to the runtime.
fn the_call_of_the_v1(
    method: &str,
    arguments: &[Value],
    this: &Value,
) -> Option<Result<Value, RuntimeFailure>> {
    let lower = method.to_lowercase();
    let key = arguments.first().cloned().unwrap_or(Value::Int(0));
    match lower.as_str() {
        "pos" | "len" | "value" | "name" => Some(Ok(the_member_of_the_v1(this, &lower, &key))),
        "count" if arguments.is_empty() => Some(Ok(Value::Int(the_count_of_the_v1(this)))),
        "count" => Some(Ok(Value::Text("".into()))),
        "mark" if arguments.is_empty() => Some(Ok(the_mark_of_the_v1(this))),
        "mark" => Some(Ok(Value::Text("".into()))),
        "__enum" | "__get" | "__item" | "__set" | "__call" | "__class" | "base" | "prototype" => {
            None
        }
        _ => Some(Ok(Value::Text("".into()))),
    }
}

/// A property of a `RegExMatchInfo`.
///
/// `None` means the name is not one the object answers itself: the runtime
/// then looks for the method of the name, the base of the object, and the
/// class of the value, in the order of v2.
pub(crate) fn property(
    name: &str,
    this: &Value,
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if is_of_the_v1(this) {
        return the_property_of_the_v1(name, this);
    }
    match name.to_lowercase().as_str() {
        "count" => Some(count(this, line)),
        "mark" => Some(mark(this, line)),
        // The getter of the whole match: the members with a place between
        // the brackets answer in [`property_with_params`].
        "len" => Some(whole_span(this, "Len.Get", line).map(|(_, length)| Value::Int(length))),
        "pos" => Some(whole_span(this, "Pos.Get", line).map(|(place, _)| Value::Int(place))),
        // `Name` needs the place of a group, and the read without one is
        // refused the way v2 refuses it: the name of the getter in the
        // `Extra`, and nothing in the `What`.
        "name" => Some(Err(crate::classes::the_arity_failure(
            "regexmatchinfo",
            "Name.Get",
            "Too few parameters passed to function.",
            line,
        ))),
        // The names of the methods, the base of the object and the class of
        // the value are the business of the runtime, and it answers them
        // after this.
        "__enum" | "__get" | "__item" | "base" | "__class" => None,
        _ if crate::classes::the_base_object_has_the_method(&name.to_lowercase()) => None,
        // A property that is not one of the members is asked of the
        // `__Get` of v2, which answers the name of a group and refuses a
        // name that is not one.
        _ => Some(
            answer(this, "__Get", &Value::Text(name.to_string().into()), line)
                .map_err(|failure| named_for(failure, "__Get")),
        ),
    }
}

/// The value of a member of the class that is read with a parameter
/// between the brackets: `m.Len[2]`, `m.Pos["year"]` and `m.Name[1]`.
pub(crate) fn property_with_params(
    name: &str,
    params: &[Value],
    this: &Value,
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if is_of_the_v1(this) {
        return the_property_with_params_of_the_v1(name, params, this);
    }
    let member = match name.to_lowercase().as_str() {
        "len" => "Len.Get",
        "pos" => "Pos.Get",
        "name" => "Name.Get",
        _ => return None,
    };
    let key = params.first()?;
    Some(answer(this, member, key, line).map_err(|failure| named_for(failure, member)))
}

/// A method of a `RegExMatchInfo`.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if is_of_the_v1(this) {
        return the_call_of_the_v1(method, arguments, this);
    }
    let method = method.to_lowercase();
    match method.as_str() {
        "__enum" => Some(enumeration(this, arguments, line)),
        // `__Get(Name, Params)`: the places between the brackets are the
        // parameters of the access, and a parameter is a use of v2 that the
        // match has not.
        "__get" => {
            let name = arguments
                .first()
                .cloned()
                .unwrap_or(Value::Text("".into()));
            let params = arguments.get(1);
            if let Some(Value::List(items)) = params
                && !items.is_empty() {
                    return Some(Err(crate::classes::the_failure_with(
                        "Invalid usage.",
                        "",
                        line,
                    )));
                }
            Some(answer(this, "__Get", &name, line))
        }
        "len" => Some(answer(
            this,
            "Len.Get",
            arguments.first().unwrap_or(&Value::Int(0)),
            line,
        )),
        "pos" => Some(answer(
            this,
            "Pos.Get",
            arguments.first().unwrap_or(&Value::Int(0)),
            line,
        )),
        "name" => Some(answer(
            this,
            "Name.Get",
            arguments.first().unwrap_or(&Value::Int(0)),
            line,
        )),
        _ => None,
    }
}

/// The item of a `RegExMatchInfo`: `m[0]` and `m["name"]`.
pub(crate) fn item(
    key: &Value,
    this: &Value,
    _rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if is_of_the_v1(this) {
        if let Value::Text(text) = key {
            if let Some((_, _, _, val)) = the_group_of_the_v1(this, key) {
                return Some(Ok(Value::Text(val.into())));
            }
            if matches!(
                text.to_lowercase().as_str(),
                "pos" | "len" | "value" | "name" | "count" | "mark"
            ) {
                return the_property_of_the_v1(text, this);
            }
            return Some(Ok(Value::Text("".into())));
        }
        return Some(Ok(the_member_of_the_v1(this, "value", key)));
    }
    let key = if matches!(key, Value::Unset) {
        &Value::Int(0)
    } else {
        key
    };
    Some(answer(this, "__Item.Get", key, line))
}

/// The answer of a member for a place or a name.
fn answer(this: &Value, member: &str, key: &Value, line: u32) -> Result<Value, RuntimeFailure> {
    let group = resolve(this, key, member, line)?;
    match member {
        "Len.Get" => Ok(Value::Int(group.1)),
        "Pos.Get" => Ok(Value::Int(group.0)),
        "Name.Get" => Ok(Value::Text(name_of(this, group.2).into())),
        _ => Ok(Value::Text(text_of(this, group.2).into())),
    }
}

/// The place, the length and the number of the group a member names.
fn resolve(
    this: &Value,
    key: &Value,
    member: &str,
    line: u32,
) -> Result<(i64, i64, usize), RuntimeFailure> {
    let count = count_of(this, line)?;
    // A place that is a number is the number of the group: a text that
    // holds a number is one too, and the part after the point is cut, the
    // way v2 cuts it.
    let group = if crate::builtins::is_numeric_value(key) {
        crate::builtins::token_to_int64(key) as i32 as i64
    } else {
        let written = key.to_text();
        if written.is_empty() {
            return Err(the_parameter_failed(member, key, line));
        }
        let mut found: Option<i64> = None;
        for group in 1..=count {
            if name_of(this, group as usize).eq_ignore_ascii_case(&written) {
                if found.is_none() {
                    found = Some(group);
                }
                // A pattern may name two groups the same, and the one that
                // took part in the match is the answer (`span_of` returns
                // `Some((start, len))` only when the group participated).
                if span_of(this, group as usize).is_some() {
                    found = Some(group);
                    break;
                }
            }
        }
        match found {
            Some(group) => group,
            None => return Err(the_parameter_failed(member, key, line)),
        }
    };
    if group < 0 || group > count {
        // The answer of a group that is not there is the failure of the
        // parameter, and not the empty text.
        return Err(the_parameter_failed(member, key, line));
    }
    let span = span_of(this, group as usize);
    Ok((
        span.map(|span| span.0 + 1).unwrap_or(0),
        span.map(|span| span.1).unwrap_or(0),
        group as usize,
    ))
}

/// The place and the length of the whole match.
fn whole_span(this: &Value, member: &str, line: u32) -> Result<(i64, i64), RuntimeFailure> {
    let Some(state) = state(this) else {
        return Err(not_a_match(line));
    };
    let state = state.borrow();
    let _ = member;
    let Some(Value::List(spans)) = state.value_ref("spans") else {
        return Ok((1, 0));
    };
    match spans.first() {
        Some(Value::List(items)) if items.len() == 2 => Ok((
            items[0].to_number().unwrap_or(0.0) as i64 + 1,
            items[1].to_number().unwrap_or(0.0) as i64,
        )),
        _ => Ok((1, 0)),
    }
}

/// `Count`: the number of the groups, the whole match not counted.
fn count(this: &Value, line: u32) -> Result<Value, RuntimeFailure> {
    Ok(Value::Int(count_of(this, line)?))
}

/// `Mark`: the mark of the pattern, which the engine of the tree does not
/// carry.
fn mark(this: &Value, line: u32) -> Result<Value, RuntimeFailure> {
    let Some(state) = state(this) else {
        return Err(not_a_match(line));
    };
    let state = state.borrow();
    Ok(state
        .value_of("mark")
        .unwrap_or_else(|| Value::Text("".into())))
}

/// `__Enum`: the groups of the match.
///
/// Measured on the binary of v2.0.19, with the source of it
/// read beside the measurement: the keys are the places of the groups, the
/// named ones under their names, and the values are the texts; a group
/// that took no part is the empty text. The parameter of the enumeration
/// is the number of the variables of the loop, and the loop reads that
/// itself: the enumerator of the tree is the same for either number.
fn enumeration(this: &Value, _arguments: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let count = count_of(this, line)?;
    let mut pairs: Vec<(Value, Value)> = Vec::new();
    let mut group = 0i64;
    while group <= count {
        let key = match name_of(this, group as usize) {
            name if name.is_empty() => Value::Int(group),
            name => Value::Text(name.into()),
        };
        pairs.push((key, Value::Text(text_of(this, group as usize).into())));
        group += 1;
    }
    Ok(enumerator::make(pairs, enumerator::Alone::TheValue))
}

// -- the state ------------------------------------------------------------------

/// The state of a match.
fn state(this: &Value) -> Option<SharedCell<Object>> {
    let Value::Object(object) = this else {
        return None;
    };
    let state = object.borrow().value_of(STATE)?;
    match state {
        Value::Object(state) => Some(state),
        _ => None,
    }
}

/// The number of the groups of a match, the whole match not counted.
fn count_of(this: &Value, line: u32) -> Result<i64, RuntimeFailure> {
    let Some(state) = state(this) else {
        return Err(not_a_match(line));
    };
    let state = state.borrow();
    let count = match state.value_ref("spans") {
        Some(Value::List(spans)) => spans.len().saturating_sub(1),
        _ => 0,
    };
    Ok(count as i64)
}

/// The span of one group: the place and the length of it, or nothing when
/// the group took no part in the match.
fn span_of(this: &Value, group: usize) -> Option<(i64, i64)> {
    let state = state(this)?;
    let state = state.borrow();
    let Some(Value::List(spans)) = state.value_ref("spans") else {
        return None;
    };
    match spans.get(group) {
        Some(Value::List(items)) if items.len() == 2 => Some((
            items[0].to_number().unwrap_or(0.0) as i64,
            items[1].to_number().unwrap_or(0.0) as i64,
        )),
        _ => None,
    }
}

/// The text of a group.
fn text_of(this: &Value, group: usize) -> String {
    let Some(state) = state(this) else {
        return String::new();
    };
    let state = state.borrow();
    if let Some(Value::List(texts)) = state.value_ref("texts") {
        return texts.get(group).map(Value::to_text).unwrap_or_default();
    }
    let Some(Value::List(spans)) = state.value_ref("spans") else {
        return String::new();
    };
    let (start, length) = match spans.get(group) {
        Some(Value::List(items)) if items.len() == 2 => (
            items[0].to_number().unwrap_or(0.0) as i64,
            items[1].to_number().unwrap_or(0.0) as i64,
        ),
        _ => return String::new(),
    };
    let Some(text_val) = state.value_ref("text") else {
        return String::new();
    };
    let start = start.max(0) as usize;
    let length = length.max(0) as usize;
    if let Value::Text(text) = text_val {
        let s = text.as_str();
        if text.is_ascii_fast() {
            let from = start.min(s.len());
            let to = from.saturating_add(length).min(s.len());
            return s[from..to].to_string();
        }
        return s.chars().skip(start).take(length).collect();
    }
    let owned = text_val.to_text();
    if owned.is_ascii() {
        let from = start.min(owned.len());
        let to = from.saturating_add(length).min(owned.len());
        return owned[from..to].to_string();
    }
    owned.chars().skip(start).take(length).collect()
}

/// The name of a group, or the empty text.
fn name_of(this: &Value, group: usize) -> String {
    let Some(state) = state(this) else {
        return String::new();
    };
    let state = state.borrow();
    match state.value_of("names") {
        Some(Value::List(names)) => names
            .get(group)
            .map(|value| value.to_text())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

// -- the failures ----------------------------------------------------------------

/// The failure of a value that is not a match of the class.
fn not_a_match(line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: "this value is not a RegExMatchInfo.".to_string(),
        line,
    })
}

/// The failure of a member that is read without the runtime around it: the
/// name of the member goes in the `What`.
fn named_for(failure: RuntimeFailure, member: &str) -> RuntimeFailure {
    crate::classes::named(
        failure,
        &crate::classes::the_name_of("regexmatchinfo", member),
    )
}

/// The failure of a place or a name that is not one of the groups: the
/// first parameter is invalid, and the value goes in the `Extra`.
fn the_parameter_failed(member: &str, key: &Value, line: u32) -> RuntimeFailure {
    crate::classes::the_failure_with(
        &format!(
            "Parameter #1 of {} is invalid.",
            crate::classes::the_name_of("regexmatchinfo", member)
        ),
        &key.to_text(),
        line,
    )
}
