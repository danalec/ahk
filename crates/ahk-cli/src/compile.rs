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
#[derive(Debug)]
pub struct TheFailure(pub String);

/// Metadata carried by an embedded compiled executable payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPayload {
    pub name: String,
    pub source: String,
    pub dialect: Option<String>,
    pub modules: Vec<(String, String)>,
}

/// Strip an existing compiled payload/footer from a runner binary image so
/// recompiling from an already-compiled binary never appends a duplicate tail.
pub fn strip_compiled_trailer(bytes: &mut Vec<u8>) {
    let marker = the_marker();
    if bytes.len() < FOOTER_LEN || &bytes[bytes.len() - marker.len()..] != marker.as_slice() {
        return;
    }
    let len_start = bytes.len() - FOOTER_LEN;
    let Ok(len_bytes) = bytes[len_start..len_start + 8].try_into() else {
        return;
    };
    let payload_len = u64::from_le_bytes(len_bytes);
    let Ok(payload_len_usize) = usize::try_from(payload_len) else {
        return;
    };
    let Some(payload_start) = len_start.checked_sub(payload_len_usize) else {
        return;
    };
    if parse_compiled_payload_full(&bytes[payload_start..len_start], &marker).is_some() {
        bytes.truncate(payload_start);
    }
}

fn push_len_prefixed(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// Compile a script into an executable.
///
/// The executable is the runner with the script of it at the end, and the
/// name of it is the name of the script with the suffix of the machine (or
/// `.bin` for extensionless scripts on Unix, or the explicit `--out` path).
pub fn compile(
    script: &str,
    source: &str,
    dialect: Option<&str>,
    modules: &[(String, String)],
    out: Option<&Path>,
) -> Result<PathBuf, TheFailure> {
    let source_path = Path::new(script);
    let target = match out {
        Some(explicit) => explicit.to_path_buf(),
        None => safe_target_for_script(script),
    };
    if paths_refer_to_same_file(source_path, &target) {
        return Err(TheFailure(format!(
            "refusing to overwrite source script '{}'; pass --out=<path>",
            target.display()
        )));
    }
    let runner = std::env::current_exe()
        .map_err(|error| TheFailure(format!("the runner cannot find itself: {error}")))?;
    let mut bytes = std::fs::read(&runner)
        .map_err(|error| TheFailure(format!("the runner cannot read itself: {error}")))?;
    strip_compiled_trailer(&mut bytes);
    let marker = the_marker();
    let payload_start = bytes.len();
    bytes.extend_from_slice(&marker);
    push_len_prefixed(&mut bytes, script);
    push_len_prefixed(&mut bytes, source);
    if dialect.is_some() || !modules.is_empty() {
        push_len_prefixed(&mut bytes, dialect.unwrap_or(""));
        bytes.extend_from_slice(&(modules.len() as u64).to_le_bytes());
        for (mod_name, mod_src) in modules {
            push_len_prefixed(&mut bytes, mod_name);
            push_len_prefixed(&mut bytes, mod_src);
        }
    }
    let payload_len = (bytes.len() - payload_start) as u64;
    bytes.extend_from_slice(&payload_len.to_le_bytes());
    bytes.extend_from_slice(&marker);

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ahk-compiled");
    let temp = target.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&temp, &bytes)
        .map_err(|error| TheFailure(format!("the executable cannot be written: {error}")))?;
    // The file of a machine of Unix must be executable: the runner that is
    // written is a program, and the shell runs it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = match std::fs::metadata(&temp) {
            Ok(meta) => {
                let mut p = meta.permissions();
                p.set_mode(0o755);
                p
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temp);
                return Err(TheFailure(format!(
                    "the executable cannot be read: {error}"
                )));
            }
        };
        if let Err(error) = std::fs::set_permissions(&temp, permissions) {
            let _ = std::fs::remove_file(&temp);
            return Err(TheFailure(format!(
                "the executable cannot be made runnable: {error}"
            )));
        }
    }
    if let Err(error) = std::fs::rename(&temp, &target) {
        let _ = std::fs::remove_file(&temp);
        return Err(TheFailure(format!(
            "the executable cannot be written: {error}"
        )));
    }
    Ok(target)
}

