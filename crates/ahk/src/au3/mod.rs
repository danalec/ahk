//! Isolated AutoIt v3.3.18.0 dialect (`--dialect=au3`, alias `autoit`).
//!
//! Architecture & boundary invariants:
//! - Strictly isolated from the 7 AutoHotkey dialects (`v1`, `h1`, `v2`, `v2.1`,
//!   `h2`, `ks`, `ks20`): zero imports from `crate::builtins`, `crate::v1`,
//!   `crate::classes`, `crate::variables`, or `crate::h`.
//! - Shares only dialect-neutral primitives (`crate::core_ops`, `crate::desktop`,
//!   `crate::regex`, `crate::dll`, `crate::callback`, and `crate::runtime`).
//! - `#![no_std]` compatible (uses `alloc` only; host I/O flows through `Desktop`).
//! - Measured clean-room against official AutoIt 3.3.18.0 via `ahk-mcp`.

pub mod ast;
pub mod builtins_core;
pub mod builtins_desktop;
pub mod builtins_ffi_net;
pub mod builtins_gui;
pub mod builtins_io;
pub mod lexer;
pub mod macros;
pub mod options;
pub mod parser;
pub mod runtime;
pub mod types;

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::ast::{AssignOp, Node};
use crate::core_ops::builtin_spec::Builtin;
use crate::lexer::SyntaxError;
use crate::runtime::{Runtime, RuntimeError, Value};

/// Built-in table stub (AutoIt dispatches through `au3::builtins_core` and sibling AU5–AU8 modules).
pub static BUILTINS: &[Builtin] = &[];

/// Whether `name` (case-insensitive) is carried as an AutoIt built-in function.
pub fn carries_function(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    builtins_core::canonical_name(&lower).is_some()
        || builtins_io::canonical_name(&lower).is_some()
        || builtins_desktop::canonical_name(&lower).is_some()
        || builtins_gui::canonical_name(&lower).is_some()
        || builtins_ffi_net::canonical_name(&lower).is_some()
}

/// Whether `name` (with or without leading `@`, case-insensitive) is carried as an AutoIt macro.
pub fn carries_macro(name: &str) -> bool {
    macros::is_known_macro(name)
}

/// Whether `name` (with or without leading `$`, case-insensitive) is carried as an AutoIt special variable.
pub fn carries_variable(name: &str) -> bool {
    let bare = name.strip_prefix('$').unwrap_or(name);
    bare.eq_ignore_ascii_case("cmdline") || bare.eq_ignore_ascii_case("cmdlineraw")
}

/// Whether `name` (case-insensitive, without `#`) is carried as an AutoIt directive.
pub fn carries_directive(name: &str) -> bool {
    lexer::is_known_directive(name)
}

/// Whether `name` (case-insensitive) is carried as an `Opt` / `AutoItSetOption` option.
pub fn carries_option(name: &str) -> bool {
    options::is_known_option(name)
}

/// Runtime lookup for AutoIt special variables (`$CmdLine`, `$CmdLineRaw`).
pub fn lookup_variable(_name: &str, _rt: &mut Runtime) -> Option<Result<Value, RuntimeError>> {
    None
}

/// Runtime write for AutoIt special variables.
pub fn write_variable(
    _name: &str,
    _op: AssignOp,
    _value: &Value,
    _line: u32,
    _rt: &mut Runtime,
) -> Option<Result<Value, RuntimeError>> {
    None
}

/// Entrypoint for parsing AutoIt v3.3.18.0 source code (AU1 lexer + AU2 parser).
pub fn parse(source: &str) -> Result<Vec<Node>, SyntaxError> {
    let stmts = parser::parse_au3(source)?;
    Ok(stmts
        .into_iter()
        .map(|s| Node::Au3Stmt(Box::new(s)))
        .collect())
}
