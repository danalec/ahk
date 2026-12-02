//! The registry of the machine, as this runtime keeps it.
//!
//! Windows has a registry, and the v2 names read it and write it. This
//! platform has none, and the tree carries the API over a store of its own:
//! the hives are folders and the keys are files, under the config folder of
//! the user.
//!
//! Measured on the binary of v2.0.19: `RegCreateKey` answers
//! the empty text and makes the key; `RegWrite` answers the empty text and
//! **makes the key when it is not there** -- with its ancestors, the
//! documentation says so and the binary does it; `RegRead` answers the
//! value, and answers "(2) The system cannot find the file specified." when
//! the key or the value is not there -- unless a default is given, which is
//! then the answer; `RegDelete` removes a value and `RegDeleteKey` removes
//! the key, both answering the empty text.
//!
//! The shape of a key is the shape of the Windows one: `HKCU\Software\X` is
//! the key `X` under `Software` of the hive of the current user, and the
//! hive is **required** -- measured: `RegCreateKey("Software\X")` throws
//! "Parameter #1 of RegCreateKey is invalid.".
//!
//! The values of a key live in the file of the key, one per line: the kind
//! of the value, a tab, the name of it, a tab, and the text of it. The
//! escapes of the text are the ones of a line: a backslash is two, a tab is
//! `\t` and a line break is `\n`.

use std::path::{Path, PathBuf};

/// The kinds of a value that the v2 carries.
pub const KINDS: [&str; 5] = [
    "REG_SZ",
    "REG_EXPAND_SZ",
    "REG_MULTI_SZ",
    "REG_DWORD",
    "REG_BINARY",
];

/// The failure of the machine when a key or a value is not there.
///
/// Measured on the binary of v2.0.19: the code of the system
/// in front of what it says.
pub const NOT_THERE: &str = "(2) The system cannot find the file specified.";

/// The failure of the machine when a place cannot be written.
pub const DENIED: &str = "(5) Access is denied.";

/// The hive of a key, and the name the store gives it.
///
/// `None` is a key with no hive, or one whose hive this runtime does not
/// carry -- the hives of the remote registry included, since a remote
/// registry is a thing of Windows.
fn the_hive_of(key: &str) -> Option<&'static str> {
    let mut parts = key.split('\\');
    let hive = parts.next()?.trim().to_uppercase();
    Some(match hive.as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => "HKCU",
        "HKLM" | "HKEY_LOCAL_MACHINE" => "HKLM",
        "HKU" | "HKEY_USERS" => "HKU",
        "HKCR" | "HKEY_CLASSES_ROOT" => "HKCR",
        "HKCC" | "HKEY_CURRENT_CONFIG" => "HKCC",
        _ => return None,
    })
}

/// The place of the store, under the folder of the configuration of the user.
fn the_root() -> Option<PathBuf> {
    let base = the_config_base(std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"))?;
    Some(base.join("ahk").join("registry"))
}

/// The folder of the configuration of the user.
///
/// A variable of XDG that the user set by hand is the first one, on every
/// platform: the user who set it meant it. Without it, Linux keeps its
/// configuration in `~/.config`, and macOS keeps it in `~/Library/Application
/// Support` -- the folder the system gives to the applications, and the one
/// a person looking for the data of a program opens.
fn the_config_base(xdg: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> Option<PathBuf> {
    if let Some(xdg) = xdg.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(xdg));
    }
    let home = home?;
    Some(if cfg!(target_os = "macos") {
        Path::new(&home).join("Library").join("Application Support")
    } else {
        Path::new(&home).join(".config")
    })
}

/// The file of a key, and `None` when the name of the key carries no hive.
fn the_file_of(key: &str) -> Option<PathBuf> {
    let hive = the_hive_of(key)?;
    let root = the_root()?;
    let mut path = root.join(hive);
    for part in key.split('\\').skip(1) {
        if part.is_empty() {
            continue;
        }
        path.push(sanitize(part));
    }
    Some(path)
}

