//! Shared, dialect-neutral execution primitives (`core_ops`).
//!
//! Functions in this module MUST remain strictly dialect-neutral: they never
//! inspect `rt.dialect()`, `is_the_v1()`, `legacy_commands()`, `is_keysharp()`,
//! `is_the_h()`, `crate::v1::*`, or `ErrorLevel`. Any genuine mode parameter
//! is passed explicitly by the dialect-owned caller (`builtins.rs`, `settings.rs`,
//! `pictures.rs`, `hotkeys.rs`, or `v1/builtins_bridge.rs`).

pub mod builtin_spec;
pub(crate) mod date;
pub(crate) mod desktop_ops;
pub(crate) mod fs_reg;
pub mod gui_options;
pub mod input;
pub mod keynames;
pub(crate) mod memory;
pub(crate) mod objects;
pub mod parsing;
pub mod runtime_ops;
pub mod strings;
pub mod version;
