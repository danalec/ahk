use super::*;

// -- the functions the ks dialect adds --------------------------------------------
//
// The table of them is in `extensions.rs`, and the dialect of KeySharp is
// the one that carries it: the v2.0.19 does not see any of these names.

/// `ATan2(Y, X)`: the arc whose tangent is the quotient, in the quadrant
/// the signs name.
pub(crate) fn ks_atan2(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let y = number_argument(values, 0, line, "ATan2")?;
    let x = number_argument(values, 1, line, "ATan2")?;
    Ok(Value::Float(crate::runtime::atan2(y, x)))
}

/// `Sinh`, `Cosh` and `Tanh`: the hyperbolic sine, cosine and tangent.
pub(crate) fn ks_hyperbolic(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let name = match variant {
        0 => "Sinh",
        1 => "Cosh",
        _ => "Tanh",
    };
    let number = number_argument(values, 0, line, name)?;
    let result = match variant {
        0 => crate::runtime::sinh(number),
        1 => crate::runtime::cosh(number),
        _ => crate::runtime::tanh(number),
    };
    Ok(Value::Float(result))
}

/// `RandomSeed(Seed)`: reinitialize the random number generator with the
/// seed the script named, and answer nothing.
pub(crate) fn ks_random_seed(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let seed = number_argument(values, 0, line, "RandomSeed")?;
    rt.seed_the_random(seed as i64);
    Ok(Value::Text("".into()))
}

/// `ReplaceLineEndings(Str, EndOfLine?)`: make every line ending of the
/// text the one the caller names.
///
/// The endings are the seven the documentation of KeySharp lists: the two
/// of Windows, the two of the classic Mac and the Unix, the form feed, the
/// next line of Unicode, and the two separators of Unicode.
pub(crate) fn ks_replace_line_endings(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let _ = line;
    let text = text_of(_rt, values, 0);
    let ending = if values.len() > 1 {
        text_of(_rt, values, 1)
    } else {
        "\n".to_string()
    };
    let mut out = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let is_ending = match character {
            '\r' => {
                // The two of Windows go together, and the pair is one
                // ending and not two.
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                true
            }
            '\n' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}' => true,
            _ => false,
        };
        if is_ending {
            out.push_str(&ending);
        } else {
            out.push(character);
        }
    }
    Ok(Value::Text(out.into()))
}

/// `FileFullPath(Filename)`: the full path to the file.
pub(crate) fn ks_file_full_path(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = text_of(rt, values, 0);
    rt.desktop()
        .full_path(&path)
        .map(Value::text)
        .map_err(|reason| desktop_failure(reason, line))
}

/// `FileCreateTemp()`: make an empty temporary file, and answer where it
/// is.
pub(crate) fn ks_file_create_temp(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    rt.desktop()
        .create_temp_file()
        .map(Value::text)
        .map_err(|reason| desktop_failure(reason, line))
}

/// `OutputDebugLine(Text)`: the same as `OutputDebug`, with the line break
/// at the end.
pub(crate) fn ks_output_debug_line(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = values
        .first()
        .map(|value| value.to_text_in(rt))
        .unwrap_or_default();
    rt.desktop()
        .output_debug(&(text + "\n"))
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `Collect()`: ask for the memory of the unreachable objects to be
/// reclaimed.
///
/// The objects of this runtime are reclaimed the moment the last reference
/// to them goes away, so there is nothing to ask for: the answer is the
/// empty text, the way an answer of no value is.
pub(crate) fn ks_collect(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text("".into()))
}

/// The row of a built-in of the dialect: the table of the v2.0.19 first,
/// and the rows the dialect adds after it.
pub(crate) fn the_builtin_in_the_dialect(
    dialect: &dyn crate::dialect::Dialect,
    wanted: &str,
) -> Option<&'static Builtin> {
    // The v2.1 answers `Type()` with "unset" (alpha.22), and the arity of
    // the table of the v2 stays the one of the binary: the row of the v2.1
    // is asked first for this name alone.
    if wanted == "type" && dialect.a_type_may_be_called_without_a_parameter()
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted) {
            return Some(builtin);
        }
    // The v2.1 keeps the arity of the two searches of the v2: measured on
    // the binary of v2.1-alpha.39, the `ImageSearch` and the `PixelSearch`
    // of five and of six arguments are refused at the load with "Too few
    // parameters passed to function.", and the `ImageSearch` of eight with
    // "Too many parameters passed to function.", so the X and Y outputs may
    // not be left out.
    if (dialect.the_struct_keyword_is_known() || dialect.is_keysharp())
        && matches!(
            wanted,
            "filecreateshortcut"
                | "trayseticon"
                | "controlgetpos"
                | "controlmove"
                | "listviewgetcontent"
                | "menuselect"
                | "mouseclickdrag"
        )
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted) {
            return Some(builtin);
        }
    // The v2.1 `HotIf` carries optional 0..1 args in `V2_1_BUILTINS`.
    if wanted == "hotif"
        && dialect.the_struct_keyword_is_known()
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted)
    {
        return Some(builtin);
    }
    // The v2.1 gives `Edit` an optional file name: with one argument the
    // row of the v2 would be too small for the load check.
    if wanted == "edit" && dialect.the_struct_keyword_is_known()
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted) {
            return Some(builtin);
        }
    // The v2.1 may take a callback as the replacement of a `RegExReplace`.
    // Its row keeps the arity of the v2 and the handler chooses by value.
    if dialect.the_struct_keyword_is_known() && wanted == "regexreplace"
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted) {
            return Some(builtin);
        }
    // The v2.1 may take an array of types as the third argument of
    // `CallbackCreate`; its row keeps the arity of the v2.
    if dialect.the_struct_keyword_is_known() && wanted == "callbackcreate"
        && let Some(builtin) = dialect.the_builtin_of_the_extension(wanted) {
            return Some(builtin);
        }
    dialect
        .builtins()
        .iter()
        .find(|builtin| builtin.name.to_lowercase() == wanted)
        .or_else(|| dialect.the_builtin_of_the_extension(wanted))
}