/// A part of a key, with the characters a name of a file cannot carry.
///
/// A key of Windows can carry almost anything but the backslash, and the
/// store is a folder of the machine: the two that a name of a file cannot
/// carry become one underscore each.
fn sanitize(part: &str) -> String {
    part.chars()
        .map(|letter| match letter {
            '/' | '\0' => '_',
            other => other,
        })
        .collect()
}

/// The values of a key, read from its file.
fn the_values_of(key: &str) -> Result<Vec<(String, String, String)>, String> {
    let path = the_file_of(key).ok_or_else(|| NOT_THERE.to_string())?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        // A key that is not there is the failure the machine gives.
        Err(_) => return Err(NOT_THERE.to_string()),
    };
    let mut values = Vec::new();
    for line in text.lines() {
        let mut pieces = line.splitn(3, '\t');
        let (Some(kind), Some(name), Some(value)) = (pieces.next(), pieces.next(), pieces.next())
        else {
            continue;
        };
        values.push((kind.to_string(), name.to_string(), unescape(value)));
    }
    Ok(values)
}

/// Write the values of a key into its file.
fn the_values_are_written(key: &str, values: &[(String, String, String)]) -> Result<(), String> {
    let path = the_file_of(key).ok_or_else(|| NOT_THERE.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(the_failure_of)?;
    }
    let mut text = String::new();
    for (kind, name, value) in values {
        text.push_str(kind);
        text.push('\t');
        text.push_str(name);
        text.push('\t');
        text.push_str(&escape(value));
        text.push('\n');
    }
    std::fs::write(&path, text).map_err(the_failure_of)
}

/// The failure of the machine, in the words of v2.
fn the_failure_of(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => DENIED.to_string(),
        _ => NOT_THERE.to_string(),
    }
}

/// The text of a value, with the escapes of a line undone.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut characters = text.chars();
    while let Some(letter) = characters.next() {
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        match characters.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The text of a value, with the escapes of a line done.
fn escape(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        match letter {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            other => out.push(other),
        }
    }
    out
}

/// The value of a name, and its kind.
///
/// `None` is a value that is not there; a key that is not there is a
/// failure of the machine.
pub fn value_of(key: &str, name: &str) -> Result<Option<(String, String)>, String> {
    if let Some((reg_path, section)) = wine_reg_target(key) {
        if let Ok(Some(found)) = wine_reg_read_from(&reg_path, &section, name) {
            return Ok(Some(found));
        }
    }
    let values = the_values_of(key)?;
    Ok(values
        .iter()
        .find(|(_, held, _)| held.eq_ignore_ascii_case(name))
        .map(|(kind, _, value)| (kind.clone(), value.clone())))
}

/// Write a value into a key, making the key when it is not there.
pub fn write(key: &str, name: &str, kind: &str, value: &str) -> Result<(), String> {
    if let Some((reg_path, section)) = wine_reg_target(key) {
        let _ = wine_reg_write_to(&reg_path, &section, name, kind, value);
    }
    let mut values = the_values_of(key).unwrap_or_default();
    let value = value.to_string();
    match values
        .iter_mut()
        .find(|(_, held, _)| held.eq_ignore_ascii_case(name))
    {
        Some(held) => {
            held.0 = kind.to_string();
            held.2 = value;
        }
        None => values.push((kind.to_string(), name.to_string(), value)),
    }
    the_values_are_written(key, &values)
}

/// Remove a value of a key.
pub fn delete(key: &str, name: &str) -> Result<(), String> {
    if let Some((reg_path, section)) = wine_reg_target(key) {
        let _ = wine_reg_delete_from(&reg_path, &section, name);
    }
    let mut values = the_values_of(key)?;
    values.retain(|(_, held, _)| !held.eq_ignore_ascii_case(name));
    the_values_are_written(key, &values)
}

