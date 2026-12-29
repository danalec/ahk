//! AU8 Native FFI (`Dll*`, `DllStruct*`), COM (`Obj*`), and Network (`TCP*`, `UDP*`, `Inet*`, `Ping`) built-ins (42 functions).
//!
//! Preserves `#![no_std]` compatibility (real `std::net` TCP/UDP sockets under `feature = "std"`,
//! graceful `@error` fallback under `no_std`) and zero coupling to AHK dialect modules.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::au3::runtime::Au3Engine;
use crate::au3::types::{Au3Array, Au3FieldType, Au3Struct, Au3StructField, Au3Value};
use crate::dll::{Convention, NativeArg, NativeCall, NativeType, NativeValue};
use crate::runtime::{RuntimeError, RuntimeFailure};

pub const FFI_NET_BUILTINS: &[&str] = &[
    "DllCall",
    "DllCallAddress",
    "DllCallbackFree",
    "DllCallbackGetPtr",
    "DllCallbackRegister",
    "DllClose",
    "DllOpen",
    "DllStructCreate",
    "DllStructGetData",
    "DllStructGetPtr",
    "DllStructGetSize",
    "DllStructSetData",
    "FtpSetProxy",
    "HttpSetProxy",
    "HttpSetUserAgent",
    "InetClose",
    "InetGet",
    "InetGetInfo",
    "InetGetSize",
    "InetRead",
    "ObjCreate",
    "ObjCreateInterface",
    "ObjEvent",
    "ObjGet",
    "ObjName",
    "Ping",
    "TCPAccept",
    "TCPCloseSocket",
    "TCPConnect",
    "TCPListen",
    "TCPNameToIP",
    "TCPRecv",
    "TCPSend",
    "TCPShutdown",
    "TCPStartup",
    "UDPBind",
    "UDPCloseSocket",
    "UDPOpen",
    "UDPRecv",
    "UDPSend",
    "UDPShutdown",
    "UDPStartup",
];

pub fn canonical_name(lower: &str) -> Option<&'static str> {
    FFI_NET_BUILTINS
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

fn parse_struct_field_type(tok: &str) -> Option<Au3FieldType> {
    match tok.to_ascii_lowercase().as_str() {
        "byte" | "boolean" => Some(Au3FieldType::UByte),
        "char" => Some(Au3FieldType::Char),
        "wchar" | "tchar" => Some(Au3FieldType::WChar),
        "short" => Some(Au3FieldType::Short),
        "ushort" | "word" => Some(Au3FieldType::UShort),
        "int" | "long" | "bool" => Some(Au3FieldType::Int),
        "uint" | "ulong" | "dword" => Some(Au3FieldType::UInt),
        "int64" => Some(Au3FieldType::Int64),
        "uint64" => Some(Au3FieldType::UInt64),
        "float" => Some(Au3FieldType::Float),
        "double" => Some(Au3FieldType::Double),
        "ptr" | "int_ptr" | "uint_ptr" | "long_ptr" | "ulong_ptr" | "lparam" | "wparam"
        | "lresult" | "handle" => Some(Au3FieldType::Ptr),
        "hwnd" => Some(Au3FieldType::HWnd),
        _ => None,
    }
}

fn parse_dll_struct(tag: &str, external_ptr: Option<usize>) -> Result<Au3Struct, i32> {
    let mut fields = Vec::new();
    let mut offset: usize = 0;
    let mut pack: usize = 8;
    let mut max_align: usize = 1;

    for raw_part in tag.split(';') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        if lower == "struct" || lower == "endstruct" {
            continue;
        }
        if let Some(rest) = lower.strip_prefix("align") {
            let n = rest.trim().parse::<usize>().unwrap_or(8);
            if matches!(n, 1 | 2 | 4 | 8 | 16) {
                pack = n;
                continue;
            }
            return Err(3);
        }
        let mut tokens = part.split_whitespace();
        let Some(type_tok) = tokens.next() else {
            continue;
        };
        let (base_type_str, inline_count) = split_array_dim(type_tok)?;
        let Some(kind) = parse_struct_field_type(base_type_str) else {
            return Err(2);
        };
        let (name, count) = if let Some(name_tok) = tokens.next() {
            let (base_name, name_count) = split_array_dim(name_tok)?;
            (Some(base_name.to_string()), name_count.or(inline_count).unwrap_or(1))
        } else {
            (None, inline_count.unwrap_or(1))
        };
        let elem_size = kind.size();
        let align = elem_size.min(pack).max(1);
        max_align = max_align.max(align);
        offset = (offset + align - 1) & !(align - 1);
        fields.push(Au3StructField {
            name,
            kind,
            offset,
            count,
            elem_size,
        });
        offset += elem_size * count;
    }
    if fields.is_empty() {
        return Err(1);
    }
    let total = (offset + max_align - 1) & !(max_align - 1);
    Ok(Au3Struct {
        fields,
        bytes: vec![0u8; total],
        external_ptr,
    })
}

