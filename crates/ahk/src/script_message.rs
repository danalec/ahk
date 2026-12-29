//! The wire codec of the `Script` messaging of the `ks` dialect.
//!
//! KeySharp v0.0.0.19 lets a script send a message to another running
//! script: each one listens on a local socket named by its PID in a
//! per-user folder, and a connection carries one request and its reply,
//! each a length-prefixed frame. This module is the codec of the frames:
//! the language crate keeps it pure, and the desktop is the one that
//! carries the bytes.
//!
//! Measured on the source of KeySharp v0.0.0.19
//! (`Keysharp.Core/Internals/Scripting/ScriptEndpoint.cs` and
//! `ScriptMessageCodec.cs`): the version byte is 3, the request kinds are
//! Info, Text, Binary and Exit, and a request that is not Info carries the
//! start ticks of the process it means, so a PID another process reuses is
//! never the target. The strings are the length-prefixed UTF-8 of the
//! binary writer of .NET.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::Value;

/// The version of the protocol: a request of another version is refused.
pub const VERSION: u8 = 3;
/// The request of the identity of a script: answered without its thread.
pub const INFO: u8 = 1;
/// A message of text.
pub const TEXT: u8 = 2;
/// A message of bytes.
pub const BINARY: u8 = 3;
/// The request to exit, served as a request to close the main window.
pub const EXIT: u8 = 4;
/// The reply of a message no callback answered.
pub const EMPTY: u8 = 0;
/// The reply of an exit request the script accepted.
pub const ACCEPTED: u8 = 1;
/// The largest message, in bytes.
pub const MAX_PAYLOAD: usize = 64 << 20;
/// The reason of the exit a `Script.Exit` requests: the `Close` of the
/// `ExitReasons` of KeySharp (`Builtins/Flow.cs`).
pub const EXIT_REASON_CLOSE: u8 = 4;

/// Write a string the way the binary writer of .NET does: the length of
/// the UTF-8 bytes as a seven-bit encoded number, then the bytes.
pub fn write_string(out: &mut Vec<u8>, text: &str) {
    let bytes = text.as_bytes();
    let mut length = bytes.len();
    while length >= 0x80 {
        out.push((length as u8) | 0x80);
        length >>= 7;
    }
    out.push(length as u8);
    out.extend_from_slice(bytes);
}

/// Read a length-prefixed string, advancing the place. `None` when the
/// bytes are not a whole string of the format.
pub fn read_string(bytes: &[u8], at: &mut usize) -> Option<String> {
    let mut length: usize = 0;
    let mut shift = 0;
    loop {
        let byte = *bytes.get(*at)?;
        *at += 1;
        length |= ((byte & 0x7f) as usize) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift > 28 {
            return None;
        }
    }
    let end = at.checked_add(length)?;
    let text = core::str::from_utf8(bytes.get(*at..end)?).ok()?;
    *at = end;
    Some(text.to_string())
}

/// Read a little-endian number of eight bytes.
fn read_i64(bytes: &[u8], at: usize) -> Option<i64> {
    let slice = bytes.get(at..at + 8)?;
    let mut raw = [0u8; 8];
    raw.copy_from_slice(slice);
    Some(i64::from_le_bytes(raw))
}

/// Read a little-endian number of four bytes.
fn read_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let slice = bytes.get(at..at + 4)?;
    let mut raw = [0u8; 4];
    raw.copy_from_slice(slice);
    Some(i32::from_le_bytes(raw))
}

/// The request of the identity of a script.
pub fn info_request() -> Vec<u8> {
    vec![VERSION, INFO]
}

/// The start ticks a request means: the identity of the original process.
/// `None` when the request is too short to carry one.
pub fn expected_ticks_of(request: &[u8]) -> Option<i64> {
    read_i64(request, 2)
}

/// A message request from this script: the kind, the identity of the
/// target, the identity of the sender, and the payload.
pub fn message_request(
    binary: bool,
    payload: &[u8],
    expected_ticks: i64,
    sender_pid: u32,
    sender_ticks: i64,
    sender_path: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(10 + 32 + sender_path.len() + payload.len());
    out.push(VERSION);
    out.push(if binary { BINARY } else { TEXT });
    out.extend_from_slice(&expected_ticks.to_le_bytes());
    out.extend_from_slice(&(sender_pid as i32).to_le_bytes());
    out.extend_from_slice(&sender_ticks.to_le_bytes());
    write_string(&mut out, sender_path);
    out.extend_from_slice(payload);
    out
}

/// An exit request: fifteen bytes, the reason and a reload token of zero.
pub fn exit_request(reason: u8, expected_ticks: i64) -> Vec<u8> {
    let mut out = vec![0u8; 15];
    out[0] = VERSION;
    out[1] = EXIT;
    out[2..10].copy_from_slice(&expected_ticks.to_le_bytes());
    out[10] = reason;
    out
}

/// The identity a script answers to Info: its full path, its start ticks,
/// and the path of the script it runs.
pub fn info_reply(full_path: &str, start_ticks: i64, script_path: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, full_path);
    out.extend_from_slice(&start_ticks.to_le_bytes());
    write_string(&mut out, script_path);
    out
}

/// Decode the identity of a peer. `None` when the reply is not a whole
/// one: the ticks must be positive and the bytes must end with the string.
pub fn decode_info(reply: &[u8]) -> Option<(String, i64, String)> {
    let mut at = 0usize;
    let full_path = read_string(reply, &mut at)?;
    let ticks = read_i64(reply, at)?;
    at += 8;
    let script_path = read_string(reply, &mut at)?;
    if ticks <= 0 || at != reply.len() {
        return None;
    }
    Some((full_path, ticks, script_path))
}

