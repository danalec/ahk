//! AU4 Core pure AutoIt v3.3.18.0 built-in functions (~125 functions).
//!
//! Strictly isolated from AHK dialect handlers: uses only `core_ops`, `regex`,
//! `math`, `au3::types`, `au3::runtime`, and `Runtime` host bridge methods.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::au3::parser::parse_au3;
use crate::au3::runtime::{Au3AdlibEntry, Au3Engine};
use crate::au3::types::{Au3Array, Au3Map, Au3Num, Au3Value, format_au3_float};
use crate::regex::Regex;
use crate::runtime::{RuntimeError, RuntimeFailure};

/// Canonical names of AU4 core built-in functions implemented in this module.
pub const CORE_BUILTINS: &[&str] = &[
    "Abs",
    "ACos",
    "AdlibRegister",
    "AdlibUnRegister",
    "Asc",
    "AscW",
    "ASin",
    "Assign",
    "ATan",
    "AutoItSetOption",
    "AutoItWinGetTitle",
    "AutoItWinSetTitle",
    "Binary",
    "BinaryLen",
    "BinaryMid",
    "BinaryToString",
    "BitAND",
    "BitNOT",
    "BitOR",
    "BitRotate",
    "BitShift",
    "BitXOR",
    "Call",
    "Ceiling",
    "Chr",
    "ChrW",
    "ConsoleRead",
    "ConsoleWrite",
    "ConsoleWriteError",
    "Cos",
    "Dec",
    "Eval",
    "Execute",
    "Exp",
    "Floor",
    "FuncName",
    "Hex",
    "HWnd",
    "Int",
    "IsAdmin",
    "IsArray",
    "IsBinary",
    "IsBool",
    "IsDeclared",
    "IsDllStruct",
    "IsFloat",
    "IsFunc",
    "IsHWnd",
    "IsInt",
    "IsKeyword",
    "IsMap",
    "IsNumber",
    "IsObj",
    "IsPtr",
    "IsString",
    "Log",
    "MapAppend",
    "MapExists",
    "MapKeys",
    "MapRemove",
    "Mod",
    "Number",
    "OnAutoItExitRegister",
    "OnAutoItExitUnRegister",
    "Opt",
    "Ptr",
    "Random",
    "Round",
    "SetError",
    "SetExtended",
    "Sin",
    "Sleep",
    "Sqrt",
    "SRandom",
    "String",
    "StringAddCR",
    "StringCompare",
    "StringFormat",
    "StringFromASCIIArray",
    "StringInStr",
    "StringIsAlNum",
    "StringIsAlpha",
    "StringIsASCII",
    "StringIsDigit",
    "StringIsFloat",
    "StringIsInt",
    "StringIsLower",
    "StringIsSpace",
    "StringIsUpper",
    "StringIsXDigit",
    "StringLeft",
    "StringLen",
    "StringLower",
    "StringMid",
    "StringRegExp",
    "StringRegExpReplace",
    "StringReplace",
    "StringReverse",
    "StringRight",
    "StringSplit",
    "StringStripCR",
    "StringStripWS",
    "StringToASCIIArray",
    "StringToBinary",
    "StringTrimLeft",
    "StringTrimRight",
    "StringUpper",
    "Tan",
    "TimerDiff",
    "TimerInit",
    "UBound",
    "VarGetType",
];

pub fn canonical_name(lower: &str) -> Option<&'static str> {
    CORE_BUILTINS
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

/// Mutating Map built-ins (`MapAppend`, `MapRemove`) taking `$map` by reference.
pub(crate) fn call_map_mut(
    lower: &str,
    var_name: &str,
    rest: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    _line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    eng.set_error(0, 0);
    let Some(cell) = eng.lookup_var_cell(var_name) else {
        eng.set_error(1, 0);
        return Ok(Au3Value::Int32(0));
    };
    let mut guard = cell.value.borrow_mut();
    let Au3Value::Map(map) = &mut *guard else {
        eng.set_error(1, 0);
        return Ok(Au3Value::Int32(0));
    };
    if lower == "mapappend" {
        let val = rest.first().cloned().unwrap_or(Au3Value::Null);
        let key = map.append(val);
        Ok(Au3Value::from_i64(key))
    } else {
        let Some(k) = rest.first().and_then(Au3Map::key_from_value) else {
            eng.set_error(1, 0);
            return Ok(Au3Value::Int32(0));
        };
        let removed = map.remove(&k);
        Ok(Au3Value::Int32(if removed { 1 } else { 0 }))
    }
}

