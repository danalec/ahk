//! The native calls of the AHK_H: the definition that `DynaCall`,
//! `MCodeH`, `#DllImport` and `WinApi` share, and the call of one.
//!
//! The fork writes the types of a call in letters, and it has **two**
//! mini-languages for them. Both are read here the way the fork's code
//! reads them, and the call goes through the `DllCall` of the tree: the
//! marshalling, the failures and the write-back of the outputs are the ones
//! of `DllCall`, and nothing of them is written a second time.
//!
//! * **The definition of a `DynaCall`** (`source/script2.cpp:13311-13375`
//!   and `13589-13659`). The fork walks the text one letter at a time: a
//!   letter whose suffix holds an `=`, a space or a tab is not read, and
//!   neither are a `u` and a `*`; the letter that is read is unsigned when
//!   the letter before it is a `u`, and it writes the variable of the call
//!   when the letter after it is a `*`, a `p` or a `P`. The types are `i`,
//!   `s`, `t`, `h`, `c`, `6`, `f`, `d`, `a` and `w`; a letter that is none
//!   of them ends the walk, and the fork refuses the definition when the
//!   letters it read are not the ones it counted. The letters before the
//!   last `=` are the type of the answer, and a second `=` is the
//!   convention of C.
//! * **The letters of a row of the table of the `WinApi`**
//!   (`source/script.cpp:9684-9792`): a `u` before a type, `i6` for an
//!   `Int64`, `x`, `y` and `z` for the `USHORT`, `SHORT` and `USHORT` of a
//!   Unicode build, and a `*`, a `p` or a `P` after a type. The last
//!   letter is the type of the answer, and a last letter that is a plain
//!   `i` is the answer the fork does not write.
//!
//! Three readings of the code differ from the page of `DynaCall`, which
//! says that spaces between the parameters are ignored, that `i6` is an
//! `Int64`, and that `"ui=uips"` is `"ui=ui*s"`. The code refuses a
//! definition that holds a space, reads `i6` as an `Int` and an `Int64`,
//! and refuses `"ui=uips"` because the walk ends at the `p` and the counts
//! differ. The tree follows the code; none of the three was measured on a
//! binary of the fork, because the refusal of a definition is an error path
//! of the fork that corrupts its own heap (the binary dies instead of
//! answering), so the binary cannot be asked.
//!
//! The tree's own readings:
//!
//! * A letter of a row of the `WinApi` that the fork writes as nothing is
//!   refused here, and the two letters of a `*` that follows a `p` are not
//!   read twice the way the fork reads them.
//! * **The type of the answer that a call of a method of the object gives
//!   is the name of the method.** The fork reads the first parameter of a
//!   call as the type of the answer when it is a text that is not empty
//!   (`source/script2.cpp:13928-13939`, the reader of one parameter at
//!   `13195-13307`), and the arguments of the call are the rest. That
//!   first parameter is the **name slot** of the call: a call of the value
//!   has an empty one, and a property or an index is not a call
//!   (`IS_INVOKE_CALL`), so `Msg.NewText` and `Msg["NewText"]` are
//!   `Msg("NewText")` and `Msg.NewText("NewTitle")` is the call of the
//!   answer type `NewText` -- which the fork refuses, and which is why the
//!   page says that `base` and `__Class` are not asked for with a dot. An
//!   answer that is an address is dereferenced by the fork
//!   (`14099-14108`); the tree does not read that memory and refuses it
//!   instead of answering the pointer.
//! * A parameter that is left out and has no default takes the value the
//!   page of `WinApi` gives its functions: the empty text for a text, and
//!   zero for the rest.
//! * The answer is an `Int` when the definition does not say.
//! * A target that is a text of digits alone is an address (the page of
//!   `#DllImport` says that a target that begins with a digit is one).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{Declarations, LiteralValue, Node, Parameter};
use crate::dll::NativeType;
use crate::runtime::{Runtime, RuntimeError, Value};

/// The mark of a target that is machine code and not a function of a
/// library: the text of the target is the mark and the hexadecimal digits
/// of the code, `[the code of 32 bits]:[the code of 64 bits]`.
///
/// `MCodeH` makes the target, and `#DllImport` makes it for the code it
/// is given; a script does not write the mark. `DllCall` answers it by
/// the address of the block the desktop holds for the code.
pub(crate) const THE_MARK_OF_THE_CODE: &str = "\u{1}mcode:";

/// One parameter of a definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TheType {
    /// The type the parameter is marshalled as.
    pub kind: NativeType,
    /// Whether the parameter writes the variable of the call (`*` or `p`).
    pub output: bool,
}

impl TheType {
    /// The parameter as `DllCall` spells it: `UInt*`.
    pub fn the_name(&self) -> String {
        let mut name = the_name_of_the_type(self.kind).to_string();
        if self.output {
            name.push('*');
        }
        name
    }
}

/// The definition of a native function.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TheDefinition {
    /// The parameters, in the order the function takes them.
    pub parameters: Vec<TheType>,
    /// The type of the answer.
    pub returns: NativeType,
    /// Whether the function is called with the convention of C.
    pub cdecl: bool,
    /// The parameter of the function that every place of a call gives:
    /// the place 0 of a call gives the parameter `order[0]`.
    pub order: Vec<usize>,
}

/// A native function: a target and its definition, with the defaults.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TheNative {
    /// `lib\function`, an address, or the mark of the code and its digits.
    pub target: Value,
    /// The types, the answer and the order.
    pub definition: TheDefinition,
    /// The defaults, in the order the function takes its parameters.
    pub defaults: Vec<Value>,
}

/// Whether the machine is one of 64 bits.
pub(crate) fn the_machine_is_64() -> bool {
    core::mem::size_of::<usize>() == 8
}

/// The name `DllCall` gives the type.
pub(crate) fn the_name_of_the_type(kind: NativeType) -> &'static str {
    match kind {
        NativeType::Int => "Int",
        NativeType::Int64 => "Int64",
        NativeType::Short => "Short",
        NativeType::Char => "Char",
        NativeType::UChar => "UChar",
        NativeType::UShort => "UShort",
        NativeType::UInt => "UInt",
        NativeType::UInt64 => "UInt64",
        NativeType::HResult => "HResult",
        NativeType::Float => "Float",
        NativeType::Double => "Double",
        NativeType::Ptr => "Ptr",
        NativeType::UPtr => "UPtr",
        NativeType::Str => "Str",
        NativeType::WStr => "WStr",
        NativeType::AStr => "AStr",
        NativeType::BStr => "BStr",
        NativeType::Struct(_) => "Ptr",
    }
}

/// The type of a letter of the mini-language of `DynaCall`
/// (`source/script2.cpp:13355-13370`).
fn the_type_of_the_letter_of_the_dynacall(letter: char) -> Option<NativeType> {
    Some(match letter.to_ascii_uppercase() {
        'I' => NativeType::Int,
        'S' => NativeType::Str,
        // The fork answers an `Int64` on a machine of 64 bits and an `Int`
        // on one of 32; the tree marshals a pointer at the width of the
        // machine.
        'T' => NativeType::Ptr,
        'H' => NativeType::Short,
        'C' => NativeType::Char,
        '6' => NativeType::Int64,
        'F' => NativeType::Float,
        'D' => NativeType::Double,
        'A' => NativeType::AStr,
        'W' => NativeType::WStr,
        _ => return None,
    })
}

/// The type of a letter of the table of the `WinApi`, and the number of
/// letters it takes (`source/script.cpp:9684-9783`).
///
/// `i6` is the `Int64` that takes two letters; `x`, `y` and `z` are the
/// `USHORT`, `SHORT` and `USHORT` of a Unicode build, the two of the width
/// of a `TCHAR`; the fork has no `v`.
fn the_type_of_the_letters_of_the_winapi(letters: &[char], at: usize) -> Option<(NativeType, usize)> {
    let letter = letters[at].to_ascii_uppercase();
    if letter == 'I' && letters.get(at + 1) == Some(&'6') {
        return Some((NativeType::Int64, 2));
    }
    Some((
        match letter {
            'I' => NativeType::Int,
            'S' => NativeType::Str,
            'A' => NativeType::AStr,
            'W' => NativeType::WStr,
            'H' => NativeType::Short,
            'C' => NativeType::Char,
            'F' => NativeType::Float,
            'D' => NativeType::Double,
            'T' => NativeType::Ptr,
            'X' | 'Z' => NativeType::UShort,
            'Y' => NativeType::Short,
            _ => return None,
        },
        1,
    ))
}

/// What the name of a method of the object says of the answer of the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TheAnswerOfACall {
    /// The name is no type: the fork refuses the call with `Invalid return
    /// type.` (`source/script2.cpp:13934-13938`).
    NoType,
    /// The name is a type whose answer is an address: the fork reads the
    /// value of the type at the pointer the function answered
    /// (`source/script2.cpp:14099-14108`, and the flags of the answer of a
    /// `Double` and of a `Float` are not set for it, `13650`). The tree does
    /// not read that memory, and it refuses the call instead of answering
    /// the pointer.
    AnAddress,
}

