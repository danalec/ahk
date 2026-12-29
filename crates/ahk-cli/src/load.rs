// SPDX-License-Identifier: AGPL-3.0-only
//! The load of a script: the includes, the modules, the libraries, the
//! dialect and the parse.
//!
//! WHY it is here and not in `main`: the runner and the MCP server both
//! load a script, and a second copy of the pipeline is a second answer to
//! the same question. The MCP answers what the runner answers -- a script
//! that the runner runs is a script that the MCP runs, and a script that
//! the runner refuses is a script that the MCP refuses -- and the two say
//! so because they read the same code.
//!
//! The pipeline is the one of the runner, in the order it runs in:
//!
//! 1. the includes of the script are put in place of the lines that ask
//!    for them;
//! 2. the dialect is the one the caller asked for, or the one the script
//!    names in its `#Requires`, or the v2 of the tree;
//! 3. the modules that the script imports are found and read, and their
//!    names are registered, so that `Mod.Func` is a function of a module
//!    and not a method of an object;
//! 4. the library of a function that the script calls and does not define
//!    is included, the way the v1 includes it;
//! 5. the script is parsed.

use std::path::{Path, PathBuf};

use ahk::dialect::{self, Dialect};
use ahk::lexer::tokenize_with_lines;

use crate::includes;
use crate::modules;

/// The refusal of the load: the words of it, and where it happened.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// The words of the refusal, the way the official writes them.
    pub message: String,
    /// The line of the script that was refused, from one.
    pub line: u32,
    /// The column of the line, when the refusal knows it.
    pub column: u32,
}

/// The load of a script: the source with the includes in it, the dialect it
/// is parsed in, the modules it imports and the statements it parses to.
pub struct TheLoad {
    /// The source with the includes and the libraries in it.
    pub source: String,
    /// The dialect the script is parsed in.
    pub dialect: &'static dyn Dialect,
    /// The modules the script imports, with the source of each.
    pub modules: Vec<modules::Module>,
    /// The directory the modules are looked for in: the directory of the
    /// file of the script, and the working directory when the script has
    /// no file. The loader of modules at run time resolves names against it.
    pub base: PathBuf,
    /// Line ranges `(start, end, path)` of inlined `#Include` files for `A_LineFile`.
    pub line_files: Vec<(u32, u32, String)>,
    /// Compressed `(flat_start, flat_end, orig_start, path)` origin map for DBGp.
    pub line_origins: Vec<(u32, u32, u32, String)>,
    /// The path of the file of the script, when the script came from one:
    /// `A_LineFile` and the title of the window of the script answer it.
    pub script_path: Option<PathBuf>,
    /// The statements of the script.
    pub statements: Vec<ahk::Node>,
}

/// The load of a script.
///
/// `base` is the directory the includes are looked for in, and `file` is
/// the file of the script, when it has one: an include of a script that
/// comes from a file is looked for beside the file, and not in the
/// working directory of the process.
///
/// `asked` is the dialect the caller named, and `None` when the caller
/// named none: the script may name one in its `#Requires`, and the v2 of
/// the tree is the one of a script that names none.
/// Whether a script path carries the `.au3` extension (AutoIt v3).
pub fn is_au3_path(file: Option<&Path>) -> bool {
    file.and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("au3"))
}

