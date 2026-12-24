//! AutoIt v3.3.18.0 runtime value model, multi-dimensional arrays, maps, structs, and coercion.
//!
//! Every coercion, truthiness, `VarGetType`, and comparison rule below is measured
//! against official `AutoIt3_x64.exe` 3.3.18.0 via `ahk-mcp`.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::cmp::Ordering;

/// Rectangular multi-dimensional AutoIt array (1D..64D, 0-based, copy-on-value).
#[derive(Debug, Clone, PartialEq)]
pub struct Au3Array {
    pub dims: Vec<usize>,
    pub data: Vec<Au3Value>,
}

impl Au3Array {
    pub fn new(dims: Vec<usize>) -> Result<Self, String> {
        if dims.is_empty() || dims.len() > 64 {
            return Err("Array dimensions must be between 1 and 64.".to_string());
        }
        let mut total: usize = 1;
        for &d in &dims {
            total = total
                .checked_mul(d)
                .ok_or_else(|| "Array size overflow.".to_string())?;
            if total > 16_777_216 {
                return Err("Array maximum size exceeded.".to_string());
            }
        }
        Ok(Self {
            dims,
            data: vec![Au3Value::String(String::new()); total],
        })
    }

    pub fn from_1d(data: Vec<Au3Value>) -> Self {
        let len = data.len();
        Self {
            dims: vec![len],
            data,
        }
    }

    pub fn from_2d(rows: usize, cols: usize, data: Vec<Au3Value>) -> Self {
        debug_assert_eq!(rows * cols, data.len());
        Self {
            dims: vec![rows, cols],
            data,
        }
    }

    pub fn flat_index(&self, indices: &[isize]) -> Result<usize, String> {
        if indices.len() != self.dims.len() {
            return Err(format!(
                "Array variable has incorrect number of subscripts or subscript dimension range exceeded (expected {}, got {}).",
                self.dims.len(),
                indices.len()
            ));
        }
        let mut flat = 0usize;
        for (&idx, &dim) in indices.iter().zip(self.dims.iter()) {
            if idx < 0 || (idx as usize) >= dim {
                return Err(format!(
                    "Array variable has incorrect number of subscripts or subscript dimension range exceeded (index {idx}, bound {dim})."
                ));
            }
            flat = flat * dim + (idx as usize);
        }
        Ok(flat)
    }

    pub fn get(&self, indices: &[isize]) -> Result<&Au3Value, String> {
        let idx = self.flat_index(indices)?;
        Ok(&self.data[idx])
    }

    pub fn get_mut(&mut self, indices: &[isize]) -> Result<&mut Au3Value, String> {
        let idx = self.flat_index(indices)?;
        Ok(&mut self.data[idx])
    }

    /// Resize array preserving elements within the intersection of old and new dimensions.
    pub fn redim(&mut self, new_dims: Vec<usize>) -> Result<(), String> {
        if new_dims.len() != self.dims.len() {
            return Err("ReDim cannot change the number of dimensions of an array.".to_string());
        }
        let mut next = Self::new(new_dims.clone())?;
        if !self.data.is_empty() && !next.data.is_empty() {
            let mut coords = vec![0usize; self.dims.len()];
            copy_intersection(self, &mut next, 0, &mut coords);
        }
        *self = next;
        Ok(())
    }
}

