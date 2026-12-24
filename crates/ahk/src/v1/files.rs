//! The patterns of the files of the v1.
//!
//! Measured on the binary of v1.1.37.02: the source of the
//! `FileCopy`, of the `FileMove` and of the `FileDelete` of the v1 may be a
//! pattern, and the command does the thing to every file that matches it.
//! The pattern is the pattern of the v2 -- the `*` and the `?`, in the last
//! part of the path -- and the folder of the path is not a pattern.
//!
//! The `ErrorLevel` of the commands of the v1 is the number of the files
//! that could not be done, and the v1 goes on: the `ErrorLevel` is the only
//! report of it.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, Value};

/// The files that a pattern of the v1 matches.
///
/// The machine is asked for them: the tree opens no folder of its own. The
/// pattern is the whole path, and the machine takes the folder of it and the
/// name of it apart.
pub(crate) fn the_files_of_the_pattern(
    rt: &mut Runtime<'_>,
    pattern: &str,
    line: u32,
) -> Result<Vec<String>, RuntimeError> {
    let folder = rt
        .desktop()
        .working_directory()
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    rt.desktop()
        .list_files(&folder, pattern, "")
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })
}

/// Whether the path is a pattern: it carries a wildcard.
pub(crate) fn is_a_pattern(path: &str) -> bool {
    path.contains('*') || path.contains('?')
}

/// The name of a file, in the path of it.
pub(crate) fn the_name_of_the_file(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(index) => &path[index + 1..],
        None => path,
    }
}

/// The path of a file in a folder.
///
/// The separator is the one of the machine: the paths that the machine gives
/// carry it, and the folder of the script may end with one already.
pub(crate) fn the_path_in_the_folder(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        return name.to_string();
    }
    if folder.ends_with('/') || folder.ends_with('\\') {
        return format!("{folder}{name}");
    }
    let sep = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!("{folder}{sep}{name}")
}

/// Resolve destination path for v1 `FileCopy` and `FileMove`, handling wildcard
/// destination patterns (e.g. `*.bak`) and existing directories without a trailing slash.
pub(crate) fn the_destination_of_the_copy(
    rt: &mut Runtime<'_>,
    from: &str,
    file: &str,
    to: &str,
) -> String {
    let name = the_name_of_the_file(file);
    if is_a_pattern(to) {
        let (to_dir, to_pat) = match to.rfind(['/', '\\']) {
            Some(at) => (&to[..at], &to[at + 1..]),
            None => ("", to),
        };
        let renamed = if let Some((pat_stem, pat_ext)) = to_pat.rsplit_once('.') {
            let (f_stem, f_ext) = match name.rsplit_once('.') {
                Some((s, e)) => (s, e),
                None => (name, ""),
            };
            let new_stem = pat_stem.replace('*', f_stem);
            let new_ext = if pat_ext == "*" { f_ext.to_string() } else { pat_ext.replace('*', f_ext) };
            if new_ext.is_empty() {
                new_stem
            } else {
                format!("{new_stem}.{new_ext}")
            }
        } else {
            to_pat.replace('*', name)
        };
        return the_path_in_the_folder(to_dir, &renamed);
    }
    if is_a_pattern(from)
        || to.ends_with('/')
        || to.ends_with('\\')
        || rt.desktop()
            .attributes_of_the_pattern(to, "D")
            .is_ok_and(|attrs| !attrs.is_empty())
    {
        return the_path_in_the_folder(to, name);
    }
    to.to_string()
}

