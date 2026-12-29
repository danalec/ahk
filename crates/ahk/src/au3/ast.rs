//! Abstract Syntax Tree for AutoIt v3.3.18.0 (`#![no_std]` / `alloc` only).

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3DeclScope {
    Global,
    Local,
    Dim,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3AssignOp {
    Assign,  // =
    Add,     // +=
    Sub,     // -=
    Mul,     // *=
    Div,     // /=
    Concat,  // &=
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3UnaryOp {
    Not,
    Neg,
    Pos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3BinaryOp {
    Or,
    And,
    Eq,       // =  (case-insensitive / numeric)
    StrictEq, // == (case-sensitive string)
    NotEq,    // <>
    Lt,       // <
    Gt,       // >
    LtEq,     // <=
    GtEq,     // >=
    Concat,   // &
    Add,      // +
    Sub,      // -
    Mul,      // *
    Div,      // /
    Pow,      // ^ (left-associative in AutoIt 3.3.18.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Au3EnumStepOp {
    Add,
    Sub,
    Mul,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3DeclItem {
    /// Variable name without leading `$`.
    pub name: String,
    /// Dimension expressions (`None` for empty `[]` auto-size / Map decl).
    pub dims: Vec<Option<Au3Expr>>,
    /// Optional initializer expression.
    pub init: Option<Au3Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3EnumItem {
    pub name: String,
    pub init: Option<Au3Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3Param {
    pub name: String,
    pub by_ref: bool,
    pub is_const: bool,
    pub default: Option<Au3Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3IfBranch {
    pub cond: Au3Expr,
    pub body: Vec<Au3Stmt>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3SelectCase {
    /// `None` represents `Case Else`.
    pub cond: Option<Au3Expr>,
    pub body: Vec<Au3Stmt>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Au3SwitchMatcher {
    Value(Au3Expr),
    Range(Au3Expr, Au3Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Au3SwitchCase {
    /// Empty matchers with `is_else == true` represents `Case Else`.
    pub is_else: bool,
    pub matchers: Vec<Au3SwitchMatcher>,
    pub body: Vec<Au3Stmt>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Au3Expr {
    Int32(i32, u32),
    Int64(i64, u32),
    Float(f64, u32),
    String(String, u32),
    Bool(bool, u32),
    Default(u32),
    Null(u32),
    /// `$var` (stored without leading `$`).
    Var(String, u32),
    /// `@macro` (stored without leading `@`).
    Macro(String, u32),
    /// Bare identifier (first-class function reference).
    Ident(String, u32),
    /// Array literal `[e1, e2, ...]` (may be nested for multi-D initializers).
    ArrayLiteral(Vec<Au3Expr>, u32),
    /// Unary operation (`Not`, `-`, `+`).
    Unary {
        op: Au3UnaryOp,
        expr: Box<Au3Expr>,
        line: u32,
    },
    /// Binary operation.
    Binary {
        op: Au3BinaryOp,
        left: Box<Au3Expr>,
        right: Box<Au3Expr>,
        line: u32,
    },
    /// Ternary `cond ? then_expr : else_expr`.
    Ternary {
        cond: Box<Au3Expr>,
        then_expr: Box<Au3Expr>,
        else_expr: Box<Au3Expr>,
        line: u32,
    },
    /// Function call `Name(args...)` or general callee expression `expr(args...)`.
    Call {
        callee: Box<Au3Expr>,
        args: Vec<Au3Expr>,
        line: u32,
    },
    /// Indexing `target[i]` or multi-dimensional `target[i][j]...`.
    Index {
        target: Box<Au3Expr>,
        indices: Vec<Au3Expr>,
        line: u32,
    },
    /// Member access `target.member` (COM object property/method or Map key).
    Member {
        target: Box<Au3Expr>,
        member: String,
        line: u32,
    },
    /// Leading `.member` inside `With ... EndWith`.
    WithMember {
        member: String,
        line: u32,
    },
}

impl Au3Expr {
    pub fn line(&self) -> u32 {
        match self {
            Self::Int32(_, l)
            | Self::Int64(_, l)
            | Self::Float(_, l)
            | Self::String(_, l)
            | Self::Bool(_, l)
            | Self::Default(l)
            | Self::Null(l)
            | Self::Var(_, l)
            | Self::Macro(_, l)
            | Self::Ident(_, l)
            | Self::ArrayLiteral(_, l)
            | Self::Unary { line: l, .. }
            | Self::Binary { line: l, .. }
            | Self::Ternary { line: l, .. }
            | Self::Call { line: l, .. }
            | Self::Index { line: l, .. }
            | Self::Member { line: l, .. }
            | Self::WithMember { line: l, .. } => *l,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Au3Stmt {
    /// Expression statement (typically a function/method call).
    Expr { expr: Au3Expr, line: u32 },
    /// Assignment (`$x = v`, `$a[i][j] += v`, `$o.p = v`, `.p = v`).
    Assign {
        target: Au3Expr,
        op: Au3AssignOp,
        value: Au3Expr,
        line: u32,
    },
    /// `Global` / `Local` / `Dim` / `Static` / `Const` variable declaration.
    Decl {
        scope: Au3DeclScope,
        is_const: bool,
        is_static: bool,
        items: Vec<Au3DeclItem>,
        line: u32,
    },
    /// `Enum [Step <op><n>] $a [= v], ...`
    Enum {
        scope: Au3DeclScope,
        step_op: Au3EnumStepOp,
        step_val: i64,
        items: Vec<Au3EnumItem>,
        line: u32,
    },
    /// `ReDim $arr[n1][n2]...`
    ReDim {
        items: Vec<(String, Vec<Au3Expr>)>,
        line: u32,
    },
    /// `If ... Then ... [ElseIf ...] [Else ...] EndIf` (or single-line `If ... Then stmt`).
    If {
        branches: Vec<Au3IfBranch>,
        else_body: Vec<Au3Stmt>,
        line: u32,
    },
    /// `Select ... Case ... EndSelect`.
    Select {
        cases: Vec<Au3SelectCase>,
        line: u32,
    },
    /// `Switch <expr> ... Case ... EndSwitch`.
    Switch {
        subject: Au3Expr,
        cases: Vec<Au3SwitchCase>,
        line: u32,
    },
    /// `ContinueCase`.
    ContinueCase { line: u32 },
    /// `For $var = start To stop [Step step] ... Next`.
    ForTo {
        var: String,
        start: Au3Expr,
        stop: Au3Expr,
        step: Option<Au3Expr>,
        body: Vec<Au3Stmt>,
        line: u32,
    },
    /// `For $var In iterable ... Next`.
    ForIn {
        var: String,
        iterable: Au3Expr,
        body: Vec<Au3Stmt>,
        line: u32,
    },
    /// `While cond ... WEnd`.
    While {
        cond: Au3Expr,
        body: Vec<Au3Stmt>,
        line: u32,
    },
    /// `Do ... Until cond`.
    DoUntil {
        body: Vec<Au3Stmt>,
        cond: Au3Expr,
        line: u32,
    },
    /// `ExitLoop [level]`.
    ExitLoop {
        level: Option<Au3Expr>,
        line: u32,
    },
    /// `ContinueLoop [level]`.
    ContinueLoop {
        level: Option<Au3Expr>,
        line: u32,
    },
    /// `With expr ... EndWith`.
    With {
        target: Au3Expr,
        body: Vec<Au3Stmt>,
        line: u32,
    },
    /// `[Volatile] Func Name(...) ... EndFunc`.
    FuncDef {
        name: String,
        params: Vec<Au3Param>,
        body: Vec<Au3Stmt>,
        volatile: bool,
        line: u32,
    },
    /// `Return [expr]`.
    Return {
        value: Option<Au3Expr>,
        line: u32,
    },
    /// `Exit [code]`.
    Exit {
        code: Option<Au3Expr>,
        line: u32,
    },
    /// Directive (`#NoTrayIcon`, `#OnAutoItStartRegister`, `#pragma`, etc.).
    Directive {
        name: String,
        arg: String,
        line: u32,
    },
}

impl Au3Stmt {
    pub fn line(&self) -> u32 {
        match self {
            Self::Expr { line, .. }
            | Self::Assign { line, .. }
            | Self::Decl { line, .. }
            | Self::Enum { line, .. }
            | Self::ReDim { line, .. }
            | Self::If { line, .. }
            | Self::Select { line, .. }
            | Self::Switch { line, .. }
            | Self::ContinueCase { line }
            | Self::ForTo { line, .. }
            | Self::ForIn { line, .. }
            | Self::While { line, .. }
            | Self::DoUntil { line, .. }
            | Self::ExitLoop { line, .. }
            | Self::ContinueLoop { line, .. }
            | Self::With { line, .. }
            | Self::FuncDef { line, .. }
            | Self::Return { line, .. }
            | Self::Exit { line, .. }
            | Self::Directive { line, .. } => *line,
        }
    }
}