fn copy_intersection(src: &Au3Array, dst: &mut Au3Array, axis: usize, coords: &mut [usize]) {
    let limit = src.dims[axis].min(dst.dims[axis]);
    if axis + 1 == src.dims.len() {
        for i in 0..limit {
            coords[axis] = i;
            let mut s_flat = 0usize;
            let mut d_flat = 0usize;
            for (a, &c) in coords.iter().enumerate() {
                s_flat = s_flat * src.dims[a] + c;
                d_flat = d_flat * dst.dims[a] + c;
            }
            dst.data[d_flat] = src.data[s_flat].clone();
        }
    } else {
        for i in 0..limit {
            coords[axis] = i;
            copy_intersection(src, dst, axis + 1, coords);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Au3MapKey {
    Int(i64),
    Str(String),
}

/// Ordered AutoIt Map (integer and case-sensitive string keys; copy-on-value).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Au3Map {
    pub entries: Vec<(Au3MapKey, Au3Value)>,
}

impl Au3Map {
    pub fn key_from_value(v: &Au3Value) -> Option<Au3MapKey> {
        match v {
            Au3Value::Int32(n) => Some(Au3MapKey::Int(i64::from(*n))),
            Au3Value::Int64(n) => Some(Au3MapKey::Int(*n)),
            Au3Value::String(s) => Some(Au3MapKey::Str(s.clone())),
            _ => None,
        }
    }

    pub fn get(&self, key: &Au3MapKey) -> Option<&Au3Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: &Au3MapKey) -> Option<&mut Au3Value> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    pub fn set(&mut self, key: Au3MapKey, val: Au3Value) {
        if let Some(slot) = self.get_mut(&key) {
            *slot = val;
        } else {
            self.entries.push((key, val));
        }
    }

    pub fn remove(&mut self, key: &Au3MapKey) -> bool {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == key) {
            self.entries.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn append(&mut self, val: Au3Value) -> i64 {
        let mut next: i64 = 0;
        for (k, _) in &self.entries {
            if let Au3MapKey::Int(n) = *k && n >= next {
                next = n.saturating_add(1);
            }
        }
        self.entries.push((Au3MapKey::Int(next), val));
        next
    }

    pub fn keys(&self) -> Vec<Au3Value> {
        self.entries
            .iter()
            .map(|(k, _)| match k {
                Au3MapKey::Int(n) => Au3Value::from_i64(*n),
                Au3MapKey::Str(s) => Au3Value::String(s.clone()),
            })
            .collect()
    }
}

/// Field layout metadata for an AutoIt `DllStructCreate` structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Au3StructField {
    pub name: Option<String>,
    pub kind: Au3FieldType,
    pub offset: usize,
    pub count: usize,
    pub elem_size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3FieldType {
    Byte,
    UByte,
    Bool,
    Char,
    WChar,
    Short,
    UShort,
    Int,
    UInt,
    Int64,
    UInt64,
    Float,
    Double,
    Ptr,
    HWnd,
}

impl Au3FieldType {
    pub fn size(self) -> usize {
        match self {
            Self::Byte | Self::UByte | Self::Char => 1,
            Self::WChar | Self::Short | Self::UShort => 2,
            Self::Bool | Self::Int | Self::UInt | Self::Float => 4,
            Self::Int64 | Self::UInt64 | Self::Double => 8,
            Self::Ptr | Self::HWnd => core::mem::size_of::<usize>(),
        }
    }
}

/// In-memory C struct created by `DllStructCreate`.
#[derive(Debug, Clone, PartialEq)]
pub struct Au3Struct {
    pub fields: Vec<Au3StructField>,
    pub bytes: Vec<u8>,
    /// Optional external pointer when `DllStructCreate($tag, $ptr)` wraps raw memory.
    pub external_ptr: Option<usize>,
}

/// Core AutoIt v3.3.18.0 dynamic value.
#[derive(Debug, Clone, PartialEq)]
pub enum Au3Value {
    Int32(i32),
    Int64(i64),
    Double(f64),
    String(String),
    Binary(Vec<u8>),
    Bool(bool),
    Default,
    Null,
    Ptr(usize),
    HWnd(usize),
    Array(Box<Au3Array>),
    Map(Box<Au3Map>),
    BuiltinFunc(&'static str),
    UserFunc(String),
    DllStruct(Rc<RefCell<Au3Struct>>),
    ComObj(i64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Au3Num {
    Int(i64),
    Float(f64),
}

impl Au3Num {
    pub fn as_f64(self) -> f64 {
        match self {
            Self::Int(n) => n as f64,
            Self::Float(f) => f,
        }
    }
}

impl Au3Value {
    pub fn from_i64(n: i64) -> Self {
        if n >= i64::from(i32::MIN) && n <= i64::from(i32::MAX) {
            Self::Int32(n as i32)
        } else {
            Self::Int64(n)
        }
    }

    pub fn from_num(n: Au3Num) -> Self {
        match n {
            Au3Num::Int(v) => Self::from_i64(v),
            Au3Num::Float(f) => Self::Double(f),
        }
    }

    /// Exact `VarGetType($v)` result measured on AutoIt 3.3.18.0.
    pub fn var_get_type(&self) -> &'static str {
        match self {
            Self::Int32(_) => "Int32",
            Self::Int64(_) => "Int64",
            Self::Double(_) => "Double",
            Self::String(_) => "String",
            Self::Binary(_) => "Binary",
            Self::Bool(_) => "Bool",
            Self::Default | Self::Null => "Keyword",
            Self::Ptr(_) | Self::HWnd(_) => "Ptr",
            Self::Array(_) => "Array",
            Self::Map(_) => "Map",
            Self::BuiltinFunc(_) => "Function",
            Self::UserFunc(_) => "UserFunction",
            Self::DllStruct(_) => "DLLStruct",
            Self::ComObj(_) => "Object",
        }
    }

    /// Exact AutoIt 3.3.18.0 truthiness (measured: `"0"` is true, `""` is false,
    /// `Binary("")` is false, `Binary("0")` is true, `Default`/`Null`/`Array`/`Map` are false).
    pub fn to_bool(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Int32(n) => *n != 0,
            Self::Int64(n) => *n != 0,
            Self::Double(f) => *f != 0.0,
            Self::String(s) => !s.is_empty(),
            Self::Binary(b) => !b.is_empty(),
            Self::Ptr(p) | Self::HWnd(p) => *p != 0,
            Self::Default | Self::Null | Self::Array(_) | Self::Map(_) => false,
            Self::BuiltinFunc(_) | Self::UserFunc(_) | Self::DllStruct(_) | Self::ComObj(_) => true,
        }
    }

    /// Exact AutoIt 3.3.18.0 string formatting (`String($v)` and `&` coercion).
    pub fn to_au3_string(&self) -> String {
        match self {
            Self::Int32(n) => n.to_string(),
            Self::Int64(n) => n.to_string(),
            Self::Double(f) => format_au3_float(*f),
            Self::String(s) => s.clone(),
            Self::Binary(b) => {
                let mut out = String::with_capacity(2 + b.len() * 2);
                out.push_str("0x");
                for &byte in b {
                    out.push_str(&format!("{byte:02X}"));
                }
                out
            }
            Self::Bool(true) => "True".to_string(),
            Self::Bool(false) => "False".to_string(),
            Self::Default => "Default".to_string(),
            Self::Null
            | Self::Array(_)
            | Self::Map(_)
            | Self::BuiltinFunc(_)
            | Self::UserFunc(_)
            | Self::DllStruct(_)
            | Self::ComObj(_) => String::new(),
            Self::Ptr(p) | Self::HWnd(p) => {
                if core::mem::size_of::<usize>() == 8 {
                    format!("0x{p:016X}")
                } else {
                    format!("0x{p:08X}")
                }
            }
        }
    }

    /// Numeric coercion following AutoIt 3.3.18.0 rules.
    pub fn to_num(&self) -> Au3Num {
        match self {
            Self::Int32(n) => Au3Num::Int(i64::from(*n)),
            Self::Int64(n) => Au3Num::Int(*n),
            Self::Double(f) => Au3Num::Float(*f),
            Self::Bool(b) => Au3Num::Int(if *b { 1 } else { 0 }),
            Self::Ptr(p) | Self::HWnd(p) => Au3Num::Int(*p as i64),
            Self::String(s) => parse_au3_number_prefix(s),
            Self::Binary(b) => {
                if b.is_empty() {
                    Au3Num::Int(0)
                } else if b.len() <= 4 {
                    let mut buf = [0u8; 4];
                    buf[..b.len()].copy_from_slice(b);
                    Au3Num::Int(i64::from(i32::from_le_bytes(buf)))
                } else {
                    let mut buf = [0u8; 8];
                    let take = b.len().min(8);
                    buf[..take].copy_from_slice(&b[..take]);
                    Au3Num::Int(i64::from_le_bytes(buf))
                }
            }
            Self::Default
            | Self::Null
            | Self::Array(_)
            | Self::Map(_)
            | Self::BuiltinFunc(_)
            | Self::UserFunc(_)
            | Self::DllStruct(_)
            | Self::ComObj(_) => Au3Num::Int(0),
        }
    }

    /// Arithmetic numeric coercion (`+`, `-`, `*`) measured on AutoIt 3.3.18.0:
    /// `Bool` promotes to `Double` (`True + 1 -> Double|2`, `False - 1 -> Double|-1`).
    pub fn to_arith_num(&self) -> Au3Num {
        match self {
            Self::Bool(b) => Au3Num::Float(if *b { 1.0 } else { 0.0 }),
            _ => self.to_num(),
        }
    }

    pub fn to_i64(&self) -> i64 {
        match self.to_num() {
            Au3Num::Int(n) => n,
            Au3Num::Float(f) => f as i64,
        }
    }

    pub fn to_f64(&self) -> f64 {
        self.to_num().as_f64()
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Int32(_) | Self::Int64(_) | Self::Double(_))
    }

    /// AutoIt `=` (case-insensitive string / numeric / bool comparison; measured on 3.3.18.0).
    pub fn eq_au3(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Default, Self::Default) | (Self::Null, Self::Null) => true,
            (Self::Default, _) | (_, Self::Default) | (Self::Null, _) | (_, Self::Null) => false,
            (Self::Bool(a), b) => *a == b.to_bool(),
            (a, Self::Bool(b)) => a.to_bool() == *b,
            (Self::String(a), Self::String(b)) => a.eq_ignore_ascii_case(b),
            (Self::Binary(a), Self::Binary(b)) => a == b,
            (Self::Ptr(a) | Self::HWnd(a), Self::Ptr(b) | Self::HWnd(b)) => a == b,
            (Self::BuiltinFunc(a), Self::BuiltinFunc(b)) => a.eq_ignore_ascii_case(b),
            (Self::UserFunc(a), Self::UserFunc(b)) => a.eq_ignore_ascii_case(b),
            (a, b) if a.is_numeric() || b.is_numeric() => {
                match (a.to_num(), b.to_num()) {
                    (Au3Num::Int(x), Au3Num::Int(y)) => x == y,
                    (x, y) => x.as_f64() == y.as_f64(),
                }
            }
            (a, b) => a.to_au3_string().eq_ignore_ascii_case(&b.to_au3_string()),
        }
    }

    /// AutoIt `==` (strict case-sensitive string comparison; measured on 3.3.18.0:
    /// `0 == ""` -> False, `"a" == "A"` -> False, `Null == Null` -> True, `Default == Default` -> True).
    pub fn eq_strict_au3(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) | (Self::Default, Self::Default) => true,
            (Self::Null, _) | (_, Self::Null) => false,
            (a, b) => a.to_au3_string() == b.to_au3_string(),
        }
    }

    /// Relational ordering (`<`, `>`, `<=`, `>=`).
    pub fn cmp_au3(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::String(a), Self::String(b)) => {
                // Case-insensitive lexicographical comparison (AutoIt standard).
                for (ca, cb) in a.chars().zip(b.chars()) {
                    let la = ca.to_ascii_lowercase();
                    let lb = cb.to_ascii_lowercase();
                    match la.cmp(&lb) {
                        Ordering::Equal => {}
                        ord => return ord,
                    }
                }
                a.len().cmp(&b.len())
            }
            (a, b) => match (a.to_num(), b.to_num()) {
                (Au3Num::Int(x), Au3Num::Int(y)) => x.cmp(&y),
                (x, y) => x.as_f64().partial_cmp(&y.as_f64()).unwrap_or(Ordering::Equal),
            },
        }
    }
}