/// The type of the answer that the name of a method of the object gives.
///
/// The fork reads the first parameter of a call as the type of the answer
/// when it is a text that is not empty (`source/script2.cpp:13928-13939`),
/// and the reader is the one of one parameter (`ConvertDllArgType`,
/// `13195-13307`): a `U` in front makes the type unsigned, the names of the
/// types and their letters are read without the case, and a `*`, a `p` or a
/// `P` at the end -- with nothing after it -- says that the answer is an
/// address.
pub(crate) fn the_answer_of_the_first_argument(text: &str) -> Result<NativeType, TheAnswerOfACall> {
    let mut rest = text;
    let unsigned = rest.chars().next().is_some_and(|letter| letter.eq_ignore_ascii_case(&'U'));
    if unsigned {
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return Err(TheAnswerOfACall::NoType);
    }
    // The mark of an address is the first `*`, `p` or `P` after the first
    // letter, and it counts only when nothing follows it.
    let mut body = rest;
    let mut address = false;
    for (at, letter) in rest.char_indices().skip(1) {
        if matches!(letter, '*' | 'p' | 'P') {
            if rest[at + letter.len_utf8()..].trim().is_empty() {
                address = true;
                body = rest[..at].trim_end();
            }
            break;
        }
    }
    let kind = match body.to_ascii_lowercase().as_str() {
        "int" | "i" => NativeType::Int,
        "str" | "s" => NativeType::Str,
        // The fork answers an `Int64` for `Ptr` and `T` on a machine of 64
        // bits and an `Int` on one of 32; the tree marshals a pointer at
        // the width of the machine.
        "ptr" | "t" => NativeType::Ptr,
        "short" | "h" => NativeType::Short,
        "char" | "c" => NativeType::Char,
        "int64" | "6" => NativeType::Int64,
        "float" | "f" => NativeType::Float,
        "double" | "d" => NativeType::Double,
        "astr" | "a" => NativeType::AStr,
        "wstr" | "w" => NativeType::WStr,
        _ => return Err(TheAnswerOfACall::NoType),
    };
    if address {
        return Err(TheAnswerOfACall::AnAddress);
    }
    Ok(the_unsigned(kind, unsigned))
}

/// The unsigned type of a type, the way the `u` of the fork asks for it.
fn the_unsigned(kind: NativeType, unsigned: bool) -> NativeType {
    if !unsigned {
        return kind;
    }
    match kind {
        NativeType::Int => NativeType::UInt,
        NativeType::Int64 => NativeType::UInt64,
        NativeType::Short => NativeType::UShort,
        NativeType::Char => NativeType::UChar,
        NativeType::Ptr => NativeType::UPtr,
        other => other,
    }
}

/// The parameters the fork reads out of the definition of a `DynaCall`.
///
/// The walk of `source/script2.cpp:13332-13374`, letter by letter: a letter
/// whose suffix holds an `=`, a space or a tab is not read, and neither are
/// a `u` and a `*`; the letter that is read is unsigned when the letter
/// before it is a `u` and writes the variable of the call when the letter
/// after it is a `*`, a `p` or a `P`. A letter that is no type ends the
/// walk, and the fork refuses the definition when the letters it read are
/// not the ones it counted (`13589-13599`).
fn the_types_of_the_dynacall(text: &str) -> Result<Vec<TheType>, String> {
    let letters: Vec<char> = text.chars().collect();
    let mut counted = 0;
    for (at, letter) in letters.iter().enumerate() {
        if letters[at..].contains(&'=')
            || letter.eq_ignore_ascii_case(&'U')
            || letter.eq_ignore_ascii_case(&'P')
            || *letter == '*'
        {
            continue;
        }
        counted += 1;
    }
    let mut types = Vec::new();
    let mut at = 0;
    // The letter that ended the walk before its end, when one did.
    let mut ended_at = None;
    while at < letters.len() {
        let letter = letters[at];
        let suffix = &letters[at..];
        if suffix.contains(&'=')
            || suffix.contains(&' ')
            || suffix.contains(&'\t')
            || letter.eq_ignore_ascii_case(&'U')
            || letter == '*'
        {
            at += 1;
            continue;
        }
        // A letter that is no type ends the walk of the fork; what it
        // read is then compared with the count below.
        let Some(kind) = the_type_of_the_letter_of_the_dynacall(letter) else {
            ended_at = Some(letter);
            break;
        };
        let unsigned = at > 0 && letters[at - 1].eq_ignore_ascii_case(&'U');
        let output = matches!(letters.get(at + 1), Some('*') | Some('p') | Some('P'));
        types.push(TheType { kind: the_unsigned(kind, unsigned), output });
        at += 1;
    }
    if types.len() != counted {
        // The refusal names the letter that is no type, unless it is a `p`
        // that ends the walk: a `p` is a letter of the language, and the
        // definition is refused because the counts differ.
        return Err(match ended_at {
            Some(letter) if !matches!(letter, 'p' | 'P') => the_refusal_of_a_letter(letter),
            _ => format!(
                "the definition {text:?} is refused: the fork reads {} parameters out of {counted} letters",
                types.len()
            ),
        });
    }
    Ok(types)
}

/// The type of the answer of a definition of `DynaCall`: the letters before
/// the last `=`, without their spaces (`source/script2.cpp:13608-13648`).
///
/// The fork reads them into a place of four letters, and it is unsigned
/// when one of them is a `u` -- the type is then the second letter. A
/// letter after the first that is a `*`, a `p` or a `P` says that the
/// answer writes a variable, which the tree refuses. The fork skips a space
/// alone: what it writes as `'/t'` is two characters and not a tab, so a tab
/// is a letter for it and the type of an answer that begins with one is no
/// type.
fn the_answer_of_the_dynacall(before: &str) -> Result<NativeType, String> {
    let letters: Vec<char> = before.chars().filter(|letter| *letter != ' ').collect();
    // The place of the fork holds three letters and their terminator; a
    // fourth one is written out of it, and the tree refuses it instead.
    if letters.len() > 3 {
        return Err(format!(
            "the answer of the definition is {} letters and the fork reads three at most",
            letters.len()
        ));
    }
    let unsigned = letters.iter().any(|letter| letter.eq_ignore_ascii_case(&'U'));
    let letter = if unsigned { letters.get(1).copied() } else { letters.first().copied() };
    let Some(letter) = letter else {
        return Err("the answer of the definition is no letter".to_string());
    };
    let Some(kind) = the_type_of_the_letter_of_the_dynacall(letter) else {
        return Err(the_refusal_of_a_letter(letter));
    };
    if letters.iter().skip(1).any(|letter| matches!(*letter, '*' | 'p' | 'P')) {
        return Err("the answer of the definition does not write a variable".to_string());
    }
    Ok(the_unsigned(kind, unsigned))
}

/// The types of the letters of a row of the table of the `WinApi`
/// (`source/script.cpp:9684-9792`).
///
/// A `u` says that the type that follows it is unsigned, and a `*`, a `p`
/// or a `P` after a type says that the type writes the variable of the
/// call. The fork writes nothing for a letter it does not know, and the
/// tree refuses the row instead; the letter that follows a `p` or a `*` is
/// read once here, where the fork reads it a second time.
fn the_types_of_the_winapi(letters: &str) -> Result<Vec<TheType>, char> {
    let letters: Vec<char> = letters.chars().collect();
    let mut types = Vec::new();
    let mut unsigned = false;
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at];
        if letter.eq_ignore_ascii_case(&'U') {
            unsigned = true;
            at += 1;
            continue;
        }
        let Some((kind, length)) = the_type_of_the_letters_of_the_winapi(&letters, at) else {
            return Err(letter);
        };
        at += length;
        let output = matches!(letters.get(at), Some('*') | Some('p') | Some('P'));
        if output {
            at += 1;
        }
        types.push(TheType { kind: the_unsigned(kind, unsigned), output });
        unsigned = false;
    }
    Ok(types)
}

/// Whether the refusal of a definition is the one of the type of the
/// answer.
///
/// Measured on the binary of the v2-H: the refusal of
/// a definition is thrown at the creation, and the message tells the two
/// apart -- `Invalid return type.` for a type of the answer that is no type
/// (`"q=iii"`, `"*i=iii"`, `"="`, `"u=w*u"`) and `Invalid arg type.` for
/// the parameters (`"iiq"`, `"i i i"`, `"ui=uips"`).
pub(crate) fn the_refusal_is_the_type_of_the_answer(text: &str) -> bool {
    match text.rfind('=') {
        Some(last) => the_answer_of_the_dynacall(&text[..last]).is_err(),
        None => false,
    }
}