/// Remove a key of the store.
pub fn delete_key(key: &str) -> Result<(), String> {
    if let Some((reg_path, section)) = wine_reg_target(key) {
        let _ = wine_reg_delete_section(&reg_path, &section);
    }
    let path = the_file_of(key).ok_or_else(|| NOT_THERE.to_string())?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) => Err(the_failure_of(error)),
    }
}

/// The items of a key of the store, for the `Loop, Reg` of the v1.
///
/// The store of this runtime is a folder: the values of a key are in the
/// file of it, and the subkeys of it are the entries of the folder of the
/// same place. The values come first, then the subkeys, and each subkey is
/// followed by its own items when the mode asks for the recursion. The mode
/// that is not there is the "V": the values alone.
///
/// Measured on the binary of v1.1.37.02: the values of the key come
/// first, then the subkeys, and each subkey is followed by its own items
/// when the mode asks for the recursion. The flag says that a key that
/// cannot be opened is not a failure: the key gives no items and the
/// enumeration goes on.
pub fn enumerate(
    key: &str,
    mode: &str,
    quiet: bool,
) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
    let mode = mode.trim();
    let mode = if mode.is_empty() { "V" } else { mode };
    let upper = mode.to_ascii_uppercase();
    let with_keys = upper.contains('K');
    let with_values = upper.contains('V');
    let recurse = upper.contains('R');
    let root = the_root_name_of(key);
    let mut out = Vec::new();
    let mut wine_populated = false;
    if let Some((reg_path, section)) = wine_reg_target(key) {
        let subkey = key
            .split_once('\\')
            .map(|(_, rest)| rest)
            .unwrap_or("");
        if let Ok(entries) = wine_reg_enumerate_from(
            &reg_path,
            &section,
            &root,
            subkey,
            with_keys,
            with_values,
            recurse,
        ) {
            if !entries.is_empty() {
                wine_populated = true;
                out.extend(entries);
            }
        }
    }
    let xdg_res = the_key_is_enumerated(
        key,
        &root,
        with_keys,
        with_values,
        recurse,
        quiet || wine_populated,
        &mut out,
    );
    if !wine_populated {
        xdg_res?;
    }
    // Deduplicate identical `(root, subkey, name, kind)` entries when both
    // Wine `.reg` and XDG store contain the same key.
    let mut seen: Vec<(String, String, String, String)> = Vec::new();
    out.retain(|entry| {
        let sig = (
            entry.root.to_ascii_lowercase(),
            entry.subkey.to_ascii_lowercase(),
            entry.name.to_ascii_lowercase(),
            entry.kind.to_ascii_lowercase(),
        );
        if seen.contains(&sig) {
            false
        } else {
            seen.push(sig);
            true
        }
    });
    Ok(out)
}

/// The root of a key, spelled whole the way the v1 writes it.
fn the_root_name_of(key: &str) -> String {
    match the_hive_of(key) {
        Some("HKCU") => "HKEY_CURRENT_USER".to_string(),
        Some("HKLM") => "HKEY_LOCAL_MACHINE".to_string(),
        Some("HKU") => "HKEY_USERS".to_string(),
        Some("HKCR") => "HKEY_CLASSES_ROOT".to_string(),
        Some("HKCC") => "HKEY_CURRENT_CONFIG".to_string(),
        _ => String::new(),
    }
}

