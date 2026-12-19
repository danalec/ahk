//! Native `#![no_std]` implementation of the AHK_H `SevenZip` class and
//! function (`h1` and `h2`).
//!
//! Uses [`super::sevenz_format`] for `.7z` archives, [`super::zip`] for `.zip`
//! and `.gz` archives, [`crate::crc32`] for CRC32 hashing, and
//! [`crate::desktop::Desktop`] for all file and directory I/O — with zero
//! external crates or host DLLs.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::classes::{array, buffer, object};
use crate::crc32::crc32;
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, TypeName, Value, requires};

use super::archive::{
    a_file_takes_the_bytes, the_bytes_go, the_parts_of_a_name, the_stamp_of_now,
    the_time_and_the_attributes, under,
};
use super::sevenz_format::{self, SevenZEntry};
use super::zip::{self, Archive, TZIP_OPTION_GZIP};

// Hidden instance property keys (leading `\u{1}` keeps them out of script space).
const THE_HWND: &str = "\u{1}sevenzip hwnd";
const THE_PASSWORD: &str = "\u{1}sevenzip password";
const THE_LAST_ERROR: &str = "\u{1}sevenzip last_error";
const THE_CP: &str = "\u{1}sevenzip cp";
const THE_UNICODE: &str = "\u{1}sevenzip unicode";

/// Prototype/instance member names exposed to reflection (`OwnProps`, `names`).
const NAMES: &[&str] = &[
    "hwnd",
    "lib",
    "add",
    "update",
    "autozip",
    "extract",
    "extractmem",
    "extractmemex",
    "extractroot",
    "test",
    "check",
    "delete",
    "rename",
    "list",
    "open",
    "close",
    "findfirst",
    "findnext",
    "getfilecount",
    "getfilename",
    "getoriginalsize",
    "getoriginalsizeex",
    "getcompressedsize",
    "getcompressedsizeex",
    "getcrc",
    "getmethod",
    "getattribute",
    "getdate",
    "gettime",
    "getratio",
    "getarcfilename",
    "getarcoriginalsize",
    "getarcoriginalsizeex",
    "getarccompressedsize",
    "getarccompressedsizeex",
    "getarcfilesize",
    "getarcfilesizeex",
    "getarcratio",
    "gettype",
    "hash",
    "cmd",
    "arraytolist",
    "setdefaultpassword",
    "getdefaultpassword",
    "getversion",
    "getsubversion",
    "getlasterror",
    "getrunning",
    "issfxfile",
    "getcp",
    "setcp",
    "setunicodemode",
    "benchmark",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchiveKind {
    Zip = 1,
    SevenZ = 2,
    Gzip = 3,
}

#[derive(Debug, Clone)]
pub(crate) struct ArcEntryMeta {
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) compressed: u64,
    pub(crate) crc: u32,
    pub(crate) method: String,
    pub(crate) attributes: u32,
    pub(crate) date: u16,
    pub(crate) time: u16,
    pub(crate) is_dir: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct OpenHandle {
    arc_path: String,
    arc_file_size: u64,
    arc_type: i64,
    entries: Vec<ArcEntryMeta>,
    cursor: Option<usize>,
    pattern: String,
}

#[derive(Debug, Clone)]
struct LoadedEntry {
    meta: ArcEntryMeta,
    data: Vec<u8>,
    when: String,
}

pub(crate) fn names() -> Vec<&'static str> {
    NAMES.to_vec()
}

fn fail(message: String, line: u32) -> RuntimeError {
    RuntimeError { message, line }
}

fn fail_rt(message: String, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError { message, line })
}

// -- Object state helpers ---------------------------------------------------------

fn make_instance(arguments: &[Value], rt: &Runtime<'_>, line: u32) -> Result<Value, RuntimeError> {
    let hwnd = match arguments.first() {
        None | Some(Value::Unset) => 0,
        Some(value) => value.to_number_strict().map_err(|_| {
            fail(
                requires(1, "SevenZip", TypeName::Number, value),
                line,
            )
        })? as i64,
    };
    let _ = rt;
    let instance = object("sevenzip");
    if let Value::Object(ref obj) = instance {
        let mut borrow = obj.borrow_mut();
        borrow.put(THE_HWND, Value::Int(hwnd));
        borrow.put(THE_PASSWORD, Value::Text(String::new().into()));
        borrow.put(THE_LAST_ERROR, Value::Int(0));
        borrow.put(THE_CP, Value::Int(65001));
        borrow.put(THE_UNICODE, Value::Int(1));
    }
    Ok(instance)
}

/// Entrypoint when `SevenZip([Hwnd])` is invoked in `h1` as a built-in function.
pub(crate) fn builtin_call(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    make_instance(values, rt, line)
}

/// Entrypoint when `SevenZip([Hwnd])` is constructed as a `Class` in `h2`.
pub(crate) fn construct(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    make_instance(arguments, rt, line).map_err(RuntimeFailure::Error)
}

fn read_int_prop(this: &Value, key: &str, default: i64) -> i64 {
    let Value::Object(obj) = this else {
        return default;
    };
    match obj.borrow().value_of(key) {
        Some(Value::Int(n)) => n,
        _ => default,
    }
}

fn read_text_prop(this: &Value, key: &str) -> String {
    let Value::Object(obj) = this else {
        return String::new();
    };
    match obj.borrow().value_of(key) {
        Some(Value::Text(t)) => t.to_string(),
        _ => String::new(),
    }
}

fn write_prop(this: &Value, key: &str, value: Value) {
    if let Value::Object(obj) = this {
        obj.borrow_mut().put(key, value);
    }
}

fn set_last_error(this: &Value, code: i64) {
    write_prop(this, THE_LAST_ERROR, Value::Int(code));
}

fn effective_password(this: &Value, explicit: Option<&Value>) -> Option<String> {
    if let Some(value) = explicit
        && !matches!(value, Value::Unset)
    {
        let text = value.to_text();
        if !text.is_empty() {
            return Some(text);
        }
    }
    let default = read_text_prop(this, THE_PASSWORD);
    if default.is_empty() {
        None
    } else {
        Some(default)
    }
}

fn arg_text(values: &[Value], index: usize) -> Option<String> {
    match values.get(index) {
        None | Some(Value::Unset) => None,
        Some(value) => Some(value.to_text()),
    }
}

fn arg_int(values: &[Value], index: usize, default: i64) -> i64 {
    match values.get(index) {
        None | Some(Value::Unset) => default,
        Some(value) => value.to_number_strict().map(|n| n as i64).unwrap_or(default),
    }
}

