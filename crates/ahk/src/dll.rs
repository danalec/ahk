//! The marshalling of a call into a library of the machine.
//!
//! The `DllCall` of v2 is a call into a library: the library and the
//! function are written in one string, the type of every argument goes
//! between them, and the type of the answer goes at the end. What is
//! here is the marshalling of the values: it is pure, so it belongs to
//! this crate. The call itself is I/O, and it belongs to the desktop.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// The type of a value that goes into a native call, or that comes out
/// of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeType {
    /// A signed integer of four bytes.
    Int,
    /// A signed integer of eight bytes.
    Int64,
    /// A signed integer of two bytes.
    Short,
    /// A signed integer of one byte.
    Char,
    /// An unsigned integer of one byte.
    UChar,
    /// An unsigned integer of two bytes.
    UShort,
    /// An unsigned integer of four bytes.
    UInt,
    /// An unsigned integer of eight bytes.
    UInt64,
    /// The status of the machine, of four bytes, signed.
    ///
    /// The status of the COM of Windows is a signed number of four bytes,
    /// and a status that is negative is the failure of the call that
    /// answers it.
    HResult,
    /// A float of four bytes.
    Float,
    /// A float of eight bytes.
    Double,
    /// A pointer.
    Ptr,
    /// A pointer that is not signed.
    UPtr,
    /// A string, of two bytes a character.
    Str,
    /// A string, of two bytes a character.
    WStr,
    /// A string, of one byte a character.
    AStr,
    /// The text of the COM of Windows, of two bytes a character.
    ///
    /// The text of the COM is a text of two bytes a character, like the
    /// strings of the v2. The name of it is read on every machine: the
    /// call is refused where the type means nothing.
    BStr,
    /// A by-value struct return larger than a single 64-bit register
    /// (carrying its byte size for System V `RAX:RDX` / `sret` marshaling).
    Struct(usize),
}

impl NativeType {
    /// The width of the value, in bytes.
    ///
    /// A text is a pointer when it goes into the call, and the width of
    /// its characters when it comes out of it.
    pub fn width(&self) -> usize {
        match self {
            NativeType::Char | NativeType::UChar => 1,
            NativeType::Short | NativeType::UShort => 2,
            NativeType::Int | NativeType::UInt | NativeType::Float | NativeType::HResult => 4,
            NativeType::Struct(size) => *size,
            NativeType::Int64
            | NativeType::UInt64
            | NativeType::Double
            | NativeType::Ptr
            | NativeType::UPtr
            | NativeType::Str
            | NativeType::WStr
            | NativeType::AStr
            | NativeType::BStr => 8,
        }
    }

    /// Whether the value is a float.
    pub fn is_float(&self) -> bool {
        matches!(self, NativeType::Float | NativeType::Double)
    }

    /// Whether the value is a text.
    pub fn is_text(&self) -> bool {
        matches!(
            self,
            NativeType::Str | NativeType::WStr | NativeType::AStr | NativeType::BStr
        )
    }

    /// Whether the value is a whole number.
    pub fn is_integer(&self) -> bool {
        matches!(
            self,
            NativeType::Int
                | NativeType::Int64
                | NativeType::Short
                | NativeType::Char
                | NativeType::UChar
                | NativeType::UShort
                | NativeType::UInt
                | NativeType::UInt64
                | NativeType::HResult
                | NativeType::Ptr
                | NativeType::UPtr
        )
    }

    /// Whether the value is a whole number that does not go negative.
    pub fn is_unsigned(&self) -> bool {
        matches!(
            self,
            NativeType::UChar
                | NativeType::UShort
                | NativeType::UInt
                | NativeType::UInt64
                | NativeType::UPtr
        )
    }

    /// The width of a character of the text, in bytes.
    pub fn character_width(&self) -> usize {
        match self {
            // The text of one byte a character is the `AStr` of the v2.
            NativeType::AStr => 1,
            // The other texts are of two bytes a character: the strings of
            // the v2, and the text of the COM of Windows.
            NativeType::Str | NativeType::WStr | NativeType::BStr => 2,
            // A number has no character: the width of a character is what
            // the caller asks for, and only a text is asked for.
            _ => 2,
        }
    }