/// The items of one key, and the items of its subkeys when the recursion
/// is asked for.
fn the_key_is_enumerated(
    key: &str,
    root: &str,
    with_keys: bool,
    with_values: bool,
    recurse: bool,
    quiet: bool,
    out: &mut Vec<ahk::desktop::TheRegEntry>,
) -> Result<(), String> {
    let Some(path) = the_file_of(key) else {
        // A key with no hive is not a key of the store, and the enumeration
        // of it gives nothing.
        if quiet {
            return Ok(());
        }
        return Err(NOT_THERE.to_string());
    };
    let subkey = key
        .split_once('\\')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_default();
    if with_values {
        // The values of the key are in the file of it, and a key that has
        // no file has no values.
        for (kind, name, _) in the_values_of(key).unwrap_or_default() {
            out.push(ahk::desktop::TheRegEntry {
                name,
                kind,
                root: root.to_string(),
                subkey: subkey.clone(),
                modified: String::new(),
            });
        }
    }
    if with_keys {
        // The subkeys of the key are the entries of the folder of it, and
        // the entries that are folders are the ones that have subkeys of
        // their own.
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(_) => return Ok(()),
        };
        let mut names: Vec<String> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            names.push(name);
        }
        names.sort();
        for name in names {
            let child = format!("{key}\\{name}");
            out.push(ahk::desktop::TheRegEntry {
                name: name.clone(),
                kind: "KEY".to_string(),
                root: root.to_string(),
                subkey: subkey.clone(),
                modified: the_time_of(&path),
            });
            if recurse {
                the_key_is_enumerated(
                    &child,
                    root,
                    with_keys,
                    with_values,
                    recurse,
                    quiet,
                    out,
                )?;
            }
        }
    }
    Ok(())
}

