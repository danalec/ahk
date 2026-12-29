//! The includes of a script: the files it asks for, and the refusals of them.
//!
//! The includes are resolved before the script is parsed, and the resolution
//! is one and the same for the runner and for the MCP: the two share this
//! module, and a script that the runner refuses is a script that the MCP
//! refuses too.
//!
//! The includes are found with the lexer of the tree, and not with a scan of
//! the lines: the lexer knows the comments, and an `#Include` that is inside
//! one is not a directive at all.
//!
//! Measured on the binary of the v2.0.33: a script that has an `#Include`
//! inside a `/* ... */` block loads, and the `#Include` of the block is of
//! no account. A script that asks for a library that is not there is refused
//! with "Script library not found." and the line of the directive after it,
//! and a script that asks for a file that is not there is refused with
//! `#Include file "<the path as it was written>" cannot be opened.`

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ahk::dialect::Dialect;
use ahk::lexer::{Token, TokenKind, tokenize_with_lines};

/// Containment policy for `read_script_file` during `#Include` resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IncludePolicy {
    AllowAll,
    DenyAll,
    ConfineTo(PathBuf),
}

thread_local! {
    static INCLUDE_POLICY: RefCell<IncludePolicy> = const { RefCell::new(IncludePolicy::AllowAll) };
}

struct IncludePolicyGuard {
    prev: IncludePolicy,
}

impl Drop for IncludePolicyGuard {
    fn drop(&mut self) {
        INCLUDE_POLICY.with(|cell| {
            *cell.borrow_mut() = std::mem::replace(&mut self.prev, IncludePolicy::AllowAll);
        });
    }
}

/// Runs `f` with `policy` active on the current thread (always restored on exit/panic).
pub fn with_include_policy<T>(policy: IncludePolicy, f: impl FnOnce() -> T) -> T {
    let prev = INCLUDE_POLICY.with(|cell| std::mem::replace(&mut *cell.borrow_mut(), policy));
    let _guard = IncludePolicyGuard { prev };
    f()
}

/// Check active `IncludePolicy` without revealing canonical host paths or
/// allowing traversal outside `ConfineTo` roots even for uncanonicalizable targets.
pub(crate) fn check_include_policy(path: &Path) -> Result<(), String> {
    let policy = INCLUDE_POLICY.with(|cell| cell.borrow().clone());
    match policy {
        IncludePolicy::AllowAll => Ok(()),
        IncludePolicy::DenyAll => Err("#Include is disabled by AHK_MCP_NO_INCLUDE".to_string()),
        IncludePolicy::ConfineTo(ref root) => {
            if path_is_within_root(root, path) {
                Ok(())
            } else {
                Err("#Include path escapes allowed root directory".to_string())
            }
        }
    }
}

pub(crate) fn is_deny_all_policy() -> bool {
    INCLUDE_POLICY.with(|cell| matches!(*cell.borrow(), IncludePolicy::DenyAll))
}

fn path_is_within_root(root: &Path, target: &Path) -> bool {
    let Ok(canon_root) = root.canonicalize() else {
        return false;
    };
    let Ok(canon_target) = target.canonicalize() else {
        return false;
    };
    #[cfg(windows)]
    {
        let r = clean_origin_path(&canon_root).to_ascii_lowercase();
        let t = clean_origin_path(&canon_target).to_ascii_lowercase();
        let r_trimmed = r.trim_end_matches(['\\', '/']);
        t == r_trimmed
            || (t.starts_with(r_trimmed)
                && t.as_bytes()
                    .get(r_trimmed.len())
                    .is_some_and(|&b| b == b'\\' || b == b'/'))
    }
    #[cfg(not(windows))]
    {
        canon_target.starts_with(&canon_root)
    }
}

/// The refusal of an include: the words of it, and the line it is in.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// The words of the refusal, the way the official writes them.
    pub message: String,
    /// The line of the `#Include` that asked for it, from one.
    pub line: u32,
}

/// The source with the includes put in place of the lines that ask for
/// them.
///
/// A `#Include "path"` line is replaced by the text of the file, and the
/// path is taken from the directory of the file that asks for it. An
/// include that is already in the tree is not put in twice; the
/// `#IncludeAgain` line puts its file in every time it asks for it, which
/// is the difference between the two directives.
///
/// The nesting is counted: a file that includes itself, or a group of files
/// that include one another, is refused with the reason instead of making
/// the runner recurse until the stack is gone.
pub fn resolve_includes(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    seen: &mut Vec<PathBuf>,
    dialect: &'static dyn Dialect,
) -> Result<String, Refusal> {
    resolve_includes_with_files(source, base, file, seen, dialect).map(|(resolved, _)| resolved)
}

/// Merged 1-based `(start_line, end_line, path)` spans for inlined `#Include` files.
pub type LineFileSpans = Vec<(u32, u32, String)>;

/// Sorted, compressed 1-based `(flat_start, flat_end, orig_start, path)` spans
/// mapping flattened source line numbers back to `(original_file, original_line)`.
pub type LineOriginMap = Vec<(u32, u32, u32, String)>;

/// Strip Windows verbatim prefix (`\\?\`) so origin paths match DBGp `file://` URIs cleanly.
pub(crate) fn clean_origin_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

/// Normalize a canonical path into a lookup key for O(1) duplicate include checks.
#[inline]
fn seen_key(path: &Path) -> String {
    #[cfg(windows)]
    {
        path.to_string_lossy().to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        path.to_string_lossy().into_owned()
    }
}

/// Like [`resolve_includes`], also returning `(start_line, end_line, path)`
/// spans (innermost first) for each inlined `#Include` file so `A_LineFile`
/// resolves to the included file's path at runtime.
pub fn resolve_includes_with_files(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    seen: &mut Vec<PathBuf>,
    dialect: &'static dyn Dialect,
) -> Result<(String, LineFileSpans), Refusal> {
    resolve_includes_with_origins(source, base, file, seen, dialect)
        .map(|(resolved, file_spans, _)| (resolved, file_spans))
}

