use super::*;

impl Parser {
    // -- statements ----------------------------------------------------------------

    /// The statements of a whole script.
    pub fn parse_script(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let statements = self.parse_script_body()?;
        self.finish_script_checks(statements)
    }

    pub(super) fn parse_script_body(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let mut statements = Vec::new();
        self.defined.clear();
        self.classes.clear();
        self.functions.clear();
        self.arities.clear();
        // The v1 knows the names of the functions of the script before it
        // reads the lines of it.
        self.functions_of_the_script = self.the_functions_of_the_script();
        self.calls.clear();
        self.untils_without_a_loop.clear();
        self.labels.clear();
        self.label_names.clear();
        self.hotkeys.clear();
        self.assignments.clear();
        self.assignments.push(Vec::new());
        self.nested_functions.clear();
        self.nested_functions.push(BTreeMap::new());
        self.catch_classes.clear();
        self.catch_classes.push(Vec::new());
        self.skip_newlines();
        // Measured on the binary of the v2.0.33: the refusal of an
        // expression does not stop the load of the script: the load goes
        // on, and the refusal of the load is the one that is reported.
        let mut the_refusal_of_an_expression: Option<SyntaxError> = None;
        while self.peek().kind != TokenKind::Eof {
            let state = self.the_state_between_the_statements();
            let start_of_the_statement = self.position;
            match self.parse_statement() {
                Ok(statement) => {
                    statements.extend(statement);
                    // Measured on the binary of v2.0.33: the refusal of the
                    // mark of an operand of an operator is a refusal of an
                    // expression: it is remembered the way the others are, and
                    // it comes before the refusal of the arity of a call.
                    if let Some(refusal) = self.the_refusal_of_the_mark_of_an_operand.take()
                        && the_refusal_of_an_expression.is_none()
                    {
                        the_refusal_of_an_expression = Some(refusal);
                    }
                }
                Err(error) => {
                    // The v1 reports an earlier call of a name that is not a
                    // function before a later missing bracket, but a later
                    // line that holds no action is reported at once.
                    if error.message.starts_with("Missing \"")
                        && let Some(call) = self.the_nonexistent_call_of_the_v1() {
                            return Err(call);
                        }
                    // Measured on the binary of v1.1.37.02: a line that holds
                    // no action is reported even when a line before it has a
                    // bracket that is not closed, so the refusal of the bracket
                    // waits for the lines that come after it.
                    let the_bracket_waits_for_the_lines = self
                        .dialect
                        .the_refusal_of_a_bracket_that_is_not_closed_waits_for_the_lines_that_come()
                        && the_refusal_is_of_a_bracket_that_is_not_closed(&error.message);
                    if !the_bracket_waits_for_the_lines
                        && (!self.dialect.the_load_is_a_phase_of_its_own()
                            || the_refusal_is_of_the_load(&error.message))
                    {
                        // Measured on the binary of v1.1.37.02: the v1 reports
                        // the first refusal by the order of the lines, and a
                        // duplicate label of a line that comes before the
                        // line of the refusal is the one that is reported --
                        // the `lbl:` / `lbl:` / `)` is the label of the line
                        // 2, and not the `)` of the line 3.
                        if !self.dialect.the_load_is_a_phase_of_its_own()
                            && let Err(refusal) = self.check_the_labels(&statements)
                            && refusal.line < error.line
                        {
                            return Err(refusal);
                        }
                        return Err(error);
                    }
                    // The refusal of an expression is remembered, and the
                    // statement is skipped: the load of the script goes on
                    // with the state that it had, and the refusal of the
                    // load is the one that is reported.
                    if the_refusal_of_an_expression.is_none() {
                        the_refusal_of_an_expression = Some(error);
                    }
                    self.the_state_between_the_statements_is_restored(&state);
                    let end = self.the_end_of_the_statement(start_of_the_statement);
                    self.position = end;
                    // Measured on the binary of the v2.0.33 on 2026-11-27:
                    // the text that is not closed is refused when the lines
                    // of the script are read, and the refusal of the load is
                    // the one that is reported: the `x := a`b"c` is refused
                    // with the refusal of the quote that is not closed and
                    // the line of the script, and not with the complaint of
                    // the backtick, which is a refusal of an expression.
                    if let Some(refusal) =
                        self.the_refusal_of_the_text_that_is_not_closed(start_of_the_statement, end)
                    {
                        return Err(refusal);
                    }
                }
            }
            self.skip_newlines();
        }
        // Measured on the binary of AutoHotkey v1.1.37.02
        // (`v1.1.37.02:source/script.cpp` lines 7631-7663): a non-hotkey label
        // without an intervening executable statement may not point to a
        // function definition.
        if self.dialect.is_the_v1() {
            Self::check_v1_labels_before_functions(&statements)?;
        }
        // The body of a hotkey of the v1 is the code that comes after it, and
        // the code of the next hotkey is part of it.
        // The body of a hotkey of the v1 is the code that comes after the
        // line, and the one of the v2 is the statement or the block that the
        // definition already carries: the rest of the script is not its body.
        let statements = if self.dialect.policy().parser.the_hotkeys_are_labels {
            the_bodies_of_the_hotkeys(statements)
        } else {
            statements
        };
        // The labels of the script are the scope of the script, and a label
        // that is written twice in it is refused.
        self.check_the_labels(&statements)?;
        // The base of a class is a class, and the one that is not there is
        // refused.
        self.check_the_bases()?;
        // The assignments of the top level live in the scope of the script,
        // and the class that one of them names may be declared further down.
        let assignments = core::mem::take(self.assignments.first_mut().expect("the top level"));
        self.check_the_assignments(assignments)?;
        let catch_refs = core::mem::take(self.catch_classes.first_mut().expect("the top level"));
        self.check_top_catch_classes(catch_refs)?;
        // Measured on the binary of the v2.0.33: the refusal of the load is
        // the one that is reported, and the refusal of an expression comes
        // after the ones of the load and before the ones of the arity of a
        // call -- the first refusal of the expression is the one that is
        // reported.
        if let Some(error) = the_refusal_of_an_expression {
            return Err(error);
        }
        // The v1 refuses the call of a function at the load, and the arity of
        // a function of the script is known only now.
        // The calls of the v1 whose parenthesis that closes them is not there
        // are refused with the others.
        self.the_calls_of_the_v1_are_checked()?;
        Ok(statements)
    }

    pub(super) fn finish_script_checks(&mut self, statements: Vec<Node>) -> Result<Vec<Node>, SyntaxError> {
        // Measured on the binary of v1.1.37.02: the `else` that
        // has no `if` before it is refused after the calls of the script are
        // checked -- the `else FileAppend, hello, *` of a script whose next
        // line calls a name that is no function is refused with that call --
        // and before the label that a command names is.
        if let Some((line, column)) = self.the_else_without_an_if {
            return Err(SyntaxError {
                message: "ELSE with no matching IF".to_string(),
                line,
                column,
            });
        }
        // The v2 checks the arity of a call to a function that it resolves
        // at the load too, and names the function.
        self.the_calls_of_the_v2_are_checked()?;
        // The label that a command of the v1 names is refused at the load too,
        // and the names of the labels of the script are known only now.
        self.the_labels_of_the_script_are_checked(&statements)?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `until` of the v1 that no loop takes is refused at the load, and the
        // error of a line that comes later is the one that is reported: the
        // refusal waits for the end of the parse.
        self.the_untils_without_a_loop_are_checked()?;
        // Measured on the binary of v1.1.37.02: the refusal of a brace that
        // closes nothing waits for the rest of the load, and it is the one
        // that is reported when nothing else refuses the script.
        if let Some(refusal) = self.the_stray_brace.take() {
            return Err(refusal);
        }
        // Measured on the binary of v1.1.37.02: the refusal of the dot that
        // joins two values and that has no operand after it waits for the rest
        // of the load as well, and it is the one that is reported when nothing
        // else refuses the script.
        if let Some(refusal) = self.the_dot_without_an_operand.take() {
            return Err(refusal);
        }
        Ok(statements)
    }

    /// The refusal of the text that is not closed in the statement.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-27: the text that is
    /// not closed is refused when the lines of the script are read, and the
    /// refusal of the load is the one that is reported: the `x := a`b"c` is
    /// refused with the refusal of the quote that is not closed and the line
    /// of the script, and not with the complaint of the backtick, which is a
    /// refusal of an expression.
    ///
    /// The text that the refusal names is the line of the script, and the
    /// quote that it names is the one that opened the text.
    pub(super) fn the_refusal_of_the_text_that_is_not_closed(
        &self,
        from: usize,
        to: usize,
    ) -> Option<SyntaxError> {
        let token = self
            .tokens
            .get(from..to)?
            .iter()
            .find(|token| token.kind == TokenKind::UnclosedText)?;
        let quote = token.quote.unwrap_or('"');
        Some(SyntaxError {
            message: format!("Missing \"{quote}\"\n     Specifically: {}", token.value),
            line: token.line,
            column: token.column,
        })
    }

    /// The `until` of the v1 that no loop takes is refused at the load.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `until` of the v1 is the condition of the loop whose body is the
    /// statement before it, and the one that no loop takes is refused with
    /// "UNTIL with no matching LOOP". The refusal is made when the load is
    /// over: the error of a line that comes later is the one that is
    /// reported.
    pub(super) fn the_untils_without_a_loop_are_checked(&self) -> Result<(), SyntaxError> {
        let Some((message, line, column)) = self.untils_without_a_loop.first() else {
            return Ok(());
        };
        Err(SyntaxError {
            message: message.clone(),
            line: *line,
            column: *column,
        })
    }

    /// The calls of the v1 are checked at the end of the parse.
    ///
    /// Measured on the binary of v1.1.37.02: the name that is
    /// not a function is refused with "Call to nonexistent function." and it
    /// names the call as it was written -- the spaces of the script are in
    /// it -- and the number of the arguments that is wrong is refused with
    /// "Too few parameters passed to function." or with "Too many parameters
    /// passed to function.", and it names it too.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// argument that is not there is refused with "Blank parameter", and the
    /// name that is not a function is refused before it.
    ///
    /// A command of the v1 is not a function: `FileAppend("hello", "*")` is
    /// a call to a name that does not exist. The calls are checked in the
    /// order of the script.
    pub(super) fn the_calls_of_the_v1_are_checked(&mut self) -> Result<(), SyntaxError> {
        if self.collect_missing {
            // The names that are not a function of the dialect and not a
            // function of the script: the runner looks for their libraries.
            for call in &self.calls {
                let wanted = &call.name;
                let is_builtin = self
                    .the_builtins_of_the_name(wanted)
                    .iter()
                    .any(|builtin| {
                        builtin.kind == crate::builtins::BuiltinKind::Function
                            || crate::builtins::is_both(builtin.name)
                    })
                    || self.dialect.the_builtin_of_the_extension(wanted).is_some();
                if !is_builtin
                    && !self.arities.contains_key(wanted)
                    && !self.functions_of_the_script.contains(wanted)
                    && !self
                        .missing_calls
                        .iter()
                        .any(|held| held.eq_ignore_ascii_case(wanted))
                    // A function of the `WinApi` of the AHK_H is no
                    // function of a library: the runtime writes it at the
                    // first call.
                    && !(self.dialect.policy().runtime.carries_the_native_calls
                        && crate::h::winapi::the_row_of(wanted).is_some())
                {
                    // The name as the script wrote it: the runner looks for
                    // the file of a library, and a file system that tells
                    // the case apart does not find `theanswer.ahk`.
                    self.missing_calls.push(call.written.clone());
                }
            }
            return Ok(());
        }
        if !self.dialect.refuses_the_call_of_a_function_at_the_load() {
            return Ok(());
        }
        for call in &self.calls {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the parenthesis that closes the call of a name that is a
            // function is needed, and the failure of it comes before the
            // complaint of the number of the arguments.
            if let Some(failure) = &call.missing
                && self.arities.contains_key(&call.name) {
                    return Err(failure.clone());
                }
            // A method is not a function of the script: the number of its
            // arguments is not checked here, and the list of the arguments
            // that ends with a blank is refused all the same.
            if !call.the_arity_is_checked {
                if call
                    .blanks
                    .last()
                    .is_some_and(|(start, size)| start + size == call.count)
                {
                    return Err(self.the_error_of_the_arity_of_the_call(call, "Blank parameter"));
                }
                continue;
            }
            let wanted = &call.name;
            // The function of the script: user-defined functions shadow built-ins
            // of the same name in AHK v1 (`func()` calling `func() { ... }`).
            if let Some((required, most)) = self.arities.get(wanted) {
                if let Some(complaint) = the_complaint_of_the_arguments(call, *required, *most) {
                    return Err(self.the_error_of_the_arity_of_the_call(call, complaint));
                }
                continue;
            }
            // The function of the dialect: the arity is in the table.
            let function = self
                .the_builtins_of_the_name(wanted)
                .iter()
                .find(|builtin| {
                    builtin.kind == crate::builtins::BuiltinKind::Function
                        || crate::builtins::is_both(builtin.name)
                })
                .copied()
                .or_else(|| {
                    self.dialect
                        .the_builtin_of_the_extension(wanted)
                        .filter(|builtin| {
                            builtin.kind == crate::builtins::BuiltinKind::Function
                                || crate::builtins::is_both(builtin.name)
                        })
                });
            if let Some(function) = function {
                // The table says 255 when the built-in takes any number of
                // them, and a dialect that gives a name a longer form says
                // so.
                let table_max = self
                    .dialect
                    .the_maximum_of_a_builtin(function.name, function.max);
                let most = if table_max < 255 {
                    table_max as usize
                } else {
                    usize::MAX
                };
                if let Some(complaint) =
                    the_complaint_of_the_arguments(call, function.min as usize, most)
                {
                    return Err(self.the_error_of_the_arity_of_the_call(call, complaint));
                }
                continue;
            }
            // A function of the `WinApi` of the AHK_H is no function of
            // the dialect and no function of the script: the runtime
            // writes the function at the first call, and the number of the
            // arguments is checked there -- every parameter is optional.
            if self.dialect.policy().runtime.carries_the_native_calls
                && crate::h::winapi::the_row_of(wanted).is_some()
            {
                if let Some(failure) = &call.missing {
                    return Err(failure.clone());
                }
                continue;
            }
            if call.name.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            // The name that is not a function of the dialect and not a
            // function of the script.
            //
            // Measured on the binary of the v1-H: the page of the `DynaCall`
            // writes `TrueSleep := DynaCall("kernel32\Sleep","ui",100)` and
            // then `TrueSleep(1000)`, and the binary refuses that call at the
            // load with "Call to nonexistent function." -- the v1 checks the
            // name of a call when the script loads, and a name that is no
            // function and is in no library is refused there
            // (`source/script.cpp:11565-11582`). The v2-H calls the value that
            // the name holds.
            return Err(SyntaxError {
                message: format!(
                    "Call to nonexistent function.\n     Specifically: {}",
                    self.call_error_source(call)
                ),
                line: call.line,
                column: call.column,
            });
        }
        Ok(())
    }

