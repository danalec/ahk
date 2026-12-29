//! Flat `#![no_std]` `i64` register VM for pure-integer loops (`v1`/`v2` families)
//! and simple recursive functions (`v2` family).
//!
//! Compiles eligible AST subtrees onto flat `Vec<IntOp>` bytecode operating solely
//! on `&mut [i64]` registers with zero `Value` enum matching, zero `Box` chasing,
//! and zero per-call `ScopeTable`/`Frame`/`BTreeSet` allocation.

use super::*;
use alloc::vec::Vec;

/// Flat integer register instruction.
#[derive(Debug, Clone, Copy)]
pub(super) enum IntOp {
    LoadConst { dst: u16, val: i64 },
    LoadAIndex { dst: u16 },
    Copy { dst: u16, src: u16 },
    Neg { dst: u16, src: u16 },
    BitNot { dst: u16, src: u16 },
    Not { dst: u16, src: u16 },
    Add { dst: u16, a: u16, b: u16 },
    Sub { dst: u16, a: u16, b: u16 },
    Mul { dst: u16, a: u16, b: u16 },
    BitAnd { dst: u16, a: u16, b: u16 },
    BitOr { dst: u16, a: u16, b: u16 },
    BitXor { dst: u16, a: u16, b: u16 },
    Lt { dst: u16, a: u16, b: u16 },
    Le { dst: u16, a: u16, b: u16 },
    Gt { dst: u16, a: u16, b: u16 },
    Ge { dst: u16, a: u16, b: u16 },
    Eq { dst: u16, a: u16, b: u16 },
    Ne { dst: u16, a: u16, b: u16 },
    AddImm { dst: u16, src: u16, imm: i64 },
    BitAndImm { dst: u16, src: u16, imm: i64 },
    JumpIfFalse { cond: u16, target: u32 },
    Jump { target: u32 },
    /// Self-recursive function call (used only by `IntFnProgram`).
    /// Args live contiguously in `regs[arg_base .. arg_base + argc]`.
    SelfCall { dst: u16, arg_base: u16, argc: u8 },
    /// Return `regs[src]` from `IntFnProgram`.
    Return { src: u16 },
}

pub(super) struct IntLoopProgram {
    pub(super) var_names: Vec<String>,
    pub(super) var_keys: Vec<String>,
    pub(super) var_written: Vec<bool>,
    pub(super) total_regs: usize,
    pub(super) ops: Vec<IntOp>,
    pub(super) cond_reg: Option<u16>,
    pub(super) cond_ops: Vec<IntOp>,
    pub(super) is_local: bool,
    pub(super) stmts_per_turn: usize,
    pub(super) line: u32,
}

#[derive(Debug)]
pub(super) struct IntFnProgram {
    pub(super) total_regs: usize,
    pub(super) ops: Vec<IntOp>,
    pub(super) line: u32,
}

/// Parse a v1 `LiteralValue::Number` string as an exact integer (`i64`) if it
/// represents a decimal or hex integer without a decimal point or exponent.
#[inline]
fn parse_v1_pure_int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.contains(['.', 'e', 'E']) {
        return None;
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return i64::from_str_radix(hex, 16).ok();
    }
    if let Some(hex) = trimmed
        .strip_prefix("-0x")
        .or_else(|| trimmed.strip_prefix("-0X"))
    {
        return i64::from_str_radix(hex, 16).ok().map(i64::wrapping_neg);
    }
    trimmed.parse::<i64>().ok()
}

#[inline]
fn int_literal_of(node: &Node) -> Option<i64> {
    match node {
        Node::Literal {
            value: LiteralValue::Integer(n),
            ..
        } => Some(*n),
        Node::Literal {
            value: LiteralValue::Number(s),
            ..
        } => parse_v1_pure_int(s),
        _ => None,
    }
}

struct IntCompiler {
    var_names: Vec<String>,
    var_keys: Vec<String>,
    var_written: Vec<bool>,
    defined: u128,
    next_temp: u16,
    ops: Vec<IntOp>,
    allow_self_call: bool,
    self_name: String,
    self_arity: usize,
    allow_new_locals: bool,
    allow_a_index: bool,
    is_v1: bool,
    reject_noncanonical_lit: bool,
}

