//! The module of the memory: the names of the AHK_H that load a module of a
//! PE into the memory of the machine and read what is inside it.
//!
//! The names are `MemoryLoadLibrary`, `MemoryGetProcAddress`,
//! `MemoryFreeLibrary`, `MemoryFindResource`, `MemorySizeofResource`,
//! `MemoryLoadResource` and `MemoryLoadString` under both gates, and
//! `ResourceLoadLibrary` under the h1 alone.
//!
//! **The semantics are the ones measured on the binaries of the fork** (the
//! v1-H 1.1.37.02 and the v2-H 2.0-beta.1), read through the MCP server of
//! the headless builds:
//!
//! * `MemoryLoadLibrary(File)` answers the handle of the module, and zero
//!   when the file is not there, when it is not a PE and when the name is
//!   the empty text. The answer of the v1-H is a number and the answer of
//!   the v2-H is a number too: the two forks agree on it.
//! * `MemoryGetProcAddress(Module, Name)` answers the address of the export,
//!   and zero when the module has no such export and when the module is not
//!   one of the machine. **The two forks do not agree on the ordinal**: the
//!   h1 reads a number as the ordinal of the export, and the h2 reads it as
//!   the name of it -- and there is no export with that name, so the answer
//!   is zero.
//! * `MemoryFreeLibrary(Module)` answers the empty text.
//! * `MemoryFindResource(Module, Name, Kind [, Language])` answers the handle
//!   of the resource, and the empty text when there is no such resource.
//! * `MemorySizeofResource(Module, Resource)` answers the size of the
//!   resource, and zero.
//! * `MemoryLoadResource(Module, Resource)` answers the address of the bytes
//!   of the resource, and zero.
//! * `MemoryLoadString(Module, Id [, Buffer, Length, Language])` answers the
//!   string, and the empty text when there is none. With a buffer it
//!   answers the number of the characters it copied into it.
//! * `ResourceLoadLibrary(Name)` (h1) answers the handle of the module of
//!   the resource of the script, and zero when there is no such resource.
//!
//! **What the fork does and this does not.** The fork reads the memory of
//! the machine at the address of the first parameter of the
//! `MemoryLoadLibrary`; this reads the memory of the script only, and
//! refuses an address that is not the tree's.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::desktop::{TheNameOfAResource, TheResourceOfAFile};
use crate::runtime::{Runtime, RuntimeError, Value};

/// The kind of the resource of a dll that is loaded from the resources of
/// the script: `RT_RCDATA`.
const THE_DATA_OF_THE_SCRIPT: u16 = 10;

/// The argument at the place, as the script gave it: the absent value when
/// the place is left out.
fn the_argument(values: &[Value], index: usize) -> Value {
    values.get(index).cloned().unwrap_or(Value::Unset)
}

/// The value of an argument. A reference is read as the value of the
/// variable it names.
fn the_value_at(rt: &mut Runtime<'_>, values: &[Value], index: usize) -> Value {
    let value = the_argument(values, index);
    match value {
        Value::Reference(reference) => rt.read_reference(&reference).unwrap_or(Value::Unset),
        other => other,
    }
}

/// The whole number of an argument, the way `TokenToInt64` of the fork reads
/// one: a text that is no number is zero, and nothing is raised.
fn the_number_of_the_fork(rt: &mut Runtime<'_>, values: &[Value], index: usize) -> i64 {
    match the_value_at(rt, values, index).to_number_strict() {
        Ok(number) => number as i64,
        Err(_) => 0,
    }
}

/// A failure with the reason and the line.
fn fail(reason: String, line: u32) -> RuntimeError {
    RuntimeError { message: reason, line }
}

/// The number of a value, when it is one.
///
/// The fork reads a parameter with `TokenIsPureNumeric`, and a number of
/// the v1 arrives as the text of it: under the h1 a text that holds a
/// number is a number, the way the fork reads the contents of a variable.
/// The tree cannot tell the literal `1` from the literal `"1"` under the
/// h1, and the fork tells them apart: the literal `"1"` is the name of a
/// resource there, and this reads it as the identifier of one.
fn the_number_of_a_value(value: &Value, under_the_v1: bool) -> Option<i64> {
    match value {
        Value::Int(number) => Some(*number),
        // `fract` is of the library of the machine, and this crate builds
        // without it: the whole part is taken from the maths of the tree.
        Value::Float(number) if crate::math::trunc(*number) == *number => Some(*number as i64),
        Value::Text(_) if under_the_v1 => match value.to_number_strict() {
            Ok(number) => Some(number as i64),
            Err(_) => None,
        },
        _ => None,
    }
}

