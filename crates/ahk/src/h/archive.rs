//! The archives, the cipher and the dump of the AHK_H: the names of the
//! phase H6.
//!
//! The pages of the two forks give the names of the archive the shape of
//! the `zip` component of XStandard (`TZIP_OPTION_GZIP` is its constant),
//! and **no binary of the fork is on the host to read one byte of what
//! they answer**. The tree answers what the pages write, over the formats
//! every tool reads:
//!
//! * an archive is a file of zip -- or a stream of gzip with the option of
//!   the page -- made and read by [`super::zip`]: a tool of the machine
//!   opens what the tree makes, and the tree opens what a tool makes;
//! * the password of an entry is the one of the format, ZipCrypto, and
//!   the password is the bytes of it in UTF-8;
//! * the times are the stamps of fourteen digits, `YYYYMMDDHHMMSS`, the
//!   way the variables of the time of the tree write them;
//! * `ZipRawMemory` and `UnZipRawMemory` keep the stream of the tree, the
//!   one of [`super::zip::zip_the_memory`], and `UnZipRawMemory` reads also
//!   the raw memory of the fork, which is a stream of deflate with nothing
//!   around it;
//! * `CryptAES` is the cipher of the machine, the CryptoAPI of Windows that
//!   both forks call (`source/util.cpp`): the key is the one the CryptoAPI
//!   derives from the SHA-1 of the password, measured on the binaries of the
//!   v1-H and of the v2-H;
//! * `ObjDump` writes the dump of [`super::objdump`].
//!
//! # The handles and the failures
//!
//! The handle of an archive is a whole number the tree made, and zero is
//! never one: the page of the h1 says that `ZipAddBuffer` throws when the
//! handle is zero. A name whose page says it answers 1 or 0 answers 0
//! when the operation fails, and a name whose page says it answers a size
//! or an object raises the reason. Under the h1 the bytes of an answer go
//! into a variable of the script, which takes the capacity they need and
//! is followed by two zero bytes, the way the pages of `ZipCloseBuffer`
//! and `UnZipBuffer` write it; under the h2 they are a `Buffer`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Reference, Runtime, RuntimeError, TypeName, Value};
use super::zip::{self, Archive, TheArchive};

/// The separator of the paths of the machine.
#[cfg(windows)]
const THE_SEPARATOR: &str = "\\";
#[cfg(not(windows))]
const THE_SEPARATOR: &str = "/";

/// The most an address written as a text may name before it is a path: the
/// page of `UnZipRawMemory` tells one by being "a number greater than
/// 1024".
const THE_LEAST_ADDRESS: i64 = 1024;

/// What the run keeps for the archives being made. The table belongs to
/// one run.
pub struct TheZips {
    /// The archives, by the handle less one: a place that is `None` is an
    /// archive that was closed.
    sessions: Vec<Option<TheSession>>,
    /// The level of the compression, from 0 to 9: the one
    /// `ZipCompressionLevel` set under the h1.
    pub level: u8,
    /// Open archive handles tracked by [`super::sevenzip`].
    pub(crate) sevenz_handles: Vec<Option<super::sevenzip::OpenHandle>>,
    /// What makes the header of a password different in every archive.
    seeds: u32,
}

/// An archive being made.
struct TheSession {
    archive: Archive,
    /// The file the archive is written to when it is closed, for
    /// `ZipCreateFile`.
    path: Option<String>,
}

impl Default for TheZips {
    fn default() -> TheZips {
        TheZips {
            sessions: Vec::new(),
            level: zip::THE_LEVEL_AT_THE_START,
            sevenz_handles: Vec::new(),
            seeds: 0,
        }
    }
}

// -- the arguments ----------------------------------------------------------------

/// The argument at the place, as the script gave it: the absent value when
/// the place is left out.
pub(crate) fn the_argument(values: &[Value], index: usize) -> Value {
    values.get(index).cloned().unwrap_or(Value::Unset)
}

/// Whether an optional argument is blank or omitted.
fn is_blank(value: &Value) -> bool {
    match value {
        Value::Unset => true,
        Value::Text(text) => text.trim().is_empty(),
        _ => false,
    }
}

/// The value of an argument. A reference is read as the value of the
/// variable it names: under the h1 a place that is declared as an output
/// is the variable of the script when the script writes the name bare,
/// and the place may be one that wants a value after all -- the item of
/// `UnZipBuffer` when the archive is an address.
fn the_value_of(rt: &Runtime<'_>, value: &Value) -> Value {
    match value {
        Value::Reference(reference) => rt.read_reference(reference).unwrap_or(Value::Unset),
        other => other.clone(),
    }
}

/// The value of the argument at the place.
fn the_value_at(rt: &Runtime<'_>, values: &[Value], index: usize) -> Value {
    the_value_of(rt, &the_argument(values, index))
}

/// A whole number of an argument, and the message of the one that is not.
fn the_whole_number(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    named: usize,
    name: &str,
    line: u32,
) -> Result<i64, RuntimeError> {
    let value = the_value_at(rt, values, index);
    if matches!(value, Value::Unset) {
        return Err(fail(
            crate::runtime::requires(named, name, TypeName::Number, &Value::Text(String::new().into())),
            line,
        ));
    }
    let number = value.to_number_strict().map_err(|_| {
        fail(
            crate::runtime::requires(named, name, TypeName::Number, &value),
            line,
        )
    })?;
    Ok(number as i64)
}

/// The password of an argument: an empty text is none.
fn the_password(value: &Value) -> Option<String> {
    match value {
        Value::Unset => None,
        value => {
            let text = value.to_text();
            (!text.is_empty()).then_some(text)
        }
    }
}

/// The address an argument names, when it names one: a number, or the text
/// of a number greater than the least address.
fn the_address_of(value: &Value) -> Option<i64> {
    match value {
        Value::Int(address) => Some(*address),
        Value::Float(address) if crate::math::trunc(*address) == *address => {
            Some(*address as i64)
        }
        Value::Text(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let number: i64 = trimmed.parse().ok()?;
            (number > THE_LEAST_ADDRESS).then_some(number)
        }
        _ => None,
    }
}

/// The name of the kind of a value, for the message of a parameter.
fn the_kind_of(value: &Value) -> &'static str {
    match value.type_name() {
        TypeName::Integer => "Integer",
        TypeName::Float => "Float",
        TypeName::String => "String",
        TypeName::Object => "Object",
        _ => "VarRef",
    }
}

/// A failure with the reason and the line.
fn fail(reason: String, line: u32) -> RuntimeError {
    RuntimeError { message: reason, line }
}

/// The reason of a failure of a buffer, as a text.
fn the_reason_of(failure: &crate::runtime::RuntimeFailure) -> String {
    crate::runtime::the_message_of(failure)
}

/// The bytes of a text the way the machine of Windows keeps it: two bytes a
/// unit, and no zero after them.
pub(crate) fn the_bytes_of_a_text(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(|unit| unit.to_le_bytes()).collect()
}

// -- the memory -------------------------------------------------------------------

/// Where the bytes an argument names are.
pub(crate) enum TheMemory {
    /// A `Buffer` of the script.
    Buffer(Value),
    /// A variable of the v1: the memory of it is written back in place.
    Variable(Reference),
    /// An address of the memory.
    Address(i64),
}

