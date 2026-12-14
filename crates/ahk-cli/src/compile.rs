//! The compiled script: the runner with the script of it inside.
//!
//! `ahk --compile script.ahk` writes an executable that carries the
//! script: the bytes of the runner, the marker, the name of the script,
//! the length of it and the script. The runner that starts reads the
//! marker in the file of itself, and the script that it carries is the
//! one that it runs.
//!
//! It is what the AHK_X11 promises ("stand-alone binaries with no
//! dependencies") and it is low cost: the runner is the executable, and
//! the script is a tail of it.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

/// Size of the fixed compiled-script trailer appended at the very end of the
/// executable: `[payload_len: u64 LE][marker: 25B]`.
const FOOTER_LEN: usize = 8 + 25;

/// Defensive upper bound for embedded script payload size (64 MiB).
const MAX_COMPILED_PAYLOAD: u64 = 64 * 1024 * 1024;

/// The marker of a compiled script, XOR-encoded with `0x5A` so the literal
/// marker sequence never appears in `.rodata` of an uncompiled binary.
fn the_marker() -> [u8; 25] {
    const ENCODED: [u8; 25] = [
        0x50, 0x61, 0x3B, 0x32, 0x31, 0x77, 0x39, 0x35, 0x37, 0x2A, 0x33, 0x36, 0x3F,
        0x3E, 0x77, 0x29, 0x39, 0x28, 0x33, 0x2A, 0x2E, 0x77, 0x2C, 0x6B, 0x50,
    ];
    let key = std::hint::black_box(0x5Au8);
    let mut marker = [0u8; 25];
    for (slot, byte) in marker.iter_mut().zip(ENCODED) {
        *slot = byte ^ key;
    }
    marker
}

/// The error of a compilation.
pub struct TheFailure(pub String);

/// Compile a script into an executable.
///
/// The executable is the runner with the script of it at the end, and the
/// name of it is the name of the script with the suffix of the machine.
pub fn compile(script: &str, source: &str) -> Result<PathBuf, TheFailure> {
    let runner = std::env::current_exe()
        .map_err(|error| TheFailure(format!("the runner cannot find itself: {error}")))?;
    let mut bytes = std::fs::read(&runner)
        .map_err(|error| TheFailure(format!("the runner cannot read itself: {error}")))?;
    let marker = the_marker();
    let payload_start = bytes.len();
    bytes.extend_from_slice(&marker);
    bytes.extend_from_slice(&(script.len() as u64).to_le_bytes());
    bytes.extend_from_slice(script.as_bytes());
    bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
    bytes.extend_from_slice(source.as_bytes());
    let payload_len = (bytes.len() - payload_start) as u64;
    bytes.extend_from_slice(&payload_len.to_le_bytes());
    bytes.extend_from_slice(&marker);
    let target = the_name_of_the_executable(script);
    std::fs::write(&target, &bytes)
        .map_err(|error| TheFailure(format!("the executable cannot be written: {error}")))?;
    // The file of a machine of Unix must be executable: the runner that is
    // written is a program, and the shell runs it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&target)
            .map_err(|error| TheFailure(format!("the executable cannot be read: {error}")))?
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&target, permissions)
            .map_err(|error| TheFailure(format!("the executable cannot be made runnable: {error}")))?;
    }
    Ok(target)
}

/// The name of the executable that carries the script.
fn the_name_of_the_executable(script: &str) -> PathBuf {
    let path = Path::new(script);
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "script".to_string());
    let name = if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem
    };
    path.with_file_name(name)
}

/// The script that the runner carries, if it carries one.
///
/// Reads only the 33-byte tail footer in O(1) instead of slurping the entire
/// runner binary on every startup; falls through to reading the payload only
/// when the trailing marker matches.
pub fn the_compiled_script() -> Option<(String, String)> {
    let runner = std::env::current_exe().ok()?;
    the_script_in_file(&runner)
}

/// Read an embedded compiled script from an executable on disk in O(1).
fn the_script_in_file(path: &Path) -> Option<(String, String)> {
    let mut file = std::fs::File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len < FOOTER_LEN as u64 {
        return None;
    }
    let marker = the_marker();
    file.seek(SeekFrom::End(-(FOOTER_LEN as i64))).ok()?;
    let mut footer = [0u8; FOOTER_LEN];
    file.read_exact(&mut footer).ok()?;
    if &footer[8..] != marker.as_slice() {
        return None;
    }
    let payload_len = u64::from_le_bytes(footer[..8].try_into().ok()?);
    let max_len = file_len.checked_sub(FOOTER_LEN as u64)?;
    if payload_len <= marker.len() as u64
        || payload_len > max_len
        || payload_len > MAX_COMPILED_PAYLOAD
    {
        return None;
    }
    let offset = (FOOTER_LEN as u64).checked_add(payload_len)?;
    file.seek(SeekFrom::End(-i64::try_from(offset).ok()?)).ok()?;
    let mut payload = vec![0u8; usize::try_from(payload_len).ok()?];
    file.read_exact(&mut payload).ok()?;
    parse_compiled_payload(&payload, &marker)
}