pub(crate) fn dispatch(
    lower: &str,
    args: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    // Note: SetError / SetExtended explicitly set @error / @extended without clearing first.
    if lower == "seterror" {
        need_args("SetError", args, 1, 3, line)?;
        let code = args[0].to_i64() as i32;
        let ext = args.get(1).map(|v| v.to_i64() as i32).unwrap_or(0);
        let ret = args.get(2).cloned().unwrap_or(Au3Value::Int32(1));
        eng.set_error(code, ext);
        return Ok(ret);
    }
    if lower == "setextended" {
        need_args("SetExtended", args, 1, 2, line)?;
        let ext = args[0].to_i64() as i32;
        let ret = args.get(1).cloned().unwrap_or(Au3Value::Int32(1));
        eng.extended_code = ext;
        return Ok(ret);
    }

    // Standard AutoIt built-ins reset @error and @extended on entry.
    eng.set_error(0, 0);

    match lower {
        // ---- Console ----
        "consolewrite" => {
            need_args("ConsoleWrite", args, 1, 1, line)?;
            let s = args[0].to_au3_string();
            let len = s.len() as i32;
            eng.rt.au3_console_write(&s);
            Ok(Au3Value::Int32(len))
        }
        "consolewriteerror" => {
            need_args("ConsoleWriteError", args, 1, 1, line)?;
            let s = args[0].to_au3_string();
            let len = s.len() as i32;
            eng.rt.au3_console_write_error(&s);
            Ok(Au3Value::Int32(len))
        }
        "consoleread" => {
            need_args("ConsoleRead", args, 0, 2, line)?;
            Ok(Au3Value::String(String::new()))
        }

        // ---- Options & Window Title ----
        "opt" | "autoitsetoption" => {
            need_args("Opt", args, 1, 2, line)?;
            let name = args[0].to_au3_string();
            let res = eng
                .options
                .get_or_set(&name, args.get(1))
                .map_err(|m| err(m, line))?;
            Ok(res)
        }
        "autoitwingettitle" => {
            need_args("AutoItWinGetTitle", args, 0, 0, line)?;
            Ok(Au3Value::String(eng.autoit_win_title.clone()))
        }
        "autoitwinsettitle" => {
            need_args("AutoItWinSetTitle", args, 1, 1, line)?;
            eng.autoit_win_title = args[0].to_au3_string();
            Ok(Au3Value::Int32(1))
        }

        // ---- Type Predicates & Conversions ----
        "vargettype" => {
            need_args("VarGetType", args, 1, 1, line)?;
            Ok(Au3Value::String(args[0].var_get_type().to_string()))
        }
        "funcname" => {
            need_args("FuncName", args, 1, 1, line)?;
            match &args[0] {
                Au3Value::BuiltinFunc(n) => Ok(Au3Value::String(n.to_ascii_uppercase())),
                Au3Value::UserFunc(n) => Ok(Au3Value::String(n.clone())),
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::String(String::new()))
                }
            }
        }
        "isadmin" => {
            need_args("IsAdmin", args, 0, 0, line)?;
            let admin = eng.rt.au3_is_admin();
            Ok(Au3Value::Int32(if admin { 1 } else { 0 }))
        }
        "isarray" => {
            need_args("IsArray", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::Array(_)) as i32))
        }
        "isbinary" => {
            need_args("IsBinary", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::Binary(_)) as i32))
        }
        "isbool" => {
            need_args("IsBool", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::Bool(_)) as i32))
        }
        "isdllstruct" => {
            need_args("IsDllStruct", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::DllStruct(_)) as i32))
        }
        "isfloat" => {
            need_args("IsFloat", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::Double(_)) as i32))
        }
        "isfunc" => {
            need_args("IsFunc", args, 1, 1, line)?;
            let r = match args[0] {
                Au3Value::UserFunc(_) => 1,
                Au3Value::BuiltinFunc(_) => 2,
                _ => 0,
            };
            Ok(Au3Value::Int32(r))
        }
        "ishwnd" => {
            need_args("IsHWnd", args, 1, 1, line)?;
            let is_win = match args[0] {
                Au3Value::HWnd(h) | Au3Value::Ptr(h) if h != 0 => {
                    eng.gui.windows.contains_key(&h)
                        || eng
                            .rt
                            .au3_desktop()
                            .windows()
                            .map(|list| list.iter().any(|w| w.id as usize == h))
                            .unwrap_or(false)
                }
                _ => false,
            };
            Ok(Au3Value::Int32(is_win as i32))
        }
        "isint" => {
            need_args("IsInt", args, 1, 1, line)?;
            Ok(Au3Value::Int32(
                matches!(args[0], Au3Value::Int32(_) | Au3Value::Int64(_)) as i32,
            ))
        }
        "iskeyword" => {
            need_args("IsKeyword", args, 1, 1, line)?;
            let r = match args[0] {
                Au3Value::Default => 1,
                Au3Value::Null => 2,
                _ => 0,
            };
            Ok(Au3Value::Int32(r))
        }
        "ismap" => {
            need_args("IsMap", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::Map(_)) as i32))
        }
        "isnumber" => {
            need_args("IsNumber", args, 1, 1, line)?;
            Ok(Au3Value::Int32(args[0].is_numeric() as i32))
        }
        "isobj" => {
            need_args("IsObj", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::ComObj(_)) as i32))
        }
        "isptr" => {
            need_args("IsPtr", args, 1, 1, line)?;
            Ok(Au3Value::Int32(
                matches!(args[0], Au3Value::Ptr(_) | Au3Value::HWnd(_)) as i32,
            ))
        }
        "isstring" => {
            need_args("IsString", args, 1, 1, line)?;
            Ok(Au3Value::Int32(matches!(args[0], Au3Value::String(_)) as i32))
        }
        "ptr" => {
            need_args("Ptr", args, 1, 1, line)?;
            Ok(Au3Value::Ptr(args[0].to_i64() as usize))
        }
        "hwnd" => {
            need_args("HWnd", args, 1, 1, line)?;
            Ok(Au3Value::HWnd(args[0].to_i64() as usize))
        }
        "int" => {
            need_args("Int", args, 1, 2, line)?;
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let n = args[0].to_i64();
            Ok(match flag {
                1 => Au3Value::Int32(n as i32),
                2 => Au3Value::Int64(n),
                _ => Au3Value::from_i64(n),
            })
        }
        "number" => {
            need_args("Number", args, 1, 2, line)?;
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            let num = args[0].to_num();
            Ok(match flag {
                1 => Au3Value::Int32(match num {
                    Au3Num::Int(v) => v as i32,
                    Au3Num::Float(f) => f as i32,
                }),
                2 => Au3Value::Int64(match num {
                    Au3Num::Int(v) => v,
                    Au3Num::Float(f) => f as i64,
                }),
                3 => Au3Value::Double(num.as_f64()),
                _ => Au3Value::from_num(num),
            })
        }
        "string" => {
            need_args("String", args, 1, 1, line)?;
            Ok(Au3Value::String(args[0].to_au3_string()))
        }
        "hex" => {
            need_args("Hex", args, 1, 2, line)?;
            let req_len = args.get(1).map(|v| v.to_i64()).unwrap_or(-1);
            let s = match &args[0] {
                Au3Value::Binary(bytes) => {
                    let mut out = String::with_capacity(bytes.len() * 2);
                    for &b in bytes {
                        out.push_str(&format!("{b:02X}"));
                    }
                    out
                }
                Au3Value::Int64(n) => {
                    let w = if req_len >= 0 { req_len as usize } else { 16 };
                    let full = format!("{:016X}", *n as u64);
                    if w >= 16 {
                        full
                    } else {
                        full[16 - w..].to_string()
                    }
                }
                Au3Value::Ptr(p) | Au3Value::HWnd(p) => {
                    let default_w = core::mem::size_of::<usize>() * 2;
                    let w = if req_len >= 0 { req_len as usize } else { default_w };
                    let full = format!("{:016X}", *p as u64);
                    let take = w.min(16);
                    full[16 - take..].to_string()
                }
                other => {
                    let n = other.to_i64();
                    let w = if req_len >= 0 { req_len as usize } else { 8 };
                    let full = format!("{:016X}", n as u64);
                    let take = w.min(16);
                    full[16 - take..].to_string()
                }
            };
            Ok(Au3Value::String(s))
        }
        "dec" => {
            need_args("Dec", args, 1, 2, line)?;
            let raw = args[0].to_au3_string();
            let hex = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(0);
            match u64::from_str_radix(hex, 16) {
                Ok(v) => Ok(match flag {
                    1 => Au3Value::Int32(v as i32),
                    2 => Au3Value::Int64(v as i64),
                    3 => Au3Value::Double(f64::from_bits(v)),
                    _ => {
                        if hex.len() <= 8 {
                            Au3Value::Int32((v as u32) as i32)
                        } else {
                            Au3Value::Int64(v as i64)
                        }
                    }
                }),
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "chr" | "chrw" => {
            need_args("Chr", args, 1, 1, line)?;
            let code = args[0].to_i64();
            if !(0..=0xFFFF).contains(&code) {
                return Ok(Au3Value::String(String::new()));
            }
            let ch = char::from_u32(code as u32).unwrap_or('\0');
            Ok(Au3Value::String(ch.to_string()))
        }
        "asc" | "ascw" => {
            need_args("Asc", args, 1, 1, line)?;
            let s = args[0].to_au3_string();
            let code = s.chars().next().map(|c| c as i32).unwrap_or(0);
            Ok(Au3Value::Int32(code))
        }

        // ---- Binary ----
        "binary" => {
            need_args("Binary", args, 1, 1, line)?;
            let bytes = match &args[0] {
                Au3Value::Binary(b) => b.clone(),
                Au3Value::Int32(n) => n.to_le_bytes().to_vec(),
                Au3Value::Int64(n) => n.to_le_bytes().to_vec(),
                Au3Value::Double(f) => f.to_le_bytes().to_vec(),
                Au3Value::String(s) => {
                    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
                        && !hex.is_empty()
                        && hex.len() % 2 == 0
                        && hex.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        let mut out = Vec::with_capacity(hex.len() / 2);
                        for i in (0..hex.len()).step_by(2) {
                            if let Ok(byte) = u8::from_str_radix(&hex[i..i + 2], 16) {
                                out.push(byte);
                            }
                        }
                        out
                    } else {
                        s.as_bytes().to_vec()
                    }
                }
                other => other.to_au3_string().into_bytes(),
            };
            Ok(Au3Value::Binary(bytes))
        }
        "binarylen" => {
            need_args("BinaryLen", args, 1, 1, line)?;
            let n = match &args[0] {
                Au3Value::Binary(b) => b.len(),
                Au3Value::String(s) => s.len(),
                _ => 0,
            };
            Ok(Au3Value::Int32(n as i32))
        }
        "binarymid" => {
            need_args("BinaryMid", args, 2, 3, line)?;
            let bytes = match &args[0] {
                Au3Value::Binary(b) => b.clone(),
                other => other.to_au3_string().into_bytes(),
            };
            let start = args[1].to_i64();
            if start < 1 || (start as usize) > bytes.len() {
                return Ok(Au3Value::Binary(Vec::new()));
            }
            let s_idx = (start - 1) as usize;
            let count = args
                .get(2)
                .map(|v| v.to_i64().max(0) as usize)
                .unwrap_or(bytes.len() - s_idx);
            let end = (s_idx + count).min(bytes.len());
            Ok(Au3Value::Binary(bytes[s_idx..end].to_vec()))
        }
        "binarytostring" => {
            need_args("BinaryToString", args, 1, 2, line)?;
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(1);
            let owned_bytes: Vec<u8>;
            let bytes: &[u8] = match &args[0] {
                Au3Value::Binary(b) => b.as_slice(),
                Au3Value::String(s) => {
                    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
                        && !hex.is_empty()
                        && hex.len() % 2 == 0
                        && hex.bytes().all(|b| b.is_ascii_hexdigit())
                    {
                        let mut out = Vec::with_capacity(hex.len() / 2);
                        for i in (0..hex.len()).step_by(2) {
                            if let Ok(byte) = u8::from_str_radix(&hex[i..i + 2], 16) {
                                out.push(byte);
                            }
                        }
                        owned_bytes = out;
                        &owned_bytes
                    } else {
                        s.as_bytes()
                    }
                }
                _ => &[],
            };
            let out = match flag {
                2 => {
                    // UTF-16 LE
                    let units: Vec<u16> = bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&c| u16::from_le_bytes(c))
                        .collect();
                    String::from_utf16_lossy(&units)
                }
                3 => {
                    // UTF-16 BE
                    let units: Vec<u16> = bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&c| u16::from_be_bytes(c))
                        .collect();
                    String::from_utf16_lossy(&units)
                }
                4 => String::from_utf8_lossy(bytes).into_owned(),
                _ => bytes.iter().map(|&b| b as char).collect(),
            };
            Ok(Au3Value::String(out))
        }
        "stringtobinary" => {
            need_args("StringToBinary", args, 1, 2, line)?;
            let s = args[0].to_au3_string();
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(1);
            let bytes = match flag {
                2 => s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
                3 => s.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                4 => s.into_bytes(),
                _ => s.chars().map(|c| (c as u32 & 0xFF) as u8).collect(),
            };
            Ok(Au3Value::Binary(bytes))
        }

        // ---- Arrays & Maps ----
        "ubound" => {
            need_args("UBound", args, 1, 2, line)?;
            let dim = args.get(1).map(|v| v.to_i64()).unwrap_or(1);
            match &args[0] {
                Au3Value::Array(arr) => {
                    if dim == 0 {
                        Ok(Au3Value::Int32(arr.dims.len() as i32))
                    } else if dim >= 1 && (dim as usize) <= arr.dims.len() {
                        Ok(Au3Value::Int32(arr.dims[(dim - 1) as usize] as i32))
                    } else {
                        eng.set_error(2, 0);
                        Ok(Au3Value::Int32(0))
                    }
                }
                Au3Value::Map(map) => {
                    if dim == 0 || dim == 1 {
                        Ok(Au3Value::Int32(map.entries.len() as i32))
                    } else {
                        eng.set_error(2, 0);
                        Ok(Au3Value::Int32(0))
                    }
                }
                _ => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "mapexists" => {
            need_args("MapExists", args, 2, 2, line)?;
            if let Au3Value::Map(map) = &args[0]
                && let Some(k) = Au3Map::key_from_value(&args[1])
            {
                return Ok(Au3Value::Int32(if map.get(&k).is_some() { 1 } else { 0 }));
            }
            Ok(Au3Value::Int32(0))
        }
        "mapkeys" => {
            need_args("MapKeys", args, 1, 1, line)?;
            if let Au3Value::Map(map) = &args[0] {
                Ok(Au3Value::Array(Box::new(Au3Array::from_1d(map.keys()))))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::Int32(0))
            }
        }
        "mapappend" | "mapremove" => {
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }

        // ---- Bitwise (32-bit signed Int32 semantics in AutoIt 3.3.18.0) ----
        "bitand" => {
            need_args("BitAND", args, 2, 255, line)?;
            let mut acc = args[0].to_i64() as i32;
            for a in &args[1..] {
                acc &= a.to_i64() as i32;
            }
            Ok(Au3Value::Int32(acc))
        }
        "bitor" => {
            need_args("BitOR", args, 2, 255, line)?;
            let mut acc = args[0].to_i64() as i32;
            for a in &args[1..] {
                acc |= a.to_i64() as i32;
            }
            Ok(Au3Value::Int32(acc))
        }
        "bitxor" => {
            need_args("BitXOR", args, 2, 255, line)?;
            let mut acc = args[0].to_i64() as i32;
            for a in &args[1..] {
                acc ^= a.to_i64() as i32;
            }
            Ok(Au3Value::Int32(acc))
        }
        "bitnot" => {
            need_args("BitNOT", args, 1, 1, line)?;
            Ok(Au3Value::Int32(!(args[0].to_i64() as i32)))
        }
        "bitshift" => {
            need_args("BitShift", args, 2, 2, line)?;
            let v = args[0].to_i64() as i32;
            let shift = args[1].to_i64();
            // Positive = arithmetic right shift, negative = left shift in AutoIt!
            let res = if shift >= 0 {
                if shift >= 32 {
                    if v < 0 { -1 } else { 0 }
                } else {
                    v >> (shift as u32)
                }
            } else {
                let s = (-shift) as u32;
                if s >= 32 { 0 } else { v.wrapping_shl(s) }
            };
            Ok(Au3Value::Int32(res))
        }
        "bitrotate" => {
            need_args("BitRotate", args, 1, 3, line)?;
            let v = args[0].to_i64() as u32;
            let shift = args.get(1).map(|a| a.to_i64()).unwrap_or(1);
            let size = args
                .get(2)
                .map(|a| a.to_au3_string().to_ascii_uppercase())
                .unwrap_or_else(|| "W".to_string());
            let res = match size.as_str() {
                "B" => {
                    let b = (v & 0xFF) as u8;
                    let s = shift.rem_euclid(8) as u32;
                    let r = if shift >= 0 { b.rotate_left(s) } else { b.rotate_right((-shift).rem_euclid(8) as u32) };
                    r as i32
                }
                "D" => {
                    let s = shift.rem_euclid(32) as u32;
                    let r = if shift >= 0 { v.rotate_left(s) } else { v.rotate_right((-shift).rem_euclid(32) as u32) };
                    r as i32
                }
                _ => {
                    let w = (v & 0xFFFF) as u16;
                    let s = shift.rem_euclid(16) as u32;
                    let r = if shift >= 0 { w.rotate_left(s) } else { w.rotate_right((-shift).rem_euclid(16) as u32) };
                    r as i32
                }
            };
            Ok(Au3Value::Int32(res))
        }

        // ---- Math ----
        "abs" => {
            need_args("Abs", args, 1, 1, line)?;
            Ok(match args[0].to_num() {
                Au3Num::Int(n) => Au3Value::from_i64(n.abs()),
                Au3Num::Float(f) => Au3Value::Double(f.abs()),
            })
        }
        "mod" => {
            need_args("Mod", args, 2, 2, line)?;
            Ok(match (args[0].to_num(), args[1].to_num()) {
                (Au3Num::Int(a), Au3Num::Int(b)) if b != 0 => Au3Value::from_i64(a % b),
                (a, b) => Au3Value::Double(a.as_f64() % b.as_f64()),
            })
        }
        "round" => {
            need_args("Round", args, 1, 2, line)?;
            let x = args[0].to_f64();
            let places = args.get(1).map(|v| v.to_i64() as i32).unwrap_or(0);
            if places == 0 {
                let r = crate::math::round(x);
                Ok(Au3Value::from_i64(r as i64))
            } else {
                let factor = crate::au3::runtime::pow_f64(10.0, f64::from(places));
                Ok(Au3Value::Double(crate::math::round(x * factor) / factor))
            }
        }
        "floor" => {
            need_args("Floor", args, 1, 1, line)?;
            Ok(Au3Value::from_i64(crate::math::floor(args[0].to_f64()) as i64))
        }
        "ceiling" => {
            need_args("Ceiling", args, 1, 1, line)?;
            Ok(Au3Value::from_i64(crate::math::ceil(args[0].to_f64()) as i64))
        }
        "sqrt" => {
            need_args("Sqrt", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::sqrt(args[0].to_f64())))
        }
        "sin" => {
            need_args("Sin", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::sin(args[0].to_f64())))
        }
        "cos" => {
            need_args("Cos", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::cos(args[0].to_f64())))
        }
        "tan" => {
            need_args("Tan", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::tan(args[0].to_f64())))
        }
        "asin" => {
            need_args("ASin", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::asin(args[0].to_f64())))
        }
        "acos" => {
            need_args("ACos", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::acos(args[0].to_f64())))
        }
        "atan" => {
            need_args("ATan", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::atan(args[0].to_f64())))
        }
        "exp" => {
            need_args("Exp", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::exp(args[0].to_f64())))
        }
        "log" => {
            need_args("Log", args, 1, 1, line)?;
            Ok(Au3Value::Double(crate::math::ln(args[0].to_f64())))
        }
        "srandom" => {
            need_args("SRandom", args, 1, 1, line)?;
            let seed = args[0].to_i64() as u64;
            eng.rng_state = if seed == 0 { 1 } else { seed };
            Ok(Au3Value::Int32(0))
        }
        "random" => {
            need_args("Random", args, 0, 3, line)?;
            // xorshift64*
            let mut x = eng.rng_state;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            eng.rng_state = x;
            let raw = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
            let unit = (raw >> 11) as f64 / ((1u64 << 53) as f64);
            let min = args.first().map(|v| v.to_f64()).unwrap_or(0.0);
            let max = args.get(1).map(|v| v.to_f64()).unwrap_or(1.0);
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            if args.is_empty() {
                return Ok(Au3Value::Double(unit));
            }
            if min > max {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(0));
            }
            if flag == 1 {
                let lo = min as i64;
                let hi = max as i64;
                let span = (hi - lo + 1) as u64;
                let pick = lo + (raw % span.max(1)) as i64;
                Ok(Au3Value::from_i64(pick))
            } else {
                Ok(Au3Value::Double(min + unit * (max - min)))
            }
        }

        // ---- Strings (34 functions) ----
        "stringlen" => {
            need_args("StringLen", args, 1, 1, line)?;
            Ok(Au3Value::Int32(args[0].to_au3_string().chars().count() as i32))
        }
        "stringupper" => {
            need_args("StringUpper", args, 1, 1, line)?;
            Ok(Au3Value::String(args[0].to_au3_string().to_uppercase()))
        }
        "stringlower" => {
            need_args("StringLower", args, 1, 1, line)?;
            Ok(Au3Value::String(args[0].to_au3_string().to_lowercase()))
        }
        "stringleft" => {
            need_args("StringLeft", args, 2, 2, line)?;
            let s = args[0].to_au3_string();
            let n = args[1].to_i64().max(0) as usize;
            Ok(Au3Value::String(s.chars().take(n).collect()))
        }
        "stringright" => {
            need_args("StringRight", args, 2, 2, line)?;
            let s = args[0].to_au3_string();
            let chars: Vec<char> = s.chars().collect();
            let n = (args[1].to_i64().max(0) as usize).min(chars.len());
            Ok(Au3Value::String(chars[chars.len() - n..].iter().collect()))
        }
        "stringtrimleft" => {
            need_args("StringTrimLeft", args, 2, 2, line)?;
            let s = args[0].to_au3_string();
            let n = args[1].to_i64().max(0) as usize;
            Ok(Au3Value::String(s.chars().skip(n).collect()))
        }
        "stringtrimright" => {
            need_args("StringTrimRight", args, 2, 2, line)?;
            let s = args[0].to_au3_string();
            let chars: Vec<char> = s.chars().collect();
            let n = (args[1].to_i64().max(0) as usize).min(chars.len());
            Ok(Au3Value::String(chars[..chars.len() - n].iter().collect()))
        }
        "stringmid" => {
            need_args("StringMid", args, 2, 3, line)?;
            let s = args[0].to_au3_string();
            let chars: Vec<char> = s.chars().collect();
            let start = args[1].to_i64();
            if start < 1 || (start as usize) > chars.len() {
                return Ok(Au3Value::String(String::new()));
            }
            let idx = (start - 1) as usize;
            let count = args
                .get(2)
                .map(|v| {
                    let c = v.to_i64();
                    if c < 0 { chars.len() - idx } else { c as usize }
                })
                .unwrap_or(chars.len() - idx);
            let end = (idx + count).min(chars.len());
            Ok(Au3Value::String(chars[idx..end].iter().collect()))
        }
        "stringreverse" => {
            need_args("StringReverse", args, 1, 2, line)?;
            let s = args[0].to_au3_string();
            Ok(Au3Value::String(s.chars().rev().collect()))
        }
        "stringstripcr" => {
            need_args("StringStripCR", args, 1, 1, line)?;
            Ok(Au3Value::String(args[0].to_au3_string().replace('\r', "")))
        }
        "stringaddcr" => {
            need_args("StringAddCR", args, 1, 1, line)?;
            let s = args[0].to_au3_string();
            let mut out = String::with_capacity(s.len() + 8);
            let mut prev = '\0';
            for ch in s.chars() {
                if ch == '\n' && prev != '\r' {
                    out.push('\r');
                }
                out.push(ch);
                prev = ch;
            }
            Ok(Au3Value::String(out))
        }
        "stringstripws" => {
            need_args("StringStripWS", args, 2, 2, line)?;
            let mut s = args[0].to_au3_string();
            let flag = args[1].to_i64();
            if flag & 8 != 0 {
                s = s.chars().filter(|c| !c.is_whitespace()).collect();
            } else {
                if flag & 1 != 0 {
                    s = s.trim_start().to_string();
                }
                if flag & 2 != 0 {
                    s = s.trim_end().to_string();
                }
                if flag & 4 != 0 {
                    let mut out = String::with_capacity(s.len());
                    let mut prev_space = false;
                    for ch in s.chars() {
                        if ch == ' ' || ch == '\t' {
                            if !prev_space {
                                out.push(' ');
                                prev_space = true;
                            }
                        } else {
                            out.push(ch);
                            prev_space = false;
                        }
                    }
                    s = out;
                }
            }
            Ok(Au3Value::String(s))
        }
        "stringcompare" => {
            need_args("StringCompare", args, 2, 3, line)?;
            let a = args[0].to_au3_string();
            let b = args[1].to_au3_string();
            let cs = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let ord = if cs == 1 {
                a.cmp(&b)
            } else {
                a.to_lowercase().cmp(&b.to_lowercase())
            };
            let code = match ord {
                core::cmp::Ordering::Less => -1,
                core::cmp::Ordering::Equal => 0,
                core::cmp::Ordering::Greater => 1,
            };
            Ok(Au3Value::Int32(code))
        }
        "stringinstr" => {
            need_args("StringInStr", args, 2, 6, line)?;
            let hay = args[0].to_au3_string();
            let needle = args[1].to_au3_string();
            let cs = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let occ = args.get(3).map(|v| v.to_i64()).unwrap_or(1);
            let start = args.get(4).map(|v| v.to_i64()).unwrap_or(1);
            let count = args.get(5).map(|v| v.to_i64()).unwrap_or(-1);
            if occ == 0 {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(0));
            }
            if needle.is_empty() {
                return Ok(Au3Value::Int32(1));
            }
            let h_chars: Vec<char> = hay.chars().collect();
            let n_chars: Vec<char> = needle.chars().collect();
            let eq = |a: char, b: char| -> bool {
                if cs == 1 {
                    a == b
                } else {
                    a.eq_ignore_ascii_case(&b)
                }
            };
            let mut hits = Vec::new();
            let (lo, hi) = if count > 0 {
                let s0 = (start.max(1) - 1) as usize;
                (s0, (s0 + count as usize).min(h_chars.len()))
            } else if occ > 0 {
                ((start.max(1) - 1) as usize, h_chars.len())
            } else {
                let end = if args.len() >= 5 {
                    (start.max(1) as usize).min(h_chars.len())
                } else {
                    h_chars.len()
                };
                (0, end)
            };
            if hi >= n_chars.len() && lo <= hi - n_chars.len() {
                for pos in lo..=(hi - n_chars.len()) {
                    if (0..n_chars.len()).all(|k| eq(h_chars[pos + k], n_chars[k])) {
                        hits.push(pos + 1);
                    }
                }
            }
            let found = if occ > 0 {
                hits.get((occ - 1) as usize).copied().unwrap_or(0)
            } else {
                let back = (-occ) as usize;
                if back <= hits.len() {
                    hits[hits.len() - back]
                } else {
                    0
                }
            };
            Ok(Au3Value::Int32(found as i32))
        }
        "stringreplace" => {
            need_args("StringReplace", args, 3, 5, line)?;
            let src = args[0].to_au3_string();
            let search = args[1].to_au3_string();
            let repl = args[2].to_au3_string();
            let occ = args.get(3).map(|v| v.to_i64()).unwrap_or(0);
            let cs = args.get(4).map(|v| v.to_i64()).unwrap_or(0);
            if search.is_empty() {
                return Ok(Au3Value::String(src));
            }
            let s_chars: Vec<char> = src.chars().collect();
            let k_chars: Vec<char> = search.chars().collect();
            let eq = |a: char, b: char| -> bool {
                if cs == 1 {
                    a == b
                } else {
                    a.eq_ignore_ascii_case(&b)
                }
            };
            let mut out = String::with_capacity(src.len());
            let mut i = 0usize;
            let mut count: i32 = 0;
            let limit = if occ > 0 { occ as i32 } else { i32::MAX };
            while i < s_chars.len() {
                if count < limit
                    && i + k_chars.len() <= s_chars.len()
                    && (0..k_chars.len()).all(|j| eq(s_chars[i + j], k_chars[j]))
                {
                    out.push_str(&repl);
                    i += k_chars.len();
                    count += 1;
                } else {
                    out.push(s_chars[i]);
                    i += 1;
                }
            }
            eng.extended_code = count;
            Ok(Au3Value::String(out))
        }
        "stringsplit" => {
            need_args("StringSplit", args, 2, 3, line)?;
            let src = args[0].to_au3_string();
            let delim = args[1].to_au3_string();
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let entire_delim = (flag & 1) != 0;
            let no_count = (flag & 2) != 0;
            let parts: Vec<String> = if delim.is_empty() {
                src.chars().map(|c| c.to_string()).collect()
            } else if entire_delim {
                src.split(&delim).map(|s| s.to_string()).collect()
            } else {
                let dchars: Vec<char> = delim.chars().collect();
                src.split(|c| dchars.contains(&c))
                    .map(|s| s.to_string())
                    .collect()
            };
            if parts.len() <= 1 && !delim.is_empty() {
                eng.set_error(1, 0);
            }
            let mut data = Vec::with_capacity(parts.len() + usize::from(!no_count));
            if !no_count {
                data.push(Au3Value::Int32(parts.len() as i32));
            }
            for p in parts {
                data.push(Au3Value::String(p));
            }
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(data))))
        }
        "stringtoasciiarray" => {
            need_args("StringToASCIIArray", args, 1, 4, line)?;
            let s = args[0].to_au3_string();
            let chars: Vec<char> = s.chars().collect();
            let start = args.get(1).map(|v| v.to_i64().max(0) as usize).unwrap_or(0);
            let end = args
                .get(2)
                .map(|v| v.to_i64().max(0) as usize)
                .unwrap_or(chars.len())
                .min(chars.len());
            let mut out = Vec::new();
            if start < end {
                for &c in &chars[start..end] {
                    out.push(Au3Value::Int32(c as i32));
                }
            }
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(out))))
        }
        "stringfromasciiarray" => {
            need_args("StringFromASCIIArray", args, 1, 4, line)?;
            let Au3Value::Array(arr) = &args[0] else {
                eng.set_error(1, 0);
                return Ok(Au3Value::String(String::new()));
            };
            let start = args.get(1).map(|v| v.to_i64().max(0) as usize).unwrap_or(0);
            let end = args
                .get(2)
                .map(|v| {
                    let e = v.to_i64();
                    if e < 0 { arr.data.len() } else { (e as usize).min(arr.data.len()) }
                })
                .unwrap_or(arr.data.len());
            let mut out = String::new();
            if start < end {
                for v in &arr.data[start..end] {
                    let c = v.to_i64() as u32;
                    if c == 0 {
                        break;
                    }
                    if let Some(ch) = char::from_u32(c) {
                        out.push(ch);
                    }
                }
            }
            Ok(Au3Value::String(out))
        }
        "stringformat" => {
            need_args("StringFormat", args, 1, 33, line)?;
            let fmt = args[0].to_au3_string();
            Ok(Au3Value::String(au3_sprintf(&fmt, &args[1..])))
        }
        "stringregexp" => {
            need_args("StringRegExp", args, 2, 4, line)?;
            let text = args[0].to_au3_string();
            let pattern = args[1].to_au3_string();
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            let offset = args.get(3).map(|v| v.to_i64().max(1) as usize).unwrap_or(1);
            au3_string_regexp(&text, &pattern, flag, offset, eng)
        }
        "stringregexpreplace" => {
            need_args("StringRegExpReplace", args, 3, 4, line)?;
            let text = args[0].to_au3_string();
            let pattern = args[1].to_au3_string();
            let repl = args[2].to_au3_string();
            let count = args.get(3).map(|v| v.to_i64()).unwrap_or(0);
            au3_string_regexp_replace(&text, &pattern, &repl, count, eng)
        }
        "stringisalnum" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())),
        "stringisalpha" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphabetic())),
        "stringisascii" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| (c as u32) <= 0x7F)),
        "stringisdigit" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())),
        "stringislower" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase())),
        "stringisspace" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_whitespace())),
        "stringisupper" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase())),
        "stringisxdigit" => str_pred(args, line, |s| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())),
        "stringisint" => str_pred(args, line, |s| {
            let t = s.trim();
            !t.is_empty() && t.parse::<i64>().is_ok()
        }),
        "stringisfloat" => str_pred(args, line, |s| {
            let t = s.trim();
            (t.contains('.') || t.contains('e') || t.contains('E')) && t.parse::<f64>().is_ok()
        }),

        // ---- Timers & Sleep ----
        "timerinit" => {
            need_args("TimerInit", args, 0, 0, line)?;
            Ok(Au3Value::Int64(eng.rt.au3_now_ms() as i64))
        }
        "timerdiff" => {
            need_args("TimerDiff", args, 1, 1, line)?;
            let start = args[0].to_i64() as u64;
            let now = eng.rt.au3_now_ms();
            Ok(Au3Value::Double(now.saturating_sub(start) as f64))
        }
        "sleep" => {
            need_args("Sleep", args, 1, 1, line)?;
            let ms = args[0].to_i64().max(0) as u64;
            let until = eng.rt.au3_now_ms().saturating_add(ms);
            while eng.rt.au3_now_ms() < until {
                eng.pump_adlibs(line)?;
                let left = until.saturating_sub(eng.rt.au3_now_ms());
                eng.rt.au3_sleep_ms(left.min(10));
            }
            Ok(Au3Value::Int32(0))
        }

        // ---- Adlib & OnAutoItExit ----
        "adlibregister" => {
            need_args("AdlibRegister", args, 1, 2, line)?;
            let fname = args[0].to_au3_string();
            let interval = args.get(1).map(|v| v.to_i64().max(1) as u64).unwrap_or(250);
            let due = eng.rt.au3_now_ms().saturating_add(interval);
            if let Some(existing) = eng
                .adlibs
                .iter_mut()
                .find(|e| e.func_name.eq_ignore_ascii_case(&fname))
            {
                existing.interval_ms = interval;
                existing.next_due_ms = due;
            } else {
                eng.adlibs.push(Au3AdlibEntry {
                    func_name: fname,
                    interval_ms: interval,
                    next_due_ms: due,
                });
            }
            Ok(Au3Value::Int32(1))
        }
        "adlibunregister" => {
            need_args("AdlibUnRegister", args, 0, 1, line)?;
            if let Some(arg) = args.first() {
                let fname = arg.to_au3_string();
                let before = eng.adlibs.len();
                eng.adlibs
                    .retain(|e| !e.func_name.eq_ignore_ascii_case(&fname));
                Ok(Au3Value::Int32((before - eng.adlibs.len()) as i32))
            } else {
                let n = eng.adlibs.len() as i32;
                eng.adlibs.clear();
                Ok(Au3Value::Int32(n))
            }
        }
        "onautoitexitregister" => {
            need_args("OnAutoItExitRegister", args, 1, 1, line)?;
            let fname = args[0].to_au3_string();
            eng.on_exit_hooks.push(fname);
            Ok(Au3Value::Int32(1))
        }
        "onautoitexitunregister" => {
            need_args("OnAutoItExitUnRegister", args, 1, 1, line)?;
            let fname = args[0].to_au3_string();
            eng.on_exit_hooks
                .retain(|h| !h.eq_ignore_ascii_case(&fname));
            Ok(Au3Value::Int32(1))
        }

        // ---- Dynamic Reflection (Assign, Eval, IsDeclared, Call, Execute) ----
        "isdeclared" => {
            need_args("IsDeclared", args, 1, 1, line)?;
            let name = args[0].to_au3_string();
            let key = name.to_ascii_lowercase();
            let code = if eng.lookup_var_cell(&name).is_some() {
                if eng.globals.contains_key(&key) { 1 } else { -1 }
            } else {
                0
            };
            Ok(Au3Value::Int32(code))
        }
        "eval" => {
            need_args("Eval", args, 1, 1, line)?;
            let name = args[0].to_au3_string();
            if let Some(cell) = eng.lookup_var_cell(&name) {
                Ok(cell.value.borrow().clone())
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::String(String::new()))
            }
        }
        "assign" => {
            need_args("Assign", args, 2, 3, line)?;
            let name = args[0].to_au3_string();
            let val = args[1].clone();
            let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
            if flag == 4 && eng.lookup_var_cell(&name).is_none() {
                eng.set_error(1, 0);
                return Ok(Au3Value::Int32(0));
            }
            eng.write_var(&name, val, line)?;
            Ok(Au3Value::Int32(1))
        }
        "call" => {
            need_args("Call", args, 1, 255, line)?;
            let fname = match &args[0] {
                Au3Value::BuiltinFunc(n) => (*n).to_string(),
                Au3Value::UserFunc(n) => n.clone(),
                other => other.to_au3_string(),
            };
            // Support AutoIt `CallArgArray` convention when 2nd arg is an array with `[0] == "CallArgArray"`.
            let call_args: Vec<Au3Value> = if args.len() == 2
                && let Au3Value::Array(arr) = &args[1]
                && arr.dims.len() == 1
                && arr
                    .data
                    .first()
                    .is_some_and(|v| v.to_au3_string().eq_ignore_ascii_case("CallArgArray"))
            {
                arr.data[1..].to_vec()
            } else {
                args[1..].to_vec()
            };
            match eng.call_by_name(&fname, &call_args, line) {
                Ok(v) => Ok(v),
                Err(_) => {
                    eng.set_error(0xDEAD, 0xBEEF);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "execute" => {
            need_args("Execute", args, 1, 1, line)?;
            let code = args[0].to_au3_string();
            let wrapped = format!("Return ({code})\n");
            match parse_au3(&wrapped) {
                Ok(stmts) => {
                    if let Some(crate::au3::ast::Au3Stmt::Return { value: Some(expr), .. }) =
                        stmts.first()
                    {
                        match eng.eval_expr(expr) {
                            Ok(v) => Ok(v),
                            Err(_) => {
                                eng.set_error(1, 0);
                                Ok(Au3Value::String(String::new()))
                            }
                        }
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

        _ => Err(err(format!("Unimplemented AutoIt built-in: {lower}"), line)),
    }
}

fn str_pred(
    args: &[Au3Value],
    line: u32,
    f: impl FnOnce(&str) -> bool,
) -> Result<Au3Value, RuntimeFailure> {
    need_args("StringIs*", args, 1, 1, line)?;
    let s = args[0].to_au3_string();
    Ok(Au3Value::Int32(if f(&s) { 1 } else { 0 }))
}

fn au3_sprintf(fmt: &str, args: &[Au3Value]) -> String {
    let bytes = fmt.as_bytes();
    let mut out = String::with_capacity(fmt.len());
    let mut i = 0usize;
    let mut arg_idx = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'n' => {
                    out.push('\n');
                    i += 2;
                    continue;
                }
                b'r' => {
                    out.push('\r');
                    i += 2;
                    continue;
                }
                b't' => {
                    out.push('\t');
                    i += 2;
                    continue;
                }
                b'\\' => {
                    out.push('\\');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        if bytes[i] != b'%' {
            let ch = fmt[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
            out.push('%');
            i += 2;
            continue;
        }
        let start = i;
        i += 1;
        let mut left_align = false;
        let mut zero_pad = false;
        let mut plus_sign = false;
        while i < bytes.len() {
            match bytes[i] {
                b'-' => {
                    left_align = true;
                    i += 1;
                }
                b'0' => {
                    zero_pad = true;
                    i += 1;
                }
                b'+' => {
                    plus_sign = true;
                    i += 1;
                }
                b' ' | b'#' => i += 1,
                _ => break,
            }
        }
        let mut width: usize = 0;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            width = width * 10 + (bytes[i] - b'0') as usize;
            i += 1;
        }
        let mut prec: Option<usize> = None;
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            let mut p = 0usize;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                p = p * 10 + (bytes[i] - b'0') as usize;
                i += 1;
            }
            prec = Some(p);
        }
        // Optional length modifier (`l`, `ll`, `I64`)
        if i < bytes.len() && matches!(bytes[i], b'l' | b'h') {
            i += 1;
            if i < bytes.len() && bytes[i] == b'l' {
                i += 1;
            }
        }
        if i >= bytes.len() {
            out.push_str(&fmt[start..]);
            break;
        }
        let spec = bytes[i] as char;
        i += 1;
        let val = args.get(arg_idx).cloned().unwrap_or(Au3Value::Int32(0));
        arg_idx += 1;
        let formatted = match spec {
            's' => {
                let s = val.to_au3_string();
                match prec {
                    Some(p) => s.chars().take(p).collect(),
                    None => s,
                }
            }
            'd' | 'i' => {
                let n = val.to_i64();
                if plus_sign && n >= 0 {
                    format!("+{n}")
                } else {
                    format!("{n}")
                }
            }
            'u' => format!("{}", val.to_i64() as u64),
            'x' => format!("{:x}", val.to_i64() as u64),
            'X' => format!("{:X}", val.to_i64() as u64),
            'o' => format!("{:o}", val.to_i64() as u64),
            'f' | 'F' => {
                let p = prec.unwrap_or(6);
                format!("{:.*}", p, val.to_f64())
            }
            'e' => format!("{:.*e}", prec.unwrap_or(6), val.to_f64()),
            'E' => format!("{:.*E}", prec.unwrap_or(6), val.to_f64()),
            'g' | 'G' => format_au3_float(val.to_f64()),
            'c' => char::from_u32(val.to_i64() as u32)
                .map(|c| c.to_string())
                .unwrap_or_default(),
            _ => fmt[start..i].to_string(),
        };
        if width > formatted.len() {
            let pad = width - formatted.len();
            let pad_ch = if zero_pad && !left_align { '0' } else { ' ' };
            if left_align {
                out.push_str(&formatted);
                for _ in 0..pad {
                    out.push(' ');
                }
            } else if pad_ch == '0'
                && (formatted.starts_with('+') || formatted.starts_with('-') || formatted.starts_with(' '))
                && matches!(spec, 'd' | 'i' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G')
            {
                let (sign, rest) = formatted.split_at(1);
                out.push_str(sign);
                for _ in 0..pad {
                    out.push('0');
                }
                out.push_str(rest);
            } else {
                for _ in 0..pad {
                    out.push(pad_ch);
                }
                out.push_str(&formatted);
            }
        } else {
            out.push_str(&formatted);
        }
    }
    out
}

fn au3_string_regexp(
    text: &str,
    pattern: &str,
    flag: i64,
    offset: usize,
    eng: &mut Au3Engine<'_, '_>,
) -> Result<Au3Value, RuntimeFailure> {
    let re = match Regex::new(pattern) {
        Ok(r) => r,
        Err(_) => {
            eng.set_error(2, 0);
            return Ok(Au3Value::Int32(0));
        }
    };
    let chars: Vec<char> = text.chars().collect();
    let start_pos = offset.saturating_sub(1).min(chars.len());
    let gcount = re.group_count().saturating_sub(1);

    if flag == 0 {
        let hit = re.find_at_chars(&chars, start_pos).ok().flatten().is_some();
        return Ok(Au3Value::Int32(if hit { 1 } else { 0 }));
    }

    if flag == 1 || flag == 2 {
        match re.find_at_chars(&chars, start_pos) {
            Ok(Some(m)) => {
                let mut arr = Vec::new();
                if flag == 2 {
                    arr.push(Au3Value::String(m.text(&chars)));
                }
                for g in 1..=gcount {
                    arr.push(Au3Value::String(m.group(g, &chars).unwrap_or_default()));
                }
                if arr.is_empty() && flag == 1 {
                    arr.push(Au3Value::String(m.text(&chars)));
                }
                let (_, end) = m.span();
                eng.extended_code = (end + 1) as i32;
                Ok(Au3Value::Array(Box::new(Au3Array::from_1d(arr))))
            }
            _ => {
                eng.set_error(1, 0);
                Ok(Au3Value::Int32(0))
            }
        }
    } else if flag == 3 || flag == 4 {
        let mut cursor = start_pos;
        let mut out = Vec::new();
        while cursor <= chars.len() {
            let Ok(Some(m)) = re.find_at_chars(&chars, cursor) else {
                break;
            };
            let (ms, me) = m.span();
            if flag == 3 {
                if gcount > 0 {
                    for g in 1..=gcount {
                        out.push(Au3Value::String(m.group(g, &chars).unwrap_or_default()));
                    }
                } else {
                    out.push(Au3Value::String(m.text(&chars)));
                }
            } else {
                let mut sub = vec![Au3Value::String(m.text(&chars))];
                for g in 1..=gcount {
                    sub.push(Au3Value::String(m.group(g, &chars).unwrap_or_default()));
                }
                out.push(Au3Value::Array(Box::new(Au3Array::from_1d(sub))));
            }
            cursor = if me > ms { me } else { me + 1 };
        }
        if out.is_empty() {
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        } else {
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(out))))
        }
    } else {
        eng.set_error(1, 0);
        Ok(Au3Value::Int32(0))
    }
}

fn au3_string_regexp_replace(
    text: &str,
    pattern: &str,
    repl: &str,
    count: i64,
    eng: &mut Au3Engine<'_, '_>,
) -> Result<Au3Value, RuntimeFailure> {
    let re = match Regex::new(pattern) {
        Ok(r) => r,
        Err(_) => {
            eng.set_error(2, 0);
            return Ok(Au3Value::String(text.to_string()));
        }
    };
    let chars: Vec<char> = text.chars().collect();
    let limit = if count <= 0 { usize::MAX } else { count as usize };
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut replaced = 0usize;
    while cursor <= chars.len() && replaced < limit {
        let Ok(Some(m)) = re.find_at_chars(&chars, cursor) else {
            break;
        };
        let (ms, me) = m.span();
        for &c in &chars[cursor..ms] {
            out.push(c);
        }
        let rbytes = repl.as_bytes();
        let mut ri = 0usize;
        while ri < rbytes.len() {
            if (rbytes[ri] == b'$' || rbytes[ri] == b'\\') && ri + 1 < rbytes.len() {
                let next = rbytes[ri + 1];
                if next.is_ascii_digit() {
                    let idx = (next - b'0') as usize;
                    if idx == 0 {
                        out.push_str(&m.text(&chars));
                    } else if let Some(gs) = m.group(idx, &chars) {
                        out.push_str(&gs);
                    }
                    ri += 2;
                    continue;
                }
                if next == rbytes[ri] {
                    out.push(next as char);
                    ri += 2;
                    continue;
                }
            }
            let ch = repl[ri..].chars().next().unwrap();
            out.push(ch);
            ri += ch.len_utf8();
        }
        replaced += 1;
        if me == ms {
            if me < chars.len() {
                out.push(chars[me]);
                cursor = me + 1;
            } else {
                cursor = chars.len() + 1;
                break;
            }
        } else {
            cursor = me;
        }
    }
    if cursor < chars.len() {
        for &c in &chars[cursor..] {
            out.push(c);
        }
    }
    eng.extended_code = replaced as i32;
    Ok(Au3Value::String(out))
}
