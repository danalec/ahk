//! The final three names of H7: resource DLL creation, in-memory binary
//! execution, and dynamic child-runner execution (`ResDllCreate`, `BinRun`,
//! `DynaRun`).
//!
//! All three live behind `--dialect=h1` and `--dialect=h2` only and are not
//! exposed in plain `v1`, `v2`, `v2.1`, or `ks` dialects.
//!
//! - `ResDllCreate(Path)` writes the 1024-byte clean-room PE32+ resource-only
//!   DLL from [`crate::h::pe_write::minimal_resource_dll`] through `Files`,
//!   returning `1` on success and `0` on failure.
//! - `BinRun(pData [, Params, ScriptParams, Hide, ExeToUse])` accepts a
//!   `Buffer`, a script memory address (or numeric-string address under `h1`),
//!   or a file path string under both `h1` and `h2`, and launches the image via
//!   `Processes::run_binary`, returning the child PID.
//! - `DynaRun(Script [, Name, Params, Exe])` pipes `Script` to a child runner
//!   via `Processes::launch_with_stdin` (defaulting to `Machine::executable`
//!   with `--dialect=h1` or `--dialect=h2`), returning the child PID.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::h::{archive, pe_write, threads};
use crate::runtime::{Runtime, RuntimeError, TypeName, Value};

/// Build a `RuntimeError` at `line`.
fn fail(reason: impl Into<String>, line: u32) -> RuntimeError {
    RuntimeError {
        message: reason.into(),
        line,
    }
}

/// Extract a required string parameter (accepting v1 numeric-to-text coercion
/// when running under `h1`, and requiring a String under `h2`).
fn required_text(
    rt: &Runtime<'_>,
    values: &[Value],
    index: usize,
    line: u32,
) -> Result<String, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Unset);
    match value {
        Value::Text(text) => Ok(text.to_string()),
        other if rt.dialect().is_the_v1() && !matches!(other, Value::Unset | Value::Skipped) => {
            Ok(other.to_text())
        }
        other => Err(RuntimeError {
            message: crate::runtime::expected_type(TypeName::String, other.type_name()),
            line,
        }),
    }
}

/// Extract an optional non-empty string parameter.
fn optional_text(values: &[Value], index: usize) -> Option<String> {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => None,
        Some(value) => {
            let text = value.to_text();
            if text.is_empty() { None } else { Some(text) }
        }
    }
}

/// Parse an optional command-line parameter string into individual arguments,
/// respecting double-quoted substrings.
fn parse_args(values: &[Value], index: usize) -> Vec<String> {
    match optional_text(values, index) {
        Some(text) => threads::the_parameters_of_a_command_line(&text),
        None => Vec::new(),
    }
}

/// Evaluate an optional boolean flag with AutoHotkey truthiness: `0`, `0.0`,
/// `""`, and `"0"` are false; non-zero numbers and other non-empty strings are
/// true.
fn optional_truth(values: &[Value], index: usize) -> bool {
    match values.get(index) {
        None | Some(Value::Unset | Value::Skipped) => false,
        Some(value) => match value.to_number() {
            Some(number) => number != 0.0,
            None => !value.to_text().is_empty(),
        },
    }
}

/// `ResDllCreate(Path)`: write a minimal 1024-byte PE32+ resource-only DLL at
/// `Path`. Returns `1` on success and `0` when the path is empty or cannot be
/// written.
pub(crate) fn res_dll_create(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let path = required_text(rt, values, 0, line)?;
    if path.is_empty() {
        return Ok(Value::Int(0));
    }
    let image = pe_write::minimal_resource_dll();
    Ok(Value::Int(i64::from(write_image(rt, &path, &image).is_ok())))
}

/// Write `image` to `path` via `Files`, always closing the handle.
fn write_image(rt: &mut Runtime<'_>, path: &str, image: &[u8]) -> Result<(), String> {
    let handle = rt.desktop().open_file(path, "w")?;
    let written = rt.desktop().write_file_at(handle, 0, image);
    let closed = rt.desktop().close_file(handle);
    let count = written?;
    closed?;
    if count != image.len() {
        return Err(format!(
            "ResDllCreate: short write ({count} of {} bytes).",
            image.len()
        ));
    }
    Ok(())
}

