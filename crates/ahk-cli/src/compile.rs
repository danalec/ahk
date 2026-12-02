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

use std::path::{Path, PathBuf};

/// The marker of a compiled script.
///
/// The bytes of it are the tail of the runner, and the name of the script
/// and the script follow them.
const THE_MARKER: &[u8] = b"\n;ahk-compiled-script-v1\n";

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
    bytes.extend_from_slice(THE_MARKER);
    bytes.extend_from_slice(&(script.len() as u64).to_le_bytes());
    bytes.extend_from_slice(script.as_bytes());
    bytes.extend_from_slice(&(source.len() as u64).to_le_bytes());
    bytes.extend_from_slice(source.as_bytes());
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
/// The answer is the source of the script and the name of the file that it
/// had: the includes are resolved against the folder of it.
pub fn the_compiled_script() -> Option<(String, String)> {
    let runner = std::env::current_exe().ok()?;
    let bytes = std::fs::read(&runner).ok()?;
    the_script_in_the_bytes(&bytes)
}

/// The script that the bytes of an executable carry, if they carry one.
///
/// The answer is the source of the script and the name of the file that it
/// had: the includes are resolved against the folder of it.
pub fn the_script_in_the_bytes(bytes: &[u8]) -> Option<(String, String)> {
    let at = bytes
        .windows(THE_MARKER.len())
        .rposition(|window| window == THE_MARKER)?;
    let mut at = at + THE_MARKER.len();
    let name = the_bytes_of_the_tail(bytes, &mut at)?;
    let source = the_bytes_of_the_tail(bytes, &mut at)?;
    Some((name, source))
}

/// The bytes of the tail, and the place that follows them.
fn the_bytes_of_the_tail(bytes: &[u8], at: &mut usize) -> Option<String> {
    let length = bytes.get(*at..*at + 8)?;
    let length = u64::from_le_bytes(length.try_into().ok()?) as usize;
    *at += 8;
    let text = bytes.get(*at..*at + length)?;
    *at += length;
    String::from_utf8(text.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::{the_script_in_the_bytes, THE_MARKER};

    /// The bytes of an executable that carries a script.
    fn the_bytes_of(name: &str, source: &str) -> Vec<u8> {
        let mut bytes = b"the runner".to_vec();
        bytes.extend_from_slice(THE_MARKER);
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
}