/// Extract an uncompiled runner binary by stripping any compiled payload
/// trailer from `src` (defaults to `std::env::current_exe()`) and writing
/// the clean binary atomically to `dst`.
pub fn extract_clean_runner(src: Option<&Path>, dst: &Path) -> Result<PathBuf, TheFailure> {
    let source = match src {
        Some(path) => path.to_path_buf(),
        None => std::env::current_exe()
            .map_err(|error| TheFailure(format!("the runner cannot find itself: {error}")))?,
    };
    if paths_refer_to_same_file(&source, dst) {
        return Err(TheFailure(format!(
            "refusing to overwrite source runner '{}'",
            dst.display()
        )));
    }
    let mut bytes = std::fs::read(&source)
        .map_err(|error| TheFailure(format!("the runner cannot read itself: {error}")))?;
    strip_compiled_trailer(&mut bytes);
    if let Some(parent) = dst.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|error| TheFailure(format!("cannot create destination folder: {error}")))?;
    }
    let file_name = dst
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ahk");
    let temp = dst.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&temp, &bytes)
        .map_err(|error| TheFailure(format!("the clean runner cannot be written: {error}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&temp) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = std::fs::set_permissions(&temp, perms);
        }
    }
    if let Err(first_err) = std::fs::rename(&temp, dst) {
        if dst.exists() {
            let backup = dst.with_file_name(format!(".{file_name}.{}.bak", std::process::id()));
            let _ = std::fs::remove_file(&backup);
            if std::fs::rename(dst, &backup).is_ok() {
                if let Err(err) = std::fs::rename(&temp, dst) {
                    let _ = std::fs::rename(&backup, dst);
                    let _ = std::fs::remove_file(&temp);
                    return Err(TheFailure(format!("the clean runner cannot replace '{}': {err}", dst.display())));
                }
                let _ = std::fs::remove_file(&backup);
                return Ok(dst.to_path_buf());
            }
        }
        let _ = std::fs::remove_file(&temp);
        return Err(TheFailure(format!(
            "the clean runner cannot be written: {first_err}"
        )));
    }
    Ok(dst.to_path_buf())
}

