use super::*;

impl<'a> Runtime<'a> {
    pub(crate) fn execute(&mut self, statement: &Node) -> Result<(), RuntimeFailure> {
        self.steps_taken += 1;
        // Measured on the binary of v1.1.37.02: the item of a list that is
        // not there stops the line that holds it, and the line that comes
        // after it is a new one: the `x := (1,,2)` leaves the `y := 1 + 2`
        // alone.
        self.the_blank_of_the_line = TheBlankOfTheLine::No;
        // The name of the action of the line, for the `What` of a refusal
        // that has none of its own, and the forgetting of the refusal that
        // was travelling: a statement starts with no refusal of its own.
        self.the_action_of_the_line = the_action_of_the_line(statement, self.dialect);
        self.the_refusal_of_a_native_name = false;
        // The trace of a run that hangs: the line of the statement that is
        // to run, on stderr, when `AHK_TRACE` is set. The statement that
        // never returns is the last line that the trace names.
        #[cfg(feature = "std")]
        if self.trace {
            eprintln!("{} {}", statement.line(), op_name_in(statement, self.dialect));
        }
        // The stack of an error names the line of the statement that runs
        // in every frame.
        match self.frames.last_mut() {
            Some(frame) => frame.line = statement.line(),
            None => self.auto_execute_line = statement.line(),
        }
        #[cfg(feature = "std")]
        if is_traceable_statement(statement) {
            let cur_depth = (self.frames.len() + 1) as u16;
            if self.trace_recorder.is_some() {
                let (file_index, orig_line) = self.trace_loc_for(statement.line());
                if let Some(rec) = self.trace_recorder.as_mut() {
                    rec.record_line_in_file(file_index, orig_line, cur_depth);
                }
            }
            if let Some(mut dbg) = self.debugger.take() {
                let (fpath, orig_line) = self.resolve_source_location(statement.line());
                let frame_depth = self.frames.len();
                let mut stopped = false;
                if let Some(reason) = dbg.should_pause(&fpath, orig_line, frame_depth)
                    && dbg.pause_and_serve(self, frame_depth, reason)
                        == crate::debug::DebugAction::Stop
                {
                    stopped = true;
                }
                self.debugger = Some(dbg);
                if stopped {
                    return Err(RuntimeFailure::Flow(Flow::Exit(0)));
                }
            }
        }
        if !self.no_budget && !self.persistent && self.steps_taken > Self::MAX_STEPS {
            return Err(RuntimeFailure::Error(RuntimeError {
                message: format!("the script ran more than {} statements", Self::MAX_STEPS),
                line: statement.line(),
            }));
        }
        // The budget of nothing stops the run at the first check: the
        // comparison is not the strict one, or a loop that runs inside of
        // a millisecond would finish before the machine says that the
        // time is over. For non-zero timeouts, check every 64 statements so
        // tight loops avoid a clock call on every statement while still
        // stopping within a fraction of a millisecond of the deadline.
        if !self.no_budget
            && (self.timeout_check_due || self.steps_taken <= 64 || (self.steps_taken & 63) == 0)
        {
            self.timeout_check_due = false;
            if self.elapsed_ms() >= self.timeout.as_millis() as u64 {
                return Err(RuntimeFailure::Timeout(Timeout {
                    seconds: self.timeout.as_secs_f64(),
                }));
            }
        }

        let mut detail = String::new();
        // The trace of the report is bounded: past the bound the detail of
        // a step is not formatted, so a loop of a million turns does not
        // pay for a million details.
        let tracing = self.details_formatted < Self::MAX_FORMATTED_DETAILS;
        let measure_time = tracing || self.slow_threshold > 0 || (self.steps_taken & 63) == 0;
        let started = if measure_time { self.now_ms() } else { 0 };

        // The body of the statement runs inside a closure, so that the
        // failure is caught: the step of the statement that failed is part
        // of the trace, with the reason of the failure.
        let result: Result<(), RuntimeFailure> = (|| {
            match statement {
                Node::VarRef { .. } => {
                    // A reference of the v1 is the argument of a native
                    // call: it is not a statement of its own.
                }
                Node::Assign {
                    name,
                    op,
                    value,
                    line,
                } => {
                    // Measured on the binary of v2.0.19: the
                    // `x := unset` takes the value of the variable away, and the
                    // reading of it after that is the failure of a variable that
                    // has no value. A value that is not `unset` is written the
                    // way the operator says.
                    if *op == AssignOp::Set && the_node_is_unset(value) {
                        self.unset_variable(name);
                        if tracing {
                            detail = format!("{name} = ");
                        }
                    } else if *op == AssignOp::CoalesceSet
                        && let Some(existing) = self.lookup_variable(name)
                        && !matches!(existing, Value::Unset | Value::Skipped)
                    {
                        if tracing {
                            detail = format!("{name} = {}", existing.to_text());
                        }
                    } else {
                        if self.dialect.is_the_v1() {
                            self.the_warning_of_the_unset_read = None;
                        }
                        let the_value = self.the_value_of_an_assignment(name, value)?;
                        // Measured on the binary of AutoHotkey v1.1.37.02 the value of an assignment is
                        // materialized twice by the v1, and a variable that has
                        // no value is warned about once for each of them.
                        if self.dialect.is_the_v1() {
                            self.warn_the_unset_read_again(value);
                        }
                        let value = the_value;
                        // Measured on the binary of v2.0.19: the
                        // value that is absent takes the value of the variable
                        // away, the way the `unset` keyword does.
                        if *op == AssignOp::Set && matches!(value, Value::Unset | Value::Skipped) {
                            self.unset_variable(name);
                            if tracing {
                                detail = format!("{name} = ");
                            }
                        } else {
                            let stored = self.write_a_variable(name, *op, value, *line)?;
                            if tracing {
                                detail = format!("{name} = {}", stored.to_text());
                            }
                        }
                    }
                }
                // The call of a value as a statement: the value is computed and
                // the answer is not used.
                Node::CallValue {
                    target,
                    arguments,
                    line,
                } => {
                    let value = self.evaluate(target)?;
                    let answer = self.call_the_value_of(value, arguments, *line)?;
                    if tracing {
                        detail = answer.to_text();
                    }
                }
                // The implicit concatenation of the v1 as a statement: the
                // value of it is not used.
                Node::ConcatCall { .. } => {
                    let answer = self.evaluate(statement)?;
                    if tracing {
                        detail = answer.to_text();
                    }
                }
                Node::LegacyAssign { name, text, line } => {
                    // Measured on the binary of v1.1.37.02: the
                    // legacy assignment of the v1 is a text and not an
                    // expression: `x = 5 + 3` leaves `x` at "5 + 3".
                    let value = self.the_value_of_a_legacy_assignment(text, *line)?;
                    let stored = self.write_a_variable(name, AssignOp::Set, value, *line)?;
                    if tracing {
                        detail = format!("{name} = {}", stored.to_text());
                    }
                }
                Node::LegacyCall {
                    name,
                    parameters,
                    line,
                } => {
                    // The legacy command of the v1: `Msg, text`.
                    let value = self.the_legacy_command(name, parameters, *line)?;
                    if tracing {
                        detail = value.to_text();
                    }
                }
                Node::LegacyIf(li) => {
                    // Measured on the binary of v1.1.37.02: the
                    // command of the v1 that has a body runs its action when the
                    // condition holds, and the action of the other side when it
                    // does not.
                    let holds =
                        self.the_condition_of_a_legacy_if(&li.name, &li.parameters, li.line)?;
                    if holds {
                        self.run_block(&li.body)?;
                    } else {
                        self.run_block(&li.otherwise)?;
                    }
                }
                Node::ClassDef(cd) => {
                    // Measured on the binary of v2.0.19: the class
                    // is initialised when it is first used, and the statement
                    // that defines it is a use.
                    self.initialise_the_class(&cd.name, cd.line)?;
                    detail = format!("the class {} is defined", cd.name);
                }
                Node::ArrayLiteral { .. } => {
                    // An array literal is an expression: the parser never
                    // gives one as a statement of its own.
                }
                Node::ObjectLiteral { .. } => {
                    // The literal of an object is an expression too.
                }
                Node::Lambda { .. } => {
                    // The literal of a function is an expression too.
                }
                Node::For(f) => {
                    self.for_loop(
                        &f.variables,
                        &f.source,
                        &f.body,
                        &f.until,
                        &f.otherwise,
                        f.line,
                    )?;
                }
                Node::MethodCall {
                    target,
                    name,
                    arguments,
                    line,
                } => {
                    // `super.m()`: the method of the base.
                    let name = self.the_name_of_the_member(name, *line)?;
                    let value = if let Node::Super { .. } = &**target {
                        self.call_the_method_of_the_base(&name, arguments, *line)?
                    } else {
                        self.call_the_method_of_a_target(target, &name, arguments, *line)?
                    };
                    if tracing {
                        detail = value.to_text();
                    }
                }
                // The v1: `x[key](args)` is the call of the method whose
                // name is the key.
                Node::MethodCallByKey {
                    target,
                    key,
                    arguments,
                    line,
                } => {
                    let value = self.evaluate(target)?;
                    let name = self.evaluate(key)?.to_text();
                    let answer = self.call_method_on(&value, &name, arguments, *line)?;
                    if tracing {
                        detail = answer.to_text();
                    }
                }
                Node::Property { target, name, line } => {
                    // `super.value`: the property of the base.
                    let name = self.the_name_of_the_member(name, *line)?;
                    let value = if let Node::Super { .. } = &**target {
                        self.read_the_property_of_the_base(&name, *line)?
                    } else {
                        let target_value = self.evaluate(target)?;
                        self.read_property(&target_value, &name, *line)?
                    };
                    if tracing {
                        detail = value.to_text();
                    }
                }
                Node::AssignDynamic {
                    name,
                    op,
                    value,
                    line,
                } => {
                    let (resolved, stored) =
                        self.assign_dynamic_pieces(name, *op, value, *line)?;
                    if tracing {
                        detail = format!("{resolved} = {}", stored.to_text());
                    }
                }
                Node::AssignProperty {
                    target,
                    name,
                    op,
                    value,
                    line,
                } => {
                    // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // assignment through the chain that has no value is skipped
                    // entirely, the value expression included -- `missing?.value :=
                    // Bump2()` does not call `Bump2()`.
                    let stored = self.write_a_property_node(target, name, *op, value, *line)?;
                    if tracing {
                        if matches!(stored, Value::Unset | Value::Skipped) {
                            detail = String::new();
                        } else {
                            let member = self.the_name_of_the_member(name, *line)?;
                            detail = format!("{member} = {}", stored.to_text());
                        }
                    }
                }
                Node::AssignCall {
                    call,
                    op,
                    value,
                    line,
                } => {
                    let stored = self.write_assign_call(call, *op, value, *line)?;
                    if tracing {
                        detail = format!("= {}", stored.to_text());
                    }
                }
                Node::AssignIndex {
                    target,
                    index,
                    also,
                    op,
                    value,
                    line,
                } => {
                    // Measured on the test suite of KeySharp (the corpus script
                    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                    // brackets of a property that takes parameters are the
                    // parameters of the property -- `o.Writable[1] := v` writes the
                    // property -- and not the item of the value of it.
                    if let Node::Super { .. } = &**target {
                        let keys = self.the_keys_of_an_index(index, also)?;
                        let stored = self.write_the_item_of_the_base(&keys, *op, value, *line)?;
                        if tracing {
                            detail = stored.to_text();
                        }
                    } else if let Node::Property { .. } = &**target {
                        let stored = self.write_the_property_of_a_parameterised_item(
                            target, index, also, *op, value, *line,
                        )?;
                        if tracing {
                            detail = stored.to_text();
                        }
                    } else if let Node::Index {
                        target: inner,
                        index: inner_index,
                        also: inner_also,
                        line: inner_line,
                    } = target.as_ref()
                        && self.dialect.policy().runtime.carries_the_struct_instance
                        && !matches!(inner.as_ref(), Node::Super { .. } | Node::Property { .. })
                    {
                        // The `Struct` of the AHK_H writes a field with the keys in
                        // the brackets after it: `string["char"][2] := "A"`.
                        let target_value = self.evaluate(inner)?;
                        if crate::h::struct_object::is_an_instance(&target_value) {
                            let mut all = self.the_keys_of_an_index(inner_index, inner_also)?.into_vec();
                            all.extend(self.the_keys_of_an_index(index, also)?.into_vec());
                            let evaluated = self.evaluate(value)?;
                            let stored = if *op == AssignOp::Set {
                                evaluated
                            } else {
                                let name = all.first().map_or_else(String::new, Value::to_text);
                                let current = crate::h::struct_object::the_keys(
                                    &target_value,
                                    &all,
                                    self,
                                    *inner_line,
                                )?;
                                self.apply_assign(*op, &name, Some(current), evaluated, *line)?
                            };
                            crate::h::struct_object::set_the_keys(
                                &target_value,
                                &all,
                                stored,
                                self,
                                *inner_line,
                            )?;
                        } else {
                            let inner_keys = self.the_keys_of_an_index(inner_index, inner_also)?;
                            let item =
                                self.index_a_value(&target_value, &inner_keys, *inner_line)?;
                            let keys = self.the_keys_of_an_index(index, also)?;
                            self.write_an_index_node(&item, &keys, *op, value, *line)?;
                        }
                    } else {
                        let target_value = self.evaluate(target)?;
                        // Measured on the test suite of KeySharp (the corpus script
                        // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the
                        // assignment through the chain that has no value is skipped,
                        // the index and the value included.
                        if self.dialect.policy().parser.the_chain_may_be_skipped
                            && matches!(target_value, Value::Unset)
                        {
                            if tracing {
                                detail = String::new();
                            }
                        } else {
                            let keys = self.the_keys_of_an_index(index, also)?;
                            // The keys of one pair of brackets go into an
                            // instance of the `Struct` together.
                            let whole = keys.len() > 1
                                && self.dialect.policy().runtime.carries_the_struct_instance
                                && crate::h::struct_object::is_an_instance(&target_value);
                            let stored = if whole && *op == AssignOp::Set {
                                let evaluated = self.evaluate(value)?;
                                crate::h::struct_object::set_the_keys(
                                    &target_value,
                                    &keys,
                                    evaluated.clone(),
                                    self,
                                    *line,
                                )?;
                                evaluated
                            } else {
                                self.write_an_index_node(
                                    &target_value,
                                    &keys,
                                    *op,
                                    value,
                                    *line,
                                )?
                            };
                            if tracing {
                                let key = keys.first().map(Value::to_text).unwrap_or_default();
                                detail = format!("{key} = {}", stored.to_text());
                            }
                        }
                    }
                }
                Node::Call {
                    name,
                    arguments,
                    line,
                } => {
                    let value = self.call(name, arguments, *line)?;
                    if tracing {
                        detail = value.to_text();
                    }
                }
                Node::CallDynamic {
                    name,
                    arguments,
                    line,
                } => {
                    let value = self.the_call_of_a_dynamic_name(name, arguments, *line)?;
                    if tracing {
                        detail = value.to_text();
                    }
                }
                Node::New {
                    path,
                    arguments,
                    line,
                } => {
                    let value = self.new_instance(path, arguments, *line)?;
                    if tracing {
                        detail = value.to_text();
                    }
                }
                Node::Block { body, .. } => {
                    self.run_block(body)?;
                }
                Node::If {
                    branches,
                    otherwise,
                    ..
                } => {
                    if branches.len() == 1 && branches[0].tail.is_empty() && otherwise.is_empty() {
                        let branch = &branches[0];
                        let value = self.the_value_of_the_condition(&branch.condition)?;
                        if self.the_value_is_true(&value) {
                            self.run_block(&branch.body)?;
                        }
                    } else {
                        let mut taken = false;
                        for branch in branches {
                            let value = self.the_value_of_the_condition(&branch.condition)?;
                            // Measured on the binary of AutoHotkey v1.1.37.02 the items that come after the comma of the
                            // line of the condition run after the condition is
                            // evaluated, and they run whether it is true or false.
                            for item in &branch.tail {
                                self.evaluate(item)?;
                            }
                            if self.the_value_is_true(&value) {
                                self.run_block(&branch.body)?;
                                taken = true;
                                break;
                            }
                        }
                        if !taken {
                            self.run_block(otherwise)?;
                        }
                    }
                }
                Node::Switch {
                    subject,
                    cases,
                    case_sense,
                    line,
                } => {
                    let value = match subject {
                        Some(subject) => Some(self.evaluate(subject)?),
                        None => None,
                    };
                    // Measured on the binary of the v2.0.33: Switch defaults to
                    // case-sensitive (`CaseMethod::Exact`) in v2 (and case-insensitive
                    // in v1), while the second parameter overrides CaseSense ("On",
                    // "Off", "Locale"; invalid values fail with "Parameter #2 invalid.").
                    let method = match case_sense {
                        None => {
                            if self.dialect.is_the_v1() {
                                CaseMethod::Ascii
                            } else {
                                CaseMethod::Exact
                            }
                        }
                        Some(node) => {
                            let sense = self.evaluate(node)?;
                            let text = sense.to_text();
                            match text.to_lowercase().as_str() {
                                "on" | "1" => CaseMethod::Exact,
                                "off" | "0" => CaseMethod::Ascii,
                                "locale" => CaseMethod::Locale,
                                _ => {
                                    return Err(RuntimeFailure::Error(RuntimeError {
                                        message: "Parameter #2 invalid.".to_string(),
                                        line: *line,
                                    }))
                                }
                            }
                        }
                    };
                    let mut matched = false;
                    let mut default_body: Option<&[Node]> = None;
                    for case in cases {
                        if case.values.is_empty() {
                            if default_body.is_none() {
                                default_body = Some(&case.body);
                            }
                            continue;
                        }
                        // A case may name many values, and it matches when the
                        // subject of the switch is one of them. A switch with
                        // no subject compares nothing: each case is a
                        // condition, and the first one that is true runs.
                        for expected in &case.values {
                            let expected = self.evaluate(expected)?;
                            let matches = match &value {
                                Some(value) => values_equal_with(value, &expected, method),
                                None => self.the_value_is_true(&expected),
                            };
                            if matches {
                                self.run_block(&case.body)?;
                                matched = true;
                                break;
                            }
                        }
                        if matched {
                            break;
                        }
                    }
                    if !matched
                        && let Some(default_body) = default_body
                    {
                        self.run_block(default_body)?;
                    }
                    let _ = line;
                }
                Node::While(w) => {
                    let crate::ast::WhileNode {
                        condition,
                        body,
                        until,
                        otherwise,
                        ..
                    } = w.as_ref();
                    // Measured on the binary of AutoHotkey v1.1.37.02:
                    // the v1 takes the body of the loop from the statement that
                    // comes next, and the script that has none ends at the loop:
                    // the `while 1` that is the last line of the script ends the
                    // script at once.
                    if body.is_empty() && self.dialect.a_loop_without_a_body_ends_the_script() {
                        return Err(RuntimeFailure::Flow(Flow::Return(None)));
                    }
                    let mut iterations = 0usize;
                    // Measured on the binary of v2.0.19: the index
                    // of the turn is the number of it, and a while loop counts
                    // as well. The body may write the index, and the loop does
                    // not mind: the next turn sets it again.
                    let mut turn = 1i64;
                    // Measured on the binary of v2.0.19: every
                    // loop saves the value of `A_Index` when it starts and
                    // gives it back when it ends.
                    let saved = self.the_index_is_saved();
                    if let Some((cond, compiled)) =
                        self.compile_fast_while(condition, body, until, otherwise)
                    {
                        let result = self.run_compiled_fast_while(cond, compiled);
                        self.the_index_is_given_back(saved);
                        result?;
                        return Ok(());
                    }
                    loop {
                        // Measured on the binary of v2.0.19: the
                        // condition of the second turn reads `A_Index` as two, so
                        // the index of the turn is set before the condition is
                        // read -- the first turn reads one and not zero -- and the
                        // body reads the same number.
                        self.set_global("A_Index", Value::Int(turn));
                        let value = match self.the_value_of_the_condition(condition) {
                            Ok(v) => v,
                            Err(failure) => {
                                self.the_index_is_given_back(saved);
                                return Err(failure);
                            }
                        };
                        if !self.the_value_is_true(&value) {
                            break;
                        }
                        iterations += 1;
                        // Measured on the binary of AutoHotkey v1.1.37.02:
                        // the v1 has no limit of turns: a `while` of a
                        // million turns is a script of the v1, and the tree
                        // runs it. The budget of the run -- the time the
                        // script was given -- is what stops a loop that
                        // never ends. The turn of a loop whose body has no
                        // statement in it never goes through the check of
                        // the statements, and the turn asks for itself.
                        if (iterations == 1 || (iterations & 63) == 0 || self.timeout.is_zero())
                            && self.the_budget_is_over()
                        {
                            self.the_index_is_given_back(saved);
                            return Err(RuntimeFailure::Timeout(Timeout {
                                seconds: self.timeout.as_secs_f64(),
                            }));
                        }
                        match the_flow_of_a_loop_body(self.run_block(body)) {
                            TheFlowOfALoop::Next | TheFlowOfALoop::Continue => {}
                            TheFlowOfALoop::Break => break,
                            TheFlowOfALoop::Out(failure) => {
                                self.the_index_is_given_back(saved);
                                return Err(failure);
                            }
                        }
                        // Measured on the test suite of KeySharp (the corpus script
                        // `flow-until.ahk`) and on the notes of v2.1-alpha: the
                        // condition of the `Until` is read after every turn of the
                        // body -- the turn that used `Continue` included -- and the
                        // loop ends when it is true. The v2.0.19 has no field to
                        // carry it, and its parser refuses the word.
                        match self.the_until_ends_the_loop(until) {
                            Ok(true) => break,
                            Ok(false) => {}
                            Err(failure) => {
                                self.the_index_is_given_back(saved);
                                return Err(failure);
                            }
                        }
                        turn += 1;
                    }
                    // Measured on the binary of v2.0.19: the `else`
                    // of a loop runs when the loop took no turn at all.
                    if iterations == 0
                        && let Some(otherwise) = otherwise
                        && let Err(failure) = self.run_block(otherwise)
                    {
                        self.the_index_is_given_back(saved);
                        return Err(failure);
                    }
                    self.the_index_is_given_back(saved);
                }
                Node::Try(t) => {
                    self.run_try(&t.body, &t.catches, &t.otherwise, &t.finally)?;
                }
                Node::Super { line } => {
                    // A static method may name `super` alone: it is the base
                    // class object, discarded as a statement. Otherwise a `super`
                    // with no member is refused.
                    match self.the_super_class_object() {
                        Some(class_object) => detail = class_object.to_text(),
                        None => {
                            return Err(RuntimeFailure::Error(RuntimeError {
                                message: "Syntax error.\n     Specifically: super".into(),
                                line: *line,
                            }));
                        }
                    }
                }
                Node::Declare { scope, names, line } => {
                    // The names of the declaration are read when the script is
                    // read; the value waits for the statement that carries it.
                    for declared in names {
                        if let Some(value) = &declared.value {
                            // The value of a static declaration runs the first
                            // time that declaration is reached.
                            if *scope == DeclareKind::Static
                                && self.the_static_already_ran(*line, &declared.name)
                            {
                                continue;
                            }
                            // Measured on the binary of v1.1.37.02: the static is
                            // marked as ran before its value is read, so the
                            // initializer that calls its own function again — the
                            // `static init := C.make()` of the hashtable — does
                            // not run a second time.
                            if *scope == DeclareKind::Static {
                                self.mark_the_static_as_ran(*line, &declared.name);
                            }
                            let value = self.evaluate(value)?;
                            // Measured on the binary of v2.0.19: the
                            // declaration may carry any operator of the write --
                            // `global n += 1` adds the one to the value that is there
                            // -- and the write of the compound operator reads the
                            // value that is there before it writes the new one.
                            let current = match self.lookup(&declared.name) {
                                Some(value) => Some(value),
                                None => self.the_value_of_a_variable_of_the_runtime(&declared.name),
                            };
                            let stored =
                                self.apply_assign(declared.op, &declared.name, current, value, *line)?;
                            let stored = self.the_value_kept_by_a_variable(stored);
                            self.assign(&declared.name, stored);
                        }
                    }
                    let _ = line;
                }
                Node::Throw { value, line } => {
                    let value = match value {
                        Some(value) => self.evaluate(value)?,
                        None if self.dialect.policy().parser.legacy_commands => {
                            // Measured on the binary of v1.1.37.02: the `throw`
                            // of the v1 without a value is a new exception and
                            // not the value that a catch took -- the `What` is
                            // "Throw", the `Message` is "An exception was
                            // thrown.", the `Extra` is empty, the `Line` is the
                            // line of the `throw` and the `File` is the file of
                            // the script. The v2 throws again what the catch of
                            // the running `try` took.
                            crate::classes::object_with(
                                "object",
                                alloc::vec![
                                    ("What", Value::Text("Throw".into())),
                                    ("Message", Value::Text("An exception was thrown.".into())),
                                    ("Extra", Value::Text("".into())),
                                    ("Line", Value::Int(*line as i64)),
                                    (
                                        "File",
                                        Value::Text(self.script_path().unwrap_or("").into()),
                                    ),
                                ],
                            )
                        }
                        None => match self.caught_value.clone() {
                            Some(value) => value,
                            None => {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: "there is nothing to throw again: no catch took a value."
                                        .into(),
                                    line: *line,
                                }));
                            }
                        },
                    };
                    // The `throw` does not name the value: the `What` of an
                    // error is the name of the place the object was made in,
                    // and it is written when the object is made. Measured on
                    // the binaries of v2.0.33 and of v2.1-alpha.39 and on the
                    // binary of the v2-H, and on the binary of v1.1.37.02,
                    // where the `What` of an error is the name of the command
                    // or of the function that failed.
                    return Err(RuntimeFailure::Thrown(value, *line));
                }
                Node::Loop(l) => {
                    let crate::ast::LoopNode {
                        mode,
                        arguments,
                        body,
                        until,
                        otherwise,
                        line,
                    } = l.as_ref();
                    // Measured on the binary of v2.0.19: every loop
                    // saves the value of `A_Index` when it starts and gives it
                    // back when it ends.
                    let saved = self.the_index_is_saved();
                    // How many turns the loop took: the `else` of the loop runs
                    // when there were none. Every branch of the match below that
                    // can take a turn assigns it.
                    let turns: usize;
                    match mode {
                        LoopKind::Count => {
                            match arguments.first() {
                                Some(node) => {
                                    // Measured on the binary of AutoHotkey
                                    // v1.1.37.02: the `Loop` of the
                                    // v1 is a loop of files when the text of its
                                    // first parameter is not a number, and it is a
                                    // loop of a number of turns when it is.
                                    if self.dialect.policy().parser.legacy_commands
                                        && let Some(pattern) = self.the_pattern_of_the_files_of_the_v1(
                                            node, arguments, *line,
                                        )? {
                                            let outcome = self.the_loop_of_the_files_of_the_v1(
                                                &pattern, arguments, body, until, *line,
                                            );
                                            self.the_index_is_given_back(saved);
                                            return outcome;
                                        }
                                    let count = self.the_count_of_the_loop(node, *line)?;
                                    turns = count.max(0) as usize;
                                    // The fast path: pre-compile simple counted
                                    // loop bodies onto register slots so tight
                                    // loops skip per-statement bookkeeping and
                                    // map lookups.
                                    if count > 0
                                        && let Some(compiled) =
                                            self.compile_fast_loop(body, until, otherwise)
                                        {
                                            let result = self.run_compiled_fast_loop(compiled, count);
                                            self.the_index_is_given_back(saved);
                                            result?;
                                            return Ok(());
                                        }
                                    // Measured on the binary of v2.0.19:
                                    // the index of the turn is the value of
                                    // `A_Index`, and the body may write it: the
                                    // loop goes on from the value that was written.
                                    let mut turn = 1i64;
                                    while turn <= count.max(0) {
                                        self.set_a_index(turn);
                                        let flow = the_flow_of_a_loop_body(self.run_block(body));
                                        if matches!(flow, TheFlowOfALoop::Break) {
                                            break;
                                        }
                                        if let TheFlowOfALoop::Out(failure) = flow {
                                            self.the_index_is_given_back(saved);
                                            return Err(failure);
                                        }
                                        // Measured on the binary of AutoHotkey
                                        // v1.1.37.02: the `until` of
                                        // the v1 is the condition of the loop, and it
                                        // is read after every turn of the body.
                                        if until.is_some() {
                                            match self.the_until_ends_the_loop(until) {
                                                Ok(true) => break,
                                                Ok(false) => {}
                                                Err(failure) => {
                                                    self.the_index_is_given_back(saved);
                                                    return Err(failure);
                                                }
                                            }
                                        }
                                        turn = self.the_index_of_the_turn() + 1;
                                    }
                                }
                                None => {
                                    // Measured on the binary of AutoHotkey
                                    // v1.1.37.02: the v1 takes the
                                    // body of the loop from the statement that
                                    // comes next, and the script that has none
                                    // ends at the loop: the `loop` that is the
                                    // last line of the script ends the script at
                                    // once.
                                    if body.is_empty()
                                        && self.dialect.a_loop_without_a_body_ends_the_script()
                                    {
                                        self.the_index_is_given_back(saved);
                                        return Err(RuntimeFailure::Flow(Flow::Return(None)));
                                    }
                                    // Measured on the binary of v2.0.19 the loop without a count goes
                                    // on until a break. The step count is the
                                    // bound of it, and the body may be empty.
                                    // Measured on the binary of v2.0.19:
                                    // the index of the turn is the number of it,
                                    // and the loop without a count counts as
                                    // well. The loop always takes at least one
                                    // turn when it is entered, so its `else` runs
                                    // only if the body never ran -- which the
                                    // turn counter below says.
                                    let mut turn = 1i64;
                                    turns = 1;
                                    loop {
                                        self.steps_taken += 1;
                                        if !self.no_budget
                                            && !self.persistent
                                            && self.steps_taken > Self::MAX_STEPS
                                        {
                                            self.the_index_is_given_back(saved);
                                            return Err(RuntimeFailure::Error(RuntimeError {
                                                message: format!(
                                                    "the script ran more than {} statements",
                                                    Self::MAX_STEPS
                                                ),
                                                line: *line,
                                            }));
                                        }
                                        self.set_global("A_Index", Value::Int(turn));
                                        turn += 1;
                                        match the_flow_of_a_loop_body(self.run_block(body)) {
                                            TheFlowOfALoop::Next => {}
                                            TheFlowOfALoop::Break => break,
                                            TheFlowOfALoop::Continue => {
                                                // Measured on the binary of v2.0.19 the `Until` is read
                                                // after the turn that `Continue`
                                                // cut short as well -- `Loop { x++;
                                                // continue } Until x = 3` ends with
                                                // x at three.
                                                match self.the_until_ends_the_loop(until) {
                                                    Ok(true) => break,
                                                    Ok(false) => {}
                                                    Err(failure) => {
                                                        self.the_index_is_given_back(saved);
                                                        return Err(failure);
                                                    }
                                                }
                                                continue;
                                            }
                                            TheFlowOfALoop::Out(failure) => {
                                                self.the_index_is_given_back(saved);
                                                return Err(failure);
                                            }
                                        }
                                        // Measured on the binary of AutoHotkey
                                        // v1.1.37.02: the `until` of
                                        // the v1 is the condition of the loop, and it
                                        // is read after every turn of the body.
                                        if until.is_some() {
                                            match self.the_until_ends_the_loop(until) {
                                                Ok(true) => break,
                                                Ok(false) => {}
                                                Err(failure) => {
                                                    self.the_index_is_given_back(saved);
                                                    return Err(failure);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        LoopKind::Parse => {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the parse loop of the v1 takes the name
                            // of the variable whose text is separated, and not its
                            // value.
                            if self.dialect.policy().parser.legacy_commands {
                                let outcome = self.the_parse_loop_of_the_v1(arguments, body, until, *line);
                                self.the_index_is_given_back(saved);
                                return outcome;
                            }
                            let text = self.loop_argument(arguments, 0, *line)?.to_text();
                            let delimiters = match arguments.get(1) {
                                Some(node) => self.evaluate(node)?.to_text(),
                                None => String::new(),
                            };
                            // The characters that are not wanted at the ends
                            // of a field.
                            let omitted = match arguments.get(2) {
                                Some(node) => self.evaluate(node)?.to_text(),
                                None => String::new(),
                            };
                            // Measured on the binary of v2.0.19: a
                            // text that is empty has no field at all, whatever the
                            // delimiters are.
                            let pieces: Vec<String> = if text.is_empty() {
                                Vec::new()
                            } else if delimiters.eq_ignore_ascii_case("csv") {
                                // Measured on the binary of v2.0.19:
                                // the delimiters of the text "csv" read the text as
                                // a comma-separated file, with the quotes of the
                                // fields taken away.
                                the_fields_of_a_csv(&text)
                                    .into_iter()
                                    .map(|piece| {
                                        piece
                                            .trim_matches(|character| omitted.contains(character))
                                            .to_string()
                                    })
                                    .collect()
                            } else if delimiters.is_empty() {
                                // Measured on the binary of v2.0.19 the delimiters that are not
                                // there make every character of the text a
                                // field of its own, and the spaces are
                                // fields too.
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
                            turns = pieces.len();
                            let the_variables_before = self
                                .the_variables_of_a_loop_are_saved(THE_VARIABLE_OF_A_LOOP_THAT_PARSES);
                            let mut failure = None;
                            for (index, piece) in pieces.iter().enumerate() {
                                self.set_global("A_Index", Value::Int(index as i64 + 1));
                                self.set_global("A_LoopField", Value::Text(piece.clone().into()));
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
                                    Err(other) => {
                                        failure = Some(other);
                                        break;
                                    }
                                }
                            }
                            // Measured on the binaries of v2.0.33 and
                            // v2.1-alpha.39: the field of a loop that parses is
                            // given back once the loop has ended.
                            self.the_variables_of_a_loop_are_given_back(
                                THE_VARIABLE_OF_A_LOOP_THAT_PARSES,
                                &the_variables_before,
                            );
                            if let Some(other) = failure {
                                self.the_index_is_given_back(saved);
                                return Err(other);
                            }
                        }
                        LoopKind::Files => {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the `Loop Files` of the v1 is the `Loop`
                            // whose first parameter is the word "Files": the
                            // pattern of the files is the second parameter and the
                            // mode is the third one.
                            if self.dialect.policy().parser.legacy_commands {
                                let outcome = self.the_loop_of_the_files_of_the_v1_with_the_kind(
                                    arguments, body, until, *line,
                                );
                                self.the_index_is_given_back(saved);
                                return outcome;
                            }
                            // v2 takes the pattern first and the mode second,
                            // and the folder is the one the script runs in.
                            if arguments.len() > 2 {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: "\"Loop Files\" accepts at most 2 parameters.".into(),
                                    line: *line,
                                }));
                            }
                            let pattern = self.loop_argument(arguments, 0, *line)?.to_text();
                            let mode = match arguments.get(1) {
                                Some(node) => self.evaluate(node)?.to_text(),
                                None => String::new(),
                            };
                            // Measured on the binary of AutoHotkey v2.0.19 the mode of the `Loop Files` is a set of
                            // letters -- the "R" walks into the folders, the "D"
                            // and the "K" give the folders, the "F" and the "V"
                            // give the files -- and the spaces between them are
                            // ignored. The letter that is not one of them is
                            // refused when the loop runs.
                            if let Some(letter) = the_letter_that_the_mode_does_not_carry(&mode) {
                                return Err(RuntimeFailure::Error(RuntimeError {
                                    message: format!(
                                        "the mode of a `Loop Files` is the \"R\", the \"D\", the \"F\", the \"V\" or the \"K\", and the letter \"{letter}\" is not one of them."
                                    ),
                                    line: *line,
                                }));
                            }
                            let folder = self.desktop().working_directory().map_err(|reason| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: reason,
                                    line: *line,
                                })
                            })?;
                            let files = self
                                .desktop()
                                .list_files(&folder, &pattern, &mode)
                                .map_err(|reason| {
                                    RuntimeFailure::Error(RuntimeError {
                                        message: reason,
                                        line: *line,
                                    })
                                })?;
                            turns = files.len();
                            let the_variables_before = self.the_variables_of_a_loop_are_saved(
                                THE_VARIABLES_OF_A_LOOP_OF_THE_FILES,
                            );
                            let mut failure = None;
                            for (index, file) in files.iter().enumerate() {
                                let name = the_name_of(file);
                                let extension = the_extension_of(name);
                                let path = Self::the_path_of_the_turn(file, &folder, &pattern);
                                self.set_global("A_Index", Value::Int(index as i64 + 1));
                                self.set_global("A_LoopFileFullPath", Value::Text(file.clone().into()));
                                self.set_global("A_LoopFileName", Value::Text(name.to_string().into()));
                                self.set_global("A_LoopFileExt", Value::Text(extension.to_string().into()));
                                // Measured on the binaries of v2.0.33 and
                                // v2.1-alpha.39: the path of a turn carries
                                // the extension of the file, and the folder
                                // of the turn is the folder of that path.
                                self.set_global(
                                    "A_LoopFileDir",
                                    Value::Text(the_folder_of(&path).to_string().into()),
                                );
                                self.set_global("A_LoopFilePath", Value::Text(path.into()));
                                // Measured on the same two binaries: a turn
                                // of a `Loop Files` carries the size, the
                                // attributes and the three times of the file.
                                self.set_the_size_the_attributes_and_the_times_of_the_turn(file);
                                // Measured on the binaries of v2.0.33 and
                                // v2.1-alpha.39: in a turn of a `Loop Files`
                                // the two short names of the files are the
                                // short name and the short path of the file,
                                // and outside a turn they are the empty text.
                                // A desktop that cannot say the short path of
                                // a path refuses the read of a turn with the
                                // reason, and the reason is not there outside
                                // a turn.
                                let names_are_set =
                                    self.set_the_short_names_of_the_turn(file, &folder, &pattern);
                                let outcome = self.in_a_turn_of_a_loop_of_the_files(
                                    !names_are_set,
                                    |rt| rt.run_block(body),
                                );
                                match the_flow_of_a_loop_body(outcome) {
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
                                    Err(other) => {
                                        failure = Some(other);
                                        break;
                                    }
                                }
                            }
                            // Measured on the binaries of v2.0.33 and
                            // v2.1-alpha.39: the variables of a loop of the
                            // files are given back the way they were when the
                            // loop began once it has ended -- the empty text
                            // for a loop that is not inside another one.
                            self.the_variables_of_a_loop_are_given_back(
                                THE_VARIABLES_OF_A_LOOP_OF_THE_FILES,
                                &the_variables_before,
                            );
                            if let Some(other) = failure {
                                self.the_index_is_given_back(saved);
                                return Err(other);
                            }
                        }
                        LoopKind::Read => {
                            // Measured on the binary of AutoHotkey v1.1.37.02 the read loop of the v1 takes the name
                            // of the file in its second parameter, and the file
                            // where the text goes in its third one.
                            if self.dialect.policy().parser.legacy_commands {
                                let outcome = self.the_read_loop_of_the_v1(arguments, body, until, *line);
                                self.the_index_is_given_back(saved);
                                return outcome;
                            }
                            let path = self.loop_argument(arguments, 0, *line)?.to_text();
                            // The file of the loop is where a `FileAppend` that
                            // has no name of its own writes.
                            //
                            // Measured on the binary of v2.0.19:
                            // the name of the file of a `FileAppend` may be left
                            // out inside the body of a `Loop Read` that has a
                            // file of its own.
                            let output = match arguments.get(1) {
                                Some(node) => self.evaluate(node)?.to_text(),
                                None => String::new(),
                            };
                            let lines = self.desktop().read_file(&path).map_err(|reason| {
                                RuntimeFailure::Error(RuntimeError {
                                    message: reason,
                                    line: *line,
                                })
                            })?;
                            self.loop_output_files.push(output);
                            turns = lines.len();
                            let the_variables_before = self
                                .the_variables_of_a_loop_are_saved(THE_VARIABLE_OF_A_LOOP_THAT_READS);
                            let mut failure = None;
                            for (index, line_text) in lines.iter().enumerate() {
                                self.set_global("A_Index", Value::Int(index as i64 + 1));
                                // Measured on the binary of v2.0.19 the line of the file is
                                // `A_LoopReadLine`, and `A_LoopField` is the
                                // field of the loop that parses.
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
                                    Err(other) => {
                                        failure = Some(other);
                                        break;
                                    }
                                }
                            }
                            self.loop_output_files.pop();
                            // Measured on the binaries of v2.0.33 and
                            // v2.1-alpha.39: the line of a loop that reads is
                            // given back once the loop has ended.
                            self.the_variables_of_a_loop_are_given_back(
                                THE_VARIABLE_OF_A_LOOP_THAT_READS,
                                &the_variables_before,
                            );
                            if let Some(other) = failure {
                                self.the_index_is_given_back(saved);
                                return Err(other);
                            }
                        }
                        LoopKind::Reg => {
                            // The `Loop, Reg` of the v1: the key is the first
                            // parameter and the mode the second; the values of
                            // the key come first, then the subkeys, and the
                            // recursion walks into them.
                            let key = match arguments.first() {
                                Some(node) => self.the_text_of_the_parameter_of_the_loop(node, *line)?,
                                None => String::new(),
                            };
                            let mode = match arguments.get(1) {
                                Some(node) => self.the_text_of_the_parameter_of_the_loop(node, *line)?,
                                None => String::new(),
                            };
                            // The v1: a key of the registry that cannot be
                            // opened is not a failure -- the loop has no
                            // turn and the script goes on.
                            let quiet = self
                                .dialect()
                                .a_key_of_the_registry_that_cannot_be_opened_is_not_a_failure();
                            let entries = match self.desktop().registry_enumerate(&key, &mode, quiet)
                            {
                                Ok(entries) => entries,
                                Err(reason) => {
                                    if quiet {
                                        Vec::new()
                                    } else {
                                        return Err(RuntimeFailure::Error(RuntimeError {
                                            message: reason,
                                            line: *line,
                                        }));
                                    }
                                }
                            };
                            turns = entries.len();
                            let the_family = if self.dialect.is_the_v1() {
                                THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY_OF_THE_V1
                            } else {
                                THE_VARIABLES_OF_A_LOOP_OF_THE_REGISTRY
                            };
                            let the_variables_before =
                                self.the_variables_of_a_loop_are_saved(the_family);
                            let mut failure = None;
                            for (index, entry) in entries.iter().enumerate() {
                                self.set_global("A_Index", Value::Int(index as i64 + 1));
                                self.set_global("A_LoopRegName", Value::Text(entry.name.clone().into()));
                                self.set_global("A_LoopRegType", Value::Text(entry.kind.clone().into()));
                                self.set_global("A_LoopRegKey", Value::Text(entry.root.clone().into()));
                                // Measured on the binaries of v2.0.33 and
                                // v2.1-alpha.39: the v2 has no
                                // `A_LoopRegSubKey`, and the read of it is the
                                // failure of a variable that has no value.
                                if self.dialect.is_the_v1() {
                                    self.set_global(
                                        "A_LoopRegSubKey",
                                        Value::Text(entry.subkey.clone().into()),
                                    );
                                }
                                self.set_global(
                                    "A_LoopRegTimeModified",
                                    Value::Text(entry.modified.clone().into()),
                                );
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
                                    Err(other) => {
                                        failure = Some(other);
                                        break;
                                    }
                                }
                            }
                            // Measured on the three binaries: the variables of
                            // a loop of the registry are given back once the
                            // loop has ended.
                            self.the_variables_of_a_loop_are_given_back(
                                the_family,
                                &the_variables_before,
                            );
                            if let Some(other) = failure {
                                self.the_index_is_given_back(saved);
                                return Err(other);
                            }
                        }
                    }
                    // Measured on the binary of v2.0.19: the `else`
                    // of a `Loop` runs when the loop took no turn -- the counted
                    // zero, the parse of an empty text, the files of a pattern
                    // that names nothing, the read of an empty file.
                    if turns == 0
                        && let Some(otherwise) = otherwise {
                            self.run_block(otherwise)?;
                        }
                    self.the_index_is_given_back(saved);
                }
                Node::Directive {
                    name,
                    argument,
                    line,
                } => {
                    detail = self.directive(name, argument, *line)?;
                }
                // A label names a line of the script: it does nothing by
                // itself.
                Node::Label { .. } => {}
                // The value of an expression that is a statement is computed and
                // thrown away.
                Node::Expression { value, .. } => {
                    // Nothing reads the value, so the value of a call that
                    // answered no value is tolerated: measured on the binary
                    // of v2.1-alpha.39, the `F()` of a statement runs for a
                    // function `F` that answers `unset`.
                    self.the_no_value_is_tolerated = true;
                    // Measured on the binary of v1.1.37.02 and read in
                    // `script.cpp` (the line of the `++` is the ACT_ADD of
                    // the variable and one): a line that is only the
                    // increment or the decrement of a variable reads the
                    // number at the start of the text as the command does
                    // -- the `a++` of "abc" is one, and the `a++` of
                    // "5abc" is six -- while the increment inside an
                    // expression requires a pure number.
                    if self.dialect.is_the_v1()
                        && let Node::Unary {
                            op:
                                op @ (UnaryOp::PreIncrement
                                | UnaryOp::PostIncrement
                                | UnaryOp::PreDecrement
                                | UnaryOp::PostDecrement),
                            operand,
                            line,
                        } = value.as_ref()
                        && let Node::Var { name, .. } = operand.as_ref()
                    {
                        if !self
                            .dialect
                            .the_increment_of_a_built_in_variable_changes_nothing(name)
                        {
                            let step = match op {
                                UnaryOp::PreIncrement | UnaryOp::PostIncrement => 1,
                                _ => -1,
                            };
                            let current = match self.lookup(name) {
                                Some(current) => current,
                                None if self.dialect.policy().runtime.unset_is_blank => {
                                    self.the_value_of_an_unset_variable(name)
                                }
                                None => return Err(self.the_unassigned_failure(name, *line)),
                            };
                            let stored = self.apply_assign(
                                AssignOp::Add,
                                name,
                                Some(current),
                                Value::Int(step),
                                *line,
                            )?;
                            let stored = self.the_value_kept_by_a_variable(stored);
                            self.assign(name, stored);
                        }
                    } else {
                        self.evaluate(value)?;
                    }
                }
                // The expression of a parameter of the v1 is not a statement: the
                // command that holds the parameter reads it.
                Node::LegacyExpression { value, .. } => {
                    self.the_no_value_is_tolerated = true;
                    self.evaluate(value)?;
                }
                // The jump of a `Goto`: the run goes on at the label.
                Node::Gosub { name, line } => {
                    // The subroutine of the v1: the statements after the label
                    // run until the `Return`, and the run goes on after the
                    // Gosub. The `%name%` of the label is resolved when it runs.
                    let mut target = name.clone();
                    if target.contains('%') {
                        target = self.the_substitution_of_the_v1(&target, *line)?;
                    }
                    let statements = self.the_statements_of_the_script.clone();
                    if let Some(place) = the_place_of_the_label(statements.as_slice(), &target) {
                        let body = the_body_of_a_label(statements.as_slice(), place);
                        self.the_labels_that_run.push(TheLabelThatRuns {
                            name: target.clone(),
                            frames: self.frames.len(),
                            a_thread_of_its_own: false,
                        });
                        let answer = self.run_block(&body);
                        self.the_labels_that_run.pop();
                        match answer {
                            Err(RuntimeFailure::Flow(Flow::Return(_))) => {}
                            other => other?,
                        }
                    } else {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: self.the_message_of_a_label_that_is_not_there(&target),
                            line: *line,
                        }));
                    }
                }
                Node::Goto { name, line } => {
                    if self.the_jump_leaves_a_finally(name) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "Jumps cannot exit a FINALLY block.".to_string(),
                            line: *line,
                        }));
                    }
                    return Err(RuntimeFailure::Flow(Flow::Goto {
                        name: name.clone(),
                        line: *line,
                        computed: false,
                    }));
                }
                // The jump of a `Goto` whose label is computed: the label is
                // resolved when the jump runs, among the labels of the blocks
                // that enclose it. Measured on the binary of v2.0.19.
                Node::GotoComputed { value, line } => {
                    let name = self.evaluate(value)?.to_text();
                    if self.the_jump_leaves_a_finally(&name) {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "Jumps cannot exit a FINALLY block.".to_string(),
                            line: *line,
                        }));
                    }
                    return Err(RuntimeFailure::Flow(Flow::Goto {
                        name,
                        line: *line,
                        computed: true,
                    }));
                }
                // The hotkey of the v1: the definition of it is a label, and
                // the code that comes after it is a part of the thread that is
                // running. The hotkey itself is registered when the script
                // loads, and the section of the script that runs ends at the
                // definition.
                //
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the body of a hotkey runs with the scope of the script, and
                // the `return` of it ends the thread of the hotkey.
                Node::HotkeyDefinition { body, .. } => {
                    if self.in_the_body_of_a_hotkey {
                        self.run_block(body)?;
                    }
                }
                Node::Break { level, .. } => return Err(RuntimeFailure::Flow(Flow::Break(*level))),
                Node::Continue { level, .. } => {
                    return Err(RuntimeFailure::Flow(Flow::Continue(*level)));
                }
                // The spread is not a value: it is an argument of a call, and
                // every call that reads its arguments takes it apart. Reaching
                // this one means a call read its arguments one by one without
                // asking for them, and the spread is refused rather than
                // dropped.
                Node::Spread { line, .. } => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "Missing operand.".into(),
                        line: *line,
                    }));
                }
                Node::Return {
                    value,
                    tail,
                    fat_arrow,
                    line,
                } => {
                    // **Measured on the release of the v2-H:** a `return`
                    // whose value is the name alone answers the variable of
                    // the caller, and not the global of the name
                    // (`y-macro-bare-return`: `before`).
                    let mut named = false;
                    if self.macro_reads.last().is_some()
                        && let Some(Node::Var { name, .. }) = value.as_deref()
                    {
                        self.macro_reads_of_the_caller
                            .push((self.frames.len(), name.clone()));
                        named = true;
                    }
                    let is_fat_arrow_v21 = *fat_arrow && self.the_v2_1_mode_is_carried();
                    let explicit_unset_kw = value.as_deref().is_some_and(the_node_is_unset);
                    let read = match value {
                        Some(node) if is_fat_arrow_v21 && the_line_of_a_call(node).is_some() => {
                            let prev_tolerated = self.the_no_value_is_tolerated;
                            self.the_no_value_is_tolerated = true;
                            self.last_call_was_blank_return = false;
                            let res = self.evaluate(node);
                            self.the_no_value_is_tolerated = prev_tolerated;
                            res.map(Some)
                        }
                        Some(node) => self.evaluate(node).map(Some),
                        None => Ok(None),
                    };
                    if named {
                        self.macro_reads_of_the_caller.pop();
                    }
                    let value = read?.map(|v| match v {
                        Value::Skipped => Value::Unset,
                        other => other,
                    });
                    if is_fat_arrow_v21
                        && matches!(value, Some(Value::Unset))
                        && !self.last_call_was_blank_return
                        && !explicit_unset_kw
                    {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "No value was returned.".to_string(),
                            line: *line,
                        }));
                    }
                    // The list of the v1 runs after the value is read, and
                    // before the answer goes back.
                    for item in tail {
                        self.evaluate(item)?;
                    }
                    return Err(RuntimeFailure::Flow(Flow::Return(value)));
                }
                Node::ExitApp { code, .. } => {
                    let code = match code {
                        Some(node) => self.evaluate(node)?.to_number().unwrap_or(0.0) as i32,
                        None => 0,
                    };
                    self.exit_requested = Some(code);
                    return Err(RuntimeFailure::Flow(Flow::Exit(code)));
                }
                Node::FunctionDef(fd) => {
                    detail = format!("{} is defined", fd.name);
                }
                Node::Unary { op, operand, line } => {
                    // `x++` and `x--` are statements of their own: they have
                    // a side, and the value they leave behind is not used.
                    if matches!(
                        op,
                        UnaryOp::PreIncrement
                            | UnaryOp::PreDecrement
                            | UnaryOp::PostIncrement
                            | UnaryOp::PostDecrement
                    ) {
                        self.increment(*op, operand, *line)?;
                        if tracing {
                            detail = "the variable moved".into();
                        }
                    } else {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "this is an expression, not a statement".into(),
                            line: statement.line(),
                        }));
                    }
                }
                Node::Index { .. } => {
                    // An item that is a statement is read, and the value it
                    // leaves behind is not used: v2 reads it.
                    self.evaluate(statement)?;

                    if tracing {
                        detail = "the item was read".into();
                    }
                }
                Node::DynamicName { .. } => {
                    // A name that the script builds is a statement that reads
                    // it, and the value it leaves behind is not used.
                    self.evaluate(statement)?;

                    if tracing {
                        detail = "the variable was read".into();
                    }
                }
                Node::Literal { .. }
                | Node::Var { .. }
                | Node::Binary { .. }
                | Node::Unset { .. }
                | Node::Ternary { .. }
                | Node::Group { .. }
                | Node::Maybe { .. }
                | Node::LegacyComparison { .. }
                | Node::LegacyMatch { .. }
                | Node::LegacyControl { .. }
                | Node::Empty { .. } => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "this is an expression, not a statement".into(),
                        line: statement.line(),
                    }));
                }
                Node::Legacy { items, .. } => {
                    // Measured on the binary of v2.0.19: the list
                    // of v1 is evaluated, and its value is thrown away.
                    for item in items {
                        self.evaluate(item)?;
                    }
                    detail = "the list of v1".into();
                }
            }
            Ok(())
        })();

        let elapsed_ms = if measure_time {
            let elapsed = self.now_ms().saturating_sub(started);
            if elapsed > 0 {
                self.timeout_check_due = true;
            }
            elapsed
        } else {
            0
        };
        let op = op_name_cow(statement, self.dialect);
        if !tracing
            && elapsed_ms == 0
            && matches!(&result, Ok(()) | Err(RuntimeFailure::Flow(_)))
            && self.steps.len() >= Self::MAX_RECORDED_STEPS
        {
            let slot = &mut self.steps[self.steps_head];
            slot.line = statement.line();
            slot.op = op;
            slot.detail.clear();
            slot.ok = result.is_ok();
            slot.elapsed_ms = 0;
            self.steps_head += 1;
            if self.steps_head == Self::MAX_RECORDED_STEPS {
                self.steps_head = 0;
            }
            return result;
        }
        let mut step = RecordedStep {
            line: statement.line(),
            op,
            detail: if tracing {
                self.details_formatted += 1;
                detail
            } else {
                String::new()
            },
            ok: result.is_ok(),
            elapsed_ms,
        };
        if let Err(failure) = &result {
            // The reason of the failure is the detail of the step that
            // failed: the trace says what failed and where.
            step.detail = the_reason_of_the_failure(failure);
            #[cfg(feature = "std")]
            if !matches!(failure, RuntimeFailure::Flow(_)) {
                let cur_depth = (self.frames.len() + 1) as u16;
                if self.trace_recorder.is_some() {
                    let (file_index, orig_line) = self.trace_loc_for(statement.line());
                    if let Some(rec) = self.trace_recorder.as_mut() {
                        rec.record_throw_in_file(file_index, orig_line, cur_depth, &step.detail);
                    }
                }
                if let Some(mut dbg) = self.debugger.take() {
                    let frame_depth = self.frames.len();
                    let mut stopped = false;
                    if dbg.has_exception_breakpoint()
                        && dbg.pause_and_serve(self, frame_depth, "exception")
                            == crate::debug::DebugAction::Stop
                    {
                        stopped = true;
                    }
                    self.debugger = Some(dbg);
                    if stopped {
                        self.remember_the_step(step);
                        return Err(RuntimeFailure::Flow(Flow::Exit(0)));
                    }
                }
            }
        }
        self.remember_the_step(step);
        result
    }


    /// The step goes into the trace, and the trace keeps the last ones.
    ///
    /// The slow steps go aside: they are the ones that say where the time
    /// of the run went, and the trace of the last steps would drop them.
    #[inline]
    pub(super) fn remember_the_step(&mut self, mut step: RecordedStep) {
        if step.elapsed_ms > 0 && step.elapsed_ms >= the_threshold_of_the_slow_list() {
            if step.detail.len() > Self::MAX_DETAIL_CHARS {
                let mut end = Self::MAX_DETAIL_CHARS;
                while end > 0 && !step.detail.is_char_boundary(end) {
                    end -= 1;
                }
                step.detail.truncate(end);
            }
            if self.slow_steps.len() < Self::MAX_SLOW_STEPS {
                self.slow_steps.push(step.clone().into_step());
            } else {
                // Prune before cloning/shifting if the slowest tracked step already meets or exceeds this step.
                let mut slowest = 0;
                for (index, other) in self.slow_steps.iter().enumerate().skip(1) {
                    if other.elapsed_ms < self.slow_steps[slowest].elapsed_ms {
                        slowest = index;
                    }
                }
                if step.elapsed_ms > self.slow_steps[slowest].elapsed_ms {
                    self.slow_steps[slowest] = step.clone().into_step();
                }
            }
        }
        if self.steps.len() < Self::MAX_RECORDED_STEPS {
            self.steps.push(step);
        } else {
            self.steps[self.steps_head] = step;
            self.steps_head += 1;
            if self.steps_head == Self::MAX_RECORDED_STEPS {
                self.steps_head = 0;
            }
        }
    }

    // -- the for loop ---------------------------------------------------------------

    /// The loop that walks what an object enumerates.
    ///
    /// The source is asked once, before the loop, and the enumerator it
    /// gives is walked turn by turn. The variables of the loop go back
    /// to the values they had before it: v2 restores them.
    pub(super) fn for_loop(
        &mut self,
        variables: &[String],
        source: &Node,
        body: &[Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        // v2 saves/restores loop variables around `for`; v1 keeps their final
        // iteration values after the loop completes (measured on v1.1.37.02).
        let saved: Vec<(String, Option<Value>)> = if self.dialect.the_for_is_the_one_of_the_v1() {
            Vec::new()
        } else {
            variables
                .iter()
                .filter(|name| !name.is_empty())
                .map(|name| (name.clone(), self.lookup_variable(name)))
                .collect()
        };
        let object = self.evaluate(source)?;
        if let Some((fast_source, compiled_for)) =
            self.compile_fast_for(variables, &object, body, until, otherwise)
        {
            let saved_index = self.the_index_is_saved();
            let outcome = self.run_compiled_fast_for(fast_source, compiled_for);
            for (name, value) in saved {
                self.restore_variable(&name, value);
            }
            self.the_index_is_given_back(saved_index);
            return outcome;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `for` of the v1 walks the keys of the array, and it asks for them
        // even when the script gave it one name.
        let wanted = if self.dialect.the_for_is_the_one_of_the_v1() {
            2
        } else {
            variables.len()
        };
        let enumerator = if self.dialect.the_for_is_the_one_of_the_v1() {
            // Measured on the binary of AutoHotkey v1.1.37.02: the `for`
            // of the v1 walks the own properties of the object: the
            // numeric ones come first, in the order of their numbers, and
            // the text ones come after, in the order of their names.
            //
            // The value that is not an object has no property: the
            // `for i in 5` of the v1 has no turn and it does not fail.
            //
            // An instance of the `Struct` of the AHK_H is the exception: it
            // enumerates its fields, the way the page reads `for k,v in s`,
            // and not the keys the tree keeps in the object.
            if crate::h::struct_object::is_an_instance(&object) {
                self.the_enumerator(&object, wanted, line)?
            } else if let Some(com_enum) = crate::classes::comvalue::try_enumerate(&object, self, line) {
                com_enum?
            } else if matches!(object, Value::Object(_))
                && (self.find_method_on(&object, "_newenum").is_some()
                    || self.callable_descriptor_or_prop_on(&object, "_newenum").is_some())
            {
                return self.run_v1_custom_newenum_loop(
                    &object,
                    variables,
                    body,
                    until,
                    otherwise,
                    saved,
                    line,
                );
            } else {
                let Some(pairs) = self.the_pairs_of_the_v1(&object, line)? else {
                    for (name, value) in saved {
                        self.restore_variable(&name, value);
                    }
                    return Ok(());
                };
                crate::classes::enumerator::make(
                    pairs,
                    crate::classes::enumerator::Alone::TheValue,
                )
            }
        } else {
            self.the_enumerator(&object, wanted, line)?
        };
        // The enumerator has to be something that can be called: v2 fails
        // there before the body of the loop runs.
        if let Err(failure) = self.check_the_enumerator(&enumerator, line) {
            for (name, value) in saved {
                self.restore_variable(&name, value);
            }
            return Err(failure);
        }
        // Measured on the binary of v2.0.19: every loop saves
        // the value of `A_Index` when it starts and gives it back when it
        // ends.
        let saved_index = self.the_index_is_saved();
        let mut turns = 0usize;
        let mut outcome = Ok(());
        loop {
            // The enumerator hands out the turns one by one, and the body
            // of the loop runs between them.
            let item = match self.the_next_item(&enumerator, variables, wanted, line) {
                Ok(Some(item)) => item,
                Ok(None) => break,
                Err(failure) => {
                    outcome = Err(failure);
                    break;
                }
            };
            turns += 1;
            // Measured on the binary of AutoHotkey v1.1.37.02: the v1 has
            // no limit of turns, and the `for` of the v1 is the walk of the
            // keys of an array: an array of a thousand names is a script of
            // the v1. The budget of the run is what stops a loop that
            // never ends.
            if (turns == 1 || (turns & 63) == 0 || self.timeout.is_zero())
                && self.the_budget_is_over()
            {
                outcome = Err(RuntimeFailure::Timeout(Timeout {
                    seconds: self.timeout.as_secs_f64(),
                }));
                break;
            }
            // The values of the turn are given to the variables before
            // the body runs: the key and the value, or the value alone.
            if let Err(failure) = self.set_loop_variables(variables, &item, line) {
                outcome = Err(failure);
                break;
            }
            self.set_global("A_Index", Value::Int(turns as i64));
            // Measured on the binary of v2.0.19: the `until`
            // of a `for` is read after every turn, and after a `continue`
            // too, the way the other loops read it.
            match the_flow_of_a_loop_body(self.run_block(body)) {
                TheFlowOfALoop::Next | TheFlowOfALoop::Continue => {}
                TheFlowOfALoop::Break => break,
                TheFlowOfALoop::Out(failure) => {
                    outcome = Err(failure);
                    break;
                }
            }
            match self.the_until_ends_the_loop(until) {
                Ok(true) => break,
                Ok(false) => {}
                Err(failure) => {
                    outcome = Err(failure);
                    break;
                }
            }
        }
        for (name, value) in saved {
            self.restore_variable(&name, value);
        }
        self.the_index_is_given_back(saved_index);
        // Measured on the binary of v2.0.19: the `else` of a
        // `for` runs when the source held no value to walk.
        if outcome.is_ok() && turns == 0
            && let Some(otherwise) = otherwise {
                outcome = self.run_block(otherwise);
            }
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_v1_custom_newenum_loop(
        &mut self,
        object: &Value,
        variables: &[String],
        body: &[Node],
        until: &Option<Box<Node>>,
        otherwise: &Option<Vec<Node>>,
        saved: Vec<(String, Option<Value>)>,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        let enum_obj = match self.call_method_on(object, "_newenum", &[], line) {
            Ok(obj) => obj,
            Err(failure) => {
                for (name, value) in saved {
                    self.restore_variable(&name, value);
                }
                return Err(failure);
            }
        };
        if !matches!(enum_obj, Value::Object(_)) {
            for (name, value) in saved {
                self.restore_variable(&name, value);
            }
            return Ok(());
        }
        let references: Vec<Value> = variables
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| {
                let scope = self.the_scope_of(name);
                Value::Reference(Box::new(Reference {
                    name: name.clone(),
                    scope,
                    alias: true,
                    owner: self.the_owner_of_the_static(name),
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                }))
            })
            .collect();
        let saved_index = self.the_index_is_saved();
        let mut turns = 0usize;
        let mut outcome = Ok(());
        loop {
            let keep = match self.call_method_on_with_values(&enum_obj, "next", &references, line) {
                Ok(v) => v,
                Err(failure) => {
                    outcome = Err(failure);
                    break;
                }
            };
            if !keep.truthy() {
                break;
            }
            turns += 1;
            if (turns == 1 || (turns & 63) == 0 || self.timeout.is_zero())
                && self.the_budget_is_over()
            {
                outcome = Err(RuntimeFailure::Timeout(Timeout {
                    seconds: self.timeout.as_secs_f64(),
                }));
                break;
            }
            self.set_global("A_Index", Value::Int(turns as i64));
            match the_flow_of_a_loop_body(self.run_block(body)) {
                TheFlowOfALoop::Next | TheFlowOfALoop::Continue => {}
                TheFlowOfALoop::Break => break,
                TheFlowOfALoop::Out(failure) => {
                    outcome = Err(failure);
                    break;
                }
            }
            match self.the_until_ends_the_loop(until) {
                Ok(true) => break,
                Ok(false) => {}
                Err(failure) => {
                    outcome = Err(failure);
                    break;
                }
            }
        }
        for (name, value) in saved {
            self.restore_variable(&name, value);
        }
        self.the_index_is_given_back(saved_index);
        if outcome.is_ok() && turns == 0
            && let Some(otherwise) = otherwise
        {
            outcome = self.run_block(otherwise);
        }
        outcome
    }

    /// The pairs of the own properties of a value of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `for k, v in o` of the v1 walks the own properties of the object:
    /// the numeric ones come first, in the order of their numbers, and the
    /// text ones come after, in the order of their names. The items of an
    /// array are the numeric properties of it, and the text properties of
    /// the array come after them: the `[1, 2]` with the property "name"
    /// gives 1, 2 and "name".
    ///
    /// The names of the text properties do not know their case, and the
    /// name that is written is the name that the enumeration gives.
    ///
    /// The value that is not an object has no property: the `for i in 5`
    /// of the v1 has no turn and it does not fail.
    pub(super) fn the_pairs_of_the_v1(
        &mut self,
        object: &Value,
        line: u32,
    ) -> Result<Option<Vec<(Value, Value)>>, RuntimeFailure> {
        let Value::Object(cell) = object else {
            return Ok(None);
        };
        // The items of an array are the numeric properties of it.
        let is_array = cell.borrow().properties.contains_key("array state");
        let mut numeric: BTreeMap<i64, Value> = BTreeMap::new();
        if is_array {
            let count = Node::Literal {
                value: LiteralValue::Integer(2),
                line,
            };
            let enumerator = self.call_method_on(object, "__enum", &[count], line)?;
            for (key, value) in crate::classes::enumerator::the_pairs_of(&enumerator) {
                let Some(number) = key.to_number() else { continue };
                numeric.insert(number as i64, value);
            }
        }
        // The own properties of the object: the names of them do not know
        // their case, and they come in the order of their names.
        let mut text: Vec<(Value, Value)> = Vec::new();
        {
            let borrowed = cell.borrow();
            for (name, property) in borrowed.properties.iter() {
                // The names that the runtime owns are not properties of
                // the object.
                if name.as_str() == BASE
                    || name.as_str() == CLASS_NAME
                    || name.as_str() == "prototype"
                    || name.as_str() == "array state"
                    || name.starts_with('\u{1}')
                    // Measured on the binary of v1.1.37.02: the `for k, v in o`
                    // of the v1 over the object of the `O)` mode has no turn.
                    || name.as_str() == crate::classes::regexmatchinfo::THE_STATE_OF_THE_V1
                {
                    continue;
                }
                if let Some(rest) = name.strip_prefix("\u{2}int:")
                    && let Ok(number) = rest.parse::<i64>()
                {
                    numeric.insert(number, property.value.clone());
                    continue;
                }
                // A property whose name is a whole number (in non-v1 or raw string keys)
                // walks before text properties unless kept distinct under v1.
                if !self.dialect.the_item_of_an_object_is_its_property()
                    && let Ok(number) = name.parse::<i64>()
                {
                    numeric.insert(number, property.value.clone());
                } else {
                    text.push((
                        Value::Text(property.name.clone().into()),
                        property.value.clone(),
                    ));
                }
            }
        }
        let mut pairs: Vec<(Value, Value)> = numeric
            .into_iter()
            .map(|(number, value)| (Value::Int(number), value))
            .collect();
        pairs.extend(text);
        Ok(Some(pairs))
    }

    /// The enumerator of a value.
    ///
    /// The value is asked for its `__Enum`, and the enumerator it gives is
    /// the one the loop walks. A value that has no `__Enum` and is an
    /// enumerator of its own is the enumerator itself.
    pub(super) fn the_enumerator(
        &mut self,
        object: &Value,
        wanted: usize,
        line: u32,
    ) -> Result<Value, RuntimeFailure> {
        if self.can_enumerate(object) {
            let count = Node::Literal {
                value: LiteralValue::Integer(wanted as i64),
                line,
            };
            return self.call_method_on(object, "__enum", &[count], line);
        }
        if let Some(enumerator) = crate::classes::comvalue::try_enumerate(object, self, line) {
            return enumerator;
        }
        // An enumerator is a function of its own kind, and a loop walks it
        // the way it walks any other function.
        if crate::classes::enumerator::is_one(object) {
            return Ok(object.clone());
        }
        // Measured on the binary of the v2-H: the `for` of a `UObject` walks
        // its own properties in the order they were written, and `for k in o`
        // gives the name alone. The plain object of the v2 is not one of them
        // -- the official v2.0.33 refuses the `for` of an object -- and an
        // instance of a class of the script is refused by the fork as well.
        let is_the_unsorted_object = match object {
            Value::Object(value) => {
                let borrowed = value.borrow();
                !matches!(borrowed.class.as_str(), "map" | "array")
                    && the_object_is_unsorted(&borrowed)
            }
            _ => false,
        };
        if is_the_unsorted_object {
            return Ok(self.own_method(object, "ownprops", &[], line)?);
        }
        // A primitive asks the prototype of its class for the enumerator: a
        // script may put one there with `DefineProp`. Measured on the binary
        // of v2.0.19: after
        // `({}.DefineProp)(String.Prototype, "__Enum", {Call: ...})`, the
        // `for c in "abc"` asks it and walks what it answers.
        if let Some(enumerator) = self.the_prototype_enum_of(object, wanted, line) {
            return enumerator;
        }
        Err(RuntimeFailure::Error(RuntimeError {
            message: "Value not enumerable.".into(),
            line,
        }))
    }

    /// The enumerator that the prototype of a primitive carries.
    ///
    /// Measured on the binary of v2.0.19: a script puts an
    /// `__Enum` into the prototype of a class with
    /// `({}.DefineProp)(String.Prototype, "__Enum", {Call: (this, n) => ...})`,
    /// and the `for` over a value of that class asks it with the value as
    /// `this` and the number of the variables of the loop. The chain of the
    /// classes is walked the way the `is` walks it, so a prototype with the
    /// enumerator on `Primitive` answers for the strings and the numbers
    /// alike.
    pub(super) fn the_prototype_enum_of(
        &mut self,
        value: &Value,
        wanted: usize,
        line: u32,
    ) -> Option<Result<Value, RuntimeFailure>> {
        let mut class = Some(value.type_name().name().to_lowercase());
        while let Some(name) = class {
            let prototype = self.the_prototype_of(&name)?;
            let stored = match &prototype {
                Value::Object(object) => object
                    .borrow()
                    .properties
                    .get("__enum")
                    .map(|property| property.value.clone()),
                _ => None,
            };
            if let Some(stored) = stored {
                let members = self.the_members_of_a_descriptor(&stored)?;
                let call = members.get("call")?.value.clone();
                let values = vec![Value::Int(wanted as i64)];
                return Some(self.call_the_function(&call, value, &values, line));
            }
            class = crate::classes::the_base_class_of_a_class(&name).map(|base| base.to_string());
        }
        None
    }

    /// Whether the enumerator is something that can be called.
    ///
    /// Measured on the binary of v2.0.19: the enumerator of
    /// v2 is a function, an enumerator of the runtime, or an object with a
    /// `Call` method. A list is not one, and the tree used to walk it; a
    /// value that is not an object at all is a mismatch of the type; and an
    /// object that cannot be called is not enumerable.
    pub(super) fn check_the_enumerator(&self, enumerator: &Value, line: u32) -> Result<(), RuntimeFailure> {
        match enumerator {
            // An enumerator of the runtime and a function of the script are
            // called the way they are.
            Value::Object(_) if crate::classes::enumerator::is_one(enumerator) => Ok(()),
            Value::Object(_) if self.is_a_function(enumerator) => Ok(()),
            // An object with a `Call` method is an enumerator too.
            Value::Object(_) if self.find_method_on(enumerator, "call").is_some() => Ok(()),
            // An object that cannot be called is not enumerable.
            Value::Object(_) => Err(RuntimeFailure::Error(RuntimeError {
                message: "Value not enumerable.".into(),
                line,
            })),
            // A value that is not an object at all is a mismatch of the type.
            _ => Err(RuntimeFailure::Error(RuntimeError {
                message: "Type mismatch.".into(),
                line,
            })),
        }
    }

    /// The next item of an enumeration.
    ///
    /// The enumerator of the runtime hands out the turns one by one. A
    /// function of the script is asked for the next one: it writes the
    /// values into the variables of the loop and answers one while it has
    /// something to give, and zero when it has nothing left.
    pub(super) fn the_next_item(
        &mut self,
        enumerator: &Value,
        variables: &[String],
        wanted: usize,
        line: u32,
    ) -> Result<Option<Value>, RuntimeFailure> {
        if crate::classes::enumerator::is_one(enumerator) {
            return Ok(crate::classes::enumerator::the_turn(enumerator, wanted));
        }
        // The variables of the loop are given to the enumerator by
        // reference: v2 calls it with them.
        let references: Vec<Value> = variables
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| {
                let scope = self.the_scope_of(name);
                Value::Reference(Box::new(Reference {
                    name: name.clone(),
                    scope,
                    alias: true,
                    owner: self.the_owner_of_the_static(name),
                    scope_cell: self.scope_cell_of(scope),
                    prop_ref: None,
                }))
            })
            .collect();
        let answer = if self.is_a_function(enumerator) {
            match crate::classes::func::call_the_value(enumerator, &references, self, line) {
                Some(result) => result?,
                None => return Err(self.no_method(enumerator, "Call", line)),
            }
        } else {
            self.own_method(enumerator, "call", &references, line)?
        };
        // The enumerator answers one while it has something to give, and
        // zero when it has nothing left.
        if !answer.truthy() {
            return Ok(None);
        }
        // The values are read back from the variables of the loop.
        let mut values = Vec::new();
        for reference in &references {
            let Value::Reference(reference) = reference else {
                continue;
            };
            values.push(
                self.read_reference(reference)
                    .unwrap_or(Value::Text("".into())),
            );
        }
        let item = if values.len() >= 2 {
            Value::List(values)
        } else {
            values
                .into_iter()
                .next()
                .unwrap_or(Value::Text("".into()))
        };
        Ok(Some(item))
    }

    /// The regex of a pattern, compiled once.
    ///
    /// The pattern is compiled the first time it is used, and the program
    /// of it is kept: a script that walks a text with the same pattern does
    /// not compile it again. The convention of the newline is the one of the
    /// dialect: the v1 asks the pair of the carriage return and of the line
    /// feed and the v2 the one of the engine.
    ///
    /// The failure names what the engine could not carry, the way the
    /// compilation of the pattern does.
    pub(crate) fn the_regex_of(
        &mut self,
        pattern: &str,
    ) -> Result<Rc<crate::regex::Regex>, String> {
        let legacy = self.dialect.policy().parser.legacy_commands;
        // Measured on v1.1.37.02 and v2.0.33:
        // - v1 default newline convention is CRLF (`a$` matches `a\r\n`, not `a\n`),
        //   allows `O)` / `P)` option prefixes, and validates named callouts against
        //   defined functions (passing unknown names to PCRE for Compile error 39).
        // - v2 default newline convention is ANYCRLF (`a$` matches `a\r\n`, `a\n`, `a\r`,
        //   not `a\x85`), rejects `O)` / `P)` prefixes (passing them to PCRE for
        //   Compile error 22), and validates callout callables at runtime.
        let newline = if legacy {
            crate::regex::Newline::CrLf
        } else {
            crate::regex::Newline::AnyCrLf
        };
        let callout_syntax = if legacy {
            crate::regex::CalloutSyntax::AhkV1
        } else {
            crate::regex::CalloutSyntax::AhkV2
        };
        {
            let mut cache = self.regexes.borrow_mut();
            if let Some(pos) = cache
                .iter()
                .rposition(|(cached, cached_legacy, _)| cached == pattern && *cached_legacy == legacy)
            {
                let regex = if pos + 1 == cache.len() {
                    cache[pos].2.clone()
                } else {
                    let entry = cache.remove(pos);
                    let regex = entry.2.clone();
                    cache.push(entry);
                    regex
                };
                return Ok(regex);
            }
        }
        let known = |name: &str| self.has_callout_target(name);
        let known_opt: Option<&dyn Fn(&str) -> bool> = if legacy { Some(&known) } else { None };
        let regex = Rc::new(crate::regex::Regex::new_for_dialect(
            pattern,
            newline,
            legacy,
            callout_syntax,
            known_opt,
        )?);
        let mut cache = self.regexes.borrow_mut();
        cache.push((pattern.to_string(), legacy, regex.clone()));
        // The cache keeps the last few patterns: a script that walks many
        // of them does not grow the cache without end.
        while cache.len() > Self::MAX_CACHED_REGEXES {
            cache.remove(0);
        }
        Ok(regex)
    }

    pub(crate) fn set_callout_extra(&mut self, extra: String) {
        self.callout_extra = Some(extra);
    }

    pub(super) fn take_callout_extra(&mut self) -> Option<String> {
        self.callout_extra.take()
    }

    pub(crate) fn resolve_callout_target(&self, name: &str) -> Option<Value> {
        let key = name.to_lowercase();
        if let Some(function) = self.functions.get(&key) {
            return Some(func_value(&function.name, function));
        }
        if let Some(value) = self.variables.get(&key)
            && matches!(value, Value::Object(_))
        {
            return Some(value.clone());
        }
        None
    }

    pub(crate) fn has_callout_target(&self, name: &str) -> bool {
        self.resolve_callout_target(name).is_some()
    }

    /// The scope a name lives in.
    ///
    /// The scope of a name is the one the write of it goes to: the scope of
    /// the script, the scope of a function around it that names it, or the
    /// scope of the function that runs.
    pub(super) fn the_scope_of(&self, name: &str) -> Scope {
        // The name is read without a copy of it: the scope of a name is
        // asked for in every call of a function and in every turn of a loop.
        let name = the_borrowed_key(name);
        if self.lives_in_the_script(&name) {
            return Scope::Global;
        }
        // A name that a lexical scope around the closure has is shared with
        // it, unless the current function declares it local or takes it as a
        // parameter.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02 and v2.0.33: the
        // v1 does not share them, and v2 shares only lexical closure scopes
        // (not dynamic callers on the call stack).
        let enclosing = self.the_enclosing_scope_count();
        if self.the_scopes_around_are_shared()
            && enclosing > 0
            && !self.is_declared_local(&name)
            && !self.the_frame_takes_the_name(&name)
        {
            let closed_decls = self
                .frames
                .last()
                .map(|frame| frame.closed_declarations.as_slice())
                .unwrap_or(&[]);
            for (idx, (depth, scope)) in self
                .scopes
                .iter()
                .enumerate()
                .rev()
                .skip(1)
                .take(enclosing)
                .enumerate()
            {
                if scope.borrow().contains_key(&name) {
                    return Scope::Local(depth);
                }
                if let Some(decl) = closed_decls
                    .len()
                    .checked_sub(1 + idx)
                    .and_then(|i| closed_decls.get(i))
                    && (decl.locals.contains(&*name)
                        || (!decl.assume_global && decl.implicit_locals.contains(&*name)))
                {
                    return Scope::Local(depth);
                }
            }
        }
        match self.scopes.len() {
            0 => Scope::Global,
            depth => Scope::Local(depth - 1),
        }
    }

    /// Whether a value can be walked.
    ///
    /// The enumerator of a value is its `__Enum`: a class of the script
    /// may have one, and the class types of the runtime have their own.
    pub(super) fn can_enumerate(&self, object: &Value) -> bool {
        let Value::Object(value) = object else {
            return false;
        };
        if self.find_method_on(object, "__enum").is_some() {
            return true;
        }
        let class = value.borrow().class.clone();
        // An instance of the `Struct` of the AHK_H enumerates its fields,
        // behind the gate of its dialect. A module object enumerates the
        // names it declares, behind the gate of the KeySharp extensions.
        (class == "struct" && self.dialect.policy().runtime.carries_the_struct_instance)
            || (class == "module"
                && self
                    .dialect
                    .carries_the_member_of_the_extension("module", "__enum"))
            || crate::classes::carries(&class, "__enum")
    }

    /// The variables of a turn of a `for` loop.
    ///
    /// With one variable the enumerator gives the value, with two it
    /// gives the key and the value under it. A name the script left
    /// out is given to nobody.
    pub(super) fn set_loop_variables(
        &mut self,
        variables: &[String],
        item: &Value,
        line: u32,
    ) -> Result<(), RuntimeFailure> {
        if self.dialect.the_for_is_the_one_of_the_v1() {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the `for` of the v1 gives the key to the first name that is not
            // empty: the `for i in [10,20]` gives 1 and 2 to the `i`, and the
            // `for , v in [10,20]` gives them to the `v`.
            let pair = match item {
                Value::List(pair) if pair.len() == 2 => pair,
                _ => {
                    return Err(RuntimeFailure::Error(RuntimeError {
                        message: "the enumeration did not give a key and a value.".into(),
                        line,
                    }));
                }
            };
            let names: Vec<&String> = variables.iter().filter(|name| !name.is_empty()).collect();
            if let Some(name) = names.first() {
                self.assign(name, pair[0].clone());
            }
            if let Some(name) = names.get(1) {
                self.assign(name, pair[1].clone());
            }
            return Ok(());
        }
        match variables.len() {
            0 => Ok(()),
            1 => {
                // The enumerator gives the value alone.
                if !variables[0].is_empty() {
                    // Measured on the binary of v2.0.19: a turn
                    // that has no value of its own leaves the variable of the
                    // loop without a value: the script that reads it is told
                    // that the variable has no value.
                    if is_a_value_without_one(item) {
                        self.unset_variable(&variables[0]);
                    } else {
                        self.assign(&variables[0], item.clone());
                    }
                }
                Ok(())
            }
            _ => {
                // The enumerator gives the key and the value under it.
                let pair = match item {
                    Value::List(pair) if pair.len() >= 2 => pair,
                    _ => {
                        return Err(RuntimeFailure::Error(RuntimeError {
                            message: "the enumeration did not give a key and a value.".into(),
                            line,
                        }));
                    }
                };
                for (name, value) in variables.iter().zip(pair.iter()) {
                    if name.is_empty() {
                        continue;
                    }
                    // The key of the turn is the place of it, and it is there
                    // even when the value under it is not.
                    if is_a_value_without_one(value) {
                        self.unset_variable(name);
                    } else {
                        self.assign(name, value.clone());
                    }
                }
                Ok(())
            }
        }
    }

    /// A variable of a loop, put back the way it was.
    ///
    /// v2 restores the variables of a loop when the loop ends: a name
    /// that had no value before it has no value after it either.
    pub(super) fn restore_variable(&mut self, name: &str, value: Option<Value>) {
        match value {
            Some(value) => self.assign(name, value),
            None => self.unset_variable(name),
        }
    }

    /// Take the value of a variable away.
    ///
    /// Measured on the binary of v2.0.19: the turn of a loop
    /// that has no value of its own leaves the variable of the loop without
    /// a value, and not with the value that the turn before it gave. The
    /// name is written where `assign` writes it, and it is taken away from
    /// there.
    pub(super) fn unset_variable(&mut self, name: &str) {
        // A parameter that is an alias of a variable of the caller: the
        // variable of the caller goes without a value.
        if let Some(reference) = self.alias_of(name) {
            if let Some(prop_ref) = reference.prop_ref {
                let _ = crate::classes::propref::write_value(&prop_ref, Value::Unset, self, 0);
                return;
            }
            self.unset_reference(&Value::Reference(Box::new(reference)));
            return;
        }
        let name = the_key_of(name);
        self.unset_variable_names.insert(name.clone());
        // A static variable belongs to the function that declares it.
        if self.is_declared_static(&name) {
            // One that the `Alias` of the AHK_H made an alias keeps being
            // one: the variable it names goes without the value.
            if self.an_alias_was_made
                && let Some(reference) = self.the_alias_of_the_static(&name)
            {
                self.unset_reference(&Value::Reference(Box::new(reference)));
                return;
            }
            let old = self.the_statics_of_the_frame().remove(name.as_str());
            if let Some(old) = old {
                self.maybe_destroy_value(old);
            }
            return;
        }
        // A name that the script has is a global one.
        if self.lives_in_the_script(&name) {
            self.remove_the_global(&name);
            return;
        }
        // A name that a lexical scope around the closure has is shared with it.
        let enclosing = self.the_enclosing_scope_count();
        if self.the_scopes_around_are_shared()
            && enclosing > 0
            && !self.is_declared_local(&name)
            && !self.the_frame_takes_the_name(&name)
        {
            for scope in self.scopes.iter().rev().skip(1).take(enclosing) {
                if scope.borrow().contains_key(&name) {
                    let old = scope.borrow_mut().remove(name.as_str());
                    if let Some(old) = old {
                        self.maybe_destroy_value(old);
                    }
                    return;
                }
            }
        }
        match self.scopes.last() {
            Some(scope) => {
                let old = scope.borrow_mut().remove(name.as_str());
                if let Some(old) = old {
                    self.maybe_destroy_value(old);
                }
            }
            None => {
                self.remove_the_global(&name);
            }
        }
    }

    /// Take the value of a variable of the script away.
    ///
    /// A variable that the `Alias` of the AHK_H made an alias keeps being one:
    /// the variable it names goes without the value, the way the variable of
    /// the caller does when a parameter that is an alias is taken away.
    pub(super) fn remove_the_global(&mut self, name: &str) {
        if self.an_alias_was_made
            && let Some(Value::Reference(reference)) = self.variables.get(name)
            && !reference.name.is_empty()
            && reference.alias
        {
            let reference = reference.clone();
            self.unset_reference(&Value::Reference(reference));
            return;
        }
        if let Some(old) = self.variables.remove(name) {
            self.maybe_destroy_value(old);
        }
    }

}