fn split_array_dim(tok: &str) -> Result<(&str, Option<usize>), i32> {
    if let Some(lb) = tok.find('[') {
        let Some(rb) = tok.rfind(']') else {
            return Err(2);
        };
        if rb <= lb {
            return Err(2);
        }
        let n = tok[lb + 1..rb].trim().parse::<usize>().map_err(|_| 2)?;
        Ok((&tok[..lb], Some(n.max(1))))
    } else {
        Ok((tok, None))
    }
}

fn resolve_struct_field<'a>(st: &'a Au3Struct, elem: &Au3Value) -> Option<&'a Au3StructField> {
    match elem {
        Au3Value::String(name) => st
            .fields
            .iter()
            .find(|f| f.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name))),
        other => {
            let idx = other.to_i64();
            if idx >= 1 {
                st.fields.get((idx - 1) as usize)
            } else {
                None
            }
        }
    }
}

fn read_struct_field(st: &Au3Struct, field: &Au3StructField, index: Option<i64>) -> Au3Value {
    let buf = &st.bytes;
    // Char/WChar array without explicit element index reads NUL-terminated string.
    if index.is_none() && field.count > 1 && matches!(field.kind, Au3FieldType::Char | Au3FieldType::WChar) {
        let start = field.offset;
        let end = (start + field.count * field.elem_size).min(buf.len());
        let slice = &buf[start..end];
        if field.kind == Au3FieldType::Char {
            let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
            return Au3Value::String(String::from_utf8_lossy(&slice[..nul]).into_owned());
        } else {
            let mut units = Vec::new();
            for &chunk in slice.as_chunks::<2>().0 {
                let u = u16::from_le_bytes(chunk);
                if u == 0 {
                    break;
                }
                units.push(u);
            }
            return Au3Value::String(String::from_utf16_lossy(&units));
        }
    }
    let idx0 = index.map(|i| (i - 1).max(0) as usize).unwrap_or(0).min(field.count.saturating_sub(1));
    let off = field.offset + idx0 * field.elem_size;
    let slice = buf.get(off..off + field.elem_size).unwrap_or(&[]);
    if slice.len() < field.elem_size {
        return Au3Value::Int32(0);
    }
    match field.kind {
        Au3FieldType::Byte => Au3Value::Int32(i32::from(slice[0] as i8)),
        Au3FieldType::UByte => Au3Value::Int32(i32::from(slice[0])),
        Au3FieldType::Char => {
            if slice[0] == 0 {
                Au3Value::String(String::new())
            } else {
                Au3Value::String((slice[0] as char).to_string())
            }
        }
        Au3FieldType::WChar => {
            let u = u16::from_le_bytes([slice[0], slice[1]]);
            if u == 0 {
                Au3Value::String(String::new())
            } else {
                Au3Value::String(char::from_u32(u32::from(u)).unwrap_or('\0').to_string())
            }
        }
        Au3FieldType::Short => Au3Value::Int32(i32::from(i16::from_le_bytes([slice[0], slice[1]]))),
        Au3FieldType::UShort => Au3Value::Int32(i32::from(u16::from_le_bytes([slice[0], slice[1]]))),
        Au3FieldType::Bool | Au3FieldType::Int => {
            Au3Value::Int32(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        }
        Au3FieldType::UInt => {
            Au3Value::from_i64(i64::from(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])))
        }
        Au3FieldType::Int64 => {
            Au3Value::Int64(i64::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]))
        }
        Au3FieldType::UInt64 => {
            Au3Value::Int64(u64::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]) as i64)
        }
        Au3FieldType::Float => {
            Au3Value::Double(f64::from(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])))
        }
        Au3FieldType::Double => {
            Au3Value::Double(f64::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]))
        }
        Au3FieldType::Ptr | Au3FieldType::HWnd => {
            let p = if core::mem::size_of::<usize>() == 8 {
                u64::from_le_bytes([
                    slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
                ]) as usize
            } else {
                u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize
            };
            if field.kind == Au3FieldType::HWnd {
                Au3Value::HWnd(p)
            } else {
                Au3Value::Ptr(p)
            }
        }
    }
}