/// Like [`resolve_includes_with_files`], also returning a compressed
/// [`LineOriginMap`] mapping every emitted flattened line back to its original
/// `(file, line)` across the main script and all nested `#Include`s.
pub fn resolve_includes_with_origins(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    seen: &mut Vec<PathBuf>,
    dialect: &'static dyn Dialect,
) -> Result<(String, LineFileSpans, LineOriginMap), Refusal> {
    let mut seen_keys: HashSet<String> = seen.iter().map(|p| seen_key(p)).collect();
    if let Some(root_file) = file {
        let canonical = root_file
            .canonicalize()
            .unwrap_or_else(|_| root_file.to_path_buf());
        let key = seen_key(&canonical);
        if seen_keys.insert(key) {
            seen.push(canonical);
        }
    }
    let mut context = TheResolution {
        script_dir: absolute_dir(base),
        offset: 0,
        requirements: Vec::new(),
        file_spans: Vec::new(),
        line_origins: Vec::new(),
        seen_keys,
    };
    let mut source = resolve_includes_at(source, base, file, seen, 0, dialect, &mut context)?;
    // The tree inlines includes before the parse, so a `#Requires` of an
    // included file would otherwise be a directive at the top of the main
    // module. The v2.1 says it never sets the compatibility mode of that
    // module (alpha.34). The lines of those directives go into a comment
    // at the end, where the runtime reads them without a line of the source
    // moving: a compiled script carries the comment too.
    if !context.requirements.is_empty() {
        source.push('\n');
        source.push_str(THE_REQUIREMENTS_MARKER);
        for line in context.requirements {
            source.push(' ');
            source.push_str(&line.to_string());
        }
        source.push('\n');
    }
    Ok((source, context.file_spans, context.line_origins))
}

/// How deep the includes may nest.
const MAX_INCLUDE_DEPTH: usize = 64;

/// The comment the runner writes at the end of an inlined script: the
/// lines of the `#Requires` directives that came from included files.
pub const THE_REQUIREMENTS_MARKER: &str = "; @ahk-included-requires";

/// What the includes have put into the tree while it is resolved.
struct TheResolution {
    /// The directory of the main script: `<Lib>` and `%A_ScriptDir%` always
    /// resolve relative to the root script directory, even inside nested includes.
    script_dir: PathBuf,
    /// The number of lines the source around this file already put in.
    offset: usize,
    /// The lines of the `#Requires` directives taken from included files.
    requirements: Vec<u32>,
    /// Merged 1-based `(start_line, end_line, path)` spans for included files,
    /// pushed innermost-first so the first matching span wins for `A_LineFile`.
    file_spans: Vec<(u32, u32, String)>,
    /// Sorted 1-based `(flat_start, flat_end, orig_start, path)` spans mapping
    /// every emitted source line back to its original `(file, line)`.
    line_origins: LineOriginMap,
    /// O(1) normalized lookup set mirroring `seen`.
    seen_keys: HashSet<String>,
}

impl TheResolution {
    fn record_origin(&mut self, flat_line: u32, orig_line: u32, path: &str) {
        if let Some((start, end, orig_start, last_path)) = self.line_origins.last_mut()
            && flat_line == *end + 1
            && orig_line == *orig_start + (*end - *start) + 1
            && last_path == path
        {
            *end = flat_line;
            return;
        }
        self.line_origins
            .push((flat_line, flat_line, orig_line, path.to_string()));
    }
}

/// `resolve_includes`, with the depth of the nesting and the state the
/// files before this one left in the tree.
///
/// Measured on the binaries of v1.1.37.02, of v2.0.33 and of v2.1-alpha.39:
/// the refusal that is reported is the first one by the order of the lines,
/// and a directive that is not a directive comes before an include that
/// cannot be opened -- the `#NoSuchDirective` of the line 1 and the
/// `#Include missing.ahk` of the line 2 are refused with the directive and
/// its line. The include that comes first is the one that is reported.
fn resolve_includes_at(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    seen: &mut Vec<PathBuf>,
    depth: usize,
    dialect: &'static dyn Dialect,
    context: &mut TheResolution,
) -> Result<String, Refusal> {
    match the_resolution_of_the_file(source, base, file, seen, depth, dialect, context) {
        Err(refusal) => match the_refusal_that_comes_first(source, dialect, refusal.line) {
            Some(first) => Err(first),
            None => Err(refusal),
        },
        resolved => resolved,
    }
}

/// The refusal of the source as it was written, when the reference reports
/// it before the include that cannot be resolved.
///
/// Measured on the binaries of v1.1.37.02, of v2.0.33 and of v2.1-alpha.39:
/// the refusal that comes before the include is the one the reference finds
/// while it reads the lines -- a directive that is not one ("This line does
/// not contain a recognized action."). The refusals of the expression are not
/// among them: the `if (1` and the `x := (1` of the line 1 are refused with
/// `Missing ")"` only when the includes are resolved, and the include of the
/// line 2 is the refusal that the reference reports.
fn the_refusal_that_comes_first(
    source: &str,
    dialect: &'static dyn Dialect,
    line: u32,
) -> Option<Refusal> {
    let error = ahk::parse_with(source, dialect).err()?;
    if error.line >= line {
        return None;
    }
    let comes_first =
        error.message.starts_with("This line does not contain a recognized action.");
    if !comes_first {
        return None;
    }
    Some(Refusal {
        message: error.message,
        line: error.line,
    })
}

