//! The types of the table of the `Struct` of the AHK_H: the page
//! `StructTypes.htm` of the two forks.
//!
//! The page gives the names and no width: "Built-in data types for Struct
//! and sizeof functions." The widths here are the ones the headers of
//! Windows give to the names -- `BOOL` is an `int`, `HANDLE` is a pointer,
//! `LONG` is four bytes on every machine, `HALF_PTR` is half a pointer --
//! and the tree is Unicode, so `TCHAR` is two bytes. The page of the v1-H
//! and the page of the v2-H carry the same names, upper case; the names
//! are read without a case, the way the examples of the page write them
//! (`int x`, `UInt`, `BYTE *modBaseAddr`).
//!
//! **Not measured on a binary of the fork:** the release binaries do not
//! start on the host of this round. Two names are a choice of the tree,
//! and the pages leave them open: `SIGNED` and `UNSIGNED` are read as one
//! byte, the signed and the unsigned `char` of C.
//!
//! The widths are the ones of the table of the fork (`util.cpp:2984`),
//! which reads the name of the type and answers the slot it is in: the
//! first slot is one byte, the second two, the fourth four and the
//! eighth the width of the machine. `VOID` is in the eighth slot of a
//! machine of eight bytes and in the fourth of a machine of four, so it
//! is the width of the machine (`util.cpp:3006`); `USAGE` is in the
//! second slot (`util.cpp:2996`); and `bool` is not in the table at all:
//! the fork gives it one byte before it asks the table
//! (`script_object_bif.cpp:401`).

use crate::dll::NativeType;

/// What a name of the table stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A number of one of the types of a native call.
    Number(NativeType),
    /// A handle or a bare pointer, of the width of the machine, pointing
    /// at nothing the definition names. The flag says whether the value
    /// reads with a sign: `INT_PTR` does, `UINT_PTR` does not.
    Pointer { signed: bool },
    /// A pointer to a number of the table: `PDWORD` points at a `UInt`.
    PointerToNumber(NativeType),
    /// A character of a text: two bytes when it is UTF-16, one when it
    /// is CP0.
    Char { wide: bool },
    /// A pointer to a text.
    Text { wide: bool },
    /// Half a pointer: `HALF_PTR` is two bytes on a machine of four and
    /// four bytes on a machine of eight.
    Half { signed: bool },
    /// A number of the width of the machine: `VOID` is in the slot of the
    /// machine in the table of the fork, and it is signed there.
    Machine { signed: bool },
}

/// A handle of the table: a pointer that reads as a number without a sign.
const THE_HANDLE: Shape = Shape::Pointer { signed: false };

