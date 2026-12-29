//! AU5 File, Directory, INI, Registry, Drive, and Environment built-ins (69 functions).
//!
//! All host I/O flows exclusively through `eng.rt.au3_desktop()` (`Desktop::{Files,
//! Machine, Processes, Dialogs}`), preserving `#![no_std]` and zero AHK dialect coupling.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::au3::runtime::{Au3Engine, Au3FileHandle, Au3FindHandle};
use crate::au3::types::{Au3Array, Au3Value};
use crate::runtime::{RuntimeError, RuntimeFailure};

pub const IO_BUILTINS: &[&str] = &[
    "CDTray",
    "DirCopy",
    "DirCreate",
    "DirGetSize",
    "DirMove",
    "DirRemove",
    "DriveGetDrive",
    "DriveGetFileSystem",
    "DriveGetLabel",
    "DriveGetSerial",
    "DriveGetType",
    "DriveMapAdd",
    "DriveMapDel",
    "DriveMapGet",
    "DriveSetLabel",
    "DriveSpaceFree",
    "DriveSpaceTotal",
    "DriveStatus",
    "EnvGet",
    "EnvSet",
    "EnvUpdate",
    "FileChangeDir",
    "FileClose",
    "FileCopy",
    "FileCreateNTFSLink",
    "FileCreateShortcut",
    "FileDelete",
    "FileExists",
    "FileFindFirstFile",
    "FileFindNextFile",
    "FileFlush",
    "FileGetAttrib",
    "FileGetEncoding",
    "FileGetLongName",
    "FileGetPos",
    "FileGetShortcut",
    "FileGetShortName",
    "FileGetSize",
    "FileGetTime",
    "FileGetVersion",
    "FileInstall",
    "FileMove",
    "FileOpen",
    "FileOpenDialog",
    "FileRead",
    "FileReadLine",
    "FileReadToArray",
    "FileRecycle",
    "FileRecycleEmpty",
    "FileSaveDialog",
    "FileSelectFolder",
    "FileSetAttrib",
    "FileSetEnd",
    "FileSetPos",
    "FileSetTime",
    "FileWrite",
    "FileWriteLine",
    "IniDelete",
    "IniRead",
    "IniReadSection",
    "IniReadSectionNames",
    "IniRenameSection",
    "IniWrite",
    "IniWriteSection",
    "RegDelete",
    "RegEnumKey",
    "RegEnumVal",
    "RegRead",
    "RegWrite",
];

pub fn canonical_name(lower: &str) -> Option<&'static str> {
    IO_BUILTINS
        .iter()
        .copied()
        .find(|n| n.eq_ignore_ascii_case(lower))
}

fn err(msg: impl Into<String>, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: msg.into(),
        line,
    })
}

fn need_args(name: &str, args: &[Au3Value], min: usize, max: usize, line: u32) -> Result<(), RuntimeFailure> {
    if args.len() < min || args.len() > max {
        Err(err(
            format!("{name}() called with wrong number of args (got {}, expected {min}..={max}).", args.len()),
            line,
        ))
    } else {
        Ok(())
    }
}

fn decode_bytes(bytes: &[u8], flags: i64) -> String {
    if (flags & 32) != 0 || bytes.starts_with(&[0xFF, 0xFE]) {
        let slice = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
        let units: Vec<u16> = slice
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        String::from_utf16_lossy(&units)
    } else if (flags & 64) != 0 || bytes.starts_with(&[0xFE, 0xFF]) {
        let slice = bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes);
        let units: Vec<u16> = slice
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        String::from_utf8_lossy(slice).into_owned()
    }
}

fn encode_text(text: &str, flags: i64) -> Vec<u8> {
    if (flags & 32) != 0 {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    } else if (flags & 64) != 0 {
        text.encode_utf16().flat_map(u16::to_be_bytes).collect()
    } else {
        text.as_bytes().to_vec()
    }
}

fn bom_for_flags(flags: i64) -> &'static [u8] {
    if (flags & 32) != 0 {
        &[0xFF, 0xFE]
    } else if (flags & 64) != 0 {
        &[0xFE, 0xFF]
    } else if (flags & 128) != 0 {
        &[0xEF, 0xBB, 0xBF]
    } else {
        &[]
    }
}

fn split_parent_pattern(pattern: &str) -> (String, String) {
    if let Some(pos) = pattern.rfind(['\\', '/']) {
        let dir = if pos == 0 {
            pattern[..1].to_string()
        } else {
            pattern[..pos].to_string()
        };
        (dir, pattern[pos + 1..].to_string())
    } else {
        (".".to_string(), pattern.to_string())
    }
}

fn file_name_part(path: &str) -> String {
    match path.rfind(['\\', '/']) {
        Some(idx) => path[idx + 1..].to_string(),
        None => path.to_string(),
    }
}