fn need_arg<'a>(values: &'a [Value], index: usize, name: &str, line: u32) -> Result<&'a Value, RuntimeFailure> {
    match values.get(index) {
        None | Some(Value::Unset) => Err(fail_rt(
            format!("SevenZip.{name}: too few parameters passed to function."),
            line,
        )),
        Some(value) => Ok(value),
    }
}

// -- Property accessors -----------------------------------------------------------

pub(crate) fn property(
    name: &str,
    this: &Value,
    _rt: &mut Runtime<'_>,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    match name.to_ascii_lowercase().as_str() {
        "hwnd" => Some(Ok(Value::Int(read_int_prop(this, THE_HWND, 0)))),
        "lib" => Some(Ok(Value::Text("native-rust-no_std".into()))),
        _ => None,
    }
}

pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    _rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    match name.to_ascii_lowercase().as_str() {
        "hwnd" => match value.to_number_strict() {
            Ok(n) => {
                let id = n as i64;
                write_prop(this, THE_HWND, Value::Int(id));
                Some(Ok(()))
            }
            Err(_) => Some(Err(fail_rt(
                requires(1, "SevenZip.hwnd", TypeName::Number, &value),
                line,
            ))),
        },
        _ => None,
    }
}

// -- Path, wildcard & archive format helpers --------------------------------------

fn split_dir_and_name(path: &str) -> (&str, &str) {
    match path.rfind(['/', '\\']) {
        Some(pos) => (&path[..pos], &path[pos + 1..]),
        None => ("", path),
    }
}

fn has_wildcards(s: &str) -> bool {
    s.contains('*') || s.contains('?')
}

fn normalize_archive_name(name: &str) -> String {
    let mut normalized = name.replace('\\', "/");
    while normalized.starts_with("./") {
        normalized = normalized[2..].to_string();
    }
    normalized.trim_start_matches('/').to_string()
}

fn strip_dir_component(name: &str) -> &str {
    let (_, file) = split_dir_and_name(name);
    file
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() || pattern == "*" || pattern == "*.*" {
        return true;
    }
    let p: Vec<char> = pattern.chars().map(|c| c.to_ascii_lowercase()).collect();
    let t: Vec<char> = text.chars().map(|c| c.to_ascii_lowercase()).collect();
    wildcard_slice(&p, &t)
}

fn wildcard_slice(p: &[char], t: &[char]) -> bool {
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, ti));
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn detect_kind_from_path(path: &str) -> ArchiveKind {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        ArchiveKind::Zip
    } else if lower.ends_with(".gz") || lower.ends_with(".gzip") {
        ArchiveKind::Gzip
    } else {
        ArchiveKind::SevenZ
    }
}

fn detect_kind(bytes: &[u8], path: &str) -> ArchiveKind {
    if sevenz_format::is_7z_magic(bytes) {
        ArchiveKind::SevenZ
    } else if bytes.len() >= 2 && bytes[0] == 0x1F && bytes[1] == 0x8B {
        ArchiveKind::Gzip
    } else if bytes.len() >= 4 && bytes[0] == 0x50 && bytes[1] == 0x4B {
        ArchiveKind::Zip
    } else {
        detect_kind_from_path(path)
    }
}

fn ensure_dir_chain(rt: &mut Runtime<'_>, dir: &str) -> Result<(), String> {
    #[cfg(windows)]
    const SEP: char = '\\';
    #[cfg(not(windows))]
    const SEP: char = '/';

    if dir.is_empty() {
        return Ok(());
    }
    let mut current = String::new();
    let mut parts = dir.split(['/', '\\']).peekable();
    // Preserve UNC prefix `\\server\share` on Windows or leading `/` on Unix.
    if dir.starts_with("\\\\") || dir.starts_with("//") {
        current.push(SEP);
        current.push(SEP);
        let _ = parts.next();
        let _ = parts.next();
        if let Some(server) = parts.next() {
            current.push_str(server);
            if let Some(share) = parts.next() {
                current.push(SEP);
                current.push_str(share);
            }
        }
    } else if dir.starts_with(['/', '\\']) {
        current.push(SEP);
    }
    for part in parts {
        if part.is_empty() {
            continue;
        }
        if current.is_empty() || current.ends_with(SEP) {
            current.push_str(part);
        } else {
            current.push(SEP);
            current.push_str(part);
        }
        // Drive letter alone (`C:`) should not call create_dir.
        if current.len() == 2 && current.as_bytes()[1] == b':' {
            continue;
        }
        let _ = rt.desktop().create_dir(&current);
    }
    Ok(())
}

fn ensure_parent_dir(rt: &mut Runtime<'_>, path: &str) -> Result<(), String> {
    let (dir, _) = split_dir_and_name(path);
    ensure_dir_chain(rt, dir)
}

fn read_file_bytes(rt: &mut Runtime<'_>, path: &str) -> Result<Vec<u8>, String> {
    rt.desktop().read_the_bytes_of_a_file(path)
}

fn load_archive(
    rt: &mut Runtime<'_>,
    path: &str,
    password: Option<&str>,
    extract_payloads: bool,
) -> Result<(ArchiveKind, u64, Vec<LoadedEntry>), String> {
    let bytes = read_file_bytes(rt, path)?;
    let file_size = bytes.len() as u64;
    let kind = detect_kind(&bytes, path);
    match kind {
        ArchiveKind::SevenZ => {
            if password.is_some() && !sevenz_format::is_7z_magic(&bytes) {
                return Err("not a valid 7z archive".to_string());
            }
            let archive = sevenz_format::read_7z(&bytes)?;
            let now = the_stamp_of_now(rt);
            let mut out = Vec::with_capacity(archive.items.len());
            for (idx, item) in archive.items.iter().enumerate() {
                let data = if extract_payloads {
                    archive.extract(idx)?
                } else {
                    Vec::new()
                };
                out.push(LoadedEntry {
                    meta: ArcEntryMeta {
                        name: item.name.clone(),
                        size: item.size,
                        compressed: item.compressed,
                        crc: item.crc,
                        method: item.method.clone(),
                        attributes: item.attributes,
                        date: 0,
                        time: 0,
                        is_dir: item.is_dir,
                    },
                    data,
                    when: now.clone(),
                });
            }
            Ok((kind, file_size, out))
        }
        ArchiveKind::Zip | ArchiveKind::Gzip => {
            let archive = zip::read(&bytes)?;
            let mut out = Vec::with_capacity(archive.items.len());
            for (idx, item) in archive.items.iter().enumerate() {
                let is_dir = item.name.ends_with('/')
                    || item.name.ends_with('\\')
                    || (item.attributes & 0x10) != 0;
                let data = if extract_payloads && !is_dir {
                    archive.extract(idx, password)?
                } else {
                    Vec::new()
                };
                out.push(LoadedEntry {
                    meta: ArcEntryMeta {
                        name: item.name.clone(),
                        size: item.size as u64,
                        compressed: item.compressed as u64,
                        crc: item.crc,
                        method: if item.compressed == item.size {
                            "Store".to_string()
                        } else {
                            "Deflate".to_string()
                        },
                        attributes: item.attributes,
                        date: item.date,
                        time: item.time,
                        is_dir,
                    },
                    data,
                    when: zip::the_text_of_the_time(item.date, item.time),
                });
            }
            Ok((kind, file_size, out))
        }
    }
}

