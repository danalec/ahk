//! AutoIt v3.3.18.0 `#include` / `#include-once` preprocessor.
//!
//! Measured AutoIt 3.3.18.0 rules:
//! - `#include "file.au3"`: searches the directory of the current script first,
//!   then configured AutoIt Include directories.
//! - `#include <file.au3>`: searches configured AutoIt Include directories first,
//!   then the directory of the current script.
//! - `#include-once`: marks the current file so subsequent `#include` directives
//!   targeting the same canonical path are skipped cleanly.
//! - `#include` inside `;` comments or nested `#cs`..`#ce` block comments is ignored.
//! - Respects `includes::check_include_policy` for Security 3-Lite confinement.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ahk::au3::lexer::{self, Au3TokenKind};

use crate::includes::{self, Refusal};

/// Default include search directories for AutoIt `.au3` files.
pub fn default_include_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for var in ["AHK_AU3_INCLUDE_DIR", "AUTOIT_INCLUDE_DIR"] {
        if let Ok(raw) = std::env::var(var) {
            for part in std::env::split_paths(&raw) {
                if !part.as_os_str().is_empty() && part.is_dir() {
                    dirs.push(part);
                }
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let sibling = parent.join("Include");
        if sibling.is_dir() {
            dirs.push(sibling);
        }
    }
    for candidate in [
        Path::new(r"C:\Program Files (x86)\AutoIt3\Include"),
        Path::new(r"C:\Program Files\AutoIt3\Include"),
        Path::new("/mnt/c/Program Files (x86)/AutoIt3/Include"),
        Path::new("/mnt/c/Program Files/AutoIt3/Include"),
    ] {
        if candidate.is_dir() {
            dirs.push(candidate.to_path_buf());
        }
    }
    dirs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IncludeBracket {
    Quotes,
    Angles,
}

fn parse_include_arg(raw: &str) -> Option<(IncludeBracket, &str)> {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some((IncludeBracket::Quotes, inner.trim()))
    } else if let Some(inner) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        Some((IncludeBracket::Quotes, inner.trim()))
    } else if let Some(inner) = s.strip_prefix('<').and_then(|r| r.strip_suffix('>')) {
        Some((IncludeBracket::Angles, inner.trim()))
    } else if !s.is_empty() {
        Some((IncludeBracket::Quotes, s))
    } else {
        None
    }
}

fn resolve_target_path(
    bracket: IncludeBracket,
    target: &str,
    current_dir: &Path,
    include_dirs: &[PathBuf],
) -> Option<PathBuf> {
    let normalized = target.replace('\\', "/");
    let rel = Path::new(&normalized);
    if rel.is_absolute() {
        return rel.is_file().then(|| rel.to_path_buf());
    }
    let search_local = |dir: &Path| -> Option<PathBuf> {
        let p = dir.join(rel);
        p.is_file().then_some(p)
    };
    let search_std = || -> Option<PathBuf> {
        for dir in include_dirs {
            let p = dir.join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    };
    match bracket {
        IncludeBracket::Quotes => search_local(current_dir).or_else(search_std),
        IncludeBracket::Angles => search_std().or_else(|| search_local(current_dir)),
    }
}

fn canonical_key(path: &Path) -> String {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    canon.to_string_lossy().to_ascii_lowercase()
}

/// File origin entry (`(expanded_line, _unused, file_path)`) for included AutoIt sources.
pub type Au3LineFile = (u32, u32, String);
/// Line origin mapping `(start_line, end_line, original_start, file_path)`.
pub type Au3LineOrigin = (u32, u32, u32, String);
/// Expanded AutoIt source paired with its line-file and line-origin maps.
pub type ResolvedAu3Includes = (String, Vec<Au3LineFile>, Vec<Au3LineOrigin>);

/// Expand all AutoIt `#include` directives in `source`, tracking line origins.
pub fn resolve_au3_includes(
    source: &str,
    base: &Path,
    file: Option<&Path>,
) -> Result<ResolvedAu3Includes, Refusal> {
    let include_dirs = default_include_dirs();
    let mut include_once: HashSet<String> = HashSet::new();
    let mut active_stack: Vec<String> = Vec::new();
    if let Some(f) = file {
        active_stack.push(canonical_key(f));
    }
    let mut out_lines: Vec<String> = Vec::new();
    let mut line_files: Vec<(u32, u32, String)> = Vec::new();
    let mut line_origins: Vec<(u32, u32, u32, String)> = Vec::new();
    let root_name = file
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "*".to_string());

    expand_file(
        source,
        base,
        &root_name,
        &include_dirs,
        &mut include_once,
        &mut active_stack,
        &mut out_lines,
        &mut line_files,
        &mut line_origins,
        0,
    )?;

    Ok((out_lines.join("\n"), line_files, line_origins))
}