/// The pieces of a message request, after the ten bytes of the header.
pub struct IncomingMessage {
    /// Whether the payload is bytes and not text.
    pub binary: bool,
    /// The bytes of the message.
    pub payload: Vec<u8>,
    /// The PID of the sender.
    pub sender_pid: u32,
    /// The start ticks of the sender's process.
    pub sender_ticks: i64,
    /// The full path of the sender's script.
    pub sender_path: String,
}

/// Decode a message request. `None` when the version is not this one, the
/// kind is not a message, or the sender fields are not whole.
pub fn decode_message(request: &[u8]) -> Option<IncomingMessage> {
    if request.len() < 10 || request[0] != VERSION {
        return None;
    }
    let binary = match request[1] {
        TEXT => false,
        BINARY => true,
        _ => return None,
    };
    let mut at = 10usize;
    let sender_pid = read_i32(request, at)?;
    at += 4;
    let sender_ticks = read_i64(request, at)?;
    at += 8;
    let sender_path = read_string(request, &mut at)?;
    let payload = request.get(at..)?.to_vec();
    if payload.len() > MAX_PAYLOAD {
        return None;
    }
    Some(IncomingMessage {
        binary,
        payload,
        sender_pid: sender_pid as u32,
        sender_ticks,
        sender_path,
    })
}

/// The reply of a callback, as a frame: `None` when the value leaves the
/// message for the next callback -- the unset value and the empty text.
/// An empty Buffer is still a reply, the way KeySharp encodes it.
pub fn reply_frame(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::Unset | Value::Skipped => None,
        Value::Text(text) if text.is_empty() => None,
        Value::Object(object) if object.borrow().class == "buffer" => {
            let bytes = crate::classes::buffer::the_bytes_of(value)?;
            let mut out = Vec::with_capacity(bytes.len() + 1);
            out.push(BINARY);
            out.extend_from_slice(&bytes);
            Some(out)
        }
        other => {
            let text = other.to_text();
            if text.is_empty() {
                return None;
            }
            if text.len() > MAX_PAYLOAD {
                return None;
            }
            let mut out = Vec::with_capacity(text.len() + 1);
            out.push(TEXT);
            out.extend_from_slice(text.as_bytes());
            Some(out)
        }
    }
}

/// A reply decoded: the empty answer, a text, or bytes.
pub enum Reply {
    /// No callback answered, or the answer was the empty text.
    Empty,
    /// A text.
    Text(String),
    /// Bytes, for a `Buffer` of the receiving script.
    Binary(Vec<u8>),
}

/// Decode the reply of a message. A frame that is not a text or a binary
/// one is the empty answer, the way KeySharp reads it.
pub fn decode_reply(frame: &[u8]) -> Reply {
    match frame.first() {
        Some(&TEXT) => match core::str::from_utf8(&frame[1..]) {
            Ok(text) => Reply::Text(text.to_string()),
            Err(_) => Reply::Empty,
        },
        Some(&BINARY) => Reply::Binary(frame[1..].to_vec()),
        _ => Reply::Empty,
    }
}

/// A length-prefixed frame: four little-endian bytes of the length of the
/// body, then the body. The desktop writes and reads these.
pub fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 4);
    out.extend_from_slice(&(body.len() as i32).to_le_bytes());
    out.extend_from_slice(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_round_trips_with_a_long_length() {
        let text = "x".repeat(300);
        let mut out = Vec::new();
        write_string(&mut out, &text);
        let mut at = 0;
        assert_eq!(read_string(&out, &mut at), Some(text));
        assert_eq!(at, out.len());
    }

    #[test]
    fn a_message_request_round_trips() {
        let request = message_request(false, b"hello", 123456789, 42, 987654321, "C:\\s.ahk");
        assert_eq!(expected_ticks_of(&request), Some(123456789));
        let message = decode_message(&request).expect("decodes");
        assert!(!message.binary);
        assert_eq!(message.payload, b"hello");
        assert_eq!(message.sender_pid, 42);
        assert_eq!(message.sender_ticks, 987654321);
        assert_eq!(message.sender_path, "C:\\s.ahk");
    }

    #[test]
    fn an_info_reply_round_trips() {
        let reply = info_reply("C:\\s.ahk", 555, "C:\\s.ahk");
        let (path, ticks, script) = decode_info(&reply).expect("decodes");
        assert_eq!(path, "C:\\s.ahk");
        assert_eq!(ticks, 555);
        assert_eq!(script, "C:\\s.ahk");
    }

    #[test]
    fn an_exit_request_is_fifteen_bytes() {
        let request = exit_request(EXIT_REASON_CLOSE, 77);
        assert_eq!(request.len(), 15);
        assert_eq!(request[1], EXIT);
        assert_eq!(expected_ticks_of(&request), Some(77));
        assert_eq!(request[10], EXIT_REASON_CLOSE);
    }

    #[test]
    fn the_empty_text_is_not_a_reply_and_an_empty_buffer_is() {
        assert!(reply_frame(&Value::Text("".into())).is_none());
        assert!(reply_frame(&Value::Unset).is_none());
        let buffer = crate::classes::buffer::of_bytes(Vec::new());
        assert_eq!(reply_frame(&buffer), Some(vec![BINARY]));
        let text = reply_frame(&Value::Text("hi".into())).expect("a reply");
        assert!(matches!(decode_reply(&text), Reply::Text(t) if t == "hi"));
        assert!(matches!(decode_reply(&[EMPTY]), Reply::Empty));
    }
}
