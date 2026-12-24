use super::*;

impl<'a> Runtime<'a> {

    /// Try to compile a counted loop body onto register slots.
    ///
    /// Runs simple counted loops (global or v2 function-local) on pre-resolved
    /// `Vec<Value>` registers without per-statement bookkeeping or map lookups.
    /// `If` branches with arbitrary bodies compile as `FastBranch::Cold`: on
    /// the untaken path they cost only the register condition evaluation, and
    /// when taken they flush registers, execute via `run_block`, and reload.
    pub(super) fn compile_fast_loop<'b>(
        &self,
        body: &'b [Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
    ) -> Option<CompiledFastLoop<'b>> {
        // A macro of the AHK_H has no scope of its own: the registers of the
        // fast paths are the slots of the innermost scope, which is the
        // scope of the caller, and the overlay of the macro is not one of
        // them.
        if !self.macro_overlays.is_empty() {
            return None;
        }
        #[cfg(feature = "std")]
        if self.trace
            || self.shared_globals.is_some()
            || self.trace_recorder.is_some()
            || self.debugger.is_some()
        {
            return None;
        }
        if self.slow_threshold > 0
            || until.is_some()
            || otherwise.as_ref().is_some_and(|v| !v.is_empty())
            || body.is_empty()
        {
            return None;
        }
        let is_local = !self.scopes.is_empty();
        if self.dialect.is_the_v1() {
            return None;
        }
        let allow_v2 = true;
        let allow_numget =
            allow_v2 && !self.numget_shadowed && self.builtin_values.borrow().is_empty();
        let mut compiler = FastCompiler {
            is_local,
            allow_v2,
            allow_numget,
            names: Vec::new(),
            keys: Vec::new(),
            written: Vec::new(),
        };
        let mut stmts = Vec::with_capacity(body.len());
        for statement in body {
            stmts.push(self.compile_fast_stmt(statement, &mut compiler)?);
        }
        // In a function-local scope, every register variable must already exist
        // as a plain (non-VarRef) entry in the innermost scope and not be
        // declared static or global. This guarantees register load/flush is
        // 100% equivalent to normal scope resolution.
        if is_local {
            let scope = self.scopes.last()?.borrow();
            for key in &compiler.keys {
                if !self.is_valid_local_fast_key(&scope, key) {
                    return None;
                }
            }
        }
        let line = body.first().map(|n| n.line()).unwrap_or(0);
        Some(CompiledFastLoop {
            names: compiler.names,
            keys: compiler.keys,
            written: compiler.written,
            stmts,
            is_local,
            line,
        })
    }

    /// Try to compile a `while` loop (condition + body) onto register slots.
    pub(super) fn compile_fast_while<'b>(
        &self,
        condition: &'b Node,
        body: &'b [Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
    ) -> Option<(FastExpr<'b>, CompiledFastLoop<'b>)> {
        if !self.macro_overlays.is_empty() {
            return None;
        }
        #[cfg(feature = "std")]
        if self.trace
            || self.shared_globals.is_some()
            || self.trace_recorder.is_some()
            || self.debugger.is_some()
        {
            return None;
        }
        if self.slow_threshold > 0
            || self.dialect.is_the_v1()
            || until.is_some()
            || otherwise.as_ref().is_some_and(|v| !v.is_empty())
            || body.is_empty()
        {
            return None;
        }
        let is_local = !self.scopes.is_empty();
        let allow_numget = !self.numget_shadowed && self.builtin_values.borrow().is_empty();
        let mut compiler = FastCompiler {
            is_local,
            allow_v2: true,
            allow_numget,
            names: Vec::new(),
            keys: Vec::new(),
            written: Vec::new(),
        };
        let cond = self.compile_fast_expr(condition, &mut compiler)?;
        let mut stmts = Vec::with_capacity(body.len());
        for statement in body {
            stmts.push(self.compile_fast_stmt(statement, &mut compiler)?);
        }
        if is_local {
            let scope = self.scopes.last()?.borrow();
            for key in &compiler.keys {
                if !self.is_valid_local_fast_key(&scope, key) {
                    return None;
                }
            }
        }
        let line = body.first().map(|n| n.line()).unwrap_or(0);
        Some((
            cond,
            CompiledFastLoop {
                names: compiler.names,
                keys: compiler.keys,
                written: compiler.written,
                stmts,
                is_local,
                line,
            },
        ))
    }

    /// Run a pre-compiled `while` loop on flat register slots.
    pub(super) fn run_compiled_fast_while(
        &mut self,
        condition: FastExpr<'_>,
        compiled: CompiledFastLoop<'_>,
    ) -> Result<(), RuntimeFailure> {
        let mut registers: Vec<Value> = vec![Value::Unset; compiled.keys.len()];
        self.reload_fast_registers(&compiled, &mut registers);
        let mut caches = FastCaches::default();
        let mut turn = 1i64;
        let mut last_pump = self.now_ms();
        let has_pump = self.has_active_pump_sources();
        let pump_mask = if has_pump { 255i64 } else { 4095i64 };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;
        let stmts_per_turn = compiled.stmts.len();

        let outcome = (|| -> Result<(), RuntimeFailure> {
            loop {
                let cond_val = self.eval_fast_expr(
                    &condition,
                    &compiled,
                    &mut registers,
                    &mut caches,
                    turn,
                )?;
                if !self.the_value_is_true(&cond_val) {
                    break;
                }
                if check_steps {
                    self.steps_taken += stmts_per_turn;
                    if self.steps_taken > Self::MAX_STEPS {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "the script ran more than {} statements",
                                Self::MAX_STEPS
                            ),
                            line: compiled.line,
                        }));
                    }
                }
                if (turn & pump_mask) == 0 || (turn == 1 && check_budget && timeout_ms == 0) {
                    if check_budget && self.elapsed_ms() >= timeout_ms {
                        return Err(RuntimeFailure::Timeout(Timeout {
                            seconds: self.timeout.as_secs_f64(),
                        }));
                    }
                    let now = self.now_ms();
                    if now.saturating_sub(last_pump) >= 10 {
                        last_pump = now;
                        self.flush_fast_registers(&compiled, &registers, true);
                        self.the_fast_loop_is_pumped()?;
                        self.reload_fast_registers(&compiled, &mut registers);
                        caches.clear();
                        if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                            return Err(jump);
                        }
                    }
                }
                let mut body_turn = turn;
                match self.exec_fast_stmts(
                    &compiled.stmts,
                    &compiled,
                    &mut registers,
                    &mut caches,
                    &mut body_turn,
                )? {
                    FastFlow::Next | FastFlow::Continue => {}
                    FastFlow::Break => break,
                }
                turn += 1;
            }
            Ok(())
        })();
        self.flush_fast_registers(&compiled, &registers, true);
        outcome
    }

    #[inline]
    pub(super) fn builtin_prototype_is_clean(&self, class: &str) -> bool {
        if self.classes.contains_key(class) {
            return false;
        }
        let class_values = self.class_values.borrow();
        for c in [class, "object", "any"] {
            if let Some(Value::Object(cv)) = class_values.get(c)
                && let Some(Value::Object(proto)) = cv.borrow().value_ref("prototype")
                    && proto.borrow().properties.len() > 1 {
                        return false;
                    }
        }
        true
    }

    pub(super) fn compile_fast_for<'b>(
        &self,
        variables: &[String],
        object: &Value,
        body: &'b [Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
    ) -> Option<(FastForCollection, CompiledFastFor<'b>)> {
        if !self.macro_overlays.is_empty() {
            return None;
        }
        #[cfg(feature = "std")]
        if self.trace
            || self.shared_globals.is_some()
            || self.trace_recorder.is_some()
            || self.debugger.is_some()
        {
            return None;
        }
        if self.slow_threshold > 0
            || self.dialect.is_the_v1()
            || self.dialect.the_for_is_the_one_of_the_v1()
            || until.is_some()
            || otherwise.as_ref().is_some_and(|v| !v.is_empty())
            || body.is_empty()
            || variables.is_empty()
            || variables.len() > 2
        {
            return None;
        }
        let collection = if self.builtin_prototype_is_clean("array")
            && let Some(state) = crate::classes::array::plain_state(object)
        {
            FastForCollection::Array(state)
        } else if self.builtin_prototype_is_clean("map")
            && let Some(state) = crate::classes::map::plain_state(object)
        {
            FastForCollection::Map(state)
        } else {
            return None;
        };
        if variables.len() == 2
            && !variables[0].is_empty()
            && !variables[1].is_empty()
            && *the_borrowed_key(&variables[0]) == *the_borrowed_key(&variables[1])
        {
            return None;
        }
        let is_local = !self.scopes.is_empty();
        let allow_numget = !self.numget_shadowed && self.builtin_values.borrow().is_empty();
        let mut compiler = FastCompiler {
            is_local,
            allow_v2: true,
            allow_numget,
            names: Vec::new(),
            keys: Vec::new(),
            written: Vec::new(),
        };
        let var0 = if !variables[0].is_empty() {
            Some(self.intern_fast_reg(&variables[0], true, &mut compiler)?)
        } else {
            None
        };
        let var1 = if variables.len() == 2 && !variables[1].is_empty() {
            Some(self.intern_fast_reg(&variables[1], true, &mut compiler)?)
        } else {
            None
        };
        let mut stmts = Vec::with_capacity(body.len());
        for statement in body {
            stmts.push(self.compile_fast_stmt(statement, &mut compiler)?);
        }
        if is_local {
            let scope = self.scopes.last()?.borrow();
            for key in &compiler.keys {
                if !self.is_valid_local_fast_key(&scope, key) {
                    return None;
                }
            }
        }
        let line = body.first().map(|n| n.line()).unwrap_or(0);
        Some((
            collection,
            CompiledFastFor {
                loop_body: CompiledFastLoop {
                    names: compiler.names,
                    keys: compiler.keys,
                    written: compiler.written,
                    stmts,
                    is_local,
                    line,
                },
                arity: variables.len(),
                var0,
                var1,
            },
        ))
    }

    pub(super) fn run_compiled_fast_for(
        &mut self,
        collection: FastForCollection,
        compiled_for: CompiledFastFor<'_>,
    ) -> Result<(), RuntimeFailure> {
        let compiled = compiled_for.loop_body;
        let mut registers: Vec<Value> = vec![Value::Unset; compiled.keys.len()];
        self.reload_fast_registers(&compiled, &mut registers);
        let mut caches = FastCaches::default();
        let mut at = 0usize;
        let mut turn = 1i64;
        let mut last_pump = self.now_ms();
        let has_pump = self.has_active_pump_sources();
        let pump_mask = if has_pump { 255i64 } else { 4095i64 };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;
        let stmts_per_turn = compiled.stmts.len();

        let outcome = (|| -> Result<(), RuntimeFailure> {
            loop {
                match &collection {
                    FastForCollection::Array(state_cell) => {
                        let Some(elem) = crate::classes::array::fast_for_at(state_cell, at) else {
                            break;
                        };
                        if compiled_for.arity == 1 {
                            if let Some(r0) = compiled_for.var0 {
                                registers[r0] = elem;
                            }
                        } else {
                            if let Some(r0) = compiled_for.var0 {
                                registers[r0] = Value::Int(at as i64 + 1);
                            }
                            if let Some(r1) = compiled_for.var1 {
                                registers[r1] = elem;
                            }
                        }
                        at += 1;
                    }
                    FastForCollection::Map(map_cell) => {
                        let Some((k, v, next_at)) = crate::classes::map::the_pair_at(map_cell, at)
                        else {
                            break;
                        };
                        if compiled_for.arity == 1 {
                            if let Some(r0) = compiled_for.var0 {
                                registers[r0] = k;
                            }
                        } else {
                            if let Some(r0) = compiled_for.var0 {
                                registers[r0] = k;
                            }
                            if let Some(r1) = compiled_for.var1 {
                                registers[r1] = v;
                            }
                        }
                        at = next_at;
                    }
                }
                if check_steps {
                    self.steps_taken += stmts_per_turn;
                    if self.steps_taken > Self::MAX_STEPS {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "the script ran more than {} statements",
                                Self::MAX_STEPS
                            ),
                            line: compiled.line,
                        }));
                    }
                }
                if (turn & pump_mask) == 0 || (turn == 1 && check_budget && timeout_ms == 0) {
                    if check_budget && self.elapsed_ms() >= timeout_ms {
                        return Err(RuntimeFailure::Timeout(Timeout {
                            seconds: self.timeout.as_secs_f64(),
                        }));
                    }
                    let now = self.now_ms();
                    if now.saturating_sub(last_pump) >= 10 {
                        last_pump = now;
                        self.flush_fast_registers(&compiled, &registers, true);
                        self.the_fast_loop_is_pumped()?;
                        self.reload_fast_registers(&compiled, &mut registers);
                        caches.clear();
                        if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                            return Err(jump);
                        }
                    }
                }
                let mut body_turn = turn;
                match self.exec_fast_stmts(
                    &compiled.stmts,
                    &compiled,
                    &mut registers,
                    &mut caches,
                    &mut body_turn,
                )? {
                    FastFlow::Next | FastFlow::Continue => {}
                    FastFlow::Break => break,
                }
                turn += 1;
            }
            Ok(())
        })();
        self.flush_fast_registers(&compiled, &registers, true);
        outcome
    }

    pub(super) fn intern_fast_reg(
        &self,
        name: &str,
        is_write: bool,
        compiler: &mut FastCompiler,
    ) -> Option<usize> {
        if !self.the_name_is_a_fast_variable(name) {
            return None;
        }
        let key = the_borrowed_key(name);
        if let Some(pos) = compiler.keys.iter().position(|k| k == &*key) {
            if is_write {
                compiler.written[pos] = true;
            }
            return Some(pos);
        }
        let pos = compiler.names.len();
        compiler.names.push(name.to_string());
        compiler.keys.push(key.to_string());
        compiler.written.push(is_write);
        Some(pos)
    }

    pub(super) fn compile_fast_stmt<'b>(
        &self,
        statement: &'b Node,
        compiler: &mut FastCompiler,
    ) -> Option<FastStmt<'b>> {
        match statement {
            Node::Assign {
                name,
                op,
                value,
                line,
            } => {
                let expr = self.compile_fast_expr(value, compiler)?;
                let target = self.intern_fast_reg(name, true, compiler)?;
                Some(FastStmt::Assign {
                    target,
                    op: *op,
                    value: expr,
                    line: *line,
                })
            }
            Node::Expression { value, .. } => match value.as_ref() {
                Node::Unary { op, operand, line } => {
                    let delta = match op {
                        crate::ast::UnaryOp::PostIncrement | crate::ast::UnaryOp::PreIncrement => {
                            1i64
                        }
                        crate::ast::UnaryOp::PostDecrement | crate::ast::UnaryOp::PreDecrement => {
                            -1i64
                        }
                        _ => return None,
                    };
                    let Node::Var { name, .. } = operand.as_ref() else {
                        return None;
                    };
                    let target = self.intern_fast_reg(name, true, compiler)?;
                    Some(FastStmt::IncDec {
                        target,
                        delta,
                        line: *line,
                    })
                }
                Node::Call { .. } if compiler.allow_v2 => {
                    let expr = self.compile_fast_expr(value, compiler)?;
                    Some(FastStmt::Expr(expr))
                }
                Node::MethodCall {
                    target,
                    name: MemberName::Text(method),
                    arguments,
                    line,
                } if compiler.allow_v2
                    && method.eq_ignore_ascii_case("push")
                    && !self.dialect.policy().parser.the_chain_may_be_skipped
                    && arguments.len() == 1 =>
                {
                    let Node::Var {
                        name: var_name,
                        line: target_line,
                    } = target.as_ref()
                    else {
                        return None;
                    };
                    let arg = self.compile_fast_expr(&arguments[0], compiler)?;
                    let reg = self.intern_fast_reg(var_name, false, compiler)?;
                    Some(FastStmt::ArrayPush {
                        target: reg,
                        target_line: *target_line,
                        method_name: method.as_str(),
                        arg,
                        raw_args: arguments.as_slice(),
                        line: *line,
                    })
                }
                _ => None,
            },
            Node::Call { .. } if compiler.allow_v2 => {
                let expr = self.compile_fast_expr(statement, compiler)?;
                Some(FastStmt::Expr(expr))
            }
            Node::MethodCall {
                target,
                name: MemberName::Text(method),
                arguments,
                line,
            } if compiler.allow_v2
                && method.eq_ignore_ascii_case("push")
                && !self.dialect.policy().parser.the_chain_may_be_skipped
                && arguments.len() == 1 =>
            {
                let Node::Var {
                    name: var_name,
                    line: target_line,
                } = target.as_ref()
                else {
                    return None;
                };
                let arg = self.compile_fast_expr(&arguments[0], compiler)?;
                let reg = self.intern_fast_reg(var_name, false, compiler)?;
                Some(FastStmt::ArrayPush {
                    target: reg,
                    target_line: *target_line,
                    method_name: method.as_str(),
                    arg,
                    raw_args: arguments.as_slice(),
                    line: *line,
                })
            }
            Node::AssignIndex {
                target,
                index,
                also,
                op,
                value,
                line,
            } if compiler.allow_v2 && also.is_empty() && !self.dialect.policy().parser.the_chain_may_be_skipped => {
                let Node::Var {
                    name: var_name,
                    line: target_line,
                } = target.as_ref()
                else {
                    return None;
                };
                let idx_expr = self.compile_fast_expr(index, compiler)?;
                let val_expr = self.compile_fast_expr(value, compiler)?;
                let reg = self.intern_fast_reg(var_name, false, compiler)?;
                Some(FastStmt::AssignIndex {
                    target: reg,
                    target_line: *target_line,
                    index: idx_expr,
                    op: *op,
                    value: val_expr,
                    line: *line,
                })
            }
            Node::AssignProperty {
                target,
                name,
                op,
                value,
                line,
            } if compiler.allow_v2 => {
                let MemberName::Text(prop) = name else {
                    return None;
                };
                let key = the_key_of(prop);
                if key == "base" || key == "__class" {
                    return None;
                }
                let Node::Var {
                    name: var_name,
                    line: target_line,
                } = target.as_ref()
                else {
                    return None;
                };
                let expr = self.compile_fast_expr(value, compiler)?;
                let reg = self.intern_fast_reg(var_name, false, compiler)?;
                Some(FastStmt::AssignProp {
                    target: reg,
                    target_line: *target_line,
                    name: Text::from_str_slice(prop),
                    key,
                    op: *op,
                    value: expr,
                    line: *line,
                })
            }
            Node::If {
                branches,
                otherwise,
                ..
            } if compiler.allow_v2 && branches.len() == 1 && branches[0].tail.is_empty() => {
                let condition = self.compile_fast_expr(&branches[0].condition, compiler)?;
                let then_branch = self.compile_fast_branch(&branches[0].body, compiler);
                let else_branch = if otherwise.is_empty() {
                    None
                } else {
                    Some(self.compile_fast_branch(otherwise, compiler))
                };
                Some(FastStmt::If {
                    condition,
                    then_branch,
                    else_branch,
                })
            }
            _ => None,
        }
    }

    pub(super) fn compile_fast_branch<'b>(
        &self,
        body: &'b [Node],
        compiler: &mut FastCompiler,
    ) -> FastBranch<'b> {
        let saved_len = compiler.names.len();
        let saved_written = compiler.written.clone();
        let mut compiled = Vec::with_capacity(body.len());
        for stmt in body {
            match self.compile_fast_stmt(stmt, compiler) {
                Some(fast) => compiled.push(fast),
                None => {
                    compiler.names.truncate(saved_len);
                    compiler.keys.truncate(saved_len);
                    compiler.written = saved_written;
                    return FastBranch::Cold(body);
                }
            }
        }
        if compiler.is_local && compiler.keys.len() > saved_len {
            let ok = self.scopes.last().is_some_and(|scope| {
                let map = scope.borrow();
                compiler.keys[saved_len..]
                    .iter()
                    .all(|key| self.is_valid_local_fast_key(&map, key))
            });
            if !ok {
                compiler.names.truncate(saved_len);
                compiler.keys.truncate(saved_len);
                compiler.written = saved_written;
                return FastBranch::Cold(body);
            }
        }
        FastBranch::Fast(compiled)
    }

    pub(super) fn is_valid_local_fast_key(&self, scope: &ScopeMap, key: &str) -> bool {
        if self.is_declared_static(key) || self.lives_in_the_script(key) {
            return false;
        }
        match scope.get(key) {
            Some(Value::Reference(_)) => false,
            Some(_) => true,
            None => {
                !self.dialect.is_the_v1()
                    && self.the_enclosing_scope_count() == 0
                    && (self.statics.is_empty() || self.the_static_of_the_frame(key).is_none())
                    && (self.is_declared_local(key)
                        || (!self.variables.contains_key(key)
                            && self.read_shared_global(key).is_none()))
                    && crate::variables::spelled(key).is_none()
                    && !THE_BUILT_INS_OF_THE_EVENT.contains(&key)
            }
        }
    }

    /// Whether a name is a variable of the script that the fast path may
    /// read and write: not a built-in, not a function, not a class.
    pub(super) fn the_name_is_a_fast_variable(&self, name: &str) -> bool {
        let key = the_borrowed_key(name);
        !key.starts_with("a_")
            && &*key != "unset"
            && !self.functions.contains_key(&*key)
            && !self.classes.contains_key(&*key)
            && !crate::classes::is_type(&key)
    }

    /// Whether a call target `name` is shadowed by a local variable, parameter,
    /// static declaration, or enclosing closure variable in the current scope.
    fn the_call_is_shadowed(&self, name: &str, compiler: &FastCompiler) -> bool {
        let key = the_borrowed_key(name);
        (compiler.is_local
            && self
                .scopes
                .last()
                .is_some_and(|scope| scope.borrow().contains_key(&key)))
            || self.is_declared_local(&key)
            || self.the_frame_takes_the_name(&key)
            || self.is_declared_static(&key)
            || (self.the_enclosing_scope_count() > 0 && self.the_scope_around_has(&key))
    }

    pub(super) fn compile_fast_expr<'b>(
        &self,
        expression: &'b Node,
        compiler: &mut FastCompiler,
    ) -> Option<FastExpr<'b>> {
        match expression {
            Node::Literal { value, line } => match value {
                crate::ast::LiteralValue::Integer(n) => Some(FastExpr::Int(*n)),
                crate::ast::LiteralValue::Float(n) => Some(FastExpr::Float(*n)),
                crate::ast::LiteralValue::Bool(b) => Some(FastExpr::Int(*b as i64)),
                // The text of a literal: the name of a variable in it is the
                // name of the scope that writes it, and the reading happens
                // in every turn, the way the generic path reads it.
                crate::ast::LiteralValue::Text(text) if compiler.allow_v2 => {
                    if text.contains('%') {
                        Some(FastExpr::InterpolatedText(text.clone(), *line))
                    } else {
                        Some(FastExpr::Text(text.clone()))
                    }
                }
                _ => None,
            },
            Node::Var { name, line } => {
                if compiler.allow_v2 && name.eq_ignore_ascii_case("A_Index") {
                    return Some(FastExpr::AIndex);
                }
                let reg = self.intern_fast_reg(name, false, compiler)?;
                Some(FastExpr::Reg(reg, *line))
            }
            Node::Group { items, .. } if items.len() == 1 => {
                self.compile_fast_expr(&items[0], compiler)
            }
            Node::Unary { op, operand, line } => {
                if !matches!(
                    op,
                    crate::ast::UnaryOp::Negate
                        | crate::ast::UnaryOp::Plus
                        | crate::ast::UnaryOp::Not
                        | crate::ast::UnaryOp::NotWord
                        | crate::ast::UnaryOp::BitwiseNot
                ) {
                    return None;
                }
                let inner = self.compile_fast_expr(operand, compiler)?;
                Some(FastExpr::Unary {
                    op: *op,
                    operand: Box::new(inner),
                    line: *line,
                })
            }
            Node::Binary {
                op,
                left,
                right,
                line,
            } => {
                use crate::ast::BinaryOp::*;
                let allowed = match op {
                    Add | Subtract | Multiply | Divide | IntegerDivide | Power | BitwiseAnd
                    | BitwiseOr | BitwiseXor | ShiftLeft | ShiftRight | ShiftRightUnsigned => true,
                    Equal | NotEqual | StrictEqual | StrictNotEqual | Less | Greater
                    | LessEqual | GreaterEqual | And | Or
                        if compiler.allow_v2 =>
                    {
                        true
                    }
                    _ => false,
                };
                if !allowed {
                    return None;
                }
                let l = self.compile_fast_expr(left, compiler)?;
                let r = self.compile_fast_expr(right, compiler)?;
                Some(FastExpr::Binary {
                    op: *op,
                    left: Box::new(l),
                    right: Box::new(r),
                    line: *line,
                })
            }
            Node::Call {
                name,
                arguments,
                line,
            } if compiler.allow_numget
                && name.eq_ignore_ascii_case("NumGet")
                && (arguments.len() == 2 || arguments.len() == 3) =>
            {
                let type_node = if arguments.len() == 3 {
                    &arguments[2]
                } else {
                    &arguments[1]
                };
                let Node::Literal {
                    value: crate::ast::LiteralValue::Text(type_text),
                    ..
                } = type_node
                else {
                    return None;
                };
                let kind = crate::classes::buffer::number_type(type_text)?;
                let source = self.compile_fast_expr(&arguments[0], compiler)?;
                let offset = if arguments.len() == 3 {
                    self.compile_fast_expr(&arguments[1], compiler)?
                } else {
                    FastExpr::Int(0)
                };
                Some(FastExpr::NumGet {
                    source: Box::new(source),
                    offset: Box::new(offset),
                    kind,
                    line: *line,
                })
            }
            // The write of a number into a buffer: `NumPut("Int64", 1, buf,
            // 0)`. The type of the number is resolved here, when the loop
            // is compiled, and the name of it is not matched in every turn.
            //
            // The name must not be shadowed by a function of the script:
            // the call of it is the call of the function.
            Node::Call {
                name,
                arguments,
                line,
            } if compiler.allow_numget
                && name.eq_ignore_ascii_case("NumPut")
                && (arguments.len() == 3 || arguments.len() == 4)
                && !self.functions.contains_key(&*the_borrowed_key(name)) =>
            {
                let Node::Literal {
                    value: crate::ast::LiteralValue::Text(type_text),
                    ..
                } = &arguments[0]
                else {
                    return None;
                };
                let kind = crate::classes::buffer::number_type(type_text)?;
                let value = self.compile_fast_expr(&arguments[1], compiler)?;
                let target = self.compile_fast_expr(&arguments[2], compiler)?;
                let offset = if arguments.len() == 4 {
                    self.compile_fast_expr(&arguments[3], compiler)?
                } else {
                    FastExpr::Int(0)
                };
                Some(FastExpr::NumPut {
                    value: Box::new(value),
                    target: Box::new(target),
                    offset: Box::new(offset),
                    kind,
                    line: *line,
                })
            }
            // The call of a method of a value: `c.Inc(1)`.
            //
            // The name of the method is the text of the source, and it is
            // read where it is written: the name is not looked up in every
            // turn. The target of the call is the value of an expression of
            // the loop.
            //
            // The arguments are read by the call of the method itself, the
            // way the generic path reads them, and the generic path reads
            // the variables of the script: the loop keeps its variables in
            // the registers, and the value of a variable of the loop is not
            // in the script while the loop runs. The arguments of the call
            // are therefore the ones that read nothing.
            Node::MethodCall {
                target,
                name,
                arguments,
                line,
            } if compiler.allow_v2 => {
                let MemberName::Text(method) = name else {
                    return None;
                };
                if !arguments
                    .iter()
                    .all(|argument| matches!(argument, Node::Literal { .. }))
                {
                    return None;
                }
                let target = self.compile_fast_expr(target, compiler)?;
                Some(FastExpr::MethodCall {
                    target: Box::new(target),
                    name: Text::from_str_slice(method),
                    arguments,
                    line: *line,
                })
            }
            Node::Property { target, name, line } if compiler.allow_v2 => {
                let MemberName::Text(prop) = name else {
                    return None;
                };
                let Node::Var {
                    name: var_name,
                    line: reg_line,
                } = target.as_ref()
                else {
                    return None;
                };
                if prop.eq_ignore_ascii_case("ptr") {
                    let reg = self.intern_fast_reg(var_name, false, compiler)?;
                    return Some(FastExpr::BufferPtr {
                        target: reg,
                        line: *line,
                    });
                }
                let key = the_key_of(prop);
                if key == "base" || key == "__class" {
                    return None;
                }
                let reg = self.intern_fast_reg(var_name, false, compiler)?;
                Some(FastExpr::Prop {
                    target: reg,
                    reg_line: *reg_line,
                    name: Text::from_str_slice(prop),
                    key,
                    line: *line,
                })
            }
            Node::Index {
                target,
                index,
                also,
                line,
            } if compiler.allow_v2 && also.is_empty() && !self.dialect.policy().parser.the_chain_may_be_skipped => {
                let Node::Var {
                    name: var_name,
                    line: target_line,
                } = target.as_ref()
                else {
                    return None;
                };
                let idx_expr = self.compile_fast_expr(index, compiler)?;
                let reg = self.intern_fast_reg(var_name, false, compiler)?;
                Some(FastExpr::Index {
                    target: reg,
                    target_line: *target_line,
                    index: Box::new(idx_expr),
                    line: *line,
                })
            }
            // The call of a function of the script: the name of it is the
            // text of the source, and it is read where it is written.
            //
            // The arguments are the values of the loop, and they are read
            // from the registers of it: the generic path reads the
            // variables of the script, and the value of a variable of the
            // loop is not in the script while the loop runs.
            //
            // A function of the script wins over the built-in of the same
            // name, and the call of it is the one of the script: this arm
            // comes before the arm of the built-in for that reason.
            Node::Call {
                name,
                arguments,
                line,
            } if compiler.allow_v2
                && self.functions.contains_key(&*the_borrowed_key(name))
                && !self.the_call_is_shadowed(name, compiler)
                && arguments.len() <= 8
                && !arguments
                    .iter()
                    .any(|argument| matches!(argument, Node::Spread { .. } | Node::Empty { .. })) =>
            {
                let mut compiled = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    compiled.push(self.compile_fast_expr(argument, compiler)?);
                }
                Some(FastExpr::FuncCall {
                    name: Text::from_str_slice(name),
                    arguments: compiled,
                    line: *line,
                })
            }
            // The call of a built-in: the row of it is resolved here, when
            // the loop is compiled, and the name of the call is not looked
            // up in every turn.
            //
            // The name must not be shadowed. A function of the script with
            // that name wins over the built-in (`call` asks the functions of
            // the script first), and a class type of the runtime with that
            // name wins over it too. A variable of the script cannot
            // shadow it: the tree refuses at the load to write a variable
            // with the name of a built-in ("This Func cannot be used as an
            // output variable.").
            Node::Call {
                name,
                arguments,
                line,
            } if compiler.allow_v2 => {
                if name.eq_ignore_ascii_case("isset") || self.the_call_is_shadowed(name, compiler) {
                    return None;
                }
                let key = the_borrowed_key(name);
                if self.functions.contains_key(&*key)
                    || crate::classes::is_type_of_the_key(&key)
                    || !self.builtin_values.borrow().is_empty()
                {
                    return None;
                }
                #[cfg(feature = "std")]
                let builtin = lookup_builtin_fast(
                    self.dialect.builtins(),
                    name,
                    Some(crate::builtins::BuiltinKind::Function),
                )?;
                #[cfg(not(feature = "std"))]
                let builtin = self.dialect.builtins().iter().find(|b| {
                    b.kind == crate::builtins::BuiltinKind::Function
                        && b.name.eq_ignore_ascii_case(name)
                })?;
                // The call of a built-in that the dialect does not carry as
                // a function is not the call of a function.
                if builtin.kind != crate::builtins::BuiltinKind::Function
                    || arguments.len() > 8
                    || arguments.len()
                        < self
                            .dialect
                            .the_minimum_of_a_builtin(builtin.name, builtin.min)
                            as usize
                    || (self.dialect.the_maximum_of_a_builtin(builtin.name, builtin.max) < 255
                        && arguments.len()
                            > self
                                .dialect
                                .the_maximum_of_a_builtin(builtin.name, builtin.max) as usize)
                    || self
                        .dialect
                        .the_parameters_that_may_not_be_left_out(builtin.name)
                        .iter()
                        .any(|n| arguments.len() < *n as usize)
                {
                    return None;
                }
                let mut compiled = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    compiled.push(self.compile_fast_expr(argument, compiler)?);
                }
                let wants = if crate::builtins::has_wants(builtin.name) {
                    let row: Vec<crate::builtins::Wants> = (0..arguments.len())
                        .map(|i| crate::builtins::wants(builtin.name, i))
                        .collect();
                    if row.iter().any(|w| !matches!(w, crate::builtins::Wants::Value)) {
                        Some(row.into_boxed_slice())
                    } else {
                        None
                    }
                } else {
                    None
                };
                Some(FastExpr::Builtin {
                    builtin,
                    arguments: compiled,
                    wants,
                    line: *line,
                })
            }
            _ => None,
        }
    }

    pub(super) fn flush_fast_registers(
        &mut self,
        compiled: &CompiledFastLoop<'_>,
        registers: &[Value],
        only_written: bool,
    ) {
        if compiled.is_local {
            if let Some(scope) = self.scopes.last() {
                let mut map = scope.borrow_mut();
                for ((key, value), is_written) in compiled
                    .keys
                    .iter()
                    .zip(registers.iter())
                    .zip(compiled.written.iter())
                {
                    if !only_written || *is_written {
                        if matches!(value, Value::Unset) {
                            if *is_written {
                                map.remove(key);
                            }
                        } else {
                            map.insert(key.as_str(), value.clone());
                        }
                    }
                }
            }
        } else {
            for ((key, value), is_written) in compiled
                .keys
                .iter()
                .zip(registers.iter())
                .zip(compiled.written.iter())
            {
                if !only_written || *is_written {
                    if matches!(value, Value::Unset) {
                        if *is_written {
                            self.variables.remove(key);
                        }
                    } else {
                        self.write_the_global(key, value.clone());
                    }
                }
            }
        }
    }

    pub(super) fn reload_fast_registers(
        &self,
        compiled: &CompiledFastLoop<'_>,
        registers: &mut [Value],
    ) {
        if compiled.is_local {
            if let Some(scope) = self.scopes.last() {
                let map = scope.borrow();
                for (key, slot) in compiled.keys.iter().zip(registers.iter_mut()) {
                    *slot = map.get(key).cloned().unwrap_or(Value::Unset);
                }
            }
        } else {
            for (key, slot) in compiled.keys.iter().zip(registers.iter_mut()) {
                *slot = self.variables.get(key).cloned().unwrap_or(Value::Unset);
            }
        }
    }

    /// Run a pre-compiled counted loop on flat register slots.
    pub(super) fn run_compiled_fast_loop(
        &mut self,
        compiled: CompiledFastLoop<'_>,
        count: i64,
    ) -> Result<(), RuntimeFailure> {
        let mut registers: Vec<Value> = vec![Value::Unset; compiled.keys.len()];
        self.reload_fast_registers(&compiled, &mut registers);
        let mut caches = FastCaches::default();
        let mut turn = 1i64;
        let mut last_pump = self.now_ms();
        let has_pump = self.has_active_pump_sources();
        let pump_mask = if has_pump { 255i64 } else { 4095i64 };
        let timeout_ms = self.timeout.as_millis() as u64;
        let check_budget = !self.no_budget;
        let check_steps = !self.no_budget && !self.persistent;
        let stmts_per_turn = compiled.stmts.len();

        let outcome = (|| -> Result<(), RuntimeFailure> {
            while turn <= count {
                if check_steps {
                    self.steps_taken += stmts_per_turn;
                    if self.steps_taken > Self::MAX_STEPS {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: format!(
                                "the script ran more than {} statements",
                                Self::MAX_STEPS
                            ),
                            line: compiled.line,
                        }));
                    }
                }
                if (turn & pump_mask) == 0 || (turn == 1 && check_budget && timeout_ms == 0) {
                    if check_budget && self.elapsed_ms() >= timeout_ms {
                        return Err(RuntimeFailure::Timeout(Timeout {
                            seconds: self.timeout.as_secs_f64(),
                        }));
                    }
                    let now = self.now_ms();
                    if now.saturating_sub(last_pump) >= 10 {
                        last_pump = now;
                        self.flush_fast_registers(&compiled, &registers, true);
                        self.the_fast_loop_is_pumped()?;
                        self.reload_fast_registers(&compiled, &mut registers);
                        caches.clear();
                        if let Some(jump) = self.the_jump_the_pump_asked_for.take() {
                            return Err(jump);
                        }
                    }
                }
                match self.exec_fast_stmts(
                    &compiled.stmts,
                    &compiled,
                    &mut registers,
                    &mut caches,
                    &mut turn,
                )? {
                    FastFlow::Next | FastFlow::Continue => {}
                    FastFlow::Break => break,
                }
                turn += 1;
            }
            Ok(())
        })();
        self.flush_fast_registers(&compiled, &registers, true);
        outcome
    }

    pub(super) fn exec_fast_stmts(
        &mut self,
        stmts: &[FastStmt<'_>],
        compiled: &CompiledFastLoop<'_>,
        registers: &mut [Value],
        caches: &mut FastCaches,
        turn: &mut i64,
    ) -> Result<FastFlow, RuntimeFailure> {
        for stmt in stmts {
            match stmt {
                FastStmt::Assign {
                    target,
                    op,
                    value,
                    line,
                } => {
                    let val = self.eval_fast_expr(
                        value,
                        compiled,
                        registers,
                        caches,
                        *turn,
                    )?;
                    let allow_text_fast = !self.dialect.policy().parser.legacy_commands;
                    let slot = &mut registers[*target];
                    match (op, slot, val) {
                        (AssignOp::Set, slot, val) => *slot = val,
                        (AssignOp::Add, Value::Int(lhs), Value::Int(rhs)) => {
                            *lhs = lhs.wrapping_add(rhs);
                        }
                        (AssignOp::Subtract, Value::Int(lhs), Value::Int(rhs)) => {
                            *lhs = lhs.wrapping_sub(rhs);
                        }
                        (AssignOp::Multiply, Value::Int(lhs), Value::Int(rhs)) => {
                            *lhs = lhs.wrapping_mul(rhs);
                        }
                        (AssignOp::Concat, Value::Text(lhs), Value::Text(rhs)) => {
                            lhs.push_str(rhs.as_str());
                        }
                        (
                            AssignOp::Concat,
                            Value::Text(lhs),
                            other @ (Value::Int(_) | Value::Float(_)),
                        ) if allow_text_fast => {
                            lhs.push_str(&other.to_text());
                        }
                        (op, slot, val) => {
                            let current = if matches!(slot, Value::Unset) {
                                None
                            } else {
                                Some(slot.clone())
                            };
                            *slot = self.apply_assign(
                                *op,
                                &compiled.names[*target],
                                current,
                                val,
                                *line,
                            )?;
                        }
                    }
                }
                FastStmt::IncDec {
                    target,
                    delta,
                    line,
                } => {
                    let slot = &mut registers[*target];
                    if let Value::Int(number) = slot {
                        *number = number.wrapping_add(*delta);
                    } else {
                        let current = if matches!(slot, Value::Unset) {
                            None
                        } else {
                            Some(slot.clone())
                        };
                        *slot = self.apply_assign(
                            AssignOp::Add,
                            &compiled.names[*target],
                            current,
                            Value::Int(*delta),
                            *line,
                        )?;
                    }
                }
                FastStmt::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let cond = self.eval_fast_expr(
                        condition,
                        compiled,
                        registers,
                        caches,
                        *turn,
                    )?;
                    let chosen = if self.the_value_is_true(&cond) {
                        Some(then_branch)
                    } else {
                        else_branch.as_ref()
                    };
                    if let Some(branch) = chosen {
                        match branch {
                            FastBranch::Fast(inner) => {
                                match self.exec_fast_stmts(
                                    inner, compiled, registers, caches, turn,
                                )? {
                                    FastFlow::Next => {}
                                    flow => return Ok(flow),
                                }
                            }
                            FastBranch::Cold(cold_stmts) => {
                                self.flush_fast_registers(compiled, registers, true);
                                self.set_a_index(*turn);
                                caches.clear();
                                let flow = the_flow_of_a_loop_body(self.run_block(cold_stmts));
                                self.reload_fast_registers(compiled, registers);
                                match flow {
                                    TheFlowOfALoop::Next => {
                                        *turn = self.the_index_of_the_turn();
                                    }
                                    TheFlowOfALoop::Continue => {
                                        *turn = self.the_index_of_the_turn();
                                        return Ok(FastFlow::Continue);
                                    }
                                    TheFlowOfALoop::Break => return Ok(FastFlow::Break),
                                    TheFlowOfALoop::Out(failure) => return Err(failure),
                                }
                            }
                        }
                    }
                }
                FastStmt::Expr(expr) => {
                    if let FastExpr::NumPut {
                        value,
                        target,
                        offset,
                        kind,
                        line,
                    } = expr
                    {
                        self.eval_fast_numput(
                            value,
                            target,
                            offset,
                            *kind,
                            *line,
                            false,
                            compiled,
                            registers,
                            caches,
                            *turn,
                        )?;
                    } else {
                        // Nothing reads the value of a statement, so the
                        // value of a call that answered no value is tolerated:
                        // measured on the binary of v2.1-alpha.39, the `F()`
                        // of a statement runs for a function `F` that answers
                        // `unset`.
                        self.the_no_value_is_tolerated = true;
                        self.eval_fast_expr(expr, compiled, registers, caches, *turn)?;
                    }
                }
                FastStmt::AssignProp {
                    target,
                    target_line,
                    name,
                    key,
                    op,
                    value,
                    line,
                } => {
                    let val = self.eval_fast_expr(
                        value,
                        compiled,
                        registers,
                        caches,
                        *turn,
                    )?;
                    if !matches!(val, Value::Unset | Value::Skipped)
                        && let Value::Object(cell) = &registers[*target] {
                            let id = cell.identity();
                            let mut borrowed = cell.borrow_mut();
                            let is_plain = if caches.plain_obj_id == Some(id) {
                                true
                            } else if borrowed.class != "prototype"
                                && !borrowed.properties.contains_key(CLASS_NAME)
                                && self.class_has_no_accessors(&borrowed.class)
                            {
                                caches.plain_obj_id = Some(id);
                                true
                            } else {
                                false
                            };
                            if is_plain
                                && let Some(prop) = borrowed.properties.get_mut(key.as_str()) {
                                    match (op, &mut prop.value, &val) {
                                        (
                                            AssignOp::Set,
                                            slot @ (Value::Int(_) | Value::Float(_) | Value::Text(_)),
                                            _,
                                        ) => {
                                            *slot = val;
                                            continue;
                                        }
                                        (AssignOp::Add, Value::Int(lhs), Value::Int(rhs)) => {
                                            *lhs = lhs.wrapping_add(*rhs);
                                            continue;
                                        }
                                        (AssignOp::Subtract, Value::Int(lhs), Value::Int(rhs)) => {
                                            *lhs = lhs.wrapping_sub(*rhs);
                                            continue;
                                        }
                                        (AssignOp::Multiply, Value::Int(lhs), Value::Int(rhs)) => {
                                            *lhs = lhs.wrapping_mul(*rhs);
                                            continue;
                                        }
                                        _ => {}
                                    }
                                }
                        }
                    caches.clear();
                    self.write_fast_prop_slow(
                        (&compiled.names[*target], &registers[*target], *target_line),
                        name.as_str(),
                        *op,
                        val,
                        *line,
                    )?;
                }
                FastStmt::ArrayPush {
                    target,
                    target_line,
                    method_name,
                    arg,
                    raw_args,
                    line,
                } => {
                    let target_val = match &registers[*target] {
                        Value::Unset => {
                            if self.dialect.policy().runtime.unset_is_blank {
                                Value::Text("".into())
                            } else {
                                return Err(self.the_unassigned_failure(
                                    &compiled.names[*target],
                                    *target_line,
                                ));
                            }
                        }
                        other => other.clone(),
                    };
                    let pre_is_array = if let Value::Object(cell) = &target_val {
                        let id = cell.identity();
                        (caches
                            .arr_state
                            .as_ref()
                            .is_some_and(|(cached_id, _)| *cached_id == id))
                            || (self.builtin_prototype_is_clean("array")
                                && crate::classes::array::plain_state(&target_val).is_some())
                    } else {
                        false
                    };
                    if pre_is_array {
                        let val = self.eval_fast_expr(
                            arg,
                            compiled,
                            registers,
                            caches,
                            *turn,
                        )?;
                        if let Value::Object(cell) = &target_val {
                            let id = cell.identity();
                            let post_state = if let Some((cached_id, state_cell)) = &caches.arr_state
                                && *cached_id == id
                            {
                                Some(state_cell.clone())
                            } else if self.builtin_prototype_is_clean("array")
                                && let Some(state_cell) =
                                    crate::classes::array::plain_state(&target_val)
                            {
                                caches.arr_state = Some((id, state_cell.clone()));
                                Some(state_cell)
                            } else {
                                None
                            };
                            if let Some(state_cell) = post_state {
                                if !matches!(val, Value::Unset | Value::Skipped) {
                                    crate::classes::array::fast_push_one(&state_cell, val);
                                    continue;
                                }
                                caches.clear();
                                crate::classes::array::push_fast(
                                    &target_val,
                                    core::slice::from_ref(&val),
                                );
                                continue;
                            }
                        }
                        self.flush_fast_registers(compiled, registers, true);
                        self.set_a_index(*turn);
                        caches.clear();
                        let res = self.call_method_on_with_values(
                            &target_val,
                            method_name,
                            core::slice::from_ref(&val),
                            *line,
                        );
                        self.reload_fast_registers(compiled, registers);
                        *turn = self.the_index_of_the_turn();
                        res?;
                        continue;
                    }
                    self.flush_fast_registers(compiled, registers, true);
                    self.set_a_index(*turn);
                    caches.clear();
                    let res = self.call_method_on(&target_val, method_name, raw_args, *line);
                    self.reload_fast_registers(compiled, registers);
                    *turn = self.the_index_of_the_turn();
                    res?;
                }
                FastStmt::AssignIndex {
                    target,
                    target_line,
                    index,
                    op,
                    value,
                    line,
                } => {
                    if matches!(&registers[*target], Value::Unset) {
                        if self.dialect.policy().parser.the_chain_may_be_skipped {
                            continue;
                        }
                        if !self.dialect.policy().runtime.unset_is_blank {
                            return Err(
                                self.the_unassigned_failure(&compiled.names[*target], *target_line)
                            );
                        }
                    }
                    let key = self.eval_fast_expr(
                        index,
                        compiled,
                        registers,
                        caches,
                        *turn,
                    )?;
                    let val = self.eval_fast_expr(
                        value,
                        compiled,
                        registers,
                        caches,
                        *turn,
                    )?;
                    if matches!(op, AssignOp::Set)
                        && !matches!(val, Value::Unset | Value::Skipped)
                        && !matches!(key, Value::Unset | Value::Skipped | Value::Reference(_))
                        && let Value::Object(cell) = &registers[*target]
                    {
                        let id = cell.identity();
                        if let Some((cached_id, map_cell)) = &caches.map_state
                            && *cached_id == id
                        {
                            let mut data = map_cell.borrow_mut();
                            if let Value::Int(k) = &key {
                                data.set_int(*k, val);
                            } else {
                                data.set_value(&key, val);
                            }
                            continue;
                        }
                        if let Value::Int(idx) = &key
                            && let Some((cached_id, arr_cell)) = &caches.arr_state
                            && *cached_id == id
                            && crate::classes::array::fast_set_int(arr_cell, *idx, val.clone())
                        {
                            continue;
                        }
                        if self.builtin_prototype_is_clean("map")
                            && let Some(map_cell) =
                                crate::classes::map::plain_state(&registers[*target])
                        {
                            {
                                let mut data = map_cell.borrow_mut();
                                if let Value::Int(k) = &key {
                                    data.set_int(*k, val);
                                } else {
                                    data.set_value(&key, val);
                                }
                            }
                            caches.map_state = Some((id, map_cell));
                            continue;
                        }
                        if let Value::Int(idx) = &key
                            && self.builtin_prototype_is_clean("array")
                            && let Some(arr_cell) =
                                crate::classes::array::plain_state(&registers[*target])
                            && crate::classes::array::fast_set_int(&arr_cell, *idx, val.clone())
                        {
                            caches.arr_state = Some((id, arr_cell));
                            continue;
                        }
                    }
                    caches.clear();
                    let target_owned = match &registers[*target] {
                        Value::Unset => Value::Text("".into()),
                        other => other.clone(),
                    };
                    self.set_item(&target_owned, core::slice::from_ref(&key), *op, val, *line)?;
                }
            }
        }
        Ok(FastFlow::Next)
    }

    #[inline]
    pub(super) fn eval_fast_expr(
        &mut self,
        expr: &FastExpr,
        compiled: &CompiledFastLoop<'_>,
        registers: &mut [Value],
        caches: &mut FastCaches,
        turn: i64,
    ) -> Result<Value, RuntimeFailure> {
        let names = &compiled.names;
        // The tolerance of a value that was not returned is taken here, the
        // way the generic path takes it: it reaches the call of this node and
        // no other one, so an argument of that call is read without it.
        let the_no_value_is_tolerated = core::mem::take(&mut self.the_no_value_is_tolerated);
        match expr {
            FastExpr::Int(n) => Ok(Value::Int(*n)),
            FastExpr::Float(n) => Ok(Value::Float(*n)),
            FastExpr::AIndex => Ok(Value::Int(turn)),
            FastExpr::Reg(idx, line) => match &registers[*idx] {
                Value::Int(n) => Ok(Value::Int(*n)),
                Value::Float(n) => Ok(Value::Float(*n)),
                Value::Unset => {
                    if self.dialect.policy().runtime.unset_is_blank {
                        Ok(Value::Text("".into()))
                    } else {
                        Err(self.the_unassigned_failure(&names[*idx], *line))
                    }
                }
                other => Ok(other.clone()),
            },
            FastExpr::Unary { op, operand, line } => {
                let value = self.eval_fast_expr(operand, compiled, registers, caches, turn)?;
                match op {
                    crate::ast::UnaryOp::Negate => {
                        Ok(match self.the_number_value(&value, *line)? {
                            Value::Int(number) => Value::Int(number.wrapping_neg()),
                            Value::Float(number) => Value::Float(-number),
                            other => other,
                        })
                    }
                    crate::ast::UnaryOp::Plus => self.the_number_value(&value, *line),
                    crate::ast::UnaryOp::Not | crate::ast::UnaryOp::NotWord => {
                        Ok(Value::Int(!self.the_value_is_true(&value) as i64))
                    }
                    crate::ast::UnaryOp::BitwiseNot => {
                        if self.dialect.is_the_v1() {
                            Ok(match self.the_bitwise_operand_of_the_v1(&value) {
                                Some(whole) => Value::Int(
                                    if whole < 0 || whole > u32::MAX as i64 {
                                        !whole
                                    } else {
                                        (!(whole as u32)) as i64
                                    },
                                ),
                                None => Value::Text("".into()),
                            })
                        } else {
                            Ok(Value::Int(!self.the_whole_number(
                                &value,
                                *line,
                                TypeName::Number,
                            )?))
                        }
                    }
                    _ => Ok(Value::Unset),
                }
            }
            FastExpr::Binary {
                op,
                left,
                right,
                line,
            } => {
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    let l = self.eval_fast_expr(left, compiled, registers, caches, turn)?;
                    if matches!(op, BinaryOp::And) {
                        if !self.the_value_is_true(&l) {
                            return Ok(l);
                        }
                        return self.eval_fast_expr(right, compiled, registers, caches, turn);
                    } else {
                        if self.the_value_is_true(&l) {
                            return Ok(l);
                        }
                        return self.eval_fast_expr(right, compiled, registers, caches, turn);
                    }
                }
                let l = self.eval_fast_expr(left, compiled, registers, caches, turn)?;
                let r = self.eval_fast_expr(right, compiled, registers, caches, turn)?;
                if let (Value::Int(a), Value::Int(b)) = (&l, &r) {
                    use crate::ast::BinaryOp::*;
                    match op {
                        Equal | StrictEqual => return Ok(Value::Int((a == b) as i64)),
                        NotEqual | StrictNotEqual => return Ok(Value::Int((a != b) as i64)),
                        Less => return Ok(Value::Int((a < b) as i64)),
                        Greater => return Ok(Value::Int((a > b) as i64)),
                        LessEqual => return Ok(Value::Int((a <= b) as i64)),
                        GreaterEqual => return Ok(Value::Int((a >= b) as i64)),
                        Add => return Ok(Value::Int(a.wrapping_add(*b))),
                        Subtract => return Ok(Value::Int(a.wrapping_sub(*b))),
                        Multiply => return Ok(Value::Int(a.wrapping_mul(*b))),
                        BitwiseAnd => return Ok(Value::Int(a & b)),
                        BitwiseOr => return Ok(Value::Int(a | b)),
                        BitwiseXor => return Ok(Value::Int(a ^ b)),
                        _ => {}
                    }
                }
                self.the_fast_binary_value(*op, &l, &r, *line)
            }
            FastExpr::BufferPtr { target, line } => {
                let target_val = &registers[*target];
                if let Value::Object(obj) = target_val {
                    let id = obj.identity();
                    if let Some((cached_id, ptr)) = caches.buf_ptr
                        && cached_id == id {
                            return Ok(Value::Int(ptr));
                        }
                    if let Some(ptr) = crate::classes::buffer::try_ptr_or_size(target_val, "ptr") {
                        caches.buf_ptr = Some((id, ptr));
                        return Ok(Value::Int(ptr));
                    }
                }
                caches.clear();
                let owned = target_val.clone();
                self.read_property(&owned, "Ptr", *line)
            }
            FastExpr::NumPut {
                value,
                target,
                offset,
                kind,
                line,
            } => self
                .eval_fast_numput(
                    value, target, offset, *kind, *line, true, compiled, registers, caches, turn,
                )
                .map(Value::Int)
                .map_err(|failure| with_builtin_what(failure, "NumPut")),
            FastExpr::MethodCall {
                target,
                name,
                arguments,
                line,
            } => {
                let value = self.eval_fast_expr(target, compiled, registers, caches, turn)?;
                self.flush_fast_registers(compiled, registers, true);
                caches.clear();
                self.set_a_index(turn);
                let answer = self.call_method_on(&value, name, arguments, *line);
                self.reload_fast_registers(compiled, registers);
                self.the_gate_of_a_fast_call(answer, *line, the_no_value_is_tolerated)
            }
            FastExpr::FuncCall {
                name,
                arguments,
                line,
            } => {
                // The function of the script is looked up the way the
                // generic path looks it up: the name of the source is the
                // name of the function.
                let key = the_borrowed_key(name);
                let Some(function) = self.functions.get(&*key).cloned() else {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: format!("Call to nonexistent function.\n     Specifically: {name}"),
                        line: *line,
                    }));
                };
                if arguments.len() <= 8 {
                    let mut buf: [Value; 8] = core::array::from_fn(|_| Value::Unset);
                    for (slot, argument) in buf.iter_mut().zip(arguments.iter()) {
                        *slot = self.eval_fast_expr(argument, compiled, registers, caches, turn)?;
                    }
                    let slice = &buf[..arguments.len()];
                    self.the_arity_of_a_call(&function, slice.len(), *line, Route::Written)?;
                    self.flush_fast_registers(compiled, registers, true);
                    caches.clear();
                    self.set_a_index(turn);
                    let answer =
                        self.call_function_with(&function, slice, *line, Route::Written, &[]);
                    self.reload_fast_registers(compiled, registers);
                    return self.the_gate_of_a_fast_call(answer, *line, the_no_value_is_tolerated);
                }
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.eval_fast_expr(argument, compiled, registers, caches, turn)?);
                }
                self.the_arity_of_a_call(&function, values.len(), *line, Route::Written)?;
                self.flush_fast_registers(compiled, registers, true);
                caches.clear();
                self.set_a_index(turn);
                let answer =
                    self.call_function_with(&function, &values, *line, Route::Written, &[]);
                self.reload_fast_registers(compiled, registers);
                self.the_gate_of_a_fast_call(answer, *line, the_no_value_is_tolerated)
            }
            FastExpr::Prop {
                target,
                reg_line,
                name,
                key,
                line,
            } => {
                let target_val = &registers[*target];
                if let Value::Object(cell) = target_val {
                    let id = cell.identity();
                    let borrowed = cell.borrow();
                    let is_plain = if caches.plain_obj_id == Some(id) {
                        true
                    } else if borrowed.class != "prototype"
                        && !borrowed.properties.contains_key(CLASS_NAME)
                        && self.class_has_no_accessors(&borrowed.class)
                    {
                        caches.plain_obj_id = Some(id);
                        true
                    } else {
                        false
                    };
                    if is_plain
                        && let Some(prop) = borrowed.properties.get(key.as_str())
                            && matches!(
                                prop.value,
                                Value::Int(_) | Value::Float(_) | Value::Text(_)
                            ) {
                                return Ok(prop.value.clone());
                            }
                }
                if matches!(target_val, Value::Unset) && !self.dialect.policy().runtime.unset_is_blank {
                    return Err(self.the_unassigned_failure(&names[*target], *reg_line));
                }
                self.flush_fast_registers(compiled, registers, true);
                caches.clear();
                self.set_a_index(turn);
                let owned = target_val.clone();
                let answer = self.read_property(&owned, name.as_str(), *line);
                self.reload_fast_registers(compiled, registers);
                answer
            }
            FastExpr::Index {
                target,
                target_line,
                index,
                line,
            } => {
                let key = self.eval_fast_expr(index, compiled, registers, caches, turn)?;
                let target_val = &registers[*target];
                if !matches!(key, Value::Unset | Value::Skipped | Value::Reference(_))
                    && let Value::Object(cell) = target_val
                {
                    let id = cell.identity();
                    if let Value::Int(idx) = &key {
                        if let Some((cached_id, arr_cell)) = &caches.arr_state
                            && *cached_id == id
                            && let Some(found) = crate::classes::array::fast_get_int(arr_cell, *idx)
                        {
                            return Ok(found);
                        }
                        if let Some((cached_id, map_cell)) = &caches.map_state
                            && *cached_id == id
                            && let Some(found) = map_cell.borrow().get_int(*idx)
                            && !matches!(found, Value::Unset)
                        {
                            return Ok(found);
                        }
                    } else if let Some((cached_id, map_cell)) = &caches.map_state
                        && *cached_id == id
                        && let Some(found) = map_cell.borrow().get_value(&key)
                        && !matches!(found, Value::Unset)
                    {
                        return Ok(found);
                    }
                    if caches.arr_state.as_ref().is_none_or(|(cid, _)| *cid != id)
                        && caches.map_state.as_ref().is_none_or(|(cid, _)| *cid != id)
                    {
                        if self.builtin_prototype_is_clean("array")
                            && let Some(arr_cell) = crate::classes::array::plain_state(target_val)
                        {
                            let got = if let Value::Int(idx) = &key {
                                crate::classes::array::fast_get_int(&arr_cell, *idx)
                            } else {
                                None
                            };
                            caches.arr_state = Some((id, arr_cell));
                            if let Some(found) = got {
                                return Ok(found);
                            }
                        } else if self.builtin_prototype_is_clean("map")
                            && let Some(map_cell) = crate::classes::map::plain_state(target_val)
                        {
                            let got = if let Value::Int(idx) = &key {
                                map_cell.borrow().get_int(*idx)
                            } else {
                                map_cell.borrow().get_value(&key)
                            };
                            caches.map_state = Some((id, map_cell));
                            if let Some(found) = got
                                && !matches!(found, Value::Unset)
                            {
                                return Ok(found);
                            }
                        }
                    }
                }
                if matches!(target_val, Value::Unset) && !self.dialect.policy().runtime.unset_is_blank {
                    return Err(self.the_unassigned_failure(&names[*target], *target_line));
                }
                caches.clear();
                let owned = match target_val {
                    Value::Unset => Value::Text("".into()),
                    other => other.clone(),
                };
                self.index_with_tolerance(
                    &owned,
                    core::slice::from_ref(&key),
                    *line,
                    the_no_value_is_tolerated,
                )
            }
            FastExpr::NumGet {
                source,
                offset,
                kind,
                line,
            } => {
                let answer = (|| {
                    let off = match offset.as_ref() {
                        FastExpr::Int(n) => *n,
                        other => match self.eval_fast_expr(other, compiled, registers, caches, turn)? {
                            Value::Int(n) => n,
                            Value::Float(n) => n as i64,
                            got => {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: expected_type(TypeName::Number, got.type_name()),
                                    line: *line,
                                }));
                            }
                        },
                    };
                    if let FastExpr::Reg(idx, reg_line) = source.as_ref() {
                        return match &registers[*idx] {
                            Value::Int(addr) => {
                                self.fast_numget_address(*addr, off, *kind, *line, caches)
                            }
                            Value::Object(obj) => {
                                self.fast_numget_object(obj, &registers[*idx], off, *kind, *line, caches)
                            }
                            Value::Unset => {
                                Err(self.the_unassigned_failure(&names[*idx], *reg_line))
                            }
                            other => Err(RuntimeFailure::Error(RuntimeError {
                                message: expected_type(TypeName::Object, other.type_name()),
                                line: *line,
                            })),
                        };
                    }
                    let src = self.eval_fast_expr(source, compiled, registers, caches, turn)?;
                    match &src {
                        Value::Int(addr) => self.fast_numget_address(*addr, off, *kind, *line, caches),
                        Value::Object(obj) => {
                            self.fast_numget_object(obj, &src, off, *kind, *line, caches)
                        }
                        other => Err(RuntimeFailure::Error(RuntimeError {
                            message: expected_type(TypeName::Object, other.type_name()),
                            line: *line,
                        })),
                    }
                })();
                answer.map_err(|failure| with_builtin_what(failure, "NumGet"))
            }
            FastExpr::Builtin {
                builtin,
                arguments,
                wants,
                line,
            } => {
                caches.clear();
                // `IsSet` asks whether the value of the call it is given has
                // a value: the answer of a call that answered no value is the
                // zero of `IsSet` and not the failure.
                if builtin.name.eq_ignore_ascii_case("IsSet") {
                    self.the_no_value_is_tolerated = true;
                }
                let answer = match arguments.as_slice() {
                [] => self.call_compiled_builtin(builtin, wants.as_deref(), &[], *line),
                [a0] => {
                    let v0 = self.eval_fast_expr(a0, compiled, registers, caches, turn)?;
                    self.call_compiled_builtin(
                        builtin,
                        wants.as_deref(),
                        core::slice::from_ref(&v0),
                        *line,
                    )
                }
                [a0, a1] => {
                    let values = [
                        self.eval_fast_expr(a0, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a1, compiled, registers, caches, turn)?,
                    ];
                    self.call_compiled_builtin(builtin, wants.as_deref(), &values, *line)
                }
                [a0, a1, a2] => {
                    let values = [
                        self.eval_fast_expr(a0, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a1, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a2, compiled, registers, caches, turn)?,
                    ];
                    self.call_compiled_builtin(builtin, wants.as_deref(), &values, *line)
                }
                [a0, a1, a2, a3] => {
                    let values = [
                        self.eval_fast_expr(a0, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a1, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a2, compiled, registers, caches, turn)?,
                        self.eval_fast_expr(a3, compiled, registers, caches, turn)?,
                    ];
                    self.call_compiled_builtin(builtin, wants.as_deref(), &values, *line)
                }
                _ => {
                    let mut buf: [Value; 8] = core::array::from_fn(|_| Value::Unset);
                    for (slot, argument) in buf.iter_mut().zip(arguments.iter()) {
                        *slot = self.eval_fast_expr(argument, compiled, registers, caches, turn)?;
                    }
                    let values = &buf[..arguments.len()];
                    self.call_compiled_builtin(builtin, wants.as_deref(), values, *line)
                }
                };
                self.the_gate_of_a_fast_call(answer, *line, the_no_value_is_tolerated)
            }
            FastExpr::Text(text) => Ok(Value::Text(text.clone())),
            FastExpr::InterpolatedText(text, line) => {
                Ok(Value::Text(self.interpolate(text, *line)?.into()))
            }
        }
    }

    /// The gate of the fast path: the value of a call that answered no value
    /// is not a value.
    ///
    /// Measured on the binary of v2.1-alpha.39, the rule is the one of the
    /// generic path: `IsSet` reads the answer of the call it is given and a
    /// statement that throws the value away reads nothing, while every other
    /// use -- an assignment, an argument, a condition, an operand -- is the
    /// `UnsetError` "No value was returned.".
    pub(super) fn the_gate_of_a_fast_call(
        &mut self,
        answer: Result<Value, RuntimeFailure>,
        line: u32,
        tolerated: bool,
    ) -> Result<Value, RuntimeFailure> {
        let value = answer?;
        if !tolerated
            && matches!(value, Value::Unset)
            && self.dialect.policy().runtime.the_v2_1_mode_is_carried
        {
            if !self.the_v2_1_mode_is_carried()
                && core::mem::take(&mut self.last_call_was_compat_unset)
            {
                return Ok(Value::Text("".into()));
            }
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "No value was returned.".to_string(),
                line,
            }));
        }
        Ok(value)
    }

    #[inline]
    pub(super) fn call_compiled_builtin(
        &mut self,
        builtin: &'static crate::builtins::Builtin,
        wants: Option<&[crate::builtins::Wants]>,
        values: &[Value],
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        for value in values {
            if matches!(value, Value::Unset | Value::Reference(_)) {
                return self.call_the_row(builtin, values, line, Route::ThroughValue);
            }
        }
        if let Some(wants) = wants {
            for (want, value) in wants.iter().zip(values.iter()) {
                let ok = match want {
                    crate::builtins::Wants::Value => true,
                    crate::builtins::Wants::Declared(TypeName::String) => {
                        matches!(value, Value::Text(_) | Value::Int(_) | Value::Float(_))
                    }
                    crate::builtins::Wants::Declared(TypeName::Number | TypeName::Integer) => {
                        matches!(value, Value::Int(_) | Value::Float(_))
                    }
                    crate::builtins::Wants::Declared(kind) => accepts(*kind, value),
                    crate::builtins::Wants::Checked(kind) => is_of_the_kind(*kind, value),
                    crate::builtins::Wants::Reference(_) => false,
                };
                if !ok {
                    return self.call_the_row(builtin, values, line, Route::ThroughValue);
                }
            }
        }
        match (builtin.handler)(self, values, line, builtin.variant) {
            Ok(answer) => Ok(answer),
            Err(error) if self.the_target_error_is_off(&error.message) => {
                Ok(Value::Text("".into()))
            }
            Err(error) => Err(self.finish_builtin_error(builtin, values, error)),
        }
    }

    /// Whether the failure of a command that found no target is one the
    /// script asked not to have: the `#TargetWindowError` and the
    /// `#TargetControlError` of the AHK_H.
    ///
    /// Measured on the binary of the v2-H: with the flag off, the command
    /// that finds no window or no control answers the empty text and leaves
    /// the variables of its parameters alone.
    pub(super) fn the_target_error_is_off(&self, message: &str) -> bool {
        match message {
            crate::builtins::TARGET_WINDOW => !self.target_window_error,
            crate::builtins::TARGET_CONTROL => !self.target_control_error,
            _ => false,
        }
    }

    /// Remember the code of the exception of the machine of a call that
    /// faulted.
    ///
    /// The code goes in the `Extra` of the failure of the call: the v2
    /// answers "An exception was thrown." and the code of the exception is
    /// the detail of it.
    pub fn remember_the_fault(&mut self, code: u32) {
        self.the_fault = Some(code);
    }

    /// The code of the exception of the machine, and the forgetting of it.
    pub(super) fn take_the_fault(&mut self) -> Option<u32> {
        self.the_fault.take()
    }

    #[cold]
    pub(super) fn finish_builtin_error(        &mut self,
        builtin: &'static crate::builtins::Builtin,
        values: &[Value],
        error: RuntimeError,
    ) -> RuntimeFailure {
        if let Some(value) = self.take_the_thrown_value() {
            return RuntimeFailure::Thrown(value, error.line);
        }
        // The code of the exception of the machine goes in the `Extra` of
        // the failure of a call that faulted.
        //
        // Measured on the binary of v2.0.33: the `ComCall` of a method that
        // writes to an address that is not there is refused with "An
        // exception was thrown.", and the `Extra` of the failure is
        // "0xc0000005" -- the code of the access violation.
        if error.message == "An exception was thrown."
            && let Some(code) = self.take_the_fault() {
                return RuntimeFailure::Detailed(
                    error,
                    Detail {
                        what: builtin.name.to_string(),
                        extra: format!("0x{code:x}"),
                    },
                );
            }
        let extra = self.the_extra_of_the_failure(builtin, &error, values);
        RuntimeFailure::Detailed(
            error,
            Detail {
                what: builtin.name.to_string(),
                extra,
            },
        )
    }

    /// The `Extra` of the failure of a built-in.
    ///
    /// The code of the exception of the machine goes in it when the call
    /// faulted: the v2 answers "An exception was thrown." and the code of
    /// the exception is the detail of it. Measured on the binary of
    /// v2.0.33: the `Extra` is "0xc0000005" -- the code of the access
    /// violation.
    pub(super) fn the_extra_of_the_failure(
        &mut self,
        builtin: &'static crate::builtins::Builtin,
        error: &RuntimeError,
        values: &[Value],
    ) -> String {
        if error.message == "An exception was thrown."
            && let Some(code) = self.take_the_fault() {
                return format!("0x{code:x}");
            }
        if error.message == "Invalid callout"
            && let Some(extra) = self.take_callout_extra()
        {
            return extra;
        }
        crate::builtins::the_extra_of(builtin.name, &error.message, values)
            .unwrap_or_else(|| the_parameter_that_failed(&error.message, values))
    }

    #[cold]
    pub(super) fn write_fast_prop_slow(
        &mut self,
        (target_name, target_reg, target_line): (&str, &Value, u32),
        name: &str,
        op: AssignOp,
        value: Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let target_value = match target_reg {
            Value::Unset => {
                if self.dialect.policy().runtime.unset_is_blank {
                    Value::Text("".into())
                } else {
                    return Err(self.the_unassigned_failure(target_name, target_line));
                }
            }
            other => other.clone(),
        };
        let current = match op {
            AssignOp::Set => None,
            _ => Some(self.read_property(&target_value, name, line)?),
        };
        if self
            .dialect
            .the_compound_write_of_a_thing_that_is_not_a_number_is_dropped()
            && !matches!(op, AssignOp::Set | AssignOp::Concat)
            && let Some(current) = &current
                && !self.the_value_is_a_number_of_the_v1(current) {
                    return Ok(());
                }
        let stored = self.apply_assign(op, name, current, value, line)?;
        self.write_property(&target_value, name, stored, line)
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_fast_numput(
        &mut self,
        value: &FastExpr<'_>,
        target: &FastExpr<'_>,
        offset: &FastExpr<'_>,
        kind: crate::dll::NativeType,
        line: u32,
        need_ptr: bool,
        compiled: &CompiledFastLoop<'_>,
        registers: &mut [Value],
        caches: &mut FastCaches,
        turn: i64,
    ) -> Result<i64, RuntimeFailure> {
        let names = &compiled.names;
        let raw_num = self.eval_fast_expr(value, compiled, registers, caches, turn)?;
        let number = match raw_num {
            Value::Int(_) | Value::Float(_) => raw_num,
            other => match crate::builtins::number_value(&other) {
                Some(n) => n,
                None => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: crate::runtime::requires(2, "NumPut", TypeName::Number, &other),
                        line,
                    }));
                }
            },
        };
        let off = match offset {
            FastExpr::Int(n) => *n,
            other => match self.eval_fast_expr(other, compiled, registers, caches, turn)? {
                Value::Int(n) => n,
                Value::Float(n) => n as i64,
                got => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: expected_type(TypeName::Number, got.type_name()),
                        line,
                    }));
                }
            },
        };
        if let FastExpr::Reg(idx, reg_line) = target {
            return match &registers[*idx] {
                Value::Object(obj) => self.fast_numput_object(
                    obj,
                    &registers[*idx],
                    off,
                    kind,
                    &number,
                    line,
                    need_ptr,
                    caches,
                ),
                Value::Int(addr) => {
                    self.fast_numput_address(*addr, off, kind, &number, line, caches)
                }
                Value::Unset => Err(self.the_unassigned_failure(&names[*idx], *reg_line)),
                other => crate::classes::buffer::write_numbers(other, off, &[(kind, number)], line),
            };
        }
        let target_value = self.eval_fast_expr(target, compiled, registers, caches, turn)?;
        match &target_value {
            Value::Object(obj) => self.fast_numput_object(
                obj,
                &target_value,
                off,
                kind,
                &number,
                line,
                need_ptr,
                caches,
            ),
            Value::Int(addr) => self.fast_numput_address(*addr, off, kind, &number, line, caches),
            other => crate::classes::buffer::write_numbers(other, off, &[(kind, number)], line),
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fast_numput_object(
        &self,
        obj: &SharedCell<Object>,
        value: &Value,
        offset: i64,
        kind: crate::dll::NativeType,
        number: &Value,
        line: u32,
        need_ptr: bool,
        caches: &mut FastCaches,
    ) -> Result<i64, RuntimeFailure> {
        let id = obj.identity();
        if let Some((cached_id, cell)) = &caches.buf_cell
            && *cached_id == id {
                let end =
                    crate::classes::buffer::write_number_to_cell(cell, offset, kind, number, line)?;
                if !need_ptr {
                    return Ok(0);
                }
                if let Some((ptr_id, ptr)) = caches.buf_ptr
                    && ptr_id == id {
                        return Ok(ptr + end as i64);
                    }
                let ptr = crate::classes::buffer::ptr_of_cell(value, cell);
                caches.buf_ptr = Some((id, ptr));
                return Ok(ptr + end as i64);
            }
        if let Some(cell) = crate::classes::buffer::live_cell(value) {
            let end =
                crate::classes::buffer::write_number_to_cell(&cell, offset, kind, number, line)?;
            let answer = if need_ptr {
                let ptr = crate::classes::buffer::ptr_of_cell(value, &cell);
                caches.buf_ptr = Some((id, ptr));
                ptr + end as i64
            } else {
                0
            };
            caches.buf_cell = Some((id, cell));
            return Ok(answer);
        }
        crate::classes::buffer::write_numbers(value, offset, &[(kind, number.clone())], line)
    }

    #[inline]
    pub(super) fn fast_numput_address(
        &mut self,
        address: i64,
        offset: i64,
        kind: crate::dll::NativeType,
        number: &Value,
        line: u32,
        caches: &mut FastCaches,
    ) -> Result<i64, RuntimeFailure> {
        if let Some(cell) = &caches.mirror_cell
            && let Some(result) = crate::classes::buffer::write_number_at_cell(
                cell, address, offset, kind, number, line,
            ) {
                return result;
            }
        #[cfg(feature = "std")]
        if let Some(cell) = crate::memory::find_mirror_cell(address)
            && let Some(result) = crate::classes::buffer::write_number_at_cell(
                &cell, address, offset, kind, number, line,
            ) {
                caches.mirror_cell = Some(cell);
                return result;
            }
        let at_addr = address.wrapping_add(offset);
        // Measured on the binary of v2.0.33: an address in the null page
        // of the machine (the first 64 KiB, which the system reserves) is
        // invalid, and the refusal of it is the generic one.
        if (0..0x10000).contains(&address) || (0..0x10000).contains(&at_addr) {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: "Invalid parameter(s).".to_string(),
                line,
            }));
        }
        let bytes = crate::classes::buffer::number_bytes(number, kind);
        if self.desktop().the_memory_is_written(at_addr as u64, &bytes) {
            return Ok(at_addr.wrapping_add(bytes.len() as i64));
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: "this runtime does not write to the memory of an address: the target of a number is a buffer.".to_string(),
            line,
        }))
    }

    #[inline]
    pub(super) fn fast_numget_address(
        &mut self,
        address: i64,
        offset: i64,
        kind: crate::dll::NativeType,
        line: u32,
        caches: &mut FastCaches,
    ) -> Result<Value, RuntimeFailure> {
        if let Some(cell) = &caches.mirror_cell
            && let Some(result) =
                crate::classes::buffer::read_number_at_cell(cell, address, offset, kind, line)
            {
                return result;
            }
        #[cfg(feature = "std")]
        if let Some(cell) = crate::memory::find_mirror_cell(address)
            && let Some(result) =
                crate::classes::buffer::read_number_at_cell(&cell, address, offset, kind, line)
            {
                caches.mirror_cell = Some(cell);
                return result;
            }
        // The address is not one of the buffers of the tree: the tree reads
        // the memory of the process itself, the way the official does, and a
        // script that reads a number at the address that a native call gave
        // it is answered.
        crate::classes::buffer::read_number_in_the_process(self, address, offset, kind, line)
    }

    #[inline]
    pub(super) fn fast_numget_object(
        &self,
        obj: &SharedCell<Object>,
        value: &Value,
        offset: i64,
        kind: crate::dll::NativeType,
        line: u32,
        caches: &mut FastCaches,
    ) -> Result<Value, RuntimeFailure> {
        let id = obj.identity();
        if let Some((cached_id, cell)) = &caches.buf_cell
            && *cached_id == id
        {
            return crate::classes::buffer::read_number_from_cell(cell, offset, kind, line)
                .map_err(|f| crate::classes::named(f, "NumGet"));
        }
        if let Some(cell) = crate::classes::buffer::live_cell(value) {
            let answer = crate::classes::buffer::read_number_from_cell(&cell, offset, kind, line)
                .map_err(|f| crate::classes::named(f, "NumGet"));
            caches.buf_cell = Some((id, cell));
            return answer;
        }
        crate::classes::buffer::read_number(value, offset, kind, line)
            .map_err(|f| crate::classes::named(f, "NumGet"))
    }

    /// The pump of the machine, in the fast path of the loop.
    ///
    /// The fast path runs the body of the loop without the bookkeeping of
    /// every statement, and the pump of the machine is one of the things
    /// that the fast path does not pay: it runs every now and then, so
    /// that the hotkey that is pressed while a loop of a million turns
    /// runs answers at once.
    pub(super) fn the_fast_loop_is_pumped(&mut self) -> Result<(), RuntimeFailure> {
        // The statements of the script are lent to the pump: the body of a
        // timer and the body of a hotkey are in them.
        let statements = self.the_statements_of_the_script.clone();
        self.the_machine_is_pumped(&statements)
    }

    /// The arithmetic and comparisons of the fast path: the operations the
    /// fast expression allows, with the same answer the ordinary evaluation gives.
    pub(super) fn the_fast_binary_value(
        &self,
        op: BinaryOp,
        left: &Value,
        right: &Value,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        use crate::ast::BinaryOp::*;
        match op {
            Equal => Ok(Value::Int(values_equal(left, right, false) as i64)),
            NotEqual => Ok(Value::Int(!values_equal(left, right, false) as i64)),
            StrictEqual => Ok(Value::Int(values_equal(left, right, true) as i64)),
            StrictNotEqual => Ok(Value::Int(!values_equal(left, right, true) as i64)),
            Less | Greater | LessEqual | GreaterEqual => {
                self.compare_ordered(left, right, op, line)
            }
            Add | Subtract | Multiply => {
                let a = self.the_number_value(left, line)?;
                let b = self.the_number_value(right, line)?;
                Ok(match (&a, &b) {
                    (Value::Int(a), Value::Int(b)) => Value::Int(match op {
                        Add => a.wrapping_add(*b),
                        Subtract => a.wrapping_sub(*b),
                        _ => a.wrapping_mul(*b),
                    }),
                    _ => {
                        let a = a.to_number().unwrap_or(0.0);
                        let b = b.to_number().unwrap_or(0.0);
                        Value::Float(match op {
                            Add => a + b,
                            Subtract => a - b,
                            _ => a * b,
                        })
                    }
                })
            }
            Divide => {
                let a = self.number(left, line)?;
                let b = self.number(right, line)?;
                if b == 0.0 {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Divide by zero.".into(),
                        line,
                    }));
                }
                Ok(Value::Float(a / b))
            }
            IntegerDivide => {
                let a = self.integer(left, line)?;
                let b = self.integer(right, line)?;
                if b == 0 {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Divide by zero.".into(),
                        line,
                    }));
                }
                Ok(Value::Int(a.wrapping_div(b)))
            }
            Power => self.eval_v2_power(left, right, line),
            BitwiseAnd | BitwiseOr | BitwiseXor => {
                let a = self.integer(left, line)?;
                let b = self.integer(right, line)?;
                Ok(Value::Int(match op {
                    BitwiseAnd => a & b,
                    BitwiseOr => a | b,
                    _ => a ^ b,
                }))
            }
            ShiftLeft | ShiftRight | ShiftRightUnsigned => {
                let a = self.integer(left, line)?;
                let b = self.shift(right, line)?;
                Ok(Value::Int(match op {
                    ShiftLeft => a.wrapping_shl(b),
                    ShiftRight => a.wrapping_shr(b),
                    _ => ((a as u64) >> b) as i64,
                }))
            }
            _ => Ok(Value::Unset),
        }
    }

    /// The pattern of the files of the v1, when the loop is a loop of files.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// text of the first parameter of the `Loop` of the v1 is the count of the
    /// turns when it is a number and when it is the only parameter, and it is
    /// the pattern of the files when it is not. With more than one parameter,
    /// the v1 reads it always as the pattern: the `Loop, 3, *.txt` is a loop
    /// of the files that match the "3", and it has no turn.
    pub(super) fn the_pattern_of_the_files_of_the_v1(
        &mut self,
        node: &Node,
        arguments: &[Node],
        line: u32,
    ) -> Result<Option<String>, RuntimeFailure> {
        let text = match node {
            Node::Literal {
                value: crate::ast::LiteralValue::Text(text),
                ..
            } => text,
            _ => return Ok(None),
        };
        let text = self
            .the_substitution_of_the_v1(text, line)?
            .trim()
            .to_string();
        if arguments.len() == 1 && crate::v1::the_text_is_the_count_of_a_loop(&text) {
            return Ok(None);
        }
        Ok(Some(text))
    }

    /// The mode of the loop of the files of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the mode
    /// is a number, and the v1 refuses the one that is not a zero, a one or a
    /// two when the script loads. The text that carries the name of a variable
    /// is read when the loop runs, and the value that is not one of the three
    /// is a failure then.
    pub(super) fn the_mode_of_the_loop_of_the_files_of_the_v1(
        &mut self,
        arguments: &[Node],
        line: u32,
    ) -> Result<u8, RuntimeFailure> {
        let Some(node) = arguments.get(1) else {
            return Ok(crate::v1::THE_FILES);
        };
        let text = self.the_text_of_the_parameter_of_the_loop(node, line)?;
        match crate::v1::the_mode_of_the_loop_of_the_files(&text) {
            Some(mode) => Ok(mode),
            None => Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Parameter #2 invalid.\n     Specifically: {}", text.trim()),
                line,
            })),
        }
    }

    /// The flag of the recursion of the loop of the files of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the flag
    /// is a zero or a one, and the one asks for the folders of the files. The
    /// value that is not a zero or a one is not a failure when the loop runs:
    /// the loop does not walk into the folders.
    pub(super) fn the_flag_of_the_recursion_of_the_v1(
        &mut self,
        arguments: &[Node],
        line: u32,
    ) -> Result<bool, RuntimeFailure> {
        let Some(node) = arguments.get(2) else {
            return Ok(false);
        };
        let text = self.the_text_of_the_parameter_of_the_loop(node, line)?;
        Ok(crate::v1::the_flag_asks_for_the_recursion(&text))
    }

    /// The text of a parameter of the loop of the v1.
    ///
    /// The parameters of the loop of the v1 are texts, and the text of them is
    /// read with the substitution of the v1.
    pub(super) fn the_text_of_the_parameter_of_the_loop(
        &mut self,
        node: &Node,
        line: u32,
    ) -> Result<String, RuntimeFailure> {
        match node {
            Node::Literal {
                value: crate::ast::LiteralValue::Text(text),
                ..
            } => Ok(self.the_substitution_of_the_v1(text, line)?),
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // delimiters of the parse loop and the characters that it
            // leaves out may be expressions, and the percent sign and a
            // space in front of them force it: the
            // `Loop, Parse, text, % Delimiter` separates the text at the
            // value of the variable `Delimiter`.
            Node::LegacyExpression { value, .. } => Ok(self.evaluate(value)?.to_text()),
            _ => Ok(self.evaluate(node)?.to_text()),
        }
    }

    /// The loop of the files of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Loop` of the v1 walks over the files that match the pattern, and it
    /// gives the name of the file, its extension, the folder it is in and the
    /// path of it to the script. The name keeps its extension, and the path is
    /// the one that is relative to the folder the script runs in.
    pub(super) fn the_loop_of_the_files_of_the_v1(
        &mut self,
        pattern: &str,
        arguments: &[Node],
        body: &[Node],
        until: &Option<Box<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let mode = self.the_mode_of_the_loop_of_the_files_of_the_v1(arguments, line)?;
        let recurse = self.the_flag_of_the_recursion_of_the_v1(arguments, line)?;
        // The mode of the desktop is the one of the v2: the "R" walks into the
        // folders, the "D" gives the folders alone, and the "A" gives the
        // files and the folders.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // flag of the recursion walks into the folders when the mode is the
        // files, and it does nothing when the mode is the folders or the two
        // of them.
        let mut wanted = String::new();
        match mode {
            crate::v1::THE_FOLDERS => wanted.push('D'),
            crate::v1::THE_FILES_AND_THE_FOLDERS => wanted.push('A'),
            _ => {}
        }
        if recurse && mode == crate::v1::THE_FILES {
            wanted.push('R');
        }
        self.the_walk_of_the_files_of_the_v1(pattern, &wanted, body, until, line)
    }

    /// The loop of the files of the v1 that names the kind of the loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Loop Files` of the v1 is the `Loop` whose first parameter is the word
    /// "Files": the pattern of the files is the second parameter and the mode
    /// is the third one. The mode is a set of letters -- the "R" walks into
    /// the folders, the "D" and the "K" give the folders, the "F" and the "V"
    /// give the files -- and the spaces and the tabs between them are ignored.
    /// The letter that is not one of them is refused when the loop runs, and
    /// the "A" is not one of them.
    pub(super) fn the_loop_of_the_files_of_the_v1_with_the_kind(
        &mut self,
        arguments: &[Node],
        body: &[Node],
        until: &Option<Box<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let pattern = match arguments.get(1) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        let mode = match arguments.get(2) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        if the_letter_that_the_mode_does_not_carry(&mode).is_some() {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("Parameter #3 invalid.\n     Specifically: {}", mode.trim()),
                line,
            }));
        }
        self.the_walk_of_the_files_of_the_v1(&pattern, &mode, body, until, line)
    }

    /// The walk of the files of the v1.
    ///
    /// The mode is the mode of the desktop: the "R" walks into the folders,
    /// the "D" and the "K" give the folders, the "F" and the "V" give the
    /// files, and the "A" gives the two of them.
    pub(super) fn the_walk_of_the_files_of_the_v1(
        &mut self,
        pattern: &str,
        mode: &str,
        body: &[Node],
        until: &Option<Box<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let folder = self.desktop().working_directory().map_err(|reason| {
            RuntimeFailure::Error(RuntimeError {
                message: reason,
                line,
            })
        })?;
        // Measured on AutoHotkey v1.1.37.02: `Loop, Files` on a missing
        // or unreadable folder executes zero iterations without an error.
        let files = self
            .desktop()
            .list_files(&folder, pattern, mode)
            .unwrap_or_default();
        let the_variables_before = self
            .the_variables_of_a_loop_are_saved(THE_VARIABLES_OF_A_LOOP_OF_THE_FILES_OF_THE_V1);
        for (index, file) in files.iter().enumerate() {
            self.set_global("A_Index", Value::Int(index as i64 + 1));
            let name = the_name_of(file).to_string();
            let path = Self::the_path_of_the_turn(file, &folder, pattern);
            self.set_global("A_LoopFileName", Value::Text(name.clone().into()));
            self.set_global(
                "A_LoopFileExt",
                Value::Text(the_extension_of(&name).to_string().into()),
            );
            self.set_global(
                "A_LoopFileDir",
                Value::Text(the_folder_of(&path).to_string().into()),
            );
            self.set_global("A_LoopFilePath", Value::Text(path.clone().into()));
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the `A_LoopFileFullPath` of the v1 is the path of the file that
            // is relative to the folder the script runs in, and not the long
            // one: the name of the v1 is a mistake that the v1 keeps.
            self.set_global("A_LoopFileFullPath", Value::Text(path.into()));
            self.set_global("A_LoopFileLongPath", Value::Text(file.clone().into()));
            self.set_the_size_the_attributes_and_the_times_of_the_turn(file);
            // Measured on the binary of v1.1.37.02: in a turn of the loop the
            // two short names of the files are the short name and the short
            // path of the file, and outside a turn they are the empty text.
            // A desktop that cannot say the short path of a path refuses the
            // read of a turn with the reason, and the reason is not there
            // outside a turn.
            let names_are_set = self.set_the_short_names_of_the_turn(file, &folder, pattern);
            let outcome =
                self.in_a_turn_of_a_loop_of_the_files(!names_are_set, |rt| rt.run_block(body));
            match the_flow_of_a_loop_body(outcome) {
                TheFlowOfALoop::Next => {}
                TheFlowOfALoop::Break => break,
                // The v1 does not read the `until` of the loop after a
                // `continue`: the next turn begins at once.
                TheFlowOfALoop::Continue => {}
                TheFlowOfALoop::Out(failure) => return Err(failure),
            }
            // The `until` of the v1 is the condition of the loop, and it is
            // read after every turn of the body.
            if self.in_a_turn_of_a_loop_of_the_files(!names_are_set, |rt| {
                rt.the_until_ends_the_loop(until)
            })? {
                break;
            }
        }
        // Measured on the binary of v1.1.37.02: the variables of a loop of the
        // files are given back the way they were when the loop began once it
        // has ended -- the empty text for a loop that is not inside another
        // one.
        self.the_variables_of_a_loop_are_given_back(
            THE_VARIABLES_OF_A_LOOP_OF_THE_FILES_OF_THE_V1,
            &the_variables_before,
        );
        Ok(())
    }

    /// The read loop of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Loop, Read, file` reads the file and gives its lines in
    /// `A_LoopReadLine`, one turn for each line, and the number of the line
    /// is in `A_Index`. The file that is not there is not a failure: the loop
    /// has no turn. The second parameter is the file where the `FileAppend`
    /// that has no name of its own writes, and the third one is not carried.
    pub(super) fn the_read_loop_of_the_v1(
        &mut self,
        arguments: &[Node],
        body: &[Node],
        until: &Option<Box<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let path = match arguments.get(1) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        let output = match arguments.get(2) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // file that is not there is not a failure, and the loop has no turn.
        let lines = self.desktop().read_file(&path).unwrap_or_default();
        self.loop_output_files.push(output);
        let the_variables_before =
            self.the_variables_of_a_loop_are_saved(THE_VARIABLE_OF_A_LOOP_THAT_READS);
        let mut failure = None;
        for (index, line_text) in lines.iter().enumerate() {
            self.set_global("A_Index", Value::Int(index as i64 + 1));
            self.set_global("A_LoopReadLine", Value::Text(line_text.clone().into()));
            match the_flow_of_a_loop_body(self.run_block(body)) {
                TheFlowOfALoop::Next | TheFlowOfALoop::Continue => {}
                TheFlowOfALoop::Break => break,
                TheFlowOfALoop::Out(other) => {
                    failure = Some(other);
                    break;
                }
            }
            match self.the_until_ends_the_loop(until) {
                Ok(true) => break,
                Ok(false) => {}
                Err(err) => {
                    failure = Some(err);
                    break;
                }
            }
        }
        self.loop_output_files.pop();
        // Measured on the binary of v1.1.37.02: the line of a loop that reads
        // is given back once the loop has ended.
        self.the_variables_of_a_loop_are_given_back(
            THE_VARIABLE_OF_A_LOOP_THAT_READS,
            &the_variables_before,
        );
        if let Some(other) = failure {
            return Err(other);
        }
        Ok(())
    }

    /// The parse loop of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `Loop, Parse, name, delimiters` separates the text of the variable
    /// whose name is the second parameter, and every character of the
    /// delimiters is a delimiter of its own. The field is in `A_LoopField`
    /// and its number is in `A_Index`. The delimiters that are not there make
    /// every character of the text a field of its own, and the variable that
    /// has no value is a blank text: the loop has no turn.
    pub(super) fn the_parse_loop_of_the_v1(
        &mut self,
        arguments: &[Node],
        body: &[Node],
        until: &Option<Box<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        // The text that is separated is the value of the variable, or the
        // value of the expression when the percent sign and a space are in
        // front of the parameter.
        let text = match arguments.get(1) {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the percent sign and a space in front of the parameter make it
            // an expression, and the value of it is the text that is
            // separated.
            Some(Node::LegacyExpression { value, .. }) => self.evaluate(value)?.to_text(),
            Some(Node::Literal {
                value: crate::ast::LiteralValue::Text(text),
                ..
            }) => {
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the name of the variable is the text of the parameter, and
                // the substitution of the v1 may bring the name from another
                // variable: the `Loop, Parse, %x%, "|"` separates the text of
                // the variable that the value of `x` names.
                let name = self.the_substitution_of_the_v1(text.trim(), line)?;
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the name that is not the name of a variable is not a failure:
                // the v1 looks for it, does not find it, and the loop has no
                // turn.
                match self.lookup(&name) {
                    Some(value) => value.to_text(),
                    None => String::new(),
                }
            }
            Some(node) => self.evaluate(node)?.to_text(),
            None => String::new(),
        };
        let delimiters = match arguments.get(2) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // word "CSV" asks for the comma separated value format, and the case
        // of it and the spaces around it do not matter.
        let comma_separated =
            crate::v1::the_delimiters_ask_for_the_comma_separated_values(&delimiters);
        // The characters that are not wanted at the ends of a field.
        let omitted = match arguments.get(3) {
            Some(node) => self.the_text_of_the_parameter_of_the_loop(node, line)?,
            None => String::new(),
        };
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // text that is empty has no field, and the loop has no turn: the
        // variable that has no value is a blank text.
        if text.is_empty() {
            return Ok(());
        }
        let pieces: Vec<String> = if comma_separated {
            // Measured on the binary of AutoHotkey v1.1.37.02 and read in
            // the source of it (`script.cpp`, PerformLoopParseCSV): the
            // comma separated value format strips the characters that are
            // left out from the ends of every field, the way the delimited
            // format does.
            crate::v1::the_fields_of_the_comma_separated_values(&text, &omitted)
        } else if delimiters.is_empty() {
            // The delimiters that are not there make every character of the
            // text a field of its own, and the characters that are left out
            // are not seen at all.
            text.chars()
                .filter(|character| !omitted.contains(*character))
                .map(|character| character.to_string())
                .collect()
        } else {
            split_on_any(&text, &delimiters)
                .into_iter()
                .map(|piece| {
                    piece
                        .trim_matches(|character| omitted.contains(character))
                        .to_string()
                })
                .collect()
        };
        let the_variables_before =
            self.the_variables_of_a_loop_are_saved(THE_VARIABLE_OF_A_LOOP_THAT_PARSES);
        let mut failure = None;
        for (index, piece) in pieces.iter().enumerate() {
            self.set_global("A_Index", Value::Int(index as i64 + 1));
            self.set_global("A_LoopField", Value::Text(piece.clone().into()));
            match the_flow_of_a_loop_body(self.run_block(body)) {
                TheFlowOfALoop::Next | TheFlowOfALoop::Continue => {}
                TheFlowOfALoop::Break => break,
                TheFlowOfALoop::Out(err) => {
                    failure = Some(err);
                    break;
                }
            }
            match self.the_until_ends_the_loop(until) {
                Ok(true) => break,
                Ok(false) => {}
                Err(err) => {
                    failure = Some(err);
                    break;
                }
            }
        }
        // Measured on the binary of v1.1.37.02: the field of a loop that
        // parses is given back once the loop has ended.
        self.the_variables_of_a_loop_are_given_back(
            THE_VARIABLE_OF_A_LOOP_THAT_PARSES,
            &the_variables_before,
        );
        if let Some(err) = failure {
            return Err(err);
        }
        Ok(())
    }

    /// The `until` of the v1 ends the loop.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `until` of the v1 is the statement that comes right after the body of
    /// a loop, and it is the condition that ends it: the body runs, and the
    /// condition is read after every turn of it. The condition is an
    /// expression, and the `=` of the v1 is an assignment: the `until i = 2`
    /// writes the variable "i" and the condition is true.
    ///
    /// The v2 has no such statement, and the loop has no condition.
    /// Whether the value of an expression is set, the way `IsSet` asks it in the
    /// dialect that carries the v2.1.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: `IsSet` of a member
    /// that is not there answers zero -- `holder.Present.Missing` has no value --
    /// and the expression that holds it is still read: the failure of
    /// `holder.Missing` is the failure of the question.
    pub(super) fn the_value_of_the_expression_is_set(
        &mut self,
        expression: &Node,
    ) -> Result<bool, RuntimeFailure> {
        match expression {
            Node::Property { target, name, line } => {
                let target_value = self.evaluate(target)?;
                let name = self.the_name_of_the_member(name, *line)?;
                match self.read_property(&target_value, &name, *line) {
                    Ok(Value::Unset) | Ok(Value::Skipped) => Ok(false),
                    Ok(_) => Ok(true),
                    Err(failure) if the_member_is_missing(&failure) => Ok(false),
                    Err(failure) => Err(failure),
                }
            }
            // The brackets of a name are the parameters of a property that
            // takes them or the item of its value, and the item of the absent
            // value is the absent value: the reading of the item is the one of
            // the language, and the question of `IsSet` is the one of its
            // answer.
            _ => {
                // The question is asked of the value of the node itself, so
                // the tolerance of a value that was not returned is taken
                // by the evaluation of this node: `IsSet(F())` answers zero
                // for a function that answered `unset`, and `IsSet(G(F()))`
                // is the failure of the `F()` that `G` was given.
                self.the_no_value_is_tolerated = true;
                match self.evaluate(expression) {
                    // The absent value of the script and the result of an access
                    // that the mark passed over have no value, and the question
                    // answers zero for both of them.
                    Ok(Value::Unset) | Ok(Value::Skipped) => Ok(false),
                    Ok(_) => Ok(true),
                    Err(failure) if the_failure_is_an_unset_variable(&failure) => Ok(false),
                    Err(failure) => Err(failure),
                }
            }
        }
    }

    /// The failure of a use of the absent value that the script holds.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `op-null-assign.ahk`) and on the notes of v2.1-alpha: the value the
    /// script holds may be the absent value, and a use of it -- a member, an
    /// item, a call, a write -- is a failure: `(holder?.Prop)?.Inner` is an
    /// `UnsetError`, and the result of an access that the mark passed over is
    /// not.
    pub(super) fn the_failure_of_an_absent_value(&self, line: u32) -> RuntimeFailure {
        RuntimeFailure::Detailed(
            RuntimeError {
                message: "This value has not been assigned a value.".to_string(),
                line,
            },
            Detail {
                what: String::new(),
                extra: String::new(),
            },
        )
    }

    /// The absent value that an operation answers.
    ///
    /// The result of an access that the mark passed over stays that result, so
    /// that the access after it passes over it too; the absent value that the
    /// script holds is the absent value of the answer.
    pub(super) fn the_absent_answer_of(&self, from: &Value) -> Value {
        match from {
            Value::Skipped => Value::Skipped,
            _ => Value::Unset,
        }
    }

    /// Whether the expression has no value, without reading it as a value.
    ///
    /// Measured on the test suite of KeySharp (the corpus script
    /// `assign-unset.ahk`) and on the notes of v2.1-alpha: the comparison with
    /// the keyword of the absent value asks whether the other side has one, and
    /// a name that has none answers that question and does not fail.
    pub(super) fn the_expression_is_absent(&mut self, node: &Node) -> Result<bool, RuntimeFailure> {
        if let Node::Var { name, .. } = node {
            return Ok(self.lookup(name).is_none());
        }
        match self.evaluate(node) {
            // Measured on the test suite of KeySharp (the corpus script
            // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the result of
            // an access that the mark of the chain passed over has no value, and
            // `is unset` is one for it, the way it is one for the absent value
            // that the script holds.
            Ok(Value::Unset) | Ok(Value::Skipped) => Ok(true),
            Ok(_) => Ok(false),
            Err(failure) if the_failure_is_an_unset_variable(&failure) => Ok(true),
            Err(failure) => Err(failure),
        }
    }

    pub(super) fn the_until_ends_the_loop(
        &mut self,
        until: &Option<Box<Node>>,
    ) -> Result<bool, RuntimeFailure> {
        let Some(condition) = until else {
            return Ok(false);
        };
        let value = self.evaluate(condition)?;
        Ok(self.the_value_is_true(&value))
    }

    /// The substitution of the parameters of a command of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: `%name%` is the
    /// value of the variable of the script when it has one, and the value
    /// of the environment otherwise. A `%` that does not close a name is
    /// left alone.
    ///
    /// Measured on the binary of v1.1.37.02: the escape of the
    /// v1 is expanded here, and the character that it carries is a literal:
    /// the percent sign that it carries does not open the name of a variable,
    /// and the percent sign that closes a name is not the one that the
    /// escape carries.
    pub(crate) fn the_substitution_of_the_v1(
        &mut self,
        text: &str,
        line: u32,
    ) -> Result<String, RuntimeFailure> {
        if !text.contains('%') && !text.contains('`') {
            return Ok(text.to_string());
        }
        let mut out = String::with_capacity(text.len());
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            if chars[index] == '`' {
                match chars.get(index + 1) {
                    Some(next) => {
                        out.push(self.dialect.the_escape_of_the_dialect(*next));
                        index += 2;
                    }
                    None => {
                        // Measured on the binary of v1.1.37.02: the escape
                        // that ends a text is dropped -- the `x = a`` is the
                        // text "a", and the `x := "a`"` is the text "a" too.
                        index += 1;
                    }
                }
                continue;
            }
            if chars[index] == '%' {
                if let Some(close) = self.the_closing_percent(&chars, index + 1) {
                    let name: String = chars[index + 1..close].iter().collect();
                    match self.the_value_of_the_substitution(name.trim(), line)? {
                        Some(value) => {
                            // The numbers of the v1 are formatted by the
                            // `SetFormat` when they become a text.
                            let text = self.the_text_of(&value);
                            out.push_str(&text);
                            index = close + 1;
                            continue;
                        }
                        None => {
                            // Measured on the binary of v1.1.37.02 a name that has no value is
                            // substituted by nothing, and not by the text
                            // of the name.
                            index = close + 1;
                            continue;
                        }
                    }
                }
                out.extend(&chars[index..]);
                break;
            }
            out.push(chars[index]);
            index += 1;
        }
        Ok(out)
    }

    /// The place of the percent sign that closes the name of a variable.
    ///
    /// Measured on the binary of v1.1.37.02: the escape of the
    /// v1 makes the character that follows it a literal, and the percent sign
    /// that it carries does not close the name of a variable.
    pub(super) fn the_closing_percent(&self, chars: &[char], from: usize) -> Option<usize> {
        let mut index = from;
        while index < chars.len() {
            match chars[index] {
                '`' => index += 2,
                '%' => return Some(index),
                _ => index += 1,
            }
        }
        None
    }

    /// The value of the legacy assignment of the v1.
    ///
    /// Measured on the binary of v1.1.37.02:
    ///
    /// - The text of the right side is the text of the script, and the
    ///   `%name%` of it is the value of the variable of that name.
    /// - The `AutoTrim` trims the text of the assignment: with it On,
    ///   `x = %z%` leaves `x` at the value of `z` without the spaces that
    ///   come before it and the spaces that come after it, and with it Off
    ///   the spaces are there.
    /// - The text is a whole number when it is one in base ten: `x = 5`
    ///   leaves `x` at the number 5, and `x = 5.5` leaves it at the text
    ///   "5.5", and `x = 0x10` leaves it at the text "0x10".
    pub(super) fn the_value_of_a_legacy_assignment(
        &mut self,
        text: &str,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        let text = self.the_substitution_of_the_v1(text, line)?;
        // The `AutoTrim` of the v1 trims the text of the assignment. The
        // parameters of a command are not trimmed by it.
        //
        // Read in `util.h`, `ltrim` and `rtrim` of v1.1.37.02: the trim
        // takes the spaces and the tabs only, and it keeps the newlines --
        // the `x = a`n` leaves the newline at the end of the value.
        let text = if self.auto_trim {
            text.trim_matches([' ', '\t']).to_string()
        } else {
            text
        };
        Ok(crate::v1::the_number_of_a_legacy_text(&text).unwrap_or(Value::Text(text.into())))
    }

    /// The value of the substitution of a parameter of the v1.
    ///
    /// The variable of the script comes first, and the environment is what
    /// is left. The lookup of the environment is the one of the machine.
    pub(super) fn the_value_of_the_substitution(
        &mut self,
        name: &str,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        if let Some(value) = self.lookup(name) {
            return Ok(Some(value));
        }
        // Measured on the binary of v1.1.37.02: the
        // variable that is named "0" holds the text "0" when it has no
        // value.
        if self.dialect.policy().runtime.unset_is_blank && name == "0" {
            return Ok(Some(self.the_value_of_an_unset_variable(name)));
        }
        // Measured on the binary of v1.1.37.02: the built-in
        // variable of the v1 is a value too: `%A_AutoTrim%` is "On".
        if let Some(answer) = self.the_built_in_variable(name) {
            return match answer {
                Ok(value) => Ok(Some(value)),
                Err(error) => Err(RuntimeFailure::Error(RuntimeError {
                    message: error.message,
                    line: if error.line == 0 { line } else { error.line },
                })),
            };
        }
        // The two short names of the files are the names of the desktop:
        // the script that reads one of them is told when the desktop cannot
        // tell them, and the tree does not make up a name for the file.
        if let Some(reason) = self.the_reason_of_the_short_names_of_the_files(name) {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: reason.to_string(),
                line,
            }));
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // variables that the runtime owns are values too: the `%A_Index%` is
        // "0" outside a loop, and the tree answered an empty text, because
        // the substitution of the v1 did not ask the runtime for them.
        if let Some(value) = self.the_value_of_a_variable_of_the_runtime(name) {
            return Ok(Some(value));
        }
        if !self.dialect.policy().runtime.percent_looks_at_the_environment {
            return Ok(None);
        }
        // The directive `#NoEnv` of the v1 turns the lookup of the
        // environment off.
        if self.no_env {
            return Ok(None);
        }
        match self.desktop().env_get(name) {
            Ok(Some(value)) => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the environment variable that is accessed is
                // warned about.
                self.warn_about_the_environment_that_is_accessed(name, line);
                Ok(Some(Value::Text(value.into())))
            }
            // Measured on the binary of v1.1.37.02: a name
            // that the environment does not have is substituted by nothing.
            Ok(None) => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the name that is not a variable of the script
                // and not of the environment is a variable that has no value.
                self.warn_about_the_variable_that_has_no_value(name, line);
                Ok(None)
            }
            Err(_) => {
                self.warn_about_the_variable_that_has_no_value(name, line);
                Ok(None)
            }
        }
    }
}