/// The name of a resource, the way the fork reads it: a number is the
/// identifier of the resource and a text is its name.
///
/// `None` is a number that is no identifier: the fork would read it as the
/// address of a name, and this answers that there is no such resource.
fn the_name_of_a_resource(value: &Value, under_the_v1: bool) -> Option<TheNameOfAResource> {
    match the_number_of_a_value(value, under_the_v1) {
        Some(number) => u16::try_from(number).ok().map(TheNameOfAResource::Id),
        None => match value {
            Value::Text(text) => Some(TheNameOfAResource::Text(text.to_string())),
            _ => None,
        },
    }
}

/// The language of a resource, when the script named one.
fn the_language(values: &[Value], index: usize) -> Option<u16> {
    match the_argument(values, index) {
        Value::Unset => None,
        value => {
            let number = value.to_number_strict().unwrap_or(0.0);
            Some(number as u16)
        }
    }
}

/// `MemoryLoadLibrary(File [, Size, LoadLibrary, GetProcAddress, FreeLibrary])`.
///
/// The first parameter is the path of a file, or the address of the image in
/// the memory of the script. The answer is the handle of the module, and
/// zero when there is no module.
pub(crate) fn memory_load_library(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let first = the_value_at(rt, values, 0);
    let image = match first {
        // `TokenIsEmptyString(*aParam[0])`: the empty text is no file.
        Value::Unset => return Ok(Value::Int(0)),
        Value::Text(text) if text.is_empty() => return Ok(Value::Int(0)),
        Value::Text(text) => {
            // The file is read by the machine: a file that is not there is
            // no module, and the fork answers zero.
            match rt.desktop().read_the_bytes_of_a_file(&text) {
                Ok(bytes) => bytes,
                Err(_) => return Ok(Value::Int(0)),
            }
        }
        other => {
            // The address of the image, and the size of it. The fork reads
            // the memory of the machine at that address; this reads the
            // memory of the script, and refuses the rest.
            let address = match other.to_number_strict() {
                Ok(number) => number as i64,
                Err(_) => return Ok(Value::Int(0)),
            };
            let size = the_number_of_the_fork(rt, values, 1);
            if size <= 0 {
                return Ok(Value::Int(0));
            }
            let Some(memory) = rt.the_bytes_at_an_address(address) else {
                return Err(fail(
                    format!(
                        "MemoryLoadLibrary: the address {address} is not the memory of the script."
                    ),
                    line,
                ));
            };
            if (memory.len() as i64) < size {
                return Ok(Value::Int(0));
            }
            memory[..size as usize].to_vec()
        }
    };
    let handle = rt
        .desktop()
        .memory_load_library(&image)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(handle))
}

/// `MemoryGetProcAddress(Module, Name)`.
///
/// The name of the export is a text, or the ordinal of it under the h1: the
/// h2 reads a number as the name of the export, and no export has that name.
pub(crate) fn memory_get_proc_address(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    let second = the_value_at(rt, values, 1);
    let (name, ordinal) = if rt.dialect().is_the_v1() {
        // `TokenIsPureNumeric(*aParam[1]) == PURE_INTEGER`: the number is the
        // ordinal of the export, and an ordinal that is not of one to
        // sixty-five thousand and five hundred and thirty-five is no export.
        match the_number_of_a_value(&second, true) {
            Some(number) if number > 0 && number <= 0xffff => (String::new(), Some(number as u16)),
            Some(_) => (String::new(), None),
            None => (second.to_text(), None),
        }
    } else {
        // The h2 reads the number as the name of the export.
        (second.to_text(), None)
    };
    let address = rt
        .desktop()
        .memory_get_proc_address(module, &name, ordinal)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(address))
}

/// `MemoryFreeLibrary(Module)`.
///
/// The answer is the empty text, the way the fork answers it.
pub(crate) fn memory_free_library(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    rt.desktop()
        .memory_free_library(module)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Text(String::new().into()))
}

/// `MemoryFindResource(Module, Name, Kind [, Language])`.
///
/// The answer is the handle of the resource, and the empty text when there
/// is no such resource.
pub(crate) fn memory_find_resource(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    let under_the_v1 = rt.dialect().is_the_v1();
    let Some(name) = the_name_of_a_resource(&the_value_at(rt, values, 1), under_the_v1) else {
        return Ok(Value::Text(String::new().into()));
    };
    let Some(kind) = the_name_of_a_resource(&the_value_at(rt, values, 2), under_the_v1) else {
        return Ok(Value::Text(String::new().into()));
    };
    let language = the_language(values, 3);
    let handle = rt
        .desktop()
        .memory_find_resource(module, &name, &kind, language)
        .map_err(|reason| fail(reason, line))?;
    if handle == 0 {
        // The fork answers the empty text when the resource is not there.
        return Ok(Value::Text(String::new().into()));
    }
    Ok(Value::Int(handle))
}

