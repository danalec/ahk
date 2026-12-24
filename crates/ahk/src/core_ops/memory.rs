//! Dialect-neutral binary number type parsing and little-endian byte conversion primitives.

use alloc::vec::Vec;

use crate::dll::NativeType;
use crate::runtime::Value;

pub fn number_type(text: &str) -> Option<NativeType> {
    crate::classes::buffer::number_type(text)
}

pub fn number_bytes(number: &Value, kind: NativeType) -> Vec<u8> {
    crate::classes::buffer::number_bytes(number, kind)
}

pub fn number_from_bytes(bytes: &[u8], kind: NativeType) -> Value {
    crate::classes::buffer::number_from_bytes(bytes, kind)
}