    /// The bits of a whole number, in the register of the machine.
    ///
    /// The register of the machine of x64 is of sixty-four bits, and the
    /// callee reads the bits its own prototype asks for: a number of
    /// thirty-two bits is read from the low bytes of the register. So the
    /// value goes out whole, and a pointer that does not fit in the type of
    /// the argument survives.
    ///
    /// The status of the machine is a signed number of four bytes, and the
    /// bits that go out are the low four bytes of the register.
    pub fn integer_bits(&self, number: i64) -> u64 {
        if number >= 0 {
            return number as u64;
        }
        match self.width() {
            1 => number as u8 as u64,
            2 => number as u16 as u64,
            4 => number as u32 as u64,
            _ => number as u64,
        }
    }

    /// The answer of a function that answers a whole number.
    ///
    /// The machine only defines the low bytes of the register for a narrow
    /// answer: the rest of it is whatever the callee left there, and the
    /// type says how to read it.
    ///
    /// The status of the machine is a signed number of four bytes: the
    /// answer of it is the sign of the low four bytes of the register.
    pub fn integer_answer(&self, bits: u64) -> i64 {
        match self {
            NativeType::Char => bits as u8 as i8 as i64,
            NativeType::UChar => bits as u8 as i64,
            NativeType::Short => bits as u16 as i16 as i64,
            NativeType::UShort => bits as u16 as i64,
            NativeType::Int => bits as u32 as i32 as i64,
            NativeType::UInt => bits as u32 as i64,
            NativeType::HResult => bits as u32 as i32 as i64,
            _ => bits as i64,
        }
    }
}

/// The convention of a native call.
///
/// The convention of the platform is the one of x64, and the two are the
/// same there: a call of thirty-two bits is the only one where they
/// differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Convention {
    /// The convention of the platform.
    Standard,
    /// The convention of C.
    Cdecl,
}

/// The value of an argument of a native call.
#[derive(Debug, Clone, PartialEq)]
pub enum NativeValue {
    /// A whole number, or a pointer.
    Integer(i64),
    /// A float.
    Float(f64),
    /// The bytes of a text, or of a block the callee may write into.
    Bytes(Vec<u8>),
}

/// One argument of a native call.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeArg {
    /// The type of the value.
    pub kind: NativeType,
    /// Whether the argument is the address of the value.
    ///
    /// v2 writes it with a star at the end of the type, and the value of
    /// the variable comes back from the call. The desktop owns the
    /// memory of that address, and it puts the bytes the callee left
    /// there into `value`, so that the language can read them back into
    /// the variable of the script.
    pub address: bool,
    /// The value that goes.
    ///
    /// An argument that is the address of a value holds the value
    /// itself, not the address: the address is the desktop's business.
    pub value: NativeValue,
}

/// A call into a library of the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeCall {
    /// The library: a name, or the path of a file.
    pub library: String,
    /// The name of the function.
    pub function: String,
    /// The convention of the call.
    pub convention: Convention,
    /// The type of the answer.
    pub returns: NativeType,
    /// The arguments, in the order they are given.
    ///
    /// The desktop may write into them: the argument that is the
    /// address of a variable comes back with the bytes the callee left
    /// in the memory of that address.
    pub arguments: Vec<NativeArg>,
}

/// The answer of a native call.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeResult {
    /// The type of the answer.
    pub kind: NativeType,
    /// The answer: a whole number, a float, or the bytes of a text.
    ///
    /// The bytes of a text are the bytes of the memory of the callee,
    /// in the encoding the type asks for: the language reads them.
    pub value: NativeValue,
}

/// The kind of a failure of a native call.
///
/// The kind says what failed: the call itself, the library, or the function
/// in the library. The reason of the failure is the one of the machine, and
/// the v1 turns the kind into the code that it writes in the `ErrorLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeFailureKind {
    /// The call itself is not valid: the target, the type of an argument or
    /// the type of the answer.
    Invalid,
    /// The library is not there.
    NoLibrary,
    /// The function is not in the library.
    NoFunction,
}

/// The failure of a native call.
///
/// The reason is the one of the machine, in the words of the v2: "Failed to
/// load DLL." and "Call to nonexistent function.".
#[derive(Debug, Clone, PartialEq)]
pub struct NativeFailure {
    /// The kind of the failure.
    pub kind: NativeFailureKind,
    /// The reason of the failure.
    pub reason: String,
    /// The code of the exception of the machine, when the call faulted.
    ///
    /// The v2 answers "An exception was thrown." and the code of the
    /// exception goes in the `Extra` of the failure. Measured on the binary
    /// of v2.0.33: the code of an access violation is `0xc0000005`.
    pub code: Option<u32>,
}