impl TheDefinition {
    /// The definition out of the letters of a row of the table of the
    /// `WinApi`: the last letter is the type of the answer, and the page
    /// says so.
    pub fn of_the_winapi(letters: &str) -> Result<Self, String> {
        let mut tokens = the_types_of_the_winapi(letters).map_err(the_refusal_of_a_letter)?;
        if tokens.is_empty() {
            return Err("the row of the table has no letter".to_string());
        }
        let TheType { kind: returns, output } = tokens.pop().expect("there is one");
        if output {
            return Err("the answer of the row writes no variable".to_string());
        }
        let order = (0..tokens.len()).collect();
        Ok(TheDefinition { parameters: tokens, returns, cdecl: false, order })
    }

    /// The definition of a text of the mini-language of `DynaCall`.
    ///
    /// The parameters are the ones the walk of the fork reads out of the
    /// whole text, and the answer is the letters before the last `=` when
    /// the text has one. The answer of the refusal is the text of the
    /// refusal: the name of the function that was called is put in front of
    /// it by the caller.
    pub fn of_the_text(text: &str) -> Result<TheDefinition, String> {
        let parameters = the_types_of_the_dynacall(text)?;
        let (returns, cdecl) = match text.rfind('=') {
            // The convention of C is a second `=` after the first one
            // (`source/script2.cpp:13601-13606`).
            Some(last) => {
                let first = text.find('=').expect("there is one");
                (the_answer_of_the_dynacall(&text[..last])?, text[first + 1..].contains('='))
            }
            // The answer is an `Int` when the definition does not say.
            None => (NativeType::Int, false),
        };
        let order = (0..parameters.len()).collect();
        Ok(TheDefinition { parameters, returns, cdecl, order })
    }

    /// The order of a call that changes it: the places name the parameters
    /// of the function, counted from one, and the parameters that no place
    /// names come after them in the order of the function.
    pub fn with_the_order(mut self, places: &[i64]) -> Result<Self, String> {
        let count = self.parameters.len();
        let mut order = Vec::with_capacity(count);
        for place in places {
            if *place < 1 || *place as usize > count {
                return Err(format!(
                    "the order names the parameter {place} and the function takes {count}"
                ));
            }
            let native = *place as usize - 1;
            if order.contains(&native) {
                return Err(format!("the order names the parameter {place} twice"));
            }
            order.push(native);
        }
        for native in 0..count {
            if !order.contains(&native) {
                order.push(native);
            }
        }
        self.order = order;
        Ok(self)
    }
}

fn the_refusal_of_a_letter(letter: char) -> String {
    format!("the letter {letter:?} of the definition is not a type")
}

impl TheNative {
    /// A native function out of what a call of `DynaCall` or of `MCodeH`
    /// gives: the target, the definition, the change of the order, and
    /// the defaults.
    ///
    /// The fork reads the default of every parameter and nothing more
    /// (`source/script2.cpp:13700-13703`): the defaults that are more than
    /// the parameters are not read, and a default that is not there is the
    /// empty text for a text and zero otherwise (`13721`, `13756`, `13765`
    /// and `13800`). The tree refused the defaults it does not read.
    pub fn of_the_call(
        target: Value,
        definition: TheDefinition,
        defaults: &[Value],
    ) -> Result<Self, String> {
        let count = definition.parameters.len();
        Ok(TheNative {
            target,
            definition,
            defaults: defaults.iter().take(count).cloned().collect(),
        })
    }

    /// The places of a call, counted from zero, that write the variable
    /// the call gives them.
    pub fn the_output_places(&self) -> Vec<usize> {
        self.definition
            .order
            .iter()
            .enumerate()
            .filter(|(_, native)| {
                self.definition.parameters.get(**native).is_some_and(|parameter| parameter.output)
            })
            .map(|(place, _)| place)
            .collect()
    }

    /// The arguments of `DllCall` for a call of the places: the target, a
    /// type and a value for every parameter of the function, and the type
    /// of the answer.
    pub fn the_values_of_the_call(&self, arguments: &[Value]) -> Vec<Value> {
        let count = self.definition.parameters.len();
        // The place of a call that gives every parameter of the function.
        let mut place_of = vec![usize::MAX; count];
        for (place, native) in self.definition.order.iter().enumerate() {
            if *native < count {
                place_of[*native] = place;
            }
        }
        let mut values = Vec::with_capacity(2 + count * 2);
        values.push(self.target.clone());
        for (native, parameter) in self.definition.parameters.iter().enumerate() {
            values.push(Value::Text(parameter.the_name().into()));
            let place = place_of[native];
            let given = (place != usize::MAX)
                .then(|| arguments.get(place))
                .flatten()
                .filter(|value| !matches!(value, Value::Unset | Value::Skipped));
            let value = match given {
                Some(value) => value.clone(),
                None => match self.defaults.get(native) {
                    Some(default) if !matches!(default, Value::Unset) => default.clone(),
                    _ => the_value_of_a_parameter_left_out(parameter.kind),
                },
            };
            values.push(value);
        }
        let answer = if self.definition.cdecl {
            format!("CDecl {}", the_name_of_the_type(self.definition.returns))
        } else {
            the_name_of_the_type(self.definition.returns).to_string()
        };
        values.push(Value::Text(answer.into()));
        values
    }

    /// The call, through the `DllCall` of the tree.
    pub fn call(&self, rt: &mut Runtime, arguments: &[Value], line: u32) -> Result<Value, RuntimeError> {
        let values = self.the_values_of_the_call(arguments);
        crate::builtins::dll_call_with_the_kind(rt, &values, line).map_err(|(_, error)| error)
    }
}

/// What a parameter that is left out takes when it has no default.
fn the_value_of_a_parameter_left_out(kind: NativeType) -> Value {
    if kind.is_text() {
        Value::Text("".into())
    } else {
        Value::Int(0)
    }
}

/// The target of a call of `DynaCall`: `lib\function`, or an address.
///
/// A text that is digits alone is an address, the way the page of
/// `#DllImport` reads it. A call of `DynaCall` asks
/// `the_target_is_not_found` first, and a bare name of digits never comes
/// here: the fork reads every text target as the name of a function.
pub(crate) fn the_target_of_the_call(value: &Value) -> Result<Value, String> {
    match value {
        Value::Int(number) => Ok(Value::Int(*number)),
        Value::Float(number) => Ok(Value::Int(*number as i64)),
        Value::Text(text) => {
            let text = text.trim();
            if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
                return match text.parse::<u64>() {
                    Ok(address) => Ok(Value::Int(address as i64)),
                    Err(_) => Err(format!("{text:?} is too large for an address")),
                };
            }
            Ok(Value::Text(text.into()))
        }
        other => Err(format!(
            "the target is a text or an address, not {}",
            other.type_name().phrase()
        )),
    }
}

/// Whether the fork finds no function for the target of a call of
/// `DynaCall`, and refuses the object at the creation.
///
/// The fork binds the function when the object is made
/// (`source/lib/DllCall.cpp:1352-1373` of the v2-H and
/// `source/script2.cpp:13486-13516` of the v1-H): a text target is a name
/// that is looked up, and an integer target is an address. **Measured on
/// both binaries**:
///
/// * an address of zero is no function -- `DynaCall(0, "i")` is refused
///   under both gates;
/// * an integer that is an address makes an object under both gates --
///   `DynaCall(1, "i")`, `DynaCall(65535, "i")`, `DynaCall(65536, "i")`
///   and `DynaCall(-1, "i")` do.
///
/// A bare name -- one with no library in front of it -- is looked up in the
/// four standard modules of Windows (`user32`, `kernel32`, `comctl32` and
/// `gdi32`), and with the `A`/`W` suffix of a Unicode build
/// (`source/lib/DllCall.cpp:460-491`). Measured on this host, the 3862
/// exports of those four modules carry no name that is a number -- digits
/// alone, a decimal or a hexadecimal address -- so a bare name of that
/// shape is never found: `DynaCall("12345", "i")` and
/// `DynaCall("0x1000", "i")` are refused under both gates, and
/// `DynaCall("nosuchlib\NoSuchFunction", "i")` is refused as well.
///
/// **What is not refused here.**
///
/// * A bare name that is not a number keeps the failure of the first call.
///   A target that names a library is not refused here either: the caller
///   asks the desktop whether the machine finds the function
///   (`the_function_of_a_library_is_found`), and a desktop that answers
///   `Ok(false)` refuses the object at the creation, while one that cannot
///   answer keeps the failure of the first call.
/// * Under the h1 a bare name that is a number other than zero makes an
///   object, where the v1-H refuses the *name* and accepts the *integer*:
///   the tree carries every number of the h1 as a text, so it cannot tell
///   the literal `65536` from the literal `"65536"`, and it keeps the
///   reading that lets an address be an address. The zero is refused under
///   both readings, so the target `0` is refused under the h1 as well.
pub(crate) fn the_target_is_not_found(value: &Value, the_v1: bool) -> bool {
    match value {
        Value::Int(0) => true,
        Value::Float(number) => *number == 0.0,
        Value::Text(text) => the_bare_name_is_no_export(text, the_v1),
        _ => false,
    }
}