fn write_archive_entries(
    rt: &mut Runtime<'_>,
    path: &str,
    kind: ArchiveKind,
    entries: &[LoadedEntry],
    password: Option<&str>,
    level: u8,
) -> Result<(), String> {
    let encoded = match kind {
        ArchiveKind::SevenZ => {
            let sz_entries: Vec<SevenZEntry> = entries
                .iter()
                .map(|e| SevenZEntry {
                    name: normalize_archive_name(&e.meta.name),
                    data: e.data.clone(),
                    is_dir: e.meta.is_dir,
                    attributes: e.meta.attributes,
                })
                .collect();
            sevenz_format::write_7z(&sz_entries, level)?
        }
        ArchiveKind::Zip | ArchiveKind::Gzip => {
            let mut archive = Archive::new();
            archive.set_level(level);
            if kind == ArchiveKind::Gzip {
                archive.set_options(TZIP_OPTION_GZIP)?;
            }
            if let Some(pw) = password {
                archive.set_password(pw);
            }
            for entry in entries {
                let name = normalize_archive_name(&entry.meta.name);
                let when = if entry.when.len() >= 14 {
                    entry.when.clone()
                } else {
                    the_stamp_of_now(rt)
                };
                if entry.meta.is_dir {
                    archive.add_folder(&name)?;
                } else {
                    archive.add(&name, entry.data.clone(), &when, entry.meta.attributes)?;
                }
            }
            archive.finish()?
        }
    };
    ensure_parent_dir(rt, path)?;
    a_file_takes_the_bytes(rt, path, &encoded)
}

// -- Input spec parsing & file collection -----------------------------------------

fn tokenize_spec(spec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for line in spec.split(['\n', '\r', '|']) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
            tokens.push(trimmed[1..trimmed.len() - 1].to_string());
        } else {
            tokens.push(trimmed.to_string());
        }
    }
    tokens
}