#[cfg(feature = "std")]
pub(super) fn builtin_kind_tag(kind: crate::builtins::BuiltinKind) -> u8 {
    match kind {
        crate::builtins::BuiltinKind::Command => 0,
        crate::builtins::BuiltinKind::Function => 1,
    }
}

#[cfg(feature = "std")]
pub(super) fn lookup_builtin_fast(
    builtins: &'static [crate::builtins::Builtin],
    name: &str,
    preferred: Option<crate::builtins::BuiltinKind>,
) -> Option<&'static crate::builtins::Builtin> {
    use std::cell::Cell;
    use std::sync::{OnceLock, RwLock};
    static CACHE: OnceLock<RwLock<Vec<(usize, &'static BuiltinIndex)>>> = OnceLock::new();
    std::thread_local! {
        static LAST_INDEX: Cell<(usize, Option<&'static BuiltinIndex>)> = const { Cell::new((0, None)) };
    }
    let ptr = builtins.as_ptr() as usize;
    let index: &'static BuiltinIndex = match LAST_INDEX.with(|cell| {
        let (cached_ptr, cached_idx) = cell.get();
        if cached_ptr == ptr {
            cached_idx
        } else {
            None
        }
    }) {
        Some(idx) => idx,
        None => {
            let cache = CACHE.get_or_init(|| RwLock::new(Vec::new()));
            let guard = cache.read().unwrap_or_else(|e| e.into_inner());
            let idx = if let Some(&(_, idx)) = guard.iter().find(|&&(p, _)| p == ptr) {
                idx
            } else {
                drop(guard);
                let mut write = cache.write().unwrap_or_else(|e| e.into_inner());
                if let Some(&(_, idx)) = write.iter().find(|&&(p, _)| p == ptr) {
                    idx
                } else {
                    // The hash of the names of the built-ins is a fast
                    // one: the table is looked up in every call.
                    let mut any: std::collections::HashMap<
                        String,
                        &'static crate::builtins::Builtin,
                        crate::fast_hash::FastHasherBuilder,
                    > = std::collections::HashMap::with_hasher(
                        crate::fast_hash::FastHasherBuilder::default(),
                    );
                    any.reserve(builtins.len());
                    let mut by_kind: std::collections::HashMap<
                        (String, u8),
                        &'static crate::builtins::Builtin,
                        crate::fast_hash::FastHasherBuilder,
                    > = std::collections::HashMap::with_hasher(
                        crate::fast_hash::FastHasherBuilder::default(),
                    );
                    by_kind.reserve(builtins.len());
                    for b in builtins {
                        let key = b.name.to_lowercase();
                        any.entry(key.clone()).or_insert(b);
                        by_kind.entry((key, builtin_kind_tag(b.kind))).or_insert(b);
                    }
                    let leaked: &'static BuiltinIndex =
                        Box::leak(Box::new(BuiltinIndex { any, by_kind }));
                    write.push((ptr, leaked));
                    leaked
                }
            };
            LAST_INDEX.with(|cell| cell.set((ptr, Some(idx))));
            idx
        }
    };
    let key = the_borrowed_key(name);
    if let Some(kind) = preferred {
        // Fast check: most built-ins have a unique name, so check `any` first
        // without allocating a `(String, u8)` tuple key.
        if let Some(&first) = index.any.get(&*key) {
            if first.kind == kind {
                return Some(first);
            }
            if let Some(&typed) = index.by_kind.get(&(key.into_owned(), builtin_kind_tag(kind))) {
                return Some(typed);
            }
            return Some(first);
        }
        return None;
    }
    index.any.get(&*key).copied()
}