/// Whether a bare name of a target is one that no export of the four
/// standard modules carries: a number in decimal or hexadecimal notation.
fn the_bare_name_is_no_export(text: &str, the_v1: bool) -> bool {
    let text = text.trim();
    if text.is_empty() || text.contains('\\') {
        return false;
    }
    let Some(number) = the_number_of_a_bare_name(text) else {
        return false;
    };
    // Under the h1 the text may be the integer token of the fork, which is
    // an address: only the address zero is refused there.
    if the_v1 {
        return number == 0.0;
    }
    true
}

/// The number a bare name of a target is, in decimal or in hexadecimal
/// notation: digits with at most one point, or `0x` and the digits of the
/// hexadecimal notation, with a sign in front of either.
fn the_number_of_a_bare_name(text: &str) -> Option<f64> {
    let body = text
        .strip_prefix('+')
        .or_else(|| text.strip_prefix('-'))
        .unwrap_or(text);
    let negative = text.starts_with('-');
    if let Some(digits) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let number = i64::from_str_radix(digits, 16).ok()? as f64;
        return Some(if negative { -number } else { number });
    }
    let mut point = false;
    let mut digit = false;
    for byte in body.bytes() {
        match byte {
            b'0'..=b'9' => digit = true,
            b'.' if !point => point = true,
            _ => return None,
        }
    }
    if !digit {
        return None;
    }
    let number: f64 = body.parse().ok()?;
    Some(if negative { -number } else { number })
}

/// The bytes of the hexadecimal digits of the machine code.
pub(crate) fn the_bytes_of_the_code(digits: &str) -> Result<Vec<u8>, String> {
    let digits: String = digits.chars().filter(|c| !c.is_whitespace()).collect();
    if !digits.len().is_multiple_of(2) {
        return Err(format!("the machine code has {} digits, and a byte is two of them", digits.len()));
    }
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.as_bytes().chunks(2) {
        let byte = match (the_digit(pair[0]), the_digit(pair[1])) {
            (Some(high), Some(low)) => high << 4 | low,
            _ => return Err(format!("the machine code has {:?} in it, and it is not a digit", String::from_utf8_lossy(pair))),
        };
        bytes.push(byte);
    }
    Ok(bytes)
}

fn the_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

// -- the functions of the script that a native call writes -------------------------

/// A native call written as a function of the script.
///
/// `#DllImport` makes one out of the items of the directive, and the
/// `WinApi` makes one for a name that is no function of the script and of
/// the dialect. The body of the function is one statement, `return
/// DllCall(...)`: the target, a type and a parameter for every parameter
/// of the function, and the type of the answer. Every parameter is
/// optional -- the page of `WinApi` says that all of them are, and the
/// page of `#DllImport` gives each one a default -- and the parameters
/// that write a variable are the ones of the call (`*` in the type).
///
/// WHY a function of the script: every path that calls a function by its
/// name finds it -- the call in an expression, the line of the v1 that
/// calls a function the way a command is written, `Func()`, a timer, a
/// thread of the H5 -- and the defaults, the check of the number of the
/// arguments and the write-back of the output variables are the ones of
/// every function. Nothing of that is written a second time.
pub(crate) fn the_function_of_the_native_call(
    name: &str,
    target: Node,
    parameters: &[TheType],
    answer: &str,
    defaults: Vec<Option<Value>>,
    by_ref: bool,
    line: u32,
) -> Node {
    let mut arguments = vec![target];
    let mut names = Vec::with_capacity(parameters.len());
    for (index, parameter) in parameters.iter().enumerate() {
        let name = format!("p{}", index + 1);
        arguments.push(Node::Literal {
            value: LiteralValue::Text(parameter.the_name().into()),
            line,
        });
        // The value of a parameter that writes no variable goes as a
        // value: the `DllCall` of the v1 takes the bare name of a variable
        // as the variable itself, and refuses a text parameter that is a
        // variable with no room of its own -- the `FindWindowA()` of the
        // `WinApi` gives the empty text to its two parameters. The
        // parameter that writes a variable is the reference of it: the
        // `*` of the type asks for the address, and the call writes
        // through the reference under the two gates.
        let value = if parameter.output {
            Node::VarRef {
                name: name.clone(),
                line,
            }
        } else {
            Node::Group {
                items: vec![Node::Var {
                    name: name.clone(),
                    line,
                }],
                line,
            }
        };
        arguments.push(value);
        let default = defaults
            .get(index)
            .cloned()
            .flatten()
            .unwrap_or_else(|| the_value_of_a_parameter_left_out(parameter.kind));
        names.push(Parameter {
            name,
            default: Some(Box::new(the_literal_of(&default, line))),
            variadic: false,
            by_ref: by_ref && parameter.output,
            optional: false,
        });
    }
    arguments.push(Node::Literal { value: LiteralValue::Text(answer.to_string().into()), line });
    Node::FunctionDef(Box::new(crate::ast::FunctionDefNode {
        name: name.to_string(),
        parameters: names,
        body: vec![Node::Return {
            value: Some(Box::new(Node::Call { name: "DllCall".to_string(), arguments, line })),
            tail: Vec::new(),
            line,
            fat_arrow: false,
        }],
        declarations: Declarations::default(),
        line,
        body_line: line,
        is_macro: false,
    }))
}

/// The value as a literal of the script.
///
/// A value that has no literal (`Unset`, a reference) is the empty text:
/// the default of a parameter is read before the call, and the parameter
/// of a native call takes a number or a text.
fn the_literal_of(value: &Value, line: u32) -> Node {
    let literal = match value {
        Value::Int(number) => LiteralValue::Integer(*number),
        Value::Float(number) => LiteralValue::Float(*number),
        Value::Text(text) => LiteralValue::Text(text.clone()),
        _ => LiteralValue::Text("".into()),
    };
    Node::Literal { value: literal, line }
}

/// The function of a row of the table of the `WinApi`.
///
/// The target is the DLL and the name the table writes: the lookup of a
/// symbol tells the case apart, and the script may have written the name
/// in lower case.
pub(crate) fn the_function_of_the_winapi(
    name: &str,
    dll: &str,
    function: &str,
    letters: &str,
    line: u32,
) -> Result<Node, String> {
    let definition = TheDefinition::of_the_winapi(letters)?;
    let count = definition.parameters.len();
    let target = Node::Literal { value: LiteralValue::Text(format!("{dll}\\{function}").into()), line };
    let answer = the_name_of_the_type(definition.returns).to_string();
    Ok(the_function_of_the_native_call(name, target, &definition.parameters, &answer, vec![None; count], false, line))
}

/// The function of a `#DllImport`.
///
/// The text is the rest of the line of the directive, as the lexer gives
/// it: `Name, Target, ...`. The two gates read what follows the target in
/// two ways, and both were measured on the binaries of the fork:
///
/// * **The h1** (`source/util.cpp:3020-3357` of the v1-H): the items are
///   `Type, Default` pairs, and the **last** item is the type of the
///   answer when the count the fork makes is odd. The types are the ones
///   of `DllCall` of the v1: the names and their one letter, with a `U` in
///   front and a `*`, a `p` or a `P` at the end. Measured: `i`, `ui`, `t`,
///   `6`, `Int`, `Int*`, `Int P` and `i p` are types, and `i6`, `ui6`, `q`,
///   `HResult` and `BStr` are not; a target alone makes a function of no
///   parameter; an item that is a number moves the parity, so `6, 0` reads
///   `0` as the type of the answer and `6, 0, 7` reads one pair and leaves
///   `7` out.
/// * **The h2** (`source/script.cpp:13992-14138` of the v2-H): the first
///   item is the **definition** of the mini-language of `DynaCall` and the
///   items after it are the defaults, one for every parameter. Measured:
///   `i`, `i6`, `ui`, `t`, `s`, `iii`, `i=iii`, `ui=iii` and `i==i` make a
///   function, `ii6` makes three parameters out of `i`, `6` and `i`, a
///   definition that holds a space is refused, a name of `DllCall` is
///   refused, and a directive with no item after the target is refused.
///
/// Both gates count the items the same way: the number of the commas, and
/// one more when the rest does not begin with a number whose value is not
/// zero (`source/util.cpp:3136-3144` and `source/script.cpp:14100-14111`).
pub(crate) fn the_import(text: &str, line: u32, the_v1: bool) -> Result<Node, String> {
    // The page writes the directive both ways: `#DllImport Name, Target,
    // ...` in the line of the syntax and `#DllImport, Name, Target, ...`
    // in the examples. A comma that follows the name of the directive
    // separates it from the name of the function, and the tree reads both:
    // the item before that comma is empty. Measured on the v1-H: the comma
    // is the delimiter that ends the name of the directive there
    // (`source/script.cpp:4226`), so that form is a directive; the v2-H
    // ends the name of a directive at a space or a tab alone
    // (`source/script.cpp:4064`), and the tree keeps reading the comma
    // under the h2 as well.
    let mut items: Vec<&str> = text
        .split(',')
        .map(|item| {
            let trimmed = item.trim();
            trimmed
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(trimmed)
        })
        .collect();
    if items.first().is_some_and(|item| item.is_empty()) {
        items.remove(0);
    }
    let [name, target, rest @ ..] = items.as_slice() else {
        return Err("the directive names a function and its target: #DllImport Name, DllFile\\Function, Type, Default, ...".to_string());
    };
    if name.is_empty()
        || target.is_empty()
        || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err("the directive names a function and its target: #DllImport Name, DllFile\\Function, Type, Default, ...".to_string());
    }
    let begins_with_a_number = rest.first().is_some_and(|item| the_leading_number(item) != 0);
    let count = if rest.is_empty() || begins_with_a_number { 0 } else { 1 } + rest.len().saturating_sub(1);
    if the_v1 {
        the_import_of_the_v1(name, target, rest, count, line)
    } else {
        the_import_of_the_v2(name, target, rest, count, line)
    }
}