fn split_cli_tokens(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in cmd.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    out.push(core::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn collect_input_specs(values: &[Value], index: usize) -> Vec<String> {
    let Some(val) = values.get(index) else {
        return Vec::new();
    };
    if matches!(val, Value::Unset) {
        return Vec::new();
    }
    if let Value::Object(obj) = val
        && obj.borrow().class == "array"
    {
        let items = array::the_items(val);
        return items.into_iter().map(|v| v.to_text()).collect();
    }
    tokenize_spec(&val.to_text())
}

fn relative_from(root: &str, full: &str) -> String {
    let root_norm = root.replace('\\', "/");
    let full_norm = full.replace('\\', "/");
    let root_trimmed = root_norm.trim_end_matches('/');
    if full_norm.len() > root_trimmed.len()
        && full_norm[..root_trimmed.len()].eq_ignore_ascii_case(root_trimmed)
        && full_norm.as_bytes()[root_trimmed.len()] == b'/'
    {
        full_norm[root_trimmed.len() + 1..].to_string()
    } else {
        strip_dir_component(full).to_string()
    }
}

fn collect_files(
    rt: &mut Runtime<'_>,
    specs: &[String],
    recursive: bool,
) -> Result<Vec<LoadedEntry>, String> {
    let mut collected = Vec::new();
    for spec in specs {
        let raw = spec.trim();
        if raw.is_empty() || raw.starts_with('-') {
            continue;
        }
        if has_wildcards(raw) {
            let (dir, pattern) = split_dir_and_name(raw);
            let search_dir = if dir.is_empty() {
                rt.desktop().working_directory().unwrap_or_default()
            } else {
                dir.to_string()
            };
            let mode = if recursive { "FR" } else { "F" };
            let listed = rt.desktop().list_files(&search_dir, "*", mode)?;
            for item in listed {
                let (_, fname) = split_dir_and_name(&item);
                if wildcard_match(pattern, fname) {
                    let bytes = read_file_bytes(rt, &item)?;
                    let (when, attributes) = the_time_and_the_attributes(rt, &item);
                    let arc_name = relative_from(&search_dir, &item);
                    collected.push(LoadedEntry {
                        meta: ArcEntryMeta {
                            name: normalize_archive_name(&arc_name),
                            size: bytes.len() as u64,
                            compressed: bytes.len() as u64,
                            crc: crc32(&bytes),
                            method: "Deflate".to_string(),
                            attributes,
                            date: 0,
                            time: 0,
                            is_dir: false,
                        },
                        data: bytes,
                        when,
                    });
                }
            }
            continue;
        }
        // Try reading as a file first.
        match read_file_bytes(rt, raw) {
            Ok(bytes) => {
                let (when, attributes) = the_time_and_the_attributes(rt, raw);
                let (_, fname) = split_dir_and_name(raw);
                collected.push(LoadedEntry {
                    meta: ArcEntryMeta {
                        name: normalize_archive_name(fname),
                        size: bytes.len() as u64,
                        compressed: bytes.len() as u64,
                        crc: crc32(&bytes),
                        method: "Deflate".to_string(),
                        attributes,
                        date: 0,
                        time: 0,
                        is_dir: false,
                    },
                    data: bytes,
                    when,
                });
            }
            Err(file_err) => {
                // Check if it is a directory to walk.
                match rt.desktop().list_files(raw, "*", "FR") {
                    Ok(items) => {
                        let (_, base_name) = split_dir_and_name(raw.trim_end_matches(['/', '\\']));
                        for item in items {
                            let bytes = read_file_bytes(rt, &item)?;
                            let (when, attributes) = the_time_and_the_attributes(rt, &item);
                            let rel = relative_from(raw, &item);
                            let arc_name = if base_name.is_empty() {
                                rel
                            } else {
                                format!("{base_name}/{rel}")
                            };
                            collected.push(LoadedEntry {
                                meta: ArcEntryMeta {
                                    name: normalize_archive_name(&arc_name),
                                    size: bytes.len() as u64,
                                    compressed: bytes.len() as u64,
                                    crc: crc32(&bytes),
                                    method: "Deflate".to_string(),
                                    attributes,
                                    date: 0,
                                    time: 0,
                                    is_dir: false,
                                },
                                data: bytes,
                                when,
                            });
                        }
                    }
                    Err(_) => return Err(file_err),
                }
            }
        }
    }
    Ok(collected)
}

fn entry_matches_filters(name: &str, filters: &[String]) -> bool {
    if filters.is_empty() {
        return true;
    }
    let norm = normalize_archive_name(name);
    let leaf = strip_dir_component(&norm);
    filters
        .iter()
        .any(|pat| wildcard_match(pat, &norm) || wildcard_match(pat, leaf))
}

fn apply_flags(
    specs: &[String],
    kind: &mut ArchiveKind,
    level: &mut u8,
    recursive: &mut bool,
    password: &mut Option<String>,
) {
    for tok in specs {
        let lower = tok.to_ascii_lowercase();
        if lower == "-r" || lower == "-r+" {
            *recursive = true;
        } else if lower == "-tzip" {
            *kind = ArchiveKind::Zip;
        } else if lower == "-t7z" {
            *kind = ArchiveKind::SevenZ;
        } else if lower == "-tgzip" {
            *kind = ArchiveKind::Gzip;
        } else if let Some(rest) = tok.strip_prefix("-p")
            && !rest.is_empty()
        {
            *password = Some(rest.to_string());
        } else if let Some(rest) = lower.strip_prefix("-mx")
            && let Ok(n) = rest.parse::<u8>()
        {
            *level = n.min(9);
        }
    }
}

// -- Core archive operations ------------------------------------------------------

fn op_add(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    specs: &[String],
    explicit_kind: Option<ArchiveKind>,
    explicit_password: Option<&Value>,
    update_existing: bool,
) -> Value {
    let mut kind = explicit_kind.unwrap_or_else(|| detect_kind_from_path(arc_path));
    let mut level = rt.h_zips.borrow().level.min(9);
    let mut recursive = false;
    let mut password = effective_password(this, explicit_password);
    apply_flags(specs, &mut kind, &mut level, &mut recursive, &mut password);

    let mut existing = if update_existing {
        match load_archive(rt, arc_path, password.as_deref(), true) {
            Ok((loaded_kind, _, entries)) => {
                kind = loaded_kind;
                entries
            }
            Err(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };

    let new_entries = match collect_files(rt, specs, recursive) {
        Ok(items) => items,
        Err(reason) => {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
    };
    if new_entries.is_empty() {
        set_last_error(this, 2);
        return Value::Text("Error: no matching files found.".into());
    }
    for entry in new_entries {
        if let Some(pos) = existing
            .iter()
            .position(|e| e.meta.name.eq_ignore_ascii_case(&entry.meta.name))
        {
            existing[pos] = entry;
        } else {
            existing.push(entry);
        }
    }

    match write_archive_entries(rt, arc_path, kind, &existing, password.as_deref(), level) {
        Ok(()) => {
            set_last_error(this, 0);
            Value::Text("Everything is Ok".into())
        }
        Err(reason) => {
            set_last_error(this, 2);
            Value::Text(format!("Error: {reason}").into())
        }
    }
}

fn op_extract(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    out_dir: &str,
    strip_dirs: bool,
    filters: &[String],
    explicit_password: Option<&Value>,
) -> Value {
    let password = effective_password(this, explicit_password);
    let (_, _, entries) = match load_archive(rt, arc_path, password.as_deref(), true) {
        Ok(parsed) => parsed,
        Err(reason) => {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
    };
    let clean_filters: Vec<String> = filters
        .iter()
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .cloned()
        .collect();
    if let Err(reason) = ensure_dir_chain(rt, out_dir) {
        set_last_error(this, 2);
        return Value::Text(format!("Error: {reason}").into());
    }
    for entry in entries {
        if !entry_matches_filters(&entry.meta.name, &clean_filters) {
            continue;
        }
        let parts = match the_parts_of_a_name(&entry.meta.name) {
            Ok(parts) => parts,
            Err(reason) => {
                set_last_error(this, 2);
                return Value::Text(format!("Error: {reason}").into());
            }
        };
        if parts.is_empty() {
            continue;
        }
        let mut dest = out_dir.to_string();
        if strip_dirs {
            if !entry.meta.is_dir {
                dest = under(&dest, parts[parts.len() - 1]);
            }
        } else {
            for part in &parts {
                dest = under(&dest, part);
            }
        }
        if entry.meta.is_dir {
            let _ = ensure_dir_chain(rt, &dest);
            continue;
        }
        if let Err(reason) = ensure_parent_dir(rt, &dest) {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
        if let Err(reason) = a_file_takes_the_bytes(rt, &dest, &entry.data) {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
        if (entry.meta.attributes & 0x01) != 0 {
            let _ = rt
                .desktop()
                .set_file_attributes(&dest, &[String::from("R")]);
        }
    }
    set_last_error(this, 0);
    Value::Text("Everything is Ok".into())
}

fn op_extract_mem(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    entry_spec: Option<&str>,
    targets: (Option<&Value>, Option<&Value>, Option<&Value>),
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let (target, out_size_ref, explicit_password) = targets;
    let password = effective_password(this, explicit_password);
    let (_, _, entries) = match load_archive(rt, arc_path, password.as_deref(), true) {
        Ok(parsed) => parsed,
        Err(reason) => {
            set_last_error(this, 2);
            return Ok(Value::Text(format!("Error: {reason}").into()));
        }
    };
    let found = entries.into_iter().find(|e| {
        !e.meta.is_dir
            && match entry_spec {
                None | Some("") | Some("*") => true,
                Some(pat) => entry_matches_filters(&e.meta.name, &[pat.to_string()]),
            }
    });
    let Some(entry) = found else {
        set_last_error(this, 2);
        return Ok(Value::Int(0));
    };
    let data = entry.data;
    set_last_error(this, 0);

    let Some(dest) = target else {
        return if rt.dialect().is_the_v1() {
            let text = String::from_utf8_lossy(&data).into_owned();
            Ok(Value::Text(text.into()))
        } else {
            Ok(buffer::of_bytes(data))
        };
    };

    if matches!(dest, Value::Unset) {
        return Ok(buffer::of_bytes(data));
    }

    let size = data.len() as i64;
    if let Value::Object(obj) = dest {
        if let Some(Value::Bytes(cell)) = obj.borrow().value_of(buffer::STATE) {
            *cell.borrow_mut() = data;
        } else {
            return Err(fail_rt(
                "SevenZip.ExtractMem: target object is not a Buffer.".to_string(),
                line,
            ));
        }
    } else if let Value::Reference(reference) = dest {
        if !rt.dialect().is_the_v1() {
            if let Some(Value::Object(obj)) = rt.read_reference(reference)
                && let Some(Value::Bytes(cell)) = obj.borrow().value_of(buffer::STATE)
            {
                *cell.borrow_mut() = data;
            } else {
                rt.write_reference(dest, buffer::of_bytes(data));
            }
        } else {
            the_bytes_go(rt, dest, &data, "SevenZip.ExtractMem", line)
                .map_err(RuntimeFailure::Error)?;
        }
    } else {
        the_bytes_go(rt, dest, &data, "SevenZip.ExtractMem", line)
            .map_err(RuntimeFailure::Error)?;
    }

    if let Some(size_ref) = out_size_ref
        && matches!(size_ref, Value::Reference(_))
    {
        rt.write_reference(size_ref, Value::Int(size));
    }
    Ok(Value::Int(size))
}

fn op_test(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    explicit_password: Option<&Value>,
) -> Value {
    let password = effective_password(this, explicit_password);
    match load_archive(rt, arc_path, password.as_deref(), true) {
        Ok((_, _, _)) => {
            set_last_error(this, 0);
            Value::Text("Everything is Ok".into())
        }
        Err(reason) => {
            set_last_error(this, 2);
            Value::Text(format!("Error: {reason}").into())
        }
    }
}

fn op_list(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    explicit_password: Option<&Value>,
) -> Value {
    let password = effective_password(this, explicit_password);
    let (_, _, entries) = match load_archive(rt, arc_path, password.as_deref(), false) {
        Ok(parsed) => parsed,
        Err(reason) => {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
    };
    set_last_error(this, 0);
    let mut lines = Vec::with_capacity(entries.len());
    for e in entries {
        let attr = if e.meta.is_dir { "D" } else { "A" };
        lines.push(format!(
            "{} {:>10} {:>10}  {}",
            attr, e.meta.size, e.meta.compressed, e.meta.name
        ));
    }
    Value::Text(lines.join("\n").into())
}

fn op_delete(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    filters: &[String],
    explicit_password: Option<&Value>,
) -> Value {
    let password = effective_password(this, explicit_password);
    let (kind, _, entries) = match load_archive(rt, arc_path, password.as_deref(), true) {
        Ok(parsed) => parsed,
        Err(reason) => {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
    };
    let clean_filters: Vec<String> = filters
        .iter()
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .cloned()
        .collect();
    let kept: Vec<LoadedEntry> = entries
        .into_iter()
        .filter(|e| !entry_matches_filters(&e.meta.name, &clean_filters))
        .collect();
    let level = rt.h_zips.borrow().level.min(9);
    match write_archive_entries(rt, arc_path, kind, &kept, password.as_deref(), level) {
        Ok(()) => {
            set_last_error(this, 0);
            Value::Text("Everything is Ok".into())
        }
        Err(reason) => {
            set_last_error(this, 2);
            Value::Text(format!("Error: {reason}").into())
        }
    }
}

fn op_rename(
    this: &Value,
    rt: &mut Runtime<'_>,
    arc_path: &str,
    pairs: Vec<(String, String)>,
    explicit_password: Option<&Value>,
) -> Value {
    let password = effective_password(this, explicit_password);
    let (kind, _, mut entries) = match load_archive(rt, arc_path, password.as_deref(), true) {
        Ok(parsed) => parsed,
        Err(reason) => {
            set_last_error(this, 2);
            return Value::Text(format!("Error: {reason}").into());
        }
    };
    let mut changed = false;
    for (old_name, new_name) in &pairs {
        let old_norm = normalize_archive_name(old_name);
        let new_norm = normalize_archive_name(new_name);
        for entry in &mut entries {
            if normalize_archive_name(&entry.meta.name).eq_ignore_ascii_case(&old_norm) {
                entry.meta.name = new_norm.clone();
                changed = true;
            }
        }
    }
    if !changed {
        set_last_error(this, 2);
        return Value::Text("Error: no matching entry to rename.".into());
    }
    let level = rt.h_zips.borrow().level.min(9);
    match write_archive_entries(rt, arc_path, kind, &entries, password.as_deref(), level) {
        Ok(()) => {
            set_last_error(this, 0);
            Value::Text("Everything is Ok".into())
        }
        Err(reason) => {
            set_last_error(this, 2);
            Value::Text(format!("Error: {reason}").into())
        }
    }
}

// -- Open-archive cursor helpers --------------------------------------------------

fn get_open_handle(rt: &Runtime<'_>, handle_val: i64) -> Option<usize> {
    if handle_val <= 0 {
        return None;
    }
    let zips = rt.h_zips.borrow();
    match zips.sevenz_handles.get(handle_val as usize - 1) {
        Some(Some(_)) => Some(handle_val as usize - 1),
        _ => None,
    }
}

fn read_handle_arg(values: &[Value], name: &str, line: u32) -> Result<i64, RuntimeFailure> {
    let val = need_arg(values, 0, name, line)?;
    val.to_number_strict()
        .map(|n| n as i64)
        .map_err(|_| fail_rt(requires(1, name, TypeName::Number, val), line))
}

fn current_entry(zips: &super::archive::TheZips, idx: usize) -> Option<&ArcEntryMeta> {
    let h = zips.sevenz_handles.get(idx)?.as_ref()?;
    let cur = h.cursor?;
    h.entries.get(cur)
}

fn ratio_percent(compressed: u64, original: u64) -> i64 {
    compressed
        .saturating_mul(100)
        .checked_div(original)
        .map_or(0, |r| r.min(1000) as i64)
}

// -- Method dispatch --------------------------------------------------------------

pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    match method.to_ascii_lowercase().as_str() {
        "add" | "update" => Some(handle_add(
            this,
            arguments,
            rt,
            line,
            method.eq_ignore_ascii_case("update"),
        )),
        "autozip" => Some(handle_autozip(this, arguments, rt, line)),
        "extract" | "extractroot" => Some(handle_extract(
            this,
            arguments,
            rt,
            line,
            method.eq_ignore_ascii_case("extractroot"),
        )),
        "extractmem" | "extractmemex" => Some(handle_extract_mem(this, arguments, rt, line)),
        "test" | "check" => Some(handle_test(this, arguments, rt, line)),
        "delete" => Some(handle_delete(this, arguments, rt, line)),
        "rename" => Some(handle_rename(this, arguments, rt, line)),
        "list" => Some(handle_list(this, arguments, rt, line)),
        "open" => Some(handle_open(this, arguments, rt, line)),
        "close" => Some(handle_close(this, arguments, rt, line)),
        "findfirst" => Some(handle_find_first(this, arguments, rt, line)),
        "findnext" => Some(handle_find_next(this, arguments, rt, line)),
        "getfilecount" => Some(handle_get_file_count(this, arguments, rt, line)),
        "getfilename" => Some(handle_entry_text(arguments, rt, line, "GetFileName", |e| {
            e.name.clone()
        })),
        "getmethod" => Some(handle_entry_text(arguments, rt, line, "GetMethod", |e| {
            e.method.clone()
        })),
        "getoriginalsize" | "getoriginalsizeex" => {
            Some(handle_entry_int(arguments, rt, line, "GetOriginalSize", |e| {
                e.size as i64
            }))
        }
        "getcompressedsize" | "getcompressedsizeex" => {
            Some(handle_entry_int(arguments, rt, line, "GetCompressedSize", |e| {
                e.compressed as i64
            }))
        }
        "getcrc" => Some(handle_entry_int(arguments, rt, line, "GetCRC", |e| {
            e.crc as i64
        })),
        "getattribute" => Some(handle_entry_int(arguments, rt, line, "GetAttribute", |e| {
            e.attributes as i64
        })),
        "getdate" => Some(handle_entry_int(arguments, rt, line, "GetDate", |e| {
            e.date as i64
        })),
        "gettime" => Some(handle_entry_int(arguments, rt, line, "GetTime", |e| {
            e.time as i64
        })),
        "getratio" => Some(handle_entry_int(arguments, rt, line, "GetRatio", |e| {
            ratio_percent(e.compressed, e.size)
        })),
        "getarcfilename" => Some(handle_arc_text(arguments, rt, line, "GetArcFileName", |h| {
            h.arc_path.clone()
        })),
        "getarcoriginalsize" | "getarcoriginalsizeex" => {
            Some(handle_arc_int(arguments, rt, line, "GetArcOriginalSize", |h| {
                h.entries.iter().map(|e| e.size).sum::<u64>() as i64
            }))
        }
        "getarccompressedsize" | "getarccompressedsizeex" => {
            Some(handle_arc_int(arguments, rt, line, "GetArcCompressedSize", |h| {
                h.entries.iter().map(|e| e.compressed).sum::<u64>() as i64
            }))
        }
        "getarcfilesize" | "getarcfilesizeex" => {
            Some(handle_arc_int(arguments, rt, line, "GetArcFileSize", |h| {
                h.arc_file_size as i64
            }))
        }
        "getarcratio" => Some(handle_arc_int(arguments, rt, line, "GetArcRatio", |h| {
            let orig: u64 = h.entries.iter().map(|e| e.size).sum();
            let comp: u64 = h.entries.iter().map(|e| e.compressed).sum();
            ratio_percent(comp, orig)
        })),
        "gettype" => Some(handle_get_type(arguments, rt, line)),
        "hash" => Some(handle_hash(arguments, rt, line)),
        "cmd" => Some(handle_cmd(this, arguments, rt, line)),
        "arraytolist" => Some(handle_array_to_list(arguments, line)),
        "setdefaultpassword" => Some(handle_set_default_password(this, arguments)),
        "getdefaultpassword" => Some(Ok(Value::Text(read_text_prop(this, THE_PASSWORD).into()))),
        "getversion" => Some(Ok(Value::Int(if rt.dialect().is_the_v1() {
            1900
        } else {
            2107
        }))),
        "getsubversion" => Some(Ok(Value::Int(1))),
        "getlasterror" => Some(Ok(Value::Int(read_int_prop(this, THE_LAST_ERROR, 0)))),
        "getrunning" => Some(Ok(Value::Int(0))),
        "issfxfile" => Some(handle_is_sfx_file(arguments, rt, line)),
        "getcp" => Some(Ok(Value::Int(read_int_prop(this, THE_CP, 65001)))),
        "setcp" => Some(handle_set_cp(this, arguments, line)),
        "setunicodemode" => Some(handle_set_unicode(this, arguments)),
        "benchmark" => Some(Ok(Value::Text("0".into()))),
        _ => None,
    }
}

fn handle_add(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
    update_existing: bool,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Add", line)?.to_text();
    let specs = collect_input_specs(arguments, 1);
    let compress_type = arguments
        .get(3)
        .and_then(|v| v.to_number_strict().ok())
        .map(|n| match n as i64 {
            1 => ArchiveKind::Zip,
            2 => ArchiveKind::Gzip,
            _ => detect_kind_from_path(&arc_path),
        });
    let explicit_pw = arguments.get(5);
    Ok(op_add(
        this,
        rt,
        &arc_path,
        &specs,
        compress_type,
        explicit_pw,
        update_existing,
    ))
}

fn handle_autozip(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let src = need_arg(arguments, 0, "AutoZip", line)?.to_text();
    let arc_path = match arg_text(arguments, 1) {
        Some(p) if !p.is_empty() => p,
        _ => format!("{}.7z", src.trim_end_matches(['/', '\\'])),
    };
    let explicit_pw = arguments.get(2);
    Ok(op_add(
        this,
        rt,
        &arc_path,
        &[src],
        Some(ArchiveKind::SevenZ),
        explicit_pw,
        false,
    ))
}

fn handle_extract(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
    strip_dirs: bool,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Extract", line)?.to_text();
    let out_dir = arg_text(arguments, 1).unwrap_or_else(|| ".".to_string());
    // Both AHK_H signatures exist in the wild:
    // Extract(arc, outDir [, overwrite, password, files])
    // Extract(arc, outDir, files, password)
    let filters = match arguments.get(4) {
        Some(v) if !matches!(v, Value::Unset) => collect_input_specs(arguments, 4),
        _ => match arguments.get(2) {
            Some(Value::Text(t)) if has_wildcards(t) || t.contains('|') => tokenize_spec(t),
            _ => Vec::new(),
        },
    };
    let explicit_pw = arguments.get(3);
    Ok(op_extract(
        this,
        rt,
        &arc_path,
        &out_dir,
        strip_dirs,
        &filters,
        explicit_pw,
    ))
}

fn handle_extract_mem(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "ExtractMem", line)?.to_text();
    let arg1 = arguments.get(1);
    let arg2 = arguments.get(2);

    // Support both ExtractMem(arc, entry, &outBuf [, pw, &size])
    // and ExtractMem(arc, &outBuf, entry [, pw]) or ExtractMem(arc, entry).
    let (target, entry_opt) = match (arg1, arg2) {
        (Some(Value::Reference(_)) | Some(Value::Object(_)), _) => (arg1, arg2),
        _ => (arg2, arg1),
    };
    let entry_text = entry_opt
        .filter(|v| !matches!(v, Value::Unset))
        .map(Value::to_text);
    op_extract_mem(
        this,
        rt,
        &arc_path,
        entry_text.as_deref(),
        (target, arguments.get(4), arguments.get(3)),
        line,
    )
}

fn handle_test(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Test", line)?.to_text();
    Ok(op_test(this, rt, &arc_path, arguments.get(1)))
}

fn handle_delete(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Delete", line)?.to_text();
    let specs = collect_input_specs(arguments, 1);
    Ok(op_delete(this, rt, &arc_path, &specs, arguments.get(4)))
}

fn handle_rename(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Rename", line)?.to_text();
    let mut pairs = Vec::new();
    if let Some(arg1) = arguments.get(1) {
        if let Some(arg2) = arguments.get(2)
            && !matches!(arg2, Value::Unset)
            && !arg1.to_text().contains('|')
        {
            pairs.push((arg1.to_text(), arg2.to_text()));
        } else {
            let parts = tokenize_spec(&arg1.to_text());
            for [old_name, new_name] in parts.as_chunks::<2>().0 {
                pairs.push((old_name.clone(), new_name.clone()));
            }
        }
    }
    Ok(op_rename(this, rt, &arc_path, pairs, arguments.get(3)))
}

fn handle_list(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "List", line)?.to_text();
    Ok(op_list(this, rt, &arc_path, arguments.get(1)))
}

fn handle_open(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let arc_path = need_arg(arguments, 0, "Open", line)?.to_text();
    let pw = effective_password(this, arguments.get(2));
    let Ok((kind, file_size, loaded)) = load_archive(rt, &arc_path, pw.as_deref(), false) else {
        set_last_error(this, 2);
        return Ok(Value::Int(0));
    };
    set_last_error(this, 0);
    let handle_data = OpenHandle {
        arc_path,
        arc_file_size: file_size,
        arc_type: kind as i64,
        entries: loaded.into_iter().map(|e| e.meta).collect(),
        cursor: None,
        pattern: "*".to_string(),
    };
    let mut zips = rt.h_zips.borrow_mut();
    let slot = zips.sevenz_handles.iter().position(|s| s.is_none());
    let handle_num = match slot {
        Some(idx) => {
            zips.sevenz_handles[idx] = Some(handle_data);
            idx as i64 + 1
        }
        None => {
            zips.sevenz_handles.push(Some(handle_data));
            zips.sevenz_handles.len() as i64
        }
    };
    Ok(Value::Int(handle_num))
}

fn handle_close(
    _this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let h = read_handle_arg(arguments, "Close", line)?;
    if let Some(idx) = get_open_handle(rt, h) {
        rt.h_zips.borrow_mut().sevenz_handles[idx] = None;
    }
    Ok(Value::Int(0))
}

fn handle_find_first(
    _this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let h = read_handle_arg(arguments, "FindFirst", line)?;
    let pattern = arg_text(arguments, 1).unwrap_or_else(|| "*".to_string());
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Int(-1));
    };
    let mut zips = rt.h_zips.borrow_mut();
    let Some(state) = zips.sevenz_handles[idx].as_mut() else {
        return Ok(Value::Int(-1));
    };
    state.pattern = pattern.clone();
    let pos = state
        .entries
        .iter()
        .position(|e| wildcard_match(&pattern, &e.name) || wildcard_match(&pattern, strip_dir_component(&e.name)));
    state.cursor = pos;
    if pos.is_some() {
        Ok(Value::Text(String::new().into()))
    } else {
        Ok(Value::Int(-1))
    }
}

fn handle_find_next(
    _this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let h = read_handle_arg(arguments, "FindNext", line)?;
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Int(-1));
    };
    let mut zips = rt.h_zips.borrow_mut();
    let Some(state) = zips.sevenz_handles[idx].as_mut() else {
        return Ok(Value::Int(-1));
    };
    let start = match state.cursor {
        Some(c) => c + 1,
        None => return Ok(Value::Int(-1)),
    };
    let pattern = state.pattern.clone();
    let pos = state.entries[start..]
        .iter()
        .position(|e| wildcard_match(&pattern, &e.name) || wildcard_match(&pattern, strip_dir_component(&e.name)))
        .map(|rel| start + rel);
    state.cursor = pos;
    if pos.is_some() {
        Ok(Value::Text(String::new().into()))
    } else {
        Ok(Value::Int(-1))
    }
}

fn handle_get_file_count(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let first = need_arg(arguments, 0, "GetFileCount", line)?;
    if let Ok(h) = first.to_number_strict()
        && let Some(idx) = get_open_handle(rt, h as i64)
    {
        let zips = rt.h_zips.borrow();
        if let Some(state) = zips.sevenz_handles[idx].as_ref() {
            return Ok(Value::Int(state.entries.len() as i64));
        }
    }
    let path = first.to_text();
    let pw = effective_password(this, arguments.get(1));
    match load_archive(rt, &path, pw.as_deref(), false) {
        Ok((_, _, entries)) => Ok(Value::Int(entries.len() as i64)),
        Err(_) => Ok(Value::Int(-1)),
    }
}

fn handle_entry_text<F>(
    arguments: &[Value],
    rt: &Runtime<'_>,
    line: u32,
    name: &str,
    extract: F,
) -> Result<Value, RuntimeFailure>
where
    F: FnOnce(&ArcEntryMeta) -> String,
{
    let h = read_handle_arg(arguments, name, line)?;
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Text(String::new().into()));
    };
    let zips = rt.h_zips.borrow();
    match current_entry(&zips, idx) {
        Some(e) => Ok(Value::Text(extract(e).into())),
        None => Ok(Value::Text(String::new().into())),
    }
}

fn handle_entry_int<F>(
    arguments: &[Value],
    rt: &Runtime<'_>,
    line: u32,
    name: &str,
    extract: F,
) -> Result<Value, RuntimeFailure>
where
    F: FnOnce(&ArcEntryMeta) -> i64,
{
    let h = read_handle_arg(arguments, name, line)?;
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Int(-1));
    };
    let zips = rt.h_zips.borrow();
    match current_entry(&zips, idx) {
        Some(e) => Ok(Value::Int(extract(e))),
        None => Ok(Value::Int(-1)),
    }
}