/// Whether a statement list contains any nested `FunctionDef`.
/// Whether a body has a `return` with a value.
///
/// Measured on the source of v2.1-alpha.39 (`source/script.cpp`): a
/// function that has such a return and reaches its closing brace answers
/// the absent value in the v2.1 mode; one that never names a return value
/// answers the blank one. A bare `return` is not an explicit return of a
/// value.
pub(super) fn body_has_an_explicit_return(statements: &[Node]) -> bool {
    statements.iter().any(|statement| match statement {
        Node::Return { value: Some(_), .. } => true,
        Node::Block { body, .. } => body_has_an_explicit_return(body),
        Node::LegacyIf(li) => {
            body_has_an_explicit_return(&li.body) || body_has_an_explicit_return(&li.otherwise)
        }
        Node::If { branches, otherwise, .. } => {
            branches
                .iter()
                .any(|branch| body_has_an_explicit_return(&branch.body))
                || body_has_an_explicit_return(otherwise)
        }
        Node::Switch { cases, .. } => cases
            .iter()
            .any(|case| body_has_an_explicit_return(&case.body)),
        Node::While(w) => body_has_an_explicit_return(&w.body),
        Node::Loop(l) => body_has_an_explicit_return(&l.body),
        Node::Try(t) => {
            body_has_an_explicit_return(&t.body)
                || t.catches
                    .iter()
                    .any(|catch| body_has_an_explicit_return(&catch.body))
                || body_has_an_explicit_return(&t.otherwise)
                || body_has_an_explicit_return(&t.finally)
        }
        // A nested function has its own return, and its own mode.
        Node::FunctionDef(..) => false,
        _ => false,
    })
}