/// The number the text begins with, the way `ATOI` reads it: an optional
/// sign and the digits of the decimal notation, and nothing else -- the
/// digits of a hexadecimal number stop at the `x`, so `0x10` is zero.
fn the_leading_number(text: &str) -> i64 {
    let text = text.trim_start();
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let digits: String = body.chars().take_while(|letter| letter.is_ascii_digit()).collect();
    // A number that does not fit is not zero: the fork reads one that is
    // not zero, and the count moves with it.
    let number = digits.parse::<i64>().unwrap_or(if digits.is_empty() { 0 } else { i64::MAX });
    if negative { -number } else { number }
}

/// The function of a `#DllImport` of the h1: the pairs of a type and a
/// default, and the last item as the type of the answer when the count is
/// odd.
fn the_import_of_the_v1(
    name: &str,
    target: &str,
    rest: &[&str],
    count: usize,
    line: u32,
) -> Result<Node, String> {
    // `source/util.cpp:3143-3144`: the fork asks for a third parameter
    // only when the rest is not empty, so a target alone makes a function
    // of no parameter and of an `Int` answer.
    if !rest.is_empty() && count < 1 {
        return Err("the directive names a type and a default for a parameter, or a type of the answer: #DllImport Name, DllFile\\Function, Type, Default, ...".to_string());
    }
    let (pairs, answer) = if count % 2 == 1 {
        (&rest[..count - 1], Some(rest[rest.len() - 1]))
    } else {
        (&rest[..count], None)
    };
    let mut parameters = Vec::new();
    let mut defaults = Vec::new();
    for pair in pairs.chunks(2) {
        let (Some(kind), Some(default)) = (pair.first(), pair.get(1)) else {
            return Err("the directive names a type and a default for a parameter, or a type of the answer: #DllImport Name, DllFile\\Function, Type, Default, ...".to_string());
        };
        let Some(parameter) = the_type_of_the_item_of_the_v1(kind) else {
            return Err(format!("{kind} is not a type of DllCall"));
        };
        parameters.push(parameter);
        defaults.push(Some(the_value_of_the_import(default, parameter.kind)));
    }
    let answer = match answer {
        Some(text) => the_answer_of_the_import_of_the_v1(text)?,
        // The answer is an `Int` when no item names it
        // (`source/util.cpp:3154-3155`).
        None => "Int".to_string(),
    };
    // A parameter whose type has the asterisk writes the variable of the
    // caller, and it is a parameter by reference of the function: the v1
    // takes the variable as the alias of the caller, and the v2 wants the
    // reference of it at the call (`GetExit(-1, &code)`), the way every
    // function of the v2 does (the tree's reading: the page shows the
    // asterisk of `DllCall` and no example of an output).
    Ok(the_function_of_the_native_call(
        name,
        the_target_of_the_import_or_code(target, line),
        &parameters,
        &answer,
        defaults,
        true,
        line,
    ))
}

/// The type of an item of a `#DllImport` of the h1, the way the fork of
/// the v1 reads it (`source/script2.cpp:13193-13307`): a `U` in front
/// makes the type unsigned, the names of the types of `DllCall` and their
/// one letter are read without the case, and a `*`, a `p` or a `P` that is
/// the first one after the first letter -- with nothing but spaces after
/// it -- says that the parameter writes the variable of the call.
///
/// **Measured on the binary of the v1-H**: `i`, `ui`, `t`, `6`, `Int`,
/// `Int*`, `Int P` and `i p` are types; `i6`, `ui6`, `q`, `HResult` and
/// `BStr` are refused with `Invalid arg type.` -- the two letters of
/// `i6` belong to the mini-language of a `DynaCall`, and the reader of an
/// item of a `#DllImport` reads one name or one letter.
fn the_type_of_the_item_of_the_v1(text: &str) -> Option<TheType> {
    let mut rest = text.trim();
    let unsigned = rest.chars().next().is_some_and(|letter| letter.eq_ignore_ascii_case(&'u'));
    if unsigned {
        rest = &rest[1..];
    }
    if rest.is_empty() {
        return None;
    }
    let letters: Vec<char> = rest.chars().collect();
    let mut end = letters.len();
    let mut output = false;
    for (at, letter) in letters.iter().enumerate().skip(1) {
        if matches!(letter, '*' | 'p' | 'P') {
            if letters[at + 1..].iter().all(|letter| letter.is_whitespace()) {
                output = true;
                end = at;
            }
            break;
        }
    }
    let body: String = letters[..end].iter().collect();
    let kind = match body.trim_end().to_ascii_lowercase().as_str() {
        "int" | "i" => NativeType::Int,
        "str" | "s" => NativeType::Str,
        "ptr" | "t" => NativeType::Ptr,
        "short" | "h" => NativeType::Short,
        "char" | "c" => NativeType::Char,
        "int64" | "6" => NativeType::Int64,
        "float" | "f" => NativeType::Float,
        "double" | "d" => NativeType::Double,
        "astr" | "a" => NativeType::AStr,
        "wstr" | "w" => NativeType::WStr,
        _ => return None,
    };
    Some(TheType { kind: the_unsigned(kind, unsigned), output })
}

/// The type of the answer of a `#DllImport` of the h1: the last item, with
/// the word `CDecl` in front of it (`source/util.cpp:3159-3182`). The
/// convention of C alone is an `Int`, and an item that is empty where the
/// answer is read is refused -- measured on the binary: `#DllImport F,
/// msvcrt\abs, i, 0,` is `Invalid return type.` with no name.
fn the_answer_of_the_import_of_the_v1(text: &str) -> Result<String, String> {
    let text = text.trim_start();
    let (cdecl, rest) = match text.get(..5) {
        Some(head) if head.eq_ignore_ascii_case("cdecl") => (true, text[5..].trim_start()),
        _ => (false, text),
    };
    let rest = rest.trim_end();
    if rest.is_empty() {
        return if cdecl {
            Ok("CDecl Int".to_string())
        } else {
            Err("the item that names the type of the answer is empty".to_string())
        };
    }
    let Some(parameter) = the_type_of_the_item_of_the_v1(rest) else {
        return Err(format!("{rest} is not a type of DllCall"));
    };
    // The asterisk of the answer is the one of `DllCall` (a `Str*` is the
    // text the pointer points at), so the name of the type carries it.
    let mut name = the_name_of_the_type(parameter.kind).to_string();
    if parameter.output {
        name.push('*');
    }
    Ok(format!("{}{name}", if cdecl { "CDecl " } else { "" }))
}

/// The function of a `#DllImport` of the h2: the definition of the
/// mini-language of `DynaCall`, and a default for every parameter after
/// it.
fn the_import_of_the_v2(
    name: &str,
    target: &str,
    rest: &[&str],
    count: usize,
    line: u32,
) -> Result<Node, String> {
    // `source/script.cpp:14107-14111`: the fork asks for a third
    // parameter whatever the rest is, so a target alone is refused.
    if count < 1 {
        return Err("the directive names the definition of the call after the target: #DllImport Name, DllFile\\Function, Definition, Default, ...".to_string());
    }
    let items = &rest[..count];
    let definition = TheDefinition::of_the_text(items[0])?;
    let mut defaults = Vec::with_capacity(definition.parameters.len());
    for (index, parameter) in definition.parameters.iter().enumerate() {
        match items.get(index + 1) {
            Some(item) => defaults.push(Some(the_default_of_the_import_of_the_v2(item, *parameter)?)),
            None => defaults.push(None),
        }
    }
    let answer = format!(
        "{}{}",
        if definition.cdecl { "CDecl " } else { "" },
        the_name_of_the_type(definition.returns)
    );
    Ok(the_function_of_the_native_call(
        name,
        the_target_of_the_import_or_code(target, line),
        &definition.parameters,
        &answer,
        defaults,
        true,
        line,
    ))
}