/// Parse `[marker][name_len][name][source_len][source]` from an exact slice.
fn parse_compiled_payload(payload: &[u8], marker: &[u8; 25]) -> Option<(String, String)> {
    if !payload.starts_with(marker) {
        return None;
    }
    let mut at = marker.len();
    let name = the_bytes_of_the_tail(payload, &mut at)?;
    let source = the_bytes_of_the_tail(payload, &mut at)?;
    (at == payload.len()).then_some((name, source))
}

/// The script that the bytes of an executable carry, if they carry one.
///
/// The answer is the source of the script and the name of the file that it
/// had: the includes are resolved against the folder of it.
pub fn the_script_in_the_bytes(bytes: &[u8]) -> Option<(String, String)> {
    let marker = the_marker();
    if bytes.len() >= FOOTER_LEN && &bytes[bytes.len() - marker.len()..] == marker.as_slice() {
        let len_start = bytes.len() - FOOTER_LEN;
        let payload_len = u64::from_le_bytes(bytes[len_start..len_start + 8].try_into().ok()?);
        let payload_len_usize = usize::try_from(payload_len).ok()?;
        let payload_start = len_start.checked_sub(payload_len_usize)?;
        return parse_compiled_payload(&bytes[payload_start..len_start], &marker);
    }
    let at = bytes
        .windows(marker.len())
        .rposition(|window| window == marker)?;
    parse_compiled_payload(&bytes[at..], &marker)
}

/// The bytes of the tail, and the place that follows them.
fn the_bytes_of_the_tail(bytes: &[u8], at: &mut usize) -> Option<String> {
    let len_end = at.checked_add(8)?;
    let length = bytes.get(*at..len_end)?;
    let length = usize::try_from(u64::from_le_bytes(length.try_into().ok()?)).ok()?;
    let end = len_end.checked_add(length)?;
    let text = bytes.get(len_end..end)?;
    *at = end;
    String::from_utf8(text.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::{the_marker, the_script_in_the_bytes};

    /// The bytes of an executable that carries a script.
    fn the_bytes_of(name: &str, source: &str) -> Vec<u8> {
        let mut bytes = b"the runner".to_vec();
        bytes.extend_from_slice(&the_marker());
        bytes.extend_from_slice(&(name.len() as u64).to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
        bytes.extend_from_slice(source.as_bytes());
        bytes
    }

    /// The script that an executable carries is read back.
    #[test]
    fn the_script_of_a_compiled_executable_is_read_back() {
        let bytes = the_bytes_of("script.ahk", "MsgBox \"hello\"");
        let (name, source) = the_script_in_the_bytes(&bytes).expect("the script is there");
        assert_eq!(name, "script.ahk");
        assert_eq!(source, "MsgBox \"hello\"");
    }

    /// An executable that carries no script says so.
    #[test]
    fn an_executable_without_a_script_says_so() {
        assert!(the_script_in_the_bytes(b"the runner").is_none());
    }

    #[test]
    fn trailing_garbage_and_overflowed_lengths_are_rejected() {
        let mut trailing = the_bytes_of("script.ahk", "MsgBox \"hello\"");
        trailing.extend_from_slice(b"extra");
        assert!(the_script_in_the_bytes(&trailing).is_none());

        let mut overflow = b"the runner".to_vec();
        overflow.extend_from_slice(&the_marker());
        overflow.extend_from_slice(&u64::MAX.to_le_bytes());
        overflow.extend_from_slice(b"abc");
        assert!(the_script_in_the_bytes(&overflow).is_none());
    }

    #[test]
    fn footer_format_round_trips_from_file_without_full_binary_scan() {
        let dir = std::env::temp_dir().join(format!("ahk-compile-footer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("compiled.bin");

        let marker = the_marker();
        let name = "app.ahk";
        let source = "Msg \"fast footer\"";
        let mut bytes = vec![0x90u8; 4096];
        let payload_start = bytes.len();
        bytes.extend_from_slice(&marker);
        bytes.extend_from_slice(&(name.len() as u64).to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
        bytes.extend_from_slice(source.as_bytes());
        let payload_len = (bytes.len() - payload_start) as u64;
        bytes.extend_from_slice(&payload_len.to_le_bytes());
        bytes.extend_from_slice(&marker);
        std::fs::write(&path, &bytes).expect("write compiled");

        let (parsed_name, parsed_source) = super::the_script_in_file(&path).expect("footer read");
        assert_eq!(parsed_name, name);
        assert_eq!(parsed_source, source);
        let (bytes_name, bytes_source) = the_script_in_the_bytes(&bytes).expect("bytes read");
        assert_eq!(bytes_name, name);
        assert_eq!(bytes_source, source);

        let plain = dir.join("plain.bin");
        std::fs::write(&plain, vec![0xCCu8; 4096]).expect("write plain");
        assert!(super::the_script_in_file(&plain).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}