/// Safe default output path for compiling `script` when `--out` is omitted.
fn safe_target_for_script(script: &str) -> PathBuf {
    let default = the_name_of_the_executable(script);
    let source = Path::new(script);
    if paths_refer_to_same_file(source, &default) {
        let name = default
            .file_name()
            .map(|n| format!("{}.bin", n.to_string_lossy()))
            .unwrap_or_else(|| "script.bin".to_string());
        default.with_file_name(name)
    } else {
        default
    }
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

/// The script payload (with optional dialect & bundled modules) embedded in
/// the current executable, if compiled.
pub fn the_compiled_payload() -> Option<CompiledPayload> {
    let runner = std::env::current_exe().ok()?;
    the_payload_in_file(&runner)
}

/// The script that the runner carries, if it carries one.
///
/// Reads only the 33-byte tail footer in O(1) instead of slurping the entire
/// runner binary on every startup; falls through to reading the payload only
/// when the trailing marker matches.
pub fn the_compiled_script() -> Option<(String, String)> {
    the_compiled_payload().map(|p| (p.name, p.source))
}

/// Read an embedded compiled script from an executable on disk in O(1).
fn the_payload_in_file(path: &Path) -> Option<CompiledPayload> {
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
    parse_compiled_payload_full(&payload, &marker)
}

#[cfg(test)]
fn the_script_in_file(path: &Path) -> Option<(String, String)> {
    the_payload_in_file(path).map(|p| (p.name, p.source))
}

fn read_u64_le(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let end = at.checked_add(8)?;
    let raw = bytes.get(*at..end)?;
    *at = end;
    Some(u64::from_le_bytes(raw.try_into().ok()?))
}

/// Parse `[marker][name][source][optional dialect + modules]` from an exact slice.
fn parse_compiled_payload_full(payload: &[u8], marker: &[u8; 25]) -> Option<CompiledPayload> {
    if !payload.starts_with(marker) {
        return None;
    }
    let mut at = marker.len();
    let name = the_bytes_of_the_tail(payload, &mut at)?;
    let source = the_bytes_of_the_tail(payload, &mut at)?;
    if at == payload.len() {
        return Some(CompiledPayload {
            name,
            source,
            dialect: None,
            modules: Vec::new(),
        });
    }
    let dialect_raw = the_bytes_of_the_tail(payload, &mut at)?;
    let dialect = (!dialect_raw.is_empty()).then_some(dialect_raw);
    let mod_count = usize::try_from(read_u64_le(payload, &mut at)?).ok()?;
    if mod_count > 1024 {
        return None;
    }
    let mut modules = Vec::with_capacity(mod_count);
    for _ in 0..mod_count {
        let mod_name = the_bytes_of_the_tail(payload, &mut at)?;
        let mod_src = the_bytes_of_the_tail(payload, &mut at)?;
        modules.push((mod_name, mod_src));
    }
    (at == payload.len()).then_some(CompiledPayload {
        name,
        source,
        dialect,
        modules,
    })
}

/// The script that the bytes of an executable carry, if they carry one.
///
/// The answer is the source of the script and the name of the file that it
/// had: the includes are resolved against the folder of it.
pub fn the_script_in_the_bytes(bytes: &[u8]) -> Option<(String, String)> {
    the_payload_in_the_bytes(bytes).map(|p| (p.name, p.source))
}

/// Full compiled payload from raw executable bytes (used by tests and inspection).
pub fn the_payload_in_the_bytes(bytes: &[u8]) -> Option<CompiledPayload> {
    let marker = the_marker();
    if bytes.len() >= FOOTER_LEN && &bytes[bytes.len() - marker.len()..] == marker.as_slice() {
        let len_start = bytes.len() - FOOTER_LEN;
        let payload_len = u64::from_le_bytes(bytes[len_start..len_start + 8].try_into().ok()?);
        let payload_len_usize = usize::try_from(payload_len).ok()?;
        let payload_start = len_start.checked_sub(payload_len_usize)?;
        return parse_compiled_payload_full(&bytes[payload_start..len_start], &marker);
    }
    let at = bytes
        .windows(marker.len())
        .rposition(|window| window == marker)?;
    parse_compiled_payload_full(&bytes[at..], &marker)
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

    #[test]
    fn extensionless_unix_default_target_avoids_overwriting_source_and_strips_trailer() {
        let target = super::safe_target_for_script("/tmp/myscript");
        if cfg!(windows) {
            assert_eq!(target, std::path::PathBuf::from("/tmp/myscript.exe"));
        } else {
            assert_eq!(target, std::path::PathBuf::from("/tmp/myscript.bin"));
        }

        let marker = the_marker();
        let mut runner = b"ELF_OR_PE_HEADER".to_vec();
        let payload_start = runner.len();
        runner.extend_from_slice(&marker);
        super::push_len_prefixed(&mut runner, "old.ahk");
        super::push_len_prefixed(&mut runner, "MsgBox 1");
        super::push_len_prefixed(&mut runner, "v1");
        runner.extend_from_slice(&1u64.to_le_bytes());
        super::push_len_prefixed(&mut runner, "ModA");
        super::push_len_prefixed(&mut runner, "f() => 1");
        let plen = (runner.len() - payload_start) as u64;
        runner.extend_from_slice(&plen.to_le_bytes());
        runner.extend_from_slice(&marker);

        let decoded = super::the_payload_in_the_bytes(&runner).expect("full payload");
        assert_eq!(decoded.dialect.as_deref(), Some("v1"));
        assert_eq!(decoded.modules, vec![("ModA".into(), "f() => 1".into())]);

        super::strip_compiled_trailer(&mut runner);
        assert_eq!(runner, b"ELF_OR_PE_HEADER");
    }

    #[test]
    fn extract_clean_runner_strips_compiled_trailer_and_matches_original() {
        let dir = std::env::temp_dir().join(format!("ahk-extract-runner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");

        let original = b"MZ_CLEAN_RUNNER_BYTES".to_vec();
        let compiled_path = dir.join("setup.exe");
        let extracted_path = dir.join("out").join("ahk.exe");

        let marker = the_marker();
        let mut compiled = original.clone();
        let payload_start = compiled.len();
        compiled.extend_from_slice(&marker);
        super::push_len_prefixed(&mut compiled, "setup.ahk");
        super::push_len_prefixed(&mut compiled, "FileAppend \"hi\", \"*\"");
        let plen = (compiled.len() - payload_start) as u64;
        compiled.extend_from_slice(&plen.to_le_bytes());
        compiled.extend_from_slice(&marker);
        std::fs::write(&compiled_path, &compiled).expect("write compiled");

        super::extract_clean_runner(Some(&compiled_path), &extracted_path)
            .expect("extract clean runner");
        assert_eq!(std::fs::read(&extracted_path).expect("read extracted"), original);
        assert!(super::the_payload_in_file(&extracted_path).is_none());

        // Overwrite existing target cleanly and refuse self-overwrite.
        super::extract_clean_runner(Some(&compiled_path), &extracted_path)
            .expect("overwrite clean runner");
        assert!(super::extract_clean_runner(Some(&compiled_path), &compiled_path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}