/// `Throw(Value)`: throw the value, the way the `throw` statement does.
///
/// The documentation of KeySharp: the value is thrown, and the catch
/// that takes it holds it. The value waits for the caller of the
/// built-in, and the built-in fails the statement with it.
pub(crate) fn ks_throw(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Unset);
    rt.throw_the_value(value);
    Err(RuntimeError {
        message: "the value was thrown".to_string(),
        line,
    })
}

/// `Await(Task)`: wait for the task, pumping the events of the script,
/// and answer its result -- or throw its failure as a catchable Error.
///
/// The `Await` of KeySharp v0.0.0.19: the waiting form of a `Task`, the
/// one that observes the failure. The `Wait` of the task itself answers
/// whether it settled and does not throw.
pub(crate) fn ks_await(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Unset);
    let Some(id) = crate::classes::task::the_id_of(&value) else {
        return Err(RuntimeError {
            message: format!(
                "Expected a Task but got a {}.",
                value.type_name().name()
            ),
            line,
        });
    };
    rt.wait_script_task(id, -1, line)
        .map_err(|failure| RuntimeError {
            message: crate::runtime::the_message_of(&failure),
            line,
        })?;
    let (status, result, error) = rt
        .the_script_task_state(id)
        .unwrap_or((2, Value::Unset, String::new()));
    if status == 1 {
        return Ok(result);
    }
    let message = if status == 0 {
        "The task did not settle within the budget of the run.".to_string()
    } else {
        error
    };
    let class = crate::classes::error::the_class_of(&message);
    let failure = crate::classes::error::error_value_of(
        class,
        &message,
        "",
        "",
        line,
        &rt.the_own_script_path(),
        "",
        None,
    );
    rt.throw_the_value(failure);
    Err(RuntimeError {
        message: "the task failed".to_string(),
        line,
    })
}

/// `DefineProp(Target, Name, Descriptor)`: define a property of an object.
///
/// The method of the same name is the one of the v2 and is carried in every
/// dialect; the function form is added by the v2.1 (alpha.22). The
/// descriptor is the same one the method takes, and the `Enumerable`
/// member of it hides the property from `Props` in the v2.1.
pub(crate) fn v21_define_prop(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(target) = values.first() else {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line,
        });
    };
    let Value::Object(object) = target else {
        let kind = rt.the_type_of(target);
        return Err(RuntimeError {
            message: format!("Parameter #1 of DefineProp requires an Object, but received a {kind}."),
            line,
        });
    };
    let name = values.get(1).map(|value| value.to_text_in(rt)).unwrap_or_default();
    if name.is_empty() {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".into(),
            line,
        });
    }
    let descriptor = match rt.the_descriptor(values.get(2), line) {
        Ok(descriptor) => descriptor,
        Err(RuntimeFailure::Error(error)) | Err(RuntimeFailure::Detailed(error, _)) => {
            return Err(error)
        }
        Err(_) => {
            return Err(RuntimeError {
                message: "Parameter #2 of Object.Prototype.DefineProp is invalid.".into(),
                line,
            })
        }
    };
    let enumerable = match values.get(2) {
        Some(Value::Object(given)) => given
            .borrow()
            .value_of("enumerable")
            .map(|value| rt.the_value_is_true(&value))
            .unwrap_or(true),
        _ => true,
    };
    // A typed descriptor on the prototype of a struct class makes a field
    // of the struct, with the pack of the descriptor as its alignment.
    rt.define_a_typed_field(target, &name, &descriptor);
    put_with(
        &mut object.borrow_mut().properties,
        &name,
        descriptor,
        enumerable,
    );
    Ok(target.clone())
}

/// `Props(Value)`: the properties of a value, as an iterator.
///
/// The documentation of KeySharp: the iterator gives the name of a
/// property, and the value of a property that is a descriptor is the
/// value of the property itself. A value that is not an object has no
/// properties of its own, and the tree refuses it with the kind of it,
/// the way KeySharp refuses it.
pub(crate) fn ks_props(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = values.first().cloned().unwrap_or(Value::Unset);
    let Some(pairs) = rt.the_properties_of_a_value(&value, line) else {
        let kind = rt.the_type_of(&value);
        return Err(RuntimeError {
            message: format!("Parameter #1 of Props requires an Object, but received a {kind}."),
            line,
        });
    };
    Ok(crate::classes::enumerator::make(
        pairs,
        crate::classes::enumerator::Alone::TheKey,
    ))
}

/// `IsComponentAvailable(Capability)`: whether the unit of the dialect is
/// there.
///
/// The documentation of KeySharp: the unit is the `parser` or the
/// `compiler` of the first party, and the aliases `parsing` and
/// `compilation` are accepted. This tree has the parser -- it reads the
/// scripts -- and it has no compiler: it runs what it reads, and it never
/// turns a script into another language. A name that is not one of them
/// is refused, the way KeySharp refuses it.
pub(crate) fn ks_is_component_available(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = text_of(_rt, values, 0).to_lowercase();
    let answer = match name.as_str() {
        "parser" | "parsing" => 1,
        "compiler" | "compilation" => 0,
        _ => {
            return Err(RuntimeError {
                message: format!("Unknown capability \"{name}\"."),
                line,
            });
        }
    };
    Ok(Value::Int(answer))
}

/// `ValidateScript(Code)`: check a script without running it.
///
/// The documentation of KeySharp: the code is the path of a script file
/// when a file of that name is there, and the source of a script
/// otherwise; the answer is an object with `IsValid`, `Errors` and
/// `Warnings`, and the errors carry the file, the line and the column.
///
/// The tree has a parser, and it reads the script with the parser of the
/// dialect that runs: the script is checked, and it is not run.
pub(crate) fn ks_validate_script(
    rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let code = text_of(rt, values, 0);
    // A file of that name, when the machine has one, and the source
    // otherwise.
    let (source, file) = match rt.desktop().read_file(&code) {
        Ok(lines) => (lines.join("\n"), Some(code.clone())),
        Err(_) => (code.clone(), None),
    };
    let parsed = crate::parser::parse_with(&source, rt.dialect());
    let mut errors: Vec<Value> = Vec::new();
    let valid = match parsed {
        Ok(_) => 1,
        Err(failure) => {
            let place = match &file {
                Some(file) => format!("{file}:{}:{}", failure.line, failure.column),
                None => format!("{}:{}", failure.line, failure.column),
            };
            errors.push(Value::Text((format!("{place}: {}", failure.message)).into()));
            0
        }
    };
    let object = crate::classes::object("object");
    let Value::Object(object) = object else {
        return Err(RuntimeError {
            message: "this runtime cannot make an object".to_string(),
            line: _line,
        });
    };
    object.borrow_mut().put("IsValid", Value::Int(valid));
    object.borrow_mut().put(
        "Errors",
        crate::classes::array::construct(&errors, rt, _line).map_err(|failure| RuntimeError {
            message: crate::runtime::the_message_of(&failure),
            line: _line,
        })?,
    );
    object.borrow_mut().put(
        "Warnings",
        crate::classes::array::construct(&[], rt, _line).map_err(|failure| RuntimeError {
            message: crate::runtime::the_message_of(&failure),
            line: _line,
        })?,
    );
    Ok(Value::Object(object))
}