pub(super) fn body_has_nested_functions(statements: &[Node]) -> bool {
    statements.iter().any(|statement| match statement {
        Node::FunctionDef(..) => true,
        Node::ClassDef(..) => false,
        Node::Block { body, .. } => body_has_nested_functions(body),
        Node::LegacyIf(li) => {
            body_has_nested_functions(&li.body) || body_has_nested_functions(&li.otherwise)
        }
        Node::If {
            branches,
            otherwise,
            ..
        } => {
            branches.iter().any(|branch| {
                expr_has_named_lambda(&branch.condition) || body_has_nested_functions(&branch.body)
            }) || body_has_nested_functions(otherwise)
        }
        Node::Switch {
            subject, cases, ..
        } => {
            subject
                .as_deref()
                .is_some_and(expr_has_named_lambda)
                || cases.iter().any(|case| {
                    case.values.iter().any(expr_has_named_lambda)
                        || body_has_nested_functions(&case.body)
                })
        }
        Node::While(w) => {
            expr_has_named_lambda(&w.condition) || body_has_nested_functions(&w.body)
        }
        Node::Loop(l) => {
            l.arguments.iter().any(expr_has_named_lambda) || body_has_nested_functions(&l.body)
        }
        Node::For(f) => {
            expr_has_named_lambda(&f.source)
                || body_has_nested_functions(&f.body)
                || f.otherwise
                    .as_deref()
                    .is_some_and(body_has_nested_functions)
        }
        Node::Try(t) => {
            body_has_nested_functions(&t.body)
                || t.catches
                    .iter()
                    .any(|catch| body_has_nested_functions(&catch.body))
                || body_has_nested_functions(&t.otherwise)
                || body_has_nested_functions(&t.finally)
        }
        other => expr_has_named_lambda(other),
    })
}