fn stmts_definitely_return(stmts: &[Node]) -> bool {
    for stmt in stmts {
        match stmt {
            Node::Return { value: Some(_), .. } => return true,
            Node::Block { body, .. } if stmts_definitely_return(body) => return true,
            Node::If {
                branches,
                otherwise,
                ..
            } if !otherwise.is_empty()
                && branches.iter().all(|b| stmts_definitely_return(&b.body))
                && stmts_definitely_return(otherwise) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

fn is_non_local_int_fn_name(name: &str, key: &str, dialect: &dyn crate::dialect::Dialect) -> bool {
    crate::variables::is_built_in(name)
        || matches!(
            key,
            "a_args" | "true" | "false" | "this" | "super" | "unset"
        )
        || dialect.carries_variable_at_run_time(name)
}

impl IntCompiler {
    fn new_loop(is_v1: bool) -> Self {
        Self {
            var_names: Vec::new(),
            var_keys: Vec::new(),
            var_written: Vec::new(),
            defined: u128::MAX,
            next_temp: 0,
            ops: Vec::new(),
            allow_self_call: false,
            self_name: String::new(),
            self_arity: 0,
            allow_new_locals: false,
            allow_a_index: true,
            is_v1,
            reject_noncanonical_lit: false,
        }
    }

    fn new_fn(name: &str, params: &[Parameter]) -> Option<Self> {
        let defined = if params.len() >= 128 {
            u128::MAX
        } else {
            (1u128 << params.len()) - 1
        };
        let mut c = Self {
            var_names: Vec::with_capacity(params.len()),
            var_keys: Vec::with_capacity(params.len()),
            var_written: vec![true; params.len()],
            defined,
            next_temp: 0,
            ops: Vec::new(),
            allow_self_call: true,
            self_name: name.to_ascii_lowercase(),
            self_arity: params.len(),
            allow_new_locals: true,
            allow_a_index: false,
            is_v1: false,
            reject_noncanonical_lit: false,
        };
        for p in params {
            c.var_names.push(p.name.clone());
            c.var_keys.push(p.name.to_ascii_lowercase());
        }
        Some(c)
    }

    fn intern_var(&mut self, name: &str, written: bool) -> Option<u16> {
        if self.allow_a_index && name.eq_ignore_ascii_case("a_index") {
            return None; // Caller handles A_Index specially.
        }
        let key = name.to_ascii_lowercase();
        if let Some(pos) = self.var_keys.iter().position(|k| k == &key) {
            if written {
                self.var_written[pos] = true;
            }
            return Some(pos as u16);
        }
        if !self.allow_new_locals && !self.var_keys.is_empty() && self.allow_self_call {
            return None;
        }
        if self.allow_self_call && !self.allow_new_locals {
            return None;
        }
        if self.var_keys.len() >= 128 {
            return None;
        }
        let id = self.var_keys.len() as u16;
        self.var_names.push(name.to_string());
        self.var_keys.push(key);
        self.var_written.push(written);
        Some(id)
    }

    fn alloc_temp(&mut self) -> Option<u16> {
        if self.next_temp >= 256 {
            return None;
        }
        let id = self.next_temp;
        self.next_temp += 1;
        Some(id)
    }

    fn alloc_temp_block(&mut self, count: usize) -> Option<u16> {
        if (self.next_temp as usize) + count > 256 {
            return None;
        }
        let base = self.next_temp;
        self.next_temp += count as u16;
        Some(base)
    }

    fn emit_expr(&mut self, node: &Node, temp_offset: u16) -> Option<u16> {
        match node {
            Node::Group { items, .. } if items.len() == 1 => {
                self.emit_expr(&items[0], temp_offset)
            }
            Node::Literal {
                value: LiteralValue::Integer(n),
                ..
            } => {
                let dst = temp_offset + self.alloc_temp()?;
                self.ops.push(IntOp::LoadConst { dst, val: *n });
                Some(dst)
            }
            Node::Literal {
                value: LiteralValue::Number(s),
                ..
            } => {
                let val = parse_v1_pure_int(s)?;
                if self.reject_noncanonical_lit && val.to_string() != s.trim() {
                    return None;
                }
                let dst = temp_offset + self.alloc_temp()?;
                self.ops.push(IntOp::LoadConst { dst, val });
                Some(dst)
            }
            Node::Literal {
                value: LiteralValue::Bool(b),
                ..
            } => {
                let dst = temp_offset + self.alloc_temp()?;
                self.ops.push(IntOp::LoadConst {
                    dst,
                    val: if *b { 1 } else { 0 },
                });
                Some(dst)
            }
            Node::Var { name, .. } => {
                if self.allow_a_index && name.eq_ignore_ascii_case("a_index") {
                    let dst = temp_offset + self.alloc_temp()?;
                    self.ops.push(IntOp::LoadAIndex { dst });
                    return Some(dst);
                }
                if self.allow_self_call {
                    let key = name.to_ascii_lowercase();
                    if let Some(pos) = self.var_keys.iter().position(|k| k == &key) {
                        if pos >= 128 || (self.defined & (1u128 << pos)) == 0 {
                            return None;
                        }
                        return Some(pos as u16);
                    }
                    return None;
                }
                // For loops: reserve variable IDs separately in `var_keys`, remap after compile.
                let reg = self.intern_var(name, false)?;
                // Encode var register with high bit (0x8000) so we relocate after all vars are known.
                Some(0x8000 | reg)
            }
            Node::Unary { op, operand, .. } => {
                let prev = core::mem::replace(&mut self.reject_noncanonical_lit, false);
                let src = self.emit_expr(operand, temp_offset);
                self.reject_noncanonical_lit = prev;
                let src = src?;
                let dst = temp_offset + self.alloc_temp()?;
                match op {
                    UnaryOp::Negate => self.ops.push(IntOp::Neg { dst, src }),
                    UnaryOp::Plus => return Some(src),
                    UnaryOp::BitwiseNot => self.ops.push(IntOp::BitNot { dst, src }),
                    UnaryOp::Not | UnaryOp::NotWord => self.ops.push(IntOp::Not { dst, src }),
                    _ => return None,
                }
                Some(dst)
            }
            Node::Binary {
                op, left, right, ..
            } => {
                let prev = core::mem::replace(&mut self.reject_noncanonical_lit, false);
                // Fast immediate specialization for `+ const` and `& const`.
                if let Some(imm) = int_literal_of(right) {
                    if *op == BinaryOp::Add {
                        let a = self.emit_expr(left, temp_offset);
                        self.reject_noncanonical_lit = prev;
                        let a = a?;
                        let dst = temp_offset + self.alloc_temp()?;
                        self.ops.push(IntOp::AddImm { dst, src: a, imm });
                        return Some(dst);
                    }
                    if *op == BinaryOp::Subtract {
                        let a = self.emit_expr(left, temp_offset);
                        self.reject_noncanonical_lit = prev;
                        let a = a?;
                        let dst = temp_offset + self.alloc_temp()?;
                        self.ops.push(IntOp::AddImm {
                            dst,
                            src: a,
                            imm: imm.wrapping_neg(),
                        });
                        return Some(dst);
                    }
                    if *op == BinaryOp::BitwiseAnd {
                        let a = self.emit_expr(left, temp_offset);
                        self.reject_noncanonical_lit = prev;
                        let a = a?;
                        let dst = temp_offset + self.alloc_temp()?;
                        self.ops.push(IntOp::BitAndImm { dst, src: a, imm });
                        return Some(dst);
                    }
                }
                let a = self.emit_expr(left, temp_offset);
                let b = a.and_then(|_| self.emit_expr(right, temp_offset));
                self.reject_noncanonical_lit = prev;
                let a = a?;
                let b = b?;
                let dst = temp_offset + self.alloc_temp()?;
                let instr = match op {
                    BinaryOp::Add => IntOp::Add { dst, a, b },
                    BinaryOp::Subtract => IntOp::Sub { dst, a, b },
                    BinaryOp::Multiply => IntOp::Mul { dst, a, b },
                    BinaryOp::BitwiseAnd => IntOp::BitAnd { dst, a, b },
                    BinaryOp::BitwiseOr => IntOp::BitOr { dst, a, b },
                    BinaryOp::BitwiseXor => IntOp::BitXor { dst, a, b },
                    BinaryOp::Less => IntOp::Lt { dst, a, b },
                    BinaryOp::LessEqual => IntOp::Le { dst, a, b },
                    BinaryOp::Greater => IntOp::Gt { dst, a, b },
                    BinaryOp::GreaterEqual => IntOp::Ge { dst, a, b },
                    BinaryOp::Equal | BinaryOp::StrictEqual => IntOp::Eq { dst, a, b },
                    BinaryOp::NotEqual | BinaryOp::StrictNotEqual => IntOp::Ne { dst, a, b },
                    _ => return None,
                };
                self.ops.push(instr);
                Some(dst)
            }
            Node::Call {
                name, arguments, ..
            } if self.allow_self_call
                && name.eq_ignore_ascii_case(&self.self_name)
                && arguments.len() == self.self_arity
                && !self.var_keys.iter().any(|k| k == &self.self_name) =>
            {
                let mut arg_regs = Vec::with_capacity(arguments.len());
                for arg in arguments {
                    arg_regs.push(self.emit_expr(arg, temp_offset)?);
                }
                let arg_base = temp_offset + self.alloc_temp_block(arguments.len())?;
                for (i, src) in arg_regs.into_iter().enumerate() {
                    self.ops.push(IntOp::Copy {
                        dst: arg_base + i as u16,
                        src,
                    });
                }
                let dst = temp_offset + self.alloc_temp()?;
                self.ops.push(IntOp::SelfCall {
                    dst,
                    arg_base,
                    argc: arguments.len() as u8,
                });
                Some(dst)
            }
            _ => None,
        }
    }

    fn emit_stmt(
        &mut self,
        node: &Node,
        temp_offset: u16,
        dialect: &dyn crate::dialect::Dialect,
    ) -> Option<()> {
        match node {
            Node::Assign {
                name, op, value, ..
            } => {
                match op {
                    AssignOp::Set => {
                        // Evaluate RHS BEFORE interning `name` so `foo := Foo` rejects unassigned reads.
                        let prev = self.reject_noncanonical_lit;
                        if self.is_v1 {
                            self.reject_noncanonical_lit = true;
                        }
                        let src = self.emit_expr(value, temp_offset);
                        self.reject_noncanonical_lit = prev;
                        let src = src?;
                        let dst = if self.allow_self_call {
                            let key = name.to_ascii_lowercase();
                            if is_non_local_int_fn_name(name, &key, dialect) {
                                return None;
                            }
                            let id = if let Some(pos) = self.var_keys.iter().position(|k| k == &key)
                            {
                                pos as u16
                            } else if self.allow_new_locals && self.var_keys.len() < 128 {
                                let id = self.var_keys.len() as u16;
                                self.var_names.push(name.clone());
                                self.var_keys.push(key);
                                self.var_written.push(true);
                                id
                            } else {
                                return None;
                            };
                            if (id as usize) < 128 {
                                self.defined |= 1u128 << id;
                            }
                            id
                        } else {
                            0x8000 | self.intern_var(name, true)?
                        };
                        self.ops.push(IntOp::Copy { dst, src });
                    }
                    AssignOp::Add | AssignOp::Subtract | AssignOp::Multiply => {
                        let dst = if self.allow_self_call {
                            let key = name.to_ascii_lowercase();
                            if is_non_local_int_fn_name(name, &key, dialect) {
                                return None;
                            }
                            let pos = self.var_keys.iter().position(|k| k == &key)?;
                            if pos >= 128 || (self.defined & (1u128 << pos)) == 0 {
                                return None;
                            }
                            pos as u16
                        } else {
                            0x8000 | self.intern_var(name, true)?
                        };
                        match op {
                            AssignOp::Add => {
                                if let Some(imm) = int_literal_of(value) {
                                    self.ops.push(IntOp::AddImm { dst, src: dst, imm });
                                } else {
                                    let rhs = self.emit_expr(value, temp_offset)?;
                                    self.ops.push(IntOp::Add {
                                        dst,
                                        a: dst,
                                        b: rhs,
                                    });
                                }
                            }
                            AssignOp::Subtract => {
                                if let Some(imm) = int_literal_of(value) {
                                    self.ops.push(IntOp::AddImm {
                                        dst,
                                        src: dst,
                                        imm: imm.wrapping_neg(),
                                    });
                                } else {
                                    let rhs = self.emit_expr(value, temp_offset)?;
                                    self.ops.push(IntOp::Sub {
                                        dst,
                                        a: dst,
                                        b: rhs,
                                    });
                                }
                            }
                            AssignOp::Multiply => {
                                let rhs = self.emit_expr(value, temp_offset)?;
                                self.ops.push(IntOp::Mul {
                                    dst,
                                    a: dst,
                                    b: rhs,
                                });
                            }
                            _ => unreachable!(),
                        }
                    }
                    _ => return None,
                }
                Some(())
            }
            Node::Expression { value, .. } => {
                if let Node::Unary { op, operand, .. } = &**value
                    && let Node::Var { name, .. } = &**operand
                {
                    let delta = match op {
                        UnaryOp::PreIncrement | UnaryOp::PostIncrement => 1i64,
                        UnaryOp::PreDecrement | UnaryOp::PostDecrement => -1i64,
                        _ => return None,
                    };
                    let dst = if self.allow_self_call {
                        let key = name.to_ascii_lowercase();
                        if is_non_local_int_fn_name(name, &key, dialect) {
                            return None;
                        }
                        let pos = self.var_keys.iter().position(|k| k == &key)?;
                        if pos >= 128 || (self.defined & (1u128 << pos)) == 0 {
                            return None;
                        }
                        pos as u16
                    } else {
                        0x8000 | self.intern_var(name, true)?
                    };
                    self.ops.push(IntOp::AddImm {
                        dst,
                        src: dst,
                        imm: delta,
                    });
                    return Some(());
                }
                None
            }
            Node::Block { body, .. } => {
                for s in body {
                    self.emit_stmt(s, temp_offset, dialect)?;
                }
                Some(())
            }
            Node::If {
                branches,
                otherwise,
                ..
            } => {
                let pre_defined = self.defined;
                let mut merged = u128::MAX;
                let mut end_jumps = Vec::with_capacity(branches.len());
                for br in branches {
                    if !br.tail.is_empty() {
                        return None;
                    }
                    if self.allow_self_call {
                        self.defined = pre_defined;
                    }
                    let cond = self.emit_expr(&br.condition, temp_offset)?;
                    let jf_idx = self.ops.len();
                    self.ops.push(IntOp::JumpIfFalse { cond, target: 0 });
                    for s in &br.body {
                        self.emit_stmt(s, temp_offset, dialect)?;
                    }
                    if self.allow_self_call && !stmts_definitely_return(&br.body) {
                        merged &= self.defined;
                    }
                    let j_end = self.ops.len();
                    self.ops.push(IntOp::Jump { target: 0 });
                    end_jumps.push(j_end);
                    let next_pc = self.ops.len() as u32;
                    if let IntOp::JumpIfFalse { target, .. } = &mut self.ops[jf_idx] {
                        *target = next_pc;
                    }
                }
                if self.allow_self_call {
                    self.defined = pre_defined;
                }
                for s in otherwise {
                    self.emit_stmt(s, temp_offset, dialect)?;
                }
                if self.allow_self_call {
                    if otherwise.is_empty() || !stmts_definitely_return(otherwise) {
                        merged &= self.defined;
                    }
                    self.defined = if merged == u128::MAX {
                        pre_defined
                    } else {
                        merged
                    };
                }
                let end_pc = self.ops.len() as u32;
                for j_idx in end_jumps {
                    if let IntOp::Jump { target } = &mut self.ops[j_idx] {
                        *target = end_pc;
                    }
                }
                Some(())
            }
            Node::Return {
                value: Some(expr),
                tail,
                ..
            } if self.allow_self_call && tail.is_empty() => {
                let src = self.emit_expr(expr, temp_offset)?;
                self.ops.push(IntOp::Return { src });
                Some(())
            }
            _ => None,
        }
    }
}

fn relocate_regs(ops: &mut [IntOp], var_count: u16) {
    let map = |r: &mut u16| {
        if (*r & 0x8000) != 0 {
            *r &= 0x7FFF;
        } else {
            *r += var_count;
        }
    };
    for op in ops {
        match op {
            IntOp::LoadConst { dst, .. } | IntOp::LoadAIndex { dst } => map(dst),
            IntOp::Copy { dst, src }
            | IntOp::Neg { dst, src }
            | IntOp::BitNot { dst, src }
            | IntOp::Not { dst, src }
            | IntOp::AddImm { dst, src, .. }
            | IntOp::BitAndImm { dst, src, .. } => {
                map(dst);
                map(src);
            }
            IntOp::Add { dst, a, b }
            | IntOp::Sub { dst, a, b }
            | IntOp::Mul { dst, a, b }
            | IntOp::BitAnd { dst, a, b }
            | IntOp::BitOr { dst, a, b }
            | IntOp::BitXor { dst, a, b }
            | IntOp::Lt { dst, a, b }
            | IntOp::Le { dst, a, b }
            | IntOp::Gt { dst, a, b }
            | IntOp::Ge { dst, a, b }
            | IntOp::Eq { dst, a, b }
            | IntOp::Ne { dst, a, b } => {
                map(dst);
                map(a);
                map(b);
            }
            IntOp::JumpIfFalse { cond, .. } => map(cond),
            IntOp::Return { src } => map(src),
            IntOp::Jump { .. } | IntOp::SelfCall { .. } => {}
        }
    }
}

#[inline(always)]
fn exec_int_ops(ops: &[IntOp], regs: &mut [i64], a_index: i64, v1_bitnot: bool) {
    let mut pc = 0usize;
    let len = ops.len();
    while pc < len {
        match ops[pc] {
            IntOp::LoadConst { dst, val } => regs[dst as usize] = val,
            IntOp::LoadAIndex { dst } => regs[dst as usize] = a_index,
            IntOp::Copy { dst, src } => regs[dst as usize] = regs[src as usize],
            IntOp::Neg { dst, src } => regs[dst as usize] = regs[src as usize].wrapping_neg(),
            IntOp::BitNot { dst, src } => {
                let v = regs[src as usize];
                regs[dst as usize] = if v1_bitnot && (0..=0xFFFF_FFFF).contains(&v) {
                    (!(v as u32)) as i64
                } else {
                    !v
                };
            }
            IntOp::Not { dst, src } => regs[dst as usize] = (regs[src as usize] == 0) as i64,
            IntOp::Add { dst, a, b } => {
                regs[dst as usize] = regs[a as usize].wrapping_add(regs[b as usize]);
            }
            IntOp::Sub { dst, a, b } => {
                regs[dst as usize] = regs[a as usize].wrapping_sub(regs[b as usize]);
            }
            IntOp::Mul { dst, a, b } => {
                regs[dst as usize] = regs[a as usize].wrapping_mul(regs[b as usize]);
            }
            IntOp::BitAnd { dst, a, b } => {
                regs[dst as usize] = regs[a as usize] & regs[b as usize];
            }
            IntOp::BitOr { dst, a, b } => {
                regs[dst as usize] = regs[a as usize] | regs[b as usize];
            }
            IntOp::BitXor { dst, a, b } => {
                regs[dst as usize] = regs[a as usize] ^ regs[b as usize];
            }
            IntOp::Lt { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] < regs[b as usize]) as i64;
            }
            IntOp::Le { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] <= regs[b as usize]) as i64;
            }
            IntOp::Gt { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] > regs[b as usize]) as i64;
            }
            IntOp::Ge { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] >= regs[b as usize]) as i64;
            }
            IntOp::Eq { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] == regs[b as usize]) as i64;
            }
            IntOp::Ne { dst, a, b } => {
                regs[dst as usize] = (regs[a as usize] != regs[b as usize]) as i64;
            }
            IntOp::AddImm { dst, src, imm } => {
                regs[dst as usize] = regs[src as usize].wrapping_add(imm);
            }
            IntOp::BitAndImm { dst, src, imm } => {
                regs[dst as usize] = regs[src as usize] & imm;
            }
            IntOp::JumpIfFalse { cond, target } => {
                if regs[cond as usize] == 0 {
                    pc = target as usize;
                    continue;
                }
            }
            IntOp::Jump { target } => {
                pc = target as usize;
                continue;
            }
            IntOp::SelfCall { .. } | IntOp::Return { .. } => break,
        }
        pc += 1;
    }
}