fn normalize_reg_key(key: &str) -> String {
    let trimmed = key.trim();
    // AutoIt accepts HKLM64/HKCU64/HKCR64/HKU64/HKCC64 -> normalize 64 suffix for desktop trait.
    for (short, norm) in [
        ("HKEY_LOCAL_MACHINE64", "HKLM"),
        ("HKEY_CURRENT_USER64", "HKCU"),
        ("HKEY_CLASSES_ROOT64", "HKCR"),
        ("HKEY_USERS64", "HKU"),
        ("HKEY_CURRENT_CONFIG64", "HKCC"),
        ("HKLM64", "HKLM"),
        ("HKCU64", "HKCU"),
        ("HKCR64", "HKCR"),
        ("HKU64", "HKU"),
        ("HKCC64", "HKCC"),
    ] {
        if trimmed.len() >= short.len()
            && trimmed[..short.len()].eq_ignore_ascii_case(short)
            && (trimmed.len() == short.len() || trimmed.as_bytes()[short.len()] == b'\\')
        {
            return format!("{norm}{}", &trimmed[short.len()..]);
        }
    }
    trimmed.to_string()
}

fn normalize_au3_path(p: &str) -> String {
    if p.starts_with('/') && p.contains('\\') {
        p.replace('\\', "/")
    } else {
        p.to_string()
    }
}