impl NativeFailure {
    /// The failure of a call that is not valid.
    pub fn invalid(reason: &str) -> Self {
        NativeFailure {
            kind: NativeFailureKind::Invalid,
            reason: reason.to_string(),
            code: None,
        }
    }

    /// The failure of a library that is not there.
    pub fn no_library(reason: &str) -> Self {
        NativeFailure {
            kind: NativeFailureKind::NoLibrary,
            reason: reason.to_string(),
            code: None,
        }
    }

    /// The failure of a function that is not in the library.
    pub fn no_function(reason: &str) -> Self {
        NativeFailure {
            kind: NativeFailureKind::NoFunction,
            reason: reason.to_string(),
            code: None,
        }
    }

    /// The failure of a call that faulted.
    ///
    /// The v2 catches the exception of the machine and turns it into a
    /// failure the script can take: "An exception was thrown.", with the
    /// code of the exception in the `Extra` of it.
    pub fn faulted(code: u32) -> Self {
        NativeFailure {
            kind: NativeFailureKind::Invalid,
            reason: "An exception was thrown.".to_string(),
            code: Some(code),
        }
    }
}

/// The type of an argument, read out of the string the script writes.
///
/// v2 writes the name of the type, with a `U` in front of the whole
/// ones and a `*` or a `P` at the end for the address of the value.
/// `None` means the string is not a type.
pub fn parse_type(text: &str) -> Option<(NativeType, bool)> {
    let trimmed = text.trim();
    let (body, address) = match trimmed
        .strip_suffix('*')
        .or_else(|| trimmed.strip_suffix('P'))
        .or_else(|| trimmed.strip_suffix('p'))
    {
        Some(body) => (body.trim(), true),
        None => (trimmed, false),
    };
    let kind = match body.to_ascii_lowercase().as_str() {
        "int" => NativeType::Int,
        "int64" => NativeType::Int64,
        "short" => NativeType::Short,
        "char" => NativeType::Char,
        "uchar" => NativeType::UChar,
        "ushort" => NativeType::UShort,
        "uint" => NativeType::UInt,
        "uint64" => NativeType::UInt64,
        "hresult" => NativeType::HResult,
        "float" => NativeType::Float,
        "double" => NativeType::Double,
        "ptr" => NativeType::Ptr,
        "uptr" => NativeType::UPtr,
        "str" => NativeType::Str,
        "wstr" => NativeType::WStr,
        "astr" => NativeType::AStr,
        "bstr" => NativeType::BStr,
        _ => return None,
    };
    Some((kind, address))
}

/// Whether a return type the script wrote is the v2.1 `void`.
///
/// The v2.1 accepts `Void` as the type of the answer of a native call
/// (`source/lib/DllCall.cpp` of the reference tree turns the name into
/// `DLL_ARG_VOID`, whose answer is blank-unset). This tree has no `Void`
/// in `NativeType`: the enum is read by both desktops and by every arm
/// that encodes or decodes a value, so a new variant would ask all of
/// them what a type with no value means. Instead, the caller asks for an
/// integer answer and throws it away, which is what the reference does
/// with the undefined answer of a function that returns nothing. Only
/// the return type accepts the spelling: a parameter of type `Void` is
/// still refused.
pub fn the_return_is_void(text: &str, carried: bool) -> bool {
    carried && text.trim().eq_ignore_ascii_case("void")
}

/// The library and the function, read out of the string the script
/// writes.
///
/// v2 writes them in one string: `kernel32\GetLastError`. A path with
/// a drive letter has its backslashes in it: the name of the function is
/// behind the last one. A string without a backslash is a function of
/// the program itself, and the library is empty.
pub fn split_target(text: &str) -> (String, String) {
    let trimmed = text.trim();
    match trimmed.rsplit_once('\\') {
        Some((library, function)) => (library.to_string(), function.trim().to_string()),
        None => (String::new(), trimmed.to_string()),
    }
}