/// The bytes at an address: the memory of the script first, and the memory
/// of the machine after it. The size is one the script gave, or the whole
/// of what the memory of the script holds there.
fn the_bytes_at(
    rt: &mut Runtime<'_>,
    address: i64,
    length: Option<usize>,
    name: &str,
    line: u32,
) -> Result<Vec<u8>, RuntimeError> {
    if let Some(bytes) = rt.the_bytes_at_an_address(address) {
        return match length {
            None => Ok(bytes),
            Some(length) if length <= bytes.len() => Ok(bytes[..length].to_vec()),
            Some(length) => Err(fail(
                format!(
                    "{name}: the memory of the script holds {} bytes at {address} and the size says {length}.",
                    bytes.len()
                ),
                line,
            )),
        };
    }
    let Some(length) = length else {
        return Err(fail(
            format!("{name}: the size of the memory is required when the address is given."),
            line,
        ));
    };
    rt.desktop()
        .read_memory(address, length as i64)
        .map_err(|reason| fail(reason, line))
}

/// The bytes an argument names, and where they are: a buffer knows its own
/// size, a variable of the v1 is the memory of it, and an address takes
/// the size the page gives after it.
pub(crate) fn the_memory(
    rt: &mut Runtime<'_>,
    values: &[Value],
    index: usize,
    length: Option<i64>,
    name: &str,
    line: u32,
) -> Result<(TheMemory, Vec<u8>), RuntimeError> {
    let value = the_argument(values, index);
    if let Some(length) = length
        && length < 0
    {
        return Err(fail(
            format!("{name}: the size of the memory is negative."),
            line,
        ));
    }
    let length = length.map(|length| length as usize);
    if let Value::Object(_) = value {
        let size = crate::classes::buffer::size_of(&value, line)
            .map_err(|failure| fail(the_reason_of(&failure), line))?;
        let length = length.unwrap_or(size as usize);
        if length > size as usize {
            return Err(fail(
                format!("{name}: the buffer holds {size} bytes and the size says {length}."),
                line,
            ));
        }
        let bytes = crate::classes::buffer::raw_bytes_from(&value, 0, line)
            .map_err(|failure| fail(the_reason_of(&failure), line))?;
        return Ok((TheMemory::Buffer(value), bytes[..length].to_vec()));
    }
    if let Value::Reference(reference) = &value {
        if rt.the_room_of_the_buffer_of_a_variable(reference) == 0
            && let Some(inner) = rt.read_reference(reference)
            && crate::classes::buffer::try_ptr_or_size(&inner, "ptr").is_some()
        {
            return the_memory(rt, core::slice::from_ref(&inner), 0, length.map(|n| n as i64), name, line);
        }
        let address = rt.the_variable_address(reference);
        let length = match length {
            Some(length) => Some(length),
            // A variable that holds a text gives the bytes of the text, and
            // one that has a capacity gives the whole block of it.
            None if rt.the_room_of_the_buffer_of_a_variable(reference) == 0 => {
                let text = rt
                    .read_reference(reference)
                    .map(|value| value.to_text())
                    .unwrap_or_default();
                return Ok((
                    TheMemory::Variable((**reference).clone()),
                    the_bytes_of_a_text(&text),
                ));
            }
            None => None,
        };
        let bytes = the_bytes_at(rt, address, length, name, line)?;
        return Ok((TheMemory::Variable((**reference).clone()), bytes));
    }
    let Some(address) = the_address_of(&value) else {
        return Err(fail(
            format!(
                "{name}: Parameter #{} requires a Number or an Object, but received {}.",
                index + 1,
                the_kind_of(&value)
            ),
            line,
        ));
    };
    if address <= 0 {
        return Err(fail(format!("{name}: the address is zero."), line));
    }
    let bytes = the_bytes_at(rt, address, length, name, line)?;
    Ok((TheMemory::Address(address), bytes))
}

/// The bytes are copied to an address: the memory of a variable of the v1,
/// a buffer, the block of a text, or the memory of the machine. The answer
/// says whether the address took them all.
pub(crate) fn the_memory_takes(rt: &mut Runtime<'_>, address: i64, bytes: &[u8]) -> bool {
    if let Some(room) = rt.the_bytes_at_an_address(address) {
        if bytes.len() > room.len() {
            return false;
        }
        if rt.the_bytes_are_written_at_an_address(address, bytes).is_some() {
            return true;
        }
        if rt
            .the_bytes_are_written_into_a_buffer_at_an_address(address, bytes)
        {
            return true;
        }
        return rt.the_bytes_are_written_at_a_text(address, bytes);
    }
    rt.desktop().the_memory_is_written(address as u64, bytes)
}

/// Where the bytes of an answer go under the h1: a variable of the script
/// takes them with the capacity they need, or an address is copied to. The
/// two zero bytes after the data are the ones the pages write of.
pub(crate) fn the_bytes_go(
    rt: &mut Runtime<'_>,
    target: &Value,
    bytes: &[u8],
    name: &str,
    line: u32,
) -> Result<(), RuntimeError> {
    match target {
        Value::Reference(reference) => {
            let address = rt.the_capacity_buffer(reference, bytes.len() as i64 + 2, Some(0));
            if address == 0 {
                return Err(fail(
                    format!("{name}: the variable could not take the bytes."),
                    line,
                ));
            }
            if rt
                .the_bytes_are_written_at_an_address(address, bytes)
                .is_none()
            {
                return Err(fail(
                    format!("{name}: the variable could not take the bytes."),
                    line,
                ));
            }
            // The variable shows the text of its bytes, the way a variable
            // whose capacity was set does: the text of the tree does not
            // keep every unit of two bytes, and the memory keeps the ones of
            // the data. The text is read after the bytes are in the memory
            // -- the buffer is all zeros before them, and the variable would
            // show nothing.
            let text = rt
                .the_bytes_at_an_address(address)
                .map(|all| crate::dll::decode(&all, crate::dll::NativeType::WStr))
                .unwrap_or_default();
            rt.write_reference(target, Value::Text(text.into()));
            Ok(())
        }
        value => {
            let Some(address) = the_address_of(value) else {
                return Err(fail(
                    format!("{name}: the output is not a variable or an address."),
                    line,
                ));
            };
            if !the_memory_takes(rt, address, bytes) {
                return Err(fail(
                    format!("{name}: the memory at {address} did not take the bytes."),
                    line,
                ));
            }
            Ok(())
        }
    }
}

// -- the files --------------------------------------------------------------------

/// The bytes of a file, or the reason of the machine.
fn the_bytes_of_a_file(rt: &mut Runtime<'_>, path: &str) -> Result<Vec<u8>, String> {
    rt.desktop().read_the_bytes_of_a_file(path)
}

/// A file takes the bytes, replacing what was in it.
pub(crate) fn a_file_takes_the_bytes(rt: &mut Runtime<'_>, path: &str, bytes: &[u8]) -> Result<(), String> {
    let handle = rt.desktop().open_file(path, "w")?;
    let written = rt.desktop().write_file_at(handle, 0, bytes);
    let closed = rt.desktop().close_file(handle);
    let written = written?;
    if written != bytes.len() {
        return Err(format!(
            "the file {path:?} took {written} bytes of {}",
            bytes.len()
        ));
    }
    closed
}

/// The path of a part under a folder.
pub(crate) fn under(folder: &str, part: &str) -> String {
    if folder.is_empty() {
        return part.to_string();
    }
    if folder.ends_with(['/', '\\']) {
        return format!("{folder}{part}");
    }
    format!("{folder}{THE_SEPARATOR}{part}")
}