pub(crate) fn dispatch(
    lower: &str,
    args: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    eng.set_error(0, 0);

    // On Unix hosts, AutoIt scripts commonly build paths with `\` (e.g. `@TempDir & "\a.ini"`).
    // Normalize backslashes on POSIX-rooted path arguments across File*/Dir*/Ini* functions.
    let mut normalized_buf: Option<Vec<Au3Value>> = None;
    if (lower.starts_with("file") || lower.starts_with("dir") || lower.starts_with("ini"))
        && !args.is_empty()
    {
        let two_path_args = matches!(
            lower,
            "filecopy" | "filemove" | "dircopy" | "dirmove" | "filecreateshortcut" | "filecreatentfslink"
        );
        let need_0 = matches!(&args[0], Au3Value::String(s) if s.starts_with('/') && s.contains('\\'));
        let need_1 = two_path_args
            && args.len() > 1
            && matches!(&args[1], Au3Value::String(s) if s.starts_with('/') && s.contains('\\'));
        if need_0 || need_1 {
            let mut cloned = args.to_vec();
            if need_0 && let Au3Value::String(s) = &cloned[0] {
                cloned[0] = Au3Value::String(normalize_au3_path(s));
            }
            if need_1 && let Au3Value::String(s) = &cloned[1] {
                cloned[1] = Au3Value::String(normalize_au3_path(s));
            }
            normalized_buf = Some(cloned);
        }
    }
    let args: &[Au3Value] = normalized_buf.as_deref().unwrap_or(args);

    match lower {
        // ---- Environment ----
        "envget" => {
            need_args("EnvGet", args, 1, 1, line)?;
            let name = args[0].to_au3_string();
            Ok(Au3Value::String(
                eng.rt.au3_env_get(&name).unwrap_or_default(),
            ))
        }
        "envset" => {
            need_args("EnvSet", args, 1, 2, line)?;
            let name = args[0].to_au3_string();
            let val = args.get(1).map(|v| v.to_au3_string()).unwrap_or_default();
            let ok = eng.rt.au3_desktop().env_set(&name, &val).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "envupdate" => {
            need_args("EnvUpdate", args, 0, 0, line)?;
            Ok(Au3Value::Int32(1))
        }

        // ---- File Handles & Read/Write ----
        "fileopen" => {
            need_args("FileOpen", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            let flags = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let is_write = (flags & 1) != 0 || (flags & 2) != 0;
            let is_overwrite = (flags & 2) != 0;
            let create_path = (flags & 8) != 0;
            if is_write && create_path {
                let (parent, _) = split_parent_pattern(&path);
                if !parent.is_empty() && parent != "." {
                    let _ = eng.rt.au3_desktop().create_dir(&parent);
                }
            }
            let mode_str = if is_overwrite {
                "w"
            } else if (flags & 1) != 0 {
                "a"
            } else {
                "r"
            };
            match eng.rt.au3_desktop().open_file(&path, mode_str) {
                Ok(os_handle) => {
                    let pos = if (flags & 1) != 0 && !is_overwrite {
                        eng.rt.au3_desktop().file_size(os_handle).unwrap_or(0)
                    } else {
                        0
                    };
                    if is_overwrite {
                        let bom = bom_for_flags(flags);
                        if !bom.is_empty() {
                            let _ = eng.rt.au3_desktop().write_file_at(os_handle, 0, bom);
                        }
                    }
                    let id = eng.alloc_file_handle(Au3FileHandle {
                        os_handle,
                        path,
                        flags,
                        pos: pos.max(0) as u64,
                        line_cursor: 0,
                    });
                    Ok(Au3Value::Int32(id))
                }
                Err(_) => Ok(Au3Value::Int32(-1)),
            }
        }
        "fileclose" => {
            need_args("FileClose", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            if let Some(fh) = eng.file_handles.remove(&id) {
                let _ = eng.rt.au3_desktop().close_file(fh.os_handle);
                return Ok(Au3Value::Int32(1));
            }
            if eng.find_handles.remove(&id).is_some() {
                return Ok(Au3Value::Int32(1));
            }
            Ok(Au3Value::Int32(0))
        }
        "fileflush" => {
            need_args("FileFlush", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            Ok(Au3Value::Bool(eng.file_handles.contains_key(&id)))
        }
        "filegetpos" => {
            need_args("FileGetPos", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            if let Some(fh) = eng.file_handles.get(&id) {
                Ok(Au3Value::from_i64(fh.pos as i64))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::Int32(0))
            }
        }
        "filesetpos" => {
            need_args("FileSetPos", args, 3, 3, line)?;
            let id = args[0].to_i64() as i32;
            let offset = args[1].to_i64();
            let origin = args[2].to_i64();
            if let Some(fh) = eng.file_handles.get(&id).cloned() {
                let size = eng.rt.au3_desktop().file_size(fh.os_handle).unwrap_or(0);
                let target = match origin {
                    0 => fh.pos as i64 + offset, // $FILE_CURRENT
                    2 => size + offset,          // $FILE_END
                    _ => offset,                 // $FILE_BEGIN
                };
                if target < 0 {
                    eng.set_error(1, 0);
                    return Ok(Au3Value::Bool(false));
                }
                if let Some(slot) = eng.file_handles.get_mut(&id) {
                    slot.pos = target as u64;
                }
                Ok(Au3Value::Bool(true))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::Bool(false))
            }
        }
        "filesetend" => {
            need_args("FileSetEnd", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            if let Some(fh) = eng.file_handles.get(&id).cloned() {
                let ok = eng
                    .rt
                    .au3_desktop()
                    .set_file_length(fh.os_handle, fh.pos as i64)
                    .is_ok();
                Ok(Au3Value::Bool(ok))
            } else {
                Ok(Au3Value::Bool(false))
            }
        }
        "fileread" => {
            need_args("FileRead", args, 1, 2, line)?;
            let count = args.get(1).map(|v| v.to_i64());
            if matches!(args[0], Au3Value::Int32(_) | Au3Value::Int64(_)) {
                let id = args[0].to_i64() as i32;
                let Some(fh) = eng.file_handles.get(&id).cloned() else {
                    eng.set_error(1, 0);
                    return Ok(Au3Value::String(String::new()));
                };
                let size = eng.rt.au3_desktop().file_size(fh.os_handle).unwrap_or(0);
                if (fh.pos as i64) >= size {
                    eng.set_error(-1, 0);
                    return Ok(if (fh.flags & 16) != 0 {
                        Au3Value::Binary(Vec::new())
                    } else {
                        Au3Value::String(String::new())
                    });
                }
                let to_read = count.unwrap_or(size - fh.pos as i64).max(0);
                match eng
                    .rt
                    .au3_desktop()
                    .read_file_at(fh.os_handle, fh.pos as i64, to_read)
                {
                    Ok(bytes) => {
                        let got = bytes.len();
                        if let Some(slot) = eng.file_handles.get_mut(&id) {
                            slot.pos += got as u64;
                        }
                        eng.extended_code = got as i32;
                        if (fh.flags & 16) != 0 {
                            Ok(Au3Value::Binary(bytes))
                        } else {
                            let text = decode_bytes(&bytes, fh.flags);
                            eng.extended_code = text.chars().count() as i32;
                            Ok(Au3Value::String(text))
                        }
                    }
                    Err(_) => {
                        eng.set_error(1, 0);
                        Ok(Au3Value::String(String::new()))
                    }
                }
            } else {
                let path = args[0].to_au3_string();
                match eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) {
                    Ok(bytes) => {
                        let text = decode_bytes(&bytes, 0);
                        let res = match count {
                            Some(n) if n >= 0 => text.chars().take(n as usize).collect(),
                            _ => text,
                        };
                        eng.extended_code = res.chars().count() as i32;
                        Ok(Au3Value::String(res))
                    }
                    Err(_) => {
                        eng.set_error(1, 0);
                        Ok(Au3Value::String(String::new()))
                    }
                }
            }
        }
        "filereadline" => {
            need_args("FileReadLine", args, 1, 2, line)?;
            let req_line = args.get(1).map(|v| v.to_i64());
            let (path, handle_id, cursor) = match args[0] {
                Au3Value::Int32(_) | Au3Value::Int64(_) => {
                    let id = args[0].to_i64() as i32;
                    let Some(fh) = eng.file_handles.get(&id) else {
                        eng.set_error(1, 0);
                        return Ok(Au3Value::String(String::new()));
                    };
                    (fh.path.clone(), Some(id), fh.line_cursor)
                }
                _ => (args[0].to_au3_string(), None, 0),
            };
            let Ok(bytes) = eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) else {
                eng.set_error(1, 0);
                return Ok(Au3Value::String(String::new()));
            };
            let text = decode_bytes(&bytes, 0);
            let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
            let target_idx = match req_line {
                Some(n) if n >= 1 => (n - 1) as usize,
                _ => cursor,
            };
            if target_idx >= lines.len() || (lines.len() == 1 && lines[0].is_empty() && bytes.is_empty()) {
                eng.set_error(-1, 0);
                return Ok(Au3Value::String(String::new()));
            }
            if let Some(id) = handle_id
                && req_line.is_none()
                && let Some(fh) = eng.file_handles.get_mut(&id)
            {
                fh.line_cursor = target_idx + 1;
            }
            Ok(Au3Value::String(lines[target_idx].to_string()))
        }
        "filereadtoarray" => {
            need_args("FileReadToArray", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) {
                Ok(bytes) => {
                    let text = decode_bytes(&bytes, 0);
                    let mut lines: Vec<Au3Value> = text
                        .split('\n')
                        .map(|l| Au3Value::String(l.trim_end_matches('\r').to_string()))
                        .collect();
                    if text.ends_with('\n') && lines.last() == Some(&Au3Value::String(String::new())) {
                        lines.pop();
                    }
                    eng.extended_code = lines.len() as i32;
                    Ok(Au3Value::Array(Box::new(Au3Array::from_1d(lines))))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "filewrite" | "filewriteline" => {
            need_args("FileWrite", args, 2, 2, line)?;
            let is_line = lower == "filewriteline";
            let is_handle = matches!(args[0], Au3Value::Int32(_) | Au3Value::Int64(_));
            if is_handle {
                let id = args[0].to_i64() as i32;
                let Some(fh) = eng.file_handles.get(&id).cloned() else {
                    return Ok(Au3Value::Int32(0));
                };
                let bytes = match &args[1] {
                    Au3Value::Binary(b) if !is_line => b.clone(),
                    other => {
                        let mut s = other.to_au3_string();
                        if is_line && !s.ends_with('\n') {
                            s.push_str("\r\n");
                        }
                        encode_text(&s, fh.flags)
                    }
                };
                match eng
                    .rt
                    .au3_desktop()
                    .write_file_at(fh.os_handle, fh.pos as i64, &bytes)
                {
                    Ok(written) => {
                        if let Some(slot) = eng.file_handles.get_mut(&id) {
                            slot.pos += written as u64;
                        }
                        Ok(Au3Value::Int32(1))
                    }
                    Err(_) => Ok(Au3Value::Int32(0)),
                }
            } else {
                let path = args[0].to_au3_string();
                let mut s = args[1].to_au3_string();
                if is_line && !s.ends_with('\n') {
                    s.push_str("\r\n");
                }
                let ok = eng
                    .rt
                    .au3_desktop()
                    .append_file(&path, s.as_bytes(), &[])
                    .is_ok();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            }
        }

        // ---- File Find / Operations / Metadata ----
        "filefindfirstfile" => {
            need_args("FileFindFirstFile", args, 1, 1, line)?;
            let pattern = args[0].to_au3_string();
            let (dir, pat) = split_parent_pattern(&pattern);
            match eng.rt.au3_desktop().list_files(&dir, &pat, "FD") {
                Ok(list) if !list.is_empty() => {
                    let entries: Vec<(String, bool)> = list
                        .into_iter()
                        .map(|full| {
                            let is_dir = eng
                                .rt
                                .au3_desktop()
                                .file_attributes(&full)
                                .map(|a| a.iter().any(|f| f == "D"))
                                .unwrap_or(false);
                            (file_name_part(&full), is_dir)
                        })
                        .collect();
                    let id = eng.alloc_find_handle(Au3FindHandle { entries, cursor: 0 });
                    Ok(Au3Value::Int32(id))
                }
                _ => Ok(Au3Value::Int32(-1)),
            }
        }
        "filefindnextfile" => {
            need_args("FileFindNextFile", args, 1, 2, line)?;
            let id = args[0].to_i64() as i32;
            if let Some(fh) = eng.find_handles.get_mut(&id)
                && fh.cursor < fh.entries.len()
            {
                let (name, is_dir) = fh.entries[fh.cursor].clone();
                fh.cursor += 1;
                eng.extended_code = if is_dir { 1 } else { 0 };
                return Ok(Au3Value::String(name));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "fileexists" => {
            need_args("FileExists", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let exists = eng.rt.au3_desktop().file_attributes(&path).is_ok();
            Ok(Au3Value::Int32(if exists { 1 } else { 0 }))
        }
        "filecopy" => {
            need_args("FileCopy", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            if (flag & 8) != 0 {
                let (parent, _) = split_parent_pattern(&dst);
                if !parent.is_empty() && parent != "." {
                    let _ = eng.rt.au3_desktop().create_dir(&parent);
                }
            }
            let ok = eng
                .rt
                .au3_desktop()
                .copy_file(&src, &dst, (flag & 1) != 0)
                .is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filemove" => {
            need_args("FileMove", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            if (flag & 8) != 0 {
                let (parent, _) = split_parent_pattern(&dst);
                if !parent.is_empty() && parent != "." {
                    let _ = eng.rt.au3_desktop().create_dir(&parent);
                }
            }
            let ok = eng
                .rt
                .au3_desktop()
                .move_file(&src, &dst, (flag & 1) != 0)
                .is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filedelete" => {
            need_args("FileDelete", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().delete_file(&path).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filerecycle" => {
            need_args("FileRecycle", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().recycle(&path).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filerecycleempty" => {
            need_args("FileRecycleEmpty", args, 0, 1, line)?;
            let drive = args.first().map(|v| v.to_au3_string());
            let ok = eng.rt.au3_desktop().empty_trash(drive.as_deref()).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filechangedir" => {
            need_args("FileChangeDir", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().set_working_directory(&path).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filegetattrib" => {
            need_args("FileGetAttrib", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().file_attributes(&path) {
                Ok(attrs) => {
                    let mut chars: Vec<char> = attrs.iter().flat_map(|s| s.chars()).collect();
                    let rank = |c: char| match c.to_ascii_uppercase() {
                        'R' => 0,
                        'A' => 1,
                        'S' => 2,
                        'H' => 3,
                        'N' => 4,
                        'D' => 5,
                        'O' => 6,
                        'C' => 7,
                        'T' => 8,
                        _ => 9,
                    };
                    chars.sort_by_key(|&c| rank(c));
                    Ok(Au3Value::String(chars.into_iter().collect()))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "filesetattrib" => {
            need_args("FileSetAttrib", args, 2, 3, line)?;
            let path = args[0].to_au3_string();
            let attrs: Vec<String> = args[1]
                .to_au3_string()
                .chars()
                .map(|c| c.to_string())
                .collect();
            let ok = eng.rt.au3_desktop().set_file_attributes(&path, &attrs).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filegetsize" => {
            need_args("FileGetSize", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().the_size_of_a_file(&path) {
                Ok(sz) => Ok(Au3Value::from_i64(sz)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "filegettime" => {
            need_args("FileGetTime", args, 1, 3, line)?;
            let path = args[0].to_au3_string();
            let which = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let format_flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            match eng.rt.au3_desktop().file_times(&path) {
                Ok((created, modified, accessed)) => {
                    let ts = match which {
                        1 => created,
                        2 => accessed,
                        _ => modified,
                    };
                    let s = format!("{ts:014}");
                    if format_flag == 1 {
                        Ok(Au3Value::String(s))
                    } else {
                        let parts = vec![
                            Au3Value::String(s.get(0..4).unwrap_or("1970").to_string()),
                            Au3Value::String(s.get(4..6).unwrap_or("01").to_string()),
                            Au3Value::String(s.get(6..8).unwrap_or("01").to_string()),
                            Au3Value::String(s.get(8..10).unwrap_or("00").to_string()),
                            Au3Value::String(s.get(10..12).unwrap_or("00").to_string()),
                            Au3Value::String(s.get(12..14).unwrap_or("00").to_string()),
                        ];
                        Ok(Au3Value::Array(Box::new(Au3Array::from_1d(parts))))
                    }
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "filesettime" => {
            need_args("FileSetTime", args, 2, 4, line)?;
            let path = args[0].to_au3_string();
            let ts = args[1].to_au3_string().parse::<i64>().ok();
            let which = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let (c, m, a) = match which {
                1 => (ts, None, None),
                2 => (None, None, ts),
                _ => (None, ts, None),
            };
            let ok = eng.rt.au3_desktop().set_file_times(&path, c, m, a).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filegetencoding" => {
            need_args("FileGetEncoding", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) {
                Ok(bytes) => {
                    let enc = if bytes.starts_with(&[0xFF, 0xFE]) {
                        32 // UTF16 LE
                    } else if bytes.starts_with(&[0xFE, 0xFF]) {
                        64 // UTF16 BE
                    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                        128 // UTF8 with BOM
                    } else if core::str::from_utf8(&bytes).is_ok() {
                        256 // UTF8 no BOM
                    } else {
                        512 // ANSI
                    };
                    Ok(Au3Value::Int32(enc))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(-1))
                }
            }
        }
        "filegetlongname" => {
            need_args("FileGetLongName", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().canonical_path(&path) {
                Ok(p) => Ok(Au3Value::String(p)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(path))
                }
            }
        }
        "filegetshortname" => {
            need_args("FileGetShortName", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().short_path_of(&path) {
                Ok(p) => Ok(Au3Value::String(p)),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(path))
                }
            }
        }
        "filegetversion" => {
            need_args("FileGetVersion", args, 1, 2, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::String("0.0.0.0".to_string()))
        }
        "filecreateshortcut" => {
            need_args("FileCreateShortcut", args, 2, 9, line)?;
            let target = args[0].to_au3_string();
            let lnk = args[1].to_au3_string();
            let work = args.get(2).map(|v| v.to_au3_string()).unwrap_or_default();
            let sargs = args.get(3).map(|v| v.to_au3_string()).unwrap_or_default();
            let desc = args.get(4).map(|v| v.to_au3_string()).unwrap_or_default();
            let icon = args.get(5).map(|v| v.to_au3_string()).unwrap_or_default();
            let hotkey = args.get(6).map(|v| v.to_au3_string()).unwrap_or_default();
            let icon_num = args.get(7).map(|v| v.to_i64()).unwrap_or(0);
            let state = args.get(8).map(|v| v.to_i64()).unwrap_or(1);
            let ok = eng
                .rt
                .au3_desktop()
                .create_shortcut(&target, &lnk, &work, &sargs, &desc, &icon, &hotkey, icon_num, state)
                .is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "filegetshortcut" => {
            need_args("FileGetShortcut", args, 1, 1, line)?;
            let lnk = args[0].to_au3_string();
            match eng.rt.au3_desktop().read_shortcut(&lnk) {
                Ok(sc) => {
                    let arr = vec![
                        Au3Value::String(sc.0),
                        Au3Value::String(sc.1),
                        Au3Value::String(sc.2),
                        Au3Value::String(sc.3),
                        Au3Value::String(sc.4),
                        Au3Value::String(sc.5),
                        Au3Value::String(sc.6),
                    ];
                    Ok(Au3Value::Array(Box::new(Au3Array::from_1d(arr))))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "filecreatentfslink" => {
            need_args("FileCreateNTFSLink", args, 2, 3, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "fileinstall" => {
            need_args("FileInstall", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            let overwrite = args.get(2).map(|v| v.to_i64()).unwrap_or(0) != 0;
            let ok = eng.rt.au3_desktop().copy_file(&src, &dst, overwrite).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "fileopendialog" | "filesavedialog" | "fileselectfolder" => {
            need_args(lower, args, 2, 6, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }

        // ---- Directories ----
        "dircreate" => {
            need_args("DirCreate", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let ok = eng.rt.au3_desktop().create_dir(&path).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "dirremove" => {
            need_args("DirRemove", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            let recurse = args.get(1).map(|v| v.to_i64()).unwrap_or(0) != 0;
            let ok = eng.rt.au3_desktop().dir_delete(&path, recurse).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "dircopy" => {
            need_args("DirCopy", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            let overwrite = args.get(2).map(|v| v.to_i64()).unwrap_or(0) != 0;
            let ok = eng.rt.au3_desktop().copy_dir(&src, &dst, overwrite).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "dirmove" => {
            need_args("DirMove", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            let overwrite = args.get(2).map(|v| v.to_i64()).unwrap_or(0) != 0;
            let ok = eng.rt.au3_desktop().move_dir(&src, &dst, overwrite).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "dirgetsize" => {
            need_args("DirGetSize", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let mode = if (flag & 2) != 0 { "FD" } else { "FDR" };
            match eng.rt.au3_desktop().list_files(&path, "*", mode) {
                Ok(entries) => {
                    let mut total_bytes: i64 = 0;
                    let mut file_count: i64 = 0;
                    let mut dir_count: i64 = 0;
                    for p in entries {
                        let is_dir = eng
                            .rt
                            .au3_desktop()
                            .file_attributes(&p)
                            .map(|a| a.iter().any(|x| x == "D"))
                            .unwrap_or(false);
                        if is_dir {
                            dir_count += 1;
                        } else {
                            file_count += 1;
                            total_bytes += eng.rt.au3_desktop().the_size_of_a_file(&p).unwrap_or(0);
                        }
                    }
                    if (flag & 1) != 0 {
                        Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                            Au3Value::from_i64(total_bytes),
                            Au3Value::from_i64(file_count),
                            Au3Value::from_i64(dir_count),
                        ]))))
                    } else {
                        Ok(Au3Value::from_i64(total_bytes))
                    }
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(-1))
                }
            }
        }

        // ---- INI ----
        "iniread" => {
            need_args("IniRead", args, 4, 4, line)?;
            let path = args[0].to_au3_string();
            let sec = args[1].to_au3_string();
            let key = args[2].to_au3_string();
            let def = args[3].to_au3_string();
            let val = eng
                .rt
                .au3_desktop()
                .ini_read(&path, &sec, &key, &def)
                .unwrap_or(def);
            Ok(Au3Value::String(val))
        }
        "iniwrite" => {
            need_args("IniWrite", args, 4, 4, line)?;
            let path = args[0].to_au3_string();
            let sec = args[1].to_au3_string();
            let key = args[2].to_au3_string();
            let val = args[3].to_au3_string();
            let ok = eng.rt.au3_desktop().ini_write(&path, &sec, &key, &val).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "inidelete" => {
            need_args("IniDelete", args, 2, 3, line)?;
            let path = args[0].to_au3_string();
            let sec = args[1].to_au3_string();
            let key = args.get(2).map(|v| v.to_au3_string()).unwrap_or_default();
            let ok = eng.rt.au3_desktop().ini_delete(&path, &sec, &key).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "inireadsectionnames" => {
            need_args("IniReadSectionNames", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            let Ok(bytes) = eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) else {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(1));
            };
            let text = decode_bytes(&bytes, 0);
            let mut names = Vec::new();
            for l in text.lines() {
                let t = l.trim();
                if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                    names.push(inner.to_string());
                }
            }
            if names.is_empty() {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(1));
            }
            let mut data = Vec::with_capacity(names.len() + 1);
            data.push(Au3Value::Int32(names.len() as i32));
            for n in names {
                data.push(Au3Value::String(n));
            }
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(data))))
        }
        "inireadsection" => {
            need_args("IniReadSection", args, 2, 2, line)?;
            let path = args[0].to_au3_string();
            let wanted = args[1].to_au3_string();
            let Ok(bytes) = eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) else {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(1));
            };
            let text = decode_bytes(&bytes, 0);
            let mut in_sec = false;
            let mut pairs: Vec<(String, String)> = Vec::new();
            for l in text.lines() {
                let t = l.trim();
                if t.is_empty() || t.starts_with(';') {
                    continue;
                }
                if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                    in_sec = inner.eq_ignore_ascii_case(&wanted);
                    continue;
                }
                if in_sec && let Some((k, v)) = t.split_once('=') {
                    pairs.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
            if pairs.is_empty() {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(1));
            }
            let rows = pairs.len() + 1;
            let mut data = Vec::with_capacity(rows * 2);
            data.push(Au3Value::Int32(pairs.len() as i32));
            data.push(Au3Value::String(String::new()));
            for (k, v) in pairs {
                data.push(Au3Value::String(k));
                data.push(Au3Value::String(v));
            }
            Ok(Au3Value::Array(Box::new(Au3Array::from_2d(rows, 2, data))))
        }
        "inirenamesection" => {
            need_args("IniRenameSection", args, 3, 4, line)?;
            let path = args[0].to_au3_string();
            let old_sec = args[1].to_au3_string();
            let new_sec = args[2].to_au3_string();
            let Ok(bytes) = eng.rt.au3_desktop().read_the_bytes_of_a_file(&path) else {
                return Ok(Au3Value::Int32(0));
            };
            let text = decode_bytes(&bytes, 0);
            let mut out = String::new();
            let mut renamed = false;
            for l in text.lines() {
                let t = l.trim();
                if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
                    && inner.eq_ignore_ascii_case(&old_sec)
                {
                    out.push_str(&format!("[{new_sec}]\r\n"));
                    renamed = true;
                    continue;
                }
                out.push_str(l);
                out.push_str("\r\n");
            }
            if renamed && eng.rt.au3_desktop().write_file(&path, &out).is_ok() {
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "iniwritesection" => {
            need_args("IniWriteSection", args, 3, 4, line)?;
            let path = args[0].to_au3_string();
            let sec = args[1].to_au3_string();
            let _ = eng.rt.au3_desktop().ini_delete(&path, &sec, "");
            match &args[2] {
                Au3Value::Array(arr) if arr.dims.len() == 2 && arr.dims[1] >= 2 => {
                    let start = args.get(3).map(|v| v.to_i64().max(0) as usize).unwrap_or(1);
                    let cols = arr.dims[1];
                    for r in start..arr.dims[0] {
                        let k = arr.data[r * cols].to_au3_string();
                        let v = arr.data[r * cols + 1].to_au3_string();
                        let _ = eng.rt.au3_desktop().ini_write(&path, &sec, &k, &v);
                    }
                }
                other => {
                    for l in other.to_au3_string().lines() {
                        if let Some((k, v)) = l.split_once('=') {
                            let _ = eng
                                .rt
                                .au3_desktop()
                                .ini_write(&path, &sec, k.trim(), v.trim());
                        }
                    }
                }
            }
            Ok(Au3Value::Int32(1))
        }

        // ---- Registry ----
        "regread" => {
            need_args("RegRead", args, 2, 2, line)?;
            let key = normalize_reg_key(&args[0].to_au3_string());
            let name = args[1].to_au3_string();
            match eng.rt.au3_desktop().registry_value(&key, &name) {
                Ok(Some((val, kind))) => {
                    let ext = match kind.to_ascii_uppercase().as_str() {
                        "REG_SZ" => 1,
                        "REG_EXPAND_SZ" => 2,
                        "REG_BINARY" => 3,
                        "REG_DWORD" => 4,
                        "REG_MULTI_SZ" => 7,
                        "REG_QWORD" => 11,
                        _ => 1,
                    };
                    eng.extended_code = ext;
                    if (ext == 4 || ext == 11)
                        && let Ok(n) = val.parse::<i64>()
                    {
                        return Ok(Au3Value::from_i64(n));
                    }
                    Ok(Au3Value::String(val))
                }
                Ok(None) => {
                    eng.set_error(-1, 0);
                    Ok(Au3Value::String(String::new()))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "regwrite" => {
            need_args("RegWrite", args, 1, 4, line)?;
            let key = normalize_reg_key(&args[0].to_au3_string());
            if args.len() == 1 {
                let ok = eng.rt.au3_desktop().registry_create_key(&key).is_ok();
                return Ok(Au3Value::Int32(if ok { 1 } else { 0 }));
            }
            let name = args[1].to_au3_string();
            let kind = args
                .get(2)
                .map(|v| v.to_au3_string())
                .unwrap_or_else(|| "REG_SZ".to_string());
            let val = args.get(3).map(|v| v.to_au3_string()).unwrap_or_default();
            let ok = eng
                .rt
                .au3_desktop()
                .registry_write(&key, &name, &kind, &val)
                .is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "regdelete" => {
            need_args("RegDelete", args, 1, 2, line)?;
            let key = normalize_reg_key(&args[0].to_au3_string());
            let ok = if let Some(val_name) = args.get(1) {
                eng.rt
                    .au3_desktop()
                    .registry_delete(&key, &val_name.to_au3_string())
                    .is_ok()
            } else {
                eng.rt.au3_desktop().registry_delete_key(&key).is_ok()
            };
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "regenumkey" => {
            need_args("RegEnumKey", args, 2, 2, line)?;
            let key = normalize_reg_key(&args[0].to_au3_string());
            let idx = args[1].to_i64();
            if idx < 1 {
                eng.set_error(-1, 0);
                return Ok(Au3Value::String(String::new()));
            }
            match eng.rt.au3_desktop().registry_enumerate(&key, "K", true) {
                Ok(entries) => {
                    if let Some(entry) = entries.get((idx - 1) as usize) {
                        Ok(Au3Value::String(entry.name.clone()))
                    } else {
                        eng.set_error(1, 0);
                        Ok(Au3Value::String(String::new()))
                    }
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "regenumval" => {
            need_args("RegEnumVal", args, 2, 2, line)?;
            let key = normalize_reg_key(&args[0].to_au3_string());
            let idx = args[1].to_i64();
            if idx < 1 {
                eng.set_error(-1, 0);
                return Ok(Au3Value::String(String::new()));
            }
            match eng.rt.au3_desktop().registry_enumerate(&key, "V", true) {
                Ok(entries) => {
                    if let Some(entry) = entries.get((idx - 1) as usize) {
                        Ok(Au3Value::String(entry.name.clone()))
                    } else {
                        eng.set_error(1, 0);
                        Ok(Au3Value::String(String::new()))
                    }
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }

        // ---- Drives ----
        "drivegetdrive" => {
            need_args("DriveGetDrive", args, 1, 1, line)?;
            let filter = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_list() {
                Ok(drives) => {
                    let filtered: Vec<String> = drives
                        .into_iter()
                        .filter(|d| {
                            if filter.eq_ignore_ascii_case("ALL") {
                                true
                            } else {
                                eng.rt
                                    .au3_desktop()
                                    .drive_type(d)
                                    .ok()
                                    .flatten()
                                    .is_some_and(|t| t.eq_ignore_ascii_case(&filter))
                            }
                        })
                        .collect();
                    if filtered.is_empty() {
                        eng.set_error(1, 0);
                        return Ok(Au3Value::Int32(0));
                    }
                    let mut data = Vec::with_capacity(filtered.len() + 1);
                    data.push(Au3Value::Int32(filtered.len() as i32));
                    for d in filtered {
                        data.push(Au3Value::String(d));
                    }
                    Ok(Au3Value::Array(Box::new(Au3Array::from_1d(data))))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "drivegetfilesystem" => {
            need_args("DriveGetFileSystem", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive(&path) {
                Ok(Some(d)) => Ok(Au3Value::String(d.filesystem)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "drivegetlabel" => {
            need_args("DriveGetLabel", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_label(&path) {
                Ok(Some(lbl)) => Ok(Au3Value::String(lbl)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "drivegetserial" => {
            need_args("DriveGetSerial", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_serial(&path) {
                Ok(Some(s)) => Ok(Au3Value::String(s)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "drivegettype" => {
            need_args("DriveGetType", args, 1, 2, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_type(&path) {
                Ok(Some(t)) => Ok(Au3Value::String(t)),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "drivesetlabel" => {
            need_args("DriveSetLabel", args, 2, 2, line)?;
            let path = args[0].to_au3_string();
            let lbl = args[1].to_au3_string();
            let ok = eng.rt.au3_desktop().drive_set_label(&path, &lbl).is_ok();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "drivespacefree" | "drivespacetotal" => {
            need_args(lower, args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_space(&path) {
                Ok(Some(sp)) => {
                    let bytes = if lower == "drivespacefree" {
                        sp.free
                    } else {
                        sp.capacity
                    };
                    // AutoIt returns MB as Double
                    Ok(Au3Value::Double((bytes as f64) / (1024.0 * 1024.0)))
                }
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "drivestatus" => {
            need_args("DriveStatus", args, 1, 1, line)?;
            let path = args[0].to_au3_string();
            match eng.rt.au3_desktop().drive_status(&path) {
                Ok(Some(st)) => Ok(Au3Value::String(st.to_ascii_uppercase())),
                _ => Ok(Au3Value::String("INVALID".to_string())),
            }
        }
        "cdtray" => {
            need_args("CDTray", args, 2, 2, line)?;
            let path = args[0].to_au3_string();
            let status = args[1].to_au3_string();
            let ok = if status.eq_ignore_ascii_case("open") {
                eng.rt.au3_desktop().drive_eject(&path).is_ok()
            } else {
                eng.rt.au3_desktop().drive_retract(&path).is_ok()
            };
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "drivemapadd" | "drivemapdel" | "drivemapget" => {
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }

        _ => Err(err(format!("Unimplemented AutoIt IO built-in: {lower}"), line)),
    }
}
