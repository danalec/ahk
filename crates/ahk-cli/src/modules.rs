//! The modules a script imports, and the files they are read from.
//!
//! The v2.1 names a module with `#Module Name` and imports one with
//! `#Import Name`. The resolution of the file is the work of the runner,
//! the same way the resolution of an `#Include` is: the language crate
//! does no I/O, and the runner is the one that has a disk.
//!
//! The search order is the one of v2.1-alpha.39
//! (`source/script_module.cpp`, `FindIncludeFileIndex`): in each directory,
//! try the name as written, then `Name\__Init.ahk` when the name is a
//! directory, then `Name.ahk`. The directories are the directory of the
//! file that asks for the module, and then the search path of the script.
//!
//! A module that is already loaded is not read twice: the same name in two
//! imports is one file and one execution.
//!
//! The directives are found with the lexer and not with a scan of the
//! lines: the lexer knows the comments, and a `#Import` inside a comment
//! is not a directive at all.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use ahk::dialect::Dialect;
use ahk::lexer::{Token, TokenKind, tokenize_with_lines};

/// The refusal of a module: the words of it, and the line that asked.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// The words of the refusal.
    pub message: String,
    /// The line of the directive, from one.
    pub line: u32,
}

/// A module that was found and read.
#[derive(Debug, Clone)]
pub struct Module {
    /// The name the script imported.
    pub name: String,
    /// The source of the file, with the includes in it already resolved.
    pub source: String,
    /// The path of the file, for the notes of the run.
    pub path: PathBuf,
}

/// An `#Import` as the runner reads it: the name or path to look for, the
/// name the module is bound under when the script gives one, and the line.
#[derive(Debug, Clone, PartialEq)]
struct FoundImport {
    lookup: String,
    bound: Option<String>,
    path: Option<String>,
    line: u32,
}

/// The imports of a source, with the line of each one.
///
/// The `Export` of `#Import Export Name {*}` is a keyword and not the name
/// of a module: the name follows it (alpha.17, `script_module.cpp`). A text
/// argument may carry a path and a name, `"file:mod"` (alpha.24).
/// Extract `#Import` directives from an already-lexed token stream.
fn extract_imports_from_tokens(
    tokens: &[Token],
    dialect: &'static dyn Dialect,
) -> Vec<FoundImport> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < tokens.len() {
        let token: &Token = &tokens[at];
        if token.kind == TokenKind::Directive && token.value.eq_ignore_ascii_case("import")
            && let Some(next) = tokens.get(at + 1)
                && next.line == token.line
                    && matches!(next.kind, TokenKind::Name | TokenKind::String)
                {
                    let mut rest = next.value.trim_start();
                    // Strip optional `Export` modifier before resolving quotes so
                    // quoted paths with spaces or `{` are preserved intact.
                    if dialect.a_module_may_reexport_names()
                        && rest.get(..6).is_some_and(|h| h.eq_ignore_ascii_case("export"))
                        && rest[6..].chars().next().is_some_and(char::is_whitespace)
                    {
                        rest = rest[6..].trim_start();
                    }
                    let (spec, quoted) =
                        if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
                            let inner = &rest[q.len_utf8()..];
                            let Some(end) = inner.find(q) else {
                                at += 1;
                                continue;
                            };
                            (&inner[..end], true)
                        } else {
                            let argument = rest.split('{').next().unwrap_or_default().trim();
                            (argument.split_whitespace().next().unwrap_or_default(), false)
                        };
                    if spec.is_empty() {
                        at += 1;
                        continue;
                    }
                    let (path, bound) = if quoted || spec.contains(':') {
                        let (path, bound) = ahk::modules::the_file_and_the_module_of(spec);
                        (Some(path), bound)
                    } else {
                        (None, None)
                    };
                    let lookup = path.clone().unwrap_or_else(|| spec.to_string());
                    out.push(FoundImport {
                        lookup,
                        bound,
                        path,
                        line: token.line,
                    });
                }
        at += 1;
    }
    out
}