/// The parts of the name of an item of an archive, and the reason when the
/// name leaves the folder it is extracted to: a name that walks up with
/// `..`, or one that names a drive, is not a name the tree writes.
pub(crate) fn the_parts_of_a_name(name: &str) -> Result<Vec<&str>, String> {
    let mut parts = Vec::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            _ if part == ".." || part.contains(':') || part.contains('\0') => {
                return Err(format!(
                    "the name {name:?} leaves the folder of the destination"
                ));
            }
            _ => parts.push(part),
        }
    }
    Ok(parts)
}

/// The time of an item, as the stamp of the tree.
fn the_stamp(item: &zip::TheItem) -> String {
    zip::the_text_of_the_time(item.date, item.time)
}

/// The time of the machine now, as the stamp of the tree: the one an entry
/// takes when no file gives its own.
pub(crate) fn the_stamp_of_now(rt: &Runtime<'_>) -> String {
    crate::date::variable_value("now", rt)
        .map(|value| value.to_text())
        .unwrap_or_default()
}

/// The time and the attributes a file gives its entry: the stamp of the
/// change of it in the local time of the machine, and the bits of the
/// attributes of Windows. A file the machine cannot tell of keeps the time
/// of now and no attribute.
pub(crate) fn the_time_and_the_attributes(rt: &mut Runtime<'_>, file: &str) -> (String, u32) {
    let offset = crate::files::local_offset(rt);
    let when = rt
        .desktop()
        .file_times(file)
        .ok()
        .map(|(_, changed, _)| crate::files::stamp_of(changed, offset))
        .unwrap_or_else(|| the_stamp_of_now(rt));
    let attributes = rt
        .desktop()
        .file_attributes(file)
        .map(|letters| the_bits_of_the_attributes(&letters))
        .unwrap_or(0);
    (when, attributes)
}

/// The attributes of a file of Windows out of the letters the tree answers
/// for it: the bits of the `FILE_ATTRIBUTE_` flags, the way an archive
/// keeps them.
fn the_bits_of_the_attributes(letters: &[String]) -> u32 {
    let mut bits = 0u32;
    for letter in letters.iter().flat_map(|letters| letters.chars()) {
        bits |= match letter.to_ascii_uppercase() {
            'R' => 0x01,
            'H' => 0x02,
            'S' => 0x04,
            'D' => 0x10,
            'A' => 0x20,
            'T' => 0x100,
            'O' => 0x1000,
            'C' => 0x2000,
            _ => 0,
        };
    }
    bits
}

// -- the sessions -----------------------------------------------------------------

/// A new archive takes a handle.
fn the_session_is_made(rt: &mut Runtime<'_>, mut archive: Archive, path: Option<String>) -> Value {
    let mut zips = rt.h_zips.borrow_mut();
    // The place of an archive that was closed is used again.
    let place = zips.sessions.iter().position(|session| session.is_none());
    zips.seeds = zips.seeds.wrapping_add(1);
    archive.set_seed(zips.seeds);
    let session = Some(TheSession { archive, path });
    let handle = match place {
        Some(place) => {
            zips.sessions[place] = session;
            place as i64 + 1
        }
        None => {
            zips.sessions.push(session);
            zips.sessions.len() as i64
        }
    };
    Value::Int(handle)
}

/// The archive a handle names, and the reason when it is not one.
fn the_session(rt: &Runtime<'_>, handle: i64, name: &str, line: u32) -> Result<usize, RuntimeError> {
    if handle <= 0 {
        return Err(fail(
            format!("{name}: the handle of the archive is zero."),
            line,
        ));
    }
    let zips = rt.h_zips.borrow();
    match zips.sessions.get(handle as usize - 1) {
        Some(Some(_)) => Ok(handle as usize - 1),
        _ => Err(fail(
            format!(
                "{name}: {handle} is not the handle of an archive that is open."
            ),
            line,
        )),
    }
}