/// The includes of one file, put in place of the lines that ask for them.
fn the_resolution_of_the_file(
    source: &str,
    base: &Path,
    file: Option<&Path>,
    seen: &mut Vec<PathBuf>,
    depth: usize,
    dialect: &'static dyn Dialect,
    context: &mut TheResolution,
) -> Result<String, Refusal> {
    // Measured on the binary of the v2.0.33: the byte order mark names the
    // encoding of the script, and it is not a part of the line that the
    // refusal of the directive names: the `#Include <v2DynGui>` of a script
    // that begins with the mark is refused with the directive and not with
    // the mark.
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if depth > MAX_INCLUDE_DEPTH {
        return Err(Refusal {
            message: format!(
                "the includes nest more than {MAX_INCLUDE_DEPTH} deep: a file includes itself, or a group of them includes one another."
            ),
            line: 0,
        });
    }
    let (includes, requirement_lines) = the_directives_of(source, depth > 0, dialect);
    let self_origin = file
        .map(|p| {
            if depth == 0 {
                clean_origin_path(&p.canonicalize().unwrap_or_else(|_| p.to_path_buf()))
            } else {
                clean_origin_path(p)
            }
        })
        .unwrap_or_else(|| "*".to_string());
    let mut out = String::with_capacity(source.len());
    // The working directory of the load: an include that names a directory
    // changes it, the way the official changes it.
    let mut working = base.to_path_buf();
    let mut at = 0usize;
    let mut emitted = 0usize;
    let mut requirement = requirement_lines.iter().copied().peekable();
    for (index, line) in source.lines().enumerate() {
        let number = index as u32 + 1;
        while at < includes.len() && includes[at].line < number {
            at += 1;
        }
        let Some(include) = includes.get(at).filter(|include| include.line == number) else {
            out.push_str(line);
            out.push('\n');
            emitted += 1;
            let flat = (context.offset + emitted) as u32;
            context.record_origin(flat, number, &self_origin);
            if requirement.peek().is_some_and(|line| *line == number) {
                context
                    .requirements
                    .push(flat);
                requirement.next();
            }
            continue;
        };
        at += 1;
        // The option of an include is the `*i`, and only it: it asks for
        // the file to be skipped when it is not there.
        //
        // Measured on the binary of the v2.0.33: the option is the `*i` only
        // when a space or a tab comes after it (`source/script.cpp:3535` of
        // the reference tree) -- the `*i` alone is the name of a file, and
        // it is refused with `#Include file "*i" cannot be opened.`. The `*`
        // of the rest is the mark of a resource of a compiled script, and
        // the tree has no resource: the file of that name is not there
        // either, and the refusal is the one of the binary.
        // The option is looked for in the name of the file, and the name of
        // the file is what the quotes hold: measured on the binary of the
        // v2.0.33, the `#Include "*i a-file-that-is-not-there.ahk"` runs
        // (the file is skipped), and the `#Include "*i"` is refused with
        // `#Include file "*i" cannot be opened.` (the option needs a name
        // after it).
        //
        // The v1 is the other way: measured on the binary of the v1.1.37.02,
        // the name of the file is the text as it was written, the quotes
        // included, and the option is looked for in it.
        // Measured on the binary of the v2.0.33: the directive with no
        // parameter is refused with "Parameter #1 required" and the line of
        // the directive after it (`ERR_PARAM1_REQUIRED`,
        // `source/script.h:155`), and the directive whose parameter is empty
        // is refused with "Parameter #1 invalid." (`ERR_PARAM1_INVALID`).
        if include.argument.trim().is_empty() {
            return Err(Refusal {
                message: format!("Parameter #1 required\n     Specifically: {}", include.text),
                line: number,
            });
        }
        // A comment may follow the path; it is not part of it.
        let argument = strip_include_comment(include.argument.as_str());
        // The name of the file is what the quotes hold (double or single quotes in v2+).
        let quoted = argument
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .or_else(|| {
                argument
                    .strip_prefix('\'')
                    .and_then(|rest| rest.strip_suffix('\''))
            })
            .unwrap_or(argument)
            .trim();
        // The option is looked for in the name of the file, and the name of
        // the file is the text that the quotes hold: measured on the binary
        // of the v2.0.33, the `#Include "*i a-file-that-is-not-there.ahk"`
        // runs the script (the file is skipped), and the `#Include "*i"` is
        // refused with `#Include file "*i" cannot be opened.` (the option
        // needs a name after it).
        //
        // The v1 is the other way: measured on the binary of the v1.1.37.02,
        // the name of the file is the text as it was written, the quotes
        // included, and the option is looked for in it: the `#Include "*i
        // a-file.ahk"` of the v1 is refused with `#Include file
        // ""*i a-file.ahk"" cannot be opened.`.
        let name = if dialect.the_option_of_an_include_is_in_the_name_of_the_file() {
            quoted
        } else {
            argument.trim()
        };
        let (ignore_missing, path) = {
            let bytes = name.as_bytes();
            let is_the_option = bytes.len() >= 3
                && bytes[0] == b'*'
                && bytes[1].eq_ignore_ascii_case(&b'i')
                && (bytes[2] == b' ' || bytes[2] == b'\t');
            if is_the_option {
                // The official skips the `*`, the `i`, and one space or tab
                // (`source/script.cpp:3537`).
                (true, name[3..].trim().to_string())
            } else {
                // The file that is asked for is the one that `name` names: the
                // v2 strips the quotes of the name, and the v1 keeps them.
                //
                // Measured on the binary of v1.1.37.02: the quotes of the v1
                // are a part of the name of the file, and no file of a machine
                // of Windows has a quote in its name -- so the `#Include
                // "a-file-that-is-there.ahk"` of the v1 is refused with
                // `#Include file ""a-file-that-is-there.ahk"" cannot be
                // opened.` even when the file is there, and the same name
                // written without the quotes puts the file in the script. A
                // quoted name of a library is not a library either: the
                // `#Include "<adash>"` is refused with `#Include file
                // ""<adash>"" cannot be opened.`. The option `*i` outside the
                // quotes asks for a file that is not there to be skipped, and
                // the quotes are a part of the name that follows it: the
                // `#Include *i "a-file-that-is-there.ahk"` runs the script and
                // puts nothing in.
                (false, name.to_string())
            }
        };
        if path.is_empty() {
            return Err(Refusal {
                message: "Parameter #1 invalid.".to_string(),
                line: number,
            });
        }
        let script_dir = &context.script_dir;
        let line_file = file
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "*".to_string());
        // The path of the file that is asked for, and the path as the script
        // wrote it: the refusal of a file that cannot be opened names the
        // path as it was written, and not the path of the disk.
        let (path, written) = if path.starts_with('<') && path.ends_with('>') {
            if is_deny_all_policy() {
                if ignore_missing {
                    out.push('\n');
                    emitted += 1;
                    context.record_origin((context.offset + emitted) as u32, number, &self_origin);
                    continue;
                }
                return Err(Refusal {
                    message: format!(
                        "{}\n     Specifically: {}",
                        dialect.the_words_of_the_missing_library(),
                        include.text
                    ),
                    line: number,
                });
            }
            // `<Lib>` is the library include: the Lib folders of the
            // script, of the documents and of the interpreter are searched.
            // Under AHK_H (`h1`/`h2`), `#Include <lib:Name>` strips the `lib:`
            // prefix and resolves against the same library roots (including `Lib.lnk`).
            let raw_lib = &path[1..path.len() - 1];
            let lookup_name = if dialect.is_the_h()
                && raw_lib
                    .as_bytes()
                    .get(..4)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"lib:"))
                && raw_lib.len() > 4
            {
                &raw_lib[4..]
            } else {
                raw_lib
            };
            match find_library(lookup_name, script_dir) {
                Some(path) => {
                    let written = path.to_string_lossy().into_owned();
                    (path, written)
                }
                None if ignore_missing => {
                    out.push('\n');
                    emitted += 1;
                    context.record_origin((context.offset + emitted) as u32, number, &self_origin);
                    continue;
                }
                // Measured on the binary of the v2.0.33: the library that
                // is not there is refused with the words of the dialect and
                // the line of the directive after them.
                None => {
                    return Err(Refusal {
                        message: format!(
                            "{}\n     Specifically: {}",
                            dialect.the_words_of_the_missing_library(),
                            include.text
                        ),
                        line: number,
                    })
                }
            }
        } else {
            let expanded = expand_include_vars(&path, script_dir, &line_file);
            // The refusal of a file that cannot be opened names the path as
            // the script wrote it.
            //
            // Measured on the binary of the v2.0.33: the name of the file
            // is the text that the quotes hold, and the refusal names it
            // without the quotes.
            //
            // The v1 is the other way: measured on the binary of the
            // v1.1.37.02, the name of the file is the text as it was
            // written, the quotes included, and the refusal names it with
            // them: the `#Include "nope.ahk"` of the v1 is refused with
            // `#Include file ""nope.ahk"" cannot be opened.`.
            let written = if dialect.the_option_of_an_include_is_in_the_name_of_the_file() {
                expanded.clone()
            } else {
                expand_include_vars(argument.trim(), script_dir, &line_file)
            };
            (the_path_of_the_disk(&working, &expanded), written)
        };
        if is_deny_all_policy() {
            if ignore_missing {
                out.push('\n');
                emitted += 1;
                context.record_origin((context.offset + emitted) as u32, number, &self_origin);
                continue;
            }
            return Err(Refusal {
                message: format!("#Include file \"{written}\" cannot be opened."),
                line: number,
            });
        }
        let path = match path.canonicalize() {
            Ok(path) => path,
            Err(_) if ignore_missing => {
                out.push('\n');
                emitted += 1;
                context.record_origin((context.offset + emitted) as u32, number, &self_origin);
                continue;
            }
            // Measured on the binary of the v2.0.33: the file that cannot
            // be opened is refused with the path as the script wrote it.
            Err(_) => {
                return Err(Refusal {
                    message: format!("#Include file \"{written}\" cannot be opened."),
                    line: number,
                })
            }
        };
        if check_include_policy(&path).is_err() {
            if ignore_missing {
                out.push('\n');
                emitted += 1;
                context.record_origin((context.offset + emitted) as u32, number, &self_origin);
                continue;
            }
            return Err(Refusal {
                message: format!("#Include file \"{written}\" cannot be opened."),
                line: number,
            });
        }
        // Measured on the binary of the v2.0.33: an include that names a
        // directory is not a refusal: the directory becomes the working
        // directory of the rest of the load, and the line itself is of no
        // account.
        if path.is_dir() {
            working = path.clone();
            out.push('\n');
            emitted += 1;
            context.record_origin((context.offset + emitted) as u32, number, &self_origin);
            continue;
        }
        let path_key = seen_key(&path);
        if !include.again && context.seen_keys.contains(&path_key) {
            // The file is already in the tree, and `#Include` puts it in
            // once: the line becomes nothing.
            out.push('\n');
            emitted += 1;
            context.record_origin((context.offset + emitted) as u32, number, &self_origin);
            continue;
        }
        let text = match read_script_file(&path) {
            Ok(text) => text,
            // Measured on the binary of the v2.0.33: a file that cannot be
            // opened is refused the same way a file that is not there is.
            Err(_) => {
                return Err(Refusal {
                    message: format!("#Include file \"{written}\" cannot be opened."),
                    line: number,
                })
            }
        };
        let directory = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        // The file is in the tree now, and a later `#Include` of it is
        // skipped. `#IncludeAgain` ignores this list and asks again.
        if context.seen_keys.insert(path_key) {
            seen.push(path.clone());
        }
        let parent_offset = context.offset;
        let start_line = (parent_offset + emitted) as u32 + 1;
        context.offset = parent_offset + emitted;
        let included = resolve_includes_at(
            &text,
            &directory,
            Some(&path),
            seen,
            depth + 1,
            dialect,
            context,
        )?;
        context.offset = parent_offset;
        let added_lines = included.bytes().filter(|&b| b == b'\n').count() + 1;
        let end_line = start_line + (added_lines as u32).saturating_sub(1);
        let clean_path = clean_origin_path(&path);
        context.file_spans.push((start_line, end_line, clean_path));
        out.push_str(&included);
        out.push('\n');
        emitted += added_lines;
    }
    Ok(out)
}