fn write_struct_field(st: &mut Au3Struct, field: &Au3StructField, val: &Au3Value, index: Option<i64>) {
    if index.is_none() && field.count > 1 && matches!(field.kind, Au3FieldType::Char | Au3FieldType::WChar) {
        let start = field.offset;
        let total = field.count * field.elem_size;
        if start + total > st.bytes.len() {
            return;
        }
        st.bytes[start..start + total].fill(0);
        let s = val.to_au3_string();
        if field.kind == Au3FieldType::Char {
            let b = s.as_bytes();
            let copy = b.len().min(field.count);
            st.bytes[start..start + copy].copy_from_slice(&b[..copy]);
        } else {
            for (i, u) in s.encode_utf16().take(field.count).enumerate() {
                let le = u.to_le_bytes();
                st.bytes[start + i * 2] = le[0];
                st.bytes[start + i * 2 + 1] = le[1];
            }
        }
        return;
    }
    let idx0 = index.map(|i| (i - 1).max(0) as usize).unwrap_or(0).min(field.count.saturating_sub(1));
    let off = field.offset + idx0 * field.elem_size;
    if off + field.elem_size > st.bytes.len() {
        return;
    }
    match field.kind {
        Au3FieldType::Byte => st.bytes[off] = val.to_i64() as u8,
        Au3FieldType::UByte => st.bytes[off] = val.to_i64() as u8,
        Au3FieldType::Char => {
            let s = val.to_au3_string();
            st.bytes[off] = s.as_bytes().first().copied().unwrap_or(0);
        }
        Au3FieldType::WChar => {
            let s = val.to_au3_string();
            let u = s.encode_utf16().next().unwrap_or(0);
            st.bytes[off..off + 2].copy_from_slice(&u.to_le_bytes());
        }
        Au3FieldType::Short => st.bytes[off..off + 2].copy_from_slice(&(val.to_i64() as i16).to_le_bytes()),
        Au3FieldType::UShort => st.bytes[off..off + 2].copy_from_slice(&(val.to_i64() as u16).to_le_bytes()),
        Au3FieldType::Bool | Au3FieldType::Int => {
            st.bytes[off..off + 4].copy_from_slice(&(val.to_i64() as i32).to_le_bytes());
        }
        Au3FieldType::UInt => {
            st.bytes[off..off + 4].copy_from_slice(&(val.to_i64() as u32).to_le_bytes());
        }
        Au3FieldType::Int64 => st.bytes[off..off + 8].copy_from_slice(&val.to_i64().to_le_bytes()),
        Au3FieldType::UInt64 => st.bytes[off..off + 8].copy_from_slice(&(val.to_i64() as u64).to_le_bytes()),
        Au3FieldType::Float => st.bytes[off..off + 4].copy_from_slice(&(val.to_f64() as f32).to_le_bytes()),
        Au3FieldType::Double => st.bytes[off..off + 8].copy_from_slice(&val.to_f64().to_le_bytes()),
        Au3FieldType::Ptr | Au3FieldType::HWnd => {
            let p = val.to_i64() as usize;
            st.bytes[off..off + core::mem::size_of::<usize>()].copy_from_slice(&p.to_ne_bytes());
        }
    }
}

fn parse_au3_dll_type(raw: &str) -> (NativeType, bool, Convention) {
    let mut s = raw.trim().to_ascii_lowercase();
    let conv = if let Some(base) = s.strip_suffix(":cdecl") {
        s = base.trim().to_string();
        Convention::Cdecl
    } else if let Some(base) = s.strip_suffix(":stdcall") {
        s = base.trim().to_string();
        Convention::Standard
    } else {
        Convention::Standard
    };
    let is_ptr = s.ends_with('*');
    if is_ptr {
        s = s.trim_end_matches('*').trim().to_string();
    }
    let nt = match s.as_str() {
        "none" => NativeType::Int,
        "byte" | "boolean" => NativeType::UChar,
        "short" => NativeType::Short,
        "ushort" | "word" => NativeType::UShort,
        "int" | "long" | "bool" => NativeType::Int,
        "uint" | "ulong" | "dword" => NativeType::UInt,
        "int64" => NativeType::Int64,
        "uint64" => NativeType::UInt64,
        "float" => NativeType::Float,
        "double" => NativeType::Double,
        "str" => NativeType::AStr,
        "wstr" => NativeType::WStr,
        "struct" => NativeType::Ptr,
        _ => NativeType::Ptr,
    };
    (nt, is_ptr, conv)
}