/// Extract `#Module` names from an already-lexed token stream.
fn extract_inline_modules_from_tokens(tokens: &[Token]) -> Vec<String> {
    let mut names = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::Directive
            && token.value.eq_ignore_ascii_case("module")
            && let Some(next) = tokens.get(at + 1)
            && next.line == token.line
            && matches!(next.kind, TokenKind::Name | TokenKind::String)
        {
            let name = next.value.trim_matches(['"', '\'']).to_string();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

/// Scan a script for both inline `#Module` declarations and `#Import`s in a
/// single lexer pass.
fn scan_module_directives(
    source: &str,
    dialect: &'static dyn Dialect,
    want_imports: bool,
) -> (Vec<String>, Vec<FoundImport>) {
    let has_module = crate::includes::contains_ascii_case(source, b"#module");
    let has_import = want_imports && crate::includes::contains_ascii_case(source, b"#import");
    if !has_module && !has_import {
        return (Vec::new(), Vec::new());
    }
    let Ok((tokens, _)) = tokenize_with_lines(source, dialect) else {
        return (Vec::new(), Vec::new());
    };
    let inline = if has_module {
        extract_inline_modules_from_tokens(&tokens)
    } else {
        Vec::new()
    };
    let imports = if has_import {
        extract_imports_from_tokens(&tokens, dialect)
    } else {
        Vec::new()
    };
    (inline, imports)
}

fn the_imports_of(source: &str, dialect: &'static dyn Dialect) -> Vec<FoundImport> {
    if !crate::includes::contains_ascii_case(source, b"#import") {
        return Vec::new();
    }
    let Ok((tokens, _)) = tokenize_with_lines(source, dialect) else {
        return Vec::new();
    };
    extract_imports_from_tokens(&tokens, dialect)
}

/// The name of a file, without its folder, as a module name.
fn the_module_of_a_file(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The files a module name may name, in the order of the alpha.
fn the_candidates_of(directory: &Path, name: &str) -> Vec<PathBuf> {
    let plain = directory.join(name);
    vec![
        plain.clone(),
        plain.join("__Init.ahk"),
        directory.join(format!("{name}.ahk")),
    ]
}

/// Whether a path is a file the runner can read as a module.
fn is_a_file(path: &Path) -> bool {
    path.is_file()
}

/// Find the file of a module name in one of the directories.
fn find_in(directories: &[PathBuf], name: &str) -> Option<PathBuf> {
    for directory in directories {
        for candidate in the_candidates_of(directory, name) {
            if crate::includes::check_include_policy(&candidate).is_ok() && is_a_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Find the file a quoted `#Import` names, relative to the script's
/// directory and then to each directory of the search path.
fn find_a_file(directories: &[PathBuf], name: &str) -> Option<PathBuf> {
    let given = PathBuf::from(name);
    if given.is_absolute() {
        return (crate::includes::check_include_policy(&given).is_ok() && is_a_file(&given))
            .then_some(given);
    }
    directories
        .iter()
        .map(|directory| directory.join(&given))
        .find(|candidate| {
            crate::includes::check_include_policy(candidate).is_ok() && is_a_file(candidate)
        })
}

/// Resolve every `#Import` of a source, and read the files.
///
/// `base` is the directory of the script that asks; the module search path
/// is the one of the tree, and `dialect` is the one the script speaks.
pub fn resolve_modules(
    source: &str,
    base: &Path,
    search_path: &[PathBuf],
    dialect: &'static dyn Dialect,
) -> Result<Vec<Module>, Refusal> {
    let mut directories = vec![base.to_path_buf()];
    directories.extend(search_path.iter().cloned());
    let mut modules: Vec<Module> = Vec::new();
    let mut pending: VecDeque<FoundImport> = the_imports_of(source, dialect).into();
    if pending.is_empty() {
        return Ok(modules);
    }
    let mut inline_modules = the_inline_modules_of(source, dialect);
    while let Some(found) = pending.pop_front() {
        let inline_name = found
            .bound
            .as_deref()
            .unwrap_or(&found.lookup)
            .to_string();
        if found.lookup.eq_ignore_ascii_case("AHK")
            || (dialect.is_keysharp() && found.lookup.eq_ignore_ascii_case("KS"))
            || found.lookup.eq_ignore_ascii_case("__Main")
            || inline_modules
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&found.lookup) || name.eq_ignore_ascii_case(&inline_name))
        {
            continue;
        }
        let wanted = found.bound.as_deref().unwrap_or(&found.lookup);
        if modules
            .iter()
            .any(|module| module.name.eq_ignore_ascii_case(wanted))
        {
            continue;
        }
        let path = match &found.path {
            Some(path) => find_a_file(&directories, path),
            None => find_in(&directories, &found.lookup),
        }
        .ok_or_else(|| Refusal {
            // Measured on the binary of v2.1-alpha.39: the refusal of an import
            // that is not there is `Module not found`, and it does not carry
            // the name of the lookup.
            message: "Module not found".to_string(),
            line: found.line,
        })?;
        let raw_source = crate::includes::read_script_file(&path).map_err(|_| Refusal {
            message: "Module not found".to_string(),
            line: found.line,
        })?;
        let module_dir = path.parent().unwrap_or(base);
        let file_source = crate::includes::resolve_includes(
            &raw_source,
            module_dir,
            Some(&path),
            &mut Vec::new(),
            dialect,
        )
        .map_err(|refusal| Refusal {
            message: refusal.message,
            line: found.line,
        })?;
        // A module that re-exports names imports another one. The runner
        // reads that file too, so the runtime can find the names when the
        // first module passes them on. The queue keeps a cycle harmless.
        let (file_inline, file_imports) = scan_module_directives(
            &file_source,
            dialect,
            dialect.a_module_may_reexport_names(),
        );
        let first_inline_name = file_inline.first().cloned();
        inline_modules.extend(file_inline);
        if dialect.a_module_may_reexport_names() {
            for inner in file_imports {
                let inner_name = inner.bound.as_deref().unwrap_or(&inner.lookup);
                if !modules
                    .iter()
                    .any(|module| module.name.eq_ignore_ascii_case(inner_name))
                    && !pending.iter().any(|held| {
                        held.bound
                            .as_deref()
                            .unwrap_or(&held.lookup)
                            .eq_ignore_ascii_case(inner_name)
                    })
                {
                    pending.push_back(inner);
                }
            }
        }
        // A module file may name itself with `#Module`: that is the name
        // other scripts import, and it need not be the name of the file. An
        // explicit name after the colon of a file path wins over both.
        //
        // WHY a file that is imported without a name is bound under the
        // name of the file: it is the rule of the official (alpha.24), and
        // the runtime looks the module under the same name.
        let name = found.bound.clone().unwrap_or_else(|| {
            if found.path.is_some() {
                the_module_of_a_file(&path)
            } else {
                first_inline_name.unwrap_or_else(|| the_module_of_a_file(&path))
            }
        });
        modules.push(Module {
            name,
            source: file_source,
            path,
        });
    }
    Ok(modules)
}

/// Resolve one module name at run time: the `Module.Import` of the `ks`
/// dialect asks for it while the script runs, and the runner is the one
/// that has a disk.
///
/// The search is the one of the `#Import` of the load: the directory of
/// the script, then the search path; a name is tried as written, then as
/// `Name\__Init.ahk`, then as `Name.ahk`. A `file:mod` specifier names a
/// file and the name it binds. `None` means no file answers the name; a
/// file that cannot be read or resolved is the refusal of the import.
pub fn resolve_one(
    name: &str,
    base: &Path,
    search_path: &[PathBuf],
    dialect: &'static dyn Dialect,
) -> Result<Option<Module>, Refusal> {
    let trimmed = name.trim().trim_matches(['"', '\'']);
    if trimmed.is_empty() {
        return Ok(None);
    }
    let mut directories = vec![base.to_path_buf()];
    directories.extend(search_path.iter().cloned());
    let found = if trimmed.contains(':') {
        let (file, bound) = ahk::modules::the_file_and_the_module_of(trimmed);
        find_a_file(&directories, &file).map(|path| (path, bound))
    } else {
        find_in(&directories, trimmed).map(|path| (path, None))
    };
    let Some((path, bound)) = found else {
        return Ok(None);
    };
    let raw_source = crate::includes::read_script_file(&path).map_err(|_| Refusal {
        message: "Module not found".to_string(),
        line: 0,
    })?;
    let module_dir = path.parent().unwrap_or(base);
    let file_source = crate::includes::resolve_includes(
        &raw_source,
        module_dir,
        Some(&path),
        &mut Vec::new(),
        dialect,
    )
    .map_err(|refusal| Refusal {
        message: refusal.message,
        line: 0,
    })?;
    // The name the module is bound under: the one after the colon, the one
    // the file declares with `#Module`, and the name of the file otherwise
    // -- the rule of the load.
    let first_inline_name = the_inline_modules_of(&file_source, dialect)
        .into_iter()
        .next();
    let name = bound.unwrap_or_else(|| {
        first_inline_name.unwrap_or_else(|| the_module_of_a_file(&path))
    });
    Ok(Some(Module {
        name,
        source: file_source,
        path,
    }))
}

/// All module names declared inline with `#Module <Name>` in `source`.
fn the_inline_modules_of(source: &str, dialect: &'static dyn Dialect) -> Vec<String> {
    if !crate::includes::contains_ascii_case(source, b"#module") {
        return Vec::new();
    }
    let Ok((tokens, _)) = tokenize_with_lines(source, dialect) else {
        return Vec::new();
    };
    extract_inline_modules_from_tokens(&tokens)
}

/// The name a module file declares with `#Module`, when it declares one.
#[cfg(test)]
fn the_module_name_of(source: &str, dialect: &'static dyn Dialect) -> Option<String> {
    the_inline_modules_of(source, dialect).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::{find_in, the_imports_of, the_module_name_of, FoundImport};
    use std::path::PathBuf;

    #[test]
    fn the_imports_are_found_with_the_lexer_and_know_their_line() {
        let source = concat!(
            "#Import MyMod\n",
            "; #Import NotAModule\n",
            "MsgBox \"#Import NotAText\"\n",
            "#Import Other\n",
        );
        let imports = the_imports_of(source, ahk::dialect::v2_1());
        assert_eq!(
            imports,
            vec![
                FoundImport { lookup: "MyMod".into(), bound: None, path: None, line: 1 },
                FoundImport { lookup: "Other".into(), bound: None, path: None, line: 4 },
            ]
        );
    }

    #[test]
    fn the_export_keyword_names_the_module_that_follows_it() {
        let source = "#Import Export Base {*}\n";
        assert_eq!(
            the_imports_of(source, ahk::dialect::v2_1()),
            vec![FoundImport {
                lookup: "Base".into(),
                bound: None,
                path: None,
                line: 1,
            }]
        );
        // The v2 has no module directives: the lexer refuses the line and
        // there is no module for the runner to read.
        assert!(the_imports_of(source, ahk::dialect::v2()).is_empty());
    }

    #[test]
    fn a_quoted_import_names_the_file_and_the_module_it_binds() {
        let source = "#Import \"helpers.ahk:mod\"\n";
        assert_eq!(
            the_imports_of(source, ahk::dialect::v2_1()),
            vec![FoundImport {
                lookup: "helpers.ahk".into(),
                bound: Some("mod".into()),
                path: Some("helpers.ahk".into()),
                line: 1,
            }]
        );
    }

    #[test]
    fn a_module_file_declares_its_name() {
        let source = "#Module Other\nMsgBox 1\n";
        assert_eq!(
            the_module_name_of(source, ahk::dialect::v2_1()),
            Some("Other".to_string())
        );
    }

    #[test]
    fn the_search_order_is_the_one_of_the_alpha() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/modules/search");
        let found = find_in(std::slice::from_ref(&root), "Thing")
            .expect("the module is on the search path");
        assert!(found.ends_with("Thing.ahk"), "found {}", found.display());
        let found = find_in(&[root], "Folder").expect("the folder has an init");
        assert!(
            found.ends_with("Folder/__Init.ahk"),
            "found {}",
            found.display()
        );
    }

    #[test]
    fn builtin_ahk_and_main_modules_resolve_without_disk_lookup() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let source = "#Import AHK {MsgBox as RealMsgBox}\n#Import __Main\n";
        let resolved = super::resolve_modules(source, &root, &[], ahk::dialect::v2_1())
            .expect("built-in AHK and __Main modules resolve cleanly");
        assert!(resolved.is_empty());
    }

    #[test]
    fn inline_module_declarations_resolve_without_disk_lookup() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let source = "#Import Worker {Wipe}\nWipe()\n#Module Worker\n";
        let resolved = super::resolve_modules(source, &root, &[], ahk::dialect::v2_1())
            .expect("inline #Module resolves without Module not found");
        assert!(resolved.is_empty());
    }

    #[test]
    fn the_imports_do_not_hang_on_braced_from_import() {
        let source = "#Import {MsgBox as RealMsgBox} from AHK\n";
        assert!(the_imports_of(source, ahk::dialect::v2_1()).is_empty());
    }

    #[test]
    fn exported_quoted_import_with_spaces_and_braces_parses_path() {
        let source = "#Import Export \"dir with space/m {1}.ahk\" { Foo }\n";
        let imports = the_imports_of(source, ahk::dialect::v2_1());
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].lookup, "dir with space/m {1}.ahk");
        assert_eq!(
            imports[0].path.as_deref(),
            Some("dir with space/m {1}.ahk")
        );
    }

    #[test]
    fn module_policy_returns_uniform_not_found_without_path_oracle() {
        let root = std::env::temp_dir().join(format!(
            "ahk-module-policy-root-{}-{}",
            std::process::id(),
            line!()
        ));
        let outside = std::env::temp_dir().join(format!(
            "ahk-module-policy-out-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&root).expect("root");
        std::fs::create_dir_all(&outside).expect("outside");
        let real_outside = outside.join("real.ahk");
        let missing_outside = outside.join("missing.ahk");
        std::fs::write(&real_outside, "x := 1\n").expect("write real");

        crate::includes::with_include_policy(
            crate::includes::IncludePolicy::ConfineTo(root.clone()),
            || {
                let err_real = super::resolve_modules(
                    &format!("#Import \"{}\"\n", real_outside.display()),
                    &root,
                    &[],
                    ahk::dialect::v2_1(),
                )
                .unwrap_err();
                let err_miss = super::resolve_modules(
                    &format!("#Import \"{}\"\n", missing_outside.display()),
                    &root,
                    &[],
                    ahk::dialect::v2_1(),
                )
                .unwrap_err();
                assert_eq!(err_real.message, "Module not found");
                assert_eq!(err_miss.message, "Module not found");
            },
        );

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