/// `FileOpen(FileName, Mode, Encoding)`: open a file and answer it.
///
/// Measured on the binary of v1.1.37.02 and read in the source of it
/// (`TextIO.cpp`, `BIF_FileOpen`): the v1 does not fail when the file
/// cannot be opened: it answers zero, and the error that the machine left
/// is the `A_LastError` of the script. The mode is a pure number -- the
/// flags of `TextStream` -- or the access letter followed by the flags:
/// the newline and the carriage return choose the translation of the ends
/// of the lines, and a dash with the letters of the sharing says what the
/// file does not share.
///
/// An invalid mode or an invalid encoding answers zero and sets the
/// `A_LastError` to 87 (`ERROR_INVALID_PARAMETER`); inside a `try` the v1
/// throws with `FileOpen` for the `What` and "Parameter #2 invalid." for
/// the `Message` -- the label of the source names the second parameter
/// for the encoding too.
pub(crate) fn file_open(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    variant: u8,
) -> Result<Value, RuntimeError> {
    let mut arguments = values.to_vec();
    let mode = match arguments
        .get(1)
        .and_then(|value| the_mode_of_the_file_open_of_the_v1(value, rt))
    {
        Some(TheModeOfTheFileOpenOfTheV1::Mode(mode)) => mode,
        // The `h` mode is a handle of the machine: the tree opens no file
        // from a handle, and the answer is zero.
        Some(TheModeOfTheFileOpenOfTheV1::Handle) => return Ok(Value::Int(0)),
        None => return the_invalid_parameter_of_the_file_open(rt, line),
    };
    arguments[1] = Value::Text(mode.into());
    if let Some(encoding) = arguments.get(2) {
        if matches!(encoding, Value::Unset | Value::Skipped) {
            arguments.truncate(2);
        } else {
            match the_encoding_of_the_file_open_of_the_v1(encoding, rt) {
                Some(name) => arguments[2] = Value::Text(name.into()),
                None => return the_invalid_parameter_of_the_file_open(rt, line),
            }
        }
    }
    match crate::core_ops::fs_reg::file_open(rt, &arguments, line, variant) {
        Ok(value) => {
            // The source keeps the error of the machine even on success.
            rt.remember_the_last_error(0);
            Ok(value)
        }
        Err(error) => {
            // The v1 answers zero and does not fail, unless a `try` is
            // active. The number in front of the reason of the desktop is
            // the error of the machine.
            let code = the_code_of_the_reason_of_the_desktop(&error.message).unwrap_or(0);
            rt.remember_the_last_error(code);
            if rt.in_a_try_block() {
                return Err(crate::v1::the_exception_of_a_command(
                    rt,
                    "FileOpen",
                    "Failed to open file.",
                    line,
                ));
            }
            Ok(Value::Int(0))
        }
    }
}

/// The invalid parameter of the `FileOpen` of the v1.
fn the_invalid_parameter_of_the_file_open(
    rt: &mut Runtime<'_>,
    line: u32,
) -> Result<Value, RuntimeError> {
    rt.remember_the_last_error(87);
    if rt.in_a_try_block() {
        return Err(crate::v1::the_exception_of_a_command(
            rt,
            "FileOpen",
            "Parameter #2 invalid.",
            line,
        ));
    }
    Ok(Value::Int(0))
}

/// The number in front of the text of a failure of the desktop.
fn the_code_of_the_reason_of_the_desktop(reason: &str) -> Option<i64> {
    let rest = reason.strip_prefix('(')?;
    let (code, _) = rest.split_once(')')?;
    code.parse().ok()
}

/// The mode of the `FileOpen` of the v1.
enum TheModeOfTheFileOpenOfTheV1 {
    /// The access and the flags, in the spelling that the tree reads.
    Mode(String),
    /// The access is a handle of the machine.
    Handle,
}

/// The mode of the `FileOpen` of the v1.
///
/// Read in the source of v1.1.37.02 (`TextIO.cpp`, `BIF_FileOpen`): the
/// mode is a pure number -- the flags of `TextStream` -- or the access
/// letter (`r`, `rw`, `w`, `a` or `h`) followed by `\n` for the CRLF
/// translation, `\r` for the orphan carriage return, spaces and tabs,
/// and the `-` groups of the sharing. A quoted literal number is refused
/// by the source and taken as a flag here too; the caller of the tree
/// does not tell a quoted number from a variable that holds one.
fn the_mode_of_the_file_open_of_the_v1(
    value: &Value,
    rt: &Runtime<'_>,
) -> Option<TheModeOfTheFileOpenOfTheV1> {
    if let Some(flags) = the_number_of_a_pure_number_of_the_v1(value) {
        return Some(the_mode_of_the_flags_of_the_v1(flags));
    }
    the_mode_of_a_text_of_the_v1(&value.to_text_in(rt))
}