/// The include that a line of the script asks for.
struct TheInclude {
    /// The line of the directive, from one.
    line: u32,
    /// Whether the directive is `#IncludeAgain`.
    again: bool,
    /// The argument of the directive, as it was written.
    argument: String,
    /// The whole line of the directive, as it was written: it is what the
    /// official names after the words of the refusal.
    text: String,
}

/// Fast ASCII case-insensitive substring check used to skip full-file
/// lexing when a directive prefix cannot appear anywhere in `haystack`.
pub(crate) fn contains_ascii_case(haystack: &str, needle: &[u8]) -> bool {
    let h = haystack.as_bytes();
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    if h.len() < needle.len() {
        return false;
    }
    let limit = h.len() - needle.len();
    let mut i = 0;
    while i <= limit {
        let Some(offset) = h[i..=limit].iter().position(|&b| b.eq_ignore_ascii_case(&first)) else {
            return false;
        };
        let idx = i + offset;
        if h[idx + 1..idx + needle.len()].eq_ignore_ascii_case(rest) {
            return true;
        }
        i = idx + 1;
    }
    false
}

/// Extract `#Include`/`#IncludeAgain` and (optionally) `#Requires` lines from
/// a single source file without lexing the file more than once.
fn the_directives_of(
    source: &str,
    want_requires: bool,
    dialect: &'static dyn Dialect,
) -> (Vec<TheInclude>, Vec<u32>) {
    let has_include = contains_ascii_case(source, b"#include");
    let has_requires = want_requires && contains_ascii_case(source, b"#requires");
    if !has_include && !has_requires {
        return (Vec::new(), Vec::new());
    }
    if !dialect.is_the_v1()
        && let Some(scanned) = scan_v2_directives(source, has_include, has_requires)
    {
        return scanned;
    }
    match tokenize_with_lines(source, dialect) {
        Ok((tokens, _)) => {
            let includes = if has_include {
                the_includes_of_the_tokens(source, &tokens)
            } else {
                Vec::new()
            };
            let requires = if has_requires {
                tokens
                    .iter()
                    .filter(|token| {
                        token.kind == TokenKind::Directive
                            && token.value.eq_ignore_ascii_case("requires")
                    })
                    .map(|token| token.line)
                    .collect()
            } else {
                Vec::new()
            };
            (includes, requires)
        }
        // Fallback when the file has syntax errors that prevent lexing.
        Err(_) => (
            if has_include {
                the_includes_of_the_scan(source)
            } else {
                Vec::new()
            },
            Vec::new(),
        ),
    }
}