/// `GetKeyInfo`: what the tree knows of a key.
///
/// The answer is an object with the virtual key, the scan code, the name,
/// the modifiers and the prefix of the key -- and the number zero when the
/// name does not resolve, the way KeySharp answers it. The resolution is
/// the one of `GetKeyName`, `GetKeyVK` and `GetKeySC`, so the four agree:
/// the name is the name v2 gives the key, the virtual key is the one of
/// Windows and the scan code is the one of the Linux input event.
///
/// The modifier symbols at the front of the name go into the modifiers
/// and the prefix, the way KeySharp reads them. The layout parameter is
/// refused with the reason: the tree has one keyboard layout, and a
/// parameter it cannot honour is never ignored.
pub(crate) fn ks_get_key_info(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let text = match values.first() {
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    let (prefix, modifiers, rest) = crate::keys::the_modifier_prefix_of(&text);
    let mut vk = crate::settings::key_code(rest);
    let mut sc = crate::settings::key_event(rest) as u32;
    let name = crate::settings::key_name(rest);
    // KeySharp answers the number zero when the name does not resolve, and
    // a key with no code and no name is not a key.
    if (vk == 0 && sc == 0) || name.is_empty() {
        return Ok(Value::Int(0));
    }
    // The layout parameter: the key is resolved in the layout that is
    // named. The virtual key of a character and the scan code of the key
    // are the ones of that layout.
    if let Some(layout_value) = values.get(1)
        && !matches!(layout_value, Value::Unset) {
            let layout = layout_value.to_text_in(rt);
            let (the_vk, the_sc) = rt
                .desktop()
                .key_in_layout(vk, rest, &layout)
                .map_err(|reason| RuntimeError {
                    message: reason,
                    line,
                })?;
            vk = the_vk;
            sc = the_sc;
        }
    Ok(crate::classes::keyinfo::the_key_info(
        vk, sc, &name, modifiers, &prefix,
    ))
}
/// `ObjGetDataPtr`: the address of the structured data of an object.
///
/// The instance that `ObjCreateWithDataPtr` or `Struct.At` made carries
/// the address it borrows, and the answer is it. Any other object is
/// answered the way KeySharp answers it -- "Operation failed." -- and a
/// value that is not an object is refused with the reason.
pub(crate) fn ks_obj_get_data_ptr(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value,
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjGetDataPtr", TypeName::Object, value),
            line,
        });
    };
    match object
        .borrow()
        .value_of(crate::classes::typed::THE_DATA_POINTER)
    {
        Some(address) => Ok(address),
        None => Err(RuntimeError {
            message: "Operation failed.".to_string(),
            line,
        }),
    }
}

/// `ObjGetDataPtr` of the v2.1: the address an object borrows, or unset.
///
/// The ks dialect answers an object with no borrowed address with
/// "Operation failed."; the v2.1 answers it with the absent value
/// (`source/script_object_bif.cpp`, `ObjGetDataPtr` calls `aPtr.Unset()`).
pub(crate) fn v21_obj_get_data_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value,
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjGetDataPtr", TypeName::Object, value),
            line,
        });
    };
    Ok(object
        .borrow()
        .value_of(crate::classes::typed::THE_DATA_POINTER)
        .or_else(|| rt.struct_data_ptr(value, line).map(Value::Int))
        .unwrap_or(Value::Unset))
}

/// `ObjCreateWithDataPtr` of the v2.1: the view of a struct class at an
/// address. The class is a struct class of the run, and the address is the
/// number the script gives.
pub(crate) fn v21_obj_create_with_data_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let invalid = || RuntimeError {
        message: "Invalid class.".to_string(),
        line,
    };
    let name = match values.first() {
        Some(Value::Object(object)) => match object.borrow().value_of(crate::runtime::CLASS_NAME) {
            Some(Value::Text(name)) => name.to_lowercase(),
            _ => return Err(invalid()),
        },
        _ => return Err(invalid()),
    };
    let _ = rt.resolve_struct_field_types(&name, line);
    if !crate::structs::is_a_struct_class_name(&name)
        && !rt
            .the_struct_layout(&name)
            .is_some()
    {
        return Err(invalid());
    }
    let address = match values.get(1).and_then(|value| value.to_number()) {
        Some(number) => number as i64,
        None => {
            let second = values.get(1).unwrap_or(&Value::Unset);
            return Err(RuntimeError {
                message: crate::runtime::requires(
                    2,
                    "ObjCreateWithDataPtr",
                    TypeName::Number,
                    second,
                ),
                line,
            });
        }
    };
    if let Ok(view) = rt.the_struct_at(&name, address, line) {
        if let Value::Object(cell) = &view {
            crate::runtime::put(
                &mut cell.borrow_mut().properties,
                crate::classes::typed::THE_DATA_POINTER,
                Value::Int(address),
            );
        }
        return Ok(view);
    }
    Ok(rt.the_struct_view_at_address(&name, address))
}

/// `ObjGetDataSize`: the size of the structured data of an object.
///
/// The instance of a typed class answers the size of its field, and any
/// other object answers zero -- the answer of KeySharp for an object
/// that is not a struct.
pub(crate) fn ks_obj_get_data_size(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value,
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjGetDataSize", TypeName::Object, value),
            line,
        });
    };
    let class = object.borrow().class.clone();
    let size = match crate::classes::typed::the_class_of(&class) {
        Some((_, size, _)) => size,
        None => 0,
    };
    Ok(Value::Int(size))
}