pub fn the_load(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    asked: Option<&'static dyn Dialect>,
) -> Result<TheLoad, Refusal> {
    // Auto-select AutoIt v3 when `--dialect` was not given and the file has `.au3`.
    let asked = asked.or_else(|| is_au3_path(file).then(dialect::au3));
    if asked.is_some_and(|d| d.id().is_au3()) {
        let dialect = dialect::au3();
        let (expanded, line_files, line_origins) =
            crate::au3_includes::resolve_au3_includes(source, base, file).map_err(|r| Refusal {
                message: r.message,
                line: r.line,
                column: 0,
            })?;
        let statements = ahk::parse_with(&expanded, dialect).map_err(|error| Refusal {
            message: error.message,
            line: error.line,
            column: error.column,
        })?;
        return Ok(TheLoad {
            source: expanded,
            dialect,
            modules: Vec::new(),
            base: base.to_path_buf(),
            script_path: file.map(|file| file.to_path_buf()),
            line_files,
            line_origins,
            statements,
        });
    }
    // The dialect that the resolution of the includes speaks: the one the
    // caller asked for, or the one the script names in its `#Requires`, or
    // the v2 of the tree. The dialect of the parse is the one of the
    // source with the includes in it, and it is asked for below.
    let dialect_of_the_includes = asked
        .or_else(|| dialect::the_dialect_of_the_source(source))
        .unwrap_or_else(dialect::v2);
    let (source, mut line_files, mut line_origins) = includes::resolve_includes_with_origins(
        source,
        base,
        file,
        &mut Vec::new(),
        dialect_of_the_includes,
    )
    .map_err(|refusal| Refusal {
        message: refusal.message,
        line: refusal.line,
        column: 0,
    })?;

    // The dialect of the script: the one the caller asked for, or the one
    // the script names in its `#Requires`, or the v2 of the tree. When no
    // `#Include` files were inlined, the source did not change so the dialect
    // already resolved above is identical.
    let dialect = if asked.is_some() || line_files.is_empty() {
        dialect_of_the_includes
    } else {
        dialect::the_dialect_of_the_source(&source).unwrap_or_else(dialect::v2)
    };

    // The modules the script imports are found and read here, the way the
    // includes are: the language crate has no disk. The search path begins
    // with the directory of the script, and the `Lib` beside it is the
    // library of the machine, the same one `#Include <name>` uses.
    let search_path = the_search_path(base);
    let modules = modules::resolve_modules(&source, base, &search_path, dialect).map_err(
        |refusal| Refusal {
            message: refusal.message,
            line: refusal.line,
            column: 0,
        },
    )?;

    // The parser needs the names of the modules before it reads the
    // script: a name written `Mod.Func` is a reference to the function of
    // the module, and not a method of an object. The registry is cleared
    // first, so that a run does not see the modules of the one before it.
    ahk::modules::clear();
    for module in &modules {
        ahk::modules::register(&module.name);
    }

    // The v1 includes the library of a function the script calls but does
    // not define: the `Lib\FuncName.ahk` of the script, of the documents
    // or of the interpreter. The `BarChart` of a script of the v1 is
    // the `Lib\BarChart.ahk` that no `#Include` names.
    //
    // The tokens of the source come with it: the source is read once, and
    // the parse of the whole script reads the tokens of it instead of
    // reading the source again.
    let (source, prepared) = if dialect.is_the_v1() {
        include_the_function_libraries(
            source,
            base,
            dialect,
            Some((&mut line_files, &mut line_origins)),
        )
    } else {
        (source, None)
    };

    let statements = match prepared {
        Some(prepared) => prepared.finish(),
        None => ahk::parse_with(&source, dialect),
    }
    .map_err(|error| Refusal {
        message: error.message,
        line: error.line,
        column: error.column,
    })?;

    Ok(TheLoad {
        source,
        dialect,
        modules,
        base: base.to_path_buf(),
        script_path: file.map(|file| file.to_path_buf()),
        line_files,
        line_origins,
        statements,
    })
}

/// The source of a script with the includes and the libraries in it.
///
/// WHY it is here and not in the MCP: the v1 of the reference runs a copy
/// of the script in a temporary directory, and the includes of the file
/// are not beside the copy -- the v1 would refuse the include of a file
/// that is there. The tree resolves them, and the v1 gets the same script
/// the tree answered.
///
/// A script that does not resolve is the script as it was sent: the
/// refusal of the load is the answer of the tree, and the v1 answers
/// about the script it is given.
pub fn the_source_with_the_includes_and_the_libraries(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    asked: Option<&'static dyn Dialect>,
) -> String {
    let asked = asked.or_else(|| is_au3_path(file).then(dialect::au3));
    if asked.is_some_and(|d| d.id().is_au3()) {
        return crate::au3_includes::resolve_au3_includes(source, base, file)
            .map(|(s, _, _)| s)
            .unwrap_or_else(|_| source.to_string());
    }
    let dialect_of_the_includes = asked
        .or_else(|| dialect::the_dialect_of_the_source(source))
        .unwrap_or_else(dialect::v2);
    let source = includes::resolve_includes(
        source,
        base,
        file,
        &mut Vec::new(),
        dialect_of_the_includes,
    )
    .unwrap_or_else(|_| source.to_string());
    let dialect = asked
        .or_else(|| dialect::the_dialect_of_the_source(&source))
        .unwrap_or_else(dialect::v2);
    let (source, _lexed) = if dialect.is_the_v1() {
        include_the_function_libraries(source, base, dialect, None)
    } else {
        (source, None)
    };
    source
}

