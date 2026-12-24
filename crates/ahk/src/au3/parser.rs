//! Isolated AutoIt v3.3.18.0 recursive-descent + precedence-climbing parser.
//!
//! Operator precedence (highest to lowest, measured on AutoIt 3.3.18.0):
//! 1. Postfix: `(args)`, `[idx]`, `.member`
//! 2. Unary: `Not`, `-`, `+`  (`Not 2 ^ 3 == 0`, `-2 ^ 2 == 4`, `Not -1 == False`)
//! 3. Power: `^`  (left-associative: `2 ^ 3 ^ 2 == 64`)
//! 4. Multiplicative: `*`, `/`
//! 5. Additive: `+`, `-`
//! 6. Concat: `&`
//! 7. Comparison: `=`, `==`, `<>`, `<`, `>`, `<=`, `>=`
//! 8. Logical: `And`, `Or`  (equal precedence, left-to-right: `True Or False And False == False`)
//! 9. Ternary: `cond ? a : b`  (right-associative)

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::au3::ast::{
    Au3AssignOp, Au3BinaryOp, Au3DeclItem, Au3DeclScope, Au3EnumItem, Au3EnumStepOp, Au3Expr,
    Au3IfBranch, Au3Param, Au3SelectCase, Au3Stmt, Au3SwitchCase, Au3SwitchMatcher, Au3UnaryOp,
};
use crate::au3::lexer::{Au3Keyword, Au3Op, Au3Token, Au3TokenKind, tokenize};
use crate::lexer::SyntaxError;

const MAX_RECURSION_DEPTH: usize = 256;

pub fn parse_au3(source: &str) -> Result<Vec<Au3Stmt>, SyntaxError> {
    let tokens = tokenize(source)?;
    let mut parser = Au3Parser::new(tokens);
    parser.parse_script()
}

struct Au3Parser {
    tokens: Vec<Au3Token>,
    pos: usize,
    depth: usize,
}