/// Fast single-pass line scanner for `#Include`/`#IncludeAgain`/`#Requires` in v2+.
/// Returns `None` if an ambiguous construct (inline `/*`, backtick escape, or
/// continuation section `(`) requires full lexer disambiguation.
fn scan_v2_directives(
    source: &str,
    has_include: bool,
    has_requires: bool,
) -> Option<(Vec<TheInclude>, Vec<u32>)> {
    let mut includes = Vec::new();
    let mut requires = Vec::new();
    let mut in_comment = false;

    for (index, raw_line) in source.lines().enumerate() {
        let number = index as u32 + 1;
        let mut line = raw_line;
        if in_comment {
            let trimmed = line.trim_start();
            if let Some(after_end) = trimmed.strip_prefix("*/") {
                in_comment = false;
                line = after_end;
            } else if trimmed.trim_end().ends_with("*/") {
                in_comment = false;
                continue;
            } else if line.contains("*/") {
                return None;
            } else {
                continue;
            }
        }
        loop {
            let trimmed = line.trim_start();
            if let Some(after_open) = trimmed.strip_prefix("/*") {
                match after_open.find("*/") {
                    Some(end) => line = &after_open[end + 2..],
                    None => {
                        in_comment = true;
                        line = "";
                        break;
                    }
                }
            } else {
                if trimmed.contains("/*") || trimmed.starts_with('(') {
                    return None;
                }
                break;
            }
        }
        if in_comment {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix('#') else {
            continue;
        };
        if trimmed.contains('`') {
            return None;
        }
        let end = rest
            .find(|c: char| c.is_whitespace())
            .unwrap_or(rest.len());
        let (name, arg_raw) = rest.split_at(end);
        if has_include && (name.eq_ignore_ascii_case("include") || name.eq_ignore_ascii_case("includeagain")) {
            let again = name.len() > 7;
            let text = strip_include_comment(trimmed).to_string();
            let argument = strip_include_comment(arg_raw.trim()).trim().to_string();
            includes.push(TheInclude {
                line: number,
                again,
                argument,
                text,
            });
        } else if has_requires && name.eq_ignore_ascii_case("requires") {
            requires.push(number);
        }
    }
    Some((includes, requires))
}

/// The includes of a source that lexes.
///
/// A directive is a token of the lexer, and the argument of it is the token
/// that follows it on the same line. The name of the directive is the one
/// of the lexer, in lower case: `#Include` and `#include` are the same
/// directive.
fn the_includes_of_the_tokens(source: &str, tokens: &[Token]) -> Vec<TheInclude> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < tokens.len() {
        let token = &tokens[at];
        let is_include = token.kind == TokenKind::Directive
            && (token.value == "include" || token.value == "includeagain");
        if !is_include {
            at += 1;
            continue;
        }
        // The argument of the directive is the token that follows it on the
        // same line.
        let argument = match tokens.get(at + 1) {
            Some(next) if next.kind == TokenKind::String && next.line == token.line => {
                next.value.clone()
            }
            _ => String::new(),
        };
        out.push(TheInclude {
            line: token.line,
            again: token.value == "includeagain",
            argument,
            text: the_line_of_the_directive(source, token.line),
        });
        at += 1;
        if tokens
            .get(at)
            .is_some_and(|next| next.kind == TokenKind::String && next.line == token.line)
        {
            at += 1;
        }
    }
    out
}

/// The line of the source, as it was written.
///
/// The comment that may follow the directive is not a part of it: the
/// official names the directive and its argument, and not the words that
/// follow them.
fn the_line_of_the_directive(source: &str, line: u32) -> String {
    source
        .lines()
        .nth(line.saturating_sub(1) as usize)
        .map(|text| strip_include_comment(text.trim()).to_string())
        .unwrap_or_default()
}

/// The includes of a source that does not lex.
///
/// The lexer of the tree refuses a line that holds no action, and the
/// refusal of it is the one of the parse of the whole script: the includes
/// of such a source are found with a scan that knows about the comments, so
/// that an `#Include` inside one is not an include either.
fn the_includes_of_the_scan(source: &str) -> Vec<TheInclude> {
    let mut out = Vec::new();
    let mut in_a_comment = false;
    for (index, line) in source.lines().enumerate() {
        let number = index as u32 + 1;
        let mut rest = line;
        if in_a_comment {
            // The comment goes on until the `*/` that closes it.
            match rest.find("*/") {
                Some(at) => {
                    in_a_comment = false;
                    rest = &rest[at + 2..];
                }
                None => continue,
            }
        }
        // A block comment that begins in the line.
        while let Some(at) = rest.find("/*") {
            match rest[at + 2..].find("*/") {
                Some(end) => rest = &rest[at + 2 + end + 2..],
                None => {
                    in_a_comment = true;
                    rest = "";
                    break;
                }
            }
        }
        if in_a_comment {
            continue;
        }
        let trimmed = rest.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        let Some((again, argument)) = the_include_of(trimmed) else {
            continue;
        };
        out.push(TheInclude {
            line: number,
            again,
            argument: argument.to_string(),
            text: strip_include_comment(trimmed).to_string(),
        });
    }
    out
}

/// The text of a script file, the way the reference reads it: a BOM names
/// the encoding, and a file without one is UTF-8 when it can be and the
/// ANSI code page of the machine when it cannot.
pub fn read_script_file(path: &Path) -> Result<String, String> {
    const MAX_SCRIPT_BYTES: usize = 32 * 1024 * 1024;
    check_include_policy(path)?;
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let meta = file.metadata().map_err(|error| error.to_string())?;
    if !meta.is_file() {
        return Err("path is not a regular file".to_string());
    }
    let mut bytes = Vec::new();
    use std::io::Read as _;
    file.take((MAX_SCRIPT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_SCRIPT_BYTES {
        return Err(format!(
            "script exceeds maximum readable size ({MAX_SCRIPT_BYTES} bytes)"
        ));
    }
    Ok(decode_script_bytes(bytes))
}

/// The bytes of a script as text: UTF-8 or UTF-16 when a BOM says so, and
/// otherwise UTF-8 first, the ANSI code page second. Standalone `\r` line
/// endings are normalized to `\n` so files using CR-only endings keep lines
/// separated cleanly.
fn decode_script_bytes(bytes: Vec<u8>) -> String {
    let mut text = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        decode_utf16(rest, true)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        decode_utf16(rest, false)
    } else {
        match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(err) => decode_ansi(err.as_bytes()),
        }
    };
    // Official AutoHotkey treats script buffers as NUL-terminated text.
    if let Some(nul) = text.as_bytes().iter().position(|&b| b == 0) {
        text.truncate(nul);
    }
    if text.as_bytes().contains(&b'\r') {
        // SAFETY: '\r' (0x0D) and '\n' (0x0A) are single-byte ASCII and never
        // appear inside multibyte UTF-8 sequences, so replacing "\r\n" and
        // standalone '\r' with '\n' preserves UTF-8 validity.
        let vec = unsafe { text.as_mut_vec() };
        let len = vec.len();
        let mut r = 0usize;
        let mut w = 0usize;
        while r < len {
            let b = vec[r];
            if b == b'\r' {
                vec[w] = b'\n';
                w += 1;
                if r + 1 < len && vec[r + 1] == b'\n' {
                    r += 2;
                    continue;
                }
            } else {
                vec[w] = b;
                w += 1;
            }
            r += 1;
        }
        vec.truncate(w);
    }
    text
}

