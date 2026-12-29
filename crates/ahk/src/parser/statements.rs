use super::*;

impl Parser {
    pub(super) fn parse_statement(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let mut statements = self.parse_the_statements_of_a_line()?;
        if self.dialect.is_the_v1() {
            self.the_collapse_of_the_line_of_the_v1(&mut statements);
        }
        Ok(statements)
    }

    /// The line of the v1 that holds an operand that is not there collapses
    /// into the first target of the line.
    ///
    /// Measured on the binary of v1.1.37.02: the statements that a comma
    /// separates on one line are not run one after the other when one of them
    /// holds an operand that is not there -- a list that holds nothing, or an
    /// item of a list that is not there. The statements that come before it
    /// run, the statement that holds it does not write its own target, and
    /// nothing that comes after it runs. The value of its expression goes into
    /// the **first** target of the line, and every operand that is not there
    /// of that expression reads the target of the statement that holds it: the
    /// `y := 5, x := () + 1` writes `y` with `x + 1`, and `x` is not written.
    /// The expression of two operands that are not there writes nothing at
    /// all -- the `y := 5, x := () + ()` leaves `y` as the first statement
    /// wrote it -- and the operands that can run still run. The target that is
    /// not the name of a variable -- an item or a property -- writes nothing
    /// either, on the side of the statement and on the side of the first
    /// target. The tree ran the statement that came after the comma.
    pub(super) fn the_collapse_of_the_line_of_the_v1(&self, statements: &mut Vec<Node>) {
        // The line is a statement and the list of v1 that follows it.
        if statements.len() != 2 {
            return;
        }
        let Node::Legacy { items, .. } = &statements[1] else {
            return;
        };
        let mut line: Vec<Node> = Vec::with_capacity(items.len() + 1);
        line.push(statements[0].clone());
        line.extend(items.iter().cloned());
        let Some(at) = line.iter().position(the_statement_of_the_v1_holds_a_hole) else {
            return;
        };
        // The operand that is not there of the parser -- the `1 +` -- is not
        // carried: the v1 reads the expression again with the operand in it,
        // and the tree keeps nothing of what it read.
        if the_statement_of_the_v1_holds_the_operand_that_is_not_there(&line[at]) {
            return;
        }
        let Some(value) = the_value_of_the_statement_of_the_v1(&line[at]) else {
            return;
        };
        let line_number = line[at].line();
        let target = the_name_of_the_target_of_the_statement_of_the_v1(&line[at]);
        let first = the_name_of_the_target_of_the_statement_of_the_v1(&line[0]);
        let mut collapsed: Vec<Node> = line[..at].to_vec();
        if the_count_of_the_holes_of_the_v1(value) == 1
            && let (Some(target), Some(first)) = (target, first)
        {
            collapsed.push(Node::Assign {
                name: first.to_string(),
                op: AssignOp::Set,
                value: Box::new(the_expression_with_the_hole_of_the_v1(
                    value,
                    target,
                    line_number,
                )),
                line: line_number,
            });
        } else {
            // The statement that holds the operand that is not there does not
            // write its own target: the expression is evaluated, and the value
            // of it is thrown away.
            collapsed.push(Node::Expression {
                value: Box::new(value.clone()),
                line: line_number,
            });
        }
        *statements = collapsed;
    }

    pub(super) fn parse_the_statements_of_a_line(&mut self) -> Result<Vec<Node>, SyntaxError> {
        self.with_recursion_depth(|this| this.parse_the_statements_of_a_line_inner())
    }