/// `ObjSetDataPtr`: the address an instance borrows, set.
///
/// An object that borrows no address is refused with the answer of
/// KeySharp: "Operation failed.".
pub(crate) fn ks_obj_set_data_ptr(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = match values.first() {
        Some(value) => value,
        None => {
            return Err(RuntimeError {
                message: "Too few parameters passed to function.".to_string(),
                line,
            });
        }
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjSetDataPtr", TypeName::Object, value),
            line,
        });
    };
    let address = match values.get(1).and_then(|value| value.to_number()) {
        Some(number) => number as i64,
        None => {
            let second = values.get(1).unwrap_or(&Value::Unset);
            return Err(RuntimeError {
                message: crate::runtime::requires(2, "ObjSetDataPtr", TypeName::Number, second),
                line,
            });
        }
    };
    let borrows = object
        .borrow()
        .value_of(crate::classes::typed::THE_DATA_POINTER)
        .is_some();
    if !borrows {
        return Err(RuntimeError {
            message: "Operation failed.".to_string(),
            line,
        });
    }
    object
        .borrow_mut()
        .put(crate::classes::typed::THE_DATA_POINTER, Value::Int(address));
    Ok(Value::Text("".into()))
}

/// The X and Y output parameters of `ImageSearch` and `PixelSearch` may be
/// omitted in the v2.1: the coordinates are still searched, and the place
/// where they would be written is the empty reference.
pub(crate) fn v21_search_without_outputs(values: &[Value]) -> Vec<Value> {
    if values.len() >= 7 {
        return values.to_vec();
    }
    let empty = Value::Reference(Box::new(Reference {
        name: String::new(),
        scope: Scope::Global,
        alias: true,
        owner: None,
        scope_cell: None,
        prop_ref: None,
    }));
    let mut padded = Vec::with_capacity(values.len() + 2);
    padded.push(empty.clone());
    padded.push(empty);
    padded.extend_from_slice(values);
    padded
}

pub(crate) fn v21_image_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let padded = v21_search_without_outputs(values);
    image_search(rt, &padded, line, variant)
}

pub(crate) fn v21_pixel_search(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let padded = v21_search_without_outputs(values);
    pixel_search(rt, &padded, line, variant)
}

/// The size of the structured data of an object of the v2.1: the layout
/// of a struct instance, and nought for an object that borrows no struct.
pub(crate) fn v21_obj_get_data_size(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        });
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjGetDataSize", TypeName::Object, value),
            line,
        });
    };
    // Measured on v2.1-alpha.40: a `Class` object (`Pair`, `Int32`, `Struct`)
    // has no structured data (`0`), whereas a struct's `Prototype` (`Pair.Prototype`,
    // `Int32.Prototype`) and instances (`Pair()`, `Int32(5)`) report the layout size.
    if rt.class_name_of(value).is_some() {
        return Ok(Value::Int(0));
    }
    if let Some(proto_class) = rt.the_class_of_the_prototype(value) {
        if proto_class.eq_ignore_ascii_case("struct") {
            return Ok(Value::Int(0));
        }
        let _ = rt.resolve_struct_field_types(&proto_class, line);
        return Ok(Value::Int(
            rt.the_struct_layout(&proto_class)
                .map(|layout| layout.size as i64)
                .unwrap_or(0),
        ));
    }
    let (class, array_size) = {
        let borrowed = object.borrow();
        let arr_sz = if borrowed.class == "structarray" {
            let stride = borrowed
                .value_of("array stride")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0) as i64;
            let count = borrowed
                .value_of("array count")
                .and_then(|v| v.to_number())
                .unwrap_or(0.0) as i64;
            Some(stride * count)
        } else {
            None
        };
        (borrowed.class.clone(), arr_sz)
    };
    if let Some(size) = array_size {
        return Ok(Value::Int(size));
    }
    let _ = rt.resolve_struct_field_types(&class, line);
    Ok(Value::Int(
        rt.the_struct_layout(&class)
            .map(|layout| layout.size as i64)
            .unwrap_or(0),
    ))
}

/// Set the address a struct instance of the v2.1 borrows, the way the
/// v2.1 `ObjSetDataPtr` writes into the data suffix of the object.
pub(crate) fn v21_obj_set_data_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Some(value) = values.first() else {
        return Err(RuntimeError {
            message: "Too few parameters passed to function.".to_string(),
            line,
        });
    };
    let Value::Object(object) = value else {
        return Err(RuntimeError {
            message: crate::runtime::requires(1, "ObjSetDataPtr", TypeName::Object, value),
            line,
        });
    };
    let Some(address) = values.get(1).and_then(|value| value.to_number()) else {
        let second = values.get(1).unwrap_or(&Value::Unset);
        return Err(RuntimeError {
            message: crate::runtime::requires(2, "ObjSetDataPtr", TypeName::Number, second),
            line,
        });
    };
    let class = object.borrow().class.clone();
    let Ok(view) = rt.the_struct_at(&class, address as i64, line) else {
        return Err(RuntimeError {
            message: "Operation failed.".to_string(),
            line,
        });
    };
    if let (Value::Object(into), Value::Object(from)) = (value, &view) {
        let from = from.borrow();
        let mut into = into.borrow_mut();
        if let Some(owner) = from.value_of("struct owner") {
            crate::runtime::put(&mut into.properties, "struct owner", owner);
        }
        if let Some(at) = from.value_of("struct offset") {
            crate::runtime::put(&mut into.properties, "struct offset", at);
        }
    }
    Ok(value.clone())
}