fn handle_arc_text<F>(
    arguments: &[Value],
    rt: &Runtime<'_>,
    line: u32,
    name: &str,
    extract: F,
) -> Result<Value, RuntimeFailure>
where
    F: FnOnce(&OpenHandle) -> String,
{
    let h = read_handle_arg(arguments, name, line)?;
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Text(String::new().into()));
    };
    let zips = rt.h_zips.borrow();
    match zips.sevenz_handles.get(idx).and_then(|s| s.as_ref()) {
        Some(open) => Ok(Value::Text(extract(open).into())),
        None => Ok(Value::Text(String::new().into())),
    }
}

fn handle_arc_int<F>(
    arguments: &[Value],
    rt: &Runtime<'_>,
    line: u32,
    name: &str,
    extract: F,
) -> Result<Value, RuntimeFailure>
where
    F: FnOnce(&OpenHandle) -> i64,
{
    let h = read_handle_arg(arguments, name, line)?;
    let Some(idx) = get_open_handle(rt, h) else {
        return Ok(Value::Int(-1));
    };
    let zips = rt.h_zips.borrow();
    match zips.sevenz_handles.get(idx).and_then(|s| s.as_ref()) {
        Some(open) => Ok(Value::Int(extract(open))),
        None => Ok(Value::Int(-1)),
    }
}