fn au3_to_native_arg(ty: NativeType, is_ptr: bool, val: &Au3Value) -> NativeArg {
    let nv = match ty {
        NativeType::AStr => {
            let mut b = val.to_au3_string().into_bytes();
            b.push(0);
            NativeValue::Bytes(b)
        }
        NativeType::WStr | NativeType::Str => {
            let mut b = Vec::new();
            for u in val.to_au3_string().encode_utf16() {
                b.extend_from_slice(&u.to_le_bytes());
            }
            b.extend_from_slice(&[0, 0]);
            NativeValue::Bytes(b)
        }
        NativeType::Float | NativeType::Double => NativeValue::Float(val.to_f64()),
        _ => match val {
            Au3Value::DllStruct(st) => {
                let b = st.borrow();
                let ptr = b.external_ptr.unwrap_or_else(|| b.bytes.as_ptr() as usize);
                NativeValue::Integer(ptr as i64)
            }
            other => NativeValue::Integer(other.to_i64()),
        },
    };
    NativeArg {
        kind: ty,
        address: is_ptr && !matches!(ty, NativeType::AStr | NativeType::WStr | NativeType::Str),
        value: nv,
    }
}

fn native_to_au3(nv: &NativeValue, nt: NativeType) -> Au3Value {
    match nv {
        NativeValue::Integer(n) => match nt {
            NativeType::Ptr => Au3Value::Ptr(*n as usize),
            _ => Au3Value::from_i64(*n),
        },
        NativeValue::Float(f) => Au3Value::Double(*f),
        NativeValue::Bytes(b) => match nt {
            NativeType::WStr | NativeType::Str => {
                let mut units = Vec::with_capacity(b.len() / 2);
                for &ch in b.as_chunks::<2>().0 {
                    let u = u16::from_le_bytes(ch);
                    if u == 0 {
                        break;
                    }
                    units.push(u);
                }
                Au3Value::String(String::from_utf16_lossy(&units))
            }
            _ => {
                let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
                Au3Value::String(String::from_utf8_lossy(&b[..end]).into_owned())
            }
        },
    }
}