fn expr_has_named_lambda(node: &Node) -> bool {
    match node {
        Node::Lambda {
            name,
            parameters,
            body,
            ..
        } => {
            name.is_some()
                || parameters
                    .iter()
                    .any(|p| p.default.as_deref().is_some_and(expr_has_named_lambda))
                || expr_has_named_lambda(body)
        }
        Node::Assign { value, .. }
        | Node::AssignDynamic { value, .. }
        | Node::Expression { value, .. }
        | Node::Spread { value, .. }
        | Node::Maybe { value, .. }
        | Node::GotoComputed { value, .. } => expr_has_named_lambda(value),
        Node::AssignProperty { target, value, .. } => {
            expr_has_named_lambda(target) || expr_has_named_lambda(value)
        }
        Node::AssignIndex {
            target,
            index,
            also,
            value,
            ..
        } => {
            expr_has_named_lambda(target)
                || expr_has_named_lambda(index)
                || also.iter().any(expr_has_named_lambda)
                || expr_has_named_lambda(value)
        }
        Node::Return {
            value: Some(value), ..
        }
        | Node::Throw {
            value: Some(value), ..
        } => expr_has_named_lambda(value),
        Node::Call { arguments, .. }
        | Node::New { arguments, .. }
        | Node::CallDynamic { arguments, .. } => arguments.iter().any(expr_has_named_lambda),
        Node::CallValue {
            target, arguments, ..
        }
        | Node::ConcatCall {
            target, arguments, ..
        }
        | Node::MethodCall {
            target, arguments, ..
        } => expr_has_named_lambda(target) || arguments.iter().any(expr_has_named_lambda),
        Node::MethodCallByKey {
            target,
            key,
            arguments,
            ..
        } => {
            expr_has_named_lambda(target)
                || expr_has_named_lambda(key)
                || arguments.iter().any(expr_has_named_lambda)
        }
        Node::ObjectLiteral { items, .. } => items.iter().any(|item| match item {
            crate::ast::ObjectItem::Property(_, value) | crate::ast::ObjectItem::Value(value) => {
                expr_has_named_lambda(value)
            }
            crate::ast::ObjectItem::LegacyKey(key, value) => {
                expr_has_named_lambda(key) || expr_has_named_lambda(value)
            }
        }),
        Node::ArrayLiteral { items, .. } => {
            items.iter().flatten().any(expr_has_named_lambda)
        }
        Node::Binary { left, right, .. } => {
            expr_has_named_lambda(left) || expr_has_named_lambda(right)
        }
        Node::Unary { operand, .. } => expr_has_named_lambda(operand),
        Node::Ternary {
            condition,
            then,
            otherwise,
            ..
        } => {
            expr_has_named_lambda(condition)
                || expr_has_named_lambda(then)
                || expr_has_named_lambda(otherwise)
        }
        Node::Group { items, .. } | Node::Legacy { items, .. } => {
            items.iter().any(expr_has_named_lambda)
        }
        Node::Index {
            target,
            index,
            also,
            ..
        } => {
            expr_has_named_lambda(target)
                || expr_has_named_lambda(index)
                || also.iter().any(expr_has_named_lambda)
        }
        Node::Property { target, .. } => expr_has_named_lambda(target),
        _ => false,
    }
}