fn handle_get_type(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let first = need_arg(arguments, 0, "GetType", line)?;
    if let Ok(h) = first.to_number_strict()
        && let Some(idx) = get_open_handle(rt, h as i64)
    {
        let zips = rt.h_zips.borrow();
        if let Some(open) = zips.sevenz_handles[idx].as_ref() {
            return Ok(Value::Int(open.arc_type));
        }
    }
    let path = first.to_text();
    match read_file_bytes(rt, &path) {
        Ok(bytes) => Ok(Value::Int(detect_kind(&bytes, &path) as i64)),
        Err(_) => Ok(Value::Int(0)),
    }
}

fn handle_hash(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let first = need_arg(arguments, 0, "Hash", line)?;
    let bytes = if let Value::Object(_) = first {
        buffer::raw_bytes_from(first, 0, line)?
    } else {
        let text = first.to_text();
        match read_file_bytes(rt, &text) {
            Ok(file_bytes) => file_bytes,
            Err(_) => text.into_bytes(),
        }
    };
    let sum = crc32(&bytes);
    Ok(Value::Text(format!("{sum:08X}").into()))
}

fn handle_cmd(
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let cmd_str = need_arg(arguments, 0, "Cmd", line)?.to_text();
    let tokens = split_cli_tokens(&cmd_str);
    let Some(verb) = tokens.first() else {
        set_last_error(this, 1);
        return Ok(Value::Text("Error: empty command.".into()));
    };
    let mut out_dir = ".".to_string();
    let mut password: Option<String> = None;
    let mut kind: Option<ArchiveKind> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut flags: Vec<String> = Vec::new();

    for tok in &tokens[1..] {
        if let Some(dir) = tok.strip_prefix("-o") {
            out_dir = dir.trim_matches('"').to_string();
        } else if let Some(pw) = tok.strip_prefix("-p") {
            password = Some(pw.to_string());
        } else if tok.eq_ignore_ascii_case("-tzip") {
            kind = Some(ArchiveKind::Zip);
            flags.push(tok.clone());
        } else if tok.eq_ignore_ascii_case("-t7z") {
            kind = Some(ArchiveKind::SevenZ);
            flags.push(tok.clone());
        } else if tok.starts_with('-') {
            flags.push(tok.clone());
        } else {
            positional.push(tok.clone());
        }
    }

    let Some(arc_path) = positional.first().cloned() else {
        set_last_error(this, 1);
        return Ok(Value::Text("Error: missing archive path.".into()));
    };
    let mut rest = positional[1..].to_vec();
    rest.extend(flags);
    let pw_val = password.map(|s| Value::Text(s.into()));

    match verb.to_ascii_lowercase().as_str() {
        "a" | "u" => Ok(op_add(
            this,
            rt,
            &arc_path,
            &rest,
            kind,
            pw_val.as_ref(),
            verb.eq_ignore_ascii_case("u"),
        )),
        "x" => Ok(op_extract(
            this,
            rt,
            &arc_path,
            &out_dir,
            false,
            &rest,
            pw_val.as_ref(),
        )),
        "e" => Ok(op_extract(
            this,
            rt,
            &arc_path,
            &out_dir,
            true,
            &rest,
            pw_val.as_ref(),
        )),
        "t" => Ok(op_test(this, rt, &arc_path, pw_val.as_ref())),
        "d" => Ok(op_delete(this, rt, &arc_path, &rest, pw_val.as_ref())),
        "l" => Ok(op_list(this, rt, &arc_path, pw_val.as_ref())),
        _ => {
            set_last_error(this, 1);
            Ok(Value::Text(format!("Error: unsupported command {verb:?}.").into()))
        }
    }
}