/// `ObjCreateWithDataPtr`: the instance of a class that borrows an
/// address.
///
/// The class is the value of a typed class, and anything else is refused
/// with the message of KeySharp: "Invalid class.". The address below
/// 65536 that is not the null one is refused with the parameter message
/// of KeySharp, and a typed number -- whose field would live in the
/// memory -- is refused with the reason: the tree has no memory to read
/// a field from.
pub(crate) fn ks_obj_create_with_data_ptr(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let invalid = || RuntimeError {
        message: "Invalid class.".to_string(),
        line,
    };
    let name = match values.first() {
        Some(Value::Object(object)) => match object.borrow().value_of(crate::runtime::CLASS_NAME) {
            Some(Value::Text(name)) => name,
            _ => return Err(invalid()),
        },
        _ => return Err(invalid()),
    };
    let class = match crate::classes::typed::the_class_of(&name) {
        Some((_, _, _)) => name.to_lowercase(),
        None => return Err(invalid()),
    };
    let address = match values.get(1).and_then(|value| value.to_number()) {
        Some(number) => number as i64,
        None => {
            let second = values.get(1).unwrap_or(&Value::Unset);
            return Err(RuntimeError {
                message: crate::runtime::requires(
                    2,
                    "ObjCreateWithDataPtr",
                    TypeName::Number,
                    second,
                ),
                line,
            });
        }
    };
    match crate::classes::typed::the_view_at(&class, address, "ObjCreateWithDataPtr", 2, line) {
        Some(Ok(value)) => {
            let _ = rt;
            Ok(value)
        }
        Some(Err(error)) => Err(error),
        None => Err(invalid()),
    }
}

/// `ShowDebug`: the debug tab of the main window.
///
/// The runner of this tree has no main window, and the ShowDebug of
/// KeySharp does nothing when the script has none -- the call of it is
/// the null-conditional in its source. The answer is the empty text,
/// the answer of a headless run of KeySharp: the tree has no debug tab,
/// and it says nothing that is false about one.
pub(crate) fn ks_show_debug(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text("".into()))
}

/// `ClearDebug`: empties the debug tab of the main window.
///
/// The runner of this tree has no main window and no debug tab, the way
/// the headless run of KeySharp has none: the `DebugOutput.Clear` of its
/// source empties a buffer no script of this tree can read. The call is
/// carried and answers the empty text, the answer of a headless run; text
/// already sent to a debugger is unaffected, and this tree sends none.
///
/// Measured on the source of KeySharp v0.0.0.19
/// (`Keysharp.Core/Builtins/KeysharpEnhancements.cs`, `ClearDebug`).
pub(crate) fn ks_clear_debug(
    _rt: &mut Runtime<'_>,
    _values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text("".into()))
}

/// The pieces of a command line: the blanks separate, and the double
/// quotes group, the way KeySharp splits the options of `RunScript`.
pub(super) fn the_pieces_of_a_command_line(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut has = false;
    for character in text.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            other => {
                if other.is_whitespace() && !quoted {
                    if has {
                        pieces.push(current.clone());
                        current.clear();
                        has = false;
                    }
                    continue;
                }
                current.push(other);
                has = true;
            }
        }
    }
    if has {
        pieces.push(current);
    }
    pieces
}

/// `Mail`: send a mail through an SMTP server.
///
/// The recipients are one text or an array of them, and the options are
/// a Map with `host` and `from` required -- SMTP has no default for
/// either -- and `cc`, `bcc`, `replyto`, `attachments` and `headers`
/// optional. An unknown key is refused with the message of KeySharp that
/// lists the accepted ones, and the port rides on the host after the
/// rightmost colon that is not inside a bracketed IPv6 literal.
///
/// The validation is the dialect's and runs on every machine; the
/// sending is the machine's, and a desktop that cannot send says so --
/// a mail that was not sent is never reported as sent.
pub(crate) fn ks_mail(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let failure = |message: String| RuntimeError { message, line };
    // The recipients: one text or an array of them, none of them empty.
    let mut to: Vec<String> = Vec::new();
    let first = values.first().unwrap_or(&Value::Unset);
    match first {
        Value::Text(text) => {
            if !text.is_empty() {
                to.push(text.to_string());
            }
        }
        // The array of the script is an object of the class, and the
        // module that owns it is the one that hands over the items: the
        // built-in may not reach into the state of the array.
        Value::Object(object) if object.borrow().class == "array" => {
            for (index, item) in crate::classes::array::the_items(first).iter().enumerate() {
                match item {
                    Value::Text(text) if !text.is_empty() => to.push(text.to_string()),
                    Value::Text(_) => {
                        return Err(failure(format!("Recipient {} is empty.", index + 1)));
                    }
                    other => {
                        return Err(failure(format!(
                            "Recipient {} is {}; every recipient must be a String.",
                            index + 1,
                            other.the_kind()
                        )));
                    }
                }
            }
        }
        other => return Err(failure(expected_type(TypeName::String, other.type_name()))),
    }
    if to.is_empty() {
        return Err(failure("At least one recipient is required.".to_string()));
    }
    let subject = text_of(rt, values, 1);
    let body = text_of(rt, values, 2);

    let mut host: Option<String> = None;
    let mut port: u16 = 25;
    let mut from: Option<String> = None;
    let mut reply_to: Option<String> = None;
    let mut cc: Vec<String> = Vec::new();
    let mut bcc: Vec<String> = Vec::new();
    let mut attachments: Vec<String> = Vec::new();
    let mut headers: Vec<(String, String)> = Vec::new();

    if let Some(value) = values.get(3)
        && !matches!(value, Value::Unset) {
            let pairs = match crate::classes::map::the_pairs(value) {
                Some(pairs) => pairs,
                None => return Err(failure("The options of Mail must be a Map.".to_string())),
            };
            for (key, val) in pairs {
                let item = key.to_text_in(rt);
                if item.is_empty() {
                    continue;
                }
                match item.to_lowercase().as_str() {
                    "host" => {
                        let Value::Text(text) = val else {
                            return Err(failure(format!(
                                "The \"{item}\" option must be a String."
                            )));
                        };
                        // The rightmost colon only, and never one inside a
                        // bracketed IPv6 literal.
                        let mut named = text.to_string();
                        if let Some(colon) = text.rfind(':')
                            && text.rfind(']').is_none_or(|bracket| bracket < colon) {
                                let (left, right) = text.split_at(colon + 1);
                                let number = right.trim().parse::<i64>();
                                match number {
                                    Ok(number) if (1..=65535).contains(&number) => {
                                        port = number as u16;
                                        named = left[..left.len() - 1].to_string();
                                    }
                                    _ => {
                                        return Err(failure(format!(
                                            "\"{right}\" is not a port between 1 and 65535."
                                        )));
                                    }
                                }
                            }
                        if named.is_empty() {
                            return Err(failure(format!("The \"{item}\" option names no server.")));
                        }
                        host = Some(named);
                    }
                    "from" | "replyto" => {
                        let Value::Text(text) = val else {
                            return Err(failure(format!(
                                "The \"{item}\" option must be a String."
                            )));
                        };
                        if item.eq_ignore_ascii_case("from") {
                            from = Some(text.to_string());
                        } else {
                            reply_to = Some(text.to_string());
                        }
                    }
                    "cc" | "bcc" | "attachments" => {
                        let wanted = item.to_lowercase();
                        let list = match &val {
                            Value::Text(text) => vec![text.to_string()],
                            Value::Object(inner) if inner.borrow().class == "array" => {
                                let mut out: Vec<String> = Vec::new();
                                for entry in crate::classes::array::the_items(&val) {
                                    let Value::Text(text) = entry else {
                                        return Err(failure(format!(
                                            "The \"{item}\" option must be a String or an Array of them."
                                        )));
                                    };
                                    out.push(text.to_string());
                                }
                                out
                            }
                            _ => {
                                return Err(failure(format!(
                                    "The \"{item}\" option must be a String or an Array of them."
                                )));
                            }
                        };
                        match wanted.as_str() {
                            "cc" => cc = list,
                            "bcc" => bcc = list,
                            _ => attachments = list,
                        }
                    }
                    "headers" => {
                        let pairs = match crate::classes::map::the_pairs(&val) {
                            Some(pairs) => pairs,
                            None => return Err(failure(
                                "The \"headers\" option must be a Map of header names and values."
                                    .to_string(),
                            )),
                        };
                        for (name, value) in pairs {
                            let name = name.to_text_in(rt);
                            if name.is_empty() {
                                continue;
                            }
                            headers.push((name, value.to_text_in(rt)));
                        }
                    }
                    _ => {
                        return Err(failure(format!(
                            "Unknown option \"{item}\". Accepted keys are host, from, cc, bcc, replyto, attachments and headers."
                        )));
                    }
                }
            }
        }

    let Some(host) = host else {
        return Err(failure(
            "The \"host\" option is required: there is no default SMTP server.".to_string(),
        ));
    };
    let Some(from) = from else {
        return Err(failure(
            "The \"from\" option is required: SMTP has no sender to fall back on.".to_string(),
        ));
    };

    let message = crate::desktop::MailMessage {
        to,
        cc,
        bcc,
        subject,
        body,
        from,
        reply_to,
        attachments,
        headers,
        host,
        port,
    };
    rt.desktop()
        .send_mail(&message)
        .map_err(|reason| desktop_failure(reason, line))?;
    Ok(Value::Text("".into()))
}