/// Format an `f64` the way AutoIt 3.3.18.0 formats `Double` (`%.15g` style with `inf`/`-inf`/`-nan(ind)`).
pub fn format_au3_float(f: f64) -> String {
    if f.is_nan() {
        return "-nan(ind)".to_string();
    }
    if f.is_infinite() {
        return if f.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if f == 0.0 {
        return if f.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }
    // Check exact integer in safe f64 display range
    let abs = f.abs();
    if (1e-4..1e15).contains(&abs) && f == (f as i64 as f64) {
        return (f as i64).to_string();
    }
    // Match C `%.15g` (15 significant digits total, not 15 fractional digits).
    let sci = format!("{abs:.14e}");
    if let Some((mantissa, exp_str)) = sci.split_once('e')
        && let Ok(exp) = exp_str.parse::<i32>()
        && (-4..15).contains(&exp)
    {
        let mut digits = String::with_capacity(16);
        for b in mantissa.bytes() {
            if b.is_ascii_digit() {
                digits.push(b as char);
            }
        }
        let dec_pos = exp + 1;
        let mut out = String::with_capacity(20);
        if f.is_sign_negative() {
            out.push('-');
        }
        if dec_pos <= 0 {
            out.push_str("0.");
            for _ in 0..(-dec_pos) {
                out.push('0');
            }
            out.push_str(digits.trim_end_matches('0'));
        } else if (dec_pos as usize) >= digits.len() {
            out.push_str(&digits);
            for _ in digits.len()..(dec_pos as usize) {
                out.push('0');
            }
        } else {
            let (int_part, frac_part) = digits.split_at(dec_pos as usize);
            out.push_str(int_part);
            let frac_trimmed = frac_part.trim_end_matches('0');
            if !frac_trimmed.is_empty() {
                out.push('.');
                out.push_str(frac_trimmed);
            }
        }
        return out;
    }
    format!("{f}")
}

/// Parse leading numeric prefix from an AutoIt string (`"123abc" -> 123`, `"0xFF" -> 255`, `"" -> 0`).
pub fn parse_au3_number_prefix(s: &str) -> Au3Num {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return Au3Num::Int(0);
    }
    let bytes = trimmed.as_bytes();
    let mut pos = 0usize;
    let neg = if bytes[0] == b'-' {
        pos = 1;
        true
    } else if bytes[0] == b'+' {
        pos = 1;
        false
    } else {
        false
    };

    // Hex prefix `0x...`
    if pos + 2 <= bytes.len()
        && bytes[pos] == b'0'
        && matches!(bytes[pos + 1], b'x' | b'X')
    {
        let start = pos + 2;
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
            end += 1;
        }
        if end > start
            && let Ok(raw) = u64::from_str_radix(&trimmed[start..end], 16)
        {
            let v = if end - start <= 8 {
                i64::from((raw as u32) as i32)
            } else {
                raw as i64
            };
            return Au3Num::Int(if neg { v.wrapping_neg() } else { v });
        }
    }

    let num_start = pos;
    let mut has_digits = false;
    let mut is_float = false;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        has_digits = true;
        pos += 1;
    }
    if pos < bytes.len() && bytes[pos] == b'.' {
        is_float = true;
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            has_digits = true;
            pos += 1;
        }
    }
    if !has_digits {
        return Au3Num::Int(0);
    }
    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        let save = pos;
        pos += 1;
        if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
            pos += 1;
        }
        let exp_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos > exp_start {
            is_float = true;
        } else {
            pos = save;
        }
    }

    let slice = &trimmed[..pos];
    let _ = num_start;
    if is_float {
        Au3Num::Float(slice.parse::<f64>().unwrap_or(0.0))
    } else if let Ok(v) = slice.parse::<i64>() {
        Au3Num::Int(v)
    } else {
        Au3Num::Float(slice.parse::<f64>().unwrap_or(0.0))
    }
}