/// The mode of the `FileOpen` of the v1 written as text.
fn the_mode_of_a_text_of_the_v1(mode: &str) -> Option<TheModeOfTheFileOpenOfTheV1> {
    let text = mode.trim_start_matches([' ', '\t']);
    let letters: Vec<char> = text.chars().collect();
    if letters.is_empty() {
        return None;
    }
    let (access, mut at) = match letters[0].to_ascii_lowercase() {
        'r' => {
            if letters
                .get(1)
                .is_some_and(|letter| letter.eq_ignore_ascii_case(&'w'))
            {
                ("rw", 2)
            } else {
                ("r", 1)
            }
        }
        'w' => ("w", 1),
        'a' => ("a", 1),
        'h' => return Some(TheModeOfTheFileOpenOfTheV1::Handle),
        _ => return None,
    };
    let mut allowed = 7u8;
    let mut crlf = false;
    let mut orphan_cr = false;
    while at < letters.len() {
        let flag = letters[at].to_ascii_lowercase();
        at += 1;
        match flag {
            '\n' => crlf = true,
            '\r' => orphan_cr = true,
            ' ' | '\t' => {}
            '-' => {
                let mut any = false;
                while at < letters.len() {
                    let bit = match letters[at].to_ascii_lowercase() {
                        'r' => 1,
                        'w' => 2,
                        'd' => 4,
                        _ => break,
                    };
                    allowed &= !bit;
                    any = true;
                    at += 1;
                }
                // A dash with no letter denies the three of them.
                if !any {
                    allowed = 0;
                }
            }
            _ => return None,
        }
    }
    let denied = 7 & !allowed;
    Some(TheModeOfTheFileOpenOfTheV1::Mode(the_mode_string_of_the_v1(
        access, denied, crlf, orphan_cr,
    )))
}

/// The mode of the flags of the machine, the way `TextStream` reads them.
///
/// Read in the source of v1.1.37.02 (`TextIO.h` and `TextIO.cpp`): the
/// access is the two low bits (0 read, 1 write, 2 append, 3 update), the
/// bit 0x10000000 is the handle, the bits 0x04 and 0x08 translate the
/// ends of the lines, and the bits 0x100, 0x200 and 0x400 are the sharing
/// that the file allows.
fn the_mode_of_the_flags_of_the_v1(flags: u32) -> TheModeOfTheFileOpenOfTheV1 {
    if flags & 0x1000_0000 != 0 {
        return TheModeOfTheFileOpenOfTheV1::Handle;
    }
    let access = match flags & 3 {
        0 => "r",
        1 => "w",
        2 => "a",
        _ => "rw",
    };
    let mut allowed = 0u8;
    if flags & 0x0000_0100 != 0 {
        allowed |= 1;
    }
    if flags & 0x0000_0200 != 0 {
        allowed |= 2;
    }
    if flags & 0x0000_0400 != 0 {
        allowed |= 4;
    }
    let denied = 7 & !allowed;
    let crlf = flags & 0x04 != 0;
    let orphan_cr = flags & 0x08 != 0;
    TheModeOfTheFileOpenOfTheV1::Mode(the_mode_string_of_the_v1(
        access, denied, crlf, orphan_cr,
    ))
}

/// The mode in the grammar that the tree reads.
fn the_mode_string_of_the_v1(access: &str, denied: u8, crlf: bool, orphan_cr: bool) -> String {
    let mut mode = String::from(access);
    if denied != 0 {
        mode.push('-');
        if denied & 1 != 0 {
            mode.push('r');
        }
        if denied & 2 != 0 {
            mode.push('w');
        }
        if denied & 4 != 0 {
            mode.push('d');
        }
    }
    if crlf {
        mode.push('\n');
    }
    if orphan_cr {
        mode.push('\r');
    }
    mode
}