/// `MemorySizeofResource(Module, Resource)`.
///
/// The answer is the size of the resource, and zero.
pub(crate) fn memory_size_of_resource(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    let resource = the_number_of_the_fork(rt, values, 1);
    let size = rt
        .desktop()
        .memory_size_of_resource(module, resource)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(size as i64))
}

/// `MemoryLoadResource(Module, Resource)`.
///
/// The answer is the address of the bytes of the resource, and zero.
pub(crate) fn memory_load_resource(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    let resource = the_number_of_the_fork(rt, values, 1);
    let address = rt
        .desktop()
        .memory_load_resource(module, resource)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(address))
}

/// `MemoryLoadString(Module, Id [, Buffer, Length, Language])`.
///
/// The answer is the string, and the empty text when there is none. With a
/// buffer the string goes into it, and the answer is the number of the
/// characters that were copied.
pub(crate) fn memory_load_string(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let module = the_number_of_the_fork(rt, values, 0);
    let id = the_number_of_the_fork(rt, values, 1) as u32;
    // The third parameter is the address of a buffer, and the language when
    // there are three parameters and the number is one of a language.
    let third = the_number_of_the_fork(rt, values, 2);
    let mut buffer = 0i64;
    let mut language = the_language(values, 4);
    if values.len() == 3 && (0..=0xffff).contains(&third) {
        language = Some(third as u16);
    } else {
        buffer = third;
    }
    let text = rt
        .desktop()
        .memory_load_string(module, id, language)
        .map_err(|reason| fail(reason, line))?;
    if buffer == 0 {
        return Ok(Value::Text(text.into()));
    }
    // The fork copies the string into the buffer and answers the number of
    // the characters it copied, the terminator aside.
    let mut length = text.chars().count();
    let size = match the_argument(values, 3) {
        Value::Unset => length as i64 + 1,
        value => match value.to_number_strict() {
            Ok(number) => number as i64,
            Err(_) => 0,
        },
    };
    if size <= 0 {
        length = 0;
    } else {
        if size <= length as i64 {
            length = size as usize - 1;
        }
        let mut bytes = Vec::new();
        for character in text.chars().take(length) {
            let mut unit = [0u8; 4];
            bytes.extend_from_slice(character.encode_utf8(&mut unit).as_bytes());
        }
        if !super::archive::the_memory_takes(rt, buffer, &bytes) {
            return Err(fail(
                format!("MemoryLoadString: the memory did not take the {length} characters."),
                line,
            ));
        }
    }
    Ok(Value::Int(length as i64))
}

/// `ResourceLoadLibrary(Name)` (h1).
///
/// The name is a resource of the module the script runs in, and the bytes of
/// it are a module that is loaded into the memory of the machine. The answer
/// is the handle of the module, and zero when there is no such resource.
pub(crate) fn resource_load_library(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let name = the_value_at(rt, values, 0).to_text();
    if name.is_empty() {
        return Ok(Value::Int(0));
    }
    let path = rt
        .desktop()
        .executable()
        .map_err(|reason| fail(reason, line))?;
    let bytes = match rt.desktop().resource_read(
        &path,
        &TheNameOfAResource::Text(name),
        &TheNameOfAResource::Id(THE_DATA_OF_THE_SCRIPT),
        None,
    ) {
        Ok(TheResourceOfAFile::Bytes(bytes)) => bytes,
        Ok(TheResourceOfAFile::NoFile) | Ok(TheResourceOfAFile::NoResource) => {
            return Ok(Value::Int(0))
        }
        Err(_) => return Ok(Value::Int(0)),
    };
    // The resource may be a zip: the fork unzips it before it loads it.
    let image = if bytes.len() >= 4 && bytes[..4] == [0x50, 0x4b, 0x03, 0x04] {
        match super::zip::unzip_the_memory(&bytes, None) {
            Ok(plain) => plain,
            Err(_) => return Ok(Value::Int(0)),
        }
    } else {
        bytes
    };
    let handle = rt
        .desktop()
        .memory_load_library(&image)
        .map_err(|reason| fail(reason, line))?;
    Ok(Value::Int(handle))
}