/// The loader of modules at run time, for a script of this directory.
///
/// The `Module.Import` of the `ks` dialect asks the runtime for a module
/// while the script runs; the runtime asks this loader, and the loader
/// resolves the name the way the `#Import` of the load does. The language
/// crate does no I/O: this is the disk it is given.
pub fn the_module_loader(base: &Path, dialect: &'static dyn Dialect) -> ahk::runtime::ModuleLoader {
    let base = base.to_path_buf();
    let search_path = the_search_path(&base);
    Box::new(move |name: &str| {
        match crate::modules::resolve_one(name, &base, &search_path, dialect) {
            Ok(Some(module)) => Ok(Some((module.name, module.source))),
            Ok(None) => Ok(None),
            Err(refusal) => Err(refusal.message),
        }
    })
}

/// The directories the modules of a script are looked for in.
///
/// The `Lib` beside the script is the library of the machine, and the one
/// of the documents and the one of the interpreter are the libraries of
/// the machines that installed them.
fn the_search_path(base: &Path) -> Vec<PathBuf> {
    let mut search_path = vec![base.join("Lib")];
    if let Ok(home) = std::env::var("USERPROFILE") {
        search_path.push(PathBuf::from(home).join("Documents\\AutoHotkey\\Lib"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(directory) = exe.parent() {
            search_path.push(directory.join("Lib"));
        }
    search_path
}

/// The libraries of the functions the script calls but does not define.
///
/// The v1 searches the `Lib` folder for the `FuncName.ahk` of a call that
/// has no function, and includes it. The runner does the same: it reads
/// the names the parse leaves undefined, includes the library of each,
/// and reads again until no new library is found.
///
/// The source comes back with the tokens of it: the source is lexed once
/// for the names, and the parse of the whole script reads the tokens
/// instead of reading the source again. The tokens are `None` when the
/// source does not lex -- the parse of the whole script is the one that
/// says so -- and when the loop ends without a library to add.
fn include_the_function_libraries(
    mut source: String,
    base: &Path,
    dialect: &'static dyn Dialect,
    mut line_meta: Option<(&mut includes::LineFileSpans, &mut includes::LineOriginMap)>,
) -> (String, Option<ahk::parser::PreparedV1Parse>) {
    let script_dir = includes::absolute_dir(base);
    let lib_roots = includes::the_library_roots(&script_dir);
    let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    let mut source_newlines = if line_meta.is_some() {
        source.bytes().filter(|&b| b == b'\n').count() as u32
    } else {
        0
    };
    for _ in 0..64 {
        // The names the script calls but does not define. The source is
        // lexed and parsed once here, and the prepared parse state is reused
        // when no more libraries are needed.
        let (missing, prepared) = match tokenize_with_lines(&source, dialect) {
            Ok((lexed, merged_lines)) => {
                let (missing, prepared) = ahk::parser::prepare_v1_with_lines(
                    &source,
                    lexed,
                    merged_lines,
                    dialect,
                );
                (missing, Some(prepared))
            }
            // The source does not lex: there is no name to look for, and
            // the parse of the whole script is the one that says so.
            Err(_) => (Vec::new(), None),
        };
        let mut added = false;
        for name in missing {
            let Some(path) = includes::find_library_in_roots(&name, &lib_roots) else {
                continue;
            };
            let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
            if seen.contains(&canon) {
                continue;
            }
            let Ok(text) = includes::read_script_file(&path) else {
                seen.insert(canon);
                continue;
            };
            let directory = path.parent().unwrap_or(Path::new(".")).to_path_buf();
            let (resolved, lib_spans, lib_origins) = includes::resolve_includes_with_origins(
                &text,
                &directory,
                Some(&path),
                &mut Vec::new(),
                dialect,
            )
            .unwrap_or_else(|_| (text, Vec::new(), Vec::new()));
            source.push('\n');
            source_newlines += 1;
            if let Some((ref mut line_files, ref mut line_origins)) = line_meta {
                let offset = source_newlines;
                let resolved_newlines = resolved.bytes().filter(|&b| b == b'\n').count() as u32;
                let added_lines = resolved_newlines + 1;
                let clean_path = includes::clean_origin_path(&canon);
                for (s, e, p) in lib_spans {
                    line_files.push((s + offset, e + offset, p));
                }
                line_files.push((offset + 1, offset + added_lines, clean_path));
                for (s, e, orig, p) in lib_origins {
                    line_origins.push((s + offset, e + offset, orig, p));
                }
                source_newlines += resolved_newlines;
            }
            seen.insert(canon);
            source.push_str(&resolved);
            added = true;
        }
        if !added {
            // The source is the one the prepared parse was built from.
            return (source, prepared);
        }
    }
    // The loop ended with the source changed: the parse of the whole script
    // reads the source again.
    (source, None)
}