/// The number of a pure number of the v1, when the value is one.
///
/// The source asks `TokenIsPureNumeric`: a number of the expression is
/// one, and so is a variable that holds a pure number; a text that is
/// not one takes the other path.
fn the_number_of_a_pure_number_of_the_v1(value: &Value) -> Option<u32> {
    match value {
        Value::Int(number) => Some(*number as u32),
        Value::Float(number) => Some(*number as i64 as u32),
        Value::Text(text) => {
            if !crate::v1::the_text_is_a_pure_number_of_the_v1(text.as_str()) {
                return None;
            }
            let number = value.to_number_strict().ok()?;
            Some(number as i64 as u32)
        }
        _ => None,
    }
}

/// The encoding of the `FileOpen` of the v1.
///
/// Read in the source of v1.1.37.02 (`TextIO.cpp`, `BIF_FileOpen` and
/// `script.h`, `Line::ConvertFileEncoding`): the parameter is a pure
/// number -- the code page, with the bit 0x80000000 saying that the file
/// has no byte order mark -- or a name: UTF-8, UTF-8-RAW, UTF-16,
/// UTF-16-RAW, CPnnn, or the empty text for the code page of the machine.
/// The `CP65001` and the `CP1200` are the names of the two Unicode pages.
fn the_encoding_of_the_file_open_of_the_v1(value: &Value, rt: &Runtime<'_>) -> Option<String> {
    if let Some(page) = the_number_of_a_pure_number_of_the_v1(value) {
        return Some(the_name_of_the_code_page(page));
    }
    the_name_of_an_encoding_text_of_the_v1(&value.to_text_in(rt))
}

/// The encoding of the `FileOpen` of the v1 written as text.
fn the_name_of_an_encoding_text_of_the_v1(text: &str) -> Option<String> {
    let lowered = text.to_ascii_lowercase();
    match lowered.as_str() {
        "" => return Some("CP0".to_string()),
        "utf-8" => return Some("UTF-8".to_string()),
        "utf-8-raw" => return Some("UTF-8-RAW".to_string()),
        "utf-16" => return Some("UTF-16".to_string()),
        "utf-16-raw" => return Some("UTF-16-RAW".to_string()),
        _ => {}
    }
    let digits = lowered.strip_prefix("cp")?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let page = digits.parse::<u32>().unwrap_or(0);
    Some(match page {
        0 => "CP0".to_string(),
        65001 => "UTF-8".to_string(),
        1200 => "UTF-16".to_string(),
        other => format!("CP{other}"),
    })
}