/// Pre-compiled expression for counted fast loops.
pub(super) enum FastExpr<'b> {
    Int(i64),
    Float(f64),
    Reg(usize, u32),
    AIndex,
    Unary {
        op: crate::ast::UnaryOp,
        operand: Box<FastExpr<'b>>,
        line: u32,
    },
    Binary {
        op: BinaryOp,
        left: Box<FastExpr<'b>>,
        right: Box<FastExpr<'b>>,
        line: u32,
    },
    NumGet {
        source: Box<FastExpr<'b>>,
        offset: Box<FastExpr<'b>>,
        kind: crate::dll::NativeType,
        line: u32,
    },
    /// The write of a number into a buffer: `NumPut("Int64", 1, buf, 0)`.
    ///
    /// The type of the number is a name of the source, and it is resolved
    /// when the loop is compiled: the name is not matched in every turn.
    /// The value, the target and the offset are the values of the loop.
    NumPut {
        value: Box<FastExpr<'b>>,
        target: Box<FastExpr<'b>>,
        offset: Box<FastExpr<'b>>,
        kind: crate::dll::NativeType,
        line: u32,
    },
    BufferPtr {
        target: usize,
        line: u32,
    },
    Prop {
        target: usize,
        reg_line: u32,
        name: Text,
        key: String,
        line: u32,
    },
    Index {
        target: usize,
        target_line: u32,
        index: Box<FastExpr<'b>>,
        line: u32,
    },
    /// The call of a method of a value: `c.Inc(1)`.
    ///
    /// The name of the method is the text of the source, and it is read
    /// where it is written: the name is not looked up in every turn. The
    /// target of the call is the value of an expression of the loop, and
    /// the arguments are read by the call of the method itself, the way
    /// the generic path reads them.
    MethodCall {
        target: Box<FastExpr<'b>>,
        name: Text,
        arguments: &'b [Node],
        line: u32,
    },
    /// The call of a function of the script: `f(1)`.
    ///
    /// The name of the function is the text of the source, and it is read
    /// where it is written. The arguments are the values of the loop, and
    /// they are read from the registers of it.
    FuncCall {
        name: Text,
        arguments: Vec<FastExpr<'b>>,
        line: u32,
    },
    /// The call of a built-in, with the row of it resolved when the loop was
    /// compiled.
    ///
    /// The official compiles the call site too, and the name of the call is
    /// not looked up in every turn: the row of the built-in is known when
    /// the loop is compiled, and the arguments are the ones of the loop.
    Builtin {
        builtin: &'static crate::builtins::Builtin,
        arguments: Vec<FastExpr<'b>>,
        wants: Option<Box<[crate::builtins::Wants]>>,
        line: u32,
    },
    /// A text of a literal, with the text of it copied when the loop was
    /// compiled.
    ///
    /// The text is read where it is written, the way the generic path reads
    /// it: the name of a variable in it is the name of the scope that writes
    /// it.
    Text(Text),
    InterpolatedText(Text, u32),
}