/// `RunScript`: run a script in a process of its own.
///
/// The code is the path of a file when the machine has one and the
/// source otherwise, the way CompileScript reads it, and the compile of
/// the tree is the parser of the dialect that runs: a script that does
/// not parse is never launched. The program -- the runner of this run by
/// default -- is started with the script on its standard input, and the
/// answer is the ScriptProcess of the pid.
///
/// The `name` parameter names the generated program of KeySharp, and the
/// tree generates no program of its own: the parameter is refused with
/// the reason. The callback of an asynchronous run is refused too: the
/// tree does not watch a process it does not wait for, and a callback
/// that is never called is a lie. With no asynchronous flag the run is
/// waited for, and the callback is called with the process before the
/// answer.
pub(crate) fn ks_run_script(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let failure = |message: String| RuntimeError { message, line };
    let code = text_of(rt, values, 0);
    // A file of that name, when the machine has one, and the source
    // otherwise -- the reading of CompileScript.
    let source = match rt.desktop().read_file(&code) {
        Ok(lines) => lines.join("\n"),
        Err(_) => code.clone(),
    };
    // The compile of the tree is the parser of the dialect: KeySharp
    // throws a compilation as an Error, and a script that does not parse
    // is never launched.
    if let Err(failure_of_the_parse) = crate::parser::parse_with(&source, rt.dialect()) {
        return Err(failure(format!(
            "the script does not compile: {}:{}: {}",
            failure_of_the_parse.line, failure_of_the_parse.column, failure_of_the_parse.message
        )));
    }
    let asynchronous = values.get(1).map(|value| value.truthy()).unwrap_or(false);
    // The callback takes the process alone -- the `CheckedCallback(
    // callback, 1)` of KeySharp -- and the tree calls it by the name of
    // the function, the way the callbacks of the exit are called. A
    // function with no name to be called by is refused with the answer
    // of KeySharp.
    let callback_name: Option<String> = match values.get(2) {
        None => None,
        Some(Value::Unset) => None,
        Some(value) => match value {
            Value::Object(object) if object.borrow().class == "func" => {
                match object.borrow().value_of("name") {
                    Some(Value::Text(text)) if !text.is_empty() => Some(text.to_string()),
                    _ => return Err(failure("Invalid callback function.".to_string())),
                }
            }
            _ => {
                return Err(failure(format!(
                    "This value of type \"{}\" has no method named \"Call\".",
                    value.type_name().name()
                )));
            }
        },
    };
    // The name of the generated program of KeySharp has nothing to name
    // here: the tree launches the runner itself and compiles nothing.
    if let Some(value) = values.get(3)
        && !matches!(value, Value::Unset) && !value.to_text_in(rt).is_empty() {
            return Err(failure(
                "this tree generates no program of its own: the name parameter of RunScript has nothing to name".to_string(),
            ));
        }
    let executable = match values.get(4) {
        Some(value) if !matches!(value, Value::Unset) && !value.to_text_in(rt).is_empty() => {
            value.to_text_in(rt)
        }
        _ => rt
            .desktop()
            .executable()
            .map_err(|reason| desktop_failure(reason, line))?,
    };
    // The options: the arguments of the launched process. --define and
    // --include select what is compiled, and the tree compiles with its
    // parser alone: the two are refused with the reason.
    let mut arguments: Vec<String> = Vec::new();
    if let Some(value) = values.get(5)
        && !matches!(value, Value::Unset) {
            let pieces = match value {
                Value::Object(object) if object.borrow().class == "array" => {
                    crate::classes::array::the_items(value)
                        .iter()
                        .map(|item| item.to_text_in(rt))
                        .collect()
                }
                other => the_pieces_of_a_command_line(&other.to_text_in(rt)),
            };
            for piece in pieces {
                let lowered = piece.to_lowercase();
                if lowered.starts_with("--define") || lowered.starts_with("--include") {
                    return Err(failure(
                        "this tree compiles with its parser alone: --define and --include have no compilation to be applied to".to_string(),
                    ));
                }
                arguments.push(piece);
            }
        }
    if asynchronous && callback_name.is_some() {
        return Err(failure(
            "this tree does not watch a process it does not wait for: the callback of an asynchronous RunScript cannot be called".to_string(),
        ));
    }
    // The child of the runner of this tree speaks the dialect of this
    // run: the `Script` messaging of the ks dialect reaches a child that
    // listens, and a child listens when it speaks ks. A program the
    // script named itself is given no flag of this tree.
    if values.get(4).map(|value| value.to_text_in(rt).is_empty()).unwrap_or(true) {
        arguments.insert(
            0,
            format!("--dialect={}", rt.dialect().the_name_to_parse_again()),
        );
    }
    let pid = if asynchronous {
        rt.desktop()
            .launch_with_stdin(&executable, &arguments, &source, "")
            .map_err(|reason| desktop_failure(reason, line))? as i64
    } else {
        let (pid, _, _, _) = rt
            .desktop()
            .run_with_stdin(&executable, &arguments, &source, "")
            .map_err(|reason| desktop_failure(reason, line))?;
        pid as i64
    };
    let process = match crate::classes::scriptprocess::construct(
        "scriptprocess",
        &[Value::Int(pid)],
        rt,
        line,
    ) {
        Some(Ok(value)) => value,
        Some(Err(failure_of_the_object)) => {
            return Err(RuntimeError {
                message: crate::runtime::the_message_of(&failure_of_the_object),
                line,
            });
        }
        None => {
            return Err(failure(
                "the object of the process could not be made".to_string(),
            ));
        }
    };
    if let Some(name) = &callback_name {
        // The run was waited for: the process is over, and the callback
        // is called with it, the way KeySharp calls it after the exit.
        rt.call_named(
            name,
            core::slice::from_ref(&process),
            line,
            crate::runtime::Route::Written,
        )
        .map_err(|failure_of_the_call| RuntimeError {
            message: crate::runtime::the_message_of(&failure_of_the_call),
            line,
        })?;
    }
    Ok(process)
}