/// The handle of the argument at the place, and the place of its archive.
fn the_handle(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<usize, RuntimeError> {
    let handle = the_whole_number(rt, values, index, index + 1, name, line)?;
    the_session(rt, handle, name, line)
}

/// The level of the compression the script asked for: the one the h1 set
/// with `ZipCompressionLevel`, or the one the h2 wrote in
/// `A_ZipCompressionLevel` -- a variable of the script in this tree, which
/// is read when a file is added.
fn the_level(rt: &mut Runtime<'_>, line: u32) -> Result<u8, RuntimeError> {
    if rt.dialect().is_the_v1() {
        return Ok(rt.h_zips.borrow().level);
    }
    let Some(value) = rt.lookup("A_ZipCompressionLevel") else {
        return Ok(zip::THE_LEVEL_AT_THE_START);
    };
    match value {
        Value::Int(level) if (0..=9).contains(&level) => Ok(level as u8),
        value => Err(fail(
            format!(
                "A_ZipCompressionLevel: {} is not a level of the compression (0 to 9).",
                value.to_text()
            ),
            line,
        )),
    }
}

/// The work is done on the archive of the session, with the level the
/// script asked for. Everything that asks the desktop is done before: the
/// table is borrowed while the work is.
fn with_the_archive<T>(
    rt: &mut Runtime<'_>,
    at: usize,
    level: u8,
    work: impl FnOnce(&mut Archive) -> Result<T, String>,
) -> Result<T, String> {
    let mut zips = rt.h_zips.borrow_mut();
    let session = zips
        .sessions
        .get_mut(at)
        .and_then(|session| session.as_mut())
        .ok_or_else(|| "the archive was closed".to_string())?;
    session.archive.set_level(level);
    work(&mut session.archive)
}

/// The archive a session holds is taken away, and finished.
fn the_archive_is_finished(rt: &mut Runtime<'_>, at: usize, name: &str) -> Result<(Vec<u8>, Option<String>), String> {
    let mut zips = rt.h_zips.borrow_mut();
    let session = zips
        .sessions
        .get_mut(at)
        .and_then(|session| session.take())
        .ok_or_else(|| format!("{name}: the archive was closed"))?;
    let path = session.path.clone();
    session.archive.finish().map(|bytes| (bytes, path))
}

// -- an archive is read -----------------------------------------------------------

/// The archive the first argument of `UnZip`, `UnZipBuffer` and `ZipInfo`
/// names: a file, a buffer, or an address followed by its size. The answer
/// says whether the parameter after the first one is that size.
fn the_archive(
    rt: &mut Runtime<'_>,
    values: &[Value],
    name: &str,
    line: u32,
) -> Result<(TheArchive, bool), RuntimeError> {
    let first = the_argument(values, 0);
    let (bytes, the_address_form) = if let Value::Object(_) = first {
        // The page shows the parameter of the size left out for a buffer --
        // `UnZip(zip,, "C:\Temp", "scripts\MyScript.ahk")` -- and given
        // all the same -- `UnZipBuffer(zipBuffer, sz, ...)`. A number in
        // the place is the size, and anything else is the parameter after
        // it: the size was skipped.
        let (size, mut shifted) = match the_argument(values, 1) {
            Value::Int(size) => (Some(size), true),
            Value::Float(size) => (Some(size as i64), true),
            // The parameter is there and it is left out: the ones after it
            // keep their places.
            Value::Unset => (None, true),
            _ => (None, false),
        };
        let (_, mut bytes) = the_memory(rt, values, 0, None, name, line)?;
        if let Some(size) = size {
            // A number in the place is the size when the archive reads in
            // the bytes it names, and the synopsis of the page of the h2
            // has the item in the place instead: a number that is not a
            // size of the archive is the first parameter after the buffer.
            let cut = the_memory(rt, values, 0, Some(size), name, line)
                .map(|(_, bytes)| bytes)
                .ok()
                .filter(|cut| zip::read(cut).is_ok());
            match cut {
                Some(cut) => bytes = cut,
                None => shifted = false,
            }
        }
        (bytes, shifted)
    } else if the_address_of(&first).is_some() {
        // "An exception is thrown ... if Address is given but ZipSize is not
        // numeric."
        let size = the_whole_number(rt, values, 1, 2, name, line)?;
        let (_, bytes) = the_memory(rt, values, 0, Some(size), name, line)?;
        (bytes, true)
    } else {
        let path = the_value_of(rt, &first);
        if is_blank(&path) {
            return Err(fail(
                format!("Parameter #1 of {name} is invalid."),
                line,
            ));
        }
        let bytes = the_bytes_of_a_file(rt, &path.to_text())
            .map_err(|reason| fail(format!("{name}: {reason}"), line))?;
        (bytes, false)
    };
    let archive = zip::read(&bytes)
        .map_err(|reason| fail(format!("{name}: {reason}"), line))?;
    Ok((archive, the_address_form))
}

/// The files of an archive are extracted: one by its name or its zero-based
/// place, or every one. A destination names the file the one item goes to.
fn the_extraction(
    rt: &mut Runtime<'_>,
    archive: &TheArchive,
    folder: &str,
    wanted: Option<&str>,
    destination: Option<&str>,
    password: Option<&str>,
) -> Result<(), String> {
    rt.desktop().create_dir(folder)?;
    let places: Vec<usize> = match wanted {
        Some(wanted) => vec![
            archive
                .the_item(wanted)
                .ok_or_else(|| format!("the archive has no item {wanted:?}"))?,
        ],
        None => (0..archive.items.len()).collect(),
    };
    let offset = crate::files::local_offset(rt);
    for index in places {
        let item = &archive.items[index];
        let is_a_folder = item.name.ends_with('/');
        let path = match destination {
            Some(destination) if !is_a_folder => under(folder, destination),
            _ => the_parts_of_a_name(&item.name)?
                .into_iter()
                .fold(folder.to_string(), |path, part| under(&path, part)),
        };
        if is_a_folder {
            rt.desktop().create_dir(&path)?;
            continue;
        }
        let bytes = archive.extract(index, password)?;
        if let Some(parent) = the_folder_of(&path) {
            rt.desktop().create_dir(parent)?;
        }
        a_file_takes_the_bytes(rt, &path, &bytes)?;
        // The time and the read-only letter of the item go to the file; a
        // machine that cannot set them is not a failure of the extraction.
        let stamp = the_stamp(item);
        if let Some(millis) = crate::files::millis_of(&stamp, offset) {
            let _ = rt
                .desktop()
                .set_file_times(&path, None, Some(millis), None);
        }
        if item.attributes & 0x01 != 0 {
            let _ = rt
                .desktop()
                .set_file_attributes(&path, &["R".to_string()]);
        }
    }
    Ok(())
}

/// The folder of a path: what is before its last separator.
fn the_folder_of(path: &str) -> Option<&str> {
    let at = path.rfind(['/', '\\'])?;
    Some(&path[..at])
}

/// The bytes of a dump the argument names: a buffer, a file, or the memory
/// at an address.
///
/// The dump of the fork has no head: the size of the body is in its first
/// bytes -- eight under the h1, and nine under the h2, where a tag says
/// what the thing is before them. The compressed container has a head of
/// twenty bytes of its own, and the size of its body is in it.
fn the_dump(
    rt: &mut Runtime<'_>,
    values: &[Value],
    name: &str,
    line: u32,
) -> Result<Vec<u8>, String> {
    let first = the_argument(values, 0);
    if let Value::Object(_) | Value::Reference(_) = first {
        let (_, bytes) = the_memory(rt, values, 0, None, name, line)
            .map_err(|failure| failure.message)?;
        return Ok(bytes);
    }
    if let Some(address) = the_address_of(&first) {
        // The size of the body is in the first bytes of the dump.
        let offset = usize::from(!rt.dialect().is_the_v1());
        let head = the_bytes_at(rt, address, Some(8 + offset), name, line)
            .map_err(|failure| failure.message)?;
        if super::objdump::is_the_container(&head) {
            // The head of the container names the size of its body, and the
            // body may be the ciphered one.
            let head = the_bytes_at(rt, address, Some(20), name, line)
                .map_err(|failure| failure.message)?;
            let Some(size) = super::objdump::the_size_of_the_container(&head) else {
                return Err(format!("{name}: the container says a body it does not hold."));
            };
            return the_bytes_at(rt, address, Some(size), name, line)
                .map_err(|failure| failure.message);
        }
        let Some(len_slice) = head.get(offset..offset + 8) else {
            return Err(format!("{name}: the header of the dump is too short."));
        };
        let length = i64::from_le_bytes(len_slice.try_into().expect("8 bytes"));
        if length < 0 {
            return Err(format!("{name}: the dump says a body of a negative size."));
        }
        let Some(total) = 8usize.checked_add(offset).and_then(|n| n.checked_add(length as usize)) else {
            return Err(format!("{name}: the dump size overflows."));
        };
        return the_bytes_at(rt, address, Some(total), name, line)
            .map_err(|failure| failure.message);
    }
    let path = first.to_text();
    if path.trim().is_empty() {
        return Err(format!("Parameter #1 of {name} is invalid."));
    }
    the_bytes_of_a_file(rt, &path).map_err(|reason| format!("{name}: {reason}"))
}

// -- the names --------------------------------------------------------------------

/// `ZipCreateFile(FileName [, Password])`: the handle of a new archive,
/// which is written to the file when it is closed.
pub(crate) fn zip_create_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = crate::files::the_name_of_a_file(values, 0, 1, "ZipCreateFile", line)?;
    let password = the_password(&the_value_at(rt, values, 1));
    let mut archive = Archive::new();
    if let Some(password) = &password {
        archive.set_password(password);
    }
    // The page says the function creates a new empty zip file: the file is
    // there before the first one is added, and a place the machine cannot
    // write to is a failure.
    let empty = Archive::new()
        .finish()
        .map_err(|reason| fail(reason, line))?;
    if a_file_takes_the_bytes(rt, &path, &empty).is_err() {
        return Ok(Value::Int(0));
    }
    Ok(the_session_is_made(rt, archive, Some(path)))
}

/// `ZipCreateBuffer(MaxSize [, Password])`: the handle of a new archive in
/// memory, which may not grow past the size.
pub(crate) fn zip_create_buffer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let max = the_whole_number(rt, values, 0, 1, "ZipCreateBuffer", line)?;
    let password = the_password(&the_value_at(rt, values, 1));
    let mut archive = Archive::new();
    archive.set_max(max.max(0) as usize);
    if let Some(password) = &password {
        archive.set_password(password);
    }
    Ok(the_session_is_made(rt, archive, None))
}

/// `ZipAddFile(ZipHandle, FileName [, ZipFileName])`: 1 when the file was
/// added, and 0 when the operation failed.
pub(crate) fn zip_add_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipAddFile", line)?;
    let file = crate::files::the_name_of_a_file(values, 1, 2, "ZipAddFile", line)?;
    let Ok(bytes) = the_bytes_of_a_file(rt, &file) else {
        return Ok(Value::Int(0));
    };
    let (when, attributes) = the_time_and_the_attributes(rt, &file);
    // "If omitted original file name will be used": the name of the file,
    // and not the path of it.
    let name = the_value_at(rt, values, 2);
    let name = if is_blank(&name) {
        crate::files::the_name_of_a_file_at_the_end(&file).to_string()
    } else {
        name.to_text()
    };
    let level = the_level(rt, line)?;
    let added = with_the_archive(rt, at, level, |archive| {
        archive.add(&name, bytes, &when, attributes)
    });
    Ok(Value::Int(i64::from(added.is_ok())))
}