/// The default of a parameter of a `#DllImport` of the h2.
///
/// The fork gives every default to the call as a text, and the parameter
/// takes it the way its type reads a text
/// (`source/lib/DllCall.cpp:1449-1521`): a text parameter or a pointer
/// takes the text as it was written, and every other type takes a number
/// and refuses a text -- measured on the binary: `i, 7` answers `7` and
/// `i, abc` is refused at the load. A default that is more than the
/// parameters is not read, and a parameter that has none takes zero.
fn the_default_of_the_import_of_the_v2(text: &str, parameter: TheType) -> Result<Value, String> {
    let text = text.trim();
    if parameter.kind.is_text() || matches!(parameter.kind, NativeType::Ptr | NativeType::UPtr) {
        return Ok(Value::Text(text.into()));
    }
    if !the_text_is_a_number_of_the_v2(text) {
        return Err(format!("the default {text:?} of a parameter is not a number"));
    }
    Ok(the_value_of_the_import(text, parameter.kind))
}

/// Whether a text is a number the way the fork reads the default of a
/// parameter of the h2: `IsNumeric` with a negative, a float and no impure
/// text (`source/util.cpp:329-...` of the v2-H) -- an optional sign, the
/// digits of the decimal or of the hexadecimal notation, at most one
/// point, an exponent that follows a digit, and spaces around it. A text
/// that is empty is no number.
fn the_text_is_a_number_of_the_v2(text: &str) -> bool {
    let text = text.trim();
    let body = text
        .strip_prefix('-')
        .or_else(|| text.strip_prefix('+'))
        .unwrap_or(text);
    if body.is_empty() {
        return false;
    }
    if let Some(digits) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    let mut point = false;
    let mut exponent = false;
    let mut digit = false;
    let mut letters = body.bytes().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            b'0'..=b'9' => digit = true,
            b'.' if !point && !exponent => point = true,
            b'e' | b'E' if digit && !exponent => {
                exponent = true;
                digit = false;
                if matches!(letters.peek(), Some(b'+') | Some(b'-')) {
                    letters.next();
                }
            }
            _ => return false,
        }
    }
    digit
}

/// The target of a `#DllImport` as a value of the script.
fn the_target_of_the_import_or_code(target: &str, line: u32) -> Node {
    // The target may be the machine code itself: the page says that a
    // text of hexadecimal digits is one, and the mark of the code goes in
    // front of it for `DllCall`. Otherwise the built-in variables the page
    // allows in the name of the library are read when the function is
    // called.
    if the_target_is_the_code(target) {
        the_literal_of(&Value::Text(format!("{THE_MARK_OF_THE_CODE}{target}").into()), line)
    } else {
        the_target_of_the_import(target, line)
    }
}

/// The target of a `#DllImport` as the script writes it: a text, with the
/// built-in variables it carries (`%A_AhkPath%\\ahkExec`) read when the
/// function is called.
fn the_target_of_the_import(target: &str, line: u32) -> Node {
    let text = |piece: &str| Node::Literal { value: LiteralValue::Text(piece.to_string().into()), line };
    let mut pieces = Vec::new();
    let mut rest = target;
    while let Some(at) = rest.find('%')
        && let Some(end) = rest[at + 1..].find('%').map(|end| at + 1 + end)
    {
        let (before, after) = (&rest[..at], &rest[end + 1..]);
        if !before.is_empty() {
            pieces.push(text(before));
        }
        let name = &rest[at + 1..end];
        if !name.is_empty() {
            pieces.push(Node::Var { name: name.to_string(), line });
        }
        rest = after;
    }
    if !rest.is_empty() {
        pieces.push(text(rest));
    }
    let mut pieces = pieces.into_iter().rev();
    let Some(mut joined) = pieces.next() else {
        return text("");
    };
    for piece in pieces {
        joined = Node::Binary {
            op: crate::ast::BinaryOp::Concat,
            left: Box::new(piece),
            right: Box::new(joined),
            line,
        };
    }
    joined
}

/// Whether the target of a `#DllImport` is machine code and not a
/// function of a library.
///
/// The page: the code of 64 bits may follow the code of 32 bits after a
/// colon. A target that names a library has a backslash; a name that is
/// digits and the letters of the hexadecimal notation, and that begins
/// with a digit, is no name of a function.
fn the_target_is_the_code(target: &str) -> bool {
    let hex = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    if target.contains('\\') {
        return false;
    }
    match target.split_once(':') {
        Some((of_32, of_64)) => (of_32.is_empty() || hex(of_32)) && hex(of_64),
        None => target.as_bytes().first().is_some_and(|byte| byte.is_ascii_digit()) && hex(target),
    }
}