fn compile_int_fn(
    function: &Function,
    dialect: &dyn crate::dialect::Dialect,
) -> Option<Rc<IntFnProgram>> {
    if !function.closure.is_empty()
        || function.is_variadic
        || function.has_by_ref
        || function.has_optional
        || function.has_nested_functions
        || !function.distinct_params
        || function.force_local
        || !function.declarations.globals.is_empty()
        || !function.declarations.statics.is_empty()
        || function.parameters.len() > 8
        || function.body.is_empty()
    {
        return None;
    }
    // Check function only uses local/default variables (no `global`/`static` declarations).
    if function.declarations.assume_global || function.declarations.assume_static {
        return None;
    }
    // Use fixed temp offset 128 so variable IDs and temps never collide even if new locals appear.
    let mut c = IntCompiler::new_fn(&function.name, &function.parameters)?;
    let temp_offset = 128u16;
    for s in &function.body {
        c.emit_stmt(s, temp_offset, dialect)?;
    }
    if c.ops.iter().any(|op| matches!(op, IntOp::SelfCall { .. }))
        && !stmts_definitely_return(&function.body)
    {
        return None;
    }
    let var_count = c.var_keys.len() as u16;
    if var_count > temp_offset {
        return None;
    }
    // Compact temp registers right after `var_count` for tight cache locality.
    let shift = temp_offset - var_count;
    for op in &mut c.ops {
        let map = |r: &mut u16| {
            if *r >= temp_offset {
                *r -= shift;
            }
        };
        match op {
            IntOp::LoadConst { dst, .. } | IntOp::LoadAIndex { dst } => map(dst),
            IntOp::Copy { dst, src }
            | IntOp::Neg { dst, src }
            | IntOp::BitNot { dst, src }
            | IntOp::Not { dst, src }
            | IntOp::AddImm { dst, src, .. }
            | IntOp::BitAndImm { dst, src, .. } => {
                map(dst);
                map(src);
            }
            IntOp::Add { dst, a, b }
            | IntOp::Sub { dst, a, b }
            | IntOp::Mul { dst, a, b }
            | IntOp::BitAnd { dst, a, b }
            | IntOp::BitOr { dst, a, b }
            | IntOp::BitXor { dst, a, b }
            | IntOp::Lt { dst, a, b }
            | IntOp::Le { dst, a, b }
            | IntOp::Gt { dst, a, b }
            | IntOp::Ge { dst, a, b }
            | IntOp::Eq { dst, a, b }
            | IntOp::Ne { dst, a, b } => {
                map(dst);
                map(a);
                map(b);
            }
            IntOp::JumpIfFalse { cond, .. } => map(cond),
            IntOp::Return { src } => map(src),
            IntOp::SelfCall { dst, arg_base, .. } => {
                map(dst);
                map(arg_base);
            }
            IntOp::Jump { .. } => {}
        }
    }
    let total_regs = (var_count as usize) + (c.next_temp as usize);
    Some(Rc::new(IntFnProgram {
        total_regs,
        ops: c.ops,
        line: function.body.first().map(|n| n.line()).unwrap_or(0),
    }))
}