/// `ZipAddFolder(ZipHandle, ZipFileName)`: an empty folder goes into the
/// archive; 1 or 0.
pub(crate) fn zip_add_folder(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipAddFolder", line)?;
    let name = the_value_at(rt, values, 1);
    let when = zip::the_time(&the_stamp_of_now(rt));
    let level = the_level(rt, line)?;
    let added = with_the_archive(rt, at, level, |archive| {
        archive.add_folder_with_the_fields(&name.to_text(), when)
    });
    Ok(Value::Int(i64::from(added.is_ok())))
}

/// `ZipAddBuffer(ZipHandle, Address [, Size, FileName])` under the h1,
/// where the page says an exception is thrown when the data could not be
/// added; `ZipAddBuffer(ZipHandle, Address or Buffer [, Size, FileName])`
/// under the h2, which answers 1 or 0.
pub(crate) fn zip_add_buffer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipAddBuffer", line)?;
    let size = match the_argument(values, 2) {
        Value::Unset => None,
        value => Some(value.to_number_strict().map_err(|_| {
            fail(
                crate::runtime::requires(3, "ZipAddBuffer", TypeName::Number, &value),
                line,
            )
        })? as i64),
    };
    let (_, bytes) = the_memory(rt, values, 1, size, "ZipAddBuffer", line)?;
    let name = the_value_at(rt, values, 3);
    let blank = is_blank(&name);
    if blank && rt.dialect().is_the_v1() {
        return Err(fail(
            "ZipAddBuffer: the name of the file in the archive is required.".to_string(),
            line,
        ));
    }
    let when = the_stamp_of_now(rt);
    let level = the_level(rt, line)?;
    let name = name.to_text();
    let added = with_the_archive(rt, at, level, |archive| {
        if blank {
            // The page of the h2 says the name of the file is optional, and
            // the format of the archive allows a file with no name.
            archive.add_with_the_fields(String::new(), bytes, zip::the_time(&when), 0)
        } else {
            archive.add(&name, bytes, &when, 0)
        }
    });
    match added {
        // "An exception is thrown if ZipHandle is zero or the data could
        // not be added."
        Err(reason) if rt.dialect().is_the_v1() => {
            Err(fail(format!("ZipAddBuffer: {reason}"), line))
        }
        Err(_) => Ok(Value::Int(0)),
        Ok(()) => Ok(Value::Int(1)),
    }
}

/// `ZipCloseBuffer(ZipHandle, OutputVar)` under the h1, where the archive
/// goes into the variable and the size is answered; `ZipCloseBuffer(hZip)`
/// under the h2, which answers the `Buffer` of the archive.
pub(crate) fn zip_close_buffer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipCloseBuffer", line)?;
    let (bytes, _) = the_archive_is_finished(rt, at, "ZipCloseBuffer")
        .map_err(|reason| fail(format!("ZipCloseBuffer: {reason}"), line))?;
    if !rt.dialect().is_the_v1() {
        return Ok(crate::classes::buffer::of_bytes(bytes));
    }
    // "An exception is thrown if OutputVar is not a variable or the archive
    // could not be finalized."
    match values.get(1) {
        Some(target @ (Value::Reference(_) | Value::Int(_))) => {
            the_bytes_go(rt, target, &bytes, "ZipCloseBuffer", line)?;
        }
        _ => {
            return Err(fail(
                "ZipCloseBuffer: the second parameter is not a variable.".to_string(),
                line,
            ));
        }
    }
    Ok(Value::Int(bytes.len() as i64))
}

/// `ZipCloseFile(ZipHandle)`: the archive is written to its file; 1 or 0.
pub(crate) fn zip_close_file(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipCloseFile", line)?;
    let Ok((bytes, path)) = the_archive_is_finished(rt, at, "ZipCloseFile") else {
        return Ok(Value::Int(0));
    };
    let Some(path) = path else {
        return Err(fail(
            "ZipCloseFile: the handle is the one of an archive in memory.".to_string(),
            line,
        ));
    };
    let closed = a_file_takes_the_bytes(rt, &path, &bytes).is_ok();
    Ok(Value::Int(i64::from(closed)))
}

/// `ZipOptions(ZipHandle, Options)`: the only option the page has is
/// `TZIP_OPTION_GZIP`, which takes one file and no password; 1 or 0.
pub(crate) fn zip_options(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let at = the_handle(rt, values, 0, "ZipOptions", line)?;
    let options = the_whole_number(rt, values, 1, 2, "ZipOptions", line)?;
    // The option does not touch the level: the one in use stays.
    let level = rt.h_zips.borrow().level;
    let set = with_the_archive(rt, at, level, |archive| {
        archive.set_options(options as u32)
    });
    Ok(Value::Int(i64::from(set.is_ok())))
}

/// `ZipCompressionLevel([CompressionLevel])` under the h1: the level of
/// the compression, from 0 to 9, which the next files are added with. The
/// answer is the level in use after the call.
pub(crate) fn zip_compression_level(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let value = the_argument(values, 0);
    if !matches!(value, Value::Unset) && !is_blank(&value) {
        let level = value.to_number_strict().map_err(|_| {
            fail(
                crate::runtime::requires(1, "ZipCompressionLevel", TypeName::Number, &value),
                line,
            )
        })? as i64;
        if !(0..=9).contains(&level) {
            return Err(fail(
                format!("ZipCompressionLevel: {level} is not a level of the compression (0 to 9)."),
                line,
            ));
        }
        rt.h_zips.borrow_mut().level = level as u8;
    }
    Ok(Value::Int(rt.h_zips.borrow().level as i64))
}

/// `ZipInfo(FileNameOrAddress [, Size])`: an `Array` of the items of the
/// archive, each one an object with the seven values the page names -- and
/// with `Name` too, because the example of the page reads it.
pub(crate) fn zip_info(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (archive, _) = the_archive(rt, values, "ZipInfo", line)?;
    let mut items = Vec::with_capacity(archive.items.len());
    for item in &archive.items {
        // The format keeps one time for an entry; the page names three
        // places, and the tree writes the time of the entry in the three.
        let stamp = the_stamp(item);
        items.push(crate::classes::object_with(
            "object",
            vec![
                ("FileName", Value::Text(item.name.clone().into())),
                ("Name", Value::Text(item.name.clone().into())),
                ("Attributes", Value::Int(item.attributes as i64)),
                ("CompressedSize", Value::Int(item.compressed as i64)),
                ("UncompressedSize", Value::Int(item.size as i64)),
                ("CreateTime", Value::Text(stamp.clone().into())),
                ("ModifyTime", Value::Text(stamp.clone().into())),
                ("AccessTime", Value::Text(stamp.clone().into())),
            ],
        ));
    }
    Ok(crate::classes::array::of_items(items))
}