/// The name of the encoding of the v1, when the script gave the number of
/// the code page.
///
/// Measured on the binary of v1.1.37.02: the bit of the top of the number
/// says that the file has no byte order mark, and the zero is the code
/// page of the machine.
fn the_name_of_the_code_page(page: u32) -> String {
    let raw = page & 0x8000_0000 != 0;
    match page & !0x8000_0000 {
        0 => "CP0".to_string(),
        65001 => {
            if raw {
                "UTF-8-RAW".to_string()
            } else {
                "UTF-8".to_string()
            }
        }
        1200 => {
            if raw {
                "UTF-16-RAW".to_string()
            } else {
                "UTF-16".to_string()
            }
        }
        other => format!("CP{other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_mode_of(mode: &str) -> Option<String> {
        match the_mode_of_a_text_of_the_v1(mode)? {
            TheModeOfTheFileOpenOfTheV1::Mode(mode) => Some(mode),
            TheModeOfTheFileOpenOfTheV1::Handle => Some("h".to_string()),
        }
    }

    fn the_mode_of_the_flags(flags: u32) -> Option<String> {
        match the_mode_of_the_flags_of_the_v1(flags) {
            TheModeOfTheFileOpenOfTheV1::Mode(mode) => Some(mode),
            TheModeOfTheFileOpenOfTheV1::Handle => Some("h".to_string()),
        }
    }

    #[test]
    fn the_mode_of_the_file_open_of_the_v1_is_the_one_of_the_source() {
        assert_eq!(the_mode_of("r"), Some("r".to_string()));
        assert_eq!(the_mode_of("rw"), Some("rw".to_string()));
        assert_eq!(the_mode_of(" rw "), Some("rw".to_string()));
        assert_eq!(the_mode_of("W-R"), Some("w-r".to_string()));
        assert_eq!(the_mode_of("rw \t-d"), Some("rw-d".to_string()));
        assert_eq!(the_mode_of("r-"), Some("r-rwd".to_string()));
        assert_eq!(the_mode_of("r\n"), Some("r\n".to_string()));
        assert_eq!(the_mode_of("r\r"), Some("r\r".to_string()));
        assert_eq!(the_mode_of("r\r\n"), Some("r\n\r".to_string()));
        assert_eq!(the_mode_of("h"), Some("h".to_string()));
        assert_eq!(the_mode_of(""), None);
        assert_eq!(the_mode_of("q"), None);
        assert_eq!(the_mode_of("r-x"), None);
        assert_eq!(the_mode_of("r- w"), None);
        assert_eq!(the_mode_of("r?w"), None);
    }

    #[test]
    fn the_flags_of_the_file_open_of_the_v1_are_the_ones_of_the_source() {
        assert_eq!(the_mode_of_the_flags(0), Some("r-rwd".to_string()));
        assert_eq!(the_mode_of_the_flags(1), Some("w-rwd".to_string()));
        assert_eq!(the_mode_of_the_flags(2), Some("a-rwd".to_string()));
        assert_eq!(the_mode_of_the_flags(3), Some("rw-rwd".to_string()));
        assert_eq!(the_mode_of_the_flags(4), Some("r-rwd\n".to_string()));
        assert_eq!(the_mode_of_the_flags(8), Some("r-rwd\r".to_string()));
        assert_eq!(the_mode_of_the_flags(12), Some("r-rwd\n\r".to_string()));
        assert_eq!(the_mode_of_the_flags(0x100), Some("r-wd".to_string()));
        assert_eq!(the_mode_of_the_flags(0x700 | 1), Some("w".to_string()));
        assert_eq!(the_mode_of_the_flags(0x1000_0000), Some("h".to_string()));
    }

    #[test]
    fn the_encoding_of_the_file_open_of_the_v1_is_the_one_of_the_source() {
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("UTF-8"),
            Some("UTF-8".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("utf-8-raw"),
            Some("UTF-8-RAW".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("UTF-16"),
            Some("UTF-16".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("utf-16-raw"),
            Some("UTF-16-RAW".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("CP65001"),
            Some("UTF-8".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("cp1200"),
            Some("UTF-16".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("CP437"),
            Some("CP437".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1("CP0"),
            Some("CP0".to_string())
        );
        assert_eq!(
            the_name_of_an_encoding_text_of_the_v1(""),
            Some("CP0".to_string())
        );
        assert_eq!(the_name_of_an_encoding_text_of_the_v1("NOPE"), None);
        assert_eq!(the_name_of_an_encoding_text_of_the_v1("RAW"), None);
        assert_eq!(the_name_of_an_encoding_text_of_the_v1("CP"), None);
        assert_eq!(the_name_of_an_encoding_text_of_the_v1("CP 437"), None);
        assert_eq!(the_name_of_an_encoding_text_of_the_v1("UTF8"), None);
        assert_eq!(the_name_of_the_code_page(0), "CP0");
        assert_eq!(the_name_of_the_code_page(65001), "UTF-8");
        assert_eq!(the_name_of_the_code_page(1200), "UTF-16");
        assert_eq!(the_name_of_the_code_page(0x8000_0000 + 65001), "UTF-8-RAW");
        assert_eq!(the_name_of_the_code_page(0x8000_0000 + 1200), "UTF-16-RAW");
        assert_eq!(the_name_of_the_code_page(437), "CP437");
    }
}