/// The value of the default of a parameter of a `#DllImport`.
///
/// Measured on the page: a text is written without quotes, and a text
/// that begins with a number is the number it begins with -- `0ABC` is
/// `0`, and the digits of a hexadecimal number are taken whole.
fn the_value_of_the_import(text: &str, kind: NativeType) -> Value {
    let text = text.trim();
    if text.is_empty() {
        return the_value_of_a_parameter_left_out(kind);
    }
    let begins_with_a_number = text.as_bytes().first().is_some_and(|byte| byte.is_ascii_digit())
        || (text.len() > 1
            && text.as_bytes().first().is_some_and(|byte| matches!(byte, b'+' | b'-'))
            && text.as_bytes()[1].is_ascii_digit());
    if !begins_with_a_number {
        return Value::Text(text.into());
    }
    // The sign is a part of the number: `-1` is minus one, and it is the
    // handle of the process of the script for the machine (the tree's
    // reading: the examples of the page carry no sign).
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, text[1..].trim_start()),
        Some(b'+') => (false, text[1..].trim_start()),
        _ => (false, text),
    };
    if let Some(digits) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        let digits: String = digits.chars().take_while(|char| char.is_ascii_hexdigit()).collect();
        if let Ok(number) = i64::from_str_radix(&digits, 16) {
            return Value::Int(if negative { -number } else { number });
        }
    }
    let number: String = body
        .chars()
        .scan(false, |after_point, char| {
            if char.is_ascii_digit() {
                Some(char)
            } else if char == '.' && !*after_point {
                *after_point = true;
                Some(char)
            } else {
                None
            }
        })
        .collect();
    if number.contains('.') {
        let number: f64 = number.parse().unwrap_or(0.0);
        return Value::Float(if negative { -number } else { number });
    }
    // A whole number is an `Int`; one that is too large for it is the
    // `Float` of the same digits.
    match number.parse::<i64>() {
        Ok(number) => Value::Int(if negative { -number } else { number }),
        Err(_) => Value::Float(
            number
                .parse::<f64>()
                .map(|number| if negative { -number } else { number })
                .unwrap_or(0.0),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the(letters: &str) -> Vec<String> {
        TheDefinition::of_the_text(letters).expect("the definition is read").parameters.iter().map(|parameter| parameter.the_name()).collect()
    }

    #[test]
    fn the_letters_are_the_short_types_of_the_fork() {
        assert_eq!(the("tui"), ["Ptr", "UInt"]);
        // The walk of the fork reads one letter at a time: `6` is the
        // `Int64` of the mini-language and `i6` is an `Int` and an `Int64`,
        // where the page of `DynaCall` says that `i6` is the `Int64`.
        assert_eq!(the("6"), ["Int64"]);
        assert_eq!(the("i6"), ["Int", "Int64"]);
        assert_eq!(the("isawhcfdt"), ["Int", "Str", "AStr", "WStr", "Short", "Char", "Float", "Double", "Ptr"]);
        assert_eq!(the("uhucui6"), ["UShort", "UChar", "UInt", "Int64"]);
        // The `y` and the `z` are letters of the table of the `WinApi`
        // alone, and the fork refuses a definition that holds them.
        assert!(TheDefinition::of_the_text("yz").is_err());
        // The page says that a space between the parameters is ignored;
        // the code counts the space as a letter and refuses the
        // definition, and so does the tree.
        assert!(TheDefinition::of_the_text("i s").is_err());
    }

    #[test]
    fn the_star_and_the_p_belong_to_the_type_before_them() {
        // The `*` and the `p` of the fork come after the type they belong
        // to (`source/script2.cpp:13345-13350`).
        assert_eq!(the("ui*s"), ["UInt*", "Str"]);
        assert_eq!(the("uip"), ["UInt*"]);
        // The walk ends at a `p`, and the letters it read are then fewer
        // than the ones it counted: the page gives `"ui=uips"` as the
        // second spelling of `"ui=ui*s"`, and the code refuses it.
        assert!(TheDefinition::of_the_text("uips").is_err());
    }

    #[test]
    fn the_name_of_a_method_is_read_as_the_type_of_the_answer() {
        assert_eq!(the_answer_of_the_first_argument("Int"), Ok(NativeType::Int));
        assert_eq!(the_answer_of_the_first_argument("uint"), Ok(NativeType::UInt));
        assert_eq!(the_answer_of_the_first_argument("6"), Ok(NativeType::Int64));
        assert_eq!(the_answer_of_the_first_argument("Str"), Ok(NativeType::Str));
        // A name that is no type is the refusal of the fork, and so is a
        // `U` with nothing after it.
        assert_eq!(the_answer_of_the_first_argument("NewText"), Err(TheAnswerOfACall::NoType));
        assert_eq!(the_answer_of_the_first_argument("U"), Err(TheAnswerOfACall::NoType));
        // The mark of an address counts only at the end, and the tree
        // refuses the answer that the fork would dereference.
        assert_eq!(the_answer_of_the_first_argument("Int*"), Err(TheAnswerOfACall::AnAddress));
        assert_eq!(the_answer_of_the_first_argument("Int P"), Err(TheAnswerOfACall::AnAddress));
        assert_eq!(the_answer_of_the_first_argument("Int*X"), Err(TheAnswerOfACall::NoType));
    }

    #[test]
    fn the_answer_and_the_convention_are_before_the_equal_sign() {
        let definition = TheDefinition::of_the_text("t==uis").expect("it is read");
        assert_eq!(definition.returns, NativeType::Ptr);
        assert!(definition.cdecl);
        assert_eq!(the("h==h"), ["Short"]);
        let definition = TheDefinition::of_the_text("h==h").expect("it is read");
        assert_eq!(definition.returns, NativeType::Short);
        assert_eq!(definition.parameters, [TheType { kind: NativeType::Short, output: false }]);
        // The answer is an `Int` when the definition does not say.
        let definition = TheDefinition::of_the_text("ui").expect("it is read");
        assert_eq!(definition.returns, NativeType::Int);
        // The letters before the last `=` are the answer, and the fork
        // reads the type of an unsigned one from the second letter.
        let definition = TheDefinition::of_the_text("u6=ui").expect("it is read");
        assert_eq!(definition.returns, NativeType::UInt64);
        // A letter of the answer that is no type is refused, and so is an
        // answer of more letters than the place of the fork holds.
        assert!(TheDefinition::of_the_text("q=ui").is_err());
        assert!(TheDefinition::of_the_text("iiii=ui").is_err());
    }

    #[test]
    fn a_letter_that_is_not_a_type_is_refused() {
        let refusal = TheDefinition::of_the_text("uiq").expect_err("q is not a type");
        assert_eq!(refusal, "the letter 'q' of the definition is not a type");
    }

    #[test]
    fn the_order_names_the_parameters_and_the_rest_follow() {
        let definition = TheDefinition::of_the_text("t=tuitt").expect("it is read");
        let changed = definition.clone().with_the_order(&[3]).expect("the order is read");
        assert_eq!(changed.order, [2, 0, 1, 3]);
        let changed = definition.with_the_order(&[2, 3]).expect("the order is read");
        assert_eq!(changed.order, [1, 2, 0, 3]);
        assert_eq!(TheDefinition::of_the_text("ui").expect("it is read").with_the_order(&[4]).expect_err("too far"), "the order names the parameter 4 and the function takes 1");
    }

    #[test]
    fn the_values_of_a_call_are_the_ones_of_dllcall() {
        let definition = TheDefinition::of_the_text("ui=tssui").expect("it is read").with_the_order(&[2, 3]).expect("the order is read");
        let native = TheNative::of_the_call(Value::Text("user32\\MessageBox".into()), definition, &[Value::Int(0), Value::Text("DefaultText".into()), Value::Text("DefaultTitle".into())]).expect("it is made");
        let texts: Vec<String> = native.the_values_of_the_call(&[]).iter().map(|value| value.to_text()).collect();
        assert_eq!(texts, ["user32\\MessageBox", "Ptr", "0", "Str", "DefaultText", "Str", "DefaultTitle", "UInt", "0", "UInt"]);
        // One argument gives the first place of the call, which is the
        // second parameter of the function: the target, the type and the
        // value of the first parameter come before it.
        let texts: Vec<String> = native.the_values_of_the_call(&[Value::Text("NewText".into())]).iter().map(|value| value.to_text()).collect();
        assert_eq!(texts[4], "NewText");
        assert_eq!(texts[2], "0");
        // A parameter that is left out takes the empty text when it is a
        // text, and zero otherwise; a place the call leaves empty is one
        // it left out.
        let native = TheNative::of_the_call(
            Value::Text("user32\\MessageBox".into()),
            TheDefinition::of_the_text("ts").expect("it is read"),
            &[],
        ).expect("it is made");
        let texts: Vec<String> = native.the_values_of_the_call(&[Value::Int(7), Value::Unset]).iter().map(|value| value.to_text()).collect();
        assert_eq!(texts, ["user32\\MessageBox", "Ptr", "7", "Str", "", "Int"]);
    }

    #[test]
    fn a_target_of_digits_is_an_address() {
        assert_eq!(the_target_of_the_call(&Value::Text("123456".into())), Ok(Value::Int(123456)));
        assert_eq!(the_target_of_the_call(&Value::Text("kernel32\\Sleep".into())), Ok(Value::Text("kernel32\\Sleep".into())));
        assert_eq!(the_target_of_the_call(&Value::Int(65536)), Ok(Value::Int(65536)));
        assert!(the_target_of_the_call(&Value::Unset).is_err());
    }

    #[test]
    fn the_code_is_two_digits_a_byte() {
        assert_eq!(the_bytes_of_the_code("8AE18AC5C3"), Ok(vec![0x8A, 0xE1, 0x8A, 0xC5, 0xC3]));
        assert!(the_bytes_of_the_code("8AE").is_err());
        assert!(the_bytes_of_the_code("8AE18AG5").is_err());
    }

    #[test]
    fn an_import_is_a_function_whose_body_is_one_call() {
        let node = the_import("SendMsg,user32\\SendMessage,PTR,0,UInt,0x999,PTR,111,PTR,222,PTR", 3, true)
            .expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let crate::ast::FunctionDefNode { name, parameters, body, .. } = func_def.as_ref();
        assert_eq!(name, "SendMsg");
        assert_eq!(parameters.len(), 4);
        assert!(parameters.iter().all(|parameter| !parameter.is_required() && !parameter.by_ref));
        assert_eq!(body.len(), 1);
        assert!(matches!(&body[0], Node::Return { tail, .. } if tail.is_empty()));
        // The page writes the directive with a comma and a space, and the
        // answer may follow the pairs with `CDecl` in front of it.
        let node = the_import("ExecScript, %A_AhkPath%\\ahkExec, Str, , CDecl", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let crate::ast::FunctionDefNode { parameters, body, .. } = func_def.as_ref();
        assert_eq!(parameters.len(), 1);
        let Node::Return { value: Some(value), .. } = &body[0] else {
            panic!("the body returns the call");
        };
        let Node::Call { arguments, .. } = value.as_ref() else {
            panic!("the body calls DllCall");
        };
        assert_eq!(arguments.len(), 4);
        // The target may be the built-in variables of the page, and the
        // answer is an `Int` when `CDecl` is written alone.
        let node = the_import("ExecScript, %A_AhkPath%\\ahkExec, Str, , CDecl", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let body = &func_def.body;
        let Node::Return { value: Some(value), .. } = &body[0] else {
            panic!("the body returns the call");
        };
        let Node::Call { arguments, .. } = value.as_ref() else {
            panic!("the body calls DllCall");
        };
        assert!(matches!(&arguments[0], Node::Binary { .. }));
        assert!(the_import("F, x, UInt, 0, Nonsense", 1, true).is_err());
        assert!(the_import("F, x, NoType, 0", 1, true).is_err());
        assert!(the_import("F", 1, true).is_err());
        // A target of machine code carries the mark of it.
        let node = the_import("RGB_TO_BGR,8B4C:C3,UInt,,CDecl UInt", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let body = &func_def.body;
        let Node::Return { value: Some(value), .. } = &body[0] else {
            panic!("the body returns the call");
        };
        let Node::Call { arguments, .. } = value.as_ref() else {
            panic!("the body calls DllCall");
        };
        let Node::Literal { value: LiteralValue::Text(target), .. } = &arguments[0] else {
            panic!("the target is a text");
        };
        assert!(target.starts_with(THE_MARK_OF_THE_CODE));
        // The parameters that write a variable are the ones of the call,
        // and they are by reference under the two gates.
        let node = the_import("F, x, UInt*, 0", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let parameters = &func_def.parameters;
        assert!(parameters[0].by_ref);
    }

    /// The types of an item of the h1 are the names of `DllCall` of the v1
    /// and their one letter, with a `U` in front and a `*`, a `p` or a `P`
    /// at the end. Measured on the binary of the v1-H: `i6` and `ui6` are
    /// two letters of the mini-language of a `DynaCall` and are refused
    /// here, and `HResult` and `BStr` are not types of the v1.
    #[test]
    fn the_types_of_an_item_of_the_h1_are_the_ones_of_the_v1() {
        let kind = |text: &str| the_type_of_the_item_of_the_v1(text).map(|parameter| parameter.the_name());
        assert_eq!(kind("i"), Some("Int".to_string()));
        assert_eq!(kind("ui"), Some("UInt".to_string()));
        assert_eq!(kind("t"), Some("Ptr".to_string()));
        assert_eq!(kind("6"), Some("Int64".to_string()));
        assert_eq!(kind("Int"), Some("Int".to_string()));
        assert_eq!(kind("UInt"), Some("UInt".to_string()));
        assert_eq!(kind("PTR"), Some("Ptr".to_string()));
        assert_eq!(kind("Int*"), Some("Int*".to_string()));
        assert_eq!(kind("Int P"), Some("Int*".to_string()));
        assert_eq!(kind("i p"), Some("Int*".to_string()));
        assert_eq!(kind("ui*"), Some("UInt*".to_string()));
        // The mark of an address counts only at the end of the item.
        assert_eq!(kind("IntPtr"), None);
        assert!(the_type_of_the_item_of_the_v1("i6").is_none());
        assert!(the_type_of_the_item_of_the_v1("ui6").is_none());
        assert!(the_type_of_the_item_of_the_v1("q").is_none());
        assert!(the_type_of_the_item_of_the_v1("HResult").is_none());
        assert!(the_type_of_the_item_of_the_v1("BStr").is_none());
        assert!(the_type_of_the_item_of_the_v1("").is_none());
        assert!(the_type_of_the_item_of_the_v1("u").is_none());
    }

    /// The count the fork makes of the items after the target moves when
    /// the rest begins with a number: measured on the binary of the v1-H,
    /// `6, 0` reads `0` as the type of the answer, `6, 0, 7` reads one
    /// pair and leaves `7` out, and a single `6` is `Parameter #3
    /// required`.
    #[test]
    fn the_first_item_moves_the_parity_of_the_h1() {
        assert_eq!(the_leading_number("6"), 6);
        assert_eq!(the_leading_number(" 6"), 6);
        assert_eq!(the_leading_number("-5"), -5);
        assert_eq!(the_leading_number("0"), 0);
        assert_eq!(the_leading_number("0ABC"), 0);
        assert_eq!(the_leading_number("0x10"), 0);
        assert_eq!(the_leading_number("Int"), 0);
        assert_eq!(the_leading_number(""), 0);
        // `6, 0`: the count is one, so the last item is the answer.
        assert_eq!(
            the_import("F, x, 6, 0", 1, true).expect_err("the answer is 0"),
            "0 is not a type of DllCall"
        );
        // `6, 0, 7`: the count is two, so the items are one pair.
        let node = the_import("F, x, 6, 0, 7", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        assert_eq!(func_def.parameters.len(), 1);
        // A single item that is a number is a third parameter the fork
        // asks for.
        assert!(the_import("F, x, 6", 1, true).is_err());
        // A target alone makes a function of no parameter, and the answer
        // is an `Int`.
        let node = the_import("F, x", 1, true).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        assert!(func_def.parameters.is_empty());
        // An item that is empty where the answer is read is refused.
        assert_eq!(
            the_import("F, x, i, 0,", 1, true).expect_err("the answer is empty"),
            "the item that names the type of the answer is empty"
        );
    }

    /// The h2 reads the first item as the definition of the mini-language
    /// of `DynaCall` and the items after it as the defaults. Measured on
    /// the binary of the v2-H: `i`, `i6`, `ui`, `t`, `s`, `iii`, `i=iii`,
    /// `ui=iii` and `i==i` make a function; a name of `DllCall`, a
    /// definition that holds a space and a directive with no item after
    /// the target are refused.
    #[test]
    fn the_h2_reads_the_definition_and_the_defaults() {
        let node = the_import("F, kernel32\\MulDiv, i=iii, 1, 3, 1", 1, false).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        let crate::ast::FunctionDefNode { parameters, body, .. } = func_def.as_ref();
        assert_eq!(parameters.len(), 3);
        let Node::Return { value: Some(value), .. } = &body[0] else {
            panic!("the body returns the call");
        };
        let Node::Call { arguments, .. } = value.as_ref() else {
            panic!("the body calls DllCall");
        };
        // The target, a type and a value for every parameter, and the type
        // of the answer.
        assert_eq!(arguments.len(), 8);
        // `ii6` is three parameters of the walk of the letters, and a
        // default beyond the parameters is not read.
        let node = the_import("F, kernel32\\MulDiv, ii6, 1, 3, 1, 9", 1, false).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        assert_eq!(func_def.parameters.len(), 3);
        // A name of `DllCall` is no definition, and neither is a
        // definition that holds a space.
        assert!(the_import("F, x, Int", 1, false).is_err());
        assert!(the_import("F, x, Int, 1", 1, false).is_err());
        assert!(the_import("F, x, i i", 1, false).is_err());
        assert!(the_import("F, x, q", 1, false).is_err());
        // A directive with no item after the target is refused, and so is
        // one whose single item is a number.
        assert!(the_import("F, x", 1, false).is_err());
        assert!(the_import("F, x, 6", 1, false).is_err());
        // The first item that is a number is the definition, and the last
        // item is not read: `6, 0` is one `Int64` parameter.
        let node = the_import("F, x, 6, 0", 1, false).expect("it is read");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the directive makes a function");
        };
        assert_eq!(func_def.parameters.len(), 1);
    }

    /// A default of a parameter of the h2 that is no number is refused
    /// when the parameter takes a number, and a text parameter or a
    /// pointer takes the text as it was written.
    #[test]
    fn the_default_of_a_parameter_of_the_h2_is_a_number_or_a_text() {
        assert!(the_text_is_a_number_of_the_v2("7"));
        assert!(the_text_is_a_number_of_the_v2(" -7 "));
        assert!(the_text_is_a_number_of_the_v2("1.5"));
        assert!(the_text_is_a_number_of_the_v2("0x10"));
        assert!(the_text_is_a_number_of_the_v2("1e5"));
        // A point at the end is a float for the fork, and an exponent
        // needs a digit after it (`source/util.cpp:405-430`).
        assert!(the_text_is_a_number_of_the_v2("1."));
        assert!(!the_text_is_a_number_of_the_v2("1e"));
        assert!(!the_text_is_a_number_of_the_v2("."));
        assert!(!the_text_is_a_number_of_the_v2(""));
        assert!(!the_text_is_a_number_of_the_v2("abc"));
        assert!(!the_text_is_a_number_of_the_v2("1 2"));
        assert!(!the_text_is_a_number_of_the_v2("0ABC"));
        assert_eq!(
            the_default_of_the_import_of_the_v2("7", TheType { kind: NativeType::Int, output: false }),
            Ok(Value::Int(7))
        );
        assert!(the_default_of_the_import_of_the_v2("abc", TheType { kind: NativeType::Int, output: false }).is_err());
        assert_eq!(
            the_default_of_the_import_of_the_v2("abc", TheType { kind: NativeType::Str, output: false }),
            Ok(Value::Text("abc".into()))
        );
        assert_eq!(
            the_default_of_the_import_of_the_v2("7", TheType { kind: NativeType::Ptr, output: false }),
            Ok(Value::Text("7".into()))
        );
    }

    #[test]
    fn a_default_that_begins_with_a_number_is_the_number() {
        assert_eq!(the_value_of_the_import("0ABC", NativeType::Int), Value::Int(0));
        assert_eq!(the_value_of_the_import("0xA", NativeType::Int), Value::Int(10));
        assert_eq!(the_value_of_the_import("123", NativeType::Int), Value::Int(123));
        assert_eq!(the_value_of_the_import("1.5x", NativeType::Double), Value::Float(1.5));
        assert_eq!(the_value_of_the_import("abc", NativeType::Int), Value::Text("abc".into()));
        assert_eq!(the_value_of_the_import("", NativeType::Str), Value::Text("".into()));
        assert_eq!(the_value_of_the_import("", NativeType::Int), Value::Int(0));
    }

    #[test]
    fn a_row_of_the_winapi_is_a_function_with_the_last_letter_for_the_answer() {
        let node = the_function_of_the_winapi("IsWindowVisible", "user32", "IsWindowVisible", "ti", 0)
            .expect("it is made");
        let Node::FunctionDef(func_def) = &node else {
            panic!("the row makes a function");
        };
        let crate::ast::FunctionDefNode { name, parameters, body, .. } = func_def.as_ref();
        assert_eq!(name, "IsWindowVisible");
        assert_eq!(parameters.len(), 1);
        let Node::Return { value: Some(value), .. } = &body[0] else {
            panic!("the body returns the call");
        };
        let Node::Call { arguments, .. } = value.as_ref() else {
            panic!("the body calls DllCall");
        };
        // The target, the type and the parameter, and the type of the answer.
        assert_eq!(arguments.len(), 4);
        assert!(the_function_of_the_winapi("F", "x", "F", "", 0).is_err());
    }
}