/// `GetKeyboardLayout`: the name of the keyboard layout of the machine.
///
/// The name is the one the platform gives it, and the empty text when the
/// platform has none to give -- the answer of KeySharp. A machine that
/// cannot say at all is refused with the reason.
pub(crate) fn ks_get_keyboard_layout(
    rt: &mut Runtime<'_>,
    _values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = rt
        .desktop()
        .keyboard_layout_name()
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text(name.into()))
}

/// `ClipCursor`: confine the pointer to a rectangle, or release it.
///
/// No argument releases the confinement and four arguments set it, the
/// way KeySharp does it; any other count is refused with its message.
/// The corners may come in any order: the rectangle is normalized here,
/// and the far edges are exclusive. A value that is not a number is
/// refused with the reason -- KeySharp answers its default object for
/// one, and a wrong value answered silently is the worst outcome.
pub(crate) fn ks_clip_cursor(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let rect = if values.is_empty() {
        None
    } else if values.len() == 4 && !values.iter().any(|value| matches!(value, Value::Unset)) {
        let mut numbers = [0i64; 4];
        for (index, slot) in numbers.iter_mut().enumerate() {
            match values[index].to_number() {
                Some(number) => *slot = number as i64,
                None => {
                    return Err(RuntimeError {
                        message: crate::runtime::requires(
                            index + 1,
                            "ClipCursor",
                            TypeName::Number,
                            &values[index],
                        ),
                        line,
                    });
                }
            }
        }
        let [x1, y1, x2, y2] = numbers;
        Some((x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)))
    } else {
        return Err(RuntimeError {
            message: "ClipCursor requires either zero or four coordinates.".to_string(),
            line,
        });
    };
    rt.desktop()
        .clip_cursor(rect)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Text("".into()))
}

/// `WinFromPoint`: the window at a point of the screen.
///
/// The point that is not given is the position of the pointer, the way
/// KeySharp reads it from GetCursorPos. The answer is the identity of the
/// window, and zero when no window is at the point. A machine that cannot
/// say which window is at a point is refused with the reason: zero means
/// "no window", and not "I do not know".
pub(crate) fn ks_win_from_point(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mut given: [Option<i64>; 2] = [None, None];
    for index in 0..values.len().min(2) {
        if matches!(values[index], Value::Unset) {
            continue;
        }
        match values[index].to_number() {
            Some(number) => given[index] = Some(number as i64),
            None => {
                return Err(RuntimeError {
                    message: crate::runtime::requires(
                        index + 1,
                        "WinFromPoint",
                        TypeName::Number,
                        &values[index],
                    ),
                    line,
                });
            }
        }
    }
    let (x, y) = match (given[0], given[1]) {
        (Some(x), Some(y)) => (x, y),
        _ => {
            let (px, py) = rt
                .desktop()
                .mouse_position()
                .map_err(|e| desktop_failure(e, line))?;
            (given[0].unwrap_or(px), given[1].unwrap_or(py))
        }
    };
    let answer = rt
        .desktop()
        .the_window_at(x, y)
        .map_err(|e| desktop_failure(e, line))?;
    Ok(Value::Int(answer.unwrap_or(0)))
}

/// `RequestCapabilities(Capabilities...)`: what the machine can do.
///
/// The documentation of KeySharp: the answer is an object with a property
/// for every capability -- `Granted`, `Denied`, `NotApplicable` or
/// `Unsupported` -- and an `IsGranted` that says whether every capability
/// that was asked for is granted.
///
/// The tree has no store of permissions: what it answers is what it can
/// do. The capability of the keyboard and of the pointer is the one of
/// the input, and the capability of the screen is the one of the capture:
/// both are there, and both are granted. The names that the tree does
/// not know are unsupported.
/// The names of the capabilities of the windows of a desktop.
///
/// They are the names of `WinGetCapability`, and they are the ones the
/// documentation of the tree carries.
pub(crate) const THE_WINDOW_CAPABILITIES: [&str; 8] = [
    "AlwaysOnTopGet",
    "AlwaysOnTopSet",
    "WindowEnabledGet",
    "ControlEnabledGet",
    "WindowList",
    "WindowActivate",
    "WindowMinimize",
    "WindowClose",
];