/// The bytes of a text, in the encoding its type asks for.
///
/// The strings of v2 are of two bytes a character, and the tree keeps
/// them as UTF-8: the conversion happens here, on the way out. The
/// `AStr` of v2 is the codepage of Windows, and here it is the encoding
/// of the tree.
pub fn encode(text: &str, kind: NativeType) -> Vec<u8> {
    match kind {
        // The text of one byte a character is the `AStr` of the v2, and
        // the codepage of Windows is the encoding of the tree.
        NativeType::AStr => {
            let mut bytes = text.as_bytes().to_vec();
            bytes.push(0);
            bytes
        }
        // The texts of the v2 are of two bytes a character, and the text of
        // the COM of Windows is one of them. A number is not a text, and
        // the tree asks for the bytes of a text only: the bytes of a
        // number are the ones of `encode_number`.
        NativeType::Str
        | NativeType::WStr
        | NativeType::BStr
        | NativeType::Int
        | NativeType::Int64
        | NativeType::Short
        | NativeType::Char
        | NativeType::UChar
        | NativeType::UShort
        | NativeType::UInt
        | NativeType::UInt64
        | NativeType::HResult
        | NativeType::Float
        | NativeType::Double
        | NativeType::Ptr
        | NativeType::UPtr
        | NativeType::Struct(_) => the_wide_bytes(text),
    }
}

/// The bytes of a text of two bytes a character, with the nul at the end.
fn the_wide_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

/// The bytes of the buffer of a variable, with the room of its capacity.
///
/// The buffer of a variable holds the characters of its capacity and the
/// terminator of the text, and the room that the machine writes into is
/// that room and a little more: the text that does not fit in the capacity
/// is refused, and the room that is more keeps the machine from writing
/// over the memory of the tree.
///
/// The room that is more is the one that the memory of a variable of the
/// v1 keeps for itself (`the_block_of_the_variable` of the runtime).
pub fn the_room_of_a_buffer(units: usize, kind: NativeType, bytes: Vec<u8>) -> Vec<u8> {
    let width = kind.character_width();
    // The characters of the buffer, the terminator of the text, and the
    // room that the tree keeps for itself.
    let wanted = units * width + 64;
    let mut bytes = bytes;
    if bytes.len() < wanted {
        bytes.resize(wanted, 0);
    }
    bytes
}

/// Whether a text is null-terminated inside the room that is given.
///
/// The buffer of a variable holds a number of characters and a terminator,
/// and the text that the machine writes into it must be terminated inside
/// that room: a text that is longer is not a text of the buffer.
///
/// Measured on the binary of AutoHotkey v2.0.33: the
/// `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0, "Str",
/// "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a script whose `Text1`
/// holds "ab" is refused with "String not null-terminated.".
pub fn the_text_is_null_terminated(bytes: &[u8], kind: NativeType, units: usize) -> bool {
    let width = kind.character_width();
    let limit = (units * width).min(bytes.len());
    let mut at = 0;
    while at + width <= limit {
        if bytes[at..at + width].iter().all(|byte| *byte == 0) {
            return true;
        }
        at += width;
    }
    false
}

/// The text of the bytes, in the encoding its type asks for.
///
/// The text of a native call ends at the first nul: the bytes that
/// come after it are not part of the text, and a buffer the callee
/// wrote into may hold anything after it.
pub fn decode(bytes: &[u8], kind: NativeType) -> String {
    match kind {
        // The text of one byte a character is the `AStr` of the v2.
        NativeType::AStr => {
            let end = bytes
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        }
        // The texts of the v2 are of two bytes a character, and the text of
        // the COM of Windows is one of them. A number is not a text, and
        // the tree reads the bytes of a text only.
        NativeType::Str
        | NativeType::WStr
        | NativeType::BStr
        | NativeType::Int
        | NativeType::Int64
        | NativeType::Short
        | NativeType::Char
        | NativeType::UChar
        | NativeType::UShort
        | NativeType::UInt
        | NativeType::UInt64
        | NativeType::HResult
        | NativeType::Float
        | NativeType::Double
        | NativeType::Ptr
        | NativeType::UPtr
        | NativeType::Struct(_) => {
            let mut units: Vec<u16> = Vec::new();
            let mut index = 0;
            while index + 1 < bytes.len() {
                let unit = u16::from_le_bytes([bytes[index], bytes[index + 1]]);
                if unit == 0 {
                    break;
                }
                units.push(unit);
                index += 2;
            }
            String::from_utf16_lossy(&units)
        }
    }
}