    fn parse_the_statements_of_a_line_inner(&mut self) -> Result<Vec<Node>, SyntaxError> {
        // The statement begins here, and a token that cannot be there
        // names it.
        self.statement_start = self.position;
        let (tok_kind, tok_line, tok_column, tok_is_close_brace, tok_is_struct_name) = {
            let token = self.peek();
            (
                token.kind,
                token.line,
                token.column,
                token.kind == TokenKind::Op && token.value == "}",
                token.kind == TokenKind::Name && token.value.eq_ignore_ascii_case("struct"),
            )
        };
        // Measured on the binary of v1.1.37.02: the v1 does not refuse a brace
        // that closes nothing at once. It reads the rest of the line as a
        // statement and the lines that come after it, and it reports the
        // `Unexpected "}"` only when nothing else refuses the load.
        if tok_is_close_brace && self.dialect.the_stray_brace_waits_for_the_rest_of_the_load() {
            if self.the_stray_brace.is_none() {
                self.the_stray_brace = Some(SyntaxError {
                    message: "Unexpected \"}\"".to_string(),
                    line: tok_line,
                    column: tok_column,
                });
            }
            self.position += 1;
            // The brace alone on its line leaves nothing to read: the load
            // goes on with the line that comes next.
            if self.peek().kind == TokenKind::Newline || self.peek().kind == TokenKind::Eof {
                return Ok(Vec::new());
            }
            // The rest of the line is a statement of its own, and the text
            // that a refusal of it names is the rest of the line.
            let (rest_line, rest_column) = {
                let rest = self.peek();
                (rest.line, rest.column)
            };
            self.the_rest_of_the_line = Some((rest_line, rest_column));
            return self.parse_statement();
        }
        if let Some(refusal) = self.the_refusal_of_a_line_that_begins_with_a_closing_bracket() {
            return Err(refusal);
        }
        // A struct of the v2.1 is declared with `struct` -- a name, not a
        // reserved word -- followed by the name of the struct and its body.
        // The word keeps its use as a name everywhere else: `struct := 5`
        // assigns a variable, measured on the binary of v2.1-alpha.39.
        if tok_is_struct_name
            && self.dialect.policy().parser.the_struct_keyword_is_known
            && self.a_class_declaration_comes_next()
        {
            return Ok(vec![self.parse_class()?]);
        }
        if tok_kind == TokenKind::Directive {
            return Ok(vec![self.parse_directive()?]);
        }
        // Measured on the binary of v1.1.37.02: the hotstring of
        // the v1 is a statement, and the line is the hotstring.
        if self.dialect.policy().parser.hotstrings_are_statements && self.the_line_carries_a_hotstring_of_the_v1() {
            return Ok(vec![self.parse_the_hotstring_of_the_v1()?]);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // hotkey of the v1 is a line of its own, and the two colons that
        // separate the name of it from the action are what says so.
        if self.dialect.policy().parser.the_hotkeys_are_labels
            && !self.in_the_action_of_a_hotkey
            && self.the_line_carries_a_hotkey()
        {
            return Ok(vec![self.parse_the_hotkey_of_the_v1()?]);
        }
        // Measured on the binary of v2.0.19: the hotkey of the
        // v2 is a line whose name is followed by two colons, and the action of
        // it is the statement of the line or the block that comes after it.
        // The line that begins with the two colons is a hotstring.
        if self.dialect.policy().parser.the_hotkeys_are_of_the_v2 && !self.in_the_action_of_a_hotkey {
            if self.dialect.policy().parser.the_hotstrings_are_of_the_v2
                && self.the_line_carries_a_hotstring_of_the_v2()
            {
                return Ok(vec![self.parse_the_hotstring_of_the_v2()?]);
            }
            if self.the_line_carries_a_hotkey_of_the_v2() {
                return Ok(vec![self.parse_the_hotkey_of_the_v2()?]);
            }
        }
        if tok_kind == TokenKind::Keyword {
            let token = self.peek().clone();
            let word = token.value.to_lowercase();
            // Measured on the binary of v1.1.37.02: the `else`
            // of the v1 is a command of its own, and the parser of the v2
            // does not take it.
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the words of the v1 may be the name of a variable: the
            // `while := 5` writes the variable "while", and the `else := 2`
            // writes the variable "else". The `if` is a command of the v1,
            // and the values are not the name of a variable.
            if self.dialect.the_words_may_be_the_name_of_a_variable() {
                let (is_keyword_label, is_v1_break_assign) =
                    match self.tokens.get(self.position + 1) {
                        Some(after) if after.kind == TokenKind::Op => (
                            after.value == ":"
                                && !after.spaced
                                && (self.dialect.is_the_v1() || word == "return"),
                            self.dialect.is_the_v1()
                                && matches!(word.as_str(), "break" | "continue")
                                && matches!(after.value.as_str(), "=" | ":="),
                        ),
                        _ => (false, false),
                    };
                if is_keyword_label
                    && let Some(label) = self.parse_label()?
                {
                    return Ok(vec![label]);
                }
                if is_v1_break_assign
                    || (!matches!(
                        word.as_str(),
                        "if" | "while"
                            | "for"
                            | "loop"
                            | "switch"
                            | "try"
                            | "catch"
                            | "finally"
                            | "else"
                    ) && self.the_word_is_the_name_of_a_function())
                {
                    return self.parse_name_statement();
                }
                if self.the_word_is_the_name_of_a_variable() {
                    match word.as_str() {
                        "true" | "false" => {
                            return Err(SyntaxError {
                                message: format!(
                                    "Not allowed as an output variable.\n     Specifically: {}",
                                    token.value
                                ),
                                line: token.line,
                                column: token.column,
                            });
                        }
                        "if" => {}
                        _ => return self.parse_name_statement(),
                    }
                }
            } else if self.the_word_is_the_name_of_a_variable() {
                // Measured on the binary of v2.0.19: the word that
                // is the name of a variable refuses with the reason of the word,
                // and the reason does not depend on the place where the word is.
                if let Some(refusal) = crate::lexer::the_refusal_of_a_word(&word) {
                    // The v2.1 makes `Throw` a function, and a function is a
                    // name in an expression. The word at the head of a
                    // statement is still the throw statement: that path is
                    // taken before this one.
                    let the_function_of_the_dialect = word == "throw"
                        && self.dialect.policy().parser.a_throw_may_be_a_function;
                    // Measured on the binary of v2.0.19: the
                    // name of a function of the machine and the name of a
                    // class of the dialect are refused when they are the
                    // output variable of an assignment, and the refusal
                    // waits for the end of the parse: the scope of the
                    // assignment says whether the name is a global one.
                    if !matches!(refusal, TheRefusal::Func | TheRefusal::Class)
                        && !the_function_of_the_dialect
                    {
                        return Err(self.the_error_of_the_refusal(refusal, &token));
                    }
                }
            }
            if self.dialect.the_command_is_the_else(&word) {
                return self.the_else_of_the_v1(token);
            }
            // Measured on the binary of v2.0.19: the name of a
            // function may not be a word that the language reserves, and the
            // refusal names the function. The words that the v2 does not
            // reserve are names, and the words that begin a construct are
            // the construct and not a name.
            if self.the_word_is_the_name_of_a_function() {
                if self.dialect.is_the_v1() && matches!(word.as_str(), "true" | "false") {
                    return self.parse_name_statement();
                }
                match crate::lexer::the_refusal_of_a_word(&word) {
                    Some(TheRefusal::Syntax) | Some(TheRefusal::Future) => {
                        return Err(SyntaxError {
                            message: format!(
                                "The following reserved word must not be used as a function name:\n{:?}",
                                token.value
                            ),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    Some(TheRefusal::Class) => {
                        return Err(SyntaxError {
                            message: "This function declaration conflicts with an existing Class.\n     Specifically: Class".to_string(),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    Some(TheRefusal::Variable)
                        if matches!(word.as_str(), "static" | "global" | "local") =>
                    {
                        return Err(SyntaxError {
                            message: format!(
                                "The following reserved word must not be used as a function name:\n{:?}",
                                token.value
                            ),
                            line: token.line,
                            column: token.column,
                        });
                    }
                    // The `until` and the `catch` are not the head of a
                    // statement in v2, and the `ExitApp` is a function of the
                    // machine: the three of them may be the name of a
                    // function of the script.
                    Some(TheRefusal::Variable) if matches!(word.as_str(), "until" | "catch") => {
                        return self.parse_name_statement();
                    }
                    Some(TheRefusal::Func) => {
                        if let Some(after) = self.tokens.get(self.position + 1)
                            && after.kind == TokenKind::Op
                            && after.value == ":"
                            && !after.spaced
                            && self
                                .tokens
                                .get(self.position + 2)
                                .is_none_or(|t| {
                                    matches!(t.kind, TokenKind::Newline | TokenKind::Eof)
                                })
                            && let Some(label) = self.parse_label()?
                        {
                            return Ok(vec![label]);
                        }
                        return self.parse_name_statement();
                    }
                    _ => {}
                }
            }
            let (is_keyword_label, is_v1_break_assign) =
                match self.tokens.get(self.position + 1) {
                    Some(after) if after.kind == TokenKind::Op => (
                        after.value == ":"
                            && !after.spaced
                            && (self.dialect.is_the_v1()
                                || word == "return"
                                || (!matches!(
                                    word.as_str(),
                                    "if" | "while"
                                        | "for"
                                        | "loop"
                                        | "switch"
                                        | "try"
                                        | "catch"
                                        | "finally"
                                        | "else"
                                ) && self
                                    .tokens
                                    .get(self.position + 2)
                                    .is_none_or(|t| {
                                        matches!(t.kind, TokenKind::Newline | TokenKind::Eof)
                                    }))),
                        self.dialect.is_the_v1()
                            && matches!(word.as_str(), "break" | "continue")
                            && matches!(after.value.as_str(), "=" | ":="),
                    ),
                    _ => (false, false),
                };
            if is_keyword_label
                && let Some(label) = self.parse_label()?
            {
                return Ok(vec![label]);
            }
            if is_v1_break_assign {
                return self.parse_name_statement();
            }
            match word.as_str() {
                "if" => return Ok(vec![self.parse_if()?]),
                "switch" => return Ok(vec![self.parse_switch()?]),
                "while" => return Ok(vec![self.parse_while()?]),
                "loop" => return Ok(vec![self.parse_loop()?]),
                "for" => return Ok(vec![self.parse_for()?]),
                "break" => {
                    self.next();
                    if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
                        self.next();
                    }
                    let level = self.the_level_of_the_break_or_the_continue()?;
                    // Measured on the binary of v2.0.19: the v2
                    // takes the parenthesis of a break and of a continue, and
                    // it ignores what is inside it.
                    self.the_parenthesis_that_is_ignored();
                    self.end_of_statement()?;
                    self.the_loop_of_the_break_or_the_continue(token.line, token.column, level)?;
                    return Ok(vec![Node::Break {
                        line: token.line,
                        level,
                    }]);
                }
                "continue" => {
                    self.next();
                    if self.dialect.policy().parser.legacy_commands && self.at_op(&[","]) {
                        self.next();
                    }
                    let level = self.the_level_of_the_break_or_the_continue()?;
                    self.the_parenthesis_that_is_ignored();
                    self.end_of_statement()?;
                    self.the_loop_of_the_break_or_the_continue(token.line, token.column, level)?;
                    return Ok(vec![Node::Continue {
                        line: token.line,
                        level,
                    }]);
                }
                "class" => {
                    // Measured on the binary of v2.0.19: the
                    // name of a class of the dialect may be the name of a
                    // variable, and the refusal of the global one waits for
                    // the end of the parse.
                    if self.the_word_is_the_name_of_a_variable() {
                        return self.parse_name_statement();
                    }
                    // Measured on the binary of v2.0.19: the
                    // word `class` is the keyword of a class declaration and
                    // the name of a class type of the dialect, and the two
                    // are told apart by what follows: a name makes a
                    // declaration -- `class Foo { }` and `Class Foo { }` are
                    // both of them -- and anything else makes a call of the
                    // class. The call of the `Class` with an argument is
                    // refused at the run, and not at the load.
                    if self.a_class_declaration_comes_next() {
                        return Ok(vec![self.parse_class()?]);
                    }
                    // Measured on the binary of AutoHotkey v1.1.37.02 the v1 refuses the word alone with "This
                    // line does not contain a recognized action.\n
                    // Specifically: class", and the word is a variable when
                    // it is assigned.
                    if !self.dialect.the_word_class_alone_holds_an_action() {
                        return Err(self.the_line_holds_no_action(token.line));
                    }
                    let keyword = self.next();
                    let mut arguments = Vec::new();
                    if self.at_op(&["("]) && !self.peek().spaced {
                        self.next();
                        arguments = self.parse_arguments()?;
                        self.expect_op(")")?;
                    }
                    self.end_of_statement()?;
                    self.the_call_of_the_v2_is_recorded(&keyword.value, &arguments, keyword.line);
                    return Ok(vec![Node::Call {
                        name: keyword.value.clone(),
                        arguments,
                        line: keyword.line,
                    }]);
                }
                "else" | "catch" | "finally" => {
                    // Measured on the binary of v2.0.33: a body
                    // that has no head is a load error, and it says so with
                    // the word it found. v2.0.19 let the line pass and ran
                    // nothing, which the changelog of v2.0.20 records as a
                    // fix: "Fixed erroneous `Else` placement to raise an
                    // error, not crash on load."
                    //
                    // The legitimate forms never reach this arm: the `if`
                    // takes its own `else`, and the `try` takes the `catch`,
                    // the `else` and the `finally` that belong to it. What is
                    // here is the word on its own.
                    let token = self.peek().clone();
                    let kind = if token.value.eq_ignore_ascii_case("catch") {
                        "Catch"
                    } else if token.value.eq_ignore_ascii_case("finally") {
                        "Finally"
                    } else {
                        "Else"
                    };
                    return Err(SyntaxError {
                        message: self.dialect.the_refusal_of_a_body_without_a_head(kind),
                        line: token.line,
                        column: token.column,
                    });
                }
                "try" => return Ok(vec![self.parse_try()?]),
                "goto" => {
                    if self.dialect.is_the_v1() && self.the_parenthesis_is_glued_to_the_word() {
                        return self.parse_name_statement();
                    }
                    return Ok(vec![self.parse_goto()?]);
                }
                "global" => return Ok(vec![self.parse_declaration(DeclareKind::Global)?]),
                "local" => return Ok(vec![self.parse_declaration(DeclareKind::Local)?]),
                // Measured on the binary of v2.0.19: the
                // `static` is the third kind of declaration of v2, and it
                // is a statement of its own.
                "static" => {
                    // Measured on v2 / v2.1: a nested function inside a
                    // function or method may be declared `static f(...) { ... }`
                    // or `static f(...) => ...`.
                    if !self.dialect.is_the_v1()
                        && self.in_function
                        && self
                            .tokens
                            .get(self.position + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Name | TokenKind::Keyword))
                        && self
                            .tokens
                            .get(self.position + 2)
                            .is_some_and(|t| t.kind == TokenKind::Op && t.value == "(")
                        && self.a_definition_follows_at(self.position + 2)
                    {
                        self.next(); // consume `static`
                        let name_token = self.next();
                        self.next(); // consume `(`
                        return self.parse_a_function_definition(name_token, false, false);
                    }
                    return Ok(vec![self.parse_declaration(DeclareKind::Static)?]);
                }
                "throw" => return Ok(vec![self.parse_throw()?]),
                "super" => return self.parse_super_statement(),
                "return" => return Ok(vec![self.parse_return()?]),
                "exitapp" => {
                    // Measured on the binary of v1.1.37.02: the `ExitApp`
                    // of the v1 is a command, and the code that the script
                    // leaves is its parameter: the `ExitApp, 1` leaves the
                    // code one and the `ExitApp, 0x10` leaves the code
                    // sixteen. The v2 has the `ExitApp` as a function of
                    // the machine, and the call of it takes its
                    // parentheses.
                    if self.dialect.is_the_v1() {
                        let token = self.next();
                        return Ok(vec![self.parse_legacy_call_statement(token)?]);
                    }
                    // Measured on the binary of v2.0.19: the
                    // `ExitApp` is a function of the machine and not a word
                    // of the dialect, and its name may be the name of a
                    // variable. The refusal of the global one waits for the
                    // end of the parse.
                    //
                    // Measured on the binary of v2.0.19: the
                    // call of it takes its parentheses -- `ExitApp()` and
                    // `ExitApp(3)` are calls of the function, and the empty
                    // pair is not the syntax error of a group.
                    if self.the_word_is_the_name_of_a_variable()
                        || self
                            .tokens
                            .get(self.position + 1)
                            .map(|next| {
                                next.kind == TokenKind::Op && next.value == "(" && !next.spaced
                            })
                            .unwrap_or(false)
                    {
                        return self.parse_name_statement();
                    }
                    return Ok(vec![self.parse_exitapp()?]);
                }
                "until" => {
                    // Measured on the binary of v2.0.19: the
                    // `until` is a word of the dialect and it is reserved:
                    // it may not be the name of a variable, and the name of
                    // the check is above. The bare word wants a condition,
                    // and the binary crashes when it has one, so the tree
                    // refuses it there.
                    let token = self.next();
                    if self.at_end_of_statement() {
                        return Err(self.error(format!(
                            "\"{}\" requires at least 1 parameter.\n     Specifically: {}",
                            self.dialect
                                .the_name_of_the_word_that_wants_a_parameter("until"),
                            the_source_of_the_line(self, token.line)
                        )));
                    }
                    // Measured on the binary of AutoHotkey v1.1.37.02 the `until` of the v1 is the condition of
                    // the loop whose body is the statement before it, and the
                    // one that no loop takes is refused when the load is
                    // over.
                    if let Some(refusal) = self.dialect.the_refusal_of_the_until_that_has_no_loop()
                    {
                        let condition = self.the_expression_of_a_statement()?;
                        // Measured on the binary of AutoHotkey v1.1.37.02 the parameter of the `until` is the rest
                        // of the line, and the brace that comes after it is
                        // refused at the parse: the error of the line wins
                        // over the refusal of the load.
                        self.end_of_statement()?;
                        self.untils_without_a_loop
                            .push((refusal, token.line, token.column));
                        return Ok(vec![Node::Expression {
                            value: Box::new(condition),
                            line: token.line,
                        }]);
                    }
                    return Err(SyntaxError {
                        message: "Unexpected \"Until\"".to_string(),
                        line: token.line,
                        column: token.column,
                    });
                }
                "true" | "false" if !self.dialect.is_the_v1() => {
                    let value = self.parse_expression()?;
                    let legacy = self.the_legacy_list()?;
                    self.end_of_statement()?;
                    let mut statements = vec![Node::Expression {
                        value: Box::new(value),
                        line: token.line,
                    }];
                    statements.extend(legacy);
                    return Ok(statements);
                }
                _ => {
                    // Measured on the binary of v2.0.19: the
                    // words that may not be the name of a variable say so.
                    if self
                        .dialect
                        .the_line_that_begins_with_the_word_holds_no_action(&word)
                    {
                        return Err(self.the_line_holds_no_action(token.line));
                    }
                    if self.the_word_may_not_be_a_name() {
                        if self.the_word_is_the_name_of_a_variable() {
                            return Err(
                                self.the_error_of_the_reserved_word_as_a_name(self.position)
                            );
                        }
                        // The word `not` is the operator of the negation when
                        // an operand follows it, and the v2 takes the script.
                        if !(word == "not" && self.an_operand_follows_the_word()) {
                            return Err(
                                self.the_error_of_the_reserved_word_as_a_call(self.position)
                            );
                        }
                    }
                }
            }
        }
        // The label of the line comes before anything else: a line that is
        // a label is a label, and not an expression.
        if let Some(label) = self.parse_label()? {
            return Ok(vec![label]);
        }
        let token = self.peek().clone();
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // number that comes first may be the name of a variable of the v1.
        if token.kind == TokenKind::Name || self.the_number_is_the_name_of_a_variable(&token) {
            // The number that opens a statement of the v1 is the name of a
            // variable, and the statement is about it.
            self.the_number_becomes_the_name_of_a_variable(self.position);
            // Measured on the binary of v2.0.19: the hash and
            // the semicolon that are glued to the name that opens the
            // statement are a part of it, and the statement holds no action:
            // the whole line is named.
            if self.the_illegal_character_is_glued_to_the_name_that_opens() {
                return Err(self.the_line_holds_no_action(token.line));
            }
            // Measured on the binary of AutoHotkey v2.0.19: the
            // statement that begins with a member whose name is not a name
            // holds no action: the `a.'b' := 5` and the `a.'b' + 1` are
            // refused with "This line does not contain a recognized action."
            // and the whole line is named. The v1 says the same.
            if self.the_statement_begins_with_a_member_whose_name_is_not_a_name() {
                return Err(self.the_line_holds_no_action(token.line));
            }
            // Measured on the binary of v2.0.19: the operator
            // that comes after the name is the increment, and it may be a
            // statement of its own.
            if self.the_postfix_increment_is_next() {
                let value = self.parse_expression()?;
                // Measured on the binary of v1.1.37.02: the
                // increment of a built-in variable of the v1 is refused at the
                // load when the line is the increment alone: the increment
                // that is inside an expression, or the one that has
                // something after it, is accepted.
                if let Some(message) = self.the_refusal_of_the_increment(&value) {
                    return Err(self.error(message));
                }
                // Measured on the binary of v2.0.19: the comma
                // at the level of a statement separates statements -- `x++,
                // y++` runs the two increments -- and the rest of the line is
                // the list of them.
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            return self.parse_name_statement();
        }
        if token.kind == TokenKind::Op && token.value == "(" {
            // Measured on the binary of v2.0.19: a line that
            // begins with a parenthesis is an expression, and the value it
            // leaves behind is not used.
            let value = self.parse_expression()?;
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(value),
                line: token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        if token.kind == TokenKind::Op && token.value == "{" {
            // Measured on the binary of v2.0.19: the brace that
            // opens a line is a block of its own, and the statements between
            // the braces run.
            let body = self.parse_block_that_opens_a_line()?;
            return Ok(vec![Node::Block {
                body,
                line: token.line,
            }]);
        }
        if token.kind == TokenKind::Op && matches!(token.value.as_str(), "++" | "--") {
            // Measured on the binary of v2.0.19: the increment
            // may be a statement of its own.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the number that is the operand of the increment names a variable
            // of the v1: the `++0` is the increment of the variable "0".
            self.the_number_becomes_the_name_of_a_variable(self.position + 1);
            let value = self.parse_expression()?;
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(value),
                line: token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        if token.kind == TokenKind::Op && token.value == "%" {
            // In v1, a statement starting with `% ` (percent sign followed by
            // whitespace) is a forced expression statement (`% (x > 1) ? a := 1`).
            if self.dialect.is_the_v1()
                && self.tokens.get(self.position + 1).is_some_and(|next| {
                    next.spaced && !matches!(next.kind, TokenKind::Newline | TokenKind::Eof)
                })
            {
                let value = self.the_expression_of_a_statement()?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // Measured on the binary of v1.1.37.02: a legacy assignment with
            // `=` may target a dynamic variable name (`%a%%b%=Hi`, `%a%%c%=`).
            if self.dialect.policy().parser.assign_with_equal {
                let saved = self.position;
                if let Ok(Node::DynamicName { pieces, .. }) = self.parse_primary()
                    && self.at_op(&["="]) {
                        return self.parse_legacy_dynamic_assignment(pieces, token.line);
                    }
                self.position = saved;
            }
            // Measured on the binary of v2.0.19: a statement
            // that begins with a double deref is a name that the script
            // builds, and it may be written to: `%name% := 1`.
            let value = self.parse_expression()?;
            if self.at_an_assignment_operator() {
                let operator = self.next();
                let Some(op) = the_assignment_operator(&operator.value) else {
                    return Err(self.error("expected an assignment operator"));
                };
                let Node::DynamicName { pieces, .. } = value else {
                    return Err(self.error("Invalid assignment."));
                };
                let assigned = self.the_expression_of_a_statement()?;
                self.the_unset_operand_of_a_compound_assignment(op, &assigned, &operator)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::AssignDynamic {
                    name: pieces,
                    op,
                    value: Box::new(assigned),
                    line: token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: a line that
            // is a name that the script builds holds no action, and the v1
            // refuses it with the text of the line.
            //
            // The line that begins with the percent sign and that goes on is
            // a line of the same kind: the `%A% + 1` holds no action either,
            // and the refusal of it comes before the check of the names.
            //
            // The line that writes to a name that the script builds is an
            // action: the `%a% := 7` is a script that loads.
            //
            // The line that calls a function whose name the script builds is
            // an action too: the `%s_Callback%(wParam)` calls the function
            // that the name of it builds.
            //
            // The text of the tokens cannot say that the line was
            // `%A%\%B%`: the name that the script builds is not a token,
            // and the text of the line is the text of the script.
            if !self.dialect.the_dynamic_name_is_a_statement_of_its_own()
                && !matches!(
                    &value,
                    Node::Assign { .. }
                        | Node::AssignDynamic { .. }
                        | Node::AssignProperty { .. }
                        | Node::AssignIndex { .. }
                        | Node::CallDynamic { .. }
                        | Node::MethodCall { .. }
                        | Node::CallValue { .. }
                        | Node::ConcatCall { .. }
                        | Node::MethodCallByKey { .. }
                        | Node::Unary {
                            op: UnaryOp::PostIncrement
                                | UnaryOp::PostDecrement
                                | UnaryOp::PreIncrement
                                | UnaryOp::PreDecrement,
                            ..
                        }
                )
            {
                return Err(self.error(format!(
                    "This line does not contain a recognized action.\n     Specifically: {}",
                    the_raw_line_of_the_script(self, token.line)
                )));
            }
            // The name is only read, and the value it leaves behind is not
            // used.
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(value),
                line: token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        if !self.dialect.is_the_v1() && token.kind == TokenKind::Op && token.value == "!" {
            let saved_pos = self.position;
            let saved_state = self.the_state_between_the_statements();
            if let Ok(value) = self.parse_expression()
                && matches!(value, Node::Ternary { .. })
                && let Ok(legacy) = self.the_legacy_list()
                && self.end_of_statement().is_ok()
            {
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            self.the_state_between_the_statements_is_restored(&saved_state);
            self.position = saved_pos;
        }
        if token.kind == TokenKind::Op
            && !matches!(token.value.as_str(), "[" | "{" | ")" | "]" | "}")
        {
            // Measured on the binary of v2.0.19: a statement
            // that begins with an operator is a line that holds no action,
            // and the text that is named is the line itself. The operators
            // that want a word of their own are named apart.
            return Err(self.error(self.the_message_of_the_operator_at_the_start(&token)));
        }
        // Measured on the binary of v2.0.19: the number that
        // is the left side of an assignment is refused at the parse, and the
        // text it names is the number. The number that carries a point is
        // the exception: the assignment is the one that is refused, and the
        // text it names is the operator and the value. The compound
        // operators refuse the number the same way, and the point at the
        // end of the number is the dot of a member that is not there.
        if token.kind == TokenKind::Number
            && let Some(operator) = self.the_assignment_operator_after_the_number() {
                if token.value.ends_with('.') {
                    return Err(self.error(format!(
                        "This line does not contain a recognized action.\n     Specifically: {}",
                        the_source_of_the_line(self, token.line)
                    )));
                }
                if operator == ":=" && !token.value.contains('.') {
                    return Err(
                        self.error(format!("Syntax error.\n     Specifically: {}", token.value))
                    );
                }
                // The assignment is parsed, and the refusal of its left side
                // is the one of an assignment that cannot be written.
                let value = self.parse_expression()?;
                self.end_of_statement()?;
                return Ok(vec![Node::Expression {
                    value: Box::new(value),
                    line: token.line,
                }]);
            }
        // Measured on the binary of v2.0.19: the number that
        // is at the start of a statement and that is followed by a comma is
        // a call of v2 that is not written: the name of it is the number,
        // and the comma is not the space that a call wants. The number
        // that carries a point is not a name, and the line holds no
        // action.
        if token.kind == TokenKind::Number
            && !token.value.contains('.')
            && self.the_comma_is_after_the_number()
        {
            return Err(self.error(format!(
                "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )));
        }
        // Measured on the binary of v2.0.19: the token that
        // is not wanted is named, and the line of the script says where it
        // was. The brace that closes a block is the one that has no line:
        // v2 says that it is unexpected, and nothing more.
        //
        // A literal at the start of a statement is a line that holds no
        // action, and the text that is named is the line itself.
        //
        // Measured on the binary of v2.0.19: the array at
        // the start of a statement is a line that holds no action, and the
        // text that is named is the line itself.
        if token.kind == TokenKind::String
            && (self
                .tokens
                .get(self.position + 1)
                .is_some_and(|next| next.kind == TokenKind::Op && next.value == "." && !next.spaced)
                || (!self.dialect.is_the_v1()
                    && self
                        .tokens
                        .get(self.position + 1)
                        .is_some_and(|next| next.kind == TokenKind::Newline)
                    && {
                        let mut at = self.position + 2;
                        while self
                            .tokens
                            .get(at)
                            .is_some_and(|t| t.kind == TokenKind::Newline)
                        {
                            at += 1;
                        }
                        self.tokens
                            .get(at)
                            .is_some_and(|t| t.kind == TokenKind::Op && t.value == ".")
                            && self.tokens.get(at + 1).is_some_and(|n| {
                                !n.spaced && !matches!(n.kind, TokenKind::Newline | TokenKind::Eof)
                            })
                    }))
        {
            let value = self.parse_expression()?;
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(value),
                line: token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        if !self.dialect.is_the_v1() && token.kind == TokenKind::String {
            let saved_pos = self.position;
            let saved_state = self.the_state_between_the_statements();
            if let Ok(value) = self.parse_expression()
                && node_contains_active_op(&value)
                && let Ok(legacy) = self.the_legacy_list()
                && self.end_of_statement().is_ok()
            {
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            self.the_state_between_the_statements_is_restored(&saved_state);
            self.position = saved_pos;
        }
        if self.dialect.is_keysharp() && token.kind == TokenKind::Op && token.value == "[" {
            let value = self.parse_expression()?;
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(value),
                line: token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        let message = if token.kind == TokenKind::Number
            || token.kind == TokenKind::String
            || token.kind == TokenKind::UnclosedText
        {
            format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )
        } else if token.kind == TokenKind::Op && token.value == "[" {
            // Measured on the binary of v2.0.19: the array at
            // the start of a statement is a line that holds no action, and
            // the text that is named is the line itself.
            format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                the_source_of_the_line(self, token.line)
            )
        } else if token.kind == TokenKind::Op && token.value == "{" {
            // Measured on the binary of v2.0.19: a brace at
            // the start of a statement is a line that holds no action, and
            // the text that is named is the statement itself.
            let mut end = self.position;
            while end < self.tokens.len() && self.tokens[end].line == token.line {
                end += 1;
            }
            format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                the_source_of_the_tokens(self, self.position, end).trim_end()
            )
        } else if token.kind == TokenKind::Op && token.value == "}" {
            // Measured on the binary of v2.0.19: a brace that
            // is not at the start of its line names the line of the script,
            // and a brace that is alone on its line names nothing.
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 names the brace and nothing else.
            if self.the_brace_is_at_the_start_of_its_line() {
                "Unexpected \"}\"".to_string()
            } else {
                let text = the_source_of_the_line(self, token.line);
                self.the_message_of_the_closing_brace(&text)
            }
        } else if token.kind == TokenKind::Op
            && the_token_is_an_illegal_character(self.dialect, &token)
        {
            // Measured on the binary of v2.0.19: the character
            // that begins a statement is a line that holds no action, and
            // the text that is named begins at it.
            return Err(self.the_error_of_the_illegal_character(self.position, false));
        } else {
            self.the_message_of_an_unexpected_token(&token)
        };
        Err(self.error(message))
    }

    pub(super) fn end_of_statement(&mut self) -> Result<(), SyntaxError> {
        let token = self.peek().clone();
        if token.kind == TokenKind::Newline {
            self.position += 1;
            return Ok(());
        }
        if token.kind == TokenKind::Eof {
            return Ok(());
        }
        if token.kind == TokenKind::Op && token.value == "{" {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 refuses the brace that follows a value at once, and it
            // does not look for the brace that closes the literal of an
            // object: the `x := 1 {` is refused with "Unexpected "{"".
            if !self.dialect.the_brace_after_a_value_opens_a_literal() {
                return Err(SyntaxError {
                    message: "Unexpected \"{\"".to_string(),
                    line: token.line,
                    column: token.column,
                });
            }
            // Measured on the binary of v2.0.19: the brace that
            // follows a value opens the literal of an object, and not a
            // block: the literal that is not closed is a "Missing "}"", and
            // the literal that is closed is a second value in a row, and the
            // brace is the one that is not wanted. The properties inside it
            // are not read: the brace is the failure, and not them.
            self.position += 1;
            if !self.the_object_literal_is_closed() {
                // Measured on the binary of the v2.0.33 on 2026-11-26: the
                // line of the refusal of the literal that is not closed is the
                // line of the brace that opens it, and not the line where the
                // script ends.
                return Err(self.the_error_of_a_missing_bracket("}", token.line, token.column));
            }
            return Err(SyntaxError {
                message: "Unexpected \"{\"".into(),
                line: token.line,
                column: token.column,
            });
        }
        if token.kind == TokenKind::Op && token.value == "}" {
            return Ok(());
        }
        // Measured on the binary of v2.0.19: the character that is
        // not a comment and not a directive is an illegal character in an
        // expression, and the text of the expression is named.
        if token.kind == TokenKind::Op && the_token_is_an_illegal_character(self.dialect, &token) {
            return Err(self.the_error_of_the_illegal_character(self.position, true));
        }
        // Measured on the binary of v2.0.19: the reserved word
        // that is left over after an expression says what it is.
        if token.kind == TokenKind::Keyword {
            return Err(self.the_error_of_the_reserved_word(self.position));
        }
        // Measured on the binary of v2.0.19: the colon that is
        // left over after an expression is the colon of a question that is
        // not there, and it says so.
        //
        // Measured on the binary of v2.1-alpha.39: the dialect that takes the
        // mark of what may have no value says `Unexpected ":"` and no text,
        // and it says `This operator's left operand must not be unset.` with
        // the rest of the line from the colon when the value that comes
        // before the colon may have no value -- the `x := y? : 1`, the
        // `x := o.p? : 1`, the `x := f()? : 1`, the `x := (y?) : 1` and the
        // `x := unset : 1` are all refused that way.
        if token.kind == TokenKind::Op && token.value == ":" {
            if self.dialect.policy().parser.the_chain_may_be_skipped {
                if self.the_value_before_the_colon_may_be_unset(self.position) {
                    return Err(SyntaxError {
                        message: format!(
                            "This operator's left operand must not be unset.\n     Specifically: {}",
                            the_source_of_the_rest_of_the_line(self, self.position)
                        ),
                        line: token.line,
                        column: token.column,
                    });
                }
                return Err(SyntaxError {
                    message: "Unexpected \":\"".to_string(),
                    line: token.line,
                    column: token.column,
                });
            }
            return Err(SyntaxError {
                message: "A \":\" is missing its \"?\"".to_string(),
                line: token.line,
                column: token.column,
            });
        }
        // Measured on the binary of v2.0.19: the token that
        // is not wanted is named, and the line of the script says where it
        // was.
        Err(self.error(self.the_message_of_an_unexpected_token(&token)))
    }

    /// Whether the value that comes before a colon that is left over may
    /// have no value.
    ///
    /// Measured on the binary of v2.1-alpha.39: the colon that is left over
    /// after a value that may have no value is refused with "This operator's
    /// left operand must not be unset." -- the mark `?` that ends the value,
    /// the word `unset`, and a group whose last token is a mark are the three
    /// of them.
    pub(super) fn the_value_before_the_colon_may_be_unset(&self, at: usize) -> bool {
        let Some(before) = at.checked_sub(1).and_then(|index| self.tokens.get(index)) else {
            return false;
        };
        if before.kind == TokenKind::Op && before.value == "?" {
            return true;
        }
        if before.kind == TokenKind::Name && before.value.eq_ignore_ascii_case("unset") {
            return true;
        }
        if before.kind != TokenKind::Op || before.value != ")" {
            return false;
        }
        // A group: the mark may be the last token inside it.
        at.checked_sub(2)
            .and_then(|index| self.tokens.get(index))
            .is_some_and(|token| token.kind == TokenKind::Op && token.value == "?")
    }

    /// The `::` that may introduce a block. AutoHotkey writes `If (x) {` and
    /// `If x :: {`; both mean the same, and the `::` is optional here.
    pub(super) fn end_of_block(&mut self) -> Result<(), SyntaxError> {
        if self.at_op(&["::"]) {
            self.position += 1;
        }
        Ok(())
    }

    /// Whether the token that comes next may be the name of a class.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the v1
    /// takes the name of a class as it is written, and a word of the language
    /// is a name of it: the `class if` is a class, and the `new if` makes an
    /// instance of it.
    pub(super) fn a_class_name_may_come_next(&self) -> bool {
        let kind = self.peek().kind;
        kind == TokenKind::Name
            || (kind == TokenKind::Keyword
                && self
                    .dialect
                    .the_name_of_a_class_may_be_a_word_of_the_language())
    }

    /// Whether the number that comes first is the name of a variable.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// names of the v1 may begin with a number, and the number alone is the
    /// name of a variable: the `0 := 9` writes the variable "0", and the
    /// `0 = 9` writes it too. The text of the number is the name of it, and a
    /// point is not a part of a name: the `0.0 := 5` is refused with "The
    /// following variable name contains an illegal character: \"0.0\"".
    pub(super) fn the_number_is_the_name_of_a_variable(&self, token: &Token) -> bool {
        self.dialect.the_numbers_may_be_names() && token.kind == TokenKind::Number
    }

    /// The number at this place becomes the name of a variable of the v1.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the
    /// number that opens a statement of the v1 is the name of a variable: the
    /// `0 := 9` writes the variable "0", the `0++` is the increment of it, and
    /// the `0` alone is a line that holds no action. The number is a name
    /// only where the statement may write: inside an expression the number is
    /// a number, and the `x := 0 + 3` is the sum of two numbers.
    pub(super) fn the_number_becomes_the_name_of_a_variable(&mut self, at: usize) {
        if !self.dialect.the_numbers_may_be_names() {
            return;
        }
        if self
            .tokens
            .get(at)
            .map(|token| token.kind == TokenKind::Number)
            .unwrap_or(false)
        {
            self.tokens[at].kind = TokenKind::Name;
        }
    }

    /// A function definition, after the name was read and the parenthesis
    /// of the parameters is next. The anonymous definition of the v2.1
    /// calls this with a name the script never wrote. A macro of the AHK_H
    /// is the same definition behind the `macro ` prefix.
    pub(super) fn parse_a_function_definition(
        &mut self,
        name_token: Token,
        inside_a_group: bool,
        is_macro: bool,
    ) -> Result<Vec<Node>, SyntaxError> {
                // Measured on the binary of v2.0.33: `IsSet` is a reserved
                // word in v2 and may not be used as a function name.
                if !self.dialect.is_the_v1() && name_token.value.eq_ignore_ascii_case("isset") {
                    return Err(SyntaxError {
                        message: format!(
                            "The following reserved word must not be used as a function name:\n{:?}",
                            name_token.value
                        ),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                // Measured on the binary of v1.1.37.02: the name of a function
                // of the v1 may not be longer than 253 characters, and the
                // refusal names the head of the definition -- the name and the
                // list of the parameters, the `<254>(a)` is named
                // `<254>(a)`. The name of a parameter may not be longer
                // either, and the refusal of it names the text that goes from
                // the name of the parameter to the parenthesis that closes the
                // list: the `f(a, <254>, b)` is named `<254>, b)` and the
                // `f(<254> = 1)` is named `<254> = 1)`. The tree loaded both.
                if self.dialect.is_the_v1()
                    && let Some(open) = self.position.checked_sub(1)
                    && self.tokens.get(open).is_some_and(|token| {
                        token.kind == TokenKind::Op && token.value == "("
                    })
                    && let Some(close) = self.the_place_of_the_parenthesis_that_closes(open)
                {
                    if the_refusal_of_the_length_of_a_name(&name_token.value).is_some() {
                        return Err(SyntaxError {
                            message: format!(
                                "Function name too long.\n     Specifically: {}{}",
                                name_token.value,
                                the_source_of_the_tokens(self, open, close + 1)
                            ),
                            line: name_token.line,
                            column: name_token.column,
                        });
                    }
                    if let Some(at) =
                        self.the_place_of_a_parameter_whose_name_is_too_long(open, close)
                    {
                        return Err(SyntaxError {
                            message: format!(
                                "Variable name too long.\n     Specifically: {}",
                                the_source_of_the_tokens(self, at, close + 1)
                            ),
                            line: self.tokens[at].line,
                            column: self.tokens[at].column,
                        });
                    }
                }
                // The default of a parameter is an expression, and the
                // expression that holds the operator of a literal text is
                // the list of the parameters.
                self.the_expression_begins();
                let parameters = self.parse_parameters()?;
                self.expect_op(")")?;
                self.the_expression_is_done(self.position, false)?;
                let at_the_top = self.parameters.is_empty();
                self.scope_of_the_functions
                    .push(name_token.value.to_lowercase());
                self.record_scope_locals(
                    self.scope_of_the_functions.clone(),
                    &parameters,
                    &Declarations::default(),
                    &[],
                );
                self.parameters.push(
                    parameters
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .collect(),
                );
                self.assignments.push(Vec::new());
                self.nested_functions.push(BTreeMap::new());
                self.catch_classes.push(Vec::new());
                // v2.0.33 / v2.1-alpha.40: nested functions cannot use `super` from an enclosing class.
                let was_in_a_function = self.in_function;
                let was_in_class = self.in_class;
                self.in_function = true;
                self.in_class = false;
                // Measured on the binary of v2.0.19: the body of
                // a function may be an expression, and the fat arrow is what
                // says so: `f(a) => a + 1` is a function that answers the
                // expression of it.
                let outer_bracket = self.expected_bracket;
                let outer_comma = self.the_comma_ends_the_value;
                let outer_header = self.in_block_header;
                self.expected_bracket = None;
                self.the_comma_ends_the_value = false;
                self.in_block_header = false;
                let parsed_body = if self.the_fat_arrow_comes_next() {
                    self.the_body_of_a_fat_arrow(name_token.line, inside_a_group)
                        .map(|body| (body, name_token.line))
                } else {
                    self.the_body_of_a_scope("function", name_token.line)
                };
                self.expected_bracket = outer_bracket;
                self.the_comma_ends_the_value = outer_comma;
                self.in_block_header = outer_header;
                self.in_function = was_in_a_function;
                self.in_class = was_in_class;
                let (body, body_line) = parsed_body?;
                // The scope of the body is the chain of the names of the
                // functions that are around it: the call of a function that is
                // written inside this one sees it only from here.
                self.check_the_labels(&body)?;
                let assignments = core::mem::take(
                    self.assignments
                        .last_mut()
                        .expect("the list of the assignments"),
                );
                self.assignments.pop();
                let nested = self.nested_functions.pop().unwrap_or_default();
                let catch_refs = self.catch_classes.pop().unwrap_or_default();
                self.parameters.pop();
                let declarations = the_declarations_of_a_body(&body, self.dialect)?;
                self.record_scope_locals(
                    self.scope_of_the_functions.clone(),
                    &parameters,
                    &declarations,
                    &assignments,
                );
                self.scope_of_the_functions.pop();
                if is_macro && (!declarations.globals.is_empty() || !declarations.statics.is_empty())
                {
                    // The page of the fork: "Global and static variables are
                    // not supported in macros."
                    return Err(SyntaxError {
                        message: "A macro does not support global or static variables."
                            .to_string(),
                        line: name_token.line,
                        column: name_token.column,
                    });
                }
                self.check_nested_function_assignments(&nested, &assignments)?;
                self.finish_catch_classes(
                    catch_refs,
                    &declarations,
                    &parameters,
                    &assignments,
                    &nested,
                )?;
                // The assignments of the function that live in the scope of
                // the script are the ones of the names it declares global, or
                // any non-local / non-static / non-parameter assignment in an
                // assume-global function (`global` alone). Non-local
                // assignments in a nested function also propagate to the
                // enclosing scope so assignments to sibling or self nested
                // functions are caught there.
                for assignment in assignments {
                    let key = assignment.name.to_lowercase();
                    let is_local_or_param = declarations.locals.contains(&key)
                        || declarations.statics.contains(&key)
                        || parameters
                            .iter()
                            .any(|p| p.name.eq_ignore_ascii_case(&assignment.name));
                    let is_global = declarations.globals.contains(&key)
                        || (declarations.assume_global && !is_local_or_param);
                    if is_global {
                        if let Some(top) = self.assignments.first_mut() {
                            top.push(assignment);
                        }
                    } else if !at_the_top && !is_local_or_param
                        && let Some(parent) = self.assignments.last_mut() {
                            parent.push(assignment);
                        }
                }
                if at_the_top {
                    self.the_name_is_declared_twice(
                        &name_token.value,
                        false,
                        name_token.line,
                        name_token.column,
                    )?;
                    let fn_key = name_token.value.to_lowercase();
                    self.module_declarations
                        .insert((self.current_module.clone(), false, fn_key.clone()));
                    if self.current_module == "__main" {
                        self.functions
                            .insert(fn_key.clone(), name_token.value.clone());
                        // The v1 refuses the call of a function at the load, and
                        // the number of the arguments is one of the things that it
                        // refuses there: the least number is the one of the
                        // parameters that have no default, and the most is the
                        // number of them.
                        self.arities
                            .insert(fn_key, the_arity_of_the_parameters(&parameters));
                    } else {
                        self.module_arities.insert(
                            (self.current_module.clone(), fn_key),
                            the_arity_of_the_parameters(&parameters),
                        );
                    }
                } else {
                    if let Some(enclosing) = self.nested_functions.last_mut() {
                        enclosing
                            .entry(name_token.value.to_lowercase())
                            .or_insert_with(|| name_token.value.clone());
                    }
                    // Measured on the binary of the v2.0.33: the arity of a
                    // function that is written inside another one is known
                    // too, and the scope of it is the chain of the names of
                    // the functions that hold it: the call of it sees it only
                    // from there.
                    self.arities_of_the_nested.push((
                        name_token.value.to_lowercase(),
                        self.scope_of_the_functions.clone(),
                        the_arity_of_the_parameters(&parameters),
                    ));
                }
                self.defined.insert(name_token.value.to_lowercase());
                Ok(vec![Node::FunctionDef(Box::new(FunctionDefNode {
                    name: name_token.value,
                    parameters,
                    body,
                    declarations,
                    line: name_token.line,
                    body_line,
                    is_macro,
                }))])
    }

    /// Whether a macro definition follows the `macro` token: the name of
    /// the macro, its parameters and its body.
    ///
    /// The page of the fork says that the prefix is followed by a space,
    /// and not by a tab.
    pub(super) fn a_macro_definition_follows(&self, token: &Token) -> bool {
        let Some(name) = self.tokens.get(self.position) else {
            return false;
        };
        if name.kind != TokenKind::Name {
            return false;
        }
        let Some(parenthesis) = self.tokens.get(self.position + 1) else {
            return false;
        };
        if parenthesis.kind != TokenKind::Op || parenthesis.value != "(" {
            return false;
        }
        if !self.a_definition_follows_at(self.position + 1) {
            return false;
        }
        self.the_character_after_the_token(token) == Some(' ')
    }

    /// The character that comes right after the word of this token, in the
    /// line of the script it came from.
    pub(super) fn the_character_after_the_token(&self, token: &Token) -> Option<char> {
        let line = self.lines.get(token.line.saturating_sub(1) as usize)?;
        line.chars()
            .nth((token.column.saturating_sub(1) as usize) + token.value.chars().count())
    }

    /// A statement that starts with a name: an assignment, a call, or the
    /// definition of a function.
    pub(super) fn parse_name_statement(&mut self) -> Result<Vec<Node>, SyntaxError> {
        let name_token = self.next();
        let statement_start = self.position - 1;
        // Measured on the binary of v1.1.37.02: the name of a variable of the
        // v1 may not be longer than 253 characters, and the line that begins
        // with a name that is longer holds no action: the `<254> := 5`, the
        // `<254> = 5`, the `<254> += 1`, the `<254>, 1` and the `<254>` alone
        // are refused with "This line does not contain a recognized action."
        // and the line. The call is the one that is not: the `<254>(1)` is a
        // call to a function that is not there, and the `<254>:` is a label.
        if self.dialect.is_the_v1()
            && the_refusal_of_the_length_of_a_name(&name_token.value).is_some()
            && !(self.at_op(&["("]) && !self.peek().spaced)
            && !self.at_op(&[":"])
        {
            return Err(self.the_line_holds_no_action(name_token.line));
        }
        // The `macro ` of the AHK_H: a definition behind the prefix is a
        // macro, whose body runs in the scope of the caller.
        if self.dialect.policy().lexer.carries_the_macro_keyword
            && name_token.value.eq_ignore_ascii_case("macro")
            && self.a_macro_definition_follows(&name_token)
        {
            let name_token = self.next();
            self.next(); // the parenthesis that opens the parameters
            return self.parse_a_function_definition(name_token, false, true);
        }
        // In v2.1+, `Export [Default] <declaration>` marks a module export.
        if self.dialect.policy().parser.the_struct_keyword_is_known
            && name_token.value.eq_ignore_ascii_case("export")
            && !self.at_op(&["(", ":=", "=", ".", "["])
            && !self.at_end_of_statement()
        {
            if self.peek().kind == TokenKind::Name
                && self.peek().value.eq_ignore_ascii_case("default")
            {
                self.next();
            }
            if self.peek().kind == TokenKind::Keyword
                && matches!(
                    self.peek().value.to_lowercase().as_str(),
                    "global" | "static" | "local"
                )
            {
                let kw = self.peek().clone();
                return Err(SyntaxError {
                    message: format!(
                        "The following reserved word must not be used as a variable name:\n{:?}",
                        kw.value
                    ),
                    line: kw.line,
                    column: kw.column,
                });
            }
            if self.peek().kind == TokenKind::Name
                && self
                    .tokens
                    .get(self.position + 1)
                    .is_some_and(|next| next.kind == TokenKind::Op && next.value == ",")
            {
                let mut statements = Vec::new();
                loop {
                    let var = self.next();
                    if var.kind != TokenKind::Name {
                        return Err(self.error(format!(
                            "Expected a variable name, got {:?}",
                            var.value
                        )));
                    }
                    if self.at_op(&[":="]) {
                        self.next();
                        let val = self.the_expression_of_a_statement()?;
                        statements.push(Node::Assign {
                            name: var.value,
                            op: AssignOp::Set,
                            value: Box::new(val),
                            line: var.line,
                        });
                    } else {
                        statements.push(Node::Expression {
                            value: Box::new(Node::Var {
                                name: var.value,
                                line: var.line,
                            }),
                            line: var.line,
                        });
                    }
                    if !self.at_op(&[","]) {
                        break;
                    }
                    self.next();
                }
                self.end_of_statement()?;
                return Ok(statements);
            }
            if !self.dialect.is_the_v1()
                && self.peek().kind == TokenKind::Keyword
                && self.peek().value.eq_ignore_ascii_case("class")
            {
                let mut at = self.position;
                while let Some(tok) = self.tokens.get(at)
                    && !matches!(tok.kind, TokenKind::Newline | TokenKind::Eof)
                {
                    if tok.kind == TokenKind::Op && tok.value == "{" {
                        return Err(SyntaxError {
                            message: "Unexpected \"{\"".to_string(),
                            line: tok.line,
                            column: tok.column,
                        });
                    }
                    at += 1;
                }
            }
            return self.parse_statement();
        }
        // The `Gosub` of the v1: the label is the text of the parameter,
        // and the comma after the word is the one of the command.
        if self.dialect.is_the_v1()
            && name_token.value.eq_ignore_ascii_case("gosub")
            && !(self.at_op(&["("]) && !self.peek().spaced)
        {
            if self.at_op(&[","])
                || (self.dialect.the_name_of_a_property_may_be_any_text() && self.at_op(&[":"]))
            {
                self.next();
            }
            let start = self.position;
            let mut end = start;
            while end < self.tokens.len()
                && self.tokens[end].kind != TokenKind::Newline
                && self.tokens[end].kind != TokenKind::Eof
            {
                end += 1;
            }
            let name = the_source_of_the_tokens(self, start, end).trim().to_string();
            self.position = end;
            if name.is_empty() {
                return Err(self.error(format!(
                    "\"{}\" requires at least 1 parameter.\n     Specifically: {}",
                    self.dialect
                        .the_name_of_the_word_that_wants_a_parameter("gosub"),
                    the_source_of_the_line(self, name_token.line)
                )));
            }
            self.end_of_statement()?;
            return Ok(vec![Node::Gosub {
                name,
                line: name_token.line,
            }]);
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // `new` of the v1 is a statement of its own: `new C` makes an instance
        // of the class and throws it away. The word is not reserved: a `new`
        // that no name follows is a variable of the script.
        if self.dialect.the_new_makes_an_instance()
            && name_token.value.eq_ignore_ascii_case("new")
            && self.a_class_name_may_come_next()
        {
            let instance = self.parse_new(name_token.line)?;
            let instance = self.parse_suffixes(instance, true, false)?;
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            let mut statements = vec![Node::Expression {
                value: Box::new(instance),
                line: name_token.line,
            }];
            statements.extend(legacy);
            return Ok(statements);
        }
        // Measured on the binary of v2.0.19: the name of a
        // variable that the script builds is a statement of its own, and it
        // may be written to: `MyArray%i% := 1`.
        if self.at_op(&["%"]) && !self.peek().spaced && self.derefs == 0 {
            let at_the_name = self.position - 1;
            let pieces = self.the_pieces_of_a_dynamic_name(
                name_token.value.clone(),
                at_the_name,
                name_token.line,
            )?;
            if self.dialect.policy().parser.assign_with_equal && self.at_op(&["="]) {
                return self.parse_legacy_dynamic_assignment(pieces, name_token.line);
            }
            if self.at_an_assignment_operator() {
                let operator = self.next();
                let Some(op) = the_assignment_operator(&operator.value) else {
                    return Err(self.error(format!(
                        "expected an assignment operator after {:?}",
                        name_token.value
                    )));
                };
                let value = self.the_expression_of_a_statement()?;
                self.the_unset_operand_of_a_compound_assignment(op, &value, &operator)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::AssignDynamic {
                    name: pieces,
                    op,
                    value: Box::new(value),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // The increment of the dynamic name: the `entriez%ext%++`.
            if self.at_op(&["++", "--"]) {
                let operator = self.next();
                let op = if operator.value == "++" {
                    UnaryOp::PostIncrement
                } else {
                    UnaryOp::PostDecrement
                };
                let node = Node::Unary {
                    op,
                    operand: Box::new(Node::DynamicName {
                        pieces,
                        line: name_token.line,
                    }),
                    line: name_token.line,
                };
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(node),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // The dynamic name with an item or a member: the
            // `dopt%pi%[10] := v` writes the item of the array whose name
            // the pieces build.
            if self.at_member_bracket()
                || self.at_member_dot()
                || self.the_next_line_begins_with_member_dot()
            {
                let target = Node::DynamicName {
                    pieces,
                    line: name_token.line,
                };
                self.the_expression_begins();
                let target = self.parse_suffixes(target, false, true)?;
                self.the_expression_is_done(self.position, false)?;
                if self.at_an_assignment_operator() {
                    let node = self.parse_the_assignment(target, true)?;
                    let legacy = self.the_legacy_list()?;
                    self.end_of_statement()?;
                    let mut statements = vec![node];
                    statements.extend(legacy);
                    return Ok(statements);
                }
                let value = self.the_expression_after(target)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // The dynamic call of the v1: the `Func%name%(args)` calls the
            // function whose name the pieces build.
            if self.at_op(&["("]) && !self.peek().spaced {
                self.next();
                let arguments = self.parse_arguments()?;
                self.expect_op(")")?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::CallDynamic {
                    name: pieces,
                    arguments,
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // A dynamic name followed by binary/ternary operators (e.g.
            // `typ%i%&0x4000 ? ... : ...`) is an expression statement.
            if !self.at_end_of_statement() {
                let target = Node::DynamicName {
                    pieces,
                    line: name_token.line,
                };
                let value = self.the_expression_after(target)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // A name that is only read is a statement that reads it, and the
            // value it leaves behind is not used.
            self.end_of_statement()?;
            return Ok(vec![Node::Expression {
                value: Box::new(Node::DynamicName {
                    pieces,
                    line: name_token.line,
                }),
                line: name_token.line,
            }]);
        }
        if self.at_op(&["("]) && !self.peek().spaced {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the single quote is not a text in the v1, and the symbol that
            // begins with it is an illegal character in an expression.
            if self.dialect.the_single_quote_is_not_a_text()
                && the_symbol_begins_with_the_illegal_quote(&name_token)
            {
                return Err(self.the_error_of_the_illegal_character(self.position - 1, true));
            }
            // Measured on the binary of AutoHotkey v1.1.37.02: the backslash
            // is not a letter of a name in an expression, and it is an
            // illegal character in an expression: the `f\g() {` is refused
            // with the symbol that begins at it.
            if let Some(refusal) = self.the_refusal_of_the_backslash(&name_token) {
                return Err(refusal);
            }
            self.next();
            // The name of the call is the token that comes before the
            // parenthesis, and the text of a refusal names the call.
            let at_the_name = self.position - 2;
            // `Name(a, b) { }` is a definition; `Name(a, b)` is a call. The
            // brace is what tells the two apart, and the parameters of a
            // definition are not the expressions of a call: a parameter may
            // carry a default, and it may be the one that takes the rest of
            // the arguments.
            //
            // Measured on the binary of v2.0.19: the
            // parenthesis of the list is handed over and not the token that
            // follows it -- a call whose first argument is an empty arrow
            // function, `f(() => 1)`, is a call, and the arrow must not end
            // the list of the parameters in the lookahead.
            if self.a_definition_follows_at(self.position - 1) {
                return self.parse_a_function_definition(name_token, false, false);
            }
            self.the_expression_begins();
            // The parenthesis that opens the call: the line of the refusal of
            // the call that is not closed is its line.
            let open_line = self.tokens[self.position - 1].line;
            let (arguments, missing) =
                self.the_arguments_of_a_call(&name_token.value, open_line)?;
            // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the
            // argument of `IsSet` that the dialect does not take is refused at
            // the load, and the text that the refusal names begins at the
            // `IsSet` -- a call that is a statement is refused the same way.
            if let Some(refusal) = self.the_refusal_of_the_argument_of_is_set(
                &name_token.value,
                &arguments,
                at_the_name,
            ) {
                return Err(refusal);
            }
            let arguments = self.the_names_of_the_native_call(&name_token.value, arguments);
            // Measured on the binary of v1.1.37.02: the v1
            // refuses the call of a name that is not a function at the load,
            // and a call that is a statement is a call: the `MyFunc()` is
            // refused with "Call to nonexistent function." and the text of it
            // is named.
            if self.dialect.refuses_the_call_of_a_function_at_the_load() {
                self.the_call_of_the_v1_is_recorded(
                    &name_token.value.to_lowercase(),
                    &arguments,
                    at_the_name,
                    missing,
                    true,
                    true,
                );
            }
            self.the_expression_is_done(self.position, false)?;
            // Measured on the binary of v2.0.19: the answer
            // of a call is a value, and the members of it are read the way
            // the members of any other value are: `Map().Count` is 0, and
            // the statement reads it and leaves the value behind.
            self.the_call_of_the_v2_is_recorded(&name_token.value, &arguments, name_token.line);
            let call = Node::Call {
                name: name_token.value.clone(),
                arguments,
                line: name_token.line,
            };
            let value = self.parse_suffixes(call, false, false)?;
            self.the_expression_is_done(self.position, false)?;
            // Measured on the binary of v2.0.19: the operator
            // that comes after the call is the increment, and the value of a
            // call cannot be written to.
            if self.at_op(&["++", "--"]) {
                self.next();
                return Err(self.error(format!(
                    "Invalid assignment.\n     Specifically: {}",
                    the_source_of_the_tokens(self, self.position - 1, self.position)
                )));
            }
            // Measured on the binary of v2.0.19: the member of
            // the answer of a call may be written, and the write of it is
            // refused at the run when the property is read-only. The call
            // itself is not a value that may be written, and its refusal is
            // at the load, with the text of it named.
            if self.at_an_assignment_operator() {
                let node = self.parse_the_assignment(value, true)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![node];
                statements.extend(legacy);
                return Ok(statements);
            }
            // Measured on the binary of v2.0.19: the
            // expression of a statement goes on: the operators and the
            // concatenation of v2 are a part of it, and the value of it is
            // thrown away. `f() + 1` is the sum, and `f() "a"` is the
            // concatenation.
            let value = self.the_expression_after(value)?;
            // Measured on the binary of v2.0.19: the
            // expression of a statement ends at the comma, and the rest of
            // the line is the list of v1.
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            // A call that carries a member is an expression: the statement
            // reads the member and leaves the value behind. A call alone is
            // a call, and the report names it the way it names a command.
            let statement = if matches!(&value, Node::Call { .. }) {
                value
            } else {
                Node::Expression {
                    value: Box::new(value),
                    line: name_token.line,
                }
            };
            let mut statements = vec![statement];
            statements.extend(legacy);
            return Ok(statements);
        }
        // `obj.Prop := value` and `obj[key] := value`: the left side is a
        // value and not a name. The chain of the v2.1 is one of them: the
        // `o?.p := v` writes the member of `o` when it has a value.
        if self.at_member_dot()
            || self.the_next_line_begins_with_member_dot()
            || self.at_member_bracket()
            || self.the_maybe_chain_starts_here()
        {
            // Measured on the binary of v2.0.33: `IsSet` is an intrinsic
            // operator in v2 that requires `(` immediately after it.
            if !self.dialect.is_the_v1() && name_token.value.eq_ignore_ascii_case("isset") {
                return Err(SyntaxError {
                    message: format!(
                        "Missing \"(\"\n     Specifically: {}",
                        the_source_of_the_line(self, name_token.line)
                    ),
                    line: name_token.line,
                    column: name_token.column,
                });
            }
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the name of the v1 may not carry an illegal character, and the
            // value that holds the member is a variable: the `a"b".Prop := 5`
            // is refused.
            //
            // Measured on the binary of AutoHotkey v1.1.37.02: the backslash
            // is not a letter of a name in an expression, and the value that
            // holds the member is one: the `a\b.Prop := 5` is refused with
            // the symbol that begins at the backslash.
            if let Some(refusal) = self.the_refusal_of_the_backslash(&name_token) {
                return Err(refusal);
            }
            if let Some(refusal) = self.the_refusal_of_the_name(&name_token) {
                return Err(refusal);
            }
            let target = Node::Var {
                name: name_token.value.clone(),
                line: name_token.line,
            };
            self.the_expression_begins();
            let target = self.parse_suffixes(target, false, true)?;
            self.the_expression_is_done(self.position, false)?;
            if self.dialect.is_the_v1()
                && self.peek().kind == TokenKind::Newline
                && self.the_next_line_is_a_continuation_line_of_the_v1(self.position)
            {
                self.skip_newlines();
            }
            let operator = self.peek().clone();
            // Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the
            // backslash that comes after the target is a line that holds no
            // action: the `A.B\C := 1` is refused with "This line does not
            // contain a recognized action." and the line of the script.
            //
            // The item that is the target is an expression of the v2, and the
            // complaint of the backslash is the one of the expression: the
            // `A[1]\B := 1` is refused with "Illegal character in
            // expression." and the text that begins at the backslash.
            if self.the_backslash_is_an_illegal_character()
                && operator.kind == TokenKind::Op
                && operator.value == "\\"
            {
                if matches!(target, Node::Index { .. }) {
                    return Err(self.the_error_of_the_illegal_character(self.position, true));
                }
                return Err(self.the_line_holds_no_action(name_token.line));
            }
            if operator.kind == TokenKind::Op && operator.value == "=" {
                // Measured on the binary of v1.1.37.02: the
                // equal sign of the v1 does not write a member: the line
                // holds no action, and it is named, while indexed expressions
                // `this[k] = expr` evaluate as comparisons.
                if self.dialect.policy().parser.assign_with_equal && !matches!(target, Node::Index { .. }) {
                    return Err(self.error(format!(
                        "This line does not contain a recognized action.\n     Specifically: {}",
                        the_source_of_the_line(self, name_token.line)
                    )));
                }
                // Measured on the binary of AutoHotkey v2.0.33: an indexed
                // expression followed by `=` (e.g. `p[1] = -1`) is a valid
                // comparison expression statement, whereas `x = 2` and `o.a = 2`
                // are refused as syntax errors.
                if matches!(
                    target,
                    Node::Index { .. }
                        | Node::Property {
                            name: MemberName::Dynamic(_),
                            ..
                        }
                ) || self.the_question_is_in_the_rest_of_the_line()
                {
                    return self.the_equal_with_a_question_is_an_expression(
                        statement_start,
                        name_token.line,
                    );
                }
                return Err(self.the_equal_sign_is_not_an_assignment(name_token.line));
            }
            // The table of `the_assignment_operator` is the one place that says
            // which operators write a value: a list of its own here is a list
            // that the next operator of the dialect forgets.
            let op = (operator.kind == TokenKind::Op)
                .then(|| the_assignment_operator(&operator.value))
                .flatten();
            if let Some(op) = op {
                self.next();
                let start = self.position;
                let value = self.the_expression_of_a_statement()?;
                self.the_unset_operand_of_a_compound_assignment(op, &value, &operator)?;
                let end = self.position;
                // Measured on the binary of v2.0.19: the
                // expression of a statement ends at the comma, and the rest
                // of the line is the list of v1. The write of a member is
                // a statement like any other.
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![match target {
                    Node::Property { target, name, .. } => Node::AssignProperty {
                        target,
                        name,
                        op,
                        value: Box::new(value),
                        line: name_token.line,
                    },
                    Node::Index {
                        target,
                        index,
                        also,
                        ..
                    } => Node::AssignIndex {
                        target,
                        index,
                        also,
                        op,
                        value: Box::new(value),
                        line: name_token.line,
                    },
                    Node::Call { .. }
                    | Node::MethodCall { .. }
                    | Node::CallValue { .. }
                    | Node::ConcatCall { .. }
                    | Node::MethodCallByKey { .. }
                        if self.dialect.policy().parser.assign_with_equal =>
                    {
                        // Measured on the binary of v1.1.37.02: the call
                        // whose answer is written is the default member of
                        // the object: the `Properties("x") := v` of the COM.
                        Node::AssignCall {
                            call: Box::new(target),
                            op,
                            value: Box::new(value),
                            line: name_token.line,
                        }
                    }
                    _ => {
                        // Measured on the binary of v2.0.19: the
                        // assignment of a call is refused at the load, and
                        // the operator and the value are named.
                        return Err(self.error(format!(
                            "Invalid assignment.\n     Specifically: {} {}",
                            operator.value,
                            the_source_of_the_tokens(self, start, end)
                        )));
                    }
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            // Measured on the binary of v2.0.19: the member
            // that has parentheses, and the item that is read, are
            // expressions: the operators and the concatenation of v2 are a
            // part of them, and the comma ends them. The rest of the line
            // is the list of v1, and it is evaluated.
            let value = match target {
                Node::Property { target, name, line }
                    if !(self.at_op(&["?", "??"])
                        || matches!(
                            self.peek_binary_op(),
                            Some((
                                BinaryOp::And
                                    | BinaryOp::Or
                                    | BinaryOp::Coalesce
                                    | BinaryOp::Equal
                                    | BinaryOp::StrictEqual
                                    | BinaryOp::NotEqual
                                    | BinaryOp::StrictNotEqual
                                    | BinaryOp::Greater
                                    | BinaryOp::GreaterEqual
                                    | BinaryOp::Less
                                    | BinaryOp::LessEqual
                                    | BinaryOp::RegexMatch
                                    | BinaryOp::RegexNotMatch
                                    | BinaryOp::Is
                                    | BinaryOp::BitwiseAnd
                                    | BinaryOp::BitwiseOr
                                    | BinaryOp::BitwiseXor
                                    | BinaryOp::ShiftLeft
                                    | BinaryOp::ShiftRight
                                    | BinaryOp::ShiftRightUnsigned,
                                _,
                                _
                            ))
                        )
                        || self.the_next_line_begins_with_a_binary_operator()) =>
                {
                    // Measured on the binary of v2.0.19: the
                    // member that has no parentheses is a command of v2: the
                    // rest of the line is the list of its arguments, and the
                    // comma that comes right after it with no space is not
                    // one of them. The line holds no action.
                    if self.at_op(&[","]) && !self.peek().spaced {
                        return Err(self.error(format!(
                            "This line does not contain a recognized action.\n     Specifically: {}",
                            the_source_of_the_line(self, name_token.line)
                        )));
                    }
                    // A name that is a statement is a call: `m.Method` calls
                    // the method, and the parentheses may be left out. An
                    // item is not a call: `m["a"]` reads it.
                    let arguments = self.the_parameters_of_a_command()?;
                    let legacy = self.the_legacy_list()?;
                    self.end_of_statement()?;
                    let mut statements = vec![Node::MethodCall {
                        target,
                        name,
                        arguments,
                        line,
                    }];
                    statements.extend(legacy);
                    return Ok(statements);
                }
                other => self.the_expression_after(other)?,
            };
            let legacy = self.the_legacy_list()?;
            self.end_of_statement()?;
            // A method that is called is a statement of its own, and so is
            // the item that is read. The value of an expression is a
            // statement that reads it, and throws the value away.
            let statement = match value {
                Node::MethodCall { .. } | Node::Index { .. } => value,
                other => Node::Expression {
                    value: Box::new(other),
                    line: name_token.line,
                },
            };
            let mut statements = vec![statement];
            statements.extend(legacy);
            return Ok(statements);
        }
        // A name that is neither a call nor an assignment is a call
        // statement: `Send "hello"`. The parentheses may be left out, and
        // the rest of the line is the list of the parameters.
        if self.dialect.is_the_v1()
            && self.peek().kind == TokenKind::Newline
            && self.the_next_line_is_a_continuation_line_of_the_v1(self.position)
        {
            self.skip_newlines();
        } else if !self.dialect.is_the_v1() && self.peek().kind == TokenKind::Newline {
            let mut at = self.position;
            while self
                .tokens
                .get(at)
                .is_some_and(|t| t.kind == TokenKind::Newline)
            {
                at += 1;
            }
            if self
                .tokens
                .get(at)
                .is_some_and(|t| t.kind == TokenKind::Op && the_assignment_operator(&t.value).is_some())
            {
                self.skip_newlines();
            }
        }
        let operator = self.peek().clone();
        if operator.kind == TokenKind::Op
            && (operator.value == "="
                || (operator.value == "=>" && self.dialect.policy().parser.assign_with_equal))
        {
            // Measured on the binary of v1.1.37.02: the equal
            // sign assigns in the v1: `x = 5` leaves `x` at 5.
            if self.dialect.policy().parser.assign_with_equal {
                return self.parse_legacy_assignment(name_token);
            }
            if self.the_question_is_in_the_rest_of_the_line() {
                return self.the_equal_with_a_question_is_an_expression(
                    statement_start,
                    name_token.line,
                );
            }
            return Err(self.the_equal_sign_is_not_an_assignment(name_token.line));
        }
        if (operator.kind == TokenKind::Op && (operator.value == "?" || operator.value == "??"))
            || self.the_next_line_begins_with_question()
            || (!self.dialect.policy().parser.legacy_commands
                && ((operator.kind == TokenKind::Op
                    && matches!(
                        operator.value.as_str(),
                        "==" | "!="
                            | "!=="
                            | "<"
                            | "<="
                            | ">"
                            | ">="
                            | "~="
                            | "!~="
                            | "&&"
                            | "||"
                            | "??"
                            | "?"
                            | "|"
                            | "^"
                            | "<<"
                            | ">>"
                            | ">>>"
                            | "/"
                            | "//"
                            | "**"
                    ))
                    || (operator.kind == TokenKind::Keyword
                        && matches!(
                            operator.value.to_lowercase().as_str(),
                            "and" | "or" | "is"
                        ))))
        {
            // The question or binary operator after a name makes the line an
            // expression: `title ? g.MarginY := 6 : ''`, `gui_update == 1 ? ...`.
            return self.the_equal_with_a_question_is_an_expression(
                statement_start,
                name_token.line,
            );
        }
        if operator.kind != TokenKind::Op || the_assignment_operator(&operator.value).is_none() {
            if !self.dialect.is_the_v1()
                && self.at_op(&["++", "--"])
                && self.peek().spaced
                && self
                    .tokens
                    .get(self.position + 1)
                    .is_some_and(|t| {
                        !matches!(t.kind, TokenKind::Newline | TokenKind::Eof)
                            && !(!t.spaced && matches!(t.kind, TokenKind::Name | TokenKind::Number))
                    })
            {
                let inc_op = self.next();
                let target = Node::Var {
                    name: name_token.value.clone(),
                    line: name_token.line,
                };
                if the_increment_of_the_value_is_refused(self.dialect, &target) {
                    return Err(self.error(format!(
                        "Invalid assignment.\n     Specifically: {}",
                        the_source_of_the_tokens(self, self.position - 1, self.position)
                    )));
                }
                let post = Node::Unary {
                    op: if inc_op.value == "++" {
                        UnaryOp::PostIncrement
                    } else {
                        UnaryOp::PostDecrement
                    },
                    operand: Box::new(target),
                    line: name_token.line,
                };
                let value = self.the_expression_after(post)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(statements);
            }
            if self.dialect.is_the_v1()
                && self.at_op(&["("])
                && self.peek().spaced
                && !crate::v1::is_the_name_of_a_command(&name_token.value)
            {
                let saved = self.position;
                let expr_target = Node::Var {
                    name: name_token.value.clone(),
                    line: name_token.line,
                };
                if let Ok(value) = self.the_expression_after(expr_target)
                    && let Ok(legacy) = self.the_legacy_list()
                    && self.end_of_statement().is_ok()
                {
                    let mut statements = vec![Node::Expression {
                        value: Box::new(value),
                        line: name_token.line,
                    }];
                    statements.extend(legacy);
                    return Ok(statements);
                }
                self.position = saved;
            }
            return Ok(vec![self.parse_call_statement(name_token)?]);
        }
        self.parse_assignment(name_token)
    }

    /// A call statement: a name at the start of a line, without
    /// parentheses.
    ///
    /// The v2 documentation says that the parentheses may be left out when
    /// the answer of the call is not needed and the name is written at the
    /// start of the line: the rest of the line is the list of the
    /// parameters. Every function may be written this way, and so may
    /// every function of the script.
    ///
    /// The arguments are the expressions up to the end of the statement,
    /// in the order the callee expects them.
    /// Whether a parenthesis is glued to the word that opens the statement.
    ///
    /// Measured on the binary of v1.1.37.02: the `else` that a parenthesis
    /// follows with no space is a call to the function that is named `else`,
    /// and it is not the command: the `else(something)` is refused with "Call
    /// to nonexistent function." and the text `else(something)` at the column
    /// of the word, and a script may define the function -- the `else(x) {
    /// return 1 }` loads, and the `else(1)` that comes after it is a call.
    pub(super) fn the_parenthesis_is_glued_to_the_word(&self) -> bool {
        self.tokens.get(self.position + 1).is_some_and(|token| {
            token.kind == TokenKind::Op && token.value == "(" && !token.spaced
        })
    }

    /// Whether the word `else` is the name of a variable here.
    ///
    /// Measured on the binary of v1.1.37.02: the `else` that an operator of
    /// an assignment follows is the name of a variable and not the command:
    /// the `else = 5` writes the variable "else" with the 5, and the `else :=
    /// 2` writes it with the 2. It is not the other side of an `if` either --
    /// the `if 1 { } else = 5` writes the variable and runs nothing of the
    pub(super) fn the_else_is_the_name_of_a_variable(&self) -> bool {
        let Some(next) = self.tokens.get(self.position + 1) else {
            return false;
        };
        if next.kind != TokenKind::Op {
            return false;
        }
        the_assignment_operator(&next.value).is_some()
            || (next.value == "=" && self.dialect.policy().parser.assign_with_equal)
    }

    /// The `else` of the v1 that no `if` takes.
    ///
    /// Measured on the binary of v1.1.37.02: the `else` of the v1 is a
    /// command that takes no parameter, and what comes after it is the
    /// statement of its body. The refusal of that statement is the refusal of
    /// the load, in the order of the lines -- the `else something` of a script
    /// whose next line calls a name that is no function is refused with the
    /// line that holds no action -- and the `else` itself is refused when the
    /// load is over, so that the calls of the script are checked first.
    pub(super) fn the_else_of_the_v1(&mut self, token: Token) -> Result<Vec<Node>, SyntaxError> {
        if self.the_parenthesis_is_glued_to_the_word() || self.the_else_is_the_name_of_a_variable()
        {
            // The call of a function that is named `else`, the definition of
            // it, and the assignment to the variable that is named `else`.
            return self.parse_name_statement();
        }
        self.next();
        // The first `else` of the script is the one that is named, and the
        // body of it may be an `else` of its own.
        if self.the_else_without_an_if.is_none() {
            self.the_else_without_an_if = Some((token.line, token.column));
        }
        self.the_body_of_the_else_of_the_v1(token.line)
    }

    /// The body of the `else` of the v1: the statement that comes after it.
    ///
    /// Measured on the binary of v1.1.37.02: the text that comes after the
    /// `else` is the statement of its body and not a parameter of it -- the
    /// `else FileAppend, hello, *` runs the command -- and one comma may come
    /// between the two: the `else, FileAppend, hello, *` is the same command,
    /// and the `else,, something` names ", something" at the second comma.
    ///
    /// A statement that holds no action is refused where it begins and names
    /// itself, with the comment and the whitespace around it left out: the
    /// `else, something` names "something" at the column 7, the `else
    /// something` names it at the column 6, and the `else, a, b` names
    /// "a, b". The body may be on the line that comes, and it may be a block.
    pub(super) fn the_body_of_the_else_of_the_v1(&mut self, line: u32) -> Result<Vec<Node>, SyntaxError> {
        if self.at_op(&[","]) {
            self.next();
        }
        if self.at_op(&["{"]) || self.at_end_of_statement() {
            return self.parse_block("Else", line);
        }
        let first = self.peek().clone();
        let statements = match self.parse_statement() {
            Ok(statements) => statements,
            // The v1 refuses a statement that begins with a comma or with an
            // operator the way it refuses one that holds no action: the `else
            // foo, 1` names "foo, 1" and the `else,, something` names ",
            // something".
            Err(error)
                if error
                    .message
                    .starts_with("This line does not contain a recognized action.")
                    || error.message.starts_with(
                        "Function calls require a space or \"(\".  Use comma only between parameters.",
                    ) =>
            {
                return Err(self.the_refusal_of_the_body_of_the_else(&first));
            }
            Err(error) => return Err(error),
        };
        // Measured on the binary of v1.1.37.02: a label is not an action, and
        // the `else mylabel:` is a line that holds no action.
        if !statements.is_empty()
            && statements
                .iter()
                .all(|statement| matches!(statement, Node::Label { .. }))
        {
            return Err(self.the_refusal_of_the_body_of_the_else(&first));
        }
        Ok(statements)
    }

    /// The refusal of the statement of the body of an `else` that holds no
    /// action: it is named as the script wrote it, from the place where it
    /// begins.
    pub(super) fn the_refusal_of_the_body_of_the_else(&self, first: &Token) -> SyntaxError {
        SyntaxError {
            message: format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                self.the_text_of_the_line_and_of_the_lines_that_continue_it(
                    first.line,
                    first.column,
                )
            ),
            line: first.line,
            column: first.column,
        }
    }

    pub(super) fn parse_call_statement(&mut self, name_token: Token) -> Result<Node, SyntaxError> {
        // Measured on the binary of v1.1.37.02: the name at
        // the start of a line is a command of the v1, and the parameters of
        // it are texts.
        if self.dialect.policy().parser.legacy_commands {
            return self.parse_legacy_call_statement(name_token);
        }
        if !self.dialect.is_the_v1() && the_refusal_of_the_length_of_a_name(&name_token.value).is_some()
        {
            return Err(self.the_line_holds_no_action(name_token.line));
        }
        // Measured on the binary of v2.0.19: a name that is
        // not a built-in is not refused at the load. It is a function of the
        // script, or a variable of it, and the value of the variable is
        // what the call asks for.
        let name = name_token.value.clone();
        self.the_expression_begins();
        // Measured on the binary of v2.0.19: the name of a
        // command of v2 is followed by a space or a parenthesis, and the
        // comma that is there instead of the space is refused. The space
        // may be there before the comma: `x , 2` is a command.
        if self.at_op(&[","]) && !self.peek().spaced {
            return Err(self.error(format!(
                "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: {}",
                the_source_of_the_line(self, name_token.line)
            )));
        }
        let arguments = self.the_parameters_of_a_command()?;
        // Measured on the binary of v2.0.19: the command of v2
        // is a call whose parentheses are not written, and the text that
        // names the illegal character carries the one that closes them.
        if self.peek().kind == TokenKind::Op
            && the_token_is_an_illegal_character(self.dialect, self.peek())
        {
            let error = self.the_error_of_the_illegal_character(self.position, true);
            return Err(the_message_of_a_command(error));
        }
        // The command of v2 is a call whose parentheses are not written, and
        // the text that names the operator carries the one that closes it.
        self.the_expression_is_done(self.position, true)?;
        self.end_of_statement()?;
        self.the_call_of_the_v2_is_recorded(&name, &arguments, name_token.line);
        Ok(Node::Call {
            name,
            arguments,
            line: name_token.line,
        })
    }

    /// The legacy command of the v1: `Msg, text`.
    ///
    /// Measured on the binary of v1.1.37.02: the parameters
    /// of a command of the v1 are texts, and not expressions: `FileAppend,
    /// hello, *` writes `hello`, and `FileAppend, "hello", *` writes
    /// `"hello"` with the quotes. The name of a command that the dialect
    /// does not have is a line that holds no action, and it is refused at
    /// the load with the text of the line.
    pub(super) fn parse_legacy_call_statement(&mut self, name_token: Token) -> Result<Node, SyntaxError> {
        let name = name_token.value.to_lowercase();
        // Measured on the binary of v1.1.37.02: the name of a command of the v1
        // ends at the first delimiter that is not escaped, so the escape that
        // comes right after the name is a part of it -- the
        // `` FileAppend`, hi, * `` is the name `` FileAppend`, ``, and the
        // `` FileAppend` , hi `` is the name `` FileAppend`  `` -- and the line
        // holds no action. The v1 names the whole line.
        if self
            .dialect
            .the_escape_after_the_name_of_a_command_is_a_part_of_the_name()
        {
            let escape = self.the_escape_char_of_the_line(name_token.line);
            let after_the_name = name_token.column as usize + name_token.value.chars().count() - 1;
            let the_name_goes_on = self
                .lines
                .get(name_token.line.saturating_sub(1) as usize)
                .and_then(|line| line.chars().nth(after_the_name))
                .is_some_and(|character| character == escape);
            if the_name_goes_on {
                return Err(self.error_at(
                    &name_token,
                    format!(
                        "This line does not contain a recognized action.\n     Specifically: {}",
                        self.the_text_of_the_line_and_of_the_lines_that_continue_it(
                            name_token.line,
                            name_token.column,
                        )
                    ),
                ));
            }
        }
        // The name of the command is the token that comes before the
        // parameters of it, and the text of a refusal names it.
        let name_at = self.position - 1;
        // Measured on the binary of v1.1.37.02: a function of
        // the v1 is not a command: `StrLen "abc"` is a line that holds no
        // action, and the load refuses it with the text of the line.
        let carried = self.the_builtins_of_the_name(&name).iter().any(|builtin| {
            !self.dialect.the_command_has_to_be_a_command()
                || builtin.kind == crate::builtins::BuiltinKind::Command
        }) || self
            .dialect
            .the_builtin_of_the_extension(&name)
            .is_some_and(|builtin| {
                !self.dialect.the_command_has_to_be_a_command()
                    || builtin.kind == crate::builtins::BuiltinKind::Command
            });
        if !carried {
            // The page of the `#DllImport` of the AHK_H calls the function
            // it made the way a command is written --
            // `SendMsg ,A_ScriptHwnd,,1,2` -- and the parameters of the line
            // are the expressions of the call, the ones that are not there
            // included. Measured on the binary of AutoHotkey v1.1.37.02:
            // the v1 alone refuses the line of a function of the script that
            // is written that way ("This line does not contain a recognized
            // action."), and the other functions of the script stay as the
            // v1 has them: the page says it of the import alone.
            if self.dialect.policy().runtime.carries_the_native_calls
                && self.imports_of_the_dll.contains(&name)
            {
                let arguments = self.the_parameters_of_a_command()?;
                self.end_of_statement()?;
                return Ok(Node::Call {
                    name: name_token.value.clone(),
                    arguments,
                    line: name_token.line,
                });
            }
            // Measured on the binary of v1.1.37.02: the line that is not a
            // command is an expression when the name is followed by `==`,
            // or a `?` is in the line: the `x & 1 ? (a := 1) : (b := 2)`
            // is an expression statement, and the `x + 1` is not.
            if self.the_line_is_an_expression_of_the_v1(name_at) {
                let variable = Node::Var {
                    name: name_token.value.clone(),
                    line: name_token.line,
                };
                let value = self.the_expression_after(variable)?;
                let legacy = self.the_legacy_list()?;
                self.end_of_statement()?;
                let mut statements = vec![Node::Expression {
                    value: Box::new(value),
                    line: name_token.line,
                }];
                statements.extend(legacy);
                return Ok(Node::Block {
                    body: statements,
                    line: name_token.line,
                });
            }
            return Err(self.error_at(&name_token, format!(
                "This line does not contain a recognized action.\n     Specifically: {}",
                self.the_text_of_the_line_and_of_the_lines_that_continue_it(name_token.line, name_token.column)
            )));
        }
        let mut places = Vec::new();
        // The delimiter that comes right after the name is the one that
        // separates it from the first parameter.
        //
        // Measured on the binary of v1.1.37.02: the `#Delimiter` of the v1
        // changes that character.
        let delimiter = self.the_delimiter_of(name_token.line).to_string();
        let mut comma_after_the_name = self.at_op(&[&delimiter]);
        if comma_after_the_name {
            self.next();
            places = self.the_places_of_the_parameters_of_a_legacy_command()?;
        } else if !self.at_end_of_statement() {
            places = self.the_places_of_the_parameters_of_a_legacy_command()?;
        } else if self.the_next_line_begins_with_a_comma() {
            // Measured on the binary of v1.1.37.02: the name alone on its
            // line and the parameters on the lines that begin with a comma
            // are one line: the `RegRead` and `, out` on the next line are
            // the `RegRead, out`.
            self.skip_newlines();
            self.next();
            comma_after_the_name = true;
            places = self.the_places_of_the_parameters_of_a_legacy_command()?;
        }
        // Measured on the binary of AutoHotkey v1.1.37.02: the
        // v1 cuts the text of a parameter at the commas, and the quotes and
        // the groups do not hold the comma back.
        let mut cut = self.the_cut_places_of_the_parameters_of_a_legacy_command(&name, &places);
        let mut parameters: Vec<String> = cut.iter().map(|place| place.text.clone()).collect();
        // Measured on the binary of v1.1.37.02 and read in the source of the
        // v1 (`script.cpp`, the handling of the `MsgBox`): the command takes
        // the modes of its parameters, and the commas that are beyond the
        // parameters it keeps are a part of the last one.
        if self.dialect.the_msgbox_takes_the_modes_of_its_parameters()
            && name.eq_ignore_ascii_case("msgbox")
            && cut.len() > 1
            && let Some(keep) = self.the_number_of_the_parameters_of_a_msgbox(&cut)
            && keep < cut.len()
        {
            let from = cut[keep - 1].from;
            let to = cut.last().expect("the parameters are there").to;
            let text = self.the_text_of_a_source_between(from, to).trim().to_string();
            let tokens = match (
                cut[keep - 1].tokens,
                cut.last().and_then(|place| place.tokens),
            ) {
                (Some((start, _)), Some((_, end))) => Some((start, end)),
                _ => None,
            };
            cut.truncate(keep);
            parameters.truncate(keep);
            parameters[keep - 1] = text.clone();
            cut[keep - 1].text = text;
            cut[keep - 1].to = to;
            cut[keep - 1].tokens = tokens;
        }
        // Measured on the binary of v1.1.37.02: the last
        // parameter that a command of the v1 reads takes the rest of the
        // line (including a trailing comma such as `Sort, list, N U D,`): the
        // `FileGetSize, out, name, K, extra` complains about the third
        // parameter with the text "K, extra", and not with the text "K".
        //
        // The command that has a body is the exception: the text that comes
        // after the parameters of it is the action, and not a parameter.
        if let Some(builtin) = self.the_builtin_of_the_legacy_command(&name) {
            let count = builtin.parameters.len();
            if count > 0 && parameters.len() > count && !self.dialect.the_command_has_a_body(&name)
            {
                let from = cut[count - 1].from;
                let to = cut.last().expect("the parameters are there").to;
                let text = self.the_text_of_a_source_between(from, to).trim().to_string();
                parameters.truncate(count);
                cut.truncate(count);
                parameters[count - 1] = text.clone();
                cut[count - 1].text = text;
                cut[count - 1].to = to;
            }
        }
        // Measured on the binary of v1.1.37.02: the comma at
        // the end of the line does not open a parameter: the number of the
        // parameters of a command is the number of the commas that are not
        // the last one.
        if parameters
            .last()
            .map(|text| text.is_empty())
            .unwrap_or(false)
        {
            parameters.pop();
            cut.pop();
        }
        // Measured on the binary of v1.1.37.02: the label that
        // a command names is checked when the script loads, and the names of
        // the labels of the script are known only at the end of the parse:
        // the command is recorded here and the check waits.
        if let Some(label) = self.dialect.the_label_of_the_command(&name) {
            let (place, function) = match label {
                crate::dialect::TheLabelOfACommand::Label(place) => (place, false),
                crate::dialect::TheLabelOfACommand::LabelOrFunction(place) => (place, true),
            };
            if let Some(text) = parameters.get(place) {
                // Measured on the binary of AutoHotkey v1.1.37.02
                // (`v1.1.37.02:source/script.cpp` `ACT_HOTKEY`):
                // - `Hotkey, !f, On` (`Off`, `Toggle`, AltTab words) does not
                //   name a target label;
                // - `Hotkey, IfWinActive, WinTitle` (and `If`, `IfWinExist`,
                //   `IfWinNotActive`, `IfWinNotExist`, or a dynamic `%arg1%`)
                //   takes a window title or expression as parameter #2 rather
                //   than a target label.
                let first_param = parameters.first().map(|s| s.trim()).unwrap_or("");
                let is_hotkey_context_or_word = name.eq_ignore_ascii_case("Hotkey")
                    && (crate::v1::the_word_of_a_hotkey(text)
                        || first_param.contains('%')
                        || first_param.eq_ignore_ascii_case("If")
                        || first_param.eq_ignore_ascii_case("IfWinActive")
                        || first_param.eq_ignore_ascii_case("IfWinExist")
                        || first_param.eq_ignore_ascii_case("IfWinNotActive")
                        || first_param.eq_ignore_ascii_case("IfWinNotExist"));
                if !is_hotkey_context_or_word {
                    self.labels.push(TheLabelOfTheScript {
                        text: text.clone(),
                        function,
                        line: name_token.line,
                    });
                }
            }
        }
        self.end_of_statement()?;
        // Measured on the binary of v1.1.37.02: the `else` of
        // the v1 is the action of the other side of the `if` that comes
        // before it, and it is a failure when there is no `if`.
        if self.dialect.the_command_is_the_else(&name) {
            // Measured on the binary of AutoHotkey v1.1.37.02:
            // the `else` of the v1 takes no parameter, and the text that
            // comes right after it is the body of it: the `else FileAppend,
            // hello, *` runs the command and not a parameter. The `else`
            // that has no `if` before it is refused at the load with "ELSE
            // with no matching IF".
            //
            // The text that comes after a comma is a parameter, and it is
            // named.
            if !parameters.is_empty() && comma_after_the_name {
                // Measured on the binary of v1.1.37.02: the
                // `else` names the rest of the line: the `Else, a, b` names
                // "a, b".
                let text = parameters.join(", ");
                return Err(self.error_at(&name_token, format!(
                    "This line does not contain a recognized action.\n     Specifically: {text}"
                )));
            }
            return Err(self.error_at(&name_token, "ELSE with no matching IF".to_string()));
        }
        // Measured on the binary of v1.1.37.02: the number of
        // the parameters of a command is checked at the load, and the
        // complaint of the v1 is its own.
        if let Some(builtin) = self.the_builtin_of_the_legacy_command(&name) {
            let count = parameters.len();
            // Measured on the binary of v1.1.37.02: the v1 has
            // two forms of the complaint of the number of the parameters, and
            // the dialect knows the one that is the complaint of the command.
            if let Some(refusal) =
                self.dialect
                    .the_refusal_of_the_arity_of_a_command(&name, count, builtin.min)
            {
                return Err(self.error_at(
                    &name_token,
                    self.the_message_of_the_arity(refusal, name_at, &cut),
                ));
            }
            if (count as u8) < builtin.min {
                return Err(self.error_at(&name_token, format!(
                    "\"{}\" requires at least {} parameter{}.\n     Specifically: {}",
                    builtin.name,
                    builtin.min,
                    if builtin.min == 1 { "" } else { "s" },
                    self.the_text_of_a_legacy_command(name_at, &cut),
                )));
            }
            // Measured on the binary of v1.1.37.02: the
            // parameter that wants the name of a variable may not be blank,
            // and the complaint of the v1 is its own.
            // Measured on the binary of v1.1.37.02: the
            // sub-command of a command of the v1 may not be blank either,
            // and the complaint of the v1 is the same one.
            for (index, parameter) in parameters.iter().enumerate() {
                let wants_a_name = matches!(
                    builtin.parameters.get(index),
                    Some(
                        crate::builtins::Parameter::Variable
                            | crate::builtins::Parameter::Output
                            | crate::builtins::Parameter::Name
                    )
                );
                let wants_a_sub_command = self
                    .dialect
                    .the_parameter_may_not_be_blank(&name, index + 1);
                let output_may_be_blank = matches!(
                    builtin.parameters.get(index),
                    Some(crate::builtins::Parameter::Output)
                ) && self.dialect.the_output_variable_may_be_blank(&name, index);
                if (wants_a_name || wants_a_sub_command)
                    && !output_may_be_blank
                    && parameter.trim().is_empty()
                {
                    return Err(self.error_at(&name_token, format!(
                        "\"{}\" requires that parameter #{} be non-blank.\n     Specifically: {}",
                        builtin.name,
                        index + 1,
                        self.the_text_of_a_legacy_command(name_at, &cut),
                    )));
                }
            }
        }
        // Measured on the binary of v1.1.37.02: the first parameter of the
        // `FileSetAttrib` -- the attributes -- may not be blank, and the
        // complaint of the v1 is the one of the parameter that may not be
        // blank. The tree ran the command.
        if self.dialect.is_the_v1()
            && let Some(refusal) = crate::v1::the_refusal_of_a_parameter_that_may_not_be_blank(
                &name,
                &parameters,
                &self.the_text_of_a_legacy_command(name_at, &cut),
            )
        {
            return Err(self.error_at(&name_token, refusal));
        }
        // Measured on the binary of v1.1.37.02: the name of a
        // variable of the script is checked when the script loads, and the
        // complaint of the v1 is its own: the name may not carry a character
        // that is not a letter, a digit or the underscore.
        if let Some(builtin) = self.the_builtin_of_the_legacy_command(&name) {
            // Measured on the binary of v1.1.37.02: for a command that has a
            // body (`IfEqual`, `IfInString`, `IfMsgBox`, ...), the text after
            // its own parameters is a same-line action when it starts with a
            // command name (`IfEqual, var, val, MsgBox % var`). Its parameters
            // belong to that action and are checked there, not as one text
            // parameter of the outer command.
            let own_limit = if self.dialect.the_command_has_a_body(&name)
                && parameters.len() > builtin.parameters.len()
                && self.the_text_begins_with_a_command(&parameters[builtin.parameters.len()])
            {
                builtin.parameters.len()
            } else {
                parameters.len()
            };
            let transform_subcommand = if name.eq_ignore_ascii_case("transform") {
                parameters.get(1).cloned()
            } else {
                None
            };
            for (index, parameter) in parameters.iter().take(own_limit).enumerate() {
                let wants_a_number = self.the_parameter_wants_a_number_of(
                    &name,
                    index,
                    transform_subcommand.as_deref(),
                );
                let is_a_name = matches!(
                    builtin.parameters.get(index),
                    Some(crate::builtins::Parameter::Variable | crate::builtins::Parameter::Output)
                );
                let is_an_output = matches!(
                    builtin.parameters.get(index),
                    Some(crate::builtins::Parameter::Output)
                );
                // Measured on the binary of AutoHotkey v1.1.37.02: the
                // parameter that begins with the percent sign and a space is
                // read as an expression when the script loads, and the v1
                // refuses the name of a variable of it that carries an illegal
                // character: the `FileAppend, % a`b, *` and the
                // `StringLen, out, % a`b` are refused. The output variable is
                // not one: the `StringLen, % a`b, out` is refused with
                // "Unexpected %".
                let is_an_expression = cut.get(index).is_some_and(|place| {
                    place.tokens.is_some_and(|(start, end)| {
                        self.the_parameter_begins_with_the_percent_and_the_space(start, end)
                    })
                });
                // Measured on the binary of v1.1.37.02: the parameter that the
                // command writes into, and the variable that the `Sort` and
                // the `If` commands read, may not be an expression: the one
                // that begins with the percent sign and a space is refused
                // with "Unexpected %" and the text of the parameter -- the
                // `StringLen, % a`b, out`, the `Sort, % a, b` and the
                // `IfEqual, % a, 1`.
                if is_an_expression
                    && (is_an_output
                        || (is_a_name
                            && (name.eq_ignore_ascii_case("sort")
                                || name.to_lowercase().starts_with("if"))))
                {
                    return Err(self.error_at(
                        &name_token,
                        format!(
                            "Unexpected %\n     Specifically: {}",
                            crate::v1::the_escapes_of_the_v1(parameter)
                        ),
                    ));
                }
                if is_an_expression
                    && !is_an_output
                    && let Some(place) = cut.get(index)
                    && let Some(error) = self.the_refusal_of_the_name_of_an_expression_of_a_parameter(
                        place,
                        !wants_a_number,
                    )
                {
                    return Err(error);
                }
                if is_a_name {
                    if parameter.trim().is_empty()
                        && self.dialect.the_output_variable_may_be_blank(&name, index)
                    {
                        continue;
                    }
                    if let Some(refusal) = self
                        .dialect
                        .the_refusal_of_the_name_of_a_variable(index + 1, parameter)
                    {
                        return Err(self.error_at(&name_token, refusal));
                    }
                    continue;
                }
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the percent sign of a parameter that is a text is checked
                // when the script loads: the `FileAppend, a%b, *` is refused.
                // Measured on the binary of AutoHotkey v1.1.37.02:
                // the parameter that wants a number is read as an expression
                // when the script loads, and the v1 refuses the name of a
                // variable of it that carries an illegal character: the
                // `Sleep, a`b` is refused.
                if wants_a_number {
                    if let Some(place) = cut.get(index)
                        && let Some(error) = self
                            .the_refusal_of_the_name_of_an_expression_of_a_parameter(place, false)
                    {
                        return Err(error);
                    }
                    continue;
                }
                if let Some(refusal) = self
                    .dialect
                    .the_refusal_of_the_percent_sign_of_a_parameter(index + 1, parameter)
                {
                    return Err(self.error_at(&name_token, refusal));
                }
            }
        }
        // Measured on the binary of v1.1.37.02: the value of a
        // parameter of a command of the v1 is checked when the script loads,
        // and the complaint of the v1 is its own: "Parameter #N invalid."
        // with the text that the script wrote.
        // Measured on the binary of v1.1.37.02: the command
        // that has a body checks the value of its parameter after the text
        // that is left of the line went into it, and the check is done by
        // the body of the command.
        if !self.dialect.the_command_has_a_body(&name)
            && let Some(refusal) = self
                .dialect
                .the_refusal_of_an_invalid_parameter(&name, &parameters)
            {
                return Err(self.error_at(&name_token, refusal));
            }
        // The command of the v1 that has a body: the action is the rest of
        // the line, the block, or the statement of the next line.
        if self.dialect.the_command_has_a_body(&name) {
            return self.parse_the_body_of_a_legacy_command(name, parameters, cut, name_token.line);
        }
        let parameters = self.the_parameters_of_a_legacy_command(&name, &cut)?;
        Ok(Node::LegacyCall {
            name,
            parameters,
            line: name_token.line,
        })
    }

}