    /// The calls of the v2 whose number of arguments is wrong are refused at
    /// the load.
    ///
    /// Measured on the binary of v2.0.19: the call to a function that the
    /// script resolves -- a built-in or a function of the script -- has its
    /// arity checked when the script loads, and the refusal names the
    /// function. A call to a name that is not a function is a variable whose
    /// value is called, and it is checked at the run.
    pub(super) fn the_calls_of_the_v2_are_checked(&self) -> Result<(), SyntaxError> {
        if !self.dialect.policy().parser.the_arity_of_the_call_is_checked_at_the_load {
            return Ok(());
        }
        let nested_index: NestedArityMap<'_> =
            if self.arities_of_the_nested.is_empty() {
                BTreeMap::new()
            } else {
                let mut map: NestedArityMap<'_> = BTreeMap::new();
                for (declared, scope, arity) in &self.arities_of_the_nested {
                    map.entry(declared.as_str())
                        .or_default()
                        .push((scope.as_slice(), arity));
                }
                map
            };
        for call in &self.calls {
            if !call.the_arity_is_checked {
                continue;
            }
            let wanted = &call.name;
            // `Screenshot` is an engine dialect extension, not a standard v2
            // built-in, so external scripts that call a user-defined
            // `Screenshot()` from another file must not fail arity checking.
            if wanted == "screenshot" {
                continue;
            }
            // `MCodeH` of the AHK_H is resolved by the fork from its library
            // (`*LIB\MCODEH.AHK`), and the fork checks a function of a
            // library at the call and not at the load: measured on the
            // binary of the v2-H, the call with the definition that is
            // missing throws at the creation and a `try` catches it. The
            // number of the arguments is left to the creation, which refuses
            // it with the shape of the fork.
            if self.dialect.policy().runtime.carries_the_native_calls && wanted == "mcodeh" {
                continue;
            }
            if !nested_index.is_empty()
                && let Some((arity, depth)) =
                    Self::the_nested_arity_of_the_script(&nested_index, wanted, &call.scope)
            {
                if self.the_name_is_shadowed_by_a_local_deeper_than(wanted, &call.scope, depth) {
                    continue;
                }
                if call.count < *arity.0 {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too few parameters passed to function.",
                        &self.call_error_source(call),
                    ));
                }
                if call.count > *arity.1 {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too many parameters passed to function.",
                        &self.call_error_source(call),
                    ));
                }
                if !self.dialect.policy().parser.a_required_parameter_may_follow_an_optional_one
                    && call.blanks.iter().any(|(start, _)| *start < *arity.0)
                {
                    return Err(SyntaxError {
                        message: "Missing a required parameter.".to_string(),
                        line: call.line,
                        column: call.column,
                    });
                }
                continue;
            }
            if self.the_name_is_shadowed_by_a_local(wanted, &call.scope) {
                continue;
            }
            // The function of the script: the arity is the one of its
            // parameters, known now that the whole script is read.
            //
            // Measured on the binary of the v2.0.33: the function that the
            // script declares hides the function of the machine of the same
            // name: the `Log(m, l := "INFO") { }` of the script and the
            // `Log("a", "INFO")` of it are one call with two parameters, and
            // the tree refused it with "Too many parameters passed to
            // function." because the call went to the builtin.
            if let Some((required, most)) =
                self.the_arity_of_the_script_in_module(wanted, &call.module)
            {
                if call.count < *required {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too few parameters passed to function.",
                        &self.call_error_source(call),
                    ));
                }
                if call.count > *most {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too many parameters passed to function.",
                        &self.call_error_source(call),
                    ));
                }
                // The v2.1 allows a required parameter to the right of an
                // optional one, so a blank before the count of the required
                // parameters may be the optional one. The run checks each
                // parameter by its own name and arity.
                if !self.dialect.policy().parser.a_required_parameter_may_follow_an_optional_one
                    && call.blanks.iter().any(|(start, _)| *start < *required)
                {
                    return Err(SyntaxError {
                        message: "Missing a required parameter.".to_string(),
                        line: call.line,
                        column: call.column,
                    });
                }
                continue;
            }
            let function = self
                .the_builtins_of_the_name(wanted)
                .iter()
                .find(|builtin| {
                    builtin.kind == crate::builtins::BuiltinKind::Function
                        || builtin.kind == crate::builtins::BuiltinKind::Command
                        || crate::builtins::is_both(builtin.name)
                })
                .copied();
            if let Some(function) = function {
                let table_max = self
                    .dialect
                    .the_maximum_of_a_builtin(function.name, function.max);
                let most = if table_max < 255 {
                    table_max as usize
                } else {
                    usize::MAX
                };
                // The `Edit` of the v2 takes no parameter and the one of
                // the v2.1 takes an optional file name. The index of the
                // parser reads the row of the v2, so the load check lets
                // the one argument through behind the gate.
                let v21_edit = wanted == "edit" && self.dialect.policy().parser.the_struct_keyword_is_known;
                if call.count < function.min as usize
                    && !(wanted == "type"
                        && self.dialect.policy().runtime.a_type_may_be_called_without_a_parameter)
                {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too few parameters passed to function.",
                        function.name,
                    ));
                }
                if call.count > most && !(v21_edit && call.count <= 1) {
                    return Err(self.the_error_of_the_arity_of_the_v2_call(
                        call,
                        "Too many parameters passed to function.",
                        function.name,
                    ));
                }
                let allow_optional_leading = self
                    .dialect
                    .policy()
                    .parser
                    .a_required_parameter_may_follow_an_optional_one
                    && matches!(wanted.as_str(), "imagesearch" | "pixelsearch" | "menuselect");
                if call.blanks.iter().any(|(start, _)| {
                    *start < function.min as usize && !(allow_optional_leading && *start < 2)
                }) {
                    return Err(SyntaxError {
                        message: "Missing a required parameter.".to_string(),
                        line: call.line,
                        column: call.column,
                    });
                }
                continue;
            }
        }
        Ok(())
    }

    /// The arity of the function of the script that a call may see.
    ///
    /// Measured on the binary of the v2.0.33: a function that is written
    /// inside another one is a name of the scope of the function that has it,
    /// and the call of it sees it only from there: the function of the top
    /// level is seen from everywhere, and the one that is written inside a
    /// function is seen from that function and from the ones that are inside
    /// it.
    ///
    /// The innermost function of the script that the call may see is the one
    /// that counts.
    pub(super) fn the_nested_arity_of_the_script<'a>(
        nested_index: &'a NestedArityMap<'a>,
        name: &str,
        scope_of_the_call: &[String],
    ) -> Option<NestedArityMatch<'a>> {
        let candidates = nested_index.get(name)?;
        let mut found: Option<&(usize, usize)> = None;
        let mut depth = 0usize;
        for (scope, arity) in candidates {
            if !the_scope_may_see(scope, scope_of_the_call) {
                continue;
            }
            if found.is_none() || scope.len() > depth {
                found = Some(arity);
                depth = scope.len();
            }
        }
        found.map(|(a, b)| ((a, b), depth))
    }

    pub(super) fn the_name_is_shadowed_by_a_local(&self, name: &str, scope_of_the_call: &[String]) -> bool {
        self.the_name_is_shadowed_by_a_local_deeper_than(name, scope_of_the_call, 0)
    }

    pub(super) fn the_name_is_shadowed_by_a_local_deeper_than(
        &self,
        name: &str,
        scope_of_the_call: &[String],
        min_depth: usize,
    ) -> bool {
        for len in (min_depth + 1..=scope_of_the_call.len()).rev() {
            if self
                .scope_locals
                .get(&scope_of_the_call[..len])
                .is_some_and(|locals| locals.contains(name))
            {
                return true;
            }
        }
        false
    }

    pub(super) fn record_scope_locals(
        &mut self,
        scope: Vec<String>,
        parameters: &[Parameter],
        declarations: &Declarations,
        assignments: &[Assignment],
    ) {
        if scope.is_empty() {
            return;
        }
        let entry = self.scope_locals.entry(scope).or_default();
        for p in parameters {
            entry.insert(p.name.to_lowercase());
        }
        for name in &declarations.locals {
            entry.insert(name.clone());
        }
        for name in &declarations.statics {
            entry.insert(name.clone());
        }
        for name in &declarations.implicit_locals {
            entry.insert(name.clone());
        }
        if !declarations.assume_global {
            for a in assignments {
                let key = a.name.to_lowercase();
                if !declarations.globals.contains(&key) {
                    entry.insert(key);
                }
            }
        }
    }

    pub(super) fn the_arity_of_the_script_in_module(
        &self,
        name: &str,
        module: &str,
    ) -> Option<&(usize, usize)> {
        if module != "__main"
            && let Some(arity) = self
                .module_arities
                .get(&(module.to_string(), name.to_string()))
        {
            return Some(arity);
        }
        self.arities.get(name)
    }



    /// The refusal of the arity of a call of the v2: it names the function.
    pub(super) fn the_error_of_the_arity_of_the_v2_call(
        &self,
        call: &TheCallOfTheScript,
        message: &str,
        name: &str,
    ) -> SyntaxError {
        SyntaxError {
            message: format!("{message}\n     Specifically: {name}"),
            line: call.line,
            column: call.column,
        }
    }

    /// The first call of a name that is not a function, among the calls read
    /// so far. The v1 reports it before a later missing bracket.
    pub(super) fn the_nonexistent_call_of_the_v1(&self) -> Option<SyntaxError> {
        if !self.dialect.refuses_the_call_of_a_function_at_the_load() {
            return None;
        }
        for call in &self.calls {
            if !call.the_arity_is_checked {
                continue;
            }
            let wanted = call.name.to_lowercase();
            let is_a_function = self
                .the_builtins_of_the_name(&wanted)
                .iter()
                .any(|builtin| {
                    builtin.kind == crate::builtins::BuiltinKind::Function
                        || crate::builtins::is_both(builtin.name)
                })
                || self
                    .dialect
                    .the_builtin_of_the_extension(&wanted)
                    .is_some_and(|builtin| {
                        builtin.kind == crate::builtins::BuiltinKind::Function
                            || crate::builtins::is_both(builtin.name)
                    })
                || self.functions_of_the_script.contains(&wanted);
            if !is_a_function {
                return Some(SyntaxError {
                    message: format!(
                        "Call to nonexistent function.\n     Specifically: {}",
                        self.call_error_source(call)
                    ),
                    line: call.line,
                    column: call.column,
                });
            }
        }
        None
    }

    /// The refusal of the number of the arguments of a call of the v1.
    pub(super) fn the_error_of_the_arity_of_the_call(
        &self,
        call: &TheCallOfTheScript,
        message: &str,
    ) -> SyntaxError {
        SyntaxError {
            message: format!(
                "{message}\n     Specifically: {}",
                self.call_error_source(call)
            ),
            line: call.line,
            column: call.column,
        }
    }

    /// Returns the formatted call source string for error reporting, computing
    /// v1 continuation text lazily only when needed.
    pub(super) fn call_error_source(&self, call: &TheCallOfTheScript) -> String {
        if let Some((at, the_call_is_the_statement)) = call.v1_location {
            return self.v1_call_error_source(
                at,
                call.line,
                call.column,
                the_call_is_the_statement,
            );
        }
        call.source.clone()
    }

    pub(super) fn v1_call_error_source(
        &self,
        at: usize,
        line: u32,
        column: u32,
        the_call_is_the_statement: bool,
    ) -> String {
        // Measured on the binary of AutoHotkey v1.1.37.02: the text that the
        // refusal of a call names is the statement, and the lines that
        // continue it are a part of it -- the `foo(1)` and the `, something`
        // of the next line are the `foo(1), something`, and the `f(1,` and
        // the `, 2)` are the `f(1,, 2)`. The comment of the line is not a
        // part of it: the `foo(1) ; comment` is the `foo(1)`.
        let mut source = self.the_text_of_the_line_and_of_the_lines_that_continue_it(line, column);
        // Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
        // name of the call is the name that the escape made, and the rest of
        // the text is the text of the script: the `if (1) a`b(1)` is refused
        // with "Call to nonexistent function.\n     Specifically: a<backspace>(1)".
        if let Some(token) = self.tokens.get(at)
            && token.kind == TokenKind::Name
            && let Some(open) = source.find('(')
        {
            source = format!("{}{}", token.value, &source[open..]);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // brace that opens a block is not a part of the text that the refusal
        // names: the `zzz(1) {` is refused with "Call to nonexistent function.
        // Specifically: zzz(1)". The brace of an expression is a part of the
        // text: the `x := abc(c) {` is refused with "Call to nonexistent
        // function.\n     Specifically: abc(c) {".
        // Measured on the binary of v1.1.37.02: the comma that the v1 escapes
        // in the lines of a continuation section is not in the text that the
        // refusal names -- the `MyFunction("` and a section whose lines are
        // `echo one,` and `echo two` are named
        // `MyFunction("echo one,\necho two")`.
        if self.dialect.the_section_is_appended_without_a_space() {
            source = source.replace("`,", ",");
        }
        if the_call_is_the_statement && source.ends_with('{') {
            source.truncate(source.len() - 1);
            source = source.trim_end().to_string();
        }
        source
    }

    /// The labels that the script names are checked at the end of the parse.
    ///
    /// Measured on the binary of v1.1.37.02: the label that a
    /// command names and that is not there is refused when the script loads,
    /// and the complaint of the v1 is "Target label does not exist." -- it
    /// names no text. The refusal comes after the others: the label that is
    /// written twice and the call of a name that is not a function are
    /// refused before it.
    ///
    /// The text that is empty names no label, and the percent sign is the
    /// substitution of the v1: the label that comes out of it is not checked
    /// at the load. The name of the label does not know its case, and the
    /// label may be written anywhere in the script.
    ///
    /// The goto of the v1 is checked here as well, and the complaint of it is
    /// the one of the v1: "Target label does not exist." with the label after
    /// it, and the two complaints of the jump that may not be made. The
    /// refusal that comes first in the script is the one that the v1 says.
    pub(super) fn the_labels_of_the_script_are_checked(&self, body: &[Node]) -> Result<(), SyntaxError> {
        let mut failures: Vec<SyntaxError> = Vec::new();
        for label in &self.labels {
            let text = label.text.trim();
            if text.is_empty() || text.contains('%') {
                continue;
            }
            let name = text.to_lowercase();
            if self.label_names.contains(&name) {
                continue;
            }
            // In v1, a defined hotkey name (`Hotkey, !s, !s, off`) is also a
            // valid label/hotkey target for the Hotkey command.
            if label.function && self.hotkeys.iter().any(|hotkey| {
                hotkey.name.spelling.eq_ignore_ascii_case(text)
                    || hotkey.name.identity.eq_ignore_ascii_case(&name)
            }) {
                continue;
            }
            // The action of a hotkey and the body of a timer may be a
            // function of the script, and the name of the function is
            // accepted there. The function with arguments is not: the
            // `Hotkey, ^!a, MyFunc(1)` is refused.
            if label.function && !text.contains('(') && self.functions.contains_key(&name) {
                continue;
            }
            failures.push(SyntaxError {
                message: "Target label does not exist.".to_string(),
                line: label.line,
                column: 1,
            });
            // The first one of the commands is the first one of the script.
            break;
        }
        // The goto of the v1 is refused at the end of the load, and the v2
        // refuses it with the labels of the script.
        if !self.dialect.the_goto_is_refused_with_the_labels() {
            failures.extend(self.the_gotos_of_the_v1_are_checked(body));
        }
        // The hotkey of the v1 that is declared twice is refused at the load
        // too, and the complaint of the v1 names the hotkey.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `$` and the `~` do not make the hotkey another one, and the hotkey
        // that is written twice is refused with "Duplicate hotkey." and the
        // name of it, as the script spelled it.
        let mut names: BTreeSet<(String, String)> = BTreeSet::new();
        for hotkey in &self.hotkeys {
            if !names.insert((hotkey.name.identity.clone(), hotkey.condition.clone())) {
                failures.push(SyntaxError {
                    message: format!(
                        "Duplicate hotkey.\n     Specifically: {}",
                        hotkey.name.spelling
                    ),
                    line: hotkey.line,
                    column: 1,
                });
            }
        }
        // The refusal that comes first in the script is the one that the v1
        // says.
        failures.sort_by_key(|failure| failure.line);
        match failures.into_iter().next() {
            Some(failure) => Err(failure),
            None => Ok(()),
        }
    }

    /// The refusals of the gotos of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the label that
    /// the goto names and that is not there is refused when the script loads,
    /// and the complaint of the v1 is "Target label does not exist." with the
    /// label after it. The jump that may not be made is refused too: the
    /// label of a block that does not enclose the jump is "A Goto/Gosub must
    /// not jump into a block that doesn't enclose it.", and the jump that
    /// leaves a function is "Cannot jump from inside a function to outside.".
    ///
    /// The chain of the blocks tells the block of the label and the block of
    /// the jump: the jump may not enter a block that does not enclose it, and
    /// the jump of a function may not leave the function.
    pub(super) fn the_gotos_of_the_v1_are_checked(&self, body: &[Node]) -> Vec<SyntaxError> {
        let mut failures = Vec::new();
        let names = the_names_of_the_script(body);
        for (name, line, chain) in &names.gotos {
            // The percent sign is the substitution of the v1, and the label
            // that comes out of it is not checked at the load.
            if name.contains('%') {
                continue;
            }
            let Some(refusal) = crate::v1::the_refusal_of_a_goto(name, chain, &names.labels) else {
                continue;
            };
            failures.push(SyntaxError {
                message: refusal,
                line: *line,
                column: 1,
            });
        }
        // Measured on the binary of v1.1.37.02: the label that a `gosub` names
        // and that is not there is refused when the script loads, and the
        // label that the substitution builds is not checked at the load.
        for (name, line, chain) in &names.gosubs {
            if name.contains('%') {
                continue;
            }
            let Some(refusal) = crate::v1::the_refusal_of_a_gosub(name, chain, &names.labels)
            else {
                continue;
            };
            failures.push(SyntaxError {
                message: refusal,
                line: *line,
                column: 1,
            });
        }
        failures
    }

    /// The refusal of the classes whose base is not there.
    ///
    /// Measured on the binary of v2.0.19: the base of a
    /// class is a class of the script or a class that a script can read,
    /// and the one that is not there is named. The base may be declared
    /// after the class that extends it, so the check is at the end of the
    /// script.
    ///
    /// The rule lives here, and the v1 dialect may let the base of a class
    /// be a name that is not there.
    pub(super) fn check_the_bases(&self) -> Result<(), SyntaxError> {
        for (class, base, line, column) in &self.bases {
            // Measured on the binary of v2.1-alpha.39: a type of a struct and
            // a struct of the script are not base classes, and a `class` that
            // extends one is refused at the load with "Invalid base class.".
            // A struct of its own may name the base that it extends.
            if self.dialect.policy().parser.the_struct_keyword_is_known
                && !self.structs.contains(&class.to_lowercase())
                && (crate::structs::is_a_struct_class_name(base)
                    || self.structs.contains(&base.to_lowercase()))
            {
                return Err(SyntaxError {
                    message: "Invalid base class.".to_string(),
                    line: *line,
                    column: *column,
                });
            }
            if self.classes.contains_key(&base.to_lowercase()) {
                continue;
            }
            if (crate::classes::is_a_name_of_a_class(base)
                || base.eq_ignore_ascii_case("class"))
                && self.dialect.the_base_may_be_a_class_of_the_runtime()
            {
                continue;
            }
            // A struct of the v2.1 extends Struct or a numeric type, which
            // are struct classes the dialect carries on its own.
            if self.dialect.policy().parser.the_struct_keyword_is_known
                && (crate::structs::is_a_struct_class_name(base)
                    || base.eq_ignore_ascii_case("struct.ptr")
                    || base.eq_ignore_ascii_case("struct.array")
                    || self.imported_names.contains(&base.to_lowercase()))
            {
                continue;
            }
            return Err(SyntaxError {
                message: format!("Unknown class.\n     Specifically: {base}"),
                line: *line,
                column: *column,
            });
        }
        self.check_the_chain_of_the_bases()
    }

    /// The refusal of a chain of bases that returns to where it began.
    ///
    /// Measured on the binary of v2.0.33: `class A extends A`,
    /// and the pair or the trio that are each other's base, are refused at
    /// the load with "Invalid base class." and the name of the **last base of
    /// the chain** in the reason -- `A` for the class that is its own, `B` for
    /// the pair `A extends B` / `B extends A`, `C` for the trio. The name is
    /// the one of the class, and not the spelling of the base: `class A
    /// extends a` answers "A".
    ///
    /// Measured on the binary of v1.1.37.02: the v1 runs the
    /// same script, so the rule is the dialect's and not the language's.
    pub(super) fn check_the_chain_of_the_bases(&self) -> Result<(), SyntaxError> {
        if self.dialect.the_class_may_extend_itself() {
            return Ok(());
        }
        for (class, _base, line, column) in &self.bases {
            // The walk goes up from the class by its bases, and a name that
            // was already walked is the one that closes the chain.
            let mut seen: Vec<String> = vec![class.to_lowercase()];
            let mut current = class.clone();
            let mut closes_with = None;
            while let Some(next) = self.base_declared_for(&current) {
                if seen.contains(&next.to_lowercase()) {
                    // The base of the first step that closes is the base of
                    // the class itself; after that it is the class that was
                    // walked last, which is the one its own base answers with.
                    closes_with = Some(if current.eq_ignore_ascii_case(class) {
                        next
                    } else {
                        current.clone()
                    });
                    break;
                }
                seen.push(next.to_lowercase());
                current = next;
            }
            if let Some(found) = closes_with {
                // The reason names the class, and not the spelling of the
                // base: the class of the name is the one of the script.
                let name = self
                    .classes
                    .get(&found.to_lowercase())
                    .cloned()
                    .unwrap_or(found);
                return Err(SyntaxError {
                    message: format!("Invalid base class.\n     Specifically: {name}"),
                    line: *line,
                    column: *column,
                });
            }
        }
        Ok(())
    }

    /// The base that a class of the script declares, if it declares one.
    pub(super) fn base_declared_for(&self, class: &str) -> Option<String> {
        self.bases
            .iter()
            .find(|(name, _, _, _)| name.eq_ignore_ascii_case(class))
            .map(|(_, base, _, _)| base.clone())
    }

    /// Whether an assignment is the output variable of the statement that
    /// holds it.
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the `:=` of a
    /// statement is the output variable of it, and the name of a built-in
    /// is refused with "This Func cannot be used as an output variable.".
    /// The same `:=` inside a list or inside the arguments of a call is
    /// an expression, and the refusal of it is "This Func cannot be
    /// assigned a value.".
    ///
    /// Measured on the binary of AutoHotkey v2.0.33: the compound
    /// operator is never the output variable of a statement: the
    /// `Hotstring .= 1` is refused with "This Func cannot be assigned a
    /// value.".
    pub(super) fn the_assignment_is_the_output_variable(&self, assignment: &Assignment) -> bool {
        if assignment.op != AssignOp::Set || !assignment.the_output_variable {
            return false;
        }
        // The place of the name of the assignment.
        let Some(line_start) = self.first_token_on_line(assignment.line) else {
            return false;
        };
        let Some(offset) = self.tokens[line_start..]
            .iter()
            .take_while(|token| token.line == assignment.line)
            .position(|token| token.column == assignment.column)
        else {
            return false;
        };
        let at = line_start + offset;
        // The brackets that are open where the name is: the `:=` inside
        // the arguments of a call is an expression, and the braces of a
        // body are not brackets of an expression.
        let mut brackets = 0i32;
        for token in &self.tokens[..at] {
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.value.as_str() {
                "(" | "[" => brackets += 1,
                ")" | "]" => brackets -= 1,
                _ => {}
            }
        }
        if brackets != 0 {
            return false;
        }
        // The comma that comes after the assignment: the `x := 1, y := 2`
        // is a list, and the assignment of the first item of it is not
        // the output variable of the statement. The comma of an object
        // literal is not the comma of the statement.
        let mut brackets = 0i32;
        let mut braces = 0i32;
        for token in &self.tokens[at..] {
            if token.kind == TokenKind::Newline && brackets == 0 {
                return true;
            }
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.value.as_str() {
                "(" | "[" => brackets += 1,
                ")" | "]" => brackets -= 1,
                "{" => braces += 1,
                "}" => braces -= 1,
                "," if brackets == 0 && braces == 0 => return false,
                _ => {}
            }
        }
        true
    }

    /// The refusal of the assignments whose output variable is a class.
    ///
    /// Measured on the binary of v2.0.19: the name of a class
    /// is a name of the script, and it may not be the output variable of an
    /// assignment. The plain assignment says that the class cannot be an
    /// output variable, and the compound ones say that it cannot be
    /// assigned a value.
    ///
    /// Measured on the binary of v2.0.19: the name of a
    /// function of the machine may not be the output variable of an
    /// assignment either, and the refusal is the same with "Func" in the
    /// place of "Class".
    pub(super) fn check_the_assignments(&self, assignments: Vec<Assignment>) -> Result<(), SyntaxError> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 takes the name of a class and the name of a function of the
        // machine as the name of a variable, and it refuses no assignment of
        // the top level.
        if self
            .dialect
            .the_name_of_a_class_or_of_a_function_may_be_assigned()
        {
            return Ok(());
        }
        for assignment in assignments {
            let key = assignment.name.to_lowercase();
            // In v2.1+ (module system), built-in classes and built-in functions
            // live in the `AHK` module and may be shadowed by script/module
            // variables; only classes and functions declared in the current
            // module remain read-only.
            let module_shadowing = self.dialect.policy().parser.the_struct_keyword_is_known;
            let class_name = if module_shadowing {
                self.classes.get(&key).cloned()
            } else {
                self.the_name_of_the_class(&key)
            };
            if let Some(class) = class_name {
                let the_output_variable = self.the_assignment_is_the_output_variable(&assignment);
                let message = if the_output_variable {
                    format!(
                        "This Class cannot be used as an output variable.\n     Specifically: {class}"
                    )
                } else {
                    format!("This Class cannot be assigned a value.\n     Specifically: {class}")
                };
                return Err(SyntaxError {
                    message,
                    line: assignment.line,
                    column: assignment.column,
                });
            }
            let is_builtin = !module_shadowing
                && if core::ptr::eq(self.dialect.builtins(), crate::builtins::BUILTINS) {
                    !self.the_builtins_of_the_name(&key).is_empty()
                } else {
                    crate::builtins::find(&key).is_some()
                };
            let func_name = if is_builtin {
                Some(assignment.name.clone())
            } else {
                self.functions.get(&key).cloned()
            };
            if let Some(func_name) = func_name {
                let the_output_variable = self.the_assignment_is_the_output_variable(&assignment);
                let message = if the_output_variable {
                    format!(
                        "This Func cannot be used as an output variable.\n     Specifically: {func_name}"
                    )
                } else {
                    format!("This Func cannot be assigned a value.\n     Specifically: {func_name}")
                };
                return Err(SyntaxError {
                    message,
                    line: assignment.line,
                    column: assignment.column,
                });
            }
        }
        Ok(())
    }

    /// Check assignments in a local scope against nested functions declared
    /// directly in that scope.
    ///
    /// Measured on the binary of v2.0.33: a nested function is a read-only
    /// `Func` variable in its enclosing scope, so assigning to its name from
    /// the enclosing function or from inside any nested function (without a
    /// shadowing `local` declaration or parameter) is refused with
    /// `"This Func cannot be used as an output variable."`.
    pub(super) fn check_nested_function_assignments(
        &self,
        nested: &BTreeMap<String, String>,
        assignments: &[Assignment],
    ) -> Result<(), SyntaxError> {
        if nested.is_empty()
            || self
                .dialect
                .the_name_of_a_class_or_of_a_function_may_be_assigned()
        {
            return Ok(());
        }
        for assignment in assignments {
            let key = assignment.name.to_lowercase();
            if let Some(func_name) = nested.get(&key) {
                let message = if self.the_assignment_is_the_output_variable(assignment) {
                    format!(
                        "This Func cannot be used as an output variable.\n     Specifically: {func_name}"
                    )
                } else {
                    format!("This Func cannot be assigned a value.\n     Specifically: {func_name}")
                };
                return Err(SyntaxError {
                    message,
                    line: assignment.line,
                    column: assignment.column,
                });
            }
        }
        Ok(())
    }

    /// Resolve `catch <Class>` references collected inside a function, method,
    /// property accessor, or hotkey scope.
    ///
    /// Measured on the binary of v2.0.33 (`v2.0.33:source/script.cpp`
    /// `PreparseCatchClass` / `FindClass`): a `catch <Class>` name is resolved
    /// in the enclosing scope first, so a local variable, parameter, static
    /// variable, nested function, or non-global assignment of the same name
    /// shadows the global class and is refused with `Invalid class.`.
    pub(super) fn finish_catch_classes(
        &mut self,
        catch_refs: Vec<CatchClassRef>,
        declarations: &Declarations,
        parameters: &[Parameter],
        assignments: &[Assignment],
        nested: &BTreeMap<String, String>,
    ) -> Result<(), SyntaxError> {
        if self.dialect.is_the_v1() {
            return Ok(());
        }
        for catch_ref in catch_refs {
            let key = catch_ref
                .name
                .split('.')
                .next()
                .unwrap_or(&catch_ref.name)
                .to_lowercase();
            if declarations.globals.contains(&key) {
                if let Some(top) = self.catch_classes.first_mut() {
                    top.push(catch_ref);
                }
                continue;
            }
            let shadowed = declarations.locals.contains(&key)
                || declarations.statics.contains(&key)
                || parameters
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&key))
                || nested.contains_key(&key)
                || (!declarations.assume_global
                    && assignments
                        .iter()
                        .any(|a| a.name.eq_ignore_ascii_case(&key)));
            if shadowed {
                return Err(SyntaxError {
                    message: format!("Invalid class.\n     Specifically: {}", catch_ref.specifically),
                    line: catch_ref.line,
                    column: catch_ref.column,
                });
            }
            if declarations.assume_global {
                if let Some(top) = self.catch_classes.first_mut() {
                    top.push(catch_ref);
                }
            } else if let Some(parent) = self.catch_classes.last_mut() {
                parent.push(catch_ref);
            }
        }
        Ok(())
    }

    /// Check top-level `catch <Class>` references against all built-in and
    /// script-defined classes once every top-level `class` has been parsed.
    pub(super) fn check_top_catch_classes(&self, catch_refs: Vec<CatchClassRef>) -> Result<(), SyntaxError> {
        if self.dialect.is_the_v1() {
            return Ok(());
        }
        for catch_ref in catch_refs {
            let key = catch_ref
                .name
                .split('.')
                .next()
                .unwrap_or(&catch_ref.name)
                .to_lowercase();
            if !self.classes.contains_key(&key) && !crate::classes::is_a_name_of_a_class(&key) {
                return Err(SyntaxError {
                    message: format!("Invalid class.\n     Specifically: {}", catch_ref.specifically),
                    line: catch_ref.line,
                    column: catch_ref.column,
                });
            }
        }
        Ok(())
    }

    /// Refuse v1 labels that point directly to a function definition.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02
    /// (`v1.1.37.02:source/script.cpp` lines 7631-7663): non-hotkey labels
    /// without an intervening executable line (including across stacked
    /// hotkeys, stacked hotstrings, directives, or classes) may not point to a
    /// function definition, and are refused with
    /// `"A label must not point to a function."` naming the last such label.
    pub(super) fn check_v1_labels_before_functions(statements: &[Node]) -> Result<(), SyntaxError> {
        let mut last_label: Option<&str> = None;
        for statement in statements {
            match statement {
                Node::Label { name, .. } => {
                    last_label = Some(name.as_str());
                }
                Node::HotkeyDefinition {
                    on_the_line: false, ..
                }
                | Node::ClassDef(..)
                | Node::Directive { .. } => {}
                Node::LegacyCall {
                    name, parameters, ..
                } if name == "hotstring"
                    && parameters.first().is_some_and(|p| {
                        let crate::ast::LegacyParameter::Text(text) = p else {
                            return false;
                        };
                        let after_first = text.strip_prefix("::").or_else(|| {
                            text.strip_prefix(':')
                                .and_then(|rest| rest.split_once(':').map(|(_, rhs)| rhs))
                        });
                        after_first
                            .and_then(|s| s.split_once("::").map(|(_, rhs)| rhs))
                            .map(|rhs| {
                                let rhs = rhs.trim_start();
                                rhs.is_empty() || rhs.starts_with(';')
                            })
                            .unwrap_or(false)
                    }) => {}
                Node::FunctionDef(fd) => {
                    if let Some(label) = last_label {
                        return Err(SyntaxError {
                            message: format!(
                                "A label must not point to a function.\n     Specifically: {label}"
                            ),
                            line: fd.line,
                            column: 1,
                        });
                    }
                }
                _ => {
                    last_label = None;
                }
            }
        }
        Ok(())
    }

    /// The name of the class of that name, the way v2 spells it.
    ///
    /// The classes of the script keep the name they were written with, and
    /// the classes of the runtime have a spelling of their own.
    pub(super) fn the_name_of_the_class(&self, key: &str) -> Option<String> {
        if let Some(name) = self.classes.get(key) {
            return Some(name.clone());
        }
        if crate::classes::is_type(key) {
            return Some(crate::classes::the_spelling_of(key));
        }
        None
    }

    /// The refusal of a name that is declared twice.
    ///
    /// Measured on the binary of v2.0.19: the declaration
    /// that comes second is refused, and the message names the kind of the
    /// one that is already there.
    pub(super) fn the_name_is_declared_twice(
        &self,
        name: &str,
        is_a_class: bool,
        line: u32,
        column: u32,
    ) -> Result<(), SyntaxError> {
        let key = name.to_lowercase();
        let in_secondary_module = self.current_module != "__main";
        let has_class = if in_secondary_module {
            self.module_declarations
                .contains(&(self.current_module.clone(), true, key.clone()))
        } else {
            self.classes.contains_key(&key)
        };
        let has_func = if in_secondary_module {
            self.module_declarations
                .contains(&(self.current_module.clone(), false, key.clone()))
        } else {
            self.functions.contains_key(&key)
        };
        let message = if is_a_class {
            if has_class {
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the v1 refuses the class that is declared twice with
                // "Duplicate class definition.\n     Specifically: C", and the
                // name is the one that was written.
                if self
                    .dialect
                    .the_class_that_is_declared_twice_has_its_own_words()
                {
                    return Err(SyntaxError {
                        message: format!("Duplicate class definition.\n     Specifically: {name}"),
                        line,
                        column,
                    });
                }
                Some("This class declaration conflicts with an existing Class.")
            } else if has_func {
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the v1 takes a class and a function of the same name.
                if self.dialect.a_class_and_a_function_may_have_the_same_name() {
                    None
                } else {
                    Some("This class declaration conflicts with an existing Func.")
                }
            } else if !self.dialect.is_the_v1()
                && !self.dialect.policy().parser.the_struct_keyword_is_known
                && matches!(key.as_str(), "getmethod" | "hasbase" | "hasmethod" | "hasprop")
            {
                // Measured on the binary of v2.0.33 (and upstream
                // source/script_object.cpp, `Any.Prototype` initialization):
                // `GetMethod`, `HasBase`, `HasMethod`, and `HasProp` are
                // pre-registered in GlobalVars, so top-level declarations of
                // those four names conflict with the existing Func.
                Some("This class declaration conflicts with an existing Func.")
            } else {
                None
            }
        } else if has_class {
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // v1 takes a class and a function of the same name.
            if self.dialect.a_class_and_a_function_may_have_the_same_name() {
                None
            } else {
                Some("This function declaration conflicts with an existing Class.")
            }
        } else if has_func {
            // Measured on the binary of AutoHotkey v1.1.37.02: the
            // v1 refuses the function that is declared twice with "Duplicate
            // function definition.\n     Specifically: C()", and the name is
            // written the way the script spelled it and with the parenthesis
            // of the call.
            if self
                .dialect
                .the_function_that_is_declared_twice_has_its_own_words()
            {
                return Err(SyntaxError {
                    message: format!("Duplicate function definition.\n     Specifically: {name}()"),
                    line,
                    column,
                });
            }
            Some("This function declaration conflicts with an existing Func.")
        } else if !self.dialect.is_the_v1()
            && !self.dialect.policy().parser.the_struct_keyword_is_known
            && matches!(key.as_str(), "getmethod" | "hasbase" | "hasmethod" | "hasprop")
        {
            Some("This function declaration conflicts with an existing Func.")
        } else {
            None
        };
        let Some(message) = message else {
            return Ok(());
        };
        Err(SyntaxError {
            message: format!("{message}\n     Specifically: {name}"),
            line,
            column,
        })
    }

    /// A block: the statements between `{` and `}`.
    ///
    /// Measured on the binary of v2.0.19: the body of a
    /// block begins on the next line, and the brace that closes it is at
    /// the start of its line. The word tells the block what it is, and
    /// every construct says in its own words that the brace is not where
    /// it belongs.
    ///
    /// The body may also be one statement, and the braces may be absent:
    /// `if (1)` and then `x := 1` on the next line is an `if` with a body.
    /// The line is the line of the construct, and the messages that name
    /// it need it.
    pub(super) fn with_recursion_depth<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, SyntaxError>,
    ) -> Result<T, SyntaxError> {
        #[cfg(debug_assertions)]
        const MAX_RECURSION_DEPTH: usize = 48;
        #[cfg(not(debug_assertions))]
        const MAX_RECURSION_DEPTH: usize = 256;
        if self.recursion_depth >= MAX_RECURSION_DEPTH {
            return Err(self.error("Expression too deeply nested.".to_string()));
        }
        self.recursion_depth += 1;
        let result = f(self);
        self.recursion_depth -= 1;
        result
    }

    pub(super) fn parse_block(&mut self, kind: &str, line: u32) -> Result<Vec<Node>, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_block_inner(kind, line))
    }

    pub(super) fn parse_block_inner(&mut self, kind: &str, line: u32) -> Result<Vec<Node>, SyntaxError> {
        // Measured on the binary of v2.0.19: the hash and the
        // semicolon that are not a directive and not a comment are illegal
        // characters in an expression, and the text of the expression is
        // named. The v2 looks at them before it says that the body of the
        // block is not where it belongs.
        if self.at_op(&["#", ";"]) {
            return Err(self.the_error_of_the_illegal_character(self.position, true));
        }
        // Measured on the binary of the v2.0.33 on 2026-11-27: the backtick
        // that is not in the name of a hotkey is an illegal character in an
        // expression, and the condition of an `if` that carries it is refused
        // with it: the `if a`b` is refused with "Illegal character in
        // expression.\n     Specifically: <backspace>" and the character that
        // the backtick carries.
        //
        // The v1 has the backtick as the escape of the name, and the escape
        // that it carries is not an illegal character there.
        if !self.dialect.the_escape_may_be_in_a_name() && self.at_op(&["`"]) {
            return Err(self.the_error_of_the_illegal_character(self.position, true));
        }
        // Measured on the binary of v2.0.19: the body of the
        // `if`, the `while`, the `loop`, the `for` and the `catch` is on
        // the next line, and the `try`, the `else` and the `finally` take
        // it on the line of the construct as well.
        if !self.at_op(&["{"])
            && !self.the_body_begins_on_the_next_line()
            && Self::the_body_must_begin_on_the_next_line(kind)
        {
            // The body is on the line of the construct, and the construct
            // says in its own words that it is not there.
            return Err(self.the_error_of_the_body_that_is_not_there(kind, line));
        }
        // The brace may be on a line of its own.
        self.skip_newlines();
        if !self.at_op(&["{"]) {
            // The body is one statement, and the braces are not there.
            return self.the_body_without_braces(kind, line);
        }
        let open = self.position;
        self.expect_op("{")?;
        // Measured on the binary of v1.1.37.02: `catch {}`, `catch{}`,
        // `finally {}`, and `else {}` with nothing after the closing brace on
        // the same line are empty blocks (`try { ... } catch {}`). The v2
        // refuses them with "Specifically: }".
        if self.dialect.is_the_v1()
            && matches!(kind, "Try" | "Catch" | "Finally" | "Else")
            && self.at_op(&["}"])
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| matches!(next.kind, TokenKind::Newline | TokenKind::Eof))
        {
            self.position += 1;
            return Ok(Vec::new());
        }
        // Measured on the binary of v2.0.19: the character that
        // is glued to the brace that opens the body of a block is an illegal
        // character in an expression, and the text of the body is named.
        if self.at_op(&["#", ";"]) {
            return Err(self.the_error_of_the_illegal_character(self.position, true));
        }
        // Measured on the binary of v2.0.19: the content of
        // the block may begin on the line of the brace that opens it, and
        // the construct refuses it when the brace is not at the start of
        // its line. The `try`, the `else` and the `finally` take the body
        // on the line of the construct, and they take it there.
        let open_at_the_start_of_its_line = self.the_brace_at_is_at_the_start_of_its_line(open);
        let content_on_the_line_of_the_brace = !self.the_body_begins_on_the_next_line();
        if content_on_the_line_of_the_brace
            && !open_at_the_start_of_its_line
            && !Self::the_content_may_begin_on_the_line_of_the_brace(kind)
        {
            return Err(self.error(self.the_message_of_the_opening_brace(kind, line)));
        }
        self.blocks += 1;
        let mut body = Vec::new();
        self.skip_newlines();
        // Measured on the binary of v2.0.19: the block that is
        // empty may have the brace that closes it where it is.
        let empty = self.at_op(&["}"]);
        // The statement that is being read is the one of the body, and
        // the block gives its place back when it is done.
        let statement_start = self.statement_start;
        loop {
            let token = self.peek();
            if token.kind == TokenKind::Eof {
                // Measured on the binary of v2.0.19: the
                // brace that is not closed is named, and the block that is
                // empty names the construct that opened it. The block that
                // has content names nothing.
                if body.is_empty() {
                    let message = if self
                        .dialect
                        .the_literal_that_is_not_closed_names_the_statement()
                    {
                        format!(
                            "Missing \"}}\"\n     Specifically: {}",
                            the_source_of_the_line(self, line)
                        )
                    } else {
                        "Missing \"}\"".to_string()
                    };
                    return Err(SyntaxError {
                        message,
                        line: token.line,
                        column: token.column,
                    });
                }
                return Err(SyntaxError {
                    message: "Missing \"}\"".into(),
                    line: token.line,
                    column: token.column,
                });
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                // Measured on the binary of v2.0.19: the brace
                // that closes the block is at the start of its line. The
                // block that is on the line of the construct is the one
                // exception: the v2 says that the brace is missing, and the
                // block that is empty is not a block at all -- the brace
                // that closes it is a statement that holds no action.
                if !self.the_brace_is_at_the_start_of_its_line() {
                    if !open_at_the_start_of_its_line && content_on_the_line_of_the_brace {
                        if empty {
                            return Err(self.error(
                                "This line does not contain a recognized action.\n     Specifically: }"
                                    .to_string(),
                            ));
                        }
                        return Err(SyntaxError {
                            message: "Missing \"}\"".into(),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    if !empty {
                        self.the_closing_brace_is_refused(open)?;
                    }
                }
                self.position += 1;
                self.statement_start = statement_start;
                self.blocks -= 1;
                return Ok(if self.dialect.policy().parser.the_hotkeys_are_labels {
                    the_bodies_of_the_hotkeys(body)
                } else {
                    body
                });
            }
            body.extend(self.parse_statement()?);
            self.skip_newlines();
        }
    }

    /// The body of a block that has no braces.
    ///
    /// Measured on the binary of v2.0.19: the body is one
    /// statement, and the function and the method need the braces. Every
    /// construct needs a body, and the one that has none says so in its
    /// own words.
    pub(super) fn the_body_without_braces(&mut self, kind: &str, line: u32) -> Result<Vec<Node>, SyntaxError> {
        if matches!(kind, "function" | "method") {
            // The function and the method need the braces.
            return Err(self.error(self.the_message_of_the_opening_brace(kind, line)));
        }
        if self.at_end_of_statement() {
            // The body is not there.
            if self.the_block_needs_a_body(kind) {
                return Err(self.the_error_of_the_body_that_is_not_there(kind, line));
            }
            return Ok(Vec::new());
        }
        self.parse_statement()
    }

    /// The end of a list that is written between parentheses.
    ///
    /// Measured on the binary of v2.0.19: the text that the v2
    /// names when the list of a `for` is refused ends at the parenthesis that
    /// closes it.
    pub(super) fn the_end_of_the_parenthesis(&self, from: usize) -> usize {
        let mut depth = 0usize;
        let mut at = from;
        while let Some(token) = self.tokens.get(at) {
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                break;
            }
            if token.value == "(" {
                depth += 1;
            }
            if token.value == ")" {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            at += 1;
        }
        at
    }

    /// The parenthesis of the condition of a construct, when it is empty.
    ///
    /// Measured on the binary of v2.0.19: the v2 reads the body
    /// of the construct before it reads the condition, and the refusal of a
    /// condition that is empty comes after the one of the body.
    pub(super) fn the_parenthesis_of_a_condition_is_empty(&self) -> Option<Token> {
        if !self.at_op(&["("]) {
            return None;
        }
        let closing = self.tokens.get(self.position + 1)?;
        if closing.value != ")" {
            return None;
        }
        Some(closing.clone())
    }

    /// The refusal of a condition that is empty.
    ///
    /// Measured on the binary of v2.0.19: the text that is
    /// named is the closing parenthesis of the condition.
    pub(super) fn the_refusal_of_an_empty_parenthesis(&self, closing: &Token) -> SyntaxError {
        SyntaxError {
            message: "Syntax error.\n     Specifically: )".to_string(),
            line: closing.line,
            column: closing.column,
        }
    }

    /// The parenthesis that the construct takes and ignores.
    ///
    /// Measured on the binary of v2.0.19: the v2 takes the
    /// parenthesis of a break and of a continue, and it ignores what is
    /// inside it.
    pub(super) fn the_parenthesis_that_is_ignored(&mut self) {
        if !self.at_op(&["("]) {
            return;
        }
        let mut depth = 0usize;
        loop {
            let token = self.peek().clone();
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                return;
            }
            if token.value == "(" {
                depth += 1;
            }
            if token.value == ")" {
                depth -= 1;
            }
            self.next();
            if depth == 0 {
                return;
            }
        }
    }

    /// The refusal of a construct that takes no parenthesis.
    ///
    /// Measured on the binary of v2.0.19: the try, the finally
    /// and the else take no parenthesis, and the dialect names the statement
    /// that carries it.
    pub(super) fn the_construct_takes_no_parenthesis(&self, line: u32) -> Result<(), SyntaxError> {
        if !self.at_op(&["("]) || self.peek().spaced {
            return Ok(());
        }
        Err(SyntaxError {
            message: format!(
                "Syntax error.\n     Specifically: {}",
                the_source_of_the_rest_of_the_line(self, self.position - 1)
            ),
            line,
            column: self
                .tokens
                .get(self.position - 1)
                .map(|token| token.column)
                .unwrap_or(1),
        })
    }

    /// The message of v2 when the body of a block is not where it belongs.
    ///
    /// Measured on the binary of v2.0.19: the construct names
    /// its own word: "Unexpected \"If\"", "Unexpected \"While\"",
    /// "Unexpected \"Loop\"", "Unexpected \"For\"", "Unexpected
    /// \"Catch\"" and "Unexpected \"Try\"".
    pub(super) fn the_message_of_the_body(&self, kind: &str) -> String {
        format!("Unexpected {kind:?}")
    }

    /// The complaint of a construct whose body is not there.
    ///
    /// Measured on the binary of the v2.0.33 on 2026-11-27: the refusal
    /// names the line of the construct, and not the line that comes after
    /// it: the `if x is 1` of the first line of a script is refused with
    /// "Unexpected \"If\"" and the line 1, and the `while 1` of the second
    /// line of a script is refused with "Unexpected \"While\"" and the
    /// line 2.
    pub(super) fn the_error_of_the_body_that_is_not_there(&self, kind: &str, line: u32) -> SyntaxError {
        SyntaxError {
            message: self.the_message_of_the_body(kind),
            line,
            column: self.peek().column,
        }
    }

    /// Whether the body of a block must begin on the next line.
    ///
    /// Measured on the binary of v2.0.19: the `if`, the
    /// `while`, the `loop`, the `for` and the `catch` want the body on the
    /// next line, and the `try`, the `else` and the `finally` take it on
    /// the line of the construct as well.
    pub(super) fn the_body_must_begin_on_the_next_line(kind: &str) -> bool {
        matches!(kind, "If" | "While" | "For" | "Catch") || the_loop_of_the_kind(kind)
    }

    /// Whether the content of a block may begin on the line of the brace
    /// that opens it.
    ///
    /// Measured on the binary of v2.0.19: the `try`, the
    /// `else` and the `finally` take the body on the line of the construct,
    /// and the content of the block may be there too. Every other
    /// construct refuses it when the brace is not at the start of its line.
    pub(super) fn the_content_may_begin_on_the_line_of_the_brace(kind: &str) -> bool {
        matches!(kind, "Try" | "Else" | "Finally")
    }

    /// Whether the block needs a body.
    ///
    /// Measured on the binary of v2.0.19: the `if`, the
    /// `while`, the `loop`, the `for`, the `try`, the `catch`, the `else`
    /// and the `finally` need one, and the construct that has none says
    /// so in its own words: "Unexpected \"Catch\"", "Unexpected \"Else\""
    /// and "Unexpected \"Finally\"".
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes none of them: the `if (1)` that is the last line of the script
    /// is a script that loads, and the `while (0)` that is the last line of
    /// it is a script that loads too. The dialect says it
    /// (`the_body_may_be_missing`).
    pub(super) fn the_block_needs_a_body(&self, kind: &str) -> bool {
        if self.dialect.the_body_may_be_missing() {
            return false;
        }
        matches!(
            kind,
            "If" | "While" | "For" | "Try" | "Catch" | "Else" | "Finally"
        ) || the_loop_of_the_kind(kind)
    }

    /// Whether the body of a block begins on the next line.
    ///
    /// Measured on the binary of v2.0.19: the brace that
    /// opens a block is at the end of its line, and the body begins on the
    /// next one. A comment is not a statement, and it does not count.
    pub(super) fn the_body_begins_on_the_next_line(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof)
    }

    /// Whether the brace is at the start of its line.
    ///
    /// Measured on the binary of v2.0.19: the brace that
    /// closes a block is at the start of its line, and a brace that is not
    /// names the line of the script.
    pub(super) fn the_brace_is_at_the_start_of_its_line(&self) -> bool {
        match self
            .position
            .checked_sub(1)
            .and_then(|at| self.tokens.get(at))
        {
            // Measured on the binary of v2.0.33: a brace that closes a block
            // may follow another closing brace on the same line -- `}}` and
            // `}}}` close the nested blocks together.
            Some(token) => {
                token.kind == TokenKind::Newline
                    || (token.kind == TokenKind::Op && token.value == "}")
            }
            None => true,
        }
    }

    /// A block that opens a line.
    ///
    /// Measured on the binary of v2.0.19: the brace that opens
    /// a line is a block of its own, and the statements between the braces
    /// run. The content may be on the line of the brace that opens it, and
    /// the brace that closes it is alone on its line -- unless the block is
    /// empty, and then the brace may be written where it is.
    pub(super) fn parse_block_that_opens_a_line(&mut self) -> Result<Vec<Node>, SyntaxError> {
        // The brace that opens the block, and the one that closes it.
        let open = self.position;
        if let Some(close) = self.the_closing_brace_of_a_block_that_opens_a_line(open) {
            // Measured on the binary of v2.0.19: the brace that
            // closes the block is alone on its line, and the v2 says so
            // before it reads the content of the block. The block that is
            // empty is the one exception: the brace may be written where it
            // is.
            let empty = self
                .tokens
                .get(open + 1)
                .map(|token| token.kind == TokenKind::Op && token.value == "}")
                .unwrap_or(false);
            if !empty && !self.the_brace_at_is_at_the_start_of_its_line(close) {
                // Measured on the binary of v2.0.19: the text
                // that is named is the line of the brace that closes the
                // block, and when the brace that opens it is in that line
                // too, the text begins after it.
                let token = self.tokens[close].clone();
                let text = the_text_of_the_line_of_the_closing_brace(self, open, close);
                return Err(SyntaxError {
                    message: self.the_message_of_the_closing_brace(&text),
                    line: token.line,
                    column: token.column,
                });
            }
        }
        self.next();
        self.blocks += 1;
        let mut body = Vec::new();
        // The content may be on the line of the brace that opens it.
        if self.peek().kind == TokenKind::Newline {
            self.skip_newlines();
        }
        loop {
            let token = self.peek().clone();
            if token.kind == TokenKind::Eof {
                self.blocks -= 1;
                // Measured on the binary of v2.0.19: the brace
                // that is not closed is named, and the line that is named is
                // the line of the brace that opens the block.
                let opener = self.tokens[open].clone();
                return Err(SyntaxError {
                    message: "Missing \"}\"".into(),
                    line: opener.line,
                    column: opener.column,
                });
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                self.position += 1;
                self.blocks -= 1;
                return Ok(body);
            }
            let parsed = self.parse_statement();
            match parsed {
                Ok(stmts) => body.extend(stmts),
                Err(err) => {
                    self.blocks -= 1;
                    return Err(err);
                }
            }
            self.skip_newlines();
        }
    }

    /// The place of the brace that closes the block that opens a line.
    ///
    /// The braces are counted, and the block is closed when the count goes
    /// back to zero, the way the literal of an object is counted.
    pub(super) fn the_closing_brace_of_a_block_that_opens_a_line(&self, open: usize) -> Option<usize> {
        let mut depth = 1;
        for (at, token) in self.tokens.iter().enumerate().skip(open + 1) {
            if token.kind == TokenKind::Op && token.value == "{" {
                depth += 1;
            }
            if token.kind == TokenKind::Op && token.value == "}" {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            if token.kind == TokenKind::Eof {
                return None;
            }
        }
        None
    }

    /// Whether the brace at that place is at the start of its line.
    pub(super) fn the_brace_at_is_at_the_start_of_its_line(&self, at: usize) -> bool {
        match at.checked_sub(1).and_then(|before| self.tokens.get(before)) {
            Some(token) => token.kind == TokenKind::Newline,
            None => true,
        }
    }

    /// The refusal of a brace that is not at the start of its line.
    ///
    /// Measured on the binary of v2.0.19: the text that is
    /// named is the line of the brace that closes the block, and it begins
    /// after the brace that opens it when the two are in the same line.
    pub(super) fn the_closing_brace_is_refused(&self, open: usize) -> Result<(), SyntaxError> {
        if self.the_brace_is_at_the_start_of_its_line() {
            return Ok(());
        }
        let text = the_text_of_the_line_of_the_closing_brace(self, open, self.position);
        Err(self.error(self.the_message_of_the_closing_brace(&text)))
    }

    /// The message of the brace that closes a block and that is not where it
    /// belongs.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// names the brace and nothing else, and the v2 names the line of the
    /// script under it.
    pub(super) fn the_message_of_the_closing_brace(&self, text: &str) -> String {
        if self.dialect.the_closing_brace_names_the_text() {
            format!("Unexpected \"}}\"\n     Specifically: {text}")
        } else {
            "Unexpected \"}\"".to_string()
        }
    }

    /// The message of v2 when the brace that opens a block is not where it
    /// belongs.
    ///
    /// Measured on the binary of v2.0.19: every construct says
    /// so in its own words. The function and the `elseif` name the brace,
    /// the class says that the brace is missing, the method says that the
    /// definition is not valid, the statements name their word, and the
    /// blocks that end with a brace say that it is missing.
    pub(super) fn the_message_of_the_opening_brace(&self, kind: &str, line: u32) -> String {
        match kind {
            "function" => "Unexpected \"{\"".to_string(),
            "class" => format!(
                "Missing \"{{\"\n     Specifically: {}",
                the_source_of_the_line(self, line)
            ),
            "method" => format!(
                "Not a valid method, class or property definition.\n     Specifically: {}",
                the_source_of_the_line(self, line)
            ),
            // The loop of a kind names the loop and not the kind. Inside a
            // block, the v2 names the brace that closes it.
            kind if the_loop_of_the_kind(kind) => {
                if self.blocks > 0 {
                    "Unexpected \"}\"".to_string()
                } else {
                    "Unexpected \"Loop\"".to_string()
                }
            }
            "If" | "While" | "For" => {
                // Measured on the binary of AutoHotkey v1.1.37.02 the v1 names the brace that opens the body of
                // the construct, and the v2 names the construct. Inside a
                // block, the v2 names the brace that closes it.
                match self.dialect.the_message_of_the_brace_that_opens_the_body() {
                    Some(message) => message.to_string(),
                    None => {
                        if self.blocks > 0 {
                            "Unexpected \"}\"".to_string()
                        } else {
                            format!("Unexpected {kind:?}")
                        }
                    }
                }
            }
            "Switch" => {
                if self.blocks > 0 {
                    "Unexpected \"}\"".to_string()
                } else {
                    "Unexpected \"Switch\"".to_string()
                }
            }
            _ => "Missing \"}\"".to_string(),
        }
    }

    /// The message of v2 when a statement begins with an operator.
    ///
    /// Measured on the binary of v2.0.19: a statement that
    /// begins with an operator is a line that holds no action, and the text
    /// that is named is the line itself. The operators that want a word of
    /// their own are named apart: the equal wants the operator of an
    /// assignment, the assignment wants a name on its left, the comma
    /// separates the parameters of a call, the question asks a question that
    /// is not there, and the double colon is the separator of a hotkey.
    pub(super) fn the_message_of_the_operator_at_the_start(&self, token: &Token) -> String {
        let line = the_source_of_the_line(self, token.line);
        match token.value.as_str() {
            // The dot is the member of a value that is not there.
            "." => self.the_message_of_the_dot_at_the_start(),
            // The equal wants the operator of an assignment.
            "=" | "=>" => {
                format!("Syntax error. Did you mean to use \":=\"?\n     Specifically: {line}")
            }
            // The assignment wants a name on its left.
            ":=" => "\":=\" requires that parameter #1 be non-blank.".to_string(),
            // The compound assignment writes to a name that is not there.
            op if the_assignment_operator(op).is_some() => {
                format!("Invalid assignment.\n     Specifically: {line}")
            }
            // The comma separates the parameters of a call.
            "," => {
                // Measured on the binary of v1.1.37.02: the v1 has no call
                // that is written without a space, and a line that begins
                // with a comma is a line that holds no action. The text that
                // is named is the line and the lines that continue it,
                // without the comment of the line.
                if self.dialect.is_the_v1() {
                    format!(
                        "This line does not contain a recognized action.\n     Specifically: {}",
                        self.the_text_of_the_line_and_of_the_lines_that_continue_it(
                            token.line,
                            token.column,
                        )
                    )
                } else {
                    format!(
                        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: {line}"
                    )
                }
            }
            // The question asks a question that is not there.
            "?" | "??" => format!("Syntax error.\n     Specifically: {line}"),
            // The double colon is the separator of a hotkey.
            "::" => format!("Invalid hotkey.\n     Specifically: {line}"),
            // Measured on the binary of v2.0.19: the hash and
            // the semicolon that are not a directive and not a comment are a
            // line that holds no action, and the text that is named begins
            // at the character.
            "#" | ";" => format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                the_text_of_the_illegal_character(self, self.position, false)
            ),
            // The other operators are not a statement of their own.
            _ => format!(
                "This line does not contain a recognized action.\n     Specifically: {line}"
            ),
        }
    }

    /// The message of v2 when a statement begins with a dot.
    ///
    /// Measured on the binary of v2.0.19: the dot with a name
    /// after it is the member of a value that is not there, and the v2 names
    /// the call that it wanted to make -- `.x` is named `.x()`. The dot
    /// alone is a line that holds no action.
    pub(super) fn the_message_of_the_dot_at_the_start(&self) -> String {
        let line = the_source_of_the_line(self, self.peek().line);
        // The name after the dot is the member that is wanted.
        let member = self.tokens.get(self.position + 1);
        let is_a_member =
            matches!(member, Some(token) if token.kind == TokenKind::Name && !token.spaced);
        if !is_a_member {
            return format!(
                "This line does not contain a recognized action.\n     Specifically: {line}"
            );
        }
        // The statement that carries an assignment is named as it was written.
        if self.the_line_has_an_assignment() {
            return format!("Syntax error.\n     Specifically: {line}");
        }
        format!(
            "Syntax error.\n     Specifically: {}",
            self.the_call_of_the_dot()
        )
    }

    /// Whether the line of the statement carries an assignment.
    ///
    /// Measured on the binary of v2.0.19: the statement that
    /// is an assignment is named as the script wrote it, and the one that is
    /// a call is named with its parentheses.
    pub(super) fn the_line_has_an_assignment(&self) -> bool {
        let line = self.peek().line;
        let Some(start) = self.first_token_on_line(line) else {
            return false;
        };
        self.tokens[start..]
            .iter()
            .take_while(|token| token.line == line)
            .any(|token| {
                token.value == "=" || the_assignment_operator(&token.value).is_some()
            })
    }

    /// The call that a statement that begins with a dot wanted to make.
    ///
    /// Measured on the binary of v2.0.19: the v2 names the call
    /// with its parentheses: `.x` is `.x()` and `.x 1` is `.x(1)`.
    pub(super) fn the_call_of_the_dot(&self) -> String {
        // The chain of the members: the dot, the name, and the dot and the
        // name that come after it.
        let mut end = self.position + 1;
        while end + 2 < self.tokens.len()
            && self.tokens[end + 1].value == "."
            && self.tokens[end + 2].kind == TokenKind::Name
        {
            end += 2;
        }
        let name = the_source_of_the_tokens(self, self.position, end + 1);
        let arguments = the_source_of_the_rest_of_the_line(self, end + 1);
        if arguments.is_empty() {
            return format!("{name}()");
        }
        if arguments.starts_with('(') {
            return format!("{name}{arguments}");
        }
        format!("{name}({arguments})")
    }

    /// The hotstring of the v1: `::btw::by the way`.
    ///
    /// Measured on the binary of v1.1.37.02: the line is a
    /// hotstring, and it registers the text that it holds.
    /// Whether the line is the line of a hotstring of the v1.
    ///
    /// Measured on the binary of v1.1.37.02: the hotstring of the v1 begins
    /// with a colon or with two, and the options are the text between the
    /// first colon and the next one. The text that comes after them must
    /// carry the pair of colons that separates the trigger from the
    /// replacement: the `:*:np::` is a hotstring, and the `::np` is not.
    pub(super) fn the_line_carries_a_hotstring_of_the_v1(&self) -> bool {
        let token = self.peek();
        if token.kind != TokenKind::Op || !token.value.starts_with(':') {
            return false;
        }
        let text = the_source_of_the_line(self, token.line);
        let after = if let Some(rest) = text.strip_prefix("::") {
            rest
        } else if let Some(rest) = text.strip_prefix(':') {
            match rest.split_once(':') {
                Some((_, tail)) => tail,
                None => return false,
            }
        } else {
            return false;
        };
        after.contains("::")
    }

    /// The hotstring of the v1: `::btw::by the way`.
    pub(super) fn parse_the_hotstring_of_the_v1(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        let text = the_source_of_the_line(self, token.line);
        if self.in_function || self.in_class {
            return Err(SyntaxError {
                message: format!(
                    "Hotkeys/hotstrings are not allowed inside functions.\n     Specifically: {text}"
                ),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // line of a hotstring that has no second pair of colons is not a
        // hotstring, and the v1 refuses it with "Invalid hotkey." and the
        // line of it.
        let after = if let Some(rest) = text.strip_prefix("::") {
            rest
        } else if let Some(rest) = text.strip_prefix(':') {
            match rest.split_once(':') {
                Some((_, tail)) => tail,
                None => {
                    return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
                }
            }
        } else {
            return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
        };
        if !after.contains("::") {
            return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
        }
        // Register the hotstring trigger label (`::pass`, `:*:np`) so `Gosub, ::pass` resolves.
        if let Some(label) = v1_hotstring_trigger_label(&text) {
            self.label_names.insert(label.to_lowercase());
        }
        // The whole line is the hotstring, and the parser goes to the end
        // of it.
        while self.peek().kind != TokenKind::Newline && self.peek().kind != TokenKind::Eof {
            self.next();
        }
        self.end_of_statement()?;
        Ok(Node::LegacyCall {
            name: "hotstring".into(),
            parameters: vec![crate::ast::LegacyParameter::Text(text)],
            line: token.line,
        })
    }

    /// Whether the line is the line of a hotkey of the v2.
    ///
    /// Measured on the binary of v2.0.19: the two colons are
    /// what says so, and the name is the text between the start of the line
    /// and them. A line whose name holds a space is not the line of a hotkey,
    /// and neither is the line of a directive: the lexer reads the `#` of the
    /// `#HotIf` as a directive, and the `#` of a hotkey is not carried by it
    /// yet.
    pub(super) fn the_line_carries_a_hotkey_of_the_v2(&self) -> bool {
        self.the_line_at_carries_a_hotkey_of_the_v2(self.statement_start)
    }

    /// Whether the line that begins at this place is the line of a hotkey of
    /// the v2.
    pub(super) fn the_line_at_carries_a_hotkey_of_the_v2(&self, at_the_line: usize) -> bool {
        let Some(at) = self.the_place_of_the_two_colons(at_the_line) else {
            return false;
        };
        // The two colons at the start of the line are a hotstring.
        if at == at_the_line {
            return false;
        }
        if self.the_name_of_a_hotkey_of_the_v2(at_the_line, at).is_none() {
            return false;
        }
        self.tokens[at_the_line].kind != TokenKind::Directive
    }

    /// The name of a hotkey of the v2 that the line writes, when it writes
    /// one.
    ///
    /// Measured on the binary of v2.0.19: the ` Up` at the end
    /// of the spelling is the only space a name of a hotkey may hold --
    /// `F1 Up::` is the key coming up -- and every other space is not the
    /// name of a hotkey (the two colons of an expression are not one).
    pub(super) fn the_name_of_a_hotkey_of_the_v2(&self, at_the_line: usize, at: usize) -> Option<String> {
        let name = the_source_of_the_tokens(self, at_the_line, at);
        if name.is_empty() {
            return None;
        }
        let without_up = if name.len() > 3
            && name.as_bytes()[name.len() - 3..].eq_ignore_ascii_case(b" up")
            && !name[..name.len() - 3].trim_end().ends_with('&')
        {
            &name[..name.len() - 3]
        } else {
            name.as_str()
        };
        if without_up.is_empty() {
            return None;
        }
        // Measured on the binary of the v2.0.33: the name of a hotkey may be
        // a custom combination: the `a & b` is one hotkey, and the spaces
        // around the `&` are free. The three keys are not one hotkey: the
        // `a & b & c` is refused with "Unexpected ":"".
        if (without_up.contains(' ') || without_up.contains('\t'))
            && crate::hotkeys::the_two_keys_of_a_combination(without_up).is_none()
        {
            return None;
        }
        Some(name)
    }

    /// The body of a hotkey of the v2.
    ///
    /// Measured on the binary of the v2.0.33: the body of a hotkey is the
    /// body of a function, and the `local` and the `static` are
    /// declarations in it: the `F3:: { static lastActivated := "" }` is a
    /// script that loads.
    ///
    /// The body of a hotkey is a scope of its own, and the name of a class
    /// of the dialect may be the name of a variable in it: the
    /// `F2:: { class := 1 }` is a script that loads, and the tree refused it
    /// with "This Class cannot be used as an output variable." because the
    /// assignment of it was read as one of the scope of the script.
    pub(super) fn the_body_of_a_hotkey(&mut self, line: u32) -> Result<Vec<Node>, SyntaxError> {
        let was = self.in_the_body_of_a_hotkey;
        let was_in_fn = self.in_function;
        self.in_the_body_of_a_hotkey = true;
        if self.dialect.the_body_of_a_hotkey_is_a_scope() {
            self.in_function = true;
        }
        self.scope_of_the_functions
            .push(format!("\u{1}hotkey:{line}"));
        self.assignments.push(Vec::new());
        self.nested_functions.push(BTreeMap::new());
        self.catch_classes.push(Vec::new());
        let body = self.parse_block("Hotkey", line);
        let assignments =
            core::mem::take(self.assignments.last_mut().expect("the list of the assignments"));
        self.assignments.pop();
        let nested = self.nested_functions.pop().unwrap_or_default();
        let catch_refs = self.catch_classes.pop().unwrap_or_default();
        self.in_the_body_of_a_hotkey = was;
        self.in_function = was_in_fn;
        let body = body?;
        self.check_nested_function_assignments(&nested, &assignments)?;
        // The assignments of the body that live in the scope of the script
        // are the ones of the names that it declares global.
        let declarations = the_declarations_of_a_body(&body, self.dialect)?;
        self.record_scope_locals(
            self.scope_of_the_functions.clone(),
            &[],
            &declarations,
            &assignments,
        );
        self.scope_of_the_functions.pop();
        self.finish_catch_classes(catch_refs, &declarations, &[], &assignments, &nested)?;
        for assignment in assignments {
            if declarations
                .globals
                .contains(&assignment.name.to_lowercase())
            {
                self.check_the_assignments(vec![assignment])?;
            }
        }
        Ok(body)
    }

    /// Whether the body of the hotkey that is being read is a scope of its
    /// own.
    ///
    /// Measured on the binary of the v2.0.33: the body of a hotkey is the
    /// body of a function, and the `local` and the `static` are
    /// declarations in it.
    ///
    /// The v1 is the other way: the body of a hotkey is the body of the
    /// script, and the `local` of it holds no action.
    pub(super) fn the_body_of_a_hotkey_is_a_scope(&self) -> bool {
        self.in_the_body_of_a_hotkey && self.dialect.the_body_of_a_hotkey_is_a_scope()
    }

    /// The condition of the `#HotIf` that came before, and the text of it.
    ///
    /// Measured on the binary of the v2.0.33: the condition of a hotkey is
    /// the text of the `#HotIf` that comes before it, and the `#HotIf` with
    /// no expression takes the condition away. The text is the one the
    /// script wrote, and the case of it is a part of it: the `#HotIf a` and
    /// the `#HotIf A` are two conditions.
    pub(super) fn the_condition_of_the_hot_if(&self) -> String {
        if !self.dialect.the_hotkey_carries_the_condition_of_the_hot_if() {
            return String::new();
        }
        self.the_condition_of_the_hot_if.clone()
    }

    /// The hotkey of the v2: the line that defines it, and its action.
    ///
    /// Measured on the binary of v2.0.19: `F1::MsgBox "hi"` has
    /// the statement of the line as its action, `F1::{ ... }` has the block,
    /// `F1::` with the block on the line after it has that block, and
    /// `F1::return` is a hotkey whose action is the `return`. The name that is
    /// not a key is "Invalid key name.", the name declared twice is "Duplicate
    /// hotkey.", and a `{` that does not end the line -- `F1::{}` or
    /// `F1::{ MsgBox "x" }` -- is "This line does not contain a recognized
    /// action.".
    pub(super) fn parse_the_hotkey_of_the_v2(&mut self) -> Result<Node, SyntaxError> {
        let line = self.peek().line;
        if self.in_function || self.in_class || self.in_the_body_of_a_hotkey {
            return Err(SyntaxError {
                message: format!(
                    "Hotkeys/hotstrings are not allowed inside functions or classes.\n     Specifically: {}",
                    the_source_of_the_line(self, line)
                ),
                line,
                column: self.peek().column,
            });
        }
        let at = self
            .the_place_of_the_two_colons(self.statement_start)
            .expect("the line carries a hotkey");
        let name = the_source_of_the_tokens(self, self.statement_start, at);
        // The name has to be the name of a key of the table of the hotkeys.
        //
        // Measured on the binary of the v2.0.33: the name that is not a key
        // is "Invalid key name." and the spelling that is not one hotkey is
        // "Invalid hotkey.".
        if let Err(reason) = crate::hotkeys::parse(
            &name,
            self.dialect.policy().runtime.a_single_character_is_the_name_of_a_key,
        ) {
            return Err(self.error(format!("{reason}\n     Specifically: {name}")));
        }
        // The name that is declared twice is refused when the script loads.
        //
        // Measured on the binary of the v2.0.33: the hotkey of the v2 is the
        // name of it and the condition of the `#HotIf` that comes before it,
        // and the condition is the text of it: the same name under two
        // different conditions is two hotkeys, and the same name under the
        // same condition is one hotkey written twice.
        let after_colons_end = {
            let mut e = at + 1;
            while e < self.tokens.len()
                && !matches!(self.tokens[e].kind, TokenKind::Newline | TokenKind::Eof)
            {
                e += 1;
            }
            e
        };
        let is_v2_remap = !self.dialect.is_the_v1()
            && !(self
                .tokens
                .get(at + 1)
                .is_some_and(|t| t.kind == TokenKind::Op && t.value == "{")
                && self
                    .tokens
                    .get(at + 2)
                    .is_none_or(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Eof)))
            && crate::v1::the_remap_of_the_action(&the_source_of_the_tokens(
                self,
                at + 1,
                after_colons_end,
            ))
            .is_some();
        let condition = self.the_condition_of_the_hot_if();
        if !is_v2_remap {
            if self.hotkeys_of_the_v2.iter().any(|other| {
                other.name.eq_ignore_ascii_case(&name) && other.condition == condition
            }) {
                return Err(self.error(format!("Duplicate hotkey.\n     Specifically: {name}")));
            }
            self.hotkeys_of_the_v2.push(TheHotkeyOfTheV2 {
                name: name.clone(),
                condition,
            });
        }
        // The two colons separate the name from the action.
        self.position = at + 1;
        // A `{` opens the block of the hotkey only when it ends the line.
        if self.at_op(&["{"]) {
            let after = self.tokens.get(self.position + 1);
            let ends_the_line = after
                .map(|token| token.kind == TokenKind::Newline || token.kind == TokenKind::Eof)
                .unwrap_or(true);
            if !ends_the_line {
                let end = self.the_end_of_the_line();
                return Err(self.error(format!(
                    "This line does not contain a recognized action.\n     Specifically: {}",
                    the_source_of_the_tokens(self, self.position, end)
                )));
            }
            let body = self.the_body_of_a_hotkey(line)?;
            return Ok(Node::HotkeyDefinition {
                name,
                body,
                on_the_line: false,
                line,
            });
        }
        // The line of the hotkey may end here, and the block of the action may
        // be on the line that comes after it.
        if matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
            self.end_of_statement()?;
            if self.at_op(&["{"]) {
                let body = self.the_body_of_a_hotkey(line)?;
                return Ok(Node::HotkeyDefinition {
                    name,
                    body,
                    on_the_line: false,
                    line,
                });
            }
            return Ok(Node::HotkeyDefinition {
                name,
                body: Vec::new(),
                on_the_line: false,
                line,
            });
        }
        // Key remaps (`a::b`, `^vkC0:: ^0`, `WheelUp::b`) in v2 / v2.1 / h2
        // lower to a `{Blind}` key send when the action is a valid key name
        // (and not a function call, expression, or control-flow keyword).
        if !self.dialect.is_the_v1() {
            let end = self.the_end_of_the_line();
            let rest_text = the_source_of_the_tokens(self, self.position, end);
            if let Some(destination) = crate::v1::the_remap_of_the_action(&rest_text) {
                while self.peek().kind != TokenKind::Newline
                    && self.peek().kind != TokenKind::Eof
                {
                    self.next();
                }
                let (mods, _, key_part) = crate::keys::the_modifier_prefix_of(&destination);
                let send_text = if key_part.chars().count() == 1 {
                    format!("{{Blind}}{mods}{key_part}")
                } else {
                    format!("{{Blind}}{mods}{{{key_part}}}")
                };
                return Ok(Node::HotkeyDefinition {
                    name,
                    body: vec![Node::Call {
                        name: "Send".to_string(),
                        arguments: vec![Node::Literal {
                            value: crate::ast::LiteralValue::Text(send_text.into()),
                            line,
                        }],
                        line,
                    }],
                    on_the_line: true,
                    line,
                });
            }
        }
        // The action is the statement of the line.
        self.in_the_action_of_a_hotkey = true;
        let was_in_fn = self.in_function;
        if self.dialect.the_body_of_a_hotkey_is_a_scope() {
            self.in_function = true;
        }
        let statements = self.parse_statement();
        self.in_function = was_in_fn;
        self.in_the_action_of_a_hotkey = false;
        Ok(Node::HotkeyDefinition {
            name,
            body: statements?,
            on_the_line: true,
            line,
        })
    }

    /// Whether the line is the line of a hotstring of the v2.
    ///
    /// Measured on the binary of v2.0.19: a hotstring is a line
    /// of its own that begins with one colon (`:options:trigger::replacement`)
    /// or two (`::trigger::replacement`), and the lexer reads the whole line
    /// as one token of raw text.
    ///
    /// The token of a hotstring may carry more than one line: the hotstring
    /// whose replacement is a block holds the block with it.
    pub(super) fn the_line_carries_a_hotstring_of_the_v2(&self) -> bool {
        let token = self.peek();
        token.kind == TokenKind::String
            && token.quote.is_none()
            && token.value.starts_with(':')
            && token.value.contains("::")
    }

    /// The hotstring of the v2: a line of its own, with its options and its
    /// trigger and replacement as the script wrote them.
    ///
    /// Measured on the binary of v2.0.19: `:*:btw::by the way`,
    /// `:?:btw::`, `:O:`, `:R:`, `:T:`, `:C:`, `:SI:`, `:*?:`, a quoted
    /// character in the trigger (`:*:i"q::I "quote"`) and a semicolon in it
    /// (`:?:; btu::; but`) are all hotstrings; the line without the second
    /// pair of colons (`:btw::x`) and the one with an empty trigger (`:*::x`)
    /// are "Invalid hotkey." with the line. The runtime has no dispatcher of a
    /// hotstring yet: the line is carried as a definition whose body is empty,
    /// so a script that writes one runs.
    pub(super) fn parse_the_hotstring_of_the_v2(&mut self) -> Result<Node, SyntaxError> {
        let token = self.next();
        let text = token.value.clone();
        let line = token.line;
        if self.in_function || self.in_class || self.in_the_body_of_a_hotkey {
            return Err(SyntaxError {
                message: format!(
                    "Hotkeys/hotstrings are not allowed inside functions or classes.\n     Specifically: {}",
                    text.trim_end_matches('\r')
                ),
                line,
                column: token.column,
            });
        }
        // The text of the token, without the carriage return of the end of
        // the line: the end of a line is not a part of the text of a
        // hotstring.
        let whole = text.trim_end_matches('\r');
        // The options of a hotstring are the text of its first line: the
        // upstream reads the hotstring line by line, and the lexer of the tree
        // reads a text that spans more than one line as one token (the block
        // of a hotstring is one).
        let first_line = whole.split('\n').next().unwrap_or(whole);
        // The options are empty for the plain `::trigger::replacement`, and
        // they are the text between the first two colons of the other form.
        let options = match first_line.strip_prefix("::") {
            Some(_) => "",
            None => {
                let rest = &first_line[1..];
                if !rest.contains(':') {
                    return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
                }
                // Measured on the binary of the v2.0.33: the options of a
                // hotstring are the text that is between the first colon and
                // the two colons of the trigger.
                match rest.find("::") {
                    Some(at) => &rest[..at],
                    None => rest,
                }
            }
        };
        // The trigger and the replacement are of the whole text: the
        // replacement of a hotstring may be a block of lines.
        let after = match whole.strip_prefix("::") {
            Some(rest) => rest,
            None => {
                let rest = &whole[1..];
                let Some(colon) = rest.find(':') else {
                    return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
                };
                &rest[colon + 1..]
            }
        };
        let Some(at) = after.find("::") else {
            return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
        };
        // Measured on the binary of the v2.0.33: an option of a hotstring
        // that is not one of them is refused at the load with "Invalid
        // option." and the text that is from it to the end of the options.
        if let Err(offending) = crate::hotkeys::the_options_of_a_hotstring_are_valid(options) {
            return Err(self.error(format!(
                "Invalid option.\n     Specifically: {offending}"
            )));
        }
        // The trigger is the text between the options and the two colons, and
        // a trigger that is empty is not a hotstring.
        if after[..at].is_empty() {
            return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
        }
        // The block of code: the replacement is empty -- the `{` is on the line
        // that follows -- or it is the `{` alone, and the lexer put the lines
        // of the block in the token. The block is the **body** of the
        // hotstring, and it runs when the hotstring fires.
        //
        // Measured on the binary of v2.0.33 (`target/tmp/hs1.ahk` with
        // `target/probes/win/type-into-probe.py`): the `::btw::` with a block
        // runs the block when the trigger is typed and an ending character
        // comes after it. The tree read the block as the replacement of the
        // hotstring before: it erased the trigger and **typed the text of the
        // block** into the window that had the focus.
        if whole.len() > first_line.len() {
            let first_code = strip_trailing_comment_in_text(first_line).trim_end();
            let opener_on_the_line = first_code.ends_with('{');
            let after_the_line = &whole[first_line.len()..];
            // A continuation section (`::addr::\n(\n...\n)`) produces multi-line
            // text whose continuation does NOT begin with `{`: that is a text
            // replacement hotstring, not a code block.
            if !opener_on_the_line && !after_the_line.trim_start().starts_with('{') {
                self.end_of_statement()?;
                return Ok(Node::HotkeyDefinition {
                    name: whole.to_string(),
                    body: Vec::new(),
                    on_the_line: true,
                    line,
                });
            }
            if !(opener_on_the_line || first_code.ends_with("::")) {
                return Err(self.error(format!("Invalid hotkey.\n     Specifically: {text}")));
            }
            // The block is read by a parser of its own, the way the block of
            // a hotkey is read: the scope of it is the scope of a hotkey, and
            // a hotkey may not be written in it. The lines that come before
            // the block are put in front of it as empty lines, so that the
            // numbers of the lines of the block are the ones of the script.
            let (source, the_line_of_the_brace) = if opener_on_the_line {
                (
                    format!("{}{{{}", "\n".repeat(line.saturating_sub(1) as usize), after_the_line),
                    line,
                )
            } else {
                (
                    format!(
                        "{}{}",
                        "\n".repeat(line as usize),
                        after_the_line.trim_start_matches(['\r', '\n'])
                    ),
                    line + 1,
                )
            };
            let (tokens, merged_lines) = crate::lexer::tokenize_with_lines(&source, self.dialect)?;
            let mut the_block = Parser::with_dialect(&source, tokens, self.dialect)
                .with_merged_lines(merged_lines);
            while matches!(the_block.peek().kind, TokenKind::Newline) {
                the_block.next();
            }
            let body = the_block.the_body_of_a_hotkey(the_line_of_the_brace)?;
            let name = first_code.trim_end_matches('{').trim_end().to_string();
            return Ok(Node::HotkeyDefinition {
                name,
                body,
                on_the_line: false,
                line,
            });
        }
        // Measured on the binary of v2.0.19: a replacement that
        // is empty has to be the text of the continuation section that follows
        // it, and the line without one is "Hotkey or hotstring is missing its
        // opening brace.". Stacked hotstrings sharing a subsequent `{ ... }`
        // block fall through to that block.
        if strip_trailing_comment_in_text(&after[at + 2..]).trim().is_empty() {
            let mut look = self.position;
            let mut has_stacked_block = false;
            loop {
                while self
                    .tokens
                    .get(look)
                    .is_some_and(|t| t.kind == TokenKind::Newline)
                {
                    look += 1;
                }
                let Some(tok) = self.tokens.get(look) else {
                    break;
                };
                if tok.kind == TokenKind::Op && tok.value == "{" {
                    has_stacked_block = true;
                    break;
                }
                if tok.kind == TokenKind::String
                    && tok.quote.is_none()
                    && tok.value.starts_with(':')
                    && tok.value.contains("::")
                {
                    let trimmed = tok.value.trim_end_matches('\r');
                    let fl = trimmed.split('\n').next().unwrap_or(trimmed);
                    let fl_code = strip_trailing_comment_in_text(fl).trim_end();
                    if trimmed.len() > fl.len()
                        && (fl_code.ends_with('{')
                            || trimmed[fl.len()..].trim_start().starts_with('{'))
                    {
                        has_stacked_block = true;
                        break;
                    }
                    if fl_code.ends_with("::") {
                        look += 1;
                        continue;
                    }
                    break;
                }
                if self.dialect.policy().parser.the_hotkeys_are_of_the_v2
                    && self.the_line_at_carries_a_hotkey_of_the_v2(look)
                {
                    has_stacked_block = true;
                    break;
                }
                if tok.kind == TokenKind::Name
                    && self
                        .tokens
                        .get(look + 1)
                        .is_some_and(|n| n.kind == TokenKind::Op && n.value == "(" && !n.spaced)
                    && self.a_definition_follows_at(look + 1)
                {
                    has_stacked_block = true;
                    break;
                }
                break;
            }
            if !has_stacked_block {
                return Err(
                    self.error("Hotkey or hotstring is missing its opening brace.".to_string())
                );
            }
            self.end_of_statement()?;
            if self.at_op(&["{"]) {
                let body = self.the_body_of_a_hotkey(line)?;
                return Ok(Node::HotkeyDefinition {
                    name: text,
                    body,
                    on_the_line: false,
                    line,
                });
            }
            return Ok(Node::HotkeyDefinition {
                name: text,
                body: Vec::new(),
                on_the_line: false,
                line,
            });
        }
        self.end_of_statement()?;
        Ok(Node::HotkeyDefinition {
            name: text,
            body: Vec::new(),
            on_the_line: true,
            line,
        })
    }
    /// The place of the parenthesis that closes the one at this place.
    pub(super) fn the_place_of_the_parenthesis_that_closes(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        let mut at = open;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            if token.kind == TokenKind::Op {
                if matches!(token.value.as_str(), "(" | "[" | "{") {
                    depth += 1;
                } else if matches!(token.value.as_str(), ")" | "]" | "}") {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(at);
                    }
                }
            }
            at += 1;
        }
        None
    }

    /// The place of the parameter whose name is too long for the v1.
    ///
    /// The name of a parameter is the name that comes right after the
    /// parenthesis that opens the list or the comma that separates the
    /// parameters, and the name of a default is not one of them.
    pub(super) fn the_place_of_a_parameter_whose_name_is_too_long(
        &self,
        open: usize,
        close: usize,
    ) -> Option<usize> {
        let mut depth = 0usize;
        let mut at = open + 1;
        while at < close {
            let token = &self.tokens[at];
            if token.kind == TokenKind::Op {
                if matches!(token.value.as_str(), "(" | "[" | "{") {
                    depth += 1;
                } else if matches!(token.value.as_str(), ")" | "]" | "}") {
                    depth = depth.saturating_sub(1);
                }
            } else if depth == 0
                && token.kind == TokenKind::Name
                && self.tokens.get(at - 1).is_some_and(|before| {
                    before.kind == TokenKind::Op && (before.value == "(" || before.value == ",")
                })
                && the_refusal_of_the_length_of_a_name(&token.value).is_some()
            {
                return Some(at);
            }
            at += 1;
        }
        None
    }

    /// The hotkey of the v1: the line that defines it, and its action.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// writes a hotkey in a line of its own, and the action of it is the
    /// label that comes after the line, or the command that the line
    /// carries. The name of the hotkey is the text that comes before the
    /// two colons, and the name that is not the name of a key is refused
    /// with "Invalid hotkey.".
    pub(super) fn parse_the_hotkey_of_the_v1(&mut self) -> Result<Node, SyntaxError> {
        let line = self.peek().line;
        if self.in_function || self.in_class {
            return Err(SyntaxError {
                message: format!(
                    "Hotkeys/hotstrings are not allowed inside functions.\n     Specifically: {}",
                    the_source_of_the_line(self, line)
                ),
                line,
                column: self.peek().column,
            });
        }
        let at = self
            .the_place_of_the_two_colons(self.statement_start)
            .expect("the line carries a hotkey");
        let name = the_source_of_the_tokens(self, self.statement_start, at);
        let source = the_source_of_the_line(self, line);
        // Measured on the binary of v1.1.37.02: the line that begins with a
        // name that is too long for a variable holds no action -- the hotkey
        // whose name is 254 characters is refused with "This line does not
        // contain a recognized action." and the whole line, and the one whose
        // name is 253 characters is refused with "Invalid hotkey.". The tree
        // refused both with "Invalid hotkey.".
        if the_refusal_of_the_length_of_a_name(&name).is_some() {
            return Err(self.the_line_holds_no_action(line));
        }
        // The name of the hotkey. The name that is not the name of a key is
        // refused when the script loads.
        let Some(the_name) = crate::v1::the_name_of_a_hotkey(&name) else {
            return Err(self.error(format!("Invalid hotkey.\n     Specifically: {source}")));
        };
        // The two colons are what separates the name from the action.
        self.position = at + 1;
        // The action of the hotkey: the command that the line carries, or
        // the label that comes after the line.
        let (body, on_the_line) = if matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof) {
            // The line of the hotkey ends here, and the body of it is the
            // code that comes after it.
            self.end_of_statement()?;
            (Vec::new(), false)
        } else {
            // Measured on the binary of v1.1.37.02: the action of a hotkey
            // that is written in one line is a remap when it is the name of a
            // key: the `Numpad0::LButton` sends the left button of the
            // mouse when the numpad zero is pressed.
            let text = the_source_of_the_rest_of_the_line(self, self.position);
            match crate::v1::the_remap_of_the_action(&text) {
                Some(destination) => {
                    // The action of the remap is the rest of the line.
                    while self.peek().kind != TokenKind::Newline
                        && self.peek().kind != TokenKind::Eof
                    {
                        self.next();
                    }
                    // The remap sends the key of its destination.
                    (vec![Node::LegacyCall {
                        name: "send".to_string(),
                        parameters: vec![crate::ast::LegacyParameter::Text(destination)],
                        line,
                    }], true)
                }
                None => {
                    let body = self.the_action_of_the_hotkey_of_the_v1(&source)?;
                    (body, true)
                }
            }
        };
        // The name of the hotkey is remembered, and the hotkey that is
        // declared twice is refused when the script loads.
        let spelling = the_name.spelling.clone();
        self.hotkeys.push(TheHotkeyOfTheScript {
            name: the_name,
            condition: self.the_condition_of_the_hot_if.clone(),
            line,
        });
        Ok(Node::HotkeyDefinition {
            name: spelling,
            body,
            on_the_line,
            line,
        })
    }

    /// Whether the line is the line of a hotkey of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// two colons are what says so. The line of a command is not the line
    /// of a hotkey: the `if (1) :: {` is the `if` of the v1, and the `x :=
    /// 1 :: y := 2` is the assignment of the v1.
    pub(super) fn the_line_carries_a_hotkey(&self) -> bool {
        self.the_line_at_carries_a_hotkey(self.statement_start)
    }

    /// Whether the line that begins at this place is the line of a hotkey.
    pub(super) fn the_line_at_carries_a_hotkey(&self, at_the_line: usize) -> bool {
        let Some(at) = self.the_place_of_the_two_colons(at_the_line) else {
            return false;
        };
        // The name of the hotkey is not empty.
        if at == at_the_line {
            return false;
        }
        // The line of a command is the line of the command.
        let token = &self.tokens[at_the_line];
        if token.kind == TokenKind::Name {
            let name = token.value.to_lowercase();
            // The name of a command of the v1.
            if matches!(name.as_str(), "gosub" | "goto")
                || crate::v1::is_the_name_of_a_command(&name)
            {
                return false;
            }
            // The name that is followed by the assign sign is the name of
            // a variable, and the line is an assignment.
            if let Some(next) = self.tokens.get(at_the_line + 1)
                && (next.value == ":=" || next.value == "=") {
                    return false;
                }
        }
        true
    }

    /// Whether the line that comes next is the line of a hotkey of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// line of a hotkey is the line of the hotkey, and not the continuation
    /// of the expression that comes before it. The expression of the v1 goes
    /// on at the next line when the next line begins with an operator.
    pub(super) fn the_next_line_carries_a_hotkey(&self) -> bool {
        // The place of the line that comes next.
        let mut at = self.position;
        while at < self.tokens.len() && self.tokens[at].kind == TokenKind::Newline {
            at += 1;
        }
        // The v1: the line of a hotkey is the line of the hotkey, and not
        // the continuation of the expression that comes before it. The
        // expression of the v1 goes on at the next line when the next line
        // begins with an operator.
        if self.dialect.policy().parser.the_hotkeys_are_labels && self.the_line_at_carries_a_hotkey(at) {
            return true;
        }
        // The v2: the hotkey is written in the line itself -- `^k::action` --
        // and the line of it is the line of the hotkey and not the
        // continuation of the expression that comes before it. The `^` of the
        // name of a hotkey is the operator of the power, and a line that
        // begins with an operator continues the expression before it.
        if self.dialect.policy().parser.the_hotkeys_are_of_the_v2
            && self.the_line_at_carries_a_hotkey_of_the_v2(at)
        {
            return true;
        }
        false
    }

    /// The place of the two colons in the line, when the line carries them.
    ///
    /// The two colons of a text are part of the text, and the two colons of
    /// a comment are part of the comment.
    pub(super) fn the_place_of_the_two_colons(&self, at_the_line: usize) -> Option<usize> {
        let mut at = at_the_line;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            if token.kind == TokenKind::Newline || token.kind == TokenKind::Eof {
                return None;
            }
            if token.kind == TokenKind::Op && token.value == "::" {
                return Some(at);
            }
            at += 1;
        }
        None
    }

    /// The action of a hotkey of the v1 that is written in one line.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// action may be a command, an assignment, a jump or a call, and the
    /// constructs of the v1 are refused with "Invalid single-line
    /// hotkey/hotstring.".
    pub(super) fn the_action_of_the_hotkey_of_the_v1(
        &mut self,
        source: &str,
    ) -> Result<Vec<Node>, SyntaxError> {
        // The constructs of the v1 are refused before they are read: the
        // `if (1) x := 1` is not a body that the v1 reads on one line, and
        // the contexts of the v1 are refused there too.
        if self.the_action_is_a_construct_of_the_v1() {
            return Err(self.error(format!(
                "Invalid single-line hotkey/hotstring.\n     Specifically: {source}"
            )));
        }
        // The action is a statement of the script.
        self.in_the_action_of_a_hotkey = true;
        let statements = self.parse_statement();
        self.in_the_action_of_a_hotkey = false;
        statements
    }

    /// Whether the action of a hotkey is a construct of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// `if`, the `while`, the `loop` and the `for` are refused in the action
    /// of a hotkey that is written in one line, and so are the contexts of
    /// the v1 -- the `ifwinactive` and the `ifequal`.
    pub(super) fn the_action_is_a_construct_of_the_v1(&self) -> bool {
        let Some(token) = self.tokens.get(self.position) else {
            return false;
        };
        if token.kind == TokenKind::Keyword {
            return matches!(
                token.value.to_lowercase().as_str(),
                "if" | "while" | "loop" | "for"
            );
        }
        if token.kind == TokenKind::Name {
            return crate::v1::the_context_of_the_v1_is_refused_in_a_hotkey(&token.value);
        }
        false
    }

}