/// The table of the page, in the order the page writes it.
const THE_TABLE: &[(&str, Shape)] = &[
    ("ACCESS_MASK", Shape::Number(NativeType::Int)),
    ("ATOM", Shape::Number(NativeType::UShort)),
    ("BOOL", Shape::Number(NativeType::Int)),
    ("BOOLEAN", Shape::Number(NativeType::UChar)),
    ("BYTE", Shape::Number(NativeType::UChar)),
    ("CHAR", Shape::Char { wide: false }),
    ("COLORREF", Shape::Number(NativeType::UInt)),
    ("DOUBLE", Shape::Number(NativeType::Double)),
    ("DWORD", Shape::Number(NativeType::UInt)),
    ("DWORD_PTR", THE_HANDLE),
    ("DWORD32", Shape::Number(NativeType::UInt)),
    ("DWORD64", Shape::Number(NativeType::UInt64)),
    ("DWORDLONG", Shape::Number(NativeType::UInt64)),
    ("FLOAT", Shape::Number(NativeType::Float)),
    ("HACCEL", THE_HANDLE),
    ("HALF_PTR", Shape::Half { signed: true }),
    ("HANDLE", THE_HANDLE),
    ("HBITMAP", THE_HANDLE),
    ("HBRUSH", THE_HANDLE),
    ("HCOLORSPACE", THE_HANDLE),
    ("HCONV", THE_HANDLE),
    ("HCONVLIST", THE_HANDLE),
    ("HCURSOR", THE_HANDLE),
    ("HDC", THE_HANDLE),
    ("HDDEDATA", THE_HANDLE),
    ("HDESK", THE_HANDLE),
    ("HDROP", THE_HANDLE),
    ("HDWP", THE_HANDLE),
    ("HENHMETAFILE", THE_HANDLE),
    // `typedef int HFILE;` says `windef.h`: the handle of a file is a
    // number, and not a pointer.
    ("HFILE", Shape::Number(NativeType::Int)),
    ("HFONT", THE_HANDLE),
    ("HGDIOBJ", THE_HANDLE),
    ("HGLOBAL", THE_HANDLE),
    ("HHOOK", THE_HANDLE),
    ("HICON", THE_HANDLE),
    ("HINSTANCE", THE_HANDLE),
    ("HKEY", THE_HANDLE),
    ("HKL", THE_HANDLE),
    ("HLOCAL", THE_HANDLE),
    ("HMENU", THE_HANDLE),
    ("HMETAFILE", THE_HANDLE),
    ("HMODULE", THE_HANDLE),
    ("HMONITOR", THE_HANDLE),
    ("HPALETTE", THE_HANDLE),
    ("HPEN", THE_HANDLE),
    // `typedef LONG HRESULT;` says `winnt.h`: four bytes on every machine,
    // and signed, which is the `Int` of a native call.
    ("HRESULT", Shape::Number(NativeType::Int)),
    ("HRGN", THE_HANDLE),
    ("HRSRC", THE_HANDLE),
    ("HSZ", THE_HANDLE),
    ("HWINSTA", THE_HANDLE),
    ("HWND", THE_HANDLE),
    ("INT", Shape::Number(NativeType::Int)),
    ("INT8", Shape::Number(NativeType::Char)),
    ("INT16", Shape::Number(NativeType::Short)),
    ("INT32", Shape::Number(NativeType::Int)),
    ("INT_PTR", Shape::Pointer { signed: true }),
    ("INT64", Shape::Number(NativeType::Int64)),
    ("LANGID", Shape::Number(NativeType::UShort)),
    ("LCID", Shape::Number(NativeType::UInt)),
    ("LCTYPE", Shape::Number(NativeType::UInt)),
    ("LGRPID", Shape::Number(NativeType::UInt)),
    ("LONG", Shape::Number(NativeType::Int)),
    ("LONG_PTR", Shape::Pointer { signed: true }),
    ("LONG32", Shape::Number(NativeType::Int)),
    ("LONG64", Shape::Number(NativeType::Int64)),
    ("LONGLONG", Shape::Number(NativeType::Int64)),
    ("LPARAM", Shape::Pointer { signed: true }),
    ("LPBOOL", Shape::PointerToNumber(NativeType::Int)),
    ("LPBYTE", Shape::PointerToNumber(NativeType::UChar)),
    ("LPCOLORREF", Shape::PointerToNumber(NativeType::UInt)),
    ("LPCSTR", Shape::Text { wide: false }),
    ("LPCTSTR", Shape::Text { wide: true }),
    ("LPCVOID", THE_HANDLE),
    ("LPCWSTR", Shape::Text { wide: true }),
    ("LPDWORD", Shape::PointerToNumber(NativeType::UInt)),
    ("LPHANDLE", THE_HANDLE),
    ("LPINT", Shape::PointerToNumber(NativeType::Int)),
    ("LPLONG", Shape::PointerToNumber(NativeType::Int)),
    ("LPSTR", Shape::Text { wide: false }),
    ("LPTSTR", Shape::Text { wide: true }),
    ("LPVOID", THE_HANDLE),
    ("LPWORD", Shape::PointerToNumber(NativeType::UShort)),
    ("LPWSTR", Shape::Text { wide: true }),
    ("LRESULT", Shape::Pointer { signed: true }),
    ("PBOOL", Shape::PointerToNumber(NativeType::Int)),
    ("PBOOLEAN", Shape::PointerToNumber(NativeType::UChar)),
    ("PBYTE", Shape::PointerToNumber(NativeType::UChar)),
    ("PCHAR", Shape::Text { wide: false }),
    ("PCSTR", Shape::Text { wide: false }),
    ("PCTSTR", Shape::Text { wide: true }),
    ("PCWSTR", Shape::Text { wide: true }),
    ("PDWORD", Shape::PointerToNumber(NativeType::UInt)),
    ("PDWORD_PTR", THE_HANDLE),
    ("PDWORD32", Shape::PointerToNumber(NativeType::UInt)),
    ("PDWORD64", Shape::PointerToNumber(NativeType::UInt64)),
    ("PDWORDLONG", Shape::PointerToNumber(NativeType::UInt64)),
    ("PFLOAT", Shape::PointerToNumber(NativeType::Float)),
    ("PHALF_PTR", THE_HANDLE),
    ("PHANDLE", THE_HANDLE),
    ("PHKEY", THE_HANDLE),
    ("PINT", Shape::PointerToNumber(NativeType::Int)),
    ("PINT8", Shape::PointerToNumber(NativeType::Char)),
    ("PINT16", Shape::PointerToNumber(NativeType::Short)),
    ("PINT32", Shape::PointerToNumber(NativeType::Int)),
    ("PINT_PTR", Shape::Pointer { signed: true }),
    ("PINT64", Shape::PointerToNumber(NativeType::Int64)),
    ("PLCID", Shape::PointerToNumber(NativeType::UInt)),
    ("PLONG", Shape::PointerToNumber(NativeType::Int)),
    ("PLONG_PTR", Shape::Pointer { signed: true }),
    ("PLONG32", Shape::PointerToNumber(NativeType::Int)),
    ("PLONG64", Shape::PointerToNumber(NativeType::Int64)),
    ("PLONGLONG", Shape::PointerToNumber(NativeType::Int64)),
    // `POINTER_32` is four bytes on a machine of eight, and `POINTER_64`
    // is eight bytes on a machine of four: the width is in the name, and
    // the changelog of the fork names both as a size it had to fix.
    ("POINTER_32", Shape::Number(NativeType::UInt)),
    ("POINTER_64", Shape::Number(NativeType::Int64)),
    ("POINTER_SIGNED", Shape::Pointer { signed: true }),
    ("POINTER_UNSIGNED", Shape::Pointer { signed: false }),
    ("PSHORT", Shape::PointerToNumber(NativeType::Short)),
    ("PSIZE_T", THE_HANDLE),
    ("PSSIZE_T", Shape::Pointer { signed: true }),
    ("PSTR", Shape::Text { wide: false }),
    ("PTBYTE", Shape::Text { wide: true }),
    ("PTCHAR", Shape::Text { wide: true }),
    ("PTR", Shape::Pointer { signed: true }),
    ("PTSTR", Shape::Text { wide: true }),
    ("PUCHAR", Shape::PointerToNumber(NativeType::UChar)),
    ("PUHALF_PTR", THE_HANDLE),
    ("PUINT", Shape::PointerToNumber(NativeType::UInt)),
    ("PUINT_PTR", THE_HANDLE),
    ("PUINT32", Shape::PointerToNumber(NativeType::UInt)),
    ("PUINT64", Shape::PointerToNumber(NativeType::UInt64)),
    ("PULONG", Shape::PointerToNumber(NativeType::UInt)),
    ("PULONG_PTR", THE_HANDLE),
    ("PULONG32", Shape::PointerToNumber(NativeType::UInt)),
    ("PULONG64", Shape::PointerToNumber(NativeType::UInt64)),
    ("PULONGLONG", Shape::PointerToNumber(NativeType::UInt64)),
    ("PUSHORT", Shape::PointerToNumber(NativeType::UShort)),
    ("PVOID", THE_HANDLE),
    ("PWCHAR", Shape::Text { wide: true }),
    ("PWORD", Shape::PointerToNumber(NativeType::UShort)),
    ("PWSTR", Shape::Text { wide: true }),
    ("SC_HANDLE", THE_HANDLE),
    ("SC_LOCK", THE_HANDLE),
    ("SERVICE_STATUS_HANDLE", THE_HANDLE),
    ("SHORT", Shape::Number(NativeType::Short)),
    ("SIGNED", Shape::Number(NativeType::Char)),
    ("SIZE_T", Shape::Pointer { signed: false }),
    ("SSIZE_T", Shape::Pointer { signed: true }),
    ("TBYTE", Shape::Char { wide: true }),
    ("TCHAR", Shape::Char { wide: true }),
    ("UCHAR", Shape::Char { wide: false }),
    ("UHALF_PTR", Shape::Half { signed: false }),
    ("UINT", Shape::Number(NativeType::UInt)),
    ("UINT_PTR", Shape::Pointer { signed: false }),
    ("UINT32", Shape::Number(NativeType::UInt)),
    ("UINT64", Shape::Number(NativeType::UInt64)),
    ("ULONG", Shape::Number(NativeType::UInt)),
    ("ULONG_PTR", Shape::Pointer { signed: false }),
    ("ULONG32", Shape::Number(NativeType::UInt)),
    ("ULONG64", Shape::Number(NativeType::UInt64)),
    ("ULONGLONG", Shape::Number(NativeType::UInt64)),
    ("UNSIGNED", Shape::Number(NativeType::UChar)),
    ("UPTR", Shape::Pointer { signed: false }),
    // `USAGE` is in the slot of two bytes of the table of the fork
    // (`util.cpp:2996`).
    ("USAGE", Shape::Number(NativeType::UShort)),
    ("USHORT", Shape::Number(NativeType::UShort)),
    ("USN", Shape::Number(NativeType::Int64)),
    // `VOID` is in the slot of the machine in the table of the fork
    // (`util.cpp:3006`), and the list of the signed types of it has it
    // (`script_struct.cpp:374`).
    ("VOID", Shape::Machine { signed: true }),
    ("WCHAR", Shape::Char { wide: true }),
    ("WORD", Shape::Number(NativeType::UShort)),
    ("WPARAM", Shape::Pointer { signed: true }),
    ("__int64", Shape::Number(NativeType::Int64)),
];