fn handle_array_to_list(arguments: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let first = need_arg(arguments, 0, "ArrayToList", line)?;
    let delim = arg_text(arguments, 1).unwrap_or_else(|| "\n".to_string());
    if let Value::Object(obj) = first
        && obj.borrow().class == "array"
    {
        let items = array::the_items(first);
        let parts: Vec<String> = items.into_iter().map(|v| v.to_text()).collect();
        return Ok(Value::Text(parts.join(&delim).into()));
    }
    Ok(Value::Text(first.to_text().into()))
}

fn handle_set_default_password(this: &Value, arguments: &[Value]) -> Result<Value, RuntimeFailure> {
    let pw = arg_text(arguments, 0).unwrap_or_default();
    write_prop(this, THE_PASSWORD, Value::Text(pw.into()));
    Ok(Value::Int(0))
}

fn handle_is_sfx_file(
    arguments: &[Value],
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let path = need_arg(arguments, 0, "IsSFXFile", line)?.to_text();
    let Ok(bytes) = read_file_bytes(rt, &path) else {
        return Ok(Value::Int(0));
    };
    if bytes.len() >= 2 && bytes[0] == b'M' && bytes[1] == b'Z' {
        let has_7z = bytes.windows(6).any(sevenz_format::is_7z_magic);
        return Ok(Value::Int(if has_7z { 1 } else { 0 }));
    }
    Ok(Value::Int(0))
}

fn handle_set_cp(
    this: &Value,
    arguments: &[Value],
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let prev = read_int_prop(this, THE_CP, 65001);
    let next = match arguments.first() {
        Some(val) if !matches!(val, Value::Unset) => val
            .to_number_strict()
            .map(|n| n as i64)
            .map_err(|_| fail_rt(requires(1, "SevenZip.SetCP", TypeName::Number, val), line))?,
        _ => 65001,
    };
    write_prop(this, THE_CP, Value::Int(next));
    Ok(Value::Int(prev))
}

fn handle_set_unicode(this: &Value, arguments: &[Value]) -> Result<Value, RuntimeFailure> {
    let mode = arg_int(arguments, 0, 1);
    write_prop(this, THE_UNICODE, Value::Int(mode));
    Ok(Value::Int(1))
}