/// The window that a window function of the ks dialect asks about.
///
/// The window that is not there is refused with the reason of v2, and the
/// desktop that cannot list the windows is refused with its own.
pub(super) fn ks_the_window_of(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<crate::desktop::WindowInfo, RuntimeError> {
    let wanted = window_target(values)?;
    let windows = rt
        .desktop()
        .windows()
        .map_err(|e| desktop_failure(e, line))?;
    let windows = the_windows_of_the_listing(rt, &windows, &wanted);
    match the_window_in(rt, &windows, values.first())? {
        Some(window) => Ok(window),
        None => Err(no_window(line)),
    }
}

/// `WinGetAlwaysOnTop`: whether a window is above the others.
///
/// The machine that cannot say is refused with the reason: the tree does
/// not answer `0` for a state it does not know.
pub(crate) fn ks_win_get_always_on_top(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let window = ks_the_window_of(rt, values, line)?;
    let answer = rt
        .desktop()
        .always_on_top(&window)
        .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(true) => Ok(Value::Int(1)),
        Some(false) => Ok(Value::Int(0)),
        None => Err(RuntimeError {
            message: "the desktop of this run cannot say whether the window is above the others."
                .into(),
            line,
        }),
    }
}

/// `WinGetEnabled`: whether a window is enabled.
///
/// The machine that cannot say is refused with the reason.
pub(crate) fn ks_win_get_enabled(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let window = ks_the_window_of(rt, values, line)?;
    let answer = rt
        .desktop()
        .window_enabled(&window)
        .map_err(|e| desktop_failure(e, line))?;
    match answer {
        Some(true) => Ok(Value::Int(1)),
        Some(false) => Ok(Value::Int(0)),
        None => Err(RuntimeError {
            message: "the desktop of this run cannot say whether the window is enabled.".into(),
            line,
        }),
    }
}

/// `WinGetCapability`: whether this desktop has a capability.
///
/// The name that is not one of the capabilities of the tree is refused with
/// the reason.
/// `WinSetAlwaysOnTop`: put a window above the others, or take it from there.
///
/// The first parameter is the state, the way v2 writes it: `1` enables, `0`
/// disables, `-1` toggles, and the texts `Toggle`, `On` and `Off` are the
/// same three. The second is the title of the window, and the empty one
/// asks about the active window.
///
/// The machine that cannot say whether the window is above the others cannot
/// toggle it either, and the machine that cannot do the change says so: a
/// change that did not happen is never reported as a change that did.
pub(crate) fn win_set_always_on_top(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let asked = match values.first() {
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    // The state that is not given is the toggle, the way v1 wrote it.
    let wanted = match asked.trim().to_lowercase().as_str() {
        "1" | "on" | "true" => Some(true),
        "0" | "off" | "false" => Some(false),
        "-1" | "toggle" | "" => None,
        other => {
            return Err(RuntimeError {
                message: format!(
                    "the first parameter of WinSetAlwaysOnTop is not one of 1, 0, -1, Toggle, On or Off: {other}"
                ),
                line,
            });
        }
    };
    // The window is the second place: the state comes first, and the
    // target of the window comes after it.
    let target = crate::desktop::TheWindowWanted::of(values, 1);
    if target.title.is_empty() {
        return Err(RuntimeError {
            message: TARGET_WINDOW.into(),
            line,
        });
    }
    let windows = rt
        .desktop()
        .windows()
        .map_err(|e| desktop_failure(e, line))?;
    let found = the_windows_of_the_listing(rt, &windows, &target);
    let Some(window) = found.into_iter().next() else {
        return Err(no_window(line));
    };
    let on = match wanted {
        Some(on) => on,
        None => match rt
            .desktop()
            .always_on_top(&window)
            .map_err(|e| desktop_failure(e, line))?
        {
            Some(current) => !current,
            None => {
                return Err(RuntimeError {
                    message:
                        "the desktop of this run cannot say whether the window is above the others, so it cannot toggle it."
                            .into(),
                    line,
                })
            }
        },
    };
    rt.desktop()
        .set_always_on_top(&window, on)
        .map_err(|e| desktop_failure(e, line))?;
    // The answer of a command that answers nothing is the empty text.
    Ok(Value::Text("".into()))
}

pub(crate) fn ks_win_get_capability(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let asked = match values.first() {
        Some(value) => value.to_text_in(rt),
        None => String::new(),
    };
    if !THE_WINDOW_CAPABILITIES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(asked.trim()))
    {
        return Err(RuntimeError {
            message: format!(
                "WinGetCapability: {asked} is not one of the capabilities of the tree."
            ),
            line,
        });
    }
    let capabilities = rt.desktop().window_capabilities();
    let answer = capabilities
        .iter()
        .any(|name| name.eq_ignore_ascii_case(asked.trim()));
    Ok(Value::Int(if answer { 1 } else { 0 }))
}

pub(crate) fn ks_request_capabilities(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let mut asked: Vec<String> = Vec::new();
    for value in values {
        for part in value
            .to_text_in(rt)
            .split(|character: char| character == ',' || character.is_whitespace())
        {
            if !part.is_empty() {
                asked.push(part.to_lowercase());
            }
        }
    }
    if asked.is_empty() {
        asked.push("inputmonitoring".to_string());
        asked.push("screencapture".to_string());
    }
    let mut granted = true;
    let object = crate::classes::object("object");
    let Value::Object(object) = object else {
        return Err(RuntimeError {
            message: "this runtime cannot make an object".to_string(),
            line,
        });
    };
    for name in asked {
        let answer = match name.as_str() {
            "inputmonitoring" | "screencapture" => "Granted",
            _ => "Unsupported",
        };
        if answer != "Granted" {
            granted = false;
        }
        object
            .borrow_mut()
            .put(&name, Value::Text(answer.to_string().into()));
    }
    object
        .borrow_mut()
        .put("IsGranted", Value::Int(if granted { 1 } else { 0 }));
    let _ = rt;
    Ok(Value::Object(object))
}