/// Branch body inside a compiled fast loop: either compiled register statements
/// or a cold AST slice executed via `run_block` when the branch is taken.
pub(super) enum FastBranch<'a> {
    Fast(Vec<FastStmt<'a>>),
    Cold(&'a [Node]),
}

/// Pre-compiled statement for counted fast loops.
pub(super) enum FastStmt<'a> {
    Assign {
        target: usize,
        op: AssignOp,
        value: FastExpr<'a>,
        line: u32,
    },
    IncDec {
        target: usize,
        delta: i64,
        line: u32,
    },
    If {
        condition: FastExpr<'a>,
        then_branch: FastBranch<'a>,
        else_branch: Option<FastBranch<'a>>,
    },
    Expr(FastExpr<'a>),
    AssignProp {
        target: usize,
        target_line: u32,
        name: Text,
        key: String,
        op: AssignOp,
        value: FastExpr<'a>,
        line: u32,
    },
    ArrayPush {
        target: usize,
        target_line: u32,
        method_name: &'a str,
        arg: FastExpr<'a>,
        raw_args: &'a [Node],
        line: u32,
    },
    AssignIndex {
        target: usize,
        target_line: u32,
        index: FastExpr<'a>,
        op: AssignOp,
        value: FastExpr<'a>,
        line: u32,
    },
}

/// Control flow returned by executing a slice of `FastStmt`s.
pub(super) enum FastFlow {
    Next,
    Continue,
    Break,
}

/// Per-loop caches for `NumGet`, `Buffer.Ptr`, plain objects, `Array`, and `Map`, invalidated on cold blocks or pumps.
#[derive(Default)]
pub(super) struct FastCaches {
    pub(super) mirror_cell: Option<SharedCell<Vec<u8>>>,
    pub(super) buf_cell: Option<(usize, SharedCell<Vec<u8>>)>,
    pub(super) buf_ptr: Option<(usize, i64)>,
    pub(super) plain_obj_id: Option<usize>,
    pub(super) arr_state: Option<(usize, SharedCell<Object>)>,
    pub(super) map_state: Option<(usize, SharedCell<crate::classes::map::MapData>)>,
}

impl FastCaches {
    #[inline]
    pub(super) fn clear(&mut self) {
        self.mirror_cell = None;
        self.buf_cell = None;
        self.buf_ptr = None;
        self.plain_obj_id = None;
        self.arr_state = None;
        self.map_state = None;
    }
}

pub(super) enum FastForCollection {
    Array(SharedCell<Object>),
    Map(SharedCell<crate::classes::map::MapData>),
}

pub(super) struct CompiledFastFor<'a> {
    pub(super) loop_body: CompiledFastLoop<'a>,
    pub(super) arity: usize,
    pub(super) var0: Option<usize>,
    pub(super) var1: Option<usize>,
}