/// `BinRun(pData [, Params, ScriptParams, Hide, ExeToUse])`: execute an
/// in-memory binary image (from a `Buffer`, script memory address, or file
/// path) and return the spawned child PID.
pub(crate) fn bin_run(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let image = resolve_binary_data(rt, values, line)?;
    let mut arguments = parse_args(values, 1);
    arguments.extend(parse_args(values, 2));
    let hide = optional_truth(values, 3);
    let host = optional_text(values, 4);
    match rt
        .desktop()
        .run_binary(&image, &arguments, hide, host.as_deref())
    {
        Ok(pid) => Ok(Value::Int(pid as i64)),
        Err(reason) => Err(fail(reason, line)),
    }
}

/// Resolve the first parameter of `BinRun` into raw bytes.
///
/// Supports both `h1` and `h2` uniformly:
/// - `Value::Text(path)`: reads the file from `Files::read_the_bytes_of_a_file`.
///   Under `h1`, if reading as a file fails and the text is a pure integer,
///   falls back to interpreting it as a script memory address; otherwise
///   surfaces the file-read error instead of misreporting a type error.
/// - `Buffer`, `Reference`, or integer address: delegates to
///   `archive::the_memory`.
fn resolve_binary_data(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
) -> Result<Vec<u8>, RuntimeError> {
    match values.first().cloned().unwrap_or(Value::Unset) {
        Value::Text(text) if text.is_empty() => {
            Err(fail("BinRun: the path or image is empty.", line))
        }
        Value::Text(text) => match rt.desktop().read_the_bytes_of_a_file(&text) {
            Ok(bytes) => Ok(bytes),
            Err(file_err) => {
                if rt.dialect().is_the_v1() && text.trim().parse::<i64>().is_ok() {
                    let (_, bytes) = archive::the_memory(rt, values, 0, None, "BinRun", line)?;
                    Ok(bytes)
                } else {
                    Err(fail(format!("BinRun: {file_err}"), line))
                }
            }
        },
        _ => {
            let (_, bytes) = archive::the_memory(rt, values, 0, None, "BinRun", line)?;
            Ok(bytes)
        }
    }
}

/// `DynaRun(Script [, Name, Params, Exe])`: launch a child runner reading
/// `Script` from standard input and return its PID.
///
/// When `Exe` is omitted or empty, uses `Machine::executable` and prepends
/// `--dialect=h1` or `--dialect=h2` matching the calling script's dialect.
pub(crate) fn dyna_run(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let script = required_text(rt, values, 0, line)?;
    if script.is_empty() {
        return Ok(Value::Int(0));
    }
    let params = parse_args(values, 2);
    let (program, arguments) = match optional_text(values, 3) {
        Some(program) => (program, params),
        None => {
            let program = rt
                .desktop()
                .executable()
                .map_err(|reason| fail(reason, line))?;
            let gate = if rt.dialect().is_the_v1() { "h1" } else { "h2" };
            let mut arguments = Vec::with_capacity(params.len() + 1);
            arguments.push(format!("--dialect={gate}"));
            arguments.extend(params);
            (program, arguments)
        }
    };
    match rt
        .desktop()
        .launch_with_stdin(&program, &arguments, &script, "")
    {
        Ok(pid) => Ok(Value::Int(pid as i64)),
        Err(reason) => Err(fail(reason, line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_preserves_quoted_arguments() {
        let values = [Value::Text(
            "alpha \"two words\" beta".to_string().into(),
        )];
        assert_eq!(parse_args(&values, 0), vec!["alpha", "two words", "beta"]);
        assert!(parse_args(&values, 3).is_empty());
    }

    #[test]
    fn optional_truth_matches_ahk_truthiness() {
        let values = [
            Value::Int(0),
            Value::Int(1),
            Value::Float(0.0),
            Value::Float(1.5),
            Value::Text("".to_string().into()),
            Value::Text("0".to_string().into()),
            Value::Text("1".to_string().into()),
            Value::Text("hide".to_string().into()),
        ];
        assert!(!optional_truth(&values, 0));
        assert!(optional_truth(&values, 1));
        assert!(!optional_truth(&values, 2));
        assert!(optional_truth(&values, 3));
        assert!(!optional_truth(&values, 4));
        assert!(!optional_truth(&values, 5));
        assert!(optional_truth(&values, 6));
        assert!(optional_truth(&values, 7));
        assert!(!optional_truth(&values, 99));
    }
}