/// The bytes of a number, in the width its type asks for.
///
/// The numbers go out little-endian, the way the machines of x86 read
/// them.
pub fn encode_integer(whole: i64, kind: NativeType) -> Vec<u8> {
    let mut bytes = Vec::new();
    match kind.width() {
        1 => bytes.push(whole as u8),
        2 => bytes.extend_from_slice(&(whole as u16).to_le_bytes()),
        4 => bytes.extend_from_slice(&(whole as u32).to_le_bytes()),
        _ => bytes.extend_from_slice(&whole.to_le_bytes()),
    }
    bytes
}

pub fn encode_number(number: f64, kind: NativeType) -> Vec<u8> {
    let mut bytes = Vec::new();
    match kind {
        NativeType::Float => bytes.extend_from_slice(&(number as f32).to_le_bytes()),
        NativeType::Double => bytes.extend_from_slice(&number.to_le_bytes()),
        // The whole numbers go out in the width of their type: the status
        // of the machine is a signed number of four bytes, and the pointer
        // is a number of eight.
        NativeType::Int
        | NativeType::Int64
        | NativeType::Short
        | NativeType::Char
        | NativeType::UChar
        | NativeType::UShort
        | NativeType::UInt
        | NativeType::UInt64
        | NativeType::HResult
        | NativeType::Ptr
        | NativeType::UPtr
        | NativeType::Str
        | NativeType::WStr
        | NativeType::AStr
        | NativeType::BStr
        | NativeType::Struct(_) => return encode_integer(number as i64, kind),
    }
    bytes
}

/// The room of a value that the callee may write into.
///
/// An argument that is the address of a value is a place that the callee
/// writes into, and the callee may write eight bytes into it even when the
/// type of the argument asks for four: the place of a value is a whole
/// number of the machine, and eight bytes is the width of the widest whole
/// number of every machine the tree runs on -- the sixty-four bits of a PC
/// and the thirty-two of the XP alike.
///
/// WHY the room of eight and not the width of the type: a place of four
/// bytes that the callee writes eight bytes into is a place that is not
/// there, and the call faults.
///
/// The bytes that the callee left are the answer, and the type says how
/// many of them are the value.
pub fn the_room_of_an_output(number: f64, kind: NativeType) -> Vec<u8> {
    let mut bytes = encode_number(number, kind);
    if bytes.len() < 8 {
        bytes.resize(8, 0);
    }
    bytes
}

/// Exact integer version of `the_room_of_an_output` preserving full 64-bit precision.
pub fn the_room_of_an_int_output(number: i64, kind: NativeType) -> Vec<u8> {
    let mut bytes = encode_integer(number, kind);
    if bytes.len() < 8 {
        bytes.resize(8, 0);
    }
    bytes
}

/// Read an integer out of little-endian output bytes with exact 64-bit precision.
pub fn decode_integer(bytes: &[u8], kind: NativeType) -> i64 {
    let width = kind.width();
    if width == 0 {
        return 0;
    }
    let count = width.min(8);
    if bytes.len() < count {
        let mut padded = [0u8; 8];
        let copy = bytes.len().min(8);
        padded[..copy].copy_from_slice(&bytes[..copy]);
        let mut whole = 0i64;
        for byte in padded[..count].iter().rev() {
            whole = (whole << 8) | *byte as i64;
        }
        let bits = count * 8;
        if bits < 64 && !kind.is_unsigned() {
            let sign = 1i64 << (bits - 1);
            if whole & sign != 0 {
                whole -= sign << 1;
            }
        }
        return whole;
    }
    let mut whole = 0i64;
    for byte in bytes.iter().take(count).rev() {
        whole = (whole << 8) | *byte as i64;
    }
    let bits = count * 8;
    if bits < 64 && !kind.is_unsigned() {
        let sign = 1i64 << (bits - 1);
        if whole & sign != 0 {
            whole -= sign << 1;
        }
    }
    whole
}