/// The time a place of the store was written last, the way the v1 writes
/// it: `YYYYMMDDHH24MISS`.
fn the_time_of(path: &Path) -> String {
    let Ok(metadata) = std::fs::metadata(path) else {
        return String::new();
    };
    let Ok(time) = metadata.modified() else {
        return String::new();
    };
    let Ok(time) = time.duration_since(std::time::UNIX_EPOCH) else {
        return String::new();
    };
    // The time of the machine is the number of seconds since the epoch,
    // and the v1 writes the date and the hour of it.
    let seconds = time.as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = the_date_of(days);
    format!(
        "{year:04}{month:02}{day:02}{:02}{:02}{:02}",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The date of a number of days since the epoch, the way the calendar
/// counts it.
fn the_date_of(days: i64) -> (i64, i64, i64) {
    // The days of the month, and the leap years are the ones that the
    // calendar of the machine counts.
    let mut year = 1970i64;
    let mut rest = days;
    loop {
        let length = if the_year_is_a_leap(year) { 366 } else { 365 };
        if rest < length {
            break;
        }
        rest -= length;
        year += 1;
    }
    let mut month = 1i64;
    let lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    loop {
        let length = if month == 2 && the_year_is_a_leap(year) {
            29
        } else {
            lengths[(month - 1) as usize]
        };
        if rest < length {
            break;
        }
        rest -= length;
        month += 1;
    }
    (year, month, rest + 1)
}

/// Whether a year has a day more in February.
fn the_year_is_a_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Make a key of the store, with its ancestors.
pub fn create_key(key: &str) -> Result<(), String> {
    let path = the_file_of(key).ok_or_else(|| NOT_THERE.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(the_failure_of)?;
    }
    if !path.exists() {
        std::fs::write(&path, "").map_err(the_failure_of)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Optional Wine `user.reg` / `system.reg` bridge (opt-in via AHK_WINE_REGISTRY=1
// or AHK_WINE_PREFIX=/path/to/prefix).
// ---------------------------------------------------------------------------

/// Resolve the Wine `.reg` file and section path for a Windows registry key
/// when Wine registry bridging is enabled via environment variables.
fn wine_reg_target(key: &str) -> Option<(PathBuf, String)> {
    let explicit_prefix = std::env::var_os("AHK_WINE_PREFIX").filter(|v| !v.is_empty());
    let enabled = explicit_prefix.is_some()
        || std::env::var("AHK_WINE_REGISTRY")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
    if !enabled {
        return None;
    }
    let prefix = explicit_prefix
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("WINEPREFIX").filter(|v| !v.is_empty()).map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".wine")))?;
    wine_reg_target_in(&prefix, key)
}

/// Map a Windows registry key to `(file_path, wine_section)` under a Wine prefix.
pub fn wine_reg_target_in(prefix: &Path, key: &str) -> Option<(PathBuf, String)> {
    let hive = the_hive_of(key)?;
    let rest = key.split_once('\\').map(|(_, r)| r).unwrap_or("");
    let normalized = rest
        .split('\\')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\\\\");
    match hive {
        "HKCU" => Some((prefix.join("user.reg"), normalized)),
        "HKLM" => Some((prefix.join("system.reg"), normalized)),
        "HKCR" => {
            let sec = if normalized.is_empty() {
                "Software\\\\Classes".to_string()
            } else {
                format!("Software\\\\Classes\\\\{normalized}")
            };
            Some((prefix.join("system.reg"), sec))
        }
        "HKU" => Some((prefix.join("userdef.reg"), normalized)),
        _ => None,
    }
}

fn wine_escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn wine_unescape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn wine_section_header(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let close = trimmed.find(']')?;
    Some(&trimmed[1..close])
}

fn wine_parse_entry(line: &str) -> Option<(String, String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    let (name, rhs) = if let Some(rest) = trimmed.strip_prefix("@=") {
        (String::new(), rest)
    } else {
        let rest = trimmed.strip_prefix('"')?;
        let mut raw_name = String::new();
        let mut chars = rest.chars().peekable();
        let mut escaped = false;
        let mut found_end = false;
        for c in chars.by_ref() {
            if escaped {
                raw_name.push('\\');
                raw_name.push(c);
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                found_end = true;
                break;
            } else {
                raw_name.push(c);
            }
        }
        if !found_end {
            return None;
        }
        let remainder: String = chars.collect();
        let rhs = remainder.trim_start().strip_prefix('=')?;
        // Find slice in `trimmed` right after `=` for zero-copy borrow
        let eq_pos = trimmed.len() - rhs.len();
        (wine_unescape_str(&raw_name), &trimmed[eq_pos..])
    };

    let rhs = rhs.trim();
    if let Some(inner) = rhs.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Some((name, "REG_SZ".to_string(), wine_unescape_str(inner)));
    }
    if let Some(hex) = rhs.strip_prefix("dword:") {
        let n = u32::from_str_radix(hex.trim(), 16).ok()?;
        return Some((name, "REG_DWORD".to_string(), n.to_string()));
    }
    if let Some(rest) = rhs.strip_prefix("str(2):") {
        let inner = rest.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"'))?;
        return Some((name, "REG_EXPAND_SZ".to_string(), wine_unescape_str(inner)));
    }
    if let Some(rest) = rhs.strip_prefix("str(7):") {
        let inner = rest.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"'))?;
        return Some((name, "REG_MULTI_SZ".to_string(), wine_unescape_str(inner)));
    }
    if let Some(rest) = rhs.strip_prefix("hex:") {
        let hex_compact: String = rest
            .split(',')
            .map(|b| b.trim())
            .filter(|b| !b.is_empty())
            .collect();
        return Some((name, "REG_BINARY".to_string(), hex_compact));
    }
    None
}

fn wine_format_entry(name: &str, kind: &str, value: &str) -> String {
    let lhs = if name.is_empty() {
        "@".to_string()
    } else {
        format!("\"{}\"", wine_escape_str(name))
    };
    let rhs = match kind.to_ascii_uppercase().as_str() {
        "REG_DWORD" => {
            let n: u32 = value
                .trim()
                .strip_prefix("0x")
                .or_else(|| value.trim().strip_prefix("0X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| value.trim().parse::<u32>().ok())
                .unwrap_or(0);
            format!("dword:{n:08x}")
        }
        "REG_EXPAND_SZ" => format!("str(2):\"{}\"", wine_escape_str(value)),
        "REG_MULTI_SZ" => format!("str(7):\"{}\"", wine_escape_str(value)),
        "REG_BINARY" => {
            let clean: String = value.chars().filter(|c| c.is_ascii_hexdigit()).collect();
            let pairs: Vec<&str> = clean
                .as_bytes()
                .chunks(2)
                .filter_map(|c| std::str::from_utf8(c).ok())
                .collect();
            format!("hex:{}", pairs.join(","))
        }
        _ => format!("\"{}\"", wine_escape_str(value)),
    };
    format!("{lhs}={rhs}")
}

/// Read a single value from a Wine `.reg` file (`user.reg` / `system.reg`).
pub fn wine_reg_read_from(
    path: &Path,
    section: &str,
    name: &str,
) -> Result<Option<(String, String)>, String> {
    let content = std::fs::read_to_string(path).map_err(the_failure_of)?;
    let mut in_section = false;
    for line in content.lines() {
        if let Some(header) = wine_section_header(line) {
            in_section = header.eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((entry_name, kind, val)) = wine_parse_entry(line) {
            if entry_name.eq_ignore_ascii_case(name) {
                return Ok(Some((kind, val)));
            }
        }
    }
    Ok(None)
}

/// Write or update a value inside a Wine `.reg` file, creating the header and section if absent.
pub fn wine_reg_write_to(
    path: &Path,
    section: &str,
    name: &str,
    kind: &str,
    value: &str,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(the_failure_of)?;
    }
    let existing = std::fs::read_to_string(path)
        .unwrap_or_else(|_| "WINE REGISTRY Version 2\n;; All keys relative to \\\\User\\\\S-1-5-21\n\n".to_string());
    let formatted = wine_format_entry(name, kind, value);
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut section_found = false;
    let mut replaced = false;

    for line in existing.lines() {
        if let Some(header) = wine_section_header(line) {
            if in_section && !replaced {
                out_lines.push(formatted.clone());
                replaced = true;
            }
            in_section = header.eq_ignore_ascii_case(section);
            if in_section {
                section_found = true;
            }
            out_lines.push(line.to_string());
            continue;
        }
        if in_section {
            if let Some((entry_name, _, _)) = wine_parse_entry(line) {
                if entry_name.eq_ignore_ascii_case(name) {
                    out_lines.push(formatted.clone());
                    replaced = true;
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }
    if in_section && !replaced {
        out_lines.push(formatted);
    } else if !section_found {
        if !out_lines.last().is_some_and(|l| l.is_empty()) {
            out_lines.push(String::new());
        }
        out_lines.push(format!("[{section}] 0"));
        out_lines.push(formatted);
    }
    let mut text = out_lines.join("\n");
    text.push('\n');
    std::fs::write(path, text).map_err(the_failure_of)
}

/// Remove a single value from a Wine `.reg` file.
pub fn wine_reg_delete_from(path: &Path, section: &str, name: &str) -> Result<(), String> {
    let existing = std::fs::read_to_string(path).map_err(the_failure_of)?;
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_section = false;
    for line in existing.lines() {
        if let Some(header) = wine_section_header(line) {
            in_section = header.eq_ignore_ascii_case(section);
            out_lines.push(line.to_string());
            continue;
        }
        if in_section {
            if let Some((entry_name, _, _)) = wine_parse_entry(line) {
                if entry_name.eq_ignore_ascii_case(name) {
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }
    let mut text = out_lines.join("\n");
    text.push('\n');
    std::fs::write(path, text).map_err(the_failure_of)
}

/// Remove an entire key section from a Wine `.reg` file.
pub fn wine_reg_delete_section(path: &Path, section: &str) -> Result<(), String> {
    let existing = std::fs::read_to_string(path).map_err(the_failure_of)?;
    let mut out_lines: Vec<String> = Vec::new();
    let mut skipping = false;
    for line in existing.lines() {
        if let Some(header) = wine_section_header(line) {
            skipping = header.eq_ignore_ascii_case(section);
            if skipping {
                continue;
            }
        }
        if !skipping {
            out_lines.push(line.to_string());
        }
    }
    let mut text = out_lines.join("\n");
    text.push('\n');
    std::fs::write(path, text).map_err(the_failure_of)
}

/// Enumerate values (`V`), subkeys (`K`), and optionally recurse (`R`) inside
/// a Wine `.reg` file for `Loop, Reg` (v1) and `Loop Reg` (v2 / v2.1).
pub fn wine_reg_enumerate_from(
    path: &Path,
    section: &str,
    root: &str,
    subkey: &str,
    with_keys: bool,
    with_values: bool,
    recurse: bool,
) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
    let content = std::fs::read_to_string(path).map_err(the_failure_of)?;
    let modified = the_time_of(path);
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for line in content.lines() {
        if let Some(header) = wine_section_header(line) {
            sections.push((header.to_string(), Vec::new()));
            continue;
        }
        if let Some((_, entries)) = sections.last_mut() {
            if let Some((name, kind, _)) = wine_parse_entry(line) {
                entries.push((name, kind));
            }
        }
    }
    let mut out = Vec::new();
    wine_enum_recursive(
        &sections,
        section,
        root,
        subkey,
        &modified,
        with_keys,
        with_values,
        recurse,
        &mut out,
    );
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn wine_enum_recursive(
    sections: &[(String, Vec<(String, String)>)],
    section: &str,
    root: &str,
    subkey: &str,
    modified: &str,
    with_keys: bool,
    with_values: bool,
    recurse: bool,
    out: &mut Vec<ahk::desktop::TheRegEntry>,
) {
    if with_values {
        for (header, entries) in sections {
            if header.eq_ignore_ascii_case(section) {
                for (name, kind) in entries {
                    out.push(ahk::desktop::TheRegEntry {
                        name: name.clone(),
                        kind: kind.clone(),
                        root: root.to_string(),
                        subkey: subkey.to_string(),
                        modified: String::new(),
                    });
                }
            }
        }
    }

    if !with_keys && !recurse {
        return;
    }

    let prefix = if section.is_empty() {
        String::new()
    } else {
        format!("{section}\\\\")
    };
    let prefix_lower = prefix.to_ascii_lowercase();
    let mut child_names: Vec<String> = Vec::new();
    for (header, _) in sections {
        let rest = if prefix.is_empty() {
            header.as_str()
        } else if header.to_ascii_lowercase().starts_with(&prefix_lower) {
            &header[prefix.len()..]
        } else {
            continue;
        };
        let first = rest.split("\\\\").next().unwrap_or("");
        if first.is_empty() {
            continue;
        }
        if !child_names.iter().any(|c| c.eq_ignore_ascii_case(first)) {
            child_names.push(first.to_string());
        }
    }
    child_names.sort();

    for child in child_names {
        let child_section = if section.is_empty() {
            child.clone()
        } else {
            format!("{section}\\\\{child}")
        };
        let child_subkey = if subkey.is_empty() {
            child.clone()
        } else {
            format!("{subkey}\\{child}")
        };
        if with_keys {
            out.push(ahk::desktop::TheRegEntry {
                name: child.clone(),
                kind: "KEY".to_string(),
                root: root.to_string(),
                subkey: subkey.to_string(),
                modified: modified.to_string(),
            });
        }
        if recurse {
            wine_enum_recursive(
                sections,
                &child_section,
                root,
                &child_subkey,
                modified,
                with_keys,
                with_values,
                recurse,
                out,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        the_config_base, wine_reg_delete_from, wine_reg_delete_section, wine_reg_enumerate_from,
        wine_reg_read_from, wine_reg_target_in, wine_reg_write_to,
    };
    use std::ffi::OsString;
    use std::path::PathBuf;

    /// Without a variable of XDG, the store of a Mac is in its Library and
    /// the one of Linux is in `~/.config`; the variable wins on both, and it
    /// wins even where the platform would say another folder.
    #[test]
    fn the_store_is_in_the_folder_of_the_configuration_of_the_platform() {
        let home = Some(OsString::from("/home/u"));
        let base = the_config_base(None, home.clone()).expect("a home is a folder");
        if cfg!(target_os = "macos") {
            assert_eq!(base, PathBuf::from("/home/u/Library/Application Support"));
        } else {
            assert_eq!(base, PathBuf::from("/home/u/.config"));
        }
        let base = the_config_base(Some(OsString::from("/elsewhere")), home).expect("a folder");
        assert_eq!(base, PathBuf::from("/elsewhere"));
        // An empty variable is no variable.
        let base = the_config_base(Some(OsString::new()), Some(OsString::from("/home/u")));
        assert!(base.is_some_and(|base| base.starts_with("/home/u")));
        // No home and no variable is no place to write.
        assert_eq!(the_config_base(None, None), None);
    }

    #[test]
    fn wine_reg_reads_writes_and_deletes_sz_dword_expand_and_default_values() {
        let dir = std::env::temp_dir().join(format!(
            "ahk-wine-reg-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let (user_reg, section) =
            wine_reg_target_in(&dir, r"HKCU\Software\MyApp\Settings").expect("target");
        assert_eq!(user_reg, dir.join("user.reg"));
        assert_eq!(section, r"Software\\MyApp\\Settings");

        let (sys_reg, sys_section) =
            wine_reg_target_in(&dir, r"HKLM\Software\Vendor").expect("sys target");
        assert_eq!(sys_reg, dir.join("system.reg"));
        assert_eq!(sys_section, r"Software\\Vendor");

        let _ = std::fs::remove_file(&user_reg);
        wine_reg_write_to(&user_reg, &section, "Greeting", "REG_SZ", "hello \"world\"\\ok")
            .expect("write sz");
        wine_reg_write_to(&user_reg, &section, "Count", "REG_DWORD", "42").expect("write dword");
        wine_reg_write_to(&user_reg, &section, "Path", "REG_EXPAND_SZ", "%HOME%\\bin")
            .expect("write expand");
        wine_reg_write_to(&user_reg, &section, "", "REG_SZ", "default-val")
            .expect("write default");

        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "greeting").expect("read sz"),
            Some(("REG_SZ".to_string(), "hello \"world\"\\ok".to_string()))
        );
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "Count").expect("read dword"),
            Some(("REG_DWORD".to_string(), "42".to_string()))
        );
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "Path").expect("read expand"),
            Some(("REG_EXPAND_SZ".to_string(), "%HOME%\\bin".to_string()))
        );
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "").expect("read default"),
            Some(("REG_SZ".to_string(), "default-val".to_string()))
        );

        // Update existing key in place
        wine_reg_write_to(&user_reg, &section, "Count", "REG_DWORD", "0x100")
            .expect("update dword");
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "Count").expect("read updated"),
            Some(("REG_DWORD".to_string(), "256".to_string()))
        );

        // Add nested subkey and verify Loop Reg enumeration (V, K, VKR)
        let sub_section = format!("{section}\\\\Nested");
        wine_reg_write_to(&user_reg, &sub_section, "Flag", "REG_DWORD", "1")
            .expect("write nested");
        let vals = wine_reg_enumerate_from(
            &user_reg,
            &section,
            "HKEY_CURRENT_USER",
            r"Software\MyApp\Settings",
            false,
            true,
            false,
        )
        .expect("enum V");
        assert_eq!(vals.len(), 4);
        assert!(vals.iter().any(|e| e.name == "Count" && e.kind == "REG_DWORD"));

        let keys_rec = wine_reg_enumerate_from(
            &user_reg,
            &section,
            "HKEY_CURRENT_USER",
            r"Software\MyApp\Settings",
            true,
            true,
            true,
        )
        .expect("enum VKR");
        assert!(keys_rec.iter().any(|e| e.name == "Nested" && e.kind == "KEY"));
        assert!(keys_rec.iter().any(|e| {
            e.name == "Flag"
                && e.kind == "REG_DWORD"
                && e.subkey == r"Software\MyApp\Settings\Nested"
        }));

        // Delete a value, then delete the whole section
        wine_reg_delete_from(&user_reg, &section, "Greeting").expect("delete value");
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "Greeting").expect("after delete"),
            None
        );
        assert!(wine_reg_read_from(&user_reg, &section, "Count").expect("count still there").is_some());

        wine_reg_delete_section(&user_reg, &section).expect("delete section");
        assert_eq!(
            wine_reg_read_from(&user_reg, &section, "Count").expect("after section delete"),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