/// `UnZip(ZipFileName, DestinationFolder [, FileToExtract, DestinationFileName, Password])`,
/// or the same with an address and its size in the place of the file name:
/// 1 when the file or the files were extracted, and 0 when the operation
/// failed.
pub(crate) fn un_zip(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let Ok((archive, the_address_form)) = the_archive(rt, values, "UnZip", line) else {
        return Ok(Value::Int(0));
    };
    let at = usize::from(the_address_form);
    let folder = the_value_at(rt, values, at + 1);
    if is_blank(&folder) {
        return Ok(Value::Int(0));
    }
    let wanted = the_value_at(rt, values, at + 2);
    let destination = the_value_at(rt, values, at + 3);
    let password = the_password(&the_value_at(rt, values, at + 4));
    let extracted = the_extraction(
        rt,
        &archive,
        &folder.to_text(),
        the_optional_text(&wanted).as_deref(),
        the_optional_text(&destination).as_deref(),
        password.as_deref(),
    );
    Ok(Value::Int(i64::from(extracted.is_ok())))
}

/// The text of an optional argument, and nothing when it is blank.
fn the_optional_text(value: &Value) -> Option<String> {
    if is_blank(value) {
        None
    } else {
        Some(value.to_text())
    }
}

/// `UnZipBuffer(ZipFileName [, Item, OutputVar, Password])` under the h1,
/// or the same with an address and its size in the place of the file name:
/// the size of the item, whose bytes go into the variable followed by two
/// zero bytes, or the empty text when no item of that name is there. Under
/// the h2: `UnZipBuffer(archive [, Size], FileToExtract [, VariableName, Password])`,
/// which answers a `Buffer`, or writes the variable and answers the size.
pub(crate) fn un_zip_buffer(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let (archive, the_address_form) = the_archive(rt, values, "UnZipBuffer", line)?;
    let at = usize::from(the_address_form);
    let wanted = the_value_at(rt, values, at + 1);
    // "If blank or omitted, the first item (index 0) is extracted."
    let index = if is_blank(&wanted) {
        Some(0)
    } else {
        archive.the_item(&wanted.to_text())
    };
    let Some(index) = index.filter(|_| !archive.items.is_empty()) else {
        return Ok(Value::Text(String::new().into()));
    };
    // The place after the item is the variable, and the password follows
    // it. The page of the h2 writes the password in that place in its
    // synopsis -- `UnZipBuffer(zip, FileToExtract, Password)` -- and in the
    // place after the variable in its parameters: under the h2 a text
    // there is the password when nothing follows it, and under the h1 it
    // is not a variable, which the page does not have.
    let target = the_argument(values, at + 2);
    let after = the_value_at(rt, values, at + 3);
    let (target, password) = match &target {
        Value::Reference(_) => (Some(target.clone()), the_password(&after)),
        _ if !rt.dialect().is_the_v1() && is_blank(&after) => {
            (None, the_password(&the_value_of(rt, &target)))
        }
        Value::Unset => (None, the_password(&after)),
        _ => {
            return Err(fail(
                "UnZipBuffer: the parameter after the item is not a variable.".to_string(),
                line,
            ));
        }
    };
    let bytes = archive
        .extract(index, password.as_deref())
        .map_err(|reason| fail(format!("UnZipBuffer: {reason}"), line))?;
    // With a variable the bytes go into it and the size is answered, in
    // the two gates; without one the h2 answers the buffer.
    if target.is_some() || rt.dialect().is_the_v1() {
        if let Some(target) = target {
            if rt.dialect().is_the_v1() {
                the_bytes_go(rt, &target, &bytes, "UnZipBuffer", line)?;
            } else {
                rt.write_reference(&target, crate::classes::buffer::of_bytes(bytes.clone()));
            }
        }
        return Ok(Value::Int(bytes.len() as i64));
    }
    Ok(crate::classes::buffer::of_bytes(bytes))
}

/// `ZipRawMemory(Address, Size [, VariableOrAddress, Password])` under the
/// h1, which answers the size; `ZipRawMemory(AddressOrBuffer [, Size, Password])`
/// under the h2, which answers a `Buffer`. The stream is the one of the
/// tree.
pub(crate) fn zip_raw_memory(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let the_v1 = rt.dialect().is_the_v1();
    let size = match the_argument(values, 1) {
        Value::Unset => None,
        value => Some(value.to_number_strict().map_err(|_| {
            fail(
                crate::runtime::requires(2, "ZipRawMemory", TypeName::Number, &value),
                line,
            )
        })? as i64),
    };
    let (_, bytes) = the_memory(rt, values, 0, size, "ZipRawMemory", line)?;
    let password = the_password(&the_value_at(rt, values, if the_v1 { 3 } else { 2 }));
    let level = the_level(rt, line)?;
    let seed = rt.h_zips.borrow().seeds;
    let zipped = zip::zip_the_memory(&bytes, level, password.as_deref(), seed);
    if !the_v1 {
        return Ok(crate::classes::buffer::of_bytes(zipped));
    }
    // "If omitted only the size will be returned."
    let target = the_argument(values, 2);
    if !matches!(target, Value::Unset) && !is_blank(&target) {
        the_bytes_go(rt, &target, &zipped, "ZipRawMemory", line)?;
    }
    Ok(Value::Int(zipped.len() as i64))
}

/// `UnZipRawMemory(Address, Size [, OutputVar, Password])` under the h1,
/// which answers the size or the empty text; `UnZipRawMemory(AddressOrBuffer [, Size, Password])`
/// under the h2, which answers a `Buffer` or raises the reason.
pub(crate) fn un_zip_raw_memory(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let the_v1 = rt.dialect().is_the_v1();
    let size = match the_argument(values, 1) {
        Value::Unset => None,
        value => Some(value.to_number_strict().map_err(|_| {
            fail(
                crate::runtime::requires(2, "UnZipRawMemory", TypeName::Number, &value),
                line,
            )
        })? as i64),
    };
    let (_, bytes) = the_memory(rt, values, 0, size, "UnZipRawMemory", line)?;
    let password = the_password(&the_value_at(rt, values, if the_v1 { 3 } else { 2 }));
    let plain = zip::unzip_the_memory(&bytes, password.as_deref());
    if !the_v1 {
        return match plain {
            Ok(plain) => Ok(crate::classes::buffer::of_bytes(plain)),
            Err(reason) => Err(fail(format!("UnZipRawMemory: {reason}"), line)),
        };
    }
    // "An empty string on failure (for example, if the data is not in the
    // format produced by ZipRawMemory())."
    let Ok(plain) = plain else {
        return Ok(Value::Text(String::new().into()));
    };
    // "If omitted, the data is decompressed but only its size is returned.
    // Otherwise, specify a variable in which to store the decompressed
    // data, or an address (a number greater than 1024) to copy it to."
    let target = the_argument(values, 2);
    if !matches!(target, Value::Unset) && !is_blank(&target) {
        the_bytes_go(rt, &target, &plain, "UnZipRawMemory", line)?;
    }
    Ok(Value::Int(plain.len() as i64))
}

/// The whole number of an argument, the way `TokenToInt64` of the fork
/// reads one: a text that is no number is zero, and nothing is raised.
fn the_number_of_the_fork(rt: &Runtime<'_>, values: &[Value], index: usize) -> i64 {
    match the_value_at(rt, values, index).to_number_strict() {
        Ok(number) => number as i64,
        Err(_) => 0,
    }
}

/// The truth of an argument under the h1, the way `TokenToBOOL` of the v1
/// reads one: a number is true when it is not zero, an object is true, and
/// a text is true when it is not empty. Measured on the binary of the v1-H:
/// the text `""` decrypts, `"false"` encrypts, the number 0 decrypts and
/// 0.5 encrypts.
///
/// The v1 reads the *contents of a variable* as a number when they are one,
/// and a *literal* text as a text whatever it holds: `f := "0"` decrypts and
/// the literal `"0"` encrypts. The tree hands the handler a value, and a
/// number of the v1 arrives as the text of it, so the two cannot be told
/// apart: the tree reads both as the number they hold, and the literal `"0"`
/// is the one answer that is not the one of the fork.
fn the_truth_of_the_v1(rt: &Runtime<'_>, values: &[Value], index: usize) -> bool {
    match the_argument(values, index) {
        // `ParamIndexIsOmitted(3) ? true : TokenToBOOL(*aParam[3])`.
        Value::Unset => true,
        raw => the_value_of(rt, &raw).truthy(),
    }
}