/// UTF-16 as text, little or big endian, an unpaired surrogate replaced.
fn decode_utf16(bytes: &[u8], little: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>().0.iter()
        .map(|pair| {
            if little {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    char::decode_utf16(units)
        .map(|result| result.unwrap_or('\u{FFFD}'))
        .collect()
}

/// The ANSI code page of the machine. On Windows it is the one the system
/// answers for (`GetACP`), and the conversion is the system's own; elsewhere
/// it is CP1252, the page the dialect was measured on.
fn decode_ansi(bytes: &[u8]) -> String {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetACP() -> u32;
            fn MultiByteToWideChar(
                code_page: u32,
                flags: u32,
                text: *const u8,
                text_len: i32,
                wide: *mut u16,
                wide_len: i32,
            ) -> i32;
        }
        // SAFETY: the bytes are a live slice for the length passed, and the
        // wide buffer is sized by the first call that asks for the size.
        if let Ok(len) = i32::try_from(bytes.len())
            && len > 0
        {
            unsafe {
                let page = GetACP();
                let needed =
                    MultiByteToWideChar(page, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0);
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = MultiByteToWideChar(
                        page,
                        0,
                        bytes.as_ptr(),
                        len,
                        wide.as_mut_ptr(),
                        needed,
                    );
                    if written > 0 {
                        wide.truncate(written as usize);
                        return char::decode_utf16(wide)
                            .map(|result| result.unwrap_or('\u{FFFD}'))
                            .collect();
                    }
                }
            }
        }
        String::from_utf8_lossy(bytes).into_owned()
    }
    #[cfg(not(windows))]
    {
        const HIGH: [char; 32] = [
            '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}',
            '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}',
            '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}',
            '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
            '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{019D}',
            '\u{017E}', '\u{0178}',
        ];
        bytes
            .iter()
            .map(|&byte| {
                if byte < 0x80 {
                    byte as char
                } else if byte < 0xA0 {
                    HIGH[(byte - 0x80) as usize]
                } else {
                    byte as char
                }
            })
            .collect()
    }
}

/// The directory as an absolute path, without the `\\?\` prefix that
/// `canonicalize` puts on Windows: the expanded `%A_ScriptDir%` is a path
/// the script itself may compare against.
pub fn absolute_dir(base: &Path) -> PathBuf {
    if base.is_absolute() {
        base.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(directory) => directory.join(base),
            Err(_) => base.to_path_buf(),
        }
    }
}

/// The comment that follows an include path: a `;` at the start of the
/// argument or after a space, outside quotes, begins it.
fn strip_include_comment(argument: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    for (index, character) in argument.char_indices() {
        if let Some(q) = quote {
            if character == q {
                quote = None;
            }
        } else if character == '"' || character == '\'' {
            quote = Some(character);
        } else if character == ';' && previous.is_whitespace() {
            return argument[..index].trim_end();
        }
        previous = character;
    }
    argument
}