#[allow(clippy::too_many_arguments)]
fn expand_file(
    source: &str,
    current_dir: &Path,
    current_name: &str,
    include_dirs: &[PathBuf],
    include_once: &mut HashSet<String>,
    active_stack: &mut Vec<String>,
    out_lines: &mut Vec<String>,
    line_files: &mut Vec<(u32, u32, String)>,
    line_origins: &mut Vec<(u32, u32, u32, String)>,
    depth: usize,
) -> Result<(), Refusal> {
    const MAX_DEPTH: usize = 64;
    if depth > MAX_DEPTH {
        return Err(Refusal {
            message: "AutoIt #include nesting limit exceeded.".to_string(),
            line: 1,
        });
    }

    // Use the real AU3 lexer so `#include` inside `;` or nested `#cs`..`#ce` is ignored.
    let mut include_by_line: std::collections::HashMap<u32, String> =
        std::collections::HashMap::new();
    let mut has_include_once = false;
    if let Ok(tokens) = lexer::tokenize(source) {
        for tok in tokens {
            if let Au3TokenKind::Directive(name, arg) = tok.kind {
                if name.eq_ignore_ascii_case("include-once") {
                    has_include_once = true;
                } else if name.eq_ignore_ascii_case("include") {
                    include_by_line.insert(tok.line, arg);
                }
            }
        }
    }
    if has_include_once && let Some(cur_key) = active_stack.last().cloned() {
        include_once.insert(cur_key);
    }

    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let raw_lines: Vec<&str> = source.split('\n').collect();
    for (idx, raw) in raw_lines.iter().enumerate() {
        let orig_line = (idx + 1) as u32;
        let clean = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(arg) = include_by_line.get(&orig_line) {
            let Some((bracket, target)) = parse_include_arg(arg) else {
                return Err(Refusal {
                    message: format!("Error opening the file: #include {arg}"),
                    line: orig_line,
                });
            };
            let Some(resolved) = resolve_target_path(bracket, target, current_dir, include_dirs)
            else {
                return Err(Refusal {
                    message: format!("Error opening the file: \"{target}\""),
                    line: orig_line,
                });
            };
            if let Err(reason) = includes::check_include_policy(&resolved) {
                return Err(Refusal {
                    message: reason,
                    line: orig_line,
                });
            }
            let key = canonical_key(&resolved);
            if include_once.contains(&key) {
                // Already included once — keep a blank line for line-number stability.
                out_lines.push(String::new());
                continue;
            }
            if active_stack.contains(&key) {
                return Err(Refusal {
                    message: format!("Recursive #include detected: \"{}\"", resolved.display()),
                    line: orig_line,
                });
            }
            let content = includes::read_script_file(&resolved).map_err(|err| Refusal {
                message: format!("Error opening the file \"{}\": {err}", resolved.display()),
                line: orig_line,
            })?;
            let child_dir = resolved.parent().unwrap_or(current_dir);
            let child_name = resolved.to_string_lossy().into_owned();
            let start_flat = (out_lines.len() + 1) as u32;
            active_stack.push(key);
            expand_file(
                &content,
                child_dir,
                &child_name,
                include_dirs,
                include_once,
                active_stack,
                out_lines,
                line_files,
                line_origins,
                depth + 1,
            )?;
            active_stack.pop();
            let end_flat = out_lines.len() as u32;
            if end_flat >= start_flat {
                line_files.push((start_flat, end_flat, child_name));
            }
        } else {
            let flat_line = (out_lines.len() + 1) as u32;
            out_lines.push(clean.to_string());
            if let Some(last) = line_origins.last_mut()
                && last.3 == current_name
                && last.1 + 1 == flat_line
                && last.2 + (last.1 - last.0) + 1 == orig_line
            {
                last.1 = flat_line;
            } else {
                line_origins.push((flat_line, flat_line, orig_line, current_name.to_string()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_nested_includes_and_respects_include_once() {
        let dir = std::env::temp_dir().join(format!("ahk_au3_inc_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let shared = dir.join("shared.au3");
        let helper = dir.join("helper.au3");
        std::fs::write(&shared, "#include-once\nGlobal $g_shared = 1\n").unwrap();
        std::fs::write(&helper, "#include \"shared.au3\"\nGlobal $g_helper = 2\n").unwrap();

        let main = "#cs\n#include \"nonexistent.au3\"\n#ce\n#include \"shared.au3\"\n#include \"helper.au3\"\nConsoleWrite($g_shared + $g_helper)\n";
        let (expanded, _, _) = resolve_au3_includes(main, &dir, None).expect("expands");
        assert_eq!(expanded.matches("Global $g_shared = 1").count(), 1);
        assert_eq!(expanded.matches("Global $g_helper = 2").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
