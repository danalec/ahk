//! Dialect-neutral built-in table descriptor types (`Builtin`, `BuiltinKind`, `Parameter`, `BuiltinHandler`).

use crate::runtime::{Runtime, RuntimeError, Value};

/// What kind of built-in a name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinKind {
    /// A name of the function table of the binary.
    Function,
    /// A name of the command table of the binary.
    Command,
}

/// The shape of one parameter of a built-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    /// Expression value parameter.
    Value,
    /// By-reference (`&var`) parameter.
    Reference,
    /// Strict `VarRef` parameter.
    VarRef,
    /// Input variable name parameter.
    Variable,
    /// Output variable name parameter.
    Output,
    /// Non-blank machine/environment name parameter.
    Name,
}

/// Built-in handler function pointer.
pub type BuiltinHandler =
    for<'a> fn(&mut Runtime<'a>, &[Value], u32, u8) -> Result<Value, RuntimeError>;

/// One built-in descriptor: name, arity, parameter shapes, and handler.
pub struct Builtin {
    pub name: &'static str,
    pub kind: BuiltinKind,
    pub min: u8,
    pub max: u8,
    pub variant: u8,
    pub parameters: &'static [Parameter],
    pub handler: BuiltinHandler,
}