impl Au3Parser {
    fn new(tokens: Vec<Au3Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> &Au3Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("Eof token"))
    }

    fn advance(&mut self) -> &Au3Token {
        let idx = self.pos;
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, Au3TokenKind::Eof)
    }

    fn is_eol(&self) -> bool {
        matches!(self.peek().kind, Au3TokenKind::Newline | Au3TokenKind::Eof)
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek().kind, Au3TokenKind::Newline) {
            self.advance();
        }
    }

    fn eat_op(&mut self, op: Au3Op) -> bool {
        if matches!(self.peek().kind, Au3TokenKind::Op(o) if o == op) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: Au3Keyword) -> bool {
        if matches!(self.peek().kind, Au3TokenKind::Keyword(k) if k == kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_op(&mut self, op: Au3Op, label: &str) -> Result<(), SyntaxError> {
        if self.eat_op(op) {
            Ok(())
        } else {
            let t = self.peek();
            Err(SyntaxError {
                message: format!("Expected '{label}'."),
                line: t.line,
                column: t.column,
            })
        }
    }

    fn expect_kw(&mut self, kw: Au3Keyword, label: &str) -> Result<(), SyntaxError> {
        if self.eat_kw(kw) {
            Ok(())
        } else {
            let t = self.peek();
            Err(SyntaxError {
                message: format!("Expected '{label}'."),
                line: t.line,
                column: t.column,
            })
        }
    }

    fn expect_eol(&mut self) -> Result<(), SyntaxError> {
        if self.is_eol() {
            if matches!(self.peek().kind, Au3TokenKind::Newline) {
                self.advance();
            }
            Ok(())
        } else {
            let t = self.peek();
            Err(SyntaxError {
                message: format!("Unexpected token at end of statement: {:?}.", t.kind),
                line: t.line,
                column: t.column,
            })
        }
    }

    fn with_depth<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SyntaxError>) -> Result<T, SyntaxError> {
        if self.depth >= MAX_RECURSION_DEPTH {
            let t = self.peek();
            return Err(SyntaxError {
                message: "Parser recursion limit exceeded.".to_string(),
                line: t.line,
                column: t.column,
            });
        }
        self.depth += 1;
        let res = f(self);
        self.depth -= 1;
        res
    }

    fn parse_script(&mut self) -> Result<Vec<Au3Stmt>, SyntaxError> {
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            if self.is_eof() {
                break;
            }
            stmts.push(self.parse_statement(false)?);
        }
        Ok(stmts)
    }

    fn parse_block_until(
        &mut self,
        stop: impl Fn(&Au3TokenKind) -> bool,
    ) -> Result<Vec<Au3Stmt>, SyntaxError> {
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            if self.is_eof() || stop(&self.peek().kind) {
                break;
            }
            stmts.push(self.parse_statement(false)?);
        }
        Ok(stmts)
    }

    fn parse_statement(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        self.with_depth(|this| this.parse_statement_inner(inline_only))
    }

    fn parse_statement_inner(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        match &self.peek().kind {
            Au3TokenKind::Directive(name, arg) => {
                let (name, arg) = (name.clone(), arg.clone());
                self.advance();
                self.expect_eol()?;
                Ok(Au3Stmt::Directive { name, arg, line })
            }
            Au3TokenKind::Keyword(
                Au3Keyword::Global
                | Au3Keyword::Local
                | Au3Keyword::Dim
                | Au3Keyword::Static
                | Au3Keyword::Const
                | Au3Keyword::Enum,
            ) => self.parse_decl_or_enum(inline_only),
            Au3TokenKind::Keyword(Au3Keyword::ReDim) => self.parse_redim(inline_only),
            Au3TokenKind::Keyword(Au3Keyword::If) => self.parse_if(inline_only),
            Au3TokenKind::Keyword(Au3Keyword::Select) => self.parse_select(),
            Au3TokenKind::Keyword(Au3Keyword::Switch) => self.parse_switch(),
            Au3TokenKind::Keyword(Au3Keyword::ContinueCase) => {
                self.advance();
                if !inline_only {
                    self.expect_eol()?;
                }
                Ok(Au3Stmt::ContinueCase { line })
            }
            Au3TokenKind::Keyword(Au3Keyword::For) => self.parse_for(),
            Au3TokenKind::Keyword(Au3Keyword::While) => self.parse_while(),
            Au3TokenKind::Keyword(Au3Keyword::Do) => self.parse_do_until(),
            Au3TokenKind::Keyword(Au3Keyword::ExitLoop) => {
                self.advance();
                let level = if self.is_eol() {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if !inline_only {
                    self.expect_eol()?;
                }
                Ok(Au3Stmt::ExitLoop { level, line })
            }
            Au3TokenKind::Keyword(Au3Keyword::ContinueLoop) => {
                self.advance();
                let level = if self.is_eol() {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if !inline_only {
                    self.expect_eol()?;
                }
                Ok(Au3Stmt::ContinueLoop { level, line })
            }
            Au3TokenKind::Keyword(Au3Keyword::With) => self.parse_with(),
            Au3TokenKind::Keyword(Au3Keyword::Func | Au3Keyword::Volatile) => self.parse_func_def(),
            Au3TokenKind::Keyword(Au3Keyword::Return) => {
                self.advance();
                let value = if self.is_eol() {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if !inline_only {
                    self.expect_eol()?;
                }
                Ok(Au3Stmt::Return { value, line })
            }
            Au3TokenKind::Keyword(Au3Keyword::Exit) => {
                self.advance();
                let code = if self.is_eol() {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if !inline_only {
                    self.expect_eol()?;
                }
                Ok(Au3Stmt::Exit { code, line })
            }
            Au3TokenKind::Keyword(
                kw @ (Au3Keyword::EndIf
                | Au3Keyword::Else
                | Au3Keyword::ElseIf
                | Au3Keyword::EndFunc
                | Au3Keyword::EndSelect
                | Au3Keyword::EndSwitch
                | Au3Keyword::EndWith
                | Au3Keyword::Next
                | Au3Keyword::WEnd
                | Au3Keyword::Until
                | Au3Keyword::Case),
            ) => {
                let col = self.peek().column;
                Err(SyntaxError {
                    message: format!("Unexpected block keyword '{kw:?}'."),
                    line,
                    column: col,
                })
            }
            _ => self.parse_assign_or_expr(inline_only),
        }
    }

    fn parse_decl_or_enum(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        let mut scope = Au3DeclScope::Dim;
        let mut has_scope = false;
        let mut is_const = false;
        let mut is_static = false;
        let mut is_enum = false;

        loop {
            match self.peek().kind {
                Au3TokenKind::Keyword(Au3Keyword::Global) => {
                    scope = Au3DeclScope::Global;
                    has_scope = true;
                    self.advance();
                }
                Au3TokenKind::Keyword(Au3Keyword::Local) => {
                    scope = Au3DeclScope::Local;
                    has_scope = true;
                    self.advance();
                }
                Au3TokenKind::Keyword(Au3Keyword::Dim) => {
                    scope = Au3DeclScope::Dim;
                    has_scope = true;
                    self.advance();
                }
                Au3TokenKind::Keyword(Au3Keyword::Static) => {
                    if !has_scope {
                        scope = Au3DeclScope::Static;
                    }
                    is_static = true;
                    self.advance();
                }
                Au3TokenKind::Keyword(Au3Keyword::Const) => {
                    is_const = true;
                    self.advance();
                }
                Au3TokenKind::Keyword(Au3Keyword::Enum) => {
                    is_enum = true;
                    self.advance();
                    break;
                }
                _ => break,
            }
        }

        if is_enum {
            return self.parse_enum_rest(scope, line, inline_only);
        }

        let mut items = Vec::new();
        loop {
            let name = match self.peek().kind.clone() {
                Au3TokenKind::Var(n) => {
                    self.advance();
                    n
                }
                _ => {
                    let t = self.peek();
                    return Err(SyntaxError {
                        message: "Expected variable name ($var) in declaration.".to_string(),
                        line: t.line,
                        column: t.column,
                    });
                }
            };
            let mut dims = Vec::new();
            while self.eat_op(Au3Op::LBracket) {
                if self.eat_op(Au3Op::RBracket) {
                    dims.push(None);
                } else {
                    let dim_expr = self.parse_expr()?;
                    self.expect_op(Au3Op::RBracket, "]")?;
                    dims.push(Some(dim_expr));
                }
            }
            let init = if self.eat_op(Au3Op::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            items.push(Au3DeclItem { name, dims, init });
            if !self.eat_op(Au3Op::Comma) {
                break;
            }
        }
        if !inline_only {
            self.expect_eol()?;
        }
        Ok(Au3Stmt::Decl {
            scope,
            is_const,
            is_static,
            items,
            line,
        })
    }

    fn parse_enum_rest(
        &mut self,
        scope: Au3DeclScope,
        line: u32,
        inline_only: bool,
    ) -> Result<Au3Stmt, SyntaxError> {
        let mut step_op = Au3EnumStepOp::Add;
        let mut step_val: i64 = 1;
        if self.eat_kw(Au3Keyword::Step) {
            if self.eat_op(Au3Op::Plus) {
                step_op = Au3EnumStepOp::Add;
            } else if self.eat_op(Au3Op::Minus) {
                step_op = Au3EnumStepOp::Sub;
            } else if self.eat_op(Au3Op::Star) {
                step_op = Au3EnumStepOp::Mul;
            }
            let neg = step_op == Au3EnumStepOp::Add && self.eat_op(Au3Op::Minus);
            match self.peek().kind {
                Au3TokenKind::Int(v, _) => {
                    step_val = if neg { -v } else { v };
                    self.advance();
                }
                _ => {
                    let t = self.peek();
                    return Err(SyntaxError {
                        message: "Expected integer step value after Enum Step.".to_string(),
                        line: t.line,
                        column: t.column,
                    });
                }
            }
        }
        let mut items = Vec::new();
        loop {
            let name = match self.peek().kind.clone() {
                Au3TokenKind::Var(n) => {
                    self.advance();
                    n
                }
                _ => {
                    let t = self.peek();
                    return Err(SyntaxError {
                        message: "Expected variable name ($var) in Enum.".to_string(),
                        line: t.line,
                        column: t.column,
                    });
                }
            };
            let init = if self.eat_op(Au3Op::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            items.push(Au3EnumItem { name, init });
            if !self.eat_op(Au3Op::Comma) {
                break;
            }
        }
        if !inline_only {
            self.expect_eol()?;
        }
        Ok(Au3Stmt::Enum {
            scope,
            step_op,
            step_val,
            items,
            line,
        })
    }

    fn parse_redim(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // ReDim
        let mut items = Vec::new();
        loop {
            let name = match self.peek().kind.clone() {
                Au3TokenKind::Var(n) => {
                    self.advance();
                    n
                }
                _ => {
                    let t = self.peek();
                    return Err(SyntaxError {
                        message: "Expected array variable ($var) after ReDim.".to_string(),
                        line: t.line,
                        column: t.column,
                    });
                }
            };
            let mut dims = Vec::new();
            while self.eat_op(Au3Op::LBracket) {
                let d = self.parse_expr()?;
                self.expect_op(Au3Op::RBracket, "]")?;
                dims.push(d);
            }
            if dims.is_empty() {
                let t = self.peek();
                return Err(SyntaxError {
                    message: "ReDim requires at least one array dimension '[n]'.".to_string(),
                    line: t.line,
                    column: t.column,
                });
            }
            items.push((name, dims));
            if !self.eat_op(Au3Op::Comma) {
                break;
            }
        }
        if !inline_only {
            self.expect_eol()?;
        }
        Ok(Au3Stmt::ReDim { items, line })
    }

    fn parse_if(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // If
        let cond = self.parse_expr()?;
        self.expect_kw(Au3Keyword::Then, "Then")?;

        // Single-line If: `If <cond> Then <stmt>`
        if !self.is_eol() {
            let single = self.parse_statement(true)?;
            if !inline_only {
                self.expect_eol()?;
            }
            return Ok(Au3Stmt::If {
                branches: vec![Au3IfBranch {
                    cond,
                    body: vec![single],
                    line,
                }],
                else_body: Vec::new(),
                line,
            });
        }

        if inline_only {
            let t = self.peek();
            return Err(SyntaxError {
                message: "Multi-line If cannot appear inside a single-line If.".to_string(),
                line: t.line,
                column: t.column,
            });
        }

        self.expect_eol()?;
        let body = self.parse_block_until(|k| {
            matches!(
                k,
                Au3TokenKind::Keyword(Au3Keyword::ElseIf | Au3Keyword::Else | Au3Keyword::EndIf)
            )
        })?;
        let mut branches = vec![Au3IfBranch { cond, body, line }];
        let mut else_body = Vec::new();

        while self.eat_kw(Au3Keyword::ElseIf) {
            let b_line = self.tokens[self.pos.saturating_sub(1)].line;
            let b_cond = self.parse_expr()?;
            self.expect_kw(Au3Keyword::Then, "Then")?;
            self.expect_eol()?;
            let b_body = self.parse_block_until(|k| {
                matches!(
                    k,
                    Au3TokenKind::Keyword(
                        Au3Keyword::ElseIf | Au3Keyword::Else | Au3Keyword::EndIf
                    )
                )
            })?;
            branches.push(Au3IfBranch {
                cond: b_cond,
                body: b_body,
                line: b_line,
            });
        }

        if self.eat_kw(Au3Keyword::Else) {
            self.expect_eol()?;
            else_body = self.parse_block_until(|k| {
                matches!(k, Au3TokenKind::Keyword(Au3Keyword::EndIf))
            })?;
        }

        self.expect_kw(Au3Keyword::EndIf, "EndIf")?;
        self.expect_eol()?;
        Ok(Au3Stmt::If {
            branches,
            else_body,
            line,
        })
    }

    fn parse_select(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // Select
        self.expect_eol()?;
        let mut cases = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat_kw(Au3Keyword::EndSelect) {
                self.expect_eol()?;
                break;
            }
            if self.is_eof() {
                return Err(SyntaxError {
                    message: "Missing EndSelect for Select statement.".to_string(),
                    line,
                    column: 1,
                });
            }
            let c_line = self.peek().line;
            self.expect_kw(Au3Keyword::Case, "Case")?;
            let cond = if self.eat_kw(Au3Keyword::Else) {
                None
            } else {
                Some(self.parse_expr()?)
            };
            self.expect_eol()?;
            let body = self.parse_block_until(|k| {
                matches!(
                    k,
                    Au3TokenKind::Keyword(Au3Keyword::Case | Au3Keyword::EndSelect)
                )
            })?;
            cases.push(Au3SelectCase {
                cond,
                body,
                line: c_line,
            });
        }
        Ok(Au3Stmt::Select { cases, line })
    }

    fn parse_switch(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // Switch
        let subject = self.parse_expr()?;
        self.expect_eol()?;
        let mut cases = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat_kw(Au3Keyword::EndSwitch) {
                self.expect_eol()?;
                break;
            }
            if self.is_eof() {
                return Err(SyntaxError {
                    message: "Missing EndSwitch for Switch statement.".to_string(),
                    line,
                    column: 1,
                });
            }
            let c_line = self.peek().line;
            self.expect_kw(Au3Keyword::Case, "Case")?;
            let (is_else, matchers) = if self.eat_kw(Au3Keyword::Else) {
                (true, Vec::new())
            } else {
                let mut ms = Vec::new();
                loop {
                    let first = self.parse_expr()?;
                    if self.eat_kw(Au3Keyword::To) {
                        let second = self.parse_expr()?;
                        ms.push(Au3SwitchMatcher::Range(first, second));
                    } else {
                        ms.push(Au3SwitchMatcher::Value(first));
                    }
                    if !self.eat_op(Au3Op::Comma) {
                        break;
                    }
                }
                (false, ms)
            };
            self.expect_eol()?;
            let body = self.parse_block_until(|k| {
                matches!(
                    k,
                    Au3TokenKind::Keyword(Au3Keyword::Case | Au3Keyword::EndSwitch)
                )
            })?;
            cases.push(Au3SwitchCase {
                is_else,
                matchers,
                body,
                line: c_line,
            });
        }
        Ok(Au3Stmt::Switch {
            subject,
            cases,
            line,
        })
    }

    fn parse_for(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // For
        let var = match self.peek().kind.clone() {
            Au3TokenKind::Var(n) => {
                self.advance();
                n
            }
            _ => {
                let t = self.peek();
                return Err(SyntaxError {
                    message: "Expected loop variable ($var) after For.".to_string(),
                    line: t.line,
                    column: t.column,
                });
            }
        };
        if self.eat_kw(Au3Keyword::In) {
            let iterable = self.parse_expr()?;
            self.expect_eol()?;
            let body = self.parse_block_until(|k| {
                matches!(k, Au3TokenKind::Keyword(Au3Keyword::Next))
            })?;
            self.expect_kw(Au3Keyword::Next, "Next")?;
            // AutoIt tolerates optional variable name after Next? No, Next takes no args,
            // though skip if EOL.
            self.expect_eol()?;
            Ok(Au3Stmt::ForIn {
                var,
                iterable,
                body,
                line,
            })
        } else {
            self.expect_op(Au3Op::Eq, "=")?;
            let start = self.parse_expr()?;
            self.expect_kw(Au3Keyword::To, "To")?;
            let stop = self.parse_expr()?;
            let step = if self.eat_kw(Au3Keyword::Step) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            self.expect_eol()?;
            let body = self.parse_block_until(|k| {
                matches!(k, Au3TokenKind::Keyword(Au3Keyword::Next))
            })?;
            self.expect_kw(Au3Keyword::Next, "Next")?;
            self.expect_eol()?;
            Ok(Au3Stmt::ForTo {
                var,
                start,
                stop,
                step,
                body,
                line,
            })
        }
    }

    fn parse_while(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // While
        let cond = self.parse_expr()?;
        self.expect_eol()?;
        let body = self.parse_block_until(|k| {
            matches!(k, Au3TokenKind::Keyword(Au3Keyword::WEnd))
        })?;
        self.expect_kw(Au3Keyword::WEnd, "WEnd")?;
        self.expect_eol()?;
        Ok(Au3Stmt::While { cond, body, line })
    }

    fn parse_do_until(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // Do
        self.expect_eol()?;
        let body = self.parse_block_until(|k| {
            matches!(k, Au3TokenKind::Keyword(Au3Keyword::Until))
        })?;
        self.expect_kw(Au3Keyword::Until, "Until")?;
        let cond = self.parse_expr()?;
        self.expect_eol()?;
        Ok(Au3Stmt::DoUntil { body, cond, line })
    }

    fn parse_with(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        self.advance(); // With
        let target = self.parse_expr()?;
        self.expect_eol()?;
        let body = self.parse_block_until(|k| {
            matches!(k, Au3TokenKind::Keyword(Au3Keyword::EndWith))
        })?;
        self.expect_kw(Au3Keyword::EndWith, "EndWith")?;
        self.expect_eol()?;
        Ok(Au3Stmt::With { target, body, line })
    }

    fn parse_func_def(&mut self) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        let volatile = self.eat_kw(Au3Keyword::Volatile);
        self.expect_kw(Au3Keyword::Func, "Func")?;
        let name = match self.peek().kind.clone() {
            Au3TokenKind::Ident(n) => {
                self.advance();
                n
            }
            _ => {
                let t = self.peek();
                return Err(SyntaxError {
                    message: "Expected function name after Func.".to_string(),
                    line: t.line,
                    column: t.column,
                });
            }
        };
        self.expect_op(Au3Op::LParen, "(")?;
        let mut params = Vec::new();
        if !self.eat_op(Au3Op::RParen) {
            loop {
                let mut by_ref = false;
                let mut is_const = false;
                loop {
                    if self.eat_kw(Au3Keyword::ByRef) {
                        by_ref = true;
                    } else if self.eat_kw(Au3Keyword::Const) {
                        is_const = true;
                    } else {
                        break;
                    }
                }
                let p_name = match self.peek().kind.clone() {
                    Au3TokenKind::Var(n) => {
                        self.advance();
                        n
                    }
                    _ => {
                        let t = self.peek();
                        return Err(SyntaxError {
                            message: "Expected parameter variable ($param) in Func.".to_string(),
                            line: t.line,
                            column: t.column,
                        });
                    }
                };
                let default = if self.eat_op(Au3Op::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                params.push(Au3Param {
                    name: p_name,
                    by_ref,
                    is_const,
                    default,
                });
                if !self.eat_op(Au3Op::Comma) {
                    break;
                }
            }
            self.expect_op(Au3Op::RParen, ")")?;
        }
        self.expect_eol()?;
        let body = self.parse_block_until(|k| {
            matches!(k, Au3TokenKind::Keyword(Au3Keyword::EndFunc))
        })?;
        self.expect_kw(Au3Keyword::EndFunc, "EndFunc")?;
        self.expect_eol()?;
        Ok(Au3Stmt::FuncDef {
            name,
            params,
            body,
            volatile,
            line,
        })
    }

    fn parse_assign_or_expr(&mut self, inline_only: bool) -> Result<Au3Stmt, SyntaxError> {
        let line = self.peek().line;
        // Parse an lvalue-capable postfix expression first to disambiguate `target = value`
        // from equality comparisons when a statement starts with `$x`, `.prop`, etc.
        let save = self.pos;
        if let Ok(lhs) = self.parse_postfix() {
            let assign_op = match self.peek().kind {
                Au3TokenKind::Op(Au3Op::Eq) => Some(Au3AssignOp::Assign),
                Au3TokenKind::Op(Au3Op::PlusEq) => Some(Au3AssignOp::Add),
                Au3TokenKind::Op(Au3Op::MinusEq) => Some(Au3AssignOp::Sub),
                Au3TokenKind::Op(Au3Op::StarEq) => Some(Au3AssignOp::Mul),
                Au3TokenKind::Op(Au3Op::SlashEq) => Some(Au3AssignOp::Div),
                Au3TokenKind::Op(Au3Op::AmpEq) => Some(Au3AssignOp::Concat),
                _ => None,
            };
            if let Some(op) = assign_op && is_assignable(&lhs) {
                self.advance();
                let value = self.parse_expr()?;
                if !inline_only {
                    self.expect_eol()?;
                }
                return Ok(Au3Stmt::Assign {
                    target: lhs,
                    op,
                    value,
                    line,
                });
            }
        }
        self.pos = save;
        let expr = self.parse_expr()?;
        if !inline_only {
            self.expect_eol()?;
        }
        Ok(Au3Stmt::Expr { expr, line })
    }

    // ---- Expression Parsing (Measured AutoIt 3.3.18.0 Precedence) ----

    fn parse_expr(&mut self) -> Result<Au3Expr, SyntaxError> {
        self.with_depth(|this| this.parse_ternary())
    }

    fn parse_ternary(&mut self) -> Result<Au3Expr, SyntaxError> {
        let cond = self.parse_logical()?;
        if self.eat_op(Au3Op::Question) {
            let line = cond.line();
            let then_expr = self.parse_expr()?;
            self.expect_op(Au3Op::Colon, ":")?;
            let else_expr = self.parse_ternary()?;
            Ok(Au3Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
                line,
            })
        } else {
            Ok(cond)
        }
    }

    /// `And` and `Or` have EQUAL precedence in AutoIt 3.3.18.0 (left-to-right!).
    /// Measured: `True Or False And False == False`.
    fn parse_logical(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_comparison()?;
        loop {
            let op = match self.peek().kind {
                Au3TokenKind::Keyword(Au3Keyword::And) => Au3BinaryOp::And,
                Au3TokenKind::Keyword(Au3Keyword::Or) => Au3BinaryOp::Or,
                _ => break,
            };
            let line = self.peek().line;
            self.advance();
            let rhs = self.parse_comparison()?;
            lhs = Au3Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    fn parse_comparison(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_concat()?;
        loop {
            let op = match self.peek().kind {
                Au3TokenKind::Op(Au3Op::Eq) => Au3BinaryOp::Eq,
                Au3TokenKind::Op(Au3Op::StrictEq) => Au3BinaryOp::StrictEq,
                Au3TokenKind::Op(Au3Op::NotEq) => Au3BinaryOp::NotEq,
                Au3TokenKind::Op(Au3Op::Lt) => Au3BinaryOp::Lt,
                Au3TokenKind::Op(Au3Op::Gt) => Au3BinaryOp::Gt,
                Au3TokenKind::Op(Au3Op::LtEq) => Au3BinaryOp::LtEq,
                Au3TokenKind::Op(Au3Op::GtEq) => Au3BinaryOp::GtEq,
                _ => break,
            };
            let line = self.peek().line;
            self.advance();
            let rhs = self.parse_concat()?;
            lhs = Au3Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    fn parse_concat(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_additive()?;
        while self.eat_op(Au3Op::Amp) {
            let line = lhs.line();
            let rhs = self.parse_additive()?;
            lhs = Au3Expr::Binary {
                op: Au3BinaryOp::Concat,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_multiplicative()?;
        loop {
            let op = match self.peek().kind {
                Au3TokenKind::Op(Au3Op::Plus) => Au3BinaryOp::Add,
                Au3TokenKind::Op(Au3Op::Minus) => Au3BinaryOp::Sub,
                _ => break,
            };
            let line = self.peek().line;
            self.advance();
            let rhs = self.parse_multiplicative()?;
            lhs = Au3Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_power()?;
        loop {
            let op = match self.peek().kind {
                Au3TokenKind::Op(Au3Op::Star) => Au3BinaryOp::Mul,
                Au3TokenKind::Op(Au3Op::Slash) => Au3BinaryOp::Div,
                _ => break,
            };
            let line = self.peek().line;
            self.advance();
            let rhs = self.parse_power()?;
            lhs = Au3Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    /// `^` is LEFT-associative and binds LOOSER than unary `Not`/`-`/`+`.
    /// Measured on AutoIt 3.3.18.0: `2 ^ 3 ^ 2 == 64`, `-2 ^ 2 == 4`, `Not 2 ^ 3 == 0`.
    fn parse_power(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut lhs = self.parse_unary()?;
        while self.eat_op(Au3Op::Caret) {
            let line = lhs.line();
            let rhs = self.parse_unary()?;
            lhs = Au3Expr::Binary {
                op: Au3BinaryOp::Pow,
                left: Box::new(lhs),
                right: Box::new(rhs),
                line,
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Au3Expr, SyntaxError> {
        let line = self.peek().line;
        match self.peek().kind {
            Au3TokenKind::Keyword(Au3Keyword::Not) => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(Au3Expr::Unary {
                    op: Au3UnaryOp::Not,
                    expr: Box::new(expr),
                    line,
                })
            }
            Au3TokenKind::Op(Au3Op::Minus) => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(Au3Expr::Unary {
                    op: Au3UnaryOp::Neg,
                    expr: Box::new(expr),
                    line,
                })
            }
            Au3TokenKind::Op(Au3Op::Plus) => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(Au3Expr::Unary {
                    op: Au3UnaryOp::Pos,
                    expr: Box::new(expr),
                    line,
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Au3Expr, SyntaxError> {
        let mut expr = self.parse_primary()?;
        loop {
            let line = self.peek().line;
            if self.eat_op(Au3Op::LParen) {
                let args = self.parse_arg_list()?;
                expr = Au3Expr::Call {
                    callee: Box::new(expr),
                    args,
                    line,
                };
            } else if self.eat_op(Au3Op::LBracket) {
                let mut indices = vec![self.parse_expr()?];
                self.expect_op(Au3Op::RBracket, "]")?;
                // Collapse chained `[i][j]` into a single multi-dim `Index` when indexing a Var
                // or Member; note nested parenthesized `($a[0])[1]` stays separate because
                // `parse_primary` keeps the group boundary if needed.
                while self.eat_op(Au3Op::LBracket) {
                    indices.push(self.parse_expr()?);
                    self.expect_op(Au3Op::RBracket, "]")?;
                }
                expr = Au3Expr::Index {
                    target: Box::new(expr),
                    indices,
                    line,
                };
            } else if self.eat_op(Au3Op::Dot) {
                let member = self.parse_member_name()?;
                expr = Au3Expr::Member {
                    target: Box::new(expr),
                    member,
                    line,
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_member_name(&mut self) -> Result<String, SyntaxError> {
        let t = self.peek().clone();
        match t.kind {
            Au3TokenKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            // COM objects & Maps allow keyword names as member identifiers (e.g. `.Select`, `.Next`, `.Default`).
            Au3TokenKind::Keyword(kw) => {
                self.advance();
                Ok(format!("{kw:?}"))
            }
            Au3TokenKind::Int(n, _) => {
                self.advance();
                Ok(format!("{n}"))
            }
            _ => Err(SyntaxError {
                message: "Expected member name after '.'.".to_string(),
                line: t.line,
                column: t.column,
            }),
        }
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Au3Expr>, SyntaxError> {
        let mut args = Vec::new();
        if self.eat_op(Au3Op::RParen) {
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr()?);
            if !self.eat_op(Au3Op::Comma) {
                break;
            }
        }
        self.expect_op(Au3Op::RParen, ")")?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Au3Expr, SyntaxError> {
        let t = self.peek().clone();
        match t.kind {
            Au3TokenKind::Int(v, is_i64) => {
                self.advance();
                if is_i64 {
                    Ok(Au3Expr::Int64(v, t.line))
                } else {
                    Ok(Au3Expr::Int32(v as i32, t.line))
                }
            }
            Au3TokenKind::Float(v) => {
                self.advance();
                Ok(Au3Expr::Float(v, t.line))
            }
            Au3TokenKind::String(s) => {
                self.advance();
                Ok(Au3Expr::String(s, t.line))
            }
            Au3TokenKind::Keyword(Au3Keyword::True) => {
                self.advance();
                Ok(Au3Expr::Bool(true, t.line))
            }
            Au3TokenKind::Keyword(Au3Keyword::False) => {
                self.advance();
                Ok(Au3Expr::Bool(false, t.line))
            }
            Au3TokenKind::Keyword(Au3Keyword::Default) => {
                self.advance();
                Ok(Au3Expr::Default(t.line))
            }
            Au3TokenKind::Keyword(Au3Keyword::Null) => {
                self.advance();
                Ok(Au3Expr::Null(t.line))
            }
            Au3TokenKind::Var(name) => {
                self.advance();
                Ok(Au3Expr::Var(name, t.line))
            }
            Au3TokenKind::Macro(name) => {
                self.advance();
                Ok(Au3Expr::Macro(name, t.line))
            }
            Au3TokenKind::Ident(name) => {
                self.advance();
                Ok(Au3Expr::Ident(name, t.line))
            }
            Au3TokenKind::Op(Au3Op::Dot) => {
                self.advance();
                let member = self.parse_member_name()?;
                Ok(Au3Expr::WithMember {
                    member,
                    line: t.line,
                })
            }
            Au3TokenKind::Op(Au3Op::LParen) => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect_op(Au3Op::RParen, ")")?;
                Ok(inner)
            }
            Au3TokenKind::Op(Au3Op::LBracket) => {
                self.advance();
                let mut elems = Vec::new();
                if !self.eat_op(Au3Op::RBracket) {
                    loop {
                        // AutoIt allows trailing commas inside multi-line array literals in some UDFs?
                        if matches!(self.peek().kind, Au3TokenKind::Op(Au3Op::RBracket)) {
                            break;
                        }
                        elems.push(self.parse_expr()?);
                        if !self.eat_op(Au3Op::Comma) {
                            break;
                        }
                    }
                    self.expect_op(Au3Op::RBracket, "]")?;
                }
                Ok(Au3Expr::ArrayLiteral(elems, t.line))
            }
            _ => Err(SyntaxError {
                message: format!("Unexpected token in AutoIt expression: {:?}.", t.kind),
                line: t.line,
                column: t.column,
            }),
        }
    }
}

fn is_assignable(expr: &Au3Expr) -> bool {
    matches!(
        expr,
        Au3Expr::Var(_, _)
            | Au3Expr::Index { .. }
            | Au3Expr::Member { .. }
            | Au3Expr::WithMember { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_control_flow_and_declarations() {
        let src = "\
Global Const $g_a = 1, $g_b[2][2] = [[1, 2], [3, 4]]
Local $m[]
Enum Step *2 $e1 = 1, $e2, $e3
Func Add(ByRef $x, $y = 1)
    If $x > 0 Then Return $x + $y
    Select
        Case $x = 0
            $x = 1
            ContinueCase
        Case Else
            $x += $y
    EndSelect
    Switch $x
        Case 1 To 5, 10
            Return $x
        Case Else
            Return 0
    EndSwitch
EndFunc
";
        let stmts = parse_au3(src).expect("parses");
        assert_eq!(stmts.len(), 4);
    }

    #[test]
    fn parses_measured_precedence() {
        // 2 ^ 3 ^ 2 parses as (2 ^ 3) ^ 2
        let stmts = parse_au3("$x = 2 ^ 3 ^ 2\n").expect("parses");
        match &stmts[0] {
            Au3Stmt::Assign {
                value: Au3Expr::Binary { op: Au3BinaryOp::Pow, left, right, .. },
                ..
            } => {
                assert!(matches!(**left, Au3Expr::Binary { op: Au3BinaryOp::Pow, .. }));
                assert!(matches!(**right, Au3Expr::Int32(2, _)));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