/// What the name stands for, or `None` when the page does not carry the
/// name: the word is then a field, or a structure the script defined.
pub fn the_shape_of(name: &str) -> Option<Shape> {
    // `bool` is not a name of the table: the fork gives it one byte
    // before it asks the table, and the comparison is without a case
    // (`script_object_bif.cpp:401`). `BOOL` is the four bytes of the
    // table, and `bool` is one.
    if name == "bool" {
        return Some(Shape::Number(NativeType::UChar));
    }
    THE_TABLE
        .iter()
        .find(|(word, _)| word.eq_ignore_ascii_case(name))
        .map(|(_, shape)| *shape)
}

/// The encoding that the name of a type carries: 1200 for UTF-16, 0 for
/// CP0, and -1 for a name that carries none.
///
/// The fork gives the encoding to the names of the three lists of
/// `script_struct.cpp:375` and to no other one: `TBYTE` and the names
/// that begin with `P` carry none, and a pointer or an array carries
/// none either.
pub fn the_encoding_of(name: &str) -> i64 {
    const THE_WIDE: [&str; 6] = ["TCHAR", "LPTSTR", "LPCTSTR", "LPWSTR", "LPCWSTR", "WCHAR"];
    const THE_NARROW: [&str; 4] = ["CHAR", "LPSTR", "LPCSTR", "UCHAR"];
    if THE_WIDE.iter().any(|word| word.eq_ignore_ascii_case(name)) {
        1200
    } else if THE_NARROW.iter().any(|word| word.eq_ignore_ascii_case(name)) {
        0
    } else {
        -1
    }
}

/// The names of the table, the way the page spells them.
pub fn the_names() -> impl Iterator<Item = &'static str> {
    THE_TABLE.iter().map(|(name, _)| *name)
}