/// Working state while compiling a counted loop onto register slots.
pub(super) struct FastCompiler {
    pub(super) is_local: bool,
    pub(super) allow_v2: bool,
    pub(super) allow_numget: bool,
    pub(super) names: Vec<String>,
    pub(super) keys: Vec<String>,
    pub(super) written: Vec<bool>,
}

/// A counted loop body compiled onto flat register slots.
pub(super) struct CompiledFastLoop<'a> {
    pub(super) names: Vec<String>,
    pub(super) keys: Vec<String>,
    pub(super) written: Vec<bool>,
    pub(super) stmts: Vec<FastStmt<'a>>,
    pub(super) is_local: bool,
    pub(super) line: u32,
}

pub fn the_builtin_in(
    dialect: &'static dyn crate::dialect::Dialect,
    name: &str,
) -> Option<&'static crate::builtins::Builtin> {
    let builtins = dialect.builtins();
    #[cfg(feature = "std")]
    {
        if let Some(found) = lookup_builtin_fast(builtins, name, None) {
            return Some(found);
        }
        let wanted = the_borrowed_key(name);
        dialect.the_builtin_of_the_extension(&wanted)
    }
    #[cfg(not(feature = "std"))]
    {
        builtins
            .iter()
            .find(|builtin| builtin.name.eq_ignore_ascii_case(name))
            .or_else(|| {
                let wanted = the_borrowed_key(name);
                dialect.the_builtin_of_the_extension(&wanted)
            })
    }
}

/// The reason of a failure, in the text that the trace shows.
///
/// The step that failed keeps the reason in its detail: the trace of a
/// run that fails says what failed, and the line of it.
pub(super) fn the_reason_of_the_failure(failure: &RuntimeFailure) -> String {
    match failure {
        RuntimeFailure::Error(error) => error.message.clone(),
        RuntimeFailure::Detailed(error, detail) => {
            if detail.extra.is_empty() {
                error.message.clone()
            } else {
                format!("{} {}", error.message, detail.extra)
            }
        }
        RuntimeFailure::Fatal(error) => error.message.clone(),
        RuntimeFailure::Thrown(value, _) => value.to_text(),
        RuntimeFailure::Timeout(timeout) => {
            format!("the script ran for more than {} seconds", timeout.seconds)
        }
        RuntimeFailure::Flow(_) => String::new(),
    }
}

/// The time a step takes to be in the list of the slow ones of the report.
///
/// `AHK_SLOW` says the threshold, and it is the one of the diagnostic
/// that names the slow statements on stderr. Without it, the list of the
/// report takes the steps that took more than a tenth of a second.
pub(super) fn the_threshold_of_the_slow_list() -> u64 {
    let asked = the_slow_threshold();
    if asked > 0 {
        return asked;
    }
    Runtime::SLOW_STEP_MS
}

/// Whether the type of an argument of a native call is a text.
///
/// The type is the text that names it, and the text of a native call is
/// the buffer of the variable of the caller.
pub(super) fn the_type_is_a_text(kind: &Value) -> bool {
    let Value::Text(text) = kind else {
        return false;
    };
    crate::dll::parse_type(text).is_some_and(|(kind, _)| kind.is_text())
}

/// The lines of `#Requires` directives that a host took from included
/// files, as the runner writes them at the end of an inlined source.
///
/// The marker is a comment, so the parser reads it as no statement and
/// the line numbers of the script do not move. A compiled script carries
/// the same comment, and a host that parses a source of its own writes
/// no marker at all.
pub(super) fn the_requirements_of_includes(source: &str) -> BTreeSet<u32> {
    const MARKER: &str = "; @ahk-included-requires";
    let mut lines = BTreeSet::new();
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix(MARKER) else {
            continue;
        };
        for word in rest.split_whitespace() {
            if let Ok(number) = word.parse::<u32>() {
                lines.insert(number);
            }
        }
    }
    lines
}

/// The name a statement is reported under.
pub fn op_name(statement: &Node) -> &str {
    op_name_in(statement, crate::dialect::v2())
}

/// The name a statement is reported under, borrowing static names without
/// heap allocation in the common v2/v1 execution path.
pub(super) fn op_name_cow(
    statement: &Node,
    dialect: &'static dyn crate::dialect::Dialect,
) -> alloc::borrow::Cow<'static, str> {
    use alloc::borrow::Cow;
    match statement {
        Node::LegacyCall { name, .. } | Node::Directive { name, .. } => Cow::Owned(name.clone()),
        Node::LegacyIf(li) => Cow::Owned(li.name.clone()),
        Node::Call { name, .. } => match the_builtin_in(dialect, name) {
            Some(builtin) => Cow::Borrowed(builtin.name),
            None => Cow::Borrowed("Call"),
        },
        Node::Expression { value, .. } => match the_call_of(value) {
            Some(name) => match the_builtin_in(dialect, name) {
                Some(builtin) => Cow::Borrowed(builtin.name),
                None => Cow::Borrowed("Call"),
            },
            None => Cow::Borrowed("Expression"),
        },
        Node::VarRef { .. } => Cow::Borrowed("VarRef"),
        Node::Assign { .. } => Cow::Borrowed("Assign"),
        Node::AssignIndex { .. } => Cow::Borrowed("AssignIndex"),
        Node::CallDynamic { .. } => Cow::Borrowed("CallDynamic"),
        Node::New { .. } => Cow::Borrowed("New"),
        Node::Block { .. } => Cow::Borrowed("Block"),
        Node::If { .. } => Cow::Borrowed("If"),
        Node::Switch { .. } => Cow::Borrowed("Switch"),
        Node::While(..) => Cow::Borrowed("While"),
        Node::Try(..) => Cow::Borrowed("Try"),
        Node::Throw { .. } => Cow::Borrowed("Throw"),
        Node::Declare { .. } => Cow::Borrowed("Declare"),
        Node::Super { .. } => Cow::Borrowed("Super"),
        Node::Loop(..) => Cow::Borrowed("Loop"),
        Node::ArrayLiteral { .. } => Cow::Borrowed("ArrayLiteral"),
        Node::ObjectLiteral { .. } => Cow::Borrowed("ObjectLiteral"),
        Node::Lambda { .. } => Cow::Borrowed("Lambda"),
        Node::For(..) => Cow::Borrowed("For"),
        Node::Break { .. } => Cow::Borrowed("Break"),
        Node::Continue { .. } => Cow::Borrowed("Continue"),
        Node::Spread { .. } => Cow::Borrowed("Spread"),
        Node::Label { .. } => Cow::Borrowed("Label"),
        Node::Goto { .. } => Cow::Borrowed("Goto"),
        Node::Gosub { .. } => Cow::Borrowed("Gosub"),
        Node::GotoComputed { .. } => Cow::Borrowed("GotoComputed"),
        Node::HotkeyDefinition { .. } => Cow::Borrowed("HotkeyDefinition"),
        Node::Return { .. } => Cow::Borrowed("Return"),
        Node::ExitApp { .. } => Cow::Borrowed("ExitApp"),
        Node::FunctionDef(..) => Cow::Borrowed("FunctionDef"),
        Node::ClassDef(..) => Cow::Borrowed("ClassDef"),
        Node::MethodCall { .. } => Cow::Borrowed("MethodCall"),
        Node::CallValue { .. } => Cow::Borrowed("CallValue"),
        Node::MethodCallByKey { .. } => Cow::Borrowed("MethodCallByKey"),
        Node::ConcatCall { .. } => Cow::Borrowed("ConcatCall"),
        Node::Property { .. } => Cow::Borrowed("Property"),
        Node::AssignProperty { .. } => Cow::Borrowed("AssignProperty"),
        Node::AssignCall { .. } => Cow::Borrowed("AssignCall"),
        Node::Literal { .. } => Cow::Borrowed("Literal"),
        Node::Var { .. } => Cow::Borrowed("Var"),
        Node::Unary { .. } => Cow::Borrowed("Unary"),
        Node::Binary { .. } => Cow::Borrowed("Binary"),
        Node::Unset { .. } => Cow::Borrowed("Unset"),
        Node::Ternary { .. } => Cow::Borrowed("Ternary"),
        Node::DynamicName { .. } => Cow::Borrowed("DynamicName"),
        Node::AssignDynamic { .. } => Cow::Borrowed("AssignDynamic"),
        Node::Index { .. } => Cow::Borrowed("Index"),
        Node::Group { .. } => Cow::Borrowed("Group"),
        Node::Maybe { .. } => Cow::Borrowed("Maybe"),
        Node::Empty { .. } => Cow::Borrowed("Empty"),
        Node::Legacy { .. } => Cow::Borrowed("Legacy"),
        Node::LegacyExpression { .. } => Cow::Borrowed("LegacyExpression"),
        Node::LegacyControl { .. } => Cow::Borrowed("LegacyControl"),
        Node::LegacyAssign { .. } => Cow::Borrowed("LegacyAssign"),
        Node::LegacyComparison { .. } => Cow::Borrowed("LegacyComparison"),
        Node::LegacyMatch { .. } => Cow::Borrowed("LegacyMatch"),
        Node::Au3Stmt(..) => Cow::Borrowed("Au3Stmt"),
    }
}

/// Whether the value that a name of the v1 holds is called by the fork when
/// the name is called.
///
/// Measured on the binary of the v1-H: a function, a bound function and an
/// object of a `DynaCall` are called. An object of a class of the script
/// that has a `Call` method is not: the line stops there and the answer is
/// the empty text.
pub(super) fn the_value_is_called_by_the_fork(value: &Value) -> bool {
    let Value::Object(object) = value else {
        return false;
    };
    let class = object.borrow().class.clone();
    class == "func" || class == "boundfunc" || class == crate::h::dynacall::THE_CLASS
}

/// The name of the action of the line that a statement is, the way the fork
/// spells it in the `What` of an exception that has no `What` of its own.
///
/// Measured on the binary of the v1-H, with `f := DynaCall("kernel32\MulDiv",
/// "iii")` and the name `NewText` of a method that is no type of the answer:
/// `x := f.NewText(6, 7, 2)`, `x := g(f.NewText(6, 7, 2))`, `x := 1 +
/// f.NewText(6, 7, 2)`, `x := f.NewText(6, 7, 2) ? 1 : 2` and `%v% :=
/// f.NewText(6, 7, 2)` carry `:=`; `x += ...`, `x -= ...`, `x *= ...` and
/// `x /= ...` carry `+=`, `-=`, `*=` and `/=`; `while (f.NewText(6, 7, 2))`
/// carries `While` and `return f.NewText(6, 7, 2)` carries `Return`; and a
/// statement of its own, `x .= ...`, `%v% .= ...`, `o.y := ...`, `o[1] :=
/// ...` and the condition of an `if` carry the empty text. The names are the
/// ones of the table of the actions of the fork
/// (`source/globaldata.cpp:367-391`): a `.=` and an assignment to a property
/// or to an item are a stand-alone expression, and the `if` of an expression
/// has a name that is empty.
///
/// A command of the v1 carries the name of the command as the table of the
/// dialect spells it (`MsgBox, % f.NewText(6, 7, 2)` carries `MsgBox`, and
/// `msgbox, % f.NewText(6, 7, 2)` carries `MsgBox` as well): the fork names
/// the action of the line with `g_act[mActionType].Name`
/// (`source/script.cpp:18640-18647`).
pub(super) fn the_action_of_the_line(
    statement: &Node,
    dialect: &'static dyn crate::dialect::Dialect,
) -> &'static str {
    match statement {
        // A line whose value is an assignment or a call of a name that the
        // script builds is an expression of the statement
        // (`crates/ahk/src/parser.rs:6909-6926`).
        Node::Expression { value, .. } => the_action_of_the_line(value, dialect),
        Node::Assign { op, .. } | Node::AssignDynamic { op, .. } => match op {
            AssignOp::Set => ":=",
            AssignOp::Add => "+=",
            AssignOp::Subtract => "-=",
            AssignOp::Multiply => "*=",
            AssignOp::Divide | AssignOp::EnvDivide => "/=",
            _ => "",
        },
        Node::While(..) => "While",
        Node::Return { .. } => "Return",
        // A command of the v1 and a command of the v1 that has a body carry
        // the name of the row of the command, whatever the case it was
        // written with.
        Node::LegacyCall { name, .. } => match the_builtin_in(dialect, name) {
            Some(builtin) => builtin.name,
            None => "",
        },
        Node::LegacyIf(li) => match the_builtin_in(dialect, &li.name) {
            Some(builtin) => builtin.name,
            None => "",
        },
        _ => "",
    }
}

/// The name a statement is reported under, in the dialect of the run.
pub fn op_name_in<'a>(
    statement: &'a Node,
    dialect: &'static dyn crate::dialect::Dialect,
) -> &'a str {
    match statement {
        Node::VarRef { .. } => "VarRef",
        Node::Assign { .. } => "Assign",
        Node::AssignIndex { .. } => "AssignIndex",
        // A call to a built-in is reported under the name of the built-in,
        // the way AutoHotkey reports a command.
        Node::Call { name, .. } => match the_builtin_in(dialect, name) {
            Some(builtin) => builtin.name,
            None => "Call",
        },
        Node::CallDynamic { .. } => "CallDynamic",
        // The legacy command of the v1 is reported under its own name.
        Node::LegacyCall { name, .. } => name,
        // The `new` of the v1 is reported under its own name.
        Node::New { .. } => "New",
        // The command of the v1 that has a body is reported under its own
        // name as well.
        Node::LegacyIf(li) => &li.name,
        Node::Expression { value, .. } => match the_call_of(value) {
            // The statement reads the member of the answer of a call, and
            // it is still the call that the report names.
            Some(name) => match the_builtin_in(dialect, name) {
                Some(builtin) => builtin.name,
                None => "Call",
            },
            None => "Expression",
        },
        Node::Block { .. } => "Block",
        Node::If { .. } => "If",
        Node::Switch { .. } => "Switch",
        Node::While(..) => "While",
        Node::Try(..) => "Try",
        Node::Throw { .. } => "Throw",
        Node::Declare { .. } => "Declare",
        Node::Super { .. } => "Super",
        Node::Loop(..) => "Loop",
        Node::ArrayLiteral { .. } => "ArrayLiteral",
        Node::ObjectLiteral { .. } => "ObjectLiteral",
        Node::Lambda { .. } => "Lambda",
        Node::For(..) => "For",
        Node::Directive { name, .. } => name,
        Node::Break { .. } => "Break",
        Node::Continue { .. } => "Continue",
        // The spread is an argument of a call and not a statement, and the
        // report names one when it is read outside a list of arguments.
        Node::Spread { .. } => "Spread",
        Node::Label { .. } => "Label",
        Node::Goto { .. } => "Goto",
        Node::Gosub { .. } => "Gosub",
        Node::GotoComputed { .. } => "GotoComputed",
        Node::HotkeyDefinition { .. } => "HotkeyDefinition",
        Node::Au3Stmt(..) => "Au3Stmt",
        Node::Return { .. } => "Return",
        Node::ExitApp { .. } => "ExitApp",
        Node::FunctionDef(..) => "FunctionDef",
        Node::ClassDef(..) => "ClassDef",
        Node::MethodCall { .. } => "MethodCall",
        Node::CallValue { .. } => "CallValue",
        Node::MethodCallByKey { .. } => "MethodCallByKey",
        Node::ConcatCall { .. } => "ConcatCall",
        Node::Property { .. } => "Property",
        Node::AssignProperty { .. } => "AssignProperty",
        Node::AssignCall { .. } => "AssignCall",
        Node::Literal { .. } => "Literal",
        Node::Var { .. } => "Var",
        Node::Unary { .. } => "Unary",
        Node::Binary { .. } => "Binary",
        Node::Unset { .. } => "Unset",
        Node::Ternary { .. } => "Ternary",
        Node::DynamicName { .. } => "DynamicName",
        Node::AssignDynamic { .. } => "AssignDynamic",
        Node::Index { .. } => "Index",
        Node::Group { .. } => "Group",
        Node::Maybe { .. } => "Maybe",
        Node::Empty { .. } => "Empty",
        Node::Legacy { .. } => "Legacy",
        Node::LegacyExpression { .. } => "LegacyExpression",
        Node::LegacyControl { .. } => "LegacyControl",
        Node::LegacyAssign { .. } => "LegacyAssign",
        Node::LegacyComparison { .. } => "LegacyComparison",
        Node::LegacyMatch { .. } => "LegacyMatch",
    }
}

/// The call that a value holds, when it holds one.
///
/// A statement that reads the member of the answer of a call is the call
/// itself: `Map().Count` is the call of `Map` and the reading of a member.
pub(super) fn the_call_of(node: &Node) -> Option<&str> {
    match node {
        Node::Call { name, .. } => Some(name),
        Node::Property { target, .. }
        | Node::Index { target, .. }
        | Node::MethodCall { target, .. } => the_call_of(target),
        _ => None,
    }
}