/// `CryptAES(AddressOrVar, Size, Password [, EncryptOrDecrypt, Algorithm])`
/// under the h1, and `CryptAES(Buffer, Password [, EncryptOrDecrypt,
/// Algorithm])` or `CryptAES(AddressOrText, Size, Password [, EncryptOrDecrypt,
/// Algorithm])` under the h2.
///
/// The cipher is the one of the machine ([`crate::desktop::Machine::crypt_aes`]):
/// the CryptoAPI of Windows, whose key the tree does not derive itself, so
/// that a script reads back what a binary of the fork wrote. Measured on the
/// binaries of the v1-H (1.1.37.02) and of the v2-H (2.0-beta.1):
///
/// * the algorithm is not a name of a cipher but the length of the key in
///   the flags of the derivation: 128 and 192 name their own AES, every
///   other number is the AES of 256 with that number as the length -- 0 and
///   65536 are the length the cipher takes by itself, and 64, 129, 300 and
///   512 are lengths no AES takes, which answer the empty text;
/// * a number that is no number at all is 0, for the size and for the
///   algorithm, and nothing is raised;
/// * the answer is the size the cipher leaves, even when the cipher failed:
///   a decryption of sixteen bytes that are no cipher answers 4294967098;
/// * under the h1 the bytes are ciphered where the script keeps them, and
///   the memory has to hold sixteen bytes more than the data; under the h2
///   the source is left alone and the answer is a new `Buffer`.
pub(crate) fn crypt_aes(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.dialect().is_the_v1() {
        crypt_aes_of_the_v1(rt, values, line)
    } else {
        crypt_aes_of_the_v2(rt, values, line)
    }
}

/// The `CryptAES` of the h1: the memory of the script is ciphered in place,
/// and the answer is the size or the empty text.
fn crypt_aes_of_the_v1(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    let size = the_number_of_the_fork(rt, values, 1);
    if size < 0 {
        return Err(fail("CryptAES: the size of the memory is negative.".to_string(), line));
    }
    let (where_, bytes) = the_memory(rt, values, 0, Some(size), "CryptAES", line)?;
    let password = the_value_at(rt, values, 2).to_text();
    let encrypt = the_truth_of_the_v1(rt, values, 3);
    // `ParamIndexIsOmitted(4) ? 256 : (DWORD)TokenToInt64(*aParam[4])`.
    let algorithm = match the_argument(values, 4) {
        Value::Unset => 256,
        _ => the_number_of_the_fork(rt, values, 4) as u32,
    };
    let given = bytes.len();
    let mut data = bytes;
    let answer = rt
        .desktop()
        .crypt_aes(&mut data, &password, encrypt, algorithm)
        .map_err(|reason| fail(reason, line))?;
    let Some(size) = answer else {
        // "The function answers 0" is the empty text of the fork.
        return Ok(Value::Text(String::new().into()));
    };
    // The cipher writes where the script keeps the bytes: as many as it
    // answered when it encrypted, and the whole of what it was given when
    // it decrypted -- a decryption that failed leaves a size no memory has.
    let written = if encrypt {
        (size as usize).min(data.len())
    } else {
        data.len()
    };
    let result = &data[..written];
    let taken = match &where_ {
        TheMemory::Buffer(buffer) => {
            let room = crate::classes::buffer::size_of(buffer, line)
                .map_err(|failure| fail(the_reason_of(&failure), line))?;
            if result.len() > room as usize {
                return Err(fail(
                    format!(
                        "CryptAES: the buffer holds {room} bytes and the result is {} bytes. Make the buffer at least 16 bytes larger than the data.",
                        result.len()
                    ),
                    line,
                ));
            }
            crate::classes::buffer::fill(buffer, result, line)
                .map(|_| true)
                .map_err(|failure| fail(the_reason_of(&failure), line))?
        }
        TheMemory::Variable(reference) => {
            let address = rt.the_variable_address(reference);
            the_memory_takes(rt, address, result)
        }
        TheMemory::Address(address) => {
            // The memory of the machine is not grown by the tree: a result
            // longer than the data needs a buffer the script made.
            let room = rt.the_bytes_at_an_address(*address).map(|bytes| bytes.len());
            match room {
                Some(room) if result.len() > room => false,
                None if result.len() > given => false,
                _ => the_memory_takes(rt, *address, result),
            }
        }
    };
    if !taken {
        return Err(fail(
            format!(
                "CryptAES: the memory did not take the result of {} bytes. Make the buffer at least 16 bytes larger than the data.",
                result.len()
            ),
            line,
        ));
    }
    Ok(Value::Int(size as i64))
}