/// The path of an include on the disk, joined to the working directory and
/// with its `.` and `..` resolved lexically.
///
/// Windows resolves `..` by the text of the path: the common idiom
/// `#Include %A_LineFile%\..\Other.ahk` names the folder of the current file
/// even though `A_LineFile` is a file. A POSIX system refuses `file/..`, so
/// the components are resolved here, and the backslash of the script is a
/// separator on every system.
fn the_path_of_the_disk(working: &Path, written: &str) -> PathBuf {
    use std::path::Component;
    #[cfg(not(windows))]
    let written = written.replace('\\', "/");
    let joined = working.join(written);
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The built-in variables an include path may reference, expanded the way
/// the reference expands them. A reference that is not one of them is left
/// as it is.
fn expand_include_vars(path: &str, script_dir: &Path, line_file: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push('%');
            rest = after;
            continue;
        };
        let name = &after[..end];
        let value = match name.to_ascii_lowercase().as_str() {
            "a_scriptdir" => Some(script_dir.to_string_lossy().into_owned()),
            "a_linefile" => Some(line_file.to_string()),
            "a_appdata" => std::env::var("APPDATA").ok(),
            "a_appdatacommon" => std::env::var("PROGRAMDATA").ok(),
            "a_mydocuments" => std::env::var("USERPROFILE")
                .ok()
                .map(|home| format!("{home}\\Documents")),
            _ => None,
        };
        match value {
            Some(value) => out.push_str(&value),
            None => {
                out.push('%');
                out.push_str(name);
                out.push('%');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The library include `<Name>`: the Lib folder of the script, then the
/// one of the documents, then the one beside the interpreter. A name with
/// a backslash asks for a function of a library: `Lib\Func` looks for
/// `Lib\Func.ahk` and then for `Lib.ahk`.
///
/// Measured on the binary of the v2.0.33: the three folders are the ones
/// that the official searches, in this order.
pub fn the_library_roots(script_dir: &Path) -> Vec<PathBuf> {
    if is_deny_all_policy() {
        return Vec::new();
    }
    let mut roots = vec![script_dir.join("Lib")];
    if let Some(target) = resolve_lib_lnk(&script_dir.join("Lib.lnk")) {
        roots.push(target);
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let user_lib = PathBuf::from(home).join("Documents\\AutoHotkey\\Lib");
        if let Some(target) = resolve_lib_lnk(&user_lib.with_file_name("Lib.lnk")) {
            roots.push(target);
        }
        roots.push(user_lib);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(directory) = exe.parent()
    {
        roots.push(directory.join("Lib"));
        if let Some(target) = resolve_lib_lnk(&directory.join("Lib.lnk")) {
            roots.push(target);
        }
    }
    roots
}

/// Find a library file inside precomputed library root directories.
pub fn find_library_in_roots(name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let (library, function) = match name.split_once('\\') {
        Some((library, function)) => (library, Some(function)),
        None => (name, None),
    };
    for root in roots {
        if let Some(function) = function {
            // The v2.1 tries the name as written before the one with
            // `.ahk`: `Lib\Func` finds `Lib\Func` first and then
            // `Lib\Func.ahk`.
            let path = root.join(library).join(function);
            if path.is_file() {
                return Some(path);
            }
            let path = root.join(library).join(format!("{function}.ahk"));
            if path.is_file() {
                return Some(path);
            }
        }
        let path = root.join(library);
        if path.is_file() {
            return Some(path);
        }
        let path = root.join(format!("{library}.ahk"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

pub fn find_library(name: &str, script_dir: &Path) -> Option<PathBuf> {
    let roots = the_library_roots(script_dir);
    find_library_in_roots(name, &roots)
}

/// Resolve an AHK_H `Lib.lnk` shortcut file into a target directory path.
/// Supports both plain-text path files (for portable/test usage) and Windows
/// Shell Link (`.lnk`) files by reading the LinkInfo local base path.
fn resolve_lib_lnk(lnk: &Path) -> Option<PathBuf> {
    if check_include_policy(lnk).is_err() {
        return None;
    }
    let bytes = std::fs::read(lnk).ok()?;
    // Windows Shell Link binary header: 0x0000004C followed by CLSID
    // {00021401-0000-0000-C000-000000000046}.
    if bytes.len() >= 76 && bytes[0..4] == [0x4C, 0x00, 0x00, 0x00] {
        let flags = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let mut off = 76usize;
        // HasLinkTargetIDList (bit 0)
        if flags & 0x01 != 0 {
            if off + 2 > bytes.len() {
                return None;
            }
            let id_list_size = u16::from_le_bytes([bytes[off], bytes[off + 1]]) as usize;
            off = off.checked_add(2 + id_list_size)?;
        }
        // HasLinkInfo (bit 1)
        if flags & 0x02 != 0 && off + 28 <= bytes.len() {
            let info_size = u32::from_le_bytes([
                bytes[off],
                bytes[off + 1],
                bytes[off + 2],
                bytes[off + 3],
            ]) as usize;
            let local_base_off = u32::from_le_bytes([
                bytes[off + 16],
                bytes[off + 17],
                bytes[off + 18],
                bytes[off + 19],
            ]) as usize;
            let info_end = off.saturating_add(info_size).min(bytes.len());
            if local_base_off > 0
                && let Some(local_off) = off.checked_add(local_base_off)
                && local_off < info_end
            {
                let slice = &bytes[local_off..info_end];
                let nul = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
                if let Ok(path_str) = std::str::from_utf8(&slice[..nul]) {
                    let trimmed = path_str.trim();
                    if !trimmed.is_empty() {
                        let p = PathBuf::from(trimmed);
                        if p.is_dir() && check_include_policy(&p).is_ok() {
                            return Some(p);
                        }
                    }
                }
            }
        }
        return None;
    }
    // Plain-text path fallback (portable / Unix).
    if let Ok(text) = std::str::from_utf8(&bytes) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
            let resolved = if candidate.is_absolute() {
                candidate
            } else {
                lnk.parent().unwrap_or(Path::new(".")).join(candidate)
            };
            if resolved.is_dir() && check_include_policy(&resolved).is_ok() {
                return Some(resolved);
            }
        }
    }
    None
}


/// The include that the line asks for: whether it is `#IncludeAgain`, and
/// its argument.
///
/// The directive is matched by its whole name, because `#Include` is a
/// prefix of `#IncludeAgain` and the two are not the same line. A line
/// whose directive is neither is a line of the script, and it is left as it
/// is.
fn the_include_of(line: &str) -> Option<(bool, &str)> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix('#')?;
    let end = rest
        .find(|character: char| character.is_whitespace())
        .unwrap_or(rest.len());
    let (name, argument) = rest.split_at(end);
    let again = if name.eq_ignore_ascii_case("include") {
        false
    } else if name.eq_ignore_ascii_case("includeagain") {
        true
    } else {
        return None;
    };
    Some((again, argument.trim()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    #[test]
    fn a_library_include_finds_the_name_as_written_before_the_one_with_ahk() {
        let root = std::env::temp_dir().join(format!(
            "ahk-library-order-{}-{}",
            std::process::id(),
            line!()
        ));
        let lib = root.join("Lib");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&lib).expect("the library folder is made");
        let plain = lib.join("A_B");
        let with_suffix = lib.join("A_B.ahk");
        let other = lib.join("A.ahk");
        std::fs::write(&plain, "plain").expect("the plain file is written");
        std::fs::write(&with_suffix, "suffixed").expect("the suffixed file is written");
        std::fs::write(&other, "other").expect("the other file is written");
        let found = super::find_library("A_B", &root);
        assert_eq!(found.as_deref(), Some(plain.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_library_include_never_looks_for_the_part_before_the_underscore() {
        let root = std::env::temp_dir().join(format!(
            "ahk-library-underscore-{}-{}",
            std::process::id(),
            line!()
        ));
        let lib = root.join("Lib");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&lib).expect("the library folder is made");
        let other = lib.join("A.ahk");
        std::fs::write(&other, "other").expect("the other file is written");
        let found = super::find_library("A_B", &root);
        assert_eq!(found, None::<PathBuf>);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ahk_h_lib_prefix_and_lib_lnk_resolve() {
        let root = std::env::temp_dir().join(format!(
            "ahk-library-h-lnk-{}-{}",
            std::process::id(),
            line!()
        ));
        let linked = root.join("ExternalLib");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&linked).expect("linked lib dir");
        let mod_file = linked.join("MyHelper.ahk");
        std::fs::write(&mod_file, "MyHelper() => 42\n").expect("write helper");
        std::fs::write(root.join("Lib.lnk"), linked.to_string_lossy().as_bytes())
            .expect("write Lib.lnk");

        let found = super::find_library("MyHelper", &root);
        assert_eq!(found.as_deref(), Some(mod_file.as_path()));

        let script = "#Include <lib:MyHelper>\nFileAppend(MyHelper(), \"*\")\n";
        let expanded =
            super::resolve_includes(script, &root, None, &mut Vec::new(), ahk::dialect::h2())
                .expect("h2 #Include <lib:MyHelper> expands");
        assert!(expanded.contains("MyHelper() => 42"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mutual_cyclic_include_deduplicates_root_file() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-cycle-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp dir");
        let file_a = root.join("A.ahk");
        let file_b = root.join("B.ahk");
        let src_a = "#Include B.ahk\nclass ClassA {\n}\n";
        let src_b = "#Include A.ahk\nclass ClassB {\n}\n";
        std::fs::write(&file_a, src_a).expect("write A");
        std::fs::write(&file_b, src_b).expect("write B");

        let expanded =
            super::resolve_includes(src_a, &root, Some(&file_a), &mut Vec::new(), ahk::dialect::v2())
                .expect("mutual cyclic #Include deduplicates root");
        ahk::parse_with(&expanded, ahk::dialect::v2())
            .expect("expanded cyclic include parses without Duplicate Class");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn decode_script_bytes_truncates_at_nul() {
        let bytes = b"x := 1\n\0\0garbage syntax (((".to_vec();
        assert_eq!(super::decode_script_bytes(bytes), "x := 1\n");
    }

    #[test]
    fn ahk_h_lib_prefix_handles_non_ascii_include_names_without_panicking() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-utf8-lib-{}-{}",
            std::process::id(),
            line!()
        ));
        let lib = root.join("Lib");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&lib).expect("temp lib");
        std::fs::write(lib.join("ação.ahk"), "x := 7\n").expect("write utf8 lib");
        let expanded = super::resolve_includes(
            "#Include <ação>\n",
            &root,
            None,
            &mut Vec::new(),
            ahk::dialect::h2(),
        )
        .expect("non-ascii lib include resolves");
        assert!(expanded.contains("x := 7"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_includes_with_origins_maps_nested_files_to_original_lines() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-origins-{}-{}",
            std::process::id(),
            line!()
        ));
        let sub_dir = root.join("Lib");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&sub_dir).expect("temp dir");
        let main_file = root.join("main.ahk");
        let inc_a = sub_dir.join("alpha.ahk");
        let inc_b = sub_dir.join("beta.ahk");
        std::fs::write(&inc_b, "beta1 := 100\nbeta2 := 200\n").expect("write beta");
        std::fs::write(&inc_a, "alpha1 := 10\n#Include beta.ahk\nalpha3 := 30\n")
            .expect("write alpha");
        std::fs::write(
            &main_file,
            "main1 := 1\n#Include Lib\\alpha.ahk\nmain3 := 3\nmain4 := 4\n",
        )
        .expect("write main");

        let main_src = std::fs::read_to_string(&main_file).expect("read main");
        let (expanded, _spans, origins) = super::resolve_includes_with_origins(
            &main_src,
            &root,
            Some(&main_file),
            &mut Vec::new(),
            ahk::dialect::v1(),
        )
        .expect("origins resolve");

        let lookup = |flat: u32| -> Option<(String, u32)> {
            let idx = origins.partition_point(|(start, _, _, _)| *start <= flat);
            let (start, end, orig_start, file) = origins.get(idx.checked_sub(1)?)?;
            if flat <= *end {
                Some((file.clone(), orig_start + (flat - start)))
            } else {
                None
            }
        };

        let find_flat = |needle: &str| -> u32 {
            expanded
                .lines()
                .position(|l| l == needle)
                .map(|i| i as u32 + 1)
                .expect("line exists")
        };

        let c_main = super::clean_origin_path(&main_file.canonicalize().unwrap());
        let c_alpha = super::clean_origin_path(&inc_a.canonicalize().unwrap());
        let c_beta = super::clean_origin_path(&inc_b.canonicalize().unwrap());

        assert_eq!(lookup(find_flat("main1 := 1")), Some((c_main.clone(), 1)));
        assert_eq!(lookup(find_flat("alpha1 := 10")), Some((c_alpha.clone(), 1)));
        assert_eq!(lookup(find_flat("beta1 := 100")), Some((c_beta.clone(), 1)));
        assert_eq!(lookup(find_flat("beta2 := 200")), Some((c_beta, 2)));
        assert_eq!(lookup(find_flat("alpha3 := 30")), Some((c_alpha, 3)));
        assert_eq!(lookup(find_flat("main3 := 3")), Some((c_main.clone(), 3)));
        assert_eq!(lookup(find_flat("main4 := 4")), Some((c_main, 4)));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn v2_single_quoted_include_and_comments_resolve() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-single-quote-{}-{}",
            std::process::id(),
            line!()
        ));
        let sub = root.join("sub");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&sub).expect("temp sub dir");
        std::fs::write(sub.join("foo.ahk"), "foo := 42\n").expect("write foo");
        std::fs::write(sub.join("a;b.ahk"), "semi := 99\n").expect("write semi");

        let main = "#Include 'sub\\foo.ahk'\n#Include '*i missing.ahk'\n#Include 'sub\\a;b.ahk' ; trailing comment\n";
        let expanded =
            super::resolve_includes(main, &root, None, &mut Vec::new(), ahk::dialect::v2())
                .expect("single-quoted includes resolve");
        assert!(expanded.contains("foo := 42"));
        assert!(expanded.contains("semi := 99"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn nested_lib_include_preserves_root_script_dir() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-nested-lib-{}-{}",
            std::process::id(),
            line!()
        ));
        let lib_a = root.join("Lib").join("a");
        let lib_b = root.join("Lib").join("b");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&lib_a).expect("temp lib a");
        std::fs::create_dir_all(&lib_b).expect("temp lib b");
        std::fs::write(lib_a.join("foo.ahk"), "#Include <b\\bar>\nfrom_a := 1\n")
            .expect("write foo");
        std::fs::write(lib_b.join("bar.ahk"), "from_b := 2\n").expect("write bar");
        let main_file = root.join("main.ahk");
        let main_src = "#Include <a\\foo>\n";
        std::fs::write(&main_file, main_src).expect("write main");

        let expanded = super::resolve_includes(
            main_src,
            &root,
            Some(&main_file),
            &mut Vec::new(),
            ahk::dialect::v2(),
        )
        .expect("nested <Lib> include resolves from root Lib");
        assert!(expanded.contains("from_b := 2"));
        assert!(expanded.contains("from_a := 1"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn v2_include_scanner_ignores_mid_line_comment_close() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-midline-close-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp root");
        let main_src = "/*\nfoo */ #Include nonexistent.ahk\n*/\nx := 1\n";
        let expanded =
            super::resolve_includes(main_src, &root, None, &mut Vec::new(), ahk::dialect::v2())
                .expect("mid-line */ inside block comment must not trigger include");
        assert!(expanded.contains("x := 1"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn include_policy_blocks_dir_escape_and_lib_roots_under_deny_all() {
        let root = std::env::temp_dir().join(format!(
            "ahk-include-policy-guard-{}-{}",
            std::process::id(),
            line!()
        ));
        let outside = std::env::temp_dir().join(format!(
            "ahk-include-policy-outside-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&root).expect("root");
        std::fs::create_dir_all(&outside).expect("outside");
        std::fs::write(outside.join("secret.ahk"), "s := 1\n").expect("secret");

        // Under DenyAll, even directory includes and <Lib> lookups are blocked.
        let src_dir = format!("#Include {}\n#Include secret.ahk\n", outside.display());
        super::with_include_policy(super::IncludePolicy::DenyAll, || {
            assert!(super::the_library_roots(&root).is_empty());
            assert!(
                super::resolve_includes(&src_dir, &root, None, &mut Vec::new(), ahk::dialect::v2())
                    .is_err()
            );
        });

        // Under ConfineTo(root), `#Include <outside>` refuses without changing `working`.
        super::with_include_policy(super::IncludePolicy::ConfineTo(root.clone()), || {
            let err =
                super::resolve_includes(&src_dir, &root, None, &mut Vec::new(), ahk::dialect::v2())
                    .unwrap_err();
            assert!(err.message.contains("cannot be opened"), "{}", err.message);
        });

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
