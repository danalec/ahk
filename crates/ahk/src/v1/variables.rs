//! The built-in variables of the v1 that the v2 does not carry.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the
//! value of each one of them, and the fact that a script may write only
//! one of them.
//!
//! The name of a built-in variable of the v1 has the prefix that the
//! dialect gives to every one of them: `A_Clipboard` and not `Clipboard`.
//! The table of the v2 carries the name without the prefix, and the two
//! conventions meet in the dialect, and nowhere else.
//!
//! The `ErrorLevel` is the one built-in variable of the v1 that has no
//! prefix: it is the last error of the run, and the commands that fail
//! write it.

use alloc::format;
use alloc::string::{String, ToString};

use crate::ast::AssignOp;
use crate::runtime::{Runtime, RuntimeError, Value};

/// The value of a built-in variable of the v1.
#[derive(Clone, Copy)]
enum TheValue {
    /// A text that the dialect answers.
    Text(&'static str),
    /// The value is the state of the runtime: the `A_AutoTrim` of the v1
    /// says whether the text of a legacy assignment is trimmed.
    TheTrim,
    /// The value is the state of the runtime: the `A_FormatFloat` and the
    /// `A_FormatInteger` of the v1 say the format of the numbers.
    TheFormats,
    /// The value is the state of the runtime: the `A_StringCaseSense` of the
    /// v1 says the sense of the case of the comparisons.
    TheCaseSense,
    /// The value is the state of the runtime: the `A_NumBatchLines` of the v1
    /// says the number of the lines that the script runs at once.
    TheBatchLines,
    /// The value is a flag of the settings: the v1 says the "On" and the
    /// "Off", and the v2 says the number one and zero.
    TheFlag(&'static str),
    /// The value is the encoding of the files: the v1 says the empty text
    /// for the code page of the machine.
    TheEncoding,
    /// The address of the first adapter of the machine.
    ///
    /// Measured on the binary of v1.1.37.02: the name of the
    /// first adapter of the machine of that day was "172.29.16.1".
    TheFirstAddress,
    /// The type of the operating system of the machine.
    ///
    /// Measured on the binary of v1.1.37.02: the name was
    /// "WIN32_NT", and it is a type of Windows.
    TheOsType,
    /// The value of `A_IconNumber`: the script icon number or blank text in v1.
    TheIconNumber,
    /// The name is carried and the runtime refuses it: the reason is here.
    ///
    /// No built-in variable of the v1 refuses any more (the `A_OSType` and
    /// the `A_IPAddress1` are answered by the machine), and
    /// the kind is kept for the next name that will need one.
    #[allow(dead_code)]
    Refused(&'static str),
}

/// The type of the operating system of the machine, as the v1 names it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the name of
/// the operating system of the machine of that day was "WIN32_NT".
///
/// The version of the operating system is the three numbers of it, and the
/// type of it is the name of the family: the "WIN32_NT" of a machine of
/// Windows, and the "Linux" of a machine that is not one.
fn the_type_of_the_operating_system(version: &str) -> String {
    // The version of a machine of Windows begins with a ten and a four:
    // the "10.0.26100" of the machine of that day.
    if version.starts_with("10.") {
        "WIN32_NT".to_string()
    } else {
        "Linux".to_string()
    }
}

/// The built-in variables of the v1 that the v2 does not carry, with the
/// value of each one.
///
/// Measured on the binary of AutoHotkey v1.1.37.02. Every
/// one of them is read-only, and the only one that a script may write is
/// the `A_Args`: the write of the others is refused with "Not allowed as an
/// output variable.".
const THE_VARIABLES: &[(&str, TheValue)] = &[
    // The arguments of the script: the runner reads the script on its
    // standard input, and a script that writes the name has its own.
    ("A_Args", TheValue::Text("")),
    // Measured: "On". The command `AutoTrim` turns the trim off, and the
    // value of the name follows it.
    ("A_AutoTrim", TheValue::TheTrim),
    // Measured: "10ms", updated live by `SetBatchLines`.
    ("A_BatchLines", TheValue::TheBatchLines),
    // The caret of the control that has the focus: the tree has none.
    ("A_CaretX", TheValue::Text("")),
    ("A_CaretY", TheValue::Text("")),
    // Measured on v1.1.37.02: default `A_IconNumber`, `A_IconTip`, `A_IsCompiled` are `""`.
    ("A_IconNumber", TheValue::TheIconNumber),
    ("A_IconTip", TheValue::Text("")),
    ("A_IsCompiled", TheValue::Text("")),
    // Measured on v1.1.37.02: the `A_IconHidden` of the v1 is "0", and the
    // `SetFormat` does not touch it.
    ("A_IconHidden", TheValue::Text("0")),
    // Measured: "1".
    ("A_DefaultGui", TheValue::Text("1")),
    // The list view and the tree view of the default: the tree has none.
    ("A_DefaultListView", TheValue::Text("")),
    ("A_DefaultTreeView", TheValue::Text("")),
    // Measured: the "A_DetectHiddenText" is the "On" and the
    // "A_DetectHiddenWindows" is the "Off". The v2 answers the number one
    // and zero, and the v1 answers the word.
    ("A_DetectHiddenText", TheValue::TheFlag("detecthiddentext")),
    (
        "A_DetectHiddenWindows",
        TheValue::TheFlag("detecthiddenwindows"),
    ),
    // The reason of the exit: the script has not exited yet.
    ("A_ExitReason", TheValue::Text("")),
    // Measured: the empty text for the code page of the machine, and the
    // name of the encoding for the rest -- the "UTF-8" after the command
    // that sets it.
    ("A_FileEncoding", TheValue::TheEncoding),
    // Measured: "0.6". The command `SetFormat` turns the format of the
    // floats, and the name of it follows it.
    ("A_FormatFloat", TheValue::TheFormats),
    // Measured: "D". The command `SetFormat` turns the format of the whole
    // numbers, and the name of it follows it.
    ("A_FormatInteger", TheValue::TheFormats),
    // The window and its controls: the tree has no GUI.
    ("A_Gui", TheValue::Text("")),
    ("A_GuiControl", TheValue::Text("")),
    ("A_GuiControlEvent", TheValue::Text("")),
    ("A_GuiEvent", TheValue::Text("")),
    ("A_GuiHeight", TheValue::Text("")),
    ("A_GuiWidth", TheValue::Text("")),
    ("A_GuiX", TheValue::Text("")),
    ("A_GuiY", TheValue::Text("")),
    // The address of the first adapter of the machine: the desktop of the
    // machine says it.
    ("A_IPAddress1", TheValue::TheFirstAddress),
    // Measured on v1.1.37.02: default `A_IconNumber`, `A_IconTip`, `A_IsCompiled` are `""`.
    ("A_IconNumber", TheValue::TheIconNumber),
    ("A_IconTip", TheValue::Text("")),
    ("A_IsCompiled", TheValue::Text("")),
    // Measured: "1".
    ("A_IsUnicode", TheValue::Text("1")),
    // Measured: "10ms".
    ("A_NumBatchLines", TheValue::TheBatchLines),
    // The type of the operating system: the machine says it.
    ("A_OSType", TheValue::TheOsType),
    // Measured: "Off". The command `StringCaseSense` turns the sense of
    // the case on and off, and the name of it follows it.
    ("A_StringCaseSense", TheValue::TheCaseSense),
    // Measured: the "On". The command `SetStoreCapsLockMode` turns it off,
    // and the name of it follows it.
    (
        "A_StoreCapsLockMode",
        TheValue::TheFlag("storecapslockmode"),
    ),
    // The last error of the run: the name has no prefix, and it is the only
    // one of the v1 that has not. Measured: the initial "0" is a text, and
    // the `SetFormat` does not touch it; a script may write it.
    ("ErrorLevel", TheValue::Text("0")),
    // The label of the thread that runs: the script is at its top.
    ("A_ThisLabel", TheValue::Text("")),
    // The menu of the thread that runs: the tree has none.
    ("A_ThisMenu", TheValue::Text("")),
    ("A_ThisMenuItem", TheValue::Text("")),
    ("A_ThisMenuItemPos", TheValue::Text("")),
];

/// The reason the name is not written: the v1 refuses it at the load.
const NOT_AN_OUTPUT: &str = "Not allowed as an output variable.";

/// The built-in variables that the v1 lets a script write.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// clipboard and the last error of the run are the two built-in variables of
/// the v1 that a script may write, and the arguments of the script are a
/// variable of the script. Every other one of them is refused, and the ones
/// that the v2 lets a script write -- the `A_Index`, the `A_ListLines` and
/// the rest -- are refused as well.
const THE_WRITABLE: &[&str] = &["a_args", "a_clipboard", "clipboard", "errorlevel"];

/// Explicit allowlist of shared built-in variable stems (lowercased, without
/// the `A_` prefix) carried by AutoHotkey v1.1.37.02.
///
/// Keeping an exhaustive allowlist ensures new v2 / v2.1 / KeySharp built-in
/// variables never silently leak into `v1` or `h1`.
pub const V1_SHARED_VARIABLE_STEMS: &[&str] = &[
    "ahkpath",
    "ahkversion",
    "appdata",
    "appdatacommon",
    "computername",
    "comspec",
    "controldelay",
    "coordmodecaret",
    "coordmodemenu",
    "coordmodemouse",
    "coordmodepixel",
    "coordmodetooltip",
    "cursor",
    "dd",
    "ddd",
    "dddd",
    "defaultmousespeed",
    "desktop",
    "desktopcommon",
    "detecthiddentext",
    "detecthiddenwindows",
    "endchar",
    "eventinfo",
    "fileencoding",
    "hour",
    "iconfile",
    "iconhidden",
    "iconnumber",
    "icontip",
    "index",
    "initialworkingdir",
    "is64bitos",
    "isadmin",
    "iscompiled",
    "iscritical",
    "ispaused",
    "issuspended",
    "keydelay",
    "keydelayplay",
    "keyduration",
    "keydurationplay",
    "language",
    "lasterror",
    "linefile",
    "linenumber",
    "listlines",
    "loopfield",
    "loopfileattrib",
    "loopfiledir",
    "loopfileext",
    "loopfilefullpath",
    "loopfilename",
    "loopfilepath",
    "loopfileshortname",
    "loopfileshortpath",
    "loopfilesize",
    "loopfilesizekb",
    "loopfilesizemb",
    "loopfiletimeaccessed",
    "loopfiletimecreated",
    "loopfiletimemodified",
    "loopreadline",
    "loopregkey",
    "loopregname",
    "loopregtimemodified",
    "loopregtype",
    "mday",
    "min",
    "mm",
    "mmm",
    "mmmm",
    "mon",
    "mousedelay",
    "mousedelayplay",
    "msec",
    "mydocuments",
    "now",
    "nowutc",
    "osversion",
    "priorhotkey",
    "priorkey",
    "programfiles",
    "programs",
    "programscommon",
    "ptrsize",
    "regview",
    "screendpi",
    "screenheight",
    "screenwidth",
    "scriptdir",
    "scriptfullpath",
    "scripthwnd",
    "scriptname",
    "sec",
    "sendlevel",
    "sendmode",
    "space",
    "startmenu",
    "startmenucommon",
    "startup",
    "startupcommon",
    "storecapslockmode",
    "tab",
    "temp",
    "thisfunc",
    "thishotkey",
    "tickcount",
    "timeidle",
    "timeidlekeyboard",
    "timeidlemouse",
    "timeidlephysical",
    "timesincepriorhotkey",
    "timesincethishotkey",
    "titlematchmode",
    "titlematchmodespeed",
    "username",
    "wday",
    "windelay",
    "windir",
    "workingdir",
    "yday",
    "year",
    "yweek",
    "yyyy",
    "clipboard",
];

/// Whether `stem_lower` (already lowercased, without `A_`) is a shared built-in
/// variable stem allowed in `v1`.
pub fn is_v1_shared_stem(stem_lower: &str) -> bool {
    V1_SHARED_VARIABLE_STEMS.contains(&stem_lower)
}

/// Whether `name` is an `A_<stem>` variable allowed via the shared v1 table.
pub fn is_v1_shared_a_variable(name: &str) -> bool {
    let wanted = name.to_lowercase();
    let Some(stem) = wanted.strip_prefix("a_") else {
        return false;
    };
    is_v1_shared_stem(stem)
}

/// Whether the v1 surface carries the built-in variable of this name (with or
/// without the `A_` prefix, as queried by surface tables).
pub fn carries_surface_variable(name: &str) -> bool {
    if carries(name) {
        return true;
    }
    let wanted = name.to_lowercase();
    if THE_WITHOUT_THE_PREFIX.contains(&wanted.as_str()) {
        return true;
    }
    let stem = wanted.strip_prefix("a_").unwrap_or(wanted.as_str());
    is_v1_shared_stem(stem)
}

/// Whether the v1 runtime treats `name` as a built-in variable at run time.
pub fn carries_runtime_variable(name: &str) -> bool {
    answers_with_the_value(name) || is_v1_shared_a_variable(name)
}

/// The reason the v1 does not answer the built-in variable of this name.
pub fn refusal_of_shared_or_v1(name: &str) -> Option<&'static str> {
    let wanted = name.to_lowercase();
    let stem = wanted.strip_prefix("a_").unwrap_or(wanted.as_str());
    if is_v1_shared_stem(stem)
        && let Some(reason) = crate::core_ops::runtime_ops::builtin_var_refusal(name)
    {
        return Some(reason);
    }
    refusal_of(name)
}

/// Whether the v1 does not let a script write the built-in variable of this
/// name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the write
/// of every built-in variable of the v1 is refused at the load -- "Not
/// allowed as an output variable.\n     Specifically: A_AhkPath" -- and the
/// only ones that a script may write are the clipboard, the last error of the
/// run and the arguments of the script.
pub fn is_read_only(name: &str) -> bool {
    let wanted = name.to_lowercase();
    if THE_WRITABLE.contains(&wanted.as_str()) {
        return false;
    }
    // The `ComSpec` and the `ProgramFiles` are the built-in variables that the
    // v1 spells without the prefix, and they are read-only.
    if wanted == "comspec" || wanted == "programfiles" {
        return true;
    }
    // Every other built-in variable of the v1 has the prefix.
    let Some(stem) = wanted.strip_prefix("a_") else {
        return false;
    };
    is_v1_shared_stem(stem) || carries(&wanted)
}

/// The built-in variables of the v1 that the v1 spells without the prefix.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `Clipboard` is the variable of the clipboard and the `A_Clipboard` is
/// its alias -- the documentation of the v1 says so -- the `ComSpec` and
/// the `ProgramFiles` are two names of the same thing, and the
/// `ErrorLevel` has no prefix at all.
///
/// Every other built-in variable of the v1 has the prefix, and a name
/// without it is a variable of the script: the v1 reads it through the
/// environment when the environment has it -- the `Temp` of the machine is
/// the environment variable and not a built-in variable of the v1 -- and the
/// environment has no `Cursor` of its own.
const THE_WITHOUT_THE_PREFIX: &[&str] = &["clipboard", "comspec", "errorlevel", "programfiles"];

/// Whether the v1 answers the name with the value of a built-in variable.
///
/// The name is the one that the script wrote: `A_Clipboard` and `Clipboard`
/// are the same variable of the v1, and the four names of
/// `THE_WITHOUT_THE_PREFIX` are the ones that the v1 spells without the
/// prefix.
///
/// WHY the warning of the unassigned variable asks it: a built-in variable
/// of the v1 is a value that the runtime holds, and not a variable that
/// the script forgot to assign.
pub fn answers_with_the_value(name: &str) -> bool {
    let wanted = name.to_lowercase();
    if THE_WITHOUT_THE_PREFIX.contains(&wanted.as_str()) {
        return true;
    }
    carries(&wanted)
}

/// Whether a script may declare the variable of this name as global.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1
/// refuses the `global` of every built-in variable of the dialect, and the
/// refusal names the variable. The `A_Args` is the one that is not
/// refused: the interpreter creates it at the load, and it is a variable
/// of the script.
pub fn may_not_be_declared(name: &str) -> bool {
    let wanted = name.to_lowercase();
    if THE_WITHOUT_THE_PREFIX.contains(&wanted.as_str()) {
        return true;
    }
    // Every other built-in variable of the v1 has the prefix.
    let Some(stem) = wanted.strip_prefix("a_") else {
        return false;
    };
    // The `A_Args` is a variable of the script, and not a built-in one.
    if stem == "args" {
        return false;
    }
    is_v1_shared_stem(stem) || carries(&wanted)
}

/// Whether the v1 carries the built-in variable of this name.
///
/// The name is the one that the dialect spells, with the prefix that it
/// gives to every built-in variable.
pub fn carries(name: &str) -> bool {
    let wanted = name.to_lowercase();
    THE_VARIABLES
        .iter()
        .any(|(carried, _)| carried.to_lowercase() == wanted)
}

/// The reason the v1 does not answer the built-in variable of this name.
///
/// `None` means the tree answers the name.
pub fn refusal_of(name: &str) -> Option<&'static str> {
    let wanted = name.to_lowercase();
    for (carried, value) in THE_VARIABLES {
        if carried.to_lowercase() != wanted {
            continue;
        }
        return match value {
            TheValue::Refused(reason) => Some(*reason),
            _ => None,
        };
    }
    None
}

/// The value of a built-in variable of the table of the v2, the way the
/// v1 reads it.
///
/// Measured on the binary of v1.1.37.02: the `A_PtrSize` of the v1 is the
/// text "8" and the `SetFormat, Integer, H` does not turn it into "0x8" --
/// the same is true of the `A_LastError` ("123"), the `A_ScreenDPI`
/// ("96"), the `A_KeyDelay` ("25"), the `A_TitleMatchMode` ("1"), the
/// `A_IsAdmin`, the `A_Is64bitOS`, the `A_IsSuspended` and the
/// `A_IsPaused`. The `A_IsCritical` is "0" while the thread is not
/// critical and follows the format once the `Critical` set it (the 16 is
/// "0x10" under H). The numbers that do follow the format are the
/// `A_ScreenWidth`, the `A_EventInfo`, the `A_TickCount` and the
/// `A_TimeIdle*`, and they stay numbers.
pub(crate) fn the_built_in_value_of_the_v1(name: &str, value: Value) -> Value {
    let wanted = name.to_lowercase();
    let stem = wanted.strip_prefix("a_").unwrap_or(wanted.as_str());
    if matches!(
        stem,
        "ptrsize"
            | "is64bitos"
            | "isadmin"
            | "issuspended"
            | "ispaused"
            | "lasterror"
            | "screendpi"
            | "defaultmousespeed"
            | "keydelay"
            | "keydelayplay"
            | "keyduration"
            | "keydurationplay"
            | "listlines"
            | "mousedelay"
            | "mousedelayplay"
            | "sendlevel"
            | "windelay"
            | "controldelay"
            | "titlematchmode"
    ) {
        return match value {
            Value::Int(number) => Value::Text(number.to_string().into()),
            Value::Float(number) => Value::Text(number.to_string().into()),
            other => other,
        };
    }
    if stem == "iscritical" {
        return match value {
            Value::Int(0) => Value::Text("0".into()),
            other => other,
        };
    }
    value
}

/// The text of the language identifier of the v1.
///
/// Measured on the binary of v1.1.37.02 and read in its source
/// (`script2.cpp`, `BIV_Language`): the identifier is written with four
/// hexadecimal digits and the letters are upper case: the "0409" of the
/// English (United States) and the "040C" of the French (France).
fn the_language_id_of_the_v1(identifier: u16) -> String {
    format!("{:04X}", identifier)
}

/// The folder of the temporary files without the backslash that ends it.
///
/// Measured on the binary of v1.1.37.02 and read in its source
/// (`script2.cpp`, `BIV_Temp`): the v1 omits the trailing backslash that
/// `GetTempPath` ends the folder with.
fn the_folder_without_the_trailing_backslash(path: &str) -> &str {
    path.strip_suffix('\\').unwrap_or(path)
}

/// The value of the built-in variable of this name.
///
/// `None` means the name is not one of them: the name is a variable of the
/// script.
pub fn lookup(name: &str, rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
    let wanted = name.to_lowercase();
    match wanted.as_str() {
        "clipboard" => {
            return crate::core_ops::runtime_ops::builtin_var_lookup("A_Clipboard", rt);
        }
        "comspec" => {
            return Some(Ok(Value::Text(
                rt.desktop().shell().unwrap_or_default().into(),
            )));
        }
        "programfiles" => {
            return Some(Ok(Value::Text(
                rt.desktop().program_files().unwrap_or_default().into(),
            )));
        }
        "a_timesincethishotkey" | "a_timesincepriorhotkey" => {
            return crate::core_ops::runtime_ops::builtin_var_lookup(&wanted, rt).map(|res| match res {
                // Measured on v1.1.37.02: the "-1" of the v1 is a text and
                // the `SetFormat, Integer, H` leaves it "-1".
                Ok(Value::Text(ref t)) if t.is_empty() => Ok(Value::Text("-1".into())),
                other => other,
            });
        }
        "a_language" => {
            // Measured on v1.1.37.02 and read in its source (`script2.cpp`,
            // `BIV_Language`): the language is the identifier of the user
            // interface of the system in four hexadecimal digits, the
            // "0409" of English (United States). The desktop that does not
            // know the identifier answers the name of the session.
            let value = match rt.desktop().system_language_id() {
                Ok(identifier) => Ok(Value::Text(the_language_id_of_the_v1(identifier).into())),
                Err(_) => rt
                    .desktop()
                    .language()
                    .map(|language| Value::Text(language.into()))
                    .map_err(|why| RuntimeError { message: why, line: 0 }),
            };
            return Some(value);
        }
        "a_temp" => {
            // Measured on v1.1.37.02 and read in its source (`script2.cpp`,
            // `BIV_Temp`): the folder of the temporary files loses the
            // backslash that `GetTempPath` ends it with.
            return crate::core_ops::runtime_ops::builtin_var_lookup("A_Temp", rt).map(|res| {
                res.map(|value| match value {
                    Value::Text(text) => {
                        Value::Text(the_folder_without_the_trailing_backslash(&text).into())
                    }
                    other => other,
                })
            });
        }
        "a_thislabel" => {
            return Some(Ok(Value::Text(rt.the_current_label().to_string().into())));
        }
        "errorlevel" => {
            return Some(Ok(rt.the_error_level()));
        }
        _ => {}
    }
    for (carried, value) in THE_VARIABLES {
        if carried.to_lowercase() != wanted {
            continue;
        }
        return Some(match value {
            TheValue::Text(text) => Ok(Value::Text((*text).to_string().into())),
            // The trim of the legacy assignments is a state of the run, and
            // the name of it says which one is in force.
            TheValue::TheTrim => Ok(Value::Text((if rt.auto_trim() { "On" } else { "Off" }).into())),
            // The format of the numbers is a state of the run too.
            TheValue::TheFormats => Ok(Value::Text((if wanted.starts_with("a_formatfloat") {
                rt.float_format_name().to_string()
            } else {
                rt.integer_format().name().to_string()
            }).into())),
            // The sense of the case is a state of the run as well.
            TheValue::TheCaseSense => Ok(Value::Text(rt.case_sense().name().to_string().into())),
            // The number of the lines that the script runs at once is a state
            // of the run too.
            TheValue::TheBatchLines => Ok(Value::Text(rt.batch_lines().to_string().into())),
            // The flag of the v1 is the "On" and the "Off", and the v2 says
            // the number one and zero.
            TheValue::TheFlag(name) => {
                let on = match crate::core_ops::runtime_ops::read_setting(name) {
                    Some(Ok(Value::Int(number))) => number != 0,
                    _ => false,
                };
                Ok(Value::Text((if on { "On" } else { "Off" }.to_string()).into()))
            }
            // The encoding of the files: the code page of the machine is the
            // empty text for the v1.
            TheValue::TheEncoding => {
                let encoding = crate::core_ops::runtime_ops::file_encoding();
                if encoding == "CP0" {
                    Ok(Value::Text("".into()))
                } else {
                    Ok(Value::Text(encoding.to_string().into()))
                }
            }
            // The address of the first adapter of the machine: the
            // desktop of the machine knows it.
            TheValue::TheFirstAddress => rt
                .desktop()
                .ip_addresses()
                .map(|addresses| Value::Text(addresses.first().cloned().unwrap_or_default().into()))
                .map_err(|reason| RuntimeError {
                    message: reason,
                    line: 0,
                }),
            // The type of the operating system of the machine.
            TheValue::TheOsType => rt
                .desktop()
                .os_version()
                .map(|version| Value::Text(the_type_of_the_operating_system(&version).into()))
                .map_err(|reason| RuntimeError {
                    message: reason,
                    line: 0,
                }),
            // Measured on v1.1.37.02: `A_IconNumber` is empty text until TraySetIcon is called.
            TheValue::TheIconNumber => Ok(match rt.the_icon_of_the_script() {
                Some((_, number)) => Value::Int(*number),
                None => Value::Text("".into()),
            }),
            TheValue::Refused(reason) => Err(RuntimeError {
                message: (*reason).to_string(),
                line: 0,
            }),
        });
    }
    None
}

/// The write of the built-in variable of this name.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// arguments of the script and the last error of the run are the variables of
/// the script, and every other built-in variable of the v1 is read-only. The
/// refusal is at the load, and this is the backstop of it: the name that the
/// script builds is not known at the load.
///
/// The concat is the one that the v1 accepts, and the built-in variable keeps
/// the value that it had: the rule of it is in the dialect, and the runtime
/// asks it before it writes anything.
pub fn write(
    name: &str,
    op: AssignOp,
    value: &Value,
    line: u32,
    rt: &mut Runtime,
) -> Option<Result<Value, RuntimeError>> {
    let wanted = name.to_lowercase();
    if wanted == "clipboard" || wanted == "a_clipboard" {
        return crate::core_ops::runtime_ops::builtin_var_write("A_Clipboard", op, value, line, rt);
    }
    // The arguments of the script are the ones the script writes, and the
    // runtime keeps them in the table of the script.
    if wanted == "a_args" {
        return None;
    }
    // The last error of the run is the global variable of the script, and the
    // runtime keeps it in the table of the script.
    if wanted == "errorlevel" {
        return Some(rt.write_the_error_level(op, value.clone(), line));
    }
    if !is_read_only(&wanted) {
        return None;
    }
    // The message of the v1 names the variable that was written, and it is
    // the same for every write of it.
    let message = format!("{NOT_AN_OUTPUT}\n     Specifically: {name}");
    Some(Err(RuntimeError { message, line }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_identifier_is_four_hexadecimal_digits() {
        assert_eq!(the_language_id_of_the_v1(0x0409), "0409");
        assert_eq!(the_language_id_of_the_v1(0x040C), "040C");
        assert_eq!(the_language_id_of_the_v1(0x0016), "0016");
    }

    #[test]
    fn the_temporary_folder_loses_one_trailing_backslash() {
        assert_eq!(
            the_folder_without_the_trailing_backslash("C:\\Temp\\"),
            "C:\\Temp"
        );
        assert_eq!(
            the_folder_without_the_trailing_backslash("C:\\Temp"),
            "C:\\Temp"
        );
        assert_eq!(the_folder_without_the_trailing_backslash("/tmp"), "/tmp");
        assert_eq!(
            the_folder_without_the_trailing_backslash("C:\\\\"),
            "C:\\"
        );
    }
}