/// The `CryptAES` of the h2: the answer is a new `Buffer` of the size the
/// cipher leaves, or the empty text when the key could not be derived.
fn crypt_aes_of_the_v2(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Value, RuntimeError> {
    let first = the_value_at(rt, values, 0);
    // The buffer form takes the whole of the buffer and the password after
    // it; the other form takes an address or the memory of a text, a size
    // and then the password.
    let (mut data, index_of_the_password) = match &first {
        Value::Object(_) => {
            let size = crate::classes::buffer::size_of(&first, line)
                .map_err(|failure| fail(the_reason_of(&failure), line))?;
            let bytes = crate::classes::buffer::raw_bytes_from(&first, 0, line)
                .map_err(|failure| fail(the_reason_of(&failure), line))?;
            (bytes[..size as usize].to_vec(), 1)
        }
        _ => {
            // The binary reads a password that is not there -- one run
            // answered a buffer and the next one read memory that is not
            // the script's -- and the tree refuses instead.
            if values.len() < 3 {
                return Err(fail(
                    "CryptAES: Parameter #3 is required when the first parameter is no Buffer.".to_string(),
                    line,
                ));
            }
            let size = the_number_of_the_fork(rt, values, 1);
            if size < 0 {
                return Err(fail("CryptAES: the size of the memory is negative.".to_string(), line));
            }
            let size = size as usize;
            let bytes = if let Value::Text(text) = &first
                && first.to_number_strict().is_err()
            {
                // "the memory of the text": the fork reads the units of the
                // string itself, and reads past them when the size is longer.
                let bytes = the_bytes_of_a_text(text);
                if size > bytes.len() {
                    return Err(fail(
                        format!(
                            "CryptAES: the text holds {} bytes and the size says {size}.",
                            bytes.len()
                        ),
                        line,
                    ));
                }
                bytes[..size].to_vec()
            } else {
                let Some(address) = the_address_of(&first) else {
                    return Err(fail(
                        format!(
                            "CryptAES: Parameter #1 requires a Number or an Object, but received {}.",
                            the_kind_of(&first)
                        ),
                        line,
                    ));
                };
                if address <= 0 {
                    return Err(fail("CryptAES: the address is zero.".to_string(), line));
                }
                the_bytes_at(rt, address, Some(size), "CryptAES", line)?
            };
            (bytes, 2)
        }
    };
    let password = the_value_at(rt, values, index_of_the_password).to_text();
    // `ParamIndexToOptionalBOOL(2, TRUE)` and `ParamIndexToOptionalInt(3, 256)`:
    // the truth of the v2, and a text that is no number is zero.
    let encrypt = match the_argument(values, index_of_the_password + 1) {
        Value::Unset => true,
        raw => the_value_of(rt, &raw).truthy(),
    };
    let algorithm = match the_argument(values, index_of_the_password + 2) {
        Value::Unset => 256,
        _ => the_number_of_the_fork(rt, values, index_of_the_password + 2) as u32,
    };
    let answer = rt
        .desktop()
        .crypt_aes(&mut data, &password, encrypt, algorithm)
        .map_err(|reason| fail(reason, line))?;
    let Some(size) = answer else {
        return Ok(Value::Text(String::new().into()));
    };
    let size = size as usize;
    if size > data.len() {
        // The fork answers a `Buffer` whose size is a number the failed
        // decryption left, over memory that is shorter than that size.
        return Err(fail(
            format!(
                "CryptAES: the cipher answered a size of {size} bytes and the memory it was given holds {}; the fork would answer a Buffer that reads past its memory.",
                data.len()
            ),
            line,
        ));
    }
    Ok(crate::classes::buffer::of_bytes(data[..size].to_vec()))
}

/// `ObjDump(Object, OutputVar [, Mode, Password])`, or
/// `ObjDump(FilePath, Object [, Mode, Password])`, under the h1: the size
/// of the dump. `ObjDump(Object [, Password])` under the h2: the `Buffer` of
/// the dump.
///
/// The modes above 1 ask for the compressed container of the fork, and the
/// password that goes with it is the one of its cipher; a password is ignored
/// when the mode is not above 1. Under the h2 any second parameter asks for
/// the container, and an empty one is a container without a cipher. Measured
/// on the binaries of the v1-H and of the v2-H.
pub(crate) fn obj_dump(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.dialect().is_the_v1() {
        let first = the_argument(values, 0);
        let (object, path) = match first {
            Value::Object(_) => (first, None),
            // "To write the dump to a file instead, specify the path of the
            // file as the first parameter and the object as the second."
            Value::Text(path) => (the_value_at(rt, values, 1), Some(path.to_string())),
            _ => return Ok(Value::Text(String::new().into())),
        };
        let mode = the_value_at(rt, values, 2);
        let mode = if is_blank(&mode) {
            0
        } else {
            mode.to_number_strict()
                .map(|mode| mode as i64)
                .unwrap_or_else(|_| {
                    // Measured on AHK_H v1.1.37.02-H (`h-v1`): non-numeric Mode
                    // follows C `atoi()` (leading signed integer, defaulting to 0).
                    let text = mode.to_text();
                    let bytes = text.trim_start().as_bytes();
                    let (neg, digits_start) = match bytes.first() {
                        Some(b'-') => (true, 1),
                        Some(b'+') => (false, 1),
                        _ => (false, 0),
                    };
                    let mut acc: i64 = 0;
                    for &b in &bytes[digits_start..] {
                        if !b.is_ascii_digit() {
                            break;
                        }
                        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
                    }
                    if neg { acc.saturating_neg() } else { acc }
                })
        };
        // "1: ... The dumped data will have the same capacity as the
        // object's own buffer." The tree has no capacity of its own for a
        // field of an object, and no address to write.
        if mode == 1 || mode == 3 {
            return Err(fail(
                format!(
                    "ObjDump: the mode {mode} asks for the capacity and the address of an object of the fork, and the tree has no such memory."
                ),
                line,
            ));
        }
        // "2: Compress the dumped data, as with ZipRawMemory()." Every mode
        // above 1 asks for the container, and the mode 2.9 and the text "2"
        // are read as the mode 2.
        let password = if mode > 1 {
            the_password(&the_value_at(rt, values, 3))
        } else {
            // "Password: If Mode includes 2 ... Ignored otherwise."
            None
        };
        let dump = super::objdump::dump(&object, rt, line)
            .map_err(|reason| fail(format!("ObjDump: {reason}"), line))?;
        let dump = if mode > 1 {
            super::objdump::the_container(&dump, password.as_deref(), rt)
                .map_err(|reason| fail(format!("ObjDump: {reason}"), line))?
        } else {
            dump
        };
        if let Some(path) = path {
            // "An existing file is overwritten."
            let _ = a_file_takes_the_bytes(rt, &path, &dump);
            return Ok(Value::Int(dump.len() as i64));
        }
        match values.get(1) {
            // Measured on AHK_H v1.1.37.02-H (`h-v1`): `ObjDump(o)` and
            // `ObjDump(o, "")` return the required dump byte size.
            None | Some(Value::Unset) => return Ok(Value::Int(dump.len() as i64)),
            Some(Value::Text(text)) if text.is_empty() => {
                return Ok(Value::Int(dump.len() as i64));
            }
            Some(target @ (Value::Reference(_) | Value::Int(_))) => {
                if the_bytes_go(rt, target, &dump, "ObjDump", line).is_err() {
                    return Ok(Value::Text(String::new().into()));
                }
            }
            _ => return Ok(Value::Text(String::new().into())),
        }
        return Ok(Value::Int(dump.len() as i64));
    }
    let object = the_value_at(rt, values, 0);
    if !matches!(object, Value::Object(_)) {
        return Err(fail(
            "ObjDump: the first parameter is not an object.".to_string(),
            line,
        ));
    }
    // "If password is an empty string (""), dumped object will be
    // compressed without encryption." Any second parameter asks for the
    // container, and a number in that place is the text of the password.
    let compressed = !matches!(the_argument(values, 1), Value::Unset);
    let password = the_password(&the_value_at(rt, values, 1));
    let dump = super::objdump::dump(&object, rt, line)
        .map_err(|reason| fail(format!("ObjDump: {reason}"), line))?;
    let dump = if compressed {
        super::objdump::the_container(&dump, password.as_deref(), rt)
            .map_err(|reason| fail(format!("ObjDump: {reason}"), line))?
    } else {
        dump
    };
    Ok(crate::classes::buffer::of_bytes(dump))
}

/// `ObjLoad(AddressOrPath [, Password])`: the object of a dump. Under the
/// h1 the answer is the empty text when the file does not exist or cannot
/// be read; under the h2 the reason is raised.
///
/// The second parameter is the password of the compressed container: the
/// fork reads it as a text whenever it is not left out or empty, and a
/// number in that place is the text of the number. It is ignored when the
/// bytes are the plain container. Measured on the binaries of the v1-H and
/// of the v2-H: `ObjLoad(&dump, 48)` is the password `48`, and not a size.
pub(crate) fn obj_load(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let password = the_password(&the_value_at(rt, values, 1));
    let the_v1 = rt.dialect().is_the_v1();
    // The reason of the bytes that are not there is the one of the reader of
    // the file, and it names the call already; the reason of a dump that is
    // not one the tree can read is the one of the module, and the name of the
    // call is added to it here.
    let loaded = match the_dump(rt, values, "ObjLoad", line) {
        Ok(bytes) => {
            let plain = if super::objdump::is_the_container(&bytes) {
                super::objdump::open_the_container(&bytes, password.as_deref(), rt)
            } else {
                Ok(bytes)
            };
            plain
                .and_then(|plain| super::objdump::load(&plain, rt, line))
                .map_err(|reason| format!("ObjLoad: {reason}"))
        }
        Err(reason) => Err(reason),
    };
    match loaded {
        Ok(object) => Ok(object),
        Err(_) if the_v1 => Ok(Value::Text(String::new().into())),
        Err(reason) => Err(fail(reason, line)),
    }
}