impl<'a> Runtime<'a> {
    fn fast_int_env_ok(&self) -> bool {
        if !self.macro_overlays.is_empty() || self.slow_threshold > 0 {
            return false;
        }
        if self.dialect.is_the_v1() && self.integer_format != IntegerFormat::Decimal {
            return false;
        }
        #[cfg(feature = "std")]
        if self.trace
            || self.shared_globals.is_some()
            || self.trace_recorder.is_some()
            || self.debugger.is_some()
        {
            return false;
        }
        true
    }

    fn load_int_vars(&self, prog: &IntLoopProgram, regs: &mut [i64]) -> bool {
        if prog.is_local {
            let Some(scope_cell) = self.scopes.last() else {
                return false;
            };
            let scope = scope_cell.borrow();
            for (i, key) in prog.var_keys.iter().enumerate() {
                if !self.is_valid_local_fast_key(&scope, key) {
                    return false;
                }
                match scope.get(key) {
                    Some(Value::Int(n)) => regs[i] = *n,
                    _ => return false,
                }
            }
        } else {
            let allow_v1_num_text = self.dialect.is_the_v1();
            for (i, key) in prog.var_keys.iter().enumerate() {
                match self.variables.get(key) {
                    Some(Value::Int(n)) => regs[i] = *n,
                    Some(Value::Text(t)) if allow_v1_num_text => {
                        let s = t.as_str();
                        if let Ok(n) = s.parse::<i64>()
                            && n.to_string() == s
                        {
                            regs[i] = n;
                        } else {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
        }
        true
    }

    fn store_int_vars(&mut self, prog: &IntLoopProgram, regs: &[i64]) {
        if prog.is_local {
            if let Some(scope_cell) = self.scopes.last() {
                let mut scope = scope_cell.borrow_mut();
                for (i, key) in prog.var_keys.iter().enumerate() {
                    if prog.var_written[i] {
                        scope.insert(key.clone(), Value::Int(regs[i]));
                    }
                }
            }
        } else {
            for (i, key) in prog.var_keys.iter().enumerate() {
                if prog.var_written[i] {
                    self.variables.insert(key.clone(), Value::Int(regs[i]));
                }
            }
        }
    }

    fn compile_int_loop(
        &self,
        condition: Option<&Node>,
        body: &[Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
    ) -> Option<IntLoopProgram> {
        if !self.fast_int_env_ok()
            || until.is_some()
            || otherwise.as_ref().is_some_and(|v| !v.is_empty())
            || body.is_empty()
        {
            return None;
        }
        // For v1: only compile counted loops (when condition is None) and require non-empty
        // pre-existing Int variables (verified in `load_int_vars`).
        if self.dialect.is_the_v1() && condition.is_some() {
            return None;
        }
        let is_local = !self.scopes.is_empty();
        if self.dialect.is_the_v1() && is_local {
            return None;
        }
        let mut c = IntCompiler::new_loop(self.dialect.is_the_v1());
        let cond_reg = if let Some(cond) = condition {
            Some(c.emit_expr(cond, 0)?)
        } else {
            None
        };
        let cond_ops = core::mem::take(&mut c.ops);
        for stmt in body {
            c.emit_stmt(stmt, 0, self.dialect)?;
        }
        let mut body_ops = c.ops;
        let var_count = c.var_keys.len() as u16;
        let mut cond_ops = cond_ops;
        relocate_regs(&mut cond_ops, var_count);
        relocate_regs(&mut body_ops, var_count);
        let cond_reg = cond_reg.map(|mut r| {
            if (r & 0x8000) != 0 {
                r &= 0x7FFF;
            } else {
                r += var_count;
            }
            r
        });
        let total_regs = (var_count as usize) + (c.next_temp as usize);
        Some(IntLoopProgram {
            var_names: c.var_names,
            var_keys: c.var_keys,
            var_written: c.var_written,
            total_regs,
            ops: body_ops,
            cond_reg,
            cond_ops,
            is_local,
            stmts_per_turn: body.len(),
            line: body.first().map(|n| n.line()).unwrap_or(0),
        })
    }

    pub(super) fn try_run_fast_int_loop(
        &mut self,
        body: &[Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
        count: i64,
    ) -> Option<Result<(), RuntimeFailure>> {
        let prog = self.compile_int_loop(None, body, until, otherwise)?;
        let mut regs = vec![0i64; prog.total_regs];
        if !self.load_int_vars(&prog, &mut regs) {
            return None;
        }
        let mut turn = 1i64;
        let mut last_pump = self.now_ms();
        let has_pump = self.has_active_pump_sources();
        let chunk_max = if has_pump { 256i64 } else { 4096i64 };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;
        let ops = &prog.ops;
        let _ = &prog.var_names;

        let res = (|| -> Result<(), RuntimeFailure> {
            while turn <= count {
                let chunk_end = count.min(turn.saturating_add(chunk_max - 1));
                if check_steps {
                    let turns = (chunk_end - turn + 1) as usize;
                    self.steps_taken += turns.saturating_mul(prog.stmts_per_turn);
                    if self.steps_taken > Self::MAX_STEPS {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "the script ran more than {} statements",
                                Self::MAX_STEPS
                            ),
                            line: prog.line,
                        }));
                    }
                }
                if check_budget && self.elapsed_ms() >= timeout_ms {
                    return Err(RuntimeFailure::Timeout(Timeout {
                        seconds: self.timeout.as_secs_f64(),
                    }));
                }
                let v1_bitnot = self.dialect.is_the_v1();
                while turn <= chunk_end {
                    exec_int_ops(ops, &mut regs, turn, v1_bitnot);
                    turn += 1;
                }
                if turn <= count {
                    let now = self.now_ms();
                    if now.saturating_sub(last_pump) >= 10 {
                        last_pump = now;
                        self.store_int_vars(&prog, &regs);
                        self.the_fast_loop_is_pumped()?;
                        if !self.load_int_vars(&prog, &mut regs) {
                            // Pump mutated a loop variable to a non-Int; fall back cleanly.
                            self.set_a_index(turn);
                            let mut t = turn;
                            while t <= count {
                                self.set_a_index(t);
                                let flow = the_flow_of_a_loop_body(self.run_block(body));
                                if matches!(flow, TheFlowOfALoop::Break) {
                                    break;
                                }
                                if let TheFlowOfALoop::Out(f) = flow {
                                    return Err(f);
                                }
                                t += 1;
                            }
                            return Ok(());
                        }
                        if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                            return Err(jump);
                        }
                    }
                }
            }
            Ok(())
        })();
        self.store_int_vars(&prog, &regs);
        Some(res)
    }

    pub(super) fn try_run_fast_int_while(
        &mut self,
        condition: &Node,
        body: &[Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
    ) -> Option<Result<(), RuntimeFailure>> {
        let prog = self.compile_int_loop(Some(condition), body, until, otherwise)?;
        let cond_reg = prog.cond_reg?;
        let mut regs = vec![0i64; prog.total_regs];
        if !self.load_int_vars(&prog, &mut regs) {
            return None;
        }
        let mut turn = 1i64;
        let mut last_pump = self.now_ms();
        let has_pump = self.has_active_pump_sources();
        let chunk_max = if has_pump { 256i64 } else { 4096i64 };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;

        let res = (|| -> Result<(), RuntimeFailure> {
            loop {
                let mut left = chunk_max;
                let mut done = false;
                let v1_bitnot = self.dialect.is_the_v1();
                while left > 0 {
                    exec_int_ops(&prog.cond_ops, &mut regs, turn, v1_bitnot);
                    if regs[cond_reg as usize] == 0 {
                        done = true;
                        break;
                    }
                    exec_int_ops(&prog.ops, &mut regs, turn, v1_bitnot);
                    turn += 1;
                    left -= 1;
                }
                let ran = (chunk_max - left) as usize;
                if check_steps {
                    self.steps_taken += ran.saturating_mul(prog.stmts_per_turn);
                    if self.steps_taken > Self::MAX_STEPS {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "the script ran more than {} statements",
                                Self::MAX_STEPS
                            ),
                            line: prog.line,
                        }));
                    }
                }
                if done {
                    break;
                }
                if check_budget && self.elapsed_ms() >= timeout_ms {
                    return Err(RuntimeFailure::Timeout(Timeout {
                        seconds: self.timeout.as_secs_f64(),
                    }));
                }
                let now = self.now_ms();
                if now.saturating_sub(last_pump) >= 10 {
                    last_pump = now;
                    self.store_int_vars(&prog, &regs);
                    self.the_fast_loop_is_pumped()?;
                    if !self.load_int_vars(&prog, &mut regs) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "loop variable changed type during pump".to_string(),
                            line: prog.line,
                        }));
                    }
                    if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                        return Err(jump);
                    }
                }
            }
            Ok(())
        })();
        self.store_int_vars(&prog, &regs);
        Some(res)
    }

    pub(super) fn try_run_fast_int_fn(
        &mut self,
        function: &Function,
        values: &[Value],
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        if self.dialect.is_the_v1() || !self.fast_int_env_ok() {
            return None;
        }
        if values.len() != function.parameters.len()
            || !values.iter().all(|v| matches!(v, Value::Int(_)))
        {
            return None;
        }
        let prog = {
            let cached = function.fast_int_fn.borrow();
            if let Some(opt) = &*cached {
                opt.clone()?
            } else {
                drop(cached);
                let compiled = compile_int_fn(function, self.dialect);
                *function.fast_int_fn.borrow_mut() = Some(compiled.clone());
                compiled?
            }
        };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;
        let max_depth = Self::MAX_DEPTH.saturating_sub(self.depth);
        let mut reg_pool: Vec<i64> = Vec::with_capacity(prog.total_regs * 32);
        reg_pool.resize(prog.total_regs, 0);
        for (i, v) in values.iter().enumerate() {
            if let Value::Int(n) = v {
                reg_pool[i] = *n;
            }
        }
        let mut call_count = 0usize;
        let ops = &prog.ops;
        let stride = prog.total_regs;
        let fn_line = if prog.line != 0 { prog.line } else { line };
        let res = self.exec_int_fn_rec(
            ops,
            stride,
            0,
            &mut reg_pool,
            0,
            max_depth,
            &mut call_count,
            check_steps,
            check_budget,
            timeout_ms,
            fn_line,
        );
        match res {
            Ok(Some(n)) => {
                self.last_call_was_blank_return = false;
                self.last_call_returned_value = true;
                Some(Ok(Value::Int(n)))
            }
            Ok(None) => {
                let answer = self.the_blank_return_of(function.has_explicit_return);
                self.last_call_was_blank_return = matches!(answer, Value::Unset);
                self.last_call_returned_value = false;
                Some(Ok(answer))
            }
            Err(e) => Some(Err(e)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn exec_int_fn_rec(
        &mut self,
        ops: &[IntOp],
        stride: usize,
        base: usize,
        pool: &mut Vec<i64>,
        depth: usize,
        max_depth: usize,
        calls: &mut usize,
        check_steps: bool,
        check_budget: bool,
        timeout_ms: u64,
        line: u32,
    ) -> Result<Option<i64>, RuntimeFailure> {
        *calls += 1;
        if depth >= max_depth {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Function recursion limit exceeded.".to_string(),
                line,
            }));
        }
        if (*calls & 4095) == 0 {
            if check_steps {
                self.steps_taken += 4096;
                if self.steps_taken > Self::MAX_STEPS {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!(
                            "the script ran more than {} statements",
                            Self::MAX_STEPS
                        ),
                        line,
                    }));
                }
            }
            if check_budget && self.elapsed_ms() >= timeout_ms {
                return Err(RuntimeFailure::Timeout(Timeout {
                    seconds: self.timeout.as_secs_f64(),
                }));
            }
        }
        let mut pc = 0usize;
        let len = ops.len();
        while pc < len {
            match ops[pc] {
                IntOp::LoadConst { dst, val } => pool[base + dst as usize] = val,
                IntOp::Copy { dst, src } => {
                    pool[base + dst as usize] = pool[base + src as usize];
                }
                IntOp::Neg { dst, src } => {
                    pool[base + dst as usize] = pool[base + src as usize].wrapping_neg();
                }
                IntOp::BitNot { dst, src } => {
                    pool[base + dst as usize] = !pool[base + src as usize];
                }
                IntOp::Not { dst, src } => {
                    pool[base + dst as usize] = (pool[base + src as usize] == 0) as i64;
                }
                IntOp::Add { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize].wrapping_add(pool[base + b as usize]);
                }
                IntOp::Sub { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize].wrapping_sub(pool[base + b as usize]);
                }
                IntOp::Mul { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize].wrapping_mul(pool[base + b as usize]);
                }
                IntOp::BitAnd { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize] & pool[base + b as usize];
                }
                IntOp::BitOr { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize] | pool[base + b as usize];
                }
                IntOp::BitXor { dst, a, b } => {
                    pool[base + dst as usize] =
                        pool[base + a as usize] ^ pool[base + b as usize];
                }
                IntOp::Lt { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] < pool[base + b as usize]) as i64;
                }
                IntOp::Le { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] <= pool[base + b as usize]) as i64;
                }
                IntOp::Gt { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] > pool[base + b as usize]) as i64;
                }
                IntOp::Ge { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] >= pool[base + b as usize]) as i64;
                }
                IntOp::Eq { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] == pool[base + b as usize]) as i64;
                }
                IntOp::Ne { dst, a, b } => {
                    pool[base + dst as usize] =
                        (pool[base + a as usize] != pool[base + b as usize]) as i64;
                }
                IntOp::AddImm { dst, src, imm } => {
                    pool[base + dst as usize] = pool[base + src as usize].wrapping_add(imm);
                }
                IntOp::BitAndImm { dst, src, imm } => {
                    pool[base + dst as usize] = pool[base + src as usize] & imm;
                }
                IntOp::JumpIfFalse { cond, target } => {
                    if pool[base + cond as usize] == 0 {
                        pc = target as usize;
                        continue;
                    }
                }
                IntOp::Jump { target } => {
                    pc = target as usize;
                    continue;
                }
                IntOp::SelfCall {
                    dst,
                    arg_base,
                    argc,
                } => {
                    let child_base = base + stride;
                    if pool.len() < child_base + stride {
                        pool.resize(child_base + stride, 0);
                    }
                    let ab = base + arg_base as usize;
                    for i in 0..argc as usize {
                        pool[child_base + i] = pool[ab + i];
                    }
                    let rv = self.exec_int_fn_rec(
                        ops,
                        stride,
                        child_base,
                        pool,
                        depth + 1,
                        max_depth,
                        calls,
                        check_steps,
                        check_budget,
                        timeout_ms,
                        line,
                    )?
                    .unwrap_or(0);
                    pool[base + dst as usize] = rv;
                }
                IntOp::Return { src } => return Ok(Some(pool[base + src as usize])),
                IntOp::LoadAIndex { dst } => pool[base + dst as usize] = 0,
            }
            pc += 1;
        }
        Ok(None)
    }
}