pub(crate) fn dispatch(
    lower: &str,
    args: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    eng.set_error(0, 0);

    match lower {
        // ---- DllStruct* ----
        "dllstructcreate" => {
            need_args("DllStructCreate", args, 1, 2, line)?;
            let tag = args[0].to_au3_string();
            let ext_ptr = args.get(1).map(|v| v.to_i64() as usize).filter(|&p| p != 0);
            match parse_dll_struct(&tag, ext_ptr) {
                Ok(mut st) => {
                    if let Some(ptr) = ext_ptr
                        && let Some(raw) = eng
                            .rt
                            .au3_desktop()
                            .the_bytes_of_the_memory(ptr as u64, st.bytes.len())
                    {
                        let n = raw.len().min(st.bytes.len());
                        st.bytes[..n].copy_from_slice(&raw[..n]);
                    }
                    Ok(Au3Value::DllStruct(Rc::new(RefCell::new(st))))
                }
                Err(code) => {
                    eng.set_error(code, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "dllstructgetsize" => {
            need_args("DllStructGetSize", args, 1, 1, line)?;
            if let Au3Value::DllStruct(st) = &args[0] {
                Ok(Au3Value::Int32(st.borrow().bytes.len() as i32))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::Int32(0))
            }
        }
        "dllstructgetptr" => {
            need_args("DllStructGetPtr", args, 1, 2, line)?;
            if let Au3Value::DllStruct(st) = &args[0] {
                let b = st.borrow();
                let base = b.external_ptr.unwrap_or_else(|| b.bytes.as_ptr() as usize);
                if let Some(elem) = args.get(1) {
                    if let Some(field) = resolve_struct_field(&b, elem) {
                        return Ok(Au3Value::Ptr(base + field.offset));
                    }
                    eng.set_error(2, 0);
                    return Ok(Au3Value::Ptr(0));
                }
                return Ok(Au3Value::Ptr(base));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Ptr(0))
        }
        "dllstructgetdata" => {
            need_args("DllStructGetData", args, 2, 3, line)?;
            if let Au3Value::DllStruct(st) = &args[0] {
                let b = st.borrow();
                if let Some(field) = resolve_struct_field(&b, &args[1]) {
                    let idx = args.get(2).map(|v| v.to_i64());
                    return Ok(read_struct_field(&b, field, idx));
                }
                eng.set_error(2, 0);
                return Ok(Au3Value::Int32(0));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "dllstructsetdata" => {
            need_args("DllStructSetData", args, 3, 4, line)?;
            if let Au3Value::DllStruct(st) = &args[0] {
                let mut b = st.borrow_mut();
                let field_copy = resolve_struct_field(&b, &args[1]).cloned();
                if let Some(field) = field_copy {
                    let idx = args.get(3).map(|v| v.to_i64());
                    write_struct_field(&mut b, &field, &args[2], idx);
                    if let Some(ext) = b.external_ptr {
                        let _ = eng
                            .rt
                            .au3_desktop()
                            .the_memory_is_written(ext as u64, &b.bytes);
                    }
                    return Ok(args[2].clone());
                }
                eng.set_error(2, 0);
                return Ok(Au3Value::Int32(0));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }

        // ---- DllOpen / DllClose / DllCall / DllCallAddress / DllCallback* ----
        "dllopen" => {
            need_args("DllOpen", args, 1, 1, line)?;
            let name = args[0].to_au3_string();
            if eng.rt.au3_desktop().load_library(&name).is_ok() {
                let id = eng.alloc_dll_handle(name);
                Ok(Au3Value::Int32(id))
            } else {
                Ok(Au3Value::Int32(-1))
            }
        }
        "dllclose" => {
            need_args("DllClose", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            eng.dll_handles.remove(&id);
            Ok(Au3Value::Int32(0))
        }
        "dllcall" | "dllcalladdress" => {
            let is_addr = lower == "dllcalladdress";
            need_args(lower, args, if is_addr { 2 } else { 3 }, 67, line)?;
            let (ret_type_str, arg_start) = if is_addr {
                (args[0].to_au3_string(), 2usize)
            } else {
                (args[1].to_au3_string(), 3usize)
            };
            let (returns, _, convention) = parse_au3_dll_type(&ret_type_str);
            let mut native_args = Vec::new();
            let mut arg_types = Vec::new();
            let mut i = arg_start;
            while i + 1 < args.len() {
                let (nt, is_ptr, _) = parse_au3_dll_type(&args[i].to_au3_string());
                native_args.push(au3_to_native_arg(nt, is_ptr, &args[i + 1]));
                arg_types.push(nt);
                i += 2;
            }
            let (library, function) = if is_addr {
                (String::new(), String::new())
            } else {
                let lib = match args[0] {
                    Au3Value::Int32(id) => eng
                        .dll_handles
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| id.to_string()),
                    _ => args[0].to_au3_string(),
                };
                (lib, args[2].to_au3_string())
            };
            let mut call = NativeCall {
                library,
                function,
                convention,
                arguments: native_args,
                returns,
            };
            let res = if is_addr {
                let addr = args[1].to_i64() as u64;
                eng.rt.au3_desktop().call_native_at(addr, &mut call)
            } else {
                eng.rt.au3_desktop().call_native(&mut call)
            };
            match res {
                Ok(nr) => {
                    let mut out = Vec::with_capacity(1 + call.arguments.len());
                    if ret_type_str.eq_ignore_ascii_case("none") {
                        out.push(Au3Value::Int32(0));
                    } else {
                        out.push(native_to_au3(&nr.value, nr.kind));
                    }
                    for (arg, nt) in call.arguments.iter().zip(arg_types.iter()) {
                        out.push(native_to_au3(&arg.value, *nt));
                    }
                    Ok(Au3Value::Array(Box::new(Au3Array::from_1d(out))))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "dllcallbackregister" => {
            need_args("DllCallbackRegister", args, 3, 3, line)?;
            let fname = args[0].to_au3_string();
            let id = eng.alloc_callback_handle(fname);
            Ok(Au3Value::Int32(id))
        }
        "dllcallbackgetptr" => {
            need_args("DllCallbackGetPtr", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            match eng.callback_handles.get(&id) {
                Some(&(p, _)) => Ok(Au3Value::Ptr(p)),
                None => Ok(Au3Value::Int32(0)),
            }
        }
        "dllcallbackfree" => {
            need_args("DllCallbackFree", args, 1, 1, line)?;
            let id = args[0].to_i64() as i32;
            eng.callback_handles.remove(&id);
            Ok(Au3Value::Int32(0))
        }

        // ---- COM (`Obj*`) ----
        "objcreate" => {
            need_args("ObjCreate", args, 1, 4, line)?;
            let cls = args[0].to_au3_string();
            match eng.rt.au3_desktop().com_object_of_the_class(&cls, None) {
                Ok(obj) => {
                    let id = eng.alloc_com_object(obj);
                    Ok(Au3Value::ComObj(id))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "objget" => {
            need_args("ObjGet", args, 1, 3, line)?;
            let name = args[0].to_au3_string();
            match eng.rt.au3_desktop().com_object_of_the_running(&name) {
                Ok(obj) => {
                    let id = eng.alloc_com_object(obj);
                    Ok(Au3Value::ComObj(id))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "objname" => {
            need_args("ObjName", args, 1, 2, line)?;
            let flag = args.get(1).map(|v| v.to_i64()).unwrap_or(1);
            let what = match flag {
                2 => "desc",
                3 => "progid",
                4 => "file",
                5 => "module",
                6 => "clsid",
                7 => "iid",
                _ => "name",
            };
            if let Au3Value::ComObj(id) = args[0]
                && let Some(obj) = eng.com_objects.get(&id).cloned()
                && let Ok(s) = eng.rt.au3_desktop().com_type_of_the_object(&obj, what)
            {
                let out = if flag == 1
                    && s.len() > 1
                    && s.starts_with('I')
                    && s.as_bytes()[1].is_ascii_uppercase()
                {
                    s[1..].to_string()
                } else {
                    s
                };
                return Ok(Au3Value::String(out));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "objevent" => {
            need_args("ObjEvent", args, 1, 3, line)?;
            if args[0].to_au3_string().eq_ignore_ascii_case("AutoIt.Error") {
                if let Some(handler) = args.get(1) {
                    let h = handler.to_au3_string();
                    eng.com_error_handler = (!h.is_empty()).then_some(h);
                    return Ok(Au3Value::Int32(1));
                }
                return Ok(Au3Value::String(
                    eng.com_error_handler.clone().unwrap_or_default(),
                ));
            }
            Ok(Au3Value::Int32(1))
        }
        "objcreateinterface" => {
            need_args("ObjCreateInterface", args, 2, 4, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }

        // ---- Network: TCP / UDP / Inet / Ping ----
        "tcpstartup" | "udpstartup" => {
            eng.net_started = true;
            Ok(Au3Value::Bool(true))
        }
        "tcpshutdown" | "udpshutdown" => {
            eng.net_started = false;
            #[cfg(feature = "std")]
            {
                eng.tcp_listeners.clear();
                eng.tcp_streams.clear();
                eng.udp_sockets.clear();
            }
            Ok(Au3Value::Bool(true))
        }
        "tcpnametoip" => {
            need_args("TCPNameToIP", args, 1, 1, line)?;
            let host = args[0].to_au3_string();
            let _ = &host;
            #[cfg(feature = "std")]
            {
                use std::net::ToSocketAddrs;
                if let Ok(mut addrs) = (host.as_str(), 0u16).to_socket_addrs()
                    && let Some(first) = addrs.next()
                {
                    return Ok(Au3Value::String(first.ip().to_string()));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "tcplisten" => {
            need_args("TCPListen", args, 2, 3, line)?;
            #[cfg(feature = "std")]
            {
                let ip = args[0].to_au3_string();
                let port = args[1].to_i64() as u16;
                if let Ok(listener) = std::net::TcpListener::bind((ip.as_str(), port)) {
                    let bound_port = listener.local_addr().map(|a| a.port() as i32).unwrap_or(0);
                    let _ = listener.set_nonblocking(true);
                    let id = eng.alloc_tcp_listener(listener);
                    eng.extended_code = bound_port;
                    return Ok(Au3Value::Int32(id));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(-1))
        }
        "tcpaccept" => {
            need_args("TCPAccept", args, 1, 1, line)?;
            #[cfg(feature = "std")]
            {
                let id = args[0].to_i64() as i32;
                if let Some(listener) = eng.tcp_listeners.get(&id)
                    && let Ok((stream, _)) = listener.accept()
                {
                    let _ = stream.set_nonblocking(true);
                    let sid = eng.alloc_tcp_stream(stream);
                    return Ok(Au3Value::Int32(sid));
                }
            }
            Ok(Au3Value::Int32(-1))
        }
        "tcpconnect" => {
            need_args("TCPConnect", args, 2, 2, line)?;
            #[cfg(feature = "std")]
            {
                let ip = args[0].to_au3_string();
                let port = args[1].to_i64() as u16;
                if let Ok(stream) = std::net::TcpStream::connect((ip.as_str(), port)) {
                    let _ = stream.set_nonblocking(true);
                    let sid = eng.alloc_tcp_stream(stream);
                    return Ok(Au3Value::Int32(sid));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(-1))
        }
        "tcpsend" => {
            need_args("TCPSend", args, 2, 2, line)?;
            #[cfg(feature = "std")]
            {
                use std::io::Write;
                let sid = args[0].to_i64() as i32;
                let data: Vec<u8> = match &args[1] {
                    Au3Value::Binary(b) => b.clone(),
                    other => other.to_au3_string().into_bytes(),
                };
                if let Some(stream) = eng.tcp_streams.get_mut(&sid)
                    && let Ok(n) = stream.write(&data)
                {
                    return Ok(Au3Value::Int32(n as i32));
                }
            }
            eng.set_error(if eng.net_started { 1 } else { 10093 }, 0);
            Ok(Au3Value::Int32(0))
        }
        "tcprecv" => {
            need_args("TCPRecv", args, 2, 3, line)?;
            #[cfg(feature = "std")]
            {
                use std::io::Read;
                let sid = args[0].to_i64() as i32;
                let maxlen = args[1].to_i64().clamp(1, 65536) as usize;
                let binary = args.get(2).map(|v| v.to_i64()).unwrap_or(0) == 1;
                if let Some(stream) = eng.tcp_streams.get_mut(&sid) {
                    let mut buf = vec![0u8; maxlen];
                    match stream.read(&mut buf) {
                        Ok(0) => {
                            eng.set_error(-1, 0);
                            return Ok(Au3Value::String(String::new()));
                        }
                        Ok(n) => {
                            buf.truncate(n);
                            return Ok(if binary {
                                Au3Value::Binary(buf)
                            } else {
                                Au3Value::String(String::from_utf8_lossy(&buf).into_owned())
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            return Ok(if binary {
                                Au3Value::Binary(Vec::new())
                            } else {
                                Au3Value::String(String::new())
                            });
                        }
                        Err(_) => {
                            eng.set_error(-1, 0);
                            return Ok(Au3Value::String(String::new()));
                        }
                    }
                }
            }
            eng.set_error(-1, 0);
            Ok(Au3Value::String(String::new()))
        }
        "tcpclosesocket" => {
            need_args("TCPCloseSocket", args, 1, 1, line)?;
            #[cfg(feature = "std")]
            {
                let sid = args[0].to_i64() as i32;
                let ok = eng.tcp_streams.remove(&sid).is_some()
                    || eng.tcp_listeners.remove(&sid).is_some();
                Ok(Au3Value::Bool(ok))
            }
            #[cfg(not(feature = "std"))]
            Ok(Au3Value::Bool(false))
        }
        "udpbind" | "udpopen" => {
            need_args(lower, args, 2, 3, line)?;
            if !eng.net_started {
                if lower == "udpopen" {
                    // Measured on AutoIt 3.3.18.0: UDPOpen without UDPStartup returns
                    // 4-element [-1, "", "", ""] with @error = 10093.
                    eng.set_error(10093, 0);
                    return Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                        Au3Value::Int64(-1),
                        Au3Value::String(String::new()),
                        Au3Value::String(String::new()),
                        Au3Value::String(String::new()),
                    ]))));
                }
                // Measured on AutoIt 3.3.18.0: UDPBind without UDPStartup returns -1 with @error = 0.
                return Ok(Au3Value::Int32(-1));
            }
            #[cfg(feature = "std")]
            {
                let ip = args[0].to_au3_string();
                let port = args[1].to_i64() as u16;
                let bind_addr = if lower == "udpbind" {
                    format!("{ip}:{port}")
                } else {
                    "0.0.0.0:0".to_string()
                };
                if let Ok(sock) = std::net::UdpSocket::bind(&bind_addr) {
                    let _ = sock.set_nonblocking(true);
                    if lower == "udpopen" {
                        let _ = sock.connect((ip.as_str(), port));
                    }
                    let id = eng.alloc_udp_socket(sock);
                    // Measured on AutoIt 3.3.18.0: [45454545, socket_id, ip, port_string].
                    return Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                        Au3Value::Int32(45_454_545),
                        Au3Value::Int32(id),
                        Au3Value::String(ip),
                        Au3Value::String(port.to_string()),
                    ]))));
                }
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(-1))
        }
        "udpsend" => {
            need_args("UDPSend", args, 2, 2, line)?;
            #[cfg(feature = "std")]
            {
                let id = udp_socket_id(&args[0]);
                let data: Vec<u8> = match &args[1] {
                    Au3Value::Binary(b) => b.clone(),
                    other => other.to_au3_string().into_bytes(),
                };
                if let Some(sock) = eng.udp_sockets.get(&id)
                    && let Ok(n) = sock.send(&data)
                {
                    return Ok(Au3Value::Int32(n as i32));
                }
            }
            eng.set_error(-3, 0);
            Ok(Au3Value::Int32(0))
        }
        "udprecv" => {
            need_args("UDPRecv", args, 2, 3, line)?;
            #[cfg(feature = "std")]
            {
                let id = udp_socket_id(&args[0]);
                let maxlen = args[1].to_i64().clamp(1, 65536) as usize;
                let flag = args.get(2).map(|v| v.to_i64()).unwrap_or(0);
                if let Some(sock) = eng.udp_sockets.get(&id) {
                    let mut buf = vec![0u8; maxlen];
                    match sock.recv_from(&mut buf) {
                        Ok((n, _src)) => {
                            buf.truncate(n);
                            return Ok(if (flag & 1) != 0 {
                                Au3Value::Binary(buf)
                            } else {
                                Au3Value::String(String::from_utf8_lossy(&buf).into_owned())
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            return Ok(Au3Value::String(String::new()));
                        }
                        Err(_) => {
                            eng.set_error(1, 0);
                            return Ok(Au3Value::String(String::new()));
                        }
                    }
                }
            }
            eng.set_error(-3, 0);
            Ok(Au3Value::String(String::new()))
        }
        "udpclosesocket" => {
            need_args("UDPCloseSocket", args, 1, 1, line)?;
            #[cfg(feature = "std")]
            {
                let id = udp_socket_id(&args[0]);
                let ok = eng.udp_sockets.remove(&id).is_some();
                Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
            }
            #[cfg(not(feature = "std"))]
            Ok(Au3Value::Int32(0))
        }
        "inetget" => {
            need_args("InetGet", args, 2, 4, line)?;
            let url = args[0].to_au3_string();
            let dst = args[1].to_au3_string();
            match eng.rt.au3_desktop().download(&url, &dst) {
                Ok(_) => {
                    let sz = eng.rt.au3_desktop().the_size_of_a_file(&dst).unwrap_or(0);
                    Ok(Au3Value::from_i64(sz))
                }
                Err(_) => {
                    eng.set_error(1, 0);
                    Ok(Au3Value::Int32(0))
                }
            }
        }
        "inetread" => {
            need_args("InetRead", args, 1, 2, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::Binary(Vec::new()))
        }
        "inetgetinfo" => {
            need_args("InetGetInfo", args, 0, 2, line)?;
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                Au3Value::Int32(0),
                Au3Value::Int32(0),
                Au3Value::Bool(true),
                Au3Value::Bool(true),
                Au3Value::Int32(0),
                Au3Value::Int32(0),
            ]))))
        }
        "inetgetsize" => {
            need_args("InetGetSize", args, 1, 2, line)?;
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "inetclose" | "httpsetproxy" | "httpsetuseragent" | "ftpsetproxy" => {
            Ok(Au3Value::Int32(1))
        }
        "ping" => {
            need_args("Ping", args, 1, 2, line)?;
            let host = args[0].to_au3_string();
            if host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" {
                Ok(Au3Value::Int32(1))
            } else {
                eng.set_error(1, 0);
                Ok(Au3Value::Int32(0))
            }
        }

        _ => Err(err(format!("Unimplemented AutoIt FFI/Net built-in: {lower}"), line)),
    }
}

#[cfg(feature = "std")]
fn udp_socket_id(val: &Au3Value) -> i32 {
    match val {
        Au3Value::Array(a) => {
            if a.data.len() >= 2 && a.data[0].to_i64() == 45_454_545 {
                a.data[1].to_i64() as i32
            } else {
                a.data.first().map(|v| v.to_i64() as i32).unwrap_or(-1)
            }
        }
        other => other.to_i64() as i32,
    }
}