/// The number of the bytes, read in the width its type asks for.
pub fn decode_number(bytes: &[u8], kind: NativeType) -> f64 {
    match kind {
        NativeType::Float => {
            if bytes.len() < 4 {
                return 0.0;
            }
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        }
        NativeType::Double => {
            if bytes.len() < 8 {
                return 0.0;
            }
            let mut whole = [0u8; 8];
            whole.copy_from_slice(&bytes[..8]);
            f64::from_le_bytes(whole)
        }
        NativeType::Int
        | NativeType::Int64
        | NativeType::Short
        | NativeType::Char
        | NativeType::UChar
        | NativeType::UShort
        | NativeType::UInt
        | NativeType::UInt64
        | NativeType::HResult
        | NativeType::Ptr
        | NativeType::UPtr
        | NativeType::Str
        | NativeType::WStr
        | NativeType::AStr
        | NativeType::BStr
        | NativeType::Struct(_) => decode_integer(bytes, kind) as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of the types that carry one.
    const WHOLE: [NativeType; 9] = [
        NativeType::Int,
        NativeType::Int64,
        NativeType::Short,
        NativeType::Char,
        NativeType::UInt,
        NativeType::UInt64,
        NativeType::UShort,
        NativeType::UChar,
        NativeType::HResult,
    ];

    /// A number goes out and comes back.
    #[test]
    fn a_number_goes_out_and_comes_back() {
        for kind in WHOLE {
            let bytes = encode_number(42.0, kind);
            assert_eq!(bytes.len(), kind.width(), "{kind:?}");
            assert_eq!(decode_number(&bytes, kind), 42.0, "{kind:?}");
        }
    }

    /// A number that does not fit in the width is cut to it.
    #[test]
    fn a_negative_number_comes_back_negative() {
        let bytes = encode_number(-1.0, NativeType::Int);
        assert_eq!(decode_number(&bytes, NativeType::Int), -1.0);
        let bytes = encode_number(-1.0, NativeType::Int64);
        assert_eq!(decode_number(&bytes, NativeType::Int64), -1.0);
    }

    /// A whole number that does not go negative stays where it is.
    #[test]
    fn an_unsigned_number_stays_positive() {
        let bytes = encode_number(-1.0, NativeType::UInt);
        assert_eq!(decode_number(&bytes, NativeType::UInt), 4294967295.0);
        let bytes = encode_number(-1.0, NativeType::UChar);
        assert_eq!(decode_number(&bytes, NativeType::UChar), 255.0);
    }

    /// A float of four bytes and a float of eight.
    #[test]
    fn a_float_goes_out_and_comes_back() {
        let bytes = encode_number(1.5, NativeType::Float);
        assert_eq!(bytes.len(), 4);
        assert_eq!(decode_number(&bytes, NativeType::Float), 1.5);
        let bytes = encode_number(1.5, NativeType::Double);
        assert_eq!(bytes.len(), 8);
        assert_eq!(decode_number(&bytes, NativeType::Double), 1.5);
    }

    /// The bytes of a text are the ones of its encoding.
    #[test]
    fn a_text_goes_out_and_comes_back() {
        let bytes = encode("hello", NativeType::Str);
        assert_eq!(bytes.len(), 12);
        assert_eq!(decode(&bytes, NativeType::Str), "hello");
        let bytes = encode("hello", NativeType::AStr);
        assert_eq!(bytes.len(), 6);
        assert_eq!(decode(&bytes, NativeType::AStr), "hello");
    }

    /// The text ends at the first nul.
    #[test]
    fn a_text_ends_at_the_first_nul() {
        let bytes = encode("hello", NativeType::AStr);
        let mut longer = bytes.clone();
        longer.extend_from_slice(b"world");
        assert_eq!(decode(&longer, NativeType::AStr), "hello");
    }

    /// The place of a value that the callee may write into has the room of
    /// the machine, and not only the width of its type.
    ///
    /// The callee writes eight bytes into the place of a value of
    /// thirty-two bits, and a place of four bytes that it writes eight bytes
    /// into is a place that is not there: the call faults.
    #[test]
    fn the_place_of_a_value_has_the_room_of_the_machine() {
        assert_eq!(the_room_of_an_output(0.0, NativeType::UInt).len(), 8);
        assert_eq!(the_room_of_an_output(0.0, NativeType::Int).len(), 8);
        assert_eq!(the_room_of_an_output(0.0, NativeType::Short).len(), 8);
        // The value of the type is in the low bytes of the room.
        let room = the_room_of_an_output(7.0, NativeType::UInt);
        assert_eq!(room[0], 7);
        assert_eq!(room[1..], [0, 0, 0, 0, 0, 0, 0]);
        // A type that is already of the room of the machine keeps it.
        assert_eq!(the_room_of_an_output(7.0, NativeType::Int64).len(), 8);
        assert_eq!(the_room_of_an_output(7.0, NativeType::UPtr).len(), 8);
        // A float is of four bytes, and the place of it is of the room of
        // the machine: the callee may write eight bytes into it.
        let room = the_room_of_an_output(1.5, NativeType::Float);
        assert_eq!(room.len(), 8);
        assert_eq!(&room[..4], &1.5f32.to_le_bytes());
        assert_eq!(room[4..], [0, 0, 0, 0]);
    }

    /// The type of an argument, and whether it is the address of one.
    #[test]
    fn a_type_is_read_out_of_its_string() {
        assert_eq!(parse_type("Int"), Some((NativeType::Int, false)));
        assert_eq!(parse_type("Int64*"), Some((NativeType::Int64, true)));
        assert_eq!(parse_type("Int64P"), Some((NativeType::Int64, true)));
        assert_eq!(parse_type("UInt"), Some((NativeType::UInt, false)));
        assert_eq!(parse_type("UPtr"), Some((NativeType::UPtr, false)));
        assert_eq!(parse_type("nope"), None);
        assert_eq!(parse_type("Bool"), None);
        assert_eq!(parse_type("Byte"), None);
    }

    /// Only the v2.1 reads `Void`, and only as a return type.
    #[test]
    fn the_void_of_the_v2_1_is_a_return_type_of_its_own() {
        assert!(the_return_is_void("Void", true));
        assert!(the_return_is_void(" void ", true));
        assert!(!the_return_is_void("Void", false));
        assert!(!the_return_is_void("Int", true));
        assert_eq!(parse_type("Void"), None);
    }

    /// The status of the machine is a type of the call.
    ///
    /// It is a signed number of four bytes, and the name of it is read the
    /// way the other names are read: in any spelling, and with the mark of
    /// the address at the end.
    #[test]
    fn a_hresult_is_a_type() {
        assert_eq!(parse_type("HResult"), Some((NativeType::HResult, false)));
        assert_eq!(parse_type("hresult"), Some((NativeType::HResult, false)));
        assert_eq!(parse_type("HRESULT"), Some((NativeType::HResult, false)));
        assert_eq!(parse_type("HResult*"), Some((NativeType::HResult, true)));
        assert_eq!(parse_type("HResultP"), Some((NativeType::HResult, true)));
        let kind = NativeType::HResult;
        assert_eq!(kind.width(), 4);
        assert!(kind.is_integer());
        assert!(!kind.is_text());
        assert!(!kind.is_float());
        assert!(!kind.is_unsigned());
        // The status goes out in four bytes, and it comes back with the
        // sign of the low four bytes of the register.
        let bytes = encode_number(-5.0, kind);
        assert_eq!(bytes.len(), 4);
        assert_eq!(decode_number(&bytes, kind), -5.0);
        assert_eq!(kind.integer_bits(-5), 0xFFFF_FFFB);
        assert_eq!(kind.integer_answer(-5i64 as u64), -5);
    }

    /// The text of the COM of Windows is a type of the call.
    ///
    /// It is a text of two bytes a character, and the name of it is read
    /// on every machine: the call is refused where the type means
    /// nothing, and the parse is the same everywhere.
    #[test]
    fn a_bstr_is_a_type() {
        assert_eq!(parse_type("BStr"), Some((NativeType::BStr, false)));
        assert_eq!(parse_type("bstr"), Some((NativeType::BStr, false)));
        assert_eq!(parse_type("BStr*"), Some((NativeType::BStr, true)));
        assert_eq!(parse_type("BStrP"), Some((NativeType::BStr, true)));
        let kind = NativeType::BStr;
        assert_eq!(kind.width(), 8);
        assert!(kind.is_text());
        assert!(!kind.is_integer());
        assert!(!kind.is_float());
        assert_eq!(kind.character_width(), 2);
        // The text goes out as UTF-16 with the nul at the end, and it comes
        // back as it went.
        let bytes = encode("hello", kind);
        assert_eq!(bytes.len(), 12);
        assert_eq!(
            &bytes[..12],
            &[b'h', 0, b'e', 0, b'l', 0, b'l', 0, b'o', 0, 0, 0]
        );
        assert_eq!(decode(&bytes, kind), "hello");
    }

    /// The library and the function, out of the string of the script.
    #[test]
    fn the_target_is_read_out_of_its_string() {
        assert_eq!(
            split_target("kernel32\\GetLastError"),
            ("kernel32".into(), "GetLastError".into())
        );
        assert_eq!(
            split_target("GetLastError"),
            ("".into(), "GetLastError".into())
        );
        assert_eq!(
            split_target("C:\\dir\\file.dll\\Func"),
            ("C:\\dir\\file.dll".into(), "Func".into())
        );
    }
}
